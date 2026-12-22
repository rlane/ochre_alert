//! Frozen Iteration-0 baseline AI snapshot (`BaselineV0`).
//!
//! Preserves the exact original `SkirmishBot` planner & tactics from commit `fb4c363`,
//! wrapped with the strict 120 APM limiter and fair static-terrain passability check,
//! serving as a permanent, immutable benchmark opponent for the self-play ladder.

pub mod planner;
pub mod tactics;

use rts_sim::{PlayerCommand, World};

use crate::apm::ApmLimiter;
use crate::observe::BotObservation;
use crate::BotDifficulty;
use planner::{pick_exploration_target, plan_production, TechFocus};
use tactics::{micro_engineers, micro_helicopters, micro_infantry, micro_tanks, TacticalMemory};

/// Immutable Iteration-0 baseline bot (original repo logic under strict 120 APM cap).
#[derive(Debug, Clone)]
pub struct BaselineV0Bot {
    pub player_id: u8,
    pub team_id: u8,
    pub difficulty: BotDifficulty,
    pub focus: TechFocus,
    decision_interval_ticks: u32,
    last_decision_tick: u32,
    initialized: bool,
    memory: TacticalMemory,
    pub apm: ApmLimiter,
}

impl BaselineV0Bot {
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self {
        let decision_interval_ticks = match difficulty {
            BotDifficulty::Easy => 30,
            BotDifficulty::Normal => 15,
            BotDifficulty::Hard | BotDifficulty::Brutal => 8,
        };
        Self {
            player_id,
            team_id,
            difficulty,
            focus: TechFocus::for_player(player_id),
            decision_interval_ticks,
            last_decision_tick: 0,
            initialized: false,
            memory: TacticalMemory::default(),
            apm: ApmLimiter::default(),
        }
    }

    pub fn think_player_commands(&mut self, world: &World) -> Vec<PlayerCommand> {
        if world.demo_mode || world.winner_team().is_some() {
            return Vec::new();
        }
        let obs = BotObservation::from_world(world, self.player_id, self.team_id);
        self.think_observation(&obs)
    }

    pub fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand> {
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

        self.memory.refresh(obs);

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

        plan_production(
            obs,
            self.focus,
            self.difficulty != BotDifficulty::Easy,
            rally_target,
            &mut self.memory.rallied_buildings,
            &mut cmds,
        );

        micro_engineers(
            obs,
            &mut self.memory,
            self.focus,
            self.difficulty != BotDifficulty::Easy,
            &mut cmds,
        );

        micro_infantry(obs, &mut self.memory, &mut cmds);
        micro_tanks(obs, &mut self.memory, &mut cmds);
        micro_helicopters(obs, &mut self.memory, &mut cmds);

        self.apm.admit_commands(tick, cmds)
    }
}
