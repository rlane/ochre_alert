//! Frontier scouting: up to two Infantry, one per flank of the home -> enemy axis, repeatedly walk
//! to the cheapest still-unexplored map cell. No knowledge of where anything spawns.

use rts_sim::types::{FowState, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::intel::Intel;
use super::orders::{dist, Orders};

/// Sweep cell size, a little under twice the Infantry vision radius.
const CELL: f32 = 30.0;

#[derive(Clone, Copy)]
struct Goal {
    x: f32,
    z: f32,
    since: u32,
}

#[derive(Default)]
pub struct Scouts {
    ids: [Option<u32>; 2],
    goals: [Option<Goal>; 2],
    unreachable: Vec<(f32, f32)>,
    observers: [Option<u32>; 2],
    observers_sent: u8,
}

impl Scouts {
    pub fn contains(&self, id: u32) -> bool {
        self.ids.contains(&Some(id)) || self.observers.contains(&Some(id))
    }

    /// Up to two Infantry that watch the enemy base from just outside rifle range: early warning
    /// of a massing rush, and a standing threat that makes the enemy look homeward.
    fn observe(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        infantry: &[&ObservedUnit],
    ) {
        let (hx, hz) = intel.home();
        let (ex, ez) = intel.enemy_anchor(obs);
        let reach = (dist(hx, hz, ex, ez) - 24.0).max(20.0);
        let (px, pz) = intel.along_axis(obs, reach);
        for slot in 0..2 {
            if self.observers[slot].is_some_and(|id| !obs.my_units.iter().any(|u| u.id == id)) {
                self.observers[slot] = None;
            }
            if slot == 1 && self.observers[1].is_none() && intel.enemy_infantry() < 3 {
                continue;
            }
            // Observers are a one-off opening investment, never replaced.
            let needed = if slot == 0 { 1 } else { 3 };
            if self.observers_sent & (1 << slot) == 0 && infantry.len() >= needed && obs.tick < 2400
            {
                if let Some(u) = infantry.iter().find(|u| !self.contains(u.id)) {
                    self.observers[slot] = Some(u.id);
                    self.observers_sent |= 1 << slot;
                }
            }
            if obs.tick > 4200 {
                self.observers[slot] = None;
            }
            let Some(u) = self.observers[slot]
                .and_then(|id| obs.my_units.iter().find(|u| u.id == id))
            else {
                continue;
            };
            let close = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind != UnitKind::Engineer)
                .map(|e| (e, dist(e.x, e.z, u.x, u.z)))
                .filter(|&(_, d)| d < 18.0)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match close {
                Some((e, d)) => {
                    let k = 10.0 / d.max(1.0);
                    let (x, z) = obs.find_nearest_fair_passable(
                        UnitKind::Infantry,
                        u.x + (u.x - e.x) * k,
                        u.z + (u.z - e.z) * k,
                        6,
                    );
                    orders.move_to(obs, CommandPriority::CriticalSurvival, &[u], x, z);
                }
                None => orders.move_to(obs, CommandPriority::ArmyMovement, &[u], px, pz),
            }
        }
    }

    pub fn run(&mut self, obs: &BotObservation<'_>, intel: &Intel, orders: &mut Orders) {
        let infantry: Vec<&ObservedUnit> = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Infantry && !u.is_fortified() && !u.is_fortifying())
            .collect();
        self.observe(obs, intel, orders, &infantry);
        for flank in 0..2 {
            if self.ids[flank].is_some_and(|id| !obs.my_units.iter().any(|u| u.id == id)) {
                self.ids[flank] = None;
                self.goals[flank] = None;
            }
            // Infantry #2 sweeps our half for Derricks; a second sweeper follows a screen.
            let needed = if flank == 0 { 2 } else { 6 };
            if intel.rush {
                self.ids[flank] = None;
                self.goals[flank] = None;
                continue;
            }
            if self.ids[flank].is_none() && infantry.len() >= needed && obs.tick < 12_000 {
                self.ids[flank] = infantry
                    .iter()
                    .find(|u| !self.contains(u.id))
                    .map(|u| u.id);
            }
            let Some(unit) = self.ids[flank]
                .and_then(|id| obs.my_units.iter().find(|u| u.id == id))
            else {
                continue;
            };

            if intel.danger(obs, unit.x, unit.z, 19.0) {
                let (rx, rz) = intel.along_axis(obs, 0.0);
                orders.move_to(obs, CommandPriority::CriticalSurvival, &[unit], rx, rz);
                self.goals[flank] = None;
                continue;
            }

            if let Some(g) = self.goals[flank] {
                let explored = obs.fow_at(g.x, g.z) != FowState::Unexplored;
                if explored {
                    self.goals[flank] = None;
                } else if obs.tick.saturating_sub(g.since) > 700 {
                    self.unreachable.push((g.x, g.z));
                    self.goals[flank] = None;
                }
            }
            if self.goals[flank].is_none() {
                self.goals[flank] = self.pick(obs, intel, unit, flank);
            }
            match self.goals[flank] {
                Some(g) => orders.move_to(obs, CommandPriority::ArmyMovement, &[unit], g.x, g.z),
                // Nothing left to explore: hand the unit back to the army.
                None => self.ids[flank] = None,
            }
        }
    }

    fn pick(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        unit: &ObservedUnit,
        flank: usize,
    ) -> Option<Goal> {
        let (hx, hz) = intel.home();
        let (ex, ez) = intel.enemy_anchor(obs);
        let cols = (obs.map_width as f32 / CELL).ceil() as usize;
        let rows = (obs.map_height as f32 / CELL).ceil() as usize;
        let mut best: Option<(f32, f32, f32)> = None;
        for row in 0..rows {
            for col in 0..cols {
                let x = ((col as f32 + 0.5) * CELL).min(obs.map_width as f32 - 8.0);
                let z = ((row as f32 + 0.5) * CELL).min(obs.map_height as f32 - 8.0);
                if obs.fow_at(x, z) != FowState::Unexplored {
                    continue;
                }
                let (x, z) = obs.find_nearest_fair_passable(UnitKind::Infantry, x, z, 8);
                if obs.fow_at(x, z) != FowState::Unexplored
                    || self.unreachable.iter().any(|&(ux, uz)| dist(ux, uz, x, z) < 6.0)
                {
                    continue;
                }
                let side = (ex - hx) * (z - hz) - (ez - hz) * (x - hx);
                let wrong_flank = (side >= 0.0) != (flank == 0);
                // Our own side of the map first, then nearest, then own flank.
                let into_enemy = (dist(x, z, hx, hz) - dist(x, z, ex, ez)).max(0.0);
                let cost = dist(unit.x, unit.z, x, z) - 4.0 * obs.terrain.sample_height(x, z)
                    + into_enemy * 2.0
                    + if wrong_flank { 90.0 } else { 0.0 };
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, x, z));
                }
            }
        }
        best.map(|(_, x, z)| Goal {
            x,
            z,
            since: obs.tick,
        })
    }
}
