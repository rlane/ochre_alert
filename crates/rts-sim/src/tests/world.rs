//! Match setup, determinism, checkpoints and scenarios.

use crate::*;
use std::collections::HashMap;

#[test]
fn map_has_every_kind_of_terrain() {
    let world = World::new_match(MatchConfig::on_proving_ground(8));
    for kind in [
        TerrainCell::Open,
        TerrainCell::Road,
        TerrainCell::Forest,
        TerrainCell::Cliff,
        TerrainCell::Water,
        TerrainCell::Bridge,
    ] {
        assert!(world.terrain.cells.contains(&(kind as u8)), "no {kind:?}");
    }
}

#[test]
fn battle_has_two_even_armies_with_bases() {
    let world = World::new_battle(42, DEFAULT_BATTLE_UNITS);
    assert_eq!(world.units.len(), DEFAULT_BATTLE_UNITS);
    for player in &world.players {
        let id = player.player_id;
        let count = |kind: UnitKind| {
            let is_theirs =
                |i: &usize| world.units.owner[*i] == id && world.units.kind[*i] == kind as u8;
            (0..world.units.len()).filter(is_theirs).count()
        };
        assert_eq!(count(UnitKind::Engineer), 1);
        assert!(count(UnitKind::Infantry) > 100);
        assert!(count(UnitKind::Tank) > 50);
        assert!(count(UnitKind::Helicopter) > 30);
        assert_eq!(
            world.buildings.owner.iter().filter(|&&o| o == id).count(),
            2
        );
    }
}

#[test]
fn units_move_and_stay_on_passable_ground() {
    let mut world = World::new_battle(123, DEFAULT_BATTLE_UNITS);
    let start: HashMap<u32, (f32, f32)> = (0..world.units.len())
        .map(|i| {
            (
                world.units.ids[i],
                (world.units.pos_x[i], world.units.pos_z[i]),
            )
        })
        .collect();
    for _ in 0..40 {
        world.step();
    }
    assert_eq!(world.tick, 40);

    let mut moved = 0;
    for i in 0..world.units.len() {
        let (x, y, z) = (
            world.units.pos_x[i],
            world.units.pos_y[i],
            world.units.pos_z[i],
        );
        let kind = UnitKind::from_u8(world.units.kind[i]).unwrap();
        assert!((1.5..=254.5).contains(&x) && (1.5..=254.5).contains(&z));
        if kind.is_air() {
            let ground = world.terrain.sample_height(x, z).max(0.0);
            assert!(y >= ground + HELI_HOVER_ALTITUDE - 0.5);
        } else {
            assert!(
                world.terrain.is_passable(kind, x, z),
                "{kind:?} at ({x}, {z})"
            );
        }
        let (start_x, start_z) = start[&world.units.ids[i]];
        if (x - start_x).hypot(z - start_z) > 0.5 {
            moved += 1;
        }
    }
    assert!(moved > 1200, "only {moved} units moved");
}

#[test]
fn simulation_is_deterministic() {
    let mut a = World::new_battle(99, 512);
    let mut b = World::new_battle(99, 512);
    for _ in 0..200 {
        a.step();
        b.step();
    }
    assert!(a.units.len() < 512, "nobody has been killed yet");
    assert_eq!(a.units.ids, b.units.ids);
    assert_eq!(a.units.pos_x, b.units.pos_x);
    assert_eq!(a.units.pos_z, b.units.pos_z);
    assert_eq!(a.units.hp, b.units.hp);
    assert_eq!(a.units.turret_heading, b.units.turret_heading);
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
fn world_checkpoint_preserves_map_features_and_river_sdf() {
    let w = World::new_match(MatchConfig::on_proving_ground(2));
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
fn checkpoint_after_obstacle_change_with_many_active_flow_fields_is_exact() {
    let cfg = MatchConfig::skirmish_1v1(91);
    let mut w = World::new_match(cfg);
    let eng_i = (0..w.units.len())
        .find(|&i| w.units.owner[i] == 0 && w.units.kind[i] == UnitKind::Engineer as u8)
        .unwrap();
    let (ex, ez) = (w.units.pos_x[eng_i], w.units.pos_z[eng_i]);

    // Spawn 10 units heading toward distinct goal buckets (> 6 active flow fields).
    for k in 0..10usize {
        let sx = ex + (k as f32) * 1.5;
        let sz = ez + 2.0;
        let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, sx, sz, 0.0);
        let gx = (ex + 24.0 + (k as f32) * 12.0).clamp(16.0, 240.0);
        let gz = (ez - 20.0 - ((k % 3) as f32) * 14.0).clamp(16.0, 240.0);
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![uid],
            x: gx,
            z: gz,
            shift_queue: false,
        });
    }
    let (bx, bz) = w
        .terrain
        .find_nearest_passable(UnitKind::Tank, ex + 10.0, ez - 6.0, 16);
    let bldg_id = w.spawn_match_building(BuildingKind::Barracks, 0, 0, bx, bz, 1.0);
    for _ in 0..3 {
        w.step();
    }
    // Destroy the building so obstacle_version bumps while all 10 fields are active.
    let bi = w.buildings.index_of(bldg_id).unwrap();
    w.buildings.hp[bi] = 0.0;
    w.step();
    let cp = w.to_checkpoint_bytes().expect("checkpoint");
    let mut restored = World::from_checkpoint_bytes(&cp).expect("restore");
    let gameplay_digest = |world: &World| {
        world
            .state_digest()
            .into_iter()
            .filter(|(k, _)| *k != "telemetry")
            .collect::<Vec<_>>()
    };
    for _ in 0..20 {
        w.step();
        restored.step();
        assert_eq!(w.state_hash(), restored.state_hash(), "tick {}", w.tick);
        assert_eq!(
            gameplay_digest(&w),
            gameplay_digest(&restored),
            "tick {}",
            w.tick
        );
    }
}

#[test]
fn headless_matches_normal_simulation() {
    let mut normal = World::new_battle(77, 512);
    let mut headless = normal.clone();
    headless.set_headless(true);
    assert!(headless.is_headless());
    assert!(!normal.is_headless());

    for _ in 0..500 {
        normal.step();
        headless.step();
    }

    assert_eq!(normal.match_status, headless.match_status);
    assert_eq!(
        digest::digest_of(&normal.buildings),
        digest::digest_of(&headless.buildings)
    );
    assert_eq!(
        digest::digest_of(&normal.projectiles),
        digest::digest_of(&headless.projectiles)
    );
    assert_eq!(
        digest::digest_of(&normal.scrap),
        digest::digest_of(&headless.scrap)
    );
    assert_eq!(
        digest::digest_of(&normal.players),
        digest::digest_of(&headless.players)
    );
    assert_eq!(normal.fow.team_grid(0), headless.fow.team_grid(0));
    assert_eq!(normal.fow.team_grid(1), headless.fow.team_grid(1));
    assert_eq!(
        digest::digest_of(&normal.spotting),
        digest::digest_of(&headless.spotting)
    );
    assert_eq!(
        digest::digest_of(&normal.counters),
        digest::digest_of(&headless.counters)
    );
    assert_eq!(normal.units.ids, headless.units.ids);
    assert_eq!(normal.units.pos_x, headless.units.pos_x);
    assert_eq!(normal.units.pos_y, headless.units.pos_y);
    assert_eq!(normal.units.pos_z, headless.units.pos_z);
    assert_eq!(normal.units.hp, headless.units.hp);
    assert_eq!(normal.units.flags, headless.units.flags);
    assert_eq!(normal.units.order_queue, headless.units.order_queue);
}

#[test]
fn checkpoint_restore_keeps_bridge_tiles_unoccupied() {
    let mut cfg = MatchConfig::skirmish_1v1(0);
    cfg.map = MapId::Timberline;
    let w = World::new_match(cfg);
    let bridge_bi = (0..w.buildings.len())
        .find(|&bi| {
            w.buildings.kind[bi] == BuildingKind::Bridge as u8
                && (w.buildings.flags[bi] & crate::types::BLDG_FLAG_ALIVE) != 0
        })
        .expect("Timberline has an intact destructible bridge");
    let (bx, bz) = (w.buildings.pos_x[bridge_bi], w.buildings.pos_z[bridge_bi]);
    let (ix, iz) = w.terrain.tile_at_world(bx, bz);
    let idx = w.terrain.index(ix, iz);
    assert_eq!(w.terrain.building_occ[idx], 0);

    let cp = w.to_checkpoint_struct();
    let restored = World::try_from_checkpoint_struct(cp).expect("restore checkpoint");
    assert_eq!(
        restored.terrain.building_occ[idx], 0,
        "non-solid bridge must not occupy ground tiles after checkpoint restore"
    );
    assert!(
        restored.terrain.is_passable(UnitKind::Tank, bx, bz)
            || restored.terrain.is_passable(UnitKind::Infantry, bx, bz),
        "units must still be able to cross restored intact bridge"
    );
}
