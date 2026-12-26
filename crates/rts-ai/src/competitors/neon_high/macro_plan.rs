//! Macro economy & production planner: fast Barracks -> multi-Derrick -> fast multi-Eng Factory,
//! continuous zero-idle Tank production, sustained stealth Infantry screen, and dynamic Engineer scaling.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::BotObservation;

use super::genes::Params;
use super::geom::{find_build_site, lerp_pt, Pt};
use super::state::Memory;

pub type CmdList = Vec<(CommandPriority, PlayerCommand)>;

/// Computes the next production building we want to start, if any, and whether we should
/// reserve credits for it.
pub fn desired_building(obs: &BotObservation<'_>, _mem: &Memory) -> Option<BuildingKind> {
    let barracks_n = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Barracks)
        .count();
    let factories_n = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Factory)
        .count();
    let has_unbuilt = obs.my_buildings.iter().any(|b| !b.is_complete());

    if barracks_n == 0 {
        return Some(BuildingKind::Barracks);
    }
    if has_unbuilt {
        return None;
    }
    if factories_n == 0 {
        return Some(BuildingKind::Factory);
    }
    // Second Factory ONLY when genuinely floating cash with solid army & supply headroom!
    let my_tanks = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank)
        .count();
    if factories_n == 1
        && my_tanks >= 6
        && obs.economy.credits >= 2500.0
        && obs.remaining_supply() >= 18
    {
        return Some(BuildingKind::Factory);
    }
    None
}

/// Computes credits to keep reserved for the next critical building so we never stall Factory!
pub fn building_credit_reserve(obs: &BotObservation<'_>, mem: &Memory) -> f32 {
    let barracks_n = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Barracks)
        .count();
    let factories_n = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Factory)
        .count();

    if barracks_n == 0 {
        return 1200.0;
    }
    if factories_n == 0 {
        // Opening target: 1 starting Eng + (target_extra_eng) queued Eng + 3 queued Inf!
        // Once queued, reserve EVERY single credit for 2200 cr Factory!
        let want_extra_eng: u8 = if mem.is_team_mode { 1 } else { 2 };
        let live_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count();
        if mem.opening_eng_queued >= want_extra_eng && mem.opening_inf_queued >= 3 {
            if mem.base_threat.is_some() && mem.opening_inf_queued < 4 && live_inf < 2 && obs.economy.credits < 1500.0 {
                return 0.0;
            }
            return 2200.0;
        }
    }
    0.0
}

pub fn plan_production(
    obs: &BotObservation<'_>,
    mem: &Memory,
    params: &Params,
    cmds: &mut CmdList,
) {
    let pid = obs.player_id;
    let rem_supply = obs.remaining_supply();
    if rem_supply == 0 {
        return;
    }

    let reserve = building_credit_reserve(obs, mem);
    let mut credits = obs.economy.credits;
    // Brief Artillery / Smoke save latches when high-value support calls are queued!
    if obs.tick < mem.saving_for_arty_until && obs.economy.artillery_cooldown_sec <= 4.0 {
        credits = (credits - 1020.0).max(0.0);
    } else if obs.tick < mem.saving_for_smoke_until && obs.economy.smoke_cooldown_sec <= 2.5 {
        credits = (credits - 520.0).max(0.0);
    }

    let factories: Vec<_> = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Factory)
        .collect();
    let barracks: Vec<_> = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Barracks)
        .collect();

    let has_any_factory = !factories.is_empty();
    let complete_factories = factories.iter().filter(|b| b.is_complete()).count();

    // 1. TANK PRODUCTION (top priority once Factory exists — pre-queue even while under construction!)
    let mut tank_budget_rem = rem_supply;
    for fac in &factories {
        // Keep queue at 1-2 so Factory NEVER goes idle for even a single tick!
        let desired_q = if fac.is_complete() { 2 } else { 1 };
        if fac.queue_len < desired_q && credits >= 400.0 && tank_budget_rem >= 3 {
            cmds.push((
                CommandPriority::MacroProduction,
                PlayerCommand::QueueUnit {
                    player_id: pid,
                    building_id: fac.id,
                    kind: UnitKind::Tank,
                },
            ));
            credits -= 400.0;
            tank_budget_rem = tank_budget_rem.saturating_sub(3);
        }
    }

    // Protect continuous Tank production: reserve 400 cr ONLY per Factory with an EMPTY queue
    // (`queue_len == 0`) so we NEVER stall Tanks, while allowing Barracks to train Engineers/Infantry
    // whenever our Factory is already busy training a Tank (`queue_len >= 1`)!
    let tank_upkeep_reserve = if has_any_factory {
        let idle_facs = factories.iter().filter(|f| f.queue_len == 0).count();
        (idle_facs as f32) * 400.0
    } else {
        0.0
    };

    // 2. BARRACKS PRODUCTION (Engineers & Infantry spotters/bazookas)
    let Some(brk) = barracks.iter().min_by_key(|b| b.queue_len) else {
        return;
    };
    if brk.queue_len >= 3 {
        return;
    }
    if !has_any_factory {
        plan_opening_barracks(obs, mem, brk, credits, tank_budget_rem, cmds);
    } else {
        plan_post_factory_barracks(
            obs, mem, params, brk, complete_factories, credits, reserve, tank_upkeep_reserve,
            tank_budget_rem, cmds,
        );
    }
}

/// Queues the exact opening Barracks sequence (`2I + 2E + 1I` 1v1, `2I + 1E + 1I` 2v2).
fn plan_opening_barracks(
    obs: &BotObservation<'_>,
    mem: &Memory,
    brk: &crate::observe::ObservedBuilding,
    credits: f32,
    tank_budget_rem: usize,
    cmds: &mut CmdList,
) {
    let pid = obs.player_id;
    let live_eng = obs.my_units.iter().filter(|u| u.kind == UnitKind::Engineer).count();
    let live_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count();
    let want_extra_eng: u8 = if mem.is_team_mode { 1 } else { 2 };
    if mem.opening_inf_queued < 2 && live_eng >= 1 && credits >= 80.0 && tank_budget_rem >= 1 {
        cmds.push((
            CommandPriority::MacroProduction,
            PlayerCommand::QueueUnit { player_id: pid, building_id: brk.id, kind: UnitKind::Infantry },
        ));
        return;
    }
    let need_eng = mem.opening_eng_queued < want_extra_eng
        || (live_eng == 0 && brk.queue_len == 0)
        || (live_eng < 2 && credits < 1900.0 && brk.queue_len == 0);
    if need_eng && credits >= 100.0 && tank_budget_rem >= 1 {
        cmds.push((
            CommandPriority::MacroProduction,
            PlayerCommand::QueueUnit { player_id: pid, building_id: brk.id, kind: UnitKind::Engineer },
        ));
        return;
    }
    let want_open_inf: u8 = if mem.base_threat.is_some() && live_inf < 2 && credits < 1500.0 {
        4
    } else {
        3
    };
    if mem.opening_inf_queued < want_open_inf && credits >= 80.0 && tank_budget_rem >= 1 {
        cmds.push((
            CommandPriority::MacroProduction,
            PlayerCommand::QueueUnit { player_id: pid, building_id: brk.id, kind: UnitKind::Infantry },
        ));
    }
}

/// Maintains post-Factory Engineer salvage/repair caps and Infantry spotter/bazooka screen.
#[allow(clippy::too_many_arguments)]
fn plan_post_factory_barracks(
    obs: &BotObservation<'_>,
    mem: &Memory,
    params: &Params,
    brk: &crate::observe::ObservedBuilding,
    complete_factories: usize,
    credits: f32,
    reserve: f32,
    tank_upkeep_reserve: f32,
    tank_budget_rem: usize,
    cmds: &mut CmdList,
) {
    let pid = obs.player_id;
    let visible_scrap_val: u32 = obs.visible_scrap.iter().map(|s| s.credit_value as u32).sum();
    let desired_eng = if visible_scrap_val >= 400 && credits >= 200.0 {
        if mem.is_team_mode { 3 } else { 4 }
    } else if mem.is_team_mode {
        2
    } else {
        3
    };
    let eng_total = count_units_and_queued(obs, UnitKind::Engineer, desired_eng);
    let inf_total = count_units_and_queued(obs, UnitKind::Infantry, desired_eng);

    if eng_total < desired_eng && tank_budget_rem >= 1 {
        let eff_reserve = if eng_total < 1 { 0.0 } else { reserve.max(tank_upkeep_reserve) };
        if credits >= 100.0 + eff_reserve {
            cmds.push((
                CommandPriority::MacroProduction,
                PlayerCommand::QueueUnit { player_id: pid, building_id: brk.id, kind: UnitKind::Engineer },
            ));
            return;
        }
    }

    let max_inf = if mem.is_team_mode {
        params.inf_screen_target.saturating_sub(3).max(6)
    } else {
        params.inf_screen_target
    };
    let spotter_floor = if complete_factories > 0 { 4 } else { 3 };
    if inf_total < max_inf && tank_budget_rem >= 1 {
        let eff_reserve = if inf_total < spotter_floor && complete_factories > 0 {
            0.0
        } else {
            reserve.max(tank_upkeep_reserve)
        };
        if credits >= 80.0 + eff_reserve {
            cmds.push((
                CommandPriority::MacroProduction,
                PlayerCommand::QueueUnit { player_id: pid, building_id: brk.id, kind: UnitKind::Infantry },
            ));
        }
    }
}

/// Counts live own units of `kind` plus an estimate of queued ones of that kind.
pub fn count_units_and_queued(obs: &BotObservation<'_>, kind: UnitKind, open_eng_cap: usize) -> usize {
    let live = obs.my_units.iter().filter(|u| u.kind == kind).count();
    let queued: usize = match kind {
        UnitKind::Tank => obs
            .my_buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::Factory)
            .map(|b| b.queue_len)
            .sum(),
        UnitKind::Helicopter => obs
            .my_buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::Helipad)
            .map(|b| b.queue_len)
            .sum(),
        UnitKind::Engineer => {
            let brk_q: usize = obs
                .my_buildings
                .iter()
                .filter(|b| b.kind == BuildingKind::Barracks)
                .map(|b| b.queue_len)
                .sum();
            if live < open_eng_cap {
                brk_q.min(open_eng_cap - live)
            } else {
                0
            }
        }
        UnitKind::Infantry => {
            let live_eng = obs
                .my_units
                .iter()
                .filter(|u| u.kind == UnitKind::Engineer)
                .count();
            let brk_q: usize = obs
                .my_buildings
                .iter()
                .filter(|b| b.kind == BuildingKind::Barracks)
                .map(|b| b.queue_len)
                .sum();
            let eng_est = if live_eng < open_eng_cap {
                brk_q.min(open_eng_cap - live_eng)
            } else {
                0
            };
            brk_q.saturating_sub(eng_est)
        }
    };
    live + queued
}

/// Chooses a clean build site near home (offset laterally by teammate rank in 2v2 so teammates never collide).
pub fn choose_home_build_site(
    obs: &BotObservation<'_>,
    mem: &Memory,
    kind: BuildingKind,
) -> Option<Pt> {
    let home = mem.home_pt(obs);
    let enemy = mem.enemy_base_guess;
    let dx = enemy.0 - home.0;
    let dz = enemy.1 - home.1;
    let len = dx.hypot(dz).max(1.0);
    let perp = (-dz / len, dx / len);
    let rank_sign = if mem.is_team_mode {
        if mem.teammate_rank % 2 == 0 { 1.0 } else { -1.0 }
    } else {
        0.0
    };
    let anchor = if kind == BuildingKind::Factory {
        // Place Factory slightly forward toward the front so freshly produced & repaired Tanks reach battle faster!
        let fwd = lerp_pt(home, enemy, 0.05);
        (fwd.0 + perp.0 * rank_sign * 4.0, fwd.1 + perp.1 * rank_sign * 4.0)
    } else {
        home
    };
    find_build_site(obs, kind, anchor, enemy, (perp.0 * rank_sign, perp.1 * rank_sign))
}
