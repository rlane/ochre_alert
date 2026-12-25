//! Helicopter micro: Helipad dock/reload, 16-angle AA-safe standoff hover, and AWACS spotting.

use rts_sim::types::{BuildingKind, UnitKind};
use rts_sim::vars::defaults;
use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::memory::TacticalMemory;
use super::orders::{PrioritizedCmd, ORDER_DOCK, ORDER_RELOAD};
use super::recon::{civ_extra_r, clamp_map, dist_sq, pick_exploration_target, step_clamped, vanguard_tank_centroid};

/// Sends low-ammo or damaged Helicopters to reload or dock at the best friendly Helipad.
fn try_reload_or_dock_heli(obs: &BotObservation<'_>, mem: &mut TacticalMemory, heli: &ObservedUnit, friendly_pads: &[&ObservedBuilding], close_aa_cnt: usize, out_cmds: &mut Vec<PrioritizedCmd>) -> bool {
    if friendly_pads.is_empty() { return false; }
    let max_r = defaults().helicopter.max_rockets;
    let low_hp = heli.rocket_count < max_r && (heli.hp < heli.max_hp * 0.54 || (heli.hp < heli.max_hp * 0.78 && (heli.rocket_count <= 3 || close_aa_cnt >= 2)));
    let topoff = obs.enemy_units.is_empty() && heli.rocket_count <= 5 && friendly_pads.iter().any(|p| dist_sq(heli.x, heli.z, p.x, p.z) < 70.0 * 70.0);
    if !(heli.rocket_count <= 1 || heli.is_low_ammo() || low_hp || topoff || mem.reloading_helis.contains(&heli.id)) { return false; }
    if heli.rocket_count >= max_r && heli.hp >= heli.max_hp * 0.95 { mem.reloading_helis.remove(&heli.id); return false; }
    let at_pad = friendly_pads.iter().any(|p| dist_sq(heli.x, heli.z, p.x, p.z) <= 4.6 * 4.6);
    let heading_pad = mem.reloading_helis.contains(&heli.id) && (at_pad || (heli.is_busy && mem.last_unit_order.get(&heli.id).is_some_and(|o| (o.kind_tag == ORDER_RELOAD || o.kind_tag == ORDER_DOCK) && obs.tick.saturating_sub(o.tick) < 160)));
    if !heading_pad {
        if heli.hp < heli.max_hp * 0.94 {
            if let Some(op) = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad && b.is_complete() && !b.is_repairing_unit()).min_by(|a, b| dist_sq(heli.x, heli.z, a.x, a.z).total_cmp(&dist_sq(heli.x, heli.z, b.x, b.z))) {
                out_cmds.push(PrioritizedCmd::reload_heli(obs.player_id, heli.id, op.id, op.x, op.z, true)); return true;
            }
        }
        let pad = friendly_pads.iter().copied().min_by(|a, b| ((if a.is_reloading_heli() || a.is_repairing_unit() { 950.0 } else { 0.0 }) + dist_sq(heli.x, heli.z, a.x, a.z)).total_cmp(&((if b.is_reloading_heli() || b.is_repairing_unit() { 950.0 } else { 0.0 }) + dist_sq(heli.x, heli.z, b.x, b.z)))).unwrap();
        out_cmds.push(PrioritizedCmd::reload_heli(obs.player_id, heli.id, pad.id, pad.x, pad.z, false));
    }
    true
}

/// Coordinates Helipad safety ejects, rocket reload/repair cycling, AA-safe standoff hovers, and AWACS spotting.
pub fn micro_helicopters(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out_cmds: &mut Vec<PrioritizedCmd>) {
    for pad in &obs.my_buildings {
        if pad.kind == BuildingKind::Helipad && pad.is_complete() && pad.is_repairing_unit() {
            let enemy_close = obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, pad.x, pad.z) < 24.0 * 24.0);
            if pad.hp < pad.max_hp * 0.42 || (pad.hp < pad.max_hp * 0.70 && enemy_close) { out_cmds.push(PrioritizedCmd::eject_docked(obs.player_id, pad.id)); }
        }
    }

    let helis: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked()).collect();
    if helis.is_empty() { return; }

    let friendly_pads: Vec<&ObservedBuilding> = obs.my_buildings.iter().chain(obs.ally_buildings.iter()).filter(|b| b.kind == BuildingKind::Helipad && b.is_complete()).collect();
    let ((home_x, home_z), mut claimed_hover_pts) = (mem.home(obs), Vec::new());
    let has_friendly_tanks = obs.my_units.iter().chain(obs.ally_units.iter()).any(|u| u.kind == UnitKind::Tank);

    for heli in &helis {
        let close_aa_cnt = obs.enemy_units.iter().filter(|e| {
            (e.kind == UnitKind::Infantry && (e.is_fortified() || (!e.is_moving() && !e.is_fortifying())) && dist_sq(e.x, e.z, heli.x, heli.z) < 29.2 * 29.2)
                || (e.kind == UnitKind::Helicopter && e.rocket_count > 0 && dist_sq(e.x, e.z, heli.x, heli.z) < 22.5 * 22.5)
        }).count() + mem.contested_civ_buildings.keys().filter(|&&cid| obs.civilian_buildings.iter().any(|c| c.id == cid && dist_sq(c.x, c.z, heli.x, heli.z) < (29.2 + civ_extra_r(c)).powi(2))).count();

        if try_reload_or_dock_heli(obs, mem, heli, &friendly_pads, close_aa_cnt, out_cmds) { continue; }

        let aa_danger = close_aa_cnt >= 1;
        let best_unit = obs.enemy_units.iter().filter(|e| {
            !(e.kind == UnitKind::Helicopter && heli.rocket_count == 0)
                && (matches!(e.kind, UnitKind::Helicopter | UnitKind::Tank | UnitKind::Engineer) || (e.kind == UnitKind::Infantry && (e.is_moving() || e.is_fortifying())) || dist_sq(e.x, e.z, home_x, home_z) < 52.0 * 52.0)
        }).min_by(|a, b| {
            let sc = |e: &ObservedUnit| {
                let aa_near = obs.enemy_units.iter().filter(|o| o.kind == UnitKind::Infantry && (o.is_fortified() || (!o.is_moving() && !o.is_fortifying())) && dist_sq(o.x, o.z, e.x, e.z) < 28.5 * 28.5).count() as f32;
                let mult = match e.kind { UnitKind::Helicopter => 0.42, UnitKind::Tank => 0.52, UnitKind::Engineer => 0.58, UnitKind::Infantry => 0.95 };
                dist_sq(heli.x, heli.z, e.x, e.z).sqrt() * mult + (e.hp / e.max_hp.max(1.0)) * 18.0 + aa_near * 22.0
            };
            sc(a).total_cmp(&sc(b))
        });

        if let Some(target) = best_unit {
            if target.kind == UnitKind::Helicopter && heli.rocket_count > 0 {
                if mem.needs_attack_order(heli, target.id, obs.tick, 22) { out_cmds.push(PrioritizedCmd::attack(CommandPriority::TacticalMicro, obs.player_id, vec![heli.id], target.id, target.x, target.z)); }
                continue;
            }
            let standoff = if target.kind == UnitKind::Infantry || heli.rocket_count == 0 { 15.6 } else { 19.2 };
            let (hx, hz) = pick_safe_heli_hover(obs, mem, heli, target.x, target.z, standoff, home_x, home_z, &claimed_hover_pts);
            let aa_hover = count_enemy_aa_at(obs, mem, hx, hz, 28.8);
            if aa_hover >= 2 || (aa_hover >= 1 && has_friendly_tanks) {
                let (ax, az) = pick_safe_heli_hover(obs, mem, heli, target.x, target.z, 33.5, home_x, home_z, &claimed_hover_pts);
                claimed_hover_pts.push((ax, az));
                mem.push_move(obs, out_cmds, if aa_danger { CommandPriority::CriticalSurvival } else { CommandPriority::TacticalMicro }, heli, ax, az, 16, 2.5);
            } else if aa_danger || aa_hover >= 1 {
                claimed_hover_pts.push((hx, hz));
                mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, heli, hx, hz, 16, 2.2);
            } else if mem.needs_attack_order(heli, target.id, obs.tick, 26) {
                out_cmds.push(PrioritizedCmd::attack(CommandPriority::TacticalMicro, obs.player_id, vec![heli.id], target.id, target.x, target.z));
            }
            continue;
        }

        if let Some(bldg) = obs.enemy_buildings.iter().filter(|b| b.kind.is_production()).min_by(|a, b| (dist_sq(heli.x, heli.z, a.x, a.z).sqrt() + (a.hp / a.max_hp.max(1.0)) * 28.0).total_cmp(&(dist_sq(heli.x, heli.z, b.x, b.z).sqrt() + (b.hp / b.max_hp.max(1.0)) * 28.0))) {
            let (hx, hz) = pick_safe_heli_hover(obs, mem, heli, bldg.x, bldg.z, if heli.rocket_count > 0 { 19.2 } else { 15.8 }, home_x, home_z, &claimed_hover_pts);
            let aa_hover = count_enemy_aa_at(obs, mem, hx, hz, 28.8);
            if aa_hover >= 1 && has_friendly_tanks {
                let (ax, az) = pick_safe_heli_hover(obs, mem, heli, bldg.x, bldg.z, 33.5, home_x, home_z, &claimed_hover_pts);
                claimed_hover_pts.push((ax, az));
                mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, heli, ax, az, 18, 2.5);
            } else if aa_danger || aa_hover >= 1 {
                claimed_hover_pts.push((hx, hz));
                mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, heli, hx, hz, 18, 2.4);
            } else if mem.needs_attack_order(heli, bldg.id, obs.tick, 32) {
                out_cmds.push(PrioritizedCmd::attack(CommandPriority::TacticalMicro, obs.player_id, vec![heli.id], bldg.id, bldg.x, bldg.z));
            }
            continue;
        }

        if aa_danger {
            let (sx, sz) = pick_safe_heli_hover(obs, mem, heli, home_x, home_z, 14.0, home_x, home_z, &claimed_hover_pts);
            mem.push_move(obs, out_cmds, CommandPriority::CriticalSurvival, heli, sx, sz, 12, 2.5);
            continue;
        }

        let attacking_tanks: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && mem.is_attacker(u.id))
            .chain(obs.ally_units.iter().copied().filter(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, home_x, home_z) > 60.0 * 60.0)).collect();
        let (sx, sz) = if !attacking_tanks.is_empty() {
            let ids: Vec<u32> = attacking_tanks.iter().map(|t| t.id).collect();
            let (ox, oz) = pick_exploration_target(obs, home_x, home_z, &mem.remembered_enemy_buildings, mem.scout_phase, true);
            let (tcx, tcz) = vanguard_tank_centroid(&attacking_tanks, &ids, ox, oz, home_x, home_z);
            step_clamped(obs, tcx, tcz, ox - tcx, oz - tcz, 1.0, 11.0, 8.0)
        } else if !mem.is_attacker(heli.id) { mem.staging_point(obs, 20.0) }
        else { pick_exploration_target(obs, home_x, home_z, &mem.remembered_enemy_buildings, mem.scout_phase.wrapping_add(heli.id), true) };
        mem.push_move(obs, out_cmds, CommandPriority::ArmyMovement, heli, sx, sz, 34, 4.0);
    }
}

/// Counts stationary/fortified enemy Infantry and suspected garrisoned bunkers threatening `(x, z)`.
fn count_enemy_aa_at(obs: &BotObservation<'_>, mem: &TacticalMemory, x: f32, z: f32, radius: f32) -> usize {
    obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && !e.is_garrisoned() && (e.is_fortified() || (!e.is_moving() && !e.is_fortifying())) && dist_sq(x, z, e.x, e.z) < radius * radius).count()
        + mem.contested_civ_buildings.keys().filter(|&&cid| obs.civilian_buildings.iter().any(|c| c.id == cid && dist_sq(x, z, c.x, c.z) < (radius + civ_extra_r(c)).powi(2))).count()
}

/// Scores a 16-angle ring around `(tx, tz)` to find the safest Helicopter hover point.
#[allow(clippy::too_many_arguments)]
fn pick_safe_heli_hover(obs: &BotObservation<'_>, mem: &TacticalMemory, heli: &ObservedUnit, tx: f32, tz: f32, standoff: f32, home_x: f32, home_z: f32, claimed: &[(f32, f32)]) -> (f32, f32) {
    let base_ang = (heli.z - tz).atan2(heli.x - tx);
    let (mut best_pt, mut best_score) = (clamp_map(obs, tx + base_ang.cos() * standoff, tz + base_ang.sin() * standoff, 6.0), f32::NEG_INFINITY);
    for s in 0..16 {
        let ang = base_ang + (s as f32) * (std::f32::consts::TAU / 16.0);
        let (cx, cz) = clamp_map(obs, tx + ang.cos() * standoff, tz + ang.sin() * standoff, 6.0);
        let mut score = -(dist_sq(cx, cz, tx, tz).sqrt() - standoff).abs() * 6.0 - dist_sq(cx, cz, heli.x, heli.z).sqrt() * 0.50 - dist_sq(cx, cz, home_x, home_z).sqrt() * 0.08;
        for e in &obs.enemy_units {
            if e.kind == UnitKind::Infantry && !e.is_garrisoned() {
                let de = dist_sq(cx, cz, e.x, e.z).sqrt();
                if e.is_fortified() && de < 30.2 { score -= (30.5 - de) * 46.0; }
                else if !e.is_moving() && !e.is_fortifying() && de < 29.5 { score -= (29.8 - de) * 32.0; }
                else if (e.is_moving() || e.is_fortifying()) && de < 13.5 { score -= (14.0 - de) * 8.0; }
            } else if e.kind == UnitKind::Helicopter && e.rocket_count > 0 {
                let de = dist_sq(cx, cz, e.x, e.z).sqrt();
                if de < 22.5 { score -= (23.0 - de) * 30.0; }
            }
        }
        for &cid in mem.contested_civ_buildings.keys() {
            if let Some(c) = obs.civilian_buildings.iter().find(|b| b.id == cid) {
                let (lim, de) = (30.2 + civ_extra_r(c), dist_sq(cx, cz, c.x, c.z).sqrt());
                if de < lim { score -= (lim + 0.3 - de) * 46.0; }
            }
        }
        for &(ox, oz) in claimed {
            let dc = dist_sq(cx, cz, ox, oz).sqrt();
            if dc < 4.5 { score -= (4.5 - dc) * 14.0; }
        }
        if score > best_score { (best_score, best_pt) = (score, (cx, cz)); }
    }
    best_pt
}
