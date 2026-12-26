//! Infantry micro built for `ai3`:
//! - Fan-sector opening scouts to reveal Oil Derricks and enemy axis.
//! - `HoldFire` stealth spotters in Forest / CivilianBuildings (including `urban_desert` oasis parks) / Crops.
//! - `6.5t` anti-stealth sweeps against unheard/unseen shooters learned via `hear()`.
//! - Forward Bazooka screen (`31t` leading rockets, Fortify `0.095x` vs Tank shells; Tanks shoot cleanly over Inf!).
//! - Garrison defense & proactive eject before building collapse (`34%` HP).

use rts_sim::types::{PlayerCommand, ProjectileKind, UnitKind, NEUTRAL_ID};

use crate::apm::CommandPriority;
use crate::geo::StealthCover;
use crate::observe::BotObservation;

use super::cmd::{CmdEffect, CmdQueue};
use super::intel::{
    army_centroid, local_threat, nearest_enemy_combat, pick_focus_target, pick_scout_waypoint,
    safe_staging_point,
};
use super::memory::{InfRole, StrategicMode, TacticalMemory};

/// Coordinates all live, non-docked Infantry and owned garrisoned Civilian Buildings.
pub fn micro_infantry(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    queue: &mut CmdQueue,
) {
    let tick = obs.tick;
    eject_burning_garrisons(obs, queue);

    let infs: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked())
        .copied()
        .collect();
    if infs.is_empty() {
        return;
    }

    // Manage garrisoned Infantry HoldFire toggles cleanly without moving them.
    manage_garrisoned_hold_fire(obs, mem, &infs, queue);

    let mut field_infs: Vec<_> = infs.into_iter().filter(|u| !u.is_garrisoned()).collect();
    if field_infs.is_empty() {
        return;
    }

    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let tank_center = army_centroid(obs, Some(UnitKind::Tank));
    let has_tanks = tank_center.is_some();

    // Sort field Infantry closest-to-our-army first so forward spotter slots NEVER go to
    // stranded scouts sitting at the corners of the map (`alpine_village` seed=101 bug!).
    if let Some((tcx, tcz)) = tank_center {
        field_infs.sort_by(|a, b| {
            (a.x - tcx)
                .hypot(a.z - tcz)
                .total_cmp(&(b.x - tcx).hypot(b.z - tcz))
        });
    }

    // Early phase: fan out up to 3 scouts across angular sectors to reveal Oil Derricks.
    let early_scout_phase = tick < 130 * 20 && !has_tanks;
    let mut spotters_used = 0usize;
    let max_spotters = if early_scout_phase { 3 } else { 2 };
    let mut screen_group: Vec<u32> = Vec::new();
    let mut fortify_batch: Vec<u32> = Vec::new();
    let mut sweep_sent = false;

    // Look for an unseen shooter noise to flush with our `6.5t` anti-stealth Infantry detection.
    // Also spot for our Tanks when unseen `TankShell` fire hits our line from Fog!
    let stealth_noise = mem
        .noises
        .iter()
        .filter(|n| {
            tick.saturating_sub(n.heard_tick) <= 90
                && matches!(
                    n.kind,
                    ProjectileKind::Bazooka | ProjectileKind::RifleTracer | ProjectileKind::TankShell
                )
        })
        .find(|n| {
            !obs.enemy_units
                .iter()
                .any(|e| (e.x - n.x).hypot(e.z - n.z) < 7.0)
        })
        .copied();

    for inf in field_infs {
        let low_hp = inf.hp < inf.max_hp * 0.52;

        // 1. Tactical survival: pull back UNFORTIFIED low-HP Infantry so they heal (10s OOC -> 1 HP/s).
        // NEVER unpack a fortified Infantryman inside 48t of an enemy Tank (0.095x -> 1.0x = instant death!).
        let tank_threatening = nearest_enemy_combat(obs, inf.x, inf.z, 48.0)
            .is_some_and(|(e, _)| e.kind == UnitKind::Tank);
        if low_hp && !inf.is_fortified() && !inf.is_fortifying() && !tank_threatening && mem.ready(inf.id, tick, 40) {
            if let Some((threat, _dist)) = nearest_enemy_combat(obs, inf.x, inf.z, 22.0) {
                let dx = inf.x - threat.x;
                let dz = inf.z - threat.z;
                let len = dx.hypot(dz).max(0.1);
                let (rx, rz) = obs.find_nearest_fair_passable(
                    UnitKind::Infantry,
                    inf.x + (dx / len) * 16.0,
                    inf.z + (dz / len) * 16.0,
                    8,
                );
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    70,
                    CmdEffect::InfOrders(vec![inf.id], Some(InfRole::Retreat)),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        x: rx,
                        z: rz,
                        shift_queue: false,
                    },
                );
                continue;
            }
        }

        // 2. Early scouting fan to discover Oil Derricks & enemy base direction.
        // Immediately recall scouts home if our base is under attack (`Defend`)!
        if early_scout_phase && mem.mode != StrategicMode::Defend && spotters_used < max_spotters {
            spotters_used += 1;
            let sector = *mem.inf_sector.entry(inf.id).or_insert_with(|| {
                let s = mem.next_sector;
                mem.next_sector += 1;
                s
            });
            if !mem.ready(inf.id, tick, if inf.is_moving() { 75 } else { 45 }) {
                continue;
            }
            // If scout spots enemy combat units close by, park in HoldFire stealth cover instead of feeding!
            if let Some((threat, dist)) = nearest_enemy_combat(obs, inf.x, inf.z, 26.0) {
                if dist < 26.0 {
                    send_to_stealth_cover(obs, mem, inf, threat.x, threat.z, true, queue);
                    continue;
                }
            }
            let wp = pick_scout_waypoint(obs, home, enemy, sector);
            queue.push_sub(
                CommandPriority::ArmyMovement,
                110,
                CmdEffect::InfOrders(vec![inf.id], Some(InfRole::Scout)),
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![inf.id],
                    x: wp.0,
                    z: wp.1,
                    shift_queue: false,
                },
            );
            continue;
        }

        // 3. Anti-stealth & counter-spot sweep: flush hidden shooters heard via `hear()`.
        if !sweep_sent && !early_scout_phase {
            if let Some(n) = stealth_noise {
                let dist = (n.x - inf.x).hypot(n.z - inf.z);
                if dist < 60.0 && mem.ready(inf.id, tick, 45) {
                    sweep_sent = true;
                    let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Infantry, n.x, n.z, 8);
                    queue.push_sub(
                        CommandPriority::TacticalMicro,
                        60,
                        CmdEffect::InfOrders(vec![inf.id], Some(InfRole::Sweep)),
                        PlayerCommand::AttackMove {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            x: sx,
                            z: sz,
                            shift_queue: false,
                        },
                    );
                    continue;
                }
            }
        }

        // 1b. Recall stranded/corner fortified scouts back to our Tank front!
        // Fixes the `alpine_village` seed=101 bug where scouts stayed fortified at `(13,1)` all game!
        if !early_scout_phase {
            if let Some((tcx, tcz)) = tank_center {
                let d_army = (inf.x - tcx).hypot(inf.z - tcz);
                let any_enemy_near = nearest_enemy_combat(obs, inf.x, inf.z, 46.0).is_some();
                if d_army > 52.0 && !any_enemy_near {
                    screen_group.push(inf.id);
                    continue;
                }
            }
        }

        // 4. Forward stealth spotter in Forest / CivilianBuilding / Crops strictly NEAR & AHEAD of our army!
        let near_army = tank_center.is_none_or(|(tcx, tcz)| (inf.x - tcx).hypot(inf.z - tcz) <= 50.0);
        if spotters_used < max_spotters && near_army {
            spotters_used += 1;
            // Survival FIRST: if enemy armor threatens this spotter, Fortify immediately (0.095x dmg!).
            let armor_threat = obs
                .enemy_units
                .iter()
                .filter(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter))
                .map(|e| (e.x - inf.x).hypot(e.z - inf.z))
                .fold(f32::INFINITY, f32::min);
            if armor_threat <= 49.0 && !inf.is_fortified() && !inf.is_fortifying() {
                fortify_batch.push(inf.id);
                continue;
            }
            let anchor = tank_center.unwrap_or_else(|| safe_staging_point(obs, home, enemy, 0.36));
            let dir_x = enemy.0 - anchor.0;
            let dir_z = enemy.1 - anchor.1;
            let len = dir_x.hypot(dir_z).max(1.0);
            let ux = dir_x / len;
            let uz = dir_z / len;
            let look_x = anchor.0 + ux * 26.0;
            let look_z = anchor.1 + uz * 26.0;

            let threat_here = local_threat(obs, mem, inf.x, inf.z, 34.0);
            let very_close = nearest_enemy_combat(obs, inf.x, inf.z, 9.5).is_some();
            let has_support = obs.my_units.iter().any(|u| {
                (u.kind == UnitKind::Tank || u.kind == UnitKind::Helicopter)
                    && (u.x - inf.x).hypot(u.z - inf.z) < 46.0
            });
            // Keep up to 2 forward stealth spotters on HoldFire whenever Tanks back them up
            // (fires zero shots -> invisible at 3.2t detect radius -> feeds 48t Tank cannons!).
            let is_stealth_spotter = spotters_used <= 2 && !very_close;
            if mem.ready(inf.id, tick, 32) {
                let want_hf = (is_stealth_spotter || !has_support)
                    && !very_close
                    && (threat_here > 0.7 || armor_threat <= 54.0)
                    && !inf.is_hold_fire();
                let want_open = (very_close || (!is_stealth_spotter && has_support) || threat_here < 0.25)
                    && inf.is_hold_fire();
                if want_hf || want_open {
                    queue.push_sub(
                        CommandPriority::TacticalMicro,
                        66,
                        CmdEffect::UnitOrders(vec![inf.id]),
                        PlayerCommand::HoldFire {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            enable: Some(want_hf),
                        },
                    );
                    continue;
                }
            }
            let inf_ahead = (inf.x - anchor.0) * ux + (inf.z - anchor.1) * uz;
            // Opportunistically garrison intact forward Civilian Buildings (3.2t stealth + vision/range bonus!).
            if !inf.is_moving() && !inf.is_fortified() && !inf.is_fortifying() && mem.ready(inf.id, tick, 60) {
                if try_garrison_forward(obs, inf, anchor, (ux, uz), queue) {
                    continue;
                }
                if inf_ahead < 10.0 && threat_here < 1.2 {
                    send_to_stealth_cover(obs, mem, inf, look_x, look_z, !has_support || is_stealth_spotter, queue);
                } else {
                    fortify_batch.push(inf.id);
                }
            }
            continue;
        }

        // 5. Anti-armor Bazooka Fortify reaction (`0.095x` vs Tank shells + instant `31t` Bazookas!).
        // Also batch-fortify when any enemy combat cluster enters `38t` (0.34x dmg vs rifles!).
        if !inf.is_fortified() && !inf.is_fortifying() && mem.ready(inf.id, tick, 24) {
            let armor_near = obs
                .enemy_units
                .iter()
                .filter(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter))
                .map(|e| (e.x - inf.x).hypot(e.z - inf.z))
                .fold(f32::INFINITY, f32::min);
            let inf_threat = local_threat(obs, mem, inf.x, inf.z, 32.0);
            if armor_near <= 50.0 || inf_threat >= 2.2 {
                fortify_batch.push(inf.id);
                continue;
            }
        }

        // 6. Keep fortified Infantry dug in while armor threatens within 49t; only advance when clear!
        let armor_close = nearest_enemy_combat(obs, inf.x, inf.z, 49.0)
            .is_some_and(|(e, _)| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter));
        if (!inf.is_fortified() && !inf.is_fortifying())
            || (!armor_close && matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn))
        {
            screen_group.push(inf.id);
        } else if let Some(tid) = pick_focus_target(obs, inf.x, inf.z, 32.0, true) {
            if mem.ready(inf.id, tick, 40) {
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    75,
                    CmdEffect::InfOrders(vec![inf.id], Some(InfRole::Screen)),
                    PlayerCommand::AttackEntity {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        target_id: tid,
                        shift_queue: false,
                    },
                );
            }
        }
    }

    // Emit a single batched Fortify command (saves massive APM while keeping the whole screen alive!).
    if !fortify_batch.is_empty() {
        queue.push_sub(
            CommandPriority::CriticalSurvival,
            36,
            CmdEffect::InfOrders(fortify_batch.clone(), Some(InfRole::Screen)),
            PlayerCommand::Fortify {
                player_id: obs.player_id,
                unit_ids: fortify_batch,
                enable: Some(true),
                shift_queue: false,
            },
        );
    }

    // Batch-issue a single APM-cheap screen move ahead of our Tank line.
    if !screen_group.is_empty() && tick.saturating_sub(mem.last_inf_group_tick) >= 60 {
        let anchor = tank_center.unwrap_or_else(|| safe_staging_point(obs, home, enemy, 0.28));
        let (tx, tz) = match mem.mode {
            StrategicMode::Defend => {
                if let Some((e, _)) = nearest_enemy_combat(obs, home.0, home.1, 65.0) {
                    (e.x, e.z)
                } else {
                    anchor
                }
            }
            StrategicMode::Push | StrategicMode::AllIn => {
                let dx = enemy.0 - anchor.0;
                let dz = enemy.1 - anchor.1;
                let len = dx.hypot(dz).max(1.0);
                // Lead +12t ahead of Tanks — enough for 39-48t vision while surviving in Tank support!
                (anchor.0 + (dx / len) * 12.0, anchor.1 + (dz / len) * 12.0)
            }
            _ => {
                let dx = enemy.0 - anchor.0;
                let dz = enemy.1 - anchor.1;
                let len = dx.hypot(dz).max(1.0);
                (anchor.0 + (dx / len) * 12.0, anchor.1 + (dz / len) * 12.0)
            }
        };
        let (gx, gz) = obs.find_nearest_fair_passable(UnitKind::Infantry, tx, tz, 10);
        mem.last_inf_group_tick = tick;
        queue.push_sub(
            CommandPriority::ArmyMovement,
            105,
            CmdEffect::InfOrders(screen_group.clone(), Some(InfRole::Screen)),
            PlayerCommand::AttackMove {
                player_id: obs.player_id,
                unit_ids: screen_group,
                x: gx,
                z: gz,
                shift_queue: false,
            },
        );
    }
}

/// Ejects friendly Infantry from Civilian Buildings dropping below `34%` HP before collapse.
fn eject_burning_garrisons(obs: &BotObservation<'_>, queue: &mut CmdQueue) {
    for b in &obs.civilian_buildings {
        if b.team == obs.team_id && b.garrison_count > 0 && b.hp < b.max_hp * 0.34 {
            queue.push_sub(
                CommandPriority::CriticalSurvival,
                15,
                CmdEffect::None,
                PlayerCommand::Ungarrison {
                    player_id: obs.player_id,
                    building_id: b.id,
                },
            );
        }
    }
}

/// Opens fire from garrisons only when enemy rushes dangerously close; otherwise stay stealthed
/// (`HoldFire`) so our garrison continuously spots `48t` Tank cannons for free!
fn manage_garrisoned_hold_fire(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    infs: &[crate::observe::ObservedUnit],
    queue: &mut CmdQueue,
) {
    let tick = obs.tick;
    for inf in infs {
        if !inf.is_garrisoned() || !mem.ready(inf.id, tick, 40) {
            continue;
        }
        let enemy_close = nearest_enemy_combat(obs, inf.x, inf.z, 26.0);
        let want_open = enemy_close.is_some_and(|(_, d)| d < 12.0);
        let want_hf = enemy_close.is_some_and(|(_, d)| d >= 14.0) && !inf.is_hold_fire();
        if (want_open && inf.is_hold_fire()) || want_hf {
            queue.push_sub(
                CommandPriority::TacticalMicro,
                62,
                CmdEffect::UnitOrders(vec![inf.id]),
                PlayerCommand::HoldFire {
                    player_id: obs.player_id,
                    unit_ids: vec![inf.id],
                    enable: Some(want_hf),
                },
            );
        }
    }
}

/// Sends a spotter into the nearest intact neutral/friendly Civilian Building ahead of our anchor.
fn try_garrison_forward(
    obs: &BotObservation<'_>,
    inf: crate::observe::ObservedUnit,
    anchor: (f32, f32),
    dir: (f32, f32),
    queue: &mut CmdQueue,
) -> bool {
    let Some(bldg) = obs
        .civilian_buildings
        .iter()
        .filter(|b| {
            b.kind.is_civilian()
                && (b.team == NEUTRAL_ID || b.team == obs.team_id)
                && b.hp > b.max_hp * 0.45
                && b.garrison_count < 6
        })
        .filter(|b| {
            let d_inf = (b.x - inf.x).hypot(b.z - inf.z);
            let fwd = (b.x - anchor.0) * dir.0 + (b.z - anchor.1) * dir.1;
            d_inf < 44.0 && fwd >= -2.0 && fwd <= 46.0
        })
        .min_by(|a, b| {
            let fa = (a.x - anchor.0) * dir.0 + (a.z - anchor.1) * dir.1;
            let fb = (b.x - anchor.0) * dir.0 + (b.z - anchor.1) * dir.1;
            let sa = (a.x - inf.x).hypot(a.z - inf.z) - fa * 0.35;
            let sb = (b.x - inf.x).hypot(b.z - inf.z) - fb * 0.35;
            sa.total_cmp(&sb)
        })
    else {
        return false;
    };
    queue.push_sub(
        CommandPriority::TacticalMicro,
        70,
        CmdEffect::InfOrders(vec![inf.id], Some(InfRole::Garrison)),
        PlayerCommand::Garrison {
            player_id: obs.player_id,
            unit_ids: vec![inf.id],
            building_id: bldg.id,
            shift_queue: false,
        },
    );
    true
}

/// Moves an Infantry unit into the best nearby stealth cover (Forest > Civilian > Crops).
fn send_to_stealth_cover(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    inf: crate::observe::ObservedUnit,
    target_x: f32,
    target_z: f32,
    hold_fire: bool,
    queue: &mut CmdQueue,
) {
    let Some(cover) = crate::geo::find_nearest_stealth_cover(obs, target_x, target_z, 20.0) else {
        // Fallback: move directly to forward spotting point so we still feed 48t Tank cannons!
        let (fx, fz) = obs.find_nearest_fair_passable(UnitKind::Infantry, target_x, target_z, 8);
        if (fx - inf.x).hypot(fz - inf.z) > 6.0 {
            queue.push_sub(
                CommandPriority::ArmyMovement,
                108,
                CmdEffect::InfOrders(vec![inf.id], Some(InfRole::Spotter)),
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![inf.id],
                    x: fx,
                    z: fz,
                    shift_queue: false,
                },
            );
        }
        return;
    };
    match cover {
        StealthCover::CivilianBuilding { id, x, z } => {
            // Only garrison intact neutral or own-team Civilian Buildings when no friendly Tank screen is near.
            let already_close = (x - inf.x).hypot(z - inf.z) < 28.0;
            let ok = obs.civilian_buildings.iter().any(|b| {
                b.id == id
                    && b.kind.is_civilian()
                    && (b.team == NEUTRAL_ID || b.team == obs.team_id)
                    && b.hp > b.max_hp * 0.50
                    && b.garrison_count < 6
            });
            if ok && already_close {
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    72,
                    CmdEffect::InfOrders(vec![inf.id], Some(InfRole::Garrison)),
                    PlayerCommand::Garrison {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        building_id: id,
                        shift_queue: false,
                    },
                );
            } else if !inf.is_fortified() && !inf.is_fortifying() {
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    74,
                    CmdEffect::InfOrders(vec![inf.id], Some(InfRole::Spotter)),
                    PlayerCommand::Fortify {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        enable: Some(true),
                        shift_queue: false,
                    },
                );
            }
        }
        StealthCover::Forest(fx, fz) | StealthCover::Crops(fx, fz) => {
            if (fx - inf.x).hypot(fz - inf.z) < 3.5 {
                if !inf.is_fortified() && !inf.is_fortifying() && mem.ready(inf.id, obs.tick, 35) {
                    queue.push_sub(
                        CommandPriority::TacticalMicro,
                        74,
                        CmdEffect::InfOrders(vec![inf.id], Some(InfRole::Spotter)),
                        PlayerCommand::Fortify {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            enable: Some(true),
                            shift_queue: false,
                        },
                    );
                } else if hold_fire && !inf.is_hold_fire() && mem.ready(inf.id, obs.tick, 35) {
                    queue.push_sub(
                        CommandPriority::TacticalMicro,
                        74,
                        CmdEffect::UnitOrders(vec![inf.id]),
                        PlayerCommand::HoldFire {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            enable: Some(true),
                        },
                    );
                }
            } else {
                queue.push_sub(
                    CommandPriority::ArmyMovement,
                    108,
                    CmdEffect::InfOrders(vec![inf.id], Some(InfRole::Spotter)),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        x: fx,
                        z: fz,
                        shift_queue: false,
                    },
                );
            }
        }
    }
}
