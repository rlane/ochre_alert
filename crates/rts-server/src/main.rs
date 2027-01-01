//! Authoritative game server CLI entry point for **Ochre Alert**.
//!
//! Usage:
//! - Live TLS (`wss://`, default) multiplayer server:
//!   `rts-server serve --tls-cert cert.pem --tls-key key.pem [--bind 0.0.0.0] [--port 8080] [--max-matches 8]`
//! - Local unencrypted (`ws://`) dev / test server:
//!   `rts-server serve --no-tls [--bind 0.0.0.0] [--port 8080]`
//!   (or omit `serve`: `rts-server --no-tls --port 8080`)
//! - Verify, scrub, or extract checkpoints from a recorded Zstd `.oareplay`:
//!   `rts-server replay verify match.oareplay`
//!   `rts-server replay scrub match.oareplay --tick 200`
//!   `rts-server replay extract-checkpoint match.oareplay --tick 200 --out slice.oastate`
//! - Inspect, list, or export a canonical `.oabug.json` bug report bundle:
//!   `rts-server bugreport inspect report.oabug.json [--extract-screenshot live.png]`
//!   `rts-server bugreport list [DIR]`
//!   `rts-server bugreport export match.oareplay --tick 200 --out report.oabug.json`
//! - Quick headless simulation benchmark:
//!   `rts-server benchmark --ticks 40 --units 2000`

use std::io::Read;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use clap::{Args, Parser, Subcommand};
use rts_ai::{BotDifficulty, BotProfile};
use rts_proto::{BugReportBundle, PROTOCOL_VERSION};
use rts_server::skirmish_check::{check_skirmish, limit_this_process, CheckError};
use rts_server::{
    list_bug_reports, verify_bug_report_bundle, BugReportConfig, GameServer, ReplayReader,
    ReplayStorage, ServerConfig, SkirmishUploads, TlsConfig, WebAssetsConfig,
    DEFAULT_BUG_REPORT_CORS_ORIGIN, DEFAULT_BUG_REPORT_MAX_BYTES, DEFAULT_BUG_REPORT_MAX_DISK_MB,
    DEFAULT_EMPTY_MATCH_GRACE_SECS, DEFAULT_MAX_MATCHES, DEFAULT_MAX_REPLAYS_TOTAL_BYTES,
    DEFAULT_MAX_REPLAY_BYTES, DEFAULT_MIN_FREE_DISK_BYTES, DEFAULT_STATS_LOG_INTERVAL_SECS,
    GIT_COMMIT, INVALID_RECORDING_STATUS,
};
use rts_sim::{World, DEFAULT_BATTLE_UNITS, SIM_TICK_HZ};

const DEFAULT_BIND_ADDR: &str = "0.0.0.0";
const DEFAULT_PORT: u16 = 8080;

#[derive(Debug, Parser)]
#[command(
    name = "rts-server",
    version,
    about = "Ochre Alert authoritative multiplayer game server and replay/bugreport CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    #[command(flatten)]
    serve: ServeArgs,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run the authoritative multiplayer WebSocket server (default when no subcommand is given)
    Serve(Box<ServeArgs>),
    /// Inspect, scrub, or extract checkpoints from recorded `.oareplay` files
    Replay {
        #[command(subcommand)]
        action: ReplayAction,
    },
    /// Inspect or export canonical `.oabug.json` bug report bundles
    Bugreport {
        #[command(subcommand)]
        action: BugreportAction,
    },
    /// Run a headless simulation tick benchmark
    Benchmark(BenchmarkArgs),
}

#[derive(Debug, Clone, Args)]
struct ServeArgs {
    /// IP address to bind (also accepts legacy `IP:PORT` syntax)
    #[arg(long, value_name = "ADDR", default_value = DEFAULT_BIND_ADDR)]
    bind: String,

    /// TCP port to listen on
    #[arg(long, value_name = "PORT", default_value_t = DEFAULT_PORT)]
    port: u16,

    /// Maximum concurrent open lobbies and active matches
    #[arg(
        long,
        value_name = "N",
        default_value_t = DEFAULT_MAX_MATCHES,
        value_parser = clap::value_parser!(u32).range(1..)
    )]
    max_matches: u32,

    /// Grace window (seconds) to keep an active match alive after all humans disconnect
    #[arg(long, value_name = "SECS", default_value_t = DEFAULT_EMPTY_MATCH_GRACE_SECS)]
    empty_match_grace_secs: u64,

    /// Interval (seconds) for periodic concurrent-game and CPU usage logs (`0` disables them)
    #[arg(long, value_name = "SECS", default_value_t = DEFAULT_STATS_LOG_INTERVAL_SECS)]
    stats_interval_secs: u64,

    /// Path to PEM-encoded TLS certificate chain file (required unless `--no-tls` is set)
    #[arg(long, value_name = "PATH")]
    tls_cert: Option<PathBuf>,

    /// Path to PEM-encoded TLS private key file (required unless `--no-tls` is set)
    #[arg(long, value_name = "PATH")]
    tls_key: Option<PathBuf>,

    /// Explicit opt-out from default TLS (`wss://`) to serve plain `ws://` for local dev or tests
    #[arg(long, conflicts_with_all = ["tls_cert", "tls_key"])]
    no_tls: bool,

    /// Listen on a unix socket instead of a TCP port, behind a reverse proxy
    #[arg(long, value_name = "PATH", requires = "no_tls", conflicts_with_all = ["bind", "port"])]
    listen_unix: Option<PathBuf>,

    /// Save the replay of every match in this directory. When its replays exceed 1 GB, the oldest
    /// `.oareplay` files are deleted. Matches that start with less than 1 GB of free disk space
    /// are not recorded. Its subdirectory `skirmish` gets the skirmishes that clients upload, with
    /// the same limits
    #[arg(long, value_name = "DIR", env = "OCHRE_REPLAY_DIR")]
    replay_dir: Option<PathBuf>,

    /// Maximum size of one saved replay. A longer match goes on, but its replay ends there
    #[arg(
        long,
        value_name = "MB",
        default_value_t = DEFAULT_MAX_REPLAY_BYTES >> 20,
        value_parser = clap::value_parser!(u64).range(1..=1024)
    )]
    max_replay_mb: u64,

    /// Let clients play that were built from another commit. They may show a wrong match
    #[arg(long)]
    allow_any_version: bool,

    /// Serve static web client assets from this directory on the same listener as WebSockets
    #[arg(long, value_name = "DIR", env = "OCHRE_WEB_DIR")]
    web_dir: Option<PathBuf>,

    /// Optional environment label (e.g. `dev`) injected into `index.html` when serving `--web-dir`
    #[arg(
        long,
        value_name = "LABEL",
        env = "OCHRE_ENV_LABEL",
        requires = "web_dir"
    )]
    env_label: Option<String>,

    /// Directory to store uploaded `.oabug.json` bug reports (default: `./bug-reports`)
    #[arg(long, value_name = "PATH", env = "OCHRE_BUG_REPORT_DIR")]
    bug_report_dir: Option<PathBuf>,

    /// Disable the HTTP `POST /api/bug-reports` upload endpoint
    #[arg(long, conflicts_with = "bug_report_dir")]
    no_bug_reports: bool,

    /// Maximum compressed and decompressed bug report upload size in bytes
    #[arg(long, value_name = "N", default_value_t = DEFAULT_BUG_REPORT_MAX_BYTES)]
    bug_report_max_bytes: usize,

    /// Maximum total disk usage for uploaded `.oabug.json` files (in MiB)
    #[arg(long, value_name = "N", default_value_t = DEFAULT_BUG_REPORT_MAX_DISK_MB)]
    bug_report_max_disk_mb: u64,

    /// Allowed `Access-Control-Allow-Origin` header value for `/api/bug-reports`
    #[arg(long, value_name = "ORIGIN", default_value = DEFAULT_BUG_REPORT_CORS_ORIGIN)]
    bug_report_cors_origin: String,

    /// Trust `X-Forwarded-For` header from non-loopback reverse proxies for rate limiting
    #[arg(long)]
    trust_proxy: bool,
}

#[derive(Debug, Subcommand)]
enum ReplayAction {
    /// Verify the integrity of a recorded `.oareplay` file
    Verify {
        /// Path to the `.oareplay` file
        file: PathBuf,
    },
    /// Verify and scrub a recorded `.oareplay` file to a specific tick
    Scrub {
        /// Path to the `.oareplay` file
        file: PathBuf,
        /// Simulation tick to scrub to
        #[arg(long, value_name = "T")]
        tick: u32,
    },
    /// Print what the bots thought during a recorded match
    Thoughts {
        /// Path to the `.oareplay` file
        file: PathBuf,
    },
    /// Simulate a skirmish that a client uploaded and make a replay of it. Reads the recording from
    /// the standard input. The server runs this for every upload
    CheckSkirmish {
        /// Destination `.oareplay` file path
        #[arg(long, value_name = "PATH")]
        out: PathBuf,
        /// Maximum size of the replay
        #[arg(long, value_name = "N", default_value_t = DEFAULT_MAX_REPLAY_BYTES)]
        max_bytes: u64,
    },
    /// Extract a forkable `WorldCheckpoint` (`.oastate`) from a `.oareplay` at a specific tick
    ExtractCheckpoint {
        /// Path to the `.oareplay` file
        file: PathBuf,
        /// Simulation tick to extract the checkpoint at
        #[arg(long, value_name = "T")]
        tick: u32,
        /// Destination `.oastate` file path
        #[arg(long, value_name = "PATH")]
        out: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
enum BugreportAction {
    /// Verify and inspect a `.oabug.json` bug report bundle
    Inspect {
        /// Path to the `.oabug.json` file
        file: PathBuf,
        /// Optional destination path to extract the embedded PNG screenshot
        #[arg(long, value_name = "PATH")]
        extract_screenshot: Option<PathBuf>,
    },
    /// Export a `.oabug.json` bug report bundle from a `.oareplay` file at a specific tick
    Export {
        /// Path to the input `.oareplay` file
        replay: PathBuf,
        /// Simulation tick to export
        #[arg(long, value_name = "T")]
        tick: u32,
        /// Destination `.oabug.json` file path
        #[arg(long, value_name = "PATH")]
        out: PathBuf,
    },
    /// List uploaded `.oabug.json` bug reports in a directory (newest first)
    List {
        /// Directory containing `.oabug.json` files
        #[arg(default_value = "bug-reports")]
        dir: PathBuf,
    },
}

#[derive(Debug, Args)]
struct BenchmarkArgs {
    /// Number of simulation ticks to run
    #[arg(long, value_name = "N", default_value_t = 40)]
    ticks: u32,

    /// Number of units that fight each other
    #[arg(long, value_name = "N", default_value_t = DEFAULT_BATTLE_UNITS)]
    units: usize,
}

fn resolve_bind_addr(bind: &str, port: u16) -> Result<SocketAddr, String> {
    if let Ok(ip) = bind.parse::<IpAddr>() {
        return Ok(SocketAddr::new(ip, port));
    }
    if let Ok(sa) = bind.parse::<SocketAddr>() {
        let effective_port = if port != DEFAULT_PORT {
            port
        } else {
            sa.port()
        };
        return Ok(SocketAddr::new(sa.ip(), effective_port));
    }
    Err(format!(
        "invalid --bind address '{bind}': expected an IP address (e.g. 0.0.0.0 or 127.0.0.1) or IP:PORT"
    ))
}

fn resolve_tls_config(args: &ServeArgs) -> Result<Option<TlsConfig>, String> {
    if args.no_tls {
        return Ok(None);
    }

    match (&args.tls_cert, &args.tls_key) {
        (Some(cert_path), Some(key_path)) => Ok(Some(TlsConfig {
            cert_path: cert_path.clone(),
            key_path: key_path.clone(),
        })),
        (cert, key) => {
            let missing = match (cert.is_some(), key.is_some()) {
                (false, false) => "both --tls-cert <PATH> and --tls-key <PATH>",
                (false, true) => "--tls-cert <PATH>",
                (true, false) => "--tls-key <PATH>",
                (true, true) => unreachable!(),
            };
            Err(format!(
                "TLS (wss://) is enabled by default, but {missing} was not provided.\n\
                 \n\
                 To serve encrypted wss://, pass both PEM files:\n\
                   rts-server serve --tls-cert <cert.pem> --tls-key <key.pem>\n\
                 \n\
                 To serve unencrypted ws:// for local development or automated tests, pass --no-tls:\n\
                   rts-server serve --no-tls"
            ))
        }
    }
}

fn resolve_bug_report_config(args: &ServeArgs) -> Option<BugReportConfig> {
    if args.no_bug_reports {
        return None;
    }
    let dir = args
        .bug_report_dir
        .clone()
        .unwrap_or_else(|| PathBuf::from("bug-reports"));
    let mut cfg = BugReportConfig::new(dir);
    cfg.max_bytes = args.bug_report_max_bytes;
    cfg.max_disk_bytes = args.bug_report_max_disk_mb.saturating_mul(1024 * 1024);
    cfg.cors_origin = args.bug_report_cors_origin.clone();
    cfg.trust_proxy = args.trust_proxy;
    Some(cfg)
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    match cli.command {
        Some(Command::Serve(args)) => run_serve(*args).await,
        None => run_serve(cli.serve).await,
        Some(Command::Replay { action }) => run_replay(action),
        Some(Command::Bugreport { action }) => run_bugreport(action),
        Some(Command::Benchmark(args)) => run_headless_benchmark(args.ticks, args.units),
    }
}

async fn run_serve(args: ServeArgs) {
    // First of all, because an unhandled signal would end the process.
    let mut drain_signals = DrainSignals::new();

    let bind_addr = match resolve_bind_addr(&args.bind, args.port) {
        Ok(addr) => addr,
        Err(err) => {
            eprintln!("Error: {err}");
            std::process::exit(1);
        }
    };

    let tls = match resolve_tls_config(&args) {
        Ok(t) => t,
        Err(err) => {
            eprintln!("Error: {err}");
            std::process::exit(1);
        }
    };

    let storage_in = |dir| ReplayStorage {
        dir,
        max_file_bytes: args.max_replay_mb << 20,
        max_total_bytes: DEFAULT_MAX_REPLAYS_TOTAL_BYTES,
        min_free_bytes: DEFAULT_MIN_FREE_DISK_BYTES,
    };
    let web_assets = args.web_dir.clone().map(|dir| WebAssetsConfig {
        dir,
        env_label: args.env_label.clone(),
    });
    let bug_reports = resolve_bug_report_config(&args);
    let bug_report_summary = match bug_reports.as_ref() {
        Some(br) => format!("{}", br.dir.display()),
        None => "disabled".to_string(),
    };

    let cfg = ServerConfig {
        bind_addr,
        unix_socket: args.listen_unix.clone(),
        tls,
        web_assets,
        max_matches: args.max_matches,
        empty_match_grace: Duration::from_secs(args.empty_match_grace_secs),
        allow_any_version: args.allow_any_version,
        record_replay: false,
        replay_storage: args.replay_dir.clone().map(storage_in),
        skirmish_uploads: args.replay_dir.as_ref().map(|dir| SkirmishUploads {
            program: this_program(),
            storage: storage_in(dir.join("skirmish")),
        }),
        bug_reports,
        stats_log_interval: (args.stats_interval_secs > 0)
            .then(|| Duration::from_secs(args.stats_interval_secs)),
        ..ServerConfig::default()
    };

    let handle = match GameServer::spawn(cfg).await {
        Ok(h) => h,
        Err(err) => {
            let place = match &args.listen_unix {
                Some(path) => path.display().to_string(),
                None => bind_addr.to_string(),
            };
            eprintln!("Failed to start Ochre Alert server on {place}: {err}");
            std::process::exit(1);
        }
    };

    println!(
        "Ochre Alert authoritative server listening on {} | commit={} | proto=v{} | tls={} | tick={}Hz | max_matches={} | empty_grace={}s | bug_reports={} | parallel={}",
        match &args.listen_unix {
            Some(path) => format!("unix:{}", path.display()),
            None => handle.ws_url(),
        },
        GIT_COMMIT,
        PROTOCOL_VERSION,
        handle.is_tls(),
        SIM_TICK_HZ,
        args.max_matches,
        args.empty_match_grace_secs,
        bug_report_summary,
        rts_sim::PARALLEL_ENABLED,
    );
    if let Some(dir) = &args.web_dir {
        let env_suffix = args
            .env_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map_or_else(String::new, |label| format!(" | env={label}"));
        println!(
            "Serving web assets from {} at {}{}",
            dir.display(),
            handle.http_url(),
            env_suffix,
        );
    }

    if args.allow_any_version {
        eprintln!("Warning: clients of any version can play (--allow-any-version).");
    } else if GIT_COMMIT == "unknown" {
        eprintln!(
            "Warning: this build does not know its git commit, so clients will refuse to connect. \
             Set OA_GIT_COMMIT while building, or start with --allow-any-version."
        );
    } else if GIT_COMMIT.ends_with("-dirty") {
        eprintln!(
            "Warning: this build has uncommitted changes. Clients only compare the commit, \
             so they may differ from this server."
        );
    }

    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => break,
            _ = handle.drained() => {
                println!("Drained: no matches left.");
                break;
            }
            draining = drain_signals.next() => {
                println!("{}", if draining { "Draining: no new matches." } else { "Accepting new matches." });
                handle.set_draining(draining);
            }
        }
    }
    if let Some(path) = &args.listen_unix {
        let _ = std::fs::remove_file(path);
    }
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

/// `SIGUSR1` makes the server drain: it takes no new matches and exits after the last one.
/// `SIGUSR2` takes that back.
#[cfg(unix)]
struct DrainSignals {
    drain: tokio::signal::unix::Signal,
    resume: tokio::signal::unix::Signal,
}

#[cfg(unix)]
impl DrainSignals {
    fn new() -> Self {
        use tokio::signal::unix::{signal, SignalKind};
        Self {
            drain: signal(SignalKind::user_defined1()).expect("handle SIGUSR1"),
            resume: signal(SignalKind::user_defined2()).expect("handle SIGUSR2"),
        }
    }

    /// Waits for a signal and returns whether to drain.
    async fn next(&mut self) -> bool {
        tokio::select! {
            _ = self.drain.recv() => true,
            _ = self.resume.recv() => false,
        }
    }
}

#[cfg(not(unix))]
struct DrainSignals;

#[cfg(not(unix))]
impl DrainSignals {
    fn new() -> Self {
        Self
    }

    async fn next(&mut self) -> bool {
        std::future::pending().await
    }
}

/// Where to start another process of this program.
fn this_program() -> PathBuf {
    // This also works after an update has deleted the file.
    let link = PathBuf::from("/proc/self/exe");
    if link.exists() {
        link
    } else {
        std::env::current_exe().unwrap_or_else(|_| "rts-server".into())
    }
}

fn run_check_skirmish(out: &Path, max_bytes: u64) -> Result<(), CheckError> {
    limit_this_process()?;
    let mut recording = Vec::new();
    std::io::stdin().read_to_end(&mut recording)?;
    let file = std::fs::File::create(out)?;
    check_skirmish(&recording, file, max_bytes)
}

fn run_replay(action: ReplayAction) {
    match action {
        ReplayAction::CheckSkirmish { out, max_bytes } => {
            // The server's signals to drain also reach this process, and would end it.
            let _signals = DrainSignals::new();
            match run_check_skirmish(&out, max_bytes) {
                Ok(()) => println!("The skirmish is real: {}", out.display()),
                Err(CheckError::Invalid(reason)) => {
                    println!("{reason}");
                    std::process::exit(INVALID_RECORDING_STATUS);
                }
                Err(CheckError::Io(err)) => {
                    eprintln!("Cannot check the skirmish: {err}");
                    std::process::exit(1);
                }
            }
        }
        ReplayAction::Verify { file } => run_replay_verify(&file, None),
        ReplayAction::Scrub { file, tick } => run_replay_verify(&file, Some(tick)),
        ReplayAction::Thoughts { file } => {
            let reader = ReplayReader::from_file(&file).unwrap_or_else(|err| {
                eprintln!("Failed to load replay {file:?}: {err}");
                std::process::exit(1);
            });
            let roster = &reader.header.roster;
            for thought in &reader.bot_thoughts {
                let player = roster.iter().find(|p| p.player_id == thought.player_id);
                let kind = if thought.thought.is_shift {
                    "SHIFT "
                } else {
                    "MUSING"
                };
                println!(
                    "t={:4}s | [{kind}] {} {}: {} | \"{}\"",
                    thought.tick / u32::from(reader.header.tick_hz.max(1)),
                    player.map_or("?", |p| &p.name),
                    thought.thought.tag,
                    thought.thought.why,
                    thought.thought.text
                );
            }
        }
        ReplayAction::ExtractCheckpoint { file, tick, out } => {
            let reader = match ReplayReader::from_file(&file) {
                Ok(r) => r,
                Err(err) => {
                    eprintln!("Failed to load replay {:?}: {}", file, err);
                    std::process::exit(1);
                }
            };
            match reader.extract_checkpoint_at(tick) {
                Ok((actual_tick, cp_bytes)) => {
                    let restored = match World::from_checkpoint_bytes(&cp_bytes) {
                        Ok(w) => w,
                        Err(err) => {
                            eprintln!("Extracted checkpoint failed validation: {}", err);
                            std::process::exit(1);
                        }
                    };
                    if let Some(parent) = out.parent() {
                        if !parent.as_os_str().is_empty() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                    }
                    if let Err(err) = std::fs::write(&out, &cp_bytes) {
                        eprintln!("Failed to write checkpoint {:?}: {}", out, err);
                        std::process::exit(1);
                    }
                    println!(
                        "Extracted Ochre Alert checkpoint: {:?} -> {:?} | tick={} | bytes={} | units={} | buildings={} | scrap={}",
                        file,
                        out,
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
                        tick, file, err
                    );
                    std::process::exit(1);
                }
            }
        }
    }
}

fn run_replay_verify(path: &PathBuf, scrub_tick: Option<u32>) {
    match ReplayReader::from_file(path).and_then(|r| {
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
}

fn run_bugreport(action: BugreportAction) {
    match action {
        BugreportAction::Inspect {
            file,
            extract_screenshot,
        } => {
            let json = match std::fs::read_to_string(&file) {
                Ok(s) => s,
                Err(err) => {
                    eprintln!("Failed to read bug report {:?}: {}", file, err);
                    std::process::exit(1);
                }
            };
            let bundle = match BugReportBundle::from_json(&json) {
                Ok(b) => b,
                Err(err) => {
                    eprintln!("Invalid bug report {:?}: {}", file, err);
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
                        file,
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
                                    file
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
                    eprintln!("Bug report verification failed for {:?}: {}", file, err);
                    std::process::exit(1);
                }
            }
        }
        BugreportAction::Export { replay, tick, out } => {
            let raw_bytes = match std::fs::read(&replay) {
                Ok(b) => b,
                Err(err) => {
                    eprintln!("Failed to read replay {:?}: {}", replay, err);
                    std::process::exit(1);
                }
            };
            let reader = match ReplayReader::from_zstd_bytes(&raw_bytes) {
                Ok(r) => r,
                Err(err) => {
                    eprintln!("Failed to decode replay {:?}: {}", replay, err);
                    std::process::exit(1);
                }
            };
            let bundle = match reader.export_bug_report_at(
                tick,
                Some(&raw_bytes),
                serde_json::json!({ "source": "rts-server-cli" }),
            ) {
                Ok(b) => b,
                Err(err) => {
                    eprintln!(
                        "Failed to export bug report at tick {} from {:?}: {}",
                        tick, replay, err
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
            if let Some(parent) = out.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = std::fs::create_dir_all(parent);
                }
            }
            if let Err(err) = std::fs::write(&out, &json) {
                eprintln!("Failed to write bug report {:?}: {}", out, err);
                std::process::exit(1);
            }
            println!(
                "Exported Ochre Alert bug report: {:?} -> {:?} | tick={} | bytes={} | cmds={}",
                replay,
                out,
                bundle.tick,
                json.len(),
                bundle.replay_commands.len(),
            );
        }
        BugreportAction::List { dir } => match list_bug_reports(&dir) {
            Ok(entries) => {
                if entries.is_empty() {
                    println!("No bug reports found in {:?}.", dir);
                } else {
                    println!(
                        "{:<46} {:>9}  {:<11} {:>6}  {:<8} DESCRIPTION",
                        "FILE", "SIZE", "MODE", "TICK", "COMMIT"
                    );
                    for entry in entries {
                        let size_kb = format!("{:.1} KB", entry.size_bytes as f64 / 1024.0);
                        let commit = entry.git_commit.as_deref().unwrap_or("-");
                        println!(
                            "{:<46} {:>9}  {:<11} {:>6}  {:<8} {}",
                            entry.filename,
                            size_kb,
                            entry.mode,
                            entry.tick,
                            commit,
                            entry.description,
                        );
                    }
                }
            }
            Err(err) => {
                eprintln!("Failed to list bug reports in {:?}: {}", dir, err);
                std::process::exit(1);
            }
        },
    }
}

fn run_headless_benchmark(ticks: u32, unit_count: usize) {
    let mut world = World::new_battle(42, unit_count);
    let mut bot = BotProfile::default().instantiate(1, 1, BotDifficulty::Normal);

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

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn clap_cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn default_serve_and_explicit_serve_parse_cleanly() {
        let cli = Cli::try_parse_from(["rts-server"]).expect("default serve parses");
        assert!(cli.command.is_none());
        assert_eq!(cli.serve.bind, "0.0.0.0");
        assert_eq!(cli.serve.port, 8080);
        assert_eq!(cli.serve.max_matches, DEFAULT_MAX_MATCHES);
        assert_eq!(
            cli.serve.empty_match_grace_secs,
            DEFAULT_EMPTY_MATCH_GRACE_SECS
        );
        assert!(!cli.serve.no_tls);
        assert!(resolve_tls_config(&cli.serve).is_err());

        let cli_tls = Cli::try_parse_from([
            "rts-server",
            "serve",
            "--bind",
            "127.0.0.1",
            "--port",
            "9443",
            "--max-matches",
            "4",
            "--empty-match-grace-secs",
            "120",
            "--tls-cert",
            "cert.pem",
            "--tls-key",
            "key.pem",
        ])
        .expect("explicit serve with TLS parses");
        match cli_tls.command {
            Some(Command::Serve(args)) => {
                assert_eq!(
                    resolve_bind_addr(&args.bind, args.port).unwrap(),
                    "127.0.0.1:9443".parse::<SocketAddr>().unwrap()
                );
                assert_eq!(args.max_matches, 4);
                assert_eq!(args.empty_match_grace_secs, 120);
                let tls = resolve_tls_config(&args)
                    .expect("valid tls config")
                    .expect("tls enabled");
                assert_eq!(tls.cert_path, PathBuf::from("cert.pem"));
                assert_eq!(tls.key_path, PathBuf::from("key.pem"));
            }
            other => panic!("expected Serve subcommand, got {other:?}"),
        }

        let cli_no_tls =
            Cli::try_parse_from(["rts-server", "--no-tls", "--port", "18080"]).expect("no-tls");
        assert!(cli_no_tls.serve.no_tls);
        assert!(resolve_tls_config(&cli_no_tls.serve).unwrap().is_none());
        assert_eq!(
            resolve_bind_addr(&cli_no_tls.serve.bind, cli_no_tls.serve.port).unwrap(),
            "0.0.0.0:18080".parse::<SocketAddr>().unwrap()
        );
    }

    #[test]
    fn obsolete_serve_flags_are_rejected() {
        for bad_args in [
            vec!["rts-server", "--players", "4"],
            vec!["rts-server", "--max-players", "8"],
            vec!["rts-server", "--teams", "2"],
            vec!["rts-server", "--seed", "42"],
            vec!["rts-server", "--auto-start"],
            vec!["rts-server", "--ai-profile", "opus_med"],
            vec!["rts-server", "--no-ai-backfill"],
            vec!["rts-server", "--tick-hz", "20"],
            vec!["rts-server", "--replay", "out.oareplay"],
            vec!["rts-server", "serve", "--no-tls", "--tls-cert", "cert.pem"],
        ] {
            assert!(
                Cli::try_parse_from(&bad_args).is_err(),
                "expected {:?} to be rejected",
                bad_args
            );
        }
    }

    #[test]
    fn replay_bugreport_and_benchmark_subcommands_parse() {
        assert!(matches!(
            Cli::try_parse_from(["rts-server", "replay", "verify", "a.oareplay"])
                .unwrap()
                .command,
            Some(Command::Replay {
                action: ReplayAction::Verify { .. }
            })
        ));
        assert!(matches!(
            Cli::try_parse_from([
                "rts-server",
                "replay",
                "scrub",
                "a.oareplay",
                "--tick",
                "50"
            ])
            .unwrap()
            .command,
            Some(Command::Replay {
                action: ReplayAction::Scrub { tick: 50, .. }
            })
        ));
        assert!(matches!(
            Cli::try_parse_from([
                "rts-server",
                "replay",
                "extract-checkpoint",
                "a.oareplay",
                "--tick",
                "50",
                "--out",
                "slice.oastate"
            ])
            .unwrap()
            .command,
            Some(Command::Replay {
                action: ReplayAction::ExtractCheckpoint { tick: 50, .. }
            })
        ));
        assert!(matches!(
            Cli::try_parse_from([
                "rts-server",
                "bugreport",
                "inspect",
                "r.oabug.json",
                "--extract-screenshot",
                "shot.png"
            ])
            .unwrap()
            .command,
            Some(Command::Bugreport {
                action: BugreportAction::Inspect {
                    extract_screenshot: Some(_),
                    ..
                }
            })
        ));
        assert!(matches!(
            Cli::try_parse_from([
                "rts-server",
                "bugreport",
                "export",
                "a.oareplay",
                "--tick",
                "100",
                "--out",
                "r.oabug.json"
            ])
            .unwrap()
            .command,
            Some(Command::Bugreport {
                action: BugreportAction::Export { tick: 100, .. }
            })
        ));
        assert!(matches!(
            Cli::try_parse_from(["rts-server", "bugreport", "list"])
                .unwrap()
                .command,
            Some(Command::Bugreport {
                action: BugreportAction::List { ref dir }
            }) if dir == &PathBuf::from("bug-reports")
        ));
        assert!(matches!(
            Cli::try_parse_from(["rts-server", "bugreport", "list", "/tmp/reports"])
                .unwrap()
                .command,
            Some(Command::Bugreport {
                action: BugreportAction::List { ref dir }
            }) if dir == &PathBuf::from("/tmp/reports")
        ));
        assert!(
            Cli::try_parse_from([
                "rts-server",
                "--no-tls",
                "--no-bug-reports",
                "--bug-report-dir",
                "x"
            ])
            .is_err(),
            "--no-bug-reports must conflict with --bug-report-dir"
        );
        let br_cli = Cli::try_parse_from([
            "rts-server",
            "--no-tls",
            "--bug-report-dir",
            "/tmp/br",
            "--bug-report-max-bytes",
            "1024",
            "--bug-report-max-disk-mb",
            "50",
            "--bug-report-cors-origin",
            "https://example.com",
            "--trust-proxy",
        ])
        .expect("bug report flags parse");
        let br_cfg = resolve_bug_report_config(&br_cli.serve).expect("enabled");
        assert_eq!(br_cfg.dir, PathBuf::from("/tmp/br"));
        assert_eq!(br_cfg.max_bytes, 1024);
        assert_eq!(br_cfg.max_disk_bytes, 50 * 1024 * 1024);
        assert_eq!(br_cfg.cors_origin, "https://example.com");
        assert!(br_cfg.trust_proxy);
        assert!(matches!(
            Cli::try_parse_from(["rts-server", "benchmark", "--ticks", "20", "--units", "500"])
                .unwrap()
                .command,
            Some(Command::Benchmark(BenchmarkArgs {
                ticks: 20,
                units: 500
            }))
        ));
    }
}
