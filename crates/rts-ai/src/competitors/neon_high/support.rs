//! Off-map support calls (`ArtilleryCall`, `SmokeCall`) and 2v2 team `MapPing` synchronization.

use rts_sim::types::{BuildingKind, MapPingKind, PlayerCommand, UnitKind};
use rts_sim::vars::DefaultStats;

use crate::apm::CommandPriority;
use crate::observe::BotObservation;

use super::genes::Params;
use super::geom::{dist_sq, is_explored, is_visible, step_toward, tank_centroid, Pt};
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
        if mem.mode == StrategyMode::BaseDefense {
            if let Some(threat) = mem.base_threat {
                mem.last_ping_tick = tick;
                cmds.push((
                    CommandPriority::Housekeeping,
                    PlayerCommand::MapPing {
                        player_id: pid,
                        kind: MapPingKind::Defend,
                        x: threat.0,
                        z: threat.1,
                    },
                ));
            }
        } else if mem.mode == StrategyMode::PincerAssault {
            if let Some(target) = mem.pincer_target {
                mem.last_ping_tick = tick;
                cmds.push((
                    CommandPriority::Housekeeping,
                    PlayerCommand::MapPing {
                        player_id: pid,
                        kind: MapPingKind::Attack,
                        x: target.0,
                        z: target.1,
                    },
                ));
            }
        }
    }

    let has_factory = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let my_tanks_n = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank)
        .count();
    if !has_factory || my_tanks_n < 5 {
        return;
    }

    // 2. ARTILLERY CALL (1000 cr, 60s cd, 15s delay, 6 x 260 dmg shells, 11.25t visible scatter!).
    // If we see a juicy stationary enemy cluster worth >= arty_min_value and have >= 8 Tanks,
    // briefly latch `saving_for_arty_until` so macro pauses 1 Tank for 12s to drop a 2500 cr wipe!
    if obs.economy.artillery_cooldown_sec <= 2.0 {
        if let Some((tx, tz)) = find_artillery_target(obs, mem, params.arty_min_value) {
            if obs.economy.artillery_cooldown_sec <= 0.05 && obs.economy.credits >= 1000.0 {
                mem.saving_for_arty_until = 0;
                cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::ArtilleryCall {
                        player_id: pid,
                        x: tx,
                        z: tz,
                    },
                ));
                return;
            } else if my_tanks_n >= 9 && obs.economy.credits >= 650.0 {
                mem.saving_for_arty_until = tick + 320;
            }
        }
    }

    // 3. TACTICAL SMOKE CALL (500 cr, 30s cd, 6s delay, 25s blind wall!).
    // High-value defensive save: cover our regrouping Tanks or threatened Factory from enemy Tank fire!
    if obs.economy.smoke_cooldown_sec <= 0.05 && obs.economy.credits >= 500.0 {
        if let Some((sx, sz)) = find_smoke_target(obs, mem) {
            cmds.push((
                CommandPriority::TacticalMicro,
                PlayerCommand::SmokeCall {
                    player_id: pid,
                    x: sx,
                    z: sz,
                },
            ));
        }
    }
}

fn find_artillery_target(obs: &BotObservation<'_>, mem: &Memory, min_value: f32) -> Option<Pt> {
    let mut best: Option<(f32, Pt)> = None;

    // Candidate centers: live visible enemy Tanks that have been stationary >= 2.5s (50 ticks)
    // OR live visible enemy Factories!
    let mut centers: Vec<Pt> = Vec::new();
    for eu in &obs.enemy_units {
        if eu.kind == UnitKind::Tank {
            let still = mem
                .enemy_units
                .get(&eu.id)
                .is_some_and(|tr| tr.stationary_ticks >= 24);
            if still {
                centers.push((eu.x, eu.z));
            }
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
        // Strict friendly-fire exclusion within 21 tiles!
        let friendly_near = obs
            .my_units
            .iter()
            .chain(obs.ally_units.iter())
            .filter(|u| !u.is_docked() && u.kind != UnitKind::Infantry)
            .any(|u| dist_sq(u.x, u.z, cx, cz) < 21.0 * 21.0);
        if friendly_near {
            continue;
        }

        // Sum credit value of stationary/slow enemies and buildings inside the 16t barrage zone.
        let mut val = 0.0_f32;
        let (mut wx, mut wz, mut wsum) = (0.0_f32, 0.0_f32, 0.0_f32);
        for eu in &obs.enemy_units {
            if dist_sq(eu.x, eu.z, cx, cz) <= 16.0 * 16.0 {
                let stationary_mult = if mem
                    .enemy_units
                    .get(&eu.id)
                    .is_some_and(|tr| tr.stationary_ticks >= 30)
                {
                    1.0
                } else {
                    0.45
                };
                let v = (eu.kind.credit_cost() as f32) * stationary_mult;
                val += v;
                wx += eu.x * v;
                wz += eu.z * v;
                wsum += v;
            }
        }
        for eb in &obs.enemy_buildings {
            if eb.kind.is_production() && dist_sq(eb.x, eb.z, cx, cz) <= 15.0 * 15.0 {
                let v = if eb.kind == BuildingKind::Factory { 900.0 } else { 550.0 };
                val += v;
                wx += eb.x * v;
                wz += eb.z * v;
                wsum += v;
            }
        }
        if val >= min_value && wsum > 1.0 && best.is_none_or(|b| val > b.0) {
            best = Some((val, (wx / wsum, wz / wsum)));
        }
    }

    best.map(|b| b.1)
}

fn find_smoke_target(obs: &BotObservation<'_>, mem: &Memory) -> Option<Pt> {
    // 1. Cover a retreating Tank pack from enemy Tanks!
    if mem.mode == StrategyMode::Regroup {
        let my_tanks: Vec<_> = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
            .collect();
        if my_tanks.len() >= 4 {
            if let Some(mc) = tank_centroid(&my_tanks) {
                if let Some(et) = obs
                    .enemy_units
                    .iter()
                    .filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, mc.0, mc.1) < 56.0 * 56.0)
                    .min_by(|a, b| dist_sq(a.x, a.z, mc.0, mc.1).total_cmp(&dist_sq(b.x, b.z, mc.0, mc.1)))
                {
                    let mid = step_toward(mc, (et.x, et.z), 16.0);
                    if is_explored(obs, mid.0, mid.1)
                        && !obs.smoke_clouds.iter().any(|c| dist_sq(c.x, c.z, mid.0, mid.1) < 16.0 * 16.0)
                    {
                        return Some(mid);
                    }
                }
            }
        }
    }
    // 2. Cover a damaged Factory under active Tank siege!
    for b in &obs.my_buildings {
        if b.kind == BuildingKind::Factory && b.hp < b.max_hp * 0.72 {
            let enemy_sieging = obs
                .enemy_units
                .iter()
                .any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, b.x, b.z) < 56.0 * 56.0);
            if enemy_sieging
                && !obs.smoke_clouds.iter().any(|c| dist_sq(c.x, c.z, b.x, b.z) < 16.0 * 16.0)
            {
                return Some((b.x, b.z));
            }
        }
    }
    None
}
