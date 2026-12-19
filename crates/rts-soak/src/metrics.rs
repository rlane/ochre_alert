//! Percentile latency, bandwidth, and invariant coverage metrics for soak runs.

use std::fmt;

/// Computes exact p50/p95/p99/max statistics from sample values (in milliseconds).
#[derive(Debug, Clone, Default)]
pub struct LatencyStats {
    pub count: usize,
    pub mean_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
}

impl LatencyStats {
    pub fn from_samples(samples_ms: &[f64]) -> Self {
        if samples_ms.is_empty() {
            return Self::default();
        }
        let mut sorted = samples_ms.to_vec();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let sum: f64 = sorted.iter().sum();
        let n = sorted.len();
        Self {
            count: n,
            mean_ms: sum / (n as f64),
            p50_ms: percentile(&sorted, 0.50),
            p95_ms: percentile(&sorted, 0.95),
            p99_ms: percentile(&sorted, 0.99),
            max_ms: sorted[n - 1],
        }
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).ceil() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Tracks per-client inbound/outbound byte totals to compute KB/s budgets.
#[derive(Debug, Clone, Default)]
pub struct BandwidthTracker {
    pub bytes_down: u64,
    pub bytes_up: u64,
    pub baseline_frames: u64,
    pub delta_frames: u64,
    pub command_frames: u64,
}

impl BandwidthTracker {
    pub fn down_kbps(&self, sim_duration_sec: f64) -> f64 {
        if sim_duration_sec <= 0.0 {
            return 0.0;
        }
        (self.bytes_down as f64) / 1024.0 / sim_duration_sec
    }

    pub fn up_kbps(&self, sim_duration_sec: f64) -> f64 {
        if sim_duration_sec <= 0.0 {
            return 0.0;
        }
        (self.bytes_up as f64) / 1024.0 / sim_duration_sec
    }
}

/// Tracks which core Ochre Alert gameplay mechanics were exercised during a soak match.
#[derive(Debug, Clone, Default)]
pub struct MechanicsCoverage {
    pub buildings_constructed: u64,
    pub buildings_destroyed: u64,
    pub units_produced: u64,
    pub fortify_activations: u64,
    pub tank_crushes: u64,
    pub civilian_garrisons: u64,
    pub civilian_collapse_ejections: u64,
    pub heli_rockets_fired: u64,
    pub heli_manual_reloads: u64,
    pub friendly_fire_hits: u64,
    pub scrap_spawned: u64,
    pub scrap_reclaimed: u64,
    pub derricks_captured: u64,
    pub engineer_auto_respawns: u64,
    pub reconnects_completed: u64,
    pub baseline_parity_checks: u64,
    pub spectator_frames_received: u64,
    pub replay_keyframes_verified: u64,
}

/// Structured summary report emitted for each 32-player soak run.
#[derive(Debug, Clone)]
pub struct SoakRunReport {
    pub scenario_name: String,
    pub seed: u64,
    pub player_count: usize,
    pub team_count: usize,
    pub ticks_simulated: u32,
    pub sim_duration_sec: f64,
    pub winner_team: Option<u8>,
    pub tick_latency: LatencyStats,
    pub avg_down_kbps: f64,
    pub max_down_kbps: f64,
    pub avg_up_kbps: f64,
    pub fow_leak_count: u64,
    pub invariant_violations: Vec<String>,
    pub mechanics: MechanicsCoverage,
}

impl fmt::Display for SoakRunReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "=== Soak Run: {} (seed={}, {}p/{}t, {} ticks / {:.1}s) ===",
            self.scenario_name,
            self.seed,
            self.player_count,
            self.team_count,
            self.ticks_simulated,
            self.sim_duration_sec
        )?;
        writeln!(
            f,
            "  Tick ms   : p50={:.2}  p95={:.2}  p99={:.2}  max={:.2}  mean={:.2}",
            self.tick_latency.p50_ms,
            self.tick_latency.p95_ms,
            self.tick_latency.p99_ms,
            self.tick_latency.max_ms,
            self.tick_latency.mean_ms
        )?;
        writeln!(
            f,
            "  Bandwidth : avg_down={:.1} KB/s  max_down={:.1} KB/s  avg_up={:.1} KB/s",
            self.avg_down_kbps, self.max_down_kbps, self.avg_up_kbps
        )?;
        writeln!(
            f,
            "  Security  : fow_leaks={}  invariant_violations={}  winner={:?}",
            self.fow_leak_count,
            self.invariant_violations.len(),
            self.winner_team
        )?;
        writeln!(
            f,
            "  Mechanics : built={} bldg_dead={} produced={} fortify={} crush={} garrison={} eject={} heli_rockets={} heli_reload={} ff={} scrap={}/{} derricks={} eng_respawn={}",
            self.mechanics.buildings_constructed,
            self.mechanics.buildings_destroyed,
            self.mechanics.units_produced,
            self.mechanics.fortify_activations,
            self.mechanics.tank_crushes,
            self.mechanics.civilian_garrisons,
            self.mechanics.civilian_collapse_ejections,
            self.mechanics.heli_rockets_fired,
            self.mechanics.heli_manual_reloads,
            self.mechanics.friendly_fire_hits,
            self.mechanics.scrap_reclaimed,
            self.mechanics.scrap_spawned,
            self.mechanics.derricks_captured,
            self.mechanics.engineer_auto_respawns,
        )?;
        writeln!(
            f,
            "  Net/Spec  : reconnects={} parity_checks={} spectator_frames={} replay_keyframes={}",
            self.mechanics.reconnects_completed,
            self.mechanics.baseline_parity_checks,
            self.mechanics.spectator_frames_received,
            self.mechanics.replay_keyframes_verified
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latency_percentiles_are_monotonic() {
        let samples: Vec<f64> = (1..=100).map(|v| v as f64).collect();
        let stats = LatencyStats::from_samples(&samples);
        assert_eq!(stats.count, 100);
        assert!((stats.p50_ms - 51.0).abs() <= 1.0);
        assert!((stats.p95_ms - 96.0).abs() <= 1.0);
        assert!((stats.p99_ms - 100.0).abs() <= 1.0);
        assert_eq!(stats.max_ms, 100.0);
    }
}
