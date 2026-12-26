//! Oil Derricks: which ones to capture, and how many are still open.

use rts_sim::types::{BuildingKind, UnitKind};

use super::geom::*;
use super::memory::TacticalMemory;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

fn on_our_half(obs: &BotObservation<'_>, home: (f32, f32), d: &ObservedBuilding) -> bool {
    obs.team_count != 2 || d2(d, home) <= d2(d, mirrored_home(obs, home)) * 1.1
}

/// Whether a lone Engineer may slip over to a Derrick on the enemy half: 100 credits against a
/// bounty, income and hold time. One at a time, once armor is on the way, with a pause after a loss.
fn may_raid(obs: &BotObservation<'_>, mem: &TacticalMemory, home: (f32, f32), eng: &ObservedUnit) -> bool {
    let away = |id: &u32| obs.oil_derricks.iter().any(|d| d.id == *id && !on_our_half(obs, home, d));
    obs.team_count == 2
        && obs.tick >= mem.raid_after
        && has_complete(obs, BuildingKind::Factory)
        && of_kind(&obs.my_units, UnitKind::Engineer).count() >= 2
        && !mem.derrick_jobs.iter().any(|(e, j)| *e != eng.id && away(j))
}

/// Nearest uncaptured, unclaimed, currently safe Derrick: on our half, anywhere our troops
/// clearly hold the ground, or (`may_raid`) out of the enemy's sight.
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
    let raid = may_raid(obs, mem, home, eng);
    let open = obs
        .oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id)
        .filter(|d| !mem.derrick_jobs.iter().any(|(e, j)| *j == d.id && *e != eng.id))
        .filter(|d| on_our_half(obs, home, d) || (d2(d, foe) > 50.0 * 50.0 && (raid || held(d))))
        .filter(|d| held(d) || !threatened(d));
    best(open, |d| {
        // Leave a Derrick to the teammate whose Engineer is closer to it.
        let mine = dist(d, eng);
        let ally = of_kind(&obs.ally_units, UnitKind::Engineer).any(|u| dist(u, d) < mine);
        mine + if ally { 60.0 } else { 0.0 } + if on_our_half(obs, home, d) { 0.0 } else { 80.0 }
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
