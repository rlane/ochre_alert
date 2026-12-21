//! CLI runner for repeated multi-seed 32-player simulated-latency & mid-match reconnect soak matches,
//! on-demand mid-battle `.oastate` replay slice extraction, and automatic worst-moment mining.
//!
//! Usage:
//!   `cargo run --release -p rts-soak`
//!   `cargo run --release -p rts-soak -- --quick`
//!   `cargo run --release -p rts-soak -- --mine-worst <out_dir> [--top 3]`
//!   `cargo run --release -p rts-soak -- --extract-slice <out.oastate> [--tick 3400] [--seed 42] [--save-replay <out.oareplay>]`
//!   `cargo run --release -p rts-soak -- --dump-checkpoint <tick> <out.oastate> [--seed 42] [--save-replay <out.oareplay>]`

use std::path::PathBuf;
use std::process::ExitCode;

use rts_soak::{
    extract_midbattle_checkpoint_slice, mine_worst_moments, run_soak_scenario, SoakScenario,
};

#[tokio::main(flavor = "multi_thread")]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut quick = false;
    let mut victory_only = false;
    let mut mine_dir: Option<PathBuf> = None;
    let mut mine_top: usize = 3;
    let mut extract_out: Option<PathBuf> = None;
    let mut target_tick: u32 = 3400;
    let mut seed: u64 = 42;
    let mut replay_out: Option<PathBuf> = None;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--quick" => {
                quick = true;
                i += 1;
            }
            "--victory-only" => {
                victory_only = true;
                i += 1;
            }
            "--mine-worst" => {
                if i + 1 >= args.len() {
                    eprintln!("Error: --mine-worst requires <out_dir>");
                    return ExitCode::FAILURE;
                }
                mine_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--top" => {
                if i + 1 < args.len() {
                    if let Ok(n) = args[i + 1].parse::<usize>() {
                        mine_top = n;
                    }
                }
                i += 2;
            }
            "--extract-slice" => {
                if i + 1 >= args.len() {
                    eprintln!("Error: --extract-slice requires <out.oastate>");
                    return ExitCode::FAILURE;
                }
                extract_out = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--dump-checkpoint" => {
                if i + 2 >= args.len() {
                    eprintln!("Error: --dump-checkpoint requires <tick> <out.oastate>");
                    return ExitCode::FAILURE;
                }
                match args[i + 1].parse::<u32>() {
                    Ok(t) => target_tick = t,
                    Err(_) => {
                        eprintln!("Error: invalid tick '{}'", args[i + 1]);
                        return ExitCode::FAILURE;
                    }
                }
                extract_out = Some(PathBuf::from(&args[i + 2]));
                i += 3;
            }
            "--tick" => {
                if i + 1 < args.len() {
                    if let Ok(t) = args[i + 1].parse::<u32>() {
                        target_tick = t;
                    }
                }
                i += 2;
            }
            "--seed" => {
                if i + 1 < args.len() {
                    if let Ok(s) = args[i + 1].parse::<u64>() {
                        seed = s;
                    }
                }
                i += 2;
            }
            "--save-replay" => {
                if i + 1 < args.len() {
                    replay_out = Some(PathBuf::from(&args[i + 1]));
                }
                i += 2;
            }
            "--help" | "-h" => {
                println!(
                    "Ochre Alert 32-Player Soak Suite, Worst-Moment Miner & Replay Slice Extractor\n\
                     \n\
                     Usage:\n\
                       rts-soak [--quick]\n\
                       rts-soak --mine-worst <out_dir> [--top 3]\n\
                       rts-soak --extract-slice <out.oastate> [--tick <T>] [--seed <S>] [--save-replay <out.oareplay>]\n\
                       rts-soak --dump-checkpoint <tick> <out.oastate> [--seed <S>] [--save-replay <out.oareplay>]"
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("Warning: ignoring unknown arg '{other}'");
                i += 1;
            }
        }
    }

    if let Some(out_dir) = mine_dir {
        println!(
            "Ochre Alert Worst-Moment Miner -> {} (top {})",
            out_dir.display(),
            mine_top
        );
        match mine_worst_moments(&out_dir, mine_top).await {
            Ok(manifest) => {
                println!("\n=== MINED TOP {} WORST MOMENTS ===", manifest.slices.len());
                for s in &manifest.slices {
                    println!(
                        "  #{} {} | {} ({}t, seed={}) tick={} score={:.1} hotspot=({:.1},{:.1}) | {}",
                        s.rank,
                        s.filename,
                        s.match_name,
                        s.team_count,
                        s.seed,
                        s.tick,
                        s.anomaly_score,
                        s.hotspot.x,
                        s.hotspot.z,
                        s.reason
                    );
                }
                println!(
                    "Manifest written to {}",
                    out_dir.join("manifest.json").display()
                );
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("FAILED to mine worst moments: {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    if let Some(out_path) = extract_out {
        println!(
            "Extracting 32-player mid-battle .oastate slice (seed={seed}, tick={target_tick}) -> {}",
            out_path.display()
        );
        match extract_midbattle_checkpoint_slice(
            seed,
            target_tick,
            &out_path,
            replay_out.as_deref(),
        )
        .await
        {
            Ok((report, actual_tick, byte_len)) => {
                print!("{report}");
                println!(
                    "SUCCESS: extracted & verified .oastate checkpoint at tick {} ({} bytes) -> {}",
                    actual_tick,
                    byte_len,
                    out_path.display()
                );
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("FAILED to extract checkpoint slice: {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    let scenarios = if victory_only {
        vec![SoakScenario::match_32p_to_victory(314)]
    } else if quick {
        vec![
            SoakScenario::realtime_20hz_reconnect(101),
            SoakScenario::match_16v16("32p-16v16-seed42", 42, 10000),
            SoakScenario::match_8v8v8v8("32p-8v8v8v8-seed77", 77, 10000),
        ]
    } else {
        vec![
            SoakScenario::realtime_20hz_reconnect(101),
            SoakScenario::match_16v16("32p-16v16-seed42", 42, 10000),
            SoakScenario::match_16v16("32p-16v16-seed2025", 2025, 10000),
            SoakScenario::match_8v8v8v8("32p-8v8v8v8-seed77", 77, 10000),
            SoakScenario::match_8v8v8v8("32p-8v8v8v8-seed909", 909, 10000),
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
    let mut total_bldg_dead = 0u64;
    let mut total_civ_eject = 0u64;
    let mut total_heli_reloads = 0u64;
    let mut worst_p99_ms = 0.0_f64;

    for scenario in &scenarios {
        let report = run_soak_scenario(scenario).await;
        print!("{report}");
        total_reconnects += report.mechanics.reconnects_completed;
        total_parity += report.mechanics.baseline_parity_checks;
        total_eng_respawns += report.mechanics.engineer_auto_respawns;
        total_fow_leaks += report.fow_leak_count;
        total_bldg_dead += report.mechanics.buildings_destroyed;
        total_civ_eject += report.mechanics.civilian_collapse_ejections;
        total_heli_reloads += report.mechanics.heli_manual_reloads;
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

    if scenarios.iter().any(|s| s.require_all_mechanics) {
        if total_bldg_dead == 0 {
            all_ok = false;
            println!("  SUITE MECHANICS GAP: total buildings_destroyed == 0 across all matches");
        }
        if total_civ_eject == 0 {
            all_ok = false;
            println!("  SUITE MECHANICS GAP: total civilian_collapse_ejections == 0 across all matches");
        }
        if total_heli_reloads == 0 {
            all_ok = false;
            println!("  SUITE MECHANICS GAP: total heli_manual_reloads == 0 across all matches");
        }
    }

    println!(
        "=== SUITE SUMMARY: matches={} | all_passed={} | worst_p99={:.2}ms | total_fow_leaks={} | reconnects={} (exact_parity={}) | eng_respawns={} | bldg_dead={} | civ_eject={} | heli_reloads={} ===",
        scenarios.len(),
        all_ok,
        worst_p99_ms,
        total_fow_leaks,
        total_reconnects,
        total_parity,
        total_eng_respawns,
        total_bldg_dead,
        total_civ_eject,
        total_heli_reloads
    );

    if all_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
