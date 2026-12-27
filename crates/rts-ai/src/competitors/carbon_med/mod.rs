//! Competitor AI owned exclusively by **Gemini Carbon Medium** (`carbon-med`).
//! Strictly FoW-only (`BotObservation`) and capped at 80 APM (`<= 80` / 60s, `<= 6` / 1s).

pub mod air;
pub mod engineers;
pub mod foreclose;
pub mod genes;
pub mod infantry;
pub mod march;
pub mod memory;
pub mod orders;
pub mod placement;
pub mod planner;
pub mod plans;
pub mod recon;
pub mod skybaron;
pub mod support;
pub mod tanks;
pub mod thoughts;
pub mod wave;

use rts_sim::PlayerCommand;
use crate::apm::ApmLimiter;
use crate::competitors::{shipped_genome, CompetitorBot, EvolvableBot};
use crate::gene::Gene;
use crate::observe::{BotObservation, ObservedNoise};
use crate::plan::Plan;
use crate::thoughts::Thought;
use crate::BotDifficulty;
use genes::Params;
use memory::TacticalMemory;
use orders::admit_and_commit_prioritized;
use placement::TechFocus;

#[derive(Debug, Clone)]
pub struct Competitor {
    pub player_id: u8, pub team_id: u8, pub difficulty: BotDifficulty, pub focus: TechFocus, pub params: Params,
    decision_interval_ticks: u32, last_decision_tick: u32, initialized: bool, memory: TacticalMemory, mind: thoughts::Mind, pub apm: ApmLimiter,
}
impl Competitor {
    /// Creates a new Competitor instance decoded from the shipped evolved genome.
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self { Self::from_genome(player_id, team_id, difficulty, &shipped_genome::<Self>()) }
}
impl EvolvableBot for Competitor {
    fn genes() -> &'static [Gene] { genes::GENES }
    fn genome_json() -> &'static str { include_str!("genome.json") }
    fn genome_epoch() -> u32 { 1 }
    fn from_genome(player_id: u8, team_id: u8, difficulty: BotDifficulty, genome_vals: &[f32]) -> Self {
        let decision_interval_ticks = match difficulty { BotDifficulty::Easy => 30, BotDifficulty::Normal => 14, BotDifficulty::Hard | BotDifficulty::Brutal => 6 };
        Self { player_id, team_id, difficulty, focus: TechFocus::for_player(player_id), params: Params::decode(genome_vals), decision_interval_ticks, last_decision_tick: 0, initialized: false, memory: TacticalMemory::default(), mind: thoughts::Mind::new(player_id), apm: ApmLimiter::default() }
    }
}
impl CompetitorBot for Competitor {
    fn id(&self) -> &'static str { "carbon_med" }
    fn display_name(&self) -> &'static str { "Gemini Carbon Medium" }
    fn player_id(&self) -> u8 { self.player_id }
    fn team_id(&self) -> u8 { self.team_id }
    fn plans(&self) -> &'static [Plan] { plans::PLANS }
    fn follow_plan(&mut self, plan: usize) { self.memory.playbook = plans::Playbook::from_index(plan); }
    fn hear(&mut self, noises: &[ObservedNoise]) {
        for &n in noises {
            if self.memory.pending_noises.len() < 64 && !self.memory.pending_noises.iter().any(|p| p.kind == n.kind && (p.x - n.x).powi(2) + (p.z - n.z).powi(2) < 20.25) {
                self.memory.pending_noises.push(n);
            }
        }
    }
    fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand> {
        let tick = obs.tick;
        if (self.initialized && tick.saturating_sub(self.last_decision_tick) < self.decision_interval_ticks) || (!self.initialized && tick < (self.player_id as u32 % 3)) { return Vec::new(); }
        (self.initialized, self.last_decision_tick) = (true, tick);
        self.memory.refresh(obs, &self.params);
        let (mut cmds, (hx, hz), allow_heavy) = (Vec::new(), self.memory.home(obs), self.difficulty != BotDifficulty::Easy);
        let rally = recon::pick_exploration_target(obs, hx, hz, &self.memory.remembered_enemy_buildings, self.memory.scout_phase, false);
        let rem_cr = planner::plan_production(obs, &mut self.memory, self.focus, allow_heavy, &self.params, rally, &mut cmds);
        engineers::micro_engineers(obs, &mut self.memory, self.focus, allow_heavy, &mut cmds);
        infantry::micro_infantry(obs, &mut self.memory, &mut cmds);
        tanks::micro_tanks(obs, &mut self.memory, &self.params, &mut cmds);
        if self.memory.playbook == plans::Playbook::Skybaron {
            skybaron::micro_skybaron_helis(obs, &mut self.memory, &mut cmds);
        } else {
            air::micro_helicopters(obs, &mut self.memory, &mut cmds);
        }
        support::micro_support_abilities(obs, &mut self.memory, rem_cr, &mut cmds);
        let admitted = admit_and_commit_prioritized(&mut self.apm, &mut self.memory, tick, cmds);
        self.mind.reflect(obs, &self.memory, self.focus, &admitted);
        admitted
    }
    fn take_thought(&mut self) -> Option<Thought> { self.mind.take() }
}
