//! `Playbook::Foreclose`: early flank bailiff squad and immediate first-Tanks wolfpack
//! that hunts enemy Engineers and outer Oil Derricks before pressing leads into enemy production.

use std::collections::{BTreeMap, BTreeSet};
use rts_sim::types::{FowState, TerrainCell, UnitKind, NEUTRAL_ID};
use crate::apm::CommandPriority;
use crate::geo::flank_waypoint;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::memory::TacticalMemory;
use super::orders::PrioritizedCmd;
use super::placement::team_role_info;
use super::recon::{clamp_map, dist_sq, has_complete_t2, has_teammate, opp_base, optimal_tank_siege_standoff, pick_exploration_target, siege_arc_point, step_clamped};

/// Signed lateral offset of `(px, pz)` relative to the `(hx, hz) -> (ox, oz)` axis.
#[inline]
pub fn lateral_offset(hx: f32, hz: f32, ox: f32, oz: f32, px: f32, pz: f32) -> f32 {
    let ho_d = dist_sq(hx, hz, ox, oz).sqrt().max(1.0);
    ((px - hx) * (oz - hz) - (pz - hz) * (ox - hx)) / ho_d
}

/// Picks or refreshes the outer flank side (`+1` or `-1`) targeted by the Foreclose wolfpack.
pub fn refresh_flank_side(obs: &BotObservation<'_>, mem: &mut TacticalMemory, hx: f32, hz: f32, ox: f32, oz: f32) {
    let (da, slot) = team_role_info(obs);
    if mem.foreclose_flank == 0 {
        mem.foreclose_flank = if da >= 1 && !has_complete_t2(obs) {
            if slot.is_multiple_of(2) { -1 } else { 1 }
        } else if (obs.team_id + obs.player_id).is_multiple_of(2) { 1 } else { -1 };
    }
    if !obs.tick.is_multiple_of(90) { return; }

    let score_side = |sgn: i8| -> f32 {
        let mut sc = if sgn == mem.foreclose_flank { 8.0 } else { 0.0 };
        for d in &obs.oil_derricks {
            if d.team == obs.team_id { continue; }
            let lat = lateral_offset(hx, hz, ox, oz, d.x, d.z) * (sgn as f32);
            if lat < 10.0 { continue; }
            let et = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, d.x, d.z) < 46.0 * 46.0).count() as f32;
            sc += (if d.team != NEUTRAL_ID { 28.0 } else { 16.0 }) - et * 16.0;
        }
        sc
    };
    let (pos_sc, neg_sc) = (score_side(1), score_side(-1));
    if pos_sc > neg_sc + 14.0 { mem.foreclose_flank = 1; }
    else if neg_sc > pos_sc + 14.0 { mem.foreclose_flank = -1; }
}

/// Pre-T2 infantry count for `Playbook::Foreclose`: builds a 10-Infantry opening core before flank deployment.
pub fn pre_t2_inf_goal(mem: &TacticalMemory, enemy_air: bool, rush_est: usize, attackers_near_base: usize) -> usize {
    if enemy_air { 10 }
    else if mem.enemy_rush_advancing { (rush_est + 4).clamp(12, if attackers_near_base >= 4 { 20 } else { 17 }) }
    else if mem.enemy_rush_detected { (rush_est + 3).clamp(11, 16) }
    else { 10 }
}

/// Checks if an unguarded enemy or contested outer Derrick exists for a surgical parity raid.
fn has_open_flank_derrick(obs: &BotObservation<'_>, mem: &TacticalMemory) -> bool {
    let (thx, thz) = mem.team_home(obs);
    let (ox, oz) = opp_base(obs, thx, thz);
    obs.oil_derricks.iter().any(|d| {
        d.team != obs.team_id
            && dist_sq(d.x, d.z, thx, thz) > 52.0 * 52.0
            && dist_sq(d.x, d.z, ox, oz) > 54.0 * 54.0
            && lateral_offset(thx, thz, ox, oz, d.x, d.z).abs() > 14.0
            && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, d.x, d.z) < 50.0 * 50.0)
            && !mem.recent_shell_shooters.iter().any(|&(sx, sz, _)| dist_sq(sx, sz, d.x, d.z) < 50.0 * 50.0)
    })
}

/// Decides whether `Playbook::Foreclose` launches or reinforces its flank bailiffs / wolfpack Tanks.
#[allow(clippy::too_many_arguments)]
    pub fn should_launch_wolfpack(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    tm_n: usize,
    total_tanks: usize,
    team_tanks: usize,
    team_pwr: usize,
    team_enemy_pwr: usize,
    reserve_tanks: usize,
    committed_heavy: usize,
    total_inf: usize,
    scout_inf: usize,
    est_team_tanks: usize,
    vis_tanks: usize,
    near_cap: bool,
    has_t2: bool,
) -> Option<&'static str> {
    if near_cap { return Some("near supply cap"); }
    let (hx, hz) = mem.home(obs);
    let early_home_pressure = !has_t2 && (mem.enemy_rush_detected
        || obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, hx, hz) < 72.0 * 72.0).count() >= 2);
    if mem.enemy_rush_advancing || early_home_pressure || obs.tick < mem.base_attack_until { return None; }

    if !has_t2 {
        if obs.tick < 2480 { return None; }
        if !mem.committed_attackers.is_empty() && total_inf >= 2 {
            return Some("reinforcing flank bailiffs");
        }
        let ready_bailiffs = total_inf + scout_inf >= 9 && obs.tick <= 4200 && mem.retreat_enemy_tanks == 0;
        return ready_bailiffs.then_some("flank bailiffs deployed");
    }

    let eff_enemy_heavy = est_team_tanks.max(vis_tanks) + mem.recent_enemy_helis;
    if committed_heavy >= 1 && (reserve_tanks >= 1 || total_inf >= 2) && team_tanks >= eff_enemy_heavy && team_pwr + 4 >= team_enemy_pwr {
        return Some("reinforcing flank wolfpack");
    }

    let opening_window = mem.last_armor_clash_tick == 0 && mem.retreat_enemy_tanks <= tm_n && obs.tick < 4900 && mem.recent_enemy_helis == 0;
    if opening_window && ((total_tanks >= 1 && eff_enemy_heavy <= tm_n) || (total_tanks >= 2 && team_tanks >= eff_enemy_heavy)) {
        return Some("first tanks hunting derricks");
    }

    let base_clear = !obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, hx, hz) < 66.0 * 66.0);
    if mem.blunted_enemy_rush && base_clear && est_team_tanks <= tm_n && obs.tick < 6400 && total_tanks >= 3 && team_tanks >= 3 * tm_n {
        return Some("foreclosure counter-push");
    }
    if (team_tanks >= 8 * tm_n && team_tanks >= vis_tanks * 2 + 3 * tm_n && team_tanks >= est_team_tanks + 2 * tm_n)
        || (obs.tick >= 19_200 && team_tanks >= 10 * tm_n && team_tanks >= est_team_tanks + 2 * tm_n && team_pwr >= team_enemy_pwr + 6)
    {
        return Some("foreclosure liquidation");
    }

    if obs.tick < 5400 && mem.retreat_enemy_tanks <= 3 * tm_n && total_tanks >= 3 && team_tanks >= eff_enemy_heavy && team_pwr >= team_enemy_pwr && has_open_flank_derrick(obs, mem) {
        return Some("flank derrick foreclosure");
    }

    let (min_press, lead_need, pwr_lead) = if tm_n == 2 { (11, 3, 12) } else { (6, 2, 8) };
    let mid_press = total_tanks >= 4 && team_tanks >= min_press && team_tanks >= eff_enemy_heavy + lead_need && team_pwr >= team_enemy_pwr + pwr_lead;
    mid_press.then_some("pressing foreclosure lead")
}

/// Computes an off-center forward flank outpost for staging or brief wolfpack resets.
pub fn staging_flank_outpost(obs: &BotObservation<'_>, mem: &TacticalMemory, for_tank: bool) -> (f32, f32) {
    let ((hx, hz), (thx, thz)) = (mem.home(obs), mem.team_home(obs));
    let (ox, oz) = opp_base(obs, thx, thz);
    let ho_d = dist_sq(thx, thz, ox, oz).sqrt().max(1.0);
    let sgn = if mem.foreclose_flank != 0 { mem.foreclose_flank as f32 } else { 1.0 };
    let pullback = obs.tick < mem.regroup_until_tick || obs.tick < mem.staging_pullback_until;

    let flank_derrick = (!pullback).then(|| {
        obs.oil_derricks.iter()
            .filter(|d| d.team == obs.team_id
                && lateral_offset(thx, thz, ox, oz, d.x, d.z) * sgn > 8.0
                && dist_sq(d.x, d.z, thx, thz) > 26.0 * 26.0
                && dist_sq(d.x, d.z, thx, thz) <= dist_sq(d.x, d.z, ox, oz) * 0.72)
            .max_by(|a, b| dist_sq(a.x, a.z, thx, thz).total_cmp(&dist_sq(b.x, b.z, thx, thz)))
    }).flatten();

    let (mut sx, mut sz) = if let Some(d) = flank_derrick {
        step_clamped(obs, d.x, d.z, ox - d.x, oz - d.z, 1.0, if for_tank { 8.5 } else { 5.5 }, 7.0)
    } else {
        let r_frac = if pullback { 0.34 } else { 0.40 };
        flank_waypoint(obs, thx, thz, ox, oz, sgn, 0.96, (ho_d * r_frac).clamp(38.0, 108.0))
    };

    for (ex, ez) in obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).map(|e| (e.x, e.z))
        .chain(mem.recent_shell_shooters.iter().map(|&(x, z, _)| (x, z)))
    {
        if dist_sq(sx, sz, ex, ez) < 54.5 * 54.5 {
            (sx, sz) = step_clamped(obs, ex, ez, hx - ex, hz - ez, 1.0, 55.5, 7.0);
        }
    }
    let nav = if for_tank { UnitKind::Tank } else { UnitKind::Infantry };
    let (mut px, mut pz) = obs.find_nearest_fair_passable(nav, sx, sz, 10);
    if obs.terrain.cell_at(px.max(0.0) as u32, pz.max(0.0) as u32) == TerrainCell::Bridge {
        (sx, sz) = step_clamped(obs, px, pz, hx - px, hz - pz, 1.0, 9.0, 7.0);
        (px, pz) = obs.find_nearest_fair_passable(nav, sx, sz, 8);
    }
    (px, pz)
}

/// Scores unowned or enemy Oil Derricks for the Foreclose wolfpack, avoiding superior Tank blobs.
fn pick_flank_derrick_target<'a>(
    obs: &'a BotObservation<'_>,
    mem: &TacticalMemory,
    hx: f32,
    hz: f32,
    ox: f32,
    oz: f32,
    ref_x: f32,
    ref_z: f32,
    my_wolf_tanks: usize,
) -> Option<&'a ObservedBuilding> {
    let sgn = if mem.foreclose_flank != 0 { mem.foreclose_flank as f32 } else { 1.0 };
    obs.oil_derricks.iter()
        .filter(|d| {
            if d.team == obs.team_id { return false; }
            if dist_sq(d.x, d.z, hx, hz) < 48.0 * 48.0 && d.team == NEUTRAL_ID { return false; }
            if lateral_offset(hx, hz, ox, oz, d.x, d.z).abs() < 16.0 { return false; }
            let et = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, d.x, d.z) < 48.0 * 48.0).count()
                + mem.recent_shell_shooters.iter().filter(|&&(sx, sz, _)| dist_sq(sx, sz, d.x, d.z) < 48.0 * 48.0).count();
            let near_eb = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(b.x, b.z, d.x, d.z) < 42.0 * 42.0);
            et < my_wolf_tanks.max(1) && (!near_eb || my_wolf_tanks >= 4)
        })
        .min_by(|a, b| {
            let sc = |d: &ObservedBuilding| {
                let lat = lateral_offset(hx, hz, ox, oz, d.x, d.z);
                let side_bonus = if lat * sgn > 12.0 { -44.0 } else if lat.abs() > 14.0 { -20.0 } else { 0.0 };
                let enemy_owned_bonus = if d.team != NEUTRAL_ID { -48.0 } else { 0.0 };
                let eng_bonus = if obs.enemy_units.iter().any(|e| e.kind == UnitKind::Engineer && dist_sq(e.x, e.z, d.x, d.z) < 22.0 * 22.0) { -28.0 } else { 0.0 };
                let enemy_half_bonus = if dist_sq(d.x, d.z, ox, oz) <= dist_sq(d.x, d.z, hx, hz) * 1.15 { -18.0 } else { 0.0 };
                dist_sq(d.x, d.z, ref_x, ref_z).sqrt() * 0.65 + side_bonus + enemy_owned_bonus + eng_bonus + enemy_half_bonus
            };
            sc(a).total_cmp(&sc(b))
        })
}

/// Picks the wide-flank hunting or base-closeout objective for `Playbook::Foreclose` attackers.
pub fn pick_foreclose_target(obs: &BotObservation<'_>, mem: &TacticalMemory, for_tanks: bool) -> (f32, f32) {
    let ((hx, hz), (thx, thz)) = (mem.home(obs), mem.team_home(obs));
    let (ox, oz) = opp_base(obs, thx, thz);
    let ho_d = dist_sq(thx, thz, ox, oz).sqrt().max(1.0);
    let sgn = if mem.foreclose_flank != 0 { mem.foreclose_flank as f32 } else { 1.0 };

    let (mut acx, mut acz, mut wolf_tanks, mut att_cnt) = (0.0_f32, 0.0_f32, 0usize, 0usize);
    for u in obs.my_units.iter().filter(|u| !u.is_docked() && mem.is_attacker(u.id)) {
        acx += u.x; acz += u.z; att_cnt += 1;
        if u.kind == UnitKind::Tank { wolf_tanks += 1; }
    }
    let (ref_x, ref_z) = if att_cnt > 0 { (acx / att_cnt as f32, acz / att_cnt as f32) } else { (hx, hz) };
    let tm_n = if has_teammate(obs) { 2 } else { 1 };
    let team_tanks = obs.my_units.iter().chain(obs.ally_units.iter()).filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
    let vis_et = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count();
    let est_et = mem.recent_enemy_tanks.max(vis_et + mem.recent_shell_shooters.len());

    let go_for_throat = (team_tanks >= 6 * tm_n && team_tanks >= est_et + 2 * tm_n)
        || (team_tanks >= 8 * tm_n && team_tanks >= vis_et * 2 + 2 && team_tanks >= est_et + tm_n)
        || obs.effective_supply_used() >= 108;

    if !go_for_throat {
        if let Some(ee) = obs.enemy_units.iter()
            .filter(|e| e.kind == UnitKind::Engineer
                && dist_sq(e.x, e.z, ref_x, ref_z) < 56.0 * 56.0
                && obs.enemy_units.iter().filter(|t| t.kind == UnitKind::Tank && dist_sq(t.x, t.z, e.x, e.z) < 46.0 * 46.0).count() < wolf_tanks.max(1))
            .min_by(|a, b| dist_sq(a.x, a.z, ref_x, ref_z).total_cmp(&dist_sq(b.x, b.z, ref_x, ref_z)))
        {
            return (ee.x, ee.z);
        }
        if let Some(d) = pick_flank_derrick_target(obs, mem, thx, thz, ox, oz, ref_x, ref_z, wolf_tanks) {
            if dist_sq(ref_x, ref_z, d.x, d.z) > 62.0 * 62.0 && lateral_offset(thx, thz, ox, oz, ref_x, ref_z).abs() < ho_d * 0.22 {
                let d_sgn = if lateral_offset(thx, thz, ox, oz, d.x, d.z) >= 0.0 { 1.0 } else { -1.0 };
                return flank_waypoint(obs, thx, thz, ox, oz, d_sgn, 1.04, (ho_d * 0.56).clamp(46.0, 136.0));
            }
            let stand = if for_tanks { 9.5 } else { 5.5 };
            let (gx, gz) = step_clamped(obs, d.x, d.z, ox - d.x, oz - d.z, 1.0, stand, 6.0);
            let nav = if for_tanks { UnitKind::Tank } else { UnitKind::Infantry };
            return obs.find_nearest_fair_passable(nav, gx, gz, 8);
        }
        for &(ang, r_frac) in &[(1.06_f32, 0.56_f32), (0.94, 0.48), (-1.02, 0.56)] {
            let (wx, wz) = flank_waypoint(obs, thx, thz, ox, oz, sgn, ang, (ho_d * r_frac).clamp(44.0, 136.0));
            if obs.fow_at(wx, wz) == FowState::Unexplored
                && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, wx, wz) < 46.0 * 46.0)
            {
                return (wx, wz);
            }
        }
        if !go_for_throat && team_tanks < est_et + tm_n {
            return flank_waypoint(obs, thx, thz, ox, oz, sgn, 1.04, (ho_d * 0.54).clamp(46.0, 134.0));
        }
    }

    if wolf_tanks > vis_et {
        if let Some(et) = obs.enemy_units.iter()
            .filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, ref_x, ref_z) < 54.0 * 54.0)
            .min_by(|a, b| dist_sq(a.x, a.z, ref_x, ref_z).total_cmp(&dist_sq(b.x, b.z, ref_x, ref_z)))
        {
            return (et.x, et.z);
        }
    }

    if let Some(eb) = obs.enemy_buildings.iter().filter(|b| b.kind.is_production())
        .min_by(|a, b| (dist_sq(a.x, a.z, ref_x, ref_z).sqrt() + (a.hp / a.max_hp.max(1.0)) * 40.0).total_cmp(&(dist_sq(b.x, b.z, ref_x, ref_z).sqrt() + (b.hp / b.max_hp.max(1.0)) * 40.0)))
    {
        if dist_sq(ref_x, ref_z, eb.x, eb.z) > 50.0 * 50.0 {
            return flank_waypoint(obs, thx, thz, eb.x, eb.z, sgn, 1.05, 52.0);
        }
        let stand = if for_tanks { optimal_tank_siege_standoff(obs, eb) } else { 12.0 };
        return siege_arc_point(obs, eb.x, eb.z, thx, thz, stand, true);
    }

    let (ex, ez) = pick_exploration_target(obs, hx, hz, &mem.remembered_enemy_buildings, mem.scout_phase, false);
    if dist_sq(ref_x, ref_z, ex, ez) > 52.0 * 52.0 {
        return flank_waypoint(obs, thx, thz, ex, ez, sgn, 1.04, 52.0);
    }
    clamp_map(obs, ex, ez, 8.0)
}

/// Dispatches a trailing Raider Engineer behind the Foreclose squad/wolfpack to seize cleared Derricks.
#[allow(clippy::too_many_arguments)]
pub fn try_dispatch_foreclose_engineer(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    engineers: &[ObservedUnit],
    home_guard_id: Option<u32>,
    home_x: f32,
    home_z: f32,
    opp_x: f32,
    opp_z: f32,
    assigned: &mut BTreeSet<u32>,
    derrick_claims: &mut BTreeMap<u32, usize>,
    out_cmds: &mut Vec<PrioritizedCmd>,
) {
    if engineers.len() < 2 || mem.enemy_rush_advancing || obs.tick < mem.base_attack_until { return; }
    let (mut acx, mut acz, mut wolf_tanks, mut wolf_inf) = (0.0_f32, 0.0_f32, 0usize, 0usize);
    for u in obs.my_units.iter().filter(|u| !u.is_docked() && mem.is_attacker(u.id)) {
        if u.kind == UnitKind::Tank { acx += u.x * 2.0; acz += u.z * 2.0; wolf_tanks += 1; }
        else if u.kind == UnitKind::Infantry { acx += u.x; acz += u.z; wolf_inf += 1; }
    }
    let w_sum = (wolf_tanks * 2 + wolf_inf) as f32;
    if w_sum < 3.0 { return; }
    let (ref_x, ref_z) = (acx / w_sum, acz / w_sum);

    let Some(d) = pick_flank_derrick_target(obs, mem, home_x, home_z, opp_x, opp_z, ref_x, ref_z, wolf_tanks) else { return; };
    let friendly_near_d = obs.my_units.iter().chain(obs.ally_units.iter())
        .any(|u| u.kind != UnitKind::Engineer && !u.is_docked() && dist_sq(u.x, u.z, d.x, d.z) < 42.0 * 42.0);
    let safe_to_cap = friendly_near_d
        && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, d.x, d.z) < 44.0 * 44.0)
        && !obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, d.x, d.z) < 19.5 * 19.5);

    let Some(reng) = engineers.iter()
        .filter(|e| !assigned.contains(&e.id) && Some(e.id) != home_guard_id && Some(e.id) != mem.field_medic_id)
        .min_by(|a, b| dist_sq(a.x, a.z, d.x, d.z).total_cmp(&dist_sq(b.x, b.z, d.x, d.z)))
    else { return; };

    *derrick_claims.entry(d.id).or_insert(0) += 1;
    assigned.insert(reng.id);
    if safe_to_cap || dist_sq(reng.x, reng.z, d.x, d.z) <= 18.0 * 18.0 {
        mem.push_work_bldg(obs, out_cmds, CommandPriority::TacticalMicro, reng, d.id, d.x, d.z, 26);
    } else {
        let (wx, wz) = step_clamped(obs, ref_x, ref_z, home_x - ref_x, home_z - ref_z, 1.0, 13.5, 7.0);
        let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Engineer, wx, wz, 6);
        mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, reng, px, pz, 26, 3.5);
    }
}
