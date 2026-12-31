//! Harbor / Industrial Canals: twin straight shipping canals framing a central port island,
//! collinear destructible concrete highway bridges, parallel timber Infantry-only footbridges,
//! garrisoned block/tower bridgeheads, and forest-sealed dockside Infantry-only Oil Derricks.

use super::kit::*;
use super::{derricks_per_team, Recipe};
use crate::map_features::RoadKind;
use crate::map_layout::Reachability;
use crate::types::{BuildingKind, MapId};

const HWY_HW: f64 = 3.9;
const STREET_HW: f64 = 2.4;
const BRIDGE_WIDTH: f64 = 8.4;
const FOOTBRIDGE_WIDTH: f64 = 4.6;
const MAX_BUILDINGS: usize = 460;

/// Grid coordinate aligned with the map's edges (same convention as `city.rs`).
fn grid(x: f64, z: f64) -> Point {
    let k = std::f64::consts::FRAC_1_SQRT_2;
    [k * (x - z), -k * (x + z)]
}

/// Inverse of [`grid`], recovering `(gx, gz)` aligned with the map's edges.
fn ungrid(p: Point) -> [f64; 2] {
    let k = std::f64::consts::FRAC_1_SQRT_2;
    [k * (p[0] - p[1]), -k * (p[0] + p[1])]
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

/// Exact axis-aligned footprint half-extent + safety margin so buildings sit right at bridgeheads
/// without ever touching bridge ramps (`ramp_len = 3.2`) or canal walls.
fn bridge_clear(d: &Draft, kind: BuildingKind, p: Point) -> bool {
    let (fx, fz) = kind.footprint();
    let he = f64::from(fx.max(fz)) * 0.5;
    let r = reach(kind);
    !d.near_bridge(p, 3.2 + he + 1.4, he + 1.4) && d.shore_distance(p) > r + 2.7
}
/// A straight canal polyline in `(u, v)` with constant half-width, sampled every ~10 tiles so
/// bounds and SDF remain tight.
fn straight_canal(a: Point, b: Point, hw: f64) -> Vec<[f64; 3]> {
    let steps = (dist(a, b) / 10.0).ceil().max(2.0) as usize;
    (0..=steps)
        .map(|i| {
            let p = lerp(a, b, i as f64 / steps as f64);
            [p[0], p[1], hw]
        })
        .collect()
}

pub(super) fn recipe(dice: &Dice, teams: u8, size: u32) -> Result<Recipe, &'static str> {
    match teams {
        2 => recipe_2t(dice, size),
        3 => recipe_3t(dice, size),
        _ => recipe_4t(dice, size),
    }
}

/// 2T: Twin straight shipping canals (`gx = ±canal_x`) + two cross-channels (`gz = ±cross_z`)
/// framing a central rectangular port island, with 8 destructible concrete highway bridges,
/// 4 parallel timber Infantry-only footbridges, urban bridgeheads, and 2 dockside forest-park
/// Infantry-only Oil Derricks.
fn recipe_2t(dice: &Dice, size: u32) -> Result<Recipe, &'static str> {
    let scale = f64::from(size) / 256.0;
    let half = f64::from(size) * 0.5;
    let canal_hw = if size <= 192 { 4.9 } else { 5.2 };
    let bridge_span = canal_hw * 2.0 + 9.4;
    let foot_span = canal_hw * 2.0 + 8.6;

    let canal_x = (36.5 * scale + dice.knob("canal offset", -2.5, 2.5) * scale).clamp(27.0, 56.0);
    let cross_z = (43.5 * scale + dice.knob("cross offset", -2.8, 2.8) * scale).clamp(31.0, 68.0);
    let base_x = half - (29.0 * scale).clamp(24.0, 38.0);
    let base_z = (base_x * dice.knob("base slide", 0.50, 0.78)).min(half - 26.0);
    let base = grid(base_x, base_z);

    let mut d = Draft::new(2, size, base);
    d.derrick_forest_clearance = 7.4;

    // 1. Twin straight parallel canals along gx = ±canal_x + two cross-channels at gz = ±cross_z.
    let end = half + 14.0;
    d.push_river(straight_canal(
        grid(canal_x, -end),
        grid(canal_x, end),
        canal_hw,
    ));
    d.push_river(straight_canal(
        grid(-canal_x, -end),
        grid(-canal_x, end),
        canal_hw,
    ));
    d.push_river(straight_canal(
        grid(-canal_x, cross_z),
        grid(canal_x, cross_z),
        canal_hw,
    ));
    d.push_river(straight_canal(
        grid(-canal_x, -cross_z),
        grid(canal_x, -cross_z),
        canal_hw,
    ));

    // 2. Orthogonal highway grid & bridge coordinates.
    let inner_z = (cross_z * 0.44 + dice.knob("inner z", -1.2, 1.2) * scale)
        .clamp(14.2, cross_z - canal_hw - 11.0);
    let outer_z = (cross_z + 20.0 * scale + dice.knob("outer z", -1.6, 1.6) * scale)
        .clamp(cross_z + canal_hw + 12.0, half - 33.0 * scale.max(0.85));
    let foot_z = (outer_z + 12.5).min(half - 16.0);
    let home_ring_x = (canal_x + 25.0 * scale + dice.knob("ring x", -1.8, 1.8) * scale)
        .clamp(canal_x + bridge_span * 0.5 + 9.0, base_x - 20.0);

    // Direction of +gx in (u, v) is [k, -k] => angle = -PI / 4.
    let gx_ang = -PI / 4.0;

    // 4 central destructible concrete highway bridges (orbited 2x from +canal_x, ±inner_z).
    d.add_bridge_ex(
        grid(canal_x, inner_z),
        gx_ang,
        bridge_span,
        BRIDGE_WIDTH,
        false,
        true,
    );
    d.add_bridge_ex(
        grid(canal_x, -inner_z),
        gx_ang,
        bridge_span,
        BRIDGE_WIDTH,
        false,
        true,
    );

    // 4 outer flank destructible concrete highway bridges + 4 parallel timber footbridges.
    d.add_bridge_ex(
        grid(canal_x, outer_z),
        gx_ang,
        bridge_span,
        BRIDGE_WIDTH,
        false,
        true,
    );
    d.add_bridge_ex(
        grid(canal_x, -outer_z),
        gx_ang,
        bridge_span,
        BRIDGE_WIDTH,
        false,
        true,
    );
    d.add_bridge_ex(
        grid(canal_x, foot_z),
        gx_ang,
        foot_span,
        FOOTBRIDGE_WIDTH,
        true,
        false,
    );
    d.add_bridge_ex(
        grid(canal_x, -foot_z),
        gx_ang,
        foot_span,
        FOOTBRIDGE_WIDTH,
        true,
        false,
    );

    // Dead-straight east-west avenues crossing all 8 vehicle bridges at exact 0.0° angle error.
    for &z in &[inner_z, -inner_z, outer_z, -outer_z] {
        d.push_road(
            vec![grid(-home_ring_x, z), grid(home_ring_x, z)],
            HWY_HW,
            RoadKind::Highway,
            false,
        );
    }
    // Home waterfront coastal avenues at gx = ±home_ring_x (clean L-corners at ±outer_z, no stubs).
    d.push_road(
        vec![grid(home_ring_x, -outer_z), grid(home_ring_x, outer_z)],
        HWY_HW,
        RoadKind::Highway,
        false,
    );
    d.push_road(
        vec![grid(-home_ring_x, -outer_z), grid(-home_ring_x, outer_z)],
        HWY_HW,
        RoadKind::Highway,
        false,
    );
    // Central port island north-south boulevard along gx = 0.
    d.push_road(
        vec![grid(0.0, -inner_z), grid(0.0, inner_z)],
        HWY_HW,
        RoadKind::Highway,
        false,
    );
    // Secondary orthogonal industrial UrbanStreet grid weaving between building blocks across all
    // sizes (192..384), terminating cleanly at highways (zero stubs into canals or bridges).
    let street_clear = |d: &Draft, a: Point, b: Point| {
        let steps = (dist(a, b) / 4.0).ceil().max(2.0) as usize;
        (0..=steps).all(|k| {
            let q = lerp(a, b, k as f64 / steps as f64);
            d.in_map(q, 8.5) && d.shore_distance(q) > STREET_HW + 2.4 && !d.near_bridge(q, 4.8, 4.0)
        })
    };
    let mut street_block_centers: Vec<Point> = Vec::new();
    let sx1 = (home_ring_x + 21.6 * scale.max(1.0)).min(half - 11.0);
    if sx1 > home_ring_x + 14.0 {
        let mut z_stops: Vec<f64> = vec![-outer_z];
        if outer_z - inner_z >= 38.0 {
            z_stops.push(-(outer_z + inner_z) * 0.5);
        }
        z_stops.push(-inner_z);
        if inner_z >= 20.0 {
            z_stops.push(0.0);
        }
        z_stops.push(inner_z);
        let z_lo = z_stops[0];
        let z_hi = *z_stops.last().unwrap();
        let trunk_ok = d
            .orbit(grid(sx1, z_lo))
            .iter()
            .zip(d.orbit(grid(sx1, z_hi)).iter())
            .all(|(&a, &b)| street_clear(&d, a, b));
        if trunk_ok {
            d.add_road(
                &[grid(sx1, z_lo), grid(sx1, z_hi)],
                STREET_HW,
                RoadKind::UrbanStreet,
            );
            for &zs in &z_stops {
                let a = grid(home_ring_x, zs);
                let b = grid(sx1, zs);
                if d.orbit(a)
                    .iter()
                    .zip(d.orbit(b).iter())
                    .all(|(&qa, &qb)| street_clear(&d, qa, qb))
                {
                    d.add_road(&[a, b], STREET_HW, RoadKind::UrbanStreet);
                }
            }
            let mid_x = (home_ring_x + HWY_HW + sx1 - STREET_HW) * 0.5;
            for pair in z_stops.windows(2) {
                let span = pair[1] - pair[0];
                if span >= 28.0 {
                    street_block_centers.push(grid(mid_x, pair[0] + span * 0.32));
                    street_block_centers.push(grid(mid_x, pair[0] + span * 0.68));
                } else {
                    street_block_centers.push(grid(mid_x, (pair[0] + pair[1]) * 0.5));
                }
            }
        }
        // Extra outer parallel avenue on Large/Huge home districts.
        let sx2 = sx1 + 19.5 * scale.max(0.92);
        if size >= 256 && sx2 <= half - 11.0 {
            let z2_lo = -outer_z;
            let z2_hi = -inner_z;
            if street_clear(&d, grid(sx2, z2_lo), grid(sx2, z2_hi))
                && street_clear(&d, grid(sx1, z2_lo), grid(sx2, z2_lo))
                && street_clear(&d, grid(sx1, z2_hi), grid(sx2, z2_hi))
            {
                d.add_road(
                    &[grid(sx2, z2_lo), grid(sx2, z2_hi)],
                    STREET_HW,
                    RoadKind::UrbanStreet,
                );
                d.add_road(
                    &[grid(sx1, z2_lo), grid(sx2, z2_lo)],
                    STREET_HW,
                    RoadKind::UrbanStreet,
                );
                d.add_road(
                    &[grid(sx1, z2_hi), grid(sx2, z2_hi)],
                    STREET_HW,
                    RoadKind::UrbanStreet,
                );
                let mid_x2 = (sx1 + sx2) * 0.5;
                let span = z2_hi - z2_lo;
                if span >= 28.0 {
                    street_block_centers.push(grid(mid_x2, z2_lo + span * 0.32));
                    street_block_centers.push(grid(mid_x2, z2_lo + span * 0.68));
                } else {
                    street_block_centers.push(grid(mid_x2, (z2_lo + z2_hi) * 0.5));
                }
            }
        }
    }
    // Waterfront quay service street behind the canal bridgeheads when there is ample block width.
    let dock_x = (canal_x + canal_hw + home_ring_x) * 0.5;
    if dock_x > canal_x + bridge_span * 0.5 + 7.2 && home_ring_x - dock_x > 7.2 {
        let a = grid(dock_x, -inner_z);
        let b = grid(dock_x, inner_z);
        if street_clear(&d, a, b) {
            d.add_road(&[a, b], STREET_HW, RoadKind::UrbanStreet);
        }
    }

    // 3. Oil Derricks: exact tier count (2T 256 = 4 Tank + 2 Infantry-only).
    let per_team = derricks_per_team(MapId::IndustrialCanals, 2, size);
    let inf_per_team = usize::from(per_team >= 2);
    let tank_per_team = per_team - inf_per_team;
    let mut inf_derricks: Vec<Point> = Vec::new();
    let mut rng = dice.scatter("derricks");

    // 3a. Quay-side Infantry-only forest-park derricks tucked beyond the outer flank highway
    // between the two parallel canals.
    let park_start_z = outer_z + HWY_HW + 2.2;
    if inf_per_team > 0 {
        let park_z = (outer_z + 24.5 * scale).clamp(outer_z + 18.0, half - 14.5);
        let cands = [
            grid(rng.range(-4.0, 4.0), park_z),
            grid(0.0, park_z),
            grid(0.0, (park_z + half - 13.0) * 0.5),
            grid(rng.range(-6.0, 6.0), half - 15.0),
        ];
        let mut placed = false;
        for &p in &cands {
            if d.place_with_reach(
                BuildingKind::OilDerrick,
                p,
                Placing::default(),
                Reachability::Infantry,
            ) {
                inf_derricks.extend(d.orbit(p));
                placed = true;
                break;
            }
        }
        if !placed {
            return Err("no infantry derrick site");
        }
    }

    // 3b. Tank-reachable Oil Derricks: 1 per team on the contested central port island (offset
    // slightly south so the opposite half of each central island block holds garrisoned
    // Tower/Block bridgeheads), plus home waterfront & outer dock derricks for 256/320/384.
    let mut tank_placed = 0usize;
    let central_x = (canal_x * 0.44).clamp(11.0, canal_x - canal_hw - 6.6);
    let central_z_off = (inner_z - HWY_HW - 5.2).clamp(3.0, 7.2);
    let central_cands = [
        grid(central_x, -central_z_off),
        grid(central_x, -central_z_off * 0.6),
        grid(central_x, 0.0),
    ];
    for &p in &central_cands {
        if tank_placed >= tank_per_team {
            break;
        }
        if d.place(BuildingKind::OilDerrick, p, Placing::default()) {
            tank_placed += 1;
            break;
        }
    }

    let outer_dock_cands = [
        grid(home_ring_x + 12.0 * scale.max(0.9), -outer_z * 0.62),
        grid(home_ring_x + 14.0 * scale.max(0.9), -inner_z * 0.45),
        grid(home_ring_x - 11.0 * scale.max(0.9), -outer_z - 12.0),
        grid(half - 18.0, -outer_z + 10.0),
        grid(half - 18.0, -inner_z + 8.0),
        grid(home_ring_x + 15.0 * scale, outer_z + 14.0),
        grid(canal_x * 0.42, cross_z - canal_hw - 7.0),
    ];
    for &cand in &outer_dock_cands {
        if tank_placed >= tank_per_team {
            break;
        }
        let p = [
            cand[0] + rng.range(-2.2, 2.2),
            cand[1] + rng.range(-2.2, 2.2),
        ];
        let ok = d.orbit(p).iter().all(|&q| {
            let [gx, gz] = ungrid(q);
            !(gx.abs() < canal_x + 1.0 && gz.abs() > park_start_z - 2.0)
                && d.base_distance(q) >= 32.0
                && !inf_derricks.iter().any(|&iq| dist(q, iq) < 22.0)
        });
        if ok && d.place(BuildingKind::OilDerrick, p, Placing::default()) {
            tank_placed += 1;
        }
    }
    if tank_placed < tank_per_team {
        for _ in 0..6000 {
            if tank_placed >= tank_per_team {
                break;
            }
            let p = d.random_point(&mut rng, 14.0);
            let ok = d.orbit(p).iter().all(|&q| {
                let [gx, gz] = ungrid(q);
                !(gx.abs() < canal_x + 1.0 && gz.abs() > park_start_z - 3.0)
                    && d.base_distance(q) >= 32.0
                    && d.road_distance(q) < 24.0
                    && !inf_derricks.iter().any(|&iq| dist(q, iq) < 24.0)
            });
            if ok && d.place(BuildingKind::OilDerrick, p, Placing::default()) {
                tank_placed += 1;
            }
        }
    }
    if tank_placed < tank_per_team {
        return Err("too few tank derricks");
    }

    // 4. Garrisoned Bridgeheads (CivilianTower + CivilianBlock) + Industrial Port City Blocks.
    let mut bld_rng = dice.scatter("buildings");
    let tight_gap = Placing {
        loose: false,
        gap: Some(3.4),
    };
    let wide_gap = Placing {
        loose: false,
        gap: Some(3.8),
    };
    let not_in_park = |p: Point| {
        let [gx, gz] = ungrid(p);
        !(gx.abs() < canal_x + 2.0 && gz.abs() > park_start_z - 3.0)
    };
    let try_place = |d: &mut Draft, kind: BuildingKind, p: Point, how: Placing| -> bool {
        d.buildings.len() + d.teams <= MAX_BUILDINGS
            && d.orbit(p)
                .iter()
                .all(|&q| not_in_park(q) && bridge_clear(d, kind, q))
            && d.place(kind, p, how)
    };

    // 4a. Central Port Island & Canal Bridgehead Towers + Blocks (overlooking bridge exits).
    let island_bh_x = (canal_x - canal_hw - 9.8).max(11.4);
    let home_bh_x = (canal_x + canal_hw + 10.2).min(home_ring_x - 11.2);
    let island_outer_z = (inner_z + HWY_HW + cross_z - canal_hw) * 0.5;
    let home_block_x = if sx1 > home_ring_x + 14.0 {
        (home_ring_x + HWY_HW + sx1 - STREET_HW) * 0.5
    } else {
        home_ring_x + 12.6
    };
    let tower_sites = [
        // Central island bridgeheads overlooking the central canal bridges!
        grid(island_bh_x, (inner_z - HWY_HW - 7.5).clamp(4.5, 9.0)),
        grid(central_x + 2.0, (inner_z - HWY_HW - 7.2).clamp(4.5, 8.5)),
        grid(island_bh_x, 0.0),
        // Home-side bridgeheads overlooking central and outer canal crossings.
        grid(home_bh_x, 0.0),
        grid(home_bh_x, inner_z - 12.6),
        grid(home_bh_x, -inner_z + 12.6),
        grid(home_bh_x, outer_z - 12.6),
        grid(home_block_x, inner_z - 12.2),
        grid(home_block_x, -inner_z + 12.2),
        grid(home_block_x, -outer_z + 12.2),
    ];
    for &p in &tower_sites {
        let _ = try_place(&mut d, BuildingKind::CivilianTower, p, tight_gap)
            || try_place(&mut d, BuildingKind::CivilianBlock, p, tight_gap);
    }

    let block_sites = [
        // Central port island outer-bay bridgehead blocks & warehouses.
        grid(central_x, island_outer_z),
        grid(central_x, -island_outer_z),
        grid(island_bh_x, (inner_z - HWY_HW - 6.5).clamp(4.0, 8.5)),
        grid(island_bh_x, inner_z + 10.6),
        grid(island_bh_x, -inner_z - 10.6),
        grid(home_bh_x, inner_z + 10.8),
        grid(home_bh_x, -inner_z - 10.8),
        grid(home_bh_x, -outer_z + 10.8),
        grid(home_ring_x + 11.4, 0.0),
        grid(home_ring_x + 11.4, inner_z + 10.6),
        grid(home_ring_x + 11.4, -inner_z - 10.6),
        grid(home_ring_x + 11.4, outer_z - 10.6),
        grid(home_ring_x + 11.4, -outer_z - 10.6),
    ];
    // Fill every UrbanStreet city block interior first so streets weave between dense buildings.
    for &p in &street_block_centers {
        let need_tower = d
            .buildings
            .iter()
            .filter(|(k, _)| *k == BuildingKind::CivilianTower)
            .count()
            < d.teams;
        let _ = (need_tower && try_place(&mut d, BuildingKind::CivilianTower, p, tight_gap))
            || try_place(&mut d, BuildingKind::CivilianBlock, p, tight_gap)
            || try_place(&mut d, BuildingKind::CivilianLarge, p, tight_gap)
            || try_place(&mut d, BuildingKind::CivilianSmall, p, tight_gap);
    }

    for &p in &block_sites {
        let _ = try_place(&mut d, BuildingKind::CivilianBlock, p, tight_gap)
            || try_place(&mut d, BuildingKind::CivilianLarge, p, tight_gap);
    }

    // 4b. Gridded industrial warehouses, flats, and dock offices filling both central island,
    // outer flank quays, and home district outskirts cleanly across 192..384.
    let step = 13.5;
    let mut grid_pts: Vec<Point> = Vec::new();
    let mut gx = 6.5;
    while gx < half - 10.0 {
        let mut gz = -(half - 11.0);
        while gz < half - 11.0 {
            grid_pts.push(grid(
                gx + bld_rng.range(-1.0, 1.0),
                gz + bld_rng.range(-1.0, 1.0),
            ));
            gz += step;
        }
        gx += step;
    }
    bld_rng.shuffle(&mut grid_pts);
    let target_extra = match size {
        192 => 26,
        256 => 46,
        320 => 72,
        _ => 104,
    };
    let mut placed_extra = 0usize;
    for p in grid_pts {
        if placed_extra >= target_extra {
            break;
        }
        let [x, z] = ungrid(p);
        let near_canal = (x.abs() - canal_x).abs() < 26.0;
        let roll = bld_rng.unit();
        let kind = if near_canal && z.abs() < cross_z + 18.0 {
            if roll < 0.18 {
                BuildingKind::CivilianTower
            } else if roll < 0.52 {
                BuildingKind::CivilianBlock
            } else if roll < 0.80 {
                BuildingKind::CivilianLarge
            } else {
                BuildingKind::CivilianSmall
            }
        } else if roll < 0.22 {
            BuildingKind::CivilianBlock
        } else if roll < 0.58 {
            BuildingKind::CivilianLarge
        } else {
            BuildingKind::CivilianSmall
        };
        if try_place(&mut d, kind, p, wide_gap)
            || try_place(&mut d, BuildingKind::CivilianSmall, p, wide_gap)
        {
            placed_extra += 1;
        }
    }

    // 5. Harbor Park Forest sealing the two outer dockside Infantry-only Oil Derricks from Tanks.
    let tank_derricks: Vec<Point> = d
        .buildings
        .iter()
        .enumerate()
        .filter(|(bi, (k, _))| {
            k.is_oil_derrick() && !d.building_reach.iter().any(|&(idx, _)| idx == *bi)
        })
        .map(|(_, &(_, q))| q)
        .collect();
    let forest = Box::new(move |d: &Draft, p: Point| -> bool {
        if d.base_distance(p) < 26.0
            || d.road_distance(p) < 2.2
            || d.near_bridge(p, 3.6, 2.0)
            || d.near_building(p, 4.8)
            || d.shore_distance(p) < 0.35
        {
            return false;
        }
        if tank_derricks.iter().any(|&q| dist(p, q) < 13.0) {
            return false;
        }
        let [gx, gz] = ungrid(p);
        // Solid harbor park grove filling the outer ends between the twin canals (north & south).
        if gx.abs() < canal_x - canal_hw + 0.6 && gz.abs() >= park_start_z {
            return true;
        }
        // Decorative waterfront edge groves along the outer flanks (far from roads, bases & buildings).
        let outer_corner = gz.abs() > outer_z + 18.0 && gx.abs() > canal_x + canal_hw + 14.0;
        outer_corner
            && d.base_distance(p) > 36.0
            && !d.near_building(p, 11.5)
            && sin(p[0] * 0.14) * cos(p[1] * 0.14) > 0.36
    });

    Ok(Recipe {
        draft: d,
        forest: Some(forest),
    })
}

/// 3T: Y-canal hub with 120° rotational symmetry, 6 destructible concrete highway bridges
/// (3 inner triangular port hub + 3 outer flank), 3 parallel timber Infantry-only footbridges,
/// garrisoned block/tower inner bridgeheads, and dockside forest-park Infantry-only Oil Derricks.
fn recipe_3t(dice: &Dice, size: u32) -> Result<Recipe, &'static str> {
    let scale = f64::from(size) / 256.0;
    let base_angle = -PI / 2.0;
    let far = 92.0 * scale;
    let room = (181.0 * scale - 46.0) / (cos(base_angle).abs() + sin(base_angle).abs());
    let base_r = far.min(room);
    let base = polar(base_r, base_angle);

    let mut d = Draft::new(3, size, base);
    d.derrick_forest_clearance = 7.4;

    let turn = d.turn();
    let half_turn = turn * 0.5;
    let div_ang = base_angle + half_turn; // -PI / 6
    let (out, across) = (polar(1.0, div_ang), polar(1.0, div_ang + PI / 2.0));
    let on = |r: f64, side: f64| [out[0] * r + across[0] * side, out[1] * r + across[1] * side];

    let edge = d.edge(div_ang);
    let canal_hw = if size <= 192 { 4.8 } else { 5.1 };
    let bridge_span = canal_hw * 2.0 + 9.4;
    let foot_span = canal_hw * 2.0 + 8.6;

    // 1. Y-canal: 3 straight radial shipping canals meeting at [0, 0] and running past all corners.
    let arm_pts = straight_canal([0.0, 0.0], on(d.corner + 18.0, 0.0), canal_hw);
    for i in 0..3 {
        let turned = arm_pts
            .iter()
            .map(|&[u, v, w]| {
                let [tu, tv] = d.rotate(i, [u, v]);
                [tu, tv, w]
            })
            .collect();
        d.push_river(turned);
    }

    // 2. Bridges: 3 inner port bridges + 3 outer flank bridges + 3 parallel timber footbridges.
    let r_inner = (29.0 * scale + dice.knob("inner r", -2.0, 2.0) * scale).clamp(22.0, 48.0);
    let r_outer =
        (0.64 * edge + dice.knob("outer r", -2.5, 2.5) * scale).clamp(r_inner + 26.0, edge - 24.0);
    let r_foot = (r_outer + 13.0).min(edge - 12.0);

    d.add_bridge_ex(
        on(r_inner, 0.0),
        div_ang + PI / 2.0,
        bridge_span,
        BRIDGE_WIDTH,
        false,
        true,
    );
    d.add_bridge_ex(
        on(r_outer, 0.0),
        div_ang + PI / 2.0,
        bridge_span,
        BRIDGE_WIDTH,
        false,
        true,
    );
    d.add_bridge_ex(
        on(r_foot, 0.0),
        div_ang + PI / 2.0,
        foot_span,
        FOOTBRIDGE_WIDTH,
        true,
        false,
    );

    // 3. Collinear Highways (0.0° angle error across all 6 vehicle bridges).
    // Inner equilateral triangle connecting polar(2 * r_inner, base_angle) to next vertex:
    // midpoint is polar(r_inner, div_ang), exact perpendicular to the canal arm!
    let inner_v = polar(2.0 * r_inner, base_angle);
    let inner_next = d.rotate(1, inner_v);
    for i in 0..3 {
        d.push_road(
            vec![d.rotate(i, inner_v), d.rotate(i, inner_next)],
            HWY_HW,
            RoadKind::Highway,
            false,
        );
    }

    // Outer flank highway: dead-straight span across r_outer bridge + tangent cubic Beziers.
    let outer_hub = polar((base_r - 16.0).max(2.0 * r_inner + 10.0), base_angle);
    let outer_next = d.rotate(1, outer_hub);
    let ramp_straight = bridge_span * 0.5 + 3.2 + 1.6;
    let b_in = on(r_outer, -ramp_straight);
    let b_out = on(r_outer, ramp_straight);
    let lead_in = (dist(outer_hub, b_in) * 0.36).max(9.0);
    let lead_out = (dist(b_out, outer_next) * 0.36).max(9.0);
    let dir_in = {
        let (vx, vy) = (b_in[0] - outer_hub[0], b_in[1] - outer_hub[1]);
        let l = len(vx, vy).max(1.0);
        [vx / l, vy / l]
    };
    let dir_out = {
        let (vx, vy) = (outer_next[0] - b_out[0], outer_next[1] - b_out[1]);
        let l = len(vx, vy).max(1.0);
        [vx / l, vy / l]
    };
    let mut outer_pts = cubic_bezier(
        outer_hub,
        [
            outer_hub[0] + dir_in[0] * lead_in,
            outer_hub[1] + dir_in[1] * lead_in,
        ],
        [b_in[0] - across[0] * lead_in, b_in[1] - across[1] * lead_in],
        b_in,
        12,
    );
    outer_pts.extend(cubic_bezier(
        b_out,
        [
            b_out[0] + across[0] * lead_out,
            b_out[1] + across[1] * lead_out,
        ],
        [
            outer_next[0] - dir_out[0] * lead_out,
            outer_next[1] - dir_out[1] * lead_out,
        ],
        outer_next,
        12,
    ));
    for i in 0..3 {
        let rot = outer_pts.iter().map(|&p| d.rotate(i, p)).collect();
        d.push_road(rot, HWY_HW, RoadKind::Highway, false);
    }
    // Radial connector linking inner hub vertex to outer hub point.
    if dist(inner_v, outer_hub) > 6.0 {
        for i in 0..3 {
            d.push_road(
                vec![d.rotate(i, inner_v), d.rotate(i, outer_hub)],
                HWY_HW,
                RoadKind::Highway,
                false,
            );
        }
    }
    // UrbanStreet cross-grid flanking each sector's building blocks (clearing canals & bridges).
    {
        let street_clear = |d: &Draft, a: Point, b: Point| {
            let steps = (dist(a, b) / 4.0).ceil().max(2.0) as usize;
            (0..=steps).all(|k| {
                let q = lerp(a, b, k as f64 / steps as f64);
                d.in_map(q, 8.5)
                    && d.shore_distance(q) > STREET_HW + 2.6
                    && !d.near_bridge(q, 4.8, 4.0)
            })
        };
        let spoke_perp = polar(1.0, base_angle + PI / 2.0);
        let r_a = (2.0 * r_inner * 0.72).max(r_inner + 9.0);
        let r_b = (2.0 * r_inner * 1.12).min(base_r - 12.0);
        let side = (14.5 * scale.max(0.84)).clamp(12.0, 22.0);
        if r_b - r_a > 10.0 {
            for sign in [-1.0, 1.0] {
                let c_a = polar(r_a, base_angle);
                let c_b = polar(r_b, base_angle);
                let s_a = [
                    c_a[0] + spoke_perp[0] * side * sign,
                    c_a[1] + spoke_perp[1] * side * sign,
                ];
                let s_b = [
                    c_b[0] + spoke_perp[0] * side * sign,
                    c_b[1] + spoke_perp[1] * side * sign,
                ];
                if street_clear(&d, c_a, s_a)
                    && street_clear(&d, s_a, s_b)
                    && street_clear(&d, s_b, c_b)
                {
                    d.add_road(&[c_a, s_a, s_b, c_b], STREET_HW, RoadKind::UrbanStreet);
                }
            }
        }
    }

    // 4. Oil Derricks.
    let per_team = derricks_per_team(MapId::IndustrialCanals, 3, size);
    let inf_per_team = usize::from(per_team >= 2);
    let tank_per_team = per_team - inf_per_team;
    let mut inf_derricks: Vec<Point> = Vec::new();
    let mut rng = dice.scatter("derricks");

    if inf_per_team > 0 {
        let mut placed = false;
        let cands = [
            on(r_foot + 17.5, -14.5),
            on(r_foot + 17.5, 14.5),
            on(r_foot + 15.5, -26.0),
            on(r_foot + 15.5, 26.0),
            polar(edge * 0.78, div_ang - 0.24),
            polar(edge * 0.76, div_ang + 0.24),
        ];
        for (min_road_gap, min_base_gap, br_along, br_across) in [
            (15.0, 38.0, 15.5, 14.0),
            (13.8, 38.0, 15.5, 14.0),
            (13.2, 37.0, 14.5, 13.2),
        ] {
            if placed {
                break;
            }
            for &cand in &cands {
                let p = [
                    cand[0] + rng.range(-2.5, 2.5),
                    cand[1] + rng.range(-2.5, 2.5),
                ];
                let ok = d.orbit(p).iter().all(|&q| {
                    d.in_map(q, 14.0)
                        && d.base_distance(q) >= min_base_gap
                        && d.shore_distance(q) >= 8.5
                        && d.road_distance(q) >= min_road_gap
                        && !d.near_bridge(q, br_along, br_across)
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
                    let p = d.random_point(&mut rng, 15.0);
                    let ok = d.orbit(p).iter().all(|&q| {
                        d.in_map(q, 14.0)
                            && d.base_distance(q) >= min_base_gap
                            && d.shore_distance(q) >= 8.5
                            && d.road_distance(q) >= min_road_gap
                            && !d.near_bridge(q, br_along, br_across)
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

    let mut tank_placed = 0usize;
    let tank_cands = [
        polar(r_inner * 1.15, base_angle + 0.14),
        polar(r_inner * 1.15, base_angle - 0.14),
        on(r_inner + 14.0, -14.0),
        on(r_inner + 14.0, 14.0),
        on(r_outer - 14.0, -14.0),
        on(r_outer - 14.0, 14.0),
    ];
    for &p in &tank_cands {
        if tank_placed >= tank_per_team {
            break;
        }
        let ok = d.orbit(p).iter().all(|&q| {
            d.road_distance(q) > 3.6
                && d.road_distance(q) < 22.0
                && d.base_distance(q) >= 30.0
                && !inf_derricks.iter().any(|&iq| dist(q, iq) < 24.5)
        });
        if ok && d.place(BuildingKind::OilDerrick, p, Placing::default()) {
            tank_placed += 1;
        }
    }
    if tank_placed < tank_per_team {
        for _ in 0..6000 {
            if tank_placed >= tank_per_team {
                break;
            }
            let p = d.random_point(&mut rng, 14.0);
            let ok = d.orbit(p).iter().all(|&q| {
                d.road_distance(q) > 3.6
                    && d.road_distance(q) < 18.0
                    && d.base_distance(q) >= 30.0
                    && !inf_derricks.iter().any(|&iq| dist(q, iq) < 24.5)
            });
            if ok && d.place(BuildingKind::OilDerrick, p, Placing::default()) {
                tank_placed += 1;
            }
        }
    }
    if tank_placed < tank_per_team {
        return Err("too few tank derricks");
    }

    // 5. Garrisoned Bridgehead Towers + Blocks + Industrial Waterfront Buildings.
    let mut bld_rng = dice.scatter("buildings");
    let tight_gap = Placing {
        loose: true,
        gap: Some(3.4),
    };
    let wide_gap = Placing {
        loose: true,
        gap: Some(3.8),
    };
    let clear_of_inf = |d: &Draft, kind: BuildingKind, p: Point| {
        d.orbit(p).iter().all(|&q| {
            !inf_derricks.iter().any(|&iq| dist(q, iq) < 19.0) && bridge_clear(d, kind, q)
        })
    };

    for &p in &[
        on(r_inner + 12.0, -16.5),
        on(r_inner + 12.0, 16.5),
        on(r_outer - 12.0, -16.5),
        polar(2.0 * r_inner - 13.5, base_angle + 0.24),
        polar(2.0 * r_inner - 13.5, base_angle - 0.24),
    ] {
        let _ = (clear_of_inf(&d, BuildingKind::CivilianTower, p)
            && d.place(BuildingKind::CivilianTower, p, tight_gap))
            || (clear_of_inf(&d, BuildingKind::CivilianBlock, p)
                && d.place(BuildingKind::CivilianBlock, p, tight_gap));
    }
    for &p in &[
        on(r_inner - 11.5, -16.0),
        on(r_inner - 11.5, 16.0),
        on(r_outer - 11.5, 16.0),
        polar(2.0 * r_inner + 13.0, base_angle + 0.22),
        polar(2.0 * r_inner + 13.0, base_angle - 0.22),
    ] {
        let _ = (clear_of_inf(&d, BuildingKind::CivilianBlock, p)
            && d.place(BuildingKind::CivilianBlock, p, tight_gap))
            || (clear_of_inf(&d, BuildingKind::CivilianLarge, p)
                && d.place(BuildingKind::CivilianLarge, p, tight_gap));
    }

    let target_extra = match size {
        192 => 16,
        256 => 30,
        320 => 48,
        _ => 70,
    };
    let mut placed_extra = 0usize;
    for _ in 0..5000 {
        if placed_extra >= target_extra || d.buildings.len() + 3 > MAX_BUILDINGS {
            break;
        }
        let p = d.random_point(&mut bld_rng, 11.0);
        let ok = d.orbit(p).iter().all(|&q| {
            d.road_distance(q) < 28.0 && !inf_derricks.iter().any(|&iq| dist(q, iq) < 19.0)
        });
        if !ok {
            continue;
        }
        let r = len(p[0], p[1]);
        let roll = bld_rng.unit();
        let kind = if r < r_inner * 1.9 {
            if roll < 0.22 {
                BuildingKind::CivilianTower
            } else if roll < 0.56 {
                BuildingKind::CivilianBlock
            } else {
                BuildingKind::CivilianLarge
            }
        } else if roll < 0.20 {
            BuildingKind::CivilianBlock
        } else if roll < 0.56 {
            BuildingKind::CivilianLarge
        } else {
            BuildingKind::CivilianSmall
        };
        if (clear_of_inf(&d, kind, p) && d.place(kind, p, wide_gap))
            || (clear_of_inf(&d, BuildingKind::CivilianSmall, p)
                && d.place(BuildingKind::CivilianSmall, p, wide_gap))
        {
            placed_extra += 1;
        }
    }

    // 6. Forest seal around every Infantry-only dockside Oil Derrick.
    let inf_rings = inf_derricks.clone();
    let ring_outer = 16.5 * scale.clamp(0.85, 1.10);
    let tank_derricks: Vec<Point> = d
        .buildings
        .iter()
        .enumerate()
        .filter(|(bi, (k, _))| {
            k.is_oil_derrick() && !d.building_reach.iter().any(|&(idx, _)| idx == *bi)
        })
        .map(|(_, &(_, q))| q)
        .collect();
    let forest = Box::new(move |d: &Draft, p: Point| -> bool {
        if d.base_distance(p) < 26.0
            || d.road_distance(p) < 2.4
            || d.near_bridge(p, 3.8, 2.4)
            || d.near_building(p, 4.8)
            || d.shore_distance(p) < 0.4
        {
            return false;
        }
        if tank_derricks.iter().any(|&q| dist(p, q) < 13.0) {
            return false;
        }
        if inf_rings.iter().any(|&q| dist(p, q) <= ring_outer) {
            return true;
        }
        len(p[0], p[1]) > 0.74 * d.corner
            && d.base_distance(p) > 36.0
            && !d.near_building(p, 11.5)
            && sin(p[0] * 0.14) * cos(p[1] * 0.14) > 0.36
    });

    Ok(Recipe {
        draft: d,
        forest: Some(forest),
    })
}

/// 4T: `#` Cross-canal grid framing a contested central square port island, 4 corner base
/// quadrants, and 4 side-dock islands, with 12 destructible concrete highway bridges (4 central +
/// 8 outer ring), 4 parallel timber Infantry-only footbridges, and dockside forest-park
/// Infantry-only Oil Derricks (90° rotational symmetry).
fn recipe_4t(dice: &Dice, size: u32) -> Result<Recipe, &'static str> {
    let scale = f64::from(size) / 256.0;
    let half = f64::from(size) * 0.5;
    let canal_hw = if size <= 192 { 4.7 } else { 5.0 };
    let bridge_span = canal_hw * 2.0 + 9.2;
    let foot_span = canal_hw * 2.0 + 8.4;

    let canal_c = (28.0 * scale + dice.knob("canal offset", -2.0, 2.0) * scale).clamp(22.0, 44.0);
    let base_c = half - (29.5 * scale).clamp(24.0, 38.0);
    let base = grid(base_c, base_c);

    let mut d = Draft::new(4, size, base);
    d.derrick_forest_clearance = 7.4;

    // 1. Four straight canals forming a `#` grid at gx = ±canal_c and gz = ±canal_c.
    let end = half + 14.0;
    d.push_river(straight_canal(
        grid(canal_c, -end),
        grid(canal_c, end),
        canal_hw,
    ));
    d.push_river(straight_canal(
        grid(-canal_c, -end),
        grid(-canal_c, end),
        canal_hw,
    ));
    d.push_river(straight_canal(
        grid(-end, canal_c),
        grid(end, canal_c),
        canal_hw,
    ));
    d.push_river(straight_canal(
        grid(-end, -canal_c),
        grid(end, -canal_c),
        canal_hw,
    ));

    // 2. Orthogonal Highways & Bridges (0.0° angle error across all 12 vehicle bridges).
    let ring_c = (canal_c + 26.5 * scale + dice.knob("ring offset", -2.0, 2.0) * scale)
        .clamp(canal_c + bridge_span * 0.5 + 9.0, base_c - 18.0);
    let foot_off = (ring_c + 13.0).min(half - 16.0);
    let gx_ang = -PI / 4.0;

    // 4 central destructible highway bridges entering the central square port island.
    d.add_bridge_ex(
        grid(canal_c, 0.0),
        gx_ang,
        bridge_span,
        BRIDGE_WIDTH,
        false,
        true,
    );
    // 8 outer ring destructible highway bridges (4 teams * 2 crossings per side of the ring).
    d.add_bridge_ex(
        grid(canal_c, ring_c),
        gx_ang,
        bridge_span,
        BRIDGE_WIDTH,
        false,
        true,
    );
    d.add_bridge_ex(
        grid(canal_c, -ring_c),
        gx_ang,
        bridge_span,
        BRIDGE_WIDTH,
        false,
        true,
    );
    // 4 parallel timber Infantry-only footbridges on the outer flank.
    d.add_bridge_ex(
        grid(canal_c, foot_off),
        gx_ang,
        foot_span,
        FOOTBRIDGE_WIDTH,
        true,
        false,
    );

    // Central cross highways along gx = 0 and gz = 0.
    d.push_road(
        vec![grid(-ring_c, 0.0), grid(ring_c, 0.0)],
        HWY_HW,
        RoadKind::Highway,
        false,
    );
    d.push_road(
        vec![grid(0.0, -ring_c), grid(0.0, ring_c)],
        HWY_HW,
        RoadKind::Highway,
        false,
    );
    // Outer ring highway square at gx = ±ring_c and gz = ±ring_c (crisp L-corners, no stray stubs).
    for &s in &[-ring_c, ring_c] {
        d.push_road(
            vec![grid(-ring_c, s), grid(ring_c, s)],
            HWY_HW,
            RoadKind::Highway,
            false,
        );
        d.push_road(
            vec![grid(s, -ring_c), grid(s, ring_c)],
            HWY_HW,
            RoadKind::Highway,
            false,
        );
    }
    // Orthogonal UrbanStreet loops weaving between side-dock & corner-quadrant building blocks.
    let mut street_block_centers_4t: Vec<Point> = Vec::new();
    {
        let street_clear = |d: &Draft, a: Point, b: Point| {
            let steps = (dist(a, b) / 4.0).ceil().max(2.0) as usize;
            (0..=steps).all(|k| {
                let q = lerp(a, b, k as f64 / steps as f64);
                d.in_map(q, 8.5)
                    && d.shore_distance(q) > STREET_HW + 2.5
                    && !d.near_bridge(q, 4.8, 4.0)
            })
        };
        let sx = (ring_c + 16.0 * scale.max(0.84)).min(half - 11.5);
        let gz_end = (canal_c - canal_hw - 6.2).max(0.0);
        if sx >= ring_c + 10.5 && gz_end >= 7.5 {
            let p0 = grid(ring_c, 0.0);
            let p1 = grid(sx, 0.0);
            let p2 = grid(sx, gz_end);
            let p3 = grid(ring_c, gz_end);
            if street_clear(&d, p1, p2) && street_clear(&d, p2, p3) && street_clear(&d, p0, p1) {
                d.add_road(&[p0, p1, p2, p3], STREET_HW, RoadKind::UrbanStreet);
                street_block_centers_4t.push(grid((ring_c + sx) * 0.5, gz_end * 0.5));
            }
        }
        let sq = (ring_c + 15.0 * scale.max(0.82)).min(base_c - 10.5);
        if sq >= ring_c + 10.0 {
            let c0 = grid(ring_c, sq);
            let c1 = grid(sq, sq);
            let c2 = grid(sq, ring_c);
            if street_clear(&d, c0, c1) && street_clear(&d, c1, c2) {
                d.add_road(&[c0, c1, c2], STREET_HW, RoadKind::UrbanStreet);
                street_block_centers_4t.push(grid((ring_c + sq) * 0.5, (ring_c + sq) * 0.5));
            }
        }
    }

    // 3. Oil Derricks.
    let per_team = derricks_per_team(MapId::IndustrialCanals, 4, size);
    let inf_per_team = usize::from(per_team >= 2);
    let tank_per_team = per_team - inf_per_team;
    let mut inf_derricks: Vec<Point> = Vec::new();
    let mut rng = dice.scatter("derricks");

    let park_start = ring_c + HWY_HW + 2.2;
    if inf_per_team > 0 {
        let park_z = (ring_c + 24.5 * scale).clamp(ring_c + 18.5, half - 14.5);
        let cands = [
            grid(rng.range(-3.0, 3.0), park_z),
            grid(0.0, park_z),
            grid(0.0, (park_z + half - 13.0) * 0.5),
            grid(0.0, half - 15.0),
        ];
        let mut placed = false;
        for &p in &cands {
            if d.place_with_reach(
                BuildingKind::OilDerrick,
                p,
                Placing::default(),
                Reachability::Infantry,
            ) {
                inf_derricks.extend(d.orbit(p));
                placed = true;
                break;
            }
        }
        if !placed {
            return Err("no infantry derrick site");
        }
    }

    // Central port island Tank derrick (1 per team = 4 total in the central island quadrants!).
    let mut tank_placed = 0usize;
    let cd = (canal_c * 0.45).clamp(9.4, canal_c - canal_hw - 6.6);
    for &p in &[grid(cd, cd), grid(cd - 0.8, cd - 0.8), grid(cd + 0.8, cd)] {
        if tank_placed >= tank_per_team {
            break;
        }
        if d.place(BuildingKind::OilDerrick, p, Placing::default()) {
            tank_placed += 1;
            break;
        }
    }
    let outer_cands = [
        grid(ring_c + 13.0 * scale, canal_c + 16.0 * scale),
        grid(canal_c + 16.0 * scale, ring_c + 13.0 * scale),
        grid(half - 18.0, canal_c + 15.0 * scale),
        grid(canal_c + 15.0 * scale, half - 18.0),
        grid(ring_c - 12.0, canal_c + 15.0 * scale),
    ];
    for &cand in &outer_cands {
        if tank_placed >= tank_per_team {
            break;
        }
        let p = [
            cand[0] + rng.range(-2.0, 2.0),
            cand[1] + rng.range(-2.0, 2.0),
        ];
        let ok = d.orbit(p).iter().all(|&q| {
            let [gx, gz] = ungrid(q);
            let in_side_park = (gx.abs() < canal_c + 1.0 && gz.abs() > park_start - 2.0)
                || (gz.abs() < canal_c + 1.0 && gx.abs() > park_start - 2.0);
            !in_side_park
                && d.base_distance(q) >= 32.0
                && !inf_derricks.iter().any(|&iq| dist(q, iq) < 22.0)
        });
        if ok && d.place(BuildingKind::OilDerrick, p, Placing::default()) {
            tank_placed += 1;
        }
    }
    if tank_placed < tank_per_team {
        for _ in 0..6000 {
            if tank_placed >= tank_per_team {
                break;
            }
            let p = d.random_point(&mut rng, 14.0);
            let ok = d.orbit(p).iter().all(|&q| {
                let [gx, gz] = ungrid(q);
                let in_side_park = (gx.abs() < canal_c + 1.0 && gz.abs() > park_start - 2.0)
                    || (gz.abs() < canal_c + 1.0 && gx.abs() > park_start - 2.0);
                !in_side_park
                    && d.base_distance(q) >= 32.0
                    && d.road_distance(q) < 22.0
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

    // 4. Bridgehead Towers + Blocks + Industrial Quadrant Buildings.
    let mut bld_rng = dice.scatter("buildings");
    let tight_gap = Placing {
        loose: false,
        gap: Some(3.4),
    };
    let wide_gap = Placing {
        loose: false,
        gap: Some(3.8),
    };
    let has_inf = inf_per_team > 0;
    let not_in_park = |p: Point| {
        if !has_inf {
            return true;
        }
        let [gx, gz] = ungrid(p);
        !((gx.abs() < canal_c + 2.0 && gz.abs() > park_start - 3.0)
            || (gz.abs() < canal_c + 2.0 && gx.abs() > park_start - 3.0))
    };
    let try_place = |d: &mut Draft, kind: BuildingKind, p: Point, how: Placing| -> bool {
        d.buildings.len() + d.teams <= MAX_BUILDINGS
            && d.orbit(p)
                .iter()
                .all(|&q| not_in_park(q) && bridge_clear(d, kind, q))
            && d.place(kind, p, how)
    };

    // Fill 4T UrbanStreet block interiors so small streets weave directly between urban buildings.
    for &p in &street_block_centers_4t {
        let _ = try_place(&mut d, BuildingKind::CivilianBlock, p, tight_gap)
            || try_place(&mut d, BuildingKind::CivilianLarge, p, tight_gap)
            || try_place(&mut d, BuildingKind::CivilianSmall, p, tight_gap);
    }

    let bh_out = (canal_c + canal_hw + 10.4).min(ring_c - 11.2);
    for &p in &[
        grid(bh_out, 12.8),
        grid(12.8, bh_out),
        grid(bh_out, ring_c - 12.8),
        grid(ring_c + 12.8, canal_c + canal_hw + 11.5),
        grid(canal_c + canal_hw + 11.5, ring_c + 12.8),
        grid(ring_c + 12.8, ring_c - 12.8),
        grid(ring_c - 12.8, ring_c + 12.8),
        grid(0.0, ring_c + 22.0),
    ] {
        let _ = try_place(&mut d, BuildingKind::CivilianTower, p, tight_gap)
            || try_place(&mut d, BuildingKind::CivilianBlock, p, tight_gap);
    }
    for &p in &[
        grid(bh_out, -12.2),
        grid(ring_c - 11.0, bh_out),
        grid(ring_c + 11.6, canal_c + canal_hw + 22.0),
        grid(canal_c + canal_hw + 22.0, ring_c + 11.6),
        grid(ring_c - 11.2, ring_c - 11.2),
        grid(half - 14.0, canal_c + canal_hw + 11.0),
        grid(canal_c + canal_hw + 11.0, half - 14.0),
    ] {
        let _ = try_place(&mut d, BuildingKind::CivilianBlock, p, tight_gap)
            || try_place(&mut d, BuildingKind::CivilianLarge, p, tight_gap);
    }

    let step = 13.5;
    let mut grid_pts: Vec<Point> = Vec::new();
    let mut gx = 6.5;
    while gx < half - 10.0 {
        let mut gz = 6.5;
        while gz < half - 10.0 {
            grid_pts.push(grid(
                gx + bld_rng.range(-1.0, 1.0),
                gz + bld_rng.range(-1.0, 1.0),
            ));
            gz += step;
        }
        gx += step;
    }
    bld_rng.shuffle(&mut grid_pts);
    let target_extra = match size {
        192 => 14,
        256 => 28,
        320 => 46,
        _ => 68,
    };
    let mut placed_extra = 0usize;
    for p in grid_pts {
        if placed_extra >= target_extra {
            break;
        }
        let [x, z] = ungrid(p);
        let inner_zone = x < ring_c && z < ring_c;
        let roll = bld_rng.unit();
        let kind = if inner_zone {
            if roll < 0.20 {
                BuildingKind::CivilianTower
            } else if roll < 0.56 {
                BuildingKind::CivilianBlock
            } else if roll < 0.82 {
                BuildingKind::CivilianLarge
            } else {
                BuildingKind::CivilianSmall
            }
        } else if roll < 0.20 {
            BuildingKind::CivilianBlock
        } else if roll < 0.56 {
            BuildingKind::CivilianLarge
        } else {
            BuildingKind::CivilianSmall
        };
        if try_place(&mut d, kind, p, wide_gap)
            || try_place(&mut d, BuildingKind::CivilianSmall, p, wide_gap)
        {
            placed_extra += 1;
        }
    }

    // 5. Harbor Park Forest sealing the 4 outer side-dock Infantry-only Oil Derricks from Tanks.
    let tank_derricks: Vec<Point> = d
        .buildings
        .iter()
        .enumerate()
        .filter(|(bi, (k, _))| {
            k.is_oil_derrick() && !d.building_reach.iter().any(|&(idx, _)| idx == *bi)
        })
        .map(|(_, &(_, q))| q)
        .collect();
    let forest = Box::new(move |d: &Draft, p: Point| -> bool {
        if d.base_distance(p) < 26.0
            || d.road_distance(p) < 2.2
            || d.near_bridge(p, 3.6, 2.0)
            || d.near_building(p, 4.8)
            || d.shore_distance(p) < 0.35
        {
            return false;
        }
        if tank_derricks.iter().any(|&q| dist(p, q) < 13.0) {
            return false;
        }
        let [gx, gz] = ungrid(p);
        let in_side_park = has_inf
            && ((gx.abs() < canal_c - canal_hw + 0.6 && gz.abs() >= park_start)
                || (gz.abs() < canal_c - canal_hw + 0.6 && gx.abs() >= park_start));
        if in_side_park {
            return true;
        }
        gx.abs().max(gz.abs()) > ring_c + 20.0
            && d.base_distance(p) > 36.0
            && !d.near_building(p, 11.5)
            && sin(p[0] * 0.14) * cos(p[1] * 0.14) > 0.36
    });

    Ok(Recipe {
        draft: d,
        forest: Some(forest),
    })
}
