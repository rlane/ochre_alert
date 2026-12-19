//! Map terrain grid, building footprint occupancy, data-driven JSON map metadata,
//! and symmetric procedural map generation for 2-team up to 8-team (32-player) matches.

use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::types::{BuildingKind, FowState, MapBiome, NavLayer, TerrainCell, UnitKind};

/// Authoritative bridge deck elevation (tiles) shared verbatim between simulation `pos_y` and `terrainMesh.ts`.
pub const BRIDGE_DECK_HEIGHT: f32 = 1.0;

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

/// Contiguous row-major (`z * width + x`) terrain, occupancy, and visibility layers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerrainGrid {
    pub width: u32,
    pub height: u32,
    /// World Y elevation per tile (`0.0` = water level, `< 0.0` = riverbed, `> 0.0` = land/hills).
    pub heights: Vec<f32>,
    /// `TerrainCell as u8` per tile.
    pub cells: Vec<u8>,
    /// `FowState as u8` per tile for the local viewer's team (derived from `FowSystem`).
    #[serde(skip)]
    pub fow: Vec<u8>,
    /// Active building entity ID occupying each tile (derived from `BuildingStore`).
    #[serde(skip)]
    pub building_occ: Vec<u32>,
    /// Incremented whenever building occupancy changes (invalidates cached flow fields).
    pub obstacle_version: u32,
}

impl TerrainGrid {
    pub fn new(width: u32, height: u32) -> Self {
        let len = (width as usize) * (height as usize);
        Self {
            width,
            height,
            heights: vec![0.5; len],
            cells: vec![TerrainCell::Open as u8; len],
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

    /// Bilinearly interpolated terrain elevation at world coordinates `(x, z)`.
    /// Returns a strictly flat [`BRIDGE_DECK_HEIGHT`] across every point inside a `Bridge` tile
    /// `[x0, x0 + 1) × [z0, z0 + 1)` so water-bordering bridge edges never drag unit `pos_y` down.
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
        hx0 + (hx1 - hx0) * fz
    }

    /// Checks terrain passability (ignoring building occupancy, e.g. for movement steering).
    #[inline]
    pub fn is_terrain_passable(&self, unit_kind: UnitKind, x: f32, z: f32) -> bool {
        if x < 1.5 || z < 1.5 || x > (self.width as f32 - 1.5) || z > (self.height as f32 - 1.5) {
            return false;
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
        let half_x = (fx as i32) / 2;
        let half_z = (fz as i32) / 2;
        let bx = cx.floor() as i32;
        let bz = cz.floor() as i32;

        for dz in -half_z..=(fx as i32 - half_x - 1).max(half_z) {
            let iz = bz + dz;
            if iz < 3 || iz >= (self.height as i32 - 3) {
                return false;
            }
            for dx in -half_x..=(fx as i32 - half_x - 1).max(half_x) {
                let ix = bx + dx;
                if ix < 3 || ix >= (self.width as i32 - 3) {
                    return false;
                }
                let ux = ix as u32;
                let uz = iz as u32;
                let cell = self.cell_at(ux, uz);
                if !matches!(cell, TerrainCell::Open | TerrainCell::Road) {
                    return false;
                }
                if self.building_occ[self.index(ux, uz)] != 0 {
                    return false;
                }
            }
        }
        true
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
        let hx = (fp_x as f32) * 0.5;
        let hz = (fp_z as f32) * 0.5;
        let min_x = (cx - hx + 0.01).floor() as i32;
        let max_x = (cx + hx - 0.01).floor() as i32;
        let min_z = (cz - hz + 0.01).floor() as i32;
        let max_z = (cz + hz - 0.01).floor() as i32;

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
    let teams = team_count.clamp(2, 8);
    let mut grid = TerrainGrid::new(width, height);
    let wf = width as f32;
    let hf = height as f32;
    let cx = wf * 0.5;
    let cz = hf * 0.5;
    let phase = ((seed % 1024) as f32) * 0.017;

    // Determine symmetric spawn regions per team
    let spawn_regions: Vec<SpawnRegion> = if teams == 2 {
        vec![
            SpawnRegion {
                team_id: 0,
                center_x: wf * 0.175,
                center_z: hf * 0.825,
                radius: 26.0,
            },
            SpawnRegion {
                team_id: 1,
                center_x: wf * 0.825,
                center_z: hf * 0.175,
                radius: 26.0,
            },
        ]
    } else if teams == 4 {
        vec![
            SpawnRegion {
                team_id: 0,
                center_x: wf * 0.18,
                center_z: hf * 0.82,
                radius: 24.0,
            },
            SpawnRegion {
                team_id: 1,
                center_x: wf * 0.82,
                center_z: hf * 0.18,
                radius: 24.0,
            },
            SpawnRegion {
                team_id: 2,
                center_x: wf * 0.18,
                center_z: hf * 0.18,
                radius: 24.0,
            },
            SpawnRegion {
                team_id: 3,
                center_x: wf * 0.82,
                center_z: hf * 0.82,
                radius: 24.0,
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
                    radius: 20.0,
                }
            })
            .collect()
    };

    // Pass 1: Hills, flattened spawn plateaus, central town plateau, cliffs, and river(s)
    for iz in 0..height {
        let z = iz as f32 + 0.5;
        for ix in 0..width {
            let x = ix as f32 + 0.5;

            let hill = 0.85
                + 0.65 * (x * 0.042 + phase).sin() * (z * 0.038 - phase).cos()
                + 0.35 * ((x + z) * 0.025).cos()
                + 0.25 * ((x - z) * 0.055).sin();

            let mut elev = hill.max(0.45);

            // Flatten each team's spawn plateau
            for sr in &spawn_regions {
                let d = ((x - sr.center_x).powi(2) + (z - sr.center_z).powi(2)).sqrt();
                let plateau_r = sr.radius + 12.0;
                if d < plateau_r {
                    let t = (d / plateau_r).clamp(0.0, 1.0);
                    elev = 1.15 * (1.0 - t) + elev * t;
                }
            }

            // Flatten central contested town
            let d_town = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt();
            if d_town < 28.0 {
                let t = (d_town / 28.0).clamp(0.0, 1.0);
                elev = 1.0 * (1.0 - t) + elev * t;
            }

            let mut cell = TerrainCell::Open;

            // Flank ridges / cliffs (keep clear of spawn plateaus)
            let min_spawn_dist = spawn_regions
                .iter()
                .map(|sr| ((x - sr.center_x).powi(2) + (z - sr.center_z).powi(2)).sqrt())
                .fold(f32::MAX, f32::min);

            if min_spawn_dist > 34.0 && d_town > 36.0 {
                let ridge_n = ((x - cx * 0.92).powi(2) / 340.0 + (z - 34.0).powi(2) / 140.0).sqrt();
                let ridge_s =
                    ((x - cx * 1.08).powi(2) / 340.0 + (z - (hf - 34.0)).powi(2) / 140.0).sqrt();
                let ridge_w = ((x - 30.0).powi(2) / 140.0 + (z - cz * 0.95).powi(2) / 340.0).sqrt();
                let ridge_e =
                    ((x - (wf - 30.0)).powi(2) / 140.0 + (z - cz * 1.05).powi(2) / 340.0).sqrt();
                let min_ridge = ridge_n.min(ridge_s).min(ridge_w).min(ridge_e);
                if min_ridge < 1.15 {
                    elev += (1.15 - min_ridge) * 3.8;
                    if min_ridge < 0.78 {
                        cell = TerrainCell::Cliff;
                    }
                }
            }

            // River geometry: diagonal NW-SE for 2 teams, cross-river for 4+ teams
            let s = (x + z) * 0.5;
            let meander = 10.0 * (s * 0.048 + phase * 0.5).sin() + 4.0 * (s * 0.11).cos();
            let dist_diag = ((x - z) - meander).abs() * 0.707_106_77;
            let river_half = 5.0 + 1.2 * (s * 0.035).cos();

            let dist_river = if teams == 2 {
                dist_diag
            } else {
                // Cross river along x ≈ cx and z ≈ cz (leaving center town island dry!)
                let m_v = 7.0 * (z * 0.05 + phase).sin();
                let m_h = 7.0 * (x * 0.05 - phase).sin();
                let d_v = (x - cx - m_v).abs();
                let d_h = (z - cz - m_h).abs();
                if d_town < 22.0 {
                    99.0
                } else {
                    d_v.min(d_h)
                }
            };

            if dist_river < river_half && min_spawn_dist > 28.0 {
                let depth = 1.0 - (dist_river / river_half);
                elev = -0.35 - 1.15 * depth;
                cell = TerrainCell::Water;
            } else if dist_river < river_half + 3.5 && min_spawn_dist > 28.0 {
                let bank = (dist_river - river_half) / 3.5;
                elev = elev * bank + 0.25 * (1.0 - bank);
            }

            grid.set_cell(ix, iz, cell, elev);
        }
    }

    // Pass 2: Symmetric forest patches for Infantry stealth ambushes
    let forest_patches: &[(f32, f32, f32)] = &[
        (82.0, 134.0, 13.0),
        (174.0, 122.0, 13.0),
        (122.0, 174.0, 13.0),
        (134.0, 82.0, 13.0),
        (68.0, 178.0, 10.0),
        (188.0, 78.0, 10.0),
        (92.0, 96.0, 10.0),
        (164.0, 160.0, 10.0),
        (76.0, 62.0, 9.0),
        (180.0, 194.0, 9.0),
    ];

    for &(fx, fz, radius) in forest_patches {
        let min_x = ((fx - radius).floor() as i32).max(2) as u32;
        let max_x = ((fx + radius).ceil() as i32).min(width as i32 - 3) as u32;
        let min_z = ((fz - radius).floor() as i32).max(2) as u32;
        let max_z = ((fz + radius).ceil() as i32).min(height as i32 - 3) as u32;

        for iz in min_z..=max_z {
            for ix in min_x..=max_x {
                let px = ix as f32 + 0.5;
                let pz = iz as f32 + 0.5;
                // Keep spawn plateaus clear of trees
                let near_spawn = spawn_regions
                    .iter()
                    .any(|sr| ((px - sr.center_x).powi(2) + (pz - sr.center_z).powi(2)).sqrt() < 26.0);
                if near_spawn {
                    continue;
                }
                let dx = px - fx;
                let dz = pz - fz;
                let angle = dz.atan2(dx);
                let organic = 1.0 + 0.18 * (angle * 3.0).sin() + 0.12 * (angle * 5.0).cos();
                if (dx * dx + dz * dz).sqrt() <= radius * organic
                    && grid.cell_at(ix, iz) == TerrainCell::Open
                {
                    let h = grid.height_at(ix, iz);
                    grid.set_cell(ix, iz, TerrainCell::Forest, h);
                }
            }
        }
    }

    // Pass 3: Roads & wide bridges connecting all spawn zones to central town and adjacent flanks
    for sr in &spawn_regions {
        paint_road_segment(&mut grid, sr.center_x, sr.center_z, cx, cz, 3.0);
    }
    if teams == 2 {
        paint_road_segment(&mut grid, 44.0, 212.0, 58.0, 88.0, 2.4);
        paint_road_segment(&mut grid, 58.0, 88.0, 88.0, 58.0, 2.8);
        paint_road_segment(&mut grid, 88.0, 58.0, 212.0, 44.0, 2.4);

        paint_road_segment(&mut grid, 44.0, 212.0, 168.0, 198.0, 2.4);
        paint_road_segment(&mut grid, 168.0, 198.0, 198.0, 168.0, 2.8);
        paint_road_segment(&mut grid, 198.0, 168.0, 212.0, 44.0, 2.4);
    } else {
        for i in 0..spawn_regions.len() {
            let a = &spawn_regions[i];
            let b = &spawn_regions[(i + 1) % spawn_regions.len()];
            paint_road_segment(&mut grid, a.center_x, a.center_z, b.center_x, b.center_z, 2.6);
        }
    }
    smooth_bridge_approaches(&mut grid);

    // Pass 4: Civilian town placements around central crossroads & bridgeheads
    let raw_civs: &[(BuildingKind, f32, f32)] = &[
        (BuildingKind::CivilianLarge, 114.0, 134.0),
        (BuildingKind::CivilianSmall, 108.0, 126.0),
        (BuildingKind::CivilianSmall, 118.0, 142.0),
        (BuildingKind::CivilianSmall, 108.0, 144.0),
        (BuildingKind::CivilianLarge, 142.0, 122.0),
        (BuildingKind::CivilianSmall, 148.0, 130.0),
        (BuildingKind::CivilianSmall, 138.0, 114.0),
        (BuildingKind::CivilianSmall, 148.0, 112.0),
        (BuildingKind::CivilianSmall, 66.0, 86.0),
        (BuildingKind::CivilianSmall, 86.0, 66.0),
        (BuildingKind::CivilianSmall, 190.0, 170.0),
        (BuildingKind::CivilianSmall, 170.0, 190.0),
    ];

    let mut civilian_buildings = Vec::new();
    for &(kind, rx, rz) in raw_civs {
        let (px, pz) = grid.find_nearest_passable(UnitKind::Tank, rx, rz, 10);
        let near_spawn = spawn_regions
            .iter()
            .any(|sr| ((px - sr.center_x).powi(2) + (pz - sr.center_z).powi(2)).sqrt() < 24.0);
        if !near_spawn {
            civilian_buildings.push(CivilianPlacement { kind, x: px, z: pz });
        }
    }

    let meta = MapMetadata {
        schema_version: 1,
        name: format!("Ochre Valley ({}T-{})", teams, seed),
        seed,
        width,
        height,
        biome,
        team_count: teams,
        spawn_regions,
        civilian_buildings,
    };

    (grid, meta)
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
