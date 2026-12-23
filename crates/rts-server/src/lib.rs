//! Authoritative multi-core multiplayer server library (`rts-server`) for **Ochre Alert**.
//!
//! Exposes [`GameServer::spawn`] so integration tests and `crates/rts-soak` can launch real
//! WebSocket servers in-process on ephemeral ports (`127.0.0.1:0`), inspect authoritative state,
//! verify FoW anti-leakage and mid-match reconnect parity, and verify Zstd replays.

pub mod config;
pub mod replay;
pub mod server;
pub mod sim_adapter;

pub use config::{
    MatchSettings, ServerConfig, TlsConfig, DEFAULT_EMPTY_MATCH_GRACE_SECS, DEFAULT_MAX_MATCHES,
};
pub use replay::{
    verify_bug_report_bundle, BugReportVerification, ReplayCheckpointEntry, ReplayCommandEntry,
    ReplayError, ReplayHeader, ReplayMatchEnded, ReplayReader, ReplayRecorder, ReplaySummary,
    REPLAY_MAGIC,
};
pub use server::{
    load_tls_acceptor, GameServer, MatchWorld, ServerHandle, ServerMetrics, ServerShutdownReport,
};
