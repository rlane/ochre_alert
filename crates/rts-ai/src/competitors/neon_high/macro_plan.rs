//! Macro economy & production planner: fast Barracks -> multi-Derrick -> fast multi-Eng Factory,
//! continuous zero-idle Tank production, sustained stealth Infantry screen, and dynamic Engineer scaling.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::BotObservation;

use super::genes::Params;
use super::geom::{dist_sq, find_build_site, lerp_pt, Pt};
use super::plans::Playbook;
use super::rush::{FIRST_WAVE, SCOUTS};
use super::state::Memory;

/// Helicopters of the `air` plan before its Factory, and in all. More of them delay the Factory
/// too much.
const EARLY_HELIS: usize = 1;
const MAX_HELIS: usize = 4;

pub type CmdList = Vec<(CommandPriority, PlayerCommand)>;

/// Computes the next production building we want to start, if any, and whether we should
/// reserve credits for it.
pub fn desired_building(obs: &BotObservation<'_>, mem: &Memory) -> Option<BuildingKind> {
    let barracks_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).count();
    let factories_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory).count();
    let helipads_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).count();
    let has_unbuilt = obs.my_buildings.iter().any(|b| !b.is_complete());

    if barracks_n == 0 {
        return Some(BuildingKind::Barracks);
    }
    if has_unbuilt {
        return None;
    }
    if mem.playbook == Playbook::Air && helipads_n == 0 && factories_n == 0 {
        return Some(BuildingKind::Helipad);
    }
    if factories_n == 0 {
        return Some(BuildingKind::Factory);
    }
    let my_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
    let ally_helipads = obs.ally_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).count();
    let team_pad_owner = !mem.is_team_mode
        || (ally_helipads == 0 && (mem.teammate_rank == 0 || obs.economy.credits >= 2000.0));
    // Strictly air-reactive Helipad (1400 cr): build once Factory is pumping Tanks and enemy air
    // is active (in 2v2, only 1 teammate builds it so the partner keeps pure Tank output!).
    let want_air_counter = mem.enemy_air_active(obs.tick)
        && team_pad_owner
        && my_tanks >= if mem.is_team_mode { 6 } else { 5 }
        && obs.economy.credits >= 1400.0;
    if helipads_n == 0 && want_air_counter && obs.remaining_supply() >= 10 {
        return Some(BuildingKind::Helipad);
    }
    // Second Factory ONLY when genuinely floating cash with solid army & supply headroom!
    if factories_n == 1 && my_tanks >= 6 && obs.economy.credits >= 2300.0 && obs.remaining_supply() >= 18 {
        return Some(BuildingKind::Factory);
    }
    None
}

/// Counts ground combat raiders during a real pre-Factory rush (building damaged or >= 2 raiders).
fn opening_rush_raiders(obs: &BotObservation<'_>, mem: &Memory) -> usize {
    let Some((tx, tz)) = mem.base_threat else { return 0 };
    let raiders = obs
        .enemy_units
        .iter()
        .filter(|e| !e.kind.is_air() && e.kind != UnitKind::Engineer && (e.x - tx).hypot(e.z - tz) <= 46.0)
        .count();
    let bldg_hurt = obs.my_buildings.iter().any(|b| b.kind.is_production() && b.hp < b.max_hp * 0.88);
    if bldg_hurt || raiders >= 2 { raiders } else { 0 }
}

/// Computes credits to keep reserved for the next critical building so we never stall Factory!
pub fn building_credit_reserve(obs: &BotObservation<'_>, mem: &Memory) -> f32 {
    let barracks_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).count();
    let factories_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory).count();
    if barracks_n == 0 {
        return 1200.0;
    }
    if factories_n == 0 && mem.playbook == Playbook::Air {
        let helipads_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).count();
        if helipads_n == 0 && mem.opening_eng_queued >= 1 && mem.opening_inf_queued >= 2 {
            return 1500.0;
        }
    }
    if factories_n == 0 {
        let want_extra_eng: u8 = if mem.is_team_mode { 1 } else { 2 };
        let live_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count();
        if mem.opening_eng_queued >= want_extra_eng && mem.opening_inf_queued >= 3 {
            let raiders = opening_rush_raiders(obs, mem);
            if raiders > 0 && live_inf < (raiders + 2).min(6) {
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
    if rem_supply == 0 { return; }

    let reserve = building_credit_reserve(obs, mem);
    let mut credits = obs.economy.credits;
    if obs.tick < mem.saving_for_arty_until && obs.economy.artillery_cooldown_sec <= 4.0 {
        credits = (credits - 870.0).max(0.0);
    } else if obs.tick < mem.saving_for_smoke_until && obs.economy.smoke_cooldown_sec <= 2.5 {
        credits = (credits - 270.0).max(0.0);
    }

    let factories: Vec<_> = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory).collect();
    let helipads: Vec<_> = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).collect();
    let barracks: Vec<_> = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).collect();
    let has_any_factory = !factories.is_empty();
    let complete_factories = factories.iter().filter(|b| b.is_complete()).count();
    let my_tanks_n = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
    let air_active = mem.enemy_air_active(obs.tick);
    let ally_helipads = obs.ally_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).count();
    let live_enemy_helis = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter).count();
    let want_pad_save = if mem.is_team_mode {
        mem.teammate_rank == 0 && ally_helipads == 0 && my_tanks_n >= 6
    } else {
        my_tanks_n >= 8 || (live_enemy_helis >= 2 && my_tanks_n >= 6)
    };
    let saving_for_helipad = want_pad_save && complete_factories >= 1 && helipads.is_empty()
        && air_active && mem.base_threat.is_none() && rem_supply >= 12;

    let mut tank_budget_rem = rem_supply;
    let live_helis = obs.my_units.iter().filter(|u| u.kind == UnitKind::Helicopter).count();
    let mut total_helis = live_helis + helipads.iter().map(|h| h.queue_len).sum::<usize>();
    if mem.playbook == Playbook::Air && !helipads.is_empty() {
        let limit = if has_any_factory { MAX_HELIS.min(my_tanks_n / 2 + EARLY_HELIS) } else { EARLY_HELIS };
        if let Some(pad) = helipads.iter().min_by_key(|h| h.queue_len) {
            if total_helis < limit && pad.queue_len < 1 && credits >= 550.0 && tank_budget_rem >= 3 {
                cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit { player_id: pid, building_id: pad.id, kind: UnitKind::Helicopter }));
                credits -= 550.0; tank_budget_rem = tank_budget_rem.saturating_sub(3); total_helis += 1;
            }
        }
    }
    let want_helis = if helipads.is_empty() || my_tanks_n < 3 { 0 } else if air_active { 3 } else { 1 };
    let mut saving_for_heli = false;
    if air_active && total_helis < 2.min(want_helis) {
        if let Some(pad) = helipads.iter().min_by_key(|h| h.queue_len) {
            if pad.queue_len < 2 && tank_budget_rem >= 4 {
                if credits >= 550.0 {
                    cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit { player_id: pid, building_id: pad.id, kind: UnitKind::Helicopter }));
                    credits -= 550.0; tank_budget_rem = tank_budget_rem.saturating_sub(4); total_helis += 1;
                } else if my_tanks_n >= 4 {
                    saving_for_heli = true;
                }
            }
        }
    }

    let (mut idle_facs_after, mut hungry_facs_after) = (0usize, 0usize);
    for fac in &factories {
        let desired_q = if !fac.is_complete() || saving_for_helipad || saving_for_heli { 1 } else { 2 };
        let mut q_after = fac.queue_len;
        let pad_hold = (saving_for_helipad && credits < 1800.0) || (saving_for_heli && credits < 950.0);
        if !pad_hold && fac.queue_len < desired_q && credits >= 400.0 && tank_budget_rem >= 3 {
            cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit { player_id: pid, building_id: fac.id, kind: UnitKind::Tank }));
            credits -= 400.0; tank_budget_rem = tank_budget_rem.saturating_sub(3); q_after += 1;
        }
        if q_after == 0 { idle_facs_after += 1; }
        if q_after < desired_q { hungry_facs_after += 1; }
    }
    if total_helis < want_helis && credits >= 550.0 && tank_budget_rem >= 4 {
        if let Some(pad) = helipads.iter().min_by_key(|h| h.queue_len) {
            if pad.queue_len < if pad.is_complete() { 2 } else { 1 } {
                cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit { player_id: pid, building_id: pad.id, kind: UnitKind::Helicopter }));
                credits -= 550.0; tank_budget_rem = tank_budget_rem.saturating_sub(4);
            }
        }
    }
    let reserve = reserve.max(if saving_for_helipad { 1400.0 } else { 0.0 });
    let unfinished_fac_reserve = if has_any_factory && complete_factories == 0 { 400.0 } else { 0.0 };
    let tank_upkeep_reserve = if has_any_factory { ((hungry_facs_after as f32) * 400.0).max(unfinished_fac_reserve) } else { 0.0 };
    let fac_idle_reserve = if has_any_factory { (idle_facs_after as f32) * 400.0 } else { 0.0 };

    let Some(brk) = barracks.iter().min_by_key(|b| b.queue_len) else { return };
    if brk.queue_len >= 3 { return; }
    if !has_any_factory {
        plan_opening_barracks(obs, mem, brk, credits, tank_budget_rem, cmds);
    } else {
        plan_post_factory_barracks(obs, mem, params, brk, complete_factories, credits, reserve, tank_upkeep_reserve, fac_idle_reserve, tank_budget_rem, cmds);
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
    let eng_total = live_eng + mem.queued_eng_ticks.len();
    let live_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count();
    let want_extra_eng: u8 = if mem.is_team_mode { 1 } else { 2 };
    let base_raiders = opening_rush_raiders(obs, mem);
    // 0-Engineer emergency ALWAYS trains an Engineer first, even under rush or with 4000+ cr!
    if eng_total == 0 && credits >= 100.0 && tank_budget_rem >= 1 {
        cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::QueueUnit { player_id: pid, building_id: brk.id, kind: UnitKind::Engineer }));
        return;
    }
    if base_raiders > 0 && live_inf < (base_raiders + 1).min(5) && !(credits >= 2200.0 && live_inf >= 3) && credits >= 80.0 && tank_budget_rem >= 1 {
        cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit { player_id: pid, building_id: brk.id, kind: UnitKind::Infantry }));
        return;
    }
    if mem.opening_inf_queued < 2 && live_eng >= 1 && credits >= 80.0 && tank_budget_rem >= 1 {
        cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit { player_id: pid, building_id: brk.id, kind: UnitKind::Infantry }));
        return;
    }
    // Replace any lost pre-Factory Engineer immediately so we always have >= 2 to erect Factory!
    let need_eng = mem.opening_eng_queued < want_extra_eng || eng_total < 2;
    if need_eng && credits >= 100.0 && tank_budget_rem >= 1 {
        cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit { player_id: pid, building_id: brk.id, kind: UnitKind::Engineer }));
        return;
    }
    let want_inf = if mem.playbook.opens_with_rush() { (SCOUTS + FIRST_WAVE) as u8 } else { 3 };
    if mem.opening_inf_queued < want_inf && credits >= 80.0 && tank_budget_rem >= 1 {
        cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit { player_id: pid, building_id: brk.id, kind: UnitKind::Infantry }));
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
    fac_idle_reserve: f32,
    tank_budget_rem: usize,
    cmds: &mut CmdList,
) {
    let pid = obs.player_id;
    let visible_scrap_val: u32 = obs.visible_scrap.iter().map(|s| s.credit_value as u32).sum();
    let desired_eng = if visible_scrap_val >= 400 && credits >= 220.0 {
        if mem.is_team_mode { 3 } else { 4 }
    } else if mem.is_team_mode {
        2
    } else {
        3
    };
    let live_eng = obs.my_units.iter().filter(|u| u.kind == UnitKind::Engineer).count();
    let eng_queued = mem.queued_eng_ticks.len();
    let eng_total = live_eng + eng_queued;
    let brk_q: usize = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Barracks)
        .map(|b| b.queue_len)
        .sum();
    let live_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count();
    let inf_total = live_inf + brk_q.saturating_sub(eng_queued);

    let my_tanks_n = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
    let besieged_low = mem.base_threat.is_some() && my_tanks_n < 3;
    // Replace lost Engineers cleanly: 0-Engineer emergency bypasses Tank reserve; 2nd Engineer
    // trains once every Factory is busy (unless base is overrun with <3 Tanks).
    if eng_total < desired_eng && tank_budget_rem >= 1 {
        let urgent_second = eng_total < 2 && complete_factories > 0 && fac_idle_reserve <= 0.0 && !besieged_low;
        let eff_reserve = if eng_total < 1 || urgent_second {
            0.0
        } else {
            reserve.max(tank_upkeep_reserve)
        };
        if credits >= 100.0 + eff_reserve {
            cmds.push((
                CommandPriority::MacroProduction,
                PlayerCommand::QueueUnit { player_id: pid, building_id: brk.id, kind: UnitKind::Engineer },
            ));
            return;
        }
    }

    let air_active = mem.enemy_air_active(obs.tick);
    let inf_heavy = mem.enemy_inf_heavy(obs.tick);
    let live_air_n = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter).count();
    let base_max_inf = if mem.is_team_mode && !air_active && !inf_heavy {
        params.inf_screen_target.saturating_sub(1).max(6)
    } else {
        params.inf_screen_target
    };
    let max_inf = if air_active {
        (base_max_inf + 4).min(12)
    } else if inf_heavy {
        (base_max_inf + 2).min(11)
    } else {
        base_max_inf
    };
    // Keep pure-Tank mirrors lean (2 spotters), but scale Infantry floor up to 4-6 when enemy
    // fields heavy Bazooka walls or Helicopters so our Tanks always have a screen!
    let emergency_floor = if complete_factories == 0 {
        0
    } else if air_active {
        if live_air_n >= 2 { 6 } else { 5 }
    } else if inf_heavy && my_tanks_n >= 3 {
        4
    } else if my_tanks_n >= 3 {
        2
    } else {
        1
    };
    let active_floor = if complete_factories == 0 {
        0
    } else if air_active {
        max_inf.min(9)
    } else if my_tanks_n >= 5 {
        max_inf.min(7)
    } else {
        4
    };
    if inf_total < max_inf && tank_budget_rem >= 1 {
        let eff_reserve = if inf_total < emergency_floor {
            0.0
        } else if inf_total < active_floor && fac_idle_reserve <= 0.0 && credits >= 140.0 {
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
        // Opening Factory leans slightly forward; rebuilt/threatened Factory tucks safely behind home!
        let fwd_frac = if mem.base_threat.is_some() { -0.10 } else if obs.tick > 5000 { -0.06 } else { 0.05 };
        let fwd = lerp_pt(home, enemy, fwd_frac);
        (fwd.0 + perp.0 * rank_sign * 4.0, fwd.1 + perp.1 * rank_sign * 4.0)
    } else {
        home
    };
    let bias = (perp.0 * rank_sign, perp.1 * rank_sign);
    find_build_site(obs, kind, anchor, enemy, bias).or_else(|| {
        // Big teams fill up all the ground near home. Settle near the closest Engineer instead.
        let e = obs.my_units.iter().filter(|u| mem.is_team_mode && u.kind == UnitKind::Engineer)
            .min_by(|a, b| dist_sq(a.x, a.z, home.0, home.1).total_cmp(&dist_sq(b.x, b.z, home.0, home.1)))?;
        find_build_site(obs, kind, (e.x, e.z), enemy, bias)
    })
}
