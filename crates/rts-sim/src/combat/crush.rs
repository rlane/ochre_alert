//! Tanks driving over infantry and scrap.

use crate::soa::{ScrapStore, UnitStore};
use crate::spatial::SpatialHash;
use crate::types::{
    KillCause, MechanicsCounters, UnitKind, SCRAP_FLAG_ACTIVE, UNIT_FLAG_ALIVE,
    UNIT_FLAG_FORTIFIED, UNIT_FLAG_GARRISONED, UNIT_FLAG_MOVING, UNIT_SIZE_SCALE,
};

/// How close (tiles) the center of a moving Tank must come to what it crushes.
const CRUSH_UNIT_DIST: f32 = 1.15 * UNIT_SIZE_SCALE;
const CRUSH_SCRAP_DIST: f32 = UNIT_SIZE_SCALE;

/// Tank crush check: moving Tanks instantly crush unfortified enemy Infantry & Engineers
/// and crush battlefield Scrap piles under their treads (DESIGN.md Sections 3 & 4).
pub fn resolve_tank_crush(
    units: &mut UnitStore,
    scrap: &mut ScrapStore,
    spatial: &SpatialHash,
    counters: &mut MechanicsCounters,
) {
    let mut crushed_units: Vec<(usize, u8)> = Vec::new();
    let mut crushed_scrap: Vec<usize> = Vec::new();

    for ti in 0..units.len() {
        let flags = units.flags[ti];
        if (flags & UNIT_FLAG_ALIVE) == 0
            || units.kind[ti] != UnitKind::Tank as u8
            || (flags & UNIT_FLAG_MOVING) == 0
        {
            continue;
        }
        let tx = units.pos_x[ti];
        let tz = units.pos_z[ti];
        let t_team = units.team[ti];

        spatial.for_each_ground_unit(tx, tz, 1.3, |vi| {
            if vi == ti {
                return;
            }
            let vf = units.flags[vi];
            if (vf & UNIT_FLAG_ALIVE) == 0
                || (vf & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_GARRISONED)) != 0
            {
                return;
            }
            if units.team[vi] == t_team {
                return;
            }
            let vk = units.kind[vi];
            if vk != UnitKind::Infantry as u8 && vk != UnitKind::Engineer as u8 {
                return;
            }
            let d_sq = (units.pos_x[vi] - tx).powi(2) + (units.pos_z[vi] - tz).powi(2);
            if d_sq <= CRUSH_UNIT_DIST * CRUSH_UNIT_DIST {
                crushed_units.push((vi, t_team));
            }
        });

        spatial.for_each_scrap(tx, tz, 1.2, |si| {
            if (scrap.flags[si] & SCRAP_FLAG_ACTIVE) == 0 {
                return;
            }
            let d_sq = (scrap.pos_x[si] - tx).powi(2) + (scrap.pos_z[si] - tz).powi(2);
            if d_sq <= CRUSH_SCRAP_DIST * CRUSH_SCRAP_DIST {
                crushed_scrap.push(si);
            }
        });
    }

    for (vi, crusher_team) in crushed_units {
        if units.hp[vi] > 0.0 {
            units.hp[vi] = 0.0;
            units.last_hit_cause[vi] = KillCause::Crush as u8;
            units.last_hit_team[vi] = crusher_team;
            counters.tank_crushes += 1;
        }
    }
    for si in crushed_scrap {
        if (scrap.flags[si] & SCRAP_FLAG_ACTIVE) != 0 {
            scrap.flags[si] &= !SCRAP_FLAG_ACTIVE;
            counters.scrap_destroyed += 1;
        }
    }
}
