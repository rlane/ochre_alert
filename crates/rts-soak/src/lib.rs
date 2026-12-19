//! Repeated 32-player simulated-latency and mid-match reconnect soak test suite
//! for **Ochre Alert** (`rts-sim` + `rts-proto` + `rts-server` + `rts-ai`).

pub mod client;
pub mod impairment;
pub mod metrics;
pub mod miner;
pub mod runner;
pub mod verify;

pub use client::{
    client_view_to_observation, run_simulated_player_client, run_spectator_client,
    SimulatedClientOutcome, SpectatorOutcome,
};
pub use impairment::{
    ClientLinkProfile, DelayQueue, DisconnectEvent, NetworkImpairmentConfig, ScheduledPacket,
};
pub use metrics::{BandwidthTracker, LatencyStats, MechanicsCoverage, SoakRunReport};
pub use miner::{
    mine_worst_moments, score_world_anomaly, select_diverse_top_samples, AnomalyMetrics,
    AnomalySample, AnomalyTracker, HotspotCoord, MinedSliceEntry, WorstMomentsManifest,
};
pub use runner::{
    extract_midbattle_checkpoint_slice, run_soak_scenario, run_soak_scenario_full,
    run_soak_scenario_with_replay, SoakRunFullOutput, SoakScenario,
};
pub use verify::{
    audit_authoritative_world, audit_client_view, verify_reconnect_parity_against_replay,
    verify_replay_zstd, ReconnectBaselineRecord,
};
