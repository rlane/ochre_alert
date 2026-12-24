//! Pushes overlapping units apart after they have moved, and out of obstacles.

use crate::sim::footprint::building_aabb_clearance_vector;
use crate::sim::footprint::is_unit_footprint_fully_clear;
use crate::sim::World;
use crate::types::{
    UnitKind, SIM_TICK_DT, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED,
    UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_MOVING,
};
use std::f32::consts::TAU;

impl World {
    /// Firm iterative physical separation (ground layer & air layer independently).
    ///
    /// - Resolves unit-unit overlaps over `iterations` relaxation passes using the spatial hash.
    /// - Preserves Tank crush (moving Tanks do NOT separate away from unfortified enemy Infantry/Engineers).
    /// - Fortified Infantry have zero displacement weight (immovable sandbags).
    /// - Reloading Helicopters have zero displacement weight so waiting Helicopters orbit cleanly.
    /// - Clamps every ground displacement to `terrain.is_passable` so separation NEVER pushes
    ///   a Tank into Forest/Water/Cliff or any unit into a Building footprint.
    pub(in crate::sim) fn resolve_iterative_separation(&mut self, iterations: usize) {
        let n = self.units.len();
        if n <= 1 {
            return;
        }
        let min_b = 2.0_f32;
        let max_x = self.terrain.width as f32 - 2.0;
        let max_z = self.terrain.height as f32 - 2.0;
        let sim_time = (self.tick as f32) * SIM_TICK_DT;

        self.sep_push_x.resize(n, 0.0);
        self.sep_push_z.resize(n, 0.0);

        let mut any_changed_cell = true;
        for _iter in 0..iterations {
            if any_changed_cell {
                self.spatial.rebuild_units_only(&self.units);
            }
            any_changed_cell = false;
            self.sep_push_x.fill(0.0);
            self.sep_push_z.fill(0.0);
            let push_x = &mut self.sep_push_x;
            let push_z = &mut self.sep_push_z;

            for i in 0..n {
                let fi = self.units.flags[i];
                if (fi & UNIT_FLAG_ALIVE) == 0
                    || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                {
                    continue;
                }
                let kind_i = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                let ri = kind_i.radius();
                let xi = self.units.pos_x[i];
                let zi = self.units.pos_z[i];
                let i_air = self.units.is_airborne(i);
                let i_fort = (fi & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;
                let i_moving = (fi & UNIT_FLAG_MOVING) != 0;
                let i_reloading =
                    i_air && self.units.reload_progress[i] > 0.0 || self.units.landing[i] > 0.0;
                let i_immovable = i_fort || i_reloading;

                let query_r = (ri + 1.35) * 1.52;
                let mut resolve_pair = |j: usize| {
                    if j <= i {
                        return;
                    }
                    let fj = self.units.flags[j];
                    if (fj & UNIT_FLAG_ALIVE) == 0
                        || (fj & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                    {
                        return;
                    }
                    let j_fort = (fj & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;
                    let j_reloading =
                        i_air && self.units.reload_progress[j] > 0.0 || self.units.landing[j] > 0.0;
                    let j_immovable = j_fort || j_reloading;
                    // Fast skip for fortified-vs-fortified pairs (huge speedup in 120-unit entrenched blobs!)
                    if i_immovable && j_immovable {
                        return;
                    }
                    let kind_j =
                        UnitKind::from_u8(self.units.kind[j]).unwrap_or(UnitKind::Infantry);
                    let rj = kind_j.radius();
                    let j_moving = (fj & UNIT_FLAG_MOVING) != 0;
                    let same_team = self.units.team[i] == self.units.team[j];

                    // Preserve Tank Crush: do NOT push a moving Tank away from unfortified enemy Infantry/Engineer!
                    if !i_air && !same_team {
                        let i_crushes_j = kind_i == UnitKind::Tank
                            && i_moving
                            && matches!(kind_j, UnitKind::Infantry | UnitKind::Engineer)
                            && !j_fort;
                        let j_crushes_i = kind_j == UnitKind::Tank
                            && j_moving
                            && matches!(kind_i, UnitKind::Infantry | UnitKind::Engineer)
                            && !i_fort;
                        if i_crushes_j || j_crushes_i {
                            return;
                        }
                    }

                    // Generous, readable spacing between friendly units while keeping enemy contact crisp
                    let sep_mult = if same_team {
                        if kind_i == UnitKind::Tank && kind_j == UnitKind::Tank {
                            1.38
                        } else {
                            1.42
                        }
                    } else {
                        1.12
                    };
                    let min_dist = (ri + rj) * sep_mult;
                    let dx = self.units.pos_x[j] - xi;
                    let dz = self.units.pos_z[j] - zi;
                    let d_sq = dx * dx + dz * dz;
                    if d_sq >= min_dist * min_dist {
                        return;
                    }

                    let (nx, nz, dist) = if d_sq > 1e-6 {
                        let d = d_sq.sqrt();
                        (dx / d, dz / d, d)
                    } else {
                        let ang = ((self.units.ids[i].wrapping_mul(2654435761)
                            ^ self.units.ids[j].wrapping_mul(40503))
                            % 360) as f32
                            * (TAU / 360.0);
                        (ang.cos(), ang.sin(), 0.0)
                    };

                    let pen = min_dist - dist;
                    // Gentle relaxation on micro-contacts prevents separation ping-pong vibration
                    let relax = if same_team && pen < 0.14 { 0.50 } else { 0.85 };
                    let overlap = pen * relax;
                    let (wi, wj) = if i_fort || i_reloading {
                        if j_fort || j_reloading {
                            (0.0, 0.0)
                        } else {
                            (0.0, 1.0)
                        }
                    } else if j_fort || j_reloading {
                        (1.0, 0.0)
                    } else if i_moving && !j_moving {
                        if kind_i == UnitKind::Tank
                            && matches!(kind_j, UnitKind::Infantry | UnitKind::Engineer)
                            && same_team
                        {
                            // Allied foot soldiers step smoothly aside for rolling friendly armor
                            (0.25, 0.75)
                        } else {
                            (0.72, 0.28)
                        }
                    } else if !i_moving && j_moving {
                        if kind_j == UnitKind::Tank
                            && matches!(kind_i, UnitKind::Infantry | UnitKind::Engineer)
                            && same_team
                        {
                            (0.75, 0.25)
                        } else {
                            (0.28, 0.72)
                        }
                    } else {
                        (0.5, 0.5)
                    };

                    push_x[i] -= nx * overlap * wi;
                    push_z[i] -= nz * overlap * wi;
                    push_x[j] += nx * overlap * wj;
                    push_z[j] += nz * overlap * wj;
                };

                if i_air {
                    self.spatial
                        .for_each_air_unit(xi, zi, query_r, &mut resolve_pair);
                } else {
                    self.spatial
                        .for_each_ground_unit(xi, zi, query_r, &mut resolve_pair);
                }
            }

            // Apply clamped displacements strictly respecting terrain & building passability
            let mut any_moved = false;
            for i in 0..n {
                let mut dx = self.sep_push_x[i];
                let mut dz = self.sep_push_z[i];
                let mag_sq = dx * dx + dz * dz;
                if mag_sq < 1e-7 {
                    continue;
                }
                let mag = mag_sq.sqrt();
                let max_step = 1.25_f32;
                if mag > max_step {
                    dx *= max_step / mag;
                    dz *= max_step / mag;
                }

                let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                let ox = self.units.pos_x[i];
                let oz = self.units.pos_z[i];
                let nx = (ox + dx).clamp(min_b, max_x);
                let nz = (oz + dz).clamp(min_b, max_z);
                let margin = kind.footprint_clearance_margin();

                if kind.is_air()
                    || is_unit_footprint_fully_clear(
                        &self.terrain,
                        &self.buildings,
                        &self.spatial,
                        kind,
                        nx,
                        nz,
                        margin,
                    )
                {
                    self.units.pos_x[i] = nx;
                    self.units.pos_z[i] = nz;
                    any_moved = true;
                } else if is_unit_footprint_fully_clear(
                    &self.terrain,
                    &self.buildings,
                    &self.spatial,
                    kind,
                    nx,
                    oz,
                    margin,
                ) {
                    self.units.pos_x[i] = nx;
                    any_moved = true;
                } else if is_unit_footprint_fully_clear(
                    &self.terrain,
                    &self.buildings,
                    &self.spatial,
                    kind,
                    ox,
                    nz,
                    margin,
                ) {
                    self.units.pos_z[i] = nz;
                    any_moved = true;
                } else {
                    // Half-step along displacement if full step grazed a bank or wall
                    let hx = (ox + dx * 0.5).clamp(min_b, max_x);
                    let hz = (oz + dz * 0.5).clamp(min_b, max_z);
                    if is_unit_footprint_fully_clear(
                        &self.terrain,
                        &self.buildings,
                        &self.spatial,
                        kind,
                        hx,
                        hz,
                        margin,
                    ) {
                        self.units.pos_x[i] = hx;
                        self.units.pos_z[i] = hz;
                        any_moved = true;
                    }
                }
                let moved_to = (self.units.pos_x[i], self.units.pos_z[i]);
                any_changed_cell |= !self.spatial.is_same_cell((ox, oz), moved_to);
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
