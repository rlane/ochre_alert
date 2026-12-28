//! Turning and driving in the chosen direction.

use super::Steering;
use crate::sim::footprint::building_aabb_clearance_vector;
use crate::types::*;

impl Steering<'_> {
    /// Turns towards the steering direction, then snaps into the slot, pivots or rolls.
    pub(super) fn drive(&mut self) {
        let cx = self.ctx;
        let (i, units, kind, dt) = (cx.i, cx.units, cx.kind, cx.dt);
        let on_foot = matches!(kind, UnitKind::Infantry | UnitKind::Engineer);
        let desired_heading = self.steer_z.atan2(self.steer_x);
        let cell = cx.terrain.cell_at_world(self.pos_x, self.pos_z);
        let full_speed = cx.stats.speed * cell.speed_multiplier(kind) * cx.suppressed_speed_mult();

        // Infantry keep facing whom they fight, even while walking backwards, and so do
        // helicopters unless they must turn nose-forward for fast flight / helipad return.
        let heli_flight_dir =
            crate::combat::heli_forward_flight_dir(cx.vars, units, cx.buildings, i);
        let heli_turning_to_flight = heli_flight_dir.is_some_and(|_| {
            wrap_angle(desired_heading - self.hull).abs() > crate::combat::HELI_FORWARD_ARC_RAD
        });
        let keeps_facing = units.no_target_ticks[i] < 12
            && (kind == UnitKind::Infantry
                || (kind == UnitKind::Helicopter && !heli_turning_to_flight));

        // Short-range Tank reverse: when backing up <= `reverse_max_dist` to a waypoint behind
        // the hull, drive in reverse at `reverse_speed_mult` speed instead of spinning 180° and
        // exposing rear armor. Require both the direct goal direction and the obstacle-avoided
        // steering direction to lie behind the hull so corner-rounding around walls never
        // oscillates between forward and reverse.
        let reverse_hull_target = wrap_angle(desired_heading + std::f32::consts::PI);
        let reverse_error = wrap_angle(reverse_hull_target - self.hull).abs();
        let goal_heading = cx.goal_dir_z.atan2(cx.goal_dir_x);
        let goal_reverse_error =
            wrap_angle(wrap_angle(goal_heading + std::f32::consts::PI) - self.hull).abs();
        let reversing_tank = kind == UnitKind::Tank
            && cx.is_move_like
            && cx.vars.tank.reverse_max_dist > 0.0
            && cx.vars.tank.reverse_speed_mult > 0.0
            && cx.dist <= cx.vars.tank.reverse_max_dist
            && reverse_error < 0.85
            && goal_reverse_error < 0.78;

        // Vehicles turn on the spot before they set off or settle into a slot.
        let turn_target = if reversing_tank {
            reverse_hull_target
        } else {
            desired_heading
        };
        let error = wrap_angle(turn_target - self.hull).abs();
        let is_slow = units.vel_x[i].hypot(units.vel_z[i]) <= 0.25;
        let is_final_slot = cx.is_final_formation_slot();
        let is_helipad_return = matches!(
            cx.front_order,
            Some(UnitOrder::HelipadReload { .. } | UnitOrder::RepairAtBuilding { .. })
        );
        let pivots = match kind {
            UnitKind::Tank => error > 0.85 && (is_slow || is_final_slot || error > 1.9),
            UnitKind::Helicopter => {
                !keeps_facing
                    && error > 0.85
                    && (is_slow || is_final_slot || is_helipad_return || error > 1.5)
            }
            _ => false,
        };
        if !keeps_facing {
            let boost = if pivots { 1.35 } else { 1.0 };
            self.hull = turn_toward(self.hull, turn_target, cx.stats.turn_rate * boost * dt);
        }
        if pivots {
            self.flags |= UNIT_FLAG_MOVING;
            return;
        }
        let heading = if on_foot || keeps_facing {
            desired_heading
        } else if reversing_tank {
            wrap_angle(self.hull + std::f32::consts::PI)
        } else {
            self.hull
        };
        let error = wrap_angle(desired_heading - heading).abs();

        if is_final_slot
            && cx.dist <= full_speed * dt * 1.15
            && error < 0.90
            && cx.can_move_to(cx.target_x, cx.target_z)
        {
            (self.pos_x, self.pos_z) = (cx.target_x, cx.target_z);
            self.flags &= !UNIT_FLAG_MOVING;
            return;
        }

        let mut speed = full_speed * self.throttle;
        if reversing_tank {
            speed *= cx.vars.tank.reverse_speed_mult;
        } else if kind == UnitKind::Helicopter {
            speed *= crate::combat::helicopter_strafe_speed_mult(heading, self.hull);
        }
        if is_final_slot {
            // Slows down for a clean stop.
            let brake_r = (full_speed * 0.42).max(1.35);
            speed *= (cx.dist / brake_r).clamp(0.32, 1.0);
            speed *= (1.0 - (error - 0.35).max(0.0) / 0.65).clamp(0.25, 1.0);
        }
        if speed < full_speed * 0.12 && self.throttle < 0.5 {
            self.flags &= !UNIT_FLAG_MOVING;
            return;
        }
        self.flags |= UNIT_FLAG_MOVING;
        let (vx, vz) = (heading.cos() * speed, heading.sin() * speed);
        if !self.try_move(vx, vz) {
            self.slide(vx, vz, speed);
        }
    }

    /// Moves at the given velocity for this tick, if there is room.
    fn try_move(&mut self, vx: f32, vz: f32) -> bool {
        let cx = self.ctx;
        let x = (self.pos_x + vx * cx.dt).clamp(cx.min_b, cx.max_x);
        let z = (self.pos_z + vz * cx.dt).clamp(cx.min_b, cx.max_z);
        if !cx.can_move_to(x, z) {
            return false;
        }
        (self.pos_x, self.pos_z) = (x, z);
        (self.vel_x, self.vel_z) = (vx, vz);
        true
    }

    /// Moves along the terrain or building that is in the way.
    fn slide(&mut self, vx: f32, vz: f32, speed: f32) {
        let cx = self.ctx;
        let ahead = (self.pos_x + vx * cx.dt, self.pos_z + vz * cx.dt);
        let Some((off_x, off_z)) = self.direction_off_obstacle(ahead.0, ahead.1) else {
            self.flags &= !UNIT_FLAG_MOVING;
            return;
        };
        // Along it, towards where the flow field leads.
        let (along_x, along_z) = (-off_z, off_x);
        let sign = if along_x * self.steer_x + along_z * self.steer_z >= 0.0 {
            0.8 * speed
        } else {
            -0.8 * speed
        };
        let along = (along_x * sign, along_z * sign);
        let off = (off_x * speed * 0.5, off_z * speed * 0.5);
        let moved = self.try_move(along.0, along.1)
            || self.try_move(along.0 * 0.7 + off.0, along.1 * 0.7 + off.1)
            || self.try_move(vx, 0.0)
            || self.try_move(0.0, vz)
            || self.try_move(off.0, off.1);
        if !moved {
            self.flags &= !UNIT_FLAG_MOVING;
        }
    }

    /// Direction straight away from the terrain and buildings hit at `(x, z)`.
    fn direction_off_obstacle(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let cx = self.ctx;
        let radius = cx.my_r + cx.margin;
        let (tx, tz, _) = cx.terrain.footprint_clearance_vector(cx.kind, x, z, radius);
        let (bx, bz, _) = building_aabb_clearance_vector(cx.buildings, cx.spatial, x, z, radius);
        let (nx, nz) = (tx + bx, tz + bz);
        let len = nx.hypot(nz);
        (len > 1e-4).then_some((nx / len, nz / len))
    }
}
