//! Match setup, determinism, checkpoints and scenarios.

use crate::types::{BLDG_FLAG_UNDER_CONSTRUCTION, UNIT_FLAG_FORTIFIED};
use crate::*;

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
