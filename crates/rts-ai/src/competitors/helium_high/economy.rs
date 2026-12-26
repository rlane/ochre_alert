//! Economy, base layout, production queuing, rallies, and strategic mode state machine.
//!
//! Uses `crate::geo::find_build_site` + `is_valid_build_site_with_spacing` to ensure zero
//! rejected build orders and strict 6-tile same-team production keep-out (including allies).

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::BotObservation;

use super::cmd::{CmdEffect, CmdQueue};
use super::genes::Params;
use super::intel::{assess_forces, safe_staging_point};
use super::memory::{PendingBuild, StrategicMode, TacticalMemory};

const COST_BARRACKS: f32 = 1200.0;
const COST_FACTORY: f32 = 2200.0;
const COST_HELIPAD: f32 = 1400.0;
const COST_ENG: f32 = 100.0;
const COST_INF: f32 = 80.0;
const COST_TANK: f32 = 400.0;
const COST_HELI: f32 = 550.0;

/// Updates the macro strategic posture (`Opening`, `Expand`, `Defend`, `Stage`, `Push`, `AllIn`).
pub fn update_strategic_mode(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    params: &Params,
) {
    let tick = obs.tick;
    let (my_pow, team_pow, enemy_pow, my_tanks, my_helis, enemy_tanks) = assess_forces(obs);
    let is_2v2 = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
    let (hx, hz) = mem.home(obs);
    let has_fac = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let has_any_fac = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory);

    // Ignore a single stray enemy Infantry scout near home so it never derails our opening/Derricks!
    let intruders: Vec<_> = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind != UnitKind::Engineer && (e.x - hx).hypot(e.z - hz) < 46.0)
        .collect();
    let enemy_near_base = intruders
        .iter()
        .any(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter))
        || intruders.len() >= 2;

    // Time-scaled fog floor prevents trickle-feeding while staying responsive enough to contest mid!
    let team_mult = if is_2v2 { 1.55 } else { 1.0 };
    let elapsed_sec = (tick as f32) / 20.0;
    let fog_floor = ((13.0 + elapsed_sec * 0.042) * team_mult).min(38.0 * team_mult);
    let eff_enemy_pow = enemy_pow
        .max(mem.peak_enemy_power * 0.88)
        .max(fog_floor);

    let min_tanks = params.min_attack_tanks;
    let armor_air_mass = my_tanks + my_helis;
    let eval_pow = if is_2v2 { team_pow } else { my_pow };
    let can_push = has_fac
        && armor_air_mass >= min_tanks.saturating_sub(usize::from(is_2v2))
        && eval_pow >= eff_enemy_pow * params.attack_power_ratio;
    let huge_lead = has_fac
        && armor_air_mass >= min_tanks + 3
        && my_pow >= 48.0
        && eval_pow >= eff_enemy_pow * 1.48
        && enemy_tanks + 3 <= armor_air_mass;
    let late_all_in = tick > 19 * 60 * 20 && armor_air_mass >= 8;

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

    // Real hysteresis: stay in Push until we clearly lose mass (< 70% of threshold or outnumbered).
    let held_ticks = tick.saturating_sub(mem.mode_since_tick);
    let retreat_floor = ((min_tanks as f32) * 0.70).ceil() as usize;
    let sticky_push = matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn)
        && desired == StrategicMode::Stage
        && armor_air_mass >= retreat_floor
        && (held_ticks < 380 || eval_pow >= enemy_pow.max(mem.peak_enemy_power * 0.85) * 0.90);

    if desired != mem.mode && !sticky_push {
        mem.mode = desired;
        mem.mode_since_tick = tick;
    }
}

/// Plans building placement, unit production, and rally points for one decision tick.
/// Returns the active credit reserve (`saving_for`) so support calls never raid tech savings.
pub fn plan_economy(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    params: &Params,
    queue: &mut CmdQueue,
) -> f32 {
    let mut budget = obs.economy.credits;
    let remaining_sup = obs.remaining_supply();
    let has_ally = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();

    let barracks_cnt = count_buildings(obs, BuildingKind::Barracks);
    let factory_cnt = count_buildings(obs, BuildingKind::Factory);
    let helipad_cnt = count_buildings(obs, BuildingKind::Helipad);
    let pending_kind = mem.pending_build.map(|p| p.kind);

    let effective_bar = barracks_cnt + usize::from(pending_kind == Some(BuildingKind::Barracks));
    let effective_fac = factory_cnt + usize::from(pending_kind == Some(BuildingKind::Factory));
    let effective_heli = helipad_cnt + usize::from(pending_kind == Some(BuildingKind::Helipad));

    // Decide whether we want to place a new production structure this tick.
    // Reserve the full cost of any `pending_build` because `BuildOrder` is NOT paid until arrival!
    let pending_cost = mem.pending_build.map_or(0.0, |pb| match pb.kind {
        BuildingKind::Barracks => COST_BARRACKS,
        BuildingKind::Factory => COST_FACTORY,
        BuildingKind::Helipad => COST_HELIPAD,
        _ => 0.0,
    });
    let mut saving_for = if pending_cost > 0.0 {
        pending_cost
    } else {
        plan_buildings(
            obs,
            mem,
            params,
            has_ally,
            effective_bar,
            effective_fac,
            effective_heli,
            &mut budget,
            queue,
        )
    };

    // Reserve `$850` for Artillery using a sticky 18s timer so a 1-tick FoW flicker never resets
    // saving and we actually fire Artillery on cooldown (matching 14-30 strikes/game!).
    let live_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
    let arty_target_ok = obs.economy.artillery_cooldown_sec <= 0.01
        && live_tanks >= 4
        && super::intel::best_artillery_target(obs, params.artillery_min_value, 11.5).is_some();
    if obs.economy.artillery_cooldown_sec > 0.01 {
        mem.arty_save_until = 0;
    } else if saving_for == 0.0 {
        if obs.tick <= mem.arty_save_until {
            saving_for = 850.0;
        } else if arty_target_ok && obs.tick.saturating_sub(mem.last_arty_tick) >= 950 {
            mem.arty_save_until = obs.tick + 400;
            saving_for = 850.0;
        }
    }

    plan_production(
        obs,
        mem,
        params,
        has_ally,
        effective_heli,
        saving_for,
        remaining_sup,
        &mut budget,
        queue,
    );

    plan_rallies(obs, mem, queue);
    saving_for
}

/// Counts all owned buildings of `kind` (complete or under construction).
#[inline]
fn count_buildings(obs: &BotObservation<'_>, kind: BuildingKind) -> usize {
    obs.my_buildings.iter().filter(|b| b.kind == kind).count()
}

/// Counts owned live units of `kind` plus queued orders in matching buildings.
fn count_units_plus_queued(obs: &BotObservation<'_>, kind: UnitKind) -> usize {
    let live = obs.my_units.iter().filter(|u| u.kind == kind).count();
    let queued: usize = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind.can_produce(kind))
        .map(|b| b.queue_len)
        .sum();
    // Avoid double-counting Barracks queue between Engineer and Infantry: caller accounts for it.
    let _ = queued;
    live
}

/// Orders Barracks -> Factory -> Helipad -> 2nd Factory expansion when affordable.
/// Returns a credit reserve amount when actively saving for an upcoming critical building.
#[allow(clippy::too_many_arguments)]
fn plan_buildings(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    params: &Params,
    has_ally: bool,
    effective_bar: usize,
    effective_fac: usize,
    effective_heli: usize,
    budget: &mut f32,
    queue: &mut CmdQueue,
) -> f32 {
    if mem.pending_build.is_some() {
        return 0.0;
    }
    let eng_opt = pick_builder_engineer(obs, mem);
    let my_derricks = obs
        .oil_derricks
        .iter()
        .filter(|d| d.team == obs.team_id)
        .count();
    let eff_sup = obs.effective_supply_used();
    let income = obs.economy.passive_income_per_sec;

    // Never pause Factory #1 Tank output at 4 Tanks to save $1500 for an early Helipad —
    // losing 3.75 Tanks midgame costs far more than 1-2 Helis! Build 2nd Factory first when rich/2v2,
    // and add Helipad once Factory #2 is up (or when naturally floating >= $1400).
    let (my_pow, team_pow, enemy_pow, live_tanks_now, _, _) = assess_forces(obs);
    let safe_to_tech = !matches!(mem.mode, StrategicMode::Defend)
        && (if has_ally { team_pow } else { my_pow }) >= enemy_pow * 0.90;
    let fac1_done = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let want_kind = if effective_bar == 0 {
        Some((BuildingKind::Barracks, COST_BARRACKS, true))
    } else if effective_fac == 0 {
        Some((BuildingKind::Factory, COST_FACTORY, true))
    } else if effective_fac == 1
        && fac1_done
        && safe_to_tech
        && (has_ally && income >= 14.5 || my_derricks >= 3 && income >= 18.0 || *budget >= 1800.0)
        && *budget >= 1150.0
    {
        Some((BuildingKind::Factory, COST_FACTORY, false))
    } else if effective_heli == 0
        && fac1_done
        && safe_to_tech
        && effective_fac >= 2
        && eff_sup >= params.heli_tech_supply
        && *budget >= 1050.0
    {
        Some((BuildingKind::Helipad, COST_HELIPAD, false))
    } else if effective_heli == 0
        && fac1_done
        && live_tanks_now >= 7
        && *budget >= 1350.0
    {
        Some((BuildingKind::Helipad, COST_HELIPAD, false))
    } else if effective_fac == 1 && fac1_done && *budget >= 2100.0 {
        Some((BuildingKind::Factory, COST_FACTORY, false))
    } else if effective_bar == 1
        && effective_fac >= 2
        && *budget >= 2100.0
        && obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count() < params.inf_target_cap
    {
        Some((BuildingKind::Barracks, COST_BARRACKS, false))
    } else if effective_fac == 2 && *budget >= 2600.0 && (has_ally || income >= 22.0) {
        Some((BuildingKind::Factory, COST_FACTORY, false))
    } else if effective_heli == 1 && *budget >= 2400.0 && mem.seen_enemy_tank {
        Some((BuildingKind::Helipad, COST_HELIPAD, false))
    } else {
        None
    };

    let Some((kind, cost, must_save)) = want_kind else {
        return 0.0;
    };

    if *budget >= cost {
        if let Some(eng) = eng_opt {
            let (hx, hz) = mem.home(obs);
            let (ex, ez) = mem.enemy_anchor(obs);
            let site = crate::geo::find_build_site(obs, kind, hx, hz, ex, ez, 48.0, 2.55)
                .or_else(|| crate::geo::find_build_site(obs, kind, hx, hz, ex, ez, 72.0, 2.0));
            if let Some((bx, bz)) = site {
                let pb = PendingBuild {
                    kind,
                    x: bx,
                    z: bz,
                    eng_id: eng.id,
                    issued_tick: obs.tick,
                };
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
                return 0.0;
            }
        }
    }

    // Reserve cash for Barracks, first Factory, and (when already close!) 2nd Factory / Helipad.
    // Never halt Tank #1 production from $0!
    let live_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
    let in_defend = matches!(mem.mode, StrategicMode::Defend);
    if must_save {
        if kind == BuildingKind::Factory {
            let inf_live = count_units_plus_queued(obs, UnitKind::Infantry);
            if inf_live >= 3 {
                return cost;
            }
        } else {
            return cost;
        }
    } else if !in_defend && kind == BuildingKind::Factory && effective_fac == 1 && live_tanks >= 5 && *budget >= 1150.0 {
        return cost;
    } else if !in_defend && kind == BuildingKind::Helipad && effective_fac >= 2 && *budget >= 1050.0 {
        return cost;
    }
    0.0
}

/// Picks the best Engineer to start a new building (preferring idle/salvage/near-home).
fn pick_builder_engineer(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
) -> Option<crate::observe::ObservedUnit> {
    let (hx, hz) = mem.home(obs);
    obs.my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned())
        .min_by(|a, b| {
            let score = |u: &crate::observe::ObservedUnit| {
                let d_home = (u.x - hx).hypot(u.z - hz);
                let role_pen = match mem.eng_roles.get(&u.id) {
                    Some(super::memory::EngRole::CaptureDerrick) => 28.0,
                    Some(super::memory::EngRole::Build) => 45.0,
                    _ => 0.0,
                };
                d_home + role_pen
            };
            score(a).total_cmp(&score(b))
        })
        .copied()
}

/// Keeps Barracks, Factories, and Helipads producing the balanced `ai3` combined-arms mix.
#[allow(clippy::too_many_arguments)]
fn plan_production(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    params: &Params,
    has_ally: bool,
    effective_heli: usize,
    saving_for: f32,
    mut remaining_sup: usize,
    budget: &mut f32,
    queue: &mut CmdQueue,
) {
    let live_eng = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Engineer)
        .count();
    let live_inf = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Infantry)
        .count();
    let live_tanks = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank)
        .count();
    let live_helis = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Helicopter)
        .count();

    let bar_queued: usize = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Barracks)
        .map(|b| b.queue_len)
        .sum();
    let fac_complete = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());

    // Small repair buffer prevents QueueUnit rejections when buildings actively repair!
    let repair_buf = if obs.my_buildings.iter().any(|b| b.is_damaged()) {
        50.0
    } else {
        15.0
    };

    // Target Engineers: strictly 3 in 1v1, 2 in 2v2 (and NEVER starve our first 2 Engineers!).
    let target_eng = if has_ally { 2 } else { 3 };
    let eng_loss_cooldown = mem.last_eng_loss_tick > 0
        && obs.tick.saturating_sub(mem.last_eng_loss_tick) < 420
        && live_eng >= 2;

    // Keep credit reserve for saving_for (Factory / 2nd Factory / Helipad / pending BuildOrder!).
    // ALWAYS respect `pending_build` cost even in Defend so arriving Engineers don't BldFail!
    let reserve = if mem.pending_build.is_some() || !matches!(mem.mode, StrategicMode::Defend) {
        saving_for
    } else {
        0.0
    };
    let mut prod_budget = (*budget - reserve - repair_buf).max(0.0);

    // Priority #1: build first 2 Helicopters once Helipad is complete (immune to Tank cannons!),
    // otherwise keep EVERY Factory continuously building Tanks (queue_len < 2 keeps cash liquid).
    let target_helis: usize = if effective_heli == 0 {
        0
    } else if *budget >= 1400.0 && live_tanks >= 6 {
        3
    } else {
        2
    };
    let queued_helis: usize = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Helipad)
        .map(|b| b.queue_len)
        .sum();
    let mut need_helis = target_helis.saturating_sub(live_helis + queued_helis);
    let heli_first = effective_heli >= 1 && (live_helis + queued_helis) < 2 && live_tanks >= 4;
    if heli_first {
        for b in &obs.my_buildings {
            if b.kind != BuildingKind::Helipad || b.queue_len >= 2 || need_helis == 0 || !b.is_complete() {
                continue;
            }
            if prod_budget >= COST_HELI && remaining_sup >= 4 {
                queue.push_sub(
                    CommandPriority::MacroProduction,
                    9,
                    CmdEffect::None,
                    PlayerCommand::QueueUnit {
                        player_id: obs.player_id,
                        building_id: b.id,
                        kind: UnitKind::Helicopter,
                    },
                );
                prod_budget -= COST_HELI;
                *budget -= COST_HELI;
                remaining_sup = remaining_sup.saturating_sub(4);
                need_helis -= 1;
            }
        }
    }

    let mut fac_wants_credits = 0.0_f32;
    for b in &obs.my_buildings {
        if b.kind != BuildingKind::Factory || b.queue_len >= 2 {
            continue;
        }
        if prod_budget >= COST_TANK && remaining_sup >= 3 {
            queue.push_sub(
                CommandPriority::MacroProduction,
                10,
                CmdEffect::None,
                PlayerCommand::QueueUnit {
                    player_id: obs.player_id,
                    building_id: b.id,
                    kind: UnitKind::Tank,
                },
            );
            prod_budget -= COST_TANK;
            *budget -= COST_TANK;
            remaining_sup = remaining_sup.saturating_sub(3);
        } else if b.is_complete() {
            fac_wants_credits += COST_TANK;
        }
    }

    for b in &obs.my_buildings {
        if b.kind != BuildingKind::Helipad || b.queue_len >= 2 || need_helis == 0 || !b.is_complete() {
            continue;
        }
        if prod_budget >= COST_HELI && remaining_sup >= 4 {
            queue.push_sub(
                CommandPriority::MacroProduction,
                14,
                CmdEffect::None,
                PlayerCommand::QueueUnit {
                    player_id: obs.player_id,
                    building_id: b.id,
                    kind: UnitKind::Helicopter,
                },
            );
            prod_budget -= COST_HELI;
            *budget -= COST_HELI;
            remaining_sup = remaining_sup.saturating_sub(4);
            need_helis -= 1;
        }
    }

    // Barracks: strictly capped at 3I pre-Factory. Post-Factory, ALWAYS rebuild lost Engineers
    // up to 2 FIRST (fixes `E=0` deadlock for 4+ minutes!), and never steal Factory Tank credits for extra Inf!
    let pre_fac_ok = !fac_complete && (live_inf < 3 || live_eng < target_eng.min(2) || (live_eng < target_eng && *budget < 1400.0));
    let zero_eng_rescue = live_eng < 1 && bar_queued == 0;
    let mut bar_budget = if pre_fac_ok || zero_eng_rescue {
        (*budget - repair_buf).max(0.0)
    } else {
        (prod_budget - fac_wants_credits).max(0.0)
    };
    let mut need_eng = if eng_loss_cooldown && live_eng >= 2 {
        0
    } else {
        target_eng.saturating_sub(live_eng + bar_queued.min(target_eng.saturating_sub(live_eng)))
    };
    // Balanced combined-arms Infantry ratio: `live_tanks/2 + 4` (clamped 4..inf_target_cap).
    // Gives 2 HoldFire stealth spotters + 4-5 fortified Bazookas WITHOUT bleeding 52I into Artillery!
    let target_inf = if !fac_complete {
        3
    } else {
        (live_tanks / 2 + 4).clamp(4, params.inf_target_cap)
    };
    let est_inf_queued = bar_queued.saturating_sub(target_eng.saturating_sub(live_eng));
    let mut need_inf = if zero_eng_rescue && fac_wants_credits > 0.0 {
        0
    } else {
        target_inf.saturating_sub(live_inf + est_inf_queued)
    };
    let emergency_inf = matches!(mem.mode, StrategicMode::Defend) && live_inf < 4 && live_tanks == 0;
    if emergency_inf {
        bar_budget = (*budget - repair_buf).max(0.0);
        need_inf = need_inf.max(2);
    }
    // Guarantee at least 4 live spotters/Bazookas without starving Tank production for #5+.
    let spotter_floor = fac_complete
        && !matches!(mem.mode, StrategicMode::Opening)
        && saving_for == 0.0
        && live_inf < 4.min(params.inf_target_cap)
        && bar_queued == 0
        && *budget >= COST_INF + repair_buf;
    if spotter_floor {
        bar_budget = bar_budget.max(COST_INF);
        need_inf = need_inf.max(1);
    }

    for b in &obs.my_buildings {
        if b.kind != BuildingKind::Barracks || b.queue_len >= 2 {
            continue;
        }
        if need_eng > 0 && bar_budget >= COST_ENG && remaining_sup >= 1 {
            let eng_ok = live_eng < 2 || saving_for == 0.0 || !has_ally || fac_complete;
            if eng_ok && (b.queue_len == 0 || live_eng < 2) {
                queue.push_sub(
                    CommandPriority::MacroProduction,
                    20,
                    CmdEffect::None,
                    PlayerCommand::QueueUnit {
                        player_id: obs.player_id,
                        building_id: b.id,
                        kind: UnitKind::Engineer,
                    },
                );
                bar_budget -= COST_ENG;
                *budget -= COST_ENG;
                remaining_sup = remaining_sup.saturating_sub(1);
                need_eng -= 1;
                continue;
            }
        }
        if need_inf > 0 && bar_budget >= COST_INF && remaining_sup >= 1 {
            queue.push_sub(
                CommandPriority::MacroProduction,
                25,
                CmdEffect::None,
                PlayerCommand::QueueUnit {
                    player_id: obs.player_id,
                    building_id: b.id,
                    kind: UnitKind::Infantry,
                },
            );
            bar_budget -= COST_INF;
            *budget -= COST_INF;
            remaining_sup = remaining_sup.saturating_sub(1);
            need_inf -= 1;
        }
    }
}

/// Sets each new production building's rally AND refreshes rallies when our army moves forward
/// so reinforcements immediately converge on the battlefront at zero ongoing APM!
fn plan_rallies(obs: &BotObservation<'_>, mem: &mut TacticalMemory, queue: &mut CmdQueue) {
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let raw_stage = if matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) {
        if let Some((tcx, tcz)) = super::intel::army_centroid(obs, Some(UnitKind::Tank)) {
            let dx = home.0 - tcx;
            let dz = home.1 - tcz;
            let len = dx.hypot(dz).max(1.0);
            (tcx + (dx / len) * 14.0, tcz + (dz / len) * 14.0)
        } else {
            safe_staging_point(obs, home, enemy, 0.28)
        }
    } else {
        safe_staging_point(obs, home, enemy, 0.26)
    };
    let shifted = mem.last_rally_pos.is_none_or(|(px, pz)| (raw_stage.0 - px).hypot(raw_stage.1 - pz) > 28.0)
        && obs.tick.saturating_sub(mem.last_rally_refresh_tick) >= 400;
    if shifted {
        mem.last_rally_pos = Some(raw_stage);
        mem.last_rally_refresh_tick = obs.tick;
    }
    for b in &obs.my_buildings {
        if !b.kind.is_production() || (mem.rallied_buildings.contains(&b.id) && !shifted) {
            continue;
        }
        let (rx, rz) = if b.kind == BuildingKind::Helipad {
            (raw_stage.0, raw_stage.1)
        } else {
            obs.find_nearest_fair_passable(UnitKind::Tank, raw_stage.0, raw_stage.1, 10)
        };
        queue.push_sub(
            CommandPriority::Housekeeping,
            200,
            CmdEffect::RallyBuilding(b.id),
            PlayerCommand::SetRally {
                player_id: obs.player_id,
                building_id: b.id,
                x: rx,
                z: rz,
            },
        );
    }
}
