//! Strict 80 APM (Actions Per Minute) rate limiter & priority budgeter for `rts-ai`.
//!
//! Enforces human-fair command cadence:
//! - Strictly at most `max_apm` (default `80`) [`PlayerCommand`]s in ANY sliding
//!   60-second (`1200`-tick at 20 Hz) window.
//! - Strictly at most `max_burst_per_sec` (default `6`) commands in any sliding
//!   1-second (`20`-tick) window, preventing burst-dumping an entire minute's
//!   actions on a single tick.

use std::collections::VecDeque;

use rts_sim::PlayerCommand;
use serde::{Deserialize, Serialize};

/// Hard default APM ceiling mandated for all fair self-play & skirmish bots.
pub const MAX_APM: u32 = 80;

/// Simulation ticks in 1 minute (`60 s * 20 Hz = 1200` ticks).
pub const APM_WINDOW_TICKS: u32 = 1200;

/// Simulation ticks in 1 second (`20 Hz`).
pub const BURST_WINDOW_TICKS: u32 = 20;

/// Maximum commands allowed within any 1-second rolling window (human-realistic burst).
pub const MAX_BURST_PER_SEC: usize = 6;

/// Relative importance of an AI-generated command when competing for finite APM budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CommandPriority {
    /// Immediate survival & critical state transitions (empty Heli reload, anti-crush fortify).
    CriticalSurvival = 0,
    /// Core macro production (building construction & unit training queues).
    MacroProduction = 1,
    /// High-leverage tactical micro (focus fire, crush intercept, repair, scrap, garrison).
    TacticalMicro = 2,
    /// Group army maneuvers (formation move, wave push, staging, scouting).
    ArmyMovement = 3,
    /// Low-urgency housekeeping (rally points, auto-mode setup).
    Housekeeping = 4,
}

/// Sliding-window APM limiter enforcing `<= max_apm` per 60s and `<= max_burst_per_sec` per 1s.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApmLimiter {
    pub max_apm: u32,
    pub max_burst_per_sec: usize,
    recent_ticks: VecDeque<u32>,
    pub total_emitted: u64,
    pub total_dropped: u64,
    pub peak_window_count: usize,
    pub peak_burst_count: usize,
}

impl Default for ApmLimiter {
    fn default() -> Self {
        Self::new(MAX_APM, MAX_BURST_PER_SEC)
    }
}

impl ApmLimiter {
    pub fn new(max_apm: u32, max_burst_per_sec: usize) -> Self {
        Self {
            max_apm,
            max_burst_per_sec,
            recent_ticks: VecDeque::with_capacity(max_apm as usize + 8),
            total_emitted: 0,
            total_dropped: 0,
            peak_window_count: 0,
            peak_burst_count: 0,
        }
    }

    /// Removes command timestamps older than the 60-second sliding window.
    fn prune(&mut self, tick: u32) {
        while let Some(&front) = self.recent_ticks.front() {
            if tick.saturating_sub(front) >= APM_WINDOW_TICKS {
                self.recent_ticks.pop_front();
            } else {
                break;
            }
        }
    }

    /// Returns how many commands were emitted in the last 1 second (`< 20` ticks).
    fn burst_count(&self, tick: u32) -> usize {
        self.recent_ticks
            .iter()
            .rev()
            .take_while(|&&t| tick.saturating_sub(t) < BURST_WINDOW_TICKS)
            .count()
    }

    /// Returns the number of commands currently permitted at `tick`.
    pub fn available_budget(&mut self, tick: u32) -> usize {
        self.prune(tick);
        let window_rem = (self.max_apm as usize).saturating_sub(self.recent_ticks.len());
        let burst_used = self.burst_count(tick);
        let burst_rem = self.max_burst_per_sec.saturating_sub(burst_used);
        window_rem.min(burst_rem)
    }

    /// Attempts to consume 1 action token at `tick`. Returns `true` if allowed.
    pub fn try_consume(&mut self, tick: u32) -> bool {
        if self.available_budget(tick) == 0 {
            self.total_dropped += 1;
            return false;
        }
        self.recent_ticks.push_back(tick);
        self.total_emitted += 1;
        if self.recent_ticks.len() > self.peak_window_count {
            self.peak_window_count = self.recent_ticks.len();
        }
        let b = self.burst_count(tick);
        if b > self.peak_burst_count {
            self.peak_burst_count = b;
        }
        true
    }

    /// Stable-sorts prioritized commands and admits only those fitting within the APM budget.
    pub fn admit_prioritized(
        &mut self,
        tick: u32,
        mut prioritized: Vec<(CommandPriority, PlayerCommand)>,
    ) -> Vec<PlayerCommand> {
        if prioritized.is_empty() {
            return Vec::new();
        }
        prioritized.sort_by_key(|(prio, _)| *prio);
        let budget = self.available_budget(tick);
        let total = prioritized.len();
        let take_n = budget.min(total);
        self.total_dropped += (total - take_n) as u64;

        let mut admitted = Vec::with_capacity(take_n);
        for (_, cmd) in prioritized.into_iter().take(take_n) {
            self.recent_ticks.push_back(tick);
            self.total_emitted += 1;
            admitted.push(cmd);
        }
        if self.recent_ticks.len() > self.peak_window_count {
            self.peak_window_count = self.recent_ticks.len();
        }
        let b = self.burst_count(tick);
        if b > self.peak_burst_count {
            self.peak_burst_count = b;
        }
        admitted
    }

    /// Classifies an arbitrary `PlayerCommand` with a sensible default priority.
    pub fn default_priority(cmd: &PlayerCommand) -> CommandPriority {
        match cmd {
            PlayerCommand::HelipadReload { .. }
            | PlayerCommand::Fortify { .. }
            | PlayerCommand::EjectDocked { .. } => CommandPriority::CriticalSurvival,
            PlayerCommand::BuildOrder { .. } | PlayerCommand::QueueUnit { .. } => {
                CommandPriority::MacroProduction
            }
            PlayerCommand::AttackEntity { .. }
            | PlayerCommand::ArtilleryCall { .. }
            | PlayerCommand::SmokeCall { .. }
            | PlayerCommand::RepairOrAssist { .. }
            | PlayerCommand::RepairUnit { .. }
            | PlayerCommand::RepairAtBuilding { .. }
            | PlayerCommand::HoldFire { .. }
            | PlayerCommand::CollectScrap { .. }
            | PlayerCommand::Garrison { .. }
            | PlayerCommand::Ungarrison { .. }
            | PlayerCommand::LoadTransport { .. }
            | PlayerCommand::UnloadTransport { .. }
            | PlayerCommand::CancelQueue { .. } => CommandPriority::TacticalMicro,
            PlayerCommand::FormationMove { .. }
            | PlayerCommand::AttackMove { .. }
            | PlayerCommand::Move { .. }
            | PlayerCommand::Stop { .. } => CommandPriority::ArmyMovement,
            PlayerCommand::SetRally { .. }
            | PlayerCommand::EngineerAutoMode { .. }
            | PlayerCommand::MapPing { .. } => CommandPriority::Housekeeping,
        }
    }

    /// Admits unprioritized commands by tagging each with [`Self::default_priority`].
    pub fn admit_commands(&mut self, tick: u32, cmds: Vec<PlayerCommand>) -> Vec<PlayerCommand> {
        let prioritized = cmds
            .into_iter()
            .map(|c| (Self::default_priority(&c), c))
            .collect();
        self.admit_prioritized(tick, prioritized)
    }

    /// Rolling 60-second peak APM observed so far.
    pub fn peak_apm(&self) -> f32 {
        self.peak_window_count as f32
    }

    /// Mean APM across a match lasting `elapsed_ticks`.
    pub fn mean_apm(&self, elapsed_ticks: u32) -> f32 {
        if elapsed_ticks == 0 {
            return 0.0;
        }
        (self.total_emitted as f32) * (APM_WINDOW_TICKS as f32) / (elapsed_ticks as f32)
    }
}
