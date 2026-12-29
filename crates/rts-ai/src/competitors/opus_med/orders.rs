//! Command constructors, the duplicate-order filter and APM priorities.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::BotObservation;

pub fn move_to(obs: &BotObservation<'_>, unit_ids: Vec<u32>, (x, z): (f32, f32)) -> PlayerCommand {
    PlayerCommand::Move { player_id: obs.player_id, unit_ids, x, z, shift_queue: false }
}

pub fn formation(
    obs: &BotObservation<'_>,
    unit_ids: Vec<u32>,
    (center_x, center_z): (f32, f32),
    facing_rad: f32,
    spacing: f32,
) -> PlayerCommand {
    let (player_id, shift_queue) = (obs.player_id, false);
    PlayerCommand::FormationMove { player_id, unit_ids, center_x, center_z, facing_rad, spacing, shift_queue }
}

/// Three or more units move as a formation, fewer directly.
pub fn group_move(
    obs: &BotObservation<'_>, ids: Vec<u32>, at: (f32, f32), facing: f32, spacing: f32,
) -> PlayerCommand {
    if ids.len() >= 3 { formation(obs, ids, at, facing, spacing) } else { move_to(obs, ids, at) }
}

pub fn attack(obs: &BotObservation<'_>, unit_ids: Vec<u32>, target_id: u32) -> PlayerCommand {
    PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids, target_id, shift_queue: false }
}

pub fn fortify(obs: &BotObservation<'_>, unit_ids: Vec<u32>) -> PlayerCommand {
    PlayerCommand::Fortify { player_id: obs.player_id, unit_ids, enable: Some(true), shift_queue: false }
}

/// Repairs, helps to build, or captures `building_id`.
pub fn assist(obs: &BotObservation<'_>, engineer: u32, building_id: u32) -> PlayerCommand {
    let engineer_ids = vec![engineer];
    PlayerCommand::RepairOrAssist { player_id: obs.player_id, engineer_ids, building_id, shift_queue: false }
}

/// Last admitted unit order: (kind tag, target x/z or entity id, tick).
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct LastOrder {
    tag: u8,
    x: f32,
    z: f32,
    tick: u32,
}

/// Command-churn filter: re-issuing an identical move/attack/fortify to units that are already
/// executing it costs APM and does nothing.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct OrderDedupe {
    last: BTreeMap<u32, LastOrder>,
}

fn order_key(c: &PlayerCommand) -> Option<(u8, f32, f32, &[u32])> {
    match c {
        PlayerCommand::Move { unit_ids, x, z, shift_queue: false, .. } => Some((1, *x, *z, unit_ids)),
        PlayerCommand::FormationMove { unit_ids, center_x, center_z, shift_queue: false, .. } => {
            Some((3, *center_x, *center_z, unit_ids))
        }
        PlayerCommand::AttackEntity { unit_ids, target_id, shift_queue: false, .. } => {
            Some((4, *target_id as f32, 0.0, unit_ids))
        }
        PlayerCommand::Fortify { unit_ids, enable: Some(true), .. } => Some((5, 0.0, 0.0, unit_ids)),
        _ => None,
    }
}

impl OrderDedupe {
    pub fn filter(&mut self, obs: &BotObservation<'_>, mut cmds: Vec<PlayerCommand>) -> Vec<PlayerCommand> {
        if obs.tick % 600 == 0 {
            let alive: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
            self.last.retain(|id, _| alive.contains(id));
        }
        cmds.retain(|c| {
            let Some((tag, x, z, ids)) = order_key(c) else { return true };
            ids.is_empty() || !ids.iter().all(|id| self.in_effect(obs, *id, tag, x, z))
        });
        cmds
    }

    /// Whether unit `id` is already carrying out this order (or no longer exists).
    fn in_effect(&self, obs: &BotObservation<'_>, id: u32, tag: u8, x: f32, z: f32) -> bool {
        let Some(u) = obs.my_units.iter().find(|u| u.id == id) else { return true };
        let Some(lo) = self.last.get(&id) else { return false };
        if lo.tag != tag || obs.tick.saturating_sub(lo.tick) > 240 {
            return false;
        }
        match tag {
            4 => lo.x == x,
            5 => u.is_fortified() || u.is_fortifying(),
            // Same destination (within 3t) and the unit is still on its way.
            _ => (lo.x - x).powi(2) + (lo.z - z).powi(2) < 9.0 && u.is_moving(),
        }
    }

    pub fn record(&mut self, tick: u32, admitted: &[PlayerCommand]) {
        for c in admitted {
            if let Some((tag, x, z, ids)) = order_key(c) {
                self.last.extend(ids.iter().map(|id| (*id, LastOrder { tag, x, z, tick })));
            } else {
                // Any other unit order supersedes the remembered one.
                for id in command_unit_ids(c) {
                    self.last.remove(&id);
                }
            }
        }
    }
}

/// Unit IDs directly addressed by a command.
pub fn command_unit_ids(c: &PlayerCommand) -> Vec<u32> {
    match c {
        PlayerCommand::Move { unit_ids, .. }
        | PlayerCommand::FormationMove { unit_ids, .. }
        | PlayerCommand::AttackEntity { unit_ids, .. }
        | PlayerCommand::Stop { unit_ids, .. }
        | PlayerCommand::Fortify { unit_ids, .. }
        | PlayerCommand::Garrison { unit_ids, .. }
        | PlayerCommand::RepairAtBuilding { unit_ids, .. } => unit_ids.clone(),
        PlayerCommand::RepairOrAssist { engineer_ids, .. }
        | PlayerCommand::CollectScrap { engineer_ids, .. }
        | PlayerCommand::EngineerAutoMode { engineer_ids, .. } => engineer_ids.clone(),
        PlayerCommand::HelipadReload { heli_ids, .. } => heli_ids.clone(),
        PlayerCommand::BuildOrder { engineer_id, .. } => vec![*engineer_id],
        _ => Vec::new(),
    }
}

/// Survival micro (reloads, anti-crush fortify, Engineer escapes) beats macro, which beats
/// single-unit micro, group movement and housekeeping.
pub fn command_priority(obs: &BotObservation<'_>, c: &PlayerCommand) -> CommandPriority {
    match c {
        PlayerCommand::RepairAtBuilding { .. }
        | PlayerCommand::HelipadReload { .. }
        | PlayerCommand::ArtilleryCall { .. }
        | PlayerCommand::Fortify { .. } => CommandPriority::CriticalSurvival,
        PlayerCommand::BuildOrder { .. } | PlayerCommand::QueueUnit { .. } => CommandPriority::MacroProduction,
        PlayerCommand::Move { unit_ids, .. } if unit_ids.len() == 1 => {
            match obs.my_units.iter().find(|u| u.id == unit_ids[0]).map(|u| u.kind) {
                Some(UnitKind::Engineer) => CommandPriority::CriticalSurvival,
                Some(UnitKind::Tank) => CommandPriority::TacticalMicro,
                _ => CommandPriority::ArmyMovement,
            }
        }
        PlayerCommand::Move { .. } | PlayerCommand::FormationMove { .. } => CommandPriority::ArmyMovement,
        PlayerCommand::SetRally { .. }
        | PlayerCommand::EngineerAutoMode { .. }
        | PlayerCommand::MapPing { .. } => CommandPriority::Housekeeping,
        _ => CommandPriority::TacticalMicro,
    }
}
