//! Per-unit Tank micro: rear-armor-safe dock/pullback, LOF sidestep, 54t focus fire, and siege.

use std::collections::BTreeMap;
use rts_sim::types::{BuildingKind, FowState, UnitKind, NEUTRAL_ID};
use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::genes::Params;
use super::march::{march_attack_tanks, march_staging_tanks};
use super::memory::TacticalMemory;
use super::orders::{PrioritizedCmd, ORDER_ATTACK};
use super::recon::{
    civ_extra_r, clamp_map, dist_sq, has_teammate, optimal_tank_siege_standoff,
    pick_ground_combat_target, siege_arc_point, step_clamped, vanguard_tank_centroid,
};

pub fn micro_tanks(obs: &BotObservation<'_>, mem: &mut TacticalMemory, params: &Params, out_cmds: &mut Vec<PrioritizedCmd>) {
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

    let tanks: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    if tanks.is_empty() { return; }

    let (home_x, home_z) = mem.home(obs);
    let (vanguard_obj_x, vanguard_obj_z) = pick_ground_combat_target(obs, mem, true, true);
    let team_tanks: Vec<ObservedUnit> = tanks.iter().copied().chain(obs.ally_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && !u.is_docked())).collect();
    let team_tank_ids: Vec<u32> = team_tanks.iter().map(|t| t.id).collect();
    let (all_tcx, all_tcz) = vanguard_tank_centroid(&team_tanks, &team_tank_ids, vanguard_obj_x, vanguard_obj_z, home_x, home_z);

    let mut free_factories: Vec<&ObservedBuilding> = obs.my_buildings.iter().filter(|b| {
        b.kind == BuildingKind::Factory && b.is_complete() && !b.is_repairing_unit() && b.hp > b.max_hp * 0.58
            && !obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, b.x, b.z) < 25.0 * 25.0)
            && !mem.docking_vehicles.values().any(|&(bid, _)| bid == b.id)
    }).collect();

    let shared_focus_tank_id = obs.enemy_units.iter()
        .filter(|e| e.kind == UnitKind::Tank && dist_sq(all_tcx, all_tcz, e.x, e.z) < 56.0 * 56.0 && !obs.smoke_clouds.iter().any(|s| s.remaining_sec > 0.5 && dist_sq(e.x, e.z, s.x, s.z) < s.radius * s.radius))
        .min_by(|a, b| ((a.hp / a.max_hp.max(1.0)) * 38.0 + dist_sq(all_tcx, all_tcz, a.x, a.z).sqrt() * 0.42).total_cmp(&((b.hp / b.max_hp.max(1.0)) * 38.0 + dist_sq(all_tcx, all_tcz, b.x, b.z).sqrt() * 0.42)))
        .map(|e| e.id);

    let (mut attack_tanks, mut staging_tanks, mut eng_snipes_assigned) = (Vec::new(), Vec::new(), 0usize);
    let mut tank_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let (has_tm, vis_enemy_tanks_all) = (has_teammate(obs), obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count());

    for tank in &tanks {
        let is_attacker = mem.is_attacker(tank.id);
        let active_regroup_retreat = obs.tick < mem.regroup_until_tick && dist_sq(tank.x, tank.z, home_x, home_z) > 58.0 * 58.0;
        if mem.dodge_artillery(obs, out_cmds, tank, home_x, home_z, 17.8, 20.5, 5.0) { continue; }

        if let Some(&(bid, issued_t)) = mem.docking_vehicles.get(&tank.id) {
            if let Some(fac) = obs.my_buildings.iter().find(|b| b.id == bid && b.is_complete()) {
                if !fac.is_repairing_unit() && obs.tick.saturating_sub(issued_t) > 140 && !tank.is_busy && !tank.is_moving() {
                    out_cmds.push(PrioritizedCmd::dock_vehicle(obs.player_id, tank.id, fac.id, fac.x, fac.z));
                }
                continue;
            }
        }

        let nearest_enemy_tank = obs.enemy_units.iter()
            .filter(|e| e.kind == UnitKind::Tank && !obs.smoke_clouds.iter().any(|s| s.remaining_sec > 0.5 && (dist_sq(e.x, e.z, s.x, s.z) < s.radius * s.radius || dist_sq(tank.x, tank.z, s.x, s.z) < s.radius * s.radius)))
            .min_by(|a, b| dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z)));
        let nearest_et_d = nearest_enemy_tank.map(|e| dist_sq(tank.x, tank.z, e.x, e.z).sqrt()).unwrap_or(999.0);
        let spotted_for_cannons = nearest_et_d <= 31.8
            || obs.enemy_units.iter().any(|e| {
                let vr = match e.kind { UnitKind::Infantry => 28.0, UnitKind::Helicopter => 40.0, UnitKind::Engineer => 22.5, UnitKind::Tank => 31.8 };
                dist_sq(tank.x, tank.z, e.x, e.z) <= vr * vr
            })
            || obs.enemy_buildings.iter().any(|b| dist_sq(tank.x, tank.z, b.x, b.z) <= 21.0 * 21.0)
            || obs.oil_derricks.iter().any(|d| d.team != obs.team_id && d.team != NEUTRAL_ID && dist_sq(tank.x, tank.z, d.x, d.z) <= 11.5 * 11.5);
        let live_cannon_on_us = nearest_et_d < 51.5 && spotted_for_cannons;

        if !free_factories.is_empty() && (team_tanks.len() >= 2 || nearest_et_d >= 54.5) {
            let rear_safe = !live_cannon_on_us || free_factories.iter().any(|f| dist_sq(tank.x, tank.z, f.x, f.z) <= 18.0 * 18.0);
            let combat_dock = tank.hp < tank.max_hp * params.combat_dock_hp && rear_safe && free_factories.iter().any(|f| dist_sq(tank.x, tank.z, f.x, f.z) <= 245.0 * 245.0);
            let topoff_dock = tank.hp < tank.max_hp * 0.72 && nearest_et_d >= 54.5 && !obs.enemy_units.iter().any(|e| dist_sq(tank.x, tank.z, e.x, e.z) < 30.0 * 30.0) && free_factories.iter().any(|f| dist_sq(tank.x, tank.z, f.x, f.z) <= 44.0 * 44.0);
            if combat_dock || topoff_dock {
                let idx = free_factories.iter().enumerate().min_by(|(_, a), (_, b)| dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))).map(|(i, _)| i).unwrap();
                let fac = free_factories.swap_remove(idx);
                out_cmds.push(PrioritizedCmd::dock_vehicle(obs.player_id, tank.id, fac.id, fac.x, fac.z));
                continue;
            }
        }

        if tank.hp >= tank.max_hp * 0.52 {
            if let Some(sc) = obs.smoke_clouds.iter().find(|s| s.remaining_sec > 1.0 && dist_sq(tank.x, tank.z, s.x, s.z) < (s.radius + 0.6).powi(2)) {
                let (raw_x, raw_z) = step_clamped(obs, sc.x, sc.z, -(home_z - sc.z), home_x - sc.x, 1.0, (if tank.id.is_multiple_of(2) { 1.0 } else { -1.0 }) * (sc.radius + 2.8), 5.0);
                let (ox, oz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 6);
                mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, tank, ox, oz, 16, 2.2);
                continue;
            }
        }

        if tank.hp < tank.max_hp * 0.47 { mem.wounded_tank_until.insert(tank.id, obs.tick + 80); }
        if tank.hp < tank.max_hp * 0.495 && !live_cannon_on_us && mem.wounded_tank_until.get(&tank.id).is_some_and(|&u| obs.tick < u)
            && team_tanks.iter().any(|o| o.id != tank.id && o.hp > o.max_hp * 0.54 && dist_sq(o.x, o.z, tank.x, tank.z) < 34.0 * 34.0)
        {
            let standoff = if tank.hp < tank.max_hp * 0.35 { 56.2_f32 } else { 46.2_f32 };
            let threat = if let Some(et) = nearest_enemy_tank { (nearest_et_d < standoff - 1.2).then_some((et.x, et.z, standoff)) }
                else { obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && (e.is_fortified() || (!e.is_moving() && !e.is_fortifying())) && dist_sq(tank.x, tank.z, e.x, e.z) < 31.2 * 31.2).min_by(|a, b| dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))).map(|ie| (ie.x, ie.z, 33.8_f32)) };
            if let Some((th_x, th_z, safe_r)) = threat {
                let (raw_x, raw_z) = step_clamped(obs, th_x, th_z, (tank.x - th_x) + (home_x - tank.x) * 0.28, (tank.z - th_z) + (home_z - tank.z) * 0.28, 0.5, safe_r, 5.0);
                let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 6);
                if mem.needs_move_order(tank, kx, kz, obs.tick, 18, 2.6) {
                    out_cmds.push(PrioritizedCmd::formation_move(CommandPriority::CriticalSurvival, obs.player_id, vec![tank.id], kx, kz, (th_z - kz).atan2(th_x - kx), 4.4));
                }
                continue;
            }
        }

        if tank.is_lof_blocked() && (!tank.is_moving() || mem.last_unit_order.get(&tank.id).is_some_and(|o| o.kind_tag == ORDER_ATTACK && obs.tick.saturating_sub(o.tick) >= 18)) {
            let ref_pt = nearest_enemy_tank.map(|e| (e.x, e.z))
                .or_else(|| obs.enemy_buildings.iter().filter(|b| b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 55.0 * 55.0).min_by(|a, b| dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))).map(|b| (b.x, b.z)))
                .unwrap_or((vanguard_obj_x, vanguard_obj_z));
            let (fdx, fdz) = (ref_pt.0 - tank.x, ref_pt.1 - tank.z);
            let fd = (fdx * fdx + fdz * fdz).sqrt().max(1.0);
            let (perp_x, perp_z) = (-fdz / fd, fdx / fd);
            let blocker_cross = obs.my_units.iter().chain(obs.ally_units.iter()).filter(|o| o.id != tank.id && !o.kind.is_air() && !o.is_docked() && dist_sq(o.x, o.z, tank.x, tank.z) < 9.5 * 9.5).min_by(|a, b| dist_sq(a.x, a.z, tank.x, tank.z).total_cmp(&dist_sq(b.x, b.z, tank.x, tank.z))).map(|b| (b.x - tank.x) * perp_x + (b.z - tank.z) * perp_z);
            let side = match blocker_cross { Some(bc) if bc > 0.05 => -1.0, Some(bc) if bc < -0.05 => 1.0, _ if tank.id.is_multiple_of(2) => 1.0, _ => -1.0 };
            let (raw_x, raw_z) = clamp_map(obs, tank.x + perp_x * side * 5.0 + (fdx / fd) * 0.8, tank.z + perp_z * side * 5.0 + (fdz / fd) * 0.8, 5.0);
            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 5);
            if mem.needs_move_order(tank, sx, sz, obs.tick, 34, 2.2) {
                mem.lof_sidestep_until.insert(tank.id, obs.tick + 22);
                out_cmds.push(PrioritizedCmd::formation_move(CommandPriority::TacticalMicro, obs.player_id, vec![tank.id], sx, sz, fdz.atan2(fdx), 4.6));
                continue;
            }
        }

        let crush_victim = (tank.hp >= tank.max_hp * 0.52).then(|| {
            obs.enemy_units.iter().filter(|e| {
                let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer) && !e.is_fortified() && (!e.is_fortifying() || d2 < 7.5 * 7.5) && !e.is_garrisoned() && d2 < 14.0 * 14.0
                    && obs.terrain.is_terrain_passable(UnitKind::Tank, e.x, e.z)
                    && obs.enemy_units.iter().filter(|o| o.kind == UnitKind::Infantry && !o.is_garrisoned() && dist_sq(o.x, o.z, e.x, e.z) < 14.0 * 14.0).count() < 2
                    && (e.kind == UnitKind::Engineer || !obs.enemy_units.iter().any(|o| o.kind == UnitKind::Tank && dist_sq(o.x, o.z, e.x, e.z) < 18.0 * 18.0))
                    && !obs.enemy_buildings.iter().any(|eb| eb.kind.is_production() && dist_sq(e.x, e.z, eb.x, eb.z) < 6.0 * 6.0 && tanks.iter().filter(|a| dist_sq(a.x, a.z, eb.x, eb.z) < 26.0 * 26.0).count() >= 2)
            }).min_by(|a, b| (dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * if a.kind == UnitKind::Engineer { 0.72 } else { 1.0 }).total_cmp(&(dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * if b.kind == UnitKind::Engineer { 0.72 } else { 1.0 })))
        }).flatten();
        if let Some(victim) = crush_victim {
            let mut target = (victim.x, victim.z);
            for over in [2.4_f32, 1.3, 0.7] {
                let (ox, oz) = step_clamped(obs, victim.x, victim.z, victim.x - tank.x, victim.z - tank.z, 0.5, over, 4.0);
                if obs.terrain.is_terrain_passable(UnitKind::Tank, ox, oz) { target = (ox, oz); break; }
            }
            mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, tank, target.0, target.1, 10, 1.4);
            continue;
        }

        let defending_own_bldg = obs.my_buildings.iter().chain(obs.ally_buildings.iter()).any(|b| b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 26.0 * 26.0);
        let enemy_bldg_in_cannon = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 53.0 * 53.0);
        let ally_r = if has_tm { 34.0 } else { 24.0 };
        let local_ally_tanks = team_tanks.iter().filter(|o| dist_sq(o.x, o.z, tank.x, tank.z) < ally_r * ally_r).count().max(1);
        let (mut threat_sx, mut threat_sz, mut close_baz_cnt) = (0.0_f32, 0.0_f32, 0usize);
        for e in &obs.enemy_units {
            if e.kind == UnitKind::Infantry && !e.is_garrisoned() && (e.is_fortified() || (!e.is_moving() && !e.is_fortifying())) && dist_sq(tank.x, tank.z, e.x, e.z) < 28.4 * 28.4 {
                threat_sx += e.x; threat_sz += e.z; close_baz_cnt += 1;
            }
        }
        for &cid in mem.contested_civ_buildings.keys() {
            if let Some(c) = obs.civilian_buildings.iter().find(|b| b.id == cid).filter(|c| dist_sq(tank.x, tank.z, c.x, c.z) < (28.6 + civ_extra_r(c)).powi(2)) {
                threat_sx += c.x * 2.0; threat_sz += c.z * 2.0; close_baz_cnt += 2;
            }
        }
        let overwhelming_here = (team_tanks.len() >= 4 && vis_enemy_tanks_all == 0 && close_baz_cnt <= team_tanks.len()) || (team_tanks.len() >= 6 && team_tanks.len() >= vis_enemy_tanks_all * 2 + 2);
        if !defending_own_bldg && !overwhelming_here && !live_cannon_on_us && close_baz_cnt >= 2 {
            let (ex, ez) = (threat_sx / (close_baz_cnt as f32), threat_sz / (close_baz_cnt as f32));
            let (raw_x, raw_z) = step_clamped(obs, ex, ez, (tank.x - ex) + (home_x - tank.x) * 0.30, (tank.z - ez) + (home_z - tank.z) * 0.30, 0.5, 32.4, 5.0);
            let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 6);
            let keeps_et = nearest_enemy_tank.is_none_or(|et| dist_sq(kx, kz, et.x, et.z) <= 51.5 * 51.5);
            let allow_bldg_step = !enemy_bldg_in_cannon || (!has_tm && obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(kx, kz, b.x, b.z) <= 52.0 * 52.0));
            let heavy_baz = if has_tm { close_baz_cnt >= 5 && close_baz_cnt >= local_ally_tanks * 2 } else { close_baz_cnt >= 4 && close_baz_cnt >= local_ally_tanks + 2 };
            if (allow_bldg_step && nearest_et_d >= 49.0 && close_baz_cnt >= 2) || (close_baz_cnt >= 3 && allow_bldg_step && keeps_et) || heavy_baz {
                let face_pt = nearest_enemy_tank.map(|et| (et.x, et.z)).unwrap_or((ex, ez));
                if mem.needs_move_order(tank, kx, kz, obs.tick, 20, 2.6) {
                    out_cmds.push(PrioritizedCmd::formation_move(CommandPriority::TacticalMicro, obs.player_id, vec![tank.id], kx, kz, (face_pt.1 - kz).atan2(face_pt.0 - kx), 4.2));
                }
                continue;
            }
        }

        if let Some(eb) = obs.enemy_buildings.iter().find(|b| b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 6.5 * 6.5 && obs.my_units.iter().chain(obs.ally_units.iter()).any(|a| a.id != tank.id && matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter) && dist_sq(a.x, a.z, b.x, b.z) < 28.0 * 28.0)) {
            let (bx, bz) = siege_arc_point(obs, eb.x, eb.z, home_x, home_z, optimal_tank_siege_standoff(obs, eb), false);
            mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, tank, bx, bz, 18, 2.4);
            continue;
        }

        if active_regroup_retreat && (!live_cannon_on_us || nearest_et_d >= 46.0) { staging_tanks.push(tank.id); continue; }
        if tank.is_moving() && mem.lof_sidestep_until.get(&tank.id).is_some_and(|&u| obs.tick < u) { continue; }

        let enemy_tank_near = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < 53.8 * 53.8);
        let enemy_prod_in_range = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 53.5 * 53.5);
        let prev_tid = mem.last_unit_order.get(&tank.id).filter(|o| o.kind_tag == ORDER_ATTACK).map(|o| o.target_id);
        let prio_unit = obs.enemy_units.iter().filter(|e| {
            let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
            if d2 >= 53.6 * 53.6 || (d2 > 3.5 * 3.5 && obs.smoke_clouds.iter().any(|s| s.remaining_sec > 0.5 && dist_sq(e.x, e.z, s.x, s.z) < s.radius * s.radius)) { return false; }
            match e.kind {
                UnitKind::Tank => true,
                UnitKind::Engineer => !enemy_tank_near || (e.is_working() && eng_snipes_assigned < 2),
                UnitKind::Infantry => !e.is_fortified() && !e.is_garrisoned() && !enemy_tank_near && (!enemy_prod_in_range || defending_own_bldg),
                _ => false,
            }
        }).min_by(|a, b| {
            let sc = |e: &ObservedUnit| {
                let (d, stick) = (dist_sq(tank.x, tank.z, e.x, e.z).sqrt(), if prev_tid == Some(e.id) { -3.5 } else { 0.0 });
                match e.kind {
                    UnitKind::Tank => (e.hp / e.max_hp.max(1.0)) * 34.0 + d * 0.35 + if Some(e.id) == shared_focus_tank_id { -32.0 } else { 0.0 } + stick,
                    UnitKind::Engineer => d * 0.42 + 12.0 + if e.is_working() { -14.0 } else { 0.0 } + stick,
                    _ => (e.hp / e.max_hp.max(1.0)) * 12.0 + d * 0.45 + 24.0 + stick,
                }
            };
            sc(a).total_cmp(&sc(b))
        });
        if let Some(target) = prio_unit {
            if target.kind == UnitKind::Engineer { eng_snipes_assigned += 1; }
            if mem.needs_attack_order(tank, target.id, obs.tick, 26) { tank_attack_batches.entry(target.id).or_default().push(tank.id); }
            continue;
        }

        if !enemy_tank_near && close_baz_cnt == 0 && tank.hp > tank.max_hp * 0.60 {
            if let Some(sc) = obs.visible_scrap.iter().filter(|s| {
                s.credit_value >= 200 && dist_sq(tank.x, tank.z, s.x, s.z) < 8.0 * 8.0 && dist_sq(home_x, home_z, s.x, s.z) > 115.0 * 115.0
                    && (obs.enemy_units.iter().any(|e| e.kind == UnitKind::Engineer && dist_sq(e.x, e.z, s.x, s.z) < 24.0 * 24.0) || obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(b.x, b.z, s.x, s.z) < 28.0 * 28.0))
                    && obs.terrain.is_terrain_passable(UnitKind::Tank, s.x, s.z)
            }).min_by(|a, b| dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))) {
                mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, tank, sc.x, sc.z, 18, 0.9);
                continue;
            }
        }

        if !enemy_tank_near {
            if let Some(bunker) = obs.civilian_buildings.iter().filter(|c| {
                let quick = (c.hp - c.max_hp * 0.25) <= 1350.0 || dist_sq(tank.x, tank.z, c.x, c.z) < (29.0 + civ_extra_r(c)).powi(2);
                c.team != obs.team_id && c.hp > c.max_hp * 0.25 && (!enemy_prod_in_range || quick) && mem.contested_civ_buildings.contains_key(&c.id) && dist_sq(tank.x, tank.z, c.x, c.z) < 53.5 * 53.5
            }).min_by(|a, b| (dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.55 + (a.hp - a.max_hp * 0.25).max(0.0) * 0.025).total_cmp(&(dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.55 + (b.hp - b.max_hp * 0.25).max(0.0) * 0.025))) {
                if mem.needs_attack_order(tank, bunker.id, obs.tick, 32) { tank_attack_batches.entry(bunker.id).or_default().push(tank.id); }
                continue;
            }
        }

        let siege_bldg = obs.enemy_buildings.iter().filter(|b| {
            let direct = obs.fow_at(b.x, b.z) == FowState::Visible && dist_sq(tank.x, tank.z, b.x, b.z) <= 53.2 * 53.2;
            let finish = b.hp < b.max_hp * if tanks.len() >= 3 { 0.55 } else { 0.40 };
            let guarded = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, b.x, b.z) < 30.0 * 30.0);
            b.kind.is_production() && (is_attacker || dist_sq(tank.x, tank.z, b.x, b.z) < 53.8 * 53.8) && (direct || finish || tanks.len() >= vis_enemy_tanks_all + 2 || (!enemy_tank_near && !guarded))
        }).min_by(|a, b| {
            let kw = |k: BuildingKind| match k { BuildingKind::Factory => 0.0, BuildingKind::Helipad => 2.0, _ => 7.0 };
            (dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.65 + (a.hp / a.max_hp.max(1.0)) * 34.0 + kw(a.kind)).total_cmp(&(dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.65 + (b.hp / b.max_hp.max(1.0)) * 34.0 + kw(b.kind)))
        });
        if let Some(bldg) = siege_bldg.filter(|b| obs.fow_at(b.x, b.z) == FowState::Visible && dist_sq(tank.x, tank.z, b.x, b.z) <= 53.0 * 53.0) {
            if mem.needs_attack_order(tank, bldg.id, obs.tick, 36) { tank_attack_batches.entry(bldg.id).or_default().push(tank.id); }
            continue;
        }

        if !enemy_tank_near {
            if let Some(civ) = obs.civilian_buildings.iter().filter(|c| c.team != obs.team_id && mem.contested_civ_buildings.contains_key(&c.id) && dist_sq(tank.x, tank.z, c.x, c.z) < 62.0 * 62.0).min_by(|a, b| (dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.65 + (a.hp / a.max_hp.max(1.0)) * 40.0).total_cmp(&(dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.65 + (b.hp / b.max_hp.max(1.0)) * 40.0))) {
                if mem.needs_attack_order(tank, civ.id, obs.tick, 38) { tank_attack_batches.entry(civ.id).or_default().push(tank.id); }
                continue;
            }
            if !enemy_prod_in_range {
                let fort_blockers: Vec<&ObservedUnit> = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && e.is_fortified() && dist_sq(tank.x, tank.z, e.x, e.z) < 52.5 * 52.5).collect();
                if let Some(fb) = fort_blockers.iter().copied().min_by(|a, b| (a.hp * 0.5 + dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.4).total_cmp(&(b.hp * 0.5 + dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.4))) {
                    let overwhelming = (team_tanks.len() >= 4 && vis_enemy_tanks_all == 0 && fort_blockers.len() <= team_tanks.len()) || (team_tanks.len() >= 6 && team_tanks.len() >= vis_enemy_tanks_all * 2 + 3);
                    if !overwhelming && (29.0 * 29.0..=32.5 * 32.5).contains(&dist_sq(tank.x, tank.z, fb.x, fb.z)) {
                        if mem.needs_attack_order(tank, fb.id, obs.tick, 36) { tank_attack_batches.entry(fb.id).or_default().push(tank.id); }
                        continue;
                    }
                }
            }
        }

        if !tank.is_moving() && obs.enemy_units.iter().any(|e| !e.kind.is_air() && !e.is_fortified() && (29.5 * 29.5..=51.5 * 51.5).contains(&dist_sq(tank.x, tank.z, e.x, e.z))) { continue; }
        if is_attacker { attack_tanks.push(tank.id); } else { staging_tanks.push(tank.id); }
    }

    for (tid, uids) in tank_attack_batches { out_cmds.push(PrioritizedCmd::attack(CommandPriority::TacticalMicro, obs.player_id, uids, tid, 0.0, 0.0)); }
    if !attack_tanks.is_empty() { march_attack_tanks(obs, mem, &tanks, &team_tanks, attack_tanks, home_x, home_z, out_cmds); }
    if !staging_tanks.is_empty() { march_staging_tanks(obs, mem, &tanks, staging_tanks, home_x, home_z, out_cmds); }
}
