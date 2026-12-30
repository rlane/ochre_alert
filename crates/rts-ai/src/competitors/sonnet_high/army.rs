//! Gather -> strike -> retreat controller: what the army as a whole does.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{MapPingKind, UnitKind};

use crate::apm::CommandPriority;
use crate::narrator::{WaveCall, WaveReason};
use crate::observe::{BotObservation, ObservedUnit};

use super::assault::rifles;
use super::genes::{Params, JOIN_DISCOUNT, TEAM_PRESS, TEAM_PRESS_OWN};
use super::intel::{strength, Intel};
use super::micro::{nearest, step};
use super::orders::{dist, Orders};
use super::scout::Scouts;

/// Intrusions weaker than this are left to the reserve without stalling the offensive.
const POKE: f32 = 4.0;
/// Tiles from home at which the reserve's Tanks wait, behind the trenches.
const TANK_POST: f32 = 14.0;
/// Ticks to regroup after breaking off a strike.
const REGROUP_TICKS: u32 = 140;
/// 1v1: enemy Tanks seen at once that count as their army, and how long that is remembered.
const WAVE_TANKS: usize = 5;
const WAVE_MEMORY: u32 = 2400;
/// 1v1: how long an unseen enemy Tank still counts as alive.
const LEFT_MEMORY: u32 = 900;
/// 1v1: reserve Tanks that attack regardless once theirs seen lately are a third or less.
const OVERWHELM: usize = 22;
/// The great strike: how late, and how many Tanks it takes, whatever we know of theirs.
const GREAT_STRIKE_TICK: u32 = 18_000;
const GREAT_STRIKE_TANKS: usize = 18;
/// Enemy Tanks we must have watched die before attacking on our own initiative (both modes).
const PRESS_KILLS: usize = 14;
/// Infantry that stay at home when everything else marches.
const HOME_GUARD: usize = 6;
/// The finisher: tanks that start another strike in a long war, and its lead over what is in sight.
const FINISH_TANKS: usize = 12;
const BROKEN_LEAD: f32 = 1.3;
/// Against gunships Bazookas in these numbers march without waiting for armor.
const FLAK_WAVE: usize = 30;
/// A finishing strike presses on until this share of its Tanks is gone and they are strong.
const FINISH_LOSS: f32 = 0.7;
/// `WaveCall` reason for calling a strike off to save the base.
pub const BASE_RECALL: WaveReason = WaveReason::BaseCannotHoldAlone;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Army {
    pub(super) params: Params,
    /// No teammate: hold the midfield and only strike from strength.
    pub(super) solo: bool,
    /// Most enemy Tanks in view at once lately, and when.
    wave: (usize, u32),
    /// The trench line is manned (for `thoughts.rs` only).
    pub entrenched: bool,
    /// Health of the rifles last think, and until when the line stands aside after shelling.
    pub(super) foot_hp: BTreeMap<u32, f32>,
    pub(super) shelled_until: u32,
    pub(super) strike: BTreeSet<u32>,
    pub(super) regroup_until: u32,
    /// Every Tank sent on the current strike, the dead included.
    pub(super) committed: BTreeSet<u32>,
    /// Whether the strike out now is a finishing one.
    pub(super) finishing: bool,
    /// Tanks sent to a Factory for repair.
    pub(super) healing: BTreeSet<u32>,
    pub(super) last_strike_call: u32,
    pub(super) last_ping: u32,
    /// Numbers behind the latest attack or fall-back decision (for `thoughts.rs` only).
    pub wave_call: WaveCall,
    /// Attacking plans: waves broken so far and when smoke was last laid.
    pub(super) lost_waves: usize,
    pub(super) last_smoke: u32,
    /// Attacking plans: rifles of the first wave, and the squad lying in wait at a Derrick.
    pub(super) mob: usize,
    /// Their rifles stop and dig in under Tank fire (`thicket`); a `storm` never stops.
    pub(super) patient: bool,
    pub(super) raiders: BTreeSet<u32>,
}

pub(super) fn centroid(units: &[&ObservedUnit]) -> (f32, f32) {
    let n = units.len().max(1) as f32;
    (
        units.iter().map(|u| u.x).sum::<f32>() / n,
        units.iter().map(|u| u.z).sum::<f32>() / n,
    )
}

/// The densest cluster of a force; stragglers and fresh reinforcements are excluded.
pub(super) fn core<'a>(units: &[&'a ObservedUnit]) -> Vec<&'a ObservedUnit> {
    let around = |c: &ObservedUnit| {
        units
            .iter()
            .filter(|u| dist(u.x, u.z, c.x, c.z) < 26.0)
            .copied()
            .collect::<Vec<_>>()
    };
    units
        .iter()
        .map(|c| around(c))
        .max_by(|a, b| power(a).total_cmp(&power(b)))
        .unwrap_or_default()
}

pub(super) fn power(units: &[&ObservedUnit]) -> f32 {
    units.iter().map(|u| strength(u)).sum()
}

/// The teammate's newest attack call and who made it.
pub(super) fn ally_call(obs: &BotObservation<'_>) -> Option<(u8, f32, f32)> {
    obs.team_pings
        .iter()
        .filter(|p| p.player_id != obs.player_id && p.kind == MapPingKind::Attack)
        .max_by_key(|p| p.tick)
        .map(|p| (p.player_id, p.x, p.z))
}

impl Army {
    pub fn new(params: Params) -> Self {
        Self {
            params,
            solo: false,
            wave: (0, 0),
            entrenched: false,
            foot_hp: BTreeMap::new(),
            shelled_until: 0,
            strike: BTreeSet::new(),
            regroup_until: 0,
            committed: BTreeSet::new(),
            healing: BTreeSet::new(),
            finishing: false,
            last_strike_call: 0,
            last_ping: 0,
            wave_call: WaveCall::default(),
            lost_waves: 0,
            last_smoke: 0,
            mob: 13,
            patient: false,
            raiders: BTreeSet::new(),
        }
    }

    pub fn is_striker(&self, id: u32) -> bool {
        self.strike.contains(&id)
    }

    pub fn is_regrouping(&self, tick: u32) -> bool {
        tick < self.regroup_until
    }

    /// Tanks on their way to, or inside, a Factory for repair.
    pub fn tanks_in_repair(&self) -> usize {
        self.healing.len()
    }

    pub fn run(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        scouts: &Scouts,
        orders: &mut Orders,
    ) {
        self.docking(obs, orders);
        let army: Vec<&ObservedUnit> = obs
            .my_units
            .iter()
            .filter(|u| {
                matches!(u.kind, UnitKind::Infantry | UnitKind::Tank)
                    && !scouts.contains(u.id)
                    && !u.is_docked()
                    && !self.healing.contains(&u.id)
            })
            .collect();
        self.strike.retain(|id| army.iter().any(|u| u.id == *id));

        // The worst intrusion on a building or owned Derrick.
        let intruder = obs
            .enemy_units
            .iter()
            .filter(|e| {
                obs.my_buildings
                    .iter()
                    .chain(&obs.ally_buildings)
                    .any(|b| dist(e.x, e.z, b.x, b.z) < 36.0)
                    || obs
                        .oil_derricks
                        .iter()
                        .any(|d| d.team == obs.team_id && dist(e.x, e.z, d.x, d.z) < 20.0)
            })
            .min_by(|a, b| {
                let (hx, hz) = intel.home();
                dist(a.x, a.z, hx, hz).total_cmp(&dist(b.x, b.z, hx, hz))
            });
        let threat = intruder.map_or(0.0, |i| intel.enemy_strength_near(obs, i.x, i.z, 28.0));

        self.decide(obs, intel, &army, threat);

        let (strikers, reserve): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
            army.iter().partition(|u| self.strike.contains(&u.id));

        // Reserve: the rifles man the trenches, the Tanks wait just behind them and meet
        // whoever gets in. Against a rush they never chase.
        let rally = intel.along_axis(obs, TANK_POST);
        let reserve = self.trenches(obs, intel, orders, reserve);
        let reserve_goal = match intruder {
            Some(i) if !intel.rush => (i.x, i.z),
            _ => rally,
        };
        let reserve = if obs.tick < self.regroup_until && intruder.is_none() {
            let (away, near): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) = reserve
                .into_iter()
                .partition(|u| dist(u.x, u.z, rally.0, rally.1) > 14.0 && !u.is_fortified());
            if !away.is_empty() {
                orders.move_to(obs, CommandPriority::CriticalSurvival, &away, rally.0, rally.1);
            }
            near
        } else {
            reserve
        };
        self.control(obs, intel, orders, &reserve, reserve_goal, false, intruder.is_some());

        if !strikers.is_empty() {
            // March in leashed steps from the main body so Tanks don't outrun Infantry.
            let main = core(&strikers);
            let (cx, cz) = centroid(&main);
            // Allies hit the same target: the higher player id follows the lower one's call.
            let (tx, tz) = match ally_call(obs) {
                Some((caller, x, z)) if caller < obs.player_id => (x, z),
                _ => self.objective(obs, intel, cx, cz),
            };
            let allied = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
            if allied && obs.tick >= self.last_ping + 200 {
                orders.ping_attack(obs, tx, tz);
                self.last_ping = obs.tick;
            }
            let remaining = dist(cx, cz, tx, tz);
            let goal = if remaining > 22.0 {
                let (x, z) = step(cx, cz, tx, tz, 18.0);
                obs.find_nearest_fair_passable(UnitKind::Tank, x, z, 10)
            } else {
                (tx, tz)
            };
            if self.finishing {
                self.screen_smoke(obs, orders, (cx, cz));
            }
            self.march_out(obs, intel, orders, &strikers, goal);
        }
        self.artillery(obs, orders);
    }

    /// The strike on the move: rifles with their Bazookas, the Tanks not running ahead of them.
    fn march_out(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        strikers: &[&ObservedUnit],
        (gx, gz): (f32, f32),
    ) {
        let (tanks, foot): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
            strikers.iter().copied().partition(|u| u.kind == UnitKind::Tank);
        let mut tank_goal = (gx, gz);
        if foot.len() >= 6 && !tanks.is_empty() {
            let (fx, fz) = centroid(&foot);
            let (tx, tz) = centroid(&tanks);
            let ahead = dist(fx, fz, gx, gz) - dist(tx, tz, gx, gz);
            if ahead > 18.0 && nearest(obs, tx, tz, 34.0, |_| true).is_none() {
                let (x, z) = step(fx, fz, gx, gz, 12.0);
                tank_goal = obs.find_nearest_fair_passable(UnitKind::Tank, x, z, 10);
            }
        }
        self.control(obs, intel, orders, &tanks, tank_goal, true, false);
        let mut rest = Vec::new();
        for &u in &foot {
            match nearest(obs, u.x, u.z, 31.0, |e| e.kind == UnitKind::Helicopter) {
                Some((h, _)) => orders.attack(obs, &[u], h.id),
                None => rest.push(u),
            }
        }
        rifles(obs, orders, &rest, (gx, gz), false);
    }

    /// Adds the reserve's Tanks to the strike, with `march` Infantry to spot for them.
    fn enlist(&mut self, reserve: &[&ObservedUnit], mut foot: usize, march: usize) {
        for u in reserve {
            if u.kind != UnitKind::Tank {
                if foot >= march {
                    continue;
                }
                foot += 1;
            }
            self.strike.insert(u.id);
            if u.kind == UnitKind::Tank {
                self.committed.insert(u.id);
            }
        }
    }

    /// Attack rule from what we saw of their armor: it showed up in numbers and what was seen
    /// lately is less than half of ours (both bots' Tanks in team games).
    fn spent_wave(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        reserve: &[&ObservedUnit],
    ) -> bool {
        let tank = UnitKind::Tank;
        let in_view = obs.enemy_units.iter().filter(|e| e.kind == tank).count();
        if in_view >= self.wave.0 || obs.tick.saturating_sub(self.wave.1) > WAVE_MEMORY {
            self.wave = (in_view, obs.tick);
        }
        let left = intel
            .seen
            .values()
            .filter(|s| s.kind == tank && obs.tick.saturating_sub(s.tick) <= LEFT_MEMORY)
            .count();
        let ours = reserve.iter().filter(|u| u.kind == tank).count();
        // Armor that hides is never seen: only believe it is gone after watching it die.
        if intel.tank_kills < PRESS_KILLS {
            return false;
        }
        // Overwhelming armor finishes the game even if their wave never showed up in numbers.
        if self.solo && ours >= OVERWHELM && ours >= left * 3 {
            return true;
        }
        if self.solo {
            return self.wave.0 >= WAVE_TANKS
                && ours >= self.params.press_tanks
                && ours >= left * 2 + 2;
        }
        // Team games: neither bot reaches the solo strike size alone, so count both.
        let both = ours + obs.ally_units.iter().filter(|u| u.kind == tank).count();
        let spent = self.wave.0 >= WAVE_TANKS && both >= left * 2 + 8;
        ours >= TEAM_PRESS_OWN && both >= TEAM_PRESS && (spent || both >= left * 3)
    }

    fn decide(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        army: &[&ObservedUnit],
        threat: f32,
    ) {
        let (strikers, reserve): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
            army.iter().partition(|u| self.strike.contains(&u.id));
        let near_cap = obs.effective_supply_used() * 4 >= usize::from(obs.economy.unit_cap) * 3;

        // Come home if the base cannot hold without the strike force.
        if threat >= 5.0 && threat > power(&reserve) * 1.3 + 2.0 && !strikers.is_empty() {
            let (cx, cz) = centroid(&strikers);
            let (hx, hz) = intel.home();
            let (ex, ez) = intel.enemy_anchor(obs);
            // Unless we are already at their door and stronger.
            if dist(cx, cz, ex, ez) > 45.0 || power(&strikers) < threat || dist(cx, cz, hx, hz) < 60.0
            {
                self.strike.clear();
                self.regroup_until = obs.tick + 100;
                let ours = power(&reserve);
                self.wave_call = WaveCall { reason: BASE_RECALL, ours, against: Some(threat) };
                return;
            }
        }

        let press = self.spent_wave(obs, intel, &reserve);
        let tanks = reserve.iter().filter(|u| u.kind == UnitKind::Tank).count();
        if strikers.is_empty() {
            self.committed.clear();
            let ready = power(&reserve);
            let needed = (intel.enemy_strength() * self.params.strike_power_ratio).clamp(15.0, 30.0);
            // Without enemy armor two Tanks are already decisive.
            let looked = intel
                .base_seen_at
                .is_some_and(|t| obs.tick.saturating_sub(t) < 900);
            // Attack late and in strength: the defender's dug-in screen wins small pushes.
            let min_tanks = if looked && !intel.has_seen_armor() && !intel.factory_seen {
                self.params.strike_min_tanks - 1
            } else {
                self.params.strike_min_tanks
            };
            // A teammate is attacking: two smaller groups together beat one group alone.
            let join = ally_call(obs).is_some()
                && tanks >= min_tanks.saturating_sub(JOIN_DISCOUNT).max(2);
            let foot = reserve.iter().filter(|u| u.kind == UnitKind::Infantry).count();
            let finish = self.finish_reason(obs, intel, tanks, foot, ready);
            if obs.tick >= self.regroup_until
                && !intel.rush
                && threat < POKE
                && (join
                    || press
                    || finish.is_some()
                    // A long war ends with the whole tank park rolling out.
                    || (obs.tick >= GREAT_STRIKE_TICK && tanks >= GREAT_STRIKE_TANKS)
                    // Alone, a count of our own Tanks says nothing about theirs: wait for `press`.
                    || (!self.solo && intel.tank_kills >= PRESS_KILLS
                        && ((tanks >= min_tanks && ready >= needed)
                            || tanks >= self.params.strike_min_tanks + 2
                            || (near_cap && ready >= 8.0))))
            {
                // A late strike goes for the kill: the Bazookas march too, all but a small guard.
                self.finishing = intel.gunships || press || obs.tick >= GREAT_STRIKE_TICK;
                let march = if self.finishing {
                    foot.saturating_sub(HOME_GUARD)
                } else {
                    self.params.strike_infantry
                };
                self.enlist(&reserve, 0, march);
                let reason = match (join, finish) {
                    (true, _) => WaveReason::JoiningAllyPush,
                    _ if press => WaveReason::TheirWaveIsSpent,
                    (_, Some(why)) => why,
                    _ if near_cap => WaveReason::NearSupplyCap,
                    _ => WaveReason::WaveReady,
                };
                self.wave_call = WaveCall { reason, ours: ready, against: Some(needed) };
            }
            return;
        }

        // A finishing strike is fed in packets worth something, not one Tank at a time.
        let packet = if self.finishing { 3.0 } else { 1.0 };
        // Break off a losing fight instead of feeding it.
        let main = core(&strikers);
        let (cx, cz) = centroid(&main);
        // A teammate's units in the same fight count: both halves retreating alone lose it.
        let allied: f32 = obs
            .ally_units
            .iter()
            .filter(|u| dist(u.x, u.z, cx, cz) < 30.0)
            .map(strength)
            .sum();
        let local_own = power(&main) + allied;
        let local_enemy = intel.enemy_strength_near(obs, cx, cz, 30.0);
        let (hx, hz) = intel.home();
        let margin = if self.finishing { 1.3 } else { 1.0 };
        let outgunned = !near_cap
            && local_enemy >= 6.0
            && local_enemy > local_own * self.params.retreat_ratio * margin;
        // Guns out-range sight, so losses show a failed attack before the enemy does.
        let lost = self
            .committed
            .iter()
            .filter(|id| !obs.my_units.iter().any(|u| u.id == **id))
            .count();
        // Losses with nothing much in view are no reason to turn around until half are gone.
        let share = lost as f32 / self.committed.len().max(1) as f32;
        let bled = if self.finishing {
            share > FINISH_LOSS && local_enemy > local_own * 0.5
        } else {
            share > 0.55 || (share > self.params.abort_loss && local_enemy > local_own * 0.35)
        };
        if (outgunned || bled) && dist(cx, cz, hx, hz) > 60.0 {
            self.strike.clear();
            self.regroup_until = obs.tick + REGROUP_TICKS;
            let reason = if bled { WaveReason::LosingTooMany } else { WaveReason::OutgunnedAtFront };
            self.wave_call = WaveCall { reason, ours: local_own, against: Some(local_enemy) };
        } else if power(&strikers) < 5.0 {
            self.strike.clear();
        } else if power(&reserve) >= self.params.reinforce_power * packet && threat < POKE {
            let (foot, march) = if self.finishing {
                (0, reserve.iter().filter(|u| u.kind == UnitKind::Infantry).count().saturating_sub(HOME_GUARD))
            } else {
                let out = strikers.iter().filter(|u| u.kind == UnitKind::Infantry).count();
                (out, self.params.strike_infantry)
            };
            self.enlist(&reserve, foot, march);
        }
    }

    /// Why the great strike should start now: their attack has broken, or our army is far bigger.
    fn finish_reason(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        tanks: usize,
        foot: usize,
        ready: f32,
    ) -> Option<WaveReason> {
        let theirs = intel.enemy_strength();
        if intel.gunships && foot >= FLAK_WAVE + HOME_GUARD && ready >= theirs * BROKEN_LEAD {
            return Some(WaveReason::BazookasToTheirNest);
        }
        // Late in a long war, finish it: go again as soon as a new tank park stands ready.
        (obs.tick >= GREAT_STRIKE_TICK && tanks >= FINISH_TANKS && ready >= theirs * BROKEN_LEAD)
            .then_some(WaveReason::TimeToEndIt)
    }

    /// Where the strike force is heading: visible buildings, remembered bases, then the mirror.
    pub(super) fn objective(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        cx: f32,
        cz: f32,
    ) -> (f32, f32) {
        if let Some(s) = intel
            .sites
            .values()
            .min_by(|a, b| dist(a.x, a.z, cx, cz).total_cmp(&dist(b.x, b.z, cx, cz)))
        {
            return (s.x, s.z);
        }
        if let Some((e, _)) = nearest(obs, cx, cz, f32::MAX, |_| true) {
            return (e.x, e.z);
        }
        let (mx, mz) = intel.enemy_anchor(obs);
        if dist(cx, cz, mx, mz) > 20.0 {
            return obs.find_nearest_fair_passable(UnitKind::Tank, mx, mz, 14);
        }
        // Mirror is empty: sweep the remaining unexplored or stale corners.
        let (w, h) = (obs.map_width as f32, obs.map_height as f32);
        let corners = [(0.2, 0.2), (0.8, 0.8), (0.2, 0.8), (0.8, 0.2), (0.5, 0.5)];
        let (fx, fz) = corners[(obs.tick as usize / 900) % corners.len()];
        obs.find_nearest_fair_passable(UnitKind::Tank, w * fx, h * fz, 14)
    }
}
