//! Getting past lines of allied units.

use std::f32::consts::FRAC_PI_2;

use crate::sim::World;
use crate::types::{
    BuildingKind, MatchConfig, PlayerCommand, TerrainCell, UnitKind, UNIT_FLAG_FORTIFIED,
    UNIT_FLAG_MOVING,
};

#[derive(Debug, Clone)]
pub struct WallPathCaseReport {
    pub name: &'static str,
    pub completion_pct: f32,
    pub detour_efficiency: f32,
    pub stuck_count: usize,
    pub thrash_events: u32,
    pub stutter_ticks: u32,
    pub overlap_pairs: usize,
}

fn make_open_arena() -> World {
    let mut world = World::new_match(MatchConfig::on_proving_ground(2));
    world.units = crate::soa::UnitStore::with_capacity(64);
    world.buildings = crate::soa::BuildingStore::with_capacity(16);
    world.scrap = crate::soa::ScrapStore::with_capacity(16);

    let w = world.terrain.width;
    let h = world.terrain.height;
    world.terrain.cells.fill(TerrainCell::Open as u8);
    world.terrain.heights.fill(1.0);
    world.terrain.building_occ.fill(0);
    world.terrain.river_sdf.fill(100.0);
    world.terrain.bridges.clear();
    world.flow_fields = crate::pathfind::FlowFieldCache::new(w, h);

    world.spawn_match_building(BuildingKind::Barracks, 0, 0, 14.0, (h as f32) - 14.0, 1.0);
    world.spawn_match_building(BuildingKind::Barracks, 1, 1, (w as f32) - 14.0, 14.0, 1.0);
    world.players[0].unit_cap = 200;
    world.players[1].unit_cap = 200;
    world.refresh_spatial_and_fow();
    world
}

#[allow(clippy::too_many_arguments)]
fn run_wall_case(
    name: &'static str,
    mut world: World,
    mover_ids: Vec<u32>,
    goal_x: f32,
    goal_z: f32,
    far_side_z_max: f32,
    ideal_bypass_len: f32,
    max_ticks: u32,
) -> WallPathCaseReport {
    let n = mover_ids.len();
    world.refresh_spatial_and_fow();
    world.reset_motion_metrics();

    let mut prev_pos: Vec<(f32, f32)> = mover_ids
        .iter()
        .map(|&uid| {
            let ui = world.units.index_of(uid).unwrap();
            (world.units.pos_x[ui], world.units.pos_z[ui])
        })
        .collect();
    let mut arc_len = vec![0.0_f32; n];

    world.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: mover_ids.clone(),
        x: goal_x,
        z: goal_z,
        shift_queue: false,
    });

    for _ in 0..max_ticks {
        world.step();
        for (k, &uid) in mover_ids.iter().enumerate() {
            let ui = world.units.index_of(uid).unwrap();
            let px = world.units.pos_x[ui];
            let pz = world.units.pos_z[ui];
            arc_len[k] += ((px - prev_pos[k].0).powi(2) + (pz - prev_pos[k].1).powi(2)).sqrt();
            prev_pos[k] = (px, pz);
        }
    }

    let tel = world.compute_pathing_telemetry();
    let mut completed = 0usize;
    let mut stuck = 0usize;
    let mut eff_sum = 0.0_f32;
    for (k, &uid) in mover_ids.iter().enumerate() {
        let ui = world.units.index_of(uid).unwrap();
        let px = world.units.pos_x[ui];
        let pz = world.units.pos_z[ui];
        let err = ((px - goal_x).powi(2) + (pz - goal_z).powi(2)).sqrt();
        let on_far_side = pz <= far_side_z_max;
        if on_far_side && err <= 7.5 {
            completed += 1;
            eff_sum += (ideal_bypass_len / arc_len[k].max(ideal_bypass_len)).clamp(0.0, 1.0);
        } else {
            stuck += 1;
            eprintln!(
                "  [WALL-MISS {}] k={} pos=({:.1},{:.1}) goal=({:.1},{:.1}) err={:.1} moving={} ord={:?}",
                name,
                k,
                px,
                pz,
                goal_x,
                goal_z,
                err,
                (world.units.flags[ui] & UNIT_FLAG_MOVING) != 0,
                world.units.order_queue[ui].front()
            );
        }
    }

    WallPathCaseReport {
        name,
        completion_pct: 100.0 * (completed as f32) / (n as f32),
        detour_efficiency: if completed > 0 {
            eff_sum / (completed as f32)
        } else {
            0.0
        },
        stuck_count: stuck,
        thrash_events: tel.angular_thrash_events,
        stutter_ticks: tel.stutter_ticks,
        overlap_pairs: tel.severe_ground_overlap_pairs,
    }
}

pub fn run_all_6_wall_cases() -> Vec<WallPathCaseReport> {
    let mut reports = Vec::with_capacity(6);

    // 1. inf_around_friendly_inf_wall: 4 Infantry blocked by an 8-unit fortified friendly wall
    {
        let mut w = make_open_arena();
        for k in 0..8 {
            let wx = 93.0 + (k as f32) * 2.0;
            let id = w.spawn_match_unit(UnitKind::Infantry, 0, 0, wx, 100.0, -FRAC_PI_2);
            let ui = w.units.index_of(id).unwrap();
            w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
        }
        let mut movers = Vec::new();
        for k in 0..4 {
            movers.push(w.spawn_match_unit(
                UnitKind::Infantry,
                0,
                0,
                97.0 + (k as f32) * 2.0,
                110.0,
                -FRAC_PI_2,
            ));
        }
        reports.push(run_wall_case(
            "inf_around_friendly_inf_wall",
            w,
            movers,
            100.0,
            84.0,
            96.0,
            32.0,
            400,
        ));
    }

    // 2. eng_around_friendly_inf_wall: 2 Engineers blocked by a 10-unit stationary friendly wall
    {
        let mut w = make_open_arena();
        for k in 0..10 {
            let wx = 91.0 + (k as f32) * 2.0;
            w.spawn_match_unit(UnitKind::Infantry, 0, 0, wx, 100.0, -FRAC_PI_2);
        }
        let movers = vec![
            w.spawn_match_unit(UnitKind::Engineer, 0, 0, 99.0, 110.0, -FRAC_PI_2),
            w.spawn_match_unit(UnitKind::Engineer, 0, 0, 101.5, 110.0, -FRAC_PI_2),
        ];
        reports.push(run_wall_case(
            "eng_around_friendly_inf_wall",
            w,
            movers,
            100.0,
            84.0,
            96.0,
            34.0,
            420,
        ));
    }

    // 3. tank_around_friendly_tank_wall: 3 Tanks blocked by a 7-unit stationary friendly Tank wall
    {
        let mut w = make_open_arena();
        for k in 0..7 {
            let wx = 88.0 + (k as f32) * 4.0;
            w.spawn_match_unit(UnitKind::Tank, 0, 0, wx, 100.0, -FRAC_PI_2);
        }
        let movers = vec![
            w.spawn_match_unit(UnitKind::Tank, 0, 0, 96.0, 112.0, -FRAC_PI_2),
            w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 112.0, -FRAC_PI_2),
            w.spawn_match_unit(UnitKind::Tank, 0, 0, 104.0, 112.0, -FRAC_PI_2),
        ];
        reports.push(run_wall_case(
            "tank_around_friendly_tank_wall",
            w,
            movers,
            100.0,
            80.0,
            95.0,
            44.0,
            500,
        ));
    }

    // 4. mixed_around_anchored_wall: Friendly wall anchored against impassable cliffs on the LEFT!
    //    Units MUST detect the blocked left side and cleanly flank RIGHT.
    {
        let mut w = make_open_arena();
        // Impassable cliff barrier on the left from x=60..87, z=96..104
        for iz in 96..=104 {
            for ix in 60..=87 {
                w.terrain.set_cell(ix, iz, TerrainCell::Cliff, 4.0);
            }
        }
        w.flow_fields = crate::pathfind::FlowFieldCache::new(w.terrain.width, w.terrain.height);
        // 5 stationary friendly Tanks sealing x=90..106 right against the cliff
        for k in 0..5 {
            let wx = 90.0 + (k as f32) * 4.0;
            w.spawn_match_unit(UnitKind::Tank, 0, 0, wx, 100.0, -FRAC_PI_2);
        }
        let movers = vec![
            w.spawn_match_unit(UnitKind::Tank, 0, 0, 94.0, 112.0, -FRAC_PI_2),
            w.spawn_match_unit(UnitKind::Tank, 0, 0, 99.0, 112.0, -FRAC_PI_2),
            w.spawn_match_unit(UnitKind::Infantry, 0, 0, 93.0, 108.0, -FRAC_PI_2),
            w.spawn_match_unit(UnitKind::Infantry, 0, 0, 96.0, 108.0, -FRAC_PI_2),
        ];
        reports.push(run_wall_case(
            "mixed_around_anchored_wall",
            w,
            movers,
            98.0,
            82.0,
            95.0,
            42.0,
            520,
        ));
    }

    // 5. close_target_behind_wall: 3 Tanks ordered to (100, 91) ONLY 9 tiles past a 6-Tank wall!
    //    Tests that crowd_r does NOT prematurely drop orders on the wrong side of the wall.
    {
        let mut w = make_open_arena();
        for k in 0..6 {
            let wx = 90.0 + (k as f32) * 4.0;
            w.spawn_match_unit(UnitKind::Tank, 0, 0, wx, 100.0, -FRAC_PI_2);
        }
        let movers = vec![
            w.spawn_match_unit(UnitKind::Tank, 0, 0, 96.0, 110.0, -FRAC_PI_2),
            w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 110.0, -FRAC_PI_2),
            w.spawn_match_unit(UnitKind::Tank, 0, 0, 104.0, 110.0, -FRAC_PI_2),
        ];
        reports.push(run_wall_case(
            "close_target_behind_wall",
            w,
            movers,
            100.0,
            91.0,
            96.0,
            34.0,
            500,
        ));
    }

    // 6. mixed_crossing_wall: 6 Infantry moving North across a slow 4-Tank East-bound convoy
    {
        let mut w = make_open_arena();
        let mut tanks = Vec::new();
        for k in 0..4 {
            tanks.push(w.spawn_match_unit(
                UnitKind::Tank,
                0,
                0,
                92.0 + (k as f32) * 4.2,
                100.0,
                0.0,
            ));
        }
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: tanks,
            x: 118.0,
            z: 100.0,
            shift_queue: false,
        });
        let mut movers = Vec::new();
        for k in 0..6 {
            movers.push(w.spawn_match_unit(
                UnitKind::Infantry,
                0,
                0,
                95.0 + (k as f32) * 2.0,
                110.0,
                -FRAC_PI_2,
            ));
        }
        reports.push(run_wall_case(
            "mixed_crossing_wall",
            w,
            movers,
            100.0,
            84.0,
            95.0,
            28.0,
            400,
        ));
    }

    reports
}

#[test]
fn friendly_wall_pathing_benchmark() {
    let reports = run_all_6_wall_cases();
    println!(
        "\n{:<32} {:>6} {:>6} {:>6} {:>5} {:>6} {:>5}",
        "Scenario", "Comp%", "Eff", "Stuck", "Thr", "Stut", "Ovl"
    );
    println!("{}", "-".repeat(72));
    let mut comp_sum = 0.0_f32;
    for r in &reports {
        comp_sum += r.completion_pct;
        println!(
            "{:<32} {:>5.1}% {:>6.3} {:>6} {:>5} {:>6} {:>5}",
            r.name,
            r.completion_pct,
            r.detour_efficiency,
            r.stuck_count,
            r.thrash_events,
            r.stutter_ticks,
            r.overlap_pairs
        );
    }
    let avg_comp = comp_sum / (reports.len() as f32);
    println!("{}", "-".repeat(72));
    println!("AVERAGE WALL-BYPASS COMPLETION: {avg_comp:.1}%\n");

    for r in &reports {
        assert!(
            r.completion_pct >= 100.0,
            "Friendly-wall scenario '{}' regressed completion_pct={:.1}% (expected 100.0%)",
            r.name,
            r.completion_pct
        );
        assert_eq!(
            r.stuck_count, 0,
            "Friendly-wall scenario '{}' had {} stuck units",
            r.name, r.stuck_count
        );
        assert_eq!(
            r.overlap_pairs, 0,
            "Friendly-wall scenario '{}' had {} severe overlap pairs",
            r.name, r.overlap_pairs
        );
        assert!(
            r.stutter_ticks <= 10,
            "Friendly-wall scenario '{}' had excessive stutter_ticks={}",
            r.name,
            r.stutter_ticks
        );
    }
}

#[test]
fn bugreport_tick75298_tank_routes_around_scattered_friendly_fortified_cluster() {
    // Reproduces bug report tick-75298: Tank #9979 stuck nose-to-sandbag against a scattered
    // diagonal cluster of friendly entrenched Infantry near a road bend while open grass
    // lies right beside it (tested both calm and while actively firing at a distant enemy!).
    for with_combat in [false, true] {
        let mut w = make_open_arena();
        // Horizontal-to-NE road bend matching tick-75298 screenshot
        for ix in 70..=104_u32 {
            for iz in 108..=112_u32 {
                w.terrain.set_cell(ix, iz, TerrainCell::Road, 1.0);
            }
        }
        for k in 0..22_u32 {
            for ox in 0..=4_u32 {
                w.terrain
                    .set_cell(102 + k + ox, 110 - k, TerrainCell::Road, 1.0);
            }
        }
        w.flow_fields = crate::pathfind::FlowFieldCache::new(w.terrain.width, w.terrain.height);

        // Scattered diagonal friendly fortified Infantry cluster right ahead of the Tank
        // (exact relative layout from tick-75298 screenshot: sandbag directly south of nose,
        // another south of that, 3 more staggered SE along road bend, 2 NW on grass)
        let fort_positions = [
            (100.0_f32, 102.6_f32), // directly nose-to-sandbag south of tank!
            (100.1, 106.4),
            (103.3, 104.0),
            (103.5, 107.6),
            (106.8, 105.6),
            (96.6, 94.2),
            (91.8, 91.6),
        ];
        for (fx, fz) in fort_positions {
            let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, fx, fz, 0.0);
            let ui = w.units.index_of(uid).unwrap();
            w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
        }
        // Flanking friendly tanks along the road bend
        w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.2, 111.4, -1.2);
        w.spawn_match_unit(UnitKind::Tank, 0, 0, 106.5, 110.2, -1.5);
        w.spawn_match_unit(UnitKind::Tank, 0, 0, 92.2, 98.2, -0.5);

        // Tank #9979 starting nose-to-sandbag facing South (+FRAC_PI_2) directly into (100.0, 102.6)
        let tank_id = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 100.0, FRAC_PI_2);

        if with_combat {
            // Enemy Tank to the NE so Tank #9979 actively fires while trying to route past sandbags
            let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 122.0, 88.0, std::f32::consts::PI);
            let ei = w.units.index_of(enemy).unwrap();
            w.units.hp[ei] = 5000.0;
            w.units.max_hp[ei] = 5000.0;
            w.units.weapon_cd[ei] = 999.0;
        }

        w.refresh_spatial_and_fow();
        // Order Tank #9979 South-Southeast across the road bend to (102.0, 122.0)
        w.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![tank_id],
            x: 102.0,
            z: 122.0,
            shift_queue: false,
        });

        for _ in 0..220 {
            w.step();
        }

        let ti = w.units.index_of(tank_id).expect("Tank alive");
        let px = w.units.pos_x[ti];
        let pz = w.units.pos_z[ti];
        let err = (px - 102.0).hypot(pz - 122.0);
        assert!(
            pz >= 115.0 && err <= 7.5,
            "tick-75298 regression (with_combat={with_combat}): Tank stuck nose-to-sandbag at ({px:.2},{pz:.2}), err={err:.2}, moving={}, ord={:?}",
            (w.units.flags[ti] & UNIT_FLAG_MOVING) != 0,
            w.units.order_queue[ti].front()
        );
    }
}
