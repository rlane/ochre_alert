//! The local player's selection, and what the client shows about it.

use crate::sim::orders::Goal;
use crate::sim::World;
use crate::types::{
    BuildingKind, UnitOrder, BLDG_FLAG_ALIVE, BLDG_FLAG_SELECTED, SCRAP_FLAG_ACTIVE,
    UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_GARRISONED, UNIT_FLAG_SELECTED,
};
use serde::Serialize;

/// How a click or box changes the selection.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SelectMode {
    Replace,
    Add,
    Remove,
}

impl World {
    pub(super) fn clear_unit_selection(&mut self) {
        for f in &mut self.units.flags {
            *f &= !UNIT_FLAG_SELECTED;
        }
    }

    pub(super) fn clear_building_selection(&mut self) {
        for f in &mut self.buildings.flags {
            *f &= !BLDG_FLAG_SELECTED;
        }
        self.selected_building_id = 0;
    }

    /// Whether the player may select building `bi`: their own, or a neutral one that has actions.
    fn is_building_selectable(&self, player_id: u8, bi: usize) -> bool {
        self.buildings.owner[bi] == player_id
            || BuildingKind::from_u8(self.buildings.kind[bi])
                .is_some_and(|k| k.is_civilian() || k.is_oil_derrick() || k.is_bridge())
    }

    fn select_building_index(&mut self, bi: usize) {
        self.buildings.flags[bi] |= BLDG_FLAG_SELECTED;
        self.selected_building_id = self.buildings.ids[bi];
    }

    /// Selects or deselects one unit or building.
    pub(super) fn select_entity(&mut self, player_id: u8, entity_id: u32, mode: SelectMode) {
        if mode == SelectMode::Replace {
            self.clear_unit_selection();
            self.clear_building_selection();
        }
        if let Some(ui) = self.units.index_of(entity_id) {
            let flags = self.units.flags[ui];
            if (flags & UNIT_FLAG_ALIVE) == 0
                || (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                || self.units.owner[ui] != player_id
            {
                return;
            }
            if mode == SelectMode::Remove {
                self.units.flags[ui] &= !UNIT_FLAG_SELECTED;
            } else {
                self.units.flags[ui] |= UNIT_FLAG_SELECTED;
            }
        } else if let Some(bi) = self.buildings.index_of(entity_id) {
            if !self.is_building_selectable(player_id, bi) {
                return;
            }
            if mode == SelectMode::Remove {
                self.buildings.flags[bi] &= !BLDG_FLAG_SELECTED;
                if self.selected_building_id == entity_id {
                    self.selected_building_id = 0;
                }
            } else {
                self.select_building_index(bi);
            }
        }
    }

    /// Selects one building, or with `toggle` adds it to or removes it from the selected ones.
    pub(super) fn select_building(&mut self, player_id: u8, building_id: u32, toggle: bool) {
        if !toggle {
            self.clear_building_selection();
        }
        let Some(bi) = self.buildings.index_of(building_id) else {
            return;
        };
        if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
            || !self.is_building_selectable(player_id, bi)
        {
            return;
        }
        if toggle && (self.buildings.flags[bi] & BLDG_FLAG_SELECTED) != 0 {
            self.buildings.flags[bi] &= !BLDG_FLAG_SELECTED;
            if self.selected_building_id == building_id {
                self.selected_building_id = (0..self.buildings.len())
                    .find(|&k| (self.buildings.flags[k] & BLDG_FLAG_SELECTED) != 0)
                    .map_or(0, |k| self.buildings.ids[k]);
            }
        } else {
            self.select_building_index(bi);
        }
    }

    /// Selects the units in the rectangle between two opposite corners.
    pub(super) fn select_box(
        &mut self,
        player_id: u8,
        (x0, z0): (f32, f32),
        (x1, z1): (f32, f32),
        mode: SelectMode,
    ) {
        let xs = x0.min(x1)..=x0.max(x1);
        let zs = z0.min(z1)..=z0.max(z1);
        for i in 0..self.units.len() {
            if (self.units.flags[i] & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0 {
                continue;
            }
            let inside = self.units.owner[i] == player_id
                && xs.contains(&self.units.pos_x[i])
                && zs.contains(&self.units.pos_z[i]);
            if inside && mode != SelectMode::Remove {
                self.units.flags[i] |= UNIT_FLAG_SELECTED;
            } else if inside || mode == SelectMode::Replace {
                self.units.flags[i] &= !UNIT_FLAG_SELECTED;
            }
        }
    }

    /// Exports every selected local-player unit's full queued order chain as JSON (#9):
    /// `Array<{ unit_id: number, x: number, z: number, waypoints: Array<{ kind: string, x: number, z: number }> }>`.
    pub fn selected_order_chains_json(&self, player_id: u8) -> String {
        #[derive(Serialize)]
        struct Waypoint {
            kind: &'static str,
            x: f32,
            z: f32,
        }
        #[derive(Serialize)]
        struct Chain {
            unit_id: u32,
            x: f32,
            z: f32,
            waypoints: Vec<Waypoint>,
        }

        let viewer_team = self.player_team(player_id);
        let mut chains: Vec<Chain> = Vec::new();
        for i in 0..self.units.len() {
            let flags = self.units.flags[i];
            if (flags & UNIT_FLAG_ALIVE) == 0
                || (flags & UNIT_FLAG_SELECTED) == 0
                || (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            if self.units.owner[i] != player_id {
                continue;
            }
            if self.units.order_queue[i].is_empty() {
                continue;
            }
            let ux = self.units.pos_x[i];
            let uz = self.units.pos_z[i];
            let mut prev_x = ux;
            let mut prev_z = uz;
            let mut waypoints: Vec<Waypoint> = Vec::with_capacity(self.units.order_queue[i].len());
            for &ord in &self.units.order_queue[i] {
                let resolved: Option<(&'static str, f32, f32)> = match ord {
                    UnitOrder::Move { x, z } => Some(("move", x, z)),
                    UnitOrder::FormationSlot { x, z, .. } => Some(("formation", x, z)),
                    UnitOrder::AttackEntity { target_id } => {
                        if let Some(ti) = self.units.index_of(target_id) {
                            if (self.units.flags[ti] & UNIT_FLAG_ALIVE) != 0
                                && self.is_unit_visible_to_team(ti, viewer_team)
                            {
                                Some(("attack", self.units.pos_x[ti], self.units.pos_z[ti]))
                            } else {
                                None
                            }
                        } else if let Some(bi) = self.buildings.index_of(target_id) {
                            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0 {
                                Some(("attack", self.buildings.pos_x[bi], self.buildings.pos_z[bi]))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                    UnitOrder::Fortify { enable } => {
                        Some((if enable { "fortify" } else { "unfortify" }, prev_x, prev_z))
                    }
                    UnitOrder::Garrison { building_id } => self
                        .buildings
                        .index_of(building_id)
                        .filter(|&bi| (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0)
                        .map(|bi| {
                            (
                                "garrison",
                                self.buildings.pos_x[bi],
                                self.buildings.pos_z[bi],
                            )
                        }),
                    UnitOrder::Build { x, z, .. } => Some(("build", x, z)),
                    UnitOrder::Board { transport_id } => match self.boarding_goal(transport_id) {
                        Goal::At(x, z) => Some(("load", x, z)),
                        _ => None,
                    },
                    UnitOrder::PickUp { x, z } => Some(("load", x, z)),
                    UnitOrder::Unload { x, z } => Some(("unload", x, z)),
                    UnitOrder::RepairOrAssist { building_id } => self
                        .buildings
                        .index_of(building_id)
                        .filter(|&bi| (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0)
                        .map(|bi| ("repair", self.buildings.pos_x[bi], self.buildings.pos_z[bi])),
                    UnitOrder::RepairUnit { unit_id } => self
                        .units
                        .index_of(unit_id)
                        .filter(|&ti| (self.units.flags[ti] & UNIT_FLAG_ALIVE) != 0)
                        .map(|ti| ("repair_unit", self.units.pos_x[ti], self.units.pos_z[ti])),
                    UnitOrder::CollectScrap { scrap_id } => self
                        .scrap
                        .index_of(scrap_id)
                        .filter(|&si| (self.scrap.flags[si] & SCRAP_FLAG_ACTIVE) != 0)
                        .map(|si| ("scrap", self.scrap.pos_x[si], self.scrap.pos_z[si])),
                    UnitOrder::AreaCollectScrap {
                        center_x, center_z, ..
                    } => Some(("scrap", center_x, center_z)),
                    UnitOrder::HelipadReload { helipad_id } => self
                        .buildings
                        .index_of(helipad_id)
                        .filter(|&bi| (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0)
                        .map(|bi| ("reload", self.buildings.pos_x[bi], self.buildings.pos_z[bi])),
                    UnitOrder::RepairAtBuilding { building_id } => self
                        .buildings
                        .index_of(building_id)
                        .filter(|&bi| (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0)
                        .map(|bi| {
                            (
                                "repair_at_building",
                                self.buildings.pos_x[bi],
                                self.buildings.pos_z[bi],
                            )
                        }),
                };
                if let Some((kind, wx, wz)) = resolved {
                    prev_x = wx;
                    prev_z = wz;
                    waypoints.push(Waypoint { kind, x: wx, z: wz });
                }
            }
            if !waypoints.is_empty() {
                chains.push(Chain {
                    unit_id: self.units.ids[i],
                    x: ux,
                    z: uz,
                    waypoints,
                });
            }
        }
        serde_json::to_string(&chains).unwrap_or_else(|_| "[]".to_string())
    }

    /// Atomically replaces `player_id`'s unit selection with the exact surviving live, non-garrisoned
    /// owned unit `entity_ids` (used for rock-solid control-group recall `1..9`).
    /// Leaves building selection intact so mixed unit+building control groups can recall cleanly.
    pub fn select_entity_ids(&mut self, player_id: u8, entity_ids: &[u32]) -> u32 {
        self.clear_unit_selection();

        let mut selected = 0u32;
        for &eid in entity_ids {
            if let Some(ui) = self.units.index_of(eid) {
                let flags = self.units.flags[ui];
                if (flags & UNIT_FLAG_ALIVE) != 0
                    && (flags & UNIT_FLAG_GARRISONED) == 0
                    && self.units.owner[ui] == player_id
                {
                    if (self.units.flags[ui] & UNIT_FLAG_SELECTED) == 0 {
                        selected += 1;
                    }
                    self.units.flags[ui] |= UNIT_FLAG_SELECTED;
                }
            }
        }
        selected
    }

    /// Atomically replaces `player_id`'s building selection with the exact surviving alive
    /// owned (or civilian) building `building_ids` (supports multi-building selection & control groups).
    pub fn select_building_ids(&mut self, player_id: u8, building_ids: &[u32]) -> u32 {
        self.clear_building_selection();

        let mut selected = 0u32;
        for &bid in building_ids {
            if let Some(bi) = self.buildings.index_of(bid) {
                if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                    continue;
                }
                if self.is_building_selectable(player_id, bi) {
                    if (self.buildings.flags[bi] & BLDG_FLAG_SELECTED) == 0 {
                        selected += 1;
                    }
                    self.buildings.flags[bi] |= BLDG_FLAG_SELECTED;
                    if self.selected_building_id == 0 {
                        self.selected_building_id = bid;
                    }
                }
            }
        }
        selected
    }

    pub(super) fn selected_unit_ids(&self, player_id: u8) -> Vec<u32> {
        let mut ids = Vec::new();
        for (i, &flag) in self.units.flags.iter().enumerate() {
            if (flag & UNIT_FLAG_SELECTED) != 0 && self.units.owner[i] == player_id {
                ids.push(self.units.ids[i]);
            }
        }
        ids
    }
}
