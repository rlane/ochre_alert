//! Authoritative multi-core multiplayer server library (`rts-server`) for **Ochre Alert**.
//!
//! Exposes [`GameServer::spawn`] so integration tests and `crates/rts-soak` can launch real
//! WebSocket servers in-process on ephemeral ports (`127.0.0.1:0`), inspect authoritative state,
//! verify FoW anti-leakage and mid-match reconnect parity, and verify Zstd replays.

mod bug_reports;
pub mod config;
mod connection;
mod core;
mod handle;
mod http;
mod http_assets;
mod layouts;
mod lobby;
mod lobby_requests;
mod metrics;
pub mod replay;
mod replay_store;
mod running_match;
mod server;
mod session;
pub mod sim_adapter;
pub mod skirmish_check;
mod skirmish_uploads;
mod stats_log;
mod tls;

pub use bug_reports::{list_bug_reports, BugReportListEntry};
pub use config::{
    BugReportConfig, MatchSettings, ReplayStorage, ServerConfig, SkirmishUploads, TlsConfig,
    WebAssetsConfig, DEFAULT_BUG_REPORT_CORS_ORIGIN, DEFAULT_BUG_REPORT_MAX_BYTES,
    DEFAULT_BUG_REPORT_MAX_DISK_MB, DEFAULT_EMPTY_MATCH_GRACE_SECS, DEFAULT_MAX_MATCHES,
    DEFAULT_MAX_REPLAYS_TOTAL_BYTES, DEFAULT_MAX_REPLAY_BYTES, DEFAULT_MIN_FREE_DISK_BYTES,
    DEFAULT_STATS_LOG_INTERVAL_SECS,
};
pub use handle::{MatchWorld, ServerHandle, ServerShutdownReport};
pub use metrics::ServerMetrics;
pub use replay::{
    verify_bug_report_bundle, BugReportVerification, ReplayCheckpointEntry, ReplayCommandEntry,
    ReplayError, ReplayHeader, ReplayMatchEnded, ReplayReader, ReplayRecorder, ReplaySummary,
    REPLAY_MAGIC,
};
pub use server::GameServer;
pub use skirmish_uploads::INVALID_RECORDING_STATUS;
pub use tls::load_tls_acceptor;

/// Commit this build was made from, ending in `-dirty` if there were uncommitted changes, or
/// `unknown`. Clients refuse servers of another commit.
pub const GIT_COMMIT: &str = env!("OA_GIT_COMMIT");
