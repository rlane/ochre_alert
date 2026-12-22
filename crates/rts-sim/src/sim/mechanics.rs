//! Carries out orders once a unit is in place: building, repair, garrison, salvage, capture.

use crate::sim::footprint::is_clear_of_building_aabbs_scan;
use crate::sim::orders::order_requires_unfortified;
use crate::sim::World;
use crate::types::{
    engineer_building_repair_mult, BuildingKind, CreditPopupEvent, PlayerState, TacticalAlertEvent,
    UnitKind, UnitOrder, ALERT_KIND_DERRICK_CAPTURED, BLDG_FLAG_ALIVE, BLDG_FLAG_CAPTURING,
    BLDG_FLAG_RELOADING_HELI, BLDG_FLAG_REPAIRING_UNIT, BLDG_FLAG_RUINED,
    BLDG_FLAG_UNDER_CONSTRUCTION, CREDIT_SOURCE_DERRICK_BOUNTY, CREDIT_SOURCE_SCRAP,
    ENGINEER_BUILDING_REPAIR_HP_PER_SEC, ENGINEER_GARRISON_REPAIR_HP_CAP_RATIO,
    ENGINEER_SALVAGE_SEC, ENGINEER_TANK_REPAIR_HP_CAP_RATIO, ENGINEER_TANK_REPAIR_HP_PER_SEC,
    FACTORY_REPAIR_HP_PER_SEC, HELIPAD_RELOAD_SEC, HELIPAD_REPAIR_HP_PER_SEC, HELI_MAX_ROCKETS,
    INFANTRY_REGEN_DELAY_SEC, INFANTRY_REGEN_HP_PER_SEC, INFANTRY_REGEN_MAX_HP_RATIO, MAX_PLAYERS,
    MAX_TEAMS, NEUTRAL_ID, OIL_DERRICK_CAPTURE_BOUNTY, OIL_DERRICK_CAPTURE_DECAY_PER_SEC,
    OIL_DERRICK_CAPTURE_HOLD_TICKS, OIL_DERRICK_CAPTURE_SEC, REPAIR_BROKE_CREDITS_THRESHOLD,
    REPAIR_BROKE_SPEED_MULT, REPAIR_COST_RATIO, SCRAP_FLAG_ACTIVE, SCRAP_FLAG_SALVAGING,
    UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED, UNIT_FLAG_FORTIFYING,
    UNIT_FLAG_GARRISONED, UNIT_FLAG_LOF_BLOCKED, UNIT_FLAG_LOW_AMMO, UNIT_FLAG_MOVING,
    UNIT_FLAG_SHOOTING, UNIT_FLAG_STEALTH, UNIT_FLAG_WORKING,
};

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
        if bkind.is_civilian() {
            if (self.buildings.flags[bldg_idx] & BLDG_FLAG_RUINED) != 0 {
                return None;
            }
            let (occ_team, _) = self.building_garrison_occupant(bldg_idx)?;
            if occ_team == team {
                Some(self.buildings.max_hp[bldg_idx] * ENGINEER_GARRISON_REPAIR_HP_CAP_RATIO)
            } else {
                None
            }
        } else if self.buildings.team[bldg_idx] == team {
            Some(self.buildings.max_hp[bldg_idx])
        } else {
            None
        }
    }

    pub(super) fn step_unit_mechanics(&mut self, dt: f32) {
        // Reset per-tick engineer work counters and building service flags
        self.buildings.engineers_working.fill(0);
        for bi in 0..self.buildings.len() {
            self.buildings.flags[bi] &= !(BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT);
            // Reclaim any leaked Factory/Helipad slot whose previous occupant moved away, cancelled
            // its service order, finished repair/reload, or died (prevents permanent lockouts!).
            let slot_uid = self.buildings.reloading_heli_id[bi];
            if slot_uid != 0 && !self.is_building_service_slot_occupied(bi) {
                let bid = self.buildings.ids[bi];
                if let Some(ui) = self.units.index_of(slot_uid) {
                    if (self.units.flags[ui] & UNIT_FLAG_DOCKED) != 0
                        && self.units.docked_building_id[ui] == bid
                    {
                        self.eject_docked_unit_internal(ui, bi, false);
                    }
                }
                self.buildings.reloading_heli_id[bi] = 0;
            }
        }
        for f in &mut self.scrap.flags {
            *f &= !SCRAP_FLAG_SALVAGING;
        }
        // Per-building cooperative Oil Derrick capture tallies: (eng_count[team], last_owner[team], owner_mask[team])
        let mut derrick_caps: Vec<([u8; MAX_TEAMS], [u8; MAX_TEAMS], [u32; MAX_TEAMS])> =
            vec![([0u8; MAX_TEAMS], [0u8; MAX_TEAMS], [0u32; MAX_TEAMS]); self.buildings.len()];
        // Per-building repairing Engineer owner IDs (for continuous 18% credit cost deduction)
        let mut bldg_repair_owners: Vec<Vec<u8>> = vec![Vec::new(); self.buildings.len()];
        // Per-Tank field repairing Engineer owner IDs (for cooperative 28 HP/s repair capped at 50% HP)
        let mut tank_repair_owners: Vec<(usize, Vec<u8>)> = Vec::new();

        let mut i = 0;
        while i < self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) == 0 {
                i += 1;
                continue;
            }
            self.units.flags[i] &= !UNIT_FLAG_WORKING;
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);

            // Clear stale Helicopter reload progress whenever not actively holding a dock/reload order
            if kind == UnitKind::Helicopter
                && !matches!(
                    self.units.order_queue[i].front(),
                    Some(UnitOrder::HelipadReload { .. } | UnitOrder::RepairAtBuilding { .. })
                )
            {
                self.units.reload_progress[i] = 0.0;
            }

            // Belt-and-suspenders supply & visibility invariant (tick-131697 audit):
            // 1. If a unit is marked DOCKED without a valid alive building actively holding its slot
            //    and matching dock order, eject it immediately so no unit is ever invisibly stuck!
            if (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0 {
                let uid = self.units.ids[i];
                let bid = self.units.docked_building_id[i];
                let has_dock_ord = matches!(
                    self.units.order_queue[i].front(),
                    Some(UnitOrder::HelipadReload { .. } | UnitOrder::RepairAtBuilding { .. })
                );
                let valid_slot = bid != 0
                    && self.buildings.index_of(bid).is_some_and(|bi| {
                        (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                            && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                            && self.buildings.reloading_heli_id[bi] == uid
                    });
                if !has_dock_ord || !valid_slot {
                    self.eject_docked_unit_by_index(i, false);
                }
            }

            // 2. If a unit is marked GARRISONED without a valid alive civilian building referencing it,
            //    immediately un-garrison it onto passable ground so no invisible ghost leaks supply!
            if (self.units.flags[i] & UNIT_FLAG_GARRISONED) != 0 {
                let uid = self.units.ids[i];
                let gbid = self.units.garrison_building_id[i];
                let valid_garr = gbid != 0
                    && self.buildings.index_of(gbid).is_some_and(|bi| {
                        (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                            && BuildingKind::from_u8(self.buildings.kind[bi])
                                .is_some_and(BuildingKind::is_civilian)
                            && self.buildings.garrison_units[bi].contains(&uid)
                    });
                if !valid_garr {
                    let (ex, ez) = self.find_clear_unit_spawn(
                        UnitKind::Infantry,
                        self.units.team[i],
                        self.units.pos_x[i],
                        self.units.pos_z[i],
                    );
                    self.units.pos_x[i] = ex;
                    self.units.pos_z[i] = ez;
                    self.units.pos_y[i] = self.terrain.sample_height(ex, ez);
                    self.units.target_x[i] = ex;
                    self.units.target_z[i] = ez;
                    self.units.garrison_building_id[i] = 0;
                    self.units.flags[i] &= !(UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH);
                }
            }

            // 1. Infantry slow passive HP healing (ground & garrisoned: 1.0 HP/s after 10.0 s out of combat,
            //    strictly capped at 65% of max_hp without ever lowering HP if already >= 65%)
            if kind == UnitKind::Infantry {
                self.units.time_since_damaged[i] =
                    (self.units.time_since_damaged[i] + dt).min(60.0);
                let regen_cap = self.units.max_hp[i] * INFANTRY_REGEN_MAX_HP_RATIO;
                if self.units.time_since_damaged[i] >= INFANTRY_REGEN_DELAY_SEC
                    && self.units.hp[i] > 0.0
                    && self.units.hp[i] < regen_cap
                {
                    self.units.hp[i] =
                        (self.units.hp[i] + INFANTRY_REGEN_HP_PER_SEC * dt).min(regen_cap);
                }
            }

            // 2. Infantry Fortify transition timer
            if kind == UnitKind::Infantry && (self.units.flags[i] & UNIT_FLAG_FORTIFYING) != 0 {
                self.units.fortify_timer[i] -= dt;
                if self.units.fortify_timer[i] <= 0.0 {
                    self.units.fortify_timer[i] = 0.0;
                    self.units.flags[i] &= !UNIT_FLAG_FORTIFYING;
                    if self.units.fortify_target[i] == 1 {
                        self.units.flags[i] |= UNIT_FLAG_FORTIFIED;
                        self.counters.fortifies_completed += 1;
                    } else {
                        self.units.flags[i] &= !UNIT_FLAG_FORTIFIED;
                    }
                }
            }

            let Some(order) = self.units.order_queue[i].front().copied() else {
                i += 1;
                continue;
            };

            // A queued order can reach the front after the unit has dug in.
            if order_requires_unfortified(&order) {
                self.set_fortify_target(i, false);
            }

            match order {
                UnitOrder::Fortify { enable } => {
                    if kind == UnitKind::Infantry {
                        self.set_fortify_target(i, enable);
                    }
                    self.units.order_queue[i].pop_front();
                }
                UnitOrder::Garrison { building_id } => {
                    if kind == UnitKind::Infantry
                        && (self.units.flags[i] & UNIT_FLAG_GARRISONED) == 0
                    {
                        if let Some(bi) = self.buildings.index_of(building_id) {
                            let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                                .unwrap_or(BuildingKind::CivilianSmall);
                            let alive = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0;
                            let cap = bkind.garrison_capacity() as usize;
                            let my_team = self.units.team[i];
                            let d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[i]).powi(2)
                                + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2);
                            let mut friendly_inside = false;
                            let mut enemy_inside = false;
                            for &uid in &self.buildings.garrison_units[bi] {
                                if let Some(oi) = self.units.index_of(uid) {
                                    if self.units.team[oi] == my_team {
                                        friendly_inside = true;
                                    } else {
                                        enemy_inside = true;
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
                            if !alive || !bkind.is_civilian() || (friendly_inside && full) {
                                self.units.order_queue[i].pop_front();
                                self.units.flags[i] &= !UNIT_FLAG_MOVING;
                                self.units.stuck_ticks[i] = 0;
                            } else if d_sq <= enter_r * enter_r {
                                if !enemy_inside && !full {
                                    let uid = self.units.ids[i];
                                    self.buildings.garrison_units[bi].push(uid);
                                    self.buildings.garrison_count[bi] =
                                        self.buildings.garrison_units[bi].len() as u8;
                                    self.units.garrison_building_id[i] = building_id;
                                    self.units.pos_x[i] = self.buildings.pos_x[bi];
                                    self.units.pos_z[i] = self.buildings.pos_z[bi];
                                    self.units.vel_x[i] = 0.0;
                                    self.units.vel_z[i] = 0.0;
                                    self.units.flags[i] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;
                                    self.units.flags[i] &= !(UNIT_FLAG_MOVING
                                        | UNIT_FLAG_FORTIFIED
                                        | UNIT_FLAG_FORTIFYING);
                                    self.units.fortify_target[i] = 0;
                                    self.units.fortify_timer[i] = 0.0;
                                    self.counters.garrisons_entered += 1;
                                } else {
                                    self.units.flags[i] &= !UNIT_FLAG_MOVING;
                                }
                                self.units.stuck_ticks[i] = 0;
                                self.units.order_queue[i].pop_front();
                            } else if d_sq <= probe_r * probe_r && (full || enemy_inside) {
                                self.units.flags[i] &= !UNIT_FLAG_MOVING;
                                self.units.stuck_ticks[i] = 0;
                                self.units.order_queue[i].pop_front();
                            }
                        } else {
                            self.units.flags[i] &= !UNIT_FLAG_MOVING;
                            self.units.stuck_ticks[i] = 0;
                            self.units.order_queue[i].pop_front();
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                    }
                }
                UnitOrder::Build { kind: bkind, x, z } => {
                    // DESIGN.md Section 3: site is NOT reserved or paid until Engineer arrives!
                    let (fx, fz) = bkind.footprint();
                    let build_trigger_r = (fx.max(fz) as f32) * 0.5 + 3.2;
                    let d_sq =
                        (x - self.units.pos_x[i]).powi(2) + (z - self.units.pos_z[i]).powi(2);
                    if d_sq <= build_trigger_r * build_trigger_r {
                        let owner = self.units.owner[i];
                        let team = self.units.team[i];
                        let cost = bkind.credit_cost() as f32;
                        let can_afford = self
                            .players
                            .get(owner as usize)
                            .is_some_and(|p| p.credits >= cost);

                        if can_afford && self.can_place_building_at_for_team(bkind, x, z, team) {
                            self.players[owner as usize].credits -= cost;
                            let bid = self.spawn_match_building(bkind, team, owner, x, z, 0.05);
                            // Ensure Engineer stands cleanly outside the building's collision & pushout envelope
                            let emargin = UnitKind::Engineer.footprint_clearance_margin() + 0.25;
                            let ux = self.units.pos_x[i];
                            let uz = self.units.pos_z[i];
                            if !self.terrain.is_unit_footprint_passable(
                                UnitKind::Engineer,
                                ux,
                                uz,
                                emargin,
                            ) || !is_clear_of_building_aabbs_scan(
                                &self.buildings,
                                ux,
                                uz,
                                UnitKind::Engineer.radius() + emargin,
                            ) {
                                let (ex, ez) = self.find_footprint_clear_pos(
                                    UnitKind::Engineer,
                                    ux,
                                    uz,
                                    emargin,
                                    6,
                                );
                                self.units.pos_x[i] = ex;
                                self.units.pos_z[i] = ez;
                                self.units.pos_y[i] = self.terrain.sample_height(ex, ez);
                            }
                            // Halt cleanly facing the newly started construction site (zero vibration!)
                            let bx_now = self.units.pos_x[i];
                            let bz_now = self.units.pos_z[i];
                            self.units.vel_x[i] = 0.0;
                            self.units.vel_z[i] = 0.0;
                            self.units.hull_heading[i] = (z - bz_now).atan2(x - bx_now);
                            self.units.flags[i] =
                                (self.units.flags[i] & !UNIT_FLAG_MOVING) | UNIT_FLAG_WORKING;
                            self.units.order_queue[i].pop_front();
                            self.units.order_queue[i]
                                .push_front(UnitOrder::RepairOrAssist { building_id: bid });
                        } else {
                            // Blocked or insufficient funds upon arrival -> order fails cleanly, no charge
                            self.units.order_queue[i].pop_front();
                        }
                    }
                }
                UnitOrder::RepairOrAssist { building_id } => {
                    if let Some(bi) = self.buildings.index_of(building_id) {
                        let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                            .unwrap_or(BuildingKind::Barracks);
                        if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                            self.units.order_queue[i].pop_front();
                        } else if bkind.is_oil_derrick() {
                            let my_team = self.units.team[i];
                            if self.buildings.team[bi] == my_team {
                                // Already captured by our team -> order complete!
                                self.units.order_queue[i].pop_front();
                            } else {
                                let d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[i]).powi(2)
                                    + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2);
                                let reach = (self.buildings.footprint_x[bi]
                                    .max(self.buildings.footprint_z[bi])
                                    as f32)
                                    * 0.65
                                    + 3.2;
                                if d_sq <= reach * reach {
                                    self.units.flags[i] |= UNIT_FLAG_WORKING;
                                    let t = my_team as usize;
                                    if bi < derrick_caps.len() && t < MAX_TEAMS {
                                        let eng_owner = self.units.owner[i];
                                        derrick_caps[bi].0[t] =
                                            derrick_caps[bi].0[t].saturating_add(1);
                                        derrick_caps[bi].1[t] = eng_owner;
                                        if (eng_owner as usize) < MAX_PLAYERS {
                                            derrick_caps[bi].2[t] |= 1u32 << eng_owner;
                                        }
                                    }
                                }
                            }
                        } else if let Some(cap_hp) =
                            self.building_repair_cap_for_team(bi, self.units.team[i])
                        {
                            let under_const =
                                (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0;
                            let done_threshold = if bkind.is_civilian() { 0.05 } else { 0.5 };
                            if !under_const && self.buildings.hp[bi] >= cap_hp - done_threshold {
                                self.units.order_queue[i].pop_front();
                            } else {
                                let d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[i]).powi(2)
                                    + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2);
                                let reach = (self.buildings.footprint_x[bi]
                                    .max(self.buildings.footprint_z[bi])
                                    as f32)
                                    * 0.65
                                    + 3.2;
                                if d_sq <= reach * reach {
                                    self.units.flags[i] |= UNIT_FLAG_WORKING;
                                    self.buildings.engineers_working[bi] =
                                        self.buildings.engineers_working[bi].saturating_add(1);
                                    if bi < bldg_repair_owners.len() {
                                        bldg_repair_owners[bi].push(self.units.owner[i]);
                                    }
                                }
                            }
                        } else {
                            self.units.order_queue[i].pop_front();
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                    }
                }
                UnitOrder::RepairUnit { unit_id } => {
                    if kind == UnitKind::Engineer {
                        if let Some(ti) = self.units.index_of(unit_id) {
                            let tf = self.units.flags[ti];
                            let cap_hp = self.units.max_hp[ti] * ENGINEER_TANK_REPAIR_HP_CAP_RATIO;
                            let valid = (tf & UNIT_FLAG_ALIVE) != 0
                                && (tf & UNIT_FLAG_DOCKED) == 0
                                && self.units.kind[ti] == UnitKind::Tank as u8
                                && self.units.team[ti] == self.units.team[i]
                                && self.units.hp[ti] < cap_hp - 0.05;
                            if !valid {
                                self.units.order_queue[i].pop_front();
                            } else {
                                let d_sq = (self.units.pos_x[ti] - self.units.pos_x[i]).powi(2)
                                    + (self.units.pos_z[ti] - self.units.pos_z[i]).powi(2);
                                if d_sq <= 3.9 * 3.9 {
                                    self.units.flags[i] |= UNIT_FLAG_WORKING;
                                    let eng_owner = self.units.owner[i];
                                    if let Some((_, owners)) =
                                        tank_repair_owners.iter_mut().find(|(idx, _)| *idx == ti)
                                    {
                                        owners.push(eng_owner);
                                    } else {
                                        tank_repair_owners.push((ti, vec![eng_owner]));
                                    }
                                }
                            }
                        } else {
                            self.units.order_queue[i].pop_front();
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                    }
                }
                UnitOrder::CollectScrap { scrap_id } => {
                    if let Some(si) = self.scrap.index_of(scrap_id) {
                        if (self.scrap.flags[si] & SCRAP_FLAG_ACTIVE) == 0 {
                            self.units.salvage_progress[i] = 0.0;
                            self.units.order_queue[i].pop_front();
                        } else {
                            let d_sq = (self.scrap.pos_x[si] - self.units.pos_x[i]).powi(2)
                                + (self.scrap.pos_z[si] - self.units.pos_z[i]).powi(2);
                            if d_sq <= 3.5 * 3.5 {
                                self.units.flags[i] |= UNIT_FLAG_WORKING;
                                self.scrap.flags[si] |= SCRAP_FLAG_SALVAGING;
                                self.units.salvage_progress[i] += dt;
                                if self.units.salvage_progress[i] >= ENGINEER_SALVAGE_SEC {
                                    let val = self.scrap.credit_value[si];
                                    let owner = self.units.owner[i];
                                    if let Some(ps) = self.players.get_mut(owner as usize) {
                                        ps.credits += val as f32;
                                        ps.total_scrap_collected += val as u32;
                                    }
                                    self.fx.credit_popups.push(CreditPopupEvent {
                                        pos: [
                                            self.scrap.pos_x[si],
                                            self.scrap.pos_y[si] + 1.0,
                                            self.scrap.pos_z[si],
                                        ],
                                        amount: val as f32,
                                        player_id: owner,
                                        team: self.units.team[i],
                                        source: CREDIT_SOURCE_SCRAP,
                                    });
                                    self.scrap.flags[si] &= !SCRAP_FLAG_ACTIVE;
                                    self.counters.scrap_collected += 1;
                                    self.units.salvage_progress[i] = 0.0;
                                    self.units.order_queue[i].pop_front();
                                }
                            }
                        }
                    } else {
                        self.units.salvage_progress[i] = 0.0;
                        self.units.order_queue[i].pop_front();
                    }
                }
                UnitOrder::HelipadReload { helipad_id } => {
                    if kind == UnitKind::Helicopter {
                        if let Some(bi) = self.buildings.index_of(helipad_id) {
                            let pad_ok = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                                && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                                && self.buildings.team[bi] == self.units.team[i]
                                && self.buildings.kind[bi] == BuildingKind::Helipad as u8;
                            if !pad_ok {
                                if (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0 {
                                    self.eject_docked_unit_by_index(i, false);
                                }
                                self.units.reload_progress[i] = 0.0;
                                self.units.order_queue[i].pop_front();
                            } else {
                                let uid = self.units.ids[i];
                                let already_docked = (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0
                                    && self.units.docked_building_id[i] == helipad_id
                                    && self.buildings.reloading_heli_id[bi] == uid;
                                let d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[i]).powi(2)
                                    + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2);
                                let dock_r_sq =
                                    Self::HELIPAD_DOCK_RADIUS * Self::HELIPAD_DOCK_RADIUS;

                                if already_docked || d_sq <= dock_r_sq {
                                    let needs_rockets =
                                        self.units.rocket_count[i] < HELI_MAX_ROCKETS;
                                    let needs_hp = self.unit_needs_hp_repair(i);
                                    if !needs_rockets && !needs_hp {
                                        if already_docked {
                                            self.units.hp[i] = self.units.max_hp[i];
                                            self.eject_docked_unit_internal(i, bi, true);
                                        } else {
                                            self.units.reload_progress[i] = 0.0;
                                            self.units.flags[i] &= !UNIT_FLAG_LOW_AMMO;
                                            self.units.order_queue[i].pop_front();
                                        }
                                    } else {
                                        let cur_slot = self.buildings.reloading_heli_id[bi];
                                        let slot_free = cur_slot == 0
                                            || cur_slot == uid
                                            || !self.is_building_service_slot_occupied(bi);
                                        if slot_free {
                                            // Enter Helipad hangar bay (one at a time, UNIT_FLAG_DOCKED)
                                            self.buildings.reloading_heli_id[bi] = uid;
                                            self.buildings.flags[bi] |= BLDG_FLAG_RELOADING_HELI;
                                            self.units.docked_building_id[i] = helipad_id;
                                            self.units.flags[i] |= UNIT_FLAG_DOCKED;
                                            self.units.flags[i] &= !(UNIT_FLAG_MOVING
                                                | UNIT_FLAG_SHOOTING
                                                | UNIT_FLAG_LOF_BLOCKED);
                                            self.units.pos_x[i] = self.buildings.pos_x[bi];
                                            self.units.pos_z[i] = self.buildings.pos_z[bi];
                                            self.units.vel_x[i] = 0.0;
                                            self.units.vel_z[i] = 0.0;

                                            // Reload rockets if < 8
                                            if needs_rockets {
                                                self.units.reload_progress[i] += dt;
                                                if self.units.reload_progress[i]
                                                    >= HELIPAD_RELOAD_SEC
                                                {
                                                    self.units.rocket_count[i] = HELI_MAX_ROCKETS;
                                                    self.units.flags[i] &= !UNIT_FLAG_LOW_AMMO;
                                                    self.units.reload_progress[i] = 0.0;
                                                    self.counters.heli_reloads_completed += 1;
                                                }
                                            }
                                            // Repair HP at 50 HP/s to 100% HP (18% cost, 50% speed if broke)
                                            if needs_hp {
                                                self.buildings.flags[bi] |=
                                                    BLDG_FLAG_REPAIRING_UNIT;
                                                let owner = self.units.owner[i];
                                                let max_hp = self.units.max_hp[i];
                                                let missing = (max_hp - self.units.hp[i]).max(0.0);
                                                let gain = apply_paid_repair_hp(
                                                    &mut self.players,
                                                    owner,
                                                    UnitKind::Helicopter.credit_cost(),
                                                    max_hp,
                                                    HELIPAD_REPAIR_HP_PER_SEC * dt,
                                                    missing,
                                                );
                                                self.units.hp[i] =
                                                    (self.units.hp[i] + gain).min(max_hp);
                                            }

                                            // Auto-exit once BOTH full rockets AND 100% HP
                                            let done_rockets =
                                                self.units.rocket_count[i] >= HELI_MAX_ROCKETS;
                                            let done_hp = !self.unit_needs_hp_repair(i);
                                            if done_rockets && done_hp {
                                                self.units.hp[i] = self.units.max_hp[i];
                                                self.eject_docked_unit_internal(i, bi, true);
                                            }
                                        }
                                    }
                                } else {
                                    self.units.reload_progress[i] = 0.0;
                                }
                            }
                        } else {
                            if (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0 {
                                self.eject_docked_unit_by_index(i, false);
                            }
                            self.units.reload_progress[i] = 0.0;
                            self.units.order_queue[i].pop_front();
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                    }
                }
                UnitOrder::RepairAtBuilding { building_id } => {
                    if kind == UnitKind::Tank {
                        if let Some(bi) = self.buildings.index_of(building_id) {
                            let fac_ok = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                                && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                                && self.buildings.team[bi] == self.units.team[i]
                                && self.buildings.kind[bi] == BuildingKind::Factory as u8;
                            if !fac_ok {
                                if (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0 {
                                    self.eject_docked_unit_by_index(i, false);
                                }
                                self.units.order_queue[i].pop_front();
                            } else {
                                let uid = self.units.ids[i];
                                let already_docked = (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0
                                    && self.units.docked_building_id[i] == building_id
                                    && self.buildings.reloading_heli_id[bi] == uid;
                                let door_dir = if self.buildings.team[bi] == 1 {
                                    -1.0_f32
                                } else {
                                    1.0_f32
                                };
                                let door_x = self.buildings.pos_x[bi] + door_dir * 4.35;
                                let door_z = self.buildings.pos_z[bi];
                                let door_d_sq = (door_x - self.units.pos_x[i]).powi(2)
                                    + (door_z - self.units.pos_z[i]).powi(2);
                                let center_d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[i])
                                    .powi(2)
                                    + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2);
                                let in_entry_range =
                                    door_d_sq <= 2.75 * 2.75 || center_d_sq <= 5.6 * 5.6;

                                if already_docked || in_entry_range {
                                    let needs_hp = self.unit_needs_hp_repair(i);
                                    if !needs_hp {
                                        if already_docked {
                                            self.units.hp[i] = self.units.max_hp[i];
                                            self.eject_docked_unit_internal(i, bi, true);
                                        } else {
                                            self.units.order_queue[i].pop_front();
                                        }
                                    } else {
                                        let cur_slot = self.buildings.reloading_heli_id[bi];
                                        let slot_free = cur_slot == 0
                                            || cur_slot == uid
                                            || !self.is_building_service_slot_occupied(bi);
                                        if slot_free {
                                            // Enter Factory repair bay (one at a time, UNIT_FLAG_DOCKED)
                                            self.buildings.reloading_heli_id[bi] = uid;
                                            self.buildings.flags[bi] |= BLDG_FLAG_REPAIRING_UNIT;
                                            self.units.docked_building_id[i] = building_id;
                                            self.units.flags[i] |= UNIT_FLAG_DOCKED;
                                            self.units.flags[i] &= !(UNIT_FLAG_MOVING
                                                | UNIT_FLAG_SHOOTING
                                                | UNIT_FLAG_LOF_BLOCKED);
                                            self.units.pos_x[i] = self.buildings.pos_x[bi];
                                            self.units.pos_z[i] = self.buildings.pos_z[bi];
                                            self.units.vel_x[i] = 0.0;
                                            self.units.vel_z[i] = 0.0;

                                            // Repair Tank at 70 HP/s to 100% HP (18% cost, 50% speed if broke)
                                            let owner = self.units.owner[i];
                                            let max_hp = self.units.max_hp[i];
                                            let missing = (max_hp - self.units.hp[i]).max(0.0);
                                            let gain = apply_paid_repair_hp(
                                                &mut self.players,
                                                owner,
                                                UnitKind::Tank.credit_cost(),
                                                max_hp,
                                                FACTORY_REPAIR_HP_PER_SEC * dt,
                                                missing,
                                            );
                                            self.units.hp[i] =
                                                (self.units.hp[i] + gain).min(max_hp);

                                            if !self.unit_needs_hp_repair(i) {
                                                self.units.hp[i] = max_hp;
                                                self.eject_docked_unit_internal(i, bi, true);
                                            }
                                        }
                                    }
                                }
                            }
                        } else {
                            if (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0 {
                                self.eject_docked_unit_by_index(i, false);
                            }
                            self.units.order_queue[i].pop_front();
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                    }
                }
                _ => {}
            }

            i += 1;
        }

        // Apply stacked cooperative Engineer construction & paid repair progress to buildings
        for bi in 0..self.buildings.len() {
            let eng_n = self.buildings.engineers_working[bi];
            if eng_n == 0 || (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            // Cooperative stacking with gentle diminishing returns: 1.0 + 0.7 * (n - 1)
            let work_mult = 1.0 + 0.7 * ((eng_n - 1) as f32);
            let bkind =
                BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);

            if (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0 {
                let delta_prog = (dt * work_mult) / bkind.build_time_sec().max(1.0);
                let prev = self.buildings.build_progress[bi];
                let next = (prev + delta_prog).min(1.0);
                self.buildings.build_progress[bi] = next;
                let hp_gain = (next - prev) * self.buildings.max_hp[bi];
                self.buildings.hp[bi] =
                    (self.buildings.hp[bi] + hp_gain).min(self.buildings.max_hp[bi]);
                if next >= 1.0 {
                    self.buildings.flags[bi] &= !BLDG_FLAG_UNDER_CONSTRUCTION;
                    self.counters.buildings_constructed += 1;
                }
            } else {
                let cap_hp = if bkind.is_civilian() {
                    if (self.buildings.flags[bi] & BLDG_FLAG_RUINED) != 0
                        || self.building_garrison_occupant(bi).is_none()
                    {
                        continue;
                    }
                    self.buildings.max_hp[bi] * ENGINEER_GARRISON_REPAIR_HP_CAP_RATIO
                } else {
                    self.buildings.max_hp[bi]
                };
                if self.buildings.hp[bi] < cap_hp {
                    // Geometric diminishing returns for building repair: 1st=1.0, 2nd=+0.5, 3rd=+0.25, ...
                    let repair_mult = engineer_building_repair_mult(eng_n as usize);
                    let max_hp = self.buildings.max_hp[bi];
                    let owners = &bldg_repair_owners[bi];
                    let n_contrib = owners.len().max(1) as f32;
                    let per_eng_nominal =
                        (ENGINEER_BUILDING_REPAIR_HP_PER_SEC * repair_mult * dt) / n_contrib;
                    let mut remaining = (cap_hp - self.buildings.hp[bi]).max(0.0);
                    let mut total_gain = 0.0_f32;
                    for &owner in owners {
                        if remaining <= 0.0 {
                            break;
                        }
                        let gain = apply_paid_repair_hp(
                            &mut self.players,
                            owner,
                            bkind.credit_cost(),
                            max_hp,
                            per_eng_nominal,
                            remaining,
                        );
                        total_gain += gain;
                        remaining = (remaining - gain).max(0.0);
                    }
                    self.buildings.hp[bi] = (self.buildings.hp[bi] + total_gain).min(cap_hp);
                }
            }
        }

        // Apply cooperative Engineer field repair to friendly Tanks (28 HP/s solo, capped strictly at 50% HP!)
        for (ti, owners) in tank_repair_owners {
            if ti >= self.units.len()
                || (self.units.flags[ti] & UNIT_FLAG_ALIVE) == 0
                || (self.units.flags[ti] & UNIT_FLAG_DOCKED) != 0
            {
                continue;
            }
            let max_hp = self.units.max_hp[ti];
            let cap_hp = max_hp * ENGINEER_TANK_REPAIR_HP_CAP_RATIO;
            let mut remaining = (cap_hp - self.units.hp[ti]).max(0.0);
            if remaining <= 0.0 {
                continue;
            }
            let n = owners.len().max(1);
            let work_mult = 1.0 + 0.7 * ((n - 1) as f32);
            let per_eng_nominal = (ENGINEER_TANK_REPAIR_HP_PER_SEC * work_mult * dt) / (n as f32);
            let mut total_gain = 0.0_f32;
            for &owner in &owners {
                if remaining <= 0.0 {
                    break;
                }
                let gain = apply_paid_repair_hp(
                    &mut self.players,
                    owner,
                    UnitKind::Tank.credit_cost(),
                    max_hp,
                    per_eng_nominal,
                    remaining,
                );
                total_gain += gain;
                remaining = (remaining - gain).max(0.0);
            }
            self.units.hp[ti] = (self.units.hp[ti] + total_gain).min(cap_hp);
        }

        // Apply 40-second linear cooperative Engineer capture, grace hold, decay, and +$250 bounty on Oil Derricks
        let mut any_derrick_flipped = false;
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || self.buildings.kind[bi] != BuildingKind::OilDerrick as u8
            {
                continue;
            }
            let counts = derrick_caps
                .get(bi)
                .map(|c| c.0)
                .unwrap_or([0u8; MAX_TEAMS]);
            let owners = derrick_caps
                .get(bi)
                .map(|c| c.1)
                .unwrap_or([0u8; MAX_TEAMS]);
            let owner_masks = derrick_caps
                .get(bi)
                .map(|c| c.2)
                .unwrap_or([0u32; MAX_TEAMS]);

            let mut best_team = NEUTRAL_ID;
            let mut best_cnt = 0u8;
            let mut second_cnt = 0u8;
            for (t, &cnt) in counts.iter().enumerate() {
                if cnt == 0 || (t as u8) == self.buildings.team[bi] {
                    continue;
                }
                if cnt > best_cnt {
                    second_cnt = best_cnt;
                    best_cnt = cnt;
                    best_team = t as u8;
                } else if cnt > second_cnt {
                    second_cnt = cnt;
                }
            }

            if best_cnt > second_cnt {
                let net_eng = (best_cnt - second_cnt) as f32;
                let delta = (net_eng * dt) / OIL_DERRICK_CAPTURE_SEC;
                let cur_team = self.buildings.capture_team[bi];
                let mut cur_prog = self.buildings.capture_progress[bi];

                if cur_team != NEUTRAL_ID && cur_team != best_team && cur_prog > 0.0 {
                    // Unwind opposing team's partial capture progress first
                    cur_prog -= delta;
                    if cur_prog <= 0.0 {
                        self.buildings.capture_team[bi] = best_team;
                        self.buildings.capture_progress[bi] = (-cur_prog).min(1.0);
                    } else {
                        self.buildings.capture_progress[bi] = cur_prog;
                    }
                } else {
                    self.buildings.capture_team[bi] = best_team;
                    self.buildings.capture_progress[bi] = (cur_prog + delta).min(1.0);
                }
                self.buildings.capture_hold_ticks[bi] = OIL_DERRICK_CAPTURE_HOLD_TICKS;

                if self.buildings.capture_team[bi] == best_team
                    && self.buildings.capture_progress[bi] >= 1.0 - 1e-6
                {
                    let prev_team = self.buildings.team[bi];
                    let bx = self.buildings.pos_x[bi];
                    let by = self.buildings.pos_y[bi];
                    let bz = self.buildings.pos_z[bi];
                    self.buildings.team[bi] = best_team;
                    self.buildings.owner[bi] = owners[best_team as usize];
                    self.buildings.capture_team[bi] = NEUTRAL_ID;
                    self.buildings.capture_progress[bi] = 0.0;
                    self.buildings.capture_hold_ticks[bi] = 0;
                    self.counters.derricks_captured =
                        self.counters.derricks_captured.saturating_add(1);
                    any_derrick_flipped = true;

                    // Award one-time +$250 capture bounty split evenly across distinct contributing owners
                    let mask = owner_masks[best_team as usize];
                    let n_distinct = mask.count_ones();
                    if n_distinct > 0 {
                        let share = OIL_DERRICK_CAPTURE_BOUNTY / (n_distinct as f32);
                        for pid in 0..MAX_PLAYERS {
                            if (mask & (1u32 << pid)) != 0 {
                                if let Some(ps) = self.players.get_mut(pid) {
                                    ps.credits += share;
                                }
                                self.fx.credit_popups.push(CreditPopupEvent {
                                    pos: [bx, by + 2.5, bz],
                                    amount: share,
                                    player_id: pid as u8,
                                    team: best_team,
                                    source: CREDIT_SOURCE_DERRICK_BOUNTY,
                                });
                            }
                        }
                    } else {
                        let fallback_owner = owners[best_team as usize];
                        if let Some(ps) = self.players.get_mut(fallback_owner as usize) {
                            ps.credits += OIL_DERRICK_CAPTURE_BOUNTY;
                        }
                        self.fx.credit_popups.push(CreditPopupEvent {
                            pos: [bx, by + 2.5, bz],
                            amount: OIL_DERRICK_CAPTURE_BOUNTY,
                            player_id: fallback_owner,
                            team: best_team,
                            source: CREDIT_SOURCE_DERRICK_BOUNTY,
                        });
                    }

                    // Emit tactical alerts for capturing team (and previous owning team if stolen)
                    self.fx.alerts.push(TacticalAlertEvent {
                        pos: [bx, by, bz],
                        alert_kind: ALERT_KIND_DERRICK_CAPTURED,
                        team: best_team,
                        player_id: NEUTRAL_ID,
                    });
                    if prev_team != NEUTRAL_ID && prev_team != best_team {
                        self.fx.alerts.push(TacticalAlertEvent {
                            pos: [bx, by, bz],
                            alert_kind: ALERT_KIND_DERRICK_CAPTURED,
                            team: prev_team,
                            player_id: NEUTRAL_ID,
                        });
                    }
                }
            } else if best_cnt > 0 {
                // Contested tie: hold current progress without decaying
                self.buildings.capture_hold_ticks[bi] = OIL_DERRICK_CAPTURE_HOLD_TICKS;
            } else if self.buildings.capture_progress[bi] > 0.0 {
                if self.buildings.capture_hold_ticks[bi] > 0 {
                    self.buildings.capture_hold_ticks[bi] -= 1;
                } else {
                    let decayed = (self.buildings.capture_progress[bi]
                        - OIL_DERRICK_CAPTURE_DECAY_PER_SEC * dt)
                        .max(0.0);
                    self.buildings.capture_progress[bi] = decayed;
                    if decayed <= 0.0 {
                        self.buildings.capture_team[bi] = NEUTRAL_ID;
                    }
                }
            } else {
                self.buildings.capture_team[bi] = NEUTRAL_ID;
            }

            if self.buildings.capture_team[bi] != NEUTRAL_ID
                && self.buildings.capture_progress[bi] > 0.0
            {
                self.buildings.flags[bi] |= BLDG_FLAG_CAPTURING;
            } else {
                self.buildings.flags[bi] &= !BLDG_FLAG_CAPTURING;
            }
        }

        if any_derrick_flipped {
            self.refresh_team_derrick_incomes();
        }
    }
}

// ---------------------------------------------------------------------------
// Paid Repair Helper (18% proportional cost, 50% speed free when broke < 50 cr)
// ---------------------------------------------------------------------------

#[inline]
fn apply_paid_repair_hp(
    players: &mut [PlayerState],
    owner: u8,
    credit_cost: u16,
    max_hp: f32,
    nominal_hp: f32,
    remaining_missing: f32,
) -> f32 {
    if remaining_missing <= 0.0 || nominal_hp <= 0.0 {
        return 0.0;
    }
    let full_gain = nominal_hp.min(remaining_missing);
    if credit_cost == 0 {
        return full_gain;
    }
    let cost_per_hp = REPAIR_COST_RATIO * (credit_cost as f32) / max_hp.max(1.0);
    let tick_cost = full_gain * cost_per_hp;
    if let Some(ps) = players.get_mut(owner as usize) {
        if ps.credits >= REPAIR_BROKE_CREDITS_THRESHOLD && ps.credits >= tick_cost {
            ps.credits -= tick_cost;
            return full_gain;
        }
    }
    (nominal_hp * REPAIR_BROKE_SPEED_MULT).min(remaining_missing)
}
