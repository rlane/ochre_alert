//! `bastion` game plan: Artillery & Fortified Bazooka Bastion.
//!
//! Opening: Barracks #1 (`t=1s`) -> rapid Barracks #2 (`~t=40-70s`) -> optional Barracks #3.
//! Delays Factory until `t >= 260s` (or large surplus) so almost the entire early army is
//! Infantry/Bazookas (`85-95%` Inf by 5:00), occupying forward Civilian garrisons and dug-in
//! trench lines while firing off-map Artillery (`$850`) + Smoke (`$250`) on enemy clumps.
//! Completely distinct from `iron_line` (fast Factory Tank line) and `oil_raids` (split
//! outer-derrick nomad hunter packs).

use rts_sim::types::{BuildingKind, FowState, MapPingKind, PlayerCommand, UnitKind, NEUTRAL_ID};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::cmd::{CmdEffect, CmdQueue};
use super::defense::{
    assess_defense, defense_anchor, micro_defense_unit, pick_production_target,
    select_home_guards, threatened_building_enemy, visible_artillery_target, DefensePosture,
};
use super::field::{assign_no_overkill_targets, dir_norm, InfluenceField};
use super::genes::Params;
use super::intel::{army_centroid, assess_forces, nearest_enemy_combat, safe_staging_point};
use super::memory::{StrategicMode, TacticalMemory, TankRole};
use super::plans::{count_b, count_u, micro_plan_engineers, plan_basic_rallies, queue_units, try_place_building, try_reverse_tank};

const COST_BARRACKS: f32 = 1200.0;
const COST_FACTORY: f32 = 2200.0;
const COST_ENG: f32 = 100.0;
const COST_INF: f32 = 80.0;
const COST_TANK: f32 = 400.0;
const COST_ARTY: f32 = 850.0;
const COST_SMOKE: f32 = 250.0;

/// Runs one full decision tick for the `bastion` plan.
pub fn run_bastion(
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
    micro_plan_engineers(obs, mem, field, false, false, queue);
    micro_bastion_infantry(obs, mem, field, posture, queue);
    micro_bastion_tanks(obs, mem, field, params, queue);
    plan_support(obs, mem, saving_for, queue);
}

/// Posture: digs forward (`Stage`), breaks waves (`Defend`), then leapfrogs to base (`Push`/`AllIn`).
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
    let eval_pow = if is_2v2 { team_pow } else { my_pow };
    let (hx, hz) = mem.home(obs);
    let threat_home = threatened_building_enemy(obs).is_some()
        || posture.enemy_inf_near >= 3
        || posture.enemy_tanks_near >= 1
        || posture.enemy_heli_near >= 1
        || obs
            .enemy_units
            .iter()
            .any(|e| e.kind != UnitKind::Engineer && (e.x - hx).hypot(e.z - hz) < 56.0);
    let mass_ready = (my_inf >= if is_2v2 { 18 } else { 16 } && !posture.rush_alert)
        || my_tanks >= 3
        || (my_inf >= 12 && obs.tick >= 200 * 20 && mem.mode == StrategicMode::Defend && !threat_home);
    let strong_lead = (my_inf >= 18 || my_tanks >= 4) && eval_pow >= field.bayesian_enemy_power * 1.12;
    let late_push = tick >= 8 * 60 * 20 && (my_inf >= 12 || my_tanks >= 3);
    let late_all_in = tick >= 11 * 60 * 20 && (my_tanks >= 4 || my_inf >= 18);
    let broken_wave_push = mem.mode == StrategicMode::Defend
        && !threat_home
        && tick.saturating_sub(mem.mode_since_tick) >= 160
        && (my_inf >= 14 || my_tanks >= 3);

    let desired = if threat_home {
        StrategicMode::Defend
    } else if my_inf < 6 && my_tanks == 0 && tick < 110 * 20 {
        StrategicMode::Opening
    } else if late_all_in || (strong_lead && tick >= 220 * 20) || (my_tanks >= 6 && eval_pow >= field.bayesian_enemy_power * 0.95) {
        StrategicMode::AllIn
    } else if broken_wave_push || (mass_ready && eval_pow >= field.bayesian_enemy_power * 0.98) || late_push {
        StrategicMode::Push
    } else if my_inf >= 6 {
        StrategicMode::Stage
    } else {
        StrategicMode::Expand
    };

    if desired != mem.mode {
        let held = tick.saturating_sub(mem.mode_since_tick);
        let sticky_defend = mem.mode == StrategicMode::Defend && held < 180;
        let sticky_push = matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn)
            && desired == StrategicMode::Stage
            && held < 560;
        if !sticky_defend && !sticky_push {
            mem.mode = desired;
            mem.mode_since_tick = tick;
        }
    }
}

/// Economy: Barracks #1 -> Barracks #2 -> Artillery reserve -> optional Barracks #3 -> late Factory.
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

    // Reserve $850 for off-map Artillery whenever a visible enemy cluster is worth shelling!
    // Allow Artillery saving even during a rush once we have 10+ Infantry holding the line.
    let live_inf = count_u(obs, UnitKind::Infantry);
    let arty_cluster = obs.economy.artillery_cooldown_sec <= 0.01
        && live_inf >= 6
        && visible_artillery_target(obs, 460.0, 11.5).is_some();
    if obs.economy.artillery_cooldown_sec > 0.01 {
        mem.arty_save_until = 0;
    } else if saving_for == 0.0 && (!posture.rush_alert || live_inf >= 10) {
        if obs.tick <= mem.arty_save_until {
            saving_for = COST_ARTY;
        } else if arty_cluster && obs.tick.saturating_sub(mem.last_arty_tick) >= 750 {
            mem.arty_save_until = obs.tick + 320;
            saving_for = COST_ARTY;
        }
    }

    let repair_buf = if obs.my_buildings.iter().any(|b| b.is_damaged()) { 45.0 } else { 10.0 };
    // Never deadlock saving for Factory at 0 reserve under perpetual rush_alert once we have >= 8 Inf or >= $1500!
    let must_hold_fac = (saving_for - COST_FACTORY).abs() < 1.0 && (live_inf >= 8 || budget >= 1500.0);
    let reserve = if must_hold_fac {
        saving_for.max(pending_cost)
    } else if posture.rush_alert && live_inf < posture.desired_inf.min(10) && saving_for != COST_ARTY {
        pending_cost
    } else {
        saving_for.max(pending_cost)
    };
    let mut prod_budget = (budget - reserve - repair_buf).max(0.0);

    // Late finishing Tanks once Factory is online (spend before surplus Infantry!).
    let fac_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    if eff_fac > 0 {
        let mut tb = if fac_done && saving_for == 0.0 {
            (budget - pending_cost - repair_buf).max(0.0)
        } else {
            prod_budget
        };
        queue_units(obs, BuildingKind::Factory, UnitKind::Tank, 10, COST_TANK, 3, 9, &mut tb, &mut budget, &mut rem_sup, queue);
        prod_budget = (budget - reserve - repair_buf).max(0.0);
    }

    // Continuous Infantry flood across all Barracks (cap 3 Eng in 1v1, 2 in 2v2 / alert).
    let live_eng = count_u(obs, UnitKind::Engineer);
    let target_eng: usize = if is_2v2 || posture.rush_alert || posture.air_alert { 2 } else { 3 };
    let q_bar: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).map(|b| b.queue_len).sum();
    let need_eng = target_eng.saturating_sub(live_eng + q_bar.min(target_eng.saturating_sub(live_eng)));
    let target_inf = if posture.heavy_air {
        posture.desired_inf.max(26)
    } else if posture.rush_alert {
        posture.desired_inf.max(20)
    } else if eff_fac > 0 && fac_done {
        26usize
    } else {
        30usize
    };
    let mut inf_rem = target_inf.saturating_sub(live_inf + q_bar);
    let mut eng_rem = need_eng;
    // Never freeze Barracks #1 to save for Barracks #2; pause for Artillery (10+ Inf) or Factory (12+ Inf / seen Tank / t>=230s)!
    let save_for_arty = (saving_for - COST_ARTY).abs() < 1.0 && live_inf >= 10;
    let save_for_fac = (saving_for - COST_FACTORY).abs() < 1.0 && (mem.seen_enemy_tank || live_inf >= 12 || obs.tick >= 230 * 20);
    let mut bar_budget = if save_for_arty || save_for_fac {
        prod_budget
    } else {
        (budget - pending_cost - repair_buf).max(0.0)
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

    plan_basic_rallies(obs, mem, 0.30, queue);
    saving_for
}

/// Rapid 2nd/3rd Barracks, deliberately late Factory (`t >= 260s` or huge surplus) for Artillery-Infantry identity.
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
    let my_d = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
    let live_inf = count_u(obs, UnitKind::Infantry);
    let income = obs.economy.passive_income_per_sec;
    let fac1_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());

    let want = if eff_bar == 0 {
        Some((BuildingKind::Barracks, COST_BARRACKS, true))
    } else if eff_bar == 1 && (live_inf >= 5 || *budget >= 1220.0) && eff_fac == 0 {
        // Add Barracks #2 strictly from surplus (never pause Barracks #1!).
        Some((BuildingKind::Barracks, COST_BARRACKS, false))
    } else if eff_fac == 0 && (mem.seen_enemy_tank || (obs.tick >= 200 * 20 && live_inf >= 10) || *budget >= 2100.0) {
        // Unlock Factory as soon as enemy Tanks appear, by t=3:20, or whenever we have idle cash!
        Some((BuildingKind::Factory, COST_FACTORY, mem.seen_enemy_tank || obs.tick >= 200 * 20 || *budget >= 2100.0))
    } else if eff_bar == 2 && !posture.rush_alert && ((my_d >= 3 && income >= 18.0 && *budget >= 1250.0) || *budget >= 1650.0) && eff_fac == 0 && obs.tick < 195 * 20 {
        Some((BuildingKind::Barracks, COST_BARRACKS, false))
    } else if eff_fac == 1 && fac1_done && ((income >= if is_2v2 { 15.0 } else { 16.0 } && *budget >= 1450.0) || *budget >= 1850.0) {
        Some((BuildingKind::Factory, COST_FACTORY, *budget >= 1850.0))
    } else if eff_fac == 2 && fac1_done && *budget >= 2500.0 {
        Some((BuildingKind::Factory, COST_FACTORY, false))
    } else {
        None
    };

    let Some((kind, cost, must_save)) = want else {
        return 0.0;
    };
    if let Some(reserved) = try_place_building(obs, mem, kind, cost, budget, queue) {
        return reserved;
    }
    if must_save { cost } else { 0.0 }
}

/// Manages Civilian garrisons, forward fortified Bazooka trenches, and coordinated wave leaps.
fn micro_bastion_infantry(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    posture: DefensePosture,
    queue: &mut CmdQueue,
) {
    // Eject Infantry from burning Civilian buildings before they explode!
    for b in &obs.civilian_buildings {
        if b.team == obs.team_id && b.garrison_count > 0 && b.hp < b.max_hp * 0.34 {
            queue.push_sub(
                CommandPriority::CriticalSurvival,
                14,
                CmdEffect::None,
                PlayerCommand::Ungarrison { player_id: obs.player_id, building_id: b.id },
            );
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
    let mut mobile = Vec::new();
    let mut fortify = Vec::new();
    let mut garrison_used = 0usize;
    let stage_frac = match mem.mode {
        StrategicMode::Defend => 0.14,
        StrategicMode::Opening => 0.28,
        StrategicMode::Stage | StrategicMode::Expand => 0.42,
        StrategicMode::Push => 0.68,
        StrategicMode::AllIn => 0.88,
    };
    let line_pt = if mem.mode == StrategicMode::Defend {
        defense_anchor(obs, mem)
    } else {
        safe_staging_point(obs, home, enemy, stage_frac)
    };
    let want_guards = if posture.air_alert || posture.rush_alert { 3 } else { 2 };
    let home_guards = select_home_guards(obs, mem, want_guards);
    let mut guard_move = Vec::new();

    for inf in infs {
        if inf.is_garrisoned() {
            garrison_used += 1;
            // Garrisoned Bazookas should fire openly at air/rushes, never hide on HoldFire!
            if inf.is_hold_fire() && mem.ready(inf.id, obs.tick, 20) {
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    50,
                    CmdEffect::UnitOrders(vec![inf.id]),
                    PlayerCommand::HoldFire { player_id: obs.player_id, unit_ids: vec![inf.id], enable: Some(false) },
                );
            }
            continue;
        }
        // Urgent AA / anti-rush micro first — keep bastion Infantry fortified against Tanks & Helis!
        // Only walk through during AllIn when NO enemy Tank/Heli is threatening this unit.
        let armor_threat = obs.enemy_units.iter().any(|e| {
            matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter)
                && (e.x - inf.x).hypot(e.z - inf.z) <= 44.0
        });
        if (armor_threat || mem.mode != StrategicMode::AllIn)
            && micro_defense_unit(obs, mem, inf, home, posture, queue)
        {
            continue;
        }
        // Keep dedicated Home Guard around production buildings so a lone Barracks is never sniped!
        if home_guards.contains(&inf.id) && mem.mode != StrategicMode::AllIn {
            let gd = (inf.x - home.0).hypot(inf.z - home.1);
            if gd > 22.0 || threatened_building_enemy(obs).is_some() {
                guard_move.push(inf.id);
            } else if !inf.is_fortified() && !inf.is_fortifying() && (posture.air_alert || posture.rush_alert) {
                fortify.push(inf.id);
            }
            continue;
        }
        // Early scout: send the first 2 Infantry laterally to reveal Derricks & enemy rushes!
        if obs.tick < 85 * 20 && mem.mode != StrategicMode::Defend && inf.id % 4 == 0 && obs.oil_derricks.len() < 3 {
            if mem.ready(inf.id, obs.tick, 60) {
                let sector = *mem.inf_sector.entry(inf.id).or_insert_with(|| { let s = mem.next_sector; mem.next_sector += 1; s });
                let wp = super::intel::pick_scout_waypoint(obs, home, enemy, sector);
                queue.push_sub(
                    CommandPriority::ArmyMovement,
                    108,
                    CmdEffect::UnitOrders(vec![inf.id]),
                    PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![inf.id], x: wp.0, z: wp.1, shift_queue: false },
                );
            }
            continue;
        }
        // Occupy up to 6 forward Civilian garrison slots along the central axis (bonus +5–20% range!).
        if garrison_used < 6 && !inf.is_fortified() && !inf.is_fortifying() && mem.mode != StrategicMode::AllIn && mem.ready(inf.id, obs.tick, 65) {
            if let Some(bldg) = pick_bastion_garrison(obs, inf, home, enemy, line_pt) {
                garrison_used += 1;
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    68,
                    CmdEffect::UnitOrders(vec![inf.id]),
                    PlayerCommand::Garrison { player_id: obs.player_id, unit_ids: vec![inf.id], building_id: bldg.id, shift_queue: false },
                );
                continue;
            }
        }
        // Dig in near the central firing line or facing armor/air (always fortified vs Tank shells & Helis!).
        let dist_line = (inf.x - line_pt.0).hypot(inf.z - line_pt.1);
        let threat_here = field.threat_at(inf.x, inf.z);
        let under_shell = inf.is_fortified() && inf.is_suppressed() && inf.hp < inf.max_hp * 0.85 && !armor_threat;
        let hold_trench = !under_shell
            && (armor_threat || (dist_line < 16.0 && mem.mode == StrategicMode::Stage) || threat_here >= 2.2);
        if hold_trench && !inf.is_fortified() && !inf.is_fortifying() {
            fortify.push(inf.id);
        } else if !hold_trench || !inf.is_fortified() {
            mobile.push(inf.id);
        }
    }

    if !fortify.is_empty() && obs.tick.saturating_sub(mem.last_order_tick.get(&fortify[0]).copied().unwrap_or(0)) >= 24 {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            60,
            CmdEffect::UnitOrders(fortify.clone()),
            PlayerCommand::Fortify { player_id: obs.player_id, unit_ids: fortify, enable: Some(true), shift_queue: false },
        );
    }
    // Wait for Tank armor only if we don't already have overwhelming Infantry.
    let wait_for_tanks = mem.seen_enemy_tank
        && count_u(obs, UnitKind::Tank) < 2
        && count_u(obs, UnitKind::Infantry) < 20
        && matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn);
    let group_cd = if mem.mode == StrategicMode::Defend { 32 } else { 68 };
    // Use `UnitOrders` for guards so they NEVER reset `last_inf_group_tick` and starve `mobile`!
    if !guard_move.is_empty() && mem.ready(guard_move[0], obs.tick, 40) {
        let gd = defense_anchor(obs, mem);
        queue.push_sub(
            CommandPriority::ArmyMovement,
            96,
            CmdEffect::UnitOrders(guard_move.clone()),
            PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: guard_move, x: gd.0, z: gd.1, shift_queue: false },
        );
    }
    if mobile.is_empty() || obs.tick.saturating_sub(mem.last_inf_group_tick) < group_cd {
        return;
    }
    let prod_tgt = pick_production_target(obs, mem, home, posture.air_alert);
    if matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) && !wait_for_tanks {
        if let Some((bid, bx, bz)) = prod_tgt {
            if bid != 0 && mobile.iter().any(|id| obs.my_units.iter().any(|u| u.id == *id && (u.x - bx).hypot(u.z - bz) <= 32.0)) {
                queue.push_sub(
                    CommandPriority::ArmyMovement,
                    102,
                    CmdEffect::InfGroupMove(mobile.clone()),
                    PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: mobile, target_id: bid, shift_queue: false },
                );
                return;
            }
            let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Infantry, bx, bz, 10);
            queue.push_sub(
                CommandPriority::ArmyMovement,
                102,
                CmdEffect::InfGroupMove(mobile.clone()),
                PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: mobile, x: dx, z: dz, shift_queue: false },
            );
            return;
        }
    }
    let dest = if mem.mode == StrategicMode::Defend {
        defense_anchor(obs, mem)
    } else {
        line_pt
    };
    let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Infantry, dest.0, dest.1, 10);
    queue.push_sub(
        CommandPriority::ArmyMovement,
        102,
        CmdEffect::InfGroupMove(mobile.clone()),
        PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: mobile, x: dx, z: dz, shift_queue: false },
    );
}

/// Picks a nearby Civilian building between home and the forward trench line.
fn pick_bastion_garrison(
    obs: &BotObservation<'_>,
    inf: ObservedUnit,
    home: (f32, f32),
    enemy: (f32, f32),
    line_pt: (f32, f32),
) -> Option<ObservedBuilding> {
    let axis = dir_norm(home.0, home.1, enemy.0, enemy.1);
    let max_fwd = (line_pt.0 - home.0) * axis.0 + (line_pt.1 - home.1) * axis.1 + 26.0;
    obs.civilian_buildings
        .iter()
        .filter(|b| {
            b.kind.is_civilian()
                && (b.team == NEUTRAL_ID || b.team == obs.team_id)
                && b.hp > b.max_hp * 0.45
                && b.garrison_count < 6
        })
        .filter(|b| {
            let fwd = (b.x - home.0) * axis.0 + (b.z - home.1) * axis.1;
            fwd >= 8.0 && fwd <= max_fwd && (b.x - inf.x).hypot(b.z - inf.z) < 42.0
        })
        .min_by(|a, b| (a.x - line_pt.0).hypot(a.z - line_pt.1).total_cmp(&(b.x - line_pt.0).hypot(b.z - line_pt.1)))
        .copied()
}

/// Late finishing Tanks stay behind the Infantry Bazooka screen, using reverse gear and focus fire.
fn micro_bastion_tanks(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    params: &Params,
    queue: &mut CmdQueue,
) {
    let tanks: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .copied()
        .collect();
    if tanks.is_empty() {
        return;
    }
    let has_fac = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let mut engaged = Vec::new();
    let mut line = Vec::new();

    for t in tanks {
        if mem.docking_tanks.contains_key(&t.id) {
            continue;
        }
        let hp = t.hp / t.max_hp.max(1.0);
        if has_fac && hp < params.tank_dock_hp && mem.ready(t.id, obs.tick, 40) {
            queue.push_sub(
                CommandPriority::CriticalSurvival,
                18,
                CmdEffect::TankDock(t.id),
                PlayerCommand::RepairAtBuilding { player_id: obs.player_id, unit_ids: vec![t.id], building_id: 0, shift_queue: false },
            );
            continue;
        }
        if hp < params.tank_reverse_hp && mem.ready(t.id, obs.tick, 44) && try_reverse_tank(obs, mem, field, &t, queue) {
            continue;
        }
        if nearest_enemy_combat(obs, t.x, t.z, 48.0).is_some() {
            engaged.push(t);
        } else {
            line.push(t.id);
        }
    }

    if !engaged.is_empty() && obs.tick.saturating_sub(mem.last_focus_tick) >= 36 {
        for (tid, vids) in assign_no_overkill_targets(obs, &engaged, true, 48.0) {
            queue.push_sub(
                CommandPriority::TacticalMicro,
                50,
                CmdEffect::TankFocus(vids.clone()),
                PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: vids, target_id: tid, shift_queue: false },
            );
        }
    }

    if line.is_empty() || obs.tick.saturating_sub(mem.last_tank_group_tick) < 60 {
        return;
    }
    // During Push/AllIn, drive Tanks directly onto enemy production (focusing Helipad vs gunships!).
    if matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) {
        if let Some((bid, bx, bz)) = pick_production_target(obs, mem, home, mem.seen_enemy_heli) {
            if bid != 0 && engaged.is_empty() && obs.enemy_units.iter().all(|e| e.kind != UnitKind::Tank || (e.x - bx).hypot(e.z - bz) > 55.0) {
                queue.push_sub(
                    CommandPriority::ArmyMovement,
                    104,
                    CmdEffect::TankGroupMove(line.clone(), Some(TankRole::MainLine)),
                    PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: line, target_id: bid, shift_queue: false },
                );
                return;
            }
            let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Tank, bx, bz, 10);
            let (fx, fz) = field.threat_facing_from(dx, dz, 64.0).unwrap_or_else(|| dir_norm(dx, dz, bx, bz));
            queue.push_sub(
                CommandPriority::ArmyMovement,
                104,
                CmdEffect::TankGroupMove(line.clone(), Some(TankRole::MainLine)),
                PlayerCommand::FormationMove { player_id: obs.player_id, unit_ids: line, center_x: dx, center_z: dz, facing_rad: fz.atan2(fx), spacing: 5.0, shift_queue: false },
            );
            return;
        }
    }
    // Otherwise anchor slightly behind our Infantry centroid so cannon shells fire cleanly over our Bazooka screen!
    let dest = if mem.mode == StrategicMode::Defend {
        defense_anchor(obs, mem)
    } else if let Some((icx, icz)) = army_centroid(obs, Some(UnitKind::Infantry)) {
        let d = dir_norm(icx, icz, home.0, home.1);
        (icx + d.0 * 10.0, icz + d.1 * 10.0)
    } else {
        safe_staging_point(obs, home, enemy, 0.34)
    };
    let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Tank, dest.0, dest.1, 10);
    let (fx, fz) = field.threat_facing_from(dx, dz, 64.0).unwrap_or_else(|| dir_norm(dx, dz, enemy.0, enemy.1));
    queue.push_sub(
        CommandPriority::ArmyMovement,
        106,
        CmdEffect::TankGroupMove(line.clone(), Some(TankRole::MainLine)),
        PlayerCommand::FormationMove { player_id: obs.player_id, unit_ids: line, center_x: dx, center_z: dz, facing_rad: fz.atan2(fx), spacing: 5.0, shift_queue: false },
    );
}

/// Fires `Visible`-only off-map Artillery on enemy trenches/clumps and Smoke to screen advances.
fn plan_support(obs: &BotObservation<'_>, mem: &TacticalMemory, saving_for: f32, queue: &mut CmdQueue) {
    let arty_budget = if (saving_for - COST_ARTY).abs() < 1.0 {
        obs.economy.credits
    } else {
        (obs.economy.credits - saving_for).max(0.0)
    };
    if obs.economy.artillery_cooldown_sec <= 0.01 && arty_budget >= COST_ARTY {
        if let Some((ax, az, _)) = visible_artillery_target(obs, 460.0, 11.5) {
            queue.push_sub(
                CommandPriority::TacticalMicro,
                38,
                CmdEffect::ArtillerySent,
                PlayerCommand::ArtilleryCall { player_id: obs.player_id, x: ax, z: az },
            );
            return;
        }
    }
    let free_cr = (obs.economy.credits - saving_for).max(0.0);
    if obs.economy.smoke_cooldown_sec <= 0.01 && free_cr >= COST_SMOKE + 300.0 && matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) {
        if let Some((icx, icz)) = army_centroid(obs, Some(UnitKind::Infantry)) {
            if let Some((e, dist)) = nearest_enemy_combat(obs, icx, icz, 50.0) {
                if dist > 18.0 && e.kind == UnitKind::Tank {
                    let (sx, sz) = (icx + (e.x - icx) * 0.45, icz + (e.z - icz) * 0.45);
                    if obs.fow_at(sx, sz) == FowState::Visible {
                        queue.push_sub(
                            CommandPriority::TacticalMicro,
                            42,
                            CmdEffect::None,
                            PlayerCommand::SmokeCall { player_id: obs.player_id, x: sx, z: sz },
                        );
                    }
                }
            }
        }
    }
    if !obs.ally_units.is_empty() && obs.tick.saturating_sub(mem.last_ping_tick) >= 240 {
        if let Some((cx, cz)) = army_centroid(obs, None) {
            queue.push_sub(
                CommandPriority::Housekeeping,
                225,
                CmdEffect::PingSent(0),
                PlayerCommand::MapPing { player_id: obs.player_id, kind: MapPingKind::Attack, x: cx, z: cz },
            );
        }
    }
}
