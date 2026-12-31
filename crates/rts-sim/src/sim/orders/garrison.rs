//! Infantry and engineers entering and holding civilian buildings.

use super::Goal;
use crate::sim::World;
use crate::types::{
    BuildingKind, UnitKind, BLDG_FLAG_ALIVE, UNIT_COVER_FLAGS, UNIT_FLAG_FORTIFIED,
    UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_MOVING,
};

/// How much further out than the entrance a unit notices that it can't get in.
const PROBE_MARGIN: f32 = 2.0;

/// The state of a garrison, seen by a unit that wants to enter.
struct Occupancy {
    /// The building is standing and can be garrisoned.
    usable: bool,
    full: bool,
    friendly: bool,
    enemy: bool,
    live_visible: bool,
    /// Distance from the building's center at which units enter.
    enter_radius: f32,
}

impl World {
    fn garrison_occupancy(&self, bi: usize, my_team: u8) -> Occupancy {
        let bkind =
            BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        let garrison = &self.buildings.garrison_units[bi];
        let footprint = self.buildings.footprint_x[bi].max(self.buildings.footprint_z[bi]);
        let half_ext = (footprint as f32) * 0.5;
        let mut occupancy = Occupancy {
            usable: (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0 && bkind.is_civilian(),
            full: garrison.len() >= self.vars.building(bkind).garrison as usize,
            friendly: false,
            enemy: false,
            live_visible: self.fow.is_building_live_visible(
                my_team,
                self.buildings.pos_x[bi],
                self.buildings.pos_z[bi],
                half_ext,
            ),
            enter_radius: half_ext + 3.0,
        };
        for &uid in garrison {
            if let Some(oi) = self.units.index_of(uid) {
                if self.units.team[oi] == my_team {
                    occupancy.friendly = true;
                } else {
                    occupancy.enemy = true;
                }
            }
        }
        occupancy
    }

    /// Units see enemy occupancy whenever the building is live-visible; full friendly/unseen
    /// buildings cancel up close.
    pub(super) fn garrison_goal(&mut self, i: usize, building_id: u32) -> Goal {
        if let Some(bi) = self.buildings.index_of(building_id) {
            let occupancy = self.garrison_occupancy(bi, self.units.team[i]);
            let probe_r = occupancy.enter_radius + PROBE_MARGIN;
            let known_blocked = !occupancy.usable
                || (occupancy.friendly && occupancy.full)
                || (occupancy.enemy && occupancy.live_visible)
                || (self.dist_sq_to_building(i, bi) <= probe_r * probe_r
                    && (occupancy.full || occupancy.enemy));
            if !known_blocked {
                return self.building_center(bi);
            }
        }
        self.units.flags[i] &= !UNIT_FLAG_MOVING;
        self.units.stuck_ticks[i] = 0;
        Goal::Cancel
    }

    pub(super) fn enter_garrison(&mut self, i: usize, building_id: u32) {
        if (self.units.flags[i] & UNIT_FLAG_GARRISONED) != 0 {
            self.units.order_queue[i].pop_front();
            return;
        }
        if let Some(bi) = self.buildings.index_of(building_id) {
            let occupancy = self.garrison_occupancy(bi, self.units.team[i]);
            if occupancy.usable && !(occupancy.friendly && occupancy.full) {
                let blocked = occupancy.full || occupancy.enemy;
                let d_sq = self.dist_sq_to_building(i, bi);
                let probe_r = occupancy.enter_radius + PROBE_MARGIN;
                if d_sq <= occupancy.enter_radius * occupancy.enter_radius {
                    if !blocked {
                        self.move_into_garrison(i, bi);
                    }
                } else if !(blocked && d_sq <= probe_r * probe_r) {
                    return; // Still on the way.
                }
            }
        }
        self.units.flags[i] &= !UNIT_FLAG_MOVING;
        self.units.stuck_ticks[i] = 0;
        self.units.order_queue[i].pop_front();
    }

    fn move_into_garrison(&mut self, i: usize, bi: usize) {
        self.buildings.garrison_units[bi].push(self.units.ids[i]);
        self.buildings.garrison_count[bi] = self.buildings.garrison_units[bi].len() as u8;
        self.units.garrison_building_id[i] = self.buildings.ids[bi];
        self.units.pos_x[i] = self.buildings.pos_x[bi];
        self.units.pos_z[i] = self.buildings.pos_z[bi];
        self.units.vel_x[i] = 0.0;
        self.units.vel_z[i] = 0.0;
        self.units.flags[i] |= UNIT_FLAG_GARRISONED;
        self.units.flags[i] &= !(UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING | UNIT_COVER_FLAGS);
        self.units.fortify_target[i] = 0;
        self.units.fortify_timer[i] = 0.0;
        self.reset_bazooka_to_rifle(i);
        self.counters.garrisons_entered += 1;
    }

    /// Puts a unit outside if the building it is supposed to be in doesn't know about it.
    pub(super) fn release_stale_garrison(&mut self, i: usize) {
        if (self.units.flags[i] & UNIT_FLAG_GARRISONED) == 0 {
            return;
        }
        let uid = self.units.ids[i];
        let building_id = self.units.garrison_building_id[i];
        let valid = building_id != 0
            && self.buildings.index_of(building_id).is_some_and(|bi| {
                (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                    && BuildingKind::from_u8(self.buildings.kind[bi])
                        .is_some_and(BuildingKind::is_civilian)
                    && self.buildings.garrison_units[bi].contains(&uid)
            });
        if !valid {
            self.leave_garrison(i, self.units.pos_x[i], self.units.pos_z[i]);
        }
    }

    /// Places garrisoned unit `i` on free ground near `(x, z)`. The caller updates the building.
    fn leave_garrison(&mut self, i: usize, x: f32, z: f32) {
        let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
        let (ex, ez) = self.find_clear_unit_spawn(kind, self.units.team[i], x, z);
        self.units.pos_x[i] = ex;
        self.units.pos_z[i] = ez;
        self.units.pos_y[i] = self.terrain.sample_height(ex, ez);
        self.units.target_x[i] = ex;
        self.units.target_z[i] = ez;
        self.units.garrison_building_id[i] = 0;
        self.units.flags[i] &= !(UNIT_FLAG_GARRISONED | UNIT_COVER_FLAGS);
        self.reset_bazooka_to_rifle(i);
    }

    /// Orders all of the player's units out of building `bi`.
    pub(in crate::sim) fn empty_garrison(&mut self, player_id: u8, bi: usize) {
        let bx = self.buildings.pos_x[bi];
        let bz = self.buildings.pos_z[bi];
        // Just outside the walls; the larger buildings are wider than 3 tiles.
        let footprint = self.buildings.footprint_x[bi].max(self.buildings.footprint_z[bi]);
        let exit_r = (footprint as f32 * 0.5 + 0.5).max(3.0);
        let mut ejected_ids = Vec::new();
        for (slot, uid) in self.buildings.garrison_units[bi]
            .clone()
            .into_iter()
            .enumerate()
        {
            if let Some(ui) = self.owned_unit_index(player_id, uid) {
                let ang = (slot as f32) * 1.05;
                let x = (bx + ang.cos() * exit_r).clamp(2.5, self.terrain.width as f32 - 2.5);
                let z = (bz + ang.sin() * exit_r).clamp(2.5, self.terrain.height as f32 - 2.5);
                self.leave_garrison(ui, x, z);
                ejected_ids.push(uid);
            }
        }
        if !ejected_ids.is_empty() {
            self.buildings.garrison_units[bi].retain(|id| !ejected_ids.contains(id));
            self.buildings.garrison_count[bi] = self.buildings.garrison_units[bi].len() as u8;
        }
    }
}
