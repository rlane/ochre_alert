//! The Phase 0 stress test: thousands of units wandering without a match.

use crate::sim::UnitStepOut;
use crate::sim::World;
use crate::soa::{ProjectileStore, UnitStore};
use crate::terrain::TerrainGrid;
use crate::types::{
    turn_toward, ProjectileKind, TerrainCell, UnitKind, HELI_HOVER_ALTITUDE, PROJ_FLAG_IMPACTED,
    SIM_TICK_DT, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED, UNIT_FLAG_GARRISONED,
    UNIT_FLAG_LOW_AMMO, UNIT_FLAG_MOVING, UNIT_FLAG_SELECTED, UNIT_FLAG_SHOOTING,
    UNIT_FLAG_STEALTH,
};
#[cfg(feature = "parallel")]
use rayon::prelude::*;

impl World {
    pub(super) fn issue_demo_move_to_selected(
        &mut self,
        dest_x: f32,
        dest_z: f32,
        facing_rad: f32,
        spacing: f32,
        use_formation: bool,
    ) {
        let mut selected_indices = Vec::new();
        for (i, &flag) in self.units.flags.iter().enumerate() {
            if (flag & UNIT_FLAG_SELECTED) != 0 {
                selected_indices.push(i);
            }
        }
        let count = selected_indices.len();
        if count == 0 {
            return;
        }

        let step = if spacing > 0.5 { spacing } else { 2.4 };
        let cols = ((count as f32).sqrt().ceil() as usize).max(1);
        let right_x = -facing_rad.sin();
        let right_z = facing_rad.cos();
        let back_x = -facing_rad.cos();
        let back_z = -facing_rad.sin();

        let max_x = self.terrain.width as f32 - 3.0;
        let max_z = self.terrain.height as f32 - 3.0;

        for (slot, &unit_idx) in selected_indices.iter().enumerate() {
            let kind = UnitKind::from_u8(self.units.kind[unit_idx]).unwrap_or(UnitKind::Infantry);
            let (ox, oz) = if use_formation {
                let row = slot / cols;
                let col = slot % cols;
                let lateral = (col as f32 - (cols.saturating_sub(1) as f32) * 0.5) * step;
                let depth = (row as f32) * step;
                (
                    lateral * right_x + depth * back_x,
                    lateral * right_z + depth * back_z,
                )
            } else {
                let row = slot / cols;
                let col = slot % cols;
                (
                    (col as f32 - (cols.saturating_sub(1) as f32) * 0.5) * step,
                    (row as f32) * step,
                )
            };

            let raw_x = (dest_x + ox).clamp(3.0, max_x);
            let raw_z = (dest_z + oz).clamp(3.0, max_z);
            let (tx, tz) = if kind.is_air() {
                (raw_x, raw_z)
            } else {
                self.terrain.find_nearest_passable(kind, raw_x, raw_z, 12)
            };

            self.units.target_x[unit_idx] = tx;
            self.units.target_z[unit_idx] = tz;
            self.units.has_manual_order[unit_idx] = 1;
            self.units.flags[unit_idx] &= !UNIT_FLAG_FORTIFIED;
        }
    }

    pub(super) fn step_demo_mode(&mut self) {
        let n = self.units.len();
        if self.unit_step_scratch.len() != n {
            self.unit_step_scratch.resize(n, UnitStepOut::default());
        }

        compute_demo_unit_steps(
            &self.units,
            &self.terrain,
            self.tick,
            &mut self.unit_step_scratch,
        );

        let mut tracer_budget: usize = 16;
        for i in 0..n {
            let out = self.unit_step_scratch[i];
            self.units.pos_x[i] = out.pos_x;
            self.units.pos_y[i] = out.pos_y;
            self.units.pos_z[i] = out.pos_z;
            self.units.vel_x[i] = out.vel_x;
            self.units.vel_z[i] = out.vel_z;
            self.units.hull_heading[i] = out.hull_heading;
            self.units.turret_heading[i] = out.turret_heading;
            self.units.target_x[i] = out.target_x;
            self.units.target_z[i] = out.target_z;
            self.units.flags[i] = out.flags;
            self.units.has_manual_order[i] = out.has_manual_order;

            if out.spawn_tracer && tracer_budget > 0 && self.projectiles.len() < 512 {
                tracer_budget -= 1;
                let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                let (proj_kind, speed, max_age, muzzle_y) = match kind {
                    UnitKind::Tank => (ProjectileKind::TankShell, 44.0, 0.45, 0.85),
                    UnitKind::Helicopter => {
                        if self.units.rocket_count[i] > 0 {
                            (ProjectileKind::HeliRocket, 36.0, 0.55, -0.35)
                        } else {
                            (ProjectileKind::HeliGunTracer, 58.0, 0.28, -0.35)
                        }
                    }
                    UnitKind::Infantry => (ProjectileKind::RifleTracer, 64.0, 0.22, 0.55),
                    UnitKind::Engineer => continue,
                };
                let dir_x = out.turret_heading.cos();
                let dir_z = out.turret_heading.sin();
                let vel_y = match proj_kind {
                    ProjectileKind::HeliRocket => -4.5,
                    ProjectileKind::HeliGunTracer => -8.0,
                    _ => 0.4,
                };
                self.projectiles.spawn(
                    out.pos_x + dir_x * 0.9,
                    out.pos_y + muzzle_y,
                    out.pos_z + dir_z * 0.9,
                    dir_x * speed,
                    vel_y,
                    dir_z * speed,
                    proj_kind,
                    self.units.team[i],
                    max_age,
                );
            }
        }

        step_demo_projectiles(&mut self.projectiles, &self.terrain);
    }
}

// ---------------------------------------------------------------------------
// Phase 0 Demo Mode Parallel Stepping (Preserved for Benchmarks & Tests)
// ---------------------------------------------------------------------------

fn compute_demo_unit_steps(
    units: &UnitStore,
    terrain: &TerrainGrid,
    tick: u32,
    out_slice: &mut [UnitStepOut],
) {
    #[cfg(feature = "parallel")]
    {
        out_slice.par_iter_mut().enumerate().for_each(|(i, out)| {
            *out = step_single_demo_unit(i, units, terrain, tick);
        });
    }

    #[cfg(not(feature = "parallel"))]
    {
        for (i, out) in out_slice.iter_mut().enumerate() {
            *out = step_single_demo_unit(i, units, terrain, tick);
        }
    }
}

#[inline]
fn step_single_demo_unit(
    i: usize,
    units: &UnitStore,
    terrain: &TerrainGrid,
    tick: u32,
) -> UnitStepOut {
    let dt = SIM_TICK_DT;
    let sim_time = (tick as f32) * dt;
    let id = units.ids[i];
    let kind = UnitKind::from_u8(units.kind[i]).unwrap_or(UnitKind::Infantry);
    let team = units.team[i];

    let mut pos_x = units.pos_x[i];
    let mut pos_z = units.pos_z[i];
    let mut hull = units.hull_heading[i];
    let mut turret = units.turret_heading[i];
    let mut target_x = units.target_x[i];
    let mut target_z = units.target_z[i];
    let mut flags = units.flags[i] & !UNIT_FLAG_SHOOTING;
    let mut has_manual = units.has_manual_order[i];
    let phase = units.phase[i];
    let rockets = units.rocket_count[i];

    let min_bound = 2.0_f32;
    let max_x = terrain.width as f32 - 2.0;
    let max_z = terrain.height as f32 - 2.0;

    if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0 {
        return UnitStepOut {
            pos_x,
            pos_y: units.pos_y[i],
            pos_z,
            vel_x: 0.0,
            vel_z: 0.0,
            hull_heading: hull,
            turret_heading: turret,
            target_x,
            target_z,
            flags: flags & !UNIT_FLAG_MOVING,
            has_manual_order: has_manual,
            spawn_tracer: false,
            reached_goal: false,
            yielding_to_ally: false,
            wall_bypass_side: 0,
            wall_bypass_ticks: 0,
            escape_heading: hull,
            escape_ticks: 0,
            osc_settle_ticks: 0,
        };
    }

    let mut vel_x = 0.0_f32;
    let mut vel_z = 0.0_f32;
    let mut spawn_tracer = false;

    if (flags & UNIT_FLAG_FORTIFIED) != 0 {
        flags &= !UNIT_FLAG_MOVING;
        let map_cx = terrain.width as f32 * 0.5;
        let map_cz = terrain.height as f32 * 0.5;
        let scan_angle =
            (map_cz - pos_z).atan2(map_cx - pos_x) + 0.35 * (sim_time * 0.9 + phase).sin();
        hull = turn_toward(hull, scan_angle, 2.0 * dt);
        turret = hull;
    } else {
        let mut dx = target_x - pos_x;
        let mut dz = target_z - pos_z;
        let dist_sq = dx * dx + dz * dz;

        if dist_sq < 6.25 {
            if has_manual != 0 {
                flags &= !UNIT_FLAG_MOVING;
                has_manual = 0;
            } else {
                let (nx, nz) = next_demo_waypoint(
                    id,
                    tick,
                    team,
                    kind,
                    units.home_x[i],
                    units.home_z[i],
                    terrain,
                );
                target_x = nx;
                target_z = nz;
                dx = target_x - pos_x;
                dz = target_z - pos_z;
            }
        }

        let new_dist_sq = dx * dx + dz * dz;
        if new_dist_sq > 0.25 {
            let desired_heading = dz.atan2(dx);
            hull = turn_toward(hull, desired_heading, kind.hull_turn_rate() * dt);

            let cell = terrain.cell_at_world(pos_x, pos_z);
            let speed = kind.move_speed() * cell.speed_multiplier(kind);

            let step_vx = hull.cos() * speed;
            let step_vz = hull.sin() * speed;
            let cand_x = (pos_x + step_vx * dt).clamp(min_bound, max_x);
            let cand_z = (pos_z + step_vz * dt).clamp(min_bound, max_z);

            if kind.is_air() || terrain.is_passable(kind, cand_x, cand_z) {
                pos_x = cand_x;
                pos_z = cand_z;
                vel_x = step_vx;
                vel_z = step_vz;
                flags |= UNIT_FLAG_MOVING;
            } else if terrain.is_passable(kind, cand_x, pos_z) {
                pos_x = cand_x;
                vel_x = step_vx;
                flags |= UNIT_FLAG_MOVING;
            } else if terrain.is_passable(kind, pos_x, cand_z) {
                pos_z = cand_z;
                vel_z = step_vz;
                flags |= UNIT_FLAG_MOVING;
            } else if has_manual == 0 {
                let (nx, nz) = next_demo_waypoint(
                    id.wrapping_add(17),
                    tick.wrapping_add(31),
                    team,
                    kind,
                    units.home_x[i],
                    units.home_z[i],
                    terrain,
                );
                target_x = nx;
                target_z = nz;
                flags &= !UNIT_FLAG_MOVING;
            } else {
                flags &= !UNIT_FLAG_MOVING;
            }
        } else {
            flags &= !UNIT_FLAG_MOVING;
        }
    }

    if kind == UnitKind::Tank {
        let sector_x = if team == 0 { 148.0 } else { 108.0 };
        let sector_z = if team == 0 { 108.0 } else { 148.0 };
        let aim =
            (sector_z - pos_z).atan2(sector_x - pos_x) + 0.55 * (sim_time * 0.75 + phase).sin();
        turret = turn_toward(turret, aim, kind.turret_turn_rate() * dt);
    } else {
        turret = hull;
    }

    let ground_y = terrain.sample_height(pos_x, pos_z);
    let pos_y = if kind.is_air() {
        ground_y.max(0.0) + HELI_HOVER_ALTITUDE + 0.22 * (sim_time * 2.4 + phase).sin()
    } else {
        ground_y
    };

    if kind == UnitKind::Infantry {
        if terrain.cell_at_world(pos_x, pos_z) == TerrainCell::Forest {
            flags |= UNIT_FLAG_STEALTH;
        } else {
            flags &= !UNIT_FLAG_STEALTH;
        }
    }

    if kind == UnitKind::Helicopter {
        if rockets == 0 {
            flags |= UNIT_FLAG_LOW_AMMO;
        } else {
            flags &= !UNIT_FLAG_LOW_AMMO;
        }
    }

    if kind != UnitKind::Engineer {
        let map_cx = terrain.width as f32 * 0.5;
        let map_cz = terrain.height as f32 * 0.5;
        let dist_center_sq = (pos_x - map_cx).powi(2) + (pos_z - map_cz).powi(2);
        if dist_center_sq < 62.0 * 62.0
            && (tick.wrapping_add(id.wrapping_mul(13))).is_multiple_of(73)
        {
            flags |= UNIT_FLAG_SHOOTING;
            spawn_tracer = true;
        }
    }

    UnitStepOut {
        pos_x,
        pos_y,
        pos_z,
        vel_x,
        vel_z,
        hull_heading: hull,
        turret_heading: turret,
        target_x,
        target_z,
        flags,
        has_manual_order: has_manual,
        spawn_tracer,
        reached_goal: false,
        yielding_to_ally: false,
        wall_bypass_side: 0,
        wall_bypass_ticks: 0,
        escape_heading: hull,
        escape_ticks: 0,
        osc_settle_ticks: 0,
    }
}

#[inline]
fn next_demo_waypoint(
    id: u32,
    tick: u32,
    team: u8,
    kind: UnitKind,
    home_x: f32,
    home_z: f32,
    terrain: &TerrainGrid,
) -> (f32, f32) {
    let mut h = (id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (tick as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 30;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;

    let u0 = ((h & 0xFFFF) as f32) / 65535.0;
    let u1 = (((h >> 16) & 0xFFFF) as f32) / 65535.0;
    let choice = ((h >> 32) % 6) as usize;

    let (cx, cz, spread) = if kind.is_air() {
        let air_anchors: [(f32, f32); 6] = [
            (128.0, 128.0),
            (72.0, 72.0),
            (184.0, 184.0),
            (64.0, 192.0),
            (192.0, 64.0),
            (128.0, 48.0),
        ];
        let (ax, az) = air_anchors[choice];
        (ax, az, 46.0)
    } else if kind == UnitKind::Engineer {
        if team == 0 {
            let anchors = [
                (44.0, 212.0),
                (82.0, 174.0),
                (108.0, 148.0),
                (home_x, home_z),
                (58.0, 206.0),
                (94.0, 162.0),
            ];
            let (ax, az) = anchors[choice];
            (ax, az, 18.0)
        } else {
            let anchors = [
                (212.0, 44.0),
                (174.0, 82.0),
                (148.0, 108.0),
                (home_x, home_z),
                (198.0, 50.0),
                (162.0, 94.0),
            ];
            let (ax, az) = anchors[choice];
            (ax, az, 18.0)
        }
    } else if team == 0 {
        let anchors = [
            (126.0, 130.0),
            (76.0, 80.0),
            (176.0, 180.0),
            (96.0, 156.0),
            (64.0, 186.0),
            (home_x, home_z),
        ];
        let (ax, az) = anchors[choice];
        (ax, az, 26.0)
    } else {
        let anchors = [
            (130.0, 126.0),
            (80.0, 76.0),
            (180.0, 176.0),
            (160.0, 100.0),
            (192.0, 70.0),
            (home_x, home_z),
        ];
        let (ax, az) = anchors[choice];
        (ax, az, 26.0)
    };

    let raw_x = (cx + (u0 - 0.5) * 2.0 * spread).clamp(4.0, terrain.width as f32 - 4.0);
    let raw_z = (cz + (u1 - 0.5) * 2.0 * spread).clamp(4.0, terrain.height as f32 - 4.0);

    if kind.is_air() {
        (raw_x, raw_z)
    } else {
        terrain.find_nearest_passable(kind, raw_x, raw_z, 10)
    }
}

fn step_demo_projectiles(projs: &mut ProjectileStore, terrain: &TerrainGrid) {
    let dt = SIM_TICK_DT;
    let max_x = terrain.width as f32 - 1.0;
    let max_z = terrain.height as f32 - 1.0;

    let mut i = 0;
    while i < projs.len() {
        projs.prev_x[i] = projs.pos_x[i];
        projs.prev_y[i] = projs.pos_y[i];
        projs.prev_z[i] = projs.pos_z[i];

        projs.pos_x[i] += projs.vel_x[i] * dt;
        projs.pos_y[i] += projs.vel_y[i] * dt;
        projs.pos_z[i] += projs.vel_z[i] * dt;
        projs.age_sec[i] += dt;

        let out_of_bounds = projs.pos_x[i] < 0.0
            || projs.pos_x[i] > max_x
            || projs.pos_z[i] < 0.0
            || projs.pos_z[i] > max_z;
        let hit_ground = projs.pos_y[i] <= terrain.sample_height(projs.pos_x[i], projs.pos_z[i]);
        let expired = projs.age_sec[i] >= projs.max_age_sec[i];

        if hit_ground && (projs.flags[i] & PROJ_FLAG_IMPACTED) == 0 {
            projs.flags[i] |= PROJ_FLAG_IMPACTED;
        }

        if out_of_bounds || expired || hit_ground {
            projs.swap_remove(i);
        } else {
            i += 1;
        }
    }
}
