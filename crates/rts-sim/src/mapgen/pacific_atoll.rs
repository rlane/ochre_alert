//! Pacific Atoll / Causeway Islands: a deep-ocean tropical archipelago where NO unbroken dry land
//! route exists between bases. Home islands, flank stepping-stone islands, and the central atoll
//! are linked exclusively by long, exposed destructible concrete ocean causeways, flanked by
//! bridge-less Air-only coral islets.

use super::kit::*;
use super::{derricks_per_team, Recipe};
use crate::map_features::{CropKind, RoadKind};
use crate::map_layout::Reachability;
use crate::types::{BuildingKind, MapId};

struct PalmGrove {
    p: Point,
    r: f64,
    phase: f64,
}

#[allow(clippy::too_many_arguments)]
fn organic_island_polygon(
    center: Point,
    rx: f64,
    rz: f64,
    angle: f64,
    n_verts: usize,
    freqs: &[f64],
    phases: &[f64],
    amps: &[f64],
    min_radius_floor: f64,
) -> Vec<Point> {
    let (ca, sa) = (cos(angle), sin(angle));
    (0..n_verts)
        .map(|k| {
            let theta = (k as f64 / n_verts as f64) * TAU;
            let mut delta = 0.0;
            for ((&f, &ph), &amp) in freqs.iter().zip(phases.iter()).zip(amps.iter()) {
                delta += amp * sin(f * theta + ph);
            }
            let mult = (1.0 + delta.clamp(-0.14, 0.14)).max(min_radius_floor / rx.min(rz).max(1.0));
            let lx = cos(theta) * rx * mult;
            let lz = sin(theta) * rz * mult;
            [center[0] + lx * ca - lz * sa, center[1] + lx * sa + lz * ca]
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

struct CausewaySpan {
    /// Bridge endpoint closer to `p1` (on dry shore of island 1).
    end1: Point,
    /// Bridge endpoint closer to `p2` (on dry shore of island 2).
    end2: Point,
    /// Unit direction from `p1` to `p2`.
    dir: Point,
}

/// Places a destructible concrete ocean causeway bridge along the segment `p1 -> p2` whose
/// abutments sit solidly on dry shore, returning the exact span endpoints for collinear highway
/// routing.
fn place_causeway_bridge(
    d: &mut Draft,
    p1: Point,
    p2: Point,
    bridge_width: f64,
) -> Result<CausewaySpan, &'static str> {
    let total_len = dist(p1, p2);
    if total_len < 12.0 {
        return Err("causeway endpoints too close");
    }
    let dir = [(p2[0] - p1[0]) / total_len, (p2[1] - p1[1]) / total_len];
    let ang = atan2(dir[1], dir[0]);

    let steps = (total_len * 4.0).ceil() as usize;
    let mut s_enter: Option<f64> = None;
    let mut s_exit: Option<f64> = None;
    for k in 0..=steps {
        let s = total_len * (k as f64 / steps as f64);
        let pt = [p1[0] + dir[0] * s, p1[1] + dir[1] * s];
        if d.shore_distance(pt) <= 0.0 {
            if s_enter.is_none() {
                s_enter = Some(s);
            }
            s_exit = Some(s);
        }
    }
    let (Some(mut enter), Some(mut exit)) = (s_enter, s_exit) else {
        return Err("causeway crosses no water");
    };
    if exit - enter < 5.0 {
        return Err("causeway ocean gap too narrow");
    }

    // Pull bridge ends onto dry sand beachheads so abutments stay dry even when the span collapses.
    let inset = 4.6;
    enter = (enter - inset).max(5.5);
    exit = (exit + inset).min(total_len - 5.5);
    while enter > 4.5 && d.shore_distance([p1[0] + dir[0] * enter, p1[1] + dir[1] * enter]) < 2.8 {
        enter -= 0.5;
    }
    while exit < total_len - 4.5
        && d.shore_distance([p1[0] + dir[0] * exit, p1[1] + dir[1] * exit]) < 2.8
    {
        exit += 0.5;
    }

    let span_len = exit - enter;
    let mid_s = (enter + exit) * 0.5;
    let centre = [p1[0] + dir[0] * mid_s, p1[1] + dir[1] * mid_s];
    d.add_bridge_ex(centre, ang, span_len, bridge_width, false, true);

    Ok(CausewaySpan {
        end1: [p1[0] + dir[0] * enter, p1[1] + dir[1] * enter],
        end2: [p1[0] + dir[0] * exit, p1[1] + dir[1] * exit],
        dir,
    })
}

pub(super) fn recipe(dice: &Dice, teams: u8, size: u32) -> Result<Recipe, &'static str> {
    let scale = f64::from(size) / 256.0;
    let per_team = derricks_per_team(MapId::PacificAtoll, teams, size);
    let air_per_team = usize::from(per_team >= 2);
    let tank_per_team = per_team - air_per_team;

    let base_angle = match teams {
        3 => -PI / 2.0,
        2 => PI + dice.knob("base angle", -PI / 18.0, PI / 18.0),
        _ => PI + dice.knob("base angle", -PI / 24.0, PI / 24.0),
    };
    let base_r = scale
        * match teams {
            2 => 106.0,
            3 => 93.0,
            _ => 108.0,
        };
    let base = polar(base_r, base_angle);

    let mut d = Draft::new(teams, size, base);
    d.ocean_base = true;
    d.derrick_forest_clearance = 7.6;

    let turn = d.turn();
    let half = turn * 0.5;
    let div_ang = base_angle + half;

    // Island geometry per team count: all islands punched out of deep ocean with clear open
    // channels between every pair of islands (zero dry land route between bases).
    let (
        home_rx,
        home_rz,
        center_rx,
        center_rz,
        center_ang,
        flank_pt,
        flank_rx,
        flank_rz,
        flank_ang,
        air_pt,
        air_rx,
        air_rz,
        air_ang,
    ) = match teams {
        2 => {
            let home_rx = 46.0 * scale + 1.2;
            let home_rz = 43.0 * scale + 1.2;
            let center_rx = 38.5 * scale + 1.0;
            let center_rz = 36.0 * scale + 1.0;
            let center_ang = base_angle + dice.knob("center rot", -0.35, 0.35);

            let flank_dir = base_angle + dice.knob("flank angle", 1.12, 1.24);
            let flank_r = 90.0 * scale;
            let flank_pt = polar(flank_r, flank_dir);
            let flank_rx = 33.0 * scale + 0.8;
            let flank_rz = 30.0 * scale + 0.8;
            let flank_ang = flank_dir + PI / 2.0 + dice.knob("flank rot", -0.22, 0.22);

            let air_dir = base_angle - dice.knob("air angle", 1.02, 1.14);
            let air_r = 92.0 * scale;
            let air_pt = polar(air_r, air_dir);
            let air_rx = (19.5 * scale).max(15.5);
            let air_rz = (17.8 * scale).max(14.8);
            let air_ang = air_dir + dice.knob("air rot", -0.3, 0.3);

            (
                home_rx, home_rz, center_rx, center_rz, center_ang, flank_pt, flank_rx, flank_rz,
                flank_ang, air_pt, air_rx, air_rz, air_ang,
            )
        }
        3 => {
            let home_rx = 42.0 * scale + 1.2;
            let home_rz = 40.0 * scale + 1.2;
            let center_r = 32.0 * scale + 0.8;

            let flank_r = 62.5 * scale;
            let flank_pt = polar(flank_r, div_ang);
            let flank_rx = 26.8 * scale + 0.8;
            let flank_rz = 15.2 * scale + 0.5;
            let flank_ang = div_ang + PI / 2.0;

            let (air_r, air_rx, air_rz) = if air_per_team > 0 {
                (
                    105.0 * scale,
                    (17.8 * scale).max(15.2),
                    (15.4 * scale).max(14.2),
                )
            } else {
                (80.0, 14.0, 10.0)
            };
            let air_pt = polar(air_r, div_ang);
            let air_ang = div_ang + PI / 2.0;

            (
                home_rx, home_rz, center_r, center_r, 0.0, flank_pt, flank_rx, flank_rz, flank_ang,
                air_pt, air_rx, air_rz, air_ang,
            )
        }
        _ => {
            let home_rx = (39.5 * scale + 1.4).max(34.5);
            let home_rz = (38.0 * scale + 1.4).max(33.5);
            let center_r = (28.0 * scale + 0.8).max(24.5);

            let flank_r = if size <= 192 { 47.0 } else { 60.0 * scale };
            let flank_pt = polar(flank_r, div_ang);
            let flank_rx = 22.5 * scale + 0.8;
            let flank_rz = if size <= 192 {
                11.2
            } else {
                13.5 * scale + 0.5
            };
            let flank_ang = div_ang + PI / 2.0;

            let (air_r, air_rx, air_rz) = if air_per_team > 0 {
                (
                    104.0 * scale,
                    (16.5 * scale).max(15.0),
                    (14.5 * scale).max(14.0),
                )
            } else {
                (81.5, 10.5, 7.5)
            };
            let air_pt = polar(air_r, div_ang);
            let air_ang = div_ang + PI / 2.0;

            (
                home_rx, home_rz, center_r, center_r, 0.0, flank_pt, flank_rx, flank_rz, flank_ang,
                air_pt, air_rx, air_rz, air_ang,
            )
        }
    };

    // Punch organic multi-harmonic dry islands out of the deep ocean (exact rotational symmetry
    // preserved on the central atoll via harmonic multiples of `teams`).
    let home_rot = base_angle + dice.knob("home rot", -0.18, 0.18);
    let mut isl_rng = dice.scatter("island_shapes");
    let amp_scale = if teams == 4 && size <= 192 {
        0.58
    } else if teams == 3 {
        0.82
    } else {
        1.0
    };
    let free_freqs = [2.0, 3.0, 4.0, 5.0, 7.0];
    let free_amps = [
        0.045 * amp_scale,
        0.055 * amp_scale,
        0.035 * amp_scale,
        0.028 * amp_scale,
        0.018 * amp_scale,
    ];
    let mk_phases = |r: &mut Rng| {
        [
            r.range(0.0, TAU),
            r.range(0.0, TAU),
            r.range(0.0, TAU),
            r.range(0.0, TAU),
            r.range(0.0, TAU),
        ]
    };
    let hp = mk_phases(&mut isl_rng);
    let home_poly = organic_island_polygon(
        base,
        home_rx,
        home_rz,
        home_rot,
        36,
        &free_freqs,
        &hp,
        &free_amps,
        29.0,
    );
    let tf = f64::from(teams);
    let center_freqs = [tf, 2.0 * tf, 3.0 * tf];
    let center_amps = [0.075 * amp_scale, 0.045 * amp_scale, 0.024 * amp_scale];
    let cp = [
        isl_rng.range(0.0, TAU),
        isl_rng.range(0.0, TAU),
        isl_rng.range(0.0, TAU),
    ];
    let center_poly = organic_island_polygon(
        [0.0, 0.0],
        center_rx,
        center_rz,
        center_ang,
        36,
        &center_freqs,
        &cp,
        &center_amps,
        (center_rx.min(center_rz) * 0.84).max(16.0),
    );
    let fp = mk_phases(&mut isl_rng);
    let flank_poly = organic_island_polygon(
        flank_pt,
        flank_rx,
        flank_rz,
        flank_ang,
        36,
        &free_freqs,
        &fp,
        &free_amps,
        (flank_rx.min(flank_rz) * 0.84).max(9.0),
    );
    let ap = mk_phases(&mut isl_rng);
    let air_poly = organic_island_polygon(
        air_pt,
        air_rx,
        air_rz,
        air_ang,
        36,
        &free_freqs,
        &ap,
        &[0.04, 0.045, 0.025, 0.02, 0.015],
        13.5,
    );
    d.add_water_body(WaterBodySpec::polygon(home_poly, true));
    d.push_water_body(WaterBodySpec::polygon(center_poly, true));
    d.add_water_body(WaterBodySpec::polygon(flank_poly, true));
    d.add_water_body(WaterBodySpec::polygon(air_poly, true));

    // Destructible concrete ocean causeways linking Home, Flank, and Central Atoll.
    // Road width (7.2) matches bridge width (9.0) cleanly with minimal curb flare, and every
    // bridge deck + ramp segment is dead-straight (0.0° angle error). Flank island turns use a
    // smooth interior Bezier fillet (strictly inland of both bridge ramps) instead of a jagged V.
    let hwy_hw = 3.6;
    let bridge_width = 9.0;
    let _c_main = place_causeway_bridge(&mut d, base, [0.0, 0.0], bridge_width)?;
    let c_flank_in = place_causeway_bridge(&mut d, base, flank_pt, bridge_width)?;
    let flank_dst = if teams == 2 {
        [0.0, 0.0]
    } else {
        d.rotate(1, base)
    };
    let c_flank_out = place_causeway_bridge(&mut d, flank_pt, flank_dst, bridge_width)?;

    // 1. Dead-straight Home -> Central Atoll radial highway.
    for i in 0..d.teams {
        d.push_road(
            vec![d.rotate(i, base), [0.0, 0.0]],
            hwy_hw,
            RoadKind::Highway,
            false,
        );
    }

    // 2. Continuous Flank highway: dead-straight across Causeway 1, smooth Bezier turn inside the
    //    Flank island (clearing both 3.2-tile bridge ramps), dead-straight across Causeway 2.
    let ramp_clear = 4.6; // ramp_len (3.2) + straight lead (1.4)
    let room_in = (dist(flank_pt, c_flank_in.end2) - ramp_clear).max(1.5);
    let room_out = (dist(flank_pt, c_flank_out.end1) - ramp_clear).max(1.5);
    let fillet_r = room_in.min(room_out).min(11.0);
    let f_in = [
        flank_pt[0] - c_flank_in.dir[0] * fillet_r,
        flank_pt[1] - c_flank_in.dir[1] * fillet_r,
    ];
    let f_out = [
        flank_pt[0] + c_flank_out.dir[0] * fillet_r,
        flank_pt[1] + c_flank_out.dir[1] * fillet_r,
    ];
    let c1 = lerp(f_in, flank_pt, 0.58);
    let c2 = lerp(f_out, flank_pt, 0.58);
    let mut flank_hwy = vec![base];
    flank_hwy.extend(cubic_bezier(f_in, c1, c2, f_out, 8));
    flank_hwy.push(flank_dst);
    for i in 0..d.teams {
        let rotated = flank_hwy.iter().map(|&p| d.rotate(i, p)).collect();
        d.push_road(rotated, hwy_hw, RoadKind::Highway, false);
    }

    // 3. On 2T, add a short paved home-island apron road opposite the two causeway arms so `base`
    //    forms a clean 3-way paved junction instead of a sharp 2-arm V corner.
    if teams == 2 {
        let d_center = [-base[0] / base_r, -base[1] / base_r];
        let bx = d_center[0] + c_flank_in.dir[0];
        let by = d_center[1] + c_flank_in.dir[1];
        let bl = len(bx, by).max(1e-4);
        let spur_len = (16.0 * scale).clamp(12.0, 22.0);
        let spur_end = [
            base[0] - (bx / bl) * spur_len,
            base[1] - (by / bl) * spur_len,
        ];
        for i in 0..d.teams {
            d.push_road(
                vec![d.rotate(i, base), d.rotate(i, spur_end)],
                hwy_hw,
                RoadKind::Highway,
                true,
            );
        }
    }

    let air_centers = d.orbit(air_pt);
    let air_guard_r = air_rx.max(air_rz) + 7.5;
    let on_air_islet = |q: Point| air_centers.iter().any(|&ac| dist(q, ac) < air_guard_r);

    // Oil Derricks: Air-only coral islets + Tank-reachable Central Atoll and Flank islands.
    let mut rng = dice.scatter("derricks");
    let mut air_derricks: Vec<Point> = Vec::new();
    if air_per_team > 0 {
        let mut placed = false;
        let offsets = [[0.0, 0.0], [2.0, 0.0], [-2.0, 0.0], [0.0, 2.0], [0.0, -2.0]];
        for &[ox, oy] in &offsets {
            let p = [
                air_pt[0] + ox + rng.range(-1.6, 1.6),
                air_pt[1] + oy + rng.range(-1.6, 1.6),
            ];
            let ok = d
                .orbit(p)
                .iter()
                .all(|&q| d.in_map(q, 8.0) && d.shore_distance(q) >= 7.5);
            if ok
                && d.place_with_reach(
                    BuildingKind::OilDerrick,
                    p,
                    Placing {
                        loose: false,
                        gap: Some(2.6),
                    },
                    Reachability::Air,
                )
            {
                air_derricks.extend(d.orbit(p));
                placed = true;
                break;
            }
        }
        if !placed {
            return Err("no air islet derrick site");
        }
    }

    // Tank-reachable Oil Derricks: prioritize Central Atoll first, then Flank stepping-stone
    // islands, then additional Central/Flank spots on Large/Huge tiers.
    let mut tank_placed = 0usize;
    let center_min_r = center_rx.min(center_rz);
    let flank_min_r = flank_rx.min(flank_rz);

    let place_in_disc =
        |d: &mut Draft, rng: &mut Rng, centre: Point, r_lo: f64, r_hi: f64, tries: usize| -> bool {
            let hi = r_hi.max(r_lo + 1.0);
            for _ in 0..tries {
                let r = rng.range(r_lo, hi);
                let a = rng.range(0.0, TAU);
                let p = [centre[0] + cos(a) * r, centre[1] + sin(a) * r];
                let ok = d.orbit(p).iter().all(|&q| {
                    !on_air_islet(q)
                        && d.shore_distance(q) >= 5.2
                        && d.road_distance(q) >= 4.2
                        && !d.near_bridge(q, 6.5, 5.5)
                        && d.base_distance(q) >= 28.0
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
                    return true;
                }
            }
            false
        };

    // 1. Central Atoll derrick (1 per team -> 2/3/4 total in the center).
    if tank_placed < tank_per_team
        && place_in_disc(
            &mut d,
            &mut rng,
            [0.0, 0.0],
            (center_min_r * 0.30).max(8.5),
            (center_min_r - 7.5).max(11.0),
            3000,
        )
    {
        tank_placed += 1;
    }

    // 2. Flank stepping-stone derrick (1 per team -> 2/3/4 total on flanks).
    if tank_placed < tank_per_team
        && place_in_disc(
            &mut d,
            &mut rng,
            flank_pt,
            2.0,
            (flank_min_r - 5.5).max(5.0),
            3000,
        )
    {
        tank_placed += 1;
    }

    // 3. Extra derricks on Large / Huge tiers: alternate Central Atoll, Flank island, and outer
    //    Home island coastline (keeping far from base spawn center).
    let extra_zones = [
        (flank_pt, 4.0, (flank_rx - 6.5).max(8.0)),
        (
            [0.0, 0.0],
            (center_min_r * 0.34).max(9.0),
            (center_min_r - 6.5).max(12.0),
        ),
        (base, 29.0, (home_rz - 6.5).max(31.0)),
    ];
    for &(zone_c, r_lo, r_hi) in &extra_zones {
        if tank_placed >= tank_per_team {
            break;
        }
        if place_in_disc(&mut d, &mut rng, zone_c, r_lo, r_hi, 3500) {
            tank_placed += 1;
        }
    }
    if tank_placed < tank_per_team {
        for _ in 0..8000 {
            if tank_placed >= tank_per_team {
                break;
            }
            let p = d.random_point(&mut rng, 12.0);
            let ok = d.orbit(p).iter().all(|&q| {
                !on_air_islet(q)
                    && d.shore_distance(q) >= 4.8
                    && d.road_distance(q) >= 4.0
                    && !d.near_bridge(q, 6.0, 5.0)
                    && d.base_distance(q) >= 28.0
            });
            if ok
                && d.place(
                    BuildingKind::OilDerrick,
                    p,
                    Placing {
                        loose: false,
                        gap: Some(2.8),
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

    // Coastal stucco huts and island villas (`CivilianLarge` + `CivilianSmall`) on Central Atoll,
    // Flank stepping-stone islands, and Home island coastlines (never cluttering Air islets).
    let mut bld_rng = dice.scatter("huts");
    let target_large = match size {
        192 => 1,
        256 => 2,
        320 => 2,
        _ => 3,
    };
    let target_small = match size {
        192 => 3,
        256 => 5,
        320 => 6,
        _ => 8,
    };
    let mut placed_large = 0usize;
    let mut placed_small = 0usize;

    let min_hut_shore = if size <= 192 { 4.4 } else { 5.8 };
    let min_hut_road = if size <= 192 { 3.2 } else { 4.0 };
    let zones: [(Point, f64, f64); 3] = [
        ([0.0, 0.0], 7.0, (center_rx - 4.5).max(9.5)),
        (flank_pt, 2.5, (flank_rx - 4.5).max(6.0)),
        (base, 27.5, (home_rx - 4.8).max(29.0)),
    ];
    for attempt in 0..8000 {
        if placed_large >= target_large && placed_small >= target_small {
            break;
        }
        let (zc, r_lo, r_hi) = zones[attempt % zones.len()];
        if r_hi <= r_lo + 0.5 {
            continue;
        }
        let r = bld_rng.range(r_lo, r_hi);
        let a = bld_rng.range(0.0, TAU);
        let p = [zc[0] + cos(a) * r, zc[1] + sin(a) * r];
        let ok = d.orbit(p).iter().all(|&q| {
            !on_air_islet(q)
                && d.shore_distance(q) >= min_hut_shore
                && d.road_distance(q) >= min_hut_road
                && !d.near_bridge(q, 4.2, 2.6)
                && d.base_distance(q) >= 27.2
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
                    gap: Some(2.3),
                },
            )
        {
            placed_small += 1;
        }
    }
    if placed_large == 0 || placed_small < 2 {
        // Fallback across any dry non-Air island ground so every layout has mixed huts/villas.
        for _ in 0..6000 {
            if placed_large >= 1 && placed_small >= 2 {
                break;
            }
            let p = d.random_point(&mut bld_rng, 8.0);
            let ok = d.orbit(p).iter().all(|&q| {
                !on_air_islet(q)
                    && d.shore_distance(q) >= 4.2
                    && d.road_distance(q) >= 2.8
                    && !d.near_bridge(q, 3.8, 2.2)
                    && d.base_distance(q) >= 27.0
            });
            if !ok {
                continue;
            }
            if placed_large < 1
                && d.place(
                    BuildingKind::CivilianLarge,
                    p,
                    Placing {
                        loose: false,
                        gap: Some(2.2),
                    },
                )
            {
                placed_large += 1;
            } else if placed_small < 2
                && d.place(
                    BuildingKind::CivilianSmall,
                    p,
                    Placing {
                        loose: false,
                        gap: Some(2.0),
                    },
                )
            {
                placed_small += 1;
            }
        }
    }
    if placed_large == 0 || placed_small == 0 {
        return Err("too few coastal huts");
    }

    // Tropical taro & sugarcane plantation fields on Central Atoll, Flank, and Home islands.
    let mut field_rng = dice.scatter("tropical_fields");
    let center_field_target = if teams == 3 {
        match size {
            192 | 256 => 1usize,
            _ => 2,
        }
    } else {
        match size {
            192 => 1usize,
            256 => 2,
            320 => 3,
            _ => 4,
        }
    };
    let outer_field_target = if teams == 3 {
        match size {
            192 | 256 => 1usize,
            _ => 2,
        }
    } else {
        match size {
            192 => 1usize,
            256 => 2,
            320 => 3,
            _ => 4,
        }
    };
    let field_size_mul = if teams == 3 { 0.80 } else { 1.0 };
    let try_add_field =
        |d: &mut Draft, rng: &mut Rng, zone: Point, r_lo: f64, r_hi: f64, kind: CropKind| -> bool {
            if r_hi <= r_lo + 0.5 {
                return false;
            }
            let r = rng.range(r_lo, r_hi);
            let a = rng.range(0.0, TAU);
            let p = [zone[0] + cos(a) * r, zone[1] + sin(a) * r];
            let half_sz = [
                rng.range(4.8, 7.6) * scale.clamp(0.76, 1.15) * field_size_mul,
                rng.range(3.6, 5.4) * scale.clamp(0.76, 1.15) * field_size_mul,
            ];
            let angle = rng.range(-PI / 2.0, PI / 2.0);
            let field = Field {
                p,
                half: half_sz,
                angle,
                kind,
            };
            let copies: Vec<Field> = (0..d.teams)
                .map(|i| Field {
                    p: d.rotate(i, p),
                    angle: angle + i as f64 * turn,
                    ..field
                })
                .collect();
            let (c, s) = (cos(angle), sin(angle));
            let samples: Vec<Point> = (0..25)
                .map(|i| {
                    let (u, v) = (f64::from(i % 5) / 2.0 - 1.0, f64::from(i / 5) / 2.0 - 1.0);
                    let (lx, lz) = (u * half_sz[0], v * half_sz[1]);
                    [p[0] + lx * c - lz * s, p[1] + lx * s + lz * c]
                })
                .collect();
            let ok = samples.iter().all(|&q| {
                !d.fields
                    .iter()
                    .chain(&copies[1..])
                    .any(|f| f.contains(q, 1.8))
                    && d.orbit(q).iter().all(|&oq| {
                        !on_air_islet(oq)
                            && d.shore_distance(oq) >= 3.2
                            && d.road_distance(oq) >= 2.2
                            && !d.near_bridge(oq, 4.5, 3.8)
                            && !d.near_building(oq, 3.6)
                            && d.base_distance(oq) >= 26.0
                    })
            });
            if ok {
                d.fields.extend(copies);
            }
            ok
        };
    let mut cf = 0usize;
    for attempt in 0..2400 {
        if cf >= center_field_target {
            break;
        }
        let kind = if attempt % 2 == 0 {
            CropKind::Grain
        } else {
            CropKind::Corn
        };
        if try_add_field(
            &mut d,
            &mut field_rng,
            [0.0, 0.0],
            3.5,
            (center_rx.min(center_rz) - 6.0).max(5.0),
            kind,
        ) {
            cf += 1;
        }
    }
    let mut of = 0usize;
    for attempt in 0..3200 {
        if of >= outer_field_target {
            break;
        }
        let kind = if attempt % 2 == 0 {
            CropKind::Corn
        } else {
            CropKind::Grain
        };
        let added = if attempt % 2 == 0 {
            try_add_field(
                &mut d,
                &mut field_rng,
                flank_pt,
                2.0,
                (flank_rx.min(flank_rz) - 4.8).max(4.0),
                kind,
            )
        } else {
            try_add_field(
                &mut d,
                &mut field_rng,
                base,
                26.8,
                (home_rx.min(home_rz) - 5.2).max(27.5),
                kind,
            )
        };
        if added {
            of += 1;
        }
    }

    // Organic coastal palm groves framing island beaches while leaving base build zones, highways,
    // causeway beachheads, tropical crop fields, and Helicopter landing pads open.
    let mut palm_rng = dice.scatter("palm_groves");
    let mut palm_groves: Vec<PalmGrove> = Vec::new();
    let wanted_palms = if teams == 3 {
        match size {
            192 => 6usize,
            256 => 8,
            320 => 10,
            _ => 12,
        }
    } else {
        match size {
            192 => 8usize,
            256 => 12,
            320 => 16,
            _ => 22,
        }
    };
    for _ in 0..4500 {
        if palm_groves.len() >= wanted_palms * d.teams {
            break;
        }
        let p = d.random_point(&mut palm_rng, 4.0);
        let shore = d.shore_distance(p);
        let r = palm_rng.range(4.2, 8.8) * scale.clamp(0.8, 1.15);
        let ok = d.orbit(p).iter().all(|&q| {
            let qs = d.shore_distance(q);
            (2.8..=13.0).contains(&qs)
                && !on_air_islet(q)
                && d.base_distance(q) >= 27.0
                && d.road_distance(q) >= 4.2
                && !d.near_bridge(q, 5.8, 4.8)
                && !d.near_building(q, 6.2)
                && !d.fields.iter().any(|f| f.contains(q, 2.0))
        });
        if ok
            && shore >= 2.8
            && !palm_groves
                .iter()
                .any(|g| dist(g.p, p) < (g.r + r) * 0.72 + 2.5)
        {
            let phase = palm_rng.range(0.0, TAU);
            for i in 0..d.teams {
                palm_groves.push(PalmGrove {
                    p: d.rotate(i, p),
                    r,
                    phase: phase - i as f64 * turn,
                });
            }
        }
    }
    let palm_phase = dice.knob("palm phase", 0.0, TAU);
    let air_derrick_pts = air_derricks;
    let forest = Box::new(move |d: &Draft, p: Point| -> bool {
        let shore = d.shore_distance(p);
        if shore < 2.6
            || d.base_distance(p) < 27.0
            || d.road_distance(p) < 4.5
            || d.near_bridge(p, 6.2, 5.2)
            || d.near_building(p, 7.2)
            || d.fields.iter().any(|f| f.contains(p, 1.8))
        {
            return false;
        }
        // On Air-only coral islets, keep only sparse back-edge palms so Helicopters always have
        // a wide bright sand landing pad around the Oil Derrick.
        if air_centers.iter().any(|&ac| dist(p, ac) < air_guard_r) {
            if air_derrick_pts.iter().any(|&q| dist(p, q) < 9.5) {
                return false;
            }
            let wave = sin(p[0] * 0.21 + palm_phase + 0.9 * sin(p[1] * 0.14))
                * cos(p[1] * 0.19 - palm_phase);
            return shore <= 5.2 && wave > 0.44;
        }
        let Some(g) = palm_groves.iter().find(|g| dist(p, g.p) < g.r * 1.42) else {
            return false;
        };
        let a = atan2(p[1] - g.p[1], p[0] - g.p[0]) - g.phase;
        let shape = 1.0 + 0.22 * sin(3.0 * a) + 0.13 * cos(5.0 * a) + 0.08 * sin(7.0 * a);
        dist(g.p, p) < g.r * shape
    });

    Ok(Recipe {
        draft: d,
        forest: Some(forest),
    })
}
