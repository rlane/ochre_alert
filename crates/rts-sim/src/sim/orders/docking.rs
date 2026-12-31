//! Helipads and factories, which rearm and repair one docked unit at a time.
//!
//! `buildings.reloading_heli_id` is the unit in the service bay: a tank, if the building is a factory.

use super::engineers::paid_repair_hp_with_rate;
use super::Goal;
use crate::sim::World;
use crate::types::{
    BuildingKind, UnitKind, UnitOrder, BLDG_FLAG_ALIVE, BLDG_FLAG_RELOADING_HELI,
    BLDG_FLAG_REPAIRING_UNIT, BLDG_FLAG_UNDER_CONSTRUCTION, HELI_HOVER_ALTITUDE, UNIT_FLAG_ALIVE,
    UNIT_FLAG_DOCKED, UNIT_FLAG_LOF_BLOCKED, UNIT_FLAG_LOW_AMMO, UNIT_FLAG_MOVING,
    UNIT_FLAG_SHOOTING, UNIT_FLAG_WORKING,
};

/// HP a unit may be short of its maximum and still count as fully repaired. Every docking check
/// shares this: if they differ, a unit can be evicted from its bay before its repair completes.
const FULL_HP_TOLERANCE: f32 = 0.05;

impl World {
    /// Immediately ejects any unit currently docked inside `building_id` (Factory or Helipad) at its
    /// current HP and releases the service slot. Returns `true` if a unit was ejected.
    pub fn eject_docked_unit(&mut self, player_id: u8, building_id: u32) -> bool {
        let Some(bi) = self.buildings.index_of(building_id) else {
            return false;
        };
        let slot_uid = self.buildings.reloading_heli_id[bi];
        if slot_uid == 0 {
            return false;
        }
        let Some(ui) = self.units.index_of(slot_uid) else {
            self.buildings.reloading_heli_id[bi] = 0;
            self.buildings.flags[bi] &= !(BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT);
            return false;
        };
        if self.buildings.owner[bi] != player_id && self.units.owner[ui] != player_id {
            return false;
        }
        self.eject_docked_unit_internal(ui, bi, false);
        true
    }

    /// Maximum horizontal distance (tiles) from a Helipad center within which a Helicopter can
    /// dock and reload/repair.
    const HELIPAD_DOCK_RADIUS: f32 = 4.2;

    /// Returns `true` iff building `bi` is an alive completed Helipad or Factory whose single
    /// service slot (`reloading_heli_id[bi]`) is STILL actively held by a valid same-team unit
    /// needing service (`Helipad`: Helicopter needing rockets OR HP; `Factory`: Tank needing HP).
    fn is_building_service_slot_occupied(&self, bi: usize) -> bool {
        if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
            || (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
        {
            return false;
        }
        let bkind =
            BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        let cur_id = self.buildings.reloading_heli_id[bi];
        if cur_id == 0 {
            return false;
        }
        let Some(ui) = self.units.index_of(cur_id) else {
            return false;
        };
        if (self.units.flags[ui] & UNIT_FLAG_ALIVE) == 0
            || self.units.team[ui] != self.buildings.team[bi]
        {
            return false;
        }
        let bid = self.buildings.ids[bi];
        let docked_here = (self.units.flags[ui] & UNIT_FLAG_DOCKED) != 0
            && self.units.docked_building_id[ui] == bid;

        match bkind {
            BuildingKind::Helipad => {
                if self.units.kind[ui] != UnitKind::Helicopter as u8 {
                    return false;
                }
                let needs_service = self.units.rocket_count[ui] < self.vars.helicopter.max_rockets
                    || self.unit_needs_hp_repair(ui);
                if !needs_service {
                    return false;
                }
                let has_matching_order = matches!(
                    self.units.order_queue[ui].front(),
                    Some(UnitOrder::HelipadReload { helipad_id }) if *helipad_id == bid
                ) || matches!(
                    self.units.order_queue[ui].front(),
                    Some(UnitOrder::RepairAtBuilding { building_id }) if *building_id == bid
                );
                if !has_matching_order {
                    return false;
                }
                if docked_here {
                    return true;
                }
                let d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[ui]).powi(2)
                    + (self.buildings.pos_z[bi] - self.units.pos_z[ui]).powi(2);
                d_sq <= Self::HELIPAD_DOCK_RADIUS * Self::HELIPAD_DOCK_RADIUS
            }
            BuildingKind::Factory => {
                if self.units.kind[ui] != UnitKind::Tank as u8 {
                    return false;
                }
                if !self.unit_needs_hp_repair(ui) {
                    return false;
                }
                let has_matching_order = matches!(
                    self.units.order_queue[ui].front(),
                    Some(UnitOrder::RepairAtBuilding { building_id }) if *building_id == bid
                );
                has_matching_order && docked_here
            }
            _ => false,
        }
    }

    #[inline]
    pub(in crate::sim) fn unit_needs_hp_repair(&self, ui: usize) -> bool {
        self.units.hp[ui] < self.units.max_hp[ui] - FULL_HP_TOLERANCE
    }

    /// Clears any building service occupancy slot currently referencing `unit_id`.
    pub(in crate::sim) fn release_helipad_slot_for_heli(&mut self, unit_id: u32) {
        if unit_id == 0 {
            return;
        }
        for bi in 0..self.buildings.len() {
            if self.buildings.reloading_heli_id[bi] == unit_id {
                self.buildings.reloading_heli_id[bi] = 0;
                self.buildings.flags[bi] &= !(BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT);
            }
        }
    }

    /// Ejects docked unit `ui` from whatever Factory/Helipad it is currently docked inside.
    pub(in crate::sim) fn eject_docked_unit_by_index(&mut self, ui: usize, move_to_rally: bool) {
        let bid = self.units.docked_building_id[ui];
        if let Some(bi) = self.buildings.index_of(bid) {
            self.eject_docked_unit_internal(ui, bi, move_to_rally);
        } else {
            let uid = self.units.ids[ui];
            self.units.flags[ui] &= !UNIT_FLAG_DOCKED;
            self.units.docked_building_id[ui] = 0;
            self.units.reload_progress[ui] = 0.0;
            self.release_helipad_slot_for_heli(uid);
        }
    }

    /// Places docked unit `ui` outside building `bi`'s front door at its current HP,
    /// releases `bi`'s service slot, and optionally moves toward `bi`'s rally point.
    fn eject_docked_unit_internal(&mut self, ui: usize, bi: usize, move_to_rally: bool) {
        let uid = self.units.ids[ui];
        let bid = self.buildings.ids[bi];
        let uk = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Tank);
        let uteam = self.units.team[ui];
        let bkind = BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Factory);
        let bteam = self.buildings.team[bi];
        let bx = self.buildings.pos_x[bi];
        let bz = self.buildings.pos_z[bi];
        let rx = self.buildings.queue[bi].rally_x;
        let rz = self.buildings.queue[bi].rally_z;

        let (sx, sz, door_heading) = self.find_building_door_spawn(bkind, bteam, bx, bz, uk, uteam);
        let ground_y = self.terrain.sample_height(sx, sz);
        let sy = if uk.is_air() {
            ground_y.max(0.0) + HELI_HOVER_ALTITUDE
        } else {
            ground_y
        };
        let rally_dist_sq = (rx - sx).powi(2) + (rz - sz).powi(2);
        let heading = if move_to_rally && rally_dist_sq > 4.0 {
            (rz - sz).atan2(rx - sx)
        } else {
            door_heading
        };

        self.units.pos_x[ui] = sx;
        self.units.pos_y[ui] = sy;
        self.units.pos_z[ui] = sz;
        self.units.target_x[ui] = sx;
        self.units.target_z[ui] = sz;
        self.units.vel_x[ui] = 0.0;
        self.units.vel_z[ui] = 0.0;
        self.units.hull_heading[ui] = heading;
        self.units.turret_heading[ui] = heading;
        self.units.flags[ui] &= !(UNIT_FLAG_DOCKED | UNIT_FLAG_MOVING | UNIT_FLAG_WORKING);
        self.units.docked_building_id[ui] = 0;
        self.units.reload_progress[ui] = 0.0;

        if self.buildings.reloading_heli_id[bi] == uid {
            self.buildings.reloading_heli_id[bi] = 0;
        }
        self.buildings.flags[bi] &= !(BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT);

        if matches!(
            self.units.order_queue[ui].front(),
            Some(UnitOrder::RepairAtBuilding { building_id }) if *building_id == bid
        ) || matches!(
            self.units.order_queue[ui].front(),
            Some(UnitOrder::HelipadReload { helipad_id }) if *helipad_id == bid
        ) {
            self.units.order_queue[ui].pop_front();
        }

        if move_to_rally && self.units.order_queue[ui].is_empty() && rally_dist_sq > 4.0 {
            let (gx, gz) = if uk.is_air() {
                (rx, rz)
            } else {
                self.terrain.find_nearest_footprint_passable(
                    uk,
                    rx,
                    rz,
                    uk.footprint_clearance_margin(),
                    6,
                )
            };
            self.units.order_queue[ui].push_back(UnitOrder::Move { x: gx, z: gz });
        }
    }

    /// The nearest friendly building of `kind` that can service a unit, preferably a free one.
    /// Factories must be reachable from `(x, z)` (or `docked_building_id`) on [`NavLayer::Tank`].
    pub(in crate::sim) fn find_nearest_service_building(
        &mut self,
        kind: BuildingKind,
        team: u8,
        x: f32,
        z: f32,
        docked_building_id: u32,
        already_assigned: &[u32],
    ) -> Option<u32> {
        let docked_factory = (kind == BuildingKind::Factory && docked_building_id != 0)
            .then(|| self.buildings.index_of(docked_building_id))
            .flatten()
            .map(|di| {
                (
                    (self.buildings.pos_x[di], self.buildings.pos_z[di]),
                    self.factory_door(di),
                )
            });
        let mut best_free: Option<(f32, u32)> = None;
        let mut best_any: Option<(f32, u32)> = None;
        for bi in 0..self.buildings.len() {
            if !self.can_service_team(bi, kind, team) {
                continue;
            }
            let id = self.buildings.ids[bi];
            if kind == BuildingKind::Factory
                && !(docked_building_id != 0 && id == docked_building_id)
            {
                let center = (self.buildings.pos_x[bi], self.buildings.pos_z[bi]);
                let door = self.factory_door(bi);
                if !self.flow_fields.is_factory_reachable(
                    &self.terrain,
                    (x, z),
                    docked_factory,
                    center,
                    door,
                ) {
                    continue;
                }
            }
            let d_sq =
                (self.buildings.pos_x[bi] - x).powi(2) + (self.buildings.pos_z[bi] - z).powi(2);
            if best_any.is_none_or(|b| d_sq < b.0) {
                best_any = Some((d_sq, id));
            }
            let free =
                !self.is_building_service_slot_occupied(bi) && !already_assigned.contains(&id);
            if free && best_free.is_none_or(|b| d_sq < b.0) {
                best_free = Some((d_sq, id));
            }
        }
        best_free.or(best_any).map(|b| b.1)
    }

    fn can_service_team(&self, bi: usize, kind: BuildingKind, team: u8) -> bool {
        (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
            && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
            && self.buildings.team[bi] == team
            && self.buildings.kind[bi] == kind as u8
    }

    /// Where tanks drive into factory `bi`.
    fn factory_door(&self, bi: usize) -> (f32, f32) {
        let door_dir = if self.buildings.team[bi] == 1 {
            -1.0_f32
        } else {
            1.0_f32
        };
        (
            self.buildings.pos_x[bi] + door_dir * 4.35,
            self.buildings.pos_z[bi],
        )
    }

    // Destinations

    pub(super) fn helipad_goal(&self, helipad_id: u32) -> Goal {
        match self.buildings.index_of(helipad_id) {
            Some(bi) => self.building_center(bi),
            None => Goal::Cancel,
        }
    }

    pub(super) fn repair_bay_goal(&self, i: usize, building_id: u32) -> Goal {
        let Some(bi) = self.buildings.index_of(building_id) else {
            return Goal::Cancel;
        };
        let team = self.units.team[i];
        if self.can_service_team(bi, BuildingKind::Factory, team) {
            let (x, z) = self.factory_door(bi);
            Goal::At(
                x.clamp(2.5, self.terrain.width as f32 - 2.5),
                z.clamp(2.5, self.terrain.height as f32 - 2.5),
            )
        } else if self.can_service_team(bi, BuildingKind::Helipad, team) {
            self.building_center(bi)
        } else {
            Goal::Cancel
        }
    }

    // Service

    /// Clears last tick's service flags, and frees bays whose unit has died, left, been given other
    /// orders or finished.
    pub(super) fn reset_service_bays(&mut self) {
        for bi in 0..self.buildings.len() {
            self.buildings.flags[bi] &= !(BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT);
            let slot_uid = self.buildings.reloading_heli_id[bi];
            if slot_uid == 0 || self.is_building_service_slot_occupied(bi) {
                continue;
            }
            if let Some(ui) = self.units.index_of(slot_uid) {
                if (self.units.flags[ui] & UNIT_FLAG_DOCKED) != 0
                    && self.units.docked_building_id[ui] == self.buildings.ids[bi]
                {
                    self.eject_docked_unit_internal(ui, bi, false);
                }
            }
            self.buildings.reloading_heli_id[bi] = 0;
        }
    }

    /// Ejects a docked unit that has no order to be there, or whose building doesn't know about it.
    pub(super) fn release_stale_docking(&mut self, i: usize, kind: UnitKind) {
        let has_dock_order = matches!(
            self.units.order_queue[i].front(),
            Some(UnitOrder::HelipadReload { .. } | UnitOrder::RepairAtBuilding { .. })
        );
        if kind == UnitKind::Helicopter && !has_dock_order {
            self.units.reload_progress[i] = 0.0;
        }
        if (self.units.flags[i] & UNIT_FLAG_DOCKED) == 0 {
            return;
        }
        let uid = self.units.ids[i];
        let building_id = self.units.docked_building_id[i];
        let holds_slot = building_id != 0
            && self.buildings.index_of(building_id).is_some_and(|bi| {
                (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                    && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                    && self.buildings.reloading_heli_id[bi] == uid
            });
        if !has_dock_order || !holds_slot {
            self.eject_docked_unit_by_index(i, false);
        }
    }

    /// Rearms and repairs a helicopter that has reached its helipad.
    pub(super) fn use_helipad(&mut self, i: usize, helipad_id: u32, dt: f32) {
        let Some(bi) = self
            .buildings
            .index_of(helipad_id)
            .filter(|&bi| self.can_service_team(bi, BuildingKind::Helipad, self.units.team[i]))
        else {
            self.units.reload_progress[i] = 0.0;
            self.abandon_service(i);
            return;
        };
        let docked = self.is_docked_in(i, bi);
        let in_range = self.dist_sq_to_building(i, bi)
            <= Self::HELIPAD_DOCK_RADIUS * Self::HELIPAD_DOCK_RADIUS;
        if !docked && !in_range {
            self.units.reload_progress[i] = 0.0;
            return;
        }

        let needs_rockets = self.units.rocket_count[i] < self.vars.helicopter.max_rockets;
        let needs_hp = self.unit_needs_hp_repair(i);
        if !needs_rockets && !needs_hp {
            if !docked {
                self.units.reload_progress[i] = 0.0;
                self.units.flags[i] &= !UNIT_FLAG_LOW_AMMO;
            }
            self.finish_service(i, bi, docked);
            return;
        }
        if !self.enter_service_bay(i, bi) {
            return;
        }

        self.buildings.flags[bi] |= BLDG_FLAG_RELOADING_HELI;
        if needs_rockets {
            self.units.reload_progress[i] += dt;
            if self.units.reload_progress[i] >= self.vars.helicopter.rearm_time {
                self.units.rocket_count[i] = self.vars.helicopter.max_rockets;
                self.units.flags[i] &= !UNIT_FLAG_LOW_AMMO;
                self.units.reload_progress[i] = 0.0;
                self.counters.heli_reloads_completed += 1;
            }
        }
        if needs_hp {
            self.repair_in_bay(
                i,
                bi,
                UnitKind::Helicopter,
                self.vars.repair.helipad_per_sec * dt,
            );
        }
        if self.units.rocket_count[i] >= self.vars.helicopter.max_rockets
            && !self.unit_needs_hp_repair(i)
        {
            self.finish_service(i, bi, true);
        }
    }

    /// Repairs a tank that has reached its factory.
    pub(super) fn use_repair_bay(&mut self, i: usize, building_id: u32, dt: f32) {
        let Some(bi) = self
            .buildings
            .index_of(building_id)
            .filter(|&bi| self.can_service_team(bi, BuildingKind::Factory, self.units.team[i]))
        else {
            self.abandon_service(i);
            return;
        };
        let docked = self.is_docked_in(i, bi);
        let (door_x, door_z) = self.factory_door(bi);
        let door_d_sq =
            (door_x - self.units.pos_x[i]).powi(2) + (door_z - self.units.pos_z[i]).powi(2);
        let in_range = door_d_sq <= 2.75 * 2.75 || self.dist_sq_to_building(i, bi) <= 5.6 * 5.6;
        if !docked && !in_range {
            return;
        }

        if !self.unit_needs_hp_repair(i) {
            self.finish_service(i, bi, docked);
        } else if self.enter_service_bay(i, bi) {
            self.repair_in_bay(i, bi, UnitKind::Tank, self.vars.repair.factory_per_sec * dt);
            if !self.unit_needs_hp_repair(i) {
                self.finish_service(i, bi, true);
            }
        }
    }

    fn is_docked_in(&self, i: usize, bi: usize) -> bool {
        (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0
            && self.units.docked_building_id[i] == self.buildings.ids[bi]
            && self.buildings.reloading_heli_id[bi] == self.units.ids[i]
    }

    /// Drops the order because the building can't service this unit.
    fn abandon_service(&mut self, i: usize) {
        if (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0 {
            self.eject_docked_unit_by_index(i, false);
        }
        self.units.order_queue[i].pop_front();
    }

    fn finish_service(&mut self, i: usize, bi: usize, docked: bool) {
        if docked {
            self.units.hp[i] = self.units.max_hp[i];
            self.eject_docked_unit_internal(i, bi, true);
        } else {
            self.units.order_queue[i].pop_front();
        }
    }

    /// Returns `false` if another unit is in the bay.
    fn enter_service_bay(&mut self, i: usize, bi: usize) -> bool {
        let uid = self.units.ids[i];
        let occupant = self.buildings.reloading_heli_id[bi];
        if occupant != 0 && occupant != uid && self.is_building_service_slot_occupied(bi) {
            return false;
        }
        self.buildings.reloading_heli_id[bi] = uid;
        self.units.docked_building_id[i] = self.buildings.ids[bi];
        self.units.flags[i] |= UNIT_FLAG_DOCKED;
        self.units.flags[i] &= !(UNIT_FLAG_MOVING | UNIT_FLAG_SHOOTING | UNIT_FLAG_LOF_BLOCKED);
        self.units.pos_x[i] = self.buildings.pos_x[bi];
        self.units.pos_z[i] = self.buildings.pos_z[bi];
        self.units.vel_x[i] = 0.0;
        self.units.vel_z[i] = 0.0;
        true
    }

    fn repair_in_bay(&mut self, i: usize, bi: usize, kind: UnitKind, nominal_hp: f32) {
        self.buildings.flags[bi] |= BLDG_FLAG_REPAIRING_UNIT;
        let max_hp = self.units.max_hp[i];
        let cost_share = if kind == UnitKind::Tank {
            self.vars.repair.factory_cost
        } else {
            self.vars.repair.cost
        };
        let gain = paid_repair_hp_with_rate(
            &self.vars.repair,
            &mut self.players,
            self.units.owner[i],
            self.vars.unit(kind).cost,
            cost_share,
            max_hp,
            nominal_hp,
            (max_hp - self.units.hp[i]).max(0.0),
        );
        self.units.hp[i] = (self.units.hp[i] + gain).min(max_hp);
    }
}
