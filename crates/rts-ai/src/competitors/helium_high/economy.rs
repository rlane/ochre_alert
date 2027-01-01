//! Economy, base layout, production queuing, dynamic rallies, and strategic mode state machine.
//!
//! Uses `field::InfluenceField` Bayesian unseen-enemy prior (prevents blind AllIn into Fog!),
//! preserves `pending_build` cost across ALL branches (fixes `BldFail`), and supports
//! non-stalling `ai3` combined-arms ratios + sticky Artillery reserves.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::BotObservation;

use super::cmd::{CmdEffect, CmdQueue};
use super::defense::assess_defense;
use super::field::InfluenceField;
use super::genes::Params;
use super::intel::{assess_forces, best_artillery_target, safe_staging_point};
use super::memory::{PendingBuild, StrategicMode, TacticalMemory};

const COST_BARRACKS: f32 = 1200.0;
const COST_FACTORY: f32 = 2000.0;
const COST_HELIPAD: f32 = 1400.0;
const COST_ENG: f32 = 100.0;
const COST_INF: f32 = 80.0;
const COST_TANK: f32 = 400.0;
const COST_HELI: f32 = 550.0;

/// Updates strategic posture (`Opening`, `Expand`, `Defend`, `Stage`, `Push`, `AllIn`).
pub fn update_strategic_mode(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    params: &Params,
    is_2v2: bool,
) {
    let tick = obs.tick;
    let (my_pow, team_pow, enemy_pow, my_tanks, my_helis, enemy_tanks) = assess_forces(obs);
    let (hx, hz) = mem.home(obs);
    let has_fac = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let has_any_fac = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory);

    let intruders: Vec<_> = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind != UnitKind::Engineer && (e.x - hx).hypot(e.z - hz) < 48.0)
        .collect();
    let posture = assess_defense(obs, mem, is_2v2);
    let real_rush = posture.enemy_inf_near >= 3
        || (obs.tick < 220 * 20 && obs.my_buildings.iter().any(|b| b.is_damaged()));
    let enemy_near_base = intruders.iter().any(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter))
        || intruders.len() >= 2
        || (real_rush && my_tanks < 2);

    // Bayesian unseen-enemy prior prevents blind suicidal AllIn pushes into Fog (`exp:ambush`!).
    let eff_enemy_pow = field.bayesian_enemy_power;
    let armor_air_mass = my_tanks + my_helis;
    // In 2v2 compare full team power against 2-player Bayesian prior (fixes 1.9x vs 1.55x bias!).
    let eval_pow = if is_2v2 { team_pow } else { my_pow };
    let can_push = has_fac
        && armor_air_mass >= params.min_attack_tanks.saturating_sub(usize::from(is_2v2))
        && eval_pow >= eff_enemy_pow * params.attack_power_ratio;
    let huge_lead = has_fac
        && armor_air_mass >= params.min_attack_tanks + 1
        && my_pow >= 36.0
        && eval_pow >= eff_enemy_pow * 1.25
        && enemy_tanks + 2 <= armor_air_mass;
    let late_all_in = tick > 12 * 60 * 20 && armor_air_mass >= 6;

    let desired = if enemy_near_base {
        StrategicMode::Defend
    } else if !has_any_fac && tick < 200 * 20 {
        StrategicMode::Opening
    } else if !has_fac {
        StrategicMode::Expand
    } else if huge_lead || late_all_in {
        StrategicMode::AllIn
    } else if can_push {
        StrategicMode::Push
    } else if armor_air_mass >= 1 || obs.oil_derricks.iter().any(|d| d.team == obs.team_id) {
        StrategicMode::Stage
    } else {
        StrategicMode::Expand
    };

    let held_ticks = tick.saturating_sub(mem.mode_since_tick);
    let retreat_floor = ((params.min_attack_tanks as f32) * 0.70).ceil() as usize;
    let sticky_push = matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn)
        && desired == StrategicMode::Stage
        && armor_air_mass >= retreat_floor
        && (held_ticks < 360 || eval_pow >= enemy_pow.max(mem.peak_enemy_power * 0.85) * 0.90);

    if desired != mem.mode && !sticky_push {
        mem.mode = desired;
        mem.mode_since_tick = tick;
    }
}

/// Plans building placement, unit production, and dynamic rallies for one decision tick.
/// Always returns the full reserved credit amount (including newly queued `BuildOrder`s!)
/// so `air_support` never raids pending construction cash on the same tick.
pub fn plan_economy(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    _field: &InfluenceField,
    params: &Params,
    is_2v2: bool,
    queue: &mut CmdQueue,
) -> f32 {
    let mut budget = obs.economy.credits;
    let mut remaining_sup = obs.remaining_supply();
    let eff_bar = count_bldgs(obs, BuildingKind::Barracks) + usize::from(mem.pending_build.is_some_and(|p| p.kind == BuildingKind::Barracks));
    let eff_fac = count_bldgs(obs, BuildingKind::Factory) + usize::from(mem.pending_build.is_some_and(|p| p.kind == BuildingKind::Factory));
    let eff_heli = count_bldgs(obs, BuildingKind::Helipad) + usize::from(mem.pending_build.is_some_and(|p| p.kind == BuildingKind::Helipad));

    let posture = assess_defense(obs, mem, is_2v2);
    let pending_cost = mem.pending_build.map_or(0.0, |pb| bldg_cost(pb.kind));
    let mut saving_for = if pending_cost > 0.0 {
        pending_cost
    } else {
        plan_buildings(obs, mem, params, posture, is_2v2, eff_bar, eff_fac, eff_heli, &mut budget, queue)
    };

    // Sticky 20s Artillery reserve (only when no building is reserved or queued this tick!).
    let live_tanks = count_live(obs, UnitKind::Tank);
    let arty_ok = obs.economy.artillery_cooldown_sec <= 0.01
        && live_tanks >= 4
        && best_artillery_target(obs, params.artillery_min_value, 11.5).is_some();
    if obs.economy.artillery_cooldown_sec > 0.01 {
        mem.arty_save_until = 0;
    } else if saving_for == 0.0 {
        if obs.tick <= mem.arty_save_until {
            saving_for = 850.0;
        } else if arty_ok && obs.tick.saturating_sub(mem.last_arty_tick) >= 950 {
            mem.arty_save_until = obs.tick + 400;
            saving_for = 850.0;
        }
    }

    plan_production(obs, mem, params, posture, is_2v2, eff_heli, saving_for, pending_cost, &mut remaining_sup, &mut budget, queue);
    plan_rallies(obs, mem, queue);
    saving_for
}

#[inline]
fn count_bldgs(obs: &BotObservation<'_>, kind: BuildingKind) -> usize {
    obs.my_buildings.iter().filter(|b| b.kind == kind).count()
}

#[inline]
fn count_live(obs: &BotObservation<'_>, kind: UnitKind) -> usize {
    obs.my_units.iter().filter(|u| u.kind == kind).count()
}

#[inline]
fn bldg_cost(kind: BuildingKind) -> f32 {
    match kind {
        BuildingKind::Barracks => COST_BARRACKS,
        BuildingKind::Factory => COST_FACTORY,
        BuildingKind::Helipad => COST_HELIPAD,
        _ => 0.0,
    }
}

/// Orders Barracks -> Factory -> Factory #2 / Helipad expansion.
/// Returns the reserved cost (including newly issued `BuildOrder`s!) to protect against same-tick raids.
#[allow(clippy::too_many_arguments)]
fn plan_buildings(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    params: &Params,
    posture: super::defense::DefensePosture,
    is_2v2: bool,
    eff_bar: usize,
    eff_fac: usize,
    eff_heli: usize,
    budget: &mut f32,
    queue: &mut CmdQueue,
) -> f32 {
    let my_derricks = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
    let eff_sup = obs.effective_supply_used();
    let income = obs.economy.passive_income_per_sec;
    let (my_pow, team_pow, enemy_pow, live_tanks, _, _) = assess_forces(obs);
    let safe_to_tech = !matches!(mem.mode, StrategicMode::Defend)
        && (if is_2v2 { team_pow } else { my_pow }) >= enemy_pow * 0.90;
    let fac1_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let in_defend = matches!(mem.mode, StrategicMode::Defend);
    let reactive_heli = eff_heli == 0 && fac1_done && mem.seen_enemy_heli && live_tanks >= 4;
    let save_reactive_heli = reactive_heli
        && !in_defend
        && live_tanks >= 5
        && if is_2v2 {
            *budget >= 850.0 || (obs.tick >= 300 * 20 && my_derricks >= 2)
        } else {
            *budget >= 1150.0
        };
    let tech_heli = eff_heli == 0
        && fac1_done
        && live_tanks >= 4
        && eff_sup >= params.heli_tech_supply
        && (mem.seen_enemy_tank || *budget >= 1550.0);
    let want_fac2 = eff_fac == 1
        && fac1_done
        && ((safe_to_tech && ((is_2v2 && income >= 14.5) || (my_derricks >= 3 && income >= 18.0)) && *budget >= 1550.0)
            || *budget >= 2100.0);

    let real_rush = (obs.tick < 220 * 20 && posture.rush_alert && live_tanks < 2)
        || posture.enemy_inf_near >= 3
        || (obs.tick < 220 * 20 && posture.enemy_inf_near >= 1 && obs.my_buildings.iter().any(|b| b.is_damaged()));
    let want = if eff_bar == 0 {
        Some((BuildingKind::Barracks, COST_BARRACKS, true))
    } else if eff_bar == 1 && eff_fac == 0 && real_rush && obs.tick < 210 * 20 && (posture.enemy_inf_near >= 4 || mem.enemy_inf_peak >= 8) && count_live(obs, UnitKind::Infantry) >= 2 && *budget >= COST_BARRACKS {
        // Under a heavy early rush, a second Barracks doubles Infantry output immediately.
        Some((BuildingKind::Barracks, COST_BARRACKS, false))
    } else if eff_fac == 0 {
        // Defer Factory on an early rush until our Infantry defense matches the wave.
        if real_rush && !mem.seen_enemy_tank && obs.tick < 220 * 20 && count_live(obs, UnitKind::Infantry) < posture.desired_inf.max(12) {
            return 0.0;
        }
        // Factory-first in both 1v1 and 2v2 so armor is online by ~160-170s.
        Some((BuildingKind::Factory, COST_FACTORY, true))
    } else if reactive_heli && (*budget >= COST_HELIPAD || save_reactive_heli) {
        Some((BuildingKind::Helipad, COST_HELIPAD, save_reactive_heli))
    } else if want_fac2 {
        Some((BuildingKind::Factory, COST_FACTORY, false))
    } else if tech_heli {
        Some((BuildingKind::Helipad, COST_HELIPAD, false))
    } else if eff_fac == 2 && fac1_done && *budget >= 2600.0 {
        Some((BuildingKind::Factory, COST_FACTORY, false))
    } else {
        None
    };

    let Some((kind, cost, must_save)) = want else {
        return 0.0;
    };

    if *budget >= cost {
        if let Some(eng) = pick_builder_engineer(obs, mem) {
            let (hx, hz) = mem.home(obs);
            let (ex, ez) = mem.enemy_anchor(obs);
            let site = crate::geo::find_build_site(obs, kind, hx, hz, ex, ez, 48.0, 2.55)
                .filter(|&(bx, bz)| (bx - hx).hypot(bz - hz) <= 54.0)
                .or_else(|| {
                    crate::geo::find_build_site(obs, kind, hx, hz, ex, ez, 72.0, 2.0)
                        .filter(|&(bx, bz)| (bx - hx).hypot(bz - hz) <= 78.0)
                });
            if let Some((bx, bz)) = site {
                let pb = PendingBuild { kind, x: bx, z: bz, eng_id: eng.id, issued_tick: obs.tick };
                queue.push_sub(
                    CommandPriority::MacroProduction,
                    0,
                    CmdEffect::PendingBuild(pb, eng.id),
                    PlayerCommand::BuildOrder {
                        player_id: obs.player_id,
                        engineer_id: eng.id,
                        kind,
                        x: bx,
                        z: bz,
                        shift_queue: false,
                    },
                );
                *budget -= cost;
                // Reserve full `cost` on this tick so `air_support` cannot raid it before Engineer arrival!
                return cost;
            }
        }
    }

    if must_save {
        if kind == BuildingKind::Factory && count_live(obs, UnitKind::Infantry) < 3 && *budget < 1800.0 {
            0.0
        } else {
            cost
        }
    } else if !in_defend && kind == BuildingKind::Factory && eff_fac == 1 && *budget >= 1750.0 {
        cost
    } else {
        0.0
    }
}

/// Picks the best builder Engineer (prefers recalled idle/near-home Engineers, never penalizes `Build`!).
fn pick_builder_engineer(obs: &BotObservation<'_>, mem: &TacticalMemory) -> Option<crate::observe::ObservedUnit> {
    let (hx, hz) = mem.home(obs);
    obs.my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned())
        .min_by(|a, b| {
            let score = |u: &crate::observe::ObservedUnit| {
                let d_home = (u.x - hx).hypot(u.z - hz);
                let role_pen = match mem.eng_roles.get(&u.id) {
                    Some(super::memory::EngRole::CaptureDerrick) => 28.0,
                    _ => 0.0,
                };
                d_home + role_pen
            };
            score(a).total_cmp(&score(b))
        })
        .copied()
}

/// Queues up to `max_want` units of `unit` across matching buildings (queue depth `<= 2`).
#[allow(clippy::too_many_arguments)]
fn queue_building_units(
    obs: &BotObservation<'_>,
    bldg_kind: BuildingKind,
    unit: UnitKind,
    max_want: usize,
    cost: f32,
    sup: usize,
    sub_prio: u8,
    require_complete: bool,
    budget: &mut f32,
    total_budget: &mut f32,
    rem_sup: &mut usize,
    queue: &mut CmdQueue,
) -> (usize, f32) {
    let mut queued = 0usize;
    let mut starved_cr = 0.0_f32;
    for b in &obs.my_buildings {
        if b.kind != bldg_kind || b.queue_len >= 2 || queued >= max_want || (require_complete && !b.is_complete()) {
            continue;
        }
        if *budget >= cost && *rem_sup >= sup {
            queue.push_sub(
                CommandPriority::MacroProduction,
                sub_prio,
                CmdEffect::None,
                PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: unit },
            );
            *budget -= cost;
            *total_budget -= cost;
            *rem_sup = rem_sup.saturating_sub(sup);
            queued += 1;
        } else if b.is_complete() {
            starved_cr += cost;
        }
    }
    (queued, starved_cr)
}

/// Keeps Barracks, Factories, and Helipads producing a balanced `ai3` combined-arms mix.
#[allow(clippy::too_many_arguments)]
fn plan_production(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    params: &Params,
    posture: super::defense::DefensePosture,
    is_2v2: bool,
    eff_heli: usize,
    saving_for: f32,
    pending_cost: f32,
    rem_sup: &mut usize,
    budget: &mut f32,
    queue: &mut CmdQueue,
) {
    let live_eng = count_live(obs, UnitKind::Engineer);
    let live_inf = count_live(obs, UnitKind::Infantry);
    let live_tanks = count_live(obs, UnitKind::Tank);
    let live_helis = count_live(obs, UnitKind::Helicopter);
    let bar_queued: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).map(|b| b.queue_len).sum();
    let fac_complete = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let repair_buf = if obs.my_buildings.iter().any(|b| b.is_damaged()) { 50.0 } else { 15.0 };

    let early_rush_def = obs.tick < 220 * 20 && posture.rush_alert && live_tanks < 2 && live_inf < posture.desired_inf.max(12);
    let pending_fac_in_rush = early_rush_def && mem.pending_build.is_some_and(|p| p.kind == BuildingKind::Factory);
    // ALWAYS preserve `pending_cost` unless an early rush demands immediate Barracks Infantry over a pending Factory.
    let reserve = if pending_fac_in_rush {
        0.0
    } else if pending_cost > 0.0 || !matches!(mem.mode, StrategicMode::Defend) {
        saving_for.max(pending_cost)
    } else {
        0.0
    };
    let mut prod_budget = (*budget - reserve - repair_buf).max(0.0);

    let queued_helis: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).map(|b| b.queue_len).sum();
    let target_helis: usize = if eff_heli == 0 {
        0
    } else if *budget >= 1100.0 {
        4
    } else if mem.seen_enemy_heli || live_tanks >= 4 {
        3
    } else {
        2
    };
    let need_helis = target_helis.saturating_sub(live_helis + queued_helis);
    let helipad_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
    let counter_heli_first = helipad_done && mem.seen_enemy_heli && live_helis < 2 && live_tanks >= 2 && need_helis > 0;

    if counter_heli_first {
        queue_building_units(obs, BuildingKind::Helipad, UnitKind::Helicopter, need_helis.min(1), COST_HELI, 4, 9, true, &mut prod_budget, budget, rem_sup, queue);
    }

    let (_, fac_wants_credits) = queue_building_units(obs, BuildingKind::Factory, UnitKind::Tank, 8, COST_TANK, 3, 10, false, &mut prod_budget, budget, rem_sup, queue);

    if need_helis > 0 && fac_complete && !counter_heli_first {
        let prio = if mem.seen_enemy_heli && live_helis < 2 { 11 } else { 14 };
        queue_building_units(obs, BuildingKind::Helipad, UnitKind::Helicopter, need_helis, COST_HELI, 4, prio, true, &mut prod_budget, budget, rem_sup, queue);
    }

    // Barracks: cap Engineers cleanly (3 in 1v1, 2 in 2v2); never starve Engineer #1.
    let target_eng: usize = if is_2v2 { 2 } else { 3 };
    let eng_cd = mem.last_eng_loss_tick > 0 && obs.tick.saturating_sub(mem.last_eng_loss_tick) < 420 && live_eng >= 2;
    let need_eng = if eng_cd { 0 } else { target_eng.saturating_sub(live_eng + bar_queued.min(target_eng.saturating_sub(live_eng))) };
    let base_target_inf = if !fac_complete {
        3
    } else if mem.seen_enemy_heli {
        if is_2v2 {
            (live_tanks / 2 + 6).clamp(7, 10)
        } else {
            (live_tanks / 2 + 7).clamp(8, 12)
        }
    } else {
        (live_tanks / 2 + 4).clamp(4, params.inf_target_cap)
    };
    let real_rush = early_rush_def
        || posture.enemy_inf_near >= 3
        || (obs.tick < 220 * 20 && posture.enemy_inf_near >= 1 && obs.my_buildings.iter().any(|b| b.is_damaged()));
    let early_inf_wave = obs.tick < 220 * 20 && obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry).count() >= 4;
    let target_inf = if real_rush || (posture.air_alert && fac_complete) || posture.heavy_air {
        base_target_inf.max(posture.desired_inf)
    } else if early_inf_wave && !fac_complete {
        base_target_inf.max(8)
    } else {
        base_target_inf
    };
    let est_inf_q = bar_queued.saturating_sub(target_eng.saturating_sub(live_eng));
    let mut need_inf = target_inf.saturating_sub(live_inf + est_inf_q);

    let pre_fac_ok = !fac_complete && (live_inf < if real_rush || early_inf_wave { target_inf } else { 4 } || live_eng < target_eng.min(2) || (live_eng < target_eng && *budget < 1400.0));
    let zero_eng_rescue = live_eng < 1 && bar_queued == 0;
    let eff_pending = if pending_fac_in_rush { 0.0 } else { pending_cost };
    let mut bar_budget = if pre_fac_ok || zero_eng_rescue {
        (*budget - eff_pending - repair_buf).max(0.0)
    } else {
        (prod_budget - fac_wants_credits).max(0.0)
    };
    if zero_eng_rescue && fac_wants_credits > 0.0 {
        need_inf = 0;
    }
    if (matches!(mem.mode, StrategicMode::Defend) && live_inf < 4 && live_tanks == 0)
        || (real_rush && live_inf < target_inf && live_tanks < 2)
    {
        bar_budget = (*budget - eff_pending - repair_buf).max(0.0);
        need_inf = need_inf.max(2);
    }
    // Against enemy Helis, guarantee Barracks AA Bazookas; vs Tank-only foes, only top up floor (4)
    // or once armor mass is established (6+ Tanks) so we never starve early Tanks!
    let aa_urgent = (posture.heavy_air && live_inf < target_inf)
        || (mem.seen_enemy_heli && live_inf < target_inf && (live_tanks >= 2 || matches!(mem.mode, StrategicMode::Defend)));
    let screen_topup = fac_complete
        && !matches!(mem.mode, StrategicMode::Opening)
        && saving_for == 0.0
        && bar_queued == 0
        && (live_inf < 4.min(params.inf_target_cap) || (live_tanks >= 6 && live_inf < target_inf));
    if (aa_urgent || screen_topup) && *budget >= pending_cost + COST_INF + repair_buf {
        let want_n = if aa_urgent && live_inf < 6 { 2 } else { 1 };
        let reserve_inf = (want_n as f32 * COST_INF).min((*budget - pending_cost - repair_buf).max(0.0));
        bar_budget = bar_budget.max(reserve_inf);
        need_inf = need_inf.max(want_n);
    }

    let mut eng_rem = need_eng;
    for b in &obs.my_buildings {
        if b.kind != BuildingKind::Barracks || b.queue_len >= 2 {
            continue;
        }
        if eng_rem > 0 && bar_budget >= COST_ENG && *rem_sup >= 1 && (live_eng < 2 || saving_for == 0.0 || !is_2v2 || fac_complete) && (b.queue_len == 0 || live_eng < 2) {
            queue.push_sub(CommandPriority::MacroProduction, 20, CmdEffect::None, PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: UnitKind::Engineer });
            bar_budget -= COST_ENG;
            *budget -= COST_ENG;
            *rem_sup = rem_sup.saturating_sub(1);
            eng_rem -= 1;
            continue;
        }
        if need_inf > 0 && bar_budget >= COST_INF && *rem_sup >= 1 {
            queue.push_sub(CommandPriority::MacroProduction, 25, CmdEffect::None, PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: UnitKind::Infantry });
            bar_budget -= COST_INF;
            *budget -= COST_INF;
            *rem_sup = rem_sup.saturating_sub(1);
            need_inf -= 1;
        }
    }
}

/// Sets production rallies and refreshes them via APM-gated `CmdEffect::RallyBuilding`.
fn plan_rallies(obs: &BotObservation<'_>, mem: &TacticalMemory, queue: &mut CmdQueue) {
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let raw_stage = if matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) {
        if let Some((tcx, tcz)) = super::intel::army_centroid(obs, Some(UnitKind::Tank)) {
            let d = super::field::dir_norm(tcx, tcz, home.0, home.1);
            let p = (tcx + d.0 * 14.0, tcz + d.1 * 14.0);
            if let Some(bridge) = crate::geo::nearest_bridge_between(obs, home.0, home.1, p.0, p.1) {
                let bdir = super::field::dir_norm(bridge.0, bridge.1, home.0, home.1);
                if (bridge.0 - home.0).hypot(bridge.1 - home.1) < (p.0 - home.0).hypot(p.1 - home.1) {
                    (bridge.0 + bdir.0 * 8.0, bridge.1 + bdir.1 * 8.0)
                } else { p }
            } else { p }
        } else {
            safe_staging_point(obs, home, enemy, 0.28)
        }
    } else {
        safe_staging_point(obs, home, enemy, 0.26)
    };
    let shifted = mem.last_rally_pos.is_none_or(|(px, pz)| (raw_stage.0 - px).hypot(raw_stage.1 - pz) > 28.0)
        && obs.tick.saturating_sub(mem.last_rally_refresh_tick) >= 400;
    for b in &obs.my_buildings {
        if !b.kind.is_production() || (mem.rallied_buildings.contains(&b.id) && !shifted) {
            continue;
        }
        let (rx, rz) = if b.kind == BuildingKind::Helipad {
            raw_stage
        } else {
            obs.find_nearest_fair_passable(UnitKind::Tank, raw_stage.0, raw_stage.1, 10)
        };
        queue.push_sub(
            CommandPriority::Housekeeping,
            200,
            CmdEffect::RallyBuilding(b.id, raw_stage),
            PlayerCommand::SetRally { player_id: obs.player_id, building_id: b.id, x: rx, z: rz },
        );
    }
}
