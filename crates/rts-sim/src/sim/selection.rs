//! The local player's selection, and what the client shows about it.

use crate::sim::orders::Goal;
use crate::sim::World;
use crate::spotting::extrapolate_report;
use crate::types::{
    is_pos_in_smoke, BuildingKind, UnitKind, UnitOrder, BLDG_FLAG_ALIVE, BLDG_FLAG_SELECTED,
    NEUTRAL_ID, SCRAP_FLAG_ACTIVE, SIM_TICK_DT, UNIT_FLAG_ALIVE, UNIT_FLAG_BAZOOKA_MODE,
    UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED, UNIT_FLAG_GARRISONED, UNIT_FLAG_MOVING,
    UNIT_FLAG_SELECTED,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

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

    /// Exports live spotting telemetry for the selected friendly units and buildings as JSON:
    /// `{ tick, shooters, spotters, radio_links, packets }`. Strictly scoped to `player_id`'s
    /// team (or all teams for `NEUTRAL_ID` spectators).
    pub fn selected_spotting_info_json(
        &self,
        player_id: u8,
        unit_ids: &[u32],
        building_ids: &[u32],
    ) -> String {
        #[derive(Serialize)]
        struct ShooterInfo {
            unit_id: u32,
            kind: u8,
            x: f32,
            z: f32,
            target_id: u32,
            aim_x: f32,
            aim_z: f32,
            error_radius: f32,
            initial_error_radius: f32,
            bracket_steps: u8,
            bracket_max_steps: u8,
            primary_spotter_id: u32,
            primary_spotter_x: f32,
            primary_spotter_z: f32,
            bracket_spotter_id: u32,
            spotter_count: u8,
            report_age_sec: f32,
            pending_call_in: bool,
            in_smoke: bool,
        }
        #[derive(Serialize)]
        struct SpotterInfo {
            entity_id: u32,
            is_building: bool,
            kind: u8,
            x: f32,
            z: f32,
            used_targets: u8,
            target_cap: u8,
            used_brackets: u8,
            bracket_cap: u8,
            primary_targets: u8,
            supported_shooters: u16,
            suppressed: f32,
            moving: bool,
            fortified_or_garrisoned: bool,
            error_mult: f32,
            latency_mult: f32,
        }
        #[derive(Serialize)]
        struct RadioLink {
            from_id: u32,
            to_id: u32,
            from_x: f32,
            from_y: f32,
            from_z: f32,
            to_x: f32,
            to_y: f32,
            to_z: f32,
            is_bracketed: bool,
        }
        #[derive(Serialize)]
        struct RadioPacket {
            from_id: u32,
            to_id: u32,
            from_x: f32,
            from_y: f32,
            from_z: f32,
            to_x: f32,
            to_y: f32,
            to_z: f32,
            kind: &'static str, // "report" | "bracket"
            start_tick: u32,
            end_tick: u32,
            is_bracketed: bool,
        }
        #[derive(Serialize)]
        struct Payload {
            tick: u32,
            shooters: Vec<ShooterInfo>,
            spotters: Vec<SpotterInfo>,
            radio_links: Vec<RadioLink>,
            packets: Vec<RadioPacket>,
        }
        struct SupportedLink {
            shooter_ui: usize,
            shooter_id: u32,
            target_id: Option<u32>,
            is_primary: bool,
            is_bracket: bool,
            is_bracketed: bool,
        }

        let viewer_team = if player_id == NEUTRAL_ID {
            NEUTRAL_ID
        } else {
            self.player_team(player_id)
        };
        let sp = &self.vars.spotting;
        // Brief 0.4s visual pulse for an impact-triggered bracket correction (sim applies immediately).
        let bracket_flight_ticks = 8_u32;
        let entity_pos = |id: u32| -> Option<(f32, f32, f32)> {
            if let Some(ui) = self.units.index_of(id) {
                let f = self.units.flags[ui];
                if (f & UNIT_FLAG_ALIVE) != 0 && (f & UNIT_FLAG_DOCKED) == 0 {
                    return Some((
                        self.units.pos_x[ui],
                        self.units.pos_y[ui],
                        self.units.pos_z[ui],
                    ));
                }
            }
            if let Some(bi) = self.buildings.index_of(id) {
                if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0 {
                    return Some((
                        self.buildings.pos_x[bi],
                        self.buildings.pos_y[bi] + 1.5,
                        self.buildings.pos_z[bi],
                    ));
                }
            }
            None
        };

        let pending_target_for = |ui: usize, team: u8| -> Option<u32> {
            let demands = self.spot_demands_scratch.get(ui)?;
            let mut best: Option<(bool, u32)> = None;
            for d in demands {
                let Some(track) = self.spotting.track(team, d.target_id) else {
                    continue;
                };
                if track.pending.is_some() && !track.spotters.is_empty() {
                    if d.is_ordered {
                        return Some(d.target_id);
                    }
                    if best.is_none() {
                        best = Some((d.is_ordered, d.target_id));
                    }
                }
            }
            best.map(|(_, tid)| tid)
        };

        let shooter_target_of = |ui: usize, team: u8| -> Option<(u32, bool)> {
            let tid = self.units.spot_target_id[ui];
            if tid != 0 && self.spotting.active_report(team, tid).is_some() {
                return Some((tid, false));
            }
            pending_target_for(ui, team).map(|t| (t, true))
        };

        let sel_units: BTreeSet<u32> = unit_ids.iter().copied().collect();
        let sel_bldgs: BTreeSet<u32> = building_ids.iter().copied().collect();

        let mut shooters: Vec<ShooterInfo> = Vec::new();
        let mut spotters: Vec<SpotterInfo> = Vec::new();
        let mut links: BTreeMap<(u32, u32), RadioLink> = BTreeMap::new();
        let mut packets: BTreeMap<(u32, u32, u8, u32), RadioPacket> = BTreeMap::new();

        let add_link = |links: &mut BTreeMap<(u32, u32), RadioLink>,
                        from_id: u32,
                        to_id: u32,
                        is_bracketed: bool| {
            if from_id == 0 || to_id == 0 || from_id == to_id {
                return;
            }
            if let Some(existing) = links.get_mut(&(from_id, to_id)) {
                existing.is_bracketed |= is_bracketed;
                return;
            }
            let (Some((fx, fy, fz)), Some((tx, ty, tz))) = (entity_pos(from_id), entity_pos(to_id))
            else {
                return;
            };
            links.insert(
                (from_id, to_id),
                RadioLink {
                    from_id,
                    to_id,
                    from_x: fx,
                    from_y: fy,
                    from_z: fz,
                    to_x: tx,
                    to_y: ty,
                    to_z: tz,
                    is_bracketed,
                },
            );
        };

        let add_packet = |packets: &mut BTreeMap<(u32, u32, u8, u32), RadioPacket>,
                          from_id: u32,
                          to_id: u32,
                          kind_tag: u8,
                          kind: &'static str,
                          start_tick: u32,
                          end_tick: u32,
                          is_bracketed: bool| {
            if from_id == 0 || to_id == 0 || from_id == to_id {
                return;
            }
            let key = (from_id, to_id, kind_tag, start_tick);
            if packets.contains_key(&key) {
                return;
            }
            let (Some((fx, fy, fz)), Some((tx, ty, tz))) = (entity_pos(from_id), entity_pos(to_id))
            else {
                return;
            };
            packets.insert(
                key,
                RadioPacket {
                    from_id,
                    to_id,
                    from_x: fx,
                    from_y: fy,
                    from_z: fz,
                    to_x: tx,
                    to_y: ty,
                    to_z: tz,
                    kind,
                    start_tick,
                    end_tick,
                    is_bracketed,
                },
            );
        };

        let emit_link_packets = |packets: &mut BTreeMap<(u32, u32, u8, u32), RadioPacket>,
                                 from_id: u32,
                                 shooter_ui: usize,
                                 shooter_id: u32,
                                 team: u8,
                                 target_id: Option<u32>,
                                 is_primary: bool,
                                 is_bracket: bool| {
            if is_primary {
                if let Some(tid) = target_id {
                    if let Some(track) = self.spotting.track(team, tid) {
                        if track.spotters.first() == Some(&from_id) {
                            if let Some(p) = track.pending {
                                if p.deliver_tick > self.tick {
                                    add_packet(
                                        packets,
                                        from_id,
                                        shooter_id,
                                        0,
                                        "report",
                                        p.obs_tick,
                                        p.deliver_tick.max(p.obs_tick + 1),
                                        self.units.bracket_spotter_id[shooter_ui] != 0,
                                    );
                                }
                            }
                        }
                    }
                }
            }
            if is_bracket && self.units.bracket_spotter_id[shooter_ui] == from_id {
                let bt = self.units.last_bracket_tick[shooter_ui];
                if bt != 0 && self.tick >= bt && self.tick - bt < bracket_flight_ticks {
                    add_packet(
                        packets,
                        from_id,
                        shooter_id,
                        1,
                        "bracket",
                        bt,
                        bt + bracket_flight_ticks,
                        true,
                    );
                }
            }
        };

        // Precompute per-spotter usage across teams present in selection.
        let mut used_targets_map: BTreeMap<(u8, u32), u8> = BTreeMap::new();
        let mut primary_targets_map: BTreeMap<(u8, u32), u8> = BTreeMap::new();
        for (team_idx, tracks) in self.spotting.teams.iter().enumerate() {
            let team = team_idx as u8;
            if viewer_team != NEUTRAL_ID && team != viewer_team {
                continue;
            }
            for track in tracks {
                if let Some(&pid) = track.spotters.first() {
                    *primary_targets_map.entry((team, pid)).or_default() += 1;
                }
                for &sid in &track.spotters {
                    *used_targets_map.entry((team, sid)).or_default() += 1;
                }
            }
        }
        let mut used_brackets_map: BTreeMap<(u8, u32), u8> = BTreeMap::new();
        let mut supported_by_map: BTreeMap<(u8, u32), Vec<SupportedLink>> = BTreeMap::new();
        for ui in 0..self.units.len() {
            let flags = self.units.flags[ui];
            if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & UNIT_FLAG_DOCKED) != 0 {
                continue;
            }
            let team = self.units.team[ui];
            if viewer_team != NEUTRAL_ID && team != viewer_team {
                continue;
            }
            let shooter_id = self.units.ids[ui];
            let bsid = self.units.bracket_spotter_id[ui];
            let target_info = shooter_target_of(ui, team);
            let primary_pid = target_info
                .and_then(|(tid, _)| self.spotting.track(team, tid))
                .and_then(|track| track.spotters.first().copied())
                .unwrap_or(0);
            if bsid != 0 {
                *used_brackets_map.entry((team, bsid)).or_default() += 1;
                let same_as_primary = bsid == primary_pid && primary_pid != 0;
                supported_by_map
                    .entry((team, bsid))
                    .or_default()
                    .push(SupportedLink {
                        shooter_ui: ui,
                        shooter_id,
                        target_id: if same_as_primary {
                            target_info.map(|(tid, _)| tid)
                        } else {
                            None
                        },
                        is_primary: same_as_primary,
                        is_bracket: true,
                        is_bracketed: true,
                    });
            }
            if primary_pid != 0 && primary_pid != bsid {
                supported_by_map
                    .entry((team, primary_pid))
                    .or_default()
                    .push(SupportedLink {
                        shooter_ui: ui,
                        shooter_id,
                        target_id: target_info.map(|(tid, _)| tid),
                        is_primary: true,
                        is_bracket: false,
                        is_bracketed: bsid != 0,
                    });
            }
        }

        // Selected units: both indirect shooters and spotter roles.
        for &uid in &sel_units {
            let Some(ui) = self.units.index_of(uid) else {
                continue;
            };
            let flags = self.units.flags[ui];
            if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & UNIT_FLAG_DOCKED) != 0 {
                continue;
            }
            let team = self.units.team[ui];
            if viewer_team != NEUTRAL_ID && team != viewer_team {
                continue;
            }
            let Some(kind) = UnitKind::from_u8(self.units.kind[ui]) else {
                continue;
            };
            let (ux, uy, uz) = (
                self.units.pos_x[ui],
                self.units.pos_y[ui],
                self.units.pos_z[ui],
            );
            let in_smoke =
                !self.units.is_airborne(ui) && is_pos_in_smoke(&self.smoke_clouds, ux, uz);

            // Indirect shooter telemetry (Tanks and Bazooka Infantry only).
            let can_indirect = kind == UnitKind::Tank
                || (kind == UnitKind::Infantry && (flags & UNIT_FLAG_BAZOOKA_MODE) != 0);
            if can_indirect {
                if let Some((tid, pending_call_in)) = shooter_target_of(ui, team) {
                    if let Some(track) = self.spotting.track(team, tid) {
                        let report_opt = if pending_call_in {
                            track.pending.as_ref()
                        } else {
                            track.active.as_ref()
                        };
                        if let Some(report) = report_opt {
                            let (aim_x, aim_z) = if pending_call_in {
                                (report.x, report.z)
                            } else {
                                let (rx, rz) = extrapolate_report(&self.vars, report, self.tick);
                                (
                                    rx + self.units.lay_bias_x[ui],
                                    rz + self.units.lay_bias_z[ui],
                                )
                            };
                            let dist = (report.x - ux).hypot(report.z - uz);
                            let range = match kind {
                                UnitKind::Tank => self.vars.weapons.tank_cannon.range,
                                _ => self.vars.weapons.bazooka.range,
                            } * self.vars.reach_mult(&self.units, ui, &self.buildings)
                                * self.vars.fog.range_mult(kind, uy);
                            let dist_share =
                                (dist / range.max(1.0)).clamp(sp.near_error_share, 1.0);
                            let smoke_mult = if in_smoke {
                                sp.shooter_in_smoke_error_mult
                            } else {
                                1.0
                            };
                            let base_lay_r = sp.base_lay_error * dist_share * smoke_mult;
                            let initial_error_radius = report.error_radius + base_lay_r;
                            let error_radius = if pending_call_in {
                                initial_error_radius
                            } else {
                                let lay_r =
                                    self.units.lay_bias_x[ui].hypot(self.units.lay_bias_z[ui]);
                                report.error_radius + lay_r
                            };
                            let primary_spotter_id = track.spotters.first().copied().unwrap_or(0);
                            let (primary_spotter_x, primary_spotter_z) =
                                entity_pos(primary_spotter_id).map_or((ux, uz), |(x, _, z)| (x, z));
                            let raw_bsid = self.units.bracket_spotter_id[ui];
                            let bsid = if pending_call_in { 0 } else { raw_bsid };
                            let report_age_sec = if pending_call_in {
                                0.0
                            } else {
                                self.tick.saturating_sub(report.obs_tick) as f32 * SIM_TICK_DT
                            };
                            shooters.push(ShooterInfo {
                                unit_id: uid,
                                kind: kind as u8,
                                x: ux,
                                z: uz,
                                target_id: tid,
                                aim_x,
                                aim_z,
                                error_radius,
                                initial_error_radius,
                                bracket_steps: if pending_call_in {
                                    0
                                } else {
                                    self.units.bracket_steps[ui]
                                },
                                bracket_max_steps: sp.bracket_max_steps,
                                primary_spotter_id,
                                primary_spotter_x,
                                primary_spotter_z,
                                bracket_spotter_id: bsid,
                                spotter_count: track.spotters.len() as u8,
                                report_age_sec,
                                pending_call_in,
                                in_smoke,
                            });
                            if primary_spotter_id != 0 {
                                add_link(&mut links, primary_spotter_id, uid, bsid != 0);
                                emit_link_packets(
                                    &mut packets,
                                    primary_spotter_id,
                                    ui,
                                    uid,
                                    team,
                                    Some(tid),
                                    true,
                                    raw_bsid == primary_spotter_id,
                                );
                            }
                            if raw_bsid != 0 && raw_bsid != primary_spotter_id {
                                add_link(&mut links, raw_bsid, uid, true);
                                emit_link_packets(
                                    &mut packets,
                                    raw_bsid,
                                    ui,
                                    uid,
                                    team,
                                    None,
                                    false,
                                    true,
                                );
                            }
                        }
                    }
                }
            }

            // Spotter telemetry.
            let is_fort_or_garr = (flags & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_GARRISONED)) != 0;
            let prof = sp.unit_spotter_profile(kind, is_fort_or_garr);
            if prof.target_cap > 0 || prof.bracket_cap > 0 {
                let moving = (flags & UNIT_FLAG_MOVING) != 0;
                let supp = self
                    .units
                    .suppression
                    .get(ui)
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0);
                let error_mult = prof.error_mult
                    * (if moving { sp.moving_error_mult } else { 1.0 })
                    * (1.0 + sp.suppressed_error_inc * supp);
                let latency_mult = prof.latency_mult
                    * (if moving { sp.moving_latency_mult } else { 1.0 })
                    * (1.0 + sp.suppressed_latency_inc * supp);
                let supported = supported_by_map.get(&(team, uid));
                let supported_count = supported.map_or(0, |v| {
                    let mut uniq = BTreeSet::new();
                    for link in v {
                        uniq.insert(link.shooter_id);
                    }
                    uniq.len() as u16
                });
                if let Some(v) = supported {
                    for link in v {
                        add_link(&mut links, uid, link.shooter_id, link.is_bracketed);
                        emit_link_packets(
                            &mut packets,
                            uid,
                            link.shooter_ui,
                            link.shooter_id,
                            team,
                            link.target_id,
                            link.is_primary,
                            link.is_bracket,
                        );
                    }
                }
                spotters.push(SpotterInfo {
                    entity_id: uid,
                    is_building: false,
                    kind: kind as u8,
                    x: ux,
                    z: uz,
                    used_targets: used_targets_map.get(&(team, uid)).copied().unwrap_or(0),
                    target_cap: prof.target_cap,
                    used_brackets: used_brackets_map.get(&(team, uid)).copied().unwrap_or(0),
                    bracket_cap: prof.bracket_cap,
                    primary_targets: primary_targets_map.get(&(team, uid)).copied().unwrap_or(0),
                    supported_shooters: supported_count,
                    suppressed: supp,
                    moving,
                    fortified_or_garrisoned: is_fort_or_garr,
                    error_mult,
                    latency_mult,
                });
            }
        }

        // Selected buildings: spotter roles only.
        for &bid in &sel_bldgs {
            let Some(bi) = self.buildings.index_of(bid) else {
                continue;
            };
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            let team = self.buildings.team[bi];
            if team == NEUTRAL_ID || (viewer_team != NEUTRAL_ID && team != viewer_team) {
                continue;
            }
            let prof = sp.building_spotter_profile();
            if prof.target_cap == 0 && prof.bracket_cap == 0 {
                continue;
            }
            let supported = supported_by_map.get(&(team, bid));
            let supported_count = supported.map_or(0, |v| {
                let mut uniq = BTreeSet::new();
                for link in v {
                    uniq.insert(link.shooter_id);
                }
                uniq.len() as u16
            });
            if let Some(v) = supported {
                for link in v {
                    add_link(&mut links, bid, link.shooter_id, link.is_bracketed);
                    emit_link_packets(
                        &mut packets,
                        bid,
                        link.shooter_ui,
                        link.shooter_id,
                        team,
                        link.target_id,
                        link.is_primary,
                        link.is_bracket,
                    );
                }
            }
            spotters.push(SpotterInfo {
                entity_id: bid,
                is_building: true,
                kind: self.buildings.kind[bi],
                x: self.buildings.pos_x[bi],
                z: self.buildings.pos_z[bi],
                used_targets: used_targets_map.get(&(team, bid)).copied().unwrap_or(0),
                target_cap: prof.target_cap,
                used_brackets: used_brackets_map.get(&(team, bid)).copied().unwrap_or(0),
                bracket_cap: prof.bracket_cap,
                primary_targets: primary_targets_map.get(&(team, bid)).copied().unwrap_or(0),
                supported_shooters: supported_count,
                suppressed: 0.0,
                moving: false,
                fortified_or_garrisoned: false,
                error_mult: prof.error_mult,
                latency_mult: prof.latency_mult,
            });
        }

        let payload = Payload {
            tick: self.tick,
            shooters,
            spotters,
            radio_links: links.into_values().collect(),
            packets: packets.into_values().collect(),
        };
        serde_json::to_string(&payload).unwrap_or_else(|_| {
            r#"{"tick":0,"shooters":[],"spotters":[],"radio_links":[],"packets":[]}"#.to_string()
        })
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
