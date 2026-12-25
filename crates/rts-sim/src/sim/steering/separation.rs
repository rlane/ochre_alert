//! Pushes units apart that got too close, and out of obstacles.
//!
//! Position-based dynamics: each pass moves units by the average of what their contacts ask for,
//! and the velocity is whatever comes out in the end.

use super::contact::{comfortable, crushes, is_fixed, kind_of, shares, TOUCHING};
use super::is_on_field;
use crate::sim::footprint::building_aabb_clearance_vector;
use crate::sim::footprint::is_unit_footprint_fully_clear;
use crate::sim::World;
use crate::types::{
    UnitKind, SIM_TICK_DT, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_GARRISONED,
    UNIT_FLAG_MOVING,
};
use std::f32::consts::TAU;

/// Share of the missing distance to a comfortable one that units make up for in one pass.
const COMFORT_STIFFNESS: f32 = 0.12;

impl World {
    /// Moves units apart, ground and air separately. Never moves one into an obstacle.
    pub(in crate::sim) fn resolve_iterative_separation(&mut self, iterations: usize) {
        let n = self.units.len();
        if n <= 1 {
            return;
        }
        let sim_time = (self.tick as f32) * SIM_TICK_DT;
        self.sep_push_x.resize(n, 0.0);
        self.sep_push_z.resize(n, 0.0);
        self.sep_contacts.resize(n, 0);

        let mut any_changed_cell = true;
        for _ in 0..iterations {
            if any_changed_cell {
                self.spatial.rebuild_units_only(&self.units);
            }
            any_changed_cell = false;
            self.sep_push_x.fill(0.0);
            self.sep_push_z.fill(0.0);
            self.sep_contacts.fill(0);
            for i in 0..n {
                if is_on_field(self.units.flags[i]) {
                    self.collect_contacts(i);
                }
            }

            let mut any_moved = false;
            for i in 0..n {
                // Contacts from several sides mostly agree with each other or cancel out, so
                // going a bit beyond the average is safe and converges sooner.
                let scale = 1.0 / (f32::from(self.sep_contacts[i]) * 0.6).max(1.0);
                let (dx, dz) = (self.sep_push_x[i] * scale, self.sep_push_z[i] * scale);
                let len = dx.hypot(dz);
                if len < 3e-4 {
                    continue;
                }
                let cap = (1.25 / len).min(1.0);
                let from = (self.units.pos_x[i], self.units.pos_z[i]);
                if self.shift_unit(i, dx * cap, dz * cap) {
                    any_moved = true;
                    let to = (self.units.pos_x[i], self.units.pos_z[i]);
                    any_changed_cell |= !self.spatial.is_same_cell(from, to);
                }
            }
            if !any_moved {
                break;
            }
        }

        // Refresh Y elevation / hover altitude after final separation pass
        for i in 0..n {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0 || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            let ground_y = self
                .terrain
                .sample_height(self.units.pos_x[i], self.units.pos_z[i]);
            self.units.pos_y[i] = if kind.is_air() {
                self.units.flight_altitude(i, ground_y, sim_time)
            } else {
                ground_y
            };
        }
    }

    /// Adds up which way unit `i` and those after it that are too close to it have to move.
    fn collect_contacts(&mut self, i: usize) {
        let units = &self.units;
        let (push_x, push_z) = (&mut self.sep_push_x, &mut self.sep_push_z);
        let contacts = &mut self.sep_contacts;
        let kind_i = kind_of(units, i);
        let (x, z) = (units.pos_x[i], units.pos_z[i]);
        let resolve = |j: usize| {
            if j <= i {
                return;
            }
            let kind_j = kind_of(units, j);
            let same_team = units.team[i] == units.team[j];
            let radii = kind_i.radius() + kind_j.radius();
            // Nobody minds standing right beside those who are dug in.
            let spacing = if is_fixed(units, i) || is_fixed(units, j) {
                TOUCHING
            } else {
                comfortable(kind_i, kind_j, same_team)
            };
            let wanted = radii * spacing;
            let (dx, dz) = (units.pos_x[j] - x, units.pos_z[j] - z);
            let d_sq = dx * dx + dz * dz;
            if d_sq >= wanted * wanted || !is_on_field(units.flags[j]) {
                return;
            }
            let is_driven_over = |a: usize, b: usize| {
                (units.flags[a] & UNIT_FLAG_MOVING) != 0 && crushes(units, a, b)
            };
            if is_driven_over(i, j) || is_driven_over(j, i) {
                return;
            }
            let (share_i, share_j) = shares(units, i, j);
            if share_i + share_j == 0.0 {
                return;
            }
            let (nx, nz, d) = if d_sq > 1e-6 {
                let d = d_sq.sqrt();
                (dx / d, dz / d, d)
            } else {
                let mix = units.ids[i].wrapping_mul(2654435761) ^ units.ids[j].wrapping_mul(40503);
                let angle = (mix % 360) as f32 * (TAU / 360.0);
                (angle.cos(), angle.sin(), 0.0)
            };
            // Firm where they would touch, gentle beyond that.
            let overlap = (radii * TOUCHING.min(spacing) - d).max(0.0);
            let push = overlap + (wanted - d - overlap - 0.05).max(0.0) * COMFORT_STIFFNESS;
            push_x[i] -= nx * push * share_i;
            push_z[i] -= nz * push * share_i;
            push_x[j] += nx * push * share_j;
            push_z[j] += nz * push * share_j;
            // Gentle pushes must not water down the firm ones.
            if overlap > 0.0 {
                contacts[i] = contacts[i].saturating_add(u8::from(share_i > 0.0));
                contacts[j] = contacts[j].saturating_add(u8::from(share_j > 0.0));
            }
        };
        let look = (kind_i.radius() + 1.35) * 1.45;
        if units.is_airborne(i) {
            self.spatial.for_each_air_unit(x, z, look, resolve);
        } else {
            self.spatial.for_each_ground_unit(x, z, look, resolve);
        }
    }

    /// Moves unit `i` as far in the given direction as terrain and buildings allow.
    fn shift_unit(&mut self, i: usize, dx: f32, dz: f32) -> bool {
        let kind = kind_of(&self.units, i);
        let (x, z) = (self.units.pos_x[i], self.units.pos_z[i]);
        let max_x = self.terrain.width as f32 - 2.0;
        let max_z = self.terrain.height as f32 - 2.0;
        for (dx, dz) in [(dx, dz), (dx, 0.0), (0.0, dz), (dx * 0.5, dz * 0.5)] {
            let (x, z) = ((x + dx).clamp(2.0, max_x), (z + dz).clamp(2.0, max_z));
            if kind.is_air()
                || is_unit_footprint_fully_clear(
                    &self.terrain,
                    &self.buildings,
                    &self.spatial,
                    kind,
                    x,
                    z,
                    kind.footprint_clearance_margin(),
                )
            {
                (self.units.pos_x[i], self.units.pos_z[i]) = (x, z);
                return true;
            }
        }
        false
    }

    /// Gently nudges any ground unit whose 8-point footprint violates impassable terrain or a
    /// building AABB (e.g., from legacy checkpoints or newly placed structures) back onto legal ground.
    pub(in crate::sim) fn resolve_footprint_clearance(&mut self) {
        let n = self.units.len();
        let min_b = 2.0_f32;
        let max_x = self.terrain.width as f32 - 2.0;
        let max_z = self.terrain.height as f32 - 2.0;

        for i in 0..n {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0 || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            if kind.is_air() {
                continue;
            }
            let r = kind.radius();
            let mut px = self.units.pos_x[i];
            let mut pz = self.units.pos_z[i];

            if is_unit_footprint_fully_clear(
                &self.terrain,
                &self.buildings,
                &self.spatial,
                kind,
                px,
                pz,
                0.0,
            ) {
                continue;
            }

            let margin = kind.footprint_clearance_margin();
            for _ in 0..4 {
                let (tx, tz, t_viol) =
                    self.terrain
                        .footprint_clearance_vector(kind, px, pz, r + margin);
                let (bx, bz, b_viol) = building_aabb_clearance_vector(
                    &self.buildings,
                    &self.spatial,
                    px,
                    pz,
                    r + margin,
                );
                if t_viol == 0 && b_viol == 0 {
                    break;
                }
                let vx = tx + bx;
                let vz = tz + bz;
                let vlen = (vx * vx + vz * vz).sqrt();
                if vlen > 1e-4 {
                    px = (px + (vx / vlen) * 0.45).clamp(min_b, max_x);
                    pz = (pz + (vz / vlen) * 0.45).clamp(min_b, max_z);
                    if is_unit_footprint_fully_clear(
                        &self.terrain,
                        &self.buildings,
                        &self.spatial,
                        kind,
                        px,
                        pz,
                        0.0,
                    ) {
                        break;
                    }
                } else {
                    break;
                }
            }

            if !is_unit_footprint_fully_clear(
                &self.terrain,
                &self.buildings,
                &self.spatial,
                kind,
                px,
                pz,
                0.0,
            ) {
                (px, pz) = self.find_footprint_clear_pos(kind, px, pz, margin, 6);
            }

            self.units.pos_x[i] = px;
            self.units.pos_z[i] = pz;
            self.units.pos_y[i] = self.terrain.sample_height(px, pz);
        }
    }
}
