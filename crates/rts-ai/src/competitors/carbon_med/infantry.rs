//! Infantry micro: Forest/Crops stealth spotters, Derrick sweepers, Fortify/Garrison, and AA screen.

use std::collections::BTreeMap;
use rts_sim::types::{TerrainCell, UnitKind, NEUTRAL_ID};
use rts_sim::vars::DefaultStats;
use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::memory::TacticalMemory;
use super::orders::PrioritizedCmd;
use super::placement::team_role_info;
use super::plans::Playbook;
use super::recon::{clamp_map, dist_sq, find_nearby_forest_tile, has_complete_t2, has_teammate, opp_base, pick_ground_combat_target, pick_own_half_fow_frontier, siege_arc_point, step_clamped, unit_group_centroid, vanguard_tank_centroid};

/// Selects the unfortified healthy infantry unit farthest from home that satisfies `keep`.
fn pick_farthest_healthy_scout<'a>(infantry: &'a [ObservedUnit], hx: f32, hz: f32, keep: impl Fn(&ObservedUnit) -> bool) -> Option<&'a ObservedUnit> {
    infantry.iter().filter(|u| keep(u) && !u.is_fortified() && !u.is_fortifying() && u.hp >= u.max_hp * 0.75)
        .max_by(|a, b| dist_sq(a.x, a.z, hx, hz).total_cmp(&dist_sq(b.x, b.z, hx, hz)))
}

/// Evacuates critically damaged Civilian bunkers or idle rear garrisons once T2 armor arrives.
fn ungarrison_civilian_buildings(obs: &BotObservation<'_>, mem: &TacticalMemory, home_x: f32, home_z: f32, has_t2: bool, real_base_attack: bool, out_cmds: &mut Vec<PrioritizedCmd>) {
    let mut hf_garr = Vec::new();
    for civ in obs.civilian_buildings.iter().filter(|c| c.team == obs.team_id && c.garrison_count > 0) {
        let r2 = ((civ.footprint_x.max(civ.footprint_z) as f32) * 0.5 + 2.4).powi(2);
        let inside: Vec<&ObservedUnit> = obs.my_units.iter().filter(|u| u.is_garrisoned() && dist_sq(u.x, u.z, civ.x, civ.z) < r2).collect();
        if inside.is_empty() { continue; }
        let d_home2 = dist_sq(civ.x, civ.z, home_x, home_z);
        let enemy_near_civ = obs.enemy_units.iter().any(|e| dist_sq(e.x, e.z, civ.x, civ.z) < 48.0 * 48.0)
            || mem.recent_shell_shooters.iter().any(|&(sx, sz, _)| dist_sq(sx, sz, civ.x, civ.z) < 52.0 * 52.0);
        let tanks_near_civ = obs.my_units.iter().chain(obs.ally_units.iter()).any(|t| t.kind == UnitKind::Tank && !t.is_docked() && dist_sq(t.x, t.z, civ.x, civ.z) < 40.0 * 40.0);
        let min_civ_h = if team_role_info(obs).0 == 0 && obs.map_width.min(obs.map_height) <= 210 { 30.0_f32 } else { 46.0 };
        let spotter_bunker = has_t2 && !real_base_attack && d_home2 >= min_civ_h * min_civ_h && (enemy_near_civ || tanks_near_civ)
            && inside.iter().any(|u| Some(u.id) == mem.spotter_id || Some(u.id) == mem.sweeper_2_id || Some(u.id) == mem.picket_3_id);
        let close_unscreened_tank = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, civ.x, civ.z) < 20.0 * 20.0)
            && !obs.my_units.iter().chain(obs.ally_units.iter()).any(|t| t.kind == UnitKind::Tank && !t.is_docked() && dist_sq(t.x, t.z, civ.x, civ.z) < 34.0 * 34.0);
        if civ.hp < civ.max_hp * 0.28 || (spotter_bunker && close_unscreened_tank) {
            out_cmds.push(PrioritizedCmd::ungarrison(CommandPriority::CriticalSurvival, obs.player_id, civ.id));
        } else if has_t2 && !real_base_attack && (d_home2 < min_civ_h * min_civ_h || (!spotter_bunker && !enemy_near_civ)) {
            out_cmds.push(PrioritizedCmd::ungarrison(CommandPriority::TacticalMicro, obs.player_id, civ.id));
        } else if spotter_bunker {
            let close_det = obs.enemy_units.iter().any(|e| dist_sq(e.x, e.z, civ.x, civ.z) < (if e.kind == UnitKind::Tank { 4.2_f32 } else { 6.8 }).powi(2));
            for u in inside {
                if mem.needs_hold_fire_order(u, !close_det, obs.tick) && !close_det { hf_garr.push(u.id); }
            }
        }
    }
    if !hf_garr.is_empty() { out_cmds.push(PrioritizedCmd::hold_fire(CommandPriority::TacticalMicro, obs.player_id, hf_garr, true)); }
}

/// Finds a nearby `Forest` or `Crops` stealth-cover tile not yet claimed by another spotter.
fn find_nearby_stealth_cover(obs: &BotObservation<'_>, tx: f32, tz: f32, radius: i32, claimed: &[(f32, f32)]) -> Option<(f32, f32)> {
    if let Some(pt) = find_nearby_forest_tile(obs, tx, tz, radius, claimed) { return Some(pt); }
    let (cx, cz, w, h) = (tx.max(0.0) as i32, tz.max(0.0) as i32, obs.map_width as i32, obs.map_height as i32);
    let mut best: Option<(f32, f32, f32)> = None;
    for dz in -radius..=radius {
        let iz = cz + dz;
        if iz < 4 || iz >= h - 4 { continue; }
        for dx in -radius..=radius {
            let ix = cx + dx;
            if ix < 4 || ix >= w - 4 || obs.terrain.cell_at(ix as u32, iz as u32) != TerrainCell::Crops { continue; }
            let (px, pz) = (ix as f32 + 0.5, iz as f32 + 0.5);
            if claimed.iter().any(|&(ox, oz)| dist_sq(px, pz, ox, oz) < 7.5 * 7.5) { continue; }
            let d2 = dist_sq(px, pz, tx, tz);
            if best.is_none_or(|b| d2 < b.0) { best = Some((d2, px, pz)); }
        }
    }
    best.map(|(_, x, z)| (x, z))
}

/// Assigns or clears the primary spotter, opposite-flank Derrick sweeper, and pre-T2 observer IDs.
#[allow(clippy::too_many_arguments)]
fn assign_infantry_scouts(obs: &BotObservation<'_>, mem: &mut TacticalMemory, infantry: &[ObservedUnit], attacking_tanks: &[ObservedUnit], home_x: f32, home_z: f32, opp_x: f32, opp_z: f32, has_t2: bool, real_base_attack: bool) -> i8 {
    let own_half_d = obs.oil_derricks.iter().filter(|d| dist_sq(d.x, d.z, home_x, home_z) <= dist_sq(d.x, d.z, opp_x, opp_z) * 1.04).count();
    let any_frontier = [1, -1].into_iter().any(|fl| pick_own_half_fow_frontier(obs, (home_x, home_z), (home_x, home_z), fl).is_some());
    let recall = real_base_attack || (!has_t2 && (mem.enemy_rush_advancing || (mem.enemy_rush_detected && obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, home_x, home_z) < 76.0 * 76.0).count() >= 2)));
    if recall { (mem.spotter_id, mem.sweeper_2_id, mem.picket_3_id, mem.observer_id) = (None, None, None, None); }
    let allow_spot = if !has_t2 { !recall && (mem.pre_t2_spotter_attempts == 0 || (mem.pre_t2_spotter_attempts < 2 && !mem.enemy_rush_detected && own_half_d < 4 && any_frontier)) } else { !recall };
    if mem.spotter_id.is_none() && infantry.len() >= if !has_t2 { 1 } else { 2 } && !recall && allow_spot {
        if let Some(c) = pick_farthest_healthy_scout(infantry, home_x, home_z, |u| Some(u.id) != mem.sweeper_2_id && Some(u.id) != mem.picket_3_id && Some(u.id) != mem.observer_id) {
            mem.spotter_id = Some(c.id); if !has_t2 { mem.pre_t2_spotter_attempts += 1; }
        }
    }
    let opp_flank = if mem.spotter_flank_sign > 0 { -1 } else { 1 };
    let opp_open = pick_own_half_fow_frontier(obs, (home_x, home_z), (home_x, home_z), opp_flank).is_some();
    let has_tm = team_role_info(obs).0 >= 1;
    let sw2_min = if has_tm { 2 } else if mem.sweeper_2_id.is_some() || opp_open { 2 } else { 4 };
    let foreclose_bailiffs = mem.playbook == Playbook::Foreclose && !has_t2 && infantry.len() >= 5;
    let need_sw2 = !recall && !foreclose_bailiffs && ((!has_t2 && infantry.len() >= 2 && own_half_d < 5 && opp_open) || (has_t2 && infantry.len() >= sw2_min));
    if !need_sw2 { mem.sweeper_2_id = None; }
    else if mem.sweeper_2_id.is_none() { mem.sweeper_2_id = pick_farthest_healthy_scout(infantry, home_x, home_z, |u| Some(u.id) != mem.spotter_id && Some(u.id) != mem.picket_3_id && Some(u.id) != mem.observer_id && !mem.is_attacker(u.id)).map(|c| c.id); }
    let _ = attacking_tanks;
    let p3_min = if has_tm { if mem.picket_3_id.is_some() { 4 } else { 5 } } else if mem.picket_3_id.is_some() { 6 } else { 7 };
    let need_p3 = !recall && has_t2 && infantry.len() >= p3_min;
    if !need_p3 { mem.picket_3_id = None; }
    else if mem.picket_3_id.is_none() { mem.picket_3_id = pick_farthest_healthy_scout(infantry, home_x, home_z, |u| Some(u.id) != mem.spotter_id && Some(u.id) != mem.sweeper_2_id && Some(u.id) != mem.observer_id && !mem.is_attacker(u.id)).map(|c| c.id); }
    let exp_d = if obs.map_width.max(obs.map_height) >= 300 { 4 } else { 3 };
    if !has_t2 && mem.playbook != Playbook::Foreclose && obs.team_count == 2 && obs.tick < 2200 && !recall && !mem.enemy_rush_detected && mem.pre_t2_observer_attempts < 1 && mem.observer_id.is_none() && (own_half_d >= exp_d || !any_frontier) && infantry.len() >= 3 {
        if let Some(c) = pick_farthest_healthy_scout(infantry, home_x, home_z, |u| Some(u.id) != mem.spotter_id && Some(u.id) != mem.sweeper_2_id && Some(u.id) != mem.picket_3_id) { mem.observer_id = Some(c.id); mem.pre_t2_observer_attempts += 1; }
    }
    if has_t2 && !mem.committed_attackers.is_empty() { mem.observer_id = None; }
    opp_flank
}
/// Computes the forward stealth-cover or frontier scouting destination for an active spotter/sweeper.
#[allow(clippy::too_many_arguments)]
fn compute_spotter_destination(obs: &BotObservation<'_>, mem: &mut TacticalMemory, inf: &ObservedUnit, forward_tanks: &[ObservedUnit], is_att_wave: bool, is_sweeper_1: bool, is_sweeper_2: bool, is_picket_3: bool, is_2v2_spot: bool, spot_for_tanks: bool, has_t2: bool, opp_flank: i8, home_x: f32, home_z: f32, opp_x: f32, opp_z: f32, claimed_forest: &[(f32, f32)]) -> (f32, f32) {
    if spot_for_tanks {
        let t_ids: Vec<u32> = forward_tanks.iter().map(|t| t.id).collect();
        let (obj_x, obj_z) = pick_ground_combat_target(obs, mem, true, is_att_wave);
        let (tcx, tcz) = vanguard_tank_centroid(forward_tanks, &t_ids, if is_att_wave { obj_x } else { opp_x }, if is_att_wave { obj_z } else { opp_z }, home_x, home_z);
        let shroud_gun = mem.recent_shell_shooters.iter().copied()
            .filter(|&(sx, sz, _)| dist_sq(sx, sz, tcx, tcz) < 62.0 * 62.0)
            .min_by(|a, b| dist_sq(a.0, a.1, tcx, tcz).total_cmp(&dist_sq(b.0, b.1, tcx, tcz)));
        let (aim_x, aim_z) = shroud_gun.map(|(sx, sz, _)| (sx, sz)).unwrap_or_else(|| {
            obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).map(|e| (e.x, e.z))
                .chain(mem.recent_shell_shooters.iter().map(|&(sx, sz, _)| (sx, sz)))
                .filter(|&(ex, ez)| dist_sq(ex, ez, tcx, tcz) < 84.0 * 84.0)
                .min_by(|a, b| dist_sq(a.0, a.1, tcx, tcz).total_cmp(&dist_sq(b.0, b.1, tcx, tcz)))
                .unwrap_or(if is_att_wave { (obj_x, obj_z) } else { (opp_x, opp_z) })
        });
        let lane_sign = if mem.spotter_flank_sign != 0 { mem.spotter_flank_sign as f32 } else { 1.0 };
        let (fan, lead_d) = if shroud_gun.is_some() {
            let f = if is_picket_3 { 0.0 } else if is_sweeper_2 { -0.20 * lane_sign } else { 0.20 * lane_sign };
            (f, 21.5)
        } else if is_2v2_spot {
            if is_picket_3 { (0.0, 19.5) } else if is_sweeper_2 { (-0.56 * lane_sign, 22.5) } else { (0.56 * lane_sign, 22.5) }
        } else if is_picket_3 { (0.0, 19.5) }
        else if is_sweeper_1 { (if mem.picket_3_id.is_some() { 0.34 * lane_sign } else { 0.0 }, 20.5) }
        else { (-0.36 * lane_sign, 21.0) };
        let ang = (aim_z - tcz).atan2(aim_x - tcx) + fan;
        let (mut sx, mut sz) = clamp_map(obs, tcx + ang.cos() * lead_d, tcz + ang.sin() * lead_d, 6.0);
        let et_standoff = if is_2v2_spot { 25.2 } else { 24.8 };
        if let Some(et) = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && dist_sq(sx, sz, e.x, e.z) < et_standoff * et_standoff).min_by(|a, b| dist_sq(sx, sz, a.x, a.z).total_cmp(&dist_sq(sx, sz, b.x, b.z))) {
            (sx, sz) = step_clamped(obs, et.x, et.z, sx - et.x + (tcx - et.x) * 0.4, sz - et.z + (tcz - et.z) * 0.4, 0.5, et_standoff + 0.4, 6.0);
        }
        let (safe_sx, safe_sz) = if mem.last_artillery_strike.is_some_and(|(ax, az, _)| dist_sq(sx, sz, ax, az) < 18.0 * 18.0) { clamp_map(obs, tcx + ang.cos() * 12.5, tcz + ang.sin() * 12.5, 6.0) } else { (sx, sz) };
        let cover_cand = crate::geo::find_nearest_stealth_cover(obs, safe_sx, safe_sz, 13.0).map(|c| c.pos())
            .filter(|&(cx, cz)| !claimed_forest.iter().any(|&(ox, oz)| dist_sq(cx, cz, ox, oz) < 7.5 * 7.5) && dist_sq(cx, cz, aim_x, aim_z) >= 18.5 * 18.5 && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(cx, cz, e.x, e.z) < 18.0 * 18.0));
        cover_cand.or_else(|| find_nearby_stealth_cover(obs, safe_sx, safe_sz, 12, claimed_forest))
            .unwrap_or_else(|| obs.find_nearest_fair_passable(UnitKind::Infantry, safe_sx, safe_sz, 6))
    } else {
        let own_half_d = obs.oil_derricks.iter().filter(|d| dist_sq(d.x, d.z, home_x, home_z) <= dist_sq(d.x, d.z, opp_x, opp_z) * 1.02).count();
        let rush_watch = !has_t2 && is_sweeper_1 && mem.enemy_rush_detected && own_half_d >= 1;
        let flank_pref = if is_picket_3 { 0 } else if is_sweeper_2 { opp_flank } else if mem.spotter_flank_sign != 0 { mem.spotter_flank_sign } else { 1 };
        let target_pt = (!rush_watch && !is_picket_3).then(|| pick_own_half_fow_frontier(obs, (home_x, home_z), (inf.x, inf.z), flank_pref).or_else(|| pick_own_half_fow_frontier(obs, (home_x, home_z), (inf.x, inf.z), 0))).flatten();
        if is_sweeper_1 && mem.spotter_flank_sign == 0 {
            if let Some((tx, tz)) = target_pt {
                let cross = (tx - home_x) * (opp_z - home_z) - (tz - home_z) * (opp_x - home_x);
                if cross.abs() > 150.0 { mem.spotter_flank_sign = if cross > 0.0 { 1 } else { -1 }; }
            }
        }
        target_pt.unwrap_or_else(|| {
            let d = dist_sq(opp_x, opp_z, home_x, home_z).sqrt().max(1.0);
            let team_tanks = obs.my_units.iter().chain(obs.ally_units.iter()).filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
            let max_tank_d = obs.my_units.iter().chain(obs.ally_units.iter()).filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).map(|t| dist_sq(t.x, t.z, home_x, home_z).sqrt()).fold(24.0_f32, f32::max);
            let creep_frac = if rush_watch { 0.43 } else if team_tanks >= 12 { 0.50 } else if has_t2 { 0.45 } else { 0.42 };
            let cover_leash = if has_t2 { (max_tank_d + 33.0).clamp(50.0, 134.0) } else { 120.0 };
            let trip_d = (d * creep_frac).clamp(32.0, if rush_watch { 56.0 } else { cover_leash });
            let (da, slot) = team_role_info(obs);
            let slot_bias = if da >= 1 { if slot.is_multiple_of(2) { -0.14 } else { 0.14 } } else { 0.0 };
            let lane_sign = if mem.spotter_flank_sign != 0 { mem.spotter_flank_sign as f32 } else { 1.0 };
            let lane_ang = (opp_z - home_z).atan2(opp_x - home_x) + slot_bias + if is_picket_3 { 0.0 } else if is_sweeper_2 { -0.38 * lane_sign } else { 0.38 * lane_sign };
            let (raw_x, raw_z) = clamp_map(obs, home_x + lane_ang.cos() * trip_d, home_z + lane_ang.sin() * trip_d, 8.0);
            find_nearby_stealth_cover(obs, raw_x, raw_z, 19, claimed_forest).unwrap_or_else(|| {
                let open_leash = if has_t2 { (max_tank_d + 19.5).clamp(44.0, 102.0) } else { 92.0 };
                let open_d = (d * if rush_watch { 0.40 } else { 0.39 }).clamp(30.0, if rush_watch { 56.0 } else { open_leash });
                let (ox, oz) = clamp_map(obs, home_x + lane_ang.cos() * open_d, home_z + lane_ang.sin() * open_d, 8.0);
                obs.find_nearest_fair_passable(UnitKind::Infantry, ox, oz, 8)
            })
        })
    }
}

/// Controls the pre-T2 observer and stealth Forest/Crops spotters/sweepers; returns true if handled.
#[allow(clippy::too_many_arguments)]
fn try_micro_scout_or_spotter(obs: &BotObservation<'_>, mem: &mut TacticalMemory, inf: &ObservedUnit, inf_cell: TerrainCell, attacking_tanks: &[ObservedUnit], home_x: f32, home_z: f32, opp_x: f32, opp_z: f32, has_t2: bool, real_base_attack: bool, opp_flank: i8, claimed_forest: &mut Vec<(f32, f32)>, out_cmds: &mut Vec<PrioritizedCmd>) -> bool {
    if real_base_attack { return false; }
    let nearest_combat_e = obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer).min_by(|a, b| dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z)));
    if Some(inf.id) == mem.observer_id {
        if let Some(ne) = nearest_combat_e.filter(|ne| dist_sq(inf.x, inf.z, ne.x, ne.z) < 18.2 * 18.2) {
            let (rx, rz) = step_clamped(obs, inf.x, inf.z, (inf.x - ne.x) + (home_x - inf.x) * 0.32, (inf.z - ne.z) + (home_z - inf.z) * 0.32, 0.5, 10.8, 6.0);
            let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6);
            mem.push_move(obs, out_cmds, CommandPriority::CriticalSurvival, inf, px, pz, 12, 2.2); return true;
        }
        let base_ang = (home_z - opp_z).atan2(home_x - opp_x) + 0.22;
        let (wx, wz) = clamp_map(obs, opp_x + base_ang.cos() * 27.0, opp_z + base_ang.sin() * 27.0, 8.0);
        let obs_pt = find_nearby_forest_tile(obs, wx, wz, 8, claimed_forest).unwrap_or_else(|| obs.find_nearest_fair_passable(UnitKind::Infantry, wx, wz, 8));
        claimed_forest.push(obs_pt); mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, inf, obs_pt.0, obs_pt.1, 32, 2.6); return true;
    }

    let (is_sweeper_1, is_sweeper_2, is_picket_3) = (Some(inf.id) == mem.spotter_id, Some(inf.id) == mem.sweeper_2_id, Some(inf.id) == mem.picket_3_id);
    if !is_sweeper_1 && !is_sweeper_2 && !is_picket_3 { return false; }

    let recently_hit = mem.last_hit_tick.get(&inf.id).is_some_and(|&t| obs.tick.saturating_sub(t) <= 48);
    let crops_broken = obs.enemy_units.iter().any(|e| dist_sq(inf.x, inf.z, e.x, e.z) <= (if e.kind.is_air() { 18.2_f32 } else { 12.2 }).powi(2));
    let forest_broken = obs.enemy_units.iter().any(|e| dist_sq(inf.x, inf.z, e.x, e.z) <= (if e.kind.is_air() { 8.2_f32 } else if e.kind == UnitKind::Infantry { 6.6 } else { 3.4 }).powi(2));
    let in_forest_stealth = inf_cell == TerrainCell::Forest && !forest_broken && !recently_hit && !inf.is_shooting();
    let in_crops_stealth = inf_cell == TerrainCell::Crops && !crops_broken && !recently_hit && !inf.is_shooting();
    let tank_backing = obs.my_units.iter().chain(obs.ally_units.iter()).any(|t| t.kind == UnitKind::Tank && !t.is_docked() && dist_sq(t.x, t.z, inf.x, inf.z) < 28.0 * 28.0);
    let is_2v2_spot = team_role_info(obs).0 >= 1;
    let has_garrison_spotter = obs.my_units.iter().any(|u| u.is_garrisoned() && (Some(u.id) == mem.spotter_id || Some(u.id) == mem.sweeper_2_id || Some(u.id) == mem.picket_3_id));
    let keep_open_lead = (is_sweeper_1 || is_sweeper_2) && !recently_hit && !has_garrison_spotter
        && obs.my_units.iter().chain(obs.ally_units.iter()).filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count() >= 4
        && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Infantry && dist_sq(inf.x, inf.z, e.x, e.z) <= 21.0 * 21.0);
    let has_nearby_civ_bunker = obs.civilian_buildings.iter().any(|c| {
        c.hp > c.max_hp * 0.45 && (c.team == NEUTRAL_ID || (c.team == obs.team_id && c.garrison_count == 0))
            && dist_sq(c.x, c.z, inf.x, inf.z) <= 22.0 * 22.0
            && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, c.x, c.z) < 25.0 * 25.0)
    });
    if has_t2 && tank_backing && !in_forest_stealth && !in_crops_stealth && !keep_open_lead && !has_nearby_civ_bunker
        && (obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(inf.x, inf.z, e.x, e.z) <= 44.0 * 44.0)
            || mem.recent_shell_shooters.iter().any(|&(sx, sz, _)| dist_sq(inf.x, inf.z, sx, sz) <= 46.0 * 46.0))
        && find_nearby_stealth_cover(obs, inf.x, inf.z, 8, claimed_forest).is_none()
    {
        return false;
    }
    let kite_r = if in_forest_stealth { 9.4 } else if in_crops_stealth { 14.2 } else if recently_hit && !tank_backing { 24.5 } else { 20.0 };
    let tank_kite_r = if in_forest_stealth { 11.5 } else if in_crops_stealth { 16.0 } else if tank_backing { if is_2v2_spot { 24.8 } else { 24.2 } } else { 26.6 };
    let step_back = if tank_backing { 7.5 } else { 11.0 };
    if let Some(ne) = nearest_combat_e.filter(|ne| {
        let d2 = dist_sq(inf.x, inf.z, ne.x, ne.z);
        (ne.kind == UnitKind::Tank && d2 < tank_kite_r * tank_kite_r) || (d2 < kite_r * kite_r)
    }) {
        let (raw_x, raw_z) = step_clamped(obs, inf.x, inf.z, (inf.x - ne.x) + (home_x - inf.x) * 0.38, (inf.z - ne.z) + (home_z - inf.z) * 0.38, 0.5, step_back, 6.0);
        let (rx, rz) = find_nearby_stealth_cover(obs, raw_x, raw_z, 9, claimed_forest).unwrap_or_else(|| obs.find_nearest_fair_passable(UnitKind::Infantry, raw_x, raw_z, 6));
        mem.push_move(obs, out_cmds, CommandPriority::CriticalSurvival, inf, rx, rz, 20, 2.6);
        return true;
    }
    if recently_hit && !tank_backing {
        let (raw_x, raw_z) = step_clamped(obs, inf.x, inf.z, home_x - inf.x, home_z - inf.z, 0.5, 10.5, 6.0);
        let (rx, rz) = find_nearby_stealth_cover(obs, raw_x, raw_z, 9, claimed_forest).unwrap_or_else(|| obs.find_nearest_fair_passable(UnitKind::Infantry, raw_x, raw_z, 6));
        mem.push_move(obs, out_cmds, CommandPriority::CriticalSurvival, inf, rx, rz, 22, 2.8);
        return true;
    }
    if !in_forest_stealth && !in_crops_stealth && !tank_backing && nearest_combat_e.is_some_and(|ne| dist_sq(inf.x, inf.z, ne.x, ne.z) < (if ne.kind == UnitKind::Tank { 36.5_f32 } else { 24.0 }).powi(2)) {
        return true;
    }

    let forward_tanks: Vec<ObservedUnit> = if !attacking_tanks.is_empty() { attacking_tanks.to_vec() }
        else if has_t2 {
            obs.my_units.iter().chain(obs.ally_units.iter()).copied()
                .filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && dist_sq(u.x, u.z, home_x, home_z) > 22.0 * 22.0).collect()
        } else { Vec::new() };
    let armor_contact = mem.recent_enemy_tanks > 0 || !mem.recent_shell_shooters.is_empty();
    let known_own_d = obs.oil_derricks.iter().filter(|d| dist_sq(d.x, d.z, home_x, home_z) <= dist_sq(d.x, d.z, opp_x, opp_z) * 1.15).count();
    let sw1_frontier = (!has_t2 || (obs.tick < 3400 && forward_tanks.len() < 3 && !armor_contact)).then(|| pick_own_half_fow_frontier(obs, (home_x, home_z), (inf.x, inf.z), if mem.spotter_flank_sign != 0 { mem.spotter_flank_sign } else { 1 })).flatten();
    let sw2_frontier = (is_sweeper_2 && (!has_t2 || (obs.tick < 5400 && (!armor_contact || known_own_d < 3)))).then(|| pick_own_half_fow_frontier(obs, (home_x, home_z), (inf.x, inf.z), opp_flank)).flatten();
    let spot_for_tanks = !forward_tanks.is_empty() && ((is_sweeper_1 && sw1_frontier.is_none()) || is_picket_3 || (is_sweeper_2 && sw2_frontier.is_none()));
    let desired_spot = compute_spotter_destination(obs, mem, inf, &forward_tanks, !attacking_tanks.is_empty(), is_sweeper_1, is_sweeper_2, is_picket_3, is_2v2_spot, spot_for_tanks, has_t2, opp_flank, home_x, home_z, opp_x, opp_z, claimed_forest);
    let spot_cell = obs.terrain.cell_at(desired_spot.0.max(0.0) as u32, desired_spot.1.max(0.0) as u32);
    if has_t2 && !matches!(spot_cell, TerrainCell::Forest | TerrainCell::Crops) {
        let min_civ_entry_h = if !is_2v2_spot && obs.map_width.min(obs.map_height) <= 210 { 33.0_f32 } else { 52.0 };
        if let Some(civ) = obs.civilian_buildings.iter().filter(|c| {
            c.hp > c.max_hp * 0.45 && (c.team == NEUTRAL_ID || (c.team == obs.team_id && c.garrison_count == 0))
                && dist_sq(c.x, c.z, home_x, home_z) >= min_civ_entry_h * min_civ_entry_h && dist_sq(c.x, c.z, desired_spot.0, desired_spot.1) <= 24.0 * 24.0
                && !claimed_forest.iter().any(|&(cx, cz)| dist_sq(c.x, c.z, cx, cz) < 8.0 * 8.0)
                && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, c.x, c.z) < 27.0 * 27.0)
        }).min_by(|a, b| dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))) {
            claimed_forest.push((civ.x, civ.z));
            if mem.needs_work_order(inf, civ.id, obs.tick, 96) { out_cmds.push(PrioritizedCmd::garrison(obs.player_id, vec![inf.id], civ.id)); }
            return true;
        }
        let open_armor_danger = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(desired_spot.0, desired_spot.1, e.x, e.z) <= 54.0 * 54.0)
            || mem.recent_shell_shooters.iter().any(|&(sx, sz, _)| dist_sq(desired_spot.0, desired_spot.1, sx, sz) <= 54.0 * 54.0);
        let keep_lead_spotter = (is_sweeper_1 || is_sweeper_2) && forward_tanks.len() >= 2 && !recently_hit;
        if spot_for_tanks && open_armor_danger && !in_forest_stealth && !in_crops_stealth && !keep_lead_spotter {
            return false;
        }
    }
    claimed_forest.push(desired_spot);
    let (cd, tol, prio) = if spot_for_tanks { (72, 5.8, CommandPriority::ArmyMovement) } else { (56, 3.8, CommandPriority::TacticalMicro) };
    mem.push_move(obs, out_cmds, prio, inf, desired_spot.0, desired_spot.1, cd, tol);
    true
}

/// Handles per-infantry Fortify, Civilian garrisoning, AA intercept, and local combat orders.
#[allow(clippy::too_many_arguments)]
fn micro_line_infantry_unit(obs: &BotObservation<'_>, mem: &TacticalMemory, inf: &ObservedUnit, home_x: f32, home_z: f32, opp_x: f32, opp_z: f32, base_under_threat: bool, rush_defense_mode: bool, max_fortified: usize, fortified_count: &mut usize, garrison_candidates: &mut BTreeMap<u32, u8>, fortify_on: &mut Vec<u32>, garrison_batches: &mut BTreeMap<u32, Vec<u32>>, inf_attack_batches: &mut BTreeMap<u32, Vec<u32>>, attack_group: &mut Vec<u32>, staging_group: &mut Vec<u32>, out_cmds: &mut Vec<PrioritizedCmd>) {
    let is_attacker = mem.is_attacker(inf.id);
    let nearest_tank_d2 = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).map(|e| dist_sq(inf.x, inf.z, e.x, e.z)).min_by(f32::total_cmp);
    let nearest_enemy_d2 = obs.enemy_units.iter().map(|e| dist_sq(inf.x, inf.z, e.x, e.z)).min_by(f32::total_cmp);
    let blocking_build = mem.pending_build.is_some_and(|pb| { let (fx, fz) = pb.kind.footprint(); (inf.x - pb.x).abs() <= (fx as f32 * 0.5 + 1.5) && (inf.z - pb.z).abs() <= (fz as f32 * 0.5 + 1.5) });
    let has_weapon_target = obs.enemy_units.iter().any(|e| dist_sq(inf.x, inf.z, e.x, e.z) <= (if matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer) { 15.8_f32 } else { 30.8 }).powi(2))
        || obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(inf.x, inf.z, b.x, b.z) <= 30.5 * 30.5);
    let enemy_gun_pt = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).map(|e| (e.x, e.z))
        .chain(mem.recent_shell_shooters.iter().map(|&(sx, sz, _)| (sx, sz)))
        .min_by(|a, b| dist_sq(inf.x, inf.z, a.0, a.1).total_cmp(&dist_sq(inf.x, inf.z, b.0, b.1)));
    let screen_fortify_1v1 = enemy_gun_pt.is_some_and(|(ex, ez)| {
        let inf_de = dist_sq(inf.x, inf.z, ex, ez).sqrt();
        inf_de <= 53.5 && obs.my_units.iter().chain(obs.ally_units.iter()).any(|t| {
            t.kind == UnitKind::Tank && !t.is_docked() && dist_sq(inf.x, inf.z, t.x, t.z) < 24.5 * 24.5
                && inf_de <= dist_sq(t.x, t.z, ex, ez).sqrt() + 3.5
        })
    });

    if inf.is_fortified() || inf.is_fortifying() {
        if inf.is_fortified() && !blocking_build {
            if let Some(ht) = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter && dist_sq(inf.x, inf.z, e.x, e.z) <= 30.8 * 30.8).min_by(|a, b| a.hp.total_cmp(&b.hp)) {
                if mem.needs_attack_order(inf, ht.id, obs.tick, 24) { inf_attack_batches.entry(ht.id).or_default().push(inf.id); }
                return;
            }
        }
        let bldg_outranged = obs.my_buildings.iter().any(|b| b.kind.is_production() && (b.hp < b.max_hp * 0.96 || obs.enemy_units.iter().any(|e| !e.is_moving() && dist_sq(e.x, e.z, b.x, b.z) <= 36.5 * 36.5)));
        let out_of_range_siege = bldg_outranged && !inf.is_fortifying() && !has_weapon_target && !obs.enemy_units.iter().any(|e| e.is_moving() && dist_sq(inf.x, inf.z, e.x, e.z) <= 22.0 * 22.0);
        let close_base = obs.enemy_units.iter().any(|e| obs.my_buildings.iter().any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 28.0 * 28.0));
        let derrick_raided = !rush_defense_mode && obs.enemy_units.iter().any(|e| obs.oil_derricks.iter().any(|d| (d.team == obs.team_id || d.team == NEUTRAL_ID) && dist_sq(d.x, d.z, home_x, home_z) <= 105.0 * 105.0 && dist_sq(e.x, e.z, d.x, d.z) <= 29.0 * 29.0));
        let should_unfortify = blocking_build || out_of_range_siege || (derrick_raided && !has_weapon_target && !inf.is_fortifying())
            || (is_attacker && !rush_defense_mode && !close_base && !has_weapon_target && !screen_fortify_1v1 && !inf.is_fortifying())
            || (!rush_defense_mode && !base_under_threat && !has_weapon_target && !screen_fortify_1v1 && !inf.is_fortifying() && (has_complete_t2(obs) || dist_sq(inf.x, inf.z, home_x, home_z) >= 32.0 * 32.0));
        if !should_unfortify { return; }
        *fortified_count = fortified_count.saturating_sub(1);
    }

    if blocking_build {
        let (sx, sz) = mem.staging_point(obs, 11.0);
        mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, inf, sx, sz, if inf.is_fortified() { 56 } else { 18 }, 2.0);
        return;
    }
    if inf.is_fortified() || inf.is_fortifying() {
        if is_attacker { attack_group.push(inf.id); } else { staging_group.push(inf.id); }
        return;
    }

    let d_home2 = dist_sq(inf.x, inf.z, home_x, home_z);
    let not_rear_build = (inf.x - home_x) * (opp_x - home_x) + (inf.z - home_z) * (opp_z - home_z) >= -25.0 || d_home2 > 18.0 * 18.0;
    let rifles_on_us = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Infantry && dist_sq(inf.x, inf.z, e.x, e.z) < 16.5 * 16.5);
    let heavy_close_rifles = inf.hp < inf.max_hp * 0.72 && obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && dist_sq(inf.x, inf.z, e.x, e.z) < 15.0 * 15.0).count() >= 2;
    let tank_closing = (!rifles_on_us && nearest_tank_d2.is_some_and(|d2| d2 <= 30.5 * 30.5)) || (!heavy_close_rifles && screen_fortify_1v1);
    let heli_closing = !rifles_on_us && obs.enemy_units.iter().any(|e| e.kind == UnitKind::Helicopter && dist_sq(inf.x, inf.z, e.x, e.z) <= 30.6 * 30.6);
    let near_friendly_tank = obs.my_units.iter().chain(obs.ally_units.iter()).any(|t| t.kind == UnitKind::Tank && !t.is_docked() && dist_sq(inf.x, inf.z, t.x, t.z) < 26.0 * 26.0);
    let bldg_under_siege = obs.my_buildings.iter().any(|b| b.kind.is_production() && (b.hp < b.max_hp * 0.96 || obs.enemy_units.iter().any(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, b.x, b.z) <= 36.5 * 36.5)));
    let has_heavy_threat = nearest_tank_d2.is_some_and(|d2| d2 <= 54.0 * 54.0) || !mem.recent_shell_shooters.is_empty() || mem.enemy_has_active_air(obs.tick);
    let aa_umbrella_fort = mem.enemy_has_active_air(obs.tick) && !rifles_on_us && !inf.is_moving()
        && ((near_friendly_tank && obs.enemy_units.iter().any(|e| e.kind == UnitKind::Helicopter && dist_sq(inf.x, inf.z, e.x, e.z) <= 38.0 * 38.0))
            || (!is_attacker && d_home2 < 34.0 * 34.0 && obs.enemy_units.iter().any(|e| e.kind == UnitKind::Helicopter && dist_sq(home_x, home_z, e.x, e.z) <= 52.0 * 52.0)));
    let brace = !is_attacker && (has_heavy_threat || (near_friendly_tank && !bldg_under_siege)) && d_home2 < 56.0 * 56.0 && not_rear_build && !rifles_on_us && nearest_enemy_d2.is_some_and(|d2| (18.2 * 18.2..=38.0 * 38.0).contains(&d2));
    let rush_wall = !is_attacker && near_friendly_tank && !bldg_under_siege && rush_defense_mode && !rifles_on_us && not_rear_build && (9.2 * 9.2..=18.8 * 18.8).contains(&d_home2) && !inf.is_moving();
    let quick_aa = heli_closing && obs.civilian_buildings.iter().any(|c| garrison_candidates.get(&c.id).copied().unwrap_or(0) > 0 && dist_sq(inf.x, inf.z, c.x, c.z) <= 6.5 * 6.5);

    if !quick_aa && (tank_closing || heli_closing || aa_umbrella_fort || rush_wall || (brace && *fortified_count < max_fortified)) && mem.needs_fortify_order(inf, true, obs.tick) {
        fortify_on.push(inf.id); *fortified_count += 1; return;
    }
    let garr_r = if quick_aa { 6.5 } else if is_attacker { 22.0 } else { 42.0 };
    if quick_aa || !is_attacker || (obs.enemy_buildings.is_empty() && !inf.is_busy) {
        if let Some(civ) = obs.civilian_buildings.iter().filter(|c| garrison_candidates.get(&c.id).copied().unwrap_or(0) > 0 && dist_sq(inf.x, inf.z, c.x, c.z) < garr_r * garr_r).min_by(|a, b| dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))) {
            if mem.needs_work_order(inf, civ.id, obs.tick, 35) {
                if let Some(slots) = garrison_candidates.get_mut(&civ.id) { *slots = slots.saturating_sub(1); }
                garrison_batches.entry(civ.id).or_default().push(inf.id); return;
            }
        }
    }
    if let Some(ht) = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter && (30.6 * 30.6..=44.0 * 44.0).contains(&dist_sq(inf.x, inf.z, e.x, e.z))).min_by(|a, b| dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))) {
        let (rx, rz) = step_clamped(obs, inf.x, inf.z, ht.x - inf.x, ht.z - inf.z, 1.0, (dist_sq(ht.x, ht.z, inf.x, inf.z).sqrt().max(1.0) - 26.0).max(3.0), 6.0);
        let (ax, az) = obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6);
        mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, inf, ax, az, 18, 2.4); return;
    }

    if let Some(et) = obs.enemy_units.iter().filter(|e| {
        e.kind == UnitKind::Engineer && dist_sq(inf.x, inf.z, e.x, e.z) < 18.5 * 18.5
            && !obs.enemy_buildings.iter().any(|b| dist_sq(e.x, e.z, b.x, b.z) < 6.5 * 6.5 && obs.my_units.iter().chain(obs.ally_units.iter()).any(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, b.x, b.z) < 26.0 * 26.0))
    }).min_by(|a, b| dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))) {
        if mem.needs_attack_order(inf, et.id, obs.tick, 28) { inf_attack_batches.entry(et.id).or_default().push(inf.id); }
        return;
    }

    if let Some(eb) = obs.enemy_buildings.iter().find(|b| b.kind.is_production() && dist_sq(inf.x, inf.z, b.x, b.z) < 7.0 * 7.0 && obs.my_units.iter().chain(obs.ally_units.iter()).any(|a| matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter) && dist_sq(a.x, a.z, b.x, b.z) < 28.0 * 28.0)) {
        let (bx, bz) = siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 11.8, true);
        mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, inf, bx, bz, 20, 2.2);
        return;
    }

    let active_def_rifle = !is_attacker && (base_under_threat || rush_defense_mode || bldg_under_siege);
    if is_attacker || active_def_rifle {
        let armor_zone = nearest_tank_d2.is_some_and(|d2| d2 < 48.5 * 48.5) || !mem.recent_shell_shooters.is_empty();
        let chase_r = if active_def_rifle && !near_friendly_tank { 28.0_f32 } else { 21.5 };
        if let Some(fi) = obs.enemy_units.iter().filter(|e| {
            let d2 = dist_sq(inf.x, inf.z, e.x, e.z);
            let sieging_bldg = active_def_rifle && !near_friendly_tank && obs.my_buildings.iter().any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) <= 36.5 * 36.5);
            e.kind == UnitKind::Infantry && !e.is_garrisoned() && (d2 <= 16.0 * 16.0 || (!armor_zone && (!e.is_fortified() || sieging_bldg) && d2 < chase_r * chase_r))
        }).min_by(|a, b| {
            let sc = |e: &ObservedUnit| e.hp * 0.35 + dist_sq(inf.x, inf.z, e.x, e.z).sqrt() - if e.is_fortifying() { 11.0 } else if !e.is_fortified() { 5.0 } else { 0.0 };
            sc(a).total_cmp(&sc(b))
        }) {
            if mem.needs_attack_order(inf, fi.id, obs.tick, 22) { inf_attack_batches.entry(fi.id).or_default().push(inf.id); }
            return;
        }
    }
    if is_attacker && nearest_enemy_d2.is_none_or(|d2| d2 > 17.5 * 17.5) {
        if let Some(eb) = obs.enemy_buildings.iter().filter(|b| b.kind.is_production() && dist_sq(inf.x, inf.z, b.x, b.z) < 46.0 * 46.0 && !obs.my_units.iter().chain(obs.ally_units.iter()).any(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, b.x, b.z) < 47.5 * 47.5)).min_by(|a, b| dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))) {
            if dist_sq(inf.x, inf.z, eb.x, eb.z) <= 29.5 * 29.5 && not_rear_build && mem.needs_fortify_order(inf, true, obs.tick) { fortify_on.push(inf.id); *fortified_count += 1; }
            else if mem.needs_attack_order(inf, eb.id, obs.tick, 40) { inf_attack_batches.entry(eb.id).or_default().push(inf.id); }
            return;
        }
    }
    if is_attacker { attack_group.push(inf.id); } else { staging_group.push(inf.id); }
}

/// Moves remaining attacking and staging infantry groups in formation or screening wings.
#[allow(clippy::too_many_arguments)]
fn march_infantry_groups(obs: &BotObservation<'_>, mem: &TacticalMemory, infantry: &[ObservedUnit], attacking_tanks: &[ObservedUnit], attack_group: Vec<u32>, staging_group: Vec<u32>, home_x: f32, home_z: f32, base_under_threat: bool, claimed_forest: &[(f32, f32)], out_cmds: &mut Vec<PrioritizedCmd>) {
    if !attack_group.is_empty() {
        let mut attack_group = attack_group;
        let (obj_x, obj_z) = pick_ground_combat_target(obs, mem, !attacking_tanks.is_empty(), true);
        let enemy_air = mem.enemy_has_active_air(obs.tick);
        let vis_helis = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter).count();
        if vis_helis >= 2 && !attacking_tanks.is_empty() && attack_group.len() >= 6 {
            let t_ids: Vec<u32> = attacking_tanks.iter().map(|t| t.id).collect();
            let (tcx, tcz) = vanguard_tank_centroid(attacking_tanks, &t_ids, obj_x, obj_z, home_x, home_z);
            let rear_ids: Vec<u32> = attack_group.drain(0..2).collect();
            let back_ang = (home_z - tcz).atan2(home_x - tcx);
            let (rx, rz) = clamp_map(obs, tcx + back_ang.cos() * 5.0, tcz + back_ang.sin() * 5.0, 6.0);
            let (prx, prz) = obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6);
            let rf = mem.filter_stale_moves(infantry, rear_ids, prx, prz, obs.tick, |u| if u.is_fortified() { 58 } else { 36 }, 3.4);
            if !rf.is_empty() {
                out_cmds.push(PrioritizedCmd::move_or_form(CommandPriority::ArmyMovement, obs.player_id, rf.clone(), prx, prz, rf.len() >= 2, (obj_z - prz).atan2(obj_x - prx), 3.0));
            }
        }
        let near_eb = !attacking_tanks.is_empty() && obs.enemy_buildings.iter().any(|b| b.kind.is_production() && attacking_tanks.iter().any(|t| dist_sq(t.x, t.z, b.x, b.z) < 28.0 * 28.0));
        let is_screen_pt = !attacking_tanks.is_empty() && (enemy_air || !near_eb);
        let (tx, tz) = if is_screen_pt {
            let t_ids: Vec<u32> = attacking_tanks.iter().map(|t| t.id).collect();
            let (tcx, tcz) = vanguard_tank_centroid(attacking_tanks, &t_ids, obj_x, obj_z, home_x, home_z);
            let (da, slot) = team_role_info(obs);
            let screen_fan = if da >= 1 { if slot.is_multiple_of(2) { -0.22 } else { 0.22 } } else if obs.player_id.is_multiple_of(2) { 0.16 } else { -0.16 };
            let ang = (obj_z - tcz).atan2(obj_x - tcx) + screen_fan;
            let (mut lx, mut lz) = clamp_map(obs, tcx + ang.cos() * 9.5, tcz + ang.sin() * 9.5, 6.0);
            let vis_et = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count();
            if attacking_tanks.len() < vis_et * 2 + 2 {
                if let Some(et) = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && dist_sq(lx, lz, e.x, e.z) < 30.2 * 30.2).min_by(|a, b| dist_sq(lx, lz, a.x, a.z).total_cmp(&dist_sq(lx, lz, b.x, b.z))) {
                    (lx, lz) = step_clamped(obs, et.x, et.z, tcx - et.x, tcz - et.z, 0.5, 30.8, 6.0);
                }
            }
            obs.find_nearest_fair_passable(UnitKind::Infantry, lx, lz, 6)
        } else { (obj_x, obj_z) };
    let filtered = mem.filter_stale_moves(infantry, attack_group, tx, tz, obs.tick, |u| if u.is_fortified() { 58 } else { 40 }, 3.6);
    if !filtered.is_empty() {
        let (cx, cz) = unit_group_centroid(infantry, &filtered, home_x, home_z);
        let ((dx, dz), use_form) = ((tx - cx, tz - cz), filtered.len() >= 3 && !obs.enemy_units.is_empty());
        let d = (dx * dx + dz * dz).sqrt().max(1.0);
        let (fx, fz) = if use_form && !is_screen_pt && d > 13.0 && d < 36.0 {
            let (rx, rz) = clamp_map(obs, tx - (dx / d) * 11.8, tz - (dz / d) * 11.8, 5.0);
            obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6)
        } else { (tx, tz) };
        let face = if is_screen_pt { (obj_z - fz).atan2(obj_x - fx) } else { dz.atan2(dx) };
        out_cmds.push(PrioritizedCmd::move_or_form(CommandPriority::ArmyMovement, obs.player_id, filtered, fx, fz, use_form, face, 3.2));
    }
    }

    if !staging_group.is_empty() {
        let mut staging_group = staging_group;
        let (base_tx, base_tz) = pick_ground_combat_target(obs, mem, false, false);
        let staging_tanks: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && !mem.is_attacker(u.id)).collect();
        let vis_helis = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter).count();
        if vis_helis >= 2 && !staging_tanks.is_empty() && staging_group.len() >= 6 {
            let guard_ids: Vec<u32> = staging_group.drain(0..2).collect();
            let t_ids: Vec<u32> = staging_tanks.iter().map(|t| t.id).collect();
            let (tcx, tcz) = unit_group_centroid(&staging_tanks, &t_ids, home_x, home_z);
            let (rx, rz) = step_clamped(obs, tcx, tcz, home_x - tcx, home_z - tcz, 1.0, 5.0, 6.0);
            let (pgx, pgz) = obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6);
            let gf = mem.filter_stale_moves(infantry, guard_ids, pgx, pgz, obs.tick, |u| if u.is_fortified() { 58 } else { 40 }, 3.4);
            if !gf.is_empty() {
                out_cmds.push(PrioritizedCmd::move_or_form(CommandPriority::ArmyMovement, obs.player_id, gf.clone(), pgx, pgz, gf.len() >= 2, (tcx - pgx).atan2(tcz - pgz), 3.0));
            }
        }
        if !base_under_threat && attacking_tanks.is_empty() && staging_group.len() >= 3 {
            let sentry_id = staging_group.pop().unwrap();
            if let Some(sentry) = infantry.iter().find(|u| u.id == sentry_id) {
                let shroud_sh = (!obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank)).then(|| {
                    mem.recent_shell_shooters.iter().copied()
                        .filter(|&(sx, sz, _)| dist_sq(sx, sz, base_tx, base_tz) < 66.0 * 66.0)
                        .min_by(|a, b| dist_sq(a.0, a.1, base_tx, base_tz).total_cmp(&dist_sq(b.0, b.1, base_tx, base_tz)))
                }).flatten();
                let (sx, sz) = if let Some((sh_x, sh_z, _)) = shroud_sh {
                    let fan = ((((obs.tick / 90) as i32 + obs.player_id as i32) % 3) - 1) as f32 * 0.34;
                    let ang = (sh_z - base_tz).atan2(sh_x - base_tx) + fan;
                    clamp_map(obs, base_tx + ang.cos() * 17.5, base_tz + ang.sin() * 17.5, 7.0)
                } else {
                    let sec = (((obs.tick / 110) as usize) + (obs.player_id as usize * 3)) % 8;
                    let ang = (sec as f32) * (std::f32::consts::TAU / 8.0);
                    let (anc_x, anc_z) = if sec.is_multiple_of(2) { (base_tx, base_tz) } else { (home_x, home_z) };
                    clamp_map(obs, anc_x + ang.cos() * 25.0, anc_z + ang.sin() * 25.0, 7.0)
                };
                let (px, pz) = find_nearby_stealth_cover(obs, sx, sz, 11, claimed_forest).unwrap_or_else(|| obs.find_nearest_fair_passable(UnitKind::Infantry, sx, sz, 6));
                mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, sentry, px, pz, 48, 3.5);
            }
        }
        let (tx, tz) = if !base_under_threat { find_nearby_stealth_cover(obs, base_tx, base_tz, 9, claimed_forest).unwrap_or((base_tx, base_tz)) } else { (base_tx, base_tz) };
        let filtered = mem.filter_stale_moves(infantry, staging_group, tx, tz, obs.tick, |u| if u.is_fortified() { 58 } else { 52 }, 4.0);
        if !filtered.is_empty() {
            out_cmds.push(PrioritizedCmd::move_or_form(CommandPriority::ArmyMovement, obs.player_id, filtered.clone(), tx, tz, filtered.len() >= 3 && !base_under_threat, (tz - home_z).atan2(tx - home_x), 3.0));
        }
    }
}

/// Coordinates infantry scouting, stealth spotting, fortification, garrisoning, and formation movement.
pub fn micro_infantry(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out_cmds: &mut Vec<PrioritizedCmd>) {
    let (home_x, home_z) = mem.home(obs);
    let (opp_x, opp_z) = opp_base(obs, home_x, home_z);
    let has_t2 = has_complete_t2(obs);
    let base_under_threat = obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, home_x, home_z) < 52.0 * 52.0);
    let real_base_attack = obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, home_x, home_z) < 46.0 * 46.0).count() >= 2
        || obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && obs.my_buildings.iter().any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 32.0 * 32.0))
        || obs.my_buildings.iter().any(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.94);

    ungarrison_civilian_buildings(obs, mem, home_x, home_z, has_t2, real_base_attack, out_cmds);
    let infantry: Vec<ObservedUnit> = obs.my_units.iter().copied()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_garrisoned() && !u.is_docked() && !mem.airlift.locks_ground_unit(u.id, obs.tick))
        .collect();
    if infantry.is_empty() { return; }
    let attacking_tanks: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && mem.is_attacker(u.id)).collect();
    let opp_flank = assign_infantry_scouts(obs, mem, &infantry, &attacking_tanks, home_x, home_z, opp_x, opp_z, has_t2, real_base_attack);

    let rush_defense_mode = !has_t2 && (mem.enemy_rush_detected || base_under_threat);
    let (mut claimed_forest, mut garrison_candidates) = (Vec::new(), BTreeMap::<u32, u8>::new());
    for civ in &obs.civilian_buildings {
        let heli_near = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Helicopter && dist_sq(e.x, e.z, civ.x, civ.z) <= 34.0 * 34.0);
        if mem.enemy_rush_detected || (!heli_near && (!real_base_attack || dist_sq(civ.x, civ.z, home_x, home_z) > 24.0 * 24.0)) { continue; }
        if civ.hp > civ.max_hp * 0.42 && (civ.team == NEUTRAL_ID || civ.team == obs.team_id) && civ.garrison_count < civ.kind.garrison_capacity() {
            let slots = civ.kind.garrison_capacity().saturating_sub(civ.garrison_count).min(2u8.saturating_sub(civ.garrison_count.min(2)));
            if slots > 0 { garrison_candidates.insert(civ.id, slots); }
        }
    }

    let mut fortified_count = infantry.iter().filter(|u| u.is_fortified() || u.is_fortifying()).count();
    let def_inf_cnt = infantry.iter().filter(|u| !mem.is_attacker(u.id)).count();
    let max_fortified = if rush_defense_mode { def_inf_cnt.max(18) }
        else if def_inf_cnt >= 2 { ((def_inf_cnt as f32 * 0.75).ceil() as usize).clamp(3, 12) }
        else { ((infantry.len() as f32 * 0.60).round() as usize).clamp(2, 10) };

    let (mut attack_group, mut staging_group, mut fortify_on, mut hold_fire_on, mut hold_fire_off) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut garrison_batches, mut inf_attack_batches) = (BTreeMap::<u32, Vec<u32>>::new(), BTreeMap::<u32, Vec<u32>>::new());
    let has_tm = has_teammate(obs);

    for inf in &infantry {
        let inf_cell = obs.terrain.cell_at(inf.x.max(0.0) as u32, inf.z.max(0.0) as u32);
        let eligible_spotter = has_t2 && !real_base_attack && (Some(inf.id) == mem.spotter_id || Some(inf.id) == mem.picket_3_id || (Some(inf.id) == mem.sweeper_2_id && (has_tm || infantry.len() >= 4)));
        let pb_r = if has_tm { 3.9 } else { 3.7 };
        let free_aa_shot = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Helicopter && dist_sq(inf.x, inf.z, e.x, e.z) <= 30.6 * 30.6)
            && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(inf.x, inf.z, e.x, e.z) < 38.5 * 38.5)
            && mem.recent_shell_shooters.iter().all(|&(sx, sz, _)| dist_sq(inf.x, inf.z, sx, sz) >= 40.0 * 40.0);
        let want_hf = eligible_spotter && !free_aa_shot && !obs.enemy_units.iter().any(|e| dist_sq(inf.x, inf.z, e.x, e.z) < pb_r * pb_r);
        if mem.needs_hold_fire_order(inf, want_hf, obs.tick) { if want_hf { hold_fire_on.push(inf.id); } else { hold_fire_off.push(inf.id); } }
        if mem.dodge_artillery(obs, out_cmds, inf, home_x, home_z, 17.2, 19.5, 6.0) { continue; }
        if try_micro_scout_or_spotter(obs, mem, inf, inf_cell, &attacking_tanks, home_x, home_z, opp_x, opp_z, has_t2, real_base_attack, opp_flank, &mut claimed_forest, out_cmds) { continue; }
        micro_line_infantry_unit(obs, mem, inf, home_x, home_z, opp_x, opp_z, base_under_threat, rush_defense_mode, max_fortified, &mut fortified_count, &mut garrison_candidates, &mut fortify_on, &mut garrison_batches, &mut inf_attack_batches, &mut attack_group, &mut staging_group, out_cmds);
    }

    if !hold_fire_on.is_empty() { out_cmds.push(PrioritizedCmd::hold_fire(CommandPriority::TacticalMicro, obs.player_id, hold_fire_on, true)); }
    if !hold_fire_off.is_empty() { out_cmds.push(PrioritizedCmd::hold_fire(CommandPriority::CriticalSurvival, obs.player_id, hold_fire_off, false)); }
    if !fortify_on.is_empty() { out_cmds.push(PrioritizedCmd::fortify(obs.player_id, fortify_on)); }
    for (bid, uids) in garrison_batches { out_cmds.push(PrioritizedCmd::garrison(obs.player_id, uids, bid)); }
    for (tid, uids) in inf_attack_batches { out_cmds.push(PrioritizedCmd::attack(CommandPriority::TacticalMicro, obs.player_id, uids, tid, 0.0, 0.0)); }

    march_infantry_groups(obs, mem, &infantry, &attacking_tanks, attack_group, staging_group, home_x, home_z, base_under_threat, &claimed_forest, out_cmds);
}
