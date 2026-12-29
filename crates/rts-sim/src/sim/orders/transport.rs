//! Helicopters that land to pick up infantry and engineers, carry them, and let them out.
//!
//! Loading takes two orders that belong together: the helicopter's `PickUp` says where it lands,
//! and each passenger's `Board` says into which helicopter. Once the helicopter gives up its
//! `PickUp`, for example because the player sends it elsewhere, nobody can board any more.
//!
//! Passengers have `UNIT_FLAG_DOCKED`, like tanks inside a factory: they are nowhere on the field,
//! see nothing, and enemies don't get to know about them.

use super::Goal;
use crate::sim::footprint::is_unit_footprint_fully_clear;
use crate::sim::World;
use crate::types::{
    TerrainCell, UnitKind, UnitOrder, UNIT_COVER_FLAGS, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED,
    UNIT_FLAG_FORTIFIED, UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_LOF_BLOCKED,
    UNIT_FLAG_MOVING, UNIT_FLAG_SHOOTING, UNIT_FLAG_WORKING,
};
use std::f32::consts::TAU;

/// How close to its landing spot a helicopter starts to go down.
const TOUCH_DOWN_RADIUS: f32 = 0.9;
/// From how far away passengers get in. Units can't stand closer than about 2.5.
const BOARDING_RADIUS: f32 = 3.8;
/// How far from the helicopter passengers get out.
const EXIT_RADIUS: f32 = 2.7;
/// Between the landing spots of two helicopters.
const SPOT_SPACING: f32 = 4.2;

impl World {
    /// Lets the infantry and engineers among `unit_ids` board the helicopters among them. With
    /// `target_id`, that unit is one of them too, and if it is a helicopter, it is the only one.
    pub(in crate::sim) fn order_load(
        &mut self,
        player_id: u8,
        unit_ids: &[u32],
        target_id: u32,
        shift_queue: bool,
    ) {
        let mut ids = unit_ids.to_vec();
        if target_id != 0 && !ids.contains(&target_id) {
            ids.push(target_id);
        }
        let units: Vec<usize> = ids
            .iter()
            .filter_map(|&id| self.owned_unit_index(player_id, id))
            .collect();
        let (helis, others): (Vec<usize>, Vec<usize>) = units
            .into_iter()
            .partition(|&i| self.units.kind[i] == UnitKind::Helicopter as u8);
        let mut waiting: Vec<usize> = others
            .into_iter()
            .filter(|&i| {
                UnitKind::from_u8(self.units.kind[i]).is_some_and(UnitKind::can_garrison)
                    && (self.units.flags[i] & UNIT_FLAG_GARRISONED) == 0
            })
            .collect();
        let target_is_heli = helis.iter().any(|&i| self.units.ids[i] == target_id);

        for heli in helis {
            if target_is_heli && self.units.ids[heli] != target_id {
                continue;
            }
            let free = self.free_seats(heli);
            let (hx, hz) = self.position_after_orders(heli, shift_queue);
            let distance_sq = |i: usize| {
                let (x, z) = self.position_after_orders(i, shift_queue);
                (x - hx).powi(2) + (z - hz).powi(2)
            };
            waiting.sort_by(|&a, &b| distance_sq(a).total_cmp(&distance_sq(b)));
            let passengers: Vec<usize> = waiting.drain(..free.min(waiting.len())).collect();
            if passengers.is_empty() {
                continue;
            }

            // It is much faster than they are, so it comes to them, unless it is already down.
            let near = if self.units.landing[heli] > 0.0 && !shift_queue {
                (hx, hz)
            } else {
                let n = passengers.len() as f32;
                let (sum_x, sum_z) = passengers.iter().fold((0.0, 0.0), |(sx, sz), &i| {
                    let (x, z) = self.position_after_orders(i, shift_queue);
                    (sx + x, sz + z)
                });
                (sum_x / n, sum_z / n)
            };
            let Some((x, z)) = self.find_landing_spot(heli, near.0, near.1) else {
                continue;
            };
            self.push_unit_order(heli, UnitOrder::PickUp { x, z }, shift_queue);
            let transport_id = self.units.ids[heli];
            for i in passengers {
                self.push_unit_order(i, UnitOrder::Board { transport_id }, shift_queue);
            }
        }
    }

    /// Sends the helicopters among `unit_ids` to let their passengers out near `at`, or, without
    /// it, near where each of them is.
    pub(in crate::sim) fn order_unload(
        &mut self,
        player_id: u8,
        unit_ids: &[u32],
        at: Option<(f32, f32)>,
        shift_queue: bool,
    ) {
        for heli in self.owned_units_of_kind(player_id, unit_ids, UnitKind::Helicopter) {
            let will_load = shift_queue
                && self.units.order_queue[heli]
                    .iter()
                    .any(|o| matches!(o, UnitOrder::PickUp { .. }));
            if self.units.passengers[heli].is_empty() && !will_load {
                continue;
            }
            let (x, z) = at.unwrap_or_else(|| self.position_after_orders(heli, shift_queue));
            if let Some((x, z)) = self.find_landing_spot(heli, x, z) {
                self.push_unit_order(heli, UnitOrder::Unload { x, z }, shift_queue);
            }
        }
    }

    fn free_seats(&self, heli: usize) -> usize {
        (self.vars.helicopter.passengers as usize).saturating_sub(self.units.passengers[heli].len())
    }

    /// Where the unit is, or with `shift_queue` will be when it has carried out its orders.
    fn position_after_orders(&self, i: usize, shift_queue: bool) -> (f32, f32) {
        let last_stop = self.units.order_queue[i]
            .iter()
            .rev()
            .find_map(|o| match *o {
                UnitOrder::Move { x, z }
                | UnitOrder::FormationSlot { x, z, .. }
                | UnitOrder::PickUp { x, z }
                | UnitOrder::Unload { x, z } => Some((x, z)),
                _ => None,
            });
        last_stop
            .filter(|_| shift_queue)
            .unwrap_or((self.units.pos_x[i], self.units.pos_z[i]))
    }

    /// Helicopters land where a tank could stand, but not on bridges, which they would block.
    fn can_land_at(&self, x: f32, z: f32) -> bool {
        let tank = UnitKind::Tank;
        matches!(
            self.terrain.cell_at_world(x, z),
            TerrainCell::Open
                | TerrainCell::Crops
                | TerrainCell::FlattenedCrops
                | TerrainCell::Road
        ) && is_unit_footprint_fully_clear(
            &self.terrain,
            &self.buildings,
            &self.spatial,
            tank,
            x,
            z,
            tank.footprint_clearance_margin(),
        )
    }

    /// The closest place to `(x, z)` where `heli` can land, away from other helicopters that are
    /// about to and from units that are dug in.
    fn find_landing_spot(&self, heli: usize, x: f32, z: f32) -> Option<(f32, f32)> {
        const RING_STEP: f32 = 1.5;
        const RINGS: u32 = 14;
        let mut taken: Vec<(f32, f32)> = Vec::new();
        for i in 0..self.units.len() {
            if i == heli || (self.units.flags[i] & UNIT_FLAG_ALIVE) == 0 {
                continue;
            }
            let spots = self.units.order_queue[i].iter().filter_map(landing_spot);
            taken.extend(spots);
            let in_the_way = UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING;
            if self.units.landing[i] > 0.0 || (self.units.flags[i] & in_the_way) != 0 {
                taken.push((self.units.pos_x[i], self.units.pos_z[i]));
            }
        }
        let max_x = self.terrain.width as f32 - 3.0;
        let max_z = self.terrain.height as f32 - 3.0;
        let (x, z) = (x.clamp(3.0, max_x), z.clamp(3.0, max_z));
        let is_free = |x: f32, z: f32| {
            taken
                .iter()
                .all(|&(tx, tz)| (tx - x).powi(2) + (tz - z).powi(2) >= SPOT_SPACING * SPOT_SPACING)
                && self.can_land_at(x, z)
        };
        if is_free(x, z) {
            return Some((x, z));
        }
        (1..=RINGS).find_map(|ring| {
            let r = ring as f32 * RING_STEP;
            let samples = ring * 6;
            (0..samples).find_map(|s| {
                let angle = s as f32 * TAU / samples as f32;
                let (x, z) = (x + r * angle.cos(), z + r * angle.sin());
                let inside = (3.0..=max_x).contains(&x) && (3.0..=max_z).contains(&z);
                (inside && is_free(x, z)).then_some((x, z))
            })
        })
    }

    /// Passengers go to where the helicopter will land.
    pub(in crate::sim) fn boarding_goal(&self, transport_id: u32) -> Goal {
        self.units
            .index_of(transport_id)
            .filter(|&t| (self.units.flags[t] & UNIT_FLAG_ALIVE) != 0)
            .and_then(|t| {
                self.units.order_queue[t].iter().find_map(|o| match *o {
                    UnitOrder::PickUp { x, z } => Some(Goal::At(x, z)),
                    _ => None,
                })
            })
            .unwrap_or(Goal::Cancel)
    }

    /// Lands and takes off helicopter `i`, and lets passengers in or out while it is down.
    pub(super) fn step_transport(&mut self, i: usize, dt: f32) {
        let order = self.units.order_queue[i].front().copied();
        let mut spot = order.as_ref().and_then(landing_spot);
        if let (Some(order), Some((x, z))) = (order, spot) {
            if !self.can_land_at(x, z) {
                // Somebody has built there since.
                spot = self.find_landing_spot(i, x, z);
                self.units.order_queue[i].pop_front();
                if let Some((x, z)) = spot {
                    self.units.order_queue[i].push_front(match order {
                        UnitOrder::Unload { .. } => UnitOrder::Unload { x, z },
                        _ => UnitOrder::PickUp { x, z },
                    });
                }
            }
        }

        let is_there = (self.units.flags[i] & UNIT_FLAG_DOCKED) == 0
            && spot.is_some_and(|(x, z)| {
                let d_sq = (x - self.units.pos_x[i]).powi(2) + (z - self.units.pos_z[i]).powi(2);
                d_sq <= TOUCH_DOWN_RADIUS * TOUCH_DOWN_RADIUS
            });
        let landing = self.units.landing[i];
        self.units.landing[i] = if is_there {
            (landing + dt / self.vars.helicopter.land_time).min(1.0)
        } else {
            (landing - dt / self.vars.helicopter.takeoff_time).max(0.0)
        };

        match self.units.order_queue[i].front() {
            Some(UnitOrder::PickUp { .. }) => self.take_in_passengers(i, dt),
            Some(UnitOrder::Unload { .. }) => self.let_out_passengers(i, dt),
            _ => {}
        }
        for slot in 0..self.units.passengers[i].len() {
            if let Some(p) = self.units.index_of(self.units.passengers[i][slot]) {
                self.units.pos_x[p] = self.units.pos_x[i];
                self.units.pos_y[p] = self.units.pos_y[i];
                self.units.pos_z[p] = self.units.pos_z[i];
            }
        }
    }

    /// Whether helicopter `i` is down and its door is free for the next passenger.
    fn is_door_free(&mut self, i: usize, dt: f32) -> bool {
        self.units.door_timer[i] = (self.units.door_timer[i] - dt).max(0.0);
        self.units.landing[i] >= 1.0 && self.units.door_timer[i] <= 0.0
    }

    /// The helicopter waits for all who are on their way to it, until it is full.
    fn take_in_passengers(&mut self, i: usize, dt: f32) {
        let door_is_free = self.is_door_free(i, dt);
        let transport_id = self.units.ids[i];
        let board = UnitOrder::Board { transport_id };
        let (hx, hz) = (self.units.pos_x[i], self.units.pos_z[i]);
        let mut anyone_coming = false;
        let mut at_the_door = None;
        for p in 0..self.units.len() {
            if (self.units.flags[p] & UNIT_FLAG_ALIVE) == 0
                || !self.units.order_queue[p].contains(&board)
            {
                continue;
            }
            anyone_coming = true;
            let d_sq = (self.units.pos_x[p] - hx).powi(2) + (self.units.pos_z[p] - hz).powi(2);
            if self.units.order_queue[p].front() == Some(&board)
                && d_sq <= BOARDING_RADIUS * BOARDING_RADIUS
            {
                at_the_door = Some(p);
                break;
            }
        }
        if !anyone_coming || self.free_seats(i) == 0 {
            self.units.order_queue[i].pop_front();
        } else if let (true, Some(p)) = (door_is_free, at_the_door) {
            self.enter_transport(p, i);
            self.units.door_timer[i] = self.vars.helicopter.board_time;
        }
    }

    fn enter_transport(&mut self, p: usize, heli: usize) {
        self.units.passengers[heli].push(self.units.ids[p]);
        self.units.transport_id[p] = self.units.ids[heli];
        self.units.order_queue[p].clear();
        self.units.vel_x[p] = 0.0;
        self.units.vel_z[p] = 0.0;
        self.units.stuck_ticks[p] = 0;
        self.units.fortify_target[p] = 0;
        self.units.fortify_timer[p] = 0.0;
        self.units.flags[p] |= UNIT_FLAG_DOCKED;
        self.units.flags[p] &= !(UNIT_FLAG_MOVING
            | UNIT_FLAG_SHOOTING
            | UNIT_FLAG_LOF_BLOCKED
            | UNIT_FLAG_FORTIFIED
            | UNIT_FLAG_FORTIFYING
            | UNIT_FLAG_WORKING
            | UNIT_COVER_FLAGS);
        self.reset_bazooka_to_rifle(p);
    }

    fn let_out_passengers(&mut self, i: usize, dt: f32) {
        if self.units.passengers[i].is_empty() {
            self.units.order_queue[i].pop_front();
            return;
        }
        if !self.is_door_free(i, dt) {
            return;
        }
        let id = self.units.passengers[i].remove(0);
        if let Some(p) = self.units.index_of(id) {
            let angle = self.units.passengers[i].len() as f32 * 1.05 + self.units.hull_heading[i];
            let x = self.units.pos_x[i] + EXIT_RADIUS * angle.cos();
            let z = self.units.pos_z[i] + EXIT_RADIUS * angle.sin();
            self.put_passenger_down(p, x, z);
        }
        self.units.door_timer[i] = self.vars.helicopter.board_time;
    }

    fn put_passenger_down(&mut self, p: usize, x: f32, z: f32) {
        let kind = UnitKind::from_u8(self.units.kind[p]).unwrap_or(UnitKind::Infantry);
        let (x, z) = self.find_clear_unit_spawn(kind, self.units.team[p], x, z);
        self.units.pos_x[p] = x;
        self.units.pos_z[p] = z;
        self.units.pos_y[p] = self.terrain.sample_height(x, z);
        self.units.target_x[p] = x;
        self.units.target_z[p] = z;
        self.units.stationary_sec[p] = 0.0;
        self.units.transport_id[p] = 0;
        self.units.flags[p] &= !UNIT_FLAG_DOCKED;
        self.reset_bazooka_to_rifle(p);
    }

    /// Puts passenger `p` on the ground if its helicopter doesn't know about it.
    pub(super) fn release_stale_passenger(&mut self, p: usize) {
        let is_aboard = self
            .units
            .index_of(self.units.transport_id[p])
            .is_some_and(|t| self.units.passengers[t].contains(&self.units.ids[p]));
        if !is_aboard {
            self.put_passenger_down(p, self.units.pos_x[p], self.units.pos_z[p]);
        }
    }
}

fn landing_spot(order: &UnitOrder) -> Option<(f32, f32)> {
    match *order {
        UnitOrder::PickUp { x, z } | UnitOrder::Unload { x, z } => Some((x, z)),
        _ => None,
    }
}
