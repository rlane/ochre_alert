//! Building order and production of the `siege` and `airstrike` plans until their Factory stands.
//! From then on `planner.rs` takes over, with a larger Infantry share for the siege.

use std::collections::BTreeSet;

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};
use rts_sim::vars::DefaultStats;

use super::geom::*;
use super::helicopters::grounded;
use super::memory::TacticalMemory;
use super::plans::Playbook;
use super::siege::CREW;
use crate::observe::BotObservation;

/// Helicopters that take off before the Barracks is paid for.
const FIRST_FLIGHT: usize = 1;
/// Soldiers of the airstrike plan that follow the Helicopters before anything else is built.
const LANDING: usize = 14;
/// Soldiers of a lone player before it saves for the Helipad.
const PAD_GUARD: usize = 6;
/// Infantry that guard the base once the first attack has failed: the Factory cannot wait then.
const GUARD: usize = 6;
/// Helicopters are ordered up to this many, and one more for every five soldiers.
const FLIGHT: usize = 2;
/// Helicopters of a lone player that take off before it saves for the Factory, against a crowd on foot.
const SOLO_FLIGHT: usize = 3;
/// The same against anybody else, who has Tanks soon.
const FAST_FLIGHT: usize = 1;
/// From this tick on enemies in our half are an ordinary attack, and saving for the Factory goes on.
const RUSH_OVER: u32 = 6000;
/// Soldiers of a lone player that are enough to save for the Factory.
const SOLO_GUARD: usize = 8;

/// Whether this player opens with the Helipad. In teams every other one does; the rest march.
pub fn flies(obs: &BotObservation<'_>) -> bool {
    let allies = obs.ally_units.iter().map(|u| u.owner).chain(obs.ally_buildings.iter().map(|b| b.owner));
    let before: BTreeSet<u8> = allies.filter(|a| *a < obs.player_id).collect();
    before.len().is_multiple_of(2)
}

fn count(obs: &BotObservation<'_>, kind: BuildingKind) -> usize {
    obs.my_buildings.iter().filter(|b| b.kind == kind).count()
}

/// The next building of an opening. Only asked while there is no Factory.
pub fn next_building(obs: &BotObservation<'_>, mem: &TacticalMemory) -> Option<BuildingKind> {
    use BuildingKind::{Barracks, Factory, Helipad};
    let infantry = of_kind(&obs.my_units, UnitKind::Infantry).count();
    match mem.playbook {
        Playbook::Gunline => None,
        Playbook::Siege if count(obs, Barracks) == 0 => Some(Barracks),
        Playbook::Siege => (infantry >= if mem.siege.repelled { GUARD } else { CREW }).then_some(Factory),
        Playbook::Airstrike => {
            let (pads, barracks) = (count(obs, Helipad), count(obs, Barracks));
            let crowd = mem.rush.active(obs.tick) && obs.tick < RUSH_OVER;
            // In teams the partner of a flyer brings the Tanks.
            let grounds = has_team(obs) && !flies(obs);
            if pads == 0 && flies(obs) && has_team(obs) {
                Some(Helipad)
            } else if barracks == 0 {
                (!flies(obs) || !has_team(obs) || mem.siege.guarded || mem.helis_built.len() >= FIRST_FLIGHT).then_some(Barracks)
            } else if mem.siege.flood {
                (infantry >= if mem.siege.repelled { GUARD } else { CREW }).then_some(Factory)
            } else if crowd && infantry < mem.guards_wanted(obs) {
                None
            } else if pads == 0 && !has_team(obs) {
                // A lone flyer needs somebody to guard the pad first.
                (infantry >= PAD_GUARD).then_some(Helipad)
            } else if !has_team(obs) && !mem.siege.repelled && mem.helis_built.len() < if crowd { SOLO_FLIGHT } else { FAST_FLIGHT } {
                None
            } else if infantry < if mem.siege.repelled { GUARD } else if grounds || (crowd && !mem.siege.guarded) { LANDING } else if crowd { GUARD } else { SOLO_GUARD } {
                None
            } else {
                Some(if pads == 0 && !mem.siege.repelled && !grounds { Helipad } else { Factory })
            }
        }
    }
}

/// Queues Engineers, Infantry and Helicopters. `eng_due` tells whether another Engineer may be
/// ordered now; returns whether one was.
pub fn queue_opening(
    obs: &BotObservation<'_>, mem: &TacticalMemory, mut credits: f32, eng_due: bool, out: &mut Vec<PlayerCommand>,
) -> bool {
    let mut ordered = false;
    let engineers = of_kind(&obs.my_units, UnitKind::Engineer).count();
    let infantry = of_kind(&obs.my_units, UnitKind::Infantry).count();
    let crews = if has_team(obs) { 2 } else { 3 };
    let mut supply = (obs.economy.unit_cap as usize).saturating_sub(obs.effective_supply_used());
    for b in obs.my_buildings.iter().filter(|b| b.is_complete() && b.kind == BuildingKind::Barracks) {
        if engineers < crews && eng_due && !ordered && b.queue_len < 2 && credits >= 100.0 && supply >= 1 {
            out.push(PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: UnitKind::Engineer });
            credits -= 100.0;
            supply -= 1;
            ordered = true;
        }
    }
    // What is left after the next building may go into units. An attack on the base comes first.
    let raided = super::waves::base_raided(obs);
    let saving = next_building(obs, mem).map_or(0.0, |k| k.credit_cost() as f32);
    let mut spare = if raided { credits } else { credits - saving };
    let helis = of_kind(&obs.my_units, UnitKind::Helicopter).count();
    // Behind enough guards, soldiers do not eat up the price of a waiting Helicopter.
    let idle_pad = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad && b.is_complete() && b.queue_len == 0);
    let guarded = !raided && infantry >= PAD_GUARD.max(if mem.rush.active(obs.tick) { mem.guards_wanted(obs) } else { 0 });
    let grounded = grounded(obs, mem);
    let flight = if idle_pad && !grounded && guarded && !has_team(obs) && helis < FLIGHT + infantry / 5 {
        UnitKind::Helicopter.credit_cost() as f32
    } else {
        0.0
    };
    for b in obs.my_buildings.iter().filter(|b| b.is_complete()) {
        let (kind, most) = match b.kind {
            BuildingKind::Helipad if grounded => continue,
            BuildingKind::Helipad if helis < FLIGHT + infantry / 5 => (UnitKind::Helicopter, 1),
            BuildingKind::Barracks => (UnitKind::Infantry, 2),
            _ => continue,
        };
        let (cost, room) = (kind.credit_cost() as f32, kind.supply_cost() as usize);
        let kept = if kind == UnitKind::Infantry { flight } else { 0.0 };
        if b.queue_len < most && spare >= cost + kept && supply >= room {
            out.push(PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind });
            spare -= cost;
            supply -= room;
        }
    }
    ordered
}
