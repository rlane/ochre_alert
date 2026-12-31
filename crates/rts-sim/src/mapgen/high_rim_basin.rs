//! High-Rim Basin: elevated octagonal dual-ramp spawn plateaus ringing an exposed, treeless
//! central Oil Derrick bowl, framed by rural outskirt crop fields, farmsteads, outer derricks,
//! flanking crag walls, and walkable high-ground overlook plateaus that scale with map size.

use super::kit::*;
use super::{derricks_per_team, Recipe};
use crate::map_features::{CropKind, RoadKind};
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

pub(super) fn recipe(dice: &Dice, teams: u8, size: u32) -> Result<Recipe, &'static str> {
    let scale = f64::from(size) / 256.0;
    let plateau_r = match size {
        192 => 27.0,
        256 => 30.0,
        320 => 33.0,
        _ => 36.0,
    };
    let base_angle = match teams {
        3 => -PI / 2.0,
        2 => PI + dice.knob("base angle", -PI / 6.0, PI / 6.0),
        _ => PI + dice.knob("base angle", -PI / 8.0, PI / 8.0),
    };
    let far = scale
        * match teams {
            2 => 114.0,
            3 => 90.0,
            _ => 112.0,
        };
    let room = (181.0 * scale - plateau_r - 12.0) / (cos(base_angle).abs() + sin(base_angle).abs());
    let base_r = far.min(room);
    let base = polar(base_r, base_angle);
    let mut d = Draft::new(teams, size, base);

    let turn = d.turn();
    let half = turn * 0.5;
    let inward = base_angle + PI;
    let ramp_spread = dice.knob("ramp spread", 0.50, 0.64);
    let left_ang = inward + ramp_spread;
    let right_ang = inward - ramp_spread;

    // Octagonal elevated spawn plateau (`allow_spawn: true`) with 2 wide inward ramp portals.
    let polygon: Vec<Point> = (0..8)
        .map(|k| {
            let a = base_angle + (f64::from(k) + 0.5) * TAU / 8.0;
            [base[0] + cos(a) * plateau_r, base[1] + sin(a) * plateau_r]
        })
        .collect();
    let portal_r = plateau_r * 0.94;
    let portal_l = [
        base[0] + cos(left_ang) * portal_r,
        base[1] + sin(left_ang) * portal_r,
    ];
    let portal_r_pt = [
        base[0] + cos(right_ang) * portal_r,
        base[1] + sin(right_ang) * portal_r,
    ];
    let portal_hw = 8.2;
    d.add_cliff_spec(CliffSpec {
        p: base,
        rx: plateau_r,
        rz: plateau_r,
        angle: base_angle,
        top_height: 3.8,
        ramps: Vec::new(),
        polygon,
        ramp_portals: vec![
            [portal_l[0], portal_l[1], portal_hw],
            [portal_r_pt[0], portal_r_pt[1], portal_hw],
        ],
        allow_spawn: true,
        flat_top: false,
    });

    // Roads: razor-straight exits across each ramp portal so smoothing never touches cliff rims.
    let road_hw = 2.8;
    let out_dist = plateau_r + 12.0;
    let out_l = [
        base[0] + cos(left_ang) * out_dist,
        base[1] + sin(left_ang) * out_dist,
    ];
    let out_r = [
        base[0] + cos(right_ang) * out_dist,
        base[1] + sin(right_ang) * out_dist,
    ];
    d.add_road(&[base, out_l], road_hw, RoadKind::DirtTrack);
    d.add_road(&[base, out_r], road_hw, RoadKind::DirtTrack);

    let next_out_r = d.rotate(1, out_r);
    let bowl_r = (26.0 * scale.max(0.85)).min(base_r * 0.42);
    if teams == 2 {
        // Opposite twin bowl curves: each team's left ramp leads past the center bowl to enemy right ramp.
        let wp1 = polar(bowl_r, base_angle + half * 0.45);
        let wp2 = polar(bowl_r, base_angle + half * 0.90);
        d.add_road(&[out_l, wp1, wp2, next_out_r], road_hw, RoadKind::DirtTrack);
    } else {
        // Note: `out_l` faces `prev` neighbor (`d.teams - 1`) and `out_r` faces `next` neighbor (`1`).
        // Route `out_l` around the outer mid-rim to `prev_out_r`, and `out_r` straight into the bowl hub.
        let prev_mid_rim = polar((base_r * 0.80).max(bowl_r + 22.0), base_angle - half);
        let prev_out_r = d.rotate(d.teams - 1, out_r);
        d.add_road(
            &[out_l, prev_mid_rim, prev_out_r],
            road_hw,
            RoadKind::DirtTrack,
        );
        d.add_road(&[out_r, [0.0, 0.0]], road_hw, RoadKind::DirtTrack);
    }

    // Tactical flank elevation: walkable dual-ramp overlook plateaus commanding the flanks & rim
    // expansions (especially prominent on large/huge maps), plus bold outer ridge walls that
    // actually funnel movement instead of sitting as tiny ornamental bumps.
    let div_ang = base_angle + half;
    let c_max = (30.0 * scale.max(0.88)).min(base_r - plateau_r - 8.0);
    let mut overlook_placed = false;
    if size >= 256 {
        let ov_r = (0.58 * d.edge(div_ang)).min(base_r * 0.88);
        let ov_rx = match size {
            256 => 14.5,
            320 => 19.5,
            _ => 24.0,
        };
        let ov_rz = match size {
            256 => 10.5,
            320 => 14.0,
            _ => 17.0,
        };
        let ov_p = polar(ov_r, div_ang);
        let ok = d.orbit(ov_p).iter().all(|&q| {
            d.in_map(q, ov_rx * 0.65 + 4.0)
                && d.road_distance(q) > ov_rx * 0.78 + 4.0
                && d.base_distance(q) > plateau_r + ov_rx * 0.8 + 6.0
                && len(q[0], q[1]) > c_max + ov_rz + 5.0
        });
        if ok {
            let rim_ang = div_ang + PI / 2.0;
            let portal_off = polar(ov_rx * 0.90, rim_ang);
            d.add_cliff_spec(CliffSpec {
                p: ov_p,
                rx: ov_rx,
                rz: ov_rz,
                angle: rim_ang,
                top_height: 4.0,
                ramps: Vec::new(),
                polygon: oval_oct_polygon(ov_p, ov_rx, ov_rz, rim_ang),
                ramp_portals: vec![
                    [ov_p[0] + portal_off[0], ov_p[1] + portal_off[1], 7.2],
                    [ov_p[0] - portal_off[0], ov_p[1] - portal_off[1], 7.2],
                ],
                allow_spawn: false,
                flat_top: false,
            });
            overlook_placed = true;
        }
    }

    // Large/huge maps add a second elevated tactical hill along the outer rim flanks.
    if size >= 320 {
        for side in [-1.0, 1.0] {
            let hill_ang = base_angle + side * half * 0.56;
            let hill_r = (0.72 * d.edge(hill_ang)).min(d.corner * 0.78);
            let h_rx = if size >= 384 { 18.0 } else { 15.0 };
            let h_rz = if size >= 384 { 12.5 } else { 10.5 };
            let hp = polar(hill_r, hill_ang);
            let ok = d.orbit(hp).iter().all(|&q| {
                d.in_map(q, h_rx + 8.0)
                    && d.road_distance(q) > h_rx + 4.5
                    && d.base_distance(q) > plateau_r + h_rx + 9.0
                    && !d
                        .cliffs
                        .iter()
                        .any(|c| dist(q, c.p) < c.rx.max(c.rz) + h_rx + 8.0)
            });
            if ok {
                let to_center = atan2(-hp[1], -hp[0]);
                let portal_off = polar(h_rz * 0.88, to_center);
                d.add_cliff_spec(CliffSpec {
                    p: hp,
                    rx: h_rx,
                    rz: h_rz,
                    angle: to_center + PI / 2.0,
                    top_height: 4.0,
                    ramps: Vec::new(),
                    polygon: oval_oct_polygon(hp, h_rx, h_rz, to_center + PI / 2.0),
                    ramp_portals: vec![
                        [hp[0] + portal_off[0], hp[1] + portal_off[1], 6.8],
                        [hp[0] - portal_off[0], hp[1] - portal_off[1], 6.8],
                    ],
                    allow_spawn: false,
                    flat_top: false,
                });
            }
        }
    }

    // Outer crag ridge wall framing the basin perimeter (or fallback when overlook was tight).
    let crag_r = if overlook_placed {
        (0.84 * d.edge(div_ang)).min(d.corner * 0.88)
    } else {
        (0.76 * d.edge(div_ang)).min(d.corner * 0.84)
    };
    let crag_p = polar(crag_r, div_ang);
    let crag_rx = match size {
        192 => 14.0,
        256 => 18.5,
        320 => 24.0,
        _ => 30.0,
    };
    let crag_rz = match size {
        192 => 6.8,
        256 => 8.2,
        320 => 10.0,
        _ => 11.8,
    };
    let crag_ok = d.orbit(crag_p).iter().all(|&q| {
        d.in_map(q, crag_rz + 6.0)
            && d.road_distance(q) > crag_rz + 5.0
            && d.base_distance(q) > plateau_r + crag_rx + 8.0
            && !d
                .cliffs
                .iter()
                .any(|c| dist(q, c.p) < c.rx.max(c.rz) + crag_rz + 7.0)
    });
    if crag_ok {
        d.add_cliff_spec(CliffSpec {
            p: crag_p,
            rx: crag_rx,
            rz: crag_rz,
            angle: div_ang + PI / 2.0,
            top_height: 4.3,
            ramps: Vec::new(),
            polygon: Vec::new(),
            ramp_portals: Vec::new(),
            allow_spawn: false,
            flat_top: false,
        });
    }

    // Oil Derricks (all Tank-reachable): rich central bowl plus outskirt rim derricks on every tier >= 2.
    let per_team = derricks_per_team(MapId::HighRimBasin, teams, size);
    let rim_per_team = if per_team >= 2 {
        (per_team / 2).min(2)
    } else {
        0
    };
    let central_per_team = per_team - rim_per_team;
    let mut rng = dice.scatter("derricks");
    let near_any_cliff = |d: &Draft, q: Point, pad: f64| -> bool {
        d.cliffs.iter().any(|c| dist(q, c.p) < c.rx.max(c.rz) + pad)
    };

    let mut central_placed = 0usize;
    let mut central_positions: Vec<Point> = Vec::new();
    let c_min = match size {
        192 => 9.5,
        256 => 11.5,
        320 => 15.0,
        _ => 18.0,
    };
    let c_max_spaced: f64 = (match size {
        192 => 23.0_f64,
        256 => 30.0,
        320 => 42.0,
        _ => 52.0,
    })
    .min(base_r - plateau_r - 10.0)
    .max(c_min + 2.0);
    let min_central_sep = match size {
        192 => 10.0,
        256 => 13.0,
        320 => 20.0,
        _ => 25.0,
    };
    for attempt in 0..8000 {
        if central_placed >= central_per_team {
            break;
        }
        let sep = if attempt < 4000 {
            min_central_sep
        } else {
            min_central_sep * 0.85
        };
        let r = rng.range(c_min, c_max_spaced);
        let a = rng.range(0.0, TAU);
        let p = polar(r, a);
        let orb = d.orbit(p);
        let self_spaced = (0..orb.len()).all(|i| {
            ((i + 1)..orb.len()).all(|j| dist(orb[i], orb[j]) >= sep)
        });
        let ok = self_spaced
            && orb.iter().all(|&q| {
                d.road_distance(q) > 3.6
                    && d.base_distance(q) >= plateau_r + 10.0
                    && !near_any_cliff(&d, q, 6.0)
                    && central_positions.iter().all(|&prev| dist(q, prev) >= sep)
            });
        if ok
            && d.place(
                BuildingKind::OilDerrick,
                p,
                Placing {
                    loose: false,
                    gap: Some(3.0),
                },
            )
        {
            central_positions.extend(orb);
            central_placed += 1;
        }
    }
    if central_placed < central_per_team {
        return Err("too few central bowl derricks");
    }

    let mut rim_placed = 0usize;
    let r_min = (base_r * 0.56).max(c_max + 8.0);
    let r_max = (d.corner * 0.80).max(r_min + 8.0);
    for _ in 0..10000 {
        if rim_placed >= rim_per_team {
            break;
        }
        let r = rng.range(r_min, r_max);
        let a = base_angle + rng.range(-half * 0.92, half * 0.92);
        let p = polar(r, a);
        let ok = d.orbit(p).iter().all(|&q| {
            d.in_map(q, 16.0)
                && d.road_distance(q) > 4.0
                && d.base_distance(q) >= plateau_r + 12.0
                && !near_any_cliff(&d, q, 6.5)
        });
        if ok
            && d.place(
                BuildingKind::OilDerrick,
                p,
                Placing {
                    loose: false,
                    gap: Some(3.0),
                },
            )
        {
            rim_placed += 1;
        }
    }
    if rim_placed < rim_per_team {
        return Err("too few rim derricks");
    }

    // Garrisonable outpost bunkers ringing the edge of the exposed bowl AND denser outskirt
    // farmsteads / barns clustered into rural hamlets across the outer rim.
    let mut bld_rng = dice.scatter("outposts");
    let target_large_bowl = match size {
        192 => 2,
        256 => 3,
        320 => 4,
        _ => 5,
    };
    let target_small_bowl = match size {
        192 => 4,
        256 => 6,
        320 => 8,
        _ => 10,
    };
    let mut placed_large = 0usize;
    let mut placed_small = 0usize;
    for _ in 0..7000 {
        if placed_large >= target_large_bowl && placed_small >= target_small_bowl {
            break;
        }
        let r = bld_rng.range(c_max + 4.0, (base_r * 0.78).max(c_max + 14.0));
        let a = bld_rng.range(0.0, TAU);
        let p = polar(r, a);
        let ok = d.orbit(p).iter().all(|&q| {
            d.road_distance(q) > 4.0
                && d.base_distance(q) >= plateau_r + 11.0
                && !near_any_cliff(&d, q, 5.5)
        });
        if !ok {
            continue;
        }
        if placed_large < target_large_bowl
            && d.place(
                BuildingKind::CivilianLarge,
                p,
                Placing {
                    loose: false,
                    gap: Some(3.4),
                },
            )
        {
            placed_large += 1;
        } else if placed_small < target_small_bowl
            && d.place(
                BuildingKind::CivilianSmall,
                p,
                Placing {
                    loose: false,
                    gap: Some(3.2),
                },
            )
        {
            placed_small += 1;
        }
    }

    // Outskirt farmsteads & clustered rural hamlets outside the bowl.
    let outer_large_target = match size {
        192 => 2,
        256 => 4,
        320 => 6,
        _ => 8,
    };
    let outer_small_target = match size {
        192 => 5,
        256 => 8,
        320 => 12,
        _ => 16,
    };
    let mut outer_large = 0usize;
    let mut outer_small = 0usize;
    for _ in 0..9000 {
        if outer_large >= outer_large_target && outer_small >= outer_small_target {
            break;
        }
        let r = bld_rng.range((base_r * 0.56).max(c_max + 12.0), d.corner * 0.88);
        let a = bld_rng.range(0.0, TAU);
        let p = polar(r, a);
        let ok = d.orbit(p).iter().all(|&q| {
            d.in_map(q, 13.0)
                && d.road_distance(q) > 4.0
                && d.base_distance(q) >= plateau_r + 11.0
                && !near_any_cliff(&d, q, 5.8)
        });
        if !ok {
            continue;
        }
        if outer_large < outer_large_target
            && d.place(
                BuildingKind::CivilianLarge,
                p,
                Placing {
                    loose: false,
                    gap: Some(3.4),
                },
            )
        {
            outer_large += 1;
            // Cluster 1-2 satellite cottages nearby to read as rural hamlets.
            let sats = 1 + bld_rng.index(2);
            for _ in 0..sats * 6 {
                if outer_small >= outer_small_target {
                    break;
                }
                let sr = bld_rng.range(7.0, 11.0);
                let sa = bld_rng.range(0.0, TAU);
                let sp = [p[0] + cos(sa) * sr, p[1] + sin(sa) * sr];
                let sok = d.orbit(sp).iter().all(|&q| {
                    d.in_map(q, 12.0)
                        && d.road_distance(q) > 3.8
                        && d.base_distance(q) >= plateau_r + 11.0
                        && !near_any_cliff(&d, q, 5.5)
                });
                if sok
                    && d.place(
                        BuildingKind::CivilianSmall,
                        sp,
                        Placing {
                            loose: false,
                            gap: Some(3.2),
                        },
                    )
                {
                    outer_small += 1;
                    if sats == 1 {
                        break;
                    }
                }
            }
        } else if outer_small < outer_small_target
            && d.place(
                BuildingKind::CivilianSmall,
                p,
                Placing {
                    loose: false,
                    gap: Some(3.2),
                },
            )
        {
            outer_small += 1;
        }
    }

    // Rural crop fields in the outskirts (providing Infantry flank cover & visual richness while
    // keeping the exposed central bowl clean).
    let mut field_rng = dice.scatter("fields");
    let field_target = match size {
        192 => 5,
        256 => 9,
        320 => 14,
        _ => 20,
    };
    let mut fields_placed = 0usize;
    let field_min_r = (c_max_spaced + 8.0).max(base_r * 0.44);
    let (f_lo, f_hi, fw_lo, fw_hi) = if size <= 192 {
        (6.4, 10.6, 4.8, 7.6)
    } else {
        (8.6, 15.2, 6.2, 10.6)
    };
    for attempt in 0..7000 {
        if fields_placed >= field_target {
            break;
        }
        let dim_scale = if attempt < 4000 { 1.0 } else { 0.82 };
        let p = d.random_point(&mut field_rng, if size <= 192 { 9.0 } else { 14.0 });
        let half_sz = [
            field_rng.range(f_lo, f_hi) * dim_scale,
            field_rng.range(fw_lo, fw_hi) * dim_scale,
        ];
        let angle = field_rng.range(-PI / 2.0, PI / 2.0);
        let kind = if fields_placed % 2 == 1 {
            CropKind::Corn
        } else {
            CropKind::Grain
        };
        let pad = half_sz[0].max(half_sz[1]);
        let ok = d.orbit(p).iter().all(|&q| {
            len(q[0], q[1]) >= field_min_r
                && d.in_map(q, pad + 3.0)
                && d.base_distance(q) >= plateau_r + pad + 6.5
                && d.road_distance(q) >= pad * 0.52 + 2.6
                && !d.near_building(q, pad + 2.0)
                && !near_any_cliff(&d, q, pad + 3.5)
                && !d
                    .fields
                    .iter()
                    .any(|f| dist(q, f.p) < pad + f.half[0].max(f.half[1]) + 1.8)
        });
        if !ok {
            continue;
        }
        for i in 0..d.teams {
            d.fields.push(Field {
                p: d.rotate(i, p),
                half: half_sz,
                angle: angle + i as f64 * turn,
                kind,
            });
        }
        fields_placed += 1;
    }

    // Completely treeless exposed central bowl; organic highland pines framing outer rim corners & fields.
    let bowl_clear = 0.42 * f64::from(size);
    let forest_min_r = 0.44 * f64::from(size);
    let base_clear = plateau_r + 12.0;
    let forest = Box::new(move |d: &Draft, p: Point| -> bool {
        let r = len(p[0], p[1]);
        if r < bowl_clear
            || r < forest_min_r
            || d.base_distance(p) < base_clear
            || d.road_distance(p) < 5.0
            || d.near_building(p, 5.5)
            || d.fields.iter().any(|f| f.contains(p, 2.5))
        {
            return false;
        }
        if d.cliffs
            .iter()
            .any(|c| dist(p, c.p) < c.rx.max(c.rz) * 1.15 + 4.0)
        {
            return false;
        }
        let warp = sin(p[0] * 0.11 + 1.6 * sin(p[1] * 0.065))
            * cos(p[1] * 0.10 - 1.3 * cos(p[0] * 0.075))
            + 0.40 * sin((p[0] - p[1]) * 0.055);
        warp > 0.24
    });

    Ok(Recipe {
        draft: d,
        forest: Some(forest),
    })
}
