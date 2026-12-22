//! Getting out when wedged between obstacles and allies.

use super::{Ctx, Steering};
use std::f32::consts::TAU;

impl Steering<'_> {
    /// When a ground unit is stuck or oscillates, looks for an open direction, commits to it for a
    /// while, and stands still if there is none.
    pub(super) fn escape_if_wedged(&mut self) {
        let Ctx {
            i,
            units,
            kind,
            is_formation_slot,
            dist,
            goal_dir_x,
            goal_dir_z,
            prev_escape_heading,
            prev_escape_ticks,
            prev_osc_ticks,
            prev_settle_ticks,
            ..
        } = self.ctx;
        if kind.is_air() || self.must_wait || (is_formation_slot && dist < 3.0) {
            return;
        }
        let (probe1, probe2) = self.escape_probes();
        if prev_settle_ticks > 0 {
            // Boxed-in settle cooldown: stay 100% still (`vel = 0`, zero jitter) until
            // cooldown ticks down or a periodic re-check discovers an open escape gap!
            let recheck = prev_settle_ticks == 1 || prev_settle_ticks.is_multiple_of(6);
            if recheck {
                if let Some(esc_ang) = self.find_pinch_escape() {
                    self.escape_heading = esc_ang;
                    self.escape_ticks = 44;
                    self.settle_ticks = 0;
                    self.wall_side = 0;
                    self.wall_ticks = 0;
                    self.steer_x = esc_ang.cos();
                    self.steer_z = esc_ang.sin();
                } else {
                    self.settle_ticks = prev_settle_ticks.saturating_sub(1).max(6);
                    self.must_wait = true;
                }
            } else {
                self.settle_ticks = prev_settle_ticks - 1;
                self.must_wait = true;
            }
        } else if prev_escape_ticks > 0 {
            let ex = prev_escape_heading.cos();
            let ez = prev_escape_heading.sin();
            // Release early ONLY once the true `goal_dir` corridor is completely clear
            // (3 depth probes: `probe1`, `probe2`, `probe2 * 1.55`) — NEVER abort escape
            // to follow a static flow field back into the fortified cluster we just fled!
            let goal_corridor_open = prev_escape_ticks <= 36
                && self.dir_clear(goal_dir_x, goal_dir_z, probe1)
                && self.dir_clear(goal_dir_x, goal_dir_z, probe2)
                && self.dir_clear(goal_dir_x, goal_dir_z, probe2 * 1.55);
            if goal_corridor_open {
                // Clear of the building/cluster corner: steer smoothly toward goal!
                self.steer_x = goal_dir_x;
                self.steer_z = goal_dir_z;
                self.escape_ticks = 0;
                self.wall_side = 0;
                self.wall_ticks = 0;
            } else if self.dir_clear(ex, ez, probe1) {
                self.steer_x = ex;
                self.steer_z = ez;
                self.escape_heading = prev_escape_heading;
                self.escape_ticks = prev_escape_ticks - 1;
                self.wall_side = 0;
                self.wall_ticks = 0;
            } else if let Some(esc_ang) = self.find_pinch_escape() {
                self.steer_x = esc_ang.cos();
                self.steer_z = esc_ang.sin();
                self.escape_heading = esc_ang;
                self.escape_ticks = 44;
                self.wall_side = 0;
                self.wall_ticks = 0;
            } else {
                self.escape_ticks = 0;
                self.settle_ticks = 12;
                self.must_wait = true;
            }
        } else if (self.wall_side == 0 && units.stuck_ticks.get(i).copied().unwrap_or(0) >= 10)
            || prev_osc_ticks
                >= if self.wall_side != 0 || is_formation_slot {
                    7
                } else {
                    4
                }
        {
            if let Some(esc_ang) = self.find_pinch_escape() {
                self.steer_x = esc_ang.cos();
                self.steer_z = esc_ang.sin();
                self.escape_heading = esc_ang;
                self.escape_ticks = 48;
                self.wall_side = 0;
                self.wall_ticks = 0;
            } else {
                // Completely boxed in on all 360° -> settle cleanly to vel=0 (0 vibration!)
                self.settle_ticks = 12;
                self.wall_side = 0;
                self.wall_ticks = 0;
                self.must_wait = true;
            }
        }
    }

    /// Distances at which a direction has to be clear.
    fn escape_probes(&self) -> (f32, f32) {
        let my_r = self.ctx.my_r;
        ((my_r * 2.0).max(1.1), (my_r * 4.2).max(2.3))
    }

    fn dir_clear(&self, ax: f32, az: f32, d: f32) -> bool {
        let cx = self.ctx;
        let Ctx {
            min_b,
            max_x,
            max_z,
            ..
        } = cx;
        let qx = (self.pos_x + ax * d).clamp(min_b, max_x);
        let qz = (self.pos_z + az * d).clamp(min_b, max_z);
        cx.can_move_to(qx, qz) && !cx.is_static_ally_at(qx, qz)
    }

    /// The best heading out of here, of 12.
    fn find_pinch_escape(&self) -> Option<f32> {
        let Ctx {
            i,
            units,
            goal_dir_x,
            goal_dir_z,
            ..
        } = self.ctx;
        let (probe1, probe2) = self.escape_probes();
        let prev_vx = units.vel_x[i];
        let prev_vz = units.vel_z[i];
        let prev_spd = (prev_vx * prev_vx + prev_vz * prev_vz).sqrt();
        let (pvx, pvz) = if prev_spd > 0.25 {
            (prev_vx / prev_spd, prev_vz / prev_spd)
        } else {
            (0.0, 0.0)
        };
        let probe3 = probe2 * 1.65;
        let probe4 = probe2 * 2.40;
        let mut best: Option<(f32, f32)> = None;
        // Pass 0: require 2-step clearance (`probe1` & `probe2`); Pass 1: `probe1` only
        for require_far in [true, false] {
            for k in 0..12 {
                let ang = (k as f32) * (TAU / 12.0);
                let ax = ang.cos();
                let az = ang.sin();
                if !self.dir_clear(ax, az, probe1) {
                    continue;
                }
                if require_far && !self.dir_clear(ax, az, probe2) {
                    continue;
                }
                // Reward genuinely deep open corridors (e.g. passing around a
                // 4x4 building + fortified cluster) and strongly align with true
                // `goal_dir` rather than the flow-field direction that led into the pinch!
                let mut depth_bonus = 0.0_f32;
                if self.dir_clear(ax, az, probe3) {
                    depth_bonus += 0.55;
                    if self.dir_clear(ax, az, probe4) {
                        depth_bonus += 0.55;
                    }
                }
                let goal_align = ax * goal_dir_x + az * goal_dir_z;
                let persist = ax * pvx + az * pvz;
                // Slight penalty for going straight back along the flow-field ray
                // when that direction differs from `goal_dir` and caused a pinch
                let ff_trap_pen = if (self.base_dir_x * goal_dir_x + self.base_dir_z * goal_dir_z)
                    < 0.65
                    && (ax * self.base_dir_x + az * self.base_dir_z) > 0.70
                {
                    -0.65
                } else {
                    0.0
                };
                let score = goal_align * 1.25 + persist * 0.25 + depth_bonus + ff_trap_pen;
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, ang));
                }
            }
            if best.is_some() {
                break;
            }
        }
        best.map(|(_, ang)| ang)
    }
}
