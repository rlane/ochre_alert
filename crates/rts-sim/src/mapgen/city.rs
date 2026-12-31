//! Urban Desert: a dense city with avenues, side streets, squares, and hills that carry one ramp each.
//!
//! Two and four teams share a street grid. Three teams get a hexagonal ring city, because a grid cannot
//! look the same from three sides.

use super::kit::*;
use super::{derricks_per_team, Recipe};
use crate::map_features::RoadKind;
use crate::types::{BuildingKind, MapId};

const AVENUE: f64 = 4.6;
const STREET: f64 = 2.6;
/// Streets stop this far from a hill or base.
const STREET_REACH: f64 = 26.95;
/// Block size the building patterns are drawn for.
const BLOCK: f64 = 32.0;
/// The engine holds 1,024 buildings, and a full lobby needs its share.
const MAX_BUILDINGS: usize = 540;

#[derive(Clone, Copy)]
struct Line {
    at: f64,
    avenue: bool,
    /// Left out, which joins the blocks on both sides.
    missing: bool,
}

/// Maps a block's own axes to the map.
type Axes = Box<dyn Fn(f64, f64) -> Point>;

struct Block {
    p: Point,
    axes: Axes,
    /// Size along its own axes.
    size: [f64; 2],
    /// Which way to push large buildings, away from an avenue.
    push: [f64; 2],
    angle: f64,
}

impl Block {
    /// Point given in units of a `BLOCK`-sized block.
    fn at(&self, x: f64, z: f64) -> Point {
        (self.axes)(x * self.size[0] / BLOCK, z * self.size[1] / BLOCK)
    }
}

/// Map position of a point on the street grid, which runs along the map's edges.
fn grid(x: f64, z: f64) -> Point {
    let k = std::f64::consts::FRAC_1_SQRT_2;
    [k * (x - z), -k * (x + z)]
}

/// Positions with random gaps from `first` until less than `margin` remains before `end`.
fn spaced(rng: &mut Rng, first: f64, end: f64) -> Vec<f64> {
    let mut out = vec![first];
    while end - out[out.len() - 1] > 44.0 {
        let last = out[out.len() - 1];
        let gaps: Vec<f64> = [28.0, 32.0, 32.0, 36.0, 40.0]
            .into_iter()
            .filter(|g| end - last - g >= 24.0)
            .collect();
        if gaps.is_empty() {
            break;
        }
        out.push(last + gaps[rng.index(gaps.len())]);
    }
    out
}

/// Four teams on the smallest map leave room for hills in one place only: on the middle streets, halfway
/// between two bases that stand in the corners.
fn tight(teams: usize, size: u32) -> bool {
    teams == 4 && size == 192
}

/// One direction of the street grid, the same on both sides of the centre.
fn grid_lines(dice: &Dice, name: &str, d: &Draft) -> Vec<Line> {
    let half = f64::from(d.size) * 0.5;
    let rng = &mut Rng::new(dice.structure, name);
    let central = tight(d.teams, d.size) || rng.unit() < 0.6;
    let first = if central {
        0.0
    } else {
        [16.0, 18.0][rng.index(2)]
    };
    let phase = rng.index(2);
    let drop = if dice.cautious {
        0.15
    } else {
        rng.range(0.0, 0.4)
    };
    let mut lines = Vec::new();
    let places = if tight(d.teams, d.size) {
        let hill = 60.0 + rng.index(4) as f64 * 1.5;
        vec![0.0, 28.0 + rng.index(5) as f64, hill]
    } else {
        spaced(rng, first, half)
    };
    for (i, at) in places.into_iter().enumerate() {
        let avenue = i % 2 == phase;
        let missing = !avenue && i > 0 && rng.unit() < drop;
        lines.push(Line {
            at,
            avenue,
            missing,
        });
        if at > 0.0 {
            lines.push(Line {
                at: -at,
                avenue,
                missing,
            });
        }
    }
    lines.sort_by(|a, b| a.at.total_cmp(&b.at));
    lines
}

fn standing(lines: &[Line]) -> Vec<f64> {
    lines.iter().filter(|l| !l.missing).map(|l| l.at).collect()
}

/// Draws a street along `f(t)`, leaving out hills and bases. Where a hill stops it, it goes back to the
/// last crossing. Avenues only stop for a hill or base standing right on them.
fn draw(
    d: &mut Draft,
    f: &dyn Fn(f64) -> Point,
    avenue: bool,
    (t0, t1): (f64, f64),
    crossings: &[f64],
) {
    #[derive(PartialEq, Clone, Copy)]
    enum Stop {
        Edge,
        Hill,
        Base,
    }
    let mut ts = vec![t0];
    let mut t = t0.floor() + 1.0;
    while t < t1 {
        ts.push(t);
        t += 1.0;
    }
    ts.push(t1);
    let struck = ts
        .iter()
        .any(|&t| d.hill_distance(f(t)) < 14.0 || d.base_distance(f(t)) < 14.0);
    let reach = if avenue && !struck { 0.0 } else { STREET_REACH };
    let stops: Vec<Option<Stop>> = ts
        .iter()
        .map(|&t| {
            let p = f(t);
            if !d.in_map(p, 0.9) {
                Some(Stop::Edge)
            } else if d.hill_distance(p) < reach {
                Some(Stop::Hill)
            } else if d.base_distance(p) < reach {
                Some(Stop::Base)
            } else {
                None
            }
        })
        .collect();
    let mut i = 0;
    while i < ts.len() {
        if stops[i].is_some() {
            i += 1;
            continue;
        }
        let mut j = i;
        while j + 1 < ts.len() && stops[j + 1].is_none() {
            j += 1;
        }
        let before = i.checked_sub(1).and_then(|k| stops[k]);
        let after = stops.get(j + 1).copied().flatten();
        let mut span = (Some(ts[i]), Some(ts[j]));
        if matches!(before, Some(Stop::Hill) | Some(Stop::Base)) {
            span.0 = crossings
                .iter()
                .copied()
                .filter(|&c| c >= ts[i] - 0.01)
                .reduce(f64::min);
        }
        if matches!(after, Some(Stop::Hill) | Some(Stop::Base)) {
            span.1 = crossings
                .iter()
                .copied()
                .filter(|&c| c <= ts[j] + 0.01)
                .reduce(f64::max);
        }
        // Short dead ends beside a base would only take away building ground
        let least = if before == Some(Stop::Base) || after == Some(Stop::Base) {
            19.0
        } else {
            8.0
        };
        if let (Some(a), Some(b)) = span {
            if b - a > least {
                let (half_width, kind) = if avenue {
                    (AVENUE, RoadKind::Highway)
                } else {
                    (STREET, RoadKind::UrbanStreet)
                };
                d.push_road(vec![f(a), f(b)], half_width, kind, false);
            }
        }
        i = j + 1;
    }
}

/// A hill and the ramp road from its top to a crossing. Returns the road for drawing after the streets.
fn add_hill(d: &mut Draft, p: Point, foot: Point, avenue: bool) -> (Point, Point, bool) {
    let l = dist(p, foot);
    let ramp = [(foot[0] - p[0]) / l, (foot[1] - p[1]) / l];
    d.add_hill(p, ramp);
    ([p[0] + ramp[0] * 6.0, p[1] + ramp[1] * 6.0], foot, avenue)
}

pub(super) fn recipe(dice: &Dice, teams: u8, size: u32) -> Result<Recipe, &'static str> {
    let scale = f64::from(size) / 256.0;
    let half = f64::from(size) / 2.0;
    let base = match teams {
        3 => polar(92.2 * scale, -PI / 2.0),
        _ => {
            let most = if tight(teams.into(), size) {
                0.06
            } else {
                PI / 4.0
            };
            let a = PI + dice.knob("base angle", -most, most);
            let room = (181.0 * scale - 54.0) / (cos(a).abs() + sin(a).abs());
            polar(room.min(scale * if teams == 2 { 117.7 } else { 115.9 }), a)
        }
    };
    let mut d = Draft::new(teams, size, base);
    let mut ramps = Vec::new();
    let mut blocks: Vec<Block> = Vec::new();
    if teams == 3 {
        ring_city(dice, &mut d, half, &mut ramps, &mut blocks)?;
    } else {
        grid_city(dice, &mut d, half, &mut ramps, &mut blocks)?;
    }
    for (a, b, avenue) in ramps {
        let (half_width, kind) = if avenue {
            (AVENUE, RoadKind::Highway)
        } else {
            (STREET, RoadKind::UrbanStreet)
        };
        d.add_road(&[a, b], half_width, kind);
    }
    let parks = furnish(dice, &mut d, blocks)?;
    let forest = move |d: &Draft, p: Point| {
        d.base_distance(p) > 28.0
            && d.road_distance(p) > 1.6
            && parks.iter().any(|(centre, angle, size)| {
                let (x, y) = (p[0] - centre[0], p[1] - centre[1]);
                let (c, s) = (cos(*angle), sin(*angle));
                let (x, y) = ((x * c + y * s).abs(), (-x * s + y * c).abs());
                // Paths cross in the middle of the park
                x < size[0] * 0.5 && y < size[1] * 0.5 && x > 2.5 && y > 2.5
            })
    };
    Ok(Recipe {
        draft: d,
        forest: Some(Box::new(forest)),
    })
}

type Ramp = (Point, Point, bool);

fn grid_city(
    dice: &Dice,
    d: &mut Draft,
    half: f64,
    ramps: &mut Vec<Ramp>,
    blocks: &mut Vec<Block>,
) -> Result<(), &'static str> {
    let mut xs = grid_lines(dice, "streets", d);
    let mut zs = if d.teams == 4 {
        xs.clone()
    } else {
        grid_lines(dice, "cross streets", d)
    };

    // Hills stand on crossings, with a ramp to a neighbouring crossing
    let mut rng = Rng::new(dice.structure, "hills");
    let orbits = if d.size >= 320 { 1 + rng.index(2) } else { 1 };
    let mut sites = Vec::new();
    for i in 0..xs.len() {
        for j in 0..zs.len() {
            for (di, dj) in [
                (0, 1),
                (1, 0),
                (1, 1),
                (1, -1),
                (0, -1),
                (-1, 0),
                (-1, -1),
                (-1, 1),
            ] {
                if let (Some(a), Some(b)) = (i.checked_add_signed(di), j.checked_add_signed(dj)) {
                    if a < xs.len() && b < zs.len() {
                        sites.push((i, j, a, b));
                    }
                }
            }
        }
    }
    rng.shuffle(&mut sites);
    let mut hills = 0;
    for (i, j, a, b) in sites {
        if hills == orbits {
            break;
        }
        let (p, foot) = (grid(xs[i].at, zs[j].at), grid(xs[a].at, zs[b].at));
        let tops: Vec<Point> = d.hills.iter().map(|h| h.p).collect();
        let feet_clear = d.orbit(p).iter().all(|&h| h == p || dist(h, foot) > 45.0);
        if !d.apart(&tops, p, 64.0)
            || !d.in_map(p, 30.0)
            || !d.in_map(foot, 6.0)
            || d.base_distance(p) < if tight(d.teams, d.size) { 50.0 } else { 58.0 }
            || d.base_distance(foot) < 34.0
            || tops.iter().any(|&h| dist(h, foot) < 45.0)
            || !feet_clear
        {
            continue;
        }
        let avenue = (i == a && xs[i].avenue) || (j == b && zs[j].avenue);
        ramps.push(add_hill(d, p, foot, avenue));
        // The crossing at the foot must exist, on every side of the map
        for at in [xs[a].at, zs[b].at] {
            for l in xs
                .iter_mut()
                .chain(zs.iter_mut())
                .filter(|l| l.at.abs() == at.abs())
            {
                l.missing = false;
            }
        }
        hills += 1;
    }
    if hills == 0 {
        return Err("no room for a hill");
    }

    let (cross_x, cross_z) = (standing(&xs), standing(&zs));
    let ends = (1.0 - half, half - 1.0);
    for avenue in [true, false] {
        for l in xs.iter().filter(|l| l.avenue == avenue && !l.missing) {
            draw(d, &|t| grid(l.at, t), avenue, ends, &cross_z);
        }
        for l in zs.iter().filter(|l| l.avenue == avenue && !l.missing) {
            draw(d, &|t| grid(t, l.at), avenue, ends, &cross_x);
        }
    }

    // Blocks between the lines, for one team's share
    let edge = Line {
        at: half,
        avenue: false,
        missing: false,
    };
    let bounded = |lines: &[Line]| {
        let mut all = vec![Line { at: -half, ..edge }];
        all.extend_from_slice(lines);
        all.push(edge);
        all
    };
    let push = |a: Line, b: Line| f64::from(u8::from(a.avenue)) - f64::from(u8::from(b.avenue));
    for x in bounded(&xs).windows(2) {
        for z in bounded(&zs).windows(2) {
            let (cx, cz) = ((x[0].at + x[1].at) * 0.5, (z[0].at + z[1].at) * 0.5);
            let mine = if d.teams == 2 {
                cz > 0.0 || (cz == 0.0 && cx > 0.0)
            } else {
                cx > 0.0 && cz >= 0.0
            };
            let size = [x[1].at - x[0].at, z[1].at - z[0].at];
            if cx == 0.0 && cz == 0.0 && size.iter().all(|&s| s >= BLOCK) {
                d.squares.push(([0.0, 0.0], -PI / 4.0));
            }
            if mine {
                blocks.push(Block {
                    p: grid(cx, cz),
                    axes: Box::new(move |a, b| grid(cx + a, cz + b)),
                    size,
                    push: [push(x[0], x[1]), push(z[0], z[1])],
                    angle: -PI / 4.0,
                });
            }
        }
    }
    Ok(())
}

fn ring_city(
    dice: &Dice,
    d: &mut Draft,
    half: f64,
    ramps: &mut Vec<Ramp>,
    blocks: &mut Vec<Block>,
) -> Result<(), &'static str> {
    let tan = libm::tan(PI / 6.0);
    let far = half * std::f64::consts::SQRT_2;
    let mut rng = Rng::new(dice.structure, "rings");
    let first = [30.0, 32.0, 34.0, 36.0][rng.index(4)];
    let phase = rng.index(2);
    let drop = if dice.cautious {
        0.1
    } else {
        rng.range(0.0, 0.35)
    };
    let mut rings: Vec<Line> = spaced(&mut rng, first, far)
        .into_iter()
        .enumerate()
        .map(|(i, at)| {
            let avenue = i % 2 != phase;
            Line {
                at,
                avenue,
                missing: i > 0 && !avenue && rng.unit() < drop,
            }
        })
        .collect();

    // Each team's share has two sides: one with its base, and one that it shares with a neighbour.
    // Streets lead outwards from both, at different places
    let turned = |side: usize, a: f64, c: f64| {
        let e = polar(1.0, -PI / 2.0 + side as f64 * PI / 3.0);
        [a * e[0] - c * e[1], a * e[1] + c * e[0]]
    };
    let mut radials: Vec<Vec<Line>> = Vec::new();
    for side in 0..2 {
        let first = if side == 1 || rng.unit() < 0.5 {
            0.0
        } else {
            [14.0, 16.0, 18.0][rng.index(3)]
        };
        let (up, down) = (spaced(&mut rng, first, far), spaced(&mut rng, first, far));
        let mut lines: Vec<Line> = up
            .into_iter()
            .chain(down.into_iter().skip(usize::from(first == 0.0)).map(|c| -c))
            .map(|at| Line {
                at,
                avenue: false,
                missing: at != 0.0 && rng.unit() < drop,
            })
            .collect();
        lines.sort_by(|a, b| a.at.total_cmp(&b.at));
        radials.push(lines);
    }

    // A hill between each pair of neighbours, where a ring crosses the middle street
    let mut sites = Vec::new();
    for i in 1..rings.len() {
        let p = turned(1, rings[i].at, 0.0);
        let clear = d
            .orbit(p)
            .iter()
            .all(|&q| d.in_map(q, 27.0) && d.base_distance(q) > 45.0);
        if clear && rings[i].at > 54.0 {
            sites.push((i, i - 1));
            if i + 1 < rings.len()
                && d.orbit(turned(1, rings[i + 1].at, 0.0))
                    .iter()
                    .all(|&q| d.in_map(q, 6.0))
            {
                sites.push((i, i + 1));
            }
        }
    }
    if sites.is_empty() {
        return Err("no room for a hill");
    }
    let (hill, foot) = sites[rng.index(sites.len())];
    rings[foot].missing = false;
    ramps.push(add_hill(
        d,
        turned(1, rings[hill].at, 0.0),
        turned(1, rings[foot].at, 0.0),
        false,
    ));

    let ring_crossings = standing(&rings);
    for team in 0..3 {
        for (side, lines) in radials.iter().enumerate() {
            let f = |a: f64, c: f64| turned(side + 2 * team, a, c);
            for r in rings.iter().filter(|r| !r.missing) {
                let reach = r.at * tan;
                let mut crossings: Vec<f64> = standing(lines)
                    .into_iter()
                    .filter(|c| c.abs() < reach)
                    .collect();
                crossings.extend([-reach, reach]);
                draw(d, &|t| f(r.at, t), r.avenue, (-reach, reach), &crossings);
            }
            for l in lines.iter().filter(|l| !l.missing) {
                if let Some(&start) = ring_crossings.iter().find(|&&a| a * tan >= l.at.abs()) {
                    draw(
                        d,
                        &|t| f(t, l.at),
                        false,
                        (start, far.ceil()),
                        &ring_crossings,
                    );
                }
            }
            let corner = polar(1.0, -PI / 3.0 + (side + 2 * team) as f64 * PI / 3.0);
            let k = 1.0 / cos(PI / 6.0);
            let crossings: Vec<f64> = ring_crossings.iter().map(|a| a * k).collect();
            draw(
                d,
                &|t| [corner[0] * t, corner[1] * t],
                true,
                (crossings[0], far.ceil()),
                &crossings,
            );
        }
    }

    for (side, lines) in radials.iter().enumerate() {
        for r in rings.windows(2) {
            for c in lines.windows(2) {
                let (ra, rc) = ((r[0].at + r[1].at) * 0.5, (c[0].at + c[1].at) * 0.5);
                let size = [r[1].at - r[0].at, c[1].at - c[0].at];
                if rc.abs() + size[1] * 0.25 < (ra - size[0] * 0.19) * tan {
                    blocks.push(Block {
                        p: turned(side, ra, rc),
                        axes: Box::new(move |x, z| turned(side, ra + x, rc + z)),
                        size,
                        push: [0.0, 0.0],
                        angle: -PI / 2.0 + side as f64 * PI / 3.0,
                    });
                }
            }
        }
    }
    d.squares.push(([0.0, 0.0], -PI / 2.0));
    Ok(())
}

type Park = (Point, f64, [f64; 2]);

/// Puts derricks, squares, parks, and buildings into the blocks. Returns the parks.
fn furnish(dice: &Dice, d: &mut Draft, blocks: Vec<Block>) -> Result<Vec<Park>, &'static str> {
    #[derive(Clone, Copy, PartialEq)]
    enum Use {
        Houses,
        Derrick,
        DerrickYard,
        Square,
        Park,
    }
    let three = d.teams == 3;
    let mut derricks = derricks_per_team(MapId::UrbanDesert, d.teams as u8, d.size);
    // The spare half of the derricks stand on squares, the rest in yards among houses
    let yards = derricks / 2;
    // Small cities have few open blocks, so there the hill between two teams holds a derrick
    if (d.size == 192 && d.teams > 2) || (d.size == 256 && three) {
        let h = &d.hills[0];
        let top = [h.p[0] - h.ramp[0] * 3.0, h.p[1] - h.ramp[1] * 3.0];
        if !d.place(BuildingKind::OilDerrick, top, Placing::default()) {
            return Err("no room for a derrick on the hill");
        }
        derricks -= 1;
    }
    let share = d.scale * d.scale / d.teams as f64;
    let mut squares = ((dice.knob("squares", 2.0, 12.0) * share).round() as usize).max(1);
    let min_parks = if d.size >= 256 { 2 } else { 1 };
    let mut parks = ((dice.knob("parks", 2.0, 7.0) * share).round() as usize).max(min_parks);
    let mut placed_parks = 0usize;
    let mut uses = vec![Use::Houses; blocks.len()];
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    let mut rng = dice.scatter("blocks");
    rng.shuffle(&mut order);
    let mut taken: Vec<Point> = d.squares.iter().map(|s| s.0).collect();
    // Well spread out if possible, closer together on small maps
    for (keep_out, gap) in [(42.0, 44.0), (36.0, 44.0), (32.0, 31.0), (30.0, 27.0)] {
        for &i in &order {
            let b = &blocks[i];
            let wide = b.size.iter().all(|&s| s >= 31.0);
            let need_park = placed_parks < min_parks && parks > 0;
            if uses[i] != Use::Houses
                || (derricks == 0 && !need_park && (gap < 44.0 || squares + parks == 0))
            {
                continue;
            }
            if !d.in_map(b.p, 13.0)
                || d.hill_distance(b.p) < keep_out
                || d.base_distance(b.p) < keep_out
                || !d.apart(&taken, b.p, gap)
                || d.on_ramp(b.p)
            {
                continue;
            }
            let outer_flank = len(b.p[0], b.p[1]) >= 42.0 * d.scale;
            if derricks > 0 {
                if !d.place(BuildingKind::OilDerrick, b.p, Placing::default()) {
                    continue;
                }
                uses[i] = if derricks <= yards {
                    Use::DerrickYard
                } else {
                    Use::Derrick
                };
                derricks -= 1;
            } else if need_park && (outer_flank || gap < 44.0) {
                uses[i] = Use::Park;
                parks -= 1;
                placed_parks += 1;
            } else if squares > 0 && wide && gap >= 44.0 {
                uses[i] = Use::Square;
                squares -= 1;
            } else if parks > 0 && gap >= 44.0 {
                uses[i] = Use::Park;
                parks -= 1;
                placed_parks += 1;
            } else {
                continue;
            }
            if wide && matches!(uses[i], Use::Square | Use::Derrick) {
                for (k, p) in d.orbit(b.p).into_iter().enumerate() {
                    // A third of a turn can carry a square near the edge off the map
                    if d.in_map(p, 16.0) {
                        d.squares.push((p, b.angle + k as f64 * d.turn()));
                    }
                }
            }
            taken.extend(d.orbit(b.p));
        }
    }
    if derricks > 0 {
        return Err("no block for a derrick");
    }

    use BuildingKind::{
        CivilianBlock as Flats, CivilianLarge as Large, CivilianSmall as Small,
        CivilianTower as Tower,
    };
    let how = Placing {
        loose: three,
        gap: None,
    };
    let paved: Vec<Point> = d.squares.iter().map(|s| s.0).collect();
    let fill = |d: &mut Draft, kind, p: Point, how| {
        d.buildings.len() + d.teams <= MAX_BUILDINGS
            && paved.iter().all(|&s| dist(s, p) >= 19.5)
            && d.place(kind, p, how)
    };
    if three {
        for j in 0..2 {
            fill(
                d,
                Tower,
                polar(21.5, -PI / 2.0 + f64::from(j) * PI / 3.0),
                Placing::default(),
            );
        }
    }
    let zone = (if d.scale > 1.0 {
        libm::pow(d.scale, 0.7)
    } else {
        d.scale
    }) * dice.knob("downtown", 0.7, 1.3);
    let (towers, flats) = (72.0 * zone, 104.0 * zone);
    let mut rng = dice.scatter("buildings");
    for (b, &used) in blocks.iter().zip(&uses) {
        match used {
            Use::Square | Use::Park | Use::Derrick => continue,
            Use::DerrickYard => {
                for (x, z) in [(-8.5, -8.5), (-8.5, 8.5), (8.5, -8.5), (8.5, 8.5)] {
                    fill(d, Small, b.at(x, z), how);
                }
                continue;
            }
            Use::Houses => {}
        }
        let r = len(b.p[0], b.p[1]);
        if r < towers {
            let ([px, pz], m) = (b.push, if rng.unit() < 0.5 { 1.0 } else { -1.0 });
            fill(d, Tower, b.at(px - 4.75, pz - 4.75 * m), how);
            fill(d, Tower, b.at(px + 4.75, pz + 4.75 * m), how);
            for q in [-1.0, 1.0] {
                let _ = fill(d, Flats, b.at(6.4 * q, -6.4 * q * m), how)
                    || fill(d, Large, b.at(6.4 * q, -6.4 * q * m), how)
                    || fill(d, Small, b.at(7.4 * q, -7.4 * q * m), how);
            }
            if d.hill_distance(b.p) < 24.0 {
                for i in 0..30 {
                    let p = b.at(rng.range(-9.0, 9.0), rng.range(-9.0, 9.0));
                    fill(d, if i < 12 { Large } else { Small }, p, how);
                }
            }
        } else if r < flats {
            for (x, z) in [(-5.8, -5.8), (-5.8, 5.8), (5.8, -5.8), (5.8, 5.8)] {
                let kind = if rng.unit() < 0.6 { Flats } else { Large };
                let _ =
                    fill(d, kind, b.at(x, z), how) || fill(d, Small, b.at(x * 1.2, z * 1.2), how);
            }
        } else {
            for i in [0, 1, 2, 3, 5, 6, 7, 8] {
                let (x, z) = (f64::from(i / 3 - 1) * 7.6, f64::from(i % 3 - 1) * 7.6);
                let kind = if rng.unit() < 0.3 { Large } else { Small };
                let p = b.at(x + rng.range(-0.5, 0.5), z + rng.range(-0.5, 0.5));
                if rng.unit() < 0.96 {
                    fill(d, kind, p, how);
                }
            }
        }
    }
    let parks: Vec<Park> = blocks
        .iter()
        .zip(&uses)
        .filter(|(_, &u)| u == Use::Park)
        .flat_map(|(b, _)| {
            let turn = d.turn();
            d.orbit(b.p)
                .into_iter()
                .enumerate()
                .map(move |(k, p)| (p, b.angle + k as f64 * turn, b.size))
        })
        .collect();
    if three {
        // The ring city has wedges beside its radial avenues that hold no whole block
        let how = Placing {
            loose: true,
            gap: Some(3.4),
        }; // A Tank fits between them
        for _ in 0..(4000.0 * d.scale * d.scale) as usize {
            if d.buildings.len() >= MAX_BUILDINGS {
                break;
            }
            let a = -PI / 2.0 + rng.range(-PI / 3.0, PI / 3.0);
            let p = polar(d.corner * rng.unit().sqrt(), a);
            let (r, k) = (len(p[0], p[1]), rng.unit());
            let kind = match () {
                () if r < towers => {
                    if k < 0.4 {
                        Flats
                    } else if k < 0.8 {
                        Large
                    } else {
                        Small
                    }
                }
                () if r < flats => {
                    if k < 0.5 {
                        Large
                    } else {
                        Small
                    }
                }
                () => Small,
            };
            let in_park = parks
                .iter()
                .any(|(c, _, size)| dist(*c, p) < size[0].max(size[1]) * 0.75 + 4.0);
            if !in_park {
                fill(d, kind, p, how);
            }
        }
    }
    Ok(parks)
}
