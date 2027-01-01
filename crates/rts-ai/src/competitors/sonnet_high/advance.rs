//! `line`'s attack. As soon as it has clearly more Tanks than it has seen of theirs, everything
//! but the home guard leaves the trenches and goes for their base in one body.

use rts_sim::types::UnitKind;

use crate::narrator::{WaveCall, WaveReason};
use crate::observe::{BotObservation, ObservedUnit};

use super::army::{ally_call, centroid, core, power, Army, BASE_RECALL, HOME_GUARD, POKE};
use super::assault::rifles;
use super::intel::Intel;
use super::micro::step;
use super::orders::{dist, Orders};

/// Rifles that make an escort worth waiting for, and how far the Tanks go ahead of it.
const ESCORT: usize = 4;
const LEAD: f32 = 8.0;
/// Reach of a cannon whose target the spotters report.
const SPOTTED_RANGE: f32 = 60.0;
/// Tanks that set out whatever we know of theirs, and from when a smaller force does too.
const MASS: usize = 14;
/// Reinforcing Tanks join in packets of this size.
const PACKET: usize = 3;
/// Fewest Tanks of our own that attack on a clear lead.
const CLEAR_MIN: usize = 6;
const REGROUP_TICKS: u32 = 300;
/// Enemy strength in view over ours that ends a charge.
const OUTMATCHED: f32 = 1.7;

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
            let theirs = intel.enemy_tanks(obs.tick);
            // Both teammates' armor counts against the enemy's.
            let friends = obs.ally_units.iter().filter(|u| u.kind == tank).count();
            let all = tanks + friends;
            let clear = all >= 2 * theirs && all >= theirs + self.params.tank_lead;
            let leads = tanks >= CLEAR_MIN && clear;
            let mass = tanks >= MASS && all >= theirs;
            if obs.tick < self.regroup_until || intel.rush || threat >= POKE || !(leads || mass) {
                return;
            }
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

        // A charge is not called off for losses alone: only when its Tanks are gone, or what is
        // in view around it is far the stronger.
        let out = strikers.iter().filter(|u| u.kind == tank).count();
        let front = intel.enemy_strength_near(obs, cx, cz, 35.0);
        if out < 2 || front > power(&strikers) * OUTMATCHED {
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
        }
    }

    /// The full attack: Tanks and rifles go for their nearest base in one body. The Tanks stay
    /// level with the rifles, whose eyes they shoot by.
    pub(super) fn charge(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        strikers: &[&ObservedUnit],
    ) {
        let (tanks, foot): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
            strikers.iter().copied().partition(|u| u.kind == UnitKind::Tank);
        let (cx, cz) = centroid(&core(strikers));
        let (tx, tz) = match ally_call(obs) {
            Some((caller, x, z)) if caller < obs.player_id => (x, z),
            _ => self.objective(obs, intel, cx, cz),
        };
        let allied = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
        if allied && obs.tick >= self.last_ping + 200 {
            orders.ping_attack(obs, tx, tz);
            self.last_ping = obs.tick;
        }
        let ahead = |x: f32, z: f32, d: f32| {
            let near = dist(x, z, tx, tz);
            if near <= d + 6.0 {
                return (tx, tz);
            }
            let (x, z) = step(x, z, tx, tz, d);
            obs.find_nearest_fair_passable(UnitKind::Tank, x, z, 10)
        };
        let goal = ahead(cx, cz, 18.0);
        let mut armor_goal = goal;
        if foot.len() >= ESCORT {
            let (fx, fz) = centroid(&core(&foot));
            armor_goal = ahead(fx, fz, LEAD);
        }
        let reach = std::mem::replace(&mut self.params.engage_range, SPOTTED_RANGE);
        self.screen_smoke(obs, orders, (cx, cz));
        self.control(obs, intel, orders, &tanks, armor_goal, true, false);
        self.params.engage_range = reach;
        rifles(obs, orders, &foot, goal, false);
    }
}
