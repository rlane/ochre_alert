//! Early search for Oil Derricks on our half, by Infantry and by Engineers without a job.

use std::collections::BTreeMap;

use rts_sim::types::{FowState, PlayerCommand, UnitKind};

use super::geom::*;
use super::memory::TacticalMemory;
use super::orders::move_to;
use crate::observe::{BotObservation, ObservedUnit};

/// Spacing of the grid of candidate goals.
const STEP: usize = 8;
/// A scout at its goal uncovers about this radius.
const SIGHT: f32 = 22.0;

fn on_our_side(obs: &BotObservation<'_>, home: (f32, f32), p: (f32, f32)) -> bool {
    d2(p, home) <= d2(p, mirrored_home(obs, home)) * 0.95
}

/// How many scouts the search for Derricks still needs.
fn scouts_needed(obs: &BotObservation<'_>, mem: &TacticalMemory) -> usize {
    if obs.team_count != 2 || obs.my_buildings.is_empty() || obs.tick > 8000 {
        return 0;
    }
    let home = mem.home(obs);
    let known = obs.oil_derricks.iter().filter(|d| on_our_side(obs, home, d.pos())).count();
    // Half of the map holds 2-5 Derricks depending on its size and type (public lobby knowledge).
    // Two scouts find the certain ones, then one keeps looking for a possible extra.
    let sure = 2 + (obs.map_width.saturating_sub(192) / 64) as usize;
    if known < sure { 2 } else { (known == sure && obs.tick <= 4800) as usize }
}

/// Up to two Infantry sweep our own half.
pub fn scout_home_half(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let slots = scouts_needed(obs, mem);
    mem.scout_goals.retain(|id, _| slots > 0 && obs.my_units.iter().any(|u| u.id == *id));
    for slot in 0..mem.scouts.len() {
        if slot >= slots {
            mem.scouts[slot] = None;
            continue;
        }
        let alive = mem.scouts[slot].and_then(|id| obs.my_units.iter().find(|u| u.id == id));
        let scout = alive.or_else(|| {
            of_kind(&obs.my_units, UnitKind::Infantry).find(|u| {
                let free = !u.is_garrisoned() && !u.is_fortified();
                free && !mem.is_attacker(u.id) && !mem.scouts.contains(&Some(u.id))
            })
        });
        mem.scouts[slot] = scout.filter(|s| explore(obs, mem, s, out)).map(|s| s.id);
    }
}

/// An Engineer without a job looks for a Derrick itself: whoever finds one can capture it at once.
pub fn scout_with_engineer(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    eng: &ObservedUnit,
    out: &mut Vec<PlayerCommand>,
) -> bool {
    obs.tick <= 3600 && scouts_needed(obs, mem) == 2 && explore(obs, mem, eng, out)
}

/// Keeps a scout moving from goal to goal. Returns whether anything is left to explore.
fn explore(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    scout: &ObservedUnit,
    out: &mut Vec<PlayerCommand>,
) -> bool {
    let since = mem.since(obs, scout.id);
    if let Some(&(x, z)) = mem.scout_goals.get(&scout.id) {
        let seen = obs.fow_at(x, z) != FowState::Unexplored;
        if since < 40 || (scout.is_moving() && since < 300 && !seen) {
            return true;
        }
    }
    mem.scout_goals.remove(&scout.id);
    let Some(goal) = next_goal(obs, mem.home(obs), &mem.scout_goals, scout) else { return false };
    mem.scout_goals.insert(scout.id, goal);
    mem.issue(obs, out, move_to(obs, vec![scout.id], goal));
    true
}

/// The spot that uncovers the most ground per tile walked, away from the goals of other scouts.
fn next_goal(
    obs: &BotObservation<'_>,
    home: (f32, f32),
    goals: &BTreeMap<u32, (f32, f32)>,
    scout: &ObservedUnit,
) -> Option<(f32, f32)> {
    let (w, h) = (obs.map_width as usize, obs.map_height as usize);
    let hidden = |p: (f32, f32)| {
        on_our_side(obs, home, p) && obs.fow_at(p.0, p.1) == FowState::Unexplored
    };
    let free = |p: (f32, f32), r: f32| !goals.values().any(|g| within(*g, p, r));
    // Maps are point-symmetric: a Derrick seen on the far half has a twin on ours.
    let twins = obs.oil_derricks.iter().map(|d| (w as f32 - d.x, h as f32 - d.z));
    if let Some(twin) = nearest(twins.filter(|t| hidden(*t) && free(*t, 6.0)), scout) {
        return Some(passable(obs, scout.kind, twin, 6));
    }
    // Derricks stand on ground that Tanks can reach.
    let cells: Vec<(f32, f32)> = (12..h - 11)
        .step_by(STEP)
        .flat_map(|z| (12..w - 11).step_by(STEP).map(move |x| (x as f32, z as f32)))
        .filter(|p| hidden(*p) && free(*p, SIGHT * 1.3))
        .filter(|p| obs.terrain.is_terrain_passable(UnitKind::Tank, p.0, p.1))
        .collect();
    best(cells.iter().copied(), |c| {
        let gain = cells.iter().filter(|o| within(**o, *c, SIGHT)).count();
        (dist(*c, scout) + 12.0) / gain as f32
    })
}
