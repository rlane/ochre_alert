//! `vanguard` game plan: Fast Dual-Barracks Infantry Siege into Midgame Factory Tanks.
//!
//! Opening: Barracks #1 (`t=1s`) -> rapid Engineers (`2-3`) -> immediate Barracks #2
//! (`~t=1:45-2:15`, `must_save` at `5+` Inf) -> massed Infantry taking forward Civilian
//! garrisons and covering pushes with Smoke (`$250`, zero pre-Factory Artillery).
//! Transitions straight into Factory #1 (`~t=4:15-4:45`) once `14+` Infantry hold the field,
//! launching a cohesive central siege at `~t=3:30-4:15` backed by follow-up Tanks.
//! Distinct from `iron_line` (Factory-first Tank line, late 2nd Barracks, `7:09` push) and
//! `spearhead` (earlier `2:29` flanking blitz with late `7:32` Factory and zero garrisons).

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind, NEUTRAL_ID};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::cmd::{CmdEffect, CmdQueue};
use super::defense::{
    assess_defense, defense_anchor, micro_defense_unit, pick_production_target,
    select_home_guards, threatened_building_enemy, DefensePosture,
};
use super::field::{dir_norm, InfluenceField};
use super::genes::Params;
use super::intel::{pick_scout_waypoint, safe_staging_point};
use super::memory::{StrategicMode, TacticalMemory};
use super::plans::{
    count_b, count_u, micro_plan_engineers, micro_plan_tanks, plan_basic_rallies,
    plan_basic_support, queue_units, try_place_building,
};

const COST_BARRACKS: f32 = 1200.0;
const COST_FACTORY: f32 = 2000.0;
const COST_ENG: f32 = 100.0;
const COST_INF: f32 = 80.0;
const COST_TANK: f32 = 400.0;

/// Runs one full decision tick for the `vanguard` plan.
pub fn run_vanguard(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    params: &Params,
    is_2v2: bool,
    queue: &mut CmdQueue,
) {
    let posture = assess_defense(obs, mem, is_2v2);
    update_mode(obs, mem, posture, is_2v2);
    let saving_for = plan_economy(obs, mem, posture, is_2v2, queue);
    micro_plan_engineers(obs, mem, field, false, true, queue);
    micro_vanguard_infantry(obs, mem, field, posture, queue);
    micro_plan_tanks(obs, mem, field, params, 10.0, false, queue);
    // Smoke covers Infantry advances immediately; Artillery only after Factory #1 is up and huge cluster visible.
    let fac_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    plan_basic_support(obs, mem, saving_for, fac_done && count_u(obs, UnitKind::Tank) >= 2, 750.0, Some(UnitKind::Infantry), queue);
}

/// Stages until `14+` Infantry are massed (`~t=3:30-4:15`), then presses centrally until base falls.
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
        || (tick < 210 * 20 && posture.enemy_inf_near >= 3 && my_inf < posture.desired_inf.min(14))
        || (base_hit && (posture.enemy_inf_near >= 2 || posture.enemy_tanks_near >= 1 || posture.enemy_heli_near >= 1))
        || obs.enemy_units.iter().any(|e| {
            matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter)
                && (e.x - hx).hypot(e.z - hz) < 46.0
        });
    let wave_min = if is_2v2 { 16 } else { 14 };
    let held = tick.saturating_sub(mem.mode_since_tick);

    let desired = if threat_home && (my_inf < 20 || base_hit) {
        StrategicMode::Defend
    } else if tick < 100 * 20 && my_inf < wave_min {
        StrategicMode::Opening
    } else if my_tanks >= 4 || (my_inf >= 22 && !mem.seen_enemy_tank) || (tick >= 420 * 20 && (my_inf >= 16 || my_tanks >= 2)) {
        StrategicMode::AllIn
    } else if (my_inf >= wave_min && (!mem.seen_enemy_tank || my_tanks >= 2)) || my_tanks >= 2 || (tick >= 240 * 20 && my_tanks >= 1 && my_inf >= 10) {
        StrategicMode::Push
    } else {
        StrategicMode::Stage
    };

    if desired != mem.mode {
        let sticky_defend = mem.mode == StrategicMode::Defend && held < 120;
        let sticky_push = matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn)
            && desired == StrategicMode::Stage
            && held < 360
            && my_inf >= 8;
        if !sticky_defend && !sticky_push {
            mem.mode = desired;
            mem.mode_since_tick = tick;
        }
    }
}

/// Economy: Barracks #1 -> fast Barracks #2 (`~1:50`) -> Factory #1 (`~4:15-4:45`) -> nonstop Inf+Tanks.
fn plan_economy(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    posture: DefensePosture,
    is_2v2: bool,
    queue: &mut CmdQueue,
) -> f32 {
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
    let under_rush = obs.tick < 220 * 20 && posture.rush_alert && live_inf < posture.desired_inf.max(16);

    let saving_for = if pending_cost > 0.0 {
        pending_cost
    } else {
        let want = if eff_bar == 0 {
            Some((BuildingKind::Barracks, COST_BARRACKS, true))
        } else if eff_bar == 1 && (live_inf >= 5 || obs.tick >= 65 * 20 || budget >= COST_BARRACKS) {
            // Rush Barracks #2 immediately so Vanguard hits critical mass before enemy Factories finish.
            Some((BuildingKind::Barracks, COST_BARRACKS, live_inf >= 5 && !under_rush))
        } else if eff_fac == 0 && eff_bar >= 2 && (live_inf >= 10 || mem.seen_enemy_tank || obs.tick >= 135 * 20 || budget >= 1900.0) {
            Some((BuildingKind::Factory, COST_FACTORY, live_inf >= 12 || !under_rush || mem.seen_enemy_tank))
        } else if eff_fac == 1 && fac_done && ((income >= 20.0 && budget >= 1950.0) || budget >= 2500.0) {
            Some((BuildingKind::Factory, COST_FACTORY, false))
        } else if eff_bar == 2 && eff_fac >= 1 && fac_done && budget >= 1700.0 {
            Some((BuildingKind::Barracks, COST_BARRACKS, false))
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

    let repair_buf = if obs.my_buildings.iter().any(|b| b.is_damaged()) { 40.0 } else { 10.0 };
    let pending_fac_rush = under_rush && mem.pending_build.is_some_and(|p| p.kind == BuildingKind::Factory);
    let reserve = if pending_fac_rush { 0.0 } else { saving_for.max(pending_cost) };
    let mut prod_budget = (budget - reserve - repair_buf).max(0.0);

    if eff_fac > 0 {
        let mut tb = if fac_done && saving_for != COST_FACTORY {
            (budget - pending_cost - repair_buf).max(0.0)
        } else {
            prod_budget
        };
        queue_units(obs, BuildingKind::Factory, UnitKind::Tank, 10, COST_TANK, 3, 9, &mut tb, &mut budget, &mut rem_sup, queue);
        prod_budget = (budget - reserve - repair_buf).max(0.0);
    }

    let live_eng = count_u(obs, UnitKind::Engineer);
    let target_eng: usize = if is_2v2 { 2 } else { 3 };
    let q_bar: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).map(|b| b.queue_len).sum();
    let need_eng = target_eng.saturating_sub(live_eng + q_bar.min(target_eng.saturating_sub(live_eng)));
    let target_inf: usize = if posture.heavy_air { 28 } else if fac_done { 16 } else { 20 };
    let eff_pending = if pending_fac_rush { 0.0 } else { pending_cost };
    let hold_for_tech = !under_rush
        && (((saving_for - COST_BARRACKS).abs() < 1.0 && eff_bar == 1 && live_inf >= 5)
            || ((saving_for - COST_FACTORY).abs() < 1.0 && eff_fac == 0 && (live_inf >= 12 || mem.seen_enemy_tank)));
    let mut bar_budget = if hold_for_tech {
        prod_budget
    } else {
        (budget - eff_pending - repair_buf).max(0.0)
    };
    let mut eng_rem = need_eng;
    let mut inf_rem = target_inf.saturating_sub(live_inf + q_bar);
    for b in &obs.my_buildings {
        if b.kind != BuildingKind::Barracks || b.queue_len >= 2 {
            continue;
        }
        if eng_rem > 0 && (live_inf >= 2 || live_eng < 1) && bar_budget >= COST_ENG && rem_sup >= 1 && (b.queue_len == 0 || live_eng < 2) {
            queue.push_sub(
                CommandPriority::MacroProduction, 14, CmdEffect::None,
                PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: UnitKind::Engineer },
            );
            bar_budget -= COST_ENG;
            rem_sup = rem_sup.saturating_sub(1);
            eng_rem -= 1;
        } else if inf_rem > 0 && bar_budget >= COST_INF && rem_sup >= 1 {
            queue.push_sub(
                CommandPriority::MacroProduction, 18, CmdEffect::None,
                PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: UnitKind::Infantry },
            );
            bar_budget -= COST_INF;
            rem_sup = rem_sup.saturating_sub(1);
            inf_rem -= 1;
        }
    }

    plan_basic_rallies(obs, mem, 0.34, queue);
    saving_for
}

/// Manages garrisons, fortified anti-armor trenches, rush guards, and central siege pushes.
fn micro_vanguard_infantry(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    posture: DefensePosture,
    queue: &mut CmdQueue,
) {
    for b in &obs.civilian_buildings {
        if b.team == obs.team_id && b.garrison_count > 0 && b.hp < b.max_hp * 0.34 {
            queue.push_sub(CommandPriority::CriticalSurvival, 14, CmdEffect::None, PlayerCommand::Ungarrison { player_id: obs.player_id, building_id: b.id });
        }
    }
    let infs: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked())
        .copied()
        .collect();
    if infs.is_empty() {
        return;
    }

    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let def_pt = defense_anchor(obs, mem);
    let want_guards = if posture.air_alert || posture.rush_alert { 4 } else { 2 };
    let guards = select_home_guards(obs, mem, want_guards);
    let mut guard_move = Vec::new();
    let mut mobile = Vec::new();
    let mut fortify = Vec::new();
    let mut scouts_sent = 0usize;
    let mut garrison_used = 0usize;
    let base_under_attack = mem.mode == StrategicMode::Defend && threatened_building_enemy(obs).is_some();

    let stage_frac = match mem.mode {
        StrategicMode::Defend => 0.14,
        StrategicMode::Opening => 0.30,
        StrategicMode::Stage | StrategicMode::Expand => 0.44,
        StrategicMode::Push => 0.72,
        StrategicMode::AllIn => 0.90,
    };
    let line_pt = if mem.mode == StrategicMode::Defend { def_pt } else { safe_staging_point(obs, home, enemy, stage_frac) };

    for inf in infs {
        if inf.is_garrisoned() {
            garrison_used += 1;
            continue;
        }
        let armor_or_air = obs.enemy_units.iter().any(|e| {
            matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter)
                && (e.x - inf.x).hypot(e.z - inf.z) <= 44.0
        });
        if (armor_or_air || mem.mode != StrategicMode::AllIn)
            && micro_defense_unit(obs, mem, inf, home, posture, queue)
        {
            continue;
        }
        if guards.contains(&inf.id) && mem.mode != StrategicMode::AllIn && (threatened_building_enemy(obs).is_some() || (inf.x - home.0).hypot(inf.z - home.1) > 24.0) {
            guard_move.push(inf.id);
            continue;
        }
        if obs.tick < 85 * 20 && mem.mode != StrategicMode::Defend && scouts_sent < 2 && !inf.is_fortified() && obs.oil_derricks.len() < 4 {
            scouts_sent += 1;
            if mem.ready(inf.id, obs.tick, 60) {
                let sector = *mem.inf_sector.entry(inf.id).or_insert_with(|| { let s = mem.next_sector; mem.next_sector += 1; s });
                let wp = pick_scout_waypoint(obs, home, enemy, sector);
                queue.push_sub(CommandPriority::ArmyMovement, 108, CmdEffect::UnitOrders(vec![inf.id]), PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![inf.id], x: wp.0, z: wp.1, shift_queue: false });
            }
            continue;
        }
        let max_gar = if base_under_attack { 0 } else if posture.rush_alert { 2 } else { 6 };
        if garrison_used < max_gar && !inf.is_fortified() && !inf.is_fortifying() && mem.mode != StrategicMode::AllIn && mem.ready(inf.id, obs.tick, 65) {
            if let Some(bldg) = pick_forward_garrison(obs, inf, home, enemy, line_pt) {
                garrison_used += 1;
                queue.push_sub(CommandPriority::TacticalMicro, 68, CmdEffect::UnitOrders(vec![inf.id]), PlayerCommand::Garrison { player_id: obs.player_id, unit_ids: vec![inf.id], building_id: bldg.id, shift_queue: false });
                continue;
            }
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

    if !fortify.is_empty() && mem.ready(fortify[0], obs.tick, 24) {
        queue.push_sub(CommandPriority::TacticalMicro, 58, CmdEffect::UnitOrders(fortify.clone()), PlayerCommand::Fortify { player_id: obs.player_id, unit_ids: fortify, enable: Some(true), shift_queue: false });
    }
    if !guard_move.is_empty() && mem.ready(guard_move[0], obs.tick, 40) {
        queue.push_sub(CommandPriority::ArmyMovement, 96, CmdEffect::UnitOrders(guard_move.clone()), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: guard_move, x: def_pt.0, z: def_pt.1, shift_queue: false });
    }
    if mobile.is_empty() || obs.tick.saturating_sub(mem.last_inf_group_tick) < if mem.mode == StrategicMode::Defend { 30 } else { 54 } {
        return;
    }
    if matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) {
        if let Some((bid, bx, bz)) = pick_production_target(obs, mem, home, posture.air_alert) {
            let inf_def = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && (e.x - bx).hypot(e.z - bz) <= 22.0).count();
            if bid != 0
                && inf_def <= 2
                && mobile.iter().any(|id| obs.my_units.iter().any(|u| u.id == *id && (u.x - bx).hypot(u.z - bz) <= 32.0))
            {
                queue.push_sub(CommandPriority::ArmyMovement, 102, CmdEffect::InfGroupMove(mobile.clone()), PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: mobile, target_id: bid, shift_queue: false });
                return;
            }
            let (gx, gz) = obs.find_nearest_fair_passable(UnitKind::Infantry, bx, bz, 10);
            queue.push_sub(CommandPriority::ArmyMovement, 102, CmdEffect::InfGroupMove(mobile.clone()), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: mobile, x: gx, z: gz, shift_queue: false });
            return;
        }
    }
    let (gx, gz) = obs.find_nearest_fair_passable(UnitKind::Infantry, line_pt.0, line_pt.1, 10);
    queue.push_sub(CommandPriority::ArmyMovement, 102, CmdEffect::InfGroupMove(mobile.clone()), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: mobile, x: gx, z: gz, shift_queue: false });
}

/// Picks a nearby forward Civilian building to anchor the central Infantry siege.
fn pick_forward_garrison(
    obs: &BotObservation<'_>,
    inf: ObservedUnit,
    home: (f32, f32),
    enemy: (f32, f32),
    line_pt: (f32, f32),
) -> Option<ObservedBuilding> {
    let axis = dir_norm(home.0, home.1, enemy.0, enemy.1);
    let max_fwd = (line_pt.0 - home.0) * axis.0 + (line_pt.1 - home.1) * axis.1 + 32.0;
    obs.civilian_buildings
        .iter()
        .filter(|b| b.kind.is_civilian() && (b.team == NEUTRAL_ID || b.team == obs.team_id) && b.hp > b.max_hp * 0.45 && b.garrison_count < 6)
        .filter(|b| {
            let fwd = (b.x - home.0) * axis.0 + (b.z - home.1) * axis.1;
            fwd >= 8.0 && fwd <= max_fwd && (b.x - inf.x).hypot(b.z - inf.z) < 44.0
        })
        .min_by(|a, b| (a.x - line_pt.0).hypot(a.z - line_pt.1).total_cmp(&(b.x - line_pt.0).hypot(b.z - line_pt.1)))
        .copied()
}
