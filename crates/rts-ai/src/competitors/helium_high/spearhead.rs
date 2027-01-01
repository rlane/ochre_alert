//! `spearhead` game plan: Dual-Barracks Flanking Infantry Blitz into Siege Tanks.
//!
//! Opening: Barracks #1 (`t=1s`) -> rapid Engineers (`2-3` for Derricks) -> nonstop cohesive
//! Infantry -> early Barracks #2 (from surplus or `10+` Inf) -> first wave strikes early
//! (`~t=1:45-2:05`) along a flanking wing straight onto enemy production buildings! Zero
//! Artillery, zero Civilian garrisons — every credit buys rifles/bazookas early, then a
//! follow-up Factory (`~t=3:20-4:00`) closes fortified bases.
//! Distinct from `iron_line` (Factory-first Tank line with stealth spotters) and `vanguard`
//! (dual-Barracks central Infantry siege with garrisons and Smoke into Factory Tanks).

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::BotObservation;

use super::cmd::{CmdEffect, CmdQueue};
use super::defense::{
    assess_defense, defense_anchor, micro_defense_unit, pick_production_target,
    select_home_guards, threatened_building_enemy, DefensePosture,
};
use super::field::InfluenceField;
use super::genes::Params;
use super::intel::{nearest_enemy_combat, pick_scout_waypoint, safe_staging_point};
use super::memory::{StrategicMode, TacticalMemory};
use super::plans::{
    count_b, count_u, micro_plan_tanks, plan_basic_rallies, queue_units, try_place_building,
};

const COST_BARRACKS: f32 = 1200.0;
const COST_FACTORY: f32 = 2000.0;
const COST_ENG: f32 = 100.0;
const COST_INF: f32 = 80.0;
const COST_TANK: f32 = 400.0;

/// Runs one full decision tick for the `spearhead` plan.
pub fn run_spearhead(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    params: &Params,
    is_2v2: bool,
    queue: &mut CmdQueue,
) {
    let posture = assess_defense(obs, mem, is_2v2);
    update_mode(obs, mem, posture, is_2v2);
    plan_economy(obs, mem, posture, is_2v2, queue);
    super::engineers::micro_engineers(obs, mem, field, false, queue);
    micro_spearhead_infantry(obs, mem, field, posture, queue);
    micro_plan_tanks(obs, mem, field, params, 8.0, false, queue);
}

/// Launches early cohesive Infantry wave (`~10-12` at `t=1:45`) and keeps pushing production.
fn update_mode(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    posture: DefensePosture,
    is_2v2: bool,
) {
    let tick = obs.tick;
    let my_inf = count_u(obs, UnitKind::Infantry);
    let my_tanks = count_u(obs, UnitKind::Tank);
    let (hx, hz) = mem.home(obs);
    let base_hit = obs.my_buildings.iter().any(|b| b.is_damaged());
    let threat_home = threatened_building_enemy(obs).is_some()
        || (obs.tick < 200 * 20 && posture.enemy_inf_near >= 3 && my_inf < posture.desired_inf.min(14))
        || (base_hit && (posture.enemy_inf_near >= 2 || posture.enemy_tanks_near >= 1 || posture.enemy_heli_near >= 1))
        || obs.enemy_units.iter().any(|e| {
            matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter)
                && (e.x - hx).hypot(e.z - hz) < 46.0
        });
    let wave_min = if is_2v2 { 11 } else { 10 };
    let held = tick.saturating_sub(mem.mode_since_tick);

    let finishing = super::defense::pick_finish_target(obs, mem).is_some();
    let enemy_base_falling = finishing || obs.enemy_buildings.iter().any(|b| b.kind.is_production() && b.hp < b.max_hp * 0.45);
    let desired = if finishing {
        StrategicMode::AllIn
    } else if threat_home && (my_inf < 16 || (base_hit && !enemy_base_falling)) {
        StrategicMode::Defend
    } else if tick < 70 * 20 && my_inf < wave_min {
        StrategicMode::Opening
    } else if my_inf >= 22 || my_tanks >= 4 || (tick >= 7 * 60 * 20 && (my_inf >= 14 || my_tanks >= 2)) {
        StrategicMode::AllIn
    } else if my_inf >= wave_min || my_tanks >= 2 || (mem.mode == StrategicMode::Defend && !threat_home && my_inf >= 8) {
        StrategicMode::Push
    } else {
        StrategicMode::Stage
    };

    if desired != mem.mode {
        let sticky_defend = mem.mode == StrategicMode::Defend && held < 140;
        let sticky_push = matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn)
            && desired == StrategicMode::Stage
            && held < 360
            && my_inf >= 6;
        if !sticky_defend && !sticky_push {
            mem.mode = desired;
            mem.mode_since_tick = tick;
        }
    }
}

/// Pure production economy: Barracks #1 -> Barracks #2 (fast!) -> Factory #1 (`~t=3:20-4:00`) -> Tanks.
fn plan_economy(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    posture: DefensePosture,
    is_2v2: bool,
    queue: &mut CmdQueue,
) {
    let mut budget = obs.economy.credits;
    let mut rem_sup = obs.remaining_supply();
    let eff_bar = count_b(obs, BuildingKind::Barracks)
        + usize::from(mem.pending_build.is_some_and(|p| p.kind == BuildingKind::Barracks));
    let eff_fac = count_b(obs, BuildingKind::Factory)
        + usize::from(mem.pending_build.is_some_and(|p| p.kind == BuildingKind::Factory));
    let pending_cost = mem.pending_build.map_or(0.0, |pb| match pb.kind {
        BuildingKind::Barracks => COST_BARRACKS,
        BuildingKind::Factory => COST_FACTORY,
        _ => 0.0,
    });

    let live_inf = count_u(obs, UnitKind::Infantry);
    let fac_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let income = obs.economy.passive_income_per_sec;

    let saving_for = if pending_cost > 0.0 {
        pending_cost
    } else {
        let want = if eff_bar == 0 {
            Some((BuildingKind::Barracks, COST_BARRACKS, true))
        } else if eff_bar == 1 && (obs.tick >= 75 * 20 || budget >= COST_BARRACKS) {
            // Early 2nd Barracks doubles rifle/bazooka pressure before the opponent gets Tanks!
            Some((BuildingKind::Barracks, COST_BARRACKS, live_inf >= 10 && budget >= 750.0))
        } else if eff_fac == 0 && (mem.seen_enemy_tank || (obs.tick >= 185 * 20 && (eff_bar >= 2 || live_inf >= 12)) || budget >= 2000.0) {
            Some((BuildingKind::Factory, COST_FACTORY, mem.seen_enemy_tank || obs.tick >= 195 * 20 || budget >= 1700.0))
        } else if eff_bar == 2 && eff_fac == 0 && !posture.heavy_air && income >= 18.0 && budget >= 1400.0 && obs.tick < 200 * 20 {
            Some((BuildingKind::Barracks, COST_BARRACKS, false))
        } else if eff_fac == 1 && fac_done && budget >= 2100.0 {
            Some((BuildingKind::Factory, COST_FACTORY, false))
        } else {
            None
        };
        if let Some((kind, cost, must_save)) = want {
            try_place_building(obs, mem, kind, cost, &mut budget, queue)
                .unwrap_or(if must_save { cost } else { 0.0 })
        } else {
            0.0
        }
    };

    let repair_buf = if obs.my_buildings.iter().any(|b| b.is_damaged()) { 35.0 } else { 10.0 };
    let reserve = saving_for.max(pending_cost);
    let mut prod_budget = (budget - reserve - repair_buf).max(0.0);

    // Tanks follow once Factory is online to crack entrenched lines and close matches.
    if eff_fac > 0 {
        let mut tb = if fac_done && saving_for == 0.0 {
            (budget - pending_cost - repair_buf).max(0.0)
        } else {
            prod_budget
        };
        queue_units(obs, BuildingKind::Factory, UnitKind::Tank, 8, COST_TANK, 3, 10, &mut tb, &mut budget, &mut rem_sup, queue);
        prod_budget = (budget - reserve - repair_buf).max(0.0);
    }

    let live_eng = count_u(obs, UnitKind::Engineer);
    let eng_in_flight = mem.eng_in_flight();
    let zero_eng_rescue = live_eng == 0 && eng_in_flight == 0;
    let target_eng: usize = if is_2v2 { 2 } else { 3 };
    let q_bar: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).map(|b| b.queue_len).sum();
    let need_eng = target_eng.saturating_sub(live_eng + eng_in_flight);
    let target_inf: usize = if posture.heavy_air { 40 } else { 36 };
    let est_inf_q = q_bar.saturating_sub(eng_in_flight);
    let mut eng_rem = need_eng;
    let under_rush = obs.tick < 200 * 20 && posture.enemy_inf_near >= 3 && live_inf < posture.desired_inf.max(16);
    let hold_for_tech = !under_rush
        && !zero_eng_rescue
        && ((saving_for - COST_FACTORY).abs() < 1.0 && live_inf >= 16 && !posture.heavy_air
            || (saving_for - COST_BARRACKS).abs() < 1.0 && eff_bar == 1 && live_inf >= 10 && budget >= 750.0);
    let mut bar_budget = if zero_eng_rescue {
        (budget - repair_buf).max(0.0)
    } else if hold_for_tech {
        prod_budget
    } else {
        (budget - pending_cost - repair_buf).max(0.0)
    };
    let mut inf_rem = if zero_eng_rescue && bar_budget < COST_ENG + COST_INF {
        0
    } else {
        target_inf.saturating_sub(live_inf + est_inf_q)
    };
    for b in &obs.my_buildings {
        if b.kind != BuildingKind::Barracks || b.queue_len >= 2 {
            continue;
        }
        if eng_rem > 0 && (live_inf >= 2 || live_eng < 1) && bar_budget >= COST_ENG && rem_sup >= 1 && (b.queue_len == 0 || live_eng < 2) {
            queue.push_sub(
                CommandPriority::MacroProduction,
                14,
                CmdEffect::None,
                PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: UnitKind::Engineer },
            );
            bar_budget -= COST_ENG;
            rem_sup = rem_sup.saturating_sub(1);
            eng_rem -= 1;
        } else if inf_rem > 0 && bar_budget >= COST_INF && rem_sup >= 1 {
            queue.push_sub(
                CommandPriority::MacroProduction,
                18,
                CmdEffect::None,
                PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: UnitKind::Infantry },
            );
            bar_budget -= COST_INF;
            rem_sup = rem_sup.saturating_sub(1);
            inf_rem -= 1;
        }
    }

    plan_basic_rallies(obs, mem, 0.34, queue);
}

/// Cohesive flanking Infantry wave: 1 early scout, minimal home guard, direct production push.
fn micro_spearhead_infantry(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    posture: DefensePosture,
    queue: &mut CmdQueue,
) {
    let infs: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked() && !u.is_garrisoned())
        .copied()
        .collect();
    if infs.is_empty() {
        return;
    }
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let def_pt = defense_anchor(obs, mem);
    let want_guards = if posture.air_alert || posture.rush_alert { 3 } else { 1 };
    let guards = select_home_guards(obs, mem, want_guards);
    let mut guard_move = Vec::new();
    let mut mobile = Vec::new();
    let mut fortify = Vec::new();
    let mut scouts_sent = 0usize;

    for inf in infs {
        // One early scout reveals home Derricks so Engineers capture 3 fast.
        if obs.tick < 95 * 20 && mem.mode != StrategicMode::Defend && scouts_sent < 1 && !inf.is_fortified() && obs.oil_derricks.len() < 3 {
            scouts_sent += 1;
            if mem.ready(inf.id, obs.tick, 60) {
                let sector = *mem.inf_sector.entry(inf.id).or_insert_with(|| { let s = mem.next_sector; mem.next_sector += 1; s });
                let wp = pick_scout_waypoint(obs, home, enemy, sector);
                queue.push_sub(CommandPriority::ArmyMovement, 108, CmdEffect::UnitOrders(vec![inf.id]), PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![inf.id], x: wp.0, z: wp.1, shift_queue: false });
            }
            continue;
        }
        let armor_or_air = obs.enemy_units.iter().any(|e| {
            matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter)
                && (e.x - inf.x).hypot(e.z - inf.z) <= 42.0
        });
        if (armor_or_air || mem.mode != StrategicMode::AllIn)
            && micro_defense_unit(obs, mem, inf, home, posture, queue)
        {
            continue;
        }
        if guards.contains(&inf.id) && mem.mode != StrategicMode::AllIn && threatened_building_enemy(obs).is_some() {
            guard_move.push(inf.id);
            continue;
        }
        let enemy_in_rifle = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Infantry && (e.x - inf.x).hypot(e.z - inf.z) <= 16.5);
        if armor_or_air && !inf.is_fortified() && !inf.is_fortifying() && field.threat_at(inf.x, inf.z) >= 2.0 {
            fortify.push(inf.id);
        } else if (!inf.is_fortified() && !inf.is_fortifying())
            || (!armor_or_air && !enemy_in_rifle && matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn))
        {
            mobile.push(inf.id);
        }
    }

    if !fortify.is_empty() && obs.tick.saturating_sub(mem.last_order_tick.get(&fortify[0]).copied().unwrap_or(0)) >= 24 {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            58,
            CmdEffect::UnitOrders(fortify.clone()),
            PlayerCommand::Fortify { player_id: obs.player_id, unit_ids: fortify, enable: Some(true), shift_queue: false },
        );
    }
    if !guard_move.is_empty() && mem.ready(guard_move[0], obs.tick, 40) {
        queue.push_sub(
            CommandPriority::ArmyMovement,
            96,
            CmdEffect::UnitOrders(guard_move.clone()),
            PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: guard_move, x: def_pt.0, z: def_pt.1, shift_queue: false },
        );
    }
    if mobile.is_empty() || obs.tick.saturating_sub(mem.last_inf_group_tick) < if mem.mode == StrategicMode::Defend { 30 } else { 52 } {
        return;
    }
    let (dx, dz) = if let Some((bid, bx, bz)) = super::defense::pick_finish_target(obs, mem) {
        if bid != 0 && mobile.iter().any(|id| obs.my_units.iter().any(|u| u.id == *id && (u.x - bx).hypot(u.z - bz) <= 44.0)) {
            queue.push_sub(
                CommandPriority::ArmyMovement,
                96,
                CmdEffect::InfGroupMove(mobile.clone()),
                PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: mobile, target_id: bid, shift_queue: false },
            );
            return;
        }
        (bx, bz)
    } else if matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) {
        if let Some((bid, bx, bz)) = pick_production_target(obs, mem, home, posture.air_alert) {
            let en_defenders = obs.enemy_units.iter().filter(|e| {
                e.kind == UnitKind::Infantry && (e.x - bx).hypot(e.z - bz) <= 22.0
            }).count();
            let overwhelmed = mobile.len() >= en_defenders * 2 + 2;
            if bid != 0
                && (en_defenders == 0 || overwhelmed)
                && mobile.iter().any(|id| obs.my_units.iter().any(|u| u.id == *id && (u.x - bx).hypot(u.z - bz) <= 32.0))
            {
                queue.push_sub(
                    CommandPriority::ArmyMovement,
                    102,
                    CmdEffect::InfGroupMove(mobile.clone()),
                    PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: mobile, target_id: bid, shift_queue: false },
                );
                return;
            }
            let flank = crate::geo::flank_waypoint(obs, home.0, home.1, bx, bz, mem.flank_sign, 0.55, 66.0);
            let close = mobile.iter().any(|id| obs.my_units.iter().any(|u| u.id == *id && ((u.x - bx).hypot(u.z - bz) <= 52.0 || (u.x - flank.0).hypot(u.z - flank.1) <= 26.0)));
            if mem.mode == StrategicMode::Push && !close { flank } else { (bx, bz) }
        } else {
            let flank = crate::geo::flank_waypoint(obs, home.0, home.1, enemy.0, enemy.1, mem.flank_sign, 0.55, 66.0);
            if nearest_enemy_combat(obs, enemy.0, enemy.1, 45.0).is_some() { enemy } else { flank }
        }
    } else if mem.mode == StrategicMode::Defend {
        def_pt
    } else {
        safe_staging_point(obs, home, enemy, 0.36)
    };
    let (gx, gz) = obs.find_nearest_fair_passable(UnitKind::Infantry, dx, dz, 10);
    queue.push_sub(
        CommandPriority::ArmyMovement,
        102,
        CmdEffect::InfGroupMove(mobile.clone()),
        PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: mobile, x: gx, z: gz, shift_queue: false },
    );
}
