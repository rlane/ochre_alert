//! Geometry, random streams, and placement rules shared by the map recipes.
//!
//! Recipes work in `(u, v)`: `u` is screen right, `v` is screen up, and the origin is the map centre.
//! Everything here must give the same bits on every platform, so trigonometry comes from `libm` and
//! never from `f64::sin` and friends, whose results differ between native and WASM builds.

use crate::map_features::{CropKind, RoadKind};
use crate::map_layout::Reachability;
use crate::types::BuildingKind;

pub(super) type Point = [f64; 2];

pub(super) const PI: f64 = std::f64::consts::PI;
pub(super) const TAU: f64 = std::f64::consts::TAU;

/// Coordinates are whole multiples of this many tiles.
const SNAP: f64 = 1.0 / 64.0;

pub(super) fn sin(a: f64) -> f64 {
    libm::sin(a)
}
pub(super) fn cos(a: f64) -> f64 {
    libm::cos(a)
}
pub(super) fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}
pub(super) fn len(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}
pub(super) fn dist(a: Point, b: Point) -> f64 {
    len(a[0] - b[0], a[1] - b[1])
}
pub(super) fn polar(r: f64, a: f64) -> Point {
    [r * cos(a), r * sin(a)]
}
pub(super) fn lerp(a: Point, b: Point, t: f64) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Distance from `p` to the segment `a`-`b`, and how far along it the nearest point lies.
pub(super) fn segment(p: Point, a: Point, b: Point) -> (f64, f64) {
    let (x, y) = (b[0] - a[0], b[1] - a[1]);
    let l2 = x * x + y * y;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * x + (p[1] - a[1]) * y) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (len(p[0] - a[0] - x * t, p[1] - a[1] - y * t), t)
}

/// Smooth curve through `points`, six steps for each stretch.
pub(super) fn smooth<const K: usize>(points: &[[f64; K]]) -> Vec<[f64; K]> {
    const STEPS: usize = 6;
    let last = points.len() - 1;
    let mut out = Vec::with_capacity(last * STEPS + 1);
    for i in 0..last {
        let (a, b, c, d) = (
            points[i.saturating_sub(1)],
            points[i],
            points[i + 1],
            points[(i + 2).min(last)],
        );
        for j in 0..STEPS {
            let t = j as f64 / STEPS as f64;
            out.push(std::array::from_fn(|k| {
                0.5 * (2.0 * b[k]
                    + (c[k] - a[k]) * t
                    + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * t * t
                    + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * t * t * t)
            }));
        }
    }
    out.push(points[last]);
    out
}

/// Random numbers for one named decision, independent of every other decision.
pub(super) struct Rng(u64);

impl Rng {
    pub fn new(key: u64, name: &str) -> Self {
        let hash = name.bytes().fold(key ^ 0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let mut rng = Self(hash);
        rng.next();
        rng
    }

    /// SplitMix64.
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..1`.
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    pub fn index(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.index(i + 1));
        }
    }
}

/// Where one attempt gets its random numbers from.
pub(super) struct Dice {
    /// Seeds the choices that shape the map.
    pub structure: u64,
    /// Seeds the placement of things on it.
    pub scatter: u64,
    /// Keeps every choice closer to the middle of its range.
    pub cautious: bool,
}

impl Dice {
    /// A value of the map's structure, between `lo` and `hi`.
    pub fn knob(&self, name: &str, lo: f64, hi: f64) -> f64 {
        let t = Rng::new(self.structure, name).unit();
        let t = if self.cautious { 0.25 + t * 0.5 } else { t };
        lo + (hi - lo) * t
    }

    pub fn pick<T: Copy>(&self, name: &str, options: &[T]) -> T {
        options[Rng::new(self.structure, name).index(options.len())]
    }

    pub fn chance(&self, name: &str, probability: f64) -> bool {
        Rng::new(self.structure, name).unit() < probability
    }

    pub fn scatter(&self, name: &str) -> Rng {
        Rng::new(self.scatter, name)
    }
}

pub(super) struct Road {
    pub points: Vec<Point>,
    pub half_width: f64,
    pub kind: RoadKind,
    /// A short track to a derrick.
    pub spur: bool,
    bounds: [f64; 4],
}

pub(super) struct River {
    /// `[u, v, half_width]`
    pub points: Vec<[f64; 3]>,
    bounds: [f64; 4],
}

pub(super) struct Bridge {
    pub a: Point,
    pub b: Point,
    pub width: f64,
    pub infantry_only: bool,
    pub destructible: bool,
}

pub(super) struct Ford {
    pub a: Point,
    pub b: Point,
    pub width: f64,
}

/// Deterministic signed distance to a closed 2D polygon (`< 0` inside, `> 0` outside).
pub(super) fn polygon_signed_distance(poly: &[Point], p: Point) -> f64 {
    let mut min_dist_sq = f64::MAX;
    let mut inside = false;
    let n = poly.len();
    if n < 3 {
        return FAR;
    }
    let mut j = n - 1;
    for i in 0..n {
        let [ax, ay] = poly[j];
        let [bx, by] = poly[i];
        let vx = bx - ax;
        let vy = by - ay;
        let len_sq = vx * vx + vy * vy;
        let t = if len_sq > 1e-9 {
            (((p[0] - ax) * vx + (p[1] - ay) * vy) / len_sq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dx = p[0] - (ax + vx * t);
        let dy = p[1] - (ay + vy * t);
        let d_sq = dx * dx + dy * dy;
        if d_sq < min_dist_sq {
            min_dist_sq = d_sq;
        }
        let crosses = (ay > p[1]) != (by > p[1]);
        if crosses {
            let hit_x = ax + (p[1] - ay) * vx / (by - ay);
            if p[0] < hit_x {
                inside = !inside;
            }
        }
        j = i;
    }
    let dist = min_dist_sq.sqrt();
    if inside {
        -dist
    } else {
        dist
    }
}

/// Optional multi-ramp, 0-ramp crag, or polygonal cliff plateau in `(u, v)` coordinates.
pub(super) struct CliffSpec {
    pub p: Point,
    pub rx: f64,
    pub rz: f64,
    pub angle: f64,
    pub top_height: f64,
    pub ramps: Vec<f64>,
    pub polygon: Vec<Point>,
    pub ramp_portals: Vec<[f64; 3]>,
    pub allow_spawn: bool,
    pub flat_top: bool,
}

/// Closed water basin (lake/pond/harbor) or dry island punched out of water, in `(u, v)` coordinates.
pub(super) struct WaterBodySpec {
    pub p: Point,
    pub rx: f64,
    pub rz: f64,
    pub angle: f64,
    pub polygon: Vec<Point>,
    pub is_island: bool,
    bounds: [f64; 4],
}

impl WaterBodySpec {
    #[allow(dead_code)]
    pub fn ellipse(p: Point, rx: f64, rz: f64, angle: f64, is_island: bool) -> Self {
        let (c, s) = (cos(angle), sin(angle));
        let ex = len(rx * c, rz * s);
        let ez = len(rx * s, rz * c);
        Self {
            p,
            rx,
            rz,
            angle,
            polygon: Vec::new(),
            is_island,
            bounds: [p[0] - ex, p[0] + ex, p[1] - ez, p[1] + ez],
        }
    }

    #[allow(dead_code)]
    pub fn circle(p: Point, radius: f64, is_island: bool) -> Self {
        Self::ellipse(p, radius, radius, 0.0, is_island)
    }

    #[allow(dead_code)]
    pub fn polygon(polygon: Vec<Point>, is_island: bool) -> Self {
        let b = if polygon.is_empty() {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            bounds(&polygon)
        };
        let p = [(b[0] + b[1]) * 0.5, (b[2] + b[3]) * 0.5];
        let rx = ((b[1] - b[0]) * 0.5).max(0.5);
        let rz = ((b[3] - b[2]) * 0.5).max(0.5);
        Self {
            p,
            rx,
            rz,
            angle: 0.0,
            polygon,
            is_island,
            bounds: b,
        }
    }

    pub fn signed_distance(&self, q: Point) -> f64 {
        if self.polygon.len() >= 3 {
            return polygon_signed_distance(&self.polygon, q);
        }
        let dx = q[0] - self.p[0];
        let dy = q[1] - self.p[1];
        let a = self.rx.max(0.5);
        let b = self.rz.max(0.5);
        if (a - b).abs() < 1e-4 {
            return len(dx, dy) - a;
        }
        let (c, s) = (cos(self.angle), sin(self.angle));
        let lx = (dx * c + dy * s).abs();
        let ly = (-dx * s + dy * c).abs();
        let k0 = len(lx / a, ly / b);
        if k0 < 1e-6 {
            return -a.min(b);
        }
        let k1 = len(lx / (a * a), ly / (b * b));
        let sd = k0 * (k0 - 1.0) / k1;
        if k0 < 1.0 {
            sd.max(-a.min(b))
        } else {
            sd
        }
    }
}

/// A round hill with one ramp.
pub(super) struct Hill {
    pub p: Point,
    /// Unit direction of the ramp.
    pub ramp: Point,
}

#[derive(Clone, Copy)]
pub(super) struct Field {
    pub p: Point,
    pub half: [f64; 2],
    pub angle: f64,
    pub kind: CropKind,
}

impl Field {
    pub fn contains(&self, q: Point, margin: f64) -> bool {
        let (x, y) = (q[0] - self.p[0], q[1] - self.p[1]);
        let (c, s) = (cos(self.angle), sin(self.angle));
        (x * c + y * s).abs() < self.half[0] + margin
            && (-x * s + y * c).abs() < self.half[1] + margin
    }
}

fn bounds<const K: usize>(points: &[[f64; K]]) -> [f64; 4] {
    points
        .iter()
        .fold([f64::MAX, f64::MIN, f64::MAX, f64::MIN], |b, p| {
            [
                b[0].min(p[0]),
                b[1].max(p[0]),
                b[2].min(p[1]),
                b[3].max(p[1]),
            ]
        })
}

fn outside(p: Point, b: &[f64; 4], margin: f64) -> bool {
    p[0] < b[0] - margin || p[0] > b[1] + margin || p[1] < b[2] - margin || p[1] > b[3] + margin
}

/// Distance that keeps two buildings from touching, whichever way they face.
pub(super) fn reach(kind: BuildingKind) -> f64 {
    let (x, z) = kind.footprint();
    len(f64::from(x) * 0.5, f64::from(z) * 0.5)
}

/// A radius beyond which nothing is measured.
const FAR: f64 = 99.0;
pub(super) const HILL_RADIUS: f64 = 19.0;
pub(super) const HILL_HEIGHT: f64 = 3.8;

/// A map under construction. Whatever a recipe adds, it adds for every team.
pub(super) struct Draft {
    pub teams: usize,
    pub size: u32,
    /// Map size relative to Medium.
    pub scale: f64,
    /// Distance from the centre to a corner of the map.
    pub corner: f64,
    pub bases: Vec<Point>,
    pub ocean_base: bool,
    pub rivers: Vec<River>,
    pub water_bodies: Vec<WaterBodySpec>,
    pub bridges: Vec<Bridge>,
    pub fords: Vec<Ford>,
    pub roads: Vec<Road>,
    pub hills: Vec<Hill>,
    pub cliffs: Vec<CliffSpec>,
    /// Paved city squares and the direction they face.
    pub squares: Vec<(Point, f64)>,
    pub buildings: Vec<(BuildingKind, Point)>,
    pub building_reach: Vec<(usize, Reachability)>,
    pub fields: Vec<Field>,
    pub village_square: Option<f64>,
    /// Radius around each Oil Derrick kept clear of forest tiles.
    pub derrick_forest_clearance: f64,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Placing {
    /// Leaves out copies that fall off the map, which three teams cannot avoid on a square.
    pub loose: bool,
    /// Space between buildings, instead of the least the engine allows.
    pub gap: Option<f64>,
}

impl Draft {
    pub fn new(teams: u8, size: u32, base: Point) -> Self {
        let scale = f64::from(size) / 256.0;
        let mut d = Self {
            teams: usize::from(teams),
            size,
            scale,
            corner: 181.0 * scale,
            bases: Vec::new(),
            ocean_base: false,
            rivers: Vec::new(),
            water_bodies: Vec::new(),
            bridges: Vec::new(),
            fords: Vec::new(),
            roads: Vec::new(),
            hills: Vec::new(),
            cliffs: Vec::new(),
            squares: Vec::new(),
            buildings: Vec::new(),
            building_reach: Vec::new(),
            fields: Vec::new(),
            village_square: None,
            derrick_forest_clearance: 6.5,
        };
        d.bases = d.orbit(base);
        d
    }

    /// Angle between neighbouring teams.
    pub fn turn(&self) -> f64 {
        TAU / self.teams as f64
    }

    /// `p` as seen from team `i`. Exact for two and four teams.
    pub fn rotate(&self, i: usize, p: Point) -> Point {
        let [u, v] = p;
        match (self.teams, i) {
            (_, 0) => p,
            (2, _) | (4, 2) => [-u, -v],
            (4, 1) => [-v, u],
            (4, _) => [v, -u],
            _ => {
                let (c, s) = (cos(i as f64 * self.turn()), sin(i as f64 * self.turn()));
                [u * c - v * s, u * s + v * c]
            }
        }
    }

    /// `p` and its copies for the other teams.
    pub fn orbit(&self, p: Point) -> Vec<Point> {
        (0..self.teams).map(|i| self.rotate(i, p)).collect()
    }

    pub fn in_map(&self, p: Point, margin: f64) -> bool {
        p[0].abs() + p[1].abs() < self.corner - margin * 1.414
    }

    /// Distance from the centre to the map's edge in direction `a`.
    pub fn edge(&self, a: f64) -> f64 {
        self.corner / (cos(a).abs() + sin(a).abs())
    }

    pub fn add_road(&mut self, points: &[Point], half_width: f64, kind: RoadKind) {
        let points = if points.len() > 2 {
            smooth(points)
        } else {
            points.to_vec()
        };
        for i in 0..self.teams {
            let points = points.iter().map(|&p| self.rotate(i, p)).collect();
            self.push_road(points, half_width, kind, false);
        }
    }

    pub fn push_road(&mut self, points: Vec<Point>, half_width: f64, kind: RoadKind, spur: bool) {
        self.roads.push(Road {
            bounds: bounds(&points),
            points,
            half_width,
            kind,
            spur,
        });
    }

    pub fn push_river(&mut self, points: Vec<[f64; 3]>) {
        self.rivers.push(River {
            bounds: bounds(&points),
            points,
        });
    }

    pub fn add_river(&mut self, points: &[[f64; 3]]) {
        let points = smooth(points);
        for i in 0..self.teams {
            let turned = points.iter().map(|&[u, v, w]| {
                let [u, v] = self.rotate(i, [u, v]);
                [u, v, w]
            });
            self.push_river(turned.collect());
        }
    }

    pub fn add_bridge(&mut self, centre: Point, angle: f64, length: f64, width: f64) {
        self.add_bridge_ex(centre, angle, length, width, false, false);
    }

    pub fn add_bridge_ex(
        &mut self,
        centre: Point,
        angle: f64,
        length: f64,
        width: f64,
        infantry_only: bool,
        destructible: bool,
    ) {
        let half = polar(length * 0.5, angle);
        let (a, b) = (
            [centre[0] - half[0], centre[1] - half[1]],
            [centre[0] + half[0], centre[1] + half[1]],
        );
        for i in 0..self.teams {
            self.bridges.push(Bridge {
                a: self.rotate(i, a),
                b: self.rotate(i, b),
                width,
                infantry_only,
                destructible,
            });
        }
    }

    pub fn add_ford(&mut self, centre: Point, angle: f64, length: f64, width: f64) {
        let half = polar(length * 0.5, angle);
        let (a, b) = (
            [centre[0] - half[0], centre[1] - half[1]],
            [centre[0] + half[0], centre[1] + half[1]],
        );
        for i in 0..self.teams {
            self.fords.push(Ford {
                a: self.rotate(i, a),
                b: self.rotate(i, b),
                width,
            });
        }
    }

    #[allow(dead_code)]
    pub fn push_water_body(&mut self, spec: WaterBodySpec) {
        self.water_bodies.push(spec);
    }

    #[allow(dead_code)]
    pub fn add_water_body(&mut self, spec: WaterBodySpec) {
        for i in 0..self.teams {
            let turn = self.rotate(i, [1.0, 0.0]);
            let rot_ang = atan2(turn[1], turn[0]);
            if spec.polygon.len() >= 3 {
                let poly: Vec<Point> = spec.polygon.iter().map(|&pt| self.rotate(i, pt)).collect();
                self.water_bodies
                    .push(WaterBodySpec::polygon(poly, spec.is_island));
            } else {
                self.water_bodies.push(WaterBodySpec::ellipse(
                    self.rotate(i, spec.p),
                    spec.rx,
                    spec.rz,
                    spec.angle + rot_ang,
                    spec.is_island,
                ));
            }
        }
    }

    #[allow(dead_code)]
    pub fn push_cliff_spec(&mut self, spec: CliffSpec) {
        self.cliffs.push(spec);
    }

    pub fn add_cliff_spec(&mut self, spec: CliffSpec) {
        for i in 0..self.teams {
            let turn = self.rotate(i, [1.0, 0.0]);
            let rot_ang = atan2(turn[1], turn[0]);
            let rot_dir = |a: f64| {
                let d = self.rotate(i, [cos(a), sin(a)]);
                atan2(d[1], d[0])
            };
            self.cliffs.push(CliffSpec {
                p: self.rotate(i, spec.p),
                rx: spec.rx,
                rz: spec.rz,
                angle: spec.angle + rot_ang,
                top_height: spec.top_height,
                ramps: spec.ramps.iter().map(|&a| rot_dir(a)).collect(),
                polygon: spec.polygon.iter().map(|&pt| self.rotate(i, pt)).collect(),
                ramp_portals: spec
                    .ramp_portals
                    .iter()
                    .map(|&[x, y, hw]| {
                        let [rx, ry] = self.rotate(i, [x, y]);
                        [rx, ry, hw]
                    })
                    .collect(),
                allow_spawn: spec.allow_spawn,
                flat_top: spec.flat_top,
            });
        }
    }

    pub fn near_ford(&self, p: Point, along: f64, across: f64) -> bool {
        self.fords.iter().any(|f| {
            let l = dist(f.a, f.b);
            let (c, s) = ((f.b[0] - f.a[0]) / l, (f.b[1] - f.a[1]) / l);
            let (x, y) = (
                p[0] - (f.a[0] + f.b[0]) * 0.5,
                p[1] - (f.a[1] + f.b[1]) * 0.5,
            );
            (x * c + y * s).abs() < l * 0.5 + along
                && (-x * s + y * c).abs() < f.width * 0.5 + across
        })
    }

    pub fn add_hill(&mut self, p: Point, ramp: Point) {
        for i in 0..self.teams {
            self.hills.push(Hill {
                p: self.rotate(i, p),
                ramp: self.rotate(i, ramp),
            });
        }
    }

    pub fn base_distance(&self, p: Point) -> f64 {
        self.bases
            .iter()
            .map(|&b| dist(p, b))
            .fold(f64::MAX, f64::min)
    }

    pub fn hill_distance(&self, p: Point) -> f64 {
        self.hills
            .iter()
            .map(|h| dist(p, h.p))
            .fold(f64::MAX, f64::min)
    }

    /// Distance to the nearest shore, negative in the water.
    pub fn shore_distance(&self, p: Point) -> f64 {
        let mut best = if self.ocean_base { -FAR } else { FAR };
        if !self.ocean_base {
            for r in &self.rivers {
                if outside(p, &r.bounds, best + 14.0) {
                    continue;
                }
                for w in r.points.windows(2) {
                    let (d, t) = segment(p, [w[0][0], w[0][1]], [w[1][0], w[1][1]]);
                    best = best.min(d - (w[0][2] + (w[1][2] - w[0][2]) * t));
                }
            }
        }
        for wb in &self.water_bodies {
            if wb.is_island {
                if outside(p, &wb.bounds, (-best).max(0.0) + 1.0) {
                    continue;
                }
                best = best.max(-wb.signed_distance(p));
            } else {
                if outside(p, &wb.bounds, best.max(0.0) + 1.0) {
                    continue;
                }
                best = best.min(wb.signed_distance(p));
            }
        }
        best
    }

    /// Distance to the nearest road's edge, negative on the road.
    pub fn road_distance(&self, p: Point) -> f64 {
        let mut best = FAR;
        for r in &self.roads {
            if outside(p, &r.bounds, best + r.half_width) {
                continue;
            }
            for w in r.points.windows(2) {
                best = best.min(segment(p, w[0], w[1]).0 - r.half_width);
            }
        }
        best
    }

    /// Whether `p` is within these margins of a bridge, along and across it.
    pub fn near_bridge(&self, p: Point, along: f64, across: f64) -> bool {
        self.bridges.iter().any(|b| {
            let l = dist(b.a, b.b);
            let (c, s) = ((b.b[0] - b.a[0]) / l, (b.b[1] - b.a[1]) / l);
            let (x, y) = (
                p[0] - (b.a[0] + b.b[0]) * 0.5,
                p[1] - (b.a[1] + b.b[1]) * 0.5,
            );
            (x * c + y * s).abs() < l * 0.5 + along
                && (-x * s + y * c).abs() < b.width * 0.5 + across
        })
    }

    /// Whether `p` lies on the way up a hill.
    pub fn on_ramp(&self, p: Point) -> bool {
        self.hills.iter().any(|h| {
            let (x, y) = (p[0] - h.p[0], p[1] - h.p[1]);
            let along = x * h.ramp[0] + y * h.ramp[1];
            along > 0.0
                && along < 44.0
                && (x * h.ramp[1] - y * h.ramp[0]).abs() < 6.0 + along * 0.35
        })
    }

    /// Whether `p` is within `margin` of steep ground.
    fn near_cliff(&self, p: Point, margin: f64) -> bool {
        self.hills.iter().any(|h| {
            let d = dist(p, h.p);
            d > HILL_RADIUS * 0.68 - margin && d < HILL_RADIUS * 1.05 + margin
        }) || self.cliffs.iter().any(|c| {
            if c.flat_top {
                if c.polygon.len() >= 3 {
                    let sd = polygon_signed_distance(&c.polygon, p);
                    sd > -(4.5 * 0.4 + margin) && sd < 4.5 * 0.92 + margin
                } else {
                    let dx = p[0] - c.p[0];
                    let dy = p[1] - c.p[1];
                    let (co, si) = (cos(c.angle), sin(c.angle));
                    let lx = dx * co + dy * si;
                    let ly = -dx * si + dy * co;
                    let rx = c.rx.max(1.0);
                    let rz = c.rz.max(1.0);
                    let r_norm = len(lx / rx, ly / rz);
                    let r_min = rx.min(rz);
                    r_norm > 0.68 - margin / r_min && r_norm < 1.05 + margin / r_min
                }
            } else {
                let d = dist(p, c.p);
                let r = c.rx.max(c.rz);
                if c.allow_spawn {
                    d > r * 0.72 - margin && d < r * 1.15 + margin
                } else {
                    d < r * 1.12 + margin
                }
            }
        })
    }

    fn fits(&self, kind: BuildingKind, p: Point, gap: f64) -> bool {
        let r = reach(kind);
        self.in_map(p, 6.5)
            && self.base_distance(p) >= 27.0
            && self.shore_distance(p) > r + 2.6
            && self.road_distance(p) > r + 1.25
            && !self.near_bridge(p, r + 1.6, r + 1.6)
            && !self.near_ford(p, r + 1.6, r + 1.6)
            && !self.near_cliff(p, r + 1.0)
            && !self.on_ramp(p)
            && !self
                .buildings
                .iter()
                .any(|&(k, q)| dist(p, q) < r + reach(k) + gap)
    }

    /// Places a building for every team, if all copies fit the engine's rules.
    pub fn place(&mut self, kind: BuildingKind, p: Point, how: Placing) -> bool {
        self.place_with_reach(kind, p, how, Reachability::Tank)
    }

    /// Places a building with an optional [`Reachability`] override for every team copy.
    pub fn place_with_reach(
        &mut self,
        kind: BuildingKind,
        p: Point,
        how: Placing,
        reach_layer: Reachability,
    ) -> bool {
        let gap = how.gap.unwrap_or(1.7);
        // Exactly on the map's middle lines, a building and its opposite would snap to the same side
        let [mut x, mut y] = [p[0] - p[1], p[0] + p[1]];
        for c in [&mut x, &mut y] {
            if c.abs() < 1e-3 {
                *c = 1e-3;
            }
        }
        let p = [(x + y) * 0.5, (y - x) * 0.5];
        let mut orbit = self.orbit(p);
        if how.loose {
            orbit.retain(|&q| self.in_map(q, 6.5));
        }
        let apart = orbit
            .iter()
            .skip(1)
            .all(|&q| dist(q, orbit[0]) >= 2.0 * reach(kind) + gap);
        if orbit.is_empty() || !apart || !orbit.iter().all(|&q| self.fits(kind, q, gap)) {
            return false;
        }
        let base_idx = self.buildings.len();
        self.buildings.extend(orbit.into_iter().map(|q| (kind, q)));
        if reach_layer != Reachability::Tank {
            for idx in base_idx..self.buildings.len() {
                self.building_reach.push((idx, reach_layer));
            }
        }
        true
    }

    /// Whether every copy of a thing at `p` is `gap` away from the other copies and from `others`.
    pub fn apart(&self, others: &[Point], p: Point, gap: f64) -> bool {
        let orbit = self.orbit(p);
        orbit.iter().skip(1).all(|&q| dist(q, orbit[0]) >= gap)
            && orbit
                .iter()
                .all(|&q| others.iter().all(|&o| dist(o, q) >= gap))
    }

    /// Evenly random point at least `margin` inside the map.
    pub fn random_point(&self, rng: &mut Rng, margin: f64) -> Point {
        // The map is a square standing on its corner
        let r = (self.corner - margin * 1.4143).max(1.0);
        let (a, b) = (rng.range(-r, r), rng.range(-r, r));
        [(a + b) * 0.5, (a - b) * 0.5]
    }

    /// Up to `count` well separated random places for things that every team gets.
    pub fn spots(
        &self,
        rng: &mut Rng,
        count: usize,
        gap: f64,
        ok: impl Fn(Point) -> bool,
    ) -> Vec<Point> {
        let (mut found, mut all) = (Vec::new(), Vec::new());
        for _ in 0..20_000 {
            if found.len() == count {
                break;
            }
            let p = self.random_point(rng, 14.0);
            let orbit = self.orbit(p);
            if self.apart(&all, p, gap) && orbit.iter().all(|&q| self.in_map(q, 9.0) && ok(q)) {
                found.push(p);
                all.extend(orbit);
            }
        }
        found
    }

    /// Whether a building stands within `margin` of `p` on both axes.
    pub fn near_building(&self, p: Point, margin: f64) -> bool {
        self.buildings.iter().any(|&(_, b)| {
            // Measured along the map's edges, as footprints are
            let (x, y) = (p[0] - b[0], p[1] - b[1]);
            let k = std::f64::consts::FRAC_1_SQRT_2;
            let (dx, dz) = ((x - y).abs() * k, (x + y).abs() * k);
            dx < margin && dz < margin
        })
    }
}

/// Turns `(u, v)` into world coordinates, in one of eight orientations of the whole map.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub centre: f64,
    pub quarter_turns: u8,
    pub mirrored: bool,
}

impl Frame {
    /// World offset from the centre. Exactly symmetric: equal and opposite input gives equal and
    /// opposite output.
    fn offset(self, [u, v]: Point) -> Point {
        let k = std::f64::consts::FRAC_1_SQRT_2;
        let (mut x, mut z) = (k * (u - v), -k * (u + v));
        if self.mirrored {
            x = -x;
        }
        for _ in 0..self.quarter_turns {
            (x, z) = (-z, x);
        }
        [x, z]
    }

    pub fn point(self, p: Point) -> [f32; 2] {
        self.offset(p)
            .map(|d| (self.centre + (d / SNAP).round() * SNAP) as f32)
    }

    /// Like `point`, but never on a tile's edge, where rounding would favour one side of the map.
    pub fn building(self, p: Point) -> [f32; 2] {
        self.offset(p)
            .map(|d| (self.centre + ((d.abs() / SNAP).floor() + 0.5) * SNAP.copysign(d)) as f32)
    }

    pub fn angle(self, a: f64) -> f32 {
        let [x, z] = self.offset([cos(a), sin(a)]);
        atan2(z, x) as f32
    }

    /// Middle of a tile in `(u, v)`.
    pub fn tile(self, x: u32, z: u32) -> Point {
        let k = std::f64::consts::FRAC_1_SQRT_2;
        let (mut dx, mut dz) = (
            f64::from(x) + 0.5 - self.centre,
            f64::from(z) + 0.5 - self.centre,
        );
        for _ in 0..self.quarter_turns {
            (dx, dz) = (dz, -dx);
        }
        if self.mirrored {
            dx = -dx;
        }
        [k * (dx - dz), -k * (dx + dz)]
    }
}
