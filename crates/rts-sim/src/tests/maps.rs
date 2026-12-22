//! Generated terrain, roads, rivers, towns and bridges.

use crate::*;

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
fn roads_and_bridges_50_percent_wider_aligned_with_terrain_and_junctions() {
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
fn four_map_sizes_symmetric_derricks_towns_forests_and_stepping() {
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
