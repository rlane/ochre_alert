//! Tank armor micro tuned for `ai3`:
//! - Short-range **reverse gear** (`<= 11.2t` behind hull keeps `0.65x` front armor forward!).
//! - Factory **dock repair** (`50 HP/s` at `25%` cost back to `100%` HP).
//! - Anti-`LOF_BLOCKED` concave spacing via `FormationMove` (`spacing = 4.6`).
//! - Multi-axis **flanking wings** using `crate::geo::flank_waypoint` to punish `1.15x/1.65x` side/rear armor.
//! - High-ground staging (`best_tank_ground`) and bridge crossing (`nearest_bridge_between`).

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::cmd::{CmdEffect, CmdQueue};
use super::genes::Params;
use super::intel::{nearest_enemy_combat, pick_focus_target, safe_staging_point};
use super::memory::{StrategicMode, TacticalMemory, TankRole};

/// Coordinates all live, non-docked Tanks.
pub fn micro_tanks(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    params: &Params,
    queue: &mut CmdQueue,
) {
    let tick = obs.tick;
    let has_fac = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());

    let tanks: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .copied()
        .collect();
    if tanks.is_empty() {
        return;
    }

    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);

    let mut main_line_tanks: Vec<ObservedUnit> = Vec::new();
    let mut main_line: Vec<u32> = Vec::new();
    let mut flank_wing: Vec<u32> = Vec::new();
    let mut engaged_tanks: Vec<ObservedUnit> = Vec::new();

    for tank in tanks {
        let hp_frac = tank.hp / tank.max_hp.max(1.0);

        // Skip Tanks already en route to Factory dock repair (unless nearly full).
        if mem.docking_tanks.contains_key(&tank.id) {
            continue;
        }

        // 1. Factory dock repair for critically damaged Tanks (`50 HP/s` at 25% cost!).
        // NEVER pivot 180° to drive home while inside `48t` Tank cannon range (`1.65x` rear armor!).
        // Always reverse `<= 9.5t` out of range first, then dock safely.
        if has_fac && hp_frac < params.tank_dock_hp && mem.ready(tank.id, tick, 44) {
            let under_cannon_fire = nearest_enemy_combat(obs, tank.x, tank.z, 52.0).is_some();
            if !under_cannon_fire {
                queue.push_sub(
                    CommandPriority::CriticalSurvival,
                    20,
                    CmdEffect::TankDock(tank.id),
                    PlayerCommand::RepairAtBuilding {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        building_id: 0,
                        shift_queue: false,
                    },
                );
                continue;
            }
        }

        // 2. Short-range REVERSE GEAR (`<= 10.5t` strictly behind hull!).
        // Only issue Move when the threat lies inside our forward arc (`dot > 0.71` ~ 45°), matching
        // `rts-sim/src/sim/steering/motion.rs` (`goal_reverse_error < 0.78`) so the Tank REVERSES
        // at 40% speed keeping 0.65x front armor forward instead of spinning 180° to expose 1.65x rear!
        let rev_cd = if mem.tank_roles.get(&tank.id) == Some(&TankRole::Reverse) && tank.is_moving() {
            70
        } else {
            42
        };
        if hp_frac < params.tank_reverse_hp && mem.ready(tank.id, tick, rev_cd) {
            let threats: Vec<ObservedUnit> = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind != UnitKind::Engineer && (e.x - tank.x).hypot(e.z - tank.z) <= 52.0)
                .copied()
                .collect();
            if !threats.is_empty() {
                let tx = threats.iter().map(|t| t.x).sum::<f32>() / threats.len() as f32;
                let tz = threats.iter().map(|t| t.z).sum::<f32>() / threats.len() as f32;
                if let Some((rx, rz)) = compute_reverse_waypoint(obs, mem, &tank, tx, tz) {
                    queue.push_sub(
                        CommandPriority::CriticalSurvival,
                        25,
                        CmdEffect::TankOrders(vec![tank.id], Some(TankRole::Reverse), None),
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![tank.id],
                            x: rx,
                            z: rz,
                            shift_queue: false,
                        },
                    );
                    continue;
                }
            }
        }

        // Track Tanks currently in cannon range for focus-fire / anti-LOF_BLOCKED micro.
        if nearest_enemy_combat(obs, tank.x, tank.z, 49.0).is_some() {
            engaged_tanks.push(tank);
        }

        // Partition healthy mobile Tanks into main line vs flanking wing during pushes.
        let existing_flank = matches!(
            mem.tank_roles.get(&tank.id),
            Some(TankRole::FlankLeft | TankRole::FlankRight)
        );
        if existing_flank && matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) {
            flank_wing.push(tank.id);
        } else {
            main_line_tanks.push(tank);
            main_line.push(tank.id);
        }
    }

    // Rebalance flanking wing only on spacious maps with >= 8 mobile Tanks (avoid defeat-in-detail!).
    let total_mobile = main_line.len() + flank_wing.len();
    let want_flank = if matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn)
        && total_mobile >= 8
        && obs.map_width >= 256
        && params.flank_share > 0.05
    {
        ((total_mobile as f32) * params.flank_share)
            .round()
            .clamp(2.0, (total_mobile / 2) as f32) as usize
    } else {
        0
    };
    while flank_wing.len() < want_flank {
        if let Some(id) = main_line.pop() {
            flank_wing.push(id);
        } else {
            break;
        }
    }
    if want_flank == 0 && !flank_wing.is_empty() {
        main_line.extend(flank_wing.drain(..));
    }

    // 3. Dedicated focus-fire cadence (`>= 24` ticks) independent of FormationMove!
    if engaged_tanks.len() >= 2 && tick.saturating_sub(mem.last_focus_tick) >= 24 {
        let cx = engaged_tanks.iter().map(|t| t.x).sum::<f32>() / engaged_tanks.len() as f32;
        let cz = engaged_tanks.iter().map(|t| t.z).sum::<f32>() / engaged_tanks.len() as f32;
        let blocked_cnt = engaged_tanks.iter().filter(|t| t.is_lof_blocked()).count();
        if blocked_cnt >= 2 && tick.saturating_sub(mem.last_tank_group_tick) >= 48 {
            let aim = pick_focus_target(obs, cx, cz, 52.0, true)
                .and_then(|tid| obs.enemy_units.iter().find(|e| e.id == tid))
                .map_or(enemy, |e| (e.x, e.z));
            let facing = (aim.1 - cz).atan2(aim.0 - cx);
            let ids: Vec<u32> = engaged_tanks.iter().map(|t| t.id).collect();
            let (fx, fz) = obs.find_nearest_fair_passable(UnitKind::Tank, cx, cz, 8);
            mem.last_tank_group_tick = tick;
            mem.last_focus_tick = tick;
            queue.push_sub(
                CommandPriority::TacticalMicro,
                48,
                CmdEffect::TankOrders(ids.clone(), Some(TankRole::MainLine), Some(aim)),
                PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: ids,
                    center_x: fx,
                    center_z: fz,
                    facing_rad: facing,
                    spacing: 4.5,
                    shift_queue: false,
                },
            );
            return;
        }
        if let Some(tid) = pick_focus_target(obs, cx, cz, 48.0, true) {
            let ids: Vec<u32> = engaged_tanks.iter().map(|t| t.id).collect();
            mem.last_focus_tick = tick;
            queue.push_sub(
                CommandPriority::TacticalMicro,
                50,
                CmdEffect::TankOrders(ids.clone(), None, None),
                PlayerCommand::AttackEntity {
                    player_id: obs.player_id,
                    unit_ids: ids,
                    target_id: tid,
                    shift_queue: false,
                },
            );
        }
    }

    // 4. Move main line & flank wing ONLY when needed — never rotate engaged Tanks into side shots!
    if tick.saturating_sub(mem.last_tank_group_tick) < 55 {
        return;
    }

    if !main_line.is_empty() {
        let cx = average_pos(obs, &main_line).unwrap_or(home);
        let (tx, tz, is_bridge_approach) = pick_main_line_target(obs, mem, home, cx, enemy);
        // When Tanks are actively engaged in cannon range, hold front armor forward and let focus-fire work!
        let hold_to_shoot = engaged_tanks.len() >= 2
            || (engaged_tanks.len() >= 1 && (cx.0 - tx).hypot(cx.1 - tz) < 28.0);
        if hold_to_shoot {
            return;
        }
        // Combined-arms leash: keep Tanks synced with our nearest mobile spotter group (never average
        // in garrisoned/home defenders far behind!). Only pause briefly so spotters reveal enemies first.
        if matches!(mem.mode, StrategicMode::Push) && !is_bridge_approach && nearest_enemy_combat(obs, cx.0, cx.1, 46.0).is_none() {
            let d_to_e_x = enemy.0 - cx.0;
            let d_to_e_z = enemy.1 - cx.1;
            let d_len = d_to_e_x.hypot(d_to_e_z).max(1.0);
            let (ux, uz) = (d_to_e_x / d_len, d_to_e_z / d_len);
            let mut nearby_ahead: Vec<f32> = obs
                .my_units
                .iter()
                .filter(|u| u.kind == UnitKind::Infantry && !u.is_garrisoned() && !u.is_docked())
                .filter(|u| (u.x - cx.0).hypot(u.z - cx.1) < 34.0)
                .map(|u| (u.x - cx.0) * ux + (u.z - cx.1) * uz)
                .collect();
            if nearby_ahead.len() >= 2 {
                nearby_ahead.sort_by(|a, b| b.total_cmp(a));
                let lead_spotter = nearby_ahead[0];
                if lead_spotter < -4.0 {
                    return;
                }
            }
        }
        mem.last_tank_group_tick = tick;
        if is_bridge_approach {
            // Single-file AttackMove through river bridges so Tanks don't jam sideways against water/forest!
            queue.push_sub(
                CommandPriority::ArmyMovement,
                95,
                CmdEffect::TankOrders(main_line.clone(), Some(TankRole::MainLine), Some((tx, tz))),
                PlayerCommand::AttackMove {
                    player_id: obs.player_id,
                    unit_ids: main_line,
                    x: tx,
                    z: tz,
                    shift_queue: false,
                },
            );
        } else {
            // ALWAYS square front armor (`0.65x`) toward nearest visible threat centroid instead of destination!
            let face_pt = nearest_enemy_combat(obs, cx.0, cx.1, 66.0)
                .map_or((tx, tz), |(e, _)| (e.x, e.z));
            let facing = (face_pt.1 - cx.1).atan2(face_pt.0 - cx.0);
            let role = if mem.mode == StrategicMode::Defend {
                TankRole::Defend
            } else {
                TankRole::MainLine
            };
            queue.push_sub(
                CommandPriority::ArmyMovement,
                95,
                CmdEffect::TankOrders(main_line.clone(), Some(role), Some((tx, tz))),
                PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: main_line,
                    center_x: tx,
                    center_z: tz,
                    facing_rad: facing,
                    spacing: 4.6,
                    shift_queue: false,
                },
            );
        }
    }
    let _ = main_line_tanks;

    if !flank_wing.is_empty() {
        let fcenter = average_pos(obs, &flank_wing).unwrap_or(home);
        let target = pick_flank_target(obs, enemy);
        let wp = crate::geo::flank_waypoint(
            obs,
            fcenter.0,
            fcenter.1,
            target.0,
            target.1,
            mem.flank_sign,
            0.78,
            42.0,
        );
        // Once close to the flank angle, pivot directly onto the exposed enemy flank/derrick/base!
        let dist_wp = (fcenter.0 - wp.0).hypot(fcenter.1 - wp.1);
        let dest = if dist_wp < 24.0 || (fcenter.0 - target.0).hypot(fcenter.1 - target.1) < 52.0 {
            target
        } else {
            wp
        };
        let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Tank, dest.0, dest.1, 10);
        let face_pt = nearest_enemy_combat(obs, fcenter.0, fcenter.1, 60.0)
            .map_or(target, |(e, _)| (e.x, e.z));
        let facing = (face_pt.1 - fcenter.1).atan2(face_pt.0 - fcenter.0);
        let role = if mem.flank_sign >= 0.0 {
            TankRole::FlankLeft
        } else {
            TankRole::FlankRight
        };
        queue.push_sub(
            CommandPriority::ArmyMovement,
            98,
            CmdEffect::TankOrders(flank_wing.clone(), Some(role), Some(target)),
            PlayerCommand::FormationMove {
                player_id: obs.player_id,
                unit_ids: flank_wing,
                center_x: dx,
                center_z: dz,
                facing_rad: facing,
                spacing: 4.5,
                shift_queue: false,
            },
        );
    }
}

/// Computes a short-range reverse waypoint (`<= 10.5t`) ONLY when the threat lies within the
/// Tank's forward reverse-gear cone (`goal_reverse_error < 0.78`, `dot > 0.71` vs known facing).
/// Returns `None` if reversing would pivot the hull and expose `1.65x` rear armor!
fn compute_reverse_waypoint(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    tank: &ObservedUnit,
    threat_x: f32,
    threat_z: f32,
) -> Option<(f32, f32)> {
    let to_t_x = threat_x - tank.x;
    let to_t_z = threat_z - tank.z;
    let to_t_len = to_t_x.hypot(to_t_z).max(0.1);
    let (ux, uz) = (to_t_x / to_t_len, to_t_z / to_t_len);

    // Check against inferred hull facing so we never order a reverse that triggers a 180° pivot!
    if let Some(&(fx, fz)) = mem.tank_facing.get(&tank.id) {
        let dot = fx * ux + fz * uz;
        if dot < 0.70 {
            return None;
        }
    }
    let bx = -ux;
    let bz = -uz;
    let dist = 9.5_f32;
    let (rx, rz) = crate::geo::clamp_map(obs, tank.x + bx * dist, tank.z + bz * dist, 4.0);
    let safe = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 3);
    // Reject if terrain nudge shifted the pullback off-axis (> 32°) or out of reverse_max_dist!
    let ddx = safe.0 - tank.x;
    let ddz = safe.1 - tank.z;
    let dd = ddx.hypot(ddz);
    if dd < 2.5 {
        return None;
    }
    let align = (ddx * bx + ddz * bz) / dd;
    if align < 0.84 {
        return None;
    }
    if dd > 10.8 {
        Some((tank.x + (ddx / dd) * 10.0, tank.z + (ddz / dd) * 10.0))
    } else {
        Some(safe)
    }
}

/// Picks the main Tank line objective `(x, z, is_bridge_approach)`.
/// Fixes `alpine_village` bridge stalling by testing bridge vs ARMY centroid (not home!).
fn pick_main_line_target(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    home: (f32, f32),
    army: (f32, f32),
    enemy: (f32, f32),
) -> (f32, f32, bool) {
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
            let raw = if let Some(b) = obs
                .enemy_buildings
                .iter()
                .filter(|b| b.kind.is_production())
                .min_by(|a, b| {
                    (a.x - army.0)
                        .hypot(a.z - army.1)
                        .total_cmp(&(b.x - army.0).hypot(b.z - army.1))
                }) {
                (b.x, b.z)
            } else if let Some(d) = obs
                .oil_derricks
                .iter()
                .filter(|d| d.team != obs.team_id)
                .min_by(|a, b| {
                    (a.x - army.0)
                        .hypot(a.z - army.1)
                        .total_cmp(&(b.x - army.0).hypot(b.z - army.1))
                })
            {
                (d.x, d.z)
            } else {
                enemy
            };
            // Route via bridge ONLY if our army is still on the home side of the bridge AND >18t away!
            if let Some(bridge) =
                crate::geo::nearest_bridge_between(obs, army.0, army.1, raw.0, raw.1)
            {
                let d_army_bridge = (bridge.0 - army.0).hypot(bridge.1 - army.1);
                let d_army_raw = (raw.0 - army.0).hypot(raw.1 - army.1);
                let d_bridge_raw = (raw.0 - bridge.0).hypot(raw.1 - bridge.1);
                let army_before_bridge =
                    d_army_raw > d_bridge_raw + 10.0 && d_army_bridge > 14.0 && d_army_raw > 58.0;
                if army_before_bridge {
                    let p = obs.find_nearest_fair_passable(UnitKind::Tank, bridge.0, bridge.1, 6);
                    return (p.0, p.1, true);
                }
            }
            let p = obs.find_nearest_fair_passable(UnitKind::Tank, raw.0, raw.1, 10);
            (p.0, p.1, false)
        }
        _ => {
            let p = safe_staging_point(obs, home, enemy, 0.34);
            (p.0, p.1, false)
        }
    }
}

/// Picks an enemy Derrick or base flank target for the flanking wing.
fn pick_flank_target(obs: &BotObservation<'_>, enemy: (f32, f32)) -> (f32, f32) {
    if let Some(d) = obs
        .oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id && d.team < obs.team_count)
        .min_by(|a, b| {
            (a.x - enemy.0)
                .hypot(a.z - enemy.1)
                .total_cmp(&(b.x - enemy.0).hypot(b.z - enemy.1))
        })
    {
        return (d.x, d.z);
    }
    enemy
}

/// Returns average position of a list of owned unit IDs.
fn average_pos(obs: &BotObservation<'_>, ids: &[u32]) -> Option<(f32, f32)> {
    let mut sx = 0.0_f32;
    let mut sz = 0.0_f32;
    let mut n = 0usize;
    for u in &obs.my_units {
        if ids.contains(&u.id) {
            sx += u.x;
            sz += u.z;
            n += 1;
        }
    }
    (n > 0).then(|| (sx / n as f32, sz / n as f32))
}
