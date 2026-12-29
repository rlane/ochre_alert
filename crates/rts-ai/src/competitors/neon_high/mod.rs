//! Competitor AI owned exclusively by **Gemini Neon High** (`neon_high`).
//! Strictly FoW-only (`BotObservation` only) and bounded by 80 APM / 6-per-sec burst.

pub mod air;
pub mod engineers;
pub mod genes;
pub mod geom;
pub mod helis;
pub mod infantry;
pub mod infantry_aa;
pub mod macro_plan;
pub mod plans;
pub mod rush;
pub mod state;
pub mod support;
pub mod tank_combat;
pub mod tanks;
pub mod thoughts;

use rts_sim::PlayerCommand;

use crate::apm::ApmLimiter;
use crate::competitors::{shipped_genome, CompetitorBot, EvolvableBot};
use crate::gene::Gene;
use crate::observe::{BotObservation, ObservedNoise};
use crate::plan::Plan;
use crate::thoughts::Thought;
use crate::BotDifficulty;

use genes::Params;
use macro_plan::CmdList;
use state::Memory;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Competitor {
    pub player_id: u8,
    pub team_id: u8,
    pub difficulty: BotDifficulty,
    pub params: Params,
    decision_interval_ticks: u32,
    last_decision_tick: u32,
    initialized: bool,
    memory: Memory,
    mind: thoughts::Mind,
    pub apm: ApmLimiter,
}

impl Competitor {
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self {
        Self::from_genome(player_id, team_id, difficulty, &shipped_genome::<Self>())
    }

    pub fn attach_script(&mut self) {
        self.mind.attach_script();
    }
}

impl EvolvableBot for Competitor {
    fn genes() -> &'static [Gene] {
        genes::GENES
    }

    fn genome_json() -> &'static str {
        include_str!("genome.json")
    }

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
            params: Params::decode(genome),
            decision_interval_ticks,
            last_decision_tick: 0,
            initialized: false,
            memory: Memory::default(),
            mind: thoughts::Mind::new(player_id),
            apm: ApmLimiter::default(),
        }
    }
}

impl CompetitorBot for Competitor {
    fn id(&self) -> &'static str {
        "neon_high"
    }

    fn display_name(&self) -> &'static str {
        "Gemini Neon High"
    }

    fn snapshot_state(&self) -> Result<serde_json::Value, String> {
        serde_json::to_value(self).map_err(|e| format!("failed to serialize neon_high: {e}"))
    }

    fn player_id(&self) -> u8 {
        self.player_id
    }

    fn team_id(&self) -> u8 {
        self.team_id
    }

    fn hear(&mut self, noises: &[ObservedNoise]) {
        self.memory.record_noises(noises, self.last_decision_tick);
    }

    fn plans(&self) -> &'static [Plan] {
        plans::PLANS
    }

    fn follow_plan(&mut self, plan: usize) {
        self.memory.playbook = plans::Playbook::from_index(plan);
    }

    fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand> {
        let tick = obs.tick;
        if self.initialized
            && tick.saturating_sub(self.last_decision_tick) < self.decision_interval_ticks
        {
            return Vec::new();
        }
        self.initialized = true;
        self.last_decision_tick = tick;

        self.memory.refresh(obs, &self.params);

        let mut cmds: CmdList = Vec::new();
        support::micro_support(obs, &mut self.memory, &self.params, &mut cmds);
        macro_plan::plan_production(obs, &self.memory, &self.params, &mut cmds);
        engineers::micro_engineers(obs, &mut self.memory, &self.params, &mut cmds);
        infantry::micro_infantry(obs, &mut self.memory, &self.params, &mut cmds);
        tanks::micro_tanks(obs, &mut self.memory, &self.params, &mut cmds);
        if self.memory.playbook == plans::Playbook::Air {
            air::micro_air_pack(obs, &mut self.memory, &mut cmds);
        } else {
            helis::micro_helis(obs, &mut self.memory, &mut cmds);
        }

        let admitted = self.apm.admit_prioritized(tick, cmds);
        self.memory.record_admitted(&admitted, tick);
        self.mind.reflect(obs, &self.memory, &admitted);
        admitted
    }

    fn take_thought(&mut self) -> Option<Thought> {
        self.mind.take()
    }
}
