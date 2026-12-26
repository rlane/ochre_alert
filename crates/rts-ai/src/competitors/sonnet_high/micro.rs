//! Per-unit Tank and Infantry micro for one group heading to a goal.

use std::collections::BTreeMap;

use rts_sim::types::{TerrainCell, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::army::Army;
use super::genes::SIDESTEP;
use super::intel::Intel;
use super::orders::{dist, Orders};

/// A waiting Infantry this close to the screen's post digs in there.
const POSTED: f32 = 9.0;
/// A dug-in Infantry this far from the post packs up and follows it.
const STRANDED: f32 = 16.0;

pub(super) fn nearest<'a>(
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
pub(super) fn step(fx: f32, fz: f32, tx: f32, tz: f32, d: f32) -> (f32, f32) {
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

/// Moves a Tank out from behind its neighbors, to the flank of the group it is already on.
fn sidestep(
    obs: &BotObservation<'_>,
    orders: &mut Orders,
    u: &ObservedUnit,
    group: &[&ObservedUnit],
    (tx, tz): (f32, f32),
    reach: f32,
) {
    let n = group.len().max(1) as f32;
    let cx = group.iter().map(|o| o.x).sum::<f32>() / n;
    let cz = group.iter().map(|o| o.z).sum::<f32>() / n;
    let len = dist(u.x, u.z, tx, tz).max(0.1);
    let (px, pz) = (-(tz - u.z) / len, (tx - u.x) / len);
    let side = if (u.x - cx) * px + (u.z - cz) * pz >= 0.0 { reach } else { -reach };
    let (x, z) = obs.find_nearest_fair_passable(UnitKind::Tank, u.x + px * side, u.z + pz * side, 6);
    orders.move_to(obs, CommandPriority::TacticalMicro, &[u], x, z);
}

/// The nearest enemy cannon we hear but cannot see, when our idle Tanks outnumber the guns.
/// Cannons out-range Tank sight, so standing still under them only loses.
fn heard_guns(intel: &Intel, tanks: &[&ObservedUnit]) -> Option<(f32, f32)> {
    let healthy = tanks.iter().filter(|u| u.hp > u.max_hp * 0.5).count();
    if healthy < 4 {
        return None;
    }
    let n = tanks.len() as f32;
    let cx = tanks.iter().map(|u| u.x).sum::<f32>() / n;
    let cz = tanks.iter().map(|u| u.z).sum::<f32>() / n;
    let guns: Vec<(f32, f32)> = intel
        .guns
        .iter()
        .copied()
        .filter(|&(x, z)| dist(x, z, cx, cz) < 75.0)
        .collect();
    if guns.len() > healthy {
        return None;
    }
    guns.into_iter()
        .min_by(|a, b| dist(a.0, a.1, cx, cz).total_cmp(&dist(b.0, b.1, cx, cz)))
}

impl Army {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn control(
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

        // Screen ahead of the armor; a waiting screen prefers forest cover.
        let (hx, hz) = intel.home();
        let (ex, ez) = intel.enemy_anchor(obs);
        let len = dist(hx, hz, ex, ez).max(1.0);
        let (dx, dz) = ((ex - hx) / len, (ez - hz) / len);
        let mut screen = (goal.0 + dx * 4.0, goal.1 + dz * 4.0);
        if !striking && !defending {
            screen = forest_near(obs, screen.0, screen.1).unwrap_or(screen);
        }
        let screen =
            obs.find_nearest_fair_passable(UnitKind::Infantry, screen.0, screen.1, 8);
        // A waiting screen digs in at its post: shells barely scratch dug-in Infantry.
        let waiting = !striking && !defending && !intel.rush;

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
            let off_post = dist(u.x, u.z, screen.0, screen.1);
            let posted = waiting && off_post <= POSTED;
            if u.is_fortified() || u.is_fortifying() {
                // The line moved on without this one.
                let stranded = waiting && off_post > STRANDED;
                if !holding
                    && !tank_close
                    && !heli_in_range
                    && (stranded
                        || (!posted && foe.is_none())
                        || (striking && foe.is_some_and(|f| f.1 > 18.0)))
                {
                    pack_up.push(u);
                }
                continue;
            }
            if tank_close
                || heli_in_range
                || (posted && !u.is_moving())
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
        settle(orders, inf_march, screen.0, screen.1, 7.0);
        let guns = if self.solo { heard_guns(intel, &tank_march) } else { None };
        match guns {
            Some((x, z)) => settle(orders, tank_march, x, z, 8.0),
            // Waiting armor shows its thick front to the enemy.
            None if !striking && !defending && !tank_march.is_empty() => {
                orders.line(obs, &tank_march, goal, dz.atan2(dx));
            }
            None => settle(orders, tank_march, goal.0, goal.1, 8.0),
        }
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
            if u.is_lof_blocked() {
                sidestep(obs, orders, u, group, (t.x, t.z), SIDESTEP);
                return;
            }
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
