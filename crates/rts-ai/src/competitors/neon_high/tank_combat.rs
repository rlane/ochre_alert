//! Tank combat primitives: wide-concave `FormationMove`, Tank-first stationary `FocusFire`,
//! synchronized Anvil+Hammer `PincerAssault`, and Derrick raid escort micro.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind, NEUTRAL_ID};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::genes::Params;
use super::geom::{
    angle_between, best_flank_sign, best_tank_ground, dist, dist_sq, flank_point, height_at,
    local_power, route_water_tiles, step_toward, tank_centroid, wrap_angle, Pt,
};
use super::macro_plan::CmdList;
use super::state::{Memory, RaidMission, StrategyMode};

/// Synchronized Anvil + Hammer pincer assault: Anvil holds at 60t outside enemy cannon range
/// until the lateral Hammer wing reaches its staging arc, then both wings close in together!
pub fn micro_pincer_assault(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    params: &Params,
    combat_tanks: &[&ObservedUnit],
    target: Pt,
    cmds: &mut CmdList,
) {
    let home = mem.home_pt(obs);
    let (cx, cz) = tank_centroid(combat_tanks).unwrap_or(home);

    let prefer = if mem.is_team_mode {
        if mem.teammate_rank % 2 == 0 { 1.0 } else { -1.0 }
    } else {
        mem.flank_sign
    };
    let sign = best_flank_sign(obs, (cx, cz), target, params.flank_angle, 70.0, prefer);
    mem.flank_sign = sign;

    let flank_stage = flank_point(obs, home, target, sign * params.flank_angle, 70.0);
    let flank_wet = route_water_tiles(obs, (cx, cz), flank_stage) >= 2
        || route_water_tiles(obs, flank_stage, target) >= 2;
    let eff_flank_share = if mem.is_team_mode {
        if mem.teammate_rank % 2 == 0 { 0.0 }
        else if flank_wet { 0.25 }
        else { (params.flank_share * 1.45).clamp(0.40, 0.58) }
    } else if flank_wet { 0.0 } else { params.flank_share };

    let want_flank_n = if combat_tanks.len() >= 6 && eff_flank_share > 0.05 {
        ((combat_tanks.len() as f32 * eff_flank_share).round() as usize).clamp(2, combat_tanks.len() - 3)
    } else { 0 };
    if want_flank_n == 0 { mem.pincer_wing_ids.clear(); }

    let mut non_wing: Vec<&ObservedUnit> = combat_tanks.iter().copied().filter(|t| !mem.pincer_wing_ids.contains(&t.id)).collect();
    non_wing.sort_by(|a, b| dist_sq(a.x, a.z, flank_stage.0, flank_stage.1).total_cmp(&dist_sq(b.x, b.z, flank_stage.0, flank_stage.1)));
    for t in non_wing {
        if mem.pincer_wing_ids.len() >= want_flank_n { break; }
        mem.pincer_wing_ids.insert(t.id);
    }

    let (anvil, hammer): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
        combat_tanks.iter().copied().partition(|t| !mem.pincer_wing_ids.contains(&t.id));
    let anvil_in_fight = anvil.iter().any(|t| t.is_shooting());
    let anvil_grouped = tank_centroid(&anvil).is_none_or(|ac| {
        anvil.iter().filter(|t| dist_sq(t.x, t.z, ac.0, ac.1) <= 28.0 * 28.0).count() * 10 >= anvil.len() * 7
    });
    let hammer_ready = hammer.is_empty()
        || tank_centroid(&hammer).is_some_and(|hc| dist(hc.0, hc.1, flank_stage.0, flank_stage.1) <= 22.0);
    if (hammer_ready && anvil_grouped) || anvil_in_fight || obs.tick.saturating_sub(mem.mode_since_tick) >= 360 {
        mem.pincer_committed = true;
    }

    let enemy_bazookas_at_target = obs.enemy_units.iter().filter(|e| {
        e.kind == UnitKind::Infantry
            && (e.is_fortified() || e.is_garrisoned() || !e.is_moving())
            && (dist_sq(e.x, e.z, target.0, target.1) <= 38.0 * 38.0
                || dist_sq(e.x, e.z, cx, cz) <= 36.0 * 36.0)
    }).count();
    let target_spotted = is_spotted_by_spotter(obs, target.0, target.1);
    let close_dist = if enemy_bazookas_at_target >= 2 {
        if target_spotted { params.standoff_dist.clamp(38.0, 44.0) } else { 34.0 }
    } else if target_spotted {
        (params.standoff_dist - 8.0).clamp(32.0, 38.0)
    } else {
        26.0
    };
    let has_visible_target = obs.enemy_units.iter().any(|e| dist_sq(e.x, e.z, target.0, target.1) < 35.0 * 35.0)
        || obs.enemy_buildings.iter().any(|b| dist_sq(b.x, b.z, target.0, target.1) < 35.0 * 35.0);

    let can_focus = obs.tick.saturating_sub(mem.last_focus_tick) >= 20;
    let mut focused_any = false;
    if !anvil.is_empty() {
        let anvil_dest = if !mem.pincer_committed { step_toward(target, home, 64.0) }
            else if has_visible_target { step_toward(target, home, close_dist) }
            else { step_toward(target, home, 18.0) };
        let anvil_ground = best_tank_ground(obs, anvil_dest.0, anvil_dest.1, 8);
        issue_tank_formation(obs, mem, &anvil, anvil_ground, angle_between(anvil_ground, target), 5.4, false, false, cmds);
        if can_focus && issue_focus_fire(obs, mem, &anvil, false, cmds) { focused_any = true; }
    }
    if !hammer.is_empty() {
        let hammer_dest = if !mem.pincer_committed { flank_stage }
            else { flank_point(obs, home, target, sign * params.flank_angle, if has_visible_target { close_dist } else { 20.0 }) };
        let hammer_ground = best_tank_ground(obs, hammer_dest.0, hammer_dest.1, 8);
        issue_tank_formation(obs, mem, &hammer, hammer_ground, angle_between(hammer_ground, target), 5.0, true, false, cmds);
        if can_focus && issue_focus_fire(obs, mem, &hammer, false, cmds) { focused_any = true; }
    }
    if focused_any { mem.last_focus_tick = obs.tick; }
}

/// Escorts a raid Engineer to an undefended flank Oil Derrick, facing the enemy approach.
pub fn micro_raid_squad(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    tanks: &[&ObservedUnit],
    derrick_pt: Pt,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    let enemy = mem.enemy_base_guess;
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
    issue_focus_fire(obs, mem, tanks, true, cmds);
}

/// Issues a wide-concave `FormationMove`; when `force_move` is true (`Regroup`/`BaseDefense`),
/// immediately disengages shooting Tanks with `CriticalSurvival` priority instead of holding.
#[allow(clippy::too_many_arguments)]
pub fn issue_tank_formation(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    tanks: &[&ObservedUnit],
    center: Pt,
    facing_rad: f32,
    spacing: f32,
    is_flank: bool,
    force_move: bool,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let (last_t, prev_anchor) = if is_flank {
        (mem.last_flank_form_tick, mem.last_flank_anchor)
    } else {
        (mem.last_form_tick, mem.last_form_anchor)
    };
    let urgent_entry = force_move && tick.saturating_sub(mem.mode_since_tick) <= 12;
    let min_cd = if urgent_entry { 0 } else if force_move { 22 } else { 52 };
    if tick.saturating_sub(last_t) < min_cd {
        return;
    }

    let shooting_n = tanks.iter().filter(|t| t.is_shooting() && !t.is_lof_blocked()).count();
    let in_active_duel = !force_move && shooting_n * 2 >= tanks.len().max(1);

    let anchor_shifted = force_move
        || (!in_active_duel
            && prev_anchor.is_none_or(|(prev_pt, prev_f)| {
                dist(prev_pt.0, prev_pt.1, center.0, center.1) >= 16.0
                    || wrap_angle(facing_rad - prev_f).abs() >= 0.42
            }));

    let tol = 14.0 + (tanks.len() as f32) * 1.4;
    let ids: Vec<u32> = if force_move {
        tanks
            .iter()
            .filter(|t| dist(t.x, t.z, center.0, center.1) > tol * 0.60)
            .map(|t| t.id)
            .collect()
    } else if anchor_shifted {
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
    let prio = if force_move { CommandPriority::CriticalSurvival } else { CommandPriority::ArmyMovement };
    cmds.push((prio, PlayerCommand::FormationMove {
        player_id: obs.player_id, unit_ids: ids, center_x: center.0, center_z: center.1, facing_rad, spacing, shift_queue: false,
    }));
}

/// Backs up threatened Tanks in hull-aligned `<= 9.5t` reverse steps toward `retreat_goal`, keeping
/// `0.65x` front armor facing `threat_pt` (front-row Tanks move individually so slots stay `<= 12t`).
pub fn issue_short_reverse(
    obs: &BotObservation<'_>, mem: &mut Memory, tanks: &[&ObservedUnit], retreat_goal: Pt, threat_pt: Pt, cmds: &mut CmdList,
) {
    let Some((cx, cz)) = tank_centroid(tanks) else { return };
    let (tick, pid) = (obs.tick, obs.player_id);
    let urgent = tick.saturating_sub(mem.mode_since_tick) <= 12 && mem.last_form_tick < mem.mode_since_tick;
    let (tx, tz) = (threat_pt.0 - cx, threat_pt.1 - cz);
    let tlen = tx.hypot(tz).max(1.0);
    let fwd = (tx / tlen, tz / tlen);
    let (mut core, mut indiv): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) = tanks.iter().copied().partition(|t| {
        let ahead = (t.x - cx) * fwd.0 + (t.z - cz) * fwd.1;
        ahead <= 3.5 && dist_sq(t.x, t.z, cx, cz) <= 14.0 * 14.0
    });
    indiv.sort_by(|a, b| dist_sq(a.x, a.z, threat_pt.0, threat_pt.1).total_cmp(&dist_sq(b.x, b.z, threat_pt.0, threat_pt.1)));
    let mut overflow = Vec::new();
    let perp = (-fwd.1, fwd.0);
    for (idx, t) in indiv.into_iter().enumerate() {
        if idx < 3 {
            if urgent || mem.can_order(t.id, tick, 38) {
                let d_th = dist(threat_pt.0, threat_pt.1, t.x, t.z).max(1.0);
                let away = ((t.x - threat_pt.0) / d_th, (t.z - threat_pt.1) / d_th);
                let side = if (t.x - cx) * perp.0 + (t.z - cz) * perp.1 >= 0.0 { 1.0 } else { -1.0 };
                let raw = (t.x + away.0 * 8.5 + perp.0 * side * 1.4, t.z + away.1 * 8.5 + perp.1 * side * 1.4);
                let safe = obs.find_nearest_fair_passable(UnitKind::Tank, raw.0, raw.1, 3);
                mem.mark_ordered(&[t.id], tick);
                cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::Move {
                    player_id: pid, unit_ids: vec![t.id], x: safe.0, z: safe.1, shift_queue: false,
                }));
            }
        } else {
            overflow.push(t);
        }
    }
    core.extend(overflow);
    if !core.is_empty() && (urgent || tick.saturating_sub(mem.last_form_tick) >= 38) {
        let cc = tank_centroid(&core).unwrap_or((cx, cz));
        let raw = step_toward(cc, retreat_goal, 7.5);
        let safe = obs.find_nearest_fair_passable(UnitKind::Tank, raw.0, raw.1, 3);
        let facing = angle_between(safe, threat_pt);
        mem.last_form_tick = tick;
        mem.last_form_anchor = Some((safe, facing));
        cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::FormationMove {
            player_id: pid, unit_ids: core.iter().map(|t| t.id).collect(),
            center_x: safe.0, center_z: safe.1, facing_rad: facing, spacing: 5.0, shift_queue: false,
        }));
    }
}

/// Returns true if moving our Tank centroid back toward `ground` would risk a 180° pivot under fire.
pub fn should_reverse_staging(
    obs: &BotObservation<'_>, mem: &Memory, tanks: &[&ObservedUnit], home: Pt, ground: Pt,
) -> bool {
    tank_centroid(tanks).is_some_and(|c| {
        let d_back = dist(c.0, c.1, home.0, home.1) - dist(ground.0, ground.1, home.0, home.1);
        d_back > 10.0
            && (obs.enemy_units.iter().any(|e| !e.kind.is_air() && dist_sq(e.x, e.z, c.0, c.1) <= 62.0 * 62.0)
                || mem.heard_noises.iter().any(|n| {
                    obs.tick.saturating_sub(n.tick) <= 60 && dist_sq(n.x, n.z, c.0, c.1) <= 62.0 * 62.0
                }))
    })
}

/// Returns true if a live forward spotter (Infantry or Helicopter) stands ahead of our Tank line.
pub fn has_forward_spotter(
    obs: &BotObservation<'_>, tanks: &[&ObservedUnit], home: Pt, enemy: Pt, target_frac: f32,
) -> bool {
    let tank_prog = tank_centroid(tanks).map_or(0.30, |c| super::geom::axis_progress(c, home, enemy));
    let min_prog = (tank_prog + 0.04).max(target_frac - 0.03);
    obs.my_units.iter().chain(obs.ally_units.iter()).any(|u| {
        matches!(u.kind, UnitKind::Infantry | UnitKind::Helicopter)
            && !u.is_docked()
            && super::geom::axis_progress((u.x, u.z), home, enemy) >= min_prog
    })
}

/// Returns true if any live friendly/ally Infantry or Helicopter has `(tx, tz)` within its own sight.
pub fn is_spotted_by_spotter(obs: &BotObservation<'_>, tx: f32, tz: f32) -> bool {
    obs.my_units.iter().chain(obs.ally_units.iter()).any(|u| {
        if u.is_docked() { return false; }
        let vis = match u.kind {
            UnitKind::Helicopter => 43.0,
            UnitKind::Infantry => {
                let hg = (height_at(obs, u.x, u.z) - 1.0).max(0.0) * 2.0;
                (if u.is_garrisoned() { 29.0 } else { 26.5 }) + hg
            }
            _ => return false,
        };
        dist_sq(u.x, u.z, tx, tz) <= vis * vis
    })
}

/// Facing-aware stationary Focus Fire with strict Tank-first tiering.
/// Only orders `AttackEntity` beyond 29t when an Infantry/Helicopter spotter sees the target,
/// preventing blind Tanks from driving forward out of formation while using full 60t cannon range!
pub fn issue_focus_fire(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    tanks: &[&ObservedUnit],
    check_timer: bool,
    cmds: &mut CmdList,
) -> bool {
    let tick = obs.tick;
    if (check_timer && tick.saturating_sub(mem.last_focus_tick) < 24) || tanks.is_empty() {
        return false;
    }
    let Some((cx, cz)) = tank_centroid(tanks) else {
        return false;
    };

    let mut best_tank: Option<(f32, u32, Pt)> = None;
    let mut best_soft: Option<(f32, u32, Pt)> = None;
    for eu in &obs.enemy_units {
        if eu.kind.is_air() {
            continue;
        }
        let d = dist(cx, cz, eu.x, eu.z);
        if d > 62.0 {
            continue;
        }
        let hp_frac = (eu.hp / eu.max_hp.max(1.0)).clamp(0.05, 1.0);
        if eu.kind == UnitKind::Tank {
            let armor_mult = mem
                .enemy_units
                .get(&eu.id)
                .and_then(|tr| tr.heading)
                .map_or(1.0, |h| {
                    let diff = wrap_angle((cz - eu.z).atan2(cx - eu.x) - h).abs();
                    if diff > 3.0 * std::f32::consts::FRAC_PI_4 {
                        1.65
                    } else if diff > std::f32::consts::FRAC_PI_4 {
                        1.25
                    } else {
                        0.90
                    }
                });
            let score = 140.0 * armor_mult
                + (1.0 - hp_frac) * 115.0
                + if d <= 44.0 { 25.0 } else { 0.0 }
                - d * 0.80;
            if best_tank.is_none_or(|b| score > b.0) {
                best_tank = Some((score, eu.id, (eu.x, eu.z)));
            }
        } else {
            let base = if eu.is_fortified() || eu.is_garrisoned() {
                15.0
            } else if eu.kind == UnitKind::Engineer {
                68.0
            } else {
                62.0
            };
            let score = base + (1.0 - hp_frac) * 35.0 - d * 0.75;
            if best_soft.is_none_or(|b| score > b.0) {
                best_soft = Some((score, eu.id, (eu.x, eu.z)));
            }
        }
    }

    // Production buildings get top non-Tank kill priority (Factory > Helipad > Barracks).
    let best_bldg = obs
        .enemy_buildings
        .iter()
        .filter(|b| b.kind.is_production() && dist_sq(b.x, b.z, cx, cz) <= 61.0 * 61.0)
        .map(|b| {
            let base = match b.kind {
                BuildingKind::Factory => 128.0,
                BuildingKind::Helipad => 122.0,
                _ => 114.0,
            };
            let hp_frac = (b.hp / b.max_hp.max(1.0)).clamp(0.05, 1.0);
            (base + (1.0 - hp_frac) * 75.0, b.id, (b.x, b.z))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0));

    let (chosen, is_bldg) = match best_tank {
        Some((_, id, pt)) => (Some((id, pt)), false),
        None => match (best_soft, best_bldg) {
            (Some(s), Some(b)) if s.0 >= b.0 => (Some((s.1, s.2)), false),
            (_, Some(b)) => (Some((b.1, b.2)), true),
            (Some(s), None) => (Some((s.1, s.2)), false),
            (None, None) => (None, false),
        },
    };
    if let Some((target_id, tpt)) = chosen {
        let spotted = is_spotted_by_spotter(obs, tpt.0, tpt.1);
        let siege_close = is_bldg && mem.mode == StrategyMode::PincerAssault && best_tank.is_none();
        let shooters: Vec<u32> = tanks.iter().filter(|t| {
            if t.is_lof_blocked() { return false; }
            let d2 = dist_sq(t.x, t.z, tpt.0, tpt.1);
            let hg_v = (height_at(obs, t.x, t.z) - 1.0).max(0.0) * 2.0;
            let self_vis = (if is_bldg { 33.5 } else { 29.0 }) + hg_v;
            if d2 <= self_vis * self_vis { return true; }
            if !spotted && !siege_close { return false; }
            let eff_r = 58.5 + (height_at(obs, t.x, t.z) - 1.0).max(0.0) * 3.0;
            d2 <= eff_r * eff_r
        }).map(|t| t.id).collect();
        if !shooters.is_empty() {
            if check_timer { mem.last_focus_tick = tick; }
            cmds.push((CommandPriority::TacticalMicro, PlayerCommand::AttackEntity {
                player_id: obs.player_id, unit_ids: shooters, target_id, shift_queue: false,
            }));
            return true;
        }
    }
    false
}

/// Manages the surgical 2-3 Tank + 1 Engineer Oil Derrick raid detachment with per-derrick backoff.
pub fn update_raid_mission(mem: &mut Memory, obs: &BotObservation<'_>, params: &Params) {
    let tick = obs.tick;
    if !matches!(mem.mode, StrategyMode::CreepAmbush) {
        mem.raid = None; mem.raid_tank_ids.clear(); mem.raid_eng_id = None;
        return;
    }
    let home = mem.home_pt(obs);
    let my_tanks_all: Vec<_> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    let main_under_fire = tank_centroid(&my_tanks_all).is_some_and(|(cx, cz)| {
        let el = local_power(obs, cx, cz, 60.0, false);
        el >= 8.0 && el > local_power(obs, cx, cz, 56.0, true) * 0.85
    });
    if let Some(r) = mem.raid {
        let still_hostile = obs.oil_derricks.iter().find(|d| d.id == r.derrick_id).is_some_and(|d| d.team != obs.team_id);
        let expired = tick.saturating_sub(r.started_tick) > 2200;
        let heavy_guard = mem.enemy_units.values().filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, r.target_x, r.target_z) < 46.0 * 46.0).count() >= 2;
        let squad_wiped = mem.raid_tank_ids.len() < 2;
        if !still_hostile || expired || heavy_guard || squad_wiped || main_under_fire {
            if still_hostile && (heavy_guard || squad_wiped || expired) { mem.raid_backoff_until.insert(r.derrick_id, tick + 4000); }
            mem.raid = None; mem.raid_tank_ids.clear(); mem.raid_eng_id = None;
        }
        return;
    }
    if main_under_fire { return; }
    let my_healthy_tanks: Vec<_> = obs.my_units.iter().filter(|u| {
        u.kind == UnitKind::Tank && !u.is_docked() && u.hp >= u.max_hp * 0.65 && !mem.pincer_wing_ids.contains(&u.id)
    }).collect();
    let my_eng_count = obs.my_units.iter().filter(|u| u.kind == UnitKind::Engineer).count();
    let team_tanks_now = my_healthy_tanks.len() + obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
    if my_healthy_tanks.len() < params.raid_min_tanks || my_eng_count < 2 || (team_tanks_now as f32) < mem.est_enemy_tanks * 0.90 {
        return;
    }
    if mem.is_team_mode && (team_tanks_now < 18 || (mem.teammate_rank == 0 && my_healthy_tanks.len() < params.raid_min_tanks + 4)) {
        return;
    }
    let enemy = mem.enemy_base_guess;
    let home_excl = (obs.map_width as f32 * 0.24).clamp(44.0, 68.0);
    let best_derrick = obs.oil_derricks.iter()
        .filter(|d| d.team != obs.team_id && mem.raid_backoff_until.get(&d.id).is_none_or(|&u| tick >= u))
        .filter(|d| dist_sq(d.x, d.z, enemy.0, enemy.1) >= home_excl * home_excl)
        .filter(|d| mem.enemy_units.values().filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, d.x, d.z) < 48.0 * 48.0).count() <= 1)
        .min_by(|a, b| {
            let score = |d: &&crate::observe::ObservedBuilding| {
                dist(d.x, d.z, home.0, home.1) - dist(d.x, d.z, enemy.0, enemy.1) * 0.25 + if d.team == NEUTRAL_ID { -35.0 } else { 0.0 }
            };
            score(a).total_cmp(&score(b))
        });
    if let Some(d) = best_derrick {
        let raid_n = if my_healthy_tanks.len() >= 12 { 3 } else { 2 };
        let mut sorted = my_healthy_tanks;
        sorted.sort_by(|a, b| dist_sq(a.x, a.z, d.x, d.z).total_cmp(&dist_sq(b.x, b.z, d.x, d.z)));
        for t in sorted.into_iter().take(raid_n) { mem.raid_tank_ids.insert(t.id); }
        mem.raid_eng_id = obs.my_units.iter().filter(|u| u.kind == UnitKind::Engineer)
            .min_by(|a, b| dist_sq(a.x, a.z, d.x, d.z).total_cmp(&dist_sq(b.x, b.z, d.x, d.z))).map(|e| e.id);
        mem.raid = Some(RaidMission { derrick_id: d.id, target_x: d.x, target_z: d.z, flank_sign: -mem.flank_sign, started_tick: tick });
    }
}
