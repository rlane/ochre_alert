//! Timberline: continuous deep-pine DMZ belts dividing the map, three paved highways with
//! destructible bridges, shallow river fords inside the woods, and forest-locked Infantry derricks.

use super::kit::*;
use super::{derricks_per_team, Recipe};
use crate::map_features::RoadKind;
use crate::map_layout::Reachability;
use crate::types::{BuildingKind, MapId};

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
    let bridge_r = (0.64 * edge).min(base_r * 0.90).max(34.0);
    let brook_hw = 4.6;
    let arm_start = if two { 0.0 } else { 18.0 * growth };
    let ford_r = (bridge_r * 0.50).max(if two { 20.0 } else { arm_start + 12.0 });
    let wiggle = dice.knob("brook bend", -3.2, 3.2);

    // Forest brooks running along the inter-team dividing lines.
    if two {
        let end = edge + 16.0;
        let pts = smooth(&[
            on(-end, 0.0),
            on(-bridge_r, 0.0),
            on(-(bridge_r + ford_r) * 0.5, -wiggle),
            on(-ford_r, 0.0),
            on(-ford_r * 0.5, wiggle),
            [0.0, 0.0],
            on(ford_r * 0.5, -wiggle),
            on(ford_r, 0.0),
            on((bridge_r + ford_r) * 0.5, wiggle),
            on(bridge_r, 0.0),
            on(end, 0.0),
        ]);
        d.push_river(pts.into_iter().map(|[u, v]| [u, v, brook_hw]).collect());
    } else {
        let end = edge + 16.0;
        let pts = smooth(&[
            on(arm_start, 0.0),
            on(ford_r - 4.0, 0.0),
            on(ford_r, 0.0),
            on((ford_r + bridge_r) * 0.5, wiggle),
            on(bridge_r - 5.0, 0.0),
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

    // Destructible highway bridges and shallow river fords inside the timber belt.
    let hwy_hw = 3.2;
    if two {
        // Single central bridge (do not orbit [0, 0] twice!).
        let half_len = polar(9.5, base_angle);
        d.bridges.push(Bridge {
            a: [-half_len[0], -half_len[1]],
            b: [half_len[0], half_len[1]],
            width: 11.2,
            infantry_only: false,
            destructible: true,
        });
    }
    d.add_bridge_ex(
        on(bridge_r, 0.0),
        div_ang + PI / 2.0,
        19.0,
        10.6,
        false,
        true,
    );
    d.add_ford(on(ford_r, 0.0), div_ang + PI / 2.0, 18.0, 7.6);

    // Three paved highways slicing cleanly through the forest DMZ belts.
    let next = d.rotate(1, base);
    if two {
        d.add_road(&[base, [0.0, 0.0]], hwy_hw, RoadKind::Highway);
    } else {
        d.add_road(
            &[base, lerp(base, [0.0, 0.0], 0.5), [0.0, 0.0]],
            hwy_hw,
            RoadKind::Highway,
        );
    }
    let b_left = on(bridge_r, -16.0);
    let b_mid = on(bridge_r, 0.0);
    let b_right = on(bridge_r, 16.0);
    let mid_l = lerp(base, b_left, 0.5);
    let mid_r = lerp(b_right, next, 0.5);
    d.add_road(
        &[base, mid_l, b_left, b_mid, b_right, mid_r, next],
        hwy_hw,
        RoadKind::Highway,
    );

    // Oil Derricks: keep exact count of the map tier.
    let per_team = derricks_per_team(MapId::Timberline, teams, size);
    let inf_per_team = usize::from(per_team >= 2);
    let tank_per_team = per_team - inf_per_team;
    let mut inf_derricks: Vec<Point> = Vec::new();
    let mut rng = dice.scatter("derricks");

    // 1. Place forest-locked Infantry-only derrick(s) sealed inside pine DMZ rings.
    if inf_per_team > 0 {
        let mut placed = false;
        // Prefer deterministic symmetric pockets in the forest divide between ford and outer bridge.
        let base_cands = [
            on(ford_r, -21.0 * growth),
            on(ford_r, 21.0 * growth),
            on((ford_r + bridge_r) * 0.45, -19.0 * growth),
            on((ford_r + bridge_r) * 0.45, 19.0 * growth),
            on(ford_r * 0.72, -20.0 * growth),
            on(ford_r * 0.72, 20.0 * growth),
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
            // Random fallback inside the map if deterministic candidates were crowded.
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

    // 2. Place remaining Tank-reachable derricks near clearings / highways.
    let mut tank_placed = 0usize;
    let preferred_tank = [
        polar(base_r * 0.48, base_angle + half * 0.45),
        polar(bridge_r * 0.92, div_ang - 0.30),
        polar(bridge_r * 0.92, div_ang + 0.30),
        polar(base_r * 0.62, base_angle - half * 0.45),
    ];
    for &p in &preferred_tank {
        if tank_placed >= tank_per_team {
            break;
        }
        let ok = d.orbit(p).iter().all(|&q| {
            d.road_distance(q) > 3.8
                && d.road_distance(q) < 28.0
                && d.shore_distance(q) > 7.5
                && d.base_distance(q) >= 32.0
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
                    && d.road_distance(q) < 28.0
                    && d.shore_distance(q) > 6.5
                    && d.base_distance(q) >= 30.0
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

    // Small ranger stations & logging outposts beside highway clearings.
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
                && d.road_distance(q) < 10.0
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

    // Build continuous DMZ forest belts along dividing lines + encapsulating rings around Infantry derricks.
    let belt_half = 17.5 * scale.clamp(0.75, 1.15);
    let ring_outer = 18.5 * scale.clamp(0.82, 1.10);
    let mut arms: Vec<(Point, Point)> = Vec::new();
    for i in 0..d.teams {
        let a = d.rotate(i, on(arm_start, 0.0));
        let b = d.rotate(i, on(edge + 10.0, 0.0));
        arms.push((a, b));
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
    let center_clear = if two { 14.5 } else { 15.5 };
    let road_clear = 4.6;
    let base_clear = 28.0;

    let forest = Box::new(move |d: &Draft, p: Point| -> bool {
        if d.base_distance(p) < base_clear
            || d.road_distance(p) < road_clear
            || d.near_bridge(p, 5.8, 4.8)
            || d.shore_distance(p) < 1.2
            || len(p[0], p[1]) < center_clear
            || d.near_building(p, 5.4)
        {
            return false;
        }
        // Keep Tank-reachable derricks connected to nearby highways without forest walls sealing them.
        if tank_derricks.iter().any(|&q| dist(p, q) < 13.5) {
            return false;
        }
        // Thick forest seal surrounding every Infantry-only derrick.
        if inf_rings.iter().any(|&q| dist(p, q) <= ring_outer) {
            return true;
        }
        // Continuous DMZ forest belt flanking every inter-team brook arm.
        let in_belt = arms.iter().any(|&(a, b)| {
            let (dist_seg, _) = segment(p, a, b);
            let wob = 3.0 * sin(dist_seg * 0.22 + (p[0] + p[1]) * 0.08);
            dist_seg <= belt_half + wob
        });
        if in_belt {
            return true;
        }
        // Sparse corner pine thickets far from bases.
        let r = len(p[0], p[1]);
        r > 0.72 * d.corner
            && d.base_distance(p) > 42.0
            && sin(p[0] * 0.14) * cos(p[1] * 0.14) > 0.25
    });

    Ok(Recipe {
        draft: d,
        forest: Some(forest),
    })
}
