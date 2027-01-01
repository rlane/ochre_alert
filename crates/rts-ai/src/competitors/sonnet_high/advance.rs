//! `line`'s attack. As soon as it leads in Tanks it moves its line forward in bounds: rifles walk
//! to the next post and dig in as spotters, the Tanks follow well behind and fire on what the
//! spotters see. A strong enemy in front stops the line or pushes it back a bound.

use rts_sim::types::UnitKind;

use crate::apm::CommandPriority;
use crate::narrator::{WaveCall, WaveReason};
use crate::observe::{BotObservation, ObservedUnit};

use super::army::{ally_call, centroid, core, power, Army, BASE_RECALL, HOME_GUARD, POKE};
use super::intel::{strength, Intel};
use super::micro::{nearest, step};
use super::orders::{dist, Orders};

/// Tiles of one bound, and how far behind the post the Tanks stand.
const BOUND: f32 = 16.0;
const TANK_GAP: f32 = 15.0;
/// Reach of a cannon whose target the spotters report.
const SPOTTED_RANGE: f32 = 60.0;
/// Spotters abreast, the tiles between them and between the two ranks.
const FILES: u32 = 7;
const FILE_GAP: f32 = 5.5;
const RANK_GAP: f32 = 6.0;
/// Ticks dug in before the next bound, and the longest a bound waits for stragglers.
const SETTLE: u32 = 60;
const BOUND_LIMIT: u32 = 400;
/// Rifles needed to set out.
const SPOTTERS: usize = 8;
/// Tanks that set out whatever we know of theirs, and from when a smaller force does too.
const MASS: usize = 14;
const LATE: u32 = 16_000;
/// Reinforcing Tanks join in packets of this size.
const PACKET: usize = 3;
const REGROUP_TICKS: u32 = 300;

impl Army {
    /// Decides whether the advance sets out, grows, or is called off.
    pub(super) fn decide(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        army: &[&ObservedUnit],
        threat: f32,
    ) {
        let (strikers, reserve): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
            army.iter().partition(|u| self.strike.contains(&u.id));
        let tank = UnitKind::Tank;
        let tanks = reserve.iter().filter(|u| u.kind == tank).count();
        let foot = reserve.iter().filter(|u| u.kind == UnitKind::Infantry).count();
        if strikers.is_empty() {
            self.committed.clear();
            let theirs = intel.seen.values().filter(|s| s.kind == tank).count();
            // Both teammates' armor counts against the enemy's.
            let friends = obs.ally_units.iter().filter(|u| u.kind == tank).count();
            let leads = tanks >= self.params.strike_min_tanks
                && tanks + friends >= theirs + self.params.tank_lead;
            let late = obs.tick >= LATE && tanks + 3 >= self.params.strike_min_tanks;
            if obs.tick < self.regroup_until
                || intel.rush
                || threat >= POKE
                || foot < SPOTTERS
                || !(leads || late || tanks >= MASS)
            {
                return;
            }
            self.post = intel.along_axis(obs, 26.0);
            self.post_set = obs.tick;
            self.stood_since = 0;
            let reason = if leads { WaveReason::TheirWaveIsSpent } else { WaveReason::WaveReady };
            self.wave_call =
                WaveCall { reason, ours: power(&reserve), against: Some(intel.enemy_strength()) };
            self.enlist(&reserve, tanks, foot);
            return;
        }

        // Come home if the base cannot hold without the advance.
        let (cx, cz) = centroid(&core(&strikers));
        let (hx, hz) = intel.home();
        if threat >= 5.0 && threat > power(&reserve) * 1.3 + 2.0 && dist(cx, cz, hx, hz) > 45.0 {
            let (ex, ez) = intel.enemy_anchor(obs);
            if dist(cx, cz, ex, ez) > 45.0 || power(&strikers) < threat {
                self.strike.clear();
                self.regroup_until = obs.tick + 100;
                self.wave_call =
                    WaveCall { reason: BASE_RECALL, ours: power(&reserve), against: Some(threat) };
                return;
            }
        }

        let lost = self
            .committed
            .iter()
            .filter(|id| !obs.my_units.iter().any(|u| u.id == **id))
            .count();
        let out = strikers.iter().filter(|u| u.kind == tank).count();
        if out < 3 || lost > out * 2 {
            self.strike.clear();
            self.regroup_until = obs.tick + REGROUP_TICKS;
            self.wave_call = WaveCall {
                reason: WaveReason::LosingTooMany,
                ours: power(&strikers),
                against: Some(intel.enemy_strength_near(obs, cx, cz, 40.0)),
            };
            return;
        }
        let tanks = if tanks >= PACKET { tanks } else { 0 };
        self.enlist(&reserve, tanks, foot);
    }

    /// Sends `tanks` of the reserve's Tanks and all its rifles but the home guard forward.
    fn enlist(&mut self, reserve: &[&ObservedUnit], tanks: usize, foot: usize) {
        let mut march = foot.saturating_sub(HOME_GUARD);
        let mut armor = tanks;
        for u in reserve {
            let quota = if u.kind == UnitKind::Tank { &mut armor } else { &mut march };
            if *quota == 0 {
                continue;
            }
            *quota -= 1;
            self.strike.insert(u.id);
            if u.kind == UnitKind::Tank {
                self.committed.insert(u.id);
            }
        }
    }

    /// Moves the post forward or back, then the spotters and Tanks toward their places.
    pub(super) fn bound_forward(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        strikers: &[&ObservedUnit],
    ) {
        let (tanks, foot): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
            strikers.iter().copied().partition(|u| u.kind == UnitKind::Tank);
        let (px, pz) = self.post;
        // Allies hit the same target: the higher player id follows the lower one's call.
        let (tx, tz) = match ally_call(obs) {
            Some((caller, x, z)) if caller < obs.player_id => (x, z),
            _ => self.objective(obs, intel, px, pz),
        };
        let allied = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
        if allied && obs.tick >= self.last_ping + 200 {
            orders.ping_attack(obs, tx, tz);
            self.last_ping = obs.tick;
        }
        let len = dist(px, pz, tx, tz).max(0.1);
        let (dx, dz) = ((tx - px) / len, (tz - pz) / len);
        let place = |side: f32, back: f32| {
            (
                (px - dx * back - dz * side).clamp(5.0, obs.map_width as f32 - 5.0),
                (pz - dz * back + dx * side).clamp(5.0, obs.map_height as f32 - 5.0),
            )
        };

        let mut dig = Vec::new();
        let mut pack = Vec::new();
        let mut set = 0;
        for &u in &foot {
            if u.is_garrisoned() {
                continue;
            }
            let side = ((u.id % FILES) as f32 - (FILES / 2) as f32) * FILE_GAP;
            let (x, z) = place(side, (u.id / FILES % 2) as f32 * RANK_GAP);
            let (x, z) = obs.find_nearest_fair_passable(UnitKind::Infantry, x, z, 8);
            let off = dist(u.x, u.z, x, z);
            let dug = u.is_fortified() || u.is_fortifying();
            if dug {
                if off > 9.0 {
                    pack.push(u);
                } else {
                    set += 1;
                }
            } else if let Some((h, _)) =
                nearest(obs, u.x, u.z, 27.0, |e| e.kind == UnitKind::Helicopter)
            {
                orders.attack(obs, &[u], h.id);
            } else if off > 4.0 {
                orders.march(obs, &[u], x, z);
            } else {
                dig.push(u);
            }
        }
        orders.fortify(obs, &dig, true);
        orders.fortify(obs, &pack, false);

        // Tanks wait in three groups well behind the spotters, and shoot what they report.
        let reach = std::mem::replace(&mut self.params.engage_range, SPOTTED_RANGE);
        for group in 0..3 {
            let members: Vec<&ObservedUnit> =
                tanks.iter().copied().filter(|u| u.id % 3 == group).collect();
            if members.is_empty() {
                continue;
            }
            let (x, z) = place((group as f32 - 1.0) * 9.0, TANK_GAP);
            let goal = obs.find_nearest_fair_passable(UnitKind::Tank, x, z, 10);
            self.control(obs, intel, orders, &members, goal, true, false);
        }
        self.params.engage_range = reach;

        self.move_post(obs, intel, orders, strikers, set * 5 >= foot.len() * 3, (tx, tz));
    }

    fn move_post(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        strikers: &[&ObservedUnit],
        stood: bool,
        (tx, tz): (f32, f32),
    ) {
        let (px, pz) = self.post;
        if stood && self.stood_since == 0 {
            self.stood_since = obs.tick;
        }
        let friends = obs
            .ally_units
            .iter()
            .filter(|u| dist(u.x, u.z, px, pz) < 40.0)
            .map(strength)
            .sum::<f32>();
        let ours = power(strikers) + friends;
        let theirs = intel.enemy_strength_near(obs, px, pz, 45.0);
        let (hx, hz) = intel.home();
        let age = obs.tick.saturating_sub(self.post_set);
        if theirs > ours * self.params.retreat_ratio && age > SETTLE && dist(px, pz, hx, hz) > 40.0 {
            self.post = step(px, pz, hx, hz, BOUND);
            let back: Vec<&ObservedUnit> =
                strikers.iter().copied().filter(|u| u.kind == UnitKind::Tank).collect();
            let (x, z) = step(self.post.0, self.post.1, hx, hz, TANK_GAP);
            orders.move_to(obs, CommandPriority::CriticalSurvival, &back, x, z);
        } else {
            let settled = self.stood_since > 0 && obs.tick >= self.stood_since + SETTLE;
            let near = dist(px, pz, tx, tz);
            if !(near > 14.0 && theirs < ours * 0.8 && (settled || age > BOUND_LIMIT)) {
                return;
            }
            let (x, z) = step(px, pz, tx, tz, BOUND.min(near - 12.0));
            self.post = obs.find_nearest_fair_passable(UnitKind::Infantry, x, z, 12);
        }
        self.post_set = obs.tick;
        self.stood_since = 0;
    }
}
