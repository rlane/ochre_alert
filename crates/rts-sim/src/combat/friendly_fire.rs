//! Keeps units from shooting when an ally would be hit.

use super::damage::is_friendly_building;
use super::geometry::seg_building_hit_2d;
use super::targeting::{Candidate, Shooter};
use crate::types::{
    UnitKind, BLDG_FLAG_ALIVE, MAX_BUILDING_HALF_EXTENT, UNIT_FLAG_ALIVE, UNIT_FLAG_GARRISONED,
};

/// Fast spatial-hash friendly-fire discipline check before firing a weapon:
/// - Rejects explosive shots if any friendly unit or building sits within `splash_radius + radius + 0.35`.
/// - Rejects shots if any friendly unit or building sits inside the altitude-aware firing corridor
///   between shooter and target (accounting for spread & overshoot).
pub(super) fn is_shot_safe_from_friendly_fire(shooter: &Shooter, candidate: &Candidate) -> bool {
    let shot = Shot::new(shooter, candidate);
    if shot.splash_radius > 0.01 && (shot.ally_in_blast() || shot.ally_building_in_blast()) {
        return false;
    }
    let in_the_way = match (shooter.kind.is_air(), shot.target_air) {
        (false, false) => shot.ally_in_lane() || shot.ally_building_in_lane(),
        (false, true) => shot.ally_at_muzzle(),
        (true, true) => shot.ally_aircraft_in_lane(),
        (true, false) => shot.ally_under_dive(),
    };
    !in_the_way
}

struct Shot<'a> {
    shooter: &'a Shooter<'a>,
    /// Target position.
    tx: f32,
    tz: f32,
    /// Unit vector towards the target.
    ux: f32,
    uz: f32,
    dist: f32,
    target_air: bool,
    /// How much the lane to keep clear widens per tile.
    widening: f32,
    spread: f32,
    splash_radius: f32,
    /// How far along the shot an ally can be hit.
    max_t: f32,
}

impl<'a> Shot<'a> {
    fn new(shooter: &'a Shooter<'a>, candidate: &Candidate) -> Self {
        let Candidate {
            target,
            weapon,
            dist,
            ..
        } = *candidate;
        let spread =
            shooter.spread(&weapon, dist, shooter.is_moving) * candidate.spotted_spread_mult;
        Self {
            shooter,
            tx: target.x,
            tz: target.z,
            ux: (target.x - shooter.px) / dist.max(0.01),
            uz: (target.z - shooter.pz) / dist.max(0.01),
            dist,
            target_air: target.is_air,
            widening: spread * 0.75,
            spread,
            splash_radius: weapon.splash_radius.unwrap_or(0.0),
            max_t: dist + if weapon.is_ray() { 1.5 } else { 0.4 },
        }
    }

    /// The kind of unit `ai` if it is an ally that this shot could hit.
    fn exposed_ally(&self, ai: usize) -> Option<UnitKind> {
        let units = self.shooter.units;
        let flags = units.flags[ai];
        if ai == self.shooter.i
            || units.team[ai] != self.shooter.team
            || (flags & UNIT_FLAG_ALIVE) == 0
            || (flags & UNIT_FLAG_GARRISONED) != 0
        {
            return None;
        }
        Some(UnitKind::from_u8(units.kind[ai]).unwrap_or(UnitKind::Infantry))
    }

    /// Whether building `bi` is an ally's, and not the one the shooter is in.
    fn is_exposed_building(&self, bi: usize) -> bool {
        let Shooter {
            units, buildings, ..
        } = self.shooter;
        (buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
            && buildings.ids[bi] != units.garrison_building_id[self.shooter.i]
            && crate::types::BuildingKind::from_u8(buildings.kind[bi])
                .is_some_and(crate::types::BuildingKind::is_solid)
            && is_friendly_building(buildings, units, bi, self.shooter.team)
    }

    /// Whether unit `ai`, of kind `kind`, is between `min_t` and `max_t` tiles along the shot and
    /// closer to its line than `margin` plus `widening` per tile.
    fn is_near_line(
        &self,
        ai: usize,
        kind: UnitKind,
        (min_t, max_t): (f32, f32),
        widening: f32,
        margin: f32,
    ) -> bool {
        let units = self.shooter.units;
        let rx = units.pos_x[ai] - self.shooter.px;
        let rz = units.pos_z[ai] - self.shooter.pz;
        let t = rx * self.ux + rz * self.uz;
        if t <= min_t || t >= max_t {
            return false;
        }
        let perp_x = rx - self.ux * t;
        let perp_z = rz - self.uz * t;
        let corridor = kind.radius() + t * widening + margin;
        perp_x * perp_x + perp_z * perp_z < corridor * corridor
    }

    /// Explosive shots can go off early, against the front of the target's hull or wall, so an
    /// ally hugging that side is in danger too.
    fn ally_in_blast(&self) -> bool {
        let near_pull = if !self.target_air && self.dist > 3.5 {
            1.65_f32
        } else {
            0.0
        };
        let near_x = self.tx - self.ux * near_pull;
        let near_z = self.tz - self.uz * near_pull;
        let query_r = self.splash_radius + near_pull + 1.8;
        let units = self.shooter.units;

        let mut found = false;
        let check = |ai: usize| {
            if found {
                return;
            }
            let Some(kind) = self.exposed_ally(ai) else {
                return;
            };
            let danger_r = self.splash_radius + kind.radius() + 0.35;
            let danger_sq = danger_r * danger_r;
            let (ax, az) = (units.pos_x[ai], units.pos_z[ai]);
            found = (ax - self.tx).powi(2) + (az - self.tz).powi(2) < danger_sq
                || (ax - near_x).powi(2) + (az - near_z).powi(2) < danger_sq;
        };
        let spatial = self.shooter.spatial;
        if self.target_air {
            spatial.for_each_air_unit(self.tx, self.tz, query_r, check);
        } else {
            spatial.for_each_ground_unit(self.tx, self.tz, query_r, check);
        }
        found
    }

    fn ally_building_in_blast(&self) -> bool {
        if self.target_air {
            return false;
        }
        let buildings = self.shooter.buildings;
        let margin = self.splash_radius + 0.35;
        let query_r = margin + MAX_BUILDING_HALF_EXTENT;
        let mut found = false;
        self.shooter
            .spatial
            .for_each_building(self.tx, self.tz, query_r, |bi| {
                if found || !self.is_exposed_building(bi) {
                    return;
                }
                let hx = (buildings.footprint_x[bi] as f32) * 0.5;
                let hz = (buildings.footprint_z[bi] as f32) * 0.5;
                let dx = ((self.tx - buildings.pos_x[bi]).abs() - hx).max(0.0);
                let dz = ((self.tz - buildings.pos_z[bi]).abs() - hz).max(0.0);
                found = dx * dx + dz * dz < margin * margin;
            });
        found
    }

    /// How far to each side of the shot to look for allies.
    fn lane_pad(&self) -> f32 {
        (self.max_t * self.widening + 1.8).min(8.0)
    }

    /// `(min_x, max_x, min_z, max_z)` around the shot. At tank ranges of up to 54 tiles this is
    /// much less to search than a circle.
    fn lane_bounds(&self) -> (f32, f32, f32, f32) {
        let (px, pz) = (self.shooter.px, self.shooter.pz);
        let end_x = px + self.ux * self.max_t;
        let end_z = pz + self.uz * self.max_t;
        let pad = self.lane_pad();
        (
            px.min(end_x) - pad,
            px.max(end_x) + pad,
            pz.min(end_z) - pad,
            pz.max(end_z) + pad,
        )
    }

    /// Ground to ground.
    fn ally_in_lane(&self) -> bool {
        // Tank shells pass over infantry and engineers. The blast check covers the impact.
        // Match the projectile collision radius (`radius + 0.45`) from the muzzle for Infantry
        // Bazookas so a rocket never detonates immediately on a teammate crowding beside it.
        let (min_t, margin) =
            if self.shooter.kind == UnitKind::Infantry && self.splash_radius > 0.01 {
                (0.0, 0.45)
            } else {
                (0.35, 0.28)
            };
        let flies_over_foot = self.shooter.kind == UnitKind::Tank;
        let (min_x, max_x, min_z, max_z) = self.lane_bounds();
        let mut found = false;
        self.shooter
            .spatial
            .for_each_ground_unit_aabb(min_x, max_x, min_z, max_z, |ai| {
                if found {
                    return;
                }
                let Some(kind) = self.exposed_ally(ai) else {
                    return;
                };
                if flies_over_foot && matches!(kind, UnitKind::Infantry | UnitKind::Engineer) {
                    return;
                }
                found = self.is_near_line(ai, kind, (min_t, self.max_t), self.widening, margin);
            });
        found
    }

    /// Ground to ground.
    fn ally_building_in_lane(&self) -> bool {
        if self.dist <= 0.85 {
            return false;
        }
        let Shooter {
            px, pz, buildings, ..
        } = *self.shooter;
        let seg_len = (self.dist - 0.8).max(0.1);
        let start = [px + self.ux * 0.4, pz + self.uz * 0.4];
        let delta = [self.ux * seg_len, self.uz * seg_len];
        let query_pad = self.lane_pad() + MAX_BUILDING_HALF_EXTENT;
        let mut found = false;
        self.shooter.spatial.for_each_building_aabb(
            px.min(self.tx) - query_pad,
            px.max(self.tx) + query_pad,
            pz.min(self.tz) - query_pad,
            pz.max(self.tz) + query_pad,
            |bi| {
                if found || !self.is_exposed_building(bi) {
                    return;
                }
                let rx = buildings.pos_x[bi] - px;
                let rz = buildings.pos_z[bi] - pz;
                let t = (rx * self.ux + rz * self.uz).clamp(0.4, self.dist);
                let spread_pad = (t * self.spread * 0.80).clamp(0.0, 1.5);
                found =
                    seg_building_hit_2d(buildings, bi, 0.45 + spread_pad, start, delta).is_some();
            },
        );
        found
    }

    /// Ground to air: the shot climbs quickly, so only allies close to the muzzle are in the way.
    fn ally_at_muzzle(&self) -> bool {
        let max_t = (self.dist * 0.30).min(3.5);
        let x = self.shooter.px + self.ux * 1.8;
        let z = self.shooter.pz + self.uz * 1.8;
        let mut found = false;
        self.shooter
            .spatial
            .for_each_ground_unit(x, z, max_t + 1.2, |ai| {
                found = found
                    || self
                        .exposed_ally(ai)
                        .is_some_and(|kind| self.is_near_line(ai, kind, (0.35, max_t), 0.0, 0.25));
            });
        found
    }

    /// Air to air.
    fn ally_aircraft_in_lane(&self) -> bool {
        let (min_x, max_x, min_z, max_z) = self.lane_bounds();
        let mut found = false;
        self.shooter
            .spatial
            .for_each_air_unit_aabb(min_x, max_x, min_z, max_z, |ai| {
                found = found
                    || self.exposed_ally(ai).is_some_and(|kind| {
                        self.is_near_line(ai, kind, (0.5, self.max_t), 0.0, 0.45)
                    });
            });
        found
    }

    /// Air to ground: only the last few tiles of the shot are near the ground.
    fn ally_under_dive(&self) -> bool {
        let min_t = (self.dist - 3.5).max(0.5);
        let mut found = false;
        self.shooter
            .spatial
            .for_each_ground_unit(self.tx, self.tz, 4.5, |ai| {
                found = found
                    || self.exposed_ally(ai).is_some_and(|kind| {
                        self.is_near_line(ai, kind, (min_t, self.max_t), 0.0, 0.35)
                    });
            });
        found
    }
}
