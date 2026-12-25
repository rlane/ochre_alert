//! Moving all units by one tick, and noticing those that don't get anywhere.

use super::{step_single_match_unit, UnitStepOut};
use crate::combat::{det_unit, is_steady};
use crate::fow::FowSystem;
use crate::pathfind::FlowFieldCache;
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
        self.units.wall_bypass_side[i] = out.wall_bypass_side;
        self.units.wall_bypass_ticks[i] = out.wall_bypass_ticks;
        self.units.escape_heading[i] = out.escape_heading;
        self.units.escape_ticks[i] = out.escape_ticks;
        self.units.osc_settle_ticks[i] = out.osc_settle_ticks;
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
            Some(UnitOrder::FormationSlot { .. }) => true,
            _ => return,
        };
        self.units.order_queue[i].pop_front();
        self.units.stuck_ticks[i] = 0;
        self.units.osc_ticks[i] = 0;
        self.units.escape_ticks[i] = 0;
        self.units.osc_settle_ticks[i] = 0;
        self.units.heli_retreat_mode[i] = 0;
        if was_formation {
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

    /// Counts how often steering, separation and footprint clearance undo each other's movement.
    /// Steering looks for an escape, or lets the unit settle, once that happens too often.
    pub(in crate::sim) fn detect_oscillation(&mut self, dt: f32) {
        for i in 0..self.units.len() {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0
                || (fi
                    & (UNIT_FLAG_GARRISONED
                        | UNIT_FLAG_DOCKED
                        | UNIT_FLAG_FORTIFIED
                        | UNIT_FLAG_FORTIFYING))
                    != 0
            {
                self.units.osc_ticks[i] = 0;
                self.units.prev_disp_x[i] = 0.0;
                self.units.prev_disp_z[i] = 0.0;
                continue;
            }
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            if kind.is_air() {
                continue;
            }
            let front_ord = self.units.order_queue[i].front().copied();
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
            let yielding = self
                .unit_step_scratch
                .get(i)
                .is_some_and(|o| o.yielding_to_ally);
            if !active_move || yielding || (fi & UNIT_FLAG_WORKING) != 0 {
                self.units.osc_ticks[i] = self.units.osc_ticks[i].saturating_sub(1);
                if !active_move {
                    self.units.prev_disp_x[i] = 0.0;
                    self.units.prev_disp_z[i] = 0.0;
                }
                continue;
            }

            let (px0, pz0) = self
                .prev_pos_scratch
                .get(i)
                .copied()
                .unwrap_or((self.units.pos_x[i], self.units.pos_z[i]));
            let adx = self.units.pos_x[i] - px0;
            let adz = self.units.pos_z[i] - pz0;
            let act_len = (adx * adx + adz * adz).sqrt();
            let pdx = self.units.prev_disp_x[i];
            let pdz = self.units.prev_disp_z[i];
            let prev_len = (pdx * pdx + pdz * pdz).sqrt();
            let cmd_vx = self.units.vel_x[i];
            let cmd_vz = self.units.vel_z[i];
            let cmd_step = (cmd_vx * cmd_vx + cmd_vz * cmd_vz).sqrt() * dt;

            let reversed = act_len > 0.015
                && prev_len > 0.015
                && (adx * pdx + adz * pdz) < -0.35 * act_len * prev_len;
            let pinched_back = cmd_step > 0.05
                && (act_len < cmd_step * 0.25 || (adx * cmd_vx + adz * cmd_vz) < -0.005);

            if reversed {
                self.units.osc_ticks[i] = self.units.osc_ticks[i].saturating_add(3).min(30);
            } else if pinched_back {
                self.units.osc_ticks[i] = self.units.osc_ticks[i].saturating_add(2).min(30);
            } else if act_len > 0.03
                && (prev_len <= 0.015 || (adx * pdx + adz * pdz) > 0.40 * act_len * prev_len)
            {
                self.units.osc_ticks[i] = self.units.osc_ticks[i].saturating_sub(1);
            }

            if act_len > 0.01 {
                self.units.prev_disp_x[i] = adx;
                self.units.prev_disp_z[i] = adz;
            }
        }
    }

    /// Counts how long units with somewhere to go haven't made progress. Runs every fifth tick.
    pub(in crate::sim) fn detect_stuck_units(&mut self) {
        for i in 0..self.units.len() {
            let front_ord = self.units.order_queue[i].front().copied();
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
                            52.0_f32
                        } else {
                            27.0_f32
                        }
                    }
                    UnitKind::Helicopter => 14.0_f32,
                    UnitKind::Infantry => {
                        let is_baz_target = self.buildings.index_of(target_id).is_some()
                            || self.units.index_of(target_id).is_some_and(|ti| {
                                matches!(
                                    UnitKind::from_u8(self.units.kind[ti]),
                                    Some(UnitKind::Tank | UnitKind::Helicopter)
                                )
                            });
                        if is_baz_target {
                            22.5_f32
                        } else {
                            12.5_f32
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
            let yielding = self
                .unit_step_scratch
                .get(i)
                .is_some_and(|o| o.yielding_to_ally);
            if active_move
                && !actively_fighting
                && !actively_working
                && !yielding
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
