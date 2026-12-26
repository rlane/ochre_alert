//! Tank micro: dock repair, smoke evasion, Bazooka kiting, directional pullback, focus-fire, siege, scrap denial.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{is_pos_in_smoke, BuildingKind, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};
use super::genes::Params;
use super::geo::{pick_ground_combat_target, siege_arc_point, unit_group_centroid};
use super::helpers::{
    civ_rad, clamp_pos, dist, dist_sq, hp_frac, in_r, in_r_le, min_score, push_attack,
    push_attack_move, push_dock, push_formation, push_move, step_along, team_bldgs, team_units,
    CmdVec,
};
use super::state::TacticalMemory;

/// Handle Tank survival: docking, smoke evasion, Bazooka kiting, and directional pullback; returns None if handled.
#[allow(clippy::too_many_arguments)]
fn micro_tank_survival(obs: &BotObservation<'_>, mem: &mut TacticalMemory, params: &Params, tank: &ObservedUnit, tanks: &[ObservedUnit], field_tanks: &[&ObservedUnit], friendly_facs: &[&ObservedBuilding], factory_load: &mut BTreeMap<u32, usize>, near_et: Option<&ObservedUnit>, is_atk: bool, since: u32, hx: f32, hz: f32, ox: f32, oz: f32, map_diag: f32, out_cmds: &mut CmdVec) -> Option<usize> {
    if mem.docking_units.contains(&tank.id) {
        if tank.hp >= tank.max_hp * 0.90 || friendly_facs.is_empty() {
            mem.docking_units.remove(&tank.id);
        } else {
            if !tank.is_busy && since >= 45 {
                if let Some(fac) = min_score(
                    friendly_facs.iter().copied().filter(|f| { let l = factory_load.get(&f.id).copied().unwrap_or(0); l == 0 || (l == 1 && !in_r_le(tank.x, tank.z, f.x, f.z, 20.0)) }),
                    |f| (factory_load.get(&f.id).copied().unwrap_or(0) as f32) * 35.0 + dist(tank.x, tank.z, f.x, f.z),
                ) {
                    *factory_load.entry(fac.id).or_insert(0) += 1;
                    push_dock(out_cmds, CommandPriority::CriticalSurvival, obs.player_id, vec![tank.id], fac.id);
                } else { mem.docking_units.remove(&tank.id); }
            }
            return None;
        }
    }

    if let Some(c) = obs.smoke_clouds.iter().find(|c| c.remaining_sec > 2.0 && in_r_le(tank.x, tank.z, c.x, c.z, c.radius)) {
        if since >= 16 {
            let (mut dx, mut dz) = (hx - c.x, hz - c.z);
            let d = (dx * dx + dz * dz).sqrt();
            if d < 0.5 { dx = 1.0; dz = 0.0; } else { dx /= d; dz /= d; }
            let (rx, rz) = clamp_pos(obs, c.x + dx * (c.radius + 4.5), c.z + dz * (c.radius + 4.5), 5.0);
            let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 8);
            let facing = near_et.map_or_else(|| (oz - kz).atan2(ox - kx), |et| (et.z - kz).atan2(et.x - kx));
            push_formation(out_cmds, CommandPriority::CriticalSurvival, obs.player_id, vec![tank.id], kx, kz, facing, 4.5);
        }
        return None;
    }

    let et_near = near_et.is_some();
    let near_free_fac = !et_near && friendly_facs.iter().any(|f| factory_load.get(&f.id).copied().unwrap_or(0) == 0 && in_r_le(tank.x, tank.z, f.x, f.z, 85.0));
    let dock_cap_ok = mem.docking_units.len() < 2 || field_tanks.len() >= 10;
    let dock_stg = !et_near && dock_cap_ok && ((!is_atk && tank.hp < tank.max_hp * params.combat_dock_hp.max(0.64)) || (is_atk && near_free_fac && tank.hp < tank.max_hp * 0.50));
    let safe_disengage = near_et.is_none_or(|et| {
        let d_et = dist(tank.x, tank.z, et.x, et.z);
        let closer = field_tanks.iter().copied().chain(obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()))
            .any(|o| o.id != tank.id && o.hp > tank.max_hp * 0.56 && dist_sq(o.x, o.z, et.x, et.z) + 4.0 < d_et * d_et);
        (closer && d_et >= 40.0) || d_et >= 48.0
    });
    // Hold the firing line during active attacks instead of abandoning won battles at 60% HP.
    let eff_dock_hp = if is_atk && et_near { (params.combat_dock_hp - 0.14).clamp(0.28, 0.44) } else { params.combat_dock_hp };
    let dock_cbt = dock_cap_ok && tank.hp < tank.max_hp * eff_dock_hp && safe_disengage;
    if (dock_stg || dock_cbt) && !friendly_facs.is_empty() {
        let max_r = (map_diag * if dock_stg { 0.80 } else { 0.65 }).clamp(120.0, 175.0);
        if let Some(fac) = min_score(
            friendly_facs.iter().copied().filter(|f| {
                let (d2, l) = (dist_sq(tank.x, tank.z, f.x, f.z), factory_load.get(&f.id).copied().unwrap_or(0));
                d2 <= max_r * max_r && (l == 0 || (dock_stg && l == 1 && d2 > 28.0 * 28.0))
            }),
            |f| (factory_load.get(&f.id).copied().unwrap_or(0) as f32) * 40.0 + dist(tank.x, tank.z, f.x, f.z),
        ) {
            *factory_load.entry(fac.id).or_insert(0) += 1;
            if since >= 14 {
                push_dock(out_cmds, if dock_cbt { CommandPriority::CriticalSurvival } else { CommandPriority::TacticalMicro }, obs.player_id, vec![tank.id], fac.id);
            }
            return None;
        }
    }

    let (mut tx, mut tz, mut baz_cnt) = (0.0_f32, 0.0_f32, 0usize);
    for e in &obs.enemy_units {
        if e.kind == UnitKind::Infantry && !e.is_garrisoned() {
            let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
            if (e.is_fortified() && d2 < 27.8 * 27.8) || d2 < 14.0 * 14.0 { tx += e.x; tz += e.z; baz_cnt += 1; }
        }
    }
    for c in &obs.civilian_buildings {
        if c.team != obs.team_id && mem.contested_civ_buildings.contains_key(&c.id) && in_r(tank.x, tank.z, c.x, c.z, 27.8 + civ_rad(c)) {
            tx += c.x; tz += c.z; baz_cnt += 2;
        }
    }
    let recent_en_near = et_near || mem.recent_enemy_combat.values().any(|&(rx, rz, seen)| obs.tick.saturating_sub(seen) <= 180 && in_r(tank.x, tank.z, rx, rz, 56.0));
    let should_kite_baz = baz_cnt >= 1 && (!is_atk || baz_cnt >= 2 || tank.hp < tank.max_hp * 0.65);
    if !recent_en_near && should_kite_baz {
        if since >= 28 {
            let (ex, ez) = (tx / baz_cnt as f32, tz / baz_cnt as f32);
            let (rx, rz) = step_along(obs, ex, ez, tank.x - ex, tank.z - ez, 0.5, 31.8, 5.0);
            let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 8);
            push_formation(out_cmds, CommandPriority::CriticalSurvival, obs.player_id, vec![tank.id], kx, kz, (ez - kz).atan2(ex - kx), 4.5);
        }
        return None;
    }

    let sticky_pb = mem.wounded_retreat_until.get(&tank.id).is_some_and(|&u| obs.tick < u);
    if tank.hp < tank.max_hp * params.wounded_pullback_hp && (et_near || sticky_pb) {
        if let Some(et) = near_et {
            let d_et = dist(tank.x, tank.z, et.x, et.z);
            let closer = tanks.iter().chain(obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()))
                .any(|o| o.id != tank.id && o.hp > tank.max_hp * 0.55 && dist_sq(o.x, o.z, et.x, et.z) + 4.0 < d_et * d_et);
            if (d_et >= 42.0 || (closer && d_et >= 34.0)) && d_et < 55.5 {
                mem.wounded_retreat_until.insert(tank.id, obs.tick + 70);
                if since >= 34 {
                    let (rx, rz) = clamp_pos(obs, et.x + ((tank.x - et.x) / d_et.max(0.5)) * (d_et + 18.0).clamp(48.0, 58.0), et.z + ((tank.z - et.z) / d_et.max(0.5)) * (d_et + 18.0).clamp(48.0, 58.0), 5.0);
                    let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 8);
                    push_formation(out_cmds, CommandPriority::CriticalSurvival, obs.player_id, vec![tank.id], kx, kz, (et.z - kz).atan2(et.x - kx), 4.5);
                }
                return None;
            }
        }
    }
    Some(baz_cnt)
}

/// Execute Tank crush, blast-zone clearing, and 54-tile focus-fire on units or buildings.
#[allow(clippy::too_many_arguments)]
fn micro_tank_offense(obs: &BotObservation<'_>, mem: &TacticalMemory, tank: &ObservedUnit, is_atk: bool, et_near: bool, baz_cnt: usize, since: u32, shared_focus_id: Option<u32>, hx: f32, hz: f32, eng_snipe_claimed: &mut BTreeSet<u32>, atk_batches: &mut BTreeMap<u32, Vec<u32>>, out_cmds: &mut CmdVec) -> bool {
    if tank.is_lof_blocked() && !tank.is_shooting() && et_near && since >= 44 {
        if let Some(et) = min_score(obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank), |e| dist_sq(tank.x, tank.z, e.x, e.z)) {
            let (dx, dz) = (et.x - tank.x, et.z - tank.z);
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let side = if tank.id % 2 == 0 { 1.0 } else { -1.0 };
            let (rx, rz) = clamp_pos(obs, tank.x - (dz / d) * side * 4.2, tank.z + (dx / d) * side * 4.2, 5.0);
            let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 6);
            push_move(out_cmds, CommandPriority::TacticalMicro, obs.player_id, vec![tank.id], kx, kz);
            return true;
        }
    }
    if is_atk && tank.hp >= tank.max_hp * 0.72 && !et_near && baz_cnt == 0 {
        if let Some(v) = min_score(
            obs.enemy_units.iter().filter(|e| {
                matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer) && !e.is_fortified() && !e.is_fortifying() && !e.is_garrisoned()
                    && in_r(tank.x, tank.z, e.x, e.z, 9.5) && obs.terrain.is_terrain_passable(UnitKind::Tank, e.x, e.z)
                    && obs.enemy_units.iter().filter(|o| o.kind == UnitKind::Infantry && !o.is_garrisoned() && in_r(o.x, o.z, e.x, e.z, 28.0)).count() < 2
            }),
            |e| dist(tank.x, tank.z, e.x, e.z) * if e.kind == UnitKind::Engineer { 0.55 } else { 1.0 },
        ) {
            let (dx, dz) = (v.x - tank.x, v.z - tank.z);
            let d = (dx * dx + dz * dz).sqrt().max(0.5);
            if since >= if d < 8.0 { 8 } else { 14 } {
                let mut target = (v.x, v.z);
                for over in [2.2_f32, 1.3, 0.7] {
                    let (px, pz) = clamp_pos(obs, v.x + (dx / d) * over, v.z + (dz / d) * over, 4.0);
                    if obs.terrain.is_terrain_passable(UnitKind::Tank, px, pz) { target = (px, pz); break; }
                }
                push_move(out_cmds, CommandPriority::TacticalMicro, obs.player_id, vec![tank.id], target.0, target.1);
            }
            return true;
        }
    }

    if let Some(eb) = obs.enemy_buildings.iter().find(|b| {
        b.kind.is_production() && in_r(tank.x, tank.z, b.x, b.z, 6.0)
            && team_units(obs).any(|a| a.id != tank.id && matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter) && in_r(a.x, a.z, b.x, b.z, 52.0))
    }) {
        if since >= 20 {
            let (bx, bz) = siege_arc_point(obs, eb.x, eb.z, hx, hz, 34.0, false);
            push_move(out_cmds, CommandPriority::TacticalMicro, obs.player_id, vec![tank.id], bx, bz);
        }
        return true;
    }

    let cannon_r = if obs.terrain.sample_height(tank.x, tank.z) > 1.5 { 57.5 } else { 53.5 };
    if let Some(t) = min_score(
        obs.enemy_units.iter().filter(|e| {
            let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
            let max_r = if shared_focus_id == Some(e.id) { 62.0 } else { cannon_r };
            if d2 > max_r * max_r || (d2 > 7.0 * 7.0 && is_pos_in_smoke(&obs.smoke_clouds, e.x, e.z)) { return false; }
            match e.kind {
                UnitKind::Tank => true,
                UnitKind::Engineer => !eng_snipe_claimed.contains(&e.id) && (!et_near || (e.is_working() && d2 < 46.0 * 46.0)),
                UnitKind::Infantry => !et_near && !e.is_fortified() && !e.is_garrisoned() && !obs.enemy_buildings.iter().any(|b| b.kind.is_production() && in_r(tank.x, tank.z, b.x, b.z, 52.5)),
                UnitKind::Helicopter => false,
            }
        }),
        |e| {
            let d = dist(tank.x, tank.z, e.x, e.z);
            match e.kind {
                UnitKind::Tank => {
                    let flank_b = mem.enemy_tank_heading.get(&e.id).map_or(0.0, |&(_, _, h)| {
                        let to_me = (tank.z - e.z).atan2(tank.x - e.x);
                        let cos_a = (to_me - h).cos();
                        if cos_a < -0.55 { -20.0 } else if cos_a <= 0.65 { -9.0 } else { 0.0 }
                    });
                    hp_frac(e.hp, e.max_hp) * 45.0 + d * 0.30 + flank_b + if shared_focus_id == Some(e.id) { -70.0 } else { 0.0 }
                }
                UnitKind::Engineer => if et_near { d * 0.65 + 45.0 } else { d * 0.35 + 5.0 },
                UnitKind::Infantry => d * 0.50 + 60.0,
                UnitKind::Helicopter => 999.0,
            }
        },
    ) {
        if t.kind == UnitKind::Engineer { eng_snipe_claimed.insert(t.id); }
        let same = mem.last_attack_target.get(&tank.id) == Some(&t.id);
        if if same && (tank.is_busy || tank.is_shooting()) { since >= 52 } else { since >= 6 } {
            atk_batches.entry(t.id).or_default().push(tank.id);
        }
        return true;
    }

    if let Some(bldg) = min_score(
        obs.enemy_buildings.iter().filter(|b| {
            let d2 = dist_sq(tank.x, tank.z, b.x, b.z);
            b.kind.is_production() && d2 < 52.5 * 52.5 && !(d2 > 7.0 * 7.0 && is_pos_in_smoke(&obs.smoke_clouds, b.x, b.z)) && (b.hp < b.max_hp * 0.50 || !et_near)
        }),
        |x| dist(tank.x, tank.z, x.x, x.z) * 0.45 + hp_frac(x.hp, x.max_hp) * 36.0 + match x.kind { BuildingKind::Factory => -12.0, BuildingKind::Helipad => -8.0, _ => 0.0 },
    ) {
        let same = mem.last_attack_target.get(&tank.id) == Some(&bldg.id);
        if if same && (tank.is_busy || tank.is_shooting()) { since >= 75 } else { (!tank.is_busy && since >= 20) || since >= 36 } {
            atk_batches.entry(bldg.id).or_default().push(tank.id);
        }
        return true;
    }
    false
}

/// Handle stationary sweet-spot hold and bunker demolition.
#[allow(clippy::too_many_arguments)]
fn micro_tank_secondary(obs: &BotObservation<'_>, mem: &TacticalMemory, tank: &ObservedUnit, et_near: bool, baz_cnt: usize, since: u32, atk_batches: &mut BTreeMap<u32, Vec<u32>>) -> bool {
    if !tank.is_moving() && obs.enemy_units.iter().any(|e| !e.kind.is_air() && !(e.kind == UnitKind::Infantry && e.is_fortified()) && (28.5 * 28.5..=52.5 * 52.5).contains(&dist_sq(tank.x, tank.z, e.x, e.z))) {
        return true;
    }
    if !et_near && baz_cnt == 0 && !mem.contested_civ_buildings.is_empty() {
        if let Some(c) = min_score(
            obs.civilian_buildings.iter().filter(|c| c.team != obs.team_id && mem.contested_civ_buildings.contains_key(&c.id) && in_r(tank.x, tank.z, c.x, c.z, 52.5)),
            |c| dist(tank.x, tank.z, c.x, c.z) * 0.55 + hp_frac(c.hp, c.max_hp) * 45.0,
        ) {
            if (!tank.is_busy && since >= 28) || since >= 62 { atk_batches.entry(c.id).or_default().push(tank.id); }
            return true;
        }
    }
    false
}

/// Emit coordinated attack-wave movement (2v2 link-up, cohesion holds, lateral flanking wing, and concaves).
#[allow(clippy::too_many_arguments)]
fn flush_attack_tanks(obs: &BotObservation<'_>, mem: &TacticalMemory, params: &Params, tanks: &[ObservedUnit], attack_tanks: Vec<u32>, atk_tgt: (f32, f32), hx: f32, hz: f32, out_cmds: &mut CmdVec) {
    let (tx, tz) = atk_tgt;
    let (cx, cz) = unit_group_centroid(tanks, &attack_tanks, hx, hz);
    let (dx, dz) = (tx - cx, tz - cz);
    let d = (dx * dx + dz * dz).sqrt().max(1.0);
    let (fx, fz) = (dx / d, dz / d);
    let enemy_engaged = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, cx, cz, 62.0));
    let ally_tanks: Vec<&ObservedUnit> = if mem.is_2v2() {
        obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && u.hp >= u.max_hp * 0.50 && in_r(u.x, u.z, cx, cz, 125.0)).collect()
    } else { Vec::new() };
    let wait_ally = !enemy_engaged && ally_tanks.len() >= 4 && d > 48.0 && {
        let acx = ally_tanks.iter().map(|u| u.x).sum::<f32>() / ally_tanks.len() as f32;
        let acz = ally_tanks.iter().map(|u| u.z).sum::<f32>() / ally_tanks.len() as f32;
        ((cx - acx) * fx + (cz - acz) * fz) > 20.0 || !in_r(cx, cz, acx, acz, 38.0)
    };
    let atk_inf: Vec<&ObservedUnit> = obs.my_units.iter()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_garrisoned() && mem.is_attacker(u.id)).collect();
    let inf_proj_max = atk_inf.iter().map(|i| (i.x - cx) * fx + (i.z - cz) * fz).fold(f32::NEG_INFINITY, f32::max);
    let (mut hold_leads, mut advance_ids) = (Vec::new(), Vec::new());
    if wait_ally {
        hold_leads = attack_tanks;
    } else if !enemy_engaged && attack_tanks.len() >= 4 && d > 58.0 {
        for &id in &attack_tanks {
            if let Some(t) = tanks.iter().find(|u| u.id == id) {
                let proj = (t.x - cx) * fx + (t.z - cz) * fz;
                let outran_inf = !atk_inf.is_empty() && inf_proj_max.is_finite() && proj > inf_proj_max + 28.0 && proj > 10.0;
                if proj > 28.0 || outran_inf { hold_leads.push(id); } else { advance_ids.push(id); }
            }
        }
    } else {
        advance_ids = attack_tanks;
    }
    if !hold_leads.is_empty() {
        let (rx, rz) = clamp_pos(obs, cx + fx * 6.0, cz + fz * 6.0, 6.0);
        let (ax, az) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 8);
        push_formation(out_cmds, CommandPriority::ArmyMovement, obs.player_id, hold_leads, ax, az, dz.atan2(dx), 4.8);
    }
    if advance_ids.is_empty() { return; }
    let has_vis = obs.enemy_units.iter().any(|e| !e.kind.is_air() && in_r(e.x, e.z, tx, tz, 28.0))
        || obs.enemy_buildings.iter().any(|b| b.kind.is_production() && in_r(b.x, b.z, tx, tz, 18.0));
    if !has_vis {
        if d < 95.0 && advance_ids.len() >= 3 {
            push_formation(out_cmds, CommandPriority::ArmyMovement, obs.player_id, advance_ids, tx, tz, dz.atan2(dx), 4.6);
        } else {
            push_attack_move(out_cmds, CommandPriority::ArmyMovement, obs.player_id, advance_ids, tx, tz);
        }
        return;
    }
    let spotted = team_units(obs).any(|a| (a.kind == UnitKind::Infantry && in_r(a.x, a.z, tx, tz, 29.0)) || (a.kind == UnitKind::Helicopter && in_r(a.x, a.z, tx, tz, 39.0)));
    let et_vis = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, tx, tz, 24.0));
    // Stay within the <=40t high-accuracy Tank cannon band (SIM_MECHANICS: ~50% hit at 54t vs nearly 100% <=40t).
    let standoff = if et_vis { 38.0 } else if spotted { 39.0 } else { 27.0 };
    let wing_pincer = mem.is_2v2() && !mem.is_lead_2v2_slot(obs) && et_vis
        && obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && in_r(u.x, u.z, tx, tz, 82.0)).count() >= 4;
    let base_ang = (cz - tz).atan2(cx - tx);
    let (drx, drz) = clamp_pos(obs, tx + base_ang.cos() * standoff, tz + base_ang.sin() * standoff, 5.0);
    let (direct_x, direct_z) = obs.find_nearest_fair_passable(UnitKind::Tank, drx, drz, 8);
    let (arc_x, arc_z) = if wing_pincer {
        let ang = base_ang + 0.34;
        let (rx, rz) = clamp_pos(obs, tx + ang.cos() * standoff, tz + ang.sin() * standoff, 5.0);
        let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 8);
        if dist(px, pz, cx, cz) <= dist(direct_x, direct_z, cx, cz) + 14.0 { (px, pz) } else { (direct_x, direct_z) }
    } else {
        (direct_x, direct_z)
    };
    if (et_vis || d < 85.0) && d > standoff && d < 105.0 && advance_ids.len() >= 2 {
        let wing_n = if !mem.is_2v2() && et_vis && advance_ids.len() >= 6 && params.flank_wing_share >= 0.12 {
            ((advance_ids.len() as f32) * params.flank_wing_share).round() as usize
        } else { 0 }.clamp(0, advance_ids.len() / 2);
        let mut flank_pt: Option<(f32, f32)> = None;
        if wing_n >= 2 {
            let base_d = dist(direct_x, direct_z, cx, cz);
            for sign in [1.0_f32, -1.0] {
                let ang = base_ang + sign * 0.38;
                let (rx, rz) = clamp_pos(obs, tx + ang.cos() * standoff, tz + ang.sin() * standoff, 5.0);
                let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 8);
                if dist(px, pz, cx, cz) <= base_d + 16.0 && in_r(px, pz, tx, tz, standoff + 10.0) {
                    flank_pt = Some((px, pz));
                    break;
                }
            }
        }
        if let Some((fxp, fzp)) = flank_pt {
            let (mut main_ids, mut wing_ids) = (Vec::new(), Vec::new());
            for (i, id) in advance_ids.into_iter().enumerate() {
                if i < wing_n { wing_ids.push(id); } else { main_ids.push(id); }
            }
            if !main_ids.is_empty() { push_formation(out_cmds, CommandPriority::ArmyMovement, obs.player_id, main_ids, arc_x, arc_z, (tz - arc_z).atan2(tx - arc_x), 4.5); }
            if !wing_ids.is_empty() { push_formation(out_cmds, CommandPriority::ArmyMovement, obs.player_id, wing_ids, fxp, fzp, (tz - fzp).atan2(tx - fxp), 4.5); }
        } else {
            push_formation(out_cmds, CommandPriority::ArmyMovement, obs.player_id, advance_ids, arc_x, arc_z, (tz - arc_z).atan2(tx - arc_x), 4.5);
        }
    } else if d > standoff {
        let (ax, az) = if d < 92.0 { (arc_x, arc_z) } else { (tx, tz) };
        push_attack_move(out_cmds, CommandPriority::ArmyMovement, obs.player_id, advance_ids, ax, az);
    } else {
        let stragglers: Vec<u32> = advance_ids.into_iter().filter(|&id| {
            tanks.iter().find(|u| u.id == id).is_some_and(|t| !in_r_le(t.x, t.z, tx, tz, 44.0))
        }).collect();
        if !stragglers.is_empty() {
            push_formation(out_cmds, CommandPriority::ArmyMovement, obs.player_id, stragglers, arc_x, arc_z, (tz - arc_z).atan2(tx - arc_x), 4.6);
        }
    }
}

/// Emit batched Tank retreat, combined-arms attack-move/pincer flanking, staging, and raid orders.
#[allow(clippy::too_many_arguments)]
fn flush_tank_movement(obs: &BotObservation<'_>, mem: &TacticalMemory, params: &Params, tanks: &[ObservedUnit], retreat_tanks: Vec<u32>, attack_tanks: Vec<u32>, staging_tanks: Vec<u32>, raid_tanks: Vec<u32>, atk_tgt: (f32, f32), stg_tgt: (f32, f32), hx: f32, hz: f32, out_cmds: &mut CmdVec) {
    if !retreat_tanks.is_empty() {
        let (mut urgent_mv, mut safe_amv) = (Vec::new(), Vec::new());
        for id in retreat_tanks {
            let close_en = tanks.iter().find(|u| u.id == id).is_some_and(|t| {
                obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && in_r(t.x, t.z, e.x, e.z, 58.0))
            });
            if close_en { urgent_mv.push(id); } else { safe_amv.push(id); }
        }
        if !urgent_mv.is_empty() {
            let (ox, oz) = mem.mirrored_enemy_corner(obs);
            let facing = min_score(obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank), |e| dist_sq(e.x, e.z, stg_tgt.0, stg_tgt.1))
                .map_or_else(|| (oz - stg_tgt.1).atan2(ox - stg_tgt.0), |et| (et.z - stg_tgt.1).atan2(et.x - stg_tgt.0));
            push_formation(out_cmds, CommandPriority::CriticalSurvival, obs.player_id, urgent_mv, stg_tgt.0, stg_tgt.1, facing, 4.6);
        }
        if !safe_amv.is_empty() { push_attack_move(out_cmds, CommandPriority::ArmyMovement, obs.player_id, safe_amv, stg_tgt.0, stg_tgt.1); }
    }
    if !attack_tanks.is_empty() {
        flush_attack_tanks(obs, mem, params, tanks, attack_tanks, atk_tgt, hx, hz, out_cmds);
    }
    if !staging_tanks.is_empty() {
        let (tx, tz) = stg_tgt;
        let (cx, cz) = unit_group_centroid(tanks, &staging_tanks, hx, hz);
        let (ox, oz) = mem.mirrored_enemy_corner(obs);
        let near_et_stg = min_score(
            obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, tx, tz, 82.0)),
            |e| dist_sq(e.x, e.z, cx, cz),
        );
        let face_pt = near_et_stg.map_or((ox, oz), |et| (et.x, et.z));
        if let Some(et) = near_et_stg.filter(|_| staging_tanks.len() >= 2) {
            // Hold a tight 39t high-accuracy frontal-armor concave facing approaching enemy Tanks (never back up to 47t!).
            let (dx, dz) = (cx - et.x, cz - et.z);
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let (rx, rz) = clamp_pos(obs, et.x + (dx / d) * 39.0, et.z + (dz / d) * 39.0, 6.0);
            let (ax, az) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 8);
            push_formation(out_cmds, CommandPriority::ArmyMovement, obs.player_id, staging_tanks, ax, az, (et.z - az).atan2(et.x - ax), 4.6);
        } else if staging_tanks.len() >= 2 && in_r_le(cx, cz, tx, tz, 64.0) {
            push_formation(out_cmds, CommandPriority::ArmyMovement, obs.player_id, staging_tanks, tx, tz, (face_pt.1 - tz).atan2(face_pt.0 - tx), 4.8);
        } else {
            push_attack_move(out_cmds, CommandPriority::ArmyMovement, obs.player_id, staging_tanks, tx, tz);
        }
    }
    if !raid_tanks.is_empty() {
        if let Some(d) = mem.raid_derrick_id.and_then(|did| obs.oil_derricks.iter().find(|d| d.id == did)) {
            let (ox, oz) = mem.mirrored_enemy_corner(obs);
            let (rx, rz) = step_along(obs, d.x, d.z, ox - d.x, oz - d.z, 1.0, 14.0, 6.0);
            let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 8);
            push_formation(out_cmds, CommandPriority::ArmyMovement, obs.player_id, raid_tanks, px, pz, (oz - pz).atan2(ox - px), 4.6);
        }
    }
}

pub fn micro_tanks(obs: &BotObservation<'_>, mem: &mut TacticalMemory, params: &Params, out_cmds: &mut CmdVec) {
    let tanks: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank).collect();
    if tanks.is_empty() { return; }

    let ((hx, hz), (ox, oz)) = (mem.home(obs), mem.mirrored_enemy_corner(obs));
    let (mut retreat_tanks, mut attack_tanks, mut staging_tanks, mut raid_tanks) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut atk_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut eng_snipe_claimed: BTreeSet<u32> = BTreeSet::new();
    let mut factory_load: BTreeMap<u32, usize> = BTreeMap::new();

    let friendly_facs: Vec<&ObservedBuilding> = team_bldgs(obs)
        .filter(|b| b.kind == BuildingKind::Factory && b.is_complete() && b.hp >= b.max_hp * 0.55
            && !obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && in_r(e.x, e.z, b.x, b.z, 16.0)))
        .collect();
    for b in &friendly_facs { if b.is_repairing_unit() { *factory_load.entry(b.id).or_insert(0) += 1; } }
    for t in tanks.iter().filter(|t| !t.is_docked() && mem.docking_units.contains(&t.id)) {
        if let Some(fac) = min_score(friendly_facs.iter().copied(), |f| dist_sq(t.x, t.z, f.x, f.z)) {
            if in_r(t.x, t.z, fac.x, fac.z, 50.0) { *factory_load.entry(fac.id).or_insert(0) += 1; }
        }
    }

    let field_tanks: Vec<&ObservedUnit> = tanks.iter().filter(|t| !t.is_docked()).collect();
    let (mut tcx, mut tcz, mut tcnt) = (0.0_f32, 0.0_f32, 0usize);
    for t in field_tanks.iter().copied().chain(obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked())) {
        tcx += t.x; tcz += t.z; tcnt += 1;
    }
    let (all_cx, all_cz) = if tcnt == 0 { (hx, hz) } else { (tcx / tcnt as f32, tcz / tcnt as f32) };
    let (stg_tgt, atk_tgt) = (pick_ground_combat_target(obs, mem, params, true, false), pick_ground_combat_target(obs, mem, params, true, true));
    let enemy_near_stg = obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && in_r(e.x, e.z, stg_tgt.0, stg_tgt.1, 72.0));
    let peaceful_stg = !mem.intel.own_under_attack && mem.ally_defend_ping.is_none() && mem.intel.enemy_capturing_derrick.is_none() && !enemy_near_stg;
    let shared_focus_id = min_score(
        obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && !is_pos_in_smoke(&obs.smoke_clouds, e.x, e.z) && field_tanks.iter().any(|t| in_r(t.x, t.z, e.x, e.z, 54.5))),
        |u| {
            let shooters = team_units(obs).filter(|t| t.kind == UnitKind::Tank && !t.is_docked() && in_r(t.x, t.z, u.x, u.z, 54.0)).count() as f32;
            hp_frac(u.hp, u.max_hp) * 45.0 - shooters * 18.0 + dist(all_cx, all_cz, u.x, u.z) * 0.30
        },
    ).map(|e| e.id);

    let map_diag = ((obs.map_width * obs.map_width + obs.map_height * obs.map_height) as f32).sqrt();
    let regrouping = obs.tick < mem.regroup_until_tick && !mem.intel.own_under_attack;

    for tank in &tanks {
        if tank.is_docked() { continue; }
        let (is_atk, since) = (mem.is_attacker(tank.id), mem.ticks_since_order(obs.tick, tank.id));
        let near_et = min_score(obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && in_r(tank.x, tank.z, e.x, e.z, 53.5)), |e| dist_sq(tank.x, tank.z, e.x, e.z));
        let Some(baz_cnt) = micro_tank_survival(obs, mem, params, tank, &tanks, &field_tanks, &friendly_facs, &mut factory_load, near_et, is_atk, since, hx, hz, ox, oz, map_diag, out_cmds) else {
            continue;
        };
        let et_near = near_et.is_some();
        // Only run back during regroup while still forward of our staging line; once on our side, stand & shoot!
        let past_stg = dist(tank.x, tank.z, hx, hz) > dist(stg_tgt.0, stg_tgt.1, hx, hz) + 18.0;
        if !is_atk && regrouping && past_stg && !in_r_le(tank.x, tank.z, stg_tgt.0, stg_tgt.1, 24.0) {
            let retreating = tank.is_moving() && mem.moved_near_recently(tank.id, stg_tgt.0, stg_tgt.1, 10.0);
            if (!retreating && since >= 18) || since >= 80 { retreat_tanks.push(tank.id); }
            continue;
        }
        if micro_tank_offense(obs, mem, tank, is_atk, et_near, baz_cnt, since, shared_focus_id, hx, hz, &mut eng_snipe_claimed, &mut atk_batches, out_cmds) { continue; }
        if micro_tank_secondary(obs, mem, tank, et_near, baz_cnt, since, &mut atk_batches) { continue; }
        if tank.is_shooting() { continue; }
        if mem.raid_tank_ids.contains(&tank.id) {
            if let Some(d) = mem.raid_derrick_id.and_then(|did| obs.oil_derricks.iter().find(|d| d.id == did)) {
                let near_d = in_r_le(tank.x, tank.z, d.x, d.z, 22.0);
                if (!near_d && (!tank.is_busy && since >= 24)) || since >= 140 { raid_tanks.push(tank.id); }
                continue;
            }
        }
        if is_atk {
            let marching = tank.is_moving() && mem.moved_near_recently(tank.id, atk_tgt.0, atk_tgt.1, 18.0);
            if (!tank.is_busy && since >= 28) || (!marching && since >= 90) || since >= 170 { attack_tanks.push(tank.id); }
        } else {
            let parked = peaceful_stg && !tank.is_moving() && in_r_le(tank.x, tank.z, stg_tgt.0, stg_tgt.1, 26.0);
            if !parked && ((!tank.is_busy && since >= if peaceful_stg { 150 } else { 26 }) || since >= 190) { staging_tanks.push(tank.id); }
        }
    }

    for (tid, uids) in atk_batches { push_attack(out_cmds, CommandPriority::TacticalMicro, obs.player_id, uids, tid); }
    flush_tank_movement(obs, mem, params, &tanks, retreat_tanks, attack_tanks, staging_tanks, raid_tanks, atk_tgt, stg_tgt, hx, hz, out_cmds);
}
