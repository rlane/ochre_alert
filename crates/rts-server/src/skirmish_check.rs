//! Checks the recording of a skirmish that somebody uploaded by simulating the match again, and
//! makes a replay of what really happened.
//!
//! Uploads come from strangers, and a match can be made to take very long or to crash the
//! simulation. So the server runs this in a process of its own (`rts-server replay
//! check-skirmish`), which [`limit_this_process`] keeps from taking too much.

use std::io::{self, Write};

use rts_proto::{NetCommand, PlayerRosterEntry, DEFAULT_TICK_HZ, PROTOCOL_VERSION};
use rts_sim::map_layout::MapLayout;
use rts_skirmish::{InputQueue, RecordingError, SkirmishRecording, HUMAN};

use crate::replay::{ReplayHeader, ReplayRecorder};
use crate::sim_adapter::{check_match_end, extract_tick_data};

/// Processor time for one recording. 40 minutes with 8 players take 15 to 50 seconds.
const MAX_CPU_SECS: u64 = 240;
const MAX_MEMORY_BYTES: u64 = 2 << 30;

const KEYFRAME_INTERVAL: u32 = 200;

#[derive(Debug)]
pub enum CheckError {
    /// The recording is not what a skirmish of this build makes.
    Invalid(String),
    Io(io::Error),
}

impl std::fmt::Display for CheckError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(reason) => f.write_str(reason),
            Self::Io(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for CheckError {}

impl From<io::Error> for CheckError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<RecordingError> for CheckError {
    fn from(err: RecordingError) -> Self {
        Self::Invalid(err.0)
    }
}

/// Lets everything else on the computer go first, and ends the process if it takes far too long or
/// too much memory.
pub fn limit_this_process() -> io::Result<()> {
    #[cfg(unix)]
    {
        use rustix::process::{nice, setrlimit, Resource, Rlimit};
        let limit = |max| Rlimit {
            current: Some(max),
            maximum: Some(max),
        };
        nice(19)?;
        setrlimit(Resource::Cpu, limit(MAX_CPU_SECS))?;
        setrlimit(Resource::As, limit(MAX_MEMORY_BYTES))?;
    }
    Ok(())
}

/// Simulates an encoded [`SkirmishRecording`], and writes the match to `out` as the compressed
/// content of an `.oareplay` file of at most about `max_bytes`. If this fails, `out` is useless.
pub fn check_skirmish(recording: &[u8], out: impl Write, max_bytes: u64) -> Result<(), CheckError> {
    let recording = SkirmishRecording::decode(recording)?;
    let (config, mut world, mut bots) = recording.start()?;

    let roster = config.players.iter().map(|p| {
        let bot = bots.bots.iter().find(|b| b.player_id == p.player_id);
        PlayerRosterEntry {
            player_id: p.player_id,
            team_id: p.team_id,
            is_ai: p.is_ai,
            name: bot.map_or_else(|| p.name.clone(), |b| b.profile.player_name(p.player_id)),
        }
    });
    let mut replay = ReplayRecorder::new(ReplayHeader {
        protocol_version: PROTOCOL_VERSION,
        map_seed: config.seed,
        map_width: config.map_width as u16,
        map_height: config.map_height as u16,
        tick_hz: DEFAULT_TICK_HZ,
        keyframe_interval: KEYFRAME_INTERVAL,
        roster: roster.collect(),
        map: config.map,
        layout: config
            .layout
            .as_deref()
            .map(MapLayout::encode)
            .unwrap_or_default(),
    });
    let mut out = zstd::stream::write::Encoder::new(
        Limited {
            out,
            left: max_bytes,
        },
        3,
    )?;
    replay.record_tick(&extract_tick_data(&world, &[]).omniscient);

    let mut inputs = InputQueue::new(&recording.inputs);
    let mut has_ended = false;
    while world.tick < recording.final_tick {
        let tick = world.tick;
        let mut record = |player_id, order: &_| {
            // A player may go on after the end, but nobody wants to see that.
            if !has_ended {
                for (flags, wire) in NetCommand::from_player_command(order) {
                    replay.record_command(tick, player_id, flags, &wire);
                }
            }
        };
        inputs
            .apply_due(&mut world, |_, order| record(HUMAN, order))
            .map_err(CheckError::Invalid)?;
        for (player_id, order) in bots.think(&world) {
            record(player_id, &order);
            world.apply_player_command(order);
        }
        world.step();
        if world.tick == tick {
            return Err(CheckError::Invalid("the match stands still".into()));
        }
        if has_ended {
            continue;
        }
        for thought in bots.take_thoughts() {
            replay.record_bot_thought(thought.tick, thought.player_id, &thought.thought);
        }
        replay.record_tick(&extract_tick_data(&world, &[]).omniscient);
        if let Some((winner, reason, stats)) = check_match_end(&world, None) {
            replay.record_match_ended(world.tick, winner, reason, &stats);
            has_ended = true;
        }
        out.write_all(&replay.take_raw())?;
    }
    if world.state_hash() != recording.final_hash {
        let message = "the match goes differently when it is simulated again";
        return Err(CheckError::Invalid(message.into()));
    }
    out.finish()?;
    Ok(())
}

struct Limited<W> {
    out: W,
    left: u64,
}

impl<W: Write> Write for Limited<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.len() as u64 > self.left {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "the replay is too large",
            ));
        }
        let n = self.out.write(buf)?;
        self.left -= n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}
