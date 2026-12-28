//! Per-unit Tank micro: `<=12t` front-armor reverse, LOF sidestep, 48t focus fire, and siege.

use std::collections::BTreeMap;
use rts_sim::types::{BuildingKind, FowState, UnitKind};
use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::genes::Params;
use super::march::{march_attack_tanks, march_staging_tanks};
use super::memory::TacticalMemory;
use super::orders::{PrioritizedCmd, ORDER_ATTACK};
use super::recon::{cannon_range_at, civ_extra_r, clamp_map, dist_sq, has_teammate, opp_base, optimal_tank_siege_standoff, pick_ground_combat_target, siege_arc_point, step_clamped, unit_group_centroid, vanguard_tank_centroid};

struct TankCtx<'a> {
    obs: &'a BotObservation<'a>, params: &'a Params, tanks: &'a [ObservedUnit], team_tanks: &'a [ObservedUnit],
    home_x: f32, home_z: f32, vanguard_obj_x: f32, vanguard_obj_z: f32,
    shared_focus_tank_id: Option<u32>, has_tm: bool, vis_enemy_tanks_all: usize, front_battle_active: bool,
}

/// Ejects docked Tanks early when a repairing Factory is under fire or critically low.
fn eject_threatened_factories(obs: &BotObservation<'_>, out_cmds: &mut Vec<PrioritizedCmd>) {
    let base_intruders = obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && obs.my_buildings.iter().any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 28.0 * 28.0)).count();
    for fac in &obs.my_buildings {
        if fac.kind == BuildingKind::Factory && fac.is_complete() && fac.is_repairing_unit() {
            let enemy_close = obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, fac.x, fac.z) < 24.0 * 24.0);
            let healed_enough = obs.my_units.iter().any(|u| u.kind == UnitKind::Tank && u.is_docked() && u.hp >= u.max_hp * 0.76 && dist_sq(u.x, u.z, fac.x, fac.z) < 8.0 * 8.0);
            if fac.hp < fac.max_hp * 0.42 || (fac.hp < fac.max_hp * 0.70 && enemy_close) || (base_intruders >= 3 && healed_enough) {
                out_cmds.push(PrioritizedCmd::eject_docked(obs.player_id, fac.id));
            }
        }
    }
}

/// Executes Tank survival, Factory docking, smoke exit, wounded pullback, LOF sidestep, and infantry crush.
#[allow(clippy::too_many_arguments)]
fn try_tank_survival_and_maneuver<'a>(ctx: &TankCtx<'a>, mem: &mut TacticalMemory, tank: &ObservedUnit, nearest_enemy_tank: Option<&ObservedUnit>, nearest_et_d: f32, live_cannon_on_us: bool, lof_used: &mut usize, free_factories: &mut Vec<&'a ObservedBuilding>, out_cmds: &mut Vec<PrioritizedCmd>) -> bool {
    let obs = ctx.obs;
    if mem.dodge_artillery(obs, out_cmds, tank, ctx.home_x, ctx.home_z, 19.8, 22.0, 5.0) { return true; }

    if let Some(&(bid, issued_t)) = mem.docking_vehicles.get(&tank.id) {
        if let Some(fac) = obs.my_buildings.iter().find(|b| b.id == bid && b.is_complete()) {
            if !fac.is_repairing_unit() && obs.tick.saturating_sub(issued_t) > 140 && !tank.is_busy && !tank.is_moving() {
                out_cmds.push(PrioritizedCmd::dock_vehicle(obs.player_id, tank.id, fac.id, fac.x, fac.z));
            }
            return true;
        }
    }

    let recently_hit = mem.last_hit_tick.get(&tank.id).is_some_and(|&t| obs.tick.saturating_sub(t) <= 44);
    let line_backers = ctx.team_tanks.iter().filter(|o| {
        o.id != tank.id && o.hp > o.max_hp * 0.56 && dist_sq(o.x, o.z, tank.x, tank.z) < 25.0 * 25.0
            && nearest_enemy_tank.is_none_or(|et| dist_sq(o.x, o.z, et.x, et.z).sqrt() <= dist_sq(tank.x, tank.z, et.x, et.z).sqrt() + 14.0)
    }).count();
    let clear_close = !obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(tank.x, tank.z, e.x, e.z) < 26.0 * 26.0);
    if !free_factories.is_empty() && clear_close {
        let calm_r = if ctx.front_battle_active { 72.0_f32 } else { 220.0_f32 };
        let calm_dock = nearest_et_d >= 49.5 && !recently_hit && (
            (tank.hp < tank.max_hp * ctx.params.combat_dock_hp && free_factories.iter().any(|f| dist_sq(tank.x, tank.z, f.x, f.z) <= calm_r * calm_r))
            || (!ctx.front_battle_active && tank.hp < tank.max_hp * 0.76 && free_factories.iter().any(|f| dist_sq(tank.x, tank.z, f.x, f.z) <= 62.0 * 62.0))
        );
        let crit_combat_dock = nearest_et_d >= 49.0 && (line_backers >= 1 || !recently_hit) && tank.hp < tank.max_hp * 0.30
            && free_factories.iter().any(|f| dist_sq(tank.x, tank.z, f.x, f.z) <= 135.0 * 135.0 && !f.is_repairing_unit());
        let screened_combat_dock = if ctx.has_tm {
            nearest_et_d >= 49.0 && line_backers >= 1 && tank.hp < tank.max_hp * 0.44
                && free_factories.iter().any(|f| dist_sq(tank.x, tank.z, f.x, f.z) <= 84.0 * 84.0 && !f.is_repairing_unit())
        } else {
            nearest_et_d >= 49.0 && line_backers >= 2 && tank.hp < tank.max_hp * 0.34
                && free_factories.iter().any(|f| dist_sq(tank.x, tank.z, f.x, f.z) <= 84.0 * 84.0 && !f.is_repairing_unit())
        };
        if calm_dock || crit_combat_dock || screened_combat_dock {
            let idx = free_factories.iter().enumerate().min_by(|(_, a), (_, b)| {
                let pa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt() + if a.is_repairing_unit() { 28.0 } else { 0.0 };
                let pb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt() + if b.is_repairing_unit() { 28.0 } else { 0.0 };
                pa.total_cmp(&pb)
            }).map(|(i, _)| i).unwrap();
            let fac = free_factories.swap_remove(idx);
            out_cmds.push(PrioritizedCmd::dock_vehicle(obs.player_id, tank.id, fac.id, fac.x, fac.z));
            return true;
        }
    }
    if tank.hp >= tank.max_hp * 0.52 {
        if let Some(sc) = obs.smoke_clouds.iter().find(|s| s.remaining_sec > 1.0 && dist_sq(tank.x, tank.z, s.x, s.z) < (s.radius + 0.6).powi(2)) {
            let (raw_x, raw_z) = step_clamped(obs, sc.x, sc.z, -(ctx.home_z - sc.z), ctx.home_x - sc.x, 1.0, (if tank.id.is_multiple_of(2) { 1.0 } else { -1.0 }) * 8.6, 5.0);
            let (ox, oz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 5);
            let face_pt = nearest_enemy_tank.map(|e| (e.x, e.z)).unwrap_or((ctx.vanguard_obj_x, ctx.vanguard_obj_z));
            if mem.needs_move_order(tank, ox, oz, obs.tick, 16, 2.2) {
                out_cmds.push(PrioritizedCmd::formation_move(CommandPriority::TacticalMicro, obs.player_id, vec![tank.id], ox, oz, (face_pt.1 - oz).atan2(face_pt.0 - ox), 4.8));
            }
            return true;
        }
    }
    let kite_hp = if live_cannon_on_us { ctx.params.wounded_kite_hp.min(0.49) } else { ctx.params.wounded_kite_hp };
    if tank.hp < tank.max_hp * kite_hp { mem.wounded_tank_until.insert(tank.id, obs.tick + 72); }
    let safe_to_reverse = nearest_et_d >= 25.0 && (line_backers >= 1 || tank.hp < tank.max_hp * 0.34);
    if tank.hp < tank.max_hp * (kite_hp + 0.02) && safe_to_reverse && mem.wounded_tank_until.get(&tank.id).is_some_and(|&u| obs.tick < u)
    {
        let want_r = if !ctx.has_tm && tank.hp >= tank.max_hp * 0.36 && line_backers >= 1 { 46.8_f32 } else { 50.4_f32 };
        let threat = if let Some(et) = nearest_enemy_tank { (nearest_et_d < want_r - 0.8).then_some((et.x, et.z, (want_r - nearest_et_d).clamp(5.5, 9.2))) }
            else { obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && (e.is_fortified() || (!e.is_moving() && !e.is_fortifying())) && dist_sq(tank.x, tank.z, e.x, e.z) < 32.2 * 32.2).min_by(|a, b| dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))).map(|ie| (ie.x, ie.z, 8.6_f32)) };
        if let Some((th_x, th_z, rev_step)) = threat {
            let (raw_x, raw_z) = step_clamped(obs, tank.x, tank.z, (tank.x - th_x) * 0.88 + (ctx.home_x - tank.x) * 0.12, (tank.z - th_z) * 0.88 + (ctx.home_z - tank.z) * 0.12, 0.5, rev_step, 5.0);
            let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 3);
            if mem.needs_move_order(tank, kx, kz, obs.tick, 14, 2.2) {
                out_cmds.push(PrioritizedCmd::formation_move(CommandPriority::CriticalSurvival, obs.player_id, vec![tank.id], kx, kz, (th_z - kz).atan2(th_x - kx), 4.8));
            }
            return true;
        }
    }

    if *lof_used < 6 && tank.is_lof_blocked() && (!tank.is_moving() || mem.last_unit_order.get(&tank.id).is_some_and(|o| o.kind_tag == ORDER_ATTACK && obs.tick.saturating_sub(o.tick) >= 14)) {
        let ref_pt = nearest_enemy_tank.map(|e| (e.x, e.z))
            .or_else(|| obs.enemy_buildings.iter().filter(|b| b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 50.0 * 50.0).min_by(|a, b| dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))).map(|b| (b.x, b.z)))
            .unwrap_or((ctx.vanguard_obj_x, ctx.vanguard_obj_z));
        let (fdx, fdz) = (ref_pt.0 - tank.x, ref_pt.1 - tank.z);
        let fd = (fdx * fdx + fdz * fdz).sqrt().max(1.0);
        let (perp_x, perp_z) = (-fdz / fd, fdx / fd);
        let blocker_cross = obs.my_units.iter().chain(obs.ally_units.iter()).filter(|o| o.id != tank.id && o.kind == UnitKind::Tank && !o.is_docked() && dist_sq(o.x, o.z, tank.x, tank.z) < 9.5 * 9.5).min_by(|a, b| dist_sq(a.x, a.z, tank.x, tank.z).total_cmp(&dist_sq(b.x, b.z, tank.x, tank.z))).map(|b| (b.x - tank.x) * perp_x + (b.z - tank.z) * perp_z);
        let side = match blocker_cross { Some(bc) if bc > 0.05 => -1.0, Some(bc) if bc < -0.05 => 1.0, _ if tank.id.is_multiple_of(2) => 1.0, _ => -1.0 };
        let (raw_x, raw_z) = clamp_map(obs, tank.x + perp_x * side * 6.2 + (fdx / fd) * 1.2, tank.z + perp_z * side * 6.2 + (fdz / fd) * 1.2, 5.0);
        let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 5);
        if mem.needs_move_order(tank, sx, sz, obs.tick, 12, 2.2) {
            *lof_used += 1;
            mem.lof_sidestep_until.insert(tank.id, obs.tick + 22);
            out_cmds.push(PrioritizedCmd::formation_move(CommandPriority::TacticalMicro, obs.player_id, vec![tank.id], sx, sz, fdz.atan2(fdx), 5.2));
            return true;
        }
    }

    let crush_victim = (tank.hp >= tank.max_hp * 0.52).then(|| {
        obs.enemy_units.iter().filter(|e| {
            let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
            matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer) && !e.is_fortified() && (!e.is_fortifying() || d2 < 7.5 * 7.5) && !e.is_garrisoned() && d2 < 14.0 * 14.0
                && obs.terrain.is_terrain_passable(UnitKind::Tank, e.x, e.z)
                && obs.enemy_units.iter().filter(|o| o.kind == UnitKind::Infantry && !o.is_garrisoned() && dist_sq(o.x, o.z, e.x, e.z) < 14.0 * 14.0).count() < 2
                && (e.kind == UnitKind::Engineer || !obs.enemy_units.iter().any(|o| o.kind == UnitKind::Tank && dist_sq(o.x, o.z, e.x, e.z) < 18.0 * 18.0))
                && !obs.enemy_buildings.iter().any(|eb| eb.kind.is_production() && dist_sq(e.x, e.z, eb.x, eb.z) < 6.0 * 6.0 && ctx.tanks.iter().filter(|a| dist_sq(a.x, a.z, eb.x, eb.z) < 26.0 * 26.0).count() >= 2)
        }).min_by(|a, b| (dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * if a.kind == UnitKind::Engineer { 0.72 } else { 1.0 }).total_cmp(&(dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * if b.kind == UnitKind::Engineer { 0.72 } else { 1.0 })))
    }).flatten();
    if let Some(victim) = crush_victim {
        let mut target = (victim.x, victim.z);
        for over in [2.4_f32, 1.3, 0.7] {
            let (ox, oz) = step_clamped(obs, victim.x, victim.z, victim.x - tank.x, victim.z - tank.z, 0.5, over, 4.0);
            if obs.terrain.is_terrain_passable(UnitKind::Tank, ox, oz) { target = (ox, oz); break; }
        }
        mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, tank, target.0, target.1, 10, 1.4);
        return true;
    }
    false
}

/// Kites fortified bazooka clusters or backs off enemy production buildings to siege arc standoff.
#[allow(clippy::too_many_arguments)]
fn try_tank_kite_bazookas_or_space(ctx: &TankCtx<'_>, mem: &TacticalMemory, tank: &ObservedUnit, defending_own_bldg: bool, enemy_bldg_in_cannon: bool, nearest_enemy_tank: Option<&ObservedUnit>, nearest_et_d: f32, live_cannon_on_us: bool, out_cmds: &mut Vec<PrioritizedCmd>) -> Result<usize, ()> {
    let obs = ctx.obs;
    let ally_r = if ctx.has_tm { 34.0 } else { 24.0 };
    let local_ally_tanks = ctx.team_tanks.iter().filter(|o| dist_sq(o.x, o.z, tank.x, tank.z) < ally_r * ally_r).count().max(1);
    let (mut threat_sx, mut threat_sz, mut close_baz_cnt) = (0.0_f32, 0.0_f32, 0usize);
    for e in &obs.enemy_units {
        if e.kind == UnitKind::Infantry && !e.is_garrisoned() && (e.is_fortified() || (!e.is_moving() && !e.is_fortifying())) && dist_sq(tank.x, tank.z, e.x, e.z) < 31.4 * 31.4 {
            threat_sx += e.x; threat_sz += e.z; close_baz_cnt += 1;
        }
    }
    for &cid in mem.contested_civ_buildings.keys() {
        if let Some(c) = obs.civilian_buildings.iter().find(|b| b.id == cid).filter(|c| dist_sq(tank.x, tank.z, c.x, c.z) < (31.6 + civ_extra_r(c)).powi(2)) {
            threat_sx += c.x; threat_sz += c.z; close_baz_cnt += 1;
        }
    }
    let overwhelming_here = (ctx.team_tanks.len() >= 4 && ctx.vis_enemy_tanks_all == 0 && close_baz_cnt <= ctx.team_tanks.len()) || (ctx.team_tanks.len() >= 6 && ctx.team_tanks.len() >= ctx.vis_enemy_tanks_all * 2 + 2);
    if !overwhelming_here && !live_cannon_on_us && nearest_et_d >= 52.0 && close_baz_cnt >= 2 {
        let (ex, ez) = (threat_sx / (close_baz_cnt as f32), threat_sz / (close_baz_cnt as f32));
        let baz_d = dist_sq(tank.x, tank.z, ex, ez).sqrt();
        let (raw_x, raw_z) = step_clamped(obs, tank.x, tank.z, (tank.x - ex) * 0.86 + (ctx.home_x - tank.x) * 0.14, (tank.z - ez) * 0.86 + (ctx.home_z - tank.z) * 0.14, 0.5, (35.2 - baz_d).clamp(5.5, 9.2), 5.0);
        let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 3);
        let keeps_baz_in_cannon = !defending_own_bldg || dist_sq(kx, kz, ex, ez) <= 45.0 * 45.0;
        let keeps_et = nearest_enemy_tank.is_none_or(|et| dist_sq(kx, kz, et.x, et.z) <= 46.5 * 46.5);
        let allow_bldg_step = !enemy_bldg_in_cannon || (!ctx.has_tm && obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(kx, kz, b.x, b.z) <= 46.5 * 46.5));
        let heavy_baz = if ctx.has_tm { close_baz_cnt >= 5 && close_baz_cnt >= local_ally_tanks * 2 } else { close_baz_cnt >= 4 && close_baz_cnt >= local_ally_tanks + 2 };
        if keeps_baz_in_cannon && ((allow_bldg_step && nearest_et_d >= 44.5 && close_baz_cnt >= 2) || (close_baz_cnt >= 3 && allow_bldg_step && keeps_et) || heavy_baz) {
            let face_pt = nearest_enemy_tank.map(|et| (et.x, et.z)).unwrap_or((ex, ez));
            if mem.needs_move_order(tank, kx, kz, obs.tick, 20, 2.6) {
                out_cmds.push(PrioritizedCmd::formation_move(CommandPriority::TacticalMicro, obs.player_id, vec![tank.id], kx, kz, (face_pt.1 - kz).atan2(face_pt.0 - kx), 4.2));
            }
            return Err(());
        }
    }
    if let Some(eb) = obs.enemy_buildings.iter().find(|b| b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 6.5 * 6.5 && obs.my_units.iter().chain(obs.ally_units.iter()).any(|a| a.id != tank.id && matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter) && dist_sq(a.x, a.z, b.x, b.z) < 28.0 * 28.0)) {
        let (bx, bz) = siege_arc_point(obs, eb.x, eb.z, ctx.home_x, ctx.home_z, optimal_tank_siege_standoff(obs, eb), false);
        mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, tank, bx, bz, 18, 2.4);
        return Err(());
    }
    Ok(close_baz_cnt)
}

/// Selects priority unit focus fire, forward scrap denial, bunker clearing, or building siege targets.
#[allow(clippy::too_many_arguments)]
fn try_tank_fire_or_siege(ctx: &TankCtx<'_>, mem: &TacticalMemory, tank: &ObservedUnit, is_attacker: bool, defending_own_bldg: bool, enemy_prod_in_range: bool, close_baz_cnt: usize, eng_snipes_assigned: &mut usize, inf_snipes_assigned: &mut usize, tank_attack_batches: &mut BTreeMap<u32, Vec<u32>>, out_cmds: &mut Vec<PrioritizedCmd>) -> bool {
    let obs = ctx.obs;
    let my_cr = cannon_range_at(obs, tank.x, tank.z) - 0.4;
    let enemy_tank_near = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < (my_cr + 0.2).powi(2));
    let wounded_prod_finish = ctx.team_tanks.len() >= ctx.vis_enemy_tanks_all + 2
        && obs.enemy_buildings.iter().any(|b| b.kind.is_production() && b.hp < b.max_hp * 0.72 && obs.fow_at(b.x, b.z) == FowState::Visible && dist_sq(tank.x, tank.z, b.x, b.z) <= (my_cr - 0.4).powi(2));
    let closeout_bldg_lock = mem.closeout_push && ctx.team_tanks.len() >= ctx.vis_enemy_tanks_all + 3 && mem.recent_shell_shooters.len() <= 2;
    if wounded_prod_finish || closeout_bldg_lock
        || (mem.recent_shell_shooters.is_empty()
            && ((ctx.team_tanks.len() >= 7 && ctx.team_tanks.len() >= ctx.vis_enemy_tanks_all * 2 + 2)
                || (ctx.team_tanks.len() >= 4 && ctx.vis_enemy_tanks_all == 0 && !enemy_tank_near)))
    {
        if let Some(fb) = obs.enemy_buildings.iter().filter(|b| b.kind.is_production() && obs.fow_at(b.x, b.z) == FowState::Visible && dist_sq(tank.x, tank.z, b.x, b.z) <= (my_cr - 0.4).powi(2))
            .min_by(|a, b| {
                let kw = |k: BuildingKind| match k { BuildingKind::Factory => 0.0, BuildingKind::Helipad => 5.0, _ => 12.0 };
                ((a.hp / a.max_hp.max(1.0)) * 80.0 + kw(a.kind)).total_cmp(&((b.hp / b.max_hp.max(1.0)) * 80.0 + kw(b.kind)))
            })
        {
            if mem.needs_attack_order(tank, fb.id, obs.tick, 32) { tank_attack_batches.entry(fb.id).or_default().push(tank.id); }
            return true;
        }
    }
    let prev_tid = mem.last_unit_order.get(&tank.id).filter(|o| o.kind_tag == ORDER_ATTACK).map(|o| o.target_id);
    let flank_bonus = |sx: f32, sz: f32, e: &ObservedUnit| -> f32 {
        let Some(&(fx, fz, _)) = mem.enemy_tank_facing.get(&e.id) else { return 0.0; };
        let d = dist_sq(sx, sz, e.x, e.z).sqrt().max(1.0);
        let cos_a = fx * ((sx - e.x) / d) + fz * ((sz - e.z) / d);
        if cos_a < -0.707 { -22.0 } else if cos_a < 0.707 { -11.0 } else { 0.0 }
    };
    let lof_blocked_to = |e: &ObservedUnit| -> bool {
        let (dx, dz) = (e.x - tank.x, e.z - tank.z);
        let len2 = (dx * dx + dz * dz).max(1.0);
        ctx.team_tanks.iter().any(|o| {
            if o.id == tank.id { return false; }
            let t = ((o.x - tank.x) * dx + (o.z - tank.z) * dz) / len2;
            (0.04..0.96).contains(&t) && dist_sq(o.x, o.z, tank.x + dx * t, tank.z + dz * t) < 1.95 * 1.95
        })
    };
    let ally_engaged = ctx.team_tanks.iter().any(|o| o.id != tank.id && dist_sq(o.x, o.z, tank.x, tank.z) < 44.0 * 44.0 && obs.enemy_units.iter().any(|et| et.kind == UnitKind::Tank && dist_sq(o.x, o.z, et.x, et.z) <= 48.8 * 48.8));
    let prio_unit = obs.enemy_units.iter().filter(|e| {
        let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
        let max_r = if e.kind == UnitKind::Tank && !enemy_prod_in_range && (is_attacker || defending_own_bldg || ally_engaged) { (my_cr + 8.5).max(56.5) } else { my_cr };
        d2 < max_r * max_r && (d2 <= 3.5 * 3.5 || !obs.smoke_clouds.iter().any(|s| s.remaining_sec > 0.5 && dist_sq(e.x, e.z, s.x, s.z) < s.radius * s.radius))
            && match e.kind {
                UnitKind::Tank => true,
                UnitKind::Engineer => *eng_snipes_assigned < 2 && (!enemy_tank_near || e.is_working()),
                UnitKind::Infantry => !e.is_fortified() && !e.is_garrisoned() && !enemy_tank_near && (!enemy_prod_in_range || defending_own_bldg || *inf_snipes_assigned < if defending_own_bldg { 6 } else { 3 }),
                _ => false,
            }
    }).min_by(|a, b| {
        let sc = |e: &ObservedUnit| {
            let (d, stick) = (dist_sq(tank.x, tank.z, e.x, e.z).sqrt(), if prev_tid == Some(e.id) && !tank.is_lof_blocked() { -3.5 } else { 0.0 });
            match e.kind {
                UnitKind::Tank => (e.hp / e.max_hp.max(1.0)) * 34.0 + d * 0.35 + if Some(e.id) == ctx.shared_focus_tank_id { -26.0 } else { 0.0 } + if d <= my_cr { -28.0 } else { 0.0 } + if lof_blocked_to(e) { 24.0 } else { 0.0 } + flank_bonus(tank.x, tank.z, e) + stick,
                UnitKind::Engineer => d * 0.42 + 12.0 + if e.is_working() { -14.0 } else { 0.0 } + stick,
                _ => (e.hp / e.max_hp.max(1.0)) * 12.0 + d * 0.45 + 24.0 + if e.is_fortifying() { -18.0 } else { 0.0 } + stick,
            }
        };
        sc(a).total_cmp(&sc(b))
    });
    if let Some(target) = prio_unit {
        if target.kind == UnitKind::Engineer { *eng_snipes_assigned += 1; } else if target.kind == UnitKind::Infantry { *inf_snipes_assigned += 1; }
        if mem.needs_attack_order(tank, target.id, obs.tick, 26) { tank_attack_batches.entry(target.id).or_default().push(tank.id); }
        return true;
    }
    if !enemy_tank_near && close_baz_cnt == 0 && tank.hp > tank.max_hp * 0.60 {
        if let Some(sc) = obs.visible_scrap.iter().filter(|s| s.credit_value >= 200 && dist_sq(tank.x, tank.z, s.x, s.z) < 8.0 * 8.0 && dist_sq(ctx.home_x, ctx.home_z, s.x, s.z) > 115.0 * 115.0 && (obs.enemy_units.iter().any(|e| e.kind == UnitKind::Engineer && dist_sq(e.x, e.z, s.x, s.z) < 24.0 * 24.0) || obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(b.x, b.z, s.x, s.z) < 28.0 * 28.0)) && obs.terrain.is_terrain_passable(UnitKind::Tank, s.x, s.z)).min_by(|a, b| dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))) {
            mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, tank, sc.x, sc.z, 18, 0.9); return true;
        }
    }
    if !enemy_tank_near {
        if let Some(bk) = obs.civilian_buildings.iter().filter(|c| c.team != obs.team_id && c.hp > c.max_hp * 0.25 && (!enemy_prod_in_range || (c.hp - c.max_hp * 0.25) <= 1350.0 || dist_sq(tank.x, tank.z, c.x, c.z) < (31.8 + civ_extra_r(c)).powi(2)) && mem.contested_civ_buildings.contains_key(&c.id) && dist_sq(tank.x, tank.z, c.x, c.z) < (my_cr + 1.5).powi(2)).min_by(|a, b| (dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.55 + (a.hp - a.max_hp * 0.25).max(0.0) * 0.025).total_cmp(&(dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.55 + (b.hp - b.max_hp * 0.25).max(0.0) * 0.025))) {
            if mem.needs_attack_order(tank, bk.id, obs.tick, 32) { tank_attack_batches.entry(bk.id).or_default().push(tank.id); }
            return true;
        }
    }

    let siege_bldg = obs.enemy_buildings.iter().filter(|b| {
        let direct = obs.fow_at(b.x, b.z) == FowState::Visible && dist_sq(tank.x, tank.z, b.x, b.z) <= my_cr * my_cr;
        let finish = b.hp < b.max_hp * if ctx.tanks.len() >= 3 { 0.55 } else { 0.40 };
        let guarded = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, b.x, b.z) < 30.0 * 30.0);
        b.kind.is_production() && (is_attacker || dist_sq(tank.x, tank.z, b.x, b.z) < (my_cr + 0.2).powi(2)) && (direct || finish || ctx.tanks.len() >= ctx.vis_enemy_tanks_all + 2 || (!enemy_tank_near && !guarded))
    }).min_by(|a, b| {
        let kw = |k: BuildingKind| match k { BuildingKind::Factory => 0.0, BuildingKind::Helipad => 2.0, _ => 7.0 };
        (dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.65 + (a.hp / a.max_hp.max(1.0)) * 34.0 + kw(a.kind)).total_cmp(&(dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.65 + (b.hp / b.max_hp.max(1.0)) * 34.0 + kw(b.kind)))
    });
    if let Some(bldg) = siege_bldg.filter(|b| obs.fow_at(b.x, b.z) == FowState::Visible && dist_sq(tank.x, tank.z, b.x, b.z) <= (my_cr - 0.5).powi(2)) {
        if mem.needs_attack_order(tank, bldg.id, obs.tick, 36) { tank_attack_batches.entry(bldg.id).or_default().push(tank.id); }
        return true;
    }

    let enemy_armor_around = enemy_tank_near || !mem.recent_shell_shooters.is_empty()
        || obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < 64.0 * 64.0);
    if !enemy_tank_near && !enemy_prod_in_range {
        let max_fb_r = if !ctx.has_tm && enemy_armor_around && !defending_own_bldg { 32.2 } else if is_attacker || defending_own_bldg { (my_cr + 5.0).max(52.5) } else { my_cr };
        if let Some(fb) = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && e.is_fortified() && dist_sq(tank.x, tank.z, e.x, e.z) < max_fb_r * max_fb_r && !obs.smoke_clouds.iter().any(|s| s.remaining_sec > 0.5 && dist_sq(e.x, e.z, s.x, s.z) < s.radius * s.radius)).min_by(|a, b| (a.hp * 0.45 + dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.4).total_cmp(&(b.hp * 0.45 + dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.4))) {
            if mem.needs_attack_order(tank, fb.id, obs.tick, 26) { tank_attack_batches.entry(fb.id).or_default().push(tank.id); }
            return true;
        }
    }
    false
}

/// Orchestrates Factory dock safety, per-Tank survival/targeting micro, and formation marches.
pub fn micro_tanks(obs: &BotObservation<'_>, mem: &mut TacticalMemory, params: &Params, out_cmds: &mut Vec<PrioritizedCmd>) {
    eject_threatened_factories(obs, out_cmds);
    let tanks: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    if tanks.is_empty() { return; }

    let (home_x, home_z) = mem.home(obs);
    let (vanguard_obj_x, vanguard_obj_z) = pick_ground_combat_target(obs, mem, true, true);
    let team_tanks: Vec<ObservedUnit> = tanks.iter().copied().chain(obs.ally_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && !u.is_docked())).collect();
    let team_tank_ids: Vec<u32> = team_tanks.iter().map(|t| t.id).collect();
    let (all_tcx, all_tcz) = vanguard_tank_centroid(&team_tanks, &team_tank_ids, vanguard_obj_x, vanguard_obj_z, home_x, home_z);

    let mut free_factories: Vec<&ObservedBuilding> = obs.my_buildings.iter().filter(|b| {
        let en_route = mem.docking_vehicles.iter().any(|(&uid, &(bid, _))| bid == b.id && obs.my_units.iter().any(|u| u.id == uid && !u.is_docked()));
        let finishing_soon = !b.is_repairing_unit() || obs.my_units.iter().any(|u| u.kind == UnitKind::Tank && u.is_docked() && u.hp >= u.max_hp * 0.84 && dist_sq(u.x, u.z, b.x, b.z) < 8.5 * 8.5);
        b.kind == BuildingKind::Factory && b.is_complete() && finishing_soon && !en_route && b.hp > b.max_hp * 0.58
            && !obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, b.x, b.z) < 25.0 * 25.0)
    }).collect();

    let shared_focus_tank_id = obs.enemy_units.iter()
        .filter(|e| e.kind == UnitKind::Tank && dist_sq(all_tcx, all_tcz, e.x, e.z) < 58.0 * 58.0 && !obs.smoke_clouds.iter().any(|s| s.remaining_sec > 0.5 && dist_sq(e.x, e.z, s.x, s.z) < s.radius * s.radius))
        .min_by(|a, b| ((a.hp / a.max_hp.max(1.0)) * 38.0 + dist_sq(all_tcx, all_tcz, a.x, a.z).sqrt() * 0.42).total_cmp(&((b.hp / b.max_hp.max(1.0)) * 38.0 + dist_sq(all_tcx, all_tcz, b.x, b.z).sqrt() * 0.42)))
        .map(|e| e.id);

    let vis_enemy_tanks_all = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count();
    let front_battle_active = vis_enemy_tanks_all > 0
        || mem.recent_shell_shooters.iter().any(|&(sx, sz, ht)| obs.tick.saturating_sub(ht) <= 72 && dist_sq(all_tcx, all_tcz, sx, sz) < 72.0 * 72.0);
    let ctx = TankCtx {
        obs, params, tanks: &tanks, team_tanks: &team_tanks, home_x, home_z, vanguard_obj_x, vanguard_obj_z,
        shared_focus_tank_id, has_tm: has_teammate(obs), vis_enemy_tanks_all, front_battle_active,
    };
    let (mut attack_tanks, mut staging_tanks, mut recall_tanks, mut raid_tanks, mut eng_snipes_assigned, mut inf_snipes_assigned, mut lof_used) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), 0usize, 0usize, 0usize);
    let mut tank_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

    for tank in &tanks {
        if mem.recalling_tank_ids.contains(&tank.id) {
            if !mem.dodge_artillery(obs, out_cmds, tank, home_x, home_z, 19.8, 22.0, 5.0) { recall_tanks.push(tank.id); }
            continue;
        }
        let is_attacker = mem.is_attacker(tank.id);
        let active_regroup_retreat = (obs.tick < mem.regroup_until_tick || (!is_attacker && obs.tick < mem.staging_pullback_until))
            && dist_sq(tank.x, tank.z, home_x, home_z) > 34.0 * 34.0;
        let nearest_enemy_tank = obs.enemy_units.iter()
            .filter(|e| e.kind == UnitKind::Tank && !obs.smoke_clouds.iter().any(|s| s.remaining_sec > 0.5 && (dist_sq(e.x, e.z, s.x, s.z) < s.radius * s.radius || dist_sq(tank.x, tank.z, s.x, s.z) < s.radius * s.radius)))
            .min_by(|a, b| dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z)));
        let shroud_et_d = mem.recent_shell_shooters.iter()
            .filter(|&&(sx, sz, _)| !obs.smoke_clouds.iter().any(|s| s.remaining_sec > 0.5 && (dist_sq(sx, sz, s.x, s.z) < s.radius * s.radius || dist_sq(tank.x, tank.z, s.x, s.z) < s.radius * s.radius)))
            .map(|&(sx, sz, _)| dist_sq(tank.x, tank.z, sx, sz).sqrt()).min_by(f32::total_cmp).unwrap_or(999.0);
        let nearest_et_d = nearest_enemy_tank.map(|e| dist_sq(tank.x, tank.z, e.x, e.z).sqrt()).unwrap_or(999.0).min(shroud_et_d);
        let et_cr = nearest_enemy_tank.map_or(48.5, |e| cannon_range_at(obs, e.x, e.z));
        let live_cannon_on_us = nearest_et_d < et_cr + 0.5;

        if try_tank_survival_and_maneuver(&ctx, mem, tank, nearest_enemy_tank, nearest_et_d, live_cannon_on_us, &mut lof_used, &mut free_factories, out_cmds) { continue; }
        let defending_own_bldg = obs.my_buildings.iter().chain(obs.ally_buildings.iter()).any(|b| b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 34.0 * 34.0);
        let rear_guard_clinch = nearest_et_d < 25.0 && tank.hp < tank.max_hp * 0.46;
        if active_regroup_retreat && !defending_own_bldg && !rear_guard_clinch {
            if (21.5..52.5).contains(&nearest_et_d) {
                if let Some((ex, ez)) = nearest_enemy_tank.map(|e| (e.x, e.z)).or_else(|| mem.recent_shell_shooters.iter().map(|&(sx, sz, _)| (sx, sz)).min_by(|a, b| dist_sq(tank.x, tank.z, a.0, a.1).total_cmp(&dist_sq(tank.x, tank.z, b.0, b.1)))) {
                    let (raw_x, raw_z) = step_clamped(obs, tank.x, tank.z, (tank.x - ex) * 0.86 + (home_x - tank.x) * 0.14, (tank.z - ez) * 0.86 + (home_z - tank.z) * 0.14, 0.5, 9.4, 5.0);
                    let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 3);
                    if mem.needs_move_order(tank, kx, kz, obs.tick, 14, 2.2) {
                        out_cmds.push(PrioritizedCmd::formation_move(CommandPriority::CriticalSurvival, obs.player_id, vec![tank.id], kx, kz, (ez - kz).atan2(ex - kx), 4.8));
                    }
                    continue;
                }
            }
            staging_tanks.push(tank.id);
            continue;
        }
        let my_cr = cannon_range_at(obs, tank.x, tank.z) - 0.5;
        let enemy_bldg_in_cannon = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < my_cr * my_cr);
        let Ok(close_baz_cnt) = try_tank_kite_bazookas_or_space(&ctx, mem, tank, defending_own_bldg, enemy_bldg_in_cannon, nearest_enemy_tank, nearest_et_d, live_cannon_on_us, out_cmds) else { continue; };

        if tank.is_moving() && mem.lof_sidestep_until.get(&tank.id).is_some_and(|&u| obs.tick < u) { continue; }

        let enemy_prod_in_range = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < (my_cr + 0.3).powi(2));
        if try_tank_fire_or_siege(&ctx, mem, tank, is_attacker, defending_own_bldg, enemy_prod_in_range, close_baz_cnt, &mut eng_snipes_assigned, &mut inf_snipes_assigned, &mut tank_attack_batches, out_cmds) { continue; }
        if !tank.is_moving() && obs.enemy_units.iter().any(|e| !e.kind.is_air() && !e.is_fortified() && (29.5 * 29.5..=46.5 * 46.5).contains(&dist_sq(tank.x, tank.z, e.x, e.z))) { continue; }
        if mem.raid_tank_ids.contains(&tank.id) { raid_tanks.push(tank.id); }
        else if is_attacker { attack_tanks.push(tank.id); } else { staging_tanks.push(tank.id); }
    }

    for (tid, uids) in tank_attack_batches { out_cmds.push(PrioritizedCmd::attack(CommandPriority::TacticalMicro, obs.player_id, uids, tid, 0.0, 0.0)); }
    if !raid_tanks.is_empty() {
        if let Some(d) = mem.raid_derrick_id.and_then(|did| obs.oil_derricks.iter().find(|d| d.id == did)) {
            let (ox, oz) = opp_base(obs, home_x, home_z);
            let (rcx, rcz) = unit_group_centroid(&tanks, &raid_tanks, home_x, home_z);
            let (dx, dz, step_d) = if d.team == obs.team_id { (home_x - d.x, home_z - d.z, 10.0) } else { (ox - d.x, oz - d.z, 11.0) };
            let (mut gx, mut gz) = step_clamped(obs, d.x, d.z, dx, dz, 1.0, step_d, 6.0);
            let (mx, mz) = ((rcx + d.x) * 0.5, (rcz + d.z) * 0.5);
            if d.team != obs.team_id && dist_sq(rcx, rcz, d.x, d.z) > 46.0 * 46.0 && obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, mx, mz) < 42.0 * 42.0) {
                let ho_d = dist_sq(home_x, home_z, ox, oz).sqrt().max(1.0);
                let (ux, uz) = ((ox - home_x) / ho_d, (oz - home_z) / ho_d);
                let lat = (d.x - home_x) * uz - (d.z - home_z) * ux;
                let sgn = if lat >= 0.0 { 1.0 } else { -1.0 };
                (gx, gz) = clamp_map(obs, mx + uz * sgn * 48.0, mz - ux * sgn * 48.0, 7.0);
            }
            let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Tank, gx, gz, 8);
            let rf = mem.filter_stale_moves(&tanks, raid_tanks, px, pz, obs.tick, |_| 36, 3.8);
            if !rf.is_empty() {
                out_cmds.push(PrioritizedCmd::move_or_form(CommandPriority::ArmyMovement, obs.player_id, rf.clone(), px, pz, rf.len() >= 2, (oz - pz).atan2(ox - px), 4.6));
            }
        }
    }
    if !recall_tanks.is_empty() {
        let (btx, btz) = mem.base_threat_pos.unwrap_or((home_x, home_z));
        let rf = mem.filter_stale_moves(&tanks, recall_tanks, btx, btz, obs.tick, |_| 18, 4.0);
        if !rf.is_empty() {
            let (rcx, rcz) = unit_group_centroid(&tanks, &rf, home_x, home_z);
            out_cmds.push(PrioritizedCmd::move_or_form(CommandPriority::CriticalSurvival, obs.player_id, rf.clone(), btx, btz, rf.len() >= 2, (btz - rcz).atan2(btx - rcx), 4.4));
        }
    }
    if !attack_tanks.is_empty() { march_attack_tanks(obs, mem, &tanks, &team_tanks, attack_tanks, home_x, home_z, out_cmds); }
    if !staging_tanks.is_empty() { march_staging_tanks(obs, mem, &tanks, staging_tanks, home_x, home_z, out_cmds); }
}
