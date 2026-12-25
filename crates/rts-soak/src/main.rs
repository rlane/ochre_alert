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

use clap::Parser;
use rts_soak::{
    extract_midbattle_checkpoint_slice, mine_worst_moments, run_soak_scenario, SoakScenario,
};

#[derive(Debug, Parser)]
#[command(
    name = "rts-soak",
    version,
    about = "Ochre Alert 32-Player Soak Suite, Worst-Moment Miner & Replay Slice Extractor"
)]
struct Cli {
    /// Run the reduced 3-match fast soak suite
    #[arg(long)]
    quick: bool,

    /// Run only the 32-player match-to-victory scenario
    #[arg(long)]
    victory_only: bool,

    /// Mine the worst anomaly moments across soak runs into `<OUT_DIR>`
    #[arg(long, value_name = "OUT_DIR")]
    mine_worst: Option<PathBuf>,

    /// Number of worst anomaly slices to extract with `--mine-worst`
    #[arg(long, value_name = "N", default_value_t = 3)]
    top: usize,

    /// Extract a 32-player mid-battle `.oastate` checkpoint slice to `<OUT_OASTATE>`
    #[arg(long, value_name = "OUT_OASTATE")]
    extract_slice: Option<PathBuf>,

    /// Extract a checkpoint slice at `<TICK>` to `<OUT_OASTATE>`
    #[arg(
        long,
        num_args = 2,
        value_names = ["TICK", "OUT_OASTATE"],
        conflicts_with = "extract_slice"
    )]
    dump_checkpoint: Option<Vec<String>>,

    /// Target simulation tick for `--extract-slice`
    #[arg(long, value_name = "T", default_value_t = 3400)]
    tick: u32,

    /// Deterministic map seed for slice/checkpoint extraction
    #[arg(long, value_name = "S", default_value_t = 42)]
    seed: u64,

    /// Optionally save the full `.oareplay` stream alongside slice extraction
    #[arg(long, value_name = "OUT_OAREPLAY")]
    save_replay: Option<PathBuf>,
}

#[tokio::main(flavor = "multi_thread")]
async fn main() -> ExitCode {
    let cli = Cli::parse();

    if let Some(out_dir) = cli.mine_worst {
        println!(
            "Ochre Alert Worst-Moment Miner -> {} (top {})",
            out_dir.display(),
            cli.top
        );
        match mine_worst_moments(&out_dir, cli.top).await {
            Ok(manifest) => {
                println!(
                    "\n=== MINED TOP {} WORST MOMENTS ===",
                    manifest.slices.len()
                );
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

    let (extract_out, target_tick) = if let Some(dc) = cli.dump_checkpoint {
        let tick = match dc[0].parse::<u32>() {
            Ok(t) => t,
            Err(_) => {
                eprintln!("Error: invalid tick '{}'", dc[0]);
                return ExitCode::FAILURE;
            }
        };
        (Some(PathBuf::from(&dc[1])), tick)
    } else {
        (cli.extract_slice, cli.tick)
    };

    if let Some(out_path) = extract_out {
        println!(
            "Extracting 32-player mid-battle .oastate slice (seed={}, tick={target_tick}) -> {}",
            cli.seed,
            out_path.display()
        );
        match extract_midbattle_checkpoint_slice(
            cli.seed,
            target_tick,
            &out_path,
            cli.save_replay.as_deref(),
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

    let scenarios = if cli.victory_only {
        vec![SoakScenario::match_32p_to_victory(314)]
    } else if cli.quick {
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
    let mut total_garrisons = 0u64;
    let mut total_scrap_reclaimed = 0u64;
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
        total_garrisons += report.mechanics.civilian_garrisons;
        total_scrap_reclaimed += report.mechanics.scrap_reclaimed;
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
            println!(
                "  SUITE MECHANICS GAP: total civilian_collapse_ejections == 0 across all matches"
            );
        }
        if total_heli_reloads == 0 {
            all_ok = false;
            println!("  SUITE MECHANICS GAP: total heli_manual_reloads == 0 across all matches");
        }
        if total_garrisons == 0 {
            all_ok = false;
            println!("  SUITE MECHANICS GAP: total civilian_garrisons == 0 across all matches");
        }
        if total_scrap_reclaimed == 0 {
            all_ok = false;
            println!("  SUITE MECHANICS GAP: total scrap_reclaimed == 0 across all matches");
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

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn clap_cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn soak_cli_flags_parse_cleanly() {
        let quick = Cli::try_parse_from(["rts-soak", "--quick"]).expect("--quick");
        assert!(quick.quick);

        let mine = Cli::try_parse_from(["rts-soak", "--mine-worst", "/tmp/out", "--top", "5"])
            .expect("--mine-worst");
        assert_eq!(mine.mine_worst, Some(PathBuf::from("/tmp/out")));
        assert_eq!(mine.top, 5);

        let slice = Cli::try_parse_from([
            "rts-soak",
            "--extract-slice",
            "slice.oastate",
            "--tick",
            "1200",
            "--seed",
            "99",
            "--save-replay",
            "match.oareplay",
        ])
        .expect("--extract-slice");
        assert_eq!(slice.extract_slice, Some(PathBuf::from("slice.oastate")));
        assert_eq!(slice.tick, 1200);
        assert_eq!(slice.seed, 99);
        assert_eq!(slice.save_replay, Some(PathBuf::from("match.oareplay")));

        let dump = Cli::try_parse_from([
            "rts-soak",
            "--dump-checkpoint",
            "2000",
            "cp.oastate",
            "--seed",
            "7",
        ])
        .expect("--dump-checkpoint");
        assert_eq!(
            dump.dump_checkpoint,
            Some(vec!["2000".to_string(), "cp.oastate".to_string()])
        );
        assert_eq!(dump.seed, 7);
    }
}
