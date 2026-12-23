//! Competitor AI owned exclusively by **Gemini Helium High** (`helium-high`).
//!
//! Fair-play rules:
//! - Only edit files inside `crates/rts-ai/src/competitors/helium_high/`.
//! - Strictly FoW-only (`BotObservation` only; NEVER inspect `terrain.building_occ` or `terrain.fow`).
//! - Hard 80 APM ceiling (`<= 80` commands per 60s rolling window, `<= 6` per 1s burst).

pub mod cmd;
pub mod planner;
pub mod tactics;

use rts_sim::PlayerCommand;

use crate::apm::ApmLimiter;
use crate::competitors::{CompetitorBot, EvolvableBot};
use crate::genome::BotGenome;
use crate::observe::BotObservation;
use crate::BotDifficulty;
use cmd::CmdQueue;
use planner::{pick_exploration_target, plan_production, TechFocus};
use tactics::{micro_engineers, micro_helicopters, micro_infantry, micro_tanks, TacticalMemory};

#[derive(Debug, Clone)]
pub struct Competitor {
    pub player_id: u8,
    pub team_id: u8,
    pub difficulty: BotDifficulty,
    pub focus: TechFocus,
    pub genome: BotGenome,
    decision_interval_ticks: u32,
    last_decision_tick: u32,
    initialized: bool,
    memory: TacticalMemory,
    pub apm: ApmLimiter,
}

impl Competitor {
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self {
        let mut genome = BotGenome::default();
        genome.name = "helium_high".to_string();
        genome.decision_interval = 6;
        genome.tech_dispatch_discount = 90.0;
        genome.wave_power_threshold = 15;
        genome.wave_tanks_threshold = 3;
        genome.wave_known_base_power = 10;
        genome.wave_max_wait_ticks = 420;
        genome.inf_fortify_max_ratio = 0.55;
        genome.repair_search_radius = 90.0;
        genome.scrap_search_radius = 200.0;
        genome.clamp();
        let decision_interval_ticks = match difficulty {
            BotDifficulty::Easy => 30,
            BotDifficulty::Normal => 15,
            BotDifficulty::Hard | BotDifficulty::Brutal => genome.decision_interval.clamp(4, 16),
        };
        Self {
            player_id,
            team_id,
            difficulty,
            focus: TechFocus::for_player(player_id),
            genome,
            decision_interval_ticks,
            last_decision_tick: 0,
            initialized: false,
            memory: TacticalMemory::default(),
            apm: ApmLimiter::default(),
        }
    }
}

// No tunable genes yet; see "Choosing genes" in docs/AI_GENOME_EVOLUTION.md.
impl EvolvableBot for Competitor {
    fn from_genome(player_id: u8, team_id: u8, difficulty: BotDifficulty, _genome: &[f32]) -> Self {
        Self::new(player_id, team_id, difficulty)
    }
}

impl CompetitorBot for Competitor {
    fn id(&self) -> &'static str {
        "helium_high"
    }

    fn display_name(&self) -> &'static str {
        "Gemini Helium High"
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
        if !self.initialized && tick < (self.player_id as u32 % 5) {
            return Vec::new();
        }
        self.initialized = true;
        self.last_decision_tick = tick;

        self.memory.refresh(obs, &self.genome);

        let mut queue = CmdQueue::new();
        let (home_x, home_z) = self.memory.home(obs);
        let rally_target = pick_exploration_target(
            obs,
            home_x,
            home_z,
            &self.memory.remembered_enemy_buildings,
            self.memory.scout_phase,
            false,
        );

        plan_production(
            obs,
            self.focus,
            self.difficulty != BotDifficulty::Easy,
            &self.genome,
            self.memory.intel,
            rally_target,
            &self.memory.rallied_buildings,
            &mut queue,
        );

        micro_engineers(
            obs,
            &mut self.memory,
            self.focus,
            self.difficulty != BotDifficulty::Easy,
            &self.genome,
            &mut queue,
        );

        micro_infantry(obs, &mut self.memory, &self.genome, &mut queue);
        micro_tanks(obs, &mut self.memory, &self.genome, &mut queue);
        micro_helicopters(obs, &mut self.memory, &self.genome, &mut queue);

        queue.flush(tick, &mut self.apm, &mut self.memory)
    }
}
