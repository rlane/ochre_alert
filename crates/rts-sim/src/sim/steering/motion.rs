//! Turning and driving in the chosen direction.

use super::arrival::Crowd;
use super::{is_dug_in, is_on_field, Ctx, Steering};
use crate::sim::footprint::building_aabb_clearance_vector;
use crate::types::*;

/// The movement the unit would like to make this tick.
struct Drive {
    speed: f32,
    move_heading: f32,
    /// Infantry who fight keep facing their target while they walk.
    inf_combat_facing: bool,
    vx: f32,
    vz: f32,
}

/// Allies that slowed this unit down.
#[derive(Default)]
struct Contact {
    blocked: bool,
    blocked_by_static: bool,
    /// Direction to the first of them.
    normal: Option<(f32, f32)>,
}

impl Steering<'_> {
    /// Turns towards the steering direction, then snaps into the slot, pivots or rolls.
    pub(super) fn drive(&mut self, crowd: &Crowd, stepping_aside_for_tank: bool) {
        let cx = self.ctx;
        let Ctx {
            i,
            units,
            terrain,
            dt,
            kind,
            front_order,
            is_formation_slot,
            formation_facing,
            target_x,
            target_z,
            dist,
            ..
        } = cx;
        let desired_heading = self.steer_z.atan2(self.steer_x);
        let cell = terrain.cell_at_world(self.pos_x, self.pos_z);
        let base_speed =
            self.ctx.stats.speed * cell.speed_multiplier(kind) * cx.suppressed_speed_mult();

        // Infantry keep facing their active/recent combat target (even while walking
        // backwards or strafing!) and smoothly turn back to movement velocity after
        // 12 ticks (0.6 s) without a combat target. Foot soldiers step immediately
        // along `desired_heading` (no vehicle-style U-turn overshoot).
        let inf_combat_facing = kind == UnitKind::Infantry && units.no_target_ticks[i] < 12;
        let heli_retreating = kind == UnitKind::Helicopter
            && units.heli_retreat_mode[i] != 0
            && matches!(
                front_order,
                Some(UnitOrder::Move { .. } | UnitOrder::FormationSlot { .. })
            );
        let heli_combat_facing =
            kind == UnitKind::Helicopter && units.no_target_ticks[i] < 12 && !heli_retreating;
        let pre_heading_err = wrap_angle(desired_heading - self.hull).abs();
        let tank_zero_vel =
            (units.vel_x[i] * units.vel_x[i] + units.vel_z[i] * units.vel_z[i]) <= 0.25 * 0.25;
        // #17: Tanks smoothly pivot in place when stopped (`vel <= 0.25`), settling
        // into a FormationSlot, OR facing into a friendly wall/sandbag while
        // initiating a wall-bypass turn!
        let pivoting_in_place = (kind == UnitKind::Tank
            && ((pre_heading_err > 0.85
                && self.wall_side == 0
                && (tank_zero_vel || is_formation_slot))
                || (self.wall_side != 0 && pre_heading_err > 1.35)))
            || (is_formation_slot
                && kind == UnitKind::Helicopter
                && !heli_combat_facing
                && pre_heading_err > 0.85);
        let turn_rate = if (pivoting_in_place && is_formation_slot) || self.wall_side != 0 {
            self.ctx.stats.turn_rate * 1.35
        } else {
            self.ctx.stats.turn_rate
        };
        // Foot soldiers stepping sideways for an allied Tank strafe smoothly without
        // spinning their torso 180° back and forth (0 angular thrash).
        let sidestepping_for_armor =
            stepping_aside_for_tank && matches!(kind, UnitKind::Infantry | UnitKind::Engineer);
        if !inf_combat_facing && !heli_combat_facing && !sidestepping_for_armor {
            self.hull = turn_toward(self.hull, desired_heading, turn_rate * dt);
        }
        let move_heading = match kind {
            UnitKind::Infantry | UnitKind::Engineer => desired_heading,
            UnitKind::Tank => self.hull,
            UnitKind::Helicopter => {
                if heli_combat_facing {
                    // Strafe/reverse along `desired_heading` while nose stays locked on target
                    desired_heading
                } else {
                    self.hull
                }
            }
        };

        // FormationSlot exact arrival snap & smooth deceleration (0 overshoot, 0 orbiting)
        let post_heading_err = wrap_angle(desired_heading - self.hull).abs();
        if is_formation_slot
            && dist <= base_speed * dt * 1.15
            && (matches!(kind, UnitKind::Infantry | UnitKind::Engineer)
                || heli_combat_facing
                || post_heading_err < 0.90)
            && cx.can_move_to(target_x, target_z)
        {
            self.pos_x = target_x;
            self.pos_z = target_z;
            if let Some(slot_facing) = formation_facing {
                if !inf_combat_facing && !heli_combat_facing {
                    self.hull = turn_toward(self.hull, slot_facing, self.ctx.stats.turn_rate * dt);
                }
            }
            // Hold slot quietly for 1+ ticks until nearby teammates finish passing
            self.flags &= !UNIT_FLAG_MOVING;
        } else if pivoting_in_place {
            // Tracked Tank / Helicopter pivots cleanly on the spot before rolling out
            // (prevents wide U-turn arcs & neighbor collisions on 90°/180° turns).
            self.flags |= UNIT_FLAG_MOVING;
            self.yielding_to_ally = true;
        } else {
            let mut speed = base_speed;
            if kind == UnitKind::Helicopter {
                // Slower off-axis strafing/reversing when moving away from helicopter nose facing
                speed *= crate::combat::helicopter_strafe_speed_mult(move_heading, self.hull);
            }
            if is_formation_slot {
                // Decelerate smoothly in the final 1.35 tiles for crisp slot settling
                let decel_r = (base_speed * 0.42).max(1.35);
                if dist < decel_r {
                    speed *= (dist / decel_r).clamp(0.32, 1.0);
                }
                // Slow forward roll while finishing a medium vehicle turn
                if matches!(kind, UnitKind::Tank | UnitKind::Helicopter) && post_heading_err > 0.35
                {
                    speed *= (1.0 - (post_heading_err - 0.35) / 0.65).clamp(0.25, 1.0);
                }
            }

            let mut drive = Drive {
                speed,
                move_heading,
                inf_combat_facing,
                vx: move_heading.cos() * speed,
                vz: move_heading.sin() * speed,
            };
            let contact = self.match_ally_velocity(&mut drive);
            self.roll(drive, &contact, crowd);
        }
    }

    /// Kill vibration via convoy velocity matching: clamp inward closing speed toward
    /// any adjacent friendly unit to at most that ally's outward speed (0 if stationary)!
    fn match_ally_velocity(&self, drive: &mut Drive) -> Contact {
        let cx = self.ctx;
        let Ctx {
            i,
            units,
            kind,
            my_team,
            my_r,
            is_formation_slot,
            ..
        } = cx;
        let mut contact = Contact::default();
        let damp_inward = |oi: usize| {
            if oi == i || units.team[oi] != my_team {
                return;
            }
            let of = units.flags[oi];
            if !is_on_field(of) {
                return;
            }
            let ko = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
            let contact_mult = if is_formation_slot {
                // Slightly tighter active-transit clearance so units pass smoothly
                // between adjacent formation columns without wedging; friendly Tanks
                // roll smoothly past allied Infantry who step aside and re-seat.
                if kind == UnitKind::Tank
                    && matches!(ko, UnitKind::Infantry | UnitKind::Engineer)
                    && !is_dug_in(of)
                {
                    1.06
                } else if kind == UnitKind::Tank && ko == UnitKind::Tank {
                    1.24
                } else {
                    1.28
                }
            } else if kind == UnitKind::Tank && ko == UnitKind::Tank {
                1.39
            } else {
                1.43
            };
            let contact_r = (my_r + ko.radius()) * contact_mult;
            let ax = units.pos_x[oi] - self.pos_x;
            let az = units.pos_z[oi] - self.pos_z;
            let d_sq = ax * ax + az * az;
            if d_sq > 1e-6 && d_sq < contact_r * contact_r {
                let d = d_sq.sqrt();
                let nx = ax / d;
                let nz = az / d;
                let vn = drive.vx * nx + drive.vz * nz;
                let ally_vn = (units.vel_x[oi] * nx + units.vel_z[oi] * nz).max(0.0);
                if vn > ally_vn {
                    let excess = vn - ally_vn;
                    drive.vx -= nx * excess;
                    drive.vz -= nz * excess;
                    contact.blocked = true;
                    if is_dug_in(of) {
                        contact.blocked_by_static = true;
                    }
                    if contact.normal.is_none() {
                        contact.normal = Some((nx, nz));
                    }
                }
            }
        };
        cx.for_each_neighbour(self.pos_x, self.pos_z, my_r * 3.0 + 1.5, damp_inward);

        contact
    }

    fn roll(&mut self, mut drive: Drive, contact: &Contact, crowd: &Crowd) {
        let cx = self.ctx;
        let Ctx {
            i,
            units,
            dt,
            min_b,
            max_x,
            max_z,
            kind,
            my_r,
            is_move_like,
            is_formation_slot,
            dist,
            goal_dir_x,
            goal_dir_z,
            ..
        } = cx;
        let speed = drive.speed;
        // If a FormationSlot, Wall-Bypass, or in-transit Move unit (`dist > crowd.radius`)
        // got head-on blocked by a friendly ally, apply a smooth tangential courtesy
        // slide (trying BOTH sides if the preferred side is occupied by a static ally!)
        // so tracked Tanks glide around scattered sandbags instead of freezing!
        let mut eff_speed_sq = drive.vx * drive.vx + drive.vz * drive.vz;
        if (is_formation_slot || self.wall_side != 0 || (is_move_like && dist > crowd.radius))
            && contact.blocked
            && eff_speed_sq < (speed * 0.40) * (speed * 0.40)
        {
            if self.wall_side != 0 {
                drive.vx = self.steer_x * speed * 0.72;
                drive.vz = self.steer_z * speed * 0.72;
                eff_speed_sq = drive.vx * drive.vx + drive.vz * drive.vz;
            } else if let Some((nx, nz)) = contact.normal {
                let tx = -nz;
                let tz = nx;
                let g_dot = tx * goal_dir_x + tz * goal_dir_z;
                let pref_sign = if g_dot.abs() > 0.12 {
                    g_dot.signum()
                } else if (units.ids[i] & 1) == 0 {
                    1.0
                } else {
                    -1.0
                };
                let signs: &[f32] = if contact.blocked_by_static {
                    &[pref_sign, -pref_sign]
                } else {
                    &[pref_sign]
                };
                for &sign in signs {
                    let probe_x =
                        (self.pos_x + tx * sign * (my_r * 1.6).max(0.9)).clamp(min_b, max_x);
                    let probe_z =
                        (self.pos_z + tz * sign * (my_r * 1.6).max(0.9)).clamp(min_b, max_z);
                    if is_formation_slot
                        || (cx.can_move_to(probe_x, probe_z)
                            && !cx.is_static_ally_at(probe_x, probe_z))
                    {
                        drive.vx = tx * sign * speed * 0.65;
                        drive.vz = tz * sign * speed * 0.65;
                        eff_speed_sq = drive.vx * drive.vx + drive.vz * drive.vz;
                        if kind == UnitKind::Tank && contact.blocked_by_static {
                            self.hull = turn_toward(
                                self.hull,
                                (tz * sign).atan2(tx * sign),
                                self.ctx.stats.turn_rate * 1.35 * dt,
                            );
                        }
                        break;
                    }
                }
            }
        }

        if eff_speed_sq < (speed * 0.35) * (speed * 0.35) {
            // Wedged behind allies with no clear tangential path -> stop cleanly (0 vibration).
            // IMPORTANT (tick-75298 fix): only treat as polite `yielding_to_ally` when
            // blocked by a MOVING ally! When frozen against a static/fortified ally, keep
            // `yielding_to_ally = false` so stuck/pinch escape fires within 0.5s!
            self.flags &= !UNIT_FLAG_MOVING;
            self.yielding_to_ally = contact.blocked && !contact.blocked_by_static;
            if contact.blocked
                && is_move_like
                && dist <= crowd.radius
                && crowd.blocking_allies > 0
                && self.wall_side == 0
            {
                self.reached_goal = true;
            }
            return;
        }

        let cand_x = (self.pos_x + drive.vx * dt).clamp(min_b, max_x);
        let cand_z = (self.pos_z + drive.vz * dt).clamp(min_b, max_z);

        if cx.can_move_to(cand_x, cand_z) {
            self.pos_x = cand_x;
            self.pos_z = cand_z;
            self.vel_x = drive.vx;
            self.vel_z = drive.vz;
            self.flags |= UNIT_FLAG_MOVING;
        } else {
            let slid = self.slide_along_obstacle(&drive, cand_x, cand_z)
                || self.slide_at_angle(&drive)
                || self.step_off_obstacle(&drive, cand_x, cand_z);
            if !slid {
                self.slide_along_axis(&drive, cand_x, cand_z);
            }
        }
    }

    /// Direction straight away from the terrain and buildings hit at `(x, z)`.
    fn direction_off_obstacle(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let Ctx {
            buildings,
            terrain,
            spatial,
            kind,
            my_r,
            margin,
            ..
        } = self.ctx;
        let radius = my_r + margin;
        let (tx, tz, t_viol) = terrain.footprint_clearance_vector(kind, x, z, radius);
        let (bx, bz, b_viol) = building_aabb_clearance_vector(buildings, spatial, x, z, radius);
        let (nx, nz) = (tx + bx, tz + bz);
        let nlen = (nx * nx + nz * nz).sqrt();
        ((t_viol > 0 || b_viol > 0) && nlen > 1e-4).then(|| (nx / nlen, nz / nlen))
    }

    /// A lone tree or corner that clips one flank blocks every slide, since each still moves
    /// forward a little. Steps straight off it before trying again.
    fn step_off_obstacle(&mut self, drive: &Drive, cand_x: f32, cand_z: f32) -> bool {
        let cx = self.ctx;
        let min_speed = drive.speed * 0.2;
        let can_slide_along_axis = (cx.can_move_to(cand_x, self.pos_z)
            && drive.vx.abs() > min_speed)
            || (cx.can_move_to(self.pos_x, cand_z) && drive.vz.abs() > min_speed);
        if cx.kind.is_air() || can_slide_along_axis {
            return false;
        }
        let Some((ux, uz)) = self.direction_off_obstacle(cand_x, cand_z) else {
            return false;
        };
        let (vx, vz) = (ux * drive.speed * 0.5, uz * drive.speed * 0.5);
        let x = (self.pos_x + vx * cx.dt).clamp(cx.min_b, cx.max_x);
        let z = (self.pos_z + vz * cx.dt).clamp(cx.min_b, cx.max_z);
        if !cx.can_move_to(x, z) || cx.is_static_ally_at(x, z) {
            return false;
        }
        (self.pos_x, self.pos_z) = (x, z);
        (self.vel_x, self.vel_z) = (vx, vz);
        self.flags |= UNIT_FLAG_MOVING;
        true
    }

    /// Slides along the obstacle hit at `(cand_x, cand_z)`: the wall of a building, or a river bank.
    fn slide_along_obstacle(&mut self, drive: &Drive, cand_x: f32, cand_z: f32) -> bool {
        let cx = self.ctx;
        let Ctx {
            i,
            units,
            dt,
            min_b,
            max_x,
            max_z,
            kind,
            goal_dir_x,
            goal_dir_z,
            ..
        } = cx;
        if kind.is_air() {
            return false;
        }
        let speed = drive.speed;

        if let Some((ux, uz)) = self.direction_off_obstacle(cand_x, cand_z) {
            // Remove inward component along obstacle normal (-u)
            let vn = drive.vx * ux + drive.vz * uz;
            let mut pvx = if vn < 0.0 {
                drive.vx - ux * vn
            } else {
                drive.vx
            };
            let mut pvz = if vn < 0.0 {
                drive.vz - uz * vn
            } else {
                drive.vz
            };
            let p_len = (pvx * pvx + pvz * pvz).sqrt();
            if p_len < speed * 0.25 {
                // Head-on impact: pick tangent aligned with previous
                // velocity / bypass side / goal so we glide consistently.
                let tan_x = -uz;
                let tan_z = ux;
                let ref_x =
                    if units.vel_x[i] * units.vel_x[i] + units.vel_z[i] * units.vel_z[i] > 0.25 {
                        units.vel_x[i]
                    } else {
                        goal_dir_x
                    };
                let ref_z =
                    if units.vel_x[i] * units.vel_x[i] + units.vel_z[i] * units.vel_z[i] > 0.25 {
                        units.vel_z[i]
                    } else {
                        goal_dir_z
                    };
                let t_sign = if tan_x * ref_x + tan_z * ref_z >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                pvx = tan_x * t_sign * speed * 0.85;
                pvz = tan_z * t_sign * speed * 0.85;
            } else {
                let scale = (speed * 0.85) / p_len;
                pvx *= scale;
                pvz *= scale;
            }
            let sx = (self.pos_x + pvx * dt).clamp(min_b, max_x);
            let sz = (self.pos_z + pvz * dt).clamp(min_b, max_z);
            if cx.can_move_to(sx, sz) && !cx.is_static_ally_at(sx, sz) {
                self.pos_x = sx;
                self.pos_z = sz;
                self.vel_x = pvx;
                self.vel_z = pvz;
                let ang = pvz.atan2(pvx);
                if !drive.inf_combat_facing {
                    self.hull = turn_toward(self.hull, ang, self.ctx.stats.turn_rate * dt);
                }
                self.flags |= UNIT_FLAG_MOVING;
                return true;
            }
        }

        false
    }

    /// Tries ever wider angles to both sides.
    fn slide_at_angle(&mut self, drive: &Drive) -> bool {
        let cx = self.ctx;
        let Ctx {
            i,
            units,
            dt,
            min_b,
            max_x,
            max_z,
            ..
        } = cx;
        let Drive {
            speed,
            move_heading,
            ..
        } = *drive;
        // Order slide probes by current velocity/bypass consistency so
        // wall-sliding never flips +/- tick-to-tick!
        let prefer_pos = if self.wall_side != 0 {
            self.wall_side > 0
        } else {
            let cross = move_heading.cos() * units.vel_z[i] - move_heading.sin() * units.vel_x[i];
            if cross.abs() > 0.15 {
                cross > 0.0
            } else {
                (units.ids[i] & 1) == 0
            }
        };
        let slide_mags: [f32; 4] = [0.35, 0.72, 1.12, 1.48];
        let first_s = if prefer_pos { 1.0_f32 } else { -1.0_f32 };
        for &mag in &slide_mags {
            for &s in &[first_s, -first_s] {
                let ang = move_heading + mag * s;
                let svx = ang.cos() * speed * 0.85;
                let svz = ang.sin() * speed * 0.85;
                let sx = (self.pos_x + svx * dt).clamp(min_b, max_x);
                let sz = (self.pos_z + svz * dt).clamp(min_b, max_z);
                if cx.can_move_to(sx, sz) && !cx.is_static_ally_at(sx, sz) {
                    self.pos_x = sx;
                    self.pos_z = sz;
                    self.vel_x = svx;
                    self.vel_z = svz;
                    if !drive.inf_combat_facing {
                        self.hull = turn_toward(self.hull, ang, self.ctx.stats.turn_rate * dt);
                    }
                    self.flags |= UNIT_FLAG_MOVING;
                    return true;
                }
            }
        }

        false
    }

    /// Last resort: moves along one axis only, or back inside if already grazing an edge.
    fn slide_along_axis(&mut self, drive: &Drive, cand_x: f32, cand_z: f32) {
        let cx = self.ctx;
        let Ctx {
            buildings,
            terrain,
            spatial,
            dt,
            min_b,
            max_x,
            max_z,
            kind,
            my_r,
            margin,
            ..
        } = cx;
        let speed = drive.speed;
        if cx.can_move_to(cand_x, self.pos_z) {
            self.pos_x = cand_x;
            self.vel_x = drive.vx;
            self.flags |= UNIT_FLAG_MOVING;
        } else if cx.can_move_to(self.pos_x, cand_z) {
            self.pos_z = cand_z;
            self.vel_z = drive.vz;
            self.flags |= UNIT_FLAG_MOVING;
        } else if !cx.can_move_to(self.pos_x, self.pos_z) {
            // Currently grazing an edge (e.g. legacy checkpoint): steer smoothly inland
            let (tx, tz, _) =
                terrain.footprint_clearance_vector(kind, self.pos_x, self.pos_z, my_r + margin);
            let (bx, bz, _) = building_aabb_clearance_vector(
                buildings,
                spatial,
                self.pos_x,
                self.pos_z,
                my_r + margin,
            );
            let vx = tx + bx;
            let vz = tz + bz;
            let vlen = (vx * vx + vz * vz).sqrt();
            if vlen > 1e-4 {
                let svx = (vx / vlen) * speed * 0.75;
                let svz = (vz / vlen) * speed * 0.75;
                self.pos_x = (self.pos_x + svx * dt).clamp(min_b, max_x);
                self.pos_z = (self.pos_z + svz * dt).clamp(min_b, max_z);
                self.vel_x = svx;
                self.vel_z = svz;
                self.flags |= UNIT_FLAG_MOVING;
            } else {
                self.flags &= !UNIT_FLAG_MOVING;
            }
        } else {
            self.flags &= !UNIT_FLAG_MOVING;
        }
    }
}
