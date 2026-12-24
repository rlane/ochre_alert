//! Gather -> strike -> retreat controller, plus per-unit Tank and Infantry micro.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{TerrainCell, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};
use rts_sim::types::{BuildingKind, FowState, MapPingKind};

use super::genes::Params;
use super::intel::{strength, Intel};
use super::orders::{dist, Orders};
use super::scout::Scouts;

/// Intrusions weaker than this are left to the reserve without stalling the offensive.
const POKE: f32 = 4.0;
/// Tanks below this HP fraction dock in a Factory.
const DOCK_HP: f32 = 0.45;
/// Ticks to regroup after breaking off a strike.
const REGROUP_TICKS: u32 = 140;

pub struct Army {
    params: Params,
    strike: BTreeSet<u32>,
    regroup_until: u32,
    /// Tanks sent to a Factory for repair.
    healing: BTreeSet<u32>,
    last_strike_call: u32,
    last_ping: u32,
}

fn centroid(units: &[&ObservedUnit]) -> (f32, f32) {
    let n = units.len().max(1) as f32;
    (
        units.iter().map(|u| u.x).sum::<f32>() / n,
        units.iter().map(|u| u.z).sum::<f32>() / n,
    )
}

/// The densest cluster of a force; stragglers and fresh reinforcements are excluded.
fn core<'a>(units: &[&'a ObservedUnit]) -> Vec<&'a ObservedUnit> {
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

fn power(units: &[&ObservedUnit]) -> f32 {
    units.iter().map(|u| strength(u)).sum()
}

/// The teammate's newest attack call and who made it.
fn ally_call(obs: &BotObservation<'_>) -> Option<(u8, f32, f32)> {
    obs.team_pings
        .iter()
        .filter(|p| p.player_id != obs.player_id && p.kind == MapPingKind::Attack)
        .max_by_key(|p| p.tick)
        .map(|p| (p.player_id, p.x, p.z))
}

fn nearest<'a>(
    obs: &'a BotObservation<'_>,
    x: f32,
    z: f32,
    r: f32,
    keep: impl Fn(&ObservedUnit) -> bool,
) -> Option<(&'a ObservedUnit, f32)> {
    obs.enemy_units
        .iter()
        .filter(|e| keep(e))
        .map(|e| (e, dist(e.x, e.z, x, z)))
        .filter(|&(_, d)| d <= r)
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Point `d` tiles from `(fx, fz)` in the direction of `(tx, tz)`.
fn step(fx: f32, fz: f32, tx: f32, tz: f32, d: f32) -> (f32, f32) {
    let len = dist(fx, fz, tx, tz).max(0.1);
    (fx + (tx - fx) / len * d, fz + (tz - fz) / len * d)
}

fn forest_near(obs: &BotObservation<'_>, x: f32, z: f32) -> Option<(f32, f32)> {
    for r in 0..9_i32 {
        for dz in -r..=r {
            for dx in -r..=r {
                let (tx, tz) = (x + dx as f32, z + dz as f32);
                if (dx.abs() == r || dz.abs() == r)
                    && tx > 3.0
                    && tz > 3.0
                    && obs.terrain.cell_at_world(tx, tz) == TerrainCell::Forest
                {
                    return Some((tx, tz));
                }
            }
        }
    }
    None
}

impl Army {
    pub fn new(params: Params) -> Self {
        Self {
            params,
            strike: BTreeSet::new(),
            regroup_until: 0,
            healing: BTreeSet::new(),
            last_strike_call: 0,
            last_ping: 0,
        }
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

        // Reserve: meet intruders, otherwise hold ahead of home. Against a rush, stand by the
        // Barracks and never chase.
        let rally = intel.along_axis(obs, if intel.rush { 7.0 } else { 24.0 });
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
            self.control(obs, intel, orders, &strikers, goal, true, false);
        }
        self.artillery(obs, orders);
    }

    /// Hurt Tanks dock in an idle Factory (70 HP/s) and rejoin the strike once healed.
    fn docking(&mut self, obs: &BotObservation<'_>, orders: &mut Orders) {
        let factories: Vec<_> = obs
            .my_buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::Factory && b.is_complete())
            .collect();
        let tanks: Vec<&ObservedUnit> = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank)
            .collect();
        let striking = !self.strike.is_empty();
        let mut rejoin = Vec::new();
        self.healing.retain(|id| {
            let Some(t) = tanks.iter().find(|t| t.id == *id) else {
                return false;
            };
            let healed = !t.is_docked() && t.hp >= t.max_hp * 0.97;
            if healed && striking {
                rejoin.push(*id);
            }
            !healed && !factories.is_empty()
        });
        self.strike.extend(rejoin);
        if factories.is_empty() {
            return;
        }
        // Worst hurt first; one patient per Factory.
        let mut hurt: Vec<&&ObservedUnit> = tanks
            .iter()
            .filter(|t| !t.is_docked() && t.hp < t.max_hp * DOCK_HP && !self.healing.contains(&t.id))
            .collect();
        hurt.sort_by(|a, b| a.hp.total_cmp(&b.hp));
        for t in hurt {
            if self.healing.len() >= factories.len() {
                break;
            }
            let Some(f) = factories
                .iter()
                .filter(|f| !f.is_repairing_unit())
                .min_by(|a, b| dist(a.x, a.z, t.x, t.z).total_cmp(&dist(b.x, b.z, t.x, t.z)))
            else {
                break;
            };
            if dist(f.x, f.z, t.x, t.z) < 170.0 {
                self.healing.insert(t.id);
            }
        }
        for t in &tanks {
            if self.healing.contains(&t.id) && !t.is_docked() {
                if let Some(f) = factories
                    .iter()
                    .min_by(|a, b| dist(a.x, a.z, t.x, t.z).total_cmp(&dist(b.x, b.z, t.x, t.z)))
                {
                    orders.dock(obs, &[*t], f.id);
                }
            }
        }
    }

    /// Spend idle cash on an off-map strike against a dug-in cluster we can see.
    fn artillery(&mut self, obs: &BotObservation<'_>, orders: &mut Orders) {
        if obs.economy.artillery_cooldown_sec > 0.0
            || obs.economy.credits < 1800.0
            || obs.tick < self.last_strike_call + 400
            || !obs
                .my_buildings
                .iter()
                .any(|b| b.kind == BuildingKind::Factory && b.is_complete())
        {
            return;
        }
        let mut best: Option<(f32, f32, f32)> = None;
        for c in &obs.enemy_units {
            if c.kind == UnitKind::Engineer || obs.fow_at(c.x, c.z) != FowState::Visible {
                continue;
            }
            let score: f32 = obs
                .enemy_units
                .iter()
                .filter(|e| dist(e.x, e.z, c.x, c.z) < 5.0)
                .map(|e| match e.kind {
                    UnitKind::Infantry if e.is_fortified() || !e.is_moving() => 1.0,
                    UnitKind::Tank if !e.is_moving() => 2.5,
                    _ => 0.0,
                })
                .sum();
            let safe = obs
                .my_units
                .iter()
                .all(|u| dist(u.x, u.z, c.x, c.z) > 16.0);
            if safe && score >= 5.0 && best.is_none_or(|b| score > b.2) {
                best = Some((c.x, c.z, score));
            }
        }
        if let Some((x, z, _)) = best {
            orders.artillery(obs, x, z);
            self.last_strike_call = obs.tick;
        }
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
                return;
            }
        }

        if strikers.is_empty() {
            let tanks = reserve.iter().filter(|u| u.kind == UnitKind::Tank).count();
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
                && tanks >= min_tanks.saturating_sub(self.params.join_discount).max(2);
            if obs.tick >= self.regroup_until
                && !intel.rush
                && threat < POKE
                && (join || (tanks >= min_tanks && ready >= needed) || tanks >= self.params.strike_min_tanks + 2 || (near_cap && ready >= 8.0))
            {
                self.strike = reserve.iter().map(|u| u.id).collect();
            }
            return;
        }

        // Break off a losing fight instead of feeding it.
        let main = core(&strikers);
        let (cx, cz) = centroid(&main);
        let helpers: f32 = obs
            .ally_units
            .iter()
            .filter(|u| u.kind != UnitKind::Engineer && dist(u.x, u.z, cx, cz) <= 30.0)
            .map(strength)
            .sum();
        let local_own = power(&main) + helpers * self.params.ally_weight;
        let local_enemy = intel.enemy_strength_near(obs, cx, cz, 30.0);
        let (hx, hz) = intel.home();
        if !near_cap
            && local_enemy >= 6.0
            && local_enemy > local_own * self.params.retreat_ratio
            && dist(cx, cz, hx, hz) > 60.0
        {
            self.strike.clear();
            self.regroup_until = obs.tick + REGROUP_TICKS;
        } else if power(&strikers) < 5.0 {
            self.strike.clear();
        } else if power(&reserve) >= self.params.reinforce_power && threat < POKE {
            self.strike.extend(reserve.iter().map(|u| u.id));
        }
    }

    /// Where the strike force is heading: visible buildings, remembered bases, then the mirror.
    fn objective(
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

    #[allow(clippy::too_many_arguments)]
    fn control(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        group: &[&ObservedUnit],
        goal: (f32, f32),
        striking: bool,
        defending: bool,
    ) {
        let mut attacks: BTreeMap<u32, Vec<&ObservedUnit>> = BTreeMap::new();
        let mut tank_march = Vec::new();
        let mut inf_march = Vec::new();
        let mut dig_in = Vec::new();
        let mut pack_up = Vec::new();

        for &u in group {
            if u.kind == UnitKind::Tank {
                self.tank(obs, intel, orders, u, group, &mut attacks, &mut tank_march);
                continue;
            }
            if u.is_garrisoned() {
                continue;
            }
            let foe = nearest(obs, u.x, u.z, 26.0, |e| e.kind != UnitKind::Engineer);
            let tank_close = nearest(obs, u.x, u.z, 27.0, |e| e.kind == UnitKind::Tank).is_some();
            let heli_in_range =
                nearest(obs, u.x, u.z, 27.0, |e| e.kind == UnitKind::Helicopter).is_some();
            let (hx, hz) = intel.home();
            let holding = intel.rush && !striking && dist(u.x, u.z, hx, hz) < 24.0;
            if u.is_fortified() || u.is_fortifying() {
                if !holding
                    && !tank_close
                    && !heli_in_range
                    && (foe.is_none() || (striking && foe.is_some_and(|f| f.1 > 18.0)))
                {
                    pack_up.push(u);
                }
                continue;
            }
            if tank_close
                || heli_in_range
                || (!striking && defending && foe.is_some_and(|f| f.1 < 16.0))
                || (holding
                    && (foe.is_some_and(|f| f.1 < 24.0)
                        || (obs.tick > 2000 && dist(u.x, u.z, goal.0, goal.1) < 9.0)))
            {
                dig_in.push(u);
            } else if let Some((heli, _)) =
                nearest(obs, u.x, u.z, 26.0, |e| e.kind == UnitKind::Helicopter)
            {
                attacks.entry(heli.id).or_default().push(u);
            } else if let Some((eng, _)) =
                nearest(obs, u.x, u.z, 19.0, |e| e.kind == UnitKind::Engineer)
            {
                attacks.entry(eng.id).or_default().push(u);
            } else if let Some((f, _)) = foe.filter(|f| f.1 < 21.0) {
                attacks.entry(f.id).or_default().push(u);
            } else if let Some(b) = obs
                .enemy_buildings
                .iter()
                .find(|b| b.kind.is_production() && dist(b.x, b.z, u.x, u.z) < 22.0)
            {
                attacks.entry(b.id).or_default().push(u);
            } else {
                inf_march.push(u);
            }
        }

        if !dig_in.is_empty() {
            orders.fortify(obs, &dig_in, true);
        }
        if !pack_up.is_empty() {
            orders.fortify(obs, &pack_up, false);
        }
        for (target, units) in attacks {
            orders.attack(obs, &units, target);
        }

        // Screen ahead of the armor; a waiting screen prefers forest cover.
        let (hx, hz) = intel.home();
        let (ex, ez) = intel.enemy_anchor(obs);
        let len = dist(hx, hz, ex, ez).max(1.0);
        let (dx, dz) = ((ex - hx) / len, (ez - hz) / len);
        let settle = |orders: &mut Orders, units: Vec<&ObservedUnit>, x: f32, z: f32, gap: f32| {
            // Idle units already around the goal stay put.
            let away: Vec<&ObservedUnit> = units
                .into_iter()
                .filter(|u| dist(u.x, u.z, x, z) > gap)
                .collect();
            if !away.is_empty() {
                orders.march(obs, &away, x, z);
            }
        };
        let mut screen = (goal.0 + dx * 4.0, goal.1 + dz * 4.0);
        if !striking && !defending {
            screen = forest_near(obs, screen.0, screen.1).unwrap_or(screen);
        }
        let screen =
            obs.find_nearest_fair_passable(UnitKind::Infantry, screen.0, screen.1, 8);
        settle(orders, inf_march, screen.0, screen.1, 7.0);
        settle(orders, tank_march, goal.0, goal.1, 8.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn tank<'a>(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        u: &'a ObservedUnit,
        group: &[&ObservedUnit],
        attacks: &mut BTreeMap<u32, Vec<&'a ObservedUnit>>,
        march: &mut Vec<&'a ObservedUnit>,
    ) {
        let hp = u.hp / u.max_hp.max(1.0);
        let armor = nearest(obs, u.x, u.z, 27.0, |e| e.kind == UnitKind::Tank);

        // Badly hurt: fall back behind a healthier Tank so it soaks the fire.
        let covered = group.iter().any(|o| {
            o.id != u.id
                && o.kind == UnitKind::Tank
                && o.hp > o.max_hp * 0.55
                && dist(o.x, o.z, u.x, u.z) < 16.0
        });
        if hp < 0.35 && covered {
            if let Some((a, _)) = armor {
                let (x, z) = step(u.x, u.z, a.x, a.z, -9.0);
                let (x, z) = obs.find_nearest_fair_passable(UnitKind::Tank, x, z, 6);
                orders.move_to(obs, CommandPriority::CriticalSurvival, &[u], x, z);
                return;
            }
        }

        let siege_in_reach = obs
            .enemy_buildings
            .iter()
            .any(|b| b.kind.is_production() && dist(b.x, b.z, u.x, u.z) < 46.0);
        // Shared focus: repairing Engineers, then the weakest Tank, then Infantry.
        let target = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind != UnitKind::Helicopter && dist(e.x, e.z, u.x, u.z) < self.params.engage_range)
            // Shells barely scratch dug-in Infantry: with a base in reach, shoot that instead.
            .filter(|e| {
                !(e.kind == UnitKind::Infantry && e.is_fortified() && siege_in_reach)
            })
            .min_by(|a, b| {
                let rank = |e: &ObservedUnit| match e.kind {
                    UnitKind::Engineer if e.is_working() => 0.0,
                    UnitKind::Tank => 100.0 + e.hp,
                    UnitKind::Engineer => 900.0,
                    UnitKind::Infantry if e.is_fortified() => 3000.0 + e.hp,
                    _ => 1000.0 + e.hp,
                };
                rank(a).total_cmp(&rank(b))
            });
        if let Some(t) = target {
            attacks.entry(t.id).or_default().push(u);
            return;
        }
        // Siege: production first, from whatever distance the cannon reaches.
        let building = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production() && dist(b.x, b.z, u.x, u.z) < 46.0)
            .min_by(|a, b| a.hp.total_cmp(&b.hp));
        match building {
            Some(b) if !intel.danger(obs, u.x, u.z, 14.0) => {
                attacks.entry(b.id).or_default().push(u)
            }
            _ => march.push(u),
        }
    }
}
