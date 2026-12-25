//! Zstd-compressed omniscient replay recorder, reader, verifier, and keyframe scrubber.
//!
//! File format (`.oareplay`, matching `docs/NET_PROTOCOL.md` Section 8):
//! Compressed with Zstd:
//! - Magic: `b"OAR3"` (4 bytes)
//! - `ReplayHeader`, which ends with the encoded map layout
//! - Repeated records: `record_type: u8`, `payload_len: u32`, `payload: [u8; payload_len]`
//!   - `0x01`: `FullBaselineSnapshot` (omniscient keyframe)
//!   - `0x02`: `DeltaSnapshot` (omniscient per-tick delta)
//!   - `0x03`: Executed command (`tick: u32, player_id: u8, flags: u8, NetCommand`)
//!   - `0x04`: `MatchEnded` payload
//!   - `0x05`: `WorldCheckpoint` (`.oastate`) forkable full simulation snapshot (`tick: u32, blob`)
//!   - `0x06`: Bot thought (`tick: u32, player_id: u8, is_shift: u8, tag, why, text: MessageString`)

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use rts_ai::Thought;
use rts_proto::{
    BugReportBundle, BugReportCommand, BugReportInitialSetup, ClientDeltaEncoder, ClientViewState,
    DeltaSnapshot, FullBaselineSnapshot, MatchEndReason, NetCommand, OmniscientTickView,
    PlayerMatchStats, PlayerRosterEntry, ProtoError, WireReader, WireWriter, NO_PLAYER,
    OMNISCIENT_TEAM, PROTOCOL_VERSION,
};
use rts_sim::types::MapId;
use rts_sim::World;

use crate::sim_adapter::apply_net_command;

pub const REPLAY_MAGIC: [u8; 4] = *b"OAR3";

const REC_KEYFRAME: u8 = 0x01;
const REC_DELTA: u8 = 0x02;
const REC_COMMAND: u8 = 0x03;
const REC_MATCH_ENDED: u8 = 0x04;
const REC_CHECKPOINT: u8 = 0x05;
const REC_BOT_THOUGHT: u8 = 0x06;

/// Replay encode/decode/verification errors.
#[derive(Debug)]
pub enum ReplayError {
    Io(io::Error),
    Proto(ProtoError),
    InvalidMagic,
    UnsupportedVersion(u16),
    UnknownRecordType(u8),
    NoKeyframeBeforeTick(u32),
    EmptyReplay,
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "replay I/O error: {e}"),
            Self::Proto(e) => write!(f, "replay protocol error: {e}"),
            Self::InvalidMagic => write!(f, "invalid replay magic (expected OAR3)"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported replay protocol version {v}"),
            Self::UnknownRecordType(t) => write!(f, "unknown replay record type 0x{t:02x}"),
            Self::NoKeyframeBeforeTick(t) => {
                write!(f, "no keyframe available at or before tick {t}")
            }
            Self::EmptyReplay => write!(f, "replay contains no keyframes"),
        }
    }
}

impl std::error::Error for ReplayError {}

impl From<io::Error> for ReplayError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<ProtoError> for ReplayError {
    fn from(e: ProtoError) -> Self {
        Self::Proto(e)
    }
}

/// Replay file header metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayHeader {
    pub protocol_version: u16,
    pub map_seed: u64,
    pub map_width: u16,
    pub map_height: u16,
    pub tick_hz: u16,
    pub keyframe_interval: u32,
    pub roster: Vec<PlayerRosterEntry>,
    pub map: MapId,
    /// `MapLayout::encode`d layout of the match.
    pub layout: Vec<u8>,
}

impl ReplayHeader {
    fn encode(&self, w: &mut WireWriter) {
        w.write_bytes(&REPLAY_MAGIC);
        w.write_u16(self.protocol_version);
        w.write_u64(self.map_seed);
        w.write_u16(self.map_width);
        w.write_u16(self.map_height);
        w.write_u16(self.tick_hz);
        w.write_u32(self.keyframe_interval);
        let len = self.roster.len().min(u8::MAX as usize);
        w.write_u8(len as u8);
        for entry in &self.roster[..len] {
            entry.encode(w);
        }
        w.write_short_str(self.map.id());
        w.write_blob(&self.layout);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<Self, ReplayError> {
        if r.read_bytes(4)? != REPLAY_MAGIC {
            return Err(ReplayError::InvalidMagic);
        }
        let protocol_version = r.read_u16()?;
        if protocol_version != PROTOCOL_VERSION {
            return Err(ReplayError::UnsupportedVersion(protocol_version));
        }
        let map_seed = r.read_u64()?;
        let map_width = r.read_u16()?;
        let map_height = r.read_u16()?;
        let tick_hz = r.read_u16()?;
        let keyframe_interval = r.read_u32()?;
        let len = r.read_u8()? as usize;
        let mut roster = Vec::with_capacity(len);
        for _ in 0..len {
            roster.push(PlayerRosterEntry::decode(r)?);
        }
        let map = r.read_map_id()?;
        let layout = r.read_blob(rts_sim::map_layout::MAX_LAYOUT_BYTES)?;
        Ok(Self {
            protocol_version,
            map_seed,
            map_width,
            map_height,
            tick_hz,
            keyframe_interval,
            roster,
            map,
            layout,
        })
    }
}

/// Logged command entry inside a replay.
#[derive(Debug, Clone, PartialEq)]
pub struct ReplayCommandEntry {
    pub tick: u32,
    pub player_id: u8,
    pub flags: u8,
    pub command: NetCommand,
}

/// What a bot thought during the match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayBotThought {
    pub tick: u32,
    pub player_id: u8,
    pub thought: Thought,
}

/// Logged match-ended record inside a replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayMatchEnded {
    pub tick: u32,
    pub winning_team: u8,
    pub reason: MatchEndReason,
    pub stats: Vec<PlayerMatchStats>,
}

/// Embedded forkable `WorldCheckpoint` (`.oastate`) captured at a specific tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayCheckpointEntry {
    pub tick: u32,
    pub bytes: Vec<u8>,
}

/// Summary returned by [`ReplayReader::verify_integrity`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaySummary {
    pub map_seed: u64,
    pub map_width: u16,
    pub map_height: u16,
    pub keyframe_count: usize,
    pub checkpoint_count: usize,
    pub delta_count: usize,
    pub command_count: usize,
    pub first_tick: u32,
    pub last_tick: u32,
    pub final_unit_count: usize,
    pub final_building_count: usize,
    pub match_ended: bool,
}

/// Records omniscient keyframes, per-tick deltas, and executed commands into a Zstd replay stream.
pub struct ReplayRecorder {
    header: ReplayHeader,
    encoder: ClientDeltaEncoder,
    raw_stream: WireWriter,
    has_initial_keyframe: bool,
    last_keyframe_tick: u32,
}

impl ReplayRecorder {
    pub fn new(header: ReplayHeader) -> Self {
        let mut raw_stream = WireWriter::with_capacity(64 * 1024);
        header.encode(&mut raw_stream);
        Self {
            header,
            encoder: ClientDeltaEncoder::new(NO_PLAYER, OMNISCIENT_TEAM),
            raw_stream,
            has_initial_keyframe: false,
            last_keyframe_tick: 0,
        }
    }

    /// Records an executed player/AI command at `tick`.
    pub fn record_command(&mut self, tick: u32, player_id: u8, flags: u8, command: &NetCommand) {
        let mut payload = WireWriter::with_capacity(64);
        payload.write_u32(tick);
        payload.write_u8(player_id);
        payload.write_u8(flags);
        command.encode(&mut payload);
        self.write_record(REC_COMMAND, payload.as_slice());
    }

    pub fn record_bot_thought(&mut self, tick: u32, player_id: u8, thought: &Thought) {
        let mut payload = WireWriter::with_capacity(192);
        payload.write_u32(tick);
        payload.write_u8(player_id);
        payload.write_u8(u8::from(thought.is_shift));
        payload.write_msg_str(&thought.tag);
        payload.write_msg_str(&thought.why);
        payload.write_msg_str(&thought.text);
        self.write_record(REC_BOT_THOUGHT, payload.as_slice());
    }

    /// Records the omniscient tick state as either a keyframe or incremental delta.
    pub fn record_tick(&mut self, world: &OmniscientTickView) {
        let interval = self.header.keyframe_interval.max(1);
        let need_keyframe = !self.has_initial_keyframe
            || world.tick.saturating_sub(self.last_keyframe_tick) >= interval;

        if need_keyframe {
            let kf = self.encoder.build_baseline(world, &[]);
            let mut payload = WireWriter::with_capacity(4096);
            kf.encode(&mut payload);
            self.write_record(REC_KEYFRAME, payload.as_slice());
            self.has_initial_keyframe = true;
            self.last_keyframe_tick = world.tick;
        } else {
            let delta = self.encoder.build_delta(world, &[]);
            let mut payload = WireWriter::with_capacity(1024);
            delta.encode(&mut payload);
            self.write_record(REC_DELTA, payload.as_slice());
        }
    }

    /// Records a forkable `WorldCheckpoint` (`.oastate`) payload at `tick`.
    pub fn record_checkpoint(&mut self, tick: u32, checkpoint_bytes: &[u8]) {
        let mut payload = WireWriter::with_capacity(checkpoint_bytes.len() + 8);
        payload.write_u32(tick);
        payload.write_blob(checkpoint_bytes);
        self.write_record(REC_CHECKPOINT, payload.as_slice());
    }

    /// Records the terminal match-ended event.
    pub fn record_match_ended(
        &mut self,
        tick: u32,
        winning_team: u8,
        reason: MatchEndReason,
        stats: &[PlayerMatchStats],
    ) {
        let mut payload = WireWriter::with_capacity(128);
        payload.write_u32(tick);
        payload.write_u8(winning_team);
        payload.write_u8(reason as u8);
        let len = stats.len().min(u8::MAX as usize);
        payload.write_u8(len as u8);
        for st in &stats[..len] {
            st.encode(&mut payload);
        }
        self.write_record(REC_MATCH_ENDED, payload.as_slice());
    }

    /// Produces a compressed Zstd `.oareplay` byte buffer from everything recorded so far.
    pub fn encode_zstd(&self) -> Result<Vec<u8>, ReplayError> {
        let compressed = zstd::stream::encode_all(self.raw_stream.as_slice(), 3)?;
        Ok(compressed)
    }

    /// Takes out what was recorded since the last call, uncompressed. All parts together are the
    /// content of a replay file, and `encode_zstd` no longer works.
    pub fn take_raw(&mut self) -> Vec<u8> {
        std::mem::replace(&mut self.raw_stream, WireWriter::with_capacity(4096)).into_bytes()
    }

    fn write_record(&mut self, rec_type: u8, payload: &[u8]) {
        self.raw_stream.write_u8(rec_type);
        self.raw_stream.write_u32(payload.len() as u32);
        self.raw_stream.write_bytes(payload);
    }
}

/// Decoded replay container supporting fast keyframe scrubbing, forkable checkpoint extraction,
/// and integrity verification.
#[derive(Debug, Clone)]
pub struct ReplayReader {
    pub header: ReplayHeader,
    pub keyframes: Vec<FullBaselineSnapshot>,
    pub checkpoints: Vec<ReplayCheckpointEntry>,
    pub deltas: Vec<DeltaSnapshot>,
    pub commands: Vec<ReplayCommandEntry>,
    pub bot_thoughts: Vec<ReplayBotThought>,
    pub match_ended: Option<ReplayMatchEnded>,
}

impl ReplayReader {
    /// Loads and decompresses a Zstd `.oareplay` file from disk.
    pub fn from_file(path: &Path) -> Result<Self, ReplayError> {
        let bytes = fs::read(path)?;
        Self::from_zstd_bytes(&bytes)
    }

    /// Decompresses and parses a Zstd `.oareplay` byte slice.
    ///
    /// Backwards-compatible with older `.oareplay` streams that do not contain `0x05` checkpoints.
    pub fn from_zstd_bytes(bytes: &[u8]) -> Result<Self, ReplayError> {
        let raw = zstd::stream::decode_all(bytes)?;
        let mut r = WireReader::new(&raw);
        let header = ReplayHeader::decode(&mut r)?;

        let mut keyframes = Vec::new();
        let mut checkpoints = Vec::new();
        let mut deltas = Vec::new();
        let mut commands = Vec::new();
        let mut bot_thoughts = Vec::new();
        let mut match_ended = None;

        while r.remaining() > 0 {
            let rec_type = r.read_u8()?;
            let payload_len = r.read_u32()? as usize;
            let payload = r.read_bytes(payload_len)?;
            let mut pr = WireReader::new(payload);
            match rec_type {
                REC_KEYFRAME => {
                    let kf = FullBaselineSnapshot::decode(&mut pr)?;
                    pr.ensure_eof()?;
                    keyframes.push(kf);
                }
                REC_DELTA => {
                    let delta = DeltaSnapshot::decode(&mut pr)?;
                    pr.ensure_eof()?;
                    deltas.push(delta);
                }
                REC_COMMAND => {
                    let tick = pr.read_u32()?;
                    let player_id = pr.read_u8()?;
                    let flags = pr.read_u8()?;
                    let command = NetCommand::decode(&mut pr)?;
                    pr.ensure_eof()?;
                    commands.push(ReplayCommandEntry {
                        tick,
                        player_id,
                        flags,
                        command,
                    });
                }
                REC_MATCH_ENDED => {
                    let tick = pr.read_u32()?;
                    let winning_team = pr.read_u8()?;
                    let reason = MatchEndReason::from_u8(pr.read_u8()?)?;
                    let len = pr.read_u8()? as usize;
                    let mut stats = Vec::with_capacity(len);
                    for _ in 0..len {
                        stats.push(PlayerMatchStats::decode(&mut pr)?);
                    }
                    pr.ensure_eof()?;
                    match_ended = Some(ReplayMatchEnded {
                        tick,
                        winning_team,
                        reason,
                        stats,
                    });
                }
                REC_CHECKPOINT => {
                    let tick = pr.read_u32()?;
                    // Cap single checkpoint blob at 32 MiB
                    let bytes = pr.read_blob(32 * 1024 * 1024)?;
                    pr.ensure_eof()?;
                    checkpoints.push(ReplayCheckpointEntry { tick, bytes });
                }
                REC_BOT_THOUGHT => {
                    let thought = ReplayBotThought {
                        tick: pr.read_u32()?,
                        player_id: pr.read_u8()?,
                        thought: Thought {
                            is_shift: pr.read_u8()? != 0,
                            tag: pr.read_msg_str()?,
                            why: pr.read_msg_str()?,
                            text: pr.read_msg_str()?,
                        },
                    };
                    pr.ensure_eof()?;
                    bot_thoughts.push(thought);
                }
                other => return Err(ReplayError::UnknownRecordType(other)),
            }
        }

        Ok(Self {
            header,
            keyframes,
            checkpoints,
            deltas,
            commands,
            bot_thoughts,
            match_ended,
        })
    }

    /// Returns the list of ticks that have omniscient keyframes.
    pub fn keyframe_ticks(&self) -> Vec<u32> {
        self.keyframes.iter().map(|k| k.tick).collect()
    }

    /// Returns the list of ticks that have embedded forkable `WorldCheckpoint` (`.oastate`) frames.
    pub fn checkpoint_ticks(&self) -> Vec<u32> {
        self.checkpoints.iter().map(|c| c.tick).collect()
    }

    /// Returns the nearest embedded checkpoint at or before `tick` without replaying forward.
    pub fn nearest_checkpoint_at(&self, tick: u32) -> Option<(u32, &[u8])> {
        self.checkpoints
            .iter()
            .rev()
            .find(|c| c.tick <= tick)
            .map(|c| (c.tick, c.bytes.as_slice()))
    }

    /// Extracts a forkable `WorldCheckpoint` (`.oastate`) at `tick`.
    ///
    /// Finds the nearest embedded checkpoint at or before `tick`. If its tick already equals
    /// `tick`, returns it directly; otherwise restores the checkpoint into `World`, replays all
    /// recorded commands forward tick-by-tick up to `tick`, and serializes the exact resulting
    /// `WorldCheckpoint`.
    pub fn extract_checkpoint_at(&self, tick: u32) -> Result<(u32, Vec<u8>), String> {
        let cp = self
            .checkpoints
            .iter()
            .rev()
            .find(|c| c.tick <= tick)
            .ok_or_else(|| format!("no embedded checkpoint at or before tick {tick}"))?;

        if cp.tick == tick {
            return Ok((cp.tick, cp.bytes.clone()));
        }

        let mut world = World::from_checkpoint_bytes(&cp.bytes)
            .map_err(|e| format!("failed to restore checkpoint at tick {}: {e}", cp.tick))?;

        let mut cmd_idx = self.commands.partition_point(|c| c.tick < world.tick);
        while world.tick < tick {
            let cur_tick = world.tick;
            while cmd_idx < self.commands.len() && self.commands[cmd_idx].tick == cur_tick {
                let entry = &self.commands[cmd_idx];
                apply_net_command(&mut world, entry.player_id, entry.flags, &entry.command);
                cmd_idx += 1;
            }
            world.step();
        }

        let out_bytes = world
            .to_checkpoint_bytes()
            .map_err(|e| format!("failed to serialize checkpoint at tick {}: {e}", world.tick))?;
        Ok((world.tick, out_bytes))
    }

    /// Exports a canonical `.oabug.json` [`BugReportBundle`] at `tick`, embedding the exact
    /// `.oastate` snapshot at `tick`, the initial tick-0 checkpoint (when present), all executed
    /// commands up to `tick`, and optionally the raw `.oareplay` stream.
    pub fn export_bug_report_at(
        &self,
        tick: u32,
        raw_replay_bytes: Option<&[u8]>,
        client_meta: serde_json::Value,
    ) -> Result<BugReportBundle, String> {
        let (actual_tick, current_state) = self.extract_checkpoint_at(tick)?;
        let initial_state = self
            .checkpoints
            .first()
            .filter(|c| c.tick == 0)
            .map(|c| c.bytes.as_slice());

        let replay_commands: Vec<BugReportCommand> = self
            .commands
            .iter()
            .filter(|c| c.tick < actual_tick)
            .map(|c| BugReportCommand {
                tick: c.tick,
                player_id: c.player_id,
                flags: c.flags,
                command: c.command.clone(),
            })
            .collect();

        let team_count = self
            .header
            .roster
            .iter()
            .map(|r| r.team_id)
            .max()
            .map(|m| m.saturating_add(1))
            .unwrap_or(2)
            .max(2);

        let setup = BugReportInitialSetup {
            kind: "multiplayer".to_string(),
            scenario_name: None,
            player_count: self.header.roster.len() as u8,
            team_count,
            map: self.header.map,
            ..BugReportInitialSetup::default()
        };

        Ok(BugReportBundle::new(
            "multiplayer",
            actual_tick,
            self.header.map_seed,
            self.header.map_width,
            self.header.map_height,
            NO_PLAYER,
            OMNISCIENT_TEAM,
            setup,
            replay_commands,
            initial_state,
            &current_state,
            raw_replay_bytes,
            client_meta,
        ))
    }

    /// Returns the highest tick recorded in the replay.
    pub fn last_tick(&self) -> Option<u32> {
        let kf_max = self.keyframes.last().map(|k| k.tick);
        let d_max = self.deltas.last().map(|d| d.tick);
        match (kf_max, d_max) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        }
    }

    /// Scrubs cleanly to `target_tick` by loading the latest keyframe `<= target_tick`
    /// and replaying intermediate deltas up to `target_tick`.
    pub fn scrub_to_tick(&self, target_tick: u32) -> Result<ClientViewState, ReplayError> {
        let kf = self
            .keyframes
            .iter()
            .rev()
            .find(|k| k.tick <= target_tick)
            .ok_or(ReplayError::NoKeyframeBeforeTick(target_tick))?;

        let mut view = ClientViewState::default();
        view.apply_baseline(kf)?;

        for delta in &self.deltas {
            if delta.tick <= kf.tick {
                continue;
            }
            if delta.tick > target_tick {
                break;
            }
            view.apply_delta(delta)?;
        }
        Ok(view)
    }

    /// Walks all keyframes and deltas from start to finish, asserting zero corruption or tick gaps.
    pub fn verify_integrity(&self) -> Result<ReplaySummary, ReplayError> {
        let first_kf = self.keyframes.first().ok_or(ReplayError::EmptyReplay)?;
        let last_tick = self.last_tick().ok_or(ReplayError::EmptyReplay)?;

        let mut kf_idx = 0usize;
        let mut d_idx = 0usize;
        let mut state = ClientViewState::default();

        while kf_idx < self.keyframes.len() || d_idx < self.deltas.len() {
            let next_kf_tick = self.keyframes.get(kf_idx).map(|k| k.tick);
            let next_d_tick = self.deltas.get(d_idx).map(|d| d.tick);
            let take_kf = match (next_kf_tick, next_d_tick) {
                (Some(kt), Some(dt)) => kt <= dt,
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (None, None) => break,
            };
            if take_kf {
                state.apply_baseline(&self.keyframes[kf_idx])?;
                kf_idx += 1;
            } else {
                state.apply_delta(&self.deltas[d_idx])?;
                d_idx += 1;
            }
        }

        // Also verify scrubbing to the final tick produces the exact same view state!
        let scrubbed_end = self.scrub_to_tick(last_tick)?;
        if scrubbed_end.units != state.units
            || scrubbed_end.buildings != state.buildings
            || scrubbed_end.scrap != state.scrap
        {
            return Err(ReplayError::Proto(ProtoError::BaseTickMismatch {
                expected: state.tick,
                got: scrubbed_end.tick,
            }));
        }

        Ok(ReplaySummary {
            map_seed: self.header.map_seed,
            map_width: self.header.map_width,
            map_height: self.header.map_height,
            keyframe_count: self.keyframes.len(),
            checkpoint_count: self.checkpoints.len(),
            delta_count: self.deltas.len(),
            command_count: self.commands.len(),
            first_tick: first_kf.tick,
            last_tick,
            final_unit_count: state.units.len(),
            final_building_count: state.buildings.len(),
            match_ended: self.match_ended.is_some(),
        })
    }
}

/// PNG file header magic bytes (`\x89PNG\r\n\x1a\n`).
const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Verification and diagnostic summary produced by [`verify_bug_report_bundle`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BugReportVerification {
    pub description: String,
    pub git_commit: Option<String>,
    pub screenshot_png_bytes: Option<Vec<u8>>,
    pub recent_errors: Vec<String>,
    pub mode: String,
    pub tick: u32,
    pub map_seed: u64,
    pub unit_count: usize,
    pub building_count: usize,
    pub scrap_count: usize,
    pub replay_command_count: usize,
    pub replay_sim_command_count: usize,
    pub replayed_from_initial: bool,
    pub server_replay_verified: bool,
    pub selected_entity_diagnostics: Vec<String>,
}

fn extract_u32_array(obj: &serde_json::Value, keys: &[&str]) -> Vec<u32> {
    for &k in keys {
        if let Some(arr) = obj.get(k).and_then(|v| v.as_array()) {
            return arr
                .iter()
                .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
                .collect();
        }
    }
    Vec::new()
}

fn extract_recent_errors(client_meta: &serde_json::Value) -> Vec<String> {
    for key in ["recent_errors", "recentErrors", "errors"] {
        if let Some(arr) = client_meta.get(key).and_then(|v| v.as_array()) {
            return arr
                .iter()
                .map(|v| match v.as_str() {
                    Some(s) => s.to_string(),
                    None => v.to_string(),
                })
                .collect();
        }
    }
    Vec::new()
}

fn collect_selected_entity_diagnostics(
    world: &World,
    client_meta: &serde_json::Value,
) -> Vec<String> {
    let mut lines = Vec::new();
    let Some(sel) = client_meta.get("selection") else {
        return lines;
    };

    let mut sel_units = extract_u32_array(sel, &["unitIds", "unit_ids", "units"]);
    let mut sel_bldgs = extract_u32_array(sel, &["buildingIds", "building_ids", "buildings"]);

    // Also tolerate flat `ids` if a custom tool wrote `{ selection: { ids: [...] } }`
    if sel_units.is_empty() && sel_bldgs.is_empty() {
        for id in extract_u32_array(sel, &["ids"]) {
            if world.units.index_of(id).is_some() {
                sel_units.push(id);
            } else if world.buildings.index_of(id).is_some() {
                sel_bldgs.push(id);
            }
        }
    }

    for uid in sel_units {
        if let Some(ui) = world.units.index_of(uid) {
            let kind = rts_sim::UnitKind::from_u8(world.units.kind[ui])
                .map(|k| format!("{k:?}"))
                .unwrap_or_else(|| format!("Kind({})", world.units.kind[ui]));
            let (x, y, z) = (
                world.units.pos_x[ui],
                world.units.pos_y[ui],
                world.units.pos_z[ui],
            );
            let orders: Vec<String> = world.units.order_queue[ui]
                .iter()
                .map(|o| format!("{o:?}"))
                .collect();
            let orders_str = if orders.is_empty() {
                "[]".to_string()
            } else {
                format!("[{}]", orders.join(", "))
            };
            lines.push(format!(
                "unit #{uid} ({kind}) owner={} team={} pos=({x:.2},{y:.2},{z:.2}) hp={:.0}/{:.0} rockets={} flags=0x{:04x} orders={orders_str}",
                world.units.owner[ui],
                world.units.team[ui],
                world.units.hp[ui],
                world.units.max_hp[ui],
                world.units.rocket_count[ui],
                world.units.flags[ui],
            ));

            // Dump nearby Helipads (especially reloading_heli_id) for selected Helicopters
            // and nearby buildings within 14 tiles for any selected unit.
            let is_heli = world.units.kind[ui] == rts_sim::UnitKind::Helicopter as u8;
            let search_radius = if is_heli { 45.0_f32 } else { 14.0_f32 };
            for bi in 0..world.buildings.len() {
                let bkind_u8 = world.buildings.kind[bi];
                let is_helipad = bkind_u8 == rts_sim::BuildingKind::Helipad as u8;
                let dist = (world.buildings.pos_x[bi] - x).hypot(world.buildings.pos_z[bi] - z);
                if dist <= search_radius && (!is_heli || is_helipad || dist <= 14.0) {
                    let bkind = rts_sim::BuildingKind::from_u8(bkind_u8)
                        .map(|k| format!("{k:?}"))
                        .unwrap_or_else(|| format!("Kind({bkind_u8})"));
                    let rel_id = world.buildings.reloading_heli_id[bi];
                    lines.push(format!(
                        "  nearby bldg #{} ({bkind}) dist={dist:.1} owner={} team={} pos=({:.1},{:.1}) hp={:.0}/{:.0} flags=0x{:04x} reloading_heli_id={rel_id}",
                        world.buildings.ids[bi],
                        world.buildings.owner[bi],
                        world.buildings.team[bi],
                        world.buildings.pos_x[bi],
                        world.buildings.pos_z[bi],
                        world.buildings.hp[bi],
                        world.buildings.max_hp[bi],
                        world.buildings.flags[bi],
                    ));
                }
            }
        } else {
            lines.push(format!("unit #{uid}: NOT FOUND in checkpoint World"));
        }
    }

    for bid in sel_bldgs {
        if let Some(bi) = world.buildings.index_of(bid) {
            let bkind_u8 = world.buildings.kind[bi];
            let bkind = rts_sim::BuildingKind::from_u8(bkind_u8)
                .map(|k| format!("{k:?}"))
                .unwrap_or_else(|| format!("Kind({bkind_u8})"));
            let cap_team = world
                .buildings
                .capture_team
                .get(bi)
                .copied()
                .unwrap_or(rts_sim::NEUTRAL_ID);
            let cap_prog = world
                .buildings
                .capture_progress
                .get(bi)
                .copied()
                .unwrap_or(0.0);
            lines.push(format!(
                "bldg #{bid} ({bkind}) owner={} team={} pos=({:.2},{:.2},{:.2}) hp={:.0}/{:.0} build_prog={:.2} flags=0x{:04x} queue_len={} garrison={} reloading_heli_id={} capture=({cap_team},{cap_prog:.2})",
                world.buildings.owner[bi],
                world.buildings.team[bi],
                world.buildings.pos_x[bi],
                world.buildings.pos_y[bi],
                world.buildings.pos_z[bi],
                world.buildings.hp[bi],
                world.buildings.max_hp[bi],
                world.buildings.build_progress[bi],
                world.buildings.flags[bi],
                world.buildings.queue[bi].items.len(),
                world.buildings.garrison_count[bi],
                world.buildings.reloading_heli_id[bi],
            ));
        } else {
            lines.push(format!("bldg #{bid}: NOT FOUND in checkpoint World"));
        }
    }

    lines
}

/// Validates a canonical `.oabug.json` [`BugReportBundle`]:
/// - Restores `current_state_b64` into `rts_sim::World` and asserts tick parity.
/// - Decodes and validates `screenshot_png_b64` (checking PNG magic bytes if present).
/// - Extracts `recent_errors` and dumps rich `World` diagnostics for selected entities in `client_meta.selection`.
/// - When `initial_state_b64` is present and wire commands were recorded (without raw `SimBridge`
///   commands), replays `replay_commands` forward to `bundle.tick` and verifies tick parity.
/// - When `server_replay_b64` is present, verifies Zstd `.oareplay` integrity.
pub fn verify_bug_report_bundle(bundle: &BugReportBundle) -> Result<BugReportVerification, String> {
    let cur_bytes = bundle.decode_current_state_bytes()?;
    let cur_world = World::from_checkpoint_bytes(&cur_bytes)
        .map_err(|e| format!("failed to restore current_state_b64: {e}"))?;
    if cur_world.tick != bundle.tick {
        return Err(format!(
            "bug report tick mismatch: metadata tick={} vs checkpoint tick={}",
            bundle.tick, cur_world.tick
        ));
    }

    let screenshot_png_bytes = bundle.decode_screenshot_png_bytes()?;
    if let Some(ref png) = screenshot_png_bytes {
        if png.len() < PNG_MAGIC.len() || png[..PNG_MAGIC.len()] != PNG_MAGIC {
            return Err(
                "embedded screenshot_png_b64 does not start with valid PNG magic".to_string(),
            );
        }
    }

    let recent_errors = extract_recent_errors(&bundle.client_meta);
    let selected_entity_diagnostics =
        collect_selected_entity_diagnostics(&cur_world, &bundle.client_meta);

    let mut replayed_from_initial = false;
    if bundle.replay_sim_commands.is_empty() {
        if let Some(init_bytes) = bundle.decode_initial_state_bytes()? {
            let mut replay_world = World::from_checkpoint_bytes(&init_bytes)
                .map_err(|e| format!("failed to restore initial_state_b64: {e}"))?;
            let mut cmd_idx = bundle
                .replay_commands
                .partition_point(|c| c.tick < replay_world.tick);
            while replay_world.tick < bundle.tick {
                let t = replay_world.tick;
                while cmd_idx < bundle.replay_commands.len()
                    && bundle.replay_commands[cmd_idx].tick == t
                {
                    let c = &bundle.replay_commands[cmd_idx];
                    apply_net_command(&mut replay_world, c.player_id, c.flags, &c.command);
                    cmd_idx += 1;
                }
                replay_world.step();
            }
            if replay_world.tick != bundle.tick {
                return Err(format!(
                    "replayed tick {} did not reach bundle tick {}",
                    replay_world.tick, bundle.tick
                ));
            }
            replayed_from_initial = true;
        }
    }

    let mut server_replay_verified = false;
    if let Some(rep_bytes) = bundle.decode_server_replay_bytes()? {
        let reader = ReplayReader::from_zstd_bytes(&rep_bytes)
            .map_err(|e| format!("failed to decode server_replay_b64: {e}"))?;
        reader
            .verify_integrity()
            .map_err(|e| format!("embedded server replay failed integrity check: {e}"))?;
        server_replay_verified = true;
    }

    Ok(BugReportVerification {
        description: bundle.description.clone(),
        git_commit: bundle.git_commit.clone(),
        screenshot_png_bytes,
        recent_errors,
        mode: bundle.mode.clone(),
        tick: bundle.tick,
        map_seed: bundle.map_seed,
        unit_count: cur_world.units.len(),
        building_count: cur_world.buildings.len(),
        scrap_count: cur_world.scrap.len(),
        replay_command_count: bundle.replay_commands.len(),
        replay_sim_command_count: bundle.replay_sim_commands.len(),
        replayed_from_initial,
        server_replay_verified,
        selected_entity_diagnostics,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rts_proto::{quantize_coord, QuantizedUnit, DEFAULT_TICK_HZ};
    use rts_sim::types::{UnitKind, UNIT_FLAG_ALIVE};

    #[test]
    fn zstd_replay_record_verify_and_scrub() {
        let header = ReplayHeader {
            protocol_version: PROTOCOL_VERSION,
            map_seed: 99,
            map_width: 64,
            map_height: 64,
            tick_hz: DEFAULT_TICK_HZ,
            keyframe_interval: 5,
            roster: vec![PlayerRosterEntry {
                player_id: 0,
                team_id: 0,
                is_ai: false,
                name: "Tester".to_string(),
            }],
            map: MapId::AlpineVillage,
            layout: vec![1, 2, 3],
        };
        let mut rec = ReplayRecorder::new(header);

        let mut view = OmniscientTickView {
            tick: 0,
            map_width: 64,
            map_height: 64,
            units: vec![QuantizedUnit {
                entity_id: 1,
                kind: UnitKind::Tank as u8,
                team: 0,
                owner: 0,
                pos_x: quantize_coord(10.0),
                pos_z: quantize_coord(10.0),
                pos_y: 0,
                vel_x: 0,
                vel_z: 0,
                hull_heading: 0,
                turret_heading: 0,
                hp: 550,
                flags: UNIT_FLAG_ALIVE as u16,
                rocket_count: 0,
            }],
            ..Default::default()
        };

        let spoken = Thought {
            is_shift: true,
            tag: "attack".into(),
            why: "power 9.0 vs 4.0".into(),
            text: "Their base looks weak".into(),
        };
        for t in 0..=12u32 {
            view.tick = t;
            view.units[0].pos_x = quantize_coord(10.0 + (t as f32) * 0.5);
            if t == 3 {
                rec.record_bot_thought(t, 0, &spoken);
                rec.record_command(
                    t,
                    0,
                    0,
                    &NetCommand::Move {
                        unit_ids: vec![1],
                        x: 20.0,
                        z: 20.0,
                    },
                );
            }
            rec.record_tick(&view);
        }
        rec.record_match_ended(12, 0, MatchEndReason::Elimination, &[]);

        let zstd_bytes = rec.encode_zstd().expect("encode zstd");
        let reader = ReplayReader::from_zstd_bytes(&zstd_bytes).expect("decode zstd");
        let summary = reader.verify_integrity().expect("verify integrity");
        assert_eq!(summary.keyframe_count, 3); // ticks 0, 5, 10
        assert_eq!(summary.delta_count, 10);
        assert_eq!(summary.command_count, 1);
        assert!(summary.match_ended);

        let mid = reader.scrub_to_tick(7).expect("scrub tick 7");
        assert_eq!(mid.tick, 7);
        assert_eq!(mid.units[&1].pos_x, quantize_coord(13.5));

        let thought = ReplayBotThought {
            tick: 3,
            player_id: 0,
            thought: spoken,
        };
        assert_eq!(reader.bot_thoughts, [thought]);

        // Backwards compatibility: replay without checkpoints verifies cleanly and reports err on extract
        assert_eq!(summary.checkpoint_count, 0);
        assert!(reader.extract_checkpoint_at(7).is_err());

        assert_eq!(
            (reader.header.map, reader.header.layout),
            (MapId::AlpineVillage, vec![1, 2, 3])
        );

        // Corrupt magic rejected cleanly
        let bad = zstd::stream::encode_all(&b"NOPE0000"[..], 1).unwrap();
        assert!(matches!(
            ReplayReader::from_zstd_bytes(&bad),
            Err(ReplayError::InvalidMagic)
        ));
    }

    #[test]
    fn replay_embeds_checkpoints_and_extracts_exact_and_replayed_ticks() {
        use crate::sim_adapter::extract_tick_data;
        use rts_sim::MatchConfig;

        let cfg = MatchConfig::skirmish_1v1(555);
        let mut world = World::new_match(cfg);
        let eng_id = world.units.ids[0];

        let header = ReplayHeader {
            protocol_version: PROTOCOL_VERSION,
            map_seed: 555,
            map_width: world.terrain.width as u16,
            map_height: world.terrain.height as u16,
            tick_hz: DEFAULT_TICK_HZ,
            keyframe_interval: 10,
            roster: vec![
                PlayerRosterEntry {
                    player_id: 0,
                    team_id: 0,
                    is_ai: false,
                    name: "Human".to_string(),
                },
                PlayerRosterEntry {
                    player_id: 1,
                    team_id: 1,
                    is_ai: true,
                    name: "Bot".to_string(),
                },
            ],
            map: MapId::default(),
            layout: Vec::new(),
        };
        let mut rec = ReplayRecorder::new(header);

        // Initial tick 0 keyframe + checkpoint
        let initial = extract_tick_data(&world, &[0, 1]);
        rec.record_tick(&initial.omniscient);
        rec.record_checkpoint(0, &world.to_checkpoint_bytes().expect("cp0"));

        let mut expected_at_14 = None;
        for step_idx in 0..20u32 {
            if step_idx == 4 {
                let cmd = NetCommand::Move {
                    unit_ids: vec![eng_id],
                    x: world.units.pos_x[0] + 8.0,
                    z: world.units.pos_z[0] + 6.0,
                };
                apply_net_command(&mut world, 0, 0, &cmd);
                rec.record_command(world.tick, 0, 0, &cmd);
            }
            world.step();
            let extracted = extract_tick_data(&world, &[0, 1]);
            rec.record_tick(&extracted.omniscient);
            if world.tick.is_multiple_of(10) {
                rec.record_checkpoint(world.tick, &world.to_checkpoint_bytes().expect("cp"));
            }
            if world.tick == 14 {
                expected_at_14 = Some((
                    world.units.pos_x.clone(),
                    world.units.pos_z.clone(),
                    world.players[0].credits,
                ));
            }
        }

        let zstd_bytes = rec.encode_zstd().expect("encode replay");
        let reader = ReplayReader::from_zstd_bytes(&zstd_bytes).expect("decode replay");
        let summary = reader.verify_integrity().expect("verify integrity");
        assert_eq!(summary.checkpoint_count, 3); // ticks 0, 10, 20
        assert_eq!(reader.checkpoint_ticks(), vec![0, 10, 20]);

        // 1. Exact checkpoint tick extraction (tick 10)
        let (t10, cp10) = reader.extract_checkpoint_at(10).expect("extract tick 10");
        assert_eq!(t10, 10);
        let mut w10 = World::from_checkpoint_bytes(&cp10).expect("restore tick 10");
        assert_eq!(w10.tick, 10);
        w10.step();
        assert_eq!(w10.tick, 11);

        // 2. Intermediate tick extraction (tick 14 = replayed forward from tick 10)
        let (t14, cp14) = reader.extract_checkpoint_at(14).expect("extract tick 14");
        assert_eq!(t14, 14);
        let mut w14 = World::from_checkpoint_bytes(&cp14).expect("restore tick 14");
        assert_eq!(w14.tick, 14);
        let (exp_x, exp_z, exp_credits) = expected_at_14.expect("captured tick 14");
        assert_eq!(w14.units.pos_x, exp_x);
        assert_eq!(w14.units.pos_z, exp_z);
        assert!((w14.players[0].credits - exp_credits).abs() < 1e-3);

        // Stepping restored world forward cleanly
        for _ in 0..10 {
            w14.step();
        }
        assert_eq!(w14.tick, 24);

        // 3. Export canonical .oabug.json BugReportBundle at tick 14 and verify round-trip + replay
        let bundle = reader
            .export_bug_report_at(
                14,
                Some(&zstd_bytes),
                serde_json::json!({ "note": "unit test bug report" }),
            )
            .expect("export bug report");
        let json = bundle.to_json_pretty().expect("serialize bug report");
        let reparsed = BugReportBundle::from_json(&json).expect("reparse bug report");
        let verified = verify_bug_report_bundle(&reparsed).expect("verify bug report");
        assert_eq!(verified.tick, 14);
        assert_eq!(verified.map_seed, 555);
        assert!(verified.replayed_from_initial);
        assert!(verified.server_replay_verified);
        assert_eq!(verified.replay_command_count, 1);
    }

    #[test]
    fn verify_bug_report_extracts_description_screenshot_errors_and_selection_diagnostics() {
        use rts_proto::encode_base64;
        use rts_sim::{BuildingKind, MatchConfig, UnitKind};

        let mut world = World::new_match(MatchConfig::skirmish_1v1(77));
        let hx = world.units.pos_x[0];
        let hz = world.units.pos_z[0];
        let pad_id = world.spawn_match_building(BuildingKind::Helipad, 0, 0, hx + 6.0, hz, 1.0);
        let heli_id = world.spawn_match_unit(UnitKind::Helicopter, 0, 0, hx + 6.0, hz, 0.0);
        let heli_idx = world.units.index_of(heli_id).unwrap();
        world.units.rocket_count[heli_idx] = 0;
        world.apply_player_command(rts_sim::PlayerCommand::HelipadReload {
            player_id: 0,
            heli_ids: vec![heli_id],
            helipad_id: pad_id,
            shift_queue: false,
        });
        world.step();

        let cp = world.to_checkpoint_bytes().expect("cp");
        let png_bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4];

        let bundle = BugReportBundle::new(
            "skirmish",
            world.tick,
            77,
            world.terrain.width as u16,
            world.terrain.height as u16,
            0,
            0,
            BugReportInitialSetup::default(),
            vec![],
            None,
            &cp,
            None,
            serde_json::json!({
                "recent_errors": ["WebGL warning: test"],
                "selection": {
                    "unitIds": [heli_id],
                    "buildingIds": [pad_id]
                }
            }),
        )
        .with_details(
            "Helicopter did not reload at helipad",
            Some(encode_base64(&png_bytes)),
            Some("abc1234".to_string()),
        );

        let v = verify_bug_report_bundle(&bundle).expect("verify bundle");
        assert_eq!(v.description, "Helicopter did not reload at helipad");
        assert_eq!(v.git_commit.as_deref(), Some("abc1234"));
        assert_eq!(v.screenshot_png_bytes.as_deref(), Some(&png_bytes[..]));
        assert_eq!(v.recent_errors, vec!["WebGL warning: test".to_string()]);
        let joined = v.selected_entity_diagnostics.join("\n");
        assert!(
            joined.contains(&format!("unit #{heli_id} (Helicopter)")),
            "expected unit diagnostic in:\n{joined}"
        );
        assert!(
            joined.contains(&format!("reloading_heli_id={heli_id}")),
            "expected helipad reloading_heli_id diagnostic in:\n{joined}"
        );
        assert!(
            joined.contains(&format!("bldg #{pad_id} (Helipad)")),
            "expected selected building diagnostic in:\n{joined}"
        );

        // Invalid non-PNG screenshot magic must fail cleanly
        let mut bad_bundle = bundle;
        bad_bundle.screenshot_png_b64 = Some("Tk9UX0FfUE5H".to_string());
        assert!(verify_bug_report_bundle(&bad_bundle).is_err());
    }
}
