//! Whether a unit has arrived, and what it does once it has.

use super::{is_dug_in, is_on_field, Ctx, Steering};
use crate::types::*;

/// Allies that have already settled where this unit wants to go.
pub(super) struct Crowd {
    /// This close to the goal, settled allies count as having taken it.
    pub(super) radius: f32,
    pub(super) arrived_radius_sq: f32,
    pub(super) blocking_allies: u32,
    direct_blocker: bool,
}

impl Steering<'_> {
    /// How close to its goal the unit has to get, e.g. within weapon range of its target.
    pub(super) fn stop_radius(&self) -> f32 {
        let Ctx {
            i,
            units,
            buildings,
            fow,
            kind,
            front_order,
            ..
        } = self.ctx;
        let is_working = (units.flags[i] & UNIT_FLAG_WORKING) != 0;
        match front_order {
            Some(UnitOrder::FormationSlot { .. }) => 0.22,
            Some(UnitOrder::AttackEntity { target_id }) => match kind {
                UnitKind::Tank => {
                    let my_team = units.team[i];
                    let target_vis = units
                        .index_of(target_id)
                        .is_some_and(|ti| fow.is_unit_visible_to_team(units, ti, my_team))
                        || buildings.index_of(target_id).is_some_and(|bi| {
                            fow.is_live_visible(my_team, buildings.pos_x[bi], buildings.pos_z[bi])
                        });
                    if target_vis {
                        52.0
                    } else {
                        27.0
                    }
                }
                UnitKind::Helicopter => 14.0,
                UnitKind::Infantry => {
                    let is_baz_target = buildings.index_of(target_id).is_some()
                        || units.index_of(target_id).is_some_and(|ti| {
                            matches!(
                                UnitKind::from_u8(units.kind[ti]),
                                Some(UnitKind::Tank | UnitKind::Helicopter)
                            )
                        });
                    if is_baz_target {
                        22.5
                    } else {
                        12.5
                    }
                }
                UnitKind::Engineer => 2.5,
            },
            Some(UnitOrder::Build { kind: bkind, .. }) => {
                let (fx, fz) = bkind.footprint();
                // Clean standoff strictly outside the building AABB + clearance pushout zone
                (fx.max(fz) as f32) * 0.5 + kind.radius() + 1.95
            }
            Some(UnitOrder::RepairOrAssist { building_id }) => {
                let fp_max = buildings.index_of(building_id).map_or(4.0, |bi| {
                    buildings.footprint_x[bi].max(buildings.footprint_z[bi]) as f32
                });
                let base_standoff = fp_max * 0.5 + kind.radius() + 1.95;
                // Hysteresis: once actively channeling (`UNIT_FLAG_WORKING`) inside work reach,
                // stay completely stationary (`vel = 0`) instead of creeping into the building wall!
                if is_working {
                    (fp_max * 0.65 + 2.85).max(base_standoff + 0.65)
                } else {
                    base_standoff
                }
            }
            Some(UnitOrder::RepairUnit { .. }) => {
                // Clean non-vibrating standoff outside Tank separation radius (1.25 + 0.55 = 1.80, sep ~2.57);
                // matches work reach (3.9) once working so Engineer halts immediately on first repair tick!
                if is_working {
                    3.9
                } else {
                    3.0
                }
            }
            Some(UnitOrder::RepairAtBuilding { building_id }) => {
                // Approach Factory front door closely if slot is open; wait politely outside if another Tank is inside
                let slot_busy = buildings
                    .index_of(building_id)
                    .is_some_and(|bi| buildings.reloading_heli_id[bi] != 0);
                if slot_busy {
                    3.4
                } else {
                    1.8
                }
            }
            Some(UnitOrder::Garrison { .. }) => 3.5,
            // Just outside of the helicopter.
            Some(UnitOrder::Board { .. }) => 2.9,
            Some(UnitOrder::PickUp { .. } | UnitOrder::Unload { .. }) => 0.5,
            Some(UnitOrder::CollectScrap { .. }) => 2.5,
            Some(UnitOrder::HelipadReload { helipad_id }) => {
                let slot_busy = buildings.index_of(helipad_id).is_some_and(|bi| {
                    let slot = buildings.reloading_heli_id[bi];
                    slot != 0 && slot != units.ids[i]
                });
                if units.reload_progress[i] > 0.0 || slot_busy {
                    3.2
                } else {
                    1.6
                }
            }
            _ => 1.6,
        }
    }

    pub(super) fn is_at_goal(&self, stop_r: f32) -> bool {
        let Ctx {
            i,
            units,
            is_formation_slot,
            dist_sq,
            ..
        } = self.ctx;
        let was_moving = (units.flags[i] & UNIT_FLAG_MOVING) != 0;
        // A unit parked in its slot stays quiet until pushed a bit further out than it came in.
        let effective_stop_r = if is_formation_slot && !was_moving {
            0.34
        } else {
            stop_r
        };
        dist_sq <= effective_stop_r * effective_stop_r
    }

    pub(super) fn hold_position(&mut self, stop_r: f32) {
        let Ctx {
            dt,
            kind,
            front_order,
            formation_facing,
            dx,
            dz,
            dist_sq,
            ..
        } = self.ctx;
        if matches!(
            front_order,
            Some(
                UnitOrder::Build { .. }
                    | UnitOrder::RepairOrAssist { .. }
                    | UnitOrder::RepairUnit { .. }
            )
        ) && dist_sq > 1e-4
        {
            // Halt cleanly with vel = 0 and face the structure or Tank being worked on
            let face_target = dz.atan2(dx);
            self.hull = turn_toward(self.hull, face_target, self.ctx.stats.turn_rate * dt);
            self.reached_goal = true;
            self.flags &= !UNIT_FLAG_MOVING;
        } else if let Some(slot_facing) = formation_facing {
            self.hold_slot(slot_facing, stop_r);
        } else if matches!(front_order, Some(UnitOrder::AttackEntity { .. })) {
            // Halt cleanly inside weapon range and face the AttackEntity target
            // (so unfortified Infantry are already facing a Building/Tank/Helicopter ready to fortify!)
            if dist_sq > 1e-4 && kind != UnitKind::Tank {
                let face_target = dz.atan2(dx);
                self.hull = turn_toward(self.hull, face_target, self.ctx.stats.turn_rate * dt);
            }
            self.reached_goal = true;
            self.flags &= !UNIT_FLAG_MOVING;
        } else {
            self.reached_goal = true;
            self.flags &= !UNIT_FLAG_MOVING;
        }
    }

    /// Parks in a formation slot: faces the formation's way, and steps aside for allies.
    fn hold_slot(&mut self, slot_facing: f32, stop_r: f32) {
        let cx = self.ctx;
        let Ctx {
            i,
            units,
            dt,
            min_b,
            max_x,
            max_z,
            kind,
            my_team,
            target_x,
            target_z,
            dist_sq,
            ..
        } = cx;
        let target_ok = cx.can_move_to(target_x, target_z);
        if target_ok && dist_sq <= stop_r * stop_r && dist_sq > 1e-4 {
            self.pos_x = target_x;
            self.pos_z = target_z;
        }
        let inf_combat_facing =
            matches!(kind, UnitKind::Infantry | UnitKind::Tank) && units.no_target_ticks[i] < 12;
        if !inf_combat_facing {
            self.hull = turn_toward(self.hull, slot_facing, self.ctx.stats.turn_rate * dt);
        }
        // Keep FormationSlot active (quietly parked) while any nearby same-team unit
        // is still moving/settling, so if a passing teammate nudges us aside we step
        // right back onto our exact slot once they clear!
        // Also: if an allied Tank (or same-layer ally) is driving directly toward our
        // parked spot, proactively sidestep perpendicular to its velocity to let it pass!
        let settle_q = (kind.radius() * 4.5 + 4.5).max(7.0);
        let mut nearby_ally_settling = false;
        let mut yield_for_oncoming: Option<(f32, f32, f32)> = None; // (d_sq, ovx, ovz)
        let check_settling = |oi: usize| {
            if oi == i || units.team[oi] != my_team {
                return;
            }
            let of = units.flags[oi];
            if !is_on_field(of) {
                return;
            }
            if (of & UNIT_FLAG_MOVING) != 0 {
                nearby_ally_settling = true;
                let ko = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                let dxo = self.pos_x - units.pos_x[oi];
                let dzo = self.pos_z - units.pos_z[oi];
                let d_sq = dxo * dxo + dzo * dzo;
                let yield_r = (kind.radius() + ko.radius()) * 2.25;
                if d_sq > 1e-4 && d_sq < yield_r * yield_r {
                    let ovx = units.vel_x[oi];
                    let ovz = units.vel_z[oi];
                    let ospd = (ovx * ovx + ovz * ovz).sqrt();
                    if ospd > 0.4 {
                        let d = d_sq.sqrt();
                        // Is the moving ally heading directly at our parked position?
                        let align = (dxo * ovx + dzo * ovz) / (d * ospd);
                        // Yield eagerly to oncoming allied Tanks, or any closely blocked ally
                        let should_yield = align > 0.65
                            && (ko == UnitKind::Tank || d < (kind.radius() + ko.radius()) * 1.65);
                        if should_yield && yield_for_oncoming.is_none_or(|y| d_sq < y.0) {
                            yield_for_oncoming = Some((d_sq, ovx, ovz));
                        }
                    }
                }
            }
        };
        cx.for_each_neighbour(self.pos_x, self.pos_z, settle_q, check_settling);

        if let Some((_, ovx, ovz)) = yield_for_oncoming {
            let olen = (ovx * ovx + ovz * ovz).sqrt().max(1e-4);
            let perp_x = -ovz / olen;
            let perp_z = ovx / olen;
            // Step perpendicular to the oncoming ally's path (away from its centerline)
            let side = if (units.ids[i] & 1) == 0 { 1.0 } else { -1.0 };
            let step_spd = self.ctx.stats.speed * 0.85 * cx.suppressed_speed_mult();
            let try_step = |s: f32| -> Option<(f32, f32, f32, f32)> {
                let vx = perp_x * s * step_spd;
                let vz = perp_z * s * step_spd;
                let nx = (self.pos_x + vx * dt).clamp(min_b, max_x);
                let nz = (self.pos_z + vz * dt).clamp(min_b, max_z);
                cx.can_move_to(nx, nz).then_some((nx, nz, vx, vz))
            };
            if let Some((nx, nz, vx, vz)) = try_step(side).or_else(|| try_step(-side)) {
                self.pos_x = nx;
                self.pos_z = nz;
                self.vel_x = vx;
                self.vel_z = vz;
                self.flags |= UNIT_FLAG_MOVING;
            } else {
                self.flags &= !UNIT_FLAG_MOVING;
            }
        } else {
            let facing_aligned =
                inf_combat_facing || wrap_angle(slot_facing - self.hull).abs() < 0.08;
            if !nearby_ally_settling && facing_aligned && dist_sq <= stop_r * stop_r {
                self.reached_goal = true;
            }
            self.flags &= !UNIT_FLAG_MOVING;
        }
    }

    /// Crowd-aware arrival completion applies ONLY to generic single-point Move blobs
    /// when stationary non-fortified allies are ACTUALLY settled near our destination
    /// (`o_goal_dist <= 0.65 * crowd_r` and closer to our goal than we are — NEVER an
    /// unrelated or fortified friendly wall standing 8+ tiles short of our destination!).
    pub(super) fn crowd_at_goal(&self) -> Crowd {
        let cx = self.ctx;
        let Ctx {
            i,
            units,
            kind,
            my_team,
            my_r,
            is_move_like,
            target_x,
            target_z,
            dist,
            goal_dir_x,
            goal_dir_z,
            prev_wall_ticks,
            ..
        } = cx;
        let (crowd_r, arrived_blob_r) = if kind == UnitKind::Tank {
            (7.5_f32, 6.2_f32)
        } else {
            let cr = (my_r * 8.5).max(10.5);
            (cr, cr)
        };
        let arrived_blob_r_sq = arrived_blob_r * arrived_blob_r;
        let mut blocking_allies = 0u32;
        let mut direct_arrived_blocker = false;
        if is_move_like && dist <= crowd_r && prev_wall_ticks == 0 {
            let count_allies = |oi: usize| {
                if oi == i || units.team[oi] != my_team {
                    return;
                }
                let of = units.flags[oi];
                if (of & UNIT_FLAG_ALIVE) == 0 || (of & UNIT_FLAG_MOVING) != 0 || is_dug_in(of) {
                    return;
                }
                // Only count arrived allies genuinely settled near our destination
                // (within 65% of crowd_r — excludes walls standing 8+ tiles short of goal).
                let odx = units.pos_x[oi] - target_x;
                let odz = units.pos_z[oi] - target_z;
                if odx * odx + odz * odz > arrived_blob_r_sq {
                    return;
                }
                let ko = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                let ax = units.pos_x[oi] - self.pos_x;
                let az = units.pos_z[oi] - self.pos_z;
                let ad_sq = ax * ax + az * az;
                let check_r = (my_r + ko.radius()) * 2.1;
                let dot = ax * goal_dir_x + az * goal_dir_z;
                if ad_sq < check_r * check_r && dot > 0.0 {
                    blocking_allies += 1;
                    let close_r = (my_r + ko.radius()) * 1.75;
                    if ad_sq < close_r * close_r && dot > ad_sq.sqrt() * 0.55 {
                        direct_arrived_blocker = true;
                    }
                }
            };
            cx.for_each_neighbour(self.pos_x, self.pos_z, my_r * 4.5 + 1.5, count_allies);
        }

        Crowd {
            radius: crowd_r,
            arrived_radius_sq: arrived_blob_r_sq,
            blocking_allies,
            direct_blocker: direct_arrived_blocker,
        }
    }

    /// Whether allies who arrived first are in the way, so that this is as close as the unit gets.
    pub(super) fn is_blocked_by_arrived(&self, crowd: &Crowd) -> bool {
        let Ctx {
            i,
            units,
            is_move_like,
            dist,
            prev_wall_ticks,
            ..
        } = self.ctx;
        is_move_like
            && dist <= crowd.radius
            && prev_wall_ticks == 0
            && (crowd.direct_blocker
                || crowd.blocking_allies >= 2
                || (units.stuck_ticks[i] >= 10 && crowd.blocking_allies >= 1))
    }
}
