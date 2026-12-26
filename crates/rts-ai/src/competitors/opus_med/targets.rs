//! Where groups go: the shared ground objective and fog exploration sectors.

use rts_sim::types::{FowState, UnitKind};

use super::geom::*;
use super::memory::{TacticalMemory, WAVE_REACH};
use crate::observe::BotObservation;

/// Where attacking Tanks park relative to a ground enemy or building.
pub const TANK_STANDOFF: f32 = 38.0;
/// Marching Tanks turn aside only for local enemy power of at least this much.
const DIVERT_POWER: f32 = 13.25;
/// Where Infantry flank an enemy building.
const INF_FLANK_STANDOFF: f32 = 10.5;

/// Remembered enemy base, else the best unexplored (then shrouded) sector far from home.
pub fn pick_exploration_target(obs: &BotObservation<'_>, mem: &TacticalMemory, scout_phase: u32) -> (f32, f32) {
    let sites = &mem.remembered_enemy_buildings;
    if !sites.is_empty() {
        return sites[(scout_phase as usize) % sites.len()];
    }
    let home = mem.home(obs);
    let (w, h) = (obs.map_width as f32, obs.map_height as f32);
    let grid = 6usize;
    let mut unexplored: Option<(f32, f32, f32)> = None;
    let mut shroud: Option<(f32, f32, f32)> = None;
    for gz in 0..grid {
        for gx in 0..grid {
            let cx = ((gx as f32 + 0.5) / (grid as f32)) * (w - 28.0) + 14.0;
            let cz = ((gz as f32 + 0.5) / (grid as f32)) * (h - 28.0) + 14.0;
            if !obs.terrain.is_terrain_passable(UnitKind::Tank, cx, cz) {
                continue;
            }
            // The hash spreads teammates across distant sectors.
            let hash = (gx * 7 + gz * 13 + (obs.player_id as usize) * 5 + (scout_phase as usize) * 3) % 11;
            let score = dist((cx, cz), home) + hash as f32 * 1.4;
            let slot = match obs.fow_at(cx, cz) {
                FowState::Unexplored => &mut unexplored,
                FowState::Shroud => &mut shroud,
                FowState::Visible => continue,
            };
            if slot.is_none_or(|b| score > b.0) {
                *slot = Some((score, cx, cz));
            }
        }
    }
    unexplored
        .or(shroud)
        .map(|(_, x, z)| (x, z))
        .unwrap_or_else(|| clamp_map(obs, (w - home.0, h - home.1), 16.0))
}

/// Mean of all team production buildings (identical for both teammates); own home without allies.
fn team_anchor(obs: &BotObservation<'_>, home: (f32, f32)) -> (f32, f32) {
    if obs.ally_buildings.is_empty() {
        return home;
    }
    centroid(production(&obs.my_buildings).chain(production(&obs.ally_buildings))).unwrap_or(home)
}

/// Main ground objective: defend the base, then (attackers only) visible enemies, the enemy
/// base and exploration. Everyone else stages in front of home. `armor` picks for Tanks.
pub fn pick_ground_combat_target(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    armor: bool,
    is_attacker: bool,
) -> (f32, f32) {
    let home = mem.home(obs);
    let targets = || obs.enemy_units.iter().filter(|e| !armor || !e.kind.is_air());

    // Chasing one or two distant observers only burns APM and pulls the army apart.
    let mass_near = power_sum(obs.enemy_units.iter().filter(|e| within(e, home, 52.0))) >= 4.0;
    let reach = if mass_near { 52.0 } else { 27.0 };
    let threats = targets().filter(|e| {
        within(e, home, reach) || production(&obs.ally_buildings).any(|b| within(e, b, 46.0))
    });
    // A marching wave only turns back for a real attack.
    let serious = !is_attacker || power_sum(threats.clone()) >= 4.0;
    if let Some(threat) = nearest(threats, home).filter(|_| serious) {
        return threat.pos();
    }

    let foe = mirrored_home(obs, home);
    if !is_attacker {
        // Chase Engineers off Derricks on our half (ours or ones they are capturing).
        let thief = of_kind(&obs.enemy_units, UnitKind::Engineer).find(|e| {
            d2(e, home) < d2(e, foe) && obs.oil_derricks.iter().any(|d| within(d, e, 9.0))
        });
        return thief.map_or_else(|| mem.staging_point(obs), |t| t.pos());
    }

    // Teammates rank targets from the same anchor, so both armies converge on one of them.
    let anchor = team_anchor(obs, home);
    let base = nearest(production(&obs.enemy_buildings), anchor);
    if let Some(eb) = base.filter(|_| armor) {
        return siege_arc_point(obs, eb, anchor, TANK_STANDOFF, false);
    }

    let wave = mem.wave_center(obs);
    // Armor marches on past lone soldiers: chasing every blip leaves it crawling under fire.
    let divert = !armor
        || wave.is_none_or(|c| {
            mem.enemy_power_near(obs.tick, c, WAVE_REACH) >= DIVERT_POWER
        });
    let in_reach =
        targets().filter(|e| divert && wave.is_none_or(|c| within(e, c, WAVE_REACH)));
    if let Some(enemy) = nearest(in_reach, anchor) {
        // Hold at weapon standoff from a building the enemy hugs, outside its splash zone. (Tanks
        // never get here with a production building in view.)
        if let Some(eb) = production(&obs.enemy_buildings).find(|b| within(enemy, b, 9.5)) {
            return siege_arc_point(obs, eb, anchor, INF_FLANK_STANDOFF + 0.5, true);
        }
        if armor && enemy.is_garrisoned() {
            let mut houses = obs.civilian_buildings.iter().filter(|c| c.team != obs.team_id);
            if let Some(civ) = houses.find(|c| within(enemy, c, 6.5)) {
                return siege_arc_point(obs, civ, anchor, TANK_STANDOFF + 0.5, false);
            }
        }
        return enemy.pos();
    }
    if let Some(eb) = base {
        return siege_arc_point(obs, eb, anchor, INF_FLANK_STANDOFF, true);
    }
    if let Some(p) = mem.recent_contact(obs).filter(|_| divert) {
        return p;
    }
    // Stop short of a remembered building: Tanks see it from there and out-range its defenders.
    let near = if armor { 27.0 } else { 20.0 };
    if let Some(&site) = mem.remembered_enemy_buildings.first() {
        return siege_arc_point(obs, site, home, near, false);
    }
    // On two-team maps their base stands opposite ours until proven otherwise.
    if obs.team_count == 2 && obs.fow_at(foe.0, foe.1) == FowState::Unexplored {
        return siege_arc_point(obs, foe, home, near, false);
    }
    match mem.committed_sector {
        Some((x, z, _)) => (x, z),
        None => pick_exploration_target(obs, mem, mem.scout_phase),
    }
}

/// Units already standing at the staging point need no order; the rest wait for a shared one
/// (at most one staging move per unit kind every 2 seconds).
pub fn drop_settled(
    obs: &BotObservation<'_>,
    last_group_tick: &mut u32,
    ids: &mut Vec<u32>,
    at: (f32, f32),
    r: f32,
) {
    ids.retain(|id| obs.my_units.iter().any(|u| u.id == *id && d2(u, at) > r * r));
    if ids.is_empty() {
        return;
    }
    if obs.tick.saturating_sub(*last_group_tick) < 40 {
        ids.clear();
    } else {
        *last_group_tick = obs.tick;
    }
}
