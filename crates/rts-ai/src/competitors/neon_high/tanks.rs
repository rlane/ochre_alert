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
    flank_point, lerp_pt, step_toward, tank_centroid,
};
use super::macro_plan::CmdList;
use super::state::{Memory, StrategyMode};
use super::tank_combat::{
    issue_focus_fire, issue_tank_formation, micro_pincer_assault, micro_raid_squad,
};

pub fn micro_tanks(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    params: &Params,
    cmds: &mut CmdList,
) {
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
    micro_factory_docking(obs, mem, params, &all_tanks, &complete_factories, &mut handled, cmds);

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

    let combat_tanks: Vec<&ObservedUnit> = all_tanks
        .iter()
        .copied()
        .filter(|t| !handled.contains(&t.id))
        .collect();
    if combat_tanks.is_empty() {
        return;
    }

    if mem.mode == StrategyMode::BaseDefense {
        if let Some(threat) = mem.base_threat {
            let stand = step_toward(threat, home, 28.0);
            let ground = best_tank_ground(obs, stand.0, stand.1, 8);
            let facing = angle_between(ground, threat);
            issue_tank_formation(obs, mem, &combat_tanks, ground, facing, 4.6, false, cmds);
            issue_focus_fire(obs, mem, &combat_tanks, true, cmds);
            return;
        }
    }
    if mem.mode == StrategyMode::Regroup {
        let fallback_frac = (mem.hold_frac - 0.12).max(0.32);
        let raw = lerp_pt(home, enemy, fallback_frac);
        let ground = best_tank_ground(obs, raw.0, raw.1, 10);
        let facing = angle_between(ground, enemy);
        issue_tank_formation(obs, mem, &combat_tanks, ground, facing, 5.0, false, cmds);
        issue_focus_fire(obs, mem, &combat_tanks, true, cmds);
        return;
    }
    if mem.mode == StrategyMode::PincerAssault {
        let target = mem.pincer_target.unwrap_or(enemy);
        micro_pincer_assault(obs, mem, params, &combat_tanks, target, cmds);
        return;
    }
    if micro_engaged_duel(obs, mem, params, &combat_tanks, cmds) {
        return;
    }
    micro_creep_staging(obs, mem, params, &combat_tanks, cmds);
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
    if complete_factories.is_empty() || mem.mode == StrategyMode::BaseDefense {
        return;
    }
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
            let under_close_fire = obs
                .enemy_units
                .iter()
                .any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, t.x, t.z) < 50.0 * 50.0);
            !under_close_fire || t.hp < t.max_hp * 0.32
        })
        .collect();
    wounded.sort_by(|a, b| a.hp.total_cmp(&b.hp));

    for t in wounded {
        if dock_slots == 0 {
            break;
        }
        if let Some(fac) = complete_factories
            .iter()
            .min_by(|a, b| dist_sq(a.x, a.z, t.x, t.z).total_cmp(&dist_sq(b.x, b.z, t.x, t.z)))
        {
            if dist(t.x, t.z, fac.x, fac.z) < 155.0 || t.hp < t.max_hp * 0.30 {
                dock_slots -= 1;
                handled.insert(t.id);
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
            let ground = best_tank_ground(obs, flank_dest.0, flank_dest.1, 8);
            let facing = angle_between(ground, enemy_centroid);
            issue_tank_formation(obs, mem, combat_tanks, ground, facing, 4.8, false, cmds);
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
        if d_enemy <= 54.0 {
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
                let stragglers: Vec<u32> = grp
                    .iter()
                    .filter(|t| {
                        !t.is_moving()
                            && (t.is_lof_blocked()
                                || dist(t.x, t.z, enemy_centroid.0, enemy_centroid.1) > 51.0)
                    })
                    .map(|t| t.id)
                    .collect();
                let last_t = if is_flank { mem.last_flank_form_tick } else { mem.last_form_tick };
                if !stragglers.is_empty() && tick.saturating_sub(last_t) >= 48 {
                    let desired = step_toward(enemy_centroid, gc, params.standoff_dist);
                    let ground = best_tank_ground(obs, desired.0, desired.1, 6);
                    if is_flank {
                        mem.last_flank_form_tick = tick;
                    } else {
                        mem.last_form_tick = tick;
                    }
                    cmds.push((
                        CommandPriority::ArmyMovement,
                        PlayerCommand::FormationMove {
                            player_id: pid,
                            unit_ids: stragglers,
                            center_x: ground.0,
                            center_z: ground.1,
                            facing_rad: g_face,
                            spacing: 4.8,
                            shift_queue: false,
                        },
                    ));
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
        let dest = if combat_tanks.len() >= 6 {
            step_toward((noise.x, noise.z), (cx, cz), 24.0)
        } else {
            step_toward((noise.x, noise.z), home, 62.0)
        };
        let ground = best_tank_ground(obs, dest.0, dest.1, 8);
        let facing = angle_between(ground, (noise.x, noise.z));
        issue_tank_formation(obs, mem, combat_tanks, ground, facing, 4.8, false, cmds);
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
    let dx = anchor_enemy.0 - anchor_home.0;
    let dz = anchor_enemy.1 - anchor_home.1;
    let len = dx.hypot(dz).max(1.0);
    let fwd = (dx / len, dz / len);
    let perp = (-dz / len, dx / len);

    if mem.is_team_mode {
        // In 2v2, stand side-by-side +-11t on the EXACT SAME dry bank -> ONE 32-Tank concave!
        let offset = if mem.teammate_rank % 2 == 0 { 11.0 } else { -11.0 };
        let ground = best_tank_ground(
            obs,
            shared_ground.0 + perp.0 * offset,
            shared_ground.1 + perp.1 * offset,
            7,
        );
        let facing = angle_between(ground, anchor_enemy);
        issue_tank_formation(obs, mem, combat_tanks, ground, facing, 5.0, false, cmds);
        issue_focus_fire(obs, mem, combat_tanks, true, cmds);
    } else if combat_tanks.len() >= 9 && params.flank_share > 0.12 {
        // PROACTIVE STANDING FLANK WING (1v1): pre-position ~35% Hammer wing 34t laterally + 8t
        // forward BEFORE the big t=450-600s battle so we get stationary L-shaped crossfire!
        let sign = best_flank_sign(obs, shared_ground, enemy, params.flank_angle, 40.0, mem.flank_sign);
        mem.flank_sign = sign;
        let wing_raw = (
            shared_ground.0 + perp.0 * sign * 34.0 + fwd.0 * 8.0,
            shared_ground.1 + perp.1 * sign * 34.0 + fwd.1 * 8.0,
        );
        let wing_ground = best_tank_ground(obs, wing_raw.0, wing_raw.1, 8);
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
        let (anvil, hammer): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) = combat_tanks
            .iter()
            .copied()
            .partition(|t| !mem.pincer_wing_ids.contains(&t.id));
        let a_face = angle_between(shared_ground, enemy);
        let h_face = angle_between(wing_ground, lerp_pt(shared_ground, enemy, 0.35));
        if !anvil.is_empty() {
            issue_tank_formation(obs, mem, &anvil, shared_ground, a_face, 5.0, false, cmds);
        }
        if !hammer.is_empty() {
            issue_tank_formation(obs, mem, &hammer, wing_ground, h_face, 4.6, true, cmds);
        }
        issue_focus_fire(obs, mem, combat_tanks, true, cmds);
    } else {
        let facing = angle_between(shared_ground, enemy);
        issue_tank_formation(obs, mem, combat_tanks, shared_ground, facing, 5.0, false, cmds);
        issue_focus_fire(obs, mem, combat_tanks, true, cmds);
    }
}
