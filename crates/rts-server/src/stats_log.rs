//! Structured `key=value` telemetry logging for extracting server and gameplay statistics.
//!
//! Every emitted line begins with `event=<name>` and uses whitespace-free values so log
//! processors can parse lines by splitting on whitespace and `split_once('=')`.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use rts_ai::BotDifficulty;
use rts_proto::MatchEndReason;
use tokio::sync::mpsc;

/// Maximum per-interval tick duration samples kept for p50/p95 computation.
const MAX_INTERVAL_TICK_SAMPLES: usize = 20_000;

/// Why a running match ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MatchFinishReason {
    Elimination,
    Draw,
    TickLimit,
    Surrender,
    Abandoned,
    Shutdown,
}

impl MatchFinishReason {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Elimination => "elimination",
            Self::Draw => "draw",
            Self::TickLimit => "tick_limit",
            Self::Surrender => "surrender",
            Self::Abandoned => "abandoned",
            Self::Shutdown => "shutdown",
        }
    }

    pub(crate) const fn from_end(reason: MatchEndReason, winning_team: u8) -> Self {
        match reason {
            MatchEndReason::Elimination if winning_team == 255 => Self::Draw,
            MatchEndReason::Elimination => Self::Elimination,
            MatchEndReason::TickLimit => Self::TickLimit,
            MatchEndReason::Surrender => Self::Surrender,
        }
    }
}

/// Why an open lobby closed without starting a match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LobbyCloseReason {
    Empty,
    Shutdown,
}

impl LobbyCloseReason {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Shutdown => "shutdown",
        }
    }
}

/// Why a `create_match` request was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LobbyRejectReason {
    Draining,
    ServerFull,
}

impl LobbyRejectReason {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Draining => "draining",
            Self::ServerFull => "server_full",
        }
    }
}

pub(crate) const fn difficulty_name(ai_difficulty: u8) -> &'static str {
    match BotDifficulty::from_u8(ai_difficulty) {
        BotDifficulty::Easy => "easy",
        BotDifficulty::Normal => "normal",
        BotDifficulty::Hard => "hard",
        BotDifficulty::Brutal => "brutal",
    }
}

pub(crate) fn cpu_cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

#[cfg(unix)]
pub(crate) fn process_cpu_time() -> Option<Duration> {
    let ts = rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime);
    Duration::try_from(ts).ok()
}

#[cfg(not(unix))]
pub(crate) fn process_cpu_time() -> Option<Duration> {
    None
}

#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SystemCpuTicks {
    total: u64,
    idle: u64,
}

#[cfg(any(target_os = "linux", test))]
fn parse_proc_stat_cpu(contents: &str) -> Option<SystemCpuTicks> {
    let first_line = contents.lines().next()?;
    let mut parts = first_line.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    // Columns after "cpu": user, nice, system, idle, iowait, irq, softirq, steal.
    // Linux already folds guest/guest_nice (columns 9-10) into user/nice, so stop at 8.
    let mut cols = [0u64; 8];
    let mut count = 0usize;
    for (dst, raw) in cols.iter_mut().zip(parts) {
        *dst = raw.parse().ok()?;
        count += 1;
    }
    if count < 4 {
        return None;
    }
    let total = cols.iter().sum();
    let idle = cols[3].saturating_add(cols[4]);
    Some(SystemCpuTicks { total, idle })
}

#[cfg(any(target_os = "linux", test))]
fn compute_sys_cpu_pct(prev: SystemCpuTicks, curr: SystemCpuTicks) -> Option<f64> {
    let total_delta = curr.total.checked_sub(prev.total)?;
    if total_delta == 0 {
        return None;
    }
    let idle_delta = curr.idle.saturating_sub(prev.idle).min(total_delta);
    Some(((total_delta - idle_delta) as f64 / total_delta as f64) * 100.0)
}

#[cfg(target_os = "linux")]
fn read_system_cpu_ticks() -> Option<SystemCpuTicks> {
    let contents = std::fs::read_to_string("/proc/stat").ok()?;
    parse_proc_stat_cpu(&contents)
}

#[derive(Debug, Clone, Copy)]
struct CpuSample {
    wall_secs: f64,
    proc_cpu_pct: Option<f64>,
    sys_cpu_pct: Option<f64>,
}

struct CpuSampler {
    last_wall: Instant,
    last_proc_cpu: Option<Duration>,
    #[cfg(target_os = "linux")]
    last_sys_cpu: Option<SystemCpuTicks>,
}

impl CpuSampler {
    fn new() -> Self {
        Self {
            last_wall: Instant::now(),
            last_proc_cpu: process_cpu_time(),
            #[cfg(target_os = "linux")]
            last_sys_cpu: read_system_cpu_ticks(),
        }
    }

    fn sample(&mut self) -> CpuSample {
        let now = Instant::now();
        let wall_secs = now.saturating_duration_since(self.last_wall).as_secs_f64();
        self.last_wall = now;

        let curr_proc = process_cpu_time();
        let proc_cpu_pct = match (self.last_proc_cpu, curr_proc) {
            (Some(prev), Some(curr)) if wall_secs > 0.0 => curr
                .checked_sub(prev)
                .map(|delta| (delta.as_secs_f64() / wall_secs) * 100.0),
            _ => None,
        };
        self.last_proc_cpu = curr_proc;

        #[cfg(target_os = "linux")]
        let sys_cpu_pct = {
            let curr_sys = read_system_cpu_ticks();
            let pct = match (self.last_sys_cpu, curr_sys) {
                (Some(prev), Some(curr)) => compute_sys_cpu_pct(prev, curr),
                _ => None,
            };
            self.last_sys_cpu = curr_sys;
            pct
        };
        #[cfg(not(target_os = "linux"))]
        let sys_cpu_pct = None;

        CpuSample {
            wall_secs,
            proc_cpu_pct,
            sys_cpu_pct,
        }
    }
}

pub(crate) struct MatchStartLog<'a> {
    pub match_id: u32,
    pub map_id: &'a str,
    pub map_size: &'a str,
    pub map_width: u16,
    pub map_height: u16,
    pub seed: u64,
    pub teams: u8,
    pub players: usize,
    pub humans: usize,
    pub bots: usize,
    pub spectators: usize,
    pub ai_difficulty: u8,
    pub bot_profiles: &'a [(u8, u8, String)],
    pub lobby_wait_secs: f64,
    pub running_matches: usize,
    pub open_lobbies: usize,
    pub connections: usize,
}

pub(crate) struct MatchFinishLog<'a> {
    pub match_id: u32,
    pub reason: MatchFinishReason,
    pub winner_team: Option<u8>,
    pub winner_kind: &'static str,
    pub map_id: &'a str,
    pub map_size: &'a str,
    pub teams: u8,
    pub players: usize,
    pub humans: usize,
    pub connected_humans: usize,
    pub bots: usize,
    pub spectators: usize,
    pub ticks: u32,
    pub game_secs: f64,
    pub wall_secs: f64,
    pub tick_avg_ms: f64,
    pub tick_max_ms: f64,
    pub reconnects: u32,
    pub running_matches: usize,
    pub open_lobbies: usize,
    pub connections: usize,
}

pub(crate) struct StatusSnapshot {
    pub running_matches: usize,
    pub open_lobbies: usize,
    pub connections: usize,
    pub humans: usize,
    pub connected_humans: usize,
    pub bots: usize,
    pub spectators: usize,
    pub units: usize,
    pub bytes_sent_total: u64,
}

pub(crate) struct StatsTracker {
    started_at: Instant,
    cpu: CpuSampler,
    sink: Option<mpsc::UnboundedSender<String>>,
    total_matches_started: u64,
    total_matches_finished: u64,
    lifetime_peak_running_matches: usize,
    total_ticks: u64,
    interval_peak_running_matches: usize,
    interval_ticks: u64,
    interval_tick_durations_ms: Vec<f64>,
    interval_tick_max_ms: f64,
    last_bytes_sent_total: u64,
}

impl StatsTracker {
    pub(crate) fn new(sink: Option<mpsc::UnboundedSender<String>>) -> Self {
        Self {
            started_at: Instant::now(),
            cpu: CpuSampler::new(),
            sink,
            total_matches_started: 0,
            total_matches_finished: 0,
            lifetime_peak_running_matches: 0,
            total_ticks: 0,
            interval_peak_running_matches: 0,
            interval_ticks: 0,
            interval_tick_durations_ms: Vec::new(),
            interval_tick_max_ms: 0.0,
            last_bytes_sent_total: 0,
        }
    }

    fn emit(&self, line: String) {
        println!("{line}");
        if let Some(sink) = &self.sink {
            let _ = sink.send(line);
        }
    }

    pub(crate) fn record_tick(&mut self, duration_ms: f64) {
        self.total_ticks = self.total_ticks.saturating_add(1);
        self.interval_ticks = self.interval_ticks.saturating_add(1);
        if duration_ms > self.interval_tick_max_ms {
            self.interval_tick_max_ms = duration_ms;
        }
        if self.interval_tick_durations_ms.len() < MAX_INTERVAL_TICK_SAMPLES {
            self.interval_tick_durations_ms.push(duration_ms);
        }
    }

    pub(crate) fn log_server_started(
        &self,
        commit: &str,
        proto: u16,
        tick_hz: u16,
        max_matches: u32,
        parallel: bool,
        stats_interval: Option<Duration>,
    ) {
        let interval_secs = stats_interval.map_or(0.0, |d| d.as_secs_f64());
        let cores = cpu_cores();
        self.emit(format!(
            "event=server_started commit={commit} proto={proto} tick_hz={tick_hz} max_matches={max_matches} parallel={parallel} cpu_cores={cores} stats_interval_secs={interval_secs:.1}"
        ));
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn log_lobby_created(
        &self,
        match_id: u32,
        map_id: &str,
        map_size: &str,
        max_players: u8,
        teams: u8,
        open_lobbies: usize,
        running_matches: usize,
        connections: usize,
    ) {
        self.emit(format!(
            "event=lobby_created match_id={match_id} map={map_id} map_size={map_size} max_players={max_players} teams={teams} open_lobbies={open_lobbies} running_matches={running_matches} connections={connections}"
        ));
    }

    pub(crate) fn log_lobby_rejected(
        &self,
        reason: LobbyRejectReason,
        max_matches: u32,
        open_lobbies: usize,
        running_matches: usize,
        connections: usize,
    ) {
        self.emit(format!(
            "event=lobby_rejected reason={} max_matches={max_matches} open_lobbies={open_lobbies} running_matches={running_matches} connections={connections}",
            reason.as_str()
        ));
    }

    pub(crate) fn log_lobby_closed(
        &self,
        match_id: u32,
        reason: LobbyCloseReason,
        wait_secs: f64,
        open_lobbies: usize,
        running_matches: usize,
        connections: usize,
    ) {
        self.emit(format!(
            "event=lobby_closed match_id={match_id} reason={} wait_secs={wait_secs:.1} open_lobbies={open_lobbies} running_matches={running_matches} connections={connections}",
            reason.as_str()
        ));
    }

    pub(crate) fn log_match_started(&mut self, info: MatchStartLog<'_>) {
        self.total_matches_started = self.total_matches_started.saturating_add(1);
        self.lifetime_peak_running_matches =
            self.lifetime_peak_running_matches.max(info.running_matches);
        self.interval_peak_running_matches =
            self.interval_peak_running_matches.max(info.running_matches);
        let profiles = if info.bot_profiles.is_empty() {
            "none".to_string()
        } else {
            info.bot_profiles
                .iter()
                .map(|(_, _, p)| p.as_str())
                .collect::<Vec<_>>()
                .join(",")
        };
        let diff = difficulty_name(info.ai_difficulty);
        self.emit(format!(
            "event=match_started match_id={} map={} map_size={} map_dims={}x{} seed={} teams={} players={} humans={} bots={} spectators={} ai_difficulty={diff} bot_profiles={profiles} lobby_wait_secs={:.1} running_matches={} open_lobbies={} connections={}",
            info.match_id,
            info.map_id,
            info.map_size,
            info.map_width,
            info.map_height,
            info.seed,
            info.teams,
            info.players,
            info.humans,
            info.bots,
            info.spectators,
            info.lobby_wait_secs,
            info.running_matches,
            info.open_lobbies,
            info.connections,
        ));
    }

    pub(crate) fn log_match_rejoined(
        &self,
        match_id: u32,
        player_id: Option<u8>,
        spectator: bool,
        tick: u32,
        replaced_conn: bool,
        match_reconnects: u32,
    ) {
        let player_str = player_id.map_or_else(|| "none".to_string(), |id| id.to_string());
        self.emit(format!(
            "event=match_rejoined match_id={match_id} player_id={player_str} spectator={spectator} tick={tick} replaced_conn={replaced_conn} match_reconnects={match_reconnects}"
        ));
    }

    pub(crate) fn log_match_finished(&mut self, info: MatchFinishLog<'_>) {
        self.total_matches_finished = self.total_matches_finished.saturating_add(1);
        let winner_str = info
            .winner_team
            .map_or_else(|| "none".to_string(), |t| t.to_string());
        self.emit(format!(
            "event=match_finished match_id={} reason={} winner_team={winner_str} winner_kind={} map={} map_size={} teams={} players={} humans={} connected_humans={} bots={} spectators={} ticks={} game_secs={:.1} wall_secs={:.1} tick_avg_ms={:.2} tick_max_ms={:.2} reconnects={} running_matches={} open_lobbies={} connections={}",
            info.match_id,
            info.reason.as_str(),
            info.winner_kind,
            info.map_id,
            info.map_size,
            info.teams,
            info.players,
            info.humans,
            info.connected_humans,
            info.bots,
            info.spectators,
            info.ticks,
            info.game_secs,
            info.wall_secs,
            info.tick_avg_ms,
            info.tick_max_ms,
            info.reconnects,
            info.running_matches,
            info.open_lobbies,
            info.connections,
        ));
    }

    pub(crate) fn maybe_log_status(&mut self, snapshot: StatusSnapshot) {
        // Always advance CPU and byte baselines so idle hours do not skew the next active window.
        let cpu = self.cpu.sample();
        let interval_bytes = snapshot
            .bytes_sent_total
            .saturating_sub(self.last_bytes_sent_total);
        self.last_bytes_sent_total = snapshot.bytes_sent_total;

        let peak = self
            .interval_peak_running_matches
            .max(snapshot.running_matches);
        if snapshot.running_matches > 0 || peak > 0 {
            let (p50, p95) = tick_percentiles(&mut self.interval_tick_durations_ms);
            let mut line = format!(
                "event=server_status interval_secs={:.1} running_matches={} peak_running_matches={peak} open_lobbies={} connections={} humans={} connected_humans={} bots={} spectators={} units={}",
                cpu.wall_secs,
                snapshot.running_matches,
                snapshot.open_lobbies,
                snapshot.connections,
                snapshot.humans,
                snapshot.connected_humans,
                snapshot.bots,
                snapshot.spectators,
                snapshot.units,
            );
            if let Some(proc_pct) = cpu.proc_cpu_pct {
                let _ = write!(line, " cpu_pct={proc_pct:.1}");
            }
            if let Some(sys_pct) = cpu.sys_cpu_pct {
                let _ = write!(line, " sys_cpu_pct={sys_pct:.1}");
            }
            let _ = write!(
                line,
                " ticks={} tick_p50_ms={p50:.2} tick_p95_ms={p95:.2} tick_max_ms={:.2} bytes_sent={interval_bytes}",
                self.interval_ticks, self.interval_tick_max_ms
            );
            self.emit(line);
        }

        self.interval_peak_running_matches = snapshot.running_matches;
        self.interval_ticks = 0;
        self.interval_tick_durations_ms.clear();
        self.interval_tick_max_ms = 0.0;
    }

    pub(crate) fn log_skirmish_upload(
        &self,
        verdict: &str,
        recording_bytes: usize,
        check_duration: Duration,
    ) {
        self.emit(format!(
            "event=skirmish_upload verdict={verdict} recording_bytes={recording_bytes} check_secs={:.2}",
            check_duration.as_secs_f64()
        ));
    }

    pub(crate) fn log_server_stopped(
        &self,
        reconnects: u64,
        skirmish_saved: u64,
        skirmish_refused: u64,
        bytes_sent: u64,
    ) {
        let uptime_secs = self.started_at.elapsed().as_secs_f64();
        self.emit(format!(
            "event=server_stopped uptime_secs={uptime_secs:.1} matches_started={} matches_finished={} peak_running_matches={} ticks={} reconnects={reconnects} skirmish_saved={skirmish_saved} skirmish_refused={skirmish_refused} bytes_sent={bytes_sent}",
            self.total_matches_started,
            self.total_matches_finished,
            self.lifetime_peak_running_matches,
            self.total_ticks,
        ));
    }
}

fn tick_percentiles(samples: &mut [f64]) -> (f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0);
    }
    samples.sort_by(|a, b| a.total_cmp(b));
    let at = |pct: f64| {
        let idx = (((samples.len() - 1) as f64) * pct.clamp(0.0, 1.0)).round() as usize;
        samples[idx]
    };
    (at(0.50), at(0.95))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_logfmt(line: &str) {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        assert!(!tokens.is_empty(), "empty log line");
        assert!(
            tokens[0].starts_with("event="),
            "expected event= prefix, got: {line}"
        );
        for token in tokens {
            let (k, v) = token
                .split_once('=')
                .unwrap_or_else(|| panic!("bad token {token:?} in {line:?}"));
            assert!(!k.is_empty(), "empty key in {line:?}");
            assert!(!v.is_empty(), "empty value for {k} in {line:?}");
        }
    }

    #[test]
    fn parses_proc_stat_cpu_without_double_counting_guest() {
        let eight_col = "cpu  100 20 30 400 50 5 10 15\ncpu0 50 10 15 200 25 2 5 8\n";
        assert_eq!(
            parse_proc_stat_cpu(eight_col),
            Some(SystemCpuTicks {
                total: 630,
                idle: 450,
            })
        );

        let ten_col = "cpu  100 20 30 400 50 5 10 15 999 888\n";
        assert_eq!(
            parse_proc_stat_cpu(ten_col),
            Some(SystemCpuTicks {
                total: 630,
                idle: 450,
            })
        );

        let four_col = "cpu  10 0 20 70\n";
        assert_eq!(
            parse_proc_stat_cpu(four_col),
            Some(SystemCpuTicks {
                total: 100,
                idle: 70,
            })
        );

        assert_eq!(parse_proc_stat_cpu(""), None);
        assert_eq!(parse_proc_stat_cpu("cpu0 1 2 3 4\n"), None);
        assert_eq!(parse_proc_stat_cpu("cpu 1 2 3\n"), None);
    }

    #[test]
    fn computes_system_cpu_percentage() {
        let prev = SystemCpuTicks {
            total: 1000,
            idle: 600,
        };
        assert_eq!(compute_sys_cpu_pct(prev, prev), None);
        let idle = SystemCpuTicks {
            total: 1200,
            idle: 800,
        };
        assert!((compute_sys_cpu_pct(prev, idle).unwrap() - 0.0).abs() < 1e-9);
        let quarter = SystemCpuTicks {
            total: 1400,
            idle: 900,
        };
        assert!((compute_sys_cpu_pct(prev, quarter).unwrap() - 25.0).abs() < 1e-9);
        let full = SystemCpuTicks {
            total: 1400,
            idle: 600,
        };
        assert!((compute_sys_cpu_pct(prev, full).unwrap() - 100.0).abs() < 1e-9);
    }

    #[cfg(unix)]
    #[test]
    fn cpu_sampler_reports_finite_nonnegative_process_cpu() {
        let first = process_cpu_time().expect("ProcessCPUTime available on unix");
        let mut sampler = CpuSampler::new();
        std::thread::sleep(Duration::from_millis(5));
        let second = process_cpu_time().expect("ProcessCPUTime available on unix");
        assert!(second >= first);
        let sample = sampler.sample();
        assert!(sample.wall_secs > 0.0);
        let pct = sample.proc_cpu_pct.expect("proc_cpu_pct on unix");
        assert!(pct.is_finite() && pct >= 0.0);
        #[cfg(target_os = "linux")]
        if let Some(sys) = sample.sys_cpu_pct {
            assert!(sys.is_finite() && (0.0..=100.0).contains(&sys));
        }
    }

    #[test]
    fn status_logs_only_when_active_or_trailing_window() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut tracker = StatsTracker::new(Some(tx));
        let idle = || StatusSnapshot {
            running_matches: 0,
            open_lobbies: 0,
            connections: 0,
            humans: 0,
            connected_humans: 0,
            bots: 0,
            spectators: 0,
            units: 0,
            bytes_sent_total: 0,
        };

        // Silent when idle.
        tracker.maybe_log_status(idle());
        assert!(rx.try_recv().is_err());

        // Emits while a match is running.
        tracker.record_tick(2.5);
        tracker.record_tick(4.5);
        tracker.maybe_log_status(StatusSnapshot {
            running_matches: 1,
            open_lobbies: 0,
            connections: 1,
            humans: 1,
            connected_humans: 1,
            bots: 1,
            spectators: 0,
            units: 12,
            bytes_sent_total: 500,
        });
        let active_line = rx.try_recv().expect("active status line");
        assert_logfmt(&active_line);
        assert!(active_line.contains("running_matches=1"));
        assert!(active_line.contains("peak_running_matches=1"));
        assert!(active_line.contains("ticks=2"));
        assert!(active_line.contains("bytes_sent=500"));

        // Simulates a match that started and finished within one interval.
        tracker.log_match_started(MatchStartLog {
            match_id: 1,
            map_id: "alpine_village",
            map_size: "small",
            map_width: 192,
            map_height: 192,
            seed: 42,
            teams: 2,
            players: 2,
            humans: 1,
            bots: 1,
            spectators: 0,
            ai_difficulty: 1,
            bot_profiles: &[(1, 1, "sonnet_high".to_string())],
            lobby_wait_secs: 1.2,
            running_matches: 1,
            open_lobbies: 0,
            connections: 1,
        });
        assert_logfmt(&rx.try_recv().expect("match_started line"));

        tracker.record_tick(3.0);
        tracker.maybe_log_status(StatusSnapshot {
            bytes_sent_total: 900,
            ..idle()
        });
        let trailing = rx.try_recv().expect("trailing window status line");
        assert_logfmt(&trailing);
        assert!(trailing.contains("running_matches=0"));
        assert!(trailing.contains("peak_running_matches=1"));
        assert!(trailing.contains("bytes_sent=400"));

        // Silent again on the following idle interval.
        tracker.maybe_log_status(StatusSnapshot {
            bytes_sent_total: 900,
            ..idle()
        });
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn all_event_formats_are_valid_logfmt() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut tracker = StatsTracker::new(Some(tx));
        tracker.log_server_started(
            "abc123def456",
            6,
            20,
            8,
            true,
            Some(Duration::from_secs(60)),
        );
        tracker.log_lobby_created(1, "alpine_village", "small", 2, 2, 1, 0, 1);
        tracker.log_lobby_rejected(LobbyRejectReason::ServerFull, 8, 2, 6, 9);
        tracker.log_lobby_closed(1, LobbyCloseReason::Empty, 4.5, 0, 0, 0);
        tracker.log_match_started(MatchStartLog {
            match_id: 2,
            map_id: "urban_desert",
            map_size: "medium",
            map_width: 256,
            map_height: 256,
            seed: 99,
            teams: 2,
            players: 2,
            humans: 1,
            bots: 1,
            spectators: 1,
            ai_difficulty: 2,
            bot_profiles: &[(1, 1, "sonnet_high".to_string())],
            lobby_wait_secs: 0.5,
            running_matches: 1,
            open_lobbies: 0,
            connections: 2,
        });
        tracker.log_match_rejoined(2, Some(0), false, 12, true, 1);
        tracker.log_match_finished(MatchFinishLog {
            match_id: 2,
            reason: MatchFinishReason::Elimination,
            winner_team: Some(0),
            winner_kind: "human",
            map_id: "urban_desert",
            map_size: "medium",
            teams: 2,
            players: 2,
            humans: 1,
            connected_humans: 1,
            bots: 1,
            spectators: 1,
            ticks: 100,
            game_secs: 5.0,
            wall_secs: 5.1,
            tick_avg_ms: 1.23,
            tick_max_ms: 4.56,
            reconnects: 1,
            running_matches: 0,
            open_lobbies: 0,
            connections: 2,
        });
        tracker.log_skirmish_upload("saved", 12345, Duration::from_millis(450));
        tracker.log_server_stopped(1, 1, 0, 2048);

        let mut count = 0;
        while let Ok(line) = rx.try_recv() {
            assert_logfmt(&line);
            count += 1;
        }
        assert_eq!(count, 9);
    }
}
