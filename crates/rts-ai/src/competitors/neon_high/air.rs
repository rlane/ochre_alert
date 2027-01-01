//! Fast-Helipad Air-Armor plan (`air`):
//! Barracks -> 7 Infantry -> Factory (~3:00) -> Immediate Helipad right after Tank #1 (~3:45)
//! -> 4-6 Gunship flank wolfpack raiding Derricks, Engineers & rear armor alongside Tanks!
//! Both 1v1 and both 2v2 teammates run this exact combined-arms build on opposite outer wings.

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

const BARRACKS_COST: f32 = 1200.0;
const HELIPAD_COST: f32 = 1400.0;
const FACTORY_COST: f32 = 2000.0;
const HELI_COST: f32 = 550.0;
const HELI_SUPPLY: usize = 4;

fn air_open_inf_target(mem: &Memory) -> u8 {
    if mem.is_team_mode { 9 } else { 9 }
}

/// Computes the next production building for `air`:
/// Barracks -> Factory #1 (~3:00) -> Immediate Helipad #1 (right after Tank #1, ~3:45) -> 2nd Factory!
pub fn desired_air_building(obs: &BotObservation<'_>, mem: &Memory) -> Option<BuildingKind> {
    let barracks_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).count();
    let helipads_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).count();
    let factories_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory).count();
    let has_unbuilt = obs.my_buildings.iter().any(|b| !b.is_complete());
    let live_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count();
    let my_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
    let total_helis = total_heli_count(obs);
    let want_def = rush_inf_target(obs, mem);

    if barracks_n == 0 {
        return Some(BuildingKind::Barracks);
    }
    if has_unbuilt {
        return None;
    }
    // Factory #1 first so `air` never dies with 0 Tanks at 4:00!
    if factories_n == 0 {
        if (want_def > 0 || mem.base_threat.is_some()) && live_inf < 7 && obs.economy.credits < FACTORY_COST {
            return None;
        }
        return Some(BuildingKind::Factory);
    }
    // Immediate Helipad #1 right after Factory completes (so Helipad lands ~3:35-3:55, 4 min ahead of ambush)!
    let complete_facs = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory && b.is_complete()).count();
    if helipads_n == 0 && (complete_facs >= 1 || obs.tick >= 3800) && obs.remaining_supply() >= 8 {
        return Some(BuildingKind::Helipad);
    }
    if factories_n == 1 && my_tanks >= 6 && total_helis >= 4 && obs.economy.credits >= 2100.0 && obs.remaining_supply() >= 18 {
        return Some(BuildingKind::Factory);
    }
    if helipads_n == 1 && factories_n >= 2 && my_tanks >= 9 && obs.economy.credits >= 1600.0 && obs.remaining_supply() >= 16 {
        return Some(BuildingKind::Helipad);
    }
    None
}

/// Reserves credits cleanly for Factory #1, then immediately for Helipad #1 right after Tank #1!
pub fn air_credit_reserve(obs: &BotObservation<'_>, mem: &Memory) -> f32 {
    let barracks_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).count();
    let helipads_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).count();
    let factories_n = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory).count();
    let live_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count();
    let want_def = rush_inf_target(obs, mem);

    if barracks_n == 0 {
        return BARRACKS_COST;
    }
    let under_attack = mem.base_threat.is_some();
    let want_eng = if mem.is_team_mode { 1 } else { 2 };
    let open_done = mem.opening_eng_queued >= want_eng && mem.opening_inf_queued >= air_open_inf_target(mem);
    if factories_n == 0 {
        if !open_done { return 0.0; }
        if (want_def > 0 || under_attack) && live_inf < want_def.max(10)
            && !(obs.economy.credits >= FACTORY_COST && live_inf >= if under_attack { 8 } else { 6 })
        {
            return 0.0;
        }
        return FACTORY_COST;
    }
    let complete_facs = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory && b.is_complete()).count();
    if helipads_n == 0 && (complete_facs >= 1 || obs.tick >= 3800) {
        return HELIPAD_COST;
    }
    0.0
}

/// Plans `air` production: continuous Gunships up to fleet target (6-9) BEFORE extra Tanks,
/// with anti-hoard home Infantry defense against early rushes.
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
    let live_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count();
    let want_def = rush_inf_target(obs, mem);
    let reserve = air_credit_reserve(obs, mem);

    // 0. 0-Engineer emergency ALWAYS first once Barracks exists.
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

    // 1. Combined Air-Armor balance:
    //    - Save for Helipad #1 immediately once Tank #1 is out (keeping 1 Tank in queue only if credits >= 1800 or Tank < 2).
    //    - Once Helipad #1 exists, fund 4-6 Gunships BEFORE Factory's 2nd slot (and prioritize Gunships #1-3 so army >= 20% air!).
    let mut total_helis = total_heli_count(obs);
    let pause_heli_for_rush = (want_def > 0 || mem.base_threat.is_some())
        && !barracks.is_empty() && live_inf < want_def.min(9) && total_helis >= 2;
    let want_helis = if helipads.is_empty() {
        0
    } else if mem.is_team_mode {
        (4 + my_tanks_n / 4).min(6)
    } else {
        (4 + my_tanks_n / 3).min(7)
    };
    let rebuild_brk = barracks.is_empty() && complete_facs >= 1
        && (my_tanks_n >= 3 || (my_tanks_n >= 2 && mem.base_threat.is_none())) && credits < BARRACKS_COST;
    let saving_for_pad = helipads.is_empty() && has_fac && reserve >= HELIPAD_COST;

    // 1a. Fund urgent Gunships #1-3 FIRST once Helipad is up (so we always field a true 4-6 Gunship wing!).
    let mut saving_for_heli = false;
    if !rebuild_brk && !pause_heli_for_rush && !helipads.is_empty() && total_helis < 3.min(want_helis) && rem_supply >= HELI_SUPPLY {
        let mut pads_sorted = helipads.clone();
        pads_sorted.sort_by_key(|h| (h.queue_len, !h.is_complete()));
        for pad in pads_sorted {
            if total_helis >= 3.min(want_helis) || rem_supply < HELI_SUPPLY { break; }
            let max_q = if pad.is_complete() { 2 } else { 1 };
            if pad.queue_len >= max_q { continue; }
            if credits >= HELI_COST {
                cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit {
                    player_id: pid, building_id: pad.id, kind: UnitKind::Helicopter,
                }));
                credits -= HELI_COST;
                rem_supply = rem_supply.saturating_sub(HELI_SUPPLY);
                total_helis += 1;
            } else if my_tanks_n >= 2 {
                saving_for_heli = true;
                break;
            }
        }
    }

    // 1b. Keep Factory training Tanks continuously (briefly pause after Tank #1 while saving 1400 cr for Helipad #1,
    //     or while funding urgent Gunships #1-3 so army hits >= 22% air by 5:00!).
    let mut fac_q: Vec<usize> = factories.iter().map(|f| f.queue_len).collect();
    let tanks_total = my_tanks_n + fac_q.iter().sum::<usize>();
    for (i, fac) in factories.iter().enumerate() {
        let pad_hold = saving_for_pad && tanks_total >= 1 && mem.base_threat.is_none() && credits < HELIPAD_COST + 400.0;
        let heli_hold = saving_for_heli && tanks_total >= 2 && mem.base_threat.is_none() && credits < HELI_COST + 400.0;
        if !rebuild_brk && !pad_hold && !heli_hold && fac_q[i] == 0 && credits >= 400.0 && rem_supply >= 3 {
            cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit {
                player_id: pid, building_id: fac.id, kind: UnitKind::Tank,
            }));
            credits -= 400.0;
            rem_supply = rem_supply.saturating_sub(3);
            fac_q[i] += 1;
        }
    }

    // 1c. Grow Gunship wing to full 4-7 target BEFORE Factory queues slot #2!
    if !rebuild_brk && !pause_heli_for_rush && !helipads.is_empty() && total_helis < want_helis && rem_supply >= HELI_SUPPLY {
        let mut pads_sorted = helipads.clone();
        pads_sorted.sort_by_key(|h| (h.queue_len, !h.is_complete()));
        for pad in pads_sorted {
            if total_helis >= want_helis || rem_supply < HELI_SUPPLY { break; }
            let max_q = if pad.is_complete() { 2 } else { 1 };
            if pad.queue_len >= max_q { continue; }
            if credits >= HELI_COST {
                cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit {
                    player_id: pid, building_id: pad.id, kind: UnitKind::Helicopter,
                }));
                credits -= HELI_COST;
                rem_supply = rem_supply.saturating_sub(HELI_SUPPLY);
                total_helis += 1;
            } else if complete_facs >= 1 && my_tanks_n >= 2 && total_helis < want_helis.min(5) {
                saving_for_heli = true;
                break;
            }
        }
    }

    // 2. Top up Factory's 2nd queue slot once Helipad & Gunship wing are funded.
    let (mut idle_facs, mut hungry_facs) = (0usize, 0usize);
    for (i, fac) in factories.iter().enumerate() {
        let desired_q = if rebuild_brk { 0 } else if !fac.is_complete() || saving_for_heli || saving_for_pad { 1 } else { 2 };
        let mut q_after = fac_q[i];
        let hold = (saving_for_heli && credits < 950.0) || (saving_for_pad && credits < 1800.0);
        if !hold && q_after < desired_q && credits >= 400.0 && rem_supply >= 3 {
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

    // 3. Barracks: opening 2I+E+guards + anti-rush defense, or post-Factory spotter/AA screen.
    let Some(brk) = barracks.iter().min_by_key(|b| b.queue_len) else { return };
    if brk.queue_len >= 3 || rem_supply == 0 { return; }
    if !has_fac {
        plan_air_opening_barracks(obs, mem, brk, !helipads.is_empty(), credits, rem_supply, reserve, cmds);
    } else if saving_for_pad && live_inf >= 5 && credits < HELIPAD_COST + 80.0 {
        // Hold non-emergency Infantry briefly (~35s) while saving 1400 cr for Helipad #1!
    } else {
        let fac_res = ((hungry_facs as f32) * 400.0).max(if complete_facs == 0 { 400.0 } else { 0.0 });
        let idle_res = (idle_facs as f32) * 400.0;
        let air_res = if saving_for_pad { HELIPAD_COST } else if saving_for_heli { HELI_COST } else { 0.0 };
        plan_post_factory_barracks(obs, mem, params, brk, complete_facs, credits, air_res, fac_res, idle_res, rem_supply, cmds);
    }
}

#[allow(clippy::too_many_arguments)]
fn plan_air_opening_barracks(
    obs: &BotObservation<'_>,
    mem: &Memory,
    brk: &crate::observe::ObservedBuilding,
    has_helipad: bool,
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

    let under_attack = mem.base_threat.is_some();
    let siege_cap = want_def.min(if mem.is_team_mode { 9 } else { 10 }).max(if under_attack { 8 } else { 0 });
    if siege_cap > 0 && inf_total < siege_cap && credits >= 80.0 && rem_supply >= 1 {
        if !(has_helipad && credits >= FACTORY_COST && live_inf >= 6) {
            cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::QueueUnit {
                player_id: pid, building_id: brk.id, kind: UnitKind::Infantry,
            }));
            return;
        }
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
    if (mem.opening_inf_queued < want_open_inf || (inf_total < 7 && credits < 1920.0)) && credits >= 80.0 && rem_supply >= 1 {
        cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit {
            player_id: pid, building_id: brk.id, kind: UnitKind::Infantry,
        }));
        return;
    }
    // Keep at least 4 home guards while saving for Factory, never delaying Factory at 1500+ cr!
    if has_helipad && inf_total < 4 && credits >= 80.0 && credits < 1550.0 && rem_supply >= 1 {
        cmds.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit {
            player_id: pid, building_id: brk.id, kind: UnitKind::Infantry,
        }));
    }
}

/// Commands the Gunship strike fleet: dual-pad reload/heal cycling, AA evasion,
/// Overwatch spotting when Tanks are active, and wide outer-flank raids on Engineers/Tanks/production.
pub fn micro_air_pack(obs: &BotObservation<'_>, mem: &mut Memory, cmds: &mut CmdList) {
    let (tick, pid, home) = (obs.tick, obs.player_id, mem.home_pt(obs));
    let pads: Vec<_> = obs.my_buildings.iter()
        .filter(|b| b.kind == BuildingKind::Helipad && b.is_complete())
        .collect();
    let mut pack: Vec<&ObservedUnit> = Vec::new();
    let mut resting: Vec<&ObservedUnit> = Vec::new();
    for h in obs.my_units.iter().filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked()) {
        let low_hp = h.hp < h.max_hp * 0.58;
        let need_reload = h.is_low_ammo() && !(h.hp >= h.max_hp * 0.76 && has_easy_chin_prey(obs, h));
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
            n.kind == ProjectileKind::Bazooka && tick.saturating_sub(n.tick) <= 45 && dist_sq(n.x, n.z, h.x, h.z) <= 35.0 * 35.0
        });
        let local_aa = aa_threat(obs, mem, (h.x, h.z), 32.0);
        if (h.hp < h.max_hp * 0.82 && (local_aa >= 1.0 || heard_aa)) || local_aa >= 2.1 {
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

    // Dedicate 1 Overwatch spotter Heli when we have a Tank line (>= 3 Tanks) and >= 3 active Gunships.
    let team_tanks: Vec<_> = obs.my_units.iter().chain(obs.ally_units.iter())
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    if let Some(tank_anc) = tank_centroid(&team_tanks) {
        let my_inf_n = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry && !u.is_docked()).count();
        if team_tanks.len() >= 3 && (active.len() >= 3 || (active.len() >= 2 && my_inf_n < 2)) {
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
    let tolerance = (n * 0.45 + 0.15).min(2.2);

    // Never fly a smaller pack into a larger enemy air fleet — lure over our AA Bazookas!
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

    if aa_threat(obs, mem, center, 34.0) > tolerance + if mem.base_threat.is_some() { 0.8 } else { 0.0 }
        && active.iter().any(|h| h.hp < h.max_hp * 0.86)
    {
        let ids: Vec<u32> = active.iter().map(|h| h.id).filter(|&id| mem.can_order(id, tick, 20)).collect();
        fly(obs, mem, ids, step_toward(center, home, 34.0), CommandPriority::CriticalSurvival, cmds);
        return;
    }

    if let Some((target_id, tpt, is_tank)) = pick_air_prey(obs, mem, center, active.len(), tolerance, home) {
        let unit_ids: Vec<u32> = active.iter().map(|h| h.id).filter(|&id| mem.can_order(id, tick, 20)).collect();
        if !unit_ids.is_empty() {
            // If a big pack approaches an enemy Tank from the front, swing around to its flank/rear if safe!
            let d_tgt = dist(center.0, center.1, tpt.0, tpt.1);
            if is_tank && active.len() >= 3 && d_tgt > 38.0 && d_tgt < 95.0 {
                let sign = flank_sign(mem);
                let (dx, dz) = (tpt.0 - center.0, tpt.1 - center.1);
                let len = dx.hypot(dz).max(1.0);
                let perp = (-dz / len, dx / len);
                let swing = clamp_map(obs, tpt.0 + perp.0 * sign * 30.0, tpt.1 + perp.1 * sign * 30.0, 10.0);
                if aa_threat(obs, mem, swing, 32.0) <= tolerance {
                    fly(obs, mem, unit_ids, swing, CommandPriority::TacticalMicro, cmds);
                    return;
                }
            }
            mem.mark_ordered(&unit_ids, tick);
            cmds.push((CommandPriority::TacticalMicro, PlayerCommand::AttackEntity {
                player_id: pid, unit_ids, target_id, shift_queue: false,
            }));
        }
        return;
    }

    let spot = flank_patrol_spot(obs, mem, home, center, active.len(), tolerance);
    let ids: Vec<u32> = active.iter()
        .filter(|h| (!h.is_moving() || dist_sq(h.x, h.z, spot.0, spot.1) < 16.0 * 16.0) && mem.can_order(h.id, tick, 32))
        .map(|h| h.id)
        .collect();
    fly(obs, mem, ids, spot, CommandPriority::ArmyMovement, cmds);
}

/// Holds one Helicopter stationary at a safe 44-tile Overwatch perch ahead of our Tank line.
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
    if dist_sq(h.x, h.z, safe_perch.0, safe_perch.1) > 12.0 * 12.0 && mem.can_order(h.id, tick, 42) {
        fly(obs, mem, vec![h.id], safe_perch, CommandPriority::ArmyMovement, cmds);
    }
}

fn flank_sign(mem: &Memory) -> f32 {
    if mem.is_team_mode {
        if mem.teammate_rank % 2 == 0 { 1.0 } else { -1.0 }
    } else {
        mem.flank_sign
    }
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
        if (h.is_moving() && !h.is_shooting()) || !mem.can_order(h.id, tick, 50) {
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
                else if e.is_moving() { 0.25 }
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

/// Focus-fire selector: enemy Helis > Engineers on Derricks > undefended Tanks > production > isolated scouts.
fn pick_air_prey(
    obs: &BotObservation<'_>,
    mem: &Memory,
    center: Pt,
    pack_n: usize,
    tolerance: f32,
    home: Pt,
) -> Option<(u32, Pt, bool)> {
    let team_tanks: Vec<_> = obs.my_units.iter().chain(obs.ally_units.iter())
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    let tank_anc = tank_centroid(&team_tanks);
    let mut best: Option<(f32, u32, Pt, bool)> = None;

    for e in &obs.enemy_units {
        let risk = aa_threat(obs, mem, (e.x, e.z), 30.0);
        let defending_home = dist_sq(e.x, e.z, home.0, home.1) <= 62.0 * 62.0;
        let near_our_tanks = tank_anc.is_some_and(|anc| dist_sq(anc.0, anc.1, e.x, e.z) <= 50.0 * 50.0);
        if e.kind == UnitKind::Helicopter {
            let e_fleet = obs.enemy_units.iter()
                .filter(|o| o.kind == UnitKind::Helicopter && dist_sq(o.x, o.z, e.x, e.z) <= 42.0 * 42.0).count();
            let our_aa = obs.my_units.iter().chain(obs.ally_units.iter())
                .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked() && !u.is_hold_fire() && dist_sq(u.x, u.z, e.x, e.z) <= 30.0 * 30.0).count();
            if e_fleet > pack_n && our_aa < 3 { continue; }
        }
        let max_risk = tolerance
            + if defending_home && e.kind != UnitKind::Infantry { 0.8 } else { 0.0 }
            + if near_our_tanks && e.kind != UnitKind::Infantry { 0.6 } else { 0.0 };
        if risk > max_risk || (e.kind == UnitKind::Infantry && !defending_home && pack_n < 3 && risk > 1.0) {
            continue;
        }
        let d = dist(e.x, e.z, center.0, center.1);
        if d > 160.0 && !defending_home {
            continue;
        }
        let near_derrick = obs.oil_derricks.iter().any(|dr| dist_sq(dr.x, dr.z, e.x, e.z) <= 22.0 * 22.0);
        let worth = match e.kind {
            UnitKind::Helicopter => 255.0,
            UnitKind::Engineer => 225.0 + if near_derrick { 55.0 } else { 0.0 },
            UnitKind::Tank => 210.0 + if near_our_tanks { 80.0 } else if pack_n >= 3 { 45.0 } else { 0.0 },
            UnitKind::Infantry => 135.0 + if near_our_tanks { 70.0 } else { 0.0 },
        };
        let hp_bonus = (1.0 - (e.hp / e.max_hp.max(1.0)).clamp(0.05, 1.0)) * 85.0;
        let home_bonus = if defending_home { 130.0 } else { 0.0 };
        let score = worth + hp_bonus + home_bonus - d * 0.65 - risk * 22.0;
        if best.is_none_or(|(s, ..)| score > s) {
            best = Some((score, e.id, (e.x, e.z), e.kind == UnitKind::Tank));
        }
    }

    // Strike undefended enemy production buildings aggressively once pack >= 2 (especially >= 4 Helis!).
    let bldg_floor = if pack_n >= 4 { 170.0 } else { 110.0 };
    if pack_n >= 2 && best.is_none_or(|(s, ..)| s < bldg_floor) {
        for b in &obs.enemy_buildings {
            if !b.kind.is_production() {
                continue;
            }
            let risk = aa_threat(obs, mem, (b.x, b.z), 34.0);
            if risk > tolerance * 0.78 {
                continue;
            }
            let d = dist(b.x, b.z, center.0, center.1);
            let worth = match b.kind {
                BuildingKind::Helipad => 240.0,
                BuildingKind::Factory => 215.0,
                BuildingKind::Barracks => 185.0,
                _ => 0.0,
            };
            let hp_bonus = (1.0 - (b.hp / b.max_hp.max(1.0)).clamp(0.05, 1.0)) * 80.0;
            let score = worth + hp_bonus - d * 0.55 - risk * 26.0;
            if best.is_none_or(|(s, ..)| score > s) {
                best = Some((score, b.id, (b.x, b.z), false));
            }
        }
    }
    best.map(|(_, id, pt, is_t)| (id, pt, is_t))
}

/// Routes the Gunship wolfpack around the outer map perimeter to raid enemy Derricks and rear base!
fn flank_patrol_spot(
    obs: &BotObservation<'_>,
    mem: &Memory,
    home: Pt,
    center: Pt,
    pack_n: usize,
    tolerance: f32,
) -> Pt {
    let enemy = mem.enemy_base_guess;
    let sign = flank_sign(mem);
    let (dx, dz) = (enemy.0 - home.0, enemy.1 - home.1);
    let len = dx.hypot(dz).max(1.0);
    let perp = (-dz / len, dx / len);
    let lat = ((center.0 - home.0) * perp.0 + (center.1 - home.1) * perp.1) * sign;
    let prog = axis_progress(center, home, enemy);
    let pt = |p: f32, lf: f32| {
        clamp_map(obs, home.0 + dx * p + perp.0 * (len * lf), home.1 + dz * p + perp.1 * (len * lf), 10.0)
    };

    // Always swing wide onto the outer wing first so Gunships never fly over enemy central AA!
    if prog < 0.50 && lat < len * 0.28 {
        return pt(0.42, sign * 0.40);
    }

    let mut spots: Vec<Pt> = obs.oil_derricks.iter()
        .filter(|d| {
            let p = axis_progress((d.x, d.z), home, enemy);
            p >= 0.44 && (pack_n >= 2 || p <= 0.78)
        })
        .map(|d| (d.x, d.z))
        .collect();
    spots.sort_by(|a, b| {
        let la = ((a.0 - home.0) * perp.0 + (a.1 - home.1) * perp.1) * sign;
        let lb = ((b.0 - home.0) * perp.0 + (b.1 - home.1) * perp.1) * sign;
        lb.total_cmp(&la)
    });
    spots.push(pt(0.66, sign * 0.40));
    spots.push(pt(0.82, sign * 0.36));
    if pack_n >= 3 {
        // Deep perimeter strike behind enemy base!
        spots.push(pt(0.92, sign * 0.24));
        spots.push(pt(0.76, -sign * 0.38));
    } else {
        let cover_flank = pt(0.60, sign * 0.30);
        spots.push(find_stealth_cover(obs, cover_flank.0, cover_flank.1, 14));
        if let Some(u) = next_unexplored_in_sector(obs, center, home, enemy, if sign > 0.0 { 1 } else { 2 }) {
            spots.push(u);
        }
    }
    spots.retain(|&p| aa_threat(obs, mem, p, 34.0) <= tolerance);
    if spots.is_empty() {
        return pt(0.50, -sign * 0.38);
    }
    spots[(obs.tick / 180) as usize % spots.len()]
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
