//! Competitor AI owned exclusively by **Gemini Hydrogen High** (`hydrogen-high`).
//!
//! Fair-play rules:
//! - Only edit files inside `crates/rts-ai/src/competitors/hydrogen_high/`.
//! - Strictly FoW-only (`BotObservation` only; NEVER inspect `terrain.building_occ` or `terrain.fow`).
//! - Hard 80 APM ceiling (`<= 80` commands per 60s rolling window, `<= 6` per 1s burst).

pub mod planner;
pub mod tactics;

use rts_sim::PlayerCommand;

use crate::apm::{ApmLimiter, CommandPriority};
use crate::competitors::{CompetitorBot, EvolvableBot};
use crate::genome::BotGenome;
use crate::observe::BotObservation;
use crate::BotDifficulty;
use planner::{pick_exploration_target, plan_production, TechFocus, ThreatIntel};
use tactics::{micro_engineers, micro_helicopters, micro_infantry, micro_tanks, TacticalMemory};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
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
        genome.name = "hydrogen_high".to_string();
        genome.decision_interval = 5;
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
        "hydrogen_high"
    }

    fn display_name(&self) -> &'static str {
        "Gemini Hydrogen High"
    }

    fn player_id(&self) -> u8 {
        self.player_id
    }

    fn team_id(&self) -> u8 {
        self.team_id
    }

    fn snapshot_state(&self) -> Result<serde_json::Value, String> {
        serde_json::to_value(self).map_err(|e| format!("failed to serialize hydrogen_high: {e}"))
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

        let (home_x, home_z) = self.memory.home(obs);
        let intel = ThreatIntel::from_obs(
            obs,
            home_x,
            home_z,
            &self.memory.remembered_enemy_kinds,
            self.genome.under_attack_radius,
            self.memory.recent_enemy_inf_peak,
            self.memory.advancing_rush_active(tick),
        );

        let mut prioritized_cmds: Vec<(CommandPriority, PlayerCommand)> = Vec::new();
        let rally_target = pick_exploration_target(
            obs,
            home_x,
            home_z,
            &self.memory.remembered_enemy_buildings,
            self.memory.scout_phase,
            false,
        );

        // Run Engineer macro construction before unit production so BuildOrder credits
        // are reserved first (eliminates same-tick Barracks vs BuildOrder credit race).
        let reserved_build_credits = micro_engineers(
            obs,
            &mut self.memory,
            self.focus,
            self.difficulty != BotDifficulty::Easy,
            &self.genome,
            &intel,
            &mut prioritized_cmds,
        );

        plan_production(
            obs,
            self.focus,
            self.difficulty != BotDifficulty::Easy,
            &self.genome,
            &intel,
            rally_target,
            reserved_build_credits,
            &mut self.memory.rallied_buildings,
            &mut self.memory.pending_queues,
            &mut prioritized_cmds,
        );

        micro_infantry(
            obs,
            &mut self.memory,
            &self.genome,
            &intel,
            &mut prioritized_cmds,
        );
        micro_tanks(obs, &mut self.memory, &self.genome, &mut prioritized_cmds);
        micro_helicopters(obs, &mut self.memory, &self.genome, &mut prioritized_cmds);

        // Priority-aware APM budget guard: keep 1-2 emergency slots free for CriticalSurvival /
        // MacroProduction instead of letting Housekeeping / routine Movement saturate the 1s burst cap.
        let avail = self.apm.available_budget(tick);
        if avail <= 2 {
            prioritized_cmds.retain(|(p, _)| *p <= CommandPriority::ArmyMovement);
        }
        if avail <= 1 {
            prioritized_cmds.retain(|(p, _)| *p <= CommandPriority::TacticalMicro);
        }

        let admitted = self.apm.admit_prioritized(tick, prioritized_cmds);
        self.memory.record_admitted_commands(tick, &admitted);
        admitted
    }
}
