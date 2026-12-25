//! Parallel mirrored self-play match runner with independent 80 APM enforcement.

use rayon::prelude::*;
use rts_ai::{
    ApmLimiter, BotDifficulty, BotObservation, CompetitorBot, ObservedNoise, ThoughtFilter,
};
use rts_sim::types::{
    BuildingKind, MapId, MatchConfig, UnitKind, BLDG_FLAG_ALIVE, BLDG_FLAG_UNDER_CONSTRUCTION,
    NEUTRAL_ID, SIM_TICK_DT, SIM_TICK_HZ, UNIT_FLAG_ALIVE,
};
use rts_sim::vars::{defaults, DefaultStats};
use rts_sim::World;

use crate::policy::BotSpec;
use crate::telemetry::{
    CommandBreakdown, EvalSummary, LoggedThought, MatchReport, TeamMetrics, TimelinePoint,
};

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

/// First seed of the maps `evolve` searches on, and of those it holds out for its final check.
/// Each round uses the next 10,000. Official tournament seeds stay far below.
pub const SEARCH_SEEDS: u64 = 1_000_000;
/// Multiplier on the number of seeds in the developer suites (`check`, `mini`, `fast`, `full`, `val`).
pub const DEV_SUITE_SCALE: u64 = 8;
pub const GATE_SEEDS: u64 = 2_000_000;

/// Map and size of an evolution seed. Twelve seeds in a row cover every pairing.
pub fn evolution_map(seed: u64) -> (MapId, u32) {
    let size = [256, 192, 256, 320][(seed % 4) as usize];
    (MapId::ALL[(seed % 3) as usize], size)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalSuite {
    /// 32 games (4 x 8): 2 diverse seeds x 8 replicas x 2 mirrored sides (ultra-fast regression smoke gate)
    Check,
    /// 64 games: 4 dev seeds x 8 replicas x 2 mirrored sides (fast iteration screening)
    Mini,
    /// 128 games: 8 dev seeds x 8 replicas x 2 mirrored sides (thorough dev screening)
    Fast,
    /// 256 games: 16 dev seeds x 8 replicas x 2 mirrored sides (full promotion gate)
    Full,
    /// 192 games: 12 strictly held-out unseen seeds (4 per map) x 8 replicas x 2 mirrored sides (overfit check!)
    Val,
    /// 8 games: 4 round-specific rotating unseen seeds x 2 mirrored sides
    Round(u32),
    /// 16 games: 8 round-specific rotating unseen seeds x 2 mirrored sides
    RoundFast(u32),
}

impl EvalSuite {
    pub fn parse(s: &str) -> Result<Self, String> {
        if let Some(rest) = s.strip_prefix("round:") {
            let n: u32 = rest
                .parse()
                .map_err(|_| format!("Invalid round suite '{s}'. Expected e.g. round:6"))?;
            return Ok(Self::Round(n));
        }
        if let Some(rest) = s.strip_prefix("round_fast:") {
            let n: u32 = rest.parse().map_err(|_| {
                format!("Invalid round_fast suite '{s}'. Expected e.g. round_fast:6")
            })?;
            return Ok(Self::RoundFast(n));
        }
        match s {
            "check" | "smoke" => Ok(Self::Check),
            "mini" => Ok(Self::Mini),
            "fast" => Ok(Self::Fast),
            "full" => Ok(Self::Full),
            "val" | "validation" => Ok(Self::Val),
            _ => Err(format!(
                "Unknown suite '{s}'. Expected: check, mini, fast, full, val, round:<N>, round_fast:<N>"
            )),
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Check => "check".to_string(),
            Self::Mini => "mini".to_string(),
            Self::Fast => "fast".to_string(),
            Self::Full => "full".to_string(),
            Self::Val => "val".to_string(),
            Self::Round(n) => format!("round:{n}"),
            Self::RoundFast(n) => format!("round_fast:{n}"),
        }
    }

    /// Returns `(seed, map, map_size, swapped)` schedule for mirrored side-swapped evaluation.
    pub fn matchups(self) -> Vec<(u64, MapId, u32, bool)> {
        // Seeds and map scales (192, 256, 320); the maps take turns
        let cases: Vec<(u64, u32)> = match self {
            Self::Check => vec![(101, 256), (105, 192)],
            Self::Mini => vec![(101, 256), (105, 192), (109, 256), (114, 320)],
            Self::Fast => vec![
                (101, 256),
                (103, 192),
                (105, 256),
                (108, 320),
                (111, 256),
                (114, 192),
                (116, 256),
                (118, 320),
            ],
            Self::Full => vec![
                (101, 256),
                (102, 192),
                (104, 256),
                (105, 320),
                (106, 256),
                (108, 192),
                (109, 256),
                (110, 320),
                (111, 256),
                (112, 192),
                (113, 256),
                (114, 320),
                (115, 256),
                (116, 192),
                (117, 256),
                (118, 320),
            ],
            // Strictly disjoint unseen seeds for overfitting detection!
            Self::Val => vec![
                (9001, 256),
                (9003, 192),
                (9005, 256),
                (9007, 320),
                (9009, 256),
                (9011, 192),
                (9013, 256),
                (9015, 320),
                (9017, 256),
                (9019, 192),
                (9021, 256),
                (9023, 320),
            ],
            // Deterministic, disjoint per-round unseen seeds!
            Self::Round(n) => {
                let base = 10_000u64 + (n as u64) * 100;
                vec![
                    (base + 3, 256),
                    (base + 19, 192),
                    (base + 47, 256),
                    (base + 83, 320),
                ]
            }
            Self::RoundFast(n) => {
                let base = 10_000u64 + (n as u64) * 100;
                vec![
                    (base + 3, 256),
                    (base + 11, 192),
                    (base + 19, 256),
                    (base + 31, 320),
                    (base + 47, 256),
                    (base + 61, 192),
                    (base + 73, 256),
                    (base + 83, 320),
                ]
            }
        };
        // Developer suites (check/mini/fast/full/val) are replicated `DEV_SUITE_SCALE`x with extra
        // seeds `seed + k * 100_000` (k = 0 keeps the original seeds so `trace --seed 101` still works).
        // Official `round:N` / `round_fast:N` suites keep their size so results stay comparable.
        let cases: Vec<(u64, u32)> = match self {
            Self::Round(_) | Self::RoundFast(_) => cases,
            _ => (0..DEV_SUITE_SCALE)
                .flat_map(|k| {
                    cases
                        .iter()
                        .map(move |&(seed, size)| (seed + k * 100_000, size))
                })
                .collect(),
        };
        // Four or eight games do not divide evenly among three maps, so rounds start on different ones.
        let first_map = match self {
            Self::Round(n) | Self::RoundFast(n) => n as usize,
            _ => 0,
        };
        let mut out = Vec::with_capacity(cases.len() * 2);
        for (idx, &(seed, map_size)) in cases.iter().enumerate() {
            let map = MapId::ALL[(idx + first_map) % MapId::ALL.len()];
            out.push((seed, map, map_size, false));
            out.push((seed, map, map_size, true));
        }
        out
    }

    /// Resolves `(map, map_size)` for a known suite seed so `rts-arena trace --seed <S>`
    /// reproduces the exact map layout used by `eval` / `tournament` without silently
    /// falling back to `256x256 TemperateTown`.
    pub fn lookup_seed_defaults(seed: u64, preferred_suite: Option<Self>) -> Option<(MapId, u32)> {
        if let Some(suite) = preferred_suite {
            if let Some(&(_, map, size, _)) =
                suite.matchups().iter().find(|&&(s, _, _, _)| s == seed)
            {
                return Some((map, size));
            }
        }
        if seed >= SEARCH_SEEDS {
            return Some(evolution_map(seed));
        }
        if seed >= 10_000 {
            let round = ((seed - 10_000) / 100) as u32;
            for suite in [Self::Round(round), Self::RoundFast(round)] {
                if let Some(&(_, map, size, _)) =
                    suite.matchups().iter().find(|&&(s, _, _, _)| s == seed)
                {
                    return Some((map, size));
                }
            }
        }
        for suite in [Self::Mini, Self::Fast, Self::Full, Self::Val] {
            if let Some(&(_, map, size, _)) =
                suite.matchups().iter().find(|&&(s, _, _, _)| s == seed)
            {
                return Some((map, size));
            }
        }
        None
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
            passive_income: defaults().economy.passive_income,
            max_ticks: 18 * 60 * SIM_TICK_HZ, // 18 minutes game time at 20 Hz = 21600 ticks
            difficulty: BotDifficulty::Hard,
        }
    }
}

pub fn parse_map(s: &str) -> Result<MapId, String> {
    MapId::from_id(s).ok_or_else(|| {
        let ids = MapId::ALL.map(MapId::id).join(", ");
        format!("Unknown map '{s}'. Expected: {ids}")
    })
}

/// Runs a single self-play match between `spec_a` and `spec_b` with independent 80 APM enforcement.
pub fn run_single_match(
    spec_a: &BotSpec,
    spec_b: &BotSpec,
    seed: u64,
    map: MapId,
    map_size: u32,
    swapped: bool,
    opts: &RunOptions,
) -> MatchReport {
    let mut cfg =
        MatchConfig::symmetric_sized(seed, opts.mode.player_count(), 2, map_size, map_size);
    cfg.map = map;
    cfg.passive_income_per_sec = opts.passive_income;

    let team_a_id: u8 = if swapped { 1 } else { 0 };
    let team_b_id: u8 = if swapped { 0 } else { 1 };

    let mut world = World::new_match(cfg.clone());
    let mut bots: Vec<Box<dyn CompetitorBot>> = cfg
        .players
        .iter()
        .map(|p| {
            let spec = if p.team_id == team_a_id {
                spec_a
            } else {
                spec_b
            };
            spec.instantiate(p.player_id, p.team_id, opts.difficulty)
        })
        .collect();

    // Independent Arena-level 80 APM enforcer per player slot!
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
    let mut derricks_captured = [0u32; 2];
    let mut derrick_held_secs = [0.0_f32; 2];
    let mut derrick_bonus_credits = [0.0_f32; 2];
    let players_per_team = (cfg.players.len() / 2).max(1) as f32;
    let mut derrick_prev_team: std::collections::BTreeMap<u32, u8> = (0..world.buildings.len())
        .filter(|&bi| world.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
        .map(|bi| (world.buildings.ids[bi], world.buildings.team[bi]))
        .collect();
    let mut timelines: [Vec<TimelinePoint>; 2] = [Vec::new(), Vec::new()];
    let mut thought_filters = vec![ThoughtFilter::default(); cfg.players.len()];
    let mut thoughts: [Vec<LoggedThought>; 2] = [Vec::new(), Vec::new()];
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
            bot.hear(&ObservedNoise::all_from_world(&world, tid));
            let raw_cmds = bot.think_observation(&obs);
            let thought = bot.take_thought();
            if let Some(thought) = thought.and_then(|t| thought_filters[slot_idx].admit(tick, t)) {
                thoughts[tid as usize].push(LoggedThought {
                    player_id: pid,
                    tick,
                    thought,
                });
            }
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
            if let rts_sim::PlayerCommand::QueueUnit {
                player_id,
                building_id,
                kind,
            } = cmd
            {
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
                if bk == BuildingKind::OilDerrick {
                    let bid = world.buildings.ids[bi];
                    let prev = derrick_prev_team.insert(bid, t as u8).unwrap_or(NEUTRAL_ID);
                    if prev != t as u8 {
                        derricks_captured[t] += 1;
                        derrick_bonus_credits[t] += defaults().oil_derrick.capture_bounty;
                    }
                    derrick_held_secs[t] += 1.0;
                    derrick_bonus_credits[t] += defaults()
                        .derrick_income_per_player(players_per_team as usize)
                        * players_per_team;
                    continue;
                }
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

            if next_mark_idx < timeline_marks_sec.len()
                && sec_u >= timeline_marks_sec[next_mark_idx]
            {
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
            if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 || world.buildings.team[bi] != tid
            {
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

        let army_credits_spent = units_trained[t][0] as f32
            * UnitKind::Engineer.credit_cost() as f32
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
            derricks_captured: derricks_captured[t],
            derrick_held_secs: derrick_held_secs[t],
            derrick_bonus_credits: derrick_bonus_credits[t],
            mean_apm: mean_apm_sum / n_p,
            peak_apm,
            peak_burst,
            arena_apm_dropped: dropped,
            cmds: cmds_team[t].clone(),
            timeline: timelines[t].clone(),
            thoughts: thoughts[t].clone(),
        }
    };

    let team_a = build_team_metrics(team_a_id);
    let team_b = build_team_metrics(team_b_id);

    let side_a_won = world.winner_team().map(|w| w == team_a_id);
    let score_a = match side_a_won {
        Some(true) => 1.0,
        Some(false) => 0.0,
        None => {
            // Smooth tie-break score in [0.10, 0.90]:
            // 50% material (buildings HP + army value + scrap)
            // + 50% midfield control (derrick hold time + alive unit value near map center).
            let pow_a = team_a.final_bldg_hp * 0.45
                + team_a.final_army_value * 1.4
                + team_a.scrap_collected as f32 * 0.3;
            let pow_b = team_b.final_bldg_hp * 0.45
                + team_b.final_army_value * 1.4
                + team_b.scrap_collected as f32 * 0.3;
            let mat_frac = (pow_a / (pow_a + pow_b).max(1.0)).clamp(0.0, 1.0);

            let ctrl_a =
                team_a.derrick_held_secs * 10.0 + midfield_unit_value(&world, team_a_id);
            let ctrl_b =
                team_b.derrick_held_secs * 10.0 + midfield_unit_value(&world, team_b_id);
            let ctrl_total = ctrl_a + ctrl_b;
            let ctrl_frac = if ctrl_total > 0.0 {
                (ctrl_a / ctrl_total).clamp(0.0, 1.0)
            } else {
                0.5
            };

            let frac = (0.50 * mat_frac + 0.50 * ctrl_frac).clamp(0.0, 1.0);
            0.10 + 0.80 * frac
        }
    };

    MatchReport {
        seed,
        map: map.id().to_string(),
        map_size,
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

/// Computes the midfield-control weight in `[0.0, 1.0]` for a unit position relative to map center.
///
/// Full credit (`1.0`) inside `0.25 * span` of center, tapering linearly to `0.0` at `0.40 * span`
/// so passive armies camped inside a home base earn zero midfield presence.
fn midfield_weight(pos_x: f32, pos_z: f32, width: f32, height: f32) -> f32 {
    let cx = width * 0.5;
    let cz = height * 0.5;
    let span = width.min(height).max(1.0);
    let dist = (pos_x - cx).hypot(pos_z - cz);
    let inner = 0.25 * span;
    let outer = 0.40 * span;
    if dist <= inner {
        1.0
    } else if dist >= outer {
        0.0
    } else {
        1.0 - (dist - inner) / (outer - inner)
    }
}

/// Sums the credit value of a team's alive units weighted by their proximity to the map center.
fn midfield_unit_value(world: &World, team_id: u8) -> f32 {
    let w = world.terrain.width as f32;
    let h = world.terrain.height as f32;
    let mut sum = 0.0_f32;
    for ui in 0..world.units.len() {
        if (world.units.flags[ui] & UNIT_FLAG_ALIVE) == 0 || world.units.team[ui] != team_id {
            continue;
        }
        if let Some(uk) = UnitKind::from_u8(world.units.kind[ui]) {
            let wt = midfield_weight(world.units.pos_x[ui], world.units.pos_z[ui], w, h);
            sum += wt * uk.credit_cost() as f32;
        }
    }
    sum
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
        if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 || world.buildings.team[bi] != team_id
        {
            continue;
        }
        if let Some(bk) = BuildingKind::from_u8(world.buildings.kind[bi]) {
            if bk.is_production() {
                pt.prod_bldgs += 1;
                pt.prod_hp += world.buildings.hp[bi];
            } else if bk == BuildingKind::OilDerrick {
                pt.derricks = pt.derricks.saturating_add(1);
            }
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
        .map(|&(seed, map, map_size, swapped)| {
            run_single_match(spec_a, spec_b, seed, map, map_size, swapped, opts)
        })
        .collect();

    EvalSummary::from_reports(
        spec_a.label(),
        spec_b.label(),
        opts.mode.label().to_string(),
        opts.suite.label(),
        reports,
    )
}

/// Runs a single fast diagnostic match and prints chronological key events + periodic snapshots.
#[allow(clippy::too_many_arguments)]
pub fn run_trace_match(
    spec_a: &BotSpec,
    spec_b: &BotSpec,
    seed: u64,
    map: MapId,
    map_size: u32,
    swapped: bool,
    interval_sec: u32,
    opts: &RunOptions,
) {
    let mut cfg =
        MatchConfig::symmetric_sized(seed, opts.mode.player_count(), 2, map_size, map_size);
    cfg.map = map;
    cfg.passive_income_per_sec = opts.passive_income;

    let team_a_id: u8 = if swapped { 1 } else { 0 };
    let team_b_id: u8 = if swapped { 0 } else { 1 };
    let label_a = spec_a.label();
    let label_b = spec_b.label();
    let side_tag = |tid: u8| -> &'static str {
        if tid == team_a_id {
            "A"
        } else {
            "B"
        }
    };
    let side_name = |tid: u8| -> &str {
        if tid == team_a_id {
            &label_a
        } else {
            &label_b
        }
    };

    let mut world = World::new_match(cfg.clone());
    let mut bots: Vec<Box<dyn CompetitorBot>> = cfg
        .players
        .iter()
        .map(|p| {
            let spec = if p.team_id == team_a_id {
                spec_a
            } else {
                spec_b
            };
            spec.instantiate(p.player_id, p.team_id, opts.difficulty)
        })
        .collect();
    let mut apm_enforcers: Vec<ApmLimiter> = vec![ApmLimiter::default(); cfg.players.len()];
    let mut thought_filters = vec![ThoughtFilter::default(); cfg.players.len()];
    let mut cmds_team: [CommandBreakdown; 2] = Default::default();

    let mut derrick_prev: std::collections::BTreeMap<u32, u8> = (0..world.buildings.len())
        .filter(|&bi| world.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
        .map(|bi| (world.buildings.ids[bi], world.buildings.team[bi]))
        .collect();
    let mut known_prod: std::collections::BTreeMap<u32, (u8, BuildingKind, bool)> =
        std::collections::BTreeMap::new();
    let mut events: Vec<String> = Vec::new();
    let step_sec = interval_sec.max(10);

    println!("================================================================================");
    println!(
        "MATCH TRACE: {} (A, team {}) vs {} (B, team {}) | seed={} map={} {}x{} mode={}",
        label_a,
        team_a_id,
        label_b,
        team_b_id,
        seed,
        map.id(),
        map_size,
        map_size,
        opts.mode.label()
    );
    println!("--------------------------------------------------------------------------------");

    for _ in 0..opts.max_ticks {
        let tick = world.tick;
        let mut all_admitted = Vec::new();
        for (slot_idx, bot) in bots.iter_mut().enumerate() {
            let obs = BotObservation::from_world(&world, bot.player_id(), bot.team_id());
            bot.hear(&ObservedNoise::all_from_world(&world, bot.team_id()));
            for cmd in bot.think_observation(&obs) {
                if apm_enforcers[slot_idx].try_consume(tick) {
                    let t = bot.team_id() as usize;
                    if t < 2 {
                        cmds_team[t].record(&cmd);
                        let sec_u = tick / SIM_TICK_HZ;
                        match &cmd {
                            rts_sim::PlayerCommand::ArtilleryCall { x, z, .. } => {
                                events.push(format!(
                                    "  t={:4}s | [ARTY   ] {} ({}) called Artillery at ({:.0},{:.0})",
                                    sec_u, side_tag(t as u8), side_name(t as u8), x, z
                                ));
                            }
                            rts_sim::PlayerCommand::SmokeCall { x, z, .. } => {
                                events.push(format!(
                                    "  t={:4}s | [SMOKE  ] {} ({}) called Smoke at ({:.0},{:.0})",
                                    sec_u,
                                    side_tag(t as u8),
                                    side_name(t as u8),
                                    x,
                                    z
                                ));
                            }
                            _ => {}
                        }
                    }
                    all_admitted.push(cmd);
                }
            }
            let thought = bot.take_thought();
            if let Some(thought) = thought.and_then(|t| thought_filters[slot_idx].admit(tick, t)) {
                let label = if thought.is_shift {
                    "SHIFT  "
                } else {
                    "MUSING "
                };
                events.push(format!(
                    "  t={:4}s | [{label}] {} ({}) {}",
                    tick / SIM_TICK_HZ,
                    side_tag(bot.team_id()),
                    side_name(bot.team_id()),
                    LoggedThought {
                        player_id: bot.player_id(),
                        tick,
                        thought
                    }
                ));
            }
        }
        for cmd in all_admitted {
            world.apply_player_command(cmd);
        }
        world.step();

        if world.tick.is_multiple_of(SIM_TICK_HZ) {
            let sec_u = world.tick / SIM_TICK_HZ;
            let mut alive_prod = std::collections::BTreeSet::new();
            for bi in 0..world.buildings.len() {
                if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                    continue;
                }
                let bid = world.buildings.ids[bi];
                let t = world.buildings.team[bi];
                let Some(bk) = BuildingKind::from_u8(world.buildings.kind[bi]) else {
                    continue;
                };
                if bk == BuildingKind::OilDerrick {
                    let prev = derrick_prev.insert(bid, t).unwrap_or(NEUTRAL_ID);
                    if prev != t && t < 2 {
                        events.push(format!(
                            "  t={:4}s | [DERRICK] {} ({}) captured Derrick #{} at ({:.0},{:.0})",
                            sec_u,
                            side_tag(t),
                            side_name(t),
                            bid,
                            world.buildings.pos_x[bi],
                            world.buildings.pos_z[bi]
                        ));
                    }
                } else if bk.is_production() && t < 2 {
                    alive_prod.insert(bid);
                    let complete = (world.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0;
                    match known_prod.get_mut(&bid) {
                        None => {
                            known_prod.insert(bid, (t, bk, complete));
                            let status = if complete { "completed" } else { "started" };
                            events.push(format!(
                                "  t={:4}s | [BUILD  ] {} ({}) {} {:?} #{} at ({:.0},{:.0})",
                                sec_u,
                                side_tag(t),
                                side_name(t),
                                status,
                                bk,
                                bid,
                                world.buildings.pos_x[bi],
                                world.buildings.pos_z[bi]
                            ));
                        }
                        Some((_, _, was_done)) if !*was_done && complete => {
                            *was_done = true;
                            events.push(format!(
                                "  t={:4}s | [FINISH ] {} ({}) completed {:?} #{}",
                                sec_u,
                                side_tag(t),
                                side_name(t),
                                bk,
                                bid
                            ));
                        }
                        _ => {}
                    }
                }
            }
            let dead_ids: Vec<u32> = known_prod
                .keys()
                .copied()
                .filter(|id| !alive_prod.contains(id))
                .collect();
            for bid in dead_ids {
                if let Some((t, bk, _)) = known_prod.remove(&bid) {
                    events.push(format!(
                        "  t={:4}s | [DESTROY] {} ({}) lost {:?} #{}",
                        sec_u,
                        side_tag(t),
                        side_name(t),
                        bk,
                        bid
                    ));
                }
            }

            if sec_u > 0 && sec_u.is_multiple_of(step_sec) {
                let pa = capture_timeline(&world, team_a_id, sec_u);
                let pb = capture_timeline(&world, team_b_id, sec_u);
                let apm_a = apm_enforcers
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| cfg.players[*i].team_id == team_a_id)
                    .map(|(_, a)| a.mean_apm(world.tick.max(1)))
                    .sum::<f32>()
                    / (cfg.players.len() / 2).max(1) as f32;
                let apm_b = apm_enforcers
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| cfg.players[*i].team_id == team_b_id)
                    .map(|(_, a)| a.mean_apm(world.tick.max(1)))
                    .sum::<f32>()
                    / (cfg.players.len() / 2).max(1) as f32;
                println!(
                    "  t={:4}s | A: cr={:5.0} b={}({:5.0}hp) E/I/T/H={}/{}/{}/{} d={} scr={:4} apm={:4.0} | B: cr={:5.0} b={}({:5.0}hp) E/I/T/H={}/{}/{}/{} d={} scr={:4} apm={:4.0}",
                    sec_u,
                    pa.credits, pa.prod_bldgs, pa.prod_hp, pa.eng, pa.inf, pa.tank, pa.heli, pa.derricks, pa.scrap_collected, apm_a,
                    pb.credits, pb.prod_bldgs, pb.prod_hp, pb.eng, pb.inf, pb.tank, pb.heli, pb.derricks, pb.scrap_collected, apm_b,
                );
            }
        }

        if world.winner_team().is_some() {
            break;
        }
    }

    let final_sec = world.tick / SIM_TICK_HZ;
    let pa = capture_timeline(&world, team_a_id, final_sec);
    let pb = capture_timeline(&world, team_b_id, final_sec);
    let outcome = match world.winner_team() {
        Some(w) if w == team_a_id => format!("WINNER: A ({label_a}) at t={final_sec}s"),
        Some(_) => format!("WINNER: B ({label_b}) at t={final_sec}s"),
        None => format!("TIMEOUT at t={final_sec}s"),
    };
    println!("--------------------------------------------------------------------------------");
    println!(
        "  END t={:4}s | {} | A: b={}({:.0}hp) E/I/T/H={}/{}/{}/{} d={} scr={} | B: b={}({:.0}hp) E/I/T/H={}/{}/{}/{} d={} scr={}",
        final_sec, outcome,
        pa.prod_bldgs, pa.prod_hp, pa.eng, pa.inf, pa.tank, pa.heli, pa.derricks, pa.scrap_collected,
        pb.prod_bldgs, pb.prod_hp, pb.eng, pb.inf, pb.tank, pb.heli, pb.derricks, pb.scrap_collected,
    );
    let ca = &cmds_team[team_a_id as usize];
    let cb = &cmds_team[team_b_id as usize];
    println!(
        "  Cmds A (tot={}): Mov={} Form={} Atk={} Q={} Bld={} Rep={} Scr={} Frt={} Gar={} Rel={} | Arty={} Smk={} Dock={} FldR={} HF={} Ping={}",
        ca.total(), ca.move_cmd, ca.formation_move, ca.attack_entity, ca.queue_unit,
        ca.build_order, ca.repair_assist, ca.collect_scrap, ca.fortify, ca.garrison, ca.heli_reload,
        ca.artillery_call, ca.smoke_call, ca.repair_at_building, ca.repair_unit, ca.hold_fire, ca.map_ping
    );
    println!(
        "  Cmds B (tot={}): Mov={} Form={} Atk={} Q={} Bld={} Rep={} Scr={} Frt={} Gar={} Rel={} | Arty={} Smk={} Dock={} FldR={} HF={} Ping={}",
        cb.total(), cb.move_cmd, cb.formation_move, cb.attack_entity, cb.queue_unit,
        cb.build_order, cb.repair_assist, cb.collect_scrap, cb.fortify, cb.garrison, cb.heli_reload,
        cb.artillery_call, cb.smoke_call, cb.repair_at_building, cb.repair_unit, cb.hold_fire, cb.map_ping
    );
    println!("--------------------------------------------------------------------------------");
    println!("KEY EVENTS ({}):", events.len());
    for ev in &events {
        println!("{ev}");
    }
    println!("================================================================================");
}

#[cfg(test)]
mod tests {
    use super::midfield_weight;

    #[test]
    fn midfield_weight_rewards_center_and_zeroes_home_base() {
        let (w, h) = (100.0, 100.0);
        assert_eq!(midfield_weight(50.0, 50.0, w, h), 1.0);
        assert_eq!(midfield_weight(75.0, 50.0, w, h), 1.0); // 0.25 * span
        let mid = midfield_weight(82.5, 50.0, w, h); // halfway between 0.25 and 0.40
        assert!((mid - 0.5).abs() < 1e-4, "expected 0.5, got {mid}");
        assert_eq!(midfield_weight(90.0, 50.0, w, h), 0.0); // 0.40 * span
        assert_eq!(midfield_weight(5.0, 5.0, w, h), 0.0); // corner / home base
    }
}
