//! Spatial geometry, FoW exploration, scouting waypoints, cover spots, and ground targeting.

use rts_sim::types::{FowState, TerrainCell, UnitKind};

use crate::observe::{BotObservation, ObservedUnit};
use super::helpers::{civ_rad, clamp_pos, dist, dist_sq, in_r, in_r_le, min_score, team_units};
use super::state::TacticalMemory;

impl TacticalMemory {
    pub fn staging_point(&self, obs: &BotObservation<'_>, staging_dist: f32) -> (f32, f32) {
        let (hx, hz) = obs.my_buildings.iter()
            .find(|b| b.kind == rts_sim::types::BuildingKind::Factory && b.is_complete())
            .map(|b| (b.x, b.z))
            .unwrap_or_else(|| self.home(obs));
        let (tx, tz) = self.remembered_enemy_buildings.first().copied().unwrap_or((obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5));
        let (dx, dz) = (tx - hx, tz - hz);
        let d = (dx * dx + dz * dz).sqrt().max(1.0);
        let (fx, fz) = (dx / d, dz / d);
        let lat = if self.is_2v2() { if self.is_lead_2v2_slot(obs) { 8.5 } else { -8.5 } } else { 0.0 };
        let (sx, sz) = clamp_pos(obs, hx + fx * staging_dist - fz * lat, hz + fz * staging_dist + fx * lat, 8.0);
        obs.find_nearest_fair_passable(UnitKind::Tank, sx, sz, 10)
    }

    pub fn natural_scout_waypoints(&self, obs: &BotObservation<'_>, flip_flank: bool) -> [(f32, f32); 6] {
        let ((hx, hz), (ox, oz)) = (self.home(obs), self.mirrored_enemy_corner(obs));
        let (cx, cz) = (obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5);
        let map_min = obs.map_width.min(obs.map_height) as f32;
        let max_hill_r2 = (map_min * 0.44).max(80.0).powi(2);

        let mut best_hill: Option<(f32, f32, f32)> = None;
        for iz in (12..obs.map_height as i32 - 12).step_by(4) {
            for ix in (12..obs.map_width as i32 - 12).step_by(4) {
                let (fx, fz) = (ix as f32 + 0.5, iz as f32 + 0.5);
                let dh2 = dist_sq(hx, hz, fx, fz);
                if dh2 < 30.0 * 30.0 || dh2 > max_hill_r2 || dh2 > dist_sq(ox, oz, fx, fz) * 0.90
                    || !obs.terrain.is_terrain_passable(UnitKind::Engineer, fx, fz)
                {
                    continue;
                }
                let score = obs.terrain.sample_height(fx, fz) * 14.0 - dh2.sqrt() * 0.06;
                if best_hill.is_none_or(|b| score > b.0) { best_hill = Some((score, fx, fz)); }
            }
        }
        let wp1 = best_hill.map(|(_, x, z)| (x, z)).unwrap_or_else(|| {
            let (rx, rz) = clamp_pos(obs, hx * 0.55 + cx * 0.45, hz * 0.55 + cz * 0.45, 12.0);
            obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 8)
        });

        let (to_cx, to_cz) = (cx - hx, cz - hz);
        let to_len = (to_cx * to_cx + to_cz * to_cz).sqrt().max(1.0);
        let ((fwd_x, fwd_z), (perp_x, perp_z)) = ((to_cx / to_len, to_cz / to_len), (-to_cz / to_len, to_cx / to_len));
        let base_s1 = if (wp1.0 - cx) * perp_x + (wp1.1 - cz) * perp_z >= 0.0 { -1.0 } else { 1.0 };
        let mut s1 = if self.is_2v2() && !self.is_lead_2v2_slot(obs) { -base_s1 } else { base_s1 };
        if flip_flank { s1 = -s1; }

        let mk = |bx: f32, bz: f32| {
            let (rx, rz) = clamp_pos(obs, bx, bz, 14.0);
            obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 10)
        };
        let (nf, nl) = ((map_min * 0.22).clamp(30.0, 76.0), (map_min * 0.20).clamp(28.0, 64.0));
        let (bf, bl) = ((map_min * 0.08).clamp(12.0, 26.0), (map_min * 0.36).clamp(50.0, 114.0));
        let (ef, el) = ((map_min * 0.14).clamp(20.0, 50.0), (map_min * 0.46).clamp(64.0, 136.0));
        let (fb, fl) = ((map_min * 0.08).clamp(14.0, 30.0), (map_min * 0.38).clamp(54.0, 118.0));
        [
            mk(hx + fwd_x * nf + perp_x * s1 * nl, hz + fwd_z * nf + perp_z * s1 * nl),
            mk(hx + fwd_x * ef + perp_x * s1 * el, hz + fwd_z * ef + perp_z * s1 * el),
            mk(hx - fwd_x * bf + perp_x * s1 * bl, hz - fwd_z * bf + perp_z * s1 * bl),
            wp1,
            mk(hx - fwd_x * bf - perp_x * s1 * bl, hz - fwd_z * bf - perp_z * s1 * bl),
            mk(cx - fwd_x * fb - perp_x * s1 * fl, cz - fwd_z * fb - perp_z * s1 * fl),
        ]
    }

    pub fn perimeter_watch_point(&self, obs: &BotObservation<'_>, lateral_offset: f32) -> (f32, f32) {
        let ((hx, hz), (ox, oz)) = (self.home(obs), self.mirrored_enemy_corner(obs));
        let (dx, dz) = (ox - hx, oz - hz);
        let len = (dx * dx + dz * dz).sqrt().max(1.0);
        let ((fx, fz), d) = ((dx / len, dz / len), (len - 29.0).max(20.0));
        let (rx, rz) = clamp_pos(obs, hx + fx * d - fz * lateral_offset, hz + fz * d + fx * lateral_offset, 12.0);
        let (bx, bz, w, h) = (rx.floor() as i32, rz.floor() as i32, obs.map_width as i32, obs.map_height as i32);

        let mut best: Option<(f32, f32, f32)> = None;
        for iz in (bz - 10).max(6)..=(bz + 10).min(h - 6) {
            for ix in (bx - 10).max(6)..=(bx + 10).min(w - 6) {
                let pen = match obs.terrain.cell_at(ix as u32, iz as u32) {
                    TerrainCell::Forest => 0.0,
                    TerrainCell::Crops => 6.0,
                    _ => continue,
                };
                let (cx, cz) = (ix as f32 + 0.5, iz as f32 + 0.5);
                let d_opp = dist(cx, cz, ox, oz);
                if !(22.0..=38.0).contains(&d_opp) { continue; }
                let score = dist(cx, cz, rx, rz) + (d_opp - 29.0).abs() * 0.45 + pen;
                if best.is_none_or(|b| score < b.0) { best = Some((score, cx, cz)); }
            }
        }
        best.map(|(_, x, z)| (x, z)).unwrap_or_else(|| obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 10))
    }

    pub fn mirrored_enemy_corner(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        let (hx, hz) = self.home(obs);
        let (ox, oz) = clamp_pos(obs, obs.map_width as f32 - hx, obs.map_height as f32 - hz, 16.0);
        obs.find_nearest_fair_passable(UnitKind::Infantry, ox, oz, 12)
    }
}

pub(super) fn find_home_forest_spots(obs: &BotObservation<'_>, hx: f32, hz: f32) -> Vec<(f32, f32)> {
    let (to_cx, to_cz) = (obs.map_width as f32 * 0.5 - hx, obs.map_height as f32 * 0.5 - hz);
    let to_len = (to_cx * to_cx + to_cz * to_cz).sqrt().max(1.0);
    let (dir_x, dir_z) = (to_cx / to_len, to_cz / to_len);
    let (w, h, bx, bz) = (obs.map_width as i32, obs.map_height as i32, hx.floor() as i32, hz.floor() as i32);

    let mut cands: Vec<(f32, f32, f32)> = Vec::new();
    for dz in (-28..=28).step_by(2) {
        let iz = bz + dz;
        if iz < 6 || iz >= h - 6 { continue; }
        for dx in (-28..=28).step_by(2) {
            let (ix, d2) = (bx + dx, (dx * dx + dz * dz) as f32);
            if ix < 6 || ix >= w - 6 || !(11.0 * 11.0..=28.0 * 28.0).contains(&d2) { continue; }
            let pen = match obs.terrain.cell_at(ix as u32, iz as u32) {
                TerrainCell::Forest => 0.0,
                TerrainCell::Crops => 8.0,
                _ => continue,
            };
            let (fx, fz, d) = (ix as f32 + 0.5, iz as f32 + 0.5, d2.sqrt());
            let dot = ((fx - hx) * dir_x + (fz - hz) * dir_z) / d;
            if dot >= 0.10 { cands.push(((d - 18.0).abs() - dot * 10.0 + pen, fx, fz)); }
        }
    }
    cands.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut chosen: Vec<(f32, f32)> = Vec::new();
    for (_, x, z) in cands {
        if chosen.iter().all(|&(cx0, cz0)| !in_r(x, z, cx0, cz0, 3.4)) {
            chosen.push((x, z));
            if chosen.len() >= 4 { break; }
        }
    }
    chosen
}

pub fn pick_exploration_target(
    obs: &BotObservation<'_>,
    home_x: f32,
    home_z: f32,
    remembered_enemy_sites: &[(f32, f32)],
    scout_phase: u32,
    for_air: bool,
) -> (f32, f32) {
    if !remembered_enemy_sites.is_empty() {
        return remembered_enemy_sites[(scout_phase as usize) % remembered_enemy_sites.len()];
    }
    let (w, h) = (obs.map_width as f32, obs.map_height as f32);
    let (opp_x, opp_z) = clamp_pos(obs, w - home_x, h - home_z, 18.0);
    let opp_fow = obs.fow_at(opp_x, opp_z);
    if opp_fow == FowState::Unexplored || (scout_phase % 3 == 0 && opp_fow != FowState::Visible) {
        return if for_air { (opp_x, opp_z) } else { obs.find_nearest_fair_passable(UnitKind::Tank, opp_x, opp_z, 12) };
    }

    let (mut best_u, mut best_s): (Option<(f32, f32, f32)>, Option<(f32, f32, f32)>) = (None, None);
    for gz in 0..6usize {
        for gx in 0..6usize {
            let (cx, cz) = (((gx as f32 + 0.5) / 6.0) * (w - 28.0) + 14.0, ((gz as f32 + 0.5) / 6.0) * (h - 28.0) + 14.0);
            if !for_air && !obs.terrain.is_terrain_passable(UnitKind::Tank, cx, cz) { continue; }
            let hash = ((gx * 7 + gz * 13 + (obs.player_id as usize) * 5 + (scout_phase as usize) * 3) % 11) as f32;
            let score = ((cx - home_x).powi(2) + (cz - home_z).powi(2)).sqrt() + hash * 1.4;
            match obs.fow_at(cx, cz) {
                FowState::Unexplored if best_u.is_none_or(|b| score > b.0) => best_u = Some((score, cx, cz)),
                FowState::Shroud if best_s.is_none_or(|b| score > b.0) => best_s = Some((score, cx, cz)),
                _ => {}
            }
        }
    }
    best_u.or(best_s).map(|(_, x, z)| (x, z)).unwrap_or_else(|| clamp_pos(obs, w - home_x, h - home_z, 16.0))
}

pub fn pick_ground_combat_target(obs: &BotObservation<'_>, mem: &TacticalMemory, prefer_buildings: bool, is_attacker: bool) -> (f32, f32) {
    let (hx, hz) = mem.home(obs);

    if let Some(t) = min_score(
        obs.enemy_units.iter().filter(|e| {
            if prefer_buildings && e.kind.is_air() { return false; }
            let r = if e.kind == UnitKind::Tank { 58.0 } else { 52.0 };
            obs.my_buildings.iter().any(|b| in_r(e.x, e.z, b.x, b.z, r))
                || obs.ally_buildings.iter().any(|b| b.kind.is_production() && in_r(e.x, e.z, b.x, b.z, 52.0))
        }),
        |e| dist_sq(e.x, e.z, hx, hz),
    ) {
        return (t.x, t.z);
    }

    if let Some(b) = obs.my_buildings.iter().find(|b| mem.bldg_under_fire_until.get(&b.id).is_some_and(|&u| obs.tick < u)) {
        return (b.x, b.z);
    }

    if !is_attacker {
        if obs.tick >= mem.regroup_until_tick {
            if let Some(p) = mem.ally_defend_ping { return p; }
            if let Some((dx, dz)) = mem.intel.enemy_capturing_derrick {
                let (ox, oz) = mem.mirrored_enemy_corner(obs);
                let our_half = dist_sq(hx, hz, dx, dz) < dist_sq(ox, oz, dx, dz) && in_r(hx, hz, dx, dz, 85.0);
                let safe_contest = !prefer_buildings || (
                    obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && !mem.is_attacker(u.id)).count() >= 3
                    && obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, dx, dz, 58.0)).count() <= 1
                );
                if our_half && safe_contest { return (dx, dz); }
            }
        }
        return mem.staging_point(obs, 15.0);
    }

    let tank_siege = |bx: f32, bz: f32| {
        let spotted = team_units(obs).any(|u| {
            (u.kind == UnitKind::Infantry && in_r(u.x, u.z, bx, bz, 26.0)) || (u.kind == UnitKind::Helicopter && in_r(u.x, u.z, bx, bz, 38.0))
        });
        siege_arc_point(obs, bx, bz, hx, hz, if spotted { 42.0 } else { 29.5 }, false)
    };

    if prefer_buildings {
        if let Some((px, pz)) = mem.ally_attack_ping {
            if let Some(eb) = min_score(obs.enemy_buildings.iter().filter(|b| b.kind.is_production() && in_r(b.x, b.z, px, pz, 52.0)), |b| dist_sq(b.x, b.z, px, pz)) {
                return tank_siege(eb.x, eb.z);
            }
            if let Some(eu) = min_score(obs.enemy_units.iter().filter(|e| !e.kind.is_air() && in_r(e.x, e.z, px, pz, 52.0)), |e| dist_sq(e.x, e.z, px, pz)) {
                return (eu.x, eu.z);
            }
        }
        if let Some(eb) = min_score(obs.enemy_buildings.iter().filter(|b| b.kind.is_production()), |b| dist_sq(b.x, b.z, hx, hz)) {
            return tank_siege(eb.x, eb.z);
        }
    }

    if let Some(e) = min_score(obs.enemy_units.iter().filter(|e| !prefer_buildings || !e.kind.is_air()), |e| {
        let d = dist(e.x, e.z, hx, hz);
        if prefer_buildings {
            d + match e.kind { UnitKind::Tank => -28.0, UnitKind::Infantry => 0.0, UnitKind::Engineer => 45.0, UnitKind::Helicopter => 999.0 }
        } else { d }
    }) {
        if let Some(eb) = obs.enemy_buildings.iter().find(|b| b.kind.is_production() && in_r(e.x, e.z, b.x, b.z, 12.0)) {
            return siege_arc_point(obs, eb.x, eb.z, hx, hz, if prefer_buildings { 34.0 } else { 22.0 }, !prefer_buildings);
        }
        if prefer_buildings && e.is_garrisoned() {
            if let Some(c) = obs.civilian_buildings.iter().find(|c| c.team != obs.team_id && in_r(e.x, e.z, c.x, c.z, civ_rad(c) + 3.5)) {
                return siege_arc_point(obs, c.x, c.z, hx, hz, 34.0, false);
            }
        }
        return (e.x, e.z);
    }

    if let Some(eb) = min_score(obs.enemy_buildings.iter().filter(|b| b.kind.is_production()), |b| dist_sq(b.x, b.z, hx, hz)) {
        return siege_arc_point(obs, eb.x, eb.z, hx, hz, 23.0, true);
    }
    if let Some(&r) = mem.remembered_enemy_buildings.first() { return r; }
    if let Some((sx, sz, _)) = mem.committed_sector { return (sx, sz); }
    pick_exploration_target(obs, hx, hz, &mem.remembered_enemy_buildings, mem.scout_phase, false)
}

pub fn siege_arc_point(obs: &BotObservation<'_>, bx: f32, bz: f32, hx: f32, hz: f32, standoff: f32, flank_wings: bool) -> (f32, f32) {
    let base_ang = (hz - bz).atan2(hx - bx);
    let offset = if flank_wings {
        (if obs.player_id % 2 == 0 { 1.0 } else { -1.0 }) * (1.15 + ((obs.player_id as usize / 2) % 4) as f32 * 0.24)
    } else {
        (((obs.player_id as usize) % 7) as f32 - 3.0) * 0.34
    };
    let min_d2 = (standoff * 0.72).powi(2);
    for ang in [base_ang + offset, base_ang - offset, base_ang] {
        let (rx, rz) = clamp_pos(obs, bx + ang.cos() * standoff, bz + ang.sin() * standoff, 6.0);
        if dist_sq(rx, rz, bx, bz) >= min_d2 { return obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 8); }
    }
    let (rx, rz) = clamp_pos(obs, bx + base_ang.cos() * standoff, bz + base_ang.sin() * standoff, 6.0);
    obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 8)
}

pub fn unit_group_centroid(units: &[ObservedUnit], ids: &[u32], fx: f32, fz: f32) -> (f32, f32) {
    let (mut sx, mut sz, mut n) = (0.0_f32, 0.0_f32, 0usize);
    for u in units { if ids.contains(&u.id) { sx += u.x; sz += u.z; n += 1; } }
    if n > 0 { (sx / n as f32, sz / n as f32) } else { (fx, fz) }
}

pub fn vanguard_tank_centroid(tanks: &[ObservedUnit], ox: f32, oz: f32) -> Option<(f32, f32)> {
    let lead = min_score(tanks.iter(), |t| dist_sq(t.x, t.z, ox, oz))?;
    let (mut sx, mut sz, mut n) = (0.0_f32, 0.0_f32, 0usize);
    for t in tanks { if in_r_le(t.x, t.z, lead.x, lead.z, 55.0) { sx += t.x; sz += t.z; n += 1; } }
    Some(if n > 0 { (sx / n as f32, sz / n as f32) } else { (lead.x, lead.z) })
}
