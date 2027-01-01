//! Off-map artillery on parked gun lines. A Tank duel is fought standing still in close ranks, and
//! a barrage lands 8 seconds after the call with shells that splash 8 tiles. A single one wounds what
//! the Factory then repairs, so teammates shell a parked army in the same few seconds.

use rts_sim::types::{BuildingKind, FowState, PlayerCommand, UnitKind};

use super::geom::*;
use super::memory::TacticalMemory;
use super::plans::Playbook;
use super::spy::their_camp;
use crate::observe::{BotObservation, ObservedUnit};

const COST: f32 = 850.0;
/// Scatter of a visible target plus most of the splash.
const REACH: f32 = 16.0;
/// Own Tanks from which on credits for a barrage are held back.
const CHEST_TANKS: usize = 16;
/// Standing enemy Tanks in one cluster that are worth a barrage.
const WORTH: f32 = 4.0;
/// Our own Tanks stay out of this circle, or the call is off.
const DANGER: f32 = 20.0;

/// Soldiers in one cluster that are worth a barrage: at our own door, and anywhere else.
const TRENCH: usize = 5;
const NEST: usize = 8;
/// Soldiers that are worth saving for one: every barrage costs two Tanks.
const BIG_NEST: usize = 11;
/// Own Tanks from which on credits are held back for a known nest.
const NEST_TANKS: usize = 5;

/// How long the money stays reserved after the parked army was last seen.
const SIEGE_MEMORY: u32 = 500;

/// Idle credits from which on a barrage no longer needs a lookout: at the supply limit money buys
/// nothing else, and a parked army is a large target.
const IDLE_CREDITS: f32 = 2600.0;

/// Whether shells may be bought at all. Those of the airstrike plan once delayed its Factory by two minutes.
pub fn affordable(obs: &BotObservation<'_>, mem: &TacticalMemory) -> bool {
    let factory = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory);
    factory || mem.playbook != Playbook::Airstrike || mem.rush.active(obs.tick)
}

/// Credits held back for the next barrage once the army is big enough to meet a gun line.
pub fn war_chest(obs: &BotObservation<'_>, mem: &TacticalMemory, tanks: usize) -> f32 {
    // Every teammate saves while a lookout is out, so that all fire at its first look.
    if mem.spy.unit.is_some() || mem.siege_seen.is_some_and(|t| obs.tick.saturating_sub(t) < SIEGE_MEMORY) {
        return COST;
    }
    // Dug-in soldiers shrug off Tank shells and stop every wave. A barrage kills a dozen of them.
    let fresh = |t: u32| obs.tick.saturating_sub(t) < SIEGE_MEMORY;
    if mem.nest_seen.is_some_and(fresh) && tanks >= NEST_TANKS && obs.economy.artillery_cooldown_sec <= 12.0 {
        return COST;
    }
    // One chest per team: two of them kept five Tanks out of the decisive battle.
    let first = !obs.ally_units.iter().any(|u| u.owner < obs.player_id);
    let saves = has_team(obs) && first && tanks >= CHEST_TANKS;
    if saves && obs.economy.artillery_cooldown_sec <= 8.0 { COST } else { 0.0 }
}

/// Shells a visible crowd of soldiers who stand still or have dug in. Returns the credits spent.
pub fn shell_trenches(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) -> f32 {
    let raid = mem.rush.active(obs.tick);
    if !raid && mem.siege.on_foot(mem.playbook) {
        return 0.0;
    }
    let still = |e: &&ObservedUnit| e.is_fortified() || (!raid && !e.is_moving());
    let foot: Vec<(f32, f32)> = of_kind(&obs.enemy_units, UnitKind::Infantry).filter(still).map(|e| e.pos()).collect();
    let crowd = |at: (f32, f32)| foot.iter().filter(|p| within(**p, at, 9.0)).count();
    let clear = |at: (f32, f32)| {
        obs.fow_at(at.0, at.1) == FowState::Visible
            && !friends(obs).any(|u| !u.kind.is_air() && within(u, at, 13.0))
            && !production(&obs.my_buildings).any(|b| within(b, at, 14.0))
    };
    let Some(at) = best(foot.iter().copied().filter(|p| clear(*p)), |p| -(crowd(*p) as f32)) else { return 0.0 };
    if crowd(at) < if raid { TRENCH } else { NEST } {
        return 0.0;
    }
    if crowd(at) >= BIG_NEST {
        mem.nest_seen = Some(obs.tick);
    }
    if obs.economy.credits < COST || obs.economy.artillery_cooldown_sec > 0.0 {
        return 0.0;
    }
    mem.barrage = Some((at, obs.tick));
    out.push(PlayerCommand::ArtilleryCall { player_id: obs.player_id, x: at.0, z: at.1 });
    COST
}

/// Calls a barrage on the densest visible cluster of standing Tanks and production buildings.
/// Returns the credits spent.
pub fn call_barrage(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) -> f32 {
    // Moving Tanks are mostly gone when the shells arrive.
    let tanks = of_kind(&obs.enemy_units, UnitKind::Tank)
        .map(|e| (e.pos(), if e.is_moving() { 0.35 } else { 1.0 }));
    let marks: Vec<((f32, f32), f32)> =
        tanks.chain(production(&obs.enemy_buildings).map(|b| (b.pos(), 1.5))).collect();
    let worth = |at: (f32, f32)| -> f32 {
        marks.iter().filter(|m| within(m.0, at, REACH)).map(|m| m.1 * (1.2 - dist(m.0, at) / REACH)).sum()
    };
    let clear = |at: (f32, f32)| {
        obs.fow_at(at.0, at.1) == FowState::Visible
            && !friends(obs).any(|u| (u.kind == UnitKind::Tank || mem.siege.crew.contains(&u.id)) && within(u, at, DANGER))
    };
    let Some(at) = best(marks.iter().map(|m| m.0).filter(|p| clear(*p)), |p| -worth(*p)).filter(|p| worth(*p) >= WORTH) else {
        return shell_camp(obs, mem, out);
    };
    let siege = !friends(obs).any(|u| u.kind == UnitKind::Tank && within(u, at, 75.0));
    if siege {
        mem.siege_seen = Some(obs.tick);
        mem.camp_mark = Some(at);
    }
    let ready = obs.economy.credits >= COST && obs.economy.artillery_cooldown_sec <= 0.0;
    if !ready || !(siege || has_team(obs)) {
        return 0.0;
    }
    mem.barrage = Some((at, obs.tick));
    out.push(PlayerCommand::ArtilleryCall { player_id: obs.player_id, x: at.0, z: at.1 });
    COST
}

/// Spends idle credits on the place where the enemy army parks, seen or not. Returns the cost.
fn shell_camp(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) -> f32 {
    let at = mem.camp_mark.unwrap_or_else(|| their_camp(obs, mem));
    let ready = obs.economy.credits >= IDLE_CREDITS && obs.economy.artillery_cooldown_sec <= 0.0;
    let known = obs.team_count == 2 && obs.fow_at(at.0, at.1) != FowState::Unexplored;
    if !ready || !known || friends(obs).any(|u| u.kind == UnitKind::Tank && within(u, at, 42.0)) {
        return 0.0;
    }
    mem.barrage = Some((at, obs.tick));
    out.push(PlayerCommand::ArtilleryCall { player_id: obs.player_id, x: at.0, z: at.1 });
    COST
}
