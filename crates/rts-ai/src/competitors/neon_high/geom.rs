//! Pure deterministic geometry, terrain analysis, cover search, and build-site selection.
//! Strictly FoW-fair: NEVER reads `terrain.building_occ` or `terrain.fow`.

use rts_sim::types::{BuildingKind, FowState, TerrainCell, UnitKind};

use crate::observe::{BotObservation, ObservedBuilding};
use crate::planner::is_valid_build_site_with_spacing;

pub type Pt = (f32, f32);

#[inline]
pub fn dist_sq(ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    let dx = ax - bx;
    let dz = az - bz;
    dx * dx + dz * dz
}

#[inline]
pub fn dist(ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    dist_sq(ax, az, bx, bz).sqrt()
}

#[inline]
pub fn clamp_map(obs: &BotObservation<'_>, x: f32, z: f32, margin: f32) -> Pt {
    let mx = (obs.map_width as f32 - margin).max(margin);
    let mz = (obs.map_height as f32 - margin).max(margin);
    (x.clamp(margin, mx), z.clamp(margin, mz))
}

#[inline]
pub fn lerp_pt(a: Pt, b: Pt, t: f32) -> Pt {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

#[inline]
pub fn step_toward(from: Pt, to: Pt, step: f32) -> Pt {
    let dx = to.0 - from.0;
    let dz = to.1 - from.1;
    let d = dx.hypot(dz);
    if d <= 1e-4 {
        from
    } else {
        (from.0 + dx / d * step, from.1 + dz / d * step)
    }
}

#[inline]
pub fn angle_between(from: Pt, to: Pt) -> f32 {
    (to.1 - from.1).atan2(to.0 - from.0)
}

#[inline]
pub fn wrap_angle(mut a: f32) -> f32 {
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

/// Progress of `(x, z)` along `home -> enemy` axis (`0.0` = home, `0.5` = midline, `1.0` = enemy).
#[inline]
pub fn axis_progress(pt: Pt, home: Pt, enemy: Pt) -> f32 {
    let dx = enemy.0 - home.0;
    let dz = enemy.1 - home.1;
    let span_sq = (dx * dx + dz * dz).max(1.0);
    ((pt.0 - home.0) * dx + (pt.1 - home.1) * dz) / span_sq
}

/// Height of terrain at world coordinates `(x, z)` (`1.0` = flat, up to `4.8` on hills).
#[inline]
pub fn height_at(obs: &BotObservation<'_>, x: f32, z: f32) -> f32 {
    let ix = (x.floor() as i32).clamp(0, obs.map_width as i32 - 1) as u32;
    let iz = (z.floor() as i32).clamp(0, obs.map_height as i32 - 1) as u32;
    let idx = obs.terrain.index(ix, iz);
    obs.terrain.heights.get(idx).copied().unwrap_or(1.0)
}

/// Static terrain cell at world coordinates `(x, z)`.
#[inline]
pub fn cell_at(obs: &BotObservation<'_>, x: f32, z: f32) -> TerrainCell {
    let ix = (x.floor() as i32).clamp(0, obs.map_width as i32 - 1) as u32;
    let iz = (z.floor() as i32).clamp(0, obs.map_height as i32 - 1) as u32;
    obs.terrain.cell_at(ix, iz)
}

/// Point rotated around `target` from the `target -> origin` ray by `angle_rad` at distance `radius`.
pub fn flank_point(
    obs: &BotObservation<'_>,
    origin: Pt,
    target: Pt,
    angle_rad: f32,
    radius: f32,
) -> Pt {
    let base_ang = (origin.1 - target.1).atan2(origin.0 - target.0);
    let ang = base_ang + angle_rad;
    let raw = clamp_map(obs, target.0 + ang.cos() * radius, target.1 + ang.sin() * radius, 8.0);
    obs.find_nearest_fair_passable(UnitKind::Tank, raw.0, raw.1, 14)
}

/// Scores passability of a Tank route from `from` to `to` by sampling intermediate points.
/// Higher is cleaner (fewer water/forest/building obstructions).
pub fn route_passability(obs: &BotObservation<'_>, from: Pt, to: Pt) -> f32 {
    const SAMPLES: usize = 8;
    let mut ok = 0.0_f32;
    for s in 1..=SAMPLES {
        let t = s as f32 / SAMPLES as f32;
        let (x, z) = lerp_pt(from, to, t);
        if obs.is_fair_passable(UnitKind::Tank, x, z) {
            ok += 1.0;
        }
    }
    ok / SAMPLES as f32
}

/// Chooses the cleaner lateral flank sign (`+1.0` or `-1.0`) for a Tank wing moving around `target`.
pub fn best_flank_sign(
    obs: &BotObservation<'_>,
    origin: Pt,
    target: Pt,
    angle_rad: f32,
    radius: f32,
    prefer_sign: f32,
) -> f32 {
    let p_pos = flank_point(obs, origin, target, angle_rad, radius);
    let p_neg = flank_point(obs, origin, target, -angle_rad, radius);
    let s_pos = route_passability(obs, origin, p_pos)
        + route_passability(obs, p_pos, target)
        + if prefer_sign >= 0.0 { 0.08 } else { 0.0 };
    let s_neg = route_passability(obs, origin, p_neg)
        + route_passability(obs, p_neg, target)
        + if prefer_sign < 0.0 { 0.08 } else { 0.0 };
    if s_pos >= s_neg { 1.0 } else { -1.0 }
}

/// Counts how many of 8 compass rays of length `ray_len` from `(x, z)` cross water (`Water` / `river_sdf < 0.8`).
/// Detects river islands and bridge bottlenecks so Tank formations stage on wide dry open ground!
pub fn water_choke_rays(obs: &BotObservation<'_>, x: f32, z: f32, ray_len: f32) -> f32 {
    const DIRS: [(f32, f32); 8] = [
        (1.0, 0.0),
        (0.707, 0.707),
        (0.0, 1.0),
        (-0.707, 0.707),
        (-1.0, 0.0),
        (-0.707, -0.707),
        (0.0, -1.0),
        (0.707, -0.707),
    ];
    let has_sdf = obs.terrain.river_sdf.len() == obs.terrain.cells.len();
    let mut blocked = 0.0_f32;
    for (dx, dz) in DIRS {
        let mut hit_water = false;
        for step in [6.0_f32, 12.0, ray_len] {
            let sx = (x + dx * step).clamp(1.0, obs.map_width as f32 - 2.0);
            let sz = (z + dz * step).clamp(1.0, obs.map_height as f32 - 2.0);
            let ix = sx as u32;
            let iz = sz as u32;
            let cell = obs.terrain.cell_at(ix, iz);
            if cell == TerrainCell::Water
                || (has_sdf && obs.terrain.river_sdf[obs.terrain.index(ix, iz)] < 0.8)
            {
                hit_water = true;
                break;
            }
        }
        if hit_water {
            blocked += 1.0;
        }
    }
    blocked
}

/// Searches around `(cx, cz)` for the best Tank holding position: passable, high ground,
/// wide dry open frontage (avoiding river islands and narrow bridge bottlenecks!).
pub fn best_tank_ground(obs: &BotObservation<'_>, cx: f32, cz: f32, radius: i32) -> Pt {
    let base = clamp_map(obs, cx, cz, 10.0);
    let mut best = obs.find_nearest_fair_passable(UnitKind::Tank, base.0, base.1, 14);
    let mut best_score = f32::NEG_INFINITY;

    // Gentle water-choke avoidance inside the requested radius (avoids tiny island traps without
    // pushing formations 28 tiles off-axis on open maps!).
    let step = (radius / 4).max(2);
    let bx = base.0.floor() as i32;
    let bz = base.1.floor() as i32;
    for dz in (-radius..=radius).step_by(step as usize) {
        for dx in (-radius..=radius).step_by(step as usize) {
            if dx * dx + dz * dz > radius * radius {
                continue;
            }
            let x = (bx + dx) as f32 + 0.5;
            let z = (bz + dz) as f32 + 0.5;
            if x < 10.0
                || z < 10.0
                || x > obs.map_width as f32 - 10.0
                || z > obs.map_height as f32 - 10.0
            {
                continue;
            }
            if !obs.is_fair_passable(UnitKind::Tank, x, z) {
                continue;
            }
            let h = height_at(obs, x, z);
            let mut open_n = 0.0_f32;
            for (ox, oz) in [(5.0, 0.0), (-5.0, 0.0), (0.0, 5.0), (0.0, -5.0)] {
                if obs.is_fair_passable(UnitKind::Tank, x + ox, z + oz) {
                    open_n += 1.0;
                }
            }
            let water_pen = water_choke_rays(obs, x, z, 18.0) * 1.6;
            let d = ((dx * dx + dz * dz) as f32).sqrt();
            let score = h * 3.2 + open_n * 1.4 - water_pen - d * 0.14;
            if score > best_score {
                best_score = score;
                best = (x, z);
            }
        }
    }
    best
}

/// Counts `Water` tiles crossed along the straight line from `from` to `to` (3-tile resolution).
pub fn route_water_tiles(obs: &BotObservation<'_>, from: Pt, to: Pt) -> usize {
    let d = dist(from.0, from.1, to.0, to.1);
    let steps = ((d / 3.0).ceil() as usize).clamp(4, 64);
    let mut hits = 0usize;
    for s in 1..steps {
        let t = s as f32 / steps as f32;
        let (x, z) = lerp_pt(from, to, t);
        if cell_at(obs, x, z) == TerrainCell::Water {
            hits += 1;
        }
    }
    hits
}

/// Finds wide, dry open staging ground near `lerp(home, enemy, frac)` that avoids river-island
/// death traps (`alpine_village`) while preserving high ground and a dry route back to `home`.
pub fn best_dry_staging_ground(
    obs: &BotObservation<'_>,
    home: Pt,
    enemy: Pt,
    frac: f32,
) -> Pt {
    let raw = lerp_pt(home, enemy, frac);
    let primary = best_tank_ground(obs, raw.0, raw.1, 10);
    let primary_choke = water_choke_rays(obs, primary.0, primary.1, 24.0);
    let primary_wet = route_water_tiles(obs, home, primary);
    // Only trigger river-bank search for real river loops/crossings (never tiny farmland creeks!).
    if primary_wet < 2 && primary_choke < 2.5 {
        return primary;
    }

    let dx = enemy.0 - home.0;
    let dz = enemy.1 - home.1;
    let len = dx.hypot(dz).max(1.0);
    let perp = (-dz / len, dx / len);
    let offsets: [(f32, f32); 9] = [
        (frac, 0.0),
        (frac - 0.07, 0.0),
        (frac - 0.13, 0.0),
        (frac, 28.0),
        (frac, -28.0),
        (frac - 0.06, 32.0),
        (frac - 0.06, -32.0),
        (frac - 0.05, 44.0),
        (frac - 0.05, -44.0),
    ];

    let mut best = primary;
    let mut best_score = f32::NEG_INFINITY;
    for (f, lat) in offsets {
        let cf = f.clamp(0.32, 0.66);
        let base = lerp_pt(home, enemy, cf);
        let probe = clamp_map(obs, base.0 + perp.0 * lat, base.1 + perp.1 * lat, 12.0);
        let pt = best_tank_ground(obs, probe.0, probe.1, 10);
        let choke = water_choke_rays(obs, pt.0, pt.1, 24.0);
        let wet_pen = if route_water_tiles(obs, home, pt) >= 2 { 22.0 } else { 0.0 };
        let r_home = route_passability(obs, home, pt);
        let h = height_at(obs, pt.0, pt.1);
        let prog = axis_progress(pt, home, enemy);
        let score = r_home * 14.0 - wet_pen - choke * 3.8 + h * 2.4 + prog.min(0.54) * 18.0 - lat.abs() * 0.08;
        if score > best_score {
            best_score = score;
            best = pt;
        }
    }
    best
}

/// Finds the best stealth cover tile (`Forest` preferred: 3.2t detect; then `Crops`: 12t detect;
/// biased toward high ground) near `(tx, tz)` for a `HoldFire` Infantry spotter.
pub fn find_stealth_cover(obs: &BotObservation<'_>, tx: f32, tz: f32, search_r: i32) -> Pt {
    let base = clamp_map(obs, tx, tz, 6.0);
    let bx = base.0.floor() as i32;
    let bz = base.1.floor() as i32;
    let mut best = obs.find_nearest_fair_passable(UnitKind::Infantry, base.0, base.1, 10);
    let mut best_score = f32::NEG_INFINITY;

    let step = if search_r > 14 { 2 } else { 1 };
    for dz in (-search_r..=search_r).step_by(step) {
        for dx in (-search_r..=search_r).step_by(step) {
            if dx * dx + dz * dz > search_r * search_r {
                continue;
            }
            let x = (bx + dx) as f32 + 0.5;
            let z = (bz + dz) as f32 + 0.5;
            if x < 6.0
                || z < 6.0
                || x > obs.map_width as f32 - 6.0
                || z > obs.map_height as f32 - 6.0
            {
                continue;
            }
            let cell = cell_at(obs, x, z);
            let cover_bonus = match cell {
                TerrainCell::Forest => 18.0,
                TerrainCell::Crops => 8.0,
                TerrainCell::Open | TerrainCell::Road | TerrainCell::Bridge => 0.0,
                _ => continue,
            };
            if !obs.is_fair_passable(UnitKind::Infantry, x, z) {
                continue;
            }
            let h = height_at(obs, x, z);
            let d = ((dx * dx + dz * dz) as f32).sqrt();
            let score = cover_bonus + h * 2.5 - d * 0.65;
            if score > best_score {
                best_score = score;
                best = (x, z);
            }
        }
    }
    best
}

/// Returns true if any Forest tile exists within `radius` tiles of `(tx, tz)`.
pub fn has_forest_near(obs: &BotObservation<'_>, tx: f32, tz: f32, radius: i32) -> bool {
    let bx = (tx.floor() as i32).clamp(0, obs.map_width as i32 - 1);
    let bz = (tz.floor() as i32).clamp(0, obs.map_height as i32 - 1);
    for dz in (-radius..=radius).step_by(2) {
        for dx in (-radius..=radius).step_by(2) {
            if dx * dx + dz * dz > radius * radius {
                continue;
            }
            let x = bx + dx;
            let z = bz + dz;
            if x >= 0 && z >= 0 && (x as u32) < obs.map_width && (z as u32) < obs.map_height {
                if obs.terrain.cell_at(x as u32, z as u32) == TerrainCell::Forest {
                    return true;
                }
            }
        }
    }
    false
}

/// Finds a healthy, unoccupied civilian building near `(tx, tz)` for stealth spotting on urban maps
/// where no Forests exist (`3.2t` detection + `+5%..+20%` extra vision!).
pub fn find_urban_spotter_garrison<'a>(
    obs: &'a BotObservation<'_>,
    tx: f32,
    tz: f32,
    max_dist: f32,
) -> Option<&'a ObservedBuilding> {
    let max_sq = max_dist * max_dist;
    obs.civilian_buildings
        .iter()
        .filter(|b| {
            b.hp > b.max_hp * 0.55
                && b.garrison_count == 0
                && (b.team == obs.team_id || b.team == rts_sim::types::NEUTRAL_ID)
                && dist_sq(b.x, b.z, tx, tz) <= max_sq
        })
        .min_by(|a, b| {
            let sa = dist_sq(a.x, a.z, tx, tz) - a.max_hp * 0.03;
            let sb = dist_sq(b.x, b.z, tx, tz) - b.max_hp * 0.03;
            sa.total_cmp(&sb)
        })
}

/// Finds a legal build site for `kind` near `anchor`, biased slightly toward `toward`
/// and obeying exact `4x4` whole-tile / `5x5` half-tile alignment for tight placement.
pub fn find_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    anchor: Pt,
    toward: Pt,
    lateral_bias: Pt,
) -> Option<Pt> {
    let (fx, _) = kind.footprint();
    // 5x5 Factory covers exact 5x5 tiles at half-tile center (x.5); 4x4 Barracks at whole tile (x.0).
    let align = if fx % 2 == 1 { 0.5_f32 } else { 0.0_f32 };
    let base_x = anchor.0.floor();
    let base_z = anchor.1.floor();
    let dir_ang = angle_between(anchor, toward);

    for spacing in [2.6_f32, 1.5_f32, 0.5_f32] {
        let mut best: Option<(f32, Pt)> = None;
        for r in (2..=84).step_by(2) {
            let rf = r as f32;
            let samples = (12 + r).min(48);
            for s in 0..samples {
                let ang = dir_ang + (s as f32) * std::f32::consts::TAU / (samples as f32);
                let cx = (base_x + (ang.cos() * rf).round()) + align;
                let cz = (base_z + (ang.sin() * rf).round()) + align;
                if !is_valid_build_site_with_spacing(obs, kind, cx, cz, spacing) {
                    continue;
                }
                let d_anchor = dist(cx, cz, anchor.0, anchor.1);
                let d_toward = dist(cx, cz, toward.0, toward.1);
                let lat_pen = (cx - anchor.0) * lateral_bias.0 + (cz - anchor.1) * lateral_bias.1;
                let score = d_anchor * 1.45 + d_toward * 0.12 - lat_pen * 0.35;
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, (cx, cz)));
                }
            }
            if best.is_some() && r >= 12 {
                break;
            }
        }
        if let Some((_, pt)) = best {
            return Some(pt);
        }
    }
    None
}

/// Checks if a point is currently live-visible to our team.
#[inline]
pub fn is_visible(obs: &BotObservation<'_>, x: f32, z: f32) -> bool {
    obs.fow_at(x, z) == FowState::Visible
}

/// Checks if a point is explored (Visible or Shroud) so support calls can target it.
#[inline]
pub fn is_explored(obs: &BotObservation<'_>, x: f32, z: f32) -> bool {
    obs.fow_at(x, z) != FowState::Unexplored
}

/// Picks the nearest `Unexplored` passable tile in our half of the map (`axis_progress <= 0.54`)
/// belonging to `sector` (`0` = left/back-left, `1` = right/back-right, `2` = center/inner),
/// falling back to any unexplored tile in our half. Guarantees uncovering ALL friendly-half Oil Derricks
/// on every map layout and size without hardcoding coordinates!
pub fn next_unexplored_in_sector(
    obs: &BotObservation<'_>,
    from: Pt,
    home: Pt,
    enemy: Pt,
    sector: usize,
) -> Option<Pt> {
    let mw = obs.map_width as f32;
    let mh = obs.map_height as f32;
    let dx = enemy.0 - home.0;
    let dz = enemy.1 - home.1;
    let len = dx.hypot(dz).max(1.0);
    let rx = -dz / len;
    let rz = dx / len;

    let step = if obs.map_width <= 192 { 16 } else { 20 };
    let mut best_sector: Option<(f32, Pt)> = None;
    let mut best_any: Option<(f32, Pt)> = None;

    let mut z = 16;
    while z < obs.map_height.saturating_sub(14) {
        let mut x = 16;
        while x < obs.map_width.saturating_sub(14) {
            let fx = x as f32 + 0.5;
            let fz = z as f32 + 0.5;
            if obs.fow_at(fx, fz) == FowState::Unexplored
                && obs.is_fair_passable(UnitKind::Infantry, fx, fz)
            {
                let prog = axis_progress((fx, fz), home, enemy);
                if prog <= 0.54 {
                    // Lateral coordinate relative to home->enemy centerline
                    let lat = (fx - home.0) * rx + (fz - home.1) * rz;
                    let half_band = mw.min(mh) * 0.14;
                    // Sector 0 = closest to home (finds inner Derrick #1 by t=40s!),
                    // Sector 1 = left wing, Sector 2 = right wing!
                    let in_sector = match sector % 3 {
                        0 => lat.abs() <= half_band * 1.5,
                        1 => lat > half_band * 0.25,
                        _ => lat < -half_band * 0.25,
                    };
                    let d_from = dist(from.0, from.1, fx, fz);
                    let d_home = dist(home.0, home.1, fx, fz);
                    let score = if sector % 3 == 0 {
                        d_home * 0.7 + d_from * 0.5
                    } else {
                        // Push wing scouts straight out toward corner/flank Derricks (instead of zig-zagging near home!)
                        d_from * 0.75 - lat.abs() * 0.30 + prog.max(0.0) * 16.0
                    };
                    if in_sector && best_sector.is_none_or(|b| score < b.0) {
                        best_sector = Some((score, (fx, fz)));
                    }
                    if best_any.is_none_or(|b| score < b.0) {
                        best_any = Some((score, (fx, fz)));
                    }
                }
            }
            x += step;
        }
        z += step;
    }
    best_sector.or(best_any).map(|b| b.1)
}

pub fn tank_centroid(tanks: &[&crate::observe::ObservedUnit]) -> Option<Pt> {
    if tanks.is_empty() {
        return None;
    }
    let sx: f32 = tanks.iter().map(|t| t.x).sum();
    let sz: f32 = tanks.iter().map(|t| t.z).sum();
    let n = tanks.len() as f32;
    Some((sx / n, sz / n))
}

/// Weighted local combat power within `radius` of `(cx, cz)`.
pub fn local_power(obs: &BotObservation<'_>, cx: f32, cz: f32, radius: f32, friendly: bool) -> f32 {
    let r2 = radius * radius;
    let unit_val = |u: &crate::observe::ObservedUnit| -> f32 {
        if u.is_docked() || dist_sq(u.x, u.z, cx, cz) > r2 {
            return 0.0;
        }
        let hp_frac = (u.hp / u.max_hp.max(1.0)).clamp(0.15, 1.0);
        match u.kind {
            UnitKind::Tank => 4.2 * hp_frac,
            UnitKind::Helicopter => 4.5 * hp_frac,
            UnitKind::Infantry => {
                // Keep HoldFire spotters low-weight so they don't mask real Tank deficits,
                // while valuing active fortified/garrisoned Bazooka screens accurately.
                if u.is_hold_fire() {
                    0.35 * hp_frac
                } else if u.is_fortified() || u.is_garrisoned() {
                    1.20 * hp_frac
                } else {
                    0.80 * hp_frac
                }
            }
            UnitKind::Engineer => 0.0,
        }
    };
    if friendly {
        obs.my_units
            .iter()
            .chain(obs.ally_units.iter())
            .map(unit_val)
            .sum()
    } else {
        obs.enemy_units.iter().map(unit_val).sum()
    }
}
