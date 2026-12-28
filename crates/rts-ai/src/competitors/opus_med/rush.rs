//! The defence that `gunline` and `airstrike` share against an early crowd of Infantry: notice it, keep
//! enough soldiers, hold a dug-in line within rifle reach of where its trenches must be, shell those
//! trenches, and know when the wave is broken. `siege` has no use for it.

use rts_sim::types::{BuildingKind, FowState, PlayerCommand, UnitKind};

use super::geom::*;
use super::memory::TacticalMemory;
use super::plans::Playbook;
use crate::observe::BotObservation;

/// Soldiers per player before the first big building is paid for.
const WATCH: usize = 8;
/// Most soldiers per player that a rush makes us train ahead of everything else. Dug in, they stop
/// more than their own number, and the Factory must not wait for long.
const GUARD_MAX: usize = 16;
/// A rush is only news this early; later on it is an ordinary wave.
const EARLY: u32 = 8400;
/// Until this tick a crowd counts as a rush wherever it is seen.
const MASSING: u32 = 2800;
/// Without attackers in our half for this long, the alarm ends.
const QUIET: u32 = 1200;
/// The line stands this far in front of the threatened building. Trenches are dug up to 28 tiles from
/// it, and rifles reach 16.
const LINE: f32 = 14.0;
const BARRAGE: f32 = 850.0;
/// Dug-in soldiers in one cluster that are worth a barrage.
const NEST: usize = 5;

#[derive(Debug, Clone, Default)]
pub struct Rush {
    /// When the crowd was first noticed.
    pub since: Option<u32>,
    /// Last tick with attackers in our half.
    last: u32,
    /// Most of their soldiers known at one time.
    pub peak: usize,
    /// Their wave died at our door: strike back before the next one.
    pub broken: bool,
}

impl Rush {
    /// Whether the base is on guard right now.
    pub fn active(&self, tick: u32) -> bool {
        self.since.is_some() && !self.broken && tick.saturating_sub(self.last) < QUIET
    }
}

impl TacticalMemory {
    /// Raises the alarm, counts the attackers, and calls the wave broken.
    pub fn watch_rush(&mut self, obs: &BotObservation<'_>) {
        if self.playbook == Playbook::Siege || self.rush.broken || (self.rush.since.is_none() && obs.tick > EARLY) {
            return;
        }
        let home = self.home(obs);
        let half = dist(home, mirrored_home(obs, home)) * 0.62;
        let sides = 1 + has_team(obs) as usize;
        let foot = self.enemy_count_est(obs.tick, UnitKind::Infantry);
        let tanks = self.enemy_count_est(obs.tick, UnitKind::Tank);
        let seen = self.enemy_seen.values().filter(|s| s.kind == UnitKind::Infantry);
        let near = seen.filter(|s| obs.tick.saturating_sub(s.tick) < 400 && within(*s, home, half)).count();
        // Two or three may be scouts.
        // Many soldiers at their own base are a plan only this early; later they are its guards.
        let crowd = near >= 4 * sides || (foot >= 6 * sides && obs.tick < MASSING);
        if self.rush.since.is_none() {
            if crowd && foot > tanks * 3 {
                self.rush.since = Some(obs.tick);
                self.rush.last = obs.tick;
            } else {
                return;
            }
        }
        if near >= 2 {
            self.rush.last = obs.tick;
        }
        self.rush.peak = self.rush.peak.max(foot);
        let killed = self.enemy_killed_value;
        let lost = self.my_lost_value + self.ally_lost_value;
        self.rush.broken = near <= 2 * sides && killed >= 8.0 * sides as f32 && killed > lost * 1.15;
    }

    /// Soldiers this player wants before it saves for buildings or Tanks.
    pub fn guards_wanted(&self, obs: &BotObservation<'_>) -> usize {
        if self.playbook == Playbook::Siege {
            return 0;
        }
        if !self.rush.active(obs.tick) {
            return if has_complete(obs, BuildingKind::Factory) { 0 } else { WATCH };
        }
        let sides = 1 + has_team(obs) as usize;
        let tanks = of_kind(&obs.my_units, UnitKind::Tank).count();
        (self.rush.peak / sides + 3).clamp(12, GUARD_MAX).saturating_sub(tanks * 2).max(10)
    }
}

/// Where the guards dig in: in front of the building that the attackers are closest to.
pub fn guard_post(obs: &BotObservation<'_>, mem: &TacticalMemory) -> (f32, f32) {
    let home = mem.home(obs);
    let seen = mem.enemy_seen.values().filter(|s| s.kind == UnitKind::Infantry);
    let near = seen.filter(|s| obs.tick.saturating_sub(s.tick) < 400 && within(*s, home, 75.0));
    let from = centroid(near).unwrap_or(mirrored_home(obs, home));
    let at = nearest(production(&obs.my_buildings), from).map_or(home, |b| b.pos());
    let d = dist(from, at).max(1.0);
    passable(obs, UnitKind::Infantry, clamp_map(obs, along(at, (from.0 - at.0, from.1 - at.1), d, LINE), 5.0), 8)
}

/// Shells soldiers who have dug in at our door: Tank shells hardly scratch them. Returns the credits
/// spent.
pub fn shell_trenches(obs: &BotObservation<'_>, mem: &TacticalMemory, out: &mut Vec<PlayerCommand>) -> f32 {
    if !mem.rush.active(obs.tick) || obs.economy.credits < BARRAGE || obs.economy.artillery_cooldown_sec > 0.0 {
        return 0.0;
    }
    let dug: Vec<(f32, f32)> =
        of_kind(&obs.enemy_units, UnitKind::Infantry).filter(|e| e.is_fortified()).map(|e| e.pos()).collect();
    let crowd = |at: (f32, f32)| dug.iter().filter(|p| within(**p, at, 9.0)).count();
    let clear = |at: (f32, f32)| {
        obs.fow_at(at.0, at.1) == FowState::Visible
            && !friends(obs).any(|u| within(u, at, 12.0))
            && !production(&obs.my_buildings).any(|b| within(b, at, 14.0))
    };
    let Some(at) = best(dug.iter().copied().filter(|p| clear(*p)), |p| -(crowd(*p) as f32)) else { return 0.0 };
    if crowd(at) < NEST {
        return 0.0;
    }
    out.push(PlayerCommand::ArtilleryCall { player_id: obs.player_id, x: at.0, z: at.1 });
    BARRAGE
}
