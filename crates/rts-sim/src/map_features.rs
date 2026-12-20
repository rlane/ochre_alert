//! Vector & Signed-Distance-Field (SDF) map feature representation for Ochre Alert.
//!
//! Provides exact screen-angle (`0°`, `±45°`, `90°`) geometry for our fixed orthographic
//! isometric camera (`isoOffsetDir = normalize(1, sqrt(2) * 0.82, 1)`), smooth river SDF
//! evaluation, oriented-box bridge deck/ramp math, and cohesive Temperate Countryside &
//! River Town procedural map feature generation.

use std::f32::consts::{FRAC_PI_4, PI};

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
        let c = self.angle_rad.cos();
        let s = self.angle_rad.sin();
        let lx = (dx * c + dz * s).abs();
        let lz = (-dx * s + dz * c).abs();
        lx <= self.half_x + margin && lz <= self.half_z + margin
    }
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
        let c = self.angle_rad.cos();
        let s = self.angle_rad.sin();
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
            let ang = dz.atan2(dx);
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

    /// True if `(x, z)` lies inside any oriented bridge deck.
    #[inline]
    pub fn is_on_bridge(&self, x: f32, z: f32, extra_along: f32, extra_lat: f32) -> bool {
        self.bridges
            .iter()
            .any(|b| b.contains_deck(x, z, extra_along, extra_lat))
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
        let mut add_arm =
            |vx: f32, vz: f32, ox: f32, oz: f32, half_width: f32, kind: RoadKind| {
                let dx = ox - vx;
                let dz = oz - vz;
                if dx * dx + dz * dz < 0.25 * 0.25 {
                    return;
                }
                let angle_rad = dz.atan2(dx);
                if let Some(c) = clusters
                    .iter_mut()
                    .find(|cl| (cl.x - vx).hypot(cl.z - vz) < 1.15)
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
            let max_hw = dedup
                .iter()
                .map(|a| a.half_width)
                .fold(2.0_f32, f32::max);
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

/// Catmull-Rom interpolation of river control points in `(u, v)` into a smooth dense `RiverSpline`.
fn build_smooth_uv_river(
    cx: f32,
    cz: f32,
    knots: &[(f32, f32, f32, BankStyle)],
    substeps: usize,
) -> RiverSpline {
    let n = knots.len();
    let mut points = Vec::with_capacity(n * substeps + 1);
    for i in 0..n.saturating_sub(1) {
        let p0 = knots[i.saturating_sub(1)];
        let p1 = knots[i];
        let p2 = knots[i + 1];
        let p3 = knots[(i + 2).min(n - 1)];

        let steps = if i + 2 == n { substeps + 1 } else { substeps };
        for s in 0..steps {
            let t = (s as f32) / (substeps as f32);
            let t2 = t * t;
            let t3 = t2 * t;
            let catmull = |a: f32, b: f32, c: f32, d: f32| -> f32 {
                0.5 * ((2.0 * b)
                    + (-a + c) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                    + (-a + 3.0 * b - 3.0 * c + d) * t3)
            };
            let u = catmull(p0.0, p1.0, p2.0, p3.0);
            let v = catmull(p0.1, p1.1, p2.1, p3.1);
            let hw = p1.2 + (p2.2 - p1.2) * t;
            let style = if p1.3 == BankStyle::UrbanSeawall && p2.3 == BankStyle::UrbanSeawall {
                BankStyle::UrbanSeawall
            } else if t < 0.5 {
                p1.3
            } else {
                p2.3
            };
            let [wx, wz] = uv_to_world(cx, cz, u, v);
            points.push(RiverPoint {
                x: wx,
                z: wz,
                half_width: hw,
                bank_style: style,
            });
        }
    }
    RiverSpline { points }
}

/// Builds cohesive **Temperate Countryside & River Town** `MapFeatures` for 2-team or 4+-team maps,
/// featuring smooth S-curved rivers with urban seawalls, roads & 3D masonry bridges at ALL THREE
/// exact screen angles (`0°`, `45°`, and `90°`), town plazas, sculpted cliffs, and mixed forests.
pub fn build_temperate_map_features(
    seed: u64,
    width: u32,
    height: u32,
    teams: u8,
    biome: MapBiome,
) -> (MapFeatures, Vec<(BuildingKind, f32, f32)>) {
    let wf = width as f32;
    let hf = height as f32;
    let cx = wf * 0.5;
    let cz = hf * 0.5;
    let seed_jitter = (((seed % 17) as f32) - 8.0) * 0.35;

    let mut features = MapFeatures {
        schema_version: 1,
        biome: BiomeKind::from(biome),
        ..Default::default()
    };

    if teams == 2 {
        // 1. Symmetric S-curved river with UrbanSeawall through Central River Town
        //    and NaturalBank sandy/pebble curves through the countryside.
        let knots: &[(f32, f32, f32, BankStyle)] = &[
            (-6.0, 178.0, 5.4, BankStyle::NaturalBank),
            (-26.0 + seed_jitter, 128.0, 5.2, BankStyle::NaturalBank),
            (-16.0, 90.0, 4.9, BankStyle::NaturalBank),
            (0.0, 76.0, 4.8, BankStyle::NaturalBank), // Upper 90° Bridge crossing
            (22.0, 60.0, 5.0, BankStyle::NaturalBank),
            (16.0, 32.0, 4.9, BankStyle::NaturalBank),
            (0.0, 15.0, 4.7, BankStyle::UrbanSeawall), // Central Town North Seawall
            (0.0, 0.0, 4.7, BankStyle::UrbanSeawall),  // Central 0° Bridge crossing
            (0.0, -15.0, 4.7, BankStyle::UrbanSeawall), // Central Town South Seawall
            (-16.0, -32.0, 4.9, BankStyle::NaturalBank),
            (-22.0, -60.0, 5.0, BankStyle::NaturalBank),
            (0.0, -76.0, 4.8, BankStyle::NaturalBank), // Lower +45° Bridge crossing
            (16.0, -90.0, 4.9, BankStyle::NaturalBank),
            (26.0 - seed_jitter, -128.0, 5.2, BankStyle::NaturalBank),
            (6.0, -178.0, 5.4, BankStyle::NaturalBank),
        ];
        features
            .rivers
            .push(build_smooth_uv_river(cx, cz, knots, 4));

        // 2. Three Oriented 3D Masonry Bridges covering ALL THREE exact screen angles (0°, 90°, +45°):
        //    (1.5x widened decks for smooth multi-lane Tank & Infantry column crossings!)
        //    - Central Town Bridge: exact Screen 0° (Horizontal Left ↔ Right)
        let [c_x, c_z] = uv_to_world(cx, cz, 0.0, 0.0);
        let b_center = BridgeSpan::from_center(
            c_x,
            c_z,
            SCREEN_0_DEG,
            19.0,
            14.1,
            3.5,
            BridgeStyle::StoneArch,
            0,
        );
        //    - Upper Flank Bridge: exact Screen 90° (Vertical Bottom ↔ Top)
        let [u_x, u_z] = uv_to_world(cx, cz, 0.0, 76.0);
        let b_upper = BridgeSpan::from_center(
            u_x,
            u_z,
            SCREEN_90_DEG,
            22.0,
            11.7,
            3.5,
            BridgeStyle::ConcreteGirder,
            90,
        );
        //    - Lower Flank Bridge: exact Screen +45° (Bottom-Left ↔ Top-Right diagonal)
        let [l_x, l_z] = uv_to_world(cx, cz, 0.0, -76.0);
        let b_lower = BridgeSpan::from_center(
            l_x,
            l_z,
            SCREEN_POS_45_DEG,
            22.0,
            11.7,
            3.5,
            BridgeStyle::StoneArch,
            45,
        );
        features.bridges.push(b_center);
        features.bridges.push(b_upper);
        features.bridges.push(b_lower);

        // 3. Vector Roads at exact 0°, ±45°, and 90° screen angles + Urban Crosswalks (1.5x widened!)
        let main_hwy_angle = SCREEN_0_DEG[1].atan2(SCREEN_0_DEG[0]);
        let cross_ave_angle = SCREEN_90_DEG[1].atan2(SCREEN_90_DEG[0]);
        features.roads.push(RoadPolyline {
            kind: RoadKind::Highway,
            width: 8.1,
            points: vec![
                uv_to_world(cx, cz, -116.0, 0.0),
                uv_to_world(cx, cz, -24.0, 0.0),
                uv_to_world(cx, cz, 0.0, 0.0),
                uv_to_world(cx, cz, 24.0, 0.0),
                uv_to_world(cx, cz, 116.0, 0.0),
            ],
            crosswalks: vec![
                CrosswalkMarker {
                    x: uv_to_world(cx, cz, -16.5, 0.0)[0],
                    z: uv_to_world(cx, cz, -16.5, 0.0)[1],
                    angle_rad: main_hwy_angle,
                    width: 7.8,
                },
                CrosswalkMarker {
                    x: uv_to_world(cx, cz, -31.5, 0.0)[0],
                    z: uv_to_world(cx, cz, -31.5, 0.0)[1],
                    angle_rad: main_hwy_angle,
                    width: 7.8,
                },
                CrosswalkMarker {
                    x: uv_to_world(cx, cz, 16.5, 0.0)[0],
                    z: uv_to_world(cx, cz, 16.5, 0.0)[1],
                    angle_rad: main_hwy_angle,
                    width: 7.8,
                },
                CrosswalkMarker {
                    x: uv_to_world(cx, cz, 31.5, 0.0)[0],
                    z: uv_to_world(cx, cz, 31.5, 0.0)[1],
                    angle_rad: main_hwy_angle,
                    width: 7.8,
                },
            ],
        });

        // West & East Central Town 90° Urban Avenues (crisp right-angle intersections with Main Highway)
        for sign in [-1.0_f32, 1.0_f32] {
            let su = sign * 24.0;
            features.roads.push(RoadPolyline {
                kind: RoadKind::UrbanStreet,
                width: 6.6,
                points: vec![
                    uv_to_world(cx, cz, su, -22.0),
                    uv_to_world(cx, cz, su, 0.0),
                    uv_to_world(cx, cz, su, 22.0),
                ],
                crosswalks: vec![
                    CrosswalkMarker {
                        x: uv_to_world(cx, cz, su, -7.5)[0],
                        z: uv_to_world(cx, cz, su, -7.5)[1],
                        angle_rad: cross_ave_angle,
                        width: 6.3,
                    },
                    CrosswalkMarker {
                        x: uv_to_world(cx, cz, su, 7.5)[0],
                        z: uv_to_world(cx, cz, su, 7.5)[1],
                        angle_rad: cross_ave_angle,
                        width: 6.3,
                    },
                ],
            });
        }

        // Upper Flank Highway:
        //   Team 0 Base (-116, 0) --(+45°)--> (u_up_w, 55) --(0°)--> (0, 55)
        //   --(90° straight into Upper Bridge!)--> Upper 90° Bridge (0, 65 -> 0, 87)
        //   --(90° straight out of Upper Bridge!)--> (0, 97) --(0°)--> (u_up_e, 97)
        //   --(-45°)--> Team 1 Base (+116, 0)
        // Exact screen ±45° slope in (u,v) is |dv/du| = 1 / ISO_SIN_PITCH = 1.577089.
        let k_diag = 1.0 / ISO_SIN_PITCH;
        let v_up_in = 55.0_f32;
        let v_up_out = 97.0_f32;
        let u_up_w = -116.0 + v_up_in / k_diag;
        let u_up_e = 116.0 - v_up_out / k_diag;
        features.roads.push(RoadPolyline {
            kind: RoadKind::Highway,
            width: 7.2,
            points: vec![
                uv_to_world(cx, cz, -116.0, 0.0),
                uv_to_world(cx, cz, u_up_w, v_up_in),
                uv_to_world(cx, cz, 0.0, v_up_in),
                [b_upper.x0, b_upper.z0],
                [b_upper.x1, b_upper.z1],
                uv_to_world(cx, cz, 0.0, v_up_out),
                uv_to_world(cx, cz, u_up_e, v_up_out),
                uv_to_world(cx, cz, 116.0, 0.0),
            ],
            crosswalks: Vec::new(),
        });

        // Lower Flank Highway:
        //   Collinear +45° lead-in & lead-out straight into/out of the Lower +45° Bridge mouths,
        //   joined by exact 0° horizontal and ±45° diagonal highway legs back to both bases!
        let lead_len = 8.5_f32;
        let lo_in = [
            b_lower.x0 - SCREEN_POS_45_DEG[0] * lead_len,
            b_lower.z0 - SCREEN_POS_45_DEG[1] * lead_len,
        ];
        let lo_out = [
            b_lower.x1 + SCREEN_POS_45_DEG[0] * lead_len,
            b_lower.z1 + SCREEN_POS_45_DEG[1] * lead_len,
        ];
        let [lo_in_u, lo_in_v] = world_to_uv(cx, cz, lo_in[0], lo_in[1]);
        let [lo_out_u, lo_out_v] = world_to_uv(cx, cz, lo_out[0], lo_out[1]);
        let u_lo_w = (-116.0 + (-lo_in_v) / k_diag).min(lo_in_u - 10.0);
        let u_lo_e = (116.0 - (-lo_out_v) / k_diag).max(lo_out_u + 10.0);
        features.roads.push(RoadPolyline {
            kind: RoadKind::Highway,
            width: 7.2,
            points: vec![
                uv_to_world(cx, cz, -116.0, 0.0),
                uv_to_world(cx, cz, u_lo_w, lo_in_v),
                lo_in,
                [b_lower.x0, b_lower.z0],
                [b_lower.x1, b_lower.z1],
                lo_out,
                uv_to_world(cx, cz, u_lo_e, lo_out_v),
                uv_to_world(cx, cz, 116.0, 0.0),
            ],
            crosswalks: Vec::new(),
        });

        // Countryside Dirt Tracks connecting Central Town avenues toward the rural forest clearings
        features.roads.push(RoadPolyline {
            kind: RoadKind::DirtTrack,
            width: 5.1,
            points: vec![
                uv_to_world(cx, cz, -24.0, 22.0),
                uv_to_world(cx, cz, -42.0, 38.0),
                uv_to_world(cx, cz, -42.0, v_up_in),
            ],
            crosswalks: Vec::new(),
        });
        features.roads.push(RoadPolyline {
            kind: RoadKind::DirtTrack,
            width: 5.1,
            points: vec![
                uv_to_world(cx, cz, 24.0, -22.0),
                uv_to_world(cx, cz, 42.0, -38.0),
                uv_to_world(cx, cz, 42.0, lo_out_v),
            ],
            crosswalks: Vec::new(),
        });

        // 4. Urban Concrete Plazas framing Central River Town (flush along straight seawall) + Flank Hamlets
        let [pw_x, pw_z] = uv_to_world(cx, cz, -22.5, 0.0);
        let [pe_x, pe_z] = uv_to_world(cx, cz, 22.5, 0.0);
        features.plazas.push(UrbanPlaza {
            x: pw_x,
            z: pw_z,
            half_x: 12.5,
            half_z: 15.5,
            angle_rad: -FRAC_PI_4,
        });
        features.plazas.push(UrbanPlaza {
            x: pe_x,
            z: pe_z,
            half_x: 12.5,
            half_z: 15.5,
            angle_rad: -FRAC_PI_4,
        });
        let [pu_x, pu_z] = uv_to_world(cx, cz, -18.0, v_up_in);
        let [pl_x, pl_z] = uv_to_world(cx, cz, lo_out_u + 16.0, lo_out_v);
        features.plazas.push(UrbanPlaza {
            x: pu_x,
            z: pu_z,
            half_x: 7.0,
            half_z: 6.5,
            angle_rad: -FRAC_PI_4,
        });
        features.plazas.push(UrbanPlaza {
            x: pl_x,
            z: pl_z,
            half_x: 7.0,
            half_z: 6.5,
            angle_rad: -FRAC_PI_4,
        });

        // 5. Sculpted Rocky Cliff Plateaus positioned cleanly in open pockets (>= 20 tiles clear of ALL roads, rivers & spawns!)
        //    Two walkable high-ground overlooks with sloped access ramps + two scenic outer crags
        let [c1_x, c1_z] = uv_to_world(cx, cz, 52.0, 44.0);
        let [c2_x, c2_z] = uv_to_world(cx, cz, -52.0, -44.0);
        let [c3_x, c3_z] = uv_to_world(cx, cz, -46.0, 102.0);
        let [c4_x, c4_z] = uv_to_world(cx, cz, 46.0, -102.0);
        features.cliffs.push(CliffRidge {
            x: c1_x,
            z: c1_z,
            rx: 13.5,
            rz: 10.5,
            angle_rad: -FRAC_PI_4,
            top_height: 3.4,
            ramp_angle_rad: Some(2.35),
        });
        features.cliffs.push(CliffRidge {
            x: c2_x,
            z: c2_z,
            rx: 13.5,
            rz: 10.5,
            angle_rad: -FRAC_PI_4,
            top_height: 3.4,
            ramp_angle_rad: Some(-0.79),
        });
        features.cliffs.push(CliffRidge {
            x: c3_x,
            z: c3_z,
            rx: 11.0,
            rz: 13.5,
            angle_rad: -FRAC_PI_4,
            top_height: 3.8,
            ramp_angle_rad: None,
        });
        features.cliffs.push(CliffRidge {
            x: c4_x,
            z: c4_z,
            rx: 11.0,
            rz: 13.5,
            angle_rad: -FRAC_PI_4,
            top_height: 3.8,
            ramp_angle_rad: None,
        });

        // 6. Organic Mixed-Species Forests (preserving key ambush woods near (82, 134))
        let forest_defs: &[(f32, f32, f32, f32, ForestSpecies)] = &[
            (82.0, 134.0, 13.0, 0.85, ForestSpecies::Mixed),
            (174.0, 122.0, 13.0, 0.85, ForestSpecies::Mixed),
            (122.0, 174.0, 12.5, 0.80, ForestSpecies::Pine),
            (134.0, 82.0, 12.5, 0.80, ForestSpecies::Pine),
            (66.0, 176.0, 10.5, 0.75, ForestSpecies::Broadleaf),
            (190.0, 80.0, 10.5, 0.75, ForestSpecies::Broadleaf),
            (94.0, 98.0, 9.5, 0.78, ForestSpecies::Mixed),
            (162.0, 158.0, 9.5, 0.78, ForestSpecies::Mixed),
            (54.0, 62.0, 10.0, 0.82, ForestSpecies::Pine),
            (202.0, 194.0, 10.0, 0.82, ForestSpecies::Pine),
        ];
        for &(fx, fz, r, d, sp) in forest_defs {
            features.forests.push(ForestCluster {
                x: fx,
                z: fz,
                radius: r,
                density: d,
                species: sp,
            });
        }

        // 7. Rock Outcrops framing the sculpted cliff bases and forest glades
        let rock_defs: &[(f32, f32, f32, f32, f32)] = &[
            (c1_x - 12.0, c1_z + 10.0, 2.3, 1.3, 0.4),
            (c1_x + 12.0, c1_z - 9.0, 2.0, 1.1, 1.2),
            (c2_x + 12.0, c2_z - 10.0, 2.3, 1.3, 3.5),
            (c2_x - 12.0, c2_z + 9.0, 2.0, 1.1, 4.3),
            (c3_x + 11.0, c3_z + 9.0, 2.4, 1.4, 0.8),
            (c3_x + 9.0, c3_z - 12.0, 2.1, 1.2, 2.1),
            (c4_x - 11.0, c4_z - 9.0, 2.4, 1.4, 3.9),
            (c4_x - 9.0, c4_z + 12.0, 2.1, 1.2, 5.2),
            (90.0, 146.0, 1.8, 0.9, 0.9),
            (166.0, 110.0, 1.8, 0.9, 4.0),
            (106.0, 184.0, 2.0, 1.1, 1.7),
            (150.0, 72.0, 2.0, 1.1, 4.8),
        ];
        for &(rx, rz, rad, h, ang) in rock_defs {
            features.rocks.push(RockOutcrop {
                x: rx,
                z: rz,
                radius: rad,
                height: h,
                angle_rad: ang,
            });
        }

        // 8. Coherent Riverside Town Civilian Buildings + 4 Symmetric Oil Derricks
        //    (2 on the walkable ramped cliff hilltops c1/c2 + 2 in off-road flank hamlets!)
        let [w_nw_x, w_nw_z] = uv_to_world(cx, cz, -30.5, 9.5);
        let [w_ne_x, w_ne_z] = uv_to_world(cx, cz, -15.5, 9.5);
        let [w_sw_x, w_sw_z] = uv_to_world(cx, cz, -30.5, -9.5);
        let [w_se_x, w_se_z] = uv_to_world(cx, cz, -15.5, -9.5);
        let [e_se_x, e_se_z] = uv_to_world(cx, cz, 30.5, -9.5);
        let [e_sw_x, e_sw_z] = uv_to_world(cx, cz, 15.5, -9.5);
        let [e_ne_x, e_ne_z] = uv_to_world(cx, cz, 30.5, 9.5);
        let [e_nw_x, e_nw_z] = uv_to_world(cx, cz, 15.5, 9.5);
        let [uh1_x, uh1_z] = uv_to_world(cx, cz, -21.0, v_up_in - 10.5);
        let [uh2_x, uh2_z] = uv_to_world(cx, cz, -14.0, v_up_in + 10.5);
        let [lh1_x, lh1_z] = uv_to_world(cx, cz, lo_out_u + 18.0, lo_out_v + 10.5);
        let [lh2_x, lh2_z] = uv_to_world(cx, cz, lo_out_u + 16.0, lo_out_v - 10.5);
        // Off-road flank town / countryside clearings (symmetric mirror pair well off main highways)
        let [od_flank1_x, od_flank1_z] = uv_to_world(cx, cz, -36.0, 68.0);
        let [od_flank2_x, od_flank2_z] = uv_to_world(cx, cz, 36.0, -68.0);
        let raw_civs = vec![
            // Place Oil Derricks first so their exact hilltop & off-road pads are never displaced
            (BuildingKind::OilDerrick, c1_x, c1_z),
            (BuildingKind::OilDerrick, c2_x, c2_z),
            (BuildingKind::OilDerrick, od_flank1_x, od_flank1_z),
            (BuildingKind::OilDerrick, od_flank2_x, od_flank2_z),
            (BuildingKind::CivilianLarge, w_nw_x, w_nw_z),
            (BuildingKind::CivilianSmall, w_ne_x, w_ne_z),
            (BuildingKind::CivilianSmall, w_sw_x, w_sw_z),
            (BuildingKind::CivilianSmall, w_se_x, w_se_z),
            (BuildingKind::CivilianLarge, e_se_x, e_se_z),
            (BuildingKind::CivilianSmall, e_sw_x, e_sw_z),
            (BuildingKind::CivilianSmall, e_ne_x, e_ne_z),
            (BuildingKind::CivilianSmall, e_nw_x, e_nw_z),
            (BuildingKind::CivilianSmall, uh1_x, uh1_z),
            (BuildingKind::CivilianSmall, uh2_x, uh2_z),
            (BuildingKind::CivilianSmall, lh1_x, lh1_z),
            (BuildingKind::CivilianSmall, lh2_x, lh2_z),
        ];
        features.compute_road_junctions();
        (features, raw_civs)
    } else {
        // 4+-Team (8v8v8v8) Moated Central Island & 4 Diagonal River Arms Map!
        // Team bases sit at screen Left (-116,0), Right (+116,0), Top (0,+116), Bottom (0,-116).
        // 1. Four diagonal river arms flow from the Central Town Island moat (r = 25) cleanly out
        //    to the 4 map edges BETWEEN the 4 team bases — ZERO spawn clipping, ZERO stubs!
        //    Plus a smooth central river moat around the Central Town Island (radius 25).
        let moat_r = 25.0_f32;
        let moat_pts = 28usize;
        let mut moat_ring = Vec::with_capacity(moat_pts + 1);
        for k in 0..=moat_pts {
            let ang = (k as f32) * std::f32::consts::TAU / (moat_pts as f32);
            let [wx, wz] = uv_to_world(cx, cz, ang.cos() * moat_r, ang.sin() * moat_r);
            moat_ring.push(RiverPoint {
                x: wx,
                z: wz,
                half_width: 4.3,
                bank_style: BankStyle::UrbanSeawall,
            });
        }
        features.rivers.push(RiverSpline { points: moat_ring });

        // 4 diagonal river arms radiating from the moat between the 4 team bases to the map edges
        let arm_nw: &[(f32, f32, f32, BankStyle)] = &[
            (-17.7, 17.7, 4.4, BankStyle::UrbanSeawall),
            (-36.0, 36.0, 4.5, BankStyle::NaturalBank),
            (-64.0, 68.0, 4.6, BankStyle::NaturalBank), // Crossed perpendicularly by NW +45° Bridge!
            (-96.0, 96.0, 4.8, BankStyle::NaturalBank),
            (-136.0, 136.0, 5.0, BankStyle::NaturalBank),
        ];
        let arm_ne: &[(f32, f32, f32, BankStyle)] = &[
            (17.7, 17.7, 4.4, BankStyle::UrbanSeawall),
            (36.0, 36.0, 4.5, BankStyle::NaturalBank),
            (64.0, 68.0, 4.6, BankStyle::NaturalBank), // Crossed perpendicularly by NE -45° Bridge!
            (96.0, 96.0, 4.8, BankStyle::NaturalBank),
            (136.0, 136.0, 5.0, BankStyle::NaturalBank),
        ];
        let arm_se: &[(f32, f32, f32, BankStyle)] = &[
            (17.7, -17.7, 4.4, BankStyle::UrbanSeawall),
            (36.0, -36.0, 4.5, BankStyle::NaturalBank),
            (64.0, -68.0, 4.6, BankStyle::NaturalBank), // Crossed perpendicularly by SE +45° Bridge!
            (96.0, -96.0, 4.8, BankStyle::NaturalBank),
            (136.0, -136.0, 5.0, BankStyle::NaturalBank),
        ];
        let arm_sw: &[(f32, f32, f32, BankStyle)] = &[
            (-17.7, -17.7, 4.4, BankStyle::UrbanSeawall),
            (-36.0, -36.0, 4.5, BankStyle::NaturalBank),
            (-64.0, -68.0, 4.6, BankStyle::NaturalBank), // Crossed perpendicularly by SW -45° Bridge!
            (-96.0, -96.0, 4.8, BankStyle::NaturalBank),
            (-136.0, -136.0, 5.0, BankStyle::NaturalBank),
        ];
        for arm in [arm_nw, arm_ne, arm_se, arm_sw] {
            features.rivers.push(build_smooth_uv_river(cx, cz, arm, 4));
        }

        // 2. Eight Oriented 3D Masonry Bridges covering ALL THREE exact screen angles (0°, 90°, ±45°):
        //    (1.5x widened decks for smooth multi-lane crossings!)
        //    - 4 Central Moat Bridges: exact 0° (West & East) and exact 90° (North & South)
        let [mw_x, mw_z] = uv_to_world(cx, cz, -moat_r, 0.0);
        let [me_x, me_z] = uv_to_world(cx, cz, moat_r, 0.0);
        let [mn_x, mn_z] = uv_to_world(cx, cz, 0.0, moat_r);
        let [ms_x, ms_z] = uv_to_world(cx, cz, 0.0, -moat_r);
        features.bridges.push(BridgeSpan::from_center(
            mw_x,
            mw_z,
            SCREEN_0_DEG,
            18.0,
            12.3,
            3.2,
            BridgeStyle::StoneArch,
            0,
        ));
        features.bridges.push(BridgeSpan::from_center(
            me_x,
            me_z,
            SCREEN_0_DEG,
            18.0,
            12.3,
            3.2,
            BridgeStyle::StoneArch,
            0,
        ));
        features.bridges.push(BridgeSpan::from_center(
            mn_x,
            mn_z,
            SCREEN_90_DEG,
            18.0,
            12.3,
            3.2,
            BridgeStyle::StoneArch,
            90,
        ));
        features.bridges.push(BridgeSpan::from_center(
            ms_x,
            ms_z,
            SCREEN_90_DEG,
            18.0,
            12.3,
            3.2,
            BridgeStyle::StoneArch,
            90,
        ));

        //    - 4 Outer Flank Bridges crossing the 4 diagonal river arms cleanly along ±45°!
        let k_diag = 1.0 / ISO_SIN_PITCH;
        //      NW bridge along +45° from Left Base (-112, 0): intersects u = -v near (-68.5, +68.5)
        let b_u = 68.5_f32;
        let b_v = (112.0 - b_u) * k_diag; // ~68.6 -> right on the diagonal river!
        let [nw_x, nw_z] = uv_to_world(cx, cz, -b_u, b_v);
        let [ne_x, ne_z] = uv_to_world(cx, cz, b_u, b_v);
        let [se_x, se_z] = uv_to_world(cx, cz, b_u, -b_v);
        let [sw_x, sw_z] = uv_to_world(cx, cz, -b_u, -b_v);
        let b_nw = BridgeSpan::from_center(
            nw_x,
            nw_z,
            SCREEN_POS_45_DEG,
            20.0,
            11.7,
            3.2,
            BridgeStyle::ConcreteGirder,
            45,
        );
        let b_ne = BridgeSpan::from_center(
            ne_x,
            ne_z,
            SCREEN_NEG_45_DEG,
            20.0,
            11.7,
            3.2,
            BridgeStyle::ConcreteGirder,
            -45,
        );
        let b_se = BridgeSpan::from_center(
            se_x,
            se_z,
            SCREEN_POS_45_DEG,
            20.0,
            11.7,
            3.2,
            BridgeStyle::ConcreteGirder,
            45,
        );
        let b_sw = BridgeSpan::from_center(
            sw_x,
            sw_z,
            SCREEN_NEG_45_DEG,
            20.0,
            11.7,
            3.2,
            BridgeStyle::ConcreteGirder,
            -45,
        );
        features.bridges.push(b_nw);
        features.bridges.push(b_ne);
        features.bridges.push(b_se);
        features.bridges.push(b_sw);

        // 3. Central Town Island Plaza (inside the dry moat radius < 20)
        features.plazas.push(UrbanPlaza {
            x: cx,
            z: cz,
            half_x: 15.0,
            half_z: 15.0,
            angle_rad: -FRAC_PI_4,
        });

        // 4. Clean Dry-Land Main Cross Highways (0° Left↔Right & 90° Bottom↔Top across the 4 moat bridges, 1.5x widened!)
        let main_hwy_angle = SCREEN_0_DEG[1].atan2(SCREEN_0_DEG[0]);
        let cross_ave_angle = SCREEN_90_DEG[1].atan2(SCREEN_90_DEG[0]);
        features.roads.push(RoadPolyline {
            kind: RoadKind::Highway,
            width: 7.5,
            points: vec![
                uv_to_world(cx, cz, -112.0, 0.0),
                uv_to_world(cx, cz, 0.0, 0.0),
                uv_to_world(cx, cz, 112.0, 0.0),
            ],
            crosswalks: vec![
                CrosswalkMarker {
                    x: uv_to_world(cx, cz, -9.0, 0.0)[0],
                    z: uv_to_world(cx, cz, -9.0, 0.0)[1],
                    angle_rad: main_hwy_angle,
                    width: 7.2,
                },
                CrosswalkMarker {
                    x: uv_to_world(cx, cz, 9.0, 0.0)[0],
                    z: uv_to_world(cx, cz, 9.0, 0.0)[1],
                    angle_rad: main_hwy_angle,
                    width: 7.2,
                },
            ],
        });
        features.roads.push(RoadPolyline {
            kind: RoadKind::Highway,
            width: 7.5,
            points: vec![
                uv_to_world(cx, cz, 0.0, -112.0),
                uv_to_world(cx, cz, 0.0, 0.0),
                uv_to_world(cx, cz, 0.0, 112.0),
            ],
            crosswalks: vec![
                CrosswalkMarker {
                    x: uv_to_world(cx, cz, 0.0, 9.0)[0],
                    z: uv_to_world(cx, cz, 0.0, 9.0)[1],
                    angle_rad: cross_ave_angle,
                    width: 7.2,
                },
                CrosswalkMarker {
                    x: uv_to_world(cx, cz, 0.0, -9.0)[0],
                    z: uv_to_world(cx, cz, 0.0, -9.0)[1],
                    angle_rad: cross_ave_angle,
                    width: 7.2,
                },
            ],
        });

        // 5. Smooth Convex Clockwise Octagonal Perimeter Ring Highway (ONLY 0° and ±45° segments,
        //    ZERO acute Z-bends, flowing straight through all 4 outer ±45° bridges!)
        let u_corner = 112.0 - 112.0 / k_diag; // ~41.0 -> exact +45°/-45° intersection with v = ±112
        features.roads.push(RoadPolyline {
            kind: RoadKind::Highway,
            width: 6.9,
            points: vec![
                uv_to_world(cx, cz, -112.0, 0.0),
                [b_nw.x0, b_nw.z0],
                [b_nw.x1, b_nw.z1],
                uv_to_world(cx, cz, -u_corner, 112.0),
                uv_to_world(cx, cz, 0.0, 112.0),
                uv_to_world(cx, cz, u_corner, 112.0),
                [b_ne.x0, b_ne.z0],
                [b_ne.x1, b_ne.z1],
                uv_to_world(cx, cz, 112.0, 0.0),
                [b_se.x1, b_se.z1],
                [b_se.x0, b_se.z0],
                uv_to_world(cx, cz, u_corner, -112.0),
                uv_to_world(cx, cz, 0.0, -112.0),
                uv_to_world(cx, cz, -u_corner, -112.0),
                [b_sw.x1, b_sw.z1],
                [b_sw.x0, b_sw.z0],
                uv_to_world(cx, cz, -112.0, 0.0),
            ],
            crosswalks: Vec::new(),
        });

        let forest_defs: &[(f32, f32, f32, f32, ForestSpecies)] = &[
            (uv_to_world(cx, cz, -54.0, 20.0)[0], uv_to_world(cx, cz, -54.0, 20.0)[1], 10.5, 0.80, ForestSpecies::Mixed),
            (uv_to_world(cx, cz, 54.0, -20.0)[0], uv_to_world(cx, cz, 54.0, -20.0)[1], 10.5, 0.80, ForestSpecies::Mixed),
            (uv_to_world(cx, cz, -20.0, -54.0)[0], uv_to_world(cx, cz, -20.0, -54.0)[1], 10.5, 0.80, ForestSpecies::Pine),
            (uv_to_world(cx, cz, 20.0, 54.0)[0], uv_to_world(cx, cz, 20.0, 54.0)[1], 10.5, 0.80, ForestSpecies::Pine),
            (uv_to_world(cx, cz, -54.0, -20.0)[0], uv_to_world(cx, cz, -54.0, -20.0)[1], 9.5, 0.75, ForestSpecies::Broadleaf),
            (uv_to_world(cx, cz, 54.0, 20.0)[0], uv_to_world(cx, cz, 54.0, 20.0)[1], 9.5, 0.75, ForestSpecies::Broadleaf),
            (uv_to_world(cx, cz, 20.0, -54.0)[0], uv_to_world(cx, cz, 20.0, -54.0)[1], 9.5, 0.75, ForestSpecies::Mixed),
            (uv_to_world(cx, cz, -20.0, 54.0)[0], uv_to_world(cx, cz, -20.0, 54.0)[1], 9.5, 0.75, ForestSpecies::Mixed),
        ];
        for &(fx, fz, r, d, sp) in forest_defs {
            features.forests.push(ForestCluster {
                x: fx,
                z: fz,
                radius: r,
                density: d,
                species: sp,
            });
        }

        // 6. Four Symmetric Contested Hilltop Plateaus with Walkable Ramps for Oil Derricks
        //    (off main highways & ring road, clear of all 4 diagonal river arms, forests, and spawns)
        let hilltop_uvs: &[(f32, f32, f32, f32)] = &[
            (-72.0, 34.0, 18.0, -28.0),
            (72.0, -34.0, -18.0, 28.0),
            (34.0, 72.0, -28.0, -18.0),
            (-34.0, -72.0, 28.0, 18.0),
        ];
        let mut derrick_4t: Vec<(f32, f32)> = Vec::with_capacity(4);
        for &(hu, hv, rdu, rdv) in hilltop_uvs {
            let [hx, hz] = uv_to_world(cx, cz, hu, hv);
            let [rx, rz] = uv_to_world(0.0, 0.0, rdu, rdv);
            let ramp_ang = rz.atan2(rx);
            features.cliffs.push(CliffRidge {
                x: hx,
                z: hz,
                rx: 11.5,
                rz: 9.8,
                angle_rad: -FRAC_PI_4,
                top_height: 3.0,
                ramp_angle_rad: Some(ramp_ang),
            });
            derrick_4t.push((hx, hz));
        }

        // Civilian buildings nestled cleanly inside the 4 dry corners of the Central Island + 4 outer approaches
        // plus 4 symmetric hilltop Oil Derricks!
        let [ci_nw_x, ci_nw_z] = uv_to_world(cx, cz, -8.5, 8.5);
        let [ci_ne_x, ci_ne_z] = uv_to_world(cx, cz, 8.5, 8.5);
        let [ci_se_x, ci_se_z] = uv_to_world(cx, cz, 8.5, -8.5);
        let [ci_sw_x, ci_sw_z] = uv_to_world(cx, cz, -8.5, -8.5);
        let [o1_x, o1_z] = uv_to_world(cx, cz, -50.0, 12.0);
        let [o2_x, o2_z] = uv_to_world(cx, cz, 50.0, -12.0);
        let [o3_x, o3_z] = uv_to_world(cx, cz, 12.0, 50.0);
        let [o4_x, o4_z] = uv_to_world(cx, cz, -12.0, -50.0);
        let mut raw_civs = Vec::with_capacity(12);
        for &(hx, hz) in &derrick_4t {
            raw_civs.push((BuildingKind::OilDerrick, hx, hz));
        }
        raw_civs.extend_from_slice(&[
            (BuildingKind::CivilianSmall, ci_nw_x, ci_nw_z),
            (BuildingKind::CivilianSmall, ci_ne_x, ci_ne_z),
            (BuildingKind::CivilianSmall, ci_se_x, ci_se_z),
            (BuildingKind::CivilianSmall, ci_sw_x, ci_sw_z),
            (BuildingKind::CivilianSmall, o1_x, o1_z),
            (BuildingKind::CivilianSmall, o2_x, o2_z),
            (BuildingKind::CivilianSmall, o3_x, o3_z),
            (BuildingKind::CivilianSmall, o4_x, o4_z),
        ]);
        features.compute_road_junctions();
        (features, raw_civs)
    }
}
