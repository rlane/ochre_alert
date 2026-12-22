//! Helipads and factories servicing one docked unit at a time.

use crate::sim::World;
use crate::types::{
    BuildingKind, UnitKind, UnitOrder, BLDG_FLAG_ALIVE, BLDG_FLAG_RELOADING_HELI,
    BLDG_FLAG_REPAIRING_UNIT, BLDG_FLAG_UNDER_CONSTRUCTION, HELI_HOVER_ALTITUDE, HELI_MAX_ROCKETS,
    UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_MOVING, UNIT_FLAG_WORKING,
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
        if !self.demo_mode
            && self.buildings.owner[bi] != player_id
            && self.units.owner[ui] != player_id
        {
            return false;
        }
        self.eject_docked_unit_internal(ui, bi, false);
        true
    }

    /// Maximum horizontal distance (tiles) from a Helipad center within which a Helicopter can
    /// dock and reload/repair.
    pub(super) const HELIPAD_DOCK_RADIUS: f32 = 4.2;

    /// Returns `true` iff building `bi` is an alive completed Helipad or Factory whose single
    /// service slot (`reloading_heli_id[bi]`) is STILL actively held by a valid same-team unit
    /// needing service (`Helipad`: Helicopter needing rockets OR HP; `Factory`: Tank needing HP).
    pub(super) fn is_building_service_slot_occupied(&self, bi: usize) -> bool {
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
                let needs_service =
                    self.units.rocket_count[ui] < HELI_MAX_ROCKETS || self.unit_needs_hp_repair(ui);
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
    pub(super) fn unit_needs_hp_repair(&self, ui: usize) -> bool {
        self.units.hp[ui] < self.units.max_hp[ui] - FULL_HP_TOLERANCE
    }

    /// Backwards-compatible alias for Helipad slot occupancy check.
    #[inline]
    fn is_helipad_actively_occupied(&self, bi: usize) -> bool {
        self.is_building_service_slot_occupied(bi)
    }

    /// Clears any building service occupancy slot currently referencing `unit_id`.
    pub(super) fn release_helipad_slot_for_heli(&mut self, unit_id: u32) {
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
    pub(super) fn eject_docked_unit_by_index(&mut self, ui: usize, move_to_rally: bool) {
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
    pub(super) fn eject_docked_unit_internal(&mut self, ui: usize, bi: usize, move_to_rally: bool) {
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

    pub(super) fn find_nearest_friendly_factory(
        &self,
        team: u8,
        x: f32,
        z: f32,
        already_assigned: &[u32],
    ) -> Option<u32> {
        let mut best_free: Option<(f32, u32)> = None;
        let mut best_any: Option<(f32, u32)> = None;
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
                || self.buildings.team[bi] != team
                || self.buildings.kind[bi] != BuildingKind::Factory as u8
            {
                continue;
            }
            let fid = self.buildings.ids[bi];
            let d_sq =
                (self.buildings.pos_x[bi] - x).powi(2) + (self.buildings.pos_z[bi] - z).powi(2);
            if best_any.is_none_or(|b| d_sq < b.0) {
                best_any = Some((d_sq, fid));
            }
            let free =
                !self.is_building_service_slot_occupied(bi) && !already_assigned.contains(&fid);
            if free && best_free.is_none_or(|b| d_sq < b.0) {
                best_free = Some((d_sq, fid));
            }
        }
        best_free.or(best_any).map(|b| b.1)
    }

    pub(super) fn find_nearest_friendly_helipad(
        &self,
        team: u8,
        x: f32,
        z: f32,
        already_assigned: &[u32],
    ) -> Option<u32> {
        let mut best_free: Option<(f32, u32)> = None;
        let mut best_any: Option<(f32, u32)> = None;
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
                || self.buildings.team[bi] != team
                || self.buildings.kind[bi] != BuildingKind::Helipad as u8
            {
                continue;
            }
            let pid = self.buildings.ids[bi];
            let d_sq =
                (self.buildings.pos_x[bi] - x).powi(2) + (self.buildings.pos_z[bi] - z).powi(2);
            if best_any.is_none_or(|b| d_sq < b.0) {
                best_any = Some((d_sq, pid));
            }
            let free = !self.is_helipad_actively_occupied(bi) && !already_assigned.contains(&pid);
            if free && best_free.is_none_or(|b| d_sq < b.0) {
                best_free = Some((d_sq, pid));
            }
        }
        best_free.or(best_any).map(|b| b.1)
    }
}
