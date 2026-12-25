//! Where buildings may stand. The client asks this too, also in multiplayer: see
//! `web/src/bridge/placement.ts`.

use crate::terrain::{
    footprint_tile_bounds, TerrainGrid, BUILDING_FOREST_CLEARANCE_TILES,
    SAME_TEAM_BUILDING_KEEPOUT_TILES,
};
use crate::types::{BuildingKind, TerrainCell, NEUTRAL_ID};

/// Tiles along the border of the map that have to stay free.
const MAP_EDGE_TILES: i32 = 3;
/// How far from the shoreline every tile has to be.
const MIN_RIVER_SDF: f32 = 0.75;

/// Why a building can't stand somewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementProblem {
    MapEdge,
    RoadOrBridge,
    BlockedTerrain,
    RiverBank,
    Forest,
    FriendlyBuilding,
    Structure,
}

impl PlacementProblem {
    /// What to tell the player.
    pub fn message(self) -> String {
        match self {
            Self::MapEdge => "Too close to map edge".into(),
            Self::RoadOrBridge => "Cannot build on road or bridge".into(),
            Self::BlockedTerrain => "Blocked terrain (must build on open ground)".into(),
            Self::RiverBank => "Too close to river bank".into(),
            Self::Forest => format!(
                "Too close to forest ({BUILDING_FOREST_CLEARANCE_TILES}-tile clearance required)"
            ),
            Self::FriendlyBuilding => format!(
                "Too close to friendly building ({SAME_TEAM_BUILDING_KEEPOUT_TILES}-tile clearance required)"
            ),
            Self::Structure => "Site blocked by existing structure".into(),
        }
    }
}

/// A building that others have to keep clear of.
#[derive(Debug, Clone, Copy)]
pub struct Site {
    pub kind: BuildingKind,
    pub team: u8,
    pub x: f32,
    pub z: f32,
    /// Tiles along x and z.
    pub footprint: (u8, u8),
}

/// Returns what keeps `team` from placing a building centered at `(x, z)`, if anything does.
/// `others` are the standing buildings.
pub fn placement_problem(
    terrain: &TerrainGrid,
    others: impl Iterator<Item = Site>,
    kind: BuildingKind,
    x: f32,
    z: f32,
    team: u8,
) -> Option<PlacementProblem> {
    let footprint = kind.footprint();
    footprint_problem(terrain, footprint, x, z)
        .or_else(|| is_near_forest(terrain, footprint, x, z).then_some(PlacementProblem::Forest))
        .or_else(|| {
            let site = Site {
                kind,
                team,
                x,
                z,
                footprint,
            };
            others.into_iter().find_map(|other| conflict(site, other))
        })
}

/// Checks only the map below the building itself.
pub(crate) fn footprint_problem(
    terrain: &TerrainGrid,
    footprint: (u8, u8),
    x: f32,
    z: f32,
) -> Option<PlacementProblem> {
    let (min_x, max_x, min_z, max_z) = tiles(footprint, x, z);
    if min_x < MAP_EDGE_TILES
        || max_x >= terrain.width as i32 - MAP_EDGE_TILES
        || min_z < MAP_EDGE_TILES
        || max_z >= terrain.height as i32 - MAP_EDGE_TILES
    {
        return Some(PlacementProblem::MapEdge);
    }
    let has_river_sdf = terrain.river_sdf.len() == terrain.cells.len();
    for iz in min_z as u32..=max_z as u32 {
        for ix in min_x as u32..=max_x as u32 {
            match terrain.cell_at(ix, iz) {
                TerrainCell::Open | TerrainCell::Crops | TerrainCell::FlattenedCrops => {}
                TerrainCell::Road | TerrainCell::Bridge => {
                    return Some(PlacementProblem::RoadOrBridge)
                }
                TerrainCell::Forest => return Some(PlacementProblem::Forest),
                _ => return Some(PlacementProblem::BlockedTerrain),
            }
            if has_river_sdf && terrain.river_sdf[terrain.index(ix, iz)] < MIN_RIVER_SDF {
                return Some(PlacementProblem::RiverBank);
            }
        }
    }
    None
}

fn is_near_forest(terrain: &TerrainGrid, footprint: (u8, u8), x: f32, z: f32) -> bool {
    const CLEARANCE: i32 = BUILDING_FOREST_CLEARANCE_TILES;
    let (min_x, max_x, min_z, max_z) = tiles(footprint, x, z);
    let xs = (min_x - CLEARANCE).max(0)..=(max_x + CLEARANCE).min(terrain.width as i32 - 1);
    let mut zs = (min_z - CLEARANCE).max(0)..=(max_z + CLEARANCE).min(terrain.height as i32 - 1);
    zs.any(|iz| {
        xs.clone()
            .any(|ix| terrain.cell_at(ix as u32, iz as u32) == TerrainCell::Forest)
    })
}

/// Buildings may not share a tile, and those that produce units also keep a distance from others of
/// their team.
fn conflict(new: Site, other: Site) -> Option<PlacementProblem> {
    let half = |(fx, fz): (u8, u8)| (fx as f32 * 0.5, fz as f32 * 0.5);
    let (new_hx, new_hz) = half(new.footprint);
    let (other_hx, other_hz) = half(other.footprint);
    let gap_x = (new.x - other.x).abs() - (new_hx + other_hx);
    let gap_z = (new.z - other.z).abs() - (new_hz + other_hz);
    let gap = gap_x.max(gap_z);

    let keeps_distance = new.team != NEUTRAL_ID
        && new.team == other.team
        && new.kind.is_production()
        && other.kind.is_production();
    if keeps_distance && gap < SAME_TEAM_BUILDING_KEEPOUT_TILES - 1e-4 {
        return Some(PlacementProblem::FriendlyBuilding);
    }

    let (a_min_x, a_max_x, a_min_z, a_max_z) = tiles(new.footprint, new.x, new.z);
    let (b_min_x, b_max_x, b_min_z, b_max_z) = tiles(other.footprint, other.x, other.z);
    let share_tile =
        a_min_x <= b_max_x && b_min_x <= a_max_x && a_min_z <= b_max_z && b_min_z <= a_max_z;
    (share_tile || gap < -0.01).then_some(PlacementProblem::Structure)
}

fn tiles((fx, fz): (u8, u8), x: f32, z: f32) -> (i32, i32, i32, i32) {
    footprint_tile_bounds(x, z, fx, fz)
}
