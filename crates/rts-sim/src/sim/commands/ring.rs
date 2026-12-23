//! Commands from the web client's ring buffer. They act on the current selection.

use crate::abi::{
    CommandType, SimCommand, CMD_FLAG_ADDITIVE, CMD_FLAG_FORMATION, CMD_FLAG_SHIFT_QUEUE,
    CMD_FLAG_SUBTRACTIVE,
};
use crate::demo::generate_phase0_demo;
use crate::sim::selection::SelectMode;
use crate::sim::World;
use crate::types::{
    BuildingKind, MapPingKind, MatchConfig, PlayerCommand, UnitKind, DEFAULT_DEMO_UNITS,
    UNIT_FLAG_FORTIFIED, UNIT_FLAG_MOVING, UNIT_FLAG_SELECTED,
};

const DEFAULT_RECLAIM_RADIUS: f32 = 24.0;

impl World {
    /// Applies one decoded inbound [`SimCommand`] from the WASM SPSC ring buffer.
    pub fn apply_command(&mut self, cmd: SimCommand) {
        let player_id = cmd.player_id;
        match cmd.cmd_type {
            CommandType::Noop => {}
            CommandType::SetSimPaused => self.paused = cmd.param0 != 0,
            CommandType::SetCameraBounds => {
                self.camera_bounds = [cmd.arg0, cmd.arg1, cmd.arg2, cmd.arg3];
            }
            CommandType::ClearSelection => {
                self.clear_unit_selection();
                self.clear_building_selection();
            }
            CommandType::SelectEntity => {
                self.select_entity(player_id, cmd.target_entity_id, select_mode(&cmd));
            }
            CommandType::SelectBuilding => {
                let toggle = (cmd.flags & (CMD_FLAG_SHIFT_QUEUE | CMD_FLAG_ADDITIVE)) != 0;
                self.select_building(player_id, cmd.target_entity_id, toggle);
            }
            CommandType::SelectBox => self.select_box(
                player_id,
                (cmd.arg0, cmd.arg1),
                (cmd.arg2, cmd.arg3),
                select_mode(&cmd),
            ),
            CommandType::ResetDemo => {
                let count = match cmd.target_entity_id {
                    0 => DEFAULT_DEMO_UNITS,
                    n => n as usize,
                };
                *self = generate_phase0_demo(seed(&cmd), count);
            }
            CommandType::StartSkirmish => *self = World::new_match(skirmish_config(&cmd)),
            CommandType::Move if self.demo_mode => self.issue_demo_move_to_selected(
                cmd.arg0,
                cmd.arg1,
                cmd.arg2,
                cmd.arg3,
                (cmd.flags & CMD_FLAG_FORMATION) != 0,
            ),
            CommandType::ToggleFortify if self.demo_mode => {
                self.fortify_selected_demo_units(explicit_enable(&cmd));
            }
            _ => {
                if let Some(player_cmd) = self.to_player_command(&cmd) {
                    self.apply_player_command(player_cmd);
                }
            }
        }
    }

    /// Fills in the selected units or building. Returns `None` for commands that only concern the
    /// client, and for invalid ones.
    fn to_player_command(&self, cmd: &SimCommand) -> Option<PlayerCommand> {
        let player_id = cmd.player_id;
        let shift_queue = (cmd.flags & CMD_FLAG_SHIFT_QUEUE) != 0;
        let selected_units = || self.selected_unit_ids(player_id);
        let target_or_selected_building = if cmd.target_entity_id != 0 {
            cmd.target_entity_id
        } else {
            self.selected_building_id
        };
        let radius = if cmd.arg2 > 1.0 {
            cmd.arg2
        } else {
            DEFAULT_RECLAIM_RADIUS
        };

        Some(match cmd.cmd_type {
            CommandType::Move if (cmd.flags & CMD_FLAG_FORMATION) != 0 => {
                PlayerCommand::FormationMove {
                    player_id,
                    unit_ids: selected_units(),
                    center_x: cmd.arg0,
                    center_z: cmd.arg1,
                    facing_rad: cmd.arg2,
                    spacing: cmd.arg3,
                    shift_queue,
                }
            }
            CommandType::Move => PlayerCommand::Move {
                player_id,
                unit_ids: selected_units(),
                x: cmd.arg0,
                z: cmd.arg1,
                shift_queue,
            },
            CommandType::AttackEntity => PlayerCommand::AttackEntity {
                player_id,
                unit_ids: selected_units(),
                target_id: cmd.target_entity_id,
                shift_queue,
            },
            CommandType::Stop => PlayerCommand::Stop {
                player_id,
                unit_ids: selected_units(),
            },
            CommandType::ToggleFortify => PlayerCommand::Fortify {
                player_id,
                unit_ids: selected_units(),
                enable: explicit_enable(cmd),
                shift_queue,
            },
            CommandType::Garrison => PlayerCommand::Garrison {
                player_id,
                unit_ids: selected_units(),
                building_id: cmd.target_entity_id,
                shift_queue,
            },
            CommandType::Ungarrison => PlayerCommand::Ungarrison {
                player_id,
                building_id: cmd.target_entity_id,
            },
            CommandType::BuildStructure => PlayerCommand::BuildOrder {
                player_id,
                engineer_id: match cmd.target_entity_id {
                    0 => self.first_selected_engineer(player_id)?,
                    id => id,
                },
                kind: BuildingKind::from_u8(cmd.param0 as u8)?,
                x: cmd.arg0,
                z: cmd.arg1,
                shift_queue,
            },
            CommandType::RepairOrAssist => PlayerCommand::RepairOrAssist {
                player_id,
                engineer_ids: selected_units(),
                building_id: cmd.target_entity_id,
                shift_queue,
            },
            CommandType::CollectScrap => PlayerCommand::CollectScrap {
                player_id,
                engineer_ids: selected_units(),
                scrap_id: cmd.target_entity_id,
                x: cmd.arg0,
                z: cmd.arg1,
                radius,
                shift_queue,
            },
            CommandType::SetEngineerAuto => PlayerCommand::EngineerAutoMode {
                player_id,
                engineer_ids: selected_units(),
                auto_repair: (cmd.param0 & 1) != 0,
                auto_reclaim: (cmd.param0 & 2) != 0,
                reclaim_center_x: cmd.arg0,
                reclaim_center_z: cmd.arg1,
                reclaim_radius: radius,
            },
            CommandType::QueueUnit => PlayerCommand::QueueUnit {
                player_id,
                building_id: target_or_selected_building,
                kind: UnitKind::from_u8(cmd.param0 as u8)?,
            },
            CommandType::CancelQueue => PlayerCommand::CancelQueue {
                player_id,
                building_id: target_or_selected_building,
                slot: cmd.param0 as usize,
            },
            CommandType::SetRally => PlayerCommand::SetRally {
                player_id,
                building_id: target_or_selected_building,
                x: cmd.arg0,
                z: cmd.arg1,
            },
            CommandType::ReturnToHelipad => PlayerCommand::HelipadReload {
                player_id,
                heli_ids: selected_units(),
                helipad_id: cmd.target_entity_id,
                shift_queue,
            },
            CommandType::HoldFire => {
                let mut unit_ids = selected_units();
                // With no units selected, this is for the garrison of the selected building.
                if unit_ids.is_empty() && self.selected_building_id != 0 {
                    unit_ids.push(self.selected_building_id);
                }
                PlayerCommand::HoldFire {
                    player_id,
                    unit_ids,
                    enable: explicit_enable(cmd),
                }
            }
            CommandType::RepairUnit => PlayerCommand::RepairUnit {
                player_id,
                engineer_ids: selected_units(),
                unit_id: cmd.target_entity_id,
                shift_queue,
            },
            CommandType::RepairAtBuilding => PlayerCommand::RepairAtBuilding {
                player_id,
                unit_ids: selected_units(),
                building_id: cmd.target_entity_id,
                shift_queue,
            },
            CommandType::EjectDocked => PlayerCommand::EjectDocked {
                player_id,
                building_id: target_or_selected_building,
            },
            CommandType::ArtilleryCall => PlayerCommand::ArtilleryCall {
                player_id,
                x: cmd.arg0,
                z: cmd.arg1,
            },
            CommandType::SmokeCall => PlayerCommand::SmokeCall {
                player_id,
                x: cmd.arg0,
                z: cmd.arg1,
            },
            CommandType::MapPing => PlayerCommand::MapPing {
                player_id,
                kind: MapPingKind::from_u8(cmd.param0 as u8)?,
                x: cmd.arg0,
                z: cmd.arg1,
            },
            CommandType::Noop
            | CommandType::SetSimPaused
            | CommandType::SetCameraBounds
            | CommandType::ClearSelection
            | CommandType::SelectEntity
            | CommandType::SelectBuilding
            | CommandType::SelectBox
            | CommandType::ResetDemo
            | CommandType::StartSkirmish => return None,
        })
    }

    fn first_selected_engineer(&self, player_id: u8) -> Option<u32> {
        self.selected_unit_ids(player_id).into_iter().find(|&id| {
            self.units
                .index_of(id)
                .is_some_and(|i| self.units.kind[i] == UnitKind::Engineer as u8)
        })
    }

    /// In the demo, infantry dig in at once.
    fn fortify_selected_demo_units(&mut self, enable: Option<bool>) {
        for i in 0..self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_SELECTED) == 0
                || self.units.kind[i] != UnitKind::Infantry as u8
            {
                continue;
            }
            let is_fortified = (self.units.flags[i] & UNIT_FLAG_FORTIFIED) != 0;
            if enable.unwrap_or(!is_fortified) {
                self.units.flags[i] |= UNIT_FLAG_FORTIFIED;
                self.units.flags[i] &= !UNIT_FLAG_MOVING;
                self.units.vel_x[i] = 0.0;
                self.units.vel_z[i] = 0.0;
            } else {
                self.units.flags[i] &= !UNIT_FLAG_FORTIFIED;
            }
        }
    }
}

fn select_mode(cmd: &SimCommand) -> SelectMode {
    if (cmd.flags & CMD_FLAG_SUBTRACTIVE) != 0 {
        SelectMode::Remove
    } else if (cmd.flags & CMD_FLAG_ADDITIVE) != 0 {
        SelectMode::Add
    } else {
        SelectMode::Replace
    }
}

/// `None` means toggle.
fn explicit_enable(cmd: &SimCommand) -> Option<bool> {
    match cmd.param0 {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

fn seed(cmd: &SimCommand) -> u64 {
    match cmd.param0 {
        0 => 42,
        seed => seed as u64,
    }
}

/// `target_entity_id` holds the player count in its lowest byte and the team count in the next.
fn skirmish_config(cmd: &SimCommand) -> MatchConfig {
    let players = ((cmd.target_entity_id & 0xFF) as u8).max(2);
    let teams = (((cmd.target_entity_id >> 8) & 0xFF) as u8).max(2);
    if cmd.arg0 >= 64.0 && cmd.arg1 >= 64.0 {
        let (width, height) = (cmd.arg0.round() as u32, cmd.arg1.round() as u32);
        MatchConfig::symmetric_sized(seed(cmd), players, teams, width, height)
    } else {
        MatchConfig::symmetric(seed(cmd), players, teams)
    }
}
