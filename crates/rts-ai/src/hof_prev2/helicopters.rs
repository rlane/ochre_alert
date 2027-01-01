//! Helicopters: rocket enemy Tanks, which cannot shoot back, from wherever few Bazookas reach.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};
use rts_sim::vars::defaults;

use super::geom::*;
use super::memory::TacticalMemory;
use super::orders::move_to;
use super::plans::Playbook;
use super::siege::GUARDED;
use crate::observe::{BotObservation, ObservedUnit};

/// Rockets reach 30 tiles.
const STRIKE_R: f32 = 27.0;
/// Bazookas reach 31 tiles; a little more for soldiers who walk.
const FLAK_R: f32 = 34.0;
/// A soldier seen this many ticks ago still counts as a threat.
const FLAK_MEMORY: u32 = 500;
/// The same for the airstrike plan, which keeps coming back to the same guarded base.
const RAID_MEMORY: u32 = 1200;
/// The chin gun reaches 24.
const GUN_R: f32 = 19.0;

/// Remembered enemy Infantry in Bazooka reach of `p`.
fn flak(obs: &BotObservation<'_>, mem: &TacticalMemory, p: (f32, f32)) -> usize {
    let memory = if mem.playbook == Playbook::Airstrike { RAID_MEMORY } else { FLAK_MEMORY };
    let soldiers = mem.enemy_seen.values().filter(|s| s.kind == UnitKind::Infantry);
    // Once a base is known to be full of soldiers, those out of sight count as well.
    let foe = mirrored_home(obs, mem.home(obs));
    let base = mem.remembered_enemy_buildings.first().copied().unwrap_or(foe);
    let unseen = if mem.siege.guarded && within(p, base, FLAK_R) { GUARDED } else { 0 };
    let seen = soldiers.filter(|s| obs.tick.saturating_sub(s.tick) <= memory && within(*s, p, FLAK_R)).count();
    seen.max(unseen)
}

/// Whether a lone flyer stops buying Helicopters: against a larger fleet each new one dies alone, and its
/// price is better spent on Bazookas and Tanks.
pub fn grounded(obs: &BotObservation<'_>, mem: &TacticalMemory) -> bool {
    let ours = of_kind(&obs.my_units, UnitKind::Helicopter).count();
    let theirs = mem.enemy_count_est(obs.tick, UnitKind::Helicopter);
    mem.playbook == Playbook::Airstrike && !has_team(obs) && theirs >= 2 && theirs > ours
}

/// Whether their Helicopters rule the air at `p`: rockets hit Helicopters as well, so ours meet them only
/// in numbers, or above Bazookas of ours.
fn outflown(obs: &BotObservation<'_>, mem: &TacticalMemory, p: (f32, f32), n: usize) -> bool {
    let recent = mem.enemy_seen.values().filter(|s| s.kind == UnitKind::Helicopter && obs.tick.saturating_sub(s.tick) <= 200);
    let theirs = recent.filter(|s| within(*s, p, 45.0)).count();
    let cover = of_kind(&obs.my_units, UnitKind::Infantry).filter(|u| within(*u, p, 24.0)).count();
    theirs > 0 && theirs * 2 > n + cover / 2
}

/// The safest spot from which to hit an Engineer, a Tank or production, if one is safe enough for
/// `n` Helicopters. With nothing in view, a pair looks for the enemy base.
fn pick_strike(obs: &BotObservation<'_>, mem: &TacticalMemory, from: (f32, f32), n: usize) -> Option<(f32, f32)> {
    let raids = mem.playbook == Playbook::Airstrike;
    let units = obs.enemy_units.iter().filter_map(|e| match e.kind {
        UnitKind::Engineer => Some((e.pos(), GUN_R, 0.0)),
        UnitKind::Tank => Some((e.pos(), STRIKE_R, e.hp * 0.04)),
        UnitKind::Helicopter => Some((e.pos(), STRIKE_R, 0.0)),
        UnitKind::Infantry => raids.then_some((e.pos(), GUN_R - 2.0, 20.0)),
    });
    let buildings = production(&obs.enemy_buildings).map(|b| (b.pos(), STRIKE_R, if raids { 0.0 } else { 30.0 } + hp_frac(b) * 30.0));
    let foe = mirrored_home(obs, mem.home(obs));
    let base = mem.remembered_enemy_buildings.first().copied().unwrap_or(foe);
    let search = (n >= 2).then_some((base, STRIKE_R, 200.0));
    let patrol = raids.then(|| patrol_spot(obs, mem)).flatten().map(|p| (p, GUN_R, 150.0));
    let spots = units.chain(buildings).chain(search).chain(patrol).flat_map(|(at, r, cost)| {
        (0..16).map(move |i| {
            let a = i as f32 * std::f32::consts::TAU / 16.0;
            let p = clamp_map(obs, (at.0 + a.cos() * r, at.1 + a.sin() * r), 4.0);
            // The way there counts as well.
            let leg = |f: f32| flak(obs, mem, (from.0 + (p.0 - from.0) * f, from.1 + (p.1 - from.1) * f));
            let danger = leg(0.4).max(leg(0.7)).max(leg(1.0));
            (danger, dist(p, from) + danger as f32 * 25.0 + cost, p)
        })
    });
    // Early on there are few soldiers, and a gun kills a lone one before its second rocket.
    let bold = if raids && !mem.siege.guarded { n } else if n >= 3 { n / 2 } else { 0 };
    // Soldiers of ours who are already there keep theirs busy.
    let crew = |p: (f32, f32)| obs.my_units.iter().filter(|u| mem.siege.crew.contains(&u.id) && within(*u, p, 45.0)).count();
    let spots = spots.filter(|s| !raids || !outflown(obs, mem, s.2, n));
    best(spots.filter(|s| s.0 <= bold || (raids && s.0 <= bold + crew(s.2))), |s| s.1).map(|s| s.2)
}

/// Derricks on the enemy half, seen or mirrored from ours, one after the other: Engineers come there.
fn patrol_spot(obs: &BotObservation<'_>, mem: &TacticalMemory) -> Option<(f32, f32)> {
    let home = mem.home(obs);
    let foe = mirrored_home(obs, home);
    let (w, h) = (obs.map_width as f32, obs.map_height as f32);
    let mut spots: Vec<(f32, f32)> = obs.oil_derricks.iter().flat_map(|d| [d.pos(), (w - d.x, h - d.z)]).collect();
    spots.retain(|p| d2(*p, foe) < d2(*p, home));
    spots.push(foe);
    spots.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    spots.dedup_by(|a, b| within(*a, *b, 6.0));
    (!spots.is_empty()).then(|| spots[(obs.tick / 300) as usize % spots.len()])
}

/// Sends empty or battered Helicopters to a Helipad and the others, as one group, at the enemy Tanks.
pub fn micro_helicopters(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let max_rockets = defaults().helicopter.max_rockets;
    let helis: Vec<ObservedUnit> = of_kind(&obs.my_units, UnitKind::Helicopter).copied().collect();
    mem.helis_built.extend(helis.iter().map(|h| h.id));
    if helis.is_empty() {
        return;
    }
    let pads = || {
        let own = obs.my_buildings.iter().chain(obs.ally_buildings.iter());
        own.filter(|b| b.kind == BuildingKind::Helipad && b.is_complete())
    };
    let mut ready: Vec<ObservedUnit> = Vec::new();
    for heli in &helis {
        let spent = heli.rocket_count == 0 || heli.hp < heli.max_hp * 0.6;
        let serviced = heli.rocket_count >= max_rockets && heli.hp > heli.max_hp * 0.9;
        if serviced {
            mem.reloading_helis.remove(&heli.id);
        }
        let ordered = mem.reloading_helis.contains(&heli.id);
        let pad = best(pads(), |p| dist(heli, p) + if p.is_reloading_heli() { 40.0 } else { 0.0 });
        let Some(pad) = pad.filter(|_| spent || ordered) else {
            ready.push(*heli);
            continue;
        };
        // Never interrupt one that is being serviced.
        if !ordered || (!heli.is_busy && mem.since(obs, heli.id) >= 100) {
            mem.reloading_helis.insert(heli.id);
            let (player_id, heli_ids, helipad_id) = (obs.player_id, vec![heli.id], pad.id);
            let order = PlayerCommand::HelipadReload { player_id, heli_ids, helipad_id, shift_queue: false };
            mem.issue(obs, out, order);
        }
    }
    let Some(from) = centroid(ready.iter()) else { return };
    let army = centroid(of_kind(&obs.my_units, UnitKind::Tank).filter(|t| !t.is_docked()));
    let crew = centroid(obs.my_units.iter().filter(|u| mem.siege.crew.contains(&u.id)));
    // Under their Helicopters the safest place is above our own Bazookas.
    let foot = || centroid(of_kind(&obs.my_units, UnitKind::Infantry).filter(|u| within(*u, mem.home(obs), 60.0)));
    let hunted = mem.playbook == Playbook::Airstrike && mem.enemy_count_est(obs.tick, UnitKind::Helicopter) > 0;
    let post = if hunted { crew.or_else(foot).or(army) } else { crew.or(army) }.unwrap_or(mem.home(obs));
    let goal = pick_strike(obs, mem, from, ready.len()).unwrap_or(post);
    // In the air above the army they also see further than its Tanks. Small corrections only cost aim.
    ready.retain(|h| mem.since(obs, h.id) >= 24 && !within(h, goal, 6.0));
    if !ready.is_empty() {
        mem.issue(obs, out, move_to(obs, ready.iter().map(|h| h.id).collect(), goal));
    }
}
