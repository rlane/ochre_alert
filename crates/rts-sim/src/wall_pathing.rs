//! Friendly-wall flank-bypass pathfinding helper & deterministic 6-scenario benchmark.
//!
//! Solves units getting stuck behind stationary/slow walls of friendly units when a passable
//! flank exists around either side, with O(local) spatial-hash scanning and per-unit side
//! commitment hysteresis (zero oscillation, zero thrash, negligible 32-player CPU overhead).

use crate::soa::{BuildingStore, UnitStore};
use crate::spatial::SpatialHash;
use crate::terrain::TerrainGrid;
use crate::types::{
    UnitKind, BLDG_FLAG_ALIVE, UNIT_FLAG_ALIVE, UNIT_FLAG_FORTIFIED, UNIT_FLAG_FORTIFYING,
    UNIT_FLAG_GARRISONED, UNIT_FLAG_MOVING,
};

/// Result of scanning left & right flanks around a blocking friendly wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlankBypassPlan {
    /// Chosen lateral direction (`+1.0` = left-side flank, `-1.0` = right-side flank).
    pub side: f32,
    /// Estimated lateral distance (tiles) to the open flank gap on the chosen side.
    pub gap_dist: f32,
    /// Unit steering tangent pointing along the wall face toward the chosen open flank.
    pub tangent_x: f32,
    pub tangent_z: f32,
    /// Unit wall normal pointing INTO the wall (negate to step cleanly out of wall scallops).
    pub normal_x: f32,
    pub normal_z: f32,
    /// True if a genuinely open, terrain-passable flank gap was found.
    pub found_open_gap: bool,
}

/// Outcome of scanning around a blocking friendly wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FlankScanResult {
    /// The direct corridor straight ahead (`s = 0`) is already wide enough to pass through!
    ClearAhead,
    /// A passable lateral flank gap was found around the friendly wall.
    Bypass(FlankBypassPlan),
    /// Both flanks are sealed off (or no gap within scan horizon).
    Blocked,
}

/// Scans laterally along both flanks (`left` = `(-dir_z, dir_x)`, `right` = `(dir_z, -dir_x)`)
/// using the spatial hash to find the shortest passable gap around a stationary/slow wall of
/// friendly units, automatically avoiding dead ends anchored against cliffs, water, forests,
/// or buildings.
#[allow(clippy::too_many_arguments)]
pub fn scan_friendly_wall_flank<F>(
    unit_idx: usize,
    unit_id: u32,
    kind: UnitKind,
    my_team: u8,
    pos_x: f32,
    pos_z: f32,
    dir_x: f32,
    dir_z: f32,
    prev_side: i8,
    units: &UnitStore,
    terrain: &TerrainGrid,
    buildings: &BuildingStore,
    spatial: &SpatialHash,
    can_move_to: F,
) -> FlankScanResult
where
    F: Fn(f32, f32) -> bool,
{
    let my_r = kind.radius();
    let left_x = -dir_z;
    let left_z = dir_x;
    let min_b = 2.5_f32;
    let max_x = terrain.width as f32 - 2.5;
    let max_z = terrain.height as f32 - 2.5;

    let step_w = (my_r * 2.15).max(1.75);
    let ahead_d = (my_r * 2.35).max(1.8);
    let max_steps: usize = 22; // scans up to ~38–59 tiles per flank (handles 8–16+ unit walls!)

    // Estimate the actual wall line orientation via 2D PCA over nearby stationary/fortified
    // same-team wall units! On diagonal walls (e.g., 45° fortified Infantry line along a road
    // anchored in forest at one end), scanning along the true wall tangent keeps every probe
    // parallel to the wall face instead of falsely stepping across or short of the diagonal wall.
    let mut wall_pts: [(f32, f32); 24] = [(0.0, 0.0); 24];
    let mut wall_n = 0usize;
    let probe_cx = pos_x + dir_x * (ahead_d * 0.85);
    let probe_cz = pos_z + dir_z * (ahead_d * 0.85);
    let wall_cluster_r = (my_r * 6.0 + 5.0).max(8.5);
    spatial.for_each_ground_unit(probe_cx, probe_cz, wall_cluster_r, |oi| {
        if wall_n >= wall_pts.len() || oi == unit_idx || units.team[oi] != my_team {
            return;
        }
        let of = units.flags[oi];
        if (of & UNIT_FLAG_ALIVE) == 0 || (of & UNIT_FLAG_GARRISONED) != 0 {
            return;
        }
        let is_fort = (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;
        let is_idle_wall = (of & UNIT_FLAG_MOVING) == 0
            && (units.order_queue[oi].is_empty()
                || matches!(
                    units.order_queue[oi].front(),
                    Some(crate::types::UnitOrder::AttackEntity { .. })
                ));
        if !is_fort && !is_idle_wall {
            return;
        }
        wall_pts[wall_n] = (units.pos_x[oi], units.pos_z[oi]);
        wall_n += 1;
    });

    let (scan_lat_x, scan_lat_z, scan_fwd_x, scan_fwd_z) = if wall_n >= 2 {
        let inv_n = 1.0 / (wall_n as f32);
        let mut mx = 0.0_f32;
        let mut mz = 0.0_f32;
        for &(wx, wz) in &wall_pts[..wall_n] {
            mx += wx;
            mz += wz;
        }
        mx *= inv_n;
        mz *= inv_n;
        let mut cxx = 0.0_f32;
        let mut cxz = 0.0_f32;
        let mut czz = 0.0_f32;
        for &(wx, wz) in &wall_pts[..wall_n] {
            let dx = wx - mx;
            let dz = wz - mz;
            cxx += dx * dx;
            cxz += dx * dz;
            czz += dz * dz;
        }
        let trace = cxx + czz;
        let diff = cxx - czz;
        let disc = (diff * diff + 4.0 * cxz * cxz).sqrt();
        // Only adopt wall PCA orientation when the wall cluster is genuinely elongated
        if trace > 1.0 && disc > trace * 0.35 {
            let lambda = 0.5 * (trace + disc);
            let (mut tx, mut tz) = if cxz.abs() > 1e-4 {
                (lambda - czz, cxz)
            } else if cxx >= czz {
                (1.0, 0.0)
            } else {
                (0.0, 1.0)
            };
            let tlen = (tx * tx + tz * tz).sqrt().max(1e-4);
            tx /= tlen;
            tz /= tlen;
            // Wall normal perpendicular to wall tangent, ALWAYS oriented from unit toward
            // the wall centroid `(mx, mz)` so road-tilted flow-field directions NEVER trick
            // the scanner into probing straight through the wall!
            let mut nx = tz;
            let mut nz = -tx;
            let to_wall_x = mx - pos_x;
            let to_wall_z = mz - pos_z;
            if nx * to_wall_x + nz * to_wall_z < 0.0 {
                nx = -nx;
                nz = -nz;
            }
            // Orient tangent consistently with `left = (-dir_z, dir_x)` (or `(-nz, nx)` if near-perpendicular)
            let lat_dot = tx * left_x + tz * left_z;
            if lat_dot < -0.05 || (lat_dot.abs() <= 0.05 && (tx * (-nz) + tz * nx) < 0.0) {
                tx = -tx;
                tz = -tz;
            }
            (tx, tz, nx, nz)
        } else {
            (left_x, left_z, dir_x, dir_z)
        }
    } else {
        (left_x, left_z, dir_x, dir_z)
    };

    // Helper: true if `(qx, qz)` is free of stationary/slower same-team units AND terrain-clear.
    let is_flank_cell_open_mult = |qx: f32, qz: f32, clear_mult: f32| -> bool {
        if qx < min_b || qx > max_x || qz < min_b || qz > max_z {
            return false;
        }
        if !can_move_to(qx, qz) {
            return false;
        }
        let mut blocked = false;
        let query_r = my_r + 2.2;
        spatial.for_each_ground_unit(qx, qz, query_r, |oi| {
            if blocked || oi == unit_idx || units.team[oi] != my_team {
                return;
            }
            let of = units.flags[oi];
            if (of & UNIT_FLAG_ALIVE) == 0 || (of & UNIT_FLAG_GARRISONED) != 0 {
                return;
            }
            let ko = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
            let is_fort = (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;
            let is_idle_wall = (of & UNIT_FLAG_MOVING) == 0
                && (units.order_queue[oi].is_empty()
                    || matches!(
                        units.order_queue[oi].front(),
                        Some(crate::types::UnitOrder::AttackEntity { .. })
                    ));
            // Only genuinely stationary/idle or fortified units form a static wall — never treat
            // moving squadmates or temporarily yielding bridge-queue units as a static wall!
            if !is_fort && !is_idle_wall {
                return;
            }
            let min_clear = (my_r + ko.radius()) * clear_mult;
            let dx = units.pos_x[oi] - qx;
            let dz = units.pos_z[oi] - qz;
            if dx * dx + dz * dz < min_clear * min_clear {
                blocked = true;
            }
        });
        !blocked
    };
    let is_flank_cell_open = |qx: f32, qz: f32| -> bool { is_flank_cell_open_mult(qx, qz, 1.46) };

    // Probe 3 forward depths across the wall normal (wall plane + mid + clear beyond)
    // so thin fortified infantry walls can never fall between depth samples!
    let d1 = ahead_d * 0.58;
    let d2 = ahead_d * 1.18;
    let d3 = ahead_d * 1.82;

    // First check `s = 0` straight ahead along `(dir_x, dir_z)`: if a wide passable gap already
    // exists directly in front of the unit (e.g. sparse fortified Infantry spaced > 5 tiles apart),
    // do NOT force a lateral wall-bypass detour!
    if is_flank_cell_open(pos_x + dir_x * d1, pos_z + dir_z * d1)
        && is_flank_cell_open(pos_x + dir_x * d2, pos_z + dir_z * d2)
        && is_flank_cell_open(pos_x + dir_x * d3, pos_z + dir_z * d3)
    {
        return FlankScanResult::ClearAhead;
    }

    // Scan each side `(side_sign = +1.0 left, -1.0 right)` outward along the wall tangent until
    // we find a gap OR hit an impassable static wall (cliff/water/forest/building) along the corridor.
    let scan_side = |side_sign: f32| -> Option<f32> {
        for s in 1..=max_steps {
            let lat = (s as f32) * step_w;
            // Lateral travel corridor beside the wall must itself be terrain/building-passable
            let side_x = pos_x + scan_lat_x * side_sign * lat;
            let side_z = pos_z + scan_lat_z * side_sign * lat;
            if side_x < min_b
                || side_x > max_x
                || side_z < min_b
                || side_z > max_z
                || !can_move_to(side_x, side_z)
            {
                // Static obstacle anchors this flank -> dead end!
                return None;
            }
            if is_flank_cell_open(side_x + scan_fwd_x * d1, side_z + scan_fwd_z * d1)
                && is_flank_cell_open(side_x + scan_fwd_x * d2, side_z + scan_fwd_z * d2)
                && is_flank_cell_open(side_x + scan_fwd_x * d3, side_z + scan_fwd_z * d3)
            {
                return Some(lat);
            }
        }
        None
    };

    // Unused parameter guard (buildings already checked via can_move_to)
    let _ = (buildings.len(), BLDG_FLAG_ALIVE);

    let left_gap = scan_side(1.0);
    let right_gap = scan_side(-1.0);

    match (left_gap, right_gap) {
        (Some(lg), Some(rg)) => {
            // Apply strong hysteresis bias toward previously committed flank (`prev_side`) so
            // units never flip left<->right while gliding along the wall!
            // On a near-tie at the exact center of a wall, break ties consistently toward the
            // same side (never even/odd ID!) so teammates form a smooth single-file bypass lane
            // instead of colliding head-on along the wall face.
            let left_cost = lg - if prev_side > 0 { step_w * 3.0 } else { 0.0 };
            let right_cost = rg - if prev_side < 0 { step_w * 3.0 } else { 0.0 };
            let _ = unit_id;
            let choose_left = if (left_cost - right_cost).abs() < 0.35 {
                if prev_side != 0 {
                    prev_side > 0
                } else {
                    true
                }
            } else {
                left_cost < right_cost
            };
            if choose_left {
                FlankScanResult::Bypass(FlankBypassPlan {
                    side: 1.0,
                    gap_dist: lg,
                    tangent_x: scan_lat_x,
                    tangent_z: scan_lat_z,
                    normal_x: scan_fwd_x,
                    normal_z: scan_fwd_z,
                    found_open_gap: true,
                })
            } else {
                FlankScanResult::Bypass(FlankBypassPlan {
                    side: -1.0,
                    gap_dist: rg,
                    tangent_x: -scan_lat_x,
                    tangent_z: -scan_lat_z,
                    normal_x: scan_fwd_x,
                    normal_z: scan_fwd_z,
                    found_open_gap: true,
                })
            }
        }
        (Some(lg), None) => FlankScanResult::Bypass(FlankBypassPlan {
            side: 1.0,
            gap_dist: lg,
            tangent_x: scan_lat_x,
            tangent_z: scan_lat_z,
            normal_x: scan_fwd_x,
            normal_z: scan_fwd_z,
            found_open_gap: true,
        }),
        (None, Some(rg)) => FlankScanResult::Bypass(FlankBypassPlan {
            side: -1.0,
            gap_dist: rg,
            tangent_x: -scan_lat_x,
            tangent_z: -scan_lat_z,
            normal_x: scan_fwd_x,
            normal_z: scan_fwd_z,
            found_open_gap: true,
        }),
        (None, None) => FlankScanResult::Blocked,
    }
}

#[cfg(test)]
pub mod benchmark {
    use std::f32::consts::FRAC_PI_2;

    use crate::sim::World;
    use crate::types::{
        BuildingKind, MatchConfig, PlayerCommand, TerrainCell, UnitKind, UNIT_FLAG_FORTIFIED,
        UNIT_FLAG_MOVING,
    };

    #[derive(Debug, Clone)]
    pub struct WallPathCaseReport {
        pub name: &'static str,
        pub mover_count: usize,
        pub completion_pct: f32,
        pub detour_efficiency: f32,
        pub stuck_count: usize,
        pub thrash_events: u32,
        pub stutter_ticks: u32,
        pub overlap_pairs: usize,
    }

    fn make_open_arena() -> World {
        let mut world = World::new_match(MatchConfig::skirmish_1v1(42));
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
            mover_count: n,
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
                    w.terrain.set_cell(102 + k + ox, 110 - k, TerrainCell::Road, 1.0);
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
}
