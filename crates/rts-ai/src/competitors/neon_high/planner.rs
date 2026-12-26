//! Adaptive macro unit production (`QueueUnit`) and initial rally point placement (`SetRally`).

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};
use rts_sim::vars::{defaults, DefaultStats};

use crate::apm::CommandPriority;
use crate::observe::BotObservation;
use super::build_site::{desired_next_building, TechFocus};
use super::genes::Params;
use super::helpers::{has_complete, in_r, push_queue, step_along, CmdVec};
use super::state::TacticalMemory;

struct EarlyDefensePlan {
    dyn_def_inf: usize,
    desired_engs: usize,
    adv_rush: bool,
    act_rush: bool,
    enemy_camping: bool,
}

/// Compute anti-rush Infantry floor, desired Engineer count, and camp/blind flags.
#[allow(clippy::too_many_arguments)]
fn compute_early_defense(obs: &BotObservation<'_>, mem: &TacticalMemory, has_fac: bool, allow_heavy: bool, budget: f32, inf_cnt: usize, tank_cnt: usize) -> EarlyDefensePlan {
    let small_map = obs.map_width.min(obs.map_height) <= 210;
    let (is_2v2, ts) = (mem.is_2v2(), mem.team_size().max(1));
    let enemy_camping = obs.my_buildings.iter().any(|b| {
        let close = obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && in_r(e.x, e.z, b.x, b.z, 17.5)).count();
        let hit_unbuilt = !b.is_complete() && mem.bldg_under_fire_until.get(&b.id).is_some_and(|&u| obs.tick < u);
        (b.kind == BuildingKind::Barracks && close >= 2) || (!b.is_complete() && close >= 1) || hit_unbuilt
    });
    let base_min_inf = 3;
    let adv_rush = !has_fac && (mem.intel.enemy_rush_advancing || mem.intel.enemy_inf_near_base >= 4 * ts);
    let act_rush = !has_fac && !mem.intel.rush_repelled && (mem.intel.enemy_inf_rush || adv_rush);
    let peak_inf = mem.intel.enemy_inf_peak.max(mem.intel.enemy_inf_near_base).div_ceil(ts);
    let dyn_def_inf = if mem.intel.enemy_air_near_base > 0 || mem.intel.enemy_has_air {
        base_min_inf.max(if is_2v2 { 5 } else { 6 })
    } else if adv_rush {
        if is_2v2 { ((peak_inf * 2 / 3) + 3).clamp(8, 12) } else { ((peak_inf * 2 / 3) + 4).clamp(11, 15) }
    } else if act_rush {
        if peak_inf >= 10 {
            if is_2v2 { ((peak_inf * 2 / 3) + 1).clamp(7, 10) } else { ((peak_inf * 2 / 3) + 2).clamp(10, 13) }
        } else if is_2v2 { 6 } else if small_map { 9 } else { 8 }
    } else if !has_fac && mem.intel.enemy_inf_rush {
        if is_2v2 { 6 } else { 8 }
    } else if mem.intel.enemy_inf_near_base >= 3 * ts {
        base_min_inf.max(5)
    } else if mem.intel.enemy_tanks_near_base > 0 && !has_fac {
        6
    } else {
        base_min_inf
    };

    // Keep Engineers lean & alive (2 early, 3 post-Factory for scrap & field repair) so credits flow into Tanks.
    let early_3rd_eng = !is_2v2 && !has_fac && !act_rush && !mem.intel.own_under_attack && inf_cnt >= 2 && budget < 1150.0;
    let want_3rd_eng = has_fac && !mem.intel.own_under_attack && if is_2v2 {
        (tank_cnt >= 4 && !mem.remembered_scrap.is_empty() && budget >= 260.0) || (tank_cnt >= 7 && budget >= 480.0)
    } else {
        tank_cnt >= 3 && (budget >= 400.0 || !mem.remembered_scrap.is_empty() || mem.intel.has_unowned_derrick)
    };
    let desired_engs = if !allow_heavy { 1 }
        else if enemy_camping { usize::from(inf_cnt >= 4) }
        else if want_3rd_eng || early_3rd_eng || mem.intel.own_bldg_taking_heavy_dmg { 3 }
        else { 2 };

    EarlyDefensePlan { dyn_def_inf, desired_engs, adv_rush, act_rush, enemy_camping }
}

/// Compute credit reservation required to build the next tech structure without stalling defense.
#[allow(clippy::too_many_arguments)]
fn compute_tech_reserve(obs: &BotObservation<'_>, mem: &TacticalMemory, next_bldg: Option<(BuildingKind, f32)>, has_fac: bool, budget: f32, eng_cnt: usize, inf_cnt: usize, def: &EarlyDefensePlan) -> f32 {
    let (is_2v2, ts) = (mem.is_2v2(), mem.team_size().max(1));
    match next_bldg {
        Some((BuildingKind::Barracks, _)) | None => 0.0,
        Some((BuildingKind::Helipad, cost)) => {
            if !mem.intel.own_under_attack && inf_cnt >= 4 && (mem.saving_helipad_latch || (inf_cnt >= def.dyn_def_inf && eng_cnt >= 1)) { cost } else { 0.0 }
        }
        Some((_, cost)) if has_fac => if !mem.intel.own_under_attack && inf_cnt >= 5 && eng_cnt >= 1 { cost } else { 0.0 },
        Some((_, cost)) => {
            let have_def = inf_cnt >= def.dyn_def_inf && (eng_cnt >= 2 || def.enemy_camping);
            let crit_danger = obs.my_buildings.iter().any(|b| b.is_complete() && b.hp < b.max_hp * 0.48) && inf_cnt < 11;
            let bar_ok = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Barracks && b.is_complete() && b.hp > b.max_hp * 0.48);
            let escape_camp = def.adv_rush && mem.intel.enemy_inf_near_base >= 8 && inf_cnt <= 5 && eng_cnt >= 1 && budget >= (cost - 550.0) && bar_ok;
            let close_lock = escape_camp || if def.adv_rush {
                budget >= (cost - 700.0) && eng_cnt >= 1 && inf_cnt >= 12 && mem.intel.enemy_inf_near_base < 12 && !crit_danger
            } else if def.act_rush {
                budget >= (cost - 650.0) && eng_cnt >= 1 && inf_cnt >= def.dyn_def_inf.min(11) && !crit_danger
            } else {
                budget >= (cost - 550.0) && eng_cnt >= 1 && (inf_cnt >= 2 || (inf_cnt >= 1 && budget >= cost - 420.0)) && !crit_danger
            };
            let min_mid_inf = if mem.intel.enemy_inf_rush { if is_2v2 { 6 } else { 8 } } else if budget >= 1150.0 { 1 } else { 2 };
            let mid_lock = !def.act_rush && budget >= 850.0 && eng_cnt >= 2 && inf_cnt >= min_mid_inf && mem.intel.enemy_total_near_base < 3 * ts && !crit_danger;
            if have_def || close_lock || mid_lock { cost } else { 0.0 }
        }
    }
}

pub fn plan_production(obs: &BotObservation<'_>, mem: &TacticalMemory, params: &Params, focus: TechFocus, allow_heavy: bool, rally_target: (f32, f32), out_cmds: &mut CmdVec) {
    let mut eng_cnt = mem.queued_count(UnitKind::Engineer);
    let mut inf_cnt = mem.queued_count(UnitKind::Infantry);
    let mut tank_cnt = mem.queued_count(UnitKind::Tank);
    let mut heli_cnt = mem.queued_count(UnitKind::Helicopter);
    for u in &obs.my_units {
        match u.kind {
            UnitKind::Engineer => eng_cnt += 1,
            UnitKind::Infantry => inf_cnt += 1,
            UnitKind::Tank => tank_cnt += 1,
            UnitKind::Helicopter => heli_cnt += 1,
        }
    }

    let (eff_units, unit_cap) = (obs.effective_supply_used(), obs.economy.unit_cap as usize);
    for b in &obs.my_buildings {
        if b.kind.is_production() && !mem.rallied_buildings.contains(&b.id) {
            let (rx, rz) = step_along(obs, b.x, b.z, rally_target.0 - b.x, rally_target.1 - b.z, 1.0, 8.5, 5.0);
            out_cmds.push((CommandPriority::Housekeeping, PlayerCommand::SetRally { player_id: obs.player_id, building_id: b.id, x: rx, z: rz }));
        }
    }
    if eff_units >= unit_cap { return; }

    let mut budget = obs.economy.credits;
    let (has_fac, has_pad) = (has_complete(obs, BuildingKind::Factory), has_complete(obs, BuildingKind::Helipad));
    let has_fac_any = has_fac || obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory);
    let (is_2v2, ts) = (mem.is_2v2(), mem.team_size().max(1));
    let next_bldg = desired_next_building(obs, mem, focus, allow_heavy);
    let def = compute_early_defense(obs, mem, has_fac, allow_heavy, budget, inf_cnt, tank_cnt);
    let saving_tech = compute_tech_reserve(obs, mem, next_bldg, has_fac, budget, eng_cnt, inf_cnt, &def);

    let arty_res = if has_fac && mem.artillery_reserve_start_tick.is_some() && obs.economy.artillery_cooldown_sec <= 0.0 && !mem.intel.own_under_attack {
        defaults().artillery.cost
    } else { 0.0 };
    let mut avail = (budget - saving_tech.max(arty_res)).max(0.0);
    let mut rem_cap = unit_cap.saturating_sub(eff_units);

    let heavy_q = if allow_heavy { 2 } else { 1 };
    let bar_q = if allow_heavy && (budget >= 850.0 || def.act_rush || mem.intel.own_under_attack) { 2 } else { 1 };
    let air_only = mem.intel.enemy_has_air && !mem.intel.enemy_has_armor;
    let cap_u = |f: f32, k: UnitKind, lo: usize, hi: usize| ((unit_cap as f32 * f / k.supply_cost() as f32).round() as usize).clamp(lo, hi);
    let target_tanks = if !allow_heavy { 2 } else if air_only { if has_pad { 3 } else { 4 } }
        else if mem.intel.enemy_has_air && has_pad { cap_u(0.42, UnitKind::Tank, 4, 24) }
        else { cap_u(0.54, UnitKind::Tank, 6, 28) };
    let target_helis = if !allow_heavy { 1 } else if air_only { cap_u(0.30, UnitKind::Helicopter, 4, 16) }
        else if mem.intel.enemy_has_air || mem.intel.enemy_has_armor { cap_u(0.24, UnitKind::Helicopter, 3, 14) }
        else { cap_u(0.18, UnitKind::Helicopter, 2, 10) };

    let (mut need_res_tank, mut need_part_tank, mut need_res_heli) = (false, false, false);
    let mut res_heli_before_tank = 0.0_f32;
    let (h_sup, h_cost) = (UnitKind::Helicopter.supply_cost() as usize, UnitKind::Helicopter.credit_cost() as f32);
    for b in &obs.my_buildings {
        if rem_cap < h_sup || !b.is_complete() || b.queue_len >= heavy_q || b.kind != BuildingKind::Helipad || heli_cnt >= target_helis { continue; }
        let desired = if mem.intel.enemy_has_air || !has_fac { target_helis } else { ((tank_cnt + 1) / 2).max(2).min(target_helis) };
        if heli_cnt < desired {
            if avail >= h_cost {
                push_queue(out_cmds, obs.player_id, b.id, UnitKind::Helicopter);
                avail -= h_cost; budget -= h_cost; heli_cnt += 1; rem_cap -= h_sup;
            } else if b.queue_len == 0 && saving_tech <= 0.0 {
                need_res_heli = true;
                if tank_cnt >= 5 || mem.intel.enemy_has_air { res_heli_before_tank = h_cost; }
            }
        }
    }

    let mut tank_avail = (avail - res_heli_before_tank).max(0.0);
    let (t_sup, t_cost) = (UnitKind::Tank.supply_cost() as usize, UnitKind::Tank.credit_cost() as f32);
    for b in &obs.my_buildings {
        let ready_q = b.is_complete() || b.build_progress >= 0.65;
        if rem_cap < t_sup || !ready_q || b.queue_len >= heavy_q || b.kind != BuildingKind::Factory || tank_cnt >= target_tanks { continue; }
        let idle_exempt = has_fac && b.queue_len == 0 && mem.pending_build.is_none() && !mem.saving_helipad_latch
            && arty_res <= 0.0 && res_heli_before_tank <= 0.0 && saving_tech > 0.0 && budget >= t_cost && budget + 520.0 < saving_tech;
        if tank_avail >= t_cost || idle_exempt {
            push_queue(out_cmds, obs.player_id, b.id, UnitKind::Tank);
            tank_avail = (tank_avail - t_cost).max(0.0); avail = (avail - t_cost).max(0.0); budget -= t_cost; tank_cnt += 1; rem_cap -= t_sup;
        } else if saving_tech <= 0.0 && res_heli_before_tank <= 0.0 {
            if b.queue_len == 0 { need_res_tank = true; } else if b.queue_len == 1 { need_part_tank = true; }
        }
    }
    if has_fac_any && !has_fac && tank_cnt == 0 { need_res_tank = true; }

    let heavy_inf = mem.intel.enemy_inf_peak >= 12 * ts;
    let screen_base = if is_2v2 { params.min_inf_screen.saturating_sub(2).max(3) } else { params.min_inf_screen };
    let min_screen = if air_only { if is_2v2 { 7 } else { 10 } }
        else if mem.intel.enemy_has_air || mem.intel.enemy_air_near_base > 0 { if is_2v2 { 5 } else { 7 } }
        else if has_fac && tank_cnt >= 2 { screen_base + usize::from(heavy_inf) }
        else if has_fac { screen_base.min(3) + usize::from(heavy_inf) }
        else { def.dyn_def_inf };
    let heavy_res = if allow_heavy && (inf_cnt >= min_screen || (has_fac && need_res_tank && inf_cnt >= 3)) {
        if need_res_tank { t_cost } else if need_res_heli { h_cost } else if need_part_tank { t_cost } else { 0.0 }
    } else { 0.0 };

    let (i_sup, i_cost) = (UnitKind::Infantry.supply_cost() as usize, UnitKind::Infantry.credit_cost() as f32);
    let (e_sup, e_cost) = (UnitKind::Engineer.supply_cost() as usize, UnitKind::Engineer.credit_cost() as f32);
    let emerg_spotter = has_fac && inf_cnt < screen_base.min(3) && mem.pending_build.is_none() && arty_res <= 0.0 && budget >= i_cost;
    let mut inf_avail = if emerg_spotter { (budget - heavy_res).max(i_cost) } else { (avail - heavy_res).max(0.0) };
    let inf_cap_mode = if is_2v2 { ((params.infantry_cap * 3) / 5).max(screen_base + 2) } else { params.infantry_cap };
    let max_inf = if !allow_heavy { 4 }
        else if air_only { ((unit_cap as f32 * 0.32).round() as usize).clamp(min_screen + 2, 18) }
        else if has_fac || has_pad { if heavy_inf { (inf_cap_mode + 2).max(min_screen + 2) } else { inf_cap_mode.max(min_screen + 1) } }
        else { def.dyn_def_inf };

    for b in &obs.my_buildings {
        let ready_q = b.is_complete() || b.build_progress >= 0.70;
        if rem_cap == 0 || !ready_q || b.kind != BuildingKind::Barracks || b.queue_len >= bar_q { continue; }
        // Opening order: Inf#1 -> Inf#2 -> Eng#2 -> (Eng#3 in 1v1) -> Inf#3 for earliest dual-flank Derrick discovery.
        let want_scout_first = !has_fac && inf_cnt < 2 && eng_cnt >= 1;
        let scrap_urgent_eng = has_fac && eng_cnt < 3 && !mem.remembered_scrap.is_empty();
        let eng_pool = if eng_cnt >= 2 && has_fac && !mem.intel.own_bldg_taking_heavy_dmg && !scrap_urgent_eng { inf_avail } else { budget };
        if !want_scout_first && eng_cnt < def.desired_engs && rem_cap >= e_sup && eng_pool >= e_cost {
            push_queue(out_cmds, obs.player_id, b.id, UnitKind::Engineer);
            budget -= e_cost; avail = (avail - e_cost).max(0.0); inf_avail = (inf_avail - e_cost).max(0.0); eng_cnt += 1; rem_cap -= e_sup;
        } else if inf_cnt < max_inf && rem_cap >= i_sup && inf_avail >= i_cost {
            push_queue(out_cmds, obs.player_id, b.id, UnitKind::Infantry);
            avail -= i_cost; inf_avail -= i_cost; budget -= i_cost; inf_cnt += 1; rem_cap -= i_sup;
        }
    }
}
