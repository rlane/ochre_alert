//! `oil_raids` game plan: Home Core & Split Derrick Raiders.
//!
//! Opening: Barracks #1 -> Infantry home core (`4-5` guards holding base production) +
//! rapid `2-3` Engineers -> small Left/Right Infantry raid packs stealing outer Derricks ->
//! Barracks #2 surplus -> Factory #1 (`~t=140-180s`, faster than `bastion`) -> Factory #2/#3.
//! Win condition: small flanking packs harass outer Derricks and Helipads while the home core
//! breaks rushes/gunships; once a wave breaks, oil leads, or armor masses, BOTH wings collapse
//! directly onto enemy production buildings (focusing `Helipad` vs gunships).

use rts_sim::types::{BuildingKind, FowState, MapPingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::BotObservation;

use super::cmd::{CmdEffect, CmdQueue};
use super::defense::{
    assess_defense, defense_anchor, micro_defense_unit, pick_defense_target,
    pick_production_target, select_home_guards, threatened_building_enemy,
    visible_artillery_target, DefensePosture,
};
use super::field::{assign_no_overkill_targets, InfluenceField};
use super::genes::Params;
use super::intel::{army_centroid, assess_forces, best_artillery_target, nearest_enemy_combat};
use super::memory::{StrategicMode, TacticalMemory, TankRole};
use super::plans::{
    count_b, count_u, micro_plan_engineers, plan_basic_rallies, queue_units, try_place_building,
    try_reverse_tank,
};

const COST_BARRACKS: f32 = 1200.0;
const COST_FACTORY: f32 = 2200.0;
const COST_ENG: f32 = 100.0;
const COST_INF: f32 = 80.0;
const COST_TANK: f32 = 400.0;
const COST_ARTY: f32 = 850.0;
const COST_SMOKE: f32 = 250.0;

/// Runs one full decision tick for the `oil_raids` plan.
pub fn run_oil_raids(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    params: &Params,
    is_2v2: bool,
    queue: &mut CmdQueue,
) {
    let posture = assess_defense(obs, mem, is_2v2);
    update_mode(obs, mem, field, posture, is_2v2);
    let saving_for = plan_economy(obs, mem, posture, is_2v2, queue);
    micro_plan_engineers(obs, mem, field, false, true, queue);
    micro_infantry_packs(obs, mem, field, posture, queue);
    micro_tank_packs(obs, mem, field, params, posture, queue);
    plan_support(obs, mem, params, saving_for, queue);
}

/// Posture: holds home cleanly (`Defend`, sticky 10s), raids early (`Push`), collapses (`AllIn`).
fn update_mode(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    posture: DefensePosture,
    is_2v2: bool,
) {
    let tick = obs.tick;
    let (my_pow, team_pow, _, my_tanks, _, _) = assess_forces(obs);
    let my_inf = count_u(obs, UnitKind::Infantry);
    let my_d = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
    let en_d = obs
        .oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id && d.team < obs.team_count)
        .count();
    let (hx, hz) = mem.home(obs);
    let threat_home = threatened_building_enemy(obs).is_some()
        || (posture.rush_alert && my_tanks < 2 && posture.enemy_inf_near >= 2)
        || obs.enemy_units.iter().any(|e| {
            matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter)
                && (e.x - hx).hypot(e.z - hz) < 52.0
        })
        || obs
            .enemy_units
            .iter()
            .filter(|e| e.kind != UnitKind::Engineer && (e.x - hx).hypot(e.z - hz) < 48.0)
            .count()
            >= 2;
    let eval_pow = if is_2v2 { team_pow } else { my_pow };
    let oil_collapse = my_d >= en_d + 1 && my_tanks >= 4 && eval_pow >= field.bayesian_enemy_power * 1.02;
    let mass_collapse = my_tanks >= if is_2v2 { 7 } else { 6 } && eval_pow >= field.bayesian_enemy_power * 1.05;
    let inf_counter = mem.mode == StrategicMode::Defend
        && !threat_home
        && tick.saturating_sub(mem.mode_since_tick) >= 180
        && (my_inf >= 12 || my_tanks >= 3);
    let late_collapse = tick >= 10 * 60 * 20 && (my_tanks >= 3 || my_inf >= 14);

    let desired = if threat_home {
        StrategicMode::Defend
    } else if my_inf < 5 && my_tanks == 0 && tick < 120 * 20 {
        StrategicMode::Opening
    } else if oil_collapse || mass_collapse || late_collapse {
        StrategicMode::AllIn
    } else if inf_counter || my_inf >= 7 || my_tanks >= 2 {
        StrategicMode::Push
    } else {
        StrategicMode::Expand
    };

    if desired != mem.mode {
        let held = tick.saturating_sub(mem.mode_since_tick);
        let sticky_defend = mem.mode == StrategicMode::Defend && held < 200;
        let sticky_all_in = mem.mode == StrategicMode::AllIn && desired == StrategicMode::Push && held < 460;
        if !sticky_defend && !sticky_all_in {
            mem.mode = desired;
            mem.mode_since_tick = tick;
        }
    }
}

/// Economy: Barracks #1 -> core Infantry -> Barracks #2 surplus -> Factory #1 -> Factory #2/#3.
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
    let mut saving_for = if pending_cost > 0.0 {
        pending_cost
    } else {
        plan_buildings(obs, mem, posture, is_2v2, eff_bar, eff_fac, &mut budget, queue)
    };
    let live_inf = count_u(obs, UnitKind::Infantry);
    if obs.economy.artillery_cooldown_sec > 0.01 {
        mem.arty_save_until = 0;
    } else if saving_for == 0.0
        && live_inf >= 7
        && visible_artillery_target(obs, 480.0, 11.5).is_some()
    {
        if obs.tick <= mem.arty_save_until {
            saving_for = COST_ARTY;
        } else if obs.tick.saturating_sub(mem.last_arty_tick) >= 750 {
            mem.arty_save_until = obs.tick + 300;
            saving_for = COST_ARTY;
        }
    }

    let live_eng = count_u(obs, UnitKind::Engineer);
    let live_tanks = count_u(obs, UnitKind::Tank);
    let fac1_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let q_bar: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).map(|b| b.queue_len).sum();
    let repair_buf = if obs.my_buildings.iter().any(|b| b.is_damaged()) { 45.0 } else { 10.0 };
    let hold_fac = (saving_for - COST_FACTORY).abs() < 1.0 && (live_inf >= 7 || budget >= 1600.0);
    let reserve = if hold_fac || pending_cost > 0.0 || !matches!(mem.mode, StrategicMode::Defend) {
        saving_for.max(pending_cost)
    } else {
        pending_cost
    };
    let mut prod_budget = (budget - reserve - repair_buf).max(0.0);

    // Spend on Tanks first once Factory #1 finishes so armor always scales up.
    if eff_fac > 0 {
        let mut tb = if fac1_done && saving_for == 0.0 {
            (budget - pending_cost - repair_buf).max(0.0)
        } else {
            prod_budget
        };
        queue_units(obs, BuildingKind::Factory, UnitKind::Tank, 10, COST_TANK, 3, 9, &mut tb, &mut budget, &mut rem_sup, queue);
        prod_budget = (budget - reserve - repair_buf).max(0.0);
    }

    // Cap Engineers at 2 early/alerted/2v2; allow a 3rd only in calm 1v1 after the home core is up.
    let target_eng: usize = if posture.rush_alert || posture.air_alert || is_2v2 || live_inf < 8 { 2 } else { 3 };
    let need_eng = target_eng.saturating_sub(live_eng + q_bar.min(target_eng.saturating_sub(live_eng)));
    let base_inf = if eff_fac == 0 {
        12
    } else if posture.heavy_air {
        (live_tanks / 2 + 12).clamp(12, 18)
    } else if mem.seen_enemy_heli {
        (live_tanks / 2 + 10).clamp(10, 15)
    } else {
        (live_tanks / 2 + 8).clamp(8, 14)
    };
    let target_inf = if posture.rush_alert || posture.air_alert {
        base_inf.max(posture.desired_inf)
    } else {
        base_inf
    };
    let mut inf_rem = target_inf.saturating_sub(live_inf + q_bar.saturating_sub(target_eng.saturating_sub(live_eng)));
    let mut eng_rem = need_eng;
    let save_for_arty = (saving_for - COST_ARTY).abs() < 1.0 && live_inf >= 8;
    let save_for_fac = (saving_for - COST_FACTORY).abs() < 1.0 && (live_inf >= 7 || mem.seen_enemy_tank || budget >= 1600.0);
    let mut bar_budget = if save_for_arty || save_for_fac {
        prod_budget
    } else {
        (budget - pending_cost - repair_buf).max(0.0)
    };
    for b in &obs.my_buildings {
        if b.kind != BuildingKind::Barracks || b.queue_len >= 2 {
            continue;
        }
        let eng_ok = live_eng < 2 || live_inf >= 8;
        if eng_rem > 0 && eng_ok && live_inf >= 2 && bar_budget >= COST_ENG && rem_sup >= 1 && (b.queue_len == 0 || live_eng < 2) {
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
    plan_basic_rallies(obs, mem, 0.22, queue);
    saving_for
}

#[allow(clippy::too_many_arguments)]
fn plan_buildings(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    posture: DefensePosture,
    is_2v2: bool,
    eff_bar: usize,
    eff_fac: usize,
    budget: &mut f32,
    queue: &mut CmdQueue,
) -> f32 {
    let income = obs.economy.passive_income_per_sec;
    let my_d = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
    let live_inf = count_u(obs, UnitKind::Infantry);
    let fac1_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());

    // Signature opening: Barracks #1 -> home core + Barracks #2 surplus -> Factory #1 (faster than Bastion!).
    let want = if eff_bar == 0 {
        Some((BuildingKind::Barracks, COST_BARRACKS, true))
    } else if eff_bar == 1 && eff_fac == 0 && obs.tick < 130 * 20 && live_inf >= 6 && *budget < 2100.0 {
        Some((BuildingKind::Barracks, COST_BARRACKS, false))
    } else if eff_fac == 0 && (live_inf >= 8 || (my_d >= 2 && live_inf >= 5) || obs.tick >= 135 * 20 || *budget >= 2300.0) {
        if posture.rush_alert && !mem.seen_enemy_tank && live_inf < 8 && *budget < 2300.0 {
            return 0.0;
        }
        Some((BuildingKind::Factory, COST_FACTORY, true))
    } else if eff_fac == 1 && fac1_done && ((income >= if is_2v2 { 15.0 } else { 16.0 } && *budget >= 1450.0) || *budget >= 1850.0) {
        Some((BuildingKind::Factory, COST_FACTORY, *budget >= 1850.0))
    } else if eff_fac == 2 && fac1_done && *budget >= 2500.0 {
        Some((BuildingKind::Factory, COST_FACTORY, false))
    } else {
        None
    };

    let Some((kind, cost, must_save)) = want else { return 0.0 };
    if let Some(reserved) = try_place_building(obs, mem, kind, cost, budget, queue) {
        return reserved;
    }
    if must_save { cost } else { 0.0 }
}

/// Retains an Infantry home core guarding production while surplus packs raid outer Derricks.
fn micro_infantry_packs(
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
    let core_size = if mem.mode == StrategicMode::AllIn {
        if posture.air_alert { 2 } else { 0 }
    } else if posture.rush_alert || posture.air_alert || obs.tick < 150 * 20 {
        5
    } else {
        3
    };
    let home_guards = select_home_guards(obs, mem, core_size);
    let mut guard_move = Vec::new();
    let mut pack_a = Vec::new();
    let mut pack_b = Vec::new();
    let mut fortify = Vec::new();

    for inf in infs {
        let push_through = mem.mode == StrategicMode::AllIn
            && inf.hp >= inf.max_hp * 0.55
            && obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter && (e.x - inf.x).hypot(e.z - inf.z) <= 30.0).count() < 2;
        if !push_through && micro_defense_unit(obs, mem, inf, home, posture, queue) {
            continue;
        }
        if home_guards.contains(&inf.id) {
            let gd = (inf.x - home.0).hypot(inf.z - home.1);
            let close_foe = threatened_building_enemy(obs).is_some()
                || nearest_enemy_combat(obs, home.0, home.1, 48.0).is_some();
            if gd > 22.0 || (close_foe && gd > 16.0 && !inf.is_fortified()) {
                guard_move.push(inf.id);
            } else if (posture.rush_alert || posture.air_alert || close_foe) && !inf.is_fortified() && !inf.is_fortifying() {
                fortify.push(inf.id);
            } else if inf.is_fortified() && mem.ready(inf.id, obs.tick, 32) {
                if let Some(tid) = pick_defense_target(obs, inf) {
                    queue.push_sub(
                        CommandPriority::TacticalMicro, 54, CmdEffect::UnitOrders(vec![inf.id]),
                        PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: vec![inf.id], target_id: tid, shift_queue: false },
                    );
                }
            }
            continue;
        }
        let tanks_near = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && (e.x - inf.x).hypot(e.z - inf.z) < 35.0).count();
        let under_shell = inf.is_fortified() && inf.is_suppressed() && inf.hp < inf.max_hp * 0.85 && tanks_near == 0;
        if tanks_near >= 1 && !push_through && !under_shell {
            if !inf.is_fortified() && !inf.is_fortifying() {
                fortify.push(inf.id);
            }
        } else if inf.id % 2 == 0 {
            pack_a.push(inf.id);
        } else {
            pack_b.push(inf.id);
        }
    }
    if !fortify.is_empty() {
        queue.push_sub(
            CommandPriority::TacticalMicro, 64, CmdEffect::UnitOrders(fortify.clone()),
            PlayerCommand::Fortify { player_id: obs.player_id, unit_ids: fortify, enable: Some(true), shift_queue: false },
        );
    }
    // Separate cooldown via `UnitOrders` so guards never starve raid/collapse packs!
    if !guard_move.is_empty() && mem.ready(guard_move[0], obs.tick, 40) {
        let dest = defense_anchor(obs, mem);
        queue.push_sub(
            CommandPriority::ArmyMovement, 96, CmdEffect::UnitOrders(guard_move.clone()),
            PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: guard_move, x: dest.0, z: dest.1, shift_queue: false },
        );
    }
    let group_cd = if mem.mode == StrategicMode::Defend { 32 } else { 78 };
    if obs.tick.saturating_sub(mem.last_inf_group_tick) < group_cd {
        return;
    }
    if mem.mode == StrategicMode::Defend || mem.mode == StrategicMode::AllIn {
        let mut all = pack_a;
        all.extend(pack_b);
        if all.is_empty() {
            return;
        }
        if mem.mode == StrategicMode::AllIn {
            if let Some((bid, bx, bz)) = pick_production_target(obs, mem, home, posture.air_alert) {
                let in_range = bid != 0 && all.iter().any(|id| obs.my_units.iter().any(|u| u.id == *id && (u.x - bx).hypot(u.z - bz) <= 32.0));
                if in_range {
                    queue.push_sub(CommandPriority::ArmyMovement, 102, CmdEffect::InfGroupMove(all.clone()), PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: all, target_id: bid, shift_queue: false });
                } else {
                    let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Infantry, bx, bz, 10);
                    queue.push_sub(CommandPriority::ArmyMovement, 102, CmdEffect::InfGroupMove(all.clone()), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: all, x: dx, z: dz, shift_queue: false });
                }
                return;
            }
        }
        let dest = defense_anchor(obs, mem);
        let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Infantry, dest.0, dest.1, 10);
        queue.push_sub(CommandPriority::ArmyMovement, 104, CmdEffect::InfGroupMove(all.clone()), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: all, x: dx, z: dz, shift_queue: false });
        return;
    }

    let (target_a, target_b) = pick_dual_raid_targets(obs, mem, field, home, enemy, obs.tick < 95 * 20);
    for (pack, target) in [(pack_a, target_a), (pack_b, target_b)] {
        if pack.is_empty() {
            continue;
        }
        let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Infantry, target.0, target.1, 10);
        queue.push_sub(CommandPriority::ArmyMovement, 110, CmdEffect::InfGroupMove(pack.clone()), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: pack, x: dx, z: dz, shift_queue: false });
    }
}

/// Splits Tanks into outer-perimeter hunter packs and collapses directly onto enemy production in `AllIn`.
fn micro_tank_packs(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    params: &Params,
    posture: DefensePosture,
    queue: &mut CmdQueue,
) {
    let tanks: Vec<_> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).copied().collect();
    if tanks.is_empty() {
        return;
    }
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let has_fac = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let mut engaged = Vec::new();
    let mut pack_a = Vec::new();
    let mut pack_b = Vec::new();

    for t in tanks {
        if mem.docking_tanks.contains_key(&t.id) {
            continue;
        }
        let hp = t.hp / t.max_hp.max(1.0);
        if has_fac && hp < params.tank_dock_hp && mem.ready(t.id, obs.tick, 40) {
            queue.push_sub(CommandPriority::CriticalSurvival, 18, CmdEffect::TankDock(t.id), PlayerCommand::RepairAtBuilding { player_id: obs.player_id, unit_ids: vec![t.id], building_id: 0, shift_queue: false });
            continue;
        }
        if hp < params.tank_reverse_hp && mem.ready(t.id, obs.tick, 44) && try_reverse_tank(obs, mem, field, &t, queue) {
            continue;
        }
        if nearest_enemy_combat(obs, t.x, t.z, 48.0).is_some() {
            engaged.push(t);
        } else if t.id % 2 == 0 {
            pack_a.push(t.id);
        } else {
            pack_b.push(t.id);
        }
    }

    if !engaged.is_empty() && obs.tick.saturating_sub(mem.last_focus_tick) >= 34 {
        for (tid, vids) in assign_no_overkill_targets(obs, &engaged, true, 50.0) {
            queue.push_sub(CommandPriority::TacticalMicro, 50, CmdEffect::TankFocus(vids.clone()), PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: vids, target_id: tid, shift_queue: false });
        }
    }

    if obs.tick.saturating_sub(mem.last_tank_group_tick) < 76 {
        return;
    }
    if mem.mode == StrategicMode::AllIn || mem.mode == StrategicMode::Defend {
        let mut all = pack_a;
        all.extend(pack_b);
        if all.is_empty() {
            return;
        }
        if mem.mode == StrategicMode::AllIn {
            if let Some((bid, bx, bz)) = pick_production_target(obs, mem, home, posture.air_alert) {
                if bid != 0 && engaged.is_empty() {
                    queue.push_sub(CommandPriority::ArmyMovement, 106, CmdEffect::TankGroupMove(all.clone(), Some(TankRole::MainLine)), PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: all, target_id: bid, shift_queue: false });
                } else {
                    let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Tank, bx, bz, 10);
                    queue.push_sub(CommandPriority::ArmyMovement, 106, CmdEffect::TankGroupMove(all.clone(), Some(TankRole::MainLine)), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: all, x: dx, z: dz, shift_queue: false });
                }
                return;
            }
            let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Tank, enemy.0, enemy.1, 10);
            queue.push_sub(CommandPriority::ArmyMovement, 108, CmdEffect::TankGroupMove(all.clone(), Some(TankRole::MainLine)), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: all, x: dx, z: dz, shift_queue: false });
        } else {
            let dest = nearest_enemy_combat(obs, home.0, home.1, 60.0).map_or(home, |(e, _)| (e.x, e.z));
            let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Tank, dest.0, dest.1, 10);
            queue.push_sub(CommandPriority::ArmyMovement, 102, CmdEffect::TankGroupMove(all.clone(), Some(TankRole::Defend)), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: all, x: dx, z: dz, shift_queue: false });
        }
        return;
    }

    let (target_a, target_b) = pick_dual_raid_targets(obs, mem, field, home, enemy, false);
    for (pack, target, role) in [(pack_a, target_a, TankRole::FlankLeft), (pack_b, target_b, TankRole::FlankRight)] {
        if pack.is_empty() {
            continue;
        }
        let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Tank, target.0, target.1, 10);
        queue.push_sub(CommandPriority::ArmyMovement, 114, CmdEffect::TankGroupMove(pack.clone(), Some(role)), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: pack, x: dx, z: dz, shift_queue: false });
    }
}

/// Picks two distinct outer-flank / Oil Derrick raid targets (left wing vs right wing).
fn pick_dual_raid_targets(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    field: &InfluenceField,
    home: (f32, f32),
    enemy: (f32, f32),
    explore_first: bool,
) -> ((f32, f32), (f32, f32)) {
    let left_wp = crate::geo::flank_waypoint(obs, home.0, home.1, enemy.0, enemy.1, mem.flank_sign, 0.72, 56.0);
    let right_wp = crate::geo::flank_waypoint(obs, home.0, home.1, enemy.0, enemy.1, -mem.flank_sign, 0.72, 56.0);
    if explore_first {
        return (left_wp, right_wp);
    }
    let mut derricks: Vec<(f32, f32, f32)> = obs
        .oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id)
        .map(|d| {
            let owned_by_enemy = if d.team < obs.team_count { 0.0 } else { 30.0 };
            (owned_by_enemy + field.threat_at(d.x, d.z) * 4.5, d.x, d.z)
        })
        .collect();
    derricks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let a = derricks.first().map_or(left_wp, |d| (d.1, d.2));
    let b = derricks.iter().skip(1).find(|d| (d.1 - a.0).hypot(d.2 - a.1) > 36.0).map_or(right_wp, |d| (d.1, d.2));
    (a, b)
}

fn plan_support(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    params: &Params,
    saving_for: f32,
    queue: &mut CmdQueue,
) {
    let free_cr = (obs.economy.credits - saving_for).max(0.0);
    let has_fac = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory);
    let arty_budget = if (saving_for - COST_ARTY).abs() < 1.0 { obs.economy.credits } else { free_cr };
    if obs.economy.artillery_cooldown_sec <= 0.01 && arty_budget >= COST_ARTY {
        if let Some((ax, az, _)) = visible_artillery_target(obs, 480.0, 11.5)
            .or_else(|| has_fac.then(|| best_artillery_target(obs, params.artillery_min_value.min(680.0), 11.5)).flatten())
        {
            queue.push_sub(CommandPriority::TacticalMicro, 42, CmdEffect::ArtillerySent, PlayerCommand::ArtilleryCall { player_id: obs.player_id, x: ax, z: az });
        }
    }
    if obs.economy.smoke_cooldown_sec <= 0.01 && free_cr >= COST_SMOKE + 250.0 {
        if let Some(hurt) = obs.my_units.iter().find(|u| u.kind == UnitKind::Tank && u.hp < u.max_hp * 0.48) {
            if let Some((e, _)) = nearest_enemy_combat(obs, hurt.x, hurt.z, 46.0) {
                let (sx, sz) = (hurt.x + (e.x - hurt.x) * 0.35, hurt.z + (e.z - hurt.z) * 0.35);
                if obs.fow_at(sx, sz) != FowState::Unexplored {
                    queue.push_sub(CommandPriority::TacticalMicro, 44, CmdEffect::None, PlayerCommand::SmokeCall { player_id: obs.player_id, x: sx, z: sz });
                }
            }
        }
    }
    if !obs.ally_units.is_empty() && obs.tick.saturating_sub(mem.last_ping_tick) >= 240 {
        if let Some((cx, cz)) = army_centroid(obs, None) {
            queue.push_sub(CommandPriority::Housekeeping, 225, CmdEffect::PingSent(0), PlayerCommand::MapPing { player_id: obs.player_id, kind: MapPingKind::Attack, x: cx, z: cz });
        }
    }
}
