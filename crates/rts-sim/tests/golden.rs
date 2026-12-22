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
use rts_sim::types::{Rng, SIM_FLAG_PARALLEL};
use rts_sim::{
    BuildingKind, CommandType, DoubleBufferedSnapshots, MapBiome, MapPingKind, MatchConfig,
    PlayerCommand, SimCommand, UnitKind, World, SCENARIO_NAMES,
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

/// A match with bases, armies, civilian buildings and derricks all within reach of each other,
/// so that random orders find something to act on.
fn crowded_match(seed: u64, players: u8, teams: u8) -> World {
    let mut cfg = MatchConfig::symmetric_sized(seed, players, teams, 192, 192);
    cfg.starting_credits = 30_000.0;
    let mut w = World::new_match(cfg);
    let mut rng = Rng::new(seed);
    for p in 0..players {
        let team = p % teams;
        let (hx, hz) = home(p, players);
        for kind in [
            BuildingKind::Barracks,
            BuildingKind::Factory,
            BuildingKind::Helipad,
        ] {
            let site = (0..400)
                .map(|_| (jitter(&mut rng, hx, 26.0), jitter(&mut rng, hz, 26.0)))
                .find(|&(x, z)| w.can_place_building_at_for_team(kind, x, z, team));
            if let Some((x, z)) = site {
                w.spawn_match_building(kind, team, p, x, z, 1.0);
            }
        }
        for (kind, count) in [
            (UnitKind::Engineer, 4),
            (UnitKind::Infantry, 12),
            (UnitKind::Tank, 5),
            (UnitKind::Helicopter, 3),
        ] {
            for _ in 0..count {
                let (x, z) = (jitter(&mut rng, hx, 14.0), jitter(&mut rng, hz, 14.0));
                w.spawn_match_unit(kind, team, p, x, z, 0.0);
            }
        }
    }
    w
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
                w.scrap
                    .spawn(id, x, w.terrain.sample_height(x, z), z, 0.0, UnitKind::Tank);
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

/// Players start on a circle around the map centre.
fn home(player: u8, players: u8) -> (f32, f32) {
    let angle = f32::from(player) / f32::from(players) * std::f32::consts::TAU;
    (96.0 + 34.0 * angle.cos(), 96.0 + 34.0 * angle.sin())
}

fn jitter(rng: &mut Rng, center: f32, radius: f32) -> f32 {
    rng.range_f32(center - radius, center + radius)
}

fn pick<T: Copy>(rng: &mut Rng, items: &[T]) -> Option<T> {
    (!items.is_empty()).then(|| items[rng.next_u32() as usize % items.len()])
}

/// Command name for coverage counting. The exhaustive match makes a new command a compile error
/// here, as a reminder to add it to [`random_command`].
fn command_name(cmd: &PlayerCommand) -> &'static str {
    match cmd {
        PlayerCommand::Move { .. } => "Move",
        PlayerCommand::FormationMove { .. } => "FormationMove",
        PlayerCommand::AttackMove { .. } => "AttackMove",
        PlayerCommand::AttackEntity { .. } => "AttackEntity",
        PlayerCommand::Stop { .. } => "Stop",
        PlayerCommand::Fortify { .. } => "Fortify",
        PlayerCommand::Garrison { .. } => "Garrison",
        PlayerCommand::Ungarrison { .. } => "Ungarrison",
        PlayerCommand::BuildOrder { .. } => "BuildOrder",
        PlayerCommand::RepairOrAssist { .. } => "RepairOrAssist",
        PlayerCommand::CollectScrap { .. } => "CollectScrap",
        PlayerCommand::EngineerAutoMode { .. } => "EngineerAutoMode",
        PlayerCommand::HelipadReload { .. } => "HelipadReload",
        PlayerCommand::QueueUnit { .. } => "QueueUnit",
        PlayerCommand::CancelQueue { .. } => "CancelQueue",
        PlayerCommand::SetRally { .. } => "SetRally",
        PlayerCommand::HoldFire { .. } => "HoldFire",
        PlayerCommand::RepairUnit { .. } => "RepairUnit",
        PlayerCommand::RepairAtBuilding { .. } => "RepairAtBuilding",
        PlayerCommand::EjectDocked { .. } => "EjectDocked",
        PlayerCommand::ArtilleryCall { .. } => "ArtilleryCall",
        PlayerCommand::SmokeCall { .. } => "SmokeCall",
        PlayerCommand::MapPing { .. } => "MapPing",
    }
}
const COMMAND_COUNT: usize = 23;

/// Builds a random order for `player_id`: usually a sensible one, sometimes naming units or
/// buildings the player does not own, which the simulation must reject.
fn random_command(w: &World, rng: &mut Rng, player_id: u8) -> PlayerCommand {
    let players = w.players.len() as u8;
    let actor = if rng.next_f32() < 0.05 {
        (player_id + 1) % players
    } else {
        player_id
    };
    let team = w.players[player_id as usize].team_id;
    let shift_queue = rng.next_f32() < 0.35;

    let some_units = |rng: &mut Rng, kind: Option<UnitKind>, chance: f32| -> Vec<u32> {
        (0..w.units.len())
            .filter(|&i| w.units.owner[i] == actor)
            .filter(|&i| kind.is_none_or(|k| w.units.kind[i] == k as u8))
            .filter(|_| rng.next_f32() < chance)
            .map(|i| w.units.ids[i])
            .collect()
    };
    let units_where = |pred: &dyn Fn(usize) -> bool| -> Vec<u32> {
        (0..w.units.len())
            .filter(|&i| pred(i))
            .map(|i| w.units.ids[i])
            .collect()
    };
    let buildings_where = |pred: &dyn Fn(BuildingKind, usize) -> bool| -> Vec<u32> {
        (0..w.buildings.len())
            .filter(|&i| pred(BuildingKind::from_u8(w.buildings.kind[i]).unwrap(), i))
            .map(|i| w.buildings.ids[i])
            .collect()
    };
    let own_building = |rng: &mut Rng| {
        pick(rng, &buildings_where(&|_, i| w.buildings.owner[i] == actor)).unwrap_or(0)
    };
    let engineers = |rng: &mut Rng| some_units(rng, Some(UnitKind::Engineer), 0.5);

    let (hx, hz) = home(player_id, players);
    let (x, z) = if rng.next_f32() < 0.6 {
        (jitter(rng, 96.0, 30.0), jitter(rng, 96.0, 30.0))
    } else {
        (jitter(rng, hx, 24.0), jitter(rng, hz, 24.0))
    };

    match rng.next_u32() as usize % COMMAND_COUNT {
        0 => PlayerCommand::Move {
            player_id,
            unit_ids: some_units(rng, None, 0.3),
            x,
            z,
            shift_queue,
        },
        1 => PlayerCommand::FormationMove {
            player_id,
            unit_ids: some_units(rng, None, 0.5),
            center_x: x,
            center_z: z,
            facing_rad: rng.range_f32(-3.1, 3.1),
            spacing: rng.range_f32(-3.0, 3.0),
            shift_queue,
        },
        2 => PlayerCommand::AttackMove {
            player_id,
            unit_ids: some_units(rng, None, 0.4),
            x,
            z,
            shift_queue,
        },
        3 => {
            let mut targets = units_where(&|i| w.units.team[i] != team);
            targets.extend(buildings_where(&|_, i| w.buildings.team[i] != team));
            PlayerCommand::AttackEntity {
                player_id,
                unit_ids: some_units(rng, None, 0.3),
                target_id: pick(rng, &targets).unwrap_or(0),
                shift_queue,
            }
        }
        4 => PlayerCommand::Stop {
            player_id,
            unit_ids: some_units(rng, None, 0.1),
        },
        5 => PlayerCommand::Fortify {
            player_id,
            unit_ids: some_units(rng, Some(UnitKind::Infantry), 0.4),
            enable: pick(rng, &[None, Some(true), Some(false)]).flatten(),
            shift_queue,
        },
        6 => PlayerCommand::Garrison {
            player_id,
            unit_ids: some_units(rng, Some(UnitKind::Infantry), 0.4),
            building_id: pick(rng, &buildings_where(&|k, _| k.is_civilian())).unwrap_or(0),
            shift_queue,
        },
        7 => PlayerCommand::Ungarrison {
            player_id,
            building_id: pick(
                rng,
                &buildings_where(&|k, i| k.is_civilian() && w.buildings.garrison_count[i] > 0),
            )
            .unwrap_or(0),
        },
        8 => PlayerCommand::BuildOrder {
            player_id,
            engineer_id: engineers(rng).first().copied().unwrap_or(0),
            kind: pick(
                rng,
                &[
                    BuildingKind::Barracks,
                    BuildingKind::Factory,
                    BuildingKind::Helipad,
                ],
            )
            .unwrap(),
            x: x.round(),
            z: z.round(),
            shift_queue,
        },
        9 => PlayerCommand::RepairOrAssist {
            player_id,
            engineer_ids: engineers(rng),
            building_id: pick(rng, &buildings_where(&|_, _| true)).unwrap_or(0),
            shift_queue,
        },
        10 => PlayerCommand::CollectScrap {
            player_id,
            engineer_ids: engineers(rng),
            scrap_id: if rng.next_f32() < 0.5 {
                pick(rng, &w.scrap.ids).unwrap_or(0)
            } else {
                0
            },
            x,
            z,
            radius: rng.range_f32(4.0, 40.0),
            shift_queue,
        },
        11 => PlayerCommand::EngineerAutoMode {
            player_id,
            engineer_ids: engineers(rng),
            auto_repair: rng.next_f32() < 0.6,
            auto_reclaim: rng.next_f32() < 0.6,
            reclaim_center_x: x,
            reclaim_center_z: z,
            reclaim_radius: 24.0,
        },
        12 => PlayerCommand::HelipadReload {
            player_id,
            heli_ids: some_units(rng, Some(UnitKind::Helicopter), 0.7),
            helipad_id: if rng.next_f32() < 0.5 {
                own_building(rng)
            } else {
                0
            },
            shift_queue,
        },
        13 => PlayerCommand::QueueUnit {
            player_id,
            building_id: own_building(rng),
            kind: UnitKind::from_u8((rng.next_u32() % 4) as u8).unwrap(),
        },
        14 => PlayerCommand::CancelQueue {
            player_id,
            building_id: own_building(rng),
            slot: rng.next_u32() as usize % 3,
        },
        15 => PlayerCommand::SetRally {
            player_id,
            building_id: own_building(rng),
            x,
            z,
        },
        16 => PlayerCommand::HoldFire {
            player_id,
            unit_ids: some_units(rng, None, 0.2),
            enable: pick(rng, &[None, Some(true), Some(false), Some(false)]).flatten(),
        },
        17 => PlayerCommand::RepairUnit {
            player_id,
            engineer_ids: engineers(rng),
            unit_id: pick(
                rng,
                &units_where(&|i| w.units.owner[i] == actor && w.units.hp[i] < w.units.max_hp[i]),
            )
            .unwrap_or(0),
            shift_queue,
        },
        18 => PlayerCommand::RepairAtBuilding {
            player_id,
            unit_ids: some_units(rng, None, 0.4),
            building_id: if rng.next_f32() < 0.5 {
                own_building(rng)
            } else {
                0
            },
            shift_queue,
        },
        19 => PlayerCommand::EjectDocked {
            player_id,
            building_id: own_building(rng),
        },
        20 => PlayerCommand::ArtilleryCall { player_id, x, z },
        21 => PlayerCommand::SmokeCall { player_id, x, z },
        _ => PlayerCommand::MapPing {
            player_id,
            kind: MapPingKind::from_u8((rng.next_u32() % 4) as u8).unwrap(),
            x,
            z,
        },
    }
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
                CommandType::SetSimPaused | CommandType::ResetDemo | CommandType::StartSkirmish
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

/// One line per generated map, over sizes, team counts, biomes and seeds.
#[test]
fn golden_map_generation() {
    let biomes = [
        MapBiome::TemperateTown,
        MapBiome::DesertIndustrial,
        MapBiome::SnowyAlpine,
        MapBiome::UrbanRiver,
    ];
    let mut configs = Vec::new();
    for size in [192, 256, 320, 384] {
        for (players, teams) in [(2, 2), (3, 3), (4, 4), (32, 2), (32, 4), (8, 8)] {
            configs.push((size, players, teams, biomes[0], 1));
            configs.push((size, players, teams, biomes[3], 2));
        }
    }
    configs.extend(biomes.map(|b| (256, 2, 2, b, 3)));

    let describe = |&(size, players, teams, biome, seed): &(u32, u8, u8, MapBiome, u64)| {
        let mut cfg = MatchConfig::symmetric_sized(seed, players, teams, size, size);
        cfg.biome = biome;
        let w = World::new_match(cfg);
        format!(
            "{size} {players}p {teams}t {biome:?} seed={seed} terrain={:016x} features={:016x} \
             metadata={:016x} buildings={:016x} units={:016x}\n",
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
