//! Vector & Signed-Distance-Field (SDF) map feature representation for Ochre Alert.
//!
//! Provides screen-angle geometry for our fixed orthographic isometric camera
//! (`isoOffsetDir = normalize(1, sqrt(2) * 0.82, 1)`), smooth river SDF evaluation and oriented-box bridge deck/ramp math. The maps themselves are
//! [`MapLayout`](crate::map_layout::MapLayout)s.

use std::f32::consts::PI;

use serde::{Deserialize, Serialize};

use crate::types::MapBiome;

/// Authoritative bridge deck elevation (tiles) shared verbatim between simulation & renderer.
pub const BRIDGE_DECK_HEIGHT: f32 = 1.0;

/// Camera pitch sine for `isoOffsetDir = normalize(1, sqrt(2) * 0.82, 1)`.
pub const ISO_SIN_PITCH: f32 = 0.634_079_6;

/// Exact world-space XZ unit vector for Screen `0°` (Horizontal Left → Right).
pub const SCREEN_0_DEG: [f32; 2] = [0.707_106_77, -0.707_106_77];

/// Exact world-space XZ unit vector for Screen `90°` (Vertical Bottom → Top).
pub const SCREEN_90_DEG: [f32; 2] = [-0.707_106_77, -0.707_106_77];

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
}

/// Visual biome preset for procedural terrain splatting and foliage palettes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BiomeKind {
    #[default]
    Temperate,
    Desert,
    Snow,
    IndustrialQuays,
    Badlands,
    TropicalAtoll,
}

impl From<MapBiome> for BiomeKind {
    fn from(b: MapBiome) -> Self {
        match b {
            MapBiome::TemperateTown => Self::Temperate,
            MapBiome::DesertIndustrial => Self::Desert,
            MapBiome::SnowyAlpine => Self::Snow,
            MapBiome::IndustrialQuays => Self::IndustrialQuays,
            MapBiome::Badlands => Self::Badlands,
            MapBiome::TropicalAtoll => Self::TropicalAtoll,
        }
    }
}

/// Closed 2D water basin (lake/pond/harbor) or dry island punched out of surrounding water.
///
/// Mirrors [`CliffRidge`]: when `polygon` has `>= 3` vertices, its exact signed distance is used;
/// otherwise an oriented ellipse centered at `(x, z)` with semi-axes `(rx, rz)` rotated by
/// `angle_rad` is used. Uses `libm` exclusively so native and WASM builds match bit-for-bit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaterBody {
    pub x: f32,
    pub z: f32,
    pub rx: f32,
    pub rz: f32,
    pub angle_rad: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub polygon: Vec<[f32; 2]>,
    /// When `true`, carves dry land (an island) out of surrounding water (`sdf = max(sdf, -d)`).
    /// When `false`, adds open water (`sdf = min(sdf, d)`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_island: bool,
}

impl WaterBody {
    /// Oriented elliptical lake (`is_island = false`) or island (`is_island = true`).
    pub fn ellipse(x: f32, z: f32, rx: f32, rz: f32, angle_rad: f32, is_island: bool) -> Self {
        Self {
            x,
            z,
            rx,
            rz,
            angle_rad,
            polygon: Vec::new(),
            is_island,
        }
    }

    /// Circular lake (`is_island = false`) or island (`is_island = true`).
    pub fn circle(x: f32, z: f32, radius: f32, is_island: bool) -> Self {
        Self::ellipse(x, z, radius, radius, 0.0, is_island)
    }

    /// Polygonal lake (`is_island = false`) or island (`is_island = true`).
    pub fn polygon(polygon: Vec<[f32; 2]>, is_island: bool) -> Self {
        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_z = f32::MAX;
        let mut max_z = f32::MIN;
        for &[px, pz] in &polygon {
            min_x = min_x.min(px);
            max_x = max_x.max(px);
            min_z = min_z.min(pz);
            max_z = max_z.max(pz);
        }
        let (x, z, rx, rz) = if polygon.is_empty() {
            (0.0, 0.0, 0.0, 0.0)
        } else {
            (
                (min_x + max_x) * 0.5,
                (min_z + max_z) * 0.5,
                ((max_x - min_x) * 0.5).max(0.5),
                ((max_z - min_z) * 0.5).max(0.5),
            )
        };
        Self {
            x,
            z,
            rx,
            rz,
            angle_rad: 0.0,
            polygon,
            is_island,
        }
    }

    /// Signed distance to this shape's boundary (`< 0.0` inside, `0.0` on boundary, `> 0.0` outside).
    #[inline]
    pub fn signed_distance(&self, x: f32, z: f32) -> f32 {
        if self.polygon.len() >= 3 {
            return polygon_signed_distance(&self.polygon, x, z);
        }
        let dx = x - self.x;
        let dz = z - self.z;
        let a = self.rx.max(0.5);
        let b = self.rz.max(0.5);
        if (a - b).abs() < 1e-4 {
            return libm::hypotf(dx, dz) - a;
        }
        let c = libm::cosf(self.angle_rad);
        let s = libm::sinf(self.angle_rad);
        let lx = (dx * c + dz * s).abs();
        let lz = (-dx * s + dz * c).abs();
        let k0 = libm::hypotf(lx / a, lz / b);
        if k0 < 1e-6 {
            return -a.min(b);
        }
        let k1 = libm::hypotf(lx / (a * a), lz / (b * b));
        let sd = k0 * (k0 - 1.0) / k1;
        if k0 < 1.0 {
            sd.max(-a.min(b))
        } else {
            sd
        }
    }

    /// Axis-aligned bounding box `[min_x, max_x, min_z, max_z]` enclosing this shape.
    pub fn bounds(&self) -> [f32; 4] {
        if self.polygon.len() >= 3 {
            return self
                .polygon
                .iter()
                .fold([f32::MAX, f32::MIN, f32::MAX, f32::MIN], |b, &[px, pz]| {
                    [b[0].min(px), b[1].max(px), b[2].min(pz), b[3].max(pz)]
                });
        }
        let c = libm::cosf(self.angle_rad);
        let s = libm::sinf(self.angle_rad);
        let ex = libm::hypotf(self.rx * c, self.rz * s);
        let ez = libm::hypotf(self.rx * s, self.rz * c);
        [self.x - ex, self.x + ex, self.z - ez, self.z + ez]
    }
}

/// Control point along a smooth curved river spline.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RiverPoint {
    pub x: f32,
    pub z: f32,
    pub half_width: f32,
}

/// Multi-point smooth river spline with variable width.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiverSpline {
    pub points: Vec<RiverPoint>,
}

impl RiverSpline {
    /// Signed distance to the shore at world `(x, z)`:
    /// `< 0.0` inside river water, `0.0` on shoreline, `> 0.0` on land.
    pub fn signed_distance(&self, x: f32, z: f32) -> f32 {
        if self.points.len() < 2 {
            return 1e4;
        }
        let mut best_sdf = f32::MAX;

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
            best_sdf = best_sdf.min(dist - hw);
        }
        best_sdf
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
    /// Canonical screen angle tag (`0`, `45`, `-45`, `90`, or custom).
    pub screen_angle_deg: i16,
    /// When `true`, only Infantry and Engineers may cross this footbridge (Tanks are blocked).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub infantry_only: bool,
    /// When `true`, this bridge is spawned as a targetable, destructible, repairable `BuildingKind::Bridge`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub destructible: bool,
    /// Runtime collapse state of a destructible bridge.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub destroyed: bool,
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
            screen_angle_deg,
            infantry_only: false,
            destructible: false,
            destroyed: false,
        }
    }

    /// World-space center of the bridge deck.
    #[inline]
    pub fn center(&self) -> [f32; 2] {
        [(self.x0 + self.x1) * 0.5, (self.z0 + self.z1) * 0.5]
    }

    /// Two dry-shoreline approach points just outside each abutment of the bridge.
    #[inline]
    pub fn abutments(&self) -> ([f32; 2], [f32; 2]) {
        let vx = self.x1 - self.x0;
        let vz = self.z1 - self.z0;
        let span_len = (vx * vx + vz * vz).sqrt().max(1e-4);
        let ux = vx / span_len;
        let uz = vz / span_len;
        let out = self.ramp_len * 0.85;
        (
            [self.x0 - ux * out, self.z0 - uz * out],
            [self.x1 + ux * out, self.z1 + uz * out],
        )
    }

    /// Distance from `(x, z)` to the nearest point on the trafficable bridge deck (`0.0` on deck).
    #[inline]
    pub fn distance_to_deck(&self, x: f32, z: f32) -> f32 {
        let (along, lat, span_len) = self.local_coords(x, z);
        let da = if along < 0.0 {
            -along
        } else if along > span_len {
            along - span_len
        } else {
            0.0
        };
        let dl = (lat - self.width * 0.5).max(0.0);
        (da * da + dl * dl).sqrt()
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

/// Sculpted high-ground cliff plateau / rocky escarpment with optional sloped access ramps,
/// optional polygon footprint, and optional world-space ramp portals.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CliffRidge {
    pub x: f32,
    pub z: f32,
    pub rx: f32,
    pub rz: f32,
    pub angle_rad: f32,
    pub top_height: f32,
    pub ramp_angle_rad: Option<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_ramps: Vec<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub polygon: Vec<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ramp_portals: Vec<[f32; 3]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_spawn: bool,
    /// When `true`, leaves the flat plateau top walkable (`Open`) with an impassable rim even if
    /// there are zero ramps (used for Air-only flat-top spires and mesa derrick tops).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flat_top: bool,
}

impl CliffRidge {
    /// Returns true if this cliff has at least one walkable ramp (so its flat top is passable).
    #[inline]
    pub fn has_ramps(&self) -> bool {
        self.ramp_angle_rad.is_some()
            || !self.extra_ramps.is_empty()
            || !self.ramp_portals.is_empty()
    }

    #[inline]
    fn on_angular_ramp(&self, dx: f32, dz: f32) -> bool {
        if self.ramp_angle_rad.is_none() && self.extra_ramps.is_empty() {
            return false;
        }
        let ang = libm::atan2f(dz, dx);
        for ramp_ang in self
            .ramp_angle_rad
            .into_iter()
            .chain(self.extra_ramps.iter().copied())
        {
            let mut diff = ang - ramp_ang;
            while diff > PI {
                diff -= 2.0 * PI;
            }
            while diff < -PI {
                diff += 2.0 * PI;
            }
            if diff.abs() < 0.52 {
                return true;
            }
        }
        false
    }

    #[inline]
    fn on_ramp_portal(&self, x: f32, z: f32) -> bool {
        self.ramp_portals.iter().any(|&[rx, rz, hw]| {
            let dx = x - rx;
            let dz = z - rz;
            dx * dx + dz * dz <= hw * hw
        })
    }

    /// Evaluates cliff elevation contribution and impassable cliff rim flag at world `(x, z)`,
    /// returning `(elevation_add, is_impassable_cliff)`.
    #[inline]
    pub fn evaluate(&self, x: f32, z: f32) -> (f32, bool) {
        if self.polygon.len() >= 3 {
            return self.evaluate_polygon(x, z);
        }
        let dx = x - self.x;
        let dz = z - self.z;
        let c = libm::cosf(self.angle_rad);
        let s = libm::sinf(self.angle_rad);
        let lx = dx * c + dz * s;
        let lz = -dx * s + dz * c;
        let nx = lx / self.rx.max(1.0);
        let nz = lz / self.rz.max(1.0);
        let r_norm = libm::sqrtf(nx * nx + nz * nz);
        if r_norm >= 1.25 {
            return (0.0, false);
        }

        // Check whether this sector or world-space portal opens into a smooth walkable access ramp
        let on_ramp = self.on_angular_ramp(dx, dz) || self.on_ramp_portal(x, z);

        if on_ramp {
            let t = (1.0 - ((r_norm - 0.52) / 0.73).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let smooth = t * t * (3.0 - 2.0 * t);
            (smooth * self.top_height, false)
        } else {
            // Steep striated cliff rim between r_norm ∈ [0.68, 1.08], flat plateau top inside 0.68
            let t = (1.0 - ((r_norm - 0.68) / 0.40).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let smooth = t * t * (3.0 - 2.0 * t);
            let is_cliff = if self.has_ramps() || self.flat_top {
                // Walkable plateau top with impassable cliff rim!
                (0.68..1.05).contains(&r_norm)
            } else {
                // Pure rocky crag ridge (entire rock crest impassable)
                r_norm < 0.96
            };
            (smooth * self.top_height, is_cliff)
        }
    }

    fn evaluate_polygon(&self, x: f32, z: f32) -> (f32, bool) {
        let sd = polygon_signed_distance(&self.polygon, x, z);
        const RIM: f32 = 4.5;
        if sd >= RIM * 1.6 {
            return (0.0, false);
        }
        let dx = x - self.x;
        let dz = z - self.z;
        let on_ramp = self.on_ramp_portal(x, z) || self.on_angular_ramp(dx, dz);

        if on_ramp {
            let t = (1.0 - ((sd + RIM * 1.2) / (RIM * 2.7)).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let smooth = t * t * (3.0 - 2.0 * t);
            (smooth * self.top_height, false)
        } else {
            let t = (1.0 - ((sd + RIM * 0.4) / (RIM * 1.4)).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let smooth = t * t * (3.0 - 2.0 * t);
            let is_cliff = if self.has_ramps() || self.flat_top {
                (-RIM * 0.4..RIM * 0.92).contains(&sd)
            } else {
                sd < RIM * 0.85
            };
            (smooth * self.top_height, is_cliff)
        }
    }
}

/// Deterministic signed distance to a closed 2D polygon (`< 0` inside, `> 0` outside).
fn polygon_signed_distance(poly: &[[f32; 2]], x: f32, z: f32) -> f32 {
    let mut min_dist_sq = f32::MAX;
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let [ax, az] = poly[j];
        let [bx, bz] = poly[i];
        let vx = bx - ax;
        let vz = bz - az;
        let len_sq = vx * vx + vz * vz;
        let t = if len_sq > 1e-6 {
            (((x - ax) * vx + (z - az) * vz) / len_sq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dx = x - (ax + vx * t);
        let dz = z - (az + vz * t);
        let d_sq = dx * dx + dz * dz;
        if d_sq < min_dist_sq {
            min_dist_sq = d_sq;
        }
        let crosses = (az > z) != (bz > z);
        if crosses {
            let hit_x = ax + (z - az) * vx / (bz - az);
            if x < hit_x {
                inside = !inside;
            }
        }
        j = i;
    }
    let dist = libm::sqrtf(min_dist_sq);
    if inside {
        -dist
    } else {
        dist
    }
}

/// Forest species mix for organic woodland rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ForestSpecies {
    Pine,
    Broadleaf,
    #[default]
    Mixed,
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

/// Shallow river crossing `(x0, z0) -> (x1, z1)`: passable to Infantry and Engineers, blocks Tanks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FordSpan {
    pub x0: f32,
    pub z0: f32,
    pub x1: f32,
    pub z1: f32,
    pub width: f32,
}

impl FordSpan {
    /// True when `(x, z)` lies within this shallow ford strip.
    #[inline]
    pub fn contains(&self, x: f32, z: f32) -> bool {
        let vx = self.x1 - self.x0;
        let vz = self.z1 - self.z0;
        let span_len = libm::sqrtf(vx * vx + vz * vz).max(1e-4);
        let ux = vx / span_len;
        let uz = vz / span_len;
        let rx = x - self.x0;
        let rz = z - self.z0;
        let along = rx * ux + rz * uz;
        let lat = (rx * (-uz) + rz * ux).abs();
        along >= 0.0 && along <= span_len && lat <= self.width * 0.5
    }
}

/// Complete vector/SDF map features descriptor exported to TypeScript via `map_features_json()`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MapFeatures {
    pub schema_version: u32,
    pub biome: BiomeKind,
    /// When `true`, the map base outside all islands is open deep ocean (`sdf < 0`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ocean_base: bool,
    pub rivers: Vec<RiverSpline>,
    /// Ordered open-water basins (`is_island: false`) and dry islands (`is_island: true`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub water_bodies: Vec<WaterBody>,
    pub roads: Vec<RoadPolyline>,
    #[serde(default)]
    pub junctions: Vec<RoadJunction>,
    pub bridges: Vec<BridgeSpan>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fords: Vec<FordSpan>,
    pub plazas: Vec<UrbanPlaza>,
    pub cliffs: Vec<CliffRidge>,
    pub forest_species: ForestSpecies,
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

    /// True when this map defines any water (ocean base, rivers, or open-water basins).
    pub fn has_water(&self) -> bool {
        self.ocean_base || !self.rivers.is_empty() || self.water_bodies.iter().any(|b| !b.is_island)
    }

    /// Signed distance to the nearest shore at `(x, z)`, negative in the water.
    pub fn sample_river_sdf(&self, x: f32, z: f32) -> f32 {
        let mut sdf = if self.ocean_base {
            -1e4_f32
        } else {
            self.rivers
                .iter()
                .map(|river| river.signed_distance(x, z))
                .fold(1e4_f32, f32::min)
        };
        for body in &self.water_bodies {
            let d = body.signed_distance(x, z);
            sdf = if body.is_island {
                sdf.max(-d)
            } else {
                sdf.min(d)
            };
        }
        sdf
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

    /// `[min_x, max_x, min_z, max_z]` of each entry in [`Self::water_bodies`].
    pub fn water_body_bounds(&self) -> Vec<[f32; 4]> {
        self.water_bodies.iter().map(WaterBody::bounds).collect()
    }

    /// Same result as [`Self::sample_river_sdf`], but quick on maps with many rivers and ponds. `nearest`
    /// carries the nearest river from one point to the next.
    pub fn sample_river_sdf_near(
        &self,
        bounds: &[[f32; 4]],
        nearest: &mut usize,
        x: f32,
        z: f32,
    ) -> f32 {
        let mut best = if self.ocean_base {
            -1e4_f32
        } else {
            let mut b_sdf = 1e4_f32;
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
                if dx * dx + dz * dz > (b_sdf.max(0.0) + 0.1).powi(2) {
                    continue;
                }
                let d = river.signed_distance(x, z);
                if d < b_sdf || (d == b_sdf && i < *nearest) {
                    b_sdf = d;
                    *nearest = i;
                }
            }
            b_sdf
        };
        for body in &self.water_bodies {
            let d = body.signed_distance(x, z);
            best = if body.is_island {
                best.max(-d)
            } else {
                best.min(d)
            };
        }
        best
    }

    /// Same result as [`Self::sample_river_sdf`], using precomputed river and water-body AABBs.
    pub fn sample_water_sdf_near(
        &self,
        river_bounds: &[[f32; 4]],
        body_bounds: &[[f32; 4]],
        nearest: &mut usize,
        x: f32,
        z: f32,
    ) -> f32 {
        if self.water_bodies.is_empty() {
            return self.sample_river_sdf_near(river_bounds, nearest, x, z);
        }
        let mut best = if self.ocean_base {
            -1e4_f32
        } else {
            let mut b_sdf = 1e4_f32;
            let first = *nearest;
            for i in std::iter::once(first).chain((0..self.rivers.len()).filter(|&i| i != first)) {
                let (Some(river), Some(b)) = (self.rivers.get(i), river_bounds.get(i)) else {
                    continue;
                };
                let (dx, dz) = (
                    (b[0] - x).max(x - b[1]).max(0.0),
                    (b[2] - z).max(z - b[3]).max(0.0),
                );
                if dx * dx + dz * dz > (b_sdf.max(0.0) + 0.1).powi(2) {
                    continue;
                }
                let d = river.signed_distance(x, z);
                if d < b_sdf || (d == b_sdf && i < *nearest) {
                    b_sdf = d;
                    *nearest = i;
                }
            }
            b_sdf
        };
        for (body, b) in self.water_bodies.iter().zip(body_bounds) {
            let dx = (b[0] - x).max(x - b[1]).max(0.0);
            let dz = (b[2] - z).max(z - b[3]).max(0.0);
            let dist_sq = dx * dx + dz * dz;
            if body.is_island {
                let thresh = (-best).max(0.0) + 0.1;
                if dist_sq > thresh * thresh {
                    continue;
                }
                best = best.max(-body.signed_distance(x, z));
            } else {
                let thresh = best.max(0.0) + 0.1;
                if dist_sq > thresh * thresh {
                    continue;
                }
                best = best.min(body.signed_distance(x, z));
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
