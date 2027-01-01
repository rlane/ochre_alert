//! A match in progress: the world, its bots, the clients that take part, and the recording.
//! Knows nothing of sockets: it returns what must be sent, and to which connection.

use std::sync::{Arc, RwLock};
use std::time::Instant;

use rts_ai::{BotDifficulty, ManagedBot};
use rts_proto::{
    map_type_to_map_id, CameraViewport, LobbySummary, MatchEndReason, NetCommand, PingKind,
    PlayerMatchStats, PlayerRosterEntry, ServerLobbyMsg, ServerMessage, DEFAULT_TICK_HZ,
    OMNISCIENT_TEAM, PROTOCOL_VERSION,
};
use rts_sim::map_layout::MapLayout;
use rts_sim::types::{MapPingKind, UNIT_FLAG_ALIVE};
use rts_sim::World;

use crate::config::ServerConfig;
use crate::layouts::make_layout;
use crate::lobby::{Lobby, LobbyError, MatchInfo, Occupant};
use crate::replay::{ReplayHeader, ReplayRecorder};
use crate::replay_store::ReplayFile;
use crate::session::{ClientSession, TeamFow, Viewer};
use crate::sim_adapter::{
    apply_net_command, check_match_end, create_match_world, extract_tick_data,
    extract_tick_data_into, MatchSlotSpec,
};

/// The world of one match. `None` until the match starts.
pub(crate) type SharedWorld = Arc<RwLock<Option<World>>>;

struct QueuedCommand {
    player_id: u8,
    flags: u8,
    command: NetCommand,
}

pub(crate) struct MatchEnd {
    pub tick: u32,
    pub winning_team: u8,
    pub reason: MatchEndReason,
    pub message: ServerMessage,
}

/// What one tick produced.
pub(crate) struct TickOutput {
    /// Encoded snapshots, with the index of the session each is for.
    pub snapshots: Vec<(usize, Vec<u8>)>,
    /// Map pings by bots, with the team that may see them.
    pub bot_pings: Vec<(u8, ServerMessage)>,
    /// For everybody in the match.
    pub bot_thoughts: Vec<ServerMessage>,
    pub end: Option<MatchEnd>,
}

pub(crate) struct RunningMatch {
    pub info: MatchInfo,
    /// `MapLayout::encode`d layout.
    layout: Vec<u8>,
    /// `MapLayout::tile_hash` of the terrain, with which clients check theirs.
    tile_hash: u64,
    /// All players, including bots. A player's ID is its index.
    pub roster: Vec<PlayerRosterEntry>,
    /// Human players in player ID order, then spectators.
    pub sessions: Vec<ClientSession>,
    /// When the last connected human left. A match abandoned for too long is removed.
    pub empty_since: Option<Instant>,
    pub started_at: Instant,
    pub ticks_stepped: u32,
    pub tick_time_total_ms: f64,
    pub tick_time_max_ms: f64,
    pub reconnects: u32,
    replay: Option<ReplayRecorder>,
    /// Where the replay goes. `None` keeps it in memory.
    replay_file: Option<ReplayFile>,
    replay_checkpoint_interval: u32,
    tick_limit: Option<u32>,
    world: SharedWorld,
    bots: Vec<ManagedBot>,
    commands: Vec<QueuedCommand>,
    fow: TeamFow,
}

impl RunningMatch {
    /// Starts the match that `lobby` agreed on. `new_token` makes random numbers, for
    /// reconnect tokens and for the plans of the bots.
    pub fn start(
        lobby: &Lobby,
        world: SharedWorld,
        config: &ServerConfig,
        mut new_token: impl FnMut() -> u64,
    ) -> Result<Self, LobbyError> {
        let info = lobby.info.clone();
        let difficulty = BotDifficulty::from_u8(info.settings.ai_difficulty);
        let mut roster = Vec::new();
        let mut sessions = Vec::new();
        let mut bots = Vec::new();
        for (player_id, slot) in (0..).zip(lobby.starting_slots()?) {
            let team_id = slot.team_id;
            let (is_ai, name) = match slot.occupant {
                Occupant::Human { client_id } => {
                    let viewer = Viewer::Player { player_id, team_id };
                    sessions.push(ClientSession::new(client_id, new_token(), viewer));
                    (false, lobby.name_of(client_id))
                }
                Occupant::Bot { profile } => {
                    let mut bot = profile.instantiate(player_id, team_id, difficulty);
                    bot.draw_plan(new_token());
                    bots.push(bot);
                    (true, profile.player_name(player_id))
                }
                Occupant::Unoccupied => unreachable!("a starting slot is occupied"),
            };
            roster.push(PlayerRosterEntry {
                player_id,
                team_id,
                is_ai,
                name,
            });
        }
        for &client_id in lobby.spectators() {
            let viewer = Viewer::Spectator {
                view_team: OMNISCIENT_TEAM,
            };
            sessions.push(ClientSession::new(client_id, new_token(), viewer));
        }

        let slots: Vec<MatchSlotSpec> = roster
            .iter()
            .map(|p| MatchSlotSpec {
                player_id: p.player_id,
                team_id: p.team_id,
                is_ai: p.is_ai,
                name: p.name.clone(),
            })
            .collect();
        let key = info.layout_key();
        let finished = lobby.layout.get(key);
        let layout = finished.unwrap_or_else(|| Arc::new(make_layout(key)));
        let encoded_layout = layout.encode();
        let new_world = create_match_world(&info.settings, &slots, layout);

        let keyframe_interval = config.replay_keyframe_interval.max(1);
        let mut running = Self {
            info,
            layout: encoded_layout,
            tile_hash: MapLayout::tile_hash(&new_world.terrain.cells),
            roster,
            sessions,
            empty_since: None,
            started_at: Instant::now(),
            ticks_stepped: 0,
            tick_time_total_ms: 0.0,
            tick_time_max_ms: 0.0,
            reconnects: 0,
            replay: None,
            replay_file: None,
            replay_checkpoint_interval: config
                .replay_checkpoint_interval
                .unwrap_or(keyframe_interval),
            tick_limit: config.tick_limit,
            world,
            bots,
            commands: Vec::new(),
            fow: TeamFow::default(),
        };
        if config.record_replay || config.replay_storage.is_some() {
            let mut replay = ReplayRecorder::new(ReplayHeader {
                protocol_version: PROTOCOL_VERSION,
                map_seed: running.info.settings.map_seed,
                map_width: new_world.terrain.width as u16,
                map_height: new_world.terrain.height as u16,
                tick_hz: DEFAULT_TICK_HZ,
                keyframe_interval,
                roster: running.roster.clone(),
                map: map_type_to_map_id(&running.info.map_type),
                layout: running.layout.clone(),
            });
            replay.record_tick(&extract_tick_data(&new_world, &[]).omniscient);
            running.replay = Some(replay);
            running.record_checkpoint(&new_world);
        }
        *running.world.write().expect("world rwlock") = Some(new_world);
        Ok(running)
    }

    /// Saves the replay to `file` from now on, including what is recorded already.
    pub fn save_replay(&mut self, file: ReplayFile) {
        self.replay_file = Some(file);
        self.write_replay();
    }

    fn write_replay(&mut self) {
        if let (Some(replay), Some(file)) = (&mut self.replay, &self.replay_file) {
            if !file.write(replay.take_raw()) {
                self.replay = None;
                self.replay_file = None;
            }
        }
    }

    /// The replay so far, unless it is saved to a file.
    pub fn replay_in_memory(&self) -> Option<&ReplayRecorder> {
        self.replay.as_ref().filter(|_| self.replay_file.is_none())
    }

    pub fn into_replay_in_memory(self) -> Option<ReplayRecorder> {
        self.replay.filter(|_| self.replay_file.is_none())
    }

    /// `(player_id, team_id, profile_id)` of every bot.
    pub fn bot_profiles(&self) -> Vec<(u8, u8, String)> {
        self.bots
            .iter()
            .map(|b| (b.player_id, b.team_id, b.profile.id().to_string()))
            .collect()
    }

    pub fn current_tick(&self) -> u32 {
        let world = self.world.read().expect("world rwlock");
        world.as_ref().map_or(0, |w| w.tick)
    }

    pub fn record_tick_timing(&mut self, elapsed_ms: f64) {
        self.ticks_stepped = self.ticks_stepped.saturating_add(1);
        self.tick_time_total_ms += elapsed_ms;
        if elapsed_ms > self.tick_time_max_ms {
            self.tick_time_max_ms = elapsed_ms;
        }
    }

    pub fn avg_tick_ms(&self) -> f64 {
        if self.ticks_stepped == 0 {
            0.0
        } else {
            self.tick_time_total_ms / f64::from(self.ticks_stepped)
        }
    }

    pub fn human_player_count(&self) -> usize {
        self.roster.iter().filter(|p| !p.is_ai).count()
    }

    pub fn bot_count(&self) -> usize {
        self.bots.len()
    }

    pub fn spectator_count(&self) -> usize {
        self.sessions
            .iter()
            .filter(|s| s.viewer.is_spectator())
            .count()
    }

    pub fn connected_human_players(&self) -> usize {
        self.sessions
            .iter()
            .filter(|s| s.conn_id.is_some() && !s.viewer.is_spectator())
            .count()
    }

    pub fn connected_spectators(&self) -> usize {
        self.sessions
            .iter()
            .filter(|s| s.conn_id.is_some() && s.viewer.is_spectator())
            .count()
    }

    pub fn alive_unit_count(&self) -> usize {
        let world = self.world.read().expect("world rwlock");
        let Some(world) = world.as_ref() else {
            return 0;
        };
        world
            .units
            .flags
            .iter()
            .filter(|&&flags| (flags & UNIT_FLAG_ALIVE) != 0)
            .count()
    }

    pub fn winner_kind(&self, winning_team: Option<u8>) -> &'static str {
        let Some(team) = winning_team else {
            return "none";
        };
        let mut has_human = false;
        let mut has_bot = false;
        for entry in self.roster.iter().filter(|p| p.team_id == team) {
            if entry.is_ai {
                has_bot = true;
            } else {
                has_human = true;
            }
        }
        match (has_human, has_bot) {
            (true, true) => "mixed",
            (true, false) => "human",
            (false, true) => "bot",
            (false, false) => "none",
        }
    }

    /// Connections of all players and spectators who are here now.
    pub fn connections(&self) -> impl Iterator<Item = u64> + '_ {
        self.sessions.iter().filter_map(|s| s.conn_id)
    }

    pub fn session_mut(&mut self, conn_id: u64) -> Option<&mut ClientSession> {
        self.sessions
            .iter_mut()
            .find(|s| s.conn_id == Some(conn_id))
    }

    pub fn viewer(&self, conn_id: u64) -> Option<Viewer> {
        let session = self.sessions.iter().find(|s| s.conn_id == Some(conn_id))?;
        Some(session.viewer)
    }

    pub fn set_camera(&mut self, conn_id: u64, camera: CameraViewport) {
        if let Some(session) = self.session_mut(conn_id) {
            session.encoder.camera = camera;
        }
    }

    pub fn queue_command(&mut self, player_id: u8, flags: u8, command: NetCommand) {
        self.commands.push(QueuedCommand {
            player_id,
            flags,
            command,
        });
    }

    /// Lets allied bots see a ping by a human.
    pub fn push_map_ping(&self, player_id: u8, kind: PingKind, x: u16, z: u16) {
        let Some(kind) = MapPingKind::from_u8(kind as u8) else {
            return;
        };
        if let Some(world) = self.world.write().expect("world rwlock").as_mut() {
            let (x, z) = (
                rts_proto::dequantize_coord(x),
                rts_proto::dequantize_coord(z),
            );
            world.push_map_ping(player_id, kind, x, z);
        }
    }

    /// No bot takes over: the player's units hold and defend themselves until the player returns.
    pub fn disconnect(&mut self, conn_id: u64) {
        if let Some(session) = self.session_mut(conn_id) {
            session.conn_id = None;
        }
        if self.connections().next().is_none() {
            self.empty_since.get_or_insert_with(Instant::now);
        }
    }

    /// Index of the session that `token` belongs to.
    pub fn session_by_token(&self, token: u64) -> Option<usize> {
        self.sessions
            .iter()
            .position(|s| s.reconnect_token == token)
    }

    /// Returns a read-only handle to this match's authoritative world if `reconnect_token`
    /// belongs to a session in this match.
    pub fn snapshot_source(
        &self,
        reconnect_token: u64,
    ) -> Option<crate::handle::MatchSnapshotSource> {
        self.session_by_token(reconnect_token)?;
        Some(crate::handle::MatchSnapshotSource {
            world: Arc::clone(&self.world),
            settings: self.info.settings.clone(),
            map: map_type_to_map_id(&self.info.map_type),
            bot_profiles: self
                .bot_profiles()
                .into_iter()
                .map(|(_, _, profile)| profile)
                .collect(),
            player_count: self.roster.len() as u8,
        })
    }

    /// Hands session `index` to `conn_id` and returns the connection it replaces.
    pub fn reconnect(&mut self, index: usize, conn_id: u64) -> Option<u64> {
        self.empty_since = None;
        self.reconnects = self.reconnects.saturating_add(1);
        self.sessions[index].reconnect(conn_id)
    }

    pub fn summary(&self) -> LobbySummary {
        let count = |connected: bool| {
            let sessions = self.sessions.iter();
            sessions
                .filter(|s| s.conn_id.is_some() == connected)
                .count() as u8
        };
        let mut summary = self.info.summary();
        if let Some(player) = self.roster.iter().find(|p| !p.is_ai) {
            summary.host_name = player.name.clone();
        }
        summary.human_count = count(true);
        summary.disconnected_humans = count(false);
        summary.in_progress = true;
        summary
    }

    /// Everything a client needs to begin or resume watching the match, in sending order.
    pub fn welcome(&mut self, sessions: &[usize]) -> Vec<(usize, ServerMessage)> {
        let mut messages = Vec::with_capacity(sessions.len() * 3);
        for (index, baseline) in self.baselines(sessions) {
            let [session, start] = self.introduction(&self.sessions[index]);
            messages.extend([(index, session), (index, start), (index, baseline)]);
        }
        messages
    }

    fn introduction(&self, session: &ClientSession) -> [ServerMessage; 2] {
        let viewer = session.viewer;
        let MatchInfo {
            match_id,
            match_name,
            map_type,
            settings,
        } = &self.info;
        [
            ServerMessage::lobby_json(&ServerLobbyMsg::MatchSession {
                match_id: *match_id,
                match_name: match_name.clone(),
                player_id: viewer.player_id(),
                team_id: viewer.team(),
                is_spectator: viewer.is_spectator(),
                map_seed: settings.map_seed,
                map_type: map_type.clone(),
                map_size: self.info.map_size(),
                map_width: settings.map_width,
                map_height: settings.map_height,
                reconnect_token: session.reconnect_token.to_string(),
            }),
            ServerMessage::MatchStart {
                map_seed: settings.map_seed,
                map_width: settings.map_width,
                map_height: settings.map_height,
                tick_hz: DEFAULT_TICK_HZ,
                your_player_id: viewer.player_id(),
                your_team_id: viewer.team(),
                is_spectator: viewer.is_spectator(),
                reconnect_token: session.reconnect_token,
                unit_cap: settings.unit_cap(self.roster.len()),
                roster: self.roster.clone(),
                team_count: settings.team_count,
                map: map_type_to_map_id(&self.info.map_type),
                layout: self.layout.clone(),
                tile_hash: self.tile_hash,
            },
        ]
    }

    /// Full snapshots of the current state for the given sessions.
    pub fn baselines(&mut self, sessions: &[usize]) -> Vec<(usize, ServerMessage)> {
        let teams = distinct_teams(sessions.iter().map(|&i| self.sessions[i].viewer));
        let extracted = {
            let world = self.world.read().expect("world rwlock");
            extract_tick_data(world.as_ref().expect("the match has started"), &teams)
        };
        let baseline = |&index: &usize| {
            let session = &mut self.sessions[index];
            let fow = extracted.team_fow.get(&session.viewer.team());
            let fow = fow.map_or(&[][..], Vec::as_slice);
            (index, session.encode_baseline(&extracted.omniscient, fow))
        };
        sessions.iter().map(baseline).collect()
    }

    /// Runs the queued commands, the bots and one simulation tick.
    pub fn step(&mut self) -> TickOutput {
        // Extracting Fog of War is expensive, so do it only for teams that someone watches as.
        let connected = self.sessions.iter().filter(|s| s.conn_id.is_some());
        let teams = distinct_teams(connected.map(|s| s.viewer));

        let world = Arc::clone(&self.world);
        let mut guard = world.write().expect("world rwlock");
        let world = guard.as_mut().expect("the match has started");
        self.run_commands(world);
        let bot_thoughts = self.take_bot_thoughts();
        world.step();
        let bot_pings = self.take_bot_pings(world);
        let tick = self.fow.advance(teams, |teams, grids| {
            extract_tick_data_into(world, teams, grids)
        });
        let end = check_match_end(world, self.tick_limit);
        self.record_checkpoint(world);
        drop(guard);

        if let Some(replay) = &mut self.replay {
            replay.record_tick(&tick);
        }
        let snapshots = self
            .sessions
            .iter_mut()
            .enumerate()
            .filter(|(_, session)| session.conn_id.is_some())
            .map(|(i, session)| (i, session.encode_tick(&tick, &self.fow).encode()))
            .collect();
        let end = end.map(|(team, reason, stats)| self.finish(tick.tick, team, reason, stats));
        self.write_replay();
        TickOutput {
            snapshots,
            bot_pings,
            bot_thoughts,
            end,
        }
    }

    fn run_commands(&mut self, world: &mut World) {
        for queued in self.commands.drain(..) {
            apply_net_command(world, queued.player_id, queued.flags, &queued.command);
            if let Some(replay) = &mut self.replay {
                replay.record_command(world.tick, queued.player_id, queued.flags, &queued.command);
            }
        }
        for bot in &mut self.bots {
            for command in bot.think_player_commands(world) {
                if let Some(replay) = &mut self.replay {
                    for (flags, wire) in NetCommand::from_player_command(&command) {
                        replay.record_command(world.tick, bot.player_id, flags, &wire);
                    }
                }
                world.apply_player_command(command);
            }
        }
    }

    fn take_bot_thoughts(&mut self) -> Vec<ServerMessage> {
        let mut messages = Vec::new();
        for thought in self.bots.iter_mut().filter_map(ManagedBot::take_thought) {
            if let Some(replay) = &mut self.replay {
                replay.record_bot_thought(thought.tick, thought.player_id, &thought.thought);
            }
            messages.push(ServerMessage::BotThought {
                player_id: thought.player_id,
                is_shift: thought.thought.is_shift,
                tick: thought.tick,
                text: thought.thought.text,
            });
        }
        messages
    }

    /// Pings by humans are left out, because those were sent on as soon as they arrived.
    fn take_bot_pings(&self, world: &mut World) -> Vec<(u8, ServerMessage)> {
        let tick = world.tick;
        world
            .fx_map_pings
            .drain(..)
            .filter(|ping| self.roster[ping.player_id as usize].is_ai)
            .filter_map(|ping| {
                let message = ServerMessage::TeamPingBroadcast {
                    sender_player_id: ping.player_id,
                    team_id: ping.team,
                    ping_kind: PingKind::from_u8(ping.kind as u8).ok()?,
                    x: rts_proto::quantize_coord(ping.pos[0]),
                    z: rts_proto::quantize_coord(ping.pos[2]),
                    tick,
                };
                Some((ping.team, message))
            })
            .collect()
    }

    fn record_checkpoint(&mut self, world: &World) {
        let interval = self.replay_checkpoint_interval;
        if let Some(replay) = &mut self.replay {
            if interval > 0 && world.tick.is_multiple_of(interval) {
                if let Ok(bytes) = world.to_checkpoint_bytes() {
                    replay.record_checkpoint(world.tick, &bytes);
                }
            }
        }
    }

    fn finish(
        &mut self,
        tick: u32,
        winning_team: u8,
        reason: MatchEndReason,
        stats: Vec<PlayerMatchStats>,
    ) -> MatchEnd {
        if let Some(replay) = &mut self.replay {
            replay.record_match_ended(tick, winning_team, reason, &stats);
        }
        MatchEnd {
            tick,
            winning_team,
            reason,
            message: ServerMessage::MatchEnded {
                tick,
                winning_team,
                reason,
                stats,
            },
        }
    }
}

/// The teams with a Fog of War of their own that `viewers` see as.
fn distinct_teams(viewers: impl Iterator<Item = Viewer>) -> Vec<u8> {
    let mut teams = Vec::new();
    for viewer in viewers {
        let team = viewer.team();
        if team != OMNISCIENT_TEAM && !teams.contains(&team) {
            teams.push(team);
        }
    }
    teams
}

#[cfg(test)]
mod tests {
    use rts_ai::{BotObservation, BotProfile, CompetitorBot, Thought};
    use rts_sim::PlayerCommand;

    use super::*;
    use crate::config::MatchSettings;
    use crate::replay::ReplayReader;

    /// Thinks aloud at every tick.
    struct Chatterbox;

    impl CompetitorBot for Chatterbox {
        fn id(&self) -> &'static str {
            "chatterbox"
        }
        fn display_name(&self) -> &'static str {
            "Chatterbox"
        }
        fn player_id(&self) -> u8 {
            1
        }
        fn team_id(&self) -> u8 {
            1
        }
        fn think_observation(&mut self, _: &BotObservation<'_>) -> Vec<PlayerCommand> {
            Vec::new()
        }
        fn take_thought(&mut self) -> Option<Thought> {
            Some(Thought {
                is_shift: true,
                tag: "lonely".into(),
                why: "0 enemies seen".into(),
                text: "Where is everybody?".into(),
            })
        }
    }

    #[test]
    fn thoughts_go_to_everybody_and_into_the_replay() {
        let settings = MatchSettings {
            map_seed: 1,
            map_width: 192,
            map_height: 192,
            team_count: 2,
            max_players: 2,
            unit_cap_per_player: 60,
            ai_difficulty: 1,
        };
        let mut lobby = Lobby::unhosted(7, settings, &[], 0);
        lobby.join(1, "a").unwrap();
        lobby.join(2, "b").unwrap();
        let config = ServerConfig::default();
        let mut running =
            RunningMatch::start(&lobby, SharedWorld::default(), &config, || 1).unwrap();
        let bot = ManagedBot::with_bot(BotProfile::default(), Box::new(Chatterbox));
        running.bots.push(bot);

        let texts: Vec<ServerMessage> = (0..3).flat_map(|_| running.step().bot_thoughts).collect();
        let [ServerMessage::BotThought {
            player_id: 1,
            is_shift: true,
            tick,
            text,
        }] = &texts[..]
        else {
            panic!("expected one thought, got {texts:?}");
        };
        let replay = running.replay.unwrap().encode_zstd().unwrap();
        let recorded = ReplayReader::from_zstd_bytes(&replay).unwrap().bot_thoughts;
        assert_eq!(recorded.len(), 1);
        assert_eq!((recorded[0].tick, &recorded[0].thought.text), (*tick, text));
        assert_eq!(recorded[0].thought.why, "0 enemies seen");
    }
}
