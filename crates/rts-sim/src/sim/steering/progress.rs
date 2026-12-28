//! Moving all units by one tick, and noticing those that don't get anywhere.

use super::contact::{kind_of, TOUCHING};
use super::{is_dug_in, is_on_field, step_single_match_unit, UnitStepOut};
use crate::combat::{det_unit, is_steady};
use crate::fow::FowSystem;
use crate::pathfind::{DugIn, FlowFieldCache, NavLayer, DUG_IN_INTERVAL_TICKS};
use crate::sim::World;
use crate::soa::{BuildingStore, UnitStore};
use crate::spatial::SpatialHash;
use crate::terrain::TerrainGrid;
use crate::types::*;
use crate::vars::GameVars;
#[cfg(feature = "parallel")]
use rayon::prelude::*;

impl World {
    /// Steers every unit, in parallel, and applies the results.
    pub(in crate::sim) fn move_units(&mut self, dt: f32) {
        let n = self.units.len();
        if self.unit_step_scratch.len() != n {
            self.unit_step_scratch.resize(n, UnitStepOut::default());
        }
        self.prev_pos_scratch.clear();
        self.prev_pos_scratch.reserve(n);
        for i in 0..n {
            self.prev_pos_scratch
                .push((self.units.pos_x[i], self.units.pos_z[i]));
        }
        compute_match_unit_steps(
            &self.vars,
            &self.units,
            &self.buildings,
            &self.terrain,
            &self.spatial,
            &self.flow_fields,
            &self.fow,
            self.tick,
            &mut self.unit_step_scratch,
        );

        for i in 0..n {
            self.apply_steering(i, dt);
            self.decay_suppression(i, dt);
            if self.unit_step_scratch[i].reached_goal {
                self.finish_move_order(i);
            }
        }
    }

    fn apply_steering(&mut self, i: usize, dt: f32) {
        let out = self.unit_step_scratch[i];
        let prev_hull = self.units.hull_heading[i];
        let dh = wrap_angle(out.hull_heading - prev_hull);
        if dh.abs() > 1.15 && dh * self.units.prev_heading_delta[i] < -0.5 {
            self.units.heading_flip_ticks[i] = 15;
        } else {
            self.units.heading_flip_ticks[i] = self.units.heading_flip_ticks[i].saturating_sub(1);
        }
        if dh.abs() > 0.08 {
            self.units.prev_heading_delta[i] = dh;
        }

        self.units.pos_x[i] = out.pos_x;
        self.units.pos_y[i] = out.pos_y;
        self.units.pos_z[i] = out.pos_z;
        self.units.vel_x[i] = out.vel_x;
        self.units.vel_z[i] = out.vel_z;
        self.units.hull_heading[i] = out.hull_heading;
        self.units.turret_heading[i] = out.turret_heading;
        self.units.flags[i] = out.flags;
        (self.units.steer_x[i], self.units.steer_z[i]) = out.steer;
        (self.units.want_x[i], self.units.want_z[i]) = out.want;
        self.units.way_rank[i] = out.way_rank;
        self.units.calm_ticks[i] = out.calm_ticks;
        if let Some((x, z)) = out.post {
            self.units.post_x[i] = x;
            self.units.post_z[i] = z;
        }
        if !self.units.order_queue[i].is_empty() {
            self.units.post_x[i] = out.pos_x;
            self.units.post_z[i] = out.pos_z;
            self.units.post_heading[i] = out.hull_heading;
        }
        self.units.weapon_cd[i] = (self.units.weapon_cd[i] - dt).max(0.0);
        self.units.secondary_cd[i] = (self.units.secondary_cd[i] - dt).max(0.0);
    }

    /// Suppression holds for a moment, then fades.
    fn decay_suppression(&mut self, i: usize, dt: f32) {
        if self.units.suppression_hold_sec[i] > 0.0 {
            self.units.suppression_hold_sec[i] = (self.units.suppression_hold_sec[i] - dt).max(0.0);
        } else if self.units.suppression[i] > 0.0 {
            self.units.suppression[i] = (self.units.suppression[i]
                - (1.0 / self.vars.suppression.recovery_time) * dt)
                .max(0.0);
        }
        if self.units.suppression[i] >= self.vars.suppression.threshold {
            self.units.flags[i] |= UNIT_FLAG_SUPPRESSED;
        } else {
            self.units.flags[i] &= !UNIT_FLAG_SUPPRESSED;
        }
    }

    fn finish_move_order(&mut self, i: usize) {
        let was_formation = match self.units.order_queue[i].front() {
            Some(UnitOrder::Move { .. }) => false,
            Some(&UnitOrder::FormationSlot {
                x, z, facing_rad, ..
            }) => {
                self.units.post_x[i] = x;
                self.units.post_z[i] = z;
                self.units.post_heading[i] = facing_rad;
                true
            }
            _ => return,
        };
        self.units.order_queue[i].pop_front();
        self.units.stuck_ticks[i] = 0;
        self.units.circling_ticks[i] = 0;
        self.units.closest_to_goal[i] = f32::MAX;
        self.update_heli_retreat_mode(i);
        if was_formation && self.units.order_queue[i].is_empty() {
            self.units.formation_arrived[i] = 1;
        }
    }

    /// How long each unit has stood still, and how long infantry still needs to get bazookas ready.
    pub(in crate::sim) fn update_stationary_timers(&mut self, dt: f32) {
        for i in 0..self.units.len() {
            self.update_bazooka_delay(i, dt);
            let fi = self.units.flags[i];
            let spd_sq = self.units.vel_x[i] * self.units.vel_x[i]
                + self.units.vel_z[i] * self.units.vel_z[i];
            if spd_sq > 0.25 * 0.25 || (fi & UNIT_FLAG_FORTIFYING) != 0 {
                self.units.stationary_sec[i] = 0.0;
            } else if (fi & UNIT_FLAG_ALIVE) != 0
                && (fi & UNIT_FLAG_DOCKED) == 0
                && (fi & UNIT_FLAG_MOVING) == 0
            {
                self.units.stationary_sec[i] = (self.units.stationary_sec[i] + dt).min(60.0);
            }
        }
    }

    /// Infantry that stop or dig in together would otherwise fire their first volley as one.
    fn update_bazooka_delay(&mut self, i: usize, dt: f32) {
        if self.units.kind[i] != UnitKind::Infantry as u8 {
            return;
        }
        self.units.bazooka_delay_sec[i] = if is_steady(&self.vars, &self.units, i) {
            (self.units.bazooka_delay_sec[i] - dt).max(0.0)
        } else {
            self.vars.reaction.bazooka_stagger * det_unit(self.units.ids[i], self.tick)
        };
    }

    /// Sets the velocity of ground units to how far they really got. Units judge from it whether
    /// others are about to clear the way, and gunners how far to lead a target.
    pub(in crate::sim) fn measure_velocities(&mut self, dt: f32) {
        for i in 0..self.units.len() {
            let intended = self.units.vel_x[i].hypot(self.units.vel_z[i]);
            if intended == 0.0 || self.units.is_airborne(i) {
                continue;
            }
            let (from_x, from_z) = self.prev_pos_scratch[i];
            let vx = (self.units.pos_x[i] - from_x) / dt;
            let vz = (self.units.pos_z[i] - from_z) / dt;
            // Being pushed doesn't count as going faster.
            let scale = (intended / vx.hypot(vz).max(1e-3)).min(1.0);
            self.units.vel_x[i] = vx * scale;
            self.units.vel_z[i] = vz * scale;
        }
    }

    /// Tells the flow fields where units are dug in, so that their allies go around them.
    pub(in crate::sim) fn update_dug_in(&mut self) {
        if !self.tick.is_multiple_of(DUG_IN_INTERVAL_TICKS) {
            return;
        }
        let units = &self.units;
        let mut dug_in = vec![DugIn::new(self.terrain.width); MAX_TEAMS];
        for i in 0..units.len() {
            let flags = units.flags[i];
            let packs_up = (flags & UNIT_FLAG_FORTIFYING) != 0 && units.fortify_target[i] == 0;
            if !is_dug_in(flags) || packs_up || !is_on_field(flags) {
                continue;
            }
            for passer in [UnitKind::Infantry, UnitKind::Tank] {
                if let Some(layer) = NavLayer::for_unit(passer) {
                    let reach = (kind_of(units, i).radius() + passer.radius()) * (TOUCHING + 0.14);
                    let at = (units.pos_x[i], units.pos_z[i]);
                    dug_in[units.team[i] as usize].add(layer, at, reach);
                }
            }
        }
        dug_in.iter_mut().for_each(DugIn::finish);
        self.flow_fields.set_dug_in(dug_in);
    }

    /// Counts how long unit `i` has been close to its goal without getting any closer, e.g.
    /// because others are in the way on all sides.
    fn detect_circling(&mut self, i: usize) {
        let units = &mut self.units;
        let to_go = (units.target_x[i] - units.pos_x[i]).hypot(units.target_z[i] - units.pos_z[i]);
        let is_moving = matches!(units.order_queue[i].front(), Some(UnitOrder::Move { .. }));
        if !is_moving || to_go > 8.0 || to_go < units.closest_to_goal[i] - 0.3 {
            units.circling_ticks[i] = 0;
            units.closest_to_goal[i] = to_go;
        } else {
            units.circling_ticks[i] = units.circling_ticks[i].saturating_add(5);
        }
    }

    /// Counts how long units with somewhere to go haven't made progress. Runs every fifth tick.
    pub(in crate::sim) fn detect_stuck_units(&mut self) {
        for i in 0..self.units.len() {
            let front_ord = self.units.order_queue[i].front().copied();
            self.detect_circling(i);
            let active_move = matches!(
                front_ord,
                Some(
                    UnitOrder::Move { .. }
                        | UnitOrder::FormationSlot { .. }
                        | UnitOrder::AttackEntity { .. }
                        | UnitOrder::Build { .. }
                        | UnitOrder::RepairOrAssist { .. }
                        | UnitOrder::CollectScrap { .. }
                        | UnitOrder::Garrison { .. }
                        | UnitOrder::RepairUnit { .. }
                        | UnitOrder::RepairAtBuilding { .. }
                )
            );
            let min_far_sq = if let Some(UnitOrder::AttackEntity { target_id }) = front_ord {
                let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                let stop_r = match kind {
                    UnitKind::Tank => {
                        let my_team = self.units.team[i];
                        let target_vis =
                            self.units.index_of(target_id).is_some_and(|ti| {
                                self.fow.is_unit_visible_to_team(&self.units, ti, my_team)
                            }) || self.buildings.index_of(target_id).is_some_and(|bi| {
                                self.fow.is_live_visible(
                                    my_team,
                                    self.buildings.pos_x[bi],
                                    self.buildings.pos_z[bi],
                                )
                            });
                        if target_vis {
                            (self.vars.weapons.tank_cannon.range - 2.0).max(20.0)
                        } else {
                            (self.vars.units.tank.vision - 2.0).max(16.0)
                        }
                    }
                    UnitKind::Helicopter => (self.vars.weapons.heli_gun.range - 7.0).max(12.0),
                    UnitKind::Infantry => {
                        let is_baz_target = self.buildings.index_of(target_id).is_some()
                            || self.units.index_of(target_id).is_some_and(|ti| {
                                matches!(
                                    UnitKind::from_u8(self.units.kind[ti]),
                                    Some(UnitKind::Tank | UnitKind::Helicopter)
                                )
                            });
                        if is_baz_target {
                            let my_team = self.units.team[i];
                            let target_vis =
                                self.units.index_of(target_id).is_some_and(|ti| {
                                    self.fow.is_unit_visible_to_team(&self.units, ti, my_team)
                                }) || self.buildings.index_of(target_id).is_some_and(|bi| {
                                    self.fow.is_live_visible(
                                        my_team,
                                        self.buildings.pos_x[bi],
                                        self.buildings.pos_z[bi],
                                    )
                                });
                            if target_vis {
                                (self.vars.weapons.bazooka.range - 3.5).max(16.0)
                            } else {
                                (self.vars.units.infantry.vision - 2.5).max(16.0)
                            }
                        } else {
                            (self.vars.weapons.rifle.range - 2.5).max(10.0)
                        }
                    }
                    UnitKind::Engineer => 2.5_f32,
                };
                (stop_r + 1.5) * (stop_r + 1.5)
            } else if matches!(
                front_ord,
                Some(
                    UnitOrder::Build { .. }
                        | UnitOrder::RepairOrAssist { .. }
                        | UnitOrder::CollectScrap { .. }
                        | UnitOrder::Garrison { .. }
                        | UnitOrder::RepairUnit { .. }
                        | UnitOrder::RepairAtBuilding { .. }
                )
            ) {
                3.2 * 3.2
            } else {
                20.25_f32
            };
            // Only AttackEntity stops to fight in range; Move/FormationSlot are fire-while-moving
            // so Tank cannon reload cooldowns must NEVER blind stuck detection (tick-75298 fix!).
            let actively_fighting = matches!(front_ord, Some(UnitOrder::AttackEntity { .. }))
                && (self.units.weapon_cd[i] > 0.0 || self.units.secondary_cd[i] > 0.0);
            let actively_working = (self.units.flags[i] & UNIT_FLAG_WORKING) != 0;
            if active_move
                && !actively_fighting
                && !actively_working
                && (self.units.flags[i] & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) == 0
            {
                let dx = self.units.pos_x[i] - self.units.progress_anchor_x[i];
                let dz = self.units.pos_z[i] - self.units.progress_anchor_z[i];
                let gx = self.units.target_x[i] - self.units.pos_x[i];
                let gz = self.units.target_z[i] - self.units.pos_z[i];
                if dx * dx + dz * dz < 0.09 && gx * gx + gz * gz > min_far_sq {
                    self.units.stuck_ticks[i] = self.units.stuck_ticks[i].saturating_add(5);
                } else {
                    self.units.stuck_ticks[i] = 0;
                    self.units.progress_anchor_x[i] = self.units.pos_x[i];
                    self.units.progress_anchor_z[i] = self.units.pos_z[i];
                }
            } else {
                self.units.stuck_ticks[i] = 0;
                self.units.progress_anchor_x[i] = self.units.pos_x[i];
                self.units.progress_anchor_z[i] = self.units.pos_z[i];
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_match_unit_steps(
    vars: &GameVars,
    units: &UnitStore,
    buildings: &BuildingStore,
    terrain: &TerrainGrid,
    spatial: &SpatialHash,
    flow_fields: &FlowFieldCache,
    fow: &FowSystem,
    tick: u32,
    out_slice: &mut [UnitStepOut],
) {
    #[cfg(feature = "parallel")]
    {
        out_slice.par_iter_mut().enumerate().for_each(|(i, out)| {
            *out = step_single_match_unit(
                vars,
                i,
                units,
                buildings,
                terrain,
                spatial,
                flow_fields,
                fow,
                tick,
            );
        });
    }

    #[cfg(not(feature = "parallel"))]
    {
        for (i, out) in out_slice.iter_mut().enumerate() {
            *out = step_single_match_unit(
                vars,
                i,
                units,
                buildings,
                terrain,
                spatial,
                flow_fields,
                fow,
                tick,
            );
        }
    }
}
