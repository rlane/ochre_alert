//! Finished map layouts: everything that tells one map from another, as plain data.
//!
//! A layout comes from [`mapgen`](crate::mapgen), which turns a seed into one, or from the standard
//! layouts in `crates/rts-sim/maps/`. Whoever starts a match makes the layout once. Everybody else is
//! sent the result, so two machines never have to generate the same map.
//!
//! Layouts hold final world coordinates and exact tile runs. Nothing is ever nudged into place: a
//! building that the placement rules reject is a defect in the layout, which
//! [`map_check`](crate::map_check) catches.
//!
//! `docs/maps/reference/export.js` writes the standard layouts, one for each map, team count, and size.

use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::civilian::{self, Look};
use crate::farm_roads;
use crate::map_features::{
    BiomeKind, BridgeSpan, CliffRidge, CropField, CropKind, CrosswalkMarker, FordSpan,
    ForestSpecies, MapFeatures, RiverPoint, RiverSpline, RoadKind, RoadPolyline, RoundSquare,
    UrbanPlaza, WaterBody, BRIDGE_DECK_HEIGHT, SCREEN_0_DEG, SCREEN_90_DEG,
};
use crate::mapgen;
use crate::terrain::{
    level_flat_building_pad, paint_roads_and_bridges, rolling_hills, sculpt_ground,
    team_spawn_regions, CivilianPlacement, MapMetadata, TerrainGrid,
};
use crate::types::{BuildingKind, MapBiome, MapId, TerrainCell, MAP_SIZES, MAP_TEAM_COUNTS};

/// Half width (tiles) of an open square between city streets.
const CITY_SQUARE_HALF: f32 = 11.0;

/// Gap (tiles) between the edge of the crossing avenue and the middle of a crosswalk. Small enough to
/// stay on the junction itself, where no lane lines are painted.
const CROSSWALK_SETBACK: f32 = 1.25;

/// Hill phase of the standard layouts.
fn standard_hill_phase() -> f32 {
    0.7
}

/// Longest encoded layout that is accepted. The largest generated ones take about a third of this.
pub const MAX_LAYOUT_BYTES: usize = 64 * 1024;
/// Longest layout after decompression.
const MAX_LAYOUT_JSON: usize = 1024 * 1024;

/// A complete map. See the module documentation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapLayout {
    /// Version of the generator that made this layout, or 0 for a standard layout.
    #[serde(default)]
    pub generator_version: u8,
    /// The files of the standard layouts leave this out.
    #[serde(default)]
    pub map: MapId,
    #[serde(default)]
    pub seed: u64,
    /// Which attempt passed the checks, or 0 for a standard layout.
    #[serde(default)]
    pub attempt: u8,
    pub teams: u8,
    pub size: u32,
    /// Base of each team. The files of the standard layouts leave this out: it is the usual places.
    #[serde(default)]
    pub bases: Vec<[f32; 2]>,
    /// Shifts the low hills. City ground is level.
    #[serde(default = "standard_hill_phase")]
    pub hill_phase: f32,
    /// Smoothed `[x, z, half_width]` centrelines.
    pub rivers: Vec<Vec<[f32; 3]>>,
    /// When `true`, the map base outside all islands is open deep ocean (`sdf < 0`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ocean_base: bool,
    /// Ordered open-water basins (`is_island: false`) and dry islands (`is_island: true`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub water_bodies: Vec<WaterBodyEntry>,
    pub bridges: Vec<BridgeEntry>,
    pub roads: Vec<RoadEntry>,
    pub buildings: Vec<BuildingEntry>,
    /// `[z, x_start, length]` rows of forest tiles.
    pub forest_runs: Vec<[u32; 3]>,
    #[serde(default)]
    pub crop_runs: CropRuns,
    #[serde(default)]
    pub fields: Vec<FieldEntry>,
    #[serde(default)]
    pub village: Option<VillageEntry>,
    #[serde(default)]
    pub cliffs: Vec<CliffEntry>,
    /// Open city squares.
    #[serde(default)]
    pub squares: Vec<SquareEntry>,
    /// Shallow Infantry/Engineer-only river crossings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fords: Vec<FordEntry>,
    /// Per-building reachability overrides indexed into `buildings`. Defaults to `Tank`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub building_reach: Vec<(usize, Reachability)>,
}

/// Which unit mobility layer must be able to reach a map building in [`map_check`](crate::map_check).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reachability {
    #[default]
    Tank,
    Infantry,
    Air,
}

/// `[kind, x, z]`, or `[kind, x, z, look]` once it has a model.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "BuildingRow", into = "BuildingRow")]
pub struct BuildingEntry {
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub look: Look,
}

#[derive(Serialize, Deserialize)]
struct BuildingRow(
    BuildingKind,
    f32,
    f32,
    #[serde(default, skip_serializing_if = "Look::is_plain")] Look,
);

impl BuildingEntry {
    pub fn new(kind: BuildingKind, x: f32, z: f32) -> Self {
        Self {
            kind,
            x,
            z,
            look: Look::PLAIN,
        }
    }

    /// Tiles along x and z.
    pub fn footprint(&self) -> (u8, u8) {
        self.look.footprint(self.kind)
    }
}

impl From<BuildingRow> for BuildingEntry {
    fn from(BuildingRow(kind, x, z, look): BuildingRow) -> Self {
        Self { kind, x, z, look }
    }
}

impl From<BuildingEntry> for BuildingRow {
    fn from(b: BuildingEntry) -> Self {
        Self(b.kind, b.x, b.z, b.look)
    }
}

/// `[x, z]`, or `[x, z, angle_rad]` where streets do not follow the map's edges.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SquareEntry {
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
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CropRuns {
    pub grain: Vec<[u32; 3]>,
    pub corn: Vec<[u32; 3]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldEntry {
    pub c: [f32; 2],
    pub half: [f32; 2],
    pub row_angle_rad: f32,
    pub kind: CropKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BridgeEntry {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub width: f32,
    pub ramp_len: f32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub infantry_only: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub destructible: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FordEntry {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub width: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoadEntry {
    pub kind: RoadKind,
    pub width: f32,
    pub points: Vec<[f32; 2]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VillageEntry {
    pub square_radius: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaterBodyEntry {
    pub c: [f32; 2],
    pub rx: f32,
    pub rz: f32,
    pub angle_rad: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub polygon: Vec<[f32; 2]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_island: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CliffEntry {
    pub c: [f32; 2],
    pub rx: f32,
    pub rz: f32,
    pub angle_rad: f32,
    pub top_height: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_angle_rad: Option<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_ramps: Vec<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub polygon: Vec<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ramp_portals: Vec<[f32; 3]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_spawn: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flat_top: bool,
}

/// What every layout of a map has in common.
struct MapStyle {
    name: &'static str,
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

/// Match seed that stands for a map's standard layout.
pub const STANDARD_LAYOUT_SEED: u64 = 0;

/// Embeds every team count and size a map comes in: `MAP_TEAM_COUNTS` and `MAP_SIZES`.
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
const TIMBERLINE: &[Layout] = all_layouts!("timberline");
const HIGH_RIM_BASIN: &[Layout] = all_layouts!("high_rim_basin");
const INDUSTRIAL_CANALS: &[Layout] = all_layouts!("industrial_canals");
const RED_ROCK_MESA: &[Layout] = all_layouts!("red_rock_mesa");
const GREAT_LAKE: &[Layout] = all_layouts!("great_lake");
const PACIFIC_ATOLL: &[Layout] = all_layouts!("pacific_atoll");

fn map_layouts(map: MapId) -> &'static [Layout] {
    match map {
        MapId::AlpineVillage => ALPINE_VILLAGE,
        MapId::UrbanDesert => URBAN_DESERT,
        MapId::Farmland => FARMLAND,
        MapId::Timberline => TIMBERLINE,
        MapId::HighRimBasin => HIGH_RIM_BASIN,
        MapId::IndustrialCanals => INDUSTRIAL_CANALS,
        MapId::RedRockMesa => RED_ROCK_MESA,
        MapId::GreatLake => GREAT_LAKE,
        MapId::PacificAtoll => PACIFIC_ATOLL,
    }
}

fn map_style(map: MapId) -> MapStyle {
    let (name, biome, forest_species) = match map {
        MapId::AlpineVillage => ("Alpine Village", MapBiome::SnowyAlpine, ForestSpecies::Pine),
        MapId::UrbanDesert => (
            "Urban Desert",
            MapBiome::DesertIndustrial,
            ForestSpecies::Mixed,
        ),
        MapId::Farmland => (
            "Farmland",
            MapBiome::TemperateTown,
            ForestSpecies::Broadleaf,
        ),
        MapId::Timberline => ("Timberline", MapBiome::TemperateTown, ForestSpecies::Pine),
        MapId::HighRimBasin => (
            "High-Rim Basin",
            MapBiome::TemperateTown,
            ForestSpecies::Pine,
        ),
        MapId::IndustrialCanals => (
            "Industrial Canals",
            MapBiome::IndustrialQuays,
            ForestSpecies::Broadleaf,
        ),
        MapId::RedRockMesa => ("Red-Rock Mesa", MapBiome::Badlands, ForestSpecies::Mixed),
        MapId::GreatLake => ("Great Lake", MapBiome::TemperateTown, ForestSpecies::Pine),
        MapId::PacificAtoll => (
            "Pacific Atoll",
            MapBiome::TropicalAtoll,
            ForestSpecies::Broadleaf,
        ),
    };
    MapStyle {
        name,
        biome,
        forest_species,
        level_ground: matches!(map, MapId::UrbanDesert | MapId::IndustrialCanals).then_some(1.0),
    }
}

/// The hand-checked layout of a map, or `None` when `map` has none for these settings.
pub fn standard_layout(map: MapId, teams: u8, size: u32) -> Option<MapLayout> {
    let &(_, _, json) = map_layouts(map)
        .iter()
        .find(|&&(t, s, _)| (t, s) == (teams, size))?;
    let mut layout: MapLayout = serde_json::from_str(json).unwrap_or_else(|e| {
        panic!(
            "embedded map {} ({teams} teams, {size}) is invalid: {e}",
            map.id()
        )
    });
    layout.map = map;
    if layout.bases.is_empty() {
        let regions = team_spawn_regions(size, size, teams);
        layout.bases = regions.iter().map(|r| [r.center_x, r.center_z]).collect();
    }
    civilian::dress(&mut layout);
    if map == MapId::Farmland {
        farm_roads::connect(&mut layout);
    }
    Some(layout)
}

/// The layout for a match: the standard one for [`STANDARD_LAYOUT_SEED`], otherwise a generated one.
/// Returns `None` for a team count or size that maps do not come in.
pub fn layout_for_seed(map: MapId, seed: u64, teams: u8, size: u32) -> Option<MapLayout> {
    if seed == STANDARD_LAYOUT_SEED {
        standard_layout(map, teams, size)
    } else {
        mapgen::generate(map, seed, teams, size)
    }
}

impl MapLayout {
    pub fn is_standard(&self) -> bool {
        self.generator_version == 0
    }

    pub fn reachability_of(&self, building_idx: usize) -> Reachability {
        self.building_reach
            .iter()
            .find(|&&(i, _)| i == building_idx)
            .map_or(Reachability::Tank, |&(_, r)| r)
    }

    /// Compressed form for the network and replays.
    pub fn encode(&self) -> Vec<u8> {
        let json = serde_json::to_vec(self).expect("a layout is plain data");
        miniz_oxide::deflate::compress_to_vec_zlib(&json, 6)
    }

    /// Reads [`encode`](Self::encode)d bytes, which may come from anywhere.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_LAYOUT_BYTES {
            return Err(format!("map layout is too long: {} bytes", bytes.len()));
        }
        let json = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(bytes, MAX_LAYOUT_JSON)
            .map_err(|e| format!("map layout cannot be decompressed: {e}"))?;
        let layout: Self =
            serde_json::from_slice(&json).map_err(|e| format!("map layout cannot be read: {e}"))?;
        layout.validate()?;
        Ok(layout)
    }

    /// Rejects layouts that could make [`build`] panic or run for very long.
    fn validate(&self) -> Result<(), String> {
        let bad = |what: &str| Err(format!("map layout has bad {what}"));
        if !MAP_TEAM_COUNTS.contains(&self.teams) || !MAP_SIZES.contains(&self.size) {
            return bad("settings");
        }
        if !self.bases.is_empty() && self.bases.len() != usize::from(self.teams) {
            return bad("bases");
        }
        let side = self.size as f32;
        // Rivers and roads may run past the edge of the map
        let near = |c: f32| (-side..=side * 2.0).contains(&c);
        let on_map = |c: f32| (0.0..=side).contains(&c);
        let small = |v: f32| (0.0..=100.0).contains(&v);
        let angle = |a: f32| a.abs() <= 7.0;
        let river_points: usize = self.rivers.iter().map(Vec::len).sum();
        let road_points: usize = self.roads.iter().map(|r| r.points.len()).sum();
        if river_points > 4000
            || !self
                .rivers
                .iter()
                .flatten()
                .all(|p| near(p[0]) && near(p[1]) && small(p[2]))
        {
            return bad("rivers");
        }
        let water_ok = |w: &WaterBodyEntry| {
            w.c.iter().all(|&v| near(v))
                && (0.0..=side * 2.0).contains(&w.rx)
                && (0.0..=side * 2.0).contains(&w.rz)
                && angle(w.angle_rad)
                && (w.polygon.is_empty() || (3..=128).contains(&w.polygon.len()))
                && w.polygon.iter().flatten().all(|&v| near(v))
        };
        if self.water_bodies.len() > 64 || !self.water_bodies.iter().all(water_ok) {
            return bad("water_bodies");
        }
        let road_ok = |r: &RoadEntry| small(r.width) && r.points.iter().flatten().all(|&c| near(c));
        if road_points > 8000 || !self.roads.iter().all(road_ok) {
            return bad("roads");
        }
        let bridge_ok = |b: &BridgeEntry| {
            b.a.iter().chain(&b.b).all(|&c| near(c))
                && small(b.width)
                && small(b.ramp_len)
                && (b.a[0] - b.b[0]).abs() + (b.a[1] - b.b[1]).abs() > 0.5
        };
        if self.bridges.len() > 64 || !self.bridges.iter().all(bridge_ok) {
            return bad("bridges");
        }
        let ford_ok = |f: &FordEntry| {
            f.a.iter().chain(&f.b).all(|&c| near(c))
                && small(f.width)
                && (f.a[0] - f.b[0]).abs() + (f.a[1] - f.b[1]).abs() > 0.5
        };
        if self.fords.len() > 32 || !self.fords.iter().all(ford_ok) {
            return bad("fords");
        }
        if !self.bases.iter().flatten().all(|&c| on_map(c)) || !angle(self.hill_phase) {
            return bad("bases");
        }
        if self.buildings.len() > 700
            || !self.buildings.iter().all(|b| {
                b.kind.is_civilian_or_derrick()
                    && b.look.suits(b.kind)
                    && on_map(b.x)
                    && on_map(b.z)
            })
        {
            return bad("buildings");
        }
        let runs = [
            &self.forest_runs,
            &self.crop_runs.grain,
            &self.crop_runs.corn,
        ];
        if !runs
            .into_iter()
            .flatten()
            .all(|&[z, x, len]| z < self.size && x < self.size && len <= self.size - x)
        {
            return bad("tiles");
        }
        let field_ok = |f: &FieldEntry| {
            f.c.iter().all(|&c| near(c))
                && f.half.iter().all(|&h| small(h))
                && angle(f.row_angle_rad)
        };
        if self.fields.len() > 1000 || !self.fields.iter().all(field_ok) {
            return bad("fields");
        }
        let cliff_ok = |c: &CliffEntry| {
            c.c.iter().all(|&v| near(v))
                && [c.rx, c.rz, c.top_height].iter().all(|&v| small(v))
                && angle(c.angle_rad)
                && c.ramp_angle_rad.iter().all(|&a| angle(a))
                && c.extra_ramps.len() <= 8
                && c.extra_ramps.iter().all(|&a| angle(a))
                && (c.polygon.is_empty() || (3..=64).contains(&c.polygon.len()))
                && c.polygon.iter().flatten().all(|&v| near(v))
                && c.ramp_portals.len() <= 8
                && c.ramp_portals
                    .iter()
                    .all(|p| near(p[0]) && near(p[1]) && small(p[2]))
        };
        if self.cliffs.len() > 64 || !self.cliffs.iter().all(cliff_ok) {
            return bad("hills");
        }
        let square_ok = |s: &SquareEntry| {
            let (p, a) = s.position_and_angle();
            p.iter().all(|&c| near(c)) && angle(a)
        };
        if self.squares.len() > 256 || !self.squares.iter().all(square_ok) {
            return bad("squares");
        }
        if !self.village.iter().all(|v| small(v.square_radius)) {
            return bad("village");
        }
        if self.building_reach.len() > self.buildings.len() {
            return bad("building_reach");
        }
        for (k, &(idx, _)) in self.building_reach.iter().enumerate() {
            if idx >= self.buildings.len()
                || self.building_reach[..k]
                    .iter()
                    .any(|&(prev, _)| prev == idx)
            {
                return bad("building_reach");
            }
        }
        Ok(())
    }

    /// Hash of the finished tiles, to compare the map of two machines.
    pub fn tile_hash(cells: &[u8]) -> u64 {
        cells.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
        })
    }
}

/// Builds the terrain of a layout.
pub fn build(layout: &MapLayout) -> (TerrainGrid, MapMetadata, MapFeatures) {
    let (teams, size) = (layout.teams, layout.size);
    let style = map_style(layout.map);
    let mut spawn_regions = team_spawn_regions(size, size, teams);
    for (region, &[x, z]) in spawn_regions.iter_mut().zip(&layout.bases) {
        (region.center_x, region.center_z) = (x, z);
    }
    let features = map_features(layout, &style);
    let mut grid = TerrainGrid::new(size, size);
    grid.bridges = features.bridges.clone();

    sculpt_ground(&mut grid, &features, &spawn_regions, |x, z| {
        style
            .level_ground
            .unwrap_or_else(|| symmetric_hills(layout.hill_phase, size as f32 * 0.5, teams, x, z))
    });
    paint_runs(&mut grid, &layout.forest_runs, TerrainCell::Forest);
    paint_runs(&mut grid, &layout.crop_runs.grain, TerrainCell::Crops);
    paint_runs(&mut grid, &layout.crop_runs.corn, TerrainCell::Crops);
    paint_roads_and_bridges(&mut grid, &features);

    let mut civilian_buildings = Vec::with_capacity(layout.buildings.len());
    for &BuildingEntry { kind, x, z, look } in &layout.buildings {
        if kind.is_oil_derrick() {
            level_flat_building_pad(&mut grid, x, z, 3.1, 4.8);
        }
        civilian_buildings.push(CivilianPlacement { kind, x, z, look });
    }

    let meta = MapMetadata {
        schema_version: 2,
        name: format!("{} ({teams}T)", style.name),
        seed: layout.seed,
        width: size,
        height: size,
        biome: style.biome,
        team_count: teams,
        spawn_regions,
        civilian_buildings,
        map: layout.map,
    };
    (grid, meta, features)
}

fn map_features(file: &MapLayout, spec: &MapStyle) -> MapFeatures {
    let centre = file.size as f32 * 0.5;
    let rivers = file
        .rivers
        .iter()
        .map(|points| RiverSpline {
            points: points
                .iter()
                .map(|&[x, z, half_width]| RiverPoint { x, z, half_width })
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
            screen_angle_deg: screen_angle_deg(b.b[0] - b.a[0], b.b[1] - b.a[1]),
            infantry_only: b.infantry_only,
            destructible: b.destructible,
            destroyed: false,
        })
        .collect();
    let fords = file
        .fords
        .iter()
        .map(|f| FordSpan {
            x0: f.a[0],
            z0: f.a[1],
            x1: f.b[0],
            z1: f.b[1],
            width: f.width,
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
        file.buildings.iter().any(|b| {
            b.kind.is_oil_derrick()
                && (b.x - x).abs() < CITY_SQUARE_HALF
                && (b.z - z).abs() < CITY_SQUARE_HALF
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
    let water_bodies = file
        .water_bodies
        .iter()
        .map(|w| WaterBody {
            x: w.c[0],
            z: w.c[1],
            rx: w.rx,
            rz: w.rz,
            angle_rad: w.angle_rad,
            polygon: w.polygon.clone(),
            is_island: w.is_island,
        })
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
            ramp_angle_rad: c.ramp_angle_rad,
            extra_ramps: c.extra_ramps.clone(),
            polygon: c.polygon.clone(),
            ramp_portals: c.ramp_portals.clone(),
            allow_spawn: c.allow_spawn,
            flat_top: c.flat_top,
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
        ocean_base: file.ocean_base,
        rivers,
        water_bodies,
        roads,
        bridges,
        fords,
        plazas,
        cliffs,
        forest_species: spec.forest_species,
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
                .all(|a| libm::sinf((a.angle_rad - j.arms[0].angle_rad) * 2.0).abs() < 0.1)
        })
        .flat_map(|j| {
            j.arms.iter().map(|a| {
                let distance = a.half_width + CROSSWALK_SETBACK;
                CrosswalkMarker {
                    x: j.x + libm::cosf(a.angle_rad) * distance,
                    z: j.z + libm::sinf(a.angle_rad) * distance,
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
    let deg = libm::atan2f(v, u).to_degrees().round() as i16;
    match deg {
        91.. => deg - 180,
        ..=-90 => deg + 180,
        _ => deg,
    }
}

/// Rolling hills averaged over the map's rotations, so no team gets the better ground.
fn symmetric_hills(phase: f32, centre: f32, teams: u8, x: f32, z: f32) -> f32 {
    let (dx, dz) = (x - centre, z - centre);
    let sum: f32 = (0..teams)
        .map(|k| {
            let (sin, cos) = libm::sincosf(f32::from(k) * TAU / f32::from(teams));
            rolling_hills(
                phase,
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
    use std::collections::BTreeMap;

    use crate::map_check;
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

    #[test]
    fn every_supported_team_count_and_size_has_a_layout() {
        for map in MapId::ALL {
            for teams in 2..=8 {
                for size in [64, 192, 256, 320, 384, 512] {
                    let shipped = all_layouts().any(|l| l == (map, teams, size));
                    assert_eq!(
                        MAP_TEAM_COUNTS.contains(&teams) && MAP_SIZES.contains(&size),
                        shipped,
                        "{}",
                        layout_name(map, teams, size)
                    );
                }
            }
        }
    }

    #[test]
    fn standard_layouts_pass_the_checks_for_generated_maps() {
        for_each_layout(|map, teams, size| {
            let name = layout_name(map, teams, size);
            let layout = standard_layout(map, teams, size).unwrap();
            assert!(layout.is_standard(), "{name}");
            map_check::check(&layout).unwrap_or_else(|e| panic!("{name}: {e}"));
        });
    }

    #[test]
    fn ground_with_an_even_team_count_is_symmetric_under_a_half_turn() {
        for_each_layout(|map, teams, size| {
            if teams % 2 != 0 {
                return; // Three-way symmetry does not fit a square grid.
            }
            let (grid, ..) = build(&standard_layout(map, teams, size).unwrap());
            let last = grid.cells.len() - 1;
            let height = (0..=last)
                .map(|i| (grid.heights[i] - grid.heights[last - i]).abs())
                .fold(0.0, f32::max);
            // Derrick pads sample their height at tile corners, which is off by a hair when mirrored.
            assert!(
                height < 0.02,
                "{}: ground differs by {height}",
                layout_name(map, teams, size)
            );
        });
    }

    #[test]
    fn the_quick_river_distance_is_exact() {
        for (map, seed) in [(MapId::Farmland, 3), (MapId::AlpineVillage, 4)] {
            let (_, _, features) = build(&mapgen::generate(map, seed, 3, 192).unwrap());
            let (bounds, mut nearest) = (features.river_bounds(), 0);
            for (x, z) in
                (0..192).flat_map(|z| (0..192).map(move |x| (x as f32 + 0.5, z as f32 + 0.5)))
            {
                let quick = features.sample_river_sdf_near(&bounds, &mut nearest, x, z);
                assert_eq!(
                    quick,
                    features.sample_river_sdf(x, z),
                    "{map:?} at {x}, {z}"
                );
            }
        }
    }

    #[test]
    fn layouts_survive_encoding_and_bad_ones_are_refused() {
        let good = mapgen::generate(MapId::Farmland, 5, 3, 192).unwrap();
        let bytes = good.encode();
        assert_eq!(MapLayout::decode(&bytes).unwrap(), good);
        for (map, teams, size) in all_layouts() {
            let layout = standard_layout(map, teams, size).unwrap();
            assert_eq!(MapLayout::decode(&layout.encode()).unwrap(), layout);
        }

        assert!(MapLayout::decode(&[]).is_err());
        assert!(MapLayout::decode(&bytes[..bytes.len() / 2]).is_err());
        assert!(MapLayout::decode(&vec![0; MAX_LAYOUT_BYTES + 1]).is_err());
        let bomb = miniz_oxide::deflate::compress_to_vec_zlib(&vec![b' '; MAX_LAYOUT_JSON * 2], 6);
        assert!(
            MapLayout::decode(&bomb).is_err(),
            "too long after decompression"
        );
        let spoil: [fn(&mut MapLayout); 7] = [
            |l| l.size = 100_000,
            |l| l.teams = 9,
            |l| l.forest_runs.push([0, 190, 50]),
            |l| l.crop_runs.corn.push([4_000_000_000, 0, 1]),
            |l| {
                l.buildings
                    .push(BuildingEntry::new(BuildingKind::OilDerrick, 1e9, 5.0))
            },
            |l| {
                l.buildings
                    .push(BuildingEntry::new(BuildingKind::Factory, 50.0, 50.0))
            },
            |l| l.roads[0].points[0] = [-1e6, 0.0],
        ];
        for (i, spoil) in spoil.iter().enumerate() {
            let mut bad = good.clone();
            spoil(&mut bad);
            assert!(
                MapLayout::decode(&bad.encode()).is_err(),
                "spoiled layout {i} was accepted"
            );
        }
    }

    fn world_on(map: MapId, players: u8, teams: u8, size: u32) -> World {
        let mut config =
            MatchConfig::symmetric_sized(STANDARD_LAYOUT_SEED, players, teams, size, size);
        config.map = map;
        World::new_match(config)
    }

    /// `tools/check-map-parity.mjs` compares the WASM build against the same file.
    #[test]
    fn tiles_match_the_hashes_the_wasm_build_is_checked_against() {
        let got: BTreeMap<String, String> = all_layouts()
            .map(|(map, teams, size)| {
                let world = world_on(map, teams, teams, size);
                let hash = MapLayout::tile_hash(&world.terrain.cells);
                (layout_name(map, teams, size), format!("{hash:016x}"))
            })
            .collect();
        let want: BTreeMap<String, String> =
            serde_json::from_str(include_str!("../maps/cell-hashes.json")).unwrap();
        assert_eq!(
            got,
            want,
            "update maps/cell-hashes.json to:\n{}",
            serde_json::to_string_pretty(&got).unwrap()
        );
    }

    /// Each hill has one ramp, so a mistake there would leave the high ground out of reach.
    #[test]
    fn both_city_hills_are_an_equal_climb_from_either_base() {
        let world = world_on(MapId::UrbanDesert, 2, 2, 256);
        let grid = &world.terrain;
        let tank = UnitKind::Tank.radius() + UnitKind::Tank.footprint_clearance_margin();
        let open = map_check::open_tiles(grid, tank);
        let meta = world.map_metadata.as_ref().unwrap();
        let routes: Vec<u32> = meta
            .spawn_regions
            .iter()
            .flat_map(|s| {
                let dist = map_check::distances(
                    &open,
                    grid.width,
                    grid.index(s.center_x as u32, s.center_z as u32),
                );
                [96, 160].map(|c| {
                    let tiles = dist[c * grid.width as usize + c];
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
