//! Infantry micro: dig in, garrison houses, focus fire, screen the Tanks.

use std::collections::BTreeMap;

use rts_sim::types::{PlayerCommand, UnitKind, NEUTRAL_ID};
use rts_sim::vars::DefaultStats;

use super::geom::*;
use super::memory::TacticalMemory;
use super::rush::guard_post;
use super::orders::{attack, formation, fortify, group_move, move_to};
use super::targets::{drop_settled, pick_ground_combat_target};
use crate::observe::{BotObservation, ObservedUnit};

/// Infantry dig in once armor or air comes within Bazooka reach.
const DIG_IN_R: f32 = 29.0;
/// Infantry lead: they see 27 tiles, so this spots targets for the 48-tile cannons.
const SCREEN_LEAD: f32 = 14.0;
const GARRISON_R: f32 = 18.0;
const SPACING: f32 = 2.8;

/// Orders collected per group, so that each group costs one command.
#[derive(Default)]
struct Groups {
    attack: Vec<u32>,
    staging: Vec<u32>,
    fortify: Vec<u32>,
    plant: Vec<u32>,
    garrison: BTreeMap<u32, Vec<u32>>,
    focus: BTreeMap<u32, Vec<u32>>,
}

pub fn micro_infantry(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let player_id = obs.player_id;
    // A launching wave takes the garrisoned Infantry along (they never leave on their own).
    if obs.ally_units.is_empty() && mem.no_garrison_until == obs.tick + 600 {
        for c in obs.civilian_buildings.iter().filter(|c| c.team == obs.team_id && c.garrison_count > 0) {
            out.push(PlayerCommand::Ungarrison { player_id, building_id: c.id });
        }
    }
    let infantry: Vec<ObservedUnit> = of_kind(&obs.my_units, UnitKind::Infantry)
        .filter(|u| !u.is_garrisoned() && !mem.is_detached(u.id))
        .copied()
        .collect();
    if infantry.is_empty() {
        return;
    }

    let mut groups = assign(obs, mem, &infantry, out);
    if !groups.plant.is_empty() {
        mem.issue(obs, out, PlayerCommand::Stop { player_id, unit_ids: groups.plant });
    }
    if !groups.fortify.is_empty() {
        // Not stamped: digging in does not delay the next order.
        out.push(fortify(obs, groups.fortify));
    }
    for (building_id, unit_ids) in groups.garrison {
        let order = PlayerCommand::Garrison { player_id, unit_ids, building_id, shift_queue: false };
        mem.issue(obs, out, order);
    }
    for (target, ids) in groups.focus {
        mem.issue(obs, out, attack(obs, ids, target));
    }

    let home = mem.home(obs);
    if !groups.attack.is_empty() {
        screen_armor(obs, mem, &mut groups.attack, out);
    }
    let objective = pick_ground_combat_target(obs, mem, false, true);
    if obs.enemy_units.is_empty() {
        // Already at the objective with nothing in sight: no further order.
        groups.attack.retain(|id| infantry.iter().any(|u| u.id == *id && d2(u, objective) > 7.0 * 7.0));
    }
    if !groups.attack.is_empty() {
        mem.last_inf_group_cmd_tick = obs.tick;
        // Fan out against visible enemies: fewer splash losses, clear lines of fire.
        let order = if groups.attack.len() >= 3 && !obs.enemy_units.is_empty() {
            let c = group_centroid(&infantry, &groups.attack, home);
            let (dx, dz) = (objective.0 - c.0, objective.1 - c.1);
            let d = dist(objective, c).max(1.0);
            let at = if d > 13.0 && d < 36.0 {
                let p = clamp_map(obs, along(objective, (dx, dz), d, -11.5), 5.0);
                passable(obs, UnitKind::Infantry, p, 6)
            } else {
                objective
            };
            formation(obs, groups.attack, at, dz.atan2(dx), SPACING)
        } else {
            move_to(obs, groups.attack, objective)
        };
        mem.issue(obs, out, order);
    }

    let mut stage = pick_ground_combat_target(obs, mem, false, false);
    if mem.rush.active(obs.tick) {
        // One line that holds, instead of soldiers who run at the crowd one by one.
        stage = guard_post(obs, mem);
    } else if stage == mem.staging_point(obs) {
        stage = screen_post(obs, mem);
    }
    drop_settled(obs, &mut mem.last_inf_group_cmd_tick, &mut groups.staging, stage, 9.0);
    if !groups.staging.is_empty() {
        let facing = (stage.1 - home.1).atan2(stage.0 - home.0);
        let order = if obs.enemy_units.is_empty() {
            group_move(obs, groups.staging, stage, facing, SPACING)
        } else {
            move_to(obs, groups.staging, stage)
        };
        mem.issue(obs, out, order);
    }
}

/// Where waiting Infantry stand: ahead of a gun line at the midfield, whose shells and incoming
/// fire they would share otherwise, else with the army.
fn screen_post(obs: &BotObservation<'_>, mem: &TacticalMemory) -> (f32, f32) {
    let stage = mem.staging_point(obs);
    if !mem.creeping {
        return stage;
    }
    let foe = mirrored_home(obs, mem.home(obs));
    let p = along(stage, (foe.0 - stage.0, foe.1 - stage.1), dist(foe, stage).max(1.0), SCREEN_LEAD);
    passable(obs, UnitKind::Infantry, clamp_map(obs, p, 6.0), 8)
}

/// Friendly Tanks within `r` tiles of `p`.
fn tanks_near(obs: &BotObservation<'_>, p: impl Pos, r: f32) -> usize {
    let p = p.pos();
    friends(obs).filter(|a| a.kind == UnitKind::Tank && within(a, p, r)).count()
}

/// Decides what each soldier does. Rules are ordered by urgency; the first match wins.
fn assign(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    infantry: &[ObservedUnit],
    out: &mut Vec<PlayerCommand>,
) -> Groups {
    let mut groups = Groups::default();
    let mut free_slots: BTreeMap<u32, u8> = obs
        .civilian_buildings
        .iter()
        .filter(|c| c.hp > c.max_hp * 0.35 && (c.team == NEUTRAL_ID || c.team == obs.team_id))
        .map(|c| (c.id, c.kind.garrison_capacity().saturating_sub(c.garrison_count).min(3)))
        .collect();
    // Everyone digs in: one shell kills a standing soldier.
    let max_fortified = infantry.len().min(16);
    let mut fortified = infantry.iter().filter(|u| u.is_fortified() || u.is_fortifying()).count();

    for inf in infantry {
        if stays_dug_in(obs, mem, inf) {
            continue;
        }
        if wants_to_dig(obs, mem, inf, fortified, max_fortified) {
            groups.fortify.push(inf.id);
            fortified += 1;
            continue;
        }
        // Plant and shoot: rifles are far more accurate standing still at close range.
        let in_close = obs.enemy_units.iter().any(|e| match e.kind {
            UnitKind::Infantry => !e.is_garrisoned() && within(inf, e, 8.5),
            UnitKind::Tank => within(inf, e, 10.5),
            _ => false,
        });
        if in_close {
            if inf.is_moving() {
                groups.plant.push(inf.id);
            }
            continue;
        }
        if enter_house(obs, mem, inf, &mut free_slots, &mut groups) || pick_shot(obs, mem, inf, &mut groups)
        {
            continue;
        }
        let since = mem.since(obs, inf.id);
        if let Some(eb) = blast_zone(obs, inf, 6.5) {
            if since >= 25 {
                let p = siege_arc_point(obs, eb, mem.home(obs), 11.5, true);
                mem.issue(obs, out, move_to(obs, vec![inf.id], p));
            }
            continue;
        }
        if (!inf.is_busy && since >= 45) || since >= 130 {
            let attacks = mem.is_attacker(inf.id);
            if attacks { &mut groups.attack } else { &mut groups.staging }.push(inf.id);
        }
    }
    groups
}

/// Dug-in units only leave to follow a wave or when stranded far from home; the next move order
/// packs them up by itself.
fn stays_dug_in(obs: &BotObservation<'_>, mem: &TacticalMemory, inf: &ObservedUnit) -> bool {
    if mem.rush.active(obs.tick) && !mem.is_attacker(inf.id) {
        let engaged = obs.enemy_units.iter().any(|e| within(inf, e, 20.0));
        return inf.is_fortifying() || (inf.is_fortified() && (engaged || within(inf, guard_post(obs, mem), 14.0)));
    }
    let away = || !within(inf, screen_post(obs, mem), 20.0);
    let leaves = || {
        mem.is_attacker(inf.id) || ((mem.forward || mem.creeping || !within(inf, mem.home(obs), 50.0)) && away())
    };
    let enemy_nearby = || obs.enemy_units.iter().any(|e| d2(inf, e) < 30.0 * 30.0);
    inf.is_fortifying() || (inf.is_fortified() && (enemy_nearby() || !leaves()))
}

/// Whether a soldier should dig in here: against armor or air in Bazooka reach, to screen Tanks,
/// or to guard the base.
fn wants_to_dig(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    inf: &ObservedUnit,
    fortified: usize,
    max_fortified: usize,
) -> bool {
    let is_attacker = mem.is_attacker(inf.id);
    let team = has_team(obs);
    let home = mem.home(obs);
    // Only fortified Infantry fire Bazookas. An advancing screen must keep up with its Tanks, so it
    // digs in late.
    let dig_r = if is_attacker { 15.0 } else { DIG_IN_R };
    let bazooka_target = obs.enemy_units.iter().any(|e| match e.kind {
        UnitKind::Tank => within(inf, e, dig_r),
        UnitKind::Helicopter => d2(inf, e) <= dig_r * dig_r,
        _ => false,
    });
    // Once the wave meets resistance with cannons in support, the screen digs in and spots while
    // the Tanks shell from outside return fire.
    let screen_hold = is_attacker
        && !team
        && enemy_fighters(obs).any(|e| within(inf, e, 23.0))
        && tanks_near(obs, inf, 42.0) >= 2;
    if bazooka_target || screen_hold {
        return true;
    }
    if is_attacker || fortified >= max_fortified {
        return false;
    }
    let nearest_enemy_d2 = nearest(obs.enemy_units.iter(), inf).map(|e| d2(inf, e));
    let frontline_hold = nearest_enemy_d2.is_some_and(|d| (9.0 * 9.0..=21.0 * 21.0).contains(&d))
        && enemy_fighters(obs).count() >= 3;
    let guard = d2(inf, home) > 12.0 * 12.0
        && ((within(inf, home, 42.0) && !mem.forward && !mem.creeping) || within(inf, screen_post(obs, mem), 16.0))
        && !inf.is_moving();
    let guard = if mem.rush.active(obs.tick) { within(inf, guard_post(obs, mem), 10.0) } else { guard };
    frontline_hold || guard
}

/// Sends an idle reserve soldier into a free house near home. Returns whether it goes.
fn enter_house(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    inf: &ObservedUnit,
    free_slots: &mut BTreeMap<u32, u8>,
    groups: &mut Groups,
) -> bool {
    let idle = !inf.is_busy || !inf.is_moving();
    let may_enter = !mem.creeping && !mem.is_attacker(inf.id) && obs.tick >= mem.no_garrison_until;
    if !may_enter || !idle || mem.since(obs, inf.id) < 160 {
        return false;
    }
    let home = mem.home(obs);
    let post = mem.rush.active(obs.tick).then(|| guard_post(obs, mem));
    let houses = obs.civilian_buildings.iter().filter(|c| {
        free_slots.get(&c.id).is_some_and(|s| *s > 0) && within(c, home, 40.0) && within(inf, c, GARRISON_R)
            && post.is_none_or(|p| within(c, p, 13.0))
    });
    let Some(civ) = nearest(houses, inf) else { return false };
    free_slots.entry(civ.id).and_modify(|s| *s -= 1);
    groups.garrison.entry(civ.id).or_default().push(inf.id);
    true
}

/// Picks a target worth an explicit attack order: the weakest close Helicopter, or (attackers)
/// production that no friendly Tank shells, since we would stand in its splash and line of fire.
fn pick_shot(obs: &BotObservation<'_>, mem: &TacticalMemory, inf: &ObservedUnit, groups: &mut Groups) -> bool {
    let since = mem.since(obs, inf.id);
    let helis = of_kind(&obs.enemy_units, UnitKind::Helicopter).filter(|e| within(inf, e, 26.0));
    if let Some(heli) = best(helis, |e| e.hp + dist(inf, e) * 4.0) {
        if (!inf.is_busy && since >= 25) || since >= 65 {
            groups.focus.entry(heli.id).or_default().push(inf.id);
        }
        return true;
    }
    if !mem.is_attacker(inf.id) || obs.enemy_units.iter().any(|e| d2(inf, e) <= 18.0 * 18.0) {
        return false;
    }
    let unsieged = production(&obs.enemy_buildings)
        .filter(|b| within(inf, b, 48.0) && tanks_near(obs, *b, 28.0) == 0);
    let Some(eb) = nearest(unsieged, inf) else { return false };
    if (!inf.is_busy && since >= 40) || since >= 85 {
        groups.focus.entry(eb.id).or_default().push(inf.id);
    }
    true
}

/// With armor in the wave, Infantry hold a short way in front of the Tanks and let the cannons
/// out-range the enemy instead of charging a dug-in line. Takes over `group` if it applies.
fn screen_armor(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    group: &mut Vec<u32>,
    out: &mut Vec<PlayerCommand>,
) {
    let armor = || of_kind(&obs.my_units, UnitKind::Tank).filter(|u| mem.is_attacker(u.id));
    if armor().count() < 2 {
        return;
    }
    let Some(a) = centroid(armor()) else { return };
    let Some(foe) = nearest(enemy_fighters(obs).filter(|e| !e.kind.is_air()), a) else { return };
    let d = dist(foe, a);
    if d >= 48.0 {
        return;
    }
    let step = SCREEN_LEAD.min(d * 0.5) / d.max(1.0);
    let (dx, dz) = (foe.x - a.0, foe.z - a.1);
    let at = passable(obs, UnitKind::Infantry, (a.0 + dx * step, a.1 + dz * step), 6);
    let order = formation(obs, std::mem::take(group), at, dz.atan2(dx), SPACING);
    mem.issue(obs, out, order);
}
