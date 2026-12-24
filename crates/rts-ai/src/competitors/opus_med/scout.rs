//! Infantry scouts that uncover Oil Derricks on our half early.

use rts_sim::types::{FowState, PlayerCommand, UnitKind};

use super::geom::*;
use super::memory::TacticalMemory;
use super::orders::move_to;
use crate::observe::BotObservation;

/// Two Infantry sweep our own half, one on each side of the home-to-center axis. High ground and
/// unexplored interior cells come first.
pub fn scout_home_half(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let home = mem.home(obs);
    let foe = mirrored_home(obs, home);
    let ours = |p: (f32, f32)| d2(p, home) <= d2(p, foe) * 0.95;
    let known = obs.oil_derricks.iter().filter(|d| ours(d.pos())).count();
    // Half of the map holds 2-5 Derricks depending on its size and type (public lobby knowledge).
    // Two scouts find the certain ones, then one keeps looking for a possible extra.
    let sure = 2 + (obs.map_width.saturating_sub(192) / 64) as usize;
    let done = known > sure || (known == sure && obs.tick > 4800) || obs.tick > 8000;
    if obs.team_count != 2 || done || obs.my_buildings.is_empty() {
        mem.scouts = [None; 2];
        return;
    }
    let slots = if known < sure { 2 } else { 1 };
    if slots == 1 {
        mem.scouts[1] = None;
    }
    let (w, h) = (obs.map_width as f32, obs.map_height as f32);
    let axis = (foe.0 - home.0, foe.1 - home.1);
    let side = |x: f32, z: f32| axis.0 * (z - home.1) - axis.1 * (x - home.0);
    // Maps are point-symmetric: a Derrick seen on the far half has a twin on ours.
    let twins = obs
        .oil_derricks
        .iter()
        .map(|d| (w - d.x, h - d.z))
        .filter(|t| ours(*t) && obs.fow_at(t.0, t.1) == FowState::Unexplored);
    let twin = nearest(twins, home);
    for slot in 0..slots {
        let alive = mem.scouts[slot].and_then(|id| obs.my_units.iter().find(|u| u.id == id));
        let scout = alive.or_else(|| {
            of_kind(&obs.my_units, UnitKind::Infantry).find(|u| {
                !u.is_garrisoned()
                    && !u.is_fortified()
                    && !mem.is_attacker(u.id)
                    && !mem.scouts.contains(&Some(u.id))
            })
        });
        mem.scouts[slot] = scout.map(|s| s.id);
        let Some(s) = scout else { continue };
        let since = mem.since(obs, s.id);
        let goal_seen =
            mem.scout_goals[slot].is_none_or(|g| obs.fow_at(g.0, g.1) != FowState::Unexplored);
        if since < 60 || (s.is_moving() && since < 300 && !goal_seen) {
            continue;
        }
        let want_left = slot == 0;
        let mut goal: Option<(f32, f32, f32)> = twin.filter(|_| slot == 0).map(|t| (f32::MIN, t.0, t.1));
        let mut gz = 20.0;
        while gz < h - 18.0 {
            let mut gx = 20.0;
            while gx < w - 18.0 {
                if ours((gx, gz))
                    && obs.fow_at(gx, gz) == FowState::Unexplored
                    && obs.terrain.is_terrain_passable(UnitKind::Infantry, gx, gz)
                {
                    let hill = obs.terrain.sample_height(gx, gz) > 2.0;
                    let off_side = (side(gx, gz) > 0.0) != want_left;
                    let score = dist((gx, gz), s) + dist((gx, gz), (w * 0.5, h * 0.5)) * 0.4
                        - if hill { 30.0 } else { 0.0 }
                        + if off_side { 90.0 } else { 0.0 };
                    if goal.is_none_or(|b| score < b.0) {
                        goal = Some((score, gx, gz));
                    }
                }
                gx += 8.0;
            }
            gz += 8.0;
        }
        mem.scout_goals[slot] = goal.map(|b| (b.1, b.2));
        if let Some(p) = mem.scout_goals[slot] {
            mem.issue(obs, out, move_to(obs, vec![s.id], p));
        } else {
            mem.scouts[slot] = None;
        }
    }
}
