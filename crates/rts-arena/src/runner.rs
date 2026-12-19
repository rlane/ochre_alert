//! Parallel mirrored self-play match runner with independent 120 APM enforcement.

use rayon::prelude::*;
use rts_ai::{ApmLimiter, BotDifficulty, BotObservation};
use rts_sim::types::{
    BuildingKind, MapBiome, MatchConfig, UnitKind, BLDG_FLAG_ALIVE, BLDG_FLAG_UNDER_CONSTRUCTION,
    PASSIVE_INCOME_PER_SEC, SIM_TICK_DT, SIM_TICK_HZ, UNIT_FLAG_ALIVE,
};
use rts_sim::World;

use crate::policy::{BotInstance, BotSpec};
use crate::telemetry::{CommandBreakdown, EvalSummary, MatchReport, TeamMetrics, TimelinePoint};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchMode {
    OneVsOne,
    TwoVsTwo,
    FourVsFour,
}

impl MatchMode {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "1v1" => Ok(Self::OneVsOne),
            "2v2" => Ok(Self::TwoVsTwo),
            "4v4" => Ok(Self::FourVsFour),
            _ => Err(format!("Unknown mode '{s}'. Expected: 1v1, 2v2, 4v4")),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::OneVsOne => "1v1",
            Self::TwoVsTwo => "2v2",
            Self::FourVsFour => "4v4",
        }
    }

    pub fn player_count(self) -> u8 {
        match self {
            Self::OneVsOne => 2,
            Self::TwoVsTwo => 4,
            Self::FourVsFour => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalSuite {
    /// 8 games: 4 seeds (1 per biome) x 2 mirrored sides (ultra-fast tuner screening)
    Mini,
    /// 16 games: 8 seeds (2 per biome) x 2 mirrored sides (fast iteration screening)
    Fast,
    /// 32 games: 16 seeds (4 per biome) x 2 mirrored sides (full promotion gate)
    Full,
    /// 24 games: 12 strictly held-out unseen seeds (3 per biome) x 2 mirrored sides (overfit check!)
    Val,
}

impl EvalSuite {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "mini" => Ok(Self::Mini),
            "fast" => Ok(Self::Fast),
            "full" => Ok(Self::Full),
            "val" | "validation" => Ok(Self::Val),
            _ => Err(format!("Unknown suite '{s}'. Expected: mini, fast, full, val")),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mini => "mini",
            Self::Fast => "fast",
            Self::Full => "full",
            Self::Val => "val",
        }
    }

    /// Returns `(seed, biome, map_size, swapped)` schedule for mirrored side-swapped evaluation.
    pub fn matchups(self) -> Vec<(u64, MapBiome, u32, bool)> {
        let biomes = [
            MapBiome::TemperateTown,
            MapBiome::DesertIndustrial,
            MapBiome::SnowyAlpine,
            MapBiome::UrbanRiver,
        ];
        // Diverse seeds (covering distinct `seed % 17` river variations) & map scales (192, 256, 320)
        let cases: Vec<(u64, u32)> = match self {
            Self::Mini => vec![(101, 256), (105, 192), (109, 256), (114, 320)],
            Self::Fast => vec![
                (101, 256), (103, 192), (105, 256), (108, 320),
                (111, 256), (114, 192), (116, 256), (118, 320),
            ],
            Self::Full => vec![
                (101, 256), (102, 192), (104, 256), (105, 320),
                (106, 256), (108, 192), (109, 256), (110, 320),
                (111, 256), (112, 192), (113, 256), (114, 320),
                (115, 256), (116, 192), (117, 256), (118, 320),
            ],
            // Strictly disjoint unseen seeds for overfitting detection!
            Self::Val => vec![
                (9001, 256), (9003, 192), (9005, 256), (9007, 320),
                (9009, 256), (9011, 192), (9013, 256), (9015, 320),
                (9017, 256), (9019, 192), (9021, 256), (9023, 320),
            ],
        };
        let mut out = Vec::with_capacity(cases.len() * 2);
        for (idx, &(seed, map_size)) in cases.iter().enumerate() {
            let biome = biomes[idx % biomes.len()];
            out.push((seed, biome, map_size, false));
            out.push((seed, biome, map_size, true));
        }
        out
    }
}

#[derive(Debug, Clone)]
pub struct RunOptions {
    pub mode: MatchMode,
    pub suite: EvalSuite,
    pub passive_income: f32,
    pub max_ticks: u32,
    pub difficulty: BotDifficulty,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            mode: MatchMode::OneVsOne,
            suite: EvalSuite::Fast,
            passive_income: PASSIVE_INCOME_PER_SEC,
            max_ticks: 18 * 60 * SIM_TICK_HZ, // 18 minutes game time at 20 Hz = 21600 ticks
            difficulty: BotDifficulty::Hard,
        }
    }
}

fn biome_name(b: MapBiome) -> &'static str {
    match b {
        MapBiome::TemperateTown => "TemperateTown",
        MapBiome::DesertIndustrial => "DesertIndustrial",
        MapBiome::SnowyAlpine => "SnowyAlpine",
        MapBiome::UrbanRiver => "UrbanRiver",
    }
}

/// Runs a single self-play match between `spec_a` and `spec_b` with independent 120 APM enforcement.
pub fn run_single_match(
    spec_a: &BotSpec,
    spec_b: &BotSpec,
    seed: u64,
    biome: MapBiome,
    map_size: u32,
    swapped: bool,
    opts: &RunOptions,
) -> MatchReport {
    let mut cfg = MatchConfig::symmetric(seed, opts.mode.player_count(), 2);
    cfg.biome = biome;
    cfg.map_width = map_size;
    cfg.map_height = map_size;
    cfg.passive_income_per_sec = opts.passive_income;

    let team_a_id: u8 = if swapped { 1 } else { 0 };
    let team_b_id: u8 = if swapped { 0 } else { 1 };

    let mut world = World::new_match(cfg.clone());
    let mut bots: Vec<BotInstance> = cfg
        .players
        .iter()
        .map(|p| {
            let spec = if p.team_id == team_a_id { spec_a } else { spec_b };
            spec.instantiate(p.player_id, p.team_id, opts.difficulty)
        })
        .collect();

    // Independent Arena-level 120 APM enforcer per player slot!
    let mut apm_enforcers: Vec<ApmLimiter> = vec![ApmLimiter::default(); cfg.players.len()];
    let mut cmds_team: [CommandBreakdown; 2] = Default::default();

    // Macro & combat telemetry accumulators (indexed by team_id 0/1)
    let mut samples: u32 = 0;
    let mut sum_credits = [0.0_f32; 2];
    let mut peak_credits = [0.0_f32; 2];
    let mut prod_idle_samples = [0u32; 2];
    let mut prod_total_samples = [0u32; 2];
    let mut first_bldg_sec: [[Option<f32>; 3]; 2] = [[None; 3]; 2];
    let mut units_trained = [[0u32; 4]; 2];
    let mut timelines: [Vec<TimelinePoint>; 2] = [Vec::new(), Vec::new()];
    let timeline_marks_sec: &[u32] = &[60, 120, 180, 300, 450, 600, 900];
    let mut next_mark_idx = 0usize;

    for _ in 0..opts.max_ticks {
        let tick = world.tick;

        // Collect & independently rate-limit commands for every bot
        let mut all_admitted = Vec::new();
        for (slot_idx, bot) in bots.iter_mut().enumerate() {
            let pid = bot.player_id();
            let tid = bot.team_id();
            let obs = BotObservation::from_world(&world, pid, tid);
            let raw_cmds = bot.think_observation(&obs);
            for cmd in raw_cmds {
                if apm_enforcers[slot_idx].try_consume(tick) {
                    cmds_team[tid as usize].record(&cmd);
                    if let rts_sim::PlayerCommand::QueueUnit { kind, .. } = cmd {
                        // Track queued units (upper bound; refined on actual spawns via unit counts below)
                        let _ = kind;
                    }
                    all_admitted.push(cmd);
                }
            }
        }
        for cmd in all_admitted {
            // Track units actually paid for when QueueUnit succeeds
            if let rts_sim::PlayerCommand::QueueUnit { player_id, building_id, kind } = cmd {
                let prev_q = world
                    .buildings
                    .index_of(building_id)
                    .map_or(0, |bi| world.buildings.queue[bi].items.len());
                world.apply_player_command(cmd);
                let new_q = world
                    .buildings
                    .index_of(building_id)
                    .map_or(0, |bi| world.buildings.queue[bi].items.len());
                if new_q > prev_q {
                    if let Some(ps) = world.player_state(player_id) {
                        units_trained[ps.team_id as usize][kind as usize] += 1;
                    }
                }
            } else {
                world.apply_player_command(cmd);
            }
        }

        world.step();

        // Sample macro/economy/idle telemetry every 20 ticks (1 second)
        if world.tick.is_multiple_of(SIM_TICK_HZ) {
            samples += 1;
            let sec_f = world.tick as f32 * SIM_TICK_DT;
            let sec_u = world.tick / SIM_TICK_HZ;

            let mut team_cr = [0.0_f32; 2];
            for p in &world.players {
                let t = p.team_id as usize;
                if t < 2 {
                    team_cr[t] += p.credits;
                }
            }
            for t in 0..2 {
                sum_credits[t] += team_cr[t];
                if team_cr[t] > peak_credits[t] {
                    peak_credits[t] = team_cr[t];
                }
            }

            let mut idle_b = [false; 2];
            let mut has_b = [false; 2];
            for bi in 0..world.buildings.len() {
                if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                    continue;
                }
                let t = world.buildings.team[bi] as usize;
                if t >= 2 {
                    continue;
                }
                let Some(bk) = BuildingKind::from_u8(world.buildings.kind[bi]) else {
                    continue;
                };
                if !bk.is_production() {
                    continue;
                }
                let complete = (world.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0;
                if complete {
                    let bidx = match bk {
                        BuildingKind::Barracks => 0,
                        BuildingKind::Factory => 1,
                        BuildingKind::Helipad => 2,
                        _ => continue,
                    };
                    if first_bldg_sec[t][bidx].is_none() {
                        first_bldg_sec[t][bidx] = Some(sec_f);
                    }
                    has_b[t] = true;
                    let owner = world.buildings.owner[bi];
                    let owner_can_spend = world
                        .player_state(owner)
                        .is_some_and(|ps| ps.credits >= 80.0 && ps.unit_count < ps.unit_cap);
                    if world.buildings.queue[bi].items.is_empty() && owner_can_spend {
                        idle_b[t] = true;
                    }
                }
            }
            for t in 0..2 {
                if has_b[t] {
                    prod_total_samples[t] += 1;
                    if idle_b[t] {
                        prod_idle_samples[t] += 1;
                    }
                }
            }

            if next_mark_idx < timeline_marks_sec.len() && sec_u >= timeline_marks_sec[next_mark_idx] {
                next_mark_idx += 1;
                for (t, tl) in timelines.iter_mut().enumerate() {
                    tl.push(capture_timeline(&world, t as u8, sec_u));
                }
            }
        }

        if world.winner_team().is_some() {
            break;
        }
    }

    let final_sec_u = world.tick / SIM_TICK_HZ;
    for (t, tl) in timelines.iter_mut().enumerate() {
        tl.push(capture_timeline(&world, t as u8, final_sec_u));
    }

    let build_team_metrics = |tid: u8| -> TeamMetrics {
        let t = tid as usize;
        let team_players: Vec<usize> = cfg
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| p.team_id == tid)
            .map(|(idx, _)| idx)
            .collect();
        let n_p = team_players.len().max(1) as f32;

        let mut mean_apm_sum = 0.0_f32;
        let mut peak_apm = 0.0_f32;
        let mut peak_burst = 0usize;
        let mut dropped = 0u64;
        for &idx in &team_players {
            mean_apm_sum += apm_enforcers[idx].mean_apm(world.tick.max(1));
            peak_apm = peak_apm.max(apm_enforcers[idx].peak_apm());
            peak_burst = peak_burst.max(apm_enforcers[idx].peak_burst_count);
            dropped += apm_enforcers[idx].total_dropped;
        }

        let mut units_alive_end = [0u32; 4];
        let mut final_army_value = 0.0_f32;
        for ui in 0..world.units.len() {
            if (world.units.flags[ui] & UNIT_FLAG_ALIVE) == 0 || world.units.team[ui] != tid {
                continue;
            }
            if let Some(uk) = UnitKind::from_u8(world.units.kind[ui]) {
                units_alive_end[uk as usize] += 1;
                final_army_value += uk.credit_cost() as f32;
            }
        }

        let mut final_bldg_hp = 0.0_f32;
        let mut final_bldg_count = 0u16;
        for bi in 0..world.buildings.len() {
            if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 || world.buildings.team[bi] != tid {
                continue;
            }
            if BuildingKind::from_u8(world.buildings.kind[bi]).is_some_and(|k| k.is_production()) {
                final_bldg_hp += world.buildings.hp[bi];
                final_bldg_count += 1;
            }
        }

        let mut total_units_lost = 0u32;
        let mut scrap_collected = 0u32;
        for p in &world.players {
            if p.team_id == tid {
                total_units_lost += p.units_lost;
                scrap_collected += p.total_scrap_collected;
            }
        }

        let army_credits_spent = units_trained[t][0] as f32 * UnitKind::Engineer.credit_cost() as f32
            + units_trained[t][1] as f32 * UnitKind::Infantry.credit_cost() as f32
            + units_trained[t][2] as f32 * UnitKind::Tank.credit_cost() as f32
            + units_trained[t][3] as f32 * UnitKind::Helicopter.credit_cost() as f32;

        TeamMetrics {
            avg_credit_float: if samples > 0 {
                sum_credits[t] / (samples as f32 * n_p)
            } else {
                0.0
            },
            peak_credit_float: peak_credits[t] / n_p,
            first_barracks_sec: first_bldg_sec[t][0],
            first_factory_sec: first_bldg_sec[t][1],
            first_helipad_sec: first_bldg_sec[t][2],
            prod_idle_ratio: if prod_total_samples[t] > 0 {
                prod_idle_samples[t] as f32 / prod_total_samples[t] as f32
            } else {
                0.0
            },
            units_trained: units_trained[t],
            units_alive_end,
            total_units_lost,
            army_credits_spent,
            final_army_value,
            final_bldg_hp,
            final_bldg_count,
            scrap_collected,
            mean_apm: mean_apm_sum / n_p,
            peak_apm,
            peak_burst,
            arena_apm_dropped: dropped,
            cmds: cmds_team[t].clone(),
            timeline: timelines[t].clone(),
        }
    };

    let team_a = build_team_metrics(team_a_id);
    let team_b = build_team_metrics(team_b_id);

    let side_a_won = world.winner_team().map(|w| w == team_a_id);
    let score_a = match side_a_won {
        Some(true) => 1.0,
        Some(false) => 0.0,
        None => {
            // Smooth tie-break score in [0.10, 0.90] based on remaining buildings HP + army value + scrap
            let pow_a = team_a.final_bldg_hp * 0.45
                + team_a.final_army_value * 1.4
                + team_a.scrap_collected as f32 * 0.3;
            let pow_b = team_b.final_bldg_hp * 0.45
                + team_b.final_army_value * 1.4
                + team_b.scrap_collected as f32 * 0.3;
            let total = (pow_a + pow_b).max(1.0);
            let frac = (pow_a / total).clamp(0.0, 1.0);
            0.10 + 0.80 * frac
        }
    };

    MatchReport {
        seed,
        biome: biome_name(biome).to_string(),
        mode: opts.mode.label().to_string(),
        swapped,
        side_a_won,
        score_a,
        ticks: world.tick,
        duration_sec: world.tick as f32 * SIM_TICK_DT,
        team_a,
        team_b,
        friendly_fire_hits: world.counters.friendly_fire_hits,
        tank_crushes: world.counters.tank_crushes,
        heli_reloads: world.counters.heli_reloads_completed,
        scrap_spawned: world.counters.scrap_spawned,
        scrap_collected_count: world.counters.scrap_collected,
        scrap_destroyed: world.counters.scrap_destroyed,
        fortifies_completed: world.counters.fortifies_completed,
    }
}

fn capture_timeline(world: &World, team_id: u8, sec: u32) -> TimelinePoint {
    let mut pt = TimelinePoint {
        sec,
        ..Default::default()
    };
    for p in &world.players {
        if p.team_id == team_id {
            pt.credits += p.credits;
            pt.scrap_collected += p.total_scrap_collected;
        }
    }
    for bi in 0..world.buildings.len() {
        if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 || world.buildings.team[bi] != team_id {
            continue;
        }
        if BuildingKind::from_u8(world.buildings.kind[bi]).is_some_and(|k| k.is_production()) {
            pt.prod_bldgs += 1;
            pt.prod_hp += world.buildings.hp[bi];
        }
    }
    for ui in 0..world.units.len() {
        if (world.units.flags[ui] & UNIT_FLAG_ALIVE) == 0 || world.units.team[ui] != team_id {
            continue;
        }
        match UnitKind::from_u8(world.units.kind[ui]) {
            Some(UnitKind::Engineer) => pt.eng += 1,
            Some(UnitKind::Infantry) => pt.inf += 1,
            Some(UnitKind::Tank) => pt.tank += 1,
            Some(UnitKind::Helicopter) => pt.heli += 1,
            None => {}
        }
    }
    pt
}

/// Evaluates `spec_a` vs `spec_b` across all mirrored matchups in `opts.suite` in parallel.
pub fn evaluate_head_to_head(spec_a: &BotSpec, spec_b: &BotSpec, opts: &RunOptions) -> EvalSummary {
    let matchups = opts.suite.matchups();
    let reports: Vec<MatchReport> = matchups
        .par_iter()
        .map(|&(seed, biome, map_size, swapped)| {
            run_single_match(spec_a, spec_b, seed, biome, map_size, swapped, opts)
        })
        .collect();

    EvalSummary::from_reports(
        spec_a.label(),
        spec_b.label(),
        opts.mode.label().to_string(),
        opts.suite.label().to_string(),
        reports,
    )
}
