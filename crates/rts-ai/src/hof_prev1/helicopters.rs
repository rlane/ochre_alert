//! Helicopters: rocket enemy Tanks, which cannot shoot back, from wherever few Bazookas reach.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};
use rts_sim::vars::defaults;

use super::geom::*;
use super::memory::TacticalMemory;
use super::orders::move_to;
use crate::observe::{BotObservation, ObservedUnit};

/// Rockets reach 30 tiles.
const STRIKE_R: f32 = 27.0;
/// Bazookas reach 31 tiles; a little more for soldiers who walk.
const FLAK_R: f32 = 34.0;
/// A soldier seen this many ticks ago still counts as a threat.
const FLAK_MEMORY: u32 = 500;
/// The chin gun reaches 24.
const GUN_R: f32 = 19.0;

/// Remembered enemy Infantry in Bazooka reach of `p`.
fn flak(obs: &BotObservation<'_>, mem: &TacticalMemory, p: (f32, f32)) -> usize {
    let soldiers = mem.enemy_seen.values().filter(|s| s.kind == UnitKind::Infantry);
    soldiers.filter(|s| obs.tick.saturating_sub(s.tick) <= FLAK_MEMORY && within(*s, p, FLAK_R)).count()
}

/// The safest spot from which to hit an Engineer, a Tank or production, if one is safe enough for
/// `n` Helicopters. With nothing in view, a pair looks for the enemy base.
fn pick_strike(obs: &BotObservation<'_>, mem: &TacticalMemory, from: (f32, f32), n: usize) -> Option<(f32, f32)> {
    let units = obs.enemy_units.iter().filter_map(|e| match e.kind {
        UnitKind::Engineer => Some((e.pos(), GUN_R, 0.0)),
        UnitKind::Tank => Some((e.pos(), STRIKE_R, e.hp * 0.04)),
        UnitKind::Helicopter => Some((e.pos(), STRIKE_R, 0.0)),
        _ => None,
    });
    let buildings = production(&obs.enemy_buildings).map(|b| (b.pos(), STRIKE_R, 30.0 + hp_frac(b) * 30.0));
    let foe = mirrored_home(obs, mem.home(obs));
    let base = mem.remembered_enemy_buildings.first().copied().unwrap_or(foe);
    let search = (n >= 2).then_some((base, STRIKE_R, 200.0));
    let spots = units.chain(buildings).chain(search).flat_map(|(at, r, cost)| {
        (0..16).map(move |i| {
            let a = i as f32 * std::f32::consts::TAU / 16.0;
            let p = clamp_map(obs, (at.0 + a.cos() * r, at.1 + a.sin() * r), 4.0);
            // The way there counts as well.
            let leg = |f: f32| flak(obs, mem, (from.0 + (p.0 - from.0) * f, from.1 + (p.1 - from.1) * f));
            let danger = leg(0.4).max(leg(0.7)).max(leg(1.0));
            (danger, dist(p, from) + danger as f32 * 25.0 + cost, p)
        })
    });
    best(spots.filter(|s| s.0 <= if n >= 3 { n / 2 } else { 0 }), |s| s.1).map(|s| s.2)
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
    let post = army.unwrap_or(mem.home(obs));
    let goal = pick_strike(obs, mem, from, ready.len()).unwrap_or(post);
    // In the air above the army they also see further than its Tanks. Small corrections only cost aim.
    ready.retain(|h| mem.since(obs, h.id) >= 24 && !within(h, goal, 6.0));
    if !ready.is_empty() {
        mem.issue(obs, out, move_to(obs, ready.iter().map(|h| h.id).collect(), goal));
    }
}
