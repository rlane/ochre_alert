//! Frontier scouting: up to two Infantry, one per flank of the home -> enemy axis, repeatedly walk
//! to the cheapest still-unexplored map cell. No knowledge of where anything spawns.

use rts_sim::types::{FowState, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::intel::Intel;
use super::orders::{dist, Orders};

/// Sweepers that may die before the sweeping stops for good: a picket ahead kills every
/// replacement, and dozens of them cost more than the Tanks they would have spotted for.
const SWEEPER_LOSSES: u8 = 3;
/// Ticks before a dead sweeper is replaced, times the number lost.
const RESEND_TICKS: u32 = 900;

/// Sweep cell size, a little under twice the Infantry vision radius.
const CELL: f32 = 30.0;

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Goal {
    x: f32,
    z: f32,
    since: u32,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Scouts {
    ids: [Option<u32>; 2],
    goals: [Option<Goal>; 2],
    unreachable: Vec<(f32, f32)>,
    /// Sweepers killed so far, and when each flank may send the next one.
    lost: u8,
    resend_at: [u32; 2],
    observers: [Option<u32>; 2],
    observers_sent: u8,
    /// Hilltops on our half, read from static terrain once.
    hills: Option<Vec<(f32, f32)>>,
}

/// Which side of the home -> enemy axis a point lies on (0 or 1).
fn flank_of(home: (f32, f32), enemy: (f32, f32), x: f32, z: f32) -> usize {
    let side = (enemy.0 - home.0) * (z - home.1) - (enemy.1 - home.1) * (x - home.0);
    usize::from(side < 0.0)
}

/// Distinct hilltops on our half, read from static terrain: vantage points, and where high-value
/// neutral structures tend to sit.
fn find_hills(obs: &BotObservation<'_>, intel: &Intel) -> Vec<(f32, f32)> {
    let home = intel.home();
    let enemy = intel.enemy_anchor(obs);
    let mut spots: Vec<(f32, f32, f32)> = Vec::new();
    for iz in (10..obs.map_height.saturating_sub(10)).step_by(3) {
        for ix in (10..obs.map_width.saturating_sub(10)).step_by(3) {
            let (x, z) = (ix as f32 + 0.5, iz as f32 + 0.5);
            let out = dist(x, z, home.0, home.1);
            if out < 30.0
                || out > dist(x, z, enemy.0, enemy.1) * 1.1
                || !obs.terrain.is_terrain_passable(UnitKind::Infantry, x, z)
            {
                continue;
            }
            spots.push((obs.terrain.sample_height(x, z), x, z));
        }
    }
    let top = spots.iter().map(|s| s.0).fold(0.0_f32, f32::max);
    spots.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut hills: Vec<(f32, f32)> = Vec::new();
    for (h, x, z) in spots {
        if h < top * 0.8 || hills.len() >= 8 {
            break;
        }
        if hills.iter().all(|&(hx, hz)| dist(hx, hz, x, z) > 28.0) {
            hills.push((x, z));
        }
    }
    hills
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
            if slot == 1 && self.observers[1].is_none() && intel.enemy_infantry() < 6 {
                continue;
            }
            // Observers are a one-off opening investment, never replaced.
            let needed = if slot == 0 { 2 } else { 3 };
            if self.observers_sent & (1 << slot) == 0 && infantry.len() >= needed && obs.tick < 2400
            {
                if let Some(u) = infantry.iter().find(|u| !self.contains(u.id)) {
                    self.observers[slot] = Some(u.id);
                    self.observers_sent |= 1 << slot;
                }
            }
            // A second look before our armor is ready to march.
            if slot == 0
                && self.observers[0].is_none()
                && self.observers_sent & 4 == 0
                && (4400..6000).contains(&obs.tick)
                && !intel.factory_seen
                && !intel.has_seen_armor()
                && infantry.len() >= 3
            {
                if let Some(u) = infantry.iter().find(|u| !self.contains(u.id)) {
                    self.observers[0] = Some(u.id);
                    self.observers_sent |= 4;
                }
            }
            // Tech confirmed means nothing left to learn: bring the observers home.
            let idle = !intel.rush && (2600..4400).contains(&obs.tick);
            if obs.tick > 6600 || intel.factory_seen || intel.has_seen_armor() || idle {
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
        if self.hills.is_none() {
            self.hills = Some(find_hills(obs, intel));
        }
        self.observe(obs, intel, orders, &infantry);
        for flank in 0..2 {
            if self.ids[flank].is_some_and(|id| !obs.my_units.iter().any(|u| u.id == id)) {
                self.ids[flank] = None;
                // Whatever it was walking to is covered by their guns.
                if let Some(g) = self.goals[flank].take() {
                    self.unreachable.push((g.x, g.z));
                }
                self.lost = self.lost.saturating_add(1);
                self.resend_at[flank] = obs.tick + RESEND_TICKS * u32::from(self.lost);
            }
            // One sweeper per flank from the start: a Derrick pays only once it has been seen.
            let needed = if flank == 0 {
                1
            } else if intel.enemy_infantry() >= 4 || intel.rush {
                6
            } else {
                2
            };
            if intel.hot {
                self.ids[flank] = None;
                self.goals[flank] = None;
                continue;
            }
            if self.ids[flank].is_none()
                && infantry.len() >= needed
                && obs.tick < 12_000
                && obs.tick >= self.resend_at[flank]
                && self.lost < SWEEPER_LOSSES
            {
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
        let open = |x: f32, z: f32| {
            obs.fow_at(x, z) == FowState::Unexplored
                && !self.unreachable.iter().any(|&(ux, uz)| dist(ux, uz, x, z) < 6.0)
        };
        // Maps are point-symmetric: a Derrick seen over there has a twin on this side.
        let (w, h) = (obs.map_width as f32, obs.map_height as f32);
        let twins = obs.oil_derricks.iter().map(|d| (w - d.x, h - d.z));
        // Derricks often sit in a corner behind a base, where no sweep towards the enemy goes.
        let corners = [(10.0, 10.0), (w - 10.0, 10.0), (10.0, h - 10.0), (w - 10.0, h - 10.0)];
        let corners = corners
            .into_iter()
            .map(|(x, z)| obs.find_nearest_fair_passable(UnitKind::Infantry, x, z, 8));
        // Twins, corners and hilltops first: own flank, then nearest.
        let vantage = twins
            .chain(corners)
            .chain(self.hills.iter().flatten().copied())
            .filter(|&(x, z)| open(x, z) && dist(x, z, hx, hz) <= dist(x, z, ex, ez) * 1.1)
            .min_by(|a, b| {
                let cost = |p: &(f32, f32)| {
                    dist(unit.x, unit.z, p.0, p.1)
                        + if flank_of((hx, hz), (ex, ez), p.0, p.1) != flank {
                            90.0
                        } else {
                            0.0
                        }
                };
                cost(a).total_cmp(&cost(b))
            });
        if let Some((x, z)) = vantage {
            return Some(Goal {
                x,
                z,
                since: obs.tick,
            });
        }
        // Then the frontier, on a grid anchored at home so both spawns sweep alike.
        let len = dist(hx, hz, ex, ez).max(1.0);
        let (ax, az) = ((ex - hx) / len, (ez - hz) / len);
        let reach = (obs.map_width.max(obs.map_height) as f32 * 1.5 / CELL).ceil() as i32;
        let mut best: Option<(f32, f32, f32)> = None;
        for along in -reach..=reach {
            for across in -reach..=reach {
                let (u, v) = (along as f32 * CELL, across as f32 * CELL);
                let (x, z) = (hx + ax * u - az * v, hz + az * u + ax * v);
                if x < 8.0
                    || z < 8.0
                    || x > obs.map_width as f32 - 8.0
                    || z > obs.map_height as f32 - 8.0
                    || obs.fow_at(x, z) != FowState::Unexplored
                {
                    continue;
                }
                let (x, z) = obs.find_nearest_fair_passable(UnitKind::Infantry, x, z, 8);
                if !open(x, z) {
                    continue;
                }
                let wrong_flank = flank_of((hx, hz), (ex, ez), x, z) != flank;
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
