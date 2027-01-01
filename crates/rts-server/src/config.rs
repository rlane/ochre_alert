//! Settings of the server process and of a single match.

use rts_sim::vars::defaults;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

/// Default maximum concurrent lobbies + active matches per server process.
pub const DEFAULT_MAX_MATCHES: u32 = 8;

/// Default grace period (in seconds) to keep an active match alive after the last
/// connected human disconnects so players can rejoin seamlessly (`5 minutes`).
pub const DEFAULT_EMPTY_MATCH_GRACE_SECS: u64 = 300;

/// Default interval (in seconds) for periodic concurrent-game and CPU usage telemetry logs.
pub const DEFAULT_STATS_LOG_INTERVAL_SECS: u64 = 60;

/// Default time a draining server goes on after its last match, so that the final messages arrive
/// and players of the match can still open a new lobby list.
pub const DEFAULT_DRAIN_LINGER: Duration = Duration::from_secs(10);

/// Default maximum size of one saved replay. A match of 8 players makes about 7 MB in 10 minutes.
pub const DEFAULT_MAX_REPLAY_BYTES: u64 = 64 << 20;

/// Default size of all saved replays together, above which old ones are deleted.
pub const DEFAULT_MAX_REPLAYS_TOTAL_BYTES: u64 = 1 << 30;

/// By default, no new replays begin while less than this is free on the disk.
pub const DEFAULT_MIN_FREE_DISK_BYTES: u64 = 1 << 30;

/// Where and how to save the replay of every match.
#[derive(Debug, Clone)]
pub struct ReplayStorage {
    /// Old replays in here are deleted, whoever made them.
    pub dir: PathBuf,
    /// A replay that would get larger ends early. The match goes on.
    pub max_file_bytes: u64,
    /// The oldest replays are deleted when all in `dir` together are larger.
    pub max_total_bytes: u64,
    /// A match that starts while less than this is free on the disk is not recorded.
    pub min_free_bytes: u64,
}

/// Where and how to save the skirmishes that clients upload, after checking them.
#[derive(Debug, Clone)]
pub struct SkirmishUploads {
    /// The `rts-server` program, which checks them in processes of its own.
    pub program: PathBuf,
    /// Best a different directory than that of the matches on this server, because strangers can
    /// fill it, and then the oldest replays in it are deleted.
    pub storage: ReplayStorage,
}

/// Static web client assets served on the same listener as WebSockets (for dev environments).
#[derive(Debug, Clone)]
pub struct WebAssetsConfig {
    /// Directory containing built web files (`index.html`, `assets/`, `wasm/`, etc.).
    pub dir: PathBuf,
    /// Optional environment label (e.g. `"dev"`) injected into `index.html` as
    /// `<meta name="ochre-env" content="...">`.
    pub env_label: Option<String>,
}

/// Default maximum compressed and decompressed HTTP bug report body size (`16 MiB`).
pub const DEFAULT_BUG_REPORT_MAX_BYTES: usize = 16 * 1024 * 1024;

/// Default maximum total disk usage for uploaded bug reports (`1024 MiB` = `1 GiB`).
pub const DEFAULT_BUG_REPORT_MAX_DISK_MB: u64 = 1024;

/// Default CORS `Access-Control-Allow-Origin` header value for `/api/bug-reports`.
pub const DEFAULT_BUG_REPORT_CORS_ORIGIN: &str = "*";

/// Configuration for the HTTP `POST /api/bug-reports` ingestion endpoint.
#[derive(Debug, Clone)]
pub struct BugReportConfig {
    /// Directory where uploaded `.oabug.json` files are stored (created lazily on first upload).
    pub dir: PathBuf,
    /// Maximum allowed compressed wire body size *and* decompressed body size in bytes.
    pub max_bytes: usize,
    /// Maximum total bytes of `*.oabug.json` files allowed in `dir`.
    pub max_disk_bytes: u64,
    /// Value of `Access-Control-Allow-Origin` returned on `/api/bug-reports` responses.
    pub cors_origin: String,
    /// When `true` (or when the TCP peer is loopback), inspect `X-Forwarded-For` for rate limiting.
    pub trust_proxy: bool,
    /// Maximum uploads allowed per client IP within `per_ip_window`.
    pub per_ip_limit: u32,
    /// Sliding window length for per-IP rate limiting.
    pub per_ip_window: Duration,
    /// Maximum uploads allowed globally within `global_window`.
    pub global_limit: u32,
    /// Sliding window length for global rate limiting.
    pub global_window: Duration,
    /// Maximum concurrent in-flight bug report uploads.
    pub max_concurrent_uploads: usize,
}

impl BugReportConfig {
    /// Creates a `BugReportConfig` rooted at `dir` with production-safe defaults.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            max_bytes: DEFAULT_BUG_REPORT_MAX_BYTES,
            max_disk_bytes: DEFAULT_BUG_REPORT_MAX_DISK_MB * 1024 * 1024,
            cors_origin: DEFAULT_BUG_REPORT_CORS_ORIGIN.to_string(),
            trust_proxy: false,
            per_ip_limit: 10,
            per_ip_window: Duration::from_secs(600),
            global_limit: 60,
            global_window: Duration::from_secs(3600),
            max_concurrent_uploads: 4,
        }
    }
}

/// TLS certificate chain and private key configuration for serving `wss://`.
#[derive(Debug, Clone)]
pub struct TlsConfig {
    /// Path to a PEM-encoded certificate chain file.
    pub cert_path: PathBuf,
    /// Path to a PEM-encoded private key file (PKCS#8, PKCS#1 RSA, or SEC1 EC).
    pub key_path: PathBuf,
}

/// Configuration for spinning up an authoritative [`GameServer`](crate::GameServer).
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// TCP bind address (`127.0.0.1:0` binds an ephemeral OS port for tests/soak).
    pub bind_addr: SocketAddr,
    /// Listens on this unix socket instead of `bind_addr`. A stale socket file is replaced.
    pub unix_socket: Option<PathBuf>,
    /// Optional TLS configuration (`Some` serves encrypted `wss://`, `None` serves plain `ws://`).
    pub tls: Option<TlsConfig>,
    /// Optional static web assets served over HTTP(S) on the same listener as WebSockets.
    pub web_assets: Option<WebAssetsConfig>,
    /// Fixed simulation tick interval (default: 50 ms = 20 Hz; tunable for fast soak tests).
    pub tick_interval: Duration,
    /// Maximum concurrent open lobbies + active running matches (default: `8`).
    pub max_matches: u32,
    /// Grace window to keep an active in-progress match alive with 0 connected humans
    /// before destroying it and reclaiming its `--max-matches` slot (default: `300s`).
    pub empty_match_grace: Duration,
    /// How long a draining server must have been without matches before it counts as drained.
    pub drain_linger: Duration,
    /// Let clients play that were built from another commit.
    pub allow_any_version: bool,
    /// Unit cap of matches created by players (`0` = scale with team size).
    pub unit_cap_per_player: u16,
    /// Maximum concurrent spectator connections per match.
    pub max_spectators: u8,
    /// Enable Zstd omniscient replay recording in memory, for programs that embed the server.
    pub record_replay: bool,
    /// Saves the replay of every match to disk. `record_replay` then has no effect.
    pub replay_storage: Option<ReplayStorage>,
    /// Takes replays of skirmishes from clients. `None` refuses them.
    pub skirmish_uploads: Option<SkirmishUploads>,
    /// Keyframe cadence in ticks for Zstd replay recording (default: 100 ticks = 5 s at 20 Hz).
    pub replay_keyframe_interval: u32,
    /// Optional cadence in ticks for embedding forkable `WorldCheckpoint` (`.oastate`) frames
    /// inside `.oareplay` recordings (`None` = match `replay_keyframe_interval`, `Some(0)` = disabled).
    pub replay_checkpoint_interval: Option<u32>,
    /// Optional hard tick limit after which matches end cleanly (`MatchEndReason::TickLimit`).
    pub tick_limit: Option<u32>,
    /// Optional HTTP bug report ingestion endpoint configuration (`None` disables uploads).
    pub bug_reports: Option<BugReportConfig>,
    /// Interval for periodic `event=server_status` logs (emitted when matches are active or ran
    /// during the interval). `None` or zero disables periodic status logging.
    pub stats_log_interval: Option<Duration>,
    /// Optional channel receiving every structured `event=...` log line in addition to stdout.
    pub log_sink: Option<tokio::sync::mpsc::UnboundedSender<String>>,
}

impl ServerConfig {
    /// True when serving a dev environment (`--web-dir` with `--env-label dev`, as launched by
    /// `scripts/dev-server.sh`).
    pub fn is_dev_server(&self) -> bool {
        self.web_assets
            .as_ref()
            .and_then(|w| w.env_label.as_deref())
            .is_some_and(|label| label.trim().eq_ignore_ascii_case("dev"))
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: "127.0.0.1:8080".parse().expect("valid default bind addr"),
            unix_socket: None,
            tls: None,
            web_assets: None,
            tick_interval: Duration::from_millis(50),
            max_matches: DEFAULT_MAX_MATCHES,
            empty_match_grace: Duration::from_secs(DEFAULT_EMPTY_MATCH_GRACE_SECS),
            drain_linger: DEFAULT_DRAIN_LINGER,
            allow_any_version: false,
            unit_cap_per_player: defaults().economy.unit_cap,
            max_spectators: 16,
            record_replay: true,
            replay_storage: None,
            skirmish_uploads: None,
            replay_keyframe_interval: 100,
            replay_checkpoint_interval: None,
            tick_limit: None,
            bug_reports: None,
            stats_log_interval: Some(Duration::from_secs(DEFAULT_STATS_LOG_INTERVAL_SECS)),
            log_sink: None,
        }
    }
}

/// What the simulation needs to know about a match besides who plays in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchSettings {
    pub map_seed: u64,
    pub map_width: u16,
    pub map_height: u16,
    pub team_count: u8,
    pub max_players: u8,
    /// `0` = scale with team size.
    pub unit_cap_per_player: u16,
    /// AI difficulty tier (`0=Easy 70%`, `1=Normal 100%`, `2=Hard 130%`, `3=Brutal 160%`).
    pub ai_difficulty: u8,
}

impl MatchSettings {
    /// Unit cap per player in a match of `player_count` players.
    pub fn unit_cap(&self, player_count: usize) -> u16 {
        if self.unit_cap_per_player != 0 {
            return self.unit_cap_per_player;
        }
        match player_count.div_ceil(self.team_count.max(1) as usize) {
            0..=4 => 120,
            5..=8 => 100,
            _ => 90,
        }
    }
}
