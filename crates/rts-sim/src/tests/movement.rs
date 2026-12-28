//! Pathing, formations, bridges and units getting out of each other's way.

use super::support::*;
use crate::types::UNIT_FLAG_FORTIFIED;
use crate::*;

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
                // Under fire at the bridge, a few get held up for up to a second.
                assert!(
                    tel.stuck_moving_count <= 3,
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
fn infantry_squad_moves_smoothly_with_wider_spacing_and_zero_vibration() {
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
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
    // One soldier may turn back once into its slot; vibration would count again and again.
    assert!(
        tel.angular_thrash_events <= 1,
        "vibration/thrash: {} events",
        tel.angular_thrash_events
    );
    assert_eq!(tel.severe_ground_overlap_pairs, 0);
    assert_eq!(tel.footprint_terrain_violations, 0);
    assert_eq!(tel.footprint_building_violations, 0);
    assert!(
        tel.min_neighbor_dist >= 2.0 * UnitKind::Infantry.radius() * 1.18,
        "friendly Infantry should keep generous readable spacing (min_neighbor_dist={:.2})",
        tel.min_neighbor_dist
    );
}

#[test]
fn engineer_barracks_construction_halts_cleanly_with_zero_vibration() {
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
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
fn tanks_faster_on_roads_and_bridges_at_1_28x() {
    assert!((TerrainCell::Road.speed_multiplier(UnitKind::Tank) - 1.28).abs() < 1e-4);
    assert!((TerrainCell::Bridge.speed_multiplier(UnitKind::Tank) - 1.28).abs() < 1e-4);
    assert!((TerrainCell::Open.speed_multiplier(UnitKind::Tank) - 1.0).abs() < 1e-4);

    // Measure Tank on Road vs Tank on pure Open ground in identical arenas (zero cross-lane flow pull)
    let mut w_road = new_open_arena();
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

    let mut w_open = new_open_arena();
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
fn tanks_turn_in_place_when_stopped_for_target_formation_and_move() {
    use crate::types::wrap_angle;
    use std::f32::consts::FRAC_PI_2;

    // 1. Stopped Tank with flank enemy target keeps HULL fixed and rotates ONLY its turret!
    let mut w = new_open_arena();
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
    let disp = ((w.units.pos_x[ti] - 100.0).powi(2) + (w.units.pos_z[ti] - 128.0).powi(2)).sqrt();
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
    let mut w2 = new_open_arena();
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
fn bugreport_tick3419_engineer_zero_vibration_against_buildings() {
    // Exact tick-3419 geometry: Barracks at (35.5, 208.5) (occupying z=206..=210, x=33..=37),
    // Engineer at (35.91, 205.38) ordered Move to (32.5, 205.5) inside the same 8x8 flow bucket
    // (bucket (4,25), whose coarse center at x=36..38 previously caused 2-tick ping-pong vibration!).
    let mut w = new_open_arena();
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
    let mut w = new_open_arena();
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
    let mut w = new_open_arena();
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
fn anti_vibration_completely_boxed_in_unit_settles_with_zero_jitter_and_resumes_when_unblocked() {
    // General multi-contact pinch: Engineer completely enclosed 360° by a Barracks to the South
    // and a closed ring of fortified friendly Infantry around W/N/E, ordered South across the box.
    let mut w = new_open_arena();
    w.spawn_match_building(BuildingKind::Barracks, 0, 0, 100.0, 103.5, 1.0);
    w.flow_fields = FlowFieldCache::new(w.terrain.width, w.terrain.height);

    // Shrink the box towards the Barracks wall (z=101.5) with the units, so that it has no gaps.
    let scale = crate::types::UNIT_SIZE_SCALE;
    let boxed = |x: f32, z: f32| (100.0 + (x - 100.0) * scale, 101.5 + (z - 101.5) * scale);
    let (ex, ez) = boxed(100.0, 100.1);
    let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, ex, ez, 1.5);
    // Airtight 8-unit fortified ring sealing W, NW, N, NE, E (including both Barracks corners
    // at z=101.5) around the Engineer so 0 passable gaps exist until the North gate opens!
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
        let (rx, rz) = boxed(rx, rz);
        let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, rx, rz, 0.0);
        let ui = w.units.index_of(uid).unwrap();
        // Spawning moves tightly packed units apart, so put it exactly on the ring.
        w.units.pos_x[ui] = rx;
        w.units.pos_z[ui] = rz;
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
fn tank_reverses_for_short_pullbacks_keeping_front_armor_forward_and_turns_for_long_moves() {
    let mut w = new_open_arena();
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 120.0, 128.0, 0.0);
    w.refresh_spatial_and_fow();

    // 1. Short pullback (9 tiles directly behind, <= 12t reverse_max_dist) -> backs up keeping nose East!
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![tank],
        x: 111.0,
        z: 128.0,
        shift_queue: false,
    });
    let mut max_speed = 0.0_f32;
    for _ in 0..130 {
        w.step();
        let ti = w.units.index_of(tank).unwrap();
        let spd = w.units.vel_x[ti].hypot(w.units.vel_z[ti]);
        max_speed = max_speed.max(spd);
        assert!(
            crate::types::wrap_angle(w.units.hull_heading[ti]).abs() < 0.35,
            "Tank reversing <= 12t must keep front armor facing East (0 rad), got {:.2}",
            w.units.hull_heading[ti]
        );
    }
    let ti = w.units.index_of(tank).unwrap();
    assert!(
        (w.units.pos_x[ti] - 111.0).abs() <= 1.7,
        "Tank should reach short reverse waypoint (111, 128), ended at ({:.2}, {:.2})",
        w.units.pos_x[ti],
        w.units.pos_z[ti]
    );
    let expected_rev = defaults().units.tank.speed * defaults().tank.reverse_speed_mult;
    assert!(
        max_speed <= expected_rev + 0.3 && max_speed >= expected_rev * 0.7,
        "Reverse speed should be ~{expected_rev:.2} t/s (40% forward), got {max_speed:.2}"
    );

    // 2. Long move behind the Tank (30 tiles > 12t) -> pivots around to drive forward at full speed!
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![tank],
        x: 81.0,
        z: 128.0,
        shift_queue: false,
    });
    for _ in 0..45 {
        w.step();
    }
    let ti = w.units.index_of(tank).unwrap();
    assert!(
        crate::types::wrap_angle(w.units.hull_heading[ti] - std::f32::consts::PI).abs() < 0.35,
        "Tank ordered > 12t behind must turn around (PI rad), got {:.2}",
        w.units.hull_heading[ti]
    );
}

#[test]
fn bugreport_tick33462_tank_paths_through_sparse_friendly_fortified_line() {
    // Exact tick-33462 geometry: sparse diagonal line of fortified friendly Infantry (~5.8-tile
    // spacing, plenty of room for a Tank to drive straight through!) + flanking friendly Tanks,
    // and Blue Tank #807 starting wedged, ordered Move to (242.53, 32.38).
    let mut w = new_open_arena();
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
fn tanks_crush_infantry_that_stands_in_their_way() {
    let mut w = new_open_arena();
    w.terrain.cells.fill(TerrainCell::Open as u8);
    w.terrain.heights.fill(1.0);
    w.terrain.building_occ.fill(0);
    for k in 0..24 {
        let (row, col) = ((k / 8) as f32, (k % 8) as f32);
        let (x, z) = (118.0 + col * 2.1, 126.0 + row * 2.1);
        w.spawn_match_unit(UnitKind::Infantry, 1, 1, x, z, 0.0);
    }
    let tanks = [126.0, 130.0].map(|z| w.spawn_match_unit(UnitKind::Tank, 0, 0, 105.0, z, 0.0));
    // Nobody gets shot.
    w.units.hp.fill(1e9);
    w.refresh_spatial_and_fow();
    for tank in tanks {
        move_unit(&mut w, tank, 150.0, 128.0, false);
    }
    for _ in 0..300 {
        w.step();
    }
    assert!(
        w.counters.tank_crushes >= 6,
        "only {} of 24 crushed",
        w.counters.tank_crushes
    );
}

#[test]
fn units_run_continuously_through_intermediate_move_and_formation_waypoints() {
    use crate::types::UNIT_FLAG_MOVING;

    // 1. Infantry on shift-queued Move waypoints keeps running without slowing or stopping at waypoint 1.
    let mut w = new_open_arena();
    w.terrain.cells.fill(TerrainCell::Open as u8);
    w.terrain.heights.fill(1.0);
    w.terrain.building_occ.fill(0);
    w.flow_fields = FlowFieldCache::new(w.terrain.width, w.terrain.height);
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 120.0, 0.0);
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![inf],
        x: 112.0,
        z: 120.0,
        shift_queue: false,
    });
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![inf],
        x: 112.0,
        z: 136.0,
        shift_queue: true,
    });

    let full_speed = defaults().units.infantry.speed;
    let mut min_speed_during_transition = f32::MAX;
    let mut transitioned = false;
    for _ in 0..160 {
        w.step();
        let ui = w.units.index_of(inf).unwrap();
        let qlen = w.units.order_queue[ui].len();
        if qlen == 0 {
            break;
        }
        let spd = w.units.vel_x[ui].hypot(w.units.vel_z[ui]);
        let dist_wp1 = (w.units.pos_x[ui] - 112.0).hypot(w.units.pos_z[ui] - 120.0);
        if dist_wp1 < 4.0 {
            min_speed_during_transition = min_speed_during_transition.min(spd);
            assert_ne!(
                w.units.flags[ui] & UNIT_FLAG_MOVING,
                0,
                "Infantry must remain MOVING across intermediate Move waypoint"
            );
        }
        if qlen == 1 {
            transitioned = true;
        }
    }
    assert!(
        transitioned,
        "Infantry should pass waypoint 1 and move to waypoint 2"
    );
    assert!(
        min_speed_during_transition >= full_speed * 0.90,
        "Infantry should not slow down at intermediate Move waypoint (min_speed={min_speed_during_transition:.2}, full={full_speed:.2})"
    );
    let ui = w.units.index_of(inf).unwrap();
    assert!(
        (w.units.pos_z[ui] - 136.0).abs() < 2.0,
        "Infantry should reach final Move waypoint (pos=({:.2},{:.2}))",
        w.units.pos_x[ui],
        w.units.pos_z[ui]
    );

    // 2. Infantry, Tank, and Helicopter on shift-queued FormationMove waypoints skip braking and
    //    intermediate facing turns, then stop cleanly at the final formation slot.
    for kind in [UnitKind::Infantry, UnitKind::Tank, UnitKind::Helicopter] {
        let mut wf = new_open_arena();
        wf.terrain.cells.fill(TerrainCell::Open as u8);
        wf.terrain.heights.fill(1.0);
        wf.terrain.building_occ.fill(0);
        wf.flow_fields = FlowFieldCache::new(wf.terrain.width, wf.terrain.height);
        let u = wf.spawn_match_unit(kind, 0, 0, 100.0, 120.0, 0.0);
        // Waypoint 1 has opposite facing (PI) — intermediate waypoint must NOT stop to turn around!
        wf.apply_player_command(PlayerCommand::FormationMove {
            player_id: 0,
            unit_ids: vec![u],
            center_x: 112.0,
            center_z: 120.0,
            facing_rad: std::f32::consts::PI,
            spacing: 2.0,
            shift_queue: false,
        });
        wf.apply_player_command(PlayerCommand::FormationMove {
            player_id: 0,
            unit_ids: vec![u],
            center_x: 126.0,
            center_z: 120.0,
            facing_rad: 0.0,
            spacing: 2.0,
            shift_queue: true,
        });

        let expected_speed = defaults().unit(kind).speed;
        let mut min_spd = f32::MAX;
        let mut saw_near_wp1 = false;
        for _ in 0..200 {
            wf.step();
            let ui = wf.units.index_of(u).unwrap();
            if wf.units.order_queue[ui].is_empty() {
                break;
            }
            let dist_wp1 = (wf.units.pos_x[ui] - 112.0).hypot(wf.units.pos_z[ui] - 120.0);
            if dist_wp1 < 3.0 {
                saw_near_wp1 = true;
                min_spd = min_spd.min(wf.units.vel_x[ui].hypot(wf.units.vel_z[ui]));
            }
        }
        assert!(
            saw_near_wp1,
            "{kind:?} should pass near intermediate formation waypoint"
        );
        assert!(
            min_spd >= expected_speed * 0.90,
            "{kind:?} must not brake/stop at intermediate FormationSlot (min_spd={min_spd:.2}, full={expected_speed:.2})"
        );
        let ui = wf.units.index_of(u).unwrap();
        assert!(
            wf.units.order_queue[ui].is_empty() && (wf.units.pos_x[ui] - 126.0).abs() < 0.5,
            "{kind:?} should finish cleanly at final FormationSlot (pos_x={:.2}, q={:?})",
            wf.units.pos_x[ui],
            wf.units.order_queue[ui]
        );
    }
}
