//! A unit's order queue, and where its current order sends it.

use crate::pathfind::NavLayer;
use crate::sim::World;
use crate::types::{
    wrap_angle, BuildingKind, UnitKind, UnitOrder, BLDG_FLAG_ALIVE, BLDG_FLAG_UNDER_CONSTRUCTION,
    ENGINEER_AUTO_REPAIR_RADIUS, ENGINEER_TANK_REPAIR_HP_CAP_RATIO, FORTIFY_DIG_IN_SEC,
    FORTIFY_PACK_UP_SEC, SIM_TICK_DT, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED,
    UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_MOVING, UNIT_FLAG_REVEALED,
};
use std::f32::consts::FRAC_PI_2;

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
            // Helicopter retreat nose-lock release: if player issues an explicit Move/Formation
            // order strictly > 90° (with 5° margin so exact 90° sideways strafing stays nose-locked)
            // away from current combat target/facing, immediately release nose-lock so the
            // Helicopter turns forward and flees at full 10.5 speed!
            if self.units.kind[ui] == UnitKind::Helicopter as u8 {
                const RETREAT_ORDER_RAD: f32 = FRAC_PI_2 + 0.09; // ~95°
                match order {
                    UnitOrder::Move { x, z } | UnitOrder::FormationSlot { x, z, .. } => {
                        let dx = x - self.units.pos_x[ui];
                        let dz = z - self.units.pos_z[ui];
                        if dx * dx + dz * dz > 2.25 {
                            let move_ang = dz.atan2(dx);
                            let ref_aim = if self.units.no_target_ticks[ui] < 12 {
                                self.units.last_combat_aim[ui]
                            } else {
                                self.units.hull_heading[ui]
                            };
                            if wrap_angle(move_ang - ref_aim).abs() > RETREAT_ORDER_RAD {
                                self.units.heli_retreat_mode[ui] = 1;
                                self.units.no_target_ticks[ui] =
                                    self.units.no_target_ticks[ui].max(12);
                            } else {
                                self.units.heli_retreat_mode[ui] = 0;
                            }
                        } else {
                            self.units.heli_retreat_mode[ui] = 0;
                        }
                    }
                    _ => {
                        self.units.heli_retreat_mode[ui] = 0;
                    }
                }
            }
            self.units.order_queue[ui].clear();
            self.units.formation_arrived[ui] = 0;
        }
        self.units.order_queue[ui].push_back(order);
        self.units.has_manual_order[ui] = 1;
        self.units.stuck_ticks[ui] = 0;
        self.units.osc_ticks[ui] = 0;
        self.units.escape_ticks[ui] = 0;
        self.units.osc_settle_ticks[ui] = 0;
        self.units.progress_anchor_x[ui] = self.units.pos_x[ui];
        self.units.progress_anchor_z[ui] = self.units.pos_z[ui];
        if !shift_queue {
            self.units.heading_hist_len[ui] = 0;
            self.units.heading_hist_head[ui] = 0;
        }
        if order_requires_unfortified(&order) {
            if self.demo_mode {
                self.units.flags[ui] &= !UNIT_FLAG_FORTIFIED;
            } else {
                self.set_fortify_target(ui, false);
            }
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
            (1.0 - self.units.fortify_timer[ui] / FORTIFY_DIG_IN_SEC).clamp(0.0, 1.0)
        } else {
            (self.units.fortify_timer[ui] / FORTIFY_PACK_UP_SEC).clamp(0.0, 1.0)
        };
        self.units.fortify_target[ui] = u8::from(enable);
        self.units.fortify_timer[ui] = if enable {
            ((1.0 - progress) * FORTIFY_DIG_IN_SEC).max(SIM_TICK_DT)
        } else {
            (progress * FORTIFY_PACK_UP_SEC).max(SIM_TICK_DT)
        };
        self.units.flags[ui] |= UNIT_FLAG_FORTIFYING;
    }

    pub(super) fn prepare_order_targets_and_flow_fields(&mut self) {
        let mut ff_requests: Vec<(NavLayer, f32, f32)> = Vec::new();

        for i in 0..self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) == 0
                || (self.units.flags[i] & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);

            // Auto-repair / Auto-reclaim idle Engineers
            if kind == UnitKind::Engineer && self.units.order_queue[i].is_empty() {
                let team = self.units.team[i];
                let px = self.units.pos_x[i];
                let pz = self.units.pos_z[i];

                if self.units.auto_repair[i] != 0 {
                    // Priority 1: damaged/under-construction friendly production buildings
                    // Priority 2: damaged friendly-garrisoned Civilian Buildings (< 2/3 HP)
                    let mut best_prod_bldg: Option<(f32, u32)> = None;
                    let mut best_civ_bldg: Option<(f32, u32)> = None;
                    self.spatial
                        .for_each_building(px, pz, ENGINEER_AUTO_REPAIR_RADIUS, |bi| {
                            let Some(cap_hp) = self.building_repair_cap_for_team(bi, team) else {
                                return;
                            };
                            let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                                .unwrap_or(BuildingKind::Barracks);
                            let under_const =
                                (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0;
                            let needs_work = if bkind.is_civilian() {
                                self.buildings.hp[bi] < cap_hp - 0.5
                            } else {
                                under_const || self.buildings.hp[bi] < cap_hp - 1.0
                            };
                            if needs_work {
                                let d_sq = (self.buildings.pos_x[bi] - px).powi(2)
                                    + (self.buildings.pos_z[bi] - pz).powi(2);
                                if bkind.is_civilian() {
                                    if best_civ_bldg.is_none_or(|b| d_sq < b.0) {
                                        best_civ_bldg = Some((d_sq, self.buildings.ids[bi]));
                                    }
                                } else if best_prod_bldg.is_none_or(|b| d_sq < b.0) {
                                    best_prod_bldg = Some((d_sq, self.buildings.ids[bi]));
                                }
                            }
                        });
                    if let Some((_, bid)) = best_prod_bldg.or(best_civ_bldg) {
                        self.units.order_queue[i]
                            .push_back(UnitOrder::RepairOrAssist { building_id: bid });
                    } else {
                        // Priority 3: nearby damaged friendly Tanks (< 50% HP)
                        let mut best_tank: Option<(f32, u32)> = None;
                        self.spatial.for_each_ground_unit(
                            px,
                            pz,
                            ENGINEER_AUTO_REPAIR_RADIUS,
                            |ti| {
                                if ti == i || self.units.team[ti] != team {
                                    return;
                                }
                                let tf = self.units.flags[ti];
                                if (tf & UNIT_FLAG_ALIVE) == 0
                                    || (tf & UNIT_FLAG_DOCKED) != 0
                                    || self.units.kind[ti] != UnitKind::Tank as u8
                                {
                                    return;
                                }
                                let cap_hp =
                                    self.units.max_hp[ti] * ENGINEER_TANK_REPAIR_HP_CAP_RATIO;
                                if self.units.hp[ti] < cap_hp - 0.5 {
                                    let d_sq = (self.units.pos_x[ti] - px).powi(2)
                                        + (self.units.pos_z[ti] - pz).powi(2);
                                    if best_tank.is_none_or(|b| d_sq < b.0) {
                                        best_tank = Some((d_sq, self.units.ids[ti]));
                                    }
                                }
                            },
                        );
                        if let Some((_, tid)) = best_tank {
                            self.units.order_queue[i]
                                .push_back(UnitOrder::RepairUnit { unit_id: tid });
                        }
                    }
                }

                if self.units.order_queue[i].is_empty() && self.units.auto_reclaim[i] != 0 {
                    let rcx = self.units.reclaim_center_x[i];
                    let rcz = self.units.reclaim_center_z[i];
                    let rad = self.units.reclaim_radius[i];
                    let mut best_scrap: Option<(f32, u32)> = None;
                    self.spatial.for_each_scrap(rcx, rcz, rad, |si| {
                        if !self.fow.is_scrap_visible_to_team(&self.scrap, si, team) {
                            return;
                        }
                        let d_sq = (self.scrap.pos_x[si] - px).powi(2)
                            + (self.scrap.pos_z[si] - pz).powi(2);
                        if best_scrap.is_none_or(|b| d_sq < b.0) {
                            best_scrap = Some((d_sq, self.scrap.ids[si]));
                        }
                    });
                    if let Some((_, sid)) = best_scrap {
                        self.units.order_queue[i]
                            .push_back(UnitOrder::CollectScrap { scrap_id: sid });
                    }
                }
            }

            let Some(order) = self.units.order_queue[i].front().copied() else {
                self.units.target_x[i] = self.units.pos_x[i];
                self.units.target_z[i] = self.units.pos_z[i];
                continue;
            };

            let goal = match order {
                UnitOrder::Move { x, z } => Some((x, z)),
                UnitOrder::FormationSlot { x, z, .. } => Some((x, z)),
                UnitOrder::Build { x, z, .. } => Some((x, z)),
                UnitOrder::AttackEntity { target_id } => {
                    if let Some(ti) = self.units.index_of(target_id) {
                        let tf = self.units.flags[ti];
                        if (tf & UNIT_FLAG_ALIVE) != 0 && (tf & UNIT_FLAG_DOCKED) == 0 {
                            Some((self.units.pos_x[ti], self.units.pos_z[ti]))
                        } else {
                            self.units.order_queue[i].pop_front();
                            None
                        }
                    } else if let Some(bi) = self.buildings.index_of(target_id) {
                        if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0 {
                            Some((self.buildings.pos_x[bi], self.buildings.pos_z[bi]))
                        } else {
                            self.units.order_queue[i].pop_front();
                            None
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                        None
                    }
                }
                UnitOrder::Garrison { building_id } => {
                    if let Some(bi) = self.buildings.index_of(building_id) {
                        let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                            .unwrap_or(BuildingKind::Barracks);
                        let alive = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0;
                        let cap = bkind.garrison_capacity() as usize;
                        let my_team = self.units.team[i];
                        let bx = self.buildings.pos_x[bi];
                        let bz = self.buildings.pos_z[bi];
                        let d_sq =
                            (bx - self.units.pos_x[i]).powi(2) + (bz - self.units.pos_z[i]).powi(2);
                        let mut friendly_inside = false;
                        let mut enemy_inside = false;
                        let mut enemy_revealed = false;
                        for &uid in &self.buildings.garrison_units[bi] {
                            if let Some(oi) = self.units.index_of(uid) {
                                if self.units.team[oi] == my_team {
                                    friendly_inside = true;
                                } else {
                                    enemy_inside = true;
                                    if (self.units.flags[oi] & UNIT_FLAG_REVEALED) != 0 {
                                        enemy_revealed = true;
                                    }
                                }
                            }
                        }
                        let full = self.buildings.garrison_units[bi].len() >= cap;
                        let enter_r = (self.buildings.footprint_x[bi]
                            .max(self.buildings.footprint_z[bi])
                            as f32)
                            * 0.5
                            + 3.0;
                        let probe_r = enter_r + 2.0;
                        let known_blocked = !alive
                            || !bkind.is_civilian()
                            || (friendly_inside && full)
                            || (enemy_inside && enemy_revealed)
                            || (d_sq <= probe_r * probe_r && (full || enemy_inside));
                        if known_blocked {
                            self.units.order_queue[i].pop_front();
                            self.units.flags[i] &= !UNIT_FLAG_MOVING;
                            self.units.stuck_ticks[i] = 0;
                            None
                        } else {
                            Some((bx, bz))
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                        self.units.flags[i] &= !UNIT_FLAG_MOVING;
                        self.units.stuck_ticks[i] = 0;
                        None
                    }
                }
                UnitOrder::RepairOrAssist { building_id } => {
                    if let Some(bi) = self.buildings.index_of(building_id) {
                        let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                            .unwrap_or(BuildingKind::Barracks);
                        let my_team = self.units.team[i];
                        let alive = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0;
                        let valid = if !alive {
                            false
                        } else if bkind.is_oil_derrick() {
                            self.buildings.team[bi] != my_team
                        } else if let Some(cap_hp) = self.building_repair_cap_for_team(bi, my_team)
                        {
                            if bkind.is_civilian() {
                                self.buildings.hp[bi] < cap_hp - 0.05
                            } else {
                                true
                            }
                        } else {
                            false
                        };
                        if valid {
                            Some((self.buildings.pos_x[bi], self.buildings.pos_z[bi]))
                        } else {
                            self.units.order_queue[i].pop_front();
                            None
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                        None
                    }
                }
                UnitOrder::RepairUnit { unit_id } => {
                    if let Some(ti) = self.units.index_of(unit_id) {
                        let tf = self.units.flags[ti];
                        let cap_hp = self.units.max_hp[ti] * ENGINEER_TANK_REPAIR_HP_CAP_RATIO;
                        if (tf & UNIT_FLAG_ALIVE) != 0
                            && (tf & UNIT_FLAG_DOCKED) == 0
                            && self.units.kind[ti] == UnitKind::Tank as u8
                            && self.units.team[ti] == self.units.team[i]
                            && self.units.hp[ti] < cap_hp - 0.05
                        {
                            Some((self.units.pos_x[ti], self.units.pos_z[ti]))
                        } else {
                            self.units.order_queue[i].pop_front();
                            None
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                        None
                    }
                }
                UnitOrder::RepairAtBuilding { building_id } => {
                    if let Some(bi) = self.buildings.index_of(building_id) {
                        let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                            .unwrap_or(BuildingKind::Factory);
                        let valid_bldg = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                            && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                            && self.buildings.team[bi] == self.units.team[i];
                        if !valid_bldg {
                            self.units.order_queue[i].pop_front();
                            None
                        } else if bkind == BuildingKind::Factory {
                            let door_dir = if self.buildings.team[bi] == 1 {
                                -1.0_f32
                            } else {
                                1.0_f32
                            };
                            let dx = (self.buildings.pos_x[bi] + door_dir * 4.35)
                                .clamp(2.5, self.terrain.width as f32 - 2.5);
                            let dz = self.buildings.pos_z[bi]
                                .clamp(2.5, self.terrain.height as f32 - 2.5);
                            Some((dx, dz))
                        } else {
                            Some((self.buildings.pos_x[bi], self.buildings.pos_z[bi]))
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                        None
                    }
                }
                UnitOrder::CollectScrap { scrap_id } => {
                    if let Some(si) = self.scrap.index_of(scrap_id) {
                        Some((self.scrap.pos_x[si], self.scrap.pos_z[si]))
                    } else {
                        self.units.order_queue[i].pop_front();
                        None
                    }
                }
                UnitOrder::AreaCollectScrap {
                    center_x,
                    center_z,
                    radius,
                } => {
                    let team = self.units.team[i];
                    let px = self.units.pos_x[i];
                    let pz = self.units.pos_z[i];
                    let mut best: Option<(f32, f32, f32, u32)> = None;
                    self.spatial
                        .for_each_scrap(center_x, center_z, radius, |si| {
                            if !self.fow.is_scrap_visible_to_team(&self.scrap, si, team) {
                                return;
                            }
                            let d_sq = (self.scrap.pos_x[si] - px).powi(2)
                                + (self.scrap.pos_z[si] - pz).powi(2);
                            if best.is_none_or(|b| d_sq < b.0) {
                                best = Some((
                                    d_sq,
                                    self.scrap.pos_x[si],
                                    self.scrap.pos_z[si],
                                    self.scrap.ids[si],
                                ));
                            }
                        });
                    if let Some((_, sx, sz, sid)) = best {
                        self.units.order_queue[i]
                            .push_front(UnitOrder::CollectScrap { scrap_id: sid });
                        Some((sx, sz))
                    } else {
                        Some((center_x, center_z))
                    }
                }
                UnitOrder::HelipadReload { helipad_id } => {
                    if let Some(bi) = self.buildings.index_of(helipad_id) {
                        Some((self.buildings.pos_x[bi], self.buildings.pos_z[bi]))
                    } else {
                        self.units.order_queue[i].pop_front();
                        None
                    }
                }
                UnitOrder::Fortify { .. } => None,
            };

            if let Some((gx, gz)) = goal {
                self.units.target_x[i] = gx;
                self.units.target_z[i] = gz;
                let dist_sq =
                    (gx - self.units.pos_x[i]).powi(2) + (gz - self.units.pos_z[i]).powi(2);
                if dist_sq > 9.0 {
                    if let Some(layer) = NavLayer::for_unit(kind) {
                        ff_requests.push((layer, gx, gz));
                    }
                }
            } else {
                self.units.target_x[i] = self.units.pos_x[i];
                self.units.target_z[i] = self.units.pos_z[i];
            }
        }

        // Pass all requests into bucket-deduplicated LRU flow-field cache (zero thrashing)
        self.flow_fields
            .ensure_fields(&self.terrain, &ff_requests, self.tick);
    }
}

/// Whether a unit must pack up its fortification to carry out `order`.
#[inline]
pub(super) fn order_requires_unfortified(order: &UnitOrder) -> bool {
    matches!(
        order,
        UnitOrder::Move { .. } | UnitOrder::FormationSlot { .. } | UnitOrder::Garrison { .. }
    )
}
