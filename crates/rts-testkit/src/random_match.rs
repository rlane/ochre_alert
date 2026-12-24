//! Matches in which players give random orders, for tests that need a bit of everything.

use rts_sim::types::Rng;
use rts_sim::{BuildingKind, MapPingKind, MatchConfig, PlayerCommand, UnitKind, World};

/// A match with bases, armies, civilian buildings and derricks all within reach of each other,
/// so that random orders find something to act on.
pub fn crowded_match(seed: u64, players: u8, teams: u8) -> World {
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

/// Players start on a circle around the map centre.
fn home(player: u8, players: u8) -> (f32, f32) {
    let angle = f32::from(player) / f32::from(players) * std::f32::consts::TAU;
    (96.0 + 34.0 * angle.cos(), 96.0 + 34.0 * angle.sin())
}

/// A random coordinate within `radius` of `center`.
pub fn jitter(rng: &mut Rng, center: f32, radius: f32) -> f32 {
    rng.range_f32(center - radius, center + radius)
}

/// A random item, or `None` if there are none.
pub fn pick<T: Copy>(rng: &mut Rng, items: &[T]) -> Option<T> {
    (!items.is_empty()).then(|| items[rng.next_u32() as usize % items.len()])
}

/// Command name for coverage counting. The exhaustive match makes a new command a compile error
/// here, as a reminder to add it to [`random_command`].
pub fn command_name(cmd: &PlayerCommand) -> &'static str {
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
        PlayerCommand::LoadTransport { .. } => "LoadTransport",
        PlayerCommand::UnloadTransport { .. } => "UnloadTransport",
    }
}

/// How many kinds of command [`random_command`] picks from.
pub const COMMAND_COUNT: usize = 25;

/// Builds a random order for `player_id`: usually a sensible one, sometimes naming units or
/// buildings the player does not own, which the simulation must reject.
pub fn random_command(w: &World, rng: &mut Rng, player_id: u8) -> PlayerCommand {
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
        22 => PlayerCommand::LoadTransport {
            player_id,
            unit_ids: some_units(rng, None, 0.5),
            target_id: 0,
            shift_queue,
        },
        23 => PlayerCommand::UnloadTransport {
            player_id,
            unit_ids: some_units(rng, Some(UnitKind::Helicopter), 0.7),
            here: rng.next_f32() < 0.3,
            x,
            z,
            shift_queue,
        },
        _ => PlayerCommand::MapPing {
            player_id,
            kind: MapPingKind::from_u8((rng.next_u32() % 4) as u8).unwrap(),
            x,
            z,
        },
    }
}
