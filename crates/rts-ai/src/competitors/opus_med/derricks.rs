//! Oil Derricks: which ones to capture, and how many are still open.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use super::geom::*;
use super::memory::TacticalMemory;
use super::orders::{fortify, move_to};
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

/// Soldiers that go along to a Derrick on the enemy half.
const ESCORT: usize = 2;
/// Infantry a player keeps in the line besides an escort.
const LINE_INFANTRY: usize = 5;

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

/// The enemy-half Derrick farthest out of the rival's way. Maps are point-symmetric, so each one we
/// know on our half has a twin on theirs, seen or not.
fn raid_site(obs: &BotObservation<'_>, home: (f32, f32)) -> Option<(f32, f32)> {
    let foe = mirrored_home(obs, home);
    let (w, h) = (obs.map_width as f32, obs.map_height as f32);
    let ours = |p: (f32, f32)| obs.oil_derricks.iter().any(|d| d.team == obs.team_id && within(d, p, 6.0));
    let twins = obs.oil_derricks.iter().filter(|d| on_our_half(obs, home, d)).map(|d| (w - d.x, h - d.z));
    best(twins.filter(|p| !ours(*p) && dist(*p, foe) > 50.0), |p| dist(*p, home) - dist(*p, foe))
}

/// Sends two soldiers ahead to a Derrick on the enemy half. They dig in beside it; once it is in
/// sight an Engineer follows (`may_raid`), and after the capture they rejoin the army.
pub fn escort_raid(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let home = mem.home(obs);
    let sent = mem.escorts.len();
    mem.escorts.retain(|id| obs.my_units.iter().any(|u| u.id == *id));
    if sent > 0 && mem.escorts.is_empty() {
        mem.raid_after = obs.tick + 2400;
    }
    let site = raid_site(obs, home);
    let Some(d) = site.filter(|_| obs.team_count == 2 && !has_team(obs) && obs.tick >= mem.raid_after && !mem.rush.active(obs.tick)) else {
        mem.escorts.clear();
        return;
    };
    if mem.escorts.is_empty() {
        let mut free: Vec<&ObservedUnit> = of_kind(&obs.my_units, UnitKind::Infantry)
            .filter(|u| !u.is_garrisoned() && !mem.is_attacker(u.id) && !mem.is_detached(u.id))
            .collect();
        if free.len() < LINE_INFANTRY + ESCORT || of_kind(&obs.my_units, UnitKind::Engineer).count() < 2 {
            return;
        }
        free.sort_by(|a, b| d2(*a, d).total_cmp(&d2(*b, d)));
        mem.escorts = free.iter().take(ESCORT).map(|u| u.id).collect();
    }
    let foe = mirrored_home(obs, home);
    let post = along(d, (foe.0 - d.0, foe.1 - d.1), dist(foe, d).max(1.0), 5.0);
    let post = passable(obs, UnitKind::Infantry, post, 8);
    let due = |u: &&ObservedUnit| mem.escorts.contains(&u.id) && mem.since(obs, u.id) >= 60;
    let (there, away): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
        obs.my_units.iter().filter(due).partition(|u| within(*u, post, 7.0));
    let dig: Vec<u32> = there.iter().filter(|u| !u.is_fortified() && !u.is_fortifying()).map(|u| u.id).collect();
    let walk: Vec<u32> = away.iter().filter(|u| !u.is_moving()).map(|u| u.id).collect();
    if !dig.is_empty() {
        mem.issue(obs, out, fortify(obs, dig));
    }
    if !walk.is_empty() {
        mem.issue(obs, out, move_to(obs, walk, post));
    }
}
