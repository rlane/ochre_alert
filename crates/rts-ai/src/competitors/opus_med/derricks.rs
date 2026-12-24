//! Oil Derricks: which ones to capture, and which enemy ones a wave may raid.

use rts_sim::types::{UnitKind, NEUTRAL_ID};

use super::geom::*;
use super::memory::TacticalMemory;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

/// Nearest enemy-held Derrick well outside the enemy base (two-team games only). Maps are
/// point-symmetric, so the never-seen mirror of a Derrick on our half is presumed theirs.
pub fn enemy_derrick_target(obs: &BotObservation<'_>, mem: &TacticalMemory) -> Option<(f32, f32)> {
    if obs.team_count != 2 || obs.tick < 3600 {
        return None;
    }
    let home = mem.home(obs);
    let foe = mirrored_home(obs, home);
    let (w, h) = (obs.map_width as f32, obs.map_height as f32);
    let derricks = || obs.oil_derricks.iter();
    let seen = derricks().filter(|d| d.team != obs.team_id && d.team != NEUTRAL_ID).map(|d| d.pos());
    let mirrored = derricks()
        .filter(|d| d2(d, home) < d2(d, foe))
        .map(|d| (w - d.x, h - d.z))
        .filter(|m| derricks().all(|d| d2(d, *m) > 8.0 * 8.0));
    let targets = seen
        .chain(mirrored)
        .filter(|d| d2(*d, foe) > 50.0 * 50.0)
        // Raids stay on our side of the enemy's reach; a far corner strings the wave out.
        .filter(|d| d2(*d, home) < d2(*d, foe) * 1.2)
        .filter(|d| production(&obs.enemy_buildings).all(|b| d2(b, *d) > 40.0 * 40.0));
    nearest(targets, home)
}

fn on_our_half(obs: &BotObservation<'_>, home: (f32, f32), d: &ObservedBuilding) -> bool {
    obs.team_count != 2 || d2(d, home) <= d2(d, mirrored_home(obs, home)) * 1.1
}

/// Nearest uncaptured, unclaimed, currently safe Derrick: on our half, or anywhere our troops
/// clearly hold the ground.
pub fn pick_derrick(obs: &BotObservation<'_>, mem: &TacticalMemory, eng: &ObservedUnit) -> Option<u32> {
    let home = mem.home(obs);
    let foe = mirrored_home(obs, home);
    let held = |d: &ObservedBuilding| {
        let mine = power_sum(obs.my_units.iter().filter(|u| !u.kind.is_air() && within(u, d, 18.0)));
        mine >= 4.0 && mine > 2.0 * mem.enemy_power_near(obs.tick, d, 26.0)
    };
    let threatened = |d: &ObservedBuilding| {
        mem.enemy_seen.values().any(|s| {
            s.kind != UnitKind::Engineer && obs.tick.saturating_sub(s.tick) < 300 && within(s, d, 26.0)
        })
    };
    let open = obs
        .oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id)
        .filter(|d| !mem.derrick_jobs.iter().any(|(e, j)| *j == d.id && *e != eng.id))
        .filter(|d| on_our_half(obs, home, d) || (d2(d, foe) > 50.0 * 50.0 && held(d)))
        .filter(|d| held(d) || !threatened(d));
    best(open, |d| {
        // Leave a Derrick to the teammate whose Engineer is closer to it.
        let mine = dist(d, eng);
        let ally = of_kind(&obs.ally_units, UnitKind::Engineer).any(|u| dist(u, d) < mine);
        mine + if ally { 60.0 } else { 0.0 }
    })
    .map(|d| d.id)
}

/// Known Derricks on our half that are neither ours nor assigned to an Engineer yet.
pub fn open_derricks(obs: &BotObservation<'_>, mem: &TacticalMemory) -> usize {
    let home = mem.home(obs);
    obs.oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id && !mem.derrick_jobs.values().any(|j| *j == d.id))
        .filter(|d| on_our_half(obs, home, d))
        .count()
}
