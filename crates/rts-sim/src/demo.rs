//! Phase 0 deterministic demo world generator (preserved for benchmarks & 2,000-unit stress tests).

use std::f32::consts::TAU;

use crate::sim::World;
use crate::soa::UnitSpawn;
use crate::terrain::generate_procedural_map_with_features;
use crate::types::{
    BuildingKind, MapBiome, Rng, TerrainCell, UnitKind, BLDG_FLAG_PRODUCING,
    BLDG_FLAG_RELOADING_HELI, DEFAULT_MAP_HEIGHT, DEFAULT_MAP_WIDTH, HELI_HOVER_ALTITUDE,
    HELI_MAX_ROCKETS, NEUTRAL_ID, UNIT_FLAG_FORTIFIED, UNIT_FLAG_LOW_AMMO, UNIT_FLAG_STEALTH,
    UNIT_FLAG_WORKING,
};

/// Generates a complete Phase 0 demo [`World`] with `unit_count` units on a 256x256 map.
pub fn generate_phase0_demo(seed: u64, unit_count: usize) -> World {
    let mut rng = Rng::new(seed);
    let (terrain, meta, features) = generate_procedural_map_with_features(
        seed,
        DEFAULT_MAP_WIDTH,
        DEFAULT_MAP_HEIGHT,
        2,
        MapBiome::TemperateTown,
    );
    let mut world = World::new(terrain, unit_count.max(64));
    world.demo_mode = true;
    world.fow.omniscient_override = true;
    world.map_metadata = Some(meta);
    world.map_features = features;

    spawn_team_bases(&mut world);
    spawn_civilian_towns(&mut world);
    spawn_battlefield_scrap(&mut world, &mut rng);
    spawn_demo_units(&mut world, unit_count, &mut rng);

    world
}

fn spawn_team_bases(world: &mut World) {
    // Team 0 (SW base, players 0..3)
    let team0_buildings: &[(BuildingKind, u8, f32, f32, f32, u16)] = &[
        (BuildingKind::Barracks, 0, 36.0, 218.0, 1.0, BLDG_FLAG_PRODUCING),
        (BuildingKind::Barracks, 1, 52.0, 224.0, 1.0, 0),
        (BuildingKind::Factory, 0, 42.0, 204.0, 1.0, BLDG_FLAG_PRODUCING),
        (BuildingKind::Factory, 2, 58.0, 212.0, 1.0, 0),
        (BuildingKind::Helipad, 1, 28.0, 204.0, 1.0, BLDG_FLAG_RELOADING_HELI),
        (BuildingKind::Helipad, 3, 30.0, 192.0, 1.0, 0),
        // Forward expansion Barracks (under construction)
        (BuildingKind::Barracks, 2, 82.0, 174.0, 0.72, 0),
    ];

    // Team 1 (NE base, players 4..7 — mirrored across center 256 - x, 256 - z)
    let team1_buildings: &[(BuildingKind, u8, f32, f32, f32, u16)] = &[
        (BuildingKind::Barracks, 4, 220.0, 38.0, 1.0, BLDG_FLAG_PRODUCING),
        (BuildingKind::Barracks, 5, 204.0, 32.0, 1.0, 0),
        (BuildingKind::Factory, 4, 214.0, 52.0, 1.0, BLDG_FLAG_PRODUCING),
        (BuildingKind::Factory, 6, 198.0, 44.0, 1.0, 0),
        (BuildingKind::Helipad, 5, 228.0, 52.0, 1.0, BLDG_FLAG_RELOADING_HELI),
        (BuildingKind::Helipad, 7, 226.0, 64.0, 1.0, 0),
        // Forward expansion Barracks (under construction)
        (BuildingKind::Barracks, 6, 174.0, 82.0, 0.85, 0),
    ];

    for &(kind, owner, x, z, progress, flags) in team0_buildings {
        let y = world.terrain.sample_height(x, z);
        let id = world.alloc_entity_id();
        world
            .buildings
            .spawn(id, kind, 0, owner, x, y, z, progress, flags);
    }

    for &(kind, owner, x, z, progress, flags) in team1_buildings {
        let y = world.terrain.sample_height(x, z);
        let id = world.alloc_entity_id();
        world
            .buildings
            .spawn(id, kind, 1, owner, x, y, z, progress, flags);
    }
}

fn spawn_civilian_towns(world: &mut World) {
    let civ_sites: &[(BuildingKind, f32, f32)] = &[
        (BuildingKind::CivilianLarge, 114.0, 134.0),
        (BuildingKind::CivilianSmall, 108.0, 128.0),
        (BuildingKind::CivilianSmall, 119.0, 142.0),
        (BuildingKind::CivilianSmall, 110.0, 144.0),
        (BuildingKind::CivilianLarge, 104.0, 138.0),
        (BuildingKind::CivilianLarge, 142.0, 122.0),
        (BuildingKind::CivilianSmall, 148.0, 128.0),
        (BuildingKind::CivilianSmall, 137.0, 114.0),
        (BuildingKind::CivilianSmall, 146.0, 112.0),
        (BuildingKind::CivilianLarge, 152.0, 118.0),
        (BuildingKind::CivilianSmall, 66.0, 86.0),
        (BuildingKind::CivilianSmall, 86.0, 66.0),
        (BuildingKind::CivilianLarge, 78.0, 56.0),
        (BuildingKind::CivilianSmall, 190.0, 170.0),
        (BuildingKind::CivilianSmall, 170.0, 190.0),
        (BuildingKind::CivilianLarge, 178.0, 200.0),
    ];

    for &(kind, x, z) in civ_sites {
        let (px, pz) = world.terrain.find_nearest_passable(UnitKind::Tank, x, z, 8);
        let y = world.terrain.sample_height(px, pz);
        let id = world.alloc_entity_id();
        world
            .buildings
            .spawn(id, kind, NEUTRAL_ID, NEUTRAL_ID, px, y, pz, 1.0, 0);
    }
}

fn spawn_battlefield_scrap(world: &mut World, rng: &mut Rng) {
    let zones: &[(f32, f32, f32)] = &[
        (120.0, 136.0, 16.0),
        (136.0, 120.0, 16.0),
        (74.0, 74.0, 14.0),
        (182.0, 182.0, 14.0),
        (102.0, 154.0, 12.0),
        (154.0, 102.0, 12.0),
    ];

    let kinds = [
        UnitKind::Tank,
        UnitKind::Helicopter,
        UnitKind::Infantry,
        UnitKind::Tank,
        UnitKind::Engineer,
    ];

    for (z_idx, &(cx, cz, radius)) in zones.iter().enumerate() {
        for n in 0..8 {
            let angle = rng.range_f32(0.0, TAU);
            let dist = rng.range_f32(2.0, radius);
            let raw_x = cx + angle.cos() * dist;
            let raw_z = cz + angle.sin() * dist;
            let (px, pz) = world
                .terrain
                .find_nearest_passable(UnitKind::Infantry, raw_x, raw_z, 10);
            let py = world.terrain.sample_height(px, pz);
            let rot = rng.range_f32(0.0, TAU);
            let src_kind = kinds[(z_idx + n) % kinds.len()];
            let id = world.alloc_entity_id();
            world.scrap.spawn(id, px, py, pz, rot, src_kind);
        }
    }
}

fn spawn_demo_units(world: &mut World, unit_count: usize, rng: &mut Rng) {
    for i in 0..unit_count {
        let team = (i & 1) as u8;
        let owner = team * 4 + ((i / 2) % 4) as u8;

        let bucket = (i / 2) % 100;
        let kind = if bucket < 12 {
            UnitKind::Engineer
        } else if bucket < 54 {
            UnitKind::Infantry
        } else if bucket < 84 {
            UnitKind::Tank
        } else {
            UnitKind::Helicopter
        };

        let (spawn_cx, spawn_cz, spread) = match (team, kind) {
            (0, UnitKind::Engineer) => (64.0, 192.0, 32.0),
            (1, UnitKind::Engineer) => (192.0, 64.0, 32.0),
            (0, UnitKind::Infantry) => match i % 3 {
                0 => (96.0, 152.0, 34.0),
                1 => (74.0, 114.0, 26.0),
                _ => (142.0, 184.0, 26.0),
            },
            (1, UnitKind::Infantry) => match i % 3 {
                0 => (160.0, 104.0, 34.0),
                1 => (182.0, 142.0, 26.0),
                _ => (114.0, 72.0, 26.0),
            },
            (0, UnitKind::Tank) => match i % 3 {
                0 => (88.0, 168.0, 34.0),
                1 => (62.0, 140.0, 24.0),
                _ => (118.0, 196.0, 24.0),
            },
            (1, UnitKind::Tank) => match i % 3 {
                0 => (168.0, 88.0, 34.0),
                1 => (194.0, 116.0, 24.0),
                _ => (138.0, 60.0, 24.0),
            },
            (0, UnitKind::Helicopter) => (96.0, 160.0, 58.0),
            (1, UnitKind::Helicopter) => (160.0, 96.0, 58.0),
            _ => (128.0, 128.0, 60.0),
        };

        let a = rng.range_f32(0.0, TAU);
        let r = rng.range_f32(0.0, spread).sqrt() * spread.sqrt();
        let raw_x = (spawn_cx + a.cos() * r).clamp(4.0, world.terrain.width as f32 - 4.0);
        let raw_z = (spawn_cz + a.sin() * r).clamp(4.0, world.terrain.height as f32 - 4.0);

        let (px, pz) = if kind.is_air() {
            (raw_x, raw_z)
        } else {
            world.terrain.find_nearest_passable(kind, raw_x, raw_z, 18)
        };

        let ground_y = world.terrain.sample_height(px, pz);
        let py = if kind.is_air() {
            ground_y.max(0.0) + HELI_HOVER_ALTITUDE
        } else {
            ground_y
        };

        let (tx, tz) = pick_initial_target(world, team, kind, px, pz, rng);
        let heading = (tz - pz).atan2(tx - px);

        let mut extra_flags = 0u32;
        let mut rocket_count = 0u8;

        match kind {
            UnitKind::Infantry => {
                if (i / 2) % 11 == 0 {
                    extra_flags |= UNIT_FLAG_FORTIFIED;
                }
                if world.terrain.cell_at_world(px, pz) == TerrainCell::Forest {
                    extra_flags |= UNIT_FLAG_STEALTH;
                }
            }
            UnitKind::Engineer => {
                if (i / 2) % 4 == 0 {
                    extra_flags |= UNIT_FLAG_WORKING;
                }
            }
            UnitKind::Helicopter => {
                rocket_count = ((i / 2) % ((HELI_MAX_ROCKETS as usize) + 1)) as u8;
                if rocket_count == 0 {
                    extra_flags |= UNIT_FLAG_LOW_AMMO;
                }
            }
            UnitKind::Tank => {}
        }

        let id = world.alloc_entity_id();
        let phase = rng.range_f32(0.0, TAU);
        world.units.spawn(UnitSpawn {
            id,
            kind,
            team,
            owner,
            pos_x: px,
            pos_y: py,
            pos_z: pz,
            heading,
            target_x: tx,
            target_z: tz,
            rocket_count,
            extra_flags,
            phase,
        });
    }
}

fn pick_initial_target(
    world: &World,
    team: u8,
    kind: UnitKind,
    px: f32,
    pz: f32,
    rng: &mut Rng,
) -> (f32, f32) {
    let waypoints: &[(f32, f32)] = match (team, kind) {
        (0, UnitKind::Engineer) => &[
            (58.0, 206.0),
            (84.0, 174.0),
            (108.0, 148.0),
            (46.0, 212.0),
        ],
        (1, UnitKind::Engineer) => &[
            (198.0, 50.0),
            (172.0, 82.0),
            (148.0, 108.0),
            (210.0, 44.0),
        ],
        (0, _) => &[
            (126.0, 130.0),
            (78.0, 78.0),
            (178.0, 178.0),
            (116.0, 140.0),
            (144.0, 112.0),
        ],
        _ => &[
            (130.0, 126.0),
            (78.0, 78.0),
            (178.0, 178.0),
            (140.0, 116.0),
            (112.0, 144.0),
        ],
    };

    let idx = (rng.next_u32() as usize) % waypoints.len();
    let (wx, wz) = waypoints[idx];
    let jitter_x = rng.range_f32(-18.0, 18.0);
    let jitter_z = rng.range_f32(-18.0, 18.0);
    let raw_x = (wx + jitter_x).clamp(6.0, world.terrain.width as f32 - 6.0);
    let raw_z = (wz + jitter_z).clamp(6.0, world.terrain.height as f32 - 6.0);

    if kind.is_air() {
        (raw_x, raw_z)
    } else {
        let candidate = world.terrain.find_nearest_passable(kind, raw_x, raw_z, 12);
        if ((candidate.0 - px).powi(2) + (candidate.1 - pz).powi(2)) < 9.0 {
            world.terrain.find_nearest_passable(kind, 128.0, 128.0, 16)
        } else {
            candidate
        }
    }
}
