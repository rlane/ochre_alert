//! Infantry micro:
//! 1. Opening 3-lane recon fan-out to uncover ALL friendly-half Oil Derricks before t=60s.
//! 2. Permanent `HoldFire` stealth spotter network (Forest 3.2t / Civilian Bldg 3.2t / Crops 12t)
//!    feeding our Tanks' 54t-64t cannons from complete invisibility!
//! 3. Flank & enemy-Derrick stealth watchers spotting flanking moves and undefended Derricks.
//! 4. Combat Infantry screen: sweeps enemy scout Infantry (blinding enemy Tanks!) and sets
//!    fortified Bazooka ambushes against pushing enemy armor.

use std::collections::BTreeSet;

use rts_sim::types::{PlayerCommand, TerrainCell, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::genes::Params;
use super::geom::{
    cell_at, clamp_map, dist_sq, find_stealth_cover, find_urban_spotter_garrison, has_forest_near,
    lerp_pt, next_unexplored_in_sector, step_toward, tank_centroid,
};
use super::infantry_aa::{
    assign_base_aa_guards, micro_aa_bazookas, micro_opening_base_defense, opening_base_threat,
};
use super::macro_plan::CmdList;
use super::rush::micro_rush;
use super::state::{Memory, StrategyMode};

pub fn micro_infantry(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    params: &Params,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    let home = mem.home_pt(obs);
    let enemy = mem.enemy_base_guess;

    let all_inf: Vec<&ObservedUnit> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked())
        .collect();
    if all_inf.is_empty() {
        return;
    }
    let rushers = micro_rush(obs, mem, cmds);
    let all_inf: Vec<&ObservedUnit> = all_inf.into_iter().filter(|u| !rushers.contains(&u.id)).collect();
    if all_inf.is_empty() {
        return;
    }

    // 0. Emergency ungarrison if a civilian building we occupy is about to collapse (< 35% HP)!
    for b in &obs.civilian_buildings {
        if b.team == obs.team_id && b.garrison_count > 0 && b.hp < b.max_hp * 0.35 && mem.can_order(b.id, tick, 30) {
            mem.mark_ordered(&[b.id], tick);
            cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::Ungarrison { player_id: pid, building_id: b.id }));
        }
    }

    // 1. Maintain sticky role pools:
    //    - Up to 3 Front Stealth Spotters (HoldFire = true, always ahead of our Tank line in cover!)
    //    - Up to 2 Flank / Derrick Watchers (reduced to 1 under air threat so more Bazookas guard Tanks/base!)
    let air_active = mem.enemy_air_active(tick);
    let rush_def = mem.rush_defense_active(obs);
    let want_spotters = if rush_def {
        if all_inf.len() >= 10 { 1 } else { 0 }
    } else if all_inf.len() >= 5 {
        if air_active { 2 } else { 3 }
    } else {
        all_inf.len().min(2)
    };
    let want_watchers = if rush_def {
        0
    } else if air_active {
        if all_inf.len() >= 6 { 1 } else { 0 }
    } else if all_inf.len() >= 7 { 2 } else if all_inf.len() >= 4 { 1 } else { 0 };
    while mem.spotter_ids.len() > want_spotters {
        if let Some(&id) = mem.spotter_ids.iter().next_back() {
            mem.spotter_ids.remove(&id);
        }
    }
    while mem.flank_watcher_ids.len() > want_watchers {
        if let Some(&id) = mem.flank_watcher_ids.iter().next_back() {
            mem.flank_watcher_ids.remove(&id);
        }
    }

    // Assign new spotters/watchers deterministically by ID.
    let mut free_for_roles: Vec<&ObservedUnit> = all_inf
        .iter()
        .copied()
        .filter(|u| !mem.spotter_ids.contains(&u.id) && !mem.flank_watcher_ids.contains(&u.id))
        .collect();
    free_for_roles.sort_by_key(|u| u.id);

    for u in free_for_roles {
        if mem.spotter_ids.len() < want_spotters {
            mem.spotter_ids.insert(u.id);
        } else if mem.flank_watcher_ids.len() < want_watchers {
            mem.flank_watcher_ids.insert(u.id);
        } else {
            break;
        }
    }

    // SHARED RUSH & PRE-TANK BASE DEFENSE: fortify all defenders at our base until >= 4 Tanks break the wave!
    let my_tanks: Vec<_> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    if my_tanks.is_empty() || (rush_def && my_tanks.len() < 3) {
        let mut busy_def = BTreeSet::new();
        if let Some((threat, full_recall)) = opening_base_threat(obs, mem) {
            let def_pool: Vec<&ObservedUnit> = if my_tanks.is_empty() {
                all_inf.clone()
            } else {
                all_inf.iter().copied().filter(|u| !mem.spotter_ids.contains(&u.id)).collect()
            };
            busy_def = micro_opening_base_defense(obs, mem, &def_pool, threat, full_recall, cmds);
            if full_recall && my_tanks.is_empty() { return; }
        }
        let recon_cutoff = if mem.playbook == super::plans::Playbook::Air { 3600 } else { 2800 };
        if my_tanks.is_empty() && tick < recon_cutoff {
            let mut recon: Vec<&ObservedUnit> = all_inf.iter().copied().filter(|u| !busy_def.contains(&u.id)).collect();
            recon.sort_by_key(|u| u.id);
            if !recon.is_empty() { micro_opening_recon(obs, mem, &recon, cmds); }
            return;
        }
        if !busy_def.is_empty() && rush_def {
            return;
        }
    }

    let hold_anchor_frac = if mem.playbook == super::plans::Playbook::Air && !mem.is_team_mode && my_tanks.len() < 3 {
        0.32
    } else {
        mem.hold_frac
    };
    let tank_anchor = tank_centroid(&my_tanks).unwrap_or_else(|| lerp_pt(home, enemy, hold_anchor_frac));
    let front_target = mem.pincer_target.unwrap_or(enemy);
    let dx = front_target.0 - tank_anchor.0;
    let dz = front_target.1 - tank_anchor.1;
    let dlen = dx.hypot(dz).max(1.0);
    let fwd = (dx / dlen, dz / dlen);
    let right = (-fwd.1, fwd.0);

    let mut enable_hold_fire: Vec<u32> = Vec::new();
    let mut disable_hold_fire: Vec<u32> = Vec::new();
    let mut fortify_batch: Vec<u32> = Vec::new();

    micro_front_spotters(
        obs, mem, params, &all_inf, tank_anchor, fwd, right, &mut enable_hold_fire, &mut fortify_batch, cmds,
    );
    micro_flank_watchers(
        obs, mem, &all_inf, right, &mut enable_hold_fire, &mut fortify_batch, cmds,
    );
    micro_combat_screen(
        obs, mem, &all_inf, tank_anchor, front_target, fwd, &mut disable_hold_fire, &mut fortify_batch, cmds,
    );

    // Emit batched HoldFire & Fortify commands.
    if !enable_hold_fire.is_empty() {
        for &id in &enable_hold_fire {
            mem.last_hf_tick.insert(id, tick);
        }
        cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::HoldFire { player_id: pid, unit_ids: enable_hold_fire, enable: Some(true) },
        ));
    }
    if !disable_hold_fire.is_empty() {
        for &id in &disable_hold_fire {
            mem.last_hf_tick.insert(id, tick);
        }
        cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::HoldFire { player_id: pid, unit_ids: disable_hold_fire, enable: Some(false) },
        ));
    }
    for inf in &all_inf {
        mem.prev_inf_hp.insert(inf.id, inf.hp);
    }
    if !fortify_batch.is_empty() {
        mem.mark_ordered(&fortify_batch, tick);
        cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::Fortify {
            player_id: pid, unit_ids: fortify_batch, enable: Some(true), shift_queue: false,
        }));
    }
}

/// Opening recon (first 2 scouts) + dug-in home defense squad (3rd+ soldiers stay together at base!).
fn micro_opening_recon(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    all_inf: &[&ObservedUnit],
    cmds: &mut CmdList,
) {
    let (tick, pid, home, enemy) = (obs.tick, obs.player_id, mem.home_pt(obs), mem.enemy_base_guess);
    let (mut hold_fire_batch, mut hf_off, mut guard_move, mut guard_fort) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let anchor = obs.my_buildings.iter().filter(|b| b.kind.is_production())
        .min_by(|a, b| dist_sq(a.x, a.z, enemy.0, enemy.1).total_cmp(&dist_sq(b.x, b.z, enemy.0, enemy.1)))
        .map_or(home, |b| (b.x, b.z));
    let guard_pt = obs.find_nearest_fair_passable(UnitKind::Infantry, step_toward(anchor, enemy, 12.0).0, step_toward(anchor, enemy, 12.0).1, 6);
    for (idx, inf) in all_inf.iter().enumerate() {
        if idx >= 2 {
            if inf.is_hold_fire() && mem.can_order(inf.id, tick, 30) { hf_off.push(inf.id); }
            if inf.is_garrisoned() { continue; }
            let is_dug = inf.is_fortified() || inf.is_fortifying();
            if dist_sq(inf.x, inf.z, guard_pt.0, guard_pt.1) > 12.0 * 12.0 {
                if !inf.is_moving() && mem.can_order(inf.id, tick, 36) { guard_move.push(inf.id); }
            } else if !is_dug && !inf.is_moving() && mem.can_order(inf.id, tick, 30) {
                guard_fort.push(inf.id);
            }
            continue;
        }
        if !inf.is_hold_fire() && mem.can_order(inf.id, tick, 40) {
            hold_fire_batch.push(inf.id);
        }
        if inf.is_garrisoned() {
            continue;
        }
        if let Some(danger) = closest_inf_danger(obs, inf, 14.0) {
            if mem.can_order(inf.id, tick, 16) {
                let away = step_toward((danger.x, danger.z), (inf.x, inf.z), 26.0);
                let safe = obs.find_nearest_fair_passable(UnitKind::Infantry, away.0, away.1, 8);
                mem.mark_ordered(&[inf.id], tick);
                cmds.push((
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::Move { player_id: pid, unit_ids: vec![inf.id], x: safe.0, z: safe.1, shift_queue: false },
                ));
            }
            continue;
        }
        let has_fac_started = obs.my_buildings.iter().any(|b| b.kind == rts_sim::types::BuildingKind::Factory);
        let wp = if idx == 0 && has_fac_started {
            let fwd_pt = lerp_pt(home, enemy, 0.52);
            find_stealth_cover(obs, fwd_pt.0, fwd_pt.1, 14)
        } else {
            let sector = (idx + 1) + (mem.teammate_rank as usize);
            next_unexplored_in_sector(obs, (inf.x, inf.z), home, enemy, sector).unwrap_or_else(|| {
                let fwd_pt = lerp_pt(home, enemy, 0.55);
                find_stealth_cover(obs, fwd_pt.0, fwd_pt.1, 14)
            })
        };
        if (!inf.is_busy || dist_sq(inf.x, inf.z, wp.0, wp.1) < 12.0 * 12.0)
            && dist_sq(inf.x, inf.z, wp.0, wp.1) > 6.0 * 6.0
            && mem.can_order(inf.id, tick, 24)
        {
            mem.mark_ordered(&[inf.id], tick);
            cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::Move { player_id: pid, unit_ids: vec![inf.id], x: wp.0, z: wp.1, shift_queue: false },
            ));
        }
    }
    if !hold_fire_batch.is_empty() {
        mem.mark_ordered(&hold_fire_batch, tick);
        cmds.push((CommandPriority::TacticalMicro, PlayerCommand::HoldFire { player_id: pid, unit_ids: hold_fire_batch, enable: Some(true) }));
    }
    if !hf_off.is_empty() {
        mem.mark_ordered(&hf_off, tick);
        cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::HoldFire { player_id: pid, unit_ids: hf_off, enable: Some(false) }));
    }
    if !guard_move.is_empty() {
        mem.mark_ordered(&guard_move, tick);
        let facing = (enemy.1 - guard_pt.1).atan2(enemy.0 - guard_pt.0);
        cmds.push((CommandPriority::ArmyMovement, PlayerCommand::FormationMove {
            player_id: pid, unit_ids: guard_move, center_x: guard_pt.0, center_z: guard_pt.1, facing_rad: facing, spacing: 3.2, shift_queue: false,
        }));
    }
    if !guard_fort.is_empty() {
        mem.mark_ordered(&guard_fort, tick);
        cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::Fortify {
            player_id: pid, unit_ids: guard_fort, enable: Some(true), shift_queue: false,
        }));
    }
}

/// Positions dedicated HoldFire stealth spotters in Forest, urban garrisons, or Crops ahead of Tanks.
#[allow(clippy::too_many_arguments)]
fn micro_front_spotters(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    params: &Params,
    all_inf: &[&ObservedUnit],
    tank_anchor: (f32, f32),
    fwd: (f32, f32),
    right: (f32, f32),
    enable_hold_fire: &mut Vec<u32>,
    fortify_batch: &mut Vec<u32>,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    let mut claimed_garrisons: BTreeSet<u32> = BTreeSet::new();
    let spotter_list: Vec<&ObservedUnit> = all_inf
        .iter()
        .copied()
        .filter(|u| mem.spotter_ids.contains(&u.id))
        .collect();
    let lateral_offsets = [0.0_f32, -26.0, 26.0];

    for (idx, inf) in spotter_list.iter().enumerate() {
        let hurt = mem.prev_inf_hp.get(&inf.id).is_some_and(|&prev| inf.hp + 0.5 < prev);
        let can_hf = mem.last_hf_tick.get(&inf.id).is_none_or(|&t| tick.saturating_sub(t) >= 80);
        if !inf.is_hold_fire() && !hurt && can_hf {
            enable_hold_fire.push(inf.id);
        }

        let lat = lateral_offsets[idx % lateral_offsets.len()];
        let eff_lead = if mem.mode == StrategyMode::PincerAssault {
            (params.spotter_lead + 12.0).min(42.0)
        } else {
            params.spotter_lead
        };
        let desired_raw = clamp_map(
            obs,
            tank_anchor.0 + fwd.0 * eff_lead + right.0 * lat,
            tank_anchor.1 + fwd.1 * eff_lead + right.1 * lat,
            10.0,
        );

        if inf.is_garrisoned() {
            if dist_sq(inf.x, inf.z, desired_raw.0, desired_raw.1) > 72.0 * 72.0 {
                if let Some(b) = obs.civilian_buildings.iter().find(|b| b.team == obs.team_id && dist_sq(b.x, b.z, inf.x, inf.z) < 9.0 * 9.0) {
                    if mem.can_order(b.id, tick, 60) {
                        mem.mark_ordered(&[b.id], tick);
                        cmds.push((CommandPriority::TacticalMicro, PlayerCommand::Ungarrison { player_id: pid, building_id: b.id }));
                    }
                }
            }
            continue;
        }
        let cur_cell = cell_at(obs, inf.x, inf.z);
        if let Some(danger) = closest_spotter_danger(obs, inf, cur_cell) {
            if mem.can_order(inf.id, tick, 20) {
                let away = step_toward((danger.x, danger.z), (inf.x, inf.z), 22.0);
                let retreat_pt = find_stealth_cover(obs, away.0 * 0.6 + tank_anchor.0 * 0.4, away.1 * 0.6 + tank_anchor.1 * 0.4, 12);
                mem.mark_ordered(&[inf.id], tick);
                cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::Move {
                    player_id: pid, unit_ids: vec![inf.id], x: retreat_pt.0, z: retreat_pt.1, shift_queue: false,
                }));
            }
            continue;
        }
        if !has_forest_near(obs, desired_raw.0, desired_raw.1, 16) {
            if let Some(civ) = find_urban_spotter_garrison(obs, desired_raw.0, desired_raw.1, 20.0) {
                if !claimed_garrisons.contains(&civ.id)
                    && !obs.enemy_units.iter().any(|e| dist_sq(e.x, e.z, civ.x, civ.z) < 22.0 * 22.0)
                {
                    claimed_garrisons.insert(civ.id);
                    if !inf.is_moving() && mem.can_order(inf.id, tick, 80) {
                        mem.mark_ordered(&[inf.id], tick);
                        cmds.push((CommandPriority::TacticalMicro, PlayerCommand::Garrison {
                            player_id: pid, unit_ids: vec![inf.id], building_id: civ.id, shift_queue: false,
                        }));
                    }
                    continue;
                }
            }
        }
        let cover_pt = find_stealth_cover(obs, desired_raw.0, desired_raw.1, 14);
        let in_good_cover = matches!(cur_cell, TerrainCell::Forest | TerrainCell::Crops)
            && dist_sq(inf.x, inf.z, desired_raw.0, desired_raw.1) <= 26.0 * 26.0;
        if in_good_cover || dist_sq(inf.x, inf.z, cover_pt.0, cover_pt.1) <= 7.5 * 7.5 {
            if !inf.is_fortified() && !inf.is_fortifying() && !inf.is_moving() && mem.can_order(inf.id, tick, 35) {
                fortify_batch.push(inf.id);
            }
        } else if !inf.is_moving() && mem.can_order(inf.id, tick, 60) {
            mem.mark_ordered(&[inf.id], tick);
            cmds.push((CommandPriority::ArmyMovement, PlayerCommand::Move {
                player_id: pid, unit_ids: vec![inf.id], x: cover_pt.0, z: cover_pt.1, shift_queue: false,
            }));
        }
    }
}

/// Positions stealth flank & enemy-Derrick watchers in lateral Forest/Crops cover.
fn micro_flank_watchers(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    all_inf: &[&ObservedUnit],
    right: (f32, f32),
    enable_hold_fire: &mut Vec<u32>,
    fortify_batch: &mut Vec<u32>,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    let home = mem.home_pt(obs);
    let enemy = mem.enemy_base_guess;
    let watcher_list: Vec<&ObservedUnit> = all_inf
        .iter()
        .copied()
        .filter(|u| mem.flank_watcher_ids.contains(&u.id))
        .collect();
    let enemy_derricks: Vec<_> = obs
        .oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id)
        .collect();

    for (idx, inf) in watcher_list.iter().enumerate() {
        let hurt = mem.prev_inf_hp.get(&inf.id).is_some_and(|&prev| inf.hp + 0.5 < prev);
        let can_hf = mem.last_hf_tick.get(&inf.id).is_none_or(|&t| tick.saturating_sub(t) >= 80);
        if !inf.is_hold_fire() && !hurt && can_hf {
            enable_hold_fire.push(inf.id);
        }
        if inf.is_garrisoned() {
            continue;
        }
        let cur_cell = cell_at(obs, inf.x, inf.z);
        let danger_r = if cur_cell == TerrainCell::Forest { 9.5 } else { 16.5 };
        if let Some(danger) = closest_inf_danger(obs, inf, danger_r) {
            if mem.can_order(inf.id, tick, 20) {
                let away = step_toward((danger.x, danger.z), (inf.x, inf.z), 26.0);
                let safe = find_stealth_cover(obs, away.0, away.1, 10);
                mem.mark_ordered(&[inf.id], tick);
                cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::Move {
                    player_id: pid, unit_ids: vec![inf.id], x: safe.0, z: safe.1, shift_queue: false,
                }));
            }
            continue;
        }
        let watch_raw = if let Some(ed) = enemy_derricks.get(idx) {
            step_toward((ed.x, ed.z), home, 20.0)
        } else {
            let sign = if idx % 2 == 0 { 1.0 } else { -1.0 };
            let mid = lerp_pt(home, enemy, 0.56);
            clamp_map(obs, mid.0 + right.0 * sign * 52.0, mid.1 + right.1 * sign * 52.0, 12.0)
        };
        let cover = find_stealth_cover(obs, watch_raw.0, watch_raw.1, 14);
        if dist_sq(inf.x, inf.z, cover.0, cover.1) <= 10.0 * 10.0 {
            if !inf.is_fortified() && !inf.is_fortifying() && !inf.is_moving() && mem.can_order(inf.id, tick, 35) {
                fortify_batch.push(inf.id);
            }
        } else if !inf.is_moving() && mem.can_order(inf.id, tick, 75) {
            mem.mark_ordered(&[inf.id], tick);
            cmds.push((CommandPriority::ArmyMovement, PlayerCommand::Move {
                player_id: pid, unit_ids: vec![inf.id], x: cover.0, z: cover.1, shift_queue: false,
            }));
        }
    }
}

/// Manages combat Infantry (fortified Bazooka ambush screen + anti-scout sweepers).
#[allow(clippy::too_many_arguments)]
fn micro_combat_screen(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    all_inf: &[&ObservedUnit],
    tank_anchor: (f32, f32),
    front_target: (f32, f32),
    fwd: (f32, f32),
    disable_hold_fire: &mut Vec<u32>,
    fortify_batch: &mut Vec<u32>,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    let home = mem.home_pt(obs);
    let mut combat_inf_refs: Vec<&ObservedUnit> = Vec::new();
    let mut combat_gar_refs: Vec<&ObservedUnit> = Vec::new();
    let mut garrisoned_combat = 0usize;
    for inf in all_inf {
        if mem.spotter_ids.contains(&inf.id) || mem.flank_watcher_ids.contains(&inf.id) {
            continue;
        }
        if inf.is_hold_fire() && mem.can_order(inf.id, tick, 30) {
            disable_hold_fire.push(inf.id);
        }
        if inf.is_garrisoned() {
            garrisoned_combat += 1;
            combat_gar_refs.push(inf);
            if dist_sq(inf.x, inf.z, tank_anchor.0, tank_anchor.1) > 78.0 * 78.0 {
                if let Some(b) = obs.civilian_buildings.iter().find(|b| {
                    b.team == obs.team_id && dist_sq(b.x, b.z, inf.x, inf.z) < 9.0 * 9.0
                }) {
                    if mem.can_order(b.id, tick, 60) {
                        mem.mark_ordered(&[b.id], tick);
                        cmds.push((
                            CommandPriority::TacticalMicro,
                            PlayerCommand::Ungarrison { player_id: pid, building_id: b.id },
                        ));
                    }
                }
            }
        } else {
            combat_inf_refs.push(inf);
        }
    }

    // Dedicated Anti-Air Bazooka Volley: immediately lock & focus-fire Helicopters (5 hits = kill)!
    let aa_busy = micro_aa_bazookas(
        obs, mem, &combat_inf_refs, &combat_gar_refs, tank_anchor, cmds,
    );
    let combat_inf_refs: Vec<&ObservedUnit> = combat_inf_refs
        .into_iter()
        .filter(|u| !aa_busy.contains(&u.id))
        .collect();

    if !combat_inf_refs.is_empty() {
        let enemy_scout = obs
            .enemy_units
            .iter()
            .filter(|e| {
                matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer)
                    && dist_sq(e.x, e.z, tank_anchor.0, tank_anchor.1) < 34.0 * 34.0
            })
            .min_by(|a, b| {
                dist_sq(a.x, a.z, tank_anchor.0, tank_anchor.1)
                    .total_cmp(&dist_sq(b.x, b.z, tank_anchor.0, tank_anchor.1))
            });

        let enemy_tank_close = obs.enemy_units.iter().any(|e| {
            e.kind == UnitKind::Tank && dist_sq(e.x, e.z, tank_anchor.0, tank_anchor.1) < 34.0 * 34.0
        });

        let base_aa_ids = assign_base_aa_guards(obs, mem, &combat_inf_refs, front_target, fortify_batch, cmds);
        let combat_inf_refs: Vec<&ObservedUnit> = combat_inf_refs
            .into_iter()
            .filter(|u| !base_aa_ids.contains(&u.id))
            .collect();
        if combat_inf_refs.is_empty() {
            return;
        }

        // If taking unseen Tank shells or losing Tanks without visible enemy armor nearby
        // (Artillery / spy-guided fire!), push combat Infantry ahead to sweep enemy Forest/Crops
        // spotters at 6.5t detect radius!
        let enemy_tank_near = obs.enemy_units.iter().any(|e| {
            e.kind == UnitKind::Tank && dist_sq(e.x, e.z, tank_anchor.0, tank_anchor.1) < 52.0 * 52.0
        });
        let unseen_shells = !enemy_tank_near
            && (mem.my_tanks_lost_recent >= 1.2
                || mem.heard_noises.iter().any(|n| {
                    n.kind == rts_sim::types::ProjectileKind::TankShell
                        && tick.saturating_sub(n.tick) <= 60
                        && dist_sq(n.x, n.z, tank_anchor.0, tank_anchor.1) < 62.0 * 62.0
                }));
        let live_enemy_helis = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Helicopter);
        // Position combat Infantry +16t AHEAD during PincerAssault (scouting Bazookas & screening
        // Tanks!), +22t when sweeping unseen spies, +8t under live Heli raids, +14t otherwise.
        let screen_pos = if let Some(threat) = mem.base_threat {
            step_toward(threat, home, 12.0)
        } else if let Some(sc) = enemy_scout {
            step_toward((sc.x, sc.z), tank_anchor, 8.0)
        } else {
            let offset = if unseen_shells {
                22.0
            } else if mem.mode == StrategyMode::PincerAssault {
                16.0
            } else if live_enemy_helis {
                8.0
            } else {
                14.0
            };
            let raw = clamp_map(obs, tank_anchor.0 + fwd.0 * offset, tank_anchor.1 + fwd.1 * offset, 8.0);
            find_stealth_cover(obs, raw.0, raw.1, 12)
        };

        // On alpine_village / urban_desert, garrison up to 2 combat Bazooka Infantry in a healthy
        // forward civilian building (0.28x damage taken + 10-20% extra range & vision!).
        let mut garrisoning_ids: BTreeSet<u32> = BTreeSet::new();
        if garrisoned_combat < 2 && mem.mode != StrategyMode::PincerAssault && enemy_scout.is_none() {
            if let Some(civ) = find_urban_spotter_garrison(obs, screen_pos.0, screen_pos.1, 22.0) {
                if !obs.enemy_units.iter().any(|e| dist_sq(e.x, e.z, civ.x, civ.z) < 18.0 * 18.0) {
                    let want = 2 - garrisoned_combat;
                    let mut cands: Vec<&ObservedUnit> = combat_inf_refs.clone();
                    cands.sort_by(|a, b| {
                        dist_sq(a.x, a.z, civ.x, civ.z).total_cmp(&dist_sq(b.x, b.z, civ.x, civ.z))
                    });
                    let to_gar: Vec<u32> = cands
                        .into_iter()
                        .take(want)
                        .filter(|u| !u.is_moving() && mem.can_order(u.id, tick, 80))
                        .map(|u| u.id)
                        .collect();
                    if !to_gar.is_empty() {
                        for &id in &to_gar {
                            garrisoning_ids.insert(id);
                        }
                        mem.mark_ordered(&to_gar, tick);
                        cmds.push((
                            CommandPriority::TacticalMicro,
                            PlayerCommand::Garrison {
                                player_id: pid,
                                unit_ids: to_gar,
                                building_id: civ.id,
                                shift_queue: false,
                            },
                        ));
                    }
                }
            }
        }

        // Whenever enemy air is active, keep half of combat Infantry as a Bazooka AA umbrella right with our Tanks!
        let air_umbrella = mem.enemy_air_active(tick) && mem.base_threat.is_none();
        let rear_aa_pt = clamp_map(obs, tank_anchor.0 - fwd.0 * 4.0, tank_anchor.1 - fwd.1 * 4.0, 8.0);
        let rear_aa_safe = obs.find_nearest_fair_passable(UnitKind::Infantry, rear_aa_pt.0, rear_aa_pt.1, 6);
        let rear_aa_quota = if air_umbrella { ((combat_inf_refs.len() + 1) / 2).min(6) } else { 0 };
        let (mut need_move, mut rear_move, mut rifle_swap) = (Vec::new(), Vec::new(), Vec::new());
        for (idx, inf) in combat_inf_refs.iter().enumerate() {
            if garrisoning_ids.contains(&inf.id) { continue; }
            if inf.is_bazooka_mode() && enemy_scout.is_some_and(|sc| dist_sq(inf.x, inf.z, sc.x, sc.z) <= 17.5 * 17.5)
                && mem.can_order(inf.id, tick, 16)
            {
                rifle_swap.push(inf.id);
                continue;
            }
            let is_rear = idx < rear_aa_quota;
            let anchor_pt = if is_rear { rear_aa_safe } else { screen_pos };
            let d2 = dist_sq(inf.x, inf.z, anchor_pt.0, anchor_pt.1);
            if enemy_tank_close && !is_rear && d2 <= 24.0 * 24.0 {
                if !inf.is_fortified() && !inf.is_fortifying() && mem.can_order(inf.id, tick, 30) { fortify_batch.push(inf.id); }
            } else if d2 > 15.0 * 15.0 {
                if !inf.is_moving() && mem.can_order(inf.id, tick, 45) {
                    if is_rear { rear_move.push(inf.id); } else { need_move.push(inf.id); }
                }
            } else if !inf.is_fortified() && !inf.is_fortifying() && !inf.is_moving() && (is_rear || enemy_scout.is_none()) && mem.can_order(inf.id, tick, 40) {
                fortify_batch.push(inf.id);
            }
        }
        if let (Some(sc), false) = (enemy_scout, rifle_swap.is_empty()) {
            mem.mark_ordered(&rifle_swap, tick);
            cmds.push((CommandPriority::TacticalMicro, PlayerCommand::AttackEntity {
                player_id: pid, unit_ids: rifle_swap, target_id: sc.id, shift_queue: false,
            }));
        }
        if !rear_move.is_empty() {
            mem.mark_ordered(&rear_move, tick);
            let facing = (front_target.1 - rear_aa_safe.1).atan2(front_target.0 - rear_aa_safe.0);
            cmds.push((CommandPriority::ArmyMovement, PlayerCommand::FormationMove {
                player_id: pid, unit_ids: rear_move, center_x: rear_aa_safe.0, center_z: rear_aa_safe.1, facing_rad: facing, spacing: 3.6, shift_queue: false,
            }));
        }
        if !need_move.is_empty() {
            mem.mark_ordered(&need_move, tick);
            let facing = (front_target.1 - screen_pos.1).atan2(front_target.0 - screen_pos.0);
            cmds.push((CommandPriority::ArmyMovement, PlayerCommand::FormationMove {
                player_id: pid, unit_ids: need_move, center_x: screen_pos.0, center_z: screen_pos.1, facing_rad: facing, spacing: 3.4, shift_queue: false,
            }));
        }
    }
}

fn closest_spotter_danger<'a>(
    obs: &'a BotObservation<'_>,
    inf: &ObservedUnit,
    cell: TerrainCell,
) -> Option<&'a ObservedUnit> {
    obs.enemy_units
        .iter()
        .filter(|e| {
            let r = match (cell, e.kind) {
                (_, UnitKind::Engineer) => return false,
                (TerrainCell::Forest, UnitKind::Tank) => 5.0,
                (TerrainCell::Forest, UnitKind::Infantry) => 7.8,
                (TerrainCell::Forest, UnitKind::Helicopter) => 9.5,
                (TerrainCell::Crops, UnitKind::Helicopter) => 19.5,
                (TerrainCell::Crops, _) => 13.5,
                (_, UnitKind::Helicopter) => 20.0,
                _ if inf.is_fortified() => 12.0,
                _ => 15.0,
            };
            dist_sq(e.x, e.z, inf.x, inf.z) <= r * r
        })
        .min_by(|a, b| dist_sq(a.x, a.z, inf.x, inf.z).total_cmp(&dist_sq(b.x, b.z, inf.x, inf.z)))
}

fn closest_inf_danger<'a>(
    obs: &'a BotObservation<'_>,
    inf: &ObservedUnit,
    radius: f32,
) -> Option<&'a ObservedUnit> {
    let r2 = radius * radius;
    obs.enemy_units
        .iter()
        .filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, inf.x, inf.z) <= r2)
        .min_by(|a, b| dist_sq(a.x, a.z, inf.x, inf.z).total_cmp(&dist_sq(b.x, b.z, inf.x, inf.z)))
}
