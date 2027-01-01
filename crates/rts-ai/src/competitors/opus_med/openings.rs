//! Building order and production of the `siege` and `airstrike` plans until their Factory stands.
//! From then on `planner.rs` takes over, with a larger Infantry share for the siege.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};
use rts_sim::vars::DefaultStats;

use super::geom::*;
use super::memory::TacticalMemory;
use super::planner::flies_first;
use super::plans::Playbook;
use super::siege::CREW;
use crate::observe::BotObservation;

/// Soldiers of the airstrike plan that march before the Factory is paid: enough to keep the enemy at home.
const VANGUARD: usize = 14;
/// Infantry that guard the base once the first attack has failed: the Factory cannot wait then.
const GUARD: usize = 6;
/// Soldiers from which on raiders no longer stop us from saving for the Factory. One Tank that kept coming back
/// once held it up for 20 minutes, with 118 soldiers at home.
const RAID_GUARD: usize = 16;
/// Soldiers of the siege plan before it pays for a Factory, and the tick from which on it does so anyway.
const CROWD: usize = 30;
const FACTORY_DUE: u32 = 4800;
/// Soldiers it keeps alive even then: losses are replaced before anything is saved.
const SIEGE_GUARD: usize = 18;
/// Set aside for the first Tanks of the airstrike plan while its Factory goes up.
const TANK_MONEY: f32 = 800.0;

fn count(obs: &BotObservation<'_>, kind: BuildingKind) -> usize {
    obs.my_buildings.iter().filter(|b| b.kind == kind).count()
}

/// The next building of an opening, until there is a Factory.
pub fn next_building(obs: &BotObservation<'_>, mem: &TacticalMemory) -> Option<BuildingKind> {
    if count(obs, BuildingKind::Factory) > 0 {
        return None;
    }
    let infantry = of_kind(&obs.my_units, UnitKind::Infantry).count();
    let crew = match mem.playbook {
        Playbook::Gunline => return None,
        _ if count(obs, BuildingKind::Barracks) == 0 => return Some(BuildingKind::Barracks),
        _ if mem.siege.repelled => GUARD,
        // In teams the partner of a flyer keeps the trenches manned.
        Playbook::Airstrike if flies_first(obs) => VANGUARD,
        Playbook::Airstrike => CREW,
        // A siege that is being won needs every soldier now. The Factory can wait.
        _ if mem.siege.winning && !has_team(obs) => return None,
        _ if obs.tick >= FACTORY_DUE => if has_team(obs) { GUARD } else { SIEGE_GUARD },
        _ => CROWD,
    };
    (infantry >= crew).then_some(BuildingKind::Factory)
}

/// Queues Engineers and Infantry. `eng_due` tells whether another Engineer may be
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
    let raided = super::waves::base_raided(obs) && infantry < RAID_GUARD;
    let saving = match next_building(obs, mem) {
        Some(kind) => kind.credit_cost() as f32,
        None if mem.playbook == Playbook::Airstrike && count(obs, BuildingKind::Factory) > 0 => TANK_MONEY,
        None => 0.0,
    };
    let mut spare = if raided { credits } else { credits - saving };
    for b in obs.my_buildings.iter().filter(|b| b.is_complete() && b.kind == BuildingKind::Barracks && b.queue_len < 2) {
        if spare >= 80.0 && supply >= 1 {
            out.push(PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: UnitKind::Infantry });
            spare -= 80.0;
            supply -= 1;
        }
    }
    ordered
}
