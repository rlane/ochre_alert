//! Prioritized command builders, post-admission state commits, and 80-APM budgeter.

use rts_sim::types::{BuildingKind, MapPingKind, PlayerCommand, UnitKind};
use crate::apm::{ApmLimiter, CommandPriority, APM_WINDOW_TICKS, MAX_APM};
use super::memory::TacticalMemory;

pub const ORDER_MOVE: u8 = 1;
pub const ORDER_ATTACK: u8 = 2;
pub const ORDER_WORK: u8 = 3;
pub const ORDER_FORTIFY: u8 = 4;
pub const ORDER_RELOAD: u8 = 5;
pub const ORDER_DOCK: u8 = 6;

#[derive(Debug, Clone, Copy)]
pub struct PendingBuild { pub engineer_id: u32, pub kind: BuildingKind, pub x: f32, pub z: f32, pub issued_tick: u32 }

#[derive(Debug, Clone, Copy)]
pub struct RememberedBuilding { pub id: u32, pub kind: BuildingKind, pub x: f32, pub z: f32, pub last_hp_ratio: f32, pub last_seen_tick: u32 }

#[derive(Debug, Clone, Copy)]
pub struct IssuedOrder { pub tick: u32, pub kind_tag: u8, pub target_id: u32, pub x: f32, pub z: f32 }

#[derive(Debug, Clone)]
pub enum CommitAction {
    None, PendingBuild(PendingBuild), QueuedEngineer(u32), RalliedBuilding(u32), MapPingSent,
    ReloadingHeli { heli_id: u32, pad_id: u32, x: f32, z: f32 },
    DockingVehicle { unit_id: u32, bldg_id: u32, x: f32, z: f32 },
    ArtilleryStrike { x: f32, z: f32 }, SmokeStrike { x: f32, z: f32 },
    HoldFireOrder { unit_ids: Vec<u32>, enable: bool },
    UnitOrder { unit_ids: Vec<u32>, kind_tag: u8, target_id: u32, x: f32, z: f32 },
}

#[derive(Debug, Clone)]
pub struct PrioritizedCmd { pub priority: CommandPriority, pub cmd: PlayerCommand, pub commit: CommitAction }

impl PrioritizedCmd {
    pub fn new(priority: CommandPriority, cmd: PlayerCommand) -> Self {
        let commit = match &cmd {
            PlayerCommand::QueueUnit { kind: UnitKind::Engineer, .. } => CommitAction::QueuedEngineer(0),
            PlayerCommand::SetRally { building_id, .. } => CommitAction::RalliedBuilding(*building_id),
            _ => CommitAction::None,
        };
        Self { priority, cmd, commit }
    }
    pub fn with_commit(priority: CommandPriority, cmd: PlayerCommand, commit: CommitAction) -> Self { Self { priority, cmd, commit } }
    pub fn queue_unit(player_id: u8, building_id: u32, kind: UnitKind) -> Self { Self::new(CommandPriority::MacroProduction, PlayerCommand::QueueUnit { player_id, building_id, kind }) }
    pub fn set_rally(player_id: u8, building_id: u32, x: f32, z: f32) -> Self { Self::new(CommandPriority::Housekeeping, PlayerCommand::SetRally { player_id, building_id, x, z }) }
    pub fn ungarrison(prio: CommandPriority, player_id: u8, building_id: u32) -> Self { Self::new(prio, PlayerCommand::Ungarrison { player_id, building_id }) }
    pub fn eject_docked(player_id: u8, building_id: u32) -> Self { Self::new(CommandPriority::CriticalSurvival, PlayerCommand::EjectDocked { player_id, building_id }) }
    pub fn artillery(player_id: u8, x: f32, z: f32) -> Self { Self::with_commit(CommandPriority::TacticalMicro, PlayerCommand::ArtilleryCall { player_id, x, z }, CommitAction::ArtilleryStrike { x, z }) }
    pub fn smoke(player_id: u8, x: f32, z: f32) -> Self { Self::with_commit(CommandPriority::TacticalMicro, PlayerCommand::SmokeCall { player_id, x, z }, CommitAction::SmokeStrike { x, z }) }
    pub fn ping(player_id: u8, kind: MapPingKind, x: f32, z: f32) -> Self { Self::with_commit(CommandPriority::TacticalMicro, PlayerCommand::MapPing { player_id, kind, x, z }, CommitAction::MapPingSent) }
    pub fn move_units(prio: CommandPriority, player_id: u8, unit_ids: Vec<u32>, x: f32, z: f32) -> Self { Self::with_commit(prio, PlayerCommand::Move { player_id, unit_ids: unit_ids.clone(), x, z, shift_queue: false }, CommitAction::UnitOrder { unit_ids, kind_tag: ORDER_MOVE, target_id: 0, x, z }) }
    #[allow(clippy::too_many_arguments)]
    pub fn formation_move(prio: CommandPriority, player_id: u8, unit_ids: Vec<u32>, cx: f32, cz: f32, facing_rad: f32, spacing: f32) -> Self { Self::with_commit(prio, PlayerCommand::FormationMove { player_id, unit_ids: unit_ids.clone(), center_x: cx, center_z: cz, facing_rad, spacing, shift_queue: false }, CommitAction::UnitOrder { unit_ids, kind_tag: ORDER_MOVE, target_id: 0, x: cx, z: cz }) }
    #[allow(clippy::too_many_arguments)]
    pub fn move_or_form(prio: CommandPriority, player_id: u8, unit_ids: Vec<u32>, x: f32, z: f32, use_form: bool, facing: f32, spacing: f32) -> Self { if use_form { Self::formation_move(prio, player_id, unit_ids, x, z, facing, spacing) } else { Self::move_units(prio, player_id, unit_ids, x, z) } }
    pub fn attack(prio: CommandPriority, player_id: u8, unit_ids: Vec<u32>, target_id: u32, x: f32, z: f32) -> Self { Self::with_commit(prio, PlayerCommand::AttackEntity { player_id, unit_ids: unit_ids.clone(), target_id, shift_queue: false }, CommitAction::UnitOrder { unit_ids, kind_tag: ORDER_ATTACK, target_id, x, z }) }
    pub fn work_bldg(prio: CommandPriority, player_id: u8, engineer_ids: Vec<u32>, building_id: u32, x: f32, z: f32) -> Self { Self::with_commit(prio, PlayerCommand::RepairOrAssist { player_id, engineer_ids: engineer_ids.clone(), building_id, shift_queue: false }, CommitAction::UnitOrder { unit_ids: engineer_ids, kind_tag: ORDER_WORK, target_id: building_id, x, z }) }
    pub fn repair_unit(prio: CommandPriority, player_id: u8, engineer_ids: Vec<u32>, unit_id: u32, x: f32, z: f32) -> Self { Self::with_commit(prio, PlayerCommand::RepairUnit { player_id, engineer_ids: engineer_ids.clone(), unit_id, shift_queue: false }, CommitAction::UnitOrder { unit_ids: engineer_ids, kind_tag: ORDER_WORK, target_id: unit_id, x, z }) }
    #[allow(clippy::too_many_arguments)]
    pub fn collect_scrap(prio: CommandPriority, player_id: u8, engineer_ids: Vec<u32>, scrap_id: u32, x: f32, z: f32, radius: f32) -> Self { Self::with_commit(prio, PlayerCommand::CollectScrap { player_id, engineer_ids: engineer_ids.clone(), scrap_id: 0, x, z, radius, shift_queue: false }, CommitAction::UnitOrder { unit_ids: engineer_ids, kind_tag: ORDER_WORK, target_id: scrap_id, x, z }) }
    pub fn build_order(player_id: u8, pb: PendingBuild) -> Self { Self::with_commit(CommandPriority::MacroProduction, PlayerCommand::BuildOrder { player_id, engineer_id: pb.engineer_id, kind: pb.kind, x: pb.x, z: pb.z, shift_queue: false }, CommitAction::PendingBuild(pb)) }
    pub fn dock_vehicle(player_id: u8, unit_id: u32, bldg_id: u32, x: f32, z: f32) -> Self { Self::with_commit(CommandPriority::CriticalSurvival, PlayerCommand::RepairAtBuilding { player_id, unit_ids: vec![unit_id], building_id: bldg_id, shift_queue: false }, CommitAction::DockingVehicle { unit_id, bldg_id, x, z }) }
    pub fn reload_heli(player_id: u8, heli_id: u32, pad_id: u32, x: f32, z: f32, repair: bool) -> Self {
        let cmd = if repair { PlayerCommand::RepairAtBuilding { player_id, unit_ids: vec![heli_id], building_id: pad_id, shift_queue: false } } else { PlayerCommand::HelipadReload { player_id, heli_ids: vec![heli_id], helipad_id: pad_id, shift_queue: false } };
        Self::with_commit(CommandPriority::CriticalSurvival, cmd, CommitAction::ReloadingHeli { heli_id, pad_id, x, z })
    }
    pub fn hold_fire(prio: CommandPriority, player_id: u8, unit_ids: Vec<u32>, enable: bool) -> Self { Self::with_commit(prio, PlayerCommand::HoldFire { player_id, unit_ids: unit_ids.clone(), enable: Some(enable) }, CommitAction::HoldFireOrder { unit_ids, enable }) }
    pub fn fortify(player_id: u8, unit_ids: Vec<u32>) -> Self { Self::with_commit(CommandPriority::CriticalSurvival, PlayerCommand::Fortify { player_id, unit_ids: unit_ids.clone(), enable: Some(true), shift_queue: false }, CommitAction::UnitOrder { unit_ids, kind_tag: ORDER_FORTIFY, target_id: 1, x: 0.0, z: 0.0 }) }
    pub fn garrison(player_id: u8, unit_ids: Vec<u32>, building_id: u32) -> Self { Self::with_commit(CommandPriority::TacticalMicro, PlayerCommand::Garrison { player_id, unit_ids: unit_ids.clone(), building_id, shift_queue: false }, CommitAction::UnitOrder { unit_ids, kind_tag: ORDER_WORK, target_id: building_id, x: 0.0, z: 0.0 }) }
    pub fn load_transport(player_id: u8, unit_ids: Vec<u32>, target_id: u32) -> Self { Self::with_commit(CommandPriority::TacticalMicro, PlayerCommand::LoadTransport { player_id, unit_ids: unit_ids.clone(), target_id, shift_queue: false }, CommitAction::UnitOrder { unit_ids, kind_tag: ORDER_WORK, target_id, x: 0.0, z: 0.0 }) }
    pub fn unload_transport(player_id: u8, unit_ids: Vec<u32>, here: bool, x: f32, z: f32) -> Self { Self::with_commit(CommandPriority::TacticalMicro, PlayerCommand::UnloadTransport { player_id, unit_ids: unit_ids.clone(), here, x, z, shift_queue: false }, CommitAction::UnitOrder { unit_ids, kind_tag: ORDER_MOVE, target_id: 0, x, z }) }
    pub fn auto_mode(player_id: u8, eng_id: u32, auto_reclaim: bool, cx: f32, cz: f32, radius: f32) -> Self { Self::new(CommandPriority::Housekeeping, PlayerCommand::EngineerAutoMode { player_id, engineer_ids: vec![eng_id], auto_repair: true, auto_reclaim, reclaim_center_x: cx, reclaim_center_z: cz, reclaim_radius: radius }) }
}

pub fn admit_and_commit_prioritized(apm: &mut ApmLimiter, mem: &mut TacticalMemory, tick: u32, cmds: Vec<PrioritizedCmd>) -> Vec<PlayerCommand> {
    while mem.admitted_cmd_ticks.front().is_some_and(|&front| tick.saturating_sub(front) >= APM_WINDOW_TICKS) { mem.admitted_cmd_ticks.pop_front(); }
    if cmds.is_empty() { return Vec::new(); }
    let mut indexed: Vec<(usize, PrioritizedCmd)> = cmds.into_iter().enumerate().collect();
    indexed.sort_by_key(|(idx, pc)| (pc.priority, *idx));

    let mut admitted = Vec::new();
    for (_, pc) in indexed {
        if apm.available_budget(tick) == 0 { break; }
        let window_rem = (MAX_APM as usize).saturating_sub(mem.admitted_cmd_ticks.len());
        if pc.priority == CommandPriority::Housekeeping {
            if !matches!(pc.cmd, PlayerCommand::SetRally { .. }) && window_rem <= 8 { continue; }
        } else if pc.priority == CommandPriority::ArmyMovement && window_rem <= 3 { continue; }
        if apm.try_consume(tick) {
            mem.admitted_cmd_ticks.push_back(tick);
            mem.apply_commit(tick, pc.commit);
            admitted.push(pc.cmd);
        }
    }
    admitted
}
