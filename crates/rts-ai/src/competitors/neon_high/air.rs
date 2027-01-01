//! Overwatch Air-Armor plan (`air`):
//! Barracks -> 4 Infantry -> Early Helipad -> Gunship raids & 44t Overwatch spotting for a 60t Tank line!
//! In 2v2, teammate 0 leads Overwatch Air-Armor while teammate 1 anchors Fast-Factory Tanks.

use rts_sim::types::{BuildingKind, PlayerCommand, ProjectileKind, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::genes::Params;
use super::geom::{
    axis_progress, clamp_map, dist, dist_sq, find_stealth_cover, next_unexplored_in_sector,
    step_toward, tank_centroid, Pt,
};
use super::macro_plan::{plan_post_factory_barracks, rush_inf_target, CmdList};
use super::state::Memory;

const HELIPAD_COST: f32 = 1400.0;
const BARRACKS_COST: f32 = 1200.0;
const FACTORY_COST: f32 = 2000.0;
const HELI_COST: f32 = 550.0;
const HELI_SUPPLY: usize = 4;

/// Opening Infantry count trained before saving for Helipad (2 scouts + 4 dug-in home guards).
fn air_open_inf_target(_mem: &Memory) -> u8 {
    6
}

/// Computes the next production building for `air` (shared Barracks->Infantry->Helipad->Factory opening).
pub fn desired_air_building(obs: &BotObservation<'_>, mem: &Memory) -> Option<BuildingKind> {
    let helipads_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).count();
    let factories_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory).count();
    let barracks_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).count();
    let has_unbuilt = obs.my_buildings.iter().any(|b| !b.is_complete());
    let live_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count();
    let my_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
    let want_def = rush_inf_target(obs, mem);
    let massive_rush = mem.enemy_rush_inf_peak >= if mem.is_team_mode { 14 } else { 9 };
    let was_rushed = massive_rush && (want_def > 0 || mem.rush_occurred);

    if barracks_n == 0 {
        return Some(BuildingKind::Barracks);
    }
    if has_unbuilt {
        return None;
    }
    // Only skip pre-Factory Helipad against a massive early Infantry swarm; normal pokes keep Helipad-first!
    if helipads_n == 0 && factories_n == 0 && !was_rushed {
        return Some(BuildingKind::Helipad);
    }
    if factories_n == 0 {
        if (want_def > 0 || mem.base_threat.is_some()) && live_inf < 7 && obs.economy.credits < FACTORY_COST {
            return None;
        }
        let want_pre_helis = 1;
        let ready = was_rushed || mem.air_helis_queued >= want_pre_helis || obs.tick >= 3200 || obs.economy.credits >= FACTORY_COST;
        return ready.then_some(BuildingKind::Factory);
    }
    if helipads_n == 0 && my_tanks >= 2 && mem.base_threat.is_none() && obs.economy.credits >= HELIPAD_COST {
        return Some(BuildingKind::Helipad);
    }
    if factories_n == 1 && my_tanks >= 6 && obs.economy.credits >= 2100.0 && obs.remaining_supply() >= 18 {
        return Some(BuildingKind::Factory);
    }
    if helipads_n == 1 && factories_n >= 2 && my_tanks >= 10 && obs.economy.credits >= 1600.0 && obs.remaining_supply() >= 16 {
        return Some(BuildingKind::Helipad);
    }
    None
}

/// Reserves credits cleanly for the next building in `air`, after our opening Infantry squad is queued.
pub fn air_credit_reserve(obs: &BotObservation<'_>, mem: &Memory) -> f32 {
    let helipads_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).count();
    let factories_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory).count();
    let barracks_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).count();
    let live_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count();
    let want_def = rush_inf_target(obs, mem);
    let massive_rush = mem.enemy_rush_inf_peak >= if mem.is_team_mode { 14 } else { 9 };
    let was_rushed = massive_rush && (want_def > 0 || mem.rush_occurred);
    if barracks_n == 0 {
        return BARRACKS_COST;
    }
    if (want_def > 0 || mem.base_threat.is_some()) && factories_n == 0 {
        if mem.base_threat.is_some() && obs.economy.credits < FACTORY_COST {
            return 0.0;
        }
        if live_inf < want_def.min(9) && !(obs.economy.credits >= FACTORY_COST && live_inf >= 5) {
            return 0.0;
        }
    }
    let want_eng = if mem.is_team_mode || obs.map_width <= 192 { 1 } else { 2 };
    let open_done = mem.opening_eng_queued >= want_eng && mem.opening_inf_queued >= air_open_inf_target(mem);
    if helipads_n == 0 && factories_n == 0 && !was_rushed {
        return if open_done { HELIPAD_COST } else { 0.0 };
    }
    let want_pre_helis = 1;
    if factories_n == 0 && (was_rushed || mem.air_helis_queued >= want_pre_helis || obs.tick >= 3200) {
        return if open_done || was_rushed { FACTORY_COST } else { 0.0 };
    }
    if helipads_n == 0 && factories_n >= 1 && obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count() >= 2
        && mem.base_threat.is_none()
    {
        return HELIPAD_COST;
    }
    0.0
}

/// Plans Mech-Air production: Heli #1 -> Direct Factory -> Heli #2 + continuous Tanks -> Barracks -> 3-5 Helis!
pub fn plan_air_production(
    obs: &BotObservation<'_>,
    mem: &Memory,
    params: &Params,
    cmds: &mut CmdList,
) {
    let pid = obs.player_id;
    let mut rem_supply = obs.remaining_supply();
    if rem_supply == 0 {
        return;
    }
    let mut credits = obs.economy.credits;
    if obs.tick < mem.saving_for_arty_until && obs.economy.artillery_cooldown_sec <= 4.0 {
        credits = (credits - 870.0).max(0.0);
    } else if obs.tick < mem.saving_for_smoke_until && obs.economy.smoke_cooldown_sec <= 2.5 {
        credits = (credits - 270.0).max(0.0);
    }

    let helipads: Vec<_> = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).collect();
    let factories: Vec<_> = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory).collect();
    let barracks: Vec<_> = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).collect();
    let has_fac = !factories.is_empty();
    let complete_facs = factories.iter().filter(|b| b.is_complete()).count();
    let my_tanks_n = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
    let live_eng = obs.my_units.iter().filter(|u| u.kind == UnitKind::Engineer).count();
    let eng_total = live_eng + mem.queued_eng_ticks.len();

    // 0-Engineer emergency ALWAYS first once Barracks exists.
    if eng_total == 0 && rem_supply >= 1 && credits >= 100.0 {
        if let Some(brk) = barracks.iter().min_by_key(|b| b.queue_len) {
            if brk.queue_len < 3 {
                cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::QueueUnit {
                    player_id: pid, building_id: brk.id, kind: UnitKind::Engineer,
                }));
                credits -= 100.0;
                rem_supply = rem_supply.saturating_sub(1);
            }
        }
    }

    // 0b. Emergency cancel of unfinished Helipad ONLY if a massive early swarm hits before 70% built.
    let want_def = rush_inf_target(obs, mem);
    let massive_rush = mem.enemy_rush_inf_peak >= if mem.is_team_mode { 14 } else { 9 };
    if want_def > 0 && massive_rush && !has_fac {
        if let Some(pad) = helipads.iter().find(|h| !h.is_complete() && h.build_progress < 0.70) {
            cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::CancelQueue {
                player_id: pid, building_id: pad.id, slot: 20,
            }));
            return;
        }
    }

    // 1. Opening Helicopter + sustained post-Factory Overwatch/Gunship wing (3-6 Helis by 7:30!).
    let mut total_helis = total_heli_count(obs);
    let air_active = mem.enemy_air_active(obs.tick);
    let live_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count();
    let base_under_siege = mem.base_threat.is_some() && !has_fac && credits < FACTORY_COST;
    let pause_heli_for_rush = want_def > 0 && !barracks.is_empty() && live_inf < want_def.min(7);
    let want_pre_helis = if base_under_siege { 2 } else { 1 };
    let urgent_pre_heli = !pause_heli_for_rush && !helipads.is_empty()
        && ((!has_fac && obs.tick < 3200 && total_helis < want_pre_helis && (base_under_siege || mem.air_helis_queued < 1))
            || (has_fac && complete_facs == 0 && total_helis < 2 && credits >= HELI_COST));
    let urgent_overwatch = !pause_heli_for_rush && complete_facs >= 1 && my_tanks_n >= 3
        && !helipads.is_empty() && total_helis < 3;
    let urgent_aa_heli = !pause_heli_for_rush && has_fac && air_active && mem.enemy_air_peak < 5
        && !helipads.is_empty() && total_helis < if mem.is_team_mode { 3 } else { 2 };
    let mut saving_for_aa_heli = false;
    if (urgent_pre_heli || urgent_overwatch || urgent_aa_heli) && rem_supply >= HELI_SUPPLY {
        if let Some(pad) = helipads.iter().min_by_key(|h| h.queue_len) {
            if pad.queue_len < if urgent_aa_heli { 2 } else { 1 } {
                if credits >= HELI_COST {
                    cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit {
                        player_id: pid, building_id: pad.id, kind: UnitKind::Helicopter,
                    }));
                    credits -= HELI_COST;
                    rem_supply = rem_supply.saturating_sub(HELI_SUPPLY);
                    total_helis += 1;
                } else if (urgent_aa_heli || (urgent_overwatch && total_helis == 0)) && my_tanks_n >= 3 {
                    saving_for_aa_heli = true;
                }
            }
        }
    }

    // 2. Continuous Factory Tank production — briefly hold only for urgent AA counter-Helis or post-rush Helipad!
    let (mut idle_facs, mut hungry_facs) = (0usize, 0usize);
    let rebuild_brk = barracks.is_empty() && complete_facs >= 1 && my_tanks_n >= 5 && credits < BARRACKS_COST;
    let saving_post_rush_pad = helipads.is_empty() && complete_facs >= 1 && my_tanks_n >= 2
        && mem.base_threat.is_none() && rem_supply >= 10;
    for fac in &factories {
        let desired_q = if rebuild_brk { 0 } else if !fac.is_complete() || saving_for_aa_heli || saving_post_rush_pad { 1 } else { 2 };
        let mut q_after = fac.queue_len;
        let hold = (saving_for_aa_heli && credits < 950.0) || (saving_post_rush_pad && credits < 1800.0 && fac.queue_len >= 1);
        if !hold && fac.queue_len < desired_q && credits >= 400.0 && rem_supply >= 3 {
            cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit {
                player_id: pid, building_id: fac.id, kind: UnitKind::Tank,
            }));
            credits -= 400.0;
            rem_supply = rem_supply.saturating_sub(3);
            q_after += 1;
        }
        if q_after == 0 { idle_facs += 1; }
        if q_after < desired_q { hungry_facs += 1; }
    }

    // 3. Post-Factory Overwatch & Gunship wing (scales up with Tank line to 4-6 Helis!).
    let want_helis = if !has_fac || pause_heli_for_rush {
        1
    } else if mem.is_team_mode {
        (4 + my_tanks_n / 3).min(6)
    } else {
        (3 + my_tanks_n / 3).min(6)
    };
    if has_fac && total_helis < want_helis && rem_supply >= HELI_SUPPLY {
        let tank_guard = if idle_facs > 0 && total_helis >= 3 {
            (idle_facs as f32) * 400.0
        } else {
            0.0
        };
        if credits >= HELI_COST + tank_guard {
            if let Some(pad) = helipads.iter().min_by_key(|h| h.queue_len) {
                let max_q = if pad.is_complete() { 2 } else { 1 };
                if pad.queue_len < max_q {
                    cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit {
                        player_id: pid, building_id: pad.id, kind: UnitKind::Helicopter,
                    }));
                    credits -= HELI_COST;
                    rem_supply = rem_supply.saturating_sub(HELI_SUPPLY);
                }
            }
        }
    }

    // 4. Barracks: shared rush defense + opening 2I+2E -> Bazooka screen; unified post-Factory barracks!
    let Some(brk) = barracks.iter().min_by_key(|b| b.queue_len) else { return };
    if brk.queue_len >= 3 || rem_supply == 0 { return; }
    if !has_fac {
        let reserve = air_credit_reserve(obs, mem);
        plan_air_opening_barracks(obs, mem, brk, !helipads.is_empty(), credits, rem_supply, reserve, cmds);
    } else {
        let fac_res = ((hungry_facs as f32) * 400.0).max(if complete_facs == 0 { 400.0 } else { 0.0 });
        let idle_res = (idle_facs as f32) * 400.0;
        plan_post_factory_barracks(obs, mem, params, brk, complete_facs, credits, 0.0, fac_res, idle_res, rem_supply, cmds);
    }
}

#[allow(clippy::too_many_arguments)]
fn plan_air_opening_barracks(
    obs: &BotObservation<'_>,
    mem: &Memory,
    brk: &crate::observe::ObservedBuilding,
    _has_helipad: bool,
    credits: f32,
    rem_supply: usize,
    _reserve: f32,
    cmds: &mut CmdList,
) {
    let pid = obs.player_id;
    let live_eng = obs.my_units.iter().filter(|u| u.kind == UnitKind::Engineer).count();
    let eng_total = live_eng + mem.queued_eng_ticks.len();
    let live_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count();
    let brk_q: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).map(|b| b.queue_len).sum();
    let inf_total = live_inf + brk_q.saturating_sub(mem.queued_eng_ticks.len());
    let want_def = rush_inf_target(obs, mem);
    let want_eng: u8 = if mem.is_team_mode || obs.map_width <= 192 { 1 } else { 2 };
    let want_open_inf = air_open_inf_target(mem);

    let siege_cap = if mem.base_threat.is_some() && credits < FACTORY_COST { 10 } else { want_def.min(9) };
    if (want_def > 0 || mem.base_threat.is_some()) && inf_total < siege_cap && !(credits >= FACTORY_COST && live_inf >= 5) && credits >= 80.0 && rem_supply >= 1 {
        cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::QueueUnit {
            player_id: pid, building_id: brk.id, kind: UnitKind::Infantry,
        }));
        return;
    }
    if mem.opening_inf_queued < 2 && live_eng >= 1 && credits >= 80.0 && rem_supply >= 1 {
        cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit {
            player_id: pid, building_id: brk.id, kind: UnitKind::Infantry,
        }));
        return;
    }
    if (mem.opening_eng_queued < want_eng || eng_total < 2) && credits >= 100.0 && rem_supply >= 1 {
        cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit {
            player_id: pid, building_id: brk.id, kind: UnitKind::Engineer,
        }));
        return;
    }
    if mem.opening_inf_queued < want_open_inf && credits >= 80.0 && rem_supply >= 1 {
        cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit {
            player_id: pid, building_id: brk.id, kind: UnitKind::Infantry,
        }));
        return;
    }
    // Keep a cohesive ground squad of at least 4 Infantry while saving for Factory (never drop to 0!).
    if _has_helipad && inf_total < 4 && credits >= 80.0 && credits < 1650.0 && rem_supply >= 1 {
        cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit {
            player_id: pid, building_id: brk.id, kind: UnitKind::Infantry,
        }));
    }
}

/// Commands the Gunship pack: dock reload/heal, opening Derrick scout, AA evasion, Engineer/Tank hunts.
pub fn micro_air_pack(obs: &BotObservation<'_>, mem: &mut Memory, cmds: &mut CmdList) {
    let (tick, pid, home) = (obs.tick, obs.player_id, mem.home_pt(obs));
    let pads: Vec<_> = obs.my_buildings.iter()
        .filter(|b| b.kind == BuildingKind::Helipad && b.is_complete())
        .collect();
    let mut pack: Vec<&ObservedUnit> = Vec::new();
    let mut resting: Vec<&ObservedUnit> = Vec::new();
    for h in obs.my_units.iter().filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked()) {
        let low_hp = h.hp < h.max_hp * 0.52;
        let need_reload = h.is_low_ammo() && !(h.hp >= h.max_hp * 0.72 && has_easy_chin_prey(obs, h));
        if !pads.is_empty() && (low_hp || need_reload) {
            resting.push(h);
        } else {
            pack.push(h);
        }
    }
    dispatch_heli_docking(obs, mem, &resting, &pads, cmds);
    if pack.is_empty() {
        return;
    }

    let mut active: Vec<&ObservedUnit> = Vec::new();
    for h in pack {
        let heard_aa = mem.heard_noises.iter().any(|n| {
            n.kind == ProjectileKind::Bazooka && tick.saturating_sub(n.tick) <= 40 && dist_sq(n.x, n.z, h.x, h.z) <= 34.0 * 34.0
        });
        let local_aa = aa_threat(obs, mem, (h.x, h.z), 29.5);
        if (h.hp < h.max_hp * 0.78 && (local_aa >= 1.2 || heard_aa)) || local_aa >= 2.5 {
            if mem.can_order(h.id, tick, 16) {
                let away = evade_aa_pt(obs, h, home);
                fly(obs, mem, vec![h.id], away, CommandPriority::CriticalSurvival, cmds);
            }
        } else {
            active.push(h);
        }
    }
    if active.is_empty() {
        return;
    }

    // In 1v1, Heli #1 sweeps BOTH friendly-half wings in the first 10s so our Engineer finds
    // Derricks immediately instead of wandering in fog until t=125s!
    if !mem.is_team_mode && tick < 1550 && active.len() == 1 && needs_opening_derrick_recon(obs, mem, home) {
        let h = active[0];
        let close_threat = obs.enemy_units.iter().any(|e| dist_sq(e.x, e.z, h.x, h.z) <= 28.0 * 28.0);
        if !close_threat {
            let enemy = mem.enemy_base_guess;
            let (dx, dz) = (enemy.0 - home.0, enemy.1 - home.1);
            let len = dx.hypot(dz).max(1.0);
            let perp = (-dz / len, dx / len);
            let phase = ((tick / 90) % 2) as usize;
            let lat_s = if phase == 0 { 0.34 } else { -0.34 };
            let wp = if obs.oil_derricks.iter().filter(|d| axis_progress((d.x, d.z), home, enemy) <= 0.48).count() == 0 {
                clamp_map(obs, home.0 + dx * 0.25 + perp.0 * (len * lat_s), home.1 + dz * 0.25 + perp.1 * (len * lat_s), 12.0)
            } else {
                next_unexplored_in_sector(obs, (h.x, h.z), home, enemy, 1 + phase)
                    .unwrap_or_else(|| clamp_map(obs, home.0 + dx * 0.30 - perp.0 * (len * 0.34), home.1 + dz * 0.30 - perp.1 * (len * 0.34), 12.0))
            };
            if (!h.is_moving() || dist_sq(h.x, h.z, wp.0, wp.1) < 18.0 * 18.0) && mem.can_order(h.id, tick, 20) {
                fly(obs, mem, vec![h.id], wp, CommandPriority::ArmyMovement, cmds);
            }
            return;
        }
    }

    let team_tanks: Vec<_> = obs.my_units.iter().chain(obs.ally_units.iter())
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    if let Some(tank_anc) = tank_centroid(&team_tanks) {
        let my_inf_n = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry && !u.is_docked()).count();
        let need_overwatch = team_tanks.len() >= 3 && (active.len() >= 2 || my_inf_n < 2);
        if need_overwatch {
            // Dedicate 1 Helicopter as a stationary 44t-vision Overwatch spotter ahead of our 60t Tank line!
            if let Some(ow_pos) = active.iter().enumerate()
                .max_by(|(_, a), (_, b)| a.hp.total_cmp(&b.hp))
                .map(|(i, _)| i)
            {
                let ow = active.remove(ow_pos);
                micro_overwatch_spotter(obs, mem, ow, tank_anc, home, cmds);
                if active.is_empty() {
                    return;
                }
            }
        }
    }

    let n = active.len() as f32;
    let center = (active.iter().map(|h| h.x).sum::<f32>() / n, active.iter().map(|h| h.z).sum::<f32>() / n);
    let tolerance = (n * 0.60 + 0.25).min(3.2);
    let defending_base = mem.base_threat.is_some();

    // Never fly a smaller Helicopter pack into a larger enemy Helicopter fleet — lure them over our AA!
    let enemy_helis_near = obs.enemy_units.iter()
        .filter(|e| e.kind == UnitKind::Helicopter && dist_sq(e.x, e.z, center.0, center.1) <= 46.0 * 46.0).count();
    let friendly_aa_near = obs.my_units.iter().chain(obs.ally_units.iter())
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked() && !u.is_hold_fire() && dist_sq(u.x, u.z, center.0, center.1) <= 30.0 * 30.0).count();
    if (enemy_helis_near > active.len() || (enemy_helis_near >= active.len() && active.iter().any(|h| h.hp < h.max_hp * 0.85)))
        && friendly_aa_near < 3
    {
        let ids: Vec<u32> = active.iter().map(|h| h.id).filter(|&id| mem.can_order(id, tick, 18)).collect();
        let aa_anchor = obs.my_units.iter()
            .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked() && !u.is_hold_fire() && (u.is_fortified() || u.is_garrisoned()))
            .min_by(|a, b| dist_sq(a.x, a.z, center.0, center.1).total_cmp(&dist_sq(b.x, b.z, center.0, center.1)))
            .map_or(home, |u| (u.x, u.z));
        fly(obs, mem, ids, step_toward(center, aa_anchor, 32.0), CommandPriority::CriticalSurvival, cmds);
        return;
    }

    if aa_threat(obs, mem, center, 34.0) > tolerance + if defending_base { 0.8 } else { 0.0 }
        && active.iter().any(|h| h.hp < h.max_hp * 0.86)
    {
        let ids: Vec<u32> = active.iter().map(|h| h.id).filter(|&id| mem.can_order(id, tick, 20)).collect();
        fly(obs, mem, ids, step_toward(center, home, 34.0), CommandPriority::CriticalSurvival, cmds);
        return;
    }

    if let Some(target_id) = pick_air_prey(obs, mem, center, active.len(), tolerance, home) {
        let unit_ids: Vec<u32> = active.iter().map(|h| h.id).filter(|&id| mem.can_order(id, tick, 20)).collect();
        if !unit_ids.is_empty() {
            mem.mark_ordered(&unit_ids, tick);
            cmds.push((CommandPriority::TacticalMicro, PlayerCommand::AttackEntity {
                player_id: pid, unit_ids, target_id, shift_queue: false,
            }));
        }
        return;
    }

    let spot = flank_patrol_spot(obs, mem, home, center, active.len(), tolerance);
    let ids: Vec<u32> = active.iter()
        .filter(|h| (!h.is_moving() || dist_sq(h.x, h.z, spot.0, spot.1) < 16.0 * 16.0) && mem.can_order(h.id, tick, 34))
        .map(|h| h.id)
        .collect();
    fly(obs, mem, ids, spot, CommandPriority::ArmyMovement, cmds);
}

/// Holds one Helicopter stationary at a safe 44-tile Overwatch perch ahead of our Tank line,
/// giving our 60-tile cannons zero-movement-penalty spotting even across smoke while staying >33t from AA!
fn micro_overwatch_spotter(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    h: &ObservedUnit,
    tank_anc: Pt,
    home: Pt,
    cmds: &mut CmdList,
) {
    let (tick, enemy) = (obs.tick, mem.pincer_target.unwrap_or(mem.enemy_base_guess));
    let focus = mem.base_threat.unwrap_or(enemy);
    let mut perch = step_toward(tank_anc, focus, 22.0);
    // Keep the Overwatch Heli outside 33t of enemy Infantry AA (still sees 44t!) and 40t of bigger air fleets.
    if let Some(near_inf) = obs.enemy_units.iter()
        .filter(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, perch.0, perch.1) <= 34.0 * 34.0)
        .min_by(|a, b| dist_sq(a.x, a.z, perch.0, perch.1).total_cmp(&dist_sq(b.x, b.z, perch.0, perch.1)))
    {
        perch = step_toward((near_inf.x, near_inf.z), tank_anc, 35.5);
    }
    if aa_threat(obs, mem, perch, 33.0) >= 1.8 {
        perch = step_toward(perch, home, 16.0);
    }
    let safe_perch = clamp_map(obs, perch.0, perch.1, 10.0);
    // Hold stationary once within 12t of perch so spotting has 1.0x error & fast 0.8s updates!
    if dist_sq(h.x, h.z, safe_perch.0, safe_perch.1) > 12.0 * 12.0 && mem.can_order(h.id, tick, 42) {
        fly(obs, mem, vec![h.id], safe_perch, CommandPriority::ArmyMovement, cmds);
    }
}

fn needs_opening_derrick_recon(obs: &BotObservation<'_>, mem: &Memory, home: Pt) -> bool {
    obs.oil_derricks.iter()
        .filter(|d| axis_progress((d.x, d.z), home, mem.enemy_base_guess) <= 0.48)
        .count() < 2
}

fn total_heli_count(obs: &BotObservation<'_>) -> usize {
    let live = obs.my_units.iter().filter(|u| u.kind == UnitKind::Helicopter).count();
    let queued: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).map(|b| b.queue_len).sum();
    live + queued
}

fn has_easy_chin_prey(obs: &BotObservation<'_>, h: &ObservedUnit) -> bool {
    obs.enemy_units.iter().any(|e| {
        matches!(e.kind, UnitKind::Engineer | UnitKind::Infantry) && dist_sq(e.x, e.z, h.x, h.z) <= 24.0 * 24.0
    }) && obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, h.x, h.z) <= 33.0 * 33.0).count() <= 1
}

fn dispatch_heli_docking(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    resting: &[&ObservedUnit],
    pads: &[&crate::observe::ObservedBuilding],
    cmds: &mut CmdList,
) {
    let (tick, pid) = (obs.tick, obs.player_id);
    for (idx, h) in resting.iter().enumerate() {
        if (h.is_moving() && !h.is_shooting()) || !mem.can_order(h.id, tick, 55) {
            continue;
        }
        let pad = pads.iter().enumerate().min_by(|(ia, a), (ib, b)| {
            let busy_a = if a.is_reloading_heli() { 10_000.0 } else if pads.len() > 1 && (*ia != idx % pads.len()) { 900.0 } else { 0.0 };
            let busy_b = if b.is_reloading_heli() { 10_000.0 } else if pads.len() > 1 && (*ib != idx % pads.len()) { 900.0 } else { 0.0 };
            (dist_sq(a.x, a.z, h.x, h.z) + busy_a).total_cmp(&(dist_sq(b.x, b.z, h.x, h.z) + busy_b))
        });
        if let Some((_, p)) = pad {
            mem.mark_ordered(&[h.id], tick);
            cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::RepairAtBuilding {
                player_id: pid, unit_ids: vec![h.id], building_id: p.id, shift_queue: false,
            }));
        }
    }
}

/// Weighted AA danger near `p`: bazooka-mode & fortified Infantry weigh highest; fog AA remembered 11s.
fn aa_threat(obs: &BotObservation<'_>, mem: &Memory, p: Pt, r: f32) -> f32 {
    let r2 = r * r;
    let mut sum = 0.0_f32;
    for e in &obs.enemy_units {
        if e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, p.0, p.1) <= r2 {
            sum += if e.is_bazooka_mode() { 1.50 }
                else if e.is_fortified() || e.is_garrisoned() { 1.35 }
                else if e.is_moving() { 0.20 }
                else { 0.90 };
        }
    }
    for tr in mem.enemy_units.values() {
        if tr.kind == UnitKind::Infantry
            && obs.tick.saturating_sub(tr.last_seen_tick) <= 220
            && dist_sq(tr.x, tr.z, p.0, p.1) <= r2
            && !obs.enemy_units.iter().any(|u| u.id == tr.id)
        {
            sum += 0.85;
        }
    }
    sum
}

fn evade_aa_pt(obs: &BotObservation<'_>, h: &ObservedUnit, home: Pt) -> Pt {
    let threat = obs.enemy_units.iter()
        .filter(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, h.x, h.z) <= 35.0 * 35.0)
        .min_by(|a, b| dist_sq(a.x, a.z, h.x, h.z).total_cmp(&dist_sq(b.x, b.z, h.x, h.z)));
    if let Some(e) = threat {
        let away = step_toward((e.x, e.z), (h.x, h.z), dist(e.x, e.z, h.x, h.z) + 26.0);
        (away.0 * 0.65 + home.0 * 0.35, away.1 * 0.65 + home.1 * 0.35)
    } else {
        step_toward((h.x, h.z), home, 28.0)
    }
}

/// Focus-fire selector: enemy Helis > home defense > Engineers on Derricks > Tank support > spotters.
fn pick_air_prey(
    obs: &BotObservation<'_>,
    mem: &Memory,
    center: Pt,
    pack_n: usize,
    tolerance: f32,
    home: Pt,
) -> Option<u32> {
    let team_tanks: Vec<_> = obs.my_units.iter().chain(obs.ally_units.iter())
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    let tank_anc = tank_centroid(&team_tanks);
    let mut best: Option<(f32, u32)> = None;

    for e in &obs.enemy_units {
        let risk = aa_threat(obs, mem, (e.x, e.z), 29.5);
        let defending_home = dist_sq(e.x, e.z, home.0, home.1) <= 62.0 * 62.0;
        let near_our_tanks = tank_anc.is_some_and(|anc| dist_sq(anc.0, anc.1, e.x, e.z) <= 50.0 * 50.0);
        // Never dive into a bigger enemy air fleet or massed Bazooka blob (even at home!).
        if e.kind == UnitKind::Helicopter {
            let e_fleet = obs.enemy_units.iter()
                .filter(|o| o.kind == UnitKind::Helicopter && dist_sq(o.x, o.z, e.x, e.z) <= 42.0 * 42.0).count();
            let our_aa = obs.my_units.iter().chain(obs.ally_units.iter())
                .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked() && !u.is_hold_fire() && dist_sq(u.x, u.z, e.x, e.z) <= 30.0 * 30.0).count();
            if e_fleet > pack_n && our_aa < 3 { continue; }
        }
        let max_risk = tolerance
            + if defending_home && e.kind != UnitKind::Infantry { 0.8 } else { 0.0 }
            + if near_our_tanks && e.kind != UnitKind::Infantry { 0.5 } else { 0.0 };
        if risk > max_risk || (e.kind == UnitKind::Infantry && !defending_home && pack_n < 3 && risk > 0.95) {
            continue;
        }
        let d = dist(e.x, e.z, center.0, center.1);
        if d > 140.0 && !defending_home {
            continue;
        }
        let near_derrick = obs.oil_derricks.iter().any(|dr| dist_sq(dr.x, dr.z, e.x, e.z) <= 22.0 * 22.0);
        let worth = match e.kind {
            UnitKind::Helicopter => 250.0,
            UnitKind::Engineer => 210.0 + if near_derrick { 50.0 } else { 0.0 },
            UnitKind::Tank => 195.0 + if near_our_tanks { 85.0 } else { 0.0 },
            UnitKind::Infantry => 140.0 + if near_our_tanks { 75.0 } else { 0.0 },
        };
        let hp_bonus = (1.0 - (e.hp / e.max_hp.max(1.0)).clamp(0.05, 1.0)) * 80.0;
        let home_bonus = if defending_home { 130.0 } else { 0.0 };
        let score = worth + hp_bonus + home_bonus - d * 0.70 - risk * 22.0;
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, e.id));
        }
    }

    if pack_n >= 2 && best.is_none_or(|(s, _)| s < 105.0) {
        for b in &obs.enemy_buildings {
            if !b.kind.is_production() {
                continue;
            }
            let risk = aa_threat(obs, mem, (b.x, b.z), 34.0);
            if risk > tolerance * 0.70 {
                continue;
            }
            let d = dist(b.x, b.z, center.0, center.1);
            let worth = match b.kind {
                BuildingKind::Helipad => 220.0,
                BuildingKind::Factory => 170.0,
                BuildingKind::Barracks => 140.0,
                _ => 0.0,
            };
            let hp_bonus = (1.0 - (b.hp / b.max_hp.max(1.0)).clamp(0.05, 1.0)) * 70.0;
            let score = worth + hp_bonus - d * 0.65 - risk * 26.0;
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, b.id));
            }
        }
    }
    best.map(|(_, id)| id)
}

/// Sweeps outer-flank enemy Oil Derricks and stealth cover ahead of our flanks.
fn flank_patrol_spot(
    obs: &BotObservation<'_>,
    mem: &Memory,
    home: Pt,
    center: Pt,
    pack_n: usize,
    tolerance: f32,
) -> Pt {
    let enemy = mem.enemy_base_guess;
    let sign = if mem.is_team_mode {
        if mem.teammate_rank % 2 == 0 { 1.0 } else { -1.0 }
    } else {
        mem.flank_sign
    };
    let dx = enemy.0 - home.0;
    let dz = enemy.1 - home.1;
    let len = dx.hypot(dz).max(1.0);
    let perp = (-dz / len, dx / len);
    let lat = ((center.0 - home.0) * perp.0 + (center.1 - home.1) * perp.1) * sign;
    let prog = axis_progress(center, home, enemy);
    let pt = |p: f32, lf: f32| {
        clamp_map(obs, home.0 + dx * p + perp.0 * (len * lf), home.1 + dz * p + perp.1 * (len * lf), 12.0)
    };

    if prog < 0.48 && lat < len * 0.22 {
        return pt(0.46, sign * 0.36);
    }

    let mut spots: Vec<Pt> = obs.oil_derricks.iter()
        .filter(|d| {
            let p = axis_progress((d.x, d.z), home, enemy);
            p >= 0.44 && (pack_n >= 2 || p <= 0.74)
        })
        .map(|d| (d.x, d.z))
        .collect();
    spots.sort_by(|a, b| {
        let la = ((a.0 - home.0) * perp.0 + (a.1 - home.1) * perp.1) * sign;
        let lb = ((b.0 - home.0) * perp.0 + (b.1 - home.1) * perp.1) * sign;
        lb.total_cmp(&la)
    });
    spots.push(pt(0.66, sign * 0.36));
    let cover_flank = pt(0.62, sign * 0.28);
    spots.push(find_stealth_cover(obs, cover_flank.0, cover_flank.1, 14));
    if pack_n >= 2 {
        spots.push(pt(0.76, sign * 0.32));
        spots.push(pt(0.64, -sign * 0.34));
    }
    // When operating without ground Infantry spotters, weave ahead of our Tank line to provide 39t vision!
    let my_tanks: Vec<_> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    let my_inf_n = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry && !u.is_docked()).count();
    if my_inf_n < 2 && my_tanks.len() >= 3 {
        if let Some(tc) = tank_centroid(&my_tanks) {
            let spot_a = clamp_map(obs, tc.0 + (dx / len) * 20.0 + perp.0 * (sign * 16.0), tc.1 + (dz / len) * 20.0 + perp.1 * (sign * 16.0), 12.0);
            let spot_b = clamp_map(obs, tc.0 + (dx / len) * 20.0 - perp.0 * (sign * 16.0), tc.1 + (dz / len) * 20.0 - perp.1 * (sign * 16.0), 12.0);
            spots.insert(0, spot_a);
            spots.insert(1, spot_b);
        }
    }
    spots.retain(|&p| aa_threat(obs, mem, p, 34.0) <= tolerance);
    if spots.is_empty() {
        return pt(0.46, sign * 0.32);
    }
    spots[(obs.tick / 200) as usize % spots.len()]
}

fn fly(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    unit_ids: Vec<u32>,
    to: Pt,
    priority: CommandPriority,
    cmds: &mut CmdList,
) {
    if unit_ids.is_empty() {
        return;
    }
    mem.mark_ordered(&unit_ids, obs.tick);
    let (x, z) = clamp_map(obs, to.0, to.1, 8.0);
    cmds.push((priority, PlayerCommand::Move {
        player_id: obs.player_id, unit_ids, x, z, shift_queue: false,
    }));
}
