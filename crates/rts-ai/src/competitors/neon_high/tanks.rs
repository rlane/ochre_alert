//! Tank warfare doctrine:
//! 1. Wide-concave `FormationMove` facing the threat vector -> 0.65x front armor + ZERO LOF_BLOCKED!
//! 2. Methodical Territorial Creep & Stealth-Spotter Ambush Sniping (40-52t unseen long-range fire!).
//! 3. Synchronized Anvil + Hammer Pincer Assault (forces 1.15x side / 1.65x rear armor hits!).
//! 4. Surgical Derrick Raid Detachment (2-3 Tanks escorting an Engineer to steal undefended oil!).
//! 5. Facing-aware stationary Focus Fire (ONLY targets within 50.5t so Tanks keep front armor & zero move spread!).
//! 6. Capped Factory Docking Repair (saves 400 cr Tanks for 72 cr without emptying the front line).

use std::collections::BTreeSet;

use rts_sim::types::{BuildingKind, PlayerCommand, ProjectileKind, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::genes::Params;
use super::geom::{
    angle_between, best_dry_staging_ground, best_flank_sign, best_tank_ground, dist, dist_sq,
    flank_point, height_at, lerp_pt, route_water_tiles, step_toward, tank_centroid,
    water_choke_rays,
};
use super::macro_plan::CmdList;
use super::state::{Memory, StrategyMode};
use super::tank_combat::{
    has_forward_spotter, issue_focus_fire, issue_short_reverse, issue_tank_formation,
    micro_pincer_assault, micro_raid_squad, should_reverse_staging,
};

pub fn micro_tanks(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    params: &Params,
    cmds: &mut CmdList,
) {
    let home = mem.home_pt(obs);
    let enemy = mem.enemy_base_guess;

    let all_tanks: Vec<&ObservedUnit> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    if all_tanks.is_empty() { return; }
    let complete_factories: Vec<_> = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory && b.is_complete()).collect();
    let mut handled: BTreeSet<u32> = BTreeSet::new();
    micro_factory_docking(obs, mem, params, &all_tanks, &complete_factories, &mut handled, cmds);
    if let Some(raid) = mem.raid {
        let raid_tanks: Vec<&ObservedUnit> = all_tanks.iter().copied()
            .filter(|t| !handled.contains(&t.id) && mem.raid_tank_ids.contains(&t.id)).collect();
        if !raid_tanks.is_empty() {
            for t in &raid_tanks { handled.insert(t.id); }
            micro_raid_squad(obs, mem, &raid_tanks, (raid.target_x, raid.target_z), cmds);
        }
    }
    let combat_tanks: Vec<&ObservedUnit> = all_tanks.iter().copied().filter(|t| !handled.contains(&t.id)).collect();
    if combat_tanks.is_empty() { return; }

    if mem.mode == StrategyMode::BaseDefense {
        if let Some(threat) = mem.base_threat {
            let bldg_crit = obs.my_buildings.iter().any(|b| b.kind.is_production() && b.hp < b.max_hp * 0.72);
            let enemy_tank_home = obs.enemy_units.iter()
                .any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, threat.0, threat.1) <= 50.0 * 50.0);
            // Stand outside 31t Bazooka range (38t!) vs Infantry rushes, unless our building is dying!
            let standoff = if enemy_tank_home || bldg_crit || combat_tanks.len() >= 4 { 28.0 } else { 38.0 };
            let anchor = obs.my_buildings.iter().filter(|b| b.kind.is_production())
                .min_by(|a, b| dist_sq(a.x, a.z, threat.0, threat.1).total_cmp(&dist_sq(b.x, b.z, threat.0, threat.1)))
                .map_or(home, |b| (b.x, b.z));
            let stand = step_toward(threat, anchor, standoff);
            let ground = best_tank_ground(obs, stand.0, stand.1, 8);
            let facing = angle_between(ground, threat);
            let too_close_to_inf = !enemy_tank_home && !bldg_crit && combat_tanks.len() < 4 && combat_tanks.iter().any(|t| {
                obs.enemy_units.iter().any(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, t.x, t.z) <= 32.0 * 32.0)
            });
            if too_close_to_inf {
                issue_short_reverse(obs, mem, &combat_tanks, ground, threat, cmds);
            } else {
                issue_tank_formation(obs, mem, &combat_tanks, ground, facing, 4.8, false, true, cmds);
            }
            let near_threat: Vec<&ObservedUnit> = combat_tanks.iter().copied()
                .filter(|t| dist_sq(t.x, t.z, threat.0, threat.1) <= 48.0 * 48.0).collect();
            if !near_threat.is_empty() { issue_focus_fire(obs, mem, &near_threat, true, cmds); }
            return;
        }
    }
    if mem.mode == StrategyMode::Regroup {
        let fallback_frac = (mem.hold_frac - 0.16).clamp(0.24, 0.36);
        let ground = best_dry_staging_ground(obs, home, enemy, fallback_frac);
        let facing = angle_between(ground, enemy);
        let tick = obs.tick;
        let just_broke = tick.saturating_sub(mem.mode_since_tick) <= 100;
        let enemy_tanks: Vec<_> = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).collect();
        let shell_threat = mem.heard_noises.iter()
            .filter(|n| n.kind == ProjectileKind::TankShell && tick.saturating_sub(n.tick) <= 60)
            .last().map(|n| (n.x, n.z));
        let threat_pt = tank_centroid(&enemy_tanks).or(shell_threat).or_else(|| {
            obs.enemy_units.iter().filter(|e| matches!(e.kind, UnitKind::Infantry | UnitKind::Helicopter))
                .min_by(|a, b| dist_sq(a.x, a.z, ground.0, ground.1).total_cmp(&dist_sq(b.x, b.z, ground.0, ground.1)))
                .map(|e| (e.x, e.z))
        }).unwrap_or(enemy);
        let (under_fire, safe_retreat): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) = combat_tanks.iter().copied().partition(|t| {
            dist_sq(t.x, t.z, ground.0, ground.1) > 16.0 * 16.0 && (just_broke
                || enemy_tanks.iter().any(|e| dist_sq(e.x, e.z, t.x, t.z) <= 56.0 * 56.0)
                || obs.enemy_units.iter().any(|e| (e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, t.x, t.z) <= 36.0 * 36.0)
                    || (e.kind == UnitKind::Helicopter && dist_sq(e.x, e.z, t.x, t.z) <= 48.0 * 48.0))
                || mem.heard_noises.iter().any(|n| tick.saturating_sub(n.tick) <= 60
                    && ((n.kind == ProjectileKind::TankShell && dist_sq(n.x, n.z, t.x, t.z) <= 60.0 * 60.0)
                        || (matches!(n.kind, ProjectileKind::Bazooka | ProjectileKind::HeliRocket) && dist_sq(n.x, n.z, t.x, t.z) <= 42.0 * 42.0))))
        });
        if !under_fire.is_empty() { issue_short_reverse(obs, mem, &under_fire, ground, threat_pt, cmds); }
        if !safe_retreat.is_empty() { issue_tank_formation(obs, mem, &safe_retreat, ground, facing, 5.2, false, true, cmds); }
        let settled: Vec<&ObservedUnit> = combat_tanks.iter().copied()
            .filter(|t| !t.is_moving() && dist_sq(t.x, t.z, ground.0, ground.1) <= 18.0 * 18.0).collect();
        if !settled.is_empty() { issue_focus_fire(obs, mem, &settled, true, cmds); }
        return;
    }

    // Keep a compact Home Reserve during deep PincerAssaults (or big late-game forces)
    // without ever weakening our critical t=300-450s midfield battle!
    let front_tanks = split_home_reserve(obs, mem, &combat_tanks, cmds);
    if front_tanks.is_empty() {
        return;
    }

    if mem.mode == StrategyMode::PincerAssault {
        let target = mem.pincer_target.unwrap_or(enemy);
        micro_pincer_assault(obs, mem, params, &front_tanks, target, cmds);
        return;
    }
    if micro_engaged_duel(obs, mem, params, &front_tanks, cmds) {
        return;
    }
    micro_creep_staging(obs, mem, params, &front_tanks, cmds);
}

/// Detaches 2-3 Tanks as a home/Derrick guard during `PincerAssault` (or large calm armies >= 12)
/// so an overextended push never leaves our Factory & Barracks bare.
fn split_home_reserve<'a>(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    combat_tanks: &[&'a ObservedUnit],
    cmds: &mut CmdList,
) -> Vec<&'a ObservedUnit> {
    let home = mem.home_pt(obs);
    let enemy = mem.enemy_base_guess;
    let tick = obs.tick;
    let front_in_duel = tank_centroid(combat_tanks).is_some_and(|(cx, cz)| {
        obs.enemy_units
            .iter()
            .any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, cx, cz) <= 50.0 * 50.0)
    });
    let contested_derrick = if !front_in_duel && combat_tanks.len() >= 6 {
        obs.oil_derricks
            .iter()
            .filter(|d| {
                d.team == obs.team_id
                    && d.is_capturing()
                    && d.garrison_count != obs.team_id
                    && dist_sq(d.x, d.z, home.0, home.1) <= 145.0 * 145.0
            })
            .min_by(|a, b| dist_sq(a.x, a.z, home.0, home.1).total_cmp(&dist_sq(b.x, b.z, home.0, home.1)))
            .map(|d| (d.x, d.z))
    } else {
        None
    };
    let want_reserve = if contested_derrick.is_some() {
        2
    } else if mem.raid.is_some() && combat_tanks.len() < 15 {
        0
    } else if mem.mode == StrategyMode::PincerAssault {
        let min_for_res = if mem.is_team_mode { 10 } else { 13 };
        if combat_tanks.len() >= 16 { 3 } else if combat_tanks.len() >= min_for_res { 2 } else { 0 }
    } else if !front_in_duel && combat_tanks.len() >= if mem.is_team_mode { 12 } else { 13 } {
        2
    } else {
        0
    };

    if want_reserve == 0 {
        mem.home_reserve_ids.clear();
        return combat_tanks.to_vec();
    }

    // Drop excess reserve IDs furthest from home, then top up with closest-to-home Tanks.
    if mem.home_reserve_ids.len() > want_reserve {
        let mut cur: Vec<&ObservedUnit> = combat_tanks
            .iter()
            .copied()
            .filter(|t| mem.home_reserve_ids.contains(&t.id))
            .collect();
        cur.sort_by(|a, b| dist_sq(a.x, a.z, home.0, home.1).total_cmp(&dist_sq(b.x, b.z, home.0, home.1)));
        mem.home_reserve_ids = cur.into_iter().take(want_reserve).map(|t| t.id).collect();
    }
    if mem.home_reserve_ids.len() < want_reserve {
        let mut cands: Vec<&ObservedUnit> = combat_tanks
            .iter()
            .copied()
            .filter(|t| !mem.home_reserve_ids.contains(&t.id) && !mem.pincer_wing_ids.contains(&t.id))
            .collect();
        cands.sort_by(|a, b| dist_sq(a.x, a.z, home.0, home.1).total_cmp(&dist_sq(b.x, b.z, home.0, home.1)));
        for t in cands {
            if mem.home_reserve_ids.len() >= want_reserve {
                break;
            }
            mem.home_reserve_ids.insert(t.id);
        }
    }

    let (reserve, front): (Vec<&'a ObservedUnit>, Vec<&'a ObservedUnit>) = combat_tanks
        .iter()
        .copied()
        .partition(|t| mem.home_reserve_ids.contains(&t.id));

    if !reserve.is_empty() {
        let guard_raw = contested_derrick
            .map(|d| step_toward(d, home, 16.0))
            .unwrap_or_else(|| lerp_pt(home, enemy, 0.23));
        let guard = best_tank_ground(obs, guard_raw.0, guard_raw.1, 8);
        let facing = angle_between(guard, contested_derrick.unwrap_or(enemy));
        let need_move: Vec<u32> = reserve
            .iter()
            .filter(|t| {
                !t.is_moving()
                    && !t.is_shooting()
                    && dist_sq(t.x, t.z, guard.0, guard.1) > 16.0 * 16.0
                    && mem.can_order(t.id, tick, 60)
            })
            .map(|t| t.id)
            .collect();
        if !need_move.is_empty() {
            mem.mark_ordered(&need_move, tick);
            cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: need_move,
                    center_x: guard.0,
                    center_z: guard.1,
                    facing_rad: facing,
                    spacing: 4.8,
                    shift_queue: false,
                },
            ));
        }
        issue_focus_fire(obs, mem, &reserve, true, cmds);
    }
    front
}

/// Docks damaged out-of-combat Tanks at the nearest complete Factory for 70 HP/s repair.
fn micro_factory_docking(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    params: &Params,
    all_tanks: &[&ObservedUnit],
    complete_factories: &[&crate::observe::ObservedBuilding],
    handled: &mut BTreeSet<u32>,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    if mem.mode == StrategyMode::BaseDefense {
        return;
    }
    let already_docked = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank && u.is_docked())
        .count();
    let max_dock = if complete_factories.is_empty() {
        0
    } else if all_tanks.len() <= 5 {
        1
    } else {
        (complete_factories.len() * 2).min((all_tanks.len() / 3).max(2))
    };
    let mut dock_slots = max_dock.saturating_sub(already_docked);
    let mut rev_slots = (all_tanks.len() / 4).clamp(1, if mem.is_team_mode { 3 } else { 2 });
    let dock_thresh = if mem.mode == StrategyMode::PincerAssault { (params.dock_hp_frac * 0.72).max(0.28) } else { params.dock_hp_frac };
    let rev_thresh = if mem.is_team_mode || mem.enemy_air_active(tick) || mem.enemy_inf_heavy(tick) {
        dock_thresh.max(0.48)
    } else {
        0.40
    };
    let mut wounded: Vec<&ObservedUnit> = all_tanks.iter().copied().filter(|t| t.hp < t.max_hp * rev_thresh).collect();
    wounded.sort_by(|a, b| a.hp.total_cmp(&b.hp));

    for t in wounded {
        // NEVER pivot 180° to dock while inside 49t enemy Tank, 32t fortified Bazooka, or 33t Heli
        // range! Instead reverse wounded Tanks (< 48% HP) <= 9.0t straight back from the threat.
        let tank_r = if mem.is_team_mode { 54.0 } else { 49.0 };
        let nearest_threat = obs.enemy_units.iter()
            .filter(|e| match e.kind {
                UnitKind::Tank => dist_sq(e.x, e.z, t.x, t.z) < tank_r * tank_r,
                UnitKind::Infantry => (e.is_fortified() || e.is_garrisoned()) && dist_sq(e.x, e.z, t.x, t.z) < 32.0 * 32.0,
                UnitKind::Helicopter => dist_sq(e.x, e.z, t.x, t.z) < 33.0 * 33.0,
                UnitKind::Engineer => false,
            })
            .min_by(|a, b| dist_sq(a.x, a.z, t.x, t.z).total_cmp(&dist_sq(b.x, b.z, t.x, t.z)))
            .map(|e| (e.x, e.z))
            .or_else(|| {
                mem.heard_noises.iter()
                    .filter(|n| tick.saturating_sub(n.tick) <= 45 && match n.kind {
                        ProjectileKind::TankShell => dist_sq(n.x, n.z, t.x, t.z) < 49.0 * 49.0,
                        ProjectileKind::Bazooka | ProjectileKind::HeliRocket => dist_sq(n.x, n.z, t.x, t.z) < 34.0 * 34.0,
                        _ => false,
                    })
                    .min_by(|a, b| dist_sq(a.x, a.z, t.x, t.z).total_cmp(&dist_sq(b.x, b.z, t.x, t.z)))
                    .map(|n| (n.x, n.z))
            });
        if let Some(et) = nearest_threat {
            if rev_slots > 0 {
                rev_slots -= 1;
                handled.insert(t.id);
                if mem.can_order(t.id, tick, 40) {
                    let away = step_toward(et, (t.x, t.z), dist(et.0, et.1, t.x, t.z) + 9.0);
                    let safe = obs.find_nearest_fair_passable(UnitKind::Tank, away.0, away.1, 3);
                    mem.mark_ordered(&[t.id], tick);
                    cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::Move {
                        player_id: pid, unit_ids: vec![t.id], x: safe.0, z: safe.1, shift_queue: false,
                    }));
                }
            }
            continue;
        }
        if dock_slots == 0 || t.hp >= t.max_hp * dock_thresh {
            continue;
        }
        if let Some(fac) = complete_factories.iter().min_by(|a, b| dist_sq(a.x, a.z, t.x, t.z).total_cmp(&dist_sq(b.x, b.z, t.x, t.z))) {
            if dist(t.x, t.z, fac.x, fac.z) < 165.0 || t.hp < t.max_hp * 0.34 {
                dock_slots -= 1;
                handled.insert(t.id);
                if (!t.is_moving() || t.is_shooting()) && mem.can_order(t.id, tick, 110) {
                    mem.mark_ordered(&[t.id], tick);
                    cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::RepairAtBuilding {
                        player_id: pid, unit_ids: vec![t.id], building_id: fac.id, shift_queue: false,
                    }));
                }
            }
        }
    }
}

/// Handles live 2v2 ally-flank support, stationary long-range Tank duels, and unseen-shell responses.
fn micro_engaged_duel(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    params: &Params,
    combat_tanks: &[&ObservedUnit],
    cmds: &mut CmdList,
) -> bool {
    let tick = obs.tick;
    let pid = obs.player_id;
    let home = mem.home_pt(obs);
    let (cx, cz) = tank_centroid(combat_tanks).unwrap_or(home);
    let visible_enemy_tanks: Vec<_> = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Tank)
        .collect();

    if mem.is_team_mode && combat_tanks.len() >= 3 && visible_enemy_tanks.len() >= 3 {
        let enemy_centroid = (
            visible_enemy_tanks.iter().map(|e| e.x).sum::<f32>() / visible_enemy_tanks.len() as f32,
            visible_enemy_tanks.iter().map(|e| e.z).sum::<f32>() / visible_enemy_tanks.len() as f32,
        );
        let ally_tanks_near = obs
            .ally_units
            .iter()
            .filter(|a| {
                a.kind == UnitKind::Tank
                    && !a.is_docked()
                    && dist_sq(a.x, a.z, enemy_centroid.0, enemy_centroid.1) <= 58.0 * 58.0
            })
            .count();
        let my_dist_to_fight = dist(cx, cz, enemy_centroid.0, enemy_centroid.1);
        if ally_tanks_near >= 3 && my_dist_to_fight > 52.0 && my_dist_to_fight < 145.0 {
            let sign = if mem.teammate_rank % 2 == 0 { 1.0 } else { -1.0 };
            let flank_dest = flank_point(obs, home, enemy_centroid, sign * 0.48, 39.0);
            let mut ground = best_tank_ground(obs, flank_dest.0, flank_dest.1, 8);
            if route_water_tiles(obs, (cx, cz), ground) >= 2 {
                let dry_dest = step_toward(enemy_centroid, (cx, cz), 42.0);
                ground = best_tank_ground(obs, dry_dest.0, dry_dest.1, 8);
            }
            let facing = angle_between(ground, enemy_centroid);
            issue_tank_formation(obs, mem, combat_tanks, ground, facing, 4.8, false, false, cmds);
            issue_focus_fire(obs, mem, combat_tanks, true, cmds);
            return true;
        }
    }

    if let Some(nearest_et) = visible_enemy_tanks
        .iter()
        .min_by(|a, b| dist_sq(a.x, a.z, cx, cz).total_cmp(&dist_sq(b.x, b.z, cx, cz)))
    {
        let d_enemy = dist(cx, cz, nearest_et.x, nearest_et.z);
        let enemy_centroid = (
            visible_enemy_tanks.iter().map(|e| e.x).sum::<f32>() / visible_enemy_tanks.len() as f32,
            visible_enemy_tanks.iter().map(|e| e.z).sum::<f32>() / visible_enemy_tanks.len() as f32,
        );
        if d_enemy <= 52.0 {
            let can_focus = tick.saturating_sub(mem.last_focus_tick) >= 20;
            let (anvil, hammer): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
                if !mem.is_team_mode && !mem.pincer_wing_ids.is_empty() && combat_tanks.len() >= 8 {
                    combat_tanks
                        .iter()
                        .copied()
                        .partition(|t| !mem.pincer_wing_ids.contains(&t.id))
                } else {
                    (combat_tanks.to_vec(), Vec::new())
                };
            let mut focused_any = false;
            for (grp, is_flank) in [(&anvil, false), (&hammer, true)] {
                if grp.is_empty() {
                    continue;
                }
                let gc = tank_centroid(grp).unwrap_or((cx, cz));
                let g_face = angle_between(gc, enemy_centroid);
                // Only nudge Tanks that are genuinely out of their own cannon range to ANY visible
                // enemy Tank (or LOF-blocked), without ever pulling wing Tanks sideways into center!
                let out_of_range: Vec<&ObservedUnit> = grp
                    .iter()
                    .copied()
                    .filter(|t| {
                        if t.is_moving() {
                            return false;
                        }
                        let eff_r = 45.5 + (height_at(obs, t.x, t.z) - 1.0).max(0.0) * 2.2;
                        let min_d = visible_enemy_tanks
                            .iter()
                            .map(|e| dist(t.x, t.z, e.x, e.z))
                            .fold(f32::INFINITY, f32::min);
                        t.is_lof_blocked() || min_d > eff_r
                    })
                    .collect();
                let last_t = if is_flank { mem.last_flank_form_tick } else { mem.last_form_tick };
                let has_lof = out_of_range.iter().any(|t| t.is_lof_blocked());
                let nudge_cd = if has_lof { 28 } else { 44 };
                if !out_of_range.is_empty() && tick.saturating_sub(last_t) >= nudge_cd {
                    if is_flank { mem.last_flank_form_tick = tick; } else { mem.last_form_tick = tick; }
                    if out_of_range.len() * 2 >= grp.len() {
                        let desired = step_toward(enemy_centroid, gc, params.standoff_dist);
                        let ground = best_tank_ground(obs, desired.0, desired.1, 6);
                        cmds.push((CommandPriority::ArmyMovement, PlayerCommand::FormationMove {
                            player_id: pid, unit_ids: grp.iter().map(|t| t.id).collect(),
                            center_x: ground.0, center_z: ground.1, facing_rad: g_face, spacing: 5.2, shift_queue: false,
                        }));
                    } else {
                        let perp = (-g_face.sin(), g_face.cos());
                        for t in out_of_range.into_iter().take(3) {
                            if !mem.can_order(t.id, tick, 28) { continue; }
                            let dest = if t.is_lof_blocked() {
                                let side = if (t.x - gc.0) * perp.0 + (t.z - gc.1) * perp.1 >= 0.0 { 1.0 } else { -1.0 };
                                (t.x + perp.0 * side * 6.5, t.z + perp.1 * side * 6.5)
                            } else {
                                step_toward((t.x, t.z), enemy_centroid, 7.5)
                            };
                            let safe = obs.find_nearest_fair_passable(UnitKind::Tank, dest.0, dest.1, 4);
                            mem.mark_ordered(&[t.id], tick);
                            cmds.push((CommandPriority::ArmyMovement, PlayerCommand::Move {
                                player_id: pid, unit_ids: vec![t.id], x: safe.0, z: safe.1, shift_queue: false,
                            }));
                        }
                    }
                }
                if can_focus && issue_focus_fire(obs, mem, grp, false, cmds) {
                    focused_any = true;
                }
            }
            if focused_any {
                mem.last_focus_tick = tick;
            }
            return true;
        }
    }

    // Back out of enemy Bazooka ambush walls (>= 3 fortified, or >= 5 infantry closing within 32t) in short steps!
    let close_inf: Vec<_> = obs.enemy_units.iter()
        .filter(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, cx, cz) <= 33.0 * 33.0)
        .collect();
    let fort_inf_n = close_inf.iter().filter(|e| e.is_fortified() || e.is_garrisoned()).count();
    if fort_inf_n >= 3 || close_inf.len() >= 5 {
        let bz_pt = (
            close_inf.iter().map(|e| e.x).sum::<f32>() / close_inf.len() as f32,
            close_inf.iter().map(|e| e.z).sum::<f32>() / close_inf.len() as f32,
        );
        let in_bz_range: Vec<&ObservedUnit> = combat_tanks.iter().copied()
            .filter(|t| dist_sq(t.x, t.z, bz_pt.0, bz_pt.1) <= 32.5 * 32.5)
            .collect();
        if !in_bz_range.is_empty() {
            let goal = step_toward(bz_pt, home, 40.0);
            issue_short_reverse(obs, mem, &in_bz_range, goal, bz_pt, cmds);
            issue_focus_fire(obs, mem, combat_tanks, true, cmds);
            return true;
        }
    }

    let recent_shell = mem
        .heard_noises
        .iter()
        .filter(|n| {
            matches!(n.kind, ProjectileKind::TankShell | ProjectileKind::Bazooka)
                && tick.saturating_sub(n.tick) <= 40
                && dist_sq(n.x, n.z, cx, cz) <= if n.kind == ProjectileKind::Bazooka { 38.0 * 38.0 } else { 54.0 * 54.0 }
        })
        .min_by(|a, b| dist_sq(a.x, a.z, cx, cz).total_cmp(&dist_sq(b.x, b.z, cx, cz)));
    if let Some(noise) = recent_shell {
        let team_tanks_n = combat_tanks.len()
            + obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
        let vs_air = mem.enemy_helipad_seen || mem.enemy_air_active(tick);
        let push_noise = noise.kind == ProjectileKind::TankShell
            && if mem.is_team_mode {
                combat_tanks.len() >= 7 && (vs_air || (team_tanks_n as f32) >= mem.est_enemy_tanks * 1.18)
            } else {
                vs_air && combat_tanks.len() >= 6
            };
        if push_noise {
            let dest = step_toward((noise.x, noise.z), (cx, cz), if mem.is_team_mode { 30.0 } else { 24.0 });
            let ground = best_tank_ground(obs, dest.0, dest.1, 8);
            issue_tank_formation(obs, mem, combat_tanks, ground, angle_between(ground, (noise.x, noise.z)), 5.0, false, false, cmds);
        } else {
            let goal = step_toward((noise.x, noise.z), home, 58.0);
            issue_short_reverse(obs, mem, combat_tanks, goal, (noise.x, noise.z), cmds);
        }
        return true;
    }
    false
}

/// Stages our Tank line on river-safe dry ground with a proactive standing Hammer wing in 1v1
/// or a unified side-by-side team concave in 2v2.
fn micro_creep_staging(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    params: &Params,
    combat_tanks: &[&ObservedUnit],
    cmds: &mut CmdList,
) {
    let home = mem.home_pt(obs);
    let enemy = mem.enemy_base_guess;
    let team_tanks_n = combat_tanks.len()
        + obs
            .ally_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
            .count();
    let tank_ratio = team_tanks_n as f32 / mem.est_enemy_tanks.max(4.0);
    let small_map = obs.map_width <= 192;
    let crushed_rebuild = mem.exited_opening
        && team_tanks_n <= if mem.is_team_mode { 4 } else { 2 }
        && tank_ratio < 0.55;
    let rebuilding_behind = mem.exited_opening
        && (team_tanks_n <= if mem.is_team_mode { 5 } else { 3 }
            || (mem.my_tanks_lost_recent >= 2.0 && tank_ratio < 0.72 && team_tanks_n < if mem.is_team_mode { 10 } else { 6 }));
    let base_mid = if small_map { 0.43 } else { 0.47 };
    let spotter_ok = has_forward_spotter(obs, combat_tanks, home, enemy, base_mid);
    let vs_air = mem.enemy_helipad_seen || mem.enemy_air_active(obs.tick);
    let level_hold_cap = if mem.is_team_mode {
        if !(vs_air || mem.enemy_inf_heavy(obs.tick)) && tank_ratio < 0.84 { 0.40 } else { 1.0 }
    } else if vs_air {
        1.0
    } else if tank_ratio < 0.88 {
        0.37
    } else if team_tanks_n < 8 && tank_ratio < 1.12 {
        if spotter_ok { 0.41 } else { 0.38 }
    } else if tank_ratio < 1.15 && !spotter_ok {
        0.41
    } else {
        1.0
    };
    let eff_hold_frac = if crushed_rebuild {
        0.20
    } else if rebuilding_behind {
        0.30
    } else if team_tanks_n < if mem.is_team_mode { 8 } else { 4 } {
        0.34
    } else if team_tanks_n < if mem.is_team_mode { 14 } else { 8 } {
        if mem.is_team_mode { base_mid.min(level_hold_cap) } else { base_mid.min(mem.hold_frac).min(level_hold_cap) }
    } else if small_map {
        mem.hold_frac.min(0.56).min(level_hold_cap)
    } else {
        mem.hold_frac.min(level_hold_cap)
    };
    // In 2v2, BOTH teammates compute the EXACT SAME `(anchor_home, anchor_enemy)` from ALL team
    // production buildings so `best_dry_staging_ground` NEVER splits teammates onto opposite banks!
    let (anchor_home, anchor_enemy) = if mem.is_team_mode {
        let (mut sx, mut sz, mut n) = (0.0_f32, 0.0_f32, 0.0_f32);
        for b in obs.my_buildings.iter().chain(obs.ally_buildings.iter()) {
            if b.kind.is_production() {
                sx += b.x;
                sz += b.z;
                n += 1.0;
            }
        }
        let th = if n > 0.0 { (sx / n, sz / n) } else { home };
        let mw = obs.map_width as f32;
        let mh = obs.map_height as f32;
        let te = if !mem.enemy_buildings.is_empty() {
            enemy
        } else {
            ((mw - th.0).clamp(16.0, mw - 16.0), (mh - th.1).clamp(16.0, mh - 16.0))
        };
        (th, te)
    } else {
        (home, enemy)
    };
    let shared_ground = best_dry_staging_ground(obs, anchor_home, anchor_enemy, eff_hold_frac);
    let (dx, dz) = (anchor_enemy.0 - anchor_home.0, anchor_enemy.1 - anchor_home.1);
    let len = dx.hypot(dz).max(1.0);
    let (fwd, perp) = ((dx / len, dz / len), (-dz / len, dx / len));

    let enemy_near_stage = obs
        .enemy_units
        .iter()
        .any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, shared_ground.0, shared_ground.1) <= 72.0 * 72.0);
    if mem.is_team_mode {
        // In 2v2, stand strictly SIDE-BY-SIDE on the same dry bank (never front-to-back!) so
        // lines of fire stay clean with minimal friendly fire!
        let sign = if mem.teammate_rank % 2 == 0 { 1.0 } else { -1.0 };
        let mut ground = shared_ground;
        for lat in [16.0_f32, 12.0, 8.0] {
            let cand = best_tank_ground(
                obs,
                shared_ground.0 + perp.0 * sign * lat,
                shared_ground.1 + perp.1 * sign * lat,
                8,
            );
            ground = cand;
            if route_water_tiles(obs, shared_ground, cand) == 0
                && water_choke_rays(obs, cand.0, cand.1, 16.0) < 2.5
            {
                break;
            }
        }
        let facing = angle_between(ground, anchor_enemy);
        if should_reverse_staging(obs, mem, combat_tanks, home, ground) {
            issue_short_reverse(obs, mem, combat_tanks, ground, anchor_enemy, cmds);
        } else {
            issue_tank_formation(obs, mem, combat_tanks, ground, facing, 5.4, false, false, cmds);
        }
        issue_focus_fire(obs, mem, combat_tanks, true, cmds);
    } else if combat_tanks.len() >= 10 && !enemy_near_stage && params.flank_share > 0.12 {
        // PROACTIVE STANDING FLANK WING (1v1): pre-position ~35% Hammer wing 24t laterally + 6t
        // forward so Anvil & Hammer stay within mutual 54t support range while creating crossfire!
        let sign = best_flank_sign(obs, shared_ground, enemy, params.flank_angle, 36.0, mem.flank_sign);
        mem.flank_sign = sign;
        let wing_raw = (
            shared_ground.0 + perp.0 * sign * 24.0 + fwd.0 * 6.0,
            shared_ground.1 + perp.1 * sign * 24.0 + fwd.1 * 6.0,
        );
        let wing_ground = best_tank_ground(obs, wing_raw.0, wing_raw.1, 8);
        // On heavy river maps, keep Hammer on the same bank (don't isolate 4 Tanks across water!).
        let wing_wet = route_water_tiles(obs, shared_ground, wing_ground) >= 2;
        if wing_wet {
            mem.pincer_wing_ids.clear();
            let facing = angle_between(shared_ground, enemy);
            issue_tank_formation(obs, mem, combat_tanks, shared_ground, facing, 5.2, false, false, cmds);
            issue_focus_fire(obs, mem, combat_tanks, true, cmds);
            return;
        }
        let want_fn = ((combat_tanks.len() as f32 * params.flank_share).round() as usize).clamp(3, 5);
        if mem.pincer_wing_ids.len() < want_fn {
            let mut cands: Vec<&ObservedUnit> = combat_tanks
                .iter()
                .copied()
                .filter(|t| !mem.pincer_wing_ids.contains(&t.id))
                .collect();
            cands.sort_by(|a, b| {
                dist_sq(a.x, a.z, wing_ground.0, wing_ground.1)
                    .total_cmp(&dist_sq(b.x, b.z, wing_ground.0, wing_ground.1))
            });
            for t in cands {
                if mem.pincer_wing_ids.len() >= want_fn {
                    break;
                }
                mem.pincer_wing_ids.insert(t.id);
            }
        }
        let (anvil, hammer): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
            combat_tanks.iter().copied().partition(|t| !mem.pincer_wing_ids.contains(&t.id));
        if !anvil.is_empty() {
            issue_tank_formation(obs, mem, &anvil, shared_ground, angle_between(shared_ground, enemy), 5.0, false, false, cmds);
        }
        if !hammer.is_empty() {
            let h_face = angle_between(wing_ground, lerp_pt(shared_ground, enemy, 0.35));
            issue_tank_formation(obs, mem, &hammer, wing_ground, h_face, 4.6, true, false, cmds);
        }
        issue_focus_fire(obs, mem, combat_tanks, true, cmds);
    } else {
        let facing = angle_between(shared_ground, enemy);
        if should_reverse_staging(obs, mem, combat_tanks, home, shared_ground) {
            issue_short_reverse(obs, mem, combat_tanks, shared_ground, enemy, cmds);
        } else {
            issue_tank_formation(obs, mem, combat_tanks, shared_ground, facing, 5.0, false, false, cmds);
        }
        issue_focus_fire(obs, mem, combat_tanks, true, cmds);
    }
}
