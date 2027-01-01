//! Decides where a unit aims this tick and what it fires, without changing anything, so that all
//! units can be planned in parallel.

use super::fire::FireAction;
use super::geometry::{building_exit_dist, infantry_muzzle_pos};
use super::random::det_signed;
use super::targeting::{Candidate, Choice, PlannedSpottedInit, Shooter, Target};
use super::weapons::{Flight, Weapon, WeaponStats, TANK_SHELL_GRAVITY};
use crate::fow::FowSystem;
use crate::soa::{BuildingStore, ProjectileSpawn, UnitStore};
use crate::spatial::SpatialHash;
use crate::spotting::{SpotDemand, SpottingSystem};
use crate::terrain::TerrainGrid;
use crate::types::{
    wrap_angle, ProjectileKind, SmokeCloud, TerrainCell, UnitKind, SIM_TICK_DT, UNIT_SIZE_SCALE,
};
use crate::vars::GameVars;

/// How far a tank's turret may be off its aim when it fires.
const TANK_MAX_AIM_RAD: f32 = 0.35;
const TANK_MUZZLE_FWD: f32 = 1.2 * UNIT_SIZE_SCALE;
const TANK_MUZZLE_HEIGHT: f32 = 0.95 * UNIT_SIZE_SCALE;
/// How far a helicopter's rockets and gun are in front of its center and below it.
const HELI_ROCKET_FWD: f32 = UNIT_SIZE_SCALE;
const HELI_ROCKET_DROP: f32 = 0.3 * UNIT_SIZE_SCALE;
const HELI_GUN_FWD: f32 = 0.8 * UNIT_SIZE_SCALE;
const HELI_GUN_DROP: f32 = 0.35 * UNIT_SIZE_SCALE;

/// Active bazooka laser-pointer aim output emitted while locking onto a target.
#[derive(Debug, Clone, Copy)]
pub struct PlannedLaser {
    pub target_id: u32,
    pub origin: [f32; 3],
    pub end: [f32; 3],
    pub next_aim_sec: f32,
    pub progress: f32,
}

/// Detailed output of per-unit combat target acquisition & fire planning.
#[derive(Debug, Clone, Copy)]
pub struct PlannedCombat {
    pub aim_angle: f32,
    pub action: Option<FireAction>,
    /// True when the unit has a valid in-range target with ready weapon cooldown,
    /// but held fire strictly due to `is_shot_safe_from_friendly_fire`.
    pub lof_blocked: bool,
    /// Present while an Infantry unit in Bazooka mode is actively laser-aiming (or firing).
    pub laser: Option<PlannedLaser>,
    /// Non-zero when the selected target is engaged via direct sight.
    pub direct_target_id: u32,
    /// Present when the selected target is engaged via spotted indirect fire.
    pub spotted_init: Option<PlannedSpottedInit>,
}

impl PlannedCombat {
    fn aim_only(aim_angle: f32) -> Self {
        Self {
            aim_angle,
            action: None,
            lof_blocked: false,
            laser: None,
            direct_target_id: 0,
            spotted_init: None,
        }
    }

    fn fire(aim_angle: f32, action: FireAction) -> Self {
        Self {
            aim_angle,
            action: Some(action),
            lof_blocked: false,
            laser: None,
            direct_target_id: 0,
            spotted_init: None,
        }
    }

    fn with_sight(mut self, candidate: &Candidate) -> Self {
        if let Some(init) = candidate.spotted_init {
            self.direct_target_id = 0;
            self.spotted_init = Some(init);
        } else {
            self.direct_target_id = candidate.target.entity_id;
            self.spotted_init = None;
        }
        self
    }
}

/// Off-axis strafe/reverse speed multiplier for Helicopters based on cosine of angle
/// between movement direction and `hull_heading` (`1.0` forward, `0.55` sideways, `0.45` reverse).
#[inline]
pub fn helicopter_strafe_speed_mult(move_heading: f32, hull_heading: f32) -> f32 {
    let c = crate::types::wrap_angle(move_heading - hull_heading).cos();
    if c >= 0.0 {
        0.55 + 0.45 * c
    } else {
        0.55 + 0.10 * c
    }
}

/// Read-only target acquisition returning aim angle, optional fire action, and LOF-blocked status.
/// `None` if the unit has nothing to aim at.
#[allow(clippy::too_many_arguments)]
pub fn acquire_and_plan_fire_detailed(
    vars: &GameVars,
    i: usize,
    tick: u32,
    units: &UnitStore,
    buildings: &BuildingStore,
    spatial: &SpatialHash,
    fow: &FowSystem,
    spotting: &SpottingSystem,
    terrain: Option<&TerrainGrid>,
    smoke_clouds: &[SmokeCloud],
    forced_target_id: u32,
    demands_out: &mut Vec<SpotDemand>,
) -> Option<PlannedCombat> {
    let mut group_buf = Vec::new();
    acquire_and_plan_fire_with_scratch(
        vars,
        i,
        tick,
        units,
        buildings,
        spatial,
        fow,
        spotting,
        terrain,
        smoke_clouds,
        forced_target_id,
        demands_out,
        &mut group_buf,
    )
}

/// Like [`acquire_and_plan_fire_detailed`], reusing a caller-owned candidate scratch buffer.
#[allow(clippy::too_many_arguments)]
pub(crate) fn acquire_and_plan_fire_with_scratch<'a>(
    vars: &'a GameVars,
    i: usize,
    tick: u32,
    units: &'a UnitStore,
    buildings: &'a BuildingStore,
    spatial: &'a SpatialHash,
    fow: &'a FowSystem,
    spotting: &'a SpottingSystem,
    terrain: Option<&'a TerrainGrid>,
    smoke_clouds: &'a [SmokeCloud],
    forced_target_id: u32,
    demands_out: &mut Vec<SpotDemand>,
    group_buf: &mut Vec<Candidate<'a>>,
) -> Option<PlannedCombat> {
    let shooter = Shooter::new(
        vars,
        i,
        tick,
        units,
        buildings,
        spatial,
        fow,
        spotting,
        terrain,
        smoke_clouds,
    )?;
    let candidate =
        match shooter.choose_target_with_scratch(forced_target_id, demands_out, group_buf)? {
            Choice::Safe(candidate) => {
                if candidate.spotted_init.is_none() {
                    demands_out.retain(|d| d.is_ordered);
                }
                candidate
            }
            Choice::Blocked(candidate) => {
                return Some(shooter.plan_blocked(&candidate).with_sight(&candidate))
            }
        };
    let planned = match shooter.kind {
        UnitKind::Infantry => shooter.plan_infantry(&candidate),
        UnitKind::Tank => shooter.plan_tank(&candidate),
        UnitKind::Helicopter => shooter.plan_helicopter(&candidate),
        UnitKind::Engineer => return None,
    };
    Some(planned.with_sight(&candidate))
}

/// Where to aim to hit a moving target, taking its velocity over the time the shot flies.
struct Lead {
    aim: f32,
    dist: f32,
    flight_sec: f32,
}

fn lead_target(px: f32, pz: f32, target: &Target, dist: f32, flight: &Flight) -> Lead {
    let est_t = flight.duration(dist);
    let mut lx = target.vx * est_t;
    let mut lz = target.vz * est_t;
    let lead_sq = lx * lx + lz * lz;
    if lead_sq > flight.max_lead * flight.max_lead {
        let scale = flight.max_lead / lead_sq.sqrt();
        lx *= scale;
        lz *= scale;
    }
    let dx = target.x + lx - px;
    let dz = target.z + lz - pz;
    let dist = (dx * dx + dz * dz).sqrt().max(0.1);
    Lead {
        aim: dz.atan2(dx),
        dist,
        flight_sec: flight.duration(dist),
    }
}

impl Shooter<'_> {
    fn aim_at(&self, target: &Target) -> f32 {
        (target.z - self.pz).atan2(target.x - self.px)
    }

    /// How far off its aim this shot goes, at most `spread` to either side.
    fn stray(&self, spread: f32) -> f32 {
        det_signed(self.id, self.tick) * spread
    }

    /// How much too far a shot that may stray by `spread` to the side goes, in tiles.
    fn distance_error(&self, weapon: &WeaponStats, dist: f32, spread: f32) -> f32 {
        const SALT: u32 = 0x0D15_7A9C;
        let most = weapon.spread.distance_mult.unwrap_or(0.0) * spread * dist;
        det_signed(self.id, self.tick ^ SALT) * most
    }

    /// Launches a shell or rocket from `muzzle` with `velocity`.
    fn launch(
        &self,
        weapon: Weapon,
        muzzle: [f32; 3],
        velocity: [f32; 3],
        hits_air: bool,
        max_age_sec: f32,
        target_id: u32,
    ) -> FireAction {
        FireAction::SpawnOrdnance {
            shooter_idx: self.i,
            target_id,
            consume_rocket: weapon.projectile == ProjectileKind::HeliRocket,
            spawn: ProjectileSpawn {
                x: muzzle[0],
                y: muzzle[1],
                z: muzzle[2],
                vx: velocity[0],
                vy: velocity[1],
                vz: velocity[2],
                kind: weapon.projectile,
                team: self.team,
                owner: self.units.owner[self.i],
                source_id: self.id,
                damage: weapon.damage,
                splash_radius: weapon.splash_radius.unwrap_or(0.0),
                siege_mult: weapon.siege_mult,
                hits_air,
                max_age_sec,
            },
        }
    }

    /// Fires small arms along a ray.
    fn shoot_ray(&self, weapon: Weapon, origin: [f32; 3], end: [f32; 3]) -> FireAction {
        FireAction::SweptRay {
            shooter_idx: self.i,
            origin,
            end,
            damage: weapon.damage,
            siege_mult: weapon.siege_mult,
            kind: weapon.projectile,
            team: self.team,
            owner: self.units.owner[self.i],
            hits_air: false,
        }
    }

    /// Tracks a target that allies are in the way of, and holds fire.
    fn plan_blocked(&self, candidate: &Candidate) -> PlannedCombat {
        let Candidate {
            target,
            weapon,
            dist,
            ..
        } = *candidate;
        let gun = self.vars.weapons.heli_gun();
        let gun_is_ready = self.kind == UnitKind::Helicopter
            && !target.is_air
            && dist <= gun.range
            && self.is_ready(gun);
        PlannedCombat {
            aim_angle: self.aim_at(&target),
            action: None,
            lof_blocked: self.is_ready(weapon) || gun_is_ready,
            laser: None,
            direct_target_id: 0,
            spotted_init: None,
        }
    }

    fn plan_infantry(&self, candidate: &Candidate) -> PlannedCombat {
        let Candidate {
            target,
            weapon,
            dist,
            ..
        } = *candidate;
        let aim_angle = self.aim_at(&target);
        if !self.is_ready(weapon) {
            return PlannedCombat::aim_only(aim_angle);
        }
        let muzzle = self.infantry_muzzle(aim_angle);
        let [mx, my, mz] = muzzle;
        let muzzle_yaw = if dist > 1.25 {
            (target.z - mz).atan2(target.x - mx)
        } else {
            aim_angle
        };

        if weapon.is_ray() {
            let yaw = muzzle_yaw + self.stray(self.spread(&weapon, dist, self.is_moving));
            let ray_len = (dist + 3.0).clamp(1.5, self.range(&weapon) + 2.0);
            let end = [
                mx + yaw.cos() * ray_len,
                target.y + 0.2,
                mz + yaw.sin() * ray_len,
            ];
            return PlannedCombat::fire(aim_angle, self.shoot_ray(weapon, muzzle, end));
        }

        let muzzle_dist = ((target.x - mx).powi(2) + (target.z - mz).powi(2))
            .sqrt()
            .max(0.5);
        let aim_time = self.vars.infantry.bazooka_aim_time;
        let prev_aim = if self.units.bazooka_aim_target_id[self.i] == target.entity_id {
            self.units.bazooka_aim_sec[self.i]
        } else {
            0.0
        };
        let next_aim = prev_aim + SIM_TICK_DT;
        let laser_origin = self.bazooka_laser_origin(aim_angle);
        let laser_end = [target.x, target.y, target.z];
        let progress = if aim_time > 1e-4 {
            (next_aim / aim_time).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let laser = Some(PlannedLaser {
            target_id: target.entity_id,
            origin: laser_origin,
            end: laser_end,
            next_aim_sec: next_aim.min(aim_time),
            progress,
        });
        if aim_time > 1e-4 && next_aim < aim_time - 1e-4 {
            return PlannedCombat {
                aim_angle,
                action: None,
                lof_blocked: false,
                laser,
                direct_target_id: 0,
                spotted_init: None,
            };
        }

        let anti_air;
        let (weapon, yaw, spread_dist, flight_sec) = if target.is_air {
            anti_air = self.vars.weapons.bazooka_against_air();
            let weapon = Weapon {
                stats: &anti_air,
                ..weapon
            };
            let lead = lead_target(mx, mz, &target, muzzle_dist, &weapon.flight());
            (weapon, lead.aim, lead.dist, lead.flight_sec)
        } else {
            let flight_sec = weapon.flight().duration(muzzle_dist);
            (weapon, muzzle_yaw, dist, flight_sec)
        };
        let yaw = yaw
            + self.stray(self.spread(&weapon, spread_dist, false) * candidate.spotted_spread_mult);
        let flight = weapon.flight();
        let speed = flight.speed;
        let velocity = [
            yaw.cos() * speed,
            (target.y - my) / flight_sec,
            yaw.sin() * speed,
        ];
        let max_age_sec = flight_sec + flight.extra_time;
        PlannedCombat {
            aim_angle,
            action: Some(self.launch(
                weapon,
                muzzle,
                velocity,
                target.is_air,
                max_age_sec,
                target.entity_id,
            )),
            lof_blocked: false,
            laser,
            direct_target_id: 0,
            spotted_init: None,
        }
    }

    fn bazooka_laser_origin(&self, aim_angle: f32) -> [f32; 3] {
        let building_id = self.units.garrison_building_id[self.i];
        if building_id == 0 {
            return self.infantry_muzzle(aim_angle);
        }
        let Some(bi) = self.buildings.index_of(building_id) else {
            return self.infantry_muzzle(aim_angle);
        };
        let r = building_exit_dist(self.buildings, bi, aim_angle, 0.15).max(1.0);
        [
            self.buildings.pos_x[bi] + aim_angle.cos() * r,
            self.buildings.pos_y[bi] + 1.4,
            self.buildings.pos_z[bi] + aim_angle.sin() * r,
        ]
    }

    /// Garrisoned infantry fire from just outside their building so that shots never hit it. The
    /// rest fire from the exact rendered muzzle, turned towards `aim_angle`, which becomes their
    /// `hull_heading` this tick.
    fn infantry_muzzle(&self, aim_angle: f32) -> [f32; 3] {
        infantry_muzzle_pos(self.units, self.buildings, self.i, aim_angle)
    }

    fn plan_tank(&self, candidate: &Candidate) -> PlannedCombat {
        let Candidate {
            target,
            weapon,
            dist,
            ..
        } = *candidate;
        let flight = weapon.flight();
        let lead = lead_target(self.px, self.pz, &target, dist, &flight);
        let turret_err = wrap_angle(lead.aim - self.units.turret_heading[self.i]).abs();
        if !self.is_ready(weapon) || turret_err > TANK_MAX_AIM_RAD {
            return PlannedCombat::aim_only(lead.aim);
        }

        let spread =
            self.spread(&weapon, lead.dist, self.is_moving) * candidate.spotted_spread_mult;
        let yaw = lead.aim + self.stray(spread);
        let distance_error = self.distance_error(&weapon, lead.dist, spread);
        let arc = ShellArc {
            muzzle: [
                self.px + yaw.cos() * TANK_MUZZLE_FWD,
                self.py + TANK_MUZZLE_HEIGHT,
                self.pz + yaw.sin() * TANK_MUZZLE_FWD,
            ],
            yaw,
            dist: (lead.dist + distance_error - TANK_MUZZLE_FWD).max(0.5),
        };
        let aim_y = arc.aim_height(&target, distance_error < 0.0, self.terrain);
        let mut flight_sec = (arc.dist / flight.speed).clamp(0.03, flight.max_time);
        if let Some(terrain) = self.terrain {
            flight_sec = arc.lob_over_rises(flight_sec, aim_y, terrain);
        }

        let horiz_speed = (arc.dist / flight_sec).min(flight.speed);
        // Exact discrete semi-implicit Euler vertical launch velocity matching
        // `step_ordnance_and_splash` (`vel_y -= g * dt; pos_y += vel_y * dt`):
        // after time T = N*dt, y(T) = y0 + vy*T - 0.5*g*T*(T + dt).
        let vy = (aim_y - arc.muzzle[1]) / flight_sec
            + 0.5 * TANK_SHELL_GRAVITY * (flight_sec + SIM_TICK_DT);
        let velocity = [yaw.cos() * horiz_speed, vy, yaw.sin() * horiz_speed];
        // Shells for foot soldiers go off on the ground, so need less time to spare.
        let extra_sec = if target.is_armored {
            flight.extra_time
        } else {
            0.15
        };
        PlannedCombat::fire(
            lead.aim,
            self.launch(
                weapon,
                arc.muzzle,
                velocity,
                false,
                flight_sec + extra_sec,
                target.entity_id,
            ),
        )
    }

    fn plan_helicopter(&self, candidate: &Candidate) -> PlannedCombat {
        let Candidate {
            target,
            weapon,
            dist,
            ..
        } = *candidate;
        let aim_angle = self.aim_at(&target);
        let (rocket, gun) = (
            self.vars.weapons.heli_rocket(),
            self.vars.weapons.heli_gun(),
        );
        let limits = &self.vars.helicopter;
        let nose_err = |aim: f32| wrap_angle(aim - self.units.hull_heading[self.i]).abs();

        let rocket_lead = if target.is_air {
            lead_target(self.px, self.pz, &target, dist, &rocket.flight())
        } else {
            Lead {
                aim: aim_angle,
                dist,
                flight_sec: rocket.flight().duration(dist),
            }
        };
        if weapon.projectile == ProjectileKind::HeliRocket
            && self.is_ready(weapon)
            && nose_err(rocket_lead.aim) <= limits.rocket_aim_degrees.to_radians()
        {
            return self.launch_heli_rocket(&target, &rocket_lead);
        }

        // While the rockets reload, the gun helps against anything on the ground.
        if !target.is_air
            && dist <= gun.range
            && self.is_ready(gun)
            && nose_err(aim_angle) <= limits.gun_aim_degrees.to_radians()
        {
            let yaw = aim_angle + self.stray(self.spread(&gun, dist, self.is_moving));
            let (c, s) = (yaw.cos(), yaw.sin());
            let ray_len = (dist + 2.5).min(gun.range + 1.5);
            let origin = [
                self.px + c * HELI_GUN_FWD,
                self.py - HELI_GUN_DROP,
                self.pz + s * HELI_GUN_FWD,
            ];
            let end = [self.px + c * ray_len, target.y, self.pz + s * ray_len];
            return PlannedCombat::fire(aim_angle, self.shoot_ray(gun, origin, end));
        }

        PlannedCombat::aim_only(rocket_lead.aim)
    }

    fn launch_heli_rocket(&self, target: &Target, lead: &Lead) -> PlannedCombat {
        let weapon = self.vars.weapons.heli_rocket();
        let flight = weapon.flight();
        let yaw = lead.aim + self.stray(self.spread(&weapon, lead.dist, self.is_moving));
        let speed = flight.speed;
        let muzzle = [
            self.px + yaw.cos() * HELI_ROCKET_FWD,
            self.py - HELI_ROCKET_DROP,
            self.pz + yaw.sin() * HELI_ROCKET_FWD,
        ];
        let velocity = [
            yaw.cos() * speed,
            (target.y - muzzle[1]) / lead.flight_sec,
            yaw.sin() * speed,
        ];
        let max_age_sec = lead.flight_sec + flight.extra_time;
        PlannedCombat::fire(
            lead.aim,
            self.launch(
                weapon,
                muzzle,
                velocity,
                target.is_air,
                max_age_sec,
                target.entity_id,
            ),
        )
    }
}

/// The path of a tank shell over the ground.
struct ShellArc {
    muzzle: [f32; 3],
    yaw: f32,
    /// From the muzzle to the expected impact.
    dist: f32,
}

impl ShellArc {
    /// The point at `fraction` of the way to the impact, kept on the map.
    fn point_at(&self, fraction: f32, terrain: &TerrainGrid) -> (f32, f32) {
        clamp_to_map(
            self.muzzle[0] + self.yaw.cos() * self.dist * fraction,
            self.muzzle[2] + self.yaw.sin() * self.dist * fraction,
            terrain,
        )
    }

    /// The height to hit `target` at.
    ///
    /// Shells pass over infantry and engineers and go off on the ground, so for them it is that
    /// of the terrain or bridge deck where the shell should land. The same goes for shells that
    /// fall short. Those that go too far for a tank or building still hit it, if their direction
    /// is right.
    fn aim_height(&self, target: &Target, is_short: bool, terrain: Option<&TerrainGrid>) -> f32 {
        if target.is_armored && !is_short {
            return target.y;
        }
        let Some(terrain) = terrain else {
            return (target.y - 0.5).max(0.0);
        };
        let (tx, tz) = clamp_to_map(target.x, target.z, terrain);
        let (ix, iz) = self.point_at(1.0, terrain);
        // The shot may stray past a bridge railing or cliff lip, over lower ground. Aiming down
        // there would hit the ground short of the target.
        terrain
            .sample_height(ix, iz)
            .max(terrain.sample_height(tx, tz))
    }

    /// Lengthens the flight so that the shell clears gentle rises on the way, up to 1.6 tiles
    /// above the straight line. Cliffs stay genuine cover.
    fn lob_over_rises(&self, mut flight_sec: f32, aim_y: f32, terrain: &TerrainGrid) -> f32 {
        for u in [0.20_f32, 0.40, 0.60, 0.80] {
            let (x, z) = self.point_at(u, terrain);
            if terrain.cell_at_world(x, z) == TerrainCell::Cliff {
                continue;
            }
            let chord_y = self.muzzle[1] * (1.0 - u) + aim_y * u;
            let excess = (terrain.sample_height(x, z) + 0.25) - chord_y;
            if excess > 0.0 && excess <= 1.6 {
                let needed_sec = (2.0 * excess / (TANK_SHELL_GRAVITY * u * (1.0 - u))).sqrt();
                flight_sec = flight_sec.max(needed_sec.min(1.05));
            }
        }
        flight_sec
    }
}

fn clamp_to_map(x: f32, z: f32, terrain: &TerrainGrid) -> (f32, f32) {
    let max_x = (terrain.width as f32 - 1.0).max(0.0);
    let max_z = (terrain.height as f32 - 1.0).max(0.0);
    (x.clamp(0.0, max_x), z.clamp(0.0, max_z))
}
