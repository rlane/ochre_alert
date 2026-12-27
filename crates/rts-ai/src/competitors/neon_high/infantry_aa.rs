//! Dedicated Anti-Air Bazooka volley control and pre-Factory opening rush defense.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::geom::{dist_sq, step_toward};
use super::macro_plan::CmdList;
use super::state::Memory;

/// Returns `(threat_pt, full_recall)` whenever our base or pre-Factory Engineers face enemy combat
/// raiders before our first Tank spawns. Lone harassers trigger local defense; real rushes pull all.
pub fn opening_base_threat(obs: &BotObservation<'_>, mem: &Memory) -> Option<((f32, f32), bool)> {
    let bldg_hurt = obs.my_buildings.iter().any(|b| b.kind.is_production() && b.hp < b.max_hp * 0.94);
    if let Some((tx, tz)) = mem.base_threat {
        let raiders = obs.enemy_units.iter()
            .filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, tx, tz) <= 48.0 * 48.0)
            .count();
        if raiders > 0 || bldg_hurt {
            return Some(((tx, tz), bldg_hurt || raiders >= 2 || obs.tick >= 2400));
        }
    }
    // Also protect any pre-Factory Engineer being chased near our base/Factory site!
    let home = mem.home_pt(obs);
    for eng in obs.my_units.iter().filter(|u| u.kind == UnitKind::Engineer && !u.is_docked()) {
        if dist_sq(eng.x, eng.z, home.0, home.1) > 55.0 * 55.0 { continue; }
        if let Some(raider) = obs.enemy_units.iter()
            .filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, eng.x, eng.z) <= 26.0 * 26.0)
            .min_by(|a, b| dist_sq(a.x, a.z, eng.x, eng.z).total_cmp(&dist_sq(b.x, b.z, eng.x, eng.z)))
        {
            return Some(((raider.x, raider.z), obs.tick >= 2400));
        }
    }
    None
}

/// Defends our Barracks & Engineers against an early Infantry rush before our first Tank spawns.
/// Returns the set of Infantry IDs actively committed to defense so recon does not override them.
pub fn micro_opening_base_defense(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    all_inf: &[&ObservedUnit],
    threat: (f32, f32),
    full_recall: bool,
    cmds: &mut CmdList,
) -> BTreeSet<u32> {
    let (tick, pid, home) = (obs.tick, obs.player_id, mem.home_pt(obs));
    let mut defenders: Vec<&ObservedUnit> = all_inf.to_vec();
    if !full_recall && defenders.len() > 2 {
        defenders.sort_by(|a, b| dist_sq(a.x, a.z, threat.0, threat.1).total_cmp(&dist_sq(b.x, b.z, threat.0, threat.1)));
        defenders.truncate(2);
    }
    let busy: BTreeSet<u32> = defenders.iter().map(|u| u.id).collect();
    let disable_hf: Vec<u32> = defenders
        .iter()
        .filter(|u| u.is_hold_fire() && mem.can_order(u.id, tick, 20))
        .map(|u| u.id)
        .collect();
    if !disable_hf.is_empty() {
        for &id in &disable_hf { mem.last_hf_tick.insert(id, tick); }
        mem.mark_ordered(&disable_hf, tick);
        cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::HoldFire { player_id: pid, unit_ids: disable_hf, enable: Some(false) }));
    }
    let target = obs.enemy_units.iter()
        .filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, threat.0, threat.1) <= 50.0 * 50.0)
        .min_by(|a, b| a.hp.total_cmp(&b.hp));
    let (mut movers, mut shooters, mut fort) = (Vec::new(), Vec::new(), Vec::new());
    for inf in &defenders {
        if inf.is_garrisoned() { continue; }
        if let Some(tgt) = target {
            let eng_r = if tgt.kind.is_air() { 30.5 } else { 15.5 };
            if dist_sq(inf.x, inf.z, tgt.x, tgt.z) <= eng_r * eng_r {
                if tgt.kind.is_air() && !inf.is_fortified() && !inf.is_fortifying() && mem.can_order(inf.id, tick, 24) {
                    fort.push(inf.id);
                } else if mem.can_order(inf.id, tick, 24) {
                    shooters.push(inf.id);
                }
            } else if mem.can_order(inf.id, tick, 28) {
                movers.push(inf.id);
            }
        } else if dist_sq(inf.x, inf.z, home.0, home.1) > 22.0 * 22.0 && mem.can_order(inf.id, tick, 32) {
            movers.push(inf.id);
        }
    }
    if !fort.is_empty() {
        mem.mark_ordered(&fort, tick);
        cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::Fortify { player_id: pid, unit_ids: fort, enable: Some(true), shift_queue: false }));
    }
    if let (Some(tgt), false) = (target, shooters.is_empty()) {
        mem.mark_ordered(&shooters, tick);
        cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::AttackEntity { player_id: pid, unit_ids: shooters, target_id: tgt.id, shift_queue: false }));
    }
    if !movers.is_empty() {
        let dest = target.map_or(home, |t| step_toward((t.x, t.z), home, 10.0));
        mem.mark_ordered(&movers, tick);
        cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::AttackMove { player_id: pid, unit_ids: movers, x: dest.0, z: dest.1, shift_queue: false }));
    }
    busy
}

/// Fortifies & focus-fires combat Bazookas onto visible enemy Helicopters (31t range, 68 dmg).
pub fn micro_aa_bazookas(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    combat_inf: &[&ObservedUnit],
    combat_gar: &[&ObservedUnit],
    tank_anchor: (f32, f32),
    fortify_batch: &mut Vec<u32>,
    cmds: &mut CmdList,
) -> BTreeSet<u32> {
    let mut busy = BTreeSet::new();
    let helis: Vec<&ObservedUnit> = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter).collect();
    if helis.is_empty() {
        return busy;
    }
    let (tick, pid) = (obs.tick, obs.player_id);
    let mut focus_groups: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut intercept_ids: Vec<u32> = Vec::new();
    let mut intercept_pt: Option<(f32, f32)> = None;

    for inf in combat_inf.iter().chain(combat_gar.iter()) {
        let range = if inf.is_garrisoned() { 33.5 } else { 31.0 };
        if let Some(h) = helis.iter().copied().filter(|h| dist_sq(inf.x, inf.z, h.x, h.z) <= range * range).min_by(|a, b| a.hp.total_cmp(&b.hp)) {
            busy.insert(inf.id);
            if !inf.is_garrisoned() && !inf.is_fortified() && !inf.is_fortifying() {
                if mem.can_order(inf.id, tick, 24) { fortify_batch.push(inf.id); }
            } else if (!inf.is_moving() || inf.is_garrisoned()) && mem.can_order(inf.id, tick, 20) {
                focus_groups.entry(h.id).or_default().push(inf.id);
            }
        } else if !inf.is_garrisoned() {
            if let Some(near_h) = helis.iter().copied().filter(|h| dist_sq(inf.x, inf.z, h.x, h.z) <= 58.0 * 58.0)
                .min_by(|a, b| dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z)))
            {
                busy.insert(inf.id);
                if !inf.is_moving() && mem.can_order(inf.id, tick, 32) {
                    intercept_ids.push(inf.id);
                    intercept_pt = Some(step_toward((near_h.x, near_h.z), tank_anchor, 22.0));
                }
            }
        }
    }
    for (target_id, unit_ids) in focus_groups {
        mem.mark_ordered(&unit_ids, tick);
        cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::AttackEntity { player_id: pid, unit_ids, target_id, shift_queue: false }));
    }
    if let (Some(pt), false) = (intercept_pt, intercept_ids.is_empty()) {
        let safe = obs.find_nearest_fair_passable(UnitKind::Infantry, pt.0, pt.1, 5);
        mem.mark_ordered(&intercept_ids, tick);
        cmds.push((CommandPriority::ArmyMovement, PlayerCommand::Move { player_id: pid, unit_ids: intercept_ids, x: safe.0, z: safe.1, shift_queue: false }));
    }
    busy
}

/// Keeps up to 2 fortified AA Bazookas guarding our Factory/base whenever enemy air is active.
pub fn assign_base_aa_guards(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    combat_inf: &[&ObservedUnit],
    front_target: (f32, f32),
    fortify_batch: &mut Vec<u32>,
    cmds: &mut CmdList,
) -> BTreeSet<u32> {
    let mut base_aa = BTreeSet::new();
    let tick = obs.tick;
    if !mem.enemy_air_active(tick) || combat_inf.len() < 4 {
        return base_aa;
    }
    let (pid, home) = (obs.player_id, mem.home_pt(obs));
    let fac_pt = obs.my_buildings.iter().find(|b| b.kind == BuildingKind::Factory).map_or(home, |b| (b.x, b.z));
    let mut near_home: Vec<&ObservedUnit> = combat_inf.to_vec();
    near_home.sort_by(|a, b| dist_sq(a.x, a.z, fac_pt.0, fac_pt.1).total_cmp(&dist_sq(b.x, b.z, fac_pt.0, fac_pt.1)));
    let mut move_home = Vec::new();
    for inf in near_home.into_iter().take(2) {
        base_aa.insert(inf.id);
        if dist_sq(inf.x, inf.z, fac_pt.0, fac_pt.1) <= 18.0 * 18.0 {
            if !inf.is_fortified() && !inf.is_fortifying() && !inf.is_moving() && mem.can_order(inf.id, tick, 35) {
                fortify_batch.push(inf.id);
            }
        } else if !inf.is_moving() && mem.can_order(inf.id, tick, 50) {
            move_home.push(inf.id);
        }
    }
    if !move_home.is_empty() {
        let guard = step_toward(fac_pt, front_target, 9.0);
        let safe = obs.find_nearest_fair_passable(UnitKind::Infantry, guard.0, guard.1, 5);
        mem.mark_ordered(&move_home, tick);
        cmds.push((CommandPriority::ArmyMovement, PlayerCommand::Move {
            player_id: pid, unit_ids: move_home, x: safe.0, z: safe.1, shift_queue: false,
        }));
    }
    base_aa
}
