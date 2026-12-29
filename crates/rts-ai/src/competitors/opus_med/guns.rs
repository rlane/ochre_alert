//! Answering cannons that shell us out of the fog. Tanks shoot 48 tiles but see 30, so an army that
//! stands still under fire from unseen guns loses even with equal numbers.

use rts_sim::types::{PlayerCommand, ProjectileKind, UnitKind};

use super::geom::*;
use super::memory::TacticalMemory;
use super::orders::group_move;
use crate::observe::{BotObservation, ObservedNoise, ObservedUnit};

/// A cannon fires at least every 3 seconds, so older reports are out of date.
const FRESH_TICKS: u32 = 80;
/// Tanks see 30 tiles: from this close they spot the whole gun line.
const CLOSE_IN: f32 = 22.0;

/// A waiting duelist charges only with this many times the Tanks that the rival's army is worth.
const CHARGE_EDGE: f32 = 1.2;

/// An enemy cannon that was heard but not seen.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Gun {
    pub at: (f32, f32),
    pub tick: u32,
}

impl TacticalMemory {
    /// Adds the cannons heard this tick; a gun that fires again from the same spot is updated.
    pub fn hear_guns(&mut self, tick: u32, noises: &[ObservedNoise]) {
        for n in noises.iter().filter(|n| n.kind == ProjectileKind::TankShell) {
            let gun = Gun { at: (n.x, n.z), tick: tick.saturating_sub(n.age_ticks) };
            self.guns.retain(|g| !within(g.at, gun.at, 2.0));
            self.guns.push(gun);
        }
    }

    /// Forgets old reports and guns that came into view.
    pub fn track_guns(&mut self, obs: &BotObservation<'_>) {
        self.guns.retain(|g| {
            obs.tick.saturating_sub(g.tick) <= FRESH_TICKS
                && !of_kind(&obs.enemy_units, UnitKind::Tank).any(|e| within(e, g.at, 5.0))
        });
    }
}

/// Closes in on a gun line that hits us from the fog, unless it clearly outnumbers us. Returns the
/// Tanks that take part; they get no other order.
pub fn storm_guns(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    tanks: &[ObservedUnit],
    out: &mut Vec<PlayerCommand>,
) -> Vec<u32> {
    let Some(line) = centroid(mem.guns.iter().map(|g| g.at)) else { return Vec::new() };
    let near = |u: &&ObservedUnit| !u.is_docked() && within(*u, line, 66.0);
    let seen = of_kind(&obs.enemy_units, UnitKind::Tank).filter(|e| within(*e, line, 40.0)).count();
    let party: Vec<&ObservedUnit> = tanks.iter().filter(near).collect();
    let health = |u: &ObservedUnit| u.hp / u.max_hp.max(1.0);
    let ours: f32 = party.iter().map(|t| health(t)).sum::<f32>()
        + of_kind(&obs.ally_units, UnitKind::Tank).filter(near).map(health).sum::<f32>();
    let unseen = mem.guns.len();
    // A team lying in wait is not lured out of its spotted line unless the odds are overwhelming.
    let lured = if has_team(obs) && mem.committed_attackers.is_empty() && mem.lies_in_wait(obs) { 0.5 } else { 1.0 };
    // Two guns give away a whole parked army: count what lookouts saw there lately, too.
    let lately = mem.enemy_seen.values().filter(|s| {
        s.kind == UnitKind::Tank && obs.tick.saturating_sub(s.tick) <= 1200 && within(*s, line, 45.0)
    });
    let guns = (unseen + seen).max(lately.count());
    // In a duel the whole rival army stands there: charging it at even strength loses ours.
    let army = mem.enemy_army_prior(obs) / unit_power(UnitKind::Tank);
    let even = !has_team(obs) && mem.committed_attackers.is_empty() && ours < army * CHARGE_EDGE;
    let outgunned = even || ours * mem.params.storm_odds * lured < guns as f32;
    if unseen < 2 || unseen < seen || outgunned {
        return Vec::new();
    }
    let Some(from) = centroid(party.iter().copied()) else { return Vec::new() };
    let d = dist(from, line);
    if d <= CLOSE_IN + 4.0 || mem.falls_back(obs, from) {
        return Vec::new();
    }
    let ids: Vec<u32> = party.iter().map(|t| t.id).collect();
    let ready: Vec<u32> = ids.iter().copied().filter(|id| mem.since(obs, *id) >= 40).collect();
    let dir = (line.0 - from.0, line.1 - from.1);
    let goal = passable(obs, UnitKind::Tank, along(line, dir, d, -CLOSE_IN), 8);
    if ready.len() * 2 >= ids.len() {
        mem.issue(obs, out, group_move(obs, ids.clone(), goal, dir.1.atan2(dir.0), 4.2));
        mem.charge = Some((obs.tick, ours, guns));
    }
    ids
}
