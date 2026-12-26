//! A second front for team attacks. Tank armor takes 0.65x damage from the front but 1.15x from the
//! side, so one teammate's wave marches around and both armies hit the enemy at an angle.

use rts_sim::types::UnitKind;

use super::geom::*;
use super::memory::TacticalMemory;
use super::waves::ally_attacks;
use crate::observe::BotObservation;

/// Tanks each teammate needs: smaller waves stay together.
const MIN_TANKS: usize = 8;
/// The wings part and meet again at this distance from the target, outside its cannon range.
const RING: f32 = 68.0;
/// Angle between the wings as seen from the target (radians).
const ANGLE: f32 = 1.0;

/// Where a wave gathers before a two-sided attack on `target`, or `None` for a direct march. Both
/// teammates reach the same verdict: the one with the lower id takes the direct road.
pub fn wing_point(obs: &BotObservation<'_>, mem: &TacticalMemory, target: (f32, f32)) -> Option<(f32, f32)> {
    let ours = of_kind(&obs.my_units, UnitKind::Tank).filter(|t| mem.is_attacker(t.id)).count();
    let theirs = of_kind(&obs.ally_units, UnitKind::Tank).filter(|t| !t.is_docked()).count();
    if ours < MIN_TANKS || theirs < MIN_TANKS || !ally_attacks(obs, 280) {
        return None;
    }
    let home = mem.home(obs);
    let turn = |a: f32| {
        let d = dist(home, target).max(1.0);
        let (ux, uz) = ((home.0 - target.0) / d, (home.1 - target.1) / d);
        let (s, c) = a.sin_cos();
        (target.0 + (ux * c - uz * s) * RING, target.1 + (ux * s + uz * c) * RING)
    };
    if !obs.ally_units.iter().any(|u| u.owner < obs.player_id) {
        return Some(passable(obs, UnitKind::Tank, clamp_map(obs, turn(0.0), 8.0), 10));
    }
    // Around the side with more room to the map edge.
    let room = |p: (f32, f32)| {
        let (w, h) = (obs.map_width as f32, obs.map_height as f32);
        p.0.min(w - p.0).min(p.1).min(h - p.1)
    };
    let side = best([turn(ANGLE), turn(-ANGLE)].into_iter(), |p| -room(*p))?;
    Some(passable(obs, UnitKind::Tank, clamp_map(obs, side, 8.0), 10))
}

/// Whether the teammate's armor still has a long way to its own side of the ring.
pub fn ally_lags(obs: &BotObservation<'_>, target: (f32, f32)) -> bool {
    let allies = of_kind(&obs.ally_units, UnitKind::Tank).filter(|t| !t.is_docked());
    centroid(allies).is_some_and(|a| (RING + 14.0..RING + 90.0).contains(&dist(a, target)))
}
