//! Map terrain grid, building footprint occupancy, data-driven JSON map metadata,
//! and symmetric procedural map generation for 2-team up to 8-team (32-player) matches.

use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::map_features::{
    build_temperate_map_features, BankStyle, BridgeSpan, MapFeatures,
};
use crate::types::{BuildingKind, FowState, MapBiome, NavLayer, TerrainCell, UnitKind};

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
/// building can occupy tiles that were never checked. Mirrored by `footprintTileBounds` in
/// `web/src/bridge/placementRules.ts`.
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

    #[inline]
    pub fn cell_at_world(&self, x: f32, z: f32) -> TerrainCell {
        let ix = (x.floor() as i32).clamp(0, self.width as i32 - 1) as u32;
        let iz = (z.floor() as i32).clamp(0, self.height as i32 - 1) as u32;
        self.cell_at(ix, iz)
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
        let x0 = cx.floor() as u32;
        let z0 = cz.floor() as u32;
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
            .any(|b| b.contains_deck(x, z, 0.5, 0.0))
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
        let spawn_dry_r = if self.width.min(self.height) <= 208 {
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

        let x0 = cx.floor() as u32;
        let z0 = cz.floor() as u32;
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
        if self.is_on_bridge_deck(x, z) {
            return true;
        }
        if self.river_sdf.len() == self.cells.len() {
            if self.sample_river_sdf(x, z) < 0.35 {
                return false;
            }
            return match self.cell_at_world(x, z) {
                TerrainCell::Cliff => false,
                TerrainCell::Forest => unit_kind != UnitKind::Tank,
                _ => true,
            };
        }
        self.cell_at_world(x, z).is_passable(unit_kind)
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
        let ix = (x.floor() as i32).clamp(0, self.width as i32 - 1) as u32;
        let iz = (z.floor() as i32).clamp(0, self.height as i32 - 1) as u32;
        self.building_occ[self.index(ix, iz)] == 0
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
        let max_x = self.width as i32 - 1;
        let max_z = self.height as i32 - 1;
        let cx = (x.floor() as i32).clamp(0, max_x) as u32;
        let cz = (z.floor() as i32).clamp(0, max_z) as u32;
        if self.building_occ[self.index(cx, cz)] != 0 {
            return false;
        }
        if radius <= 0.01 {
            return true;
        }
        for &(ox, oz) in &FOOTPRINT_OFFSETS_8 {
            let px = x + ox * radius;
            let pz = z + oz * radius;
            let ix = (px.floor() as i32).clamp(0, max_x) as u32;
            let iz = (pz.floor() as i32).clamp(0, max_z) as u32;
            if self.building_occ[self.index(ix, iz)] != 0 {
                return false;
            }
        }
        true
    }

    /// Multi-point 8-perimeter footprint legality check (terrain + building occupancy).
    #[inline]
    pub fn is_footprint_passable(
        &self,
        x: f32,
        z: f32,
        radius: f32,
        layer: NavLayer,
    ) -> bool {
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

    /// Checks whether a building footprint centered at `(cx, cz)` is clear and buildable.
    pub fn can_place_building(&self, kind: BuildingKind, cx: f32, cz: f32) -> bool {
        let (fx, fz) = kind.footprint();
        let (min_x, max_x, min_z, max_z) = footprint_tile_bounds(cx, cz, fx, fz);
        if min_x < 3
            || max_x >= (self.width as i32 - 3)
            || min_z < 3
            || max_z >= (self.height as i32 - 3)
        {
            return false;
        }

        for iz in min_z..=max_z {
            for ix in min_x..=max_x {
                let ux = ix as u32;
                let uz = iz as u32;
                let cell = self.cell_at(ux, uz);
                if cell != TerrainCell::Open {
                    return false;
                }
                if self.river_sdf.len() == self.cells.len()
                    && self.river_sdf[self.index(ux, uz)] < 0.75
                {
                    return false;
                }
                if self.building_occ[self.index(ux, uz)] != 0 {
                    return false;
                }
            }
        }
        true
    }

    /// Checks whether a building footprint centered at `(cx, cz)` is buildable AND has no
    /// `TerrainCell::Forest` tile within [`BUILDING_FOREST_CLEARANCE_TILES`] (`4`) tiles
    /// (Chebyshev) of any footprint cell.
    pub fn can_place_building_with_forest_clearance_at(
        &self,
        kind: BuildingKind,
        cx: f32,
        cz: f32,
    ) -> bool {
        if !self.can_place_building(kind, cx, cz) {
            return false;
        }
        let (fp_x, fp_z) = kind.footprint();
        let (min_x, max_x, min_z, max_z) = footprint_tile_bounds(cx, cz, fp_x, fp_z);

        let scan_min_x = (min_x - BUILDING_FOREST_CLEARANCE_TILES).max(0);
        let scan_max_x = (max_x + BUILDING_FOREST_CLEARANCE_TILES).min(self.width as i32 - 1);
        let scan_min_z = (min_z - BUILDING_FOREST_CLEARANCE_TILES).max(0);
        let scan_max_z = (max_z + BUILDING_FOREST_CLEARANCE_TILES).min(self.height as i32 - 1);

        for iz in scan_min_z..=scan_max_z {
            for ix in scan_min_x..=scan_max_x {
                if self.cell_at(ix as u32, iz as u32) == TerrainCell::Forest {
                    return false;
                }
            }
        }
        true
    }

    /// Integer-grid convenience wrapper for [`Self::can_place_building_with_forest_clearance_at`].
    #[inline]
    pub fn can_place_building_with_forest_clearance(
        &self,
        gx: i32,
        gz: i32,
        kind: BuildingKind,
    ) -> bool {
        self.can_place_building_with_forest_clearance_at(kind, gx as f32, gz as f32)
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

    /// Encodes binary terrain layers (`heights` LE f32 + `cells` u8) for map storage.
    pub fn encode_binary_layers(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.heights.len() * 4 + self.cells.len() + 8);
        out.extend_from_slice(&self.width.to_le_bytes());
        out.extend_from_slice(&self.height.to_le_bytes());
        for &h in &self.heights {
            out.extend_from_slice(&h.to_le_bytes());
        }
        out.extend_from_slice(&self.cells);
        out
    }

    /// Decodes binary terrain layers produced by [`Self::encode_binary_layers`].
    pub fn decode_binary_layers(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 8 {
            return None;
        }
        let width = u32::from_le_bytes(bytes[0..4].try_into().ok()?);
        let height = u32::from_le_bytes(bytes[4..8].try_into().ok()?);
        let cells_n = (width as usize).checked_mul(height as usize)?;
        let expected = 8 + cells_n * 4 + cells_n;
        if bytes.len() != expected {
            return None;
        }
        let mut heights = Vec::with_capacity(cells_n);
        let mut off = 8;
        for _ in 0..cells_n {
            heights.push(f32::from_le_bytes(bytes[off..off + 4].try_into().ok()?));
            off += 4;
        }
        let cells = bytes[off..off + cells_n].to_vec();
        Some(Self {
            width,
            height,
            heights,
            cells,
            river_sdf: vec![32.0; cells_n],
            bridges: Vec::new(),
            fow: vec![FowState::Unexplored as u8; cells_n],
            building_occ: vec![0; cells_n],
            obstacle_version: 1,
        })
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
    let wf = width as f32;
    let hf = height as f32;
    let cx = wf * 0.5;
    let cz = hf * 0.5;
    let phase = ((seed % 1024) as f32) * 0.017;

    let scale_down = ((width.min(height) as f32) / 256.0).min(1.0);
    let spawn_r_2t = (26.0 * scale_down).max(20.0);
    let spawn_r_4t = (24.0 * scale_down).max(18.0);
    let spawn_cliff_keepout = 34.0 * scale_down;
    let spawn_dry_r = if width.min(height) <= 208 { 21.0 } else { 28.0 };
    let spawn_forest_keepout = 26.0 * scale_down;
    let spawn_civ_keepout = 24.0 * scale_down;

    // Determine symmetric spawn regions per team
    let spawn_regions: Vec<SpawnRegion> = if teams == 2 {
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
    };

    // Build cohesive Temperate Countryside & River Town vector/SDF map features
    let (features, raw_civs) = build_temperate_map_features(seed, width, height, teams, biome);
    grid.bridges = features.bridges.clone();

    // Pass 1: Gentle rolling meadows, flattened spawn plateaus & urban plazas,
    //         sculpted cliff plateaus with access ramps, and smooth continuous river SDF!
    for iz in 0..height {
        let z = iz as f32 + 0.5;
        for ix in 0..width {
            let x = ix as f32 + 0.5;
            let idx = grid.index(ix, iz);

            // Soft undulating pastoral meadows
            let hill = 0.88
                + 0.42 * (x * 0.036 + phase).sin() * (z * 0.034 - phase).cos()
                + 0.22 * ((x + z) * 0.022).cos()
                + 0.14 * ((x - z) * 0.048).sin();
            let mut elev = hill.max(0.55);

            // Flatten each team's starting plateau cleanly
            let mut min_spawn_dist = f32::MAX;
            for sr in &spawn_regions {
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
            let (raw_sdf, bank_style) = features.sample_river_sdf(x, z);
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
                let near_spawn = spawn_regions
                    .iter()
                    .any(|sr| ((px - sr.center_x).powi(2) + (pz - sr.center_z).powi(2)).sqrt() < spawn_forest_keepout);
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
    for road in &features.roads {
        let half_w = road.width * 0.5;
        for seg in road.points.windows(2) {
            paint_vector_road_segment(&mut grid, seg[0][0], seg[0][1], seg[1][0], seg[1][1], half_w);
        }
    }
    for bridge in &features.bridges {
        rasterize_oriented_bridge(&mut grid, bridge);
    }

    // Pass 4: Neutral Oil Derricks & Civilian town placements strictly validated clear of rivers,
    // roads, bridges & each other! Level a flat concrete-ready pad under every Oil Derrick so
    // hilltop & countryside pads sit 100% flush with zero floating corners.
    let mut civilian_buildings: Vec<CivilianPlacement> = Vec::new();
    for &(kind, rx, rz) in &raw_civs {
        let search_r = if kind.is_oil_derrick() { 22 } else { 14 };
        if let Some((px, pz)) =
            find_clear_civilian_site(&grid, &features, &civilian_buildings, kind, rx, rz, search_r)
        {
            let near_spawn = spawn_regions
                .iter()
                .any(|sr| ((px - sr.center_x).powi(2) + (pz - sr.center_z).powi(2)).sqrt() < spawn_civ_keepout);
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
    };

    (grid, meta, features)
}

/// Levels a flat, smoothly feathered ground pad centered at `(cx, cz)` so hilltop and
/// countryside Oil Derricks sit 100% flush with zero floating foundation corners.
fn level_flat_building_pad(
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
            if matches!(cell, TerrainCell::Water | TerrainCell::Cliff | TerrainCell::Bridge) {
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
                if cur != TerrainCell::Water && cur != TerrainCell::Cliff && cur != TerrainCell::Bridge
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

pub fn paint_road_segment(
    grid: &mut TerrainGrid,
    x0: f32,
    z0: f32,
    x1: f32,
    z1: f32,
    half_width: f32,
) {
    let dx = x1 - x0;
    let dz = z1 - z0;
    let len = (dx * dx + dz * dz).sqrt().max(1.0);
    let steps = (len * 2.0).ceil() as u32;
    let bridge_half_width = half_width + 1.0;
    let r_ceil = bridge_half_width.ceil() as i32;

    for s in 0..=steps {
        let t = (s as f32) / (steps as f32);
        let cx = x0 + dx * t;
        let cz = z0 + dz * t;
        let bix = cx.floor() as i32;
        let biz = cz.floor() as i32;

        for oz in -r_ceil..=r_ceil {
            for ox in -r_ceil..=r_ceil {
                let ix = bix + ox;
                let iz = biz + oz;
                if !grid.in_bounds(ix, iz) {
                    continue;
                }
                let px = ix as f32 + 0.5;
                let pz = iz as f32 + 0.5;
                let dist = ((px - cx).powi(2) + (pz - cz).powi(2)).sqrt();
                let ux = ix as u32;
                let uz = iz as u32;
                let cur = grid.cell_at(ux, uz);
                if (cur == TerrainCell::Water || cur == TerrainCell::Bridge)
                    && dist <= bridge_half_width
                {
                    grid.set_cell(ux, uz, TerrainCell::Bridge, BRIDGE_DECK_HEIGHT);
                } else if dist <= half_width && cur != TerrainCell::Cliff {
                    let h = grid.height_at(ux, uz).max(0.5);
                    grid.set_cell(ux, uz, TerrainCell::Road, h);
                }
            }
        }
    }
}

/// Smoothly ramps non-water land/road cells adjacent to bridges up toward [`BRIDGE_DECK_HEIGHT`]
/// so Infantry, Engineers, and Tanks transition cleanly onto elevated bridge decks without dipping
/// underneath or snapping vertically at bridge ends.
pub fn smooth_bridge_approaches(grid: &mut TerrainGrid) {
    let w = grid.width as i32;
    let h = grid.height as i32;
    let cells = grid.cells.clone();
    let heights = grid.heights.clone();

    for iz in 0..h {
        for ix in 0..w {
            let idx = (iz as usize) * (grid.width as usize) + (ix as usize);
            let cur = TerrainCell::from_u8(cells[idx]);
            if matches!(cur, TerrainCell::Water | TerrainCell::Bridge | TerrainCell::Cliff) {
                continue;
            }
            let mut min_d_sq = i32::MAX;
            for dz in -3..=3 {
                let nz = iz + dz;
                if nz < 0 || nz >= h {
                    continue;
                }
                for dx in -3..=3 {
                    let nx = ix + dx;
                    if nx < 0 || nx >= w {
                        continue;
                    }
                    let nidx = (nz as usize) * (grid.width as usize) + (nx as usize);
                    if cells[nidx] == TerrainCell::Bridge as u8 {
                        let d_sq = dx * dx + dz * dz;
                        if d_sq < min_d_sq {
                            min_d_sq = d_sq;
                        }
                    }
                }
            }
            if min_d_sq <= 9 {
                let d = (min_d_sq as f32).sqrt();
                let t = (1.0 - (d - 0.8) / 2.6).clamp(0.0, 1.0);
                let base_h = heights[idx];
                let ramped = base_h * (1.0 - t) + BRIDGE_DECK_HEIGHT * t;
                grid.heights[idx] = base_h.max(ramped);
            }
        }
    }
}
