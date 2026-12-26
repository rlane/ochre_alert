//! Engineer micro: rapid building assist, combat-repair awareness, Derrick capture,
//! dedicated combat medic/salvage support, Tank field repair, and `EngineerAutoMode`.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedScrap, ObservedUnit};

use super::cmd::{CmdEffect, CmdQueue};
use super::intel::{
    army_centroid, best_derrick_for_engineer, is_safe_for_engineer, local_friendly_power,
    local_threat, nearest_enemy_combat, pick_scout_waypoint,
};
use super::memory::{EngRole, TacticalMemory};

/// Shared per-tick Engineer coordination state.
struct EngCtx {
    home: (f32, f32),
    tank_center: Option<(f32, f32)>,
    unfinished: Option<ObservedBuilding>,
    damaged_bldg: Option<ObservedBuilding>,
    max_builders: usize,
    fac_complete: bool,
    my_derricks: usize,
    total_engs: usize,
    builders_assigned: usize,
    repairers_assigned: usize,
    medic_assigned: bool,
    salvage_claimed: Vec<u32>,
}

/// Coordinates all live, non-docked Engineers for the current tick.
pub fn micro_engineers(obs: &BotObservation<'_>, mem: &mut TacticalMemory, queue: &mut CmdQueue) {
    let home = mem.home(obs);
    let unfinished = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind.is_production() && !b.is_complete())
        .min_by_key(|b| match b.kind {
            BuildingKind::Factory => 0,
            BuildingKind::Helipad => 1,
            _ => 2,
        })
        .copied();
    let damaged_bldg = find_damaged_building(obs);

    let mut engs: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned())
        .copied()
        .collect();
    engs.sort_by(|a, b| {
        (a.x - home.0)
            .hypot(a.z - home.1)
            .total_cmp(&(b.x - home.0).hypot(b.z - home.1))
    });

    let mut ctx = EngCtx {
        home,
        tank_center: army_centroid(obs, Some(UnitKind::Tank)),
        unfinished,
        damaged_bldg,
        max_builders: if unfinished.is_some_and(|b| b.kind == BuildingKind::Factory) {
            3
        } else {
            2
        },
        fac_complete: obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory && b.is_complete()),
        my_derricks: obs
            .oil_derricks
            .iter()
            .filter(|d| d.team == obs.team_id)
            .count(),
        total_engs: engs.len(),
        builders_assigned: 0,
        repairers_assigned: 0,
        medic_assigned: false,
        salvage_claimed: Vec::new(),
    };

    for eng in engs {
        dispatch_engineer(obs, mem, eng, &mut ctx, queue);
    }
}

/// Finds the highest-priority damaged friendly production or garrisoned civilian building.
fn find_damaged_building(obs: &BotObservation<'_>) -> Option<ObservedBuilding> {
    obs.my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .filter(|b| b.kind.is_production() && b.is_damaged())
        .min_by(|a, b| (a.hp / a.max_hp.max(1.0)).total_cmp(&(b.hp / b.max_hp.max(1.0))))
        .or_else(|| {
            obs.civilian_buildings
                .iter()
                .filter(|b| b.team == obs.team_id && b.garrison_count > 0 && b.hp < b.max_hp * 0.62)
                .min_by(|a, b| (a.hp / a.max_hp.max(1.0)).total_cmp(&(b.hp / b.max_hp.max(1.0))))
        })
        .copied()
}

/// Runs priority assignment for a single Engineer.
fn dispatch_engineer(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    eng: ObservedUnit,
    ctx: &mut EngCtx,
    queue: &mut CmdQueue,
) {
    if mem.pending_build.is_some_and(|pb| pb.eng_id == eng.id) {
        return;
    }
    if try_retreat_engineer(obs, mem, eng, queue) || !mem.ready(eng.id, obs.tick, 55) {
        return;
    }
    if try_prefactory_recall(obs, mem, eng, ctx, queue)
        || try_assist_build(obs, mem, eng, ctx, queue)
        || try_repair_building(obs, mem, eng, ctx, queue)
        || try_combat_medic(obs, mem, eng, ctx, queue)
    {
        return;
    }
    // Once base Derricks are secured (2+ in 2v2, 3+ in 1v1), prioritize safe nearby scrap
    // before marching 70t across the map toward contested Derricks!
    let scrap_first = ctx.my_derricks >= if obs.ally_units.is_empty() { 3 } else { 2 }
        && obs.visible_scrap.iter().any(|s| {
            s.credit_value >= 200
                && (s.x - eng.x).hypot(s.z - eng.z) < 52.0
                && is_safe_for_engineer(obs, mem, s.x, s.z, 40.0)
        });
    if scrap_first {
        if try_salvage_scrap(obs, mem, eng, ctx, queue) {
            return;
        }
    }
    if try_capture_derrick(obs, mem, eng, queue)
        || try_salvage_scrap(obs, mem, eng, ctx, queue)
        || try_field_repair_tank(obs, mem, eng, queue)
        || try_early_lateral_probe(obs, mem, eng, ctx, queue)
    {
        return;
    }
    enable_auto_mode(obs, eng, ctx, queue);
}

/// Retreats an unshielded Engineer when enemy fire enters `26t`.
fn try_retreat_engineer(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    eng: ObservedUnit,
    queue: &mut CmdQueue,
) -> bool {
    // Keep Engineers strictly out of unshielded fire; do NOT blacklist safe battlefield scrap!
    let Some((threat, dist)) = nearest_enemy_combat(obs, eng.x, eng.z, 38.0) else {
        return false;
    };
    let shielded = local_friendly_power(obs, eng.x, eng.z, 36.0)
        >= local_threat(obs, mem, eng.x, eng.z, 40.0) * 1.35
        && dist > 20.0;
    if shielded || !mem.ready(eng.id, obs.tick, 35) {
        return false;
    }
    if dist < 28.0 {
        mem.mark_danger_zone(eng.x, eng.z, obs.tick);
    }
    let dx = eng.x - threat.x;
    let dz = eng.z - threat.z;
    let len = dx.hypot(dz).max(0.1);
    let (rx, rz) = obs.find_nearest_fair_passable(
        UnitKind::Engineer,
        eng.x + (dx / len) * 20.0,
        eng.z + (dz / len) * 20.0,
        8,
    );
    queue.push_sub(
        CommandPriority::CriticalSurvival,
        30,
        CmdEffect::EngRole(eng.id, EngRole::Retreat, None),
        PlayerCommand::Move {
            player_id: obs.player_id,
            unit_ids: vec![eng.id],
            x: rx,
            z: rz,
            shift_queue: false,
        },
    );
    true
}

/// Recalls one free Engineer home once credits approach `$1600` pre-Factory so Fac1 starts immediately.
fn try_prefactory_recall(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    eng: ObservedUnit,
    ctx: &mut EngCtx,
    queue: &mut CmdQueue,
) -> bool {
    let has_any_fac = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory);
    if has_any_fac
        || obs.economy.credits < 1650.0
        || ctx.unfinished.is_some()
        || ctx.builders_assigned > 0
        || (eng.x - ctx.home.0).hypot(eng.z - ctx.home.1) <= 20.0
        || (eng.is_working()
            && mem.eng_roles.get(&eng.id) == Some(&EngRole::CaptureDerrick)
            && obs.economy.credits < 2200.0)
    {
        return false;
    }
    ctx.builders_assigned += 1;
    queue.push_sub(
        CommandPriority::MacroProduction,
        32,
        CmdEffect::EngRole(eng.id, EngRole::Build, None),
        PlayerCommand::Move {
            player_id: obs.player_id,
            unit_ids: vec![eng.id],
            x: ctx.home.0,
            z: ctx.home.1,
            shift_queue: false,
        },
    );
    true
}

/// Assigns up to `max_builders` Engineers to accelerate unfinished production buildings.
fn try_assist_build(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    eng: ObservedUnit,
    ctx: &mut EngCtx,
    queue: &mut CmdQueue,
) -> bool {
    let Some(ub) = ctx.unfinished else {
        return false;
    };
    let dist = (ub.x - eng.x).hypot(ub.z - eng.z);
    let max_assist_dist = if ub.kind == BuildingKind::Factory {
        105.0
    } else {
        68.0
    };
    let already_capping_far = mem.eng_roles.get(&eng.id) == Some(&EngRole::CaptureDerrick)
        && eng.is_working()
        && dist > 48.0;
    let already_on_it = eng.is_working() && mem.eng_targets.get(&eng.id) == Some(&ub.id);
    if ctx.builders_assigned >= ctx.max_builders
        || already_capping_far
        || (dist >= max_assist_dist && !already_on_it)
    {
        return false;
    }
    ctx.builders_assigned += 1;
    if !already_on_it {
        queue.push_sub(
            CommandPriority::MacroProduction,
            35,
            CmdEffect::EngRole(eng.id, EngRole::Build, Some(ub.id)),
            PlayerCommand::RepairOrAssist {
                player_id: obs.player_id,
                engineer_ids: vec![eng.id],
                building_id: ub.id,
                shift_queue: false,
            },
        );
    }
    true
}

/// Repairs damaged friendly structures while respecting the `40%` combat-repair throttle.
fn try_repair_building(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    eng: ObservedUnit,
    ctx: &mut EngCtx,
    queue: &mut CmdQueue,
) -> bool {
    let Some(db) = ctx.damaged_bldg else {
        return false;
    };
    let under_fire = local_threat(obs, mem, db.x, db.z, 34.0) > 6.0;
    let max_rep = if under_fire { 1 } else { 2 };
    let dist = (db.x - eng.x).hypot(db.z - eng.z);
    let already_on_it = eng.is_working() && mem.eng_targets.get(&eng.id) == Some(&db.id);
    if ctx.repairers_assigned >= max_rep || dist >= 58.0 {
        return false;
    }
    ctx.repairers_assigned += 1;
    if !already_on_it {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            40,
            CmdEffect::EngRole(eng.id, EngRole::Repair, Some(db.id)),
            PlayerCommand::RepairOrAssist {
                player_id: obs.player_id,
                engineer_ids: vec![eng.id],
                building_id: db.id,
                shift_queue: false,
            },
        );
    }
    true
}

/// Dedicates one midgame Engineer behind our Tank line for instant scrap salvage & field repair.
fn try_combat_medic(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    eng: ObservedUnit,
    ctx: &mut EngCtx,
    queue: &mut CmdQueue,
) -> bool {
    let want_medic = !ctx.medic_assigned
        && ctx.fac_complete
        && ctx.total_engs >= 2
        && (ctx.my_derricks >= 3 || best_derrick_for_engineer(obs, mem, &eng).is_none());
    let Some((tcx, tcz)) = ctx.tank_center.filter(|_| want_medic) else {
        return false;
    };
    ctx.medic_assigned = true;

    let active_repair =
        eng.is_working() && mem.eng_roles.get(&eng.id) == Some(&EngRole::FieldRepair);
    if active_repair && !mem.ready(eng.id, obs.tick, 65) {
        return true;
    }
    if let Some(scrap) = best_scrap_for_engineer(obs, mem, &eng, &ctx.salvage_claimed) {
        if (scrap.x - tcx).hypot(scrap.z - tcz) < 64.0
            || (scrap.x - eng.x).hypot(scrap.z - eng.z) < 58.0
        {
            ctx.salvage_claimed.push(scrap.id);
            let same = mem.eng_roles.get(&eng.id) == Some(&EngRole::Salvage)
                && mem.eng_targets.get(&eng.id) == Some(&scrap.id);
            if !same {
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    42,
                    CmdEffect::EngRole(eng.id, EngRole::Salvage, Some(scrap.id)),
                    PlayerCommand::CollectScrap {
                        player_id: obs.player_id,
                        engineer_ids: vec![eng.id],
                        scrap_id: scrap.id,
                        x: scrap.x,
                        z: scrap.z,
                        radius: 40.0,
                        shift_queue: false,
                    },
                );
            }
            return true;
        }
    }
    if let Some(tank) = obs
        .my_units
        .iter()
        .chain(obs.ally_units.iter())
        .filter(|u| {
            // Field repair caps at 50% HP (`game_vars.toml`); never chase 55-65% HP Tanks!
            u.kind == UnitKind::Tank
                && !u.is_docked()
                && u.hp < u.max_hp * 0.49
                && is_safe_for_engineer(obs, mem, u.x, u.z, 32.0)
        })
        .min_by(|a, b| (a.hp / a.max_hp).total_cmp(&(b.hp / b.max_hp)))
    {
        let same = mem.eng_roles.get(&eng.id) == Some(&EngRole::FieldRepair)
            && mem.eng_targets.get(&eng.id) == Some(&tank.id);
        if !same {
            queue.push_sub(
                CommandPriority::TacticalMicro,
                44,
                CmdEffect::EngRole(eng.id, EngRole::FieldRepair, Some(tank.id)),
                PlayerCommand::RepairUnit {
                    player_id: obs.player_id,
                    engineer_ids: vec![eng.id],
                    unit_id: tank.id,
                    shift_queue: false,
                },
            );
        }
        return true;
    }
    let dx = ctx.home.0 - tcx;
    let dz = ctx.home.1 - tcz;
    let len = dx.hypot(dz).max(1.0);
    // Keep medic safely 20t behind our Tank centroid (away from enemy cannons/splash!).
    let (sx, sz) = obs.find_nearest_fair_passable(
        UnitKind::Engineer,
        tcx + (dx / len) * 20.0,
        tcz + (dz / len) * 20.0,
        8,
    );
    if (eng.x - sx).hypot(eng.z - sz) > 14.0 && mem.ready(eng.id, obs.tick, 95) {
        queue.push_sub(
            CommandPriority::ArmyMovement,
            118,
            CmdEffect::EngRole(eng.id, EngRole::FieldRepair, None),
            PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: vec![eng.id],
                x: sx,
                z: sz,
                shift_queue: false,
            },
        );
        return true;
    }
    false
}

/// Captures or contests the best safe Oil Derrick.
fn try_capture_derrick(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    eng: ObservedUnit,
    queue: &mut CmdQueue,
) -> bool {
    let already_capping = (eng.is_working() || eng.is_moving())
        && mem.eng_roles.get(&eng.id) == Some(&EngRole::CaptureDerrick)
        && mem.eng_targets.get(&eng.id).is_some_and(|bid| {
            obs.oil_derricks
                .iter()
                .any(|d| d.id == *bid && d.team != obs.team_id)
        });
    if already_capping {
        return true;
    }
    let Some(derrick) = best_derrick_for_engineer(obs, mem, &eng) else {
        return false;
    };
    queue.push_sub(
        CommandPriority::TacticalMicro,
        45,
        CmdEffect::EngRole(eng.id, EngRole::CaptureDerrick, Some(derrick.id)),
        PlayerCommand::RepairOrAssist {
            player_id: obs.player_id,
            engineer_ids: vec![eng.id],
            building_id: derrick.id,
            shift_queue: false,
        },
    );
    true
}

/// Salvages safe visible scrap piles (`$200`/Tank, `$275`/Heli).
fn try_salvage_scrap(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    eng: ObservedUnit,
    ctx: &mut EngCtx,
    queue: &mut CmdQueue,
) -> bool {
    let already_salvaging = (eng.is_working() || eng.is_moving())
        && mem.eng_roles.get(&eng.id) == Some(&EngRole::Salvage)
        && mem
            .eng_targets
            .get(&eng.id)
            .is_some_and(|sid| obs.visible_scrap.iter().any(|s| s.id == *sid));
    if already_salvaging {
        return true;
    }
    let Some(scrap) = best_scrap_for_engineer(obs, mem, &eng, &ctx.salvage_claimed) else {
        return false;
    };
    ctx.salvage_claimed.push(scrap.id);
    if mem.ready(eng.id, obs.tick, 55) {
        let safe_wide = nearest_enemy_combat(obs, scrap.x, scrap.z, 54.0).is_none();
        let rad = if safe_wide { 36.0 } else { 26.0 };
        queue.push_sub(
            CommandPriority::TacticalMicro,
            46,
            CmdEffect::EngRole(eng.id, EngRole::Salvage, Some(scrap.id)),
            // Bounded area-reclaim sweeps adjacent wrecks without pulling Engineers 52t into FoW!
            PlayerCommand::CollectScrap {
                player_id: obs.player_id,
                engineer_ids: vec![eng.id],
                scrap_id: 0,
                x: scrap.x,
                z: scrap.z,
                radius: rad,
                shift_queue: false,
            },
        );
    }
    true
}

/// Field-repairs nearby damaged friendly or allied Tanks (`28 HP/s` up to `50%` HP).
fn try_field_repair_tank(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    eng: ObservedUnit,
    queue: &mut CmdQueue,
) -> bool {
    let Some(tank) = obs
        .my_units
        .iter()
        .chain(obs.ally_units.iter())
        .filter(|u| {
            // Field repair caps at 50% HP (`game_vars.toml`).
            u.kind == UnitKind::Tank
                && !u.is_docked()
                && u.hp < u.max_hp * 0.49
                && (u.x - eng.x).hypot(u.z - eng.z) < 68.0
                && is_safe_for_engineer(obs, mem, u.x, u.z, 32.0)
        })
        .min_by(|a, b| (a.hp / a.max_hp).total_cmp(&(b.hp / b.max_hp)))
    else {
        return false;
    };
    if mem.eng_targets.get(&eng.id) != Some(&tank.id) {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            58,
            CmdEffect::EngRole(eng.id, EngRole::FieldRepair, Some(tank.id)),
            PlayerCommand::RepairUnit {
                player_id: obs.player_id,
                engineer_ids: vec![eng.id],
                unit_id: tank.id,
                shift_queue: false,
            },
        );
    }
    true
}

/// Sends idle Engineers laterally to locate hidden home Oil Derricks only after Barracks is up.
fn try_early_lateral_probe(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    eng: ObservedUnit,
    ctx: &EngCtx,
    queue: &mut CmdQueue,
) -> bool {
    let has_complete_bar = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Barracks && b.is_complete());
    if !has_complete_bar
        || obs.tick >= 90 * 20
        || obs.oil_derricks.len() >= 2
        || eng.is_moving()
        || eng.is_working()
    {
        return false;
    }
    let enemy = mem.enemy_anchor(obs);
    let side_idx = eng.id as usize % 2;
    let wp = pick_scout_waypoint(obs, ctx.home, enemy, side_idx);
    let (wx, wz) = obs.find_nearest_fair_passable(UnitKind::Engineer, wp.0, wp.1, 8);
    queue.push_sub(
        CommandPriority::ArmyMovement,
        120,
        CmdEffect::EngRole(eng.id, EngRole::AutoMode, None),
        PlayerCommand::Move {
            player_id: obs.player_id,
            unit_ids: vec![eng.id],
            x: wx,
            z: wz,
            shift_queue: false,
        },
    );
    true
}

/// Enables zero-APM auto-repair/auto-reclaim centered toward the active battlefront.
fn enable_auto_mode(
    obs: &BotObservation<'_>,
    eng: ObservedUnit,
    ctx: &EngCtx,
    queue: &mut CmdQueue,
) {
    if eng.auto_mode_enabled || eng.is_busy {
        return;
    }
    let (rcx, rcz) = ctx
        .tank_center
        .map_or(ctx.home, |(tx, tz)| (0.5 * (ctx.home.0 + tx), 0.5 * (ctx.home.1 + tz)));
    queue.push_sub(
        CommandPriority::Housekeeping,
        190,
        CmdEffect::EngRole(eng.id, EngRole::AutoMode, None),
        PlayerCommand::EngineerAutoMode {
            player_id: obs.player_id,
            engineer_ids: vec![eng.id],
            auto_repair: true,
            auto_reclaim: true,
            reclaim_center_x: rcx,
            reclaim_center_z: rcz,
            reclaim_radius: 64.0,
        },
    );
}

/// Finds the safest high-value visible scrap pile not already claimed by another Engineer.
fn best_scrap_for_engineer(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    eng: &ObservedUnit,
    claimed: &[u32],
) -> Option<ObservedScrap> {
    obs.visible_scrap
        .iter()
        .filter(|s| !claimed.contains(&s.id))
        .filter(|s| {
            let threat = local_threat(obs, mem, s.x, s.z, 40.0);
            let friendly = local_friendly_power(obs, s.x, s.z, 40.0);
            if mem.in_danger_zone(s.x, s.z, obs.tick, 30.0) && friendly < threat + 6.0 {
                return false;
            }
            if threat < 0.8 {
                true
            } else {
                friendly >= threat * 1.55
            }
        })
        .min_by(|a, b| {
            let score = |s: &ObservedScrap| {
                (s.x - eng.x).hypot(s.z - eng.z) - (s.credit_value as f32) * 0.14
            };
            score(a).total_cmp(&score(b))
        })
        .copied()
}
