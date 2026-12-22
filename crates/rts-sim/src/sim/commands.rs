//! Applies the commands of players and bots to the world.

use crate::abi::{
    CommandType, SimCommand, CMD_FLAG_ADDITIVE, CMD_FLAG_FORMATION, CMD_FLAG_SHIFT_QUEUE,
    CMD_FLAG_SUBTRACTIVE,
};
use crate::demo::generate_phase0_demo;
use crate::sim::World;
use crate::types::{
    ActiveMapPing, BuildingKind, MapPingFxEvent, MapPingKind, MatchConfig, PlayerCommand, UnitKind,
    UnitOrder, BLDG_FLAG_ALIVE, BLDG_FLAG_PRODUCING, BLDG_FLAG_SELECTED,
    BLDG_FLAG_UNDER_CONSTRUCTION, BUILD_CANCEL_REFUND_RATIO, DEFAULT_DEMO_UNITS, HELI_MAX_ROCKETS,
    MAP_PING_DURATION_TICKS, MAP_PING_MAX_PER_TEAM, MAP_PING_RATE_LIMIT_TICKS, MAX_PLAYERS,
    UNIT_FLAG_ALIVE, UNIT_FLAG_AUTO_REPAIR, UNIT_FLAG_AUTO_SCRAP, UNIT_FLAG_DOCKED,
    UNIT_FLAG_FORTIFIED, UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_HOLD_FIRE,
    UNIT_FLAG_MOVING, UNIT_FLAG_SELECTED, UNIT_FLAG_STEALTH, UNIT_FLAG_WORKING,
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
                let inputs: Vec<crate::formation::FormationUnitInput> = unit_ids
                    .into_iter()
                    .filter_map(|uid| self.owned_unit_index(player_id, uid))
                    .map(|ui| crate::formation::FormationUnitInput {
                        unit_idx: ui,
                        kind: UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry),
                        pos_x: self.units.pos_x[ui],
                        pos_z: self.units.pos_z[ui],
                    })
                    .collect();
                if inputs.is_empty() {
                    return;
                }
                let assignments = crate::formation::compute_formation_assignments(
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
                    self.push_unit_order(
                        a.unit_idx,
                        UnitOrder::FormationSlot {
                            x: a.slot_x,
                            z: a.slot_z,
                            facing_rad: a.facing_rad,
                        },
                        shift_queue,
                    );
                }
            }
            PlayerCommand::AttackEntity {
                player_id,
                unit_ids,
                target_id,
                shift_queue,
            } => {
                // Indestructible structures (Oil Derricks) cannot be attacked.
                if let Some(bi) = self.buildings.index_of(target_id) {
                    if BuildingKind::from_u8(self.buildings.kind[bi])
                        .is_some_and(BuildingKind::is_indestructible)
                    {
                        return;
                    }
                }
                for uid in unit_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        self.push_unit_order(
                            ui,
                            UnitOrder::AttackEntity { target_id },
                            shift_queue,
                        );
                    }
                }
            }
            PlayerCommand::Stop {
                player_id,
                unit_ids,
            } => {
                for uid in unit_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        if (self.units.flags[ui] & UNIT_FLAG_DOCKED) != 0 {
                            self.eject_docked_unit_by_index(ui, false);
                        }
                        self.units.order_queue[ui].clear();
                        self.units.target_x[ui] = self.units.pos_x[ui];
                        self.units.target_z[ui] = self.units.pos_z[ui];
                        self.units.vel_x[ui] = 0.0;
                        self.units.vel_z[ui] = 0.0;
                        self.units.flags[ui] &= !(UNIT_FLAG_MOVING | UNIT_FLAG_WORKING);
                        self.units.has_manual_order[ui] = 1;
                        self.units.formation_arrived[ui] = 0;
                        if self.units.kind[ui] == UnitKind::Helicopter as u8 {
                            self.units.reload_progress[ui] = 0.0;
                            self.release_helipad_slot_for_heli(uid);
                        }
                    }
                }
            }
            PlayerCommand::Fortify {
                player_id,
                unit_ids,
                enable,
                shift_queue,
            } => {
                for uid in unit_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        if self.units.kind[ui] != UnitKind::Infantry as u8 {
                            continue;
                        }
                        let is_fort = (self.units.flags[ui] & UNIT_FLAG_FORTIFIED) != 0;
                        let is_trans = (self.units.flags[ui] & UNIT_FLAG_FORTIFYING) != 0;
                        let currently_fort = if is_trans {
                            self.units.fortify_target[ui] == 1
                        } else {
                            is_fort
                        };
                        let desired = enable.unwrap_or(!currently_fort);
                        // Explicit Fortify/Unfortify skips units already in the desired state
                        if enable.is_some() && desired == currently_fort {
                            continue;
                        }
                        self.push_unit_order(
                            ui,
                            UnitOrder::Fortify { enable: desired },
                            shift_queue,
                        );
                    }
                }
            }
            PlayerCommand::Garrison {
                player_id,
                unit_ids,
                building_id,
                shift_queue,
            } => {
                for uid in unit_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        if self.units.kind[ui] == UnitKind::Infantry as u8 {
                            self.push_unit_order(
                                ui,
                                UnitOrder::Garrison { building_id },
                                shift_queue,
                            );
                        }
                    }
                }
            }
            PlayerCommand::Ungarrison {
                player_id,
                building_id,
            } => {
                let Some(bi) = self.buildings.index_of(building_id) else {
                    return;
                };
                let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                    .unwrap_or(BuildingKind::CivilianSmall);
                if matches!(bkind, BuildingKind::Factory | BuildingKind::Helipad) {
                    self.eject_docked_unit(player_id, building_id);
                    return;
                }
                let bx = self.buildings.pos_x[bi];
                let bz = self.buildings.pos_z[bi];
                let occupants = self.buildings.garrison_units[bi].clone();
                let mut ejected_ids = Vec::new();
                for (slot, uid) in occupants.into_iter().enumerate() {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        let ang = (slot as f32) * 1.05;
                        let rx = (bx + ang.cos() * 3.0).clamp(2.5, self.terrain.width as f32 - 2.5);
                        let rz =
                            (bz + ang.sin() * 3.0).clamp(2.5, self.terrain.height as f32 - 2.5);
                        let (ex, ez) = self.find_clear_unit_spawn(
                            UnitKind::Infantry,
                            self.units.team[ui],
                            rx,
                            rz,
                        );
                        self.units.pos_x[ui] = ex;
                        self.units.pos_z[ui] = ez;
                        self.units.pos_y[ui] = self.terrain.sample_height(ex, ez);
                        self.units.target_x[ui] = ex;
                        self.units.target_z[ui] = ez;
                        self.units.garrison_building_id[ui] = 0;
                        self.units.flags[ui] &= !(UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH);
                        ejected_ids.push(uid);
                    }
                }
                if !ejected_ids.is_empty() {
                    self.buildings.garrison_units[bi].retain(|id| !ejected_ids.contains(id));
                    self.buildings.garrison_count[bi] =
                        self.buildings.garrison_units[bi].len() as u8;
                }
            }
            PlayerCommand::BuildOrder {
                player_id,
                engineer_id,
                kind,
                x,
                z,
                shift_queue,
            } => {
                if !kind.is_production() {
                    return;
                }
                if let Some(ui) = self.owned_unit_index(player_id, engineer_id) {
                    if self.units.kind[ui] == UnitKind::Engineer as u8 {
                        // Site is NOT reserved or paid until the Engineer physically arrives!
                        let cx = x.clamp(4.0, self.terrain.width as f32 - 4.0);
                        let cz = z.clamp(4.0, self.terrain.height as f32 - 4.0);
                        self.push_unit_order(
                            ui,
                            UnitOrder::Build { kind, x: cx, z: cz },
                            shift_queue,
                        );
                    }
                }
            }
            PlayerCommand::RepairOrAssist {
                player_id,
                engineer_ids,
                building_id,
                shift_queue,
            } => {
                // If target entity ID is a friendly Tank unit, dispatch Engineer field tank repair (capped at 50% HP)!
                if let Some(ti) = self.units.index_of(building_id) {
                    let my_team = self.player_team(player_id);
                    if (self.units.flags[ti] & UNIT_FLAG_ALIVE) != 0
                        && (self.units.flags[ti] & UNIT_FLAG_DOCKED) == 0
                        && self.units.kind[ti] == UnitKind::Tank as u8
                        && self.units.team[ti] == my_team
                    {
                        self.order_repair_unit(player_id, &engineer_ids, building_id, shift_queue);
                        return;
                    }
                }
                for uid in engineer_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        if self.units.kind[ui] == UnitKind::Engineer as u8 {
                            self.push_unit_order(
                                ui,
                                UnitOrder::RepairOrAssist { building_id },
                                shift_queue,
                            );
                        }
                    }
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
                for uid in engineer_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        if self.units.kind[ui] == UnitKind::Engineer as u8 {
                            let order = if scrap_id != 0 {
                                UnitOrder::CollectScrap { scrap_id }
                            } else {
                                UnitOrder::AreaCollectScrap {
                                    center_x: x,
                                    center_z: z,
                                    radius: radius.clamp(6.0, 64.0),
                                }
                            };
                            self.push_unit_order(ui, order, shift_queue);
                        }
                    }
                }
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
                for uid in engineer_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        if self.units.kind[ui] == UnitKind::Engineer as u8 {
                            self.units.auto_repair[ui] = if auto_repair { 1 } else { 0 };
                            self.units.auto_reclaim[ui] = if auto_reclaim { 1 } else { 0 };
                            if auto_repair {
                                self.units.flags[ui] |= UNIT_FLAG_AUTO_REPAIR;
                            } else {
                                self.units.flags[ui] &= !UNIT_FLAG_AUTO_REPAIR;
                            }
                            if auto_reclaim {
                                self.units.flags[ui] |= UNIT_FLAG_AUTO_SCRAP;
                            } else {
                                self.units.flags[ui] &= !UNIT_FLAG_AUTO_SCRAP;
                            }
                            self.units.reclaim_center_x[ui] = reclaim_center_x;
                            self.units.reclaim_center_z[ui] = reclaim_center_z;
                            self.units.reclaim_radius[ui] = reclaim_radius.clamp(8.0, 64.0);
                        }
                    }
                }
            }
            PlayerCommand::HelipadReload {
                player_id,
                heli_ids,
                helipad_id,
                shift_queue,
            } => {
                self.order_repair_at_building(player_id, &heli_ids, helipad_id, shift_queue);
            }
            PlayerCommand::QueueUnit {
                player_id,
                building_id,
                kind,
            } => {
                let Some(bi) = self.buildings.index_of(building_id) else {
                    return;
                };
                if self.buildings.owner[bi] != player_id
                    || (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                    || (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
                {
                    return;
                }
                let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                    .unwrap_or(BuildingKind::Barracks);
                if !bkind.can_produce(kind) || self.buildings.queue[bi].items.len() >= 8 {
                    return;
                }
                let cost = kind.credit_cost() as f32;
                let supply_used = self.player_supply_used(player_id);
                let Some(ps) = self.players.get_mut(player_id as usize) else {
                    return;
                };
                if ps.credits < cost || supply_used + kind.supply_cost() > ps.unit_cap as u32 {
                    return;
                }
                // Upfront payment + weighted supply reservation (DESIGN.md Section 3)
                ps.credits -= cost;
                ps.unit_count = (supply_used + kind.supply_cost()).min(u16::MAX as u32) as u16;
                self.buildings.queue[bi].items.push(kind);
                self.buildings.flags[bi] |= BLDG_FLAG_PRODUCING;
            }
            PlayerCommand::CancelQueue {
                player_id,
                building_id,
                slot,
            } => {
                let Some(bi) = self.buildings.index_of(building_id) else {
                    return;
                };
                if self.buildings.owner[bi] != player_id {
                    return;
                }
                // Cancel incomplete building if slot == usize::MAX, else cancel queued unit
                if (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
                    && self.buildings.queue[bi].items.is_empty()
                {
                    let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                        .unwrap_or(BuildingKind::Barracks);
                    let unbuilt = (1.0 - self.buildings.build_progress[bi]).clamp(0.0, 1.0);
                    let refund = (bkind.credit_cost() as f32) * unbuilt * BUILD_CANCEL_REFUND_RATIO;
                    if let Some(ps) = self.players.get_mut(player_id as usize) {
                        ps.credits += refund;
                    }
                    self.buildings.hp[bi] = 0.0;
                    self.buildings.flags[bi] &= !BLDG_FLAG_ALIVE;
                    self.sync_player_supply_counts();
                    return;
                }
                if slot < self.buildings.queue[bi].items.len() {
                    let removed = self.buildings.queue[bi].items.remove(slot);
                    if slot == 0 {
                        self.buildings.queue[bi].progress_sec = 0.0;
                    }
                    if self.buildings.queue[bi].items.is_empty() {
                        self.buildings.flags[bi] &= !BLDG_FLAG_PRODUCING;
                    }
                    // 100% refund & supply release on canceled queued unit (DESIGN.md Section 3)
                    if let Some(ps) = self.players.get_mut(player_id as usize) {
                        ps.credits += removed.credit_cost() as f32;
                        ps.unit_count = ps.unit_count.saturating_sub(removed.supply_cost() as u16);
                    }
                }
            }
            PlayerCommand::SetRally {
                player_id,
                building_id,
                x,
                z,
            } => {
                if let Some(bi) = self.buildings.index_of(building_id) {
                    if self.buildings.owner[bi] == player_id {
                        self.buildings.queue[bi].rally_x =
                            x.clamp(2.5, self.terrain.width as f32 - 2.5);
                        self.buildings.queue[bi].rally_z =
                            z.clamp(2.5, self.terrain.height as f32 - 2.5);
                    }
                }
            }
            PlayerCommand::HoldFire {
                player_id,
                unit_ids,
                enable,
            } => {
                let mut expanded: Vec<u32> = Vec::with_capacity(unit_ids.len());
                for id in unit_ids {
                    if let Some(bi) = self.buildings.index_of(id) {
                        expanded.extend_from_slice(&self.buildings.garrison_units[bi]);
                    } else {
                        expanded.push(id);
                    }
                }
                self.set_hold_fire(player_id, &expanded, enable);
            }
            PlayerCommand::RepairUnit {
                player_id,
                engineer_ids,
                unit_id,
                shift_queue,
            } => {
                self.order_repair_unit(player_id, &engineer_ids, unit_id, shift_queue);
            }
            PlayerCommand::RepairAtBuilding {
                player_id,
                unit_ids,
                building_id,
                shift_queue,
            } => {
                self.order_repair_at_building(player_id, &unit_ids, building_id, shift_queue);
            }
            PlayerCommand::EjectDocked {
                player_id,
                building_id,
            } => {
                self.eject_docked_unit(player_id, building_id);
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

    /// Toggles or explicitly sets Hold-Fire / Ambush mode (`UNIT_FLAG_HOLD_FIRE`) on owned Infantry.
    ///
    /// When `enable` is `None`, uses group-sync toggle: if any targeted Infantry has Hold-Fire OFF,
    /// enables Hold-Fire for all targeted Infantry; otherwise disables it for all.
    pub fn set_hold_fire(&mut self, player_id: u8, unit_ids: &[u32], enable: Option<bool>) {
        let mut inf_indices = Vec::new();
        for &uid in unit_ids {
            if let Some(ui) = self.owned_unit_index(player_id, uid) {
                if self.units.kind[ui] == UnitKind::Infantry as u8 {
                    inf_indices.push(ui);
                }
            }
        }
        if inf_indices.is_empty() {
            return;
        }
        let desired = enable.unwrap_or_else(|| {
            inf_indices
                .iter()
                .any(|&ui| (self.units.flags[ui] & UNIT_FLAG_HOLD_FIRE) == 0)
        });
        for ui in inf_indices {
            if desired {
                self.units.flags[ui] |= UNIT_FLAG_HOLD_FIRE;
            } else {
                self.units.flags[ui] &= !UNIT_FLAG_HOLD_FIRE;
            }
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
        let Some(ti) = self.units.index_of(target_unit_id) else {
            return;
        };
        let my_team = self.player_team(player_id);
        if (self.units.flags[ti] & UNIT_FLAG_ALIVE) == 0
            || (self.units.flags[ti] & UNIT_FLAG_DOCKED) != 0
            || self.units.kind[ti] != UnitKind::Tank as u8
            || self.units.team[ti] != my_team
        {
            return;
        }
        for &uid in engineer_ids {
            if let Some(ui) = self.owned_unit_index(player_id, uid) {
                if self.units.kind[ui] == UnitKind::Engineer as u8 {
                    self.push_unit_order(
                        ui,
                        UnitOrder::RepairUnit {
                            unit_id: target_unit_id,
                        },
                        shift_queue,
                    );
                }
            }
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
        let explicit_bkind = if building_id != 0 {
            self.buildings.index_of(building_id).and_then(|bi| {
                if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                    && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                    && self.buildings.team[bi] == team
                {
                    BuildingKind::from_u8(self.buildings.kind[bi])
                } else {
                    None
                }
            })
        } else {
            None
        };

        let mut assigned_pads: Vec<u32> = Vec::new();
        let mut assigned_factories: Vec<u32> = Vec::new();
        for &uid in unit_ids {
            let Some(ui) = self.owned_unit_index(player_id, uid) else {
                continue;
            };
            let uk = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry);
            match uk {
                UnitKind::Helicopter => {
                    if building_id != 0 && explicit_bkind != Some(BuildingKind::Helipad) {
                        continue;
                    }
                    let needs_service = self.units.rocket_count[ui] < HELI_MAX_ROCKETS
                        || self.unit_needs_hp_repair(ui);
                    // For auto-assign (`building_id == 0`, hotkey `R`), skip helicopters that
                    // already have BOTH full rockets AND full HP so they never clog pads.
                    if building_id == 0 && !needs_service {
                        continue;
                    }
                    let pad_id = if building_id != 0 {
                        building_id
                    } else {
                        self.find_nearest_service_building(
                            BuildingKind::Helipad,
                            team,
                            self.units.pos_x[ui],
                            self.units.pos_z[ui],
                            &assigned_pads,
                        )
                        .unwrap_or(0)
                    };
                    if pad_id != 0 {
                        assigned_pads.push(pad_id);
                        self.push_unit_order(
                            ui,
                            UnitOrder::HelipadReload { helipad_id: pad_id },
                            shift_queue,
                        );
                    }
                }
                UnitKind::Tank => {
                    if building_id != 0 && explicit_bkind != Some(BuildingKind::Factory) {
                        continue;
                    }
                    let needs_repair = self.unit_needs_hp_repair(ui);
                    if building_id == 0 && !needs_repair {
                        continue;
                    }
                    let fac_id = if building_id != 0 {
                        building_id
                    } else {
                        self.find_nearest_service_building(
                            BuildingKind::Factory,
                            team,
                            self.units.pos_x[ui],
                            self.units.pos_z[ui],
                            &assigned_factories,
                        )
                        .unwrap_or(0)
                    };
                    if fac_id != 0 {
                        assigned_factories.push(fac_id);
                        self.push_unit_order(
                            ui,
                            UnitOrder::RepairAtBuilding {
                                building_id: fac_id,
                            },
                            shift_queue,
                        );
                    }
                }
                _ => {}
            }
        }
    }

    // -----------------------------------------------------------------------
    // Flat ABI Command Ring Ingestion (WASM / UI Bridge v1 + v2)
    // -----------------------------------------------------------------------

    /// Applies one decoded inbound [`SimCommand`] from the WASM SPSC ring buffer.
    pub fn apply_command(&mut self, cmd: SimCommand) {
        let shift = (cmd.flags & CMD_FLAG_SHIFT_QUEUE) != 0;
        let player_id = cmd.player_id;

        match cmd.cmd_type {
            CommandType::Noop => {}
            CommandType::SetSimPaused => {
                self.paused = cmd.param0 != 0;
            }
            CommandType::SetCameraBounds => {
                self.camera_bounds = [cmd.arg0, cmd.arg1, cmd.arg2, cmd.arg3];
            }
            CommandType::ClearSelection => {
                for f in &mut self.units.flags {
                    *f &= !UNIT_FLAG_SELECTED;
                }
                for f in &mut self.buildings.flags {
                    *f &= !BLDG_FLAG_SELECTED;
                }
                self.selected_building_id = 0;
            }
            CommandType::SelectEntity => {
                let additive = (cmd.flags & CMD_FLAG_ADDITIVE) != 0;
                let subtractive = (cmd.flags & CMD_FLAG_SUBTRACTIVE) != 0;
                if !additive && !subtractive {
                    for f in &mut self.units.flags {
                        *f &= !UNIT_FLAG_SELECTED;
                    }
                    for f in &mut self.buildings.flags {
                        *f &= !BLDG_FLAG_SELECTED;
                    }
                    self.selected_building_id = 0;
                }
                if let Some(ui) = self.units.index_of(cmd.target_entity_id) {
                    let flags = self.units.flags[ui];
                    if (flags & UNIT_FLAG_ALIVE) != 0
                        && (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) == 0
                        && (self.demo_mode || self.units.owner[ui] == player_id)
                    {
                        if subtractive {
                            self.units.flags[ui] &= !UNIT_FLAG_SELECTED;
                        } else {
                            self.units.flags[ui] |= UNIT_FLAG_SELECTED;
                        }
                    }
                } else if let Some(bi) = self.buildings.index_of(cmd.target_entity_id) {
                    let is_selectable_neutral = BuildingKind::from_u8(self.buildings.kind[bi])
                        .is_some_and(|k| k.is_civilian() || k.is_oil_derrick());
                    if self.demo_mode
                        || self.buildings.owner[bi] == player_id
                        || is_selectable_neutral
                    {
                        if subtractive {
                            self.buildings.flags[bi] &= !BLDG_FLAG_SELECTED;
                            if self.selected_building_id == cmd.target_entity_id {
                                self.selected_building_id = 0;
                            }
                        } else {
                            self.buildings.flags[bi] |= BLDG_FLAG_SELECTED;
                            self.selected_building_id = cmd.target_entity_id;
                        }
                    }
                }
            }
            CommandType::SelectBuilding => {
                let shift_toggle = (cmd.flags & (CMD_FLAG_SHIFT_QUEUE | CMD_FLAG_ADDITIVE)) != 0;
                if !shift_toggle {
                    for f in &mut self.buildings.flags {
                        *f &= !BLDG_FLAG_SELECTED;
                    }
                    self.selected_building_id = 0;
                }
                if let Some(bi) = self.buildings.index_of(cmd.target_entity_id) {
                    let alive = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0;
                    let is_selectable_neutral = BuildingKind::from_u8(self.buildings.kind[bi])
                        .is_some_and(|k| k.is_civilian() || k.is_oil_derrick());
                    if alive
                        && (self.demo_mode
                            || self.buildings.owner[bi] == player_id
                            || is_selectable_neutral)
                    {
                        if shift_toggle && (self.buildings.flags[bi] & BLDG_FLAG_SELECTED) != 0 {
                            self.buildings.flags[bi] &= !BLDG_FLAG_SELECTED;
                            if self.selected_building_id == cmd.target_entity_id {
                                self.selected_building_id = (0..self.buildings.len())
                                    .find(|&k| (self.buildings.flags[k] & BLDG_FLAG_SELECTED) != 0)
                                    .map_or(0, |k| self.buildings.ids[k]);
                            }
                        } else {
                            self.buildings.flags[bi] |= BLDG_FLAG_SELECTED;
                            self.selected_building_id = cmd.target_entity_id;
                        }
                    }
                }
            }
            CommandType::SelectBox => {
                let min_x = cmd.arg0.min(cmd.arg2);
                let max_x = cmd.arg0.max(cmd.arg2);
                let min_z = cmd.arg1.min(cmd.arg3);
                let max_z = cmd.arg1.max(cmd.arg3);
                let additive = (cmd.flags & CMD_FLAG_ADDITIVE) != 0;
                let subtractive = (cmd.flags & CMD_FLAG_SUBTRACTIVE) != 0;

                for i in 0..self.units.len() {
                    if (self.units.flags[i] & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0 {
                        continue;
                    }
                    let own_ok = self.demo_mode || self.units.owner[i] == player_id;
                    let inside = own_ok
                        && self.units.pos_x[i] >= min_x
                        && self.units.pos_x[i] <= max_x
                        && self.units.pos_z[i] >= min_z
                        && self.units.pos_z[i] <= max_z;
                    if subtractive {
                        if inside {
                            self.units.flags[i] &= !UNIT_FLAG_SELECTED;
                        }
                    } else if additive {
                        if inside {
                            self.units.flags[i] |= UNIT_FLAG_SELECTED;
                        }
                    } else if inside {
                        self.units.flags[i] |= UNIT_FLAG_SELECTED;
                    } else {
                        self.units.flags[i] &= !UNIT_FLAG_SELECTED;
                    }
                }
            }
            CommandType::Move => {
                if self.demo_mode {
                    self.issue_demo_move_to_selected(
                        cmd.arg0,
                        cmd.arg1,
                        cmd.arg2,
                        cmd.arg3,
                        (cmd.flags & CMD_FLAG_FORMATION) != 0,
                    );
                } else {
                    let unit_ids = self.selected_unit_ids(player_id);
                    if (cmd.flags & CMD_FLAG_FORMATION) != 0 {
                        self.apply_player_command(PlayerCommand::FormationMove {
                            player_id,
                            unit_ids,
                            center_x: cmd.arg0,
                            center_z: cmd.arg1,
                            facing_rad: cmd.arg2,
                            spacing: cmd.arg3,
                            shift_queue: shift,
                        });
                    } else {
                        self.apply_player_command(PlayerCommand::Move {
                            player_id,
                            unit_ids,
                            x: cmd.arg0,
                            z: cmd.arg1,
                            shift_queue: shift,
                        });
                    }
                }
            }
            CommandType::AttackEntity => {
                let unit_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::AttackEntity {
                    player_id,
                    unit_ids,
                    target_id: cmd.target_entity_id,
                    shift_queue: shift,
                });
            }
            CommandType::Stop => {
                let unit_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::Stop {
                    player_id,
                    unit_ids,
                });
            }
            CommandType::ToggleFortify => {
                let explicit_enable = match cmd.param0 {
                    1 => Some(true),
                    2 => Some(false),
                    _ => None,
                };
                if self.demo_mode {
                    for i in 0..self.units.len() {
                        if (self.units.flags[i] & UNIT_FLAG_SELECTED) != 0
                            && self.units.kind[i] == UnitKind::Infantry as u8
                        {
                            let currently = (self.units.flags[i] & UNIT_FLAG_FORTIFIED) != 0;
                            let desired = explicit_enable.unwrap_or(!currently);
                            if desired {
                                self.units.flags[i] |= UNIT_FLAG_FORTIFIED;
                                self.units.flags[i] &= !UNIT_FLAG_MOVING;
                                self.units.vel_x[i] = 0.0;
                                self.units.vel_z[i] = 0.0;
                            } else {
                                self.units.flags[i] &= !UNIT_FLAG_FORTIFIED;
                            }
                        }
                    }
                } else {
                    let unit_ids = self.selected_unit_ids(player_id);
                    self.apply_player_command(PlayerCommand::Fortify {
                        player_id,
                        unit_ids,
                        enable: explicit_enable,
                        shift_queue: shift,
                    });
                }
            }
            CommandType::Garrison => {
                let unit_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::Garrison {
                    player_id,
                    unit_ids,
                    building_id: cmd.target_entity_id,
                    shift_queue: shift,
                });
            }
            CommandType::Ungarrison => {
                self.apply_player_command(PlayerCommand::Ungarrison {
                    player_id,
                    building_id: cmd.target_entity_id,
                });
            }
            CommandType::BuildStructure => {
                if let Some(kind) = BuildingKind::from_u8(cmd.param0 as u8) {
                    let eng_id = if cmd.target_entity_id != 0 {
                        cmd.target_entity_id
                    } else {
                        self.selected_unit_ids(player_id)
                            .into_iter()
                            .find(|&id| {
                                self.units
                                    .index_of(id)
                                    .is_some_and(|i| self.units.kind[i] == UnitKind::Engineer as u8)
                            })
                            .unwrap_or(0)
                    };
                    if eng_id != 0 {
                        self.apply_player_command(PlayerCommand::BuildOrder {
                            player_id,
                            engineer_id: eng_id,
                            kind,
                            x: cmd.arg0,
                            z: cmd.arg1,
                            shift_queue: shift,
                        });
                    }
                }
            }
            CommandType::RepairOrAssist => {
                let engineer_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::RepairOrAssist {
                    player_id,
                    engineer_ids,
                    building_id: cmd.target_entity_id,
                    shift_queue: shift,
                });
            }
            CommandType::CollectScrap => {
                let engineer_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::CollectScrap {
                    player_id,
                    engineer_ids,
                    scrap_id: cmd.target_entity_id,
                    x: cmd.arg0,
                    z: cmd.arg1,
                    radius: if cmd.arg2 > 1.0 { cmd.arg2 } else { 24.0 },
                    shift_queue: shift,
                });
            }
            CommandType::SetEngineerAuto => {
                let engineer_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::EngineerAutoMode {
                    player_id,
                    engineer_ids,
                    auto_repair: (cmd.param0 & 1) != 0,
                    auto_reclaim: (cmd.param0 & 2) != 0,
                    reclaim_center_x: cmd.arg0,
                    reclaim_center_z: cmd.arg1,
                    reclaim_radius: if cmd.arg2 > 1.0 { cmd.arg2 } else { 24.0 },
                });
            }
            CommandType::QueueUnit => {
                if let Some(kind) = UnitKind::from_u8(cmd.param0 as u8) {
                    let bid = if cmd.target_entity_id != 0 {
                        cmd.target_entity_id
                    } else {
                        self.selected_building_id
                    };
                    self.apply_player_command(PlayerCommand::QueueUnit {
                        player_id,
                        building_id: bid,
                        kind,
                    });
                }
            }
            CommandType::CancelQueue => {
                let bid = if cmd.target_entity_id != 0 {
                    cmd.target_entity_id
                } else {
                    self.selected_building_id
                };
                self.apply_player_command(PlayerCommand::CancelQueue {
                    player_id,
                    building_id: bid,
                    slot: cmd.param0 as usize,
                });
            }
            CommandType::SetRally => {
                let bid = if cmd.target_entity_id != 0 {
                    cmd.target_entity_id
                } else {
                    self.selected_building_id
                };
                self.apply_player_command(PlayerCommand::SetRally {
                    player_id,
                    building_id: bid,
                    x: cmd.arg0,
                    z: cmd.arg1,
                });
            }
            CommandType::ReturnToHelipad => {
                let heli_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::HelipadReload {
                    player_id,
                    heli_ids,
                    helipad_id: cmd.target_entity_id,
                    shift_queue: shift,
                });
            }
            CommandType::ResetDemo => {
                let seed = if cmd.param0 == 0 {
                    42
                } else {
                    cmd.param0 as u64
                };
                let count = if cmd.target_entity_id == 0 {
                    DEFAULT_DEMO_UNITS
                } else {
                    cmd.target_entity_id as usize
                };
                *self = generate_phase0_demo(seed, count);
            }
            CommandType::StartSkirmish => {
                let seed = if cmd.param0 == 0 {
                    42
                } else {
                    cmd.param0 as u64
                };
                let packed = cmd.target_entity_id;
                let players = ((packed & 0xFF) as u8).max(2);
                let teams = (((packed >> 8) & 0xFF) as u8).max(2);
                let cfg = if cmd.arg0 >= 64.0 && cmd.arg1 >= 64.0 {
                    MatchConfig::symmetric_sized(
                        seed,
                        players,
                        teams,
                        cmd.arg0.round() as u32,
                        cmd.arg1.round() as u32,
                    )
                } else {
                    MatchConfig::symmetric(seed, players, teams)
                };
                *self = World::new_match(cfg);
            }
            CommandType::HoldFire => {
                let explicit_enable = match cmd.param0 {
                    1 => Some(true),
                    2 => Some(false),
                    _ => None,
                };
                let mut unit_ids = self.selected_unit_ids(player_id);
                // If no field units are selected and a garrisoned Civilian Building is selected,
                // apply Hold-Fire cleanly to owned garrisoned Infantry inside it!
                if unit_ids.is_empty() && self.selected_building_id != 0 {
                    if let Some(bi) = self.buildings.index_of(self.selected_building_id) {
                        unit_ids = self.buildings.garrison_units[bi].clone();
                    }
                }
                self.set_hold_fire(player_id, &unit_ids, explicit_enable);
            }
            CommandType::RepairUnit => {
                let engineer_ids = self.selected_unit_ids(player_id);
                self.order_repair_unit(player_id, &engineer_ids, cmd.target_entity_id, shift);
            }
            CommandType::RepairAtBuilding => {
                let unit_ids = self.selected_unit_ids(player_id);
                self.order_repair_at_building(player_id, &unit_ids, cmd.target_entity_id, shift);
            }
            CommandType::EjectDocked => {
                let bid = if cmd.target_entity_id != 0 {
                    cmd.target_entity_id
                } else {
                    self.selected_building_id
                };
                self.eject_docked_unit(player_id, bid);
            }
            CommandType::ArtilleryCall => {
                self.call_artillery(player_id, cmd.arg0, cmd.arg1);
            }
            CommandType::SmokeCall => {
                self.call_smoke(player_id, cmd.arg0, cmd.arg1);
            }
            CommandType::MapPing => {
                if let Some(kind) = MapPingKind::from_u8(cmd.param0 as u8) {
                    self.push_map_ping(player_id, kind, cmd.arg0, cmd.arg1);
                }
            }
        }
    }
}
