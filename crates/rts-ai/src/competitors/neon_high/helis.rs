//! Reactive Air-Superiority & Anti-Spy Helicopter wing:
//! 1. Intercepts enemy Helicopters with focused air-prox-fuze rocket volleys.
//! 2. Sweeps Forest (8t) & Crops (18t) around our Tank line to kill enemy stealth spotters.
//! 3. Uses Chin Gun (24t) vs fortified Bazookas & flanks enemy Tanks/Engineers while dodging AA walls.
//! 4. Docks at Helipad (`RepairAtBuilding`) on low ammo or `< 52%` HP for 2.5s reload + 50 HP/s heal.

use std::collections::BTreeMap;

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::geom::{clamp_map, dist_sq, lerp_pt, step_toward, tank_centroid, Pt};
use super::macro_plan::CmdList;
use super::state::{Memory, StrategyMode};

/// Controls all undocked Helicopters: reload/repair, AA intercept, spy-sweep, and flank strikes.
pub fn micro_helis(obs: &BotObservation<'_>, mem: &mut Memory, cmds: &mut CmdList) {
    let helis: Vec<&ObservedUnit> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked()).collect();
    if helis.is_empty() { return; }
    let (tick, pid, home, enemy) = (obs.tick, obs.player_id, mem.home_pt(obs), mem.enemy_base_guess);
    let pads: Vec<_> = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad && b.is_complete()).collect();
    let my_tanks: Vec<_> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    let anchor = tank_centroid(&my_tanks).unwrap_or_else(|| lerp_pt(home, enemy, mem.hold_frac));
    let front_target = mem.pincer_target.unwrap_or(enemy);
    let (dx, dz) = (front_target.0 - anchor.0, front_target.1 - anchor.1);
    let dlen = dx.hypot(dz).max(1.0);
    let (fwd, right) = ((dx / dlen, dz / dlen), (-dz / dlen, dx / dlen));

    let mut focus_groups: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (active_idx, h) in helis.iter().enumerate() {
        if h.is_low_ammo() || h.hp < h.max_hp * 0.52 {
            if let Some(pad) = pads.iter().min_by(|a, b| dist_sq(a.x, a.z, h.x, h.z).total_cmp(&dist_sq(b.x, b.z, h.x, h.z))) {
                if (!h.is_moving() || h.is_shooting()) && mem.can_order(h.id, tick, 70) {
                    mem.mark_ordered(&[h.id], tick);
                    cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::RepairAtBuilding {
                        player_id: pid, unit_ids: vec![h.id], building_id: pad.id, shift_queue: false,
                    }));
                }
                continue;
            }
        }
        let enemy_helis_near = obs.enemy_units.iter()
            .filter(|e| e.kind == UnitKind::Helicopter && dist_sq(e.x, e.z, h.x, h.z) <= 44.0 * 44.0).count();
        let our_aa_near = obs.my_units.iter().chain(obs.ally_units.iter())
            .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked() && !u.is_hold_fire() && dist_sq(u.x, u.z, h.x, h.z) <= 30.0 * 30.0).count();
        if ((count_enemy_inf(obs, h.x, h.z, 33.0) >= 3 && h.hp < h.max_hp * 0.80)
            || (enemy_helis_near > helis.len() && our_aa_near < 3))
            && mem.can_order(h.id, tick, 24)
        {
            let safe = step_toward((h.x, h.z), home, 26.0);
            mem.mark_ordered(&[h.id], tick);
            cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::Move {
                player_id: pid, unit_ids: vec![h.id], x: safe.0, z: safe.1, shift_queue: false,
            }));
            continue;
        }
        if let Some(tgt_id) = pick_heli_target(obs, mem, h, helis.len(), anchor, home) {
            if mem.can_order(h.id, tick, 22) { focus_groups.entry(tgt_id).or_default().push(h.id); }
            continue;
        }
        let outnumbered_air = mem.enemy_air_peak >= 2 && helis.len() < mem.enemy_air_peak.min(3);
        let lat = if outnumbered_air { 0.0 } else { match ((tick / 140) as usize + active_idx) % 4 { 0 => 0.0, 1 => 24.0, 2 => -24.0, _ => 14.0 } };
        let lead = if outnumbered_air || mem.mode == StrategyMode::Regroup { 0.0 } else if ((tick / 140) as usize + active_idx) % 4 == 3 { 24.0 } else { 15.0 };
        let raw_patrol = clamp_map(obs, anchor.0 + fwd.0 * lead + right.0 * lat, anchor.1 + fwd.1 * lead + right.1 * lat, 12.0);
        let patrol = super::geom::find_stealth_cover(obs, raw_patrol.0, raw_patrol.1, 12);
        if dist_sq(h.x, h.z, patrol.0, patrol.1) > 14.0 * 14.0 && !h.is_moving() && mem.can_order(h.id, tick, 48) {
            mem.mark_ordered(&[h.id], tick);
            cmds.push((CommandPriority::ArmyMovement, PlayerCommand::Move {
                player_id: pid, unit_ids: vec![h.id], x: patrol.0, z: patrol.1, shift_queue: false,
            }));
        }
    }
    for (target_id, unit_ids) in focus_groups {
        mem.mark_ordered(&unit_ids, tick);
        cmds.push((CommandPriority::TacticalMicro, PlayerCommand::AttackEntity {
            player_id: pid, unit_ids, target_id, shift_queue: false,
        }));
    }
}

/// Counts visible enemy Infantry within `r` tiles of `(x, z)` (31t Bazooka threat).
fn count_enemy_inf(obs: &BotObservation<'_>, x: f32, z: f32, r: f32) -> usize {
    let r2 = r * r;
    obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, x, z) <= r2).count()
}

/// Scores visible enemies for a Helicopter: prioritizes enemy Helis, spies/Bazookas, and safe flanks.
fn pick_heli_target(obs: &BotObservation<'_>, mem: &Memory, h: &ObservedUnit, pack_n: usize, anchor: Pt, home: Pt) -> Option<u32> {
    let mut best: Option<(f32, u32)> = None;
    let healthy = h.hp >= h.max_hp * 0.72;
    let outnumbered_air = mem.enemy_air_peak >= 2 && pack_n < mem.enemy_air_peak.min(3);
    for eu in &obs.enemy_units {
        let d_h = dist_sq(h.x, h.z, eu.x, eu.z).sqrt();
        let d_anc = dist_sq(anchor.0, anchor.1, eu.x, eu.z).sqrt();
        let d_home = dist_sq(home.0, home.1, eu.x, eu.z).sqrt();
        if outnumbered_air && d_anc > 32.0 && d_home > 36.0 {
            continue;
        }
        if d_h > 95.0 && d_anc > 65.0 && d_home > 65.0 {
            continue;
        }
        let aa_risk = count_enemy_inf(obs, eu.x, eu.z, 31.0);
        let hp_bonus = (1.0 - (eu.hp / eu.max_hp.max(1.0)).clamp(0.05, 1.0)) * 55.0;
        let score = match eu.kind {
            UnitKind::Helicopter => {
                let e_fleet = obs.enemy_units.iter()
                    .filter(|o| o.kind == UnitKind::Helicopter && dist_sq(o.x, o.z, eu.x, eu.z) <= 44.0 * 44.0).count();
                let our_aa = obs.my_units.iter().chain(obs.ally_units.iter())
                    .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked() && !u.is_hold_fire() && dist_sq(u.x, u.z, eu.x, eu.z) <= 30.0 * 30.0).count();
                if (e_fleet > pack_n && our_aa < 3) || (aa_risk >= 4 && !healthy) { continue; }
                220.0 + hp_bonus - d_h * 0.7 - (aa_risk as f32) * 14.0
            }
            UnitKind::Infantry => {
                if aa_risk >= 4 && !healthy { continue; }
                if d_anc > 52.0 && d_home > 55.0 && aa_risk >= 3 { continue; }
                135.0 + hp_bonus + if d_anc <= 36.0 { 35.0 } else { 0.0 } - d_h * 0.8 - (aa_risk as f32) * 18.0
            }
            UnitKind::Engineer => {
                if aa_risk >= 3 { continue; }
                115.0 + hp_bonus - d_h * 0.9
            }
            UnitKind::Tank => {
                if aa_risk >= 3 && (!healthy || mem.mode != StrategyMode::PincerAssault) { continue; }
                125.0 + hp_bonus - d_h * 0.8 - (aa_risk as f32) * 26.0
            }
        };
        if best.is_none_or(|b| score > b.0) {
            best = Some((score, eu.id));
        }
    }
    best.map(|b| b.1)
}
