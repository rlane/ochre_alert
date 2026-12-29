//! What the player did during a match, and how to repeat it.

use rts_proto::{BugReportCheat, BugReportSelectionEvent, BugReportSimCommand};
use rts_sim::abi::{CommandType, SimCommand};
use rts_sim::{PlayerCommand, World};

/// Everything a player did, each list in order.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Inputs {
    pub commands: Vec<BugReportSimCommand>,
    pub selections: Vec<BugReportSelectionEvent>,
    pub cheats: Vec<BugReportCheat>,
}

impl Inputs {
    pub fn len_cursors(&self) -> (usize, usize, usize) {
        (
            self.commands.len(),
            self.selections.len(),
            self.cheats.len(),
        )
    }

    pub fn truncate_after(&mut self, max_tick: u32) {
        self.commands.retain(|c| c.tick <= max_tick);
        self.selections.retain(|s| s.tick <= max_tick);
        self.cheats.retain(|c| c.tick <= max_tick);
    }

    pub fn truncate_from(&mut self, from_tick: u32) {
        self.commands.retain(|c| c.tick < from_tick);
        self.selections.retain(|s| s.tick < from_tick);
        self.cheats.retain(|c| c.tick < from_tick);
    }

    pub fn truncate_to_cursors(&mut self, (cmds, sels, cheats): (usize, usize, usize)) {
        self.commands.truncate(cmds.min(self.commands.len()));
        self.selections.truncate(sels.min(self.selections.len()));
        self.cheats.truncate(cheats.min(self.cheats.len()));
    }
}

/// Repeats [`Inputs`] at their ticks.
pub struct InputQueue<'a> {
    commands: &'a [BugReportSimCommand],
    selections: &'a [BugReportSelectionEvent],
    cheats: &'a [BugReportCheat],
}

impl<'a> InputQueue<'a> {
    pub fn new(inputs: &'a Inputs) -> Self {
        Self::from_cursors(inputs, (0, 0, 0))
    }

    pub fn from_cursors(inputs: &'a Inputs, cursors: (usize, usize, usize)) -> Self {
        Self {
            commands: inputs.commands.get(cursors.0..).unwrap_or(&[]),
            selections: inputs.selections.get(cursors.1..).unwrap_or(&[]),
            cheats: inputs.cheats.get(cursors.2..).unwrap_or(&[]),
        }
    }

    pub fn cursors(&self, inputs: &Inputs) -> (usize, usize, usize) {
        (
            inputs.commands.len() - self.commands.len(),
            inputs.selections.len() - self.selections.len(),
            inputs.cheats.len() - self.cheats.len(),
        )
    }

    /// Repeats everything that came before the step that follows `world.tick`. `on_order` hears of
    /// each order to units or buildings before it takes effect. Fails if a cheat does.
    pub fn apply_due(
        &mut self,
        world: &mut World,
        mut on_order: impl FnMut(&World, &PlayerCommand),
    ) -> Result<(), String> {
        self.apply_due_between_steps(world)?;
        while let Some(command) = take_due(&mut self.commands, world.tick, |c| c.tick) {
            let command = to_sim_command(command);
            // The time that a match stood still leaves no trace in it.
            if command.cmd_type == CommandType::SetSimPaused {
                continue;
            }
            if let Some(order) = world.resolve_command(&command) {
                on_order(world, &order);
            }
            world.apply_command(command);
        }
        Ok(())
    }

    /// Like [`Self::apply_due`], without the commands, which only take effect in a step.
    pub fn apply_due_between_steps(&mut self, world: &mut World) -> Result<(), String> {
        while let Some(cheat) = take_due(&mut self.cheats, world.tick, |c| c.tick) {
            world.run_console_command(&cheat.input)?;
        }
        while let Some(selection) = take_due(&mut self.selections, world.tick, |s| s.tick) {
            let player = world.local_player_id;
            if selection.is_building {
                world.select_building_ids(player, &selection.ids);
            } else {
                world.select_entity_ids(player, &selection.ids);
            }
        }
        Ok(())
    }
}

fn take_due<'a, T>(queue: &mut &'a [T], tick: u32, tick_of: impl Fn(&T) -> u32) -> Option<&'a T> {
    let (first, rest) = queue.split_first()?;
    if tick_of(first) > tick {
        return None;
    }
    *queue = rest;
    Some(first)
}

fn to_sim_command(c: &BugReportSimCommand) -> SimCommand {
    SimCommand {
        cmd_type: CommandType::from_u32(c.cmd_type),
        player_id: c.player_id,
        team_id: c.team_id,
        flags: c.flags,
        target_entity_id: c.target_entity_id,
        param0: c.param0,
        arg0: c.args[0],
        arg1: c.args[1],
        arg2: c.args[2],
        arg3: c.args[3],
    }
}
