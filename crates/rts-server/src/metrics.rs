//! Numbers the server keeps about itself.

use std::collections::VecDeque;

/// Live server performance and bandwidth telemetry.
#[derive(Debug, Clone, Default)]
pub struct ServerMetrics {
    pub ticks_executed: u32,
    /// Most recent [`TICK_DURATION_WINDOW`] match-tick durations, oldest first.
    pub tick_durations_ms: VecDeque<f64>,
    pub bytes_sent_total: u64,
    pub active_matches: usize,
    pub reconnects_completed: u64,
    pub skirmish_replays_saved: u64,
    pub skirmish_replays_refused: u64,
    pub match_started: bool,
    pub match_ended: bool,
    pub winner_team: Option<u8>,
    /// Active AI bots instantiated for the most recently started match: `(player_id, team_id, profile_id)`.
    pub active_bot_profiles: Vec<(u8, u8, String)>,
}

/// Tick durations kept for percentile metrics (10 minutes of one match at 20 Hz).
const TICK_DURATION_WINDOW: usize = 12_000;

impl ServerMetrics {
    pub(crate) fn record_tick_duration(&mut self, ms: f64) {
        if self.tick_durations_ms.len() >= TICK_DURATION_WINDOW {
            self.tick_durations_ms.pop_front();
        }
        self.tick_durations_ms.push_back(ms);
    }

    pub fn percentile_tick_ms(&self, pct: f64) -> f64 {
        if self.tick_durations_ms.is_empty() {
            return 0.0;
        }
        let mut sorted: Vec<f64> = self.tick_durations_ms.iter().copied().collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let idx = (((sorted.len() - 1) as f64) * pct.clamp(0.0, 1.0)).round() as usize;
        sorted[idx]
    }

    pub fn p50_tick_ms(&self) -> f64 {
        self.percentile_tick_ms(0.50)
    }

    pub fn p95_tick_ms(&self) -> f64 {
        self.percentile_tick_ms(0.95)
    }

    pub fn p99_tick_ms(&self) -> f64 {
        self.percentile_tick_ms(0.99)
    }

    pub fn max_tick_ms(&self) -> f64 {
        self.tick_durations_ms
            .iter()
            .copied()
            .fold(0.0_f64, f64::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_duration_history_is_bounded() {
        let mut m = ServerMetrics::default();
        for i in 0..TICK_DURATION_WINDOW + 5 {
            m.record_tick_duration(i as f64);
        }
        assert_eq!(m.tick_durations_ms.len(), TICK_DURATION_WINDOW);
        assert_eq!(m.tick_durations_ms[0], 5.0);
    }
}
