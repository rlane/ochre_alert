//! Golden runs: fixed inputs must keep producing exactly the committed simulation output.
//!
//! These answer "did this refactor change behaviour?". They do not say whether the behaviour is
//! right; the tests in `src/lib.rs` do that. After an intended change, regenerate with
//! `UPDATE_GOLDEN=1 cargo test -p rts-sim --test golden` and commit the files with the change.
//!
//! The serial build (`--no-default-features`) is checked against the same files.

use std::collections::BTreeMap;
use std::fmt::Write;

use rts_sim::abi::{COMMAND_STRIDE_WORDS, DEFAULT_MAX_UNITS, HDR_SIM_FLAGS};
use rts_sim::digest::digest_of;
use rts_sim::map_layout::STANDARD_LAYOUT_SEED;
use rts_sim::types::{Rng, MAP_SIZES, MAP_TEAM_COUNTS, SIM_FLAG_PARALLEL};
use rts_sim::{
    BuildingKind, CommandType, DoubleBufferedSnapshots, MapId, MatchConfig, PlayerCommand,
    SimCommand, UnitKind, World, SCENARIO_NAMES,
};
use rts_testkit::random_match::{
    command_name, crowded_match, jitter, pick, random_command, COMMAND_COUNT,
};
use rts_testkit::{assert_all_golden, check_golden};

const DIGEST_INTERVAL_TICKS: u32 = 100;

fn golden_path(name: &str) -> String {
    format!("{}/tests/golden/{name}.txt", env!("CARGO_MANIFEST_DIR"))
}

/// Runs `cases` on separate threads and checks each against its golden file.
fn check_cases(cases: Vec<(String, Box<dyn FnOnce() -> String + Send>)>) {
    assert_all_golden(std::thread::scope(|s| {
        let runs: Vec<_> = cases
            .into_iter()
            .map(|(name, run)| s.spawn(move || check_golden(golden_path(&name), &run())))
            .collect();
        runs.into_iter()
            .map(|r| r.join().unwrap())
            .collect::<Vec<_>>()
    }));
}

/// Steps `world` for `ticks`, calling `input` before each step, and logs digests as it goes.
/// Effects and render snapshots are hashed every tick, because they do not persist.
fn record(mut world: World, ticks: u32, mut input: impl FnMut(&mut World)) -> String {
    let mut snapshots = DoubleBufferedSnapshots::with_default_capacities(DEFAULT_MAX_UNITS);
    let (mut fx, mut render) = (0u64, 0u64);
    let mut log = String::new();
    for i in 1..=ticks {
        input(&mut world);
        world.step();
        fx = digest_of(&(fx, world.fx_digest()));
        snapshots.publish(&world, 0.0);
        let s = snapshots.front();
        // The header says whether this build is parallel, which must not affect the result.
        let mut header = s.header.clone();
        header[HDR_SIM_FLAGS] &= !SIM_FLAG_PARALLEL;
        render = hash_words(render, &[&header, &s.hud, &s.smoke_clouds]);
        if i % 10 == 0 {
            render = hash_words(render, &[&s.units, &s.buildings, &s.scrap, &s.projectiles]);
        }
        render = hash_words(render, &[&s.fx_events]);
        if i % DIGEST_INTERVAL_TICKS == 0 || i == ticks {
            write!(log, "tick {}", world.tick).unwrap();
            for (section, digest) in world.state_digest() {
                write!(log, " {section}={digest:016x}").unwrap();
            }
            writeln!(log, " fx={fx:016x} render={render:016x}").unwrap();
        }
    }
    writeln!(log, "{:?}", world.match_status).unwrap();
    writeln!(log, "{:#?}", world.counters).unwrap();
    log
}

fn hash_words(seed: u64, buffers: &[&Vec<u32>]) -> u64 {
    buffers.iter().flat_map(|b| b.iter()).fold(seed, |h, &w| {
        (h ^ u64::from(w))
            .wrapping_mul(0x0000_0100_0000_01b3)
            .rotate_left(5)
    })
}

#[test]
fn golden_scenarios() {
    check_cases(
        SCENARIO_NAMES
            .iter()
            .map(|&name| -> (String, Box<dyn FnOnce() -> String + Send>) {
                let run = move || record(World::new_scenario(name).unwrap(), 1000, |_| {});
                (format!("scenario_{name}"), Box::new(run))
            })
            .collect(),
    );
}

/// One player builds a base, trains and rallies units, captures a derrick, salvages and repairs.
/// Random orders interrupt engineers too often to finish any of that.
fn run_economy_match() -> String {
    let mut cfg = MatchConfig::symmetric_sized(5, 2, 2, 192, 192);
    cfg.starting_credits = 12_000.0;
    let mut w = World::new_match(cfg);
    let engineer = w.units.ids[w.units.owner.iter().position(|&o| o == 0).unwrap()];
    let ei = w.units.index_of(engineer).unwrap();
    let (ex, ez) = (w.units.pos_x[ei], w.units.pos_z[ei]);
    let by_distance = |points: Vec<(u32, f32, f32)>| {
        let near = |p: &(u32, f32, f32)| (p.1 - ex).hypot(p.2 - ez);
        points
            .into_iter()
            .min_by(|a, b| near(a).total_cmp(&near(b)))
            .unwrap()
    };
    let (derrick, dx, dz) = by_distance(
        (0..w.buildings.len())
            .filter(|&i| w.buildings.kind[i] == BuildingKind::OilDerrick as u8)
            .map(|i| {
                (
                    w.buildings.ids[i],
                    w.buildings.pos_x[i],
                    w.buildings.pos_z[i],
                )
            })
            .collect(),
    );
    let site = |w: &World, kind| {
        let sites = (0..60)
            .flat_map(|gx| (0..60).map(move |gz| (gx, gz)))
            .map(|(gx, gz)| {
                (
                    0,
                    ex.round() - 30.0 + gx as f32,
                    ez.round() - 30.0 + gz as f32,
                )
            })
            .filter(|&(_, x, z)| w.can_place_building_at_for_team(kind, x, z, 0))
            .collect();
        let (_, x, z) = by_distance(sites);
        (x, z)
    };
    let helpers: Vec<u32> = (0..3)
        .map(|i| w.spawn_match_unit(UnitKind::Engineer, 0, 0, dx - 4.0, dz + i as f32, 0.0))
        .collect();
    let own = |w: &World, kind: BuildingKind| {
        (0..w.buildings.len())
            .find(|&i| w.buildings.owner[i] == 0 && w.buildings.kind[i] == kind as u8)
            .map_or(0, |i| w.buildings.ids[i])
    };
    let units_of = |w: &World, kind: UnitKind| -> Vec<u32> {
        (0..w.units.len())
            .filter(|&i| w.units.owner[i] == 0 && w.units.kind[i] == kind as u8)
            .map(|i| w.units.ids[i])
            .collect()
    };
    let build = |w: &mut World, kind, shift_queue| {
        let (x, z) = site(w, kind);
        w.apply_player_command(PlayerCommand::BuildOrder {
            player_id: 0,
            engineer_id: engineer,
            kind,
            x,
            z,
            shift_queue,
        });
    };
    let queue = |w: &mut World, building, kind| {
        let building_id = own(w, building);
        w.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 0,
            building_id,
            kind,
        });
    };

    let log = record(w, 3200, |w| match w.tick {
        0 => {
            build(w, BuildingKind::Barracks, false);
            w.apply_player_command(PlayerCommand::Move {
                player_id: 0,
                unit_ids: vec![engineer],
                x: ex,
                z: ez,
                shift_queue: true,
            });
            w.apply_player_command(PlayerCommand::RepairOrAssist {
                player_id: 0,
                engineer_ids: helpers.clone(),
                building_id: derrick,
                shift_queue: false,
            });
        }
        700 => {
            build(w, BuildingKind::Factory, false);
            let building_id = own(w, BuildingKind::Barracks);
            let rally = PlayerCommand::SetRally {
                player_id: 0,
                building_id,
                x: ex,
                z: ez + 6.0,
            };
            w.apply_player_command(rally);
            for _ in 0..3 {
                queue(w, BuildingKind::Barracks, UnitKind::Infantry);
            }
            let cancel = PlayerCommand::CancelQueue {
                player_id: 0,
                building_id,
                slot: 1,
            };
            w.apply_player_command(cancel);
        }
        1700 => {
            queue(w, BuildingKind::Factory, UnitKind::Tank);
            queue(w, BuildingKind::Factory, UnitKind::Tank);
            // Wrecks for the engineers to salvage.
            for i in 0..3 {
                let id = w.alloc_entity_id();
                let (x, z) = (dx + 7.0, dz - 3.0 + 3.0 * i as f32);
                w.scrap.spawn(
                    id,
                    x,
                    w.terrain.sample_height(x, z),
                    z,
                    0.0,
                    UnitKind::Tank,
                    200,
                );
            }
            w.apply_player_command(PlayerCommand::CollectScrap {
                player_id: 0,
                engineer_ids: helpers.clone(),
                scrap_id: 0,
                x: dx,
                z: dz,
                radius: 24.0,
                shift_queue: false,
            });
        }
        2300 => {
            // Damage a tank and the Barracks, then repair both.
            let tanks = units_of(w, UnitKind::Tank);
            for &id in &tanks {
                let i = w.units.index_of(id).unwrap();
                w.units.hp[i] *= 0.3;
            }
            w.apply_player_command(PlayerCommand::RepairAtBuilding {
                player_id: 0,
                unit_ids: tanks,
                building_id: 0,
                shift_queue: false,
            });
            let barracks = own(w, BuildingKind::Barracks);
            let bi = w.buildings.index_of(barracks).unwrap();
            w.buildings.hp[bi] *= 0.5;
            w.apply_player_command(PlayerCommand::RepairOrAssist {
                player_id: 0,
                engineer_ids: vec![engineer],
                building_id: barracks,
                shift_queue: false,
            });
        }
        _ => {}
    });
    for never in [
        "buildings_constructed: 0,",
        "derricks_captured: 0,",
        "scrap_collected: 0,",
    ] {
        assert!(
            !log.contains(never),
            "the economy match no longer covers this: {log}"
        );
    }
    log
}

#[test]
fn golden_economy() {
    check_cases(vec![("economy".into(), Box::new(run_economy_match))]);
}

fn run_random_match(seed: u64, players: u8, teams: u8) -> String {
    let mut rng = Rng::new(seed ^ 0xC0FFEE);
    let mut issued: BTreeMap<&str, u32> = BTreeMap::new();
    let mut log = record(crowded_match(seed, players, teams), 1500, |w| {
        if w.tick % 4 == 0 {
            let player = (rng.next_u32() % u32::from(players)) as u8;
            let cmd = random_command(w, &mut rng, player);
            *issued.entry(command_name(&cmd)).or_default() += 1;
            w.apply_player_command(cmd);
        }
    });
    assert_eq!(
        issued.len(),
        COMMAND_COUNT,
        "some commands were never issued: {issued:?}"
    );
    writeln!(log, "{issued:?}").unwrap();
    log
}

/// Random orders of every kind, in 2-team and 4-team matches.
#[test]
fn golden_random_orders() {
    check_cases(vec![
        ("orders_2p".into(), Box::new(|| run_random_match(11, 2, 2))),
        (
            "orders_4p_2t".into(),
            Box::new(|| run_random_match(12, 4, 2)),
        ),
        (
            "orders_4p_4t".into(),
            Box::new(|| run_random_match(13, 4, 4)),
        ),
    ]);
}

/// Random browser commands, which go through selection and a separate decoder.
#[test]
fn golden_browser_commands() {
    let run = || {
        let mut rng = Rng::new(77);
        let mut enemy_rng = Rng::new(78);
        record(crowded_match(21, 2, 2), 1500, |w| {
            if w.tick % 10 == 1 {
                let cmd = random_command(w, &mut enemy_rng, 1);
                w.apply_player_command(cmd);
            }
            if w.tick % 4 != 0 {
                return;
            }
            let (x, z) = (jitter(&mut rng, 100.0, 34.0), jitter(&mut rng, 96.0, 30.0));
            // Alternate a box selection with an order for whatever it selected.
            let cmd_type = if w.tick % 8 == 0 {
                CommandType::SelectBox
            } else {
                CommandType::from_u32(rng.next_u32() % 31)
            };
            // These stop or replace the match under test.
            if matches!(
                cmd_type,
                CommandType::SetSimPaused | CommandType::StartSkirmish
            ) {
                return;
            }
            let own_kind = rng.next_u32() % 4;
            let target = match rng.next_u32() % 4 {
                0 => 0,
                1 => pick(&mut rng, &w.units.ids).unwrap_or(0),
                _ => pick(&mut rng, &w.buildings.ids).unwrap_or(0),
            };
            let cmd = SimCommand {
                cmd_type,
                player_id: 0,
                team_id: 0,
                flags: if cmd_type == CommandType::SelectBox {
                    0
                } else {
                    (rng.next_u32() & 0xF) as u16
                },
                target_entity_id: target,
                param0: own_kind,
                arg0: x,
                arg1: z,
                arg2: jitter(&mut rng, x, 40.0),
                arg3: jitter(&mut rng, z, 40.0),
            };
            let words: [u32; COMMAND_STRIDE_WORDS] = cmd.encode_words();
            w.apply_command(SimCommand::decode_words(words));
        })
    };
    check_cases(vec![("browser_commands".into(), Box::new(run))]);
}

/// One line per map, over sizes, team counts and seeds.
#[test]
fn golden_map_generation() {
    let mut configs = Vec::new();
    for map in MapId::ALL {
        for size in MAP_SIZES {
            for teams in MAP_TEAM_COUNTS {
                configs.push((map, size, teams * 2, teams, STANDARD_LAYOUT_SEED));
            }
        }
        configs.push((map, 256, 32, 2, 1));
        configs.push((map, 256, 32, 4, 2));
    }

    let describe = |&(map, size, players, teams, seed): &(MapId, u32, u8, u8, u64)| {
        let mut cfg = MatchConfig::symmetric_sized(seed, players, teams, size, size);
        cfg.map = map;
        let w = World::new_match(cfg);
        format!(
            "{} {size} {players}p {teams}t seed={seed} terrain={:016x} features={:016x} \
             metadata={:016x} buildings={:016x} units={:016x}\n",
            map.id(),
            digest_of(&w.terrain),
            digest_of(&w.map_features),
            digest_of(&w.map_metadata),
            digest_of(&w.buildings),
            digest_of(&w.units),
        )
    };
    let lines: Vec<String> = std::thread::scope(|s| {
        let runs: Vec<_> = configs
            .chunks(configs.len().div_ceil(4))
            .map(|chunk| s.spawn(move || chunk.iter().map(describe).collect::<String>()))
            .collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    assert_all_golden([check_golden(golden_path("map_generation"), &lines.concat())]);
}
