//! Which way to go: along the flow field, but around units that are in the way.
//!
//! The unit looks at a fan of headings, works out when it would hit somebody along each, and
//! takes the best compromise between getting ahead and not running into anyone.

use super::contact::{can_make_way, crushes, is_fixed, kind_of, makes_way_for, TOUCHING};
use super::{is_on_field, Steering};
use crate::pathfind::{FlowRequest, NavLayer};

/// How far ahead units look, in seconds.
const HORIZON: f32 = 1.4;
/// Headings to try, in radians from the way they want to go. Right comes before left, so that
/// units that meet head-on both keep right.
const FAN: [f32; 11] = [
    0.0, 0.3, -0.3, 0.6, -0.6, 0.95, -0.95, 1.35, -1.35, 1.8, -1.8,
];

/// How much units stick to the way they went in the last tick.
const SMOOTHING: f32 = 2.2;

// What counts against a heading: running into somebody, leading away from the goal, and
// differing from the last one.
const DANGER_COST: f32 = 1.6;
const DETOUR_COST: f32 = 0.85;
const CHANGE_COST: f32 = 0.3;

/// Units slow down when they are this many seconds from running into somebody.
const BRAKE_TIME: f32 = 0.35;

/// Another unit that may be in the way, relative to this one.
#[derive(Clone, Copy, Default)]
struct Neighbor {
    x: f32,
    z: f32,
    vel_x: f32,
    vel_z: f32,
    reach: f32,
    /// How much it matters to avoid it: less if it will step aside.
    weight: f32,
    /// Pushing it is no use.
    is_fixed: bool,
    /// It wants to go the opposite way, so waiting for it is no use.
    is_oncoming: bool,
}

impl Neighbor {
    /// Seconds until contact at the given velocity, or `HORIZON` if that is later.
    fn time_to_contact(&self, vel_x: f32, vel_z: f32) -> f32 {
        let (vx, vz) = (vel_x - self.vel_x, vel_z - self.vel_z);
        let closing = self.x * vx + self.z * vz;
        if closing <= 0.0 {
            return HORIZON;
        }
        let gap_sq = self.x * self.x + self.z * self.z - self.reach * self.reach;
        if gap_sq <= 0.0 {
            // Already touching: only going straight at it counts.
            let along = closing * closing;
            let limit = 0.12 * (vx * vx + vz * vz) * (self.x * self.x + self.z * self.z);
            return if along > limit { 0.0 } else { HORIZON };
        }
        let speed_sq = vx * vx + vz * vz;
        let root = closing * closing - speed_sq * gap_sq;
        if root <= 0.0 {
            return HORIZON;
        }
        ((closing - root.sqrt()) / speed_sq).min(HORIZON)
    }
}

impl Steering<'_> {
    /// Sets the direction and the share of full speed to go at.
    pub(super) fn choose_direction(&mut self) {
        let (goal_x, goal_z) = self.direction_to_goal();
        let speed = self.ctx.stats.speed;
        self.want_x = goal_x * speed;
        self.want_z = goal_z * speed;
        self.avoid_others(goal_x, goal_z, speed);
    }

    /// Along the flow field, or straight there when the goal is near.
    fn direction_to_goal(&self) -> (f32, f32) {
        let cx = &self.ctx;
        let straight = (cx.goal_dir_x, cx.goal_dir_z);
        match NavLayer::for_unit(cx.kind) {
            Some(layer) if cx.dist > 1.5 => cx.flow_fields.sample_direction(&FlowRequest {
                layer,
                team: cx.my_team,
                from: (self.pos_x, self.pos_z),
                goal: (cx.target_x, cx.target_z),
            }),
            _ => straight,
        }
    }

    /// Picks the best heading near `(dir_x, dir_z)`.
    pub(super) fn avoid_others(&mut self, dir_x: f32, dir_z: f32, speed: f32) {
        let cx = self.ctx;
        let (neighbors, count) = self.neighbors(speed);
        let neighbors = &neighbors[..count];
        let layer = NavLayer::for_unit(cx.kind);
        let is_open = |x: f32, z: f32, reach: f32| {
            layer.is_none_or(|layer| {
                let (x, z) = (self.pos_x + x * reach, self.pos_z + z * reach);
                cx.flow_fields.is_open(cx.my_team, layer, x, z)
            })
        };
        let last_speed = self.ctx.units.steer_x[cx.i].hypot(self.ctx.units.steer_z[cx.i]);
        let last = if last_speed > 0.1 {
            (
                cx.units.steer_x[cx.i] / last_speed,
                cx.units.steer_z[cx.i] / last_speed,
            )
        } else {
            (dir_x, dir_z)
        };

        let mut best = (f32::MAX, dir_x, dir_z, HORIZON, HORIZON);
        for angle in FAN {
            let (sin, cos) = angle.sin_cos();
            let (x, z) = (dir_x * cos - dir_z * sin, dir_x * sin + dir_z * cos);
            // The flow field never leads into walls, but the ways beside it may.
            if angle != 0.0 && !(is_open(x, z, 1.0) && is_open(x, z, cx.my_r + 1.2)) {
                continue;
            }
            let mut danger = 0.0_f32;
            let mut contact = HORIZON;
            let mut wall = HORIZON;
            for n in neighbors {
                let time = n.time_to_contact(x * speed, z * speed);
                danger = danger.max((1.0 - time / HORIZON) * n.weight);
                // Those who step aside need a moment for it.
                contact = contact.min(if n.weight < 1.0 || n.is_oncoming {
                    time + 0.2
                } else {
                    time
                });
                if n.is_fixed {
                    wall = wall.min(time);
                }
            }
            let detour = 1.0 - cos;
            let change = 1.0 - (x * last.0 + z * last.1);
            let cost = danger * DANGER_COST + detour * DETOUR_COST + change * CHANGE_COST;
            if cost < best.0 - 1e-4 {
                best = (cost, x, z, contact, wall);
            }
            if danger == 0.0 && angle == 0.0 && change < 0.05 {
                break;
            }
        }
        // Turns gradually to a new way, unless that is a sharp turn anyway.
        let (x, z) = (best.1 + last.0 * SMOOTHING, best.2 + last.1 * SMOOTHING);
        let len = x.hypot(z);
        (self.steer_x, self.steer_z) = if best.1 * last.0 + best.2 * last.1 > -0.3 {
            (x / len, z / len)
        } else {
            (best.1, best.2)
        };
        // Better to wait than to push, but not forever: when two sides wait for each other,
        // somebody has to squeeze through.
        let patience = f32::from(cx.units.stuck_ticks[cx.i]) * cx.dt;
        let push = (patience - 0.4).clamp(0.0, 0.6);
        self.throttle = if cx.kind.is_air() {
            1.0
        } else {
            (best.3 / BRAKE_TIME)
                .max(push)
                .min(best.4 / BRAKE_TIME)
                .min(1.0)
        };
    }

    fn neighbors(&self, speed: f32) -> ([Neighbor; 24], usize) {
        let cx = self.ctx;
        let units = cx.units;
        let mut found = [Neighbor::default(); 24];
        let mut count = 0;
        let look = cx.my_r + 1.0 + speed * HORIZON * 0.9;
        cx.for_each_neighbour(self.pos_x, self.pos_z, look, |j| {
            if j == cx.i || count == found.len() || !is_on_field(units.flags[j]) {
                return;
            }
            if crushes(units, cx.i, j) {
                return;
            }
            let (x, z) = (units.pos_x[j] - self.pos_x, units.pos_z[j] - self.pos_z);
            if x * x + z * z > look * look {
                return;
            }
            // Those with orders of their own avoid this unit as much as it avoids them.
            let steps_aside = can_make_way(units, j) && makes_way_for(units, j, cx.i);
            // Squeezes past those who stand still, but leaves others some room for error.
            let ease = if is_fixed(units, j) { -0.1 } else { 0.06 };
            found[count] = Neighbor {
                x,
                z,
                vel_x: units.vel_x[j],
                vel_z: units.vel_z[j],
                reach: (cx.my_r + kind_of(units, j).radius()) * (TOUCHING + ease),
                weight: if steps_aside { 0.35 } else { 1.0 },
                is_fixed: is_fixed(units, j),
                is_oncoming: units.want_x[j] * self.want_x + units.want_z[j] * self.want_z
                    < -0.3 * speed * speed,
            };
            count += 1;
        });
        (found, count)
    }
}
