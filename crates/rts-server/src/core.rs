//! The server task. It owns every lobby and match, applies what clients send, and steps the
//! running matches at a fixed rate.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rts_proto::{
    map_type_to_map_id, CameraViewport, ClientMessage, ErrorCode, LobbySummary, PingKind,
    ServerLobbyMsg, ServerMessage, DEFAULT_TICK_HZ, OMNISCIENT_TEAM, PROTOCOL_VERSION,
};
use tokio::sync::mpsc;
use tokio::time::MissedTickBehavior;

use crate::config::{MatchSettings, ServerConfig};
use crate::connection::{Connection, InboundEvent};
use crate::handle::{ControlEvent, ServerShutdownReport, Shared};
use crate::layouts::FinishedLayout;
use crate::lobby::Lobby;
use crate::replay::ReplayRecorder;
use crate::replay_store::ReplayStore;
use crate::running_match::RunningMatch;
use crate::session::Viewer;
use crate::skirmish_uploads::{CheckedUpload, UploadQueue};
use crate::stats_log::{
    LobbyCloseReason, MatchFinishLog, MatchFinishReason, StatsTracker, StatusSnapshot,
};

pub(crate) enum Match {
    Lobby(Box<Lobby>),
    Running(Box<RunningMatch>),
}

impl Match {
    fn summary(&self) -> LobbySummary {
        match self {
            Self::Lobby(lobby) => lobby.summary(),
            Self::Running(running) => running.summary(),
        }
    }

    fn connections(&self) -> Vec<u64> {
        match self {
            Self::Lobby(lobby) => lobby.members().collect(),
            Self::Running(running) => running.connections().collect(),
        }
    }
}

/// An unpredictable number, for reconnect tokens and map seeds.
pub(crate) fn random_u64() -> u64 {
    rand::random()
}

pub(crate) struct ServerCore {
    pub(crate) config: ServerConfig,
    pub(crate) shared: Arc<Shared>,
    pub(crate) connections: HashMap<u64, Connection>,
    pub(crate) matches: BTreeMap<u32, Match>,
    pub(crate) layout_tx: mpsc::UnboundedSender<FinishedLayout>,
    layout_rx: mpsc::UnboundedReceiver<FinishedLayout>,
    next_match_id: u32,
    last_finished_replay: Option<ReplayRecorder>,
    pub(crate) replay_store: Option<ReplayStore>,
    pub(crate) uploads: Option<UploadQueue>,
    checked_rx: mpsc::UnboundedReceiver<CheckedUpload>,
    /// No new matches, because a newer version of the server takes over.
    pub(crate) is_draining: bool,
    /// Since when a draining server has been without work.
    drained_since: Option<Instant>,
    pub(crate) stats: StatsTracker,
}

impl ServerCore {
    pub fn new(mut config: ServerConfig, shared: Arc<Shared>) -> Self {
        // Playing matters more than recording, so this does not stop the server.
        let replay_store = config.replay_storage.clone().and_then(|storage| {
            let dir = storage.dir.display().to_string();
            ReplayStore::start(storage)
                .inspect_err(|err| eprintln!("Not saving replays in {dir}: {err}"))
                .ok()
        });
        if replay_store.is_none() {
            config.replay_storage = None;
        }
        let (checked_tx, checked_rx) = mpsc::unbounded_channel();
        let uploads = config.skirmish_uploads.clone().and_then(|uploads| {
            let dir = uploads.storage.dir.display().to_string();
            UploadQueue::new(uploads, checked_tx)
                .inspect_err(|err| eprintln!("Not saving skirmish replays in {dir}: {err}"))
                .ok()
        });
        let (layout_tx, layout_rx) = mpsc::unbounded_channel();
        let stats = StatsTracker::new(config.log_sink.clone());
        Self {
            config,
            shared,
            connections: HashMap::new(),
            matches: BTreeMap::new(),
            layout_tx,
            layout_rx,
            next_match_id: 1,
            last_finished_replay: None,
            replay_store,
            uploads,
            checked_rx,
            is_draining: false,
            drained_since: None,
            stats,
        }
    }

    /// Runs until the [`ServerHandle`](crate::ServerHandle) asks to shut down or is dropped.
    pub async fn run(
        &mut self,
        mut inbound_rx: mpsc::UnboundedReceiver<InboundEvent>,
        mut control_rx: mpsc::UnboundedReceiver<ControlEvent>,
    ) -> ServerShutdownReport {
        self.stats.log_server_started(
            crate::GIT_COMMIT,
            PROTOCOL_VERSION,
            DEFAULT_TICK_HZ,
            self.config.max_matches.max(1),
            rts_sim::PARALLEL_ENABLED,
            self.config.stats_log_interval,
        );

        let tick_interval = self.config.tick_interval.max(Duration::from_millis(1));
        let mut ticker = tokio::time::interval(tick_interval);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);

        let mut status_ticker =
            self.config
                .stats_log_interval
                .filter(|d| !d.is_zero())
                .map(|period| {
                    let mut t =
                        tokio::time::interval_at(tokio::time::Instant::now() + period, period);
                    t.set_missed_tick_behavior(MissedTickBehavior::Delay);
                    t
                });

        loop {
            tokio::select! {
                biased;

                control = control_rx.recv() => match control {
                    Some(ControlEvent::OpenLobby { settings, slot_teams, reply }) => {
                        let _ = reply.send(self.open_lobby(settings, &slot_teams));
                    }
                    Some(ControlEvent::AuthorizeMatchSnapshot { match_id, reconnect_token, reply }) => {
                        let source = match self.matches.get(&match_id) {
                            Some(Match::Running(running)) => running.snapshot_source(reconnect_token),
                            _ => None,
                        };
                        let _ = reply.send(source);
                    }
                    Some(ControlEvent::SnapshotReplay(reply)) => {
                        let _ = reply.send(self.encode_replay());
                    }
                    Some(ControlEvent::SetDraining(draining)) => {
                        self.is_draining = draining;
                        self.drained_since = None;
                    }
                    Some(ControlEvent::Shutdown) | None => break,
                },

                event = inbound_rx.recv() => {
                    let Some(event) = event else { break };
                    self.handle_inbound(event);
                    while let Ok(more) = inbound_rx.try_recv() {
                        self.handle_inbound(more);
                    }
                }

                Some(done) = self.layout_rx.recv() => self.finish_layout(done),

                Some(checked) = self.checked_rx.recv() => self.finish_skirmish_upload(checked),

                _ = async {
                    match status_ticker.as_mut() {
                        Some(t) => t.tick().await,
                        None => std::future::pending().await,
                    }
                } => {
                    self.log_periodic_status();
                }

                _ = ticker.tick() => {
                    while let Ok(more) = inbound_rx.try_recv() {
                        self.handle_inbound(more);
                    }
                    self.step_matches();
                    self.check_drained();
                }
            }
        }

        let report = ServerShutdownReport {
            metrics: self.shared.metrics().clone(),
            replay_bytes: self.encode_replay(),
        };
        let remaining: Vec<(u32, bool)> = self
            .matches
            .iter()
            .map(|(&id, m)| (id, matches!(m, Match::Running(_))))
            .collect();
        for (match_id, is_running) in remaining {
            if is_running {
                self.finish_running_match(match_id, MatchFinishReason::Shutdown, None, None);
            } else {
                self.close_lobby(match_id, LobbyCloseReason::Shutdown);
            }
        }
        self.stats.log_server_stopped(
            report.metrics.reconnects_completed,
            report.metrics.skirmish_replays_saved,
            report.metrics.skirmish_replays_refused,
            report.metrics.bytes_sent_total,
        );
        if let Some(store) = self.replay_store.take() {
            // All ReplayFile handles were dropped while draining remaining matches above.
            let _ = tokio::task::spawn_blocking(|| store.close()).await;
        }
        report
    }

    /// The recording of the first running match that has one, else of the last match to finish.
    fn encode_replay(&self) -> Option<Vec<u8>> {
        let running = self.matches.values().find_map(|m| match m {
            Match::Running(running) => running.replay_in_memory(),
            Match::Lobby(_) => None,
        });
        let replay = running.or(self.last_finished_replay.as_ref())?;
        replay.encode_zstd().ok()
    }

    // --- Messages from clients ---

    pub(crate) fn handle_inbound(&mut self, event: InboundEvent) {
        match event {
            InboundEvent::Connected {
                conn_id,
                out_tx,
                close_tx,
            } => {
                let conn = Connection::new(out_tx, close_tx);
                self.connections.insert(conn_id, conn);
                let info = ServerLobbyMsg::ServerInfo {
                    git_commit: crate::GIT_COMMIT.to_string(),
                    allow_any_version: self.config.allow_any_version,
                };
                self.send_lobby(conn_id, &info);
                self.send_lobby(conn_id, &self.lobby_list());
            }
            InboundEvent::Disconnected { conn_id } => self.handle_disconnect(conn_id),
            InboundEvent::Message { conn_id, msg } => self.handle_message(conn_id, msg),
        }
    }

    fn handle_disconnect(&mut self, conn_id: u64) {
        let Some(match_id) = self.match_of(conn_id) else {
            self.connections.remove(&conn_id);
            return;
        };
        if matches!(self.matches.get(&match_id), Some(Match::Lobby(_))) {
            self.leave_lobby(conn_id, match_id);
            self.connections.remove(&conn_id);
        } else {
            self.connections.remove(&conn_id);
            if let Some(running) = self.running_mut(match_id) {
                running.disconnect(conn_id);
            }
            self.remove_abandoned_matches();
        }
        self.broadcast_lobby_list();
    }

    fn handle_message(&mut self, conn_id: u64, msg: ClientMessage) {
        match msg {
            ClientMessage::LobbyJson { json } => self.handle_lobby_json(conn_id, &json),
            ClientMessage::PlayerCommand { flags, command, .. } => {
                let Some((player_id, _, running)) = self.as_player(conn_id) else {
                    let reason = "only active players may issue gameplay commands";
                    self.send_error(conn_id, ErrorCode::Unauthorized, reason);
                    return;
                };
                running.queue_command(player_id, flags, command);
            }
            ClientMessage::TeamPing { ping_kind, x, z } => {
                self.handle_team_ping(conn_id, ping_kind, x, z);
            }
            ClientMessage::TeamDrawStroke { stroke_id, points } => {
                if let Some((sender_player_id, team_id, running)) = self.as_player(conn_id) {
                    let stroke = ServerMessage::TeamDrawBroadcast {
                        sender_player_id,
                        team_id,
                        stroke_id,
                        tick: running.current_tick(),
                        points,
                    };
                    let match_id = running.info.match_id;
                    self.broadcast_to_team(match_id, team_id, &stroke);
                }
            }
            ClientMessage::CameraInterest {
                min_x,
                min_z,
                max_x,
                max_z,
                zoom_level,
            } => {
                let camera = CameraViewport {
                    min_x,
                    min_z,
                    max_x,
                    max_z,
                    zoom_level,
                };
                if let Some(running) = self.running_match_of(conn_id) {
                    running.set_camera(conn_id, camera);
                }
            }
            ClientMessage::Ping { client_time_ms } => {
                let running = self.running_match_of(conn_id);
                let pong = ServerMessage::Pong {
                    client_time_ms,
                    server_tick: running.map_or(0, |m| m.current_tick()),
                };
                self.send(conn_id, &pong);
            }
            // The transport is reliable, so deltas do not depend on acknowledgements.
            ClientMessage::SnapshotAck { .. } | ClientMessage::Pong { .. } => {}
            ClientMessage::SetSpectatorView { team_id } => {
                self.handle_set_spectator_view(conn_id, team_id);
            }
            ClientMessage::SkirmishReplay { recording } => {
                self.handle_skirmish_upload(conn_id, recording);
            }
        }
    }

    fn handle_team_ping(&mut self, conn_id: u64, ping_kind: PingKind, x: u16, z: u16) {
        let Some((sender_player_id, team_id, running)) = self.as_player(conn_id) else {
            return;
        };
        running.push_map_ping(sender_player_id, ping_kind, x, z);
        let ping = ServerMessage::TeamPingBroadcast {
            sender_player_id,
            team_id,
            ping_kind,
            x,
            z,
            tick: running.current_tick(),
        };
        let match_id = running.info.match_id;
        self.broadcast_to_team(match_id, team_id, &ping);
    }

    fn handle_set_spectator_view(&mut self, conn_id: u64, view_team: u8) {
        let running = self.running_match_of(conn_id);
        let Some(running) = running.filter(|m| m.viewer(conn_id).is_some_and(Viewer::is_spectator))
        else {
            let reason = "only spectators may switch spectator view";
            self.send_error(conn_id, ErrorCode::Unauthorized, reason);
            return;
        };
        if view_team != OMNISCIENT_TEAM && view_team >= running.info.settings.team_count {
            self.send_error(conn_id, ErrorCode::InvalidCommand, "invalid spectator team");
            return;
        }
        let match_id = running.info.match_id;
        let index = running
            .sessions
            .iter()
            .position(|s| s.conn_id == Some(conn_id));
        let index = index.expect("the spectator has a session");
        running.sessions[index].set_view_team(view_team);
        let baseline = running.baselines(&[index]);
        self.send_to_sessions(match_id, baseline);
    }

    // --- Matches ---

    pub(crate) fn match_of(&self, conn_id: u64) -> Option<u32> {
        self.connections.get(&conn_id)?.match_id
    }

    pub(crate) fn running_mut(&mut self, match_id: u32) -> Option<&mut RunningMatch> {
        match self.matches.get_mut(&match_id)? {
            Match::Running(running) => Some(running),
            Match::Lobby(_) => None,
        }
    }

    fn running_match_of(&mut self, conn_id: u64) -> Option<&mut RunningMatch> {
        self.running_mut(self.match_of(conn_id)?)
    }

    /// The player ID, team and running match of a client that plays, as opposed to watches.
    fn as_player(&mut self, conn_id: u64) -> Option<(u8, u8, &mut RunningMatch)> {
        let running = self.running_match_of(conn_id)?;
        match running.viewer(conn_id)? {
            Viewer::Player { player_id, team_id } => Some((player_id, team_id, running)),
            Viewer::Spectator { .. } => None,
        }
    }

    pub(crate) fn running_match_count(&self) -> usize {
        self.matches
            .values()
            .filter(|m| matches!(m, Match::Running(_)))
            .count()
    }

    pub(crate) fn open_lobby_count(&self) -> usize {
        self.matches
            .values()
            .filter(|m| matches!(m, Match::Lobby(_)))
            .count()
    }

    fn log_periodic_status(&mut self) {
        let mut running_matches = 0usize;
        let mut open_lobbies = 0usize;
        let mut humans = 0usize;
        let mut connected_humans = 0usize;
        let mut bots = 0usize;
        let mut spectators = 0usize;
        let mut units = 0usize;
        for m in self.matches.values() {
            match m {
                Match::Lobby(_) => open_lobbies += 1,
                Match::Running(running) => {
                    running_matches += 1;
                    humans += running.human_player_count();
                    connected_humans += running.connected_human_players();
                    bots += running.bot_count();
                    spectators += running.connected_spectators();
                    units += running.alive_unit_count();
                }
            }
        }
        let bytes_sent_total = self.shared.metrics().bytes_sent_total;
        self.stats.maybe_log_status(StatusSnapshot {
            running_matches,
            open_lobbies,
            connections: self.connections.len(),
            humans,
            connected_humans,
            bots,
            spectators,
            units,
            bytes_sent_total,
        });
    }

    /// Adds the lobby that `make` returns for a new match ID, unless the server is full.
    pub(crate) fn add_lobby(&mut self, make: impl FnOnce(u32) -> Lobby) -> Option<u32> {
        if self.remove_abandoned_matches() {
            self.broadcast_lobby_list();
        }
        if self.matches.len() >= self.config.max_matches.max(1) as usize {
            return None;
        }
        let match_id = self.next_match_id;
        self.next_match_id = self.next_match_id.wrapping_add(1).max(1);
        let lobby = make(match_id);
        let map_id = map_type_to_map_id(&lobby.info.map_type).id();
        let map_size = lobby.info.map_size();
        let max_players = lobby.info.settings.max_players;
        let teams = lobby.info.settings.team_count;
        self.matches.insert(match_id, Match::Lobby(Box::new(lobby)));
        let mut worlds = self.shared.worlds.write().expect("worlds rwlock");
        worlds.insert(match_id, Default::default());
        drop(worlds);
        self.shared.metrics().active_matches = self.matches.len();
        self.stats.log_lobby_created(
            match_id,
            map_id,
            &map_size,
            max_players,
            teams,
            self.open_lobby_count(),
            self.running_match_count(),
            self.connections.len(),
        );
        Some(match_id)
    }

    /// Opens a lobby for [`ServerHandle::open_lobby`](crate::ServerHandle::open_lobby).
    fn open_lobby(&mut self, settings: MatchSettings, slot_teams: &[u8]) -> Option<u32> {
        let spectators = self.config.max_spectators;
        let match_id =
            self.add_lobby(|id| Lobby::unhosted(id, settings, slot_teams, spectators))?;
        self.prepare_layout(match_id);
        self.broadcast_lobby_list();
        Some(match_id)
    }

    /// Closes an open lobby. Anyone still in it returns to the list of lobbies.
    pub(crate) fn close_lobby(&mut self, match_id: u32, reason: LobbyCloseReason) {
        let Some(removed) = self.matches.remove(&match_id) else {
            return;
        };
        let Match::Lobby(lobby) = removed else {
            self.matches.insert(match_id, removed);
            return;
        };
        for conn_id in lobby.members() {
            if let Some(conn) = self.connections.get_mut(&conn_id) {
                conn.match_id = None;
            }
        }
        let wait_secs = lobby.created_at.elapsed().as_secs_f64();
        let mut worlds = self.shared.worlds.write().expect("worlds rwlock");
        worlds.remove(&match_id);
        drop(worlds);
        self.shared.metrics().active_matches = self.matches.len();
        self.stats.log_lobby_closed(
            match_id,
            reason,
            wait_secs,
            self.open_lobby_count(),
            self.running_match_count(),
            self.connections.len(),
        );
    }

    /// Removes a running match and logs `event=match_finished`. Anyone still in it returns to the
    /// list of lobbies.
    pub(crate) fn finish_running_match(
        &mut self,
        match_id: u32,
        reason: MatchFinishReason,
        winner_team: Option<u8>,
        final_tick: Option<u32>,
    ) {
        let Some(removed) = self.matches.remove(&match_id) else {
            return;
        };
        let Match::Running(running) = removed else {
            self.matches.insert(match_id, removed);
            return;
        };
        for conn_id in running.connections() {
            if let Some(conn) = self.connections.get_mut(&conn_id) {
                conn.match_id = None;
            }
        }
        let ticks = final_tick.unwrap_or_else(|| running.current_tick());
        let game_secs = ticks as f64 / f64::from(DEFAULT_TICK_HZ);
        let wall_secs = running.started_at.elapsed().as_secs_f64();
        let map_id = map_type_to_map_id(&running.info.map_type).id();
        let map_size = running.info.map_size();
        let teams = running.info.settings.team_count;
        let players = running.roster.len();
        let humans = running.human_player_count();
        let connected_humans = running.connected_human_players();
        let bots = running.bot_count();
        let spectators = running.spectator_count();
        let tick_avg_ms = running.avg_tick_ms();
        let tick_max_ms = running.tick_time_max_ms;
        let reconnects = running.reconnects;
        let winner_kind = running.winner_kind(winner_team);

        let replay = running.into_replay_in_memory();
        self.last_finished_replay = replay.or(self.last_finished_replay.take());
        let mut worlds = self.shared.worlds.write().expect("worlds rwlock");
        worlds.remove(&match_id);
        drop(worlds);
        self.shared.metrics().active_matches = self.matches.len();

        self.stats.log_match_finished(MatchFinishLog {
            match_id,
            reason,
            winner_team,
            winner_kind,
            map_id,
            map_size: &map_size,
            teams,
            players,
            humans,
            connected_humans,
            bots,
            spectators,
            ticks,
            game_secs,
            wall_secs,
            tick_avg_ms,
            tick_max_ms,
            reconnects,
            running_matches: self.running_match_count(),
            open_lobbies: self.open_lobby_count(),
            connections: self.connections.len(),
        });
    }

    /// Removes matches that every human left longer than the grace period ago.
    fn remove_abandoned_matches(&mut self) -> bool {
        let grace = self.config.empty_match_grace;
        let is_abandoned = |m: &Match| match m {
            Match::Running(running) => running
                .empty_since
                .is_some_and(|since| since.elapsed() >= grace),
            Match::Lobby(_) => false,
        };
        let abandoned: Vec<u32> = self
            .matches
            .iter()
            .filter(|(_, m)| is_abandoned(m))
            .map(|(&id, _)| id)
            .collect();
        for &match_id in &abandoned {
            self.finish_running_match(match_id, MatchFinishReason::Abandoned, None, None);
        }
        !abandoned.is_empty()
    }

    fn check_drained(&mut self) {
        let is_checking = self.uploads.as_ref().is_some_and(|u| !u.is_idle());
        if !self.is_draining || !self.matches.is_empty() || is_checking {
            self.drained_since = None;
            return;
        }
        let since = *self.drained_since.get_or_insert_with(Instant::now);
        if since.elapsed() >= self.config.drain_linger {
            self.shared.drained.notify_one();
        }
    }

    fn step_matches(&mut self) {
        let mut list_changed = self.remove_abandoned_matches();
        let running: Vec<u32> = self
            .matches
            .iter()
            .filter(|(_, m)| matches!(m, Match::Running(_)))
            .map(|(&id, _)| id)
            .collect();
        for match_id in running {
            if let Some((reason, winner_team, tick)) = self.step_match(match_id) {
                self.finish_running_match(match_id, reason, winner_team, Some(tick));
                list_changed = true;
            }
        }
        if list_changed {
            self.broadcast_lobby_list();
        }
    }

    /// Runs one tick and sends its results. Returns match-end metadata when the match finishes.
    fn step_match(&mut self, match_id: u32) -> Option<(MatchFinishReason, Option<u8>, u32)> {
        let started = Instant::now();
        let Some(Match::Running(running)) = self.matches.get_mut(&match_id) else {
            return None;
        };
        let output = running.step();
        let mut bytes_sent = 0;
        for (index, frame) in output.snapshots {
            let session = &mut running.sessions[index];
            let size = frame.len() as u64;
            let conn = session.conn_id.and_then(|id| self.connections.get(&id));
            if conn.is_some_and(|conn| conn.send(frame)) {
                bytes_sent += size;
            } else {
                session.needs_baseline = true;
            }
        }
        for (team, ping) in &output.bot_pings {
            self.broadcast_to_team(match_id, *team, ping);
        }
        for thought in &output.bot_thoughts {
            for conn_id in self.matches[&match_id].connections() {
                self.send(conn_id, thought);
            }
        }

        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        if let Some(running) = self.running_mut(match_id) {
            running.record_tick_timing(elapsed_ms);
        }
        self.stats.record_tick(elapsed_ms);

        let mut metrics = self.shared.metrics();
        metrics.ticks_executed = metrics.ticks_executed.saturating_add(1);
        metrics.record_tick_duration(elapsed_ms);
        metrics.bytes_sent_total += bytes_sent;
        let end = output.end?;
        let winner_team = Some(end.winning_team).filter(|&team| team != 255);
        metrics.match_ended = true;
        metrics.winner_team = winner_team;
        drop(metrics);

        for conn_id in self.matches[&match_id].connections() {
            if let Some(conn) = self.connections.get(&conn_id) {
                conn.send_reliable(&end.message);
            }
        }
        let reason = MatchFinishReason::from_end(end.reason, end.winning_team);
        Some((reason, winner_team, end.tick))
    }

    // --- Messages to clients ---

    /// Returns `false` if the client is gone or too far behind to take the message.
    fn send(&self, conn_id: u64, msg: &ServerMessage) -> bool {
        let Some(conn) = self.connections.get(&conn_id) else {
            return false;
        };
        let frame = msg.encode();
        let size = frame.len() as u64;
        let sent = conn.send(frame);
        if sent {
            self.shared.metrics().bytes_sent_total += size;
        }
        sent
    }

    pub(crate) fn send_lobby(&self, conn_id: u64, msg: &ServerLobbyMsg) {
        self.send(conn_id, &ServerMessage::lobby_json(msg));
    }

    fn send_error(&self, conn_id: u64, code: ErrorCode, message: &str) {
        let message = message.to_string();
        self.send(conn_id, &ServerMessage::Error { code, message });
    }

    /// Sends messages to sessions of a running match, by session index. A client that misses a
    /// baseline gets another one with the next tick.
    pub(crate) fn send_to_sessions(
        &mut self,
        match_id: u32,
        messages: Vec<(usize, ServerMessage)>,
    ) {
        for (index, msg) in messages {
            let Some(running) = self.running_mut(match_id) else {
                return;
            };
            let Some(conn_id) = running.sessions[index].conn_id else {
                continue;
            };
            let is_baseline = matches!(msg, ServerMessage::FullBaselineSnapshot(_));
            if !self.send(conn_id, &msg) && is_baseline {
                if let Some(running) = self.running_mut(match_id) {
                    running.sessions[index].needs_baseline = true;
                }
            }
        }
    }

    fn broadcast_to_team(&self, match_id: u32, team: u8, msg: &ServerMessage) {
        let Some(Match::Running(running)) = self.matches.get(&match_id) else {
            return;
        };
        for session in &running.sessions {
            if let Some(conn_id) = session.conn_id.filter(|_| session.viewer.hears_team(team)) {
                self.send(conn_id, msg);
            }
        }
    }

    fn lobby_list(&self) -> ServerLobbyMsg {
        ServerLobbyMsg::LobbyList {
            max_matches: self.config.max_matches.max(1),
            active_matches: self.matches.len() as u32,
            lobbies: self.matches.values().map(Match::summary).collect(),
        }
    }

    pub(crate) fn send_lobby_list(&self, conn_id: u64) {
        self.send_lobby(conn_id, &self.lobby_list());
    }

    /// Tells everyone who is not in a lobby or match which ones there are.
    pub(crate) fn broadcast_lobby_list(&self) {
        let list = ServerMessage::lobby_json(&self.lobby_list());
        for (&conn_id, conn) in &self.connections {
            if conn.match_id.is_none() {
                self.send(conn_id, &list);
            }
        }
    }
}
