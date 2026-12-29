//! Infantry of the `siege` plan, and the landing force of `airstrike`. They gather in front of our base, march as one crowd, and dig trenches in
//! Bazooka reach of the enemy's buildings. Dug-in soldiers shrug off Tank shells. Once the defenders
//! are few, everybody storms what is left. Houses beside the trenches are taken as well.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{BuildingKind, FowState, PlayerCommand, UnitKind, NEUTRAL_ID};
use rts_sim::vars::DefaultStats;

use super::geom::*;
use super::helicopters::grounded;
use super::memory::TacticalMemory;
use super::openings::flies;
use super::orders::{attack, formation, fortify, group_move, move_to};
use super::plans::Playbook;
use super::targets::pick_exploration_target;
use super::waves::{ally_attacks, base_raided};
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

/// Infantry that the plan keeps alive before it pays for a Factory.
pub const CREW: usize = 22;
/// Soldiers of the first march, per player.
const FIRST_MARCH: usize = 13;
/// The same behind the Helicopters of the airstrike plan.
const LANDING_MARCH: usize = 9;
/// The same against a fleet, and until when one is an opening rather than a late addition.
const FLOOD_MARCH: usize = 18;
const FLOOD_UNTIL: u32 = 6000;
/// The same for reinforcements.
const NEXT_MARCH: usize = 7;
/// With fewer soldiers left at the front, the attack has failed.
const BEATEN: usize = 4;
/// Soldiers at the enemy base that make it a bad place to land, per enemy.
pub const GUARDED: usize = 5;
/// Trenches are dug this close to an enemy building. Bazookas reach 31 tiles.
const TRENCH_R: f32 = 28.5;
/// Enemy Tanks this close make everybody dig in at once.
const ARMOR_R: f32 = 33.0;
/// Soldiers of a second landing, and its strength per enemy.
const SECOND_LANDING: usize = 12;
const LANDING_EDGE: f32 = 1.5;
/// Rifles reach 16 tiles.
const RIFLE_R: f32 = 15.5;
/// Soldiers further ahead of the others than this wait for them.
const AHEAD: f32 = 12.0;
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
    /// The last march was beaten: no more of them, the Tanks have to do it.
    pub repelled: bool,
    /// A lone flyer met a fleet: everybody marches with Bazookas, and nobody flies.
    pub flood: bool,
    /// Many soldiers were seen at the enemy base.
    pub guarded: bool,
}

impl Siege {
    /// Whether soldiers on foot carry the attack, rather than Tanks.
    pub fn on_foot(&self, playbook: Playbook) -> bool {
        (playbook == Playbook::Siege || self.flood) && !self.repelled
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
    mem.siege.guarded |= theirs >= if has_team(obs) { 2 * GUARDED } else { GUARDED };
    let front = mem.siege.crew.len();
    mem.siege.repelled |= mem.siege.marches > 0 && front < BEATEN;
    // The airstrike lands behind its Helicopters, and never while a crowd is on its way to us.
    let covered = has_team(obs) || !mem.helis_built.is_empty();
    // Their early money went into Helicopters, so few soldiers and no Tanks guard their base.
    if !mem.siege.flood && grounded(obs, mem) && !has_complete(obs, BuildingKind::Factory) && obs.tick < FLOOD_UNTIL {
        mem.siege.flood = true;
        mem.siege.repelled = false;
        mem.siege.marches = 0;
    }
    if lands_again(obs, mem, &waiting) {
        mem.siege.crew.extend(waiting.iter().map(|u| u.id));
        mem.siege.marches += 1;
        mem.siege.marched = waiting.len();
        mem.siege.repelled = false;
    }
    let lands = mem.playbook == Playbook::Siege
        || mem.siege.flood
        || (covered && !mem.rush.active(obs.tick) && (has_team(obs) || !mem.siege.guarded));
    if !base_raided(obs) && !mem.siege.repelled && lands {
        let full = match mem.siege.marches {
            0 if mem.siege.flood => FLOOD_MARCH,
            0 if mem.playbook == Playbook::Siege || !flies(obs) => FIRST_MARCH,
            0 => LANDING_MARCH,
            _ => NEXT_MARCH,
        };
        // Whoever attacks trenches needs more soldiers than are in them.
        let full = full.max((theirs + theirs / 4).min(CREW).saturating_sub(front));
        let joins = has_team(obs) && ally_attacks(obs, 200) && waiting.len() * 3 >= full * 2;
        if waiting.len() >= full || joins {
            mem.siege.crew.extend(waiting.iter().map(|u| u.id));
            mem.siege.marches += 1;
            mem.siege.marched = waiting.len();
        } else {
            gather(obs, mem, &waiting, out);
        }
    }
    let crew: Vec<ObservedUnit> =
        foot.iter().filter(|u| !u.is_garrisoned() && mem.siege.crew.contains(&u.id)).copied().collect();
    leave_houses(obs, mem, &foot, out);
    if !crew.is_empty() {
        besiege(obs, mem, &crew, out);
    }
}

/// Whether the soldiers of a lone flyer who wait at home follow its Helicopters to an enemy whose army is
/// broken. Without that edge such marches were thrown back.
fn lands_again(obs: &BotObservation<'_>, mem: &TacticalMemory, waiting: &[ObservedUnit]) -> bool {
    if mem.playbook != Playbook::Airstrike || has_team(obs) || mem.siege.flood || mem.siege.crew.len() >= BEATEN {
        return false;
    }
    let helis = of_kind(&obs.my_units, UnitKind::Helicopter).count();
    let calm = !mem.rush.active(obs.tick) && !base_raided(obs) && mem.committed_attackers.is_empty();
    let foes = mem.enemy_power_est(obs.tick).max(mem.enemy_army_prior(obs));
    calm && helis >= 1 && waiting.len() >= SECOND_LANDING && waiting.len() as f32 + helis as f32 * 2.0 >= foes * LANDING_EDGE
}

/// Waits a short way in front of our base.
fn gather(obs: &BotObservation<'_>, mem: &mut TacticalMemory, waiting: &[ObservedUnit], out: &mut Vec<PlayerCommand>) {
    let home = mem.home(obs);
    let foe = mirrored_home(obs, home);
    let d = dist(home, foe).max(1.0);
    let at = passable(obs, UnitKind::Infantry, along(home, (foe.0 - home.0, foe.1 - home.1), d, d * 0.2), 10);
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
    let strong = crew.len() as f32 >= defence * if mem.siege.storm { 1.8 } else { 3.0 } + 4.0;
    mem.siege.storm = known && there >= 4 && strong;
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
