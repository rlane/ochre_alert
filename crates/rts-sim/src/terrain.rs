//! Map terrain grid, building footprint occupancy, data-driven JSON map metadata,
//! and symmetric procedural map generation for 2-team up to 8-team (32-player) matches.

use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::map_features::{build_map_features, BankStyle, BridgeSpan, MapFeatures, MapTier};
use crate::map_layout::{self, layout_for_seed};
use crate::placement_rule::footprint_problem;
use crate::types::{BuildingKind, FowState, MapBiome, MapId, NavLayer, TerrainCell, UnitKind};

pub use crate::map_features::BRIDGE_DECK_HEIGHT;

/// Minimum required tile clearance between any building footprint cell and any `TerrainCell::Forest` tile.
/// No forest tile may exist within Chebyshev distance `<= 4` tiles of any footprint cell (4 clear tiles edge-to-edge).
pub const BUILDING_FOREST_CLEARANCE_TILES: i32 = 4;

/// Minimum edge-to-edge tile gap required between alive production buildings belonging to the same team.
pub const SAME_TEAM_BUILDING_KEEPOUT_TILES: f32 = 6.0;

/// 8 unit-circle perimeter offsets (cardinals + diagonals) for multi-point footprint legality checks.
pub const FOOTPRINT_OFFSETS_8: [(f32, f32); 8] = [
    (1.0, 0.0),
    (0.707_106_77, 0.707_106_77),
    (0.0, 1.0),
    (-0.707_106_77, 0.707_106_77),
    (-1.0, 0.0),
    (-0.707_106_77, -0.707_106_77),
    (0.0, -1.0),
    (0.707_106_77, -0.707_106_77),
];

/// Team starting zone descriptor in data-driven map metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpawnRegion {
    pub team_id: u8,
    pub center_x: f32,
    pub center_z: f32,
    pub radius: f32,
}

/// Civilian building placement descriptor in data-driven map metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CivilianPlacement {
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
}

/// Versioned JSON-serializable map metadata (DESIGN.md Section 5).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapMetadata {
    pub schema_version: u32,
    pub name: String,
    pub seed: u64,
    pub width: u32,
    pub height: u32,
    pub biome: MapBiome,
    pub team_count: u8,
    pub spawn_regions: Vec<SpawnRegion>,
    pub civilian_buildings: Vec<CivilianPlacement>,
    #[serde(default, skip_serializing_if = "MapId::is_classic")]
    pub map: MapId,
}

impl MapMetadata {
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

/// Contiguous row-major (`z * width + x`) terrain, occupancy, river SDF, and visibility layers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerrainGrid {
    pub width: u32,
    pub height: u32,
    /// World Y elevation per tile (`0.0` = water level, `< 0.0` = riverbed, `> 0.0` = land/hills).
    pub heights: Vec<f32>,
    /// `TerrainCell as u8` per tile.
    pub cells: Vec<u8>,
    /// Continuous signed distance to nearest river (`< 0` inside river, `0` shoreline, `> 0` on land).
    /// Deterministically rebuilt from `MapFeatures::rivers` on map load & checkpoint restore.
    #[serde(skip)]
    pub river_sdf: Vec<f32>,
    /// Oriented vector bridges (`0°`, `±45°`, `90°`, etc.) for exact flat deck & passability math.
    #[serde(default)]
    pub bridges: Vec<BridgeSpan>,
    /// `FowState as u8` per tile for the local viewer's team (derived from `FowSystem`).
    #[serde(skip)]
    pub fow: Vec<u8>,
    /// Active building entity ID occupying each tile (derived from `BuildingStore`).
    #[serde(skip)]
    pub building_occ: Vec<u32>,
    /// Incremented whenever building occupancy changes (invalidates cached flow fields).
    pub obstacle_version: u32,
}

/// Inclusive tile range `(min_x, max_x, min_z, max_z)` covered by a `fp_x` x `fp_z` building
/// centered at `(cx, cz)`. Placement checks and occupancy must both use this, otherwise a
/// building can occupy tiles that were never checked.
#[inline]
pub fn footprint_tile_bounds(cx: f32, cz: f32, fp_x: u8, fp_z: u8) -> (i32, i32, i32, i32) {
    let hx = (fp_x as f32) * 0.5;
    let hz = (fp_z as f32) * 0.5;
    (
        (cx - hx + 0.01).floor() as i32,
        (cx + hx - 0.01).floor() as i32,
        (cz - hz + 0.01).floor() as i32,
        (cz + hz - 0.01).floor() as i32,
    )
}

impl TerrainGrid {
    pub fn new(width: u32, height: u32) -> Self {
        let len = (width as usize) * (height as usize);
        Self {
            width,
            height,
            heights: vec![0.5; len],
            cells: vec![TerrainCell::Open as u8; len],
            river_sdf: vec![32.0; len],
            bridges: Vec::new(),
            fow: vec![FowState::Visible as u8; len],
            building_occ: vec![0; len],
            obstacle_version: 1,
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    #[inline]
    pub fn index(&self, ix: u32, iz: u32) -> usize {
        (iz as usize) * (self.width as usize) + (ix as usize)
    }

    #[inline]
    pub fn in_bounds(&self, ix: i32, iz: i32) -> bool {
        ix >= 0 && iz >= 0 && (ix as u32) < self.width && (iz as u32) < self.height
    }

    #[inline]
    pub fn set_cell(&mut self, ix: u32, iz: u32, cell: TerrainCell, height: f32) {
        if ix < self.width && iz < self.height {
            let idx = self.index(ix, iz);
            self.cells[idx] = cell as u8;
            self.heights[idx] = height;
        }
    }

    #[inline]
    pub fn cell_at(&self, ix: u32, iz: u32) -> TerrainCell {
        let cx = ix.min(self.width.saturating_sub(1));
        let cz = iz.min(self.height.saturating_sub(1));
        TerrainCell::from_u8(self.cells[self.index(cx, cz)])
    }

    /// The tile at world `(x, z)`, or the nearest one if that is off the map.
    #[inline]
    pub fn tile_at_world(&self, x: f32, z: f32) -> (u32, u32) {
        // `as` rounds towards zero. That differs from `floor` only below zero, which clamps to
        // zero either way, and it needs no call to the math library.
        (
            (x as i32).clamp(0, self.width as i32 - 1) as u32,
            (z as i32).clamp(0, self.height as i32 - 1) as u32,
        )
    }

    #[inline]
    pub fn cell_at_world(&self, x: f32, z: f32) -> TerrainCell {
        let (ix, iz) = self.tile_at_world(x, z);
        TerrainCell::from_u8(self.cells[self.index(ix, iz)])
    }

    #[inline]
    pub fn height_at(&self, ix: u32, iz: u32) -> f32 {
        let cx = ix.min(self.width.saturating_sub(1));
        let cz = iz.min(self.height.saturating_sub(1));
        self.heights[self.index(cx, cz)]
    }

    #[inline]
    pub fn building_at(&self, ix: u32, iz: u32) -> u32 {
        if ix < self.width && iz < self.height {
            self.building_occ[self.index(ix, iz)]
        } else {
            0
        }
    }

    /// Bilinearly interpolated continuous river signed distance at world `(x, z)`
    /// (`< 0.0` inside water, `0.0` shoreline, `> 0.0` on land).
    #[inline]
    pub fn sample_river_sdf(&self, x: f32, z: f32) -> f32 {
        if self.river_sdf.len() != self.cells.len() {
            return if self.cell_at_world(x, z) == TerrainCell::Water {
                -2.0
            } else {
                16.0
            };
        }
        let max_x = (self.width - 1) as f32;
        let max_z = (self.height - 1) as f32;
        // Sample relative to cell centers `(ix + 0.5, iz + 0.5)` matching SDF rasterization
        let cx = (x - 0.5).clamp(0.0, max_x);
        let cz = (z - 0.5).clamp(0.0, max_z);
        let x0 = cx as u32;
        let z0 = cz as u32;
        let x1 = (x0 + 1).min(self.width - 1);
        let z1 = (z0 + 1).min(self.height - 1);
        let fx = cx - (x0 as f32);
        let fz = cz - (z0 as f32);

        let d00 = self.river_sdf[self.index(x0, z0)];
        let d10 = self.river_sdf[self.index(x1, z0)];
        let d01 = self.river_sdf[self.index(x0, z1)];
        let d11 = self.river_sdf[self.index(x1, z1)];
        let dx0 = d00 + (d10 - d00) * fx;
        let dx1 = d01 + (d11 - d01) * fx;
        dx0 + (dx1 - dx0) * fz
    }

    /// True when `(x, z)` lies inside any oriented 3D bridge deck footprint.
    #[inline]
    pub fn is_on_bridge_deck(&self, x: f32, z: f32) -> bool {
        self.bridges
            .iter()
            .any(|b| !b.is_far_from(x, z) && b.contains_deck(x, z, 0.5, 0.0))
    }

    /// Rebuilds the continuous `river_sdf` grid deterministically from [`MapFeatures::rivers`].
    pub fn rebuild_river_sdf(&mut self, features: &MapFeatures, spawn_regions: &[SpawnRegion]) {
        let len = (self.width as usize) * (self.height as usize);
        if self.river_sdf.len() != len {
            self.river_sdf.resize(len, 32.0);
        }
        if features.rivers.is_empty() {
            self.river_sdf.fill(32.0);
            return;
        }
        let spawn_dry_r = if MapTier::from_dims(self.width, self.height) == MapTier::Small {
            21.0
        } else {
            28.0
        };
        for iz in 0..self.height {
            let z = iz as f32 + 0.5;
            for ix in 0..self.width {
                let x = ix as f32 + 0.5;
                let (raw_sdf, _) = features.sample_river_sdf(x, z);
                let min_spawn_dist = spawn_regions
                    .iter()
                    .map(|sr| ((x - sr.center_x).powi(2) + (z - sr.center_z).powi(2)).sqrt())
                    .fold(f32::MAX, f32::min);
                let sdf = if min_spawn_dist <= spawn_dry_r {
                    raw_sdf.max(6.0)
                } else {
                    raw_sdf
                };
                let idx = self.index(ix, iz);
                self.river_sdf[idx] = sdf;
            }
        }
    }

    /// Bilinearly interpolated terrain elevation at world coordinates `(x, z)`.
    /// Uses exact oriented-box [`BridgeSpan`] geometry for mathematically flat `BRIDGE_DECK_HEIGHT`
    /// decks and smooth ramp abutment transitions across `0°`, `±45°`, and `90°` bridges!
    #[inline]
    pub fn sample_height(&self, x: f32, z: f32) -> f32 {
        let max_x = (self.width - 1) as f32;
        let max_z = (self.height - 1) as f32;
        let cx = x.clamp(0.0, max_x);
        let cz = z.clamp(0.0, max_z);

        let x0 = cx as u32;
        let z0 = cz as u32;
        if self.cell_at(x0, z0) == TerrainCell::Bridge {
            return BRIDGE_DECK_HEIGHT;
        }
        let x1 = (x0 + 1).min(self.width - 1);
        let z1 = (z0 + 1).min(self.height - 1);

        let fx = cx - (x0 as f32);
        let fz = cz - (z0 as f32);

        let h00 = self.height_at(x0, z0);
        let h10 = self.height_at(x1, z0);
        let h01 = self.height_at(x0, z1);
        let h11 = self.height_at(x1, z1);

        let hx0 = h00 + (h10 - h00) * fx;
        let hx1 = h01 + (h11 - h01) * fx;
        let base_h = hx0 + (hx1 - hx0) * fz;

        if !self.bridges.is_empty() {
            let mut best_blend = 0.0_f32;
            let mut best_deck = BRIDGE_DECK_HEIGHT;
            for b in &self.bridges {
                if b.is_far_from(x, z) {
                    continue;
                }
                if let Some(blend) = b.elevation_blend(x, z) {
                    if blend > best_blend {
                        best_blend = blend;
                        best_deck = b.deck_height;
                    }
                }
            }
            if best_blend >= 0.999 {
                return best_deck;
            } else if best_blend > 0.0 {
                return base_h * (1.0 - best_blend) + best_deck * best_blend;
            }
        }

        base_h
    }

    /// Checks terrain passability using smooth continuous river SDF & exact oriented bridge decks.
    #[inline]
    pub fn is_terrain_passable(&self, unit_kind: UnitKind, x: f32, z: f32) -> bool {
        if x < 1.5 || z < 1.5 || x > (self.width as f32 - 1.5) || z > (self.height as f32 - 1.5) {
            return false;
        }
        if unit_kind.is_air() {
            return true;
        }
        let cell = self.cell_at_world(x, z);
        let on_land = if self.river_sdf.len() == self.cells.len() {
            let clear = match cell {
                TerrainCell::Cliff => false,
                TerrainCell::Forest => unit_kind != UnitKind::Tank,
                _ => true,
            };
            // Not `>=`, which differs for NaN.
            #[allow(clippy::neg_cmp_op_on_partial_ord)]
            let dry = !(self.sample_river_sdf(x, z) < 0.35);
            clear && dry
        } else {
            cell.is_passable(unit_kind)
        };
        on_land || self.is_on_bridge_deck(x, z)
    }

    /// Checks full passability including terrain and solid building footprints.
    #[inline]
    pub fn is_passable(&self, unit_kind: UnitKind, x: f32, z: f32) -> bool {
        if !self.is_terrain_passable(unit_kind, x, z) {
            return false;
        }
        if unit_kind.is_air() {
            return true;
        }
        let (ix, iz) = self.tile_at_world(x, z);
        self.building_occ[self.index(ix, iz)] == 0
    }

    /// Whether a square of `2 * radius` around `(x, z)` is on dry land, clear of terrain that
    /// `layer` can't enter. A quick test for open ground: `false` means that it is unclear.
    #[inline]
    fn is_open_ground(&self, x: f32, z: f32, radius: f32, layer: NavLayer) -> bool {
        let (min_x, max_x) = (x - radius, x + radius);
        let (min_z, max_z) = (z - radius, z + radius);
        let on_map = min_x >= 1.5
            && min_z >= 1.5
            && max_x <= self.width as f32 - 1.5
            && max_z <= self.height as f32 - 1.5;
        if !on_map || self.river_sdf.len() != self.cells.len() {
            return false;
        }

        let blocks_tank = layer == NavLayer::Tank;
        let is_clear = (min_z as usize..=max_z as usize).all(|iz| {
            let row = iz * self.width as usize;
            self.cells[row + min_x as usize..=row + max_x as usize]
                .iter()
                .all(|&c| {
                    c != TerrainCell::Cliff as u8
                        && !(blocks_tank && c == TerrainCell::Forest as u8)
                })
        });
        // The samples that `sample_river_sdf` interpolates between. The limit is a little higher
        // than in `is_terrain_passable` to allow for rounding.
        is_clear
            && ((min_z - 0.5) as usize..=(max_z - 0.5) as usize + 1).all(|iz| {
                let row = iz * self.width as usize;
                self.river_sdf[row + (min_x - 0.5) as usize..=row + (max_x - 0.5) as usize + 1]
                    .iter()
                    .all(|&d| d >= 0.36)
            })
    }

    /// Checks 8-point perimeter + center terrain passability for a ground footprint of `radius`.
    #[inline]
    pub fn is_footprint_terrain_passable(
        &self,
        x: f32,
        z: f32,
        radius: f32,
        layer: NavLayer,
    ) -> bool {
        if self.is_open_ground(x, z, radius.max(0.0), layer) {
            return true;
        }
        let unit_kind = layer.sample_unit_kind();
        if !self.is_terrain_passable(unit_kind, x, z) {
            return false;
        }
        if radius <= 0.01 {
            return true;
        }
        for &(ox, oz) in &FOOTPRINT_OFFSETS_8 {
            if !self.is_terrain_passable(unit_kind, x + ox * radius, z + oz * radius) {
                return false;
            }
        }
        true
    }

    /// Checks 8-point perimeter + center clearance against solid `building_occ` footprints.
    #[inline]
    pub fn is_footprint_building_clear(&self, x: f32, z: f32, radius: f32) -> bool {
        // Most of the time there is nothing around at all.
        let reach = radius.max(0.0);
        let (min_x, min_z) = self.tile_at_world(x - reach, z - reach);
        let (max_x, max_z) = self.tile_at_world(x + reach, z + reach);
        if (min_z..=max_z).all(|iz| {
            self.building_occ[self.index(min_x, iz)..=self.index(max_x, iz)]
                .iter()
                .all(|&id| id == 0)
        }) {
            return true;
        }

        let (cx, cz) = self.tile_at_world(x, z);
        if self.building_occ[self.index(cx, cz)] != 0 {
            return false;
        }
        if radius <= 0.01 {
            return true;
        }
        for &(ox, oz) in &FOOTPRINT_OFFSETS_8 {
            let px = x + ox * radius;
            let pz = z + oz * radius;
            let (ix, iz) = self.tile_at_world(px, pz);
            if self.building_occ[self.index(ix, iz)] != 0 {
                return false;
            }
        }
        true
    }

    /// Multi-point 8-perimeter footprint legality check (terrain + building occupancy).
    #[inline]
    pub fn is_footprint_passable(&self, x: f32, z: f32, radius: f32, layer: NavLayer) -> bool {
        self.is_footprint_terrain_passable(x, z, radius, layer)
            && self.is_footprint_building_clear(x, z, radius)
    }

    /// Convenience wrapper checking a unit archetype's full footprint (`radius + margin`).
    #[inline]
    pub fn is_unit_footprint_passable(
        &self,
        unit_kind: UnitKind,
        x: f32,
        z: f32,
        margin: f32,
    ) -> bool {
        let Some(layer) = NavLayer::for_unit(unit_kind) else {
            return self.is_terrain_passable(unit_kind, x, z);
        };
        self.is_footprint_passable(x, z, unit_kind.radius() + margin, layer)
    }

    /// Counts how many of the center + 8 perimeter points hit impassable terrain or `building_occ`,
    /// and returns a unit outward clearance push direction `(push_x, push_z, violation_count)`.
    pub fn footprint_clearance_vector(
        &self,
        unit_kind: UnitKind,
        x: f32,
        z: f32,
        radius: f32,
    ) -> (f32, f32, u32) {
        if unit_kind.is_air() {
            return (0.0, 0.0, 0);
        }
        let mut violations = 0u32;
        if !self.is_passable(unit_kind, x, z) {
            violations += 1;
        }
        let mut push_x = 0.0_f32;
        let mut push_z = 0.0_f32;
        for &(ox, oz) in &FOOTPRINT_OFFSETS_8 {
            let px = x + ox * radius;
            let pz = z + oz * radius;
            if !self.is_passable(unit_kind, px, pz) {
                violations += 1;
                push_x -= ox;
                push_z -= oz;
            }
        }
        let len = (push_x * push_x + push_z * push_z).sqrt();
        if len > 1e-4 {
            (push_x / len, push_z / len, violations)
        } else {
            (0.0, 0.0, violations)
        }
    }

    /// Whether the footprint of a building centered at `(cx, cz)` is free and buildable. Players
    /// have to keep further distances: see `placement_problem`.
    pub fn can_place_building(&self, kind: BuildingKind, cx: f32, cz: f32) -> bool {
        if footprint_problem(self, kind, cx, cz).is_some() {
            return false;
        }
        let (fx, fz) = kind.footprint();
        let (min_x, max_x, min_z, max_z) = footprint_tile_bounds(cx, cz, fx, fz);
        (min_z..=max_z).all(|iz| {
            (min_x..=max_x).all(|ix| self.building_occ[self.index(ix as u32, iz as u32)] == 0)
        })
    }

    /// Marks or clears a building's footprint in `building_occ` and bumps `obstacle_version`.
    /// Covers every tile intersecting the exact centered AABB `[cx - fp_x/2, cx + fp_x/2] × [cz - fp_z/2, cz + fp_z/2]`.
    pub fn set_building_footprint(
        &mut self,
        building_id: u32,
        cx: f32,
        cz: f32,
        fp_x: u8,
        fp_z: u8,
        occupy: bool,
    ) {
        let (min_x, max_x, min_z, max_z) = footprint_tile_bounds(cx, cz, fp_x, fp_z);

        for iz in min_z..=max_z {
            for ix in min_x..=max_x {
                if self.in_bounds(ix, iz) {
                    let idx = self.index(ix as u32, iz as u32);
                    if occupy {
                        self.building_occ[idx] = building_id;
                    } else if self.building_occ[idx] == building_id {
                        self.building_occ[idx] = 0;
                    }
                }
            }
        }
        self.obstacle_version = self.obstacle_version.wrapping_add(1).max(1);
    }

    /// Finds the nearest passable world coordinate within `max_radius` tiles.
    pub fn find_nearest_passable(
        &self,
        unit_kind: UnitKind,
        x: f32,
        z: f32,
        max_radius: i32,
    ) -> (f32, f32) {
        let cx = x.clamp(2.0, self.width as f32 - 2.0);
        let cz = z.clamp(2.0, self.height as f32 - 2.0);
        if self.is_passable(unit_kind, cx, cz) {
            return (cx, cz);
        }

        let base_x = cx.floor() as i32;
        let base_z = cz.floor() as i32;
        for r in 1..=max_radius {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    let tx = (base_x + dx) as f32 + 0.5;
                    let tz = (base_z + dz) as f32 + 0.5;
                    if self.is_passable(unit_kind, tx, tz) {
                        return (tx, tz);
                    }
                }
            }
        }
        (cx, cz)
    }

    /// Finds the nearest world coordinate where the unit's full 8-point footprint (`radius + margin`)
    /// is passable and clear of buildings, falling back to [`Self::find_nearest_passable`].
    pub fn find_nearest_footprint_passable(
        &self,
        unit_kind: UnitKind,
        x: f32,
        z: f32,
        margin: f32,
        max_radius: i32,
    ) -> (f32, f32) {
        let min_b = (2.0 + unit_kind.radius() + margin).min(6.0);
        let cx = x.clamp(min_b, self.width as f32 - min_b);
        let cz = z.clamp(min_b, self.height as f32 - min_b);
        if unit_kind.is_air() || self.is_unit_footprint_passable(unit_kind, cx, cz, margin) {
            return (cx, cz);
        }

        let base_x = cx.floor() as i32;
        let base_z = cz.floor() as i32;
        for r in 1..=max_radius {
            let mut best: Option<(f32, f32, f32)> = None;
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    let tx = (base_x + dx) as f32 + 0.5;
                    let tz = (base_z + dz) as f32 + 0.5;
                    if self.is_unit_footprint_passable(unit_kind, tx, tz, margin) {
                        let d_sq = (tx - cx).powi(2) + (tz - cz).powi(2);
                        if best.is_none_or(|b| d_sq < b.0) {
                            best = Some((d_sq, tx, tz));
                        }
                    }
                }
            }
            if let Some((_, bx, bz)) = best {
                return (bx, bz);
            }
        }
        self.find_nearest_passable(unit_kind, cx, cz, max_radius)
    }
}

/// Generates a symmetric deterministic procedural map supporting 2..=8 teams (up to 32 players).
pub fn generate_procedural_map(
    seed: u64,
    width: u32,
    height: u32,
    team_count: u8,
    biome: MapBiome,
) -> (TerrainGrid, MapMetadata) {
    let (grid, meta, _features) =
        generate_procedural_map_with_features(seed, width, height, team_count, biome);
    (grid, meta)
}

/// Generates the terrain for `map`, falling back to the classic maps when it does not support
/// the requested team count or size. This makes the layout from the seed, which takes a while. A client
/// that was sent a layout must use [`map_layout::build`] instead.
pub fn generate_map(
    map: MapId,
    seed: u64,
    width: u32,
    height: u32,
    team_count: u8,
    biome: MapBiome,
) -> (TerrainGrid, MapMetadata, MapFeatures) {
    let map = map.resolve(team_count, width, height);
    layout_for_seed(map, seed, team_count, width)
        .map(|layout| map_layout::build(&layout))
        .unwrap_or_else(|| {
            generate_procedural_map_with_features(seed, width, height, team_count, biome)
        })
}

/// Generates a symmetric deterministic procedural map along with its vector/SDF [`MapFeatures`].
pub fn generate_procedural_map_with_features(
    seed: u64,
    width: u32,
    height: u32,
    team_count: u8,
    biome: MapBiome,
) -> (TerrainGrid, MapMetadata, MapFeatures) {
    let teams = team_count.clamp(2, 8);
    let mut grid = TerrainGrid::new(width, height);
    let phase = ((seed % 1024) as f32) * 0.017;

    let scale_down = ((width.min(height) as f32) / 256.0).min(1.0);
    let spawn_forest_keepout = 26.0 * scale_down;
    let spawn_civ_keepout = 24.0 * scale_down;

    let spawn_regions = team_spawn_regions(width, height, teams);

    let (features, raw_civs) = build_map_features(seed, width, height, teams, biome);
    grid.bridges = features.bridges.clone();

    // Pass 1: Soft undulating pastoral meadows sculpted by plateaus, plazas, cliffs, and rivers.
    sculpt_ground(
        &mut grid,
        &features,
        &spawn_regions,
        rolling_hills_by_tile(phase, width, height),
    );

    // Pass 2: Organic stealth forest clusters (keeping spawn zones, plazas, Oil Derrick pads, water & cliffs clear)
    for fc in &features.forests {
        let min_x = ((fc.x - fc.radius * 1.25).floor() as i32).max(2) as u32;
        let max_x = ((fc.x + fc.radius * 1.25).ceil() as i32).min(width as i32 - 3) as u32;
        let min_z = ((fc.z - fc.radius * 1.25).floor() as i32).max(2) as u32;
        let max_z = ((fc.z + fc.radius * 1.25).ceil() as i32).min(height as i32 - 3) as u32;

        for iz in min_z..=max_z {
            for ix in min_x..=max_x {
                let px = ix as f32 + 0.5;
                let pz = iz as f32 + 0.5;
                let near_spawn = spawn_regions.iter().any(|sr| {
                    ((px - sr.center_x).powi(2) + (pz - sr.center_z).powi(2)).sqrt()
                        < spawn_forest_keepout
                });
                let near_derrick = raw_civs.iter().any(|&(kind, dx, dz)| {
                    kind.is_oil_derrick() && (px - dx).powi(2) + (pz - dz).powi(2) < 6.5 * 6.5
                });
                if near_spawn
                    || near_derrick
                    || features.plazas.iter().any(|p| p.contains(px, pz, 2.0))
                {
                    continue;
                }
                let idx = grid.index(ix, iz);
                if grid.river_sdf[idx] < 2.2 {
                    continue;
                }
                let dx = px - fc.x;
                let dz = pz - fc.z;
                let angle = dz.atan2(dx);
                let organic = 1.0 + 0.16 * (angle * 3.0).sin() + 0.10 * (angle * 5.0).cos();
                if (dx * dx + dz * dz).sqrt() <= fc.radius * organic
                    && grid.cell_at(ix, iz) == TerrainCell::Open
                {
                    let h = grid.height_at(ix, iz);
                    grid.set_cell(ix, iz, TerrainCell::Forest, h);
                }
            }
        }
    }

    // Pass 3: Rasterize vector road ribbons & oriented 3D bridges (exact alignment with MapFeatures!)
    paint_roads_and_bridges(&mut grid, &features);

    // Pass 4: Neutral Oil Derricks & Civilian town placements strictly validated clear of rivers,
    // roads, bridges & each other! Level a flat concrete-ready pad under every Oil Derrick so
    // hilltop & countryside pads sit 100% flush with zero floating corners.
    let mut civilian_buildings: Vec<CivilianPlacement> = Vec::new();
    for &(kind, rx, rz) in &raw_civs {
        let search_r = if kind.is_oil_derrick() { 22 } else { 14 };
        if let Some((px, pz)) = find_clear_civilian_site(
            &grid,
            &features,
            &civilian_buildings,
            kind,
            rx,
            rz,
            search_r,
        ) {
            let near_spawn = spawn_regions.iter().any(|sr| {
                ((px - sr.center_x).powi(2) + (pz - sr.center_z).powi(2)).sqrt() < spawn_civ_keepout
            });
            if !near_spawn {
                if kind.is_oil_derrick() {
                    level_flat_building_pad(&mut grid, px, pz, 3.1, 4.8);
                }
                civilian_buildings.push(CivilianPlacement { kind, x: px, z: pz });
            }
        }
    }

    let meta = MapMetadata {
        schema_version: 2,
        name: format!("Ochre River Valley ({}T-{})", teams, seed),
        seed,
        width,
        height,
        biome,
        team_count: teams,
        spawn_regions,
        civilian_buildings,
        map: MapId::Classic,
    };

    (grid, meta, features)
}

/// Symmetric spawn region of each team.
pub(crate) fn team_spawn_regions(width: u32, height: u32, teams: u8) -> Vec<SpawnRegion> {
    let wf = width as f32;
    let hf = height as f32;
    let cx = wf * 0.5;
    let cz = hf * 0.5;
    let scale_down = ((width.min(height) as f32) / 256.0).min(1.0);
    let spawn_r_2t = (26.0 * scale_down).max(20.0);
    let spawn_r_4t = (24.0 * scale_down).max(18.0);

    if teams == 2 {
        vec![
            SpawnRegion {
                team_id: 0,
                center_x: wf * 0.175,
                center_z: hf * 0.825,
                radius: spawn_r_2t,
            },
            SpawnRegion {
                team_id: 1,
                center_x: wf * 0.825,
                center_z: hf * 0.175,
                radius: spawn_r_2t,
            },
        ]
    } else if teams == 4 {
        vec![
            SpawnRegion {
                team_id: 0,
                center_x: wf * 0.18,
                center_z: hf * 0.82,
                radius: spawn_r_4t,
            },
            SpawnRegion {
                team_id: 1,
                center_x: wf * 0.82,
                center_z: hf * 0.18,
                radius: spawn_r_4t,
            },
            SpawnRegion {
                team_id: 2,
                center_x: wf * 0.18,
                center_z: hf * 0.18,
                radius: spawn_r_4t,
            },
            SpawnRegion {
                team_id: 3,
                center_x: wf * 0.82,
                center_z: hf * 0.82,
                radius: spawn_r_4t,
            },
        ]
    } else {
        let ring_r = wf.min(hf) * 0.36;
        (0..teams)
            .map(|t| {
                let ang = (t as f32) * TAU / (teams as f32) + std::f32::consts::FRAC_PI_4;
                SpawnRegion {
                    team_id: t,
                    center_x: cx + ang.cos() * ring_r,
                    center_z: cz + ang.sin() * ring_r,
                    radius: (20.0 * scale_down).max(16.0),
                }
            })
            .collect()
    }
}

/// Soft undulating meadow height used as the base of every natural map. Uses `libm` rather than the
/// platform's functions, whose last bit differs between native and WASM builds.
pub(crate) fn rolling_hills(phase: f32, x: f32, z: f32) -> f32 {
    let hill = 0.88
        + 0.42 * libm::sinf(x * 0.036 + phase) * libm::cosf(z * 0.034 - phase)
        + 0.22 * libm::cosf((x + z) * 0.022)
        + 0.14 * libm::sinf((x - z) * 0.048);
    hill.max(0.55)
}

/// [`rolling_hills`] for tile centers only. Tables of its waves along x, along z, and along both
/// diagonals save several calls to the math library per tile.
fn rolling_hills_by_tile(phase: f32, width: u32, height: u32) -> impl Fn(f32, f32) -> f32 {
    let table = |len: u32, wave: &dyn Fn(f32) -> f32| -> Vec<f32> {
        (0..len).map(|i| wave(i as f32)).collect()
    };
    let wave_x = table(width, &|ix| libm::sinf((ix + 0.5) * 0.036 + phase));
    let wave_z = table(height, &|iz| libm::cosf((iz + 0.5) * 0.034 - phase));
    // By `ix + iz`, and by `ix - iz + height`. The tile centers' halves add up, or cancel out.
    let wave_sum = table(width + height, &|sum| libm::cosf((sum + 1.0) * 0.022));
    let wave_difference = table(width + height, &|sum| {
        libm::sinf((sum - height as f32) * 0.048)
    });
    move |x, z| {
        let (ix, iz) = (x as usize, z as usize);
        let hill = 0.88
            + 0.42 * wave_x[ix] * wave_z[iz]
            + 0.22 * wave_sum[ix + iz]
            + 0.14 * wave_difference[ix + height as usize - iz];
        hill.max(0.55)
    }
}

/// Fills cells, heights, and river SDF from `ground_height` and the vector features: flattened
/// spawn plateaus & urban plazas, sculpted cliff plateaus with access ramps, and smooth rivers.
pub(crate) fn sculpt_ground(
    grid: &mut TerrainGrid,
    features: &MapFeatures,
    spawn_regions: &[SpawnRegion],
    ground_height: impl Fn(f32, f32) -> f32,
) {
    let (width, height) = (grid.width, grid.height);
    let scale_down = ((width.min(height) as f32) / 256.0).min(1.0);
    let spawn_cliff_keepout = 34.0 * scale_down;
    let spawn_dry_r = if MapTier::from_dims(width, height) == MapTier::Small {
        21.0
    } else {
        28.0
    };
    let river_bounds = features.river_bounds();
    let mut nearest_river = 0;

    for iz in 0..height {
        let z = iz as f32 + 0.5;
        for ix in 0..width {
            let x = ix as f32 + 0.5;
            let idx = grid.index(ix, iz);

            let mut elev = ground_height(x, z);

            // Flatten each team's starting plateau cleanly
            let mut min_spawn_dist = f32::MAX;
            for sr in spawn_regions {
                let d = ((x - sr.center_x).powi(2) + (z - sr.center_z).powi(2)).sqrt();
                min_spawn_dist = min_spawn_dist.min(d);
                let plateau_r = sr.radius + 14.0;
                if d < plateau_r {
                    let t = (d / plateau_r).clamp(0.0, 1.0);
                    let s = t * t * (3.0 - 2.0 * t);
                    elev = 1.05 * (1.0 - s) + elev * s;
                }
            }

            // Flatten urban town plazas cleanly to deck-compatible elevation (1.0)
            for plaza in &features.plazas {
                if plaza.contains(x, z, 5.0) {
                    let t = if plaza.contains(x, z, 0.0) { 0.0 } else { 0.45 };
                    elev = 1.0 * (1.0 - t) + elev * t;
                }
            }

            // Village squares are level, easing back into the hills over the last few tiles
            for sq in &features.round_squares {
                let d = ((x - sq.x).powi(2) + (z - sq.z).powi(2)).sqrt() - sq.radius;
                let t = (d / 6.0).clamp(0.0, 1.0);
                let s = t * t * (3.0 - 2.0 * t);
                elev = 1.0 * (1.0 - s) + elev * s;
            }

            let mut cell = TerrainCell::Open;

            // Sculpted rocky cliff plateaus & ridge escarpments
            if min_spawn_dist > spawn_cliff_keepout {
                for cliff in &features.cliffs {
                    let (add_h, is_cliff) = cliff.evaluate(x, z);
                    if add_h > 0.001 {
                        elev += add_h;
                    }
                    if is_cliff {
                        cell = TerrainCell::Cliff;
                    }
                }
            }

            // Smooth continuous river Signed Distance Field (zero staircase edges!)
            let (raw_sdf, bank_style) =
                features.sample_river_sdf_near(&river_bounds, &mut nearest_river, x, z);
            // Keep spawn regions guaranteed dry
            let sdf = if min_spawn_dist <= spawn_dry_r {
                raw_sdf.max(6.0)
            } else {
                raw_sdf
            };
            grid.river_sdf[idx] = sdf;

            if sdf < 0.0 {
                let depth = ((-sdf) / 4.8).clamp(0.0, 1.0);
                elev = 0.18 - 1.55 * (depth * (2.0 - depth));
                cell = TerrainCell::Water;
            } else if bank_style == BankStyle::UrbanSeawall {
                if sdf < 1.6 {
                    // Crisp elevated stone quay right up to urban seawall edge
                    let t = (sdf / 1.6).clamp(0.0, 1.0);
                    elev = 0.92 * (1.0 - t) + elev.max(0.95) * t;
                }
            } else if sdf < 4.5 {
                // Smooth natural rural riverbank grading cleanly from dry shoreline (y >= 0.30,
                // strictly above rendered water surface y = 0.28) up into pastoral meadow.
                let t = (sdf / 4.5).clamp(0.0, 1.0);
                let s = t * t * (3.0 - 2.0 * t);
                elev = 0.30 * (1.0 - s) + elev.max(0.55) * s;
            }

            grid.set_cell(ix, iz, cell, elev);
        }
    }
}

/// Rasterizes vector road ribbons and oriented bridges into cells and heights.
pub(crate) fn paint_roads_and_bridges(grid: &mut TerrainGrid, features: &MapFeatures) {
    for road in &features.roads {
        let half_w = road.width * 0.5;
        for seg in road.points.windows(2) {
            paint_vector_road_segment(grid, seg[0][0], seg[0][1], seg[1][0], seg[1][1], half_w);
        }
    }
    for bridge in &features.bridges {
        rasterize_oriented_bridge(grid, bridge);
    }
}

/// Levels a flat, smoothly feathered ground pad centered at `(cx, cz)` so hilltop and
/// countryside Oil Derricks sit 100% flush with zero floating foundation corners.
pub(crate) fn level_flat_building_pad(
    grid: &mut TerrainGrid,
    cx: f32,
    cz: f32,
    flat_r: f32,
    outer_r: f32,
) {
    let pad_h = grid.sample_height(cx, cz);
    let min_x = (cx - outer_r - 1.0).floor().max(1.0) as u32;
    let max_x = (cx + outer_r + 1.0).ceil().min((grid.width - 2) as f32) as u32;
    let min_z = (cz - outer_r - 1.0).floor().max(1.0) as u32;
    let max_z = (cz + outer_r + 1.0).ceil().min((grid.height - 2) as f32) as u32;
    let span = (outer_r - flat_r).max(0.5);

    for iz in min_z..=max_z {
        let pz = iz as f32 + 0.5;
        for ix in min_x..=max_x {
            let px = ix as f32 + 0.5;
            let cell = grid.cell_at(ix, iz);
            if matches!(
                cell,
                TerrainCell::Water | TerrainCell::Cliff | TerrainCell::Bridge
            ) {
                continue;
            }
            let d = ((px - cx).powi(2) + (pz - cz).powi(2)).sqrt();
            if d <= flat_r {
                let idx = grid.index(ix, iz);
                grid.heights[idx] = pad_h;
            } else if d < outer_r {
                let t = ((d - flat_r) / span).clamp(0.0, 1.0);
                let s = t * t * (3.0 - 2.0 * t);
                let idx = grid.index(ix, iz);
                grid.heights[idx] = pad_h * (1.0 - s) + grid.heights[idx] * s;
            }
        }
    }
}

/// Finds a dry, flat site strictly clear of rivers (`river_sdf > fp_r + 2.5`), every vector
/// `RoadPolyline` (`dist > road.width*0.5 + fp_r + 1.2`), every `BridgeSpan`, and existing
/// civilian buildings. Returns `None` rather than ever placing a building on water or asphalt!
fn find_clear_civilian_site(
    grid: &TerrainGrid,
    features: &MapFeatures,
    existing: &[CivilianPlacement],
    kind: BuildingKind,
    rx: f32,
    rz: f32,
    max_r: i32,
) -> Option<(f32, f32)> {
    let (fx, fz) = kind.footprint();
    let hx = (fx as f32) * 0.5;
    let hz = (fz as f32) * 0.5;
    let fp_r = (hx * hx + hz * hz).sqrt();

    let ok = |x: f32, z: f32| -> bool {
        if !grid.can_place_building(kind, x, z) {
            return false;
        }
        // Strict river SDF clearance at center AND all 4 footprint corners
        if grid.sample_river_sdf(x, z) <= fp_r + 2.5 {
            return false;
        }
        for &(cx_off, cz_off) in &[(-hx, -hz), (hx, -hz), (-hx, hz), (hx, hz)] {
            if grid.sample_river_sdf(x + cx_off, z + cz_off) <= 2.0 {
                return false;
            }
        }
        // Strict vector road & bridge clearance
        if features.min_road_clearance(x, z) <= fp_r + 1.2 {
            return false;
        }
        if features.is_near_bridge(x, z, fp_r + 1.5) {
            return false;
        }
        // Reject any footprint tile touching Road, Bridge, Water, Cliff, or Forest
        let min_x = (x - hx - 0.5).floor() as i32;
        let max_x = (x + hx + 0.5).floor() as i32;
        let min_z = (z - hz - 0.5).floor() as i32;
        let max_z = (z + hz + 0.5).floor() as i32;
        for iz in min_z..=max_z {
            for ix in min_x..=max_x {
                if !grid.in_bounds(ix, iz) {
                    return false;
                }
                if grid.cell_at(ix as u32, iz as u32) != TerrainCell::Open {
                    return false;
                }
            }
        }
        // Clear of already-placed civilian buildings
        for other in existing {
            let (ofx, ofz) = other.kind.footprint();
            let or = (((ofx as f32) * 0.5).powi(2) + ((ofz as f32) * 0.5).powi(2)).sqrt();
            let min_d = fp_r + or + 1.6;
            if (x - other.x).powi(2) + (z - other.z).powi(2) < min_d * min_d {
                return false;
            }
        }
        true
    };

    if ok(rx, rz) {
        return Some((rx, rz));
    }
    let bx = rx.floor() as i32;
    let bz = rz.floor() as i32;
    for r in 1..=max_r {
        let mut best: Option<(f32, f32, f32)> = None;
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs() != r && dz.abs() != r {
                    continue;
                }
                let tx = (bx + dx) as f32 + 0.5;
                let tz = (bz + dz) as f32 + 0.5;
                if ok(tx, tz) {
                    let d_sq = (tx - rx).powi(2) + (tz - rz).powi(2);
                    if best.is_none_or(|b| d_sq < b.0) {
                        best = Some((d_sq, tx, tz));
                    }
                }
            }
        }
        if let Some((_, tx, tz)) = best {
            return Some((tx, tz));
        }
    }
    None
}

/// Paints a vector road segment onto land cells (`TerrainCell::Road`) without overwriting water/cliffs.
fn paint_vector_road_segment(
    grid: &mut TerrainGrid,
    x0: f32,
    z0: f32,
    x1: f32,
    z1: f32,
    half_width: f32,
) {
    let min_x = (x0.min(x1) - half_width - 1.0).floor().max(2.0) as u32;
    let max_x = (x0.max(x1) + half_width + 1.0)
        .ceil()
        .min((grid.width - 3) as f32) as u32;
    let min_z = (z0.min(z1) - half_width - 1.0).floor().max(2.0) as u32;
    let max_z = (z0.max(z1) + half_width + 1.0)
        .ceil()
        .min((grid.height - 3) as f32) as u32;

    let vx = x1 - x0;
    let vz = z1 - z0;
    let len_sq = (vx * vx + vz * vz).max(1e-4);

    for iz in min_z..=max_z {
        let pz = iz as f32 + 0.5;
        for ix in min_x..=max_x {
            let px = ix as f32 + 0.5;
            let t = (((px - x0) * vx + (pz - z0) * vz) / len_sq).clamp(0.0, 1.0);
            let cx = x0 + vx * t;
            let cz = z0 + vz * t;
            let dist_sq = (px - cx).powi(2) + (pz - cz).powi(2);
            if dist_sq <= half_width * half_width {
                let cur = grid.cell_at(ix, iz);
                let idx = grid.index(ix, iz);
                if cur != TerrainCell::Cliff
                    && cur != TerrainCell::Bridge
                    && cur != TerrainCell::Water
                    && grid.river_sdf[idx] >= 0.0
                {
                    let h = grid.height_at(ix, iz).max(0.6);
                    grid.set_cell(ix, iz, TerrainCell::Road, h);
                }
            }
        }
    }
}

/// Rasterizes an oriented [`BridgeSpan`] into `TerrainGrid` (`Bridge` cells over water/deck +
/// smooth abutment ramp elevation blending onto land approaches) for flow-field & height parity.
fn rasterize_oriented_bridge(grid: &mut TerrainGrid, bridge: &BridgeSpan) {
    let pad = bridge.width * 0.5 + bridge.ramp_len + 2.5;
    let min_x = (bridge.x0.min(bridge.x1) - pad).floor().max(2.0) as u32;
    let max_x = (bridge.x0.max(bridge.x1) + pad)
        .ceil()
        .min((grid.width - 3) as f32) as u32;
    let min_z = (bridge.z0.min(bridge.z1) - pad).floor().max(2.0) as u32;
    let max_z = (bridge.z0.max(bridge.z1) + pad)
        .ceil()
        .min((grid.height - 3) as f32) as u32;

    for iz in min_z..=max_z {
        let pz = iz as f32 + 0.5;
        for ix in min_x..=max_x {
            let px = ix as f32 + 0.5;
            let (along, lat, span_len) = bridge.local_coords(px, pz);
            let idx = grid.index(ix, iz);
            let cur = grid.cell_at(ix, iz);

            // Mark deck cells strictly inside the oriented bridge deck as `Bridge` so `FlowFieldCache`
            // never routes units outside `is_on_bridge_deck`'s exact trafficable bounds.
            if along >= -0.4 && along <= span_len + 0.4 && lat <= bridge.width * 0.5 - 0.15 {
                if cur == TerrainCell::Water || grid.river_sdf[idx] < 1.2 {
                    grid.set_cell(ix, iz, TerrainCell::Bridge, bridge.deck_height);
                } else if cur != TerrainCell::Cliff {
                    grid.set_cell(ix, iz, TerrainCell::Road, bridge.deck_height);
                }
            } else if let Some(blend) = bridge.elevation_blend(px, pz) {
                // Smoothly blend land ramp approaches up to `deck_height`
                if cur != TerrainCell::Water
                    && cur != TerrainCell::Cliff
                    && cur != TerrainCell::Bridge
                {
                    let base_h = grid.heights[idx];
                    let ramped = base_h * (1.0 - blend) + bridge.deck_height * blend;
                    grid.heights[idx] = ramped;
                    if lat <= bridge.width * 0.5 {
                        grid.cells[idx] = TerrainCell::Road as u8;
                    }
                }
            }
        }
    }
}
