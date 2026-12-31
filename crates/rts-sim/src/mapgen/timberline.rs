//! Timberline: a wide base-to-base deep-pine Infantry stealth corridor across shallow river
//! fords and a destructible timber footbridge, flanked by paved highways with straight, aligned
//! destructible tank bridges and forest-locked Infantry derricks.

use super::kit::*;
use super::{derricks_per_team, Recipe};
use crate::map_features::RoadKind;
use crate::map_layout::Reachability;
use crate::types::{BuildingKind, MapId};

fn oval_oct_polygon(center: Point, rx: f64, rz: f64, angle: f64) -> Vec<Point> {
    let (c, s) = (cos(angle), sin(angle));
    (0..8)
        .map(|k| {
            let a = (f64::from(k) + 0.5) * TAU / 8.0;
            let lx = cos(a) * rx;
            let lz = sin(a) * rz;
            [center[0] + lx * c - lz * s, center[1] + lx * s + lz * c]
        })
        .collect()
}

fn cubic_bezier(a: Point, b: Point, c: Point, d: Point, steps: usize) -> Vec<Point> {
    (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            let u = 1.0 - t;
            let w0 = u * u * u;
            let w1 = 3.0 * u * u * t;
            let w2 = 3.0 * u * t * t;
            let w3 = t * t * t;
            [
                w0 * a[0] + w1 * b[0] + w2 * c[0] + w3 * d[0],
                w0 * a[1] + w1 * b[1] + w2 * c[1] + w3 * d[1],
            ]
        })
        .collect()
}

pub(super) fn recipe(dice: &Dice, teams: u8, size: u32) -> Result<Recipe, &'static str> {
    let two = teams == 2;
    let scale = f64::from(size) / 256.0;
    let growth = libm::pow(scale, if scale < 1.0 { 0.72 } else { 0.90 });

    let base_angle = match teams {
        3 => -PI / 2.0,
        _ => PI + dice.knob("base angle", -PI / 10.0, PI / 10.0),
    };
    let far = scale
        * match teams {
            2 => 114.0,
            3 => 88.0,
            _ => 110.0,
        };
    let room = (181.0 * scale - 46.0) / (cos(base_angle).abs() + sin(base_angle).abs());
    let base_r = far.min(room);
    let base = polar(base_r, base_angle);
    let mut d = Draft::new(teams, size, base);
    d.derrick_forest_clearance = 8.8;

    let turn = d.turn();
    let half = turn * 0.5;
    let div_ang = base_angle + half;
    let (out, across) = (polar(1.0, div_ang), polar(1.0, div_ang + PI / 2.0));
    let on = |r: f64, side: f64| [out[0] * r + across[0] * side, out[1] * r + across[1] * side];

    let edge = d.edge(div_ang);
    // Keep outer flank highways well outside the wide central forest pathway.
    let bridge_r = (0.70 * edge)
        .min(base_r * 0.96)
        .max(if two { 48.0 } else { 42.0 });
    let brook_hw = 4.6;
    let arm_start = if two { 0.0 } else { 18.0 * growth };
    let wiggle = dice.knob("brook bend", -2.6, 2.6);

    // Forest brooks running along the inter-team dividing lines, perpendicular to the pine corridor.
    if two {
        let end = edge + 16.0;
        let ford_r = (bridge_r * 0.28).max(16.0);
        let pts = smooth(&[
            on(-end, 0.0),
            on(-bridge_r, 0.0),
            on(-(bridge_r + ford_r) * 0.5, -wiggle),
            on(-ford_r, 0.0),
            on(-ford_r * 0.5, wiggle * 0.5),
            [0.0, 0.0],
            on(ford_r * 0.5, -wiggle * 0.5),
            on(ford_r, 0.0),
            on((bridge_r + ford_r) * 0.5, wiggle),
            on(bridge_r, 0.0),
            on(end, 0.0),
        ]);
        d.push_river(pts.into_iter().map(|[u, v]| [u, v, brook_hw]).collect());
    } else {
        let end = edge + 16.0;
        let ford_r = (arm_start + (bridge_r - arm_start) * 0.34).max(arm_start + 10.0);
        let pts = smooth(&[
            on(arm_start, 0.0),
            on(ford_r - 4.0, 0.0),
            on(ford_r, 0.0),
            on((ford_r + bridge_r) * 0.5, wiggle),
            on(bridge_r - 6.0, 0.0),
            on(bridge_r, 0.0),
            on(bridge_r + 6.0, 0.0),
            on(end, 0.0),
        ]);
        let river: Vec<[f64; 3]> = pts.into_iter().map(|[u, v]| [u, v, brook_hw]).collect();
        for i in 0..d.teams {
            let turned = river
                .iter()
                .map(|&[u, v, w]| {
                    let [tu, tv] = d.rotate(i, [u, v]);
                    [tu, tv, w]
                })
                .collect();
            d.push_river(turned);
        }
    }

    // Outer flank destructible tank bridges (cleanly sized for the highway width) plus shallow
    // fords and a central destructible Infantry footbridge inside the wide forest pathway.
    let hwy_hw = 3.2;
    let bridge_span = 19.0;
    let bridge_width = 9.0;
    d.add_bridge_ex(
        on(bridge_r, 0.0),
        div_ang + PI / 2.0,
        bridge_span,
        bridge_width,
        false,
        true,
    );
    let ford_r = if two {
        (bridge_r * 0.28).max(16.0)
    } else {
        (arm_start + (bridge_r - arm_start) * 0.34).max(arm_start + 10.0)
    };
    d.add_ford(on(ford_r, 0.0), div_ang + PI / 2.0, 18.0, 8.4);
    if two {
        // Single central destructible footbridge inside the pine pathway (do not orbit [0, 0] twice).
        let half_len = polar(9.0, base_angle);
        d.bridges.push(Bridge {
            a: [-half_len[0], -half_len[1]],
            b: [half_len[0], half_len[1]],
            width: 5.2,
            infantry_only: true,
            destructible: true,
        });
    }

    // Outer flank paved highways meeting each bridge dead-straight along the bridge deck axis
    // (0.0° angle error across both ramps and the deck). No road splits the central pine corridor.
    let next = d.rotate(1, base);
    let ramp_straight = bridge_span * 0.5 + 3.2 + 1.4; // half-span + ramp_len + straight lead-in
    let b_in = on(bridge_r, -ramp_straight);
    let b_out = on(bridge_r, ramp_straight);
    let base_tang = polar(1.0, base_angle + PI / 2.0);
    let next_tang = d.rotate(1, base_tang);
    let mut lead_scale = 1.0;
    let hwy_pts = loop {
        let lead_in = ((dist(base, b_in) * 0.34).clamp(10.0, base_r * 0.42) * lead_scale).max(6.0);
        let lead_out =
            ((dist(b_out, next) * 0.34).clamp(10.0, base_r * 0.42) * lead_scale).max(6.0);
        let c1_in = [
            base[0] + base_tang[0] * lead_in,
            base[1] + base_tang[1] * lead_in,
        ];
        let c2_in = [b_in[0] - across[0] * lead_in, b_in[1] - across[1] * lead_in];
        let c1_out = [
            b_out[0] + across[0] * lead_out,
            b_out[1] + across[1] * lead_out,
        ];
        let c2_out = [
            next[0] - next_tang[0] * lead_out,
            next[1] - next_tang[1] * lead_out,
        ];
        let mut pts = cubic_bezier(base, c1_in, c2_in, b_in, 12);
        let out_curve = cubic_bezier(b_out, c1_out, c2_out, next, 12);
        pts.extend(out_curve);
        if lead_scale <= 0.35 || pts.iter().all(|&p| d.in_map(p, 7.5)) {
            break pts;
        }
        lead_scale *= 0.85;
    };
    for i in 0..d.teams {
        let rotated = hwy_pts.iter().map(|&p| d.rotate(i, p)).collect();
        d.push_road(rotated, hwy_hw, RoadKind::Highway, false);
    }

    // Oil Derricks: keep exact count of the map tier.
    let per_team = derricks_per_team(MapId::Timberline, teams, size);
    let inf_per_team = usize::from(per_team >= 2);
    let tank_per_team = per_team - inf_per_team;
    let mut inf_derricks: Vec<Point> = Vec::new();
    let mut rng = dice.scatter("derricks");

    // 1. Place forest-locked Infantry-only derrick(s) tucked inside the wide base-to-base pine
    // corridor (far from the outer paved flank highways).
    if inf_per_team > 0 {
        let mut placed = false;
        let base_cands = [
            polar(base_r * 0.44, base_angle + half * 0.14),
            polar(base_r * 0.44, base_angle - half * 0.14),
            polar(base_r * 0.34, base_angle + half * 0.22),
            polar(base_r * 0.34, base_angle - half * 0.22),
            polar(base_r * 0.56, base_angle + half * 0.12),
            polar(base_r * 0.56, base_angle - half * 0.12),
        ];
        for min_road_gap in [15.5, 13.8, 12.2] {
            if placed {
                break;
            }
            for &cand in &base_cands {
                let p = [
                    cand[0] + rng.range(-3.0, 3.0),
                    cand[1] + rng.range(-3.0, 3.0),
                ];
                let ok = d.orbit(p).iter().all(|&q| {
                    d.in_map(q, 16.0)
                        && d.base_distance(q) >= 34.0
                        && d.shore_distance(q) >= 10.5
                        && d.road_distance(q) >= min_road_gap
                });
                if ok
                    && d.place_with_reach(
                        BuildingKind::OilDerrick,
                        p,
                        Placing::default(),
                        Reachability::Infantry,
                    )
                {
                    inf_derricks.extend(d.orbit(p));
                    placed = true;
                    break;
                }
            }
            if !placed {
                for _ in 0..4000 {
                    let p = d.random_point(&mut rng, 18.0);
                    let ok = d.orbit(p).iter().all(|&q| {
                        d.in_map(q, 16.0)
                            && d.base_distance(q) >= 34.0
                            && d.shore_distance(q) >= 10.5
                            && d.road_distance(q) >= min_road_gap
                    });
                    if ok
                        && d.place_with_reach(
                            BuildingKind::OilDerrick,
                            p,
                            Placing::default(),
                            Reachability::Infantry,
                        )
                    {
                        inf_derricks.extend(d.orbit(p));
                        placed = true;
                        break;
                    }
                }
            }
        }
        if !placed {
            return Err("no infantry derrick site");
        }
    }

    // 2. Place remaining Tank-reachable derricks along the outer flank highways.
    let mut tank_placed = 0usize;
    let preferred_tank = [
        polar(bridge_r * 0.94, div_ang - 0.36),
        polar(bridge_r * 0.94, div_ang + 0.36),
        polar(base_r * 0.72, base_angle + half * 0.62),
        polar(base_r * 0.72, base_angle - half * 0.62),
    ];
    let max_tank_road_dist = if teams == 3 && size <= 192 {
        13.5
    } else {
        26.0
    };
    for &p in &preferred_tank {
        if tank_placed >= tank_per_team {
            break;
        }
        let ok = d.orbit(p).iter().all(|&q| {
            d.road_distance(q) > 3.8
                && d.road_distance(q) < max_tank_road_dist
                && d.shore_distance(q) > 8.0
                && d.base_distance(q) >= 30.0
                && !inf_derricks.iter().any(|&iq| dist(q, iq) < 24.0)
        });
        if ok && d.place(BuildingKind::OilDerrick, p, Placing::default()) {
            tank_placed += 1;
        }
    }
    if tank_placed < tank_per_team {
        for _ in 0..8000 {
            if tank_placed >= tank_per_team {
                break;
            }
            let p = d.random_point(&mut rng, 15.0);
            let ok = d.orbit(p).iter().all(|&q| {
                d.road_distance(q) > 3.8
                    && d.road_distance(q) < max_tank_road_dist
                    && d.shore_distance(q) > 7.0
                    && d.base_distance(q) >= 28.0
                    && !inf_derricks.iter().any(|&iq| dist(q, iq) < 22.0)
            });
            if ok && d.place(BuildingKind::OilDerrick, p, Placing::default()) {
                tank_placed += 1;
            }
        }
    }
    if tank_placed < tank_per_team {
        return Err("too few tank derricks");
    }

    // Small ranger stations & logging outposts beside the outer flank highways.
    let mut bld_rng = dice.scatter("buildings");
    let target_small = if size <= 192 { 3 } else { 5 };
    let target_large = if size <= 192 { 1 } else { 2 };
    let mut placed_small = 0usize;
    let mut placed_large = 0usize;
    for _ in 0..4000 {
        if placed_small >= target_small && placed_large >= target_large {
            break;
        }
        let p = d.random_point(&mut bld_rng, 12.0);
        let ok = d.orbit(p).iter().all(|&q| {
            d.road_distance(q) > 4.2
                && d.road_distance(q) < 10.5
                && d.shore_distance(q) > 7.5
                && !inf_derricks.iter().any(|&iq| dist(q, iq) < 20.0)
        });
        if !ok {
            continue;
        }
        if placed_large < target_large
            && d.place(
                BuildingKind::CivilianLarge,
                p,
                Placing {
                    loose: false,
                    gap: Some(2.6),
                },
            )
        {
            placed_large += 1;
        } else if placed_small < target_small
            && d.place(
                BuildingKind::CivilianSmall,
                p,
                Placing {
                    loose: false,
                    gap: Some(2.4),
                },
            )
        {
            placed_small += 1;
        }
    }

    // Walkable dual-ramp octagonal overlook plateaus in the sparse outer side areas on Large/Huge.
    if size >= 320 {
        let mut cliff_rng = dice.scatter("side_cliffs");
        let want_cliffs = if size >= 384 { 2usize } else { 1usize };
        let (rx, rz) = if size >= 384 {
            (17.5, 12.0)
        } else {
            (15.0, 10.5)
        };
        let mut placed_cliffs = 0usize;
        let angle_offsets: &[f64] = if size >= 384 {
            &[-0.42, 0.42, -0.26, 0.26, -0.56, 0.56, 0.0]
        } else {
            &[0.34, -0.34, 0.20, -0.20, 0.50, -0.50, 0.0]
        };
        for &ao in angle_offsets {
            if placed_cliffs >= want_cliffs {
                break;
            }
            let ang = div_ang + ao * half;
            let edge_r = d.edge(ang);
            for &rf in &[0.86, 0.78, 0.70, 0.62, 0.54] {
                let r = edge_r * rf;
                let cp = [
                    cos(ang) * r + cliff_rng.range(-2.5, 2.5),
                    sin(ang) * r + cliff_rng.range(-2.5, 2.5),
                ];
                let orient = ang + PI / 2.0;
                let poly = oval_oct_polygon(cp, rx, rz, orient);
                let po = polar(rx * 0.88, orient);
                let portals = [
                    [cp[0] + po[0], cp[1] + po[1]],
                    [cp[0] - po[0], cp[1] - po[1]],
                ];
                let ok = d.orbit(cp).iter().all(|&q| {
                    d.in_map(q, rx + 7.0)
                        && d.road_distance(q) > rx + 4.5
                        && d.shore_distance(q) > rx + 5.0
                        && d.base_distance(q) > 36.0 + rx
                        && !d.near_bridge(q, rx + 5.0, rx + 5.0)
                        && !d.near_building(q, rx + 6.0)
                        && !d
                            .cliffs
                            .iter()
                            .any(|c| dist(q, c.p) < c.rx.max(c.rz) + rx + 8.0)
                }) && poly.iter().all(|&v| {
                    d.orbit(v).iter().all(|&ov| {
                        d.in_map(ov, 5.0) && d.road_distance(ov) > 3.5 && d.shore_distance(ov) > 3.5
                    })
                }) && portals.iter().all(|&pp| {
                    d.orbit(pp).iter().all(|&op| {
                        d.in_map(op, 5.5) && d.road_distance(op) > 3.5 && d.shore_distance(op) > 3.5
                    })
                });
                if ok {
                    d.add_cliff_spec(CliffSpec {
                        p: cp,
                        rx,
                        rz,
                        angle: orient,
                        top_height: 3.8,
                        ramps: Vec::new(),
                        polygon: poly,
                        ramp_portals: vec![
                            [portals[0][0], portals[0][1], 7.0],
                            [portals[1][0], portals[1][1], 7.0],
                        ],
                        allow_spawn: false,
                        flat_top: false,
                    });
                    placed_cliffs += 1;
                    break;
                }
            }
        }
        // Fallback random search in sparse outer flanks so Large/Huge always get side overlooks.
        if placed_cliffs < want_cliffs {
            for _ in 0..3500 {
                if placed_cliffs >= want_cliffs {
                    break;
                }
                let cp = d.random_point(&mut cliff_rng, rx + 7.0);
                let ang = atan2(cp[1], cp[0]);
                let orient = ang + PI / 2.0;
                let poly = oval_oct_polygon(cp, rx, rz, orient);
                let po = polar(rx * 0.88, orient);
                let portals = [
                    [cp[0] + po[0], cp[1] + po[1]],
                    [cp[0] - po[0], cp[1] - po[1]],
                ];
                let ok = d.orbit(cp).iter().all(|&q| {
                    d.in_map(q, rx + 6.5)
                        && d.road_distance(q) > rx + 4.2
                        && d.shore_distance(q) > rx + 4.5
                        && d.base_distance(q) > 34.0 + rx
                        && !d.near_bridge(q, rx + 5.0, rx + 5.0)
                        && !d.near_building(q, rx + 5.5)
                        && !d
                            .cliffs
                            .iter()
                            .any(|c| dist(q, c.p) < c.rx.max(c.rz) + rx + 7.0)
                }) && poly.iter().all(|&v| {
                    d.orbit(v).iter().all(|&ov| {
                        d.in_map(ov, 4.5) && d.road_distance(ov) > 3.2 && d.shore_distance(ov) > 3.2
                    })
                });
                if ok {
                    d.add_cliff_spec(CliffSpec {
                        p: cp,
                        rx,
                        rz,
                        angle: orient,
                        top_height: 3.8,
                        ramps: Vec::new(),
                        polygon: poly,
                        ramp_portals: vec![
                            [portals[0][0], portals[0][1], 7.0],
                            [portals[1][0], portals[1][1], 7.0],
                        ],
                        allow_spawn: false,
                        flat_top: false,
                    });
                    placed_cliffs += 1;
                }
            }
        }
    }

    // Wide continuous base-to-base pine corridor letting Infantry traverse nearly from base to
    // base inside forest stealth (plus encapsulating rings around every Infantry-only derrick).
    let pathway_half = (24.0 * scale).clamp(18.0, 34.0);
    let hub_r = (22.0 * scale).clamp(18.0, 34.0);
    let ring_outer = 18.0 * scale.clamp(0.82, 1.12);
    let mut corridors: Vec<(Point, Point)> = Vec::new();
    for i in 0..d.teams {
        corridors.push((d.rotate(i, base), [0.0, 0.0]));
    }
    let inf_rings = inf_derricks.clone();
    let tank_derricks: Vec<Point> = d
        .buildings
        .iter()
        .enumerate()
        .filter(|(bi, (k, _))| {
            k.is_oil_derrick() && !d.building_reach.iter().any(|&(idx, _)| idx == *bi)
        })
        .map(|(_, &(_, q))| q)
        .collect();
    let road_clear = 4.6;
    let base_clear = 26.0;

    let forest = Box::new(move |d: &Draft, p: Point| -> bool {
        if d.base_distance(p) < base_clear
            || d.road_distance(p) < road_clear
            || d.near_bridge(p, 5.4, 4.4)
            || d.shore_distance(p) < 1.2
            || d.near_building(p, 5.4)
            || d.cliffs.iter().any(|c| dist(p, c.p) < c.rx.max(c.rz) + 3.8)
        {
            return false;
        }
        // Keep Tank-reachable derricks connected to the outer flank highways.
        if tank_derricks.iter().any(|&q| dist(p, q) < 13.5) {
            return false;
        }
        // Thick forest seal surrounding every Infantry-only derrick.
        if inf_rings.iter().any(|&q| dist(p, q) <= ring_outer) {
            return true;
        }
        // Central pine hub connecting all base-to-base corridors (broken only by the brook/ford/footbridge).
        let r = len(p[0], p[1]);
        if r <= hub_r {
            return true;
        }
        // Wide longitudinal forest pathway running from right outside each base straight into the hub.
        let in_corridor = corridors.iter().any(|&(a, b)| {
            let (dist_seg, _) = segment(p, a, b);
            let wob = 3.2 * sin(dist_seg * 0.16 + (p[0] - p[1]) * 0.07);
            dist_seg <= pathway_half + wob
        });
        if in_corridor {
            return true;
        }
        // Sparse organic flank pine groves framing the outer edges.
        let warp = sin(p[0] * 0.11 + 1.4 * sin(p[1] * 0.07))
            * cos(p[1] * 0.10 - 1.2 * cos(p[0] * 0.08))
            + 0.45 * sin((p[0] + p[1]) * 0.065);
        r > 0.70 * d.corner && d.base_distance(p) > 40.0 && warp > 0.28
    });

    Ok(Recipe {
        draft: d,
        forest: Some(forest),
    })
}
