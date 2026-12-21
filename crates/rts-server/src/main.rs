//! Authoritative game server CLI entry point for **Ochre Alert**.
//!
//! Usage:
//! - Live WebSocket server (default 20 Hz, port 8080, up to 8 concurrent matches):
//!   `rts-server --port 8080 --max-matches 8 --tick-hz 20 --players 32 --teams 2`
//! - Legacy bind syntax is also supported:
//!   `rts-server --bind 0.0.0.0:9001 --tick-hz 20 --max-players 32 --teams 2 --replay match.oareplay`
//! - Verify & scrub a recorded Zstd replay:
//!   `rts-server --verify-replay match.oareplay [--scrub-tick 200]`
//! - Extract a forkable `WorldCheckpoint` (`.oastate`) from a recorded replay at tick `T`:
//!   `rts-server --extract-checkpoint match.oareplay --tick 200 --out slice.oastate`
//! - Export or inspect a canonical `.oabug.json` bug report bundle:
//!   `rts-server --export-bug-report match.oareplay --tick 200 --out report.oabug.json`
//!   `rts-server --inspect-bug-report report.oabug.json [--extract-screenshot live.png]`
//! - Quick headless simulation benchmark:
//!   `rts-server --benchmark --ticks 40 --units 2000`

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use rts_ai::{BotDifficulty, SkirmishBot};
use rts_proto::{BugReportBundle, LobbyConfigData, PROTOCOL_VERSION};
use rts_server::{
    verify_bug_report_bundle, GameServer, ReplayReader, ServerConfig,
    DEFAULT_EMPTY_MATCH_GRACE_SECS, DEFAULT_MAX_MATCHES,
};
use rts_sim::{World, DEFAULT_DEMO_UNITS, SIM_TICK_HZ};

#[tokio::main]
async fn main() {
    let mut bind_addr: SocketAddr = "0.0.0.0:8080".parse().expect("valid default bind");
    let mut tick_hz: u32 = SIM_TICK_HZ;
    let mut max_matches: u32 = DEFAULT_MAX_MATCHES;
    let mut empty_match_grace_secs: u64 = DEFAULT_EMPTY_MATCH_GRACE_SECS;
    let mut max_players: u8 = 32;
    let mut team_count: u8 = 2;
    let mut map_seed: u64 = 42;
    let mut auto_start = false;
    let mut ai_backfill = true;
    let mut ai_profile = "standard".to_string();
    let mut replay_path: Option<PathBuf> = None;
    let mut verify_replay: Option<PathBuf> = None;
    let mut scrub_tick: Option<u32> = None;
    let mut extract_checkpoint: Option<PathBuf> = None;
    let mut export_bug_report: Option<PathBuf> = None;
    let mut inspect_bug_report: Option<PathBuf> = None;
    let mut extract_screenshot: Option<PathBuf> = None;
    let mut extract_tick: Option<u32> = None;
    let mut extract_out: Option<PathBuf> = None;
    let mut benchmark_mode = false;
    let mut bench_ticks: u32 = 40;
    let mut bench_units: usize = DEFAULT_DEMO_UNITS;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bind" => {
                if let Some(v) = args.next().and_then(|s| s.parse().ok()) {
                    bind_addr = v;
                }
            }
            "--port" => {
                if let Some(port) = args.next().and_then(|s| s.parse::<u16>().ok()) {
                    bind_addr.set_port(port);
                }
            }
            "--max-matches" => {
                if let Some(v) = args.next().and_then(|s| s.parse::<u32>().ok()) {
                    max_matches = v.max(1);
                }
            }
            "--empty-match-grace-secs" => {
                if let Some(v) = args.next().and_then(|s| s.parse::<u64>().ok()) {
                    empty_match_grace_secs = v;
                }
            }
            "--tick-hz" => {
                if let Some(v) = args.next().and_then(|s| s.parse::<u32>().ok()) {
                    tick_hz = v.clamp(1, 1000);
                }
            }
            "--max-players" | "--players" => {
                if let Some(v) = args.next().and_then(|s| s.parse::<u8>().ok()) {
                    max_players = v.clamp(2, 32);
                }
            }
            "--auto-start" => {
                auto_start = true;
            }
            "--teams" => {
                if let Some(v) = args.next().and_then(|s| s.parse::<u8>().ok()) {
                    team_count = v.clamp(2, 32);
                }
            }
            "--seed" => {
                if let Some(v) = args.next().and_then(|s| s.parse().ok()) {
                    map_seed = v;
                }
            }
            "--no-ai-backfill" => {
                ai_backfill = false;
            }
            "--ai-profile" => {
                if let Some(v) = args.next() {
                    ai_profile = v;
                }
            }
            "--replay" => {
                if let Some(v) = args.next() {
                    replay_path = Some(PathBuf::from(v));
                }
            }
            "--verify-replay" => {
                if let Some(v) = args.next() {
                    verify_replay = Some(PathBuf::from(v));
                }
            }
            "--scrub-tick" => {
                if let Some(v) = args.next().and_then(|s| s.parse().ok()) {
                    scrub_tick = Some(v);
                }
            }
            "--extract-checkpoint" => {
                if let Some(v) = args.next() {
                    extract_checkpoint = Some(PathBuf::from(v));
                }
            }
            "--export-bug-report" => {
                if let Some(v) = args.next() {
                    export_bug_report = Some(PathBuf::from(v));
                }
            }
            "--inspect-bug-report" => {
                if let Some(v) = args.next() {
                    inspect_bug_report = Some(PathBuf::from(v));
                }
            }
            "--extract-screenshot" => {
                if let Some(v) = args.next() {
                    extract_screenshot = Some(PathBuf::from(v));
                }
            }
            "--tick" => {
                if let Some(v) = args.next().and_then(|s| s.parse().ok()) {
                    extract_tick = Some(v);
                }
            }
            "--out" => {
                if let Some(v) = args.next() {
                    extract_out = Some(PathBuf::from(v));
                }
            }
            "--benchmark" => {
                benchmark_mode = true;
            }
            "--ticks" => {
                if let Some(v) = args.next().and_then(|s| s.parse().ok()) {
                    bench_ticks = v;
                }
            }
            "--units" => {
                if let Some(v) = args.next().and_then(|s| s.parse().ok()) {
                    bench_units = v;
                }
            }
            _ => {}
        }
    }

    if let Some(bug_path) = inspect_bug_report {
        let json = match std::fs::read_to_string(&bug_path) {
            Ok(s) => s,
            Err(err) => {
                eprintln!("Failed to read bug report {:?}: {}", bug_path, err);
                std::process::exit(1);
            }
        };
        let bundle = match BugReportBundle::from_json(&json) {
            Ok(b) => b,
            Err(err) => {
                eprintln!("Invalid bug report {:?}: {}", bug_path, err);
                std::process::exit(1);
            }
        };
        match verify_bug_report_bundle(&bundle) {
            Ok(v) => {
                let desc_display = if v.description.trim().is_empty() {
                    "<none>"
                } else {
                    v.description.trim()
                };
                let commit_display = v.git_commit.as_deref().unwrap_or("<unknown>");
                let screenshot_status = match &v.screenshot_png_bytes {
                    Some(png) => format!("present ({} bytes)", png.len()),
                    None => "none".to_string(),
                };

                println!("Description: {}", desc_display);
                println!(
                    "Ochre Alert bug report verified: {:?} | commit={} | mode={} | seed={} | tick={} | units={} | buildings={} | scrap={} | wire_cmds={} | sim_cmds={} | replayed={} | server_replay={} | screenshot={} | recent_errors={}",
                    bug_path,
                    commit_display,
                    v.mode,
                    v.map_seed,
                    v.tick,
                    v.unit_count,
                    v.building_count,
                    v.scrap_count,
                    v.replay_command_count,
                    v.replay_sim_command_count,
                    v.replayed_from_initial,
                    v.server_replay_verified,
                    screenshot_status,
                    v.recent_errors.len(),
                );

                if let Some(ref png_out) = extract_screenshot {
                    match &v.screenshot_png_bytes {
                        Some(png) => {
                            if let Some(parent) = png_out.parent() {
                                if !parent.as_os_str().is_empty() {
                                    let _ = std::fs::create_dir_all(parent);
                                }
                            }
                            if let Err(err) = std::fs::write(png_out, png) {
                                eprintln!(
                                    "Failed to write extracted screenshot {:?}: {}",
                                    png_out, err
                                );
                                std::process::exit(1);
                            }
                            println!(
                                "Extracted screenshot PNG: {:?} ({} bytes)",
                                png_out,
                                png.len()
                            );
                        }
                        None => {
                            eprintln!(
                                "No embedded screenshot_png_b64 in bug report {:?}",
                                bug_path
                            );
                            std::process::exit(1);
                        }
                    }
                }

                if !v.recent_errors.is_empty() {
                    println!("Recent client errors ({}):", v.recent_errors.len());
                    for err_line in v.recent_errors.iter().take(10) {
                        println!("  - {}", err_line);
                    }
                }

                if !v.selected_entity_diagnostics.is_empty() {
                    println!(
                        "Selected entity diagnostics ({}):",
                        v.selected_entity_diagnostics.len()
                    );
                    for line in &v.selected_entity_diagnostics {
                        println!("  {}", line);
                    }
                }
            }
            Err(err) => {
                eprintln!("Bug report verification failed for {:?}: {}", bug_path, err);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(replay_in) = export_bug_report {
        let Some(out_path) = extract_out else {
            eprintln!(
                "Usage: rts-server --export-bug-report <in.oareplay> --tick <T> --out <report.oabug.json>"
            );
            std::process::exit(1);
        };
        let raw_bytes = match std::fs::read(&replay_in) {
            Ok(b) => b,
            Err(err) => {
                eprintln!("Failed to read replay {:?}: {}", replay_in, err);
                std::process::exit(1);
            }
        };
        let reader = match ReplayReader::from_zstd_bytes(&raw_bytes) {
            Ok(r) => r,
            Err(err) => {
                eprintln!("Failed to decode replay {:?}: {}", replay_in, err);
                std::process::exit(1);
            }
        };
        let target_tick = extract_tick.unwrap_or_else(|| reader.last_tick().unwrap_or(0) / 2);
        let bundle = match reader.export_bug_report_at(
            target_tick,
            Some(&raw_bytes),
            serde_json::json!({ "source": "rts-server-cli" }),
        ) {
            Ok(b) => b,
            Err(err) => {
                eprintln!(
                    "Failed to export bug report at tick {} from {:?}: {}",
                    target_tick, replay_in, err
                );
                std::process::exit(1);
            }
        };
        let json = match bundle.to_json_pretty() {
            Ok(s) => s,
            Err(err) => {
                eprintln!("Failed to serialize bug report: {}", err);
                std::process::exit(1);
            }
        };
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        if let Err(err) = std::fs::write(&out_path, &json) {
            eprintln!("Failed to write bug report {:?}: {}", out_path, err);
            std::process::exit(1);
        }
        println!(
            "Exported Ochre Alert bug report: {:?} -> {:?} | tick={} | bytes={} | cmds={}",
            replay_in,
            out_path,
            bundle.tick,
            json.len(),
            bundle.replay_commands.len(),
        );
        return;
    }

    if let Some(replay_in) = extract_checkpoint {
        let Some(out_path) = extract_out else {
            eprintln!(
                "Usage: rts-server --extract-checkpoint <in.oareplay> --tick <T> --out <slice.oastate>"
            );
            std::process::exit(1);
        };
        let reader = match ReplayReader::from_file(&replay_in) {
            Ok(r) => r,
            Err(err) => {
                eprintln!("Failed to load replay {:?}: {}", replay_in, err);
                std::process::exit(1);
            }
        };
        let target_tick = extract_tick.unwrap_or_else(|| reader.last_tick().unwrap_or(0) / 2);
        match reader.extract_checkpoint_at(target_tick) {
            Ok((actual_tick, cp_bytes)) => {
                let restored = match World::from_checkpoint_bytes(&cp_bytes) {
                    Ok(w) => w,
                    Err(err) => {
                        eprintln!("Extracted checkpoint failed validation: {}", err);
                        std::process::exit(1);
                    }
                };
                if let Some(parent) = out_path.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                if let Err(err) = std::fs::write(&out_path, &cp_bytes) {
                    eprintln!("Failed to write checkpoint {:?}: {}", out_path, err);
                    std::process::exit(1);
                }
                println!(
                    "Extracted Ochre Alert checkpoint: {:?} -> {:?} | tick={} | bytes={} | units={} | buildings={} | scrap={}",
                    replay_in,
                    out_path,
                    actual_tick,
                    cp_bytes.len(),
                    restored.units.len(),
                    restored.buildings.len(),
                    restored.scrap.len(),
                );
            }
            Err(err) => {
                eprintln!(
                    "Failed to extract checkpoint at tick {} from {:?}: {}",
                    target_tick, replay_in, err
                );
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(path) = verify_replay {
        match ReplayReader::from_file(&path).and_then(|r| {
            let summary = r.verify_integrity()?;
            let scrubbed = if let Some(t) = scrub_tick {
                Some(r.scrub_to_tick(t)?)
            } else {
                None
            };
            Ok((summary, scrubbed))
        }) {
            Ok((summary, scrubbed)) => {
                println!(
                    "Ochre Alert replay verified: {:?} | seed={} | map={}x{} | keyframes={} | checkpoints={} | deltas={} | cmds={} | ticks={}..={} | final_units={} | final_bldgs={} | ended={}",
                    path,
                    summary.map_seed,
                    summary.map_width,
                    summary.map_height,
                    summary.keyframe_count,
                    summary.checkpoint_count,
                    summary.delta_count,
                    summary.command_count,
                    summary.first_tick,
                    summary.last_tick,
                    summary.final_unit_count,
                    summary.final_building_count,
                    summary.match_ended,
                );
                if let Some(view) = scrubbed {
                    println!(
                        "  scrubbed tick={} | units={} | buildings={} | scrap={}",
                        view.tick,
                        view.units.len(),
                        view.buildings.len(),
                        view.scrap.len()
                    );
                }
            }
            Err(err) => {
                eprintln!("Replay verification failed for {:?}: {}", path, err);
                std::process::exit(1);
            }
        }
        return;
    }

    if benchmark_mode {
        run_headless_benchmark(bench_ticks, bench_units);
        return;
    }

    let cfg = ServerConfig {
        bind_addr,
        tick_interval: Duration::from_secs_f64(1.0 / (tick_hz as f64)),
        max_matches,
        empty_match_grace: Duration::from_secs(empty_match_grace_secs),
        auto_start_when_full: auto_start,
        default_lobby: LobbyConfigData {
            map_seed,
            team_count,
            max_players,
            ai_backfill,
            ai_profile,
            ..LobbyConfigData::default()
        },
        record_replay: replay_path.is_some(),
        replay_output_path: replay_path.clone(),
        ..ServerConfig::default()
    };

    let handle = match GameServer::spawn(cfg).await {
        Ok(h) => h,
        Err(err) => {
            eprintln!("Failed to start Ochre Alert server on {}: {}", bind_addr, err);
            std::process::exit(1);
        }
    };

    println!(
        "Ochre Alert authoritative server listening on {} | proto=v{} | tick={}Hz | max_matches={} | empty_grace={}s | max_players={} | teams={} | parallel={}",
        handle.ws_url(),
        PROTOCOL_VERSION,
        tick_hz,
        max_matches,
        empty_match_grace_secs,
        max_players,
        team_count,
        rts_sim::PARALLEL_ENABLED,
    );

    let _ = tokio::signal::ctrl_c().await;
    println!("Shutting down Ochre Alert server...");
    let report = handle.shutdown().await;
    println!(
        "Stopped cleanly | ticks={} | p50={:.2}ms | p95={:.2}ms | p99={:.2}ms | sent={} B | reconnects={}",
        report.metrics.ticks_executed,
        report.metrics.p50_tick_ms(),
        report.metrics.p95_tick_ms(),
        report.metrics.p99_tick_ms(),
        report.metrics.bytes_sent_total,
        report.metrics.reconnects_completed,
    );
}

fn run_headless_benchmark(ticks: u32, unit_count: usize) {
    let mut world = World::new_phase0_demo(42, unit_count);
    let mut bot = SkirmishBot::new(1, 1, BotDifficulty::Normal);

    let start = Instant::now();
    for _ in 0..ticks {
        let cmds = bot.think_player_commands(&world);
        for cmd in cmds {
            world.apply_player_command(cmd);
        }
        world.step();
    }
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    let avg_ms = if ticks > 0 {
        elapsed_ms / (ticks as f64)
    } else {
        0.0
    };

    println!(
        "rts-server headless benchmark | proto=v{} | rate={}Hz | parallel={} | map={}x{} | units={} | buildings={} | scrap={} | ticks={} | total={:.2}ms | avg={:.3}ms/tick",
        PROTOCOL_VERSION,
        SIM_TICK_HZ,
        rts_sim::PARALLEL_ENABLED,
        world.terrain.width,
        world.terrain.height,
        world.units.len(),
        world.buildings.len(),
        world.scrap.len(),
        ticks,
        elapsed_ms,
        avg_ms,
    );
}
