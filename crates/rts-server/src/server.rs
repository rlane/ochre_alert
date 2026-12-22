//! Authoritative multi-match WebSocket game server (`tokio` + `tokio-tungstenite` + `rts-sim`).
//!
//! Designed both as a standalone binary and as an embeddable library (`GameServer::spawn`)
//! supporting:
//! - Multiple independent concurrent lobbies & active matches (`--max-matches <N>`, default `8`),
//! - Host/Join JSON lobby protocol (`0x0B ClientLobbyJson` / `0x8A ServerLobbyJson`),
//! - Full backwards-compatibility with legacy `0x01 JoinLobby` / `0x02 LobbyConfig` (`rts-soak`),
//! - Up to 32 players + spectators per match, per-slot AI bot profiles, strict per-team FoW
//!   delta streaming, mid-match reconnection, and Zstd replay recording.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fs::File;
use std::io::{self, BufReader};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use rts_ai::{BotDifficulty, BotProfile, ManagedBot};
use rts_proto::{
    compute_fow_patch, compute_slot_team_id, default_map_size_for_players, map_size_dimensions,
    map_size_from_dims, normalize_map_size, normalize_map_type, CameraViewport, ClientDeltaEncoder,
    ClientLobbyMsg, ClientMessage, ClientRole, ErrorCode, FowPatchRun, LobbyConfigData,
    LobbyHumanInfo, LobbySlotInfo, LobbySlotView, LobbySummary, NetCommand, PlayerRosterEntry,
    ServerLobbyMsg, ServerMessage, SlotAssignTarget, SlotOccupant, AUTO_TEAM, DEFAULT_MAP_TYPE,
    DEFAULT_TICK_HZ, MAX_PLAYERS, NO_PLAYER, OMNISCIENT_TEAM, PROTOCOL_VERSION,
};
use rts_sim::types::MapBiome;
use rts_sim::World;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot};
use tokio::time::MissedTickBehavior;
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::tungstenite::Message;

use crate::replay::{ReplayHeader, ReplayRecorder};
use crate::sim_adapter::{
    apply_net_command, check_match_end, create_match_world_with_biome, extract_tick_data,
    extract_tick_data_into, MatchSlotSpec,
};

/// Bounded outbound channel capacity per WebSocket connection.
const OUTBOUND_QUEUE_CAPACITY: usize = 256;

/// Reserved match ID for legacy `0x01 JoinLobby` / `0x02 LobbyConfig` clients (`rts-soak`).
const LEGACY_MATCH_ID: u32 = 0;

/// Default maximum concurrent lobbies + active matches per server process.
pub const DEFAULT_MAX_MATCHES: u32 = 8;

/// Default grace period (in seconds) to keep an active match alive after the last
/// connected human disconnects so players can rejoin seamlessly (`5 minutes`).
pub const DEFAULT_EMPTY_MATCH_GRACE_SECS: u64 = 300;

/// TLS certificate chain and private key configuration for serving `wss://`.
#[derive(Debug, Clone)]
pub struct TlsConfig {
    /// Path to a PEM-encoded certificate chain file.
    pub cert_path: PathBuf,
    /// Path to a PEM-encoded private key file (PKCS#8, PKCS#1 RSA, or SEC1 EC).
    pub key_path: PathBuf,
}

/// Loads a PEM certificate chain and private key into a [`TlsAcceptor`] using the pure-Rust
/// `ring` cryptographic provider.
pub fn load_tls_acceptor(tls: &TlsConfig) -> io::Result<TlsAcceptor> {
    let cert_file = File::open(&tls.cert_path).map_err(|err| {
        io::Error::new(
            err.kind(),
            format!(
                "failed to open TLS certificate '{}': {err}",
                tls.cert_path.display()
            ),
        )
    })?;
    let mut cert_reader = BufReader::new(cert_file);
    let certs: Vec<_> = rustls_pemfile::certs(&mut cert_reader)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "failed to parse PEM certificates from '{}': {err}",
                    tls.cert_path.display()
                ),
            )
        })?;
    if certs.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("no PEM certificates found in '{}'", tls.cert_path.display()),
        ));
    }

    let key_file = File::open(&tls.key_path).map_err(|err| {
        io::Error::new(
            err.kind(),
            format!(
                "failed to open TLS private key '{}': {err}",
                tls.key_path.display()
            ),
        )
    })?;
    let mut key_reader = BufReader::new(key_file);
    let key = rustls_pemfile::private_key(&mut key_reader)
        .map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "failed to parse PEM private key from '{}': {err}",
                    tls.key_path.display()
                ),
            )
        })?
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("no PEM private key found in '{}'", tls.key_path.display()),
            )
        })?;

    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let server_config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("failed to configure TLS protocol versions: {err}"),
            )
        })?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid TLS certificate/key pair: {err}"),
            )
        })?;

    Ok(TlsAcceptor::from(Arc::new(server_config)))
}

/// Configuration for spinning up an authoritative [`GameServer`].
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// TCP bind address (`127.0.0.1:0` binds an ephemeral OS port for tests/soak).
    pub bind_addr: SocketAddr,
    /// Optional TLS configuration (`Some` serves encrypted `wss://`, `None` serves plain `ws://`).
    pub tls: Option<TlsConfig>,
    /// Fixed simulation tick interval (default: 50 ms = 20 Hz; tunable for fast soak tests).
    pub tick_interval: Duration,
    /// Maximum concurrent open lobbies + active running matches (default: `8`).
    pub max_matches: u32,
    /// Grace window to keep an active in-progress match alive with 0 connected humans
    /// before destroying it and reclaiming its `--max-matches` slot (default: `300s`).
    pub empty_match_grace: Duration,
    /// Default lobby settings for legacy `0x01 JoinLobby` matches and baseline defaults.
    pub default_lobby: LobbyConfigData,
    /// Maximum concurrent spectator connections per match.
    pub max_spectators: u8,
    /// If true, automatically starts the legacy match once `default_lobby.max_players` humans join.
    pub auto_start_when_full: bool,
    /// Enable Zstd omniscient replay recording.
    pub record_replay: bool,
    /// Keyframe cadence in ticks for Zstd replay recording (default: 100 ticks = 5 s at 20 Hz).
    pub replay_keyframe_interval: u32,
    /// Optional cadence in ticks for embedding forkable `WorldCheckpoint` (`.oastate`) frames
    /// inside `.oareplay` recordings (`None` = match `replay_keyframe_interval`, `Some(0)` = disabled).
    pub replay_checkpoint_interval: Option<u32>,
    /// Optional hard tick limit after which matches end cleanly (`MatchEndReason::TickLimit`).
    pub tick_limit: Option<u32>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: "127.0.0.1:8080".parse().expect("valid default bind addr"),
            tls: None,
            tick_interval: Duration::from_millis(50),
            max_matches: DEFAULT_MAX_MATCHES,
            empty_match_grace: Duration::from_secs(DEFAULT_EMPTY_MATCH_GRACE_SECS),
            default_lobby: LobbyConfigData::default(),
            max_spectators: 16,
            auto_start_when_full: false,
            record_replay: true,
            replay_keyframe_interval: 100,
            replay_checkpoint_interval: None,
            tick_limit: None,
        }
    }
}

/// Live server performance, bandwidth, and session telemetry.
#[derive(Debug, Clone, Default)]
pub struct ServerMetrics {
    pub ticks_executed: u32,
    /// Most recent [`TICK_DURATION_WINDOW`] match-tick durations, oldest first.
    pub tick_durations_ms: VecDeque<f64>,
    pub bytes_sent_total: u64,
    pub bytes_sent_per_player: BTreeMap<u8, u64>,
    pub bytes_sent_spectators: u64,
    pub active_players: usize,
    pub active_spectators: usize,
    pub active_matches: usize,
    pub reconnects_completed: u64,
    pub commands_received: u64,
    pub commands_executed: u64,
    pub match_started: bool,
    pub match_ended: bool,
    pub winner_team: Option<u8>,
    /// Active AI bots instantiated for the most recently started match: `(player_id, team_id, profile_id)`.
    pub active_bot_profiles: Vec<(u8, u8, String)>,
}

/// Tick durations kept for percentile metrics (10 minutes of one match at 20 Hz).
const TICK_DURATION_WINDOW: usize = 12_000;

impl ServerMetrics {
    fn record_tick_duration(&mut self, ms: f64) {
        if self.tick_durations_ms.len() >= TICK_DURATION_WINDOW {
            self.tick_durations_ms.pop_front();
        }
        self.tick_durations_ms.push_back(ms);
    }

    pub fn percentile_tick_ms(&self, pct: f64) -> f64 {
        if self.tick_durations_ms.is_empty() {
            return 0.0;
        }
        let mut sorted: Vec<f64> = self.tick_durations_ms.iter().copied().collect();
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

type MatchWorldsMap = Arc<RwLock<BTreeMap<u32, Arc<RwLock<Option<World>>>>>>;

/// Live handle to a running authoritative [`GameServer`].
pub struct ServerHandle {
    addr: SocketAddr,
    tls_enabled: bool,
    worlds: MatchWorldsMap,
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

    /// Returns `true` if this server is serving TLS-encrypted `wss://` connections.
    pub fn is_tls(&self) -> bool {
        self.tls_enabled
    }

    /// WebSocket URL (`wss://<addr>` when TLS is enabled, `ws://<addr>` otherwise).
    pub fn ws_url(&self) -> String {
        let scheme = if self.tls_enabled { "wss" } else { "ws" };
        format!("{scheme}://{}", self.addr)
    }

    /// Runs a read-only closure against the authoritative [`World`] of the legacy match (`0`),
    /// or the lowest-ID active match if no legacy match exists.
    pub fn with_world<R>(&self, f: impl FnOnce(&World) -> R) -> Option<R> {
        let world_arc = {
            let map = self.worlds.read().expect("worlds rwlock poisoned");
            if let Some(w) = map.get(&LEGACY_MATCH_ID) {
                Arc::clone(w)
            } else {
                map.values().next().cloned()?
            }
        };
        let guard = world_arc.read().expect("world rwlock poisoned");
        guard.as_ref().map(f)
    }

    /// Runs a read-only closure against a specific `match_id`'s authoritative [`World`].
    pub fn with_match_world<R>(&self, match_id: u32, f: impl FnOnce(&World) -> R) -> Option<R> {
        let world_arc = {
            let map = self.worlds.read().expect("worlds rwlock poisoned");
            map.get(&match_id).cloned()?
        };
        let guard = world_arc.read().expect("world rwlock poisoned");
        guard.as_ref().map(f)
    }

    /// Runs a mutable closure against a specific `match_id`'s authoritative [`World`].
    pub fn with_match_world_mut<R>(
        &self,
        match_id: u32,
        f: impl FnOnce(&mut World) -> R,
    ) -> Option<R> {
        let world_arc = {
            let map = self.worlds.read().expect("worlds rwlock poisoned");
            map.get(&match_id).cloned()?
        };
        let mut guard = world_arc.write().expect("world rwlock poisoned");
        guard.as_mut().map(f)
    }

    /// Number of currently live lobbies + running matches on this server.
    pub fn active_match_count(&self) -> usize {
        self.metrics
            .lock()
            .expect("metrics mutex poisoned")
            .active_matches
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

    /// Triggers match start programmatically on the legacy match (`0`).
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
        let tls_acceptor = match config.tls.as_ref() {
            Some(tls_cfg) => Some(load_tls_acceptor(tls_cfg)?),
            None => None,
        };
        let tls_enabled = tls_acceptor.is_some();

        let listener = TcpListener::bind(config.bind_addr).await?;
        let addr = listener.local_addr()?;

        let worlds: MatchWorldsMap = Arc::new(RwLock::new(BTreeMap::new()));
        let metrics = Arc::new(Mutex::new(ServerMetrics::default()));
        let replay_snapshot = Arc::new(Mutex::new(None));

        let (inbound_tx, inbound_rx) = mpsc::unbounded_channel();
        let (control_tx, control_rx) = mpsc::unbounded_channel();
        let (accept_shutdown_tx, mut accept_shutdown_rx) = oneshot::channel::<()>();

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
                                let acceptor = tls_acceptor.clone();
                                tokio::spawn(async move {
                                    let _ = stream.set_nodelay(true);
                                    match acceptor {
                                        Some(tls) => match tls.accept(stream).await {
                                            Ok(tls_stream) => {
                                                handle_ws_connection(conn_id, tls_stream, tx).await;
                                            }
                                            Err(_) => {
                                                // TLS handshake failed (e.g., plain ws:// probe); drop quietly.
                                            }
                                        },
                                        None => {
                                            handle_ws_connection(conn_id, stream, tx).await;
                                        }
                                    }
                                });
                            }
                            Err(_) => break,
                        }
                    }
                }
            }
        });

        let core_worlds = Arc::clone(&worlds);
        let core_metrics = Arc::clone(&metrics);
        let core_replay = Arc::clone(&replay_snapshot);

        let join_handle = tokio::spawn(async move {
            let mut core = ServerCore::new(config, core_worlds, core_metrics, core_replay);
            let report = core.run(inbound_rx, control_rx).await;
            let _ = accept_shutdown_tx.send(());
            report
        });

        Ok(ServerHandle {
            addr,
            tls_enabled,
            worlds,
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
        close_tx: oneshot::Sender<()>,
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

async fn handle_ws_connection<S>(
    conn_id: u64,
    stream: S,
    inbound_tx: mpsc::UnboundedSender<InboundEvent>,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let Ok(ws_stream) = tokio_tungstenite::accept_async(stream).await else {
        return;
    };

    let (mut ws_sink, mut ws_read) = ws_stream.split();
    let (out_tx, mut out_rx) = mpsc::channel::<Vec<u8>>(OUTBOUND_QUEUE_CAPACITY);
    let (close_tx, mut close_rx) = oneshot::channel::<()>();

    if inbound_tx
        .send(InboundEvent::Connected {
            conn_id,
            out_tx,
            close_tx,
        })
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

    loop {
        tokio::select! {
            biased;
            _ = &mut close_rx => {
                break;
            }
            frame_opt = ws_read.next() => {
                let Some(frame_res) = frame_opt else {
                    break;
                };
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
                            // Malformed frame: ignore safely so server remains resilient
                        }
                    },
                    Ok(Message::Close(_)) => break,
                    Ok(Message::Ping(_))
                    | Ok(Message::Pong(_))
                    | Ok(Message::Text(_))
                    | Ok(Message::Frame(_)) => {}
                    Err(_) => break,
                }
            }
        }
    }

    writer_task.abort();
    let _ = inbound_tx.send(InboundEvent::Disconnected { conn_id });
}

// ---------------------------------------------------------------------------
// Per-Match & Lobby State Structures
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum SlotOccupantState {
    Human { client_id: u64, name: String },
    Bot { profile: BotProfile },
    Unoccupied,
}

impl SlotOccupantState {
    fn to_wire(&self) -> SlotOccupant {
        match self {
            Self::Human { client_id, name } => SlotOccupant::Human {
                client_id: *client_id,
                name: name.clone(),
            },
            Self::Bot { profile } => SlotOccupant::Bot {
                profile: profile.id().to_string(),
            },
            Self::Unoccupied => SlotOccupant::Unoccupied,
        }
    }
}

#[derive(Debug, Clone)]
struct LobbySlotEntry {
    slot_index: u8,
    team_id: u8,
    occupant: SlotOccupantState,
}

struct PlayerSession {
    player_id: u8,
    team_id: u8,
    name: String,
    is_ai: bool,
    bot_profile: Option<BotProfile>,
    reconnect_token: u64,
    conn_id: Option<u64>,
    encoder: ClientDeltaEncoder,
    needs_baseline: bool,
}

struct SpectatorSession {
    conn_id: Option<u64>,
    name: String,
    view_team: u8,
    reconnect_token: u64,
    encoder: ClientDeltaEncoder,
    needs_baseline: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MatchConnRole {
    LobbyMember,
    Player(u8),
    Spectator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConnMembership {
    Directory,
    InMatch { match_id: u32, role: MatchConnRole },
}

struct ConnectionHandle {
    out_tx: mpsc::Sender<Vec<u8>>,
    close_tx: Option<oneshot::Sender<()>>,
    membership: ConnMembership,
    is_legacy: bool,
}

struct QueuedPlayerCommand {
    player_id: u8,
    flags: u8,
    command: NetCommand,
}

struct MatchInstance {
    match_id: u32,
    is_legacy: bool,
    match_name: String,
    map_type: String,
    map_size: String,
    lobby: LobbyConfigData,

    // JSON Host/Join open-lobby state
    lobby_slots: Vec<LobbySlotEntry>,
    lobby_humans: BTreeMap<u64, String>,
    lobby_spectators: Vec<u64>,
    host_client_id: Option<u64>,

    // Legacy 0x01/0x02 host tracking
    legacy_host_player_id: Option<u8>,

    match_started: bool,
    match_ended: bool,
    /// Instant when the last connected human disconnected from an active non-legacy match.
    /// For a legacy match, also set when it ends. Cleared immediately if any human rejoins; expires after `ServerConfig::empty_match_grace`.
    empty_since: Option<Instant>,

    // Active simulation runtime state
    players: Vec<PlayerSession>,
    spectators: Vec<SpectatorSession>,
    bots: Vec<ManagedBot>,
    pending_commands: Vec<QueuedPlayerCommand>,

    world: Arc<RwLock<Option<World>>>,
    replay: Option<ReplayRecorder>,
    /// Reusable per-team FoW grid buffers (double-buffered for zero-allocation shared team FoW diffs).
    fow_curr: BTreeMap<u8, Vec<u8>>,
    fow_prev: BTreeMap<u8, Vec<u8>>,
    fow_prev_tick: Option<u32>,
    fow_curr_teams: u32,
    fow_prev_teams: u32,
}

impl MatchInstance {
    fn new_legacy(default_lobby: LobbyConfigData) -> Self {
        let map_size =
            map_size_from_dims(default_lobby.map_width, default_lobby.map_height).to_string();
        Self {
            match_id: LEGACY_MATCH_ID,
            is_legacy: true,
            match_name: "Default Match".to_string(),
            map_type: DEFAULT_MAP_TYPE.to_string(),
            map_size,
            lobby: default_lobby,
            lobby_slots: Vec::new(),
            lobby_humans: BTreeMap::new(),
            lobby_spectators: Vec::new(),
            host_client_id: None,
            legacy_host_player_id: None,
            match_started: false,
            match_ended: false,
            empty_since: None,
            players: Vec::new(),
            spectators: Vec::new(),
            bots: Vec::new(),
            pending_commands: Vec::new(),
            world: Arc::new(RwLock::new(None)),
            replay: None,
            fow_curr: BTreeMap::new(),
            fow_prev: BTreeMap::new(),
            fow_prev_tick: None,
            fow_curr_teams: 0,
            fow_prev_teams: 0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn new_json_lobby(
        match_id: u32,
        match_name: String,
        host_conn_id: u64,
        commander_name: String,
        max_players: u8,
        team_count: u8,
        map_seed: u64,
        map_type: String,
        map_size: String,
        ai_difficulty: u8,
        default_lobby: &LobbyConfigData,
    ) -> Self {
        let max_players = max_players.clamp(2, MAX_PLAYERS);
        let team_count = team_count.clamp(2, max_players.min(rts_sim::MAX_TEAMS as u8));
        let (map_width, map_height) = map_size_dimensions(&map_size);
        let mut lobby = default_lobby.clone();
        lobby.map_seed = map_seed;
        lobby.map_width = map_width;
        lobby.map_height = map_height;
        lobby.max_players = max_players;
        lobby.team_count = team_count;
        lobby.ai_backfill = false;
        lobby.ai_difficulty = ai_difficulty.min(3);

        let mut lobby_slots = Vec::with_capacity(max_players as usize);
        for idx in 0..max_players {
            let occupant = if idx == 0 {
                SlotOccupantState::Human {
                    client_id: host_conn_id,
                    name: commander_name.clone(),
                }
            } else {
                SlotOccupantState::Bot {
                    profile: BotProfile::NeonHigh,
                }
            };
            lobby_slots.push(LobbySlotEntry {
                slot_index: idx,
                team_id: compute_slot_team_id(idx, max_players, team_count),
                occupant,
            });
        }

        let mut lobby_humans = BTreeMap::new();
        lobby_humans.insert(host_conn_id, commander_name);

        Self {
            match_id,
            is_legacy: false,
            match_name,
            map_type,
            map_size,
            lobby,
            lobby_slots,
            lobby_humans,
            lobby_spectators: Vec::new(),
            host_client_id: Some(host_conn_id),
            legacy_host_player_id: None,
            match_started: false,
            match_ended: false,
            empty_since: None,
            players: Vec::new(),
            spectators: Vec::new(),
            bots: Vec::new(),
            pending_commands: Vec::new(),
            world: Arc::new(RwLock::new(None)),
            replay: None,
            fow_curr: BTreeMap::new(),
            fow_prev: BTreeMap::new(),
            fow_prev_tick: None,
            fow_curr_teams: 0,
            fow_prev_teams: 0,
        }
    }

    fn recompute_slot_teams(&mut self) {
        let max_p = self.lobby_slots.len() as u8;
        let tc = self
            .lobby
            .team_count
            .clamp(2, max_p.min(rts_sim::MAX_TEAMS as u8));
        self.lobby.team_count = tc;
        for slot in &mut self.lobby_slots {
            slot.team_id = compute_slot_team_id(slot.slot_index, max_p, tc);
        }
    }

    fn find_human_slot(&self, client_id: u64) -> Option<usize> {
        self.lobby_slots.iter().position(|s| {
            matches!(
                s.occupant,
                SlotOccupantState::Human { client_id: cid, .. } if cid == client_id
            )
        })
    }

    fn summary(&self) -> LobbySummary {
        let host_name = self
            .host_client_id
            .and_then(|cid| self.lobby_humans.get(&cid).cloned())
            .or_else(|| {
                self.players
                    .iter()
                    .find(|p| !p.is_ai)
                    .map(|p| p.name.clone())
            })
            .unwrap_or_else(|| "Host".to_string());
        let (human_count, disconnected_humans) = if self.match_started {
            let connected = self
                .players
                .iter()
                .filter(|p| !p.is_ai && p.conn_id.is_some())
                .count()
                + self
                    .spectators
                    .iter()
                    .filter(|s| s.conn_id.is_some())
                    .count();
            let disconnected = self
                .players
                .iter()
                .filter(|p| !p.is_ai && p.conn_id.is_none())
                .count()
                + self
                    .spectators
                    .iter()
                    .filter(|s| s.conn_id.is_none())
                    .count();
            (
                connected.min(u8::MAX as usize) as u8,
                disconnected.min(u8::MAX as usize) as u8,
            )
        } else {
            (self.lobby_humans.len().min(u8::MAX as usize) as u8, 0)
        };
        LobbySummary {
            match_id: self.match_id,
            match_name: self.match_name.clone(),
            host_name,
            human_count,
            disconnected_humans,
            max_players: self.lobby.max_players,
            team_count: self.lobby.team_count,
            map_type: self.map_type.clone(),
            map_size: self.map_size.clone(),
            map_width: self.lobby.map_width,
            map_height: self.lobby.map_height,
            in_progress: self.match_started,
        }
    }

    fn detail_for(&self, your_client_id: u64) -> ServerLobbyMsg {
        let slots = self
            .lobby_slots
            .iter()
            .map(|s| LobbySlotView {
                slot_index: s.slot_index,
                team_id: s.team_id,
                occupant: s.occupant.to_wire(),
            })
            .collect();
        let spectators = self
            .lobby_spectators
            .iter()
            .filter_map(|&cid| {
                self.lobby_humans.get(&cid).map(|name| LobbyHumanInfo {
                    client_id: cid,
                    name: name.clone(),
                })
            })
            .collect();
        let connected_humans = self
            .lobby_humans
            .iter()
            .map(|(&cid, name)| LobbyHumanInfo {
                client_id: cid,
                name: name.clone(),
            })
            .collect();
        ServerLobbyMsg::LobbyDetail {
            match_id: self.match_id,
            match_name: self.match_name.clone(),
            host_client_id: self.host_client_id.unwrap_or(0),
            your_client_id,
            map_seed: self.lobby.map_seed,
            team_count: self.lobby.team_count,
            map_type: self.map_type.clone(),
            map_size: self.map_size.clone(),
            map_width: self.lobby.map_width,
            map_height: self.lobby.map_height,
            max_players: self.lobby.max_players,
            ai_difficulty: self.lobby.ai_difficulty.min(3),
            slots,
            spectators,
            connected_humans,
        }
    }

    fn pick_next_host(&self) -> Option<u64> {
        for s in &self.lobby_slots {
            if let SlotOccupantState::Human { client_id, .. } = s.occupant {
                if self.lobby_humans.contains_key(&client_id) {
                    return Some(client_id);
                }
            }
        }
        for &cid in &self.lobby_spectators {
            if self.lobby_humans.contains_key(&cid) {
                return Some(cid);
            }
        }
        self.lobby_humans.keys().next().copied()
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

    fn make_match_session_msg(
        &self,
        player_id: u8,
        team_id: u8,
        is_spectator: bool,
        reconnect_token: u64,
    ) -> ServerMessage {
        ServerMessage::lobby_json(&ServerLobbyMsg::MatchSession {
            match_id: self.match_id,
            match_name: self.match_name.clone(),
            player_id,
            team_id,
            is_spectator,
            map_seed: self.lobby.map_seed,
            map_type: self.map_type.clone(),
            map_size: self.map_size.clone(),
            map_width: self.lobby.map_width,
            map_height: self.lobby.map_height,
            reconnect_token: reconnect_token.to_string(),
        })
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

    fn current_tick(&self) -> u32 {
        self.world
            .read()
            .expect("world rwlock")
            .as_ref()
            .map(|w| w.tick)
            .unwrap_or(0)
    }

    fn pick_team_for_legacy_join(&self, preferred: u8) -> u8 {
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

    fn has_any_connected_human(&self) -> bool {
        let connected_player = self.players.iter().any(|p| !p.is_ai && p.conn_id.is_some());
        let connected_spec = self.spectators.iter().any(|s| s.conn_id.is_some());
        if self.match_started {
            connected_player || connected_spec
        } else {
            !self.lobby_humans.is_empty() || connected_player || connected_spec
        }
    }

    fn connected_spectator_count(&self) -> usize {
        self.spectators
            .iter()
            .filter(|s| s.conn_id.is_some())
            .count()
    }

    fn all_connected_conns(&self) -> Vec<u64> {
        let mut out = Vec::new();
        if self.match_started {
            for p in &self.players {
                if let Some(cid) = p.conn_id {
                    out.push(cid);
                }
            }
            for s in &self.spectators {
                if let Some(cid) = s.conn_id {
                    out.push(cid);
                }
            }
        } else {
            out.extend(self.lobby_humans.keys().copied());
            for p in &self.players {
                if let Some(cid) = p.conn_id {
                    if !out.contains(&cid) {
                        out.push(cid);
                    }
                }
            }
            for s in &self.spectators {
                if let Some(cid) = s.conn_id {
                    if !out.contains(&cid) {
                        out.push(cid);
                    }
                }
            }
        }
        out
    }

    fn encode_replay_bytes(&self) -> Option<Vec<u8>> {
        self.replay.as_ref().and_then(|r| r.encode_zstd().ok())
    }
}

fn map_type_to_biome(map_type: &str) -> MapBiome {
    if map_type.eq_ignore_ascii_case("Moated Town Island") {
        MapBiome::UrbanRiver
    } else {
        MapBiome::TemperateTown
    }
}

fn sanitize_name(raw: &str, fallback: &str, max_chars: usize) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(max_chars).collect()
    }
}

// ---------------------------------------------------------------------------
// Authoritative Multi-Match Server Core Actor
// ---------------------------------------------------------------------------

struct ServerCore {
    config: ServerConfig,
    token_rng: rts_sim::types::Rng,
    next_match_id: u32,

    connections: HashMap<u64, ConnectionHandle>,
    matches: BTreeMap<u32, MatchInstance>,

    worlds: MatchWorldsMap,
    metrics: Arc<Mutex<ServerMetrics>>,
    replay_snapshot: Arc<Mutex<Option<Vec<u8>>>>,
}

impl ServerCore {
    fn new(
        config: ServerConfig,
        worlds: MatchWorldsMap,
        metrics: Arc<Mutex<ServerMetrics>>,
        replay_snapshot: Arc<Mutex<Option<Vec<u8>>>>,
    ) -> Self {
        let seed_mix = config.default_lobby.map_seed ^ 0xA5A5_5A5A_1234_5678;
        Self {
            config,
            token_rng: rts_sim::types::Rng::new(seed_mix),
            next_match_id: 1,
            connections: HashMap::new(),
            matches: BTreeMap::new(),
            worlds,
            metrics,
            replay_snapshot,
        }
    }

    fn alloc_token(&mut self) -> u64 {
        loop {
            let tok = self.token_rng.next_u64();
            if tok != 0
                && self.matches.values().all(|m| {
                    m.players.iter().all(|p| p.reconnect_token != tok)
                        && m.spectators.iter().all(|s| s.reconnect_token != tok)
                })
            {
                return tok;
            }
        }
    }

    fn supersede_conn(&mut self, old_conn_id: u64) {
        if let Some(mut old) = self.connections.remove(&old_conn_id) {
            if let Some(close_tx) = old.close_tx.take() {
                let _ = close_tx.send(());
            }
        }
    }

    fn effective_checkpoint_interval(&self) -> u32 {
        self.config
            .replay_checkpoint_interval
            .unwrap_or_else(|| self.config.replay_keyframe_interval.max(1))
    }

    fn ensure_legacy_match(&mut self) -> &mut MatchInstance {
        if !self.matches.contains_key(&LEGACY_MATCH_ID) {
            let m = MatchInstance::new_legacy(self.config.default_lobby.clone());
            self.worlds
                .write()
                .expect("worlds rwlock")
                .insert(LEGACY_MATCH_ID, Arc::clone(&m.world));
            self.matches.insert(LEGACY_MATCH_ID, m);
            self.update_connection_counts();
        }
        self.matches
            .get_mut(&LEGACY_MATCH_ID)
            .expect("legacy match exists")
    }

    /// Returns everyone still connected to the match to the lobby directory, then removes it.
    fn release_and_remove_match(&mut self, match_id: u32) {
        let conns = self
            .matches
            .get(&match_id)
            .map(MatchInstance::all_connected_conns)
            .unwrap_or_default();
        for cid in conns {
            if let Some(conn) = self.connections.get_mut(&cid) {
                conn.membership = ConnMembership::Directory;
            }
        }
        self.remove_match(match_id);
    }

    fn remove_match(&mut self, match_id: u32) {
        self.matches.remove(&match_id);
        self.worlds
            .write()
            .expect("worlds rwlock")
            .remove(&match_id);
        self.update_connection_counts();
    }

    async fn run(
        &mut self,
        mut inbound_rx: mpsc::UnboundedReceiver<InboundEvent>,
        mut control_rx: mpsc::UnboundedReceiver<ControlEvent>,
    ) -> ServerShutdownReport {
        let mut ticker =
            tokio::time::interval(self.config.tick_interval.max(Duration::from_millis(1)));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);

        loop {
            tokio::select! {
                biased;

                ctrl = control_rx.recv() => {
                    match ctrl {
                        Some(ControlEvent::ForceStart) => {
                            let _ = self.ensure_legacy_match();
                            let already = self
                                .matches
                                .get(&LEGACY_MATCH_ID)
                                .is_some_and(|m| m.match_started);
                            if !already {
                                self.start_legacy_match(LEGACY_MATCH_ID);
                            }
                        }
                        Some(ControlEvent::SnapshotReplay(reply)) => {
                            let bytes = self.encode_primary_replay_bytes();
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
                    self.step_all_active_matches();
                }
            }
        }

        let replay_bytes = self.encode_primary_replay_bytes();
        *self.replay_snapshot.lock().expect("replay mutex") = replay_bytes.clone();
        let final_metrics = self.metrics.lock().expect("metrics mutex").clone();

        ServerShutdownReport {
            metrics: final_metrics,
            replay_bytes,
        }
    }

    fn encode_primary_replay_bytes(&self) -> Option<Vec<u8>> {
        if let Some(m) = self.matches.get(&LEGACY_MATCH_ID) {
            if let Some(bytes) = m.encode_replay_bytes() {
                return Some(bytes);
            }
        }
        for m in self.matches.values() {
            if let Some(bytes) = m.encode_replay_bytes() {
                return Some(bytes);
            }
        }
        None
    }

    fn handle_inbound(&mut self, event: InboundEvent) {
        match event {
            InboundEvent::Connected {
                conn_id,
                out_tx,
                close_tx,
            } => {
                self.connections.insert(
                    conn_id,
                    ConnectionHandle {
                        out_tx,
                        close_tx: Some(close_tx),
                        membership: ConnMembership::Directory,
                        is_legacy: false,
                    },
                );
                // Immediately push live open & active lobbies directory to every newly connected client
                let list_msg = ServerMessage::lobby_json(&self.build_lobby_list_msg());
                let _ = self.send_to_conn(conn_id, &list_msg, None);
            }
            InboundEvent::Disconnected { conn_id } => {
                self.handle_disconnect(conn_id);
            }
            InboundEvent::Message { conn_id, msg } => {
                self.handle_client_message(conn_id, msg);
            }
        }
    }

    fn handle_disconnect(&mut self, conn_id: u64) {
        let Some(conn) = self.connections.remove(&conn_id) else {
            return;
        };
        let ConnMembership::InMatch { match_id, role } = conn.membership else {
            self.update_connection_counts();
            return;
        };

        let mut broadcast_dir = false;
        let mut broadcast_detail = false;
        let mut broadcast_legacy_lobby = false;
        let mut should_remove_match = false;

        if let Some(m) = self.matches.get_mut(&match_id) {
            if !m.is_legacy && !m.match_started {
                // Open JSON lobby disconnect -> vacate slot / transfer host / reclaim if empty
                if let Some(slot_idx) = m.find_human_slot(conn_id) {
                    m.lobby_slots[slot_idx].occupant = SlotOccupantState::Unoccupied;
                }
                m.lobby_spectators.retain(|&c| c != conn_id);
                m.lobby_humans.remove(&conn_id);

                if m.lobby_humans.is_empty() {
                    should_remove_match = true;
                } else {
                    if m.host_client_id == Some(conn_id) {
                        m.host_client_id = m.pick_next_host();
                    }
                    broadcast_detail = true;
                }
                broadcast_dir = true;
            } else {
                // Running match OR legacy lobby disconnect:
                // NEVER spawn AI takeover for disconnected humans; units hold/auto-defend until rejoin!
                match role {
                    MatchConnRole::Player(pid) => {
                        if let Some(slot) = m.players.iter_mut().find(|p| p.player_id == pid) {
                            if slot.conn_id == Some(conn_id) {
                                slot.conn_id = None;
                            }
                        }
                        if m.is_legacy && !m.match_started {
                            broadcast_legacy_lobby = true;
                        }
                    }
                    MatchConnRole::Spectator => {
                        if let Some(pos) =
                            m.spectators.iter().position(|s| s.conn_id == Some(conn_id))
                        {
                            if m.spectators[pos].reconnect_token != 0 && m.match_started {
                                m.spectators[pos].conn_id = None;
                            } else {
                                m.spectators.remove(pos);
                            }
                        }
                    }
                    MatchConnRole::LobbyMember => {}
                }
                if !m.is_legacy {
                    if !m.has_any_connected_human() {
                        if self.config.empty_match_grace.is_zero() || m.match_ended {
                            should_remove_match = true;
                        } else if m.empty_since.is_none() {
                            m.empty_since = Some(Instant::now());
                        }
                    }
                    broadcast_dir = true;
                } else if !m.has_any_connected_human() && m.empty_since.is_none() {
                    m.empty_since = Some(Instant::now());
                }
            }
        }

        if should_remove_match {
            self.remove_match(match_id);
        } else {
            if broadcast_detail {
                self.broadcast_lobby_detail(match_id);
            }
            if broadcast_legacy_lobby {
                self.broadcast_legacy_lobby_state(match_id);
            }
            self.update_connection_counts();
        }
        if broadcast_dir {
            self.broadcast_lobby_list_to_directory();
        }
    }

    fn handle_client_message(&mut self, conn_id: u64, msg: ClientMessage) {
        match msg {
            ClientMessage::LobbyJson { json } => {
                self.handle_lobby_json(conn_id, &json);
            }
            ClientMessage::JoinLobby {
                protocol_version,
                role,
                preferred_team,
                reconnect_token,
                player_name,
            } => {
                self.handle_legacy_join(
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
                self.handle_legacy_lobby_config(conn_id, config, start_match);
            }
            ClientMessage::PlayerCommand {
                client_seq: _,
                flags,
                command,
            } => {
                let membership = self.connections.get(&conn_id).map(|c| c.membership);
                if let Some(ConnMembership::InMatch {
                    match_id,
                    role: MatchConnRole::Player(pid),
                }) = membership
                {
                    self.metrics.lock().expect("metrics").commands_received += 1;
                    if let Some(m) = self.matches.get_mut(&match_id) {
                        if m.match_started && !m.match_ended {
                            m.pending_commands.push(QueuedPlayerCommand {
                                player_id: pid,
                                flags,
                                command,
                            });
                        }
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
                let membership = self.connections.get(&conn_id).map(|c| c.membership);
                if let Some(ConnMembership::InMatch {
                    match_id,
                    role: MatchConnRole::Player(pid),
                }) = membership
                {
                    let info = self.matches.get(&match_id).and_then(|m| {
                        m.players
                            .iter()
                            .find(|p| p.player_id == pid)
                            .map(|p| (p.team_id, m.current_tick()))
                    });
                    if let Some((team_id, tick)) = info {
                        // Also inject into the authoritative World so allied AI bots observe human pings!
                        if let Some(sim_kind) =
                            rts_sim::types::MapPingKind::from_u8(ping_kind as u8)
                        {
                            if let Some(m) = self.matches.get(&match_id) {
                                if let Ok(mut guard) = m.world.write() {
                                    if let Some(world) = guard.as_mut() {
                                        world.push_map_ping(
                                            pid,
                                            sim_kind,
                                            rts_proto::dequantize_coord(x),
                                            rts_proto::dequantize_coord(z),
                                        );
                                    }
                                }
                            }
                        }
                        let msg = ServerMessage::TeamPingBroadcast {
                            sender_player_id: pid,
                            team_id,
                            ping_kind,
                            x,
                            z,
                            tick,
                        };
                        self.broadcast_to_team_and_omniscient(match_id, team_id, &msg);
                    }
                }
            }
            ClientMessage::TeamDrawStroke { stroke_id, points } => {
                let membership = self.connections.get(&conn_id).map(|c| c.membership);
                if let Some(ConnMembership::InMatch {
                    match_id,
                    role: MatchConnRole::Player(pid),
                }) = membership
                {
                    let info = self.matches.get(&match_id).and_then(|m| {
                        m.players
                            .iter()
                            .find(|p| p.player_id == pid)
                            .map(|p| (p.team_id, m.current_tick()))
                    });
                    if let Some((team_id, tick)) = info {
                        let msg = ServerMessage::TeamDrawBroadcast {
                            sender_player_id: pid,
                            team_id,
                            stroke_id,
                            tick,
                            points,
                        };
                        self.broadcast_to_team_and_omniscient(match_id, team_id, &msg);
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
                if let Some(ConnMembership::InMatch { match_id, role }) =
                    self.connections.get(&conn_id).map(|c| c.membership)
                {
                    if let Some(m) = self.matches.get_mut(&match_id) {
                        match role {
                            MatchConnRole::Player(pid) => {
                                if let Some(p) = m.players.iter_mut().find(|p| p.player_id == pid) {
                                    p.encoder.camera = vp;
                                }
                            }
                            MatchConnRole::Spectator => {
                                if let Some(s) =
                                    m.spectators.iter_mut().find(|s| s.conn_id == Some(conn_id))
                                {
                                    s.encoder.camera = vp;
                                }
                            }
                            MatchConnRole::LobbyMember => {}
                        }
                    }
                }
            }
            ClientMessage::SnapshotAck { ack_tick } => {
                if let Some(ConnMembership::InMatch { match_id, role }) =
                    self.connections.get(&conn_id).map(|c| c.membership)
                {
                    if let Some(m) = self.matches.get_mut(&match_id) {
                        match role {
                            MatchConnRole::Player(pid) => {
                                if let Some(p) = m.players.iter_mut().find(|p| p.player_id == pid) {
                                    p.encoder.acked_tick = p.encoder.acked_tick.max(ack_tick);
                                }
                            }
                            MatchConnRole::Spectator => {
                                if let Some(s) =
                                    m.spectators.iter_mut().find(|s| s.conn_id == Some(conn_id))
                                {
                                    s.encoder.acked_tick = s.encoder.acked_tick.max(ack_tick);
                                }
                            }
                            MatchConnRole::LobbyMember => {}
                        }
                    }
                }
            }
            ClientMessage::Ping { client_time_ms } => {
                let tick = match self.connections.get(&conn_id).map(|c| c.membership) {
                    Some(ConnMembership::InMatch { match_id, .. }) => self
                        .matches
                        .get(&match_id)
                        .map(|m| m.current_tick())
                        .unwrap_or(0),
                    _ => 0,
                };
                let pong = ServerMessage::Pong {
                    client_time_ms,
                    server_tick: tick,
                };
                let _ = self.send_to_conn(conn_id, &pong, None);
            }
            ClientMessage::Pong { .. } => {}
            ClientMessage::SetSpectatorView { team_id } => {
                let Some(ConnMembership::InMatch {
                    match_id,
                    role: MatchConnRole::Spectator,
                }) = self.connections.get(&conn_id).map(|c| c.membership)
                else {
                    self.send_error(
                        conn_id,
                        ErrorCode::Unauthorized,
                        "only spectators may switch spectator view",
                    );
                    return;
                };
                let Some(m) = self.matches.get_mut(&match_id) else {
                    return;
                };
                let valid = team_id == OMNISCIENT_TEAM || team_id < m.lobby.team_count;
                if !valid {
                    self.send_error(conn_id, ErrorCode::InvalidCommand, "invalid spectator team");
                    return;
                }
                let started = m.match_started;
                if let Some(spec) = m.spectators.iter_mut().find(|s| s.conn_id == Some(conn_id)) {
                    spec.view_team = team_id;
                    spec.encoder.set_viewer_team(team_id);
                    spec.needs_baseline = true;
                }
                if started {
                    self.send_single_spectator_baseline(match_id, conn_id);
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Multi-Match Host/Join JSON Lobby Protocol (`0x0B` / `0x8A`)
    // -----------------------------------------------------------------------

    fn handle_lobby_json(&mut self, conn_id: u64, raw_json: &str) {
        let parsed = match ClientLobbyMsg::from_json(raw_json) {
            Ok(m) => m,
            Err(err) => {
                self.send_lobby_error(
                    conn_id,
                    "invalid_request",
                    &format!("malformed lobby json: {err}"),
                );
                return;
            }
        };

        match parsed {
            ClientLobbyMsg::ListLobbies => {
                let msg = ServerMessage::lobby_json(&self.build_lobby_list_msg());
                let _ = self.send_to_conn(conn_id, &msg, None);
            }
            ClientLobbyMsg::CreateMatch {
                match_name,
                max_players,
                commander_name,
                map_seed,
                team_count,
                map_type,
                map_size,
                ai_difficulty,
            } => {
                self.handle_json_create_match(
                    conn_id,
                    match_name,
                    max_players,
                    commander_name,
                    map_seed,
                    team_count,
                    map_type,
                    map_size,
                    ai_difficulty,
                );
            }
            ClientLobbyMsg::JoinLobby {
                match_id,
                commander_name,
            } => {
                self.handle_json_join_lobby(conn_id, match_id, commander_name);
            }
            ClientLobbyMsg::LeaveLobby => {
                self.handle_json_leave_lobby(conn_id, true);
            }
            ClientLobbyMsg::UpdateLobbySettings {
                map_seed,
                team_count,
                map_type,
                map_size,
                match_name,
                ai_difficulty,
            } => {
                self.handle_json_update_settings(
                    conn_id,
                    map_seed,
                    team_count,
                    map_type,
                    map_size,
                    match_name,
                    ai_difficulty,
                );
            }
            ClientLobbyMsg::AssignSlot {
                slot_index,
                occupant,
            } => {
                self.handle_json_assign_slot(conn_id, slot_index, occupant);
            }
            ClientLobbyMsg::TakeSlot { slot_index } => {
                self.handle_json_take_slot(conn_id, slot_index);
            }
            ClientLobbyMsg::Spectate => {
                self.handle_json_spectate(conn_id);
            }
            ClientLobbyMsg::StartMatch => {
                self.handle_json_start_match(conn_id);
            }
            ClientLobbyMsg::RejoinMatch {
                match_id,
                reconnect_token,
                commander_name,
            } => {
                self.handle_json_rejoin_match(conn_id, match_id, reconnect_token, commander_name);
            }
        }
    }

    fn reap_expired_empty_matches(&mut self) -> bool {
        let grace = self.config.empty_match_grace;
        let expired_empty: Vec<u32> = self
            .matches
            .iter()
            .filter(|(_, m)| {
                let ended_legacy = m.is_legacy && m.match_ended;
                let abandoned = (m.match_started || m.is_legacy)
                    && !m.match_ended
                    && !m.has_any_connected_human();
                (ended_legacy || abandoned)
                    && m.empty_since.is_some_and(|since| since.elapsed() >= grace)
            })
            .map(|(&id, _)| id)
            .collect();
        if expired_empty.is_empty() {
            return false;
        }
        for match_id in expired_empty {
            self.release_and_remove_match(match_id);
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_json_create_match(
        &mut self,
        conn_id: u64,
        match_name: String,
        max_players: u8,
        commander_name: String,
        map_seed: Option<u64>,
        team_count: Option<u8>,
        map_type: Option<String>,
        map_size: Option<String>,
        ai_difficulty: Option<u8>,
    ) {
        // If already in a running match, reject; if in an open lobby, leave it cleanly first
        if let Some(ConnMembership::InMatch { match_id, .. }) =
            self.connections.get(&conn_id).map(|c| c.membership)
        {
            if self.matches.get(&match_id).is_some_and(|m| m.match_started) {
                self.send_lobby_error(conn_id, "invalid_request", "already in an active match");
                return;
            }
            self.handle_json_leave_lobby(conn_id, false);
        }

        // Reap any empty matches whose grace window has already elapsed before checking max_matches
        let reaped = self.reap_expired_empty_matches();

        let max_matches = self.config.max_matches.max(1) as usize;
        if self.matches.len() >= max_matches {
            if reaped {
                self.broadcast_lobby_list_to_directory();
            }
            self.send_lobby_error(
                conn_id,
                "server_full",
                &format!(
                    "Server has reached maximum concurrent matches ({})",
                    self.config.max_matches.max(1)
                ),
            );
            return;
        }

        let match_id = self.next_match_id;
        self.next_match_id = self.next_match_id.wrapping_add(1).max(1);

        let clean_match_name = sanitize_name(&match_name, "Ochre Skirmish", 48);
        let clean_cmdr = sanitize_name(&commander_name, "Commander", 32);
        let clamped_players = max_players.clamp(2, MAX_PLAYERS);
        let clamped_teams = team_count
            .unwrap_or(2)
            .clamp(2, clamped_players.min(rts_sim::MAX_TEAMS as u8));
        let resolved_seed =
            map_seed.unwrap_or_else(|| (self.token_rng.next_u64() % 999_999_999) + 1);
        let resolved_map = normalize_map_type(map_type.as_deref());
        let default_size = default_map_size_for_players(clamped_players);
        let resolved_size = normalize_map_size(map_size.as_deref(), default_size);
        let resolved_difficulty = ai_difficulty
            .unwrap_or(self.config.default_lobby.ai_difficulty)
            .min(3);

        let m = MatchInstance::new_json_lobby(
            match_id,
            clean_match_name,
            conn_id,
            clean_cmdr,
            clamped_players,
            clamped_teams,
            resolved_seed,
            resolved_map,
            resolved_size,
            resolved_difficulty,
            &self.config.default_lobby,
        );
        self.worlds
            .write()
            .expect("worlds rwlock")
            .insert(match_id, Arc::clone(&m.world));
        self.matches.insert(match_id, m);

        if let Some(conn) = self.connections.get_mut(&conn_id) {
            conn.membership = ConnMembership::InMatch {
                match_id,
                role: MatchConnRole::LobbyMember,
            };
        }

        self.update_connection_counts();
        self.broadcast_lobby_detail(match_id);
        self.broadcast_lobby_list_to_directory();
    }

    fn handle_json_join_lobby(&mut self, conn_id: u64, match_id: u32, commander_name: String) {
        if let Some(ConnMembership::InMatch {
            match_id: cur_id, ..
        }) = self.connections.get(&conn_id).map(|c| c.membership)
        {
            if cur_id == match_id {
                self.broadcast_lobby_detail(match_id);
                return;
            }
            if self.matches.get(&cur_id).is_some_and(|m| m.match_started) {
                self.send_lobby_error(conn_id, "invalid_request", "already in an active match");
                return;
            }
            self.handle_json_leave_lobby(conn_id, false);
        }

        let Some(m) = self.matches.get_mut(&match_id) else {
            self.send_lobby_error(conn_id, "not_found", "match not found");
            return;
        };
        if m.is_legacy {
            self.send_lobby_error(conn_id, "not_found", "match not found");
            return;
        }
        if m.match_started {
            self.send_lobby_error(conn_id, "already_started", "match has already started");
            return;
        }

        let fallback = format!("Commander {conn_id}");
        let name = sanitize_name(&commander_name, &fallback, 32);

        // Auto-assign: first unoccupied slot, else first bot slot, else spectators
        let max_spectators = self.config.max_spectators as usize;
        let target_slot = m
            .lobby_slots
            .iter()
            .position(|s| matches!(s.occupant, SlotOccupantState::Unoccupied))
            .or_else(|| {
                m.lobby_slots
                    .iter()
                    .position(|s| matches!(s.occupant, SlotOccupantState::Bot { .. }))
            });

        if let Some(idx) = target_slot {
            m.lobby_slots[idx].occupant = SlotOccupantState::Human {
                client_id: conn_id,
                name: name.clone(),
            };
        } else if m.lobby_spectators.len() >= max_spectators {
            self.send_spectators_full(conn_id);
            return;
        } else {
            m.lobby_spectators.push(conn_id);
        }
        m.lobby_humans.insert(conn_id, name);

        if let Some(conn) = self.connections.get_mut(&conn_id) {
            conn.membership = ConnMembership::InMatch {
                match_id,
                role: MatchConnRole::LobbyMember,
            };
        }

        self.update_connection_counts();
        self.broadcast_lobby_detail(match_id);
        self.broadcast_lobby_list_to_directory();
    }

    fn handle_json_leave_lobby(&mut self, conn_id: u64, notify_client: bool) {
        let Some(ConnMembership::InMatch { match_id, .. }) =
            self.connections.get(&conn_id).map(|c| c.membership)
        else {
            return;
        };
        let Some(m) = self.matches.get_mut(&match_id) else {
            if let Some(conn) = self.connections.get_mut(&conn_id) {
                conn.membership = ConnMembership::Directory;
            }
            return;
        };
        if m.is_legacy || m.match_started {
            if notify_client {
                self.send_lobby_error(
                    conn_id,
                    "invalid_request",
                    "cannot leave lobby after match start",
                );
            }
            return;
        }

        if let Some(slot_idx) = m.find_human_slot(conn_id) {
            m.lobby_slots[slot_idx].occupant = SlotOccupantState::Unoccupied;
        }
        m.lobby_spectators.retain(|&c| c != conn_id);
        m.lobby_humans.remove(&conn_id);

        if let Some(conn) = self.connections.get_mut(&conn_id) {
            conn.membership = ConnMembership::Directory;
        }

        let should_remove = m.lobby_humans.is_empty();
        if !should_remove && m.host_client_id == Some(conn_id) {
            m.host_client_id = m.pick_next_host();
        }

        if should_remove {
            self.remove_match(match_id);
        } else {
            self.broadcast_lobby_detail(match_id);
            self.update_connection_counts();
        }

        if notify_client {
            let left = ServerMessage::lobby_json(&ServerLobbyMsg::LobbyLeft {
                match_id,
                reason: "left".to_string(),
            });
            let _ = self.send_to_conn(conn_id, &left, None);
        }
        self.broadcast_lobby_list_to_directory();
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_json_update_settings(
        &mut self,
        conn_id: u64,
        map_seed: Option<u64>,
        team_count: Option<u8>,
        map_type: Option<String>,
        map_size: Option<String>,
        match_name: Option<String>,
        ai_difficulty: Option<u8>,
    ) {
        let Some(match_id) = self.require_open_lobby_host(conn_id) else {
            return;
        };
        let Some(m) = self.matches.get_mut(&match_id) else {
            return;
        };

        if let Some(seed) = map_seed {
            m.lobby.map_seed = seed;
        }
        if let Some(tc) = team_count {
            let max_p = m.lobby_slots.len() as u8;
            m.lobby.team_count = tc.clamp(2, max_p.min(rts_sim::MAX_TEAMS as u8));
            m.recompute_slot_teams();
        }
        if let Some(mt) = map_type {
            m.map_type = normalize_map_type(Some(&mt));
        }
        if let Some(ms) = map_size {
            let normalized = normalize_map_size(Some(&ms), &m.map_size);
            let (mw, mh) = map_size_dimensions(&normalized);
            m.map_size = normalized;
            m.lobby.map_width = mw;
            m.lobby.map_height = mh;
        }
        if let Some(name) = match_name {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                m.match_name = trimmed.chars().take(48).collect();
            }
        }
        if let Some(diff) = ai_difficulty {
            m.lobby.ai_difficulty = diff.min(3);
        }

        self.broadcast_lobby_detail(match_id);
        self.broadcast_lobby_list_to_directory();
    }

    fn handle_json_assign_slot(
        &mut self,
        conn_id: u64,
        slot_index: u8,
        occupant: SlotAssignTarget,
    ) {
        let max_spectators = self.config.max_spectators as usize;
        let Some(match_id) = self.require_open_lobby_host(conn_id) else {
            return;
        };
        let Some(m) = self.matches.get_mut(&match_id) else {
            return;
        };
        let idx = slot_index as usize;
        if idx >= m.lobby_slots.len() {
            self.send_lobby_error(conn_id, "invalid_slot", "slot_index out of range");
            return;
        }

        // Giving a player's slot to a bot, or emptying it, turns that player into a spectator.
        let displaces_player = !matches!(occupant, SlotAssignTarget::Human { .. })
            && matches!(m.lobby_slots[idx].occupant, SlotOccupantState::Human { .. });
        if displaces_player && m.lobby_spectators.len() >= max_spectators {
            self.send_spectators_full(conn_id);
            return;
        }

        match occupant {
            SlotAssignTarget::Human {
                client_id: target_cid,
            } => {
                let Some(target_name) = m.lobby_humans.get(&target_cid).cloned() else {
                    self.send_lobby_error(
                        conn_id,
                        "invalid_request",
                        "selected human player is not connected to this lobby",
                    );
                    return;
                };
                if let Some(old_idx) = m.find_human_slot(target_cid) {
                    if old_idx != idx {
                        // CRITICAL: Swap the two slots cleanly!
                        let prev_target = std::mem::replace(
                            &mut m.lobby_slots[idx].occupant,
                            SlotOccupantState::Unoccupied,
                        );
                        let moved_human =
                            std::mem::replace(&mut m.lobby_slots[old_idx].occupant, prev_target);
                        m.lobby_slots[idx].occupant = moved_human;
                    }
                } else {
                    // Moving from spectators into slot `idx`
                    m.lobby_spectators.retain(|&c| c != target_cid);
                    let prev = std::mem::replace(
                        &mut m.lobby_slots[idx].occupant,
                        SlotOccupantState::Human {
                            client_id: target_cid,
                            name: target_name,
                        },
                    );
                    if let SlotOccupantState::Human {
                        client_id: displaced_cid,
                        ..
                    } = prev
                    {
                        if !m.lobby_spectators.contains(&displaced_cid) {
                            m.lobby_spectators.push(displaced_cid);
                        }
                    }
                }
            }
            SlotAssignTarget::Bot { profile } => {
                let resolved = BotProfile::from_id(profile.trim()).unwrap_or(BotProfile::NeonHigh);
                let prev = std::mem::replace(
                    &mut m.lobby_slots[idx].occupant,
                    SlotOccupantState::Bot { profile: resolved },
                );
                if let SlotOccupantState::Human {
                    client_id: displaced_cid,
                    ..
                } = prev
                {
                    if !m.lobby_spectators.contains(&displaced_cid) {
                        m.lobby_spectators.push(displaced_cid);
                    }
                }
            }
            SlotAssignTarget::Unoccupied => {
                let prev = std::mem::replace(
                    &mut m.lobby_slots[idx].occupant,
                    SlotOccupantState::Unoccupied,
                );
                if let SlotOccupantState::Human {
                    client_id: displaced_cid,
                    ..
                } = prev
                {
                    if !m.lobby_spectators.contains(&displaced_cid) {
                        m.lobby_spectators.push(displaced_cid);
                    }
                }
            }
        }

        self.broadcast_lobby_detail(match_id);
    }

    fn handle_json_take_slot(&mut self, conn_id: u64, slot_index: u8) {
        let Some(match_id) = self.require_open_lobby_member(conn_id) else {
            return;
        };
        let Some(m) = self.matches.get_mut(&match_id) else {
            return;
        };
        let idx = slot_index as usize;
        if idx >= m.lobby_slots.len() {
            self.send_lobby_error(conn_id, "invalid_slot", "slot_index out of range");
            return;
        }
        match &m.lobby_slots[idx].occupant {
            SlotOccupantState::Human { client_id, .. } if *client_id == conn_id => {
                return;
            }
            SlotOccupantState::Human { .. } => {
                self.send_lobby_error(
                    conn_id,
                    "slot_taken",
                    "cannot take a slot occupied by another human player",
                );
                return;
            }
            SlotOccupantState::Unoccupied | SlotOccupantState::Bot { .. } => {}
        }

        if let Some(old_idx) = m.find_human_slot(conn_id) {
            let target_occ = std::mem::replace(
                &mut m.lobby_slots[idx].occupant,
                SlotOccupantState::Unoccupied,
            );
            let me = std::mem::replace(&mut m.lobby_slots[old_idx].occupant, target_occ);
            m.lobby_slots[idx].occupant = me;
        } else {
            let name = m
                .lobby_humans
                .get(&conn_id)
                .cloned()
                .unwrap_or_else(|| format!("Commander {conn_id}"));
            m.lobby_spectators.retain(|&c| c != conn_id);
            m.lobby_slots[idx].occupant = SlotOccupantState::Human {
                client_id: conn_id,
                name,
            };
        }

        self.broadcast_lobby_detail(match_id);
    }

    fn handle_json_spectate(&mut self, conn_id: u64) {
        let max_spectators = self.config.max_spectators as usize;
        let Some(match_id) = self.require_open_lobby_member(conn_id) else {
            return;
        };
        let Some(m) = self.matches.get_mut(&match_id) else {
            return;
        };
        if m.lobby_spectators.contains(&conn_id) {
            return;
        }
        if m.lobby_spectators.len() >= max_spectators {
            self.send_spectators_full(conn_id);
            return;
        }
        if let Some(old_idx) = m.find_human_slot(conn_id) {
            m.lobby_slots[old_idx].occupant = SlotOccupantState::Unoccupied;
        }
        m.lobby_spectators.push(conn_id);
        self.broadcast_lobby_detail(match_id);
    }

    fn handle_json_start_match(&mut self, conn_id: u64) {
        let Some(match_id) = self.require_open_lobby_host(conn_id) else {
            return;
        };

        // Gather non-unoccupied slots and validate >= 2 players across >= 2 teams
        let (occupied_entries, spectators_list, lobby_cfg, map_type) = {
            let Some(m) = self.matches.get(&match_id) else {
                return;
            };
            let occupied: Vec<LobbySlotEntry> = m
                .lobby_slots
                .iter()
                .filter(|s| !matches!(s.occupant, SlotOccupantState::Unoccupied))
                .cloned()
                .collect();
            let distinct_teams: BTreeSet<u8> = occupied.iter().map(|s| s.team_id).collect();
            if occupied.len() < 2 || distinct_teams.len() < 2 {
                self.send_lobby_error(
                    conn_id,
                    "cannot_start",
                    "Need at least 2 occupied slots on at least 2 different teams to start",
                );
                return;
            }
            let specs: Vec<(u64, String)> = m
                .lobby_spectators
                .iter()
                .filter_map(|&cid| m.lobby_humans.get(&cid).map(|n| (cid, n.clone())))
                .collect();
            (occupied, specs, m.lobby.clone(), m.map_type.clone())
        };

        // Allocate reconnect tokens upfront for all occupied slots AND spectators
        let mut tokens = Vec::with_capacity(occupied_entries.len());
        for _ in 0..occupied_entries.len() {
            tokens.push(self.alloc_token());
        }
        let mut spec_tokens = Vec::with_capacity(spectators_list.len());
        for _ in 0..spectators_list.len() {
            spec_tokens.push(self.alloc_token());
        }

        // Build active PlayerSessions & SpectatorSessions omitting all Unoccupied slots
        let mut players = Vec::with_capacity(occupied_entries.len());
        let mut conn_role_updates: Vec<(u64, MatchConnRole)> = Vec::new();
        for (i, entry) in occupied_entries.into_iter().enumerate() {
            let pid = i as u8;
            let tid = entry.team_id;
            let tok = tokens[i];
            match entry.occupant {
                SlotOccupantState::Human { client_id, name } => {
                    conn_role_updates.push((client_id, MatchConnRole::Player(pid)));
                    players.push(PlayerSession {
                        player_id: pid,
                        team_id: tid,
                        name,
                        is_ai: false,
                        bot_profile: None,
                        reconnect_token: tok,
                        conn_id: Some(client_id),
                        encoder: ClientDeltaEncoder::new(pid, tid),
                        needs_baseline: true,
                    });
                }
                SlotOccupantState::Bot { profile } => {
                    players.push(PlayerSession {
                        player_id: pid,
                        team_id: tid,
                        name: format!("{} ({})", profile.display_name(), pid + 1),
                        is_ai: true,
                        bot_profile: Some(profile),
                        reconnect_token: tok,
                        conn_id: None,
                        encoder: ClientDeltaEncoder::new(pid, tid),
                        needs_baseline: false,
                    });
                }
                SlotOccupantState::Unoccupied => unreachable!(),
            }
        }

        let mut spectators = Vec::with_capacity(spectators_list.len());
        for ((cid, name), spec_tok) in spectators_list.into_iter().zip(spec_tokens) {
            conn_role_updates.push((cid, MatchConnRole::Spectator));
            spectators.push(SpectatorSession {
                conn_id: Some(cid),
                name,
                view_team: OMNISCIENT_TEAM,
                reconnect_token: spec_tok,
                encoder: ClientDeltaEncoder::new(NO_PLAYER, OMNISCIENT_TEAM),
                needs_baseline: true,
            });
        }

        for (cid, role) in conn_role_updates {
            if let Some(conn) = self.connections.get_mut(&cid) {
                conn.membership = ConnMembership::InMatch { match_id, role };
            }
        }

        let difficulty = BotDifficulty::from_u8(lobby_cfg.ai_difficulty.min(3));
        let biome = map_type_to_biome(&map_type);

        if let Some(m) = self.matches.get_mut(&match_id) {
            m.players = players;
            m.spectators = spectators;
        }
        self.finalize_match_start(match_id, difficulty, biome);
        self.broadcast_lobby_list_to_directory();
    }

    fn handle_json_rejoin_match(
        &mut self,
        conn_id: u64,
        match_id: u32,
        reconnect_token_str: String,
        _commander_name: Option<String>,
    ) {
        let Ok(token) = reconnect_token_str.trim().parse::<u64>() else {
            self.send_lobby_error(conn_id, "rejoin_failed", "invalid reconnect token");
            return;
        };
        if token == 0 {
            self.send_lobby_error(conn_id, "rejoin_failed", "invalid reconnect token");
            return;
        }

        // Reject if caller is already actively connected to a running match
        let leave_open_lobby = match self.connections.get(&conn_id).map(|c| c.membership) {
            Some(ConnMembership::InMatch {
                match_id: cur_id, ..
            }) => {
                if self.matches.get(&cur_id).is_some_and(|m| m.match_started) {
                    self.send_lobby_error(
                        conn_id,
                        "rejoin_failed",
                        "already connected to an active match",
                    );
                    return;
                }
                true
            }
            _ => false,
        };

        enum RejoinTarget {
            Player(usize),
            Spectator(usize),
        }

        let target = {
            let Some(m) = self.matches.get(&match_id) else {
                self.send_lobby_error(
                    conn_id,
                    "rejoin_failed",
                    "match no longer exists or has expired",
                );
                return;
            };
            if !m.match_started {
                self.send_lobby_error(conn_id, "rejoin_failed", "match has not started yet");
                return;
            }
            if m.match_ended {
                self.send_lobby_error(conn_id, "rejoin_failed", "match has already ended");
                return;
            }
            if let Some(idx) = m
                .players
                .iter()
                .position(|p| !p.is_ai && p.reconnect_token == token)
            {
                RejoinTarget::Player(idx)
            } else if let Some(idx) = m.spectators.iter().position(|s| s.reconnect_token == token) {
                RejoinTarget::Spectator(idx)
            } else {
                self.send_lobby_error(
                    conn_id,
                    "rejoin_failed",
                    "invalid reconnect token for this match",
                );
                return;
            }
        };

        // Only leave an open lobby AFTER validating the rejoin target & token
        if leave_open_lobby {
            self.handle_json_leave_lobby(conn_id, false);
        }

        let (old_conn, role, player_id_opt, session_msg, start_msg, is_legacy) = {
            let m = self.matches.get_mut(&match_id).expect("match exists");
            // Cancel any active empty-match grace timer immediately!
            m.empty_since = None;
            let is_legacy = m.is_legacy;
            match target {
                RejoinTarget::Player(idx) => {
                    let old_conn = m.players[idx].conn_id;
                    let pid = m.players[idx].player_id;
                    let tid = m.players[idx].team_id;
                    m.players[idx].conn_id = Some(conn_id);
                    m.players[idx].encoder.reset_for_reconnect();
                    m.players[idx].needs_baseline = true;
                    let session_msg = m.make_match_session_msg(pid, tid, false, token);
                    let start_msg = m.make_match_start_msg(pid, tid, false, token);
                    (
                        old_conn,
                        MatchConnRole::Player(pid),
                        Some(pid),
                        session_msg,
                        start_msg,
                        is_legacy,
                    )
                }
                RejoinTarget::Spectator(idx) => {
                    let old_conn = m.spectators[idx].conn_id;
                    let view_team = m.spectators[idx].view_team;
                    m.spectators[idx].conn_id = Some(conn_id);
                    m.spectators[idx].encoder.reset_for_reconnect();
                    m.spectators[idx].needs_baseline = true;
                    let session_msg = m.make_match_session_msg(NO_PLAYER, view_team, true, token);
                    let start_msg = m.make_match_start_msg(NO_PLAYER, view_team, true, token);
                    (
                        old_conn,
                        MatchConnRole::Spectator,
                        None,
                        session_msg,
                        start_msg,
                        is_legacy,
                    )
                }
            }
        };

        if let Some(old_id) = old_conn {
            if old_id != conn_id {
                self.supersede_conn(old_id);
            }
        }
        if let Some(conn) = self.connections.get_mut(&conn_id) {
            conn.membership = ConnMembership::InMatch { match_id, role };
        }
        self.metrics.lock().expect("metrics").reconnects_completed += 1;
        self.update_connection_counts();

        // Deliver exact rejoin sequence: 0x8A match_session -> 0x82 MatchStart -> 0x83 FullBaselineSnapshot
        let _ = self.send_to_conn(conn_id, &session_msg, player_id_opt);
        let _ = self.send_to_conn(conn_id, &start_msg, player_id_opt);
        match player_id_opt {
            Some(pid) => self.send_single_player_baseline(match_id, pid),
            None => self.send_single_spectator_baseline(match_id, conn_id),
        }

        if !is_legacy {
            self.broadcast_lobby_list_to_directory();
        }
    }

    fn require_open_lobby_member(&self, conn_id: u64) -> Option<u32> {
        let Some(ConnMembership::InMatch { match_id, .. }) =
            self.connections.get(&conn_id).map(|c| c.membership)
        else {
            self.send_lobby_error(conn_id, "not_found", "not currently in a lobby");
            return None;
        };
        let Some(m) = self.matches.get(&match_id) else {
            self.send_lobby_error(conn_id, "not_found", "lobby no longer exists");
            return None;
        };
        if m.is_legacy || m.match_started {
            self.send_lobby_error(conn_id, "already_started", "match has already started");
            return None;
        }
        Some(match_id)
    }

    fn require_open_lobby_host(&self, conn_id: u64) -> Option<u32> {
        let match_id = self.require_open_lobby_member(conn_id)?;
        let m = self.matches.get(&match_id)?;
        if m.host_client_id != Some(conn_id) {
            self.send_lobby_error(
                conn_id,
                "not_host",
                "only the lobby host may perform this action",
            );
            return None;
        }
        Some(match_id)
    }

    fn build_lobby_list_msg(&self) -> ServerLobbyMsg {
        let lobbies: Vec<LobbySummary> = self
            .matches
            .values()
            .filter(|m| !m.is_legacy && !m.match_ended)
            .map(MatchInstance::summary)
            .collect();
        ServerLobbyMsg::LobbyList {
            max_matches: self.config.max_matches.max(1),
            active_matches: self.matches.len() as u32,
            lobbies,
        }
    }

    fn broadcast_lobby_list_to_directory(&self) {
        let msg = ServerMessage::lobby_json(&self.build_lobby_list_msg());
        let targets: Vec<u64> = self
            .connections
            .iter()
            .filter(|(_, c)| !c.is_legacy && c.membership == ConnMembership::Directory)
            .map(|(&cid, _)| cid)
            .collect();
        for cid in targets {
            let _ = self.send_to_conn(cid, &msg, None);
        }
    }

    fn broadcast_lobby_detail(&self, match_id: u32) {
        let Some(m) = self.matches.get(&match_id) else {
            return;
        };
        let member_ids: Vec<u64> = m.lobby_humans.keys().copied().collect();
        for cid in member_ids {
            let msg = ServerMessage::lobby_json(&m.detail_for(cid));
            let _ = self.send_to_conn(cid, &msg, None);
        }
    }

    fn send_spectators_full(&self, conn_id: u64) {
        self.send_lobby_error(conn_id, "lobby_full", "spectator slots full");
    }

    fn send_lobby_error(&self, conn_id: u64, code: &str, message: &str) {
        let msg = ServerMessage::lobby_json(&ServerLobbyMsg::LobbyError {
            code: code.to_string(),
            message: message.to_string(),
        });
        let _ = self.send_to_conn(conn_id, &msg, None);
    }

    // -----------------------------------------------------------------------
    // Legacy `0x01 JoinLobby` / `0x02 LobbyConfig` Flow (`rts-soak` & compat)
    // -----------------------------------------------------------------------

    fn handle_legacy_join(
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

        if let Some(ConnMembership::InMatch { match_id, .. }) =
            self.connections.get(&conn_id).map(|c| c.membership)
        {
            let in_open_lobby = self
                .matches
                .get(&match_id)
                .is_some_and(|m| !m.is_legacy && !m.match_started);
            if in_open_lobby {
                // Vacate the old seat first, or it stays occupied by a player who left.
                self.handle_json_leave_lobby(conn_id, false);
                self.broadcast_lobby_list_to_directory();
            } else if reconnect_token == 0 {
                self.send_error(conn_id, ErrorCode::InvalidCommand, "already in a match");
                return;
            }
        }

        if let Some(conn) = self.connections.get_mut(&conn_id) {
            conn.is_legacy = true;
        }

        // 1. Mid-match / lobby reconnect path (works across ALL active matches!)
        if reconnect_token != 0 {
            let found_player = self.matches.iter().find_map(|(&mid, m)| {
                if m.match_ended {
                    return None;
                }
                m.players
                    .iter()
                    .position(|p| p.reconnect_token == reconnect_token && !p.is_ai)
                    .map(|idx| (mid, idx))
            });
            let found_spec = if found_player.is_none() {
                self.matches.iter().find_map(|(&mid, m)| {
                    if m.match_ended {
                        return None;
                    }
                    m.spectators
                        .iter()
                        .position(|s| s.reconnect_token == reconnect_token)
                        .map(|idx| (mid, idx))
                })
            } else {
                None
            };

            if let Some((match_id, idx)) = found_player {
                let (old_conn, pid, started, is_legacy, session_msg, start_msg) = {
                    let m = self.matches.get_mut(&match_id).expect("match exists");
                    m.empty_since = None;
                    let old_conn = m.players[idx].conn_id;
                    let pid = m.players[idx].player_id;
                    let tid = m.players[idx].team_id;
                    m.players[idx].conn_id = Some(conn_id);
                    m.players[idx].encoder.reset_for_reconnect();
                    m.players[idx].needs_baseline = true;
                    let session_msg = if m.match_started && !m.is_legacy {
                        Some(m.make_match_session_msg(pid, tid, false, reconnect_token))
                    } else {
                        None
                    };
                    let start_msg = if m.match_started {
                        Some(m.make_match_start_msg(pid, tid, false, reconnect_token))
                    } else {
                        None
                    };
                    (
                        old_conn,
                        pid,
                        m.match_started,
                        m.is_legacy,
                        session_msg,
                        start_msg,
                    )
                };

                if let Some(old_id) = old_conn {
                    if old_id != conn_id {
                        self.supersede_conn(old_id);
                    }
                }
                if let Some(conn) = self.connections.get_mut(&conn_id) {
                    conn.membership = ConnMembership::InMatch {
                        match_id,
                        role: MatchConnRole::Player(pid),
                    };
                }
                self.metrics.lock().expect("metrics").reconnects_completed += 1;
                self.update_connection_counts();

                if started {
                    if let Some(msg) = session_msg {
                        let _ = self.send_to_conn(conn_id, &msg, Some(pid));
                    }
                    if let Some(msg) = start_msg {
                        let _ = self.send_to_conn(conn_id, &msg, Some(pid));
                    }
                    self.send_single_player_baseline(match_id, pid);
                    if !is_legacy {
                        self.broadcast_lobby_list_to_directory();
                    }
                } else {
                    self.broadcast_legacy_lobby_state(match_id);
                }
                return;
            } else if let Some((match_id, idx)) = found_spec {
                let (old_conn, started, is_legacy, session_msg, start_msg) = {
                    let m = self.matches.get_mut(&match_id).expect("match exists");
                    m.empty_since = None;
                    let old_conn = m.spectators[idx].conn_id;
                    let view_team = m.spectators[idx].view_team;
                    m.spectators[idx].conn_id = Some(conn_id);
                    m.spectators[idx].encoder.reset_for_reconnect();
                    m.spectators[idx].needs_baseline = true;
                    let session_msg = if m.match_started && !m.is_legacy {
                        Some(m.make_match_session_msg(NO_PLAYER, view_team, true, reconnect_token))
                    } else {
                        None
                    };
                    let start_msg = if m.match_started {
                        Some(m.make_match_start_msg(NO_PLAYER, view_team, true, reconnect_token))
                    } else {
                        None
                    };
                    (
                        old_conn,
                        m.match_started,
                        m.is_legacy,
                        session_msg,
                        start_msg,
                    )
                };

                if let Some(old_id) = old_conn {
                    if old_id != conn_id {
                        self.supersede_conn(old_id);
                    }
                }
                if let Some(conn) = self.connections.get_mut(&conn_id) {
                    conn.membership = ConnMembership::InMatch {
                        match_id,
                        role: MatchConnRole::Spectator,
                    };
                }
                self.metrics.lock().expect("metrics").reconnects_completed += 1;
                self.update_connection_counts();

                if started {
                    if let Some(msg) = session_msg {
                        let _ = self.send_to_conn(conn_id, &msg, None);
                    }
                    if let Some(msg) = start_msg {
                        let _ = self.send_to_conn(conn_id, &msg, None);
                    }
                    self.send_single_spectator_baseline(match_id, conn_id);
                    if !is_legacy {
                        self.broadcast_lobby_list_to_directory();
                    }
                }
                return;
            } else {
                self.send_error(conn_id, ErrorCode::InvalidToken, "unknown reconnect token");
                return;
            }
        }

        // A finished match nobody is watching must not block the next one.
        if self
            .matches
            .get(&LEGACY_MATCH_ID)
            .is_some_and(|m| m.match_ended && !m.has_any_connected_human())
        {
            self.remove_match(LEGACY_MATCH_ID);
        }
        self.ensure_legacy_match();

        // 2. Spectator join (allowed in lobby OR mid-match)
        if role == ClientRole::Spectator {
            let max_specs = self.config.max_spectators as usize;
            let (started, start_msg) = {
                let m = self
                    .matches
                    .get_mut(&LEGACY_MATCH_ID)
                    .expect("legacy match");
                if m.connected_spectator_count() >= max_specs {
                    self.send_error(conn_id, ErrorCode::LobbyFull, "spectator slots full");
                    return;
                }
                let view_team = if preferred_team < m.lobby.team_count {
                    preferred_team
                } else {
                    OMNISCIENT_TEAM
                };
                let name = if player_name.trim().is_empty() {
                    format!("Spectator {}", m.connected_spectator_count() + 1)
                } else {
                    player_name
                };
                m.spectators.push(SpectatorSession {
                    conn_id: Some(conn_id),
                    name,
                    view_team,
                    reconnect_token: 0,
                    encoder: ClientDeltaEncoder::new(NO_PLAYER, view_team),
                    needs_baseline: true,
                });
                let start_msg = if m.match_started {
                    Some(m.make_match_start_msg(NO_PLAYER, view_team, true, 0))
                } else {
                    None
                };
                (m.match_started, start_msg)
            };

            if let Some(conn) = self.connections.get_mut(&conn_id) {
                conn.membership = ConnMembership::InMatch {
                    match_id: LEGACY_MATCH_ID,
                    role: MatchConnRole::Spectator,
                };
            }
            self.update_connection_counts();

            if started {
                if let Some(msg) = start_msg {
                    let _ = self.send_to_conn(conn_id, &msg, None);
                }
                self.send_single_spectator_baseline(LEGACY_MATCH_ID, conn_id);
            } else {
                self.broadcast_legacy_lobby_state(LEGACY_MATCH_ID);
            }
            return;
        }

        // 3. Fresh legacy player join
        {
            let m = self.matches.get(&LEGACY_MATCH_ID).expect("legacy match");
            if m.match_started {
                self.send_error(
                    conn_id,
                    ErrorCode::MatchAlreadyStarted,
                    "match already started; join as spectator or pass reconnect_token",
                );
                return;
            }
            let cap = m.lobby.max_players.clamp(2, MAX_PLAYERS) as usize;
            if m.players.len() >= cap {
                self.send_error(conn_id, ErrorCode::LobbyFull, "lobby is full");
                return;
            }
        }

        let token = self.alloc_token();
        let (player_id, should_auto_start) = {
            let m = self
                .matches
                .get_mut(&LEGACY_MATCH_ID)
                .expect("legacy match");
            let cap = m.lobby.max_players.clamp(2, MAX_PLAYERS) as usize;
            let player_id = m.players.len() as u8;
            let team_id = m.pick_team_for_legacy_join(preferred_team);
            let name = if player_name.trim().is_empty() {
                format!("Player {}", player_id + 1)
            } else {
                player_name
            };
            if m.legacy_host_player_id.is_none() {
                m.legacy_host_player_id = Some(player_id);
            }
            m.players.push(PlayerSession {
                player_id,
                team_id,
                name,
                is_ai: false,
                bot_profile: None,
                reconnect_token: token,
                conn_id: Some(conn_id),
                encoder: ClientDeltaEncoder::new(player_id, team_id),
                needs_baseline: true,
            });
            (
                player_id,
                self.config.auto_start_when_full && m.players.len() >= cap,
            )
        };

        if let Some(conn) = self.connections.get_mut(&conn_id) {
            conn.membership = ConnMembership::InMatch {
                match_id: LEGACY_MATCH_ID,
                role: MatchConnRole::Player(player_id),
            };
        }
        self.update_connection_counts();
        self.broadcast_legacy_lobby_state(LEGACY_MATCH_ID);

        if should_auto_start {
            self.start_legacy_match(LEGACY_MATCH_ID);
        }
    }

    fn handle_legacy_lobby_config(
        &mut self,
        conn_id: u64,
        mut cfg: LobbyConfigData,
        start_match: bool,
    ) {
        let Some(ConnMembership::InMatch {
            match_id,
            role: MatchConnRole::Player(pid),
        }) = self.connections.get(&conn_id).map(|c| c.membership)
        else {
            self.send_error(
                conn_id,
                ErrorCode::Unauthorized,
                "only lobby host may configure",
            );
            return;
        };
        let Some(m) = self.matches.get_mut(&match_id) else {
            return;
        };
        if m.match_started {
            self.send_error(
                conn_id,
                ErrorCode::MatchAlreadyStarted,
                "cannot change lobby config after match start",
            );
            return;
        }
        if m.legacy_host_player_id != Some(pid) {
            self.send_error(
                conn_id,
                ErrorCode::Unauthorized,
                "only lobby host may configure",
            );
            return;
        }

        cfg.team_count = cfg.team_count.clamp(2, rts_sim::MAX_TEAMS as u8);
        cfg.max_players = cfg.max_players.clamp(cfg.team_count, MAX_PLAYERS);
        cfg.map_width = cfg.map_width.clamp(64, 512);
        cfg.map_height = cfg.map_height.clamp(64, 512);
        cfg.ai_difficulty = cfg.ai_difficulty.min(3);
        let resolved_profile =
            BotProfile::from_id(cfg.ai_profile.trim()).unwrap_or(BotProfile::NeonHigh);
        cfg.ai_profile = resolved_profile.id().to_string();
        m.lobby = cfg;

        for p in &mut m.players {
            if p.team_id >= m.lobby.team_count {
                p.team_id %= m.lobby.team_count;
                p.encoder.set_viewer_team(p.team_id);
            }
        }

        self.broadcast_legacy_lobby_state(match_id);
        if start_match {
            self.start_legacy_match(match_id);
        }
    }

    fn start_legacy_match(&mut self, match_id: u32) {
        let (bot_profile, difficulty, needed_bots) = {
            let Some(m) = self.matches.get_mut(&match_id) else {
                return;
            };
            if m.match_started {
                return;
            }
            let team_count = m.lobby.team_count.clamp(2, rts_sim::MAX_TEAMS as u8);
            let max_players = m.lobby.max_players.clamp(team_count, MAX_PLAYERS);
            let bot_profile =
                BotProfile::from_id(m.lobby.ai_profile.trim()).unwrap_or(BotProfile::NeonHigh);
            m.lobby.ai_profile = bot_profile.id().to_string();
            m.lobby.ai_difficulty = m.lobby.ai_difficulty.min(3);

            let target_count = if m.lobby.ai_backfill {
                max_players as usize
            } else {
                m.players.len().max(2)
            };
            let needed = target_count.saturating_sub(m.players.len());
            let difficulty = BotDifficulty::from_u8(m.lobby.ai_difficulty);
            (bot_profile, difficulty, needed)
        };

        let mut tokens = Vec::with_capacity(needed_bots);
        for _ in 0..needed_bots {
            tokens.push(self.alloc_token());
        }

        if let Some(m) = self.matches.get_mut(&match_id) {
            for token in tokens {
                let pid = m.players.len() as u8;
                let tid = if m.players.len() == 1 && !m.lobby.ai_backfill {
                    if m.players[0].team_id == 0 {
                        1
                    } else {
                        0
                    }
                } else {
                    m.pick_team_for_legacy_join(AUTO_TEAM)
                };
                m.players.push(PlayerSession {
                    player_id: pid,
                    team_id: tid,
                    name: format!("{} ({})", bot_profile.display_name(), pid + 1),
                    is_ai: true,
                    bot_profile: Some(bot_profile),
                    reconnect_token: token,
                    conn_id: None,
                    encoder: ClientDeltaEncoder::new(pid, tid),
                    needs_baseline: false,
                });
            }
        }

        self.finalize_match_start(match_id, difficulty, MapBiome::TemperateTown);
    }

    // -----------------------------------------------------------------------
    // Shared Authoritative Match Startup, Simulation Ticking & Snapshots
    // -----------------------------------------------------------------------

    fn finalize_match_start(&mut self, match_id: u32, difficulty: BotDifficulty, biome: MapBiome) {
        let record_replay = self.config.record_replay;
        let keyframe_interval = self.config.replay_keyframe_interval.max(1);
        let cp_interval = self.effective_checkpoint_interval();

        let (extracted, player_targets, spec_targets, active_bot_profiles) = {
            let Some(m) = self.matches.get_mut(&match_id) else {
                return;
            };
            if m.match_started {
                return;
            }
            let team_count = m.lobby.team_count.clamp(2, rts_sim::MAX_TEAMS as u8);

            let slots: Vec<MatchSlotSpec> = m
                .players
                .iter()
                .map(|p| MatchSlotSpec {
                    player_id: p.player_id,
                    team_id: p.team_id,
                    is_ai: p.is_ai,
                    name: p.name.clone(),
                })
                .collect();

            let new_world = create_match_world_with_biome(&m.lobby, &slots, biome);
            let team_ids: Vec<u8> = (0..team_count).collect();
            let extracted = extract_tick_data(&new_world, &team_ids);

            m.bots = m
                .players
                .iter()
                .filter(|p| p.is_ai)
                .map(|p| {
                    let prof = p.bot_profile.unwrap_or(BotProfile::NeonHigh);
                    prof.instantiate(p.player_id, p.team_id, difficulty)
                })
                .collect();

            let active_bot_profiles: Vec<(u8, u8, String)> = m
                .bots
                .iter()
                .map(|b| (b.player_id, b.team_id, b.profile.id().to_string()))
                .collect();

            if record_replay {
                let header = ReplayHeader {
                    protocol_version: PROTOCOL_VERSION,
                    map_seed: m.lobby.map_seed,
                    map_width: new_world.terrain.width as u16,
                    map_height: new_world.terrain.height as u16,
                    tick_hz: DEFAULT_TICK_HZ,
                    keyframe_interval,
                    roster: m.build_roster(),
                };
                let mut rec = ReplayRecorder::new(header);
                rec.record_tick(&extracted.omniscient);
                if cp_interval > 0 {
                    if let Ok(cp_bytes) = new_world.to_checkpoint_bytes() {
                        rec.record_checkpoint(new_world.tick, &cp_bytes);
                    }
                }
                m.replay = Some(rec);
            }

            *m.world.write().expect("world rwlock") = Some(new_world);
            m.match_started = true;

            let player_targets: Vec<(u8, u8, u64, Option<ServerMessage>, ServerMessage)> = m
                .players
                .iter()
                .filter_map(|p| {
                    p.conn_id.map(|cid| {
                        let session_msg = if !m.is_legacy {
                            Some(m.make_match_session_msg(
                                p.player_id,
                                p.team_id,
                                false,
                                p.reconnect_token,
                            ))
                        } else {
                            None
                        };
                        let start_msg = m.make_match_start_msg(
                            p.player_id,
                            p.team_id,
                            false,
                            p.reconnect_token,
                        );
                        (p.player_id, p.team_id, cid, session_msg, start_msg)
                    })
                })
                .collect();

            let spec_targets: Vec<(u64, u8, Option<ServerMessage>, ServerMessage)> = m
                .spectators
                .iter()
                .filter_map(|s| {
                    s.conn_id.map(|cid| {
                        let session_msg = if !m.is_legacy {
                            Some(m.make_match_session_msg(
                                NO_PLAYER,
                                s.view_team,
                                true,
                                s.reconnect_token,
                            ))
                        } else {
                            None
                        };
                        let start_msg =
                            m.make_match_start_msg(NO_PLAYER, s.view_team, true, s.reconnect_token);
                        (cid, s.view_team, session_msg, start_msg)
                    })
                })
                .collect();

            (extracted, player_targets, spec_targets, active_bot_profiles)
        };

        {
            let mut metrics = self.metrics.lock().expect("metrics");
            metrics.match_started = true;
            metrics.active_bot_profiles = active_bot_profiles;
        }
        self.update_connection_counts();

        for (pid, tid, cid, session_msg, start_msg) in player_targets {
            if let Some(smsg) = session_msg {
                let _ = self.send_to_conn(cid, &smsg, Some(pid));
            }
            let _ = self.send_to_conn(cid, &start_msg, Some(pid));
            let fow = extracted
                .team_fow
                .get(&tid)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let base_msg = self.matches.get_mut(&match_id).and_then(|m| {
                m.players
                    .iter_mut()
                    .find(|p| p.player_id == pid)
                    .map(|slot| {
                        let base = slot.encoder.build_baseline(&extracted.omniscient, fow);
                        slot.needs_baseline = false;
                        ServerMessage::FullBaselineSnapshot(Box::new(base))
                    })
            });
            if let Some(msg) = base_msg {
                if !self.send_to_conn(cid, &msg, Some(pid)) {
                    if let Some(m) = self.matches.get_mut(&match_id) {
                        if let Some(slot) = m.players.iter_mut().find(|p| p.player_id == pid) {
                            slot.needs_baseline = true;
                        }
                    }
                }
            }
        }

        for (cid, view_team, session_msg, start_msg) in spec_targets {
            if let Some(smsg) = session_msg {
                let _ = self.send_to_conn(cid, &smsg, None);
            }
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
            let base_msg = self.matches.get_mut(&match_id).and_then(|m| {
                m.spectators
                    .iter_mut()
                    .find(|s| s.conn_id == Some(cid))
                    .map(|spec| {
                        let base = spec.encoder.build_baseline(&extracted.omniscient, fow);
                        spec.needs_baseline = false;
                        ServerMessage::FullBaselineSnapshot(Box::new(base))
                    })
            });
            if let Some(msg) = base_msg {
                if !self.send_to_conn(cid, &msg, None) {
                    if let Some(m) = self.matches.get_mut(&match_id) {
                        if let Some(spec) = m.spectators.iter_mut().find(|s| s.conn_id == Some(cid))
                        {
                            spec.needs_baseline = true;
                        }
                    }
                }
            }
        }
    }

    fn step_all_active_matches(&mut self) {
        // Reclaim any empty active non-legacy matches whose grace window has elapsed
        let mut dir_dirty = self.reap_expired_empty_matches();

        let active_ids: Vec<u32> = self
            .matches
            .iter()
            .filter(|(_, m)| m.match_started && !m.match_ended)
            .map(|(&id, _)| id)
            .collect();

        let mut ended_non_legacy = Vec::new();
        for match_id in active_ids {
            if self.step_match_tick(match_id) {
                ended_non_legacy.push(match_id);
            }
        }

        if !ended_non_legacy.is_empty() {
            for match_id in ended_non_legacy {
                self.release_and_remove_match(match_id);
            }
            dir_dirty = true;
        }

        if dir_dirty {
            self.broadcast_lobby_list_to_directory();
        }
    }

    /// Steps one active match by one simulation tick. Returns `true` if a non-legacy match ended
    /// and its slot should be reclaimed immediately.
    fn step_match_tick(&mut self, match_id: u32) -> bool {
        let tick_limit = self.config.tick_limit;
        let cp_interval = self.effective_checkpoint_interval();
        let tick_start = Instant::now();

        let (executed_cmds, match_end, tick_num, is_legacy, outbound_frames, bot_map_pings) = {
            let Some(m) = self.matches.get_mut(&match_id) else {
                return false;
            };
            let queued = std::mem::take(&mut m.pending_commands);

            // Extract FoW grids ONLY for teams that actually have a connected human player
            // or team-scoped spectator (avoids 32x 147 KB extractions when bots dominate).
            let mut active_team_mask = 0u32;
            let mut active_teams = Vec::new();
            for p in &m.players {
                if p.conn_id.is_some() && p.team_id < 32 {
                    let bit = 1u32 << p.team_id;
                    if (active_team_mask & bit) == 0 {
                        active_team_mask |= bit;
                        active_teams.push(p.team_id);
                    }
                }
            }
            for s in &m.spectators {
                if s.conn_id.is_some() && s.view_team < 32 {
                    let bit = 1u32 << s.view_team;
                    if (active_team_mask & bit) == 0 {
                        active_team_mask |= bit;
                        active_teams.push(s.view_team);
                    }
                }
            }

            // Double-buffer per-team FoW grids so `extract_tick_data_into` reuses existing
            // 147 KB `Vec<u8>` allocations with zero per-tick FoW heap churn!
            std::mem::swap(&mut m.fow_prev, &mut m.fow_curr);
            m.fow_prev_teams = m.fow_curr_teams;
            m.fow_curr_teams = active_team_mask;
            let prev_fow_tick = m.fow_prev_tick;

            let (executed_cmds, omniscient, match_end, bot_map_pings) = {
                let mut guard = m.world.write().expect("world rwlock");
                let Some(world) = guard.as_mut() else {
                    return false;
                };

                let mut executed = 0u64;

                for q in &queued {
                    apply_net_command(world, q.player_id, q.flags, &q.command);
                    executed += 1;
                    if let Some(rec) = m.replay.as_mut() {
                        rec.record_command(world.tick, q.player_id, q.flags, &q.command);
                    }
                }

                for bot in &mut m.bots {
                    let bot_cmds = bot.think_player_commands(world);
                    for cmd in bot_cmds {
                        if let Some(rec) = m.replay.as_mut() {
                            for (flags, ncmd) in NetCommand::from_player_command(&cmd) {
                                rec.record_command(world.tick, bot.player_id, flags, &ncmd);
                            }
                        }
                        world.apply_player_command(cmd);
                        executed += 1;
                    }
                }

                world.step();

                // Drain bot-emitted map pings from `world.fx_map_pings` so human teammates (and
                // omniscient/matching-team spectators) receive `ServerMessage::TeamPingBroadcast`.
                // Human-emitted pings are skipped here because `ClientMessage::TeamPing` already
                // broadcast them immediately upon receipt.
                let mut bot_pings: Vec<(u8, ServerMessage)> = Vec::new();
                for ev in world.fx_map_pings.drain(..) {
                    let is_ai_sender = m
                        .players
                        .iter()
                        .any(|p| p.player_id == ev.player_id && p.is_ai);
                    if !is_ai_sender {
                        continue;
                    }
                    if let Ok(ping_kind) = rts_proto::PingKind::from_u8(ev.kind as u8) {
                        bot_pings.push((
                            ev.team,
                            ServerMessage::TeamPingBroadcast {
                                sender_player_id: ev.player_id,
                                team_id: ev.team,
                                ping_kind,
                                x: rts_proto::quantize_coord(ev.pos[0]),
                                z: rts_proto::quantize_coord(ev.pos[2]),
                                tick: world.tick,
                            },
                        ));
                    }
                }

                let omniscient = extract_tick_data_into(world, &active_teams, &mut m.fow_curr);
                let match_end = check_match_end(world, tick_limit);

                if let Some(rec) = m.replay.as_mut() {
                    if cp_interval > 0 && world.tick.is_multiple_of(cp_interval) {
                        if let Ok(cp_bytes) = world.to_checkpoint_bytes() {
                            rec.record_checkpoint(world.tick, &cp_bytes);
                        }
                    }
                }

                (executed, omniscient, match_end, bot_pings)
            };

            // Precompute each active team's FoW delta patch ONCE per team and share across all
            // teammates on that team (e.g., 16x fewer FoW scans in 16v16 on 384x384 maps!).
            let mut team_fow_patches: BTreeMap<u8, Vec<FowPatchRun>> = BTreeMap::new();
            if prev_fow_tick.is_some() {
                for &tid in &active_teams {
                    if tid < 32 && (m.fow_prev_teams & (1u32 << tid)) != 0 {
                        if let (Some(prev), Some(curr)) =
                            (m.fow_prev.get(&tid), m.fow_curr.get(&tid))
                        {
                            if prev.len() == curr.len() {
                                team_fow_patches.insert(tid, compute_fow_patch(prev, curr));
                            }
                        }
                    }
                }
            }
            m.fow_prev_tick = Some(omniscient.tick);

            if let Some(rec) = m.replay.as_mut() {
                rec.record_tick(&omniscient);
            }

            // Encode per-client snapshots in a single direct pass (no O(P^2) lookups)
            let mut outbound: Vec<(u64, Option<u8>, Vec<u8>)> =
                Vec::with_capacity(m.players.len() + m.spectators.len());

            for slot in &mut m.players {
                let Some(cid) = slot.conn_id else {
                    continue;
                };
                let fow = m
                    .fow_curr
                    .get(&slot.team_id)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let msg = if slot.needs_baseline {
                    let base = slot.encoder.build_baseline(&omniscient, fow);
                    slot.needs_baseline = false;
                    ServerMessage::FullBaselineSnapshot(Box::new(base))
                } else {
                    let shared_patch = prev_fow_tick.and_then(|pt| {
                        team_fow_patches
                            .get(&slot.team_id)
                            .map(|p| (pt, p.as_slice()))
                    });
                    let delta =
                        slot.encoder
                            .build_delta_with_fow_patch(&omniscient, fow, shared_patch);
                    ServerMessage::DeltaSnapshot(Box::new(delta))
                };
                outbound.push((cid, Some(slot.player_id), msg.encode()));
            }

            for spec in &mut m.spectators {
                let Some(cid) = spec.conn_id else {
                    continue;
                };
                let fow = if spec.view_team == OMNISCIENT_TEAM {
                    &[][..]
                } else {
                    m.fow_curr
                        .get(&spec.view_team)
                        .map(Vec::as_slice)
                        .unwrap_or(&[])
                };
                let msg = if spec.needs_baseline {
                    let base = spec.encoder.build_baseline(&omniscient, fow);
                    spec.needs_baseline = false;
                    ServerMessage::FullBaselineSnapshot(Box::new(base))
                } else {
                    let shared_patch = if spec.view_team == OMNISCIENT_TEAM {
                        None
                    } else {
                        prev_fow_tick.and_then(|pt| {
                            team_fow_patches
                                .get(&spec.view_team)
                                .map(|p| (pt, p.as_slice()))
                        })
                    };
                    let delta =
                        spec.encoder
                            .build_delta_with_fow_patch(&omniscient, fow, shared_patch);
                    ServerMessage::DeltaSnapshot(Box::new(delta))
                };
                outbound.push((cid, None, msg.encode()));
            }

            (
                executed_cmds,
                match_end,
                omniscient.tick,
                m.is_legacy,
                outbound,
                bot_map_pings,
            )
        };

        // Deliver pre-encoded frames and record metrics under a SINGLE mutex lock per tick!
        let mut total_bytes_sent = 0u64;
        let mut spec_bytes_sent = 0u64;
        let mut player_bytes: Vec<(u8, u64)> = Vec::new();
        let mut failed_players: Vec<u8> = Vec::new();
        let mut failed_specs: Vec<u64> = Vec::new();

        for (cid, pid_opt, bytes) in outbound_frames {
            let len = bytes.len() as u64;
            let sent = self
                .connections
                .get(&cid)
                .is_some_and(|conn| conn.out_tx.try_send(bytes).is_ok());
            if sent {
                total_bytes_sent += len;
                if let Some(pid) = pid_opt {
                    player_bytes.push((pid, len));
                } else {
                    spec_bytes_sent += len;
                }
            } else if let Some(pid) = pid_opt {
                failed_players.push(pid);
            } else {
                failed_specs.push(cid);
            }
        }

        if !failed_players.is_empty() || !failed_specs.is_empty() {
            if let Some(m) = self.matches.get_mut(&match_id) {
                for pid in failed_players {
                    if let Some(slot) = m.players.iter_mut().find(|p| p.player_id == pid) {
                        slot.needs_baseline = true;
                    }
                }
                for cid in failed_specs {
                    if let Some(spec) = m.spectators.iter_mut().find(|s| s.conn_id == Some(cid)) {
                        spec.needs_baseline = true;
                    }
                }
            }
        }

        for (team_id, ping_msg) in bot_map_pings {
            self.broadcast_to_team_and_omniscient(match_id, team_id, &ping_msg);
        }

        let tick_ms = tick_start.elapsed().as_secs_f64() * 1000.0;
        {
            let mut metrics = self.metrics.lock().expect("metrics");
            metrics.ticks_executed = metrics.ticks_executed.saturating_add(1);
            metrics.record_tick_duration(tick_ms);
            metrics.commands_executed += executed_cmds;
            metrics.bytes_sent_total += total_bytes_sent;
            metrics.bytes_sent_spectators += spec_bytes_sent;
            for (pid, len) in player_bytes {
                *metrics.bytes_sent_per_player.entry(pid).or_insert(0) += len;
            }
        }

        if let Some((winning_team, reason, stats)) = match_end {
            let tick = tick_num;
            let all_conns = {
                let Some(m) = self.matches.get_mut(&match_id) else {
                    return false;
                };
                m.match_ended = true;
                if let Some(rec) = m.replay.as_mut() {
                    rec.record_match_ended(tick, winning_team, reason, &stats);
                }
                if is_legacy {
                    // Kept readable for the grace window, then reaped.
                    m.empty_since = Some(Instant::now());
                }
                m.all_connected_conns()
            };

            {
                let mut metrics = self.metrics.lock().expect("metrics");
                metrics.match_ended = true;
                metrics.winner_team = if winning_team == 255 {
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
            for cid in all_conns {
                self.send_reliable(cid, &end_msg);
            }
            return !is_legacy;
        }

        false
    }

    fn send_single_player_baseline(&mut self, match_id: u32, player_id: u8) {
        let Some((tid, cid, extracted)) = self.matches.get(&match_id).and_then(|m| {
            let (tid, cid) = m
                .players
                .iter()
                .find(|p| p.player_id == player_id)
                .and_then(|p| p.conn_id.map(|c| (p.team_id, c)))?;
            let guard = m.world.read().expect("world rwlock");
            let world = guard.as_ref()?;
            Some((tid, cid, extract_tick_data(world, &[tid])))
        }) else {
            return;
        };

        let fow = extracted
            .team_fow
            .get(&tid)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let msg = self.matches.get_mut(&match_id).and_then(|m| {
            m.players
                .iter_mut()
                .find(|p| p.player_id == player_id)
                .map(|slot| {
                    let base = slot.encoder.build_baseline(&extracted.omniscient, fow);
                    slot.needs_baseline = false;
                    ServerMessage::FullBaselineSnapshot(Box::new(base))
                })
        });
        if let Some(msg) = msg {
            if !self.send_to_conn(cid, &msg, Some(player_id)) {
                if let Some(m) = self.matches.get_mut(&match_id) {
                    if let Some(slot) = m.players.iter_mut().find(|p| p.player_id == player_id) {
                        slot.needs_baseline = true;
                    }
                }
            }
        }
    }

    fn send_single_spectator_baseline(&mut self, match_id: u32, conn_id: u64) {
        let Some((view_team, extracted)) = self.matches.get(&match_id).and_then(|m| {
            let view_team = m
                .spectators
                .iter()
                .find(|s| s.conn_id == Some(conn_id))
                .map(|s| s.view_team)?;
            let team_slice: Vec<u8> = if view_team == OMNISCIENT_TEAM {
                Vec::new()
            } else {
                vec![view_team]
            };
            let guard = m.world.read().expect("world rwlock");
            let world = guard.as_ref()?;
            Some((view_team, extract_tick_data(world, &team_slice)))
        }) else {
            return;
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
        let msg = self.matches.get_mut(&match_id).and_then(|m| {
            m.spectators
                .iter_mut()
                .find(|s| s.conn_id == Some(conn_id))
                .map(|spec| {
                    let base = spec.encoder.build_baseline(&extracted.omniscient, fow);
                    spec.needs_baseline = false;
                    ServerMessage::FullBaselineSnapshot(Box::new(base))
                })
        });
        if let Some(msg) = msg {
            if !self.send_to_conn(conn_id, &msg, None) {
                if let Some(m) = self.matches.get_mut(&match_id) {
                    if let Some(spec) = m.spectators.iter_mut().find(|s| s.conn_id == Some(conn_id))
                    {
                        spec.needs_baseline = true;
                    }
                }
            }
        }
    }

    fn broadcast_legacy_lobby_state(&self, match_id: u32) {
        let Some(m) = self.matches.get(&match_id) else {
            return;
        };
        let mut slots: Vec<LobbySlotInfo> = m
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
        for s in &m.spectators {
            if s.conn_id.is_some() {
                slots.push(LobbySlotInfo {
                    player_id: NO_PLAYER,
                    team_id: s.view_team,
                    is_ai: false,
                    is_connected: true,
                    is_spectator: true,
                    name: s.name.clone(),
                });
            }
        }

        for (&cid, conn) in &self.connections {
            let ConnMembership::InMatch {
                match_id: mid,
                role,
            } = conn.membership
            else {
                continue;
            };
            if mid != match_id {
                continue;
            }
            let (your_player_id, your_team_id, is_host) = match role {
                MatchConnRole::Player(pid) => {
                    let tid = m
                        .players
                        .iter()
                        .find(|p| p.player_id == pid)
                        .map(|p| p.team_id)
                        .unwrap_or(0);
                    (pid, tid, m.legacy_host_player_id == Some(pid))
                }
                MatchConnRole::Spectator => (
                    NO_PLAYER,
                    m.spectators
                        .iter()
                        .find(|s| s.conn_id == Some(cid))
                        .map(|s| s.view_team)
                        .unwrap_or(OMNISCIENT_TEAM),
                    false,
                ),
                MatchConnRole::LobbyMember => continue,
            };
            let msg = ServerMessage::LobbyState {
                protocol_version: PROTOCOL_VERSION,
                your_player_id,
                your_team_id,
                is_host,
                match_started: m.match_started,
                config: m.lobby.clone(),
                slots: slots.clone(),
            };
            let _ = self.send_to_conn(cid, &msg, None);
        }
    }

    fn broadcast_to_team_and_omniscient(&self, match_id: u32, team_id: u8, msg: &ServerMessage) {
        let Some(m) = self.matches.get(&match_id) else {
            return;
        };
        for p in &m.players {
            if p.team_id == team_id {
                if let Some(cid) = p.conn_id {
                    let _ = self.send_to_conn(cid, msg, Some(p.player_id));
                }
            }
        }
        for s in &m.spectators {
            if s.view_team == OMNISCIENT_TEAM || s.view_team == team_id {
                if let Some(cid) = s.conn_id {
                    let _ = self.send_to_conn(cid, msg, None);
                }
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
            } else if matches!(
                conn.membership,
                ConnMembership::InMatch {
                    role: MatchConnRole::Spectator,
                    ..
                }
            ) {
                m.bytes_sent_spectators += len;
            }
            true
        } else {
            false
        }
    }

    /// Delivers `msg` even if the client's queue is full, by waiting for room in a separate task.
    /// For one-off messages that nothing later repeats; the wait ends if the client disconnects.
    fn send_reliable(&self, conn_id: u64, msg: &ServerMessage) {
        if self.send_to_conn(conn_id, msg, None) {
            return;
        }
        if let Some(conn) = self.connections.get(&conn_id) {
            let tx = conn.out_tx.clone();
            let bytes = msg.encode();
            tokio::spawn(async move {
                let _ = tx.send(bytes).await;
            });
        }
    }

    fn update_connection_counts(&self) {
        let mut active_players = 0usize;
        let mut active_spectators = 0usize;
        for m in self.matches.values() {
            active_players += m.players.iter().filter(|p| p.conn_id.is_some()).count();
            active_spectators += m.connected_spectator_count();
        }
        let mut metrics = self.metrics.lock().expect("metrics");
        metrics.active_players = active_players;
        metrics.active_spectators = active_spectators;
        metrics.active_matches = self.matches.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core_with(config: ServerConfig) -> ServerCore {
        ServerCore::new(
            config,
            Default::default(),
            Default::default(),
            Default::default(),
        )
    }

    fn connect(core: &mut ServerCore, conn_id: u64, capacity: usize) -> mpsc::Receiver<Vec<u8>> {
        let (out_tx, out_rx) = mpsc::channel(capacity);
        let (close_tx, _) = oneshot::channel();
        core.handle_inbound(InboundEvent::Connected {
            conn_id,
            out_tx,
            close_tx,
        });
        out_rx
    }

    fn create_lobby(core: &mut ServerCore, conn_id: u64, max_players: u8) -> u32 {
        core.handle_json_create_match(
            conn_id,
            "m".into(),
            max_players,
            "host".into(),
            Some(1),
            None,
            None,
            None,
            None,
        );
        *core.matches.keys().last().unwrap()
    }

    fn legacy_join(core: &mut ServerCore, conn_id: u64) {
        core.handle_legacy_join(
            conn_id,
            PROTOCOL_VERSION,
            ClientRole::Player,
            AUTO_TEAM,
            0,
            "p".into(),
        );
    }

    #[tokio::test]
    async fn reliable_send_waits_for_queue_space() {
        let mut core = core_with(ServerConfig::default());
        let mut rx = connect(&mut core, 1, 1); // the directory listing fills the queue
        let msg = ServerMessage::MatchEnded {
            tick: 9,
            winning_team: 1,
            reason: rts_proto::MatchEndReason::Elimination,
            stats: vec![],
        };
        core.send_reliable(1, &msg);
        let _directory = rx.recv().await.unwrap();
        assert_eq!(rx.recv().await.unwrap(), msg.encode());
    }

    #[test]
    fn tick_duration_history_is_bounded() {
        let mut m = ServerMetrics::default();
        for i in 0..TICK_DURATION_WINDOW + 5 {
            m.record_tick_duration(i as f64);
        }
        assert_eq!(m.tick_durations_ms.len(), TICK_DURATION_WINDOW);
        assert_eq!(m.tick_durations_ms[0], 5.0);
    }

    #[test]
    fn legacy_match_frees_its_slot_when_abandoned_or_ended() {
        for ended in [false, true] {
            let mut core = core_with(ServerConfig {
                empty_match_grace: Duration::ZERO,
                ..ServerConfig::default()
            });
            let _rx = connect(&mut core, 1, 64);
            legacy_join(&mut core, 1);
            core.reap_expired_empty_matches();
            assert!(core.matches.contains_key(&LEGACY_MATCH_ID), "still in use");
            if ended {
                let m = core.matches.get_mut(&LEGACY_MATCH_ID).unwrap();
                m.match_started = true;
                m.match_ended = true;
                m.empty_since = Some(Instant::now());
            } else {
                core.handle_disconnect(1);
            }
            core.reap_expired_empty_matches();
            assert!(core.matches.is_empty(), "ended={ended}");
            if ended {
                assert_eq!(core.connections[&1].membership, ConnMembership::Directory);
            }
        }
    }

    #[test]
    fn legacy_join_vacates_the_open_lobby_seat() {
        let mut core = core_with(ServerConfig::default());
        let _host = connect(&mut core, 1, 64);
        let _guest = connect(&mut core, 2, 64);
        let id = create_lobby(&mut core, 1, 4);
        core.handle_json_join_lobby(2, id, "guest".into());
        assert!(core.matches[&id].find_human_slot(2).is_some());
        legacy_join(&mut core, 2);
        assert!(core.matches[&id].find_human_slot(2).is_none());
        assert!(!core.matches[&id].lobby_humans.contains_key(&2));
        // A second join from the same connection must not claim another seat.
        legacy_join(&mut core, 2);
        assert_eq!(core.matches[&LEGACY_MATCH_ID].players.len(), 1);
    }

    #[test]
    fn open_lobby_enforces_spectator_limit() {
        let mut core = core_with(ServerConfig {
            max_spectators: 1,
            ..ServerConfig::default()
        });
        let _rx: Vec<_> = (1..=4).map(|c| connect(&mut core, c, 64)).collect();
        let id = create_lobby(&mut core, 1, 2);
        core.handle_json_join_lobby(2, id, "b".into());
        core.handle_json_join_lobby(3, id, "c".into()); // slots full: becomes the one spectator
        assert_eq!(core.matches[&id].lobby_spectators, vec![3]);
        core.handle_json_join_lobby(4, id, "d".into());
        assert!(!core.matches[&id].lobby_humans.contains_key(&4));
        core.handle_json_spectate(2);
        assert!(core.matches[&id].find_human_slot(2).is_some());
        core.handle_json_assign_slot(1, 1, SlotAssignTarget::Unoccupied);
        assert!(core.matches[&id].find_human_slot(2).is_some());
        assert_eq!(core.matches[&id].lobby_spectators, vec![3]);
    }
}
