//! Authoritative multi-core WebSocket game server (`tokio` + `tokio-tungstenite` + `rts-sim`).
//!
//! Designed both as a standalone binary and as an embeddable library (`GameServer::spawn`)
//! supporting ephemeral ports (`127.0.0.1:0`), up to 32 players + spectators, AI backfill,
//! strict per-team FoW delta streaming, mid-match reconnection, and Zstd replay recording.

use std::collections::{BTreeMap, HashMap};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use rts_ai::{BotDifficulty, BotProfile, ManagedBot};
use rts_proto::{
    CameraViewport, ClientDeltaEncoder, ClientMessage, ClientRole, ErrorCode, LobbyConfigData,
    LobbySlotInfo, NetCommand, PlayerRosterEntry, ServerMessage, AUTO_TEAM, DEFAULT_TICK_HZ,
    MAX_PLAYERS, NO_PLAYER, OMNISCIENT_TEAM, PROTOCOL_VERSION,
};
use rts_sim::World;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot};
use tokio::time::MissedTickBehavior;
use tokio_tungstenite::tungstenite::Message;

use crate::replay::{ReplayHeader, ReplayRecorder};
use crate::sim_adapter::{
    apply_net_command, check_match_end, create_match_world, extract_tick_data, MatchSlotSpec,
};

/// Bounded outbound channel capacity per WebSocket connection.
const OUTBOUND_QUEUE_CAPACITY: usize = 256;

/// Configuration for spinning up an authoritative [`GameServer`].
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// TCP bind address (`127.0.0.1:0` binds an ephemeral OS port for tests/soak).
    pub bind_addr: SocketAddr,
    /// Fixed simulation tick interval (default: 50 ms = 20 Hz; tunable for fast soak tests).
    pub tick_interval: Duration,
    /// Default lobby settings before host overrides via `LobbyConfig`.
    pub default_lobby: LobbyConfigData,
    /// Maximum concurrent spectator connections.
    pub max_spectators: u8,
    /// If true, automatically starts the match once `default_lobby.max_players` humans join.
    pub auto_start_when_full: bool,
    /// Enable Zstd omniscient replay recording.
    pub record_replay: bool,
    /// Keyframe cadence in ticks for Zstd replay recording (default: 100 ticks = 5 s at 20 Hz).
    pub replay_keyframe_interval: u32,
    /// Optional cadence in ticks for embedding forkable `WorldCheckpoint` (`.oastate`) frames
    /// inside `.oareplay` recordings (`None` = match `replay_keyframe_interval`, `Some(0)` = disabled).
    pub replay_checkpoint_interval: Option<u32>,
    /// Optional path to write the Zstd `.oareplay` file when match ends or server shuts down.
    pub replay_output_path: Option<PathBuf>,
    /// Optional hard tick limit after which the match ends cleanly (`MatchEndReason::TickLimit`).
    pub tick_limit: Option<u32>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: "127.0.0.1:9001".parse().expect("valid default bind addr"),
            tick_interval: Duration::from_millis(50),
            default_lobby: LobbyConfigData::default(),
            max_spectators: 16,
            auto_start_when_full: false,
            record_replay: true,
            replay_keyframe_interval: 100,
            replay_checkpoint_interval: None,
            replay_output_path: None,
            tick_limit: None,
        }
    }
}

/// Live server performance, bandwidth, and session telemetry.
#[derive(Debug, Clone, Default)]
pub struct ServerMetrics {
    pub ticks_executed: u32,
    pub tick_durations_ms: Vec<f64>,
    pub bytes_sent_total: u64,
    pub bytes_sent_per_player: BTreeMap<u8, u64>,
    pub bytes_sent_spectators: u64,
    pub active_players: usize,
    pub active_spectators: usize,
    pub reconnects_completed: u64,
    pub commands_received: u64,
    pub commands_executed: u64,
    pub match_started: bool,
    pub match_ended: bool,
    pub winner_team: Option<u8>,
    /// Active AI backfill bots instantiated for the match: `(player_id, team_id, profile_id)`.
    pub active_bot_profiles: Vec<(u8, u8, String)>,
}

impl ServerMetrics {
    pub fn percentile_tick_ms(&self, pct: f64) -> f64 {
        if self.tick_durations_ms.is_empty() {
            return 0.0;
        }
        let mut sorted = self.tick_durations_ms.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let idx = (((sorted.len() - 1) as f64) * pct.clamp(0.0, 1.0)).round() as usize;
        sorted[idx]
    }

    pub fn p50_tick_ms(&self) -> f64 {
        self.percentile_tick_ms(0.50)
    }

    pub fn p95_tick_ms(&self) -> f64 {
        self.percentile_tick_ms(0.95)
    }

    pub fn p99_tick_ms(&self) -> f64 {
        self.percentile_tick_ms(0.99)
    }

    pub fn max_tick_ms(&self) -> f64 {
        self.tick_durations_ms
            .iter()
            .copied()
            .fold(0.0_f64, f64::max)
    }
}

/// Final report returned by [`ServerHandle::shutdown`].
#[derive(Debug, Clone)]
pub struct ServerShutdownReport {
    pub metrics: ServerMetrics,
    pub replay_bytes: Option<Vec<u8>>,
}

/// Live handle to a running authoritative [`GameServer`].
pub struct ServerHandle {
    addr: SocketAddr,
    world: Arc<RwLock<Option<World>>>,
    metrics: Arc<Mutex<ServerMetrics>>,
    replay_snapshot: Arc<Mutex<Option<Vec<u8>>>>,
    control_tx: mpsc::UnboundedSender<ControlEvent>,
    join_handle: tokio::task::JoinHandle<ServerShutdownReport>,
}

impl ServerHandle {
    /// Bound socket address (especially useful when bound to `127.0.0.1:0`).
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// WebSocket URL (`ws://<addr>`).
    pub fn ws_url(&self) -> String {
        format!("ws://{}", self.addr)
    }

    /// Runs a read-only closure against the authoritative [`World`] (for soak anti-leakage
    /// and post-reconnect parity verification). Returns `None` if match has not started yet.
    pub fn with_world<R>(&self, f: impl FnOnce(&World) -> R) -> Option<R> {
        let guard = self.world.read().expect("world rwlock poisoned");
        guard.as_ref().map(f)
    }

    /// Returns a snapshot of current server metrics.
    pub fn metrics(&self) -> ServerMetrics {
        self.metrics.lock().expect("metrics mutex poisoned").clone()
    }

    /// Requests the current Zstd-compressed replay bytes (flushed on demand).
    pub async fn request_replay_bytes(&self) -> Option<Vec<u8>> {
        let (tx, rx) = oneshot::channel();
        if self
            .control_tx
            .send(ControlEvent::SnapshotReplay(tx))
            .is_err()
        {
            return self
                .replay_snapshot
                .lock()
                .expect("replay mutex poisoned")
                .clone();
        }
        rx.await.ok().flatten()
    }

    /// Triggers match start programmatically (useful for headless harnesses in addition to `LobbyConfig`).
    pub fn force_start_match(&self) {
        let _ = self.control_tx.send(ControlEvent::ForceStart);
    }

    /// Cleanly shuts down the server and returns final metrics + optional Zstd replay bytes.
    pub async fn shutdown(self) -> ServerShutdownReport {
        let _ = self.control_tx.send(ControlEvent::Shutdown);
        match self.join_handle.await {
            Ok(report) => report,
            Err(_) => ServerShutdownReport {
                metrics: self.metrics.lock().expect("metrics").clone(),
                replay_bytes: self.replay_snapshot.lock().expect("replay").clone(),
            },
        }
    }
}

/// Authoritative game server entry point.
pub struct GameServer;

impl GameServer {
    /// Spawns a live authoritative WebSocket game server on the current Tokio runtime.
    pub async fn spawn(config: ServerConfig) -> std::io::Result<ServerHandle> {
        let listener = TcpListener::bind(config.bind_addr).await?;
        let addr = listener.local_addr()?;

        let world = Arc::new(RwLock::new(None));
        let metrics = Arc::new(Mutex::new(ServerMetrics::default()));
        let replay_snapshot = Arc::new(Mutex::new(None));

        let (inbound_tx, inbound_rx) = mpsc::unbounded_channel();
        let (control_tx, control_rx) = mpsc::unbounded_channel();
        let (accept_shutdown_tx, mut accept_shutdown_rx) = oneshot::channel::<()>();

        // Accept loop task
        let accept_tx = inbound_tx.clone();
        tokio::spawn(async move {
            let mut next_conn_id = 1u64;
            loop {
                tokio::select! {
                    _ = &mut accept_shutdown_rx => break,
                    res = listener.accept() => {
                        match res {
                            Ok((stream, _peer)) => {
                                let conn_id = next_conn_id;
                                next_conn_id = next_conn_id.wrapping_add(1).max(1);
                                let tx = accept_tx.clone();
                                tokio::spawn(handle_ws_connection(conn_id, stream, tx));
                            }
                            Err(_) => break,
                        }
                    }
                }
            }
        });

        let core_world = Arc::clone(&world);
        let core_metrics = Arc::clone(&metrics);
        let core_replay = Arc::clone(&replay_snapshot);

        let join_handle = tokio::spawn(async move {
            let mut core = ServerCore::new(config, core_world, core_metrics, core_replay);
            let report = core.run(inbound_rx, control_rx).await;
            let _ = accept_shutdown_tx.send(());
            report
        });

        Ok(ServerHandle {
            addr,
            world,
            metrics,
            replay_snapshot,
            control_tx,
            join_handle,
        })
    }
}

// ---------------------------------------------------------------------------
// Internal Connection I/O & Actor Events
// ---------------------------------------------------------------------------

enum InboundEvent {
    Connected {
        conn_id: u64,
        out_tx: mpsc::Sender<Vec<u8>>,
    },
    Message {
        conn_id: u64,
        msg: ClientMessage,
    },
    Disconnected {
        conn_id: u64,
    },
}

enum ControlEvent {
    ForceStart,
    SnapshotReplay(oneshot::Sender<Option<Vec<u8>>>),
    Shutdown,
}

async fn handle_ws_connection(
    conn_id: u64,
    stream: TcpStream,
    inbound_tx: mpsc::UnboundedSender<InboundEvent>,
) {
    let _ = stream.set_nodelay(true);
    let Ok(ws_stream) = tokio_tungstenite::accept_async(stream).await else {
        return;
    };

    let (mut ws_sink, mut ws_read) = ws_stream.split();
    let (out_tx, mut out_rx) = mpsc::channel::<Vec<u8>>(OUTBOUND_QUEUE_CAPACITY);

    if inbound_tx
        .send(InboundEvent::Connected { conn_id, out_tx })
        .is_err()
    {
        return;
    }

    let writer_task = tokio::spawn(async move {
        while let Some(frame) = out_rx.recv().await {
            if ws_sink.send(Message::Binary(frame.into())).await.is_err() {
                break;
            }
        }
        let _ = ws_sink.close().await;
    });

    while let Some(frame_res) = ws_read.next().await {
        match frame_res {
            Ok(Message::Binary(data)) => match ClientMessage::decode(&data) {
                Ok(msg) => {
                    if inbound_tx
                        .send(InboundEvent::Message { conn_id, msg })
                        .is_err()
                    {
                        break;
                    }
                }
                Err(_) => {
                    // Malformed frame: ignore safely or let server remain resilient
                }
            },
            Ok(Message::Close(_)) => break,
            Ok(Message::Ping(_)) | Ok(Message::Pong(_)) | Ok(Message::Text(_)) | Ok(Message::Frame(_)) => {}
            Err(_) => break,
        }
    }

    writer_task.abort();
    let _ = inbound_tx.send(InboundEvent::Disconnected { conn_id });
}

// ---------------------------------------------------------------------------
// Authoritative Server Core Actor
// ---------------------------------------------------------------------------

struct PlayerSession {
    player_id: u8,
    team_id: u8,
    name: String,
    is_ai: bool,
    reconnect_token: u64,
    conn_id: Option<u64>,
    encoder: ClientDeltaEncoder,
    needs_baseline: bool,
}

struct SpectatorSession {
    conn_id: u64,
    name: String,
    view_team: u8,
    encoder: ClientDeltaEncoder,
    needs_baseline: bool,
}

enum ConnRole {
    Unjoined,
    Player(u8),
    Spectator,
}

struct ConnectionHandle {
    out_tx: mpsc::Sender<Vec<u8>>,
    role: ConnRole,
}

struct QueuedPlayerCommand {
    player_id: u8,
    flags: u8,
    command: NetCommand,
}

struct ServerCore {
    config: ServerConfig,
    lobby: LobbyConfigData,
    host_player_id: Option<u8>,
    match_started: bool,
    match_ended: bool,
    token_rng: rts_sim::types::Rng,

    connections: HashMap<u64, ConnectionHandle>,
    players: Vec<PlayerSession>,
    spectators: HashMap<u64, SpectatorSession>,
    bots: Vec<ManagedBot>,
    pending_commands: Vec<QueuedPlayerCommand>,

    world: Arc<RwLock<Option<World>>>,
    metrics: Arc<Mutex<ServerMetrics>>,
    replay_snapshot: Arc<Mutex<Option<Vec<u8>>>>,
    replay: Option<ReplayRecorder>,
}

impl ServerCore {
    fn new(
        config: ServerConfig,
        world: Arc<RwLock<Option<World>>>,
        metrics: Arc<Mutex<ServerMetrics>>,
        replay_snapshot: Arc<Mutex<Option<Vec<u8>>>>,
    ) -> Self {
        let lobby = config.default_lobby.clone();
        let seed_mix = lobby.map_seed ^ 0xA5A5_5A5A_1234_5678;
        Self {
            config,
            lobby,
            host_player_id: None,
            match_started: false,
            match_ended: false,
            token_rng: rts_sim::types::Rng::new(seed_mix),
            connections: HashMap::new(),
            players: Vec::new(),
            spectators: HashMap::new(),
            bots: Vec::new(),
            pending_commands: Vec::new(),
            world,
            metrics,
            replay_snapshot,
            replay: None,
        }
    }

    fn alloc_token(&mut self) -> u64 {
        loop {
            let tok = self.token_rng.next_u64();
            if tok != 0 && self.players.iter().all(|p| p.reconnect_token != tok) {
                return tok;
            }
        }
    }

    async fn run(
        &mut self,
        mut inbound_rx: mpsc::UnboundedReceiver<InboundEvent>,
        mut control_rx: mpsc::UnboundedReceiver<ControlEvent>,
    ) -> ServerShutdownReport {
        let mut ticker = tokio::time::interval(self.config.tick_interval.max(Duration::from_millis(1)));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);

        loop {
            tokio::select! {
                biased;

                ctrl = control_rx.recv() => {
                    match ctrl {
                        Some(ControlEvent::ForceStart) => {
                            if !self.match_started {
                                self.start_match();
                            }
                        }
                        Some(ControlEvent::SnapshotReplay(reply)) => {
                            let bytes = self.encode_replay_bytes();
                            let _ = reply.send(bytes);
                        }
                        Some(ControlEvent::Shutdown) | None => {
                            break;
                        }
                    }
                }

                ev = inbound_rx.recv() => {
                    match ev {
                        Some(event) => {
                            self.handle_inbound(event);
                            while let Ok(more) = inbound_rx.try_recv() {
                                self.handle_inbound(more);
                            }
                        }
                        None => break,
                    }
                }

                _ = ticker.tick() => {
                    while let Ok(more) = inbound_rx.try_recv() {
                        self.handle_inbound(more);
                    }
                    if self.match_started && !self.match_ended {
                        self.step_simulation_tick();
                    }
                }
            }
        }

        let replay_bytes = self.encode_replay_bytes();
        if let (Some(ref path), Some(ref bytes)) = (&self.config.replay_output_path, &replay_bytes) {
            let _ = std::fs::write(path, bytes);
        }
        *self.replay_snapshot.lock().expect("replay mutex") = replay_bytes.clone();
        let final_metrics = self.metrics.lock().expect("metrics mutex").clone();

        ServerShutdownReport {
            metrics: final_metrics,
            replay_bytes,
        }
    }

    fn encode_replay_bytes(&self) -> Option<Vec<u8>> {
        self.replay.as_ref().and_then(|r| r.encode_zstd().ok())
    }

    fn effective_checkpoint_interval(&self) -> u32 {
        self.config
            .replay_checkpoint_interval
            .unwrap_or_else(|| self.config.replay_keyframe_interval.max(1))
    }

    fn handle_inbound(&mut self, event: InboundEvent) {
        match event {
            InboundEvent::Connected { conn_id, out_tx } => {
                self.connections.insert(
                    conn_id,
                    ConnectionHandle {
                        out_tx,
                        role: ConnRole::Unjoined,
                    },
                );
            }
            InboundEvent::Disconnected { conn_id } => {
                if let Some(conn) = self.connections.remove(&conn_id) {
                    match conn.role {
                        ConnRole::Player(pid) => {
                            if let Some(slot) = self.players.iter_mut().find(|p| p.player_id == pid) {
                                if slot.conn_id == Some(conn_id) {
                                    slot.conn_id = None;
                                }
                            }
                            if !self.match_started {
                                self.broadcast_lobby_state();
                            }
                        }
                        ConnRole::Spectator => {
                            self.spectators.remove(&conn_id);
                        }
                        ConnRole::Unjoined => {}
                    }
                    self.update_connection_counts();
                }
            }
            InboundEvent::Message { conn_id, msg } => {
                self.handle_client_message(conn_id, msg);
            }
        }
    }

    fn handle_client_message(&mut self, conn_id: u64, msg: ClientMessage) {
        match msg {
            ClientMessage::JoinLobby {
                protocol_version,
                role,
                preferred_team,
                reconnect_token,
                player_name,
            } => {
                self.handle_join(
                    conn_id,
                    protocol_version,
                    role,
                    preferred_team,
                    reconnect_token,
                    player_name,
                );
            }
            ClientMessage::LobbyConfig {
                config,
                start_match,
            } => {
                self.handle_lobby_config(conn_id, config, start_match);
            }
            ClientMessage::PlayerCommand {
                client_seq: _,
                flags,
                command,
            } => {
                if let Some(ConnRole::Player(pid)) = self.connections.get(&conn_id).map(|c| &c.role) {
                    let pid = *pid;
                    self.metrics.lock().expect("metrics").commands_received += 1;
                    if self.match_started && !self.match_ended {
                        self.pending_commands.push(QueuedPlayerCommand {
                            player_id: pid,
                            flags,
                            command,
                        });
                    }
                } else {
                    self.send_error(
                        conn_id,
                        ErrorCode::Unauthorized,
                        "only active players may issue gameplay commands",
                    );
                }
            }
            ClientMessage::TeamPing { ping_kind, x, z } => {
                if let Some(ConnRole::Player(pid)) = self.connections.get(&conn_id).map(|c| &c.role) {
                    let pid = *pid;
                    if let Some(team_id) = self
                        .players
                        .iter()
                        .find(|p| p.player_id == pid)
                        .map(|p| p.team_id)
                    {
                        let tick = self.current_tick();
                        let msg = ServerMessage::TeamPingBroadcast {
                            sender_player_id: pid,
                            team_id,
                            ping_kind,
                            x,
                            z,
                            tick,
                        };
                        self.broadcast_to_team_and_omniscient(team_id, &msg);
                    }
                }
            }
            ClientMessage::TeamDrawStroke { stroke_id, points } => {
                if let Some(ConnRole::Player(pid)) = self.connections.get(&conn_id).map(|c| &c.role) {
                    let pid = *pid;
                    if let Some(team_id) = self
                        .players
                        .iter()
                        .find(|p| p.player_id == pid)
                        .map(|p| p.team_id)
                    {
                        let tick = self.current_tick();
                        let msg = ServerMessage::TeamDrawBroadcast {
                            sender_player_id: pid,
                            team_id,
                            stroke_id,
                            tick,
                            points,
                        };
                        self.broadcast_to_team_and_omniscient(team_id, &msg);
                    }
                }
            }
            ClientMessage::CameraInterest {
                min_x,
                min_z,
                max_x,
                max_z,
                zoom_level,
            } => {
                let vp = CameraViewport {
                    min_x,
                    min_z,
                    max_x,
                    max_z,
                    zoom_level,
                };
                if let Some(conn) = self.connections.get(&conn_id) {
                    match conn.role {
                        ConnRole::Player(pid) => {
                            if let Some(p) = self.players.iter_mut().find(|p| p.player_id == pid) {
                                p.encoder.camera = vp;
                            }
                        }
                        ConnRole::Spectator => {
                            if let Some(s) = self.spectators.get_mut(&conn_id) {
                                s.encoder.camera = vp;
                            }
                        }
                        ConnRole::Unjoined => {}
                    }
                }
            }
            ClientMessage::SnapshotAck { ack_tick } => {
                if let Some(conn) = self.connections.get(&conn_id) {
                    match conn.role {
                        ConnRole::Player(pid) => {
                            if let Some(p) = self.players.iter_mut().find(|p| p.player_id == pid) {
                                p.encoder.acked_tick = p.encoder.acked_tick.max(ack_tick);
                            }
                        }
                        ConnRole::Spectator => {
                            if let Some(s) = self.spectators.get_mut(&conn_id) {
                                s.encoder.acked_tick = s.encoder.acked_tick.max(ack_tick);
                            }
                        }
                        ConnRole::Unjoined => {}
                    }
                }
            }
            ClientMessage::Ping { client_time_ms } => {
                let pong = ServerMessage::Pong {
                    client_time_ms,
                    server_tick: self.current_tick(),
                };
                let _ = self.send_to_conn(conn_id, &pong, None);
            }
            ClientMessage::Pong { .. } => {}
            ClientMessage::SetSpectatorView { team_id } => {
                let valid = team_id == OMNISCIENT_TEAM || team_id < self.lobby.team_count;
                if !valid {
                    self.send_error(conn_id, ErrorCode::InvalidCommand, "invalid spectator team");
                    return;
                }
                if let Some(spec) = self.spectators.get_mut(&conn_id) {
                    spec.view_team = team_id;
                    spec.encoder.set_viewer_team(team_id);
                    spec.needs_baseline = true;
                    if self.match_started {
                        self.send_single_spectator_baseline(conn_id);
                    }
                } else {
                    self.send_error(
                        conn_id,
                        ErrorCode::Unauthorized,
                        "only spectators may switch spectator view",
                    );
                }
            }
        }
    }

    fn handle_join(
        &mut self,
        conn_id: u64,
        protocol_version: u16,
        role: ClientRole,
        preferred_team: u8,
        reconnect_token: u64,
        player_name: String,
    ) {
        if protocol_version != PROTOCOL_VERSION {
            self.send_error(
                conn_id,
                ErrorCode::ProtocolMismatch,
                &format!(
                    "expected protocol v{}, got v{}",
                    PROTOCOL_VERSION, protocol_version
                ),
            );
            return;
        }

        // 1. Mid-match / lobby reconnect path
        if reconnect_token != 0 {
            let slot_idx = self
                .players
                .iter()
                .position(|p| p.reconnect_token == reconnect_token && !p.is_ai);
            let Some(idx) = slot_idx else {
                self.send_error(conn_id, ErrorCode::InvalidToken, "unknown reconnect token");
                return;
            };

            let old_conn = self.players[idx].conn_id;
            let pid = self.players[idx].player_id;
            let tid = self.players[idx].team_id;
            if let Some(old_id) = old_conn {
                if old_id != conn_id {
                    self.connections.remove(&old_id);
                }
            }
            self.players[idx].conn_id = Some(conn_id);
            self.players[idx].encoder.reset_for_reconnect();
            self.players[idx].needs_baseline = true;
            if let Some(conn) = self.connections.get_mut(&conn_id) {
                conn.role = ConnRole::Player(pid);
            }
            self.metrics.lock().expect("metrics").reconnects_completed += 1;
            self.update_connection_counts();

            if self.match_started {
                let start_msg = self.make_match_start_msg(pid, tid, false, reconnect_token);
                let _ = self.send_to_conn(conn_id, &start_msg, Some(pid));
                self.send_single_player_baseline(pid);
            } else {
                self.broadcast_lobby_state();
            }
            return;
        }

        // 2. Spectator join (allowed in lobby OR mid-match!)
        if role == ClientRole::Spectator {
            if self.spectators.len() >= self.config.max_spectators as usize {
                self.send_error(conn_id, ErrorCode::LobbyFull, "spectator slots full");
                return;
            }
            let view_team = if preferred_team < self.lobby.team_count {
                preferred_team
            } else {
                OMNISCIENT_TEAM
            };
            let name = if player_name.trim().is_empty() {
                format!("Spectator {}", self.spectators.len() + 1)
            } else {
                player_name
            };
            self.spectators.insert(
                conn_id,
                SpectatorSession {
                    conn_id,
                    name,
                    view_team,
                    encoder: ClientDeltaEncoder::new(NO_PLAYER, view_team),
                    needs_baseline: true,
                },
            );
            if let Some(conn) = self.connections.get_mut(&conn_id) {
                conn.role = ConnRole::Spectator;
            }
            self.update_connection_counts();

            if self.match_started {
                let start_msg = self.make_match_start_msg(NO_PLAYER, view_team, true, 0);
                let _ = self.send_to_conn(conn_id, &start_msg, None);
                self.send_single_spectator_baseline(conn_id);
            } else {
                self.broadcast_lobby_state();
            }
            return;
        }

        // 3. Fresh player join
        if self.match_started {
            self.send_error(
                conn_id,
                ErrorCode::MatchAlreadyStarted,
                "match already started; join as spectator or pass reconnect_token",
            );
            return;
        }

        let cap = self.lobby.max_players.clamp(2, MAX_PLAYERS) as usize;
        if self.players.len() >= cap {
            self.send_error(conn_id, ErrorCode::LobbyFull, "lobby is full");
            return;
        }

        let player_id = self.players.len() as u8;
        let team_id = self.pick_team_for_join(preferred_team);
        let token = self.alloc_token();
        let name = if player_name.trim().is_empty() {
            format!("Player {}", player_id + 1)
        } else {
            player_name
        };

        if self.host_player_id.is_none() {
            self.host_player_id = Some(player_id);
        }

        self.players.push(PlayerSession {
            player_id,
            team_id,
            name,
            is_ai: false,
            reconnect_token: token,
            conn_id: Some(conn_id),
            encoder: ClientDeltaEncoder::new(player_id, team_id),
            needs_baseline: true,
        });
        if let Some(conn) = self.connections.get_mut(&conn_id) {
            conn.role = ConnRole::Player(player_id);
        }
        self.update_connection_counts();
        self.broadcast_lobby_state();

        if self.config.auto_start_when_full && self.players.len() >= cap {
            self.start_match();
        }
    }

    fn pick_team_for_join(&self, preferred: u8) -> u8 {
        let team_count = self.lobby.team_count.clamp(2, rts_sim::MAX_TEAMS as u8);
        if preferred != AUTO_TEAM && preferred < team_count {
            return preferred;
        }
        let mut counts = vec![0usize; team_count as usize];
        for p in &self.players {
            if (p.team_id as usize) < counts.len() {
                counts[p.team_id as usize] += 1;
            }
        }
        counts
            .iter()
            .enumerate()
            .min_by_key(|(_, &c)| c)
            .map(|(t, _)| t as u8)
            .unwrap_or(0)
    }

    fn handle_lobby_config(
        &mut self,
        conn_id: u64,
        mut cfg: LobbyConfigData,
        start_match: bool,
    ) {
        if self.match_started {
            self.send_error(
                conn_id,
                ErrorCode::MatchAlreadyStarted,
                "cannot change lobby config after match start",
            );
            return;
        }
        let is_host = match self.connections.get(&conn_id).map(|c| &c.role) {
            Some(ConnRole::Player(pid)) => self.host_player_id == Some(*pid),
            _ => false,
        };
        if !is_host {
            self.send_error(conn_id, ErrorCode::Unauthorized, "only lobby host may configure");
            return;
        }

        cfg.team_count = cfg.team_count.clamp(2, rts_sim::MAX_TEAMS as u8);
        cfg.max_players = cfg.max_players.clamp(cfg.team_count, MAX_PLAYERS);
        cfg.map_width = cfg.map_width.clamp(64, 512);
        cfg.map_height = cfg.map_height.clamp(64, 512);
        let resolved_profile =
            BotProfile::from_id(cfg.ai_profile.trim()).unwrap_or(BotProfile::Standard);
        cfg.ai_profile = resolved_profile.id().to_string();
        self.lobby = cfg;

        // Ensure existing players belong to valid teams
        for p in &mut self.players {
            if p.team_id >= self.lobby.team_count {
                p.team_id %= self.lobby.team_count;
                p.encoder.set_viewer_team(p.team_id);
            }
        }

        self.broadcast_lobby_state();
        if start_match {
            self.start_match();
        }
    }

    fn start_match(&mut self) {
        if self.match_started {
            return;
        }
        let team_count = self.lobby.team_count.clamp(2, rts_sim::MAX_TEAMS as u8);
        let max_players = self.lobby.max_players.clamp(team_count, MAX_PLAYERS);

        let bot_profile =
            BotProfile::from_id(self.lobby.ai_profile.trim()).unwrap_or(BotProfile::Standard);
        self.lobby.ai_profile = bot_profile.id().to_string();

        // AI backfill up to max_players
        if self.lobby.ai_backfill {
            while (self.players.len() as u8) < max_players {
                let pid = self.players.len() as u8;
                let tid = self.pick_team_for_join(AUTO_TEAM);
                let token = self.alloc_token();
                self.players.push(PlayerSession {
                    player_id: pid,
                    team_id: tid,
                    name: format!("{} ({})", bot_profile.display_name(), pid + 1),
                    is_ai: true,
                    reconnect_token: token,
                    conn_id: None,
                    encoder: ClientDeltaEncoder::new(pid, tid),
                    needs_baseline: false,
                });
            }
        }

        // Ensure at least 2 players across 2 teams if started solo without backfill
        if self.players.len() < 2 {
            let pid = self.players.len() as u8;
            let tid = if self.players.first().map(|p| p.team_id) == Some(0) {
                1
            } else {
                0
            };
            let token = self.alloc_token();
            self.players.push(PlayerSession {
                player_id: pid,
                team_id: tid,
                name: format!("{} ({})", bot_profile.display_name(), pid + 1),
                is_ai: true,
                reconnect_token: token,
                conn_id: None,
                encoder: ClientDeltaEncoder::new(pid, tid),
                needs_baseline: false,
            });
        }

        let slots: Vec<MatchSlotSpec> = self
            .players
            .iter()
            .map(|p| MatchSlotSpec {
                player_id: p.player_id,
                team_id: p.team_id,
                is_ai: p.is_ai,
                name: p.name.clone(),
            })
            .collect();

        let new_world = create_match_world(&self.lobby, &slots);
        let team_ids: Vec<u8> = (0..team_count).collect();
        let extracted = extract_tick_data(&new_world, &team_ids);

        // Instantiate AI bots for AI slots using the selected BotProfile
        let difficulty = match self.lobby.ai_difficulty {
            0 => BotDifficulty::Easy,
            2 => BotDifficulty::Hard,
            _ => BotDifficulty::Normal,
        };
        self.bots = self
            .players
            .iter()
            .filter(|p| p.is_ai)
            .map(|p| bot_profile.instantiate(p.player_id, p.team_id, difficulty))
            .collect();
        let active_bot_profiles: Vec<(u8, u8, String)> = self
            .bots
            .iter()
            .map(|b| (b.player_id, b.team_id, b.profile.id().to_string()))
            .collect();

        // Initialize Zstd replay recorder
        if self.config.record_replay {
            let header = ReplayHeader {
                protocol_version: PROTOCOL_VERSION,
                map_seed: self.lobby.map_seed,
                map_width: new_world.terrain.width as u16,
                map_height: new_world.terrain.height as u16,
                tick_hz: DEFAULT_TICK_HZ,
                keyframe_interval: self.config.replay_keyframe_interval.max(1),
                roster: self.build_roster(),
            };
            let mut rec = ReplayRecorder::new(header);
            rec.record_tick(&extracted.omniscient);
            let cp_interval = self.effective_checkpoint_interval();
            if cp_interval > 0 {
                if let Ok(cp_bytes) = new_world.to_checkpoint_bytes() {
                    rec.record_checkpoint(new_world.tick, &cp_bytes);
                }
            }
            self.replay = Some(rec);
        }

        // Publish authoritative World
        *self.world.write().expect("world rwlock") = Some(new_world);
        self.match_started = true;
        {
            let mut m = self.metrics.lock().expect("metrics");
            m.match_started = true;
            m.active_bot_profiles = active_bot_profiles;
        }

        // Send MatchStart + initial FullBaselineSnapshot to every connected player
        let player_ids_and_conns: Vec<(u8, u8, u64, u64)> = self
            .players
            .iter()
            .filter_map(|p| {
                p.conn_id
                    .map(|cid| (p.player_id, p.team_id, p.reconnect_token, cid))
            })
            .collect();

        for (pid, tid, token, cid) in player_ids_and_conns {
            let start_msg = self.make_match_start_msg(pid, tid, false, token);
            let _ = self.send_to_conn(cid, &start_msg, Some(pid));

            let fow = extracted
                .team_fow
                .get(&tid)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            if let Some(slot) = self.players.iter_mut().find(|p| p.player_id == pid) {
                let baseline = slot.encoder.build_baseline(&extracted.omniscient, fow);
                slot.needs_baseline = false;
                let msg = ServerMessage::FullBaselineSnapshot(Box::new(baseline));
                if !self.send_to_conn(cid, &msg, Some(pid)) {
                    if let Some(slot2) = self.players.iter_mut().find(|p| p.player_id == pid) {
                        slot2.needs_baseline = true;
                    }
                }
            }
        }

        // Send MatchStart + FullBaselineSnapshot to every connected spectator
        let spec_conns: Vec<(u64, u8)> = self
            .spectators
            .values()
            .map(|s| (s.conn_id, s.view_team))
            .collect();
        for (cid, view_team) in spec_conns {
            let start_msg = self.make_match_start_msg(NO_PLAYER, view_team, true, 0);
            let _ = self.send_to_conn(cid, &start_msg, None);

            let fow = if view_team == OMNISCIENT_TEAM {
                &[][..]
            } else {
                extracted
                    .team_fow
                    .get(&view_team)
                    .map(Vec::as_slice)
                    .unwrap_or(&[])
            };
            if let Some(spec) = self.spectators.get_mut(&cid) {
                let baseline = spec.encoder.build_baseline(&extracted.omniscient, fow);
                spec.needs_baseline = false;
                let msg = ServerMessage::FullBaselineSnapshot(Box::new(baseline));
                if !self.send_to_conn(cid, &msg, None) {
                    if let Some(spec2) = self.spectators.get_mut(&cid) {
                        spec2.needs_baseline = true;
                    }
                }
            }
        }
    }

    fn step_simulation_tick(&mut self) {
        let queued = std::mem::take(&mut self.pending_commands);
        let team_ids: Vec<u8> = (0..self.lobby.team_count.clamp(2, rts_sim::MAX_TEAMS as u8)).collect();
        let tick_limit = self.config.tick_limit;

        let (tick_ms, executed_cmds, extracted, match_end) = {
            let mut guard = self.world.write().expect("world rwlock");
            let Some(world) = guard.as_mut() else {
                return;
            };

            let t0 = Instant::now();

            // 1. Apply validated inbound player commands
            let mut executed = 0u64;
            for q in &queued {
                apply_net_command(world, q.player_id, q.flags, &q.command);
                executed += 1;
                if let Some(rec) = self.replay.as_mut() {
                    rec.record_command(world.tick, q.player_id, q.flags, &q.command);
                }
            }

            // 2. Step AI bots (strictly reading their own team's FoW via rts-ai)
            for bot in &mut self.bots {
                let bot_cmds = bot.think_player_commands(world);
                for cmd in bot_cmds {
                    if let Some(rec) = self.replay.as_mut() {
                        for (flags, ncmd) in NetCommand::from_player_command(&cmd) {
                            rec.record_command(world.tick, bot.player_id, flags, &ncmd);
                        }
                    }
                    world.apply_player_command(cmd);
                    executed += 1;
                }
            }

            // 3. Advance fixed 20 Hz simulation tick
            world.step();

            let tick_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let extracted = extract_tick_data(world, &team_ids);
            let match_end = check_match_end(world, tick_limit);

            // Periodically embed forkable WorldCheckpoint (.oastate) into replay stream
            if let Some(rec) = self.replay.as_mut() {
                let cp_interval = self
                    .config
                    .replay_checkpoint_interval
                    .unwrap_or_else(|| self.config.replay_keyframe_interval.max(1));
                if cp_interval > 0 && world.tick.is_multiple_of(cp_interval) {
                    if let Ok(cp_bytes) = world.to_checkpoint_bytes() {
                        rec.record_checkpoint(world.tick, &cp_bytes);
                    }
                }
            }

            (tick_ms, executed, extracted, match_end)
        };

        // Record metrics
        {
            let mut m = self.metrics.lock().expect("metrics");
            m.ticks_executed = m.ticks_executed.saturating_add(1);
            m.tick_durations_ms.push(tick_ms);
            m.commands_executed += executed_cmds;
        }

        // Record omniscient replay tick
        if let Some(rec) = self.replay.as_mut() {
            rec.record_tick(&extracted.omniscient);
        }

        // Broadcast FoW-culled delta (or resync baseline) to every connected player
        let player_targets: Vec<(u8, u8, u64)> = self
            .players
            .iter()
            .filter_map(|p| p.conn_id.map(|cid| (p.player_id, p.team_id, cid)))
            .collect();

        for (pid, tid, cid) in player_targets {
            let fow = extracted
                .team_fow
                .get(&tid)
                .map(Vec::as_slice)
                .unwrap_or(&[]);

            let msg = {
                let Some(slot) = self.players.iter_mut().find(|p| p.player_id == pid) else {
                    continue;
                };
                if slot.needs_baseline {
                    let base = slot.encoder.build_baseline(&extracted.omniscient, fow);
                    slot.needs_baseline = false;
                    ServerMessage::FullBaselineSnapshot(Box::new(base))
                } else {
                    let delta = slot.encoder.build_delta(&extracted.omniscient, fow);
                    ServerMessage::DeltaSnapshot(Box::new(delta))
                }
            };

            if !self.send_to_conn(cid, &msg, Some(pid)) {
                if let Some(slot) = self.players.iter_mut().find(|p| p.player_id == pid) {
                    slot.needs_baseline = true;
                }
            }
        }

        // Broadcast to every connected spectator
        let spec_targets: Vec<(u64, u8)> = self
            .spectators
            .values()
            .map(|s| (s.conn_id, s.view_team))
            .collect();

        for (cid, view_team) in spec_targets {
            let fow = if view_team == OMNISCIENT_TEAM {
                &[][..]
            } else {
                extracted
                    .team_fow
                    .get(&view_team)
                    .map(Vec::as_slice)
                    .unwrap_or(&[])
            };

            let msg = {
                let Some(spec) = self.spectators.get_mut(&cid) else {
                    continue;
                };
                if spec.needs_baseline {
                    let base = spec.encoder.build_baseline(&extracted.omniscient, fow);
                    spec.needs_baseline = false;
                    ServerMessage::FullBaselineSnapshot(Box::new(base))
                } else {
                    let delta = spec.encoder.build_delta(&extracted.omniscient, fow);
                    ServerMessage::DeltaSnapshot(Box::new(delta))
                }
            };

            if !self.send_to_conn(cid, &msg, None) {
                if let Some(spec) = self.spectators.get_mut(&cid) {
                    spec.needs_baseline = true;
                }
            }
        }

        // Handle match end
        if let Some((winning_team, reason, stats)) = match_end {
            self.match_ended = true;
            let tick = extracted.omniscient.tick;
            if let Some(rec) = self.replay.as_mut() {
                rec.record_match_ended(tick, winning_team, reason, &stats);
            }
            {
                let mut m = self.metrics.lock().expect("metrics");
                m.match_ended = true;
                m.winner_team = if winning_team == 255 {
                    None
                } else {
                    Some(winning_team)
                };
            }
            let end_msg = ServerMessage::MatchEnded {
                tick,
                winning_team,
                reason,
                stats,
            };
            let all_conns: Vec<u64> = self.connections.keys().copied().collect();
            for cid in all_conns {
                let _ = self.send_to_conn(cid, &end_msg, None);
            }
            if let (Some(ref path), Some(bytes)) =
                (&self.config.replay_output_path, self.encode_replay_bytes())
            {
                let _ = std::fs::write(path, &bytes);
            }
        }
    }

    fn send_single_player_baseline(&mut self, player_id: u8) {
        let Some((tid, cid)) = self
            .players
            .iter()
            .find(|p| p.player_id == player_id)
            .and_then(|p| p.conn_id.map(|c| (p.team_id, c)))
        else {
            return;
        };

        let extracted = {
            let guard = self.world.read().expect("world rwlock");
            let Some(world) = guard.as_ref() else {
                return;
            };
            extract_tick_data(world, &[tid])
        };
        let fow = extracted
            .team_fow
            .get(&tid)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        if let Some(slot) = self.players.iter_mut().find(|p| p.player_id == player_id) {
            let base = slot.encoder.build_baseline(&extracted.omniscient, fow);
            slot.needs_baseline = false;
            let msg = ServerMessage::FullBaselineSnapshot(Box::new(base));
            if !self.send_to_conn(cid, &msg, Some(player_id)) {
                if let Some(slot2) = self.players.iter_mut().find(|p| p.player_id == player_id) {
                    slot2.needs_baseline = true;
                }
            }
        }
    }

    fn send_single_spectator_baseline(&mut self, conn_id: u64) {
        let Some(view_team) = self.spectators.get(&conn_id).map(|s| s.view_team) else {
            return;
        };
        let team_slice: Vec<u8> = if view_team == OMNISCIENT_TEAM {
            Vec::new()
        } else {
            vec![view_team]
        };
        let extracted = {
            let guard = self.world.read().expect("world rwlock");
            let Some(world) = guard.as_ref() else {
                return;
            };
            extract_tick_data(world, &team_slice)
        };
        let fow = if view_team == OMNISCIENT_TEAM {
            &[][..]
        } else {
            extracted
                .team_fow
                .get(&view_team)
                .map(Vec::as_slice)
                .unwrap_or(&[])
        };
        if let Some(spec) = self.spectators.get_mut(&conn_id) {
            let base = spec.encoder.build_baseline(&extracted.omniscient, fow);
            spec.needs_baseline = false;
            let msg = ServerMessage::FullBaselineSnapshot(Box::new(base));
            if !self.send_to_conn(conn_id, &msg, None) {
                if let Some(spec2) = self.spectators.get_mut(&conn_id) {
                    spec2.needs_baseline = true;
                }
            }
        }
    }

    fn build_roster(&self) -> Vec<PlayerRosterEntry> {
        self.players
            .iter()
            .map(|p| PlayerRosterEntry {
                player_id: p.player_id,
                team_id: p.team_id,
                is_ai: p.is_ai,
                name: p.name.clone(),
            })
            .collect()
    }

    fn make_match_start_msg(
        &self,
        your_player_id: u8,
        your_team_id: u8,
        is_spectator: bool,
        reconnect_token: u64,
    ) -> ServerMessage {
        let team_count = self.lobby.team_count.clamp(2, rts_sim::MAX_TEAMS as u8);
        let players_per_team = self.players.len().div_ceil(team_count as usize);
        let unit_cap = if self.lobby.unit_cap_per_player == 0 {
            if players_per_team <= 4 {
                120
            } else if players_per_team <= 8 {
                100
            } else {
                90
            }
        } else {
            self.lobby.unit_cap_per_player
        };
        ServerMessage::MatchStart {
            map_seed: self.lobby.map_seed,
            map_width: self.lobby.map_width,
            map_height: self.lobby.map_height,
            tick_hz: DEFAULT_TICK_HZ,
            your_player_id,
            your_team_id,
            is_spectator,
            reconnect_token,
            unit_cap,
            roster: self.build_roster(),
            team_count,
        }
    }

    fn broadcast_lobby_state(&self) {
        let mut slots: Vec<LobbySlotInfo> = self
            .players
            .iter()
            .map(|p| LobbySlotInfo {
                player_id: p.player_id,
                team_id: p.team_id,
                is_ai: p.is_ai,
                is_connected: p.conn_id.is_some() || p.is_ai,
                is_spectator: false,
                name: p.name.clone(),
            })
            .collect();
        for s in self.spectators.values() {
            slots.push(LobbySlotInfo {
                player_id: NO_PLAYER,
                team_id: s.view_team,
                is_ai: false,
                is_connected: true,
                is_spectator: true,
                name: s.name.clone(),
            });
        }

        for (&cid, conn) in &self.connections {
            let (your_player_id, your_team_id, is_host) = match conn.role {
                ConnRole::Player(pid) => {
                    let tid = self
                        .players
                        .iter()
                        .find(|p| p.player_id == pid)
                        .map(|p| p.team_id)
                        .unwrap_or(0);
                    (pid, tid, self.host_player_id == Some(pid))
                }
                ConnRole::Spectator => (
                    NO_PLAYER,
                    self.spectators
                        .get(&cid)
                        .map(|s| s.view_team)
                        .unwrap_or(OMNISCIENT_TEAM),
                    false,
                ),
                ConnRole::Unjoined => continue,
            };
            let msg = ServerMessage::LobbyState {
                protocol_version: PROTOCOL_VERSION,
                your_player_id,
                your_team_id,
                is_host,
                match_started: self.match_started,
                config: self.lobby.clone(),
                slots: slots.clone(),
            };
            let _ = self.send_to_conn(cid, &msg, None);
        }
    }

    fn broadcast_to_team_and_omniscient(&self, team_id: u8, msg: &ServerMessage) {
        for p in &self.players {
            if p.team_id == team_id {
                if let Some(cid) = p.conn_id {
                    let _ = self.send_to_conn(cid, msg, Some(p.player_id));
                }
            }
        }
        for s in self.spectators.values() {
            if s.view_team == OMNISCIENT_TEAM || s.view_team == team_id {
                let _ = self.send_to_conn(s.conn_id, msg, None);
            }
        }
    }

    fn send_error(&self, conn_id: u64, code: ErrorCode, message: &str) {
        let msg = ServerMessage::Error {
            code,
            message: message.to_string(),
        };
        let _ = self.send_to_conn(conn_id, &msg, None);
    }

    fn send_to_conn(
        &self,
        conn_id: u64,
        msg: &ServerMessage,
        player_id_for_metrics: Option<u8>,
    ) -> bool {
        let Some(conn) = self.connections.get(&conn_id) else {
            return false;
        };
        let bytes = msg.encode();
        let len = bytes.len() as u64;
        if conn.out_tx.try_send(bytes).is_ok() {
            let mut m = self.metrics.lock().expect("metrics");
            m.bytes_sent_total += len;
            if let Some(pid) = player_id_for_metrics {
                *m.bytes_sent_per_player.entry(pid).or_insert(0) += len;
            } else if matches!(conn.role, ConnRole::Spectator) {
                m.bytes_sent_spectators += len;
            }
            true
        } else {
            false
        }
    }

    fn current_tick(&self) -> u32 {
        self.world
            .read()
            .expect("world rwlock")
            .as_ref()
            .map(|w| w.tick)
            .unwrap_or(0)
    }

    fn update_connection_counts(&self) {
        let mut m = self.metrics.lock().expect("metrics");
        m.active_players = self.players.iter().filter(|p| p.conn_id.is_some()).count();
        m.active_spectators = self.spectators.len();
    }
}
