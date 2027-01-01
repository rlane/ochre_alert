//! The trench line of `line`: rifles that are not on a strike dig in ahead of home and stay there.
//! Dug in, shells barely scratch them, so the Tanks behind can fight from safety. Once it
//! creeps, it swings out to one side and comes at their base from the flank.

use rts_sim::types::UnitKind;

use crate::observe::{BotObservation, ObservedUnit};

use super::army::Army;
use super::intel::Intel;
use super::micro::nearest;
use super::orders::{dist, Orders};

/// Tiles from home toward the enemy at which the trenches are dug.
const DEPTH: f32 = 22.0;
/// The creeping line: from this tick the trenches move up by `CREEP_STEP` tiles every
/// `CREEP_EVERY` ticks, until they are `CREEP_STOP` tiles short of the enemy.
const CREEP_FROM: u32 = 4000;
const CREEP_EVERY: u32 = 200;
const CREEP_STEP: f32 = 8.0;
const CREEP_STOP: f32 = 20.0;
/// A dug-in rifle leaves its hole once its place has moved this far ahead.
const LEFT_BEHIND: f32 = 10.0;
/// Tiles the creeping line swings out to one side, so that it comes at their base from there.
const SWING: f32 = 30.0;
/// Places side by side, and the tiles between two of them.
const FILES: u32 = 9;
const FILE_GAP: f32 = 5.0;
/// The tighter files that stop an early rush, and when the line opens out.
const MASSED_GAP: f32 = 3.5;
const SPREAD_FROM: u32 = 7200;
/// Tiles the line falls back when shelled, and for how long.
const DODGE: f32 = 11.0;
const DODGE_TICKS: u32 = 400;
const RANK_GAP: f32 = 6.0;
/// An enemy on our buildings and farther than this from a rifle makes it leave its hole.
const OUT_OF_REACH: f32 = 26.0;

/// Tiles by which the whole line has moved up.
pub(super) fn creep(obs: &BotObservation<'_>, intel: &Intel) -> f32 {
    if obs.tick <= CREEP_FROM {
        return 0.0;
    }
    let (hx, hz) = intel.home();
    let (ex, ez) = intel.enemy_anchor(obs);
    let room = (dist(hx, hz, ex, ez) - DEPTH - CREEP_STOP).max(0.0);
    (((obs.tick - CREEP_FROM) / CREEP_EVERY) as f32 * CREEP_STEP).min(room)
}

impl Army {
    /// Which side the line swings out to: where more Derricks lie, and in a team game the two
    /// teammates take opposite sides. Chosen once, when the line first moves.
    pub(super) fn swing(&mut self, obs: &BotObservation<'_>, intel: &Intel) -> (f32, f32) {
        let creep = creep(obs, intel);
        if creep <= 0.0 {
            return (0.0, 0.0);
        }
        let (hx, hz) = intel.home();
        let (ex, ez) = intel.enemy_anchor(obs);
        let len = dist(hx, hz, ex, ez).max(1.0);
        let (dx, dz) = ((ex - hx) / len, (ez - hz) / len);
        if self.side == 0.0 {
            let lean: f32 = obs
                .oil_derricks
                .iter()
                .map(|d| (-(d.x - hx) * dz + (d.z - hz) * dx).signum())
                .sum();
            let parity = if (obs.player_id / 2) % 2 == 0 { 1.0 } else { -1.0 };
            self.side = if !self.solo || lean.abs() < 1.0 { parity } else { lean.signum() };
        }
        let room = (len - DEPTH - CREEP_STOP).max(1.0);
        let out = SWING * (creep / room * 1.5).min(1.0) * self.side;
        (-dz * out, dx * out)
    }

    /// Puts the reserve's rifles into the trenches and returns everyone else.
    pub(super) fn trenches<'a>(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        reserve: Vec<&'a ObservedUnit>,
    ) -> Vec<&'a ObservedUnit> {
        let (foot, rest): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
            reserve.into_iter().partition(|u| u.kind == UnitKind::Infantry);
        self.entrenched = foot.iter().filter(|u| u.is_fortified()).count() >= 8;
        let (hx, hz) = intel.home();
        let (ex, ez) = intel.enemy_anchor(obs);
        let len = dist(hx, hz, ex, ez).max(1.0);
        let (dx, dz) = ((ex - hx) / len, (ez - hz) / len);
        // Someone shooting our houses from where the trenches cannot answer.
        let raider = obs.enemy_units.iter().find(|e| {
            e.kind != UnitKind::Helicopter
                && obs.my_buildings.iter().any(|b| dist(e.x, e.z, b.x, b.z) < 32.0)
        });
        // Hurt with no one in sight: artillery. The whole line steps aside for a while.
        let hurt = foot.iter().filter(|u| {
            self.foot_hp.get(&u.id).is_some_and(|&was| u.hp < was - 25.0)
                && nearest(obs, u.x, u.z, 48.0, |_| true).is_none()
        });
        let shelled = hurt.count() >= 3;
        self.foot_hp = foot.iter().map(|u| (u.id, u.hp)).collect();
        if shelled && obs.tick >= self.shelled_until {
            self.shelled_until = obs.tick + DODGE_TICKS;
        }
        let aside = if obs.tick < self.shelled_until { DODGE } else { 0.0 };
        // Late on, or under gunships, shells and rockets come: wider files in three ranks.
        let spread = obs.tick >= SPREAD_FROM || intel.gunships;
        let gap = if spread { FILE_GAP } else { MASSED_GAP };
        let (sx, sz) = self.swing(obs, intel);
        let creep = creep(obs, intel);
        let mut dig = Vec::new();
        for file in 0..FILES {
            let side = (file as f32 - (FILES / 2) as f32) * gap;
            let depth = DEPTH + creep - aside;
            let (x, z) = (hx + sx + dx * depth - dz * side, hz + sz + dz * depth + dx * side);
            let x = x.clamp(6.0, obs.map_width as f32 - 6.0);
            let z = z.clamp(6.0, obs.map_height as f32 - 6.0);
            let (x, z) = obs.find_nearest_fair_passable(UnitKind::Infantry, x, z, 8);
            let mut march = Vec::new();
            for &u in foot.iter().filter(|u| u.id % FILES == file && !u.is_garrisoned()) {
                let dug = u.is_fortified() || u.is_fortifying();
                let back = if spread { (u.id / FILES % 3) as f32 * RANK_GAP } else { 0.0 };
                let (x, z) =
                    obs.find_nearest_fair_passable(UnitKind::Infantry, x - dx * back, z - dz * back, 8);
                if let Some(r) = raider {
                    let idle = nearest(obs, u.x, u.z, OUT_OF_REACH, |_| true).is_none();
                    if idle {
                        orders.march(obs, &[u], r.x, r.z);
                        continue;
                    }
                }
                let keeps = aside == 0.0 || dist(u.x, u.z, x, z) <= DODGE * 0.6;
                if dug && keeps && (creep == 0.0 || dist(u.x, u.z, x, z) <= LEFT_BEHIND) {
                    continue;
                }
                if dist(u.x, u.z, x, z) > 5.0 {
                    march.push(u);
                } else {
                    dig.push(u);
                }
            }
            if !march.is_empty() {
                orders.march(obs, &march, x, z);
            }
        }
        if !dig.is_empty() {
            orders.fortify(obs, &dig, true);
        }
        rest
    }
}
