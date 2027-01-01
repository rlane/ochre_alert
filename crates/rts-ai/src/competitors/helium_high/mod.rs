//! Competitor AI owned exclusively by **Gemini Helium High** (`helium_high`).
//!
//! Clean-slate `ai3` combined-arms architecture:
//! - Strictly FoW-only (`BotObservation` + `hear()` gunfire contacts only).
//! - Hard 80 APM ceiling (`<= 80` commands / 60s, `<= 6` / 1s burst).
//! - Short-range Tank reverse gear, Factory/Helipad docking repair, `HoldFire` stealth
//!   spotters, `6.5t/8.0t/18.0t` anti-stealth sweeps, Helicopter gunships & fast drops,
//!   tactical Smoke/Artillery calls, multi-axis flanking wings, and 2v2 `MapPing` comms.

pub mod air_support;
pub mod armor;
pub mod vanguard;
pub mod cmd;
pub mod defense;
pub mod economy;
pub mod engineers;
pub mod field;
pub mod genes;
pub mod infantry;
pub mod intel;
pub mod memory;
pub mod plans;
pub mod spearhead;
pub mod thoughts;

use rts_sim::PlayerCommand;

use crate::apm::ApmLimiter;
use crate::competitors::{shipped_genome, CompetitorBot, EvolvableBot};
use crate::gene::Gene;
use crate::observe::{BotObservation, ObservedNoise};
use crate::plan::Plan;
use crate::thoughts::Thought;
use crate::BotDifficulty;

use air_support::micro_air_and_support;
use armor::micro_tanks;
use vanguard::run_vanguard;
use cmd::CmdQueue;
use economy::{plan_economy, update_strategic_mode};
use engineers::micro_engineers;
use genes::Params;
use infantry::micro_infantry;
use memory::TacticalMemory;
use plans::Playbook;
use spearhead::run_spearhead;
use thoughts::Mind;

/// Clean-slate Gemini Helium High bot instance.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Competitor {
    pub player_id: u8,
    pub team_id: u8,
    pub difficulty: BotDifficulty,
    pub params: Params,
    pub playbook: Playbook,
    decision_interval_ticks: u32,
    last_decision_tick: u32,
    initialized: bool,
    pending_noises: Vec<ObservedNoise>,
    memory: TacticalMemory,
    mind: Mind,
    pub apm: ApmLimiter,
}

impl Competitor {
    /// Creates a new `helium_high` bot using its shipped evolved genome.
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

    fn genome_epoch() -> u32 {
        1
    }

    fn from_genome(player_id: u8, team_id: u8, difficulty: BotDifficulty, genome: &[f32]) -> Self {
        let params = Params::decode(genome);
        let decision_interval_ticks = match difficulty {
            BotDifficulty::Easy => 24,
            BotDifficulty::Normal => 12,
            BotDifficulty::Hard | BotDifficulty::Brutal => 6,
        };
        Self {
            player_id,
            team_id,
            difficulty,
            params,
            playbook: Playbook::default(),
            decision_interval_ticks,
            last_decision_tick: 0,
            initialized: false,
            pending_noises: Vec::new(),
            memory: TacticalMemory::default(),
            mind: Mind::new(player_id),
            apm: ApmLimiter::default(),
        }
    }
}

impl CompetitorBot for Competitor {
    fn id(&self) -> &'static str {
        "helium_high"
    }

    fn display_name(&self) -> &'static str {
        "Gemini Helium High"
    }

    fn snapshot_state(&self) -> Result<serde_json::Value, String> {
        serde_json::to_value(self).map_err(|e| format!("failed to serialize helium_high: {e}"))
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
        self.playbook = Playbook::from_index(plan);
    }

    fn hear(&mut self, noises: &[ObservedNoise]) {
        self.pending_noises.extend_from_slice(noises);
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

        if !self.pending_noises.is_empty() {
            self.memory.record_noises(tick, &self.pending_noises);
            self.pending_noises.clear();
        }
        self.memory.refresh(obs, self.player_id);

        let mut queue = CmdQueue::new();
        if !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty() {
            self.memory.is_2v2 = true;
        }
        let is_2v2 = self.memory.is_2v2;
        let field = field::InfluenceField::build(obs, &self.memory, is_2v2);
        match self.playbook {
            Playbook::IronLine => {
                update_strategic_mode(obs, &mut self.memory, &field, &self.params, is_2v2);
                let saving_for = plan_economy(obs, &mut self.memory, &field, &self.params, is_2v2, &mut queue);
                micro_engineers(obs, &mut self.memory, &field, true, &mut queue);
                micro_infantry(obs, &mut self.memory, &field, &mut queue);
                micro_tanks(obs, &mut self.memory, &field, &self.params, &mut queue);
                micro_air_and_support(obs, &mut self.memory, &field, &self.params, saving_for, &mut queue);
            }
            Playbook::Vanguard => {
                run_vanguard(obs, &mut self.memory, &field, &self.params, is_2v2, &mut queue);
            }
            Playbook::Spearhead => {
                run_spearhead(obs, &mut self.memory, &field, &self.params, is_2v2, &mut queue);
            }
        }

        let admitted = queue.flush(tick, &mut self.apm, &mut self.memory);
        self.mind.reflect(obs, &self.memory, self.playbook, &admitted);
        admitted
    }

    fn take_thought(&mut self) -> Option<Thought> {
        self.mind.take()
    }
}
