//! Helicopter micro: Helipad reload/dock repair, anti-AA evasion, air intercept, standoff strikes & recon.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};
use rts_sim::vars::defaults;

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};
use super::geo::{pick_exploration_target, unit_group_centroid};
use super::helpers::{
    civ_rad, clamp_pos, dist, dist_sq, hp_frac, in_r, in_r_le, min_score, push_attack, push_dock,
    push_formation, push_move, step_along, team_bldgs, CmdVec,
};
use super::state::TacticalMemory;

pub fn micro_helicopters(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out_cmds: &mut CmdVec) {
    let helis: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Helicopter).collect();
    if helis.is_empty() { return; }

    let pads: Vec<&ObservedBuilding> = team_bldgs(obs).filter(|b| b.kind == BuildingKind::Helipad && b.is_complete()).collect();
    let ((hx, hz), max_rockets) = (mem.home(obs), defaults().helicopter.max_rockets);
    let mut reserved_pads: BTreeSet<u32> = BTreeSet::new();
    let (mut strike_ids, mut strike_tgt): (Vec<u32>, Option<(f32, f32)>) = (Vec::new(), None);
    let mut intercept_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

    for heli in &helis {
        if heli.is_docked() { continue; }
        let since = mem.ticks_since_order(obs.tick, heli.id);

        // 1. Helipad Reload & Dock Repair
        let near_kill = obs.enemy_units.iter().any(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter) && e.hp <= 170.0 && in_r(heli.x, heli.z, e.x, e.z, 23.0));
        let needs_reload = heli.rocket_count == 0 || heli.is_low_ammo() || (heli.rocket_count <= 1 && !near_kill)
            || (heli.rocket_count < max_rockets && heli.hp < heli.max_hp * 0.52) || heli.hp < heli.max_hp * 0.45;
        if needs_reload || mem.reloading_helis.contains(&heli.id) || mem.docking_units.contains(&heli.id) {
            if heli.rocket_count >= max_rockets && heli.hp >= heli.max_hp * 0.92 {
                mem.reloading_helis.remove(&heli.id);
                mem.docking_units.remove(&heli.id);
            } else if !pads.is_empty() {
                let ordered = mem.reloading_helis.contains(&heli.id) || mem.docking_units.contains(&heli.id);
                let at_pad = pads.iter().any(|p| in_r_le(heli.x, heli.z, p.x, p.z, 4.5));
                if !ordered || (!at_pad && !heli.is_busy && since >= 140) {
                    let pad = min_score(pads.iter().copied(), |p| {
                        (if p.is_reloading_heli() || p.is_repairing_unit() || reserved_pads.contains(&p.id) { 1200.0 } else { 0.0 }) + dist_sq(heli.x, heli.z, p.x, p.z)
                    }).unwrap();
                    reserved_pads.insert(pad.id);
                    if heli.hp < heli.max_hp * 0.80 {
                        push_dock(out_cmds, CommandPriority::CriticalSurvival, obs.player_id, vec![heli.id], pad.id);
                    } else {
                        out_cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::HelipadReload {
                            player_id: obs.player_id, heli_ids: vec![heli.id], helipad_id: pad.id, shift_queue: false,
                        }));
                    }
                }
                continue;
            }
        }

        // 2. Emergency Anti-AA Evasion
        let (mut aa_x, mut aa_z, mut aa_cnt) = (0.0_f32, 0.0_f32, 0usize);
        for e in &obs.enemy_units {
            if is_heli_aa_threat(e) && in_r(heli.x, heli.z, e.x, e.z, 28.8) { aa_x += e.x; aa_z += e.z; aa_cnt += 1; }
        }
        for c in &obs.civilian_buildings {
            if c.team != obs.team_id && mem.contested_civ_buildings.contains_key(&c.id) && in_r(heli.x, heli.z, c.x, c.z, 28.8 + civ_rad(c)) {
                aa_x += c.x; aa_z += c.z; aa_cnt += 1;
            }
        }
        if aa_cnt > 0 {
            if since >= 10 {
                let (ax, az) = (aa_x / aa_cnt as f32, aa_z / aa_cnt as f32);
                let (ex, ez) = step_along(obs, ax, az, heli.x - ax, heli.z - az, 0.5, 32.5, 5.0);
                push_move(out_cmds, CommandPriority::CriticalSurvival, obs.player_id, vec![heli.id], ex, ez);
            }
            continue;
        }
        if (heli.is_busy && since < 28) || since < 16 { continue; }

        // 3. Air-to-Air Interception
        if heli.rocket_count > 0 {
            if let Some(eh) = min_score(obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter), |e| dist(heli.x, heli.z, e.x, e.z) + e.hp * 0.15) {
                if obs.enemy_units.iter().any(|e| is_heli_aa_threat(e) && in_r(e.x, e.z, eh.x, eh.z, 28.5)) {
                    let (sx, sz) = safe_heli_standoff(obs, eh.x, eh.z, hx, hz, 32.0);
                    push_move(out_cmds, CommandPriority::TacticalMicro, obs.player_id, vec![heli.id], sx, sz);
                } else {
                    intercept_batches.entry(eh.id).or_default().push(heli.id);
                }
                continue;
            }
        }

        // 4. Standoff Rocket Strike / 39t Tank Spotter
        let ground_tgt = min_score(
            obs.enemy_units.iter().filter(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Engineer) || (e.kind == UnitKind::Infantry && e.is_moving()) || in_r(e.x, e.z, hx, hz, 52.0)),
            |e| dist(heli.x, heli.z, e.x, e.z) * match e.kind { UnitKind::Tank => 0.42, UnitKind::Engineer => 0.58, UnitKind::Infantry => 1.35, UnitKind::Helicopter => 99.0 } + hp_frac(e.hp, e.max_hp) * 12.0,
        ).map(|e| (e.x, e.z))
            .or_else(|| min_score(obs.enemy_buildings.iter().filter(|b| b.kind.is_production()), |b| dist(heli.x, heli.z, b.x, b.z) + hp_frac(b.hp, b.max_hp) * 24.0).map(|b| (b.x, b.z)))
            .or_else(|| (heli.rocket_count >= 3).then(|| min_score(
                obs.civilian_buildings.iter().filter(|c| c.team != obs.team_id && mem.contested_civ_buildings.contains_key(&c.id) && in_r(heli.x, heli.z, c.x, c.z, 90.0)),
                |c| dist_sq(heli.x, heli.z, c.x, c.z),
            ).map(|c| (c.x, c.z)))?);

        if let Some((tx, tz)) = ground_tgt {
            let aa_guard = obs.enemy_units.iter().any(|e| is_heli_aa_threat(e) && in_r(e.x, e.z, tx, tz, 20.0));
            let standoff: f32 = if aa_guard { 32.5 } else if heli.rocket_count > 0 { 19.2 } else { 15.5 };
            let d2 = dist_sq(heli.x, heli.z, tx, tz);
            if !heli.is_moving() && d2 >= (standoff - 2.2).powi(2) && d2 <= (standoff + 2.2).powi(2) { continue; }
            let (sx, sz) = safe_heli_standoff(obs, tx, tz, hx, hz, standoff);
            if !mem.moved_near_recently(heli.id, sx, sz, 3.0) || !heli.is_busy {
                strike_ids.push(heli.id);
                if strike_tgt.is_none() { strike_tgt = Some((sx, sz)); }
            }
            continue;
        }

        // 5. Fast Air Recon Sweep
        let (sx, sz) = pick_exploration_target(obs, hx, hz, &mem.remembered_enemy_buildings, mem.scout_phase.wrapping_add(heli.id), true);
        if !mem.moved_near_recently(heli.id, sx, sz, 6.0) || !heli.is_busy {
            push_move(out_cmds, CommandPriority::ArmyMovement, obs.player_id, vec![heli.id], sx, sz);
        }
    }

    for (tid, hids) in intercept_batches { push_attack(out_cmds, CommandPriority::TacticalMicro, obs.player_id, hids, tid); }
    if !strike_ids.is_empty() {
        if let Some((sx, sz)) = strike_tgt {
            if strike_ids.len() >= 2 {
                let (cx, cz) = unit_group_centroid(&helis, &strike_ids, hx, hz);
                push_formation(out_cmds, CommandPriority::TacticalMicro, obs.player_id, strike_ids, sx, sz, (sz - cz).atan2(sx - cx), 4.3);
            } else {
                push_move(out_cmds, CommandPriority::TacticalMicro, obs.player_id, strike_ids, sx, sz);
            }
        }
    }
}

#[inline]
fn is_heli_aa_threat(e: &ObservedUnit) -> bool {
    e.kind == UnitKind::Infantry && (e.is_fortified() || e.is_garrisoned() || !e.is_moving())
}

fn safe_heli_standoff(obs: &BotObservation<'_>, tx: f32, tz: f32, hx: f32, hz: f32, standoff: f32) -> (f32, f32) {
    let base_ang = (hz - tz).atan2(hx - tx);
    let mut best_pos = clamp_pos(obs, tx + base_ang.cos() * standoff, tz + base_ang.sin() * standoff, 5.0);
    let mut best_sc = f32::NEG_INFINITY;
    for step in 0..8 {
        let ang = base_ang + (step as f32) * (std::f32::consts::TAU / 8.0);
        let (cx, cz) = clamp_pos(obs, tx + ang.cos() * standoff, tz + ang.sin() * standoff, 5.0);
        if dist(cx, cz, tx, tz) < standoff * 0.85 { continue; }
        let min_aa = obs.enemy_units.iter().filter(|e| is_heli_aa_threat(e)).map(|e| dist(cx, cz, e.x, e.z)).min_by(f32::total_cmp).unwrap_or(45.0).min(36.0);
        let sc = min_aa + if min_aa < 29.0 { -25.0 } else { 0.0 } + (ang - base_ang).cos() * 2.5;
        if sc > best_sc { best_sc = sc; best_pos = (cx, cz); }
    }
    best_pos
}
