//! Command queue with priorities. Memory of what a unit was told (and what a building is training)
//! changes only for commands the APM limiter actually admits, so dropped orders are retried.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use rts_sim::types::{BuildingKind, MapPingKind, PlayerCommand, UnitKind};

use crate::apm::{ApmLimiter, CommandPriority};
use crate::observe::{BotObservation, ObservedUnit};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Intent {
    Move(f32, f32),
    Attack(u32),
    Work(u32),
    Fortify(bool),
    Dock(u32),
    /// A slot in a battle line centered on this point.
    Line(f32, f32),
}

enum Effect {
    Units(Vec<u32>, Intent),
    Train(u32, UnitKind),
}

#[derive(Default)]
pub struct Orders {
    ledger: BTreeMap<u32, (Intent, u32)>,
    training: BTreeMap<u32, VecDeque<UnitKind>>,
    queue: Vec<(CommandPriority, PlayerCommand, Effect)>,
}

pub fn dist(ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    ((ax - bx) * (ax - bx) + (az - bz) * (az - bz)).sqrt()
}

impl Orders {
    pub fn sync(&mut self, obs: &BotObservation<'_>) {
        // Finished units leave the front of a queue.
        for b in &obs.my_buildings {
            let q = self.training.entry(b.id).or_default();
            while q.len() > b.queue_len {
                q.pop_front();
            }
        }
        self.training
            .retain(|id, _| obs.my_buildings.iter().any(|b| b.id == *id));
        let alive: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        self.ledger.retain(|id, _| alive.contains(id));
    }

    pub fn training_count(&self, kind: UnitKind) -> usize {
        self.training
            .values()
            .flatten()
            .filter(|&&k| k == kind)
            .count()
    }

    /// Does `unit` need to be (re)told `intent`?
    fn stale(&self, u: &ObservedUnit, intent: Intent, now: u32) -> bool {
        let Some(&(prev, tick)) = self.ledger.get(&u.id) else {
            return true;
        };
        let age = now.saturating_sub(tick);
        match (prev, intent) {
            (Intent::Move(ax, az), Intent::Move(bx, bz)) => {
                if dist(ax, az, bx, bz) > 6.0 {
                    age >= 24
                } else {
                    age >= 50 && !u.is_busy && dist(u.x, u.z, bx, bz) > 5.0
                }
            }
            // Slots lie away from the center, so only a moved line or a straggler is re-told.
            (Intent::Line(ax, az), Intent::Line(bx, bz)) => {
                if dist(ax, az, bx, bz) > 6.0 {
                    age >= 40
                } else {
                    age >= 200 && !u.is_busy && dist(u.x, u.z, bx, bz) > 24.0
                }
            }
            (Intent::Attack(a), Intent::Attack(b)) if a == b => age >= 40 && !u.is_busy,
            (Intent::Attack(_), Intent::Attack(_)) => age >= 20,
            (Intent::Work(a), Intent::Work(b)) if a == b => {
                age >= 40 && !u.is_busy && !u.is_working()
            }
            (Intent::Fortify(a), Intent::Fortify(b)) if a == b => age >= 100,
            (Intent::Dock(a), Intent::Dock(b)) if a == b => age >= 60 && !u.is_busy && !u.is_docked(),
            _ => age >= 8,
        }
    }

    fn stale_ids(&self, units: &[&ObservedUnit], intent: Intent, now: u32) -> Vec<u32> {
        units
            .iter()
            .filter(|u| self.stale(u, intent, now))
            .map(|u| u.id)
            .collect()
    }

    fn push_units(
        &mut self,
        prio: CommandPriority,
        cmd: PlayerCommand,
        ids: Vec<u32>,
        intent: Intent,
    ) {
        self.queue.push((prio, cmd, Effect::Units(ids, intent)));
    }

    pub fn move_to(
        &mut self,
        obs: &BotObservation<'_>,
        prio: CommandPriority,
        units: &[&ObservedUnit],
        x: f32,
        z: f32,
    ) {
        let intent = Intent::Move(x, z);
        let ids = self.stale_ids(units, intent, obs.tick);
        if ids.is_empty() {
            return;
        }
        let cmd = PlayerCommand::Move {
            player_id: obs.player_id,
            unit_ids: ids.clone(),
            x,
            z,
            shift_queue: false,
        };
        self.push_units(prio, cmd, ids, intent);
    }

    /// Group march that halts to fight along the way.
    pub fn march(
        &mut self,
        obs: &BotObservation<'_>,
        units: &[&ObservedUnit],
        x: f32,
        z: f32,
    ) {
        let intent = Intent::Move(x, z);
        let ids = self.stale_ids(units, intent, obs.tick);
        if ids.is_empty() {
            return;
        }
        let cmd = PlayerCommand::AttackMove {
            player_id: obs.player_id,
            unit_ids: ids.clone(),
            x,
            z,
            shift_queue: false,
        };
        self.push_units(CommandPriority::ArmyMovement, cmd, ids, intent);
    }

    /// Draws units up abreast at a point, hulls facing `facing` (radians, 0 is east).
    pub fn line(
        &mut self,
        obs: &BotObservation<'_>,
        units: &[&ObservedUnit],
        (x, z): (f32, f32),
        facing: f32,
    ) {
        let intent = Intent::Line(x, z);
        if self.stale_ids(units, intent, obs.tick).is_empty() {
            return;
        }
        // The whole line is redrawn together, or a few would be squeezed into its center.
        let ids: Vec<u32> = units.iter().map(|u| u.id).collect();
        let cmd = PlayerCommand::FormationMove {
            player_id: obs.player_id,
            unit_ids: ids.clone(),
            center_x: x,
            center_z: z,
            facing_rad: facing,
            spacing: 4.5,
            shift_queue: false,
        };
        self.push_units(CommandPriority::ArmyMovement, cmd, ids, intent);
    }

    pub fn attack(
        &mut self,
        obs: &BotObservation<'_>,
        units: &[&ObservedUnit],
        target_id: u32,
    ) {
        let intent = Intent::Attack(target_id);
        let ids = self.stale_ids(units, intent, obs.tick);
        if ids.is_empty() {
            return;
        }
        let cmd = PlayerCommand::AttackEntity {
            player_id: obs.player_id,
            unit_ids: ids.clone(),
            target_id,
            shift_queue: false,
        };
        self.push_units(CommandPriority::TacticalMicro, cmd, ids, intent);
    }

    pub fn work(
        &mut self,
        obs: &BotObservation<'_>,
        units: &[&ObservedUnit],
        building_id: u32,
    ) {
        let intent = Intent::Work(building_id);
        let ids = self.stale_ids(units, intent, obs.tick);
        if ids.is_empty() {
            return;
        }
        let cmd = PlayerCommand::RepairOrAssist {
            player_id: obs.player_id,
            engineer_ids: ids.clone(),
            building_id,
            shift_queue: false,
        };
        self.push_units(CommandPriority::TacticalMicro, cmd, ids, intent);
    }

    pub fn salvage(
        &mut self,
        obs: &BotObservation<'_>,
        eng: &ObservedUnit,
        scrap_id: u32,
        x: f32,
        z: f32,
    ) {
        let intent = Intent::Work(scrap_id);
        if !self.stale(eng, intent, obs.tick) {
            return;
        }
        let cmd = PlayerCommand::CollectScrap {
            player_id: obs.player_id,
            engineer_ids: vec![eng.id],
            scrap_id,
            x,
            z,
            radius: 14.0,
            shift_queue: false,
        };
        self.push_units(CommandPriority::TacticalMicro, cmd, vec![eng.id], intent);
    }

    pub fn fortify(&mut self, obs: &BotObservation<'_>, units: &[&ObservedUnit], enable: bool) {
        let intent = Intent::Fortify(enable);
        let ids = self.stale_ids(units, intent, obs.tick);
        if ids.is_empty() {
            return;
        }
        let cmd = PlayerCommand::Fortify {
            player_id: obs.player_id,
            unit_ids: ids.clone(),
            enable: Some(enable),
            shift_queue: false,
        };
        self.push_units(CommandPriority::CriticalSurvival, cmd, ids, intent);
    }

    /// Stops or resumes firing. The unit's own flag says whether it took, so nothing is recorded.
    pub fn hold_fire(&mut self, obs: &BotObservation<'_>, units: &[&ObservedUnit], enable: bool) {
        if units.is_empty() {
            return;
        }
        let cmd = PlayerCommand::HoldFire {
            player_id: obs.player_id,
            unit_ids: units.iter().map(|u| u.id).collect(),
            enable: Some(enable),
        };
        self.push_units(CommandPriority::TacticalMicro, cmd, Vec::new(), Intent::Fortify(enable));
    }

    /// Lets idle Engineers field-repair damaged Tanks and buildings on their own.
    pub fn auto_repair(&mut self, obs: &BotObservation<'_>, ids: Vec<u32>) {
        let cmd = PlayerCommand::EngineerAutoMode {
            player_id: obs.player_id,
            engineer_ids: ids,
            auto_repair: true,
            auto_reclaim: false,
            reclaim_center_x: 0.0,
            reclaim_center_z: 0.0,
            reclaim_radius: 24.0,
        };
        self.push_units(CommandPriority::Housekeeping, cmd, Vec::new(), Intent::Work(0));
    }

    /// Send damaged Tanks into a Factory for full repair.
    pub fn dock(&mut self, obs: &BotObservation<'_>, units: &[&ObservedUnit], building_id: u32) {
        let intent = Intent::Dock(building_id);
        let ids = self.stale_ids(units, intent, obs.tick);
        if ids.is_empty() {
            return;
        }
        let cmd = PlayerCommand::RepairAtBuilding {
            player_id: obs.player_id,
            unit_ids: ids.clone(),
            building_id,
            shift_queue: false,
        };
        self.push_units(CommandPriority::CriticalSurvival, cmd, ids, intent);
    }

    /// Off-map artillery strike; the cooldown and cost are checked by the caller.
    pub fn artillery(&mut self, obs: &BotObservation<'_>, x: f32, z: f32) {
        let cmd = PlayerCommand::ArtilleryCall {
            player_id: obs.player_id,
            x,
            z,
        };
        self.push_units(CommandPriority::TacticalMicro, cmd, Vec::new(), Intent::Move(x, z));
    }

    /// Off-map smoke; the cooldown and cost are checked by the caller.
    pub fn smoke(&mut self, obs: &BotObservation<'_>, prio: CommandPriority, x: f32, z: f32) {
        let cmd = PlayerCommand::SmokeCall {
            player_id: obs.player_id,
            x,
            z,
        };
        self.push_units(prio, cmd, Vec::new(), Intent::Move(x, z));
    }

    /// Tell the teammate where this bot is attacking.
    pub fn ping_attack(&mut self, obs: &BotObservation<'_>, x: f32, z: f32) {
        let cmd = PlayerCommand::MapPing {
            player_id: obs.player_id,
            kind: MapPingKind::Attack,
            x,
            z,
        };
        self.push_units(CommandPriority::ArmyMovement, cmd, Vec::new(), Intent::Move(x, z));
    }

    pub fn build(
        &mut self,
        obs: &BotObservation<'_>,
        eng: &ObservedUnit,
        kind: BuildingKind,
        x: f32,
        z: f32,
    ) {
        let cmd = PlayerCommand::BuildOrder {
            player_id: obs.player_id,
            engineer_id: eng.id,
            kind,
            x,
            z,
            shift_queue: false,
        };
        // Work(0) marks "construction requested" for `build_sent_at`.
        self.push_units(
            CommandPriority::MacroProduction,
            cmd,
            vec![eng.id],
            Intent::Work(0),
        );
    }

    /// Tick at which the pending `BuildOrder` of `engineer` was admitted.
    pub fn build_sent_at(&self, engineer: u32) -> Option<u32> {
        match self.ledger.get(&engineer) {
            Some(&(Intent::Work(0), tick)) => Some(tick),
            _ => None,
        }
    }

    /// Drop what a unit was last told, so the same order can be sent again.
    pub fn forget(&mut self, unit: u32) {
        self.ledger.remove(&unit);
    }

    pub fn train(&mut self, obs: &BotObservation<'_>, building_id: u32, kind: UnitKind) {
        let cmd = PlayerCommand::QueueUnit {
            player_id: obs.player_id,
            building_id,
            kind,
        };
        self.queue.push((
            CommandPriority::MacroProduction,
            cmd,
            Effect::Train(building_id, kind),
        ));
    }

    pub fn flush(&mut self, apm: &mut ApmLimiter, tick: u32) -> Vec<PlayerCommand> {
        let mut queue = std::mem::take(&mut self.queue);
        queue.sort_by_key(|(prio, _, _)| *prio);
        let mut admitted = Vec::new();
        for (_, cmd, effect) in queue {
            if apm.available_budget(tick) == 0 || !apm.try_consume(tick) {
                break;
            }
            match effect {
                Effect::Units(ids, intent) => {
                    for id in ids {
                        self.ledger.insert(id, (intent, tick));
                    }
                }
                Effect::Train(building, kind) => {
                    self.training.entry(building).or_default().push_back(kind);
                }
            }
            admitted.push(cmd);
        }
        admitted
    }
}
