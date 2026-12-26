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
    angle_between, best_flank_sign, best_tank_ground, dist, dist_sq, flank_point, lerp_pt,
    step_toward, tank_centroid, wrap_angle, Pt,
};
use super::macro_plan::CmdList;
use super::state::{Memory, StrategyMode};

pub fn micro_tanks(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    params: &Params,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    let home = mem.home_pt(obs);
    let enemy = mem.enemy_base_guess;

    let all_tanks: Vec<&ObservedUnit> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .collect();
    if all_tanks.is_empty() {
        return;
    }

    let complete_factories: Vec<_> = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Factory && b.is_complete())
        .collect();

    let mut handled: BTreeSet<u32> = BTreeSet::new();

    // 1. SMART FACTORY DOCKING REPAIR (70 HP/s to 100% HP, capped so front line stays strong!).
    if !complete_factories.is_empty() && mem.mode != StrategyMode::BaseDefense {
        let already_docked = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && u.is_docked())
            .count();
        let max_dock = (complete_factories.len() * 2).min((all_tanks.len() / 4).max(1));
        let mut dock_slots = max_dock.saturating_sub(already_docked);
        let dock_thresh = if mem.mode == StrategyMode::PincerAssault {
            (params.dock_hp_frac * 0.68).max(0.28)
        } else {
            params.dock_hp_frac
        };

        let mut wounded: Vec<&ObservedUnit> = all_tanks
            .iter()
            .copied()
            .filter(|t| {
                if t.hp >= t.max_hp * dock_thresh {
                    return false;
                }
                // CRITICAL: NEVER turn a 45%-HP Tank 180 deg around mid-fight to eat 1.65x rear shots!
                // Only dock if NOT under active close Tank fire (> 50t from enemy Tanks) OR hp < 32%!
                let under_close_fire = obs.enemy_units.iter().any(|e| {
                    e.kind == UnitKind::Tank && dist_sq(e.x, e.z, t.x, t.z) < 50.0 * 50.0
                });
                !under_close_fire || t.hp < t.max_hp * 0.32
            })
            .collect();
        wounded.sort_by(|a, b| a.hp.total_cmp(&b.hp));

        for t in wounded {
            if dock_slots == 0 {
                break;
            }
            let closest_fac = complete_factories
                .iter()
                .min_by(|a, b| dist_sq(a.x, a.z, t.x, t.z).total_cmp(&dist_sq(b.x, b.z, t.x, t.z)));
            if let Some(fac) = closest_fac {
                let d_fac = dist(t.x, t.z, fac.x, fac.z);
                if d_fac < 155.0 || t.hp < t.max_hp * 0.30 {
                    dock_slots -= 1;
                    handled.insert(t.id);
                    // Only order dock if NOT already busy driving to Factory!
                    if !t.is_busy && mem.can_order(t.id, tick, 90) {
                        mem.mark_ordered(&[t.id], tick);
                        cmds.push((
                            CommandPriority::CriticalSurvival,
                            PlayerCommand::RepairAtBuilding {
                                player_id: pid,
                                unit_ids: vec![t.id],
                                building_id: fac.id,
                                shift_queue: false,
                            },
                        ));
                    }
                }
            }
        }
    }

    // 2. SURGICAL DERRICK RAID DETACHMENT (2-3 Tanks escorting Engineer along wide flank!).
    if let Some(raid) = mem.raid {
        let raid_tanks: Vec<&ObservedUnit> = all_tanks
            .iter()
            .copied()
            .filter(|t| !handled.contains(&t.id) && mem.raid_tank_ids.contains(&t.id))
            .collect();
        if !raid_tanks.is_empty() {
            for t in &raid_tanks {
                handled.insert(t.id);
            }
            micro_raid_squad(obs, mem, &raid_tanks, (raid.target_x, raid.target_z), cmds);
        }
    }

    // Remaining combat Tanks for main army operations.
    let combat_tanks: Vec<&ObservedUnit> = all_tanks
        .iter()
        .copied()
        .filter(|t| !handled.contains(&t.id))
        .collect();
    if combat_tanks.is_empty() {
        return;
    }

    // 3. BASE DEFENSE: intercept enemies threatening our buildings in wide concave facing them!
    if mem.mode == StrategyMode::BaseDefense {
        if let Some(threat) = mem.base_threat {
            let stand = step_toward(threat, home, 28.0);
            let ground = best_tank_ground(obs, stand.0, stand.1, 8);
            let facing = angle_between(ground, threat);
            issue_tank_formation(obs, mem, &combat_tanks, ground, facing, 4.6, false, cmds);
            issue_focus_fire(obs, mem, &combat_tanks, cmds);
            return;
        }
    }

    // 4. REGROUP / LURE BACK INTO AMBUSH LINE!
    if mem.mode == StrategyMode::Regroup {
        let fallback_frac = (mem.hold_frac - 0.12).max(0.32);
        let raw = lerp_pt(home, enemy, fallback_frac);
        let ground = best_tank_ground(obs, raw.0, raw.1, 10);
        let facing = angle_between(ground, enemy);
        issue_tank_formation(obs, mem, &combat_tanks, ground, facing, 5.0, false, cmds);
        issue_focus_fire(obs, mem, &combat_tanks, cmds);
        return;
    }

    // 5. SYNCHRONIZED ANVIL + HAMMER PINCER ASSAULT!
    if mem.mode == StrategyMode::PincerAssault {
        let target = mem.pincer_target.unwrap_or(enemy);
        micro_pincer_assault(obs, mem, params, &combat_tanks, target, cmds);
        return;
    }

    // 6. OPENING / CREEP AMBUSH: Methodical forward territory control + long-range spotter sniping
    //    + live 2v2 Ally Flanking Support + Active Standing Flank Wing!
    let (cx, cz) = tank_centroid(&combat_tanks).unwrap_or(home);
    let visible_enemy_tanks: Vec<_> = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Tank)
        .collect();

    // 2v2 TEAMWORK: if our ally's Tanks are fighting a visible enemy Tank pack, IMMEDIATELY join
    // from a flanking angle (never let our ally fight 1v2 across a river!).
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
            let ground = best_tank_ground(obs, flank_dest.0, flank_dest.1, 8);
            let facing = angle_between(ground, enemy_centroid);
            issue_tank_formation(obs, mem, &combat_tanks, ground, facing, 4.8, false, cmds);
            issue_focus_fire(obs, mem, &combat_tanks, cmds);
            return;
        }
    }

    // Check if our spotters see enemy Tanks within our long-range cannon envelope (<= 53.5t)!
    if let Some(nearest_et) = visible_enemy_tanks
        .iter()
        .min_by(|a, b| dist_sq(a.x, a.z, cx, cz).total_cmp(&dist_sq(b.x, b.z, cx, cz)))
    {
        let d_enemy = dist(cx, cz, nearest_et.x, nearest_et.z);
        let enemy_centroid = (
            visible_enemy_tanks.iter().map(|e| e.x).sum::<f32>() / visible_enemy_tanks.len() as f32,
            visible_enemy_tanks.iter().map(|e| e.z).sum::<f32>() / visible_enemy_tanks.len() as f32,
        );
        let facing = angle_between((cx, cz), enemy_centroid);

        if d_enemy <= 54.0 {
            // ENGAGEMENT ZONE:
            // - Main line holds 0.65x front armor stationary in wide concave!
            // - When we have >= 8 Tanks and >= 3 enemy Tanks are visible, route a sticky 2-4 Tank
            //   flanking wing onto a wide +-flank_angle arc at 41t to rip into their 1.15x/1.65x flank!
            let main_line: Vec<&ObservedUnit> =
                if combat_tanks.len() >= 8 && visible_enemy_tanks.len() >= 3 && params.flank_share > 0.1 {
                    let sign = best_flank_sign(obs, (cx, cz), enemy_centroid, params.flank_angle, 42.0, mem.flank_sign);
                    mem.flank_sign = sign;
                    let fpt = flank_point(obs, home, enemy_centroid, sign * params.flank_angle, 41.0);
                    let want_fn = ((combat_tanks.len() as f32 * params.flank_share * 0.85).round() as usize).clamp(2, 4);
                    // Top up sticky `pincer_wing_ids` with Tanks already closest to the flank arc!
                    if mem.pincer_wing_ids.len() < want_fn {
                        let mut cands: Vec<&ObservedUnit> = combat_tanks
                            .iter()
                            .copied()
                            .filter(|t| !mem.pincer_wing_ids.contains(&t.id))
                            .collect();
                        cands.sort_by(|a, b| dist_sq(a.x, a.z, fpt.0, fpt.1).total_cmp(&dist_sq(b.x, b.z, fpt.0, fpt.1)));
                        for t in cands {
                            if mem.pincer_wing_ids.len() >= want_fn {
                                break;
                            }
                            mem.pincer_wing_ids.insert(t.id);
                        }
                    }
                    let fl: Vec<&ObservedUnit> = combat_tanks
                        .iter()
                        .copied()
                        .filter(|t| mem.pincer_wing_ids.contains(&t.id))
                        .collect();
                    let mn: Vec<&ObservedUnit> = combat_tanks
                        .iter()
                        .copied()
                        .filter(|t| !mem.pincer_wing_ids.contains(&t.id))
                        .collect();
                    if !fl.is_empty() {
                        let f_ground = best_tank_ground(obs, fpt.0, fpt.1, 6);
                        let f_face = angle_between(f_ground, enemy_centroid);
                        issue_tank_formation(obs, mem, &fl, f_ground, f_face, 4.6, true, cmds);
                        issue_focus_fire(obs, mem, &fl, cmds);
                    }
                    mn
                } else {
                    combat_tanks.clone()
                };

            let stragglers: Vec<u32> = main_line
                .iter()
                .filter(|t| {
                    !t.is_moving()
                        && (t.is_lof_blocked()
                            || dist(t.x, t.z, nearest_et.x, nearest_et.z) > 51.5)
                })
                .map(|t| t.id)
                .collect();
            if !stragglers.is_empty() && tick.saturating_sub(mem.last_form_tick) >= 48 {
                let desired = step_toward(enemy_centroid, home, params.standoff_dist);
                let ground = best_tank_ground(obs, desired.0, desired.1, 8);
                mem.last_form_tick = tick;
                cmds.push((
                    CommandPriority::ArmyMovement,
                    PlayerCommand::FormationMove {
                        player_id: pid,
                        unit_ids: stragglers,
                        center_x: ground.0,
                        center_z: ground.1,
                        facing_rad: facing,
                        spacing: 5.0,
                        shift_queue: false,
                    },
                ));
            }
            issue_focus_fire(obs, mem, &main_line, cmds);
            return;
        }
    }

    // Check if we are taking unseen cannon fire (`TankShell` noise within 58t, no visible enemy Tanks)!
    let recent_shell = mem
        .heard_noises
        .iter()
        .filter(|n| {
            n.kind == ProjectileKind::TankShell
                && tick.saturating_sub(n.tick) <= 40
                && dist_sq(n.x, n.z, cx, cz) <= 60.0 * 60.0
        })
        .min_by(|a, b| dist_sq(a.x, a.z, cx, cz).total_cmp(&dist_sq(b.x, b.z, cx, cz)));

    if let Some(noise) = recent_shell {
        // NEVER stand still getting shelled by an unseen ambush!
        // Either charge the gun position if we have >= 6 Tanks, or sidestep out of 54t range!
        if combat_tanks.len() >= 6 {
            let close_pt = step_toward((noise.x, noise.z), (cx, cz), 24.0);
            let ground = best_tank_ground(obs, close_pt.0, close_pt.1, 8);
            let facing = angle_between(ground, (noise.x, noise.z));
            issue_tank_formation(obs, mem, &combat_tanks, ground, facing, 4.8, false, cmds);
        } else {
            let pull = step_toward((noise.x, noise.z), home, 62.0);
            let ground = best_tank_ground(obs, pull.0, pull.1, 8);
            let facing = angle_between(ground, (noise.x, noise.z));
            issue_tank_formation(obs, mem, &combat_tanks, ground, facing, 4.8, false, cmds);
        }
        return;
    }

    // Default CreepAmbush posture: STAGED holding line scaled by army size & map scale!
    // In 2v2, BOTH teammates share the SAME team anchor (midpoint of friendly bases) with a tight +-8t
    // side-by-side offset so they ALWAYS hold ONE unified 20-Tank concave on the same bank of a river!
    let team_tanks_n = combat_tanks.len()
        + obs
            .ally_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
            .count();
    let small_map = obs.map_width <= 192;
    let eff_hold_frac = if team_tanks_n < if mem.is_team_mode { 8 } else { 4 } {
        0.34
    } else if team_tanks_n < if mem.is_team_mode { 14 } else { 7 } {
        if small_map { 0.43 } else { 0.47 }
    } else if small_map {
        mem.hold_frac.min(0.56)
    } else {
        mem.hold_frac
    };
    let anchor_home = if mem.is_team_mode {
        let mut sx = home.0;
        let mut sz = home.1;
        let mut n = 1.0_f32;
        for b in &obs.ally_buildings {
            if b.kind.is_production() {
                sx += b.x;
                sz += b.z;
                n += 1.0;
            }
        }
        (sx / n, sz / n)
    } else {
        home
    };
    let raw_hold = lerp_pt(anchor_home, enemy, eff_hold_frac);
    let shared_ground = best_tank_ground(obs, raw_hold.0, raw_hold.1, 10);
    let ground = if mem.is_team_mode {
        let dx = enemy.0 - anchor_home.0;
        let dz = enemy.1 - anchor_home.1;
        let len = dx.hypot(dz).max(1.0);
        let perp = (-dz / len, dx / len);
        let offset = if mem.teammate_rank % 2 == 0 { 9.0 } else { -9.0 };
        obs.find_nearest_fair_passable(
            UnitKind::Tank,
            shared_ground.0 + perp.0 * offset,
            shared_ground.1 + perp.1 * offset,
            8,
        )
    } else {
        shared_ground
    };
    let facing = angle_between(ground, enemy);
    issue_tank_formation(obs, mem, &combat_tanks, ground, facing, 5.0, false, cmds);
    issue_focus_fire(obs, mem, &combat_tanks, cmds);
}

fn micro_pincer_assault(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    params: &Params,
    combat_tanks: &[&ObservedUnit],
    target: Pt,
    cmds: &mut CmdList,
) {
    let home = mem.home_pt(obs);
    let (cx, cz) = tank_centroid(combat_tanks).unwrap_or(home);

    // Choose the cleanest open flank direction around the target!
    let prefer = if mem.is_team_mode {
        if mem.teammate_rank % 2 == 0 { 1.0 } else { -1.0 }
    } else {
        mem.flank_sign
    };
    let sign = best_flank_sign(obs, (cx, cz), target, params.flank_angle, 64.0, prefer);
    mem.flank_sign = sign;

    // Split into Anvil (Main) and Hammer (Flank Wing).
    // In 2v2: Teammate 0 is predominantly Anvil (flank 20%), Teammate 1 is Hammer (flank 75%) ->
    // creates an effortless massive 2-player double envelopment!
    let eff_flank_share = if mem.is_team_mode {
        if mem.teammate_rank % 2 == 0 {
            (params.flank_share * 0.45).min(0.25)
        } else {
            (params.flank_share * 1.75).clamp(0.45, 0.85)
        }
    } else {
        params.flank_share
    };

    let want_flank_n = if combat_tanks.len() >= 6 && eff_flank_share > 0.05 {
        ((combat_tanks.len() as f32 * eff_flank_share).round() as usize).clamp(2, combat_tanks.len() - 3)
    } else {
        0
    };

    // Keep sticky flank wing IDs and top up if needed (picking tanks already furthest on the flank side).
    let flank_stage = flank_point(obs, home, target, sign * params.flank_angle, 64.0);
    let mut non_wing: Vec<&ObservedUnit> = combat_tanks
        .iter()
        .copied()
        .filter(|t| !mem.pincer_wing_ids.contains(&t.id))
        .collect();
    non_wing.sort_by(|a, b| {
        dist_sq(a.x, a.z, flank_stage.0, flank_stage.1)
            .total_cmp(&dist_sq(b.x, b.z, flank_stage.0, flank_stage.1))
    });
    for t in non_wing {
        if mem.pincer_wing_ids.len() >= want_flank_n {
            break;
        }
        mem.pincer_wing_ids.insert(t.id);
    }

    let anvil: Vec<&ObservedUnit> = combat_tanks
        .iter()
        .copied()
        .filter(|t| !mem.pincer_wing_ids.contains(&t.id))
        .collect();
    let hammer: Vec<&ObservedUnit> = combat_tanks
        .iter()
        .copied()
        .filter(|t| mem.pincer_wing_ids.contains(&t.id))
        .collect();

    // Synchronization check: hold Anvil at 56t standoff while Hammer gets to flank staging point
    // AND Anvil tanks finish bunching up (prevents single-file bridge streams!).
    let anvil_in_fight = anvil.iter().any(|t| t.is_shooting());
    let anvil_grouped = tank_centroid(&anvil).is_none_or(|ac| {
        let close_n = anvil
            .iter()
            .filter(|t| dist_sq(t.x, t.z, ac.0, ac.1) <= 28.0 * 28.0)
            .count();
        close_n * 10 >= anvil.len() * 7
    });
    let hammer_ready = hammer.is_empty()
        || tank_centroid(&hammer)
            .is_some_and(|hc| dist(hc.0, hc.1, flank_stage.0, flank_stage.1) <= 22.0);
    let waited_long = obs.tick.saturating_sub(mem.mode_since_tick) >= 360;
    if (hammer_ready && anvil_grouped) || anvil_in_fight || waited_long {
        mem.pincer_committed = true;
    }

    let close_dist = (params.standoff_dist - 5.0).clamp(28.0, 39.0);
    let has_visible_target = obs
        .enemy_units
        .iter()
        .any(|e| dist_sq(e.x, e.z, target.0, target.1) < 35.0 * 35.0)
        || obs
            .enemy_buildings
            .iter()
            .any(|b| dist_sq(b.x, b.z, target.0, target.1) < 35.0 * 35.0);

    // ANVIL movement:
    if !anvil.is_empty() {
        let anvil_dest = if !mem.pincer_committed {
            step_toward(target, home, 56.0)
        } else if has_visible_target {
            step_toward(target, home, close_dist)
        } else {
            // Keep rolling into enemy base if target area is empty!
            step_toward(target, home, 16.0)
        };
        let anvil_ground = best_tank_ground(obs, anvil_dest.0, anvil_dest.1, 8);
        let anvil_facing = angle_between(anvil_ground, target);
        issue_tank_formation(obs, mem, &anvil, anvil_ground, anvil_facing, 4.8, false, cmds);
        issue_focus_fire(obs, mem, &anvil, cmds);
    }

    // HAMMER (Flank Wing) movement:
    if !hammer.is_empty() {
        let hammer_dest = if !mem.pincer_committed {
            flank_stage
        } else {
            let attack_r = if has_visible_target { close_dist } else { 18.0 };
            flank_point(obs, home, target, sign * params.flank_angle, attack_r)
        };
        let hammer_ground = best_tank_ground(obs, hammer_dest.0, hammer_dest.1, 8);
        let hammer_facing = angle_between(hammer_ground, target);
        issue_tank_formation(obs, mem, &hammer, hammer_ground, hammer_facing, 4.6, true, cmds);
        issue_focus_fire(obs, mem, &hammer, cmds);
    }
}

fn micro_raid_squad(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    tanks: &[&ObservedUnit],
    derrick_pt: Pt,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    let enemy = mem.enemy_base_guess;
    // Guard on the enemy-facing side of the Derrick so we intercept enemy responders with front armor!
    let guard_pt = step_toward(derrick_pt, enemy, 14.0);
    let ground = best_tank_ground(obs, guard_pt.0, guard_pt.1, 6);
    let facing = angle_between(ground, enemy);

    let need_move: Vec<u32> = tanks
        .iter()
        .filter(|t| {
            dist_sq(t.x, t.z, ground.0, ground.1) > 12.0 * 12.0 && mem.can_order(t.id, tick, 32)
        })
        .map(|t| t.id)
        .collect();
    if !need_move.is_empty() {
        mem.mark_ordered(&need_move, tick);
        cmds.push((
            CommandPriority::ArmyMovement,
            PlayerCommand::FormationMove {
                player_id: pid,
                unit_ids: need_move,
                center_x: ground.0,
                center_z: ground.1,
                facing_rad: facing,
                spacing: 4.5,
                shift_queue: false,
            },
        ));
    }
    issue_focus_fire(obs, mem, tanks, cmds);
}

/// Issues a wide-concave `FormationMove` WITHOUT shuffling engaged or already-settled Tanks!
fn issue_tank_formation(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    tanks: &[&ObservedUnit],
    center: Pt,
    facing_rad: f32,
    spacing: f32,
    is_flank: bool,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let (last_t, prev_anchor) = if is_flank {
        (mem.last_flank_form_tick, mem.last_flank_anchor)
    } else {
        (mem.last_form_tick, mem.last_form_anchor)
    };
    if tick.saturating_sub(last_t) < 52 {
        return;
    }

    // NEVER interrupt Tanks that are actively shooting with clear LOF!
    let shooting_n = tanks.iter().filter(|t| t.is_shooting() && !t.is_lof_blocked()).count();
    let in_active_duel = shooting_n * 2 >= tanks.len().max(1);

    let anchor_shifted = !in_active_duel
        && prev_anchor.is_none_or(|(prev_pt, prev_f)| {
            dist(prev_pt.0, prev_pt.1, center.0, center.1) >= 16.0
                || wrap_angle(facing_rad - prev_f).abs() >= 0.42
        });

    let tol = 14.0 + (tanks.len() as f32) * 1.4;
    let ids: Vec<u32> = if anchor_shifted {
        let any_far = tanks
            .iter()
            .any(|t| dist(t.x, t.z, center.0, center.1) > tol * 0.70);
        if !any_far {
            return;
        }
        tanks
            .iter()
            .filter(|t| !t.is_shooting() || dist(t.x, t.z, center.0, center.1) > tol)
            .map(|t| t.id)
            .collect()
    } else {
        tanks
            .iter()
            .filter(|t| {
                (!t.is_moving() && !t.is_shooting() && dist(t.x, t.z, center.0, center.1) > tol)
                    || (t.is_lof_blocked() && !t.is_moving())
            })
            .map(|t| t.id)
            .collect()
    };

    if ids.is_empty() {
        return;
    }

    if is_flank {
        mem.last_flank_form_tick = tick;
        if anchor_shifted {
            mem.last_flank_anchor = Some((center, facing_rad));
        }
    } else {
        mem.last_form_tick = tick;
        if anchor_shifted {
            mem.last_form_anchor = Some((center, facing_rad));
        }
    }
    cmds.push((
        CommandPriority::ArmyMovement,
        PlayerCommand::FormationMove {
            player_id: obs.player_id,
            unit_ids: ids,
            center_x: center.0,
            center_z: center.1,
            facing_rad,
            spacing,
            shift_queue: false,
        },
    ));
}

/// Facing-aware stationary Focus Fire!
/// CRITICAL: ONLY assigns `AttackEntity` to Tanks ALREADY within 50.5 tiles of the visible target,
/// because `stop_radius` for visible Tank targets is 52.0 — so every Tank stays stationary (0 moving
/// spread!) and keeps its 0.65x front armor locked toward the enemy!
fn issue_focus_fire(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    tanks: &[&ObservedUnit],
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    if tick.saturating_sub(mem.last_focus_tick) < 28 || tanks.is_empty() {
        return;
    }
    let Some((cx, cz)) = tank_centroid(tanks) else {
        return;
    };

    // Score visible ground enemy units within cannon envelope, strongly preferring:
    // 1. Enemy Tanks exposing SIDE (1.15x) or REAR (1.65x) armor to our group!
    // 2. Wounded enemy Tanks (fast kill -> Lanchester Square Law snowball!).
    // 3. High-accuracy range (<= 42t).
    let mut best_unit: Option<(f32, u32, Pt)> = None;
    for eu in &obs.enemy_units {
        if eu.kind.is_air() {
            continue;
        }
        let d = dist(cx, cz, eu.x, eu.z);
        if d > 54.0 {
            continue;
        }
        let hp_frac = (eu.hp / eu.max_hp.max(1.0)).clamp(0.05, 1.0);
        let kind_val = match eu.kind {
            UnitKind::Tank => 120.0,
            UnitKind::Infantry => 42.0,
            UnitKind::Engineer => 35.0,
            UnitKind::Helicopter => 0.0,
        };
        // Directional armor bonus from inferred enemy heading!
        let armor_mult = if eu.kind == UnitKind::Tank {
            if let Some(tr) = mem.enemy_units.get(&eu.id) {
                if let Some(h) = tr.heading {
                    let incoming = (cz - eu.z).atan2(cx - eu.x);
                    let diff = wrap_angle(incoming - h).abs();
                    if diff > 3.0 * std::f32::consts::FRAC_PI_4 {
                        1.65 // Rear armor!
                    } else if diff > std::f32::consts::FRAC_PI_4 {
                        1.25 // Side armor!
                    } else {
                        0.85 // Front armor
                    }
                } else {
                    1.0
                }
            } else {
                1.0
            }
        } else {
            1.0
        };
        let finish_bonus = (1.0 - hp_frac) * 75.0;
        let range_bonus = if d <= 41.0 { 22.0 } else { 0.0 };
        let score = kind_val * armor_mult + finish_bonus + range_bonus - d * 0.85;
        if best_unit.is_none_or(|b| score > b.0) {
            best_unit = Some((score, eu.id, (eu.x, eu.z)));
        }
    }

    // Fallback to enemy production buildings if no ground enemy units are in range!
    let chosen = best_unit.map(|(_, id, pt)| (id, pt)).or_else(|| {
        obs.enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production() && dist_sq(b.x, b.z, cx, cz) <= 52.0 * 52.0)
            .min_by(|a, b| {
                let pa = if a.kind == BuildingKind::Factory { 0.0 } else { 300.0 };
                let pb = if b.kind == BuildingKind::Factory { 0.0 } else { 300.0 };
                (a.hp + pa).total_cmp(&(b.hp + pb))
            })
            .map(|b| (b.id, (b.x, b.z)))
    });

    if let Some((target_id, tpt)) = chosen {
        // ONLY command Tanks already within 50.5t of the target so none break formation!
        let shooters: Vec<u32> = tanks
            .iter()
            .filter(|t| dist_sq(t.x, t.z, tpt.0, tpt.1) <= 50.5 * 50.5)
            .map(|t| t.id)
            .collect();
        if !shooters.is_empty() {
            mem.last_focus_tick = tick;
            cmds.push((
                CommandPriority::TacticalMicro,
                PlayerCommand::AttackEntity {
                    player_id: obs.player_id,
                    unit_ids: shooters,
                    target_id,
                    shift_queue: false,
                },
            ));
        }
    }
}
