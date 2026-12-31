//! A unit's order queue: where the current order sends the unit, and what it does there.
//!
//! Each file holds one family of orders: a `*_goal` function that picks the destination, and the
//! function that carries the order out on arrival.

mod derricks;
mod docking;
mod engineers;
mod garrison;
mod transport;

use crate::combat::HELI_FORWARD_ARC_RAD;
use crate::pathfind::{FlowRequest, NavLayer};
use crate::sim::World;
use crate::soa::{BAZOOKA_STATE_BAZOOKA, BAZOOKA_STATE_PACKING, BAZOOKA_STATE_RIFLE};
use crate::types::{
    wrap_angle, BuildingKind, UnitKind, UnitOrder, BLDG_FLAG_ALIVE, SCRAP_FLAG_SALVAGING,
    SIM_TICK_DT, UNIT_FLAG_ALIVE, UNIT_FLAG_BAZOOKA_MODE, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED,
    UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_WORKING,
};
use engineers::Crews;
use std::collections::VecDeque;

/// Distance (tiles) at which a unit seamlessly advances to the next queued waypoint without
/// slowing down or stopping.
const INTERMEDIATE_WAYPOINT_RADIUS: f32 = 1.6;

/// Whether the front order is a waypoint with another travel/action order queued after it.
#[inline]
pub(in crate::sim) fn is_intermediate_waypoint(queue: &VecDeque<UnitOrder>) -> bool {
    matches!(
        queue.front(),
        Some(UnitOrder::Move { .. } | UnitOrder::FormationSlot { .. })
    ) && matches!(queue.get(1), Some(next) if !matches!(next, UnitOrder::Fortify { .. }))
}

/// Where an order sends a unit.
#[derive(Clone, Copy)]
pub(super) enum Goal {
    At(f32, f32),
    /// The order needs no movement.
    Here,
    /// The order can't be carried out any more.
    Cancel,
}

impl World {
    pub(super) fn push_unit_order(&mut self, ui: usize, order: UnitOrder, shift_queue: bool) {
        if !shift_queue {
            let same_dock_order = match (self.units.order_queue[ui].front(), order) {
                (
                    Some(UnitOrder::HelipadReload { helipad_id: prev }),
                    UnitOrder::HelipadReload { helipad_id: next },
                ) => *prev == next,
                (
                    Some(UnitOrder::RepairAtBuilding { building_id: prev }),
                    UnitOrder::RepairAtBuilding { building_id: next },
                ) => *prev == next,
                _ => false,
            };
            if !same_dock_order {
                if (self.units.flags[ui] & UNIT_FLAG_DOCKED) != 0 {
                    self.eject_docked_unit_by_index(ui, false);
                }
                if self.units.kind[ui] == UnitKind::Helicopter as u8 {
                    self.units.reload_progress[ui] = 0.0;
                    let uid = self.units.ids[ui];
                    self.release_helipad_slot_for_heli(uid);
                }
            }
            self.units.order_queue[ui].clear();
            self.units.formation_arrived[ui] = 0;
        }
        self.units.order_queue[ui].push_back(order);
        if self.units.order_queue[ui].len() == 1 {
            self.update_heli_retreat_mode(ui);
        }
        self.units.stuck_ticks[ui] = 0;
        self.units.circling_ticks[ui] = 0;
        self.units.closest_to_goal[ui] = f32::MAX;
        self.units.progress_anchor_x[ui] = self.units.pos_x[ui];
        self.units.progress_anchor_z[ui] = self.units.pos_z[ui];
        if !shift_queue {
            self.units.heading_hist_len[ui] = 0;
            self.units.heading_hist_head[ui] = 0;
        }
        if order_requires_unfortified(&order) {
            self.set_fortify_target(ui, false);
        }
    }

    /// Updates helicopter `ui`'s latched fast-flight mode (`heli_retreat_mode`) for whatever order
    /// is currently at the front of its queue.
    pub(in crate::sim) fn update_heli_retreat_mode(&mut self, ui: usize) {
        if self.units.kind[ui] != UnitKind::Helicopter as u8 {
            return;
        }
        let Some(order) = self.units.order_queue[ui].front().copied() else {
            self.units.heli_retreat_mode[ui] = 0;
            return;
        };
        let fast = self.is_fast_flight_order(ui, &order);
        self.units.heli_retreat_mode[ui] = u8::from(fast);
        if fast {
            self.units.no_target_ticks[ui] = self.units.no_target_ticks[ui].max(12);
        }
    }

    /// Whether `order` requires helicopter `ui` to turn nose-forward and fly fast instead of
    /// reversing or flying sideways:
    /// - Always when returning to a Helipad for reload/repair (at any distance)
    /// - For `Move` / `FormationSlot` orders farther than `helicopter.reverse_max_dist` outside
    ///   the forward cone (`HELI_FORWARD_ARC_RAD`).
    fn is_fast_flight_order(&self, ui: usize, order: &UnitOrder) -> bool {
        match *order {
            UnitOrder::HelipadReload { .. } | UnitOrder::RepairAtBuilding { .. } => true,
            UnitOrder::Move { x, z } | UnitOrder::FormationSlot { x, z, .. } => {
                let dx = x - self.units.pos_x[ui];
                let dz = z - self.units.pos_z[ui];
                let max_rev = self.vars.helicopter.reverse_max_dist;
                if dx * dx + dz * dz <= max_rev * max_rev {
                    return false;
                }
                let ref_aim = if self.units.no_target_ticks[ui] < 12 {
                    self.units.last_combat_aim[ui]
                } else {
                    self.units.hull_heading[ui]
                };
                wrap_angle(dz.atan2(dx) - ref_aim).abs() > HELI_FORWARD_ARC_RAD
            }
            _ => false,
        }
    }

    /// Starts digging in or packing up. No-op if the unit is already in, or already heading to,
    /// the requested state. Reversing mid-transition keeps the progress made so far, so repeated
    /// orders never restart the timer.
    pub(super) fn set_fortify_target(&mut self, ui: usize, enable: bool) {
        let transitioning = (self.units.flags[ui] & UNIT_FLAG_FORTIFYING) != 0;
        let fortified = (self.units.flags[ui] & UNIT_FLAG_FORTIFIED) != 0;
        let heading_to_fortified = if transitioning {
            self.units.fortify_target[ui] == 1
        } else {
            fortified
        };
        if enable == heading_to_fortified {
            return;
        }
        let progress = if !transitioning {
            f32::from(u8::from(fortified))
        } else if heading_to_fortified {
            (1.0 - self.units.fortify_timer[ui] / self.vars.infantry.fortify_time).clamp(0.0, 1.0)
        } else {
            (self.units.fortify_timer[ui] / self.vars.infantry.unfortify_time).clamp(0.0, 1.0)
        };
        self.units.fortify_target[ui] = u8::from(enable);
        self.units.fortify_timer[ui] = if enable {
            ((1.0 - progress) * self.vars.infantry.fortify_time).max(SIM_TICK_DT)
        } else {
            (progress * self.vars.infantry.unfortify_time).max(SIM_TICK_DT)
        };
        self.units.flags[ui] |= UNIT_FLAG_FORTIFYING;
    }

    /// Begins packing the bazooka back to rifle mode. Runs in parallel with unfortifying if the
    /// unit is currently packing up a fortification so no extra wait time is stacked.
    pub(in crate::sim) fn begin_bazooka_pack(&mut self, ui: usize) {
        if self.units.kind[ui] != UnitKind::Infantry as u8
            || self.units.bazooka_state[ui] != BAZOOKA_STATE_BAZOOKA
        {
            return;
        }
        self.units.bazooka_react_sec[ui] = -1.0;
        self.units.bazooka_aim_sec[ui] = 0.0;
        self.units.bazooka_aim_target_id[ui] = 0;
        self.units.bazooka_stow_sec[ui] = -1.0;
        let mut pack_time = self.vars.infantry.bazooka_pack_time;
        if (self.units.flags[ui] & UNIT_FLAG_FORTIFYING) != 0 && self.units.fortify_target[ui] == 0
        {
            pack_time = pack_time.min(self.units.fortify_timer[ui]);
        }
        if pack_time <= 1e-4 {
            self.units.bazooka_pack_sec[ui] = 0.0;
            self.units.bazooka_state[ui] = BAZOOKA_STATE_RIFLE;
            self.units.flags[ui] &= !UNIT_FLAG_BAZOOKA_MODE;
        } else {
            self.units.bazooka_pack_sec[ui] = pack_time;
            self.units.bazooka_state[ui] = BAZOOKA_STATE_PACKING;
            self.units.flags[ui] |= UNIT_FLAG_BAZOOKA_MODE;
        }
    }

    /// Immediately resets an Infantry unit to `Rifle` state (used when garrisoning/transporting).
    pub(in crate::sim) fn reset_bazooka_to_rifle(&mut self, ui: usize) {
        self.units.bazooka_state[ui] = BAZOOKA_STATE_RIFLE;
        self.units.bazooka_react_sec[ui] = -1.0;
        self.units.bazooka_aim_sec[ui] = 0.0;
        self.units.bazooka_aim_target_id[ui] = 0;
        self.units.bazooka_pack_sec[ui] = 0.0;
        self.units.bazooka_stow_sec[ui] = -1.0;
        self.units.flags[ui] &= !UNIT_FLAG_BAZOOKA_MODE;
    }

    fn is_bazooka_target_id(&self, target_id: u32) -> bool {
        if let Some(ti) = self.units.index_of(target_id) {
            matches!(
                UnitKind::from_u8(self.units.kind[ti]),
                Some(UnitKind::Tank | UnitKind::Helicopter)
            )
        } else {
            self.buildings.index_of(target_id).is_some()
        }
    }

    /// Sets every unit's destination from the order at the front of its queue, and requests the
    /// flow fields that lead there. Orders that can no longer be carried out are dropped.
    pub(super) fn prepare_order_targets_and_flow_fields(&mut self) {
        let mut ff_requests: Vec<FlowRequest> = Vec::new();

        for i in 0..self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) == 0
                || (self.units.flags[i] & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);

            if kind == UnitKind::Engineer && self.units.order_queue[i].is_empty() {
                self.find_work_for_idle_engineer(i);
            }

            // Seamlessly advance through reached intermediate waypoints before computing this
            // tick's destination and flow field, so units keep running without pausing or braking.
            while is_intermediate_waypoint(&self.units.order_queue[i]) {
                let Some(UnitOrder::Move { x, z } | UnitOrder::FormationSlot { x, z, .. }) =
                    self.units.order_queue[i].front().copied()
                else {
                    break;
                };
                let dx = x - self.units.pos_x[i];
                let dz = z - self.units.pos_z[i];
                if dx * dx + dz * dz <= INTERMEDIATE_WAYPOINT_RADIUS * INTERMEDIATE_WAYPOINT_RADIUS
                {
                    self.units.order_queue[i].pop_front();
                    self.units.stuck_ticks[i] = 0;
                    self.units.circling_ticks[i] = 0;
                    self.units.closest_to_goal[i] = f32::MAX;
                    self.update_heli_retreat_mode(i);
                } else {
                    break;
                }
            }

            let goal = match self.units.order_queue[i].front().copied() {
                Some(order) => self.order_goal(i, order),
                None => Goal::Here,
            };
            if let Goal::Cancel = goal {
                self.units.order_queue[i].pop_front();
                self.update_heli_retreat_mode(i);
            }
            let Goal::At(gx, gz) = goal else {
                self.units.target_x[i] = self.units.pos_x[i];
                self.units.target_z[i] = self.units.pos_z[i];
                continue;
            };

            self.units.target_x[i] = gx;
            self.units.target_z[i] = gz;
            let dist_sq = (gx - self.units.pos_x[i]).powi(2) + (gz - self.units.pos_z[i]).powi(2);
            if kind == UnitKind::Infantry && self.units.bazooka_state[i] == BAZOOKA_STATE_BAZOOKA {
                if let Some(front) = self.units.order_queue[i].front().copied() {
                    let should_pack = match front {
                        UnitOrder::Garrison { .. } | UnitOrder::Board { .. } => true,
                        UnitOrder::Move { .. } | UnitOrder::FormationSlot { .. } => {
                            dist_sq > 0.25 * 0.25
                        }
                        UnitOrder::AttackEntity { target_id } => {
                            if !self.is_bazooka_target_id(target_id) {
                                true
                            } else {
                                let reach = self.vars.reach_mult(&self.units, i, &self.buildings)
                                    * self.vars.fog.range_mult(kind, self.units.pos_y[i]);
                                let baz_range = self.vars.weapons.bazooka.range * reach;
                                dist_sq > baz_range * baz_range
                            }
                        }
                        _ => false,
                    };
                    if should_pack {
                        self.begin_bazooka_pack(i);
                    }
                }
            }
            if dist_sq > 9.0 {
                if let Some(layer) = NavLayer::for_unit(kind) {
                    ff_requests.push(FlowRequest {
                        layer,
                        team: self.units.team[i],
                        from: (self.units.pos_x[i], self.units.pos_z[i]),
                        goal: (gx, gz),
                    });
                }
            }
        }

        self.update_dug_in();
        self.flow_fields
            .ensure_fields(&self.terrain, &ff_requests, self.tick);
    }

    /// Where unit `i` has to go to carry out `order`.
    fn order_goal(&mut self, i: usize, order: UnitOrder) -> Goal {
        match order {
            UnitOrder::Move { x, z }
            | UnitOrder::FormationSlot { x, z, .. }
            | UnitOrder::Build { x, z, .. } => Goal::At(x, z),
            UnitOrder::Fortify { .. } => Goal::Here,
            UnitOrder::AttackEntity { target_id } => self.attack_goal(i, target_id),
            UnitOrder::Garrison { building_id } => self.garrison_goal(i, building_id),
            UnitOrder::RepairOrAssist { building_id } => self.repair_building_goal(i, building_id),
            UnitOrder::RepairUnit { unit_id } => self.repair_tank_goal(i, unit_id),
            UnitOrder::CollectScrap { scrap_id } => self.scrap_goal(scrap_id),
            UnitOrder::AreaCollectScrap {
                center_x,
                center_z,
                radius,
            } => self.scrap_area_goal(i, center_x, center_z, radius),
            UnitOrder::HelipadReload { helipad_id } => self.helipad_goal(helipad_id),
            UnitOrder::RepairAtBuilding { building_id } => self.repair_bay_goal(i, building_id),
            UnitOrder::Board { transport_id } => self.boarding_goal(transport_id),
            UnitOrder::PickUp { x, z } | UnitOrder::Unload { x, z } => Goal::At(x, z),
        }
    }

    fn attack_goal(&self, i: usize, target_id: u32) -> Goal {
        if let Some(ti) = self.units.index_of(target_id) {
            let tf = self.units.flags[ti];
            if (tf & UNIT_FLAG_ALIVE) != 0 && (tf & UNIT_FLAG_DOCKED) == 0 {
                return Goal::At(self.units.pos_x[ti], self.units.pos_z[ti]);
            }
        } else if let Some(bi) = self.buildings.index_of(target_id) {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0 {
                let bkind = BuildingKind::from_u8(self.buildings.kind[bi]);
                if bkind.is_some_and(BuildingKind::is_bridge)
                    && (self.buildings.flags[bi] & crate::types::BLDG_FLAG_RUINED) != 0
                {
                    return Goal::Cancel;
                }
                let is_civ = bkind.is_some_and(BuildingKind::is_civilian);
                if is_civ {
                    let my_team = self.units.team[i];
                    let bx = self.buildings.pos_x[bi];
                    let bz = self.buildings.pos_z[bi];
                    if self.fow.is_live_visible(my_team, bx, bz)
                        && !self.building_has_enemy_occupant(bi, my_team)
                    {
                        return Goal::Cancel;
                    }
                }
                return self.building_center(bi);
            }
        }
        Goal::Cancel
    }

    fn building_has_enemy_occupant(&self, bi: usize, my_team: u8) -> bool {
        self.buildings.garrison_units[bi].iter().any(|&uid| {
            self.units.index_of(uid).is_some_and(|ui| {
                (self.units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                    && self.units.hp[ui] > 0.0
                    && self.units.team[ui] != my_team
            })
        })
    }

    fn building_center(&self, bi: usize) -> Goal {
        Goal::At(self.buildings.pos_x[bi], self.buildings.pos_z[bi])
    }

    fn dist_sq_to_building(&self, i: usize, bi: usize) -> f32 {
        (self.buildings.pos_x[bi] - self.units.pos_x[i]).powi(2)
            + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2)
    }

    /// Lets units that have reached their destination do what they were ordered to do there.
    pub(super) fn carry_out_orders(&mut self, dt: f32) {
        self.buildings.engineers_working.fill(0);
        self.reset_service_bays();
        for f in &mut self.scrap.flags {
            *f &= !SCRAP_FLAG_SALVAGING;
        }
        let mut crews = Crews::new(self.buildings.len());

        for i in 0..self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) == 0 {
                continue;
            }
            self.units.flags[i] &= !UNIT_FLAG_WORKING;
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);

            // Units inside a building are invisible, so make sure none is stuck there.
            if self.units.transport_id[i] != 0 {
                self.release_stale_passenger(i);
            } else {
                self.release_stale_docking(i, kind);
            }
            self.release_stale_garrison(i);
            if kind == UnitKind::Infantry {
                self.regenerate_infantry(i, dt);
                self.step_fortify_timer(i, dt);
                self.step_bazooka_pack_timer(i, dt);
            }
            if kind == UnitKind::Engineer && (self.units.flags[i] & UNIT_FLAG_GARRISONED) != 0 {
                // It can't reach any other work until it leaves.
                self.repair_from_inside(i, &mut crews);
                continue;
            }

            if kind == UnitKind::Helicopter {
                self.step_transport(i, dt);
            }

            let Some(order) = self.units.order_queue[i].front().copied() else {
                continue;
            };
            // A queued order can reach the front after the unit has dug in.
            if order_requires_unfortified(&order) {
                self.set_fortify_target(i, false);
                self.begin_bazooka_pack(i);
            }
            self.carry_out_order(i, kind, order, dt, &mut crews);
        }

        self.advance_construction_and_repair(&crews, dt);
        self.repair_tanks_in_field(&crews, dt);
        self.step_derrick_capture(&crews, dt);
    }

    fn carry_out_order(
        &mut self,
        i: usize,
        kind: UnitKind,
        order: UnitOrder,
        dt: f32,
        crews: &mut Crews,
    ) {
        let able = match order {
            UnitOrder::Garrison { .. } | UnitOrder::Board { .. } => kind.can_garrison(),
            UnitOrder::RepairUnit { .. } => kind == UnitKind::Engineer,
            UnitOrder::HelipadReload { .. }
            | UnitOrder::PickUp { .. }
            | UnitOrder::Unload { .. } => kind == UnitKind::Helicopter,
            UnitOrder::RepairAtBuilding { .. } => kind == UnitKind::Tank,
            _ => true,
        };
        if !able {
            self.units.order_queue[i].pop_front();
            return;
        }
        match order {
            UnitOrder::Fortify { enable } => {
                if kind == UnitKind::Infantry {
                    self.set_fortify_target(i, enable);
                }
                self.units.order_queue[i].pop_front();
            }
            UnitOrder::Garrison { building_id } => self.enter_garrison(i, building_id),
            UnitOrder::Build { kind, x, z } => self.start_building(i, kind, x, z),
            UnitOrder::RepairOrAssist { building_id } => {
                self.work_on_building(i, building_id, crews);
            }
            UnitOrder::RepairUnit { unit_id } => self.work_on_tank(i, unit_id, crews),
            UnitOrder::CollectScrap { scrap_id } => self.salvage_scrap(i, scrap_id, dt),
            UnitOrder::HelipadReload { helipad_id } => self.use_helipad(i, helipad_id, dt),
            UnitOrder::RepairAtBuilding { building_id } => {
                self.use_repair_bay(i, building_id, dt);
            }
            // Movement and combat carry these out.
            UnitOrder::Move { .. }
            | UnitOrder::FormationSlot { .. }
            | UnitOrder::AttackEntity { .. }
            | UnitOrder::AreaCollectScrap { .. } => {}
            // `step_transport` does.
            UnitOrder::Board { .. } | UnitOrder::PickUp { .. } | UnitOrder::Unload { .. } => {}
        }
    }

    /// Infantry slowly recover some of their health once they have been out of combat for a while.
    fn regenerate_infantry(&mut self, i: usize, dt: f32) {
        self.units.time_since_damaged[i] = (self.units.time_since_damaged[i] + dt).min(60.0);
        let regen_cap = self.units.max_hp[i] * self.vars.infantry.regen_max;
        if self.units.time_since_damaged[i] >= self.vars.infantry.regen_delay
            && self.units.hp[i] > 0.0
            && self.units.hp[i] < regen_cap
        {
            self.units.hp[i] =
                (self.units.hp[i] + self.vars.infantry.regen_per_sec * dt).min(regen_cap);
        }
    }

    fn step_fortify_timer(&mut self, i: usize, dt: f32) {
        if (self.units.flags[i] & UNIT_FLAG_FORTIFYING) == 0 {
            return;
        }
        self.units.fortify_timer[i] -= dt;
        if self.units.fortify_timer[i] <= 0.0 {
            self.units.fortify_timer[i] = 0.0;
            self.units.flags[i] &= !UNIT_FLAG_FORTIFYING;
            if self.units.fortify_target[i] == 1 {
                self.units.flags[i] |= UNIT_FLAG_FORTIFIED;
                self.counters.fortifies_completed += 1;
            } else {
                self.units.flags[i] &= !UNIT_FLAG_FORTIFIED;
            }
        }
    }

    fn step_bazooka_pack_timer(&mut self, i: usize, dt: f32) {
        if self.units.bazooka_state[i] != BAZOOKA_STATE_PACKING {
            return;
        }
        self.units.bazooka_pack_sec[i] -= dt;
        if self.units.bazooka_pack_sec[i] <= 1e-4 {
            self.units.bazooka_pack_sec[i] = 0.0;
            self.units.bazooka_state[i] = BAZOOKA_STATE_RIFLE;
            self.units.flags[i] &= !UNIT_FLAG_BAZOOKA_MODE;
        }
    }
}

/// Whether a unit must pack up its fortification to carry out `order`.
#[inline]
pub(super) fn order_requires_unfortified(order: &UnitOrder) -> bool {
    matches!(
        order,
        UnitOrder::Move { .. }
            | UnitOrder::FormationSlot { .. }
            | UnitOrder::Garrison { .. }
            | UnitOrder::Board { .. }
    )
}
