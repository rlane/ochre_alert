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
            // Water is drawn at 0.28; shallow Ford edges intentionally blend below water.
            if grid.cells[i] == TerrainCell::Water as u8 {
                assert!(height < 0.26, "{name}: water tile {i} at height {height}");
            } else if sdf >= 0.0 && grid.cells[i] != TerrainCell::Ford as u8 {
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
                    if b.infantry_only {
                        assert!(
                            w.terrain.is_terrain_passable(UnitKind::Infantry, x, z),
                            "{name}: footbridge deck at ({x:.1}, {z:.1}) stops Infantry"
                        );
                        if (3..=7).contains(&step) && across.abs() <= 0.2 {
                            assert!(
                                !w.terrain.is_terrain_passable(UnitKind::Tank, x, z),
                                "{name}: footbridge span at ({x:.1}, {z:.1}) allows a Tank"
                            );
                        }
                    } else {
                        assert!(
                            w.terrain.is_terrain_passable(UnitKind::Tank, x, z),
                            "{name}: deck at ({x:.1}, {z:.1}) stops a Tank"
                        );
                    }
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
        flat_top: false,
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
        flat_top: false,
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
        flat_top: false,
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
        (TerrainCell::Ford.speed_multiplier(UnitKind::Infantry) - 0.45).abs() < 1e-4
            && (TerrainCell::Ford.speed_multiplier(UnitKind::Engineer) - 0.45).abs() < 1e-4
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

    // Spawn an Engineer near the dry SW abutment at 0 credits and confirm repair is free & timed
    restored.players[0].credits = 0.0;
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
    for _ in 0..200 {
        restored.step();
    }
    assert!(
        restored.terrain.bridges[0].destroyed,
        "ruined bridge repair must take meaningful time (still ruined after 10s)"
    );
    let mut repaired_ticks = 200u32;
    for _ in 0..900 {
        restored.step();
        repaired_ticks += 1;
        if !restored.terrain.bridges[0].destroyed {
            break;
        }
    }
    assert!(
        !restored.terrain.bridges[0].destroyed,
        "engineer must fully reconstruct ruined bridge from abutment at 0 credits (ticks={repaired_ticks}, hp={}/{}, flags={:#x}, eng={:?}, credits={})",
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
    assert!(
        restored.players[0].credits >= 100.0,
        "free bridge repair must not deduct credits (got {})",
        restored.players[0].credits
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
        ocean_base: false,
        water_bodies: Vec::new(),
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

#[test]
fn terrain_mechanics_scenario_exercises_all_four_mechanics() {
    let mut w = World::new_scenario("terrain_mechanics").unwrap();

    // 1. Polygonal elevated spawn plateau: Tank can drive out through both ramp portals.
    assert!(w.terrain.sample_height(44.0, 212.0) > 3.5);
    assert!(w.terrain.is_terrain_passable(UnitKind::Tank, 44.0, 182.0));
    assert!(w.terrain.is_terrain_passable(UnitKind::Tank, 74.0, 212.0));
    let plateau_tank_n = w.spawn_match_unit(UnitKind::Tank, 0, 0, 44.0, 204.0, 0.0);
    let plateau_tank_e = w.spawn_match_unit(UnitKind::Tank, 0, 0, 52.0, 212.0, 0.0);
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![plateau_tank_n],
        x: 44.0,
        z: 170.0,
        shift_queue: false,
    });
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![plateau_tank_e],
        x: 88.0,
        z: 212.0,
        shift_queue: false,
    });
    for _ in 0..320 {
        w.step();
    }
    let tn_z = w.units.pos_z[w.units.index_of(plateau_tank_n).unwrap()];
    let te_x = w.units.pos_x[w.units.index_of(plateau_tank_e).unwrap()];
    assert!(
        tn_z < 178.0,
        "tank should descend north plateau ramp, got z={tn_z}"
    );
    assert!(
        te_x > 78.0,
        "tank should descend east plateau ramp, got x={te_x}"
    );

    // 2. Footbridge (128, 128) and shallow ford (184, 184) allow Infantry and block Tanks.
    assert!(w
        .terrain
        .is_terrain_passable(UnitKind::Infantry, 128.0, 128.0));
    assert!(!w.terrain.is_terrain_passable(UnitKind::Tank, 128.0, 128.0));
    assert_eq!(w.terrain.cell_at_world(184.0, 184.0), TerrainCell::Ford);
    assert!(w
        .terrain
        .is_terrain_passable(UnitKind::Infantry, 184.0, 184.0));
    assert!(!w.terrain.is_terrain_passable(UnitKind::Tank, 184.0, 184.0));
    let ford_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 173.0, 195.0, 0.0);
    let foot_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 117.0, 139.0, 0.0);
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![ford_inf],
        x: 196.0,
        z: 172.0,
        shift_queue: false,
    });
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![foot_inf],
        x: 139.0,
        z: 117.0,
        shift_queue: false,
    });
    for _ in 0..420 {
        w.step();
    }
    let fi_i = w.units.index_of(ford_inf).unwrap();
    let bi_i = w.units.index_of(foot_inf).unwrap();
    assert!(
        w.units.pos_x[fi_i] > 186.0 && w.units.pos_z[fi_i] < 182.0,
        "infantry should cross shallow ford, got ({}, {})",
        w.units.pos_x[fi_i],
        w.units.pos_z[fi_i]
    );
    assert!(
        w.units.pos_x[bi_i] > 130.0 && w.units.pos_z[bi_i] < 126.0,
        "infantry should cross footbridge, got ({}, {})",
        w.units.pos_x[bi_i],
        w.units.pos_z[bi_i]
    );

    // 3. Destructible vehicle bridge (98, 98): Tanks demolish it, Engineer repairs it from dry abutment.
    let bridge0_id = (0..w.buildings.len())
        .find(|&i| w.buildings.kind[i] == BuildingKind::Bridge as u8 && w.buildings.look[i] == 0)
        .map(|i| w.buildings.ids[i])
        .expect("bridge 0 entity must exist");
    let demo_tanks: Vec<u32> = (0..w.units.len())
        .filter(|&i| {
            w.units.owner[i] == 0
                && w.units.kind[i] == UnitKind::Tank as u8
                && (w.units.pos_x[i] - 84.0).hypot(w.units.pos_z[i] - 116.0) < 12.0
        })
        .map(|i| w.units.ids[i])
        .collect();
    assert!(
        demo_tanks.len() >= 3,
        "expected demo tanks near (98, 98) bridge"
    );
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: demo_tanks,
        target_id: bridge0_id,
        shift_queue: false,
    });
    for _ in 0..1400 {
        w.step();
        if w.terrain.bridges[0].destroyed {
            break;
        }
    }
    assert!(
        w.terrain.bridges[0].destroyed,
        "tanks must destroy bridge 0"
    );
    assert_eq!(w.terrain.cell_at_world(98.0, 98.0), TerrainCell::Water);
    assert!(!w.terrain.is_terrain_passable(UnitKind::Tank, 98.0, 98.0));

    let (a0, _) = w.terrain.bridges[0].abutments();
    let (ex, ez) = w.terrain.find_nearest_footprint_passable(
        UnitKind::Engineer,
        a0[0] - 4.0,
        a0[1] + 4.0,
        UnitKind::Engineer.footprint_clearance_margin(),
        8,
    );
    let repair_eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, ex, ez, 0.0);
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![repair_eng],
        building_id: bridge0_id,
        shift_queue: false,
    });
    for _ in 0..1600 {
        w.step();
        if !w.terrain.bridges[0].destroyed {
            break;
        }
    }
    assert!(
        !w.terrain.bridges[0].destroyed,
        "engineer must repair bridge 0"
    );
    assert!(w.terrain.is_terrain_passable(UnitKind::Tank, 98.0, 98.0));

    // 4. Helicopter loads Engineer, flies over circular moat, lands on (38, 120) island,
    //    unloads, and captures the Air-only Oil Derrick.
    let island_derrick_idx = (0..w.buildings.len())
        .find(|&i| {
            w.buildings.kind[i] == BuildingKind::OilDerrick as u8
                && (w.buildings.pos_x[i] - 38.0).hypot(w.buildings.pos_z[i] - 120.0) < 2.0
        })
        .expect("island air derrick must exist");
    let island_derrick_id = w.buildings.ids[island_derrick_idx];
    let (hx, hz) = (44.0, 180.0);
    let heli_id = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, hx, hz, 0.0);
    let air_eng_id = w.spawn_match_unit(UnitKind::Engineer, 0, 0, hx + 2.0, hz, 0.0);
    w.apply_player_command(PlayerCommand::LoadTransport {
        player_id: 0,
        unit_ids: vec![air_eng_id],
        target_id: heli_id,
        shift_queue: false,
    });
    let mut boarded = false;
    for _ in 0..600 {
        w.step();
        if let Some(ei) = w.units.index_of(air_eng_id) {
            if w.units.flags[ei] & UNIT_FLAG_DOCKED != 0 {
                boarded = true;
                break;
            }
        }
    }
    assert!(boarded, "engineer must board helicopter");

    w.apply_player_command(PlayerCommand::UnloadTransport {
        player_id: 0,
        unit_ids: vec![heli_id],
        here: false,
        x: 45.0,
        z: 120.0,
        shift_queue: false,
    });
    let mut landed = false;
    for _ in 0..900 {
        w.step();
        if let Some(ei) = w.units.index_of(air_eng_id) {
            if w.units.flags[ei] & UNIT_FLAG_DOCKED == 0 {
                landed = true;
                break;
            }
        }
    }
    assert!(
        landed,
        "helicopter must land and unload engineer on moat island"
    );
    let ei = w.units.index_of(air_eng_id).unwrap();
    assert!(
        (w.units.pos_x[ei] - 38.0).hypot(w.units.pos_z[ei] - 120.0) < 18.0,
        "unloaded engineer must stand on the moat island, got ({}, {})",
        w.units.pos_x[ei],
        w.units.pos_z[ei]
    );

    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![air_eng_id],
        building_id: island_derrick_id,
        shift_queue: false,
    });
    for _ in 0..200 {
        w.step();
        if w.buildings.flags[island_derrick_idx] & crate::types::BLDG_FLAG_CAPTURING != 0 {
            break;
        }
    }
    assert_ne!(
        w.buildings.flags[island_derrick_idx] & crate::types::BLDG_FLAG_CAPTURING,
        0,
        "engineer on moat island should capture Air-only Oil Derrick"
    );
}

#[test]
fn timberline_standard_layout_has_destructible_bridges_fords_and_forest_locked_derricks() {
    use crate::map_check::{distances, open_tiles_for};
    use crate::map_layout::Reachability;

    let layout = standard_layout(MapId::Timberline, 2, MAP_SIZE_MEDIUM).unwrap();
    crate::map_check::check(&layout)
        .unwrap_or_else(|e| panic!("timberline 2t 256 failed map_check: {e}"));
    assert!(
        layout.bridges.len() >= 3 && layout.bridges.iter().all(|b| b.destructible),
        "timberline bridges must be destructible"
    );
    assert!(
        layout.fords.len() >= 2,
        "timberline must include shallow fords"
    );

    let (grid, meta, _) = crate::map_layout::build(&layout);
    let side = grid.width;
    let tile = |x: f32, z: f32| (z as u32 * side + x as u32) as usize;
    let base = &meta.spawn_regions[0];
    let tank_r = UnitKind::Tank.radius() + UnitKind::Tank.footprint_clearance_margin();
    let inf_r = UnitKind::Infantry.radius() + UnitKind::Infantry.footprint_clearance_margin();
    let tank_dist = distances(
        &open_tiles_for(&grid, tank_r, NavLayer::Tank),
        side,
        tile(base.center_x, base.center_z),
    );
    let inf_dist = distances(
        &open_tiles_for(&grid, inf_r, NavLayer::Infantry),
        side,
        tile(base.center_x, base.center_z),
    );

    // Every ford midpoint must be TerrainCell::Ford (Infantry OK, Tank blocked).
    for f in &layout.fords {
        let (mx, mz) = ((f.a[0] + f.b[0]) * 0.5, (f.a[1] + f.b[1]) * 0.5);
        assert_eq!(grid.cell_at_world(mx, mz), TerrainCell::Ford);
        assert!(grid.is_terrain_passable(UnitKind::Infantry, mx, mz));
        assert!(!grid.is_terrain_passable(UnitKind::Tank, mx, mz));
    }

    // Forest-locked Infantry derricks must be unreachable by Tank and reachable by Infantry.
    let mut inf_count = 0;
    for (bi, b) in meta.civilian_buildings.iter().enumerate() {
        if layout.reachability_of(bi) != Reachability::Infantry {
            continue;
        }
        inf_count += 1;
        let near = |dist_map: &[u32]| {
            let r = 5i32;
            (-r..=r)
                .flat_map(|dz| (-r..=r).map(move |dx| (b.x as i32 + dx, b.z as i32 + dz)))
                .filter(|&(x, z)| grid.in_bounds(x, z))
                .map(|(x, z)| dist_map[grid.index(x as u32, z as u32)])
                .min()
                .unwrap_or(u32::MAX)
        };
        assert_eq!(
            near(&tank_dist),
            u32::MAX,
            "infantry-only derrick at ({}, {}) must be sealed from Tanks",
            b.x,
            b.z
        );
        assert_ne!(
            near(&inf_dist),
            u32::MAX,
            "infantry-only derrick at ({}, {}) must be reachable by Infantry",
            b.x,
            b.z
        );
    }
    assert_eq!(inf_count, 2, "expected 2 infantry-only derricks on 2t 256");
}

#[test]
fn high_rim_basin_standard_layout_has_elevated_dual_ramp_plateaus_and_exposed_central_bowl() {
    let layout = standard_layout(MapId::HighRimBasin, 2, MAP_SIZE_MEDIUM).unwrap();
    crate::map_check::check(&layout)
        .unwrap_or_else(|e| panic!("high_rim_basin 2t 256 failed map_check: {e}"));

    let (grid, meta, _) = crate::map_layout::build(&layout);
    let mid = MAP_SIZE_MEDIUM as f32 * 0.5;

    // Both spawn bases must sit on elevated dual-ramp polygonal plateaus (`allow_spawn: true`).
    let spawn_plateaus: Vec<_> = layout.cliffs.iter().filter(|c| c.allow_spawn).collect();
    assert_eq!(spawn_plateaus.len(), 2);
    for (ti, region) in meta.spawn_regions.iter().enumerate() {
        let h = grid.sample_height(region.center_x, region.center_z);
        assert!(h > 3.5, "team {ti} spawn plateau must be elevated, got {h}");
    }
    for p in spawn_plateaus {
        assert_eq!(
            p.ramp_portals.len(),
            2,
            "each spawn plateau must expose 2 ramp portals"
        );
        for &[rx, rz, _] in &p.ramp_portals {
            assert!(
                grid.is_terrain_passable(UnitKind::Tank, rx, rz),
                "ramp portal ({rx}, {rz}) must be Tank-passable"
            );
        }
    }

    // Exposed central bowl: ZERO forest tiles inside r <= 36 of map center.
    let mut forest_in_bowl = 0usize;
    for z in 0..grid.height {
        for x in 0..grid.width {
            let d = (x as f32 + 0.5 - mid).hypot(z as f32 + 0.5 - mid);
            if d <= 36.0 && grid.cell_at(x, z) == TerrainCell::Forest {
                forest_in_bowl += 1;
            }
        }
    }
    assert_eq!(
        forest_in_bowl, 0,
        "central bowl must be completely free of forest cover"
    );

    // Rich exposed center: >= 4 Oil Derricks clustered inside the central bowl.
    let central_derricks = meta
        .civilian_buildings
        .iter()
        .filter(|b| b.kind.is_oil_derrick() && (b.x - mid).hypot(b.z - mid) <= 44.0)
        .count();
    assert!(
        central_derricks >= 4,
        "expected >= 4 central bowl oil derricks on 2t 256, got {central_derricks}"
    );
}

#[test]
fn timberline_highway_roads_align_with_bridges() {
    use crate::map_features::RoadKind;

    let max_angle_rad = 1.0_f32.to_radians();
    let min_cos = max_angle_rad.cos();
    let max_perp_offset = 0.15_f32;

    for teams in [2u8, 3, 4] {
        for size in [192u32, 256, 320, 384] {
            let layout = standard_layout(MapId::Timberline, teams, size)
                .unwrap_or_else(|| panic!("missing timberline {teams}t {size} standard layout"));
            let vehicle_bridges: Vec<_> =
                layout.bridges.iter().filter(|b| !b.infantry_only).collect();
            assert!(
                !vehicle_bridges.is_empty(),
                "timberline {teams}t {size}: expected at least one vehicle bridge"
            );
            for (bi, b) in vehicle_bridges.iter().enumerate() {
                let cx = (b.a[0] + b.b[0]) * 0.5;
                let cz = (b.a[1] + b.b[1]) * 0.5;
                let len = (b.b[0] - b.a[0]).hypot(b.b[1] - b.a[1]);
                assert!(
                    len > 1.0,
                    "timberline {teams}t {size} bridge {bi} too short"
                );
                let fx = (b.b[0] - b.a[0]) / len;
                let fz = (b.b[1] - b.a[1]) / len;
                let mut crossing_segs = 0usize;
                for road in &layout.roads {
                    if road.kind != RoadKind::Highway {
                        continue;
                    }
                    for pair in road.points.windows(2) {
                        let [p, q] = [pair[0], pair[1]];
                        let mx = (p[0] + q[0]) * 0.5;
                        let mz = (p[1] + q[1]) * 0.5;
                        if (mx - cx).hypot(mz - cz) >= len * 0.55 {
                            continue;
                        }
                        let rl = (q[0] - p[0]).hypot(q[1] - p[1]);
                        if rl < 1e-4 {
                            continue;
                        }
                        crossing_segs += 1;
                        let rx = (q[0] - p[0]) / rl;
                        let rz = (q[1] - p[1]) / rl;
                        let abs_dot = (fx * rx + fz * rz).abs().min(1.0);
                        let perp = ((mx - cx) * -fz + (mz - cz) * fx).abs();
                        assert!(
                            abs_dot >= min_cos,
                            "timberline {teams}t {size} bridge {bi}: angle error {:.3}° exceeds 1.0°",
                            abs_dot.acos().to_degrees()
                        );
                        assert!(
                            perp <= max_perp_offset,
                            "timberline {teams}t {size} bridge {bi}: perp offset {perp:.3}m exceeds {max_perp_offset}m"
                        );
                    }
                }
                assert!(
                    crossing_segs >= 1,
                    "timberline {teams}t {size} bridge {bi}: no Highway segment crosses deck"
                );
            }
        }
    }
}

#[test]
fn great_lake_water_share_bridges_alignment_outer_shore_and_air_islets() {
    use crate::map_check::{distances, open_tiles_for};
    use crate::map_features::RoadKind;
    use crate::map_layout::Reachability;

    let max_angle_rad = 1.0_f32.to_radians();
    let min_cos = max_angle_rad.cos();
    let max_perp_offset = 0.15_f32;

    for teams in [2u8, 3, 4] {
        for size in [192u32, 256, 320, 384] {
            let layout = standard_layout(MapId::GreatLake, teams, size)
                .unwrap_or_else(|| panic!("missing great_lake {teams}t {size} standard layout"));
            crate::map_check::check(&layout)
                .unwrap_or_else(|e| panic!("great_lake {teams}t {size} failed map_check: {e}"));

            let (mut grid, meta, _) = crate::map_layout::build(&layout);
            let total_tiles = (size * size) as f32;
            let water_tiles = grid
                .cells
                .iter()
                .filter(|&&c| c == TerrainCell::Water as u8)
                .count() as f32;
            let bridge_tiles = grid
                .cells
                .iter()
                .filter(|&&c| c == TerrainCell::Bridge as u8)
                .count() as f32;
            let water_share = (water_tiles + bridge_tiles) / total_tiles;
            let pure_water_share = water_tiles / total_tiles;
            eprintln!(
                "great_lake {teams}t {size}: water={:.1}% (incl bridges={:.1}%), bridges={}, cliffs={}, fields={}",
                pure_water_share * 100.0,
                water_share * 100.0,
                layout.bridges.len(),
                layout.cliffs.len(),
                layout.fields.len(),
            );
            assert!(
                (0.32..=0.45).contains(&water_share),
                "great_lake {teams}t {size}: lake water share {:.1}% (pure {:.1}%) outside target 32..45%",
                water_share * 100.0,
                pure_water_share * 100.0
            );

            // Bridge counts: 4 twin destructible spans on 2T, 3 on 3T, 4 on 4T.
            let expected_bridges = if teams == 2 { 4 } else { usize::from(teams) };
            assert_eq!(
                layout.bridges.len(),
                expected_bridges,
                "great_lake {teams}t {size}: bridge count mismatch"
            );
            assert!(
                layout
                    .bridges
                    .iter()
                    .all(|b| b.destructible && !b.infantry_only),
                "great_lake {teams}t {size}: all bridges must be destructible vehicle spans"
            );

            // Collinear road-bridge joins (<= 1.0°, <= 0.15m perpendicular offset).
            for (bi, b) in layout.bridges.iter().enumerate() {
                let cx = (b.a[0] + b.b[0]) * 0.5;
                let cz = (b.a[1] + b.b[1]) * 0.5;
                let len = (b.b[0] - b.a[0]).hypot(b.b[1] - b.a[1]);
                assert!(
                    len > 15.0,
                    "great_lake {teams}t {size} bridge {bi} too short ({len:.1})"
                );
                let fx = (b.b[0] - b.a[0]) / len;
                let fz = (b.b[1] - b.a[1]) / len;
                let mut crossing_segs = 0usize;
                for road in &layout.roads {
                    if road.kind != RoadKind::Highway {
                        continue;
                    }
                    for pair in road.points.windows(2) {
                        let [p, q] = [pair[0], pair[1]];
                        let (vx, vz) = (q[0] - p[0], q[1] - p[1]);
                        let rl = vx.hypot(vz);
                        if rl < 1e-4 {
                            continue;
                        }
                        // Closest point on road segment to bridge center.
                        let t = (((cx - p[0]) * vx + (cz - p[1]) * vz) / (rl * rl)).clamp(0.0, 1.0);
                        let px = p[0] + vx * t;
                        let pz = p[1] + vz * t;
                        if (px - cx).hypot(pz - cz) >= 3.0 {
                            continue;
                        }
                        crossing_segs += 1;
                        let rx = vx / rl;
                        let rz = vz / rl;
                        let abs_dot = (fx * rx + fz * rz).abs().min(1.0);
                        let perp = ((px - cx) * -fz + (pz - cz) * fx).abs();
                        assert!(
                            abs_dot >= min_cos,
                            "great_lake {teams}t {size} bridge {bi}: angle error {:.3}° exceeds 1.0°",
                            abs_dot.acos().to_degrees()
                        );
                        assert!(
                            perp <= max_perp_offset,
                            "great_lake {teams}t {size} bridge {bi}: perp offset {perp:.3}m exceeds {max_perp_offset}m"
                        );
                    }
                }
                assert!(
                    crossing_segs >= 1,
                    "great_lake {teams}t {size} bridge {bi}: no Highway segment crosses deck"
                );
            }

            // Air-only offshore islet derricks: Tank/Infantry-unreachable, Air-reachable.
            let side = grid.width;
            let tile = |x: f32, z: f32| (z as u32 * side + x as u32) as usize;
            let b0 = &meta.spawn_regions[0];
            let tank_r = UnitKind::Tank.radius() + UnitKind::Tank.footprint_clearance_margin();
            let inf_r =
                UnitKind::Infantry.radius() + UnitKind::Infantry.footprint_clearance_margin();
            let tank_dist = distances(
                &open_tiles_for(&grid, tank_r, NavLayer::Tank),
                side,
                tile(b0.center_x, b0.center_z),
            );
            let inf_dist = distances(
                &open_tiles_for(&grid, inf_r, NavLayer::Infantry),
                side,
                tile(b0.center_x, b0.center_z),
            );
            let mut air_count = 0usize;
            for (bi, b) in meta.civilian_buildings.iter().enumerate() {
                if layout.reachability_of(bi) != Reachability::Air {
                    continue;
                }
                assert!(
                    b.kind.is_oil_derrick(),
                    "great_lake {teams}t {size}: non-derrick Air override"
                );
                air_count += 1;
                let near = |dist_map: &[u32]| {
                    let r = 5i32;
                    (-r..=r)
                        .flat_map(|dz| (-r..=r).map(move |dx| (b.x as i32 + dx, b.z as i32 + dz)))
                        .filter(|&(x, z)| grid.in_bounds(x, z))
                        .map(|(x, z)| dist_map[grid.index(x as u32, z as u32)])
                        .min()
                        .unwrap_or(u32::MAX)
                };
                assert_eq!(
                    near(&tank_dist),
                    u32::MAX,
                    "great_lake {teams}t {size}: Air islet derrick at ({}, {}) must be Tank-unreachable",
                    b.x,
                    b.z
                );
                assert_eq!(
                    near(&inf_dist),
                    u32::MAX,
                    "great_lake {teams}t {size}: Air islet derrick at ({}, {}) must be Infantry-unreachable",
                    b.x,
                    b.z
                );
            }
            let expected_air = if teams == 2 || size >= 256 {
                usize::from(teams)
            } else {
                0
            };
            assert_eq!(
                air_count, expected_air,
                "great_lake {teams}t {size}: Air islet derrick count mismatch"
            );

            // Outer-shore Tank route MUST survive even when EVERY bridge is destroyed!
            for bi in 0..grid.bridges.len() {
                grid.set_bridge_destroyed(bi, true);
            }
            let shore_dist = distances(
                &open_tiles_for(&grid, tank_r, NavLayer::Tank),
                side,
                tile(b0.center_x, b0.center_z),
            );
            for (ti, region) in meta.spawn_regions.iter().enumerate().skip(1) {
                assert_ne!(
                    shore_dist[tile(region.center_x, region.center_z)],
                    u32::MAX,
                    "great_lake {teams}t {size}: team 0 must still have an unbroken outer-shore Tank route to team {ti} when all bridges are collapsed"
                );
            }
        }
    }
}

#[test]
fn lake_and_dry_island_sdf_and_destructible_bridge_work_end_to_end() {
    use crate::map_layout::{BridgeEntry, BuildingEntry, Reachability, WaterBodyEntry};
    use crate::types::{MatchConfig, PlayerCommand, UnitKind};
    use std::sync::Arc;

    let mut layout = minimal_symmetric_layout(256);
    // Massive central elliptical lake with a dry central island and two Air-only islets
    layout.water_bodies = vec![
        WaterBodyEntry {
            c: [128.0, 128.0],
            rx: 72.0,
            rz: 62.0,
            angle_rad: 0.0,
            polygon: Vec::new(),
            is_island: false,
        },
        WaterBodyEntry {
            c: [128.0, 128.0],
            rx: 22.0,
            rz: 22.0,
            angle_rad: 0.0,
            polygon: Vec::new(),
            is_island: true,
        },
        WaterBodyEntry {
            c: [88.0, 112.0],
            rx: 12.0,
            rz: 12.0,
            angle_rad: 0.0,
            polygon: Vec::new(),
            is_island: true,
        },
        WaterBodyEntry {
            c: [168.0, 144.0],
            rx: 12.0,
            rz: 12.0,
            angle_rad: 0.0,
            polygon: Vec::new(),
            is_island: true,
        },
    ];
    // Destructible causeway linking west shore (x=54) to central island (x=108), and symmetric east copy
    layout.bridges = vec![
        BridgeEntry {
            a: [54.0, 128.0],
            b: [108.0, 128.0],
            width: 10.0,
            ramp_len: 3.2,
            infantry_only: false,
            destructible: true,
        },
        BridgeEntry {
            a: [202.0, 128.0],
            b: [148.0, 128.0],
            width: 10.0,
            ramp_len: 3.2,
            infantry_only: false,
            destructible: true,
        },
    ];
    layout.buildings = vec![
        BuildingEntry::new(BuildingKind::OilDerrick, 122.0, 128.0),
        BuildingEntry::new(BuildingKind::OilDerrick, 134.0, 128.0),
        BuildingEntry::new(BuildingKind::OilDerrick, 88.0, 112.0),
        BuildingEntry::new(BuildingKind::OilDerrick, 168.0, 144.0),
    ];
    layout.building_reach = vec![(2, Reachability::Air), (3, Reachability::Air)];

    // Roundtrip encode/decode preserves water_bodies
    assert_eq!(
        crate::map_layout::MapLayout::decode(&layout.encode()).unwrap(),
        layout
    );

    let (grid, meta, features) = crate::map_layout::build(&layout);
    assert!(features.has_water());
    // Open lake water has negative SDF & Water cell; dry central island has positive SDF & Open cell
    assert!(grid.sample_river_sdf(128.0, 82.0) < -10.0);
    assert_eq!(grid.cell_at_world(128.0, 82.0), TerrainCell::Water);
    assert!(grid.sample_river_sdf(128.0, 128.0) > 15.0);
    assert_eq!(grid.cell_at_world(128.0, 128.0), TerrainCell::Open);
    assert!(grid.is_terrain_passable(UnitKind::Tank, 128.0, 128.0));
    // Air-only islet is dry and buildable
    assert!(grid.sample_river_sdf(88.0, 112.0) > 8.0);
    // Bridge deck over open lake is passable to Tanks while intact
    assert!(grid.is_terrain_passable(UnitKind::Tank, 80.0, 128.0));

    // Fast AABB-culled water SDF sampler matches exact sample_river_sdf everywhere
    let river_bounds = features.river_bounds();
    let body_bounds = features.water_body_bounds();
    let mut nearest = 0;
    for iz in (0..256).step_by(7) {
        for ix in (0..256).step_by(7) {
            let (x, z) = (ix as f32 + 0.5, iz as f32 + 0.5);
            let exact = features.sample_river_sdf(x, z);
            let near =
                features.sample_water_sdf_near(&river_bounds, &body_bounds, &mut nearest, x, z);
            assert!(
                (exact - near).abs() < 1e-5,
                "SDF mismatch at ({x}, {z}): exact={exact}, near={near}"
            );
        }
    }

    // Checkpoint restore rebuilds river_sdf identically
    let mut restored_grid = grid.clone();
    restored_grid.river_sdf.clear();
    restored_grid.rebuild_river_sdf(&features, &meta.spawn_regions);
    assert_eq!(restored_grid.river_sdf, grid.river_sdf);

    // Collapsing the causeway drowns a Tank on the span; bridge becomes Water
    let mut cfg = MatchConfig::symmetric(1, 2, 2);
    cfg.map = MapId::Farmland;
    cfg.layout = Some(Arc::new(layout));
    let mut w = World::new_match(cfg);
    let bridge_id = (0..w.buildings.len())
        .find(|&bi| w.buildings.kind[bi] == BuildingKind::Bridge as u8 && w.buildings.look[bi] == 0)
        .map(|bi| w.buildings.ids[bi])
        .expect("bridge 0 entity");
    let victim = w.spawn_match_unit(UnitKind::Tank, 1, 1, 80.0, 128.0, 0.0);
    let attackers: Vec<u32> = (0..4)
        .map(|i| w.spawn_match_unit(UnitKind::Tank, 0, 0, 46.0, 124.0 + i as f32 * 2.5, 0.0))
        .collect();
    w.refresh_spatial_and_fow();
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: attackers,
        target_id: bridge_id,
        shift_queue: false,
    });
    for _ in 0..900 {
        w.step();
        if w.terrain.bridges[0].destroyed {
            break;
        }
    }
    assert!(w.terrain.bridges[0].destroyed);
    assert!(
        w.units.index_of(victim).is_none(),
        "Tank standing over collapsed lake bridge must drown"
    );
    assert!(!w.terrain.is_terrain_passable(UnitKind::Tank, 80.0, 128.0));
}

#[test]
fn ocean_base_with_polygonal_islands_survives_checkpoint_and_dries_spawns() {
    use crate::map_layout::WaterBodyEntry;
    use crate::types::MatchConfig;
    use std::sync::Arc;

    let mut layout = minimal_symmetric_layout(256);
    layout.ocean_base = true;
    let square_island = |cx: f32, cz: f32, r: f32| -> WaterBodyEntry {
        WaterBodyEntry {
            c: [cx, cz],
            rx: r,
            rz: r,
            angle_rad: 0.0,
            polygon: vec![
                [cx - r, cz - r],
                [cx + r, cz - r],
                [cx + r, cz + r],
                [cx - r, cz + r],
            ],
            is_island: true,
        }
    };
    layout.water_bodies = vec![
        square_island(44.0, 212.0, 32.0),
        square_island(212.0, 44.0, 32.0),
        WaterBodyEntry {
            c: [128.0, 128.0],
            rx: 20.0,
            rz: 14.0,
            angle_rad: 0.4,
            polygon: Vec::new(),
            is_island: true,
        },
    ];
    assert_eq!(
        crate::map_layout::MapLayout::decode(&layout.encode()).unwrap(),
        layout
    );
    let mut cfg = MatchConfig::symmetric(2, 2, 2);
    cfg.map = MapId::Farmland;
    cfg.layout = Some(Arc::new(layout));
    let w = World::new_match(cfg);

    // Deep ocean corner is water; islands are dry land
    assert!(w.terrain.sample_river_sdf(10.0, 10.0) < -20.0);
    assert_eq!(w.terrain.cell_at_world(10.0, 10.0), TerrainCell::Water);
    assert!(w.terrain.sample_river_sdf(44.0, 212.0) > 25.0);
    assert_eq!(w.terrain.cell_at_world(44.0, 212.0), TerrainCell::Open);
    assert!(w.terrain.sample_river_sdf(128.0, 128.0) > 10.0);
    assert_eq!(w.terrain.cell_at_world(128.0, 128.0), TerrainCell::Open);

    // Checkpoint roundtrip restores ocean + island river_sdf identically
    let bytes = w.to_checkpoint_bytes().expect("save checkpoint");
    let restored = World::from_checkpoint_bytes(&bytes).expect("load checkpoint");
    assert!(restored.map_features.ocean_base);
    assert_eq!(restored.map_features.water_bodies.len(), 3);
    assert_eq!(restored.terrain.river_sdf, w.terrain.river_sdf);
}

#[test]
fn flat_top_zero_ramp_spire_has_impassable_rim_and_open_landing_top() {
    let spire = CliffRidge {
        x: 128.0,
        z: 128.0,
        rx: 18.0,
        rz: 18.0,
        angle_rad: 0.0,
        top_height: 4.2,
        ramp_angle_rad: None,
        extra_ramps: Vec::new(),
        polygon: vec![
            [110.0, 120.0],
            [120.0, 110.0],
            [136.0, 110.0],
            [146.0, 120.0],
            [146.0, 136.0],
            [136.0, 146.0],
            [120.0, 146.0],
            [110.0, 136.0],
        ],
        ramp_portals: Vec::new(),
        allow_spawn: false,
        flat_top: true,
    };
    let (h, center_cliff) = spire.evaluate(128.0, 128.0);
    assert!(h > 4.0);
    assert!(!center_cliff, "flat_top spire top must be Open ground");
    let (_, rim_cliff) = spire.evaluate(146.0, 128.0);
    assert!(rim_cliff, "flat_top spire rim must be impassable Cliff");

    let mut layout = minimal_symmetric_layout(256);
    layout.cliffs.push(crate::map_layout::CliffEntry {
        c: [128.0, 128.0],
        rx: 18.0,
        rz: 18.0,
        angle_rad: 0.0,
        top_height: 4.2,
        ramp_angle_rad: None,
        extra_ramps: Vec::new(),
        polygon: spire.polygon,
        ramp_portals: Vec::new(),
        allow_spawn: false,
        flat_top: true,
    });
    assert_eq!(
        crate::map_layout::MapLayout::decode(&layout.encode()).unwrap(),
        layout
    );
    let (grid, _, _) = crate::map_layout::build(&layout);
    assert_eq!(grid.cell_at_world(128.0, 128.0), TerrainCell::Open);
    assert!(grid.can_place_building(BuildingKind::OilDerrick, 128.0, 128.0));
    assert_eq!(grid.cell_at_world(146.0, 128.0), TerrainCell::Cliff);
}

#[test]
fn all_map_biomes_map_to_biome_kind_and_roundtrip_json() {
    use crate::{BiomeKind, MapBiome};

    let pairs = [
        (MapBiome::TemperateTown, BiomeKind::Temperate),
        (MapBiome::DesertIndustrial, BiomeKind::Desert),
        (MapBiome::SnowyAlpine, BiomeKind::Snow),
        (MapBiome::IndustrialQuays, BiomeKind::IndustrialQuays),
        (MapBiome::Badlands, BiomeKind::Badlands),
        (MapBiome::TropicalAtoll, BiomeKind::TropicalAtoll),
    ];
    for (mb, expected) in pairs {
        let bk = BiomeKind::from(mb);
        assert_eq!(bk, expected);
        let json = serde_json::to_string(&bk).unwrap();
        let parsed: BiomeKind = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, expected);
    }
}

#[test]
fn industrial_canals_standard_layouts_have_bridges_footbridges_infantry_derricks_and_bridgeheads() {
    use crate::map_check::{distances, open_tiles_for};
    use crate::map_layout::Reachability;

    let cases = [
        (2u8, 192u32, 8usize, 4usize, 2usize),
        (2, 256, 8, 4, 2),
        (3, 256, 6, 3, 3),
        (4, 192, 12, 4, 0),
        (4, 256, 12, 4, 4),
        (2, 384, 8, 4, 2),
        (4, 384, 12, 4, 4),
    ];

    for (teams, size, want_veh, want_foot, want_inf_derricks) in cases {
        let layout = standard_layout(MapId::IndustrialCanals, teams, size)
            .unwrap_or_else(|| panic!("missing industrial_canals {teams}t {size}"));
        crate::map_check::check(&layout)
            .unwrap_or_else(|e| panic!("industrial_canals {teams}t {size} failed map_check: {e}"));

        let veh_bridges: Vec<_> = layout.bridges.iter().filter(|b| !b.infantry_only).collect();
        let foot_bridges: Vec<_> = layout.bridges.iter().filter(|b| b.infantry_only).collect();
        assert_eq!(
            veh_bridges.len(),
            want_veh,
            "industrial_canals {teams}t {size}: unexpected vehicle bridge count"
        );
        assert!(
            veh_bridges.iter().all(|b| b.destructible),
            "industrial_canals {teams}t {size}: all vehicle bridges must be destructible"
        );
        assert_eq!(
            foot_bridges.len(),
            want_foot,
            "industrial_canals {teams}t {size}: unexpected timber footbridge count"
        );
        assert!(
            foot_bridges.iter().all(|b| !b.destructible),
            "industrial_canals {teams}t {size}: timber footbridges should stay passable even if spans blow"
        );

        let towers = layout
            .buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::CivilianTower)
            .count();
        let blocks = layout
            .buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::CivilianBlock)
            .count();
        assert!(
            towers >= usize::from(teams),
            "industrial_canals {teams}t {size}: expected bridgehead CivilianTowers, got {towers}"
        );
        assert!(
            blocks >= usize::from(teams),
            "industrial_canals {teams}t {size}: expected bridgehead CivilianBlocks, got {blocks}"
        );

        let (grid, meta, _) = crate::map_layout::build(&layout);
        assert_eq!(meta.biome, crate::types::MapBiome::IndustrialQuays);
        let side = grid.width;
        let tile = |x: f32, z: f32| (z as u32 * side + x as u32) as usize;
        let base = &meta.spawn_regions[0];
        let tank_r = UnitKind::Tank.radius() + UnitKind::Tank.footprint_clearance_margin();
        let inf_r = UnitKind::Infantry.radius() + UnitKind::Infantry.footprint_clearance_margin();
        let tank_dist = distances(
            &open_tiles_for(&grid, tank_r, NavLayer::Tank),
            side,
            tile(base.center_x, base.center_z),
        );
        let inf_dist = distances(
            &open_tiles_for(&grid, inf_r, NavLayer::Infantry),
            side,
            tile(base.center_x, base.center_z),
        );

        // Footbridge centers must pass Infantry, block Tanks, and stay well separated from road bridges.
        for fb in &foot_bridges {
            let (mx, mz) = ((fb.a[0] + fb.b[0]) * 0.5, (fb.a[1] + fb.b[1]) * 0.5);
            for vb in &veh_bridges {
                let (vx, vz) = ((vb.a[0] + vb.b[0]) * 0.5, (vb.a[1] + vb.b[1]) * 0.5);
                let sep = (mx - vx).hypot(mz - vz);
                assert!(
                    sep >= 17.0,
                    "industrial_canals {teams}t {size}: footbridge ({mx}, {mz}) too close to road bridge ({vx}, {vz}) ({sep:.2} < 17.0)"
                );
            }
            assert!(
                grid.is_terrain_passable(UnitKind::Infantry, mx, mz),
                "industrial_canals {teams}t {size}: footbridge center ({mx}, {mz}) blocked Infantry"
            );
            assert!(
                !grid.is_terrain_passable(UnitKind::Tank, mx, mz),
                "industrial_canals {teams}t {size}: footbridge center ({mx}, {mz}) allowed Tank"
            );
        }

        let near = |dist_map: &[u32], bx: f32, bz: f32| {
            let r = 5i32;
            (-r..=r)
                .flat_map(|dz| (-r..=r).map(move |dx| (bx as i32 + dx, bz as i32 + dz)))
                .filter(|&(x, z)| grid.in_bounds(x, z))
                .map(|(x, z)| dist_map[grid.index(x as u32, z as u32)])
                .min()
                .unwrap_or(u32::MAX)
        };

        let mut inf_count = 0usize;
        let mut tank_count = 0usize;
        for (bi, b) in meta.civilian_buildings.iter().enumerate() {
            if !b.kind.is_oil_derrick() {
                continue;
            }
            if layout.reachability_of(bi) == Reachability::Infantry {
                inf_count += 1;
                assert_eq!(
                    near(&tank_dist, b.x, b.z),
                    u32::MAX,
                    "industrial_canals {teams}t {size}: infantry-only derrick at ({}, {}) must be sealed from Tanks",
                    b.x,
                    b.z
                );
                assert_ne!(
                    near(&inf_dist, b.x, b.z),
                    u32::MAX,
                    "industrial_canals {teams}t {size}: infantry-only derrick at ({}, {}) must be reachable by Infantry",
                    b.x,
                    b.z
                );
            } else {
                tank_count += 1;
                assert_ne!(
                    near(&tank_dist, b.x, b.z),
                    u32::MAX,
                    "industrial_canals {teams}t {size}: tank derrick at ({}, {}) must be reachable by Tank",
                    b.x,
                    b.z
                );
            }
        }
        assert_eq!(
            inf_count, want_inf_derricks,
            "industrial_canals {teams}t {size}: unexpected Infantry-only derrick count"
        );
        assert!(
            tank_count >= usize::from(teams),
            "industrial_canals {teams}t {size}: expected >= {teams} Tank derricks, got {tank_count}"
        );
    }
}

#[test]
fn industrial_canals_all_civilian_buildings_sit_next_to_a_street() {
    for teams in [2u8, 3, 4] {
        for size in [192u32, 256, 320, 384] {
            let layout = standard_layout(MapId::IndustrialCanals, teams, size)
                .unwrap_or_else(|| panic!("missing industrial_canals {teams}t {size} layout"));
            for b in layout.buildings.iter().filter(|b| !b.kind.is_oil_derrick()) {
                let (fx, fz) = b.kind.footprint();
                let half_diag =
                    ((f32::from(fx) * 0.5).powi(2) + (f32::from(fz) * 0.5).powi(2)).sqrt();
                let min_edge_dist = layout
                    .roads
                    .iter()
                    .flat_map(|r| {
                        let hw = r.width * 0.5;
                        r.points.windows(2).map(move |w| {
                            let (ax, az, bx, bz) = (w[0][0], w[0][1], w[1][0], w[1][1]);
                            let (dx, dz) = (bx - ax, bz - az);
                            let t = (((b.x - ax) * dx + (b.z - az) * dz)
                                / (dx * dx + dz * dz).max(1e-6))
                            .clamp(0.0, 1.0);
                            ((b.x - ax - dx * t).powi(2) + (b.z - az - dz * t).powi(2)).sqrt() - hw
                        })
                    })
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    min_edge_dist <= half_diag + 6.5,
                    "industrial_canals {teams}t {size}: {:?} at ({}, {}) is too far from any road ({min_edge_dist:.2} > {:.2})",
                    b.kind,
                    b.x,
                    b.z,
                    half_diag + 6.5
                );
            }
        }
    }
}

#[test]
fn industrial_canals_highway_roads_align_with_bridges() {
    use crate::map_features::RoadKind;

    let max_angle_rad = 1.0_f32.to_radians();
    let min_cos = max_angle_rad.cos();
    let max_perp_offset = 0.15_f32;

    for teams in [2u8, 3, 4] {
        for size in [192u32, 256, 320, 384] {
            let layout = standard_layout(MapId::IndustrialCanals, teams, size)
                .unwrap_or_else(|| panic!("missing industrial_canals {teams}t {size} layout"));
            let vehicle_bridges: Vec<_> =
                layout.bridges.iter().filter(|b| !b.infantry_only).collect();
            assert!(
                !vehicle_bridges.is_empty(),
                "industrial_canals {teams}t {size}: expected vehicle bridges"
            );
            for (bi, b) in vehicle_bridges.iter().enumerate() {
                let cx = (b.a[0] + b.b[0]) * 0.5;
                let cz = (b.a[1] + b.b[1]) * 0.5;
                let len = (b.b[0] - b.a[0]).hypot(b.b[1] - b.a[1]);
                assert!(
                    len > 1.0,
                    "industrial_canals {teams}t {size} bridge {bi} too short"
                );
                let fx = (b.b[0] - b.a[0]) / len;
                let fz = (b.b[1] - b.a[1]) / len;
                let mut crossing_segs = 0usize;
                for road in &layout.roads {
                    if road.kind != RoadKind::Highway {
                        continue;
                    }
                    for pair in road.points.windows(2) {
                        let [p, q] = [pair[0], pair[1]];
                        let mx = (p[0] + q[0]) * 0.5;
                        let mz = (p[1] + q[1]) * 0.5;
                        // Check either midpoint near deck or segment crossing deck center.
                        let near_mid = (mx - cx).hypot(mz - cz) < len * 0.55;
                        let dx = q[0] - p[0];
                        let dz = q[1] - p[1];
                        let rl = dx.hypot(dz);
                        if rl < 1e-4 {
                            continue;
                        }
                        let t = (((cx - p[0]) * dx + (cz - p[1]) * dz) / (rl * rl)).clamp(0.0, 1.0);
                        let proj_x = p[0] + dx * t;
                        let proj_z = p[1] + dz * t;
                        let crosses_center =
                            (proj_x - cx).hypot(proj_z - cz) < 2.0 && t > 0.0 && t < 1.0;
                        if !near_mid && !crosses_center {
                            continue;
                        }
                        crossing_segs += 1;
                        let rx = dx / rl;
                        let rz = dz / rl;
                        let abs_dot = (fx * rx + fz * rz).abs().min(1.0);
                        let perp = ((proj_x - cx) * -fz + (proj_z - cz) * fx).abs();
                        assert!(
                            abs_dot >= min_cos,
                            "industrial_canals {teams}t {size} bridge {bi}: angle error {:.3}° exceeds 1.0°",
                            abs_dot.acos().to_degrees()
                        );
                        assert!(
                            perp <= max_perp_offset,
                            "industrial_canals {teams}t {size} bridge {bi}: perp offset {perp:.3}m exceeds {max_perp_offset}m"
                        );
                    }
                }
                assert!(
                    crossing_segs >= 1,
                    "industrial_canals {teams}t {size} bridge {bi}: no Highway segment crosses deck"
                );
            }
        }
    }
}

#[test]
fn red_rock_mesa_standard_layouts_have_dual_ramp_mesas_crags_and_air_spires() {
    use crate::map_check::{distances, open_tiles_for};
    use crate::map_layout::Reachability;

    for teams in [2u8, 3, 4] {
        for size in [192u32, 256, 320, 384] {
            let layout = standard_layout(MapId::RedRockMesa, teams, size)
                .unwrap_or_else(|| panic!("missing red_rock_mesa {teams}t {size}"));
            crate::map_check::check(&layout)
                .unwrap_or_else(|e| panic!("red_rock_mesa {teams}t {size} failed map_check: {e}"));

            // Badlands canyon map: zero water, zero bridges, zero fords, low staging bases.
            assert!(layout.rivers.is_empty());
            assert!(layout.bridges.is_empty());
            assert!(layout.fords.is_empty());
            assert!(layout.cliffs.iter().all(|c| !c.allow_spawn));
            assert!(
                layout
                    .cliffs
                    .iter()
                    .all(|c| c.polygon.len() >= 3 && c.ramp_angle_rad.is_none() && c.extra_ramps.is_empty()),
                "red_rock_mesa {teams}t {size}: all mesas/crags/spires must use polygonal footprints + ramp_portals"
            );

            let (grid, meta, _) = crate::map_layout::build(&layout);
            assert_eq!(meta.biome, MapBiome::Badlands);
            assert!(
                grid.cells.iter().all(|&c| c != TerrainCell::Water as u8),
                "red_rock_mesa {teams}t {size} must have no water tiles"
            );
            for sr in &meta.spawn_regions {
                assert!(
                    grid.sample_height(sr.center_x, sr.center_z) < 2.5,
                    "red_rock_mesa {teams}t {size}: bases must sit low on canyon floor"
                );
            }

            // Elevated multi-ramp polygonal overlook mesas with Tank-passable ramp portals.
            let ramp_mesas: Vec<_> = layout
                .cliffs
                .iter()
                .filter(|c| c.flat_top && c.ramp_portals.len() >= 2)
                .collect();
            assert!(
                !ramp_mesas.is_empty(),
                "red_rock_mesa {teams}t {size}: expected elevated multi-ramp polygonal mesa(s)"
            );
            for m in &ramp_mesas {
                assert!(m.top_height >= 3.8);
                for &[rx, rz, _] in &m.ramp_portals {
                    assert!(
                        grid.is_terrain_passable(UnitKind::Tank, rx, rz),
                        "red_rock_mesa {teams}t {size}: ramp portal ({rx}, {rz}) must be Tank-passable"
                    );
                }
            }

            // 0-ramp impassable crag ridge walls blocking both Tank and Infantry across crest.
            let crags: Vec<_> = layout
                .cliffs
                .iter()
                .filter(|c| !c.flat_top && c.ramp_portals.is_empty())
                .collect();
            assert!(
                crags.len() >= usize::from(teams),
                "red_rock_mesa {teams}t {size}: expected >= {teams} 0-ramp crag walls"
            );
            for c in &crags {
                assert_eq!(
                    grid.cell_at_world(c.c[0], c.c[1]),
                    TerrainCell::Cliff,
                    "red_rock_mesa {teams}t {size}: 0-ramp crag center must be TerrainCell::Cliff"
                );
                assert!(!grid.is_terrain_passable(UnitKind::Tank, c.c[0], c.c[1]));
                assert!(!grid.is_terrain_passable(UnitKind::Infantry, c.c[0], c.c[1]));
            }

            // Verify Air-only spire derricks (present on all 2T tiers and all Medium+ tiers).
            let side = grid.width;
            let tile = |x: f32, z: f32| (z as u32 * side + x as u32) as usize;
            let base = &meta.spawn_regions[0];
            let tank_r = UnitKind::Tank.radius() + UnitKind::Tank.footprint_clearance_margin();
            let inf_r =
                UnitKind::Infantry.radius() + UnitKind::Infantry.footprint_clearance_margin();
            let tank_open = open_tiles_for(&grid, tank_r, NavLayer::Tank);
            let tank_dist = distances(&tank_open, side, tile(base.center_x, base.center_z));
            let inf_dist = distances(
                &open_tiles_for(&grid, inf_r, NavLayer::Infantry),
                side,
                tile(base.center_x, base.center_z),
            );

            let mut air_count = 0usize;
            let mut elevated_tank_derricks = 0usize;
            for (bi, b) in meta.civilian_buildings.iter().enumerate() {
                if !b.kind.is_oil_derrick() {
                    continue;
                }
                let near = |dist_map: &[u32]| {
                    let r = 5i32;
                    (-r..=r)
                        .flat_map(|dz| (-r..=r).map(move |dx| (b.x as i32 + dx, b.z as i32 + dz)))
                        .filter(|&(x, z)| grid.in_bounds(x, z))
                        .map(|(x, z)| dist_map[grid.index(x as u32, z as u32)])
                        .min()
                        .unwrap_or(u32::MAX)
                };
                match layout.reachability_of(bi) {
                    Reachability::Air => {
                        air_count += 1;
                        assert!(
                            grid.sample_height(b.x, b.z) > 4.5,
                            "red_rock_mesa {teams}t {size}: Air spire derrick must sit on elevated flat-top spire"
                        );
                        assert_eq!(
                            near(&tank_dist),
                            u32::MAX,
                            "red_rock_mesa {teams}t {size}: Air spire derrick at ({}, {}) must be unreachable by Tanks",
                            b.x,
                            b.z
                        );
                        assert_eq!(
                            near(&inf_dist),
                            u32::MAX,
                            "red_rock_mesa {teams}t {size}: Air spire derrick at ({}, {}) must be unreachable by Infantry",
                            b.x,
                            b.z
                        );
                        // Confirm generous Helicopter landing clearance within 12 tiles on spire top.
                        let landing_tiles: usize = (-12i32..=12)
                            .flat_map(|dz| (-12i32..=12).map(move |dx| (dx, dz)))
                            .filter(|&(dx, dz)| dx * dx + dz * dz <= 144)
                            .filter(|&(dx, dz)| {
                                let (tx, tz) = (b.x as i32 + dx, b.z as i32 + dz);
                                grid.in_bounds(tx, tz)
                                    && tank_open[grid.index(tx as u32, tz as u32)]
                                    && grid.cell_at(tx as u32, tz as u32) == TerrainCell::Open
                            })
                            .count();
                        assert!(
                            landing_tiles >= 60,
                            "red_rock_mesa {teams}t {size}: Air spire top needs generous heli landing room, got {landing_tiles} tiles"
                        );
                    }
                    Reachability::Tank => {
                        assert_ne!(
                            near(&tank_dist),
                            u32::MAX,
                            "red_rock_mesa {teams}t {size}: Tank derrick at ({}, {}) must be Tank-reachable",
                            b.x,
                            b.z
                        );
                        if grid.sample_height(b.x, b.z) > 4.2 {
                            elevated_tank_derricks += 1;
                        }
                    }
                    Reachability::Infantry => {
                        panic!("red_rock_mesa should not use Infantry-only derricks");
                    }
                }
            }

            if teams == 2 || size >= 256 {
                assert_eq!(
                    air_count,
                    usize::from(teams),
                    "red_rock_mesa {teams}t {size}: expected {teams} Air-only spire derricks"
                );
            }
            assert!(
                elevated_tank_derricks >= usize::from(teams),
                "red_rock_mesa {teams}t {size}: expected >= {teams} elevated mesa Tank derricks, got {elevated_tank_derricks}"
            );
        }
    }
}

#[test]
fn pacific_atoll_causeways_are_destructible_and_collinear_with_highways() {
    use crate::map_features::RoadKind;

    let max_angle_rad = 1.0_f32.to_radians();
    let min_cos = max_angle_rad.cos();
    let max_perp_offset = 0.15_f32;

    for teams in [2u8, 3, 4] {
        for size in [192u32, 256, 320, 384] {
            let layout = standard_layout(MapId::PacificAtoll, teams, size)
                .unwrap_or_else(|| panic!("missing pacific_atoll {teams}t {size} standard layout"));
            crate::map_check::check(&layout)
                .unwrap_or_else(|e| panic!("pacific_atoll {teams}t {size} failed map_check: {e}"));
            assert!(
                layout.ocean_base,
                "pacific_atoll {teams}t {size} must set ocean_base = true"
            );
            let min_bridges = usize::from(teams) * 3;
            assert!(
                layout.bridges.len() >= min_bridges,
                "pacific_atoll {teams}t {size}: expected >= {min_bridges} causeways, got {}",
                layout.bridges.len()
            );
            for (bi, b) in layout.bridges.iter().enumerate() {
                assert!(
                    b.destructible,
                    "pacific_atoll {teams}t {size} causeway {bi} must be destructible"
                );
                assert!(
                    !b.infantry_only,
                    "pacific_atoll {teams}t {size} causeway {bi} must allow Tanks"
                );
                assert!(
                    b.width >= 9.0,
                    "pacific_atoll {teams}t {size} causeway {bi} width {:.2} < 9.0",
                    b.width
                );
                let cx = (b.a[0] + b.b[0]) * 0.5;
                let cz = (b.a[1] + b.b[1]) * 0.5;
                let len = (b.b[0] - b.a[0]).hypot(b.b[1] - b.a[1]);
                assert!(
                    len > 8.0,
                    "pacific_atoll {teams}t {size} causeway {bi} span too short ({len:.1})"
                );
                let fx = (b.b[0] - b.a[0]) / len;
                let fz = (b.b[1] - b.a[1]) / len;
                let mut crossing_segs = 0usize;
                for road in &layout.roads {
                    if road.kind != RoadKind::Highway {
                        continue;
                    }
                    for pair in road.points.windows(2) {
                        let [p, q] = [pair[0], pair[1]];
                        let rl = (q[0] - p[0]).hypot(q[1] - p[1]);
                        if rl < 1e-4 {
                            continue;
                        }
                        let rx = (q[0] - p[0]) / rl;
                        let rz = (q[1] - p[1]) / rl;
                        // Distance from bridge center to road segment
                        let t = (((cx - p[0]) * rx + (cz - p[1]) * rz) / rl).clamp(0.0, 1.0);
                        let near_x = p[0] + (q[0] - p[0]) * t;
                        let near_z = p[1] + (q[1] - p[1]) * t;
                        if (near_x - cx).hypot(near_z - cz) > 1.5 {
                            continue;
                        }
                        crossing_segs += 1;
                        let abs_dot = (fx * rx + fz * rz).abs().min(1.0);
                        let perp = ((cx - p[0]) * -rz + (cz - p[1]) * rx).abs();
                        assert!(
                            abs_dot >= min_cos,
                            "pacific_atoll {teams}t {size} causeway {bi}: angle error {:.3}° exceeds 1.0°",
                            abs_dot.acos().to_degrees()
                        );
                        assert!(
                            perp <= max_perp_offset,
                            "pacific_atoll {teams}t {size} causeway {bi}: perp offset {perp:.3}m exceeds {max_perp_offset}m"
                        );
                    }
                }
                assert!(
                    crossing_segs >= 1,
                    "pacific_atoll {teams}t {size} causeway {bi}: no Highway segment crosses deck"
                );
            }
        }
    }
}

#[test]
fn pacific_atoll_bases_have_zero_dry_land_path_without_bridges() {
    use crate::map_check::{distances, open_tiles_for};

    for teams in [2u8, 3, 4] {
        for size in [192u32, 256, 320, 384] {
            let mut layout = standard_layout(MapId::PacificAtoll, teams, size).unwrap();
            layout.bridges.clear();
            let (grid, meta, _) = crate::map_layout::build(&layout);
            let side = grid.width;
            let tile = |x: f32, z: f32| (z as u32 * side + x as u32) as usize;
            let tank_r = UnitKind::Tank.radius() + UnitKind::Tank.footprint_clearance_margin();
            let inf_r =
                UnitKind::Infantry.radius() + UnitKind::Infantry.footprint_clearance_margin();
            let tank_open = open_tiles_for(&grid, tank_r, NavLayer::Tank);
            let inf_open = open_tiles_for(&grid, inf_r, NavLayer::Infantry);
            let b0 = &meta.spawn_regions[0];
            let tank_dist = distances(&tank_open, side, tile(b0.center_x, b0.center_z));
            let inf_dist = distances(&inf_open, side, tile(b0.center_x, b0.center_z));
            for (t, other) in meta.spawn_regions.iter().enumerate().skip(1) {
                let dst = tile(other.center_x, other.center_z);
                assert_eq!(
                    tank_dist[dst], u32::MAX,
                    "pacific_atoll {teams}t {size}: Tank reached team {t} base with all bridges removed!"
                );
                assert_eq!(
                    inf_dist[dst], u32::MAX,
                    "pacific_atoll {teams}t {size}: Infantry reached team {t} base with all bridges removed!"
                );
            }
        }
    }
}

#[test]
fn pacific_atoll_air_islet_derricks_are_air_only_and_tank_infantry_unreachable() {
    use crate::map_check::{distances, open_tiles_for};
    use crate::map_layout::Reachability;

    for teams in [2u8, 3, 4] {
        for size in [192u32, 256, 320, 384] {
            let layout = standard_layout(MapId::PacificAtoll, teams, size).unwrap();
            let (grid, meta, _) = crate::map_layout::build(&layout);
            let side = grid.width;
            let tile = |x: f32, z: f32| (z as u32 * side + x as u32) as usize;
            let b0 = &meta.spawn_regions[0];
            let tank_r = UnitKind::Tank.radius() + UnitKind::Tank.footprint_clearance_margin();
            let inf_r =
                UnitKind::Infantry.radius() + UnitKind::Infantry.footprint_clearance_margin();
            let tank_open = open_tiles_for(&grid, tank_r, NavLayer::Tank);
            let inf_open = open_tiles_for(&grid, inf_r, NavLayer::Infantry);
            let tank_dist = distances(&tank_open, side, tile(b0.center_x, b0.center_z));
            let inf_dist = distances(&inf_open, side, tile(b0.center_x, b0.center_z));

            let mut air_count = 0usize;
            for (bi, b) in meta.civilian_buildings.iter().enumerate() {
                if layout.reachability_of(bi) != Reachability::Air {
                    continue;
                }
                assert!(
                    b.kind.is_oil_derrick(),
                    "pacific_atoll {teams}t {size}: non-derrick marked Air"
                );
                air_count += 1;
                let near = |dist_map: &[u32]| {
                    let r = 6i32;
                    (-r..=r)
                        .flat_map(|dz| (-r..=r).map(move |dx| (b.x as i32 + dx, b.z as i32 + dz)))
                        .filter(|&(x, z)| grid.in_bounds(x, z))
                        .map(|(x, z)| dist_map[grid.index(x as u32, z as u32)])
                        .min()
                        .unwrap_or(u32::MAX)
                };
                assert_eq!(
                    near(&tank_dist),
                    u32::MAX,
                    "pacific_atoll {teams}t {size}: Air islet derrick at ({}, {}) must be Tank-unreachable",
                    b.x,
                    b.z
                );
                assert_eq!(
                    near(&inf_dist),
                    u32::MAX,
                    "pacific_atoll {teams}t {size}: Air islet derrick at ({}, {}) must be Infantry-unreachable",
                    b.x,
                    b.z
                );
                // Confirm Helicopter landing pad exists on the sandy islet around the derrick.
                let has_pad = (-12i32..=12).any(|dz| {
                    (-12i32..=12).any(|dx| {
                        if dx * dx + dz * dz > 144 {
                            return false;
                        }
                        let (tx, tz) = (b.x as i32 + dx, b.z as i32 + dz);
                        if !grid.in_bounds(tx, tz) {
                            return false;
                        }
                        let idx = grid.index(tx as u32, tz as u32);
                        tank_open[idx] && grid.cells[idx] == TerrainCell::Open as u8
                    })
                });
                assert!(
                    has_pad,
                    "pacific_atoll {teams}t {size}: Air islet derrick at ({}, {}) lacks Helicopter landing spot",
                    b.x,
                    b.z
                );
            }
            let expected_air = if teams == 2 || size >= 256 {
                usize::from(teams)
            } else {
                0
            };
            assert_eq!(
                air_count, expected_air,
                "pacific_atoll {teams}t {size}: expected {expected_air} Air-only coral islet derricks, got {air_count}"
            );
        }
    }
}

#[test]
fn destructible_bridge_remembers_last_known_broken_state_in_fow_and_updates_from_abutment() {
    use crate::map_layout::BridgeEntry;
    use crate::types::{BLDG_FLAG_RUINED, UNIT_FLAG_ALIVE};
    use crate::view::BuildingSight;

    let mut layout = minimal_symmetric_layout(256);
    layout.rivers = vec![vec![[128.0, 4.0, 12.0], [128.0, 252.0, 12.0]]];
    layout.bridges = vec![BridgeEntry {
        a: [100.0, 128.0],
        b: [156.0, 128.0],
        width: 8.0,
        ramp_len: 3.0,
        infantry_only: false,
        destructible: true,
    }];
    let mut config = MatchConfig::skirmish_1v1(99);
    config.layout = Some(Arc::new(layout));
    let mut w = World::new_match(config);
    // Clear starting units so only our scout controls vision.
    for i in 0..w.units.len() {
        w.units.flags[i] &= !UNIT_FLAG_ALIVE;
    }
    for i in 0..w.buildings.len() {
        if w.buildings.kind[i] != BuildingKind::Bridge as u8 {
            w.buildings.flags[i] &= !crate::types::BLDG_FLAG_ALIVE;
        }
    }
    let bi = (0..w.buildings.len())
        .find(|&i| w.buildings.kind[i] == BuildingKind::Bridge as u8)
        .expect("bridge entity spawned");
    let bridge_id = w.buildings.ids[bi];

    // Place a scout seeing the west abutment (100, 128) while the midpoint (128, 128) is far outside vision.
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 96.0, 128.0, 0.0);
    w.refresh_spatial_and_fow();
    assert!(
        !w.fow.is_live_visible(0, 128.0, 128.0),
        "midpoint should be outside scout vision"
    );
    assert!(w.is_building_visible_to_team(bi, 0));
    let view_intact = w.building_view_for(bi, 0);
    assert_eq!(view_intact.flags & BLDG_FLAG_RUINED, 0);
    assert!((view_intact.progress - 1.0).abs() < 1e-4);

    // Destroy the bridge while only the west abutment is visible — team 0 must see it ruined!
    w.buildings.hp[bi] = 0.0;
    w.buildings.flags[bi] |= BLDG_FLAG_RUINED;
    w.terrain.set_bridge_destroyed(0, true);
    w.refresh_spatial_and_fow();
    let view_broken_abutment = w.building_view_for(bi, 0);
    assert_ne!(
        view_broken_abutment.flags & BLDG_FLAG_RUINED,
        0,
        "observing one abutment of a long bridge must update known ruined state"
    );
    assert_eq!(view_broken_abutment.progress, 0.0);

    // Move scout away so the entire bridge drops into Shroud, then repair the bridge out of sight.
    let si = w.units.index_of(scout).unwrap();
    w.units.pos_x[si] = 20.0;
    w.units.pos_z[si] = 20.0;
    w.refresh_spatial_and_fow();
    w.buildings.hp[bi] = w.buildings.max_hp[bi];
    w.buildings.flags[bi] &= !BLDG_FLAG_RUINED;
    w.terrain.set_bridge_destroyed(0, false);
    w.refresh_spatial_and_fow();

    let view_shroud = w.building_view_for(bi, 0);
    assert_ne!(
        view_shroud.flags & BLDG_FLAG_RUINED,
        0,
        "repaired bridge in Shroud must stay remembered as ruined until re-scouted"
    );
    assert_eq!(view_shroud.progress, 0.0);
    // Double-check `as_seen_by_enemy` masks progress directly.
    let masked_intact = w
        .building_view(bi)
        .as_seen_by_enemy(BuildingSight::Remembered(
            w.last_seen_civ_state(0, bridge_id),
        ));
    assert_eq!(masked_intact.progress, 0.0);

    // Destroy it out of sight after re-scouting intact -> stays intact in Shroud.
    let si = w.units.index_of(scout).unwrap();
    w.units.pos_x[si] = 96.0;
    w.units.pos_z[si] = 128.0;
    w.refresh_spatial_and_fow();
    assert_eq!(w.building_view_for(bi, 0).flags & BLDG_FLAG_RUINED, 0);
    assert!((w.building_view_for(bi, 0).progress - 1.0).abs() < 1e-4);

    let si = w.units.index_of(scout).unwrap();
    w.units.pos_x[si] = 20.0;
    w.units.pos_z[si] = 20.0;
    w.refresh_spatial_and_fow();
    w.buildings.hp[bi] = 0.0;
    w.buildings.flags[bi] |= BLDG_FLAG_RUINED;
    w.terrain.set_bridge_destroyed(0, true);
    w.refresh_spatial_and_fow();
    let view_still_intact = w.building_view_for(bi, 0);
    assert_eq!(view_still_intact.flags & BLDG_FLAG_RUINED, 0);
    assert!((view_still_intact.progress - 1.0).abs() < 1e-4);
}

#[test]
fn alpine_village_small_moat_is_never_cut_off_by_spawn_dry_clamp() {
    let check_seed = |teams: u8, seed: u64| {
        let layout = crate::mapgen::generate(MapId::AlpineVillage, seed, teams, MAP_SIZE_SMALL)
            .expect("alpine_village small layout should generate");
        let (grid, meta, features) = crate::map_layout::build(&layout);
        let limit = MAP_SIZE_SMALL as f32 - 2.0;
        for (ri, river) in features.rivers.iter().enumerate() {
            for pt in &river.points {
                let (x, z) = (pt.x, pt.z);
                if x < 2.0 || z < 2.0 || x > limit || z > limit {
                    continue;
                }
                let on_bridge = features
                    .bridges
                    .iter()
                    .any(|b| b.contains_deck(x, z, 2.5, 2.5));
                if on_bridge {
                    continue;
                }
                let cell = grid.cell_at_world(x, z);
                assert_eq!(
                    cell,
                    TerrainCell::Water,
                    "alpine_village/{teams}/192 seed {seed} river {ri} at ({x:.1},{z:.1}) was cut dry ({cell:?}); spawns={:?}",
                    meta.spawn_regions
                        .iter()
                        .map(|s| (s.center_x, s.center_z))
                        .collect::<Vec<_>>()
                );
            }
        }
    };

    // Exact reported seed from bug report
    check_seed(2, 354_973);
    for teams in MAP_TEAM_COUNTS {
        for seed in 1u64..=15 {
            check_seed(teams, seed);
        }
    }
}
