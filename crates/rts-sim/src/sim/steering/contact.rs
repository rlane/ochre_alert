//! Who makes room for whom, and how much. Steering and separation both follow these rules, so
//! that they don't undo each other's work.

use super::{is_dug_in, is_on_field};
use crate::soa::UnitStore;
use crate::types::*;

/// Units never stay closer than this multiple of their radii.
pub(super) const TOUCHING: f32 = 1.06;

/// The distance that units like to keep, as a multiple of their radii.
pub(super) fn comfortable(a: UnitKind, b: UnitKind, same_team: bool) -> f32 {
    if !same_team {
        1.12
    } else if a == UnitKind::Tank && b == UnitKind::Tank {
        1.38
    } else {
        1.42
    }
}

pub(super) fn kind_of(units: &UnitStore, i: usize) -> UnitKind {
    UnitKind::from_u8(units.kind[i]).unwrap_or(UnitKind::Infantry)
}

fn is_on_foot(kind: UnitKind) -> bool {
    matches!(kind, UnitKind::Infantry | UnitKind::Engineer)
}

/// Whether `i` drives over `j` instead of around it.
pub(super) fn crushes(units: &UnitStore, i: usize, j: usize) -> bool {
    kind_of(units, i) == UnitKind::Tank
        && units.team[i] != units.team[j]
        && is_on_foot(kind_of(units, j))
        && (units.flags[j] & UNIT_FLAG_FORTIFIED) == 0
}

/// Whether nothing can move `i`.
pub(super) fn is_fixed(units: &UnitStore, i: usize) -> bool {
    is_dug_in(units.flags[i])
        || units.landing[i] > 0.0
        || (units.is_airborne(i) && units.reload_progress[i] > 0.0)
        || (units.kind[i] == UnitKind::Infantry as u8
            && units.bazooka_state[i] != crate::soa::BAZOOKA_STATE_RIFLE)
}

/// How much of the overlap between two units each one makes up for by moving away.
pub(super) fn shares(units: &UnitStore, i: usize, j: usize) -> (f32, f32) {
    match (is_fixed(units, i), is_fixed(units, j)) {
        (true, true) => return (0.0, 0.0),
        (true, false) => return (0.0, 1.0),
        (false, true) => return (1.0, 0.0),
        (false, false) => {}
    }
    // Nobody can push a tank on foot.
    let (tank_i, tank_j) = (
        kind_of(units, i) == UnitKind::Tank,
        kind_of(units, j) == UnitKind::Tank,
    );
    if tank_i != tank_j {
        return if tank_i { (0.0, 1.0) } else { (1.0, 0.0) };
    }
    let moving = |i: usize| (units.flags[i] & UNIT_FLAG_MOVING) != 0;
    match (moving(i), moving(j)) {
        (true, false) => (0.7, 0.3),
        (false, true) => (0.3, 0.7),
        _ => (0.5, 0.5),
    }
}

/// Whether the unit has nothing to do that needs it to stay exactly where it is.
pub(super) fn can_make_way(units: &UnitStore, i: usize) -> bool {
    let flags = units.flags[i];
    is_on_field(flags)
        && !is_fixed(units, i)
        && (flags & UNIT_FLAG_WORKING) == 0
        && matches!(
            units.order_queue[i].front(),
            None | Some(UnitOrder::AttackEntity { .. })
        )
}

/// Whether idle unit `i` steps aside when `j` wants to pass.
///
/// A unit that makes way passes the request on to those behind it, with a higher rank each time.
/// Units only heed lower ranks than their own, so they can't chase each other around.
pub(super) fn makes_way_for(units: &UnitStore, i: usize, j: usize) -> bool {
    units.team[i] == units.team[j]
        && (units.want_x[j] != 0.0 || units.want_z[j] != 0.0)
        && units.way_rank[j] < MAX_WAY_RANK
        // People walk around tanks, unless there is no way between them.
        && (kind_of(units, i) != UnitKind::Tank
            || kind_of(units, j) == UnitKind::Tank
            || units.stuck_ticks[j] >= 20)
        // Who has a target in range stays put when others come to shoot too.
        && !(is_attacking(units, i) && is_attacking(units, j))
}

fn is_attacking(units: &UnitStore, i: usize) -> bool {
    matches!(
        units.order_queue[i].front(),
        Some(UnitOrder::AttackEntity { .. })
    )
}

/// How far a request to make way is passed on.
pub(super) const MAX_WAY_RANK: u8 = 5;
