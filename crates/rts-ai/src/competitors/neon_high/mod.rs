//! Competitor AI owned exclusively by **Gemini Neon High** (`neon-high`).
//!
//! Fair-play rules:
//! - Only edit files inside `crates/rts-ai/src/competitors/neon_high/`.
//! - Strictly FoW-only (`BotObservation` only; NEVER inspect `terrain.building_occ` or `terrain.fow`).
//! - Hard 80 APM ceiling (`<= 80` commands per 60s rolling window, `<= 6` per 1s burst).

pub mod planner;
pub mod state;
pub mod tactics;

use rts_sim::PlayerCommand;

use crate::apm::{ApmLimiter, CommandPriority};
use crate::competitors::{CompetitorBot, EvolvableBot};
use crate::observe::BotObservation;
use crate::BotDifficulty;
use planner::{pick_exploration_target, plan_production, TechFocus};
use state::TacticalMemory;
use tactics::{
    micro_engineers, micro_helicopters, micro_infantry, micro_support_abilities, micro_tanks,
};

#[derive(Debug, Clone)]
pub struct Competitor {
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

impl Competitor {
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self {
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
        "neon_high"
    }

    fn display_name(&self) -> &'static str {
        "Gemini Neon High"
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
        self.initialized = true;
        self.last_decision_tick = tick;

        self.memory.refresh(obs);

        let mut cmds: Vec<(CommandPriority, PlayerCommand)> = Vec::new();
        let (home_x, home_z) = self.memory.home(obs);
        let rally_target = pick_exploration_target(
            obs,
            home_x,
            home_z,
            &self.memory.remembered_enemy_buildings,
            self.memory.scout_phase,
            false,
        );

        let allow_full_tech = self.difficulty != BotDifficulty::Easy;

        // 1. Adaptive Macro Economy & Exact Shadow-Tracked Production
        plan_production(
            obs,
            &self.memory,
            self.focus,
            allow_full_tech,
            rally_target,
            &mut cmds,
        );

        // 1b. Off-Map Support (ArtilleryCall, SmokeCall), Dock Ejection Safety & Team Map Pings
        micro_support_abilities(obs, &mut self.memory, &mut cmds);

        // 2. Engineers: Emergency Retreat, T2 Pre-Staging & Zero-Fail Build, Batched Repair, Field Tank Repair, Safe Scrap
        micro_engineers(obs, &mut self.memory, self.focus, allow_full_tech, &mut cmds);

        // 3. Infantry: Forest+Fortify Ambush, Early Scout, Forward Spotter, AA Focus, Garrison Rescue
        micro_infantry(obs, &mut self.memory, &mut cmds);

        // 4. Tanks: Stationary Fire Discipline, Anti-Bazooka Kite, Focus Fire, Scrap Denial, Wide Concaves
        micro_tanks(obs, &mut self.memory, &mut cmds);

        // 5. Helicopters: Standoff Rocket Micro (>16-tile AA Range), AA Evasion, Smart Helipad Reload
        micro_helicopters(obs, &mut self.memory, &mut cmds);

        // Admit strictly within 80 APM / 6-per-sec burst using explicit tactical priorities,
        // and sync memory strictly with admitted commands so state never desyncs!
        let admitted = self.apm.admit_prioritized(tick, cmds);
        self.memory.record_admitted_commands(tick, &admitted);
        admitted
    }
}
