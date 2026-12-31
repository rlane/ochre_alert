//! Tests whether a unit's body fits between terrain and buildings.

use crate::soa::BuildingStore;
use crate::spatial::SpatialHash;
use crate::terrain::{TerrainGrid, FOOTPRINT_OFFSETS_8};
use crate::types::{BuildingKind, UnitKind, BLDG_FLAG_ALIVE, MAX_BUILDING_HALF_EXTENT};

// ---------------------------------------------------------------------------
// Footprint Building AABB Clearance Helpers
// ---------------------------------------------------------------------------

/// Checks whether a circle `(x, z, radius)` clears every alive building AABB via full scan
/// (used during spawn/build setup before the spatial hash is refreshed).
#[inline]
pub(super) fn is_clear_of_building_aabbs_scan(
    buildings: &BuildingStore,
    x: f32,
    z: f32,
    radius: f32,
) -> bool {
    let r_sq = radius * radius;
    for bi in 0..buildings.len() {
        if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
            || !BuildingKind::from_u8(buildings.kind[bi]).is_some_and(BuildingKind::is_solid)
        {
            continue;
        }
        let hx = (buildings.footprint_x[bi] as f32) * 0.5;
        let hz = (buildings.footprint_z[bi] as f32) * 0.5;
        let dx = ((x - buildings.pos_x[bi]).abs() - hx).max(0.0);
        let dz = ((z - buildings.pos_z[bi]).abs() - hz).max(0.0);
        if dx * dx + dz * dz < r_sq {
            return false;
        }
    }
    true
}

/// Checks whether a circle `(x, z, radius)` clears all nearby alive building AABBs using the spatial hash.
#[inline]
fn is_clear_of_building_aabbs(
    buildings: &BuildingStore,
    spatial: &SpatialHash,
    x: f32,
    z: f32,
    radius: f32,
) -> bool {
    let r_sq = radius * radius;
    let mut clear = true;
    spatial.for_each_building(x, z, radius + MAX_BUILDING_HALF_EXTENT, |bi| {
        if clear
            && (buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
            && BuildingKind::from_u8(buildings.kind[bi]).is_some_and(BuildingKind::is_solid)
        {
            let hx = (buildings.footprint_x[bi] as f32) * 0.5;
            let hz = (buildings.footprint_z[bi] as f32) * 0.5;
            let dx = ((x - buildings.pos_x[bi]).abs() - hx).max(0.0);
            let dz = ((z - buildings.pos_z[bi]).abs() - hz).max(0.0);
            if dx * dx + dz * dz < r_sq {
                clear = false;
            }
        }
    });
    clear
}

/// Checks whether center or any of the 8 perimeter points at `radius` falls strictly inside a building AABB.
#[inline]
pub(super) fn has_footprint_building_aabb_violation(
    buildings: &BuildingStore,
    spatial: &SpatialHash,
    x: f32,
    z: f32,
    radius: f32,
) -> bool {
    let mut violated = false;
    spatial.for_each_building(x, z, radius + MAX_BUILDING_HALF_EXTENT, |bi| {
        if violated
            || (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
            || !BuildingKind::from_u8(buildings.kind[bi]).is_some_and(BuildingKind::is_solid)
        {
            return;
        }
        let bx = buildings.pos_x[bi];
        let bz = buildings.pos_z[bi];
        let hx = (buildings.footprint_x[bi] as f32) * 0.5;
        let hz = (buildings.footprint_z[bi] as f32) * 0.5;
        if (x - bx).abs() < hx && (z - bz).abs() < hz {
            violated = true;
            return;
        }
        for &(ox, oz) in &FOOTPRINT_OFFSETS_8 {
            let px = x + ox * radius;
            let pz = z + oz * radius;
            if (px - bx).abs() < hx && (pz - bz).abs() < hz {
                violated = true;
                return;
            }
        }
    });
    violated
}

/// Computes an outward unit vector pushing a ground footprint away from any overlapping building AABBs.
pub(super) fn building_aabb_clearance_vector(
    buildings: &BuildingStore,
    spatial: &SpatialHash,
    x: f32,
    z: f32,
    radius: f32,
) -> (f32, f32, u32) {
    let r_sq = radius * radius;
    let mut push_x = 0.0_f32;
    let mut push_z = 0.0_f32;
    let mut viols = 0u32;
    spatial.for_each_building(x, z, radius + MAX_BUILDING_HALF_EXTENT, |bi| {
        if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
            || !BuildingKind::from_u8(buildings.kind[bi]).is_some_and(BuildingKind::is_solid)
        {
            return;
        }
        let bx = buildings.pos_x[bi];
        let bz = buildings.pos_z[bi];
        let hx = (buildings.footprint_x[bi] as f32) * 0.5;
        let hz = (buildings.footprint_z[bi] as f32) * 0.5;
        let rx = x - bx;
        let rz = z - bz;
        let dx = (rx.abs() - hx).max(0.0);
        let dz = (rz.abs() - hz).max(0.0);
        if dx * dx + dz * dz < r_sq {
            viols += 1;
            let len = (rx * rx + rz * rz).sqrt();
            if len > 1e-4 {
                push_x += rx / len;
                push_z += rz / len;
            } else {
                push_x += 1.0;
            }
        }
    });
    let len = (push_x * push_x + push_z * push_z).sqrt();
    if len > 1e-4 {
        (push_x / len, push_z / len, viols)
    } else {
        (0.0, 0.0, viols)
    }
}

/// Combined 8-point terrain + building occupancy + exact building AABB clearance check for a unit.
#[inline]
pub(super) fn is_unit_footprint_fully_clear(
    terrain: &TerrainGrid,
    buildings: &BuildingStore,
    spatial: &SpatialHash,
    kind: UnitKind,
    x: f32,
    z: f32,
    margin: f32,
) -> bool {
    if kind.is_air() {
        return terrain.is_terrain_passable(kind, x, z);
    }
    terrain.is_unit_footprint_passable(kind, x, z, margin)
        && is_clear_of_building_aabbs(buildings, spatial, x, z, kind.radius() + margin)
}
