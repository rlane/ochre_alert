//! Tank formation maneuver: multi-bridge flanking, Spotter pacing leash, 2v2 wing offsets, and staging.

use rts_sim::types::{FowState, UnitKind};
use rts_sim::vars::DefaultStats;
use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::memory::TacticalMemory;
use super::orders::PrioritizedCmd;
use super::placement::team_role_info;
use super::plans::Playbook;
use super::recon::{clamp_map, dist_sq, has_teammate, opp_base, pick_ground_combat_target, step_clamped, unit_group_centroid, vanguard_tank_centroid};

/// Splits a flanking detachment across an unguarded alternate bridge when the primary crossing is contested.
#[allow(clippy::too_many_arguments)]
fn try_flank_alternate_bridge(obs: &BotObservation<'_>, mem: &TacticalMemory, tanks: &[ObservedUnit], remaining_attack_ids: &mut Vec<u32>, raw_tx: f32, raw_tz: f32, home_x: f32, home_z: f32, out_cmds: &mut Vec<PrioritizedCmd>) {
    if obs.terrain.bridges.len() < 2 || remaining_attack_ids.len() < 4 { return; }
    let (vcx, vcz) = vanguard_tank_centroid(tanks, remaining_attack_ids, raw_tx, raw_tz, home_x, home_z);
    let br_mid = |b: &rts_sim::map_features::BridgeSpan| ((b.x0 + b.x1) * 0.5, (b.z0 + b.z1) * 0.5);
    let Some(pbr) = obs.terrain.bridges.iter().min_by(|a, b| {
        let ((ax, az), (bx, bz)) = (br_mid(a), br_mid(b));
        (dist_sq(ax, az, vcx, vcz).sqrt() + dist_sq(ax, az, raw_tx, raw_tz).sqrt()).total_cmp(&(dist_sq(bx, bz, vcx, vcz).sqrt() + dist_sq(bx, bz, raw_tx, raw_tz).sqrt()))
    }) else { return; };
    let (pmx, pmz) = br_mid(pbr);
    let contested = dist_sq(vcx, vcz, pmx, pmz) < 58.0 * 58.0
        && (obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, pmx, pmz) < 38.0 * 38.0)
            || obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && e.is_fortified() && dist_sq(e.x, e.z, pmx, pmz) < 34.0 * 34.0).count() >= 2);
    if !contested { return; }
    let flank_count = if remaining_attack_ids.len() >= 6 { (remaining_attack_ids.len() / 3).clamp(2, 4) } else { 2 };
    let Some(abr) = obs.terrain.bridges.iter()
        .filter(|br| { let (bx, bz) = br_mid(br); dist_sq(bx, bz, pmx, pmz) > 28.0 * 28.0 && dist_sq(bx, bz, vcx, vcz) < 66.0 * 66.0 && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, bx, bz) < 34.0 * 34.0) })
        .min_by(|a, b| {
            let ((ax, az), (bx, bz)) = (br_mid(a), br_mid(b));
            (dist_sq(ax, az, vcx, vcz).sqrt() + dist_sq(ax, az, raw_tx, raw_tz).sqrt() * 0.7).total_cmp(&(dist_sq(bx, bz, vcx, vcz).sqrt() + dist_sq(bx, bz, raw_tx, raw_tz).sqrt() * 0.7))
        }) else { return; };
    let (amx, amz) = br_mid(abr);
    remaining_attack_ids.sort_by(|&ia, &ib| {
        let (ta, tb) = (tanks.iter().find(|t| t.id == ia).unwrap(), tanks.iter().find(|t| t.id == ib).unwrap());
        dist_sq(ta.x, ta.z, amx, amz).total_cmp(&dist_sq(tb.x, tb.z, amx, amz))
    });
    let flank_ids: Vec<u32> = remaining_attack_ids.drain(0..flank_count).collect();
    let (fcx, fcz) = unit_group_centroid(tanks, &flank_ids, home_x, home_z);
    let (flank_tx, flank_tz) = if dist_sq(fcx, fcz, amx, amz) > 22.0 * 22.0 && dist_sq(fcx, fcz, raw_tx, raw_tz) > dist_sq(amx, amz, raw_tx, raw_tz) {
        let (rx, rz) = step_clamped(obs, amx, amz, raw_tx - amx, raw_tz - amz, 1.0, 14.0, 5.0);
        obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 8)
    } else { (raw_tx, raw_tz) };
    let flank_filtered = mem.filter_stale_moves(tanks, flank_ids, flank_tx, flank_tz, obs.tick, |_| 34, 3.5);
    if !flank_filtered.is_empty() {
        out_cmds.push(PrioritizedCmd::formation_move(CommandPriority::ArmyMovement, obs.player_id, flank_filtered, flank_tx, flank_tz, (flank_tz - fcz).atan2(flank_tx - fcx), 4.8));
    }
}

/// Splits a synchronized 40% 1v1 flank wing at `~48 deg` separation once 9+ Tanks close within mutual cannon range.
#[allow(clippy::too_many_arguments)]
fn try_split_1v1_flank_wing(obs: &BotObservation<'_>, mem: &TacticalMemory, tanks: &[ObservedUnit], vanguard_ids: &mut Vec<u32>, tx: f32, tz: f32, tcx: f32, tcz: f32, d_tank_obj: f32, line_standoff: f32, enemy_in_engagement: bool, fx: &mut f32, fz: &mut f32, facing: &mut f32, out_cmds: &mut Vec<PrioritizedCmd>) {
    let wing_cnt = (vanguard_ids.len() * 2 / 5).clamp(3, 8);
    let flank_sign = if mem.spotter_flank_sign != 0 { mem.spotter_flank_sign as f32 } else if obs.player_id.is_multiple_of(2) { 1.0 } else { -1.0 };
    let base_back_ang = (tcz - tz).atan2(tcx - tx);
    let (wing_ang, main_ang) = (base_back_ang + flank_sign * 0.62, base_back_ang - flank_sign * 0.30);
    let wing_r = d_tank_obj.min(line_standoff).max(34.5_f32.min(line_standoff));
    let (raw_wx, raw_wz) = clamp_map(obs, tx + wing_ang.cos() * wing_r, tz + wing_ang.sin() * wing_r, 5.0);
    let (pwx, pwz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_wx, raw_wz, 6);
    let clear_lane = |ax: f32, az: f32, bx: f32, bz: f32| (1..=4).all(|k| {
        let f = k as f32 * 0.2;
        obs.terrain.is_terrain_passable(UnitKind::Tank, ax + (bx - ax) * f, az + (bz - az) * f)
    });
    if obs.is_fair_passable(UnitKind::Tank, pwx, pwz) && dist_sq(pwx, pwz, *fx, *fz) >= 18.0 * 18.0 && clear_lane(tcx, tcz, pwx, pwz) && clear_lane(*fx, *fz, pwx, pwz) {
        vanguard_ids.sort_by(|&ia, &ib| {
            let (ta, tb) = (tanks.iter().find(|t| t.id == ia).unwrap(), tanks.iter().find(|t| t.id == ib).unwrap());
            dist_sq(ta.x, ta.z, pwx, pwz).total_cmp(&dist_sq(tb.x, tb.z, pwx, pwz))
        });
        let wing_ids: Vec<u32> = vanguard_ids.drain(0..wing_cnt).collect();
        let (raw_mx, raw_mz) = clamp_map(obs, tx + main_ang.cos() * wing_r, tz + main_ang.sin() * wing_r, 5.0);
        let (pmx, pmz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_mx, raw_mz, 6);
        if obs.is_fair_passable(UnitKind::Tank, pmx, pmz) {
            (*fx, *fz) = (pmx, pmz);
            *facing = (tz - *fz).atan2(tx - *fx);
        }
        let wf = mem.filter_stale_moves(tanks, wing_ids, pwx, pwz, obs.tick, |_| if enemy_in_engagement { 50 } else { 36 }, 4.6);
        if !wf.is_empty() {
            out_cmds.push(PrioritizedCmd::formation_move(CommandPriority::ArmyMovement, obs.player_id, wf, pwx, pwz, (tz - pwz).atan2(tx - pwx), 4.8));
        }
    }
}

/// Advances committed attacking Tanks in formation with spotter pacing, standoff concaves, and 2v2 wing offsets.
#[allow(clippy::too_many_arguments)]
pub fn march_attack_tanks(obs: &BotObservation<'_>, mem: &TacticalMemory, tanks: &[ObservedUnit], team_tanks: &[ObservedUnit], mut remaining_attack_ids: Vec<u32>, home_x: f32, home_z: f32, out_cmds: &mut Vec<PrioritizedCmd>) {
    let (raw_tx, raw_tz) = pick_ground_combat_target(obs, mem, true, true);
    try_flank_alternate_bridge(obs, mem, tanks, &mut remaining_attack_ids, raw_tx, raw_tz, home_x, home_z, out_cmds);

    let lead_tank = remaining_attack_ids.iter().filter_map(|&id| tanks.iter().find(|t| t.id == id)).min_by(|a, b| dist_sq(a.x, a.z, raw_tx, raw_tz).total_cmp(&dist_sq(b.x, b.z, raw_tx, raw_tz))).copied();
    let (mut vanguard_ids, mut reinforcing_ids) = (Vec::new(), Vec::new());
    if let Some(lead) = lead_tank {
        for id in remaining_attack_ids {
            if let Some(t) = tanks.iter().find(|u| u.id == id) {
                if dist_sq(t.x, t.z, lead.x, lead.z) <= 34.0 * 34.0 { vanguard_ids.push(id); } else { reinforcing_ids.push(id); }
            }
        }
    }

    let (tcx, tcz) = unit_group_centroid(tanks, &vanguard_ids, home_x, home_z);
    let enemy_in_engagement = obs.enemy_units.iter().any(|e| !e.kind.is_air() && dist_sq(tcx, tcz, e.x, e.z) < 49.5 * 49.5)
        || mem.recent_shell_shooters.iter().any(|&(sx, sz, _)| dist_sq(tcx, tcz, sx, sz) < 51.0 * 51.0);
    let (vis_et, vis_fort) = (obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count(), obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && e.is_fortified()).count());
    let obj_visible = obs.fow_at(raw_tx, raw_tz) == FowState::Visible
        || obs.enemy_buildings.iter().any(|b| b.kind.is_production() && obs.fow_at(b.x, b.z) == FowState::Visible && dist_sq(b.x, b.z, raw_tx, raw_tz) < 36.0 * 36.0);
    let overwhelming_push = obj_visible && mem.recent_shell_shooters.is_empty() && team_tanks.len() >= mem.recent_enemy_tanks + 3
        && ((team_tanks.len() >= 5 && vis_et == 0 && vis_fort <= team_tanks.len()) || (team_tanks.len() >= 7 && team_tanks.len() >= vis_et * 2 + 2));

    let lead_inf_d = obs.my_units.iter()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_garrisoned() && (mem.is_attacker(u.id) || Some(u.id) == mem.spotter_id || Some(u.id) == mem.sweeper_2_id || Some(u.id) == mem.picket_3_id) && Some(u.id) != mem.observer_id && dist_sq(u.x, u.z, tcx, tcz) < 68.0 * 68.0)
        .map(|u| dist_sq(u.x, u.z, raw_tx, raw_tz).sqrt())
        .min_by(f32::total_cmp);
    let ally_fwd: Vec<&ObservedUnit> = obs.ally_units.iter().filter(|a| a.kind == UnitKind::Tank && !a.is_docked() && dist_sq(a.x, a.z, home_x, home_z) > 52.0 * 52.0).collect();
    let d_tank_obj = dist_sq(tcx, tcz, raw_tx, raw_tz).sqrt();
    let ally_lagging = ally_fwd.len() >= 4 && (ally_fwd.iter().map(|a| dist_sq(a.x, a.z, raw_tx, raw_tz).sqrt()).sum::<f32>() / ally_fwd.len() as f32) > d_tank_obj + 19.0;
    let column_split = reinforcing_ids.len() >= 2 && reinforcing_ids.len() * 4 >= vanguard_ids.len() + reinforcing_ids.len();
    let skip_inf_leash = mem.playbook == Playbook::Foreclose && vis_fort < 4;
    let (tx, tz) = if !overwhelming_push && !enemy_in_engagement && d_tank_obj > 50.0 && (column_split || ally_lagging) {
        let (lx, lz) = step_clamped(obs, tcx, tcz, raw_tx - tcx, raw_tz - tcz, 1.0, 6.5, 5.0);
        obs.find_nearest_fair_passable(UnitKind::Tank, lx, lz, 8)
    } else if !skip_inf_leash && !overwhelming_push && !enemy_in_engagement && d_tank_obj > 36.0 && lead_inf_d.is_some_and(|di| di > d_tank_obj + 1.5) {
        let di = lead_inf_d.unwrap();
        let (lx, lz) = step_clamped(obs, tcx, tcz, raw_tx - tcx, raw_tz - tcz, 1.0, (d_tank_obj - (di - 4.5)).clamp(2.0, 8.5), 5.0);
        obs.find_nearest_fair_passable(UnitKind::Tank, lx, lz, 8)
    } else { (raw_tx, raw_tz) };

    let visible_ground_enemy = obs.enemy_units.iter().any(|e| !e.kind.is_air());
    let have_spotter = obs.my_units.iter().chain(obs.ally_units.iter()).any(|u| u.kind != UnitKind::Tank && !u.is_docked() && dist_sq(u.x, u.z, tx, tz) <= (u.kind.vision_radius() - 0.5).powi(2));
    let line_standoff = if have_spotter {
        if vis_fort >= 4 { 43.8 } else { 41.8 }
    } else if obs.fow_at(tx, tz) == FowState::Visible { 37.5 } else { 28.5 };
    let (mut fx, mut fz, facing) = if obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(tx, tz, b.x, b.z) <= 45.0 * 45.0) {
        let ang = obs.enemy_buildings.iter().filter(|b| b.kind.is_production()).min_by(|a, b| dist_sq(tx, tz, a.x, a.z).total_cmp(&dist_sq(tx, tz, b.x, b.z))).map(|b| (b.z - tz).atan2(b.x - tx)).unwrap_or_else(|| (tz - tcz).atan2(tx - tcx));
        (tx, tz, ang)
    } else if visible_ground_enemy {
        let (dx, dz) = (tx - tcx, tz - tcz);
        let (d, ang) = ((dx * dx + dz * dz).sqrt().max(1.0), dz.atan2(dx));
        if d < 68.0 {
            let min_hold = 33.5_f32.min(line_standoff);
            let hold_r = if overwhelming_push { 26.0_f32.min(d) } else { d.min(line_standoff).max(min_hold) };
            let mut chosen = None;
            for extra_r in [0.0_f32, 3.5, 7.0] {
                let (rx, rz) = clamp_map(obs, tx - (dx / d) * (hold_r + extra_r), tz - (dz / d) * (hold_r + extra_r), 5.0);
                let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 6);
                if overwhelming_push || !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Infantry && (e.is_fortified() || (!e.is_moving() && !e.is_fortifying())) && dist_sq(px, pz, e.x, e.z) < 32.4 * 32.4) { chosen = Some((px, pz)); break; }
                if chosen.is_none() { chosen = Some((px, pz)); }
            }
            let (px, pz) = chosen.unwrap_or((tx, tz));
            (px, pz, ang)
        } else { (tx, tz, ang) }
    } else { (tx, tz, (tz - tcz).atan2(tx - tcx)) };

    let (distinct_allies, team_slot) = team_role_info(obs);
    let mut facing = facing;
    if distinct_allies >= 1 && obs.ally_units.iter().any(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, fx, fz) < 68.0 * 68.0) {
        let wing_side = if team_slot.is_multiple_of(2) { -1.0 } else { 1.0 };
        let (wx, wz) = clamp_map(obs, fx - facing.sin() * wing_side * 16.5, fz + facing.cos() * wing_side * 16.5, 5.0);
        let (pwx, pwz) = obs.find_nearest_fair_passable(UnitKind::Tank, wx, wz, 6);
        if obs.is_fair_passable(UnitKind::Tank, pwx, pwz) {
            (fx, fz) = (pwx, pwz);
            if visible_ground_enemy && dist_sq(tx, tz, fx, fz) > 12.0 * 12.0 { facing = (tz - fz).atan2(tx - fx); }
        }
    } else if distinct_allies == 0 && vanguard_ids.len() >= 8 && (visible_ground_enemy || !mem.recent_shell_shooters.is_empty() || d_tank_obj < 76.0) && d_tank_obj < 78.0 && !overwhelming_push
        && !obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(tx, tz, b.x, b.z) <= 45.0 * 45.0)
    {
        try_split_1v1_flank_wing(obs, mem, tanks, &mut vanguard_ids, tx, tz, tcx, tcz, d_tank_obj, line_standoff, enemy_in_engagement, &mut fx, &mut fz, &mut facing, out_cmds);
    }

    let (cd, tol) = if enemy_in_engagement { (52, 5.2) } else { (38, 3.8) };
    let filtered = mem.filter_stale_moves(tanks, vanguard_ids, fx, fz, obs.tick, |_| cd, tol);
    if !filtered.is_empty() {
        let sp = if visible_ground_enemy { if filtered.len() >= 10 { 5.8 } else { 5.3 } } else { 4.5 };
        let use_form = filtered.len() >= 2 || visible_ground_enemy || !mem.recent_shell_shooters.is_empty();
        out_cmds.push(PrioritizedCmd::move_or_form(CommandPriority::ArmyMovement, obs.player_id, filtered.clone(), fx, fz, use_form, facing, sp));
    }
    if !reinforcing_ids.is_empty() {
        let r_filtered = mem.filter_stale_moves(tanks, reinforcing_ids, tcx, tcz, obs.tick, |_| 46, 5.8);
        if !r_filtered.is_empty() {
            let (rcx, rcz) = unit_group_centroid(tanks, &r_filtered, home_x, home_z);
            out_cmds.push(PrioritizedCmd::formation_move(CommandPriority::ArmyMovement, obs.player_id, r_filtered, tcx, tcz, (tcz - rcz).atan2(tcx - rcx), 4.6));
        }
    }
}

/// Holds staging Tanks with front-armor discipline, stepping out of blind shroud fire and refusing 2-front pincers.
pub fn march_staging_tanks(obs: &BotObservation<'_>, mem: &TacticalMemory, tanks: &[ObservedUnit], staging_tanks: Vec<u32>, home_x: f32, home_z: f32, out_cmds: &mut Vec<PrioritizedCmd>) {
    let has_tm = has_teammate(obs);
    let (mut hold_ids, mut under_fire_ids) = (Vec::new(), Vec::new());
    let no_vis_et = !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank);
    let shroud_outguns = no_vis_et && !mem.recent_shell_shooters.is_empty();
    for id in staging_tanks {
        let exposed = tanks.iter().find(|t| t.id == id).is_some_and(|t| {
            let close_vis_charge = obs.tick < mem.regroup_until_tick && obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(t.x, t.z, e.x, e.z) < 25.0 * 25.0);
            if close_vis_charge { return false; }
            let unseen_hit = obs.tick >= mem.regroup_until_tick && mem.last_hit_tick.get(&t.id).is_some_and(|&ht| obs.tick.saturating_sub(ht) <= 64)
                && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(t.x, t.z, e.x, e.z) < 49.5 * 49.5);
            dist_sq(t.x, t.z, home_x, home_z) > 36.0 * 36.0
                && (unseen_hit
                    || (obs.tick < mem.regroup_until_tick && obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(t.x, t.z, e.x, e.z) < 51.5 * 51.5))
                    || ((obs.tick < mem.regroup_until_tick || shroud_outguns) && mem.recent_shell_shooters.iter().any(|&(sx, sz, _)| {
                        let sr = (super::recon::cannon_range_at(obs, sx, sz) + 3.0).max(51.5);
                        dist_sq(t.x, t.z, sx, sz) < sr * sr
                    })))
        });
        if exposed { under_fire_ids.push(id); } else { hold_ids.push(id); }
    }
    if !under_fire_ids.is_empty() {
        let (rcx, rcz) = unit_group_centroid(tanks, &under_fire_ids, home_x, home_z);
        let (ox, oz) = opp_base(obs, home_x, home_z);
        let (ex, ez) = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).map(|e| (e.x, e.z))
            .chain(mem.recent_shell_shooters.iter().map(|&(sx, sz, _)| (sx, sz)))
            .min_by(|a, b| dist_sq(rcx, rcz, a.0, a.1).total_cmp(&dist_sq(rcx, rcz, b.0, b.1)))
            .unwrap_or((ox, oz));
        let (rx, rz) = step_clamped(obs, rcx, rcz, (rcx - ex) * 0.86 + (home_x - rcx) * 0.14, (rcz - ez) * 0.86 + (home_z - rcz) * 0.14, 1.0, 9.4, 5.0);
        let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 3);
        let filtered = mem.filter_stale_moves(tanks, under_fire_ids, px, pz, obs.tick, |_| 16, 2.5);
        if !filtered.is_empty() {
            out_cmds.push(PrioritizedCmd::formation_move(CommandPriority::TacticalMicro, obs.player_id, filtered, px, pz, (ez - pz).atan2(ex - px), 4.8));
        }
    }
    if !hold_ids.is_empty() {
        let ((mut tx, mut tz), (ox, oz)) = (pick_ground_combat_target(obs, mem, true, false), opp_base(obs, home_x, home_z));
        let threats: Vec<(f32, f32)> = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).map(|e| (e.x, e.z))
            .chain(mem.recent_shell_shooters.iter().map(|&(sx, sz, _)| (sx, sz)))
            .filter(|&(ex, ez)| dist_sq(ex, ez, tx, tz) < 84.0 * 84.0).collect();
        let mut face_pt = threats.iter().copied().min_by(|a, b| dist_sq(a.0, a.1, tx, tz).total_cmp(&dist_sq(b.0, b.1, tx, tz))).unwrap_or((ox, oz));
        if !has_tm && threats.len() >= 2 {
            if let Some(&flank_pt) = threats.iter().filter(|&&p| dist_sq(p.0, p.1, face_pt.0, face_pt.1) >= 26.0 * 26.0).max_by(|a, b| dist_sq(a.0, a.1, face_pt.0, face_pt.1).total_cmp(&dist_sq(b.0, b.1, face_pt.0, face_pt.1))) {
                if hold_ids.len() >= 10 {
                    let g_cnt = (hold_ids.len() / 3).clamp(3, 5);
                    hold_ids.sort_by(|&ia, &ib| {
                        let (ta, tb) = (tanks.iter().find(|t| t.id == ia).unwrap(), tanks.iter().find(|t| t.id == ib).unwrap());
                        dist_sq(ta.x, ta.z, flank_pt.0, flank_pt.1).total_cmp(&dist_sq(tb.x, tb.z, flank_pt.0, flank_pt.1))
                    });
                    let guard_ids: Vec<u32> = hold_ids.drain(0..g_cnt).collect();
                    let (gx, gz) = step_clamped(obs, tx, tz, flank_pt.0 - tx, flank_pt.1 - tz, 1.0, 9.5, 6.0);
                    let (pgx, pgz) = obs.find_nearest_fair_passable(UnitKind::Tank, gx, gz, 6);
                    let gf = mem.filter_stale_moves(tanks, guard_ids, pgx, pgz, obs.tick, |_| 38, 4.0);
                    if !gf.is_empty() {
                        out_cmds.push(PrioritizedCmd::formation_move(CommandPriority::ArmyMovement, obs.player_id, gf, pgx, pgz, (flank_pt.1 - pgz).atan2(flank_pt.0 - pgx), 4.6));
                    }
                } else {
                    let (rx, rz) = step_clamped(obs, tx, tz, (tx - flank_pt.0) * 0.55 + (home_x - tx) * 0.45, (tz - flank_pt.1) * 0.55 + (home_z - tz) * 0.45, 1.0, 11.5, 6.0);
                    (tx, tz) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 6);
                }
            } else {
                let (sx, sz) = threats.iter().fold((0.0, 0.0), |(ax, az), &(x, z)| (ax + x, az + z));
                face_pt = (sx / threats.len() as f32, sz / threats.len() as f32);
            }
        }
        let cd = if has_tm { 44 } else { 38 };
        let filtered = mem.filter_stale_moves(tanks, hold_ids, tx, tz, obs.tick, |_| cd, 4.0);
        if !filtered.is_empty() {
            let use_form = !has_tm || filtered.len() >= 2;
            out_cmds.push(PrioritizedCmd::move_or_form(CommandPriority::ArmyMovement, obs.player_id, filtered.clone(), tx, tz, use_form, (face_pt.1 - tz).atan2(face_pt.0 - tx), 4.6));
        }
    }
}
