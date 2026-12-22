//! Formation layout, optimal non-crossing assignment, and deterministic hill-climb benchmark.
//!
//! See `/home/rlane/rts/docs/FORMATION_HILLCLIMB.md` for full iteration-by-iteration
//! benchmark results across all 8 tactical scenarios.

use crate::soa::BuildingStore;
use crate::spatial::SpatialHash;
use crate::terrain::TerrainGrid;
use crate::types::{UnitKind, BLDG_FLAG_ALIVE};

/// Minimum comfortable center-to-center lateral spacing per unit archetype (exceeds friendly
/// separation radius `2*r*1.48` so settled formation neighbors never push each other off-slot).
#[inline]
pub fn archetype_min_spacing(kind: UnitKind) -> f32 {
    match kind {
        UnitKind::Tank => 4.10,
        UnitKind::Helicopter => 4.00,
        UnitKind::Infantry | UnitKind::Engineer => 2.15,
    }
}

/// Depth step between consecutive rows of the same archetype.
#[inline]
fn archetype_row_depth(kind: UnitKind) -> f32 {
    match kind {
        UnitKind::Tank => 4.20,
        UnitKind::Helicopter => 4.10,
        UnitKind::Infantry | UnitKind::Engineer => 2.25,
    }
}

/// Half-depth envelope used when transitioning between different archetype ranks.
#[inline]
fn archetype_half_depth(kind: UnitKind) -> f32 {
    match kind {
        UnitKind::Tank => 1.85,
        UnitKind::Helicopter => 1.80,
        UnitKind::Infantry | UnitKind::Engineer => 1.05,
    }
}

/// Single unit input for formation layout + optimal assignment.
#[derive(Debug, Clone, Copy)]
pub struct FormationUnitInput {
    pub unit_idx: usize,
    pub kind: UnitKind,
    pub pos_x: f32,
    pub pos_z: f32,
}

/// Assigned formation slot output for a unit.
#[derive(Debug, Clone, Copy)]
pub struct FormationAssignment {
    pub unit_idx: usize,
    pub slot_x: f32,
    pub slot_z: f32,
    pub facing_rad: f32,
}

/// Computes radius-aware, multi-row, terrain-snapped, non-overlapping formation slots and
/// optimal non-crossing per-archetype Hungarian assignments.
#[allow(clippy::too_many_arguments)]
pub fn compute_formation_assignments(
    units: &[FormationUnitInput],
    center_x: f32,
    center_z: f32,
    facing_rad: f32,
    spacing: f32,
    terrain: &TerrainGrid,
    buildings: &BuildingStore,
    spatial: &SpatialHash,
) -> Vec<FormationAssignment> {
    let total_n = units.len();
    if total_n == 0 {
        return Vec::new();
    }

    let right_x = -facing_rad.sin();
    let right_z = facing_rad.cos();
    let back_x = -facing_rad.cos();
    let back_z = -facing_rad.sin();

    // Negative `spacing` encodes reversed-axis player RMB-drag length (`drag_len = -spacing`),
    // where short drags (<= 4 tiles) spread 8 abreast at generous 1.35x spacing and long drags
    // (>= 22 tiles) narrow continuously down to a single-file column (1 abreast).
    // Positive `spacing` preserves explicit span-based formation layouts (used by AI bots).
    let reversed_drag_len: Option<f32> = if spacing < 0.0 {
        Some(-spacing)
    } else {
        None
    };
    let intended_span = if total_n <= 1 || reversed_drag_len.is_some() {
        0.0
    } else {
        spacing.max(0.1) * ((total_n - 1) as f32)
    };

    // Partition units by tactical rank (ground ranks ordered front-to-back, air independent).
    let ground_order = [UnitKind::Tank, UnitKind::Infantry, UnitKind::Engineer];
    let mut assignments: Vec<FormationAssignment> = Vec::with_capacity(total_n);

    // Track claimed ground slots `(x, z, radius)` so terrain-snapped slots NEVER overlap.
    let mut claimed_ground: Vec<(f32, f32, f32)> = Vec::with_capacity(total_n);
    let mut depth_cursor = 0.0_f32;
    let mut prev_ground_kind: Option<UnitKind> = None;

    for kind in ground_order {
        let group: Vec<FormationUnitInput> =
            units.iter().copied().filter(|u| u.kind == kind).collect();
        if group.is_empty() {
            continue;
        }
        if let Some(prev_k) = prev_ground_kind {
            depth_cursor += archetype_half_depth(prev_k) + archetype_half_depth(kind) + 0.55;
        }
        let (raw_slots, end_depth) = build_archetype_grid(
            kind,
            group.len(),
            center_x,
            center_z,
            right_x,
            right_z,
            back_x,
            back_z,
            intended_span,
            reversed_drag_len,
            depth_cursor,
            terrain,
        );
        depth_cursor = end_depth;
        prev_ground_kind = Some(kind);

        // Snap each slot onto legal, building-clear, mutually non-overlapping ground.
        let mut snapped_slots: Vec<(f32, f32)> = Vec::with_capacity(group.len());
        let r = kind.radius();
        for (rx, rz) in raw_slots {
            let (sx, sz) = snap_ground_slot_clear(
                kind,
                rx,
                rz,
                back_x,
                back_z,
                terrain,
                buildings,
                spatial,
                &claimed_ground,
            );
            claimed_ground.push((sx, sz, r));
            snapped_slots.push((sx, sz));
        }

        // Optimal non-crossing Hungarian assignment within this archetype
        let unit_pos: Vec<(f32, f32)> = group.iter().map(|u| (u.pos_x, u.pos_z)).collect();
        let perm = assign_slots_optimal(&unit_pos, &snapped_slots);
        for (k, u) in group.iter().enumerate() {
            let (sx, sz) = snapped_slots[perm[k]];
            assignments.push(FormationAssignment {
                unit_idx: u.unit_idx,
                slot_x: sx,
                slot_z: sz,
                facing_rad,
            });
        }
    }

    // Air layer (Helicopters): independent altitude layer starting directly on the dragged line.
    let air_group: Vec<FormationUnitInput> = units
        .iter()
        .copied()
        .filter(|u| u.kind.is_air())
        .collect();
    if !air_group.is_empty() {
        let (air_slots, _) = build_archetype_grid(
            UnitKind::Helicopter,
            air_group.len(),
            center_x,
            center_z,
            right_x,
            right_z,
            back_x,
            back_z,
            intended_span,
            reversed_drag_len,
            0.0,
            terrain,
        );
        let unit_pos: Vec<(f32, f32)> = air_group.iter().map(|u| (u.pos_x, u.pos_z)).collect();
        let perm = assign_slots_optimal(&unit_pos, &air_slots);
        for (k, u) in air_group.iter().enumerate() {
            let (sx, sz) = air_slots[perm[k]];
            assignments.push(FormationAssignment {
                unit_idx: u.unit_idx,
                slot_x: sx,
                slot_z: sz,
                facing_rad,
            });
        }
    }

    assignments
}

/// Reversed-axis RMB-drag constants:
/// - Short drag (`<= 4.0` tiles): 8 abreast at generous `2.70x` lateral/row spacing (2x wider!).
/// - Long drag (`>= 22.0` tiles): single-file column (`1` abreast, `1.0x` normal spacing).
pub const REVERSED_DRAG_SHORT_TILES: f32 = 4.0;
pub const REVERSED_DRAG_LONG_TILES: f32 = 22.0;
pub const REVERSED_DRAG_MAX_COLS: usize = 8;
pub const REVERSED_DRAG_MAX_SPACING_MULT: f32 = 2.70;

/// Computes target column count (`1..=8`) and lateral/row spacing multiplier (`1.0..=2.70`)
/// from a reversed-axis RMB drag length in tiles.
#[inline]
pub fn reversed_drag_cols_and_spacing_mult(drag_len: f32) -> (usize, f32) {
    let t = ((drag_len - REVERSED_DRAG_SHORT_TILES)
        / (REVERSED_DRAG_LONG_TILES - REVERSED_DRAG_SHORT_TILES))
        .clamp(0.0, 1.0);
    let cols = (REVERSED_DRAG_MAX_COLS as f32 - ((REVERSED_DRAG_MAX_COLS - 1) as f32) * t)
        .round()
        .clamp(1.0, REVERSED_DRAG_MAX_COLS as f32) as usize;
    let spacing_mult =
        REVERSED_DRAG_MAX_SPACING_MULT - (REVERSED_DRAG_MAX_SPACING_MULT - 1.0) * t;
    (cols, spacing_mult)
}

/// Converts a reversed-axis player drag `(x0, z0) -> (x1, z1)` into `(center_x, center_z, facing_rad, spacing)`
/// matching `PlayerCommand::FormationMove` so preview dots and executed orders match identically:
/// - Anchor `(center_x, center_z)` = `(x0, z0)` (front line anchored at drag start).
/// - `facing_rad = atan2(z1 - z0, x1 - x0)` (units face directly along drag direction).
/// - `spacing = -max(0.1, hypot(x1 - x0, z1 - z0))` (negative sentinel carrying drag length).
pub fn drag_line_to_formation_params(
    x0: f32,
    z0: f32,
    x1: f32,
    z1: f32,
    _unit_count: usize,
) -> (f32, f32, f32, f32) {
    let dx = x1 - x0;
    let dz = z1 - z0;
    let len = (dx * dx + dz * dz).sqrt().max(0.1);
    let facing_rad = dz.atan2(dx);
    (x0, z0, facing_rad, -len)
}

#[allow(clippy::too_many_arguments)]
fn build_archetype_grid(
    kind: UnitKind,
    count: usize,
    center_x: f32,
    center_z: f32,
    right_x: f32,
    right_z: f32,
    back_x: f32,
    back_z: f32,
    intended_span: f32,
    reversed_drag_len: Option<f32>,
    start_depth: f32,
    terrain: &TerrainGrid,
) -> (Vec<(f32, f32)>, f32) {
    let min_step = archetype_min_spacing(kind);
    let row_depth = archetype_row_depth(kind);
    let max_x = terrain.width as f32 - 2.5;
    let max_z = terrain.height as f32 - 2.5;

    let (cols, col_step, eff_row_depth) = if let Some(drag_len) = reversed_drag_len {
        let (target_cols, spacing_mult) = reversed_drag_cols_and_spacing_mult(drag_len);
        let cols = target_cols.clamp(1, count);
        let step = if cols <= 1 {
            min_step
        } else {
            min_step * spacing_mult
        };
        let r_depth = row_depth * spacing_mult;
        (cols, step, r_depth)
    } else {
        let max_fit_cols = if intended_span <= 0.1 {
            ((count as f32).sqrt().ceil() as usize).max(1)
        } else {
            ((intended_span / min_step).floor() as usize + 1).clamp(1, count)
        };
        let cols = max_fit_cols.clamp(1, count);
        let rows = count.div_ceil(cols);
        let step = if cols <= 1 {
            min_step
        } else if rows == 1 {
            (intended_span / ((cols - 1) as f32)).clamp(min_step, 8.0)
        } else {
            (intended_span / ((cols - 1) as f32)).clamp(min_step, min_step * 1.35)
        };
        (cols, step, row_depth)
    };
    let rows = count.div_ceil(cols);

    let mut slots = Vec::with_capacity(count);
    for row in 0..rows {
        let remaining = count - row * cols;
        let row_cols = remaining.min(cols);
        let depth = start_depth + (row as f32) * eff_row_depth;
        for c in 0..row_cols {
            let lateral = (c as f32 - (row_cols.saturating_sub(1) as f32) * 0.5) * col_step;
            let sx = (center_x + lateral * right_x + depth * back_x).clamp(2.5, max_x);
            let sz = (center_z + lateral * right_z + depth * back_z).clamp(2.5, max_z);
            slots.push((sx, sz));
        }
    }

    let end_depth = start_depth + ((rows.saturating_sub(1)) as f32) * eff_row_depth;
    (slots, end_depth)
}

#[allow(clippy::too_many_arguments)]
fn snap_ground_slot_clear(
    kind: UnitKind,
    raw_x: f32,
    raw_z: f32,
    back_x: f32,
    back_z: f32,
    terrain: &TerrainGrid,
    buildings: &BuildingStore,
    spatial: &SpatialHash,
    claimed: &[(f32, f32, f32)],
) -> (f32, f32) {
    let margin = kind.footprint_clearance_margin() + 0.18;
    let r = kind.radius();
    let min_b = 2.5_f32;
    let max_x = terrain.width as f32 - 2.5;
    let max_z = terrain.height as f32 - 2.5;

    let is_valid = |cx: f32, cz: f32| -> bool {
        if cx < min_b || cx > max_x || cz < min_b || cz > max_z {
            return false;
        }
        if !terrain.is_unit_footprint_passable(kind, cx, cz, margin) {
            return false;
        }
        // Building AABB clearance via spatial hash
        let b_r = r + margin;
        let b_r_sq = b_r * b_r;
        let mut b_hit = false;
        spatial.for_each_building(cx, cz, b_r + 3.8, |bi| {
            if b_hit || (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                return;
            }
            let bx = buildings.pos_x[bi];
            let bz = buildings.pos_z[bi];
            let hx = (buildings.footprint_x[bi] as f32) * 0.5;
            let hz = (buildings.footprint_z[bi] as f32) * 0.5;
            let dx = ((cx - bx).abs() - hx).max(0.0);
            let dz = ((cz - bz).abs() - hz).max(0.0);
            if dx * dx + dz * dz < b_r_sq {
                b_hit = true;
            }
        });
        if b_hit {
            return false;
        }
        // Mutually non-overlapping with all previously claimed ground slots
        for &(ox, oz, orad) in claimed {
            let min_d = (r + orad) * 1.56;
            let dx = cx - ox;
            let dz = cz - oz;
            if dx * dx + dz * dz < min_d * min_d {
                return false;
            }
        }
        true
    };

    if is_valid(raw_x, raw_z) {
        return (raw_x, raw_z);
    }

    // Concentric spiral search biased gently toward `back` (inland behind front line)
    let mut best: Option<(f32, f32, f32)> = None; // (cost, x, z)
    let ring_step = 0.85_f32;
    for ring in 1..=24 {
        let rad = (ring as f32) * ring_step;
        let samples = (16 + ring * 2).min(48);
        for s in 0..samples {
            let ang = (s as f32) * std::f32::consts::TAU / (samples as f32);
            let cx = (raw_x + ang.cos() * rad).clamp(min_b, max_x);
            let cz = (raw_z + ang.sin() * rad).clamp(min_b, max_z);
            if is_valid(cx, cz) {
                let dx = cx - raw_x;
                let dz = cz - raw_z;
                let dist = (dx * dx + dz * dz).sqrt();
                // Slight preference for snapping inland (along `back`) rather than forward into water
                let back_dot = if dist > 1e-4 {
                    (dx * back_x + dz * back_z) / dist
                } else {
                    0.0
                };
                let cost = dist - back_dot * 0.65;
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, cx, cz));
                }
            }
        }
        if best.is_some() {
            break;
        }
    }

    if let Some((_, bx, bz)) = best {
        (bx, bz)
    } else {
        terrain.find_nearest_footprint_passable(kind, raw_x, raw_z, margin, 14)
    }
}

/// Computes an optimal 1-to-1 assignment `perm[unit_idx] = slot_idx` minimizing total squared
/// Euclidean distance `sum_i ||unit_pos[i] - slot_pos[perm[i]]||^2`.
///
/// Minimizing squared Euclidean distance is mathematically guaranteed to yield strictly
/// non-crossing straight-line assignments while balancing maximum travel distance.
/// Uses exact `O(N^3)` Hungarian (Kuhn-Munkres) for `N <= 64` and greedy + 2-opt swap
/// optimization for larger groups (`N > 64`).
pub fn assign_slots_optimal(unit_pos: &[(f32, f32)], slot_pos: &[(f32, f32)]) -> Vec<usize> {
    let n = unit_pos.len().min(slot_pos.len());
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![0];
    }
    if n <= 64 {
        hungarian_squared_dist(unit_pos, slot_pos, n)
    } else {
        greedy_two_opt_squared_dist(unit_pos, slot_pos, n)
    }
}

/// Exact `O(N^3)` Kuhn-Munkres (Hungarian) algorithm using `f64` potentials.
fn hungarian_squared_dist(
    unit_pos: &[(f32, f32)],
    slot_pos: &[(f32, f32)],
    n: usize,
) -> Vec<usize> {
    // 1-indexed tables for clean standard shortest-augmenting-path Kuhn-Munkres
    let mut u = vec![0.0_f64; n + 1];
    let mut v = vec![0.0_f64; n + 1];
    let mut p = vec![0usize; n + 1];
    let mut way = vec![0usize; n + 1];
    let mut minv = vec![f64::INFINITY; n + 1];
    let mut used = vec![false; n + 1];

    for i in 1..=n {
        p[0] = i;
        let mut j0 = 0usize;
        minv.fill(f64::INFINITY);
        used.fill(false);

        loop {
            used[j0] = true;
            let i0 = p[j0];
            let (ux, uz) = unit_pos[i0 - 1];
            let mut delta = f64::INFINITY;
            let mut j1 = 0usize;

            for j in 1..=n {
                if !used[j] {
                    let (sx, sz) = slot_pos[j - 1];
                    let dx = (ux - sx) as f64;
                    let dz = (uz - sz) as f64;
                    let cost = dx * dx + dz * dz;
                    let cur = cost - u[i0] - v[j];
                    if cur < minv[j] {
                        minv[j] = cur;
                        way[j] = j0;
                    }
                    if minv[j] < delta {
                        delta = minv[j];
                        j1 = j;
                    }
                }
            }

            for j in 0..=n {
                if used[j] {
                    u[p[j]] += delta;
                    v[j] -= delta;
                } else {
                    minv[j] -= delta;
                }
            }

            j0 = j1;
            if p[j0] == 0 {
                break;
            }
        }

        loop {
            let j1 = way[j0];
            p[j0] = p[j1];
            j0 = j1;
            if j0 == 0 {
                break;
            }
        }
    }

    let mut assignment = vec![0usize; n];
    for j in 1..=n {
        if p[j] > 0 {
            assignment[p[j] - 1] = j - 1;
        }
    }
    assignment
}

/// Fast deterministic greedy + 2-opt swap fallback for huge groups (`N > 64`).
fn greedy_two_opt_squared_dist(
    unit_pos: &[(f32, f32)],
    slot_pos: &[(f32, f32)],
    n: usize,
) -> Vec<usize> {
    let mut used = vec![false; n];
    let mut assign = vec![0usize; n];
    for i in 0..n {
        let (ux, uz) = unit_pos[i];
        let mut best_j = 0usize;
        let mut best_d = f32::INFINITY;
        for j in 0..n {
            if !used[j] {
                let dx = ux - slot_pos[j].0;
                let dz = uz - slot_pos[j].1;
                let d = dx * dx + dz * dz;
                if d < best_d {
                    best_d = d;
                    best_j = j;
                }
            }
        }
        used[best_j] = true;
        assign[i] = best_j;
    }

    // 2-opt pairwise uncrossing passes (converges quickly, capped at 12 passes)
    for _ in 0..12 {
        let mut improved = false;
        for a in 0..n {
            for b in (a + 1)..n {
                let sa = assign[a];
                let sb = assign[b];
                let cur = sq_dist(unit_pos[a], slot_pos[sa]) + sq_dist(unit_pos[b], slot_pos[sb]);
                let swapped =
                    sq_dist(unit_pos[a], slot_pos[sb]) + sq_dist(unit_pos[b], slot_pos[sa]);
                if swapped + 1e-4 < cur {
                    assign.swap(a, b);
                    improved = true;
                }
            }
        }
        if !improved {
            break;
        }
    }
    assign
}

#[inline]
fn sq_dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = a.0 - b.0;
    let dz = a.1 - b.1;
    dx * dx + dz * dz
}

#[cfg(test)]
pub mod benchmark {
    use std::f32::consts::{FRAC_PI_2, PI};

    use crate::sim::World;
    use crate::types::{
        BuildingKind, MatchConfig, PlayerCommand, TerrainCell, UnitKind, UnitOrder, SIM_TICK_DT,
        UNIT_FLAG_ALIVE, UNIT_FLAG_MOVING,
    };

    /// Quantitative metrics for a single formation benchmark scenario.
    #[derive(Debug, Clone)]
    pub struct FormationCaseReport {
        pub name: &'static str,
        pub unit_count: usize,
        pub completion_pct: f32,
        pub mean_err: f32,
        pub max_err: f32,
        pub early_stop_bunched_pct: f32,
        pub still_moving_pct: f32,
        pub path_tortuosity: f32,
        pub t95_sec: f32,
        pub t_ideal_sec: f32,
        pub thrash_events: u32,
        pub overlap_pairs: u32,
        pub slot_overlap_pairs: u32,
        pub fp_violations: u32,
        pub score: f32,
    }

    /// Creates a clean 128x128 open arena World for controlled formation physics scenarios.
    fn make_open_arena() -> World {
        let mut world = World::new_match(MatchConfig::skirmish_1v1(42));
        // Clear all pre-spawned units, buildings, scrap
        world.units = crate::soa::UnitStore::with_capacity(64);
        world.buildings = crate::soa::BuildingStore::with_capacity(16);
        world.scrap = crate::soa::ScrapStore::with_capacity(16);

        // Flatten terrain to clean Open ground (height = 1.0, dry river_sdf = +100.0)
        let w = world.terrain.width;
        let h = world.terrain.height;
        world.terrain.cells.fill(TerrainCell::Open as u8);
        world.terrain.heights.fill(1.0);
        world.terrain.building_occ.fill(0);
        world.terrain.river_sdf.fill(100.0);
        world.terrain.bridges.clear();
        world.flow_fields = crate::pathfind::FlowFieldCache::new(w, h);

        // Place distant anchor Barracks for Team 0 & Team 1 so match never terminates early
        world.spawn_match_building(BuildingKind::Barracks, 0, 0, 14.0, (h as f32) - 14.0, 1.0);
        world.spawn_match_building(BuildingKind::Barracks, 1, 1, (w as f32) - 14.0, 14.0, 1.0);
        world.players[0].unit_cap = 200;
        world.players[1].unit_cap = 200;
        world.refresh_spatial_and_fow();
        world
    }

    /// Creates the real 256x256 procedural map (with continuous river_sdf, bridges, forests)
    /// for obstacle-adjacent formation testing.
    fn make_river_forest_world() -> World {
        let mut world = World::new_match(MatchConfig::skirmish_1v1(42));
        world.units = crate::soa::UnitStore::with_capacity(64);
        // Keep team anchors far away so enemy fire never interferes with movement metrics
        world.players[0].unit_cap = 200;
        world.players[1].unit_cap = 200;
        world.spawn_match_building(BuildingKind::Barracks, 0, 0, 20.0, 236.0, 1.0);
        world.spawn_match_building(BuildingKind::Barracks, 1, 1, 236.0, 20.0, 1.0);
        world.refresh_spatial_and_fow();
        world
    }

    /// Runs a single formation scenario for up to `max_ticks` (default 400 = 20s) and scores it.
    #[allow(clippy::too_many_arguments)]
    fn run_case(
        name: &'static str,
        mut world: World,
        unit_ids: Vec<u32>,
        center_x: f32,
        center_z: f32,
        facing_rad: f32,
        spacing: f32,
        max_ticks: u32,
    ) -> FormationCaseReport {
        let n = unit_ids.len();
        world.refresh_spatial_and_fow();
        world.reset_motion_metrics();

        let start_pos: Vec<(f32, f32)> = unit_ids
            .iter()
            .map(|&uid| {
                let ui = world.units.index_of(uid).expect("unit alive");
                (world.units.pos_x[ui], world.units.pos_z[ui])
            })
            .collect();

        world.apply_player_command(PlayerCommand::FormationMove {
            player_id: 0,
            unit_ids: unit_ids.clone(),
            center_x,
            center_z,
            facing_rad,
            spacing,
            shift_queue: false,
        });

        // Capture each unit's authoritative assigned formation slot from its front order
        let mut assigned_slots: Vec<(f32, f32)> = Vec::with_capacity(n);
        let mut kinds: Vec<UnitKind> = Vec::with_capacity(n);
        let mut t_ideal_sec = 0.0_f32;
        for (k, &uid) in unit_ids.iter().enumerate() {
            let ui = world.units.index_of(uid).expect("unit alive");
            let kind = UnitKind::from_u8(world.units.kind[ui]).unwrap_or(UnitKind::Infantry);
            kinds.push(kind);
            let slot = match world.units.order_queue[ui].front() {
                Some(&UnitOrder::Move { x, z }) => (x, z),
                Some(&UnitOrder::FormationSlot { x, z, .. }) => (x, z),
                _ => (world.units.target_x[ui], world.units.target_z[ui]),
            };
            assigned_slots.push(slot);
            let d = ((slot.0 - start_pos[k].0).powi(2) + (slot.1 - start_pos[k].1).powi(2)).sqrt();
            t_ideal_sec = t_ideal_sec.max(d / kind.move_speed());
        }

        // Count slot-slot overlaps (assigned slots closer than 1.25 * (ri + rj) on same layer)
        let mut slot_overlap_pairs = 0u32;
        for a in 0..n {
            for b in (a + 1)..n {
                if kinds[a].is_air() != kinds[b].is_air() {
                    continue;
                }
                let min_d = (kinds[a].radius() + kinds[b].radius()) * 1.25;
                let dx = assigned_slots[a].0 - assigned_slots[b].0;
                let dz = assigned_slots[a].1 - assigned_slots[b].1;
                if dx * dx + dz * dz < min_d * min_d {
                    slot_overlap_pairs += 1;
                }
            }
        }

        // Step simulation, tracking t95 (first tick where >= 95% of units are within 0.85 tiles)
        let mut t95_tick: Option<u32> = None;
        let need_95 = ((n as f32) * 0.95).ceil() as usize;
        let mut early_stopped = vec![false; n];
        let mut arc_len = vec![0.0_f32; n];
        let mut prev_pos = start_pos.clone();

        for tick in 1..=max_ticks {
            world.step();
            let mut within_085 = 0usize;
            for (k, &uid) in unit_ids.iter().enumerate() {
                let ui = world.units.index_of(uid).expect("unit alive");
                let px = world.units.pos_x[ui];
                let pz = world.units.pos_z[ui];
                arc_len[k] += ((px - prev_pos[k].0).powi(2) + (pz - prev_pos[k].1).powi(2)).sqrt();
                prev_pos[k] = (px, pz);

                let err = ((px - assigned_slots[k].0).powi(2) + (pz - assigned_slots[k].1).powi(2))
                    .sqrt();
                if err <= 0.85 {
                    within_085 += 1;
                }
                let moving = (world.units.flags[ui] & UNIT_FLAG_MOVING) != 0;
                let no_order = world.units.order_queue[ui].is_empty();
                // Early stop: unit dropped its order and stopped while still > 1.5 tiles away
                if tick >= 20 && !moving && no_order && err > 1.5 {
                    early_stopped[k] = true;
                }
            }
            if t95_tick.is_none() && within_085 >= need_95 {
                t95_tick = Some(tick);
            }
        }

        // Compute final metrics
        let mut completed = 0usize;
        let mut err_sum = 0.0_f32;
        let mut max_err = 0.0_f32;
        let mut still_moving = 0usize;
        let mut tort_sum = 0.0_f32;
        let mut tort_cnt = 0usize;
        let mut fp_violations = 0u32;

        for (k, &uid) in unit_ids.iter().enumerate() {
            let ui = world.units.index_of(uid).expect("unit alive");
            let px = world.units.pos_x[ui];
            let pz = world.units.pos_z[ui];
            let err =
                ((px - assigned_slots[k].0).powi(2) + (pz - assigned_slots[k].1).powi(2)).sqrt();
            err_sum += err;
            max_err = max_err.max(err);
            if err <= 0.75 {
                completed += 1;
            } else {
                let mid_x = (px + assigned_slots[k].0) * 0.5;
                let mid_z = (pz + assigned_slots[k].1) * 0.5;
                let mid_cell = world.terrain.cell_at_world(mid_x, mid_z);
                let slot_cell = world
                    .terrain
                    .cell_at_world(assigned_slots[k].0, assigned_slots[k].1);
                let mid_sdf = world.terrain.sample_river_sdf(mid_x, mid_z);
                let slot_sdf = world
                    .terrain
                    .sample_river_sdf(assigned_slots[k].0, assigned_slots[k].1);
                eprintln!(
                    "  [MISS {}] k={} kind={:?} start=({:.1},{:.1}) pos=({:.1},{:.1}) slot=({:.1},{:.1}) err={:.2} moving={} stuck={} mid={:?}(sdf={:.2}) slot_cell={:?}(sdf={:.2})",
                    name,
                    k,
                    kinds[k],
                    start_pos[k].0,
                    start_pos[k].1,
                    px,
                    pz,
                    assigned_slots[k].0,
                    assigned_slots[k].1,
                    err,
                    (world.units.flags[ui] & UNIT_FLAG_MOVING) != 0,
                    world.units.stuck_ticks[ui],
                    mid_cell,
                    mid_sdf,
                    slot_cell,
                    slot_sdf
                );
            }
            if (world.units.flags[ui] & UNIT_FLAG_MOVING) != 0 {
                still_moving += 1;
            }
            let straight = ((assigned_slots[k].0 - start_pos[k].0).powi(2)
                + (assigned_slots[k].1 - start_pos[k].1).powi(2))
            .sqrt();
            if straight >= 2.0 {
                tort_sum += (arc_len[k] / straight).max(1.0);
                tort_cnt += 1;
            }
            if !kinds[k].is_air() {
                if !world.terrain.is_unit_footprint_passable(kinds[k], px, pz, 0.0) {
                    fp_violations += 1;
                } else {
                    // Check building overlap
                    for bi in 0..world.buildings.len() {
                        if (world.buildings.flags[bi] & crate::types::BLDG_FLAG_ALIVE) == 0 {
                            continue;
                        }
                        let bx = world.buildings.pos_x[bi];
                        let bz = world.buildings.pos_z[bi];
                        let hx = (world.buildings.footprint_x[bi] as f32) * 0.5;
                        let hz = (world.buildings.footprint_z[bi] as f32) * 0.5;
                        let dx = ((px - bx).abs() - hx).max(0.0);
                        let dz = ((pz - bz).abs() - hz).max(0.0);
                        if dx * dx + dz * dz < kinds[k].radius().powi(2) {
                            fp_violations += 1;
                            break;
                        }
                    }
                }
            }
        }

        // Physical unit-unit overlaps at settle time
        let mut overlap_pairs = 0u32;
        for a in 0..n {
            let ua = world.units.index_of(unit_ids[a]).expect("alive");
            if (world.units.flags[ua] & UNIT_FLAG_ALIVE) == 0 {
                continue;
            }
            for b in (a + 1)..n {
                if kinds[a].is_air() != kinds[b].is_air() {
                    continue;
                }
                let ub = world.units.index_of(unit_ids[b]).expect("alive");
                let min_d = (kinds[a].radius() + kinds[b].radius()) * 1.05;
                let dx = world.units.pos_x[ua] - world.units.pos_x[ub];
                let dz = world.units.pos_z[ua] - world.units.pos_z[ub];
                if dx * dx + dz * dz < min_d * min_d {
                    overlap_pairs += 1;
                }
            }
        }

        let completion_pct = 100.0 * (completed as f32) / (n as f32);
        let mean_err = err_sum / (n as f32);
        let early_stop_cnt = early_stopped.iter().filter(|&&b| b).count();
        let early_stop_bunched_pct = 100.0 * (early_stop_cnt as f32) / (n as f32);
        let still_moving_pct = 100.0 * (still_moving as f32) / (n as f32);
        let path_tortuosity = if tort_cnt > 0 {
            tort_sum / (tort_cnt as f32)
        } else {
            1.0
        };
        let max_sec = (max_ticks as f32) * SIM_TICK_DT;
        let t95_sec = t95_tick.map_or(max_sec, |t| (t as f32) * SIM_TICK_DT);
        let thrash_events = world.compute_pathing_telemetry().angular_thrash_events;

        // Composite Formation Quality Score (0..100)
        let s_comp = 35.0 * (completion_pct / 100.0);
        let s_early = 25.0 * (1.0 - (early_stop_bunched_pct / 100.0)).clamp(0.0, 1.0);
        let s_err = 20.0 * (1.0 - ((mean_err - 0.25).max(0.0) / 2.25)).clamp(0.0, 1.0);
        let s_tort = 10.0 * (1.0 - ((path_tortuosity - 1.15).max(0.0) / 0.85)).clamp(0.0, 1.0);
        let time_ratio = t95_sec / (t_ideal_sec + 1.5);
        let s_time = if t95_tick.is_none() {
            0.0
        } else {
            10.0 * (1.0 - ((time_ratio - 1.55).max(0.0) / 1.45)).clamp(0.0, 1.0)
        };
        let penalty = (fp_violations as f32) * 10.0
            + (overlap_pairs as f32) * 5.0
            + (thrash_events as f32) * 2.0
            + (slot_overlap_pairs as f32) * 3.0
            + (still_moving_pct / 100.0) * 15.0;
        let score = (s_comp + s_early + s_err + s_tort + s_time - penalty).clamp(0.0, 100.0);

        FormationCaseReport {
            name,
            unit_count: n,
            completion_pct,
            mean_err,
            max_err,
            early_stop_bunched_pct,
            still_moving_pct,
            path_tortuosity,
            t95_sec,
            t_ideal_sec,
            thrash_events,
            overlap_pairs,
            slot_overlap_pairs,
            fp_violations,
            score,
        }
    }

    pub fn run_all_8_cases() -> Vec<FormationCaseReport> {
        let mut reports = Vec::with_capacity(8);

        // 1. inf_12_short_drag: 12 Infantry onto a short 8-tile drag line -> multi-row wrap
        {
            let mut w = make_open_arena();
            let mut ids = Vec::new();
            for i in 0..12 {
                let col = (i % 4) as f32;
                let row = (i / 4) as f32;
                ids.push(w.spawn_match_unit(
                    UnitKind::Infantry,
                    0,
                    0,
                    90.0 + col * 2.2,
                    120.0 + row * 2.2,
                    0.0,
                ));
            }
            // Dragged 8-tile line along X at z=100, facing North (-PI/2)
            let spacing = 8.0 / 11.0;
            reports.push(run_case(
                "inf_12_short_drag",
                w,
                ids,
                96.0,
                100.0,
                -FRAC_PI_2,
                spacing,
                400,
            ));
        }

        // 2. inf_20_scrambled_wide_line: 20 Infantry with SoA order scrambled left<->right vs wide line
        {
            let mut w = make_open_arena();
            let mut ids = Vec::new();
            // Spawn units left-to-right across x=70..130, z=126, then scramble order!
            for i in 0..20 {
                // Reverse & interleave order so raw SoA indices cross massively!
                let scrambled_col = ((19 - i) * 7) % 20;
                let x = 70.0 + (scrambled_col as f32) * 3.0;
                let z = 126.0 + ((i % 2) as f32) * 2.0;
                ids.push(w.spawn_match_unit(UnitKind::Infantry, 0, 0, x, z, -FRAC_PI_2));
            }
            // Wide 48-tile line along X at z=104, facing North (-PI/2)
            let spacing = 48.0 / 19.0;
            reports.push(run_case(
                "inf_20_scrambled_wide_line",
                w,
                ids,
                100.0,
                104.0,
                -FRAC_PI_2,
                spacing,
                400,
            ));
        }

        // 3. tank_10_rotate_90deg: 10 Tanks rotating 90 deg from N-S column into E-W firing line
        {
            let mut w = make_open_arena();
            let mut ids = Vec::new();
            for i in 0..10 {
                let col = (i % 2) as f32;
                let row = (i / 2) as f32;
                ids.push(w.spawn_match_unit(
                    UnitKind::Tank,
                    0,
                    0,
                    82.0 + col * 4.2,
                    108.0 + row * 4.2,
                    0.0,
                ));
            }
            // Wide 38-tile E-W line at (110, 96) facing North (-PI/2)
            let spacing = 38.0 / 9.0;
            reports.push(run_case(
                "tank_10_rotate_90deg",
                w,
                ids,
                110.0,
                96.0,
                -FRAC_PI_2,
                spacing,
                450,
            ));
        }

        // 4. tank_10_reverse_180deg: 10 Tanks facing East reversing 180 deg into a line behind them
        {
            let mut w = make_open_arena();
            let mut ids = Vec::new();
            for i in 0..10 {
                let row = (i / 5) as f32;
                let col = (i % 5) as f32;
                ids.push(w.spawn_match_unit(
                    UnitKind::Tank,
                    0,
                    0,
                    124.0 + row * 4.5,
                    92.0 + col * 4.2,
                    0.0, // facing East (+X)
                ));
            }
            // Line behind them at x=104, facing West (PI), span=38 tiles
            let spacing = 38.0 / 9.0;
            reports.push(run_case(
                "tank_10_reverse_180deg",
                w,
                ids,
                104.0,
                100.0,
                PI,
                spacing,
                450,
            ));
        }

        // 5. mixed_12inf_6tank_line: 12 Infantry + 6 Tanks (different speeds & radii)
        {
            let mut w = make_open_arena();
            let mut ids = Vec::new();
            // Interleaved spawn order to stress mixed-unit assignment and speed differential
            for i in 0..6 {
                ids.push(w.spawn_match_unit(
                    UnitKind::Tank,
                    0,
                    0,
                    88.0 + (i as f32) * 4.4,
                    132.0,
                    -FRAC_PI_2,
                ));
                ids.push(w.spawn_match_unit(
                    UnitKind::Infantry,
                    0,
                    0,
                    87.0 + (i as f32) * 4.4,
                    125.0,
                    -FRAC_PI_2,
                ));
                ids.push(w.spawn_match_unit(
                    UnitKind::Infantry,
                    0,
                    0,
                    89.2 + (i as f32) * 4.4,
                    127.2,
                    -FRAC_PI_2,
                ));
            }
            // 26-tile front line at (102, 102) facing North (-PI/2)
            let spacing = 26.0 / 17.0;
            reports.push(run_case(
                "mixed_12inf_6tank_line",
                w,
                ids,
                102.0,
                102.0,
                -FRAC_PI_2,
                spacing,
                450,
            ));
        }

        // 6. inf_16_bunched_fanout: 16 tightly clustered Infantry fanning out into a spaced line
        {
            let mut w = make_open_arena();
            let mut ids = Vec::new();
            for i in 0..16 {
                let col = (i % 4) as f32;
                let row = (i / 4) as f32;
                ids.push(w.spawn_match_unit(
                    UnitKind::Infantry,
                    0,
                    0,
                    98.0 + col * 1.45,
                    118.0 + row * 1.45,
                    -FRAC_PI_2,
                ));
            }
            // 32-tile wide line at (100, 100) facing North (-PI/2)
            let spacing = 32.0 / 15.0;
            reports.push(run_case(
                "inf_16_bunched_fanout",
                w,
                ids,
                100.0,
                100.0,
                -FRAC_PI_2,
                spacing,
                400,
            ));
        }

        // 7. tank_10_near_river_forest: 10 Tanks ordered onto a line partially overlapping a river/forest edge
        {
            let mut w = make_river_forest_world();
            // Find an open staging zone near the central river bank (river cuts roughly along x+z=256)
            // On seed 42 1v1 Temperate River Town, SW bank around (92, 134) borders the river & forest!
            let mut ids = Vec::new();
            for i in 0..10 {
                let col = (i % 5) as f32;
                let row = (i / 5) as f32;
                let sx = 76.0 + col * 4.5;
                let sz = 148.0 + row * 4.5;
                let (px, pz) = w.terrain.find_nearest_footprint_passable(
                    UnitKind::Tank,
                    sx,
                    sz,
                    UnitKind::Tank.footprint_clearance_margin(),
                    10,
                );
                ids.push(w.spawn_match_unit(UnitKind::Tank, 0, 0, px, pz, -0.78));
            }
            // Order a 38-tile line right along/partially overlapping the river & forest edge near (106, 134)
            let spacing = 38.0 / 9.0;
            reports.push(run_case(
                "tank_10_near_river_forest",
                w,
                ids,
                106.0,
                134.0,
                -0.78,
                spacing,
                500,
            ));
        }

        // 8. heli_6_air_line: 6 Helicopters forming an air strike line
        {
            let mut w = make_open_arena();
            let mut ids = Vec::new();
            for i in 0..6 {
                let idx = (5 - i) as f32;
                ids.push(w.spawn_match_unit(
                    UnitKind::Helicopter,
                    0,
                    0,
                    86.0 + idx * 4.5,
                    136.0 + ((i % 2) as f32) * 3.5,
                    -FRAC_PI_2,
                ));
            }
            // 24-tile air strike line at (100, 96) facing North (-PI/2)
            let spacing = 24.0 / 5.0;
            reports.push(run_case(
                "heli_6_air_line",
                w,
                ids,
                100.0,
                96.0,
                -FRAC_PI_2,
                spacing,
                400,
            ));
        }

        reports
    }

    #[test]
    fn formation_hillclimb_benchmark() {
        let reports = run_all_8_cases();
        println!(
            "\n{:<28} {:>6} {:>7} {:>7} {:>8} {:>6} {:>6} {:>6} {:>5} {:>4} {:>4} {:>4} {:>6}",
            "Scenario",
            "Comp%",
            "MeanE",
            "MaxE",
            "Early%",
            "Move%",
            "Tort",
            "t95s",
            "Thr",
            "Ovl",
            "Slo",
            "FPV",
            "Score"
        );
        println!("{}", "-".repeat(114));
        let mut sum_score = 0.0_f32;
        for r in &reports {
            sum_score += r.score;
            println!(
                "{:<28} {:>5.1}% {:>7.3} {:>7.3} {:>7.1}% {:>5.1}% {:>6.3} {:>5.2}s {:>5} {:>4} {:>4} {:>4} {:>6.2}",
                r.name,
                r.completion_pct,
                r.mean_err,
                r.max_err,
                r.early_stop_bunched_pct,
                r.still_moving_pct,
                r.path_tortuosity,
                r.t95_sec,
                r.thrash_events,
                r.overlap_pairs,
                r.slot_overlap_pairs,
                r.fp_violations,
                r.score
            );
        }
        let avg_score = sum_score / (reports.len() as f32);
        println!("{}", "-".repeat(114));
        println!("COMPOSITE AVERAGE SCORE: {avg_score:.2} / 100.00\n");

        // Regression quality gates from Track 2 formation hill-climb
        assert!(
            avg_score >= 97.0,
            "Formation composite score regressed below 97.0: got {avg_score:.2}"
        );
        for r in &reports {
            assert!(
                r.early_stop_bunched_pct == 0.0,
                "Scenario '{}' regressed early_stop_bunched_pct={:.1}% (expected 0.0%)",
                r.name,
                r.early_stop_bunched_pct
            );
            assert!(
                r.completion_pct >= 98.0,
                "Scenario '{}' regressed completion_pct={:.1}% (expected >= 98.0%)",
                r.name,
                r.completion_pct
            );
            assert!(
                r.mean_err < 0.25,
                "Scenario '{}' regressed mean_err={:.3} (expected < 0.25)",
                r.name,
                r.mean_err
            );
            assert_eq!(
                r.fp_violations, 0,
                "Scenario '{}' had {} footprint violations",
                r.name, r.fp_violations
            );
            assert_eq!(
                r.overlap_pairs, 0,
                "Scenario '{}' had {} overlap pairs",
                r.name, r.overlap_pairs
            );
            assert_eq!(
                r.slot_overlap_pairs, 0,
                "Scenario '{}' had {} overlapping assigned slots",
                r.name, r.slot_overlap_pairs
            );
            assert_eq!(
                r.thrash_events, 0,
                "Scenario '{}' had {} angular thrash events",
                r.name, r.thrash_events
            );
        }
    }

    #[test]
    fn preview_formation_slots_matches_executed_formation_move_exactly() {
        let mut world = make_river_forest_world();
        let mut ids = Vec::new();
        for i in 0..8 {
            let (px, pz) = world.terrain.find_nearest_footprint_passable(
                UnitKind::Infantry,
                60.0 + (i as f32) * 2.5,
                190.0,
                UnitKind::Infantry.footprint_clearance_margin(),
                8,
            );
            ids.push(world.spawn_match_unit(UnitKind::Infantry, 0, 0, px, pz, 0.0));
        }
        for i in 0..4 {
            let (px, pz) = world.terrain.find_nearest_footprint_passable(
                UnitKind::Tank,
                60.0 + (i as f32) * 4.5,
                196.0,
                UnitKind::Tank.footprint_clearance_margin(),
                8,
            );
            ids.push(world.spawn_match_unit(UnitKind::Tank, 0, 0, px, pz, 0.0));
        }
        world.select_entity_ids(0, &ids);
        world.refresh_spatial_and_fow();

        let (x0, z0, x1, z1) = (78.0, 172.0, 94.0, 166.0);
        let preview = world.preview_formation_slots(0, x0, z0, x1, z1);
        assert_eq!(preview.len(), ids.len() * 2);

        let (cx, cz, facing_rad, spacing) =
            super::drag_line_to_formation_params(x0, z0, x1, z1, ids.len());
        // Verify reversed-axis contract: anchored at (x0, z0), facing along (x1-x0, z1-z0), negative spacing = -drag_len
        assert!((cx - x0).abs() < 1e-4 && (cz - z0).abs() < 1e-4);
        let expected_facing = (z1 - z0).atan2(x1 - x0);
        assert!(crate::types::wrap_angle(facing_rad - expected_facing).abs() < 1e-4);
        assert!(spacing < 0.0);
        world.apply_player_command(PlayerCommand::FormationMove {
            player_id: 0,
            unit_ids: ids.clone(),
            center_x: cx,
            center_z: cz,
            facing_rad,
            spacing,
            shift_queue: false,
        });

        let mut executed: Vec<(f32, f32)> = ids
            .iter()
            .map(|&uid| {
                let ui = world.units.index_of(uid).unwrap();
                match world.units.order_queue[ui].front() {
                    Some(&UnitOrder::FormationSlot { x, z, .. }) => (x, z),
                    other => panic!("expected FormationSlot, got {other:?}"),
                }
            })
            .collect();
        let mut preview_pts: Vec<(f32, f32)> = preview
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| (c[0], c[1]))
            .collect();
        executed.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
        preview_pts.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));

        for (p, e) in preview_pts.iter().zip(executed.iter()) {
            assert!(
                (p.0 - e.0).abs() < 1e-4 && (p.1 - e.1).abs() < 1e-4,
                "preview slot {p:?} != executed slot {e:?}"
            );
        }
    }

    #[test]
    fn reversed_axis_drag_formation_width_columns_and_tank_facing() {
        let mut world = make_open_arena();
        let mut inf_ids = Vec::new();
        for i in 0..8 {
            inf_ids.push(world.spawn_match_unit(
                UnitKind::Infantry,
                0,
                0,
                100.0 + (i as f32) * 2.0,
                150.0,
                0.0,
            ));
        }
        world.select_entity_ids(0, &inf_ids);
        world.refresh_spatial_and_fow();

        // 1. Short drag (3 tiles North: -Z) -> 8 abreast along X at 2x wider ~2.70x spacing!
        let short_pts = world.preview_formation_slots(0, 110.0, 120.0, 110.0, 117.0);
        assert_eq!(short_pts.len(), 16);
        let mut xs: Vec<f32> = short_pts.as_chunks::<2>().0.iter().map(|p| p[0]).collect();
        let mut zs: Vec<f32> = short_pts.as_chunks::<2>().0.iter().map(|p| p[1]).collect();
        xs.sort_by(|a, b| a.total_cmp(b));
        zs.sort_by(|a, b| a.total_cmp(b));
        let short_lat_span = xs.last().unwrap() - xs.first().unwrap();
        let short_depth_span = zs.last().unwrap() - zs.first().unwrap();
        let expected_lat = 7.0 * super::archetype_min_spacing(UnitKind::Infantry) * 2.70;
        assert!(
            (short_lat_span - expected_lat).abs() < 0.25,
            "short drag should lay 8 abreast at ~2.70x spacing ({expected_lat:.2}), got {short_lat_span:.2}"
        );
        assert!(
            short_depth_span < 0.1,
            "short drag of 8 units should fit in 1 single rank, got depth span {short_depth_span:.2}"
        );

        // 2. Mid drag (13 tiles North) -> ~4 abreast (2 rows)
        let mid_pts = world.preview_formation_slots(0, 110.0, 120.0, 110.0, 107.0);
        let mut mxs: Vec<f32> = mid_pts.as_chunks::<2>().0.iter().map(|p| p[0]).collect();
        let mut mzs: Vec<f32> = mid_pts.as_chunks::<2>().0.iter().map(|p| p[1]).collect();
        mxs.sort_by(|a, b| a.total_cmp(b));
        mzs.sort_by(|a, b| a.total_cmp(b));
        let mid_lat_span = mxs.last().unwrap() - mxs.first().unwrap();
        let mid_depth_span = mzs.last().unwrap() - mzs.first().unwrap();
        assert!(
            mid_lat_span < short_lat_span - 4.0 && mid_lat_span > 2.0,
            "mid drag should narrow formation width cleanly: {mid_lat_span:.2} vs short {short_lat_span:.2}"
        );
        assert!(
            mid_depth_span > 1.5,
            "mid drag should form multiple rows, got depth {mid_depth_span:.2}"
        );

        // 3. Long drag (24 tiles North) -> single-file column (1 abreast along depth +Z)
        let long_pts = world.preview_formation_slots(0, 110.0, 120.0, 110.0, 96.0);
        let mut lxs: Vec<f32> = long_pts.as_chunks::<2>().0.iter().map(|p| p[0]).collect();
        let mut lzs: Vec<f32> = long_pts.as_chunks::<2>().0.iter().map(|p| p[1]).collect();
        lxs.sort_by(|a, b| a.total_cmp(b));
        lzs.sort_by(|a, b| a.total_cmp(b));
        let long_lat_span = lxs.last().unwrap() - lxs.first().unwrap();
        let long_depth_span = lzs.last().unwrap() - lzs.first().unwrap();
        assert!(
            long_lat_span < 0.1,
            "long drag >= 22 tiles must produce 1-abreast single-file column, got lat span {long_lat_span:.2}"
        );
        assert!(
            long_depth_span > 14.0,
            "single-file column of 8 infantry should extend > 14 tiles deep, got {long_depth_span:.2}"
        );

        // 4. Tanks ordered via reversed-axis drag orient their hulls to the drag facing on arrival!
        let mut w2 = make_open_arena();
        let t1 = w2.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 120.0, 0.0);
        let t2 = w2.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 126.0, 0.0);
        let (cx, cz, facing_rad, spacing) =
            super::drag_line_to_formation_params(112.0, 120.0, 112.0, 116.0, 2);
        assert!((facing_rad - (-FRAC_PI_2)).abs() < 1e-4);
        w2.apply_player_command(PlayerCommand::FormationMove {
            player_id: 0,
            unit_ids: vec![t1, t2],
            center_x: cx,
            center_z: cz,
            facing_rad,
            spacing,
            shift_queue: false,
        });
        for _ in 0..160 {
            w2.step();
        }
        for tid in [t1, t2] {
            let ui = w2.units.index_of(tid).unwrap();
            let err = crate::types::wrap_angle(w2.units.hull_heading[ui] - (-FRAC_PI_2)).abs();
            assert!(
                err < 0.12,
                "Tank must orient hull to drag facing (-PI/2) upon FormationSlot arrival, err={err:.3}"
            );
        }
    }
}
