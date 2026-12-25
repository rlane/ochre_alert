//! Competitor AI owned exclusively by **Gemini Neon High** (`neon-high`).
//! Strictly FoW-only (`BotObservation` only) and bounded by 80 APM / 6-per-sec burst.

pub mod build_site;
pub mod engineers;
pub mod genes;
pub mod geo;
pub mod helicopters;
pub mod helpers;
pub mod infantry;
pub mod intel;
pub mod planner;
pub mod state;
pub mod support;
pub mod tanks;
pub mod thoughts;

use rts_sim::PlayerCommand;

use crate::apm::ApmLimiter;
use crate::competitors::{shipped_genome, CompetitorBot, EvolvableBot};
use crate::gene::Gene;
use crate::observe::{BotObservation, ObservedNoise};
use crate::thoughts::Thought;
use crate::BotDifficulty;
use build_site::TechFocus;
use genes::Params;
use helpers::CmdVec;
use state::TacticalMemory;

#[derive(Debug, Clone)]
pub struct Competitor {
    pub player_id: u8,
    pub team_id: u8,
    pub difficulty: BotDifficulty,
    pub focus: TechFocus,
    pub params: Params,
    decision_interval_ticks: u32,
    last_decision_tick: u32,
    initialized: bool,
    memory: TacticalMemory,
    mind: thoughts::Mind,
    pub apm: ApmLimiter,
}

impl Competitor {
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self {
        Self::from_genome(player_id, team_id, difficulty, &shipped_genome::<Self>())
    }
}

impl EvolvableBot for Competitor {
    fn genes() -> &'static [Gene] { genes::GENES }
    fn genome_json() -> &'static str { include_str!("genome.json") }

    fn from_genome(player_id: u8, team_id: u8, difficulty: BotDifficulty, genome: &[f32]) -> Self {
        let decision_interval_ticks = match difficulty {
            BotDifficulty::Easy => 30,
            BotDifficulty::Normal => 14,
            BotDifficulty::Hard | BotDifficulty::Brutal => 6,
        };
        Self {
            player_id,
            team_id,
            difficulty,
            focus: TechFocus::for_player(player_id),
            params: Params::decode(genome),
            decision_interval_ticks,
            last_decision_tick: 0,
            initialized: false,
            memory: TacticalMemory::default(),
            mind: thoughts::Mind::new(player_id),
            apm: ApmLimiter::default(),
        }
    }
}

impl CompetitorBot for Competitor {
    fn id(&self) -> &'static str { "neon_high" }
    fn display_name(&self) -> &'static str { "Gemini Neon High" }
    fn player_id(&self) -> u8 { self.player_id }
    fn team_id(&self) -> u8 { self.team_id }

    fn hear(&mut self, noises: &[ObservedNoise]) {
        self.memory.heard_noises.extend_from_slice(noises);
    }

    fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand> {
        let tick = obs.tick;
        if self.initialized && tick.saturating_sub(self.last_decision_tick) < self.decision_interval_ticks {
            return Vec::new();
        }
        self.initialized = true;
        self.last_decision_tick = tick;
        self.memory.refresh(obs, &self.params);

        let mut cmds: CmdVec = Vec::new();
        let (hx, hz) = self.memory.home(obs);
        let rally = geo::pick_exploration_target(obs, hx, hz, &self.memory.remembered_enemy_buildings, self.memory.scout_phase, false);
        let full_tech = self.difficulty != BotDifficulty::Easy;

        planner::plan_production(obs, &self.memory, &self.params, self.focus, full_tech, rally, &mut cmds);
        support::micro_support_abilities(obs, &mut self.memory, &self.params, &mut cmds);
        engineers::micro_engineers(obs, &mut self.memory, &self.params, self.focus, full_tech, &mut cmds);
        infantry::micro_infantry(obs, &mut self.memory, &self.params, &mut cmds);
        tanks::micro_tanks(obs, &mut self.memory, &self.params, &mut cmds);
        helicopters::micro_helicopters(obs, &mut self.memory, &mut cmds);

        let admitted = self.apm.admit_prioritized(tick, cmds);
        self.memory.record_admitted_commands(tick, &admitted);
        self.mind.reflect(obs, &self.memory, self.focus, &admitted);
        admitted
    }

    fn take_thought(&mut self) -> Option<Thought> {
        self.mind.take()
    }
}
