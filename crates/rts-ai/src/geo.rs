//! Shared deterministic, strictly Fog-of-War-safe terrain & tactical geometry helpers.
//!
//! Available to all `rts-ai` bots and exploiters (`crate::geo::*`) so bots do not have to
//! re-implement boilerplate terrain queries, footprint alignment, stealth cover lookup, or
//! high-ground staging. Every function reads ONLY static `obs.terrain` and FoW-filtered
//! `BotObservation` state (zero hidden information).

use std::f32::consts::TAU;

use rts_sim::types::{BuildingKind, FowState, TerrainCell, UnitKind, NEUTRAL_ID};

use crate::observe::BotObservation;
use crate::planner::is_valid_build_site_with_spacing;

/// Best stealth cover option near a desired scout/spotter position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StealthCover {
    /// Forest tile (`3.2t` stealth detect radius, `0.60x` dmg, impassable to Tanks).
    Forest(f32, f32),
    /// Unoccupied or friendly-occupied Civilian Building (`3.2t` stealth, `+5..20%` vision/range).
    CivilianBuilding { id: u32, x: f32, z: f32 },
    /// Crops tile (`12t` stealth detect radius, `0.80x` dmg).
    Crops(f32, f32),
}

impl StealthCover {
    pub fn pos(self) -> (f32, f32) {
        match self {
            Self::Forest(x, z) | Self::Crops(x, z) => (x, z),
            Self::CivilianBuilding { x, z, .. } => (x, z),
        }
    }
}

/// Clamps `(x, z)` inside the playable map interior with `margin` tiles of padding.
#[inline]
pub fn clamp_map(obs: &BotObservation<'_>, x: f32, z: f32, margin: f32) -> (f32, f32) {
    let max_x = (obs.map_width as f32 - margin).max(margin);
    let max_z = (obs.map_height as f32 - margin).max(margin);
    (x.clamp(margin, max_x), z.clamp(margin, max_z))
}

/// Aligns a candidate building center to the exact tile parity of `kind`'s footprint:
/// odd dimensions (e.g. `5x5` Factory) center on half-tiles (`n + 0.5`), while even
/// dimensions (e.g. `4x4` Barracks/Helipad) center on integer coordinates (`n.0`).
#[inline]
pub fn align_build_center(kind: BuildingKind, x: f32, z: f32) -> (f32, f32) {
    let (fx, fz) = kind.footprint();
    let ax = if fx % 2 == 1 {
        x.floor() + 0.5
    } else {
        x.round()
    };
    let az = if fz % 2 == 1 {
        z.floor() + 0.5
    } else {
        z.round()
    };
    (ax, az)
}

/// Searches outward from `(anchor_x, anchor_z)` for the closest valid footprint-aligned site for
/// `kind`, with a slight directional preference toward `(toward_x, toward_z)`.
pub fn find_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    anchor_x: f32,
    anchor_z: f32,
    toward_x: f32,
    toward_z: f32,
    max_radius: f32,
    other_spacing: f32,
) -> Option<(f32, f32)> {
    let dir_x = toward_x - anchor_x;
    let dir_z = toward_z - anchor_z;
    let dir_len = dir_x.hypot(dir_z).max(1e-3);
    let ux = dir_x / dir_len;
    let uz = dir_z / dir_len;
    // Spread teammates on crowded maps so multiple bots do not race for identical sites.
    let crowded = obs.ally_units.len() >= 6;
    let retry_spin = if crowded { (obs.tick / 200) as f32 * 0.85 } else { 0.0 };
    let pid_ang = if crowded { (obs.player_id as f32) * 1.618_034 + retry_spin } else { 0.0 };
    let (pref_x, pref_z) = if crowded {
        (pid_ang.cos(), pid_ang.sin())
    } else {
        (ux, uz)
    };
    let avoid_ally_eng = crowded && obs.my_buildings.is_empty();

    let search = |limit_r: i32, spacing: f32, yield_to_ally: bool| -> Option<(f32, f32)> {
        let mut best: Option<(f32, (f32, f32))> = None;
        // Coarse-to-fine ring search keeps crowded-map lookups fast and deterministic.
        let mut r = 0i32;
        while r <= limit_r {
            let step = if r <= 24 { 2 } else if r <= 60 { 3 } else { 4 };
            let samples = if r == 0 { 1 } else { (r * 3).clamp(12, 64) };
            for s in 0..samples {
                let ang = pid_ang + (s as f32 / samples as f32) * TAU;
                let raw_x = anchor_x + ang.cos() * r as f32;
                let raw_z = anchor_z + ang.sin() * r as f32;
                let (cx, cz) = align_build_center(kind, raw_x, raw_z);
                if !is_valid_build_site_with_spacing(obs, kind, cx, cz, spacing) {
                    continue;
                }
                if yield_to_ally
                    && obs.ally_units.iter().any(|u| {
                        u.owner < obs.player_id
                            && u.kind == UnitKind::Engineer
                            && (u.x - cx).hypot(u.z - cz) < 11.5
                    })
                {
                    continue;
                }
                let dx = cx - anchor_x;
                let dz = cz - anchor_z;
                let dist = dx.hypot(dz);
                let fwd_bonus = (dx * pref_x + dz * pref_z).clamp(-10.0, 12.0) * 0.22;
                let score = dist - fwd_bonus;
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, (cx, cz)));
                }
            }
            if best.is_some() && r >= 18 {
                break;
            }
            r += step;
        }
        best.map(|b| b.1)
    };

    let max_r = max_radius.max(4.0) as i32;
    search(max_r, other_spacing, avoid_ally_eng).or_else(|| {
        if avoid_ally_eng || other_spacing > 0.0 || max_r < 120 {
            search(max_r.max(120), 0.0, false)
        } else {
            None
        }
    })
}

/// Finds the best stealth spotter cover within `max_radius` of `(x, z)`.
///
/// Prefers `Forest` (`3.2t` detect) > unoccupied/friendly `CivilianBuilding` (`3.2t` detect +
/// vision bonus, essential on `urban_desert` where no Forests/Crops exist) > `Crops` (`12t` detect).
pub fn find_nearest_stealth_cover(
    obs: &BotObservation<'_>,
    x: f32,
    z: f32,
    max_radius: f32,
) -> Option<StealthCover> {
    let w = obs.map_width as i32;
    let h = obs.map_height as i32;
    let r = max_radius.ceil() as i32;
    let r_sq = max_radius * max_radius;
    let cx = x.round() as i32;
    let cz = z.round() as i32;

    let mut best_forest: Option<(f32, f32, f32)> = None;
    let mut best_crops: Option<(f32, f32, f32)> = None;

    let min_x = (cx - r).max(3);
    let max_x = (cx + r).min(w - 4);
    let min_z = (cz - r).max(3);
    let max_z = (cz + r).min(h - 4);

    let step = if r > 28 { 2 } else { 1 };
    let mut iz = min_z;
    while iz <= max_z {
        let mut ix = min_x;
        while ix <= max_x {
            let fx = ix as f32 + 0.5;
            let fz = iz as f32 + 0.5;
            let d_sq = (fx - x).powi(2) + (fz - z).powi(2);
            if d_sq <= r_sq {
                match obs.terrain.cell_at(ix as u32, iz as u32) {
                    TerrainCell::Forest => {
                        if best_forest.is_none_or(|b| d_sq < b.0) {
                            best_forest = Some((d_sq, fx, fz));
                        }
                    }
                    TerrainCell::Crops => {
                        if best_crops.is_none_or(|b| d_sq < b.0) {
                            best_crops = Some((d_sq, fx, fz));
                        }
                    }
                    _ => {}
                }
            }
            ix += step;
        }
        iz += step;
    }

    if let Some((_, fx, fz)) = best_forest {
        return Some(StealthCover::Forest(fx, fz));
    }

    // Check intact neutral or friendly-garrisoned Civilian Buildings (key on `urban_desert`).
    let mut best_civ: Option<(f32, u32, f32, f32)> = None;
    for b in &obs.civilian_buildings {
        if b.hp <= b.max_hp * 0.35 {
            continue;
        }
        if b.team != NEUTRAL_ID && b.team != obs.team_id {
            continue;
        }
        let d_sq = (b.x - x).powi(2) + (b.z - z).powi(2);
        if d_sq <= r_sq && best_civ.is_none_or(|c| d_sq < c.0) {
            best_civ = Some((d_sq, b.id, b.x, b.z));
        }
    }
    if let Some((_, id, bx, bz)) = best_civ {
        return Some(StealthCover::CivilianBuilding { id, x: bx, z: bz });
    }

    best_crops.map(|(_, fx, fz)| StealthCover::Crops(fx, fz))
}

/// Picks the best Tank-passable tile within `radius` of `(target_x, target_z)`, rewarding
/// high ground (`height > 1.0`, which grants `+2t` vision & `+5%` weapon range per tile of
/// elevation) and penalizing cramped water/cliff/forest edges.
pub fn best_tank_ground(
    obs: &BotObservation<'_>,
    target_x: f32,
    target_z: f32,
    radius: f32,
) -> (f32, f32) {
    let (tx, tz) = clamp_map(obs, target_x, target_z, 5.0);
    let r = radius.clamp(2.0, 24.0) as i32;
    let step = if r >= 14 { 3 } else { 2 };
    let w = obs.map_width as i32;
    let h = obs.map_height as i32;
    let cx = tx.round() as i32;
    let cz = tz.round() as i32;
    let r_sq = (r as f32) * (r as f32);

    let mut best: Option<(f32, (f32, f32))> = None;
    let mut iz = (cz - r).max(5);
    while iz <= (cz + r).min(h - 6) {
        let mut ix = (cx - r).max(5);
        while ix <= (cx + r).min(w - 6) {
            let fx = ix as f32 + 0.5;
            let fz = iz as f32 + 0.5;
            let d_sq = (fx - tx).powi(2) + (fz - tz).powi(2);
            if d_sq <= r_sq && obs.terrain.is_terrain_passable(UnitKind::Tank, fx, fz) {
                let elev = (obs.terrain.sample_height(fx, fz) - 1.0).max(0.0);
                let mut edge_pen = 0.0_f32;
                for (ox, oz) in [(3.0, 0.0), (-3.0, 0.0), (0.0, 3.0), (0.0, -3.0)] {
                    let nx = (fx + ox).clamp(2.0, obs.map_width as f32 - 3.0);
                    let nz = (fz + oz).clamp(2.0, obs.map_height as f32 - 3.0);
                    if !obs.terrain.is_terrain_passable(UnitKind::Tank, nx, nz) {
                        edge_pen += 1.6;
                    }
                }
                let score = elev * 3.5 - d_sq.sqrt() * 0.25 - edge_pen;
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, (fx, fz)));
                }
            }
            ix += step;
        }
        iz += step;
    }

    best.map_or_else(
        || obs.terrain.find_nearest_passable(UnitKind::Tank, tx, tz, 14),
        |b| b.1,
    )
}

/// Finds the closest unexplored (`FowState::Unexplored`) walkable tile inside an angular sector
/// centered on `dir_rad ± half_arc_rad` from `(origin_x, origin_z)`.
pub fn nearest_unexplored_in_sector(
    obs: &BotObservation<'_>,
    origin_x: f32,
    origin_z: f32,
    dir_rad: f32,
    half_arc_rad: f32,
    min_dist: f32,
    max_dist: f32,
) -> Option<(f32, f32)> {
    let step = 8.0_f32;
    let mut best: Option<(f32, (f32, f32))> = None;
    let mut r = min_dist.max(10.0);
    while r <= max_dist {
        let arc_samples = ((r * half_arc_rad * 2.0) / 14.0).ceil().clamp(3.0, 21.0) as usize;
        for s in 0..arc_samples {
            let frac = if arc_samples == 1 {
                0.5
            } else {
                s as f32 / (arc_samples - 1) as f32
            };
            let ang = dir_rad - half_arc_rad + frac * (2.0 * half_arc_rad);
            let px = origin_x + ang.cos() * r;
            let pz = origin_z + ang.sin() * r;
            if px < 8.0
                || px > obs.map_width as f32 - 8.0
                || pz < 8.0
                || pz > obs.map_height as f32 - 8.0
            {
                continue;
            }
            if obs.fow_at(px, pz) != FowState::Unexplored {
                continue;
            }
            if !obs.terrain.is_terrain_passable(UnitKind::Infantry, px, pz) {
                continue;
            }
            let d_sq = (px - origin_x).powi(2) + (pz - origin_z).powi(2);
            if best.is_none_or(|b| d_sq < b.0) {
                best = Some((d_sq, (px, pz)));
            }
        }
        if best.is_some() {
            break;
        }
        r += step;
    }
    best.map(|b| b.1)
}

/// Finds the bridge tile (`TerrainCell::Bridge`) closest to the midpoint between `from` and `to`,
/// useful for staging or flanking across river chokepoints.
pub fn nearest_bridge_between(
    obs: &BotObservation<'_>,
    from_x: f32,
    from_z: f32,
    to_x: f32,
    to_z: f32,
) -> Option<(f32, f32)> {
    let mid_x = 0.5 * (from_x + to_x);
    let mid_z = 0.5 * (from_z + to_z);
    let mut best: Option<(f32, (f32, f32))> = None;
    let w = obs.map_width;
    let h = obs.map_height;
    let mut iz = 4u32;
    while iz + 4 < h {
        let mut ix = 4u32;
        while ix + 4 < w {
            if obs.terrain.cell_at(ix, iz) == TerrainCell::Bridge {
                let fx = ix as f32 + 0.5;
                let fz = iz as f32 + 0.5;
                let d_sq = (fx - mid_x).powi(2) + (fz - mid_z).powi(2);
                if best.is_none_or(|b| d_sq < b.0) {
                    best = Some((d_sq, (fx, fz)));
                }
            }
            ix += 2;
        }
        iz += 2;
    }
    best.map(|b| b.1)
}

/// Computes a Tank-passable lateral flanking waypoint at `radius` from `(target_x, target_z)`
/// rotated `±angle_rad` off the `(target -> from)` axis (`side >= 0.0` = left/CCW, `< 0.0` = right/CW).
pub fn flank_waypoint(
    obs: &BotObservation<'_>,
    from_x: f32,
    from_z: f32,
    target_x: f32,
    target_z: f32,
    side: f32,
    angle_rad: f32,
    radius: f32,
) -> (f32, f32) {
    let base_ang = (from_z - target_z).atan2(from_x - target_x);
    let sign = if side >= 0.0 { 1.0 } else { -1.0 };
    let ang = base_ang + sign * angle_rad;
    let (rx, rz) = clamp_map(
        obs,
        target_x + ang.cos() * radius,
        target_z + ang.sin() * radius,
        6.0,
    );
    obs.terrain.find_nearest_passable(UnitKind::Tank, rx, rz, 14)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rts_sim::types::{MapId, MatchConfig};
    use rts_sim::World;

    #[test]
    fn align_build_center_matches_footprint_parity() {
        assert_eq!(
            align_build_center(BuildingKind::Factory, 50.2, 60.8),
            (50.5, 60.5)
        );
        assert_eq!(
            align_build_center(BuildingKind::Barracks, 50.2, 60.8),
            (50.0, 61.0)
        );
        assert_eq!(
            align_build_center(BuildingKind::Helipad, 50.7, 60.1),
            (51.0, 60.0)
        );
    }

    #[test]
    fn find_build_site_and_stealth_cover_work_across_biomes() {
        for map in [MapId::AlpineVillage, MapId::UrbanDesert, MapId::Farmland] {
            let mut cfg = MatchConfig::symmetric_sized(101, 2, 2, 256, 256);
            cfg.map = map;
            let world = World::new_match(cfg);
            let obs = BotObservation::from_world(&world, 0, 0);
            let eng = obs.my_units[0];

            let site = find_build_site(
                &obs,
                BuildingKind::Barracks,
                eng.x,
                eng.z,
                128.0,
                128.0,
                40.0,
                2.5,
            );
            assert!(site.is_some(), "expected valid Barracks site on {map:?}");
            let (bx, bz) = site.unwrap();
            assert!(is_valid_build_site_with_spacing(
                &obs,
                BuildingKind::Barracks,
                bx,
                bz,
                2.5
            ));

            let (tx, tz) = best_tank_ground(&obs, eng.x + 20.0, eng.z + 20.0, 12.0);
            assert!(obs.terrain.is_terrain_passable(UnitKind::Tank, tx, tz));

            let unexp = nearest_unexplored_in_sector(
                &obs,
                eng.x,
                eng.z,
                (128.0 - eng.z).atan2(128.0 - eng.x),
                0.7,
                20.0,
                140.0,
            );
            assert!(unexp.is_some(), "expected unexplored tile on {map:?}");

            if map == MapId::UrbanDesert {
                // UrbanDesert has zero Forests/Crops; stealth cover near map center must resolve to a CivilianBuilding.
                let mut w_vis = world;
                w_vis.spawn_match_unit(UnitKind::Infantry, 0, 0, 128.0, 128.0, 0.0);
                w_vis.refresh_spatial_and_fow();
                let obs_vis = BotObservation::from_world(&w_vis, 0, 0);
                let cover = find_nearest_stealth_cover(&obs_vis, 128.0, 128.0, 60.0);
                assert!(
                    matches!(cover, Some(StealthCover::CivilianBuilding { .. })),
                    "UrbanDesert cover should select CivilianBuilding, got {cover:?}"
                );
            }
        }
    }
}
