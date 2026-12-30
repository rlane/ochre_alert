//! The attack of the `storm` plan: march on their buildings, feed the column with everything new,
//! blind the defenders with smoke, and come again after a lost wave.

use std::collections::BTreeMap;

use rts_sim::types::{BuildingKind, FowState, TerrainCell, UnitKind};

use crate::apm::CommandPriority;
use crate::narrator::{WaveCall, WaveReason};
use crate::observe::{BotObservation, ObservedUnit};

use super::army::{ally_call, centroid, core, power, Army};
use super::intel::{strength, Intel};
use super::micro::{nearest, step};
use super::orders::{dist, Orders};
use super::scout::Scouts;

/// Ticks to regroup after a wave is broken.
const REGROUP: u32 = 200;
/// Enemy strength over ours at the front that ends a wave.
const OUTMATCHED: f32 = 1.7;
/// Reserve strength that leaves in one packet to join the column.
const PACKET: f32 = 7.0;

/// Infantry that go with a later wave.
const ESCORT_FOOT: usize = 8;
/// Rifles of the squad that lies in wait at one of their Derricks.
const SQUAD: usize = 5;

/// Enemy units on our buildings: the most urgent one and their strength.
pub(super) fn intruder<'a>(
    obs: &'a BotObservation<'_>,
    intel: &Intel,
) -> Option<(&'a ObservedUnit, f32)> {
    let (hx, hz) = intel.home();
    obs.enemy_units
        .iter()
        .filter(|e| {
            obs.my_buildings
                .iter()
                .chain(&obs.ally_buildings)
                .any(|b| dist(e.x, e.z, b.x, b.z) < 36.0)
        })
        .min_by(|a, b| dist(a.x, a.z, hx, hz).total_cmp(&dist(b.x, b.z, hx, hz)))
        .map(|e| (e, intel.enemy_strength_near(obs, e.x, e.z, 28.0)))
}

/// The marching rifles: Bazookas on Tanks and buildings from afar, rifles on whoever is close.
pub(super) fn rifles(
    obs: &BotObservation<'_>,
    orders: &mut Orders,
    foot: &[&ObservedUnit],
    (gx, gz): (f32, f32),
    patient: bool,
) {
    let mut dig = Vec::new();
    let mut attacks: BTreeMap<u32, Vec<&ObservedUnit>> = BTreeMap::new();
    let mut march = Vec::new();
    for &u in foot {
        if u.is_garrisoned() {
            continue;
        }
        // Dug in, shells barely scratch them and their Bazookas need no time to aim.
        let armor = nearest(obs, u.x, u.z, 31.0, |e| e.kind == UnitKind::Tank).is_some();
        if patient && armor && !u.is_fortified() && !u.is_fortifying() {
            dig.push(u);
            continue;
        }
        // Dug-in defenders are not worth walking up to: Bazookas burn their base from outside
        // rifle range.
        let open = |e: &ObservedUnit| e.kind == UnitKind::Infantry && !e.is_fortified();
        let foe = nearest(obs, u.x, u.z, 18.0, open)
            .or_else(|| nearest(obs, u.x, u.z, 24.0, |e| e.kind == UnitKind::Engineer))
            .or_else(|| nearest(obs, u.x, u.z, 30.0, |e| e.kind == UnitKind::Tank))
            .map(|f| f.0.id);
        let building = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production() && dist(b.x, b.z, u.x, u.z) < 31.0)
            // Finish what is weakest; a foundation falls first.
            .min_by(|a, b| a.hp.total_cmp(&b.hp))
            .map(|b| b.id);
        let dug_in = || nearest(obs, u.x, u.z, 17.0, |e| e.kind == UnitKind::Infantry).map(|f| f.0.id);
        match foe.or(building).or_else(dug_in) {
            Some(id) => attacks.entry(id).or_default().push(u),
            None => march.push(u),
        }
    }
    orders.fortify(obs, &dig, true);
    for (target, units) in attacks {
        orders.attack(obs, &units, target);
    }
    march.retain(|u| dist(u.x, u.z, gx, gz) > 7.0);
    if !march.is_empty() {
        orders.march(obs, &march, gx, gz);
    }
}

impl Army {
    /// Runs the ground army of the storm.
    pub(super) fn assault(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        army: &[&ObservedUnit],
    ) {
        self.strike.retain(|id| army.iter().any(|u| u.id == *id));
        let intruder = intruder(obs, intel);
        self.judge(obs, intel, army, intruder.map_or(0.0, |i| i.1));

        let (strikers, reserve): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
            army.iter().partition(|u| self.strike.contains(&u.id));
        let gather = intel.along_axis(obs, self.staging(obs, intel));
        let goal = intruder.map_or(gather, |(i, _)| (i.x, i.z));
        self.control(obs, intel, orders, &reserve, goal, false, intruder.is_some());

        if !strikers.is_empty() {
            self.advance(obs, intel, orders, &strikers);
        }
        self.artillery(obs, orders);
    }

    /// How far from home a wave forms up.
    fn staging(&self, obs: &BotObservation<'_>, intel: &Intel) -> f32 {
        let (hx, hz) = intel.home();
        let (ex, ez) = intel.enemy_anchor(obs);
        if obs.tick < self.regroup_until {
            8.0
        } else {
            (dist(hx, hz, ex, ez) * 0.22).min(45.0)
        }
    }

    /// Launches, feeds or ends the wave.
    fn judge(&mut self, obs: &BotObservation<'_>, intel: &Intel, army: &[&ObservedUnit], threat: f32) {
        let (strikers, reserve): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
            army.iter().partition(|u| self.strike.contains(&u.id));
        let tanks = reserve.iter().filter(|u| u.kind == UnitKind::Tank).count();
        let foot = reserve.len() - tanks;
        if strikers.is_empty() {
            self.committed.clear();
            // Two teammates make one wave: each brings a little less.
            let team = usize::from(!obs.ally_units.is_empty());
            let armored = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory);
            let full = if self.lost_waves == 0 || !armored {
                foot >= (self.mob + team + 8 * self.lost_waves).min(48)
            } else {
                tanks >= (1 + 2 * self.lost_waves).min(8) - team && foot >= ESCORT_FOOT
            };
            let join = ally_call(obs).is_some() && foot >= ESCORT_FOOT - 2;
            let capped = obs.effective_supply_used() * 5 >= usize::from(obs.economy.unit_cap) * 4;
            let safe = threat < 4.0 || power(&reserve) > threat * 2.0;
            if obs.tick >= self.regroup_until && safe && (join || full || capped) {
                let ready = power(&reserve);
                for u in &reserve {
                    self.strike.insert(u.id);
                    self.committed.insert(u.id);
                }
                let reason = if join { WaveReason::JoiningAllyPush } else { WaveReason::WaveReady };
                self.wave_call = WaveCall { reason, ours: ready, against: None };
            }
            return;
        }

        let main = core(&strikers);
        let (cx, cz) = centroid(&main);
        let allied: f32 = obs
            .ally_units
            .iter()
            .filter(|u| dist(u.x, u.z, cx, cz) < 30.0)
            .map(strength)
            .sum();
        let own = power(&main) + allied;
        let enemy = intel.enemy_strength_near(obs, cx, cz, 30.0);
        let (hx, hz) = intel.home();
        let far = dist(cx, cz, hx, hz) > 60.0;
        // Rifles on foot cannot get away: only a column with Tanks is worth calling back.
        let armor = main.iter().any(|u| u.kind == UnitKind::Tank);
        if (armor && far && enemy >= 8.0 && enemy > own * OUTMATCHED) || power(&strikers) < 3.0 {
            self.strike.clear();
            self.lost_waves += 1;
            self.regroup_until = obs.tick + REGROUP;
            self.wave_call =
                WaveCall { reason: WaveReason::OutgunnedAtFront, ours: own, against: Some(enemy) };
        } else if power(&reserve) >= PACKET && threat < 4.0 {
            for u in &reserve {
                self.strike.insert(u.id);
                self.committed.insert(u.id);
            }
        }
    }

    /// Moves the column on their nearest base, rifles and Tanks together.
    fn advance(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        strikers: &[&ObservedUnit],
    ) {
        let main = core(strikers);
        let (cx, cz) = centroid(&main);
        let (tx, tz) = match ally_call(obs) {
            Some((caller, x, z)) if caller < obs.player_id => (x, z),
            _ => self.objective(obs, intel, cx, cz),
        };
        let allied = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
        if allied && obs.tick >= self.last_ping + 200 {
            orders.ping_attack(obs, tx, tz);
            self.last_ping = obs.tick;
        }
        let goal = if dist(cx, cz, tx, tz) > 24.0 {
            let (x, z) = step(cx, cz, tx, tz, 18.0);
            obs.find_nearest_fair_passable(UnitKind::Tank, x, z, 10)
        } else {
            (tx, tz)
        };
        let (tanks, foot): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
            strikers.iter().copied().partition(|u| u.kind == UnitKind::Tank);
        if !tanks.is_empty() {
            self.screen_smoke(obs, orders, (cx, cz));
            self.control(obs, intel, orders, &tanks, goal, true, false);
        }
        rifles(obs, orders, &foot, goal, self.patient);
    }

    /// Lays smoke on a cluster of defenders that the column is about to reach.
    pub(super) fn screen_smoke(&mut self, obs: &BotObservation<'_>, orders: &mut Orders, (cx, cz): (f32, f32)) {
        if obs.economy.smoke_cooldown_sec > 0.0
            || obs.economy.credits < 250.0
            || obs.tick < self.last_smoke + 500
        {
            return;
        }
        let weight = |e: &ObservedUnit| match e.kind {
            UnitKind::Tank => 1.5,
            UnitKind::Infantry if e.is_fortified() || !e.is_moving() => 1.0,
            _ => 0.0,
        };
        let best = obs
            .enemy_units
            .iter()
            .filter(|c| {
                let d = dist(c.x, c.z, cx, cz);
                d > 18.0 && d < 46.0 && obs.fow_at(c.x, c.z) == FowState::Visible
            })
            .map(|c| {
                let score: f32 = obs
                    .enemy_units
                    .iter()
                    .filter(|e| dist(e.x, e.z, c.x, c.z) < 8.0)
                    .map(weight)
                    .sum();
                (c.x, c.z, score)
            })
            .max_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((x, z, _)) = best.filter(|b| b.2 >= 3.0) {
            orders.smoke(obs, CommandPriority::TacticalMicro, x, z);
            self.last_smoke = obs.tick;
        }
    }
}

impl Army {
    /// The army of `thicket`: a squad in the trees by their Derrick, the rest massing into a flood.
    pub(super) fn run_thicket(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        scouts: &Scouts,
        orders: &mut Orders,
    ) {
        (self.mob, self.patient) = (40, true);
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
        let rest = self.ambush(obs, intel, orders, &army);
        self.assault(obs, intel, orders, &rest);
    }

    /// Keeps a squad hidden by the enemy Derrick nearest to us, and returns everyone else.
    fn ambush<'a>(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        army: &[&'a ObservedUnit],
    ) -> Vec<&'a ObservedUnit> {
        self.raiders.retain(|id| army.iter().any(|u| u.id == *id));
        let (hx, hz) = intel.home();
        let (ex, ez) = intel.enemy_anchor(obs);
        let target = obs
            .oil_derricks
            .iter()
            .filter(|d| d.team != obs.team_id && dist(d.x, d.z, ex, ez) <= dist(d.x, d.z, hx, hz) * 1.2)
            .min_by(|a, b| dist(a.x, a.z, hx, hz).total_cmp(&dist(b.x, b.z, hx, hz)));
        // A new squad forms only when the old one is gone, so that rifles do not trickle out.
        if self.raiders.is_empty() && target.is_some() && obs.tick < 6000 {
            let spare: Vec<u32> = army
                .iter()
                .filter(|u| u.kind == UnitKind::Infantry && !self.strike.contains(&u.id))
                .map(|u| u.id)
                .collect();
            if spare.len() >= SQUAD + 3 {
                self.raiders.extend(spare.into_iter().take(SQUAD));
            }
        }
        let (squad, rest): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
            army.iter().copied().partition(|u| self.raiders.contains(&u.id));
        if let Some(d) = target {
            // Just to our side of the Derrick, in cover if there is any.
            let (x, z) = step(d.x, d.z, hx, hz, 10.0);
            let (x, z) = cover_near(obs, x, z);
            let (x, z) = obs.find_nearest_fair_passable(UnitKind::Infantry, x, z, 8);
            rifles(obs, orders, &squad, (x, z), true);
        } else {
            self.raiders.clear();
        }
        rest
    }
}

/// Nearest forest or crop tile within a few tiles, else the point itself.
fn cover_near(obs: &BotObservation<'_>, x: f32, z: f32) -> (f32, f32) {
    let covered = |x: f32, z: f32| {
        matches!(
            obs.terrain.cell_at_world(x, z),
            TerrainCell::Forest | TerrainCell::Crops
        )
    };
    for r in 0..8_i32 {
        for dz in -r..=r {
            for dx in -r..=r {
                let (tx, tz) = (x + dx as f32, z + dz as f32);
                if (dx.abs() == r || dz.abs() == r) && tx > 3.0 && tz > 3.0 && covered(tx, tz) {
                    return (tx, tz);
                }
            }
        }
    }
    (x, z)
}
