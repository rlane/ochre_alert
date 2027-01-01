//! Off-map support calls (`ArtilleryCall`, `SmokeCall`) and 2v2 team `MapPing` synchronization.

use rts_sim::types::{BuildingKind, MapPingKind, PlayerCommand, UnitKind};
use rts_sim::vars::DefaultStats;

use crate::apm::CommandPriority;
use crate::observe::BotObservation;

use super::genes::Params;
use super::geom::{dist_sq, is_explored, is_visible, local_power, step_toward, tank_centroid, Pt};
use super::macro_plan::CmdList;
use super::state::{Memory, StrategyMode};

pub fn micro_support(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    params: &Params,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;

    // 1. 2v2 TEAM PINGS: coordinate synchronized pincers and base defense!
    if mem.is_team_mode && tick.saturating_sub(mem.last_ping_tick) >= 120 {
        let ping = match mem.mode {
            StrategyMode::BaseDefense => mem.base_threat.map(|p| (MapPingKind::Defend, p)),
            StrategyMode::PincerAssault => mem.pincer_target.map(|p| (MapPingKind::Attack, p)),
            _ => None,
        };
        if let Some((kind, (x, z))) = ping {
            mem.last_ping_tick = tick;
            cmds.push((CommandPriority::Housekeeping, PlayerCommand::MapPing { player_id: pid, kind, x, z }));
        }
    }

    let has_factory = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let my_tanks_n = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
    let rush_def = mem.rush_defense_active(obs);
    // Never steal pre-Factory cash for Artillery (only fire pre-Factory if floating >= 2850 cr).
    if obs.economy.artillery_cooldown_sec <= 3.0 && (has_factory || obs.economy.credits >= 2850.0) {
        if let Some((x, z)) = find_trench_artillery_target(obs, mem, rush_def) {
            if obs.economy.artillery_cooldown_sec <= 0.05 && obs.economy.credits >= 850.0 {
                mem.saving_for_arty_until = 0;
                cmds.push((CommandPriority::TacticalMicro, PlayerCommand::ArtilleryCall { player_id: pid, x, z }));
                return;
            } else if has_factory && my_tanks_n >= 2 && obs.economy.credits >= 220.0 {
                mem.saving_for_arty_until = tick + 260;
            }
        }
    }
    if !has_factory || my_tanks_n < 5 {
        return;
    }

    // 2. ARTILLERY CALL (850 cr, 50s cd, 8s delay, 6 x 260 dmg shells, 8.5t visible scatter!).
    let ally_pads = obs.ally_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).count();
    let want_pad = if mem.is_team_mode {
        mem.teammate_rank == 0 && ally_pads == 0 && my_tanks_n >= 6
    } else {
        my_tanks_n >= 8
    };
    let saving_pad = want_pad && mem.enemy_air_active(tick)
        && !obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad);
    let arty_min_tanks = 6;
    if !saving_pad && obs.economy.artillery_cooldown_sec <= 3.0 {
        if let Some((x, z)) = find_artillery_target(obs, mem, params.arty_min_value) {
            if obs.economy.artillery_cooldown_sec <= 0.05 && obs.economy.credits >= 850.0 {
                mem.saving_for_arty_until = 0;
                cmds.push((CommandPriority::TacticalMicro, PlayerCommand::ArtilleryCall { player_id: pid, x, z }));
                return;
            } else if my_tanks_n >= arty_min_tanks && obs.economy.credits >= 240.0 {
                mem.saving_for_arty_until = tick + 260;
            }
        }
    }

    // 3. TACTICAL SMOKE CALL (250 cr, 25s cd, 3.5s delay, 25s blind wall!).
    if obs.economy.smoke_cooldown_sec <= 2.0 {
        if let Some((x, z)) = find_smoke_target(obs, mem) {
            if obs.economy.smoke_cooldown_sec <= 0.05 && obs.economy.credits >= 250.0 {
                mem.saving_for_smoke_until = 0;
                cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::SmokeCall { player_id: pid, x, z }));
            } else if obs.economy.credits >= 120.0 {
                mem.saving_for_smoke_until = tick + 120;
            }
        }
    }
}

/// Targets entrenched/stationary enemy Infantry lines (>= 7 dug-in/stationary) with Artillery (0.75x vs trenches!).
fn find_trench_artillery_target(obs: &BotObservation<'_>, mem: &Memory, rush_def: bool) -> Option<Pt> {
    let dug: Vec<_> = obs.enemy_units.iter().filter(|e| {
        e.kind == UnitKind::Infantry
            && (e.is_fortified() || e.is_fortifying()
                || mem.enemy_units.get(&e.id).is_some_and(|tr| tr.stationary_ticks >= 24))
    }).collect();
    let min_dug = if rush_def { 5 } else { 6 };
    if dug.len() < min_dug { return None; }
    let bldg_clr = if rush_def { 11.5 } else { 15.5 };
    let mut best: Option<(usize, Pt)> = None;
    for c in &dug {
        if !is_visible(obs, c.x, c.z) { continue; }
        let safe = !obs.my_buildings.iter().chain(obs.ally_buildings.iter())
            .any(|b| b.kind.is_production() && dist_sq(b.x, b.z, c.x, c.z) < bldg_clr * bldg_clr)
            && !obs.my_units.iter().chain(obs.ally_units.iter())
                .any(|u| u.kind == UnitKind::Tank && !u.is_docked() && dist_sq(u.x, u.z, c.x, c.z) < 15.0 * 15.0);
        if !safe { continue; }
        let (mut cnt, mut sx, mut sz) = (0usize, 0.0_f32, 0.0_f32);
        for e in &dug {
            if dist_sq(e.x, e.z, c.x, c.z) <= 13.0 * 13.0 { cnt += 1; sx += e.x; sz += e.z; }
        }
        if cnt >= min_dug && best.is_none_or(|(b, _)| cnt > b) {
            best = Some((cnt, (sx / cnt as f32, sz / cnt as f32)));
        }
    }
    best.map(|(_, p)| p)
}

fn find_artillery_target(obs: &BotObservation<'_>, mem: &Memory, min_value: f32) -> Option<Pt> {
    let mut best: Option<(f32, Pt)> = None;
    let mut centers: Vec<Pt> = Vec::new();
    for eu in &obs.enemy_units {
        if eu.kind == UnitKind::Tank && mem.enemy_units.get(&eu.id).is_some_and(|tr| tr.stationary_ticks >= 12) {
            centers.push((eu.x, eu.z));
        }
    }
    for eb in &obs.enemy_buildings {
        if eb.kind == BuildingKind::Factory && is_visible(obs, eb.x, eb.z) {
            centers.push((eb.x, eb.z));
        }
    }

    for (cx, cz) in centers {
        if !is_visible(obs, cx, cz) {
            continue;
        }
        let friendly_near = obs.my_units.iter().chain(obs.ally_units.iter())
            .filter(|u| !u.is_docked() && u.kind != UnitKind::Infantry)
            .any(|u| dist_sq(u.x, u.z, cx, cz) < 18.0 * 18.0);
        if friendly_near {
            continue;
        }
        let (mut val, mut wx, mut wz, mut wsum) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
        for eu in &obs.enemy_units {
            if dist_sq(eu.x, eu.z, cx, cz) <= 16.0 * 16.0 {
                let mult = if mem.enemy_units.get(&eu.id).is_some_and(|tr| tr.stationary_ticks >= 18) { 1.0 } else { 0.50 };
                let v = (eu.kind.credit_cost() as f32) * mult;
                val += v; wx += eu.x * v; wz += eu.z * v; wsum += v;
            }
        }
        for eb in &obs.enemy_buildings {
            if eb.kind.is_production() && dist_sq(eb.x, eb.z, cx, cz) <= 15.0 * 15.0 {
                let v = if eb.kind == BuildingKind::Factory { 900.0 } else { 550.0 };
                val += v; wx += eb.x * v; wz += eb.z * v; wsum += v;
            }
        }
        if val >= min_value && wsum > 1.0 && best.is_none_or(|b| val > b.0) {
            best = Some((val, (wx / wsum, wz / wsum)));
        }
    }
    best.map(|b| b.1)
}

fn find_smoke_target(obs: &BotObservation<'_>, mem: &Memory) -> Option<Pt> {
    // 1. Cover a retreating or outnumbered Tank pack from enemy Tank fire!
    let my_tanks: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .collect();
    if my_tanks.len() >= 3 {
        if let Some(mc) = tank_centroid(&my_tanks) {
            let outnumbered_duel = {
                let fl = local_power(obs, mc.0, mc.1, 58.0, true);
                let el = local_power(obs, mc.0, mc.1, 62.0, false);
                (el > 10.0 && el > fl * 1.12)
                    || (el > 6.0 && mem.my_tanks_lost_recent >= mem.enemy_tanks_killed_recent + 1.5)
            };
            if mem.mode == StrategyMode::Regroup || outnumbered_duel {
                if let Some(et) = obs
                    .enemy_units
                    .iter()
                    .filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, mc.0, mc.1) < 62.0 * 62.0)
                    .min_by(|a, b| dist_sq(a.x, a.z, mc.0, mc.1).total_cmp(&dist_sq(b.x, b.z, mc.0, mc.1)))
                {
                    // Drop smoke directly over our Tanks: enemies cannot shoot into smoke (>3.5t),
                    // while our Tanks can still shoot OUT via Infantry/Helicopter spotters!
                    let mid = step_toward(mc, (et.x, et.z), 4.0);
                    if is_explored(obs, mid.0, mid.1)
                        && !obs.smoke_clouds.iter().any(|c| dist_sq(c.x, c.z, mid.0, mid.1) < 12.0 * 12.0)
                    {
                        return Some(mid);
                    }
                }
            }
        }
    }
    // 2. Cover a damaged Factory under active Tank siege!
    for b in &obs.my_buildings {
        if b.kind == BuildingKind::Factory && b.hp < b.max_hp * 0.80 {
            let enemy_sieging = obs
                .enemy_units
                .iter()
                .any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, b.x, b.z) < 62.0 * 62.0);
            if enemy_sieging
                && !obs.smoke_clouds.iter().any(|c| dist_sq(c.x, c.z, b.x, b.z) < 16.0 * 16.0)
            {
                return Some((b.x, b.z));
            }
        }
    }
    None
}
