//! Competitor AI owned exclusively by **Claude Opus 5.5 Medium** (`opus-med`).
//!
//! Fair-play rules:
//! - Only edit files inside `crates/rts-ai/src/competitors/opus_med/`.
//! - Strictly FoW-only (`BotObservation` only; NEVER inspect `terrain.building_occ` or `terrain.fow`).
//! - Hard 80 APM ceiling (`<= 80` commands per 60s rolling window, `<= 6` per 1s burst).

pub mod derricks;
pub mod engineers;
pub mod genes;
pub mod geom;
pub mod helicopters;
pub mod infantry;
pub mod memory;
pub mod orders;
pub mod pickets;
pub mod planner;
pub mod scout;
pub mod support;
pub mod tanks;
pub mod targets;
pub mod waves;

use std::collections::BTreeSet;

use rts_sim::types::UnitKind;
use rts_sim::PlayerCommand;

use crate::apm::{ApmLimiter, CommandPriority};
use crate::competitors::{shipped_genome, CompetitorBot, EvolvableBot};
use crate::gene::Gene;
use crate::observe::BotObservation;
use crate::BotDifficulty;
use memory::TacticalMemory;
use orders::{command_priority, command_unit_ids, OrderDedupe};

/// Build tag (printed only in `OPUS_DEBUG` traces).
pub const OPUS_BUILD_TAG: &str = "opus-med-r11";

#[derive(Debug, Clone)]
pub struct Competitor {
    pub player_id: u8,
    pub team_id: u8,
    pub difficulty: BotDifficulty,
    decision_interval_ticks: u32,
    last_decision_tick: u32,
    initialized: bool,
    memory: TacticalMemory,
    support: support::SupportState,
    dedupe: OrderDedupe,
    pub apm: ApmLimiter,
}

impl Competitor {
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self {
        Self::from_genome(player_id, team_id, difficulty, &shipped_genome::<Self>())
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
            initialized: false,
            memory: TacticalMemory { params, ..TacticalMemory::default() },
            support: support::SupportState::default(),
            dedupe: OrderDedupe::default(),
            apm: ApmLimiter::default(),
        }
    }
}

impl Competitor {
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
            PlayerCommand::HelipadReload { heli_ids, .. } => {
                mem.reloading_helis.retain(|h| !heli_ids.contains(h) || snap.reloading_helis.contains(h));
            }
            PlayerCommand::SetRally { building_id, .. } => {
                if !snap.rallied_buildings.contains(building_id) {
                    mem.rallied_buildings.retain(|b| b != building_id);
                }
            }
            _ => {}
        }
    }

    fn debug_state(&mut self, obs: &BotObservation<'_>, cmds: usize) {
        let budget = self.apm.available_budget(obs.tick);
        let mem = &self.memory;
        let count = |k| geom::of_kind(&obs.my_units, k).count();
        eprintln!(
            "[{} p{} t={}] cr={:.0} E/I/T/H={}/{}/{}/{} bld={:?} enemy={:.1} pend={:?} wave={} retreat_until={} cmds={} budget={} prior={:.1} lost={:.0} killed={:.0}",
            OPUS_BUILD_TAG,
            obs.player_id,
            obs.tick,
            obs.economy.credits,
            count(UnitKind::Engineer),
            count(UnitKind::Infantry),
            count(UnitKind::Tank),
            count(UnitKind::Helicopter),
            obs.my_buildings.iter().map(|b| (b.kind, b.is_complete(), b.queue_len)).collect::<Vec<_>>(),
            mem.enemy_power_est(obs.tick),
            mem.pending_build.map(|p| (p.kind, p.x as i32, p.z as i32, p.issued_tick)),
            mem.committed_attackers.len(),
            mem.retreat_until,
            cmds,
            budget,
            mem.enemy_army_prior(obs),
            mem.my_lost_value,
            mem.enemy_killed_value,
        );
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
        "opus_med"
    }

    fn display_name(&self) -> &'static str {
        "Claude Opus 5.5 Medium"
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
        let credits = (obs.economy.credits - self.support.plan(obs)).max(0.0);
        planner::plan_production(obs, mem, credits, full_tech, &mut cmds);
        engineers::micro_engineers(obs, mem, credits, full_tech, &mut cmds);
        scout::scout_home_half(obs, mem, &mut cmds);
        pickets::micro_pickets(obs, mem, &mut cmds);
        infantry::micro_infantry(obs, mem, &mut cmds);
        tanks::micro_tanks(obs, mem, &mut cmds);
        helicopters::micro_helicopters(obs, mem, &mut cmds);
        waves::ping_wave(obs, mem, &mut cmds);
        self.support.shield_docking(&mut cmds);
        self.support.act(obs, &mut cmds);

        if std::env::var("OPUS_DEBUG").is_ok() && tick % 200 < self.decision_interval_ticks {
            self.debug_state(obs, cmds.len());
        }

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
        if std::env::var("OPUS_CMDS").is_ok() {
            for c in &admitted {
                eprintln!("[cmd p{} t={}] {:?}", obs.player_id, tick / 20, c);
            }
        }
        admitted
    }
}
