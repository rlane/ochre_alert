//! Red-Rock Mesa / Canyon Divide: badlands canyon corridors separated by sheer 0-ramp crag ridge
//! walls, bold polygonal dual-ramp overlook mesas holding Tank-reachable Oil Derricks, and
//! bridge-less 0-ramp flat-top spires holding Air-only Oil Derricks.

use super::kit::*;
use super::{derricks_per_team, Recipe};
use crate::map_features::RoadKind;
use crate::map_layout::Reachability;
use crate::types::{BuildingKind, MapId};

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

struct ScrubGrove {
    p: Point,
    r: f64,
    phase: f64,
}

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

fn regular_polygon(center: Point, r: f64, sides: usize, angle: f64) -> Vec<Point> {
    (0..sides)
        .map(|k| {
            let a = angle + (k as f64 + 0.5) * TAU / sides as f64;
            [center[0] + cos(a) * r, center[1] + sin(a) * r]
        })
        .collect()
}

fn near_any_cliff_outer(d: &Draft, q: Point, pad: f64) -> bool {
    d.cliffs
        .iter()
        .any(|c| dist(q, c.p) < c.rx.max(c.rz) + 4.5 + pad)
}

pub(super) fn recipe(dice: &Dice, teams: u8, size: u32) -> Result<Recipe, &'static str> {
    let scale = f64::from(size) / 256.0;
    let per_team = derricks_per_team(MapId::RedRockMesa, teams, size);
    let air_per_team = usize::from(per_team >= 2);
    let tank_per_team = per_team - air_per_team;

    let base_angle = match teams {
        3 => -PI / 2.0,
        2 => PI + dice.knob("base angle", -PI / 14.0, PI / 14.0),
        _ => PI + dice.knob("base angle", -PI / 16.0, PI / 16.0),
    };
    let corner = 181.0 * scale;
    let edge_at = |a: f64| corner / (cos(a).abs() + sin(a).abs());
    let turn = TAU / f64::from(teams);
    let half = turn * 0.5;
    let min_base_edge = (0..teams)
        .map(|i| edge_at(base_angle + f64::from(i) * turn))
        .fold(f64::MAX, f64::min);
    let far = scale
        * match teams {
            2 => 116.0,
            3 => 88.0,
            _ => 112.0,
        };
    let base_margin = match teams {
        3 => 26.0 * scale.max(0.85),
        _ => 36.0 * scale.max(0.85),
    };
    let base_r = far.min(min_base_edge - base_margin);
    let base = polar(base_r, base_angle);

    let mut d = Draft::new(teams, size, base);
    let hwy_hw = 3.5;

    let mut tank_placed = 0usize;
    let mut air_placed = 0usize;
    let mut preferred_flank_derricks: Vec<Point> = Vec::new();

    if teams == 2 {
        // 2T: 3 parallel canyon corridors divided by 0-ramp crag ridge walls, 2 opposing
        // polygonal dual-ramp overlook mesas flanking the central highway kill-zone, and
        // 2 tall 0-ramp flat-top Air-only spires in the outer badlands wings.
        let axis_ang = base_angle + PI;
        let axis = polar(1.0, axis_ang);
        let perp = polar(1.0, axis_ang + PI / 2.0);
        let pt = |along: f64, across: f64| {
            [
                axis[0] * along + perp[0] * across,
                axis[1] * along + perp[1] * across,
            ]
        };

        // 1. Central canyon highway running straight & unbroken between bases through the kill-zone.
        let next_base = d.rotate(1, base);
        d.push_road(vec![base, next_base], hwy_hw, RoadKind::Highway, false);

        // 2. Dual-ramp polygonal overlook mesas (1 per team, mirrored across central highway).
        let (mesa_rx, mesa_rz) = match size {
            192 => (15.5, 12.5),
            256 => (19.5, 15.5),
            320 => (23.0, 18.5),
            _ => (26.5, 21.0),
        };
        let mesa_along = -base_r * dice.knob("mesa along", 0.30, 0.36);
        let mesa_across = mesa_rz + 11.5;
        let mesa_p = pt(mesa_along, mesa_across);
        let portal_hw = match size {
            192 => 7.2,
            256 => 7.6,
            _ => 8.2,
        };
        let portal_back = pt(mesa_along - mesa_rx * 0.90, mesa_across);
        let portal_front = pt(mesa_along + mesa_rx * 0.90, mesa_across);
        d.add_cliff_spec(CliffSpec {
            p: mesa_p,
            rx: mesa_rx,
            rz: mesa_rz,
            angle: axis_ang,
            top_height: 4.1,
            ramps: Vec::new(),
            polygon: oval_oct_polygon(mesa_p, mesa_rx, mesa_rz, axis_ang),
            ramp_portals: vec![
                [portal_back[0], portal_back[1], portal_hw],
                [portal_front[0], portal_front[1], portal_hw],
            ],
            allow_spawn: false,
            flat_top: true,
        });

        // Place Tank-reachable Oil Derrick on top of each dual-ramp overlook mesa.
        if tank_placed < tank_per_team
            && d.place(
                BuildingKind::OilDerrick,
                mesa_p,
                Placing {
                    loose: false,
                    gap: Some(3.0),
                },
            )
        {
            tank_placed += 1;
        }

        // 3. Sheer 0-ramp impassable crag ridge walls separating center lane from flank canyons.
        let (crag_rx, crag_rz) = match size {
            192 => (18.5, 6.8),
            256 => (25.0, 8.8),
            320 => (31.0, 10.5),
            _ => (37.0, 12.0),
        };
        let crag_along = base_r * dice.knob("crag along", 0.11, 0.17);
        let crag_across = match size {
            192 => 42.5,
            256 => 54.0,
            320 => 68.0,
            _ => 82.0,
        };
        let crag_p = pt(crag_along, crag_across);
        d.add_cliff_spec(CliffSpec {
            p: crag_p,
            rx: crag_rx,
            rz: crag_rz,
            angle: axis_ang,
            top_height: 4.5,
            ramps: Vec::new(),
            polygon: oval_oct_polygon(crag_p, crag_rx, crag_rz, axis_ang),
            ramp_portals: Vec::new(),
            allow_spawn: false,
            flat_top: false,
        });

        // 4. Two outer flank canyon highways leaving `base` at exact 90° T-junctions and
        //    sweeping smoothly outside the 0-ramp crag walls.
        let flank_across = match size {
            192 => 65.5,
            256 => 84.0,
            320 => 105.0,
            _ => 126.0,
        };
        let flank_shoulder = flank_across * 0.85;
        let stem = (12.0 * scale).clamp(11.0, 18.0);
        let r_arc = (14.0 * scale).clamp(12.0, 20.0);
        let stem_a = pt(-base_r, stem);
        let stem_b = pt(base_r, stem);
        let mid_flank = pt(0.0, flank_across);
        let mut flank_pts = vec![base];
        flank_pts.extend(cubic_bezier(
            stem_a,
            pt(-base_r, stem + r_arc),
            pt(-base_r * 0.52, flank_across),
            mid_flank,
            16,
        ));
        flank_pts.extend(
            cubic_bezier(
                mid_flank,
                pt(base_r * 0.52, flank_across),
                pt(base_r, stem + r_arc),
                stem_b,
                16,
            )
            .into_iter()
            .skip(1),
        );
        flank_pts.push(next_base);
        for i in 0..d.teams {
            let rot = flank_pts.iter().map(|&p| d.rotate(i, p)).collect();
            d.push_road(rot, hwy_hw, RoadKind::Highway, false);
        }

        // 5. Large/huge maps add a second pair of outer dual-ramp overlook mesas & crag buttresses
        //    so terrain verticality remains commanding at 320 and 384 scale.
        if size >= 320 {
            let ov_along = -base_r * 0.58;
            let ov_across = -flank_across * 0.42;
            let ov_rx = if size >= 384 { 20.0 } else { 16.5 };
            let ov_rz = if size >= 384 { 15.0 } else { 12.5 };
            let ov_p = pt(ov_along, ov_across);
            let ov_ok = d.orbit(ov_p).iter().all(|&q| {
                d.in_map(q, ov_rx + 8.0)
                    && d.road_distance(q) > ov_rx * 0.82 + 4.5
                    && d.base_distance(q) > 40.0 + ov_rx
                    && !near_any_cliff_outer(&d, q, ov_rx + 4.0)
            });
            if ov_ok {
                let p_a = pt(ov_along - ov_rx * 0.88, ov_across);
                let p_b = pt(ov_along + ov_rx * 0.88, ov_across);
                d.add_cliff_spec(CliffSpec {
                    p: ov_p,
                    rx: ov_rx,
                    rz: ov_rz,
                    angle: axis_ang,
                    top_height: 4.0,
                    ramps: Vec::new(),
                    polygon: oval_oct_polygon(ov_p, ov_rx, ov_rz, axis_ang),
                    ramp_portals: vec![[p_a[0], p_a[1], 7.4], [p_b[0], p_b[1], 7.4]],
                    allow_spawn: false,
                    flat_top: true,
                });
                if tank_placed < tank_per_team
                    && d.place(
                        BuildingKind::OilDerrick,
                        ov_p,
                        Placing {
                            loose: false,
                            gap: Some(3.0),
                        },
                    )
                {
                    tank_placed += 1;
                }
            }
        }

        // 6. Air-only flat-top spires (0 ramps, flat_top: true, generous >= 16.5-22.0 tile radius).
        if air_per_team > 0 {
            let spire_r = match size {
                192 => 16.5,
                256 => 18.5,
                320 => 20.5,
                _ => 22.0,
            };
            let wing_edge = d.edge(axis_ang + PI / 2.0);
            let spire_across = (flank_across + hwy_hw + spire_r + 11.0)
                .min(wing_edge - spire_r - 12.0)
                .max(flank_across + hwy_hw + spire_r + 7.5);
            let spire_along = dice.knob("spire along", -6.0, 6.0) * scale;
            let spire_p = pt(spire_along, spire_across);
            d.add_cliff_spec(CliffSpec {
                p: spire_p,
                rx: spire_r,
                rz: spire_r,
                angle: axis_ang,
                top_height: 4.4,
                ramps: Vec::new(),
                polygon: oval_oct_polygon(spire_p, spire_r, spire_r, axis_ang),
                ramp_portals: Vec::new(),
                allow_spawn: false,
                flat_top: true,
            });
            if d.place_with_reach(
                BuildingKind::OilDerrick,
                spire_p,
                Placing {
                    loose: false,
                    gap: Some(3.0),
                },
                Reachability::Air,
            ) {
                air_placed += 1;
            }
        }

        // Preferred canyon-floor flank derrick sites beside the outer canyon highways.
        preferred_flank_derricks.push(pt(-base_r * 0.44, flank_shoulder + 12.0));
        preferred_flank_derricks.push(pt(base_r * 0.44, flank_shoulder + 12.0));
        preferred_flank_derricks.push(pt(-base_r * 0.14, flank_across + 12.0));
        preferred_flank_derricks.push(pt(base_r * 0.14, -flank_across - 12.0));
    } else if teams == 3 {
        // 3T: radial canyon spokes converging on a central 3-ramp mesa stronghold, separated from
        // the outer canyon ring highway by 3 impassable 0-ramp crag walls, with 3 Air-only spires
        // in the outer sectors on Medium+.
        let center_r = match size {
            192 => 20.5,
            256 => 26.5,
            320 => 32.5,
            _ => 38.0,
        };
        let portal_hw = match size {
            192 => 7.4,
            256 => 7.8,
            _ => 8.4,
        };
        let portals: Vec<[f64; 3]> = (0..3)
            .map(|i| {
                let p = polar(center_r * 0.92, base_angle + f64::from(i) * turn);
                [p[0], p[1], portal_hw]
            })
            .collect();
        d.push_cliff_spec(CliffSpec {
            p: [0.0, 0.0],
            rx: center_r,
            rz: center_r,
            angle: base_angle,
            top_height: 4.1,
            ramps: Vec::new(),
            polygon: regular_polygon([0.0, 0.0], center_r, 9, base_angle),
            ramp_portals: portals,
            allow_spawn: false,
            flat_top: true,
        });

        // Radial canyon spokes straight up each of the 3 ramp portals into the central hub.
        d.add_road(&[base, [0.0, 0.0]], hwy_hw, RoadKind::Highway);

        let min_div_edge = (0..3)
            .map(|i| d.edge(base_angle + half + f64::from(i) * turn))
            .fold(f64::MAX, f64::min);
        let outer_r = if air_per_team > 0 {
            (base_r * 0.74).min(min_div_edge * 0.52)
        } else {
            (base_r * 0.84).min(min_div_edge - 24.0 * scale.max(0.85))
        };
        let next_base = d.rotate(1, base);
        let outer_mid = polar(outer_r, base_angle + half);
        let t0 = polar(1.0, base_angle + PI / 2.0);
        let t_mid = polar(1.0, base_angle + half + PI / 2.0);
        let t1 = polar(1.0, base_angle + turn - PI / 2.0);
        let stem = (9.5 * scale).clamp(8.5, 13.0);
        let stem_a = [base[0] + t0[0] * stem, base[1] + t0[1] * stem];
        let stem_b = [next_base[0] + t1[0] * stem, next_base[1] + t1[1] * stem];
        let lead = (dist(stem_a, outer_mid) * 0.34).max(7.0);
        let mut ring_pts = vec![base];
        ring_pts.extend(cubic_bezier(
            stem_a,
            [stem_a[0] + t0[0] * lead, stem_a[1] + t0[1] * lead],
            [
                outer_mid[0] - t_mid[0] * lead,
                outer_mid[1] - t_mid[1] * lead,
            ],
            outer_mid,
            12,
        ));
        ring_pts.extend(
            cubic_bezier(
                outer_mid,
                [
                    outer_mid[0] + t_mid[0] * lead,
                    outer_mid[1] + t_mid[1] * lead,
                ],
                [stem_b[0] + t1[0] * lead, stem_b[1] + t1[1] * lead],
                stem_b,
                12,
            )
            .into_iter()
            .skip(1),
        );
        ring_pts.push(next_base);
        for i in 0..d.teams {
            let rot = ring_pts.iter().map(|&p| d.rotate(i, p)).collect();
            d.push_road(rot, hwy_hw, RoadKind::Highway, false);
        }

        // 3 impassable 0-ramp crag ridge walls separating the central stronghold from outer ring.
        let crag_r = (center_r + outer_r) * 0.51;
        let (crag_rx, crag_rz) = match size {
            192 => (13.5, 5.2),
            256 => (18.5, 6.4),
            320 => (23.5, 7.8),
            _ => (28.0, 9.2),
        };
        let crag_p = polar(crag_r, base_angle + half);
        let crag_ang = base_angle + half + PI / 2.0;
        d.add_cliff_spec(CliffSpec {
            p: crag_p,
            rx: crag_rx,
            rz: crag_rz,
            angle: crag_ang,
            top_height: 4.5,
            ramps: Vec::new(),
            polygon: oval_oct_polygon(crag_p, crag_rx, crag_rz, crag_ang),
            ramp_portals: Vec::new(),
            allow_spawn: false,
            flat_top: false,
        });

        // 3 Tank-reachable Oil Derricks perched on the central 3-ramp mesa stronghold.
        if tank_placed < tank_per_team {
            let mesa_derrick = polar(center_r * 0.50, base_angle + half);
            if d.place(
                BuildingKind::OilDerrick,
                mesa_derrick,
                Placing {
                    loose: false,
                    gap: Some(3.0),
                },
            ) {
                tank_placed += 1;
            }
        }

        // 3 Air-only flat-top spires in the outer canyon sectors on Medium+.
        if air_per_team > 0 {
            let spire_r = match size {
                256 => 16.5,
                320 => 19.0,
                _ => 21.5,
            };
            let spire_pos_r = (min_div_edge - spire_r - 12.0).max(outer_r + hwy_hw + spire_r + 7.5);
            let spire_p = polar(spire_pos_r, base_angle + half);
            d.add_cliff_spec(CliffSpec {
                p: spire_p,
                rx: spire_r,
                rz: spire_r,
                angle: base_angle + half,
                top_height: 4.4,
                ramps: Vec::new(),
                polygon: oval_oct_polygon(spire_p, spire_r, spire_r, base_angle + half),
                ramp_portals: Vec::new(),
                allow_spawn: false,
                flat_top: true,
            });
            if d.place_with_reach(
                BuildingKind::OilDerrick,
                spire_p,
                Placing {
                    loose: false,
                    gap: Some(3.0),
                },
                Reachability::Air,
            ) {
                air_placed += 1;
            }
        }

        preferred_flank_derricks.push(polar(outer_r + 12.0, base_angle + half * 0.56));
        preferred_flank_derricks.push(polar(outer_r + 12.0, base_angle - half * 0.56));
    } else {
        // 4T: 4 canyon approaches around mirrored inner dual-ramp mesas and 0-ramp ridge walls,
        // framed by an outer canyon ring highway and 4 Air-only flat-top spires on Medium+.
        let div_ang = base_angle + half;
        let div_edge = d.edge(div_ang);
        let next_base = d.rotate(1, base);

        // 4 radial canyon approaches meeting cleanly at the central crossroads.
        d.add_road(&[base, [0.0, 0.0]], hwy_hw, RoadKind::Highway);

        // Outer canyon ring highway connecting neighboring bases.
        let outer_r = if air_per_team > 0 {
            div_edge * 0.555
        } else {
            div_edge * 0.76
        };
        let outer_mid = polar(outer_r, div_ang);
        let t0 = polar(1.0, base_angle + PI / 2.0);
        let t_mid = polar(1.0, div_ang + PI / 2.0);
        let t1 = polar(1.0, base_angle + turn - PI / 2.0);
        let stem = (9.5 * scale).clamp(8.5, 13.0);
        let stem_a = [base[0] + t0[0] * stem, base[1] + t0[1] * stem];
        let stem_b = [next_base[0] + t1[0] * stem, next_base[1] + t1[1] * stem];
        let lead = (dist(stem_a, outer_mid) * 0.34).max(7.0);
        let mut ring_pts = vec![base];
        ring_pts.extend(cubic_bezier(
            stem_a,
            [stem_a[0] + t0[0] * lead, stem_a[1] + t0[1] * lead],
            [
                outer_mid[0] - t_mid[0] * lead,
                outer_mid[1] - t_mid[1] * lead,
            ],
            outer_mid,
            12,
        ));
        ring_pts.extend(
            cubic_bezier(
                outer_mid,
                [
                    outer_mid[0] + t_mid[0] * lead,
                    outer_mid[1] + t_mid[1] * lead,
                ],
                [stem_b[0] + t1[0] * lead, stem_b[1] + t1[1] * lead],
                stem_b,
                12,
            )
            .into_iter()
            .skip(1),
        );
        ring_pts.push(next_base);
        for i in 0..d.teams {
            let rot = ring_pts.iter().map(|&p| d.rotate(i, p)).collect();
            d.push_road(rot, hwy_hw, RoadKind::Highway, false);
        }

        // 4 mirrored dual-ramp polygonal overlook mesas tucked between adjacent radial highways.
        let mesa_r = match size {
            192 => 27.5,
            256 => 32.5,
            320 => 40.5,
            _ => 48.5,
        };
        let (mesa_rx, mesa_rz) = match size {
            192 => (12.0, 9.2),
            256 => (14.2, 10.6),
            320 => (17.5, 13.0),
            _ => (21.0, 15.5),
        };
        let mesa_p = polar(mesa_r, div_ang);
        let tang_ang = div_ang + PI / 2.0;
        let tang = polar(1.0, tang_ang);
        let portal_hw = match size {
            192 => 6.6,
            256 => 7.0,
            _ => 7.6,
        };
        let p_a = [
            mesa_p[0] + tang[0] * mesa_rx * 0.88,
            mesa_p[1] + tang[1] * mesa_rx * 0.88,
        ];
        let p_b = [
            mesa_p[0] - tang[0] * mesa_rx * 0.88,
            mesa_p[1] - tang[1] * mesa_rx * 0.88,
        ];
        d.add_cliff_spec(CliffSpec {
            p: mesa_p,
            rx: mesa_rx,
            rz: mesa_rz,
            angle: tang_ang,
            top_height: 4.1,
            ramps: Vec::new(),
            polygon: oval_oct_polygon(mesa_p, mesa_rx, mesa_rz, tang_ang),
            ramp_portals: vec![[p_a[0], p_a[1], portal_hw], [p_b[0], p_b[1], portal_hw]],
            allow_spawn: false,
            flat_top: true,
        });

        // Tank-reachable Oil Derrick perched on each mirrored dual-ramp overlook mesa.
        if tank_placed < tank_per_team
            && d.place(
                BuildingKind::OilDerrick,
                mesa_p,
                Placing {
                    loose: false,
                    gap: Some(3.0),
                },
            )
        {
            tank_placed += 1;
        }

        // 4 mirrored 0-ramp inner ridge walls between the inner mesas and outer ring highway.
        let crag_r = match size {
            192 => 51.0,
            256 => 55.0,
            320 => 68.5,
            _ => 82.0,
        };
        let (crag_rx, crag_rz) = match size {
            192 => (14.5, 4.8),
            256 => (18.0, 5.2),
            320 => (23.0, 6.8),
            _ => (28.0, 8.2),
        };
        let crag_p = polar(crag_r, div_ang);
        d.add_cliff_spec(CliffSpec {
            p: crag_p,
            rx: crag_rx,
            rz: crag_rz,
            angle: tang_ang,
            top_height: 4.5,
            ramps: Vec::new(),
            polygon: oval_oct_polygon(crag_p, crag_rx, crag_rz, tang_ang),
            ramp_portals: Vec::new(),
            allow_spawn: false,
            flat_top: false,
        });

        // 4 Air-only flat-top spires in the outer canyon edges on Medium+.
        if air_per_team > 0 {
            let spire_r = match size {
                256 => 16.5,
                320 => 19.0,
                _ => 21.5,
            };
            let spire_pos_r = (div_edge - spire_r - 10.5).max(outer_r + hwy_hw + spire_r + 7.5);
            let spire_p = polar(spire_pos_r, div_ang);
            d.add_cliff_spec(CliffSpec {
                p: spire_p,
                rx: spire_r,
                rz: spire_r,
                angle: div_ang,
                top_height: 4.4,
                ramps: Vec::new(),
                polygon: oval_oct_polygon(spire_p, spire_r, spire_r, div_ang),
                ramp_portals: Vec::new(),
                allow_spawn: false,
                flat_top: true,
            });
            if d.place_with_reach(
                BuildingKind::OilDerrick,
                spire_p,
                Placing {
                    loose: false,
                    gap: Some(3.0),
                },
                Reachability::Air,
            ) {
                air_placed += 1;
            }
        }

        preferred_flank_derricks.push(polar(outer_r + 12.0, base_angle + half * 0.50));
        preferred_flank_derricks.push(polar(outer_r + 12.0, base_angle - half * 0.50));
    }

    if air_placed < air_per_team {
        return Err("could not place air-only spire derrick");
    }

    // Place any remaining Tank-reachable canyon-floor Oil Derricks along the flank corridors.
    let mut rng = dice.scatter("derricks");
    for &cand in &preferred_flank_derricks {
        if tank_placed >= tank_per_team {
            break;
        }
        let p = [
            cand[0] + rng.range(-4.0, 4.0),
            cand[1] + rng.range(-4.0, 4.0),
        ];
        let ok = d.orbit(p).iter().all(|&q| {
            d.in_map(q, 14.0)
                && d.base_distance(q) >= 34.0
                && d.road_distance(q) > 4.0
                && d.road_distance(q) < 26.0
                && !near_any_cliff_outer(&d, q, 4.5)
        });
        if ok
            && d.place(
                BuildingKind::OilDerrick,
                p,
                Placing {
                    loose: false,
                    gap: Some(3.2),
                },
            )
        {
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
                d.in_map(q, 14.0)
                    && d.base_distance(q) >= 32.0
                    && d.road_distance(q) > 4.0
                    && d.road_distance(q) < 28.0
                    && !near_any_cliff_outer(&d, q, 4.5)
            });
            if ok
                && d.place(
                    BuildingKind::OilDerrick,
                    p,
                    Placing {
                        loose: false,
                        gap: Some(3.2),
                    },
                )
            {
                tank_placed += 1;
            }
        }
    }
    if tank_placed < tank_per_team {
        return Err("too few tank derricks");
    }

    // Mixed canyon outposts & badlands settlements (`CivilianLarge` + `CivilianSmall`) along both
    // canyon highways and outer badlands outskirts so garrison gameplay & visual richness shine.
    let mut bld_rng = dice.scatter("outposts");
    let target_large: usize = match size {
        192 => 2,
        256 => 3,
        320 => 4,
        _ => 5,
    };
    let target_small: usize = match size {
        192 => 4,
        256 => 6,
        320 => 8,
        _ => 10,
    };
    let mut placed_large = 0usize;
    let mut placed_small = 0usize;

    // Half roadside canyon outposts, half outer badlands outskirts.
    for pass in 0..2 {
        let want_l = if pass == 0 {
            target_large.div_ceil(2)
        } else {
            target_large
        };
        let want_s = if pass == 0 {
            target_small.div_ceil(2)
        } else {
            target_small
        };
        for _ in 0..5000 {
            if placed_large >= want_l && placed_small >= want_s {
                break;
            }
            let p = d.random_point(&mut bld_rng, 12.0);
            let ok = d.orbit(p).iter().all(|&q| {
                let rd = d.road_distance(q);
                let road_ok = if pass == 0 {
                    rd > 4.5 && rd < 14.0
                } else {
                    rd > 4.5
                };
                d.in_map(q, 12.0)
                    && road_ok
                    && d.base_distance(q) >= 32.0
                    && !near_any_cliff_outer(&d, q, 4.0)
            });
            if !ok {
                continue;
            }
            if placed_large < want_l
                && d.place(
                    BuildingKind::CivilianLarge,
                    p,
                    Placing {
                        loose: false,
                        gap: Some(3.8),
                    },
                )
            {
                placed_large += 1;
            } else if placed_small < want_s
                && d.place(
                    BuildingKind::CivilianSmall,
                    p,
                    Placing {
                        loose: false,
                        gap: Some(3.5),
                    },
                )
            {
                placed_small += 1;
            }
        }
    }

    // Organic scattered dry olive badlands scrub pockets (never regular grid patterns, never on
    // highways, mesa tops, spire tops, or base staging flats).
    let scrub_min_r = 0.28 * f64::from(size);
    let mut scrub_rng = dice.scatter("scrub");
    let mut groves: Vec<ScrubGrove> = Vec::new();
    let wanted_groves = ((match size {
        192 => 10.0,
        256 => 16.0,
        320 => 24.0,
        _ => 34.0,
    }) * (2.0 / f64::from(teams)).max(0.55))
    .round() as usize;
    for _ in 0..6000 {
        if groves.len() >= wanted_groves * d.teams {
            break;
        }
        let p = d.random_point(&mut scrub_rng, 6.0);
        let r = scrub_rng.range(5.0, 12.0) * scale.clamp(0.8, 1.2);
        let ok = d.orbit(p).iter().all(|&q| {
            len(q[0], q[1]) >= scrub_min_r
                && d.base_distance(q) >= 34.0 + r * 0.4
                && d.road_distance(q) >= 6.5
                && !d.near_building(q, r * 0.5 + 5.5)
                && !d
                    .cliffs
                    .iter()
                    .any(|c| dist(q, c.p) < c.rx.max(c.rz) + r * 0.5 + 7.0)
        });
        if ok && !groves.iter().any(|g| dist(g.p, p) < (g.r + r) * 0.85 + 5.0) {
            let phase = scrub_rng.range(0.0, TAU);
            for i in 0..d.teams {
                groves.push(ScrubGrove {
                    p: d.rotate(i, p),
                    r,
                    phase: phase - i as f64 * turn,
                });
            }
        }
    }
    let forest = Box::new(move |d: &Draft, p: Point| -> bool {
        let r = len(p[0], p[1]);
        if r < scrub_min_r
            || d.base_distance(p) < 34.0
            || d.road_distance(p) < 6.0
            || d.near_building(p, 6.0)
        {
            return false;
        }
        if d.cliffs.iter().any(|c| dist(p, c.p) < c.rx.max(c.rz) + 7.5) {
            return false;
        }
        let Some(g) = groves.iter().find(|g| dist(p, g.p) < g.r * 1.48) else {
            return false;
        };
        let a = atan2(p[1] - g.p[1], p[0] - g.p[0]) - g.phase;
        let shape = 1.0 + 0.24 * sin(3.0 * a) + 0.14 * cos(5.0 * a) + 0.08 * sin(7.0 * a);
        dist(g.p, p) < g.r * shape
    });

    Ok(Recipe {
        draft: d,
        forest: Some(forest),
    })
}
