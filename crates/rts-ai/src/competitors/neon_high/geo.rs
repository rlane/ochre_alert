//! Spatial geometry, FoW exploration, scouting waypoints, cover spots, and ground targeting.

use rts_sim::types::{FowState, TerrainCell, UnitKind};

use crate::observe::{BotObservation, ObservedUnit};
use super::genes::Params;
use super::helpers::{civ_rad, clamp_pos, dist, dist_sq, has_complete, in_r, in_r_le, min_score};
use super::state::TacticalMemory;

impl TacticalMemory {
    pub fn staging_point(&self, obs: &BotObservation<'_>, params: &Params, staging_dist: f32) -> (f32, f32) {
        let own_anchor = obs.my_buildings.iter()
            .find(|b| b.kind == rts_sim::types::BuildingKind::Factory && b.is_complete())
            .map(|b| (b.x, b.z))
            .unwrap_or_else(|| self.home(obs));
        // In 2v2, anchor staging from the team centroid so both teammates hold the exact same forward line.
        let (hx, hz) = if self.is_2v2() {
            let ally_anchor = obs.ally_buildings.iter()
                .find(|b| b.kind == rts_sim::types::BuildingKind::Factory && b.is_complete())
                .or_else(|| obs.ally_buildings.iter().find(|b| b.kind.is_production()))
                .map(|b| (b.x, b.z));
            if let Some((ax, az)) = ally_anchor { ((own_anchor.0 + ax) * 0.5, (own_anchor.1 + az) * 0.5) } else { own_anchor }
        } else {
            own_anchor
        };
        let (cx, cz) = (obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5);
        let my_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
        let ally_tanks = obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
        let team_tanks = my_tanks + ally_tanks;
        let can_mid = has_complete(obs, rts_sim::types::BuildingKind::Factory)
            && !self.intel.own_under_attack
            && self.ally_defend_ping.is_none()
            && if self.is_2v2() { team_tanks >= 6 && my_tanks >= 3 } else { my_tanks >= 3 };
        let (dx, dz) = (cx - hx, cz - hz);
        let d = (dx * dx + dz * dz).sqrt().max(1.0);
        let (fx, fz) = (dx / d, dz / d);
        let lat = if self.is_2v2() { if self.is_lead_2v2_slot(obs) { 8.5 } else { -8.5 } } else { 0.0 };
        if can_mid {
            let regrouping = obs.tick < self.regroup_until_tick;
            let small_map = obs.map_width.min(obs.map_height) <= 210;
            let strong_pack = if self.is_2v2() { team_tanks >= 14 } else { my_tanks >= 7 };
            let early_pack = if self.is_2v2() { team_tanks < 10 } else { my_tanks < 5 };
            let mut base_frac = if early_pack {
                params.midfield_stage_frac.min(if small_map { 0.56 } else { 0.68 })
            } else if strong_pack {
                let t_creep = ((obs.tick.saturating_sub(7000) as f32) / 16000.0).clamp(0.0, 0.12);
                (params.midfield_stage_frac + 0.08 + t_creep).min(if small_map { 0.84 } else { 0.92 })
            } else {
                params.midfield_stage_frac.min(if small_map { 0.72 } else { 0.80 })
            };
            if obs.tick >= 26400 { base_frac = base_frac.max(0.92); }
            let mut frac = if regrouping { 0.44 } else { base_frac };
            let (mut mx, mut mz) = (hx + dx * frac, hz + dz * frac);
            let en_mid = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, mx, mz, 65.0)).count();
            if en_mid > team_tanks {
                frac = 0.40;
                mx = hx + dx * frac;
                mz = hz + dz * frac;
            } else if !regrouping && !early_pack {
                // Pull staging slightly toward a nearby midfield Derrick to defend it and cover captures.
                let (ox, oz) = self.mirrored_enemy_corner(obs);
                if let Some(d_mid) = min_score(
                    obs.oil_derricks.iter().filter(|d| in_r(d.x, d.z, mx, mz, 56.0) && dist(hx, hz, d.x, d.z) <= dist(ox, oz, d.x, d.z) + 14.0),
                    |d| dist_sq(d.x, d.z, mx, mz),
                ) {
                    mx = mx * 0.72 + d_mid.x * 0.28;
                    mz = mz * 0.72 + d_mid.z * 0.28;
                }
            }
            let (sx, sz) = clamp_pos(obs, mx - fz * lat, mz + fx * lat, 8.0);
            return obs.find_nearest_fair_passable(UnitKind::Tank, sx, sz, 10);
        }
        let (tx, tz) = self.remembered_enemy_buildings.first().copied().unwrap_or((cx, cz));
        let (tdx, tdz) = (tx - hx, tz - hz);
        let td = (tdx * tdx + tdz * tdz).sqrt().max(1.0);
        let (tfx, tfz) = (tdx / td, tdz / td);
        let (sx, sz) = clamp_pos(obs, hx + tfx * staging_dist - tfz * lat, hz + tfz * staging_dist + tfx * lat, 8.0);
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
        let (nf, nl) = ((map_min * 0.14).clamp(22.0, 52.0), (map_min * 0.24).clamp(32.0, 74.0));
        let (ef, el) = ((map_min * 0.22).clamp(30.0, 72.0), (map_min * 0.44).clamp(60.0, 134.0));
        let (fb, fl) = ((map_min * 0.08).clamp(14.0, 30.0), (map_min * 0.38).clamp(54.0, 118.0));
        // Sweep home-edge corners along the map boundary axis so back-corner Derricks are never missed by 2-3 tiles.
        let ew_spawn = (hx - cx).abs() >= (hz - cz).abs();
        let corner_pt = |sign: f32| {
            let span = (map_min * 0.42).clamp(58.0, 132.0) * sign;
            if ew_spawn {
                mk(if hx > cx { obs.map_width as f32 - 20.0 } else { 20.0 }, hz + span)
            } else {
                mk(hx + span, if hz > cz { obs.map_height as f32 - 20.0 } else { 20.0 })
            }
        };
        let cs = if ew_spawn { if perp_z * s1 >= 0.0 { 1.0 } else { -1.0 } } else if perp_x * s1 >= 0.0 { 1.0 } else { -1.0 };
        let near_flank = mk(hx + fwd_x * nf + perp_x * s1 * nl, hz + fwd_z * nf + perp_z * s1 * nl);
        let c_primary = corner_pt(cs);
        let c_other = corner_pt(-cs);
        let (c1, c2) = if dist(hx, hz, c_primary.0, c_primary.1) < 42.0 { (c_other, c_primary) } else { (c_primary, c_other) };
        [
            near_flank,
            c1,
            mk(hx + fwd_x * ef + perp_x * s1 * el, hz + fwd_z * ef + perp_z * s1 * el),
            wp1,
            c2,
            mk(cx - fwd_x * fb - perp_x * s1 * fl, cz - fwd_z * fb - perp_z * s1 * fl),
        ]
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

pub fn pick_ground_combat_target(obs: &BotObservation<'_>, mem: &TacticalMemory, params: &Params, prefer_buildings: bool, is_attacker: bool) -> (f32, f32) {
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
        if let Some(p) = mem.ally_defend_ping { return p; }
        let stg = mem.staging_point(obs, params, 15.0);
        if obs.tick >= mem.regroup_until_tick {
            let my_stg_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && !mem.is_attacker(u.id)).count();
            let team_stg_tanks = my_stg_tanks + obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && in_r(u.x, u.z, stg.0, stg.1, 65.0)).count();
            if let Some((dx, dz)) = mem.intel.enemy_capturing_derrick {
                let (ox, oz) = mem.mirrored_enemy_corner(obs);
                let (cx, cz) = (obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5);
                let mid_r = obs.map_width.min(obs.map_height) as f32 * 0.38;
                let reachable = (dist_sq(hx, hz, dx, dz) < dist_sq(ox, oz, dx, dz) && in_r(hx, hz, dx, dz, 95.0)) || in_r(cx, cz, dx, dz, mid_r);
                let en_t = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, dx, dz, 58.0)).count();
                let safe_contest = !prefer_buildings || (my_stg_tanks >= 3 && en_t <= team_stg_tanks);
                if reachable && safe_contest { return (dx, dz); }
            }
            // Punish enemy Tanks poking near our midfield staging pack only when equal or ahead (never charge outnumbered!).
            if my_stg_tanks >= 3 {
                if let Some(et) = min_score(obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && in_r(stg.0, stg.1, e.x, e.z, 66.0)), |e| dist_sq(stg.0, stg.1, e.x, e.z)) {
                    let en_t = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, et.x, et.z, 54.0)).count();
                    if en_t <= team_stg_tanks { return (et.x, et.z); }
                }
            }
            // Push into unseen Tank shell noise when we have a full pack >= enemy estimate; only very small early packs (<5 / <8) step back!
            if let Some((sx, sz, t_seen)) = mem.recent_tank_shell_pos {
                let min_charge = if mem.is_2v2() { 12 } else { 7 };
                let step_back_cap = if mem.is_2v2() { 8 } else { 5 };
                if obs.tick.saturating_sub(t_seen) <= 60 && in_r(stg.0, stg.1, sx, sz, 66.0) {
                    let en_t = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, sx, sz, 52.0)).count();
                    if team_stg_tanks >= min_charge && en_t <= team_stg_tanks && team_stg_tanks >= mem.enemy_tank_pack_est {
                        return (sx, sz);
                    } else if prefer_buildings && my_stg_tanks >= 1 && team_stg_tanks < step_back_cap {
                        let (bx, bz) = super::helpers::step_along(obs, stg.0, stg.1, hx - sx, hz - sz, 1.0, 16.0, 8.0);
                        return obs.find_nearest_fair_passable(UnitKind::Tank, bx, bz, 8);
                    }
                }
            }
        }
        return stg;
    }

    if prefer_buildings {
        // Fight visible enemy Tanks first; in 2v2 compute vanguard over team Tanks so both teammates lock the same pack.
        let mut atk_tanks: Vec<ObservedUnit> = obs.my_units.iter().copied()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && mem.is_attacker(u.id)).collect();
        if mem.is_2v2() {
            atk_tanks.extend(obs.ally_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()));
        }
        let (ox, oz) = mem.mirrored_enemy_corner(obs);
        let (ax, az) = vanguard_tank_centroid(&atk_tanks, ox, oz).unwrap_or((hx, hz));
        if let Some(et) = min_score(obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank), |e| dist(ax, az, e.x, e.z) + (e.hp / e.max_hp.max(1.0)) * 18.0) {
            return (et.x, et.z);
        }
        if let Some((sx, sz, _)) = mem.recent_tank_shell_pos {
            if in_r(ax, az, sx, sz, 95.0) { return (sx, sz); }
        }
        if let Some((px, pz)) = mem.ally_attack_ping {
            if let Some(eb) = min_score(obs.enemy_buildings.iter().filter(|b| b.kind.is_production() && in_r(b.x, b.z, px, pz, 52.0)), |b| dist_sq(b.x, b.z, px, pz)) {
                return (eb.x, eb.z);
            }
            if let Some(eu) = min_score(obs.enemy_units.iter().filter(|e| !e.kind.is_air() && in_r(e.x, e.z, px, pz, 52.0)), |e| dist_sq(e.x, e.z, px, pz)) {
                return (eu.x, eu.z);
            }
        }
        if let Some(eb) = min_score(obs.enemy_buildings.iter().filter(|b| b.kind.is_production()), |b| dist_sq(b.x, b.z, ax, az)) {
            return (eb.x, eb.z);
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

/// Find the nearest stealth cover tile (`Forest` preferred over `Crops`) within `max_r` of `(x, z)`.
pub fn find_stealth_cover_near(obs: &BotObservation<'_>, x: f32, z: f32, max_r: i32) -> Option<(f32, f32)> {
    let (w, h, cx, cz) = (obs.map_width as i32, obs.map_height as i32, x.floor() as i32, z.floor() as i32);
    let mut best: Option<(f32, f32, f32)> = None;
    for dz in (-max_r..=max_r).step_by(2) {
        let iz = cz + dz;
        if iz < 5 || iz >= h - 5 { continue; }
        for dx in (-max_r..=max_r).step_by(2) {
            let ix = cx + dx;
            if ix < 5 || ix >= w - 5 || dx * dx + dz * dz > max_r * max_r { continue; }
            let pen = match obs.terrain.cell_at(ix as u32, iz as u32) {
                TerrainCell::Forest => 0.0,
                TerrainCell::Crops => 6.0,
                _ => continue,
            };
            let sc = ((dx * dx + dz * dz) as f32).sqrt() + pen;
            if best.is_none_or(|b| sc < b.0) { best = Some((sc, ix as f32 + 0.5, iz as f32 + 0.5)); }
        }
    }
    best.map(|(_, fx, fz)| (fx, fz))
}

pub fn vanguard_tank_centroid(tanks: &[ObservedUnit], ox: f32, oz: f32) -> Option<(f32, f32)> {
    let lead = min_score(tanks.iter(), |t| dist_sq(t.x, t.z, ox, oz))?;
    let (mut sx, mut sz, mut n) = (0.0_f32, 0.0_f32, 0usize);
    for t in tanks { if in_r_le(t.x, t.z, lead.x, lead.z, 55.0) { sx += t.x; sz += t.z; n += 1; } }
    Some(if n > 0 { (sx / n as f32, sz / n as f32) } else { (lead.x, lead.z) })
}
