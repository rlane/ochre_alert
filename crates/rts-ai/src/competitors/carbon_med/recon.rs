//! Shared FoW geometry helpers, terrain cover/frontier search, and combat objective targeting.

use rts_sim::types::{BuildingKind, FowState, MapPingKind, TerrainCell, UnitKind, NEUTRAL_ID};
use rts_sim::vars::{defaults, DefaultStats};
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::memory::TacticalMemory;
use super::orders::RememberedBuilding;
use super::placement::team_role_info;
use super::plans::Playbook;

#[inline] pub fn dist_sq(ax: f32, az: f32, bx: f32, bz: f32) -> f32 { let (dx, dz) = (ax - bx, az - bz); dx * dx + dz * dz }
#[inline] pub fn has_complete_t2(obs: &BotObservation<'_>) -> bool { obs.my_buildings.iter().any(|b| matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad) && b.is_complete()) }
#[inline] pub fn has_teammate(obs: &BotObservation<'_>) -> bool { !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty() }
#[inline] pub fn clamp_map(obs: &BotObservation<'_>, x: f32, z: f32, m: f32) -> (f32, f32) { (x.clamp(m, obs.map_width as f32 - m), z.clamp(m, obs.map_height as f32 - m)) }
#[inline] pub fn opp_base(obs: &BotObservation<'_>, hx: f32, hz: f32) -> (f32, f32) { clamp_map(obs, obs.map_width as f32 - hx, obs.map_height as f32 - hz, 16.0) }
#[inline] pub fn civ_extra_r(c: &ObservedBuilding) -> f32 { ((c.footprint_x.max(c.footprint_z) as f32) - 3.0).max(0.0) * 0.5 }
#[inline] pub fn cannon_range_at(obs: &BotObservation<'_>, x: f32, z: f32) -> f32 {
    let v = defaults();
    v.weapons.tank_cannon.range * (1.0 + (obs.terrain.sample_height(x, z) - 1.0).max(0.0) * v.fog.high_ground_range)
}

#[inline] #[allow(clippy::too_many_arguments)]
pub fn step_clamped(obs: &BotObservation<'_>, ox: f32, oz: f32, dx: f32, dz: f32, min_d: f32, dist: f32, margin: f32) -> (f32, f32) {
    let d = (dx * dx + dz * dz).sqrt().max(min_d);
    clamp_map(obs, ox + (dx / d) * dist, oz + (dz / d) * dist, margin)
}
#[inline]
pub fn point_to_segment_dist_sq(px: f32, pz: f32, ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    let (vx, vz) = (bx - ax, bz - az);
    let len2 = vx * vx + vz * vz;
    if len2 <= 1e-4 { return dist_sq(px, pz, ax, az); }
    let t = (((px - ax) * vx + (pz - az) * vz) / len2).clamp(0.0, 1.0);
    dist_sq(px, pz, ax + t * vx, az + t * vz)
}
pub fn unit_group_centroid(units: &[ObservedUnit], ids: &[u32], fx: f32, fz: f32) -> (f32, f32) {
    let (mut sx, mut sz, mut cnt) = (0.0_f32, 0.0_f32, 0usize);
    for u in units { if ids.contains(&u.id) { sx += u.x; sz += u.z; cnt += 1; } }
    if cnt > 0 { (sx / cnt as f32, sz / cnt as f32) } else { (fx, fz) }
}
pub fn vanguard_tank_centroid(units: &[ObservedUnit], ids: &[u32], obj_x: f32, obj_z: f32, fx: f32, fz: f32) -> (f32, f32) {
    let Some(lead) = units.iter().filter(|u| ids.contains(&u.id)).min_by(|a, b| dist_sq(a.x, a.z, obj_x, obj_z).total_cmp(&dist_sq(b.x, b.z, obj_x, obj_z))) else { return (fx, fz); };
    let (mut sx, mut sz, mut cnt) = (0.0_f32, 0.0_f32, 0usize);
    for u in units { if ids.contains(&u.id) && dist_sq(u.x, u.z, lead.x, lead.z) <= 34.0 * 34.0 { sx += u.x; sz += u.z; cnt += 1; } }
    if cnt > 0 { (sx / cnt as f32, sz / cnt as f32) } else { (lead.x, lead.z) }
}

pub fn pick_exploration_target(obs: &BotObservation<'_>, home_x: f32, home_z: f32, remembered: &[RememberedBuilding], scout_phase: u32, for_air: bool) -> (f32, f32) {
    if let Some(ping) = obs.team_pings.iter().filter(|p| p.player_id != obs.player_id && p.kind == MapPingKind::Attack && p.age_ticks <= 240).min_by_key(|p| p.age_ticks) {
        return if for_air { (ping.x, ping.z) } else { obs.find_nearest_fair_passable(UnitKind::Tank, ping.x, ping.z, 10) };
    }
    if let Some(best) = remembered.iter().min_by(|a, b| {
        let kw = |k: BuildingKind| match k { BuildingKind::Helipad => 0.0, BuildingKind::Factory => 4.0, BuildingKind::Barracks => 12.0, _ => 25.0 };
        let sc = |r: &RememberedBuilding| ((r.x - home_x).powi(2) + (r.z - home_z).powi(2)).sqrt() * 0.45 + r.last_hp_ratio * 28.0 + kw(r.kind);
        sc(a).total_cmp(&sc(b))
    }) { return (best.x, best.z); }

    let (w, h) = (obs.map_width as f32, obs.map_height as f32);
    let (ahx, ahz, salt) = if !for_air && !obs.ally_buildings.is_empty() {
        ((home_x + obs.ally_buildings[0].x) * 0.5, (home_z + obs.ally_buildings[0].z) * 0.5, obs.team_id as usize)
    } else { (home_x, home_z, if for_air { obs.player_id as usize } else { obs.team_id as usize }) };
    let (opp_x, opp_z) = opp_base(obs, ahx, ahz);
    let (fair_ox, fair_oz) = if for_air { (opp_x, opp_z) } else { obs.find_nearest_fair_passable(UnitKind::Tank, opp_x, opp_z, 12) };
    if obs.fow_at(fair_ox, fair_oz) == FowState::Unexplored { return (fair_ox, fair_oz); }
    for &ring_r in &[22.0_f32, 42.0] {
        for k in 0..8usize {
            let ang = (((k + (scout_phase as usize) + salt) % 8) as f32) * (std::f32::consts::TAU / 8.0);
            let (rx, rz) = clamp_map(obs, opp_x + ang.cos() * ring_r, opp_z + ang.sin() * ring_r, 12.0);
            let (fx, fz) = if for_air { (rx, rz) } else { obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 10) };
            if obs.fow_at(fx, fz) == FowState::Unexplored { return (fx, fz); }
        }
    }
    let mut best_cand: Option<(f32, f32, f32)> = None;
    for gz in 0..7usize {
        for gx in 0..7usize {
            let (rx, rz) = (((gx as f32 + 0.5) / 7.0) * (w - 24.0) + 12.0, ((gz as f32 + 0.5) / 7.0) * (h - 24.0) + 12.0);
            let (cx, cz) = if for_air || obs.terrain.is_terrain_passable(UnitKind::Tank, rx, rz) { (rx, rz) } else {
                let (nx, nz) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 8);
                if !obs.terrain.is_terrain_passable(UnitKind::Tank, nx, nz) { continue; }
                (nx, nz)
            };
            let fow = obs.fow_at(cx, cz);
            if fow == FowState::Visible { continue; }
            let score = dist_sq(cx, cz, home_x, home_z).sqrt() * 0.45 - dist_sq(cx, cz, opp_x, opp_z).sqrt() * 1.25 + if fow == FowState::Unexplored { 46.0 } else { 0.0 } + (((gx * 7 + gz * 13 + salt * 5 + (scout_phase as usize) * 3) % 11) as f32) * 1.8;
            if best_cand.is_none_or(|b| score > b.0) { best_cand = Some((score, cx, cz)); }
        }
    }
    best_cand.map(|(_, x, z)| (x, z)).unwrap_or((fair_ox, fair_oz))
}

pub fn pick_own_half_fow_frontier(obs: &BotObservation<'_>, (hx, hz): (f32, f32), (sx, sz): (f32, f32), flank_pref: i8) -> Option<(f32, f32)> {
    let ((w, h), (ox, oz), pre_t2) = ((obs.map_width as f32, obs.map_height as f32), opp_base(obs, hx, hz), !has_complete_t2(obs));
    let ho_d = dist_sq(hx, hz, ox, oz).sqrt().max(1.0);
    let (ux, uz) = ((ox - hx) / ho_d, (oz - hz) / ho_d);
    let (min_r2, mut best) = ((if pre_t2 { 22.0_f32 } else { 26.0 }).powi(2), None::<(f32, f32, f32)>);
    for gz in 0..18usize {
        let z = (((gz as f32 + 0.5) / 18.0) * (h - 16.0) + 8.0).clamp(8.0, h - 8.0);
        for gx in 0..18usize {
            let x = (((gx as f32 + 0.5) / 18.0) * (w - 16.0) + 8.0).clamp(8.0, w - 8.0);
            let (dh2, do2) = (dist_sq(x, z, hx, hz), dist_sq(x, z, ox, oz));
            let lat = (x - hx) * uz - (z - hz) * ux;
            let side_mult = if obs.tick < 1650 { 1.04 } else { 1.18 };
            if !(dh2 >= min_r2 && dh2 <= do2 * side_mult && obs.fow_at(x, z) == FowState::Unexplored)
                || (flank_pref > 0 && lat < -4.0) || (flank_pref < 0 && lat > 4.0)
            { continue; }
            let (fx, fz) = if obs.terrain.is_terrain_passable(UnitKind::Infantry, x, z) { (x, z) } else { obs.find_nearest_fair_passable(UnitKind::Infantry, x, z, 6) };
            if obs.fow_at(fx, fz) == FowState::Unexplored && obs.terrain.is_terrain_passable(UnitKind::Infantry, fx, fz) {
                let dh = dist_sq(fx, fz, hx, hz).sqrt();
                let do_d = dist_sq(fx, fz, ox, oz).sqrt().max(1.0);
                let f_lat = ((fx - hx) * (oz - hz) - (fz - hz) * (ox - hx)) / ho_d;
                let f_proj = ((fx - hx) * ux + (fz - hz) * uz).clamp(-20.0, 92.0);
                let flank_term = if flank_pref != 0 { f_lat.abs().min(96.0) * 0.24 } else { -f_lat.abs() * 0.10 };
                let sc = if obs.tick < 1650 {
                    f_proj * 0.14 + flank_term - (dh - 58.0).abs() * 0.22 - dist_sq(fx, fz, sx, sz).sqrt() * 0.34
                } else if pre_t2 || obs.tick < 5600 {
                    (do_d - dh).clamp(-24.0, 90.0) * 0.08 + flank_term - dist_sq(fx, fz, sx, sz).sqrt() * 0.34
                } else {
                    obs.terrain.sample_height(fx, fz) * 5.0 - dist_sq(fx, fz, sx, sz).sqrt() * 0.42 - (dh - 66.0).abs() * 0.14
                };
                if best.is_none_or(|b| sc > b.0) { best = Some((sc, fx, fz)); }
            }
        }
    }
    best.map(|(_, x, z)| (x, z))
}

pub fn find_nearby_forest_tile(obs: &BotObservation<'_>, cx: f32, cz: f32, radius: i32, claimed: &[(f32, f32)]) -> Option<(f32, f32)> {
    let (bx, bz, w, h) = (cx.floor() as i32, cz.floor() as i32, obs.map_width as i32, obs.map_height as i32);
    let (mut best_forest, mut best_crops): (Option<(f32, f32, f32)>, Option<(f32, f32, f32)>) = (None, None);
    for dz in -radius..=radius {
        let iz = bz + dz;
        if iz < 4 || iz >= h - 4 { continue; }
        for dx in -radius..=radius {
            let ix = bx + dx;
            if ix < 4 || ix >= w - 4 { continue; }
            let cell = obs.terrain.cell_at(ix as u32, iz as u32);
            if !matches!(cell, TerrainCell::Forest | TerrainCell::Crops) { continue; }
            let (fx, fz) = (ix as f32 + 0.5, iz as f32 + 0.5);
            if !obs.is_fair_passable(UnitKind::Infantry, fx, fz) || claimed.iter().any(|&(ox, oz)| dist_sq(fx, fz, ox, oz) < 2.4 * 2.4) { continue; }
            let (score, slot) = (dist_sq(fx, fz, cx, cz).sqrt() - (obs.terrain.sample_height(fx, fz) - 1.0).max(0.0) * 2.5, if cell == TerrainCell::Forest { &mut best_forest } else { &mut best_crops });
            if slot.is_none_or(|b| score < b.0) { *slot = Some((score, fx, fz)); }
        }
    }
    best_forest.or(best_crops).map(|(_, x, z)| (x, z))
}

pub fn optimal_tank_siege_standoff(obs: &BotObservation<'_>, bldg: &ObservedBuilding) -> f32 {
    let team_tanks = obs.my_units.iter().chain(obs.ally_units.iter()).filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
    let vis_et = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count();
    let fort_near = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && e.is_fortified() && dist_sq(e.x, e.z, bldg.x, bldg.z) < 32.5 * 32.5).count();
    if (team_tanks >= 5 && vis_et == 0 && fort_near <= 3) || (team_tanks >= 7 && team_tanks >= vis_et * 2 + 2) { return 29.5; }
    let spotted = obs.my_units.iter().chain(obs.ally_units.iter()).any(|u| {
        !u.is_docked() && dist_sq(u.x, u.z, bldg.x, bldg.z) <= if u.kind == UnitKind::Tank { 29.6 * 29.6 } else { (u.kind.vision_radius() - 0.8).powi(2) }
    });
    if obs.fow_at(bldg.x, bldg.z) == FowState::Visible && spotted { 35.5 } else { 28.5 }
}

pub fn siege_arc_point(obs: &BotObservation<'_>, bx: f32, bz: f32, home_x: f32, home_z: f32, standoff: f32, flank_wings: bool) -> (f32, f32) {
    let base_ang = (home_z - bz).atan2(home_x - bx);
    let offset = if flank_wings { (if obs.player_id.is_multiple_of(2) { 1.0 } else { -1.0 }) * (1.22 + (((obs.player_id as usize / 2) % 4) as f32) * 0.22) }
        else { (((obs.player_id as usize) % 5) as f32 - 2.0) * 0.26 };
    let (min_d2, nav_kind) = ((standoff * 0.74).powi(2), if flank_wings { UnitKind::Infantry } else { UnitKind::Tank });
    for cand_ang in [base_ang + offset, base_ang - offset, base_ang, base_ang + 0.36, base_ang - 0.36, base_ang + 0.68, base_ang - 0.68] {
        for r_try in [standoff, standoff + 3.2] {
            let (rx, rz) = clamp_map(obs, bx + cand_ang.cos() * r_try, bz + cand_ang.sin() * r_try, 6.0);
            if dist_sq(rx, rz, bx, bz) < min_d2 { continue; }
            let (px, pz) = obs.find_nearest_fair_passable(nav_kind, rx, rz, 6);
            let keep_standoff = flank_wings || dist_sq(px, pz, bx, bz) >= (standoff - 1.5).powi(2);
            let clear_baz = flank_wings || !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Infantry && e.is_fortified() && dist_sq(px, pz, e.x, e.z) < 32.2 * 32.2) || dist_sq(px, pz, bx, bz) > 46.5 * 46.5;
            if keep_standoff && clear_baz && obs.is_fair_passable(nav_kind, px, pz) { return (px, pz); }
        }
    }
    let (rx, rz) = clamp_map(obs, bx + base_ang.cos() * standoff, bz + base_ang.sin() * standoff, 6.0);
    obs.find_nearest_fair_passable(nav_kind, rx, rz, 8)
}

/// Selects anti-shelling, anti-raider, or progressive midfield-hold targets for non-attacking units.
fn pick_defensive_or_staging_target(obs: &BotObservation<'_>, mem: &TacticalMemory, home_x: f32, home_z: f32, prefer_buildings: bool) -> (f32, f32) {
    if prefer_buildings {
        if let Some(&(sx, sz, _)) = mem.recent_shell_shooters.iter().filter(|&&(sx, sz, _)| dist_sq(sx, sz, home_x, home_z) < 62.0 * 62.0 || obs.my_buildings.iter().chain(obs.ally_buildings.iter()).any(|b| b.kind.is_production() && dist_sq(sx, sz, b.x, b.z) < 52.5 * 52.5)).min_by(|a, b| dist_sq(a.0, a.1, home_x, home_z).total_cmp(&dist_sq(b.0, b.1, home_x, home_z))) {
            let d = dist_sq(sx, sz, home_x, home_z).sqrt().max(1.0);
            let (tx, tz) = step_clamped(obs, home_x, home_z, sx - home_x, sz - home_z, 1.0, (d - 24.0).clamp(10.0, 38.0), 6.0);
            return obs.find_nearest_fair_passable(UnitKind::Tank, tx, tz, 6);
        }
    }
    let team_tanks_now = obs.my_units.iter().chain(obs.ally_units.iter()).filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
    let inf_raider_cap = 5;
    if !prefer_buildings && !mem.enemy_rush_detected && team_tanks_now < inf_raider_cap {
        if let Some(raider) = obs.enemy_units.iter().filter(|e| {
            (mem.recent_enemy_inf < 8 || e.kind == UnitKind::Engineer) && obs.oil_derricks.iter().any(|d| {
                (d.team == obs.team_id || (d.is_capturing() && d.garrison_count == obs.team_id) || d.team == NEUTRAL_ID)
                    && dist_sq(d.x, d.z, home_x, home_z) <= 118.0 * 118.0 && dist_sq(e.x, e.z, d.x, d.z) <= 29.0 * 29.0
                    && obs.enemy_units.iter().filter(|o| dist_sq(o.x, o.z, d.x, d.z) <= 30.0 * 30.0).count() <= 3
            })
        }).min_by(|a, b| dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))) {
            return (raider.x, raider.z);
        }
        if !has_teammate(obs) && has_complete_t2(obs) {
            let (ox, oz) = opp_base(obs, home_x, home_z);
            if let Some(lost_d) = obs.oil_derricks.iter().filter(|d| d.team != obs.team_id && d.team != NEUTRAL_ID && obs.fow_at(d.x, d.z) != FowState::Visible && dist_sq(d.x, d.z, home_x, home_z) <= 108.0 * 108.0 && dist_sq(d.x, d.z, home_x, home_z) <= dist_sq(d.x, d.z, ox, oz) * 0.82).min_by(|a, b| dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))) {
                return obs.find_nearest_fair_passable(UnitKind::Infantry, lost_d.x, lost_d.z, 6);
            }
        }
    }
    let tm_n = if has_teammate(obs) { 2 } else { 1 };
    let (ox, oz) = opp_base(obs, home_x, home_z);
    let team_tanks = obs.my_units.iter().chain(obs.ally_units.iter()).filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
    let vis_et = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count();
    let active_enemy_armor = (vis_et + mem.recent_shell_shooters.len()).max(if vis_et + mem.recent_shell_shooters.len() > 0 { mem.recent_enemy_tanks } else { 0 });
    let owned_d = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
    let enemy_d = obs.oil_derricks.iter().filter(|d| d.team != obs.team_id && d.team != NEUTRAL_ID).count();
    let air_delay = if mem.enemy_has_active_air(obs.tick) && mem.recent_enemy_tanks == 0 { 1400 } else { 0 };
    let est_clock_et = if enemy_d > owned_d && obs.tick >= 3600 + air_delay {
        (((obs.tick - (3300 + air_delay)) / 360) as usize * tm_n).min(10 * tm_n)
    } else { 0 };
    let outnumbered_mid = obs.tick < mem.staging_pullback_until
        || active_enemy_armor >= team_tanks + tm_n
        || (active_enemy_armor >= team_tanks && team_tanks < 6 * tm_n)
        || (enemy_d > owned_d && team_tanks + tm_n <= est_clock_et);
    let enemy_close_home = team_tanks < 3 * tm_n && obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && !e.kind.is_air() && dist_sq(e.x, e.z, home_x, home_z) < 62.0 * 62.0);
    let midfield_creep_stage = has_complete_t2(obs) && !mem.enemy_rush_detected
        && !enemy_close_home && obs.tick >= mem.base_attack_until && obs.tick >= mem.regroup_until_tick && (team_tanks >= 2 * tm_n || obs.tick >= 25_200);
    if midfield_creep_stage {
        let (mut mhx, mut mhz) = mem.midfield_hold_point(obs, prefer_buildings);
        if outnumbered_mid {
            if let Some((sx, sz)) = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).map(|e| (e.x, e.z))
                .chain(mem.recent_shell_shooters.iter().map(|&(sx, sz, _)| (sx, sz)))
                .filter(|&(sx, sz)| dist_sq(sx, sz, mhx, mhz) < 56.5 * 56.5)
                .min_by(|a, b| dist_sq(a.0, a.1, mhx, mhz).total_cmp(&dist_sq(b.0, b.1, mhx, mhz)))
            {
                let safe_standoff = if prefer_buildings { (cannon_range_at(obs, sx, sz) + 6.5).max(54.5) } else { 44.5 };
                let d_home_s = dist_sq(sx, sz, home_x, home_z).sqrt();
                let step_d = safe_standoff.min((d_home_s - 18.5).max(12.0));
                let (rx, rz) = step_clamped(obs, sx, sz, (home_x - sx) * 0.78 + (mhx - sx) * 0.22, (home_z - sz) * 0.78 + (mhz - sz) * 0.22, 1.0, step_d, 7.0);
                if dist_sq(rx, rz, home_x, home_z) >= 16.5 * 16.5 {
                    let nav = if prefer_buildings { UnitKind::Tank } else { UnitKind::Infantry };
                    (mhx, mhz) = obs.find_nearest_fair_passable(nav, rx, rz, 8);
                }
            }
            return (mhx, mhz);
        }
        let intercept_r = if has_teammate(obs) { 108.0 } else { 82.0 };
        let (mut wx, mut wz, mut wsum, mut any_vis, mut max_shroud_cr) = (0.0_f32, 0.0_f32, 0.0_f32, false, defaults().weapons.tank_cannon.range);
        for (ex, ez, is_vis) in obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).map(|e| (e.x, e.z, true))
            .chain(mem.recent_shell_shooters.iter().map(|&(sx, sz, _)| (sx, sz, false)))
        {
            if dist_sq(ex, ez, mhx, mhz) < intercept_r * intercept_r && dist_sq(ex, ez, home_x, home_z) <= dist_sq(ex, ez, ox, oz) * 1.24 {
                let w = 1.0 / (dist_sq(ex, ez, mhx, mhz).sqrt() + 24.0);
                wx += ex * w; wz += ez * w; wsum += w; any_vis |= is_vis;
                if !is_vis { max_shroud_cr = max_shroud_cr.max(cannon_range_at(obs, ex, ez)); }
            }
        }
        if wsum > 0.0 {
            let (ex, ez) = (wx / wsum, wz / wsum);
            let shroud_tank_r = if has_teammate(obs) { (max_shroud_cr + 4.0).max(52.0) } else { (max_shroud_cr + 4.5).max(52.5) };
            let vis_tank_r = if team_tanks >= active_enemy_armor + 3 * tm_n { 41.5 } else { 46.5 };
            let hold_r = if prefer_buildings { if any_vis { vis_tank_r } else { shroud_tank_r } } else if any_vis { 30.5 } else { 34.5 };
            let (ax, az) = mem.team_home(obs);
            let (mut ix, mut iz) = step_clamped(obs, ex, ez, (mhx - ex) * 0.36 + (ax - ex) * 0.64, (mhz - ez) * 0.36 + (az - ez) * 0.64, 1.0, hold_r, 6.0);
            if has_teammate(obs) {
                let d = dist_sq(ex, ez, ix, iz).sqrt().max(1.0);
                let (ux, uz) = ((ix - ex) / d, (iz - ez) / d);
                let nat_lat = (home_x - ax) * (-uz) + (home_z - az) * ux;
                let side_sign = if nat_lat.abs() > 1.5 { nat_lat.signum() } else if team_role_info(obs).1.is_multiple_of(2) { -1.0 } else { 1.0 };
                let side = side_sign * 9.5;
                (ix, iz) = clamp_map(obs, ix - uz * side, iz + ux * side, 6.0);
            }
            let nav = if prefer_buildings { UnitKind::Tank } else { UnitKind::Infantry };
            return obs.find_nearest_fair_passable(nav, ix, iz, 8);
        }
        return (mhx, mhz);
    }
    let stage_d = if mem.enemy_has_active_air(obs.tick) { if prefer_buildings { 11.5 } else { 17.5 } }
        else if has_complete_t2(obs) {
            if prefer_buildings { if obs.enemy_units.iter().any(|e| dist_sq(e.x, e.z, home_x, home_z) < 75.0 * 75.0) || mem.recent_enemy_inf >= 10 { 12.5 } else { 18.5 } } else { 22.0 }
        } else if mem.enemy_rush_detected { 13.8 } else { 15.5 };
    mem.staging_point(obs, stage_d)
}

/// Resolves the active combat, siege, exploration, or staging waypoint for ground units.
pub fn pick_ground_combat_target(obs: &BotObservation<'_>, mem: &TacticalMemory, prefer_buildings: bool, is_attacker: bool) -> (f32, f32) {
    let (home_x, home_z) = mem.home(obs);
    if obs.tick < mem.base_attack_until {
        if let Some((btx, btz)) = mem.base_threat_pos {
            if !is_attacker {
                if prefer_buildings { return (btx, btz); }
                let d = dist_sq(btx, btz, home_x, home_z).sqrt().max(1.0);
                let (hx, hz) = step_clamped(obs, home_x, home_z, btx - home_x, btz - home_z, 1.0, (d - 12.0).clamp(7.0, 24.0), 6.0);
                return find_nearby_forest_tile(obs, hx, hz, 4, &[]).unwrap_or_else(|| obs.find_nearest_fair_passable(UnitKind::Infantry, hx, hz, 6));
            } else if !has_teammate(obs) && mem.base_intruder_pwr >= 11.5 {
                return (btx, btz);
            }
        }
    }
    let home_aa_guards = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry && !mem.is_attacker(u.id) && dist_sq(u.x, u.z, home_x, home_z) < 56.0 * 56.0).count();
    let intruders: Vec<&ObservedUnit> = obs.enemy_units.iter().filter(|e| {
        !((is_attacker && e.kind == UnitKind::Engineer) || ((prefer_buildings || (is_attacker && home_aa_guards >= 2)) && e.kind.is_air()))
            && (dist_sq(e.x, e.z, home_x, home_z) < 50.0 * 50.0 || obs.my_buildings.iter().chain(obs.ally_buildings.iter()).any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 45.0 * 45.0))
    }).collect();

    let ignore_minor_raid = is_attacker && !intruders.is_empty() && {
        let pwr = |k: UnitKind| match k { UnitKind::Tank | UnitKind::Helicopter => 4.0, UnitKind::Infantry => 1.0, UnitKind::Engineer => 0.0 };
        let int_pwr: f32 = intruders.iter().map(|e| pwr(e.kind)).sum();
        let def_pwr: f32 = obs.my_units.iter().filter(|u| !mem.is_attacker(u.id) && !u.is_docked()).chain(obs.ally_units.iter().filter(|a| !a.is_docked()))
            .filter(|u| dist_sq(u.x, u.z, home_x, home_z) < 68.0 * 68.0).map(|u| pwr(u.kind)).sum();
        let deep = obs.my_units.iter().any(|u| mem.is_attacker(u.id) && u.kind == UnitKind::Tank && dist_sq(u.x, u.z, home_x, home_z) > 74.0 * 74.0);
        let hurt = obs.my_buildings.iter().chain(obs.ally_buildings.iter()).any(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.58);
        deep && !hurt && int_pwr <= 9.0 && (!mem.recalling_tank_ids.is_empty() || def_pwr >= int_pwr * 0.9 || int_pwr <= 2.0)
    };

    if !ignore_minor_raid {
        if let Some(threat) = intruders.into_iter().min_by(|a, b| dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))) {
            if !is_attacker {
                let d = dist_sq(threat.x, threat.z, home_x, home_z).sqrt().max(1.0);
                if prefer_buildings {
                    let standoff = if threat.kind == UnitKind::Infantry { 36.0 } else { 32.5 };
                    let (tx, tz) = step_clamped(obs, threat.x, threat.z, home_x - threat.x, home_z - threat.z, 1.0, standoff, 6.0);
                    return obs.find_nearest_fair_passable(UnitKind::Tank, tx, tz, 6);
                }
                let tank_here = obs.my_units.iter().chain(obs.ally_units.iter()).any(|u| u.kind == UnitKind::Tank && !u.is_docked() && dist_sq(u.x, u.z, threat.x, threat.z) < 48.0 * 48.0);
                if !tank_here {
                    let (hx, hz) = step_clamped(obs, threat.x, threat.z, home_x - threat.x, home_z - threat.z, 1.0, 12.5, 6.0);
                    return find_nearby_forest_tile(obs, hx, hz, 3, &[]).unwrap_or_else(|| obs.find_nearest_fair_passable(UnitKind::Infantry, hx, hz, 6));
                }
                let (hx, hz) = step_clamped(obs, home_x, home_z, threat.x - home_x, threat.z - home_z, 1.0, (d - 12.5).clamp(7.5, 24.0), 6.0);
                return find_nearby_forest_tile(obs, hx, hz, 4, &[]).unwrap_or_else(|| obs.find_nearest_fair_passable(UnitKind::Infantry, hx, hz, 6));
            }
            return (threat.x, threat.z);
        }
    }

    if !is_attacker {
        return pick_defensive_or_staging_target(obs, mem, home_x, home_z, prefer_buildings);
    }
    if mem.playbook == Playbook::Foreclose {
        return super::foreclose::pick_foreclose_target(obs, mem, prefer_buildings);
    }

    let (ox, oz) = opp_base(obs, home_x, home_z);
    let (mut acx, mut acz, mut my_att_t) = (0.0_f32, 0.0_f32, 0usize);
    for u in obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && mem.is_attacker(u.id)) {
        acx += u.x; acz += u.z; my_att_t += 1;
    }
    let (ref_x, ref_z) = if my_att_t > 0 { (acx / my_att_t as f32, acz / my_att_t as f32) } else { (home_x, home_z) };
    let deep_vanguard = !has_teammate(obs) && my_att_t >= 3 && dist_sq(ref_x, ref_z, home_x, home_z) > 82.0 * 82.0
        && (obs.enemy_buildings.iter().any(|b| b.kind.is_production()) || !mem.remembered_enemy_buildings.is_empty());
    let front_relevant = |ex: f32, ez: f32| -> bool {
        !deep_vanguard || dist_sq(ex, ez, ref_x, ref_z) <= 78.0 * 78.0
            || dist_sq(ex, ez, home_x, home_z).sqrt() + 34.0 >= dist_sq(ref_x, ref_z, home_x, home_z).sqrt()
    };
    let team_att_tanks = my_att_t
        + obs.ally_units.iter().filter(|a| a.kind == UnitKind::Tank && !a.is_docked() && dist_sq(a.x, a.z, home_x, home_z) > 55.0 * 55.0).count();
    let vis_et = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && front_relevant(e.x, e.z)).count();
    let closeout_bldg_focus = prefer_buildings
        && ((team_att_tanks >= 6 && team_att_tanks >= vis_et * 2 + 2 && mem.recent_shell_shooters.len() <= 2)
            || (team_att_tanks >= 3 && vis_et == 0 && mem.recent_shell_shooters.is_empty()));
    let sort_pt = if has_teammate(obs) { (home_x, home_z) } else { (ref_x, ref_z) };
    if prefer_buildings && !closeout_bldg_focus {
        if let Some(et) = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && front_relevant(e.x, e.z)).min_by(|a, b| dist_sq(a.x, a.z, sort_pt.0, sort_pt.1).total_cmp(&dist_sq(b.x, b.z, sort_pt.0, sort_pt.1))) {
            return (et.x, et.z);
        }
        if let Some(&(sx, sz, _)) = mem.recent_shell_shooters.iter().filter(|&&(sx, sz, _)| front_relevant(sx, sz) && obs.my_units.iter().any(|u| u.kind == UnitKind::Tank && mem.is_attacker(u.id) && dist_sq(u.x, u.z, sx, sz) < 64.0 * 64.0)).min_by(|a, b| dist_sq(a.0, a.1, sort_pt.0, sort_pt.1).total_cmp(&dist_sq(b.0, b.1, sort_pt.0, sort_pt.1))) {
            return obs.find_nearest_fair_passable(UnitKind::Tank, sx, sz, 8);
        }
    }
    if prefer_buildings {
        if let Some(eb) = obs.enemy_buildings.iter().filter(|b| b.kind.is_production()).min_by(|a, b| {
            let prio = |k: BuildingKind| match k { BuildingKind::Factory => 0.0, BuildingKind::Helipad => 8.0, _ => 16.0 };
            (dist_sq(a.x, a.z, sort_pt.0, sort_pt.1).sqrt() * 0.45 + (a.hp / a.max_hp.max(1.0)) * 75.0 + prio(a.kind))
                .total_cmp(&(dist_sq(b.x, b.z, sort_pt.0, sort_pt.1).sqrt() * 0.45 + (b.hp / b.max_hp.max(1.0)) * 75.0 + prio(b.kind)))
        }) {
            return siege_arc_point(obs, eb.x, eb.z, home_x, home_z, optimal_tank_siege_standoff(obs, eb), false);
        }
    }
    if let Some(enemy) = obs.enemy_units.iter().filter(|e| {
        front_relevant(e.x, e.z)
            && (!prefer_buildings || (!e.kind.is_air() && e.kind != UnitKind::Engineer && (e.kind == UnitKind::Tank || point_to_segment_dist_sq(e.x, e.z, home_x, home_z, ox, oz) < 46.0 * 46.0)))
            && (!closeout_bldg_focus || e.kind == UnitKind::Tank)
    }).min_by(|a, b| dist_sq(a.x, a.z, sort_pt.0, sort_pt.1).total_cmp(&dist_sq(b.x, b.z, sort_pt.0, sort_pt.1))) {
        if let Some(eb) = obs.enemy_buildings.iter().find(|b| b.kind.is_production() && dist_sq(enemy.x, enemy.z, b.x, b.z) < 9.5 * 9.5) {
            return if prefer_buildings { siege_arc_point(obs, eb.x, eb.z, home_x, home_z, optimal_tank_siege_standoff(obs, eb), false) } else { siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 11.5, true) };
        }
        return (enemy.x, enemy.z);
    }
    if prefer_buildings {
        if let Some(&(sx, sz, _)) = mem.recent_shell_shooters.iter().filter(|&&(sx, sz, _)| obs.my_units.iter().any(|u| u.kind == UnitKind::Tank && mem.is_attacker(u.id) && dist_sq(u.x, u.z, sx, sz) < 62.0 * 62.0)).min_by(|a, b| dist_sq(a.0, a.1, home_x, home_z).total_cmp(&dist_sq(b.0, b.1, home_x, home_z))) {
            return obs.find_nearest_fair_passable(UnitKind::Tank, sx, sz, 8);
        }
    }
    if let Some(eb) = obs.enemy_buildings.iter().filter(|b| b.kind.is_production()).min_by(|a, b| dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))) {
        return siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 11.2, true);
    }
    if !mem.remembered_enemy_buildings.is_empty() {
        return pick_exploration_target(obs, home_x, home_z, &mem.remembered_enemy_buildings, mem.scout_phase, false);
    }
    mem.committed_sector.map(|(sx, sz, _)| (sx, sz)).unwrap_or_else(|| pick_exploration_target(obs, home_x, home_z, &mem.remembered_enemy_buildings, mem.scout_phase, false))
}
