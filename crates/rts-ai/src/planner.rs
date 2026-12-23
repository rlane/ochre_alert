//! Where a building may stand, by what a bot's team can see.

use rts_sim::terrain::footprint_tile_bounds;
use rts_sim::types::{BuildingKind, TerrainCell};

use crate::observe::{BotObservation, ObservedBuilding};

/// Minimum Chebyshev tile clearance from any `TerrainCell::Forest` tile (matches `rts-sim`).
pub const AI_BUILDING_FOREST_CLEARANCE_TILES: i32 = 4;

/// Minimum edge-to-edge Chebyshev gap (tiles) between same-team production buildings
/// (matches `rts-sim`'s `6.0`-tile keep-out plus `0.55`-tile rounding safety margin).
pub const AI_SAME_TEAM_BUILDING_KEEPOUT_TILES: f32 = 6.55;

/// Checks if a building footprint centered at `(cx, cz)` is clear of impassable terrain,
/// respects the `4`-tile forest clearance, respects the `6`-tile edge-to-edge same-team
/// production building keep-out, and maintains `other_spacing` clearance from other buildings.
///
/// Strictly uses only static terrain cells + FoW-visible buildings (no maphack!).
pub fn is_valid_build_site_with_spacing(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    cx: f32,
    cz: f32,
    other_spacing: f32,
) -> bool {
    let (fx, fz) = kind.footprint();
    let w = obs.map_width as i32;
    let h = obs.map_height as i32;
    let (min_x, max_x, min_z, max_z) = footprint_tile_bounds(cx, cz, fx, fz);

    if min_x < 5 || max_x >= w - 5 || min_z < 5 || max_z >= h - 5 {
        return false;
    }

    let sdf_ok = obs.terrain.river_sdf.len() == obs.terrain.cells.len();
    for iz in min_z..=max_z {
        for ix in min_x..=max_x {
            let ux = ix as u32;
            let uz = iz as u32;
            if !obs.terrain.cell_at(ux, uz).is_buildable() {
                return false;
            }
            if sdf_ok && obs.terrain.river_sdf[obs.terrain.index(ux, uz)] < 0.75 {
                return false;
            }
        }
    }

    // 4-tile Chebyshev forest clearance around the entire footprint
    let f_min_x = (min_x - AI_BUILDING_FOREST_CLEARANCE_TILES).max(0);
    let f_max_x = (max_x + AI_BUILDING_FOREST_CLEARANCE_TILES).min(w - 1);
    let f_min_z = (min_z - AI_BUILDING_FOREST_CLEARANCE_TILES).max(0);
    let f_max_z = (max_z + AI_BUILDING_FOREST_CLEARANCE_TILES).min(h - 1);
    for iz in f_min_z..=f_max_z {
        for ix in f_min_x..=f_max_x {
            if obs.terrain.cell_at(ix as u32, iz as u32) == TerrainCell::Forest {
                return false;
            }
        }
    }

    // Check 6-tile edge-to-edge Chebyshev keep-out against same-team production buildings,
    // and normal egress clearance against enemy/civilian/OilDerrick structures.
    let hx_a = (fx as f32) * 0.5;
    let hz_a = (fz as f32) * 0.5;
    let my_rad = (fx.max(fz) as f32) * 0.5;

    let check_friendly = |list: &[ObservedBuilding]| -> bool {
        for b in list {
            if b.kind.is_production() {
                let hx_b = (b.footprint_x as f32) * 0.5;
                let hz_b = (b.footprint_z as f32) * 0.5;
                let gap_x = (b.x - cx).abs() - (hx_a + hx_b);
                let gap_z = (b.z - cz).abs() - (hz_a + hz_b);
                if gap_x.max(gap_z) < AI_SAME_TEAM_BUILDING_KEEPOUT_TILES {
                    return false;
                }
            } else {
                let b_rad = (b.footprint_x.max(b.footprint_z) as f32) * 0.5;
                let min_dist = my_rad + b_rad + other_spacing;
                let dx = b.x - cx;
                let dz = b.z - cz;
                if dx * dx + dz * dz < min_dist * min_dist {
                    return false;
                }
            }
        }
        true
    };

    let check_other = |list: &[ObservedBuilding]| -> bool {
        for b in list {
            let b_rad = (b.footprint_x.max(b.footprint_z) as f32) * 0.5;
            let min_dist = my_rad + b_rad + other_spacing;
            let dx = b.x - cx;
            let dz = b.z - cz;
            if dx * dx + dz * dz < min_dist * min_dist {
                return false;
            }
        }
        true
    };

    check_friendly(&obs.my_buildings)
        && check_friendly(&obs.ally_buildings)
        && check_other(&obs.enemy_buildings)
        && check_other(&obs.civilian_buildings)
        && check_other(&obs.oil_derricks)
}

/// Checks if a building footprint centered at `(cx, cz)` is legal under FoW-only vision
/// with default `2.5`-tile non-production egress spacing.
pub fn is_valid_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    cx: f32,
    cz: f32,
) -> bool {
    is_valid_build_site_with_spacing(obs, kind, cx, cz, 2.5)
}
