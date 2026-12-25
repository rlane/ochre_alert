//! What units without orders do: make way for those with orders, then go back to their post.

use super::contact::{can_make_way, comfortable, kind_of, makes_way_for, MAX_WAY_RANK};
use super::{is_on_field, Steering};
use crate::types::*;

/// How long nobody must have wanted to pass before a unit goes back.
const CALM_TICKS: u8 = 30;
/// The farthest that units go from their post to make way.
const MAX_WAY: f32 = 6.0;

impl Steering<'_> {
    /// Steps aside if somebody wants to pass. Returns whether anybody did.
    pub(super) fn make_way(&mut self) -> bool {
        let cx = self.ctx;
        let (i, units) = (cx.i, cx.units);
        if cx.kind.is_air() || !can_make_way(units, i) {
            return false;
        }
        let from_post = (self.pos_x - units.post_x[i]).hypot(self.pos_z - units.post_z[i]);
        if from_post > MAX_WAY && units.order_queue[i].is_empty() {
            return false;
        }
        let (mut away_x, mut away_z) = (0.0_f32, 0.0_f32);
        let mut rank = MAX_WAY_RANK;
        cx.for_each_neighbour(self.pos_x, self.pos_z, cx.my_r + 6.0, |j| {
            // A unit that is making way itself only heeds those with more right of way.
            let my_rank = if units.way_rank[i] == 0 {
                u8::MAX
            } else {
                units.way_rank[i]
            };
            if j == i
                || !is_on_field(units.flags[j])
                || !makes_way_for(units, i, j)
                || units.way_rank[j] >= my_rank
            {
                return;
            }
            let (want_x, want_z) = (units.want_x[j], units.want_z[j]);
            let speed = want_x.hypot(want_z);
            let (dir_x, dir_z) = (want_x / speed, want_z / speed);
            let (x, z) = (self.pos_x - units.pos_x[j], self.pos_z - units.pos_z[j]);
            let ahead = x * dir_x + z * dir_z;
            let side = z * dir_x - x * dir_z;
            let width = (cx.my_r + kind_of(units, j).radius()) * 1.25;
            if ahead < 0.0 || ahead > width + speed * 0.7 || side.abs() > width {
                return;
            }
            // Off to the side it is already on, and a bit along with whoever is passing.
            let sign = if side.abs() > 0.05 {
                side.signum()
            } else if units.ids[i] & 1 == 0 {
                1.0
            } else {
                -1.0
            };
            let urgency = 1.0 / (0.5 + ahead);
            away_x += (-dir_z * sign + dir_x * 0.1) * urgency;
            away_z += (dir_x * sign + dir_z * 0.1) * urgency;
            rank = rank.min(units.way_rank[j] + 1);
        });
        // Nobody asks, or they ask for opposite things.
        if away_x.hypot(away_z) < 1e-3 {
            return false;
        }
        // Between two who want to pass, keeps going the way it chose first.
        if units.calm_ticks[i] == 0 && units.way_rank[i] != 0 {
            away_x += units.steer_x[i];
            away_z += units.steer_z[i];
        }
        let len = away_x.hypot(away_z);
        if len < 1e-3 {
            return false;
        }
        self.way_rank = rank;
        self.calm_ticks = 0;
        let speed = cx.stats.speed;
        let (x, z) = (away_x / len, away_z / len);
        self.want_x = x * speed;
        self.want_z = z * speed;
        self.avoid_others(x, z, speed);
        true
    }

    /// Goes back to where the last order left the unit, once nobody wants to pass any more.
    pub(super) fn return_to_post(&mut self) {
        let cx = self.ctx;
        let (i, units) = (cx.i, cx.units);
        self.calm_ticks = units.calm_ticks[i].saturating_add(1);
        let (x, z) = (units.post_x[i] - self.pos_x, units.post_z[i] - self.pos_z);
        let dist = x.hypot(z);
        // Not worth it for a small push, and hopeless if somebody keeps the place occupied.
        let is_returning = units.way_rank[i] == MAX_WAY_RANK;
        let gives_up = dist > 2.0 * MAX_WAY || self.calm_ticks == u8::MAX;
        let close_enough = match cx.kind {
            _ if !is_returning => 0.5,
            // Tanks can't step sideways.
            UnitKind::Tank => 0.4,
            _ => 0.05,
        };
        if cx.kind.is_air() || dist < close_enough || gives_up {
            self.stay_here();
            self.post = Some((self.pos_x, self.pos_z));
            return;
        }
        if self.calm_ticks < CALM_TICKS || self.is_post_taken() {
            self.stay_here();
            return;
        }
        self.way_rank = MAX_WAY_RANK;
        let speed = cx.stats.speed;
        self.avoid_others(x / dist, z / dist, speed);
        if self.throttle < 0.5 {
            // Somebody is in the way. Tries again later, unless this is about as good.
            self.stay_here();
            self.calm_ticks = 0;
            if dist < 1.2 {
                self.post = Some((self.pos_x, self.pos_z));
            }
            return;
        }
        self.throttle = self.throttle.min(dist / (speed * cx.dt));
        self.drive();
    }

    fn stay_here(&mut self) {
        let cx = self.ctx;
        self.flags &= !UNIT_FLAG_MOVING;
        let facing = cx.units.post_heading[cx.i];
        if !cx.kind.is_air() && cx.units.no_target_ticks[cx.i] >= 12 {
            self.hull = turn_toward(self.hull, facing, cx.stats.turn_rate * cx.dt);
        }
    }

    fn is_post_taken(&self) -> bool {
        let cx = self.ctx;
        let units = cx.units;
        let (x, z) = (units.post_x[cx.i], units.post_z[cx.i]);
        let mut taken = false;
        cx.for_each_neighbour(x, z, cx.my_r + 2.0, |j| {
            let kind = kind_of(units, j);
            let reach = (cx.my_r + kind.radius()) * comfortable(cx.kind, kind, true) * 0.95;
            taken |= j != cx.i
                && is_on_field(units.flags[j])
                && (units.pos_x[j] - x).hypot(units.pos_z[j] - z) < reach;
        });
        taken
    }
}
