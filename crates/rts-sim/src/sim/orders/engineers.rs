//! Engineers building, repairing, capturing and collecting scrap.

use super::derricks::DerrickCrew;
use super::Goal;
use crate::sim::footprint::is_clear_of_building_aabbs_scan;
use crate::sim::World;
use crate::types::{
    engineer_building_repair_mult, BuildingKind, CreditPopupEvent, PlayerState, UnitKind,
    UnitOrder, BLDG_FLAG_ALIVE, BLDG_FLAG_RUINED, BLDG_FLAG_UNDER_CONSTRUCTION,
    CREDIT_SOURCE_SCRAP, SCRAP_FLAG_ACTIVE, SCRAP_FLAG_SALVAGING, UNIT_FLAG_ALIVE,
    UNIT_FLAG_DOCKED, UNIT_FLAG_MOVING, UNIT_FLAG_WORKING,
};
use crate::vars::RepairVars;

const TANK_REPAIR_REACH: f32 = 3.9;
const SCRAP_REACH: f32 = 3.5;

/// The engineers at work this tick, gathered while units carry out their orders. Engineers on the
/// same job share its progress and cost, so the work is applied once all of them are known.
pub(super) struct Crews {
    /// By building index.
    pub(super) derricks: Vec<DerrickCrew>,
    /// The owner of each engineer, by building index.
    buildings: Vec<Vec<u8>>,
    /// How many work from inside, by building index.
    inside: Vec<u8>,
    /// Unit index of each tank being repaired, with the owner of each engineer.
    tanks: Vec<(usize, Vec<u8>)>,
}

impl Crews {
    pub(super) fn new(building_count: usize) -> Self {
        Self {
            derricks: vec![DerrickCrew::default(); building_count],
            buildings: vec![Vec::new(); building_count],
            inside: vec![0; building_count],
            tanks: Vec::new(),
        }
    }
}

impl World {
    /// Returns the maximum repairable HP cap for building `bldg_idx` when repaired by `team`,
    /// or `None` if `team` cannot repair this building (dead, enemy, Oil Derrick, ruined, or
    /// un-garrisoned / enemy-garrisoned Civilian Building).
    #[inline]
    pub fn building_repair_cap_for_team(&self, bldg_idx: usize, team: u8) -> Option<f32> {
        if bldg_idx >= self.buildings.len()
            || (self.buildings.flags[bldg_idx] & BLDG_FLAG_ALIVE) == 0
        {
            return None;
        }
        let bkind = BuildingKind::from_u8(self.buildings.kind[bldg_idx])?;
        if bkind.is_oil_derrick() {
            return None;
        }
        if bkind.is_bridge() {
            return Some(self.buildings.max_hp[bldg_idx]);
        }
        if bkind.is_civilian() {
            if (self.buildings.flags[bldg_idx] & BLDG_FLAG_RUINED) != 0 {
                return None;
            }
            let (occ_team, _) = self.building_garrison_occupant(bldg_idx)?;
            if occ_team == team {
                Some(self.buildings.max_hp[bldg_idx] * self.vars.repair.garrison_max)
            } else {
                None
            }
        } else if self.buildings.team[bldg_idx] == team {
            Some(self.buildings.max_hp[bldg_idx])
        } else {
            None
        }
    }

    fn is_tank_in_need_of_field_repair(&self, ti: usize, team: u8, tolerance: f32) -> bool {
        let tf = self.units.flags[ti];
        (tf & UNIT_FLAG_ALIVE) != 0
            && (tf & UNIT_FLAG_DOCKED) == 0
            && self.units.kind[ti] == UnitKind::Tank as u8
            && self.units.team[ti] == team
            && self.units.hp[ti] < self.units.max_hp[ti] * self.vars.repair.tank_max - tolerance
    }

    // Automatic orders

    /// Gives an idle engineer something to do, if the player has enabled that.
    pub(super) fn find_work_for_idle_engineer(&mut self, i: usize) {
        let mut order = None;
        if self.units.auto_repair[i] != 0 {
            order = self
                .nearest_building_to_repair(i)
                .or_else(|| self.nearest_tank_to_repair(i));
        }
        if order.is_none() && self.units.auto_reclaim[i] != 0 {
            order = self
                .nearest_visible_scrap(
                    i,
                    self.units.reclaim_center_x[i],
                    self.units.reclaim_center_z[i],
                    self.units.reclaim_radius[i],
                )
                .map(|si| UnitOrder::CollectScrap {
                    scrap_id: self.scrap.ids[si],
                });
        }
        self.units.order_queue[i].extend(order);
    }

    /// Prefers the team's own buildings over civilian ones it has garrisoned.
    fn nearest_building_to_repair(&self, i: usize) -> Option<UnitOrder> {
        let team = self.units.team[i];
        let (px, pz) = (self.units.pos_x[i], self.units.pos_z[i]);
        let mut best_own: Option<(f32, u32)> = None;
        let mut best_civilian: Option<(f32, u32)> = None;
        self.spatial
            .for_each_building(px, pz, self.vars.engineer.auto_repair_radius, |bi| {
                let Some(cap_hp) = self.building_repair_cap_for_team(bi, team) else {
                    return;
                };
                let bkind = BuildingKind::from_u8(self.buildings.kind[bi]);
                if bkind.is_some_and(BuildingKind::is_bridge) {
                    return;
                }
                let is_civilian = bkind.is_some_and(BuildingKind::is_civilian);
                let under_construction =
                    (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0;
                let needs_work = if is_civilian {
                    self.buildings.hp[bi] < cap_hp - 0.5
                } else {
                    under_construction || self.buildings.hp[bi] < cap_hp - 1.0
                };
                if !needs_work {
                    return;
                }
                let best = if is_civilian {
                    &mut best_civilian
                } else {
                    &mut best_own
                };
                let d_sq = self.dist_sq_to_building(i, bi);
                if best.is_none_or(|b| d_sq < b.0) {
                    *best = Some((d_sq, self.buildings.ids[bi]));
                }
            });
        best_own
            .or(best_civilian)
            .map(|(_, building_id)| UnitOrder::RepairOrAssist { building_id })
    }

    fn nearest_tank_to_repair(&self, i: usize) -> Option<UnitOrder> {
        let team = self.units.team[i];
        let (px, pz) = (self.units.pos_x[i], self.units.pos_z[i]);
        let mut best: Option<(f32, u32)> = None;
        self.spatial
            .for_each_ground_unit(px, pz, self.vars.engineer.auto_repair_radius, |ti| {
                if ti == i || !self.is_tank_in_need_of_field_repair(ti, team, 0.5) {
                    return;
                }
                let d_sq =
                    (self.units.pos_x[ti] - px).powi(2) + (self.units.pos_z[ti] - pz).powi(2);
                if best.is_none_or(|b| d_sq < b.0) {
                    best = Some((d_sq, self.units.ids[ti]));
                }
            });
        best.map(|(_, unit_id)| UnitOrder::RepairUnit { unit_id })
    }

    /// Index of the scrap closest to unit `i`, among that within `radius` of `(x, z)`.
    fn nearest_visible_scrap(&self, i: usize, x: f32, z: f32, radius: f32) -> Option<usize> {
        let team = self.units.team[i];
        let mut best: Option<(f32, usize)> = None;
        self.spatial.for_each_scrap(x, z, radius, |si| {
            if !self.fow.is_scrap_visible_to_team(&self.scrap, si, team) {
                return;
            }
            let d_sq = self.dist_sq_to_scrap(i, si);
            if best.is_none_or(|b| d_sq < b.0) {
                best = Some((d_sq, si));
            }
        });
        best.map(|b| b.1)
    }

    fn dist_sq_to_scrap(&self, i: usize, si: usize) -> f32 {
        (self.scrap.pos_x[si] - self.units.pos_x[i]).powi(2)
            + (self.scrap.pos_z[si] - self.units.pos_z[i]).powi(2)
    }

    // Destinations

    pub(super) fn repair_building_goal(&self, i: usize, building_id: u32) -> Goal {
        let Some(bi) = self.buildings.index_of(building_id) else {
            return Goal::Cancel;
        };
        let bkind =
            BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        let my_team = self.units.team[i];
        let valid = if bkind.is_oil_derrick() {
            (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0 && self.buildings.team[bi] != my_team
        } else if bkind.is_bridge() {
            (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                && ((self.buildings.flags[bi] & BLDG_FLAG_RUINED) != 0
                    || self.buildings.hp[bi] < self.buildings.max_hp[bi] - 0.5)
        } else {
            self.building_repair_cap_for_team(bi, my_team)
                .is_some_and(|cap_hp| !bkind.is_civilian() || self.buildings.hp[bi] < cap_hp - 0.05)
        };
        if valid {
            if bkind.is_bridge() {
                let (ex, ez) = (self.units.pos_x[i], self.units.pos_z[i]);
                if let Some(bridge) = self.terrain.bridges.get(self.buildings.look[bi] as usize) {
                    let (a, b) = bridge.abutments();
                    let da = (a[0] - ex).powi(2) + (a[1] - ez).powi(2);
                    let db = (b[0] - ex).powi(2) + (b[1] - ez).powi(2);
                    let [tx, tz] = if da <= db { a } else { b };
                    let (sx, sz) = self.terrain.find_nearest_footprint_passable(
                        UnitKind::Engineer,
                        tx,
                        tz,
                        UnitKind::Engineer.footprint_clearance_margin(),
                        10,
                    );
                    return Goal::At(sx, sz);
                }
            }
            self.building_center(bi)
        } else {
            Goal::Cancel
        }
    }

    pub(super) fn repair_tank_goal(&self, i: usize, unit_id: u32) -> Goal {
        match self.units.index_of(unit_id) {
            Some(ti) if self.is_tank_in_need_of_field_repair(ti, self.units.team[i], 0.05) => {
                Goal::At(self.units.pos_x[ti], self.units.pos_z[ti])
            }
            _ => Goal::Cancel,
        }
    }

    pub(super) fn scrap_goal(&self, scrap_id: u32) -> Goal {
        match self.scrap.index_of(scrap_id) {
            Some(si) => Goal::At(self.scrap.pos_x[si], self.scrap.pos_z[si]),
            None => Goal::Cancel,
        }
    }

    /// Sends the engineer to one piece of scrap at a time; the area order stays queued behind it.
    pub(super) fn scrap_area_goal(&mut self, i: usize, x: f32, z: f32, radius: f32) -> Goal {
        let Some(si) = self.nearest_visible_scrap(i, x, z, radius) else {
            return Goal::At(x, z);
        };
        self.units.order_queue[i].push_front(UnitOrder::CollectScrap {
            scrap_id: self.scrap.ids[si],
        });
        Goal::At(self.scrap.pos_x[si], self.scrap.pos_z[si])
    }

    // Work on site

    /// Starts construction once the engineer is there. The site is neither reserved nor paid for
    /// before that, so the order fails if it is blocked or too expensive by then.
    pub(super) fn start_building(&mut self, i: usize, bkind: BuildingKind, x: f32, z: f32) {
        let (fx, fz) = bkind.footprint();
        let reach = (fx.max(fz) as f32) * 0.5 + 3.2;
        let d_sq = (x - self.units.pos_x[i]).powi(2) + (z - self.units.pos_z[i]).powi(2);
        if d_sq > reach * reach {
            return;
        }
        self.units.order_queue[i].pop_front();

        let owner = self.units.owner[i];
        let team = self.units.team[i];
        let cost = self.vars.building(bkind).cost as f32;
        let can_afford = self
            .players
            .get(owner as usize)
            .is_some_and(|p| p.credits >= cost);
        if !can_afford || !self.can_place_building_at_for_team(bkind, x, z, team) {
            if (team as usize) < 2 {
                self.counters.build_placements_failed[team as usize] += 1;
            }
            return;
        }
        self.players[owner as usize].credits -= cost;
        let building_id = self.spawn_match_building(bkind, team, owner, x, z, 0.05);
        self.step_out_of_buildings(i);

        self.units.vel_x[i] = 0.0;
        self.units.vel_z[i] = 0.0;
        self.units.hull_heading[i] = (z - self.units.pos_z[i]).atan2(x - self.units.pos_x[i]);
        self.units.flags[i] = (self.units.flags[i] & !UNIT_FLAG_MOVING) | UNIT_FLAG_WORKING;
        self.units.order_queue[i].push_front(UnitOrder::RepairOrAssist { building_id });
    }

    /// Moves an engineer who stands in the way of the building it just placed.
    fn step_out_of_buildings(&mut self, i: usize) {
        let margin = UnitKind::Engineer.footprint_clearance_margin() + 0.25;
        let (ux, uz) = (self.units.pos_x[i], self.units.pos_z[i]);
        let is_clear = self
            .terrain
            .is_unit_footprint_passable(UnitKind::Engineer, ux, uz, margin)
            && is_clear_of_building_aabbs_scan(
                &self.buildings,
                ux,
                uz,
                UnitKind::Engineer.radius() + margin,
            );
        if !is_clear {
            let (ex, ez) = self.find_footprint_clear_pos(UnitKind::Engineer, ux, uz, margin, 6);
            self.units.pos_x[i] = ex;
            self.units.pos_z[i] = ez;
            self.units.pos_y[i] = self.terrain.sample_height(ex, ez);
        }
    }

    /// Builds, repairs or captures a building, depending on what it needs.
    pub(super) fn work_on_building(&mut self, i: usize, building_id: u32, crews: &mut Crews) {
        let my_team = self.units.team[i];
        let owner = self.units.owner[i];
        let Some(bi) = self
            .buildings
            .index_of(building_id)
            .filter(|&bi| self.building_needs_work(bi, my_team))
        else {
            self.units.order_queue[i].pop_front();
            return;
        };

        let bkind =
            BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        let in_reach = if bkind.is_bridge() {
            let (ex, ez) = (self.units.pos_x[i], self.units.pos_z[i]);
            if let Some(bridge) = self.terrain.bridges.get(self.buildings.look[bi] as usize) {
                let (a, b) = bridge.abutments();
                let reach = bridge.width * 0.5 + 4.5;
                let reach_sq = reach * reach;
                (a[0] - ex).powi(2) + (a[1] - ez).powi(2) <= reach_sq
                    || (b[0] - ex).powi(2) + (b[1] - ez).powi(2) <= reach_sq
                    || ((self.buildings.flags[bi] & BLDG_FLAG_RUINED) == 0
                        && bridge.distance_to_deck(ex, ez) <= 4.5)
            } else {
                false
            }
        } else {
            let footprint = self.buildings.footprint_x[bi].max(self.buildings.footprint_z[bi]);
            let reach = (footprint as f32) * 0.65 + 3.2;
            self.dist_sq_to_building(i, bi) <= reach * reach
        };
        if !in_reach {
            return;
        }
        self.units.flags[i] |= UNIT_FLAG_WORKING;
        if self.buildings.kind[bi] == BuildingKind::OilDerrick as u8 {
            if let Some(crew) = crews.derricks.get_mut(bi) {
                crew.add(my_team, owner);
            }
        } else {
            self.buildings.engineers_working[bi] =
                self.buildings.engineers_working[bi].saturating_add(1);
            // A building placed this tick has no crew yet.
            if let Some(crew) = crews.buildings.get_mut(bi) {
                crew.push(owner);
            }
        }
    }

    fn building_needs_work(&self, bi: usize, team: u8) -> bool {
        let bkind =
            BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        if bkind.is_oil_derrick() {
            return (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                && self.buildings.team[bi] != team;
        }
        let Some(cap_hp) = self.building_repair_cap_for_team(bi, team) else {
            return false;
        };
        let tolerance = if bkind.is_civilian() { 0.05 } else { 0.5 };
        if bkind.is_bridge() && (self.buildings.flags[bi] & BLDG_FLAG_RUINED) != 0 {
            return true;
        }
        (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
            || self.buildings.hp[bi] < cap_hp - tolerance
    }

    /// Lets a garrisoned engineer help to repair the building it is in, once that is no longer
    /// under fire.
    pub(super) fn repair_from_inside(&mut self, i: usize, crews: &mut Crews) {
        let building_id = self.units.garrison_building_id[i];
        let Some(bi) = self.buildings.index_of(building_id) else {
            return;
        };
        if self.buildings.time_since_damaged[bi] >= self.vars.repair.inside_delay
            && self.building_needs_work(bi, self.units.team[i])
        {
            self.units.flags[i] |= UNIT_FLAG_WORKING;
            crews.inside[bi] = crews.inside[bi].saturating_add(1);
        }
    }

    pub(super) fn work_on_tank(&mut self, i: usize, unit_id: u32, crews: &mut Crews) {
        let Some(ti) = self
            .units
            .index_of(unit_id)
            .filter(|&ti| self.is_tank_in_need_of_field_repair(ti, self.units.team[i], 0.05))
        else {
            self.units.order_queue[i].pop_front();
            return;
        };
        let d_sq = (self.units.pos_x[ti] - self.units.pos_x[i]).powi(2)
            + (self.units.pos_z[ti] - self.units.pos_z[i]).powi(2);
        if d_sq > TANK_REPAIR_REACH * TANK_REPAIR_REACH {
            return;
        }
        self.units.flags[i] |= UNIT_FLAG_WORKING;
        let owner = self.units.owner[i];
        match crews.tanks.iter_mut().find(|(idx, _)| *idx == ti) {
            Some((_, owners)) => owners.push(owner),
            None => crews.tanks.push((ti, vec![owner])),
        }
    }

    pub(super) fn salvage_scrap(&mut self, i: usize, scrap_id: u32, dt: f32) {
        let Some(si) = self
            .scrap
            .index_of(scrap_id)
            .filter(|&si| (self.scrap.flags[si] & SCRAP_FLAG_ACTIVE) != 0)
        else {
            self.units.salvage_progress[i] = 0.0;
            self.units.order_queue[i].pop_front();
            return;
        };
        if self.dist_sq_to_scrap(i, si) > SCRAP_REACH * SCRAP_REACH {
            return;
        }
        self.units.flags[i] |= UNIT_FLAG_WORKING;
        self.scrap.flags[si] |= SCRAP_FLAG_SALVAGING;
        self.units.salvage_progress[i] += dt;
        if self.units.salvage_progress[i] < self.vars.engineer.salvage_time {
            return;
        }

        let value = self.scrap.credit_value[si];
        let owner = self.units.owner[i];
        if let Some(ps) = self.players.get_mut(owner as usize) {
            ps.credits += value as f32;
            ps.total_scrap_collected += value as u32;
        }
        self.fx.credit_popups.push(CreditPopupEvent {
            pos: [
                self.scrap.pos_x[si],
                self.scrap.pos_y[si] + 1.0,
                self.scrap.pos_z[si],
            ],
            amount: value as f32,
            player_id: owner,
            team: self.units.team[i],
            source: CREDIT_SOURCE_SCRAP,
        });
        self.scrap.flags[si] &= !SCRAP_FLAG_ACTIVE;
        self.counters.scrap_collected += 1;
        self.units.salvage_progress[i] = 0.0;
        self.units.order_queue[i].pop_front();
    }

    // Progress shared by all engineers on a job

    pub(super) fn advance_construction_and_repair(&mut self, crews: &Crews, dt: f32) {
        for bi in 0..self.buildings.len() {
            let idle_sec = &mut self.buildings.time_since_damaged[bi];
            *idle_sec = (*idle_sec + dt).min(60.0);
            // A building placed this tick has no crew inside.
            let inside = crews.inside.get(bi).copied().unwrap_or(0);
            if inside > 0 {
                let cap_hp = self.buildings.max_hp[bi] * self.vars.repair.garrison_max;
                let hp_per_sec = self.vars.repair.inside_per_sec
                    * engineer_building_repair_mult(usize::from(inside));
                // Never lowers it: see `building_needs_work`.
                self.buildings.hp[bi] = (self.buildings.hp[bi] + hp_per_sec * dt).min(cap_hp);
            }
            let engineers = self.buildings.engineers_working[bi];
            if engineers == 0 || (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            if (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0 {
                self.advance_construction(bi, engineers, dt);
            } else {
                self.repair_building(bi, engineers, &crews.buildings[bi], dt);
            }
        }
    }

    fn advance_construction(&mut self, bi: usize, engineers: u8, dt: f32) {
        let bkind =
            BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        let prev = self.buildings.build_progress[bi];
        let delta = (dt * crew_speed_mult(engineers as usize))
            / self.vars.building(bkind).build_time.max(1.0);
        let next = (prev + delta).min(1.0);
        self.buildings.build_progress[bi] = next;
        let hp_gain = (next - prev) * self.buildings.max_hp[bi];
        self.buildings.hp[bi] = (self.buildings.hp[bi] + hp_gain).min(self.buildings.max_hp[bi]);
        if next >= 1.0 {
            self.buildings.flags[bi] &= !BLDG_FLAG_UNDER_CONSTRUCTION;
            self.counters.buildings_constructed += 1;
        }
    }

    fn repair_building(&mut self, bi: usize, engineers: u8, owners: &[u8], dt: f32) {
        let bkind =
            BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        let max_hp = self.buildings.max_hp[bi];
        let cap_hp = if bkind.is_civilian() {
            if (self.buildings.flags[bi] & BLDG_FLAG_RUINED) != 0
                || self.building_garrison_occupant(bi).is_none()
            {
                return;
            }
            max_hp * self.vars.repair.garrison_max
        } else {
            max_hp
        };
        if self.buildings.hp[bi] < cap_hp {
            let under_fire_mult =
                if self.buildings.time_since_damaged[bi] < self.vars.repair.under_fire_delay {
                    self.vars.repair.under_fire_mult
                } else {
                    1.0
                };
            let base_rate = if bkind.is_bridge() {
                self.vars.repair.bridge_per_sec
            } else {
                self.vars.repair.building_per_sec
            };
            let hp_per_sec =
                base_rate * engineer_building_repair_mult(engineers as usize) * under_fire_mult;
            let gain = crew_repair_hp(
                &self.vars.repair,
                &mut self.players,
                owners,
                self.vars.building(bkind).cost,
                max_hp,
                hp_per_sec * dt,
                (cap_hp - self.buildings.hp[bi]).max(0.0),
            );
            self.buildings.hp[bi] = (self.buildings.hp[bi] + gain).min(cap_hp);
            if bkind.is_bridge()
                && (self.buildings.flags[bi] & BLDG_FLAG_RUINED) != 0
                && self.buildings.hp[bi] >= max_hp - 0.5
            {
                self.buildings.flags[bi] &= !BLDG_FLAG_RUINED;
                self.buildings.hp[bi] = max_hp;
                self.terrain
                    .set_bridge_destroyed(self.buildings.look[bi] as usize, false);
            }
        }
    }

    pub(super) fn repair_tanks_in_field(&mut self, crews: &Crews, dt: f32) {
        for (ti, owners) in &crews.tanks {
            let ti = *ti;
            if (self.units.flags[ti] & UNIT_FLAG_ALIVE) == 0
                || (self.units.flags[ti] & UNIT_FLAG_DOCKED) != 0
            {
                continue;
            }
            let max_hp = self.units.max_hp[ti];
            let cap_hp = max_hp * self.vars.repair.tank_max;
            let missing = (cap_hp - self.units.hp[ti]).max(0.0);
            if missing <= 0.0 {
                continue;
            }
            let hp_per_sec = self.vars.repair.tank_per_sec * crew_speed_mult(owners.len());
            let gain = crew_repair_hp(
                &self.vars.repair,
                &mut self.players,
                owners,
                self.vars.unit(UnitKind::Tank).cost,
                max_hp,
                hp_per_sec * dt,
                missing,
            );
            self.units.hp[ti] = (self.units.hp[ti] + gain).min(cap_hp);
        }
    }
}

/// Each engineer after the first adds a bit less than its full speed.
fn crew_speed_mult(engineers: usize) -> f32 {
    1.0 + 0.7 * ((engineers - 1) as f32)
}

/// Splits `nominal_hp` of repair equally among the owners of the engineers, who each pay for their
/// part. Returns the HP gained.
fn crew_repair_hp(
    vars: &RepairVars,
    players: &mut [PlayerState],
    owners: &[u8],
    credit_cost: u16,
    max_hp: f32,
    nominal_hp: f32,
    missing_hp: f32,
) -> f32 {
    let nominal_each = nominal_hp / (owners.len().max(1) as f32);
    let mut remaining = missing_hp;
    let mut total = 0.0_f32;
    for &owner in owners {
        if remaining <= 0.0 {
            break;
        }
        let gain = paid_repair_hp(
            vars,
            players,
            owner,
            credit_cost,
            max_hp,
            nominal_each,
            remaining,
        );
        total += gain;
        remaining = (remaining - gain).max(0.0);
    }
    total
}

/// Charges `owner` for up to `nominal_hp` of repair and returns the HP gained. Repair is slower,
/// but free, for players who can't pay.
pub(super) fn paid_repair_hp(
    vars: &RepairVars,
    players: &mut [PlayerState],
    owner: u8,
    credit_cost: u16,
    max_hp: f32,
    nominal_hp: f32,
    missing_hp: f32,
) -> f32 {
    paid_repair_hp_with_rate(
        vars,
        players,
        owner,
        credit_cost,
        vars.cost,
        max_hp,
        nominal_hp,
        missing_hp,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paid_repair_hp_with_rate(
    vars: &RepairVars,
    players: &mut [PlayerState],
    owner: u8,
    credit_cost: u16,
    cost_share: f32,
    max_hp: f32,
    nominal_hp: f32,
    missing_hp: f32,
) -> f32 {
    if missing_hp <= 0.0 || nominal_hp <= 0.0 {
        return 0.0;
    }
    let full_gain = nominal_hp.min(missing_hp);
    if credit_cost == 0 {
        return full_gain;
    }
    let cost_per_hp = cost_share * (credit_cost as f32) / max_hp.max(1.0);
    let tick_cost = full_gain * cost_per_hp;
    if let Some(ps) = players.get_mut(owner as usize) {
        if ps.credits >= vars.broke_credits && ps.credits >= tick_cost {
            ps.credits -= tick_cost;
            return full_gain;
        }
    }
    (nominal_hp * vars.broke_mult).min(missing_hp)
}
