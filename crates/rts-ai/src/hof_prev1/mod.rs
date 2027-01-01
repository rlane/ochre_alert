//! Frozen Hall-of-Fame anchor `hof:prev1` (`hof_r34_carbon`): Round 34 #1 `carbon_med` @ `0f8b137`.
//!
//! Most recent winner: arena Elo is anchored on it at `1900.0`.
//! This is the exact Round 34 tournament version (including its evolved genome, if any).
//! It is frozen, so `rts-arena evolve` never tunes it. Do not edit.
//! Gated behind the `hof_anchors` Cargo feature so routine worker builds stay fast.

pub mod arbiter;
pub mod generals;
pub mod genes;
pub mod intel;
pub mod interface;
pub mod lieutenants;
pub mod plans;
pub mod roster;
pub mod thoughts;

#[cfg(test)]
mod tests;

use rts_sim::PlayerCommand;

use crate::competitors::{shipped_genome, CompetitorBot, EvolvableBot};
use crate::gene::Gene;
use crate::observe::{BotObservation, ObservedNoise};
use crate::plan::Plan;
use crate::thoughts::Thought;
use crate::BotDifficulty;

use arbiter::OrderArbiter;
use generals::GeneralState;
use genes::Params;
use intel::BattlefieldIntel;
use interface::{
    General, GeneralContext, LieutenantContext, OrderIntent, Posture, SupportAdjudicationContext,
    SupportDecision, SupportRequest,
};
use plans::Playbook;
use roster::{LieutenantRoster, RosterSnapshot};

#[derive(serde::Serialize, serde::Deserialize)]
struct CompetitorSnapshot {
    player_id: u8,
    team_id: u8,
    difficulty: BotDifficulty,
    params: Params,
    playbook: Playbook,
    general: GeneralState,
    roster: RosterSnapshot,
    intel: BattlefieldIntel,
    arbiter: OrderArbiter,
    mind: thoughts::Mind,
    pending_noises: Vec<ObservedNoise>,
    decision_interval_ticks: u32,
    last_decision_tick: u32,
    initialized: bool,
}

pub struct Competitor {
    pub player_id: u8,
    pub team_id: u8,
    pub difficulty: BotDifficulty,
    pub params: Params,
    playbook: Playbook,
    general: Box<dyn General>,
    roster: LieutenantRoster,
    intel: BattlefieldIntel,
    arbiter: OrderArbiter,
    mind: thoughts::Mind,
    pending_noises: Vec<ObservedNoise>,
    decision_interval_ticks: u32,
    last_decision_tick: u32,
    initialized: bool,
}

impl Competitor {
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self {
        Self::from_genome(player_id, team_id, difficulty, &shipped_genome::<Self>())
    }

    pub fn attach_script(&mut self) {
        self.mind.attach_script();
    }

    pub fn restore_state(val: serde_json::Value) -> Result<Self, String> {
        let mut s: CompetitorSnapshot = serde_json::from_value(val)
            .map_err(|e| format!("failed to deserialize carbon_med: {e}"))?;
        s.mind.attach_script();
        Ok(Self {
            player_id: s.player_id,
            team_id: s.team_id,
            difficulty: s.difficulty,
            params: s.params,
            playbook: s.playbook,
            general: s.general.into_boxed(),
            roster: LieutenantRoster::from_snapshot(s.roster),
            intel: s.intel,
            arbiter: s.arbiter,
            mind: s.mind,
            pending_noises: s.pending_noises,
            decision_interval_ticks: s.decision_interval_ticks,
            last_decision_tick: s.last_decision_tick,
            initialized: s.initialized,
        })
    }
}

impl EvolvableBot for Competitor {
    fn genes() -> &'static [Gene] { genes::GENES }
    fn genome_json() -> &'static str { include_str!("genome.json") }
    fn genome_epoch() -> u32 { 2 }

    fn from_genome(player_id: u8, team_id: u8, difficulty: BotDifficulty, genome_vals: &[f32]) -> Self {
        let decision_interval_ticks = match difficulty {
            BotDifficulty::Easy => 30,
            BotDifficulty::Normal => 14,
            BotDifficulty::Hard | BotDifficulty::Brutal => 6,
        };
        let playbook = Playbook::default();
        Self {
            player_id,
            team_id,
            difficulty,
            params: Params::decode(genome_vals),
            playbook,
            general: generals::create_general(playbook),
            roster: LieutenantRoster::new(),
            intel: BattlefieldIntel::default(),
            arbiter: OrderArbiter::default(),
            mind: thoughts::Mind::new(player_id),
            pending_noises: Vec::new(),
            decision_interval_ticks,
            last_decision_tick: 0,
            initialized: false,
        }
    }
}

impl CompetitorBot for Competitor {
    fn id(&self) -> &'static str { "hof_r34_carbon" }
    fn display_name(&self) -> &'static str { "HoF Prev1 (R34 #1 carbon_med)" }
    fn player_id(&self) -> u8 { self.player_id }
    fn team_id(&self) -> u8 { self.team_id }
    fn plans(&self) -> &'static [Plan] { plans::PLANS }

    fn snapshot_state(&self) -> Result<serde_json::Value, String> {
        let s = CompetitorSnapshot {
            player_id: self.player_id,
            team_id: self.team_id,
            difficulty: self.difficulty,
            params: self.params.clone(),
            playbook: self.playbook,
            general: self.general.to_state(),
            roster: self.roster.to_snapshot(),
            intel: self.intel.clone(),
            arbiter: self.arbiter.clone(),
            mind: self.mind.clone(),
            pending_noises: self.pending_noises.clone(),
            decision_interval_ticks: self.decision_interval_ticks,
            last_decision_tick: self.last_decision_tick,
            initialized: self.initialized,
        };
        serde_json::to_value(s).map_err(|e| format!("failed to serialize carbon_med: {e}"))
    }

    fn follow_plan(&mut self, plan: usize) {
        self.playbook = Playbook::from_index(plan);
        self.general = generals::create_general(self.playbook);
    }

    fn hear(&mut self, noises: &[ObservedNoise]) {
        self.pending_noises.clear();
        self.pending_noises.extend(noises.iter().copied().take(64));
    }

    fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand> {
        let tick = obs.tick;
        if (self.initialized && tick.saturating_sub(self.last_decision_tick) < self.decision_interval_ticks)
            || (!self.initialized && tick < (self.player_id as u32 % 3))
        {
            return Vec::new();
        }
        self.initialized = true;
        self.last_decision_tick = tick;

        self.intel.update(obs, &self.pending_noises);
        self.roster.prune_dead(obs);

        let mut all_intents: Vec<OrderIntent> = Vec::new();
        let mut reserved_credits = 0.0_f32;
        let mut reserve_reason: &'static str = "";
        let mut phase_note: Option<(&'static str, String)> = None;
        {
            let mut gctx = GeneralContext {
                player_id: self.player_id,
                team_id: self.team_id,
                difficulty: self.difficulty,
                obs,
                intel: &self.intel,
                roster: &mut self.roster,
                macro_intents: &mut all_intents,
                params: &self.params,
                reserved_credits: &mut reserved_credits,
                reserve_reason: &mut reserve_reason,
                phase_note: &mut phase_note,
            };
            self.general.update_strategy(&mut gctx);
        }

        let mut support_requests: Vec<SupportRequest> = Vec::new();
        let mut attacking = false;
        let rem_cr = (obs.economy.credits - reserved_credits).max(0.0);
        for entry in self.roster.entries_mut() {
            attacking |= matches!(entry.directive.posture, Posture::SynchronizedCommit | Posture::AllOutSiege);
            let lctx = LieutenantContext {
                id: entry.id,
                player_id: self.player_id,
                team_id: self.team_id,
                obs,
                intel: &self.intel,
                directive: &entry.directive,
                assigned_units: &entry.assigned_units,
                feedback: &entry.feedback,
                remaining_credits: rem_cr,
                params: &self.params,
            };
            let out = entry.lt.step(&lctx);
            all_intents.extend(out.intents);
            support_requests.extend(out.support_requests);
            entry.last_report = Some(out.report);
        }

        let support_outcomes = if support_requests.is_empty() {
            Vec::new()
        } else {
            let mut sctx = SupportAdjudicationContext {
                player_id: self.player_id,
                team_id: self.team_id,
                obs,
                intel: &self.intel,
                available_credits: obs.economy.credits,
                reserved_credits,
                reserve_reason,
                params: &self.params,
                approved_intents: &mut all_intents,
            };
            self.general.adjudicate_support_requests(&mut sctx, &support_requests)
        };
        let declined_reason = support_outcomes.iter().find_map(|(_, d)| match d {
            SupportDecision::DeclinedCreditsReserved { needed_for } if !needed_for.is_empty() => Some(*needed_for),
            _ => None,
        });

        let outcome = self.arbiter.adjudicate(obs, all_intents, support_outcomes);
        for entry in self.roster.entries_mut() {
            entry.feedback = outcome.feedback_by_lt.get(&entry.id).cloned().unwrap_or_default();
        }
        self.mind.update(self.playbook, obs, &outcome.emitted, phase_note, declined_reason, attacking);
        outcome.emitted
    }

    fn take_thought(&mut self) -> Option<Thought> {
        self.mind.take()
    }
}
