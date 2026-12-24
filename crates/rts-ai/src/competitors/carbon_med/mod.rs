//! Competitor AI owned exclusively by **Gemini Carbon Medium** (`carbon-med`).
//!
//! Fair-play rules:
//! - Only edit files inside `crates/rts-ai/src/competitors/carbon_med/`.
//! - Strictly FoW-only (`BotObservation` only; NEVER inspect `terrain.building_occ` or `terrain.fow`).
//! - Hard 80 APM ceiling (`<= 80` commands per 60s rolling window, `<= 6` per 1s burst).

pub mod genes;
pub mod planner;
pub mod tactics;

use rts_sim::PlayerCommand;

use crate::apm::ApmLimiter;
use crate::competitors::{shipped_genome, CompetitorBot, EvolvableBot};
use crate::gene::Gene;
use crate::genome::BotGenome;
use crate::observe::BotObservation;
use crate::BotDifficulty;
use genes::Params;
use planner::{pick_exploration_target, plan_production, TechFocus};
use tactics::{
    admit_and_commit_prioritized, micro_engineers, micro_helicopters, micro_infantry,
    micro_support_abilities, micro_tanks, TacticalMemory,
};

#[derive(Debug, Clone)]
pub struct Competitor {
    pub player_id: u8,
    pub team_id: u8,
    pub difficulty: BotDifficulty,
    pub focus: TechFocus,
    pub genome: BotGenome,
    pub params: Params,
    decision_interval_ticks: u32,
    last_decision_tick: u32,
    initialized: bool,
    memory: TacticalMemory,
    pub apm: ApmLimiter,
}

impl Competitor {
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self {
        Self::from_genome(player_id, team_id, difficulty, &shipped_genome::<Self>())
    }
}

impl EvolvableBot for Competitor {
    fn genes() -> &'static [Gene] {
        genes::GENES
    }

    fn genome_json() -> &'static str {
        include_str!("genome.json")
    }

    fn from_genome(player_id: u8, team_id: u8, difficulty: BotDifficulty, genome_vals: &[f32]) -> Self {
        let params = Params::decode(genome_vals);
        let mut genome = BotGenome::default();
        genome.name = "carbon_med".to_string();
        genome.decision_interval = 6;
        genome.tech_dispatch_discount = 0.0;
        genome.clamp();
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
            genome,
            params,
            decision_interval_ticks,
            last_decision_tick: 0,
            initialized: false,
            memory: TacticalMemory::default(),
            apm: ApmLimiter::default(),
        }
    }
}

impl CompetitorBot for Competitor {
    fn id(&self) -> &'static str {
        "carbon_med"
    }

    fn display_name(&self) -> &'static str {
        "Gemini Carbon Medium"
    }

    fn player_id(&self) -> u8 {
        self.player_id
    }

    fn team_id(&self) -> u8 {
        self.team_id
    }

    fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand> {
        let tick = obs.tick;
        if self.initialized
            && tick.saturating_sub(self.last_decision_tick) < self.decision_interval_ticks
        {
            return Vec::new();
        }
        if !self.initialized && tick < (self.player_id as u32 % 3) {
            return Vec::new();
        }
        self.initialized = true;
        self.last_decision_tick = tick;

        self.memory.refresh(obs, &self.genome, &self.params);

        let mut cmds = Vec::new();
        let (home_x, home_z) = self.memory.home(obs);
        let rally_target = pick_exploration_target(
            obs,
            home_x,
            home_z,
            &self.memory.remembered_enemy_buildings,
            self.memory.scout_phase,
            false,
        );

        let allow_heavy = self.difficulty != BotDifficulty::Easy;

        // 1. Macro economy, adaptive rush defense, and T2 combined-arms production
        plan_production(
            obs,
            &mut self.memory,
            self.focus,
            allow_heavy,
            &self.genome,
            &self.params,
            rally_target,
            &mut cmds,
        );

        // 2. Engineer survival, 238+ HP/s stacked combat repair, pre-staged build, & safe scrap
        micro_engineers(
            obs,
            &mut self.memory,
            self.focus,
            allow_heavy,
            &self.genome,
            &mut cmds,
        );

        // 3. Infantry Forest-stealth spotter, pre-collapse rescue, 3x-4.9x EHP Fortify, & AA focus
        micro_infantry(obs, &mut self.memory, &self.genome, &mut cmds);

        // 4. Tank damaged pullback, Engineer snipes, enemy scrap denial, & 21.4-tile spotted siege
        micro_tanks(obs, &mut self.memory, &self.genome, &self.params, &mut cmds);

        // 5. Helicopter 19.0-tile vector standoff, Helipad dock repair, & AWACS spotting
        micro_helicopters(obs, &mut self.memory, &self.genome, &mut cmds);

        // 6. Off-map Artillery ($1,000), tactical Smoke ($500), and team MapPing comms
        micro_support_abilities(obs, &mut self.memory, &mut cmds);

        // Enforce strict 80 APM / 6-per-sec burst limit and commit state ONLY for admitted commands
        admit_and_commit_prioritized(&mut self.apm, &mut self.memory, tick, cmds)
    }
}
