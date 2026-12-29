//! Eight deterministic curated playtest micro-scenarios for Ochre Alert.
//!
//! Accessible via `World::new_scenario(name)` (and `SimBridge::load_scenario(name)` in WASM)
//! for rapid, reproducible playtesting of pathing, anti-bunching, stealth/garrison ambushes,
//! helicopter reload micro, 32-player strategic zoom, and UI/HUD stress testing.

use std::f32::consts::FRAC_PI_4;

use crate::sim::World;
use crate::types::{
    BuildingKind, MatchConfig, PlayerCommand, UnitKind, BLDG_FLAG_PRODUCING, UNIT_FLAG_FORTIFIED,
    UNIT_FLAG_LOW_AMMO,
};

/// Canonical names of all built-in curated playtest scenarios.
pub const SCENARIO_NAMES: &[&str] = &[
    "opening_build",
    "bridge_pathing",
    "infantry_bridge",
    "forest_garrison_ambush",
    "heli_reload_micro",
    "strategic_zoom_32p",
    "combat_ui_stress",
    "oil_derrick_capture",
    "terrain_mechanics",
];

impl World {
    /// Constructs one of the deterministic playtest scenarios by name.
    pub fn new_scenario(name: &str) -> Result<Self, String> {
        match name {
            "opening_build" => Ok(build_opening_build()),
            "bridge_pathing" => Ok(build_bridge_pathing()),
            "infantry_bridge" => Ok(build_infantry_bridge()),
            "forest_garrison_ambush" => Ok(build_forest_garrison_ambush()),
            "heli_reload_micro" => Ok(build_heli_reload_micro()),
            "strategic_zoom_32p" => Ok(build_strategic_zoom_32p()),
            "combat_ui_stress" => Ok(build_combat_ui_stress()),
            "oil_derrick_capture" => Ok(build_oil_derrick_capture()),
            "terrain_mechanics" => Ok(build_terrain_mechanics()),
            _ => Err(format!(
                "unknown scenario '{}'; expected one of: {}",
                name,
                SCENARIO_NAMES.join(", ")
            )),
        }
    }
}

/// 1. `opening_build`: Starting Engineer + 1,500 credits near open ground, forest, and road/cliff edge.
fn build_opening_build() -> World {
    let mut world = World::new_match(MatchConfig::on_proving_ground(2));
    // Place Player 0's starting Engineer near SW plateau with clear open space + nearby forest
    if let Some(ui) = (0..world.units.len()).find(|&i| world.units.owner[i] == 0) {
        let (ex, ez) = world.terrain.find_nearest_footprint_passable(
            UnitKind::Engineer,
            54.0,
            198.0,
            UnitKind::Engineer.footprint_clearance_margin(),
            8,
        );
        world.units.pos_x[ui] = ex;
        world.units.pos_z[ui] = ez;
        world.units.pos_y[ui] = world.terrain.sample_height(ex, ez);
        world.units.target_x[ui] = ex;
        world.units.target_z[ui] = ez;
    }
    world.refresh_spatial_and_fow();
    world
}

/// 2. `bridge_pathing`: 20 Tanks + 20 Infantry per side crossing the narrow central bridge.
fn build_bridge_pathing() -> World {
    let mut world = World::new_match(MatchConfig::on_proving_ground(2));
    // Give both teams a rear Barracks so victory check stays in progress
    let (b0x, b0z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 44.0, 212.0, 8);
    let (b1x, b1z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 212.0, 44.0, 8);
    world.spawn_match_building(BuildingKind::Barracks, 0, 0, b0x, b0z, 1.0);
    world.spawn_match_building(BuildingKind::Barracks, 1, 1, b1x, b1z, 1.0);
    world.players[0].unit_cap = 120;
    world.players[1].unit_cap = 120;

    let mut t0_ids = Vec::with_capacity(40);
    let mut t1_ids = Vec::with_capacity(40);

    // Team 0: 20 Tanks (4x5 spaced grid) + 20 Infantry (4x5 spaced grid) SW of central bridge
    for idx in 0..20 {
        let col = (idx % 5) as f32;
        let row = (idx / 5) as f32;
        let tx = 96.0 + col * 3.4;
        let tz = 148.0 + row * 3.4;
        let id = world.spawn_match_unit(UnitKind::Tank, 0, 0, tx, tz, -FRAC_PI_4);
        t0_ids.push(id);
    }
    for idx in 0..20 {
        let col = (idx % 5) as f32;
        let row = (idx / 5) as f32;
        let ix = 102.0 + col * 1.9;
        let iz = 136.0 + row * 1.9;
        let id = world.spawn_match_unit(UnitKind::Infantry, 0, 0, ix, iz, -FRAC_PI_4);
        t0_ids.push(id);
    }

    // Team 1: 20 Tanks + 20 Infantry NE of central bridge advancing SW
    for idx in 0..20 {
        let col = (idx % 5) as f32;
        let row = (idx / 5) as f32;
        let tx = 146.0 + col * 3.4;
        let tz = 94.0 + row * 3.4;
        let id = world.spawn_match_unit(UnitKind::Tank, 1, 1, tx, tz, 3.0 * FRAC_PI_4);
        t1_ids.push(id);
    }
    for idx in 0..20 {
        let col = (idx % 5) as f32;
        let row = (idx / 5) as f32;
        let ix = 142.0 + col * 1.9;
        let iz = 110.0 + row * 1.9;
        let id = world.spawn_match_unit(UnitKind::Infantry, 1, 1, ix, iz, 3.0 * FRAC_PI_4);
        t1_ids.push(id);
    }

    // Order both forces to cross the central bridge (128, 128) to the opposing bank (unified Move fires while moving)
    world.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: t0_ids,
        x: 152.0,
        z: 104.0,
        shift_queue: false,
    });
    world.apply_player_command(PlayerCommand::Move {
        player_id: 1,
        unit_ids: t1_ids,
        x: 104.0,
        z: 152.0,
        shift_queue: false,
    });

    world.refresh_spatial_and_fow();
    world
}

/// 2b. `infantry_bridge`: Dedicated close-up Infantry platoon crossing the central river bridge
/// to inspect deck elevation parity, smooth ramp traversal, spacing, and guardrail clearance.
fn build_infantry_bridge() -> World {
    let mut world = World::new_match(MatchConfig::on_proving_ground(2));
    let (b0x, b0z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 44.0, 212.0, 8);
    let (b1x, b1z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 212.0, 44.0, 8);
    world.spawn_match_building(BuildingKind::Barracks, 0, 0, b0x, b0z, 1.0);
    world.spawn_match_building(BuildingKind::Barracks, 1, 1, b1x, b1z, 1.0);

    let mut squad = Vec::with_capacity(18);
    for idx in 0..18 {
        let col = (idx % 6) as f32;
        let row = (idx / 6) as f32;
        let ix = 111.0 + col * 1.75;
        let iz = 136.0 + row * 1.85;
        let id = world.spawn_match_unit(UnitKind::Infantry, 0, 0, ix, iz, -FRAC_PI_4);
        squad.push(id);
    }

    world.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: squad,
        x: 144.0,
        z: 112.0,
        shift_queue: false,
    });

    world.refresh_spatial_and_fow();
    world
}

/// 3. `forest_garrison_ambush`: Infantry in forests & civilian buildings ambushing approaching Tanks.
fn build_forest_garrison_ambush() -> World {
    let mut world = World::new_match(MatchConfig::on_proving_ground(2));
    let (b0x, b0z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 44.0, 212.0, 8);
    let (b1x, b1z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 212.0, 44.0, 8);
    world.spawn_match_building(BuildingKind::Barracks, 0, 0, b0x, b0z, 1.0);
    world.spawn_match_building(BuildingKind::Barracks, 1, 1, b1x, b1z, 1.0);

    // Find a central civilian building and stage Team 0 Infantry near it + in flanking forest (122, 174)
    let civ_bi = (0..world.buildings.len())
        .find(|&bi| {
            BuildingKind::from_u8(world.buildings.kind[bi]).is_some_and(|k| k.is_civilian())
                && world.buildings.pos_x[bi] < 126.0
        })
        .unwrap_or(0);
    let civ_id = world.buildings.ids[civ_bi];
    let cx = world.buildings.pos_x[civ_bi];
    let cz = world.buildings.pos_z[civ_bi];

    // 4 Infantry ordered to garrison the civilian building
    let mut garr_ids = Vec::new();
    for k in 0..4 {
        let id = world.spawn_match_unit(
            UnitKind::Infantry,
            0,
            0,
            cx - 3.0 + (k as f32) * 1.4,
            cz + 2.5,
            0.0,
        );
        garr_ids.push(id);
    }
    world.apply_player_command(PlayerCommand::Garrison {
        player_id: 0,
        unit_ids: garr_ids,
        building_id: civ_id,
        shift_queue: false,
    });

    // 6 Infantry ambushing from nearby forest + 4 fortified Infantry holding roadside
    for k in 0..6 {
        let fx = 82.0 + ((k % 3) as f32 - 1.0) * 2.2;
        let fz = 134.0 + ((k / 3) as f32) * 2.2;
        world.spawn_match_unit(UnitKind::Infantry, 0, 0, fx, fz, -FRAC_PI_4);
    }
    for k in 0..4 {
        let id = world.spawn_match_unit(
            UnitKind::Infantry,
            0,
            0,
            cx - 6.0 + (k as f32) * 2.2,
            cz + 6.0,
            -FRAC_PI_4,
        );
        if let Some(ui) = world.units.index_of(id) {
            world.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
        }
    }

    // Team 1 advancing column of 8 Tanks + 6 Infantry toward the civilian town
    let mut enemy_ids = Vec::new();
    for k in 0..8 {
        let tx = cx + 18.0 + ((k % 4) as f32) * 3.4;
        let tz = cz - 14.0 + ((k / 4) as f32) * 3.4;
        enemy_ids.push(world.spawn_match_unit(UnitKind::Tank, 1, 1, tx, tz, 3.0 * FRAC_PI_4));
    }
    for k in 0..6 {
        let ix = cx + 22.0 + ((k % 3) as f32) * 2.0;
        let iz = cz - 8.0 + ((k / 3) as f32) * 2.0;
        enemy_ids.push(world.spawn_match_unit(UnitKind::Infantry, 1, 1, ix, iz, 3.0 * FRAC_PI_4));
    }
    world.apply_player_command(PlayerCommand::Move {
        player_id: 1,
        unit_ids: enemy_ids,
        x: cx,
        z: cz,
        shift_queue: false,
    });

    world.refresh_spatial_and_fow();
    world
}

/// 4. `heli_reload_micro`: Helicopters with full & depleted rockets near friendly Helipads vs enemy armor/air.
fn build_heli_reload_micro() -> World {
    let mut world = World::new_match(MatchConfig::on_proving_ground(2));
    let (p1x, p1z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 62.0, 192.0, 8);
    let (p2x, p2z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 72.0, 196.0, 8);
    let (b1x, b1z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 212.0, 44.0, 8);
    world.spawn_match_building(BuildingKind::Helipad, 0, 0, p1x, p1z, 1.0);
    world.spawn_match_building(BuildingKind::Helipad, 0, 0, p2x, p2z, 1.0);
    world.spawn_match_building(BuildingKind::Helipad, 1, 1, b1x, b1z, 1.0);

    // 6 Team 0 Helicopters (3 empty needing manual reload, 3 fully loaded)
    for k in 0..6 {
        let hx = 78.0 + ((k % 3) as f32) * 4.0;
        let hz = 178.0 + ((k / 3) as f32) * 4.0;
        let id = world.spawn_match_unit(UnitKind::Helicopter, 0, 0, hx, hz, -FRAC_PI_4);
        if let Some(ui) = world.units.index_of(id) {
            if k < 3 {
                world.units.rocket_count[ui] = 0;
                world.units.flags[ui] |= UNIT_FLAG_LOW_AMMO;
            } else {
                world.units.rocket_count[ui] = world.vars.helicopter.max_rockets;
            }
        }
    }

    // Enemy 5 Tanks + 4 Helicopters approaching from central river
    let mut e_ids = Vec::new();
    for k in 0..5 {
        e_ids.push(world.spawn_match_unit(
            UnitKind::Tank,
            1,
            1,
            106.0 + (k as f32) * 3.5,
            148.0,
            3.0 * FRAC_PI_4,
        ));
    }
    for k in 0..4 {
        e_ids.push(world.spawn_match_unit(
            UnitKind::Helicopter,
            1,
            1,
            104.0 + (k as f32) * 4.0,
            158.0,
            3.0 * FRAC_PI_4,
        ));
    }
    world.apply_player_command(PlayerCommand::Move {
        player_id: 1,
        unit_ids: e_ids,
        x: 78.0,
        z: 180.0,
        shift_queue: false,
    });

    world.refresh_spatial_and_fow();
    world
}

/// 5. `strategic_zoom_32p`: Active 32-player 16v16 mid-battle across the full 256×256 map.
fn build_strategic_zoom_32p() -> World {
    let mut world = World::new_match(MatchConfig::on_proving_ground(32));

    // Give each team a full base cluster across its 16 players (Barracks, Factories, Helipads)
    for slot in 0..16u8 {
        let p0 = slot * 2;
        let p1 = slot * 2 + 1;
        let col = (slot % 4) as f32;
        let row = (slot / 4) as f32;
        let kind = match slot % 3 {
            0 => BuildingKind::Barracks,
            1 => BuildingKind::Factory,
            _ => BuildingKind::Helipad,
        };

        let (x0, z0) = world.terrain.find_nearest_passable(
            UnitKind::Tank,
            24.0 + col * 11.0,
            190.0 + row * 11.0,
            8,
        );
        world.spawn_match_building(kind, 0, p0, x0, z0, 1.0);

        let (x1, z1) = world.terrain.find_nearest_passable(
            UnitKind::Tank,
            190.0 + col * 11.0,
            24.0 + row * 11.0,
            8,
        );
        world.spawn_match_building(kind, 1, p1, x1, z1, 1.0);

        // Spawn a combined-arms task force per player heading to one of the 3 bridges
        let (bridge_x, bridge_z) = match slot % 3 {
            0 => (128.0, 128.0),
            1 => (73.0, 73.0),
            _ => (183.0, 183.0),
        };
        let mut p0_units = Vec::new();
        let mut p1_units = Vec::new();
        for u in 0..6 {
            let uk = match u {
                0 | 1 => UnitKind::Tank,
                2..=4 => UnitKind::Infantry,
                _ => UnitKind::Helicopter,
            };
            let u0 = world.spawn_match_unit(
                uk,
                0,
                p0,
                56.0 + col * 14.0 + (u as f32) * 3.2,
                162.0 + row * 10.0,
                -FRAC_PI_4,
            );
            p0_units.push(u0);
            let u1 = world.spawn_match_unit(
                uk,
                1,
                p1,
                156.0 + col * 14.0 + (u as f32) * 3.2,
                62.0 + row * 10.0,
                3.0 * FRAC_PI_4,
            );
            p1_units.push(u1);
        }
        world.apply_player_command(PlayerCommand::Move {
            player_id: p0,
            unit_ids: p0_units,
            x: bridge_x + 12.0,
            z: bridge_z - 12.0,
            shift_queue: false,
        });
        world.apply_player_command(PlayerCommand::Move {
            player_id: p1,
            unit_ids: p1_units,
            x: bridge_x - 12.0,
            z: bridge_z + 12.0,
            shift_queue: false,
        });
    }

    world.refresh_spatial_and_fow();
    world
}

/// 6. `combat_ui_stress`: Mixed selection, damaged buildings under repair, active queues, scrap, combat.
fn build_combat_ui_stress() -> World {
    let mut world = World::new_match(MatchConfig::on_proving_ground(2));
    world.players[0].credits = 2850.0;

    let (bx, bz) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 62.0, 192.0, 8);
    let (fx, fz) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 74.0, 198.0, 8);
    let (hx, hz) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 54.0, 182.0, 8);
    let (eb_x, eb_z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 210.0, 46.0, 8);

    let barrack_id = world.spawn_match_building(BuildingKind::Barracks, 0, 0, bx, bz, 1.0);
    let factory_id = world.spawn_match_building(BuildingKind::Factory, 0, 0, fx, fz, 1.0);
    let _helipad_id = world.spawn_match_building(BuildingKind::Helipad, 0, 0, hx, hz, 1.0);
    world.spawn_match_building(BuildingKind::Barracks, 1, 1, eb_x, eb_z, 1.0);

    // Damage Factory slightly & enqueue active production in Barracks + Factory
    if let Some(fi) = world.buildings.index_of(factory_id) {
        world.buildings.hp[fi] = world.buildings.max_hp[fi] * 0.62;
        world.buildings.queue[fi].items.push(UnitKind::Tank);
        world.buildings.queue[fi].progress_sec = 5.0;
        world.buildings.flags[fi] |= BLDG_FLAG_PRODUCING;
    }
    if let Some(bi) = world.buildings.index_of(barrack_id) {
        world.buildings.queue[bi].items.push(UnitKind::Infantry);
        world.buildings.queue[bi].items.push(UnitKind::Engineer);
        world.buildings.queue[bi].progress_sec = 1.8;
        world.buildings.flags[bi] |= BLDG_FLAG_PRODUCING;
    }

    // Spawn mixed Team 0 force: 2 Engineers, 6 Infantry (2 fortified), 4 Tanks, 2 Helicopters (1 low ammo)
    let eng_repair = world.spawn_match_unit(UnitKind::Engineer, 0, 0, fx - 3.5, fz, 0.0);
    let eng_scrap = world.spawn_match_unit(UnitKind::Engineer, 0, 0, bx + 6.0, bz - 4.0, 0.0);
    world.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![eng_repair],
        building_id: factory_id,
        shift_queue: false,
    });

    for k in 0..6 {
        let id = world.spawn_match_unit(
            UnitKind::Infantry,
            0,
            0,
            78.0 + (k as f32) * 2.0,
            174.0,
            -FRAC_PI_4,
        );
        if k < 2 {
            if let Some(ui) = world.units.index_of(id) {
                world.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
            }
        }
    }
    for k in 0..4 {
        world.spawn_match_unit(
            UnitKind::Tank,
            0,
            0,
            76.0 + (k as f32) * 3.4,
            180.0,
            -FRAC_PI_4,
        );
    }
    for k in 0..2 {
        let id = world.spawn_match_unit(
            UnitKind::Helicopter,
            0,
            0,
            66.0 + (k as f32) * 4.5,
            176.0,
            -FRAC_PI_4,
        );
        if k == 1 {
            if let Some(ui) = world.units.index_of(id) {
                world.units.rocket_count[ui] = 0;
                world.units.flags[ui] |= UNIT_FLAG_LOW_AMMO;
            }
        }
    }

    // Drop 4 salvageable 50% scrap piles nearby
    for k in 0..4 {
        let (sx, sz) = world.terrain.find_nearest_passable(
            UnitKind::Infantry,
            bx + 9.0 + (k as f32) * 2.8,
            bz - 8.0,
            6,
        );
        let sy = world.terrain.sample_height(sx, sz);
        let sid = world.alloc_entity_id();
        let src = if k % 2 == 0 {
            UnitKind::Tank
        } else {
            UnitKind::Helicopter
        };
        let value = world.vars.unit(src).scrap_value();
        world
            .scrap
            .spawn(sid, sx, sy, sz, (k as f32) * 0.9, src, value);
    }
    world.apply_player_command(PlayerCommand::EngineerAutoMode {
        player_id: 0,
        engineer_ids: vec![eng_scrap],
        auto_repair: false,
        auto_reclaim: true,
        reclaim_center_x: bx + 12.0,
        reclaim_center_z: bz - 8.0,
        reclaim_radius: 18.0,
    });

    // Enemy skirmish force within vision range to trigger live HP bars & combat tracers
    let mut raiders = Vec::new();
    for k in 0..3 {
        raiders.push(world.spawn_match_unit(
            UnitKind::Tank,
            1,
            1,
            96.0 + (k as f32) * 3.5,
            158.0,
            3.0 * FRAC_PI_4,
        ));
    }
    for k in 0..4 {
        raiders.push(world.spawn_match_unit(
            UnitKind::Infantry,
            1,
            1,
            94.0 + (k as f32) * 2.0,
            154.0,
            3.0 * FRAC_PI_4,
        ));
    }
    world.apply_player_command(PlayerCommand::Move {
        player_id: 1,
        unit_ids: raiders,
        x: 78.0,
        z: 176.0,
        shift_queue: false,
    });

    world.refresh_spatial_and_fow();
    world
}

/// Scenario 8 (`oil_derrick_capture`): 2v2 match (Players 0 & 2 on Team 0, Players 1 & 3 on Team 1)
/// showcasing both a walkable cliff-hilltop Oil Derrick and an off-road flank Oil Derrick,
/// with 3 Engineers ready for solo/cooperative capture, Tanks to verify indestructibility,
/// and multi-player teams so `+1 credit/s` per teammate is testable live.
fn build_oil_derrick_capture() -> World {
    let mut world = World::new_match(MatchConfig::on_proving_ground(4));
    // Rear Barracks for Team 0 & Team 1 so match stays in progress
    let (b0x, b0z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 40.0, 216.0, 8);
    let (b1x, b1z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 216.0, 40.0, 8);
    world.spawn_match_building(BuildingKind::Barracks, 0, 0, b0x, b0z, 1.0);
    world.spawn_match_building(BuildingKind::Barracks, 1, 1, b1x, b1z, 1.0);

    // Locate the SW hilltop Oil Derrick (elevated pad y > 2.5) and upper off-road flank Oil Derrick
    let mut derricks: Vec<(usize, f32, f32, f32)> = (0..world.buildings.len())
        .filter(|&bi| world.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
        .map(|bi| {
            (
                bi,
                world.buildings.pos_x[bi],
                world.buildings.pos_y[bi],
                world.buildings.pos_z[bi],
            )
        })
        .collect();
    // Sort closest to Team 0's SW spawn (44, 212) first
    derricks.sort_by(|a, b| {
        let da = (a.1 - 44.0).powi(2) + (a.3 - 212.0).powi(2);
        let db = (b.1 - 44.0).powi(2) + (b.3 - 212.0).powi(2);
        da.total_cmp(&db)
    });

    let hilltop = derricks
        .iter()
        .copied()
        .find(|d| d.2 > 2.5)
        .or_else(|| derricks.first().copied());
    let flank = derricks
        .iter()
        .copied()
        .find(|d| d.2 <= 2.5)
        .or_else(|| derricks.get(1).copied());
    let enemy_hilltop = derricks.iter().copied().rev().find(|d| d.2 > 2.5);

    if let Some((_, hx, _, hz)) = hilltop {
        // 3 Player-0 Engineers staged around the hilltop Oil Derrick for solo or 3x coop capture
        let offsets = [(-3.6_f32, 0.0_f32), (-3.0, 2.8), (0.0, 3.6)];
        for &(ox, oz) in &offsets {
            let (ex, ez) = world.terrain.find_nearest_footprint_passable(
                UnitKind::Engineer,
                hx + ox,
                hz + oz,
                UnitKind::Engineer.footprint_clearance_margin(),
                6,
            );
            let hdg = (hz - ez).atan2(hx - ex);
            world.spawn_match_unit(UnitKind::Engineer, 0, 0, ex, ez, hdg);
        }
        // Friendly Tank overlooking the hilltop to guard & verify Oil Derrick indestructibility
        let (tx, tz) = world.terrain.find_nearest_footprint_passable(
            UnitKind::Tank,
            hx + 5.2,
            hz - 2.4,
            UnitKind::Tank.footprint_clearance_margin(),
            8,
        );
        world.spawn_match_unit(UnitKind::Tank, 0, 0, tx, tz, (hz - tz).atan2(hx - tx));
    }

    if let Some((_, fx, _, fz)) = flank {
        // 1 Player-0 Engineer beside the off-road flank Oil Derrick (solo 60s capture test)
        let (ex, ez) = world.terrain.find_nearest_footprint_passable(
            UnitKind::Engineer,
            fx - 3.6,
            fz + 1.8,
            UnitKind::Engineer.footprint_clearance_margin(),
            6,
        );
        world.spawn_match_unit(UnitKind::Engineer, 0, 0, ex, ez, (fz - ez).atan2(fx - ex));
    }

    if let Some((_, ex_h, _, ez_h)) = enemy_hilltop {
        // Enemy Tank parked on the opposite hilltop Oil Derrick (indestructibility & combat test)
        let (tx, tz) = world.terrain.find_nearest_footprint_passable(
            UnitKind::Tank,
            ex_h - 4.8,
            ez_h + 2.0,
            UnitKind::Tank.footprint_clearance_margin(),
            8,
        );
        world.spawn_match_unit(UnitKind::Tank, 1, 1, tx, tz, (ez_h - tz).atan2(ex_h - tx));
    }

    world.refresh_spatial_and_fow();
    world
}

/// 9. `terrain_mechanics`: Showcases polygonal 2-ramp spawn plateaus, 2-ramp overlook hills,
///    0-ramp crag ridges, destructible vehicle bridges, infantry-only footbridge, shallow fords,
///    forest-locked Infantry derricks, and moat-island Air derricks.
fn build_terrain_mechanics() -> World {
    let mut cfg = MatchConfig::on_terrain_mechanics(2);
    cfg.starting_credits = 5000.0;
    let mut world = World::new_match(cfg);

    let place_building =
        |w: &mut World, kind: BuildingKind, team: u8, owner: u8, x: f32, z: f32| {
            for r in 0i32..=18 {
                for dz in -r..=r {
                    for dx in -r..=r {
                        if dx.abs() != r && dz.abs() != r {
                            continue;
                        }
                        let (px, pz) = (x + dx as f32, z + dz as f32);
                        if w.terrain.can_place_building(kind, px, pz) {
                            w.spawn_match_building(kind, team, owner, px, pz, 1.0);
                            return;
                        }
                    }
                }
            }
        };

    // Base structures on both elevated polygonal spawn plateaus.
    place_building(&mut world, BuildingKind::Barracks, 0, 0, 32.0, 224.0);
    place_building(&mut world, BuildingKind::Factory, 0, 0, 56.0, 224.0);
    place_building(&mut world, BuildingKind::Helipad, 0, 0, 30.0, 200.0);
    place_building(&mut world, BuildingKind::Barracks, 1, 1, 224.0, 32.0);
    place_building(&mut world, BuildingKind::Factory, 1, 1, 200.0, 32.0);
    place_building(&mut world, BuildingKind::Helipad, 1, 1, 226.0, 56.0);

    let spawn_near =
        |w: &mut World, kind: UnitKind, team: u8, owner: u8, x: f32, z: f32, hdg: f32| {
            let (ux, uz) = w.terrain.find_nearest_footprint_passable(
                kind,
                x,
                z,
                kind.footprint_clearance_margin(),
                8,
            );
            w.spawn_match_unit(kind, team, owner, ux, uz, hdg)
        };

    // 4 Tanks + 1 repair Engineer near the SW abutment of the (98, 98) destructible vehicle bridge.
    for (ox, oz) in [(0.0, 0.0), (3.6, 0.0), (0.0, 3.6), (3.6, 3.6)] {
        spawn_near(
            &mut world,
            UnitKind::Tank,
            0,
            0,
            82.0 + ox,
            114.0 + oz,
            -FRAC_PI_4,
        );
    }
    spawn_near(
        &mut world,
        UnitKind::Engineer,
        0,
        0,
        83.0,
        121.0,
        -FRAC_PI_4,
    );

    // 6 Infantry + 1 Engineer staged for the (128, 128) footbridge, (184, 184) ford, and forest derrick.
    for idx in 0..6 {
        let col = (idx % 3) as f32;
        let row = (idx / 3) as f32;
        spawn_near(
            &mut world,
            UnitKind::Infantry,
            0,
            0,
            113.0 + col * 2.0,
            141.0 + row * 2.0,
            -FRAC_PI_4,
        );
    }
    spawn_near(
        &mut world,
        UnitKind::Engineer,
        0,
        0,
        116.0,
        146.0,
        -FRAC_PI_4,
    );

    // 2 Helicopters + 2 Engineers near the SW plateau Helipad for airlift to the (38, 120) moat island.
    spawn_near(
        &mut world,
        UnitKind::Helicopter,
        0,
        0,
        36.0,
        198.0,
        -FRAC_PI_4,
    );
    spawn_near(
        &mut world,
        UnitKind::Helicopter,
        0,
        0,
        44.0,
        198.0,
        -FRAC_PI_4,
    );
    spawn_near(
        &mut world,
        UnitKind::Engineer,
        0,
        0,
        36.0,
        192.0,
        -FRAC_PI_4,
    );
    spawn_near(
        &mut world,
        UnitKind::Engineer,
        0,
        0,
        44.0,
        192.0,
        -FRAC_PI_4,
    );

    // Small Team 1 guard across the SE bridge so the scenario stays live.
    spawn_near(
        &mut world,
        UnitKind::Tank,
        1,
        1,
        174.0,
        142.0,
        3.0 * FRAC_PI_4,
    );
    spawn_near(
        &mut world,
        UnitKind::Tank,
        1,
        1,
        178.0,
        146.0,
        3.0 * FRAC_PI_4,
    );

    world.refresh_spatial_and_fow();
    world
}
