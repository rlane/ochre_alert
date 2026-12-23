//! Vector & Signed-Distance-Field (SDF) map feature representation for Ochre Alert.
//!
//! Provides exact screen-angle (`0°`, `±45°`, `90°`) geometry for our fixed orthographic
//! isometric camera (`isoOffsetDir = normalize(1, sqrt(2) * 0.82, 1)`), smooth river SDF
//! evaluation and oriented-box bridge deck/ramp math. The maps themselves are in [`river_town`]
//! (2 teams) and [`moated_island`] (more teams).

mod builder;
mod moated_island;
mod river_town;

use std::f32::consts::PI;

use serde::{Deserialize, Serialize};

use crate::types::{BuildingKind, MapBiome};

/// Authoritative bridge deck elevation (tiles) shared verbatim between simulation & renderer.
pub const BRIDGE_DECK_HEIGHT: f32 = 1.0;

/// Camera pitch sine for `isoOffsetDir = normalize(1, sqrt(2) * 0.82, 1)`.
pub const ISO_SIN_PITCH: f32 = 0.634_079_6;

/// Exact world-space XZ unit vector for Screen `0°` (Horizontal Left → Right).
pub const SCREEN_0_DEG: [f32; 2] = [0.707_106_77, -0.707_106_77];

/// Exact world-space XZ unit vector for Screen `90°` (Vertical Bottom → Top).
pub const SCREEN_90_DEG: [f32; 2] = [-0.707_106_77, -0.707_106_77];

/// Exact world-space XZ unit vector for Screen `+45°` (Bottom-Left → Top-Right on screen).
pub const SCREEN_POS_45_DEG: [f32; 2] = [-0.218_518_8, -0.975_832_7];

/// Exact world-space XZ unit vector for Screen `-45°` (Top-Left → Bottom-Right on screen).
pub const SCREEN_NEG_45_DEG: [f32; 2] = [0.975_832_7, 0.218_518_8];

/// Converts screen-aligned ground coordinates `(u, v)` centered at `(cx, cz)` to world `(x, z)`.
/// `u` runs along `SCREEN_0_DEG` (screen right), `v` runs along `SCREEN_90_DEG` (screen up).
#[inline]
pub fn uv_to_world(cx: f32, cz: f32, u: f32, v: f32) -> [f32; 2] {
    [
        cx + u * SCREEN_0_DEG[0] + v * SCREEN_90_DEG[0],
        cz + u * SCREEN_0_DEG[1] + v * SCREEN_90_DEG[1],
    ]
}

/// Converts world `(x, z)` relative to `(cx, cz)` into screen-aligned `(u, v)`.
#[inline]
pub fn world_to_uv(cx: f32, cz: f32, x: f32, z: f32) -> [f32; 2] {
    let dx = x - cx;
    let dz = z - cz;
    [
        dx * SCREEN_0_DEG[0] + dz * SCREEN_0_DEG[1],
        dx * SCREEN_90_DEG[0] + dz * SCREEN_90_DEG[1],
    ]
}

/// The map sizes that layouts are designed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MapTier {
    /// 192×192
    Small,
    /// 256×256
    Medium,
    /// 320×320
    Large,
    /// 384×384
    Huge,
}

impl MapTier {
    pub const fn from_dims(width: u32, height: u32) -> Self {
        let dim = if width < height { width } else { height };
        if dim <= 208 {
            Self::Small
        } else if dim <= 288 {
            Self::Medium
        } else if dim <= 352 {
            Self::Large
        } else {
            Self::Huge
        }
    }

    /// Picks the value for this tier from `[small, medium, large, huge]`.
    fn pick<T: Copy>(self, by_tier: [T; 4]) -> T {
        by_tier[self as usize]
    }
}

/// Visual biome preset for procedural terrain splatting and foliage palettes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BiomeKind {
    #[default]
    Temperate,
    Desert,
    Snow,
}

impl From<MapBiome> for BiomeKind {
    fn from(b: MapBiome) -> Self {
        match b {
            MapBiome::TemperateTown | MapBiome::UrbanRiver => Self::Temperate,
            MapBiome::DesertIndustrial => Self::Desert,
            MapBiome::SnowyAlpine => Self::Snow,
        }
    }
}

/// Riverbank architectural treatment along a river segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BankStyle {
    NaturalBank,
    UrbanSeawall,
}

/// Control point along a smooth curved river spline.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RiverPoint {
    pub x: f32,
    pub z: f32,
    pub half_width: f32,
    pub bank_style: BankStyle,
}

/// Multi-point smooth river spline with variable width and bank treatment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiverSpline {
    pub points: Vec<RiverPoint>,
}

impl RiverSpline {
    /// Returns `(signed_distance, bank_style)` at world `(x, z)`:
    /// `< 0.0` inside river water, `0.0` on shoreline, `> 0.0` on land.
    pub fn signed_distance(&self, x: f32, z: f32) -> (f32, BankStyle) {
        if self.points.len() < 2 {
            return (1e4, BankStyle::NaturalBank);
        }
        let mut best_sdf = f32::MAX;
        let mut best_style = BankStyle::NaturalBank;

        for seg in self.points.windows(2) {
            let a = seg[0];
            let b = seg[1];
            let vx = b.x - a.x;
            let vz = b.z - a.z;
            let len_sq = vx * vx + vz * vz;
            let t = if len_sq > 1e-6 {
                (((x - a.x) * vx + (z - a.z) * vz) / len_sq).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let px = a.x + vx * t;
            let pz = a.z + vz * t;
            let hw = a.half_width + (b.half_width - a.half_width) * t;
            let dist = ((x - px).powi(2) + (z - pz).powi(2)).sqrt();
            let sdf = dist - hw;
            if sdf < best_sdf {
                best_sdf = sdf;
                best_style = if t < 0.5 { a.bank_style } else { b.bank_style };
            }
        }
        (best_sdf, best_style)
    }
}

/// Visual & gameplay classification for vector road ribbons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoadKind {
    Highway,
    UrbanStreet,
    DirtTrack,
    /// Paved village lane: joins junctions like an urban street, but has no lane markings.
    BrickStreet,
}

/// Painted urban crosswalk marker placed near town intersections and bridgeheads.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CrosswalkMarker {
    pub x: f32,
    pub z: f32,
    pub angle_rad: f32,
    pub width: f32,
}

/// Oriented vector road polyline (`points: [[x, z], ...]`) with width and crosswalk markers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoadPolyline {
    pub kind: RoadKind,
    pub width: f32,
    pub points: Vec<[f32; 2]>,
    pub crosswalks: Vec<CrosswalkMarker>,
}

/// 3D bridge architectural style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BridgeStyle {
    StoneArch,
    ConcreteGirder,
}

/// Oriented 3D bridge rectangle `(x0, z0) -> (x1, z1)` with flat deck & smooth end ramps.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BridgeSpan {
    pub x0: f32,
    pub z0: f32,
    pub x1: f32,
    pub z1: f32,
    /// Trafficable deck width in tiles.
    pub width: f32,
    /// Flat deck elevation (`BRIDGE_DECK_HEIGHT`).
    pub deck_height: f32,
    /// Smooth ramp transition length beyond each abutment (tiles).
    pub ramp_len: f32,
    pub style: BridgeStyle,
    /// Canonical screen angle tag (`0`, `45`, `-45`, `90`, or custom).
    pub screen_angle_deg: i16,
}

impl BridgeSpan {
    /// Constructs a bridge centered at `(cx, cz)` along unit direction `dir` with total span `length`.
    #[allow(clippy::too_many_arguments)]
    pub fn from_center(
        cx: f32,
        cz: f32,
        dir: [f32; 2],
        length: f32,
        width: f32,
        ramp_len: f32,
        style: BridgeStyle,
        screen_angle_deg: i16,
    ) -> Self {
        let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt().max(1e-5);
        let dx = dir[0] / len;
        let dz = dir[1] / len;
        let half = length * 0.5;
        Self {
            x0: cx - dx * half,
            z0: cz - dz * half,
            x1: cx + dx * half,
            z1: cz + dz * half,
            width,
            deck_height: BRIDGE_DECK_HEIGHT,
            ramp_len,
            style,
            screen_angle_deg,
        }
    }

    /// Whether `(x, z)` is so far away that it is neither on the deck, up to half a tile past its
    /// ends, nor on the ramps. Much cheaper than finding out where on the bridge it is.
    #[inline]
    pub fn is_far_from(&self, x: f32, z: f32) -> bool {
        // At least the distance from the middle to the farthest corner, with a tile to spare.
        let half_span = ((self.x1 - self.x0).abs() + (self.z1 - self.z0).abs()) * 0.5;
        let reach = half_span + self.ramp_len + self.width * 0.5 + 2.0;
        (x - (self.x0 + self.x1) * 0.5).abs() > reach
            || (z - (self.z0 + self.z1) * 0.5).abs() > reach
    }

    /// Projects `(x, z)` into local bridge frame `(along, lateral_abs, span_len)`.
    #[inline]
    pub fn local_coords(&self, x: f32, z: f32) -> (f32, f32, f32) {
        let vx = self.x1 - self.x0;
        let vz = self.z1 - self.z0;
        let span_len = (vx * vx + vz * vz).sqrt().max(1e-4);
        let ux = vx / span_len;
        let uz = vz / span_len;
        let rx = x - self.x0;
        let rz = z - self.z0;
        let along = rx * ux + rz * uz;
        let lat = (rx * (-uz) + rz * ux).abs();
        (along, lat, span_len)
    }

    /// True when `(x, z)` lies on the flat trafficable bridge deck (with optional `extra_margin`).
    #[inline]
    pub fn contains_deck(&self, x: f32, z: f32, extra_along: f32, extra_lat: f32) -> bool {
        let (along, lat, span_len) = self.local_coords(x, z);
        along >= -extra_along
            && along <= span_len + extra_along
            && lat <= self.width * 0.5 + extra_lat
    }

    /// Returns smooth ramp blend factor `Some(t)` in `[0.0, 1.0]` when `(x, z)` is on the deck
    /// (`t == 1.0`) or within its abutment ramps (`0.0 < t < 1.0`), or `None` outside.
    #[inline]
    pub fn elevation_blend(&self, x: f32, z: f32) -> Option<f32> {
        let (along, lat, span_len) = self.local_coords(x, z);
        let half_w = self.width * 0.5;
        if lat > half_w + 0.6 {
            return None;
        }
        let lat_fade = if lat <= half_w {
            1.0
        } else {
            1.0 - ((lat - half_w) / 0.6).clamp(0.0, 1.0)
        };
        if along >= 0.0 && along <= span_len {
            Some(lat_fade)
        } else if along < 0.0 && along >= -self.ramp_len {
            let t = 1.0 - (-along / self.ramp_len.max(0.1)).clamp(0.0, 1.0);
            let smooth = t * t * (3.0 - 2.0 * t);
            Some(smooth * lat_fade)
        } else if along > span_len && along <= span_len + self.ramp_len {
            let t = 1.0 - ((along - span_len) / self.ramp_len.max(0.1)).clamp(0.0, 1.0);
            let smooth = t * t * (3.0 - 2.0 * t);
            Some(smooth * lat_fade)
        } else {
            None
        }
    }
}

/// Oriented urban concrete plaza / sidewalk apron framing civilian towns.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct UrbanPlaza {
    pub x: f32,
    pub z: f32,
    pub half_x: f32,
    pub half_z: f32,
    pub angle_rad: f32,
}

impl UrbanPlaza {
    /// True when `(x, z)` lies inside this oriented plaza rectangle (plus `margin`).
    #[inline]
    pub fn contains(&self, x: f32, z: f32, margin: f32) -> bool {
        let dx = x - self.x;
        let dz = z - self.z;
        let c = libm::cosf(self.angle_rad);
        let s = libm::sinf(self.angle_rad);
        let lx = (dx * c + dz * s).abs();
        let lz = (-dx * s + dz * c).abs();
        lx <= self.half_x + margin && lz <= self.half_z + margin
    }
}

/// Round brick-paved village square. Purely visual: its tiles are open ground.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RoundSquare {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
}

/// Sculpted high-ground cliff plateau / rocky escarpment with optional sloped access ramp.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CliffRidge {
    pub x: f32,
    pub z: f32,
    pub rx: f32,
    pub rz: f32,
    pub angle_rad: f32,
    pub top_height: f32,
    pub ramp_angle_rad: Option<f32>,
}

impl CliffRidge {
    /// Evaluates normalized ellipse radius `r_norm` and angle around ridge center,
    /// returning `(elevation_add, is_impassable_cliff)`.
    #[inline]
    pub fn evaluate(&self, x: f32, z: f32) -> (f32, bool) {
        let dx = x - self.x;
        let dz = z - self.z;
        let c = libm::cosf(self.angle_rad);
        let s = libm::sinf(self.angle_rad);
        let lx = dx * c + dz * s;
        let lz = -dx * s + dz * c;
        let nx = lx / self.rx.max(1.0);
        let nz = lz / self.rz.max(1.0);
        let r_norm = (nx * nx + nz * nz).sqrt();
        if r_norm >= 1.25 {
            return (0.0, false);
        }

        // Check whether this angular sector opens into a smooth walkable access ramp
        let on_ramp = if let Some(ramp_ang) = self.ramp_angle_rad {
            let ang = libm::atan2f(dz, dx);
            let mut diff = ang - ramp_ang;
            while diff > PI {
                diff -= 2.0 * PI;
            }
            while diff < -PI {
                diff += 2.0 * PI;
            }
            diff.abs() < 0.52
        } else {
            false
        };

        if on_ramp {
            let t = (1.0 - ((r_norm - 0.52) / 0.73).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let smooth = t * t * (3.0 - 2.0 * t);
            (smooth * self.top_height, false)
        } else {
            // Steep striated cliff rim between r_norm ∈ [0.68, 1.08], flat plateau top inside 0.68
            let t = (1.0 - ((r_norm - 0.68) / 0.40).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let smooth = t * t * (3.0 - 2.0 * t);
            let is_cliff = if self.ramp_angle_rad.is_some() {
                // Walkable plateau top with impassable cliff rim!
                (0.68..1.05).contains(&r_norm)
            } else {
                // Pure rocky crag ridge (entire rock crest impassable)
                r_norm < 0.96
            };
            (smooth * self.top_height, is_cliff)
        }
    }
}

/// Forest species mix for organic woodland rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ForestSpecies {
    Pine,
    Broadleaf,
    Mixed,
}

/// Organic stealth forest cluster descriptor.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ForestCluster {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    pub density: f32,
    pub species: ForestSpecies,
}

/// What a [`CropField`] grows. Both give the same cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CropKind {
    Grain,
    Corn,
}

/// Oriented field telling renderers which crop stands on its `TerrainCell::Crops` tiles and which
/// way its rows run. The tiles alone decide gameplay.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CropField {
    pub x: f32,
    pub z: f32,
    /// Half length along the rows.
    pub half_x: f32,
    pub half_z: f32,
    pub angle_rad: f32,
    pub kind: CropKind,
}

/// Decorative rock outcrop cluster nestled near cliffs and forest rims.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RockOutcrop {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    pub height: f32,
    pub angle_rad: f32,
}

/// Single paved road arm radiating outward from a multi-road [`RoadJunction`].
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct JunctionArm {
    /// Outward world-space XZ bearing (`dz.atan2(dx)`, radians).
    pub angle_rad: f32,
    /// Half-width of this road arm in tiles.
    pub half_width: f32,
    /// Road surface kind (`Highway`, `TownStreet`, etc.).
    pub kind: RoadKind,
}

/// Multi-road paved junction hub (`>= 3` converging paved arms) exported so renderers
/// can generate clean mitered aprons, fillets, and curb continuity without ribbon overlap.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoadJunction {
    pub x: f32,
    pub z: f32,
    /// Outer junction apron / fillet trim radius in tiles.
    pub radius: f32,
    /// Outward paved road arms sorted counter-clockwise by bearing.
    pub arms: Vec<JunctionArm>,
}

/// Complete vector/SDF map features descriptor exported to TypeScript via `map_features_json()`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MapFeatures {
    pub schema_version: u32,
    pub biome: BiomeKind,
    pub rivers: Vec<RiverSpline>,
    pub roads: Vec<RoadPolyline>,
    #[serde(default)]
    pub junctions: Vec<RoadJunction>,
    pub bridges: Vec<BridgeSpan>,
    pub plazas: Vec<UrbanPlaza>,
    pub cliffs: Vec<CliffRidge>,
    pub forests: Vec<ForestCluster>,
    pub rocks: Vec<RockOutcrop>,
    /// Tree species for forest tiles outside every `forests` cluster. Authored maps list forest
    /// tiles directly and leave `forests` empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forest_species: Option<ForestSpecies>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<CropField>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub round_squares: Vec<RoundSquare>,
    /// Centres of low, purely visual fountains. Units cross them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fountains: Vec<[f32; 2]>,
}

impl MapFeatures {
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Evaluates minimum signed distance to all rivers at `(x, z)` and returns `(sdf, bank_style)`.
    pub fn sample_river_sdf(&self, x: f32, z: f32) -> (f32, BankStyle) {
        let mut best_sdf = 1e4_f32;
        let mut best_style = BankStyle::NaturalBank;
        for river in &self.rivers {
            let (d, style) = river.signed_distance(x, z);
            if d < best_sdf {
                best_sdf = d;
                best_style = style;
            }
        }
        (best_sdf, best_style)
    }

    /// `[min_x, max_x, min_z, max_z]` of each river's water, for [`Self::sample_river_sdf_near`].
    pub fn river_bounds(&self) -> Vec<[f32; 4]> {
        let bounds = |river: &RiverSpline| {
            river
                .points
                .iter()
                .fold([f32::MAX, f32::MIN, f32::MAX, f32::MIN], |b, p| {
                    let w = p.half_width;
                    [
                        b[0].min(p.x - w),
                        b[1].max(p.x + w),
                        b[2].min(p.z - w),
                        b[3].max(p.z + w),
                    ]
                })
        };
        self.rivers.iter().map(bounds).collect()
    }

    /// Same result as [`Self::sample_river_sdf`], but quick on maps with many rivers and ponds. `nearest`
    /// carries the nearest river from one point to the next.
    pub fn sample_river_sdf_near(
        &self,
        bounds: &[[f32; 4]],
        nearest: &mut usize,
        x: f32,
        z: f32,
    ) -> (f32, BankStyle) {
        let mut best = (1e4_f32, BankStyle::NaturalBank);
        let first = *nearest;
        for i in std::iter::once(first).chain((0..self.rivers.len()).filter(|&i| i != first)) {
            let (Some(river), Some(b)) = (self.rivers.get(i), bounds.get(i)) else {
                continue;
            };
            // No water of this river is closer than its bounds
            let (dx, dz) = (
                (b[0] - x).max(x - b[1]).max(0.0),
                (b[2] - z).max(z - b[3]).max(0.0),
            );
            if dx * dx + dz * dz > (best.0.max(0.0) + 0.1).powi(2) {
                continue;
            }
            let (d, style) = river.signed_distance(x, z);
            if d < best.0 || (d == best.0 && i < *nearest) {
                best = (d, style);
                *nearest = i;
            }
        }
        best
    }

    /// Minimum distance from `(x, z)` to any segment of any road polyline (minus `road.width * 0.5`).
    pub fn min_road_clearance(&self, x: f32, z: f32) -> f32 {
        let mut best = f32::MAX;
        for road in &self.roads {
            let hw = road.width * 0.5;
            for seg in road.points.windows(2) {
                let vx = seg[1][0] - seg[0][0];
                let vz = seg[1][1] - seg[0][1];
                let len_sq = vx * vx + vz * vz;
                let t = if len_sq > 1e-6 {
                    (((x - seg[0][0]) * vx + (z - seg[0][1]) * vz) / len_sq).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let cx = seg[0][0] + vx * t;
                let cz = seg[0][1] + vz * t;
                let d = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt() - hw;
                if d < best {
                    best = d;
                }
            }
        }
        best
    }

    /// True if `(x, z)` lies inside any oriented bridge deck (including abutment ramps).
    #[inline]
    pub fn is_near_bridge(&self, x: f32, z: f32, margin: f32) -> bool {
        self.bridges
            .iter()
            .any(|b| b.contains_deck(x, z, b.ramp_len + margin, margin))
    }

    /// Populates [`MapFeatures::junctions`] by clustering all paved (`!= DirtTrack`) road
    /// vertices within `1.15` tiles, deduplicating colinear/seam arms within `~10°`, skipping
    /// bridge decks/ramps, and retaining multi-road hubs with `>= 3` distinct outward arms.
    pub fn compute_road_junctions(&mut self) {
        struct RawCluster {
            x: f32,
            z: f32,
            arms: Vec<JunctionArm>,
        }

        let mut clusters: Vec<RawCluster> = Vec::new();
        let mut add_arm = |vx: f32, vz: f32, ox: f32, oz: f32, half_width: f32, kind: RoadKind| {
            let dx = ox - vx;
            let dz = oz - vz;
            if dx * dx + dz * dz < 0.25 * 0.25 {
                return;
            }
            let angle_rad = libm::atan2f(dz, dx);
            if let Some(c) = clusters
                .iter_mut()
                .find(|cl| libm::hypotf(cl.x - vx, cl.z - vz) < 1.15)
            {
                c.arms.push(JunctionArm {
                    angle_rad,
                    half_width,
                    kind,
                });
            } else {
                clusters.push(RawCluster {
                    x: vx,
                    z: vz,
                    arms: vec![JunctionArm {
                        angle_rad,
                        half_width,
                        kind,
                    }],
                });
            }
        };

        for rd in &self.roads {
            if rd.kind == RoadKind::DirtTrack || rd.points.len() < 2 {
                continue;
            }
            let hw = rd.width * 0.5;
            for i in 0..rd.points.len() {
                let [px, pz] = rd.points[i];
                if i > 0 {
                    let [ax, az] = rd.points[i - 1];
                    add_arm(px, pz, ax, az, hw, rd.kind);
                }
                if i + 1 < rd.points.len() {
                    let [bx, bz] = rd.points[i + 1];
                    add_arm(px, pz, bx, bz, hw, rd.kind);
                }
            }
        }

        let tau = std::f32::consts::TAU;
        let mut junctions = Vec::new();
        for mut c in clusters {
            if c.arms.len() < 3 {
                continue;
            }
            if self
                .bridges
                .iter()
                .any(|b| b.contains_deck(c.x, c.z, b.ramp_len + 1.0, 0.85))
            {
                continue;
            }
            // Sort counter-clockwise by normalized bearing in [0, TAU)
            c.arms.sort_by(|a, b| {
                let aa = a.angle_rad.rem_euclid(tau);
                let ba = b.angle_rad.rem_euclid(tau);
                aa.total_cmp(&ba)
            });

            // Deduplicate arms within ~10 deg (0.175 rad), keeping wider half_width
            let mut dedup: Vec<JunctionArm> = Vec::with_capacity(c.arms.len());
            for arm in c.arms {
                let ang = arm.angle_rad.rem_euclid(tau);
                let mut merged = false;
                for prev in &mut dedup {
                    let pang = prev.angle_rad.rem_euclid(tau);
                    let mut diff = (ang - pang).abs();
                    if diff > PI {
                        diff = tau - diff;
                    }
                    if diff < 0.175 {
                        if arm.half_width > prev.half_width {
                            *prev = arm;
                        }
                        merged = true;
                        break;
                    }
                }
                if !merged {
                    dedup.push(arm);
                }
            }

            if dedup.len() < 3 {
                continue;
            }
            let max_hw = dedup.iter().map(|a| a.half_width).fold(2.0_f32, f32::max);
            junctions.push(RoadJunction {
                x: c.x,
                z: c.z,
                radius: (max_hw * 1.35).max(3.4),
                arms: dedup,
            });
        }
        self.junctions = junctions;
    }
}

/// Lays out the map for a number of teams. Also returns its civilian buildings and oil derricks,
/// in the order they are placed: a building that doesn't fit gives way to the earlier ones.
pub fn build_map_features(
    seed: u64,
    width: u32,
    height: u32,
    teams: u8,
    biome: MapBiome,
) -> (MapFeatures, Vec<(BuildingKind, f32, f32)>) {
    let map = builder::MapBuilder::new(width, height, biome);
    if teams == 2 {
        river_town::build(map, seed)
    } else {
        moated_island::build(map)
    }
}
