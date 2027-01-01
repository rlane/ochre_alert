//! Fast, free deterministic micro-scenario drills (`rts-arena drill`).
//!
//! Lets agents benchmark opening build speed across all 3 biomes and verify combat micro
//! (10v10 Tank concave fights and urban spotter/garrison skirmishes) in ~1–3 seconds
//! without consuming full-match eval budget.

use std::f32::consts::FRAC_PI_4;

use rayon::prelude::*;
use rts_ai::plan::draw_plan;
use rts_ai::{ApmLimiter, BotDifficulty, BotObservation, CompetitorBot, ObservedNoise};
use rts_sim::types::{
    BuildingKind, MapId, MatchConfig, UnitKind, BLDG_FLAG_ALIVE, BLDG_FLAG_UNDER_CONSTRUCTION,
    SIM_TICK_DT, SIM_TICK_HZ, UNIT_FLAG_ALIVE,
};
use rts_sim::vars::DefaultStats;
use rts_sim::World;

use crate::policy::BotSpec;
use crate::runner::{audit_and_apply_command, cached_initial_world};
use crate::telemetry::CommandRejections;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrillScenario {
    All,
    OpeningSpeed,
    TankConcave,
    UrbanSkirmish,
}

impl DrillScenario {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "all" => Ok(Self::All),
            "opening" | "opening_speed" => Ok(Self::OpeningSpeed),
            "tank" | "tank_concave" | "concave" => Ok(Self::TankConcave),
            "urban" | "urban_skirmish" => Ok(Self::UrbanSkirmish),
            _ => Err(format!(
                "Unknown drill scenario '{s}'. Expected: all, opening_speed, tank_concave, urban_skirmish"
            )),
        }
    }
}

#[derive(Debug, Clone)]
struct OpeningResult {
    map: &'static str,
    first_barracks_sec: Option<f32>,
    first_factory_sec: Option<f32>,
    derricks_180s: usize,
    trained: [u32; 4],
    avg_float: f32,
    peak_apm: f32,
    rejected: u64,
}

#[derive(Debug, Clone)]
struct CombatDrillResult {
    label: String,
    swapped: bool,
    score_a: f32,
    surv_hp_a: f32,
    surv_hp_b: f32,
    tanks_a: usize,
    tanks_b: usize,
    inf_a: usize,
    inf_b: usize,
    derricks_a: usize,
    derricks_b: usize,
    rear_pct_a: f32,
    lof_pct_a: f32,
    spot_dmg_a: f32,
    rejected_a: u64,
}

#[allow(clippy::type_complexity)]
fn run_loop(
    world: &mut World,
    spec_a: &BotSpec,
    spec_b: &BotSpec,
    team_a_id: u8,
    max_ticks: u32,
) -> (
    [CommandRejections; 2],
    [[u32; 4]; 2],
    [f32; 2],
    [[Option<f32>; 2]; 2],
    [f32; 2],
) {
    let mut bots: Vec<Box<dyn CompetitorBot>> = world
        .players
        .iter()
        .map(|p| {
            let spec = if p.team_id == team_a_id {
                spec_a
            } else {
                spec_b
            };
            // Zero draws the same plan in every drill, so that results stay comparable.
            spec.instantiate(p.player_id, p.team_id, BotDifficulty::Hard, |plans| {
                draw_plan(plans, 0)
            })
            .0
        })
        .collect();
    let mut apm: Vec<ApmLimiter> = vec![ApmLimiter::default(); bots.len()];
    let mut rejs: [CommandRejections; 2] = Default::default();
    let mut trained = [[0u32; 4]; 2];
    let mut sum_cr = [0.0_f32; 2];
    let mut samples = 0u32;
    let mut first_bldg: [[Option<f32>; 2]; 2] = [[None; 2]; 2];

    for _ in 0..max_ticks {
        let tick = world.tick;
        let mut admitted = Vec::new();
        for (idx, bot) in bots.iter_mut().enumerate() {
            let obs = BotObservation::from_world(world, bot.player_id(), bot.team_id());
            bot.hear(&ObservedNoise::all_from_world(world, bot.team_id()));
            for cmd in bot.think_observation(&obs) {
                if apm[idx].try_consume(tick) {
                    admitted.push((bot.team_id() as usize, cmd));
                }
            }
        }
        for (tid, cmd) in admitted {
            audit_and_apply_command(world, cmd, &mut rejs[tid.min(1)], Some(&mut trained));
        }
        world.step();

        if world.tick.is_multiple_of(SIM_TICK_HZ) {
            samples += 1;
            let sec = world.tick as f32 * SIM_TICK_DT;
            for p in &world.players {
                if (p.team_id as usize) < 2 {
                    sum_cr[p.team_id as usize] += p.credits;
                }
            }
            for bi in 0..world.buildings.len() {
                if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                    || (world.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
                {
                    continue;
                }
                let t = world.buildings.team[bi] as usize;
                if t >= 2 {
                    continue;
                }
                match BuildingKind::from_u8(world.buildings.kind[bi]) {
                    Some(BuildingKind::Barracks) if first_bldg[t][0].is_none() => {
                        first_bldg[t][0] = Some(sec);
                    }
                    Some(BuildingKind::Factory) if first_bldg[t][1].is_none() => {
                        first_bldg[t][1] = Some(sec);
                    }
                    _ => {}
                }
            }
        }
        if world.winner_team().is_some() {
            break;
        }
    }

    for t in 0..2 {
        rejs[t].build_site_failed = world.counters.build_placements_failed[t];
        if samples > 0 {
            sum_cr[t] /= samples as f32;
        }
    }
    let mut peak_apm = [0.0_f32; 2];
    for (idx, p) in world.players.iter().enumerate() {
        let t = p.team_id as usize;
        if t < 2 {
            peak_apm[t] = peak_apm[t].max(apm[idx].peak_apm());
        }
    }
    (rejs, trained, sum_cr, first_bldg, peak_apm)
}

fn run_opening_drill(spec_a: &BotSpec, spec_b: &BotSpec) -> Vec<OpeningResult> {
    let maps = [MapId::AlpineVillage, MapId::UrbanDesert, MapId::Farmland];
    maps.par_iter()
        .with_max_len(1)
        .map(|&map| {
            let mut cfg = MatchConfig::symmetric_sized(101, 2, 2, 256, 256);
            cfg.map = map;
            let mut world = cached_initial_world(cfg);
            world.set_headless(true);
            let (rejs, trained, avg_cr, first_bldg, peak_apm) =
                run_loop(&mut world, spec_a, spec_b, 0, 180 * SIM_TICK_HZ);
            let derricks = (0..world.buildings.len())
                .filter(|&bi| {
                    (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                        && world.buildings.team[bi] == 0
                        && world.buildings.kind[bi] == BuildingKind::OilDerrick as u8
                })
                .count();
            OpeningResult {
                map: map.id(),
                first_barracks_sec: first_bldg[0][0],
                first_factory_sec: first_bldg[0][1],
                derricks_180s: derricks,
                trained: trained[0],
                avg_float: avg_cr[0],
                peak_apm: peak_apm[0],
                rejected: rejs[0].total(),
            }
        })
        .collect()
}

fn build_tank_concave_world(seed: u64) -> World {
    let mut cfg = MatchConfig::symmetric_sized(seed, 2, 2, 256, 256);
    cfg.map = MapId::AlpineVillage;
    cfg.passive_income_per_sec = 0.0;
    let mut world = cached_initial_world(cfg);
    // Remove starting engineers so bots focus purely on the 10v10 + 2-spotter engagement.
    world.units.flags.fill(0);
    world.players[0].credits = 1000.0;
    world.players[1].credits = 1000.0;

    let spawn_side = |w: &mut World,
                      team: u8,
                      bx: f32,
                      bz: f32,
                      fx: f32,
                      fz: f32,
                      ux: f32,
                      uz: f32,
                      heading: f32| {
        let (sbx, sbz) = w.terrain.find_nearest_passable(UnitKind::Tank, bx, bz, 16);
        let (sfx, sfz) = w.terrain.find_nearest_passable(UnitKind::Tank, fx, fz, 16);
        w.spawn_match_building(BuildingKind::Barracks, team, team, sbx, sbz, 1.0);
        w.spawn_match_building(BuildingKind::Factory, team, team, sfx, sfz, 1.0);
        for idx in 0..10 {
            let col = (idx % 5) as f32 - 2.0;
            let row = (idx / 5) as f32;
            let tx = ux + col * 3.6;
            let tz = uz + row * 3.6 * if team == 0 { -1.0 } else { 1.0 };
            let (px, pz) = w.terrain.find_nearest_passable(UnitKind::Tank, tx, tz, 12);
            w.spawn_match_unit(UnitKind::Tank, team, team, px, pz, heading);
        }
        for s in [-1.0_f32, 1.0] {
            let ix = ux + s * 10.0;
            let iz = uz + if team == 0 { 8.0 } else { -8.0 };
            let (px, pz) = w
                .terrain
                .find_nearest_passable(UnitKind::Infantry, ix, iz, 12);
            w.spawn_match_unit(UnitKind::Infantry, team, team, px, pz, heading);
        }
    };

    spawn_side(
        &mut world, 0, 52.0, 52.0, 64.0, 52.0, 102.0, 102.0, FRAC_PI_4,
    );
    spawn_side(
        &mut world,
        1,
        204.0,
        204.0,
        192.0,
        204.0,
        154.0,
        154.0,
        -3.0 * FRAC_PI_4,
    );
    world.refresh_spatial_and_fow();
    world.set_headless(true);
    world
}

fn build_urban_skirmish_world(seed: u64) -> World {
    let mut cfg = MatchConfig::symmetric_sized(seed, 2, 2, 192, 192);
    cfg.map = MapId::UrbanDesert;
    cfg.passive_income_per_sec = 5.0;
    let mut world = cached_initial_world(cfg);
    world.units.flags.fill(0);
    world.players[0].credits = 1200.0;
    world.players[1].credits = 1200.0;

    let spawn_side = |w: &mut World, team: u8, anchor: f32, army: f32, heading: f32| {
        let (sbx, sbz) = w
            .terrain
            .find_nearest_passable(UnitKind::Tank, anchor, anchor, 16);
        let (sfx, sfz) = w
            .terrain
            .find_nearest_passable(UnitKind::Tank, anchor + 12.0, anchor, 16);
        w.spawn_match_building(BuildingKind::Barracks, team, team, sbx, sbz, 1.0);
        w.spawn_match_building(BuildingKind::Factory, team, team, sfx, sfz, 1.0);
        for idx in 0..6 {
            let off = (idx as f32 - 2.5) * 3.8;
            let (px, pz) = w
                .terrain
                .find_nearest_passable(UnitKind::Tank, army + off, army, 12);
            w.spawn_match_unit(UnitKind::Tank, team, team, px, pz, heading);
        }
        for idx in 0..8 {
            let off = (idx as f32 - 3.5) * 2.4;
            let fwd = if team == 0 { 8.0 } else { -8.0 };
            let (px, pz) =
                w.terrain
                    .find_nearest_passable(UnitKind::Infantry, army + off, army + fwd, 12);
            w.spawn_match_unit(UnitKind::Infantry, team, team, px, pz, heading);
        }
        for idx in 0..2 {
            let (px, pz) = w.terrain.find_nearest_passable(
                UnitKind::Engineer,
                anchor + idx as f32 * 4.0,
                anchor + 6.0,
                12,
            );
            w.spawn_match_unit(UnitKind::Engineer, team, team, px, pz, heading);
        }
    };

    spawn_side(&mut world, 0, 38.0, 68.0, FRAC_PI_4);
    spawn_side(&mut world, 1, 154.0, 124.0, -3.0 * FRAC_PI_4);
    world.refresh_spatial_and_fow();
    world.set_headless(true);
    world
}

fn score_combat_world(
    label: String,
    swapped: bool,
    world: &World,
    team_a: u8,
    rejs: &[CommandRejections; 2],
) -> CombatDrillResult {
    let ta = team_a as usize;
    let tb = 1 - ta;
    let mut hp = [0.0_f32; 2];
    let mut val = [0.0_f32; 2];
    let mut tanks = [0usize; 2];
    let mut inf = [0usize; 2];
    for ui in 0..world.units.len() {
        if (world.units.flags[ui] & UNIT_FLAG_ALIVE) == 0 {
            continue;
        }
        let t = world.units.team[ui] as usize;
        if t >= 2 {
            continue;
        }
        let frac = (world.units.hp[ui] / world.units.max_hp[ui].max(1.0)).clamp(0.0, 1.0);
        hp[t] += world.units.hp[ui];
        if let Some(uk) = UnitKind::from_u8(world.units.kind[ui]) {
            val[t] += uk.credit_cost() as f32 * (0.4 + 0.6 * frac);
            match uk {
                UnitKind::Tank => tanks[t] += 1,
                UnitKind::Infantry => inf[t] += 1,
                _ => {}
            }
        }
    }
    let mut derr = [0usize; 2];
    for bi in 0..world.buildings.len() {
        if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
            && world.buildings.kind[bi] == BuildingKind::OilDerrick as u8
        {
            let t = world.buildings.team[bi] as usize;
            if t < 2 {
                derr[t] += 1;
            }
        }
    }
    let score_a = match world.winner_team() {
        Some(w) if w == team_a => 1.0,
        Some(_) => 0.0,
        None => (val[ta] / (val[ta] + val[tb]).max(1.0)).clamp(0.0, 1.0),
    };
    let tot_dmg = world.counters.tank_dmg_front[ta]
        + world.counters.tank_dmg_side[ta]
        + world.counters.tank_dmg_rear[ta];
    let rear_pct_a = if tot_dmg > 0.0 {
        world.counters.tank_dmg_rear[ta] * 100.0 / tot_dmg
    } else {
        0.0
    };
    let lof_pct_a = if world.counters.tank_engaged_ticks[ta] > 0 {
        world.counters.tank_lof_blocked_ticks[ta] as f32 * 100.0
            / world.counters.tank_engaged_ticks[ta] as f32
    } else {
        0.0
    };

    CombatDrillResult {
        label,
        swapped,
        score_a,
        surv_hp_a: hp[ta],
        surv_hp_b: hp[tb],
        tanks_a: tanks[ta],
        tanks_b: tanks[tb],
        inf_a: inf[ta],
        inf_b: inf[tb],
        derricks_a: derr[ta],
        derricks_b: derr[tb],
        rear_pct_a,
        lof_pct_a,
        spot_dmg_a: world.counters.spotter_assisted_dmg[ta],
        rejected_a: rejs[ta].total(),
    }
}

fn run_combat_drills(
    spec_a: &BotSpec,
    spec_b: &BotSpec,
    scenario: DrillScenario,
) -> Vec<CombatDrillResult> {
    let mut jobs: Vec<(String, u64, bool, bool)> = Vec::new();
    if matches!(scenario, DrillScenario::All | DrillScenario::TankConcave) {
        for seed in [101u64, 109] {
            for swapped in [false, true] {
                jobs.push((format!("tank_concave#{seed}"), seed, swapped, true));
            }
        }
    }
    if matches!(scenario, DrillScenario::All | DrillScenario::UrbanSkirmish) {
        for swapped in [false, true] {
            jobs.push(("urban_skirmish#105".to_string(), 105, swapped, false));
        }
    }

    jobs.par_iter()
        .with_max_len(1)
        .map(|(label, seed, swapped, is_tank)| {
            let mut world = if *is_tank {
                build_tank_concave_world(*seed)
            } else {
                build_urban_skirmish_world(*seed)
            };
            let team_a = u8::from(*swapped);
            let ticks = if *is_tank {
                90 * SIM_TICK_HZ
            } else {
                120 * SIM_TICK_HZ
            };
            let (rejs, _, _, _, _) = run_loop(&mut world, spec_a, spec_b, team_a, ticks);
            score_combat_world(label.clone(), *swapped, &world, team_a, &rejs)
        })
        .collect()
}

/// Runs the selected micro-drills and prints a compact, high-signal diagnostic report.
pub fn run_drills(spec_a: &BotSpec, spec_b: &BotSpec, scenario: DrillScenario) {
    println!("================================================================================");
    println!(
        "MICRO-SCENARIO DRILLS: {} (A) vs {} (B) | scenario={scenario:?}",
        spec_a.label(),
        spec_b.label()
    );
    println!("--------------------------------------------------------------------------------");

    if matches!(scenario, DrillScenario::All | DrillScenario::OpeningSpeed) {
        let opens = run_opening_drill(spec_a, spec_b);
        println!("1. OPENING SPEED (3-min benchmark across all 3 biomes, 256x256):");
        for r in &opens {
            let brk = r
                .first_barracks_sec
                .map_or_else(|| " none".to_string(), |s| format!("{s:4.0}s"));
            let fac = r
                .first_factory_sec
                .map_or_else(|| " none".to_string(), |s| format!("{s:4.0}s"));
            println!(
                "  {:14} | Brk1={} Fac1={} Derr@180s={} | Trained E/I/T={}/{}/{} | Float={:4.0}cr APM={:4.1} Rej={}",
                r.map, brk, fac, r.derricks_180s, r.trained[0], r.trained[1], r.trained[2],
                r.avg_float, r.peak_apm, r.rejected
            );
        }
        println!(
            "--------------------------------------------------------------------------------"
        );
    }

    if matches!(
        scenario,
        DrillScenario::All | DrillScenario::TankConcave | DrillScenario::UrbanSkirmish
    ) {
        let combat = run_combat_drills(spec_a, spec_b, scenario);
        println!("2. COMBAT MICRO DRILLS (mirrored 90-120s engagements):");
        let mut sum_sc = 0.0_f32;
        for r in &combat {
            sum_sc += r.score_a;
            println!(
                "  {:18} swp={:<5} | ScA={:5.1}% | T={:2}v{:<2} I={:2}v{:<2} D={}v{} HP={:5.0}v{:<5.0} | Rear={:4.1}% LOF={:4.1}% Spot={:5.0}d Rej={}",
                r.label, r.swapped, r.score_a * 100.0,
                r.tanks_a, r.tanks_b, r.inf_a, r.inf_b, r.derricks_a, r.derricks_b,
                r.surv_hp_a, r.surv_hp_b, r.rear_pct_a, r.lof_pct_a, r.spot_dmg_a, r.rejected_a
            );
        }
        if !combat.is_empty() {
            println!(
                "  MEAN COMBAT DRILL SCORE A: {:5.1}% ({} engagements)",
                (sum_sc / combat.len() as f32) * 100.0,
                combat.len()
            );
        }
    }
    println!("================================================================================");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drill_scenarios_parse_and_construct_valid_worlds() {
        assert_eq!(DrillScenario::parse("all").unwrap(), DrillScenario::All);
        assert_eq!(
            DrillScenario::parse("opening_speed").unwrap(),
            DrillScenario::OpeningSpeed
        );
        assert_eq!(
            DrillScenario::parse("tank_concave").unwrap(),
            DrillScenario::TankConcave
        );
        assert_eq!(
            DrillScenario::parse("urban_skirmish").unwrap(),
            DrillScenario::UrbanSkirmish
        );
        assert!(DrillScenario::parse("bogus").is_err());

        let w_tank = build_tank_concave_world(101);
        let alive_tanks = (0..w_tank.units.len())
            .filter(|&i| {
                (w_tank.units.flags[i] & UNIT_FLAG_ALIVE) != 0
                    && w_tank.units.kind[i] == UnitKind::Tank as u8
            })
            .count();
        assert_eq!(alive_tanks, 20);

        let w_urban = build_urban_skirmish_world(105);
        let alive_inf = (0..w_urban.units.len())
            .filter(|&i| {
                (w_urban.units.flags[i] & UNIT_FLAG_ALIVE) != 0
                    && w_urban.units.kind[i] == UnitKind::Infantry as u8
            })
            .count();
        assert_eq!(alive_inf, 16);
    }
}
