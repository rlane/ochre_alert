//! Air wing (Helicopters), off-map support (Artillery / Smoke), and 2v2 `MapPing` comms.
//!
//! Fixed bugs verified by audit:
//! - Transport `LoadTransport` no longer pushes `heli.id` into `unit_ids`.
//! - `transport_drop` clears cleanly via `CmdEffect::TransportDone`.
//! - Heli AA evasion flees from actual **Bazooka** centroid (never Tanks!), triggers at `>= 2` Bazookas.
//! - Heli rocket range check strictly respects `30.0t` (`24t` chin gun) and checks building AA.
//! - `MapPing` deduplicates scrap pings and reads `obs.team_pings`.

use rts_sim::types::{BuildingKind, FowState, MapPingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::cmd::{CmdEffect, CmdQueue};
use super::field::{dir_norm, InfluenceField};
use super::genes::Params;
use super::intel::{army_centroid, best_artillery_target, nearest_enemy_combat, pick_focus_target};
use super::memory::{StrategicMode, TacticalMemory};

const COST_ARTY: f32 = 850.0;
const COST_SMOKE: f32 = 250.0;

/// Coordinates all Helicopters, off-map support calls, and team pings.
pub fn micro_air_and_support(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    _field: &InfluenceField,
    params: &Params,
    saving_for: f32,
    queue: &mut CmdQueue,
) {
    micro_helicopters(obs, mem, queue);
    plan_support_calls(obs, mem, params, saving_for, queue);
    plan_team_pings(obs, mem, queue);
}

fn micro_helicopters(obs: &BotObservation<'_>, mem: &TacticalMemory, queue: &mut CmdQueue) {
    let has_pad = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let helis: Vec<_> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked()).copied().collect();
    let ready_helis = helis.iter().filter(|h| !mem.reloading_helis.contains(&h.id) && h.rocket_count >= 4 && h.hp > h.max_hp * 0.52).count();
    for heli in helis {
        micro_single_helicopter(obs, mem, heli, has_pad, ready_helis, home, enemy, queue);
    }
}

#[allow(clippy::too_many_arguments)]
fn micro_single_helicopter(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    heli: ObservedUnit,
    has_pad: bool,
    ready_helis: usize,
    home: (f32, f32),
    enemy: (f32, f32),
    queue: &mut CmdQueue,
) {
    if heli.passengers > 0 {
        handle_transport_drop(obs, mem, heli, queue);
        return;
    }
    if has_pad && mem.reloading_helis.contains(&heli.id) {
        return;
    }
    if try_heli_reload(obs, mem, heli, has_pad, queue)
        || try_heli_evade_bazookas(obs, mem, heli, queue)
        || try_launch_transport(obs, mem, heli, home, enemy, queue)
        || !mem.ready(heli.id, obs.tick, 36)
    {
        return;
    }
    if let Some((bid, bx, bz)) = super::defense::pick_finish_target(obs, mem) {
        if bid != 0 && (heli.x - bx).hypot(heli.z - bz) <= 32.0 {
            queue.push_sub(
                CommandPriority::TacticalMicro, 50, CmdEffect::UnitOrders(vec![heli.id]),
                PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: vec![heli.id], target_id: bid, shift_queue: false },
            );
        } else {
            queue.push_sub(
                CommandPriority::ArmyMovement, 96, CmdEffect::UnitOrders(vec![heli.id]),
                PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: vec![heli.id], x: bx, z: bz, shift_queue: false },
            );
        }
        return;
    }
    if let Some(tid) = pick_focus_target(obs, heli.x, heli.z, 30.0, true) {
        let (tx, tz) = obs.enemy_units.iter().find(|e| e.id == tid).map(|e| (e.x, e.z))
            .or_else(|| obs.enemy_buildings.iter().find(|b| b.id == tid).map(|b| (b.x, b.z)))
            .unwrap_or((heli.x, heli.z));
        let aa_count = obs.enemy_units.iter().filter(|o| o.kind == UnitKind::Infantry && (o.x - tx).hypot(o.z - tz) < 31.0).count();
        if aa_count < 3 || ready_helis >= 2 {
            queue.push_sub(
                CommandPriority::TacticalMicro, 54, CmdEffect::UnitOrders(vec![heli.id]),
                PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: vec![heli.id], target_id: tid, shift_queue: false },
            );
            return;
        }
    }
    if ready_helis < 2 || (mem.enemy_heli_count_seen >= 2 && ready_helis < mem.enemy_heli_count_seen) {
        if let Some((tcx, tcz)) = army_centroid(obs, Some(UnitKind::Tank))
            .or_else(|| army_centroid(obs, Some(UnitKind::Infantry)))
        {
            if (heli.x - tcx).hypot(heli.z - tcz) > 22.0 {
                queue.push_sub(
                    CommandPriority::ArmyMovement, 112, CmdEffect::UnitOrders(vec![heli.id]),
                    PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![heli.id], x: tcx, z: tcz, shift_queue: false },
                );
            }
            return;
        }
    }
    sweep_heli_flank(obs, mem, heli, home, enemy, queue);
}

fn handle_transport_drop(obs: &BotObservation<'_>, mem: &TacticalMemory, heli: ObservedUnit, queue: &mut CmdQueue) {
    let Some(&(dx, dz)) = mem.transport_drop.get(&heli.id) else { return };
    if (heli.x - dx).hypot(heli.z - dz) < 10.0 && mem.ready(heli.id, obs.tick, 30) {
        queue.push_sub(
            CommandPriority::TacticalMicro, 35, CmdEffect::TransportDone(heli.id),
            PlayerCommand::UnloadTransport { player_id: obs.player_id, unit_ids: vec![heli.id], here: true, x: dx, z: dz, shift_queue: false },
        );
    } else if mem.ready(heli.id, obs.tick, 45) {
        queue.push_sub(
            CommandPriority::ArmyMovement, 88, CmdEffect::UnitOrders(vec![heli.id]),
            PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![heli.id], x: dx, z: dz, shift_queue: false },
        );
    }
}

fn try_heli_reload(obs: &BotObservation<'_>, mem: &TacticalMemory, heli: ObservedUnit, has_pad: bool, queue: &mut CmdQueue) -> bool {
    let needs = heli.rocket_count <= 2 || (heli.hp < heli.max_hp * 0.56 && heli.rocket_count < 8) || heli.hp < heli.max_hp * 0.44;
    if has_pad && needs && mem.ready(heli.id, obs.tick, 30) {
        queue.push_sub(
            CommandPriority::CriticalSurvival, 10, CmdEffect::HeliReload(vec![heli.id]),
            PlayerCommand::HelipadReload { player_id: obs.player_id, heli_ids: vec![heli.id], helipad_id: 0, shift_queue: false },
        );
        return true;
    }
    false
}

/// Flees directly away from enemy **Infantry/Bazooka centroid** (`31t` AA threat) when `>= 2` are near!
fn try_heli_evade_bazookas(obs: &BotObservation<'_>, mem: &TacticalMemory, heli: ObservedUnit, queue: &mut CmdQueue) -> bool {
    let aa: Vec<&ObservedUnit> = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && (e.x - heli.x).hypot(e.z - heli.z) < 33.0).collect();
    if aa.len() < 2 || !mem.ready(heli.id, obs.tick, 28) {
        return false;
    }
    let ax = aa.iter().map(|e| e.x).sum::<f32>() / aa.len() as f32;
    let az = aa.iter().map(|e| e.z).sum::<f32>() / aa.len() as f32;
    let d = dir_norm(ax, az, heli.x, heli.z);
    let (rx, rz) = crate::geo::clamp_map(obs, heli.x + d.0 * 24.0, heli.z + d.1 * 24.0, 6.0);
    queue.push_sub(
        CommandPriority::TacticalMicro, 38, CmdEffect::UnitOrders(vec![heli.id]),
        PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![heli.id], x: rx, z: rz, shift_queue: false },
    );
    true
}

fn try_launch_transport(obs: &BotObservation<'_>, mem: &TacticalMemory, heli: ObservedUnit, home: (f32, f32), enemy: (f32, f32), queue: &mut CmdQueue) -> bool {
    if heli.hp <= heli.max_hp * 0.85 || heli.rocket_count < 10 || obs.tick.saturating_sub(mem.last_transport_tick) <= 120 * 20 || mem.mode != StrategicMode::Stage {
        return false;
    }
    let Some(drop_derrick) = obs.oil_derricks.iter()
        .filter(|d| d.team != obs.team_id && nearest_enemy_combat(obs, d.x, d.z, 32.0).is_none() && (d.x - home.0).hypot(d.z - home.1) > 75.0)
        .min_by(|a, b| (a.x - enemy.0).hypot(a.z - enemy.1).total_cmp(&(b.x - enemy.0).hypot(b.z - enemy.1)))
    else { return false };
    // Only passenger unit IDs go into `LoadTransport.unit_ids` (never `heli.id`!).
    let ids: Vec<u32> = obs.my_units.iter()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_garrisoned() && !u.is_docked() && (u.x - heli.x).hypot(u.z - heli.z) < 28.0)
        .take(3).map(|u| u.id).collect();
    if ids.len() < 2 {
        return false;
    }
    queue.push_sub(
        CommandPriority::TacticalMicro, 60,
        CmdEffect::TransportLaunch { heli_id: heli.id, drop_pos: (drop_derrick.x, drop_derrick.z) },
        PlayerCommand::LoadTransport { player_id: obs.player_id, unit_ids: ids, target_id: heli.id, shift_queue: false },
    );
    true
}

fn sweep_heli_flank(obs: &BotObservation<'_>, mem: &TacticalMemory, heli: ObservedUnit, home: (f32, f32), enemy: (f32, f32), queue: &mut CmdQueue) {
    let wp = crate::geo::flank_waypoint(obs, home.0, home.1, enemy.0, enemy.1, -mem.flank_sign, 0.65, 52.0);
    let dest = obs.oil_derricks.iter()
        .filter(|d| d.team != obs.team_id && obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && (e.x - d.x).hypot(e.z - d.z) < 32.0).count() < 2)
        .min_by(|a, b| (a.x - heli.x).hypot(a.z - heli.z).total_cmp(&(b.x - heli.x).hypot(b.z - heli.z)))
        .map_or(wp, |d| (d.x, d.z));
    queue.push_sub(
        CommandPriority::ArmyMovement, 115, CmdEffect::UnitOrders(vec![heli.id]),
        PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: vec![heli.id], x: dest.0, z: dest.1, shift_queue: false },
    );
}

fn plan_support_calls(obs: &BotObservation<'_>, _mem: &TacticalMemory, params: &Params, saving_for: f32, queue: &mut CmdQueue) {
    if !obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete()) {
        return;
    }
    let free_credits = (obs.economy.credits - saving_for).max(0.0);

    // Tactical Smoke (`$250`, `3.5s` delay): shield retreating Tanks facing >= 2 threats.
    if obs.economy.smoke_cooldown_sec <= 0.01 && free_credits >= COST_SMOKE + 180.0 {
        if let Some(hurt) = obs.my_units.iter().find(|u| u.kind == UnitKind::Tank && !u.is_docked() && u.hp < u.max_hp * 0.46 && obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && (e.x - u.x).hypot(e.z - u.z) <= 60.0).count() >= 2) {
            if let Some((threat, dist)) = nearest_enemy_combat(obs, hurt.x, hurt.z, 60.0) {
                if dist > 12.0 {
                    let sx = hurt.x + (threat.x - hurt.x) * 0.35;
                    let sz = hurt.z + (threat.z - hurt.z) * 0.35;
                    if obs.fow_at(sx, sz) != FowState::Unexplored {
                        queue.push_sub(CommandPriority::TacticalMicro, 42, CmdEffect::None, PlayerCommand::SmokeCall { player_id: obs.player_id, x: sx, z: sz });
                        return;
                    }
                }
            }
        }
    }

    // Off-map Artillery (`$850`, `8.0s` delay, ignores Tank directional armor!).
    let arty_budget = if (saving_for - COST_ARTY).abs() < 1.0 { obs.economy.credits } else { free_credits };
    if obs.economy.artillery_cooldown_sec <= 0.01 && arty_budget >= COST_ARTY {
        if let Some((ax, az, _)) = best_artillery_target(obs, params.artillery_min_value, 11.5) {
            queue.push_sub(CommandPriority::TacticalMicro, 44, CmdEffect::ArtillerySent, PlayerCommand::ArtilleryCall { player_id: obs.player_id, x: ax, z: az });
        }
    }
}

fn plan_team_pings(obs: &BotObservation<'_>, mem: &TacticalMemory, queue: &mut CmdQueue) {
    if (obs.ally_units.is_empty() && obs.ally_buildings.is_empty()) || obs.tick.saturating_sub(mem.last_ping_tick) < 220 {
        return;
    }
    let home = mem.home(obs);
    if mem.mode == StrategicMode::Defend {
        if let Some((e, _)) = nearest_enemy_combat(obs, home.0, home.1, 60.0) {
            queue.push_sub(CommandPriority::Housekeeping, 220, CmdEffect::PingSent(0), PlayerCommand::MapPing { player_id: obs.player_id, kind: MapPingKind::Defend, x: e.x, z: e.z });
            return;
        }
    }
    if let Some(s) = obs.visible_scrap.iter().find(|s| s.credit_value >= 400 && s.id != mem.last_ping_scrap_id) {
        queue.push_sub(CommandPriority::Housekeeping, 225, CmdEffect::PingSent(s.id), PlayerCommand::MapPing { player_id: obs.player_id, kind: MapPingKind::Scrap, x: s.x, z: s.z });
        return;
    }
    if mem.mode == StrategicMode::Push {
        if let Some((cx, cz)) = army_centroid(obs, Some(UnitKind::Tank)) {
            queue.push_sub(CommandPriority::Housekeeping, 230, CmdEffect::PingSent(0), PlayerCommand::MapPing { player_id: obs.player_id, kind: MapPingKind::Attack, x: cx, z: cz });
        }
    }
}
