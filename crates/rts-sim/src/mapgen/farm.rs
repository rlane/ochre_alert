//! Farmland: open country with lanes, fields, ponds, woods, and farmsteads.

use super::kit::*;
use super::{derricks_per_team, Recipe};
use crate::map_features::{CropKind, RoadKind};
use crate::types::{BuildingKind, MapId};

struct Wood {
    p: Point,
    r: f64,
    turned: f64,
}

pub(super) fn recipe(dice: &Dice, teams: u8, size: u32) -> Result<Recipe, &'static str> {
    let scale = f64::from(size) / 256.0;
    let base_angle = match teams {
        3 => -PI / 2.0,
        _ => PI + dice.knob("base angle", -PI / 4.0, PI / 4.0),
    };
    let far: f64 = match teams {
        2 => 117.7,
        3 => 92.2,
        _ => 115.9,
    };
    let room = (181.0 - 54.0 / scale) / (cos(base_angle).abs() + sin(base_angle).abs());
    let base_r = far.min(room);
    // Polar coordinates relative to the first base, in Medium tiles
    let at = |r: f64, a: f64| polar(r * scale, base_angle + a);
    let base = at(base_r, 0.0);
    let mut d = Draft::new(teams, size, base);
    let turn = d.turn();
    let half = turn * 0.5;

    // Roads: a ring from base to base, usually with a star through the centre and often an inner ring
    let ring = dice.knob("ring road", 0.72, 1.12)
        * match teams {
            2 => 74.3,
            3 => 78.0,
            _ => 88.0,
        };
    let bend = |name: &str| dice.knob(name, -0.24, 0.24);
    let (b1, b2, b3) = (bend("bend 1"), bend("bend 2"), bend("bend 3"));
    let star = dice.chance("star", 0.8);
    if star {
        d.add_road(
            &[
                base,
                at(base_r * 0.72, b1),
                at(base_r * 0.45, b2),
                at(base_r * 0.2, b3 * 3.0),
                [0.0, 0.0],
            ],
            3.4,
            RoadKind::DirtTrack,
        );
    }
    let stream = dice.chance("stream", 0.4);
    let middle = at(ring, half);
    let q1 = at(
        (base_r + ring) * 0.52,
        half * dice.knob("ring bend 1", 0.25, 0.6),
    );
    let q2 = at(
        (base_r + ring) * 0.5,
        half * dice.knob("ring bend 2", 1.35, 1.75),
    );
    let next = d.rotate(1, base);
    if stream {
        // A stream from the edge of the map towards the centre, bridged where the ring road crosses it
        let along = base_angle + half;
        let (out, across) = (polar(1.0, along), polar(1.0, along + PI / 2.0));
        let on = |r: f64, side: f64| [out[0] * r + across[0] * side, out[1] * r + across[1] * side];
        let (r, wiggle) = (ring * scale, dice.knob("stream bend", -9.0, 9.0));
        let source = r * dice.knob("stream source", 0.45, 0.65);
        let end = 200.0 * scale;
        let point = |r: f64, side: f64, w: f64| {
            let [u, v] = on(r, side);
            [u, v, w]
        };
        d.add_river(&[
            point(source, wiggle * 0.5, 3.2),
            point((source + r) * 0.5, -wiggle * 0.4, 4.4),
            point(r, 0.0, 4.6),
            point(r + (end - r) * 0.25, wiggle, 4.8),
            point(r + (end - r) * 0.55, -wiggle, 5.0),
            point(end, 0.0, 5.0),
        ]);
        d.add_bridge(middle, along + PI / 2.0, 19.0, 10.0);
        d.add_road(&[base, q1, on(r, -15.0), middle], 2.8, RoadKind::DirtTrack);
        d.add_road(&[middle, on(r, 15.0), q2, next], 2.8, RoadKind::DirtTrack);
    } else {
        d.add_road(&[base, q1, middle, q2, next], 2.8, RoadKind::DirtTrack);
        if dice.chance("lane to the edge", 0.67) {
            let edge = d.edge(base_angle + half) / scale;
            d.add_road(
                &[
                    middle,
                    at((ring + edge) * 0.5, half * 0.94),
                    at(edge * 0.985, half),
                ],
                2.4,
                RoadKind::DirtTrack,
            );
        }
    }
    if star && !stream && dice.chance("inner ring", 0.5) {
        let r = [0.45, 0.42, 0.5, 0.45].map(|r| r * base_r);
        d.add_road(
            &[
                at(r[0], b2),
                at(r[1], half * 0.6),
                at(r[2], half * 1.3),
                at(r[3], turn + b2),
            ],
            2.4,
            RoadKind::DirtTrack,
        );
    }

    let area = scale * scale / f64::from(teams);
    let per_team = |count: f64| ((count * area).round() as usize).max(1);

    // Sometimes a plateau with one way up
    if dice.chance("plateau", 0.4) {
        let mut rng = dice.scatter("plateau");
        for _ in 0..400 {
            let p = d.random_point(&mut rng, 30.0);
            let a = rng.range(0.0, TAU);
            let foot = polar(34.0, a);
            let foot = [p[0] + foot[0], p[1] + foot[1]];
            let clear = |q: Point, m: f64| {
                d.road_distance(q) > m && d.shore_distance(q) > m && d.base_distance(q) > m + 38.0
            };
            if d.apart(&[], p, 70.0)
                && d.orbit(p).iter().all(|&q| d.in_map(q, 30.0))
                && clear(p, 25.0)
                && clear(foot, 4.0)
            {
                d.add_hill(p, polar(1.0, a));
                break;
            }
        }
    }

    // Ponds
    let mut rng = dice.scatter("ponds");
    let mut ponds: Vec<Point> = Vec::new();
    let wanted = per_team(dice.knob("ponds", 1.0, if stream { 5.0 } else { 11.0 }));
    for _ in 0..4000 {
        if ponds.len() >= wanted * d.teams {
            break;
        }
        let (p, a) = (d.random_point(&mut rng, 20.0), rng.range(0.0, TAU));
        let w = if (ponds.len() / d.teams).is_multiple_of(3) {
            rng.range(9.0, 11.0)
        } else {
            rng.range(6.0, 8.0)
        };
        let l = w * rng.range(0.9, 1.5);
        let point = |t: f64, side: f64, w: f64| {
            [
                p[0] + cos(a) * t - sin(a) * side,
                p[1] + sin(a) * t + cos(a) * side,
                w,
            ]
        };
        let pond = [
            point(-l, 0.0, w * 0.55),
            point(-l * 0.3, 2.0, w),
            point(l * 0.5, -1.0, w),
            point(l * 1.2, 1.0, w * 0.6),
        ];
        let blocked = smooth(&pond).iter().any(|&[u, v, w]| {
            let q = [u, v];
            d.road_distance(q) < w + 1.0
                || d.base_distance(q) < w + 34.0
                || d.hill_distance(q) < w + 32.0
                || d.shore_distance(q) < w + 14.0
                || d.on_ramp(q)
        });
        if d.apart(&ponds, p, 52.0) && !blocked {
            ponds.extend(d.orbit(p));
            d.add_river(&pond);
        }
    }

    let count = derricks_per_team(MapId::Farmland, teams, size);
    let gap = if teams == 3 { 32.0 } else { 38.0 };
    let spots = d.spots(&mut dice.scatter("derricks"), count, gap, |p| {
        d.shore_distance(p) > 7.0
            && (42.0..105.0).contains(&d.base_distance(p))
            && d.road_distance(p) > 4.6
            && d.hill_distance(p) > 27.0
    });
    if spots.len() < count
        || !spots
            .iter()
            .all(|&p| d.place(BuildingKind::OilDerrick, p, Placing::default()))
    {
        return Err("no room for the derricks");
    }

    // Farmsteads along the lanes, then lone houses
    let mut rng = dice.scatter("farms");
    let mut farms: Vec<Point> = Vec::new();
    let wanted = per_team(dice.knob("farms", 6.0, 16.0));
    for _ in 0..3000 {
        if farms.len() >= wanted * d.teams {
            break;
        }
        let p = d.random_point(&mut rng, 16.0);
        if d.road_distance(p) > 22.6
            || !d.apart(&farms, p, 32.0)
            || !d.place(BuildingKind::CivilianLarge, p, Placing::default())
        {
            continue;
        }
        farms.extend(d.orbit(p));
        for (u, v) in [(8.0, 4.0), (-4.0, -9.0), (4.0, 10.0)]
            .into_iter()
            .take(2 + rng.index(2))
        {
            d.place(
                BuildingKind::CivilianSmall,
                [p[0] + u, p[1] + v],
                Placing::default(),
            );
        }
    }
    let mut lone = 0;
    for _ in 0..3000 {
        if lone >= per_team(18.0) {
            break;
        }
        let p = d.random_point(&mut rng, 8.0);
        lone += usize::from(d.place(BuildingKind::CivilianSmall, p, Placing::default()));
    }

    // Woods
    let mut rng = dice.scatter("woods");
    let mut woods: Vec<Wood> = Vec::new();
    let wanted = per_team(dice.knob("woods", 8.0, 34.0));
    for _ in 0..4000 {
        if woods.len() >= wanted * d.teams {
            break;
        }
        let (p, r) = (d.random_point(&mut rng, 4.0), rng.range(6.5, 12.0));
        if d.apart(&[], p, r * 2.0 + 10.0)
            && !woods.iter().any(|w| dist(w.p, p) < w.r + r + 12.0)
            && d.base_distance(p) >= 30.0 + r
            && d.shore_distance(p) >= r
            && d.hill_distance(p) >= r + 27.0
            && !d.on_ramp(p)
            && !d.buildings.iter().any(|&(_, b)| dist(b, p) < r + 4.0)
        {
            for i in 0..d.teams {
                woods.push(Wood {
                    p: d.rotate(i, p),
                    r,
                    turned: i as f64 * turn,
                });
            }
        }
    }
    let forest = move |d: &Draft, p: Point| {
        let Some(w) = woods.iter().find(|w| dist(w.p, p) < w.r * 1.3) else {
            return false;
        };
        let a = atan2(p[1] - w.p[1], p[0] - w.p[0]) - w.turned;
        dist(w.p, p) < w.r * (1.0 + 0.16 * sin(3.0 * a + w.r) + 0.1 * cos(5.0 * a))
            && d.base_distance(p) >= 27.0
            && d.road_distance(p) >= 1.6
            && d.shore_distance(p) >= 2.3
            && !d.near_building(p, 6.0)
    };

    // Fields
    let mut rng = dice.scatter("fields");
    let wanted = per_team(dice.knob("fields", 20.0, 50.0));
    for _ in 0..4000 {
        if d.fields.len() >= wanted * d.teams {
            break;
        }
        let p = d.random_point(&mut rng, 2.0);
        let half = [rng.range(11.2, 20.0), rng.range(8.2, 13.1)];
        let kind = if (d.fields.len() / d.teams) % 5 % 2 == 1 {
            CropKind::Corn
        } else {
            CropKind::Grain
        };
        let field = Field {
            p,
            half,
            angle: rng.range(-PI / 2.0, PI / 2.0),
            kind,
        };
        let copies: Vec<Field> = (0..d.teams)
            .map(|i| Field {
                p: d.rotate(i, p),
                angle: field.angle + i as f64 * turn,
                ..field
            })
            .collect();
        let (c, s) = (cos(field.angle), sin(field.angle));
        let samples: Vec<Point> = (0..81)
            .map(|i| {
                let (a, b) = (f64::from(i % 9) / 4.0 - 1.0, f64::from(i / 9) / 4.0 - 1.0);
                let (a, b) = (a * half[0], b * half[1]);
                [p[0] + a * c - b * s, p[1] + a * s + b * c]
            })
            .collect();
        let overlaps = samples.iter().any(|&q| {
            d.fields
                .iter()
                .chain(&copies[1..])
                .any(|f| f.contains(q, 4.0))
                || d.hill_distance(q) < 26.0
        });
        let good = samples
            .iter()
            .filter(|&&q| d.in_map(q, 0.0) && field_ground(&d, q) && !forest(&d, q))
            .count();
        if !overlaps && good * 100 >= samples.len() * 72 {
            d.fields.extend(copies);
        }
    }
    Ok(Recipe {
        draft: d,
        forest: Some(Box::new(forest)),
    })
}

/// Whether crops can grow at `p`. Woods are left out separately.
pub(super) fn field_ground(d: &Draft, p: Point) -> bool {
    d.base_distance(p) >= 27.0
        && d.road_distance(p) >= 1.0
        && d.shore_distance(p) >= 4.0
        && !d.near_building(p, 5.0)
}
