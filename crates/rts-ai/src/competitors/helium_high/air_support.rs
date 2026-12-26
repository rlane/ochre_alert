//! Air wing (Helicopters), off-map support (Artillery / Smoke), and 2v2 `MapPing` comms.
//!
//! Exploits the `ai3` Helicopter overhaul:
//! - `$550` / `3` supply / `14s` / `310` HP / `12` rockets (`25t`) / `2.5s` rearm
//! - `8.0t` Forest & `18.0t` Crops anti-stealth detection
//! - Fast transport drops (`1.0s` land, `0.25s`/pax, `0.5s` takeoff, `35%` HP crash survival)
//! Plus `$850` / `8.0s` Artillery and `$250` / `3.5s` tactical Smoke calls.

use rts_sim::types::{BuildingKind, FowState, MapPingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::BotObservation;

use super::cmd::{CmdEffect, CmdQueue};
use super::genes::Params;
use super::intel::{army_centroid, best_artillery_target, nearest_enemy_combat, pick_focus_target};
use super::memory::{HeliRole, StrategicMode, TacticalMemory};

const COST_ARTY: f32 = 850.0;
const COST_SMOKE: f32 = 250.0;

/// Coordinates all Helicopters, off-map support calls, and team pings.
pub fn micro_air_and_support(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    params: &Params,
    saving_for: f32,
    queue: &mut CmdQueue,
) {
    mem.last_issued_arty = false;
    mem.last_issued_smoke = false;

    micro_helicopters(obs, mem, queue);
    plan_support_calls(obs, mem, params, saving_for, queue);
    plan_team_pings(obs, mem, queue);
}

/// Manages Helicopter reload/repair, anti-stealth flank hunting, gunship strikes, and drops.
fn micro_helicopters(obs: &BotObservation<'_>, mem: &TacticalMemory, queue: &mut CmdQueue) {
    let has_pad = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);

    let helis: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked())
        .copied()
        .collect();
    let ready_helis = helis
        .iter()
        .filter(|h| !mem.reloading_helis.contains(&h.id) && h.rocket_count >= 4 && h.hp > h.max_hp * 0.52)
        .count();
    for heli in helis {
        micro_single_helicopter(obs, mem, heli, has_pad, ready_helis, home, enemy, queue);
    }
}

/// Runs decision logic for a single active Helicopter (wolfpack gunship vs AA-safe skirmisher).
#[allow(clippy::too_many_arguments)]
fn micro_single_helicopter(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    heli: crate::observe::ObservedUnit,
    has_pad: bool,
    ready_helis: usize,
    home: (f32, f32),
    enemy: (f32, f32),
    queue: &mut CmdQueue,
) {
    let tick = obs.tick;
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
        || !mem.ready(heli.id, tick, 36)
    {
        return;
    }
    // Wolfpack sniping: prefer Tanks (cannot shoot back!) & Engineers within rocket range (30t).
    if let Some(tid) = pick_focus_target(obs, heli.x, heli.z, 31.0, true) {
        let target_inf_aa = obs.enemy_units.iter().find(|e| e.id == tid).is_some_and(|e| {
            obs.enemy_units
                .iter()
                .filter(|o| o.kind == UnitKind::Infantry && (o.x - e.x).hypot(o.z - e.z) < 28.0)
                .count()
                >= 3
        });
        if !target_inf_aa || ready_helis >= 2 {
            queue.push_sub(
                CommandPriority::TacticalMicro,
                54,
                CmdEffect::HeliOrders(vec![heli.id], Some(HeliRole::Gunship)),
                PlayerCommand::AttackEntity {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    target_id: tid,
                    shift_queue: false,
                },
            );
            return;
        }
    }
    // When only 1 Heli is healthy, orbit safely behind our Tank line instead of solo-diving AA!
    if ready_helis < 2 {
        if let Some((tcx, tcz)) = army_centroid(obs, Some(UnitKind::Tank)) {
            if (heli.x - tcx).hypot(heli.z - tcz) > 22.0 {
                queue.push_sub(
                    CommandPriority::ArmyMovement,
                    112,
                    CmdEffect::HeliOrders(vec![heli.id], Some(HeliRole::Recon)),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        x: tcx,
                        z: tcz,
                        shift_queue: false,
                    },
                );
            }
            return;
        }
    }
    sweep_heli_flank(obs, mem, heli, home, enemy, queue);
}

/// Flies a loaded transport Helicopter to its drop zone and unloads passengers.
fn handle_transport_drop(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    heli: crate::observe::ObservedUnit,
    queue: &mut CmdQueue,
) {
    let Some(&(dx, dz)) = mem.transport_drop.get(&heli.id) else {
        return;
    };
    if (heli.x - dx).hypot(heli.z - dz) < 10.0 && mem.ready(heli.id, obs.tick, 30) {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            35,
            CmdEffect::HeliOrders(vec![heli.id], Some(HeliRole::Gunship)),
            PlayerCommand::UnloadTransport {
                player_id: obs.player_id,
                unit_ids: vec![heli.id],
                here: true,
                x: dx,
                z: dz,
                shift_queue: false,
            },
        );
    } else if mem.ready(heli.id, obs.tick, 45) {
        queue.push_sub(
            CommandPriority::ArmyMovement,
            88,
            CmdEffect::HeliOrders(vec![heli.id], Some(HeliRole::Transport)),
            PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: vec![heli.id],
                x: dx,
                z: dz,
                shift_queue: false,
            },
        );
    }
}

/// Sends an empty or damaged Helicopter to rearm (`2.5s`) and repair (`50 HP/s`) at a Helipad.
fn try_heli_reload(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    heli: crate::observe::ObservedUnit,
    has_pad: bool,
    queue: &mut CmdQueue,
) -> bool {
    let needs_reload = heli.rocket_count <= 2
        || (heli.hp < heli.max_hp * 0.56 && heli.rocket_count < 8)
        || heli.hp < heli.max_hp * 0.44;
    if has_pad && needs_reload && mem.ready(heli.id, obs.tick, 30) {
        queue.push_sub(
            CommandPriority::CriticalSurvival,
            10,
            CmdEffect::HeliReload(vec![heli.id]),
            PlayerCommand::HelipadReload {
                player_id: obs.player_id,
                heli_ids: vec![heli.id],
                helipad_id: 0,
                shift_queue: false,
            },
        );
        return true;
    }
    false
}

/// Pulls a Helicopter away when outnumbered by `>= 3` enemy Infantry/Bazookas within `33t`.
fn try_heli_evade_bazookas(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    heli: crate::observe::ObservedUnit,
    queue: &mut CmdQueue,
) -> bool {
    let inf_aa_near = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Infantry && (e.x - heli.x).hypot(e.z - heli.z) < 33.0)
        .count();
    if inf_aa_near >= 3 && mem.ready(heli.id, obs.tick, 30) {
        if let Some((threat, _)) = nearest_enemy_combat(obs, heli.x, heli.z, 34.0) {
            let dx = heli.x - threat.x;
            let dz = heli.z - threat.z;
            let len = dx.hypot(dz).max(0.1);
            let (rx, rz) = crate::geo::clamp_map(
                obs,
                heli.x + (dx / len) * 24.0,
                heli.z + (dz / len) * 24.0,
                6.0,
            );
            queue.push_sub(
                CommandPriority::TacticalMicro,
                38,
                CmdEffect::HeliOrders(vec![heli.id], Some(HeliRole::Recon)),
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    x: rx,
                    z: rz,
                    shift_queue: false,
                },
            );
            return true;
        }
    }
    false
}

/// Launches an opportunistic fast transport drop of 2–3 Infantry onto an undefended Derrick.
fn try_launch_transport(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    heli: crate::observe::ObservedUnit,
    home: (f32, f32),
    enemy: (f32, f32),
    queue: &mut CmdQueue,
) -> bool {
    if heli.hp <= heli.max_hp * 0.85
        || heli.rocket_count < 10
        || obs.tick.saturating_sub(mem.last_transport_tick) <= 120 * 20
        || mem.mode != StrategicMode::Stage
    {
        return false;
    }
    let Some(drop_derrick) = obs
        .oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id)
        .filter(|d| {
            nearest_enemy_combat(obs, d.x, d.z, 32.0).is_none()
                && (d.x - home.0).hypot(d.z - home.1) > 75.0
        })
        .min_by(|a, b| {
            (a.x - enemy.0)
                .hypot(a.z - enemy.1)
                .total_cmp(&(b.x - enemy.0).hypot(b.z - enemy.1))
        })
    else {
        return false;
    };
    let mut ids: Vec<u32> = obs
        .my_units
        .iter()
        .filter(|u| {
            u.kind == UnitKind::Infantry
                && !u.is_garrisoned()
                && !u.is_docked()
                && (u.x - heli.x).hypot(u.z - heli.z) < 28.0
        })
        .take(3)
        .map(|u| u.id)
        .collect();
    if ids.len() < 2 {
        return false;
    }
    ids.push(heli.id);
    queue.push_sub(
        CommandPriority::TacticalMicro,
        60,
        CmdEffect::TransportLaunch {
            heli_id: heli.id,
            drop_pos: (drop_derrick.x, drop_derrick.z),
        },
        PlayerCommand::LoadTransport {
            player_id: obs.player_id,
            unit_ids: ids,
            target_id: heli.id,
            shift_queue: false,
        },
    );
    true
}

/// Sweeps an outer flank lane for anti-stealth (`8.0t` Forest / `18.0t` Crops) and Oil Derrick recon.
fn sweep_heli_flank(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    heli: crate::observe::ObservedUnit,
    home: (f32, f32),
    enemy: (f32, f32),
    queue: &mut CmdQueue,
) {
    let wp = crate::geo::flank_waypoint(
        obs,
        home.0,
        home.1,
        enemy.0,
        enemy.1,
        -mem.flank_sign,
        0.65,
        52.0,
    );
    let dest = obs
        .oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id)
        .min_by(|a, b| {
            (a.x - heli.x)
                .hypot(a.z - heli.z)
                .total_cmp(&(b.x - heli.x).hypot(b.z - heli.z))
        })
        .map_or(wp, |d| (d.x, d.z));
    queue.push_sub(
        CommandPriority::ArmyMovement,
        115,
        CmdEffect::HeliOrders(vec![heli.id], Some(HeliRole::Recon)),
        PlayerCommand::AttackMove {
            player_id: obs.player_id,
            unit_ids: vec![heli.id],
            x: dest.0,
            z: dest.1,
            shift_queue: false,
        },
    );
}

/// Calls tactical off-map Artillery (`$850`/`8.0s`) and Smoke (`$250`/`3.5s`).
/// Respects `saving_for` so support spending never delays Helipad or 2nd Factory completion.
fn plan_support_calls(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    params: &Params,
    saving_for: f32,
    queue: &mut CmdQueue,
) {
    let has_fac = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    if !has_fac {
        return;
    }
    let free_credits = (obs.economy.credits - saving_for).max(0.0);

    // 1. Tactical Smoke (`$250`, `25s` cd, `3.5s` delay): shield retreating Tanks facing >= 2 threats!
    if obs.economy.smoke_cooldown_sec <= 0.01 && free_credits >= COST_SMOKE + 180.0 {
        if let Some(hurt_tank) = obs.my_units.iter().find(|u| {
            u.kind == UnitKind::Tank
                && !u.is_docked()
                && u.hp < u.max_hp * 0.46
                && obs
                    .enemy_units
                    .iter()
                    .filter(|e| e.kind != UnitKind::Engineer && (e.x - u.x).hypot(e.z - u.z) <= 48.0)
                    .count()
                    >= 2
        }) {
            if let Some((threat, dist)) = nearest_enemy_combat(obs, hurt_tank.x, hurt_tank.z, 48.0) {
                if dist > 12.0 {
                    let sx = hurt_tank.x + (threat.x - hurt_tank.x) * 0.35;
                    let sz = hurt_tank.z + (threat.z - hurt_tank.z) * 0.35;
                    if obs.fow_at(sx, sz) != FowState::Unexplored {
                        mem.last_issued_smoke = true;
                        queue.push_sub(
                            CommandPriority::TacticalMicro,
                            42,
                            CmdEffect::SmokeSent,
                            PlayerCommand::SmokeCall {
                                player_id: obs.player_id,
                                x: sx,
                                z: sz,
                            },
                        );
                        return;
                    }
                }
            }
        }
    }

    // 2. Off-map Artillery (`$850`, `50s` cd, `8.0s` delay, `8.5t` visible scatter).
    // Uses `obs.economy.credits` when `saving_for == 850.0` (reserved specifically for Artillery!)
    // while still respecting Factory / Helipad / pending BuildOrder reserves!
    let arty_budget = if (saving_for - COST_ARTY).abs() < 1.0 {
        obs.economy.credits
    } else {
        free_credits
    };
    if obs.economy.artillery_cooldown_sec <= 0.01 && arty_budget >= COST_ARTY {
        if let Some((ax, az, _val)) =
            best_artillery_target(obs, params.artillery_min_value, 11.5)
        {
            mem.last_issued_arty = true;
            queue.push_sub(
                CommandPriority::TacticalMicro,
                44,
                CmdEffect::ArtillerySent,
                PlayerCommand::ArtilleryCall {
                    player_id: obs.player_id,
                    x: ax,
                    z: az,
                },
            );
        }
    }
}

/// Emits low-rate team `MapPing`s in 2v2 (`Defend`, `Attack`, `Scrap`).
fn plan_team_pings(obs: &BotObservation<'_>, mem: &TacticalMemory, queue: &mut CmdQueue) {
    if obs.ally_units.is_empty() && obs.ally_buildings.is_empty() {
        return;
    }
    if obs.tick.saturating_sub(mem.last_ping_tick) < 220 {
        return;
    }
    let home = mem.home(obs);
    if mem.mode == StrategicMode::Defend {
        if let Some((e, _)) = nearest_enemy_combat(obs, home.0, home.1, 48.0) {
            queue.push_sub(
                CommandPriority::Housekeeping,
                220,
                CmdEffect::PingSent,
                PlayerCommand::MapPing {
                    player_id: obs.player_id,
                    kind: MapPingKind::Defend,
                    x: e.x,
                    z: e.z,
                },
            );
            return;
        }
    }
    if let Some(big_scrap) = obs.visible_scrap.iter().find(|s| s.credit_value >= 400) {
        queue.push_sub(
            CommandPriority::Housekeeping,
            225,
            CmdEffect::PingSent,
            PlayerCommand::MapPing {
                player_id: obs.player_id,
                kind: MapPingKind::Scrap,
                x: big_scrap.x,
                z: big_scrap.z,
            },
        );
        return;
    }
    if mem.mode == StrategicMode::Push {
        if let Some((cx, cz)) = army_centroid(obs, Some(UnitKind::Tank)) {
            queue.push_sub(
                CommandPriority::Housekeeping,
                230,
                CmdEffect::PingSent,
                PlayerCommand::MapPing {
                    player_id: obs.player_id,
                    kind: MapPingKind::Attack,
                    x: cx,
                    z: cz,
                },
            );
        }
    }
}
