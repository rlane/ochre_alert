//! Tank micro: rotate, crush, kite, focus fire, siege, and move the armored group.

use std::collections::BTreeMap;

use rts_sim::types::{PlayerCommand, UnitKind};

use super::geom::*;
use super::flank::{ally_lags, update_pincer, wing_point};
use super::guns::storm_guns;
use super::memory::TacticalMemory;
use super::plans::Playbook;
use super::orders::{attack, formation, group_move, move_to};
use super::targets::{drop_settled, pick_ground_combat_target, TANK_STANDOFF};
use super::waves::ally_attacks;
use crate::observe::{BotObservation, ObservedUnit};

/// Tank cannons reach 48 tiles; leave a little slack for target movement.
const FOCUS_R: f32 = 47.0;
/// Damage of one cannon shell.
const SHELL_HP: f32 = 98.0;
/// Fortified Bazookas reach 31 tiles.
const KITE_R: f32 = 33.0;
const CRUSH_R: f32 = 14.5;
const SPACING: f32 = 4.2;
/// The same for a team's army that waits at home: barrages with 8 tiles of splash killed four parked Tanks each.
const CAMP_SPACING: f32 = 8.0;

/// Orders collected per group, so that each group costs one command.
#[derive(Default)]
struct Groups {
    attackers: Vec<u32>,
    staging: Vec<u32>,
    beaten: Vec<u32>,
    fire: BTreeMap<u32, Vec<u32>>,
    /// Damage already pledged to each target by the platoon.
    pledged: BTreeMap<u32, f32>,
    /// Tanks backing off from Bazookas leave together on one order.
    kiters: Vec<u32>,
    kite_dir: (f32, f32),
}

/// Gives every Tank its job and sends one order per group.
pub fn micro_tanks(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let tanks: Vec<ObservedUnit> = of_kind(&obs.my_units, UnitKind::Tank).copied().collect();
    if tanks.is_empty() {
        return;
    }
    let mut groups = Groups::default();
    update_pincer(obs, mem, &tanks);
    let storming = storm_guns(obs, mem, &tanks, out);
    // Rules are ordered by urgency; the first match wins.
    for tank in tanks.iter().filter(|t| !storming.contains(&t.id)) {
        // A beaten wave leaves as one body: whoever stays to duel is shot by the whole enemy army.
        if mem.falls_back(obs, tank) {
            if mem.since(obs, tank.id) >= 60 || !tank.is_moving() {
                groups.beaten.push(tank.id);
            }
            continue;
        }
        let armor_near = of_kind(&obs.enemy_units, UnitKind::Tank).any(|e| within(tank, e, 50.0));
        if evade(obs, mem, &tanks, tank, &mut groups, out)
            || duel(obs, mem, &tanks, tank, armor_near, &mut groups)
            || shell_buildings(obs, mem, tank, armor_near, &mut groups)
        {
            continue;
        }
        // A Tank parked at good range keeps firing: standing still triples its accuracy.
        let in_sweet_spot = obs.enemy_units.iter().any(|e| {
            !(e.kind.is_air() || e.is_fortified() || e.is_garrisoned())
                && (18.0 * 18.0..=47.0 * 47.0).contains(&d2(tank, e))
        });
        if in_sweet_spot && !tank.is_moving() {
            continue;
        }
        let since = mem.since(obs, tank.id);
        if (!tank.is_busy && since >= 45) || since >= 130 {
            let attacks = mem.is_attacker(tank.id);
            if attacks { &mut groups.attackers } else { &mut groups.staging }.push(tank.id);
        }
    }
    send_groups(obs, mem, &tanks, groups, out);
}

/// Moves that save or reposition a Tank: rotate, crush, kite, leave a blast zone. Returns whether
/// one applies.
fn evade(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    tanks: &[ObservedUnit],
    tank: &ObservedUnit,
    groups: &mut Groups,
    out: &mut Vec<PlayerCommand>,
) -> bool {
    let home = mem.home(obs);
    let since = mem.since(obs, tank.id);
    if tank.hp < 220.0 && since >= 14 {
        if let Some(p) = rotate_out(obs, tanks, tank) {
            mem.issue(obs, out, move_to(obs, vec![tank.id], p));
            return true;
        }
    }
    if let Some(victim) = crush_victim(obs, tank) {
        if since >= 16 {
            mem.issue(obs, out, move_to(obs, vec![tank.id], crush_point(obs, tank, victim)));
        }
        return true;
    }
    if let Some(away) = kite(obs, tank, home) {
        if since >= 40 {
            groups.kiters.push(tank.id);
            groups.kite_dir.0 += away.0;
            groups.kite_dir.1 += away.1;
        }
        return true;
    }
    let Some(eb) = blast_zone(obs, tank, 6.0) else { return false };
    if since >= 20 {
        let p = siege_arc_point(obs, eb, home, TANK_STANDOFF, false);
        mem.issue(obs, out, move_to(obs, vec![tank.id], p));
    }
    true
}

/// Assigns the platoon's focus target. Returns whether there is one.
fn duel(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    tanks: &[ObservedUnit],
    tank: &ObservedUnit,
    armor_near: bool,
    groups: &mut Groups,
) -> bool {
    let Some(target) = pick_focus(obs, tanks, tank, &groups.pledged, armor_near) else { return false };
    *groups.pledged.entry(target.id).or_insert(0.0) += SHELL_HP;
    let d = dist(tank, target);
    // Already parked with the right target as the nearest one: stationary auto-fire is more
    // accurate than the walk-in an attack order would trigger.
    let nearest_is_target =
        !obs.enemy_units.iter().any(|o| o.id != target.id && !o.kind.is_air() && within(o, tank, d));
    if !tank.is_moving() && !tank.is_busy && d < 47.0 && nearest_is_target {
        return true;
    }
    let since = mem.since(obs, tank.id);
    let retarget = mem.tank_targets.get(&tank.id) != Some(&target.id);
    if (retarget && since >= 12) || since >= 70 {
        groups.fire.entry(target.id).or_default().push(tank.id);
        mem.tank_targets.insert(tank.id, target.id);
    }
    true
}

/// Sieges production from standoff while nothing threatens us (or to finish it off), then houses
/// the enemy shoots from. Returns whether there is a building to shell.
fn shell_buildings(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    tank: &ObservedUnit,
    armor_near: bool,
    groups: &mut Groups,
) -> bool {
    let since = mem.since(obs, tank.id);
    let safe = !armor_near
        && !of_kind(&obs.enemy_units, UnitKind::Infantry)
            .any(|e| !e.is_garrisoned() && within(tank, e, 24.0));
    let siege = production(&obs.enemy_buildings).filter(|b| {
        let guarded = || of_kind(&obs.enemy_units, UnitKind::Tank).any(|e| within(e, b, 18.0));
        (mem.is_attacker(tank.id) || within(tank, b, 46.0))
            && (b.hp < b.max_hp * 0.45 || (safe && !guarded()))
    });
    if let Some(b) = best(siege, |b| dist(tank, b) + hp_frac(b) * 30.0) {
        if (!tank.is_busy && since >= 40) || since >= 85 {
            groups.fire.entry(b.id).or_default().push(tank.id);
        }
        return true;
    }
    let houses = obs.civilian_buildings.iter().filter(|c| {
        safe && c.team != obs.team_id
            && mem.contested_civ_buildings.contains_key(&c.id)
            && within(tank, c, 46.0)
    });
    let Some(c) = best(houses, |c| dist(tank, c) * 0.65 + hp_frac(c) * 45.0) else { return false };
    if (!tank.is_busy && since >= 35) || since >= 65 {
        groups.fire.entry(c.id).or_default().push(tank.id);
    }
    true
}

/// Emits the collected group orders: kite, fire, advance, stage.
fn send_groups(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    tanks: &[ObservedUnit],
    mut groups: Groups,
    out: &mut Vec<PlayerCommand>,
) {
    let home = mem.home(obs);
    if !groups.kiters.is_empty() {
        let c = group_centroid(tanks, &groups.kiters, home);
        let n = dist(groups.kite_dir, (0.0, 0.0)).max(0.5);
        let p = clamp_map(obs, along(c, groups.kite_dir, n, 12.0), 5.0);
        mem.issue(obs, out, move_to(obs, groups.kiters, passable(obs, UnitKind::Tank, p, 6)));
    }
    if !groups.beaten.is_empty() {
        mem.issue(obs, out, move_to(obs, groups.beaten, mem.staging_point(obs)));
    }
    for (target, ids) in groups.fire {
        mem.issue(obs, out, attack(obs, ids, target));
    }
    // A gathering wave: whoever has reached its post waits there.
    let mut gathering: Vec<((f32, f32), Vec<u32>)> = Vec::new();
    groups.attackers.retain(|id| {
        let Some(post) = mem.pincer_post(*id) else { return true };
        if tanks.iter().any(|t| t.id == *id && !within(t, post, 14.0)) {
            match gathering.iter_mut().find(|g| g.0 == post) {
                Some(g) => g.1.push(*id),
                None => gathering.push((post, vec![*id])),
            }
        }
        false
    });
    for (post, ids) in gathering {
        let target = pick_ground_combat_target(obs, mem, true, true);
        let facing = (target.1 - post.1).atan2(target.0 - post.0);
        mem.issue(obs, out, group_move(obs, ids, post, facing, SPACING));
    }
    if !groups.attackers.is_empty() {
        advance(obs, mem, tanks, groups.attackers, out);
    }
    let stage = pick_ground_combat_target(obs, mem, true, false);
    let waiting = tanks.iter().filter(|t| !mem.is_attacker(t.id)).count() as f32;
    let parked = has_team(obs) && mem.playbook == Playbook::Gunline;
    let camp = if parked { (waiting.sqrt() * CAMP_SPACING * 0.8).max(11.0) } else { 11.0 };
    drop_settled(obs, &mut mem.last_tank_group_cmd_tick, &mut groups.staging, stage, camp);
    if !groups.staging.is_empty() {
        let quiet = obs.enemy_units.is_empty() && obs.enemy_buildings.is_empty();
        let facing = (stage.1 - home.1).atan2(stage.0 - home.0);
        let order = if parked {
            group_move(obs, groups.staging, stage, facing, CAMP_SPACING)
        } else if quiet {
            group_move(obs, groups.staging, stage, facing, SPACING)
        } else {
            move_to(obs, groups.staging, stage)
        };
        mem.issue(obs, out, order);
    }
}

/// A battered Tank trades places with fresher armor: it backs straight away from everything that
/// can hit it and keeps shelling from the second row.
fn rotate_out(obs: &BotObservation<'_>, tanks: &[ObservedUnit], tank: &ObservedUnit) -> Option<(f32, f32)> {
    if !tanks.iter().any(|o| o.hp > tank.hp + 150.0 && within(o, tank, 20.0)) {
        return None;
    }
    let mut dir = (0.0_f32, 0.0_f32);
    for e in &obs.enemy_units {
        let reach = match e.kind {
            UnitKind::Tank => 21.0,
            UnitKind::Infantry => 15.0,
            _ => continue,
        };
        let d = dist(tank, e);
        if d < reach {
            dir.0 += (tank.x - e.x) / d.max(0.5);
            dir.1 += (tank.z - e.z) / d.max(0.5);
        }
    }
    let n = dist(dir, (0.0, 0.0));
    (n > 0.1).then(|| passable(obs, UnitKind::Tank, along(tank.pos(), dir, n, 7.0), 5))
}

/// Closest unfortified enemy on foot worth running over: loners only, since out-ranging Bazookas
/// beats driving into them, and never next to a building that our Tanks are shelling.
fn crush_victim<'a>(obs: &'a BotObservation<'_>, tank: &ObservedUnit) -> Option<&'a ObservedUnit> {
    if tank.hp < tank.max_hp * 0.50 {
        return None;
    }
    let victims = obs
        .enemy_units
        .iter()
        .filter(|e| matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer) && within(tank, e, CRUSH_R))
        .filter(|e| !e.is_fortified() && !e.is_garrisoned())
        .filter(|e| !e.is_fortifying() || within(tank, e, 8.5))
        .filter(|e| obs.terrain.is_terrain_passable(UnitKind::Tank, e.x, e.z))
        .filter(|e| {
            let squad = of_kind(&obs.enemy_units, UnitKind::Infantry)
                .filter(|o| !o.is_garrisoned() && within(o, e, 14.0));
            squad.count() < 2
        })
        .filter(|e| {
            let sieging = |b| friends(obs).filter(|a| a.kind == UnitKind::Tank && within(a, b, 26.0)).count();
            !production(&obs.enemy_buildings).any(|b| within(e, b, 5.5) && sieging(b.pos()) >= 2)
        });
    best(victims, |e| dist(tank, e) * if e.kind == UnitKind::Engineer { 0.78 } else { 1.0 })
}

/// A spot just past the victim, so the Tank does not stop short of it.
fn crush_point(obs: &BotObservation<'_>, tank: &ObservedUnit, victim: &ObservedUnit) -> (f32, f32) {
    let dir = (victim.x - tank.x, victim.z - tank.z);
    let d = dist(victim, tank).max(0.5);
    [2.5_f32, 1.4, 0.8]
        .into_iter()
        .map(|over| clamp_map(obs, along(victim.pos(), dir, d, over), 4.0))
        .find(|p| obs.terrain.is_terrain_passable(UnitKind::Tank, p.0, p.1))
        .unwrap_or(victim.pos())
}

/// Direction away from Bazookas that got too close, if the Tank should back off to where only its
/// cannon reaches.
fn kite(obs: &BotObservation<'_>, tank: &ObservedUnit, home: (f32, f32)) -> Option<(f32, f32)> {
    let near_base = within(tank, home, 34.0);
    // Bazookas reach 31 tiles but only from a planted shooter.
    let reach = |e: &ObservedUnit| if e.is_fortified() && !near_base { KITE_R } else { 17.0 };
    let close: Vec<&ObservedUnit> = of_kind(&obs.enemy_units, UnitKind::Infantry)
        .filter(|e| !e.is_garrisoned() && within(tank, e, reach(e)))
        .collect();
    let c = centroid(close.iter().copied())?;
    // Backing off in a Tank duel throws away the accuracy of a stationary gun.
    let duel = of_kind(&obs.enemy_units, UnitKind::Tank).any(|e| within(tank, e, 48.0));
    let should_kite = if duel {
        close.len() >= 4
    } else {
        close.len() >= 2 || close.iter().any(|e| e.is_fortified()) || tank.hp < tank.max_hp * 0.75
    };
    should_kite.then(|| (tank.x - c.0, tank.z - c.1))
}

/// Synchronized focus fire: pile onto the target that dies in the fewest volleys and spill over
/// once it is doomed. At most one Tank per Engineer, and only while no enemy armor shoots back.
fn pick_focus<'a>(
    obs: &'a BotObservation<'_>,
    tanks: &[ObservedUnit],
    tank: &ObservedUnit,
    pledged: &BTreeMap<u32, f32>,
    armor_near: bool,
) -> Option<&'a ObservedUnit> {
    let costs = obs.enemy_units.iter().filter_map(|e| {
        let d = dist(tank, e);
        let done = pledged.get(&e.id).copied().unwrap_or(0.0);
        let cost = match e.kind {
            UnitKind::Tank if d < FOCUS_R => {
                let guns = tanks.iter().filter(|t| within(t, e, FOCUS_R)).count().max(1) as f32;
                let doomed = if done >= e.hp { 20.0 } else { 0.0 };
                (e.hp / SHELL_HP).ceil() / guns * 4.0 + d * 0.12 + doomed
            }
            UnitKind::Engineer if d < 40.0 && !armor_near && done <= 0.0 => {
                d * 0.12 + if e.is_working() { 0.0 } else { 6.0 }
            }
            _ => return None,
        };
        Some((cost, e))
    });
    best(costs, |c| c.0).map(|c| c.1)
}

/// Where a strung-out column closes up before it reaches the enemy: Tanks that arrive one by one are
/// shelled one by one. Distant reinforcements are not waited for.
fn form_up(mem: &TacticalMemory, tanks: &[ObservedUnit], lead: (f32, f32), left: f32) -> Option<(f32, f32)> {
    let column = || tanks.iter().filter(|t| mem.is_attacker(t.id) && within(*t, lead, 60.0));
    let center = centroid(column())?;
    let strung_out = column().filter(|t| !within(*t, center, 17.0)).count() * 4 > column().count();
    (strung_out && (50.0..130.0).contains(&left)).then_some(center)
}

/// Moves the attacking group: wait for teammates and the Infantry screen while nothing is near,
/// spread out at cannon standoff once the enemy is in view.
fn advance(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    tanks: &[ObservedUnit],
    group: Vec<u32>,
    out: &mut Vec<PlayerCommand>,
) {
    let target = pick_ground_combat_target(obs, mem, true, true);
    let lead = group_centroid(tanks, &group, mem.home(obs));
    let contact = obs.enemy_units.iter().any(|e| within(e, lead, 50.0))
        || obs.enemy_buildings.iter().any(|b| within(b, lead, 30.0));
    let left = dist(lead, target);

    // Team waves split up on the way and close in from two sides, together.
    let wing = wing_point(obs, mem, target).filter(|_| !contact);
    let mut regroup = wing.filter(|w| (dist(lead, *w) > 14.0 && left > 60.0) || ally_lags(obs, target));
    if regroup.is_some() {
        mem.flanked = Some(obs.tick);
    }
    let allies = || of_kind(&obs.ally_units, UnitKind::Tank).filter(|u| !u.is_docked());
    if !contact && wing.is_none() && ally_attacks(obs, 280) && allies().count() >= 2 {
        // Whoever is ahead waits for the teammate's marching armor.
        regroup = centroid(allies()).and_then(|a| {
            let gap = dist(lead, a);
            let mid = ((lead.0 + a.0) * 0.5, (lead.1 + a.1) * 0.5);
            (left + 8.0 < dist(a, target) && gap > 18.0 && gap < 110.0).then_some(mid)
        });
    }
    let screen = || {
        of_kind(&obs.my_units, UnitKind::Infantry)
            .filter(|u| !u.is_garrisoned() && mem.is_attacker(u.id))
    };
    if !contact && regroup.is_none() && screen().count() >= 3 {
        // Leash: Tanks wait for the slower Infantry screen to catch up.
        regroup = centroid(screen()).filter(|s| {
            let inf_left = dist(*s, target);
            left + 6.0 < inf_left && inf_left - left < 70.0
        });
    }
    if !contact && regroup.is_none() {
        regroup = form_up(mem, tanks, lead, left);
    }

    let enemy_known =
        obs.enemy_units.iter().any(|e| !e.kind.is_air()) || mem.recent_contact(obs).is_some();
    let order = if let Some(p) = regroup {
        move_to(obs, group, passable(obs, UnitKind::Tank, p, 8))
    } else if enemy_known {
        let dir = (target.0 - lead.0, target.1 - lead.1);
        let d = left.max(1.0);
        let at = if d < 70.0 && d > TANK_STANDOFF {
            let p = clamp_map(obs, along(target, dir, d, -TANK_STANDOFF), 5.0);
            passable(obs, UnitKind::Tank, p, 8)
        } else {
            target
        };
        if group.len() >= 2 {
            formation(obs, group, at, dir.1.atan2(dir.0), SPACING)
        } else {
            move_to(obs, group, at)
        }
    } else {
        move_to(obs, group, target)
    };
    mem.last_tank_group_cmd_tick = obs.tick;
    mem.issue(obs, out, order);
}
