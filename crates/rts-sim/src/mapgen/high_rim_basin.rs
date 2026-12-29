//! High-Rim Basin: elevated octagonal dual-ramp spawn plateaus ringing an exposed, treeless
//! central Oil Derrick bowl with outer 0-ramp crag ridges.

use super::kit::*;
use super::{derricks_per_team, Recipe};
use crate::map_features::RoadKind;
use crate::types::{BuildingKind, MapId};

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
    let portal_hw = 10.5;
    d.add_cliff_spec(CliffSpec {
        p: base,
        rx: plateau_r,
        rz: plateau_r,
        angle: base_angle,
        top_height: 3.4,
        ramps: Vec::new(),
        polygon,
        ramp_portals: vec![
            [portal_l[0], portal_l[1], portal_hw],
            [portal_r_pt[0], portal_r_pt[1], portal_hw],
        ],
        allow_spawn: true,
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

    // Outer 0-ramp rocky crags framing the basin perimeter.
    let div_ang = base_angle + half;
    let crag_r = (0.78 * d.edge(div_ang)).min(d.corner * 0.84);
    let crag_p = polar(crag_r, div_ang);
    let crag_rx = 12.5 * scale.clamp(0.75, 1.25);
    let crag_rz = 6.2 * scale.clamp(0.75, 1.20);
    if d.orbit(crag_p).iter().all(|&q| {
        d.in_map(q, crag_rx + 4.0)
            && d.road_distance(q) > crag_rx + 4.0
            && d.base_distance(q) > plateau_r + crag_rx + 8.0
    }) {
        d.add_cliff_spec(CliffSpec {
            p: crag_p,
            rx: crag_rx,
            rz: crag_rz,
            angle: div_ang + PI / 2.0,
            top_height: 4.2,
            ramps: Vec::new(),
            polygon: Vec::new(),
            ramp_portals: Vec::new(),
            allow_spawn: false,
        });
    }

    // Oil Derricks (all Tank-reachable): majority clustered in the exposed central bowl!
    let per_team = derricks_per_team(MapId::HighRimBasin, teams, size);
    let central_per_team = (per_team * 2).div_ceil(3);
    let rim_per_team = per_team - central_per_team;
    let mut rng = dice.scatter("derricks");

    let mut central_placed = 0usize;
    let c_min = 10.0 * scale.max(0.85);
    let c_max = (30.0 * scale.max(0.88)).min(base_r - plateau_r - 8.0);
    for _ in 0..8000 {
        if central_placed >= central_per_team {
            break;
        }
        let r = rng.range(c_min, c_max.max(c_min + 2.0));
        let a = rng.range(0.0, TAU);
        let p = polar(r, a);
        let ok = d
            .orbit(p)
            .iter()
            .all(|&q| d.road_distance(q) > 3.6 && d.base_distance(q) >= plateau_r + 10.0);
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
            central_placed += 1;
        }
    }
    if central_placed < central_per_team {
        return Err("too few central bowl derricks");
    }

    let mut rim_placed = 0usize;
    let r_min = (base_r * 0.45).max(c_max + 4.0);
    let r_max = (base_r * 0.88).max(r_min + 6.0);
    for _ in 0..8000 {
        if rim_placed >= rim_per_team {
            break;
        }
        let r = rng.range(r_min, r_max);
        let a = base_angle + rng.range(-half * 0.95, half * 0.95);
        let p = polar(r, a);
        let ok = d.orbit(p).iter().all(|&q| {
            d.in_map(q, 14.0) && d.road_distance(q) > 3.6 && d.base_distance(q) >= plateau_r + 12.0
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

    // Sparse garrisonable outpost bunkers ringing the edge of the exposed bowl (mixed sizes).
    let mut bld_rng = dice.scatter("outposts");
    let target_large = 1usize;
    let target_small = 2usize;
    let mut placed_large = 0usize;
    let mut placed_small = 0usize;
    for _ in 0..6000 {
        if placed_large >= target_large && placed_small >= target_small {
            break;
        }
        let r = rng.range(c_max + 4.0, (base_r * 0.72).max(c_max + 12.0));
        let a = bld_rng.range(0.0, TAU);
        let p = polar(r, a);
        let ok = d
            .orbit(p)
            .iter()
            .all(|&q| d.road_distance(q) > 4.2 && d.base_distance(q) >= plateau_r + 12.0);
        if !ok {
            continue;
        }
        if placed_large < target_large
            && d.place(
                BuildingKind::CivilianLarge,
                p,
                Placing {
                    loose: false,
                    gap: Some(4.0),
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
                    gap: Some(4.0),
                },
            )
        {
            placed_small += 1;
        }
    }

    // Completely treeless exposed central bowl; only sparse highland pines near outer rim corners.
    let bowl_clear = 0.44 * f64::from(size);
    let forest_min_r = 0.48 * f64::from(size);
    let base_clear = plateau_r + 12.0;
    let forest = Box::new(move |d: &Draft, p: Point| -> bool {
        let r = len(p[0], p[1]);
        if r < bowl_clear
            || r < forest_min_r
            || d.base_distance(p) < base_clear
            || d.road_distance(p) < 5.0
            || d.near_building(p, 5.5)
        {
            return false;
        }
        if d.cliffs
            .iter()
            .any(|c| dist(p, c.p) < c.rx.max(c.rz) * 1.2 + 4.0)
        {
            return false;
        }
        sin(p[0] * 0.13) * cos(p[1] * 0.13) > 0.35
    });

    Ok(Recipe {
        draft: d,
        forest: Some(forest),
    })
}
