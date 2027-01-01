//! Gather -> strike -> retreat controller: what the army as a whole does.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{MapPingKind, UnitKind};

use crate::apm::CommandPriority;
use crate::narrator::{WaveCall, WaveReason};
use crate::observe::{BotObservation, ObservedUnit};

use super::genes::Params;
use super::intel::{strength, Intel};
use super::micro::nearest;
use super::orders::{dist, Orders};
use super::scout::Scouts;
use super::trench::creep;

/// Intrusions weaker than this are left to the reserve without stalling the offensive.
pub(super) const POKE: f32 = 4.0;
/// Tiles from home at which the reserve's Tanks wait, behind the trenches.
const TANK_POST: f32 = 14.0;
/// Infantry that stay at home when everything else marches.
pub(super) const HOME_GUARD: usize = 6;
/// Reach of a cannon whose target the spotters report.
pub(super) const SPOTTED_RANGE: f32 = 60.0;
/// `WaveCall` reason for calling a strike off to save the base.
pub const BASE_RECALL: WaveReason = WaveReason::BaseCannotHoldAlone;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Army {
    pub(super) params: Params,
    /// No teammate: hold the midfield and only strike from strength.
    pub(super) solo: bool,
    /// The trench line is manned (for `thoughts.rs` only).
    pub entrenched: bool,
    /// Health of the rifles last think, and until when the line stands aside after shelling.
    pub(super) foot_hp: BTreeMap<u32, f32>,
    pub(super) shelled_until: u32,
    pub(super) strike: BTreeSet<u32>,
    pub(super) regroup_until: u32,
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
    /// `line`: the flank it swings out to (+1 or -1; 0 until the line moves).
    pub(super) side: f32,
    /// Team games: rifles left at Derricks, unit id to Derrick id.
    pub(super) guards: BTreeMap<u32, u32>,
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
            entrenched: false,
            foot_hp: BTreeMap::new(),
            shelled_until: 0,
            strike: BTreeSet::new(),
            regroup_until: 0,
            healing: BTreeSet::new(),
            last_strike_call: 0,
            last_ping: 0,
            wave_call: WaveCall::default(),
            lost_waves: 0,
            last_smoke: 0,
            mob: 13,
            patient: false,
            raiders: BTreeSet::new(),
            side: 0.0,
            guards: BTreeMap::new(),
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
        let creep = creep(obs, intel);
        let (sx, sz) = self.swing(obs, intel);
        let (rx, rz) = intel.along_axis(obs, TANK_POST + creep);
        let rally = obs.find_nearest_fair_passable(UnitKind::Tank, rx + sx, rz + sz, 12);
        let reserve = self.guard_derricks(obs, intel, orders, reserve);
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
        // Once the line is on the move its rifles spot for the cannons' full reach.
        let reach = self.params.engage_range;
        if creep > 0.0 {
            self.params.engage_range = SPOTTED_RANGE;
        }
        self.control(obs, intel, orders, &reserve, reserve_goal, false, intruder.is_some());
        self.params.engage_range = reach;

        if !strikers.is_empty() {
            self.charge(obs, intel, orders, &strikers);
        }
        self.artillery(obs, orders);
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
