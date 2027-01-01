//! Game plans for Gemini Helium High (`helium_high`).
//! The arena or match picks one; see `crate::plan`.
//! `IronLine` preserves the bot's pre-Round-28 play exactly.

use crate::plan::Plan;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Playbook {
    /// Barracks -> Factory -> combined-arms Tank line with spotters and flank wings.
    #[default]
    IronLine,
    /// Infantry screen into early Helipad gunships raiding flanks, backed by follow-up Factory tanks.
    Vanguard,
    /// Early dual-Barracks flanking Infantry blitz onto enemy production, followed by siege Tanks.
    Spearhead,
}

pub const PLANS: &[Plan] = &[
    Plan {
        name: "iron_line",
        summary: "Barracks into fast Factory, stealth spotters, and a combined-arms tank line",
    },
    Plan {
        name: "vanguard",
        summary: "Infantry screen into early Helipad gunships raiding flanks, backed by follow-up tanks",
    },
    Plan {
        name: "spearhead",
        summary: "Dual-Barracks flanking infantry blitz straight onto enemy production, tanks follow",
    },
];

impl Playbook {
    /// Converts a plan index (matching [`PLANS`]) into a [`Playbook`].
    pub fn from_index(plan: usize) -> Self {
        [Self::IronLine, Self::Vanguard, Self::Spearhead]
            .get(plan)
            .copied()
            .unwrap_or_default()
    }

    /// Thought tag emitted on the first tick of a match so players can read the plan.
    pub fn thought_tag(self) -> &'static str {
        match self {
            Self::IronLine => "plan_iron_line",
            Self::Vanguard => "plan_vanguard",
            Self::Spearhead => "plan_spearhead",
        }
    }
}

// --- Shared helpers for new plans (`SkyLance`, `Spearhead`); `IronLine` does not call these. ---

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::cmd::{CmdEffect, CmdQueue};
use super::intel::safe_staging_point;
use super::memory::{PendingBuild, TacticalMemory};

/// Counts own buildings of `kind` (complete or under construction).
#[inline]
pub fn count_b(obs: &BotObservation<'_>, kind: BuildingKind) -> usize {
    obs.my_buildings.iter().filter(|b| b.kind == kind).count()
}

/// Counts live own units of `kind`.
#[inline]
pub fn count_u(obs: &BotObservation<'_>, kind: UnitKind) -> usize {
    obs.my_units.iter().filter(|u| u.kind == kind).count()
}

/// Picks the closest non-docked, non-garrisoned Engineer to home for building placement.
pub fn pick_builder(obs: &BotObservation<'_>, mem: &TacticalMemory) -> Option<ObservedUnit> {
    let (hx, hz) = mem.home(obs);
    obs.my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned())
        .min_by(|a, b| {
            let score = |u: &ObservedUnit| {
                let d = (u.x - hx).hypot(u.z - hz);
                let pen = if mem.eng_roles.get(&u.id) == Some(&super::memory::EngRole::CaptureDerrick) { 26.0 } else { 0.0 };
                d + pen
            };
            score(a).total_cmp(&score(b))
        })
        .copied()
}

/// Short-range reverse (`<= 11t`) keeping `0.65x` front armor toward `threat_from`.
pub fn try_reverse_tank(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    field: &super::field::InfluenceField,
    tank: &ObservedUnit,
    queue: &mut CmdQueue,
) -> bool {
    let Some((fx, fz)) = field.threat_facing_from(tank.x, tank.z, 66.0) else { return false };
    if let Some(&(hx, hz)) = mem.tank_facing.get(&tank.id) {
        if hx * fx + hz * fz < 0.72 {
            return false;
        }
    }
    let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Tank, tank.x - fx * 9.5, tank.z - fz * 9.5, 5);
    let dist = (rx - tank.x).hypot(rz - tank.z);
    if !(2.0..=11.0).contains(&dist) {
        return false;
    }
    queue.push_sub(
        CommandPriority::CriticalSurvival,
        24,
        CmdEffect::TankOrders(vec![tank.id], Some(super::memory::TankRole::Reverse)),
        PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![tank.id], x: rx, z: rz, shift_queue: false },
    );
    true
}

/// Places `kind` near home (never into visible enemies) with a distance guard.
pub fn try_place_building(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    kind: BuildingKind,
    cost: f32,
    budget: &mut f32,
    queue: &mut CmdQueue,
) -> Option<f32> {
    try_place_building_dir(obs, mem, kind, cost, false, budget, queue)
}

/// Places `kind` near home; when `backline` is true, anchors behind home away from enemy push routes.
pub fn try_place_building_dir(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    kind: BuildingKind,
    cost: f32,
    backline: bool,
    budget: &mut f32,
    queue: &mut CmdQueue,
) -> Option<f32> {
    if *budget < cost {
        return None;
    }
    let eng = pick_builder(obs, mem)?;
    let (hx, hz) = mem.home(obs);
    let (ex, ez) = mem.enemy_anchor(obs);
    let (ax, az) = if backline { (hx * 2.0 - ex, hz * 2.0 - ez) } else { (ex, ez) };
    let safe_from_foes = |&(bx, bz): &(f32, f32)| {
        (bx - hx).hypot(bz - hz) <= 56.0
            && obs.enemy_units.iter().all(|e| e.kind == UnitKind::Engineer || (e.x - bx).hypot(e.z - bz) >= 26.0)
    };
    let site = crate::geo::find_build_site(obs, kind, hx, hz, ax, az, 48.0, 2.55)
        .filter(safe_from_foes)
        .or_else(|| {
            let safe_wide = |&(bx, bz): &(f32, f32)| {
                (bx - hx).hypot(bz - hz) <= 80.0
                    && obs.enemy_units.iter().all(|e| e.kind == UnitKind::Engineer || (e.x - bx).hypot(e.z - bz) >= 22.0)
            };
            crate::geo::find_build_site(obs, kind, hx, hz, ax, az, 72.0, 2.0).filter(safe_wide)
        })?;
    let pb = PendingBuild { kind, x: site.0, z: site.1, eng_id: eng.id, issued_tick: obs.tick };
    queue.push_sub(
        CommandPriority::MacroProduction,
        0,
        CmdEffect::PendingBuild(pb, eng.id),
        PlayerCommand::BuildOrder {
            player_id: obs.player_id,
            engineer_id: eng.id,
            kind,
            x: site.0,
            z: site.1,
            shift_queue: false,
        },
    );
    *budget -= cost;
    Some(cost)
}

/// Queues up to `max_want` units across matching buildings (queue depth `<= 2`).
#[allow(clippy::too_many_arguments)]
pub fn queue_units(
    obs: &BotObservation<'_>,
    bldg_kind: BuildingKind,
    unit: UnitKind,
    max_want: usize,
    cost: f32,
    sup: usize,
    sub_prio: u8,
    prod_budget: &mut f32,
    total_budget: &mut f32,
    rem_sup: &mut usize,
    queue: &mut CmdQueue,
) {
    let mut queued = 0usize;
    for b in &obs.my_buildings {
        if b.kind != bldg_kind || b.queue_len >= 2 || queued >= max_want {
            continue;
        }
        if *prod_budget >= cost && *rem_sup >= sup {
            queue.push_sub(
                CommandPriority::MacroProduction,
                sub_prio,
                CmdEffect::None,
                PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: unit },
            );
            *prod_budget -= cost;
            *total_budget -= cost;
            *rem_sup = rem_sup.saturating_sub(sup);
            queued += 1;
        }
    }
}

/// Sets default rallies for newly built production buildings.
pub fn plan_basic_rallies(obs: &BotObservation<'_>, mem: &TacticalMemory, frac: f32, queue: &mut CmdQueue) {
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let stage = safe_staging_point(obs, home, enemy, frac);
    for b in &obs.my_buildings {
        if !b.kind.is_production() || mem.rallied_buildings.contains(&b.id) {
            continue;
        }
        let (rx, rz) = if b.kind == BuildingKind::Helipad {
            stage
        } else {
            obs.find_nearest_fair_passable(UnitKind::Tank, stage.0, stage.1, 10)
        };
        queue.push_sub(
            CommandPriority::Housekeeping,
            200,
            CmdEffect::RallyBuilding(b.id, stage),
            PlayerCommand::SetRally { player_id: obs.player_id, building_id: b.id, x: rx, z: rz },
        );
    }
}

/// Shared Engineer micro for `SkyLance` and `Spearhead` (retreat, build assist, Derricks, scrap).
pub fn micro_plan_engineers(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &super::field::InfluenceField,
    prefer_helipad: bool,
    spread_derricks: bool,
    queue: &mut CmdQueue,
) {
    let home = mem.home(obs);
    let unfinished = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind.is_production() && !b.is_complete())
        .min_by_key(|b| match (prefer_helipad, b.kind) {
            (true, BuildingKind::Helipad) => 0,
            (true, BuildingKind::Barracks) => 1,
            (false, BuildingKind::Barracks) => 0,
            _ => 2,
        })
        .copied();
    let damaged = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind.is_production() && b.is_complete() && b.is_damaged() && field.threat_at(b.x, b.z) < 6.0)
        .min_by(|a, b| (a.hp / a.max_hp.max(1.0)).total_cmp(&(b.hp / b.max_hp.max(1.0))))
        .copied();
    let engs: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned())
        .copied()
        .collect();
    let fac_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let my_derricks = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
    let mut builders = 0usize;
    let mut claimed: Vec<u32> = Vec::new();
    for eng in engs {
        if mem.pending_build.is_some_and(|pb| pb.eng_id == eng.id)
            || queue.has_build_order_for(eng.id)
        {
            continue;
        }
        // `62t` Tank cannon retreat buffer (60t max range on level ground).
        let near_combat = super::intel::nearest_enemy_combat(obs, eng.x, eng.z, 62.0);
        let exposed = near_combat.is_some_and(|(e, d)| d < if e.kind == UnitKind::Tank { 54.0 } else { 34.0 })
            || (field.threat_at(eng.x, eng.z) > 1.8 && field.safety_at(eng.x, eng.z) < 2.2);
        if exposed {
            if near_combat.is_some_and(|(_, d)| d < 46.0) {
                mem.mark_danger_zone(eng.x, eng.z, obs.tick);
            }
            if mem.ready(eng.id, obs.tick, 22) {
                let d = super::field::dir_norm(eng.x, eng.z, home.0, home.1);
                let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Engineer, eng.x + d.0 * 18.0, eng.z + d.1 * 18.0, 8);
                queue.push_sub(CommandPriority::CriticalSurvival, 20, CmdEffect::EngRole(eng.id, super::memory::EngRole::Retreat, None), PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![eng.id], x: rx, z: rz, shift_queue: false });
            }
            continue;
        }
        if !mem.ready(eng.id, obs.tick, 58) {
            continue;
        }
        if let Some(b) = unfinished {
            if builders < 2 && (b.x - eng.x).hypot(b.z - eng.z) < 62.0 {
                builders += 1;
                if !(eng.is_working() && mem.eng_targets.get(&eng.id) == Some(&b.id)) {
                    queue.push_sub(CommandPriority::MacroProduction, 28, CmdEffect::EngRole(eng.id, super::memory::EngRole::Build, Some(b.id)), PlayerCommand::RepairOrAssist { player_id: obs.player_id, engineer_ids: vec![eng.id], building_id: b.id, shift_queue: false });
                }
                continue;
            }
        }
        if let Some(b) = damaged {
            if builders < 1 && (b.x - eng.x).hypot(b.z - eng.z) < 58.0 {
                builders += 1;
                if !(eng.is_working() && mem.eng_targets.get(&eng.id) == Some(&b.id)) {
                    queue.push_sub(CommandPriority::MacroProduction, 32, CmdEffect::EngRole(eng.id, super::memory::EngRole::Repair, Some(b.id)), PlayerCommand::RepairOrAssist { player_id: obs.player_id, engineer_ids: vec![eng.id], building_id: b.id, shift_queue: false });
                }
                continue;
            }
        }
        // Salvage safe Tank/Heli scrap early once economy is rolling (`+1000 cr/match`).
        let safe_scrap = obs
            .visible_scrap
            .iter()
            .filter(|s| super::intel::is_safe_for_engineer(obs, mem, s.x, s.z, 36.0))
            .min_by(|a, b| (a.x - eng.x).hypot(a.z - eng.z).total_cmp(&(b.x - eng.x).hypot(b.z - eng.z)));
        let scrap_first = (fac_done || my_derricks >= 2)
            && safe_scrap.is_some_and(|s| (s.x - eng.x).hypot(s.z - eng.z) < 56.0);
        if scrap_first {
            if let Some(s) = safe_scrap {
                queue.push_sub(CommandPriority::Housekeeping, 148, CmdEffect::EngRole(eng.id, super::memory::EngRole::Salvage, None), PlayerCommand::CollectScrap { player_id: obs.player_id, engineer_ids: vec![eng.id], scrap_id: s.id, x: s.x, z: s.z, radius: 16.0, shift_queue: false });
                continue;
            }
        }
        let derrick_r = if mem.seen_enemy_tank { 52.0 } else { 40.0 };
        let derrick = if spread_derricks {
            obs.oil_derricks
                .iter()
                .filter(|d| d.team != obs.team_id && super::intel::is_safe_for_engineer(obs, mem, d.x, d.z, derrick_r) && !claimed.contains(&d.id))
                .min_by(|a, b| (a.x - eng.x).hypot(a.z - eng.z).total_cmp(&(b.x - eng.x).hypot(b.z - eng.z)))
                .copied()
                .or_else(|| super::intel::best_derrick_for_engineer(obs, mem, &eng))
        } else {
            super::intel::best_derrick_for_engineer(obs, mem, &eng)
        };
        if let Some(d) = derrick {
            if super::intel::is_safe_for_engineer(obs, mem, d.x, d.z, derrick_r) {
                claimed.push(d.id);
                if !(eng.is_working() && mem.eng_targets.get(&eng.id) == Some(&d.id)) {
                    queue.push_sub(CommandPriority::ArmyMovement, 88, CmdEffect::EngRole(eng.id, super::memory::EngRole::CaptureDerrick, Some(d.id)), PlayerCommand::RepairOrAssist { player_id: obs.player_id, engineer_ids: vec![eng.id], building_id: d.id, shift_queue: false });
                }
                continue;
            }
        }
        if let Some(s) = safe_scrap {
            queue.push_sub(CommandPriority::Housekeeping, 160, CmdEffect::EngRole(eng.id, super::memory::EngRole::Salvage, None), PlayerCommand::CollectScrap { player_id: obs.player_id, engineer_ids: vec![eng.id], scrap_id: s.id, x: s.x, z: s.z, radius: 16.0, shift_queue: false });
            continue;
        }
        // Early game: probe laterally if fewer than 2 Derricks are revealed; otherwise safe auto-repair/reclaim at home!
        if obs.tick < 110 * 20 && obs.oil_derricks.len() < 2 {
            let wp = super::intel::pick_scout_waypoint(obs, home, mem.enemy_anchor(obs), eng.id as usize);
            queue.push_sub(CommandPriority::Housekeeping, 190, CmdEffect::EngRole(eng.id, super::memory::EngRole::CaptureDerrick, None), PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![eng.id], x: wp.0, z: wp.1, shift_queue: false });
        } else if mem.eng_roles.get(&eng.id) != Some(&super::memory::EngRole::AutoMode) {
            queue.push_sub(
                CommandPriority::Housekeeping,
                195,
                CmdEffect::EngRole(eng.id, super::memory::EngRole::AutoMode, None),
                PlayerCommand::EngineerAutoMode {
                    player_id: obs.player_id,
                    engineer_ids: vec![eng.id],
                    auto_repair: true,
                    auto_reclaim: true,
                    reclaim_center_x: home.0,
                    reclaim_center_z: home.1,
                    reclaim_radius: 28.0,
                },
            );
        }
    }
}

/// Shared Tank micro for `Bastion` and `SkyLance`: dock, reverse, focus fire, push production.
pub fn micro_plan_tanks(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &super::field::InfluenceField,
    params: &super::genes::Params,
    screen_offset: f32,
    wait_on_tanks: bool,
    queue: &mut CmdQueue,
) {
    use super::defense::{defense_anchor, pick_production_target};
    use super::field::{assign_no_overkill_targets, dir_norm};
    use super::intel::{army_centroid, nearest_enemy_combat};
    use super::memory::{StrategicMode, TankRole};

    let tanks: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .copied()
        .collect();
    if tanks.is_empty() {
        return;
    }
    let has_fac = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let mut engaged = Vec::new();
    let mut line = Vec::new();

    for t in tanks {
        if mem.docking_tanks.contains_key(&t.id) {
            continue;
        }
        let hp = t.hp / t.max_hp.max(1.0);
        if has_fac && hp < params.tank_dock_hp && mem.ready(t.id, obs.tick, 40) {
            queue.push_sub(
                CommandPriority::CriticalSurvival,
                18,
                CmdEffect::TankDock(t.id),
                PlayerCommand::RepairAtBuilding { player_id: obs.player_id, unit_ids: vec![t.id], building_id: 0, shift_queue: false },
            );
            continue;
        }
        if hp < params.tank_reverse_hp && mem.ready(t.id, obs.tick, 44) && try_reverse_tank(obs, mem, field, &t, queue) {
            continue;
        }
        if nearest_enemy_combat(obs, t.x, t.z, 60.0).is_some() {
            engaged.push(t);
        } else {
            line.push(t.id);
        }
    }

    // Finish exposed/last production buildings decisively so armies never idle until timeout.
    let finish_bldg = super::defense::pick_finish_target(obs, mem);
    let push_bldg = finish_bldg.or_else(|| {
        matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn)
            .then(|| pick_production_target(obs, mem, home, mem.seen_enemy_heli))
            .flatten()
    });
    if let Some((bid, bx, bz)) = push_bldg {
        let en_tanks_near = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && (e.x - bx).hypot(e.z - bz) <= 68.0).count();
        let en_inf_near = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && (e.x - bx).hypot(e.z - bz) <= 40.0).count();
        let near_tanks: Vec<u32> = engaged.iter().chain(obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && line.contains(&u.id)))
            .filter(|t| (t.x - bx).hypot(t.z - bz) <= 64.0)
            .map(|t| t.id)
            .collect();
        let force_finish = finish_bldg.is_some() && !near_tanks.is_empty();
        if bid != 0 && en_tanks_near == 0 && (force_finish || (en_inf_near <= 6 && near_tanks.len() >= 3)) && obs.tick.saturating_sub(mem.last_focus_tick) >= 32 {
            queue.push_sub(
                CommandPriority::TacticalMicro,
                48,
                CmdEffect::TankFocus(near_tanks.clone()),
                PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: near_tanks, target_id: bid, shift_queue: false },
            );
            return;
        }
    }

    if !engaged.is_empty() && obs.tick.saturating_sub(mem.last_focus_tick) >= 36 {
        for (tid, vids) in assign_no_overkill_targets(obs, &engaged, true, 60.0) {
            queue.push_sub(
                CommandPriority::TacticalMicro,
                50,
                CmdEffect::TankFocus(vids.clone()),
                PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: vids, target_id: tid, shift_queue: false },
            );
        }
    }
    if line.is_empty() || obs.tick.saturating_sub(mem.last_tank_group_tick) < 58 {
        return;
    }
    if let Some((bid, bx, bz)) = push_bldg {
        let safe_direct = bid != 0
            && engaged.is_empty()
            && (!wait_on_tanks || obs.enemy_units.iter().all(|e| e.kind != UnitKind::Tank || (e.x - bx).hypot(e.z - bz) > 66.0));
        if safe_direct {
            queue.push_sub(
                CommandPriority::ArmyMovement,
                104,
                CmdEffect::TankGroupMove(line.clone(), Some(TankRole::MainLine)),
                PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: line, target_id: bid, shift_queue: false },
            );
            return;
        }
        let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Tank, bx, bz, 10);
        if line.len() > 8 {
            queue.push_sub(
                CommandPriority::ArmyMovement,
                104,
                CmdEffect::TankGroupMove(line.clone(), Some(TankRole::MainLine)),
                PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: line, x: dx, z: dz, shift_queue: false },
            );
        } else {
            let (fx, fz) = field.threat_facing_from(dx, dz, 70.0).unwrap_or_else(|| dir_norm(dx, dz, bx, bz));
            queue.push_sub(
                CommandPriority::ArmyMovement,
                104,
                CmdEffect::TankGroupMove(line.clone(), Some(TankRole::MainLine)),
                PlayerCommand::FormationMove { player_id: obs.player_id, unit_ids: line, center_x: dx, center_z: dz, facing_rad: fz.atan2(fx), spacing: 4.5, shift_queue: false },
            );
        }
        return;
    }
    let dest = if mem.mode == StrategicMode::Defend {
        defense_anchor(obs, mem)
    } else if let Some((icx, icz)) = army_centroid(obs, Some(UnitKind::Infantry)) {
        let d = dir_norm(icx, icz, home.0, home.1);
        (icx + d.0 * screen_offset, icz + d.1 * screen_offset)
    } else {
        safe_staging_point(obs, home, enemy, 0.30)
    };
    let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Tank, dest.0, dest.1, 10);
    // Avoid resetting gunners' bracketing correction (>3t move) when already positioned at standoff.
    if matches!(mem.mode, StrategicMode::Stage | StrategicMode::Expand) && screen_offset >= 35.0 {
        let avg = line.iter().filter_map(|id| obs.my_units.iter().find(|u| u.id == *id)).fold((0.0_f32, 0.0_f32, 0usize), |a, u| (a.0 + u.x, a.1 + u.z, a.2 + 1));
        if avg.2 > 0 && (avg.0 / avg.2 as f32 - dx).hypot(avg.1 / avg.2 as f32 - dz) < 10.0 {
            return;
        }
    }
    let (fx, fz) = field.threat_facing_from(dx, dz, 72.0).unwrap_or_else(|| dir_norm(dx, dz, enemy.0, enemy.1));
    queue.push_sub(
        CommandPriority::ArmyMovement,
        105,
        CmdEffect::TankGroupMove(line.clone(), Some(TankRole::MainLine)),
        PlayerCommand::FormationMove { player_id: obs.player_id, unit_ids: line, center_x: dx, center_z: dz, facing_rad: fz.atan2(fx), spacing: 4.5, shift_queue: false },
    );
}

/// Shared `Visible`-only Artillery, Smoke screen, and 2v2 `MapPing` helper for plans.
#[allow(clippy::too_many_arguments)]
pub fn plan_basic_support(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    saving_for: f32,
    allow_arty: bool,
    arty_min_val: f32,
    ping_kind: Option<UnitKind>,
    queue: &mut CmdQueue,
) {
    use rts_sim::types::{FowState, MapPingKind};
    use super::defense::visible_artillery_target;
    use super::intel::{army_centroid, nearest_enemy_combat};
    use super::memory::StrategicMode;

    let arty_budget = if (saving_for - 850.0).abs() < 1.0 { obs.economy.credits } else { (obs.economy.credits - saving_for).max(0.0) };
    if allow_arty && obs.economy.artillery_cooldown_sec <= 0.01 && arty_budget >= 850.0 {
        if let Some((ax, az, _)) = visible_artillery_target(obs, arty_min_val, 11.5) {
            queue.push_sub(CommandPriority::TacticalMicro, 38, CmdEffect::ArtillerySent, PlayerCommand::ArtilleryCall { player_id: obs.player_id, x: ax, z: az });
            return;
        }
    }
    let free_cr = (obs.economy.credits - saving_for).max(0.0);
    let smoke_ok = free_cr >= 320.0
        || ((saving_for - 2000.0).abs() < 1.0 && obs.economy.credits >= 380.0 && obs.economy.credits < 1800.0);
    if obs.economy.smoke_cooldown_sec <= 0.01 && smoke_ok && matches!(mem.mode, StrategicMode::Stage | StrategicMode::Push | StrategicMode::AllIn) {
        if let Some((icx, icz)) = army_centroid(obs, Some(UnitKind::Infantry)) {
            if let Some((e, d)) = nearest_enemy_combat(obs, icx, icz, 62.0) {
                if d > 18.0 && e.kind == UnitKind::Tank {
                    let (sx, sz) = (icx + (e.x - icx) * 0.45, icz + (e.z - icz) * 0.45);
                    if obs.fow_at(sx, sz) == FowState::Visible {
                        queue.push_sub(CommandPriority::TacticalMicro, 42, CmdEffect::None, PlayerCommand::SmokeCall { player_id: obs.player_id, x: sx, z: sz });
                    }
                }
            }
        }
    }
    if !obs.ally_units.is_empty() && obs.tick.saturating_sub(mem.last_ping_tick) >= 240 {
        if let Some((cx, cz)) = army_centroid(obs, ping_kind) {
            queue.push_sub(CommandPriority::Housekeeping, 225, CmdEffect::PingSent(0), PlayerCommand::MapPing { player_id: obs.player_id, kind: MapPingKind::Attack, x: cx, z: cz });
        }
    }
}
