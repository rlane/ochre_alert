//! Infantry of the `siege` and `airstrike` plans. They gather in front of our base, march as one crowd, and dig trenches in
//! Bazooka reach of the enemy's buildings. Dug-in soldiers shrug off Tank shells. Once the defenders
//! are few, everybody storms what is left. Houses beside the trenches are taken as well.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{FowState, PlayerCommand, UnitKind, NEUTRAL_ID};
use rts_sim::vars::DefaultStats;

use super::geom::*;
use super::memory::TacticalMemory;
use super::orders::{attack, formation, fortify, group_move, move_to};
use super::plans::Playbook;
use super::targets::pick_exploration_target;
use super::waves::{ally_attacks, base_raided};
use super::flank::edge_room;
use crate::geo::flank_waypoint;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

/// Infantry that the plan keeps alive before it pays for a Factory.
pub const CREW: usize = 22;
/// Soldiers of the first march of the airstrike plan, per player.
const FIRST_MARCH: usize = 13;
/// The same for the siege plan, which comes later and as a crowd.
const FIRST_CROWD: usize = 24;
/// The same for reinforcements.
const NEXT_MARCH: usize = 7;
/// With fewer soldiers left at the front, the attack has failed.
const BEATEN: usize = 4;
/// A dug-in soldier counts as this many, and a crew leaves when the enemy has this many times its strength.
const TRENCH_WORTH: f32 = 2.2;
const OVERMATCH: f32 = 1.3;
/// Our side wins at the front from this many times the power of the defenders on.
const WINNING: f32 = 1.5;
/// From this many Tanks on a crew that pulled back no longer marches alone.
const ESCORT_TANKS: usize = 3;
/// Trenches are dug this close to an enemy building. Bazookas reach 31 tiles.
const TRENCH_R: f32 = 28.5;
/// Enemy Tanks this close make everybody dig in at once.
const ARMOR_R: f32 = 33.0;
/// Rifles reach 16 tiles.
const RIFLE_R: f32 = 15.5;
/// Soldiers further ahead of the others than this wait for them.
const AHEAD: f32 = 12.0;
/// The side road meets a ring of this share of the distance between the bases, at this angle (radians) from
/// the direct road.
const SIDE_RING: f32 = 0.4;
const SIDE_ANGLE: f32 = 1.1;
/// Most soldiers per player in one house.
const HOUSE_CREW: u8 = 4;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Siege {
    /// Soldiers who have left for the enemy base.
    pub crew: BTreeSet<u32>,
    pub marches: u32,
    /// Size of the latest march (for `thoughts.rs` only).
    pub marched: usize,
    /// First tick with soldiers dug in at an enemy building.
    pub trench: Option<u32>,
    /// The defenders are few: no more digging.
    pub storm: bool,
    /// Our side is clearly stronger where the crew stands, at the enemy's buildings.
    pub winning: bool,
    /// The last march was beaten: no more of them, the Tanks have to do it.
    pub repelled: bool,
    /// The crew walked home from a stronger crowd, and gathers for the next march.
    pub regroups: bool,
}

impl Siege {
    /// Whether soldiers on foot carry the attack, rather than Tanks.
    pub fn on_foot(&self, playbook: Playbook) -> bool {
        playbook != Playbook::Gunline && !self.repelled
    }
}

/// Commands all Infantry of the plan except scouts. While the base is raided, those who have not left
/// follow the usual rules of `infantry.rs`.
pub fn micro_siege(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    if mem.playbook == Playbook::Gunline {
        return;
    }
    mem.siege.crew.retain(|id| obs.my_units.iter().any(|u| u.id == *id));
    let foot: Vec<ObservedUnit> = of_kind(&obs.my_units, UnitKind::Infantry)
        .filter(|u| !u.is_docked() && !mem.scouts.contains(&Some(u.id)))
        .copied()
        .collect();
    let waiting: Vec<ObservedUnit> =
        foot.iter().filter(|u| !u.is_garrisoned() && !mem.siege.crew.contains(&u.id)).copied().collect();
    let theirs = mem.enemy_count_est(obs.tick, UnitKind::Infantry);
    let front = mem.siege.crew.len();
    // A crew that got home alive marches again, until there are Tanks it can go with.
    let gathers = mem.siege.regroups && of_kind(&obs.my_units, UnitKind::Tank).count() < ESCORT_TANKS;
    mem.siege.repelled |= mem.siege.marches > 0 && front < BEATEN && !gathers;
    if !base_raided(obs) && !mem.siege.repelled {
        let full = match mem.siege.marches {
            0 if mem.playbook == Playbook::Siege => FIRST_CROWD,
            0 => FIRST_MARCH,
            _ if mem.siege.regroups => CREW,
            _ => NEXT_MARCH,
        };
        // Whoever attacks trenches needs more soldiers than are in them.
        let full = full.max((theirs + theirs / 4).min(CREW).saturating_sub(front));
        let joins = has_team(obs) && !mem.siege.regroups && ally_attacks(obs, 200) && waiting.len() * 3 >= full * 2;
        if waiting.len() >= full || joins {
            mem.siege.crew.extend(waiting.iter().map(|u| u.id));
            mem.siege.marches += 1;
            mem.siege.regroups = false;
            mem.siege.marched = waiting.len();
        } else {
            gather(obs, mem, &waiting, out);
        }
    }
    let crew: Vec<ObservedUnit> =
        foot.iter().filter(|u| !u.is_garrisoned() && mem.siege.crew.contains(&u.id)).copied().collect();
    leave_houses(obs, mem, &foot, out);
    if crew.is_empty() {
        (mem.siege.storm, mem.siege.winning) = (false, false);
    }
    if overmatched(obs, mem, &crew) {
        pull_back(obs, mem, &crew, out);
    } else if !crew.is_empty() {
        besiege(obs, mem, &crew, out);
    }
}

/// Whether a team's crew faces a crowd that would wipe it out. Trenches are worth more than twice their men.
fn overmatched(obs: &BotObservation<'_>, mem: &TacticalMemory, crew: &[ObservedUnit]) -> bool {
    let Some(center) = centroid(crew.iter()) else { return false };
    if !has_team(obs) || mem.playbook != Playbook::Airstrike || mem.siege.storm || within(mem.home(obs), center, 50.0) {
        return false;
    }
    let ours: f32 = friends(obs)
        .filter(|u| u.kind != UnitKind::Engineer && within(u, center, 40.0))
        .map(|u| unit_power(u.kind) * if u.is_fortified() || u.is_garrisoned() { TRENCH_WORTH } else { 1.0 })
        .sum();
    // Only from soldiers: trenches stand up to Tanks, and whoever walks away from those is shot in the back.
    let recent = |tick: u32| obs.tick.saturating_sub(tick) <= 200;
    let theirs = mem.enemy_seen.values().filter(|s| s.kind == UnitKind::Infantry && recent(s.tick) && within(*s, center, 40.0));
    theirs.map(|s| if s.fortified { 1.6 } else { 1.0 }).sum::<f32>() > ours * OVERMATCH + 2.0
}

/// Everybody walks home together, and the next march waits until it is larger.
fn pull_back(obs: &BotObservation<'_>, mem: &mut TacticalMemory, crew: &[ObservedUnit], out: &mut Vec<PlayerCommand>) {
    let ids: Vec<u32> = crew.iter().map(|u| u.id).collect();
    mem.siege.crew.clear();
    mem.siege.regroups = true;
    let at = gathering_point(obs, mem);
    mem.issue(obs, out, move_to(obs, ids, at));
}

/// A short way in front of our base.
fn gathering_point(obs: &BotObservation<'_>, mem: &TacticalMemory) -> (f32, f32) {
    let home = mem.home(obs);
    let foe = mirrored_home(obs, home);
    let d = dist(home, foe).max(1.0);
    passable(obs, UnitKind::Infantry, along(home, (foe.0 - home.0, foe.1 - home.1), d, d * 0.2), 10)
}

/// Waits a short way in front of our base.
fn gather(obs: &BotObservation<'_>, mem: &mut TacticalMemory, waiting: &[ObservedUnit], out: &mut Vec<PlayerCommand>) {
    let home = mem.home(obs);
    let foe = mirrored_home(obs, home);
    let at = gathering_point(obs, mem);
    let late = waiting.iter().filter(|u| !u.is_moving() && !within(*u, at, 10.0) && mem.since(obs, u.id) >= 60);
    let ids: Vec<u32> = late.map(|u| u.id).collect();
    if !ids.is_empty() {
        let facing = (foe.1 - home.1).atan2(foe.0 - home.0);
        mem.issue(obs, out, group_move(obs, ids, at, facing, 2.6));
    }
}

/// The enemy building to dig in at, if one is known, and where to go otherwise.
fn objective(obs: &BotObservation<'_>, mem: &TacticalMemory, from: (f32, f32)) -> ((f32, f32), bool) {
    let known = production(&obs.enemy_buildings).map(|b| b.pos()).chain(mem.remembered_enemy_buildings.iter().copied());
    if let Some(at) = nearest(known, from) {
        return (at, true);
    }
    let foe = mirrored_home(obs, mem.home(obs));
    if obs.team_count == 2 && obs.fow_at(foe.0, foe.1) == FowState::Unexplored {
        return (foe, false);
    }
    (mem.committed_sector.map_or_else(|| pick_exploration_target(obs, mem, mem.scout_phase), |s| (s.0, s.1)), false)
}

/// Marches, digs in, fires and storms.
fn besiege(obs: &BotObservation<'_>, mem: &mut TacticalMemory, crew: &[ObservedUnit], out: &mut Vec<PlayerCommand>) {
    let Some(center) = centroid(crew.iter()) else { return };
    let (at, known) = objective(obs, mem, center);
    let defence = mem.enemy_power_near(obs.tick, center, 48.0).max(mem.enemy_power_near(obs.tick, at, 40.0));
    let there = crew.iter().filter(|u| known && within(*u, at, TRENCH_R)).count();
    // Both defenders count, so both attackers have to.
    let ours = power_sum(friends(obs).filter(|u| within(*u, center, 45.0)));
    let (enough, still) = if mem.playbook == Playbook::Siege { (2.2, 1.5) } else { (3.0, 1.8) };
    let strong = if mem.playbook == Playbook::Siege { ours } else { crew.len() as f32 };
    mem.siege.storm = known && there >= 4 && strong >= defence * if mem.siege.storm { still } else { enough } + 4.0;
    mem.siege.winning = known && there >= 4 && ours >= defence * WINNING + 2.0;
    if known && there >= 4 {
        mem.siege.trench.get_or_insert(obs.tick);
    }
    let target = nearest(production(&obs.enemy_buildings), center).filter(|b| within(*b, at, 6.0));

    let swapped = draw_rifles(obs, mem, crew, out);
    let mean = crew.iter().map(|u| dist(u, at)).sum::<f32>() / crew.len() as f32;
    let (mut dig, mut plant, mut fire, mut march) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for u in crew.iter().filter(|u| !u.is_fortifying() && !swapped.contains(&u.id)) {
        let since = mem.since(obs, u.id);
        let armor = obs.enemy_units.iter().any(|e| match e.kind {
            UnitKind::Tank => within(u, e, ARMOR_R),
            UnitKind::Helicopter => within(u, e, 30.0),
            _ => false,
        });
        let foot = enemy_fighters(obs).any(|e| e.kind == UnitKind::Infantry && within(u, e, 15.5));
        let in_reach = target.is_some_and(|b| within(u, b, TRENCH_R));
        let fires = u.is_shooting();
        if in_reach && !armor && mem.siege.storm && !u.is_fortified() {
            if since >= 100 && !fires {
                fire.push(u.id);
            }
        } else if u.is_fortified() {
            // A trench without anything to shoot at is left again.
            if !armor && !foot && !fires && since >= if in_reach { 200 } else { 100 } {
                march.push(u.id);
            }
        } else if armor || (in_reach && !mem.siege.storm) {
            dig.push(u.id);
        } else if foot || (dist(u, at) < mean - AHEAD && mean > 45.0) {
            if u.is_moving() && since >= 10 {
                plant.push(u.id);
            }
        } else if since >= 160 || (!u.is_moving() && since >= 30) {
            march.push(u.id);
        }
    }
    take_houses(obs, mem, at, known, crew, &mut dig, out);
    if !dig.is_empty() {
        mem.issue(obs, out, fortify(obs, dig));
    }
    if !plant.is_empty() {
        mem.issue(obs, out, PlayerCommand::Stop { player_id: obs.player_id, unit_ids: plant });
    }
    if let Some(b) = target.filter(|_| !fire.is_empty()) {
        mem.issue(obs, out, attack(obs, fire, b.id));
    }
    // One order in a while for all who walk, so that they arrive as a line.
    if !march.is_empty() {
        march.extend(crew.iter().filter(|u| u.is_moving() && mem.since(obs, u.id) >= 100).map(|u| u.id));
        march.sort_unstable();
        march.dedup();
        if let Some((post, ring)) = side_road(obs, mem, at) {
            let far = |id: &u32| crew.iter().any(|u| u.id == *id && !within(u, at, ring) && !within(u, post, 14.0));
            let (around, direct): (Vec<u32>, Vec<u32>) = march.into_iter().partition(far);
            march = direct;
            if !around.is_empty() {
                mem.issue(obs, out, move_to(obs, around, post));
            }
        }
    }
    if !march.is_empty() {
        let d = dist(at, center).max(1.0);
        let stop: f32 = if d > TRENCH_R { 24.0 } else { 14.0 };
        let goal = if known { along(at, (center.0 - at.0, center.1 - at.1), d, stop.min(d)) } else { at };
        let goal = passable(obs, UnitKind::Infantry, clamp_map(obs, goal, 5.0), 8);
        let order = if d < 70.0 && march.len() >= 3 {
            formation(obs, march, goal, (at.1 - center.1).atan2(at.0 - center.0), 2.6)
        } else {
            move_to(obs, march, goal)
        };
        mem.issue(obs, out, order);
    }
}

/// The vanguard of the airstrike plan comes from the side, around the army that waits on the direct road. Returns
/// its waypoint and the radius around the enemy base from which on everybody goes straight in.
fn side_road(obs: &BotObservation<'_>, mem: &TacticalMemory, at: (f32, f32)) -> Option<((f32, f32), f32)> {
    if mem.playbook != Playbook::Airstrike {
        return None;
    }
    let home = mem.home(obs);
    let r = dist(home, at) * SIDE_RING;
    let side = |s: f32| flank_waypoint(obs, home.0, home.1, at.0, at.1, s, SIDE_ANGLE, r);
    let post = best([side(1.0), side(-1.0)].into_iter(), |p| -edge_room(obs, *p))?;
    Some((post, r * 1.1))
}

/// Near a building soldiers take out their Bazookas, which cannot hit Infantry, and keep them for up to
/// 14 seconds. An order to shoot a soldier in rifle range brings the rifles back at once, also in a trench.
/// Returns those who got it.
fn draw_rifles(
    obs: &BotObservation<'_>, mem: &mut TacticalMemory, crew: &[ObservedUnit], out: &mut Vec<PlayerCommand>,
) -> Vec<u32> {
    let armored = |u: &ObservedUnit| enemy_fighters(obs).any(|e| e.kind != UnitKind::Infantry && within(u, e, ARMOR_R));
    let helpless: Vec<&ObservedUnit> = crew
        .iter()
        .filter(|u| u.is_bazooka_mode() && !u.is_fortifying() && mem.since(obs, u.id) >= 40 && !armored(u))
        .collect();
    let reach = |e: &ObservedUnit| helpless.iter().filter(|u| within(**u, e, RIFLE_R)).map(|u| u.id).collect::<Vec<u32>>();
    let foes = of_kind(&obs.enemy_units, UnitKind::Infantry).filter(|e| !e.is_garrisoned());
    let Some(foe) = best(foes, |e| -(reach(e).len() as f32)) else { return Vec::new() };
    let ids = reach(foe);
    // One soldier is not worth an order.
    if ids.len() < 2 {
        return Vec::new();
    }
    mem.issue(obs, out, attack(obs, ids.clone(), foe.id));
    ids
}

/// Soldiers about to dig in beside a free house in reach of the enemy building go inside instead: there
/// they see and shoot further, and need no time to get their Bazookas ready.
fn take_houses(
    obs: &BotObservation<'_>, mem: &mut TacticalMemory, at: (f32, f32), known: bool, crew: &[ObservedUnit],
    dig: &mut Vec<u32>, out: &mut Vec<PlayerCommand>,
) {
    if !known {
        return;
    }
    let free = obs.civilian_buildings.iter().filter(|c| {
        c.hp > c.max_hp * 0.5 && (c.team == NEUTRAL_ID || c.team == obs.team_id) && within(*c, at, 30.0)
    });
    let mut orders: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for c in free {
        let slots = c.kind.garrison_capacity().min(HOUSE_CREW).saturating_sub(c.garrison_count);
        let near = crew.iter().filter(|u| dig.contains(&u.id) && within(*u, c, 9.0) && mem.since(obs, u.id) >= 40);
        let ids: Vec<u32> = near.take(slots as usize).map(|u| u.id).collect();
        dig.retain(|id| !ids.contains(id));
        if !ids.is_empty() {
            orders.insert(c.id, ids);
        }
    }
    for (building_id, unit_ids) in orders {
        let order = PlayerCommand::Garrison { player_id: obs.player_id, unit_ids, building_id, shift_queue: false };
        mem.issue(obs, out, order);
    }
}

/// Calls soldiers out of houses with nothing left to shoot at.
fn leave_houses(obs: &BotObservation<'_>, mem: &mut TacticalMemory, foot: &[ObservedUnit], out: &mut Vec<PlayerCommand>) {
    if base_raided(obs) || !obs.tick.is_multiple_of(5) {
        return;
    }
    let mine = |c: &&ObservedBuilding| foot.iter().any(|u| u.is_garrisoned() && within(u, *c, 6.0));
    for c in obs.civilian_buildings.iter().filter(|c| c.team == obs.team_id && c.garrison_count > 0).filter(mine) {
        let busy = production(&obs.enemy_buildings).any(|b| within(b, c, 33.0))
            || enemy_fighters(obs).any(|e| within(e, c, 33.0));
        let ids: Vec<u32> = foot.iter().filter(|u| u.is_garrisoned() && within(*u, c, 6.0)).map(|u| u.id).collect();
        if !busy && ids.iter().all(|id| mem.since(obs, *id) >= 160) {
            mem.last_order_tick.extend(ids.into_iter().map(|id| (id, obs.tick)));
            out.push(PlayerCommand::Ungarrison { player_id: obs.player_id, building_id: c.id });
        }
    }
}
