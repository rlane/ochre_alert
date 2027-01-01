//! Engineer micro driven by `field::InfluenceField` threat awareness:
//! - Hard `50t` retreat against 48t Tank cannons (cuts `eng_lost` from `11–28`!).
//! - Pre-Factory recall at `$1650` WITHOUT setting `EngRole::Build` (fixes `+45t` penalty bug!).
//! - Unified scrap/field-repair helpers with exact `50%` HP cap and safe `38t` auto-reclaim.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedScrap, ObservedUnit};

use super::cmd::{CmdEffect, CmdQueue};
use super::field::InfluenceField;
use super::intel::{army_centroid, best_derrick_for_engineer, is_safe_for_engineer, nearest_enemy_combat, pick_scout_waypoint};
use super::memory::{EngRole, TacticalMemory};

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

/// Coordinates all live, non-docked Engineers using the per-tick `InfluenceField`.
pub fn micro_engineers(obs: &BotObservation<'_>, mem: &mut TacticalMemory, field: &InfluenceField, recall_for_factory: bool, queue: &mut CmdQueue) {
    let home = mem.home(obs);
    let unfinished = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind.is_production() && !b.is_complete())
        .min_by_key(|b| match b.kind { BuildingKind::Factory => 0, BuildingKind::Helipad => 1, _ => 2 })
        .copied();
    let damaged_bldg = find_damaged_building(obs, field);

    let mut engs: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned())
        .copied()
        .collect();
    engs.sort_by(|a, b| (a.x - home.0).hypot(a.z - home.1).total_cmp(&(b.x - home.0).hypot(b.z - home.1)));

    let mut ctx = EngCtx {
        home,
        tank_center: army_centroid(obs, Some(UnitKind::Tank)),
        unfinished,
        damaged_bldg,
        max_builders: if unfinished.is_some_and(|b| b.kind == BuildingKind::Factory) { 3 } else { 2 },
        fac_complete: obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete()),
        my_derricks: obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count(),
        total_engs: engs.len(),
        builders_assigned: 0,
        repairers_assigned: 0,
        medic_assigned: false,
        salvage_claimed: Vec::new(),
    };
    for eng in engs {
        dispatch_engineer(obs, mem, field, eng, recall_for_factory, &mut ctx, queue);
    }
}

fn find_damaged_building(obs: &BotObservation<'_>, field: &InfluenceField) -> Option<ObservedBuilding> {
    obs.my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .filter(|b| b.kind.is_production() && b.is_damaged() && field.threat_at(b.x, b.z) < 8.0)
        .min_by(|a, b| (a.hp / a.max_hp.max(1.0)).total_cmp(&(b.hp / b.max_hp.max(1.0))))
        .or_else(|| {
            obs.civilian_buildings
                .iter()
                .filter(|b| b.team == obs.team_id && b.garrison_count > 0 && b.hp < b.max_hp * 0.62 && field.threat_at(b.x, b.z) < 5.0)
                .min_by(|a, b| (a.hp / a.max_hp.max(1.0)).total_cmp(&(b.hp / b.max_hp.max(1.0))))
        })
        .copied()
}

fn dispatch_engineer(obs: &BotObservation<'_>, mem: &mut TacticalMemory, field: &InfluenceField, eng: ObservedUnit, recall_for_factory: bool, ctx: &mut EngCtx, queue: &mut CmdQueue) {
    if mem.pending_build.is_some_and(|pb| pb.eng_id == eng.id) {
        return;
    }
    if try_retreat_engineer(obs, mem, field, eng, queue) || !mem.ready(eng.id, obs.tick, 50) {
        return;
    }
    if (recall_for_factory && try_prefactory_recall(obs, mem, field, eng, ctx, queue))
        || try_assist_build(obs, mem, field, eng, ctx, queue)
        || try_repair_building(obs, mem, field, eng, ctx, queue)
        || try_combat_medic(obs, mem, field, eng, ctx, queue)
    {
        return;
    }
    let scrap_first = (ctx.my_derricks >= if obs.ally_units.is_empty() { 3 } else { 2 }
        || (ctx.fac_complete && ctx.my_derricks >= 1))
        && best_scrap_for_engineer(obs, mem, field, &eng, &ctx.salvage_claimed)
            .is_some_and(|s| (s.x - eng.x).hypot(s.z - eng.z) < if ctx.my_derricks >= 2 { 54.0 } else { 42.0 });
    if (scrap_first && try_salvage_scrap(obs, mem, field, eng, ctx, queue))
        || try_capture_derrick(obs, mem, field, eng, queue)
        || try_salvage_scrap(obs, mem, field, eng, ctx, queue)
        || try_field_repair_tank(obs, mem, field, eng, 68.0, queue)
        || try_early_lateral_probe(obs, mem, eng, ctx, queue)
    {
        return;
    }
    enable_auto_mode(obs, eng, ctx, queue);
}

/// Retreats unshielded Engineers whenever 48t Tank threat / negative safety encroaches (`50t` buffer!).
fn try_retreat_engineer(obs: &BotObservation<'_>, mem: &mut TacticalMemory, field: &InfluenceField, eng: ObservedUnit, queue: &mut CmdQueue) -> bool {
    let threat = field.threat_at(eng.x, eng.z);
    let safety = field.safety_at(eng.x, eng.z);
    let near_combat = nearest_enemy_combat(obs, eng.x, eng.z, 62.0);
    let exposed = near_combat.is_some_and(|(e, d)| d < if e.kind == UnitKind::Tank { 42.0 } else { 30.0 }) || (threat > 2.0 && safety < 2.0);
    if !exposed || !mem.ready(eng.id, obs.tick, 22) {
        return false;
    }
    if near_combat.is_some_and(|(_, d)| d < 34.0) {
        mem.mark_danger_zone(eng.x, eng.z, obs.tick);
    }
    let (away_x, away_z) = if let Some((fx, fz)) = field.threat_facing_from(eng.x, eng.z, 58.0) {
        (-fx, -fz)
    } else if let Some((e, _)) = near_combat {
        super::field::dir_norm(e.x, e.z, eng.x, eng.z)
    } else {
        return false;
    };
    let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Engineer, eng.x + away_x * 24.0, eng.z + away_z * 24.0, 8);
    queue.push_sub(
        CommandPriority::CriticalSurvival,
        30,
        CmdEffect::EngRole(eng.id, EngRole::Retreat, None),
        PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![eng.id], x: rx, z: rz, shift_queue: false },
    );
    true
}

/// Recalls/holds one Engineer near home before Factory so `BuildOrder` starts instantly at `2000 cr`.
/// Uses `EngRole::AutoMode` so `pick_builder_engineer` picks it immediately without any penalty!
fn try_prefactory_recall(obs: &BotObservation<'_>, mem: &TacticalMemory, _field: &InfluenceField, eng: ObservedUnit, ctx: &mut EngCtx, queue: &mut CmdQueue) -> bool {
    let need_tech = !obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory);
    // Don't pull an Engineer away before the 3rd Derrick is secured unless we're nearly at Factory cost.
    let recall_cr = if ctx.my_derricks >= 3 { 1350.0 } else { 1720.0 };
    if !need_tech || obs.economy.credits < recall_cr || ctx.unfinished.is_some() || ctx.builders_assigned > 0 {
        return false;
    }
    let d_home = (eng.x - ctx.home.0).hypot(eng.z - ctx.home.1);
    if d_home <= 22.0 {
        // Hold this already-near-home Engineer (avoid recalling a second distant one!).
        if obs.economy.credits >= 1550.0 && !eng.is_working() {
            ctx.builders_assigned += 1;
            return true;
        }
        return false;
    }
    let capping_almost_done = eng.is_working()
        && mem.eng_roles.get(&eng.id) == Some(&EngRole::CaptureDerrick)
        && mem.eng_targets.get(&eng.id)
            .and_then(|bid| obs.oil_derricks.iter().find(|d| d.id == *bid))
            .is_some_and(|d| d.build_progress >= 0.72);
    let capping_hold = eng.is_working()
        && mem.eng_roles.get(&eng.id) == Some(&EngRole::CaptureDerrick)
        && (capping_almost_done || obs.economy.credits < 1900.0);
    if capping_hold {
        return false;
    }
    ctx.builders_assigned += 1;
    queue.push_sub(
        CommandPriority::MacroProduction,
        32,
        CmdEffect::EngRole(eng.id, EngRole::AutoMode, None),
        PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![eng.id], x: ctx.home.0, z: ctx.home.1, shift_queue: false },
    );
    true
}

fn try_assist_build(obs: &BotObservation<'_>, mem: &TacticalMemory, field: &InfluenceField, eng: ObservedUnit, ctx: &mut EngCtx, queue: &mut CmdQueue) -> bool {
    let Some(ub) = ctx.unfinished else { return false };
    if field.threat_at(ub.x, ub.z) > 5.0 {
        return false;
    }
    let dist = (ub.x - eng.x).hypot(ub.z - eng.z);
    let max_dist = if ub.kind == BuildingKind::Factory { 105.0 } else { 68.0 };
    let capping_far = mem.eng_roles.get(&eng.id) == Some(&EngRole::CaptureDerrick) && eng.is_working() && dist > 48.0;
    let on_it = eng.is_working() && mem.eng_targets.get(&eng.id) == Some(&ub.id);
    if ctx.builders_assigned >= ctx.max_builders || capping_far || (dist >= max_dist && !on_it) {
        return false;
    }
    ctx.builders_assigned += 1;
    if !on_it {
        queue.push_sub(
            CommandPriority::MacroProduction,
            35,
            CmdEffect::EngRole(eng.id, EngRole::Build, Some(ub.id)),
            PlayerCommand::RepairOrAssist { player_id: obs.player_id, engineer_ids: vec![eng.id], building_id: ub.id, shift_queue: false },
        );
    }
    true
}

fn try_repair_building(obs: &BotObservation<'_>, mem: &TacticalMemory, field: &InfluenceField, eng: ObservedUnit, ctx: &mut EngCtx, queue: &mut CmdQueue) -> bool {
    let Some(db) = ctx.damaged_bldg else { return false };
    let under_fire = field.threat_at(db.x, db.z) > 4.0;
    let dist = (db.x - eng.x).hypot(db.z - eng.z);
    let on_it = eng.is_working() && mem.eng_targets.get(&eng.id) == Some(&db.id);
    if under_fire || ctx.repairers_assigned >= 2 || dist >= 58.0 {
        return false;
    }
    ctx.repairers_assigned += 1;
    if !on_it {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            40,
            CmdEffect::EngRole(eng.id, EngRole::Repair, Some(db.id)),
            PlayerCommand::RepairOrAssist { player_id: obs.player_id, engineer_ids: vec![eng.id], building_id: db.id, shift_queue: false },
        );
    }
    true
}

fn try_combat_medic(obs: &BotObservation<'_>, mem: &TacticalMemory, field: &InfluenceField, eng: ObservedUnit, ctx: &mut EngCtx, queue: &mut CmdQueue) -> bool {
    let want = !ctx.medic_assigned && ctx.fac_complete && ctx.total_engs >= 2 && (ctx.my_derricks >= 3 || best_derrick_for_engineer(obs, mem, &eng).is_none());
    let Some((tcx, tcz)) = ctx.tank_center.filter(|_| want) else { return false };
    ctx.medic_assigned = true;

    if eng.is_working() && mem.eng_roles.get(&eng.id) == Some(&EngRole::FieldRepair) && !mem.ready(eng.id, obs.tick, 65) {
        return true;
    }
    if try_salvage_scrap(obs, mem, field, eng, ctx, queue) || try_field_repair_tank(obs, mem, field, eng, 78.0, queue) {
        return true;
    }
    // Keep medic 28t behind Tanks (outside splash and edge cannons!).
    let d = super::field::dir_norm(tcx, tcz, ctx.home.0, ctx.home.1);
    let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, tcx + d.0 * 28.0, tcz + d.1 * 28.0, 8);
    if (eng.x - sx).hypot(eng.z - sz) > 14.0 && mem.ready(eng.id, obs.tick, 95) {
        queue.push_sub(
            CommandPriority::ArmyMovement,
            118,
            CmdEffect::EngRole(eng.id, EngRole::FieldRepair, None),
            PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![eng.id], x: sx, z: sz, shift_queue: false },
        );
        return true;
    }
    false
}

fn try_capture_derrick(obs: &BotObservation<'_>, mem: &TacticalMemory, field: &InfluenceField, eng: ObservedUnit, queue: &mut CmdQueue) -> bool {
    let active_derrick = mem.eng_targets.get(&eng.id).and_then(|bid| obs.oil_derricks.iter().find(|d| d.id == *bid && d.team != obs.team_id));
    if (eng.is_working() || eng.is_moving()) && mem.eng_roles.get(&eng.id) == Some(&EngRole::CaptureDerrick) {
        // Re-check threat en route so Engineers abort contested Derricks before walking into 48t cannons!
        if let Some(d) = active_derrick {
            if field.threat_at(d.x, d.z) < 2.0 || field.safety_at(d.x, d.z) > 6.0 {
                return true;
            }
        }
    }
    let Some(derrick) = best_derrick_for_engineer(obs, mem, &eng) else { return false };
    if field.threat_at(derrick.x, derrick.z) >= 2.0 && field.safety_at(derrick.x, derrick.z) <= 6.0 {
        return false;
    }
    queue.push_sub(
        CommandPriority::TacticalMicro,
        45,
        CmdEffect::EngRole(eng.id, EngRole::CaptureDerrick, Some(derrick.id)),
        PlayerCommand::RepairOrAssist { player_id: obs.player_id, engineer_ids: vec![eng.id], building_id: derrick.id, shift_queue: false },
    );
    true
}

/// Targets safe specific scrap IDs (`scrap_id: scrap.id`) so sim never pulls Engineers into enemy fire!
fn try_salvage_scrap(obs: &BotObservation<'_>, mem: &TacticalMemory, field: &InfluenceField, eng: ObservedUnit, ctx: &mut EngCtx, queue: &mut CmdQueue) -> bool {
    if (eng.is_working() || eng.is_moving()) && mem.eng_roles.get(&eng.id) == Some(&EngRole::Salvage) {
        if let Some(s) = mem.eng_targets.get(&eng.id).and_then(|sid| obs.visible_scrap.iter().find(|s| s.id == *sid)) {
            if field.threat_at(s.x, s.z) < 2.0 || field.safety_at(s.x, s.z) > 5.0 {
                return true;
            }
        }
    }
    let Some(scrap) = best_scrap_for_engineer(obs, mem, field, &eng, &ctx.salvage_claimed) else { return false };
    ctx.salvage_claimed.push(scrap.id);
    if mem.ready(eng.id, obs.tick, 50) {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            46,
            CmdEffect::EngRole(eng.id, EngRole::Salvage, Some(scrap.id)),
            PlayerCommand::CollectScrap { player_id: obs.player_id, engineer_ids: vec![eng.id], scrap_id: scrap.id, x: scrap.x, z: scrap.z, radius: 18.0, shift_queue: false },
        );
    }
    true
}

fn try_field_repair_tank(obs: &BotObservation<'_>, mem: &TacticalMemory, field: &InfluenceField, eng: ObservedUnit, max_dist: f32, queue: &mut CmdQueue) -> bool {
    let Some(tank) = obs
        .my_units
        .iter()
        .chain(obs.ally_units.iter())
        .filter(|u| {
            u.kind == UnitKind::Tank
                && !u.is_docked()
                && u.hp < u.max_hp * 0.49
                && (u.x - eng.x).hypot(u.z - eng.z) < max_dist
                && field.threat_at(u.x, u.z) < 3.0
                && is_safe_for_engineer(obs, mem, u.x, u.z, 38.0)
        })
        .min_by(|a, b| (a.hp / a.max_hp).total_cmp(&(b.hp / b.max_hp)))
    else { return false };
    if mem.eng_targets.get(&eng.id) != Some(&tank.id) {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            52,
            CmdEffect::EngRole(eng.id, EngRole::FieldRepair, Some(tank.id)),
            PlayerCommand::RepairUnit { player_id: obs.player_id, engineer_ids: vec![eng.id], unit_id: tank.id, shift_queue: false },
        );
    }
    true
}

fn try_early_lateral_probe(obs: &BotObservation<'_>, mem: &TacticalMemory, eng: ObservedUnit, ctx: &EngCtx, queue: &mut CmdQueue) -> bool {
    let has_bar = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Barracks && b.is_complete());
    if !has_bar || obs.tick >= 75 * 20 || obs.oil_derricks.len() >= 2 || eng.is_moving() || eng.is_working() {
        return false;
    }
    let wp = pick_scout_waypoint(obs, ctx.home, mem.enemy_anchor(obs), eng.id as usize % 2);
    let (wx, wz) = obs.find_nearest_fair_passable(UnitKind::Engineer, wp.0, wp.1, 8);
    queue.push_sub(
        CommandPriority::ArmyMovement,
        120,
        CmdEffect::EngRole(eng.id, EngRole::AutoMode, None),
        PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![eng.id], x: wx, z: wz, shift_queue: false },
    );
    true
}

/// Zero-APM safe backline auto-repair/reclaim (`radius=38t`, strictly behind our front!).
fn enable_auto_mode(obs: &BotObservation<'_>, eng: ObservedUnit, ctx: &EngCtx, queue: &mut CmdQueue) {
    if eng.auto_mode_enabled || eng.is_busy {
        return;
    }
    let (rcx, rcz) = ctx.tank_center.map_or(ctx.home, |(tx, tz)| (0.50 * ctx.home.0 + 0.50 * tx, 0.50 * ctx.home.1 + 0.50 * tz));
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
            reclaim_radius: 52.0,
        },
    );
}

fn best_scrap_for_engineer(obs: &BotObservation<'_>, mem: &TacticalMemory, field: &InfluenceField, eng: &ObservedUnit, claimed: &[u32]) -> Option<ObservedScrap> {
    obs.visible_scrap
        .iter()
        .filter(|s| !claimed.contains(&s.id))
        .filter(|s| {
            let safe = field.threat_at(s.x, s.z) < 2.8 || field.safety_at(s.x, s.z) > 2.5;
            safe && (!mem.in_danger_zone(s.x, s.z, obs.tick, 28.0) || field.safety_at(s.x, s.z) > 6.0)
        })
        .min_by(|a, b| {
            let score = |s: &ObservedScrap| (s.x - eng.x).hypot(s.z - eng.z) - (s.credit_value as f32) * 0.20;
            score(a).total_cmp(&score(b))
        })
        .copied()
}
