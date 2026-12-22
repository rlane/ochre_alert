//! Shared platform-independent multi-core RTS simulation (`rts-sim`) for **Ochre Alert**.
//!
//! Powers both the native authoritative server (`rts-server`), AI bots (`rts-ai`),
//! 32-player soak tests (`rts-soak`), and browser WebAssembly runtime (`rts-wasm`).

pub mod abi;
pub mod checkpoint;
pub mod combat;
pub mod demo;
pub mod digest;
pub mod formation;
pub mod fow;
pub mod map_features;
pub mod pathfind;
pub mod scenarios;
pub mod sim;
pub mod soa;
pub mod spatial;
pub mod terrain;
pub mod types;
pub mod wall_pathing;

pub use abi::{
    CommandRingBuffer, CommandType, DoubleBufferedSnapshots, RenderSnapshotBuffer, SimCommand,
    ABI_VERSION, FX_KIND_ARTILLERY_FLARE, FX_KIND_BUILDING_COLLAPSE, FX_KIND_CREDIT_POPUP,
    FX_KIND_IMPACT_EXPLOSION, FX_KIND_MAP_PING, FX_KIND_ORDNANCE_LAUNCH, FX_KIND_SHOT_TRACER,
    FX_KIND_TACTICAL_ALERT, FX_KIND_UNIT_DEATH, HUD_ARTILLERY_COOLDOWN_SEC, HUD_ARTILLERY_COST,
    HUD_SMOKE_CLOUD_COUNT, HUD_SMOKE_COOLDOWN_SEC, MAX_SMOKE_CLOUDS, PLAYER_HUD_WORDS,
    SMOKE_CLOUD_STRIDE_WORDS, SMOKE_POS_X, SMOKE_POS_Z, SMOKE_RADIUS, SMOKE_REMAINING_SEC,
};
pub use checkpoint::{WorldCheckpoint, CHECKPOINT_MAGIC, CHECKPOINT_VERSION};
pub use fow::FowSystem;
pub use map_features::{
    BankStyle, BiomeKind, BridgeSpan, BridgeStyle, CliffRidge, CrosswalkMarker, ForestCluster,
    ForestSpecies, JunctionArm, MapFeatures, RiverPoint, RiverSpline, RoadJunction, RoadKind,
    RoadPolyline, RockOutcrop, UrbanPlaza, BRIDGE_DECK_HEIGHT, SCREEN_0_DEG, SCREEN_90_DEG,
    SCREEN_NEG_45_DEG, SCREEN_POS_45_DEG,
};
pub use pathfind::{FlowFieldCache, NavLayer};
pub use scenarios::SCENARIO_NAMES;
pub use sim::{PathingTelemetry, World};
pub use soa::{BuildingStore, ProjectileSpawn, ProjectileStore, ScrapStore, UnitSpawn, UnitStore};
pub use spatial::SpatialHash;
pub use terrain::{
    generate_procedural_map, generate_procedural_map_with_features, CivilianPlacement, MapMetadata,
    SpawnRegion, TerrainGrid, BUILDING_FOREST_CLEARANCE_TILES, SAME_TEAM_BUILDING_KEEPOUT_TILES,
};
pub use types::{
    ai_income_multiplier_for_difficulty, engineer_building_repair_mult, is_pos_in_smoke,
    oil_derrick_income_per_player, ActiveMapPing, ArtilleryFlareEvent, BuildingKind,
    CreditPopupEvent, FireBallisticEvent, FowState, ImpactEvent, MapBiome, MapPingFxEvent,
    MapPingKind, MatchConfig, MatchStatus, MechanicsCounters, PendingArtilleryStrike,
    PlayerCommand, PlayerSlotConfig, PlayerState, ProductionQueue, ProjectileKind, ShotFxEvent,
    SmokeCloud, TacticalAlertEvent, TerrainCell, UnitDeathEvent, UnitKind, UnitOrder, WorldFxQueue,
    ALERT_KIND_BUILDING_UNDER_ATTACK, ALERT_KIND_DERRICK_CAPTURED, ALERT_KIND_ENGINEER_RESPAWNED,
    ALERT_KIND_UNIT_UNDER_ATTACK, ARTILLERY_COOLDOWN_SEC, ARTILLERY_CORE_DAMAGE, ARTILLERY_COST,
    ARTILLERY_FLIGHT_SEC, ARTILLERY_SHELL_COUNT, ARTILLERY_SHELL_INTERVAL_TICKS,
    ARTILLERY_SHROUD_SCATTER_RADIUS, ARTILLERY_SPLASH_RADIUS, ARTILLERY_SUPPRESSION_AMOUNT,
    ARTILLERY_SUPPRESSION_RADIUS, ARTILLERY_VISIBLE_SCATTER_RADIUS,
    ARTILLERY_VS_FORTIFIED_INF_MULT, ARTILLERY_WARNING_SEC, BLDG_FLAG_CAPTURING,
    BLDG_FLAG_REPAIRING_UNIT, CREDIT_SOURCE_DERRICK_BOUNTY, CREDIT_SOURCE_SCRAP,
    DEFAULT_DEMO_UNITS, DEFAULT_MAP_HEIGHT, DEFAULT_MAP_WIDTH, DEFAULT_UNIT_CAP,
    ENGINEER_BUILDING_REPAIR_HP_PER_SEC, ENGINEER_FALLBACK_RESPAWN_COOLDOWN_SEC,
    ENGINEER_GARRISON_REPAIR_HP_CAP_RATIO, ENGINEER_RESPAWN_COOLDOWN_SEC,
    ENGINEER_TANK_REPAIR_HP_CAP_RATIO, ENGINEER_TANK_REPAIR_HP_PER_SEC, FACTORY_REPAIR_HP_PER_SEC,
    HELIPAD_RELOAD_SEC, HELIPAD_REPAIR_HP_PER_SEC, HELI_HOVER_ALTITUDE, HELI_MAX_ROCKETS,
    INFANTRY_REGEN_DELAY_SEC, INFANTRY_REGEN_HP_PER_SEC, INFANTRY_REGEN_MAX_HP_RATIO,
    MAP_PING_DURATION_TICKS, MAP_PING_MAX_PER_TEAM, MAP_PING_RATE_LIMIT_TICKS, MAP_SIZE_HUGE,
    MAP_SIZE_LARGE, MAP_SIZE_MEDIUM, MAP_SIZE_SMALL, MAX_PLAYERS, MAX_TEAMS,
    MIN_COVER_FORTIFY_DAMAGE_MULT, NEUTRAL_ID, OIL_DERRICK_CAPTURE_BOUNTY, OIL_DERRICK_CAPTURE_SEC,
    PARALLEL_ENABLED, PASSIVE_INCOME_PER_SEC, REPAIR_BROKE_CREDITS_THRESHOLD,
    REPAIR_BROKE_SPEED_MULT, REPAIR_COST_RATIO, SIM_TICK_DT, SIM_TICK_HZ,
    SMOKE_CLOSE_VISION_RADIUS, SMOKE_CLOUD_DURATION_SEC, SMOKE_CLOUD_RADIUS, SMOKE_COOLDOWN_SEC,
    SMOKE_COST, SMOKE_IMPACT_DELAY_SEC, SMOKE_SHELL_COUNT, STARTING_CREDITS,
    SUPPRESSION_BULLET_AMOUNT, SUPPRESSION_DECAY_PER_SEC, SUPPRESSION_FLAG_THRESHOLD,
    SUPPRESSION_HOLD_SEC, SUPPRESSION_MOVE_SLOW_MAX, SUPPRESSION_RADIUS, SUPPRESSION_ROCKET_AMOUNT,
    SUPPRESSION_SPREAD_INCREASE_MAX, SUPPRESSION_TANK_RELOAD_INCREASE_MAX,
    SUPPRESSION_TANK_SHELL_AMOUNT, TANK_BASE_RELOAD_SEC, TANK_EMPTY_RACK_RELOAD_SPEED,
    TANK_READY_RACK_MAX, TANK_READY_RACK_REFILL_SEC, UNIT_FLAG_DOCKED, UNIT_FLAG_HOLD_FIRE,
    UNIT_FLAG_LOF_BLOCKED, UNIT_FLAG_SUPPRESSED,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abi::{
        BLDG_FLAGS_SIZE, BLDG_META_PACKED, BUILDING_STRIDE_WORDS, HDR_ABI_VERSION,
        HDR_BUILDING_COUNT, HDR_MAP_HEIGHT, HDR_MAP_WIDTH, HDR_SCRAP_COUNT, HDR_TICK,
        HDR_UNIT_COUNT, SCRAP_STRIDE_WORDS, SCRAP_VALUE_PACKED, UNIT_ENTITY_ID, UNIT_FLAGS,
        UNIT_HP_PACKED, UNIT_HULL_HEADING, UNIT_META_PACKED, UNIT_POS_X, UNIT_POS_Y, UNIT_POS_Z,
        UNIT_STRIDE_WORDS, UNIT_TURRET_HEADING,
    };
    use crate::types::{
        BLDG_FLAG_UNDER_CONSTRUCTION, UNIT_FLAG_FORTIFIED, UNIT_FLAG_GARRISONED,
        UNIT_FLAG_LOW_AMMO, UNIT_FLAG_SELECTED, UNIT_FLAG_STEALTH,
    };

    #[test]
    fn phase0_demo_spawns_expected_world_and_2000_units() {
        let world = World::new_phase0_demo(42, DEFAULT_DEMO_UNITS);
        assert_eq!(world.terrain.width, 256);
        assert_eq!(world.terrain.height, 256);
        assert_eq!(world.units.len(), 2000);
        assert!(world.buildings.len() >= 24);
        assert!(world.scrap.len() >= 32);

        let mut under_construction = 0usize;
        for i in 0..world.buildings.len() {
            let incomplete = world.buildings.build_progress[i] < 1.0;
            let has_flag = (world.buildings.flags[i] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0;
            assert_eq!(
                incomplete, has_flag,
                "building {i} construction flag mismatch"
            );
            if incomplete {
                under_construction += 1;
            }
        }
        assert!(under_construction >= 2);

        let mut counts = [0usize; 4];
        for &k in &world.units.kind {
            counts[k as usize] += 1;
        }
        assert!(counts[UnitKind::Engineer as usize] > 100);
        assert!(counts[UnitKind::Infantry as usize] > 500);
        assert!(counts[UnitKind::Tank as usize] > 400);
        assert!(counts[UnitKind::Helicopter as usize] > 200);

        let mut cell_counts = [0usize; 6];
        for &c in &world.terrain.cells {
            cell_counts[c as usize] += 1;
        }
        assert!(cell_counts[TerrainCell::Open as usize] > 0);
        assert!(cell_counts[TerrainCell::Road as usize] > 0);
        assert!(cell_counts[TerrainCell::Forest as usize] > 0);
        assert!(cell_counts[TerrainCell::Cliff as usize] > 0);
        assert!(cell_counts[TerrainCell::Water as usize] > 0);
        assert!(cell_counts[TerrainCell::Bridge as usize] > 0);
    }

    #[test]
    fn ticks_advance_units_within_bounds_and_passability() {
        let mut world = World::new_phase0_demo(123, DEFAULT_DEMO_UNITS);
        let initial_x = world.units.pos_x.clone();
        let initial_z = world.units.pos_z.clone();

        for _ in 0..40 {
            world.step();
        }
        assert_eq!(world.tick, 40);

        let mut moved_units = 0usize;
        let mut rotating_turrets = 0usize;
        let mut fortified_stationary = 0usize;

        for i in 0..world.units.len() {
            let x = world.units.pos_x[i];
            let y = world.units.pos_y[i];
            let z = world.units.pos_z[i];
            let kind = UnitKind::from_u8(world.units.kind[i]).unwrap();

            assert!((1.5..=254.5).contains(&x), "unit {i} x out of bounds: {x}");
            assert!((1.5..=254.5).contains(&z), "unit {i} z out of bounds: {z}");
            assert!(y.is_finite(), "unit {i} non-finite y");

            if !kind.is_air() {
                assert!(
                    world.terrain.is_passable(kind, x, z),
                    "ground unit {i} ({kind:?}) on impassable cell {:?} at ({x},{z})",
                    world.terrain.cell_at_world(x, z)
                );
            } else {
                let ground = world.terrain.sample_height(x, z).max(0.0);
                assert!(y >= ground + HELI_HOVER_ALTITUDE - 0.5);
            }

            let dist = ((x - initial_x[i]).powi(2) + (z - initial_z[i]).powi(2)).sqrt();
            if (world.units.flags[i] & UNIT_FLAG_FORTIFIED) != 0 {
                assert!(dist < 1e-4, "fortified infantry {i} should stay stationary");
                fortified_stationary += 1;
            } else if dist > 0.5 {
                moved_units += 1;
            }

            if kind == UnitKind::Tank
                && (world.units.turret_heading[i] - world.units.hull_heading[i]).abs() > 0.05
            {
                rotating_turrets += 1;
            }
        }

        assert!(moved_units > 1200);
        assert!(rotating_turrets > 100);
        assert!(fortified_stationary > 20);
    }

    #[test]
    fn simulation_is_deterministic() {
        let mut a = World::new_phase0_demo(99, 512);
        let mut b = World::new_phase0_demo(99, 512);
        for _ in 0..25 {
            a.step();
            b.step();
        }
        assert_eq!(a.units.pos_x, b.units.pos_x);
        assert_eq!(a.units.pos_z, b.units.pos_z);
        assert_eq!(a.units.turret_heading, b.units.turret_heading);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    #[ignore = "measures wall-clock time; run with `cargo test --workspace -- --ignored --test-threads=1`"]
    fn phase0_2000_unit_tick_meets_20hz_budget() {
        let mut world = World::new_phase0_demo(7, DEFAULT_DEMO_UNITS);
        let start = std::time::Instant::now();
        let ticks = 20;
        for _ in 0..ticks {
            world.step();
        }
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        let avg_ms = elapsed_ms / (ticks as f64);
        assert!(
            avg_ms < 45.0,
            "2000-unit tick exceeded 45ms budget: avg={avg_ms:.2}ms"
        );
    }

    #[test]
    fn snapshot_abi_packing_and_double_buffer_swap() {
        let mut world = World::new_phase0_demo(42, 200);
        world.step();

        let mut snaps = DoubleBufferedSnapshots::with_default_capacities(200);
        assert_eq!(snaps.front_index(), 0);
        snaps.publish(&world, 1.25);
        assert_eq!(snaps.front_index(), 1);

        let front = snaps.front();
        assert_eq!(front.header[HDR_ABI_VERSION], ABI_VERSION);
        assert_eq!(front.header[HDR_TICK], 1);
        assert_eq!(front.header[HDR_MAP_WIDTH], 256);
        assert_eq!(front.header[HDR_MAP_HEIGHT], 256);
        assert_eq!(front.header[HDR_UNIT_COUNT], 200);
        assert_eq!(
            front.header[HDR_BUILDING_COUNT],
            world.buildings.len() as u32
        );
        assert_eq!(front.header[HDR_SCRAP_COUNT], world.scrap.len() as u32);

        let u0 = &front.units[0..UNIT_STRIDE_WORDS];
        assert_eq!(f32::from_bits(u0[UNIT_POS_X]), world.units.pos_x[0]);
        assert_eq!(f32::from_bits(u0[UNIT_POS_Y]), world.units.pos_y[0]);
        assert_eq!(f32::from_bits(u0[UNIT_POS_Z]), world.units.pos_z[0]);
        assert_eq!(
            f32::from_bits(u0[UNIT_HULL_HEADING]),
            world.units.hull_heading[0]
        );
        assert_eq!(
            f32::from_bits(u0[UNIT_TURRET_HEADING]),
            world.units.turret_heading[0]
        );
        assert_eq!(u0[UNIT_ENTITY_ID], world.units.ids[0]);
        assert_eq!(u0[UNIT_FLAGS], world.units.flags[0]);

        let meta = u0[UNIT_META_PACKED];
        assert_eq!((meta & 0xFF) as u8, world.units.kind[0]);
        assert_eq!(((meta >> 8) & 0xFF) as u8, world.units.team[0]);
        assert_eq!(((meta >> 16) & 0xFF) as u8, world.units.owner[0]);
        assert_eq!(((meta >> 24) & 0xFF) as u8, world.units.rocket_count[0]);

        let hp_packed = u0[UNIT_HP_PACKED];
        assert_eq!(hp_packed & 0xFFFF, world.units.hp[0].round() as u32);
        assert_eq!(
            (hp_packed >> 16) & 0xFFFF,
            world.units.max_hp[0].round() as u32
        );

        let b0 = &front.buildings[0..BUILDING_STRIDE_WORDS];
        assert_eq!((b0[BLDG_META_PACKED] & 0xFF) as u8, world.buildings.kind[0]);
        assert_eq!(
            ((b0[BLDG_FLAGS_SIZE] >> 16) & 0xFF) as u8,
            world.buildings.footprint_x[0]
        );
        assert_eq!(
            ((b0[BLDG_FLAGS_SIZE] >> 24) & 0xFF) as u8,
            world.buildings.footprint_z[0]
        );

        let s0 = &front.scrap[0..SCRAP_STRIDE_WORDS];
        assert_eq!(
            (s0[SCRAP_VALUE_PACKED] & 0xFFFF) as u16,
            world.scrap.credit_value[0]
        );
        assert_eq!(
            ((s0[SCRAP_VALUE_PACKED] >> 16) & 0xFF) as u8,
            world.scrap.source_kind[0]
        );
    }

    #[test]
    fn command_ring_spsc_roundtrip_and_selection_move() {
        let ring = CommandRingBuffer::new(16);
        let cmd = SimCommand {
            cmd_type: CommandType::SelectBox,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 0,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 256.0,
            arg3: 256.0,
        };
        assert!(ring.push(&cmd));
        let popped = ring.pop().expect("command should pop");
        assert_eq!(popped, cmd);
        assert!(ring.pop().is_none());

        let mut world = World::new_phase0_demo(42, 64);
        world.apply_command(popped);
        assert!(world
            .units
            .flags
            .iter()
            .all(|f| (*f & UNIT_FLAG_SELECTED) != 0));

        world.apply_command(SimCommand {
            cmd_type: CommandType::SetSimPaused,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 1,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 0.0,
            arg3: 0.0,
        });
        world.step();
        assert_eq!(world.tick, 0);
    }

    // -----------------------------------------------------------------------
    // Phase 1-3 Mechanics Verification Tests
    // -----------------------------------------------------------------------

    #[test]
    fn match_32p_16v16_and_8v8v8v8_and_map_serialization() {
        let w16 = World::new_match(MatchConfig::match_16v16(42));
        assert_eq!(w16.players.len(), 32);
        assert_eq!(w16.units.len(), 32); // 1 Engineer per player
        assert_eq!(w16.team_count, 2);

        let w4t = World::new_match(MatchConfig::match_8v8v8v8(99));
        assert_eq!(w4t.players.len(), 32);
        assert_eq!(w4t.units.len(), 32);
        assert_eq!(w4t.team_count, 4);

        let meta = w4t.map_metadata.as_ref().unwrap();
        let json = meta.to_json().unwrap();
        let parsed = MapMetadata::from_json(&json).unwrap();
        assert_eq!(parsed.team_count, 4);
        assert_eq!(parsed.spawn_regions.len(), 4);
    }

    #[test]
    fn engineer_build_on_arrival_cooperative_assist_and_queue_cancel() {
        let mut world = World::new_match(MatchConfig::symmetric(7, 4, 2));
        let eng0 = world.units.ids[0]; // player 0 (team 0)
        let eng2 = world.units.ids[2]; // player 2 (team 0 teammate!)
        let sx = world.units.pos_x[0];
        let sz = world.units.pos_z[0];

        // Order Engineer 0 to build a Barracks at a valid Open-ground spot ~12 tiles away: credits MUST NOT be deducted yet!
        let (build_x, build_z) = (0..24)
            .find_map(|step| {
                let ang = (step as f32) * std::f32::consts::TAU / 24.0;
                let tx = sx + ang.cos() * 12.0;
                let tz = sz + ang.sin() * 12.0;
                world
                    .terrain
                    .can_place_building(BuildingKind::Barracks, tx, tz)
                    .then_some((tx, tz))
            })
            .expect("valid off-road Barracks build site near spawn");
        world.apply_player_command(PlayerCommand::BuildOrder {
            player_id: 0,
            engineer_id: eng0,
            kind: BuildingKind::Barracks,
            x: build_x,
            z: build_z,
            shift_queue: false,
        });
        assert!((world.player_state(0).unwrap().credits - STARTING_CREDITS).abs() < 1e-3);
        let init_bldgs = world.buildings.len();

        // Step until Engineer arrives and lays foundation
        let mut barrack_id = 0;
        for _ in 0..120 {
            world.step();
            if world.buildings.len() > init_bldgs {
                barrack_id = *world.buildings.ids.last().unwrap();
                break;
            }
        }
        assert_ne!(barrack_id, 0, "Engineer should lay foundation on arrival");
        assert!(world.player_state(0).unwrap().credits < STARTING_CREDITS - 1000.0);

        // Teammate Engineer 2 assists constructing Player 0's Barracks!
        world.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 2,
            engineer_ids: vec![eng2],
            building_id: barrack_id,
            shift_queue: false,
        });
        for _ in 0..520 {
            world.step();
            if let Some(bi) = world.buildings.index_of(barrack_id) {
                if world.buildings.build_progress[bi] >= 1.0 {
                    break;
                }
            }
        }
        let bi = world.buildings.index_of(barrack_id).unwrap();
        assert_eq!(world.buildings.build_progress[bi], 1.0);
        assert!(world.counters.buildings_constructed >= 1);

        // Enqueue Infantry (80cr) then cancel -> 100% refund
        let credits_before = world.player_state(0).unwrap().credits;
        world.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 0,
            building_id: barrack_id,
            kind: UnitKind::Infantry,
        });
        assert!((world.player_state(0).unwrap().credits - (credits_before - 80.0)).abs() < 1e-2);
        world.apply_player_command(PlayerCommand::CancelQueue {
            player_id: 0,
            building_id: barrack_id,
            slot: 0,
        });
        assert!((world.player_state(0).unwrap().credits - credits_before).abs() < 1e-2);
    }

    #[test]
    fn fortify_crush_immunity_tank_crush_scrap_and_salvage() {
        let mut world = World::new_match(MatchConfig::skirmish_1v1(11));
        let (x, z) = world
            .terrain
            .find_nearest_passable(UnitKind::Tank, 48.0, 208.0, 12);

        let inf_fort = world.spawn_match_unit(UnitKind::Infantry, 1, 1, x + 4.0, z, 0.0);

        // Fortify inf_fort and let it finish digging in (3.5s = 70 ticks) before Tank arrives
        world.apply_player_command(PlayerCommand::Fortify {
            player_id: 1,
            unit_ids: vec![inf_fort],
            enable: Some(true),
            shift_queue: false,
        });
        for _ in 0..75 {
            world.step();
        }
        assert!(world.counters.fortifies_completed >= 1);
        let fort_idx = world.units.index_of(inf_fort).unwrap();
        assert_ne!(world.units.flags[fort_idx] & UNIT_FLAG_FORTIFIED, 0);

        // Now spawn unfortified infantry + Tank and roll Tank directly over both
        let inf_open = world.spawn_match_unit(UnitKind::Infantry, 1, 1, x + 2.0, z, 0.0);
        let tank = world.spawn_match_unit(UnitKind::Tank, 0, 0, x, z, 0.0);
        // Put tank cannon on brief cooldown so we isolate pure tank crush mechanics
        let ti = world.units.index_of(tank).unwrap();
        world.units.weapon_cd[ti] = 5.0;

        world.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![tank],
            x: x + 8.0,
            z,
            shift_queue: false,
        });
        for _ in 0..35 {
            world.step();
        }
        // Unfortified infantry crushed (0 scrap dropped for infantry); fortified infantry survives crush!
        assert!(
            world.units.index_of(inf_open).is_none(),
            "unfortified infantry should be crushed"
        );
        assert!(
            world.units.index_of(inf_fort).is_some(),
            "fortified infantry is crush-immune"
        );
        assert!(world.counters.tank_crushes >= 1);
        assert_eq!(
            world.counters.scrap_spawned, 0,
            "infantry death drops 0 scrap"
        );

        // Clear enemy infantry and destroy an enemy Tank -> 50% scrap (200 credits) spawned & salvaged!
        if let Some(fi) = world.units.index_of(inf_fort) {
            world.units.hp[fi] = 0.0;
        }
        let enemy_tank = world.spawn_match_unit(UnitKind::Tank, 1, 1, x + 6.0, z + 4.0, 0.0);
        if let Some(eti) = world.units.index_of(enemy_tank) {
            world.units.hp[eti] = 0.0;
        }
        world.step();
        assert_eq!(
            world.counters.scrap_spawned, 1,
            "destroyed Tank should drop 50% scrap"
        );
        assert!(!world.scrap.is_empty());
        assert_eq!(world.scrap.credit_value[0], UnitKind::Tank.scrap_value());

        let scrap_id = world.scrap.ids[0];
        let sx = world.scrap.pos_x[0];
        let sz = world.scrap.pos_z[0];
        let eng0 = world.spawn_match_unit(UnitKind::Engineer, 0, 0, sx - 5.0, sz, 0.0);
        world.apply_player_command(PlayerCommand::CollectScrap {
            player_id: 0,
            engineer_ids: vec![eng0],
            scrap_id,
            x: 0.0,
            z: 0.0,
            radius: 16.0,
            shift_queue: false,
        });
        for _ in 0..160 {
            world.step();
            if world.counters.scrap_collected >= 1 {
                break;
            }
        }
        assert!(world.counters.scrap_collected >= 1);
    }

    #[test]
    fn civilian_garrison_stealth_and_collapse_ejection() {
        let mut world = World::new_match(MatchConfig::skirmish_1v1(13));
        // Find a civilian building
        let civ_bi = (0..world.buildings.len())
            .find(|&i| {
                BuildingKind::from_u8(world.buildings.kind[i])
                    .unwrap()
                    .is_civilian()
            })
            .expect("map should have civilian buildings");
        let civ_id = world.buildings.ids[civ_bi];
        let cx = world.buildings.pos_x[civ_bi];
        let cz = world.buildings.pos_z[civ_bi];

        let inf = world.spawn_match_unit(UnitKind::Infantry, 0, 0, cx + 3.0, cz, 0.0);
        world.apply_player_command(PlayerCommand::Garrison {
            player_id: 0,
            unit_ids: vec![inf],
            building_id: civ_id,
            shift_queue: false,
        });
        for _ in 0..25 {
            world.step();
        }
        let ui = world.units.index_of(inf).unwrap();
        assert_ne!(
            world.units.flags[ui] & UNIT_FLAG_GARRISONED,
            0,
            "inf at ({:.2},{:.2}) failed to garrison civ at ({:.2},{:.2}) kind={:?} orders={:?}",
            world.units.pos_x[ui],
            world.units.pos_z[ui],
            cx,
            cz,
            BuildingKind::from_u8(world.buildings.kind[civ_bi]),
            world.units.order_queue[ui]
        );
        assert_ne!(world.units.flags[ui] & UNIT_FLAG_STEALTH, 0);
        assert!(world.counters.garrisons_entered >= 1);

        // Enemy Team 1 cannot see stealthed garrisoned Infantry (anti-maphack FoW!)
        assert!(!world.is_unit_visible_to_team(ui, 1));

        // Demolish civilian building -> surviving Infantry ejected at low HP (25%)
        let bi = world.buildings.index_of(civ_id).unwrap();
        world.buildings.hp[bi] = 0.0;
        world.step();

        assert!(world.buildings.index_of(civ_id).is_none());
        assert_eq!(world.counters.civilian_collapses, 1);
        assert_eq!(world.counters.ejected_infantry, 1);
        let ui_after = world.units.index_of(inf).unwrap();
        assert_eq!(world.units.flags[ui_after] & UNIT_FLAG_GARRISONED, 0);
        assert!(world.units.hp[ui_after] <= UnitKind::Infantry.max_hp() * 0.3);
    }

    #[test]
    fn helicopter_air_to_air_rockets_and_manual_helipad_reload() {
        let mut world = World::new_match(MatchConfig::skirmish_1v1(19));
        let (hx, hz) = world
            .terrain
            .find_nearest_passable(UnitKind::Tank, 46.0, 210.0, 12);
        let pad_id = world.spawn_match_building(BuildingKind::Helipad, 0, 0, hx, hz, 1.0);
        let heli0 = world.spawn_match_unit(UnitKind::Helicopter, 0, 0, hx + 8.0, hz, 0.0);
        let enemy_heli = world.spawn_match_unit(UnitKind::Helicopter, 1, 1, hx + 18.0, hz, 0.0);
        // Enemy helicopter has 0 rockets -> cannot engage air, so heli0 intercepts safely!
        let ehi = world.units.index_of(enemy_heli).unwrap();
        world.units.rocket_count[ehi] = 0;

        // Let heli0 fire air-to-air rockets
        for _ in 0..45 {
            world.step();
        }
        assert!(world.counters.heli_rockets_fired >= 1);

        // Remove enemy helicopter so heli0 doesn't immediately spend a newly reloaded rocket on the same tick
        if let Some(ei) = world.units.index_of(enemy_heli) {
            world.units.hp[ei] = 0.0;
        }
        world.step();

        // Empty heli0 rockets and manually order return to Helipad
        let hi = world.units.index_of(heli0).expect("heli0 should survive");
        world.units.rocket_count[hi] = 0;
        world.units.flags[hi] |= UNIT_FLAG_LOW_AMMO;
        world.apply_player_command(PlayerCommand::HelipadReload {
            player_id: 0,
            heli_ids: vec![heli0],
            helipad_id: pad_id,
            shift_queue: false,
        });
        for _ in 0..160 {
            world.step();
            if world.counters.heli_reloads_completed >= 1 {
                break;
            }
        }
        assert!(world.counters.heli_reloads_completed >= 1);
        let hi2 = world.units.index_of(heli0).unwrap();
        assert_eq!(world.units.rocket_count[hi2], HELI_MAX_ROCKETS);
        assert_eq!(world.units.flags[hi2] & UNIT_FLAG_LOW_AMMO, 0);
    }

    #[test]
    fn full_friendly_fire_applies_to_splash_and_small_arms() {
        let mut world = World::new_match(MatchConfig::skirmish_1v1(31));
        let (x, z) = world
            .terrain
            .find_nearest_passable(UnitKind::Tank, 48.0, 208.0, 12);

        // Spawn an in-flight Team 0 TankShell directly impacting next to a friendly Team 0 Infantry:
        // physical splash damage still applies full friendly fire unconditionally!
        let ally_inf = world.spawn_match_unit(UnitKind::Infantry, 0, 0, x + 10.0, z + 0.5, 0.0);
        let init_hp = world.units.hp[world.units.index_of(ally_inf).unwrap()];
        let ground_y = world.terrain.sample_height(x + 10.0, z);
        world.projectiles.spawn_ordnance(ProjectileSpawn {
            x: x + 10.2,
            y: ground_y + 0.15,
            z,
            vx: 10.0,
            vy: -12.0,
            vz: 0.0,
            kind: ProjectileKind::TankShell,
            team: 0,
            owner: 0,
            source_id: 9999,
            damage: 98.0,
            splash_radius: 2.7,
            siege_mult: 1.45,
            hits_air: false,
            max_age_sec: 0.5,
        });

        for _ in 0..5 {
            world.step();
            if world.counters.friendly_fire_hits >= 1 {
                break;
            }
        }
        assert!(
            world.counters.friendly_fire_hits >= 1,
            "physical splash detonation next to an ally must still apply full friendly fire"
        );
        let survived_damaged = world
            .units
            .index_of(ally_inf)
            .is_none_or(|idx| world.units.hp[idx] < init_hp);
        assert!(survived_damaged);
    }

    #[test]
    fn engineer_auto_respawn_and_victory_condition() {
        // 2v2: Player 0 & Player 2 on Team 0; Player 1 & Player 3 on Team 1
        let mut world = World::new_match(MatchConfig::symmetric(23, 4, 2));
        let (bx0, bz0) = world
            .terrain
            .find_nearest_passable(UnitKind::Tank, 44.0, 212.0, 10);
        let (bx1, bz1) = world
            .terrain
            .find_nearest_passable(UnitKind::Tank, 212.0, 44.0, 10);

        // Teammate Player 2 has a Barracks on Team 0; Player 1 has a Barracks on Team 1
        let _t0_barrack = world.spawn_match_building(BuildingKind::Barracks, 0, 2, bx0, bz0, 1.0);
        let t1_barrack = world.spawn_match_building(BuildingKind::Barracks, 1, 1, bx1, bz1, 1.0);

        // Kill Player 0's starting Engineer -> Player 0 has 0 Engineers & 0 Barracks -> auto-respawn!
        let p0_eng_idx = (0..world.units.len())
            .find(|&i| world.units.owner[i] == 0)
            .unwrap();
        world.units.hp[p0_eng_idx] = 0.0;

        // 12 seconds = 240 ticks + margin
        for _ in 0..260 {
            world.step();
        }
        assert!(world.counters.engineer_respawns >= 1);
        assert!(
            world.units.owner.contains(&0),
            "Player 0 should receive replacement Engineer at teammate Barracks"
        );

        // Destroy Team 1's only production building -> Team 0 wins!
        let bi1 = world.buildings.index_of(t1_barrack).unwrap();
        world.buildings.hp[bi1] = 0.0;
        world.step();
        assert_eq!(world.winner_team(), Some(0));
    }

    #[test]
    fn world_checkpoint_roundtrip_preserves_exact_state_and_determinism() {
        let mut orig = World::new_scenario("bridge_pathing").unwrap();
        for _ in 0..30 {
            orig.step();
        }
        let bytes = orig
            .to_checkpoint_bytes()
            .expect("checkpoint encode should succeed");
        assert_eq!(&bytes[0..4], CHECKPOINT_MAGIC);
        assert!(
            bytes.len() < 400_000,
            "zstd checkpoint unexpectedly large: {} B",
            bytes.len()
        );

        let mut restored =
            World::from_checkpoint_bytes(&bytes).expect("checkpoint decode should succeed");
        assert_eq!(restored.tick, orig.tick);
        assert_eq!(restored.units.len(), orig.units.len());
        assert_eq!(restored.buildings.len(), orig.buildings.len());
        assert_eq!(restored.units.pos_x, orig.units.pos_x);
        assert_eq!(restored.units.pos_z, orig.units.pos_z);

        // Stepping both worlds forward produces bit-identical trajectories
        for _ in 0..20 {
            orig.step();
            restored.step();
        }
        assert_eq!(restored.units.pos_x, orig.units.pos_x);
        assert_eq!(restored.units.pos_z, orig.units.pos_z);
        assert_eq!(restored.buildings.hp, orig.buildings.hp);
    }

    #[test]
    fn all_six_curated_scenarios_load_and_step_cleanly() {
        for &name in SCENARIO_NAMES {
            let mut w = World::new_scenario(name).unwrap_or_else(|e| panic!("{name}: {e}"));
            let tel0 = w.compute_pathing_telemetry();
            assert_eq!(
                tel0.footprint_terrain_violations, 0,
                "scenario {name} t=0 had {} footprint terrain violations",
                tel0.footprint_terrain_violations
            );
            assert_eq!(
                tel0.footprint_building_violations, 0,
                "scenario {name} t=0 had {} footprint building violations",
                tel0.footprint_building_violations
            );
            for _ in 0..25 {
                w.step();
            }
            let tel = w.compute_pathing_telemetry();
            assert_eq!(
                tel.illegal_terrain_count, 0,
                "scenario {name} had {} illegal terrain intrusions",
                tel.illegal_terrain_count
            );
            assert_eq!(
                tel.building_overlap_count, 0,
                "scenario {name} had {} building overlaps",
                tel.building_overlap_count
            );
            assert_eq!(
                tel.footprint_terrain_violations, 0,
                "scenario {name} had {} footprint terrain violations",
                tel.footprint_terrain_violations
            );
            assert_eq!(
                tel.footprint_building_violations, 0,
                "scenario {name} had {} footprint building violations",
                tel.footprint_building_violations
            );
            assert!(
                tel.severe_air_overlap_pairs == 0,
                "scenario {name} had {} severe air overlaps (worst_ratio={:.2})",
                tel.severe_air_overlap_pairs,
                tel.worst_overlap_ratio
            );
        }
    }

    #[test]
    fn bridge_pathing_prevents_severe_bunching_and_advances_across_bridge() {
        let mut w = World::new_scenario("bridge_pathing").unwrap();
        let init_t0_avg_x: f32 = w
            .units
            .pos_x
            .iter()
            .zip(w.units.team.iter())
            .filter(|&(_, &t)| t == 0)
            .map(|(&x, _)| x)
            .sum::<f32>()
            / (w.units.team.iter().filter(|&&t| t == 0).count().max(1) as f32);

        for tick in 1..=240 {
            w.step();
            if tick % 10 == 0 || (40..=80).contains(&tick) {
                let tel = w.compute_pathing_telemetry();
                assert_eq!(
                    tel.illegal_terrain_count, 0,
                    "tick {tick}: no Tank in Forest/Water/Cliff"
                );
                assert_eq!(
                    tel.building_overlap_count, 0,
                    "tick {tick}: no ground unit inside buildings"
                );
                assert_eq!(
                    tel.severe_ground_overlap_pairs, 0,
                    "tick {tick}: bridge_pathing had severe ground overlap (worst_ratio={:.2})",
                    tel.worst_overlap_ratio
                );
                if tick >= 120 {
                    assert!(
                        tel.stuck_moving_count <= 2,
                        "tick {tick}: too many stuck units along riverbank/bridge: {}/{}",
                        tel.stuck_moving_count,
                        tel.moving_count
                    );
                }
            }
        }

        let tel = w.compute_pathing_telemetry();
        assert_eq!(
            tel.illegal_terrain_count, 0,
            "no Tank in Forest/Water/Cliff"
        );
        assert_eq!(
            tel.building_overlap_count, 0,
            "no ground unit inside buildings"
        );
        assert_eq!(
            tel.severe_ground_overlap_pairs, 0,
            "bridge_pathing had severe ground overlaps (worst_ratio={:.2})",
            tel.worst_overlap_ratio
        );
        assert!(
            tel.worst_overlap_ratio >= 0.60,
            "worst overlap ratio too tight: {:.2}",
            tel.worst_overlap_ratio
        );

        let after_t0_avg_x: f32 = w
            .units
            .pos_x
            .iter()
            .zip(w.units.team.iter())
            .filter(|&(_, &t)| t == 0)
            .map(|(&x, _)| x)
            .sum::<f32>()
            / (w.units.team.iter().filter(|&&t| t == 0).count().max(1) as f32);
        assert!(
            after_t0_avg_x > init_t0_avg_x + 4.0,
            "Team 0 army should advance toward/across bridge: init={init_t0_avg_x:.1} after={after_t0_avg_x:.1}"
        );
    }

    #[test]
    fn heli_reload_micro_prevents_air_stacking() {
        let mut w = World::new_scenario("heli_reload_micro").unwrap();
        // Order all Team 0 low-ammo helicopters to reload at the same Helipad to stress air separation
        let pad_id = (0..w.buildings.len())
            .find(|&bi| {
                w.buildings.team[bi] == 0 && w.buildings.kind[bi] == BuildingKind::Helipad as u8
            })
            .map(|bi| w.buildings.ids[bi])
            .unwrap();
        let heli_ids: Vec<u32> = (0..w.units.len())
            .filter(|&i| w.units.team[i] == 0 && w.units.kind[i] == UnitKind::Helicopter as u8)
            .map(|i| w.units.ids[i])
            .collect();
        w.apply_player_command(PlayerCommand::HelipadReload {
            player_id: 0,
            heli_ids,
            helipad_id: pad_id,
            shift_queue: false,
        });

        for _ in 0..120 {
            w.step();
        }
        let tel = w.compute_pathing_telemetry();
        assert_eq!(
            tel.severe_air_overlap_pairs, 0,
            "helicopters must not stack into one dot (air_overlaps={}, worst_ratio={:.2})",
            tel.air_overlap_pairs, tel.worst_overlap_ratio
        );
    }

    #[test]
    fn bridge_pathing_right_click_move_does_not_stall_on_riverbank() {
        let mut w = World::new_scenario("bridge_pathing").unwrap();
        let t0_ids: Vec<u32> = (0..w.units.len())
            .filter(|&i| w.units.team[i] == 0)
            .map(|i| w.units.ids[i])
            .collect();
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: t0_ids,
            x: 142.0,
            z: 128.0,
            shift_queue: false,
        });

        for step_ticks in [40u32, 40, 60, 60] {
            for _ in 0..step_ticks {
                w.step();
            }
            let tel = w.compute_pathing_telemetry();
            assert_eq!(tel.illegal_terrain_count, 0);
            assert_eq!(tel.building_overlap_count, 0);
            assert_eq!(tel.footprint_terrain_violations, 0);
            assert_eq!(tel.footprint_building_violations, 0);
            assert_eq!(tel.severe_ground_overlap_pairs, 0);
            assert!(
                tel.stuck_moving_count <= 2,
                "tick {}: too many stuck units after right-click bridge move: {}/{}",
                w.tick,
                tel.stuck_moving_count,
                tel.moving_count
            );
        }
    }

    #[test]
    fn footprint_legality_and_continuous_motion_metrics_across_bridge_and_32p() {
        // 1. bridge_pathing: verify 0 footprint terrain/building violations & healthy continuous motion metrics
        let mut wb = World::new_scenario("bridge_pathing").unwrap();
        let t0_ids: Vec<u32> = (0..wb.units.len())
            .filter(|&i| wb.units.team[i] == 0)
            .map(|i| wb.units.ids[i])
            .collect();
        wb.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: t0_ids,
            x: 146.0,
            z: 110.0,
            shift_queue: false,
        });
        wb.reset_motion_metrics();
        for tick in 1..=200 {
            wb.step();
            if tick % 20 == 0 {
                let tel = wb.compute_pathing_telemetry();
                assert_eq!(
                    tel.footprint_terrain_violations, 0,
                    "bridge_pathing tick {tick}: ground footprint hit water/cliff/forest"
                );
                assert_eq!(
                    tel.footprint_building_violations, 0,
                    "bridge_pathing tick {tick}: ground footprint clipped building AABB"
                );
            }
        }
        let tel_b = wb.compute_pathing_telemetry();
        assert!(
            tel_b.avg_path_tortuosity >= 1.0 && tel_b.avg_path_tortuosity <= 2.2,
            "bridge_pathing tortuosity out of healthy range: {:.2}",
            tel_b.avg_path_tortuosity
        );
        assert!(
            tel_b.angular_thrash_events <= 6,
            "bridge_pathing had excessive angular thrash events: {}",
            tel_b.angular_thrash_events
        );

        // 1b. infantry_bridge: verify completed river/bridge crossings cleanly without symmetric wipeout
        let mut wi = World::new_scenario("infantry_bridge").unwrap();
        wi.reset_motion_metrics();
        for _ in 0..240 {
            wi.step();
        }
        let tel_i = wi.compute_pathing_telemetry();
        assert_eq!(tel_i.footprint_terrain_violations, 0);
        assert_eq!(tel_i.footprint_building_violations, 0);
        assert!(
            tel_i.chokepoint_crossings >= 8,
            "infantry_bridge should record completed river/bridge crossings (got {})",
            tel_i.chokepoint_crossings
        );

        // Resetting motion metrics clears cumulative window counters cleanly
        wb.reset_motion_metrics();
        let tel_reset = wb.compute_pathing_telemetry();
        assert_eq!(tel_reset.angular_thrash_events, 0);
        assert_eq!(tel_reset.stutter_ticks, 0);
        assert_eq!(tel_reset.chokepoint_crossings, 0);
        assert!((tel_reset.avg_path_tortuosity - 1.0).abs() < 1e-4);

        // 2. strategic_zoom_32p: verify 0 footprint violations across 32-player army maneuvers
        let mut w32 = World::new_scenario("strategic_zoom_32p").unwrap();
        w32.reset_motion_metrics();
        for tick in 1..=120 {
            w32.step();
            if tick % 20 == 0 {
                let tel = w32.compute_pathing_telemetry();
                assert_eq!(
                    tel.footprint_terrain_violations, 0,
                    "strategic_zoom_32p tick {tick}: ground footprint hit water/cliff/forest"
                );
                assert_eq!(
                    tel.footprint_building_violations, 0,
                    "strategic_zoom_32p tick {tick}: ground footprint clipped building AABB"
                );
                assert_eq!(tel.severe_ground_overlap_pairs, 0);
            }
        }
        let tel_32 = w32.compute_pathing_telemetry();
        assert!(
            tel_32.avg_path_tortuosity >= 1.0 && tel_32.avg_path_tortuosity <= 2.0,
            "strategic_zoom_32p tortuosity out of healthy range: {:.2}",
            tel_32.avg_path_tortuosity
        );
    }

    #[test]
    fn garrisoned_civilian_building_publishes_occupant_team_without_fow_leak() {
        use crate::abi::{
            BLDG_ENTITY_ID, BLDG_META_PACKED, BUILDING_STRIDE_WORDS, HDR_BUILDING_COUNT,
        };
        use crate::types::NEUTRAL_ID;

        let mut w = World::new_scenario("forest_garrison_ambush").unwrap();
        // Step enough ticks for Team 0's 4 Infantry to garrison the civilian building
        for _ in 0..45 {
            w.step();
        }
        let civ_bi = (0..w.buildings.len())
            .find(|&bi| w.buildings.garrison_count[bi] > 0)
            .expect("forest_garrison_ambush should have a garrisoned civilian building");
        let civ_id = w.buildings.ids[civ_bi];
        assert_eq!(w.building_garrison_occupant(civ_bi), Some((0, 0)));

        let mut snap = RenderSnapshotBuffer::new(256, 128, 128, 256);
        let find_bldg_meta = |s: &RenderSnapshotBuffer| -> (u8, u8, u8) {
            let count = s.header[HDR_BUILDING_COUNT] as usize;
            for idx in 0..count {
                let base = idx * BUILDING_STRIDE_WORDS;
                if s.buildings[base + BLDG_ENTITY_ID] == civ_id {
                    let meta = s.buildings[base + BLDG_META_PACKED];
                    let team = ((meta >> 8) & 0xFF) as u8;
                    let owner = ((meta >> 16) & 0xFF) as u8;
                    let garr = ((meta >> 24) & 0xFF) as u8;
                    return (team, owner, garr);
                }
            }
            panic!("civilian building {civ_id} missing from snapshot");
        };

        // 1. Friendly viewer (Team 0) sees Team 0 ownership & exact garrison count
        w.local_team_id = 0;
        snap.write_from_world(&w, 0.0);
        let (t0, o0, g0) = find_bldg_meta(&snap);
        assert_eq!(
            t0, 0,
            "friendly viewer must see occupant team 0 on garrisoned civilian building"
        );
        assert_eq!(o0, 0);
        assert!(g0 > 0);

        // 2. #27: Opposing viewer (Team 1) sees live occupant team & count whenever the
        //    civilian building is inside Team 1's live Visible (non-FoW) vision, and retains
        //    sticky last-seen state once it drops into Explored Shroud (zero live leaks!).
        w.local_team_id = 1;
        w.fow.omniscient_override = false;
        let cx = w.buildings.pos_x[civ_bi];
        let cz = w.buildings.pos_z[civ_bi];
        // Clear any pre-existing Team 1 units near the building so we control visibility cleanly
        for ui in 0..w.units.len() {
            if w.units.team[ui] == 1 {
                w.units.pos_x[ui] = 240.0;
                w.units.pos_z[ui] = 16.0;
            }
        }
        let scout = w.spawn_match_unit(UnitKind::Helicopter, 1, 1, cx + 6.0, cz, 0.0);
        w.refresh_spatial_and_fow();
        assert!(w.fow.is_live_visible(1, cx, cz));
        snap.write_from_world(&w, 0.0);
        let (t1_vis, _o1_vis, g1_vis) = find_bldg_meta(&snap);
        assert_eq!(
            t1_vis, 0,
            "Visible civilian building must expose live occupant team 0"
        );
        assert_eq!(
            g1_vis, g0,
            "Visible civilian building must expose live garrison count"
        );

        // 3. Move scout away so building enters Explored (Shroud) FoW, then ungarrison Team 0 ->
        //    Team 1 MUST still see the sticky last-seen (team=0, count=g0) with zero live leak!
        let si = w.units.index_of(scout).unwrap();
        w.units.pos_x[si] = 240.0;
        w.units.pos_z[si] = 16.0;
        w.refresh_spatial_and_fow();
        assert_eq!(w.fow.state_at(1, cx, cz), crate::types::FowState::Shroud);
        w.apply_player_command(PlayerCommand::Ungarrison {
            player_id: 0,
            building_id: civ_id,
        });
        w.refresh_spatial_and_fow();
        snap.write_from_world(&w, 0.0);
        let (t1_fow, _o1_fow, g1_fow) = find_bldg_meta(&snap);
        assert_eq!(
            t1_fow, 0,
            "Shroud civilian building must retain sticky last-seen team"
        );
        assert_eq!(
            g1_fow, g0,
            "Shroud civilian building must retain sticky last-seen garrison count"
        );

        // 4. Re-scout -> snapshot updates immediately to neutral / 0!
        let si = w.units.index_of(scout).unwrap();
        w.units.pos_x[si] = cx + 6.0;
        w.units.pos_z[si] = cz;
        w.refresh_spatial_and_fow();
        snap.write_from_world(&w, 0.0);
        let (t1_rescout, o1_rescout, g1_rescout) = find_bldg_meta(&snap);
        assert_eq!(
            t1_rescout, NEUTRAL_ID,
            "Re-scouted empty building must update to NEUTRAL"
        );
        assert_eq!(o1_rescout, NEUTRAL_ID);
        assert_eq!(g1_rescout, 0);

        // 5. Friendly viewer also sees NEUTRAL (255) & count 0 after ungarrison
        w.local_team_id = 0;
        snap.write_from_world(&w, 0.0);
        let (t_empty, o_empty, g_empty) = find_bldg_meta(&snap);
        assert_eq!(t_empty, NEUTRAL_ID);
        assert_eq!(o_empty, NEUTRAL_ID);
        assert_eq!(g_empty, 0);
    }

    #[test]
    fn garrison_order_clears_when_civilian_building_is_full() {
        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let civ_bi = (0..w.buildings.len())
            .find(|&bi| {
                BuildingKind::from_u8(w.buildings.kind[bi]) == Some(BuildingKind::CivilianSmall)
            })
            .expect("match map should have a CivilianSmall building");
        let civ_id = w.buildings.ids[civ_bi];
        let cx = w.buildings.pos_x[civ_bi];
        let cz = w.buildings.pos_z[civ_bi];
        let cap = BuildingKind::CivilianSmall.garrison_capacity() as usize;

        // Spawn cap + 6 Team 0 Infantry around the civilian house and order ALL of them to garrison
        let mut inf_ids = Vec::with_capacity(cap + 6);
        for k in 0..(cap + 6) {
            let ang = (k as f32) * std::f32::consts::TAU / ((cap + 6) as f32);
            let id = w.spawn_match_unit(
                UnitKind::Infantry,
                0,
                0,
                cx + ang.cos() * 6.0,
                cz + ang.sin() * 6.0,
                0.0,
            );
            inf_ids.push(id);
        }
        w.apply_player_command(PlayerCommand::Garrison {
            player_id: 0,
            unit_ids: inf_ids.clone(),
            building_id: civ_id,
            shift_queue: false,
        });

        for _ in 0..80 {
            w.step();
        }

        let b_idx = w.buildings.index_of(civ_id).unwrap();
        assert_eq!(
            w.buildings.garrison_count[b_idx] as usize, cap,
            "civilian building should be completely full"
        );
        // Every remaining un-garrisoned Infantry must have cleared its Garrison order & not be stuck
        let remaining_with_garrison = inf_ids
            .iter()
            .filter_map(|&uid| w.units.index_of(uid))
            .filter(|&ui| (w.units.flags[ui] & crate::types::UNIT_FLAG_GARRISONED) == 0)
            .filter(|&ui| !w.units.order_queue[ui].is_empty())
            .count();
        assert_eq!(
            remaining_with_garrison, 0,
            "excess Infantry must clear their Garrison order once building reaches capacity"
        );
        let tel = w.compute_pathing_telemetry();
        assert_eq!(tel.stuck_moving_count, 0);
        assert_eq!(tel.footprint_building_violations, 0);
    }

    #[test]
    fn unified_move_fires_while_moving_with_accuracy_penalty() {
        use crate::combat::{spread_angle, INF_RIFLE_RANGE, TANK_CANNON_RANGE};

        // 1. Moving spread penalty is strictly larger than stationary spread
        assert!(
            spread_angle(10.0, INF_RIFLE_RANGE, 0.02, 0.08, 1.4, true, 0.06)
                > spread_angle(10.0, INF_RIFLE_RANGE, 0.02, 0.08, 1.4, false, 0.06)
        );
        assert!(
            spread_angle(14.0, TANK_CANNON_RANGE, 0.015, 0.10, 1.8, true, 0.09)
                > spread_angle(14.0, TANK_CANNON_RANGE, 0.015, 0.10, 1.8, false, 0.09)
        );

        // 2. Tanks & Infantry under a normal Move order fire while continuing to advance
        let mut w = World::new_match(MatchConfig::skirmish_1v1(99));
        let t0 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 52.0, 200.0, 0.0);
        let i0 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 52.0, 203.0, 0.0);
        let _enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 64.0, 201.0, std::f32::consts::PI);
        w.refresh_spatial_and_fow();

        let start_x = w.units.pos_x[w.units.index_of(t0).unwrap()];
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![t0, i0],
            x: 82.0,
            z: 200.0,
            shift_queue: false,
        });

        let mut shots_while_moving = 0u32;
        for _ in 0..40 {
            w.step();
            if !w.fx.shots.is_empty() || !w.projectiles.is_empty() {
                shots_while_moving += 1;
            }
        }
        assert!(
            shots_while_moving > 0,
            "units under unified Move must fire automatically while moving"
        );
        if let Some(ti) = w.units.index_of(t0) {
            assert!(
                w.units.pos_x[ti] > start_x + 4.0,
                "Tank must keep advancing while firing on Move (start={start_x:.1}, now={:.1})",
                w.units.pos_x[ti]
            );
        }
    }

    #[test]
    fn explicit_fortify_and_unfortify_handle_mixed_infantry_groups() {
        use crate::types::{UNIT_FLAG_FORTIFIED, UNIT_FLAG_SELECTED};

        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let inf_a = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 50.0, 205.0, 0.0);
        let inf_b = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 52.0, 205.0, 0.0);
        // Pre-fortify only inf_a (creating a mixed fortified + unfortified group)
        let idx_a = w.units.index_of(inf_a).unwrap();
        let idx_b = w.units.index_of(inf_b).unwrap();
        w.units.flags[idx_a] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_SELECTED;
        w.units.flags[idx_b] |= UNIT_FLAG_SELECTED;

        // Explicit Fortify (param0 = 1) fortifies inf_b while keeping inf_a fortified
        w.apply_command(SimCommand {
            cmd_type: CommandType::ToggleFortify,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 1,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 0.0,
            arg3: 0.0,
        });
        for _ in 0..80 {
            w.step();
        }
        assert_ne!(
            w.units.flags[w.units.index_of(inf_a).unwrap()] & UNIT_FLAG_FORTIFIED,
            0
        );
        assert_ne!(
            w.units.flags[w.units.index_of(inf_b).unwrap()] & UNIT_FLAG_FORTIFIED,
            0
        );

        // Explicit Unfortify (param0 = 2) unfortifies both cleanly
        w.apply_command(SimCommand {
            cmd_type: CommandType::ToggleFortify,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 2,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 0.0,
            arg3: 0.0,
        });
        for _ in 0..50 {
            w.step();
        }
        assert_eq!(
            w.units.flags[w.units.index_of(inf_a).unwrap()] & UNIT_FLAG_FORTIFIED,
            0
        );
        assert_eq!(
            w.units.flags[w.units.index_of(inf_b).unwrap()] & UNIT_FLAG_FORTIFIED,
            0
        );
    }

    #[test]
    fn infantry_bridge_crossing_stays_flush_on_deck_and_clear_of_water() {
        use crate::terrain::BRIDGE_DECK_HEIGHT;

        let mut w = World::new_scenario("infantry_bridge").unwrap();
        w.reset_motion_metrics();

        let mut observed_on_bridge = 0u32;
        for tick in 1..=260 {
            w.step();
            for i in 0..w.units.len() {
                if w.units.kind[i] == UnitKind::Infantry as u8 {
                    let cell = w.terrain.cell_at_world(w.units.pos_x[i], w.units.pos_z[i]);
                    if cell == TerrainCell::Bridge {
                        observed_on_bridge += 1;
                        let py = w.units.pos_y[i];
                        assert!(
                            (py - BRIDGE_DECK_HEIGHT).abs() <= 0.12,
                            "tick {tick}: Infantry on bridge must stand flush on deck ({BRIDGE_DECK_HEIGHT}), got y={py:.3}"
                        );
                    }
                }
            }
            if tick % 20 == 0 {
                let tel = w.compute_pathing_telemetry();
                assert_eq!(tel.footprint_terrain_violations, 0);
                assert_eq!(tel.footprint_building_violations, 0);
                assert_eq!(tel.severe_ground_overlap_pairs, 0);
                assert_eq!(tel.stuck_moving_count, 0);
            }
        }
        assert!(
            observed_on_bridge > 40,
            "Infantry should traverse the bridge deck"
        );
        let tel = w.compute_pathing_telemetry();
        assert!(
            tel.chokepoint_crossings >= 8,
            "Infantry squad should complete bridge crossings (got {})",
            tel.chokepoint_crossings
        );
    }

    #[test]
    fn entity_id_selection_survives_swap_remove_compaction_cleanly() {
        use crate::types::UNIT_FLAG_SELECTED;

        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let u1 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 48.0, 206.0, 0.0);
        let u2 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 50.0, 206.0, 0.0);
        let u3 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 53.0, 206.0, 0.0);
        let u4 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 56.0, 206.0, 0.0);

        // Kill u1 & u2 so swap_remove shuffles u3 & u4 into lower SoA array slots!
        for dead_id in [u1, u2] {
            if let Some(idx) = w.units.index_of(dead_id) {
                w.units.hp[idx] = 0.0;
            }
        }
        w.step();

        // Recall control group [u2 (dead), u3 (alive), u4 (alive)] -> selects EXACTLY u3 & u4
        let count = w.select_entity_ids(0, &[u2, u3, u4]);
        assert_eq!(count, 2);
        let mut selected: Vec<u32> = (0..w.units.len())
            .filter(|&i| (w.units.flags[i] & UNIT_FLAG_SELECTED) != 0)
            .map(|i| w.units.ids[i])
            .collect();
        selected.sort_unstable();
        assert_eq!(selected, vec![u3, u4]);
    }

    #[test]
    fn bridge_deck_sample_height_is_flat_across_all_quadrants_next_to_water() {
        use crate::terrain::BRIDGE_DECK_HEIGHT;

        let (grid, _) = generate_procedural_map(42, 256, 256, 2, MapBiome::TemperateTown);
        let mut water_adj_bridge_cells = 0u32;

        for iz in 108..=148 {
            for ix in 108..=148 {
                if grid.cell_at(ix, iz) != TerrainCell::Bridge {
                    continue;
                }
                let adj_water = grid.cell_at(ix - 1, iz) == TerrainCell::Water
                    || grid.cell_at(ix + 1, iz) == TerrainCell::Water
                    || grid.cell_at(ix, iz - 1) == TerrainCell::Water
                    || grid.cell_at(ix, iz + 1) == TerrainCell::Water;
                if !adj_water {
                    continue;
                }
                water_adj_bridge_cells += 1;
                for &ox in &[0.15_f32, 0.85_f32] {
                    for &oz in &[0.15_f32, 0.85_f32] {
                        let h = grid.sample_height(ix as f32 + ox, iz as f32 + oz);
                        assert!(
                            (h - BRIDGE_DECK_HEIGHT).abs() < 1e-5,
                            "water-adjacent bridge cell ({ix},{iz}) offset ({ox},{oz}) sampled {h}, expected flat {BRIDGE_DECK_HEIGHT}"
                        );
                    }
                }
            }
        }
        assert!(
            water_adj_bridge_cells >= 12,
            "expected water-adjacent central bridge cells, found {water_adj_bridge_cells}"
        );
    }

    #[test]
    fn tank_turret_returns_forward_after_five_seconds_without_target() {
        use crate::types::wrap_angle;

        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let tank_id = w.spawn_match_unit(UnitKind::Tank, 0, 0, 50.0, 206.0, 0.0);
        // Rotate turret 90° off-axis from hull (simulating having just finished engaging a flank enemy)
        let ti = w.units.index_of(tank_id).unwrap();
        w.units.hull_heading[ti] = 0.0;
        w.units.turret_heading[ti] = std::f32::consts::FRAC_PI_2;
        w.units.no_target_ticks[ti] = 0;

        // #4: When stopped, the turret stays pointed where it last aimed indefinitely (> 6s)!
        for _ in 0..130 {
            w.step();
        }
        let ti = w.units.index_of(tank_id).unwrap();
        assert!(
            wrap_angle(w.units.turret_heading[ti] - w.units.hull_heading[ti]).abs() > 1.2,
            "stopped Tank turret must NOT reset to forward while stationary"
        );

        // Once the Tank moves (`speed > 0.25`) for > 5.0s without a target, turret smoothly centers forward!
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![tank_id],
            x: 115.0,
            z: 206.0,
            shift_queue: false,
        });
        for _ in 0..135 {
            w.step();
        }
        let ti = w.units.index_of(tank_id).unwrap();
        let err = wrap_angle(w.units.turret_heading[ti] - w.units.hull_heading[ti]).abs();
        assert!(
            err < 0.05,
            "Moving Tank turret must smoothly return to hull forward after 5 s without target (err={err:.3})"
        );
    }

    #[test]
    fn smart_friendly_fire_avoidance_holds_fire_and_prefers_safe_target() {
        let mut w = World::new_match(MatchConfig::skirmish_1v1(31));
        let (x, z) = w
            .terrain
            .find_nearest_passable(UnitKind::Tank, 48.0, 208.0, 12);

        // 1. Friendly Infantry stands right next to enemy Tank (inside Tank splash + LoF) -> Tank MUST hold fire
        let tank0 = w.spawn_match_unit(UnitKind::Tank, 0, 0, x, z, 0.0);
        let ally_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, x + 10.0, z + 0.3, 0.0);
        let enemy_blocked = w.spawn_match_unit(UnitKind::Tank, 1, 1, x + 11.2, z, 0.0);
        // Keep ally & enemy stationary so we test pure FF discipline
        if let Some(ei) = w.units.index_of(enemy_blocked) {
            w.units.weapon_cd[ei] = 99.0;
        }
        if let Some(ai) = w.units.index_of(ally_inf) {
            w.units.weapon_cd[ai] = 99.0;
            w.units.secondary_cd[ai] = 99.0;
        }
        w.refresh_spatial_and_fow();

        for _ in 0..45 {
            w.step();
        }
        assert_eq!(
            w.counters.friendly_fire_hits, 0,
            "Tank must hold fire when friendly Infantry sits in line of fire / blast radius"
        );
        assert!(
            w.units.index_of(ally_inf).is_some(),
            "friendly Infantry must remain unharmed"
        );
        let ally_hp = w.units.hp[w.units.index_of(ally_inf).unwrap()];
        assert_eq!(ally_hp, UnitKind::Infantry.max_hp());

        // 2. Now spawn a second enemy Tank off to the flank with a SAFE firing lane -> Tank switches & fires!
        let enemy_safe = w.spawn_match_unit(UnitKind::Tank, 1, 1, x + 2.0, z - 12.0, 0.0);
        if let Some(ei) = w.units.index_of(enemy_safe) {
            w.units.weapon_cd[ei] = 99.0;
        }
        w.refresh_spatial_and_fow();
        let safe_init_hp = w.units.hp[w.units.index_of(enemy_safe).unwrap()];

        for _ in 0..60 {
            w.step();
        }
        assert_eq!(w.counters.friendly_fire_hits, 0, "still zero friendly fire");
        let safe_hp_after = w
            .units
            .index_of(enemy_safe)
            .map_or(0.0, |idx| w.units.hp[idx]);
        assert!(
            safe_hp_after < safe_init_hp,
            "Tank should engage the safe alternative enemy target (before={safe_init_hp}, after={safe_hp_after})"
        );
        let _ = tank0;
    }

    #[test]
    fn infantry_squad_moves_smoothly_with_wider_spacing_and_zero_vibration() {
        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let mut squad = Vec::new();
        for k in 0..10 {
            let id = w.spawn_match_unit(
                UnitKind::Infantry,
                0,
                0,
                46.0 + ((k % 5) as f32) * 1.9,
                206.0 + ((k / 5) as f32) * 1.9,
                0.0,
            );
            squad.push(id);
        }
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: squad,
            x: 68.0,
            z: 204.0,
            shift_queue: false,
        });
        w.reset_motion_metrics();

        for _ in 0..140 {
            w.step();
        }
        let tel = w.compute_pathing_telemetry();
        assert_eq!(tel.angular_thrash_events, 0, "zero vibration/thrash");
        assert_eq!(tel.severe_ground_overlap_pairs, 0);
        assert_eq!(tel.footprint_terrain_violations, 0);
        assert_eq!(tel.footprint_building_violations, 0);
        assert!(
            tel.min_neighbor_dist >= 1.30,
            "friendly Infantry should keep generous readable spacing (min_neighbor_dist={:.2})",
            tel.min_neighbor_dist
        );
    }

    #[test]
    fn multi_building_selection_and_shift_toggle() {
        use crate::abi::CMD_FLAG_SHIFT_QUEUE;
        use crate::types::BLDG_FLAG_SELECTED;

        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let b1 = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 44.5, 212.5, 1.0);
        let b2 = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 52.5, 212.5, 1.0);
        let b3 = w.spawn_match_building(BuildingKind::Factory, 0, 0, 60.5, 212.5, 1.0);

        // 1. Atomic multi-building selection (control group / double-click same type)
        let n = w.select_building_ids(0, &[b1, b2]);
        assert_eq!(n, 2);
        assert_ne!(
            w.buildings.flags[w.buildings.index_of(b1).unwrap()] & BLDG_FLAG_SELECTED,
            0
        );
        assert_ne!(
            w.buildings.flags[w.buildings.index_of(b2).unwrap()] & BLDG_FLAG_SELECTED,
            0
        );
        assert_eq!(
            w.buildings.flags[w.buildings.index_of(b3).unwrap()] & BLDG_FLAG_SELECTED,
            0
        );

        // 2. Shift+SelectBuilding adds b3 and toggles b1 off
        w.apply_command(SimCommand {
            cmd_type: CommandType::SelectBuilding,
            player_id: 0,
            team_id: 0,
            flags: CMD_FLAG_SHIFT_QUEUE,
            target_entity_id: b3,
            param0: 0,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 0.0,
            arg3: 0.0,
        });
        assert_ne!(
            w.buildings.flags[w.buildings.index_of(b3).unwrap()] & BLDG_FLAG_SELECTED,
            0
        );
        w.apply_command(SimCommand {
            cmd_type: CommandType::SelectBuilding,
            player_id: 0,
            team_id: 0,
            flags: CMD_FLAG_SHIFT_QUEUE,
            target_entity_id: b1,
            param0: 0,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 0.0,
            arg3: 0.0,
        });
        assert_eq!(
            w.buildings.flags[w.buildings.index_of(b1).unwrap()] & BLDG_FLAG_SELECTED,
            0
        );
        assert_ne!(
            w.buildings.flags[w.buildings.index_of(b2).unwrap()] & BLDG_FLAG_SELECTED,
            0
        );
        assert_ne!(
            w.buildings.flags[w.buildings.index_of(b3).unwrap()] & BLDG_FLAG_SELECTED,
            0
        );
    }

    #[test]
    fn fresh_engineer_starts_with_auto_flags_clear_and_activates_on_first_command() {
        use crate::abi::{HDR_UNIT_COUNT, UNIT_ENTITY_ID, UNIT_FLAGS, UNIT_STRIDE_WORDS};
        use crate::types::{UNIT_FLAG_AUTO_REPAIR, UNIT_FLAG_AUTO_SCRAP};

        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 48.0, 206.0, 0.0);
        w.refresh_spatial_and_fow();

        let mut snap = RenderSnapshotBuffer::new(256, 128, 128, 256);
        let read_flags = |s: &RenderSnapshotBuffer| -> u32 {
            let count = s.header[HDR_UNIT_COUNT] as usize;
            for idx in 0..count {
                let base = idx * UNIT_STRIDE_WORDS;
                if s.units[base + UNIT_ENTITY_ID] == eng {
                    return s.units[base + UNIT_FLAGS];
                }
            }
            panic!("engineer missing from snapshot");
        };

        // Newly spawned Engineer MUST have AUTO_REPAIR == 0 and AUTO_SCRAP == 0
        snap.write_from_world(&w, 0.0);
        let f0 = read_flags(&snap);
        assert_eq!(f0 & UNIT_FLAG_AUTO_REPAIR, 0);
        assert_eq!(f0 & UNIT_FLAG_AUTO_SCRAP, 0);

        // First EngineerAutoMode enabling auto_reclaim sets UNIT_FLAG_AUTO_SCRAP immediately
        w.apply_player_command(PlayerCommand::EngineerAutoMode {
            player_id: 0,
            engineer_ids: vec![eng],
            auto_repair: false,
            auto_reclaim: true,
            reclaim_center_x: 48.0,
            reclaim_center_z: 206.0,
            reclaim_radius: 24.0,
        });
        snap.write_from_world(&w, 0.0);
        let f1 = read_flags(&snap);
        assert_eq!(f1 & UNIT_FLAG_AUTO_REPAIR, 0);
        assert_ne!(f1 & UNIT_FLAG_AUTO_SCRAP, 0);
    }

    #[test]
    fn point_blank_combat_does_not_panic_in_friendly_fire_check() {
        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let (x, z) = w
            .terrain
            .find_nearest_passable(UnitKind::Infantry, 52.0, 206.0, 10);
        let _bldg = w.spawn_match_building(BuildingKind::Barracks, 0, 0, x - 4.0, z, 1.0);
        let inf0 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, x, z, 0.0);
        let inf1 = w.spawn_match_unit(UnitKind::Infantry, 1, 1, x + 2.0, z, std::f32::consts::PI);
        // Place opposing Infantry point-blank (dist = 0.5 < 0.8) right next to a friendly Barracks
        let i0 = w.units.index_of(inf0).unwrap();
        let i1 = w.units.index_of(inf1).unwrap();
        w.units.pos_x[i1] = w.units.pos_x[i0] + 0.5;
        w.units.pos_z[i1] = w.units.pos_z[i0];
        w.refresh_spatial_and_fow();

        // Must never panic in `is_shot_safe_from_friendly_fire` clamp when dist < 0.8!
        for _ in 0..15 {
            w.step();
        }
    }
}

#[cfg(test)]
mod balance_tests {
    use super::*;
    use crate::abi::{
        FX_END_X, FX_END_Y, FX_END_Z, FX_EVENT_STRIDE_WORDS, FX_KIND_BUILDING_COLLAPSE,
        FX_KIND_IMPACT_EXPLOSION, FX_KIND_ORDNANCE_LAUNCH, FX_KIND_SHOT_TRACER, FX_KIND_UNIT_DEATH,
        FX_META_PACKED, FX_POS_Y, FX_SCALE_OR_AGE, HUD_FX_EVENT_COUNT,
    };
    use crate::combat::{acquire_and_plan_fire_detailed, execute_fire_actions, spread_angle};
    use crate::types::{
        COLLAPSE_EJECT_HP_RATIO, UNIT_FLAG_FORTIFIED, UNIT_FLAG_GARRISONED, UNIT_FLAG_LOW_AMMO,
        UNIT_FLAG_MOVING, UNIT_FLAG_STEALTH,
    };

    /// Creates a flat, open-ground 1v1 test arena (cleared of starting units/buildings)
    /// so every RPS micro-duel measures pure DESIGN.md combat balance deterministically.
    fn new_open_arena(seed: u64) -> World {
        let mut w = World::new_match(MatchConfig::skirmish_1v1(seed));
        w.units = UnitStore::with_capacity(64);
        w.buildings = BuildingStore::with_capacity(16);
        w.scrap = ScrapStore::with_capacity(32);
        w.projectiles = ProjectileStore::with_capacity(128);
        for ps in &mut w.players {
            ps.unit_count = 0;
            ps.has_built_production = false;
        }
        w.terrain.river_sdf.fill(32.0);
        w.terrain.bridges.clear();
        w.map_features = MapFeatures::default();
        for z in 60..200 {
            for x in 60..200 {
                let idx = w.terrain.index(x, z);
                w.terrain.cells[idx] = TerrainCell::Open as u8;
                w.terrain.heights[idx] = 1.0;
                w.terrain.building_occ[idx] = 0;
            }
        }
        w.refresh_spatial_and_fow();
        w
    }

    fn alive_count(w: &World, team: u8, kind: UnitKind) -> usize {
        (0..w.units.len())
            .filter(|&i| w.units.team[i] == team && w.units.kind[i] == kind as u8)
            .count()
    }

    #[test]
    fn rps_1_close_range_infantry_defeat_tank_with_bazookas() {
        let mut w = new_open_arena(101);
        let cx = 128.0_f32;
        let cz = 128.0_f32;

        // 1 Tank (team 1) at center facing west
        let _tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, cx, cz, std::f32::consts::PI);

        // 4 fortified Infantry (team 0) flanking the Tank's sides & rear (exploiting #19 directional armor;
        // only fortified or garrisoned Infantry can fire Bazookas!)
        let offsets = [-2.2_f32, -1.2, 1.2, 2.2];
        for &ang in &offsets {
            let ix = cx - 5.0 * ang.cos();
            let iz = cz + 5.0 * ang.sin();
            let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, ix, iz, 0.0);
            let ui = w.units.index_of(uid).unwrap();
            w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
        }
        w.refresh_spatial_and_fow();

        let mut bazookas_fired = 0usize;
        let mut tank_died_tick = None;
        for t in 1..=240 {
            w.step();
            bazookas_fired +=
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                    .count();
            if alive_count(&w, 1, UnitKind::Tank) == 0 {
                tank_died_tick = Some(t);
                break;
            }
        }

        let inf_left = alive_count(&w, 0, UnitKind::Infantry);
        assert!(
            tank_died_tick.is_some(),
            "4 close-range Infantry should destroy 1 Tank within 12s"
        );
        assert!(
            bazookas_fired >= 6,
            "Infantry should use bazookas against Tank, got {bazookas_fired}"
        );
        assert!(
            inf_left >= 2,
            "At least 2 of 4 close-range Infantry should survive killing 1 Tank, got {inf_left}"
        );
    }

    #[test]
    fn rps_2_long_range_tank_outranges_and_defeats_fortified_infantry() {
        let mut w = new_open_arena(102);
        // 2 Fortified Infantry at 28.6 tiles (strictly outside 28-tile bazooka range, inside 30-tile Tank sight & 36-tile Tank range)
        let tank_id = w.spawn_match_unit(UnitKind::Tank, 0, 0, 99.5, 128.0, 0.0);

        let inf_a =
            w.spawn_match_unit(UnitKind::Infantry, 1, 1, 128.0, 126.2, std::f32::consts::PI);
        let inf_b =
            w.spawn_match_unit(UnitKind::Infantry, 1, 1, 128.0, 129.8, std::f32::consts::PI);
        for uid in [inf_a, inf_b] {
            let ui = w.units.index_of(uid).unwrap();
            w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
        }
        w.refresh_spatial_and_fow();

        // #18: Tank shells are very ineffective against fortified Infantry (~0.10x raw damage),
        // so fortified Infantry survive many shells (> 20s) while Tank safely outranges them at 29.5 tiles.
        let mut shells_fired = 0usize;
        for _ in 1..=400 {
            w.step();
            shells_fired +=
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::TankShell && b.team == 0)
                    .count();
        }
        assert!(
            shells_fired >= 7,
            "Tank at 29.5 tiles should fire sustained shells, got {shells_fired}"
        );
        assert!(
            alive_count(&w, 1, UnitKind::Infantry) >= 1,
            "Fortified Infantry must survive sustained Tank shell bombardment (#18)"
        );
        let ti = w
            .units
            .index_of(tank_id)
            .expect("Tank should survive outranging Fortified Infantry");
        assert!(
            (w.units.hp[ti] - UnitKind::Tank.max_hp()).abs() < 1e-3,
            "Tank at 29.5 tiles should outrange 28-tile Infantry bazookas and take 0 dmg, hp={}",
            w.units.hp[ti]
        );
    }

    #[test]
    fn rps_3_infantry_shred_helicopter_with_rifles() {
        let mut w = new_open_arena(103);
        let cx = 128.0_f32;
        let cz = 128.0_f32;

        // 1 loaded Helicopter (team 1) at center
        let _heli = w.spawn_match_unit(UnitKind::Helicopter, 1, 1, cx, cz, std::f32::consts::PI);

        // 4 fortified Infantry (team 0) spread along an arc 10 tiles away so a single rocket doesn't wipe all 4
        for &ang in &[-0.9_f32, -0.3, 0.3, 0.9] {
            let ix = cx - 10.0 * ang.cos();
            let iz = cz + 10.0 * ang.sin();
            let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, ix, iz, 0.0);
            let ui = w.units.index_of(uid).unwrap();
            w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
        }
        w.refresh_spatial_and_fow();

        let mut rifle_shots = 0usize;
        let mut bazooka_shots = 0usize;
        let mut heli_died_tick = None;
        for t in 1..=200 {
            w.step();
            rifle_shots +=
                w.fx.shots
                    .iter()
                    .filter(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
                    .count();
            bazooka_shots +=
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                    .count();
            if alive_count(&w, 1, UnitKind::Helicopter) == 0 {
                heli_died_tick = Some(t);
                break;
            }
        }

        let inf_left = alive_count(&w, 0, UnitKind::Infantry);
        assert!(
            heli_died_tick.is_some(),
            "4 Infantry should shoot down 1 Helicopter cleanly with Bazookas"
        );
        assert_eq!(
            rifle_shots, 0,
            "#24: Infantry must NEVER fire rifles at Helicopters, got {rifle_shots}"
        );
        assert!(
            bazooka_shots >= 4,
            "#24: Infantry must engage Helicopters exclusively with Bazookas, got {bazooka_shots}"
        );
        assert!(
            inf_left >= 2,
            "At least 2 Infantry should survive downing 1 Helicopter, got {inf_left}"
        );
    }

    #[test]
    fn rps_4_two_loaded_helicopters_destroy_tank_decisively() {
        let mut w = new_open_arena(104);
        let _tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 128.0, 128.0, std::f32::consts::PI);
        let h1 = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 118.0, 125.0, 0.0);
        let h2 = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 118.0, 131.0, 0.0);
        w.refresh_spatial_and_fow();

        let mut heli_gun_shots = 0usize;
        let mut tank_died_tick = None;
        for t in 1..=200 {
            w.step();
            heli_gun_shots +=
                w.fx.shots
                    .iter()
                    .filter(|s| s.kind == ProjectileKind::HeliGunTracer && s.team == 0)
                    .count();
            if alive_count(&w, 1, UnitKind::Tank) == 0 {
                tank_died_tick = Some(t);
                break;
            }
        }

        let kill_tick =
            tank_died_tick.expect("2 loaded Helicopters should destroy 1 Tank decisively");
        assert!(
            kill_tick <= 120,
            "2 loaded Helicopters should destroy 1 Tank within 6s, took {kill_tick} ticks"
        );
        assert!(w.counters.heli_rockets_fired >= 4);
        assert!(
            heli_gun_shots >= 2,
            "Helicopters should also weave autocannon shots"
        );
        for hid in [h1, h2] {
            let hi = w.units.index_of(hid).expect("Helicopter should survive");
            assert!(
                (w.units.hp[hi] - UnitKind::Helicopter.max_hp()).abs() < 1e-3,
                "Tank cannot hit air; Helicopter should stay at full HP"
            );
        }
    }

    #[test]
    fn rps_5_air_to_air_loaded_heli_beats_empty_heli_and_empty_fires_zero() {
        let mut w = new_open_arena(105);
        let loaded_id = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 120.0, 128.0, 0.0);
        let empty_id = w.spawn_match_unit(
            UnitKind::Helicopter,
            1,
            1,
            132.0,
            128.0,
            std::f32::consts::PI,
        );
        let ei = w.units.index_of(empty_id).unwrap();
        w.units.rocket_count[ei] = 0;
        w.units.flags[ei] |= UNIT_FLAG_LOW_AMMO;
        w.refresh_spatial_and_fow();

        let mut empty_team_shots = 0usize;
        let mut empty_died_tick = None;
        for t in 1..=200 {
            w.step();
            empty_team_shots += w.fx.shots.iter().filter(|s| s.team == 1).count();
            empty_team_shots += w.fx.ballistics.iter().filter(|b| b.team == 1).count();
            if w.units.index_of(empty_id).is_none() {
                empty_died_tick = Some(t);
                break;
            }
        }

        assert!(
            empty_died_tick.is_some(),
            "Loaded Helicopter should destroy empty Helicopter air-to-air"
        );
        assert_eq!(
            empty_team_shots, 0,
            "Empty Helicopter must fire 0 shots at enemy air"
        );
        let li = w
            .units
            .index_of(loaded_id)
            .expect("Loaded Helicopter should survive");
        assert!(
            (w.units.hp[li] - UnitKind::Helicopter.max_hp()).abs() < 1e-3,
            "Loaded Helicopter should take 0 dmg from empty Helicopter"
        );
        assert!(
            w.units.rocket_count[li] < HELI_MAX_ROCKETS,
            "Loaded Helicopter should consume air-to-air rockets"
        );
    }

    #[test]
    fn rps_6_tank_siege_demolishes_garrisoned_civilian_building_and_ejects_low_hp() {
        let mut w = new_open_arena(106);
        let civ_id = w.spawn_match_building(
            BuildingKind::CivilianSmall,
            NEUTRAL_ID,
            NEUTRAL_ID,
            132.0,
            128.0,
            1.0,
        );
        let bi = w.buildings.index_of(civ_id).unwrap();

        // Garrison 4 team 1 Infantry inside the CivilianSmall building
        let mut inf_ids = Vec::new();
        for _ in 0..4 {
            let uid =
                w.spawn_match_unit(UnitKind::Infantry, 1, 1, 132.0, 128.0, std::f32::consts::PI);
            let ui = w.units.index_of(uid).unwrap();
            w.units.flags[ui] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;
            w.units.garrison_building_id[ui] = civ_id;
            w.buildings.garrison_units[bi].push(uid);
            w.buildings.garrison_count[bi] += 1;
            inf_ids.push(uid);
        }

        // 2 Tanks (team 0) at 14 tiles (outside Infantry 13-tile bazooka range) siege the building
        let t1 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 118.0, 125.5, 0.0);
        let t2 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 118.0, 130.5, 0.0);
        w.refresh_spatial_and_fow();
        w.apply_player_command(PlayerCommand::AttackEntity {
            player_id: 0,
            unit_ids: vec![t1, t2],
            target_id: civ_id,
            shift_queue: false,
        });

        let mut collapse_event = None;
        for _ in 1..=300 {
            w.step();
            if let Some(ev) =
                w.fx.impacts
                    .iter()
                    .find(|e| e.is_building_collapse)
                    .copied()
            {
                collapse_event = Some(ev);
                break;
            }
        }

        let ev =
            collapse_event.expect("2 Tanks should demolish garrisoned CivilianSmall within 15s");
        assert_eq!(ev.building_kind, BuildingKind::CivilianSmall as u8);
        assert_eq!(ev.footprint, [3, 3]);
        assert_eq!(w.counters.civilian_collapses, 1);
        assert_eq!(w.counters.ejected_infantry, 4);

        let expected_eject_hp = UnitKind::Infantry.max_hp() * COLLAPSE_EJECT_HP_RATIO;
        let mut surviving_ejected = 0usize;
        for uid in inf_ids {
            if let Some(ui) = w.units.index_of(uid) {
                assert_eq!(
                    w.units.flags[ui] & UNIT_FLAG_GARRISONED,
                    0,
                    "Ejected Infantry must no longer be garrisoned"
                );
                assert!(
                    w.units.hp[ui] <= expected_eject_hp + 0.01 && w.units.hp[ui] >= 10.0,
                    "Ejected Infantry HP should be ~25% ({expected_eject_hp}), got {}",
                    w.units.hp[ui]
                );
                surviving_ejected += 1;
            }
        }
        assert_eq!(
            surviving_ejected, 4,
            "All 4 garrisoned Infantry should eject at low HP"
        );
    }

    #[test]
    fn rps_7_distance_based_accuracy_and_moving_spread_ordering() {
        // 1. Direct formula verification across Infantry Rifle & Tank Cannon
        let inf_close_stat = spread_angle(4.0, 16.0, 0.02, 0.08, 1.4, false, 0.06);
        let inf_far_stat = spread_angle(15.0, 16.0, 0.02, 0.08, 1.4, false, 0.06);
        let inf_far_mov = spread_angle(15.0, 16.0, 0.02, 0.08, 1.4, true, 0.06);
        assert!(inf_close_stat < inf_far_stat && inf_far_stat < inf_far_mov);

        let tank_close_stat = spread_angle(6.0, 24.0, 0.015, 0.10, 1.8, false, 0.09);
        let tank_far_stat = spread_angle(22.0, 24.0, 0.015, 0.10, 1.8, false, 0.09);
        let tank_far_mov = spread_angle(22.0, 24.0, 0.015, 0.10, 1.8, true, 0.09);
        assert!(tank_close_stat < tank_far_stat && tank_far_stat < tank_far_mov);

        // 2. Statistical hit-rate verification over N = 200 live swept-ray shots
        let measure_hit_rate = |dist: f32, moving: bool| -> usize {
            let mut w = new_open_arena(107);
            let shooter = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
            let target = w.spawn_match_unit(
                UnitKind::Infantry,
                1,
                1,
                100.0 + dist,
                128.0,
                std::f32::consts::PI,
            );
            let si = w.units.index_of(shooter).unwrap();
            let ti = w.units.index_of(target).unwrap();
            if moving {
                w.units.flags[si] |= UNIT_FLAG_MOVING;
            }
            w.refresh_spatial_and_fow();

            let mut hits = 0usize;
            for tick in 1..=200u32 {
                w.units.weapon_cd[si] = 0.0;
                w.units.hp[ti] = UnitKind::Infantry.max_hp();
                w.fx.clear();
                let plan = acquire_and_plan_fire_detailed(
                    si,
                    tick,
                    &w.units,
                    &w.buildings,
                    &w.spatial,
                    &w.fow,
                    None,
                    &[],
                    target,
                )
                .expect("target should be in range");
                if let Some(fire) = plan.action {
                    execute_fire_actions(
                        &[fire],
                        &mut w.units,
                        &mut w.buildings,
                        &mut w.projectiles,
                        &w.terrain,
                        &w.spatial,
                        &mut w.fx,
                        &mut w.counters,
                    );
                }
                if w.units.hp[ti] < UnitKind::Infantry.max_hp() {
                    hits += 1;
                }
            }
            hits
        };

        let close_stat_hits = measure_hit_rate(4.0, false);
        let far_stat_hits = measure_hit_rate(15.0, false);
        let far_mov_hits = measure_hit_rate(15.0, true);

        assert!(
            close_stat_hits > far_stat_hits,
            "close stationary hits ({close_stat_hits}/200) must exceed far stationary ({far_stat_hits}/200)"
        );
        assert!(
            far_stat_hits > far_mov_hits,
            "far stationary hits ({far_stat_hits}/200) must exceed far moving ({far_mov_hits}/200)"
        );
        assert!(
            close_stat_hits >= 190,
            "point-blank stationary accuracy should be nearly 100%, got {close_stat_hits}/200"
        );
    }

    #[test]
    fn phase4_fx_events_complete_and_fow_culled() {
        let mut w = new_open_arena(108);
        // Team 0 observer + Tank + fortified Infantry at center; Team 1 Helicopter + Civilian building nearby
        let inf0 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 128.0, 0.0);
        let inf0_i = w.units.index_of(inf0).unwrap();
        w.units.flags[inf0_i] |= UNIT_FLAG_FORTIFIED;
        let _tank0 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 118.0, 124.0, 0.0);
        // Aim Helicopter nose directly at _tank0 (118, 124) so it is within the ±9° rocket cone on tick 1
        let heli_to_tank_heading = (124.0_f32 - 128.0).atan2(118.0 - 128.0);
        let heli1 = w.spawn_match_unit(
            UnitKind::Helicopter,
            1,
            1,
            128.0,
            128.0,
            heli_to_tank_heading,
        );
        let civ = w.spawn_match_building(
            BuildingKind::CivilianLarge,
            NEUTRAL_ID,
            NEUTRAL_ID,
            128.0,
            122.0,
            1.0,
        );
        // Also place a far-away enemy unit outside Team 0's live FoW
        let hidden_inf = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 190.0, 190.0, 0.0);
        w.refresh_spatial_and_fow();

        // Trigger all 5 FX event kinds in visible area + 1 hidden death outside FoW
        let hi = w.units.index_of(heli1).unwrap();
        w.units.hp[hi] = 1.0; // dies on first rifle hit
        let ci = w.buildings.index_of(civ).unwrap();
        w.buildings.hp[ci] = 0.0; // collapses on next cleanup
        let hidden_i = w.units.index_of(hidden_inf).unwrap();
        w.units.hp[hidden_i] = 0.0; // hidden death outside Team 0 FoW

        // Run a couple ticks and collect emitted FX kinds from RenderSnapshotBuffer
        let mut snap = RenderSnapshotBuffer::new(256, 128, 128, 256);
        let mut saw_shot = false;
        let mut saw_launch = false;
        let mut saw_impact = false;
        let mut saw_collapse = false;
        let mut saw_heli_death = false;
        let mut saw_hidden_death = false;

        for _ in 0..20 {
            w.step();
            snap.write_from_world(&w, 0.0);
            let n = snap.hud[HUD_FX_EVENT_COUNT] as usize;
            for i in 0..n {
                let b = i * FX_EVENT_STRIDE_WORDS;
                let meta = snap.fx_events[b + FX_META_PACKED];
                let fx_kind = (meta & 0xFF) as u8;
                let sub_kind = ((meta >> 8) & 0xFF) as u8;
                let extra = ((meta >> 24) & 0xFF) as u8;
                match fx_kind {
                    FX_KIND_SHOT_TRACER => saw_shot = true,
                    FX_KIND_IMPACT_EXPLOSION => saw_impact = true,
                    FX_KIND_BUILDING_COLLAPSE => {
                        saw_collapse = true;
                        assert_eq!(extra, BuildingKind::CivilianLarge as u8);
                        assert_eq!(f32::from_bits(snap.fx_events[b + FX_END_Y]), 5.0);
                        assert_eq!(f32::from_bits(snap.fx_events[b + FX_END_Z]), 4.0);
                    }
                    FX_KIND_ORDNANCE_LAUNCH => {
                        saw_launch = true;
                        assert!(matches!(sub_kind, 2..=4));
                    }
                    FX_KIND_UNIT_DEATH => {
                        if sub_kind == UnitKind::Helicopter as u8 {
                            saw_heli_death = true;
                            assert!(
                                f32::from_bits(snap.fx_events[b + FX_POS_Y]) > 3.0,
                                "Helicopter death FX should preserve air altitude"
                            );
                            assert!(f32::from_bits(snap.fx_events[b + FX_SCALE_OR_AGE]) > 1.0);
                            let _ = f32::from_bits(snap.fx_events[b + FX_END_X]);
                        } else if sub_kind == UnitKind::Infantry as u8 {
                            saw_hidden_death = true;
                        }
                    }
                    _ => {}
                }
            }
        }

        assert!(saw_shot, "expected FX_KIND_SHOT_TRACER");
        assert!(saw_launch, "expected FX_KIND_ORDNANCE_LAUNCH");
        assert!(saw_impact, "expected FX_KIND_IMPACT_EXPLOSION");
        assert!(
            saw_collapse,
            "expected FX_KIND_BUILDING_COLLAPSE with footprint/kind"
        );
        assert!(
            saw_heli_death,
            "expected FX_KIND_UNIT_DEATH for mid-air Helicopter"
        );
        assert!(
            !saw_hidden_death,
            "UnitDeath FX outside Team 0 live FoW MUST be culled!"
        );
    }

    // -----------------------------------------------------------------------
    // Pre-Upgrade Simulation Requirements (#187)
    // -----------------------------------------------------------------------

    #[test]
    fn sight_radii_hierarchy_and_tank_sight_shorter_than_cannon_range() {
        use crate::combat::TANK_CANNON_RANGE;

        let eng = UnitKind::Engineer.vision_radius();
        let inf = UnitKind::Infantry.vision_radius();
        let tank = UnitKind::Tank.vision_radius();
        let heli = UnitKind::Helicopter.vision_radius();

        assert!(
            heli > tank,
            "Helicopter sight ({heli}) must exceed Tank ({tank})"
        );
        assert!(
            tank > inf,
            "Tank sight ({tank}) must exceed Infantry ({inf})"
        );
        assert!(
            inf > eng,
            "Infantry sight ({inf}) must exceed Engineer ({eng})"
        );
        assert!(
            (eng - inf * 0.8).abs() < 1e-5,
            "Engineer sight ({eng}) must be exactly 80% of Infantry ({inf})"
        );
        assert!(
            tank < TANK_CANNON_RANGE,
            "Tank sight ({tank}) must be strictly shorter than Tank cannon range ({TANK_CANNON_RANGE})"
        );
    }

    #[test]
    fn barracks_spawns_trained_units_at_front_door_both_teams() {
        let mut w = new_open_arena(201);
        w.players[0].credits = 5000.0;
        w.players[1].credits = 5000.0;

        // Team 0 Barracks (front door +X) & Team 1 Barracks (rotated PI -> front door -X)
        let b0 = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 100.0, 128.0, 1.0);
        let b1 = w.spawn_match_building(BuildingKind::Barracks, 1, 1, 160.0, 128.0, 1.0);
        w.refresh_spatial_and_fow();

        for _ in 0..3 {
            w.apply_player_command(PlayerCommand::QueueUnit {
                player_id: 0,
                building_id: b0,
                kind: UnitKind::Infantry,
            });
            w.apply_player_command(PlayerCommand::QueueUnit {
                player_id: 1,
                building_id: b1,
                kind: UnitKind::Infantry,
            });
        }

        // Train all 3 Infantry from each Barracks (3 * 4s = 12s = 240 ticks)
        for _ in 0..260 {
            w.step();
        }

        let mut t0_count = 0;
        let mut t1_count = 0;
        for ui in 0..w.units.len() {
            let ux = w.units.pos_x[ui];
            let uz = w.units.pos_z[ui];
            if w.units.team[ui] == 0 {
                // Must spawn directly in front of Team 0 Barracks (+X face), never out the side/back!
                assert!(
                    (102.4..=108.0).contains(&ux),
                    "Team 0 Barracks unit should spawn in front (+X) of doorway, got ({ux}, {uz})"
                );
                assert!(
                    (uz - 128.0).abs() <= 3.2,
                    "Team 0 Barracks unit should stay aligned with front doorway Z, got ({ux}, {uz})"
                );
                t0_count += 1;
            } else {
                // Must spawn directly in front of Team 1 Barracks (-X face), never out the side/back!
                assert!(
                    (152.0..=157.6).contains(&ux),
                    "Team 1 Barracks unit should spawn in front (-X) of doorway, got ({ux}, {uz})"
                );
                assert!(
                    (uz - 128.0).abs() <= 3.2,
                    "Team 1 Barracks unit should stay aligned with front doorway Z, got ({ux}, {uz})"
                );
                t1_count += 1;
            }
        }
        assert_eq!(t0_count, 3);
        assert_eq!(t1_count, 3);
    }

    #[test]
    fn garrison_ungarrison_and_collapse_preserve_exact_entity_id() {
        let mut w = new_open_arena(202);
        let civ = w.spawn_match_building(
            BuildingKind::CivilianSmall,
            NEUTRAL_ID,
            NEUTRAL_ID,
            128.0,
            128.0,
            1.0,
        );
        let inf_a = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 124.5, 128.0, 0.0);
        let inf_b = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 124.5, 129.5, 0.0);
        w.refresh_spatial_and_fow();

        // Garrison both Infantry
        w.apply_player_command(PlayerCommand::Garrison {
            player_id: 0,
            unit_ids: vec![inf_a, inf_b],
            building_id: civ,
            shift_queue: false,
        });
        for _ in 0..40 {
            w.step();
        }
        assert_ne!(
            w.units.flags[w.units.index_of(inf_a).unwrap()] & UNIT_FLAG_GARRISONED,
            0
        );
        assert_ne!(
            w.units.flags[w.units.index_of(inf_b).unwrap()] & UNIT_FLAG_GARRISONED,
            0
        );

        // Ungarrison -> exact same entity_ids must survive and be selectable by entity_id!
        w.apply_player_command(PlayerCommand::Ungarrison {
            player_id: 0,
            building_id: civ,
        });
        let ia = w
            .units
            .index_of(inf_a)
            .expect("inf_a entity_id must survive ungarrison");
        let ib = w
            .units
            .index_of(inf_b)
            .expect("inf_b entity_id must survive ungarrison");
        assert_eq!(w.units.ids[ia], inf_a);
        assert_eq!(w.units.ids[ib], inf_b);
        assert_eq!(w.units.flags[ia] & UNIT_FLAG_GARRISONED, 0);
        assert_eq!(w.units.flags[ib] & UNIT_FLAG_GARRISONED, 0);
        assert_eq!(w.select_entity_ids(0, &[inf_a, inf_b]), 2);

        // Re-garrison and demolish building -> collapse ejection must ALSO preserve exact entity_ids!
        w.apply_player_command(PlayerCommand::Garrison {
            player_id: 0,
            unit_ids: vec![inf_a, inf_b],
            building_id: civ,
            shift_queue: false,
        });
        for _ in 0..40 {
            w.step();
        }
        let ci = w.buildings.index_of(civ).unwrap();
        w.buildings.hp[ci] = 0.0;
        w.step();

        let ia2 = w
            .units
            .index_of(inf_a)
            .expect("inf_a entity_id must survive collapse");
        let ib2 = w
            .units
            .index_of(inf_b)
            .expect("inf_b entity_id must survive collapse");
        assert_eq!(w.units.ids[ia2], inf_a);
        assert_eq!(w.units.ids[ib2], inf_b);
        assert_eq!(w.units.flags[ia2] & UNIT_FLAG_GARRISONED, 0);
        assert_eq!(w.select_entity_ids(0, &[inf_a, inf_b]), 2);
    }

    #[test]
    fn infantry_faces_combat_target_while_walking_backwards_and_resets_after_cooldown() {
        let mut w = new_open_arena(203);
        // Team 0 Infantry at (120, 128); Team 1 Infantry east at (130, 128)
        let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 128.0, 0.0);
        let enemy =
            w.spawn_match_unit(UnitKind::Infantry, 1, 1, 130.0, 128.0, std::f32::consts::PI);
        // Keep enemy Infantry on weapon cooldown and high HP so our retreating Infantry tracks it cleanly
        let ei = w.units.index_of(enemy).unwrap();
        w.units.weapon_cd[ei] = 30.0;
        w.units.hp[ei] = 500.0;
        w.units.max_hp[ei] = 500.0;
        w.refresh_spatial_and_fow();

        // Order Infantry to walk WEST (backwards away from east enemy!) to (80, 128)
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![inf],
            x: 80.0,
            z: 128.0,
            shift_queue: false,
        });

        let start_x = w.units.pos_x[w.units.index_of(inf).unwrap()];
        for _ in 0..10 {
            w.step();
            let ui = w.units.index_of(inf).unwrap();
            // Still in range (10..12 tiles < 13 bazooka range): walking WEST (vel_x < 0)
            // while hull_heading points EAST (~0.0 rad) directly at the enemy!
            assert!(
                w.units.vel_x[ui] < -1.0,
                "Infantry should be retreating west, vel_x={}",
                w.units.vel_x[ui]
            );
            assert!(
                crate::types::wrap_angle(w.units.hull_heading[ui]).abs() < 0.15,
                "Retreating Infantry must face east target (~0 rad), got {}",
                w.units.hull_heading[ui]
            );
        }
        let after_x = w.units.pos_x[w.units.index_of(inf).unwrap()];
        assert!(
            after_x < start_x - 1.0,
            "Infantry should have moved backwards west (start_x={start_x}, after_x={after_x})"
        );

        // Remove enemy so target disappears -> after ~12 ticks (0.6s) Infantry turns back west (~PI)!
        let ei_now = w.units.index_of(enemy).unwrap();
        w.units.hp[ei_now] = 0.0;
        for _ in 0..25 {
            w.step();
        }
        let ui = w.units.index_of(inf).unwrap();
        let err_west =
            crate::types::wrap_angle(w.units.hull_heading[ui] - std::f32::consts::PI).abs();
        assert!(
            err_west < 0.25,
            "After >0.6s with no target, Infantry should rotate back to west movement heading (~PI), got {}",
            w.units.hull_heading[ui]
        );
    }

    #[test]
    fn infantry_rifle_and_bazooka_originate_at_exact_weapon_tip() {
        use crate::combat::infantry_muzzle_world_pos;

        // 1. Rifle tracer origin vs enemy Infantry
        let mut w1 = new_open_arena(204);
        let inf = w1.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 128.0, 0.0);
        let _enemy_inf =
            w1.spawn_match_unit(UnitKind::Infantry, 1, 1, 128.0, 134.0, std::f32::consts::PI);
        w1.refresh_spatial_and_fow();
        w1.step();

        let ui = w1.units.index_of(inf).unwrap();
        let expected_rifle = infantry_muzzle_world_pos(
            w1.units.pos_x[ui],
            w1.units.pos_y[ui],
            w1.units.pos_z[ui],
            w1.units.hull_heading[ui],
        );
        let shot = w1
            .fx
            .shots
            .iter()
            .find(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
            .expect("Infantry should fire rifle tracer");
        let r_err = ((shot.origin[0] - expected_rifle[0]).powi(2)
            + (shot.origin[1] - expected_rifle[1]).powi(2)
            + (shot.origin[2] - expected_rifle[2]).powi(2))
        .sqrt();
        assert!(
            r_err < 1e-3,
            "Rifle tracer origin {:?} must match rendered weapon tip {:?} (err={r_err})",
            shot.origin,
            expected_rifle
        );

        // 2. Bazooka ordnance launch origin vs enemy Tank (fortified Infantry fires immediately on tick 1!)
        let mut w2 = new_open_arena(205);
        let inf2 = w2.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 128.0, 0.0);
        let ui2_init = w2.units.index_of(inf2).unwrap();
        w2.units.flags[ui2_init] |= UNIT_FLAG_FORTIFIED;
        let enemy_tank =
            w2.spawn_match_unit(UnitKind::Tank, 1, 1, 127.0, 123.0, std::f32::consts::PI);
        let eti = w2.units.index_of(enemy_tank).unwrap();
        w2.units.weapon_cd[eti] = 10.0;
        w2.refresh_spatial_and_fow();
        w2.step();
        let baz_origin = w2
            .fx
            .ballistics
            .iter()
            .find(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
            .map(|b| b.origin)
            .expect("Fortified Infantry should fire bazooka at Tank immediately on tick 1");

        let ui2 = w2.units.index_of(inf2).unwrap();
        let expected_baz = infantry_muzzle_world_pos(
            w2.units.pos_x[ui2],
            w2.units.pos_y[ui2],
            w2.units.pos_z[ui2],
            w2.units.hull_heading[ui2],
        );
        let b_err = ((baz_origin[0] - expected_baz[0]).powi(2)
            + (baz_origin[1] - expected_baz[1]).powi(2)
            + (baz_origin[2] - expected_baz[2]).powi(2))
        .sqrt();
        assert!(
            b_err < 1e-3,
            "Bazooka launch origin {:?} must match rendered weapon tip {:?} (err={b_err})",
            baz_origin,
            expected_baz
        );
    }

    #[test]
    fn only_tanks_and_helicopters_drop_scrap_zero_for_infantry_and_engineers() {
        assert_eq!(UnitKind::Engineer.scrap_value(), 0);
        assert_eq!(UnitKind::Infantry.scrap_value(), 0);
        assert_eq!(UnitKind::Tank.scrap_value(), 200);
        assert_eq!(UnitKind::Helicopter.scrap_value(), 325);

        let mut w = new_open_arena(206);
        let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 120.0, 128.0, 0.0);
        let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 124.0, 128.0, 0.0);
        let ei = w.units.index_of(eng).unwrap();
        let ii = w.units.index_of(inf).unwrap();
        w.units.hp[ei] = 0.0;
        w.units.hp[ii] = 0.0;
        w.step();
        assert_eq!(
            w.scrap.len(),
            0,
            "Infantry & Engineer deaths must drop 0 scrap"
        );
        assert_eq!(w.counters.scrap_spawned, 0);

        let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 120.0, 132.0, 0.0);
        let heli = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 128.0, 132.0, 0.0);
        let ti = w.units.index_of(tank).unwrap();
        let hi = w.units.index_of(heli).unwrap();
        w.units.hp[ti] = 0.0;
        w.units.hp[hi] = 0.0;
        w.step();
        assert_eq!(
            w.scrap.len(),
            2,
            "Tank & Helicopter deaths must drop 50% scrap"
        );
        assert_eq!(w.counters.scrap_spawned, 2);
        let mut vals: Vec<u16> = w.scrap.credit_value.clone();
        vals.sort_unstable();
        assert_eq!(vals, vec![200, 325]);
    }

    #[test]
    fn infantry_fortify_and_unfortify_progress_ramps_smoothly_0_to_255_and_back() {
        use crate::abi::{HDR_UNIT_COUNT, UNIT_ENTITY_ID, UNIT_META_PACKED, UNIT_STRIDE_WORDS};

        let mut w = new_open_arena(207);
        let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 128.0, 128.0, 0.0);
        w.refresh_spatial_and_fow();

        let mut snap = RenderSnapshotBuffer::new(64, 32, 32, 64);
        let read_prog = |w: &World, s: &mut RenderSnapshotBuffer| -> u8 {
            s.write_from_world(w, 0.0);
            let n = s.header[HDR_UNIT_COUNT] as usize;
            for i in 0..n {
                let b = i * UNIT_STRIDE_WORDS;
                if s.units[b + UNIT_ENTITY_ID] == inf {
                    return ((s.units[b + UNIT_META_PACKED] >> 24) & 0xFF) as u8;
                }
            }
            panic!("infantry missing from snapshot");
        };

        // 1. Initially unfortified -> 0
        assert_eq!(read_prog(&w, &mut snap), 0);

        // 2. Order Fortify -> smoothly ramps up 0 -> 255 across 3.5s (70 ticks)
        w.apply_player_command(PlayerCommand::Fortify {
            player_id: 0,
            unit_ids: vec![inf],
            enable: Some(true),
            shift_queue: false,
        });
        let mut prev = 0u8;
        let mut mid_sample = 0u8;
        for t in 1..=75 {
            w.step();
            let p = read_prog(&w, &mut snap);
            assert!(
                p >= prev,
                "fortify progress must be monotonically increasing: {prev} -> {p}"
            );
            if t == 35 {
                mid_sample = p;
            }
            prev = p;
        }
        assert!(
            (100..=155).contains(&mid_sample),
            "mid-fortify progress at t=1.75s should be ~127, got {mid_sample}"
        );
        assert_eq!(
            prev, 255,
            "fully fortified Infantry must publish progress 255"
        );

        // 3. Order Unfortify -> smoothly ramps down 255 -> 0 across 2.0s (40 ticks)
        w.apply_player_command(PlayerCommand::Fortify {
            player_id: 0,
            unit_ids: vec![inf],
            enable: Some(false),
            shift_queue: false,
        });
        let mut prev_down = 255u8;
        let mut mid_down = 255u8;
        for t in 1..=45 {
            w.step();
            let p = read_prog(&w, &mut snap);
            assert!(
                p <= prev_down,
                "unfortify progress must be monotonically decreasing: {prev_down} -> {p}"
            );
            if t == 20 {
                mid_down = p;
            }
            prev_down = p;
        }
        assert!(
            (100..=155).contains(&mid_down),
            "mid-unfortify progress at t=1.0s should be ~127, got {mid_down}"
        );
        assert_eq!(
            prev_down, 0,
            "fully unfortified Infantry must publish progress 0"
        );
    }

    // -----------------------------------------------------------------------
    // Vector/SDF Terrain & 0° / 45° / 90° Bridge Verification (#213)
    // -----------------------------------------------------------------------

    #[test]
    fn vector_sdf_map_features_cover_0_45_90_bridges_and_smooth_river_sdf() {
        use crate::map_features::{ISO_SIN_PITCH, SCREEN_0_DEG, SCREEN_90_DEG};

        for teams in [2u8, 4u8] {
            let (grid, _meta, features) =
                generate_procedural_map_with_features(42, 256, 256, teams, MapBiome::TemperateTown);
            assert_eq!(grid.river_sdf.len(), 256 * 256);
            assert!(!features.rivers.is_empty());
            assert!(!features.roads.is_empty());
            assert!(!features.plazas.is_empty());
            assert!(!features.forests.is_empty());

            // Verify smooth continuous SDF and visual-to-sim rural shoreline alignment:
            // every dry land cell (`sdf >= 0.0`) stays >= 0.30 (strictly above rendered water y = 0.28),
            // and water cells (`sdf < 0.0`) stay < 0.26.
            let mut water_cnt = 0usize;
            let mut land_cnt = 0usize;
            for (idx, &d) in grid.river_sdf.iter().enumerate() {
                assert!(d.is_finite());
                if d < 0.0 {
                    water_cnt += 1;
                    if grid.cells[idx] == TerrainCell::Water as u8 {
                        assert!(
                            grid.heights[idx] < 0.26,
                            "water cell idx={idx} height {} must stay below waterline 0.26",
                            grid.heights[idx]
                        );
                    }
                } else {
                    land_cnt += 1;
                    assert!(
                        grid.heights[idx] >= 0.299,
                        "dry shoreline cell idx={idx} (sdf={d:.3}) height {} dipped below 0.30!",
                        grid.heights[idx]
                    );
                }
            }
            assert!(water_cnt > 1200, "expected continuous river water cells");
            assert!(land_cnt > 50_000, "expected ample land cells");

            // Verify bridges cover ALL THREE canonical screen angles: 0°, 45°, and 90°!
            let angles: Vec<i16> = features
                .bridges
                .iter()
                .map(|b| b.screen_angle_deg)
                .collect();
            assert!(
                angles.contains(&0),
                "teams={teams} missing 0° bridge: {angles:?}"
            );
            assert!(
                angles.contains(&90),
                "teams={teams} missing 90° bridge: {angles:?}"
            );
            assert!(
                angles.iter().any(|&a| a.abs() == 45),
                "teams={teams} missing ±45° bridge: {angles:?}"
            );

            // Verify exact orthographic camera screen projection of every bridge span
            for b in &features.bridges {
                let dx = b.x1 - b.x0;
                let dz = b.z1 - b.z0;
                let sx = dx * SCREEN_0_DEG[0] + dz * SCREEN_0_DEG[1];
                let sy = (dx * SCREEN_90_DEG[0] + dz * SCREEN_90_DEG[1]) * ISO_SIN_PITCH;
                match b.screen_angle_deg {
                    0 => assert!(
                        sy.abs() < 1e-3,
                        "0° bridge must be screen-horizontal, sy={sy}"
                    ),
                    90 => assert!(
                        sx.abs() < 1e-3,
                        "90° bridge must be screen-vertical, sx={sx}"
                    ),
                    45 => assert!(
                        ((sy / sx) - 1.0).abs() < 1e-2,
                        "+45° bridge screen slope must be +1.0, got {}",
                        sy / sx
                    ),
                    -45 => assert!(
                        ((sy / sx) + 1.0).abs() < 1e-2,
                        "-45° bridge screen slope must be -1.0, got {}",
                        sy / sx
                    ),
                    _ => {}
                }
            }

            // Verify NO road segment clips through ANY sculpted cliff plateau!
            for road in &features.roads {
                for seg in road.points.windows(2) {
                    let vx = seg[1][0] - seg[0][0];
                    let vz = seg[1][1] - seg[0][1];
                    let len = (vx * vx + vz * vz).sqrt().max(1.0);
                    let steps = (len / 2.0).ceil() as usize;
                    for s in 0..=steps {
                        let t = (s as f32) / (steps as f32);
                        let px = seg[0][0] + vx * t;
                        let pz = seg[0][1] + vz * t;
                        for c in &features.cliffs {
                            let (add_h, is_cliff) = c.evaluate(px, pz);
                            assert!(
                                !is_cliff && add_h < 0.2,
                                "teams={teams} road point ({px:.1},{pz:.1}) clips cliff at ({:.1},{:.1}) (add_h={add_h:.2})",
                                c.x,
                                c.z
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn oriented_bridges_have_exact_flat_deck_height_and_clean_traversal_all_3_angles() {
        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let bridges = w.map_features.bridges.clone();
        assert_eq!(
            bridges.len(),
            3,
            "2-team map should have 3 bridges (0°, 90°, +45°)"
        );

        // 1. Verify mathematically flat BRIDGE_DECK_HEIGHT across every bridge deck & width
        for b in &bridges {
            let vx = b.x1 - b.x0;
            let vz = b.z1 - b.z0;
            let len = (vx * vx + vz * vz).sqrt();
            let ux = vx / len;
            let uz = vz / len;
            let rx = -uz;
            let rz = ux;
            for ti in 0..=10 {
                let t = (ti as f32) / 10.0;
                for &lat_frac in &[-0.42_f32, 0.0, 0.42] {
                    let px = b.x0 + vx * t + rx * (b.width * lat_frac);
                    let pz = b.z0 + vz * t + rz * (b.width * lat_frac);
                    let h = w.terrain.sample_height(px, pz);
                    assert!(
                        (h - BRIDGE_DECK_HEIGHT).abs() < 1e-4,
                        "bridge {}° deck at t={t}, lat={lat_frac} should be flat {BRIDGE_DECK_HEIGHT}, got {h}",
                        b.screen_angle_deg
                    );
                    assert!(
                        w.terrain.is_terrain_passable(UnitKind::Tank, px, pz),
                        "bridge {}° deck point ({px},{pz}) must be passable for Tanks",
                        b.screen_angle_deg
                    );
                }
            }
        }

        // 2. Drive Infantry + Tanks across ALL THREE bridges (0°, 90°, +45°) with zero footprint violations!
        let mut unit_goals: Vec<(u32, f32, f32, i16)> = Vec::new();
        for b in &bridges {
            let vx = b.x1 - b.x0;
            let vz = b.z1 - b.z0;
            let len = (vx * vx + vz * vz).sqrt();
            let ux = vx / len;
            let uz = vz / len;
            let rx = -uz;
            let rz = ux;

            let start_x = b.x0 - ux * 5.0;
            let start_z = b.z0 - uz * 5.0;
            let goal_x = b.x1 + ux * 6.5;
            let goal_z = b.z1 + uz * 6.5;
            let heading = uz.atan2(ux);

            let mut ids = Vec::new();
            for &lat in &[-1.6_f32, 1.6] {
                let uid = w.spawn_match_unit(
                    UnitKind::Infantry,
                    0,
                    0,
                    start_x + rx * lat,
                    start_z + rz * lat,
                    heading,
                );
                ids.push(uid);
                unit_goals.push((uid, goal_x, goal_z, b.screen_angle_deg));
            }
            let tid = w.spawn_match_unit(
                UnitKind::Tank,
                0,
                0,
                start_x - ux * 2.8,
                start_z - uz * 2.8,
                heading,
            );
            ids.push(tid);
            unit_goals.push((tid, goal_x, goal_z, b.screen_angle_deg));

            w.apply_player_command(PlayerCommand::Move {
                player_id: 0,
                unit_ids: ids,
                x: goal_x,
                z: goal_z,
                shift_queue: false,
            });
        }
        w.refresh_spatial_and_fow();

        for _ in 0..240 {
            w.step();
            let tel = w.compute_pathing_telemetry();
            assert_eq!(
                tel.footprint_terrain_violations, 0,
                "tick {}: 0 footprint terrain violations allowed while crossing 0°/45°/90° bridges",
                w.tick
            );
            assert_eq!(
                tel.footprint_building_violations, 0,
                "tick {}: 0 footprint building violations allowed",
                w.tick
            );
        }

        for (uid, gx, gz, deg) in unit_goals {
            let ui = w
                .units
                .index_of(uid)
                .expect("unit should survive bridge crossing");
            let dist = ((w.units.pos_x[ui] - gx).powi(2) + (w.units.pos_z[ui] - gz).powi(2)).sqrt();
            assert!(
                dist < 8.5,
                "unit {uid} failed to cross {deg}° bridge cleanly (dist to far bank = {dist:.2})"
            );
        }
    }

    #[test]
    fn world_checkpoint_preserves_map_features_and_river_sdf() {
        let w = World::new_match(MatchConfig::skirmish_1v1(99));
        let bytes = w.to_checkpoint_bytes().expect("checkpoint encode");
        let restored = World::from_checkpoint_bytes(&bytes).expect("checkpoint decode");
        assert_eq!(
            restored.map_features.bridges.len(),
            w.map_features.bridges.len()
        );
        assert_eq!(
            restored.map_features.rivers.len(),
            w.map_features.rivers.len()
        );
        assert_eq!(
            restored.map_features.roads.len(),
            w.map_features.roads.len()
        );
        assert_eq!(restored.terrain.river_sdf.len(), w.terrain.river_sdf.len());
        assert_eq!(restored.terrain.bridges.len(), w.terrain.bridges.len());
        assert_eq!(
            restored.terrain.river_sdf[128 * 256 + 128],
            w.terrain.river_sdf[128 * 256 + 128]
        );
    }

    #[test]
    fn civilian_buildings_and_roads_never_overlap_rivers_or_have_hairpin_bends() {
        for teams in [2u8, 4u8] {
            let (grid, meta, features) =
                generate_procedural_map_with_features(42, 256, 256, teams, MapBiome::TemperateTown);
            assert!(
                meta.civilian_buildings.len() >= 6,
                "teams={teams} should place at least 6 validated civilian buildings, got {}",
                meta.civilian_buildings.len()
            );

            // 1. ZERO civilian buildings in river, on roads, or on bridges!
            for civ in &meta.civilian_buildings {
                let (fx, fz) = civ.kind.footprint();
                let fp_r = (((fx as f32) * 0.5).powi(2) + ((fz as f32) * 0.5).powi(2)).sqrt();
                let sdf = grid.sample_river_sdf(civ.x, civ.z);
                assert!(
                    sdf > fp_r + 2.0,
                    "teams={teams} civilian {:?} at ({:.1},{:.1}) too close to river (sdf={sdf:.2}, need > {:.2})",
                    civ.kind,
                    civ.x,
                    civ.z,
                    fp_r + 2.0
                );
                let road_clr = features.min_road_clearance(civ.x, civ.z);
                assert!(
                    road_clr > fp_r + 1.0,
                    "teams={teams} civilian {:?} at ({:.1},{:.1}) overlaps road (clr={road_clr:.2}, need > {:.2})",
                    civ.kind,
                    civ.x,
                    civ.z,
                    fp_r + 1.0
                );
                assert!(
                    !features.is_near_bridge(civ.x, civ.z, fp_r + 1.0),
                    "teams={teams} civilian {:?} at ({:.1},{:.1}) overlaps bridge",
                    civ.kind,
                    civ.x,
                    civ.z
                );
            }

            // 2. ZERO non-bridge road segments running inside rivers AND ZERO acute hairpin Z-bends!
            for road in &features.roads {
                for seg in road.points.windows(2) {
                    let vx = seg[1][0] - seg[0][0];
                    let vz = seg[1][1] - seg[0][1];
                    let len = (vx * vx + vz * vz).sqrt().max(1.0);
                    let steps = (len / 2.0).ceil() as usize;
                    for s in 0..=steps {
                        let t = (s as f32) / (steps as f32);
                        let px = seg[0][0] + vx * t;
                        let pz = seg[0][1] + vz * t;
                        if !features.is_near_bridge(px, pz, 1.5) {
                            let sdf = grid.sample_river_sdf(px, pz);
                            assert!(
                                sdf >= -0.25,
                                "teams={teams} non-bridge road point ({px:.1},{pz:.1}) runs inside river (sdf={sdf:.2})"
                            );
                        }
                    }
                }
                for tri in road.points.windows(3) {
                    let ax = tri[1][0] - tri[0][0];
                    let az = tri[1][1] - tri[0][1];
                    let bx = tri[2][0] - tri[1][0];
                    let bz = tri[2][1] - tri[1][1];
                    let la = (ax * ax + az * az).sqrt();
                    let lb = (bx * bx + bz * bz).sqrt();
                    if la > 0.5 && lb > 0.5 {
                        let dot = (ax * bx + az * bz) / (la * lb);
                        assert!(
                            dot > -0.2,
                            "teams={teams} road has acute Z-hairpin bend (dot={dot:.2}) at ({:.1},{:.1})",
                            tri[1][0],
                            tri[1][1]
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn oil_derrick_is_strictly_indestructible_and_never_auto_targeted() {
        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let (dx, dz) = w
            .terrain
            .find_nearest_passable(UnitKind::Tank, 100.0, 156.0, 8);
        let did = w.spawn_match_building(BuildingKind::OilDerrick, 0, 0, dx, dz, 1.0);
        let bi = w.buildings.index_of(did).unwrap();
        let init_hp = w.buildings.hp[bi];

        // Spawn enemy Tank, Infantry, and Helicopter right next to the Team-0 Oil Derrick
        let t1_tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, dx + 8.0, dz, std::f32::consts::PI);
        let t1_inf = w.spawn_match_unit(
            UnitKind::Infantry,
            1,
            1,
            dx + 6.0,
            dz + 2.0,
            std::f32::consts::PI,
        );
        let t1_heli = w.spawn_match_unit(
            UnitKind::Helicopter,
            1,
            1,
            dx + 7.0,
            dz - 3.0,
            std::f32::consts::PI,
        );

        // Explicit AttackEntity on OilDerrick must be ignored cleanly
        w.apply_player_command(PlayerCommand::AttackEntity {
            player_id: 1,
            unit_ids: vec![t1_tank, t1_inf, t1_heli],
            target_id: did,
            shift_queue: false,
        });

        // Directly fire heavy TankShell + HeliRocket ordnance straight into the Oil Derrick center
        let dy = w.terrain.sample_height(dx, dz) + 1.0;
        w.projectiles.spawn_ordnance(ProjectileSpawn {
            x: dx + 2.0,
            y: dy,
            z: dz,
            vx: -40.0,
            vy: 0.0,
            vz: 0.0,
            kind: ProjectileKind::TankShell,
            team: 1,
            owner: 1,
            source_id: t1_tank,
            damage: 500.0,
            splash_radius: 4.0,
            siege_mult: 2.5,
            hits_air: false,
            max_age_sec: 2.0,
        });
        w.projectiles.spawn_ordnance(ProjectileSpawn {
            x: dx - 2.0,
            y: dy,
            z: dz,
            vx: 40.0,
            vy: 0.0,
            vz: 0.0,
            kind: ProjectileKind::HeliRocket,
            team: 1,
            owner: 1,
            source_id: t1_heli,
            damage: 500.0,
            splash_radius: 4.5,
            siege_mult: 2.5,
            hits_air: false,
            max_age_sec: 2.0,
        });

        for _ in 0..80 {
            w.step();
        }

        let bi_after = w
            .buildings
            .index_of(did)
            .expect("OilDerrick must never be destroyed");
        assert!(
            (w.buildings.hp[bi_after] - init_hp).abs() < 1e-3,
            "OilDerrick took damage: before={init_hp}, after={}",
            w.buildings.hp[bi_after]
        );
        assert_eq!(w.buildings.team[bi_after], 0);
        // Enemy units must never auto-fire at the indestructible Oil Derrick
        assert_eq!(
            w.units.rocket_count[w.units.index_of(t1_heli).unwrap()],
            HELI_MAX_ROCKETS,
            "Helicopter should not waste rockets on indestructible OilDerrick"
        );
    }

    #[test]
    fn oil_derrick_60s_solo_and_20s_coop_capture_hold_decay_and_abi_packing() {
        use crate::abi::{
            BLDG_BUILD_PROGRESS, BLDG_ENTITY_ID, BLDG_FLAGS_SIZE, BLDG_META_PACKED,
            BUILDING_STRIDE_WORDS,
        };
        use crate::types::{BLDG_FLAG_CAPTURING, UNIT_FLAG_WORKING};

        // 1. Solo Engineer exact 60.0s (1200 ticks) capture + ABI packing check
        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let did = (0..w.buildings.len())
            .find(|&bi| w.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
            .map(|bi| w.buildings.ids[bi])
            .expect("map spawns Oil Derricks");
        let bi0 = w.buildings.index_of(did).unwrap();
        let (dx, dz) = (w.buildings.pos_x[bi0], w.buildings.pos_z[bi0]);
        let (ex, ez) = w.terrain.find_nearest_footprint_passable(
            UnitKind::Engineer,
            dx - 3.2,
            dz,
            UnitKind::Engineer.footprint_clearance_margin(),
            6,
        );
        let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, ex, ez, 0.0);
        w.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 0,
            engineer_ids: vec![eng],
            building_id: did,
            shift_queue: false,
        });

        // Step 400 ticks (20.0 s) -> ~50% progress of 40s solo capture, BLDG_FLAG_CAPTURING set, capture_team=0 in meta>>>24
        for _ in 0..400 {
            w.step();
        }
        let bi = w.buildings.index_of(did).unwrap();
        assert_eq!(w.buildings.team[bi], NEUTRAL_ID);
        assert!(
            (w.buildings.capture_progress[bi] - 0.5).abs() < 0.02,
            "expected ~0.50 at 20s solo, got {}",
            w.buildings.capture_progress[bi]
        );
        assert_ne!(w.buildings.flags[bi] & BLDG_FLAG_CAPTURING, 0);
        assert_ne!(
            w.units.flags[w.units.index_of(eng).unwrap()] & UNIT_FLAG_WORKING,
            0
        );

        let mut snaps = DoubleBufferedSnapshots::new(256, 128, 64, 64);
        snaps.publish(&w, 0.0);
        let snap = snaps.front();
        let mut found_abi = false;
        for idx in 0..snap.header[crate::abi::HDR_BUILDING_COUNT] as usize {
            let base = idx * BUILDING_STRIDE_WORDS;
            if snap.buildings[base + BLDG_ENTITY_ID] == did {
                let flags = (snap.buildings[base + BLDG_FLAGS_SIZE] & 0xFFFF) as u16;
                let prog = f32::from_bits(snap.buildings[base + BLDG_BUILD_PROGRESS]);
                let aux = ((snap.buildings[base + BLDG_META_PACKED] >> 24) & 0xFF) as u8;
                assert_ne!(flags & BLDG_FLAG_CAPTURING, 0);
                assert!((prog - 0.5).abs() < 0.02);
                assert_eq!(aux, 0);
                found_abi = true;
            }
        }
        assert!(
            found_abi,
            "OilDerrick must be published in RenderSnapshotBuffer"
        );

        // Test 5s (100 tick) grace hold + decay when Engineer stops channeling
        w.apply_player_command(PlayerCommand::Stop {
            player_id: 0,
            unit_ids: vec![eng],
        });
        let prog_at_stop = w.buildings.capture_progress[bi];
        for _ in 0..100 {
            w.step();
        }
        assert!(
            (w.buildings.capture_progress[bi] - prog_at_stop).abs() < 1e-4,
            "progress should hold steady for 5s (100 ticks)"
        );
        for _ in 0..200 {
            w.step();
        }
        assert!(
            w.buildings.capture_progress[bi] < prog_at_stop - 0.25,
            "progress should decay after 5s hold"
        );
        for _ in 0..300 {
            w.step();
        }
        assert_eq!(w.buildings.capture_progress[bi], 0.0);
        assert_eq!(w.buildings.capture_team[bi], NEUTRAL_ID);
        assert_eq!(w.buildings.flags[bi] & BLDG_FLAG_CAPTURING, 0);

        // Resume solo capture from 0.0 -> verify exact 800 ticks (40.0s) completion
        w.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 0,
            engineer_ids: vec![eng],
            building_id: did,
            shift_queue: false,
        });
        for _ in 0..799 {
            w.step();
        }
        assert_eq!(
            w.buildings.team[bi], NEUTRAL_ID,
            "solo capture must not finish before 40.0s (tick 799)"
        );
        w.step();
        assert_eq!(
            w.buildings.team[bi], 0,
            "solo capture must complete at exact 40.0s (tick 800)"
        );
        assert_eq!(w.counters.derricks_captured, 1);
        assert_eq!(w.buildings.flags[bi] & BLDG_FLAG_CAPTURING, 0);

        // 2. 2-Engineer cooperative capture -> exact 20.0s (400 ticks)!
        let mut w2 = World::new_match(MatchConfig::skirmish_1v1(42));
        let did2 = (0..w2.buildings.len())
            .find(|&bi| w2.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
            .map(|bi| w2.buildings.ids[bi])
            .unwrap();
        let bi2 = w2.buildings.index_of(did2).unwrap();
        let (dx2, dz2) = (w2.buildings.pos_x[bi2], w2.buildings.pos_z[bi2]);
        let mut engs = Vec::new();
        for &(ox, oz) in &[(-3.2_f32, 0.0_f32), (3.2, 0.0)] {
            let (px, pz) = w2.terrain.find_nearest_footprint_passable(
                UnitKind::Engineer,
                dx2 + ox,
                dz2 + oz,
                UnitKind::Engineer.footprint_clearance_margin(),
                6,
            );
            engs.push(w2.spawn_match_unit(UnitKind::Engineer, 0, 0, px, pz, 0.0));
        }
        w2.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 0,
            engineer_ids: engs,
            building_id: did2,
            shift_queue: false,
        });
        for _ in 0..399 {
            w2.step();
        }
        assert_eq!(
            w2.buildings.team[bi2], NEUTRAL_ID,
            "2-Engineer capture must not finish before 20.0s (tick 399)"
        );
        w2.step();
        assert_eq!(
            w2.buildings.team[bi2], 0,
            "2-Engineer capture must finish at exact 20.0s (tick 400)"
        );
    }

    #[test]
    fn oil_derrick_team_income_bonus_transfers_to_all_teammates_and_grants_vision() {
        use crate::abi::HUD_INCOME_PER_SEC;

        // 2v2: Players 0 & 2 on Team 0; Players 1 & 3 on Team 1
        let mut w = World::new_scenario("oil_derrick_capture").unwrap();
        assert_eq!(w.players[0].team_id, 0);
        assert_eq!(w.players[2].team_id, 0);
        assert_eq!(w.players[1].team_id, 1);
        assert_eq!(w.players[3].team_id, 1);
        assert!((w.players[0].passive_income_per_sec - PASSIVE_INCOME_PER_SEC).abs() < 1e-4);
        assert!((w.players[2].passive_income_per_sec - PASSIVE_INCOME_PER_SEC).abs() < 1e-4);

        // Pick the off-road flank Oil Derrick (no nearby combat tanks) and capture it for Team 0 with 3 Engineers
        let did = (0..w.buildings.len())
            .filter(|&bi| {
                w.buildings.kind[bi] == BuildingKind::OilDerrick as u8
                    && w.buildings.pos_y[bi] <= 2.5
            })
            .min_by(|&a, &b| {
                let da =
                    (w.buildings.pos_x[a] - 44.0).powi(2) + (w.buildings.pos_z[a] - 212.0).powi(2);
                let db =
                    (w.buildings.pos_x[b] - 44.0).powi(2) + (w.buildings.pos_z[b] - 212.0).powi(2);
                da.total_cmp(&db)
            })
            .map(|bi| w.buildings.ids[bi])
            .unwrap();
        let bi = w.buildings.index_of(did).unwrap();
        let (dx, dz) = (w.buildings.pos_x[bi], w.buildings.pos_z[bi]);
        let mut t0_engs = Vec::new();
        for &(ox, oz) in &[(-3.2_f32, 0.0_f32), (3.2, 0.0), (0.0, 3.2)] {
            let (px, pz) = w.terrain.find_nearest_footprint_passable(
                UnitKind::Engineer,
                dx + ox,
                dz + oz,
                UnitKind::Engineer.footprint_clearance_margin(),
                6,
            );
            t0_engs.push(w.spawn_match_unit(UnitKind::Engineer, 0, 0, px, pz, 0.0));
        }
        w.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 0,
            engineer_ids: t0_engs.clone(),
            building_id: did,
            shift_queue: false,
        });
        for _ in 0..405 {
            w.step();
        }
        assert_eq!(w.buildings.team[bi], 0);
        // 2v2 (`players_per_team == 2 <= 4`): EVERY player on Team 0 gets +2 credit/s; Team 1 stays at +10/s
        assert!((w.players[0].passive_income_per_sec - 12.0).abs() < 1e-4);
        assert!((w.players[2].passive_income_per_sec - 12.0).abs() < 1e-4);
        assert!((w.players[1].passive_income_per_sec - 10.0).abs() < 1e-4);
        assert!((w.players[3].passive_income_per_sec - 10.0).abs() < 1e-4);

        // HUD buffer publishes live +12/s
        let mut snaps = DoubleBufferedSnapshots::new(256, 128, 64, 64);
        snaps.publish(&w, 0.0);
        let hud_inc = f32::from_bits(snaps.front().hud[HUD_INCOME_PER_SEC]);
        assert!((hud_inc - 12.0).abs() < 1e-4);

        // Move Team 0 Engineers away -> owned Oil Derrick still grants Team 0 local ~10-tile vision!
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: t0_engs,
            x: 36.0,
            z: 220.0,
            shift_queue: false,
        });
        for _ in 0..120 {
            w.step();
        }
        assert!(
            w.fow.is_live_visible(0, dx + 6.0, dz),
            "Team-owned OilDerrick must grant local vision (~10 tiles) to its owning team"
        );

        // Team 1 recaptures the same Oil Derrick -> income transfers cleanly from Team 0 to BOTH Team 1 players!
        let mut t1_engs = Vec::new();
        for &(ox, oz) in &[(-3.2_f32, 0.0_f32), (3.2, 0.0), (0.0, 3.2)] {
            let (px, pz) = w.terrain.find_nearest_footprint_passable(
                UnitKind::Engineer,
                dx + ox,
                dz + oz,
                UnitKind::Engineer.footprint_clearance_margin(),
                6,
            );
            t1_engs.push(w.spawn_match_unit(UnitKind::Engineer, 1, 1, px, pz, 0.0));
        }
        w.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 1,
            engineer_ids: t1_engs,
            building_id: did,
            shift_queue: false,
        });
        for _ in 0..405 {
            w.step();
        }
        assert_eq!(w.buildings.team[bi], 1);
        assert!((w.players[0].passive_income_per_sec - 10.0).abs() < 1e-4);
        assert!((w.players[2].passive_income_per_sec - 10.0).abs() < 1e-4);
        assert!((w.players[1].passive_income_per_sec - 12.0).abs() < 1e-4);
        assert!((w.players[3].passive_income_per_sec - 12.0).abs() < 1e-4);
    }

    #[test]
    fn oil_derrick_map_placement_is_symmetric_flat_on_hilltops_and_off_main_roads() {
        for teams in [2u8, 4u8] {
            for seed in [42u64, 101, 314] {
                let (grid, meta, features) = generate_procedural_map_with_features(
                    seed,
                    256,
                    256,
                    teams,
                    MapBiome::TemperateTown,
                );
                let derricks: Vec<&CivilianPlacement> = meta
                    .civilian_buildings
                    .iter()
                    .filter(|c| c.kind == BuildingKind::OilDerrick)
                    .collect();
                assert_eq!(
                    derricks.len(),
                    4,
                    "teams={teams} seed={seed} should place 4 symmetric Oil Derricks, got {}",
                    derricks.len()
                );

                let hilltop_cnt = derricks
                    .iter()
                    .filter(|d| grid.sample_height(d.x, d.z) > 2.5)
                    .count();
                if teams == 2 {
                    assert_eq!(
                        hilltop_cnt, 2,
                        "2-team map should place 2 hilltop + 2 off-road flank Oil Derricks"
                    );
                } else {
                    assert_eq!(
                        hilltop_cnt, 4,
                        "4-team map should place 4 symmetric hilltop Oil Derricks"
                    );
                }

                for d in &derricks {
                    // Strictly off main roads, bridges, rivers, and seated on a flat pad (0 floating corners!)
                    assert!(
                        features.min_road_clearance(d.x, d.z) > 4.0,
                        "OilDerrick at ({:.1},{:.1}) too close to road",
                        d.x,
                        d.z
                    );
                    assert!(
                        !features.is_near_bridge(d.x, d.z, 4.5),
                        "OilDerrick at ({:.1},{:.1}) too close to bridge",
                        d.x,
                        d.z
                    );
                    assert!(
                        grid.sample_river_sdf(d.x, d.z) > 5.0,
                        "OilDerrick at ({:.1},{:.1}) too close to river",
                        d.x,
                        d.z
                    );
                    let mut min_y = f32::INFINITY;
                    let mut max_y = f32::NEG_INFINITY;
                    for &(ox, oz) in &[
                        (-2.0, -2.0),
                        (2.0, -2.0),
                        (-2.0, 2.0),
                        (2.0, 2.0),
                        (0.0, 0.0),
                    ] {
                        let y = grid.sample_height(d.x + ox, d.z + oz);
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                    assert!(
                        (max_y - min_y) < 0.08,
                        "OilDerrick pad at ({:.1},{:.1}) not flat: min_y={min_y:.3}, max_y={max_y:.3}",
                        d.x,
                        d.z
                    );
                }
            }
        }
    }

    #[test]
    fn oil_derrick_checkpoint_roundtrip_preserves_capture_progress_and_income() {
        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let did = (0..w.buildings.len())
            .find(|&bi| w.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
            .map(|bi| w.buildings.ids[bi])
            .unwrap();
        let bi = w.buildings.index_of(did).unwrap();
        let (dx, dz) = (w.buildings.pos_x[bi], w.buildings.pos_z[bi]);
        let (ex, ez) = w.terrain.find_nearest_footprint_passable(
            UnitKind::Engineer,
            dx - 3.2,
            dz,
            UnitKind::Engineer.footprint_clearance_margin(),
            6,
        );
        let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, ex, ez, 0.0);
        w.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 0,
            engineer_ids: vec![eng],
            building_id: did,
            shift_queue: false,
        });
        for _ in 0..300 {
            w.step();
        }
        let cp = w.to_checkpoint_bytes().expect("checkpoint encode");
        let mut restored = World::from_checkpoint_bytes(&cp).expect("checkpoint decode");
        let rbi = restored.buildings.index_of(did).unwrap();
        assert_eq!(restored.buildings.capture_team[rbi], 0);
        assert!(
            (restored.buildings.capture_progress[rbi] - w.buildings.capture_progress[bi]).abs()
                < 1e-5
        );
        for _ in 0..900 {
            w.step();
            restored.step();
        }
        assert_eq!(w.buildings.team[bi], 0);
        assert_eq!(restored.buildings.team[rbi], 0);
        assert_eq!(
            w.counters.derricks_captured,
            restored.counters.derricks_captured
        );
        assert!(
            (w.players[0].passive_income_per_sec - restored.players[0].passive_income_per_sec)
                .abs()
                < 1e-4
        );
    }

    #[test]
    fn engineer_barracks_construction_halts_cleanly_with_zero_vibration() {
        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let eng_idx = (0..w.units.len())
            .find(|&i| w.units.owner[i] == 0 && w.units.kind[i] == UnitKind::Engineer as u8)
            .expect("starting Engineer");
        let eng_id = w.units.ids[eng_idx];
        let (sx, sz) = (w.units.pos_x[eng_idx], w.units.pos_z[eng_idx]);
        let (bx, bz) = (0..24)
            .find_map(|step| {
                let ang = (step as f32) * std::f32::consts::TAU / 24.0;
                let tx = sx + ang.cos() * 10.0;
                let tz = sz + ang.sin() * 10.0;
                w.terrain
                    .can_place_building(BuildingKind::Barracks, tx, tz)
                    .then_some((tx, tz))
            })
            .expect("valid off-road Barracks build site near spawn");
        w.apply_player_command(PlayerCommand::BuildOrder {
            player_id: 0,
            engineer_id: eng_id,
            kind: BuildingKind::Barracks,
            x: bx,
            z: bz,
            shift_queue: false,
        });

        let mut spawned_bldg: Option<u32> = None;
        for _ in 0..180 {
            w.step();
            if let Some(bi) = (0..w.buildings.len()).find(|&bi| {
                w.buildings.owner[bi] == 0 && w.buildings.kind[bi] == BuildingKind::Barracks as u8
            }) {
                spawned_bldg = Some(w.buildings.ids[bi]);
                break;
            }
        }
        let bldg_id = spawned_bldg.expect("Engineer should start constructing Barracks");

        let mut working_ticks = 0u32;
        let mut max_disp = 0.0_f32;
        let mut max_speed = 0.0_f32;
        let ei0 = w.units.index_of(eng_id).unwrap();
        let mut prev_x = w.units.pos_x[ei0];
        let mut prev_z = w.units.pos_z[ei0];

        for _ in 0..480 {
            w.step();
            let ei = w.units.index_of(eng_id).unwrap();
            let bi = w.buildings.index_of(bldg_id).unwrap();
            if (w.buildings.flags[bi] & crate::types::BLDG_FLAG_UNDER_CONSTRUCTION) == 0 {
                break;
            }
            if (w.units.flags[ei] & crate::types::UNIT_FLAG_WORKING) != 0 {
                working_ticks += 1;
                if working_ticks >= 3 {
                    let disp = (w.units.pos_x[ei] - prev_x).hypot(w.units.pos_z[ei] - prev_z);
                    let spd = w.units.vel_x[ei].hypot(w.units.vel_z[ei]);
                    max_disp = max_disp.max(disp);
                    max_speed = max_speed.max(spd);
                }
            }
            prev_x = w.units.pos_x[ei];
            prev_z = w.units.pos_z[ei];
        }
        let bi_final = w.buildings.index_of(bldg_id).unwrap();
        assert_eq!(
            w.buildings.flags[bi_final] & crate::types::BLDG_FLAG_UNDER_CONSTRUCTION,
            0,
            "Barracks construction must finish cleanly"
        );
        assert!(
            working_ticks >= 40,
            "expected >= 40 working ticks, got {working_ticks}"
        );
        assert!(
            max_disp < 0.01 && max_speed < 0.01,
            "Engineer vibrated while constructing Barracks: max_disp={max_disp:.4}, max_speed={max_speed:.4}"
        );
    }

    #[test]
    fn explosive_splash_radius_and_aoe_damage_reduced_while_direct_hits_stay_strong() {
        use crate::combat::{
            BAZOOKA_SPLASH_RADIUS, HELI_ROCKET_SPLASH_RADIUS, SPLASH_DAMAGE_MULT,
            TANK_SPLASH_RADIUS,
        };
        const {
            assert!(BAZOOKA_SPLASH_RADIUS <= 1.40);
            assert!(TANK_SPLASH_RADIUS <= 2.05);
            assert!(HELI_ROCKET_SPLASH_RADIUS <= 2.10);
            assert!(SPLASH_DAMAGE_MULT <= 0.80);
        }

        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let (cx, cz) = (128.0_f32, 128.0_f32);
        let direct_u = w.spawn_match_unit(UnitKind::Tank, 1, 1, cx, cz, 0.0);
        let near_u = w.spawn_match_unit(UnitKind::Tank, 1, 1, cx + 1.15, cz, 0.0);
        // 2.35 tiles used to be inside the old 2.7 Tank splash radius, now safely outside 2.0!
        let far_u = w.spawn_match_unit(UnitKind::Tank, 1, 1, cx + 2.35, cz, 0.0);

        let y = w.terrain.sample_height(cx, cz) + 0.5;
        w.projectiles.spawn_ordnance(ProjectileSpawn {
            kind: ProjectileKind::TankShell,
            owner: 0,
            team: 0,
            source_id: 0,
            x: cx - 1.5,
            y,
            z: cz,
            vx: 44.0,
            vy: 0.0,
            vz: 0.0,
            damage: 135.0,
            splash_radius: TANK_SPLASH_RADIUS,
            siege_mult: 1.0,
            hits_air: false,
            max_age_sec: 1.0,
        });

        for _ in 0..6 {
            w.step();
        }

        let di = w.units.index_of(direct_u).unwrap();
        let ni = w.units.index_of(near_u).unwrap();
        let fi = w.units.index_of(far_u).unwrap();
        let direct_dmg = w.units.max_hp[di] - w.units.hp[di];
        let near_dmg = w.units.max_hp[ni] - w.units.hp[ni];
        let far_dmg = w.units.max_hp[fi] - w.units.hp[fi];

        assert!(
            direct_dmg >= 130.0,
            "direct Tank shell hit should remain full strength (~135), got {direct_dmg:.1}"
        );
        assert!(
            near_dmg > 10.0 && near_dmg < direct_dmg * 0.65,
            "nearby bystander should take reduced splash damage, got {near_dmg:.1} vs direct {direct_dmg:.1}"
        );
        assert!(
            far_dmg < 1e-3,
            "unit at 2.35 tiles should be outside reduced Tank splash radius (2.0), took {far_dmg:.1}"
        );
    }

    #[test]
    fn unit_visibility_and_tank_cannon_range_increased_by_50_percent_with_full_flight_reach() {
        use crate::combat::TANK_CANNON_RANGE;

        assert!((UnitKind::Engineer.vision_radius() - 21.6).abs() < 1e-3);
        assert!((UnitKind::Infantry.vision_radius() - 27.0).abs() < 1e-3);
        assert!((UnitKind::Tank.vision_radius() - 30.0).abs() < 1e-3);
        assert!((UnitKind::Helicopter.vision_radius() - 39.0).abs() < 1e-3);
        assert!((TANK_CANNON_RANGE - 54.0).abs() < 1e-3);
        assert!(
            UnitKind::Tank.vision_radius() < TANK_CANNON_RANGE,
            "Tank sight must stay shorter than Tank cannon range"
        );

        let mut w = new_open_arena(42);
        let (x0, z0) = (80.0_f32, 160.0_f32);
        let tank_id = w.spawn_match_unit(UnitKind::Tank, 0, 0, x0, z0, 0.0);
        // Forward spotter (Hold-Fire, fortified) spots enemy Tank at 52.0 tiles (> 30.0 Tank sight, < 54.0 range)
        let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, x0 + 36.0, z0 + 18.0, 0.0);
        let si = w.units.index_of(scout).unwrap();
        w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
        let enemy_id =
            w.spawn_match_unit(UnitKind::Tank, 1, 1, x0 + 52.0, z0, std::f32::consts::PI);
        let ei = w.units.index_of(enemy_id).unwrap();
        w.units.weapon_cd[ei] = 999.0; // keep spotter alive so we test pure 52-tile Tank shell reach!
        w.apply_player_command(PlayerCommand::AttackEntity {
            player_id: 0,
            unit_ids: vec![tank_id],
            target_id: enemy_id,
            shift_queue: false,
        });

        let init_hp = w.units.hp[w.units.index_of(enemy_id).unwrap()];
        for _ in 0..160 {
            w.step();
        }
        let end_hp = w.units.hp[w.units.index_of(enemy_id).unwrap()];
        assert!(
            end_hp < init_hp - 50.0,
            "Tank cannon at 52.0 tiles must fire and hit target (hp {init_hp} -> {end_hp})"
        );
    }

    #[test]
    fn helicopter_rotates_to_target_enforces_rocket_5pct_and_gun_25pct_cones_and_strafes_slower() {
        use crate::combat::{
            helicopter_strafe_speed_mult, HELI_GUN_MAX_AIM_RAD, HELI_ROCKET_MAX_AIM_RAD,
        };
        use std::f32::consts::{FRAC_PI_2, PI};

        // Verify off-axis speed scaling curve: 100% forward, ~55% sideways, ~45% reverse
        assert!((helicopter_strafe_speed_mult(0.0, 0.0) - 1.0).abs() < 1e-4);
        assert!((helicopter_strafe_speed_mult(FRAC_PI_2, 0.0) - 0.55).abs() < 0.02);
        assert!((helicopter_strafe_speed_mult(PI, 0.0) - 0.45).abs() < 0.02);
        const {
            assert!(HELI_ROCKET_MAX_AIM_RAD <= 0.16);
            assert!(HELI_GUN_MAX_AIM_RAD <= 0.40);
        }

        // 1. Helicopter facing away (PI) from an enemy Tank to the East (0 rad):
        //    must NOT fire rockets on tick 1, must rotate hull_heading toward 0, and fire once within ±9°!
        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let heli_id = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 120.0, 120.0, PI);
        let _enemy_tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 134.0, 120.0, PI);

        w.step();
        let hi1 = w.units.index_of(heli_id).unwrap();
        assert_eq!(
            w.units.rocket_count[hi1], HELI_MAX_ROCKETS,
            "Helicopter facing 180° away must NOT launch rockets before aligning nose"
        );

        let mut fired_at_err: Option<f32> = None;
        for _ in 0..80 {
            w.step();
            let hi = w.units.index_of(heli_id).unwrap();
            if w.units.rocket_count[hi] < HELI_MAX_ROCKETS {
                let mut err = w.units.hull_heading[hi] - 0.0_f32;
                while err > PI {
                    err -= std::f32::consts::TAU;
                }
                while err < -PI {
                    err += std::f32::consts::TAU;
                }
                fired_at_err = Some(err.abs());
                break;
            }
        }
        let err =
            fired_at_err.expect("Helicopter should rotate onto enemy Tank and launch rockets");
        assert!(
            err <= HELI_ROCKET_MAX_AIM_RAD + 0.05,
            "Rockets should only launch once nose aligned within ±9° (err={err:.3} rad)"
        );

        // 2. Compare forward flight distance vs sideways strafe distance while locked onto target
        let mut w_fwd = World::new_match(MatchConfig::skirmish_1v1(42));
        let h_fwd = w_fwd.spawn_match_unit(UnitKind::Helicopter, 0, 0, 120.0, 120.0, 0.0);
        w_fwd.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![h_fwd],
            x: 160.0,
            z: 120.0,
            shift_queue: false,
        });
        for _ in 0..40 {
            w_fwd.step();
        }
        let fwd_dist = w_fwd.units.pos_x[w_fwd.units.index_of(h_fwd).unwrap()] - 120.0;

        let mut w_strafe = World::new_match(MatchConfig::skirmish_1v1(42));
        let h_str = w_strafe.spawn_match_unit(UnitKind::Helicopter, 0, 0, 120.0, 120.0, 0.0);
        // Enemy directly East keeps nose locked East (0 rad) while helicopter strafes South (+Z)
        let _lock_target = w_strafe.spawn_match_unit(UnitKind::Tank, 1, 1, 136.0, 120.0, PI);
        w_strafe.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![h_str],
            x: 120.0,
            z: 160.0,
            shift_queue: false,
        });
        for _ in 0..40 {
            w_strafe.step();
        }
        let strafe_dist = w_strafe.units.pos_z[w_strafe.units.index_of(h_str).unwrap()] - 120.0;
        let ratio = strafe_dist / fwd_dist.max(0.1);
        assert!(
            ratio > 0.40 && ratio < 0.72,
            "Sideways strafing while engaging should be ~55% of forward speed (fwd={fwd_dist:.2}, strafe={strafe_dist:.2}, ratio={ratio:.2})"
        );
    }

    #[test]
    fn production_progress_abi_packs_ratio_for_allies_and_masks_enemies() {
        use crate::abi::{
            DoubleBufferedSnapshots, BLDG_ENTITY_ID, BLDG_FLAGS_SIZE, BLDG_META_PACKED,
            BUILDING_STRIDE_WORDS, HDR_BUILDING_COUNT,
        };
        use crate::types::BLDG_FLAG_PRODUCING;

        let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
        let b0 = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 90.0, 130.0, 1.0);
        let b1 = w.spawn_match_building(BuildingKind::Barracks, 1, 1, 110.0, 130.0, 1.0);
        // Reveal Team 1 Barracks under Team 0's live FoW
        let _scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 102.0, 130.0, 0.0);

        w.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 0,
            building_id: b0,
            kind: UnitKind::Infantry,
        });
        w.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 1,
            building_id: b1,
            kind: UnitKind::Infantry,
        });

        // Advance 40 ticks = 2.0s out of 4.0s Infantry build time (50% => ~127/255)
        for _ in 0..40 {
            w.step();
        }

        let mut snaps = DoubleBufferedSnapshots::with_default_capacities(64);
        snaps.publish(&w, 0.0);
        let snap = snaps.front();
        let count = snap.header[HDR_BUILDING_COUNT] as usize;
        let mut found_ally = None;
        let mut found_enemy = None;
        for i in 0..count {
            let base = i * BUILDING_STRIDE_WORDS;
            let id = snap.buildings[base + BLDG_ENTITY_ID];
            let meta = snap.buildings[base + BLDG_META_PACKED];
            let flags = (snap.buildings[base + BLDG_FLAGS_SIZE] & 0xFFFF) as u16;
            let aux = (meta >> 24) as u8;
            if id == b0 {
                found_ally = Some((flags, aux));
            } else if id == b1 {
                found_enemy = Some((flags, aux));
            }
        }

        let (ally_flags, ally_aux) = found_ally.expect("friendly Barracks in snapshot");
        assert_ne!(
            ally_flags & BLDG_FLAG_PRODUCING,
            0,
            "friendly producing Barracks must have BLDG_FLAG_PRODUCING set"
        );
        assert!(
            (115..=140).contains(&ally_aux),
            "friendly Barracks aux byte should encode ~50% progress (~127), got {ally_aux}"
        );

        let (enemy_flags, enemy_aux) = found_enemy.expect("visible enemy Barracks in snapshot");
        assert_eq!(
            enemy_flags & BLDG_FLAG_PRODUCING,
            0,
            "enemy Barracks must mask BLDG_FLAG_PRODUCING under FoW"
        );
        assert_eq!(
            enemy_aux, 0,
            "enemy Barracks must mask production progress aux byte to 0"
        );
    }

    #[test]
    fn map_features_exposes_start_3way_45deg_road_junctions() {
        use crate::map_features::uv_to_world;

        // 2-team map: 3-way 45° start hubs at (±116, 0) + 4-way town hubs at (±24, 0)
        let w2 = World::new_match(MatchConfig::skirmish_1v1(42));
        let mf2 = &w2.map_features;
        assert!(
            mf2.junctions.len() >= 4,
            "2-team map should expose >= 4 road junctions, got {}",
            mf2.junctions.len()
        );
        for u in [-116.0_f32, 116.0_f32] {
            let [tx, tz] = uv_to_world(128.0, 128.0, u, 0.0);
            let j = mf2
                .junctions
                .iter()
                .find(|j| (j.x - tx).hypot(j.z - tz) < 2.0)
                .unwrap_or_else(|| panic!("missing 3-way 45° start junction near u={u}"));
            assert_eq!(
                j.arms.len(),
                3,
                "start junction at u={u} should have 3 paved arms, got {}",
                j.arms.len()
            );
            assert!(j.radius >= 3.4);
        }
        // Zero junctions on bridges
        for j in &mf2.junctions {
            assert!(
                !mf2.bridges
                    .iter()
                    .any(|b| b.contains_deck(j.x, j.z, 0.5, 0.5)),
                "junction ({:.1},{:.1}) must not sit on a bridge deck",
                j.x,
                j.z
            );
        }

        // 4-team map: central 4-way island crossroads + four 3-way base hubs
        let w4 = World::new_match(MatchConfig::symmetric(42, 4, 4));
        let mf4 = &w4.map_features;
        assert!(
            mf4.junctions.len() >= 5,
            "4-team map should expose >= 5 road junctions, got {}",
            mf4.junctions.len()
        );
        let center_j = mf4
            .junctions
            .iter()
            .find(|j| (j.x - 128.0).hypot(j.z - 128.0) < 2.0)
            .expect("4-team map should have central 4-way crossroads");
        assert_eq!(center_j.arms.len(), 4);
    }

    #[test]
    fn helipad_reclaims_leaked_slot_when_occupant_moves_away_cancels_or_dies() {
        let mut w = new_open_arena(1337);
        let pad1 = w.spawn_match_building(BuildingKind::Helipad, 0, 0, 100.0, 100.0, 1.0);
        let pad2 = w.spawn_match_building(BuildingKind::Helipad, 0, 0, 114.0, 100.0, 1.0);

        let heli_a = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 101.0, 100.0, 0.0);
        let heli_b = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 101.5, 101.0, 0.0);
        let heli_full = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 104.0, 100.0, 0.0);

        let ai = w.units.index_of(heli_a).unwrap();
        let bi_u = w.units.index_of(heli_b).unwrap();
        w.units.rocket_count[ai] = 0;
        w.units.flags[ai] |= UNIT_FLAG_LOW_AMMO;
        w.units.rocket_count[bi_u] = 0;
        w.units.flags[bi_u] |= UNIT_FLAG_LOW_AMMO;

        // 1. heli_a starts reloading on pad1, then player moves heli_a away mid-reload!
        w.apply_player_command(PlayerCommand::HelipadReload {
            player_id: 0,
            heli_ids: vec![heli_a],
            helipad_id: pad1,
            shift_queue: false,
        });
        for _ in 0..25 {
            w.step();
        }
        let p1_idx = w.buildings.index_of(pad1).unwrap();
        assert_eq!(w.buildings.reloading_heli_id[p1_idx], heli_a);
        let ai_mid = w.units.index_of(heli_a).unwrap();
        assert!(w.units.reload_progress[ai_mid] > 0.8);

        // Re-issuing HelipadReload on the SAME pad must NOT reset reload progress
        let prog_before_spam = w.units.reload_progress[ai_mid];
        w.apply_player_command(PlayerCommand::HelipadReload {
            player_id: 0,
            heli_ids: vec![heli_a],
            helipad_id: pad1,
            shift_queue: false,
        });
        assert!(
            (w.units.reload_progress[w.units.index_of(heli_a).unwrap()] - prog_before_spam).abs()
                < 1e-5,
            "spamming ReturnToHelipad on the same pad should preserve reload_progress"
        );

        // Now move heli_a away mid-reload (stays ALIVE!) -> must immediately release pad1 & clear reload_progress!
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![heli_a],
            x: 100.0,
            z: 84.0,
            shift_queue: false,
        });
        assert_eq!(
            w.buildings.reloading_heli_id[p1_idx], 0,
            "moving a reloading helicopter away must immediately release the Helipad slot"
        );
        assert_eq!(
            w.units.reload_progress[w.units.index_of(heli_a).unwrap()],
            0.0,
            "moving away must clear stale reload_progress"
        );

        // 2. Now heli_b (empty) reloads cleanly on pad1!
        w.apply_player_command(PlayerCommand::HelipadReload {
            player_id: 0,
            heli_ids: vec![heli_b],
            helipad_id: pad1,
            shift_queue: false,
        });
        for _ in 0..120 {
            w.step();
        }
        let bi_after = w.units.index_of(heli_b).unwrap();
        assert_eq!(
            w.units.rocket_count[bi_after], HELI_MAX_ROCKETS,
            "heli_b must reload cleanly on unoccupied pad1 after heli_a moved away"
        );
        assert_eq!(w.units.flags[bi_after] & UNIT_FLAG_LOW_AMMO, 0);

        // 3. Exact tick-24381 bug-report state recovery: pre-corrupted stale `reloading_heli_id`
        //    pointing to a live full-ammo heli 11 tiles away with stale `reload_progress = 1.60`
        let bi_b = w.units.index_of(heli_b).unwrap();
        w.units.rocket_count[bi_b] = 0;
        w.units.flags[bi_b] |= UNIT_FLAG_LOW_AMMO;
        w.units.pos_x[bi_b] = 101.7;
        w.units.pos_z[bi_b] = 100.1;
        let fi = w.units.index_of(heli_full).unwrap();
        w.units.pos_x[fi] = 102.0;
        w.units.pos_z[fi] = 89.0;
        w.units.rocket_count[fi] = HELI_MAX_ROCKETS;
        w.units.reload_progress[fi] = 1.60;
        w.units.order_queue[fi].clear();
        w.buildings.reloading_heli_id[p1_idx] = heli_full;
        w.apply_player_command(PlayerCommand::HelipadReload {
            player_id: 0,
            heli_ids: vec![heli_b],
            helipad_id: pad1,
            shift_queue: false,
        });
        for _ in 0..120 {
            w.step();
        }
        assert_eq!(
            w.units.reload_progress[w.units.index_of(heli_full).unwrap()],
            0.0,
            "stale reload_progress on idle heli must be cleared"
        );
        assert_eq!(
            w.units.rocket_count[w.units.index_of(heli_b).unwrap()],
            HELI_MAX_ROCKETS,
            "empty heli on pad with leaked slot must reclaim slot and reload to 8/8 rockets"
        );

        // 4. Auto-assign (`helipad_id == 0`, hotkey R) with mixed full + 2 empty helis & 2 pads:
        //    skips full heli and spreads the 2 empty helis across pad1 + pad2 simultaneously!
        let ai2 = w.units.index_of(heli_a).unwrap();
        let bi2 = w.units.index_of(heli_b).unwrap();
        w.units.rocket_count[ai2] = 0;
        w.units.rocket_count[bi2] = 0;
        w.units.pos_x[ai2] = 100.5;
        w.units.pos_z[ai2] = 101.0;
        w.units.pos_x[bi2] = 101.5;
        w.units.pos_z[bi2] = 101.0;
        w.apply_player_command(PlayerCommand::HelipadReload {
            player_id: 0,
            heli_ids: vec![heli_full, heli_a, heli_b],
            helipad_id: 0,
            shift_queue: false,
        });
        assert!(
            w.units.order_queue[w.units.index_of(heli_full).unwrap()].is_empty(),
            "hotkey R auto-reload should skip full-ammo helicopters"
        );
        let ord_a = w.units.order_queue[w.units.index_of(heli_a).unwrap()]
            .front()
            .copied();
        let ord_b = w.units.order_queue[w.units.index_of(heli_b).unwrap()]
            .front()
            .copied();
        assert_ne!(
            ord_a, ord_b,
            "hotkey R should spread 2 empty helicopters across 2 free Helipads (pad1={pad1}, pad2={pad2})"
        );
        for _ in 0..140 {
            w.step();
        }
        assert_eq!(
            w.units.rocket_count[w.units.index_of(heli_a).unwrap()],
            HELI_MAX_ROCKETS
        );
        assert_eq!(
            w.units.rocket_count[w.units.index_of(heli_b).unwrap()],
            HELI_MAX_ROCKETS
        );
    }

    #[test]
    fn building_repair_rate_35hps_coop_scaling_credit_cost_and_broke_half_speed() {
        // 1. Solo repair at 35 HP/s + 18% building cost per full HP bar
        let mut w = new_open_arena(501);
        w.players[0].passive_income_per_sec = 0.0;
        w.players[0].credits = 500.0;
        let bid = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 120.0, 120.0, 1.0);
        let bi = w.buildings.index_of(bid).unwrap();
        w.buildings.hp[bi] = 1000.0; // missing 1000 / 2000 HP (50% bar)

        let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 124.2, 120.0, std::f32::consts::PI);
        w.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 0,
            engineer_ids: vec![eng],
            building_id: bid,
            shift_queue: false,
        });
        // Step 20 ticks (1.0s) -> expect +35.0 HP and cost = 0.18 * 1200 * (35/2000) = 3.78 credits
        for _ in 0..20 {
            w.step();
        }
        let bi = w.buildings.index_of(bid).unwrap();
        let gained = w.buildings.hp[bi] - 1000.0;
        assert!(
            (gained - 35.0).abs() < 0.5,
            "solo building repair should be 35 HP/s, got {gained:.2}"
        );
        let expected_cost = REPAIR_COST_RATIO
            * (BuildingKind::Barracks.credit_cost() as f32)
            * (gained / BuildingKind::Barracks.max_hp());
        let spent = 500.0 - w.players[0].credits;
        assert!(
            (spent - expected_cost).abs() < 0.1,
            "expected repair cost {expected_cost:.3}, spent {spent:.3}"
        );

        // 2. Cooperative geometric diminishing returns (2 Engineers = 35 * 1.5 = 52.5 HP/s)
        let eng2 = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 115.8, 120.0, 0.0);
        w.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 0,
            engineer_ids: vec![eng2],
            building_id: bid,
            shift_queue: false,
        });
        let hp_before_coop = w.buildings.hp[bi];
        for _ in 0..20 {
            w.step();
        }
        let coop_gained = w.buildings.hp[w.buildings.index_of(bid).unwrap()] - hp_before_coop;
        assert!(
            (coop_gained - 35.0 * 1.5).abs() < 1.0,
            "2-Engineer geometric repair should be 52.5 HP/s, got {coop_gained:.2}"
        );

        // 3. Broke player (< 50 credits) repairs at 50% speed for FREE (never locked out!)
        w.players[0].credits = 20.0;
        let hp_before_broke = w.buildings.hp[w.buildings.index_of(bid).unwrap()];
        for _ in 0..20 {
            w.step();
        }
        let broke_gained = w.buildings.hp[w.buildings.index_of(bid).unwrap()] - hp_before_broke;
        assert!(
            (broke_gained - 35.0 * 1.5 * 0.5).abs() < 1.0,
            "broke player should repair at 50% speed (26.25 HP/s for 2 eng), got {broke_gained:.2}"
        );
        assert!(
            (w.players[0].credits - 20.0).abs() < 1e-4,
            "broke repair must be free, credits changed to {}",
            w.players[0].credits
        );
    }

    #[test]
    fn weighted_supply_cap_costs_lobby_scaling_and_queued_supply_enforcement() {
        use crate::abi::{HUD_UNIT_CAP, HUD_UNIT_COUNT};

        assert_eq!(UnitKind::Engineer.supply_cost(), 1);
        assert_eq!(UnitKind::Infantry.supply_cost(), 1);
        assert_eq!(UnitKind::Tank.supply_cost(), 3);
        assert_eq!(UnitKind::Helicopter.supply_cost(), 4);

        // Lobby cap scaling by players_per_team
        assert_eq!(MatchConfig::skirmish_1v1(1).unit_cap_per_player, 120);
        assert_eq!(MatchConfig::symmetric(1, 8, 2).unit_cap_per_player, 120); // 4v4
        assert_eq!(MatchConfig::symmetric(1, 10, 2).unit_cap_per_player, 100); // 5v5
        assert_eq!(MatchConfig::symmetric(1, 16, 2).unit_cap_per_player, 100); // 8v8
        assert_eq!(MatchConfig::match_8v8v8v8(1).unit_cap_per_player, 100); // 8 per team
        assert_eq!(MatchConfig::match_16v16(1).unit_cap_per_player, 90); // 16 per team

        let mut w = new_open_arena(502);
        w.players[0].credits = 5000.0;
        w.players[0].unit_cap = 10;
        let fac = w.spawn_match_building(BuildingKind::Factory, 0, 0, 110.0, 120.0, 1.0);
        let pad = w.spawn_match_building(BuildingKind::Helipad, 0, 0, 124.0, 120.0, 1.0);

        w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 120.0, 0.0); // 3
        w.spawn_match_unit(UnitKind::Infantry, 0, 0, 102.0, 120.0, 0.0); // +1 = 4
        assert_eq!(w.player_supply_used(0), 4);

        // Queue a Helicopter (+4 => 8/10)
        w.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 0,
            building_id: pad,
            kind: UnitKind::Helicopter,
        });
        assert_eq!(w.player_supply_used(0), 8);
        assert_eq!(w.players[0].unit_count, 8);

        // Trying to queue a Tank (+3 => 11 > 10) MUST be rejected!
        let creds_before = w.players[0].credits;
        w.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 0,
            building_id: fac,
            kind: UnitKind::Tank,
        });
        assert_eq!(w.player_supply_used(0), 8);
        assert_eq!(
            w.buildings.queue[w.buildings.index_of(fac).unwrap()]
                .items
                .len(),
            0
        );
        assert!((w.players[0].credits - creds_before).abs() < 1e-4);

        // HUD buffer reports exact weighted supply (8 / 10)
        let mut snaps = DoubleBufferedSnapshots::new(64, 32, 16, 16);
        snaps.publish(&w, 0.0);
        assert_eq!(snaps.front().hud[HUD_UNIT_COUNT], 8);
        assert_eq!(snaps.front().hud[HUD_UNIT_CAP], 10);

        // Canceling the queued Helicopter releases its 4 supply -> now Tank (+3 => 7/10) succeeds!
        w.apply_player_command(PlayerCommand::CancelQueue {
            player_id: 0,
            building_id: pad,
            slot: 0,
        });
        assert_eq!(w.player_supply_used(0), 4);
        w.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 0,
            building_id: fac,
            kind: UnitKind::Tank,
        });
        assert_eq!(w.player_supply_used(0), 7);
    }

    #[test]
    fn helicopter_smart_rocket_discipline_retreat_nose_unlock_ballistic_lead_and_proximity_fuze() {
        use std::f32::consts::PI;

        // 1. Smart Rocket Discipline: Heli auto-engaging Infantry uses chin gun ONLY (0 rockets fired!)
        let mut w = new_open_arena(503);
        let heli = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 100.0, 120.0, 0.0);
        let inf = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 112.0, 120.0, PI);
        let inf_i = w.units.index_of(inf).unwrap();
        w.units.hp[inf_i] = 500.0; // tanky dummy infantry
        w.units.max_hp[inf_i] = 500.0;
        for _ in 0..30 {
            w.step();
        }
        assert_eq!(
            w.units.rocket_count[w.units.index_of(heli).unwrap()],
            HELI_MAX_ROCKETS,
            "Helicopter must NOT auto-fire rockets at Infantry (chin gun only)"
        );
        assert!(
            w.units.hp[w.units.index_of(inf).unwrap()] < 500.0,
            "Helicopter chin gun should still damage Infantry"
        );

        // Explicit AttackEntity on Infantry DOES allow rockets!
        w.apply_player_command(PlayerCommand::AttackEntity {
            player_id: 0,
            unit_ids: vec![heli],
            target_id: inf,
            shift_queue: false,
        });
        for _ in 0..20 {
            w.step();
        }
        assert!(
            w.units.rocket_count[w.units.index_of(heli).unwrap()] < HELI_MAX_ROCKETS,
            "Explicit AttackEntity on Infantry should allow Helicopter rockets"
        );

        // 2. Release Nose-Lock on Retreat: fleeing 180° away from enemy Tank turns forward & runs at full speed!
        let mut wr = new_open_arena(504);
        let h_ret = wr.spawn_match_unit(UnitKind::Helicopter, 0, 0, 120.0, 120.0, 0.0);
        let _enemy_tank = wr.spawn_match_unit(UnitKind::Tank, 1, 1, 134.0, 120.0, PI);
        // Step 5 ticks so Heli locks onto enemy Tank to the East
        for _ in 0..5 {
            wr.step();
        }
        // Issue retreat Move order directly West (180° away from enemy Tank!)
        wr.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![h_ret],
            x: 60.0,
            z: 120.0,
            shift_queue: false,
        });
        // Step 60 ticks (3.0s): ~0.83s turn + ~2.17s full 10.5 speed >> reverse crawl (4.725 * 3 = 14.2 tiles)
        for _ in 0..60 {
            wr.step();
        }
        let hi = wr.units.index_of(h_ret).unwrap();
        let fled_dist = 120.0 - wr.units.pos_x[hi];
        let heading_err = crate::types::wrap_angle(wr.units.hull_heading[hi] - PI).abs();
        assert!(
            heading_err < 0.25,
            "Retreating Helicopter should rotate nose forward toward West (err={heading_err:.2} rad)"
        );
        assert!(
            fled_dist > 20.0,
            "Retreating Helicopter should flee at full speed, not 45% reverse-crawl (fled={fled_dist:.2})"
        );

        // 3. 1st-Order Ballistic Velocity Lead for Tank shell vs moving target
        let mut wl = new_open_arena(505);
        let tank = wl.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 120.0, 0.0);
        let mover = wl.spawn_match_unit(
            UnitKind::Tank,
            1,
            1,
            126.0,
            120.0,
            std::f32::consts::FRAC_PI_2,
        );
        let mi = wl.units.index_of(mover).unwrap();
        wl.units.vel_x[mi] = 0.0;
        wl.units.vel_z[mi] = 5.4; // moving South at full Tank speed
        wl.refresh_spatial_and_fow();
        let ti = wl.units.index_of(tank).unwrap();
        let lead_aim = acquire_and_plan_fire_detailed(
            ti,
            wl.tick,
            &wl.units,
            &wl.buildings,
            &wl.spatial,
            &wl.fow,
            None,
            &[],
            0,
        )
        .expect("Tank should acquire moving enemy Tank")
        .aim_angle;
        assert!(
            lead_aim > 0.04 && lead_aim < 0.12,
            "2x-speed Tank ballistic lead should aim cleanly ahead (+Z) of South-moving target (~0.061 rad), got aim={lead_aim:.4} rad"
        );

        // 4. 1.8-tile Proximity Fuze on Helicopter air-to-air rocket passing 1.65 tiles off-center of enemy Heli
        let mut wp = new_open_arena(506);
        let enemy_heli = wp.spawn_match_unit(UnitKind::Helicopter, 1, 1, 120.0, 121.65, PI);
        let ehi = wp.units.index_of(enemy_heli).unwrap();
        let ey = wp.units.pos_y[ehi];
        let hp0 = wp.units.hp[ehi];
        wp.projectiles.spawn_ordnance(ProjectileSpawn {
            x: 115.0,
            y: ey,
            z: 120.0,
            vx: 34.0,
            vy: 0.0,
            vz: 0.0,
            kind: ProjectileKind::HeliRocket,
            team: 0,
            owner: 0,
            source_id: 99999,
            damage: 90.0,
            splash_radius: crate::combat::HELI_ROCKET_SPLASH_RADIUS,
            siege_mult: 1.15,
            hits_air: true,
            max_age_sec: 1.0,
        });
        for _ in 0..8 {
            wp.step();
        }
        assert!(
            wp.units.hp[wp.units.index_of(enemy_heli).unwrap()] < hp0,
            "Heli air-to-air rocket passing within 1.8 tiles (1.65) must detonate via proximity fuze"
        );
    }

    #[test]
    fn infantry_cover_fortify_floor_hold_fire_ambush_and_unchanged_forest_speed() {
        // 1. Forest speed MUST remain unchanged at 0.85!
        assert!((TerrainCell::Forest.speed_multiplier(UnitKind::Infantry) - 0.85).abs() < 1e-6);
        assert!((TerrainCell::Forest.speed_multiplier(UnitKind::Engineer) - 0.85).abs() < 1e-6);

        // 2. Fortify (0.34) + Forest Cover (0.60) floors at 0.28 instead of 0.204
        let mut w = new_open_arena(507);
        let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
        let ii = w.units.index_of(inf).unwrap();
        w.units.flags[ii] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_STEALTH;
        crate::combat::apply_unit_damage(&mut w.units, ii, 100.0);
        let taken = 80.0 - w.units.hp[ii];
        assert!(
            (taken - 28.0).abs() < 1e-4,
            "Fortify + Forest cover should floor damage multiplier at 0.28 (expected 28.0 dmg, got {taken:.3})"
        );

        // 3. Hold-Fire / Ambush toggle: suppresses auto-engage in forest while staying stealthed,
        //    until toggled off OR given explicit AttackEntity!
        let mut wa = new_open_arena(508);
        for z in 115..=125 {
            for x in 115..=125 {
                wa.terrain.set_cell(x, z, TerrainCell::Forest, 1.0);
            }
        }
        let ambush_inf = wa.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
        let enemy =
            wa.spawn_match_unit(UnitKind::Infantry, 1, 1, 128.0, 120.0, std::f32::consts::PI);
        wa.set_hold_fire(0, &[ambush_inf], Some(true));
        let ai = wa.units.index_of(ambush_inf).unwrap();
        assert_ne!(wa.units.flags[ai] & UNIT_FLAG_HOLD_FIRE, 0);

        let enemy_hp0 = wa.units.hp[wa.units.index_of(enemy).unwrap()];
        for _ in 0..30 {
            wa.step();
        }
        assert_eq!(
            wa.units.hp[wa.units.index_of(enemy).unwrap()],
            enemy_hp0,
            "Hold-Fire Infantry must NOT auto-engage enemy"
        );
        assert_eq!(
            wa.units.flags[wa.units.index_of(ambush_inf).unwrap()]
                & crate::types::UNIT_FLAG_REVEALED,
            0,
            "Hold-Fire Infantry in forest must stay stealthed"
        );

        // Explicit AttackEntity DOES fire even with Hold-Fire enabled!
        wa.apply_player_command(PlayerCommand::AttackEntity {
            player_id: 0,
            unit_ids: vec![ambush_inf],
            target_id: enemy,
            shift_queue: false,
        });
        for _ in 0..20 {
            wa.step();
        }
        assert!(
            wa.units.hp[wa.units.index_of(enemy).unwrap()] < enemy_hp0,
            "Explicit AttackEntity should allow Hold-Fire Infantry to open fire"
        );
    }

    #[test]
    fn oil_derrick_sublinear_scaling_bounty_split_and_scrap_credit_popup_events() {
        use crate::abi::{FX_END_X, FX_EVENT_STRIDE_WORDS, FX_META_PACKED, HUD_FX_EVENT_COUNT};

        // 1. Sub-linear team-size scaling constants
        assert_eq!(oil_derrick_income_per_player(1), 3.0);
        assert_eq!(oil_derrick_income_per_player(2), 2.0);
        assert_eq!(oil_derrick_income_per_player(4), 2.0);
        assert_eq!(oil_derrick_income_per_player(5), 1.0);
        assert_eq!(oil_derrick_income_per_player(16), 1.0);

        // 2. 1v1 Derrick income is +3 cr/s & 2v2 split bounty (+$125 each to Player 0 & Player 2)
        let mut w = World::new_match(MatchConfig::symmetric(42, 4, 2)); // 2v2: p0 & p2 on team 0
        for p in &mut w.players {
            p.credits = 1000.0;
        }
        let did = (0..w.buildings.len())
            .find(|&bi| w.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
            .map(|bi| w.buildings.ids[bi])
            .unwrap();
        let bi = w.buildings.index_of(did).unwrap();
        let (dx, dz) = (w.buildings.pos_x[bi], w.buildings.pos_z[bi]);
        let (e0x, e0z) = w.terrain.find_nearest_footprint_passable(
            UnitKind::Engineer,
            dx - 3.2,
            dz,
            UnitKind::Engineer.footprint_clearance_margin(),
            6,
        );
        let (e2x, e2z) = w.terrain.find_nearest_footprint_passable(
            UnitKind::Engineer,
            dx + 3.2,
            dz,
            UnitKind::Engineer.footprint_clearance_margin(),
            6,
        );
        let e0 = w.spawn_match_unit(UnitKind::Engineer, 0, 0, e0x, e0z, 0.0);
        let e2 = w.spawn_match_unit(UnitKind::Engineer, 0, 2, e2x, e2z, std::f32::consts::PI);
        w.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 0,
            engineer_ids: vec![e0],
            building_id: did,
            shift_queue: false,
        });
        w.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 2,
            engineer_ids: vec![e2],
            building_id: did,
            shift_queue: false,
        });
        let mut saw_bounty_p0 = false;
        let mut saw_bounty_p2 = false;
        let mut saw_derrick_alert = false;
        for _ in 0..410 {
            w.step();
            for pop in &w.fx.credit_popups {
                if pop.source == CREDIT_SOURCE_DERRICK_BOUNTY {
                    assert!((pop.amount - 125.0).abs() < 1e-3);
                    if pop.player_id == 0 {
                        saw_bounty_p0 = true;
                    }
                    if pop.player_id == 2 {
                        saw_bounty_p2 = true;
                    }
                }
            }
            for al in &w.fx.alerts {
                if al.alert_kind == ALERT_KIND_DERRICK_CAPTURED && al.team == 0 {
                    saw_derrick_alert = true;
                }
            }
            if saw_bounty_p0 && saw_bounty_p2 {
                break;
            }
        }
        assert!(
            saw_bounty_p0 && saw_bounty_p2,
            "Split +$125 Derrick bounty must fire for both contributing owners"
        );
        assert!(
            saw_derrick_alert,
            "Derrick capture must emit tactical alert"
        );
        assert!((w.players[0].passive_income_per_sec - 12.0).abs() < 1e-4);

        // 3. Scrap salvage emits FX_KIND_CREDIT_POPUP in RenderSnapshotBuffer!
        let mut ws = new_open_arena(509);
        let sid = ws.alloc_entity_id();
        ws.scrap.spawn(sid, 122.0, 1.0, 120.0, 0.0, UnitKind::Tank); // $200 scrap
        let eng = ws.spawn_match_unit(UnitKind::Engineer, 0, 0, 120.0, 120.0, 0.0);
        ws.apply_player_command(PlayerCommand::CollectScrap {
            player_id: 0,
            engineer_ids: vec![eng],
            scrap_id: sid,
            x: 122.0,
            z: 120.0,
            radius: 12.0,
            shift_queue: false,
        });
        let mut snaps = DoubleBufferedSnapshots::new(64, 32, 16, 16);
        let mut saw_scrap_fx = false;
        for _ in 0..50 {
            ws.step();
            if !ws.fx.credit_popups.is_empty() {
                snaps.publish(&ws, 0.0);
                let front = snaps.front();
                for k in 0..front.hud[HUD_FX_EVENT_COUNT] as usize {
                    let base = k * FX_EVENT_STRIDE_WORDS;
                    let meta = front.fx_events[base + FX_META_PACKED];
                    let fx_kind = (meta & 0xFF) as u8;
                    let src = ((meta >> 8) & 0xFF) as u8;
                    let amount = f32::from_bits(front.fx_events[base + FX_END_X]);
                    if fx_kind == FX_KIND_CREDIT_POPUP && src == CREDIT_SOURCE_SCRAP {
                        assert!((amount - 200.0).abs() < 1e-3);
                        saw_scrap_fx = true;
                    }
                }
            }
        }
        assert!(
            saw_scrap_fx,
            "Scrap collection must emit FX_KIND_CREDIT_POPUP (+$200) in ABI snapshot"
        );
    }

    #[test]
    fn disallow_building_on_roads_and_fallback_engineer_respawn_at_factory_or_helipad() {
        // 1. Disallow building on Road tiles
        let mut w = new_open_arena(510);
        assert!(w
            .terrain
            .can_place_building(BuildingKind::Barracks, 120.0, 120.0));
        w.terrain.set_cell(120, 120, TerrainCell::Road, 1.0);
        assert!(
            !w.terrain
                .can_place_building(BuildingKind::Barracks, 120.0, 120.0),
            "Buildings must NOT be placeable on Road tiles"
        );

        // 2. Fallback Engineer auto-respawn in 1v1 at own surviving Factory after 18s (360 ticks)
        let mut w1 = new_open_arena(511);
        w1.players[0].has_built_production = true;
        w1.players[1].has_built_production = true;
        w1.spawn_match_building(BuildingKind::Factory, 0, 0, 100.0, 120.0, 1.0);
        w1.spawn_match_building(BuildingKind::Barracks, 1, 1, 160.0, 120.0, 1.0);
        // Player 0 has 0 Engineers & 0 Barracks, only a Factory!
        for _ in 0..355 {
            w1.step();
        }
        assert_eq!(
            alive_count(&w1, 0, UnitKind::Engineer),
            0,
            "Fallback Factory respawn must wait full 18.0s (not 12s)"
        );
        let mut saw_respawn_alert = false;
        for _ in 0..10 {
            w1.step();
            if w1.fx.alerts.iter().any(|a| {
                a.alert_kind == ALERT_KIND_ENGINEER_RESPAWNED && a.player_id == 0 && a.team == 0
            }) {
                saw_respawn_alert = true;
            }
        }
        assert_eq!(
            alive_count(&w1, 0, UnitKind::Engineer),
            1,
            "Player 0 must auto-respawn a free Engineer at surviving Factory after 18s"
        );
        assert!(
            saw_respawn_alert,
            "Engineer respawn must emit tactical alert"
        );
    }

    #[test]
    fn lof_blocked_flag_and_tactical_alert_events_abi_exposure() {
        use crate::abi::{UNIT_ENTITY_ID, UNIT_FLAGS, UNIT_STRIDE_WORDS};

        let mut w = new_open_arena(512);
        let shooter = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 120.0, 0.0);
        // Friendly Tank directly in the firing corridor between Tank and enemy Tank
        let _ally = w.spawn_match_unit(UnitKind::Tank, 0, 0, 108.0, 120.0, 0.0);
        let _enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 122.0, 120.0, std::f32::consts::PI);

        w.step();
        let si = w.units.index_of(shooter).unwrap();
        assert_ne!(
            w.units.flags[si] & UNIT_FLAG_LOF_BLOCKED,
            0,
            "Tank holding fire strictly due to ally in corridor must set UNIT_FLAG_LOF_BLOCKED"
        );

        let mut snaps = DoubleBufferedSnapshots::new(64, 32, 16, 16);
        snaps.publish(&w, 0.0);
        let front = snaps.front();
        let mut found_flag = false;
        for k in 0..front.header[crate::abi::HDR_UNIT_COUNT] as usize {
            let base = k * UNIT_STRIDE_WORDS;
            if front.units[base + UNIT_ENTITY_ID] == shooter {
                assert_ne!(front.units[base + UNIT_FLAGS] & UNIT_FLAG_LOF_BLOCKED, 0);
                found_flag = true;
            }
        }
        assert!(
            found_flag,
            "UNIT_FLAG_LOF_BLOCKED must be published in UnitRenderRecord.flags"
        );
    }

    #[test]
    fn engineer_field_tank_repair_28hps_50pct_cap_auto_repair_and_zero_vibration() {
        let mut w = new_open_arena(513);
        w.players[0].passive_income_per_sec = 0.0;
        w.players[0].credits = 500.0;

        let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 120.0, 120.0, 0.0);
        let ti = w.units.index_of(tank).unwrap();
        w.units.hp[ti] = 100.0; // < 50% of 550 (= 275 HP)
        let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 114.0, 120.0, 0.0);

        // Enable Auto-Repair (Q) with no buildings -> should automatically repair nearby Tank < 50% HP!
        w.apply_player_command(PlayerCommand::EngineerAutoMode {
            player_id: 0,
            engineer_ids: vec![eng],
            auto_repair: true,
            auto_reclaim: false,
            reclaim_center_x: 114.0,
            reclaim_center_z: 120.0,
            reclaim_radius: 24.0,
        });

        // Walk into standoff & repair
        let mut working_ticks = 0u32;
        let mut max_work_disp = 0.0_f32;
        let mut prev_pos = (114.0_f32, 120.0_f32);
        let mut hp_after_1s_work: Option<f32> = None;
        let mut hp_at_work_start = 100.0_f32;

        for _ in 0..240 {
            w.step();
            let ei = w.units.index_of(eng).unwrap();
            let cur = (w.units.pos_x[ei], w.units.pos_z[ei]);
            if (w.units.flags[ei] & crate::types::UNIT_FLAG_WORKING) != 0 {
                if working_ticks == 0 {
                    hp_at_work_start = w.units.hp[w.units.index_of(tank).unwrap()];
                }
                working_ticks += 1;
                if working_ticks >= 3 {
                    let disp = (cur.0 - prev_pos.0).hypot(cur.1 - prev_pos.1);
                    max_work_disp = max_work_disp.max(disp);
                }
                if working_ticks == 21 {
                    hp_after_1s_work = Some(w.units.hp[w.units.index_of(tank).unwrap()]);
                }
            }
            prev_pos = cur;
        }

        let gained_1s =
            hp_after_1s_work.expect("Engineer should reach and repair Tank") - hp_at_work_start;
        assert!(
            (gained_1s - 28.0).abs() < 2.0,
            "Solo Engineer Tank repair should be 28 HP/s, got {gained_1s:.2}"
        );
        assert!(
            max_work_disp < 0.01,
            "Engineer repairing Tank must hold clean standoff with zero vibration (max_disp={max_work_disp:.4})"
        );
        let final_hp = w.units.hp[w.units.index_of(tank).unwrap()];
        assert!(
            (final_hp - 275.0).abs() < 0.25,
            "Engineer field repair MUST strictly stop at 50% Tank max_hp (275.0), got {final_hp:.2}"
        );
        assert!(
            w.players[0].credits < 500.0 && w.players[0].credits > 450.0,
            "Engineer Tank repair should deduct modest 18% proportional cost, credits={:.2}",
            w.players[0].credits
        );
    }

    #[test]
    fn factory_tank_dock_repair_to_100pct_single_slot_abort_eject_destroy_and_abi_progress() {
        use crate::abi::{
            BLDG_BUILD_PROGRESS, BLDG_ENTITY_ID, BLDG_FLAGS_SIZE, BUILDING_STRIDE_WORDS,
        };

        let mut w = new_open_arena(514);
        w.players[0].passive_income_per_sec = 0.0;
        w.players[0].credits = 1000.0;

        let fac = w.spawn_match_building(BuildingKind::Factory, 0, 0, 120.0, 120.0, 1.0);
        let t1 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 126.0, 120.0, std::f32::consts::PI);
        let t2 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 129.0, 120.0, std::f32::consts::PI);
        let t1_i0 = w.units.index_of(t1).unwrap();
        let t2_i0 = w.units.index_of(t2).unwrap();
        w.units.hp[t1_i0] = 200.0;
        w.units.hp[t2_i0] = 200.0;

        // Order both damaged Tanks to repair at the same Factory -> one at a time!
        w.order_repair_at_building(0, &[t1, t2], fac, false);
        for _ in 0..15 {
            w.step();
        }

        let fi = w.buildings.index_of(fac).unwrap();
        let t1i = w.units.index_of(t1).unwrap();
        let t2i = w.units.index_of(t2).unwrap();
        assert_eq!(
            w.buildings.reloading_heli_id[fi], t1,
            "t1 should claim single Factory repair slot"
        );
        assert_ne!(
            w.units.flags[t1i] & UNIT_FLAG_DOCKED,
            0,
            "t1 should enter Factory (UNIT_FLAG_DOCKED)"
        );
        assert_eq!(
            w.units.flags[t2i] & UNIT_FLAG_DOCKED,
            0,
            "t2 must wait outside while Factory is occupied"
        );
        assert!(
            !w.fow.is_unit_visible_to_team(&w.units, t1i, 1),
            "Docked Tank must be hidden/untargetable to enemy team"
        );

        // ABI publishes BLDG_FLAG_REPAIRING_UNIT and live HP ratio in BLDG_BUILD_PROGRESS
        let mut snaps = DoubleBufferedSnapshots::new(64, 32, 16, 16);
        snaps.publish(&w, 0.0);
        let front = snaps.front();
        let mut saw_repair_abi = false;
        for k in 0..front.header[crate::abi::HDR_BUILDING_COUNT] as usize {
            let base = k * BUILDING_STRIDE_WORDS;
            if front.buildings[base + BLDG_ENTITY_ID] == fac {
                let bflags = (front.buildings[base + BLDG_FLAGS_SIZE] & 0xFFFF) as u16;
                let prog = f32::from_bits(front.buildings[base + BLDG_BUILD_PROGRESS]);
                assert_ne!(bflags & BLDG_FLAG_REPAIRING_UNIT, 0);
                assert!(
                    prog > 0.35 && prog < 0.99,
                    "repair progress should be in (0.35, 0.99), got {prog}"
                );
                saw_repair_abi = true;
            }
        }
        assert!(saw_repair_abi);

        // Control-group selection still preserves docked Tank & Move order immediately aborts/ejects it!
        assert_eq!(
            w.select_entity_ids(0, &[t1]),
            1,
            "Control group recall must preserve docked Tank"
        );
        let hp_before_abort = w.units.hp[w.units.index_of(t1).unwrap()];
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![t1],
            x: 140.0,
            z: 120.0,
            shift_queue: false,
        });
        assert_eq!(
            w.units.flags[w.units.index_of(t1).unwrap()] & UNIT_FLAG_DOCKED,
            0
        );
        assert_eq!(
            w.buildings.reloading_heli_id[w.buildings.index_of(fac).unwrap()],
            0
        );
        assert!((w.units.hp[w.units.index_of(t1).unwrap()] - hp_before_abort).abs() < 1e-3);

        // Now t2 enters Factory and repairs to 100% HP (550.0) and auto-exits!
        for _ in 0..160 {
            w.step();
        }
        let t2i_done = w.units.index_of(t2).unwrap();
        assert!(
            (w.units.hp[t2i_done] - 550.0).abs() < 0.1,
            "t2 should repair to 100% HP"
        );
        assert_eq!(
            w.units.flags[t2i_done] & UNIT_FLAG_DOCKED,
            0,
            "t2 should auto-exit when full HP"
        );
        assert_eq!(
            w.buildings.reloading_heli_id[w.buildings.index_of(fac).unwrap()],
            0
        );

        // Destroy Factory while t1 is docked inside -> t1 MUST be safely ejected at current HP!
        let t1_idx = w.units.index_of(t1).unwrap();
        w.units.pos_x[t1_idx] = 124.5;
        w.units.pos_z[t1_idx] = 120.0;
        w.units.hp[t1_idx] = 220.0;
        w.order_repair_at_building(0, &[t1], fac, false);
        for _ in 0..5 {
            w.step();
        }
        assert_ne!(
            w.units.flags[w.units.index_of(t1).unwrap()] & UNIT_FLAG_DOCKED,
            0
        );
        let hp_at_destroy = w.units.hp[w.units.index_of(t1).unwrap()];
        let fac_i_destroy = w.buildings.index_of(fac).unwrap();
        w.buildings.hp[fac_i_destroy] = 0.0;
        w.step();
        assert!(
            w.buildings.index_of(fac).is_none(),
            "Factory should be destroyed"
        );
        let t1_ejected = w
            .units
            .index_of(t1)
            .expect("Docked Tank must NEVER be deleted on Factory death");
        assert_eq!(w.units.flags[t1_ejected] & UNIT_FLAG_DOCKED, 0);
        assert!((w.units.hp[t1_ejected] - hp_at_destroy).abs() < 10.0);
    }

    #[test]
    fn helipad_damaged_heli_dock_repair_even_with_full_rockets_reload_and_destroy_eject() {
        let mut w = new_open_arena(515);
        w.players[0].passive_income_per_sec = 0.0;
        w.players[0].credits = 1000.0;

        let pad = w.spawn_match_building(BuildingKind::Helipad, 0, 0, 120.0, 120.0, 1.0);
        let heli = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 122.0, 120.0, 0.0);
        let hi = w.units.index_of(heli).unwrap();
        // Full 8/8 rockets, but damaged HP (110 / 260)!
        assert_eq!(w.units.rocket_count[hi], HELI_MAX_ROCKETS);
        w.units.hp[hi] = 110.0;

        // Hotkey R (`helipad_id == 0`) MUST dock damaged Helicopter even when rockets are 8/8!
        w.apply_player_command(PlayerCommand::HelipadReload {
            player_id: 0,
            heli_ids: vec![heli],
            helipad_id: 0,
            shift_queue: false,
        });
        for _ in 0..5 {
            w.step();
        }
        assert_ne!(
            w.units.flags[w.units.index_of(heli).unwrap()] & UNIT_FLAG_DOCKED,
            0,
            "Damaged Helicopter with 8/8 rockets must dock inside Helipad"
        );
        // Step 80 ticks (4.0s; 150 HP @ 50 HP/s = 3.0s) -> fully repaired & auto-exited!
        for _ in 0..80 {
            w.step();
        }
        let hi2 = w.units.index_of(heli).unwrap();
        assert!(
            (w.units.hp[hi2] - 260.0).abs() < 0.1,
            "Helipad should repair Helicopter to 100% HP"
        );
        assert_eq!(
            w.units.flags[hi2] & UNIT_FLAG_DOCKED,
            0,
            "Helicopter should auto-exit once full HP & rockets"
        );

        // Eject button (`eject_docked_unit`) while both reloading & repairing
        w.units.hp[hi2] = 120.0;
        w.units.rocket_count[hi2] = 0;
        w.units.pos_x[hi2] = 121.0;
        w.units.pos_z[hi2] = 120.0;
        w.order_repair_at_building(0, &[heli], pad, false);
        for _ in 0..5 {
            w.step();
        }
        assert_ne!(
            w.units.flags[w.units.index_of(heli).unwrap()] & UNIT_FLAG_DOCKED,
            0
        );
        assert!(w.eject_docked_unit(0, pad));
        assert_eq!(
            w.units.flags[w.units.index_of(heli).unwrap()] & UNIT_FLAG_DOCKED,
            0
        );
        assert_eq!(
            w.buildings.reloading_heli_id[w.buildings.index_of(pad).unwrap()],
            0
        );
    }

    // -----------------------------------------------------------------------
    // 28-Item Wave Regression & Feature Tests
    // -----------------------------------------------------------------------

    #[test]
    fn wave28_05_tank_shells_detonate_and_terminate_on_every_building_kind() {
        use crate::soa::ProjectileSpawn;

        let all_kinds = [
            BuildingKind::Barracks,
            BuildingKind::Factory,
            BuildingKind::Helipad,
            BuildingKind::CivilianSmall,
            BuildingKind::CivilianLarge,
            BuildingKind::OilDerrick,
        ];
        for bkind in all_kinds {
            // Test both center-line shot AND corner-grazing shot AND close-range shot!
            let (fx, fz) = bkind.footprint();
            let corner_z_off = (fz as f32) * 0.5 - 0.15;
            for (label, start_dx, z_off) in [
                ("center", -8.0_f32, 0.0_f32),
                ("corner", -8.0_f32, corner_z_off),
                ("point_blank", -(fx as f32) * 0.5 + 0.2, 0.0_f32),
            ] {
                let mut w = new_open_arena(600 + bkind as u64);
                let bx = 128.0_f32;
                let bz = 128.0_f32;
                let bid = w.spawn_match_building(bkind, 1, 1, bx, bz, 1.0);
                // Place a bystander unit safely behind the building (outside splash) to prove
                // the shell NEVER passes through the building and keeps flying!
                let behind_u = w.spawn_match_unit(
                    UnitKind::Infantry,
                    1,
                    1,
                    bx + (fx as f32) * 0.5 + 4.5,
                    bz + z_off,
                    0.0,
                );
                let init_bldg_hp = w.buildings.hp[w.buildings.index_of(bid).unwrap()];
                let init_behind_hp = w.units.hp[w.units.index_of(behind_u).unwrap()];
                w.refresh_spatial_and_fow();

                let y = w.terrain.sample_height(bx, bz) + 0.8;
                w.projectiles.spawn_ordnance(ProjectileSpawn {
                    x: bx + start_dx,
                    y,
                    z: bz + z_off,
                    vx: 44.0,
                    vy: 0.4,
                    vz: 0.0,
                    kind: ProjectileKind::TankShell,
                    team: 0,
                    owner: 0,
                    source_id: 99999,
                    damage: 98.0,
                    splash_radius: crate::combat::TANK_SPLASH_RADIUS,
                    siege_mult: 1.45,
                    hits_air: false,
                    max_age_sec: 1.5,
                });

                let mut impacted = false;
                let mut max_proj_x = f32::NEG_INFINITY;
                for _ in 0..12 {
                    w.step();
                    for &px in w.projectiles.pos_x.iter().take(w.projectiles.len()) {
                        max_proj_x = max_proj_x.max(px);
                    }
                    if w.fx
                        .impacts
                        .iter()
                        .any(|imp| imp.kind == ProjectileKind::TankShell)
                    {
                        impacted = true;
                        assert_eq!(
                            w.projectiles.len(),
                            0,
                            "Tank shell hitting {bkind:?} ({label}) must immediately terminate on impact!"
                        );
                        break;
                    }
                }
                assert!(impacted, "Tank shell must detonate on {bkind:?} ({label})");
                assert!(
                    max_proj_x <= bx + (fx as f32) * 0.5 + 0.5,
                    "Tank shell must NEVER fly past {bkind:?} ({label}): max_proj_x={max_proj_x:.2}"
                );
                if !bkind.is_indestructible() {
                    let end_hp = w.buildings.hp[w.buildings.index_of(bid).unwrap()];
                    assert!(
                        end_hp < init_bldg_hp - 50.0,
                        "Tank shell must damage {bkind:?} ({label}): {init_bldg_hp} -> {end_hp}"
                    );
                }
                let behind_hp = w.units.hp[w.units.index_of(behind_u).unwrap()];
                assert!(
                    (behind_hp - init_behind_hp).abs() < 1e-3,
                    "Unit behind {bkind:?} ({label}) must NOT be hit by pass-through shell"
                );
            }
        }
    }

    #[test]
    fn wave28_06_red_team_buildings_always_pack_team_1_in_render_snapshot() {
        use crate::abi::{
            RenderSnapshotBuffer, BLDG_ENTITY_ID, BLDG_META_PACKED, BUILDING_STRIDE_WORDS,
            HDR_BUILDING_COUNT,
        };

        let mut w = new_open_arena(606);
        let b_bar = w.spawn_match_building(BuildingKind::Barracks, 1, 1, 130.0, 120.0, 1.0);
        let b_fac = w.spawn_match_building(BuildingKind::Factory, 1, 1, 140.0, 120.0, 0.35);
        let b_pad = w.spawn_match_building(BuildingKind::Helipad, 1, 1, 150.0, 120.0, 1.0);
        // Scout reveals all 3 Team 1 buildings to local Team 0
        let scout = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 140.0, 126.0, 0.0);
        w.local_player_id = 0;
        w.local_team_id = 0;
        w.refresh_spatial_and_fow();

        let mut snap = RenderSnapshotBuffer::new(128, 64, 32, 32);
        for phase in ["visible", "shroud"] {
            if phase == "shroud" {
                let si = w.units.index_of(scout).unwrap();
                w.units.pos_x[si] = 20.0;
                w.units.pos_z[si] = 230.0;
                w.refresh_spatial_and_fow();
            }
            snap.write_from_world(&w, 0.0);
            let count = snap.header[HDR_BUILDING_COUNT] as usize;
            for bid in [b_bar, b_fac, b_pad] {
                let mut found = false;
                for k in 0..count {
                    let base = k * BUILDING_STRIDE_WORDS;
                    if snap.buildings[base + BLDG_ENTITY_ID] == bid {
                        let meta = snap.buildings[base + BLDG_META_PACKED];
                        let team = ((meta >> 8) & 0xFF) as u8;
                        let owner = ((meta >> 16) & 0xFF) as u8;
                        assert_eq!(team, 1, "Team 1 building {bid} in {phase} must pack team=1");
                        assert_eq!(
                            owner, 1,
                            "Team 1 building {bid} in {phase} must pack owner=1"
                        );
                        found = true;
                    }
                }
                assert!(found, "Team 1 building {bid} missing in {phase} snapshot");
            }
        }
    }

    #[test]
    fn wave28_08_infantry_slow_passive_healing_ground_and_garrisoned() {
        let mut w = new_open_arena(608);
        let gnd_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
        let high_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 104.0, 128.0, 0.0);
        let gar_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 114.0, 128.0, 0.0);
        let civ_id = w.spawn_match_building(
            BuildingKind::CivilianSmall,
            crate::types::NEUTRAL_ID,
            crate::types::NEUTRAL_ID,
            116.0,
            128.0,
            1.0,
        );
        let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 90.0, 128.0, 0.0);
        w.apply_player_command(PlayerCommand::Garrison {
            player_id: 0,
            unit_ids: vec![gar_inf],
            building_id: civ_id,
            shift_queue: false,
        });
        for _ in 0..20 {
            w.step();
        }
        assert_ne!(
            w.units.flags[w.units.index_of(gar_inf).unwrap()] & UNIT_FLAG_GARRISONED,
            0
        );

        // Damage ground & garrisoned Infantry well below 65% cap (52.0 HP), keep `high_inf` at 70.0 (> 65%)
        {
            let gi = w.units.index_of(gnd_inf).unwrap();
            crate::combat::apply_unit_damage(&mut w.units, gi, 55.0); // 80 -> 25 HP
            let hi = w.units.index_of(high_inf).unwrap();
            crate::combat::apply_unit_damage(&mut w.units, hi, 10.0); // 80 -> 70 HP (>= 65%)
            let gai = w.units.index_of(gar_inf).unwrap();
            crate::combat::apply_unit_damage(&mut w.units, gai, 90.0); // 90 * 0.60 = 54 -> 26 HP
            let ti = w.units.index_of(tank).unwrap();
            crate::combat::apply_unit_damage(&mut w.units, ti, 100.0);
        }
        let gnd_after_dmg = w.units.hp[w.units.index_of(gnd_inf).unwrap()];
        let high_after_dmg = w.units.hp[w.units.index_of(high_inf).unwrap()];
        let gar_after_dmg = w.units.hp[w.units.index_of(gar_inf).unwrap()];
        let tank_after_dmg = w.units.hp[w.units.index_of(tank).unwrap()];
        let cap_hp = UnitKind::Infantry.max_hp() * INFANTRY_REGEN_MAX_HP_RATIO; // 52.0
        assert!(gnd_after_dmg < cap_hp - 10.0 && gar_after_dmg < cap_hp - 10.0);
        assert!(high_after_dmg > cap_hp + 10.0);

        // During the 10.0 s post-damage delay (190 ticks = 9.5 s), zero passive regen occurs
        for _ in 0..190 {
            w.step();
        }
        assert!(
            (w.units.hp[w.units.index_of(gnd_inf).unwrap()] - gnd_after_dmg).abs() < 1e-3,
            "No passive heal during 10.0 s post-damage delay"
        );
        assert!(
            (w.units.hp[w.units.index_of(gar_inf).unwrap()] - gar_after_dmg).abs() < 1e-3,
            "No passive heal for garrisoned infantry during 10.0 s delay"
        );

        // Step 110 more ticks (5.5 s -> 0.5 s remaining delay + 5.0 s regen @ 1.0 HP/s ~= +5.0 HP)
        for _ in 0..110 {
            w.step();
        }
        let gnd_healed = w.units.hp[w.units.index_of(gnd_inf).unwrap()] - gnd_after_dmg;
        let gar_healed = w.units.hp[w.units.index_of(gar_inf).unwrap()] - gar_after_dmg;
        let tank_healed = w.units.hp[w.units.index_of(tank).unwrap()] - tank_after_dmg;
        assert!(
            (gnd_healed - 5.0).abs() < 0.35,
            "Ground Infantry should slowly regen 1.0 HP/s after 10.0 s, gained {gnd_healed:.2}"
        );
        assert!(
            (gar_healed - 5.0).abs() < 0.35,
            "Garrisoned Infantry should slowly regen 1.0 HP/s after 10.0 s, gained {gar_healed:.2}"
        );
        assert!(
            tank_healed.abs() < 1e-3,
            "Tanks must NOT passively regenerate HP, gained {tank_healed:.2}"
        );

        // Step another 800 ticks (40 s): both Infantry cap strictly at 65% max HP (52.0),
        // while `high_inf` (at 70.0 HP >= 65%) is NEVER lowered!
        for _ in 0..800 {
            w.step();
        }
        let gnd_final = w.units.hp[w.units.index_of(gnd_inf).unwrap()];
        let gar_final = w.units.hp[w.units.index_of(gar_inf).unwrap()];
        let high_final = w.units.hp[w.units.index_of(high_inf).unwrap()];
        assert!(
            (gnd_final - cap_hp).abs() < 0.05,
            "Ground Infantry passive regen must cap at 65% max HP ({cap_hp:.1}), got {gnd_final:.2}"
        );
        assert!(
            (gar_final - cap_hp).abs() < 0.05,
            "Garrisoned Infantry passive regen must cap at 65% max HP ({cap_hp:.1}), got {gar_final:.2}"
        );
        assert!(
            (high_final - high_after_dmg).abs() < 1e-3,
            "Infantry already >= 65% HP ({high_after_dmg:.1}) must NEVER be lowered, got {high_final:.2}"
        );
    }

    #[test]
    fn wave28_10_infantry_cannot_shoot_while_fortifying_or_unfortifying() {
        use crate::types::UNIT_FLAG_FORTIFYING;

        let mut w = new_open_arena(610);
        let inf_rifle = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
        let enemy_inf =
            w.spawn_match_unit(UnitKind::Infantry, 1, 1, 110.0, 128.0, std::f32::consts::PI);
        let inf_baz = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 160.0, 0.0);
        let enemy_tank =
            w.spawn_match_unit(UnitKind::Tank, 1, 1, 108.0, 160.0, std::f32::consts::PI);
        // Disable enemy weapons so test infantry survive cleanly
        let ei_idx = w.units.index_of(enemy_inf).unwrap();
        let et_idx = w.units.index_of(enemy_tank).unwrap();
        w.units.weapon_cd[ei_idx] = 30.0;
        w.units.weapon_cd[et_idx] = 30.0;

        // 1. Order Fortify -> during dig-in (3.5 s = 70 ticks), BOTH rifle & bazooka MUST fire 0 shots!
        w.apply_player_command(PlayerCommand::Fortify {
            player_id: 0,
            unit_ids: vec![inf_rifle, inf_baz],
            enable: Some(true),
            shift_queue: false,
        });
        // Step 1 tick to enter UNIT_FLAG_FORTIFYING, then verify 0 shots during remaining transition
        let mut shots_while_fortifying = 0usize;
        for _ in 0..68 {
            w.step();
            let f_r = w.units.flags[w.units.index_of(inf_rifle).unwrap()];
            let f_b = w.units.flags[w.units.index_of(inf_baz).unwrap()];
            if (f_r & UNIT_FLAG_FORTIFYING) != 0 {
                shots_while_fortifying += w.fx.shots.iter().filter(|s| s.team == 0).count();
            }
            if (f_b & UNIT_FLAG_FORTIFYING) != 0 {
                shots_while_fortifying += w.fx.ballistics.iter().filter(|b| b.team == 0).count();
            }
        }
        assert_eq!(
            shots_while_fortifying, 0,
            "#10: Infantry must fire 0 rifle/bazooka shots while fortifying!"
        );

        // Complete dig-in -> now fortified Infantry CAN fire!
        let mut shots_when_fortified = 0usize;
        for _ in 0..25 {
            w.step();
            shots_when_fortified += w.fx.shots.iter().filter(|s| s.team == 0).count();
            shots_when_fortified += w.fx.ballistics.iter().filter(|b| b.team == 0).count();
        }
        assert!(
            shots_when_fortified >= 2,
            "Once fully fortified, Infantry must resume firing (got {shots_when_fortified})"
        );

        // 2. Order Unfortify -> during pack-up (2.0 s = 40 ticks), MUST fire 0 shots!
        let ei_idx2 = w.units.index_of(enemy_inf).unwrap();
        let et_idx2 = w.units.index_of(enemy_tank).unwrap();
        w.units.hp[ei_idx2] = 80.0;
        w.units.hp[et_idx2] = 550.0;
        w.apply_player_command(PlayerCommand::Fortify {
            player_id: 0,
            unit_ids: vec![inf_rifle, inf_baz],
            enable: Some(false),
            shift_queue: false,
        });
        let mut shots_while_unfortifying = 0usize;
        for _ in 0..38 {
            w.step();
            let f_r = w.units.flags[w.units.index_of(inf_rifle).unwrap()];
            let f_b = w.units.flags[w.units.index_of(inf_baz).unwrap()];
            if (f_r & UNIT_FLAG_FORTIFYING) != 0 {
                shots_while_unfortifying += w.fx.shots.iter().filter(|s| s.team == 0).count();
            }
            if (f_b & UNIT_FLAG_FORTIFYING) != 0 {
                shots_while_unfortifying += w.fx.ballistics.iter().filter(|b| b.team == 0).count();
            }
        }
        assert_eq!(
            shots_while_unfortifying, 0,
            "#10: Infantry must fire 0 rifle/bazooka shots while unfortifying!"
        );
    }

    #[test]
    fn wave28_11_tanks_faster_on_roads_and_bridges_at_1_28x() {
        assert!((TerrainCell::Road.speed_multiplier(UnitKind::Tank) - 1.28).abs() < 1e-4);
        assert!((TerrainCell::Bridge.speed_multiplier(UnitKind::Tank) - 1.28).abs() < 1e-4);
        assert!((TerrainCell::Open.speed_multiplier(UnitKind::Tank) - 1.0).abs() < 1e-4);

        // Measure Tank on Road vs Tank on pure Open ground in identical arenas (zero cross-lane flow pull)
        let mut w_road = new_open_arena(611);
        w_road.terrain.cells.fill(TerrainCell::Open as u8);
        for iz in 106..=114 {
            for ix in 50..=210 {
                w_road.terrain.set_cell(ix, iz, TerrainCell::Road, 1.0);
            }
        }
        w_road.flow_fields =
            crate::pathfind::FlowFieldCache::new(w_road.terrain.width, w_road.terrain.height);
        let t_road = w_road.spawn_match_unit(UnitKind::Tank, 0, 0, 70.0, 110.0, 0.0);
        w_road.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![t_road],
            x: 195.0,
            z: 110.0,
            shift_queue: false,
        });

        let mut w_open = new_open_arena(611);
        w_open.terrain.cells.fill(TerrainCell::Open as u8);
        w_open.flow_fields =
            crate::pathfind::FlowFieldCache::new(w_open.terrain.width, w_open.terrain.height);
        let t_open = w_open.spawn_match_unit(UnitKind::Tank, 0, 0, 70.0, 110.0, 0.0);
        w_open.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![t_open],
            x: 195.0,
            z: 110.0,
            shift_queue: false,
        });

        for _ in 0..80 {
            w_road.step();
            w_open.step();
        }
        let t_road_i = w_road.units.index_of(t_road).unwrap();
        let t_open_i = w_open.units.index_of(t_open).unwrap();
        let dist_road = w_road.units.pos_x[t_road_i] - 70.0;
        let dist_open = w_open.units.pos_x[t_open_i] - 70.0;
        let ratio = dist_road / dist_open.max(0.1);
        assert!(
            (ratio - 1.28).abs() < 0.02,
            "Tank on Road must cruise ~1.28x faster than off-road (road={dist_road:.2}, open={dist_open:.2}, ratio={ratio:.3})"
        );
    }

    #[test]
    fn wave28_12_roads_and_bridges_50_percent_wider_aligned_with_terrain_and_junctions() {
        let (grid2, _meta2, feat2) = crate::terrain::generate_procedural_map_with_features(
            42,
            256,
            256,
            2,
            MapBiome::TemperateTown,
        );
        // Main Highway widened 5.4 -> 8.1; bridges 9.4 -> 14.1, 7.8 -> 11.7
        assert!(feat2.roads.iter().any(|r| (r.width - 8.1).abs() < 1e-3));
        assert!(feat2.roads.iter().any(|r| (r.width - 6.6).abs() < 1e-3));
        assert!(feat2.roads.iter().any(|r| (r.width - 5.1).abs() < 1e-3));
        assert!(feat2.bridges.iter().any(|b| (b.width - 14.1).abs() < 1e-3));
        assert!(feat2.bridges.iter().any(|b| (b.width - 11.7).abs() < 1e-3));
        // Junction arms and radii scaled consistently with wider roads
        assert!(!feat2.junctions.is_empty());
        assert!(
            feat2
                .junctions
                .iter()
                .all(|j| j.radius >= 4.0 && j.arms.iter().all(|a| a.half_width >= 3.2)),
            "All paved road junctions must reflect 1.5x wider arm half-widths & radii"
        );
        // Rasterized central bridge deck is ~14 tiles wide across its lateral axis
        let b0 = &feat2.bridges[0];
        let mx = (b0.x0 + b0.x1) * 0.5;
        let mz = (b0.z0 + b0.z1) * 0.5;
        let vx = b0.x1 - b0.x0;
        let vz = b0.z1 - b0.z0;
        let vlen = (vx * vx + vz * vz).sqrt();
        let nx = -vz / vlen;
        let nz = vx / vlen;
        let mut deck_samples = 0usize;
        for step in -8..=8 {
            let sx = mx + nx * (step as f32);
            let sz = mz + nz * (step as f32);
            if grid2.cell_at_world(sx, sz) == TerrainCell::Bridge {
                deck_samples += 1;
            }
        }
        assert!(
            deck_samples >= 12,
            "Rasterized 1.5x central bridge should span >= 12 tiles laterally, got {deck_samples}"
        );

        // 4-team map also widened 1.5x
        let (_grid4, _meta4, feat4) = crate::terrain::generate_procedural_map_with_features(
            42,
            256,
            256,
            4,
            MapBiome::TemperateTown,
        );
        assert!(feat4.bridges.iter().any(|b| (b.width - 12.3).abs() < 1e-3));
        assert!(feat4.roads.iter().any(|r| (r.width - 7.5).abs() < 1e-3));
        assert!(feat4.roads.iter().any(|r| (r.width - 6.9).abs() < 1e-3));
    }

    #[test]
    fn wave28_14_tank_repair_hotkey_finds_nearest_free_factory_and_skips_full_hp() {
        let mut w = new_open_arena(614);
        w.players[0].credits = 2000.0;
        // 1 under-construction Factory (closest — MUST be skipped!), 2 completed friendly Factories, 1 enemy Factory
        let _fac_inc = w.spawn_match_building(BuildingKind::Factory, 0, 0, 108.0, 110.0, 0.4);
        let fac_near = w.spawn_match_building(BuildingKind::Factory, 0, 0, 118.0, 120.0, 1.0);
        let fac_far = w.spawn_match_building(BuildingKind::Factory, 0, 0, 132.0, 120.0, 1.0);
        let _fac_enemy = w.spawn_match_building(BuildingKind::Factory, 1, 1, 106.0, 136.0, 1.0);

        let t_dmg1 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 120.0, 0.0);
        let t_dmg2 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 126.0, 0.0);
        let t_full = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 114.0, 0.0);
        let d1_idx = w.units.index_of(t_dmg1).unwrap();
        let d2_idx = w.units.index_of(t_dmg2).unwrap();
        w.units.hp[d1_idx] = 200.0;
        w.units.hp[d2_idx] = 240.0;

        // Hotkey `R` (`target = 0`)
        w.order_repair_at_building(0, &[t_dmg1, t_dmg2, t_full], 0, false);

        // Full-HP Tank MUST be skipped!
        assert!(
            w.units.order_queue[w.units.index_of(t_full).unwrap()].is_empty(),
            "Full-HP Tank must be skipped when RepairAtBuilding target == 0"
        );
        // Damaged Tanks distribute cleanly across the 2 distinct completed friendly Factories!
        let o1 = w.units.order_queue[w.units.index_of(t_dmg1).unwrap()]
            .front()
            .copied();
        let o2 = w.units.order_queue[w.units.index_of(t_dmg2).unwrap()]
            .front()
            .copied();
        assert_eq!(
            o1,
            Some(UnitOrder::RepairAtBuilding {
                building_id: fac_near
            })
        );
        assert_eq!(
            o2,
            Some(UnitOrder::RepairAtBuilding {
                building_id: fac_far
            })
        );

        for _ in 0..300 {
            w.step();
        }
        assert!((w.units.hp[w.units.index_of(t_dmg1).unwrap()] - 550.0).abs() < 0.5);
        assert!((w.units.hp[w.units.index_of(t_dmg2).unwrap()] - 550.0).abs() < 0.5);
    }

    #[test]
    fn wave28_17_tanks_turn_in_place_when_stopped_for_target_formation_and_move() {
        use crate::types::wrap_angle;
        use std::f32::consts::FRAC_PI_2;

        // 1. Stopped Tank with flank enemy target keeps HULL fixed and rotates ONLY its turret!
        let mut w = new_open_arena(617);
        let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
        let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 100.0, 148.0, -FRAC_PI_2);
        // Disable both cannons so we measure pure hull/turret orientation cleanly
        let ti0 = w.units.index_of(tank).unwrap();
        let ei0 = w.units.index_of(enemy).unwrap();
        w.units.weapon_cd[ti0] = 20.0;
        w.units.weapon_cd[ei0] = 20.0;
        w.refresh_spatial_and_fow();

        // At 1.2 rad/s turret turn rate, 90° (1.571 rad) takes ~1.31s (~27 ticks)
        for _ in 0..30 {
            w.step();
        }
        let ti = w.units.index_of(tank).unwrap();
        let disp =
            ((w.units.pos_x[ti] - 100.0).powi(2) + (w.units.pos_z[ti] - 128.0).powi(2)).sqrt();
        let hull_drift = wrap_angle(w.units.hull_heading[ti] - 0.0).abs();
        let turret_err = wrap_angle(w.units.turret_heading[ti] - FRAC_PI_2).abs();
        assert!(
            disp < 0.05,
            "Stopped Tank engaging target should stay in place, moved {disp:.3}"
        );
        assert!(
            hull_drift < 1e-4,
            "Stopped Tank must NOT turn its hull in place when engaging enemies (drift={hull_drift:.4})"
        );
        assert!(
            turret_err < 0.08,
            "Stopped Tank must still rotate its turret toward flank target (err={turret_err:.3})"
        );

        // 2. Stopped Tank given 180° reversed Move order STILL pivots smoothly in place before driving!
        let mut w2 = new_open_arena(618);
        let tank2 = w2.spawn_match_unit(UnitKind::Tank, 0, 0, 120.0, 128.0, 0.0);
        w2.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![tank2],
            x: 80.0,
            z: 128.0,
            shift_queue: false,
        });
        // After 10 ticks (0.5s), hull turned ~1.2 rad in place with ~0 displacement!
        for _ in 0..10 {
            w2.step();
        }
        let ti2 = w2.units.index_of(tank2).unwrap();
        let disp2 =
            ((w2.units.pos_x[ti2] - 120.0).powi(2) + (w2.units.pos_z[ti2] - 128.0).powi(2)).sqrt();
        let turned = wrap_angle(w2.units.hull_heading[ti2]).abs();
        assert!(
            disp2 < 0.05,
            "180° stopped Tank must pivot in place before rolling out (disp={disp2:.3})"
        );
        assert!(
            turned > 1.0,
            "Tank hull must rotate smoothly in place (turned={turned:.3} rad)"
        );
        // After 40 more ticks it finishes pivoting toward (80, 128) and rolls West
        for _ in 0..40 {
            w2.step();
        }
        let ti2b = w2.units.index_of(tank2).unwrap();
        let goal_ang = (128.0 - w2.units.pos_z[ti2b]).atan2(80.0 - w2.units.pos_x[ti2b]);
        assert!(
            wrap_angle(w2.units.hull_heading[ti2b] - goal_ang).abs() < 0.45,
            "hull={:.3} goal_ang={:.3} pos=({:.2},{:.2})",
            w2.units.hull_heading[ti2b],
            goal_ang,
            w2.units.pos_x[ti2b],
            w2.units.pos_z[ti2b]
        );
        assert!(
            w2.units.pos_x[ti2b] < 115.0,
            "Tank should drive West after finishing in-place pivot, pos_x={:.2}",
            w2.units.pos_x[ti2b]
        );
    }

    #[test]
    fn wave28_18_tank_shells_very_ineffective_against_fortified_infantry() {
        let mut w = new_open_arena(619);
        let unfort = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 120.0, 120.0, 0.0);
        let fort = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 120.0, 140.0, 0.0);
        let fi = w.units.index_of(fort).unwrap();
        w.units.flags[fi] |= UNIT_FLAG_FORTIFIED;

        let ui = w.units.index_of(unfort).unwrap();
        crate::combat::apply_ordnance_unit_damage(
            &mut w.units,
            ui,
            98.0,
            ProjectileKind::TankShell,
            -1.0,
            0.0,
        );
        crate::combat::apply_ordnance_unit_damage(
            &mut w.units,
            fi,
            98.0,
            ProjectileKind::TankShell,
            -1.0,
            0.0,
        );
        let unfort_dmg = 80.0 - w.units.hp[ui];
        let fort_dmg = 80.0 - w.units.hp[fi];
        assert!(
            (unfort_dmg - 80.0).abs() < 1e-3,
            "Unfortified Infantry should still be 1-shot by a direct Tank shell"
        );
        assert!(
            fort_dmg > 7.0 && fort_dmg < 11.5,
            "#18: Fortified Infantry should take ~0.10x (~9.3) damage from a 98-dmg Tank shell, took {fort_dmg:.2}"
        );
        // Fortified Infantry survives 7 direct Tank shells in a row!
        for _ in 0..6 {
            crate::combat::apply_ordnance_unit_damage(
                &mut w.units,
                fi,
                98.0,
                ProjectileKind::TankShell,
                -1.0,
                0.0,
            );
        }
        assert!(
            w.units.hp[fi] > 10.0,
            "Fortified Infantry must survive >= 7 direct Tank shells, remaining hp={:.2}",
            w.units.hp[fi]
        );
    }

    #[test]
    fn wave28_19_directional_tank_armor_front_side_rear_all_ordnance() {
        use std::f32::consts::{FRAC_PI_2, PI};

        for (pkind, raw_dmg) in [
            (ProjectileKind::TankShell, 98.0_f32),
            (ProjectileKind::Bazooka, 68.0_f32),
            (ProjectileKind::HeliRocket, 90.0_f32),
        ] {
            let mut w = new_open_arena(620 + pkind as u64);
            // Projectile comes from WEST (`incoming_dx = -1.0, incoming_dz = 0.0`, angle = PI):
            // - Tank facing WEST (PI): Front hit (0°) -> 0.65x
            // - Tank facing NORTH (-PI/2): Side hit (90°) -> 1.15x
            // - Tank facing EAST (0.0): Rear hit (180°) -> 1.65x
            let t_front = w.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 110.0, PI);
            let t_side = w.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 128.0, -FRAC_PI_2);
            let t_rear = w.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 146.0, 0.0);

            let i_f = w.units.index_of(t_front).unwrap();
            let i_s = w.units.index_of(t_side).unwrap();
            let i_r = w.units.index_of(t_rear).unwrap();

            crate::combat::apply_ordnance_unit_damage(&mut w.units, i_f, raw_dmg, pkind, -1.0, 0.0);
            crate::combat::apply_ordnance_unit_damage(&mut w.units, i_s, raw_dmg, pkind, -1.0, 0.0);
            crate::combat::apply_ordnance_unit_damage(&mut w.units, i_r, raw_dmg, pkind, -1.0, 0.0);

            let d_front = 550.0 - w.units.hp[i_f];
            let d_side = 550.0 - w.units.hp[i_s];
            let d_rear = 550.0 - w.units.hp[i_r];

            assert!(
                (d_front - raw_dmg * 0.65).abs() < 0.05,
                "{pkind:?} front dmg mismatch: got {d_front:.2}, expected {:.2}",
                raw_dmg * 0.65
            );
            assert!(
                (d_side - raw_dmg * 1.15).abs() < 0.05,
                "{pkind:?} side dmg mismatch: got {d_side:.2}, expected {:.2}",
                raw_dmg * 1.15
            );
            assert!(
                (d_rear - raw_dmg * 1.65).abs() < 0.05,
                "{pkind:?} rear dmg mismatch: got {d_rear:.2}, expected {:.2}",
                raw_dmg * 1.65
            );
            assert!(d_front < d_side && d_side < d_rear);
        }
    }

    #[test]
    fn wave28_24_infantry_only_shoot_helicopters_with_bazookas_zero_rifle() {
        let mut w = new_open_arena(624);
        let heli = w.spawn_match_unit(
            UnitKind::Helicopter,
            1,
            1,
            128.0,
            128.0,
            std::f32::consts::PI,
        );
        // Disable enemy Helicopter weapons so we cleanly isolate Infantry AA fire
        let hi = w.units.index_of(heli).unwrap();
        w.units.weapon_cd[hi] = 30.0;
        w.units.secondary_cd[hi] = 30.0;

        // 4 fortified Infantry at 10 tiles from Helicopter
        for k in 0..4 {
            let z = 122.0 + (k as f32) * 4.0;
            let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, z, 0.0);
            let ui = w.units.index_of(uid).unwrap();
            w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
        }
        w.refresh_spatial_and_fow();

        let mut rifle_shots = 0usize;
        let mut bazooka_shots = 0usize;
        let mut heli_killed = false;
        for _ in 0..160 {
            w.step();
            rifle_shots +=
                w.fx.shots
                    .iter()
                    .filter(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
                    .count();
            bazooka_shots +=
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                    .count();
            if alive_count(&w, 1, UnitKind::Helicopter) == 0 {
                heli_killed = true;
                break;
            }
        }
        assert_eq!(
            rifle_shots, 0,
            "#24: Infantry must fire ZERO rifle shots at Helicopters"
        );
        assert!(
            bazooka_shots >= 4,
            "#24: Infantry must fire Bazookas at Helicopters"
        );
        assert!(
            heli_killed,
            "#24: Infantry Bazookas must reliably destroy Helicopters"
        );
    }

    #[test]
    fn fortified_only_bazooka_unfortified_ground_infantry_never_fire_bazookas() {
        // Unfortified ground Infantry must NEVER fire Bazookas at Tanks, Buildings, or Helicopters,
        // and must NEVER fire Rifles at Helicopters — while still firing Rifles at enemy Infantry!
        for target_kind in ["tank", "building", "helicopter"] {
            let mut w = new_open_arena(625);
            let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 128.0, 0.0);
            let target_id = match target_kind {
                "tank" => {
                    let tid = w.spawn_match_unit(
                        UnitKind::Tank,
                        1,
                        1,
                        126.0,
                        128.0,
                        std::f32::consts::PI,
                    );
                    let ti = w.units.index_of(tid).unwrap();
                    w.units.weapon_cd[ti] = 30.0;
                    tid
                }
                "building" => {
                    w.spawn_match_building(BuildingKind::Barracks, 1, 1, 126.0, 128.0, 1.0)
                }
                "helicopter" => {
                    let hid = w.spawn_match_unit(
                        UnitKind::Helicopter,
                        1,
                        1,
                        126.0,
                        128.0,
                        std::f32::consts::PI,
                    );
                    let hi = w.units.index_of(hid).unwrap();
                    w.units.weapon_cd[hi] = 30.0;
                    w.units.secondary_cd[hi] = 30.0;
                    hid
                }
                _ => unreachable!(),
            };
            w.refresh_spatial_and_fow();
            w.apply_player_command(PlayerCommand::AttackEntity {
                player_id: 0,
                unit_ids: vec![inf],
                target_id,
                shift_queue: false,
            });

            let mut baz_shots = 0usize;
            let mut rifle_shots = 0usize;
            for _ in 0..50 {
                w.step();
                baz_shots +=
                    w.fx.ballistics
                        .iter()
                        .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                        .count();
                rifle_shots +=
                    w.fx.shots
                        .iter()
                        .filter(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
                        .count();
            }
            assert_eq!(
                baz_shots, 0,
                "Unfortified ground Infantry must NEVER fire Bazookas at {target_kind} (fired {baz_shots})"
            );
            assert_eq!(
                rifle_shots, 0,
                "Unfortified ground Infantry must NOT fire rifles at {target_kind} (fired {rifle_shots})"
            );
        }

        // Unfortified Infantry STILL fire Rifles at enemy Infantry (even while moving)
        let mut w_rif = new_open_arena(626);
        let inf = w_rif.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
        let enemy_inf =
            w_rif.spawn_match_unit(UnitKind::Infantry, 1, 1, 108.0, 132.0, std::f32::consts::PI);
        let ei = w_rif.units.index_of(enemy_inf).unwrap();
        w_rif.units.weapon_cd[ei] = 30.0;
        w_rif.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![inf],
            x: 118.0,
            z: 128.0,
            shift_queue: false,
        });
        let mut rifle_while_moving = 0usize;
        for _ in 0..25 {
            w_rif.step();
            rifle_while_moving += w_rif
                .fx
                .shots
                .iter()
                .filter(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
                .count();
        }
        assert!(
            rifle_while_moving >= 2,
            "Unfortified Infantry must still fire Rifles while moving (got {rifle_while_moving})"
        );
    }

    #[test]
    fn fortified_and_garrisoned_infantry_fire_bazookas_immediately_without_sight_delay() {
        // 1. Fortified ground Infantry fire Bazookas on tick 1 (zero 0.70s sighting delay!)
        //    at Tanks, Helicopters, AND Buildings.
        for target_kind in ["tank", "helicopter", "building"] {
            let mut w = new_open_arena(627);
            let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 128.0, 0.0);
            let ui = w.units.index_of(inf).unwrap();
            w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
            match target_kind {
                "tank" => {
                    let tid = w.spawn_match_unit(
                        UnitKind::Tank,
                        1,
                        1,
                        127.0,
                        128.0,
                        std::f32::consts::PI,
                    );
                    let ti = w.units.index_of(tid).unwrap();
                    w.units.weapon_cd[ti] = 30.0;
                }
                "helicopter" => {
                    let hid = w.spawn_match_unit(
                        UnitKind::Helicopter,
                        1,
                        1,
                        127.0,
                        128.0,
                        std::f32::consts::PI,
                    );
                    let hi = w.units.index_of(hid).unwrap();
                    w.units.weapon_cd[hi] = 30.0;
                    w.units.secondary_cd[hi] = 30.0;
                }
                "building" => {
                    w.spawn_match_building(BuildingKind::Barracks, 1, 1, 127.0, 128.0, 1.0);
                }
                _ => unreachable!(),
            }
            w.refresh_spatial_and_fow();
            w.step(); // Single tick! No 0.70s (14-tick) sighting wait!

            let baz_tick1 =
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                    .count();
            let rifle_tick1 =
                w.fx.shots
                    .iter()
                    .filter(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
                    .count();
            assert_eq!(
                baz_tick1, 1,
                "Fortified Infantry must immediately fire Bazooka on tick 1 vs {target_kind} (got {baz_tick1})"
            );
            assert_eq!(
                rifle_tick1, 0,
                "Fortified Infantry must NOT fire Rifle vs {target_kind}"
            );
        }

        // 2. Garrisoned Infantry inside a Civilian Building also immediately fire Bazookas on tick 1!
        for target_kind in ["tank", "helicopter", "building"] {
            let mut w = new_open_arena(628);
            let civ_id = w.spawn_match_building(
                BuildingKind::CivilianSmall,
                NEUTRAL_ID,
                NEUTRAL_ID,
                118.0,
                128.0,
                1.0,
            );
            let cbi = w.buildings.index_of(civ_id).unwrap();
            let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 128.0, 0.0);
            let ui = w.units.index_of(inf).unwrap();
            w.units.flags[ui] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;
            w.units.garrison_building_id[ui] = civ_id;
            w.buildings.garrison_units[cbi].push(inf);
            w.buildings.garrison_count[cbi] = 1;

            match target_kind {
                "tank" => {
                    let tid = w.spawn_match_unit(
                        UnitKind::Tank,
                        1,
                        1,
                        127.0,
                        128.0,
                        std::f32::consts::PI,
                    );
                    let ti = w.units.index_of(tid).unwrap();
                    w.units.weapon_cd[ti] = 30.0;
                }
                "helicopter" => {
                    let hid = w.spawn_match_unit(
                        UnitKind::Helicopter,
                        1,
                        1,
                        127.0,
                        128.0,
                        std::f32::consts::PI,
                    );
                    let hi = w.units.index_of(hid).unwrap();
                    w.units.weapon_cd[hi] = 30.0;
                    w.units.secondary_cd[hi] = 30.0;
                }
                "building" => {
                    w.spawn_match_building(BuildingKind::Barracks, 1, 1, 127.0, 128.0, 1.0);
                }
                _ => unreachable!(),
            }
            w.refresh_spatial_and_fow();
            w.step();

            let baz_tick1 =
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                    .count();
            assert_eq!(
                baz_tick1, 1,
                "Garrisoned Infantry must immediately fire Bazooka on tick 1 vs {target_kind} (got {baz_tick1})"
            );
        }
    }

    #[test]
    fn unfortified_infantry_attack_entity_walks_into_bazooka_range_of_building_tank_and_helicopter()
    {
        // Test BOTH single Infantry and an 8-Infantry squad ordered AttackEntity on a distant
        // Building, Tank, and Helicopter (~36 tiles away): EVERY Infantry must walk all the way
        // inside Bazooka engagement range (<= 13.0 tiles), never stalling 20-30 tiles away!
        for target_kind in ["building", "tank", "helicopter"] {
            let mut w = new_open_arena(629);
            let mut squad = Vec::new();
            for k in 0..8 {
                let row = (k / 4) as f32;
                let col = (k % 4) as f32;
                let uid = w.spawn_match_unit(
                    UnitKind::Infantry,
                    0,
                    0,
                    88.0 - row * 2.0,
                    125.0 + col * 2.0,
                    0.0,
                );
                squad.push(uid);
            }

            let (tx, tz) = (126.0_f32, 128.0_f32);
            let target_id = match target_kind {
                "building" => w.spawn_match_building(BuildingKind::Factory, 1, 1, tx, tz, 1.0),
                "tank" => {
                    let tid =
                        w.spawn_match_unit(UnitKind::Tank, 1, 1, tx, tz, std::f32::consts::PI);
                    let ti = w.units.index_of(tid).unwrap();
                    w.units.weapon_cd[ti] = 60.0;
                    tid
                }
                "helicopter" => {
                    let hid = w.spawn_match_unit(
                        UnitKind::Helicopter,
                        1,
                        1,
                        tx,
                        tz,
                        std::f32::consts::PI,
                    );
                    let hi = w.units.index_of(hid).unwrap();
                    w.units.weapon_cd[hi] = 60.0;
                    w.units.secondary_cd[hi] = 60.0;
                    hid
                }
                _ => unreachable!(),
            };
            w.refresh_spatial_and_fow();

            w.apply_player_command(PlayerCommand::AttackEntity {
                player_id: 0,
                unit_ids: squad.clone(),
                target_id,
                shift_queue: false,
            });

            // 36 tiles / 4.2 tiles/s ≈ 8.6 s = 172 ticks; allow 260 ticks for full squad walk-in + 3.0s stationary wait + automatic Bazooka fire!
            let mut auto_bazookas = 0usize;
            for _ in 0..260 {
                w.step();
                auto_bazookas +=
                    w.fx.ballistics
                        .iter()
                        .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                        .count();
            }

            for (idx, &uid) in squad.iter().enumerate() {
                let ui = w.units.index_of(uid).expect("squad Infantry alive");
                let d =
                    ((w.units.pos_x[ui] - tx).powi(2) + (w.units.pos_z[ui] - tz).powi(2)).sqrt();
                assert!(
                    d <= 24.5,
                    "Infantry #{idx} ordered AttackEntity on distant {target_kind} must walk inside Bazooka range (<= 24.5, ended at {d:.2} tiles, pos=({:.1},{:.1}))",
                    w.units.pos_x[ui],
                    w.units.pos_z[ui]
                );
            }
            assert!(
                auto_bazookas >= 4,
                "Unfortified squad ordered AttackEntity on distant {target_kind} must stop cleanly, wait 3.0s, and automatically fire Bazookas (got {auto_bazookas})"
            );
        }
    }

    #[test]
    fn bazooka_range_28_and_unfortified_3s_wait_vs_fortified_0s() {
        use crate::combat::{HELI_ROCKET_RANGE, INF_BAZOOKA_RANGE, TANK_CANNON_RANGE};

        const {
            assert!(INF_BAZOOKA_RANGE > HELI_ROCKET_RANGE);
            assert!(INF_BAZOOKA_RANGE < TANK_CANNON_RANGE);
            assert!(INF_BAZOOKA_RANGE > UnitKind::Infantry.vision_radius());
        }
        assert!((INF_BAZOOKA_RANGE - 28.0).abs() < 1e-4);

        // 1. Unfortified ground Infantry at 25 tiles: 0 Bazookas during < 3.0s (first 58 ticks),
        //    then automatically fires Bazookas at >= 3.0s and hits the Tank at 25 tiles!
        let mut w = new_open_arena(701);
        let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
        let tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 125.0, 128.0, std::f32::consts::PI);
        let ti = w.units.index_of(tank).unwrap();
        w.units.weapon_cd[ti] = 99.0;
        let init_tank_hp = w.units.hp[ti];
        w.refresh_spatial_and_fow();

        let mut early_baz = 0usize;
        for _ in 0..58 {
            w.step();
            early_baz +=
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                    .count();
        }
        assert_eq!(
            early_baz, 0,
            "unfortified Infantry must wait 3.0s before firing Bazookas"
        );

        // Moving resets stationary_sec to 0.0
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![inf],
            x: 100.0,
            z: 126.0,
            shift_queue: false,
        });
        for _ in 0..4 {
            w.step();
        }
        let ui = w.units.index_of(inf).unwrap();
        assert!(
            w.units.stationary_sec[ui] < 0.25,
            "moving must reset stationary_sec, got {}",
            w.units.stationary_sec[ui]
        );

        // Stop and wait 3.0s + sustained Bazooka fire -> projectiles reach and damage Tank at 25 tiles!
        w.apply_player_command(PlayerCommand::Stop {
            player_id: 0,
            unit_ids: vec![inf],
        });
        let mut post_wait_baz = 0usize;
        for _ in 0..220 {
            w.step();
            post_wait_baz +=
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                    .count();
        }
        assert!(
            post_wait_baz >= 3,
            "unfortified Infantry must fire Bazookas after 3.0s stationary at 25 tiles (got {post_wait_baz})"
        );
        let ti = w.units.index_of(tank).unwrap();
        assert!(
            w.units.hp[ti] < init_tank_hp,
            "25-tile Bazooka projectile must reach and damage enemy Tank"
        );

        // 2. Fortified Infantry at 27.5 tiles (with friendly forward spotter) fires on tick 1
        //    and projectile max lifetime comfortably covers >= 34.0 tiles!
        let mut w2 = new_open_arena(702);
        let fort_inf = w2.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
        let fui = w2.units.index_of(fort_inf).unwrap();
        w2.units.flags[fui] |= UNIT_FLAG_FORTIFIED;
        // Forward spotter off to the side so 27.5-tile Tank (beyond 27.0 Inf sight) is visible
        let _spotter = w2.spawn_match_unit(UnitKind::Engineer, 0, 0, 120.0, 118.0, 0.0);
        let far_tank =
            w2.spawn_match_unit(UnitKind::Tank, 1, 1, 127.5, 128.0, std::f32::consts::PI);
        let fti = w2.units.index_of(far_tank).unwrap();
        w2.units.weapon_cd[fti] = 99.0;
        w2.refresh_spatial_and_fow();

        w2.step();
        assert_eq!(
            w2.projectiles.len(),
            1,
            "Fortified Infantry must fire Bazooka immediately on tick 1 at 27.5 tiles"
        );
        let speed = w2.projectiles.vel_x[0].hypot(w2.projectiles.vel_z[0]);
        let max_reach = speed * w2.projectiles.max_age_sec[0];
        assert!(
            max_reach >= 34.0,
            "Bazooka projectile max reach ({max_reach:.1}) must comfortably cover >= 34.0 tiles"
        );
    }

    #[test]
    fn formation_tank_turret_recenters_forward_on_arrival_while_regular_stopped_tank_holds_aim() {
        use crate::types::wrap_angle;

        let mut w = new_open_arena(703);
        let form_tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 120.0, 0.0);
        let idle_tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 140.0, 0.0);
        // Point both turrets 90° off-axis (South) with fresh combat timer
        for tid in [form_tank, idle_tank] {
            let ti = w.units.index_of(tid).unwrap();
            w.units.turret_heading[ti] = std::f32::consts::FRAC_PI_2;
            w.units.no_target_ticks[ti] = 0;
        }

        // Order `form_tank` to a short FormationMove facing North (-PI/2)
        let (cx, cz, facing_rad, spacing) =
            crate::formation::drag_line_to_formation_params(110.0, 120.0, 110.0, 116.0);
        w.apply_player_command(PlayerCommand::FormationMove {
            player_id: 0,
            unit_ids: vec![form_tank],
            center_x: cx,
            center_z: cz,
            facing_rad,
            spacing,
            shift_queue: false,
        });

        // Drive to slot (~40 ticks), reset turret off-axis right on arrival to simulate post-combat arrival
        for _ in 0..80 {
            w.step();
        }
        let fti = w.units.index_of(form_tank).unwrap();
        assert_eq!(
            w.units.formation_arrived[fti], 1,
            "Formation Tank should record arrival"
        );
        w.units.turret_heading[fti] =
            wrap_angle(w.units.hull_heading[fti] + std::f32::consts::FRAC_PI_2);
        w.units.no_target_ticks[fti] = 0;

        // Wait 4.0s (80 ticks: 60 ticks idle + 20 ticks smooth turret turn) while completely stopped
        for _ in 0..85 {
            w.step();
        }

        let fti = w.units.index_of(form_tank).unwrap();
        let iti = w.units.index_of(idle_tank).unwrap();
        let form_turret_err =
            wrap_angle(w.units.turret_heading[fti] - w.units.hull_heading[fti]).abs();
        let idle_turret_err =
            wrap_angle(w.units.turret_heading[iti] - w.units.hull_heading[iti]).abs();
        assert!(
            form_turret_err < 0.08,
            "Stopped FormationSlot Tank must smoothly recenter turret to hull/formation forward after 3.0s (err={form_turret_err:.3})"
        );
        assert!(
            idle_turret_err > 1.2,
            "Regular non-formation stopped Tank must keep holding its last combat turret aim (err={idle_turret_err:.3})"
        );
    }

    #[test]
    fn tank_shell_2x_speed_overhead_infantry_immunity_and_ff_garrisoned_civilian_tick11000() {
        use crate::combat::TANK_SHELL_SPEED;

        assert!((TANK_SHELL_SPEED - 88.0).abs() < 1e-4);

        // 1. Overhead Infantry immunity: friendly Infantry mid-flight does NOT block Tank LOF
        //    and does NOT take direct-hit damage; shell flies overhead and hits enemy Tank at 22 tiles!
        let mut w = new_open_arena(704);
        let shooter = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
        let mid_ally_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 110.0, 128.0, 0.0);
        let mid_enemy_inf =
            w.spawn_match_unit(UnitKind::Infantry, 1, 1, 114.0, 128.0, std::f32::consts::PI);
        let target_tank =
            w.spawn_match_unit(UnitKind::Tank, 1, 1, 122.0, 128.0, std::f32::consts::PI);
        for uid in [mid_ally_inf, mid_enemy_inf, target_tank] {
            let ui = w.units.index_of(uid).unwrap();
            w.units.weapon_cd[ui] = 99.0;
            w.units.secondary_cd[ui] = 99.0;
        }
        w.refresh_spatial_and_fow();
        w.apply_player_command(PlayerCommand::AttackEntity {
            player_id: 0,
            unit_ids: vec![shooter],
            target_id: target_tank,
            shift_queue: false,
        });

        w.step();
        let si = w.units.index_of(shooter).unwrap();
        assert_eq!(
            w.units.flags[si] & UNIT_FLAG_LOF_BLOCKED,
            0,
            "Friendly Infantry in mid-flight corridor must NOT block Tank firing"
        );
        assert_eq!(
            w.projectiles.len(),
            1,
            "Tank should fire immediately over overhead Infantry"
        );
        let proj_spd = w.projectiles.vel_x[0].hypot(w.projectiles.vel_z[0]);
        assert!(
            (proj_spd - 88.0).abs() < 0.5,
            "Tank shell speed must be 2x (88.0 tiles/s), got {proj_spd:.2}"
        );

        let init_target_hp = w.units.hp[w.units.index_of(target_tank).unwrap()];
        for _ in 0..10 {
            w.step();
        }
        assert_eq!(
            w.units.hp[w.units.index_of(mid_ally_inf).unwrap()],
            UnitKind::Infantry.max_hp(),
            "Overhead friendly Infantry must take 0 direct-hit damage from passing Tank shell"
        );
        assert_eq!(
            w.units.hp[w.units.index_of(mid_enemy_inf).unwrap()],
            UnitKind::Infantry.max_hp(),
            "Overhead enemy Infantry mid-flight must take 0 direct-hit damage from passing Tank shell"
        );
        assert!(
            w.units.hp[w.units.index_of(target_tank).unwrap()] < init_target_hp,
            "Tank shell passing over overhead Infantry must hit the enemy Tank beyond them"
        );

        // 2. Splash STILL damages enemy Infantry when Tank aims at them (ground impact detonation!)
        let mut ws = new_open_arena(705);
        let t_splash = ws.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
        let e_inf =
            ws.spawn_match_unit(UnitKind::Infantry, 1, 1, 118.0, 128.0, std::f32::consts::PI);
        let eii = ws.units.index_of(e_inf).unwrap();
        ws.units.weapon_cd[eii] = 99.0;
        ws.refresh_spatial_and_fow();
        let e_hp0 = ws.units.hp[ws.units.index_of(e_inf).unwrap()];
        for _ in 0..20 {
            ws.step();
        }
        let e_hp1 = ws.units.index_of(e_inf).map_or(0.0, |i| ws.units.hp[i]);
        assert!(
            e_hp1 < e_hp0,
            "Tank shell detonating at aimed ground impact point must splash-damage Infantry (before={e_hp0}, after={e_hp1})"
        );
        let _ = t_splash;

        // 3. Bug Report tick-11000 regression: Friendly-garrisoned neutral Civilian Building
        //    in direct firing corridor OR inside impact splash radius MUST hold fire & protect building!
        for case in ["corridor", "splash"] {
            let mut wf = new_open_arena(706);
            let tank = wf.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
            let (civ_x, enemy_x) = if case == "corridor" {
                (110.0_f32, 122.0_f32)
            } else {
                (118.0_f32, 120.5_f32)
            };
            let civ_id = wf.spawn_match_building(
                BuildingKind::CivilianSmall,
                NEUTRAL_ID,
                NEUTRAL_ID,
                civ_x,
                128.0,
                1.0,
            );
            let cbi = wf.buildings.index_of(civ_id).unwrap();
            let garr_inf = wf.spawn_match_unit(UnitKind::Infantry, 0, 0, civ_x, 128.0, 0.0);
            let gui = wf.units.index_of(garr_inf).unwrap();
            wf.units.flags[gui] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;
            wf.units.garrison_building_id[gui] = civ_id;
            wf.units.weapon_cd[gui] = 99.0;
            wf.units.secondary_cd[gui] = 99.0;
            wf.buildings.garrison_units[cbi].push(garr_inf);
            wf.buildings.garrison_count[cbi] = 1;

            let enemy =
                wf.spawn_match_unit(UnitKind::Tank, 1, 1, enemy_x, 128.0, std::f32::consts::PI);
            let ei = wf.units.index_of(enemy).unwrap();
            wf.units.weapon_cd[ei] = 99.0;
            wf.refresh_spatial_and_fow();
            let civ_hp0 = wf.buildings.hp[wf.buildings.index_of(civ_id).unwrap()];

            for _ in 0..40 {
                wf.step();
            }
            let ti = wf.units.index_of(tank).unwrap();
            assert_ne!(
                wf.units.flags[ti] & UNIT_FLAG_LOF_BLOCKED,
                0,
                "tick-11000 ({case}): Tank must set UNIT_FLAG_LOF_BLOCKED when friendly-garrisoned Civilian Building is in {case}"
            );
            assert_eq!(
                wf.buildings.hp[wf.buildings.index_of(civ_id).unwrap()],
                civ_hp0,
                "tick-11000 ({case}): Tank must deal 0 friendly-fire damage to friendly-garrisoned Civilian Building"
            );
            assert_eq!(wf.counters.friendly_fire_hits, 0);
        }
    }

    #[test]
    fn building_keepout_zones_6tile_same_team_and_4tile_forest() {
        let mut w = new_open_arena(707);
        // Barracks at (120, 120) occupies [118..122) x [118..122), footprint cells 118..=121
        assert!(w.can_place_building_for_team(120, 120, BuildingKind::Barracks, 0));

        // 1. Forest clearance: forest tile at ix=125 is Chebyshev distance 4 from cell 121 (gap=3 < 4) -> BLOCKED!
        w.terrain.set_cell(125, 120, TerrainCell::Forest, 1.0);
        assert!(
            !w.terrain.can_place_building_with_forest_clearance_at(
                BuildingKind::Barracks,
                120.0,
                120.0
            ),
            "Forest at Chebyshev distance 4 (gap=3) from footprint must block placement"
        );
        assert!(!w.can_place_building_for_team(120, 120, BuildingKind::Barracks, 0));

        // Move forest tile to ix=126 (Chebyshev distance 5 from cell 121 -> 4 open tiles gap) -> ALLOWED!
        w.terrain.set_cell(125, 120, TerrainCell::Open, 1.0);
        w.terrain.set_cell(126, 120, TerrainCell::Forest, 1.0);
        assert!(
            w.terrain.can_place_building_with_forest_clearance_at(
                BuildingKind::Barracks,
                120.0,
                120.0
            ),
            "Forest at Chebyshev distance 5 (4 full clear tiles edge-to-edge) must be allowed"
        );
        assert!(w.can_place_building_for_team(120, 120, BuildingKind::Barracks, 0));

        // 2. Same-team 6-tile edge-to-edge building keep-out:
        //    Place Team 0 Barracks (4x4, half=2.0) at (100, 120).
        w.spawn_match_building(BuildingKind::Barracks, 0, 0, 100.0, 120.0, 1.0);
        // Another Team 0 Barracks at (109, 120): gap = 9 - (2 + 2) = 5.0 < 6.0 -> BLOCKED!
        assert!(
            !w.can_place_building_for_team(109, 120, BuildingKind::Barracks, 0),
            "Same-team building with 5-tile edge gap (< 6) must be rejected"
        );
        // At (110, 120): gap = 10 - (2 + 2) = 6.0 >= 6.0 -> ALLOWED!
        assert!(
            w.can_place_building_for_team(110, 120, BuildingKind::Barracks, 0),
            "Same-team building with exact 6-tile edge gap must be allowed"
        );
        // Factory (5x5, half=2.5) at (110, 120): gap = 10 - (2 + 2.5) = 5.5 < 6.0 -> BLOCKED; at (111, 120): gap = 6.5 -> ALLOWED!
        assert!(!w.can_place_building_for_team(110, 120, BuildingKind::Factory, 0));
        assert!(w.can_place_building_for_team(111, 120, BuildingKind::Factory, 0));
        // Enemy Team 1 Barracks at (106, 120): gap = 2.0 (non-overlapping) -> ALLOWED!
        assert!(
            w.can_place_building_for_team(106, 120, BuildingKind::Barracks, 1),
            "Keep-out applies to same-team structures only; enemy non-overlapping placement stays allowed"
        );
    }

    #[test]
    fn bugreport_tick3419_engineer_zero_vibration_against_buildings() {
        // Exact tick-3419 geometry: Barracks at (35.5, 208.5) (occupying z=206..=210, x=33..=37),
        // Engineer at (35.91, 205.38) ordered Move to (32.5, 205.5) inside the same 8x8 flow bucket
        // (bucket (4,25), whose coarse center at x=36..38 previously caused 2-tick ping-pong vibration!).
        let mut w = new_open_arena(708);
        w.spawn_match_building(BuildingKind::Barracks, 0, 0, 35.5, 208.5, 1.0);
        let eng = w.spawn_match_unit(
            UnitKind::Engineer,
            0,
            0,
            35.91,
            205.384,
            std::f32::consts::PI,
        );
        w.refresh_spatial_and_fow();
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![eng],
            x: 32.5,
            z: 205.5,
            shift_queue: false,
        });

        let mut prev = (35.91_f32, 205.384_f32);
        let mut prev_dir = (0.0_f32, 0.0_f32);
        let mut flips = 0u32;
        for _ in 0..80 {
            w.step();
            let ui = w.units.index_of(eng).unwrap();
            let px = w.units.pos_x[ui];
            let pz = w.units.pos_z[ui];
            let dx = px - prev.0;
            let dz = pz - prev.1;
            let d = dx.hypot(dz);
            if d > 0.01 {
                if dx * prev_dir.0 + dz * prev_dir.1 < -0.001 {
                    flips += 1;
                }
                prev_dir = (dx / d, dz / d);
            }
            prev = (px, pz);
        }
        let ui = w.units.index_of(eng).unwrap();
        let goal_err = (w.units.pos_x[ui] - 32.5).hypot(w.units.pos_z[ui] - 205.5);
        assert_eq!(
            flips, 0,
            "tick-3419 regression: Engineer gliding past Barracks corner must have 0 vibration flips (got {flips})"
        );
        assert!(
            goal_err < 1.7,
            "tick-3419 regression: Engineer must reach destination smoothly (err={goal_err:.2})"
        );
    }

    #[test]
    fn bugreport_tick14595_tanks_formation_bypass_8_fortified_infantry_road_line() {
        // Exact tick-14595 geometry: diagonal 8-unit line of fortified friendly Infantry along a
        // SW-to-NE diagonal road, anchored against Forest at the SW end with an open NE end,
        // and 4 friendly Tanks ordered via FormationMove across to the NW side!
        let mut w = new_open_arena(709);
        // Diagonal road cells + Forest anchoring SW end
        for k in 0..24_i32 {
            let rx = 56 + k;
            let rz = 56 - k;
            for ox in -1..=3_i32 {
                let ix = (rx + ox).clamp(4, 250) as u32;
                let iz = rz.clamp(4, 250) as u32;
                w.terrain.set_cell(ix, iz, TerrainCell::Road, 1.0);
            }
        }
        for iz in 50..=58_u32 {
            for ix in 48..=58_u32 {
                w.terrain.set_cell(ix, iz, TerrainCell::Forest, 1.0);
            }
        }
        w.flow_fields = FlowFieldCache::new(w.terrain.width, w.terrain.height);

        // 8 fortified friendly Infantry from (57.77, 53.30) to (71.67, 38.85)
        let wall_coords = [
            (57.77_f32, 53.30_f32),
            (59.76, 51.23),
            (61.74, 49.17),
            (63.73, 47.11),
            (65.71, 45.04),
            (67.70, 42.98),
            (69.69, 40.92),
            (71.67, 38.85),
        ];
        for (wx, wz) in wall_coords {
            let uid = w.spawn_match_unit(
                UnitKind::Infantry,
                0,
                0,
                wx,
                wz,
                -std::f32::consts::FRAC_PI_2,
            );
            let ui = w.units.index_of(uid).unwrap();
            w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
        }

        // 4 friendly Tanks queued along the SE road face
        let tanks = vec![
            w.spawn_match_unit(UnitKind::Tank, 0, 0, 73.50, 40.63, -2.5),
            w.spawn_match_unit(UnitKind::Tank, 0, 0, 71.11, 43.05, -2.5),
            w.spawn_match_unit(UnitKind::Tank, 0, 0, 68.63, 45.38, -2.5),
            w.spawn_match_unit(UnitKind::Tank, 0, 0, 70.56, 49.62, -2.5),
        ];
        w.refresh_spatial_and_fow();

        let (cx, cz, facing_rad, spacing) =
            crate::formation::drag_line_to_formation_params(45.2, 37.4, 49.2, 37.4);
        w.apply_player_command(PlayerCommand::FormationMove {
            player_id: 0,
            unit_ids: tanks.clone(),
            center_x: cx,
            center_z: cz,
            facing_rad,
            spacing,
            shift_queue: false,
        });

        for _ in 0..340 {
            w.step();
        }

        for (k, &tid) in tanks.iter().enumerate() {
            let ui = w.units.index_of(tid).expect("Tank alive");
            let px = w.units.pos_x[ui];
            let pz = w.units.pos_z[ui];
            assert!(
                px < 56.0 && w.units.order_queue[ui].is_empty(),
                "tick-14595 regression: Tank #{k} must bypass 8-fortified-Infantry line around open NE flank and reach its FormationSlot (pos=({px:.2},{pz:.2}), ord={:?})",
                w.units.order_queue[ui].front()
            );
        }
    }

    #[test]
    fn bugreport_tick4683_pinched_engineers_escape_barracks_and_fortified_cluster() {
        // Exact tick-4683 geometry: Barracks at (38.5, 205.5) with Road running along its East
        // face, 11 fortified friendly Infantry sealing the East road, and two Engineers pinched
        // between the Barracks and the fortified cluster ordered SW past the Barracks.
        let mut w = new_open_arena(4683);
        for iz in 190..=220_u32 {
            for ix in 40..=49_u32 {
                w.terrain.set_cell(ix, iz, TerrainCell::Road, 1.0);
            }
        }
        w.spawn_match_building(BuildingKind::Barracks, 0, 0, 38.5, 205.5, 1.0);
        w.flow_fields = FlowFieldCache::new(w.terrain.width, w.terrain.height);

        let fort_coords = [
            (41.67_f32, 199.99_f32),
            (42.66, 198.73),
            (43.22, 200.19),
            (42.58, 201.62),
            (44.23, 201.57),
            (43.14, 203.08),
            (44.70, 203.06),
            (46.13, 202.44),
            (46.05, 203.99),
            (44.65, 204.68),
            (44.93, 206.53),
        ];
        for (fx, fz) in fort_coords {
            let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, fx, fz, -1.0);
            let ui = w.units.index_of(uid).unwrap();
            w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
        }

        let eng_a = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 39.88, 202.11, -2.76);
        let eng_b = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 42.11, 196.73, 0.39);
        w.refresh_spatial_and_fow();

        // Reproduce exact tick-4683 orders & stale wall-bypass state on Engineer A
        w.apply_player_command(PlayerCommand::BuildOrder {
            player_id: 0,
            engineer_id: eng_a,
            kind: BuildingKind::Factory,
            x: 32.5,
            z: 228.5,
            shift_queue: false,
        });
        let ia = w.units.index_of(eng_a).unwrap();
        w.units.wall_bypass_side[ia] = 1;
        w.units.wall_bypass_ticks[ia] = 8;

        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![eng_b],
            x: 33.88,
            z: 222.61,
            shift_queue: false,
        });

        let watch = [eng_a, eng_b];
        let mut prev_pos = [(39.88_f32, 202.11_f32), (42.11_f32, 196.73_f32)];
        let mut prev_dir: [Option<(f32, f32)>; 2] = [None, None];
        let mut flips = [0u32; 2];

        for _ in 0..200 {
            w.step();
            for (k, &uid) in watch.iter().enumerate() {
                let ui = w.units.index_of(uid).unwrap();
                let px = w.units.pos_x[ui];
                let pz = w.units.pos_z[ui];
                let dx = px - prev_pos[k].0;
                let dz = pz - prev_pos[k].1;
                let d = dx.hypot(dz);
                if d > 0.01 {
                    let nd = (dx / d, dz / d);
                    if let Some((pdx, pdz)) = prev_dir[k] {
                        if nd.0 * pdx + nd.1 * pdz < -0.35 {
                            flips[k] += 1;
                        }
                    }
                    prev_dir[k] = Some(nd);
                }
                prev_pos[k] = (px, pz);
            }
        }

        for (k, &uid) in watch.iter().enumerate() {
            let ui = w.units.index_of(uid).unwrap();
            let px = w.units.pos_x[ui];
            let pz = w.units.pos_z[ui];
            assert!(
                flips[k] <= 6,
                "tick-4683 regression: Engineer #{k} oscillated excessively (flips={}, pos=({px:.2},{pz:.2}))",
                flips[k]
            );
            assert!(
                pz > 215.0,
                "tick-4683 regression: Engineer #{k} failed to escape Barracks + fortified cluster pinch (pos=({px:.2},{pz:.2}))"
            );
        }
    }

    #[test]
    fn anti_vibration_completely_boxed_in_unit_settles_with_zero_jitter_and_resumes_when_unblocked()
    {
        // General multi-contact pinch: Engineer completely enclosed 360° by a Barracks to the South
        // and a closed ring of fortified friendly Infantry around W/N/E, ordered South across the box.
        let mut w = new_open_arena(4684);
        w.spawn_match_building(BuildingKind::Barracks, 0, 0, 100.0, 103.5, 1.0);
        w.flow_fields = FlowFieldCache::new(w.terrain.width, w.terrain.height);

        let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 100.0, 100.1, 1.5);
        // Airtight 8-unit fortified ring sealing W, NW, N, NE, E (including both Barracks corners
        // at z=101.5) around (100.0, 100.1) so 0 passable gaps exist until the North gate opens!
        let ring = [
            (98.4_f32, 101.2_f32),
            (98.3, 99.8),
            (98.8, 98.7),
            (99.7, 98.4),
            (100.6, 98.4),
            (101.4, 98.8),
            (101.7, 99.9),
            (101.6, 101.2),
        ];
        let mut gate_ids = Vec::new();
        for (idx, &(rx, rz)) in ring.iter().enumerate() {
            let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, rx, rz, 0.0);
            let ui = w.units.index_of(uid).unwrap();
            w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
            if (2..=5).contains(&idx) {
                gate_ids.push(uid);
            }
        }
        w.refresh_spatial_and_fow();

        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![eng],
            x: 100.0,
            z: 86.0,
            shift_queue: false,
        });

        // Allow up to 35 ticks for initial pinch detection & settling
        for _ in 0..35 {
            w.step();
        }
        let ui0 = w.units.index_of(eng).unwrap();
        let mut prev = (w.units.pos_x[ui0], w.units.pos_z[ui0]);
        let mut prev_dir: Option<(f32, f32)> = None;
        let mut reversals = 0u32;
        let mut settled_arc = 0.0_f32;
        let mut max_step = 0.0_f32;

        for _ in 0..100 {
            w.step();
            let ui = w.units.index_of(eng).unwrap();
            let px = w.units.pos_x[ui];
            let pz = w.units.pos_z[ui];
            let dx = px - prev.0;
            let dz = pz - prev.1;
            let d = dx.hypot(dz);
            settled_arc += d;
            max_step = max_step.max(d);
            if d > 0.005 {
                let nd = (dx / d, dz / d);
                if let Some((pdx, pdz)) = prev_dir {
                    if nd.0 * pdx + nd.1 * pdz < -0.35 {
                        reversals += 1;
                    }
                }
                prev_dir = Some(nd);
            }
            prev = (px, pz);
        }

        assert_eq!(
            reversals, 0,
            "Boxed-in Engineer must have 0 direction reversals once settled (reversals={reversals}, arc={settled_arc:.3})"
        );
        assert!(
            settled_arc < 0.10 && max_step < 0.02,
            "Boxed-in Engineer must settle with near-zero jitter (arc={settled_arc:.3}, max_step={max_step:.4})"
        );

        // Now open the North gate by removing the two North Infantry and confirm the Engineer wakes up
        for gid in gate_ids {
            if let Some(gi) = w.units.index_of(gid) {
                w.units.swap_remove(gi);
            }
        }
        w.refresh_spatial_and_fow();

        for _ in 0..140 {
            w.step();
        }
        let ui = w.units.index_of(eng).unwrap();
        let err = (w.units.pos_x[ui] - 100.0).hypot(w.units.pos_z[ui] - 86.0);
        assert!(
            err < 2.0,
            "Settled Engineer must wake up and reach goal once boxed-in gate opens (pos=({:.2},{:.2}), err={err:.2})",
            w.units.pos_x[ui],
            w.units.pos_z[ui]
        );
    }

    #[test]
    fn bugreport_tick16205_tank_forced_attack_hits_fortified_infantry_on_slope_and_gentle_rise() {
        // Case A: Exact tick-16205 slope — Red Tank at (216.08, 120.88, y=0.90) with explicit
        // AttackEntity order firing SW at Blue fortified Infantry at (209.34, 144.63, y=1.04).
        // Case B: Same engagement with a gentle +0.55 non-cliff convex ridge halfway between them.
        for (case_name, hump_height) in [
            ("tick16205_slope", 0.0_f32),
            ("gentle_convex_rise", 0.55_f32),
        ] {
            let mut w = new_open_arena(16205);
            let width = w.terrain.width;
            let height = w.terrain.height;
            for iz in 0..height {
                let slope_y = (0.90 + ((iz as f32) - 120.88) * (0.14 / 23.75)).clamp(0.70, 1.30);
                let hump = if hump_height > 0.0 {
                    let dz = (iz as f32) - 132.75;
                    hump_height * (-dz * dz / 18.0).exp()
                } else {
                    0.0
                };
                for ix in 0..width {
                    w.terrain
                        .set_cell(ix, iz, TerrainCell::Open, slope_y + hump);
                }
            }

            let inf_id = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 209.34, 144.63, -1.29);
            let inf_i = w.units.index_of(inf_id).unwrap();
            w.units.flags[inf_i] |= UNIT_FLAG_FORTIFIED;
            // Hold fire on Blue Infantry so it doesn't destroy the Red Tank before both shots land
            w.units.flags[inf_i] |= UNIT_FLAG_HOLD_FIRE;

            let tank_id = w.spawn_match_unit(UnitKind::Tank, 1, 1, 216.08, 120.88, 1.85);
            w.refresh_spatial_and_fow();

            w.apply_player_command(PlayerCommand::AttackEntity {
                player_id: 1,
                unit_ids: vec![tank_id],
                target_id: inf_id,
                shift_queue: false,
            });

            let mut closest_impact = f32::MAX;
            let mut shell_impacts = 0u32;
            for _ in 0..120 {
                w.step();
                for imp in &w.fx.impacts {
                    if imp.kind == ProjectileKind::TankShell && imp.team == 1 {
                        shell_impacts += 1;
                        let d = (imp.pos[0] - 209.34).hypot(imp.pos[2] - 144.63);
                        closest_impact = closest_impact.min(d);
                    }
                }
            }

            let inf_hp_after = w
                .units
                .index_of(inf_id)
                .map(|i| w.units.hp[i])
                .unwrap_or(0.0);
            assert!(
                shell_impacts >= 2,
                "{case_name}: Red Tank must fire at least 2 shells in 120 ticks (got {shell_impacts})"
            );
            assert!(
                closest_impact < 2.5,
                "{case_name}: Red Tank shell must land on Blue fortified Infantry instead of plowing into dirt halfway (closest_impact={closest_impact:.2})"
            );
            assert!(
                inf_hp_after < 76.0,
                "{case_name}: Blue fortified Infantry must take live splash damage from Tank shells (hp={inf_hp_after:.2})"
            );
        }
    }

    #[test]
    fn bugreport_tick33462_tank_paths_through_sparse_friendly_fortified_line() {
        // Exact tick-33462 geometry: sparse diagonal line of fortified friendly Infantry (~5.8-tile
        // spacing, plenty of room for a Tank to drive straight through!) + flanking friendly Tanks,
        // and Blue Tank #807 starting wedged with stale wall_bypass state ordered Move to (242.53, 32.38).
        let mut w = new_open_arena(33462);
        let fort_line = [
            (215.53_f32, 68.44_f32),
            (221.13, 66.91),
            (226.73, 65.38),
            (232.33, 63.85),
            (237.93, 62.32),
            (243.53, 60.79),
            (249.13, 59.25),
        ];
        for (fx, fz) in fort_line {
            let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, fx, fz, -1.9);
            let ui = w.units.index_of(uid).unwrap();
            w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
        }
        w.spawn_match_unit(UnitKind::Tank, 0, 0, 239.88, 69.06, -2.06);
        w.spawn_match_unit(UnitKind::Tank, 0, 0, 249.86, 63.50, -2.34);
        w.spawn_match_unit(UnitKind::Tank, 0, 0, 233.07, 70.33, -2.14);

        let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 240.31, 63.23, -2.88);
        w.refresh_spatial_and_fow();

        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![tank],
            x: 242.52513,
            z: 32.37571,
            shift_queue: false,
        });
        // Inject exact stale wall-bypass & stuck state captured at tick-33462
        let ti = w.units.index_of(tank).unwrap();
        w.units.wall_bypass_side[ti] = -1;
        w.units.wall_bypass_ticks[ti] = 32;
        w.units.stuck_ticks[ti] = 35;

        for _ in 0..220 {
            w.step();
        }

        let ti = w.units.index_of(tank).expect("Tank alive");
        let px = w.units.pos_x[ti];
        let pz = w.units.pos_z[ti];
        let err = (px - 242.52513).hypot(pz - 32.37571);
        assert!(
            err < 2.5 && w.units.order_queue[ti].is_empty(),
            "tick-33462 regression: Tank must smoothly clear sparse fortified Infantry line and reach (242.53, 32.38) (pos=({px:.2},{pz:.2}), err={err:.2}, ord={:?})",
            w.units.order_queue[ti].front()
        );
    }

    #[test]
    fn wave10_suppression_buildup_cover_decay_penalties_and_abi_flag() {
        use crate::abi::{
            RenderSnapshotBuffer, HDR_UNIT_COUNT, UNIT_ENTITY_ID, UNIT_FLAGS, UNIT_STRIDE_WORDS,
        };
        use crate::combat::{apply_suppression_pulse, execute_fire_actions, FireAction};

        // 1. Nearby enemy bullet miss suppresses open, fortified (50% less), and garrisoned (50% less) Infantry
        let mut w = new_open_arena(7101);
        let open_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 110.0, 128.0, 0.0);
        let fort_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 110.0, 130.0, 0.0);
        let gar_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 128.0, 0.0);
        let civ_id = w.spawn_match_building(
            BuildingKind::CivilianSmall,
            crate::types::NEUTRAL_ID,
            crate::types::NEUTRAL_ID,
            118.0,
            128.0,
            1.0,
        );
        let shooter =
            w.spawn_match_unit(UnitKind::Infantry, 1, 1, 124.0, 126.0, std::f32::consts::PI);
        let fort_idx = w.units.index_of(fort_inf).unwrap();
        w.units.flags[fort_idx] |= UNIT_FLAG_FORTIFIED;
        w.apply_player_command(PlayerCommand::Garrison {
            player_id: 0,
            unit_ids: vec![gar_inf],
            building_id: civ_id,
            shift_queue: false,
        });
        for _ in 0..10 {
            w.step();
        }
        w.refresh_spatial_and_fow();

        // Fire a sweeping enemy bullet that MISSES open_inf & fort_inf by ~1.5-2.0 tiles (zero damage!)
        let open_hp0 = w.units.hp[w.units.index_of(open_inf).unwrap()];
        let fort_hp0 = w.units.hp[w.units.index_of(fort_inf).unwrap()];
        let shooter_idx = w.units.index_of(shooter).unwrap();
        let miss_shot = FireAction::SweptRay {
            shooter_idx,
            origin: [124.0, 1.5, 126.0],
            end: [104.0, 1.5, 126.0],
            damage: 13.0,
            kind: ProjectileKind::RifleTracer,
            team: 1,
            owner: 1,
            hits_air: false,
        };
        execute_fire_actions(
            &[miss_shot],
            &mut w.units,
            &mut w.buildings,
            &mut w.projectiles,
            &w.terrain,
            &w.spatial,
            &mut w.fx,
            &mut w.counters,
        );

        let s_open = w.units.suppression[w.units.index_of(open_inf).unwrap()];
        let s_fort = w.units.suppression[w.units.index_of(fort_inf).unwrap()];
        let s_gar = w.units.suppression[w.units.index_of(gar_inf).unwrap()];
        assert_eq!(w.units.hp[w.units.index_of(open_inf).unwrap()], open_hp0);
        assert_eq!(w.units.hp[w.units.index_of(fort_inf).unwrap()], fort_hp0);
        assert!(
            s_open > 0.05,
            "Nearby enemy miss must suppress open Infantry (got {s_open:.3})"
        );
        assert!(s_fort > 0.01 && s_fort < s_open * 0.65, "Fortified Infantry must receive 50% less suppression (fort={s_fort:.3}, open={s_open:.3})");
        assert!(s_gar > 0.01, "Garrisoned Infantry must also receive reduced suppression from nearby enemy shots (gar={s_gar:.3})");

        // Exact 50% cover check at identical distance
        let mut wc = new_open_arena(7102);
        let u_open = wc.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
        let u_fort = wc.spawn_match_unit(UnitKind::Infantry, 0, 0, 105.0, 128.0, 0.0);
        let u_gar = wc.spawn_match_unit(UnitKind::Infantry, 0, 0, 110.0, 128.0, 0.0);
        let u_open_i = wc.units.index_of(u_open).unwrap();
        let u_fort_i = wc.units.index_of(u_fort).unwrap();
        let u_gar_i = wc.units.index_of(u_gar).unwrap();
        wc.units.flags[u_fort_i] |= UNIT_FLAG_FORTIFIED;
        wc.units.flags[u_gar_i] |= UNIT_FLAG_GARRISONED;
        apply_suppression_pulse(
            &mut wc.units,
            u_open_i,
            1,
            SUPPRESSION_TANK_SHELL_AMOUNT,
            1.0,
            SUPPRESSION_RADIUS,
        );
        apply_suppression_pulse(
            &mut wc.units,
            u_fort_i,
            1,
            SUPPRESSION_TANK_SHELL_AMOUNT,
            1.0,
            SUPPRESSION_RADIUS,
        );
        apply_suppression_pulse(
            &mut wc.units,
            u_gar_i,
            1,
            SUPPRESSION_TANK_SHELL_AMOUNT,
            1.0,
            SUPPRESSION_RADIUS,
        );
        let so = wc.units.suppression[wc.units.index_of(u_open).unwrap()];
        let sf = wc.units.suppression[wc.units.index_of(u_fort).unwrap()];
        let sg = wc.units.suppression[wc.units.index_of(u_gar).unwrap()];
        assert!(
            (sf - so * 0.5).abs() < 1e-5,
            "Fortified suppression must be exact 50% ({sf} vs {so})"
        );
        assert!(
            (sg - so * 0.5).abs() < 1e-5,
            "Garrisoned suppression must be exact 50% ({sg} vs {so})"
        );

        // 2. UNIT_FLAG_SUPPRESSED threshold (0.45), ABI exposure, hold (0.5s), and decay (4.5s)
        let u_flag_idx = wc.units.index_of(u_open).unwrap();
        wc.units.suppression[u_flag_idx] = 1.0;
        wc.units.suppression_hold_sec[u_flag_idx] = SUPPRESSION_HOLD_SEC;
        wc.units.flags[u_flag_idx] |= UNIT_FLAG_SUPPRESSED;
        wc.refresh_spatial_and_fow();
        let mut snap = RenderSnapshotBuffer::new(64, 32, 32, 64);
        snap.write_from_world(&wc, 0.0);
        let mut saw_suppressed_abi = false;
        for k in 0..(snap.header[HDR_UNIT_COUNT] as usize) {
            let base = k * UNIT_STRIDE_WORDS;
            if snap.units[base + UNIT_ENTITY_ID] == u_open {
                saw_suppressed_abi = (snap.units[base + UNIT_FLAGS] & UNIT_FLAG_SUPPRESSED) != 0;
            }
        }
        assert!(
            saw_suppressed_abi,
            "UNIT_FLAG_SUPPRESSED (0x0001_0000) must be published in RenderSnapshotBuffer"
        );

        // During 0.5s hold (10 ticks), suppression stays 1.0
        for _ in 0..10 {
            wc.step();
        }
        assert!(
            (wc.units.suppression[wc.units.index_of(u_open).unwrap()] - 1.0).abs() < 1e-4,
            "Suppression must hold for 0.5 s before decaying"
        );
        // After 3.0s more (60 ticks), suppression ~ 1.0 - 3.0/4.5 = 0.333 (< 0.45 -> flag cleared!)
        for _ in 0..60 {
            wc.step();
        }
        let ui_mid = wc.units.index_of(u_open).unwrap();
        assert!(wc.units.suppression[ui_mid] < SUPPRESSION_FLAG_THRESHOLD);
        assert_eq!(wc.units.flags[ui_mid] & UNIT_FLAG_SUPPRESSED, 0);
        // After 2.0s more (40 ticks), suppression reaches 0.0 cleanly
        for _ in 0..40 {
            wc.step();
        }
        assert_eq!(
            wc.units.suppression[wc.units.index_of(u_open).unwrap()],
            0.0
        );

        // 3. Movement speed penalty: suppressed Infantry & Engineers move ~20% slower; Tanks & Helicopters unaffected
        let mut wm = new_open_arena(7103);
        let inf_norm = wm.spawn_match_unit(UnitKind::Infantry, 0, 0, 80.0, 100.0, 0.0);
        let inf_supp = wm.spawn_match_unit(UnitKind::Infantry, 0, 0, 80.0, 116.0, 0.0);
        let eng_norm = wm.spawn_match_unit(UnitKind::Engineer, 0, 0, 80.0, 132.0, 0.0);
        let eng_supp = wm.spawn_match_unit(UnitKind::Engineer, 0, 0, 80.0, 148.0, 0.0);
        let tank_norm = wm.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 164.0, 0.0);
        let tank_supp = wm.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 180.0, 0.0);
        for &(uid, z) in &[
            (inf_norm, 100.0),
            (inf_supp, 116.0),
            (eng_norm, 132.0),
            (eng_supp, 148.0),
            (tank_norm, 164.0),
            (tank_supp, 180.0),
        ] {
            wm.apply_player_command(PlayerCommand::Move {
                player_id: 0,
                unit_ids: vec![uid],
                x: 150.0,
                z,
                shift_queue: false,
            });
        }
        for _ in 0..20 {
            for uid in [inf_supp, eng_supp, tank_supp] {
                let ui = wm.units.index_of(uid).unwrap();
                wm.units.suppression[ui] = 1.0;
                wm.units.suppression_hold_sec[ui] = 1.0;
            }
            wm.step();
        }
        let travel = |uid: u32, z0: f32| {
            let ui = wm.units.index_of(uid).unwrap();
            (wm.units.pos_x[ui] - 80.0).hypot(wm.units.pos_z[ui] - z0)
        };
        let d_inf_n = travel(inf_norm, 100.0);
        let d_inf_s = travel(inf_supp, 116.0);
        let d_eng_n = travel(eng_norm, 132.0);
        let d_eng_s = travel(eng_supp, 148.0);
        let d_tank_n = travel(tank_norm, 164.0);
        let d_tank_s = travel(tank_supp, 180.0);
        assert!(
            ((d_inf_s / d_inf_n) - 0.80).abs() < 0.04,
            "Suppressed Infantry speed ratio must be ~0.80, got {:.3}",
            d_inf_s / d_inf_n
        );
        assert!(
            ((d_eng_s / d_eng_n) - 0.80).abs() < 0.04,
            "Suppressed Engineer speed ratio must be ~0.80, got {:.3}",
            d_eng_s / d_eng_n
        );
        assert!(
            (d_tank_s - d_tank_n).abs() < 0.05,
            "Suppressed Tank speed must remain unchanged ({d_tank_s:.2} vs {d_tank_n:.2})"
        );
    }

    #[test]
    fn wave10_tank_4_shell_ready_rack_reload_and_idle_refill() {
        use crate::combat::{execute_fire_actions, FireAction};
        use crate::soa::ProjectileSpawn;

        let mut w = new_open_arena(7104);
        let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
        let ti = w.units.index_of(tank).unwrap();
        assert_eq!(w.units.ready_rack[ti], TANK_READY_RACK_MAX);

        let make_shell = |shooter_idx: usize| FireAction::SpawnOrdnance {
            shooter_idx,
            consume_rocket: false,
            spawn: ProjectileSpawn {
                x: 101.2,
                y: 1.5,
                z: 128.0,
                vx: 88.0,
                vy: 1.0,
                vz: 0.0,
                kind: ProjectileKind::TankShell,
                team: 0,
                owner: 0,
                source_id: tank,
                damage: 98.0,
                splash_radius: 2.0,
                siege_mult: 1.45,
                hits_air: false,
                max_age_sec: 0.5,
            },
        };

        // Shots 1..=4 drain ready rack 4 -> 3 -> 2 -> 1 -> 0 at normal 2.4 s reload
        for expected_rem in [3u8, 2, 1, 0] {
            let idx = w.units.index_of(tank).unwrap();
            w.units.weapon_cd[idx] = 0.0;
            execute_fire_actions(
                &[make_shell(idx)],
                &mut w.units,
                &mut w.buildings,
                &mut w.projectiles,
                &w.terrain,
                &w.spatial,
                &mut w.fx,
                &mut w.counters,
            );
            assert_eq!(w.units.ready_rack[idx], expected_rem);
            assert!(
                (w.units.weapon_cd[idx] - TANK_BASE_RELOAD_SEC).abs() < 1e-4,
                "Ready-rack shot must use 2.4 s reload, got {}",
                w.units.weapon_cd[idx]
            );
        }

        // Shot 5 with empty ready_rack == 0 uses 80% reload speed (2.4 / 0.80 = 3.0 s)
        let idx = w.units.index_of(tank).unwrap();
        w.units.weapon_cd[idx] = 0.0;
        execute_fire_actions(
            &[make_shell(idx)],
            &mut w.units,
            &mut w.buildings,
            &mut w.projectiles,
            &w.terrain,
            &w.spatial,
            &mut w.fx,
            &mut w.counters,
        );
        assert_eq!(w.units.ready_rack[idx], 0);
        assert!(
            (w.units.weapon_cd[idx] - 3.0).abs() < 1e-4,
            "Empty ready-rack shot must use 3.0 s reload (80% speed), got {}",
            w.units.weapon_cd[idx]
        );

        // Full suppression (s = 1.0) adds +25% Tank reload cooldown (3.0 * 1.25 = 3.75 s)
        w.units.weapon_cd[idx] = 0.0;
        w.units.suppression[idx] = 1.0;
        execute_fire_actions(
            &[make_shell(idx)],
            &mut w.units,
            &mut w.buildings,
            &mut w.projectiles,
            &w.terrain,
            &w.spatial,
            &mut w.fx,
            &mut w.counters,
        );
        assert!(
            (w.units.weapon_cd[idx] - 3.75).abs() < 1e-4,
            "Suppressed empty-rack Tank reload must be 3.75 s, got {}",
            w.units.weapon_cd[idx]
        );

        // Clear cooldown & suppression: idle Tank refills 1 shell every 3.5 s (70 ticks) up to 4
        w.units.weapon_cd[idx] = 0.0;
        w.units.suppression[idx] = 0.0;
        for _ in 0..69 {
            w.step();
        }
        assert_eq!(w.units.ready_rack[w.units.index_of(tank).unwrap()], 0);
        w.step(); // tick 70 = 3.5 s
        assert_eq!(w.units.ready_rack[w.units.index_of(tank).unwrap()], 1);
        for _ in 0..220 {
            w.step();
        }
        assert_eq!(
            w.units.ready_rack[w.units.index_of(tank).unwrap()],
            TANK_READY_RACK_MAX,
            "Idle Tank ready rack must refill smoothly up to max 4"
        );
    }

    #[test]
    fn wave10_disable_hold_fire_on_taking_damage() {
        let mut w = new_open_arena(7105);
        let inf_ray = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
        let inf_ord = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 104.0, 128.0, 0.0);
        w.set_hold_fire(0, &[inf_ray, inf_ord], Some(true));
        let i1 = w.units.index_of(inf_ray).unwrap();
        let i2 = w.units.index_of(inf_ord).unwrap();
        assert_ne!(w.units.flags[i1] & UNIT_FLAG_HOLD_FIRE, 0);
        assert_ne!(w.units.flags[i2] & UNIT_FLAG_HOLD_FIRE, 0);

        // 0 damage keeps Hold-Fire set
        crate::combat::apply_unit_damage(&mut w.units, i1, 0.0);
        assert_ne!(w.units.flags[i1] & UNIT_FLAG_HOLD_FIRE, 0);

        // Positive damage via apply_unit_damage clears Hold-Fire immediately
        crate::combat::apply_unit_damage(&mut w.units, i1, 5.0);
        assert_eq!(
            w.units.flags[i1] & UNIT_FLAG_HOLD_FIRE,
            0,
            "apply_unit_damage (> 0) must immediately clear UNIT_FLAG_HOLD_FIRE"
        );

        // Positive damage via apply_ordnance_unit_damage also clears Hold-Fire immediately
        crate::combat::apply_ordnance_unit_damage(
            &mut w.units,
            i2,
            10.0,
            ProjectileKind::Bazooka,
            1.0,
            0.0,
        );
        assert_eq!(
            w.units.flags[i2] & UNIT_FLAG_HOLD_FIRE,
            0,
            "apply_ordnance_unit_damage (> 0) must immediately clear UNIT_FLAG_HOLD_FIRE"
        );
    }

    #[test]
    fn wave10_four_map_sizes_symmetric_derricks_towns_forests_and_stepping() {
        use crate::abi::{RenderSnapshotBuffer, HDR_MAP_HEIGHT, HDR_MAP_WIDTH};

        let sizes = [
            (MAP_SIZE_SMALL, 2usize, "Small 192x192"),
            (MAP_SIZE_MEDIUM, 4usize, "Medium 256x256"),
            (MAP_SIZE_LARGE, 6usize, "Large 320x320"),
            (MAP_SIZE_HUGE, 8usize, "Huge 384x384"),
        ];

        for teams in [2u8, 4u8] {
            let mut prev_civs = 0usize;
            let mut prev_forests = 0usize;
            for (dim, expected_derricks, label) in sizes {
                for seed in [42u64, 1337u64] {
                    let (grid, meta, features) = generate_procedural_map_with_features(
                        seed,
                        dim,
                        dim,
                        teams,
                        MapBiome::TemperateTown,
                    );
                    assert_eq!(grid.width, dim);
                    assert_eq!(grid.height, dim);
                    assert_eq!(grid.heights.len(), (dim * dim) as usize);
                    assert_eq!(grid.cells.len(), (dim * dim) as usize);
                    assert_eq!(grid.river_sdf.len(), (dim * dim) as usize);

                    let derricks: Vec<_> = meta
                        .civilian_buildings
                        .iter()
                        .filter(|c| c.kind == BuildingKind::OilDerrick)
                        .collect();
                    assert_eq!(
                        derricks.len(),
                        expected_derricks,
                        "{label} ({teams}T, seed={seed}): expected exact {expected_derricks} Oil Derricks, got {}",
                        derricks.len()
                    );

                    // Verify every Oil Derrick sits on a dry flat pad clear of roads, bridges, and rivers
                    for d in &derricks {
                        assert!(
                            features.min_road_clearance(d.x, d.z) > 2.0,
                            "{label} ({teams}T): OilDerrick at ({:.1},{:.1}) too close to road",
                            d.x,
                            d.z
                        );
                        assert!(
                            !features.is_near_bridge(d.x, d.z, 2.0),
                            "{label} ({teams}T): OilDerrick at ({:.1},{:.1}) too close to bridge",
                            d.x,
                            d.z
                        );
                        assert!(
                            grid.sample_river_sdf(d.x, d.z) > 3.0,
                            "{label} ({teams}T): OilDerrick at ({:.1},{:.1}) too close to river",
                            d.x,
                            d.z
                        );
                        let mut min_y = f32::MAX;
                        let mut max_y = f32::MIN;
                        for oz in [-2.0_f32, 0.0, 2.0] {
                            for ox in [-2.0_f32, 0.0, 2.0] {
                                let y = grid.sample_height(d.x + ox, d.z + oz);
                                min_y = min_y.min(y);
                                max_y = max_y.max(y);
                            }
                        }
                        assert!(
                            max_y - min_y <= 0.08,
                            "{label} ({teams}T): OilDerrick pad at ({:.1},{:.1}) not flat ({min_y:.3}..{max_y:.3})",
                            d.x,
                            d.z
                        );
                    }

                    if seed == 42 {
                        let civ_count = meta
                            .civilian_buildings
                            .iter()
                            .filter(|c| c.kind.is_civilian())
                            .count();
                        let forest_tiles = grid
                            .cells
                            .iter()
                            .filter(|&&c| c == TerrainCell::Forest as u8)
                            .count();
                        assert!(
                            civ_count > prev_civs,
                            "{label} ({teams}T): civilian buildings must grow monotonically ({civ_count} <= {prev_civs})"
                        );
                        assert!(
                            forest_tiles > prev_forests,
                            "{label} ({teams}T): forest tiles must grow monotonically ({forest_tiles} <= {prev_forests})"
                        );
                        prev_civs = civ_count;
                        prev_forests = forest_tiles;

                        // Boot full World, order Move, step 15 ticks & publish snapshot with zero panics
                        let cfg = MatchConfig::symmetric_sized(seed, teams * 2, teams, dim, dim);
                        let mut world = World::new_match(cfg);
                        let eng0 = world.units.ids[0];
                        world.apply_player_command(PlayerCommand::Move {
                            player_id: 0,
                            unit_ids: vec![eng0],
                            x: dim as f32 * 0.5,
                            z: dim as f32 * 0.5,
                            shift_queue: false,
                        });
                        for _ in 0..15 {
                            world.step();
                        }
                        let mut snap = RenderSnapshotBuffer::new(256, 128, 128, 256);
                        snap.write_from_world(&world, 0.0);
                        assert_eq!(snap.header[HDR_MAP_WIDTH], dim);
                        assert_eq!(snap.header[HDR_MAP_HEIGHT], dim);
                    }
                }
            }
        }
    }

    #[test]
    fn engineer_repairs_garrisoned_civilian_building_up_to_two_thirds_and_stops_when_ungarrisoned()
    {
        use crate::types::{BLDG_FLAG_RUINED, UNIT_FLAG_GARRISONED, UNIT_FLAG_STEALTH};

        let mut w = new_open_arena(551);
        w.players[0].passive_income_per_sec = 0.0;
        w.players[0].credits = 500.0;

        // 1. Ungarrisoned CivilianSmall (900 max HP, 2/3 cap = 600.0) cannot be repaired
        let civ_s = w.spawn_match_building(
            BuildingKind::CivilianSmall,
            NEUTRAL_ID,
            NEUTRAL_ID,
            120.0,
            120.0,
            1.0,
        );
        let csi = w.buildings.index_of(civ_s).unwrap();
        w.buildings.hp[csi] = 300.0;

        let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 123.5, 120.0, std::f32::consts::PI);
        w.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 0,
            engineer_ids: vec![eng],
            building_id: civ_s,
            shift_queue: false,
        });
        for _ in 0..10 {
            w.step();
        }
        assert!(
            (w.buildings.hp[w.buildings.index_of(civ_s).unwrap()] - 300.0).abs() < 1e-3,
            "ungarrisoned CivilianSmall must NOT be repaired"
        );
        assert!(
            w.units.order_queue[w.units.index_of(eng).unwrap()].is_empty(),
            "order on ungarrisoned CivilianSmall should pop cleanly"
        );

        // 2. Garrison friendly Infantry inside CivilianSmall -> repairs at 35 HP/s strictly up to 2/3 (600.0 HP)
        let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
        let ii = w.units.index_of(inf).unwrap();
        let csi = w.buildings.index_of(civ_s).unwrap();
        w.buildings.garrison_units[csi].push(inf);
        w.buildings.garrison_count[csi] = 1;
        w.units.garrison_building_id[ii] = civ_s;
        w.units.flags[ii] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;

        w.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 0,
            engineer_ids: vec![eng],
            building_id: civ_s,
            shift_queue: false,
        });
        // Step 20 ticks (1.0s) -> expect +35.0 HP
        for _ in 0..20 {
            w.step();
        }
        let gained_1s = w.buildings.hp[w.buildings.index_of(civ_s).unwrap()] - 300.0;
        assert!(
            (gained_1s - 35.0).abs() < 0.5,
            "garrisoned CivilianSmall repair should run at 35 HP/s, got {gained_1s:.2}"
        );

        // Step 220 more ticks (11.0s) -> must reach and stop STRICTLY at 2/3 max_hp (600.0)
        for _ in 0..220 {
            w.step();
        }
        let cap_s = BuildingKind::CivilianSmall.max_hp() * ENGINEER_GARRISON_REPAIR_HP_CAP_RATIO;
        let final_hp_s = w.buildings.hp[w.buildings.index_of(civ_s).unwrap()];
        assert!(
            (final_hp_s - cap_s).abs() < 0.1,
            "garrisoned CivilianSmall repair must stop strictly at 2/3 max_hp ({cap_s:.1}), got {final_hp_s:.2}"
        );
        assert!(
            w.units.order_queue[w.units.index_of(eng).unwrap()].is_empty(),
            "Engineer should cleanly finish RepairOrAssist once 2/3 HP cap is reached"
        );

        // 3. Garrisoned CivilianLarge (1800 max HP, 2/3 cap = 1200.0) stops immediately when Infantry leave!
        let civ_l = w.spawn_match_building(
            BuildingKind::CivilianLarge,
            NEUTRAL_ID,
            NEUTRAL_ID,
            140.0,
            120.0,
            1.0,
        );
        let cli = w.buildings.index_of(civ_l).unwrap();
        w.buildings.hp[cli] = 700.0;
        let inf2 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 140.0, 120.0, 0.0);
        let ii2 = w.units.index_of(inf2).unwrap();
        w.buildings.garrison_units[cli].push(inf2);
        w.buildings.garrison_count[cli] = 1;
        w.units.garrison_building_id[ii2] = civ_l;
        w.units.flags[ii2] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;

        let eng2 = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 144.2, 120.0, std::f32::consts::PI);
        w.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 0,
            engineer_ids: vec![eng2],
            building_id: civ_l,
            shift_queue: false,
        });
        for _ in 0..20 {
            w.step();
        }
        let hp_mid = w.buildings.hp[w.buildings.index_of(civ_l).unwrap()];
        assert!(
            hp_mid > 730.0 && hp_mid < 740.0,
            "expected ~735 HP mid-repair, got {hp_mid:.2}"
        );

        // Eject garrisoned Infantry -> Engineer must immediately halt repair!
        w.apply_player_command(PlayerCommand::Ungarrison {
            player_id: 0,
            building_id: civ_l,
        });
        for _ in 0..20 {
            w.step();
        }
        let hp_after_eject = w.buildings.hp[w.buildings.index_of(civ_l).unwrap()];
        assert!(
            (hp_after_eject - hp_mid).abs() < 0.05,
            "repair must stop immediately when friendly infantry ungarrison (was {hp_mid:.2}, now {hp_after_eject:.2})"
        );
        assert!(
            w.units.order_queue[w.units.index_of(eng2).unwrap()].is_empty(),
            "Engineer order should pop cleanly after building is ungarrisoned"
        );

        // 4. Ruined Civilian Building cannot be repaired even if somehow marked occupied
        let cli = w.buildings.index_of(civ_l).unwrap();
        w.buildings.flags[cli] |= BLDG_FLAG_RUINED;
        let inf3 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 140.0, 120.0, 0.0);
        let ii3 = w.units.index_of(inf3).unwrap();
        w.buildings.garrison_units[cli].push(inf3);
        w.buildings.garrison_count[cli] = 1;
        w.units.garrison_building_id[ii3] = civ_l;
        w.units.flags[ii3] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;
        w.apply_player_command(PlayerCommand::RepairOrAssist {
            player_id: 0,
            engineer_ids: vec![eng2],
            building_id: civ_l,
            shift_queue: false,
        });
        for _ in 0..10 {
            w.step();
        }
        assert!(
            (w.buildings.hp[w.buildings.index_of(civ_l).unwrap()] - hp_after_eject).abs() < 0.05,
            "ruined Civilian Building must never be repaired"
        );
    }

    #[test]
    fn engineer_auto_repair_prioritizes_production_then_garrisoned_civilian_then_tank() {
        use crate::types::{UNIT_FLAG_GARRISONED, UNIT_FLAG_STEALTH};

        let mut w = new_open_arena(552);
        w.players[0].passive_income_per_sec = 0.0;
        w.players[0].credits = 1000.0;

        // Place damaged Barracks (only missing 20 HP so it finishes quickly), damaged garrisoned
        // CivilianSmall (missing 25 HP below 2/3 cap = 600), and damaged Tank (< 50% cap = 275).
        let rax = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 114.0, 120.0, 1.0);
        let ri = w.buildings.index_of(rax).unwrap();
        w.buildings.hp[ri] = BuildingKind::Barracks.max_hp() - 20.0;

        let civ = w.spawn_match_building(
            BuildingKind::CivilianSmall,
            NEUTRAL_ID,
            NEUTRAL_ID,
            126.0,
            120.0,
            1.0,
        );
        let ci = w.buildings.index_of(civ).unwrap();
        w.buildings.hp[ci] = 575.0; // cap is 600.0
        let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 126.0, 120.0, 0.0);
        let ii = w.units.index_of(inf).unwrap();
        w.buildings.garrison_units[ci].push(inf);
        w.buildings.garrison_count[ci] = 1;
        w.units.garrison_building_id[ii] = civ;
        w.units.flags[ii] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;

        let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 120.0, 127.0, 0.0);
        let ti = w.units.index_of(tank).unwrap();
        w.units.hp[ti] = 240.0; // cap is 275.0

        // Engineer starts closer to Tank & Civilian building than Barracks to prove strict priority!
        let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 121.0, 123.0, 0.0);
        w.apply_player_command(PlayerCommand::EngineerAutoMode {
            player_id: 0,
            engineer_ids: vec![eng],
            auto_repair: true,
            auto_reclaim: false,
            reclaim_center_x: 121.0,
            reclaim_center_z: 123.0,
            reclaim_radius: 16.0,
        });

        // Step 1 tick -> Engineer must pick Priority 1 (Barracks)!
        w.step();
        let ei = w.units.index_of(eng).unwrap();
        assert_eq!(
            w.units.order_queue[ei].front().copied(),
            Some(UnitOrder::RepairOrAssist { building_id: rax }),
            "Auto-Repair (Q) must prioritize damaged friendly production building first"
        );

        // Step until Barracks reaches full HP -> next target must be Priority 2 (garrisoned CivilianSmall)!
        let mut selected_civ = false;
        for _ in 0..160 {
            w.step();
            let ei = w.units.index_of(eng).unwrap();
            if w.units.order_queue[ei].front().copied()
                == Some(UnitOrder::RepairOrAssist { building_id: civ })
            {
                selected_civ = true;
                break;
            }
        }
        assert!(
            selected_civ,
            "Auto-Repair (Q) must select damaged friendly-garrisoned Civilian Building after production buildings"
        );

        // Step until CivilianSmall reaches 600.0 (2/3 cap) -> next target must be Priority 3 (Tank)!
        let mut selected_tank = false;
        for _ in 0..200 {
            w.step();
            let ei = w.units.index_of(eng).unwrap();
            if w.units.order_queue[ei].front().copied()
                == Some(UnitOrder::RepairUnit { unit_id: tank })
            {
                selected_tank = true;
                break;
            }
        }
        assert!(
            selected_tank,
            "Auto-Repair (Q) must move on to damaged friendly Tank (< 50% HP) after garrisoned Civilian Building reaches 2/3 HP"
        );
        let civ_hp = w.buildings.hp[w.buildings.index_of(civ).unwrap()];
        assert!(
            (civ_hp - 600.0).abs() < 0.2,
            "garrisoned CivilianSmall should stop cleanly at 600.0 (2/3 max_hp), got {civ_hp:.2}"
        );
    }

    #[test]
    fn all_town_civilian_buildings_strictly_inside_urban_plazas_across_all_sizes() {
        let sizes = [
            MAP_SIZE_SMALL,
            MAP_SIZE_MEDIUM,
            MAP_SIZE_LARGE,
            MAP_SIZE_HUGE,
        ];
        for dim in sizes {
            for teams in [2u8, 4u8] {
                for seed in [42u64, 367194u64, 99991u64] {
                    let (grid, meta, features) = generate_procedural_map_with_features(
                        seed,
                        dim,
                        dim,
                        teams,
                        MapBiome::TemperateTown,
                    );
                    let civs: Vec<_> = meta
                        .civilian_buildings
                        .iter()
                        .filter(|c| c.kind.is_civilian())
                        .collect();
                    assert!(
                        !civs.is_empty(),
                        "{dim}x{dim} ({teams}T, seed={seed}) must have civilian buildings"
                    );
                    for civ in civs {
                        let (fx, fz) = civ.kind.footprint();
                        let hx = (fx as f32) * 0.5;
                        let hz = (fz as f32) * 0.5;
                        let corners = [
                            (civ.x - hx, civ.z - hz),
                            (civ.x + hx, civ.z - hz),
                            (civ.x - hx, civ.z + hz),
                            (civ.x + hx, civ.z + hz),
                        ];
                        let enclosed = features
                            .plazas
                            .iter()
                            .any(|p| corners.iter().all(|&(cx, cz)| p.contains(cx, cz, -1.5)));
                        assert!(
                            enclosed,
                            "{dim}x{dim} ({teams}T, seed={seed}): {:?} at ({:.2}, {:.2}) fp=({fx},{fz}) is NOT strictly inside an UrbanPlaza with >=1.5 sidewalk margin",
                            civ.kind, civ.x, civ.z
                        );
                    }
                    // Verify no UrbanPlaza corners spill into open river water
                    for (pi, p) in features.plazas.iter().enumerate() {
                        let c = p.angle_rad.cos();
                        let s = p.angle_rad.sin();
                        for &(lx, lz) in &[
                            (-p.half_x, -p.half_z),
                            (p.half_x, -p.half_z),
                            (-p.half_x, p.half_z),
                            (p.half_x, p.half_z),
                        ] {
                            let wx = p.x + lx * c - lz * s;
                            let wz = p.z + lx * s + lz * c;
                            let sdf = grid.sample_river_sdf(wx, wz);
                            assert!(
                                sdf >= -0.25,
                                "{dim}x{dim} ({teams}T, seed={seed}): plaza #{pi} corner ({wx:.2},{wz:.2}) spills into river (sdf={sdf:.2})"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn tank_shell_hits_fortified_infantry_on_north_bridge_edge_tick_8968_regression() {
        use crate::types::{UNIT_FLAG_ALIVE, UNIT_FLAG_FORTIFIED};

        // Reproduce exact tick-8968 map (seed=367194, 192x192, 2 teams) and exact unit positions:
        // Blue Tank #32 at (80.253, 116.059) firing NE at Red fortified Infantry #51 at (86.601, 95.976)
        // tucked against the north bridge railing (0.39 tiles from river drop-off).
        let cfg = MatchConfig::symmetric_sized(367194, 2, 2, MAP_SIZE_SMALL, MAP_SIZE_SMALL);
        let mut w = World::new_match(cfg);

        // Clear starting units so only our exact regression actors interact
        for ui in 0..w.units.len() {
            w.units.flags[ui] &= !UNIT_FLAG_ALIVE;
        }
        w.step();

        let tank_x = 80.253_f32;
        let tank_z = 116.059_f32;
        let inf_x = 86.601_f32;
        let inf_z = 95.976_f32;
        let aim = (inf_z - tank_z).atan2(inf_x - tank_x);

        let tank_id = w.spawn_match_unit(UnitKind::Tank, 0, 0, tank_x, tank_z, aim);
        let ti = w.units.index_of(tank_id).unwrap();
        w.units.turret_heading[ti] = aim;
        w.units.hp[ti] = 550.0;

        // Non-firing spotter giving Blue vision across the central bridge (matches tick-8968 FoW)
        let spotter_id = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 82.0, 108.0, aim);
        let si = w.units.index_of(spotter_id).unwrap();
        w.units.flags[si] |= UNIT_FLAG_HOLD_FIRE;

        let inf_id = w.spawn_match_unit(
            UnitKind::Infantry,
            1,
            1,
            inf_x,
            inf_z,
            aim + std::f32::consts::PI,
        );
        let ii = w.units.index_of(inf_id).unwrap();
        w.units.flags[ii] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
        w.units.hp[ii] = 80.0;

        // Explicitly verify Infantry sits right on the flat bridge deck (y = 1.0)
        assert!(
            (w.terrain.sample_height(inf_x, inf_z) - BRIDGE_DECK_HEIGHT).abs() < 1e-3,
            "target infantry must sit on flat bridge deck"
        );

        let mut shells_fired = 0u32;
        let mut impacts_total = 0u32;
        let mut impacts_near_inf = 0u32;
        let mut impacts_overshot_river = 0u32;
        for _ in 0..200 {
            w.step();
            let fx = std::mem::take(&mut w.fx);
            for s in &fx.ballistics {
                if s.kind == ProjectileKind::TankShell {
                    shells_fired += 1;
                }
            }
            for imp in &fx.impacts {
                if imp.kind == ProjectileKind::TankShell {
                    impacts_total += 1;
                    let d = ((imp.pos[0] - inf_x).powi(2) + (imp.pos[2] - inf_z).powi(2)).sqrt();
                    if d <= 2.5 {
                        impacts_near_inf += 1;
                    } else if d > 6.0 {
                        impacts_overshot_river += 1;
                    }
                }
            }
        }

        let final_inf_hp = w
            .units
            .index_of(inf_id)
            .map(|idx| w.units.hp[idx])
            .unwrap_or(0.0);

        assert!(
            shells_fired >= 4 && impacts_total >= 4,
            "Blue Tank should fire and land at least 4 shells in 200 ticks (fired={shells_fired}, landed={impacts_total})"
        );
        assert_eq!(
            impacts_overshot_river, 0,
            "ZERO Tank shells may tunnel through the bridge deck into the river (got {impacts_overshot_river})"
        );
        assert_eq!(
            impacts_near_inf, impacts_total,
            "every landed Tank shell ({impacts_total}) should detonate on the bridge deck near the fortified infantry, got {impacts_near_inf}"
        );
        assert!(
            final_inf_hp < 60.0,
            "Red fortified infantry on bridge must take reliable damage from Blue Tank (hp still {final_inf_hp:.1}/80.0)"
        );
    }

    #[test]
    #[ignore = "measures wall-clock time; run with `cargo test --workspace -- --ignored --test-threads=1`"]
    fn bugreport_tick101985_dense_32p_384x384_cluster_tick_budget() {
        use std::time::Instant;

        // Realistic 32-player 384x384 late-game dense-cluster battle (~550 units, 120 densely
        // packed red fortified infantry in a 25x25 area under heavy blue armor/infantry/heli fire,
        // plus active flow-field orders across all 32 players and periodic building destruction).
        let cfg = MatchConfig::symmetric_sized(382429, 32, 2, 384, 384);
        let mut w = World::new_match(cfg);

        // Spawn 120 tightly packed Red fortified Infantry in a 25x25 battlefront zone
        let (cx, cz) = w
            .terrain
            .find_nearest_passable(UnitKind::Infantry, 220.0, 192.0, 32);
        let mut red_blob = Vec::with_capacity(120);
        for k in 0..120usize {
            let rx = (cx + ((k % 12) as f32 - 5.5) * 1.9).clamp(6.0, 378.0);
            let rz = (cz + ((k / 12) as f32 - 5.0) * 1.9).clamp(6.0, 378.0);
            let (px, pz) = w
                .terrain
                .find_nearest_passable(UnitKind::Infantry, rx, rz, 6);
            let owner = (1 + (k % 15) * 2) as u8; // Team 1 players
            let uid =
                w.spawn_match_unit(UnitKind::Infantry, 1, owner, px, pz, std::f32::consts::PI);
            if let Some(ui) = w.units.index_of(uid) {
                w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
            }
            red_blob.push(uid);
        }

        // Spawn 24 Blue Tanks, 40 Blue Infantry, 6 Blue Helicopters assaulting the red blob
        for k in 0..24usize {
            let rx = (cx - 26.0 - (k / 6) as f32 * 4.0).clamp(6.0, 378.0);
            let rz = (cz + ((k % 6) as f32 - 2.5) * 4.5).clamp(6.0, 378.0);
            let (px, pz) = w.terrain.find_nearest_passable(UnitKind::Tank, rx, rz, 10);
            let owner = ((k % 16) * 2) as u8;
            let uid = w.spawn_match_unit(UnitKind::Tank, 0, owner, px, pz, 0.0);
            w.apply_player_command(PlayerCommand::Move {
                player_id: owner,
                unit_ids: vec![uid],
                x: (cx - 10.0).clamp(6.0, 378.0),
                z: rz,
                shift_queue: false,
            });
        }
        for k in 0..40usize {
            let rx = (cx - 15.0 - (k / 10) as f32 * 2.2).clamp(6.0, 378.0);
            let rz = (cz + ((k % 10) as f32 - 4.5) * 2.2).clamp(6.0, 378.0);
            let (px, pz) = w
                .terrain
                .find_nearest_passable(UnitKind::Infantry, rx, rz, 8);
            let owner = ((k % 16) * 2) as u8;
            let uid = w.spawn_match_unit(UnitKind::Infantry, 0, owner, px, pz, 0.0);
            if k % 2 == 0 {
                if let Some(ui) = w.units.index_of(uid) {
                    w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
                }
            }
        }
        for k in 0..6usize {
            let rx = (cx - 18.0).clamp(6.0, 378.0);
            let rz = (cz + (k as f32 - 2.5) * 5.0).clamp(6.0, 378.0);
            let owner = ((k % 16) * 2) as u8;
            w.spawn_match_unit(UnitKind::Helicopter, 0, owner, rx, rz, 0.0);
        }

        // Spawn ~330 more active units across both teams moving to distinct map buckets (total ~552 units)
        for k in 0..330usize {
            let team = (k & 1) as u8;
            let owner = (((k / 2) % 16) * 2 + (team as usize)) as u8;
            let base_x = if team == 0 {
                60.0 + ((k * 17) % 120) as f32
            } else {
                240.0 + ((k * 17) % 110) as f32
            };
            let base_z = 36.0 + ((k * 29) % 312) as f32;
            let kind = if k % 5 == 0 {
                UnitKind::Tank
            } else {
                UnitKind::Infantry
            };
            let (px, pz) = w.terrain.find_nearest_passable(kind, base_x, base_z, 10);
            let uid = w.spawn_match_unit(kind, team, owner, px, pz, 0.0);
            let gx = (60.0 + ((k * 43) % 260) as f32).clamp(10.0, 374.0);
            let gz = (40.0 + ((k * 61) % 300) as f32).clamp(10.0, 374.0);
            w.apply_player_command(PlayerCommand::Move {
                player_id: owner,
                unit_ids: vec![uid],
                x: gx,
                z: gz,
                shift_queue: false,
            });
        }
        // Spawn a couple sacrificial buildings to trigger obstacle_version invalidations mid-battle
        let mut temp_bldgs = Vec::new();
        for k in 0..3usize {
            let (bx, bz) =
                w.terrain
                    .find_nearest_passable(UnitKind::Tank, 100.0 + k as f32 * 24.0, 100.0, 16);
            temp_bldgs.push(w.spawn_match_building(BuildingKind::Barracks, 0, 0, bx, bz, 1.0));
        }

        w.refresh_spatial_and_fow();
        // Warmup 5 ticks
        for _ in 0..5 {
            w.step();
        }

        let mut tick_ms_samples = Vec::with_capacity(60);
        for t in 0..60usize {
            // Destroy one building at tick 20 and tick 40 to measure obstacle-invalidation spike too!
            if t == 20 {
                if let Some(bi) = w.buildings.index_of(temp_bldgs[0]) {
                    w.buildings.hp[bi] = 0.0;
                }
            } else if t == 40 {
                if let Some(bi) = w.buildings.index_of(temp_bldgs[1]) {
                    w.buildings.hp[bi] = 0.0;
                }
            }
            let t0 = Instant::now();
            w.step();
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            tick_ms_samples.push(ms);
        }

        let mut sorted = tick_ms_samples.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let avg_ms = sorted.iter().sum::<f64>() / sorted.len() as f64;
        let p50_ms = sorted[sorted.len() / 2];
        let p95_ms = sorted[(sorted.len() * 95) / 100];
        let max_ms = *sorted.last().unwrap();
        eprintln!(
            "[PERF tick-101985 32p 384x384 units={}] avg={avg_ms:.2}ms p50={p50_ms:.2}ms p95={p95_ms:.2}ms max={max_ms:.2}ms",
            w.units.len()
        );
        assert!(
            avg_ms < 25.0,
            "32p 384x384 dense-cluster avg tick {avg_ms:.2}ms exceeded 25ms target (p95={p95_ms:.2}ms, max={max_ms:.2}ms)"
        );
    }

    #[test]
    fn balance_production_hp_halved_tank_turret_1_2_and_geometric_building_repair() {
        // 1. Production building HP -50% ONLY; civilian & oil derrick UNCHANGED
        assert!((BuildingKind::Barracks.max_hp() - 2000.0).abs() < 1e-3);
        assert!((BuildingKind::Factory.max_hp() - 3000.0).abs() < 1e-3);
        assert!((BuildingKind::Helipad.max_hp() - 2500.0).abs() < 1e-3);
        assert!((BuildingKind::CivilianSmall.max_hp() - 900.0).abs() < 1e-3);
        assert!((BuildingKind::CivilianLarge.max_hp() - 1800.0).abs() < 1e-3);
        assert!((BuildingKind::OilDerrick.max_hp() - 10_000.0).abs() < 1e-3);

        // 2. Tank turret traversal speed = 1.2 rad/s (~2.62s = ~53 ticks for 180°)
        assert!((UnitKind::Tank.turret_turn_rate() - 1.2).abs() < 1e-4);
        let mut wt = new_open_arena(501);
        let tank = wt.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
        let _enemy = wt.spawn_match_unit(UnitKind::Tank, 1, 1, 80.0, 128.0, 0.0);
        let ti = wt.units.index_of(tank).unwrap();
        wt.units.weapon_cd[ti] = 99.0;
        wt.refresh_spatial_and_fow();
        // After 20 ticks (1.0s), turret should have rotated ~1.2 rad (far short of PI)
        for _ in 0..20 {
            wt.step();
        }
        let ti = wt.units.index_of(tank).unwrap();
        assert!(
            (wt.units.turret_heading[ti].abs() - 1.2).abs() < 0.15,
            "Tank turret after 1.0s should rotate ~1.2 rad, got {:.3}",
            wt.units.turret_heading[ti].abs()
        );
        // After 40 more ticks (3.0s total > 2.62s), turret should finish 180° traversal
        for _ in 0..40 {
            wt.step();
        }
        let ti = wt.units.index_of(tank).unwrap();
        assert!(
            crate::types::wrap_angle(wt.units.turret_heading[ti] - std::f32::consts::PI).abs()
                < 0.05,
            "Tank turret after 3.0s should complete 180° turn (got {:.3})",
            wt.units.turret_heading[ti]
        );

        // 3. Geometric diminishing returns on building repair: 1.0, 1.5, 1.75, 1.875
        assert!((engineer_building_repair_mult(0) - 0.0).abs() < 1e-5);
        assert!((engineer_building_repair_mult(1) - 1.0).abs() < 1e-5);
        assert!((engineer_building_repair_mult(2) - 1.5).abs() < 1e-5);
        assert!((engineer_building_repair_mult(3) - 1.75).abs() < 1e-5);
        assert!((engineer_building_repair_mult(4) - 1.875).abs() < 1e-5);

        // Verify live 1, 2, 3, 4 Engineer rates on both Factory AND friendly-garrisoned CivilianLarge
        for (is_civ, bkind, start_hp) in [
            (false, BuildingKind::Factory, 1000.0_f32),
            (true, BuildingKind::CivilianLarge, 400.0_f32),
        ] {
            for n_eng in 1..=4usize {
                let mut w = new_open_arena(502 + n_eng as u64);
                w.players[0].credits = 5000.0;
                let (bteam, bowner) = if is_civ {
                    (NEUTRAL_ID, NEUTRAL_ID)
                } else {
                    (0, 0)
                };
                let bid = w.spawn_match_building(bkind, bteam, bowner, 120.0, 120.0, 1.0);
                let bi = w.buildings.index_of(bid).unwrap();
                w.buildings.hp[bi] = start_hp;
                if is_civ {
                    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
                    let ii = w.units.index_of(inf).unwrap();
                    w.units.flags[ii] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;
                    w.units.garrison_building_id[ii] = bid;
                    w.buildings.garrison_units[bi].push(inf);
                    w.buildings.garrison_count[bi] = 1;
                }
                let offsets = [(4.2_f32, 0.0_f32), (-4.2, 0.0), (0.0, 4.2), (0.0, -4.2)];
                let mut engs = Vec::new();
                for &(ox, oz) in offsets.iter().take(n_eng) {
                    engs.push(w.spawn_match_unit(
                        UnitKind::Engineer,
                        0,
                        0,
                        120.0 + ox,
                        120.0 + oz,
                        0.0,
                    ));
                }
                w.apply_player_command(PlayerCommand::RepairOrAssist {
                    player_id: 0,
                    engineer_ids: engs,
                    building_id: bid,
                    shift_queue: false,
                });
                for _ in 0..20 {
                    w.step();
                }
                let gained = w.buildings.hp[w.buildings.index_of(bid).unwrap()] - start_hp;
                let expected =
                    ENGINEER_BUILDING_REPAIR_HP_PER_SEC * engineer_building_repair_mult(n_eng);
                assert!(
                    (gained - expected).abs() < 1.2,
                    "bkind={bkind:?} n={n_eng}: expected {expected:.2} HP/s, got {gained:.2}"
                );
            }
        }
    }

    #[test]
    fn artillery_call_validation_fow_flare_scatter_damage_suppression_and_checkpoint() {
        use crate::abi::{
            FX_END_X, FX_END_Y, FX_END_Z, FX_EVENT_STRIDE_WORDS, FX_META_PACKED, FX_POS_X,
            FX_POS_Z, FX_SCALE_OR_AGE, HUD_FX_EVENT_COUNT, HUD_SMOKE_CLOUD_COUNT,
            HUD_SMOKE_COOLDOWN_SEC,
        };

        let mut w = new_open_arena(9001);
        w.players[0].credits = 950.0;
        w.players[1].credits = 5000.0;
        // Put a Team 0 scout at (100, 128) -> (100, 128) is Visible, (200, 200) is Unexplored
        w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
        w.refresh_spatial_and_fow();

        // 1. Rejects insufficient credits (< $1,000)
        assert!(!w.call_artillery(0, 100.0, 128.0));
        w.players[0].credits = 4500.0;

        // 2. Strictly rejects Unexplored (FoW == 0)
        assert_eq!(w.fow.state_at(0, 200.0, 200.0), FowState::Unexplored);
        assert!(!w.call_artillery(0, 200.0, 200.0));
        assert!((w.players[0].credits - 4500.0).abs() < 1e-3);

        // 3. Call on Visible target (112, 128) -> succeeds, deducts $1,000, sets 60s cooldown, emits flare
        assert_eq!(w.fow.state_at(0, 112.0, 128.0), FowState::Visible);
        // Place entrenched enemy Infantry, enemy Factory, and far Infantry in suppression zone
        let enemy_fort =
            w.spawn_match_unit(UnitKind::Infantry, 1, 1, 112.0, 128.0, std::f32::consts::PI);
        let efi = w.units.index_of(enemy_fort).unwrap();
        w.units.flags[efi] |= UNIT_FLAG_FORTIFIED;
        let enemy_far =
            w.spawn_match_unit(UnitKind::Infantry, 1, 1, 119.0, 128.0, std::f32::consts::PI);
        let enemy_fac = w.spawn_match_building(BuildingKind::Factory, 1, 1, 112.0, 134.0, 1.0);
        w.refresh_spatial_and_fow();

        let call_tick = w.tick;
        assert!(w.call_artillery(0, 112.0, 128.0));
        assert!((w.players[0].credits - 3500.0).abs() < 1e-3);
        assert!((w.players[0].artillery_cooldown_sec - ARTILLERY_COOLDOWN_SEC).abs() < 1e-3);
        // Rejects second call while on cooldown
        assert!(!w.call_artillery(0, 112.0, 128.0));

        // Check ABI v2 PlayerHudBuffer words 16..19 & FX_KIND_ARTILLERY_FLARE visibility for BOTH teams!
        let mut snap = RenderSnapshotBuffer::new(256, 64, 64, 128);
        w.local_player_id = 0;
        w.local_team_id = 0;
        snap.write_from_world(&w, 1.0);
        assert_eq!(snap.hud.len(), PLAYER_HUD_WORDS);
        assert_eq!(PLAYER_HUD_WORDS, 20);
        assert!((f32::from_bits(snap.hud[HUD_ARTILLERY_COOLDOWN_SEC]) - 60.0).abs() < 1e-3);
        assert_eq!(snap.hud[HUD_ARTILLERY_COST], 1000);
        assert!((f32::from_bits(snap.hud[HUD_SMOKE_COOLDOWN_SEC]) - 0.0).abs() < 1e-6);
        assert_eq!(snap.hud[HUD_SMOKE_CLOUD_COUNT], 0);
        assert!(snap.hud[HUD_FX_EVENT_COUNT] >= 1);
        let meta = snap.fx_events[FX_META_PACKED];
        assert_eq!((meta & 0xFF) as u8, FX_KIND_ARTILLERY_FLARE);
        assert_eq!(((meta >> 8) & 0xFF) as u8, 0); // sub_kind = 0 (Artillery)
        assert_eq!(((meta >> 16) & 0xFF) as u8, 0); // team 0
        assert_eq!(((meta >> 24) & 0xFF) as u8, 0); // player 0
        assert!((f32::from_bits(snap.fx_events[FX_POS_X]) - 112.0).abs() < 1e-3);
        assert!((f32::from_bits(snap.fx_events[FX_POS_Z]) - 128.0).abs() < 1e-3);
        assert!(
            (f32::from_bits(snap.fx_events[FX_END_X]) - ARTILLERY_VISIBLE_SCATTER_RADIUS).abs()
                < 1e-3
        );
        assert!((f32::from_bits(snap.fx_events[FX_END_Y]) - ARTILLERY_WARNING_SEC).abs() < 1e-3);
        assert!((f32::from_bits(snap.fx_events[FX_END_Z]) - 1.0).abs() < 1e-3);
        assert!(
            (f32::from_bits(snap.fx_events[FX_SCALE_OR_AGE]) - ARTILLERY_WARNING_SEC).abs() < 1e-3
        );

        // Team 1 also has live vision at (112, 128) -> MUST see the warning flare too!
        w.local_player_id = 1;
        w.local_team_id = 1;
        snap.write_from_world(&w, 1.0);
        assert!(
            (0..snap.hud[HUD_FX_EVENT_COUNT] as usize).any(|k| {
                (snap.fx_events[k * FX_EVENT_STRIDE_WORDS + FX_META_PACKED] & 0xFF) as u8
                    == FX_KIND_ARTILLERY_FLARE
            }),
            "Enemy team with live vision MUST see FX_KIND_ARTILLERY_FLARE"
        );
        w.local_player_id = 0;
        w.local_team_id = 0;

        // 4. Checkpoint roundtrip mid-warning preserves pending_artillery & cooldown bit-for-bit!
        for _ in 0..40 {
            w.step();
        }
        let cp = w.to_checkpoint_bytes().expect("serialize checkpoint");
        let mut w2 = World::from_checkpoint_bytes(&cp).expect("restore checkpoint");
        assert_eq!(w2.pending_artillery.len(), 1);
        assert!(
            (w2.players[0].artillery_cooldown_sec - w.players[0].artillery_cooldown_sec).abs()
                < 1e-5
        );

        // Step remaining warning + full 6-shell barrage and verify exact 15.0s (300-tick) first impact!
        let mut impact_ticks: Vec<u32> = Vec::new();
        let mut first_spawn_tick: Option<u32> = None;
        let mut max_dist_from_target = 0.0_f32;
        let mut saw_supp = false;
        let mut prev_proj_n = 0usize;
        for _ in 0..340 {
            w2.step();
            if w2.projectiles.len() > prev_proj_n {
                for pi in 0..w2.projectiles.len() {
                    if w2.projectiles.kind[pi] == ProjectileKind::ArtilleryShell as u8 {
                        if first_spawn_tick.is_none() {
                            first_spawn_tick = Some(w2.tick);
                        }
                        assert!(w2.projectiles.pos_y[pi] <= 70.0);
                    }
                }
            }
            prev_proj_n = w2.projectiles.len();
            if let Some(ei) = w2.units.index_of(enemy_far) {
                if w2.units.suppression[ei] > 0.1 {
                    saw_supp = true;
                }
            }
            for imp in &w2.fx.impacts {
                if imp.kind == ProjectileKind::ArtilleryShell {
                    impact_ticks.push(w2.tick);
                    assert!((imp.radius - ARTILLERY_SPLASH_RADIUS).abs() < 1e-3);
                    let d = (imp.pos[0] - 112.0).hypot(imp.pos[2] - 128.0);
                    max_dist_from_target = max_dist_from_target.max(d);
                }
            }
        }
        assert_eq!(ARTILLERY_SHELL_COUNT, 6);
        assert_eq!(
            impact_ticks.len(),
            ARTILLERY_SHELL_COUNT as usize,
            "All 6 Artillery shells must land and emit ImpactExplosion"
        );
        assert_eq!(
            first_spawn_tick,
            Some(call_tick + 286),
            "1st Artillery shell must spawn right after 285-tick (14.25s) pre-spawn wait"
        );
        assert_eq!(
            impact_ticks[0],
            call_tick + 300,
            "1st Artillery shell must impact at EXACT 15.0s (300 ticks after call)"
        );
        for pair in impact_ticks.windows(2) {
            assert_eq!(
                pair[1] - pair[0],
                ARTILLERY_SHELL_INTERVAL_TICKS as u32,
                "Consecutive Artillery impacts must be spaced by 10 ticks (0.5s)"
            );
        }
        assert!(
            max_dist_from_target <= ARTILLERY_VISIBLE_SCATTER_RADIUS + 2.25 + 0.05,
            "Visible artillery shells must stay within bias(2.25)+scatter(11.25), max={max_dist_from_target:.2}"
        );
        assert!(
            saw_supp,
            "Artillery shells must inflict heavy suppression across 8-tile radius"
        );
        let fac_hp = w2
            .buildings
            .index_of(enemy_fac)
            .map_or(0.0, |bi| w2.buildings.hp[bi]);
        let fort_damaged_or_dead = w2
            .units
            .index_of(enemy_fort)
            .is_none_or(|ui| w2.units.hp[ui] < UnitKind::Infantry.max_hp());
        assert!(
            fac_hp < BuildingKind::Factory.max_hp() || fort_damaged_or_dead,
            "Visible artillery barrage must damage targets in impact zone (fac_hp={fac_hp:.1})"
        );

        // 5. Shroud target: move scout away so tile becomes Shroud (1), verify +50% wide scatter & enemy hidden flare!
        let mut ws = new_open_arena(9002);
        ws.players[0].credits = 5000.0;
        let scout = ws.spawn_match_unit(UnitKind::Infantry, 0, 0, 150.0, 150.0, 0.0);
        ws.refresh_spatial_and_fow();
        assert_eq!(ws.fow.state_at(0, 150.0, 150.0), FowState::Visible);
        // Relocate scout far away so (150, 150) drops to Shroud (1)
        let si = ws.units.index_of(scout).unwrap();
        ws.units.pos_x[si] = 40.0;
        ws.units.pos_z[si] = 40.0;
        ws.refresh_spatial_and_fow();
        assert_eq!(ws.fow.state_at(0, 150.0, 150.0), FowState::Shroud);
        assert_eq!(ws.fow.state_at(1, 150.0, 150.0), FowState::Unexplored);

        assert!(ws.call_artillery(0, 150.0, 150.0));
        let strike = &ws.pending_artillery[0];
        assert!(!strike.was_visible);
        let bias = (strike.aim_center_x - 150.0).hypot(strike.aim_center_z - 150.0);
        assert!(
            (8.9..=18.1).contains(&bias),
            "Shroud aim bias (+50%) must be in 9.0..18.0 tiles, got {bias:.2}"
        );
        // Team 1 has NO vision at (150, 150) -> MUST NOT see the warning flare!
        ws.local_player_id = 1;
        ws.local_team_id = 1;
        snap.write_from_world(&ws, 1.0);
        let enemy_sees_flare = (0..snap.hud[HUD_FX_EVENT_COUNT] as usize).any(|k| {
            (snap.fx_events[k * FX_EVENT_STRIDE_WORDS + FX_META_PACKED] & 0xFF) as u8
                == FX_KIND_ARTILLERY_FLARE
        });
        assert!(
            !enemy_sees_flare,
            "Enemy without live vision must NOT see FX_KIND_ARTILLERY_FLARE"
        );
        // Calling team (Team 0) sees Shroud flare unconditionally with end_x=27.0, end_z=0.0!
        ws.local_player_id = 0;
        ws.local_team_id = 0;
        snap.write_from_world(&ws, 1.0);
        assert!(
            (f32::from_bits(snap.fx_events[FX_END_X]) - ARTILLERY_SHROUD_SCATTER_RADIUS).abs()
                < 1e-3
        );
        assert!((f32::from_bits(snap.fx_events[FX_END_Z]) - 0.0).abs() < 1e-3);

        // 6. Direct full friendly-fire & 0.75x vs fortified Infantry check on single ArtilleryShell impact
        let mut wf = new_open_arena(9003);
        let ally_fort = wf.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
        let afi = wf.units.index_of(ally_fort).unwrap();
        wf.units.flags[afi] |= UNIT_FLAG_FORTIFIED;
        wf.units.hp[afi] = 300.0;
        wf.units.max_hp[afi] = 300.0;
        let edge_tank = wf.spawn_match_unit(UnitKind::Tank, 1, 1, 126.75, 120.0, 0.0); // center dist 6.75 - radius 1.25 = 5.50 edge!
        wf.refresh_spatial_and_fow();
        wf.projectiles.spawn_ordnance(ProjectileSpawn {
            x: 120.0,
            y: 2.0,
            z: 120.0,
            vx: 0.0,
            vy: -60.0,
            vz: 0.0,
            kind: ProjectileKind::ArtilleryShell,
            team: 0,
            owner: 0,
            source_id: 0,
            damage: ARTILLERY_CORE_DAMAGE,
            splash_radius: ARTILLERY_SPLASH_RADIUS,
            siege_mult: 1.0,
            hits_air: false,
            max_age_sec: 1.0,
        });
        wf.step();
        // Friendly fortified infantry at core took 260.0 * 0.75 = 195.0 damage (full FF + 0.75x vs fortified!)
        let afi2 = wf.units.index_of(ally_fort).unwrap();
        let took = 300.0 - wf.units.hp[afi2];
        assert!(
            (took - 195.0).abs() < 2.0,
            "Artillery core hit vs friendly fortified infantry should deal ~195.0 (0.75x), took {took:.2}"
        );
        assert!(wf.counters.friendly_fire_hits >= 1);
        // Tank at exact 5.5-tile splash edge took 30% falloff = 260 * 0.30 = 78.0
        let eti = wf.units.index_of(edge_tank).unwrap();
        let edge_took = 550.0 - wf.units.hp[eti];
        assert!(
            (edge_took - 78.0).abs() < 3.0,
            "Artillery 5.5-tile splash edge should deal 30% (~78.0), took {edge_took:.2}"
        );
    }

    #[test]
    fn bugreport_tick131697_unit_cap_supply_never_leaks_and_returns_to_zero() {
        // Exhaustive audit of every unit-cap / supply code path: spawning, queueing, canceling,
        // production building destruction with active queues, incomplete building cancel, garrison +
        // collapse, docked Factory/Helipad + destruction, desynced ghost DOCKED/GARRISONED recovery,
        // and total unit/building death returning supply to exact 0.
        let mut w = new_open_arena(131697);
        w.players[0].credits = 20_000.0;
        // Remove initial buildings spawned by new_open_arena so we control exact counts
        w.buildings = BuildingStore::with_capacity(16);
        w.units = UnitStore::with_capacity(32);
        w.sync_player_supply_counts();
        assert_eq!(w.player_supply_used(0), 0);
        assert_eq!(w.players[0].unit_count, 0);

        // Spawn 1 Engineer (1), 2 Infantry (2), 2 Tanks (6), 1 Heli (4) -> 13 live supply
        let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 80.0, 120.0, 0.0);
        let inf1 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 84.0, 120.0, 0.0);
        let inf2 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 86.0, 120.0, 0.0);
        let tank1 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 92.0, 120.0, 0.0);
        let tank2 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 98.0, 120.0, 0.0);
        let heli1 = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 104.0, 120.0, 0.0);
        assert_eq!(w.player_supply_used(0), 13);
        assert_eq!(w.players[0].unit_count, 13);

        // Spawn Barracks, Factory, Helipad, incomplete Barracks, and CivilianSmall
        let bar = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 70.0, 100.0, 1.0);
        let fac = w.spawn_match_building(BuildingKind::Factory, 0, 0, 85.0, 100.0, 1.0);
        let pad = w.spawn_match_building(BuildingKind::Helipad, 0, 0, 100.0, 100.0, 1.0);
        let inc_bar = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 115.0, 100.0, 0.25);
        let civ = w.spawn_match_building(
            BuildingKind::CivilianSmall,
            NEUTRAL_ID,
            NEUTRAL_ID,
            85.0,
            120.0,
            1.0,
        );
        w.refresh_spatial_and_fow();

        // Queue 2 Infantry (2), 2 Tanks (6), 1 Heli (4) -> +12 queued supply = 25 total
        for _ in 0..2 {
            w.apply_player_command(PlayerCommand::QueueUnit {
                player_id: 0,
                building_id: bar,
                kind: UnitKind::Infantry,
            });
            w.apply_player_command(PlayerCommand::QueueUnit {
                player_id: 0,
                building_id: fac,
                kind: UnitKind::Tank,
            });
        }
        w.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 0,
            building_id: pad,
            kind: UnitKind::Helicopter,
        });
        assert_eq!(w.player_supply_used(0), 25);
        assert_eq!(w.players[0].unit_count, 25);

        // Cancel 1 queued Tank (-3 -> 22) and cancel incomplete Barracks (0 supply change)
        w.apply_player_command(PlayerCommand::CancelQueue {
            player_id: 0,
            building_id: fac,
            slot: 0,
        });
        w.apply_player_command(PlayerCommand::CancelQueue {
            player_id: 0,
            building_id: inc_bar,
            slot: usize::MAX,
        });
        assert_eq!(w.player_supply_used(0), 22);
        assert_eq!(w.players[0].unit_count, 22);

        // Garrison inf1 inside CivilianSmall, dock damaged tank1 inside Factory & heli1 inside Helipad
        let t1i = w.units.index_of(tank1).unwrap();
        let h1i = w.units.index_of(heli1).unwrap();
        w.units.hp[t1i] = 200.0;
        w.units.hp[h1i] = 100.0;
        w.units.pos_x[t1i] = 89.0;
        w.units.pos_z[t1i] = 100.0;
        w.units.pos_x[h1i] = 100.0;
        w.units.pos_z[h1i] = 100.0;
        w.apply_player_command(PlayerCommand::Garrison {
            player_id: 0,
            unit_ids: vec![inf1],
            building_id: civ,
            shift_queue: false,
        });
        w.order_repair_at_building(0, &[tank1], fac, false);
        w.order_repair_at_building(0, &[heli1], pad, false);
        w.step();
        w.step();
        assert_ne!(
            w.units.flags[w.units.index_of(inf1).unwrap()] & UNIT_FLAG_GARRISONED,
            0
        );
        assert_ne!(
            w.units.flags[w.units.index_of(tank1).unwrap()] & UNIT_FLAG_DOCKED,
            0
        );
        assert_ne!(
            w.units.flags[w.units.index_of(heli1).unwrap()] & UNIT_FLAG_DOCKED,
            0
        );

        // Inject desynced ghost DOCKED on tank2 and ghost GARRISONED on inf2 -> next tick MUST auto-eject!
        let t2i = w.units.index_of(tank2).unwrap();
        w.units.flags[t2i] |= UNIT_FLAG_DOCKED;
        w.units.docked_building_id[t2i] = fac; // fac slot belongs to tank1, NOT tank2!
        let i2i = w.units.index_of(inf2).unwrap();
        w.units.flags[i2i] |= UNIT_FLAG_GARRISONED;
        w.units.garrison_building_id[i2i] = 999_999; // nonexistent building!
        w.step();
        assert_eq!(
            w.units.flags[w.units.index_of(tank2).unwrap()] & UNIT_FLAG_DOCKED,
            0,
            "Desynced ghost-docked Tank must auto-eject on next tick"
        );
        assert_eq!(
            w.units.flags[w.units.index_of(inf2).unwrap()] & UNIT_FLAG_GARRISONED,
            0,
            "Desynced ghost-garrisoned Infantry must auto-eject on next tick"
        );

        // Destroy Barracks, Factory, Helipad (with active queues + docked units!) and CivilianSmall (with garrison!)
        for bid in [bar, fac, pad, civ] {
            if let Some(bi) = w.buildings.index_of(bid) {
                w.buildings.hp[bi] = 0.0;
            }
        }
        w.step();
        // Queued supply must be 0, and tank1/heli1/inf1 must be safely ejected & alive (13 live supply!)
        assert_eq!(w.player_queued_supply(0), 0);
        assert_eq!(w.player_live_supply(0), 13);
        assert_eq!(w.player_supply_used(0), 13);
        assert_eq!(w.players[0].unit_count, 13);

        // Kill all remaining Player 0 units -> supply MUST return to exact 0!
        for uid in [eng, inf1, inf2, tank1, tank2, heli1] {
            if let Some(ui) = w.units.index_of(uid) {
                w.units.hp[ui] = 0.0;
            }
        }
        w.step();
        assert_eq!(w.player_live_supply(0), 0);
        assert_eq!(w.player_queued_supply(0), 0);
        assert_eq!(w.player_supply_used(0), 0);
        assert_eq!(w.players[0].unit_count, 0);
    }

    #[test]
    fn smoke_barrage_cost_cooldown_fow_scatter_timing_zero_damage_duration_and_cap() {
        use crate::abi::{
            FX_END_X, FX_END_Y, FX_END_Z, FX_META_PACKED, FX_SCALE_OR_AGE, HUD_FX_EVENT_COUNT,
            HUD_SMOKE_CLOUD_COUNT, HUD_SMOKE_COOLDOWN_SEC, SMOKE_CLOUD_STRIDE_WORDS, SMOKE_POS_X,
            SMOKE_POS_Z, SMOKE_RADIUS, SMOKE_REMAINING_SEC,
        };

        let mut w = new_open_arena(9101);
        w.players[0].credits = 450.0;
        let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
        let victim_inf =
            w.spawn_match_unit(UnitKind::Infantry, 1, 1, 112.0, 128.0, std::f32::consts::PI);
        let victim_fac = w.spawn_match_building(BuildingKind::Factory, 1, 1, 112.0, 134.0, 1.0);
        // Set HoldFire on scout & victim so they don't shoot each other while we verify 0 smoke damage!
        let si = w.units.index_of(scout).unwrap();
        w.units.flags[si] |= UNIT_FLAG_HOLD_FIRE;
        let vi = w.units.index_of(victim_inf).unwrap();
        w.units.flags[vi] |= UNIT_FLAG_HOLD_FIRE;
        w.refresh_spatial_and_fow();

        // 1. Rejects insufficient credits (< $500)
        assert!(!w.call_smoke(0, 112.0, 128.0));
        w.players[0].credits = 1500.0;

        // 2. Strictly rejects Unexplored (FoW == 0)
        assert_eq!(w.fow.state_at(0, 210.0, 210.0), FowState::Unexplored);
        assert!(!w.call_smoke(0, 210.0, 210.0));
        assert!((w.players[0].credits - 1500.0).abs() < 1e-3);

        // 3. Call smoke on Visible target (112, 128) -> deducts $500, sets 30s cooldown, emits sub_kind=1 flare
        let call_tick = w.tick;
        assert!(w.call_smoke(0, 112.0, 128.0));
        assert!((w.players[0].credits - 1000.0).abs() < 1e-3);
        assert!((w.players[0].smoke_cooldown_sec - SMOKE_COOLDOWN_SEC).abs() < 1e-3);
        // Rejects second smoke call while on cooldown
        assert!(!w.call_smoke(0, 112.0, 128.0));

        // Verify ABI HUD words 18..19 and flare sub_kind=1, end_y=6.0
        let mut snap = RenderSnapshotBuffer::new(256, 64, 64, 128);
        w.local_player_id = 0;
        w.local_team_id = 0;
        snap.write_from_world(&w, 1.0);
        assert!((f32::from_bits(snap.hud[HUD_SMOKE_COOLDOWN_SEC]) - 30.0).abs() < 1e-3);
        assert_eq!(snap.hud[HUD_SMOKE_CLOUD_COUNT], 0);
        assert!(snap.hud[HUD_FX_EVENT_COUNT] >= 1);
        let meta = snap.fx_events[FX_META_PACKED];
        assert_eq!((meta & 0xFF) as u8, FX_KIND_ARTILLERY_FLARE);
        assert_eq!(((meta >> 8) & 0xFF) as u8, 1); // sub_kind = 1 (Smoke)
        assert!(
            (f32::from_bits(snap.fx_events[FX_END_X]) - ARTILLERY_VISIBLE_SCATTER_RADIUS).abs()
                < 1e-3
        );
        assert!((f32::from_bits(snap.fx_events[FX_END_Y]) - SMOKE_IMPACT_DELAY_SEC).abs() < 1e-3);
        assert!((f32::from_bits(snap.fx_events[FX_END_Z]) - 1.0).abs() < 1e-3);
        assert!(
            (f32::from_bits(snap.fx_events[FX_SCALE_OR_AGE]) - SMOKE_IMPACT_DELAY_SEC).abs() < 1e-3
        );

        // 4. Step through 6.0s first impact + 4 smoke shells every 0.5s
        let mut impact_ticks = Vec::new();
        let mut first_spawn_tick = None;
        let mut max_dist = 0.0_f32;
        for _ in 0..170 {
            w.step();
            for pi in 0..w.projectiles.len() {
                if w.projectiles.kind[pi] == ProjectileKind::SmokeShell as u8
                    && first_spawn_tick.is_none()
                {
                    first_spawn_tick = Some(w.tick);
                }
            }
            for imp in &w.fx.impacts {
                if imp.kind == ProjectileKind::SmokeShell {
                    impact_ticks.push(w.tick);
                    assert!((imp.radius - SMOKE_CLOUD_RADIUS).abs() < 1e-3);
                    assert!(!imp.is_building_collapse);
                    max_dist = max_dist.max((imp.pos[0] - 112.0).hypot(imp.pos[2] - 128.0));
                }
            }
        }
        assert_eq!(impact_ticks.len(), SMOKE_SHELL_COUNT as usize);
        assert_eq!(
            first_spawn_tick,
            Some(call_tick + 106),
            "1st smoke shell spawns after 105-tick (5.25s) wait"
        );
        assert_eq!(
            impact_ticks[0],
            call_tick + 120,
            "1st smoke shell impacts at EXACT 6.0s (120 ticks)"
        );
        for pair in impact_ticks.windows(2) {
            assert_eq!(pair[1] - pair[0], ARTILLERY_SHELL_INTERVAL_TICKS as u32);
        }
        assert!(
            max_dist <= ARTILLERY_VISIBLE_SCATTER_RADIUS + 2.25 + 0.05,
            "Visible smoke scatter must match artillery bounds (<= 13.5), got {max_dist:.2}"
        );
        assert_eq!(w.active_smoke_clouds().len(), 4);

        // Verify 0 damage and 0 suppression to units & buildings!
        let vi2 = w.units.index_of(victim_inf).unwrap();
        assert!((w.units.hp[vi2] - UnitKind::Infantry.max_hp()).abs() < 1e-3);
        assert!(w.units.suppression[vi2] < 1e-3);
        let fi2 = w.buildings.index_of(victim_fac).unwrap();
        assert!((w.buildings.hp[fi2] - BuildingKind::Factory.max_hp()).abs() < 1e-3);

        // Verify live smoke buffer ABI & checkpoint serialization roundtrip
        snap.write_from_world(&w, 1.0);
        assert_eq!(snap.hud[HUD_SMOKE_CLOUD_COUNT], 4);
        for (c, cloud) in w.smoke_clouds.iter().enumerate().take(4) {
            let base = c * SMOKE_CLOUD_STRIDE_WORDS;
            assert!((f32::from_bits(snap.smoke_clouds[base + SMOKE_POS_X]) - cloud.x).abs() < 1e-4);
            assert!((f32::from_bits(snap.smoke_clouds[base + SMOKE_POS_Z]) - cloud.z).abs() < 1e-4);
            assert!(
                (f32::from_bits(snap.smoke_clouds[base + SMOKE_RADIUS]) - SMOKE_CLOUD_RADIUS).abs()
                    < 1e-4
            );
            assert!(
                (f32::from_bits(snap.smoke_clouds[base + SMOKE_REMAINING_SEC])
                    - cloud.remaining_sec)
                    .abs()
                    < 1e-4
            );
        }

        let cp = w.to_checkpoint_bytes().expect("checkpoint smoke world");
        let mut w_cp = World::from_checkpoint_bytes(&cp).expect("restore smoke world");
        assert_eq!(w_cp.smoke_clouds.len(), 4);
        assert!(
            (w_cp.players[0].smoke_cooldown_sec - w.players[0].smoke_cooldown_sec).abs() < 1e-4
        );

        // Step past 25.0s cloud lifetime -> all 4 clouds expire cleanly!
        for _ in 0..520 {
            w_cp.step();
        }
        assert!(
            w_cp.smoke_clouds.is_empty(),
            "All smoke clouds must expire after 25s"
        );

        // 5. Shroud smoke call: identical Shroud bias (9.0..18.0) & scatter (27.0)
        let mut ws = new_open_arena(9102);
        ws.players[0].credits = 2000.0;
        let sc = ws.spawn_match_unit(UnitKind::Infantry, 0, 0, 150.0, 150.0, 0.0);
        ws.refresh_spatial_and_fow();
        let sci = ws.units.index_of(sc).unwrap();
        ws.units.pos_x[sci] = 40.0;
        ws.units.pos_z[sci] = 40.0;
        ws.refresh_spatial_and_fow();
        assert_eq!(ws.fow.state_at(0, 150.0, 150.0), FowState::Shroud);
        assert!(ws.call_smoke(0, 150.0, 150.0));
        let st = &ws.pending_artillery[0];
        assert!(st.is_smoke && !st.was_visible);
        let bias = (st.aim_center_x - 150.0).hypot(st.aim_center_z - 150.0);
        assert!(
            (8.9..=18.1).contains(&bias),
            "Smoke Shroud bias expected 9..18, got {bias:.2}"
        );

        // 6. Cap at MAX_SMOKE_CLOUDS (64) evicting oldest cleanly
        let mut wc = new_open_arena(9103);
        for k in 0..MAX_SMOKE_CLOUDS {
            wc.smoke_clouds.push(SmokeCloud {
                x: 80.0 + (k as f32),
                z: 120.0,
                radius: SMOKE_CLOUD_RADIUS,
                remaining_sec: 5.0 + (k as f32) * 0.2,
                max_duration_sec: SMOKE_CLOUD_DURATION_SEC,
            });
        }
        wc.projectiles.spawn_ordnance(ProjectileSpawn {
            x: 150.0,
            y: 1.5,
            z: 150.0,
            vx: 0.0,
            vy: -60.0,
            vz: 0.0,
            kind: ProjectileKind::SmokeShell,
            team: 0,
            owner: 0,
            source_id: 0,
            damage: 0.0,
            splash_radius: SMOKE_CLOUD_RADIUS,
            siege_mult: 1.0,
            hits_air: false,
            max_age_sec: 1.0,
        });
        wc.step();
        assert_eq!(wc.smoke_clouds.len(), MAX_SMOKE_CLOUDS);
        // Oldest cloud (x = 80.0, remaining_sec = 5.0) was evicted; newest cloud at (150, 150) is present!
        assert!(!wc.smoke_clouds.iter().any(|c| (c.x - 80.0).abs() < 0.1));
        assert!(wc
            .smoke_clouds
            .iter()
            .any(|c| (c.x - 150.0).abs() < 0.5 && (c.z - 150.0).abs() < 0.5));
    }

    #[test]
    fn smoke_fow_los_blocking_close_vision_combat_rules_and_expiration_restore() {
        use crate::combat::acquire_and_plan_fire_detailed;

        // (a) Unit behind smoke cloud is hidden in FoW
        let mut w = new_open_arena(9201);
        let obs = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 90.0, 128.0, 0.0);
        let behind =
            w.spawn_match_unit(UnitKind::Infantry, 1, 1, 110.0, 128.0, std::f32::consts::PI);
        w.refresh_spatial_and_fow();
        let bi = w.units.index_of(behind).unwrap();
        assert_eq!(w.fow.state_at(0, 110.0, 128.0), FowState::Visible);
        assert!(
            w.is_unit_visible_to_team(bi, 0),
            "Without smoke, unit 20 tiles away is visible"
        );

        // Place a 7-tile smoke cloud directly between obs (90, 128) and behind (110, 128)
        w.smoke_clouds.push(SmokeCloud {
            x: 100.0,
            z: 128.0,
            radius: SMOKE_CLOUD_RADIUS,
            remaining_sec: SMOKE_CLOUD_DURATION_SEC,
            max_duration_sec: SMOKE_CLOUD_DURATION_SEC,
        });
        w.refresh_spatial_and_fow();
        assert_ne!(
            w.fow.state_at(0, 110.0, 128.0),
            FowState::Visible,
            "(a) Tile behind smoke cloud must be blocked in FoW"
        );
        assert!(
            !w.is_unit_visible_to_team(bi, 0),
            "(a) Unit behind smoke cloud must be hidden from observer team"
        );
        // Side tile NOT behind smoke remains visible
        assert_eq!(
            w.fow.state_at(0, 90.0, 144.0),
            FowState::Visible,
            "(a) Unobstructed flank tile remains visible"
        );
        let oi = w.units.index_of(obs).unwrap();
        assert!(
            acquire_and_plan_fire_detailed(
                oi,
                w.tick,
                &w.units,
                &w.buildings,
                &w.spatial,
                &w.fow,
                Some(&w.terrain),
                &w.smoke_clouds,
                0,
            )
            .is_none(),
            "(a) Observer cannot auto-acquire enemy behind smoke"
        );

        // (b) Unit inside smoke only reveals <= 3.5 tiles
        let mut wb = new_open_arena(9202);
        let _in_smoke = wb.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
        wb.smoke_clouds.push(SmokeCloud {
            x: 120.0,
            z: 120.0,
            radius: SMOKE_CLOUD_RADIUS,
            remaining_sec: SMOKE_CLOUD_DURATION_SEC,
            max_duration_sec: SMOKE_CLOUD_DURATION_SEC,
        });
        wb.refresh_spatial_and_fow();
        assert_eq!(wb.fow.state_at(0, 120.0, 120.0), FowState::Visible);
        assert_eq!(wb.fow.state_at(0, 122.5, 120.0), FowState::Visible);
        assert_ne!(
            wb.fow.state_at(0, 126.0, 120.0),
            FowState::Visible,
            "(b) Unit inside smoke must NOT reveal tiles > 3.5 tiles away"
        );
        assert_ne!(
            wb.fow.state_at(0, 132.0, 120.0),
            FowState::Visible,
            "(b) Unit inside smoke must NOT reveal tiles outside smoke > 3.5 tiles away"
        );

        // (c) Enemy outside smoke cannot see/shoot unit inside smoke from > 3.5 tiles
        //     (even if a friendly scout IS within <= 3.5 tiles AND even with forced AttackEntity!)
        let mut wc = new_open_arena(9203);
        let tank_far = wc.spawn_match_unit(UnitKind::Tank, 0, 0, 108.0, 120.0, 0.0); // 12 tiles away
        let enemy_in_smoke =
            wc.spawn_match_unit(UnitKind::Infantry, 1, 1, 120.0, 120.0, std::f32::consts::PI);
        wc.smoke_clouds.push(SmokeCloud {
            x: 120.0,
            z: 120.0,
            radius: SMOKE_CLOUD_RADIUS,
            remaining_sec: SMOKE_CLOUD_DURATION_SEC,
            max_duration_sec: SMOKE_CLOUD_DURATION_SEC,
        });
        wc.refresh_spatial_and_fow();
        let eisi = wc.units.index_of(enemy_in_smoke).unwrap();
        let tfi = wc.units.index_of(tank_far).unwrap();
        assert!(
            !wc.is_unit_visible_to_team(eisi, 0),
            "(c) Enemy inside smoke must be hidden from Tank 12 tiles away"
        );
        assert!(
            acquire_and_plan_fire_detailed(
                tfi,
                wc.tick,
                &wc.units,
                &wc.buildings,
                &wc.spatial,
                &wc.fow,
                Some(&wc.terrain),
                &wc.smoke_clouds,
                enemy_in_smoke,
            )
            .is_none(),
            "(c) Tank 12 tiles away must NOT shoot unit in smoke (even with forced AttackEntity)"
        );
        // Add a friendly scout within 2.5 tiles (<= 3.5) -> Team 0 sees target via scout,
        // scout CAN shoot target, but Tank 12 tiles away STILL CANNOT snipe target inside smoke!
        let close_scout = wc.spawn_match_unit(UnitKind::Infantry, 0, 0, 117.5, 120.0, 0.0);
        wc.refresh_spatial_and_fow();
        let eisi = wc.units.index_of(enemy_in_smoke).unwrap();
        let tfi = wc.units.index_of(tank_far).unwrap();
        let csi = wc.units.index_of(close_scout).unwrap();
        assert!(
            wc.is_unit_visible_to_team(eisi, 0),
            "(e) Friendly scout within 2.5 tiles (<= 3.5) CAN see enemy in smoke"
        );
        assert!(
            acquire_and_plan_fire_detailed(
                csi,
                wc.tick,
                &wc.units,
                &wc.buildings,
                &wc.spatial,
                &wc.fow,
                Some(&wc.terrain),
                &wc.smoke_clouds,
                0,
            )
            .is_some(),
            "(e) Scout within <= 3.5 tiles CAN engage enemy in smoke"
        );
        assert!(
            acquire_and_plan_fire_detailed(
                tfi,
                wc.tick,
                &wc.units,
                &wc.buildings,
                &wc.spatial,
                &wc.fow,
                Some(&wc.terrain),
                &wc.smoke_clouds,
                enemy_in_smoke,
            )
            .is_none(),
            "(c) Tank 12 tiles away STILL cannot snipe enemy in smoke even when scout is close!"
        );

        // (d) Unit inside smoke cannot shoot enemy > 3.5 tiles away even if teammate outside smoke spots them!
        let mut wd = new_open_arena(9204);
        let smoker_tank = wd.spawn_match_unit(UnitKind::Tank, 0, 0, 120.0, 120.0, 0.0);
        let _spotter = wd.spawn_match_unit(UnitKind::Infantry, 0, 0, 132.0, 130.0, 0.0);
        let distant_enemy =
            wd.spawn_match_unit(UnitKind::Tank, 1, 1, 132.0, 120.0, std::f32::consts::PI); // 12 tiles away
        wd.smoke_clouds.push(SmokeCloud {
            x: 120.0,
            z: 120.0,
            radius: SMOKE_CLOUD_RADIUS,
            remaining_sec: SMOKE_CLOUD_DURATION_SEC,
            max_duration_sec: SMOKE_CLOUD_DURATION_SEC,
        });
        wd.refresh_spatial_and_fow();
        let dei = wd.units.index_of(distant_enemy).unwrap();
        let sti = wd.units.index_of(smoker_tank).unwrap();
        assert!(
            wd.is_unit_visible_to_team(dei, 0),
            "Teammate spotter outside smoke sees distant enemy"
        );
        assert!(
            acquire_and_plan_fire_detailed(
                sti,
                wd.tick,
                &wd.units,
                &wd.buildings,
                &wd.spatial,
                &wd.fow,
                Some(&wd.terrain),
                &wd.smoke_clouds,
                0,
            )
            .is_none(),
            "(d) Unit inside smoke must NOT auto-acquire enemy 12 tiles away even if teammate spots them"
        );
        assert!(
            acquire_and_plan_fire_detailed(
                sti,
                wd.tick,
                &wd.units,
                &wd.buildings,
                &wd.spatial,
                &wd.fow,
                Some(&wd.terrain),
                &wd.smoke_clouds,
                distant_enemy,
            )
            .is_none(),
            "(d) Unit inside smoke must NOT fire at forced enemy 12 tiles away"
        );

        // (e) Enemy walking within <= 3.5 tiles of unit inside smoke CAN be engaged by unit inside smoke!
        let close_enemy =
            wd.spawn_match_unit(UnitKind::Infantry, 1, 1, 123.0, 120.0, std::f32::consts::PI); // 3.0 tiles away
        let cei_init = wd.units.index_of(close_enemy).unwrap();
        // Fortify close_enemy so its AT Bazooka can immediately engage the Tank inside smoke (no 3s unfortified wait)
        wd.units.flags[cei_init] |= UNIT_FLAG_FORTIFIED;
        wd.refresh_spatial_and_fow();
        let sti = wd.units.index_of(smoker_tank).unwrap();
        let cei = wd.units.index_of(close_enemy).unwrap();
        assert!(
            acquire_and_plan_fire_detailed(
                sti,
                wd.tick,
                &wd.units,
                &wd.buildings,
                &wd.spatial,
                &wd.fow,
                Some(&wd.terrain),
                &wd.smoke_clouds,
                0,
            )
            .is_some(),
            "(e) Unit inside smoke CAN engage enemy 3.0 tiles (<= 3.5) away"
        );
        assert!(
            acquire_and_plan_fire_detailed(
                cei,
                wd.tick,
                &wd.units,
                &wd.buildings,
                &wd.spatial,
                &wd.fow,
                Some(&wd.terrain),
                &wd.smoke_clouds,
                0,
            )
            .is_some(),
            "(e) Enemy 3.0 tiles (<= 3.5) away CAN engage unit inside smoke"
        );

        // (f) Vision & engagement restore cleanly when smoke expires after 25.0s (500 ticks)
        let mut wf = new_open_arena(9205);
        let obs_f = wf.spawn_match_unit(UnitKind::Infantry, 0, 0, 90.0, 128.0, 0.0);
        let tgt_f =
            wf.spawn_match_unit(UnitKind::Infantry, 1, 1, 108.0, 128.0, std::f32::consts::PI);
        let ofi = wf.units.index_of(obs_f).unwrap();
        let tgi = wf.units.index_of(tgt_f).unwrap();
        wf.units.flags[ofi] |= UNIT_FLAG_HOLD_FIRE;
        wf.units.flags[tgi] |= UNIT_FLAG_HOLD_FIRE;
        wf.smoke_clouds.push(SmokeCloud {
            x: 99.0,
            z: 128.0,
            radius: SMOKE_CLOUD_RADIUS,
            remaining_sec: SMOKE_CLOUD_DURATION_SEC,
            max_duration_sec: SMOKE_CLOUD_DURATION_SEC,
        });
        wf.refresh_spatial_and_fow();
        assert!(!wf.is_unit_visible_to_team(wf.units.index_of(tgt_f).unwrap(), 0));

        // After 499 ticks (24.95s): smoke is still active -> target still hidden!
        for _ in 0..499 {
            wf.step();
        }
        assert_eq!(wf.smoke_clouds.len(), 1);
        assert!(!wf.is_unit_visible_to_team(wf.units.index_of(tgt_f).unwrap(), 0));

        // On tick 500 (exact 25.00s): smoke expires and vision restores cleanly!
        wf.step();
        assert!(wf.smoke_clouds.is_empty());
        assert_eq!(wf.fow.state_at(0, 108.0, 128.0), FowState::Visible);
        assert!(wf.is_unit_visible_to_team(wf.units.index_of(tgt_f).unwrap(), 0));
    }

    #[test]
    #[ignore = "measures wall-clock time; run with `cargo test --workspace -- --ignored --test-threads=1`"]
    fn fow_update_with_16_smoke_clouds_is_fast() {
        let mut wp = new_open_arena(9206);
        for k in 0..40 {
            let fx = 60.0 + ((k % 10) as f32) * 14.0;
            let fz = 80.0 + ((k / 10) as f32) * 18.0;
            wp.spawn_match_unit(UnitKind::Tank, 0, 0, fx, fz, 0.0);
            wp.spawn_match_unit(UnitKind::Infantry, 1, 1, fx + 4.0, fz + 60.0, 0.0);
        }
        for s in 0..16 {
            wp.smoke_clouds.push(SmokeCloud {
                x: 80.0 + ((s % 4) as f32) * 28.0,
                z: 90.0 + ((s / 4) as f32) * 24.0,
                radius: SMOKE_CLOUD_RADIUS,
                remaining_sec: SMOKE_CLOUD_DURATION_SEC,
                max_duration_sec: SMOKE_CLOUD_DURATION_SEC,
            });
        }
        wp.spatial.rebuild(&wp.units, &wp.buildings, &wp.scrap);
        let t0 = std::time::Instant::now();
        for _ in 0..20 {
            wp.fow
                .update_with_smoke(&wp.terrain, &wp.units, &wp.buildings, &wp.smoke_clouds);
        }
        let avg_ms = t0.elapsed().as_secs_f64() * 1000.0 / 20.0;
        assert!(
            avg_ms < 25.0,
            "FoW update with 16 smoke clouds & 80 units should be fast (got {avg_ms:.2} ms/tick)"
        );
    }

    #[test]
    fn all_seven_new_player_commands_apply_cleanly_with_full_parity() {
        use crate::abi::{
            CommandType, FX_EVENT_STRIDE_WORDS, FX_KIND_MAP_PING, FX_META_PACKED, FX_POS_X,
            FX_POS_Z, HUD_FX_EVENT_COUNT,
        };

        // 1. HoldFire (direct Infantry, garrisoned Infantry, and Civilian Building ID)
        let mut w = new_open_arena(9301);
        let inf1 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 100.0, 0.0);
        let civ_id = w.spawn_match_building(
            BuildingKind::CivilianSmall,
            NEUTRAL_ID,
            NEUTRAL_ID,
            115.0,
            100.0,
            1.0,
        );
        let inf_g = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 117.0, 100.0, 0.0);
        w.apply_player_command(PlayerCommand::Garrison {
            player_id: 0,
            unit_ids: vec![inf_g],
            building_id: civ_id,
            shift_queue: false,
        });
        for _ in 0..30 {
            w.step();
        }
        assert_ne!(
            w.units.flags[w.units.index_of(inf_g).unwrap()] & UNIT_FLAG_GARRISONED,
            0
        );
        // Enable HoldFire via direct ID + Civilian Building ID
        w.apply_player_command(PlayerCommand::HoldFire {
            player_id: 0,
            unit_ids: vec![inf1, civ_id],
            enable: Some(true),
        });
        assert_ne!(
            w.units.flags[w.units.index_of(inf1).unwrap()] & UNIT_FLAG_HOLD_FIRE,
            0
        );
        assert_ne!(
            w.units.flags[w.units.index_of(inf_g).unwrap()] & UNIT_FLAG_HOLD_FIRE,
            0
        );
        // Toggle OFF via direct garrisoned Infantry ID
        w.apply_player_command(PlayerCommand::HoldFire {
            player_id: 0,
            unit_ids: vec![inf1, inf_g],
            enable: None,
        });
        assert_eq!(
            w.units.flags[w.units.index_of(inf1).unwrap()] & UNIT_FLAG_HOLD_FIRE,
            0
        );
        assert_eq!(
            w.units.flags[w.units.index_of(inf_g).unwrap()] & UNIT_FLAG_HOLD_FIRE,
            0
        );

        // 2. RepairUnit (Engineer field-repairs damaged Tank up to 50% HP)
        let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 130.0, 130.0, 0.0);
        let ti = w.units.index_of(tank).unwrap();
        w.units.hp[ti] = 120.0;
        let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 127.0, 130.0, 0.0);
        w.apply_player_command(PlayerCommand::RepairUnit {
            player_id: 0,
            engineer_ids: vec![eng],
            unit_id: tank,
            shift_queue: false,
        });
        for _ in 0..140 {
            w.step();
        }
        let hp_after_field = w.units.hp[w.units.index_of(tank).unwrap()];
        assert!(
            hp_after_field >= UnitKind::Tank.max_hp() * 0.49
                && hp_after_field <= UnitKind::Tank.max_hp() * 0.50 + 0.5,
            "RepairUnit must field-repair Tank up to 50% cap, got {hp_after_field}"
        );

        // 3. RepairAtBuilding (building_id = 0 auto-picks nearest Factory) + EjectDocked
        let fac_id = w.spawn_match_building(BuildingKind::Factory, 0, 0, 142.0, 130.0, 1.0);
        w.apply_player_command(PlayerCommand::RepairAtBuilding {
            player_id: 0,
            unit_ids: vec![tank],
            building_id: 0,
            shift_queue: false,
        });
        let mut docked = false;
        for _ in 0..100 {
            w.step();
            if let Some(idx) = w.units.index_of(tank) {
                if (w.units.flags[idx] & UNIT_FLAG_DOCKED) != 0 {
                    docked = true;
                    break;
                }
            }
        }
        assert!(
            docked,
            "RepairAtBuilding must dock Tank inside nearest free Factory"
        );
        let hp_before_eject = w.units.hp[w.units.index_of(tank).unwrap()];
        w.apply_player_command(PlayerCommand::EjectDocked {
            player_id: 0,
            building_id: fac_id,
        });
        let idx_after_eject = w.units.index_of(tank).unwrap();
        assert_eq!(
            w.units.flags[idx_after_eject] & UNIT_FLAG_DOCKED,
            0,
            "EjectDocked must immediately eject docked vehicle"
        );
        assert!(w.units.hp[idx_after_eject] >= hp_before_eject);

        // 4. ArtilleryCall & SmokeCall via PlayerCommand
        w.players[0].credits = 3000.0;
        w.refresh_spatial_and_fow();
        w.apply_player_command(PlayerCommand::ArtilleryCall {
            player_id: 0,
            x: 130.0,
            z: 130.0,
        });
        assert!(w.players[0].artillery_cooldown_sec > 59.0);
        assert_eq!(w.pending_artillery.len(), 1);
        assert!(!w.pending_artillery[0].is_smoke);

        w.apply_player_command(PlayerCommand::SmokeCall {
            player_id: 0,
            x: 135.0,
            z: 130.0,
        });
        assert!(w.players[0].smoke_cooldown_sec > 29.0);
        assert_eq!(w.pending_artillery.len(), 2);
        assert!(w.pending_artillery[1].is_smoke);

        // 5. MapPing: rate limit, clamping, cross-team FX isolation, 32/team cap, 300-tick expiry, checkpoint roundtrip
        let mut wp = World::new_match(MatchConfig::symmetric(9302, 4, 2));
        // Player 0 (Team 0) pings out-of-bounds -> clamped cleanly
        wp.apply_player_command(PlayerCommand::MapPing {
            player_id: 0,
            kind: MapPingKind::Attack,
            x: -50.0,
            z: 999.0,
        });
        assert_eq!(wp.map_pings.len(), 1);
        assert!((wp.map_pings[0].x - 1.0).abs() < 1e-3);
        assert!((wp.map_pings[0].z - (wp.terrain.height as f32 - 1.0)).abs() < 1e-3);

        // Rate-limited within 40 ticks for same player
        assert!(!wp.push_map_ping(0, MapPingKind::Defend, 50.0, 50.0));
        // Enemy player 1 (Team 1) can ping independently on the same tick
        assert!(wp.push_map_ping(1, MapPingKind::Scrap, 120.0, 120.0));
        assert_eq!(wp.map_pings.len(), 2);

        // CommandType::MapPing = 30 via SimCommand ring path (player 2 on Team 0)
        wp.apply_command(SimCommand {
            cmd_type: CommandType::MapPing,
            player_id: 2,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: MapPingKind::Repair as u32,
            arg0: 88.0,
            arg1: 99.0,
            arg2: 0.0,
            arg3: 0.0,
        });
        assert_eq!(wp.map_pings.len(), 3);

        // Step once and serialize RenderSnapshotBuffer for Team 0 (local_team_id = 0):
        // MUST include Team 0 pings (p0 Attack + p2 Repair) and NEVER leak Team 1's ping!
        wp.step();
        let mut snap = RenderSnapshotBuffer::new(256, 128, 128, 128);
        snap.write_from_world(&wp, 0.0);
        let fx_cnt = snap.hud[HUD_FX_EVENT_COUNT] as usize;
        let mut team0_pings_seen = Vec::new();
        for k in 0..fx_cnt {
            let base = k * FX_EVENT_STRIDE_WORDS;
            let meta = snap.fx_events[base + FX_META_PACKED];
            if (meta & 0xFF) as u8 == FX_KIND_MAP_PING {
                let kind = ((meta >> 8) & 0xFF) as u8;
                let team = ((meta >> 16) & 0xFF) as u8;
                let pid = ((meta >> 24) & 0xFF) as u8;
                assert_eq!(
                    team, 0,
                    "Enemy Team 1 map ping MUST NEVER leak into Team 0 FX buffer"
                );
                team0_pings_seen.push((
                    pid,
                    kind,
                    f32::from_bits(snap.fx_events[base + FX_POS_X]),
                    f32::from_bits(snap.fx_events[base + FX_POS_Z]),
                ));
            }
        }
        assert_eq!(team0_pings_seen.len(), 2);
        assert!(team0_pings_seen
            .iter()
            .any(|&(pid, k, _, _)| pid == 0 && k == MapPingKind::Attack as u8));
        assert!(team0_pings_seen.iter().any(|&(pid, k, x, z)| {
            pid == 2
                && k == MapPingKind::Repair as u8
                && (x - 88.0).abs() < 0.1
                && (z - 99.0).abs() < 0.1
        }));

        // Checkpoint roundtrip preserves map_pings
        let cp = wp.to_checkpoint_bytes().unwrap();
        let mut restored = World::from_checkpoint_bytes(&cp).unwrap();
        assert_eq!(restored.map_pings, wp.map_pings);
        // Rate limit persists across checkpoint restore
        assert!(!restored.push_map_ping(0, MapPingKind::Defend, 40.0, 40.0));

        // After 40 ticks, player 0 can ping again; after 301 ticks, tick-0 pings expire automatically
        for _ in 0..40 {
            restored.step();
        }
        assert!(restored.push_map_ping(0, MapPingKind::Defend, 60.0, 70.0));
        for _ in 0..265 {
            restored.step();
        }
        // Only the tick-41 ping (age 265 <= 300) remains; all tick-0 pings (age 306 > 300) expired!
        assert_eq!(restored.map_pings.len(), 1);
        assert_eq!(restored.map_pings[0].kind, MapPingKind::Defend);

        // Max 32 pings per team cap check
        let mut wcap = World::new_match(MatchConfig::symmetric(9303, 32, 2));
        for round in 0..4 {
            for p in (0..32u8).step_by(2) {
                wcap.push_map_ping(p, MapPingKind::Attack, 20.0 + p as f32, 20.0 + round as f32);
            }
            for _ in 0..MAP_PING_RATE_LIMIT_TICKS {
                wcap.step();
            }
        }
        let team0_count = wcap.map_pings.iter().filter(|p| p.team_id == 0).count();
        assert_eq!(
            team0_count, MAP_PING_MAX_PER_TEAM,
            "Active pings per team must be capped at {MAP_PING_MAX_PER_TEAM}"
        );
    }

    #[test]
    fn ai_difficulty_base_income_scales_ai_only_and_survives_oil_derrick_capture_and_loss() {
        for (diff, expected_ai_base) in [(0u8, 7.0_f32), (1, 10.0), (2, 13.0), (3, 16.0)] {
            let mut cfg = MatchConfig::skirmish_1v1(9400 + diff as u64);
            cfg.ai_income_multiplier = ai_income_multiplier_for_difficulty(diff);
            assert!(!cfg.players[0].is_ai, "Player 0 is human");
            assert!(cfg.players[1].is_ai, "Player 1 is AI");

            let mut w = World::new_match(cfg);
            assert!(
                (w.players[0].passive_income_per_sec - 10.0).abs() < 1e-4,
                "Human base income must always be 10.0 cr/s (diff={diff})"
            );
            assert!(
                (w.players[1].passive_income_per_sec - expected_ai_base).abs() < 1e-4,
                "AI base income at diff={diff} expected {expected_ai_base}, got {}",
                w.players[1].passive_income_per_sec
            );

            // Capture an Oil Derrick for Team 1 (1v1 -> +3.0 cr/s bonus)
            let derrick_bi = (0..w.buildings.len())
                .find(|&bi| w.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
                .expect("map should have an Oil Derrick");
            w.buildings.team[derrick_bi] = 1;
            w.buildings.owner[derrick_bi] = 1;
            w.refresh_team_derrick_incomes();

            assert!(
                (w.players[0].passive_income_per_sec - 10.0).abs() < 1e-4,
                "Human income unchanged when AI captures Derrick"
            );
            assert!(
                (w.players[1].passive_income_per_sec - (expected_ai_base + 3.0)).abs() < 1e-4,
                "AI income after Derrick capture must be {expected_ai_base} + 3.0, got {}",
                w.players[1].passive_income_per_sec
            );

            // Checkpoint roundtrip preserves difficulty-scaled base income
            let cp = w.to_checkpoint_bytes().unwrap();
            let mut restored = World::from_checkpoint_bytes(&cp).unwrap();
            restored.refresh_team_derrick_incomes();
            assert!(
                (restored.players[1].passive_income_per_sec - (expected_ai_base + 3.0)).abs()
                    < 1e-4
            );

            // Flip Oil Derrick away from Team 1 to Team 0 -> AI drops cleanly back to expected_ai_base!
            restored.buildings.team[derrick_bi] = 0;
            restored.buildings.owner[derrick_bi] = 0;
            restored.refresh_team_derrick_incomes();
            assert!(
                (restored.players[0].passive_income_per_sec - 13.0).abs() < 1e-4,
                "Human income after capturing Derrick must be 13.0"
            );
            assert!(
                (restored.players[1].passive_income_per_sec - expected_ai_base).abs() < 1e-4,
                "AI income after losing Derrick must return to {expected_ai_base}, got {}",
                restored.players[1].passive_income_per_sec
            );
        }
    }

    /// Every tile a building occupies must have been checked, at whole-number and half-tile centers.
    #[test]
    fn placement_checks_every_tile_the_building_will_occupy() {
        for kind in [
            BuildingKind::Barracks,
            BuildingKind::Factory,
            BuildingKind::Helipad,
        ] {
            for center in [120.0_f32, 120.5] {
                let w = new_open_arena(901);
                assert!(w.can_place_building_at_for_team(kind, center, center, 0));
                let (fx, fz) = kind.footprint();
                let mut stamped = w.terrain.clone();
                stamped.set_building_footprint(7, center, center, fx, fz, true);
                for z in 110..131_u32 {
                    for x in 110..131_u32 {
                        let mut t = w.terrain.clone();
                        t.set_cell(x, z, TerrainCell::Road, 1.0);
                        let occupied = stamped.building_occ[stamped.index(x, z)] == 7;
                        assert_eq!(
                            !t.can_place_building(kind, center, center),
                            occupied,
                            "{kind:?} at {center}: road tile ({x}, {z}), occupied={occupied}"
                        );
                    }
                }
            }
        }
    }

    fn dig_in(w: &mut World, uid: u32, ticks: usize) {
        w.apply_player_command(PlayerCommand::Fortify {
            player_id: 0,
            unit_ids: vec![uid],
            enable: Some(true),
            shift_queue: false,
        });
        for _ in 0..ticks {
            w.step();
        }
    }

    fn move_unit(w: &mut World, uid: u32, x: f32, z: f32, shift_queue: bool) {
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![uid],
            x,
            z,
            shift_queue,
        });
    }

    #[test]
    fn move_order_cancels_an_unfinished_dig_in() {
        let mut w = new_open_arena(902);
        let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
        dig_in(&mut w, uid, 20);
        move_unit(&mut w, uid, 135.0, 120.0, false);
        for _ in 0..160 {
            w.step();
        }
        let ui = w.units.index_of(uid).unwrap();
        assert_eq!(w.units.flags[ui] & UNIT_FLAG_FORTIFIED, 0);
        assert!(
            w.units.pos_x[ui] > 130.0,
            "stayed at x={}",
            w.units.pos_x[ui]
        );
    }

    #[test]
    fn move_queued_behind_fortify_is_carried_out() {
        let mut w = new_open_arena(903);
        let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
        dig_in(&mut w, uid, 0);
        move_unit(&mut w, uid, 135.0, 120.0, true);
        for _ in 0..200 {
            w.step();
        }
        let ui = w.units.index_of(uid).unwrap();
        assert!(
            w.units.pos_x[ui] > 130.0,
            "stayed at x={}",
            w.units.pos_x[ui]
        );
    }

    #[test]
    fn repeated_move_orders_do_not_restart_pack_up() {
        let mut w = new_open_arena(904);
        let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
        dig_in(&mut w, uid, 80);
        // Pack-up takes 2 s (40 ticks); re-issue the order every 5 ticks throughout.
        for t in 0..45 {
            if t % 5 == 0 {
                move_unit(&mut w, uid, 135.0, 120.0, false);
            }
            w.step();
        }
        let ui = w.units.index_of(uid).unwrap();
        assert_eq!(w.units.flags[ui] & UNIT_FLAG_FORTIFIED, 0);
        assert!(w.units.pos_x[ui] > 120.2, "never left");
    }

    #[test]
    fn fortified_infantry_pack_up_to_garrison() {
        let mut w = new_open_arena(905);
        let civ = w.spawn_match_building(
            BuildingKind::CivilianSmall,
            NEUTRAL_ID,
            NEUTRAL_ID,
            135.0,
            120.0,
            1.0,
        );
        let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
        dig_in(&mut w, uid, 80);
        w.apply_player_command(PlayerCommand::Garrison {
            player_id: 0,
            unit_ids: vec![uid],
            building_id: civ,
            shift_queue: false,
        });
        for _ in 0..200 {
            w.step();
        }
        let ui = w.units.index_of(uid).unwrap();
        assert_ne!(
            w.units.flags[ui] & UNIT_FLAG_GARRISONED,
            0,
            "x={}",
            w.units.pos_x[ui]
        );
    }

    /// Covers HP values that land just under full after a repair tick.
    #[test]
    fn docked_repair_always_finishes_and_uses_rally_point() {
        for (bkind, ukind) in [
            (BuildingKind::Factory, UnitKind::Tank),
            (BuildingKind::Helipad, UnitKind::Helicopter),
        ] {
            for step in 0..20 {
                let mut w = new_open_arena(906);
                w.players[0].credits = 5000.0;
                let bid = w.spawn_match_building(bkind, 0, 0, 120.0, 120.0, 1.0);
                let bi = w.buildings.index_of(bid).unwrap();
                w.buildings.queue[bi].rally_x = 150.0;
                w.buildings.queue[bi].rally_z = 120.0;
                let uid = w.spawn_match_unit(ukind, 0, 0, 124.5, 120.0, 0.0);
                let ui = w.units.index_of(uid).unwrap();
                w.units.hp[ui] = w.units.max_hp[ui] - 10.0 - step as f32 * 0.25;
                w.order_repair_at_building(0, &[uid], bid, false);
                let mut docked = false;
                for _ in 0..80 {
                    w.step();
                    let ui = w.units.index_of(uid).unwrap();
                    let now = (w.units.flags[ui] & UNIT_FLAG_DOCKED) != 0;
                    if docked && !now {
                        break;
                    }
                    docked = now;
                }
                let ui = w.units.index_of(uid).unwrap();
                assert_eq!(w.units.hp[ui], w.units.max_hp[ui], "{ukind:?} step {step}");
                assert!(
                    !w.units.order_queue[ui].is_empty(),
                    "{ukind:?} step {step}: no rally order"
                );
            }
        }
    }

    #[test]
    fn destroying_an_enemy_building_credits_the_player_who_did_it() {
        let mut w = new_open_arena(907);
        let own = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 100.0, 100.0, 1.0);
        let enemy = w.spawn_match_building(BuildingKind::Barracks, 1, 1, 150.0, 150.0, 1.0);
        for id in [own, enemy] {
            let bi = w.buildings.index_of(id).unwrap();
            w.buildings.hp[bi] = 1.0;
            let (x, z) = (w.buildings.pos_x[bi], w.buildings.pos_z[bi]);
            w.projectiles.spawn_ordnance(crate::soa::ProjectileSpawn {
                x,
                y: 3.0,
                z,
                vx: 0.0,
                vy: -60.0,
                vz: 0.0,
                kind: ProjectileKind::TankShell,
                team: 0,
                owner: 0,
                source_id: 0,
                damage: 500.0,
                splash_radius: 2.0,
                siege_mult: 1.0,
                hits_air: false,
                max_age_sec: 2.0,
            });
        }
        for _ in 0..5 {
            w.step();
        }
        assert!(w.buildings.index_of(own).is_none() && w.buildings.index_of(enemy).is_none());
        assert_eq!(
            w.players[0].buildings_destroyed, 1,
            "own building must not count"
        );
        assert_eq!(w.players[1].buildings_destroyed, 0);
    }
}
