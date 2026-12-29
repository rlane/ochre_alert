//! A hidden lookout beside the enemy's parked army. Armies that wait at home stand still in close
//! ranks for minutes; one soldier on HoldFire in the forest next to them makes every barrage land
//! within a few tiles of its mark (see `barrage.rs`).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use rts_sim::types::{PlayerCommand, TerrainCell, UnitKind};

use super::geom::*;
use super::memory::TacticalMemory;
use super::orders::{fortify, move_to};
use crate::observe::BotObservation;

/// Own Tanks from which on a team sends a lookout: before that, there is nothing to shell.
const MIN_TANKS: usize = 4;
/// A lone barrage kills less, so a duelist only pays for it once its army is nearly complete.
const SOLO_TANKS: usize = 28;
/// Tiles per cell of the route grid.
const STEP: f32 = 3.0;
/// Their Tanks see 30 tiles: open ground this close to them is crossed only if nothing else is left.
const EXPOSED_R: f32 = 38.0;
/// Pause after a lookout was lost, and the longest time one is on the road.
const PAUSE: u32 = 500;
const MAX_WALK: u32 = 3000;
/// A lookout that sees no Tanks for this long tries another place.
const BLIND: u32 = 500;
/// Routes tried in one match before the army is complete; from then on money is no object.
const MAX_TRIES: u8 = 14;
/// Routes keep this far from where earlier lookouts fell.
const GRAVE_R: f32 = 24.0;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Spy {
    pub unit: Option<u32>,
    /// Remaining waypoints, the next one last.
    route: Vec<(f32, f32)>,
    post: (f32, f32),
    /// Tick of the last departure, or of the last look at enemy Tanks from the post.
    since: u32,
    /// No new lookout before this tick.
    after: u32,
    tries: u8,
    /// Posts that failed.
    burnt: Vec<(f32, f32)>,
    last_at: (f32, f32),
    /// Where lookouts were shot: somebody watches that ground.
    graves: Vec<(f32, f32)>,
}

/// Where the enemy army opposite ours waits, as far as symmetry tells.
pub fn their_camp(obs: &BotObservation<'_>, mem: &TacticalMemory) -> (f32, f32) {
    let foe = mirrored_home(obs, mem.home(obs));
    let dir = (obs.map_width as f32 * 0.5 - foe.0, obs.map_height as f32 * 0.5 - foe.1);
    along(foe, dir, dist(dir, (0.0, 0.0)).max(1.0), 20.0)
}

/// Cheapest covered way from `from` to a hiding place with a view of `camp`, as waypoints in reverse
/// order. The cost of open ground rises close to the camp.
fn covert_route(
    obs: &BotObservation<'_>, from: (f32, f32), camp: (f32, f32), spy: &Spy,
) -> Option<Vec<(f32, f32)>> {
    let (w, h) = ((obs.map_width as f32 / STEP) as usize, (obs.map_height as f32 / STEP) as usize);
    let at = |i: usize| (((i % w) as f32 + 0.5) * STEP, ((i / w) as f32 + 0.5) * STEP);
    let cell = |p: (f32, f32)| obs.terrain.cell_at_world(p.0, p.1);
    let start = ((from.1 / STEP) as usize).min(h - 1) * w + ((from.0 / STEP) as usize).min(w - 1);
    let mut cost = vec![u32::MAX; w * h];
    let mut prev = vec![start; w * h];
    let mut heap = BinaryHeap::from([(Reverse(0u32), start)]);
    cost[start] = 0;
    while let Some((Reverse(c), i)) = heap.pop() {
        if c > cost[i] {
            continue;
        }
        let (x, z) = ((i % w) as i32, (i / w) as i32);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (nx, nz) = (x + dx, z + dz);
            if nx < 1 || nz < 1 || nx >= w as i32 - 1 || nz >= h as i32 - 1 {
                continue;
            }
            let n = nz as usize * w + nx as usize;
            let p = at(n);
            if !obs.is_fair_passable(UnitKind::Infantry, p.0, p.1) {
                continue;
            }
            let near = (1.0 - dist(p, camp) / EXPOSED_R).max(0.0);
            let danger = match cell(p) {
                TerrainCell::Forest => 0.0,
                TerrainCell::Crops => near * 3.0,
                _ if near > 0.0 => 6.0 + near * 10.0,
                _ => 0.3,
            };
            let watched = spy.graves.iter().filter(|g| within(**g, p, GRAVE_R)).count() as f32;
            let len = if dx != 0 && dz != 0 { 14.0 } else { 10.0 };
            let total = c + (len * (1.0 + danger + watched * 3.0)) as u32;
            if total < cost[n] {
                cost[n] = total;
                prev[n] = i;
                heap.push((Reverse(total), n));
            }
        }
    }
    // Trees between the post and the camp block the view.
    let blocked = |p: (f32, f32)| {
        let d = dist(p, camp).max(1.0);
        let dir = (camp.0 - p.0, camp.1 - p.1);
        (1..6).filter(|k| cell(along(p, dir, d, *k as f32 * 2.5)) == TerrainCell::Forest).count()
    };
    let posts = (0..w * h).filter(|i| cost[*i] < u32::MAX).filter_map(|i| {
        let (p, d) = (at(i), dist(at(i), camp));
        let hidden = match cell(p) {
            TerrainCell::Forest => 0.0,
            TerrainCell::Crops => 60.0,
            // Without cover a single glance has to do.
            _ => 500.0,
        };
        let fits = (13.0..24.0).contains(&d) && !spy.burnt.iter().any(|b| within(*b, p, 9.0));
        fits.then(|| (cost[i] as f32 + hidden + blocked(p) as f32 * 40.0 + (d - 18.0).abs() * 6.0, i))
    });
    let (_, mut i) = best(posts, |s| s.0)?;
    let mut route = vec![at(i)];
    while i != start {
        i = prev[i];
        route.push(at(i));
    }
    // Every fourth cell is enough to keep the walk on its line.
    let last = route.len() - 1;
    Some(route.into_iter().enumerate().filter(|(k, _)| k % 4 == 0 && (*k < last || last == 0)).map(|(_, p)| p).collect())
}

/// Recruits a lookout, walks it to its post under cover, and replaces it when it is lost or blind.
pub fn micro_spy(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let camp = their_camp(obs, mem);
    let Some(unit) = mem.spy.unit.and_then(|id| obs.my_units.iter().find(|u| u.id == id)) else {
        if mem.spy.unit.take().is_some() {
            let (post, grave) = (mem.spy.post, mem.spy.last_at);
            mem.spy.graves.push(grave);
            mem.spy.after = obs.tick + PAUSE;
            mem.spy.burnt.push(post);
        }
        recruit(obs, mem, camp, out);
        return;
    };
    mem.spy.last_at = unit.pos();
    let sees = of_kind(&obs.enemy_units, UnitKind::Tank).any(|e| within(e, unit, 30.0));
    if sees {
        mem.spy.since = obs.tick;
    }
    let idle_for = obs.tick.saturating_sub(mem.spy.since);
    while mem.spy.route.last().is_some_and(|p| within(*p, unit, if mem.spy.route.len() > 1 { 4.0 } else { 2.5 })) {
        mem.spy.route.pop();
    }
    let Some(&next) = mem.spy.route.last() else {
        if !unit.is_fortified() && !unit.is_fortifying() && mem.since(obs, unit.id) >= 20 {
            mem.issue(obs, out, fortify(obs, vec![unit.id]));
        }
        if idle_for > BLIND {
            let post = mem.spy.post;
            mem.spy.burnt.push(post);
            depart(obs, mem, unit.id, unit.pos(), camp, out);
        }
        return;
    };
    if idle_for > MAX_WALK {
        mem.spy.unit = None;
        mem.spy.after = obs.tick + PAUSE;
        return;
    }
    let since = mem.since(obs, unit.id);
    // The order to the next waypoint goes out on arrival, others only if the soldier got stuck.
    if since >= 100 || (!unit.is_moving() && since >= 16) || within(next, unit, STEP * 5.0) && since >= 40 {
        mem.issue(obs, out, move_to(obs, vec![unit.id], next));
    }
}

/// Picks a free soldier once our armor stands and nobody is attacking.
fn recruit(obs: &BotObservation<'_>, mem: &mut TacticalMemory, camp: (f32, f32), out: &mut Vec<PlayerCommand>) {
    let tanks = of_kind(&obs.my_units, UnitKind::Tank).count();
    let busy = obs.team_count != 2 || tanks < if has_team(obs) { MIN_TANKS } else { SOLO_TANKS } || !mem.committed_attackers.is_empty();
    if busy || obs.tick < mem.spy.after || (mem.spy.tries >= MAX_TRIES && tanks < SOLO_TANKS) || super::waves::base_raided(obs) {
        return;
    }
    let free = of_kind(&obs.my_units, UnitKind::Infantry)
        .filter(|u| !u.is_garrisoned() && !mem.is_attacker(u.id) && !mem.is_detached(u.id));
    let Some(u) = nearest(free, camp).copied() else { return };
    let (player_id, unit_ids) = (obs.player_id, vec![u.id]);
    out.push(PlayerCommand::HoldFire { player_id, unit_ids, enable: Some(true) });
    depart(obs, mem, u.id, u.pos(), camp, out);
}

/// Sends the soldier off to the best post not tried yet.
fn depart(
    obs: &BotObservation<'_>, mem: &mut TacticalMemory, id: u32, from: (f32, f32), camp: (f32, f32),
    out: &mut Vec<PlayerCommand>,
) {
    mem.spy.tries = mem.spy.tries.saturating_add(1);
    mem.spy.since = obs.tick;
    let Some(route) = covert_route(obs, from, camp, &mem.spy) else {
        mem.spy.unit = None;
        mem.spy.after = obs.tick + PAUSE * 4;
        return;
    };
    mem.spy.post = route[0];
    let first = *route.last().unwrap_or(&from);
    mem.spy.route = route;
    mem.spy.unit = Some(id);
    mem.issue(obs, out, move_to(obs, vec![id], first));
}
