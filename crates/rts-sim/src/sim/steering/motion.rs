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
        // helicopters unless they flee.
        let retreating = units.heli_retreat_mode[i] != 0
            && matches!(
                cx.front_order,
                Some(UnitOrder::Move { .. } | UnitOrder::FormationSlot { .. })
            );
        let keeps_facing = units.no_target_ticks[i] < 12
            && (kind == UnitKind::Infantry || (kind == UnitKind::Helicopter && !retreating));

        // Vehicles turn on the spot before they set off or settle into a slot.
        let error = wrap_angle(desired_heading - self.hull).abs();
        let is_slow = units.vel_x[i].hypot(units.vel_z[i]) <= 0.25;
        let pivots = match kind {
            UnitKind::Tank => error > 0.85 && (is_slow || cx.is_formation_slot || error > 1.9),
            UnitKind::Helicopter => cx.is_formation_slot && !keeps_facing && error > 0.85,
            _ => false,
        };
        if !keeps_facing {
            let boost = if pivots { 1.35 } else { 1.0 };
            self.hull = turn_toward(self.hull, desired_heading, cx.stats.turn_rate * boost * dt);
        }
        if pivots {
            self.flags |= UNIT_FLAG_MOVING;
            return;
        }
        let heading = if on_foot || keeps_facing {
            desired_heading
        } else {
            self.hull
        };
        let error = wrap_angle(desired_heading - heading).abs();

        if cx.is_formation_slot
            && cx.dist <= full_speed * dt * 1.15
            && error < 0.90
            && cx.can_move_to(cx.target_x, cx.target_z)
        {
            (self.pos_x, self.pos_z) = (cx.target_x, cx.target_z);
            self.flags &= !UNIT_FLAG_MOVING;
            return;
        }

        let mut speed = full_speed * self.throttle;
        if kind == UnitKind::Helicopter {
            speed *= crate::combat::helicopter_strafe_speed_mult(heading, self.hull);
        }
        if cx.is_formation_slot {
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
        (len > 1e-4).then(|| (nx / len, nz / len))
    }
}
