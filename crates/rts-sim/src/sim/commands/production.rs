//! Queueing units in production buildings, and cancelling them or the building itself.

use crate::sim::World;
use crate::types::{
    BuildingKind, UnitKind, BLDG_FLAG_ALIVE, BLDG_FLAG_PRODUCING, BLDG_FLAG_UNDER_CONSTRUCTION,
};

/// How many units fit in the queue of one building.
const MAX_QUEUE: usize = 20;

impl World {
    /// Also works while the building is under construction; training starts once it is finished.
    pub(super) fn queue_unit(&mut self, player_id: u8, building_id: u32, kind: UnitKind) {
        let Some(bi) = self.buildings.index_of(building_id) else {
            return;
        };
        if self.buildings.owner[bi] != player_id
            || (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
        {
            return;
        }
        let bkind =
            BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        if !bkind.can_produce(kind) || self.buildings.queue[bi].items.len() >= MAX_QUEUE {
            return;
        }
        let cost = self.vars.unit(kind).cost as f32;
        let supply_used = self.player_supply_used(player_id);
        let Some(ps) = self.players.get_mut(player_id as usize) else {
            return;
        };
        if ps.credits < cost || supply_used + self.vars.unit(kind).supply > ps.unit_cap as u32 {
            return;
        }
        // Upfront payment + weighted supply reservation (DESIGN.md Section 3)
        ps.credits -= cost;
        ps.unit_count = (supply_used + self.vars.unit(kind).supply).min(u16::MAX as u32) as u16;
        self.buildings.queue[bi].items.push(kind);
        if (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0 {
            self.buildings.flags[bi] |= BLDG_FLAG_PRODUCING;
        }
    }

    /// Cancels the unit in `slot`, or for a slot that no queue has (like `usize::MAX`), the
    /// building itself if it is still under construction. A slot that is merely empty does nothing:
    /// a player who cancels units faster than the server answers must not lose the building.
    pub(super) fn cancel_queue(&mut self, player_id: u8, building_id: u32, slot: usize) {
        let Some(bi) = self.buildings.index_of(building_id) else {
            return;
        };
        if self.buildings.owner[bi] != player_id {
            return;
        }
        if slot >= MAX_QUEUE {
            if (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0 {
                self.cancel_construction(player_id, bi);
            }
        } else if slot < self.buildings.queue[bi].items.len() {
            self.cancel_queued_unit(player_id, bi, slot);
        }
    }

    fn cancel_construction(&mut self, player_id: u8, bi: usize) {
        while !self.buildings.queue[bi].items.is_empty() {
            self.cancel_queued_unit(player_id, bi, 0);
        }
        let bkind =
            BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        let unbuilt = (1.0 - self.buildings.build_progress[bi]).clamp(0.0, 1.0);
        let refund =
            (self.vars.building(bkind).cost as f32) * unbuilt * self.vars.economy.cancel_refund;
        if let Some(ps) = self.players.get_mut(player_id as usize) {
            ps.credits += refund;
        }
        self.buildings.hp[bi] = 0.0;
        self.buildings.flags[bi] &= !BLDG_FLAG_ALIVE;
        self.sync_player_supply_counts();
    }

    /// Refunds the full price, unlike a cancelled building.
    fn cancel_queued_unit(&mut self, player_id: u8, bi: usize, slot: usize) {
        let removed = self.buildings.queue[bi].items.remove(slot);
        if slot == 0 {
            self.buildings.queue[bi].progress_sec = 0.0;
        }
        if self.buildings.queue[bi].items.is_empty() {
            self.buildings.flags[bi] &= !BLDG_FLAG_PRODUCING;
        }
        if let Some(ps) = self.players.get_mut(player_id as usize) {
            ps.credits += self.vars.unit(removed).cost as f32;
            ps.unit_count = ps
                .unit_count
                .saturating_sub(self.vars.unit(removed).supply as u16);
        }
    }

    pub(super) fn set_rally(&mut self, player_id: u8, building_id: u32, x: f32, z: f32) {
        if let Some(bi) = self.buildings.index_of(building_id) {
            if self.buildings.owner[bi] == player_id {
                self.buildings.queue[bi].rally_x = x.clamp(2.5, self.terrain.width as f32 - 2.5);
                self.buildings.queue[bi].rally_z = z.clamp(2.5, self.terrain.height as f32 - 2.5);
                self.buildings.queue[bi].has_custom_rally = true;
            }
        }
    }
}
