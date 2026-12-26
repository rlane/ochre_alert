//! Infantry micro: dual-flank Derrick scouts, Fortify/Forest ambush, AA, spotter, and siege.

use std::collections::BTreeMap;

use rts_sim::types::{BuildingKind, FowState, TerrainCell, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};
use super::genes::Params;
use super::geo::{find_stealth_cover_near, pick_ground_combat_target, siege_arc_point, unit_group_centroid, vanguard_tank_centroid};
use super::helpers::{
    civ_rad, clamp_pos, dist, dist_sq, has_complete, in_r, in_r_le, min_score, push_attack,
    push_attack_move, push_fortify, push_hold_fire, push_move, step_along, team_units, CmdVec,
};
use super::state::TacticalMemory;

/// Assign dual-flank Derrick scouts in both 1v1 and 2v2 so natural Derricks are uncovered early.
fn assign_infantry_scouts(obs: &BotObservation<'_>, mem: &mut TacticalMemory, infantry: &[ObservedUnit], rush_blocks: bool, target_nat_derricks: usize, max_derrick_tick: u32) {
    let is_free = |u: &&ObservedUnit, other: Option<u32>, ok_fort: bool, atk: &std::collections::BTreeSet<u32>| {
        other != Some(u.id) && (ok_fort || !u.is_fortified()) && !u.is_fortifying() && !atk.contains(&u.id)
    };
    if mem.scout_unit_id.is_none() && mem.intel.owned_derricks < target_nat_derricks && obs.tick < max_derrick_tick
        && !mem.intel.own_under_attack && !rush_blocks && (!mem.early_scout_sent || infantry.len() >= 2)
    {
        if let Some(c) = infantry.iter().find(|u| is_free(u, mem.scout_unit_id_2, false, &mem.committed_attackers))
            .or_else(|| (infantry.len() >= 3).then(|| infantry.iter().find(|u| is_free(u, mem.scout_unit_id_2, true, &mem.committed_attackers))).flatten())
        {
            mem.scout_unit_id = Some(c.id);
            if !mem.early_scout_sent { mem.scout_waypoint_idx = 0; mem.early_scout_sent = true; }
        }
    }
    if mem.scout_unit_id_2.is_none() && !mem.early_scout_2_sent && mem.intel.owned_derricks < target_nat_derricks
        && obs.tick < 3600 && !mem.intel.own_under_attack && !rush_blocks && infantry.len() >= 2
    {
        if let Some(c) = infantry.iter().find(|u| is_free(u, mem.scout_unit_id, false, &mem.committed_attackers)) {
            mem.scout_unit_id_2 = Some(c.id);
            mem.scout_waypoint_idx_2 = 0;
            mem.early_scout_2_sent = true;
        }
    }
}

/// Guide a dedicated Derrick scout along flank waypoints or release it when finished; returns true if handled.
#[allow(clippy::too_many_arguments)]
fn micro_derrick_scout(obs: &BotObservation<'_>, mem: &mut TacticalMemory, inf: &ObservedUnit, since: u32, is_s1: bool, is_s2: bool, has_fac: bool, rush_blocks: bool, target_nat_derricks: usize, max_derrick_tick: u32, hx: f32, hz: f32, ox: f32, oz: f32, hf_on: &mut Vec<u32>, hf_off: &mut Vec<u32>, out_cmds: &mut CmdVec) -> bool {
    let max_t = if is_s2 { 4200 } else { max_derrick_tick };
    let tanks_rolling = has_fac && (mem.intel.owned_derricks >= 3 || obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count() >= 4);
    if mem.intel.own_under_attack || rush_blocks || obs.tick > max_t || tanks_rolling || (mem.intel.owned_derricks >= target_nat_derricks && has_fac) {
        if is_s1 { mem.scout_unit_id = None; } else { mem.scout_unit_id_2 = None; }
        if inf.is_hold_fire() { hf_off.push(inf.id); }
        return false;
    }
    if !inf.is_hold_fire() && since >= 24 { hf_on.push(inf.id); }
    if let Some(ne) = min_score(obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && in_r(inf.x, inf.z, e.x, e.z, 17.5)), |e| dist_sq(inf.x, inf.z, e.x, e.z)) {
        if is_s1 { mem.scout_unit_id = None; } else { mem.scout_unit_id_2 = None; }
        if since >= 12 {
            let (rx, rz) = step_along(obs, inf.x, inf.z, hx - ne.x, hz - ne.z, 0.5, 16.0, 6.0);
            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6);
            push_move(out_cmds, CommandPriority::CriticalSurvival, obs.player_id, vec![inf.id], sx, sz);
        }
        return true;
    }
    let wps = mem.natural_scout_waypoints(obs, is_s2);
    let wp_idx = if is_s1 { &mut mem.scout_waypoint_idx } else { &mut mem.scout_waypoint_idx_2 };
    let lim = if is_s2 { 4 } else { wps.len() };
    while *wp_idx < lim
        && (in_r(inf.x, inf.z, wps[*wp_idx].0, wps[*wp_idx].1, 8.0)
            || (obs.fow_at(wps[*wp_idx].0, wps[*wp_idx].1) == FowState::Shroud && !in_r(inf.x, inf.z, wps[*wp_idx].0, wps[*wp_idx].1, 30.0)))
    {
        *wp_idx += 1;
    }
    let next_wp = if *wp_idx < lim {
        Some(wps[*wp_idx])
    } else if mem.intel.owned_derricks < target_nat_derricks {
        let mut best: Option<(f32, f32, f32)> = None;
        for iz in (16..obs.map_height as i32 - 16).step_by(16) {
            for ix in (16..obs.map_width as i32 - 16).step_by(16) {
                let (fx, fz) = (ix as f32 + 0.5, iz as f32 + 0.5);
                if obs.fow_at(fx, fz) != FowState::Unexplored { continue; }
                let (dh, do_) = (dist(hx, hz, fx, fz), dist(ox, oz, fx, fz));
                if dh < 30.0 || dh + 6.0 >= do_ || !obs.terrain.is_terrain_passable(UnitKind::Infantry, fx, fz) { continue; }
                let sc = dh * 0.45 + dist(inf.x, inf.z, fx, fz) * 0.55;
                if best.is_none_or(|b| sc < b.0) { best = Some((sc, fx, fz)); }
            }
        }
        best.map(|(_, x, z)| (x, z))
    } else { None };
    if let Some((sx, sz)) = next_wp {
        let en_route = inf.is_busy && mem.moved_near_recently(inf.id, sx, sz, 5.0);
        if (!inf.is_busy && since >= 18) || (!en_route && since >= 85) || since >= 165 {
            push_move(out_cmds, CommandPriority::ArmyMovement, obs.player_id, vec![inf.id], sx, sz);
        }
        true
    } else {
        if is_s1 { mem.scout_unit_id = None; } else { mem.scout_unit_id_2 = None; }
        false
    }
}

/// Handle forward spotting, blast-zone clearing, and Bazooka bunker/building siege for one Infantry.
#[allow(clippy::too_many_arguments)]
fn micro_infantry_support_and_siege(obs: &BotObservation<'_>, mem: &TacticalMemory, params: &Params, inf: &ObservedUnit, is_atk: bool, since: u32, near_en_d2: Option<f32>, spotter_side: Option<f32>, tank_centroid: Option<(f32, f32)>, hx: f32, hz: f32, fort_cnt: &mut usize, frt_tac: &mut Vec<u32>, atk_batches: &mut BTreeMap<u32, Vec<u32>>, blast_ids: &mut Vec<u32>, blast_tgt: &mut Option<(f32, f32)>, out_cmds: &mut CmdVec) -> bool {
    if let Some(side) = spotter_side {
        if let Some((tcx, tcz)) = tank_centroid {
            let (obj_x, obj_z) = if is_atk {
                pick_ground_combat_target(obs, mem, params, true, true)
            } else {
                min_score(
                    obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, tcx, tcz, 95.0)),
                    |e| dist_sq(e.x, e.z, tcx, tcz),
                )
                .map(|e| (e.x, e.z))
                .or_else(|| mem.recent_tank_shell_pos.filter(|&(sx, sz, t)| obs.tick.saturating_sub(t) <= 80 && in_r(sx, sz, tcx, tcz, 95.0)).map(|(sx, sz, _)| (sx, sz)))
                .unwrap_or_else(|| mem.mirrored_enemy_corner(obs))
            };
            let (dx, dz) = (obj_x - tcx, obj_z - tcz);
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            if d > 16.0 && d < 210.0 {
                let (fx, fz) = (dx / d, dz / d);
                // 20-26t ahead of Tanks + 27t Infantry vision = 47-53t vision for full >vision Tank cannon fire!
                let lead = if is_atk { (d - 22.0).clamp(19.0, 25.0) } else { (d - 24.0).clamp(20.0, 26.0) };
                let (rx, rz) = clamp_pos(obs, tcx + fx * lead - fz * side * 13.0, tcz + fz * lead + fx * side * 13.0, 6.0);
                // Snap stealth spotters into nearby Forest (3.2t detect) or Crops (12t detect) for hidden >vision Tank fire!
                let (sx, sz) = find_stealth_cover_near(obs, rx, rz, 16)
                    .unwrap_or_else(|| obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6));
                if !in_r_le(inf.x, inf.z, sx, sz, 7.5) && ((!inf.is_busy && since >= 28) || (since >= 70 && !mem.moved_near_recently(inf.id, sx, sz, 7.5))) {
                    push_move(out_cmds, CommandPriority::TacticalMicro, obs.player_id, vec![inf.id], sx, sz);
                }
                return true;
            }
        }
    }
    if let Some(eb) = obs.enemy_buildings.iter().find(|b| {
        b.kind.is_production() && in_r(inf.x, inf.z, b.x, b.z, 6.5)
            && team_units(obs).any(|a| matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter) && in_r(a.x, a.z, b.x, b.z, 28.0))
    }) {
        if since >= 22 {
            blast_ids.push(inf.id);
            if blast_tgt.is_none() { *blast_tgt = Some(siege_arc_point(obs, eb.x, eb.z, hx, hz, 11.5, true)); }
        }
        return true;
    }
    if !is_atk && !mem.contested_civ_buildings.is_empty() {
        if let Some(c) = min_score(obs.civilian_buildings.iter().filter(|c| c.team != obs.team_id && mem.contested_civ_buildings.contains_key(&c.id) && in_r(hx, hz, c.x, c.z, 46.0)), |c| dist_sq(inf.x, inf.z, c.x, c.z)) {
            let (r, d) = (civ_rad(c), dist(inf.x, inf.z, c.x, c.z));
            if d <= 26.5 + r && d >= 16.5 + r {
                if since >= 20 { frt_tac.push(inf.id); *fort_cnt += 1; }
            } else if (!inf.is_busy && since >= 24) || since >= 60 { atk_batches.entry(c.id).or_default().push(inf.id); }
            return true;
        }
    }
    if is_atk && near_en_d2.is_none_or(|d2| d2 > 18.0 * 18.0) {
        if let Some(eb) = min_score(obs.enemy_buildings.iter().filter(|b| {
            b.kind.is_production() && in_r(inf.x, inf.z, b.x, b.z, 52.0) && !team_units(obs).any(|a| a.kind == UnitKind::Tank && in_r(a.x, a.z, b.x, b.z, 52.0))
        }), |b| dist_sq(inf.x, inf.z, b.x, b.z)) {
            if in_r_le(inf.x, inf.z, eb.x, eb.z, 26.5) { frt_tac.push(inf.id); *fort_cnt += 1; }
            else if (!inf.is_busy && since >= 35) || since >= 80 { atk_batches.entry(eb.id).or_default().push(inf.id); }
            return true;
        }
    }
    false
}

/// Handle home cover positioning and anti-air step-in for one Infantry.
#[allow(clippy::too_many_arguments)]
fn micro_infantry_cover_and_aa(obs: &BotObservation<'_>, mem: &TacticalMemory, inf: &ObservedUnit, is_atk: bool, since: u32, in_cover: bool, raided_elsewhere: bool, near_en_d2: Option<f32>, forest_used: &mut [bool], out_cmds: &mut CmdVec) -> bool {
    if !is_atk && !in_cover && !raided_elsewhere && !mem.home_forest_spots.is_empty() && near_en_d2.is_none_or(|d2| d2 > 18.0 * 18.0) {
        if let Some((idx, &(fx, fz))) = min_score(mem.home_forest_spots.iter().enumerate().filter(|(i, _)| !forest_used[*i]), |(_, p)| dist_sq(inf.x, inf.z, p.0, p.1)) {
            forest_used[idx] = true;
            if (!inf.is_busy && since >= 20) || (since >= 60 && !mem.moved_near_recently(inf.id, fx, fz, 2.0)) {
                push_move(out_cmds, CommandPriority::TacticalMicro, obs.player_id, vec![inf.id], fx, fz);
            }
            return true;
        }
    }
    if let Some(ht) = min_score(obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter && !in_r_le(inf.x, inf.z, e.x, e.z, 27.5) && in_r(inf.x, inf.z, e.x, e.z, 42.0)), |e| dist_sq(inf.x, inf.z, e.x, e.z)) {
        if (!inf.is_busy && since >= 22) || since >= 55 {
            let (tx, tz) = step_along(obs, ht.x, ht.z, inf.x - ht.x, inf.z - ht.z, 1.0, 23.0, 5.0);
            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Infantry, tx, tz, 6);
            push_move(out_cmds, CommandPriority::TacticalMicro, obs.player_id, vec![inf.id], sx, sz);
        }
        return true;
    }
    false
}

/// Emit batched Infantry attack-move orders for attacking waves and staging screens.
#[allow(clippy::too_many_arguments)]
fn flush_infantry_movement(obs: &BotObservation<'_>, mem: &TacticalMemory, infantry: &[ObservedUnit], atk_grp: Vec<u32>, stg_grp: Vec<u32>, atk_tgt: (f32, f32), stg_tgt: (f32, f32), hx: f32, hz: f32, out_cmds: &mut CmdVec) {
    if !atk_grp.is_empty() {
        let (tx, tz) = atk_tgt;
        let (fx, fz) = if atk_grp.len() >= 2 && !obs.enemy_units.is_empty() {
            let (cx, cz) = unit_group_centroid(infantry, &atk_grp, hx, hz);
            let (dx, dz) = (tx - cx, tz - cz);
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let tank_near = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, tx, tz, 28.0));
            let standoff = if tank_near { 29.5 } else { 13.5 };
            if d > standoff + 1.5 && d < 42.0 {
                let (rx, rz) = clamp_pos(obs, tx - (dx / d) * standoff, tz - (dz / d) * standoff, 5.0);
                obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6)
            } else { (tx, tz) }
        } else { (tx, tz) };
        push_attack_move(out_cmds, CommandPriority::ArmyMovement, obs.player_id, atk_grp, fx, fz);
    }
    if !stg_grp.is_empty() {
        let (tx, tz) = stg_tgt;
        let (fx, fz) = if mem.intel.own_under_attack {
            let (dx, dz) = (tx - hx, tz - hz);
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let (rx, rz) = clamp_pos(obs, hx + (dx / d) * (d - 12.0).clamp(9.0, 17.0), hz + (dz / d) * (d - 12.0).clamp(9.0, 17.0), 5.0);
            obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6)
        } else { (tx, tz) };
        push_attack_move(out_cmds, CommandPriority::ArmyMovement, obs.player_id, stg_grp, fx, fz);
    }
}

pub fn micro_infantry(obs: &BotObservation<'_>, mem: &mut TacticalMemory, params: &Params, out_cmds: &mut CmdVec) {
    let ((hx, hz), has_fac) = (mem.home(obs), has_complete(obs, BuildingKind::Factory));
    let infantry: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Infantry && !u.is_garrisoned()).collect();
    if infantry.is_empty() { return; }

    let rush_blocks = !has_fac && mem.intel.enemy_rush_advancing;
    let (small_map, large_map) = (obs.map_width.min(obs.map_height) <= 210, obs.map_width.max(obs.map_height) >= 300);
    let target_nat_derricks = if large_map { 5 } else if small_map { 3 } else { 4 };
    let max_derrick_tick = if large_map { 10800 } else if small_map { 6600 } else { 8400 };
    assign_infantry_scouts(obs, mem, &infantry, rush_blocks, target_nat_derricks, max_derrick_tick);

    let field_tanks: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    let atk_tanks: Vec<ObservedUnit> = field_tanks.iter().copied().filter(|u| mem.is_attacker(u.id)).collect();
    let (ox, oz) = mem.mirrored_enemy_corner(obs);
    let active_tanks = if !atk_tanks.is_empty() { &atk_tanks } else { &field_tanks };
    // Deploy stealth pickets ahead of midfield as soon as Factory is up (even before 2 Tanks spawn!) so Tanks never roll out blind.
    let (cx_map, cz_map) = (obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5);
    let pre_tank_anchor = (has_fac && !mem.intel.own_under_attack && infantry.len() >= 3)
        .then(|| (hx + (cx_map - hx) * 0.58, hz + (cz_map - hz) * 0.58));
    let tank_centroid = (active_tanks.len() >= 2)
        .then(|| vanguard_tank_centroid(active_tanks, ox, oz))
        .flatten()
        .or(pre_tank_anchor);
    let spotter_ids: Vec<(u32, f32)> = tank_centroid.map_or_else(Vec::new, |(tcx, tcz)| {
        let heli_spot = obs.my_units.iter().any(|u| u.kind == UnitKind::Helicopter && in_r(u.x, u.z, tcx, tcz, 42.0));
        if heli_spot { return Vec::new(); }
        let want_atk = !atk_tanks.is_empty();
        let mobile_cnt = infantry.iter().filter(|u| !u.is_fortified() && !u.is_fortifying() && mem.scout_unit_id != Some(u.id) && mem.scout_unit_id_2 != Some(u.id)).count();
        let mut cands: Vec<&ObservedUnit> = infantry.iter()
            .filter(|u| (!want_atk || mem.is_attacker(u.id)) && !u.is_fortifying() && (mobile_cnt < 2 || !u.is_fortified())
                && mem.scout_unit_id != Some(u.id) && mem.scout_unit_id_2 != Some(u.id) && in_r(u.x, u.z, tcx, tcz, 90.0))
            .collect();
        // Prefer keeping existing HoldFire spotters sticky so HoldFire does not flicker and burn APM!
        cands.sort_by(|a, b| {
            let sa = dist(a.x, a.z, tcx, tcz) - if a.is_hold_fire() { 60.0 } else { 0.0 } + if a.is_fortified() { 18.0 } else { 0.0 };
            let sb = dist(b.x, b.z, tcx, tcz) - if b.is_hold_fire() { 60.0 } else { 0.0 } + if b.is_fortified() { 18.0 } else { 0.0 };
            sa.total_cmp(&sb)
        });
        let n_spot = if active_tanks.len() < 2 { 2 } else if infantry.len() >= 5 { 3 } else { 2 };
        let offsets = [0.0_f32, 1.0, -1.0];
        cands.into_iter().take(n_spot).enumerate().map(|(i, u)| (u.id, offsets[i])).collect()
    });

    let mut forest_used: Vec<bool> = mem.home_forest_spots.iter().map(|&(fx, fz)| infantry.iter().any(|u| in_r(u.x, u.z, fx, fz, 2.8))).collect();
    let mut fort_cnt = infantry.iter().filter(|u| u.is_fortified() || u.is_fortifying()).count();
    let pre_t2_rush = !has_fac && ((mem.intel.enemy_inf_rush && !mem.intel.rush_repelled) || mem.intel.enemy_inf_near_base >= 4);
    let max_fort = if pre_t2_rush { ((infantry.len() as f32 * 0.90).ceil() as usize).clamp(4, 16) }
        else if mem.intel.own_under_attack && mem.intel.enemy_has_air { ((infantry.len() as f32 * 0.85).ceil() as usize).clamp(3, 14) }
        else if mem.intel.own_under_attack { ((infantry.len() as f32 * 0.65).ceil() as usize).clamp(2, 10) }
        else { ((infantry.len() as f32 * 0.55).round() as usize).clamp(2, 8) };

    let (mut atk_grp, mut stg_grp, mut frt_urg, mut frt_tac, mut hf_on, mut hf_off) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut atk_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let (mut blast_ids, mut blast_tgt): (Vec<u32>, Option<(f32, f32)>) = (Vec::new(), None);
    let (stg_tgt, atk_tgt) = (pick_ground_combat_target(obs, mem, params, false, false), pick_ground_combat_target(obs, mem, params, false, true));
    let peaceful_stg = !mem.intel.own_under_attack && mem.ally_defend_ping.is_none() && mem.intel.enemy_capturing_derrick.is_none();

    for inf in &infantry {
        let (is_atk, since) = (mem.is_attacker(inf.id), mem.ticks_since_order(obs.tick, inf.id));
        let cell = obs.terrain.cell_at(inf.x as u32, inf.z as u32);
        let in_cover = matches!(cell, TerrainCell::Forest | TerrainCell::Crops);
        let near_tank_d2 = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).map(|e| dist_sq(inf.x, inf.z, e.x, e.z)).min_by(f32::total_cmp);
        let near_en_d2 = obs.enemy_units.iter().map(|e| dist_sq(inf.x, inf.z, e.x, e.z)).min_by(f32::total_cmp);

        let (is_s1, is_s2) = (mem.scout_unit_id == Some(inf.id), mem.scout_unit_id_2 == Some(inf.id));
        if (is_s1 || is_s2) && micro_derrick_scout(obs, mem, inf, since, is_s1, is_s2, has_fac, rush_blocks, target_nat_derricks, max_derrick_tick, hx, hz, ox, oz, &mut hf_on, &mut hf_off, out_cmds) {
            continue;
        }
        let is_spotter = spotter_ids.iter().any(|&(id, _)| id == inf.id);
        let aa_urg = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Helicopter && in_r_le(inf.x, inf.z, e.x, e.z, 28.0));
        let close_inf_threat = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Infantry && in_r(inf.x, inf.z, e.x, e.z, 13.0));
        // Enable HoldFire ONCE on dedicated stealth spotters with long hysteresis so HF never spams APM.
        let want_stealth = is_spotter && has_fac && !mem.intel.own_under_attack && !aa_urg && !close_inf_threat;
        let must_fire = aa_urg || mem.intel.own_under_attack || (close_inf_threat && !in_cover);
        if want_stealth && !inf.is_hold_fire() && since >= 80 { hf_on.push(inf.id); }
        else if must_fire && inf.is_hold_fire() && (aa_urg || since >= 48) { hf_off.push(inf.id); }

        if inf.is_fortified() || inf.is_fortifying() {
            let regroup_fwd = !is_atk && obs.tick < mem.regroup_until_tick && !in_r(inf.x, inf.z, hx, hz, 52.0);
            let in_range = !regroup_fwd && (obs.enemy_units.iter().any(|e| in_r(inf.x, inf.z, e.x, e.z, if matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter) { 38.0 } else { 16.5 }))
                || (is_atk && obs.enemy_buildings.iter().any(|b| b.kind.is_production() && in_r(inf.x, inf.z, b.x, b.z, 28.0)))
                || obs.civilian_buildings.iter().any(|c| c.team != obs.team_id && mem.contested_civ_buildings.contains_key(&c.id) && in_r(inf.x, inf.z, c.x, c.z, 28.0 + civ_rad(c))));
            let raided_oor = (mem.intel.own_under_attack || !mem.bldg_under_fire_until.is_empty()) && !in_range;
            let on_post = in_r(inf.x, inf.z, stg_tgt.0, stg_tgt.1, 22.0) || in_cover;
            if in_range || (!is_spotter && !is_atk && !regroup_fwd && on_post && !mem.intel.ally_under_attack && !raided_oor) { continue; }
            fort_cnt = fort_cnt.saturating_sub(1);
        }
        // Dedicated stealth spotters never fortify-loop on open ground; non-spotter Infantry fortify at 33.5t vs Tanks!
        let at_urg = !is_spotter && near_tank_d2.is_some_and(|d2| d2 <= 33.5 * 33.5) && (!is_atk || fort_cnt < ((infantry.len() * 3) / 4).max(2));
        if aa_urg || at_urg {
            if since >= 20 { frt_urg.push(inf.id); fort_cnt += 1; }
            continue;
        }

        let swarm = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && in_r(inf.x, inf.z, e.x, e.z, 15.5)).count() >= 4;
        let raided_elsewhere = (mem.intel.own_under_attack || !mem.bldg_under_fire_until.is_empty()) && near_en_d2.is_none_or(|d2| d2 > 16.5 * 16.5);
        let at_post = in_r(inf.x, inf.z, stg_tgt.0, stg_tgt.1, 20.0) || in_r(inf.x, inf.z, hx, hz, 32.0);
        let want_fort = !is_atk && !is_spotter && at_post && !raided_elsewhere && (
            (in_cover && !inf.is_moving())
            || (!swarm && (near_en_d2.is_some_and(|d2| d2 <= 16.5 * 16.5) || (pre_t2_rush && !inf.is_moving() && !in_r(inf.x, inf.z, hx, hz, 6.5))))
            || (!swarm && !inf.is_moving() && fort_cnt < 6 && in_r(inf.x, inf.z, stg_tgt.0, stg_tgt.1, 20.0))
        );
        if want_fort && fort_cnt < max_fort && since >= 24 { frt_tac.push(inf.id); fort_cnt += 1; continue; }

        let mid_staged = has_fac && !in_r(hx, hz, stg_tgt.0, stg_tgt.1, 35.0);
        if !mid_staged && micro_infantry_cover_and_aa(obs, mem, inf, is_atk, since, in_cover, raided_elsewhere, near_en_d2, &mut forest_used, out_cmds) {
            continue;
        }
        let spotter_side = spotter_ids.iter().find(|&&(id, _)| id == inf.id).map(|&(_, s)| s);
        if micro_infantry_support_and_siege(obs, mem, params, inf, is_atk, since, near_en_d2, spotter_side, tank_centroid, hx, hz, &mut fort_cnt, &mut frt_tac, &mut atk_batches, &mut blast_ids, &mut blast_tgt, out_cmds) {
            continue;
        }
        if is_atk {
            let marching = inf.is_moving() && mem.moved_near_recently(inf.id, atk_tgt.0, atk_tgt.1, 10.0);
            if (!inf.is_busy && since >= 36) || (!marching && since >= 110) || since >= 170 { atk_grp.push(inf.id); }
        } else {
            let parked = peaceful_stg && !inf.is_moving() && in_r_le(inf.x, inf.z, stg_tgt.0, stg_tgt.1, 18.0);
            if !parked && ((!inf.is_busy && since >= 50) || since >= 140) { stg_grp.push(inf.id); }
        }
    }

    if !frt_urg.is_empty() { push_fortify(out_cmds, CommandPriority::CriticalSurvival, obs.player_id, frt_urg); }
    if !frt_tac.is_empty() { push_fortify(out_cmds, CommandPriority::TacticalMicro, obs.player_id, frt_tac); }
    if !hf_on.is_empty() { push_hold_fire(out_cmds, CommandPriority::TacticalMicro, obs.player_id, hf_on, true); }
    if !hf_off.is_empty() { push_hold_fire(out_cmds, CommandPriority::CriticalSurvival, obs.player_id, hf_off, false); }
    for (tid, uids) in atk_batches { push_attack(out_cmds, CommandPriority::TacticalMicro, obs.player_id, uids, tid); }
    if !blast_ids.is_empty() { if let Some((bx, bz)) = blast_tgt { push_move(out_cmds, CommandPriority::TacticalMicro, obs.player_id, blast_ids, bx, bz); } }
    flush_infantry_movement(obs, mem, &infantry, atk_grp, stg_grp, atk_tgt, stg_tgt, hx, hz, out_cmds);
}
