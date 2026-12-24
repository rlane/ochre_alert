//! Which way to go: along the flow field, but around allies who are in the way.

use super::arrival::Crowd;
use super::{is_dug_in, is_on_field, Ctx, Steering};
use crate::pathfind::NavLayer;
use crate::types::*;
use crate::wall_pathing::{scan_friendly_wall_flank, FlankBypassPlan, FlankScanResult};

/// The closest ally ahead that is slower than this unit, or coming towards it.
#[derive(Clone, Copy)]
struct Blocker {
    d_sq: f32,
    stationary: bool,
    /// Part of a line of units that won't move out of the way.
    static_wall: bool,
    oncoming: bool,
    to_x: f32,
    to_z: f32,
}

/// An allied tank about to drive through this foot soldier.
#[derive(Clone, Copy)]
struct IncomingTank {
    d_sq: f32,
    vel_x: f32,
    vel_z: f32,
}

impl Steering<'_> {
    /// Sets the steering direction. Returns whether the unit is stepping out of the way of a tank.
    pub(super) fn choose_direction(&mut self, crowd: &Crowd) -> bool {
        let Ctx {
            kind,
            is_formation_slot,
            dist,
            prev_wall_side,
            prev_wall_ticks,
            ..
        } = self.ctx;

        (self.base_dir_x, self.base_dir_z) = self.direction_to_goal();
        self.steer_x = self.base_dir_x;
        self.steer_z = self.base_dir_z;
        let (blocker, incoming_tank) = self.keep_distance();

        if let Some(tank) = incoming_tank {
            self.sidestep_tank(&tank);
        } else if let Some(blocker) = blocker {
            self.pass_blocker(&blocker, crowd);
        } else if !kind.is_air()
            && prev_wall_ticks > 0
            && prev_wall_side != 0
            && (!is_formation_slot || dist > 3.5)
        {
            self.round_wall_end();
        }

        let slen = (self.steer_x * self.steer_x + self.steer_z * self.steer_z).sqrt();
        if slen > 1e-4 {
            self.steer_x /= slen;
            self.steer_z /= slen;
        }
        incoming_tank.is_some()
    }

    /// Along the flow field, or straight there when the goal is near.
    fn direction_to_goal(&self) -> (f32, f32) {
        let Ctx {
            terrain,
            flow_fields,
            kind,
            my_r,
            target_x,
            target_z,
            dist_sq,
            goal_dir_x,
            goal_dir_z,
            prev_wall_ticks,
            ..
        } = self.ctx;
        if let Some(layer) = NavLayer::for_unit(kind) {
            if dist_sq > 9.0
                && (prev_wall_ticks == 0
                    || !terrain.is_unit_footprint_passable(
                        kind,
                        self.pos_x + goal_dir_x * (my_r * 2.5),
                        self.pos_z + goal_dir_z * (my_r * 2.5),
                        kind.footprint_clearance_margin(),
                    ))
            {
                flow_fields
                    .sample_direction(layer, self.pos_x, self.pos_z, target_x, target_z, terrain)
            } else {
                (goal_dir_x, goal_dir_z)
            }
        } else {
            (goal_dir_x, goal_dir_z)
        }
    }

    /// Steers away from units that are too close, and looks for those in the way.
    fn keep_distance(&mut self) -> (Option<Blocker>, Option<IncomingTank>) {
        let cx = self.ctx;
        let Ctx {
            i,
            units,
            kind,
            my_team,
            my_r,
            is_formation_slot,
            dist,
            ..
        } = cx;
        let sep_r = (my_r * 3.0).max(2.0);
        let mut sep_x = 0.0_f32;
        let mut sep_z = 0.0_f32;
        let mut blocker: Option<Blocker> = None;
        let mut incoming_tank: Option<IncomingTank> = None;
        cx.for_each_neighbour(self.pos_x, self.pos_z, sep_r + 1.8, |oi| {
            if oi == i {
                return;
            }
            let of = units.flags[oi];
            if !is_on_field(of) {
                return;
            }
            let kind_o = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
            let same_team = units.team[oi] == my_team;
            // Tanks stay on course to crush unfortified enemy Infantry/Engineers
            if kind == UnitKind::Tank
                && !same_team
                && matches!(kind_o, UnitKind::Infantry | UnitKind::Engineer)
                && (of & UNIT_FLAG_FORTIFIED) == 0
            {
                return;
            }
            let to_x = units.pos_x[oi] - self.pos_x;
            let to_z = units.pos_z[oi] - self.pos_z;
            let d_sq = to_x * to_x + to_z * to_z;
            if same_team
                && incoming_tank.is_none_or(|t| d_sq < t.d_sq)
                && self.is_in_path_of_tank(oi, kind_o, to_x, to_z, d_sq)
            {
                incoming_tank = Some(IncomingTank {
                    d_sq,
                    vel_x: units.vel_x[oi],
                    vel_z: units.vel_z[oi],
                });
            }
            let pair_mult = self.separation_mult(kind_o, same_team, of);
            let pair_r = (my_r + kind_o.radius()) * pair_mult;
            if d_sq > 1e-4 && d_sq < pair_r * pair_r {
                let d = d_sq.sqrt();
                let push = (pair_r - d) / pair_r;
                sep_x -= (to_x / d) * push;
                sep_z -= (to_z / d) * push;
            }

            if same_team && blocker.is_none_or(|b| d_sq < b.d_sq) {
                blocker = self.as_blocker(oi, kind_o, to_x, to_z, d_sq).or(blocker);
            }
        });

        // Cap separation bias so units glide smoothly without oscillating; fade separation
        // gently in the final 1.2 tiles of a FormationSlot so settled neighbors don't pull off-slot.
        let sep_len = (sep_x * sep_x + sep_z * sep_z).sqrt();
        if sep_len > 0.45 {
            sep_x *= 0.45 / sep_len;
            sep_z *= 0.45 / sep_len;
        }
        let sep_weight = if is_formation_slot && dist < 1.6 {
            0.40 * (dist / 1.6).clamp(0.15, 1.0)
        } else {
            0.40
        };
        self.steer_x += sep_x * sep_weight;
        self.steer_z += sep_z * sep_weight;

        (blocker, incoming_tank)
    }

    /// Whether this foot soldier, in a formation, is in the way of the moving allied tank `oi`.
    fn is_in_path_of_tank(
        &self,
        oi: usize,
        kind_o: UnitKind,
        to_x: f32,
        to_z: f32,
        d_sq: f32,
    ) -> bool {
        let Ctx {
            units,
            kind,
            my_r,
            is_formation_slot,
            ..
        } = self.ctx;
        let is_candidate = is_formation_slot
            && matches!(kind, UnitKind::Infantry | UnitKind::Engineer)
            && kind_o == UnitKind::Tank
            && (units.flags[oi] & UNIT_FLAG_MOVING) != 0
            && d_sq > 1e-4
            && d_sq < 16.0;
        if !is_candidate {
            return false;
        }
        let ovx = units.vel_x[oi];
        let ovz = units.vel_z[oi];
        let ospd_sq = ovx * ovx + ovz * ovz;
        if ospd_sq <= 0.25 {
            return false;
        }
        let ospd = ospd_sq.sqrt();
        let tdx = ovx / ospd;
        let tdz = ovz / ospd;
        // Vector from Tank toward us is (-to_x, -to_z)
        let along = (-to_x) * tdx + (-to_z) * tdz;
        let lateral = ((-to_x) * (-tdz) + (-to_z) * tdx).abs();
        along > 0.0 && lateral < (my_r + kind_o.radius()) * 1.55
    }

    /// Distance to keep from another unit, as a multiple of the two radii. `of` is its flags.
    fn separation_mult(&self, kind_o: UnitKind, same_team: bool, of: u32) -> f32 {
        let Ctx {
            kind,
            is_formation_slot,
            ..
        } = self.ctx;
        if same_team {
            if is_formation_slot {
                // Tanks keep crisp path through allied foot soldiers who step aside
                if kind == UnitKind::Tank
                    && matches!(kind_o, UnitKind::Infantry | UnitKind::Engineer)
                    && !is_dug_in(of)
                {
                    1.10
                } else if kind == UnitKind::Tank && kind_o == UnitKind::Tank {
                    1.32
                } else {
                    1.35
                }
            } else if kind == UnitKind::Tank && kind_o == UnitKind::Tank {
                1.44
            } else {
                1.48
            }
        } else {
            1.28
        }
    }

    /// Describes ally `oi` if it is in the way.
    fn as_blocker(
        &self,
        oi: usize,
        kind_o: UnitKind,
        to_x: f32,
        to_z: f32,
        d_sq: f32,
    ) -> Option<Blocker> {
        let Ctx {
            units,
            kind,
            my_r,
            is_formation_slot,
            goal_dir_x,
            goal_dir_z,
            prev_wall_side,
            prev_wall_ticks,
            ..
        } = self.ctx;
        let of = units.flags[oi];
        let my_nominal_speed = self.ctx.stats.speed;
        // Rolling FormationSlot Tanks let allied foot soldiers sidestep instead of swerving wide
        if is_formation_slot
            && kind == UnitKind::Tank
            && matches!(kind_o, UnitKind::Infantry | UnitKind::Engineer)
            && !is_dug_in(of)
        {
            return None;
        }
        let cone_mult = if prev_wall_ticks > 0 {
            2.35
        } else if is_formation_slot {
            1.75
        } else {
            1.90
        };
        let cone_r = (my_r + kind_o.radius()) * cone_mult;
        if d_sq <= 1e-4 || d_sq >= cone_r * cone_r {
            return None;
        }
        let d = d_sq.sqrt();
        let (ref_dir_x, ref_dir_z) = if prev_wall_ticks > 0 {
            (goal_dir_x, goal_dir_z)
        } else {
            (self.base_dir_x, self.base_dir_z)
        };
        let fwd = (to_x * ref_dir_x + to_z * ref_dir_z) / d;
        let o_fwd_speed = units.vel_x[oi] * ref_dir_x + units.vel_z[oi] * ref_dir_z;
        let o_stat = (of & UNIT_FLAG_MOVING) == 0 || is_dug_in(of);
        let o_is_fort = is_dug_in(of);
        let o_ally_bypassing = units.wall_bypass_ticks.get(oi).copied().unwrap_or(0) > 0
            && units.wall_bypass_side.get(oi).copied().unwrap_or(0) != 0;
        let o_idle_wall = (of & UNIT_FLAG_MOVING) == 0
            && (units.order_queue[oi].is_empty()
                || matches!(
                    units.order_queue[oi].front(),
                    Some(UnitOrder::AttackEntity { .. })
                ));
        // For `FormationSlot` orders, only treat immobile fortified walls
        // (or allies already bypassing one) as a static wall so unfortified
        // formation squadmates keep using smooth courtesy-sidestep without thrash!
        let o_static_wall = if is_formation_slot {
            o_is_fort || o_ally_bypassing
        } else {
            o_is_fort || o_ally_bypassing || o_idle_wall
        };
        let o_oncoming = !o_stat && o_fwd_speed < -0.25;
        let o_spd_sq = units.vel_x[oi] * units.vel_x[oi] + units.vel_z[oi] * units.vel_z[oi];
        // When already committed to a friendly-wall bypass lane, ignore
        // squadmates briskly moving along the same bypass lane!
        let o_slow_blocker = if prev_wall_side != 0 {
            o_static_wall || o_spd_sq < (my_nominal_speed * 0.35).powi(2)
        } else {
            o_stat || o_oncoming || o_fwd_speed < my_nominal_speed * 0.55
        };
        let min_fwd = if prev_wall_ticks > 0 && o_static_wall {
            0.25
        } else {
            0.55
        };
        let perp = (to_x * (-ref_dir_z) + to_z * ref_dir_x).abs();
        let in_corridor = !o_static_wall || perp < (my_r + kind_o.radius()) * 1.44;

        (fwd > min_fwd && in_corridor && o_slow_blocker).then_some(Blocker {
            d_sq,
            stationary: o_stat,
            static_wall: o_static_wall,
            oncoming: o_oncoming,
            to_x,
            to_z,
        })
    }

    /// Steps to the side of the tank's line of travel until it has passed.
    fn sidestep_tank(&mut self, tank: &IncomingTank) {
        let cx = self.ctx;
        let Ctx {
            i,
            units,
            min_b,
            max_x,
            max_z,
            ..
        } = cx;
        let (tvx, tvz) = (tank.vel_x, tank.vel_z);
        let tlen = (tvx * tvx + tvz * tvz).sqrt().max(1e-4);
        let tdx = tvx / tlen;
        let tdz = tvz / tlen;
        // Perpendiculars to Tank velocity
        let perp_x = -tdz;
        let perp_z = tdx;
        let side = if (units.ids[i] & 1) == 0 { 1.0 } else { -1.0 };
        let probe = 1.6_f32;
        let pref_ok = cx.can_move_to(
            (self.pos_x + perp_x * side * probe).clamp(min_b, max_x),
            (self.pos_z + perp_z * side * probe).clamp(min_b, max_z),
        );
        let alt_ok = cx.can_move_to(
            (self.pos_x - perp_x * side * probe).clamp(min_b, max_x),
            (self.pos_z - perp_z * side * probe).clamp(min_b, max_z),
        );
        let chosen = if pref_ok {
            side
        } else if alt_ok {
            -side
        } else {
            side
        };
        self.steer_x = perp_x * chosen;
        self.steer_z = perp_z * chosen;
    }

    fn pass_blocker(&mut self, blocker: &Blocker, crowd: &Crowd) {
        let cx = self.ctx;
        let Ctx {
            i,
            units,
            terrain,
            spatial,
            kind,
            my_team,
            is_move_like,
            is_formation_slot,
            target_x,
            target_z,
            dist,
            goal_dir_x,
            goal_dir_z,
            prev_wall_side,
            prev_wall_ticks,
            ..
        } = cx;

        // Friendly-Wall Flank-Bypass Scanner (#2 + tick-14595 fix): works for BOTH
        // `Move` and `FormationSlot` orders when hitting a fortified/idle friendly wall
        // (excluding units already settling right at their final goal/slot!).
        let b_goal_sq = (self.pos_x + blocker.to_x - target_x).powi(2)
            + (self.pos_z + blocker.to_z - target_z).powi(2);
        let settling_at_goal = if is_formation_slot {
            dist <= 4.5 || b_goal_sq <= 5.0 * 5.0
        } else {
            is_move_like
                && ((dist <= crowd.radius && crowd.blocking_allies > 0)
                    || b_goal_sq <= crowd.arrived_radius_sq)
        };
        let flank_scan = if !kind.is_air()
            && !blocker.oncoming
            && !settling_at_goal
            && (blocker.static_wall || prev_wall_ticks > 0)
        {
            scan_friendly_wall_flank(
                i,
                kind,
                my_team,
                self.pos_x,
                self.pos_z,
                goal_dir_x,
                goal_dir_z,
                prev_wall_side,
                units,
                terrain,
                spatial,
                |x, z| cx.can_move_to(x, z),
            )
        } else {
            FlankScanResult::Blocked
        };

        match flank_scan {
            FlankScanResult::ClearAhead => {
                // Wide passable gap straight ahead (e.g. sparse fortified Infantry):
                // cancel any stale wall-bypass commitment and drive cleanly through!
                self.wall_side = 0;
                self.wall_ticks = 0;
            }

            FlankScanResult::Bypass(plan) => self.go_around_wall(blocker, &plan),
            FlankScanResult::Blocked => self.swerve_around(blocker),
        }
    }

    fn go_around_wall(&mut self, blocker: &Blocker, plan: &FlankBypassPlan) {
        let Ctx {
            kind,
            my_r,
            is_formation_slot,
            prev_wall_ticks,
            ..
        } = self.ctx;
        let single_unit_thresh = (my_r * 2.6).max(2.2);
        let tight_bump_sq = (my_r * 3.6).powi(2);
        let scallop_sq = ((my_r + 0.55) * 1.72).powi(2);
        if plan.gap_dist <= single_unit_thresh {
            // Single stationary blocker / scattered cluster edge: if a Tank
            // on a Move order is already nose-to-sandbag, peel slightly away
            // from the blocker normal; keep FormationSlot & Infantry arcs crisp!
            if kind == UnitKind::Tank && !is_formation_slot && blocker.d_sq < scallop_sq {
                self.steer_x = plan.tangent_x * 0.88 - plan.normal_x * 0.47;
                self.steer_z = plan.tangent_z * 0.88 - plan.normal_z * 0.47;
            } else {
                self.steer_x = self.base_dir_x * 0.64 + plan.tangent_x * 0.77;
                self.steer_z = self.base_dir_z * 0.64 + plan.tangent_z * 0.77;
            }
            if prev_wall_ticks > 0 {
                self.wall_side = if plan.side > 0.0 { 1 } else { -1 };
                self.wall_ticks = prev_wall_ticks.saturating_sub(1);
            }
        } else {
            // Multi-unit friendly wall: commit flank side & glide smoothly along
            // the true wall-face tangent (`plan.tangent_x/z`) around the open end!
            // If tucked inside the separation scallop between two wall units, blend
            // strongly outward along `-plan.normal` so the unit steps cleanly outside
            // the wall's separation envelope instead of catching on the next unit!
            self.wall_side = if plan.side > 0.0 { 1 } else { -1 };
            self.wall_ticks = 32;
            let away_w = if blocker.d_sq < scallop_sq {
                0.65
            } else if blocker.d_sq < tight_bump_sq {
                0.30
            } else {
                0.0
            };
            self.steer_x = plan.tangent_x * (1.0 - away_w * 0.30) - plan.normal_x * away_w;
            self.steer_z = plan.tangent_z * (1.0 - away_w * 0.30) - plan.normal_z * away_w;
        }
    }

    fn swerve_around(&mut self, blocker: &Blocker) {
        let cx = self.ctx;
        let Ctx {
            i,
            units,
            min_b,
            max_x,
            max_z,
            my_r,
            is_formation_slot,
            prev_wall_side,
            ..
        } = cx;
        let (base_dir_x, base_dir_z) = (self.base_dir_x, self.base_dir_z);
        let left_x = -base_dir_z;
        let left_z = base_dir_x;
        let probe_d = (my_r * 2.2).max(1.3);
        // Right-Hand Rule (COLREGs): oncoming units BOTH bear right (-1.0) so they
        // pass port-to-port with 0 deadlock & 0 thrash; steady per-unit sign otherwise.
        let prefer_left = if blocker.oncoming {
            false
        } else if prev_wall_side != 0 {
            prev_wall_side > 0
        } else {
            (units.ids[i] & 1) == 0
        };
        let mut detoured = false;
        // Try gentle 44° arc first, then wider 74° arc on FormationSlot for narrow banks
        let arcs: &[(f32, f32)] = if is_formation_slot {
            &[(0.72, 0.69), (0.28, 0.96)]
        } else {
            &[(0.72, 0.69), (0.18, 0.98)]
        };
        for &(fwd_w, side_w) in arcs {
            let left_ok = cx.can_move_to(
                (self.pos_x + (base_dir_x * fwd_w + left_x * side_w) * probe_d).clamp(min_b, max_x),
                (self.pos_z + (base_dir_z * fwd_w + left_z * side_w) * probe_d).clamp(min_b, max_z),
            );
            let right_ok = cx.can_move_to(
                (self.pos_x + (base_dir_x * fwd_w - left_x * side_w) * probe_d).clamp(min_b, max_x),
                (self.pos_z + (base_dir_z * fwd_w - left_z * side_w) * probe_d).clamp(min_b, max_z),
            );
            if left_ok || right_ok {
                let side = if (prefer_left && left_ok) || !right_ok {
                    1.0_f32
                } else {
                    -1.0_f32
                };
                self.steer_x = base_dir_x * fwd_w + left_x * side * side_w;
                self.steer_z = base_dir_z * fwd_w + left_z * side * side_w;
                detoured = true;
                break;
            }
        }
        if !detoured
            && blocker.stationary
            && blocker.d_sq < (my_r * 3.0).powi(2)
            && !is_formation_slot
        {
            // No passable detour around a stationary ally -> yield cleanly instead of shoving!
            self.must_wait = true;
        }
    }

    fn round_wall_end(&mut self) {
        let cx = self.ctx;
        let Ctx {
            i,
            units,
            spatial,
            min_b,
            max_x,
            max_z,
            my_team,
            my_r,
            goal_dir_x,
            goal_dir_z,
            prev_wall_side,
            prev_wall_ticks,
            ..
        } = cx;
        // Rounding the corner of a friendly wall: keep flank memory alive until we
        // have strictly passed the wall-end unit's plane (`fwd < -0.6`), never cutting
        // diagonally back into the corner unit!
        self.wall_side = prev_wall_side;
        self.wall_ticks = prev_wall_ticks - 1;
        let left_x = -goal_dir_z;
        let left_z = goal_dir_x;
        let side_f = prev_wall_side as f32;
        let mut corner_vec: Option<(f32, f32, f32, f32)> = None; // (d_sq, ox, oz, inward)
        let probe_r = (my_r * 4.8).max(4.0);
        spatial.for_each_ground_unit(self.pos_x, self.pos_z, probe_r + 1.5, |oi| {
            if oi == i || units.team[oi] != my_team {
                return;
            }
            let of = units.flags[oi];
            if !is_on_field(of) {
                return;
            }
            let ko = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
            let is_wall = is_dug_in(of)
                || ((of & UNIT_FLAG_MOVING) == 0
                    && (units.order_queue[oi].is_empty()
                        || matches!(
                            units.order_queue[oi].front(),
                            Some(UnitOrder::AttackEntity { .. })
                        )));
            if !is_wall {
                return;
            }
            let ox = units.pos_x[oi] - self.pos_x;
            let oz = units.pos_z[oi] - self.pos_z;
            let d_sq = ox * ox + oz * oz;
            let chk = (my_r + ko.radius()) * 3.15;
            if d_sq > 1e-4 && d_sq < chk * chk {
                let fwd = ox * goal_dir_x + oz * goal_dir_z;
                let inward = -(ox * left_x + oz * left_z) * side_f;
                if fwd > -0.65 && corner_vec.is_none_or(|c| d_sq < c.0) {
                    corner_vec = Some((d_sq, ox, oz, inward));
                }
            }
        });
        if let Some((cd_sq, cox, coz, inward)) = corner_vec {
            let cd = cd_sq.sqrt().max(1e-4);
            let cnx = cox / cd;
            let cnz = coz / cd;
            let (cand_sx, cand_sz, next_ticks) = if inward < 0.35 {
                // Still approaching the end of a diagonal/offset wall in our flank
                // direction: keep gliding smoothly outward along `left * side_f` (and
                // away from the wall normal) until we genuinely clear the corner unit!
                (
                    left_x * side_f * 0.92 - cnx * 0.32,
                    left_z * side_f * 0.92 - cnz * 0.32,
                    self.wall_ticks.max(12),
                )
            } else {
                // Past the corner unit laterally: sweep cleanly forward around it!
                let mut tx = -cnz;
                let mut tz = cnx;
                if tx * goal_dir_x + tz * goal_dir_z < 0.0 {
                    tx = -tx;
                    tz = -tz;
                }
                (
                    tx * 0.94 - cnx * 0.25,
                    tz * 0.94 - cnz * 0.25,
                    self.wall_ticks.max(10),
                )
            };
            let clen = (cand_sx * cand_sx + cand_sz * cand_sz).sqrt().max(1e-4);
            let probe = (my_r * 2.1).max(1.15);
            let px_probe = (self.pos_x + (cand_sx / clen) * probe).clamp(min_b, max_x);
            let pz_probe = (self.pos_z + (cand_sz / clen) * probe).clamp(min_b, max_z);
            if cx.can_move_to(px_probe, pz_probe) {
                self.steer_x = cand_sx;
                self.steer_z = cand_sz;
                self.wall_ticks = next_ticks;
            } else {
                // Corner-rounding tangent runs straight into a building/terrain wall
                // (e.g., pinched between a Barracks and a fortified cluster): drop stale
                // wall-bypass state so obstacle-aware escape can take the open side!
                self.wall_side = 0;
                self.wall_ticks = 0;
            }
        }
    }
}
