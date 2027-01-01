//! 2D (ground plane) intersection tests.

use super::weapons::infantry_muzzle_world_pos;
use crate::soa::{BuildingStore, UnitStore};
use crate::terrain::TerrainGrid;

/// Exact 2D slab intersection of segment `(ox, oz) + t*(dx, dz)` (`t in [0, 1]`) with AABB `[min_x, max_x] x [min_z, max_z]`.
/// Returns `Some(0.0)` when the segment origin is already inside the AABB, or the earliest entry `t in [0, 1]`.
#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn seg_aabb_hit_2d(
    ox: f32,
    oz: f32,
    dx: f32,
    dz: f32,
    min_x: f32,
    max_x: f32,
    min_z: f32,
    max_z: f32,
) -> Option<f32> {
    let mut tmin = 0.0_f32;
    let mut tmax = 1.0_f32;

    if dx.abs() < 1e-6 {
        if ox < min_x || ox > max_x {
            return None;
        }
    } else {
        let inv = 1.0 / dx;
        let mut t1 = (min_x - ox) * inv;
        let mut t2 = (max_x - ox) * inv;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        tmin = tmin.max(t1);
        tmax = tmax.min(t2);
        if tmin > tmax {
            return None;
        }
    }

    if dz.abs() < 1e-6 {
        if oz < min_z || oz > max_z {
            return None;
        }
    } else {
        let inv = 1.0 / dz;
        let mut t1 = (min_z - oz) * inv;
        let mut t2 = (max_z - oz) * inv;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        tmin = tmin.max(t1);
        tmax = tmax.min(t2);
        if tmin > tmax {
            return None;
        }
    }

    Some(tmin)
}

/// Closest-approach + entry intersection test for 2D segment `(ox,oz) + t*(dx,dz)` with circle `(cx,cz,r)`.
/// Handles both boundary crossings and segments lying wholly inside the proximity circle.
#[inline]
pub(super) fn seg_circle_hit_2d(
    ox: f32,
    oz: f32,
    dx: f32,
    dz: f32,
    cx: f32,
    cz: f32,
    r: f32,
) -> Option<f32> {
    if let Some(t) = ray_circle_2d(ox, oz, dx, dz, cx, cz, r) {
        return Some(t);
    }
    let len_sq = dx * dx + dz * dz;
    let t = if len_sq > 1e-6 {
        (((cx - ox) * dx + (cz - oz) * dz) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let px = ox + dx * t;
    let pz = oz + dz * t;
    let d_sq = (px - cx).powi(2) + (pz - cz).powi(2);
    if d_sq <= r * r {
        Some(t)
    } else {
        None
    }
}

/// Computes closest intersection parameter `t in [0, 1]` of 2D segment `(ox,oz) + t*(dx,dz)` with circle `(cx,cz,r)`.
#[inline]
pub(super) fn ray_circle_2d(
    ox: f32,
    oz: f32,
    dx: f32,
    dz: f32,
    cx: f32,
    cz: f32,
    r: f32,
) -> Option<f32> {
    let fx = ox - cx;
    let fz = oz - cz;
    let a = dx * dx + dz * dz;
    if a < 1e-6 {
        return None;
    }
    let b = 2.0 * (fx * dx + fz * dz);
    let c = fx * fx + fz * fz - r * r;
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return None;
    }
    let sqrt_d = disc.sqrt();
    let t1 = (-b - sqrt_d) / (2.0 * a);
    if (0.0..=1.0).contains(&t1) {
        return Some(t1);
    }
    let t2 = (-b + sqrt_d) / (2.0 * a);
    if (0.0..=1.0).contains(&t2) {
        return Some(t2);
    }
    None
}

/// Shortest squared 2D distance from point `(px, pz)` to line segment `(ax, az) -> (bx, bz)`.
#[inline]
pub(super) fn point_to_segment_dist_sq_2d(
    px: f32,
    pz: f32,
    ax: f32,
    az: f32,
    bx: f32,
    bz: f32,
) -> f32 {
    let dx = bx - ax;
    let dz = bz - az;
    let len_sq = dx * dx + dz * dz;
    let t = if len_sq > 1e-6 {
        (((px - ax) * dx + (pz - az) * dz) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cx = ax + dx * t;
    let cz = az + dz * t;
    let ex = px - cx;
    let ez = pz - cz;
    ex * ex + ez * ez
}

/// Where segment `(ox, oz) + t*(dx, dz)` enters the footprint of building `bi`, grown by `pad`.
#[inline]
pub(super) fn seg_building_hit_2d(
    buildings: &BuildingStore,
    bi: usize,
    pad: f32,
    [ox, oz]: [f32; 2],
    [dx, dz]: [f32; 2],
) -> Option<f32> {
    let hx = (buildings.footprint_x[bi] as f32) * 0.5 + pad;
    let hz = (buildings.footprint_z[bi] as f32) * 0.5 + pad;
    seg_aabb_hit_2d(
        ox,
        oz,
        dx,
        dz,
        buildings.pos_x[bi] - hx,
        buildings.pos_x[bi] + hx,
        buildings.pos_z[bi] - hz,
        buildings.pos_z[bi] + hz,
    )
}

/// The longer side of the footprint of building `bi`, in tiles.
#[inline]
pub(super) fn longest_side(buildings: &BuildingStore, bi: usize) -> f32 {
    buildings.footprint_x[bi].max(buildings.footprint_z[bi]) as f32
}

/// Distance from the center of building `bi` along heading `angle` to exit its footprint
/// rectangle, grown by `margin` on each side.
#[inline]
pub(super) fn building_exit_dist(
    buildings: &BuildingStore,
    bi: usize,
    angle: f32,
    margin: f32,
) -> f32 {
    let hx = (buildings.footprint_x[bi] as f32) * 0.5 + margin;
    let hz = (buildings.footprint_z[bi] as f32) * 0.5 + margin;
    let ca = angle.cos().abs();
    let sa = angle.sin().abs();
    let tx = if ca > 1e-4 { hx / ca } else { f32::INFINITY };
    let tz = if sa > 1e-4 { hz / sa } else { f32::INFINITY };
    tx.min(tz)
}

/// World-space muzzle position for infantry unit `i` aiming along `aim_angle`.
/// Garrisoned infantry fire from just outside their building wall along `aim_angle`.
#[inline]
pub(crate) fn infantry_muzzle_pos(
    units: &UnitStore,
    buildings: &BuildingStore,
    i: usize,
    aim_angle: f32,
) -> [f32; 3] {
    let building_id = units.garrison_building_id[i];
    if building_id == 0 {
        return infantry_muzzle_world_pos(
            units.pos_x[i],
            units.pos_y[i],
            units.pos_z[i],
            aim_angle,
        );
    }
    if let Some(bi) = buildings.index_of(building_id) {
        let forward = building_exit_dist(buildings, bi, aim_angle, 0.45);
        return [
            buildings.pos_x[bi] + aim_angle.cos() * forward,
            buildings.pos_y[bi] + 1.2,
            buildings.pos_z[bi] + aim_angle.sin() * forward,
        ];
    }
    [
        units.pos_x[i] + aim_angle.cos() * 0.6,
        units.pos_y[i] + 1.2,
        units.pos_z[i] + aim_angle.sin() * 0.6,
    ]
}

/// Returns `true` if a straight-line bazooka rocket from `muzzle` to `target` clears
/// intervening terrain (stopping `stop_margin` tiles short of the target center so the
/// target's own footprint or bridge deck never false-triggers).
pub(crate) fn has_clear_bazooka_line(
    terrain: &TerrainGrid,
    muzzle: [f32; 3],
    target: [f32; 3],
    stop_margin: f32,
) -> bool {
    let dx = target[0] - muzzle[0];
    let dy = target[1] - muzzle[1];
    let dz = target[2] - muzzle[2];
    let horiz = dx.hypot(dz);
    let check_len = horiz - stop_margin;
    if check_len <= 0.5 {
        return true;
    }
    let max_x = (terrain.width as f32 - 1.0).max(0.0);
    let max_z = (terrain.height as f32 - 1.0).max(0.0);
    let max_t = (check_len / horiz).min(0.96);
    let steps = (check_len / 0.75).ceil().clamp(2.0, 48.0) as u32;
    for s in 1..=steps {
        let t = max_t * (s as f32) / (steps as f32);
        let x = (muzzle[0] + dx * t).clamp(0.0, max_x);
        let z = (muzzle[2] + dz * t).clamp(0.0, max_z);
        let y = muzzle[1] + dy * t;
        if terrain.sample_height(x, z) >= y - 0.02 {
            return false;
        }
    }
    true
}
