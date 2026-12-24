//! Frozen Hall-of-Fame anchor `hof:prev1` (`hof_r11_opus`): Round 11 #1 `opus_med` @ `0913826`.
//!
//! Most recent winner: arena Elo is anchored on it at `1900.0`.
//! This is the exact Round 11 tournament version, before the later module refactor. Evolution was
//! rejected for it in Round 11, so `genome.json` is empty and it plays its default genes. It is
//! frozen, so `rts-arena evolve` never tunes it. Do not edit.
//! Gated behind the `hof_anchors` Cargo feature so routine worker builds stay fast.

pub mod genes;
pub mod pickets;
pub mod planner;
pub mod rush;
pub mod support;
pub mod tactics;

use rts_sim::PlayerCommand;

use std::collections::BTreeSet;

use rts_sim::types::UnitKind;

use crate::apm::{ApmLimiter, CommandPriority};

/// Build tag (printed only in `OPUS_DEBUG` traces; also lets self-tests verify the binary).
pub const OPUS_BUILD_TAG: &str = "opus-med-r11";
use crate::competitors::{shipped_genome, CompetitorBot, EvolvableBot};
use crate::gene::Gene;
use crate::genome::BotGenome;
use crate::observe::BotObservation;
use crate::BotDifficulty;
use planner::{pick_exploration_target, plan_production, TechFocus, ThreatInfo};
use rush::{micro_rush, scout_home_half};
use tactics::{ping_wave, micro_engineers, micro_helicopters, micro_infantry, micro_tanks, TacticalMemory};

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
    support: support::SupportState,
    dedupe: OrderDedupe,
    pub apm: ApmLimiter,
}

impl Competitor {
    pub fn new(player_id: u8, team_id: u8, difficulty: BotDifficulty) -> Self {
        Self::from_genome(player_id, team_id, difficulty, &shipped_genome::<Self>())
    }

    fn with_params(player_id: u8, team_id: u8, difficulty: BotDifficulty, params: genes::Params) -> Self {
        let mut genome = BotGenome::default();
        genome.name = "hof_r11_opus".to_string();
        // Leaner tech-save floor: threat-scaled production adds defenders on demand.
        genome.tech_save_min_inf = 3;
        genome.inf_fortify_max_ratio = 1.0;
        // Cannon range is 54, Bazooka range 28.
        genome.tank_siege_standoff = tactics::TANK_STANDOFF;
        genome.inf_garrison_range = 18.0;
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
            memory: TacticalMemory { params, ..TacticalMemory::default() },
            support: support::SupportState::default(),
            dedupe: OrderDedupe::default(),
            apm: ApmLimiter::default(),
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
        "hof_r11_opus"
    }

    fn display_name(&self) -> &'static str {
        "HoF Prev1 (R11 #1 opus_med)"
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

        // Two-team games open on armor for both teammates.
        if obs.team_count == 2 {
            self.focus = TechFocus::ArmorFirst;
        }
        self.memory.refresh(obs, &self.genome);

        // Snapshot mutable order bookkeeping so APM-dropped commands can be rolled back
        // (a dropped order must not make a unit "wait out" a cooldown it never received!).
        let snap_orders = self.memory.last_order_tick.clone();
        let snap_pending = self.memory.pending_build;
        let snap_reloading = self.memory.reloading_helis.clone();
        let snap_rallied = self.memory.rallied_buildings.clone();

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

        let threat = ThreatInfo {
            enemy_inf: self.memory.enemy_count_est(tick, UnitKind::Infantry),
            enemy_tanks: self.memory.enemy_count_est(tick, UnitKind::Tank),
            enemy_helis: self.memory.enemy_count_est(tick, UnitKind::Helicopter),
            enemy_power: self.memory.enemy_power_est(tick),
        };

        let open_derricks = tactics::open_derricks(obs, &self.memory);
        let reserve = self.support.plan(obs);
        let banked;
        let prod_obs = if reserve > 0.0 {
            banked = support::with_reserve(obs, reserve);
            &banked
        } else {
            obs
        };
        plan_production(
            prod_obs,
            self.focus,
            self.difficulty != BotDifficulty::Easy,
            &self.genome,
            rally_target,
            &mut self.memory.rallied_buildings,
            threat,
            self.memory.rush,
            open_derricks,
            &self.memory.params,
            &mut self.memory.last_eng_queue_tick,
            &mut cmds,
        );

        micro_engineers(
            prod_obs,
            &mut self.memory,
            self.focus,
            self.difficulty != BotDifficulty::Easy,
            &self.genome,
            &mut cmds,
        );

        scout_home_half(obs, &mut self.memory, &mut cmds);
        pickets::micro_pickets(obs, &mut self.memory, &mut cmds);
        micro_rush(obs, &mut self.memory, &mut cmds);
        micro_infantry(obs, &mut self.memory, &self.genome, &mut cmds);
        micro_tanks(obs, &mut self.memory, &self.genome, &mut cmds);
        micro_helicopters(obs, &mut self.memory, &self.genome, &mut cmds);
        ping_wave(obs, &self.memory, &self.genome, &mut cmds);
        self.support.shield_docking(&mut cmds);
        self.support.act(obs, &mut cmds);

        if std::env::var("OPUS_DEBUG").is_ok() && tick % 200 < self.decision_interval_ticks {
            let cnt = |k: UnitKind| obs.my_units.iter().filter(|u| u.kind == k).count();
            eprintln!(
                "[{} p{} t={}] cr={:.0} E/I/T/H={}/{}/{}/{} bld={:?} threat={:?} pend={:?} retry={} commit={} retreat_until={} cmds={} budget={} rush={:?} derr={} prior={:.1} lost={:.0} killed={:.0}",
                OPUS_BUILD_TAG,
                obs.player_id,
                tick,
                obs.economy.credits,
                cnt(UnitKind::Engineer),
                cnt(UnitKind::Infantry),
                cnt(UnitKind::Tank),
                cnt(UnitKind::Helicopter),
                obs.my_buildings.iter().map(|b| (b.kind, b.is_complete(), b.queue_len)).collect::<Vec<_>>(),
                threat,
                self.memory.pending_build.map(|p| (p.kind, p.x as i32, p.z as i32, p.issued_tick)),
                self.memory.build_retry_count,
                self.memory.committed_attackers.len(),
                self.memory.retreat_until,
                cmds.len(),
                self.apm.available_budget(tick),
                self.memory.rush,
                obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count(),
                self.memory.enemy_army_prior(obs),
                self.memory.my_lost_value,
                self.memory.enemy_killed_value,
            );
        }

        // 80 APM: drop orders that merely repeat one still in effect for every unit addressed.
        let cmds = self.dedupe.filter(obs, cmds);

        // Priority-aware APM budgeting with rollback of dropped orders.
        let mut prioritized: Vec<(CommandPriority, PlayerCommand)> =
            cmds.into_iter().map(|c| (command_priority(obs, &c), c)).collect();
        prioritized.sort_by_key(|(p, _)| *p);
        let budget = self.apm.available_budget(tick);
        let dropped: Vec<PlayerCommand> = if prioritized.len() > budget {
            prioritized.split_off(budget).into_iter().map(|(_, c)| c).collect()
        } else {
            Vec::new()
        };
        if !dropped.is_empty() {
            let mut kept_units: BTreeSet<u32> = BTreeSet::new();
            for (_, c) in &prioritized {
                kept_units.extend(command_unit_ids(c));
            }
            for c in &dropped {
                for id in command_unit_ids(c) {
                    if kept_units.contains(&id) {
                        continue;
                    }
                    match snap_orders.get(&id) {
                        Some(&t) => {
                            self.memory.last_order_tick.insert(id, t);
                        }
                        None => {
                            self.memory.last_order_tick.remove(&id);
                        }
                    }
                }
                match c {
                    PlayerCommand::BuildOrder { .. } => self.memory.pending_build = snap_pending,
                    PlayerCommand::HelipadReload { heli_ids, .. } => {
                        for h in heli_ids {
                            if !snap_reloading.contains(h) {
                                self.memory.reloading_helis.remove(h);
                            }
                        }
                    }
                    PlayerCommand::SetRally { building_id, .. } => {
                        if !snap_rallied.contains(building_id) {
                            self.memory.rallied_buildings.retain(|b| b != building_id);
                        }
                    }
                    _ => {}
                }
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

/// Last admitted unit order: (kind tag, target x/z or entity id, tick).
#[derive(Debug, Clone, Copy)]
struct LastOrder {
    tag: u8,
    x: f32,
    z: f32,
    tick: u32,
}

/// Command-churn filter: re-issuing an identical move/attack/fortify to units that are already
/// executing it costs APM and does nothing.
#[derive(Debug, Clone, Default)]
pub struct OrderDedupe {
    last: std::collections::BTreeMap<u32, LastOrder>,
}

fn order_key(c: &PlayerCommand) -> Option<(u8, f32, f32, &[u32])> {
    match c {
        PlayerCommand::Move { unit_ids, x, z, shift_queue: false, .. } => Some((1, *x, *z, unit_ids)),
        PlayerCommand::AttackMove { unit_ids, x, z, shift_queue: false, .. } => {
            Some((2, *x, *z, unit_ids))
        }
        PlayerCommand::FormationMove { unit_ids, center_x, center_z, shift_queue: false, .. } => {
            Some((3, *center_x, *center_z, unit_ids))
        }
        PlayerCommand::AttackEntity { unit_ids, target_id, shift_queue: false, .. } => {
            Some((4, *target_id as f32, 0.0, unit_ids))
        }
        PlayerCommand::Fortify { unit_ids, enable: Some(true), .. } => Some((5, 0.0, 0.0, unit_ids)),
        _ => None,
    }
}

impl OrderDedupe {
    fn filter(&mut self, obs: &BotObservation<'_>, cmds: Vec<PlayerCommand>) -> Vec<PlayerCommand> {
        if obs.tick % 600 == 0 {
            let alive: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
            self.last.retain(|id, _| alive.contains(id));
        }
        cmds.into_iter()
            .filter(|c| {
                let Some((tag, x, z, ids)) = order_key(c) else { return true };
                if ids.is_empty() {
                    return true;
                }
                !ids.iter().all(|id| {
                    let Some(u) = obs.my_units.iter().find(|u| u.id == *id) else { return true };
                    let Some(lo) = self.last.get(id) else { return false };
                    if lo.tag != tag || obs.tick.saturating_sub(lo.tick) > 240 {
                        return false;
                    }
                    match tag {
                        4 => lo.x == x,
                        5 => u.is_fortified() || u.is_fortifying(),
                        _ => {
                            // Same destination (within 3t) and the unit is still on its way.
                            let same = (lo.x - x).powi(2) + (lo.z - z).powi(2) < 9.0;
                            same && u.is_moving()
                        }
                    }
                })
            })
            .collect()
    }

    fn record(&mut self, tick: u32, admitted: &[PlayerCommand]) {
        for c in admitted {
            match order_key(c) {
                Some((tag, x, z, ids)) => {
                    for id in ids {
                        self.last.insert(*id, LastOrder { tag, x, z, tick });
                    }
                }
                None => {
                    // Any other unit order supersedes the remembered one.
                    for id in command_unit_ids(c) {
                        self.last.remove(&id);
                    }
                }
            }
        }
    }
}


/// Unit IDs directly addressed by a command (for APM-drop rollback bookkeeping).
fn command_unit_ids(c: &PlayerCommand) -> Vec<u32> {
    match c {
        PlayerCommand::Move { unit_ids, .. }
        | PlayerCommand::FormationMove { unit_ids, .. }
        | PlayerCommand::AttackMove { unit_ids, .. }
        | PlayerCommand::AttackEntity { unit_ids, .. }
        | PlayerCommand::Stop { unit_ids, .. }
        | PlayerCommand::Fortify { unit_ids, .. }
        | PlayerCommand::Garrison { unit_ids, .. } => unit_ids.clone(),
        PlayerCommand::RepairOrAssist { engineer_ids, .. }
        | PlayerCommand::CollectScrap { engineer_ids, .. }
        | PlayerCommand::EngineerAutoMode { engineer_ids, .. } => engineer_ids.clone(),
        PlayerCommand::HelipadReload { heli_ids, .. } => heli_ids.clone(),
        PlayerCommand::RepairAtBuilding { unit_ids, .. } => unit_ids.clone(),
        PlayerCommand::BuildOrder { engineer_id, .. } => vec![*engineer_id],
        _ => Vec::new(),
    }
}

/// Situational command priority: survival micro (reloads, anti-crush fortify, Engineer escapes,
/// single-unit Tank/Heli kiting) beats macro, which beats group movement and housekeeping.
fn command_priority(obs: &BotObservation<'_>, c: &PlayerCommand) -> CommandPriority {
    let kind_of = |id: u32| obs.my_units.iter().find(|u| u.id == id).map(|u| u.kind);
    match c {
        PlayerCommand::HelipadReload { .. }
        | PlayerCommand::ArtilleryCall { .. }
        | PlayerCommand::SmokeCall { .. }
        | PlayerCommand::RepairAtBuilding { .. } => CommandPriority::CriticalSurvival,
        PlayerCommand::Fortify { enable, .. } => {
            if *enable == Some(false) {
                CommandPriority::ArmyMovement
            } else {
                CommandPriority::CriticalSurvival
            }
        }
        PlayerCommand::BuildOrder { .. } | PlayerCommand::QueueUnit { .. } => {
            CommandPriority::MacroProduction
        }
        PlayerCommand::Move { unit_ids, .. } => {
            if unit_ids.len() == 1 {
                match kind_of(unit_ids[0]) {
                    Some(UnitKind::Engineer) => CommandPriority::CriticalSurvival,
                    Some(UnitKind::Tank) | Some(UnitKind::Helicopter) => {
                        CommandPriority::TacticalMicro
                    }
                    _ => CommandPriority::ArmyMovement,
                }
            } else {
                CommandPriority::ArmyMovement
            }
        }
        PlayerCommand::AttackEntity { .. }
        | PlayerCommand::Stop { .. }
        | PlayerCommand::RepairOrAssist { .. }
        | PlayerCommand::CollectScrap { .. }
        | PlayerCommand::Garrison { .. }
        | PlayerCommand::Ungarrison { .. }
        | PlayerCommand::CancelQueue { .. } => CommandPriority::TacticalMicro,
        PlayerCommand::FormationMove { .. }
        | PlayerCommand::AttackMove { .. }
        => CommandPriority::ArmyMovement,
        PlayerCommand::SetRally { .. }
        | PlayerCommand::EngineerAutoMode { .. }
        | PlayerCommand::MapPing { .. } => CommandPriority::Housekeeping,
        _ => CommandPriority::TacticalMicro,
    }
}
