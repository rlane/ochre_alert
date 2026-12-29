//! Formation layout, optimal non-crossing assignment, and deterministic hill-climb benchmark.
//!
//! See `docs/FORMATION_HILLCLIMB.md` for full iteration-by-iteration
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

    // Negative `spacing` encodes player formation parameters (tight-to-loose spacing multiplier,
    // explicit row depth, and front-vs-centered anchor).
    // Positive `spacing` preserves explicit span-based formation layouts (used by AI bots).
    let player_spec = decode_player_formation_spacing(spacing);
    let intended_span = if total_n <= 1 || player_spec.is_some() {
        0.0
    } else {
        spacing.max(0.1) * ((total_n - 1) as f32)
    };

    // Partition units by tactical rank (ground ranks ordered front-to-back, air independent).
    let ground_order = [UnitKind::Tank, UnitKind::Infantry, UnitKind::Engineer];
    let mut assignments: Vec<FormationAssignment> = Vec::with_capacity(total_n);

    // Collect non-empty ground groups first so we know archetype count & max count for ~square
    // default depth, and so centered formations can shift all ground ranks together before snapping.
    let ground_groups: Vec<(UnitKind, Vec<FormationUnitInput>)> = ground_order
        .into_iter()
        .filter_map(|kind| {
            let group: Vec<FormationUnitInput> =
                units.iter().copied().filter(|u| u.kind == kind).collect();
            if group.is_empty() {
                None
            } else {
                Some((kind, group))
            }
        })
        .collect();

    let max_ground_group = ground_groups
        .iter()
        .map(|(_, g)| g.len())
        .max()
        .unwrap_or(0);
    let default_ground_depth = default_formation_depth(max_ground_group, ground_groups.len());

    let spacing_mult = player_spec.map_or(1.0, |s| s.spacing_mult);
    #[allow(clippy::type_complexity)]
    let mut raw_ground_groups: Vec<(UnitKind, Vec<FormationUnitInput>, Vec<(f32, f32)>)> =
        Vec::with_capacity(ground_groups.len());
    let mut depth_cursor = 0.0_f32;
    let mut prev_ground_kind: Option<UnitKind> = None;

    for (kind, group) in ground_groups {
        if let Some(prev_k) = prev_ground_kind {
            depth_cursor +=
                (archetype_half_depth(prev_k) + archetype_half_depth(kind) + 0.55) * spacing_mult;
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
            player_spec,
            default_ground_depth,
            depth_cursor,
            terrain,
        );
        depth_cursor = end_depth;
        prev_ground_kind = Some(kind);
        raw_ground_groups.push((kind, group, raw_slots));
    }

    // Center-anchored player moves shift the whole ground block forward by half its total depth
    // so the clicked point sits in the middle of the formation.
    let centered = player_spec.is_some_and(|s| s.centered);
    let max_x = terrain.width as f32 - 2.5;
    let max_z = terrain.height as f32 - 2.5;
    if centered && depth_cursor > 1e-4 {
        let shift = depth_cursor * 0.5;
        let shift_x = -back_x * shift;
        let shift_z = -back_z * shift;
        for (_, _, slots) in &mut raw_ground_groups {
            for (sx, sz) in slots.iter_mut() {
                *sx = (*sx + shift_x).clamp(2.5, max_x);
                *sz = (*sz + shift_z).clamp(2.5, max_z);
            }
        }
    }

    // Track claimed ground slots `(x, z, radius)` so terrain-snapped slots NEVER overlap.
    let mut claimed_ground: Vec<(f32, f32, f32)> = Vec::with_capacity(total_n);
    for (kind, group, raw_slots) in raw_ground_groups {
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

    // Air layer (Helicopters): independent altitude layer starting directly on the anchor.
    let air_group: Vec<FormationUnitInput> =
        units.iter().copied().filter(|u| u.kind.is_air()).collect();
    if !air_group.is_empty() {
        let default_air_depth = default_formation_depth(air_group.len(), 1);
        let (mut air_slots, air_end_depth) = build_archetype_grid(
            UnitKind::Helicopter,
            air_group.len(),
            center_x,
            center_z,
            right_x,
            right_z,
            back_x,
            back_z,
            intended_span,
            player_spec,
            default_air_depth,
            0.0,
            terrain,
        );
        if centered && air_end_depth > 1e-4 {
            let shift = air_end_depth * 0.5;
            let shift_x = -back_x * shift;
            let shift_z = -back_z * shift;
            for (sx, sz) in &mut air_slots {
                *sx = (*sx + shift_x).clamp(2.5, max_x);
                *sz = (*sz + shift_z).clamp(2.5, max_z);
            }
        }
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

/// Player RMB-drag formation spacing constants:
/// - Short drag (`<= 3.0` tiles): tight `1.0x` minimum spacing.
/// - Long drag (`>= 22.0` tiles): loose `2.70x` lateral & row spacing.
pub const DRAG_TIGHT_TILES: f32 = 3.0;
pub const DRAG_LOOSE_TILES: f32 = 22.0;
pub const DRAG_MAX_SPACING_MULT: f32 = 2.70;

/// Sentinel base offset for packed negative player formation parameters in `spacing: f32`.
/// Values `<= -PACKED_FORMATION_BASE` carry `(centered, depth, spacing_mult)` with exact integer
/// representation in `f32`; negative values in `(-PACKED_FORMATION_BASE, 0)` carry raw `-drag_len`.
pub const PACKED_FORMATION_BASE: f32 = 1000.0;

/// Decoded player formation layout parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerFormationSpec {
    pub spacing_mult: f32,
    /// Target rows per archetype (`0` = default approximately square).
    pub depth: usize,
    /// `true` = center formation on `(center_x, center_z)`; `false` = anchor front line there.
    pub centered: bool,
}

/// Maps player RMB-drag length (in tiles) to a tight-to-loose spacing multiplier (`1.0..=2.70`).
#[inline]
pub fn drag_len_to_spacing_mult(drag_len: f32) -> f32 {
    let t = ((drag_len - DRAG_TIGHT_TILES) / (DRAG_LOOSE_TILES - DRAG_TIGHT_TILES)).clamp(0.0, 1.0);
    1.0 + (DRAG_MAX_SPACING_MULT - 1.0) * t
}

/// Default approximately square depth (rows per archetype) for a group.
#[inline]
pub fn default_formation_depth(max_group_count: usize, num_groups: usize) -> usize {
    if max_group_count <= 1 {
        return 1;
    }
    let eff = (max_group_count as f32) / (num_groups.max(1) as f32);
    (eff.sqrt().round() as usize).clamp(1, max_group_count)
}

/// Packs `(spacing_mult, depth, centered)` into a negative `f32` `spacing` sentinel.
#[inline]
pub fn encode_player_formation_spacing(spacing_mult: f32, depth: usize, centered: bool) -> f32 {
    let sp_norm = ((spacing_mult - 1.0) / (DRAG_MAX_SPACING_MULT - 1.0)).clamp(0.0, 1.0);
    let sp_q = (sp_norm * 255.0).round() as u32;
    let d_q = depth.min(127) as u32;
    let c_bit = u32::from(centered);
    let code = c_bit | (d_q << 1) | (sp_q << 8);
    -(PACKED_FORMATION_BASE + code as f32)
}

/// Decodes a `PlayerCommand::FormationMove` `spacing` value.
/// Returns `None` for non-negative `spacing` (AI bot explicit span-based formations).
#[inline]
pub fn decode_player_formation_spacing(spacing: f32) -> Option<PlayerFormationSpec> {
    if spacing >= 0.0 {
        return None;
    }
    if spacing <= -PACKED_FORMATION_BASE + 0.5 {
        let code = ((-spacing) - PACKED_FORMATION_BASE).round().max(0.0) as u32;
        let centered = (code & 1) != 0;
        let depth = ((code >> 1) & 0x7F) as usize;
        let sp_q = ((code >> 8) & 0xFF) as f32 / 255.0;
        let spacing_mult = 1.0 + sp_q * (DRAG_MAX_SPACING_MULT - 1.0);
        Some(PlayerFormationSpec {
            spacing_mult,
            depth,
            centered,
        })
    } else {
        Some(PlayerFormationSpec {
            spacing_mult: drag_len_to_spacing_mult(-spacing),
            depth: 0,
            centered: false,
        })
    }
}

/// Converts a player drag `(x0, z0) -> (x1, z1)` into `(center_x, center_z, facing_rad, spacing)`
/// with default approximately square depth and front-line anchor.
pub fn drag_line_to_formation_params(x0: f32, z0: f32, x1: f32, z1: f32) -> (f32, f32, f32, f32) {
    drag_line_to_formation_params_with_depth(x0, z0, x1, z1, 0, false)
}

/// Converts a player drag `(x0, z0) -> (x1, z1)` with explicit row `depth` (`0` = ~square) and
/// `centered` anchor flag into `(center_x, center_z, facing_rad, spacing)`.
pub fn drag_line_to_formation_params_with_depth(
    x0: f32,
    z0: f32,
    x1: f32,
    z1: f32,
    depth: usize,
    centered: bool,
) -> (f32, f32, f32, f32) {
    let dx = x1 - x0;
    let dz = z1 - z0;
    let len = (dx * dx + dz * dz).sqrt().max(0.1);
    let facing_rad = dz.atan2(dx);
    let spacing = if depth == 0 && !centered {
        -len.min(500.0)
    } else {
        encode_player_formation_spacing(drag_len_to_spacing_mult(len), depth, centered)
    };
    (x0, z0, facing_rad, spacing)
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
    player_spec: Option<PlayerFormationSpec>,
    default_depth: usize,
    start_depth: f32,
    terrain: &TerrainGrid,
) -> (Vec<(f32, f32)>, f32) {
    let min_step = archetype_min_spacing(kind);
    let row_depth = archetype_row_depth(kind);
    let max_x = terrain.width as f32 - 2.5;
    let max_z = terrain.height as f32 - 2.5;

    if let Some(spec) = player_spec {
        let rows = if spec.depth == 0 {
            default_depth
        } else {
            spec.depth
        }
        .clamp(1, count);
        let spacing_mult = spec.spacing_mult.clamp(1.0, DRAG_MAX_SPACING_MULT);
        let col_step = min_step * spacing_mult;
        let eff_row_depth = row_depth * spacing_mult;
        let base_cols = count / rows;
        let extra = count % rows;

        let mut slots = Vec::with_capacity(count);
        for row in 0..rows {
            let row_cols = base_cols + usize::from(row < extra);
            let depth = start_depth + (row as f32) * eff_row_depth;
            for c in 0..row_cols {
                let lateral = (c as f32 - (row_cols.saturating_sub(1) as f32) * 0.5) * col_step;
                let sx = (center_x + lateral * right_x + depth * back_x).clamp(2.5, max_x);
                let sz = (center_z + lateral * right_z + depth * back_z).clamp(2.5, max_z);
                slots.push((sx, sz));
            }
        }
        let end_depth = start_depth + ((rows.saturating_sub(1)) as f32) * eff_row_depth;
        return (slots, end_depth);
    }

    let max_fit_cols = if intended_span <= 0.1 {
        ((count as f32).sqrt().ceil() as usize).max(1)
    } else {
        ((intended_span / min_step).floor() as usize + 1).clamp(1, count)
    };
    let cols = max_fit_cols.clamp(1, count);
    let rows = count.div_ceil(cols);
    let col_step = if cols <= 1 {
        min_step
    } else if rows == 1 {
        (intended_span / ((cols - 1) as f32)).clamp(min_step, 8.0)
    } else {
        (intended_span / ((cols - 1) as f32)).clamp(min_step, min_step * 1.35)
    };

    let mut slots = Vec::with_capacity(count);
    for row in 0..rows {
        let remaining = count - row * cols;
        let row_cols = remaining.min(cols);
        let depth = start_depth + (row as f32) * row_depth;
        for c in 0..row_cols {
            let lateral = (c as f32 - (row_cols.saturating_sub(1) as f32) * 0.5) * col_step;
            let sx = (center_x + lateral * right_x + depth * back_x).clamp(2.5, max_x);
            let sz = (center_z + lateral * right_z + depth * back_z).clamp(2.5, max_z);
            slots.push((sx, sz));
        }
    }

    let end_depth = start_depth + ((rows.saturating_sub(1)) as f32) * row_depth;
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
        spatial.for_each_building(cx, cz, b_r + crate::types::MAX_BUILDING_HALF_EXTENT, |bi| {
            if b_hit
                || (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || !crate::types::BuildingKind::from_u8(buildings.kind[bi])
                    .is_some_and(crate::types::BuildingKind::is_solid)
            {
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
        let mut world = World::new_match(MatchConfig::on_proving_ground(2));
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

    /// The proving ground with its river, bridges and forests, for obstacle-adjacent formation testing.
    fn make_river_forest_world() -> World {
        let mut world = World::new_match(MatchConfig::on_proving_ground(2));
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
            t_ideal_sec = t_ideal_sec.max(d / world.vars.unit(kind).speed);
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
                if !world
                    .terrain
                    .is_unit_footprint_passable(kinds[k], px, pz, 0.0)
                {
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
            // Staged on the south-west bank, by the wood at (82, 137)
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
            // Order a 38-tile line right along the river bank, which it partly overlaps
            let spacing = 38.0 / 9.0;
            reports.push(run_case(
                "tank_10_near_river_forest",
                w,
                ids,
                114.0,
                126.0,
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
        let preview = world.preview_formation_slots(0, x0, z0, x1, z1, 0);
        assert_eq!(preview.len(), ids.len() * 2);

        let (cx, cz, facing_rad, spacing) = super::drag_line_to_formation_params(x0, z0, x1, z1);
        // Verify drag contract: anchored at (x0, z0), facing along (x1-x0, z1-z0), negative spacing = -drag_len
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
    fn player_drag_formation_tight_to_loose_spacing_wheel_depth_centered_and_tank_facing() {
        let mut world = make_open_arena();
        let mut inf_ids = Vec::new();
        for i in 0..9 {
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

        let span = |pts: &[f32]| -> (f32, f32, f32, f32) {
            let mut xs: Vec<f32> = pts.as_chunks::<2>().0.iter().map(|p| p[0]).collect();
            let mut zs: Vec<f32> = pts.as_chunks::<2>().0.iter().map(|p| p[1]).collect();
            xs.sort_by(|a, b| a.total_cmp(b));
            zs.sort_by(|a, b| a.total_cmp(b));
            (
                xs.last().unwrap() - xs.first().unwrap(),
                zs.last().unwrap() - zs.first().unwrap(),
                0.5 * (xs.first().unwrap() + xs.last().unwrap()),
                0.5 * (zs.first().unwrap() + zs.last().unwrap()),
            )
        };

        // 1. Default depth (0 -> ~square = 3x3 for 9 units), short drag (3 tiles North) -> tight 1.0x spacing
        let short_pts = world.preview_formation_slots(0, 110.0, 120.0, 110.0, 117.0, 0);
        assert_eq!(short_pts.len(), 18);
        let (short_lat, short_depth, _, _) = span(&short_pts);
        let expected_tight_lat = 2.0 * super::archetype_min_spacing(UnitKind::Infantry);
        let expected_tight_depth = 2.0 * super::archetype_row_depth(UnitKind::Infantry);
        assert!(
            (short_lat - expected_tight_lat).abs() < 0.2,
            "short drag should be tight 3x3 lat={expected_tight_lat:.2}, got {short_lat:.2}"
        );
        assert!(
            (short_depth - expected_tight_depth).abs() < 0.2,
            "short drag should be tight 3x3 depth={expected_tight_depth:.2}, got {short_depth:.2}"
        );

        // 2. Long drag (24 tiles North) with default depth -> loose 2.70x 3x3 spacing
        let long_pts = world.preview_formation_slots(0, 110.0, 120.0, 110.0, 96.0, 0);
        let (long_lat, long_depth, _, _) = span(&long_pts);
        assert!(
            (long_lat - expected_tight_lat * super::DRAG_MAX_SPACING_MULT).abs() < 0.25,
            "long drag should be loose 2.70x lat, got {long_lat:.2}"
        );
        assert!(
            (long_depth - expected_tight_depth * super::DRAG_MAX_SPACING_MULT).abs() < 0.25,
            "long drag should be loose 2.70x depth, got {long_depth:.2}"
        );

        // 3. Explicit wheel depth = 1 -> wide single line; depth = 9 -> single-file column
        let line_pts = world.preview_formation_slots(0, 110.0, 120.0, 110.0, 117.0, 1);
        let (line_lat, line_depth, _, _) = span(&line_pts);
        assert!(
            line_depth < 0.1,
            "depth=1 must be a single rank, got {line_depth:.2}"
        );
        assert!(
            (line_lat - 8.0 * super::archetype_min_spacing(UnitKind::Infantry)).abs() < 0.25,
            "depth=1 must place 9 abreast, got lat={line_lat:.2}"
        );

        let col_pts = world.preview_formation_slots(0, 110.0, 120.0, 110.0, 117.0, 9);
        let (col_lat, col_depth, _, _) = span(&col_pts);
        assert!(
            col_lat < 0.1,
            "depth=9 must be single-file, got lat={col_lat:.2}"
        );
        assert!(
            (col_depth - 8.0 * super::archetype_row_depth(UnitKind::Infantry)).abs() < 0.25,
            "depth=9 must be 9 deep, got depth={col_depth:.2}"
        );

        // 4. Centered anchor places midpoint of formation right on (center_x, center_z)
        let centered_spacing = super::encode_player_formation_spacing(1.5, 3, true);
        let decoded = super::decode_player_formation_spacing(centered_spacing).unwrap();
        assert!(decoded.centered);
        assert_eq!(decoded.depth, 3);
        assert!((decoded.spacing_mult - 1.5).abs() < 0.02);

        world.apply_player_command(PlayerCommand::FormationMove {
            player_id: 0,
            unit_ids: inf_ids.clone(),
            center_x: 80.0,
            center_z: 80.0,
            facing_rad: -FRAC_PI_2,
            spacing: centered_spacing,
            shift_queue: false,
        });
        let mut centered_flat = Vec::with_capacity(18);
        for &uid in &inf_ids {
            let ui = world.units.index_of(uid).unwrap();
            match world.units.order_queue[ui].front() {
                Some(&UnitOrder::FormationSlot { x, z, .. }) => {
                    centered_flat.push(x);
                    centered_flat.push(z);
                }
                other => panic!("expected FormationSlot, got {other:?}"),
            }
        }
        let (_, _, mid_x, mid_z) = span(&centered_flat);
        assert!(
            (mid_x - 80.0).abs() < 0.15 && (mid_z - 80.0).abs() < 0.15,
            "centered formation midpoint should be (80, 80), got ({mid_x:.2}, {mid_z:.2})"
        );

        // 5. Tanks ordered via drag orient their hulls to the drag facing on arrival!
        let mut w2 = make_open_arena();
        let t1 = w2.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 120.0, 0.0);
        let t2 = w2.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 126.0, 0.0);
        let (cx, cz, facing_rad, spacing) =
            super::drag_line_to_formation_params(112.0, 120.0, 112.0, 116.0);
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
