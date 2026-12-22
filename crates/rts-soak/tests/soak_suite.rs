//! Integration tests for `rts-soak` exercising real 32-player WebSocket matches
//! with simulated heterogeneous RTT/jitter, repeated mid-match disconnects/reconnects,
//! live spectator switching, Zstd replay keyframe scrubbing, and full invariant verification.

use rts_soak::{run_soak_scenario, SoakScenario};

#[ignore = "enforces wall-clock budgets; run with `cargo test --workspace -- --ignored --test-threads=1`"]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn soak_32p_realtime_20hz_latency_and_reconnect_parity() {
    let scenario = SoakScenario::realtime_20hz_reconnect(101);
    let report = run_soak_scenario(&scenario).await;
    eprintln!("{report}");
    assert_eq!(report.fow_leak_count, 0, "zero FoW leaks allowed");
    assert!(
        report.mechanics.reconnects_completed >= 4,
        "expected >=4 completed mid-match reconnects, got {}",
        report.mechanics.reconnects_completed
    );
    assert_eq!(
        report.mechanics.baseline_parity_checks, report.mechanics.reconnects_completed,
        "every reconnect must pass exact same-tick baseline parity"
    );
    assert!(
        report.invariant_violations.is_empty(),
        "invariant violations: {:?}",
        report.invariant_violations
    );
}

#[ignore = "enforces wall-clock budgets; run with `cargo test --workspace -- --ignored --test-threads=1`"]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn soak_32p_16v16_full_combined_arms_and_reconnects() {
    let scenario = SoakScenario::match_16v16("test-32p-16v16-seed42", 42, 10000);
    let report = run_soak_scenario(&scenario).await;
    eprintln!("{report}");
    assert_eq!(report.fow_leak_count, 0);
    assert!(
        report.invariant_violations.is_empty(),
        "invariant violations: {:?}",
        report.invariant_violations
    );
}

#[ignore = "enforces wall-clock budgets; run with `cargo test --workspace -- --ignored --test-threads=1`"]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn soak_32p_8v8v8v8_four_team_latency_and_reconnects() {
    let scenario = SoakScenario::match_8v8v8v8("test-32p-8v8v8v8-seed77", 77, 10000);
    let report = run_soak_scenario(&scenario).await;
    eprintln!("{report}");
    assert_eq!(report.fow_leak_count, 0);
    assert!(
        report.invariant_violations.is_empty(),
        "invariant violations: {:?}",
        report.invariant_violations
    );
}
