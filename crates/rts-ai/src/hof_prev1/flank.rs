//! A second front for team attacks. Tank armor takes 0.65x damage from the front but 1.15x from the
//! side, so one teammate's wave marches around and both armies hit the enemy at an angle. A lone
//! player splits its wave the same way, and nobody closes in before the whole wave has gathered.

use std::collections::BTreeSet;

use rts_sim::types::UnitKind;

use super::geom::*;
use super::memory::TacticalMemory;
use super::waves::ally_attacks;
use crate::observe::{BotObservation, ObservedUnit};

/// Tanks each teammate needs: smaller waves stay together.
const MIN_TANKS: usize = 8;
/// The wings part and meet again at this distance from the target, outside its cannon range.
const RING: f32 = 68.0;
/// Angle between the wings as seen from the target (radians).
const ANGLE: f32 = 1.0;
/// Tanks a lone player needs to split its wave.
const PINCER_TANKS: usize = 6;
/// Its posts are this far from the enemy base: out of reach of the Tanks parked in front of it.
const PINCER_RING: f32 = 92.0;
const PINCER_ANGLE: f32 = 0.7;
/// Share of them in the flanking wing.
const WING_SHARE: f32 = 0.4;
/// Tanks this close to their post have arrived.
const AT_POST: f32 = 20.0;
/// Longest wait for stragglers, counted from the launch.
const PATIENCE: u32 = 1500;

/// A lone player's wave on its way to two posts around the target.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Pincer {
    wing: BTreeSet<u32>,
    posts: [(f32, f32); 2],
    started: u32,
    /// Everyone has gathered, or the fight has begun: close in.
    go: bool,
}

/// Point on the ring around `target`, turned by `angle` from the direct road.
fn ring_point(obs: &BotObservation<'_>, home: (f32, f32), target: (f32, f32), (r, angle): (f32, f32)) -> (f32, f32) {
    let d = dist(home, target).max(1.0);
    let (ux, uz) = ((home.0 - target.0) / d, (home.1 - target.1) / d);
    let (s, c) = angle.sin_cos();
    let p = (target.0 + (ux * c - uz * s) * r, target.1 + (ux * s + uz * c) * r);
    passable(obs, UnitKind::Tank, clamp_map(obs, p, 8.0), 10)
}

/// Starts, tracks and ends the pincer of a lone player's wave.
pub fn update_pincer(obs: &BotObservation<'_>, mem: &mut TacticalMemory, tanks: &[ObservedUnit]) {
    let wave: Vec<&ObservedUnit> = tanks.iter().filter(|t| mem.is_attacker(t.id) && !t.is_docked()).collect();
    if has_team(obs) || wave.is_empty() {
        mem.pincer = None;
        return;
    }
    let Some(mut p) = mem.pincer.take() else {
        let home = mem.home(obs);
        let target = mem.remembered_enemy_buildings.first().copied().unwrap_or_else(|| mirrored_home(obs, home));
        let main = ring_point(obs, home, target, (PINCER_RING, 0.0));
        let sides = [PINCER_ANGLE, -PINCER_ANGLE].map(|a| ring_point(obs, home, target, (PINCER_RING, a)));
        let Some(side) = best(sides.into_iter(), |s| -edge_room(obs, *s)) else { return };
        // The Tanks nearest to the side post go there.
        let mut order = wave.clone();
        order.sort_by(|a, b| d2(*a, side).total_cmp(&d2(*b, side)).then(a.id.cmp(&b.id)));
        let wing = (wave.len() as f32 * WING_SHARE).round() as usize;
        let go = wave.len() < PINCER_TANKS || dist(home, target) < PINCER_RING + 40.0;
        if !go {
            mem.flanked = Some(obs.tick);
        }
        mem.pincer = Some(Pincer {
            wing: order.iter().take(wing).map(|t| t.id).collect(),
            posts: [main, side],
            started: obs.tick,
            go,
        });
        return;
    };
    let (wing, posts) = (&p.wing, p.posts);
    let at_post = |r: f32| {
        wave.iter().copied().filter(move |t| within(*t, posts[wing.contains(&t.id) as usize], r))
    };
    let arrived = at_post(AT_POST).count();
    // Stragglers of a beaten enemy wave on the road there do not matter.
    let near_post = || at_post(45.0);
    let engaged = of_kind(&obs.enemy_units, UnitKind::Tank)
        .filter(|e| near_post().any(|t| within(t, *e, 50.0)))
        .count();
    let go = arrived * 5 >= wave.len() * 4 || engaged >= 3 || obs.tick.saturating_sub(p.started) > PATIENCE;
    p.go |= go;
    mem.pincer = Some(p);
}

impl TacticalMemory {
    /// Where this Tank of a lone player's wave gathers, until the wave closes in.
    pub fn pincer_post(&self, tank_id: u32) -> Option<(f32, f32)> {
        let p = self.pincer.as_ref().filter(|p| !p.go)?;
        Some(p.posts[p.wing.contains(&tank_id) as usize])
    }
}

/// Distance to the nearest map edge.
pub fn edge_room(obs: &BotObservation<'_>, p: (f32, f32)) -> f32 {
    let (w, h) = (obs.map_width as f32, obs.map_height as f32);
    p.0.min(w - p.0).min(p.1).min(h - p.1)
}

/// Where a wave gathers before a two-sided attack on `target`, or `None` for a direct march. Both
/// teammates reach the same verdict: the one with the lower id takes the direct road.
pub fn wing_point(obs: &BotObservation<'_>, mem: &TacticalMemory, target: (f32, f32)) -> Option<(f32, f32)> {
    let ours = of_kind(&obs.my_units, UnitKind::Tank).filter(|t| mem.is_attacker(t.id)).count();
    let theirs = of_kind(&obs.ally_units, UnitKind::Tank).filter(|t| !t.is_docked()).count();
    if ours < MIN_TANKS || theirs < MIN_TANKS || !ally_attacks(obs, 280) {
        return None;
    }
    let home = mem.home(obs);
    if !obs.ally_units.iter().any(|u| u.owner < obs.player_id) {
        return Some(ring_point(obs, home, target, (RING, 0.0)));
    }
    // Around the side with more room to the map edge.
    let sides = [ANGLE, -ANGLE].map(|a| ring_point(obs, home, target, (RING, a)));
    best(sides.into_iter(), |p| -edge_room(obs, *p))
}

/// Whether the teammate's armor still has a long way to its own side of the ring.
pub fn ally_lags(obs: &BotObservation<'_>, target: (f32, f32)) -> bool {
    let allies = of_kind(&obs.ally_units, UnitKind::Tank).filter(|t| !t.is_docked());
    centroid(allies).is_some_and(|a| (RING + 14.0..RING + 90.0).contains(&dist(a, target)))
}
