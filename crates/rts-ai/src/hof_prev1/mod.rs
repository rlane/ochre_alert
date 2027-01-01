//! Frozen Hall-of-Fame anchor `hof:prev1` (`hof_r36_opus`): Round 36 #1 `opus_med` @ `5bb1f9e`.
//!
//! Most recent winner: arena Elo is anchored on it at `1900.0`.
//! This is the exact Round 36 tournament version (including its evolved genome, if any).
//! It is frozen, so `rts-arena evolve` never tunes it. Do not edit.
//! Gated behind the `hof_anchors` Cargo feature so routine worker builds stay fast.

pub mod barrage;
pub mod derricks;
pub mod engineers;
pub mod flank;
pub mod genes;
pub mod geom;
pub mod guns;
pub mod helicopters;
pub mod infantry;
pub mod memory;
pub mod openings;
pub mod orders;
pub mod pickets;
pub mod planner;
pub mod plans;
pub mod rush;
pub mod scout;
pub mod siege;
pub mod spy;
pub mod support;
pub mod tanks;
pub mod targets;
pub mod thoughts;
pub mod waves;

use std::collections::BTreeSet;

use rts_sim::PlayerCommand;

use crate::apm::{ApmLimiter, CommandPriority};
use crate::competitors::{shipped_genome, CompetitorBot, EvolvableBot};
use crate::gene::Gene;
use crate::observe::{BotObservation, ObservedNoise};
use crate::plan::Plan;
use crate::thoughts::Thought;
use crate::BotDifficulty;
use memory::TacticalMemory;
use orders::{command_priority, command_unit_ids, OrderDedupe};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Competitor {
    pub player_id: u8,
    pub team_id: u8,
    pub difficulty: BotDifficulty,
    decision_interval_ticks: u32,
    last_decision_tick: u32,
    heard_tick: u32,
    initialized: bool,
    memory: TacticalMemory,
    mind: thoughts::Mind,
    support: support::SupportState,
    dedupe: OrderDedupe,
    pub apm: ApmLimiter,
}

impl Competitor {
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self {
        Self::from_genome(player_id, team_id, difficulty, &shipped_genome::<Self>())
    }

    pub fn attach_script(&mut self) {
        self.mind.attach_script();
    }

    fn with_params(player_id: u8, team_id: u8, difficulty: BotDifficulty, params: genes::Params) -> Self {
        let decision_interval_ticks = match difficulty {
            BotDifficulty::Easy => 30,
            BotDifficulty::Normal => 15,
            BotDifficulty::Hard | BotDifficulty::Brutal => 8,
        };
        Self {
            player_id,
            team_id,
            difficulty,
            decision_interval_ticks,
            last_decision_tick: 0,
            heard_tick: 0,
            initialized: false,
            memory: TacticalMemory { params, ..TacticalMemory::default() },
            mind: thoughts::Mind::new(player_id),
            support: support::SupportState::default(),
            dedupe: OrderDedupe::default(),
            apm: ApmLimiter::default(),
        }
    }

    /// Restores the bookkeeping of a command the APM cap dropped, except for units in `kept`.
    fn roll_back(&mut self, c: &PlayerCommand, kept: &BTreeSet<u32>, snap: &TacticalMemory) {
        let mem = &mut self.memory;
        for id in command_unit_ids(c).into_iter().filter(|id| !kept.contains(id)) {
            match snap.last_order_tick.get(&id) {
                Some(&t) => mem.last_order_tick.insert(id, t),
                None => mem.last_order_tick.remove(&id),
            };
        }
        match c {
            PlayerCommand::BuildOrder { .. } => mem.pending_build = snap.pending_build,
            PlayerCommand::SetRally { building_id, .. } => {
                if !snap.rallied_buildings.contains(building_id) {
                    mem.rallied_buildings.retain(|b| b != building_id);
                }
            }
            _ => {}
        }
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
        Self::with_params(player_id, team_id, difficulty, genes::Params::decode(genome))
    }
}

impl CompetitorBot for Competitor {
    fn id(&self) -> &'static str {
        "hof_r36_opus"
    }

    fn display_name(&self) -> &'static str {
        "HoF Prev1 (R36 #1 opus_med)"
    }

    fn snapshot_state(&self) -> Result<serde_json::Value, String> {
        serde_json::to_value(self).map_err(|e| format!("failed to serialize opus_med: {e}"))
    }

    fn player_id(&self) -> u8 {
        self.player_id
    }

    fn team_id(&self) -> u8 {
        self.team_id
    }

    fn plans(&self) -> &'static [Plan] {
        plans::PLANS
    }

    fn follow_plan(&mut self, plan: usize) {
        self.memory.playbook = plans::Playbook::from_index(plan);
    }

    fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand> {
        let tick = obs.tick;
        self.heard_tick = tick;
        if self.initialized
            && tick.saturating_sub(self.last_decision_tick) < self.decision_interval_ticks
        {
            return Vec::new();
        }
        if !self.initialized && tick < (self.player_id as u32 % 5) {
            return Vec::new();
        }
        if !self.initialized {
            self.initialized = true;
            self.memory.wave_state_tick = tick;
        }
        self.last_decision_tick = tick;
        let mem = &mut self.memory;
        mem.refresh(obs);

        // Orders dropped by the APM cap are rolled back to this state below: a unit must not wait
        // out a cooldown for an order it never received.
        let snap = mem.clone();

        let mut cmds = Vec::new();
        let full_tech = self.difficulty != BotDifficulty::Easy;
        let mut credits = obs.economy.credits.max(0.0);
        if barrage::affordable(obs, mem) {
            let shelled = barrage::shell_trenches(obs, mem, &mut cmds);
            credits -= if shelled > 0.0 { shelled } else { barrage::call_barrage(obs, mem, &mut cmds) };
        }
        planner::plan_production(obs, mem, credits, full_tech, &mut cmds);
        engineers::micro_engineers(obs, mem, credits, full_tech, &mut cmds);
        scout::scout_home_half(obs, mem, &mut cmds);
        siege::micro_siege(obs, mem, &mut cmds);
        if mem.playbook == plans::Playbook::Gunline {
            derricks::escort_raid(obs, mem, &mut cmds);
            pickets::micro_pickets(obs, mem, &mut cmds);
            spy::micro_spy(obs, mem, &mut cmds);
        }
        infantry::micro_infantry(obs, mem, &mut cmds);
        tanks::micro_tanks(obs, mem, &mut cmds);
        helicopters::micro_helicopters(obs, mem, &mut cmds);
        waves::ping_wave(obs, mem, &mut cmds);
        self.support.shield_docking(&mut cmds);
        self.support.dock_tanks(obs, mem, &mut cmds);

        // 80 APM: drop orders that merely repeat one still in effect for every unit addressed.
        let cmds = self.dedupe.filter(obs, cmds);

        let mut prioritized: Vec<(CommandPriority, PlayerCommand)> =
            cmds.into_iter().map(|c| (command_priority(obs, &c), c)).collect();
        prioritized.sort_by_key(|(p, _)| *p);
        let budget = self.apm.available_budget(tick).min(prioritized.len());
        let dropped = prioritized.split_off(budget);
        if !dropped.is_empty() {
            let kept: BTreeSet<u32> =
                prioritized.iter().flat_map(|(_, c)| command_unit_ids(c)).collect();
            for (_, c) in &dropped {
                self.roll_back(c, &kept, &snap);
            }
        }
        let admitted = self.apm.admit_prioritized(tick, prioritized);
        self.dedupe.record(tick, &admitted);
        self.mind.reflect(obs, &self.memory, &admitted);
        admitted
    }

    fn hear(&mut self, noises: &[ObservedNoise]) {
        self.memory.hear_guns(self.heard_tick, noises);
    }

    fn take_thought(&mut self) -> Option<Thought> {
        self.mind.take()
    }
}
