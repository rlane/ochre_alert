//! Alpine Village: a round village, a river, and dense forest with lanes between the trees.

use super::kit::*;
use super::{derricks_per_team, Recipe};
use crate::map_features::RoadKind;
use crate::types::{BuildingKind, MapId};

#[derive(Clone, Copy, PartialEq)]
enum Water {
    /// A moat around the village, with a river arm between each pair of neighbours.
    MoatAndArms,
    Moat,
    /// River arms that end at an open village.
    Arms,
}

pub(super) fn recipe(dice: &Dice, teams: u8, size: u32) -> Result<Recipe, &'static str> {
    let two = teams == 2;
    let scale = f64::from(size) / 256.0;
    let growth = libm::pow(scale, if scale < 1.0 { 0.45 } else { 0.85 });

    // Bases, and the village between them. Three teams have to stay clear of the map's corners
    let base_angle = match teams {
        3 => -PI / 2.0,
        _ => PI + dice.knob("base angle", -PI / 4.0, PI / 4.0),
    };
    let corner = 181.0 * scale;
    let room = (corner - 54.0) / (cos(base_angle).abs() + sin(base_angle).abs());
    let far = scale
        * match teams {
            2 => 117.7,
            3 => 92.2,
            _ => 115.9,
        };
    let base_r = room.min(far);
    let base = polar(base_r, base_angle);
    let mut d = Draft::new(teams, size, base);
    let turn = d.turn();

    let water = match dice.knob("water", 0.0, 1.0) {
        x if x < 0.6 => Water::MoatAndArms,
        x if x < 0.8 => Water::Moat,
        _ => Water::Arms,
    };
    let raw_village = growth * dice.knob("village", 0.85, 1.15) * if two { 47.0 } else { 41.5 };
    let moat = water != Water::Arms;
    // Keep the moat water and shoreline clear of `sculpt_ground`'s spawn dry-circle clamp
    // (radius 21 on 192 maps, 28 on larger maps) so a spawn never cuts the stream in two.
    let spawn_dry_r = if size <= 192 { 21.0 } else { 28.0 };
    let village = if moat {
        raw_village.min(base_r - spawn_dry_r - 4.6 - 2.5)
    } else {
        raw_village
    };
    if moat {
        let ring = (0..=72).map(|i| {
            let [u, v] = polar(village, f64::from(i) / 72.0 * TAU);
            [u, v, 4.6]
        });
        d.push_river(ring.collect());
    }

    // River arms and their bridges. Larger maps have a second bridge further out
    let arm = base_angle + turn * 0.5 + dice.knob("arm angle", -0.14, 0.14);
    let near = village + dice.knob("bridge distance", 31.0, 46.0) * scale;
    let edge = d
        .edge(arm)
        .max(d.edge(arm + turn))
        .max(d.edge(arm + 2.0 * turn));
    let crossings = if scale > 1.0 {
        vec![near, near + (d.edge(arm) - near) * 0.55]
    } else {
        vec![near]
    };
    let on_arm = |along: f64, across: f64| {
        let ([c, s], [x, y]) = (polar(1.0, arm), [along, across]);
        [x * c - y * s, x * s + y * c]
    };
    if water != Water::Moat {
        let (w1, w2) = (
            dice.knob("bend 1", -8.0, 8.0),
            dice.knob("bend 2", -8.0, 8.0),
        );
        let mut course = vec![
            [village, 0.0, 4.6],
            [village + 18.0 * scale, w1, 4.8],
            [near, 0.0, 4.6],
        ];
        if let [_, second] = crossings[..] {
            course.push([(near + second) * 0.5, w2, 5.0]);
            course.push([second, 0.0, 4.6]);
            course.push([second + (edge - second).max(24.0) * 0.6, -w1 * 0.5, 5.0]);
        } else {
            course.push([village + 58.0 * scale, w2, 5.0]);
            course.push([village + 90.0 * scale, w1 * 0.4, 5.0]);
        }
        course.push([200.0 * scale, 0.0, 5.0]);
        let course: Vec<_> = course
            .into_iter()
            .map(|[x, y, w]| {
                let [u, v] = on_arm(x, y);
                [u, v, w]
            })
            .collect();
        d.add_river(&course);
        for &c in &crossings {
            d.add_bridge(on_arm(c, 0.0), arm + PI / 2.0, 19.0, 10.0);
        }
    }

    // Ways into the village: two for each of two teams, otherwise one each
    let spread = dice.knob("entrance spread", 0.42, 0.85);
    let entrances = if two {
        vec![-spread, spread]
    } else {
        vec![0.0]
    };
    let ring_share = dice.knob("ring road", 0.42, 0.6);
    // Where the inner bridge's roads leave: the base, or in front of the village gate on that side
    let mut starts = [base; 2];
    for (i, &e) in entrances.iter().enumerate() {
        let a = base_angle + e;
        let (gate, outside, inside) = (
            polar(village, a),
            polar(village + 15.0, a),
            polar(village - 13.0, a),
        );
        if moat {
            d.add_bridge(gate, a, 18.0, 10.0);
        }
        // On small maps the bridge is so close to the base that a bend would look like a kink
        let way = dist(base, outside);
        let mut points = vec![base];
        if way > 30.0 {
            let side = polar(way * 0.09, base_angle + PI / 2.0);
            let halfway = lerp(base, outside, 0.45);
            points.push([
                halfway[0] + side[0] * e.signum(),
                halfway[1] + side[1] * e.signum(),
            ]);
            if two {
                starts[i] = outside;
            }
        }
        if way > 12.0 {
            points.push(outside);
        }
        // Without a bridge between them, the track runs on under the paving, or a gap shows
        points.push(if moat { gate } else { polar(village - 4.0, a) });
        d.add_road(&points, 3.0, RoadKind::DirtTrack);
        d.add_road(&[gate, inside], 3.2, RoadKind::BrickStreet);
        d.add_road(
            &[inside, polar((village - 13.0) * 0.2, a)],
            2.6,
            RoadKind::BrickStreet,
        );
    }
    let ring = (0..=48).map(|i| polar(village * ring_share, f64::from(i) / 48.0 * TAU));
    d.push_road(ring.collect(), 2.6, RoadKind::BrickStreet, false);

    // Outer roads from base to base, over the river arms
    let bow = dice.knob("outer road", 0.86, 1.2);
    for (i, &c) in crossings.iter().enumerate() {
        // The road to the outer bridge swings out, or it would run beside the other one
        let bow = bow + i as f64 * 0.25;
        // The village roads of two teams head for the inner bridge too. A road that left the base beside
        // one would follow it most of the way, so it branches off where the other turns to the gate
        let [before_arm, after_arm] = if i == 0 {
            [starts[1], starts[0]]
        } else {
            [base; 2]
        };
        let (from, to) = (before_arm, d.rotate(1, after_arm));
        let bow = if from == base { bow } else { bow.max(1.0) };
        let bow_out = |a: Point, b: Point| [(a[0] + b[0]) * 0.5 * bow, (a[1] + b[1]) * 0.5 * bow];
        if water == Water::Moat {
            // No bridge to line up with
            let middle = on_arm(c, 0.0);
            d.add_road(
                &[from, bow_out(from, middle), middle, bow_out(to, middle), to],
                3.0,
                RoadKind::DirtTrack,
            );
            continue;
        }
        let (before, middle, after) = (on_arm(c, -15.0), on_arm(c, 0.0), on_arm(c, 15.0));
        // Smooth only the outer curved legs so the approach stays dead-straight across the bridge.
        let mut pts = smooth(&[from, bow_out(from, before), before]);
        pts.push(middle);
        pts.extend(smooth(&[after, bow_out(to, after), to]));
        for t in 0..d.teams {
            let rotated = pts.iter().map(|&p| d.rotate(t, p)).collect();
            d.push_road(rotated, 3.0, RoadKind::DirtTrack, false);
        }
    }
    let square = (if two { 9.0 } else { 8.0 }) * if scale < 1.0 { 0.8 } else { scale.sqrt() };
    d.village_square = Some(square);

    // Derricks stand in clearings beside a track to the nearest road
    let count = derricks_per_team(MapId::AlpineVillage, teams, size);
    let spots = d.spots(&mut dice.scatter("derricks"), count, 34.0, |p| {
        let (to_base, to_road) = (d.base_distance(p), d.road_distance(p));
        len(p[0], p[1]) > village + 12.0
            && d.shore_distance(p) > 9.0
            && (44.0..100.0).contains(&to_base)
            && (8.6..22.6).contains(&to_road)
    });
    if spots.len() < count {
        return Err("no room for the derricks");
    }
    for &p in &spots {
        let joins = d
            .roads
            .iter()
            .filter(|r| r.kind == RoadKind::DirtTrack && !r.spur)
            .flat_map(|r| &r.points);
        let q = *joins
            .min_by(|a, b| dist(**a, p).total_cmp(&dist(**b, p)))
            .ok_or("no road")?;
        let (x, y) = (q[0] - p[0], q[1] - p[1]);
        let middle = [
            (p[0] + q[0]) * 0.5 + y * 0.14,
            (p[1] + q[1]) * 0.5 - x * 0.14,
        ];
        let start = lerp(p, middle, 7.4 / dist(p, middle));
        let track = smooth(&[start, middle, q]);
        for i in 0..d.teams {
            let copy = track.iter().map(|&t| d.rotate(i, t)).collect();
            d.push_road(copy, 2.2, RoadKind::DirtTrack, true);
            d.buildings.push((BuildingKind::OilDerrick, d.rotate(i, p)));
        }
    }

    // Houses
    let mut rng = dice.scatter("houses");
    let houses = (if two {
        14.0
    } else if teams == 3 {
        9.0
    } else {
        7.0
    }) * scale
        * scale
        * dice.knob("house count", 0.7, 1.5);
    let large = ((if two { 4.0 } else { 2.0 }) * scale).round() as usize;
    let mut built = 0;
    for _ in 0..6000 {
        if built >= houses.round() as usize {
            break;
        }
        let p = [rng.range(-village, village), rng.range(-village, village)];
        let r = len(p[0], p[1]);
        let kind = if built < large {
            BuildingKind::CivilianLarge
        } else {
            BuildingKind::CivilianSmall
        };
        if r < village - 9.0 && r > square + 3.0 && d.place(kind, p, Placing::default()) {
            built += 1;
        }
    }

    // Forest: blobs that grow until they almost meet, which leaves lanes between them
    let lane = dice.knob("forest lanes", 4.2, 7.5);
    let mut rng = dice.scatter("forest");
    let mut blobs: Vec<Blob> = Vec::new();
    for _ in 0..(9000.0 * scale * scale) as usize {
        let (p, r, phase) = (
            d.random_point(&mut rng, 2.0),
            rng.range(10.0, 17.0),
            rng.range(0.0, TAU),
        );
        if d.apart(&[], p, r * 2.0 + 6.0)
            && !blobs.iter().any(|b| dist(b.p, p) < (b.r + r) * 0.93 + 2.0)
        {
            for i in 0..d.teams {
                blobs.push(Blob {
                    p: d.rotate(i, p),
                    r,
                    phase: phase - i as f64 * turn,
                });
            }
        }
    }
    let derricks: Vec<Point> = spots.iter().flat_map(|&p| d.orbit(p)).collect();
    let forest = move |d: &Draft, p: Point| {
        if len(p[0], p[1]) < village
            || d.base_distance(p) < 28.0
            || derricks.iter().any(|&q| dist(p, q) < 8.5)
            || d.road_distance(p) < 1.6
            || d.shore_distance(p) < 2.8
            || d.near_bridge(p, 6.0, 3.0)
        {
            return false;
        }
        let (mut first, mut second) = (FAR_BLOB, FAR_BLOB);
        for b in &blobs {
            let (x, y) = (p[0] - b.p[0], p[1] - b.p[1]);
            if x.abs() > 32.0 || y.abs() > 32.0 {
                continue;
            }
            let a = atan2(y, x) + b.phase;
            let e = len(x, y) - b.r * (1.32 + 0.13 * sin(3.0 * a) + 0.08 * cos(5.0 * a));
            if e < first {
                (first, second) = (e, first);
            } else {
                second = second.min(e);
            }
        }
        first < 0.0 && second - first > lane
    };
    Ok(Recipe {
        draft: d,
        forest: Some(Box::new(forest)),
    })
}

const FAR_BLOB: f64 = 99.0;

struct Blob {
    p: Point,
    r: f64,
    phase: f64,
}
