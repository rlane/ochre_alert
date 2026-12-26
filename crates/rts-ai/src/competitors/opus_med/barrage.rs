//! Off-map artillery on parked gun lines. A Tank duel is fought standing still in close ranks, and
//! a barrage lands 15 seconds after the call with shells that splash 8 tiles. Teams only.

use rts_sim::types::{FowState, PlayerCommand, UnitKind};

use super::geom::*;
use crate::observe::BotObservation;

const COST: f32 = 1000.0;
/// Scatter of a visible target plus most of the splash.
const REACH: f32 = 16.0;
/// Own Tanks from which on credits for a barrage are held back.
const CHEST_TANKS: usize = 16;
/// Standing enemy Tanks in one cluster that are worth a barrage.
const WORTH: f32 = 4.0;
/// Our own Tanks stay out of this circle, or the call is off.
const DANGER: f32 = 24.0;

/// Credits held back for the next barrage once the army is big enough to meet a gun line.
pub fn war_chest(obs: &BotObservation<'_>, tanks: usize) -> f32 {
    // One chest per team: two of them kept five Tanks out of the decisive battle.
    let first = !obs.ally_units.iter().any(|u| u.owner < obs.player_id);
    let saves = has_team(obs) && first && tanks >= CHEST_TANKS;
    if saves && obs.economy.artillery_cooldown_sec <= 15.0 { COST } else { 0.0 }
}

/// Calls a barrage on the densest visible cluster of standing Tanks and production buildings.
/// Returns the credits spent.
pub fn call_barrage(obs: &BotObservation<'_>, out: &mut Vec<PlayerCommand>) -> f32 {
    if !has_team(obs) || obs.economy.credits < COST || obs.economy.artillery_cooldown_sec > 0.0 {
        return 0.0;
    }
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
            && !friends(obs).any(|u| u.kind == UnitKind::Tank && within(u, at, DANGER))
    };
    let Some(at) = best(marks.iter().map(|m| m.0).filter(|p| clear(*p)), |p| -worth(*p)) else {
        return 0.0;
    };
    if worth(at) < WORTH {
        return 0.0;
    }
    out.push(PlayerCommand::ArtilleryCall { player_id: obs.player_id, x: at.0, z: at.1 });
    COST
}
