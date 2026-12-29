//! Terrain, roads, rivers and bridges of the finished maps. The rules that a layout has to follow
//! are in `map_check`, which `map_layout` and `mapgen` run on every layout.

use std::sync::Arc;

use crate::map_layout::standard_layout;
use crate::types::{MAP_SIZES, MAP_TEAM_COUNTS};
use crate::*;

/// A match with two players per team on every standard layout of `size`.
fn worlds(size: u32) -> impl Iterator<Item = (String, World)> {
    MapId::ALL.into_iter().flat_map(move |map| {
        MAP_TEAM_COUNTS.map(move |teams| {
            let mut config = MatchConfig::symmetric_sized(0, teams * 2, teams, size, size);
            config.map = map;
            config.layout = standard_layout(map, teams, size).map(Arc::new);
            (
                format!("{}/{teams}/{size}", map.id()),
                World::new_match(config),
            )
        })
    })
}

/// A point on a bridge: `t` runs from 0 to 1 along it, `across` is in tiles from its middle line.
fn on_bridge(b: &BridgeSpan, t: f32, across: f32) -> (f32, f32) {
    let (dx, dz) = (b.x1 - b.x0, b.z1 - b.z0);
    let len = dx.hypot(dz);
    (
        b.x0 + dx * t - dz / len * across,
        b.z0 + dz * t + dx / len * across,
    )
}

/// Points about every two tiles along each road.
fn road_points(features: &MapFeatures) -> impl Iterator<Item = (f32, f32)> + '_ {
    let segments = features.roads.iter().flat_map(|r| r.points.windows(2));
    segments.flat_map(|seg| {
        let ([ax, az], [bx, bz]) = (seg[0], seg[1]);
        let steps = ((bx - ax).hypot(bz - az) / 2.0).ceil().max(1.0) as usize;
        (0..=steps).map(move |s| {
            let t = s as f32 / steps as f32;
            (ax + (bx - ax) * t, az + (bz - az) * t)
        })
    })
}

#[test]
fn dry_land_stays_above_the_water_and_riverbeds_below_it() {
    for (name, w) in worlds(MAP_SIZE_MEDIUM) {
        let grid = &w.terrain;
        for (i, &sdf) in grid.river_sdf.iter().enumerate() {
            assert!(sdf.is_finite());
            let height = grid.heights[i];
            // Water is drawn at 0.28.
            if grid.cells[i] == TerrainCell::Water as u8 {
                assert!(height < 0.26, "{name}: water tile {i} at height {height}");
            } else if sdf >= 0.0 {
                assert!(height >= 0.299, "{name}: dry tile {i} at height {height}");
            }
        }
    }
}

#[test]
fn roads_cross_water_only_on_bridges_and_stay_off_cliffs() {
    for (name, w) in worlds(MAP_SIZE_MEDIUM) {
        for (x, z) in road_points(&w.map_features) {
            let on_map = |c: f32| (0.0..MAP_SIZE_MEDIUM as f32).contains(&c);
            if !on_map(x) || !on_map(z) {
                continue;
            }
            let cell = w.terrain.cell_at_world(x, z);
            assert!(
                !matches!(cell, TerrainCell::Water | TerrainCell::Cliff),
                "{name}: road at ({x:.1}, {z:.1}) runs over {cell:?}"
            );
        }
    }
}

#[test]
fn junctions_have_three_arms_or_more_and_are_never_on_a_bridge() {
    let mut count = 0;
    for (name, w) in worlds(MAP_SIZE_MEDIUM) {
        let features = &w.map_features;
        count += features.junctions.len();
        for j in &features.junctions {
            assert!(j.arms.len() >= 3, "{name}: junction ({}, {})", j.x, j.z);
            let on_deck = |b: &BridgeSpan| b.contains_deck(j.x, j.z, 0.5, 0.5);
            assert!(
                !features.bridges.iter().any(on_deck),
                "{name}: junction ({}, {}) is on a bridge",
                j.x,
                j.z
            );
        }
    }
    assert!(count > 100, "only {count} junctions");
}

#[test]
fn bridge_decks_are_flat_and_passable() {
    let mut angles = std::collections::BTreeSet::new();
    let proving_ground = World::new_match(MatchConfig::on_proving_ground(2));
    let all = worlds(MAP_SIZE_MEDIUM).chain([("proving ground".to_string(), proving_ground)]);
    for (name, w) in all {
        for b in &w.map_features.bridges {
            angles.insert(b.screen_angle_deg);
            for step in 0..=10 {
                for across in [-0.42, -0.2, 0.0, 0.2, 0.42] {
                    let (x, z) = on_bridge(b, step as f32 / 10.0, b.width * across);
                    let height = w.terrain.sample_height(x, z);
                    assert!(
                        (height - BRIDGE_DECK_HEIGHT).abs() < 1e-4,
                        "{name}: deck at ({x:.1}, {z:.1}) has height {height}"
                    );
                    assert!(
                        w.terrain.is_terrain_passable(UnitKind::Tank, x, z),
                        "{name}: deck at ({x:.1}, {z:.1}) stops a Tank"
                    );
                }
            }
        }
    }
    assert!(angles.len() >= 4, "too few directions covered: {angles:?}");
}

#[test]
fn units_cross_every_bridge_of_alpine_village_without_leaving_the_ground_they_may_use() {
    let mut config = MatchConfig::symmetric(0, 2, 2);
    config.layout = standard_layout(MapId::AlpineVillage, 2, MAP_SIZE_MEDIUM).map(Arc::new);
    let mut w = World::new_match(config);
    let bridges = w.map_features.bridges.clone();
    assert_eq!(bridges.len(), 6);

    let mut goals = Vec::new();
    for b in &bridges {
        let len = (b.x1 - b.x0).hypot(b.z1 - b.z0);
        let heading = (b.z1 - b.z0).atan2(b.x1 - b.x0);
        let (gx, gz) = on_bridge(b, 1.0 + 6.5 / len, 0.0);
        let mut unit_ids = Vec::new();
        for (kind, back, across) in [
            (UnitKind::Infantry, 5.0, -1.6),
            (UnitKind::Infantry, 5.0, 1.6),
            (UnitKind::Tank, 7.8, 0.0),
        ] {
            let (x, z) = on_bridge(b, -back / len, across);
            let id = w.spawn_match_unit(kind, 0, 0, x, z, heading);
            unit_ids.push(id);
            goals.push((id, gx, gz));
        }
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids,
            x: gx,
            z: gz,
            shift_queue: false,
        });
    }
    w.refresh_spatial_and_fow();

    for _ in 0..240 {
        w.step();
        let tel = w.compute_pathing_telemetry();
        assert_eq!(tel.footprint_terrain_violations, 0, "tick {}", w.tick);
        assert_eq!(tel.footprint_building_violations, 0, "tick {}", w.tick);
    }
    for (id, gx, gz) in goals {
        let i = w.units.index_of(id).expect("unit survives");
        let dist = (w.units.pos_x[i] - gx).hypot(w.units.pos_z[i] - gz);
        assert!(
            dist < 8.5,
            "unit {id} is still {dist:.1} tiles from ({gx:.1}, {gz:.1})"
        );
    }
}

#[test]
fn derricks_stand_on_level_pads_and_every_size_runs() {
    use crate::abi::{RenderSnapshotBuffer, HDR_MAP_HEIGHT, HDR_MAP_WIDTH};

    for size in MAP_SIZES {
        for (name, mut w) in worlds(size) {
            for i in 0..w.buildings.len() {
                if w.buildings.kind[i] != BuildingKind::OilDerrick as u8 {
                    continue;
                }
                let (x, z) = (w.buildings.pos_x[i], w.buildings.pos_z[i]);
                let corners = [
                    (-2.0, -2.0),
                    (2.0, -2.0),
                    (-2.0, 2.0),
                    (2.0, 2.0),
                    (0.0, 0.0),
                ];
                let heights = corners.map(|(ox, oz)| w.terrain.sample_height(x + ox, z + oz));
                let (min, max) = heights
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(lo, hi), &h| (lo.min(h), hi.max(h)));
                assert!(
                    max - min < 0.08,
                    "{name}: derrick pad at ({x}, {z}) is not level"
                );
            }

            let engineer = w.units.ids[0];
            w.apply_player_command(PlayerCommand::Move {
                player_id: 0,
                unit_ids: vec![engineer],
                x: size as f32 * 0.5,
                z: size as f32 * 0.5,
                shift_queue: false,
            });
            for _ in 0..15 {
                w.step();
            }
            let mut snap = RenderSnapshotBuffer::new(256, 128, 128, 256);
            snap.write_from_world(&w, 0.0);
            assert_eq!(snap.header[HDR_MAP_WIDTH], size);
            assert_eq!(snap.header[HDR_MAP_HEIGHT], size);
        }
    }
}

#[test]
fn starting_engineers_of_a_team_are_spread_out() {
    for size in MAP_SIZES {
        for map in MapId::ALL {
            for (players, teams) in [(4, 2), (6, 2), (16, 2), (32, 2), (8, 4), (32, 4)] {
                let mut config = MatchConfig::symmetric_sized(0, players, teams, size, size);
                config.map = map;
                config.layout = standard_layout(map, teams, size).map(Arc::new);
                let w = World::new_match(config);
                let name = format!("{}/{size}, {players} players, {teams} teams", map.id());
                let engineers: Vec<usize> = (0..w.units.len())
                    .filter(|&i| w.units.kind[i] == UnitKind::Engineer as u8)
                    .collect();
                assert_eq!(engineers.len(), players as usize, "{name}");
                // Up to seven fit at the full distance: one in the middle and a ring around it.
                let least = if players / teams <= 7 { 10.5 } else { 5.0 };
                for &a in &engineers {
                    let nearest = engineers
                        .iter()
                        .filter(|&&b| b != a && w.units.team[b] == w.units.team[a])
                        .map(|&b| {
                            let dx = w.units.pos_x[a] - w.units.pos_x[b];
                            let dz = w.units.pos_z[a] - w.units.pos_z[b];
                            (dx * dx + dz * dz).sqrt()
                        })
                        .fold(f32::MAX, f32::min);
                    assert!(nearest >= least, "{name}: {nearest} tiles apart");
                    let region =
                        &w.map_metadata.as_ref().unwrap().spawn_regions[w.units.team[a] as usize];
                    let dx = w.units.pos_x[a] - region.center_x;
                    let dz = w.units.pos_z[a] - region.center_z;
                    let out = (dx * dx + dz * dz).sqrt();
                    assert!(out <= region.radius + 2.0, "{name}: {out} tiles out");
                }
            }
        }
    }
}

#[test]
fn zero_ramp_crag_ridge_is_impassable_across_crest() {
    let crag = CliffRidge {
        x: 100.0,
        z: 100.0,
        rx: 12.0,
        rz: 8.0,
        angle_rad: 0.0,
        top_height: 4.0,
        ramp_angle_rad: None,
        extra_ramps: Vec::new(),
        polygon: Vec::new(),
        ramp_portals: Vec::new(),
        allow_spawn: false,
    };
    let (center_h, center_cliff) = crag.evaluate(100.0, 100.0);
    assert!(center_h > 3.5);
    assert!(center_cliff, "0-ramp crag center must be impassable");
    let (_, far_cliff) = crag.evaluate(120.0, 100.0);
    assert!(!far_cliff);
}

#[test]
fn multi_ramp_ellipse_allows_both_ramps_and_blocks_rim() {
    let hill = CliffRidge {
        x: 128.0,
        z: 128.0,
        rx: 20.0,
        rz: 20.0,
        angle_rad: 0.0,
        top_height: 3.6,
        ramp_angle_rad: Some(0.0),
        extra_ramps: vec![std::f32::consts::PI],
        polygon: Vec::new(),
        ramp_portals: Vec::new(),
        allow_spawn: false,
    };
    let (_, top_cliff) = hill.evaluate(128.0, 128.0);
    assert!(!top_cliff, "multi-ramp top should be walkable");
    for x in [128.0 + 18.0, 128.0 - 18.0] {
        let (_, on_ramp_cliff) = hill.evaluate(x, 128.0);
        assert!(!on_ramp_cliff, "ramp at x={x} should be passable");
    }
    for z in [128.0 + 18.0, 128.0 - 18.0] {
        let (_, rim_cliff) = hill.evaluate(128.0, z);
        assert!(rim_cliff, "non-ramp rim at z={z} should be impassable");
    }
}

#[test]
fn polygonal_plateau_with_ramp_portals_and_allow_spawn_elevates_base() {
    let mut layout = crate::proving_ground::layout();
    let [bx, bz] = layout.bases[0];
    let poly = vec![
        [bx - 22.0, bz - 16.0],
        [bx - 16.0, bz - 22.0],
        [bx + 16.0, bz - 22.0],
        [bx + 22.0, bz - 16.0],
        [bx + 22.0, bz + 16.0],
        [bx + 16.0, bz + 22.0],
        [bx - 16.0, bz + 22.0],
        [bx - 22.0, bz + 16.0],
    ];
    let ramp_a = [bx + 22.0, bz, 8.5];
    let ramp_b = [bx, bz - 22.0, 8.5];
    layout.cliffs.push(crate::map_layout::CliffEntry {
        c: [bx, bz],
        rx: 22.0,
        rz: 22.0,
        angle_rad: 0.0,
        top_height: 3.5,
        ramp_angle_rad: None,
        extra_ramps: Vec::new(),
        polygon: poly.clone(),
        ramp_portals: vec![ramp_a, ramp_b],
        allow_spawn: true,
    });
    assert_eq!(
        crate::map_layout::MapLayout::decode(&layout.encode()).unwrap(),
        layout
    );
    let (grid, _, _) = crate::map_layout::build(&layout);
    // Base center should be elevated and passable; off-road plateau ground is buildable
    assert!(
        grid.sample_height(bx, bz) > 4.0,
        "spawn plateau should be elevated, got {}",
        grid.sample_height(bx, bz)
    );
    assert!(grid.can_place_building(BuildingKind::Factory, bx - 8.0, bz + 8.0));
    // Non-ramp rim (south edge) should have impassable cliff cells
    let south_cliff =
        (17..=26).any(|dz| grid.cell_at_world(bx, bz + dz as f32) == TerrainCell::Cliff);
    assert!(
        south_cliff,
        "non-ramp edge of polygon plateau must be cliff"
    );
    // Both ramp portals should be passable for a Tank
    for [rx, rz, _] in [ramp_a, ramp_b] {
        assert!(
            grid.is_terrain_passable(UnitKind::Tank, rx, rz),
            "ramp portal ({rx}, {rz}) must be passable to Tanks"
        );
    }
}

#[test]
fn infantry_only_footbridge_and_shallow_ford_block_tanks_and_allow_foot_units() {
    let mut layout = crate::proving_ground::layout();
    // Convert the central bridge (128, 128) to an infantry-only footbridge and add a ford at (100, 100)
    layout.bridges[0].infantry_only = true;
    layout.bridges[0].width = 4.6;
    layout.fords.push(crate::map_layout::FordEntry {
        a: [93.0, 107.0],
        b: [107.0, 93.0],
        width: 7.0,
    });
    assert_eq!(
        crate::map_layout::MapLayout::decode(&layout.encode()).unwrap(),
        layout
    );
    let mut config = MatchConfig::symmetric(0, 2, 2);
    config.layout = Some(Arc::new(layout));
    let w = World::new_match(config);

    // Center footbridge (128, 128): passable to Infantry & Engineer, blocked to Tank
    assert!(w
        .terrain
        .is_terrain_passable(UnitKind::Infantry, 128.0, 128.0));
    assert!(w
        .terrain
        .is_terrain_passable(UnitKind::Engineer, 128.0, 128.0));
    assert!(!w.terrain.is_terrain_passable(UnitKind::Tank, 128.0, 128.0));

    // Shallow ford (100, 100): TerrainCell::Ford, slower for foot units, blocks Tanks & buildings
    assert_eq!(w.terrain.cell_at_world(100.0, 100.0), TerrainCell::Ford);
    assert!(w
        .terrain
        .is_terrain_passable(UnitKind::Infantry, 100.0, 100.0));
    assert!(w
        .terrain
        .is_terrain_passable(UnitKind::Engineer, 100.0, 100.0));
    assert!(!w.terrain.is_terrain_passable(UnitKind::Tank, 100.0, 100.0));
    assert!(!w
        .terrain
        .can_place_building(BuildingKind::Barracks, 100.0, 100.0));
    assert!(
        (TerrainCell::Ford.speed_multiplier(UnitKind::Infantry) - 0.72).abs() < 1e-4
            && (TerrainCell::Ford.speed_multiplier(UnitKind::Engineer) - 0.72).abs() < 1e-4
    );

    // Vehicle flank bridge (73, 73) remains passable to Tanks
    assert!(w.terrain.is_terrain_passable(UnitKind::Tank, 73.0, 73.0));
}

#[test]
fn destructible_bridge_collapse_drowning_repair_and_checkpoint() {
    let mut layout = crate::proving_ground::layout();
    layout.bridges[0].destructible = true;
    let mut config = MatchConfig::symmetric(0, 2, 2);
    config.layout = Some(Arc::new(layout));
    let mut w = World::new_match(config);

    // Find the spawned BuildingKind::Bridge entity for bridge index 0
    let bridge_bi = (0..w.buildings.len())
        .find(|&i| w.buildings.kind[i] == BuildingKind::Bridge as u8)
        .expect("destructible bridge entity must be spawned");
    let bridge_id = w.buildings.ids[bridge_bi];
    assert_eq!(w.buildings.look[bridge_bi], 0);
    assert!(
        w.terrain.building_occ.iter().all(|&id| id != bridge_id),
        "bridge must never stamp solid building_occ"
    );

    // Place a Tank right on the center bridge (will drown when collapsed) and 4 Tanks SW to destroy it
    let victim_id = w.spawn_match_unit(UnitKind::Tank, 1, 1, 128.0, 128.0, 0.0);
    let attackers: Vec<u32> = (0..4)
        .map(|k| {
            let offset = (k as f32 - 1.5) * 3.5;
            w.spawn_match_unit(
                UnitKind::Tank,
                0,
                0,
                104.0 + offset * 0.7,
                152.0 + offset * 0.7,
                -std::f32::consts::FRAC_PI_4,
            )
        })
        .collect();
    w.players[0].credits = 5000.0;
    w.refresh_spatial_and_fow();

    // Verify Tanks can cross before collapse
    assert!(w.terrain.is_terrain_passable(UnitKind::Tank, 128.0, 128.0));

    // Order Tanks to demolish the bridge
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: attackers.clone(),
        target_id: bridge_id,
        shift_queue: false,
    });
    for _ in 0..450 {
        w.step();
        if w.terrain.bridges[0].destroyed {
            break;
        }
    }
    assert!(
        w.terrain.bridges[0].destroyed,
        "bridge should be destroyed after sustained tank fire"
    );
    let bi_now = w
        .buildings
        .index_of(bridge_id)
        .expect("ruined bridge persists");
    assert_ne!(
        w.buildings.flags[bi_now] & crate::types::BLDG_FLAG_RUINED,
        0
    );
    assert_eq!(w.terrain.cell_at_world(128.0, 128.0), TerrainCell::Water);
    assert!(!w.terrain.is_terrain_passable(UnitKind::Tank, 128.0, 128.0));
    assert!(
        w.units.index_of(victim_id).is_none(),
        "unit standing on collapsing bridge span must drown"
    );

    // Checkpoint round-trip must preserve ruined bridge state
    let cp_bytes = w.to_checkpoint_bytes().unwrap();
    let mut restored = World::from_checkpoint_bytes(&cp_bytes).unwrap();
    assert!(restored.terrain.bridges[0].destroyed);
    assert!(!restored
        .terrain
        .is_terrain_passable(UnitKind::Tank, 128.0, 128.0));

    // Spawn an Engineer near the dry SW abutment and order it to reconstruct the ruined bridge
    let (a0, _a1) = restored.terrain.bridges[0].abutments();
    let (ex, ez) = restored.terrain.find_nearest_footprint_passable(
        UnitKind::Engineer,
        a0[0] - 4.0,
        a0[1] + 4.0,
        UnitKind::Engineer.footprint_clearance_margin(),
        8,
    );
    let eng_id = restored.spawn_match_unit(UnitKind::Engineer, 0, 0, ex, ez, 0.0);
    restored.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![eng_id],
        building_id: bridge_id,
        shift_queue: false,
    });
    for _ in 0..1600 {
        restored.step();
        if !restored.terrain.bridges[0].destroyed {
            break;
        }
    }
    assert!(
        !restored.terrain.bridges[0].destroyed,
        "engineer must fully reconstruct ruined bridge from abutment (hp={}/{}, flags={:#x}, eng={:?}, credits={})",
        restored.buildings.hp[restored.buildings.index_of(bridge_id).unwrap()],
        restored.buildings.max_hp[restored.buildings.index_of(bridge_id).unwrap()],
        restored.buildings.flags[restored.buildings.index_of(bridge_id).unwrap()],
        restored.units.index_of(eng_id).map(|ui| (
            restored.units.pos_x[ui],
            restored.units.pos_z[ui],
            restored.units.hp[ui],
            restored.units.order_queue[ui].front().copied(),
        )),
        restored.players[0].credits,
    );
    let bi_repaired = restored.buildings.index_of(bridge_id).unwrap();
    assert_eq!(
        restored.buildings.flags[bi_repaired] & crate::types::BLDG_FLAG_RUINED,
        0
    );
    assert!(restored
        .terrain
        .is_terrain_passable(UnitKind::Tank, 128.0, 128.0));
}

fn minimal_symmetric_layout(size: u32) -> crate::map_layout::MapLayout {
    let s = size as f32;
    crate::map_layout::MapLayout {
        generator_version: 0,
        map: MapId::Farmland,
        seed: 0,
        attempt: 0,
        teams: 2,
        size,
        bases: vec![[44.0, s - 44.0], [s - 44.0, 44.0]],
        hill_phase: 0.7,
        rivers: Vec::new(),
        bridges: Vec::new(),
        roads: Vec::new(),
        buildings: Vec::new(),
        forest_runs: Vec::new(),
        crop_runs: Default::default(),
        fields: Vec::new(),
        village: None,
        cliffs: Vec::new(),
        squares: Vec::new(),
        fords: Vec::new(),
        building_reach: Vec::new(),
    }
}

fn circular_moat(cx: f32, cz: f32, radius: f32, half_width: f32) -> Vec<[f32; 3]> {
    let steps = 32;
    (0..=steps)
        .map(|i| {
            let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
            [cx + a.cos() * radius, cz + a.sin() * radius, half_width]
        })
        .collect()
}

fn forest_annulus_runs(size: u32, cx: f32, cz: f32, inner_r: f32, outer_r: f32) -> Vec<[u32; 3]> {
    let mut runs = Vec::new();
    for z in 0..size {
        let mut x = 0;
        while x < size {
            let inside = |px: u32| {
                let d = (px as f32 + 0.5 - cx).hypot(z as f32 + 0.5 - cz);
                d >= inner_r && d <= outer_r
            };
            if inside(x) {
                let start = x;
                while x < size && inside(x) {
                    x += 1;
                }
                runs.push([z, start, x - start]);
            } else {
                x += 1;
            }
        }
    }
    runs
}

#[test]
fn map_check_infantry_and_air_reachability_overrides() {
    use crate::map_layout::{BuildingEntry, MapLayout, Reachability};

    // 1. Forest-locked derricks fail Tank reachability and pass Infantry reachability.
    let mut forest_layout = minimal_symmetric_layout(256);
    forest_layout.buildings = vec![
        BuildingEntry::new(BuildingKind::OilDerrick, 128.0 - 40.0, 128.0 + 40.0),
        BuildingEntry::new(BuildingKind::OilDerrick, 128.0 + 40.0, 128.0 - 40.0),
    ];
    forest_layout
        .forest_runs
        .extend(forest_annulus_runs(256, 88.0, 168.0, 8.0, 16.0));
    forest_layout
        .forest_runs
        .extend(forest_annulus_runs(256, 168.0, 88.0, 8.0, 16.0));
    assert!(
        crate::map_check::measure(&forest_layout).is_err(),
        "forest-locked derrick must fail default Tank reachability"
    );
    forest_layout.building_reach = vec![(0, Reachability::Infantry), (1, Reachability::Infantry)];
    assert_eq!(
        MapLayout::decode(&forest_layout.encode()).unwrap(),
        forest_layout
    );
    assert!(
        crate::map_check::measure(&forest_layout).is_ok(),
        "forest-locked derrick must pass Infantry reachability: {:?}",
        crate::map_check::measure(&forest_layout)
    );

    // 2. Asymmetric building_reach fails symmetry check.
    let mut asym = forest_layout.clone();
    asym.building_reach = vec![(0, Reachability::Infantry)];
    let asym_err = crate::map_check::measure(&asym).unwrap_err();
    assert!(
        asym_err.contains("asymmetric reachability"),
        "expected asymmetric reachability error, got: {asym_err}"
    );

    // 3. Moat-island derricks fail Tank/Infantry, pass Air with landing room, fail Air if cramped.
    let mut air_layout = minimal_symmetric_layout(256);
    air_layout.buildings = vec![
        BuildingEntry::new(BuildingKind::OilDerrick, 42.0, 42.0),
        BuildingEntry::new(BuildingKind::OilDerrick, 214.0, 214.0),
    ];
    air_layout.rivers = vec![
        circular_moat(42.0, 42.0, 22.0, 5.5),
        circular_moat(214.0, 214.0, 22.0, 5.5),
    ];
    assert!(crate::map_check::measure(&air_layout).is_err());
    air_layout.building_reach = vec![(0, Reachability::Infantry), (1, Reachability::Infantry)];
    assert!(crate::map_check::measure(&air_layout).is_err());
    air_layout.building_reach = vec![(0, Reachability::Air), (1, Reachability::Air)];
    assert!(
        crate::map_check::measure(&air_layout).is_ok(),
        "island derrick with landing room must pass Air reachability: {:?}",
        crate::map_check::measure(&air_layout)
    );

    // Cramped island: moat hugs the derrick walls, leaving no Helicopter landing pad.
    let mut cramped = minimal_symmetric_layout(256);
    cramped.buildings = vec![
        BuildingEntry::new(BuildingKind::OilDerrick, 42.0, 42.0),
        BuildingEntry::new(BuildingKind::OilDerrick, 214.0, 214.0),
    ];
    cramped.rivers = vec![
        circular_moat(42.0, 42.0, 14.0, 10.0),
        circular_moat(214.0, 214.0, 14.0, 10.0),
    ];
    cramped.building_reach = vec![(0, Reachability::Air), (1, Reachability::Air)];
    let cramped_err = crate::map_check::measure(&cramped).unwrap_err();
    assert!(
        cramped_err.contains("no way to OilDerrick"),
        "cramped Air island must fail landing check, got: {cramped_err}"
    );

    // 4. validate() rejects out-of-bounds and duplicate building_reach indices.
    let mut bad_idx = forest_layout.clone();
    bad_idx.building_reach = vec![(9, Reachability::Air)];
    assert!(MapLayout::decode(&bad_idx.encode()).is_err());
    let mut dup_idx = forest_layout;
    dup_idx.building_reach = vec![(0, Reachability::Infantry), (0, Reachability::Air)];
    assert!(MapLayout::decode(&dup_idx.encode()).is_err());
}
