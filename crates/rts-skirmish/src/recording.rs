//! What a client uploads after a skirmish: how it started, what the player did, and how it stood
//! at the end. It has no game state in it, so there is none to believe: whoever wants to know what
//! happened has to simulate the match again.

use rts_ai::{BotManager, BotProfile};
use rts_proto::{
    BugReportSelectionEvent, BugReportSimCommand, ProtoError, WireReader, WireWriter, MAX_PLAYERS,
    MAX_SKIRMISH_RECORDING_BYTES,
};
use rts_sim::abi::CommandType;
use rts_sim::map_layout;
use rts_sim::types::{clamp_team_count, nearest_map_size};
use rts_sim::{MapId, MatchConfig, World};

use crate::inputs::Inputs;
use crate::{follow_plans, make_bots, select_starting_engineer, skirmish_config, HUMAN};

const MAGIC: [u8; 4] = *b"OASR";
const FORMAT_VERSION: u8 = 1;

/// Shorter matches (1 minute) say nothing about how people play.
pub const MIN_TICKS: u32 = 60 * rts_sim::SIM_TICK_HZ;

/// Longest match (2 hours) that can be uploaded.
pub const MAX_TICKS: u32 = 2 * 3600 * rts_sim::SIM_TICK_HZ;

const MAX_SEED: u64 = u32::MAX as u64;
const MAX_AI_DIFFICULTY: u8 = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct SkirmishRecording {
    pub seed: u64,
    pub map: MapId,
    pub map_size: u16,
    pub player_count: u8,
    pub team_count: u8,
    pub ai_difficulty: u8,
    /// Bot and plan of each AI player, such as `neon_high#air`.
    pub bots: Vec<String>,
    pub final_tick: u32,
    /// [`World::state_hash`] at `final_tick`.
    pub final_hash: u64,
    pub inputs: Inputs,
}

/// Why a recording can't be from a skirmish that this build ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingError(pub String);

impl std::fmt::Display for RecordingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RecordingError {}

impl From<ProtoError> for RecordingError {
    fn from(err: ProtoError) -> Self {
        Self(format!("malformed: {err}"))
    }
}

fn require(condition: bool, problem: &str) -> Result<(), RecordingError> {
    if condition {
        Ok(())
    } else {
        Err(RecordingError(problem.to_string()))
    }
}

/// Whether players give such commands during a skirmish.
fn is_player_command(cmd_type: u32) -> bool {
    let known = CommandType::from_u32(cmd_type);
    known as u32 == cmd_type
        && !matches!(
            known,
            CommandType::Noop
                | CommandType::SetCameraBounds
                | CommandType::SetSimPaused
                | CommandType::StartSkirmish
        )
}

impl SkirmishRecording {
    /// Fails if this is not something that can be uploaded.
    pub fn encode(&self) -> Result<Vec<u8>, RecordingError> {
        require(self.inputs.cheats.is_empty(), "the player cheated")?;
        let mut w = WireWriter::with_capacity(64 << 10);
        w.write_bytes(&MAGIC);
        w.write_u8(FORMAT_VERSION);
        w.write_u64(self.seed);
        w.write_short_str(self.map.id());
        w.write_u16(self.map_size);
        w.write_u8(self.player_count);
        w.write_u8(self.team_count);
        w.write_u8(self.ai_difficulty);
        w.write_u8(self.bots.len() as u8);
        for bot in &self.bots {
            w.write_short_str(bot);
        }
        w.write_u32(self.final_tick);
        w.write_u64(self.final_hash);

        let commands = || {
            let all = self.inputs.commands.iter();
            all.filter(|c| c.cmd_type != CommandType::SetSimPaused as u32)
        };
        w.write_u32(commands().count() as u32);
        for c in commands() {
            // Not written, because nobody else can give commands.
            require(
                c.player_id == HUMAN && c.team_id == 0,
                "a command by another player",
            )?;
            w.write_u32(c.tick);
            w.write_u8(c.cmd_type as u8);
            w.write_u16(c.flags);
            w.write_u32(c.target_entity_id);
            w.write_u32(c.param0);
            for arg in c.args {
                w.write_f32(arg);
            }
        }
        w.write_u32(self.inputs.selections.len() as u32);
        for s in &self.inputs.selections {
            w.write_u32(s.tick);
            w.write_bool(s.is_building);
            w.write_u32_vec(&s.ids);
        }
        let bytes = w.into_bytes();
        require(bytes.len() <= MAX_SKIRMISH_RECORDING_BYTES, "too large")?;
        // Whatever the server would refuse need not be sent.
        Self::decode(&bytes)?;
        Ok(bytes)
    }

    /// Reads bytes that may come from anywhere. The result is plausible, but only a simulation can
    /// tell whether `final_hash` is right.
    pub fn decode(bytes: &[u8]) -> Result<Self, RecordingError> {
        require(bytes.len() <= MAX_SKIRMISH_RECORDING_BYTES, "too large")?;
        let mut r = WireReader::new(bytes);
        require(r.read_bytes(4)? == MAGIC, "not a skirmish recording")?;
        require(r.read_u8()? == FORMAT_VERSION, "unknown format version")?;
        let mut recording = Self {
            seed: r.read_u64()?,
            map: r.read_map_id()?,
            map_size: r.read_u16()?,
            player_count: r.read_u8()?,
            team_count: r.read_u8()?,
            ai_difficulty: r.read_u8()?,
            bots: Vec::new(),
            final_tick: 0,
            final_hash: 0,
            inputs: Inputs::default(),
        };
        for _ in 0..r.read_u8()? {
            recording.bots.push(r.read_short_str()?);
        }
        recording.final_tick = r.read_u32()?;
        recording.final_hash = r.read_u64()?;
        recording.check_setup()?;

        let final_tick = recording.final_tick;
        let mut last_tick = 0;
        for _ in 0..r.read_u32()? {
            let tick = r.read_u32()?;
            require(tick >= last_tick, "commands out of order")?;
            // A command takes effect in the step after its tick.
            require(tick < final_tick, "a command after the end")?;
            last_tick = tick;
            let command = BugReportSimCommand {
                tick,
                cmd_type: u32::from(r.read_u8()?),
                player_id: HUMAN,
                team_id: 0,
                flags: r.read_u16()?,
                target_entity_id: r.read_u32()?,
                param0: r.read_u32()?,
                args: [r.read_f32()?, r.read_f32()?, r.read_f32()?, r.read_f32()?],
            };
            require(
                is_player_command(command.cmd_type),
                "a command that players can't give",
            )?;
            recording.inputs.commands.push(command);
        }
        last_tick = 0;
        for _ in 0..r.read_u32()? {
            let tick = r.read_u32()?;
            require(tick >= last_tick, "selections out of order")?;
            require(tick <= final_tick, "a selection after the end")?;
            last_tick = tick;
            let selection = BugReportSelectionEvent {
                tick,
                is_building: r.read_bool()?,
                ids: r.read_u32_vec(u16::MAX as usize)?,
            };
            recording.inputs.selections.push(selection);
        }
        r.ensure_eof()?;
        require(!recording.inputs.commands.is_empty(), "nobody played")?;
        Ok(recording)
    }

    fn check_setup(&self) -> Result<(), RecordingError> {
        require(self.seed <= MAX_SEED, "impossible map seed")?;
        let size = u32::from(self.map_size);
        require(nearest_map_size(size, size) == size, "unknown map size")?;
        let teams = self.team_count;
        require(clamp_team_count(teams) == teams, "impossible team count")?;
        require(
            (teams..=MAX_PLAYERS).contains(&self.player_count),
            "impossible player count",
        )?;
        require(
            self.ai_difficulty <= MAX_AI_DIFFICULTY,
            "unknown difficulty",
        )?;
        require(
            self.bots.len() == usize::from(self.player_count) - 1,
            "wrong number of bots",
        )?;
        require(
            self.bots.iter().all(|b| BotProfile::from_id(b).is_some()),
            "unknown bot",
        )?;
        require(self.final_tick >= MIN_TICKS, "too short")?;
        require(self.final_tick <= MAX_TICKS, "too long")
    }

    /// The match at its first tick. Takes up to a second or two, because it makes the map.
    pub fn start(&self) -> Result<(MatchConfig, World, BotManager), RecordingError> {
        let mut config = skirmish_config(
            self.seed,
            self.player_count,
            self.team_count,
            self.map_size,
            self.map_size,
            self.ai_difficulty,
        );
        config.map = self.map;
        let (seed, teams, size) = (config.seed, config.team_count, config.map_width);
        let layout = map_layout::layout_for_seed(config.map, seed, teams, size);
        require(layout.is_some(), "this map does not exist")?;
        config.layout = layout.map(Into::into);

        let mut bots = make_bots(&config, &self.bots, self.ai_difficulty);
        follow_plans(&mut bots, &self.bots);
        require(
            bots.bots
                .iter()
                .zip(&self.bots)
                .all(|(b, s)| b.spec() == *s),
            "unknown plan of a bot",
        )?;
        let mut world = World::new_match(config.clone());
        select_starting_engineer(&mut world);
        Ok((config, world, bots))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(tick: u32, cmd_type: CommandType) -> BugReportSimCommand {
        BugReportSimCommand {
            tick,
            cmd_type: cmd_type as u32,
            player_id: 0,
            team_id: 0,
            flags: 1,
            target_entity_id: 7,
            param0: 3,
            args: [1.5, -2.0, 0.0, 4.0],
        }
    }

    fn recording() -> SkirmishRecording {
        SkirmishRecording {
            seed: 77,
            map: MapId::Farmland,
            map_size: 192,
            player_count: 3,
            team_count: 2,
            ai_difficulty: 2,
            bots: vec!["neon_high#air".into(), "opus_med".into()],
            final_tick: 5000,
            final_hash: u64::MAX - 5,
            inputs: Inputs {
                commands: vec![
                    command(0, CommandType::Move),
                    command(4999, CommandType::Stop),
                ],
                selections: vec![BugReportSelectionEvent {
                    tick: 5000,
                    is_building: true,
                    ids: vec![1, 2, 3],
                }],
                cheats: Vec::new(),
            },
        }
    }

    #[test]
    fn recordings_survive_encoding() {
        let original = recording();
        let bytes = original.encode().unwrap();
        assert_eq!(SkirmishRecording::decode(&bytes).unwrap(), original);
    }

    #[test]
    fn pauses_are_left_out() {
        let mut paused = recording();
        let pause = command(10, CommandType::SetSimPaused);
        paused.inputs.commands.insert(1, pause);
        let bytes = paused.encode().unwrap();
        assert_eq!(SkirmishRecording::decode(&bytes).unwrap(), recording());
    }

    /// Encoding checks what it wrote by decoding it, as the server does.
    #[test]
    fn impossible_recordings_are_refused() {
        type Change = fn(&mut SkirmishRecording);
        let cases: &[(&str, Change)] = &[
            ("impossible map seed", |r| r.seed = 1 << 40),
            ("unknown map size", |r| r.map_size = 200),
            ("impossible team count", |r| r.team_count = 1),
            ("impossible team count", |r| r.team_count = 9),
            ("impossible player count", |r| r.player_count = 200),
            ("unknown difficulty", |r| r.ai_difficulty = 4),
            ("wrong number of bots", |r| r.bots.truncate(1)),
            ("unknown bot", |r| r.bots[0] = "skynet".into()),
            ("too short", |r| r.final_tick = 5),
            ("too long", |r| r.final_tick = u32::MAX),
            ("nobody played", |r| r.inputs.commands.clear()),
            ("after the end", |r| r.inputs.commands[1].tick = 5000),
            ("after the end", |r| r.inputs.selections[0].tick = 5001),
            ("out of order", |r| r.inputs.commands.swap(0, 1)),
            ("another player", |r| r.inputs.commands[0].player_id = 1),
            ("another player", |r| r.inputs.commands[0].team_id = 1),
            ("malformed", |r| r.inputs.commands[0].args[2] = f32::NAN),
            ("players can't give", |r| {
                r.inputs.commands[0] = command(0, CommandType::StartSkirmish)
            }),
            ("players can't give", |r| {
                r.inputs.commands[0].cmd_type = 2; // Reads as a move, but nobody sends it.
            }),
            ("cheated", |r| {
                let input = "give 1000".to_string();
                r.inputs.cheats = vec![rts_proto::BugReportCheat { tick: 1, input }];
            }),
        ];
        for (want, change) in cases {
            let mut changed = recording();
            change(&mut changed);
            let err = changed.encode().expect_err(want).0;
            assert!(err.contains(want), "{err:?} instead of {want:?}");
        }
    }

    #[test]
    fn unknown_plans_are_refused() {
        let mut changed = recording();
        changed.bots[0] = "neon_high#teleport".into();
        let err = changed.start().expect_err("no such plan").0;
        assert!(err.contains("unknown plan"), "{err}");
    }

    #[test]
    fn damaged_bytes_never_panic() {
        let bytes = recording().encode().unwrap();
        for len in 0..bytes.len() {
            assert!(SkirmishRecording::decode(&bytes[..len]).is_err());
        }
        for i in 0..bytes.len() {
            for bit in 0..8 {
                let mut damaged = bytes.clone();
                damaged[i] ^= 1 << bit;
                let _ = SkirmishRecording::decode(&damaged);
            }
        }
        // Claims 4 billion commands and has none.
        let mut longer = bytes;
        longer.push(0);
        assert!(SkirmishRecording::decode(&longer).is_err());
    }
}
