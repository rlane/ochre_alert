//! Incoming fire pins units down, whether or not it hits.

use super::geometry::{longest_side, point_to_segment_dist_sq_2d};
use super::Battlefield;
use crate::soa::UnitStore;
use crate::types::{
    UnitKind, BLDG_FLAG_ALIVE, MAX_BUILDING_HALF_EXTENT, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED,
    UNIT_FLAG_FORTIFIED, UNIT_FLAG_GARRISONED, UNIT_FLAG_SUPPRESSED,
};
use crate::vars::SuppressionVars;

/// Applies a single proximity-weighted suppression pulse to enemy unit `ui`.
/// Fortified and Garrisoned Infantry receive less (`suppression.in_cover_mult`).
#[inline]
pub fn apply_suppression_pulse(
    vars: &SuppressionVars,
    units: &mut UnitStore,
    ui: usize,
    shooter_team: u8,
    base_amount: f32,
    dist: f32,
    max_radius: f32,
) {
    if dist > max_radius || base_amount <= 0.0 || units.team[ui] == shooter_team {
        return;
    }
    let flags = units.flags[ui];
    if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & UNIT_FLAG_DOCKED) != 0 {
        return;
    }
    let weight = 0.25 + 0.75 * (1.0 - (dist / max_radius.max(0.1)).clamp(0.0, 1.0));
    let cover_mult = if units.kind[ui] == UnitKind::Infantry as u8
        && (flags & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_GARRISONED)) != 0
    {
        vars.in_cover_mult
    } else {
        1.0
    };
    let delta = base_amount * weight * cover_mult;
    if delta > 0.0 {
        let next = (units.suppression[ui] + delta).min(1.0);
        units.suppression[ui] = next;
        units.suppression_hold_sec[ui] = vars.hold_time;
        if next >= vars.threshold {
            units.flags[ui] |= UNIT_FLAG_SUPPRESSED;
        }
    }
}

/// Pins a unit down completely, whatever cover it is in.
pub(super) fn suppress_fully(vars: &SuppressionVars, units: &mut UnitStore, ui: usize) {
    units.suppression[ui] = 1.0;
    units.suppression_hold_sec[ui] = vars.hold_time;
    units.flags[ui] |= UNIT_FLAG_SUPPRESSED;
}

impl Battlefield<'_> {
    /// Applies proximity-weighted suppression to enemy units near segment `a -> b`, and to
    /// infantry inside buildings near it. For a detonation, `a` and `b` are the same point.
    pub(super) fn suppress_along(
        &mut self,
        [ax, az]: [f32; 2],
        [bx, bz]: [f32; 2],
        shooter_team: u8,
        hits_air: bool,
        base_amount: f32,
        radius: f32,
    ) {
        let vars = &self.vars.suppression;
        let units = &mut *self.units;
        let buildings = &*self.buildings;
        let pad = radius + 0.5;
        let min_x = ax.min(bx) - pad;
        let max_x = ax.max(bx) + pad;
        let min_z = az.min(bz) - pad;
        let max_z = az.max(bz) + pad;

        let suppress_unit = |ui: usize| {
            let d_sq =
                point_to_segment_dist_sq_2d(units.pos_x[ui], units.pos_z[ui], ax, az, bx, bz);
            if d_sq <= radius * radius {
                apply_suppression_pulse(
                    vars,
                    units,
                    ui,
                    shooter_team,
                    base_amount,
                    d_sq.sqrt(),
                    radius,
                );
            }
        };
        if hits_air {
            self.spatial
                .for_each_air_unit_aabb(min_x, max_x, min_z, max_z, suppress_unit);
            return;
        }
        self.spatial
            .for_each_ground_unit_aabb(min_x, max_x, min_z, max_z, suppress_unit);

        let reach = MAX_BUILDING_HALF_EXTENT;
        let (min_x, max_x, min_z, max_z) =
            (min_x - reach, max_x + reach, min_z - reach, max_z + reach);
        self.spatial
            .for_each_building_aabb(min_x, max_x, min_z, max_z, |bi| {
                if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                    || buildings.garrison_units[bi].is_empty()
                    || !crate::types::BuildingKind::from_u8(buildings.kind[bi])
                        .is_some_and(crate::types::BuildingKind::is_solid)
                {
                    return;
                }
                let building_r = longest_side(buildings, bi) * 0.45;
                let max_d = radius + building_r;
                let (x, z) = (buildings.pos_x[bi], buildings.pos_z[bi]);
                let d_sq = point_to_segment_dist_sq_2d(x, z, ax, az, bx, bz);
                if d_sq > max_d * max_d {
                    return;
                }
                let d = (d_sq.sqrt() - building_r).max(0.0);
                for &uid in &buildings.garrison_units[bi] {
                    if let Some(ui) = units.index_of(uid) {
                        apply_suppression_pulse(
                            vars,
                            units,
                            ui,
                            shooter_team,
                            base_amount,
                            d,
                            radius,
                        );
                    }
                }
            });
    }
}
