//! Applies the commands of players and bots to the world.

mod production;
mod ring;

use crate::formation::{compute_formation_assignments, FormationUnitInput};
use crate::sim::World;
use crate::types::{
    ActiveMapPing, BuildingKind, MapPingFxEvent, MapPingKind, PlayerCommand, UnitKind, UnitOrder,
    BLDG_FLAG_ALIVE, BLDG_FLAG_UNDER_CONSTRUCTION, MAP_PING_DURATION_TICKS, MAP_PING_MAX_PER_TEAM,
    MAP_PING_RATE_LIMIT_TICKS, MAX_PLAYERS, UNIT_FLAG_ALIVE, UNIT_FLAG_AUTO_REPAIR,
    UNIT_FLAG_AUTO_SCRAP, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED, UNIT_FLAG_FORTIFYING,
    UNIT_FLAG_HOLD_FIRE, UNIT_FLAG_MOVING, UNIT_FLAG_WORKING,
};

impl World {
    /// Validates and applies a [`PlayerCommand`] from a human client or AI bot.
    pub fn apply_player_command(&mut self, cmd: PlayerCommand) {
        match cmd {
            PlayerCommand::Move {
                player_id,
                unit_ids,
                x,
                z,
                shift_queue,
            }
            | PlayerCommand::AttackMove {
                player_id,
                unit_ids,
                x,
                z,
                shift_queue,
            } => {
                self.assign_dispersed_group_order(player_id, unit_ids, x, z, shift_queue);
            }
            PlayerCommand::FormationMove {
                player_id,
                unit_ids,
                center_x,
                center_z,
                facing_rad,
                spacing,
                shift_queue,
            } => {
                let center = (center_x, center_z);
                self.order_formation(
                    player_id,
                    &unit_ids,
                    center,
                    facing_rad,
                    spacing,
                    shift_queue,
                );
            }
            PlayerCommand::AttackEntity {
                player_id,
                unit_ids,
                target_id,
                shift_queue,
            } => self.order_attack(player_id, &unit_ids, target_id, shift_queue),
            PlayerCommand::Stop {
                player_id,
                unit_ids,
            } => self.stop_units(player_id, &unit_ids),
            PlayerCommand::Fortify {
                player_id,
                unit_ids,
                enable,
                shift_queue,
            } => self.order_fortify(player_id, &unit_ids, enable, shift_queue),
            PlayerCommand::Garrison {
                player_id,
                unit_ids,
                building_id,
                shift_queue,
            } => {
                let order = UnitOrder::Garrison { building_id };
                for uid in unit_ids {
                    let Some(ui) = self.owned_unit_index(player_id, uid) else {
                        continue;
                    };
                    if UnitKind::from_u8(self.units.kind[ui]).is_some_and(UnitKind::can_garrison) {
                        self.push_unit_order(ui, order, shift_queue);
                    }
                }
            }
            PlayerCommand::Ungarrison {
                player_id,
                building_id,
            } => self.empty_building(player_id, building_id),
            PlayerCommand::BuildOrder {
                player_id,
                engineer_id,
                kind,
                x,
                z,
                shift_queue,
            } => {
                if kind.is_production() {
                    let order = UnitOrder::Build {
                        kind,
                        x: x.clamp(4.0, self.terrain.width as f32 - 4.0),
                        z: z.clamp(4.0, self.terrain.height as f32 - 4.0),
                    };
                    self.order_units_of_kind(
                        player_id,
                        &[engineer_id],
                        UnitKind::Engineer,
                        order,
                        shift_queue,
                    );
                }
            }
            PlayerCommand::RepairOrAssist {
                player_id,
                engineer_ids,
                building_id,
                shift_queue,
            } => {
                // Clients also send this for damaged tanks.
                if self.is_repairable_tank(player_id, building_id) {
                    self.order_repair_unit(player_id, &engineer_ids, building_id, shift_queue);
                } else {
                    let order = UnitOrder::RepairOrAssist { building_id };
                    self.order_units_of_kind(
                        player_id,
                        &engineer_ids,
                        UnitKind::Engineer,
                        order,
                        shift_queue,
                    );
                }
            }
            PlayerCommand::CollectScrap {
                player_id,
                engineer_ids,
                scrap_id,
                x,
                z,
                radius,
                shift_queue,
            } => {
                let order = if scrap_id != 0 {
                    UnitOrder::CollectScrap { scrap_id }
                } else {
                    UnitOrder::AreaCollectScrap {
                        center_x: x,
                        center_z: z,
                        radius: radius.clamp(6.0, 64.0),
                    }
                };
                self.order_units_of_kind(
                    player_id,
                    &engineer_ids,
                    UnitKind::Engineer,
                    order,
                    shift_queue,
                );
            }
            PlayerCommand::EngineerAutoMode {
                player_id,
                engineer_ids,
                auto_repair,
                auto_reclaim,
                reclaim_center_x,
                reclaim_center_z,
                reclaim_radius,
            } => {
                for ui in self.owned_units_of_kind(player_id, &engineer_ids, UnitKind::Engineer) {
                    self.units.auto_repair[ui] = u8::from(auto_repair);
                    self.units.auto_reclaim[ui] = u8::from(auto_reclaim);
                    set_flag(
                        &mut self.units.flags[ui],
                        UNIT_FLAG_AUTO_REPAIR,
                        auto_repair,
                    );
                    set_flag(
                        &mut self.units.flags[ui],
                        UNIT_FLAG_AUTO_SCRAP,
                        auto_reclaim,
                    );
                    self.units.reclaim_center_x[ui] = reclaim_center_x;
                    self.units.reclaim_center_z[ui] = reclaim_center_z;
                    self.units.reclaim_radius[ui] = reclaim_radius.clamp(8.0, 64.0);
                }
            }
            PlayerCommand::HelipadReload {
                player_id,
                heli_ids: unit_ids,
                helipad_id: building_id,
                shift_queue,
            }
            | PlayerCommand::RepairAtBuilding {
                player_id,
                unit_ids,
                building_id,
                shift_queue,
            } => self.order_repair_at_building(player_id, &unit_ids, building_id, shift_queue),
            PlayerCommand::QueueUnit {
                player_id,
                building_id,
                kind,
            } => self.queue_unit(player_id, building_id, kind),
            PlayerCommand::CancelQueue {
                player_id,
                building_id,
                slot,
            } => self.cancel_queue(player_id, building_id, slot),
            PlayerCommand::SetRally {
                player_id,
                building_id,
                x,
                z,
            } => self.set_rally(player_id, building_id, x, z),
            PlayerCommand::HoldFire {
                player_id,
                unit_ids,
                enable,
            } => {
                let unit_ids = self.replace_buildings_with_garrisons(&unit_ids);
                self.set_hold_fire(player_id, &unit_ids, enable);
            }
            PlayerCommand::RepairUnit {
                player_id,
                engineer_ids,
                unit_id,
                shift_queue,
            } => self.order_repair_unit(player_id, &engineer_ids, unit_id, shift_queue),
            PlayerCommand::EjectDocked {
                player_id,
                building_id,
            } => {
                self.eject_docked_unit(player_id, building_id);
            }
            PlayerCommand::LoadTransport {
                player_id,
                unit_ids,
                target_id,
                shift_queue,
            } => self.order_load(player_id, &unit_ids, target_id, shift_queue),
            PlayerCommand::UnloadTransport {
                player_id,
                unit_ids,
                here,
                x,
                z,
                shift_queue,
            } => {
                let at = (!here).then_some((x, z));
                self.order_unload(player_id, &unit_ids, at, shift_queue);
            }
            PlayerCommand::ArtilleryCall { player_id, x, z } => {
                self.call_artillery(player_id, x, z);
            }
            PlayerCommand::SmokeCall { player_id, x, z } => {
                self.call_smoke(player_id, x, z);
            }
            PlayerCommand::MapPing {
                player_id,
                kind,
                x,
                z,
            } => {
                self.push_map_ping(player_id, kind, x, z);
            }
        }
    }

    /// Indexes of the units in `unit_ids` that are alive, belong to the player and are of `kind`.
    pub(super) fn owned_units_of_kind(
        &self,
        player_id: u8,
        unit_ids: &[u32],
        kind: UnitKind,
    ) -> Vec<usize> {
        unit_ids
            .iter()
            .filter_map(|&uid| self.owned_unit_index(player_id, uid))
            .filter(|&ui| self.units.kind[ui] == kind as u8)
            .collect()
    }

    fn order_units_of_kind(
        &mut self,
        player_id: u8,
        unit_ids: &[u32],
        kind: UnitKind,
        order: UnitOrder,
        shift_queue: bool,
    ) {
        for ui in self.owned_units_of_kind(player_id, unit_ids, kind) {
            self.push_unit_order(ui, order, shift_queue);
        }
    }

    fn order_formation(
        &mut self,
        player_id: u8,
        unit_ids: &[u32],
        (center_x, center_z): (f32, f32),
        facing_rad: f32,
        spacing: f32,
        shift_queue: bool,
    ) {
        let inputs: Vec<FormationUnitInput> = unit_ids
            .iter()
            .filter_map(|&uid| self.owned_unit_index(player_id, uid))
            .map(|ui| FormationUnitInput {
                unit_idx: ui,
                kind: UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry),
                pos_x: self.units.pos_x[ui],
                pos_z: self.units.pos_z[ui],
            })
            .collect();
        if inputs.is_empty() {
            return;
        }
        let assignments = compute_formation_assignments(
            &inputs,
            center_x,
            center_z,
            facing_rad,
            spacing,
            &self.terrain,
            &self.buildings,
            &self.spatial,
        );
        for a in assignments {
            let order = UnitOrder::FormationSlot {
                x: a.slot_x,
                z: a.slot_z,
                facing_rad: a.facing_rad,
            };
            self.push_unit_order(a.unit_idx, order, shift_queue);
        }
    }

    fn order_attack(&mut self, player_id: u8, unit_ids: &[u32], target_id: u32, shift_queue: bool) {
        let is_indestructible = self.buildings.index_of(target_id).is_some_and(|bi| {
            BuildingKind::from_u8(self.buildings.kind[bi])
                .is_some_and(BuildingKind::is_indestructible)
        });
        if is_indestructible {
            return;
        }
        for &uid in unit_ids {
            if let Some(ui) = self.owned_unit_index(player_id, uid) {
                self.push_unit_order(ui, UnitOrder::AttackEntity { target_id }, shift_queue);
            }
        }
    }

    fn stop_units(&mut self, player_id: u8, unit_ids: &[u32]) {
        for &uid in unit_ids {
            let Some(ui) = self.owned_unit_index(player_id, uid) else {
                continue;
            };
            if (self.units.flags[ui] & UNIT_FLAG_DOCKED) != 0 {
                self.eject_docked_unit_by_index(ui, false);
            }
            self.units.order_queue[ui].clear();
            self.units.target_x[ui] = self.units.pos_x[ui];
            self.units.target_z[ui] = self.units.pos_z[ui];
            self.units.vel_x[ui] = 0.0;
            self.units.vel_z[ui] = 0.0;
            self.units.flags[ui] &= !(UNIT_FLAG_MOVING | UNIT_FLAG_WORKING);
            self.units.formation_arrived[ui] = 0;
            if self.units.kind[ui] == UnitKind::Helicopter as u8 {
                self.units.reload_progress[ui] = 0.0;
                self.release_helipad_slot_for_heli(uid);
            }
        }
    }

    /// Without `enable`, each unit switches to the other state.
    fn order_fortify(
        &mut self,
        player_id: u8,
        unit_ids: &[u32],
        enable: Option<bool>,
        shift_queue: bool,
    ) {
        for ui in self.owned_units_of_kind(player_id, unit_ids, UnitKind::Infantry) {
            let is_fortified = if (self.units.flags[ui] & UNIT_FLAG_FORTIFYING) != 0 {
                self.units.fortify_target[ui] == 1
            } else {
                (self.units.flags[ui] & UNIT_FLAG_FORTIFIED) != 0
            };
            let desired = enable.unwrap_or(!is_fortified);
            if desired != is_fortified {
                self.push_unit_order(ui, UnitOrder::Fortify { enable: desired }, shift_queue);
            }
        }
    }

    /// Sends the garrison, or the unit being serviced, out of a building.
    fn empty_building(&mut self, player_id: u8, building_id: u32) {
        let Some(bi) = self.buildings.index_of(building_id) else {
            return;
        };
        let bkind = BuildingKind::from_u8(self.buildings.kind[bi]);
        if matches!(bkind, Some(BuildingKind::Factory | BuildingKind::Helipad)) {
            self.eject_docked_unit(player_id, building_id);
        } else {
            self.empty_garrison(player_id, bi);
        }
    }

    fn replace_buildings_with_garrisons(&self, ids: &[u32]) -> Vec<u32> {
        let mut expanded = Vec::with_capacity(ids.len());
        for &id in ids {
            match self.buildings.index_of(id) {
                Some(bi) => expanded.extend_from_slice(&self.buildings.garrison_units[bi]),
                None => expanded.push(id),
            }
        }
        expanded
    }

    /// Whether `unit_id` is a tank of the player's team that engineers can reach.
    fn is_repairable_tank(&self, player_id: u8, unit_id: u32) -> bool {
        self.units.index_of(unit_id).is_some_and(|ti| {
            (self.units.flags[ti] & UNIT_FLAG_ALIVE) != 0
                && (self.units.flags[ti] & UNIT_FLAG_DOCKED) == 0
                && self.units.kind[ti] == UnitKind::Tank as u8
                && self.units.team[ti] == self.player_team(player_id)
        })
    }

    /// Toggles or explicitly sets Hold-Fire / Ambush mode (`UNIT_FLAG_HOLD_FIRE`) on owned Infantry.
    ///
    /// When `enable` is `None`, uses group-sync toggle: if any targeted Infantry has Hold-Fire OFF,
    /// enables Hold-Fire for all targeted Infantry; otherwise disables it for all.
    pub fn set_hold_fire(&mut self, player_id: u8, unit_ids: &[u32], enable: Option<bool>) {
        let inf_indices = self.owned_units_of_kind(player_id, unit_ids, UnitKind::Infantry);
        if inf_indices.is_empty() {
            return;
        }
        let desired = enable.unwrap_or_else(|| {
            inf_indices
                .iter()
                .any(|&ui| (self.units.flags[ui] & UNIT_FLAG_HOLD_FIRE) == 0)
        });
        for ui in inf_indices {
            set_flag(&mut self.units.flags[ui], UNIT_FLAG_HOLD_FIRE, desired);
        }
    }

    /// Orders owned Engineers to field-repair a friendly damaged Tank (up to `50%` of Tank `max_hp`).
    pub fn order_repair_unit(
        &mut self,
        player_id: u8,
        engineer_ids: &[u32],
        target_unit_id: u32,
        shift_queue: bool,
    ) {
        if self.is_repairable_tank(player_id, target_unit_id) {
            let order = UnitOrder::RepairUnit {
                unit_id: target_unit_id,
            };
            self.order_units_of_kind(
                player_id,
                engineer_ids,
                UnitKind::Engineer,
                order,
                shift_queue,
            );
        }
    }

    /// Orders owned Tanks to dock inside a friendly completed Factory for 100% HP repair, and/or
    /// owned Helicopters to dock inside a friendly completed Helipad for reload + 100% HP repair.
    /// When `building_id == 0`, auto-assigns each unit needing service to the nearest free matching building.
    pub fn order_repair_at_building(
        &mut self,
        player_id: u8,
        unit_ids: &[u32],
        building_id: u32,
        shift_queue: bool,
    ) {
        let team = self.player_team(player_id);
        let explicit_bkind = self.buildings.index_of(building_id).and_then(|bi| {
            let usable = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                && self.buildings.team[bi] == team;
            BuildingKind::from_u8(self.buildings.kind[bi]).filter(|_| usable)
        });

        let mut assigned: Vec<u32> = Vec::new();
        for &uid in unit_ids {
            let Some(ui) = self.owned_unit_index(player_id, uid) else {
                continue;
            };
            let (service_kind, needs_service) = match UnitKind::from_u8(self.units.kind[ui]) {
                Some(UnitKind::Helicopter) => (
                    BuildingKind::Helipad,
                    self.units.rocket_count[ui] < self.vars.helicopter.max_rockets
                        || self.unit_needs_hp_repair(ui),
                ),
                Some(UnitKind::Tank) => (BuildingKind::Factory, self.unit_needs_hp_repair(ui)),
                _ => continue,
            };
            let destination = if building_id != 0 {
                (explicit_bkind == Some(service_kind)).then_some(building_id)
            } else if needs_service {
                let docked_id = if (self.units.flags[ui] & UNIT_FLAG_DOCKED) != 0 {
                    self.units.docked_building_id[ui]
                } else {
                    0
                };
                self.find_nearest_service_building(
                    service_kind,
                    team,
                    self.units.pos_x[ui],
                    self.units.pos_z[ui],
                    docked_id,
                    &assigned,
                )
            } else {
                None
            };
            if let Some(id) = destination {
                assigned.push(id);
                let order = if service_kind == BuildingKind::Helipad {
                    UnitOrder::HelipadReload { helipad_id: id }
                } else {
                    UnitOrder::RepairAtBuilding { building_id: id }
                };
                self.push_unit_order(ui, order, shift_queue);
            }
        }
    }

    /// Pushes a team-only tactical map ping for `player_id` at `(x, z)` with per-player rate
    /// limiting (`MAP_PING_RATE_LIMIT_TICKS = 40` ticks / 2 s), clamping to map bounds, automatic
    /// expiration (`MAP_PING_DURATION_TICKS = 300` ticks / 15 s), and cap (`32` per team).
    /// Returns `true` if accepted.
    pub fn push_map_ping(&mut self, player_id: u8, kind: MapPingKind, x: f32, z: f32) -> bool {
        if !x.is_finite() || !z.is_finite() {
            return false;
        }
        let pid = player_id as usize;
        let Some(ps) = self.players.get(pid) else {
            return false;
        };
        let team_id = ps.team_id;
        if pid < MAX_PLAYERS {
            if let Some(last_tick) = self.last_map_ping_tick[pid] {
                if self.tick.saturating_sub(last_tick) < MAP_PING_RATE_LIMIT_TICKS {
                    return false;
                }
            }
        }

        let max_x = (self.terrain.width as f32 - 1.0).max(1.0);
        let max_z = (self.terrain.height as f32 - 1.0).max(1.0);
        let cx = x.clamp(1.0, max_x);
        let cz = z.clamp(1.0, max_z);

        let now = self.tick;
        self.map_pings
            .retain(|p| now.saturating_sub(p.tick) <= MAP_PING_DURATION_TICKS);
        let mut team_count = self
            .map_pings
            .iter()
            .filter(|p| p.team_id == team_id)
            .count();
        while team_count >= MAP_PING_MAX_PER_TEAM {
            if let Some(pos) = self.map_pings.iter().position(|p| p.team_id == team_id) {
                self.map_pings.remove(pos);
                team_count -= 1;
            } else {
                break;
            }
        }

        self.map_pings.push(ActiveMapPing {
            player_id,
            team_id,
            kind,
            x: cx,
            z: cz,
            tick: now,
        });
        let ground_y = self.terrain.sample_height(cx, cz);
        let fx_ev = MapPingFxEvent {
            pos: [cx, ground_y, cz],
            kind,
            team: team_id,
            player_id,
        };
        self.fx_map_pings.push(fx_ev);
        self.pending_map_ping_fx.push(fx_ev);
        if pid < MAX_PLAYERS {
            self.last_map_ping_tick[pid] = Some(now);
        }
        true
    }
}

fn set_flag(flags: &mut u32, flag: u32, on: bool) {
    if on {
        *flags |= flag;
    } else {
        *flags &= !flag;
    }
}
