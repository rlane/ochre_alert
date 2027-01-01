//! Infantry micro built for exact `rts-sim` `ai3` physics:
//! - Fortified Inf in Forest/Crops take **`0.078x`** Tank dmg (`7.7` dmg!) and skip `1.5s` `bazooka_wait`.
//! - `AttackMove` unpacks Fortified Inf; `AttackEntity` does NOT.
//! - Garrisoned spotters count toward `max_spotters` and keep `HoldFire` ON at `14–55t`!
//! - Walks ALL the way to forward `CivilianBuilding`s (no open-ground fortify bug).

use rts_sim::types::{PlayerCommand, ProjectileKind, UnitKind, NEUTRAL_ID};

use crate::apm::CommandPriority;
use crate::geo::StealthCover;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::cmd::{CmdEffect, CmdQueue};
use super::defense::{assess_defense, defense_anchor, micro_defense_unit};
use super::field::{dir_norm, InfluenceField};
use super::intel::{army_centroid, nearest_enemy_combat, pick_focus_target, pick_scout_waypoint, safe_staging_point};
use super::memory::{StrategicMode, TacticalMemory};

/// Coordinates all live Infantry and burning garrison ejections.
pub fn micro_infantry(obs: &BotObservation<'_>, mem: &mut TacticalMemory, field: &InfluenceField, queue: &mut CmdQueue) {
    eject_burning_garrisons(obs, mem, queue);
    let infs: Vec<_> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry && !u.is_docked()).copied().collect();
    if infs.is_empty() {
        return;
    }

    let garrisoned_spotters = manage_garrisoned_hold_fire(obs, mem, &infs, queue);
    let mut field_infs: Vec<_> = infs.into_iter().filter(|u| !u.is_garrisoned()).collect();
    if field_infs.is_empty() {
        return;
    }

    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let finish_tgt = super::defense::pick_finish_target(obs, mem);
    if let Some((bid, bx, bz)) = finish_tgt {
        let mut finishers = Vec::new();
        for inf in &field_infs {
            if inf.is_hold_fire() && mem.ready(inf.id, obs.tick, 18) {
                queue.push_sub(
                    CommandPriority::TacticalMicro, 45, CmdEffect::UnitOrders(vec![inf.id]),
                    PlayerCommand::HoldFire { player_id: obs.player_id, unit_ids: vec![inf.id], enable: Some(false) },
                );
            } else {
                finishers.push(inf.id);
            }
        }
        if !finishers.is_empty() && obs.tick.saturating_sub(mem.last_inf_group_tick) >= 48 {
            if bid != 0 && field_infs.iter().any(|u| (u.x - bx).hypot(u.z - bz) <= 44.0) {
                queue.push_sub(
                    CommandPriority::ArmyMovement, 96, CmdEffect::InfGroupMove(finishers.clone()),
                    PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: finishers, target_id: bid, shift_queue: false },
                );
            } else {
                let (gx, gz) = obs.find_nearest_fair_passable(UnitKind::Infantry, bx, bz, 10);
                queue.push_sub(
                    CommandPriority::ArmyMovement, 96, CmdEffect::InfGroupMove(finishers.clone()),
                    PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: finishers, x: gx, z: gz, shift_queue: false },
                );
            }
        }
        return;
    }
    let posture = assess_defense(obs, mem, mem.is_2v2);
    let real_rush = posture.enemy_inf_near >= 3
        || (obs.tick < 220 * 20 && obs.my_buildings.iter().any(|b| b.is_damaged()));
    let tank_center = army_centroid(obs, Some(UnitKind::Tank));
    let early_scout_phase = obs.tick < 125 * 20 && tank_center.is_none() && !real_rush;
    if let Some((tcx, tcz)) = tank_center {
        field_infs.sort_by(|a, b| (a.x - tcx).hypot(a.z - tcz).total_cmp(&(b.x - tcx).hypot(b.z - tcz)));
    }

    let max_spotters = if early_scout_phase { 3 } else { 2 };
    let mut spotters_used = if early_scout_phase { 0 } else { garrisoned_spotters.min(1) };
    let mut sweep_sent = false;
    let mut screen_group = Vec::new();
    let mut fortify_batch = Vec::new();

    let stealth_noise = mem.noises.iter().find(|n| {
        obs.tick.saturating_sub(n.heard_tick) <= 90
            && matches!(n.kind, ProjectileKind::Bazooka | ProjectileKind::RifleTracer | ProjectileKind::TankShell)
            && !obs.enemy_units.iter().any(|e| (e.x - n.x).hypot(e.z - n.z) < 7.0)
    }).copied();

    for inf in field_infs {
        let local_heli = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Helicopter && (e.x - inf.x).hypot(e.z - inf.z) <= 38.0);
        if (real_rush || local_heli) && micro_defense_unit(obs, mem, inf, home, posture, queue) {
            continue;
        }
        if try_low_hp_retreat(obs, mem, inf, queue) {
            continue;
        }
        if early_scout_phase && mem.mode != StrategicMode::Defend && spotters_used < max_spotters {
            spotters_used += 1;
            step_early_scout(obs, mem, inf, home, enemy, queue);
            continue;
        }
        if !sweep_sent && !early_scout_phase {
            if let Some(n) = stealth_noise {
                if (n.x - inf.x).hypot(n.z - inf.z) < 62.0 && mem.ready(inf.id, obs.tick, 45) && !inf.is_fortified() {
                    sweep_sent = true;
                    let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Infantry, n.x, n.z, 8);
                    queue.push_sub(
                        CommandPriority::TacticalMicro, 60, CmdEffect::UnitOrders(vec![inf.id]),
                        PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: vec![inf.id], x: sx, z: sz, shift_queue: false },
                    );
                    continue;
                }
            }
        }
        if let Some((tcx, tcz)) = tank_center {
            if !early_scout_phase && (inf.x - tcx).hypot(inf.z - tcz) > 54.0 && nearest_enemy_combat(obs, inf.x, inf.z, 46.0).is_none() {
                screen_group.push(inf.id);
                continue;
            }
        }
        let near_army = tank_center.is_none_or(|(tcx, tcz)| (inf.x - tcx).hypot(inf.z - tcz) <= 52.0);
        if spotters_used < max_spotters && near_army {
            spotters_used += 1;
            step_spotter(obs, mem, field, inf, home, enemy, tank_center, spotters_used, &mut fortify_batch, queue);
            continue;
        }
        step_screen_unit(obs, mem, field, inf, &mut fortify_batch, &mut screen_group, queue);
    }

    flush_fortify_and_screen(obs, mem, home, enemy, tank_center, fortify_batch, screen_group, queue);
}

fn try_low_hp_retreat(obs: &BotObservation<'_>, mem: &TacticalMemory, inf: ObservedUnit, queue: &mut CmdQueue) -> bool {
    let tank_threatening = nearest_enemy_combat(obs, inf.x, inf.z, 62.0).is_some_and(|(e, _)| e.kind == UnitKind::Tank);
    if inf.hp >= inf.max_hp * 0.52 || inf.is_fortified() || inf.is_fortifying() || tank_threatening || !mem.ready(inf.id, obs.tick, 40) {
        return false;
    }
    let Some((threat, _)) = nearest_enemy_combat(obs, inf.x, inf.z, 22.0) else { return false };
    let d = dir_norm(threat.x, threat.z, inf.x, inf.z);
    let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Infantry, inf.x + d.0 * 16.0, inf.z + d.1 * 16.0, 8);
    queue.push_sub(
        CommandPriority::TacticalMicro, 70, CmdEffect::UnitOrders(vec![inf.id]),
        PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![inf.id], x: rx, z: rz, shift_queue: false },
    );
    true
}

fn step_early_scout(obs: &BotObservation<'_>, mem: &mut TacticalMemory, inf: ObservedUnit, home: (f32, f32), enemy: (f32, f32), queue: &mut CmdQueue) {
    let sector = *mem.inf_sector.entry(inf.id).or_insert_with(|| { let s = mem.next_sector; mem.next_sector += 1; s });
    if !mem.ready(inf.id, obs.tick, if inf.is_moving() { 75 } else { 45 }) {
        return;
    }
    if let Some((threat, _)) = nearest_enemy_combat(obs, inf.x, inf.z, 26.0) {
        send_to_stealth_cover(obs, mem, inf, threat.x, threat.z, true, queue);
        return;
    }
    let wp = pick_scout_waypoint(obs, home, enemy, sector);
    queue.push_sub(
        CommandPriority::ArmyMovement, 110, CmdEffect::UnitOrders(vec![inf.id]),
        PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![inf.id], x: wp.0, z: wp.1, shift_queue: false },
    );
}

#[allow(clippy::too_many_arguments)]
fn step_spotter(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    field: &InfluenceField,
    inf: ObservedUnit,
    home: (f32, f32),
    enemy: (f32, f32),
    tank_center: Option<(f32, f32)>,
    spotter_idx: usize,
    fortify_batch: &mut Vec<u32>,
    queue: &mut CmdQueue,
) {
    let tank_threat = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).map(|e| (e.x - inf.x).hypot(e.z - inf.z)).fold(f32::INFINITY, f32::min);
    let heli_threat = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter).map(|e| (e.x - inf.x).hypot(e.z - inf.z)).fold(f32::INFINITY, f32::min);
    let armor_threat = tank_threat.min(heli_threat);
    let anchor = tank_center.unwrap_or_else(|| safe_staging_point(obs, home, enemy, 0.36));
    let u = dir_norm(anchor.0, anchor.1, enemy.0, enemy.1);
    let threat_here = field.threat_at(inf.x, inf.z);
    let very_close = nearest_enemy_combat(obs, inf.x, inf.z, 10.5).is_some();
    let has_tank_support = obs.my_units.iter().any(|m| m.kind == UnitKind::Tank && (m.x - inf.x).hypot(m.z - inf.z) < 65.0);
    let posture = assess_defense(obs, mem, mem.is_2v2);
    let inf_rush_near = posture.rush_alert && posture.enemy_inf_near >= 2;
    let heli_in_aa = heli_threat <= 34.0;
    let has_support = obs.my_units.iter().any(|m| matches!(m.kind, UnitKind::Tank | UnitKind::Helicopter) && (m.x - inf.x).hypot(m.z - inf.z) < 62.0);

    // Keep HoldFire ON for stealth spotters against Tanks, NEVER against Helicopters or Infantry rushes!
    let want_hf = !heli_in_aa && !inf_rush_near && has_tank_support && (spotter_idx <= 2 || !has_support) && !very_close && (threat_here > 0.4 || tank_threat <= 65.0) && !inf.is_hold_fire();
    let want_open = (very_close || heli_in_aa || inf_rush_near || !has_tank_support || (!has_support && threat_here < 0.08 && tank_threat > 72.0)) && inf.is_hold_fire();
    if mem.ready(inf.id, obs.tick, if heli_in_aa { 18 } else { 36 }) && (want_hf || want_open) {
        queue.push_sub(
            CommandPriority::TacticalMicro, 64, CmdEffect::UnitOrders(vec![inf.id]),
            PlayerCommand::HoldFire { player_id: obs.player_id, unit_ids: vec![inf.id], enable: Some(want_hf) },
        );
    }
    if armor_threat <= 36.0 && !inf.is_fortified() && !inf.is_fortifying() {
        fortify_batch.push(inf.id);
        return;
    }
    if !inf.is_moving() && !inf.is_fortified() && !inf.is_fortifying() && mem.ready(inf.id, obs.tick, 60) {
        if try_garrison_forward(obs, inf, anchor, u, queue) {
            return;
        }
        let inf_ahead = (inf.x - anchor.0) * u.0 + (inf.z - anchor.1) * u.1;
        if inf_ahead < 12.0 && threat_here < 1.5 {
            send_to_stealth_cover(obs, mem, inf, anchor.0 + u.0 * 26.0, anchor.1 + u.1 * 26.0, true, queue);
        } else {
            fortify_batch.push(inf.id);
        }
    }
}

fn step_screen_unit(obs: &BotObservation<'_>, mem: &TacticalMemory, field: &InfluenceField, inf: ObservedUnit, fortify_batch: &mut Vec<u32>, screen_group: &mut Vec<u32>, queue: &mut CmdQueue) {
    let armor_close = nearest_enemy_combat(obs, inf.x, inf.z, 38.0).is_some_and(|(e, _)| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter));
    if !inf.is_fortified() && !inf.is_fortifying() && mem.ready(inf.id, obs.tick, 22) && (armor_close || field.threat_at(inf.x, inf.z) >= 3.2) {
        fortify_batch.push(inf.id);
        return;
    }
    if (!inf.is_fortified() && !inf.is_fortifying()) || (!armor_close && matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn)) {
        screen_group.push(inf.id);
    } else {
        // `AttackEntity` fires Bazookas (`31t`, `68` dmg) WITHOUT unpacking Fortify!
        // Prioritize Helicopters when airborne threats are in AA range; otherwise prioritize Tanks!
        let has_heli = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Helicopter && (e.x - inf.x).hypot(e.z - inf.z) <= 32.0);
        if mem.ready(inf.id, obs.tick, 38) {
            if let Some(tid) = pick_focus_target(obs, inf.x, inf.z, 31.0, !has_heli) {
                queue.push_sub(
                    CommandPriority::TacticalMicro, 75, CmdEffect::UnitOrders(vec![inf.id]),
                    PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: vec![inf.id], target_id: tid, shift_queue: false },
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn flush_fortify_and_screen(obs: &BotObservation<'_>, mem: &TacticalMemory, home: (f32, f32), enemy: (f32, f32), tank_center: Option<(f32, f32)>, fortify_batch: Vec<u32>, screen_group: Vec<u32>, queue: &mut CmdQueue) {
    if !fortify_batch.is_empty() {
        queue.push_sub(
            CommandPriority::CriticalSurvival, 36, CmdEffect::UnitOrders(fortify_batch.clone()),
            PlayerCommand::Fortify { player_id: obs.player_id, unit_ids: fortify_batch, enable: Some(true), shift_queue: false },
        );
    }
    if !screen_group.is_empty() && obs.tick.saturating_sub(mem.last_inf_group_tick) >= if mem.mode == StrategicMode::Defend { 32 } else { 60 } {
        let anchor = tank_center.unwrap_or_else(|| safe_staging_point(obs, home, enemy, 0.28));
        let (tx, tz) = if mem.mode == StrategicMode::Defend {
            defense_anchor(obs, mem)
        } else {
            let d = dir_norm(anchor.0, anchor.1, enemy.0, enemy.1);
            (anchor.0 + d.0 * 14.0, anchor.1 + d.1 * 14.0)
        };
        let (gx, gz) = obs.find_nearest_fair_passable(UnitKind::Infantry, tx, tz, 10);
        queue.push_sub(
            CommandPriority::ArmyMovement, 105, CmdEffect::InfGroupMove(screen_group.clone()),
            PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: screen_group, x: gx, z: gz, shift_queue: false },
        );
    }
}

fn eject_burning_garrisons(obs: &BotObservation<'_>, mem: &TacticalMemory, queue: &mut CmdQueue) {
    let base_threat = super::defense::threatened_building_enemy(obs);
    for b in &obs.civilian_buildings {
        if b.team != obs.team_id || b.garrison_count == 0 {
            continue;
        }
        let burning = b.hp < b.max_hp * 0.34;
        // Release remote garrisoned squads when our base is under attack elsewhere (fixes `g8` base-loss bug!).
        let needed_home = mem.mode == StrategicMode::Defend
            && base_threat.is_some_and(|(ex, ez)| (b.x - ex).hypot(b.z - ez) > 34.0)
            && obs.enemy_units.iter().all(|e| e.kind == UnitKind::Engineer || (e.x - b.x).hypot(e.z - b.z) > 30.0);
        if burning || needed_home {
            queue.push_sub(CommandPriority::CriticalSurvival, 15, CmdEffect::None, PlayerCommand::Ungarrison { player_id: obs.player_id, building_id: b.id });
        }
    }
}

/// Buildings no longer hide garrisons, so keep garrisoned soldiers firing freely while spotting.
fn manage_garrisoned_hold_fire(obs: &BotObservation<'_>, mem: &TacticalMemory, infs: &[ObservedUnit], queue: &mut CmdQueue) -> usize {
    let mut count = 0usize;
    for inf in infs {
        if !inf.is_garrisoned() {
            continue;
        }
        count += 1;
        if inf.is_hold_fire() && mem.ready(inf.id, obs.tick, 24) {
            queue.push_sub(
                CommandPriority::TacticalMicro, 62, CmdEffect::UnitOrders(vec![inf.id]),
                PlayerCommand::HoldFire { player_id: obs.player_id, unit_ids: vec![inf.id], enable: Some(false) },
            );
        }
    }
    count
}

#[inline]
fn is_garrisonable_civ(obs: &BotObservation<'_>, b: &ObservedBuilding, team_id: u8) -> bool {
    let has_tanks = obs.my_units.iter().any(|u| u.kind == UnitKind::Tank);
    let cap = if has_tanks { 6 } else { 3 };
    b.kind.is_civilian() && (b.team == NEUTRAL_ID || b.team == team_id) && b.hp > b.max_hp * 0.45 && b.garrison_count < cap
}

fn try_garrison_forward(obs: &BotObservation<'_>, inf: ObservedUnit, anchor: (f32, f32), dir: (f32, f32), queue: &mut CmdQueue) -> bool {
    let Some(bldg) = obs.civilian_buildings.iter()
        .filter(|b| is_garrisonable_civ(obs, b, obs.team_id))
        .filter(|b| {
            let fwd = (b.x - anchor.0) * dir.0 + (b.z - anchor.1) * dir.1;
            (b.x - inf.x).hypot(b.z - inf.z) < 46.0 && (-2.0..=46.0).contains(&fwd)
        })
        .min_by(|a, b| {
            let score = |x: &ObservedBuilding| (x.x - inf.x).hypot(x.z - inf.z) - ((x.x - anchor.0) * dir.0 + (x.z - anchor.1) * dir.1) * 0.35;
            score(a).total_cmp(&score(b))
        })
    else { return false };
    queue.push_sub(
        CommandPriority::TacticalMicro, 70, CmdEffect::UnitOrders(vec![inf.id]),
        PlayerCommand::Garrison { player_id: obs.player_id, unit_ids: vec![inf.id], building_id: bldg.id, shift_queue: false },
    );
    true
}

fn send_to_stealth_cover(obs: &BotObservation<'_>, mem: &TacticalMemory, inf: ObservedUnit, tx: f32, tz: f32, hold_fire: bool, queue: &mut CmdQueue) {
    let Some(cover) = crate::geo::find_nearest_stealth_cover(obs, tx, tz, 20.0) else {
        let (fx, fz) = obs.find_nearest_fair_passable(UnitKind::Infantry, tx, tz, 8);
        if (fx - inf.x).hypot(fz - inf.z) > 6.0 {
            queue.push_sub(CommandPriority::ArmyMovement, 108, CmdEffect::UnitOrders(vec![inf.id]), PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![inf.id], x: fx, z: fz, shift_queue: false });
        }
        return;
    };
    match cover {
        StealthCover::CivilianBuilding { id, .. } => {
            // Walk ALL the way into the Civilian Building instead of fortifying in the open!
            if obs.civilian_buildings.iter().any(|b| b.id == id && is_garrisonable_civ(obs, b, obs.team_id)) {
                queue.push_sub(CommandPriority::TacticalMicro, 72, CmdEffect::UnitOrders(vec![inf.id]), PlayerCommand::Garrison { player_id: obs.player_id, unit_ids: vec![inf.id], building_id: id, shift_queue: false });
            }
        }
        StealthCover::Forest(fx, fz) | StealthCover::Crops(fx, fz) => {
            if (fx - inf.x).hypot(fz - inf.z) < 3.5 {
                if hold_fire && !inf.is_hold_fire() && mem.ready(inf.id, obs.tick, 30) {
                    queue.push_sub(CommandPriority::TacticalMicro, 72, CmdEffect::UnitOrders(vec![inf.id]), PlayerCommand::HoldFire { player_id: obs.player_id, unit_ids: vec![inf.id], enable: Some(true) });
                } else if !inf.is_fortified() && !inf.is_fortifying() && mem.ready(inf.id, obs.tick, 30) {
                    queue.push_sub(CommandPriority::TacticalMicro, 74, CmdEffect::UnitOrders(vec![inf.id]), PlayerCommand::Fortify { player_id: obs.player_id, unit_ids: vec![inf.id], enable: Some(true), shift_queue: false });
                }
            } else {
                queue.push_sub(CommandPriority::ArmyMovement, 108, CmdEffect::UnitOrders(vec![inf.id]), PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![inf.id], x: fx, z: fz, shift_queue: false });
            }
        }
    }
}
