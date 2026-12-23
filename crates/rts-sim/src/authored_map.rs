//! Hand-designed maps shipped as data in `crates/rts-sim/maps/`.
//!
//! The files hold final world coordinates and exact tile runs, so native and WASM builds cannot
//! disagree about where a building or tree stands. Nothing is ever nudged into place: a building
//! the placement rules reject is a defect in the file, which the tests below catch.
//!
//! `docs/maps/reference/export.js` writes the files, one for each map, team count, and size.

use std::f32::consts::TAU;

use serde::Deserialize;

use crate::map_features::{
    BankStyle, BiomeKind, BridgeSpan, BridgeStyle, CliffRidge, CropField, CropKind,
    CrosswalkMarker, ForestSpecies, MapFeatures, RiverPoint, RiverSpline, RoadKind, RoadPolyline,
    RoundSquare, UrbanPlaza, BRIDGE_DECK_HEIGHT, SCREEN_0_DEG, SCREEN_90_DEG,
};
use crate::terrain::{
    level_flat_building_pad, paint_roads_and_bridges, rolling_hills, sculpt_ground,
    team_spawn_regions, CivilianPlacement, MapMetadata, TerrainGrid,
};
use crate::types::{BuildingKind, MapBiome, MapId, TerrainCell};

/// Half width (tiles) of an open square between city streets.
const CITY_SQUARE_HALF: f32 = 11.0;

/// Gap (tiles) between the edge of the crossing avenue and the middle of a crosswalk. Small enough to
/// stay on the junction itself, where no lane lines are painted.
const CROSSWALK_SETBACK: f32 = 1.25;

/// Authored maps ignore the match seed, so their ground always uses this hill phase.
const HILL_PHASE: f32 = 0.7;

#[derive(Deserialize)]
struct MapFile {
    teams: u8,
    size: u32,
    /// Smoothed `[x, z, half_width]` centrelines.
    rivers: Vec<Vec<[f32; 3]>>,
    bridges: Vec<BridgeEntry>,
    roads: Vec<RoadEntry>,
    buildings: Vec<(BuildingKind, f32, f32)>,
    /// `[z, x_start, length]` rows of forest tiles.
    forest_runs: Vec<[u32; 3]>,
    #[serde(default)]
    crop_runs: CropRuns,
    #[serde(default)]
    fields: Vec<FieldEntry>,
    #[serde(default)]
    village: Option<VillageEntry>,
    #[serde(default)]
    cliffs: Vec<CliffEntry>,
    /// Open city squares.
    #[serde(default)]
    squares: Vec<SquareEntry>,
}

/// `[x, z]`, or `[x, z, angle_rad]` where streets do not follow the map's edges.
#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
enum SquareEntry {
    Turned([f32; 3]),
    Straight([f32; 2]),
}

impl SquareEntry {
    fn position_and_angle(self) -> ([f32; 2], f32) {
        match self {
            Self::Turned([x, z, angle_rad]) => ([x, z], angle_rad),
            Self::Straight(p) => (p, 0.0),
        }
    }
}

/// Crop tiles in the same form as `forest_runs`.
#[derive(Default, Deserialize)]
struct CropRuns {
    grain: Vec<[u32; 3]>,
    corn: Vec<[u32; 3]>,
}

#[derive(Deserialize)]
struct FieldEntry {
    c: [f32; 2],
    half: [f32; 2],
    row_angle_rad: f32,
    kind: CropKind,
}

#[derive(Deserialize)]
struct BridgeEntry {
    a: [f32; 2],
    b: [f32; 2],
    width: f32,
    ramp_len: f32,
}

#[derive(Deserialize)]
struct RoadEntry {
    kind: RoadKind,
    width: f32,
    points: Vec<[f32; 2]>,
}

#[derive(Deserialize)]
struct VillageEntry {
    square_radius: f32,
}

#[derive(Deserialize)]
struct CliffEntry {
    c: [f32; 2],
    rx: f32,
    rz: f32,
    angle_rad: f32,
    top_height: f32,
    ramp_angle_rad: f32,
}

struct MapSpec {
    name: &'static str,
    json: &'static str,
    biome: MapBiome,
    forest_species: ForestSpecies,
    /// Ground height of a level map, or `None` for rolling hills.
    level_ground: Option<f32>,
}

/// Embeds the layouts of one map as `(teams, size, json)`.
macro_rules! layouts {
    ($map:literal: $($teams:literal x $size:literal),+ $(,)?) => {
        &[$((
            $teams,
            $size,
            include_str!(concat!("../maps/", $map, "_", $teams, "t_", $size, ".json")),
        )),+]
    };
}

/// Embeds every team count and size a map comes in: `MapId::resolve` must agree with this list.
macro_rules! all_layouts {
    ($map:literal) => {
        layouts!($map:
            2 x 192, 3 x 192, 4 x 192,
            2 x 256, 3 x 256, 4 x 256,
            2 x 320, 3 x 320, 4 x 320,
            2 x 384, 3 x 384, 4 x 384,
        )
    };
}

type Layout = (u8, u32, &'static str);
const ALPINE_VILLAGE: &[Layout] = all_layouts!("alpine_village");
const URBAN_DESERT: &[Layout] = all_layouts!("urban_desert");
const FARMLAND: &[Layout] = all_layouts!("farmland");

fn map_layouts(map: MapId) -> &'static [Layout] {
    match map {
        MapId::Classic => &[],
        MapId::AlpineVillage => ALPINE_VILLAGE,
        MapId::UrbanDesert => URBAN_DESERT,
        MapId::Farmland => FARMLAND,
    }
}

fn map_spec(map: MapId, teams: u8, size: u32) -> Option<MapSpec> {
    let &(_, _, json) = map_layouts(map)
        .iter()
        .find(|&&(t, s, _)| (t, s) == (teams, size))?;
    let (name, biome, forest_species) = match map {
        MapId::AlpineVillage => ("Alpine Village", MapBiome::SnowyAlpine, ForestSpecies::Pine),
        MapId::UrbanDesert => (
            "Urban Desert",
            MapBiome::DesertIndustrial,
            ForestSpecies::Mixed,
        ),
        MapId::Classic | MapId::Farmland => (
            "Farmland",
            MapBiome::TemperateTown,
            ForestSpecies::Broadleaf,
        ),
    };
    Some(MapSpec {
        name,
        json,
        biome,
        forest_species,
        level_ground: (map == MapId::UrbanDesert).then_some(1.0),
    })
}

/// Builds an authored map, or returns `None` when `map` has no layout for this team count and size.
pub(crate) fn build(
    map: MapId,
    seed: u64,
    teams: u8,
    size: u32,
) -> Option<(TerrainGrid, MapMetadata, MapFeatures)> {
    let spec = map_spec(map, teams, size)?;
    let file: MapFile = serde_json::from_str(spec.json).unwrap_or_else(|e| {
        panic!(
            "embedded map {} ({teams} teams, {size}) is invalid: {e}",
            map.id()
        )
    });
    debug_assert_eq!((file.teams, file.size), (teams, size));

    let spawn_regions = team_spawn_regions(size, size, teams);
    let features = map_features(&file, &spec);
    let mut grid = TerrainGrid::new(size, size);
    grid.bridges = features.bridges.clone();

    sculpt_ground(&mut grid, &features, &spawn_regions, |x, z| {
        spec.level_ground
            .unwrap_or_else(|| symmetric_hills(size as f32 * 0.5, teams, x, z))
    });
    paint_runs(&mut grid, &file.forest_runs, TerrainCell::Forest);
    paint_runs(&mut grid, &file.crop_runs.grain, TerrainCell::Crops);
    paint_runs(&mut grid, &file.crop_runs.corn, TerrainCell::Crops);
    paint_roads_and_bridges(&mut grid, &features);

    let mut civilian_buildings = Vec::with_capacity(file.buildings.len());
    for &(kind, x, z) in &file.buildings {
        if kind.is_oil_derrick() {
            level_flat_building_pad(&mut grid, x, z, 3.1, 4.8);
        }
        civilian_buildings.push(CivilianPlacement { kind, x, z });
    }

    let meta = MapMetadata {
        schema_version: 2,
        name: format!("{} ({teams}T)", spec.name),
        seed,
        width: size,
        height: size,
        biome: spec.biome,
        team_count: teams,
        spawn_regions,
        civilian_buildings,
        map,
    };
    Some((grid, meta, features))
}

fn map_features(file: &MapFile, spec: &MapSpec) -> MapFeatures {
    let centre = file.size as f32 * 0.5;
    let rivers = file
        .rivers
        .iter()
        .map(|points| RiverSpline {
            points: points
                .iter()
                .map(|&[x, z, half_width]| RiverPoint {
                    x,
                    z,
                    half_width,
                    bank_style: BankStyle::NaturalBank,
                })
                .collect(),
        })
        .collect();
    let bridges = file
        .bridges
        .iter()
        .map(|b| BridgeSpan {
            x0: b.a[0],
            z0: b.a[1],
            x1: b.b[0],
            z1: b.b[1],
            width: b.width,
            deck_height: BRIDGE_DECK_HEIGHT,
            ramp_len: b.ramp_len,
            style: BridgeStyle::StoneArch,
            screen_angle_deg: screen_angle_deg(b.b[0] - b.a[0], b.b[1] - b.a[1]),
        })
        .collect();
    let roads = file
        .roads
        .iter()
        .map(|r| RoadPolyline {
            kind: r.kind,
            width: r.width,
            points: r.points.clone(),
            crosswalks: Vec::new(),
        })
        .collect();
    let plazas = file
        .squares
        .iter()
        .map(|square| {
            let ([x, z], angle_rad) = square.position_and_angle();
            UrbanPlaza {
                x,
                z,
                half_x: CITY_SQUARE_HALF,
                half_z: CITY_SQUARE_HALF,
                angle_rad,
            }
        })
        .collect();
    let round_squares: Vec<RoundSquare> = file
        .village
        .iter()
        .map(|v| RoundSquare {
            x: centre,
            z: centre,
            radius: v.square_radius,
        })
        .collect();
    // A fountain marks every square that has no Oil Derrick standing in it.
    let has_derrick = |x: f32, z: f32| {
        file.buildings.iter().any(|&(kind, bx, bz)| {
            kind.is_oil_derrick()
                && (bx - x).abs() < CITY_SQUARE_HALF
                && (bz - z).abs() < CITY_SQUARE_HALF
        })
    };
    let fountains = round_squares
        .iter()
        .map(|sq| [sq.x, sq.z])
        .chain(
            file.squares
                .iter()
                .map(|s| s.position_and_angle().0)
                .filter(|&[x, z]| !has_derrick(x, z)),
        )
        .collect();
    let cliffs = file
        .cliffs
        .iter()
        .map(|c| CliffRidge {
            x: c.c[0],
            z: c.c[1],
            rx: c.rx,
            rz: c.rz,
            angle_rad: c.angle_rad,
            top_height: c.top_height,
            ramp_angle_rad: Some(c.ramp_angle_rad),
        })
        .collect();

    let fields = file
        .fields
        .iter()
        .map(|f| CropField {
            x: f.c[0],
            z: f.c[1],
            half_x: f.half[0],
            half_z: f.half[1],
            angle_rad: f.row_angle_rad,
            kind: f.kind,
        })
        .collect();

    let mut features = MapFeatures {
        schema_version: 1,
        biome: BiomeKind::from(spec.biome),
        rivers,
        roads,
        bridges,
        plazas,
        cliffs,
        forest_species: Some(spec.forest_species),
        fields,
        round_squares,
        fountains,
        ..Default::default()
    };
    features.compute_road_junctions();
    add_avenue_crosswalks(&mut features);
    features
}

/// Paints a crosswalk on every arm where two avenues cross squarely. Side streets get none: a whole city
/// of them would bury the roads in stripes. Slanted crossings get none, as their stripes would overlap.
fn add_avenue_crosswalks(features: &mut MapFeatures) {
    let crosswalks: Vec<CrosswalkMarker> = features
        .junctions
        .iter()
        .filter(|j| j.arms.len() == 4 && j.arms.iter().all(|a| a.kind == RoadKind::Highway))
        .filter(|j| {
            j.arms
                .iter()
                .all(|a| ((a.angle_rad - j.arms[0].angle_rad) * 2.0).sin().abs() < 0.1)
        })
        .flat_map(|j| {
            j.arms.iter().map(|a| {
                let distance = a.half_width + CROSSWALK_SETBACK;
                CrosswalkMarker {
                    x: j.x + a.angle_rad.cos() * distance,
                    z: j.z + a.angle_rad.sin() * distance,
                    angle_rad: a.angle_rad,
                    width: a.half_width * 2.0,
                }
            })
        })
        .collect();
    if let Some(avenue) = features
        .roads
        .iter_mut()
        .find(|r| r.kind == RoadKind::Highway)
    {
        avenue.crosswalks = crosswalks;
    }
}

/// Undirected on-screen angle of a world direction, in `-90..=90` degrees.
fn screen_angle_deg(dx: f32, dz: f32) -> i16 {
    let u = dx * SCREEN_0_DEG[0] + dz * SCREEN_0_DEG[1];
    let v = dx * SCREEN_90_DEG[0] + dz * SCREEN_90_DEG[1];
    let deg = v.atan2(u).to_degrees().round() as i16;
    match deg {
        91.. => deg - 180,
        ..=-90 => deg + 180,
        _ => deg,
    }
}

/// Rolling hills averaged over the map's rotations, so no team gets the better ground.
fn symmetric_hills(centre: f32, teams: u8, x: f32, z: f32) -> f32 {
    let (dx, dz) = (x - centre, z - centre);
    let sum: f32 = (0..teams)
        .map(|k| {
            let (sin, cos) = (f32::from(k) * TAU / f32::from(teams)).sin_cos();
            rolling_hills(
                HILL_PHASE,
                centre + dx * cos - dz * sin,
                centre + dx * sin + dz * cos,
            )
        })
        .sum();
    sum / f32::from(teams)
}

/// Paints `cell` over open ground only; roads, water, and cliffs keep their own cell.
fn paint_runs(grid: &mut TerrainGrid, runs: &[[u32; 3]], cell: TerrainCell) {
    for &[z, start, len] in runs {
        for x in start..start + len {
            if grid.cell_at(x, z) == TerrainCell::Open {
                let height = grid.height_at(x, z);
                grid.set_cell(x, z, cell, height);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::placement_rule::placement_problem;
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;

    use crate::pathfind::NavLayer;
    use crate::sim::World;
    use crate::types::{MatchConfig, PlayerCommand, UnitKind};

    /// Every shipped layout as `(map, teams, size)`.
    fn all_layouts() -> impl Iterator<Item = (MapId, u8, u32)> {
        MapId::ALL
            .into_iter()
            .flat_map(|map| map_layouts(map).iter().map(move |&(t, s, _)| (map, t, s)))
    }

    fn layout_name(map: MapId, teams: u8, size: u32) -> String {
        format!("{}/{teams}/{size}", map.id())
    }

    /// Runs `check` on every layout, spread over a few threads because there are many.
    fn for_each_layout(check: impl Fn(MapId, u8, u32) + Sync) {
        let queue = std::sync::Mutex::new(all_layouts());
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| loop {
                    let next = queue.lock().unwrap().next();
                    let Some((map, teams, size)) = next else {
                        break;
                    };
                    check(map, teams, size);
                });
            }
        });
    }

    fn layouts() -> impl Iterator<Item = (String, u8, TerrainGrid, MapMetadata, MapFeatures)> {
        all_layouts().map(|(map, teams, size)| {
            let (grid, meta, features) = build(map, 1, teams, size).expect("layout exists");
            (layout_name(map, teams, size), teams, grid, meta, features)
        })
    }

    #[test]
    fn every_supported_team_count_and_size_has_a_layout() {
        for map in MapId::ALL.into_iter().filter(|m| !m.is_classic()) {
            for teams in 2..=8 {
                for size in [64, 192, 256, 320, 384, 512] {
                    let shipped = all_layouts().any(|l| l == (map, teams, size));
                    assert_eq!(
                        map.resolve(teams, size, size) == map,
                        shipped,
                        "{}",
                        layout_name(map, teams, size)
                    );
                }
            }
        }
    }

    /// The snapshot holds 1,024 buildings, and the renderer 512 or 256 of each civilian kind.
    #[test]
    fn civilian_buildings_leave_room_for_a_full_lobby() {
        for (name, _, _, meta, _) in layouts() {
            let civilians = &meta.civilian_buildings;
            assert!(
                civilians.len() <= 600,
                "{name}: {} civilian buildings",
                civilians.len()
            );
            let count = |kind| civilians.iter().filter(|b| b.kind == kind).count();
            assert!(count(BuildingKind::CivilianSmall) <= 512, "{name}");
            assert!(count(BuildingKind::CivilianBlock) <= 256, "{name}");
            assert!(count(BuildingKind::CivilianTower) <= 256, "{name}");
            assert!(count(BuildingKind::OilDerrick) <= 64, "{name}");
        }
    }

    #[test]
    fn every_building_stands_on_legal_ground_exactly_where_listed() {
        for (name, _, mut grid, meta, _) in layouts() {
            for (i, b) in meta.civilian_buildings.iter().enumerate() {
                assert!(
                    grid.can_place_building(b.kind, b.x, b.z),
                    "{name}: {:?} at ({}, {}) is illegal",
                    b.kind,
                    b.x,
                    b.z
                );
                let (fx, fz) = b.kind.footprint();
                grid.set_building_footprint(i as u32 + 1, b.x, b.z, fx, fz, true);
            }
        }
    }

    #[test]
    fn maps_with_an_even_team_count_are_symmetric_under_a_half_turn() {
        for (name, teams, grid, meta, _) in layouts() {
            if teams % 2 != 0 {
                continue; // Three-way symmetry does not fit a square grid.
            }
            let last = grid.cells.len() - 1;
            let cells = (0..=last)
                .filter(|&i| grid.cells[i] != grid.cells[last - i])
                .count();
            assert_eq!(cells, 0, "{name}: tiles that differ from their opposite");
            let height = (0..=last)
                .map(|i| (grid.heights[i] - grid.heights[last - i]).abs())
                .fold(0.0, f32::max);
            // Derrick pads sample their height at tile corners, which is off by a hair when mirrored.
            assert!(height < 0.02, "{name}: ground differs by {height}");
            let side = grid.width as f32;
            for b in &meta.civilian_buildings {
                assert!(
                    meta.civilian_buildings.iter().any(|o| o.kind == b.kind
                        && (o.x - (side - b.x)).abs() < 0.01
                        && (o.z - (side - b.z)).abs() < 0.01),
                    "{name}: {:?} at ({}, {}) has no opposite",
                    b.kind,
                    b.x,
                    b.z
                );
            }
        }
    }

    /// Shortest Tank route lengths (in tenths of a tile) from `start` over the finished world.
    /// Steps go in 16 directions: with only 8, a route's length depends on its compass direction by up
    /// to 8%, which would make a map for three teams look unfair.
    fn tank_distances(world: &World, start: (f32, f32)) -> Vec<u32> {
        let grid = &world.terrain;
        let side = grid.width as i32;
        let radius = UnitKind::Tank.radius() + UnitKind::Tank.footprint_clearance_margin();
        let open: Vec<bool> = (0..side * side)
            .map(|i| {
                let (x, z) = ((i % side) as f32 + 0.5, (i / side) as f32 + 0.5);
                grid.is_footprint_passable(x, z, radius, NavLayer::Tank)
            })
            .collect();
        let mut dist = vec![u32::MAX; open.len()];
        let origin = (start.1 as i32 * side + start.0 as i32) as usize;
        dist[origin] = 0;
        let mut queue = BinaryHeap::from([Reverse((0u32, origin))]);
        while let Some(Reverse((d, i))) = queue.pop() {
            if d > dist[i] {
                continue;
            }
            let (x, z) = (i as i32 % side, i as i32 / side);
            for (dx, dz) in (-2i32..=2).flat_map(|dz| (-2i32..=2).map(move |dx| (dx, dz))) {
                let step_cost = match (dx.abs(), dz.abs()) {
                    (0, 1) | (1, 0) => 10,
                    (1, 1) => 14,
                    (1, 2) | (2, 1) => 22,
                    _ => continue,
                };
                let (nx, nz) = (x + dx, z + dz);
                if !(0..side).contains(&nx) || !(0..side).contains(&nz) {
                    continue;
                }
                let n = (nz * side + nx) as usize;
                // A long step also crosses the two tiles beside its midpoint
                let (hx, hz) = (dx / 2, dz / 2);
                let clear = open[n]
                    && (step_cost != 22
                        || (open[((z + hz) * side + x + hx) as usize]
                            && open[((nz - hz) * side + nx - hx) as usize]));
                let step = d + step_cost;
                if clear && step < dist[n] {
                    dist[n] = step;
                    queue.push(Reverse((step, n)));
                }
            }
        }
        dist
    }

    fn world_on(map: MapId, players: u8, teams: u8, size: u32) -> World {
        let mut config = MatchConfig::symmetric_sized(1, players, teams, size, size);
        config.map = map;
        World::new_match(config)
    }

    /// `tools/check-map-parity.mjs` compares the WASM build against the same file.
    #[test]
    fn tiles_match_the_hashes_the_wasm_build_is_checked_against() {
        let got: std::collections::BTreeMap<String, String> = all_layouts()
            .map(|(map, teams, size)| {
                let world = world_on(map, teams, teams, size);
                let hash = world
                    .terrain
                    .cells
                    .iter()
                    .fold(0xcbf2_9ce4_8422_2325_u64, |h, &b| {
                        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
                    });
                (layout_name(map, teams, size), format!("{hash:016x}"))
            })
            .collect();
        let want: std::collections::BTreeMap<String, String> =
            serde_json::from_str(include_str!("../maps/cell-hashes.json")).unwrap();
        assert_eq!(
            got,
            want,
            "update maps/cell-hashes.json to:\n{}",
            serde_json::to_string_pretty(&got).unwrap()
        );
    }

    #[test]
    fn bases_are_connected_fairly_and_have_room_to_build() {
        for_each_layout(|map, teams, size| {
            let name = layout_name(map, teams, size);
            let world = world_on(map, teams, teams, size);
            let meta = world.map_metadata.as_ref().unwrap();
            assert_eq!(meta.map, map);
            let bases: Vec<(f32, f32)> = meta
                .spawn_regions
                .iter()
                .map(|s| (s.center_x, s.center_z))
                .collect();
            let side = world.terrain.width;

            // How far each team is from its nearest enemy, and from all of them together.
            let mut routes: Vec<(u32, u32)> = Vec::new();
            for (t, &from) in bases.iter().enumerate() {
                let dist = tank_distances(&world, from);
                let to: Vec<u32> = bases
                    .iter()
                    .enumerate()
                    .filter(|&(o, _)| o != t)
                    .map(|(_, b)| dist[(b.1 as u32 * side + b.0 as u32) as usize])
                    .collect();
                assert!(
                    !to.contains(&u32::MAX),
                    "{name}: team {t} cannot reach every base"
                );
                routes.push((*to.iter().min().unwrap(), to.iter().sum()));

                // A Tank can stand within 3 tiles of the building's walls
                let reach = |b: &CivilianPlacement| {
                    let (x, z) = (b.x, b.z);
                    let (fx, fz) = b.kind.footprint();
                    let r = (i32::from(fx.max(fz)) + 1) / 2 + 3;
                    (-r..=r).any(|dz: i32| {
                        (-r..=r).any(|dx: i32| {
                            let (ix, iz) = (x as i32 + dx, z as i32 + dz);
                            world.terrain.in_bounds(ix, iz)
                                && dist[(iz as u32 * side + ix as u32) as usize] != u32::MAX
                        })
                    })
                };
                for b in &meta.civilian_buildings {
                    assert!(
                        reach(b),
                        "{name}: no tank route to {:?} {},{}",
                        b.kind,
                        b.x,
                        b.z
                    );
                }

                let factory_sites = (0..side * side)
                    .map(|i| ((i % side) as f32, (i / side) as f32))
                    .filter(|&(x, z)| (x - from.0).hypot(z - from.1) <= 40.0)
                    .filter(|&(x, z)| {
                        let factory = BuildingKind::Factory;
                        placement_problem(&world.terrain, std::iter::empty(), factory, x, z, 0)
                            .is_none()
                    })
                    .count();
                assert!(
                    factory_sites >= 100,
                    "{name}: team {t} has {factory_sites} factory sites"
                );
            }
            println!("{name}: nearest and total enemy route per team (tiles x10): {routes:?}");
            for pick in [|r: &(u32, u32)| r.0, |r: &(u32, u32)| r.1] {
                let (lo, hi) = (routes.iter().map(pick).min(), routes.iter().map(pick).max());
                let (lo, hi) = (lo.unwrap() as f32, hi.unwrap() as f32);
                assert!(hi <= lo * 1.03, "{name}: uneven routes {routes:?}");
            }
        });
    }

    /// Each hill has one ramp, so a mistake there would leave the high ground out of reach.
    #[test]
    fn both_city_hills_are_an_equal_climb_from_either_base() {
        let world = world_on(MapId::UrbanDesert, 2, 2, 256);
        let meta = world.map_metadata.as_ref().unwrap();
        let routes: Vec<u32> = meta
            .spawn_regions
            .iter()
            .flat_map(|s| {
                let dist = tank_distances(&world, (s.center_x, s.center_z));
                [96, 160].map(|c| {
                    let tiles = dist[c * world.terrain.width as usize + c];
                    assert_ne!(tiles, u32::MAX, "no tank route to the hill at {c}, {c}");
                    tiles / 10
                })
            })
            .collect();
        assert!(
            routes.iter().all(|r| (148..=158).contains(r)),
            "route lengths: {routes:?}"
        );
    }

    /// Roads and forest lanes must carry an army, not only a single Tank.
    #[test]
    fn twenty_tank_columns_reach_the_enemy_base() {
        for_each_layout(|map, teams, size| {
            let mut world = world_on(map, teams, teams, size);
            let spawns = &world.map_metadata.as_ref().unwrap().spawn_regions;
            let (from, to) = (
                (spawns[0].center_x, spawns[0].center_z),
                (spawns[1].center_x, spawns[1].center_z),
            );
            let unit_ids: Vec<u32> = (0..20u8)
                .map(|i| {
                    let (dx, dz) = (f32::from(i % 5) * 3.0 - 6.0, f32::from(i / 5) * 3.0 - 4.5);
                    world.spawn_match_unit(UnitKind::Tank, 0, 0, from.0 + dx, from.1 + dz, 0.0)
                })
                .collect();
            world.apply_player_command(PlayerCommand::Move {
                player_id: 0,
                unit_ids: unit_ids.clone(),
                x: to.0,
                z: to.1,
                shift_queue: false,
            });
            let mut first = None;
            let mut last = None;
            for tick in 1..=size * 10 {
                world.step();
                let there = (0..world.units.len())
                    .filter(|&i| unit_ids.contains(&world.units.ids[i]))
                    .filter(|&i| {
                        (world.units.pos_x[i] - to.0).hypot(world.units.pos_z[i] - to.1) < 20.0
                    })
                    .count();
                if there > 0 {
                    first.get_or_insert(tick);
                }
                if there == unit_ids.len() {
                    last = Some(tick);
                    break;
                }
            }
            let name = layout_name(map, teams, size);
            let (first, last) = (
                first.unwrap_or_else(|| panic!("{name}: no Tank arrived")),
                last.unwrap_or_else(|| panic!("{name}: part of the column never arrived")),
            );
            println!("{name}: first Tank after {first} ticks, last after {last}");
            assert!(
                last <= first + 400,
                "{name}: column jammed, {first} to {last} ticks"
            );
        });
    }

    /// At (61, 188) one tree sticks out of a forest edge. It clipped only the Tank's flank, and every
    /// way of sliding past it still moved forward into the tree, so the Tank stopped there for good.
    #[test]
    fn a_tree_that_clips_one_flank_does_not_stop_a_tank() {
        for start_x in [59.7, 59.8, 59.9, 60.0] {
            let mut world = world_on(MapId::AlpineVillage, 2, 2, 256);
            assert_eq!(world.terrain.cell_at(61, 188), TerrainCell::Forest);
            assert_eq!(world.terrain.cell_at(61, 189), TerrainCell::Open);
            let tank = world.spawn_match_unit(UnitKind::Tank, 0, 0, start_x, 189.5, -TAU / 4.0);
            world.apply_player_command(PlayerCommand::Move {
                player_id: 0,
                unit_ids: vec![tank],
                x: 206.9,
                z: 37.9,
                shift_queue: false,
            });
            for _ in 0..200 {
                world.step();
            }
            let i = world.units.index_of(tank).unwrap();
            let moved = (world.units.pos_x[i] - start_x).hypot(world.units.pos_z[i] - 189.5);
            assert!(
                moved > 20.0,
                "from x {start_x}: moved only {moved:.1} tiles in 10 s"
            );
        }
    }

    #[test]
    fn full_lobbies_run_on_every_layout() {
        for_each_layout(|map, teams, size| {
            let mut world = world_on(map, 32, teams, size);
            assert_eq!(world.units.len(), 32);
            for _ in 0..600 {
                world.step();
            }
            assert_eq!(world.units.len(), 32, "{}", layout_name(map, teams, size));
        });
    }
}
