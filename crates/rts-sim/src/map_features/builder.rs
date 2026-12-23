//! Adds features to a map in screen-aligned `(u, v)` coordinates around its center: `u` runs to the
//! right of the screen and `v` up.

use std::f32::consts::FRAC_PI_4;

use super::{
    uv_to_world, BankStyle, BiomeKind, BridgeSpan, BridgeStyle, CliffRidge, CrosswalkMarker,
    ForestCluster, ForestSpecies, MapFeatures, MapTier, RiverPoint, RiverSpline, RoadKind,
    RoadPolyline, RockOutcrop, UrbanPlaza, SCREEN_0_DEG, SCREEN_90_DEG, SCREEN_NEG_45_DEG,
    SCREEN_POS_45_DEG,
};
use crate::types::{BuildingKind, MapBiome};

/// Plazas and cliffs are aligned with the screen, which is at 45° to the world.
const SCREEN_ALIGNED_RAD: f32 = -FRAC_PI_4;

/// Direction on the screen.
#[derive(Clone, Copy)]
pub(super) enum Heading {
    Horizontal,
    Vertical,
    /// Bottom left to top right.
    Rising,
    /// Top left to bottom right.
    Falling,
}

impl Heading {
    pub(super) fn direction(self) -> [f32; 2] {
        match self {
            Self::Horizontal => SCREEN_0_DEG,
            Self::Vertical => SCREEN_90_DEG,
            Self::Rising => SCREEN_POS_45_DEG,
            Self::Falling => SCREEN_NEG_45_DEG,
        }
    }

    fn degrees(self) -> i16 {
        match self {
            Self::Horizontal => 0,
            Self::Vertical => 90,
            Self::Rising => 45,
            Self::Falling => -45,
        }
    }
}

/// `(u, v, half_width, bank_style)`
pub(super) type RiverKnot = (f32, f32, f32, BankStyle);

/// The size of a bridge.
#[derive(Clone, Copy)]
pub(super) struct BridgeSize {
    pub(super) length: f32,
    pub(super) width: f32,
    pub(super) ramp_len: f32,
}

pub(super) struct MapBuilder {
    pub(super) cx: f32,
    pub(super) cz: f32,
    /// Size relative to a medium map.
    pub(super) scale: f32,
    pub(super) tier: MapTier,
    features: MapFeatures,
    buildings: Vec<(BuildingKind, f32, f32)>,
}

impl MapBuilder {
    pub(super) fn new(width: u32, height: u32, biome: MapBiome) -> Self {
        Self {
            cx: width as f32 * 0.5,
            cz: height as f32 * 0.5,
            scale: (width.min(height) as f32) / 256.0,
            tier: MapTier::from_dims(width, height),
            features: MapFeatures {
                schema_version: 1,
                biome: BiomeKind::from(biome),
                ..Default::default()
            },
            buildings: Vec::new(),
        }
    }

    pub(super) fn finish(mut self) -> (MapFeatures, Vec<(BuildingKind, f32, f32)>) {
        self.features.compute_road_junctions();
        (self.features, self.buildings)
    }

    /// World coordinates of `(u, v)`.
    pub(super) fn at(&self, u: f32, v: f32) -> [f32; 2] {
        uv_to_world(self.cx, self.cz, u, v)
    }

    pub(super) fn river(&mut self, knots: &[RiverKnot]) {
        let river = smooth_river(self.cx, self.cz, knots);
        self.features.rivers.push(river);
    }

    /// A circular river around the center.
    pub(super) fn moat(&mut self, radius: f32, half_width: f32) {
        let segments = 28;
        let points = (0..=segments)
            .map(|k| {
                let ang = (k as f32) * std::f32::consts::TAU / (segments as f32);
                let [x, z] = self.at(ang.cos() * radius, ang.sin() * radius);
                RiverPoint {
                    x,
                    z,
                    half_width,
                    bank_style: BankStyle::UrbanSeawall,
                }
            })
            .collect();
        self.features.rivers.push(RiverSpline { points });
    }

    /// Adds a bridge centered at `(u, v)`.
    pub(super) fn bridge(
        &mut self,
        (u, v): (f32, f32),
        heading: Heading,
        size: BridgeSize,
        style: BridgeStyle,
    ) -> BridgeSpan {
        let [x, z] = self.at(u, v);
        let bridge = BridgeSpan::from_center(
            x,
            z,
            heading.direction(),
            size.length,
            size.width,
            size.ramp_len,
            style,
            heading.degrees(),
        );
        self.features.bridges.push(bridge);
        bridge
    }

    /// Adds a road through `points`, which are in world coordinates.
    pub(super) fn road(&mut self, kind: RoadKind, width: f32, points: Vec<[f32; 2]>) {
        self.features.roads.push(RoadPolyline {
            kind,
            width,
            points,
            crosswalks: Vec::new(),
        });
    }

    /// Adds crosswalks at each `(u, v)` to the last road, which runs along `heading`.
    pub(super) fn crosswalks(&mut self, heading: Heading, width: f32, uvs: &[(f32, f32)]) {
        let [dx, dz] = heading.direction();
        let markers: Vec<CrosswalkMarker> = uvs
            .iter()
            .map(|&(u, v)| {
                let [x, z] = self.at(u, v);
                CrosswalkMarker {
                    x,
                    z,
                    angle_rad: dz.atan2(dx),
                    width,
                }
            })
            .collect();
        if let Some(road) = self.features.roads.last_mut() {
            road.crosswalks.extend(markers);
        }
    }

    pub(super) fn plaza(&mut self, u: f32, v: f32, half_x: f32, half_z: f32) {
        let [x, z] = self.at(u, v);
        self.features.plazas.push(UrbanPlaza {
            x,
            z,
            half_x,
            half_z,
            angle_rad: SCREEN_ALIGNED_RAD,
        });
    }

    /// Adds a cliff of radius `(rx, rz)`. Without a ramp, nobody can get on top.
    pub(super) fn cliff(
        &mut self,
        [x, z]: [f32; 2],
        (rx, rz): (f32, f32),
        top_height: f32,
        ramp_angle_rad: Option<f32>,
    ) {
        self.features.cliffs.push(CliffRidge {
            x,
            z,
            rx,
            rz,
            angle_rad: SCREEN_ALIGNED_RAD,
            top_height,
            ramp_angle_rad,
        });
    }

    pub(super) fn forest(
        &mut self,
        [x, z]: [f32; 2],
        radius: f32,
        density: f32,
        species: ForestSpecies,
    ) {
        self.features.forests.push(ForestCluster {
            x,
            z,
            radius,
            density,
            species,
        });
    }

    pub(super) fn rock(&mut self, [x, z]: [f32; 2], radius: f32, height: f32, angle_rad: f32) {
        self.features.rocks.push(RockOutcrop {
            x,
            z,
            radius,
            height,
            angle_rad,
        });
    }

    pub(super) fn building(&mut self, kind: BuildingKind, [x, z]: [f32; 2]) {
        self.buildings.push((kind, x, z));
    }

    /// Adds civilian buildings at `(u, v)`.
    pub(super) fn houses(&mut self, houses: &[(f32, f32, BuildingKind)]) {
        for &(u, v, kind) in houses {
            self.building(kind, self.at(u, v));
        }
    }
}

/// Catmull-Rom interpolation between the knots.
fn smooth_river(cx: f32, cz: f32, knots: &[RiverKnot]) -> RiverSpline {
    let substeps = 4;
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
