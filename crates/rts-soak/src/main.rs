//! CLI runner for repeated multi-seed 32-player simulated-latency & mid-match reconnect soak matches.
//!
//! Usage:
//!   `cargo run --release -p rts-soak`
//!   `cargo run --release -p rts-soak -- --quick`

use std::process::ExitCode;

use rts_soak::{run_soak_scenario, SoakScenario};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> ExitCode {
    let quick = std::env::args().any(|a| a == "--quick");

    let scenarios = if quick {
        vec![
            SoakScenario::realtime_20hz_reconnect(101),
            SoakScenario::match_16v16("32p-16v16-seed42", 42, 3800),
            SoakScenario::match_8v8v8v8("32p-8v8v8v8-seed77", 77, 3800),
        ]
    } else {
        vec![
            SoakScenario::realtime_20hz_reconnect(101),
            SoakScenario::match_16v16("32p-16v16-seed42", 42, 3800),
            SoakScenario::match_16v16("32p-16v16-seed2025", 2025, 3800),
            SoakScenario::match_8v8v8v8("32p-8v8v8v8-seed77", 77, 3800),
            SoakScenario::match_8v8v8v8("32p-8v8v8v8-seed909", 909, 3800),
            SoakScenario::match_32p_to_victory(314),
        ]
    };

    println!(
        "Ochre Alert 32-Player Simulated-Latency & Reconnect Soak Suite ({} matches)\n",
        scenarios.len()
    );

    let mut all_ok = true;
    let mut total_reconnects = 0u64;
    let mut total_parity = 0u64;
    let mut total_eng_respawns = 0u64;
    let mut total_fow_leaks = 0u64;
    let mut worst_p99_ms = 0.0_f64;

    for scenario in &scenarios {
        let report = run_soak_scenario(scenario).await;
        print!("{report}");
        total_reconnects += report.mechanics.reconnects_completed;
        total_parity += report.mechanics.baseline_parity_checks;
        total_eng_respawns += report.mechanics.engineer_auto_respawns;
        total_fow_leaks += report.fow_leak_count;
        worst_p99_ms = worst_p99_ms.max(report.tick_latency.p99_ms);

        if !report.invariant_violations.is_empty() {
            all_ok = false;
            println!("  FAILED INVARIANTS:");
            for v in &report.invariant_violations {
                println!("    - {v}");
            }
        }
        println!();
    }

    println!(
        "=== SUITE SUMMARY: matches={} | all_passed={} | worst_p99={:.2}ms | total_fow_leaks={} | reconnects={} (exact_parity={}) | eng_respawns={} ===",
        scenarios.len(),
        all_ok,
        worst_p99_ms,
        total_fow_leaks,
        total_reconnects,
        total_parity,
        total_eng_respawns
    );

    if all_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
