//! Great Lake / Twin Peninsulas: a massive central deep lake (~35–40% of map area) framed by
//! unbroken sweeping outer shore highways, a central Oil Derrick island linked by straight
//! destructible highway bridges (twin parallel spans per side on 2T; 1 radial span per team on
//! 3T/4T), bridge-less offshore Air-only islets, and rich lakeside villages, fields, bluffs, and
//! pine groves.

use super::kit::*;
use super::{derricks_per_team, Recipe};
use crate::map_features::{CropKind, RoadKind};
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

/// Outermost water shoreline radius along ray `angle` starting from `start_r` outward.
fn outer_shore_radius(d: &Draft, angle: f64, start_r: f64) -> f64 {
    let max_r = d.edge(angle) - 4.0;
    let mut last_water = start_r;
    let mut r = start_r;
    while r <= max_r {
        if d.shore_distance(polar(r, angle)) < 0.0 {
            last_water = r;
        }
        r += 0.5;
    }
    last_water
}

struct Grove {
    p: Point,
    r: f64,
    phase: f64,
}

pub(super) fn recipe(dice: &Dice, teams: u8, size: u32) -> Result<Recipe, &'static str> {
    let two = teams == 2;
    let three = teams == 3;
    let scale = f64::from(size) / 256.0;

    let base_angle = match teams {
        3 => -PI / 2.0,
        2 => PI + dice.knob("base angle", -0.09, 0.09),
        _ => PI + dice.knob("base angle", -0.05, 0.05),
    };
    let turn = TAU / f64::from(teams);
    let half = turn * 0.5;
    let flank_angle = base_angle + half;

    let (along, side) = (polar(1.0, base_angle), polar(1.0, base_angle + PI / 2.0));
    let pt = |a: f64, s: f64| [along[0] * a + side[0] * s, along[1] * a + side[1] * s];

    // Base placement: near diamond corners for 2T/4T and symmetric shore bays for 3T.
    let base_r = if three {
        let edge_30 =
            (181.0 * scale) / (cos(base_angle + turn).abs() + sin(base_angle + turn).abs());
        let margin = 22.0 + 6.5 * scale;
        (102.0 * scale).min(edge_30 - margin)
    } else {
        let edge_base = (181.0 * scale) / (cos(base_angle).abs() + sin(base_angle).abs());
        let margin = 35.0 + 8.0 * scale.min(1.4);
        let far = if two { 126.0 * scale } else { 127.0 * scale };
        far.min(edge_base - margin)
    };
    let base = polar(base_r, base_angle);
    let mut d = Draft::new(teams, size, base);
    d.derrick_forest_clearance = 7.2;

    let per_team = derricks_per_team(MapId::GreatLake, teams, size);
    let air_per_team = usize::from(per_team >= 2);
    let central_per_team = if two && per_team >= 5 { 2 } else { 1 };
    let shore_per_team = per_team.saturating_sub(air_per_team + central_per_team);

    let hwy_hw = 3.9;
    let bridge_width = 8.4;

    // -------------------------------------------------------------------------
    // 1. Massive central deep lake + central derrick island + Air-only islets
    // -------------------------------------------------------------------------
    let (ci_a, ci_b);
    let mut islet_centers: Vec<Point> = Vec::new();
    let islet_rad: f64;

    if two {
        let lake_a_base = if size <= 192 { 81.5 } else { 85.0 };
        let lake_a = (lake_a_base * scale * dice.knob("lake length", 0.97, 1.03))
            .min(base_r - 27.5 * scale.max(0.86));
        let lake_b = 105.5 * scale * dice.knob("lake width", 0.97, 1.03);
        d.push_water_body(WaterBodySpec::ellipse(
            [0.0, 0.0],
            lake_a,
            lake_b,
            base_angle,
            false,
        ));

        // Twin flank bays cradling the bridge-less Air-only islets (2-way orbited).
        let bay_rad = (28.0 * scale).max(24.0);
        let edge_flank = d.edge(flank_angle);
        let max_bay_outer = edge_flank - 24.0 * scale.max(0.88);
        let bay_r = (lake_b * 0.92).min(max_bay_outer - bay_rad);
        d.add_water_body(WaterBodySpec::circle(pt(0.0, bay_r), bay_rad, false));

        // Central derrick island (wider across flank axis to carry twin parallel bridges cleanly).
        ci_a = (26.0 * scale).clamp(21.5, 38.0);
        ci_b = (32.0 * scale).clamp(27.5, 46.0);
        d.push_water_body(WaterBodySpec::ellipse(
            [0.0, 0.0],
            ci_a,
            ci_b,
            base_angle,
            true,
        ));

        // Offshore Air-only islets inside the flank bays.
        islet_rad = (14.2 * scale).clamp(13.0, 17.5);
        let islet_p = pt(0.0, bay_r - 0.8 * scale);
        if air_per_team > 0 {
            d.add_water_body(WaterBodySpec::circle(islet_p, islet_rad, true));
            islet_centers.push(islet_p);
        }

        // Twin long destructible highway bridges per side (4 spans total).
        let bridge_sep = (14.2 * scale).clamp(13.4, 20.0);
        let a_island = ci_a * (1.0 - (bridge_sep / ci_b).powi(2)).max(0.25).sqrt();
        let a_outer = lake_a * (1.0 - (bridge_sep / lake_b).powi(2)).max(0.25).sqrt();
        let inland = 4.4;
        let a_in = a_island - inland;
        let a_out = a_outer + inland;
        let span_len = a_out - a_in;
        let span_mid = (a_in + a_out) * 0.5;
        let ramp_straight = a_out + 3.2 + 1.8;

        // Clean 90° T-collector ahead of each base so no two highway arms ever meet at < 40°:
        // base -> cross_pt (single straight trunk), perpendicular crossbar out to ±bridge_sep,
        // smooth 90° quarter-circle Bezier bend into dead-straight twin bridge decks.
        // Keep r_arc >= 7.2 so inner curb radius (r_arc - hwy_hw >= 3.3) never pinches on 192.
        let r_arc = (7.8 * scale).clamp(7.2, 11.0);
        let cross_a = (ramp_straight + r_arc + 1.4).min(base_r - 12.0);
        let cross_pt = pt(cross_a, 0.0);
        d.add_road(&[base, cross_pt], hwy_hw, RoadKind::Highway);

        // Quarter-circle cubic Bezier constant k ≈ 0.5523 for a C1-smooth 90° bend.
        let k = 0.552_284_75;
        let make_arm = |sep: f64| {
            let s_sign = sep.signum();
            let p_turn_start = pt(cross_a, sep - s_sign * r_arc);
            let p_turn_end = pt(cross_a - r_arc, sep);
            let c1 = pt(cross_a, sep - s_sign * r_arc * (1.0 - k));
            let c2 = pt(cross_a - r_arc * (1.0 - k), sep);
            let mut pts = vec![cross_pt];
            if (sep.abs() - r_arc) > 0.5 {
                pts.push(p_turn_start);
            }
            let arc = cubic_bezier(p_turn_start, c1, c2, p_turn_end, 12);
            pts.extend(arc.into_iter().skip(1));
            pts.push(pt(ramp_straight, sep));
            pts
        };
        let arm_pos = make_arm(bridge_sep);
        let arm_neg = make_arm(-bridge_sep);
        for (sign, arm_in, arm_opp) in [(1.0, &arm_pos, &arm_neg), (-1.0, &arm_neg, &arm_pos)] {
            let sep = sign * bridge_sep;
            d.add_bridge_ex(
                pt(span_mid, sep),
                base_angle,
                span_len,
                bridge_width,
                false,
                true,
            );
            // Single continuous highway with dead-straight [b_in, b_out] span across BOTH bridges
            // and the central island (0.0° angle error, 0.0m lateral offset) + exact 180°-symmetric
            // 90° collector arms from each peninsula's T-junction.
            let mut hwy_pts = arm_in.clone();
            hwy_pts.extend(arm_opp.iter().rev().map(|&p| d.rotate(1, p)));
            d.push_road(hwy_pts, hwy_hw, RoadKind::Highway, false);
        }
    } else if three {
        // 3T: Massive central deep lake + 3 broad inter-team bays framing 3 shore peninsulas.
        let r_main = (base_r - 22.5 * scale.max(0.84)).max(52.0 * scale);
        d.push_water_body(WaterBodySpec::circle([0.0, 0.0], r_main, false));

        let bay_edge = d
            .edge(flank_angle)
            .min(d.edge(flank_angle + turn))
            .min(d.edge(flank_angle + 2.0 * turn));
        let bay_outer = (bay_edge - 20.5 * scale.max(0.84)).max(r_main + 24.0 * scale);
        let bay_rad =
            (46.5 * scale * dice.knob("bay width", 0.97, 1.03)).min((bay_outer - 10.0) * 0.67);
        let bay_center_r = bay_outer - bay_rad;
        d.add_water_body(WaterBodySpec::circle(
            polar(bay_center_r, flank_angle),
            bay_rad,
            false,
        ));

        ci_a = (24.0 * scale).clamp(20.0, 34.0);
        ci_b = ci_a;
        d.push_water_body(WaterBodySpec::circle([0.0, 0.0], ci_a, true));

        islet_rad = (13.6 * scale).clamp(13.0, 17.0);
        if air_per_team > 0 {
            let islet_r =
                (bay_outer - islet_rad - 11.5 * scale.max(0.95)).max(ci_a + islet_rad + 12.0);
            let islet_p = polar(islet_r, flank_angle);
            d.add_water_body(WaterBodySpec::circle(islet_p, islet_rad, true));
            islet_centers.push(islet_p);
        }

        // 1 straight radial destructible bridge per team (3 spans total).
        let a_outer = outer_shore_radius(&d, base_angle, ci_a + 4.0);
        let inland = 4.4;
        let a_in = ci_a - inland;
        let a_out = a_outer + inland;
        d.add_bridge_ex(
            polar((a_in + a_out) * 0.5, base_angle),
            base_angle,
            a_out - a_in,
            bridge_width,
            false,
            true,
        );
        // Dead-straight radial highway from each base straight into the central hub (0.0° join).
        d.add_road(&[base, [0.0, 0.0]], hwy_hw, RoadKind::Highway);
    } else {
        // 4T: 90°-symmetric massive central lake + 4 diagonal bays + 4 corner peninsulas.
        let r_lake = (96.0 * scale * dice.knob("lake radius", 0.97, 1.03))
            .min(base_r - 25.5 * scale.max(0.84));
        d.push_water_body(WaterBodySpec::circle([0.0, 0.0], r_lake, false));

        let diag_edge = d.edge(flank_angle);
        let bay_outer = (r_lake + 6.5 * scale).min(diag_edge - 24.0 * scale.max(0.86));
        if bay_outer > r_lake + 1.5 {
            let bay_rad = 32.0 * scale;
            let bay_center_r = bay_outer - bay_rad;
            d.add_water_body(WaterBodySpec::circle(
                polar(bay_center_r, flank_angle),
                bay_rad,
                false,
            ));
        }

        ci_a = (25.0 * scale).clamp(21.0, 35.0);
        ci_b = ci_a;
        d.push_water_body(WaterBodySpec::circle([0.0, 0.0], ci_a, true));

        islet_rad = (13.6 * scale).clamp(13.0, 16.5);
        if air_per_team > 0 {
            let outer_diag = outer_shore_radius(&d, flank_angle, ci_a + 4.0);
            let islet_r = (ci_a + outer_diag) * 0.52;
            let islet_p = polar(islet_r, flank_angle);
            d.add_water_body(WaterBodySpec::circle(islet_p, islet_rad, true));
            islet_centers.push(islet_p);
        }

        // 1 straight radial destructible bridge per team (4 spans total).
        let a_outer = outer_shore_radius(&d, base_angle, ci_a + 4.0);
        let inland = 4.4;
        let a_in = ci_a - inland;
        let a_out = a_outer + inland;
        d.add_bridge_ex(
            polar((a_in + a_out) * 0.5, base_angle),
            base_angle,
            a_out - a_in,
            bridge_width,
            false,
            true,
        );
        // Dead-straight radial highway from each corner base into the central island hub.
        d.add_road(&[base, [0.0, 0.0]], hwy_hw, RoadKind::Highway);
    }

    // -------------------------------------------------------------------------
    // 2. Unbroken sweeping outer shore ring highways linking all bases
    // -------------------------------------------------------------------------
    {
        let next_base = d.rotate(1, base);
        let fracs: &[f64] = if two {
            &[0.18, 0.34, 0.50, 0.66, 0.82]
        } else {
            &[0.24, 0.50, 0.76]
        };
        let mut ring_pts = Vec::with_capacity(fracs.len() + 4);
        ring_pts.push(base);
        if two {
            // Leave `base` broadly (~75°) from the central trunk so the 3-way base junction
            // stays crisp with zero acute-angle curb overlap.
            let lead_s = 16.0 * scale.max(0.85);
            let p_out = pt(base_r - 3.5 * scale.max(0.85), lead_s);
            if d.in_map(p_out, 11.0) && d.shore_distance(p_out) > 8.0 {
                ring_pts.push(p_out);
            }
        }
        for &f in fracs {
            let ang = base_angle + turn * f;
            let shore_r = outer_shore_radius(&d, ang, ci_a + 4.0);
            let edge_r = d.edge(ang);
            let mid_r = (shore_r + edge_r) * 0.5;
            let min_r = shore_r + 9.0 * scale.max(0.82);
            let max_r = edge_r - 10.5 * scale.max(0.82);
            let target_r = mid_r.clamp(min_r.min(max_r), max_r);
            ring_pts.push(polar(target_r, ang));
        }
        if two {
            let lead_s = 16.0 * scale.max(0.85);
            let p_in = pt(-(base_r - 3.5 * scale.max(0.85)), lead_s);
            if d.in_map(p_in, 11.0) && d.shore_distance(p_in) > 8.0 {
                ring_pts.push(p_in);
            }
        }
        ring_pts.push(next_base);
        let smoothed = smooth(&ring_pts);
        if smoothed
            .iter()
            .any(|&p| d.shore_distance(p) < 3.8 || !d.in_map(p, 5.5))
        {
            return Err("outer shore highway too close to water or edge");
        }
        for i in 0..d.teams {
            let copy = smoothed.iter().map(|&p| d.rotate(i, p)).collect();
            d.push_road(copy, hwy_hw, RoadKind::Highway, false);
        }
    }

    // -------------------------------------------------------------------------
    // 3. Walkable polygonal lakeside overlook bluffs on large/huge (and roomy medium) shores
    // -------------------------------------------------------------------------
    if size >= 256 {
        let mut hill_rng = dice.scatter("bluffs");
        let h_rx = match size {
            256 => 11.0,
            320 => 13.5,
            _ => 16.0,
        };
        let h_rz = match size {
            256 => 6.8,
            320 => 7.8,
            _ => 9.0,
        };
        let portal_hw = if size >= 320 { 6.2 } else { 5.6 };
        let target_bluffs = if size >= 320 { 2 } else { 1 };
        let mut bluffs_placed = 0usize;
        for _ in 0..2400 {
            if bluffs_placed >= target_bluffs {
                break;
            }
            let ang = base_angle + hill_rng.range(0.18 * turn, 0.82 * turn);
            let edge_r = d.edge(ang);
            let shore_r = outer_shore_radius(&d, ang, ci_a + 4.0);
            if edge_r - shore_r < h_rz * 2.2 + 9.0 {
                continue;
            }
            let r = hill_rng.range(shore_r + h_rz + 4.0, edge_r - h_rz - 5.0);
            let hp = polar(r, ang);
            let tangent = ang + PI / 2.0;
            let poly = oval_oct_polygon(hp, h_rx, h_rz, tangent);
            let portal_off = polar(h_rx * 0.90, tangent);
            let portals = [
                [hp[0] + portal_off[0], hp[1] + portal_off[1]],
                [hp[0] - portal_off[0], hp[1] - portal_off[1]],
            ];
            let ok = d.orbit(hp).iter().all(|&q| {
                d.in_map(q, h_rz + 4.8)
                    && d.shore_distance(q) > h_rz + 2.8
                    && d.road_distance(q) > h_rz + 4.4
                    && d.base_distance(q) > h_rx + 28.0
                    && !d.near_bridge(q, h_rx + 4.0, h_rx + 4.0)
                    && !d
                        .cliffs
                        .iter()
                        .any(|c| dist(q, c.p) < c.rx.max(c.rz) + h_rx + 8.0)
            }) && poly.iter().all(|&v| {
                d.orbit(v).iter().all(|&ov| {
                    d.in_map(ov, 4.5) && d.shore_distance(ov) > 2.8 && d.road_distance(ov) > 4.2
                })
            }) && portals.iter().all(|&pt_p| {
                d.orbit(pt_p).iter().all(|&op| {
                    d.in_map(op, 5.5) && d.shore_distance(op) > 3.2 && d.road_distance(op) > 3.8
                })
            });
            if ok {
                d.add_cliff_spec(CliffSpec {
                    p: hp,
                    rx: h_rx,
                    rz: h_rz,
                    angle: tangent,
                    top_height: 3.3,
                    ramps: Vec::new(),
                    polygon: poly,
                    ramp_portals: vec![
                        [portals[0][0], portals[0][1], portal_hw],
                        [portals[1][0], portals[1][1], portal_hw],
                    ],
                    allow_spawn: false,
                    flat_top: false,
                });
                bluffs_placed += 1;
            }
        }
    }

    // -------------------------------------------------------------------------
    // 4. Oil Derricks: Central Island (Tank) + Offshore Islets (Air) + Outer Shore (Tank)
    // -------------------------------------------------------------------------
    let mut rng = dice.scatter("derricks");

    // 4a. Air-only offshore islet derricks (centered on each Air islet for generous Heli landing).
    let mut air_placed = 0usize;
    for &ic in &islet_centers {
        if air_placed >= air_per_team {
            break;
        }
        let mut ok_here = false;
        for try_idx in 0..16 {
            let jitter = if try_idx == 0 { 0.8 } else { 2.0 };
            let p = [
                ic[0] + rng.range(-jitter, jitter),
                ic[1] + rng.range(-jitter, jitter),
            ];
            if d.place_with_reach(
                BuildingKind::OilDerrick,
                p,
                Placing::default(),
                Reachability::Air,
            ) {
                air_placed += 1;
                ok_here = true;
                break;
            }
        }
        if !ok_here
            && d.place_with_reach(
                BuildingKind::OilDerrick,
                ic,
                Placing::default(),
                Reachability::Air,
            )
        {
            air_placed += 1;
        }
    }
    if air_placed < air_per_team {
        return Err("could not place air islet derrick");
    }

    // 4b. Central island Tank derricks.
    let mut central_placed = 0usize;
    if two {
        let cands = [
            pt(ci_a * 0.30, 1.4),
            pt(ci_a * 0.30, -1.4),
            pt(0.0, ci_b * 0.72),
            pt(0.0, -ci_b * 0.72),
            pt(ci_a * 0.36, 0.0),
            pt(ci_a * 0.18, ci_b * 0.68),
            pt(ci_a * 0.18, -ci_b * 0.68),
        ];
        for &base_cand in &cands {
            if central_placed >= central_per_team {
                break;
            }
            let p = [
                base_cand[0] + rng.range(-1.4, 1.4),
                base_cand[1] + rng.range(-1.0, 1.0),
            ];
            if d.place(
                BuildingKind::OilDerrick,
                p,
                Placing {
                    loose: false,
                    gap: Some(3.0),
                },
            ) {
                central_placed += 1;
            }
        }
    } else {
        let cands = [
            polar(ci_a * 0.50, base_angle + half),
            polar(ci_a * 0.44, base_angle + half),
            polar(ci_a * 0.56, base_angle + half),
            polar(ci_a * 0.48, base_angle + half * 0.85),
            polar(ci_a * 0.48, base_angle + half * 1.15),
        ];
        for &base_cand in &cands {
            if central_placed >= central_per_team {
                break;
            }
            let p = [
                base_cand[0] + rng.range(-1.2, 1.2),
                base_cand[1] + rng.range(-1.2, 1.2),
            ];
            if d.place(
                BuildingKind::OilDerrick,
                p,
                Placing {
                    loose: false,
                    gap: Some(2.6),
                },
            ) {
                central_placed += 1;
            }
        }
    }
    if central_placed < central_per_team {
        for _ in 0..4000 {
            if central_placed >= central_per_team {
                break;
            }
            let p = [rng.range(-ci_a, ci_a), rng.range(-ci_b, ci_b)];
            if len(p[0], p[1]) < ci_a.max(ci_b) - 4.0
                && d.place(
                    BuildingKind::OilDerrick,
                    p,
                    Placing {
                        loose: false,
                        gap: Some(2.5),
                    },
                )
            {
                central_placed += 1;
            }
        }
    }
    if central_placed < central_per_team {
        return Err("could not place central island derrick");
    }

    // 4c. Outer shore Tank derricks (scenic lakeside positions along the outer shore ring).
    let mut shore_placed = 0usize;
    let all_islets: Vec<Point> = islet_centers.iter().flat_map(|&p| d.orbit(p)).collect();
    let on_mainland = |p: Point| {
        len(p[0], p[1]) > ci_a.max(ci_b) + 12.0
            && !all_islets.iter().any(|&ic| dist(p, ic) < islet_rad + 10.0)
    };
    if shore_per_team > 0 {
        let pref_fracs: &[f64] = if two {
            &[0.26, 0.74, 0.36, 0.64, 0.50]
        } else {
            &[0.36, 0.64, 0.50, 0.28, 0.72]
        };
        for &f in pref_fracs {
            if shore_placed >= shore_per_team {
                break;
            }
            let ang = base_angle + turn * f;
            let shore_r = outer_shore_radius(&d, ang, ci_a + 4.0);
            let edge_r = d.edge(ang);
            for offset_r in [8.5, 12.5, 17.5, 23.0, 29.0] {
                let r = shore_r + offset_r;
                if r > edge_r - 12.0 {
                    continue;
                }
                let p = polar(r, ang + rng.range(-0.04, 0.04));
                let ok = d.orbit(p).iter().all(|&q| {
                    on_mainland(q)
                        && d.in_map(q, 11.0)
                        && d.base_distance(q) >= 36.0
                        && d.shore_distance(q) >= 6.8
                        && d.road_distance(q) > 4.2
                        && d.road_distance(q) < 26.0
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
                    shore_placed += 1;
                    break;
                }
            }
        }
        if shore_placed < shore_per_team {
            for _ in 0..8000 {
                if shore_placed >= shore_per_team {
                    break;
                }
                let p = d.random_point(&mut rng, 12.0);
                let ok = d.orbit(p).iter().all(|&q| {
                    on_mainland(q)
                        && d.base_distance(q) >= 36.0
                        && d.shore_distance(q) >= 6.8
                        && d.road_distance(q) > 4.2
                        && d.road_distance(q) < 30.0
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
                    shore_placed += 1;
                }
            }
        }
    }
    if shore_placed < shore_per_team {
        return Err("could not place outer shore derrick");
    }

    // -------------------------------------------------------------------------
    // 5. Mixed Lakeside Civilian Buildings (`CivilianLarge` + `CivilianSmall`)
    // -------------------------------------------------------------------------
    let mut bld_rng = dice.scatter("buildings");
    let target_large = match size {
        192 => 2,
        256 => 3,
        320 => 4,
        _ => 5,
    };
    let target_small = match size {
        192 => 5,
        256 => 8,
        320 => 11,
        _ => 14,
    };
    let mut placed_large = 0usize;
    let mut placed_small = 0usize;

    // Mixed civilian structures perched on the central island (garrisonable cover around derricks).
    let (center_large_want, center_small_want) = match size {
        192 => (0usize, 1usize),
        256 => (1, 2),
        320 => (2, 3),
        _ => (2, 4),
    };
    let mut center_l = 0usize;
    let mut center_s = 0usize;
    for _ in 0..3500 {
        if center_l >= center_large_want && center_s >= center_small_want {
            break;
        }
        let a_off = bld_rng.range(-ci_a * 0.85, ci_a * 0.85);
        let s_off = bld_rng.range(-ci_b * 0.85, ci_b * 0.85);
        if (a_off / ci_a).powi(2) + (s_off / ci_b).powi(2) >= 0.72 {
            continue;
        }
        let p = pt(a_off, s_off);
        let ok = d.orbit(p).iter().all(|&q| {
            d.road_distance(q) >= 4.2
                && !d.near_bridge(q, 5.5, 4.5)
                && d.shore_distance(q) >= 4.8
        });
        if !ok {
            continue;
        }
        if center_l < center_large_want
            && d.place(
                BuildingKind::CivilianLarge,
                p,
                Placing {
                    loose: false,
                    gap: Some(2.8),
                },
            )
        {
            center_l += 1;
        } else if center_s < center_small_want
            && d.place(
                BuildingKind::CivilianSmall,
                p,
                Placing {
                    loose: false,
                    gap: Some(2.8),
                },
            )
        {
            center_s += 1;
        }
    }

    // Lakeside cottages & lodges along the sweeping outer shores (stay well inside map border so
    // pine groves never trap a cottage against the map edge).
    for _ in 0..8000 {
        if placed_large >= target_large && placed_small >= target_small {
            break;
        }
        let p = d.random_point(&mut bld_rng, 12.0);
        let ok = d.orbit(p).iter().all(|&q| {
            on_mainland(q)
                && d.in_map(q, 11.5)
                && d.base_distance(q) >= 32.0
                && d.shore_distance(q) >= 6.4
                && d.road_distance(q) > 4.2
                && d.road_distance(q) < 18.0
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
                    gap: Some(3.0),
                },
            )
        {
            placed_large += 1;
            for (du, dv) in [(7.5, 4.5), (-6.5, 6.0), (5.5, -7.0)] {
                if placed_small >= target_small {
                    break;
                }
                let q = [p[0] + du, p[1] + dv];
                if d.orbit(q).iter().all(|&r| {
                    on_mainland(r)
                        && d.in_map(r, 11.5)
                        && d.shore_distance(r) >= 6.2
                        && d.road_distance(r) < 20.0
                }) && d.place(
                    BuildingKind::CivilianSmall,
                    q,
                    Placing {
                        loose: false,
                        gap: Some(2.4),
                    },
                ) {
                    placed_small += 1;
                }
            }
        } else if placed_small < target_small
            && d.place(
                BuildingKind::CivilianSmall,
                p,
                Placing {
                    loose: false,
                    gap: Some(2.6),
                },
            )
        {
            placed_small += 1;
        }
    }

    // -------------------------------------------------------------------------
    // 6. Lakeside Pine Groves (lush outer shore groves; Air islets kept open for landing)
    // -------------------------------------------------------------------------
    let mut tree_rng = dice.scatter("groves");
    let mut groves: Vec<Grove> = Vec::new();
    let wanted_groves = ((match size {
        192 => 16.0,
        256 => 24.0,
        320 => 32.0,
        _ => 42.0,
    }) * (2.0 / f64::from(teams)).max(0.55))
    .round() as usize;

    for _ in 0..8000 {
        if groves.len() >= wanted_groves * d.teams {
            break;
        }
        let p = d.random_point(&mut tree_rng, 4.0);
        let r = tree_rng.range(6.0, 11.0) * scale.clamp(0.82, 1.24);
        let ok = d.orbit(p).iter().all(|&q| {
            on_mainland(q)
                && d.base_distance(q) >= 30.0 + r * 0.45
                && d.shore_distance(q) >= 1.8
                && d.road_distance(q) >= 3.2
                && !d.near_bridge(q, r + 5.0, r + 5.0)
                && !d.near_building(q, r * 0.55 + 5.5)
                && !d
                    .cliffs
                    .iter()
                    .any(|c| dist(q, c.p) < c.rx.max(c.rz) + r * 0.6 + 4.5)
        });
        if ok
            && d.apart(&[], p, r * 1.8 + 4.5)
            && !groves.iter().any(|g| dist(g.p, p) < (g.r + r) * 0.88 + 4.5)
        {
            let phase = tree_rng.range(0.0, TAU);
            for i in 0..d.teams {
                groves.push(Grove {
                    p: d.rotate(i, p),
                    r,
                    phase: phase - i as f64 * turn,
                });
            }
        }
    }

    // Organic forest groves on the central island (keeping tank lanes & bridges open).
    let central_grove_want = match size {
        192 => 1usize,
        256 => 2,
        320 => 3,
        _ => 4,
    };
    let mut central_groves = 0usize;
    let central_derricks: Vec<Point> = d
        .buildings
        .iter()
        .enumerate()
        .filter(|(bi, (k, _))| {
            k.is_oil_derrick() && !d.building_reach.iter().any(|&(idx, _)| idx == *bi)
        })
        .map(|(_, &(_, q))| q)
        .collect();
    for _ in 0..2500 {
        if central_groves >= central_grove_want {
            break;
        }
        let a_off = tree_rng.range(-ci_a * 0.85, ci_a * 0.85);
        let s_off = tree_rng.range(-ci_b * 0.85, ci_b * 0.85);
        if (a_off / ci_a).powi(2) + (s_off / ci_b).powi(2) >= 0.72 {
            continue;
        }
        let p = pt(a_off, s_off);
        let r = tree_rng.range(3.8, 6.8) * scale.clamp(0.8, 1.15);
        let ok = d.orbit(p).iter().all(|&q| {
            d.shore_distance(q) >= 1.8
                && d.road_distance(q) >= 2.8
                && !d.near_bridge(q, 5.2, 4.2)
                && !d.near_building(q, 5.2)
                && central_derricks.iter().all(|&dq| dist(q, dq) >= 7.5)
        });
        if ok && !groves.iter().any(|g| dist(g.p, p) < (g.r + r) * 0.75 + 2.5) {
            let phase = tree_rng.range(0.0, TAU);
            for i in 0..d.teams {
                groves.push(Grove {
                    p: d.rotate(i, p),
                    r,
                    phase: phase - i as f64 * turn,
                });
            }
            central_groves += 1;
        }
    }

    let tank_derricks = central_derricks;
    let islet_exclusion = all_islets.clone();
    let islet_clear_r = islet_rad + 4.0;
    let forest = move |d: &Draft, p: Point| -> bool {
        if d.base_distance(p) < 28.0
            || d.road_distance(p) < 2.4
            || d.shore_distance(p) < 2.0
            || d.near_bridge(p, 6.0, 4.5)
            || d.near_building(p, 5.5)
            || tank_derricks.iter().any(|&q| dist(p, q) < 7.5)
            || d.cliffs.iter().any(|c| dist(p, c.p) < c.rx.max(c.rz) + 4.0)
            || islet_exclusion
                .iter()
                .any(|&ic| dist(p, ic) < islet_clear_r)
        {
            return false;
        }
        let Some(g) = groves.iter().find(|g| dist(g.p, p) < g.r * 1.28) else {
            return false;
        };
        let a = atan2(p[1] - g.p[1], p[0] - g.p[0]) - g.phase;
        dist(g.p, p) < g.r * (1.0 + 0.16 * sin(3.0 * a + g.r) + 0.09 * cos(5.0 * a))
    };

    // -------------------------------------------------------------------------
    // 7. Lakeside Meadow Crop Fields (shore-aligned so every tier 192–384 feels rich)
    // -------------------------------------------------------------------------
    let mut field_rng = dice.scatter("fields");
    let wanted_fields = match size {
        192 => 4,
        256 => 7,
        320 => 10,
        _ => 14,
    };
    let mut fields_placed = 0usize;
    for _ in 0..5000 {
        if fields_placed >= wanted_fields {
            break;
        }
        let p = d.random_point(&mut field_rng, 5.0);
        if !on_mainland(p) {
            continue;
        }
        let half_dim = [
            field_rng.range(6.2, 11.2) * scale.clamp(0.74, 1.25),
            field_rng.range(3.8, 6.5) * scale.clamp(0.74, 1.25),
        ];
        let kind = if fields_placed.is_multiple_of(2) {
            CropKind::Grain
        } else {
            CropKind::Corn
        };
        // Align crop rows roughly tangential to the shoreline so fields fit coastal corridors cleanly.
        let tangent = atan2(p[1], p[0]) + PI / 2.0 + field_rng.range(-0.35, 0.35);
        let field = Field {
            p,
            half: half_dim,
            angle: tangent,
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
        let samples: Vec<Point> = (0..49)
            .map(|i| {
                let (a, b) = (f64::from(i % 7) / 3.0 - 1.0, f64::from(i / 7) / 3.0 - 1.0);
                let (a, b) = (a * half_dim[0], b * half_dim[1]);
                [p[0] + a * c - b * s, p[1] + a * s + b * c]
            })
            .collect();
        let overlaps = samples.iter().any(|&q| {
            d.fields
                .iter()
                .chain(&copies[1..])
                .any(|f| f.contains(q, 3.0))
                || d.cliffs
                    .iter()
                    .any(|cl| dist(q, cl.p) < cl.rx.max(cl.rz) + 4.5)
        });
        let good = samples
            .iter()
            .filter(|&&q| {
                on_mainland(q)
                    && d.in_map(q, 3.5)
                    && d.base_distance(q) >= 28.0
                    && d.road_distance(q) >= 1.5
                    && d.shore_distance(q) >= 4.2
                    && !d.near_building(q, 5.2)
                    && !forest(&d, q)
            })
            .count();
        if !overlaps && good * 100 >= samples.len() * 55 {
            d.fields.extend(copies);
            fields_placed += 1;
        }
    }

    Ok(Recipe {
        draft: d,
        forest: Some(Box::new(forest)),
    })
}
