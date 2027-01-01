//! Tank armor micro driven by `field::InfluenceField` & `nok_nc` overkill prevention:
//! - Short-range reverse gear (`<= 10.8t`, known hull facing `dot >= 0.78`, `0.65x` front armor).
//! - Noise- and high-ground-aware Factory dock repair (`52t` buffer prevents 180° pivots!).
//! - Anti-flank `facing_rad` from `field.threat_facing_from` (counters `exp:flanker`!).
//! - Engaged Tanks NEVER get popped into `flank_wing`, NEVER spin home, and use `nok_nc` focus fire!
//! - Normalized `alpine_village` bridge staging (fixes diagonal `signum()` snap!).

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::cmd::{CmdEffect, CmdQueue};
use super::field::{assign_no_overkill_targets, dir_norm, InfluenceField};
use super::genes::Params;
use super::intel::{nearest_enemy_combat, safe_staging_point};
use super::memory::{StrategicMode, TacticalMemory, TankRole};

/// Coordinates all live, non-docked Tanks.
pub fn micro_tanks(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    params: &Params,
    queue: &mut CmdQueue,
) {
    let has_fac = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);

    let (engaged, mut main_line, mut flank_wing) = triage_tanks(obs, mem, field, params, has_fac, queue);
    rebalance_flank_wing(obs, mem, field, params, &engaged, &mut main_line, &mut flank_wing);

    let engaged_ids: Vec<u32> = engaged.iter().map(|t| t.id).collect();
    if micro_engaged_tanks(obs, mem, &engaged, enemy, queue) {
        // Only hold engaged Tanks; still launch unengaged reinforcements & flank_wing!
    }
    let unengaged_main: Vec<u32> = main_line.into_iter().filter(|id| !engaged_ids.contains(id)).collect();
    move_tank_groups(obs, mem, field, home, enemy, &engaged, unengaged_main, flank_wing, queue);
}

/// Handles docking, safe reverse gear, and partitions Tanks strictly (engaged NEVER in `flank_wing`).
fn triage_tanks(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    field: &InfluenceField,
    params: &Params,
    has_fac: bool,
    queue: &mut CmdQueue,
) -> (Vec<ObservedUnit>, Vec<u32>, Vec<u32>) {
    let tick = obs.tick;
    let mut engaged = Vec::new();
    let mut main_line = Vec::new();
    let mut flank_wing = Vec::new();

    for tank in obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).copied() {
        if mem.docking_tanks.contains_key(&tank.id) {
            continue;
        }
        let hp_frac = tank.hp / tank.max_hp.max(1.0);
        let close_threat = nearest_enemy_combat(obs, tank.x, tank.z, 60.0).is_some();
        let vis_engaged = nearest_enemy_combat(obs, tank.x, tank.z, 62.0).is_some();
        let under_threat = vis_engaged || field.threat_at(tank.x, tank.z) > 4.2;

        if has_fac && hp_frac < params.tank_dock_hp && (!close_threat || hp_frac < 0.25) && mem.ready(tank.id, tick, 36) {
            queue.push_sub(
                CommandPriority::CriticalSurvival, 20, CmdEffect::TankDock(tank.id),
                PlayerCommand::RepairAtBuilding { player_id: obs.player_id, unit_ids: vec![tank.id], building_id: 0, shift_queue: false },
            );
            continue;
        }
        let rev_cd = if mem.tank_roles.get(&tank.id) == Some(&TankRole::Reverse) && tank.is_moving() { 68 } else { 40 };
        if hp_frac < params.tank_reverse_hp && mem.ready(tank.id, tick, rev_cd) {
            if let Some((fx, fz)) = field.threat_facing_from(tank.x, tank.z, 66.0) {
                if let Some((rx, rz)) = compute_reverse_waypoint(obs, mem, &tank, tank.x + fx * 30.0, tank.z + fz * 30.0) {
                    queue.push_sub(
                        CommandPriority::CriticalSurvival, 25, CmdEffect::TankOrders(vec![tank.id], Some(TankRole::Reverse)),
                        PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![tank.id], x: rx, z: rz, shift_queue: false },
                    );
                    continue;
                }
            }
        }
        if under_threat {
            engaged.push(tank);
        }
        let was_flank = matches!(mem.tank_roles.get(&tank.id), Some(TankRole::FlankLeft | TankRole::FlankRight));
        if was_flank && !under_threat && matches!(mem.mode, StrategicMode::Stage | StrategicMode::Push | StrategicMode::AllIn) {
            flank_wing.push(tank.id);
        } else {
            main_line.push(tank.id);
        }
    }
    (engaged, main_line, flank_wing)
}

/// Assigns flank / undefended oil-raid wings strictly from UNENGAGED Tanks using `InfluenceField` safety.
fn rebalance_flank_wing(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    field: &InfluenceField,
    params: &Params,
    engaged: &[ObservedUnit],
    main_line: &mut Vec<u32>,
    flank_wing: &mut Vec<u32>,
) {
    let total_mobile = main_line.len() + flank_wing.len();
    let undefended_oil = obs.oil_derricks.iter().any(|d| d.team != obs.team_id && d.team < obs.team_count && field.threat_at(d.x, d.z) < 1.5);
    let min_for_flank = if mem.mode == StrategicMode::AllIn { 8 } else { 11 };
    let finishing = super::defense::pick_finish_target(obs, mem).is_some();
    let want_flank = if finishing {
        0
    } else if matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) && total_mobile >= min_for_flank && obs.map_width >= 256 && params.flank_share > 0.05 {
        ((total_mobile as f32) * params.flank_share).round().clamp(2.0, (total_mobile / 2) as f32) as usize
    } else if undefended_oil && matches!(mem.mode, StrategicMode::Stage | StrategicMode::Push) && total_mobile >= 8 && engaged.len() < 3 {
        2
    } else {
        0
    };
    while flank_wing.len() < want_flank {
        if let Some(pos) = main_line.iter().rposition(|id| !engaged.iter().any(|t| t.id == *id)) {
            flank_wing.push(main_line.remove(pos));
        } else {
            break;
        }
    }
    if want_flank == 0 && !flank_wing.is_empty() {
        main_line.extend(flank_wing.drain(..));
    }
}

/// Handles `LOF_BLOCKED` concave spread (independent of focus-fire cooldown!) and `nok_nc` focus-fire.
fn micro_engaged_tanks(obs: &BotObservation<'_>, mem: &TacticalMemory, engaged: &[ObservedUnit], enemy: (f32, f32), queue: &mut CmdQueue) -> bool {
    if engaged.is_empty() {
        return false;
    }
    let blocked: Vec<ObservedUnit> = engaged.iter().filter(|t| t.is_lof_blocked()).copied().collect();
    let mut sidestepped = Vec::new();
    if !blocked.is_empty() && obs.tick.saturating_sub(mem.last_tank_group_tick) >= 20 {
        let cx = engaged.iter().map(|t| t.x).sum::<f32>() / engaged.len() as f32;
        let cz = engaged.iter().map(|t| t.z).sum::<f32>() / engaged.len() as f32;
        let aim = nearest_enemy_combat(obs, cx, cz, 56.0).map_or(enemy, |(e, _)| (e.x, e.z));
        let (dx, dz) = dir_norm(cx, cz, aim.0, aim.1);
        let (px, pz) = (-dz, dx);
        for (i, bt) in blocked.iter().take(4).enumerate() {
            let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Tank, bt.x + px * sign * 7.5, bt.z + pz * sign * 7.5, 7);
            queue.push_sub(
                CommandPriority::TacticalMicro, 46, CmdEffect::TankOrders(vec![bt.id], None),
                PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![bt.id], x: sx, z: sz, shift_queue: false },
            );
            sidestepped.push(bt.id);
        }
    }
    if obs.tick.saturating_sub(mem.last_focus_tick) < 42 {
        return false;
    }
    let shooters: Vec<ObservedUnit> = engaged.iter().copied().filter(|t| !sidestepped.contains(&t.id)).collect();
    if shooters.is_empty() {
        return false;
    }
    let groups = assign_no_overkill_targets(obs, &shooters, true, 60.0);
    for (tid, ids) in groups.into_iter().take(3) {
        queue.push_sub(
            CommandPriority::TacticalMicro, 50, CmdEffect::TankFocus(ids.clone()),
            PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: ids, target_id: tid, shift_queue: false },
        );
    }
    false
}

/// Moves unengaged main-line reinforcements and independent flank/oil-raid wings using `InfluenceField`.
#[allow(clippy::too_many_arguments)]
fn move_tank_groups(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    field: &InfluenceField,
    home: (f32, f32),
    enemy: (f32, f32),
    engaged: &[ObservedUnit],
    unengaged_main: Vec<u32>,
    flank_wing: Vec<u32>,
    queue: &mut CmdQueue,
) {
    if obs.tick.saturating_sub(mem.last_tank_group_tick) < 52 {
        return;
    }
    if !unengaged_main.is_empty() {
        let finish_tgt = super::defense::pick_finish_target(obs, mem);
        if let Some((bid, bx, bz)) = finish_tgt {
            let role = TankRole::MainLine;
            if bid != 0 {
                queue.push_sub(
                    CommandPriority::ArmyMovement, 92, CmdEffect::TankGroupMove(unengaged_main.clone(), Some(role)),
                    PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: unengaged_main, target_id: bid, shift_queue: false },
                );
            } else {
                let p = obs.find_nearest_fair_passable(UnitKind::Tank, bx, bz, 10);
                queue.push_sub(
                    CommandPriority::ArmyMovement, 92, CmdEffect::TankGroupMove(unengaged_main.clone(), Some(role)),
                    PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: unengaged_main, x: p.0, z: p.1, shift_queue: false },
                );
            }
            return;
        }
        let mcx = average_pos(obs, &unengaged_main).unwrap_or(home);
        let (mut tx, mut tz, is_bridge) = pick_main_line_target(obs, mem, home, mcx, enemy);
        // Anti-flanker reflex: if an off-axis Tank flanker threatens home/side, intercept with reinforcements!
        let axis = dir_norm(home.0, home.1, enemy.0, enemy.1);
        if let Some(fp) = field.off_axis_flanker(mcx.0, mcx.1, axis, 76.0) {
            let p = obs.find_nearest_fair_passable(UnitKind::Tank, fp.0, fp.1, 8);
            tx = p.0;
            tz = p.1;
        } else if !engaged.is_empty() {
            // Reinforce right behind our engaged vanguard (facing the threat!).
            let ecx = engaged.iter().map(|t| t.x).sum::<f32>() / engaged.len() as f32;
            let ecz = engaged.iter().map(|t| t.z).sum::<f32>() / engaged.len() as f32;
            let d = dir_norm(ecx, ecz, home.0, home.1);
            let rp = obs.find_nearest_fair_passable(UnitKind::Tank, ecx + d.0 * 6.5, ecz + d.1 * 6.5, 8);
            tx = rp.0;
            tz = rp.1;
        }
        // Combined-arms leash: pause briefly on unengaged advances (INCLUDING bridges!) so spotters reveal first!
        let spotter_wait = engaged.is_empty() && matches!(mem.mode, StrategicMode::Push) && nearest_enemy_combat(obs, mcx.0, mcx.1, 60.0).is_none() && {
            let u = dir_norm(mcx.0, mcx.1, enemy.0, enemy.1);
            let mut ahead: Vec<f32> = obs.my_units.iter()
                .filter(|x| x.kind == UnitKind::Infantry && !x.is_garrisoned() && !x.is_docked() && (x.x - mcx.0).hypot(x.z - mcx.1) < 36.0)
                .map(|x| (x.x - mcx.0) * u.0 + (x.z - mcx.1) * u.1).collect();
            ahead.sort_by(|a, b| b.total_cmp(a));
            ahead.len() >= 2 && ahead[0] < -4.0
        };
        if !spotter_wait {
            let role = if mem.mode == StrategicMode::Defend { TankRole::Defend } else { TankRole::MainLine };
            if is_bridge && engaged.is_empty() {
                queue.push_sub(
                    CommandPriority::ArmyMovement, 95, CmdEffect::TankGroupMove(unengaged_main.clone(), Some(role)),
                    PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: unengaged_main, x: tx, z: tz, shift_queue: false },
                );
            } else {
                // Aim front armor (`0.65x`) toward dominant threat from DESTINATION `(tx, tz)`!
                let (fx, fz) = field.threat_facing_from(tx, tz, 68.0).unwrap_or_else(|| dir_norm(tx, tz, enemy.0, enemy.1));
                let facing = fz.atan2(fx);
                queue.push_sub(
                    CommandPriority::ArmyMovement, 95, CmdEffect::TankGroupMove(unengaged_main.clone(), Some(role)),
                    PlayerCommand::FormationMove { player_id: obs.player_id, unit_ids: unengaged_main, center_x: tx, center_z: tz, facing_rad: facing, spacing: 6.0, shift_queue: false },
                );
            }
        }
    }
    if !flank_wing.is_empty() {
        let fc = average_pos(obs, &flank_wing).unwrap_or(home);
        let target = pick_flank_target(obs, field, enemy);
        let wp = crate::geo::flank_waypoint(obs, fc.0, fc.1, target.0, target.1, mem.flank_sign, 0.78, 42.0);
        let dest = if (fc.0 - wp.0).hypot(fc.1 - wp.1) < 24.0 || (fc.0 - target.0).hypot(fc.1 - target.1) < 52.0 { target } else { wp };
        let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Tank, dest.0, dest.1, 10);
        let (fx, fz) = field.threat_facing_from(dx, dz, 64.0).unwrap_or_else(|| dir_norm(dx, dz, target.0, target.1));
        let role = if mem.flank_sign >= 0.0 { TankRole::FlankLeft } else { TankRole::FlankRight };
        queue.push_sub(
            CommandPriority::ArmyMovement, 98, CmdEffect::TankGroupMove(flank_wing.clone(), Some(role)),
            PlayerCommand::FormationMove { player_id: obs.player_id, unit_ids: flank_wing, center_x: dx, center_z: dz, facing_rad: fz.atan2(fx), spacing: 5.5, shift_queue: false },
        );
    }
}

fn compute_reverse_waypoint(obs: &BotObservation<'_>, mem: &TacticalMemory, tank: &ObservedUnit, threat_x: f32, threat_z: f32) -> Option<(f32, f32)> {
    let (ux, uz) = dir_norm(tank.x, tank.z, threat_x, threat_z);
    let &(fx, fz) = mem.tank_facing.get(&tank.id)?;
    if fx * ux + fz * uz < 0.78 {
        return None;
    }
    let (bx, bz) = (-ux, -uz);
    let (rx, rz) = crate::geo::clamp_map(obs, tank.x + bx * 9.5, tank.z + bz * 9.5, 4.0);
    let safe = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 3);
    let (ddx, ddz) = (safe.0 - tank.x, safe.1 - tank.z);
    let dd = ddx.hypot(ddz);
    if dd < 2.5 || (ddx * bx + ddz * bz) / dd < 0.84 {
        return None;
    }
    Some(if dd > 10.8 { (tank.x + (ddx / dd) * 10.0, tank.z + (ddz / dd) * 10.0) } else { safe })
}

fn pick_main_line_target(obs: &BotObservation<'_>, mem: &TacticalMemory, home: (f32, f32), army: (f32, f32), enemy: (f32, f32)) -> (f32, f32, bool) {
    match mem.mode {
        StrategicMode::Defend => {
            if let Some((e, _)) = nearest_enemy_combat(obs, home.0, home.1, 68.0) {
                let p = obs.find_nearest_fair_passable(UnitKind::Tank, e.x, e.z, 10);
                (p.0, p.1, false)
            } else {
                let p = safe_staging_point(obs, home, enemy, 0.22);
                (p.0, p.1, false)
            }
        }
        StrategicMode::Push | StrategicMode::AllIn => {
            let raw = super::defense::pick_production_target(obs, mem, army, false)
                .map(|(_, x, z)| (x, z))
                .or_else(|| obs.oil_derricks.iter().filter(|d| d.team != obs.team_id)
                    .min_by(|a, b| (a.x - army.0).hypot(a.z - army.1).total_cmp(&(b.x - army.0).hypot(b.z - army.1)))
                    .map(|d| (d.x, d.z)))
                .unwrap_or(enemy);
            if let Some(bridge) = crate::geo::nearest_bridge_between(obs, army.0, army.1, raw.0, raw.1) {
                let axis = dir_norm(home.0, home.1, enemy.0, enemy.1);
                let army_s = (army.0 - bridge.0) * axis.0 + (army.1 - bridge.1) * axis.1;
                let raw_s = (raw.0 - bridge.0) * axis.0 + (raw.1 - bridge.1) * axis.1;
                if army_s < -8.0 && raw_s > 8.0 && (bridge.0 - army.0).hypot(bridge.1 - army.1) > 14.0 {
                    let p = obs.find_nearest_fair_passable(UnitKind::Tank, bridge.0, bridge.1, 6);
                    return (p.0, p.1, true);
                }
            }
            let p = obs.find_nearest_fair_passable(UnitKind::Tank, raw.0, raw.1, 10);
            (p.0, p.1, false)
        }
        _ => {
            let my_t = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
            let stage_frac = if my_t >= 5 { 0.50 } else if my_t >= 3 { 0.44 } else { 0.36 };
            let raw = safe_staging_point(obs, home, enemy, stage_frac);
            if let Some(bridge) = crate::geo::nearest_bridge_between(obs, home.0, home.1, enemy.0, enemy.1) {
                let to_home = dir_norm(bridge.0, bridge.1, home.0, home.1);
                let axis = (-to_home.0, -to_home.1);
                let raw_s = (raw.0 - bridge.0) * axis.0 + (raw.1 - bridge.1) * axis.1;
                if raw_s > -6.0 {
                    // Hold cleanly on our home bank using normalized vector (fixes `signum()` diagonal snap!).
                    let p = obs.find_nearest_fair_passable(UnitKind::Tank, bridge.0 + to_home.0 * 10.0, bridge.1 + to_home.1 * 10.0, 8);
                    return (p.0, p.1, false);
                }
            }
            (raw.0, raw.1, false)
        }
    }
}

fn pick_flank_target(obs: &BotObservation<'_>, field: &InfluenceField, enemy: (f32, f32)) -> (f32, f32) {
    obs.oil_derricks.iter()
        .filter(|d| d.team != obs.team_id && d.team < obs.team_count)
        .min_by(|a, b| {
            let score = |d: &crate::observe::ObservedBuilding| field.threat_at(d.x, d.z) * 18.0 - (d.x - enemy.0).hypot(d.z - enemy.1) * 0.2;
            score(a).total_cmp(&score(b))
        })
        .map_or(enemy, |d| (d.x, d.z))
}

fn average_pos(obs: &BotObservation<'_>, ids: &[u32]) -> Option<(f32, f32)> {
    let (mut sx, mut sz, mut n) = (0.0_f32, 0.0_f32, 0usize);
    for u in &obs.my_units {
        if ids.contains(&u.id) { sx += u.x; sz += u.z; n += 1; }
    }
    (n > 0).then(|| (sx / n as f32, sz / n as f32))
}
