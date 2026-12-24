//! Combined-arms tactical intelligence, wave/regroup controller, and unit micro-controllers
//! for **Gemini Carbon Medium** (`carbon-med`).
//!
//! Strictly FoW-fair (`BotObservation` + static terrain only) and 100% deterministic (`BTreeMap`/`BTreeSet`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use rts_sim::vars::{defaults, DefaultStats};
use rts_sim::types::{
    BuildingKind, FowState, MapPingKind, PlayerCommand, TerrainCell, UnitKind, NEUTRAL_ID,
};

use crate::apm::{ApmLimiter, CommandPriority, APM_WINDOW_TICKS, MAX_APM};
use crate::genome::BotGenome;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::genes::Params;
use super::planner::{
    desired_next_building, find_build_site_with_fallback, pick_exploration_target, team_role_info,
    TechFocus,
};

pub const ORDER_MOVE: u8 = 1;
pub const ORDER_ATTACK: u8 = 2;
pub const ORDER_WORK: u8 = 3;
pub const ORDER_FORTIFY: u8 = 4;
pub const ORDER_RELOAD: u8 = 5;
pub const ORDER_DOCK: u8 = 6;

/// Tracks an in-flight `BuildOrder` (site is not reserved or paid until Engineer arrives).
#[derive(Debug, Clone, Copy)]
pub struct PendingBuild {
    pub engineer_id: u32,
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub issued_tick: u32,
}

/// Remembered enemy production building (persisted when falling back into Shroud).
#[derive(Debug, Clone, Copy)]
pub struct RememberedBuilding {
    pub id: u32,
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub last_hp_ratio: f32,
    pub last_seen_tick: u32,
}

/// Last admitted command recorded per friendly unit for zero-spam APM deduplication.
#[derive(Debug, Clone, Copy)]
pub struct IssuedOrder {
    pub tick: u32,
    pub kind_tag: u8,
    pub target_id: u32,
    pub x: f32,
    pub z: f32,
}

/// State mutation committed ONLY when `ApmLimiter` actually admits the command.
#[derive(Debug, Clone)]
pub enum CommitAction {
    None,
    PendingBuild(PendingBuild),
    QueuedEngineer(u32),
    RalliedBuilding(u32),
    ReloadingHeli { heli_id: u32, pad_id: u32, x: f32, z: f32 },
    DockingVehicle { unit_id: u32, bldg_id: u32, x: f32, z: f32 },
    ArtilleryStrike { x: f32, z: f32 },
    SmokeStrike { x: f32, z: f32 },
    MapPingSent,
    HoldFireOrder { unit_ids: Vec<u32>, enable: bool },
    UnitOrder {
        unit_ids: Vec<u32>,
        kind_tag: u8,
        target_id: u32,
        x: f32,
        z: f32,
    },
}

/// Prioritized command paired with its post-admission state commit.
#[derive(Debug, Clone)]
pub struct PrioritizedCmd {
    pub priority: CommandPriority,
    pub cmd: PlayerCommand,
    pub commit: CommitAction,
}

impl PrioritizedCmd {
    pub fn new(priority: CommandPriority, cmd: PlayerCommand) -> Self {
        let commit = match &cmd {
            PlayerCommand::QueueUnit {
                kind: UnitKind::Engineer,
                ..
            } => CommitAction::QueuedEngineer(0),
            PlayerCommand::SetRally { building_id, .. } => {
                CommitAction::RalliedBuilding(*building_id)
            }
            _ => CommitAction::None,
        };
        Self {
            priority,
            cmd,
            commit,
        }
    }

    pub fn with_commit(
        priority: CommandPriority,
        cmd: PlayerCommand,
        commit: CommitAction,
    ) -> Self {
        Self {
            priority,
            cmd,
            commit,
        }
    }
}

/// Persistent tactical & strategic memory across decision ticks.
#[derive(Debug, Clone, Default)]
pub struct TacticalMemory {
    pub home_pos: Option<(f32, f32)>,
    pub pending_build: Option<PendingBuild>,
    pub build_retry_count: u32,
    pub failed_build_sites: Vec<(f32, f32)>,
    pub rallied_buildings: BTreeSet<u32>,
    pub reloading_helis: BTreeSet<u32>,
    pub remembered_enemy_buildings: Vec<RememberedBuilding>,
    pub contested_civ_buildings: BTreeMap<u32, u32>,
    pub committed_sector: Option<(f32, f32, u32)>,
    pub committed_attackers: BTreeSet<u32>,
    pub wave_state_tick: u32,
    pub regroup_until_tick: u32,
    pub last_unit_order: BTreeMap<u32, IssuedOrder>,
    pub last_eng_queued_tick: Option<u32>,
    pub spotter_id: Option<u32>,
    pub sweeper_2_id: Option<u32>,
    pub observer_id: Option<u32>,
    pub observer_2_id: Option<u32>,
    pub pre_t2_spotter_used: bool,
    pub pre_t2_observer_attempts: u8,
    pub scout_phase: u32,
    pub seen_own_tank_ids: BTreeSet<u32>,
    pub wounded_tank_until: BTreeMap<u32, u32>,
    pub lof_sidestep_until: BTreeMap<u32, u32>,
    pub docking_vehicles: BTreeMap<u32, (u32, u32)>,
    pub field_medic_id: Option<u32>,
    pub last_artillery_strike: Option<(f32, f32, u32)>,
    pub last_smoke_strike: Option<(f32, f32, u32)>,
    pub last_ping_tick: Option<u32>,
    pub last_hold_fire_order: BTreeMap<u32, (bool, u32)>,
    pub prev_own_eng_pos: BTreeMap<u32, (f32, f32)>,
    pub engineer_death_zones: Vec<(f32, f32, u32)>,
    pub prev_own_hp: BTreeMap<u32, f32>,
    pub saving_second_factory: bool,
    pub saving_second_factory_since: u32,
    pub second_factory_cooldown_until: u32,
    pub spotter_flank_sign: i8,
    pub admitted_cmd_ticks: VecDeque<u32>,

    // --- FoW-derived Enemy Strategic Intelligence ---
    pub enemy_rush_detected: bool,
    pub enemy_rush_advancing: bool,
    pub last_rush_advance_tick: Option<u32>,
    pub blunted_enemy_rush: bool,
    pub peak_pre_t2_enemy_inf: usize,
    pub seen_enemy_inf_ticks: BTreeMap<u32, u32>,
    pub seen_enemy_eng_ticks: BTreeMap<u32, u32>,
    pub seen_enemy_t2_bldg: bool,
    pub last_seen_enemy_air_tick: Option<u32>,
    pub peak_enemy_air_seen: usize,
    pub recent_enemy_inf: usize,
    pub recent_enemy_tanks: usize,
    pub recent_enemy_helis: usize,
    pub last_intel_decay_tick: u32,
}

impl TacticalMemory {
    #[inline]
    pub fn distinct_enemy_inf_recent(&self) -> usize {
        self.seen_enemy_inf_ticks.len()
    }

    #[inline]
    pub fn has_pending_engineer(&self, tick: u32) -> bool {
        // Engineer training time is 6.0s (120 ticks at 20 Hz)
        self.last_eng_queued_tick
            .is_some_and(|t| tick.saturating_sub(t) < 126)
    }

    #[inline]
    pub fn enemy_has_active_air(&self, tick: u32) -> bool {
        let seen_heli_recently = self
            .last_seen_enemy_air_tick
            .is_some_and(|t| tick.saturating_sub(t) <= 960);
        let known_helipad = self
            .remembered_enemy_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Helipad);
        seen_heli_recently || known_helipad
    }

    pub fn home(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        self.home_pos
            .unwrap_or((obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5))
    }

    /// Safe retreat coordinate tucked slightly behind our rear-most production building.
    pub fn safe_rear_point(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        let (hx, hz) = self.home(obs);
        let mcx = obs.map_width as f32 * 0.5;
        let mcz = obs.map_height as f32 * 0.5;
        let away_x = hx - mcx;
        let away_z = hz - mcz;
        let d = (away_x * away_x + away_z * away_z).sqrt().max(1.0);
        let rx = (hx + (away_x / d) * 7.5).clamp(6.0, obs.map_width as f32 - 6.0);
        let rz = (hz + (away_z / d) * 7.5).clamp(6.0, obs.map_height as f32 - 6.0);
        obs.find_nearest_fair_passable(UnitKind::Engineer, rx, rz, 8)
    }

    /// Forward staging point toward map center from home base.
    pub fn staging_point(&self, obs: &BotObservation<'_>, staging_dist: f32) -> (f32, f32) {
        let (hx, hz) = self.home(obs);
        let cx = obs.map_width as f32 * 0.5;
        let cz = obs.map_height as f32 * 0.5;
        let dx = cx - hx;
        let dz = cz - hz;
        let d = (dx * dx + dz * dz).sqrt().max(1.0);
        let sx = (hx + (dx / d) * staging_dist).clamp(8.0, obs.map_width as f32 - 8.0);
        let sz = (hz + (dz / d) * staging_dist).clamp(8.0, obs.map_height as f32 - 8.0);
        obs.find_nearest_fair_passable(UnitKind::Tank, sx, sz, 10)
    }

    #[inline]
    pub fn is_attacker(&self, unit_id: u32) -> bool {
        self.committed_attackers.contains(&unit_id)
    }

    pub fn needs_move_order(
        &self,
        unit: &ObservedUnit,
        tx: f32,
        tz: f32,
        now: u32,
        min_cd: u32,
        tol: f32,
    ) -> bool {
        if dist_sq(unit.x, unit.z, tx, tz) <= (tol * 0.72).powi(2) && !unit.is_moving() {
            return false;
        }
        if let Some(prev) = self.last_unit_order.get(&unit.id) {
            let dt = now.saturating_sub(prev.tick);
            if dt < min_cd {
                return false;
            }
            if prev.kind_tag == ORDER_MOVE && dist_sq(prev.x, prev.z, tx, tz) <= tol * tol {
                if (unit.is_busy || unit.is_moving()) && dt < 320 {
                    return false;
                }
                // Unit already arrived at its FormationMove line slot for `(tx, tz)` — never re-spam!
                if !unit.is_moving()
                    && dist_sq(prev.x, prev.z, tx, tz) <= (tol * 0.85).powi(2)
                    && dt < 240
                {
                    return false;
                }
            }
        }
        true
    }

    pub fn needs_attack_order(
        &self,
        unit: &ObservedUnit,
        target_id: u32,
        now: u32,
        min_cd: u32,
    ) -> bool {
        if let Some(prev) = self.last_unit_order.get(&unit.id) {
            let dt = now.saturating_sub(prev.tick);
            if dt < min_cd {
                return false;
            }
            if prev.kind_tag == ORDER_ATTACK
                && prev.target_id == target_id
                && (unit.is_busy || unit.is_shooting() || unit.is_fortified())
                && dt < 320
            {
                return false;
            }
        }
        true
    }

    pub fn needs_work_order(
        &self,
        unit: &ObservedUnit,
        target_id: u32,
        now: u32,
        min_cd: u32,
    ) -> bool {
        if let Some(prev) = self.last_unit_order.get(&unit.id) {
            let dt = now.saturating_sub(prev.tick);
            if dt < min_cd {
                return false;
            }
            if prev.kind_tag == ORDER_WORK
                && prev.target_id == target_id
                && (unit.is_busy || unit.is_working())
                && dt < 360
            {
                return false;
            }
        }
        true
    }

    pub fn needs_fortify_order(&self, unit: &ObservedUnit, enable: bool, now: u32) -> bool {
        if let Some(prev) = self.last_unit_order.get(&unit.id) {
            if prev.kind_tag == ORDER_FORTIFY
                && prev.target_id == u32::from(enable)
                && now.saturating_sub(prev.tick) < 36
            {
                return false;
            }
        }
        true
    }

    pub fn needs_hold_fire_order(&self, unit: &ObservedUnit, enable: bool, now: u32) -> bool {
        if unit.is_hold_fire() == enable {
            return false;
        }
        if let Some(&(prev_en, prev_t)) = self.last_hold_fire_order.get(&unit.id) {
            if prev_en == enable && now.saturating_sub(prev_t) < 30 {
                return false;
            }
        }
        true
    }

    /// Commits state ONLY for commands admitted through `ApmLimiter`.
    pub fn apply_commit(&mut self, tick: u32, commit: CommitAction) {
        match commit {
            CommitAction::None => {}
            CommitAction::PendingBuild(mut pb) => {
                pb.issued_tick = tick;
                self.pending_build = Some(pb);
                self.last_unit_order.insert(
                    pb.engineer_id,
                    IssuedOrder {
                        tick,
                        kind_tag: ORDER_WORK,
                        target_id: 0,
                        x: pb.x,
                        z: pb.z,
                    },
                );
            }
            CommitAction::QueuedEngineer(_) => {
                self.last_eng_queued_tick = Some(tick);
            }
            CommitAction::RalliedBuilding(bid) => {
                self.rallied_buildings.insert(bid);
            }
            CommitAction::ReloadingHeli {
                heli_id,
                pad_id,
                x,
                z,
            } => {
                self.reloading_helis.insert(heli_id);
                self.last_unit_order.insert(
                    heli_id,
                    IssuedOrder {
                        tick,
                        kind_tag: ORDER_RELOAD,
                        target_id: pad_id,
                        x,
                        z,
                    },
                );
            }
            CommitAction::DockingVehicle {
                unit_id,
                bldg_id,
                x,
                z,
            } => {
                self.docking_vehicles.insert(unit_id, (bldg_id, tick));
                self.last_unit_order.insert(
                    unit_id,
                    IssuedOrder {
                        tick,
                        kind_tag: ORDER_DOCK,
                        target_id: bldg_id,
                        x,
                        z,
                    },
                );
            }
            CommitAction::ArtilleryStrike { x, z } => {
                self.last_artillery_strike = Some((x, z, tick));
            }
            CommitAction::SmokeStrike { x, z } => {
                self.last_smoke_strike = Some((x, z, tick));
            }
            CommitAction::MapPingSent => {
                self.last_ping_tick = Some(tick);
            }
            CommitAction::HoldFireOrder { unit_ids, enable } => {
                for uid in unit_ids {
                    self.last_hold_fire_order.insert(uid, (enable, tick));
                }
            }
            CommitAction::UnitOrder {
                unit_ids,
                kind_tag,
                target_id,
                x,
                z,
            } => {
                for uid in unit_ids {
                    self.last_unit_order.insert(
                        uid,
                        IssuedOrder {
                            tick,
                            kind_tag,
                            target_id,
                            x,
                            z,
                        },
                    );
                }
            }
        }
    }

    /// Refreshes FoW intelligence, prunes destroyed units/structures, and runs Lanchester wave/regroup logic.
    pub fn refresh(&mut self, obs: &BotObservation<'_>, genome: &BotGenome, params: &Params) {
        // 1. Anchor home_pos to our primary Barracks/building, or starting/respawned Engineer, or ally base
        if let Some(b) = obs
            .my_buildings
            .iter()
            .find(|b| b.kind == BuildingKind::Barracks)
            .or_else(|| obs.my_buildings.first())
        {
            if self.home_pos.is_none() || obs.my_buildings.len() == 1 {
                self.home_pos = Some((b.x, b.z));
            }
        } else if let Some(eng) = obs.my_units.iter().find(|u| u.kind == UnitKind::Engineer) {
            if obs.my_buildings.is_empty() || self.home_pos.is_none() {
                self.home_pos = Some((eng.x, eng.z));
            }
        } else if let Some(ally_b) = obs.ally_buildings.first() {
            if self.home_pos.is_none() {
                self.home_pos = Some((ally_b.x, ally_b.z));
            }
        }

        // 2. Clear pending_build once foundation spawns, Engineer goes idle (failed order!), or dies
        if let Some(pb) = self.pending_build {
            let eng = obs.my_units.iter().find(|u| u.id == pb.engineer_id);
            let foundation_spawned = obs.my_buildings.iter().any(|b| {
                b.kind == pb.kind && dist_sq(b.x, b.z, pb.x, pb.z) < 9.0 * 9.0
            });
            let idle_failed = obs.tick.saturating_sub(pb.issued_tick) > 10
                && eng.is_some_and(|e| !e.is_busy && !e.is_working());
            // Allow distant Derrick Engineers full travel time (up to 680t = 34s) while failing fast (110t)
            // if the Engineer has already arrived within 6.5 tiles and still cannot spawn the foundation!
            let dt_build = obs.tick.saturating_sub(pb.issued_tick);
            let stuck_at_site = dt_build > 110
                && eng.is_some_and(|e| dist_sq(e.x, e.z, pb.x, pb.z) < 6.5 * 6.5);
            let timed_out = dt_build > 680 || stuck_at_site;
            let site_blocked = !super::planner::is_valid_build_site_relaxed(obs, pb.kind, pb.x, pb.z);
            if foundation_spawned {
                self.pending_build = None;
                self.build_retry_count = 0;
                self.failed_build_sites.clear();
            } else if eng.is_none() || idle_failed || timed_out || site_blocked {
                if idle_failed || timed_out || site_blocked {
                    if self.failed_build_sites.len() >= 32 {
                        self.failed_build_sites.remove(0);
                    }
                    self.failed_build_sites.push((pb.x, pb.z));
                }
                self.pending_build = None;
                self.build_retry_count = self.build_retry_count.wrapping_add(1);
            }
        }

        // 3. Prune reloading/docking vehicles once full or dead, and prune dead unit orders
        self.reloading_helis.retain(|&hid| {
            obs.my_units
                .iter()
                .find(|u| u.id == hid)
                .is_some_and(|u| {
                    u.is_docked() || u.rocket_count < defaults().helicopter.max_rockets || u.hp < u.max_hp * 0.96
                })
        });
        self.docking_vehicles.retain(|&uid, &mut (bid, issued_t)| {
            let bldg_alive = obs
                .my_buildings
                .iter()
                .any(|b| b.id == bid && b.is_complete() && b.hp > b.max_hp * 0.42);
            obs.my_units
                .iter()
                .find(|u| u.id == uid)
                .is_some_and(|u| {
                    bldg_alive
                        && (u.is_docked()
                            || (u.hp < u.max_hp * 0.99 && obs.tick.saturating_sub(issued_t) < 340))
                })
        });
        if let Some(mid) = self.field_medic_id {
            if !obs
                .my_units
                .iter()
                .any(|u| u.id == mid && u.kind == UnitKind::Engineer)
            {
                self.field_medic_id = None;
            }
        }
        if self
            .last_artillery_strike
            .is_some_and(|(_, _, t)| obs.tick.saturating_sub(t) > 350)
        {
            self.last_artillery_strike = None;
        }

        let alive_ids: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        // Record FoW-fair Engineer ambush/death zones so unescorted Engineers NEVER walk into a
        // shrouded killzone in a conveyor belt!
        for (&eid, &(ex, ez)) in &self.prev_own_eng_pos {
            if !alive_ids.contains(&eid) {
                if self.engineer_death_zones.len() >= 16 {
                    self.engineer_death_zones.remove(0);
                }
                self.engineer_death_zones.push((ex, ez, obs.tick));
            }
        }
        self.prev_own_eng_pos.clear();
        for u in &obs.my_units {
            if u.kind == UnitKind::Tank {
                self.seen_own_tank_ids.insert(u.id);
            } else if u.kind == UnitKind::Engineer {
                self.prev_own_eng_pos.insert(u.id, (u.x, u.z));
            }
        }
        self.engineer_death_zones
            .retain(|&(_, _, dt)| obs.tick.saturating_sub(dt) <= 1400);
        if obs.tick.is_multiple_of(64) {
            self.last_unit_order.retain(|id, _| alive_ids.contains(id));
            self.last_hold_fire_order.retain(|id, _| alive_ids.contains(id));
            self.wounded_tank_until
                .retain(|id, until| alive_ids.contains(id) && obs.tick < *until);
            self.lof_sidestep_until
                .retain(|id, until| alive_ids.contains(id) && obs.tick < *until);
            self.prev_own_hp.retain(|id, _| alive_ids.contains(id));
        }
        for slot in [
            &mut self.spotter_id,
            &mut self.sweeper_2_id,
            &mut self.observer_id,
            &mut self.observer_2_id,
        ] {
            if let Some(sid) = *slot {
                let valid = obs.my_units.iter().any(|u| {
                    u.id == sid
                        && u.kind == UnitKind::Infantry
                        && !u.is_garrisoned()
                        && !u.is_fortified()
                });
                if !valid {
                    *slot = None;
                }
            }
        }
        // Recall enemy-base observers once enemy T2 is seen, or past `130s` (`165s` on `320x320` river maps
        // where `observer_id` needs ~85s travel time to reach the enemy base!) if no rush was seen, or past `205s`!
        let obs_no_rush_cutoff = if obs.map_width.max(obs.map_height) >= 300 {
            3300
        } else {
            2600
        };
        if self.seen_enemy_t2_bldg
            || (obs.tick >= obs_no_rush_cutoff && !self.enemy_rush_detected)
            || obs.tick >= 4100
        {
            self.observer_id = None;
            self.observer_2_id = None;
        }

        // 4. Update remembered enemy production buildings (with exact BuildingKind & HP ratio!)
        for eb in &obs.enemy_buildings {
            if !eb.kind.is_production() {
                continue;
            }
            let hp_r = (eb.hp / eb.max_hp.max(1.0)).clamp(0.0, 1.0);
            if let Some(existing) = self
                .remembered_enemy_buildings
                .iter_mut()
                .find(|r| r.id == eb.id || dist_sq(r.x, r.z, eb.x, eb.z) < 7.5 * 7.5)
            {
                existing.id = eb.id;
                existing.kind = eb.kind;
                existing.x = eb.x;
                existing.z = eb.z;
                existing.last_hp_ratio = hp_r;
                existing.last_seen_tick = obs.tick;
            } else {
                self.remembered_enemy_buildings.push(RememberedBuilding {
                    id: eb.id,
                    kind: eb.kind,
                    x: eb.x,
                    z: eb.z,
                    last_hp_ratio: hp_r,
                    last_seen_tick: obs.tick,
                });
            }
            if eb.kind == BuildingKind::Helipad {
                self.last_seen_enemy_air_tick = Some(obs.tick);
                self.peak_enemy_air_seen = self.peak_enemy_air_seen.max(1);
            }
        }
        self.remembered_enemy_buildings.retain(|r| {
            if obs.fow_at(r.x, r.z) != FowState::Visible {
                return true;
            }
            obs.enemy_buildings
                .iter()
                .any(|eb| eb.kind.is_production() && dist_sq(eb.x, eb.z, r.x, r.z) < 8.5 * 8.5)
        });

        // 5. Update rolling enemy force intelligence (100% FoW-only, map-scale invariant!)
        let (hx, hz) = self.home(obs);
        let sym_ox = (obs.map_width as f32 - hx).clamp(16.0, obs.map_width as f32 - 16.0);
        let sym_oz = (obs.map_height as f32 - hz).clamp(16.0, obs.map_height as f32 - 16.0);
        let (ox, oz) = obs
            .enemy_buildings
            .iter()
            .find(|b| b.kind.is_production())
            .map(|b| (b.x, b.z))
            .or_else(|| self.remembered_enemy_buildings.first().map(|b| (b.x, b.z)))
            .unwrap_or((sym_ox, sym_oz));
        let base_sep = dist_sq(hx, hz, ox, oz).sqrt().max(80.0);
        let close_rush_r2 = (base_sep * 0.40).clamp(42.0, 72.0).powi(2);
        let mut vis_inf = 0usize;
        let mut vis_tanks = 0usize;
        let mut vis_helis = 0usize;
        let mut close_rushers_74 = 0usize;
        let mut crossed_midfield_inf = 0usize;
        for e in &obs.enemy_units {
            match e.kind {
                UnitKind::Infantry => {
                    vis_inf += 1;
                    self.seen_enemy_inf_ticks.insert(e.id, obs.tick);
                    let dh2 = dist_sq(e.x, e.z, hx, hz);
                    let do2 = dist_sq(e.x, e.z, ox, oz);
                    if dh2 < close_rush_r2 && dh2 < do2 * 0.78 {
                        close_rushers_74 += 1;
                    }
                    if dh2 < do2 * 0.72 {
                        crossed_midfield_inf += 1;
                    }
                }
                UnitKind::Tank => {
                    vis_tanks += 1;
                }
                UnitKind::Helicopter => {
                    vis_helis += 1;
                }
                UnitKind::Engineer => {
                    self.seen_enemy_eng_ticks.insert(e.id, obs.tick);
                }
            }
        }
        self.seen_enemy_inf_ticks
            .retain(|_, seen_t| obs.tick.saturating_sub(*seen_t) <= 560);
        self.seen_enemy_eng_ticks
            .retain(|_, seen_t| obs.tick.saturating_sub(*seen_t) <= 720);
        if obs
            .enemy_buildings
            .iter()
            .any(|b| matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad))
            || vis_tanks > 0
            || vis_helis > 0
        {
            self.seen_enemy_t2_bldg = true;
        }
        if vis_helis > 0 {
            self.last_seen_enemy_air_tick = Some(obs.tick);
            self.peak_enemy_air_seen = self.peak_enemy_air_seen.max(vis_helis);
        }
        // Gentle decay every 160 ticks (8s) so recent enemy counts stay accurate without stalling forever
        if obs.tick.saturating_sub(self.last_intel_decay_tick) >= 160 {
            self.last_intel_decay_tick = obs.tick;
            self.recent_enemy_inf = self.recent_enemy_inf.saturating_sub(1);
            self.recent_enemy_tanks = self.recent_enemy_tanks.saturating_sub(1);
            self.recent_enemy_helis = self.recent_enemy_helis.saturating_sub(1);
            if vis_helis < self.peak_enemy_air_seen
                && obs.tick.saturating_sub(self.last_seen_enemy_air_tick.unwrap_or(0)) >= 320
            {
                self.peak_enemy_air_seen = self.peak_enemy_air_seen.saturating_sub(1).max(vis_helis);
            }
        }
        let distinct_inf_recent = self.seen_enemy_inf_ticks.len();
        self.recent_enemy_inf = self.recent_enemy_inf.max(vis_inf).max(distinct_inf_recent);
        self.recent_enemy_tanks = self.recent_enemy_tanks.max(vis_tanks);
        self.recent_enemy_helis = self.recent_enemy_helis.max(vis_helis);

        let has_t2 = obs.my_buildings.iter().any(|b| {
            matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad) && b.is_complete()
        });
        if !has_t2 {
            self.peak_pre_t2_enemy_inf = self
                .peak_pre_t2_enemy_inf
                .max(vis_inf)
                .max(distinct_inf_recent);
        }
        if self.seen_enemy_t2_bldg {
            self.blunted_enemy_rush = false;
            self.enemy_rush_detected = false;
            self.enemy_rush_advancing = false;
        } else if !has_t2 {
            // Two-stage Rush Intelligence (scaled by team size so 2v2 opponents building 4-5 normal
            // home guards + 1-2 Derrick scouts each NEVER false-trigger a 14-Infantry Factory delay!):
            let has_teammate = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
            let team_mult = if has_teammate { 2 } else { 1 };
            let probe_cutoff = if obs.map_width.max(obs.map_height) >= 300 {
                3800
            } else {
                3200
            };
            let early_mass_inf = (distinct_inf_recent >= 8 * team_mult && obs.tick <= 1900)
                || vis_inf >= 9 * team_mult + 1;
            let real_rush_mass = distinct_inf_recent >= 6 * team_mult
                || vis_inf >= 5 * team_mult
                || close_rushers_74 >= 4 * team_mult;
            let early_outbound_probe = obs.tick <= probe_cutoff
                && real_rush_mass
                && (crossed_midfield_inf >= 3 * team_mult + 1
                    || close_rushers_74 >= 2 * team_mult + 1);
            let advancing_now = real_rush_mass
                && (crossed_midfield_inf >= 4 * team_mult
                    || close_rushers_74 >= 3 * team_mult);
            if advancing_now {
                self.last_rush_advance_tick = Some(obs.tick);
                self.enemy_rush_advancing = true;
                self.enemy_rush_detected = true;
                self.blunted_enemy_rush = true;
            } else if self
                .last_rush_advance_tick
                .is_none_or(|t| obs.tick.saturating_sub(t) > 220)
            {
                self.enemy_rush_advancing = false;
            }
            if distinct_inf_recent >= 10 * team_mult + 1 || early_mass_inf || early_outbound_probe {
                self.enemy_rush_detected = true;
                self.blunted_enemy_rush = true;
            }
        } else {
            self.enemy_rush_detected = false;
            self.enemy_rush_advancing = false;
        }

        // 5a. Latch 2nd-Factory expansion once we establish a solid 5-7+ Tank core with strong Derrick
        //     income & armor advantage (breaking the single-Factory $400 drain deadlock on 2-3+ Derricks!).
        let own_factories_total = obs
            .my_buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::Factory)
            .count()
            + usize::from(self.pending_build.is_some_and(|pb| pb.kind == BuildingKind::Factory));
        let own_complete_factories = obs
            .my_buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::Factory && b.is_complete())
            .count();
        let my_tanks_now = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank)
            .count();
        let owned_derricks_now = obs
            .oil_derricks
            .iter()
            .filter(|d| d.team == obs.team_id)
            .count();
        let base_under_siege = obs.my_buildings.iter().any(|b| {
            b.kind.is_production()
                && ((b.is_complete() && b.hp < b.max_hp * 0.75)
                    || obs
                        .enemy_units
                        .iter()
                        .any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, b.x, b.z) < 42.0 * 42.0))
        });
        let enemy_air_unanswered = self.enemy_has_active_air(obs.tick)
            && !obs
                .my_buildings
                .iter()
                .any(|b| b.kind == BuildingKind::Helipad);
        let can_fit_second_factory = if self.saving_second_factory && obs.economy.credits >= 2050.0 {
            let eng_pos = obs
                .my_units
                .iter()
                .find(|u| u.kind == UnitKind::Engineer)
                .map(|u| (u.x, u.z));
            find_build_site_with_fallback(
                obs,
                BuildingKind::Factory,
                hx,
                hz,
                eng_pos,
                obs.player_id,
                self.build_retry_count,
                &self.failed_build_sites,
            )
            .is_some()
        } else {
            true
        };
        let second_fac_timed_out = self.saving_second_factory
            && obs.tick.saturating_sub(self.saving_second_factory_since) > 1000;
        if own_factories_total >= 2
            || own_complete_factories == 0
            || base_under_siege
            || enemy_air_unanswered
            || my_tanks_now < 3
            || !can_fit_second_factory
            || second_fac_timed_out
        {
            if self.saving_second_factory && (second_fac_timed_out || !can_fit_second_factory) {
                self.second_factory_cooldown_until = obs.tick + 600;
            }
            self.saving_second_factory = false;
        } else if !self.saving_second_factory && obs.tick >= self.second_factory_cooldown_until {
            let has_teammate = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
            let ally_factories = obs
                .ally_buildings
                .iter()
                .filter(|b| b.kind == BuildingKind::Factory)
                .count();
            // Never freeze Factory #1 on 1 single Derrick (`12-13 cr/s` vs `33.3 cr/s` single-Factory capacity)
            // unless we already floated >= 1,400 cr naturally!
            let strong_3_derrick_lead = owned_derricks_now >= 3
                && my_tanks_now >= params.second_factory_tanks
                && my_tanks_now + 1 >= self.recent_enemy_tanks
                && (!has_teammate || ally_factories < 2 || obs.economy.credits >= 800.0);
            let commanding_2_derrick_lead = owned_derricks_now >= 2
                && my_tanks_now >= params.second_factory_tanks + 1
                && my_tanks_now >= self.recent_enemy_tanks + 2
                && obs.economy.credits >= if has_teammate { 750.0 } else { 550.0 }
                && (!has_teammate || ally_factories < 2);
            let rich_float =
                obs.economy.credits >= 1350.0 && my_tanks_now >= params.second_factory_tanks.saturating_sub(1);
            if strong_3_derrick_lead || commanding_2_derrick_lead || rich_float {
                self.saving_second_factory = true;
                self.saving_second_factory_since = obs.tick;
            }
        }

        // 5b. Track contested / enemy-garrisoned civilian buildings (100% FoW-fair!):
        //     Detect hidden enemy garrisons when a friendly unit takes sudden unexplained Bazooka/Rifle
        //     damage (OR multi-Bazooka burst damage exceeding what actively-shooting visible enemy Tanks
        //     can deal!) within 29.5 tiles of a non-friendly Civilian Building!
        for u in &obs.my_units {
            if let Some(&old_hp) = self.prev_own_hp.get(&u.id) {
                let dmg = old_hp - u.hp;
                if dmg >= 18.0 {
                    let shooting_enemy_tanks = obs
                        .enemy_units
                        .iter()
                        .filter(|e| {
                            e.kind == UnitKind::Tank
                                && !u.kind.is_air()
                                && e.is_shooting()
                                && dist_sq(u.x, u.z, e.x, e.z) <= 55.0 * 55.0
                        })
                        .count();
                    let visible_other_explains = obs.enemy_units.iter().any(|e| match e.kind {
                        UnitKind::Tank => false,
                        UnitKind::Helicopter => {
                            (e.rocket_count > 0 || !u.kind.is_air())
                                && dist_sq(u.x, u.z, e.x, e.z) <= 23.0 * 23.0
                        }
                        UnitKind::Infantry => {
                            if matches!(u.kind, UnitKind::Tank | UnitKind::Helicopter) {
                                !e.is_moving() && dist_sq(u.x, u.z, e.x, e.z) <= 29.0 * 29.0
                            } else {
                                dist_sq(u.x, u.z, e.x, e.z) <= 17.5 * 17.5
                            }
                        }
                        UnitKind::Engineer => false,
                    });
                    let max_tank_burst = (shooting_enemy_tanks as f32) * 105.0;
                    // Avoid tagging 10 empty city blocks on UrbanDesert when a shrouded enemy Tank
                    // (54t cannon!) shells our front armor from unrevealed fog!
                    let likely_shrouded_tank_hit = self.recent_enemy_tanks >= 1
                        && !u.kind.is_air()
                        && dmg >= 52.0
                        && shooting_enemy_tanks == 0;
                    let unexplained_bunker_fire = !likely_shrouded_tank_hit
                        && !visible_other_explains
                        && (shooting_enemy_tanks == 0 || dmg > max_tank_burst + 15.0);
                    if unexplained_bunker_fire {
                        if let Some(closest_civ) = obs
                            .civilian_buildings
                            .iter()
                            .filter(|civ| {
                                let civ_extra =
                                    ((civ.footprint_x.max(civ.footprint_z) as f32) - 3.0).max(0.0) * 0.5;
                                let max_r = 28.8 + civ_extra;
                                civ.team != obs.team_id
                                    && civ.hp > civ.max_hp * 0.25
                                    && dist_sq(u.x, u.z, civ.x, civ.z) <= max_r * max_r
                            })
                            .min_by(|a, b| {
                                dist_sq(u.x, u.z, a.x, a.z).total_cmp(&dist_sq(u.x, u.z, b.x, b.z))
                            })
                        {
                            self.contested_civ_buildings.insert(closest_civ.id, obs.tick);
                        }
                    }
                }
            }
            self.prev_own_hp.insert(u.id, u.hp);
        }
        for e in &obs.enemy_units {
            if e.is_garrisoned() {
                if let Some(civ) = obs.civilian_buildings.iter().find(|c| {
                    let enter_r = (c.footprint_x.max(c.footprint_z) as f32) * 0.5 + 3.0;
                    c.team != obs.team_id && dist_sq(e.x, e.z, c.x, c.z) < enter_r * enter_r
                }) {
                    self.contested_civ_buildings.insert(civ.id, obs.tick);
                }
            }
        }
        for c in &obs.civilian_buildings {
            if c.team != obs.team_id
                && c.hp < c.max_hp * 0.92
                && c.hp > c.max_hp * 0.25
                && obs.fow_at(c.x, c.z) == FowState::Visible
            {
                self.contested_civ_buildings.insert(c.id, obs.tick);
            }
        }
        self.contested_civ_buildings.retain(|&cid, seen_tick| {
            obs.tick.saturating_sub(*seen_tick) <= 260
                && obs
                    .civilian_buildings
                    .iter()
                    .any(|c| c.id == cid && c.team != obs.team_id && c.hp > c.max_hp * 0.25)
        });

        // 6. Advance committed exploration sector once scouted & clear
        if let Some((sx, sz, set_tick)) = self.committed_sector {
            let cleared = obs.fow_at(sx, sz) == FowState::Visible
                && !obs
                    .enemy_buildings
                    .iter()
                    .any(|eb| eb.kind.is_production() && dist_sq(eb.x, eb.z, sx, sz) < 28.0 * 28.0)
                && !obs
                    .enemy_units
                    .iter()
                    .any(|eu| dist_sq(eu.x, eu.z, sx, sz) < 24.0 * 24.0);
            let timed_out = obs.tick.saturating_sub(set_tick) > 420;
            if cleared || timed_out {
                self.committed_sector = None;
                self.scout_phase = self.scout_phase.wrapping_add(1);
            }
        }
        if self.committed_sector.is_none() {
            let (nx, nz) = pick_exploration_target(
                obs,
                hx,
                hz,
                &self.remembered_enemy_buildings,
                self.scout_phase,
                false,
            );
            self.committed_sector = Some((nx, nz, obs.tick));
        }

        // 7. Lanchester-Aware Wave Release & Tactical Regroup Controller
        self.committed_attackers.retain(|id| alive_ids.contains(id));

        // 7a. Tactical Regroup Check (anchored to our MAIN forward attacking cluster `> 62t` from home
        //     so neither newly spawned reinforcements at home NOR a 2-Tank bridge flanker misrepresents
        //     our main Vanguard spearhead!):
        if !self.committed_attackers.is_empty() {
            let forward_candidates: Vec<&ObservedUnit> = obs
                .my_units
                .iter()
                .filter(|u| {
                    !u.is_docked()
                        && u.kind != UnitKind::Engineer
                        && self.committed_attackers.contains(&u.id)
                        && dist_sq(u.x, u.z, hx, hz) > 62.0 * 62.0
                })
                .collect();
            let lead_unit = forward_candidates
                .iter()
                .copied()
                .max_by(|a, b| {
                    let cluster_score = |c: &ObservedUnit| -> f32 {
                        let neighbors: f32 = forward_candidates
                            .iter()
                            .filter(|o| dist_sq(o.x, o.z, c.x, c.z) <= 36.0 * 36.0)
                            .map(|o| if o.kind == UnitKind::Tank { 4.0 } else { 1.0 })
                            .sum();
                        neighbors * 100.0 + dist_sq(c.x, c.z, hx, hz).sqrt() * 0.1
                    };
                    cluster_score(a).total_cmp(&cluster_score(b))
                });

            let mut forward_my_power = 0.0_f32;
            let mut forward_cx = 0.0_f32;
            let mut forward_cz = 0.0_f32;
            let mut forward_cnt = 0usize;
            let mut forward_my_tanks = 0usize;

            if let Some(lead) = lead_unit {
                for u in &obs.my_units {
                    if !u.is_docked()
                        && self.committed_attackers.contains(&u.id)
                        && dist_sq(u.x, u.z, lead.x, lead.z) <= 44.0 * 44.0
                    {
                        let hp_w = (u.hp / u.max_hp.max(1.0)).clamp(0.25, 1.0);
                        let w = match u.kind {
                            UnitKind::Tank => {
                                forward_my_tanks += 1;
                                4.2 * hp_w
                            }
                            UnitKind::Helicopter if u.rocket_count > 0 => 4.0 * hp_w,
                            UnitKind::Helicopter => 1.8 * hp_w,
                            UnitKind::Infantry => 1.0 * hp_w,
                            UnitKind::Engineer => 0.0,
                        };
                        if w > 0.0 {
                            forward_my_power += w;
                            forward_cx += u.x;
                            forward_cz += u.z;
                            forward_cnt += 1;
                        }
                    }
                }
            }

            if forward_cnt > 0 {
                forward_cx /= forward_cnt as f32;
                forward_cz /= forward_cnt as f32;

                // Include nearby pushing teammates (`<= 48t` covers `+-7.5t` 2v2 wing concaves!)
                for a in &obs.ally_units {
                    if !a.is_docked() && dist_sq(a.x, a.z, forward_cx, forward_cz) < 48.0 * 48.0 {
                        let hp_w = (a.hp / a.max_hp.max(1.0)).clamp(0.25, 1.0);
                        forward_my_power += match a.kind {
                            UnitKind::Tank => {
                                forward_my_tanks += 1;
                                4.2 * hp_w
                            }
                            UnitKind::Helicopter if a.rocket_count > 0 => 3.8 * hp_w,
                            UnitKind::Infantry => 1.0 * hp_w,
                            _ => 0.0,
                        };
                    }
                }

                let mut local_enemy_power = 0.0_f32;
                let mut local_enemy_tanks = 0usize;
                for e in &obs.enemy_units {
                    let d2 = dist_sq(e.x, e.z, forward_cx, forward_cz);
                    if d2 < 46.0 * 46.0 {
                        let hp_w = (e.hp / e.max_hp.max(1.0)).clamp(0.3, 1.0);
                        match e.kind {
                            UnitKind::Tank => {
                                local_enemy_tanks += 1;
                                local_enemy_power += 4.2 * hp_w;
                            }
                            UnitKind::Helicopter if e.rocket_count > 0 && d2 < 32.0 * 32.0 => {
                                local_enemy_power += 3.8 * hp_w;
                            }
                            UnitKind::Helicopter if d2 < 32.0 * 32.0 => {
                                local_enemy_power += 1.8 * hp_w;
                            }
                            UnitKind::Infantry if d2 < 31.0 * 31.0 => {
                                // Round 7 Stalemate Fix: Enemy Fortified Infantry only have 28.0t Bazookas!
                                // If they are > 28.5t from ALL our forward Tanks, our 54.0t Tanks outrange them
                                // completely — never treat outranged defenders as Tank-killing power!
                                let in_bazooka_of_our_tank = obs.my_units.iter().any(|t| {
                                    t.kind == UnitKind::Tank
                                        && self.committed_attackers.contains(&t.id)
                                        && dist_sq(t.x, t.z, e.x, e.z) <= 28.5 * 28.5
                                });
                                let inf_w = if in_bazooka_of_our_tank {
                                    if e.is_fortified() { 1.25 } else { 0.90 }
                                } else {
                                    0.32
                                };
                                local_enemy_power += inf_w * hp_w;
                            }
                            _ => {}
                        }
                    }
                }
                // Defender reinforcement + Factory dock-repair advantage when fighting deep on enemy side
                let has_teammate = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
                let enemy_base_r = if has_teammate { 36.0 } else { 52.0 };
                let in_enemy_base = obs.enemy_buildings.iter().any(|b| {
                    b.kind.is_production()
                        && b.hp > b.max_hp * 0.35
                        && dist_sq(b.x, b.z, forward_cx, forward_cz) < enemy_base_r * enemy_base_r
                });
                let deep_enemy_side =
                    dist_sq(forward_cx, forward_cz, ox, oz) * 1.15 < dist_sq(forward_cx, forward_cz, hx, hz);
                if (in_enemy_base || deep_enemy_side) && local_enemy_power >= 4.2 {
                    local_enemy_power += if !has_teammate && forward_my_tanks <= 5 {
                        3.6
                    } else {
                        2.2
                    };
                }

                // Never abort an active 54t standoff building siege when we clearly lead on armor!
                let min_siege_tanks = if has_teammate { 3 } else { 4 };
                let req_enemy_tanks = if has_teammate {
                    local_enemy_tanks + 1
                } else {
                    local_enemy_tanks + 2
                };
                let safe_standoff_siege = forward_my_tanks >= min_siege_tanks
                    && forward_my_tanks >= req_enemy_tanks
                    && obs.enemy_buildings.iter().any(|b| {
                        b.kind.is_production()
                            && obs.my_units.iter().any(|t| {
                                t.kind == UnitKind::Tank
                                    && self.committed_attackers.contains(&t.id)
                                    && dist_sq(t.x, t.z, b.x, b.z) <= 53.5 * 53.5
                            })
                    });

                let total_team_tanks = obs
                    .my_units
                    .iter()
                    .chain(obs.ally_units.iter())
                    .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
                    .count();
                let commanding_closeout = total_team_tanks >= 7
                    && total_team_tanks >= vis_tanks * 2 + 3
                    && total_team_tanks >= self.recent_enemy_tanks + 3;
                let near_cap =
                    obs.effective_supply_used() * 5 >= (obs.economy.unit_cap as usize) * 4;
                let pull_mult = if commanding_closeout && in_enemy_base {
                    params.retreat_power_ratio.max(1.22)
                } else if in_enemy_base {
                    if has_teammate {
                        (params.retreat_power_ratio * 0.94).max(0.74)
                    } else {
                        (params.retreat_power_ratio * 0.88).max(0.72)
                    }
                } else {
                    params.retreat_power_ratio
                };
                // Also consolidate if our forward spearhead got whittled down to <= 2 Tanks while enemy
                // still fields >= 3 Tanks — stops conveyor-belt solo reinforcement feeding!
                let whittled_spearhead = !near_cap
                    && forward_my_tanks > 0
                    && forward_my_tanks <= 2
                    && (local_enemy_tanks >= 3 || (deep_enemy_side && self.recent_enemy_tanks >= 4));
                if (!near_cap
                    && !safe_standoff_siege
                    && local_enemy_power > forward_my_power * pull_mult
                    && local_enemy_power >= 6.5)
                    || whittled_spearhead
                {
                    // Outgunned at the front! Pull back cleanly to staging to merge with our reserves!
                    self.committed_attackers.clear();
                    self.regroup_until_tick = obs.tick + params.regroup_ticks;
                    self.wave_state_tick = obs.tick;
                }
            }
        }

        // 7b. Evaluate total ready combat force for coordinated wave launch
        //     IMPORTANT: NEVER permanently add defenders to `committed_attackers` just because
        //     our base is under attack (`pick_ground_combat_target` already defends home automatically!).
        if obs.tick < self.regroup_until_tick {
            return;
        }

        let mut reserve_ids: Vec<u32> = Vec::new();
        let mut inf_reserve_ids: Vec<u32> = Vec::new();
        let mut total_inf = 0usize;
        let mut total_tanks = 0usize;
        let mut reserve_tanks = 0usize;
        let mut total_loaded_helis = 0usize;
        let mut total_power = 0usize;
        let mut reserve_power = 0usize;

        for u in &obs.my_units {
            if u.is_garrisoned()
                || u.is_docked()
                || self.docking_vehicles.contains_key(&u.id)
                || Some(u.id) == self.spotter_id
                || Some(u.id) == self.sweeper_2_id
                || Some(u.id) == self.observer_id
                || Some(u.id) == self.observer_2_id
            {
                continue;
            }
            let p = match u.kind {
                UnitKind::Infantry => {
                    total_inf += 1;
                    1
                }
                UnitKind::Tank => {
                    total_tanks += 1;
                    4
                }
                UnitKind::Helicopter if u.rocket_count > 0 => {
                    total_loaded_helis += 1;
                    4
                }
                _ => 0,
            };
            if p == 0 {
                continue;
            }
            total_power += p;
            if !self.committed_attackers.contains(&u.id) {
                if u.kind == UnitKind::Infantry {
                    inf_reserve_ids.push(u.id);
                } else {
                    reserve_ids.push(u.id);
                }
                reserve_power += p;
                if u.kind == UnitKind::Tank {
                    reserve_tanks += 1;
                }
            }
        }

        if reserve_ids.is_empty() && inf_reserve_ids.is_empty() {
            return;
        }

        let near_cap = obs.effective_supply_used() * 4 >= (obs.economy.unit_cap as usize) * 3;
        let small_map = obs.map_width.min(obs.map_height) <= 210;
        let enemy_air = self.enemy_has_active_air(obs.tick);
        let committed_heavy = obs
            .my_units
            .iter()
            .filter(|u| {
                self.committed_attackers.contains(&u.id)
                    && matches!(u.kind, UnitKind::Tank | UnitKind::Helicopter)
            })
            .count();

        let ally_pushing_heavy = obs
            .ally_units
            .iter()
            .filter(|a| {
                matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter)
                    && dist_sq(a.x, a.z, hx, hz) > 72.0 * 72.0
            })
            .count();

        let ally_total_tanks = obs
            .ally_units
            .iter()
            .filter(|a| a.kind == UnitKind::Tank && !a.is_docked())
            .count();
        let commanding_armor_lead = (total_tanks + ally_total_tanks) >= 7
            && (total_tanks + ally_total_tanks) >= vis_tanks * 2 + 3
            && (total_tanks + ally_total_tanks) >= self.recent_enemy_tanks + 3;

        let known_enemy_power =
            self.recent_enemy_tanks * 4 + self.recent_enemy_helis * 4 + self.recent_enemy_inf;

        // Require 3+ Tank / combined-arms critical mass against turtles, heavy infantry camps, or on compact 192x192 maps!
        let turtle_or_heavy_opp = small_map
            || self.recent_enemy_tanks >= 2
            || self.recent_enemy_inf >= 6
            || (obs.tick >= 6200 && self.committed_attackers.is_empty());

        let launch_wave = if !has_t2 {
            // Never throw pre-T2 defenders away in unsupported Infantry attacks before our Factory finishes!
            near_cap && reserve_power >= 8
        } else if enemy_air && self.recent_enemy_tanks == 0 {
            // Against pure Air (0 enemy Tanks): don't wait forever for 3 Tanks!
            // Launch as soon as we have a lethal Rifle SAM squad + Armor/Air punch!
            (total_tanks >= 2 && total_inf >= 7)
                || (total_tanks >= 1 && total_inf >= 9)
                || (total_loaded_helis >= 1 && total_inf >= 7)
                || (total_loaded_helis >= 2 && total_power >= 11)
                || (ally_pushing_heavy >= 2 && total_power >= 6)
                || (committed_heavy >= 1 && inf_reserve_ids.len() >= 3)
                || near_cap
        } else if enemy_air && total_loaded_helis == 0 {
            (total_tanks >= 3 && total_inf >= 7)
                || (ally_pushing_heavy >= 2 && total_tanks >= 2 && total_inf >= 5)
                || (committed_heavy >= 2 && (reserve_tanks >= 1 || inf_reserve_ids.len() >= 3))
                || near_cap
        } else if committed_heavy >= 3 {
            // Batch reinforcements in pairs (`reserve_tanks >= 2`) unless our forward spearhead is
            // already >= 5 heavy units strong or in commanding closeout, preventing solo 1v7 trickle!
            reserve_tanks >= 2
                || ((committed_heavy >= 5 || commanding_armor_lead)
                    && (reserve_tanks >= 1 || reserve_power >= 3))
                || reserve_power >= 8
                || near_cap
        } else if self.blunted_enemy_rush
            && self.recent_enemy_tanks == 0
            && self.recent_enemy_inf < 10
            && obs.tick < 7600
        {
            // Fast 2-Tank + 6-Infantry counter-punish ONLY if the rusher actually lost its Bazooka mass (< 10 Inf)!
            (total_tanks >= 2 && total_inf >= 6) || total_tanks >= 3 || near_cap
        } else if turtle_or_heavy_opp {
            let has_teammate = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
            let compact_1v1_first_wave = small_map && !has_teammate && committed_heavy == 0 && obs.tick < 8000;
            let min_wave_tanks = if compact_1v1_first_wave {
                (params.wave_min_tanks + 1).min(9)
            } else {
                params.wave_min_tanks
            };
            let min_wave_power = min_wave_tanks * 4 + 4;
            ((total_tanks >= min_wave_tanks || (total_tanks >= min_wave_tanks.saturating_sub(1) && total_loaded_helis >= 1))
                && total_power >= known_enemy_power.saturating_add(params.wave_power_lead).max(min_wave_power))
                || total_tanks >= min_wave_tanks + 2
                || (ally_pushing_heavy >= 4 && (total_tanks >= 3 || total_power >= 12))
                || near_cap
        } else {
            let _ = genome;
            // Hold for a cohesive `wave_min_tanks` + combined-arms screen so we never feed 3 Tanks into 6-7!
            let base_wave_power = params.wave_min_tanks * 4 + 4;
            (total_tanks >= params.wave_min_tanks
                && total_power >= known_enemy_power.saturating_add(params.wave_power_lead).max(base_wave_power))
                || total_tanks >= params.wave_min_tanks + 2
                || (total_tanks >= params.wave_min_tanks.saturating_sub(1)
                    && total_loaded_helis >= 1
                    && total_power >= base_wave_power)
                || (ally_pushing_heavy >= 4 && total_tanks >= 3)
                || near_cap
        };

        if launch_wave {
            for id in reserve_ids {
                self.committed_attackers.insert(id);
            }
            // When enemy has active Helicopters, keep 2-3 Rifle Infantry at home base as AA guards
            // and send all remaining Infantry forward with our Tank spearhead!
            let keep_home_aa = if enemy_air && !near_cap {
                let already_home_def = obs
                    .my_units
                    .iter()
                    .filter(|u| {
                        u.kind == UnitKind::Infantry
                            && !self.committed_attackers.contains(&u.id)
                            && !inf_reserve_ids.contains(&u.id)
                    })
                    .count();
                2usize.saturating_sub(already_home_def)
            } else {
                0
            };
            let take_inf = inf_reserve_ids.len().saturating_sub(keep_home_aa);
            for id in inf_reserve_ids.into_iter().take(take_inf) {
                self.committed_attackers.insert(id);
            }
            self.wave_state_tick = obs.tick;
        }
    }
}

/// Engineer micro: survival retreat, priority multi-Engineer combat repair (`238+ HP/s`),
/// fast pre-staged construction, safe high-value scrap reclamation, and perimeter auto-mode.
pub fn micro_engineers(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    focus: TechFocus,
    allow_full_tech: bool,
    genome: &BotGenome,
    out_cmds: &mut Vec<PrioritizedCmd>,
) {
    let engineers: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Engineer)
        .collect();
    if engineers.is_empty() {
        return;
    }

    let (home_x, home_z) = mem.home(obs);
    let opp_x = (obs.map_width as f32 - home_x).clamp(16.0, obs.map_width as f32 - 16.0);
    let opp_z = (obs.map_height as f32 - home_z).clamp(16.0, obs.map_height as f32 - 16.0);
    let has_t2 = obs.my_buildings.iter().any(|b| {
        matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad) && b.is_complete()
    });
    let (safe_x, safe_z) = mem.safe_rear_point(obs);
    let mut assigned: BTreeSet<u32> = BTreeSet::new();
    let mut claimed_scrap: BTreeSet<u32> = BTreeSet::new();
    let mut derrick_claims: BTreeMap<u32, usize> = BTreeMap::new();

    if let Some(pb) = mem.pending_build {
        assigned.insert(pb.engineer_id);
    }

    // 0. Emergency Survival Retreat: save exposed Engineers from enemy fire or Tank crush!
    for eng in &engineers {
        if assigned.contains(&eng.id) {
            continue;
        }
        let tank_crush_danger = obs
            .enemy_units
            .iter()
            .any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, eng.x, eng.z) < 10.5 * 10.5);
        // With Round 6's 6-tile keep-out + 4-tile Forest clearance, own Factory/Helipad foundations
        // can sit 18-30t from `home_pos` — treat proximity to ANY friendly building/foundation as base!
        let near_any_own_bldg = dist_sq(eng.x, eng.z, home_x, home_z) <= 19.0 * 19.0
            || obs
                .my_buildings
                .iter()
                .any(|b| dist_sq(eng.x, eng.z, b.x, b.z) <= 16.0 * 16.0);
        // Protect Engineers from 54.0-tile spotted enemy Tank cannons as well as close Rifles/Helis!
        let away_from_home = !near_any_own_bldg;
        let enemy_fire_danger = away_from_home
            && obs.enemy_units.iter().any(|e| match e.kind {
                UnitKind::Tank => dist_sq(e.x, e.z, eng.x, eng.z) < 54.8 * 54.8,
                UnitKind::Engineer => false,
                _ => dist_sq(e.x, e.z, eng.x, eng.z) < 22.5 * 22.5,
            });
        // Protect wounded home Engineers (< 50% HP) from anti-repair hunter squads by ducking behind our Barracks!
        let home_hunter_danger = !away_from_home
            && eng.hp < eng.max_hp * 0.50
            && obs.enemy_units.iter().any(|e| {
                e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, eng.x, eng.z) < 13.5 * 13.5
            })
            && dist_sq(eng.x, eng.z, safe_x, safe_z) > 3.5 * 3.5;

        if tank_crush_danger || enemy_fire_danger || home_hunter_danger {
            if mem.needs_move_order(eng, safe_x, safe_z, obs.tick, 12, 2.5) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![eng.id],
                        x: safe_x,
                        z: safe_z,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![eng.id],
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: safe_x,
                        z: safe_z,
                    },
                ));
            }
            assigned.insert(eng.id);
        }
    }

        // 2. Construct next required production building (Barracks -> Factory -> Helipad -> Scaling)
    //    IMPORTANT: Run BEFORE `urgent_bldg` repair so minor chip damage (<98% HP) on our Barracks
    //    NEVER starves Engineers from placing a ready 2,200-cr Factory!
    let has_incomplete_own = obs.my_buildings.iter().any(|b| !b.is_complete());
    let mut reserve_one_for_build = has_incomplete_own;
    if mem.pending_build.is_none() {
        if let Some((bkind, min_credits)) =
            desired_next_building(obs, mem, focus, allow_full_tech, genome, false)
        {
            if obs.economy.credits >= (min_credits - 110.0).max(0.0) {
                reserve_one_for_build = true;
                if let Some(builder) = engineers
                    .iter()
                    .filter(|e| !assigned.contains(&e.id))
                    .min_by(|a, b| {
                        let ba = a.is_working() as u8;
                        let bb = b.is_working() as u8;
                        ba.cmp(&bb).then_with(|| {
                            dist_sq(a.x, a.z, home_x, home_z)
                                .total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
                        })
                    })
                {
                    if let Some((bx, bz)) = find_build_site_with_fallback(
                        obs,
                        bkind,
                        home_x,
                        home_z,
                        Some((builder.x, builder.z)),
                        obs.player_id,
                        mem.build_retry_count,
                        &mem.failed_build_sites,
                    ) {
                        if obs.economy.credits >= min_credits {
                            let pb = PendingBuild {
                                engineer_id: builder.id,
                                kind: bkind,
                                x: bx,
                                z: bz,
                                issued_tick: obs.tick,
                            };
                            out_cmds.push(PrioritizedCmd::with_commit(
                                CommandPriority::MacroProduction,
                                PlayerCommand::BuildOrder {
                                    player_id: obs.player_id,
                                    engineer_id: builder.id,
                                    kind: bkind,
                                    x: bx,
                                    z: bz,
                                    shift_queue: false,
                                },
                                CommitAction::PendingBuild(pb),
                            ));
                            assigned.insert(builder.id);
                        } else if !builder.is_working()
                            && dist_sq(builder.x, builder.z, bx, bz) > 4.0 * 4.0
                        {
                            // Pre-walk via Move so we never trigger premature BuildOrder failure!
                            let (sx, sz) =
                                obs.find_nearest_fair_passable(UnitKind::Engineer, bx, bz, 5);
                            if mem.needs_move_order(builder, sx, sz, obs.tick, 24, 2.5) {
                                out_cmds.push(PrioritizedCmd::with_commit(
                                    CommandPriority::TacticalMicro,
                                    PlayerCommand::Move {
                                        player_id: obs.player_id,
                                        unit_ids: vec![builder.id],
                                        x: sx,
                                        z: sz,
                                        shift_queue: false,
                                    },
                                    CommitAction::UnitOrder {
                                        unit_ids: vec![builder.id],
                                        kind_tag: ORDER_MOVE,
                                        target_id: 0,
                                        x: sx,
                                        z: sz,
                                    },
                                ));
                            }
                            assigned.insert(builder.id);
                        }
                    }
                }
            }
        }
    }

    // 0b. Dedicated Foundation Finisher: if we ALREADY paid $2,200/$2,000 for an incomplete own
    //     production building (e.g. Factory!), guarantee at least 1 closest Engineer keeps building it
    //     to completion BEFORE `urgent_bldg` can pull all Engineers away onto minor Barracks repair!
    if has_incomplete_own {
        if let Some(inc) = obs.my_buildings.iter().find(|b| !b.is_complete()) {
            let critical_solo_emergency = engineers.len() == 1
                && obs
                    .my_buildings
                    .iter()
                    .any(|b| b.is_complete() && b.hp < b.max_hp * 0.28);
            if !critical_solo_emergency {
                if let Some(finisher) = engineers
                    .iter()
                    .filter(|e| !assigned.contains(&e.id))
                    .min_by(|a, b| {
                        dist_sq(a.x, a.z, inc.x, inc.z).total_cmp(&dist_sq(b.x, b.z, inc.x, inc.z))
                    })
                {
                    assigned.insert(finisher.id);
                    if mem.needs_work_order(finisher, inc.id, obs.tick, 24) {
                        out_cmds.push(PrioritizedCmd::with_commit(
                            CommandPriority::MacroProduction,
                            PlayerCommand::RepairOrAssist {
                                player_id: obs.player_id,
                                engineer_ids: vec![finisher.id],
                                building_id: inc.id,
                                shift_queue: false,
                            },
                            CommitAction::UnitOrder {
                                unit_ids: vec![finisher.id],
                                kind_tag: ORDER_WORK,
                                target_id: inc.id,
                                x: inc.x,
                                z: inc.z,
                            },
                        ));
                    }
                }
            }
        }
    }

    // 1. Priority Combat Repair (35 HP/s with diminishing returns 1.0x/1.5x/1.75x):
    let urgent_bldg = obs
        .my_buildings
        .iter()
        .filter(|b| {
            if !b.kind.is_production() || !b.is_complete() {
                return false;
            }
            let enemy_near = obs
                .enemy_units
                .iter()
                .any(|e| dist_sq(e.x, e.z, b.x, b.z) < 34.0 * 34.0);
            b.hp < b.max_hp * 0.85 || (enemy_near && b.hp < b.max_hp * 0.94)
        })
        .min_by(|a, b| (a.hp / a.max_hp.max(1.0)).total_cmp(&(b.hp / b.max_hp.max(1.0))));

    if let Some(ub) = urgent_bldg {
        let mut max_repairers = if ub.hp < ub.max_hp * 0.55 { 2 } else { 1 };
        if reserve_one_for_build && engineers.len() <= max_repairers {
            max_repairers = engineers.len().saturating_sub(1).max(usize::from(ub.hp < ub.max_hp * 0.35));
        }
        let mut repair_ids = Vec::new();
        for eng in &engineers {
            if assigned.contains(&eng.id) || repair_ids.len() >= max_repairers {
                continue;
            }
            if dist_sq(eng.x, eng.z, ub.x, ub.z) <= 48.0 * 48.0 {
                assigned.insert(eng.id);
                if mem.needs_work_order(eng, ub.id, obs.tick, 24) {
                    repair_ids.push(eng.id);
                }
            }
        }
        if !repair_ids.is_empty() {
            out_cmds.push(PrioritizedCmd::with_commit(
                CommandPriority::CriticalSurvival,
                PlayerCommand::RepairOrAssist {
                    player_id: obs.player_id,
                    engineer_ids: repair_ids.clone(),
                    building_id: ub.id,
                    shift_queue: false,
                },
                CommitAction::UnitOrder {
                    unit_ids: repair_ids,
                    kind_tag: ORDER_WORK,
                    target_id: ub.id,
                    x: ub.x,
                    z: ub.z,
                },
            ));
        }
    }

    // 3. Cooperative build assist on incomplete buildings + routine repair + pre-stage for pending_build
    let mut repair_targets: Vec<&ObservedBuilding> = obs
        .my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .filter(|b| !b.is_complete() || b.is_damaged())
        .collect();
    repair_targets.sort_by(|a, b| {
        let score = |x: &ObservedBuilding| -> f32 {
            let own_bonus = if x.owner == obs.player_id { 0.0 } else { 18.0 };
            let inc_bonus = if !x.is_complete() { 0.0 } else { 10.0 };
            let hp_pct = (x.hp / x.max_hp.max(1.0)) * 20.0;
            own_bonus + inc_bonus + hp_pct
        };
        score(a).total_cmp(&score(b))
    });

    // Reserve 1 Home-Guard Engineer during T2/combat/build-window, EXCEPT during peaceful pre-T2
    // banking (< 1920 cr, no rush) so BOTH Engineers co-op capture our natural Oil Derrick in 20s!
    // Pre-T2: a single enemy scout passing at 35..61t MUST NOT lock 1 of our 2 Engineers at home!
    let close_enemies_54 = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, home_x, home_z) < 54.0 * 54.0)
        .count();
    let enemy_near_home = if has_t2 {
        obs.enemy_units
            .iter()
            .any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, home_x, home_z) < 58.0 * 58.0)
    } else {
        close_enemies_54 >= 2
            || obs
                .enemy_units
                .iter()
                .any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, home_x, home_z) < 34.0 * 34.0)
    };
    // Travel-time-aware Home-Guard & Derrick Recall: start walking Engineers home from far Derricks
    // (`dist / 3.6` sec) so BOTH Engineers arrive home right as credits hit 2,200 cr for 1.7x Factory!
    let max_eng_home_dist = engineers
        .iter()
        .map(|e| dist_sq(e.x, e.z, home_x, home_z).sqrt())
        .fold(0.0_f32, f32::max);
    // Pre-T2: let ALL 3 Engineers capture our two natural Oil Derricks (`+$250 + 3 cr/s` each!)
    // until `credits >= dynamic_recall_cr` or enemies approach home!
    let dynamic_recall_cr = (2200.0 - ((max_eng_home_dist / 3.6) + 3.5) * 13.5).clamp(1740.0, 1980.0);
    let need_home_guard = has_t2
        || enemy_near_home
        || mem.enemy_rush_advancing
        || obs.economy.credits >= dynamic_recall_cr
        || mem.pending_build.is_some();
    let home_guard_id = if need_home_guard {
        engineers
            .iter()
            .filter(|e| !assigned.contains(&e.id))
            .min_by(|a, b| {
                dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
            })
            .map(|e| e.id)
    } else {
        None
    };

    // Pre-compute our forward Vanguard Tank cluster so `field_medic_id` and midfield scrap escort
    // track the ACTUAL front-line spearhead (never diluted by reinforcements spawning at home!).
    let forward_tanks: Vec<ObservedUnit> = if has_t2 {
        obs.my_units
            .iter()
            .copied()
            .filter(|u| {
                u.kind == UnitKind::Tank
                    && !u.is_docked()
                    && dist_sq(u.x, u.z, home_x, home_z) > 32.0 * 32.0
            })
            .collect()
    } else {
        Vec::new()
    };
    let forward_tank_ids: Vec<u32> = forward_tanks.iter().map(|t| t.id).collect();
    let (vanguard_tcx, vanguard_tcz) = vanguard_tank_centroid(
        &forward_tanks,
        &forward_tank_ids,
        opp_x,
        opp_z,
        home_x,
        home_z,
    );
    if !has_t2 || engineers.len() < 2 || forward_tanks.is_empty() {
        mem.field_medic_id = None;
    } else {
        let valid_current = mem.field_medic_id.is_some_and(|mid| {
            Some(mid) != home_guard_id
                && engineers
                    .iter()
                    .any(|e| e.id == mid && !assigned.contains(&e.id))
        });
        if !valid_current {
            let is_en_route_derrick = |e: &ObservedUnit| -> bool {
                mem.last_unit_order.get(&e.id).is_some_and(|ord| {
                    ord.kind_tag == ORDER_WORK
                        && obs.tick.saturating_sub(ord.tick) <= 380
                        && obs
                            .oil_derricks
                            .iter()
                            .any(|d| d.id == ord.target_id && d.team != obs.team_id)
                })
            };
            mem.field_medic_id = engineers
                .iter()
                .filter(|e| {
                    Some(e.id) != home_guard_id
                        && !assigned.contains(&e.id)
                        && !e.is_working()
                        && (!is_en_route_derrick(e) || engineers.len() >= 4)
                })
                .min_by(|a, b| {
                    dist_sq(a.x, a.z, vanguard_tcx, vanguard_tcz)
                        .total_cmp(&dist_sq(b.x, b.z, vanguard_tcx, vanguard_tcz))
                })
                .map(|e| e.id);
        }
    }

    let mut recalled_for_factory = engineers
        .iter()
        .filter(|e| dist_sq(e.x, e.z, home_x, home_z) <= 18.0 * 18.0 || assigned.contains(&e.id))
        .count();

    for eng in &engineers {
        if assigned.contains(&eng.id) {
            continue;
        }

        // Check if this Engineer is already channeling an unowned Oil Derrick
        let active_derrick = if eng.is_working() {
            obs.oil_derricks
                .iter()
                .find(|d| d.team != obs.team_id && dist_sq(eng.x, eng.z, d.x, d.z) <= 6.8 * 6.8)
        } else {
            None
        };
        // With 40s capture + $250 instant bounty, NEVER abandon an active Derrick at >= 35% progress
        // (<= 26s left solo, <= 13s co-op) unless enemy fire/rush forces a retreat!
        let derrick_worth_finishing = active_derrick.is_some_and(|d| {
            d.is_capturing()
                && d.garrison_count == obs.team_id
                && (d.build_progress >= 0.52
                    || (d.build_progress >= 0.26 && engineers.len() >= 2 && recalled_for_factory >= 1))
        });

        // Priority 3a: Pull spare Engineers onto incomplete own foundations for 1.7x-2.4x build speed
        //              (unless finishing a high-progress Oil Derrick for +$250 + 3 cr/s!).
        let incomplete_own = obs
            .my_buildings
            .iter()
            .find(|b| !b.is_complete() && dist_sq(eng.x, eng.z, b.x, b.z) <= 105.0 * 105.0);
        if !derrick_worth_finishing {
            if let Some(inc) = incomplete_own {
                assigned.insert(eng.id);
                if mem.needs_work_order(eng, inc.id, obs.tick, 28) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::TacticalMicro,
                        PlayerCommand::RepairOrAssist {
                            player_id: obs.player_id,
                            engineer_ids: vec![eng.id],
                            building_id: inc.id,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![eng.id],
                            kind_tag: ORDER_WORK,
                            target_id: inc.id,
                            x: inc.x,
                            z: inc.z,
                        },
                    ));
                }
                continue;
            }
        }

        // Travel-time-aware pre-T2 Derrick recall: recall up to 2 Engineers for 1.7x Factory build
        // (letting a 3rd Engineer finish our 2nd Derrick!) OR recall all immediately if rush advances!
        let eng_home_dist = dist_sq(eng.x, eng.z, home_x, home_z).sqrt();
        let eng_recall_cr = (2200.0 - ((eng_home_dist / 3.6) + 3.5) * 13.5).clamp(1740.0, 1980.0);
        let need_more_home_builders = mem.enemy_rush_advancing || recalled_for_factory < 2;
        if !has_t2
            && need_more_home_builders
            && (obs.economy.credits >= eng_recall_cr || mem.enemy_rush_advancing)
            && (!derrick_worth_finishing || mem.enemy_rush_advancing)
            && eng_home_dist > 16.0
        {
            if mem.needs_move_order(eng, safe_x, safe_z, obs.tick, 24, 3.0) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![eng.id],
                        x: safe_x,
                        z: safe_z,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![eng.id],
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: safe_x,
                        z: safe_z,
                    },
                ));
            }
            recalled_for_factory += 1;
            assigned.insert(eng.id);
            continue;
        }

        if let Some(d) = active_derrick {
            *derrick_claims.entry(d.id).or_insert(0) += 1;
            assigned.insert(eng.id);
            continue;
        }

        if eng.is_working() {
            assigned.insert(eng.id);
            continue;
        }

        // Priority 3b: Pre-stage 2nd Engineer 4.2 tiles BESIDE (never dead-center inside!) an in-flight BuildOrder!
        if let Some(pb) = mem.pending_build {
            let d_pb2 = dist_sq(eng.x, eng.z, pb.x, pb.z);
            if d_pb2 > 6.8 * 6.8 && d_pb2 < 65.0 * 65.0 {
                let dx = home_x - pb.x;
                let dz = home_z - pb.z;
                let d = (dx * dx + dz * dz).sqrt().max(1.0);
                let side_x = (pb.x + (dx / d) * 4.2).clamp(6.0, obs.map_width as f32 - 6.0);
                let side_z = (pb.z + (dz / d) * 4.2).clamp(6.0, obs.map_height as f32 - 6.0);
                let (sx, sz) =
                    obs.find_nearest_fair_passable(UnitKind::Engineer, side_x, side_z, 5);
                if mem.needs_move_order(eng, sx, sz, obs.tick, 28, 3.0) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::TacticalMicro,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![eng.id],
                            x: sx,
                            z: sz,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![eng.id],
                            kind_tag: ORDER_MOVE,
                            target_id: 0,
                            x: sx,
                            z: sz,
                        },
                    ));
                }
                assigned.insert(eng.id);
                continue;
            }
        }

        // Priority 3c: Repair damaged friendly/ally structures (keep Field Medic forward if > 42t away!)
        let is_dedicated_medic =
            has_t2 && !forward_tanks.is_empty() && Some(eng.id) == mem.field_medic_id && engineers.len() >= 3;
        let repair_r2 = if is_dedicated_medic { 40.0 * 40.0 } else { 80.0 * 80.0 };
        if let Some(target) = repair_targets
            .iter()
            .find(|b| dist_sq(eng.x, eng.z, b.x, b.z) <= repair_r2)
        {
            assigned.insert(eng.id);
            if mem.needs_work_order(eng, target.id, obs.tick, 32) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::TacticalMicro,
                    PlayerCommand::RepairOrAssist {
                        player_id: obs.player_id,
                        engineer_ids: vec![eng.id],
                        building_id: target.id,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![eng.id],
                        kind_tag: ORDER_WORK,
                        target_id: target.id,
                        x: target.x,
                        z: target.z,
                    },
                ));
            }
            continue;
        }

        // 3d. Dedicated Field Medic Priority Tank Repair (`RepairUnit`: 28 HP/s up to 50% HP on own &
        //     teammate Tanks!): Enemy Tank vision is only 30.0t, so a back-row Tank >= 35.5t from enemy
        //     Tanks (screened behind >= 1 closer healthier friendly Tank!) is safe for live 28 HP/s sustain!
        if has_t2 && Some(eng.id) == mem.field_medic_id {
            let medic_tank = obs
                .my_units
                .iter()
                .chain(obs.ally_units.iter())
                .filter(|t| {
                    t.kind == UnitKind::Tank
                        && !t.is_docked()
                        && !mem.docking_vehicles.contains_key(&t.id)
                        && t.hp < t.max_hp * 0.495
                        && (dist_sq(eng.x, eng.z, t.x, t.z) <= 58.0 * 58.0
                            || dist_sq(vanguard_tcx, vanguard_tcz, t.x, t.z) <= 44.0 * 44.0)
                        && is_tank_safe_for_field_medic(obs, t)
                })
                .min_by(|a, b| {
                    let prev_t = mem
                        .last_unit_order
                        .get(&eng.id)
                        .filter(|o| o.kind_tag == ORDER_WORK)
                        .map(|o| o.target_id);
                    let stick_a = if prev_t == Some(a.id) { -18.0 } else { 0.0 };
                    let stick_b = if prev_t == Some(b.id) { -18.0 } else { 0.0 };
                    let own_a = if a.owner == obs.player_id { 0.0 } else { 4.0 };
                    let own_b = if b.owner == obs.player_id { 0.0 } else { 4.0 };
                    let sa = (a.hp / a.max_hp.max(1.0)) * 25.0
                        + dist_sq(eng.x, eng.z, a.x, a.z).sqrt() * 0.4
                        + own_a
                        + stick_a;
                    let sb = (b.hp / b.max_hp.max(1.0)) * 25.0
                        + dist_sq(eng.x, eng.z, b.x, b.z).sqrt() * 0.4
                        + own_b
                        + stick_b;
                    sa.total_cmp(&sb)
                });
            if let Some(wt) = medic_tank {
                assigned.insert(eng.id);
                if mem.needs_work_order(eng, wt.id, obs.tick, 28) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::TacticalMicro,
                        PlayerCommand::RepairUnit {
                            player_id: obs.player_id,
                            engineer_ids: vec![eng.id],
                            unit_id: wt.id,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![eng.id],
                            kind_tag: ORDER_WORK,
                            target_id: wt.id,
                            x: wt.x,
                            z: wt.z,
                        },
                    ));
                }
                continue;
            }
        }

        // 4. Safe High-Value Scrap Reclamation (Home-Guard stays <= 56 tiles; Field Engineers reclaim
        //    across our full half + any midfield scrap screened behind our Vanguard Tank battery!)
        let is_home_guard = Some(eng.id) == home_guard_id;
        let allow_scrap = !is_home_guard
            || (!enemy_near_home && obs.economy.credits < 1850.0 && mem.pending_build.is_none());
        let scrap_r2 = if is_home_guard { 60.0 * 60.0 } else { 220.0 * 220.0 };
        let best_scrap = if allow_scrap {
            obs.visible_scrap
                .iter()
                .filter(|s| {
                    if claimed_scrap.contains(&s.id) || dist_sq(eng.x, eng.z, s.x, s.z) > scrap_r2 {
                        return false;
                    }
                    let dh2 = dist_sq(home_x, home_z, s.x, s.z);
                    if is_home_guard && dh2 > 56.0 * 56.0 {
                        return false;
                    }
                    let mx = (eng.x + s.x) * 0.5;
                    let mz = (eng.z + s.z) * 0.5;
                    let enemy_near = obs.enemy_units.iter().any(|e| match e.kind {
                        UnitKind::Tank => {
                            dist_sq(e.x, e.z, s.x, s.z) < 53.5 * 53.5
                                || dist_sq(e.x, e.z, mx, mz) < 50.0 * 50.0
                        }
                        UnitKind::Engineer => false,
                        _ => {
                            dist_sq(e.x, e.z, s.x, s.z) < 22.0 * 22.0
                                || dist_sq(e.x, e.z, mx, mz) < 18.0 * 18.0
                        }
                    });
                    if enemy_near {
                        return false;
                    }
                    let enemy_bldg_near = obs.enemy_buildings.iter().any(|b| {
                        b.kind.is_production() && dist_sq(b.x, b.z, s.x, s.z) < 24.0 * 24.0
                    });
                    if enemy_bldg_near {
                        return false;
                    }
                    let map_diag =
                        ((obs.map_width as f32).powi(2) + (obs.map_height as f32).powi(2)).sqrt();
                    // Never walk unescorted Engineers 140t into midfield scrap under shrouded 54t enemy
                    // Tank cannons! Unescorted `near_home` is strictly <= 76t (or <= 132t before any enemy
                    // armor exists); midfield scrap (> 76t) requires Tank/squad escort or Vanguard screen!
                    let own_scrap_r = if has_t2 && forward_tanks.is_empty() && mem.recent_enemy_tanks >= 1 {
                        52.0
                    } else if has_t2 && (mem.recent_enemy_tanks >= 1 || mem.seen_enemy_t2_bldg) {
                        76.0
                    } else {
                        (map_diag * 0.35).clamp(96.0, 142.0)
                    };
                    // 2v2 De-duplication: skip scrap already being salvaged by a closer teammate Engineer
                    let ally_eng_closer = obs.ally_units.iter().any(|a| {
                        a.kind == UnitKind::Engineer
                            && dist_sq(a.x, a.z, s.x, s.z) < (24.0 * 24.0_f32).min(dist_sq(eng.x, eng.z, s.x, s.z) * 0.72)
                    });
                    if ally_eng_closer {
                        return false;
                    }
                    let do2 = dist_sq(opp_x, opp_z, s.x, s.z);
                    let near_home = if is_home_guard {
                        dh2 <= 56.0 * 56.0
                    } else {
                        dh2 <= own_scrap_r * own_scrap_r && dh2 <= do2 * 1.06
                    };
                    let direct_local_escort = !is_home_guard
                        && obs.fow_at(s.x, s.z) == FowState::Visible
                        && (obs
                            .my_units
                            .iter()
                            .chain(obs.ally_units.iter())
                            .any(|a| {
                                a.kind == UnitKind::Tank
                                    && !a.is_docked()
                                    && dist_sq(a.x, a.z, s.x, s.z) < 28.0 * 28.0
                            })
                            || obs
                                .my_units
                                .iter()
                                .chain(obs.ally_units.iter())
                                .filter(|a| {
                                    a.kind != UnitKind::Engineer
                                        && !a.is_docked()
                                        && dist_sq(a.x, a.z, s.x, s.z) < 24.0 * 24.0
                                })
                                .count()
                                >= 2);
                    let escorted = !is_home_guard
                        && (direct_local_escort
                            || obs
                                .my_units
                                .iter()
                                .chain(obs.ally_units.iter())
                                .any(|a| {
                                    a.kind == UnitKind::Tank
                                        && !a.is_docked()
                                        && dist_sq(a.x, a.z, s.x, s.z) < 42.0 * 42.0
                                })
                            || obs
                                .my_units
                                .iter()
                                .chain(obs.ally_units.iter())
                                .filter(|a| {
                                    a.kind != UnitKind::Engineer
                                        && !a.is_docked()
                                        && dist_sq(a.x, a.z, s.x, s.z) < 34.0 * 34.0
                                })
                                .count()
                                >= 2);
                    let screened_by_vanguard = !is_home_guard
                        && !forward_tanks.is_empty()
                        && do2 >= dist_sq(vanguard_tcx, vanguard_tcz, opp_x, opp_z) * 1.02
                        && dist_sq(s.x, s.z, vanguard_tcx, vanguard_tcz) <= 56.0 * 56.0;
                    let in_death_zone = mem.engineer_death_zones.iter().any(|&(zx, zz, _)| {
                        dist_sq(s.x, s.z, zx, zz) < 40.0 * 40.0
                            || dist_sq(mx, mz, zx, zz) < 34.0 * 34.0
                    });
                    if in_death_zone && !direct_local_escort {
                        return false;
                    }
                    near_home || escorted || screened_by_vanguard
                })
                .min_by(|a, b| {
                    let sa = (dist_sq(eng.x, eng.z, a.x, a.z).sqrt() + 10.0)
                        / (a.credit_value.max(50) as f32);
                    let sb = (dist_sq(eng.x, eng.z, b.x, b.z).sqrt() + 10.0)
                        / (b.credit_value.max(50) as f32);
                    sa.total_cmp(&sb)
                })
        } else {
            None
        };

        if let Some(scrap) = best_scrap {
            claimed_scrap.insert(scrap.id);
            assigned.insert(eng.id);
            if mem.needs_work_order(eng, scrap.id, obs.tick, 32) {
                let safe_chain_r = if obs.enemy_units.is_empty() {
                    24.0
                } else {
                    13.5
                };
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::TacticalMicro,
                    PlayerCommand::CollectScrap {
                        player_id: obs.player_id,
                        engineer_ids: vec![eng.id],
                        scrap_id: scrap.id,
                        x: scrap.x,
                        z: scrap.z,
                        radius: safe_chain_r,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![eng.id],
                        kind_tag: ORDER_WORK,
                        target_id: scrap.id,
                        x: scrap.x,
                        z: scrap.z,
                    },
                ));
            }
            continue;
        }

        // 4b. Oil Derrick Capture & Contest (`+3.0 cr/s + $250` bounty, 40s / net_engineers!):
        //     Keep our dedicated `field_medic_id` with the Vanguard Tank battery when >= 3 Engineers exist!
        let can_dispatch_derrick = if is_home_guard || is_dedicated_medic {
            false
        } else if !has_t2 {
            !mem.enemy_rush_advancing
                && (obs.economy.credits < 1820.0 || (engineers.len() >= 3 && recalled_for_factory >= 2))
        } else {
            true
        };
        if can_dispatch_derrick {
            let map_diag =
                ((obs.map_width as f32).powi(2) + (obs.map_height as f32).powi(2)).sqrt();
            // Scale natural-half Derrick radius for 320x320 maps (`452 * 0.43 = 194t` vs old `122t`!)
            let own_derrick_r = (map_diag * 0.43).clamp(124.0, 198.0);
            let max_per_derrick = if !has_t2 || engineers.len() >= 3 { 2 } else { 1 };
            let best_derrick = obs
                .oil_derricks
                .iter()
                .filter(|d| {
                    if d.team == obs.team_id {
                        return false;
                    }
                    let cur_claims = derrick_claims.get(&d.id).copied().unwrap_or(0);
                    let ally_engs_at_derrick = obs
                        .ally_units
                        .iter()
                        .filter(|a| {
                            a.kind == UnitKind::Engineer && dist_sq(a.x, a.z, d.x, d.z) <= 14.0 * 14.0
                        })
                        .count();
                    if cur_claims + ally_engs_at_derrick >= max_per_derrick {
                        return false;
                    }
                    let dh2 = dist_sq(home_x, home_z, d.x, d.z);
                    let do2 = dist_sq(opp_x, opp_z, d.x, d.z);
                    if !has_t2 && (dh2 > own_derrick_r * own_derrick_r || dh2 > do2 * 0.98) {
                        return false;
                    }
                    let mx = (eng.x + d.x) * 0.5;
                    let mz = (eng.z + d.z) * 0.5;
                    let enemy_near = obs.enemy_units.iter().any(|e| match e.kind {
                        UnitKind::Tank => {
                            dist_sq(e.x, e.z, d.x, d.z) < 55.0 * 55.0
                                || dist_sq(e.x, e.z, mx, mz) < 50.0 * 50.0
                        }
                        UnitKind::Engineer => false,
                        _ => {
                            dist_sq(e.x, e.z, d.x, d.z) < 28.0 * 28.0
                                || dist_sq(e.x, e.z, mx, mz) < 20.5 * 20.5
                        }
                    });
                    if enemy_near {
                        return false;
                    }
                    let enemy_bldg_near = obs.enemy_buildings.iter().any(|b| {
                        b.kind.is_production() && dist_sq(b.x, b.z, d.x, d.z) < 25.0 * 25.0
                    });
                    if enemy_bldg_near {
                        return false;
                    }
                    let screened_by_vanguard = has_t2
                        && !forward_tanks.is_empty()
                        && (d.team == NEUTRAL_ID || obs.fow_at(d.x, d.z) == FowState::Visible)
                        && do2 >= dist_sq(vanguard_tcx, vanguard_tcz, opp_x, opp_z) * 0.96
                        && dist_sq(d.x, d.z, vanguard_tcx, vanguard_tcz) <= 68.0 * 68.0;
                    let safe_our_side = if !has_t2 {
                        dh2 <= own_derrick_r * own_derrick_r && dh2 <= do2 * 0.98
                    } else if d.team == NEUTRAL_ID {
                        // Post-T2: capture ALL neutral natural & contested flank Derricks on our half!
                        dh2 <= own_derrick_r * own_derrick_r && dh2 <= do2 * 1.06
                    } else {
                        // Post-T2 enemy-owned Derricks on our side: require live FoW visibility so we
                        // never feed Engineers into a shrouded enemy bridge camp!
                        dh2 <= (own_derrick_r * 0.90).clamp(112.0, 172.0).powi(2)
                            && dh2 <= do2 * 0.92
                            && obs.fow_at(d.x, d.z) == FowState::Visible
                    };
                    let mut combat_escort = 0usize;
                    let mut tank_escort = false;
                    let mut direct_local_escort = false;
                    for a in obs.my_units.iter().chain(obs.ally_units.iter()) {
                        if a.kind != UnitKind::Engineer && !a.is_docked() {
                            let da2 = dist_sq(a.x, a.z, d.x, d.z);
                            if da2 < 34.0 * 34.0 {
                                combat_escort += 1;
                                if a.kind == UnitKind::Tank {
                                    tank_escort = true;
                                    if da2 < 24.0 * 24.0 {
                                        direct_local_escort = true;
                                    }
                                }
                            }
                        }
                    }
                    if combat_escort >= 3 && obs.fow_at(d.x, d.z) == FowState::Visible {
                        direct_local_escort = true;
                    }
                    let escorted = tank_escort || combat_escort >= 2 || screened_by_vanguard;
                    let in_death_zone = mem.engineer_death_zones.iter().any(|&(zx, zz, _)| {
                        dist_sq(d.x, d.z, zx, zz) < 42.0 * 42.0
                            || dist_sq(mx, mz, zx, zz) < 34.0 * 34.0
                    });
                    if in_death_zone && !direct_local_escort {
                        return false;
                    }
                    if cur_claims >= 1 && !escorted && !safe_our_side {
                        return false;
                    }
                    safe_our_side || escorted
                })
                .min_by(|a, b| {
                    let score = |d: &ObservedBuilding| -> f32 {
                        let dist = dist_sq(eng.x, eng.z, d.x, d.z).sqrt();
                        let prog_bonus = if d.is_capturing() && d.garrison_count == obs.team_id {
                            -45.0 * d.build_progress
                        } else {
                            0.0
                        };
                        // Stealing an enemy Derrick is a 6.0 cr/s net swing + $250!
                        let steal_bonus = if d.team != NEUTRAL_ID { -22.0 } else { 0.0 };
                        let coop_bonus =
                            if derrick_claims.get(&d.id).copied().unwrap_or(0) == 1 {
                                -12.0
                            } else {
                                0.0
                            };
                        // In 2v2 openings, split the two natural Derricks 1-per-teammate so BOTH
                        // natural Derricks finish at t=85-95s instead of stacking all 4 Engineers on 1!
                        let ally_at_d = obs
                            .ally_units
                            .iter()
                            .filter(|a| {
                                a.kind == UnitKind::Engineer
                                    && dist_sq(a.x, a.z, d.x, d.z) <= 28.0 * 28.0
                            })
                            .count();
                        let team_split_pen = if !has_t2 && ally_at_d >= 1 {
                            48.0 * (ally_at_d as f32)
                        } else {
                            0.0
                        };
                        dist + prog_bonus + steal_bonus + coop_bonus + team_split_pen
                    };
                    score(a).total_cmp(&score(b))
                });

            if let Some(derrick) = best_derrick {
                *derrick_claims.entry(derrick.id).or_insert(0) += 1;
                assigned.insert(eng.id);
                if mem.needs_work_order(eng, derrick.id, obs.tick, 32) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::TacticalMicro,
                        PlayerCommand::RepairOrAssist {
                            player_id: obs.player_id,
                            engineer_ids: vec![eng.id],
                            building_id: derrick.id,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![eng.id],
                            kind_tag: ORDER_WORK,
                            target_id: derrick.id,
                            x: derrick.x,
                            z: derrick.z,
                        },
                    ));
                }
                continue;
            }
        }

        // 4c. Direct Field Tank Repair (`PlayerCommand::RepairUnit`: 28 HP/s up to 50% HP on own & ally Tanks!):
        if has_t2 {
            let field_tank = obs
                .my_units
                .iter()
                .chain(obs.ally_units.iter())
                .filter(|t| {
                    t.kind == UnitKind::Tank
                        && !t.is_docked()
                        && !mem.docking_vehicles.contains_key(&t.id)
                        && t.hp < t.max_hp * 0.49
                        && dist_sq(eng.x, eng.z, t.x, t.z) <= 46.0 * 46.0
                        && (!is_home_guard || dist_sq(home_x, home_z, t.x, t.z) <= 48.0 * 48.0)
                        && is_tank_safe_for_field_medic(obs, t)
                })
                .min_by(|a, b| {
                    let prev_t = mem
                        .last_unit_order
                        .get(&eng.id)
                        .filter(|o| o.kind_tag == ORDER_WORK)
                        .map(|o| o.target_id);
                    let stick_a = if prev_t == Some(a.id) { -18.0 } else { 0.0 };
                    let stick_b = if prev_t == Some(b.id) { -18.0 } else { 0.0 };
                    let sa = (a.hp / a.max_hp.max(1.0)) * 25.0 + dist_sq(eng.x, eng.z, a.x, a.z).sqrt() * 0.4 + stick_a;
                    let sb = (b.hp / b.max_hp.max(1.0)) * 25.0 + dist_sq(eng.x, eng.z, b.x, b.z).sqrt() * 0.4 + stick_b;
                    sa.total_cmp(&sb)
                });
            if let Some(wt) = field_tank {
                assigned.insert(eng.id);
                if mem.needs_work_order(eng, wt.id, obs.tick, 28) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::TacticalMicro,
                        PlayerCommand::RepairUnit {
                            player_id: obs.player_id,
                            engineer_ids: vec![eng.id],
                            unit_id: wt.id,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![eng.id],
                            kind_tag: ORDER_WORK,
                            target_id: wt.id,
                            x: wt.x,
                            z: wt.z,
                        },
                    ));
                }
                continue;
            }
        }

        // 4d. Dedicated Field Combat Medic & Scrap Escort (`field_medic_id`):
        //     Shadows 16.5t BEHIND our Vanguard Tank spearhead (outside 30.0t enemy Tank self-vision at
        //     >= 36.5t when screened behind our Vanguard Tanks, so `field_medic_id` stays right in the
        //     back row healing `< 50%` HP Tanks live instead of retreating 57t out of battle!).
        if !is_home_guard
            && !forward_tanks.is_empty()
            && Some(eng.id) == mem.field_medic_id
        {
            let dx = home_x - vanguard_tcx;
            let dz = home_z - vanguard_tcz;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let ux = dx / d;
            let uz = dz / d;
            let mut raw_x = (vanguard_tcx + ux * 16.5).clamp(8.0, obs.map_width as f32 - 8.0);
            let mut raw_z = (vanguard_tcz + uz * 16.5).clamp(8.0, obs.map_height as f32 - 8.0);
            for _ in 0..4 {
                let too_close_tank = obs.enemy_units.iter().any(|e| {
                    e.kind == UnitKind::Tank && dist_sq(e.x, e.z, raw_x, raw_z) < 37.5 * 37.5
                });
                if !too_close_tank {
                    break;
                }
                raw_x = (raw_x + ux * 7.5).clamp(8.0, obs.map_width as f32 - 8.0);
                raw_z = (raw_z + uz * 7.5).clamp(8.0, obs.map_height as f32 - 8.0);
            }
            let (fx, fz) = obs.find_nearest_fair_passable(UnitKind::Engineer, raw_x, raw_z, 6);
            let safe_spot = is_point_safe_for_field_medic(obs, fx, fz)
                && mem
                    .last_artillery_strike
                    .is_none_or(|(ax, az, _)| dist_sq(fx, fz, ax, az) >= 18.0 * 18.0);
            if safe_spot {
                // Disable `auto_reclaim` on `field_medic_id` so the engine NEVER walks our forward
                // Tank Medic 38 tiles past our Vanguard into point-blank enemy Tank/Rifle fire
                // (FoW-checked `CollectScrap` above already handles safe front-line scrap!).
                if !eng.auto_mode_enabled {
                    out_cmds.push(PrioritizedCmd::new(
                        CommandPriority::Housekeeping,
                        PlayerCommand::EngineerAutoMode {
                            player_id: obs.player_id,
                            engineer_ids: vec![eng.id],
                            auto_repair: true,
                            auto_reclaim: false,
                            reclaim_center_x: fx,
                            reclaim_center_z: fz,
                            reclaim_radius: 14.0,
                        },
                    ));
                } else if mem.needs_move_order(eng, fx, fz, obs.tick, 76, 7.2) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::ArmyMovement,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![eng.id],
                            x: fx,
                            z: fz,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![eng.id],
                            kind_tag: ORDER_MOVE,
                            target_id: 0,
                            x: fx,
                            z: fz,
                        },
                    ));
                }
                assigned.insert(eng.id);
                continue;
            }
        }

        // 5. Safe-perimeter Auto-Repair & Auto-Reclaim (kept tightly near home so idle Engineers never wander into midfield)
        if !eng.auto_mode_enabled {
            let rx = (home_x * 0.88 + (obs.map_width as f32 * 0.5) * 0.12)
                .clamp(8.0, obs.map_width as f32 - 8.0);
            let rz = (home_z * 0.88 + (obs.map_height as f32 * 0.5) * 0.12)
                .clamp(8.0, obs.map_height as f32 - 8.0);
            out_cmds.push(PrioritizedCmd::new(
                CommandPriority::Housekeeping,
                PlayerCommand::EngineerAutoMode {
                    player_id: obs.player_id,
                    engineer_ids: vec![eng.id],
                    auto_repair: true,
                    auto_reclaim: true,
                    reclaim_center_x: rx,
                    reclaim_center_z: rz,
                    reclaim_radius: 34.0,
                },
            ));
            continue;
        }

        // Return distant idle Engineers safely home after finishing midfield salvage
        if !eng.is_busy && dist_sq(eng.x, eng.z, home_x, home_z) > 22.0 * 22.0 {
            if mem.needs_move_order(eng, safe_x, safe_z, obs.tick, 64, 3.5) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::Housekeeping,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![eng.id],
                        x: safe_x,
                        z: safe_z,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![eng.id],
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: safe_x,
                        z: safe_z,
                    },
                ));
            }
        }
    }
}

/// Infantry micro:
/// - Pre-collapse `Ungarrison` rescue (saves garrisoned Infantry from 75% HP collapse penalty!)
/// - Dedicated **Forest-Stealth Forward Spotter** (early rush tripwire + 20..24 tile Tank vision unlock!)
/// - High-ratio defensive Fortify + Forest cover (~3x to 4.9x EHP!)
/// - Anti-Air Rifle focus (44.4 DPS), Engineer sniping, and FF-safe flank concaves.
pub fn micro_infantry(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    out_cmds: &mut Vec<PrioritizedCmd>,
) {
    // 0. Pre-collapse Ungarrison Rescue: eject friendly garrisoned Infantry at 100% HP
    //    right before a damaged Civilian Building collapses (< 22% HP -> otherwise ejected at 25% HP!)
    for civ in &obs.civilian_buildings {
        if civ.team == obs.team_id && civ.garrison_count > 0 && civ.hp < civ.max_hp * 0.22 {
            let reach = (civ.footprint_x.max(civ.footprint_z) as f32) * 0.5 + 2.2;
            let we_have_occupant = obs.my_units.iter().any(|u| {
                u.is_garrisoned() && dist_sq(u.x, u.z, civ.x, civ.z) < reach * reach
            });
            if we_have_occupant {
                out_cmds.push(PrioritizedCmd::new(
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::Ungarrison {
                        player_id: obs.player_id,
                        building_id: civ.id,
                    },
                ));
            }
        }
    }

    let (home_x, home_z) = mem.home(obs);
    let opp_x = (obs.map_width as f32 - home_x).clamp(16.0, obs.map_width as f32 - 16.0);
    let opp_z = (obs.map_height as f32 - home_z).clamp(16.0, obs.map_height as f32 - 16.0);
    let has_t2 = obs.my_buildings.iter().any(|b| {
        matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad) && b.is_complete()
    });
    let base_under_threat = obs.enemy_units.iter().any(|e| {
        e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, home_x, home_z) < 52.0 * 52.0
    });
    // Distinguish a real multi-unit attack or close building threat from 1 passing enemy scout at 35..52t!
    let real_base_attack = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, home_x, home_z) < 46.0 * 46.0)
        .count()
        >= 2
        || obs.enemy_units.iter().any(|e| {
            e.kind != UnitKind::Engineer
                && obs
                    .my_buildings
                    .iter()
                    .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 32.0 * 32.0)
        })
        || obs
            .my_buildings
            .iter()
            .any(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.94);

    // 0b. Post-T2 Mobilization Ungarrison: once Factory/Helipad is online and base is safe,
    //     eject stale home-garrisoned Infantry so they join our combined-arms screen & wave count!
    if has_t2 && !real_base_attack {
        for civ in &obs.civilian_buildings {
            if civ.team == obs.team_id
                && civ.garrison_count > 0
                && dist_sq(civ.x, civ.z, home_x, home_z) < 62.0 * 62.0
            {
                let reach = (civ.footprint_x.max(civ.footprint_z) as f32) * 0.5 + 2.2;
                let we_have_occupant = obs.my_units.iter().any(|u| {
                    u.is_garrisoned() && dist_sq(u.x, u.z, civ.x, civ.z) < reach * reach
                });
                if we_have_occupant {
                    out_cmds.push(PrioritizedCmd::new(
                        CommandPriority::TacticalMicro,
                        PlayerCommand::Ungarrison {
                            player_id: obs.player_id,
                            building_id: civ.id,
                        },
                    ));
                }
            }
        }
    }

    let infantry: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_garrisoned())
        .collect();
    if infantry.is_empty() {
        return;
    }

    let attacking_tanks: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Tank && mem.is_attacker(u.id))
        .collect();

    // 1. Dual-Role Opening Recon + Post-T2 Tank Forward Spotter:
    //    - Infantry #1 (`spotter_id`, t=28s): Continuous own-half FoW frontier sweeper (uncovers ALL
    //      natural Oil Derricks on both flanks with zero cutoff!), then accompanies attacking Tanks!
    //    - Infantry #2 (`observer_id`, t=38s in 1v1): Enemy-base perimeter observer (`dist - 25t`,
    //      kiting `< 18.2t`) — spots `opus_med` massing by `t=60-80s` AND hovers `< 48t` to peel guards!
    //    - Optional `observer_2_id`: dispatched ONLY when `distinct_enemy_inf_recent() >= 6` is seen
    //      before `t=130s` (`raid_power = 2.0` `< 48t` locks rusher `Prep` while costing 0 vs macro bots!).
    let min_inf_for_spotter = if !has_t2 { 1 } else { 2 };
    let allow_spotter_assign = if !has_t2 {
        !mem.pre_t2_spotter_used && !mem.enemy_rush_advancing
    } else {
        !attacking_tanks.is_empty()
            || pick_own_half_fow_frontier(obs, (home_x, home_z), (home_x, home_z), 1).is_some()
            || pick_own_half_fow_frontier(obs, (home_x, home_z), (home_x, home_z), -1).is_some()
    };
    if mem.spotter_id.is_none()
        && infantry.len() >= min_inf_for_spotter
        && !real_base_attack
        && allow_spotter_assign
    {
        if let Some(cand) = infantry
            .iter()
            .filter(|u| {
                Some(u.id) != mem.sweeper_2_id
                    && Some(u.id) != mem.observer_id
                    && Some(u.id) != mem.observer_2_id
                    && !u.is_fortified()
                    && !u.is_fortifying()
                    && u.hp >= u.max_hp * 0.75
            })
            .max_by(|a, b| {
                dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
            })
        {
            mem.spotter_id = Some(cand.id);
            if !has_t2 {
                mem.pre_t2_spotter_used = true;
            }
        }
    }
    if !has_t2 && mem.enemy_rush_advancing {
        mem.spotter_id = None;
    }

    // 2nd Opposite-Flank Derrick Sweeper & Post-T2 Dual-Flank Tank Spotter (`sweeper_2_id`)
    let own_half_derricks_seen = obs
        .oil_derricks
        .iter()
        .filter(|d| {
            dist_sq(d.x, d.z, home_x, home_z) <= dist_sq(d.x, d.z, opp_x, opp_z) * 1.04
        })
        .count();
    let opp_flank = if mem.spotter_flank_sign > 0 {
        -1
    } else if mem.spotter_flank_sign < 0 {
        1
    } else {
        -1
    };
    let min_sweeper_2_inf = if mem.sweeper_2_id.is_some() { 3 } else { 4 };
    let opp_frontier_open =
        pick_own_half_fow_frontier(obs, (home_x, home_z), (home_x, home_z), opp_flank).is_some();
    let need_sweeper_2 = !real_base_attack
        && !mem.enemy_rush_advancing
        && ((!has_t2
            && infantry.len() >= 2
            && own_half_derricks_seen < 5
            && opp_frontier_open)
            || (has_t2
                && infantry.len() >= min_sweeper_2_inf
                && (!attacking_tanks.is_empty() || opp_frontier_open)));
    if !need_sweeper_2 {
        mem.sweeper_2_id = None;
    } else if mem.sweeper_2_id.is_none() {
        if let Some(cand) = infantry
            .iter()
            .filter(|u| {
                Some(u.id) != mem.spotter_id
                    && Some(u.id) != mem.observer_id
                    && Some(u.id) != mem.observer_2_id
                    && !mem.is_attacker(u.id)
                    && !u.is_fortified()
                    && !u.is_fortifying()
                    && u.hp >= u.max_hp * 0.75
            })
            .max_by(|a, b| {
                dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
            })
        {
            mem.sweeper_2_id = Some(cand.id);
        }
    }

    // Cap pre-T2 enemy-base observer to 1 attempt (`< 1`), dispatched once Inf #3 spawns (or once
    // our entire own-half FoW frontier is already uncovered by Inf #1/#2)!
    if !has_t2
        && obs.team_count == 2
        && obs.tick < 2200
        && !real_base_attack
        && mem.pre_t2_observer_attempts < 1
        && mem.observer_id.is_none()
        && (infantry.len() >= 3 || (infantry.len() >= 2 && !opp_frontier_open && own_half_derricks_seen >= 2))
    {
        if let Some(cand) = infantry
            .iter()
            .filter(|u| {
                Some(u.id) != mem.spotter_id
                    && Some(u.id) != mem.sweeper_2_id
                    && Some(u.id) != mem.observer_2_id
                    && !u.is_fortified()
                    && !u.is_fortifying()
                    && u.hp >= u.max_hp * 0.75
            })
            .max_by(|a, b| {
                dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
            })
        {
            mem.observer_id = Some(cand.id);
            mem.pre_t2_observer_attempts += 1;
        }
    }
    if has_t2 && !mem.committed_attackers.is_empty() {
        mem.observer_id = None;
        mem.observer_2_id = None;
    }

    let rush_defense_mode = !has_t2 && (mem.enemy_rush_detected || base_under_threat);
    let mut claimed_forest: Vec<(f32, f32)> = Vec::new();
    let mut garrison_candidates: BTreeMap<u32, u8> = BTreeMap::new();
    for civ in &obs.civilian_buildings {
        // NEVER trap pre-T2 or post-T2 Infantry inside random midfield civilian houses!
        // Only consider Civilian Houses right beside home (`<= 24t`) during an active non-rush base
        // attack (`real_base_attack`) or for instant AA garrison against closing enemy Helicopters!
        let enemy_heli_near_civ = obs
            .enemy_units
            .iter()
            .any(|e| e.kind == UnitKind::Helicopter && dist_sq(e.x, e.z, civ.x, civ.z) <= 34.0 * 34.0);
        if mem.enemy_rush_detected
            || (!enemy_heli_near_civ
                && (!real_base_attack || dist_sq(civ.x, civ.z, home_x, home_z) > 24.0 * 24.0))
        {
            continue;
        }
        if civ.hp > civ.max_hp * 0.42
            && (civ.team == NEUTRAL_ID || civ.team == obs.team_id)
            && civ.garrison_count < civ.kind.garrison_capacity()
        {
            let cap_left = civ
                .kind
                .garrison_capacity()
                .saturating_sub(civ.garrison_count);
            let per_bldg_cap = 2u8;
            let slots = cap_left.min(per_bldg_cap.saturating_sub(civ.garrison_count.min(per_bldg_cap)));
            if slots > 0 {
                garrison_candidates.insert(civ.id, slots);
            }
        }
    }

    let mut fortified_count = infantry
        .iter()
        .filter(|u| u.is_fortified() || u.is_fortifying())
        .count();
    let defending_inf_cnt = infantry
        .iter()
        .filter(|u| !mem.is_attacker(u.id))
        .count();
    let max_fortified = if rush_defense_mode {
        defending_inf_cnt.max(18)
    } else if defending_inf_cnt >= 2 {
        ((defending_inf_cnt as f32 * 0.60).ceil() as usize).clamp(2, 10)
    } else {
        ((infantry.len() as f32 * 0.35).round() as usize).clamp(1, 8)
    };

    let mut attack_group: Vec<u32> = Vec::new();
    let mut staging_group: Vec<u32> = Vec::new();
    let mut fortify_on: Vec<u32> = Vec::new();
    let mut hold_fire_on: Vec<u32> = Vec::new();
    let mut hold_fire_off: Vec<u32> = Vec::new();
    let mut garrison_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut inf_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

    for inf in &infantry {
        // 0c. Round 10 `HoldFire` Stealth Ambush Discipline:
        //     - In 2v2 (`has_teammate_inf`), BOTH `spotter_id` and `sweeper_2_id` keep `HoldFire` down
        //       to `5.5t` (preserving `42.5t` spotted Tank siege range across Eval 2's `3-0-1 = 90.7%` sweep!).
        //     - In 1v1 (`!has_teammate_inf`), when our Infantry screen is small (`<= 6`) and standing on
        //       non-Forest Open/Road terrain (`!on_forest_tile`, zero stealth!), release `HoldFire` when
        //       enemy Inf/Eng enter `16.6t` Rifle range so small 1v1 screens fire full DPS!
        let has_teammate_inf = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
        let inf_cell = obs
            .terrain
            .cell_at(inf.x.max(0.0) as u32, inf.z.max(0.0) as u32);
        let on_forest_tile = inf_cell == TerrainCell::Forest;
        let on_crops_tile = inf_cell == TerrainCell::Crops;
        let eligible_stealth_spotter = has_t2
            && !real_base_attack
            && (Some(inf.id) == mem.spotter_id
                || (Some(inf.id) == mem.sweeper_2_id && (has_teammate_inf || infantry.len() >= 7)));
        let pb_r = if has_teammate_inf { 5.5 } else { 4.8 };
        let enemy_point_blank = obs
            .enemy_units
            .iter()
            .any(|e| dist_sq(inf.x, inf.z, e.x, e.z) < pb_r * pb_r);
        let rifle_reveal_r = if on_crops_tile { 12.2 } else { 16.6 };
        let exposed_in_rifle_combat = !has_teammate_inf
            && !on_forest_tile
            && infantry.len() <= 6
            && obs.enemy_units.iter().any(|e| {
                matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer)
                    && dist_sq(inf.x, inf.z, e.x, e.z) <= rifle_reveal_r * rifle_reveal_r
            });
        let want_hold_fire =
            eligible_stealth_spotter && !enemy_point_blank && !exposed_in_rifle_combat;
        if mem.needs_hold_fire_order(inf, want_hold_fire, obs.tick) {
            if want_hold_fire {
                hold_fire_on.push(inf.id);
            } else {
                hold_fire_off.push(inf.id);
            }
        }

        // 0d. Keep Infantry clear of our own pending 15s Artillery impact zone!
        if let Some((ax, az, _)) = mem.last_artillery_strike {
            if dist_sq(inf.x, inf.z, ax, az) < 17.2 * 17.2 {
                let away_x = inf.x - ax + (home_x - ax) * 0.25;
                let away_z = inf.z - az + (home_z - az) * 0.25;
                let ad = (away_x * away_x + away_z * away_z).sqrt().max(0.5);
                let raw_x = (ax + (away_x / ad) * 19.5).clamp(6.0, obs.map_width as f32 - 6.0);
                let raw_z = (az + (away_z / ad) * 19.5).clamp(6.0, obs.map_height as f32 - 6.0);
                let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Infantry, raw_x, raw_z, 6);
                if mem.needs_move_order(inf, rx, rz, obs.tick, 14, 2.2) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::CriticalSurvival,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            x: rx,
                            z: rz,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![inf.id],
                            kind_tag: ORDER_MOVE,
                            target_id: 0,
                            x: rx,
                            z: rz,
                        },
                    ));
                }
                continue;
            }
        }

        // 1a. Enemy-Base Perimeter Observers (`observer_id` & `observer_2_id`):
        //     Hover ~25 tiles outside `opp_x, opp_z` (inside `< 48t` guard-peel zone!) and kite 10.5t
        //     whenever any combat enemy closes `< 18.2t` (strictly outside 16.0 Rifle range!).
        let is_obs_1 = Some(inf.id) == mem.observer_id;
        let is_obs_2 = Some(inf.id) == mem.observer_2_id;
        if (is_obs_1 || is_obs_2) && !real_base_attack {
            if let Some(nearest_e) = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind != UnitKind::Engineer)
                .min_by(|a, b| {
                    dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                })
            {
                let d2 = dist_sq(inf.x, inf.z, nearest_e.x, nearest_e.z);
                if d2 < 18.2 * 18.2 {
                    let away_x = (inf.x - nearest_e.x) + (home_x - inf.x) * 0.32;
                    let away_z = (inf.z - nearest_e.z) + (home_z - inf.z) * 0.32;
                    let ad = (away_x * away_x + away_z * away_z).sqrt().max(0.5);
                    let raw_x = (inf.x + (away_x / ad) * 10.8).clamp(6.0, obs.map_width as f32 - 6.0);
                    let raw_z = (inf.z + (away_z / ad) * 10.8).clamp(6.0, obs.map_height as f32 - 6.0);
                    let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Infantry, raw_x, raw_z, 6);
                    if mem.needs_move_order(inf, rx, rz, obs.tick, 12, 2.2) {
                        out_cmds.push(PrioritizedCmd::with_commit(
                            CommandPriority::CriticalSurvival,
                            PlayerCommand::Move {
                                player_id: obs.player_id,
                                unit_ids: vec![inf.id],
                                x: rx,
                                z: rz,
                                shift_queue: false,
                            },
                            CommitAction::UnitOrder {
                                unit_ids: vec![inf.id],
                                kind_tag: ORDER_MOVE,
                                target_id: 0,
                                x: rx,
                                z: rz,
                            },
                        ));
                    }
                    continue;
                }
            }

            let dx = home_x - opp_x;
            let dz = home_z - opp_z;
            let base_ang = dz.atan2(dx) + if is_obs_2 { -0.34 } else { 0.22 };
            // 27.0 Infantry vision lets observer watch the entire enemy base safely from 27.0 tiles!
            let watch_r = 27.0_f32;
            let wx = (opp_x + base_ang.cos() * watch_r).clamp(8.0, obs.map_width as f32 - 8.0);
            let wz = (opp_z + base_ang.sin() * watch_r).clamp(8.0, obs.map_height as f32 - 8.0);
            let obs_pt = find_nearby_forest_tile(obs, wx, wz, 8, &claimed_forest)
                .unwrap_or_else(|| obs.find_nearest_fair_passable(UnitKind::Infantry, wx, wz, 8));
            claimed_forest.push(obs_pt);
            if mem.needs_move_order(inf, obs_pt.0, obs_pt.1, obs.tick, 32, 2.6) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        x: obs_pt.0,
                        z: obs_pt.1,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![inf.id],
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: obs_pt.0,
                        z: obs_pt.1,
                    },
                ));
            }
            continue;
        }

        // 1b. Continuous Own-Half Derrick Sweepers (`spotter_id` + `sweeper_2_id`) & Dual-Flank Tank Forward Spotters:
        let is_sweeper_1 = Some(inf.id) == mem.spotter_id;
        let is_sweeper_2 = Some(inf.id) == mem.sweeper_2_id;
        if (is_sweeper_1 || is_sweeper_2) && !real_base_attack {
            let spot_cell = obs
                .terrain
                .cell_at(inf.x.max(0.0) as u32, inf.z.max(0.0) as u32);
            let in_forest_stealth = inf.is_hold_fire() && spot_cell == TerrainCell::Forest;
            let in_crops_stealth = inf.is_hold_fire() && spot_cell == TerrainCell::Crops;
            // In Forest (`3.2t` detect) or Crops (`12.0t` detect) with `HoldFire`, Infantry stay stealthed
            // to give our 54t Tanks and 11.25t Visible Artillery deep, uninterrupted backline vision!
            let kite_r = if in_forest_stealth {
                8.2
            } else if in_crops_stealth {
                13.8
            } else {
                17.6
            };
            let tank_backing = obs.my_units.iter().any(|t| {
                t.kind == UnitKind::Tank
                    && !t.is_docked()
                    && dist_sq(t.x, t.z, inf.x, inf.z) < 16.0 * 16.0
            });
            if let Some(nearest_e) = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind != UnitKind::Engineer)
                .min_by(|a, b| {
                    dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                })
            {
                let d2 = dist_sq(inf.x, inf.z, nearest_e.x, nearest_e.z);
                if d2 < kite_r * kite_r && (!tank_backing || in_forest_stealth) {
                    let away_x = (inf.x - nearest_e.x) + (home_x - inf.x) * 0.35;
                    let away_z = (inf.z - nearest_e.z) + (home_z - inf.z) * 0.35;
                    let ad = (away_x * away_x + away_z * away_z).sqrt().max(0.5);
                    let raw_x = (inf.x + (away_x / ad) * 10.5).clamp(6.0, obs.map_width as f32 - 6.0);
                    let raw_z = (inf.z + (away_z / ad) * 10.5).clamp(6.0, obs.map_height as f32 - 6.0);
                    let (rx, rz) = find_nearby_forest_tile(obs, raw_x, raw_z, 6, &claimed_forest)
                        .unwrap_or_else(|| {
                            obs.find_nearest_fair_passable(UnitKind::Infantry, raw_x, raw_z, 6)
                        });
                    if mem.needs_move_order(inf, rx, rz, obs.tick, 14, 2.4) {
                        out_cmds.push(PrioritizedCmd::with_commit(
                            CommandPriority::CriticalSurvival,
                            PlayerCommand::Move {
                                player_id: obs.player_id,
                                unit_ids: vec![inf.id],
                                x: rx,
                                z: rz,
                                shift_queue: false,
                            },
                            CommitAction::UnitOrder {
                                unit_ids: vec![inf.id],
                                kind_tag: ORDER_MOVE,
                                target_id: 0,
                                x: rx,
                                z: rz,
                            },
                        ));
                    }
                    continue;
                }
            }

            let sweeper_2_frontier = if is_sweeper_2 {
                pick_own_half_fow_frontier(obs, (home_x, home_z), (inf.x, inf.z), opp_flank)
            } else {
                None
            };
            let spot_for_tanks = !attacking_tanks.is_empty()
                && (is_sweeper_1 || (is_sweeper_2 && sweeper_2_frontier.is_none()));
            let desired_spot = if spot_for_tanks {
                let t_ids: Vec<u32> = attacking_tanks.iter().map(|t| t.id).collect();
                let (obj_x, obj_z) = pick_ground_combat_target(obs, mem, genome, true, true);
                let (tcx, tcz) = vanguard_tank_centroid(
                    &attacking_tanks,
                    &t_ids,
                    obj_x,
                    obj_z,
                    home_x,
                    home_z,
                );
                let dx = obj_x - tcx;
                let dz = obj_z - tcz;
                // Dual-flank stealth spotters 19.0 tiles ahead (+-22 deg off-axis): `19 + 27 = 46t` live
                // FoW spotting for 54.0-range Tank artillery with 0% LOF_BLOCKED!
                let flank_off = if is_sweeper_2 { -0.38 } else { 0.38 };
                let ang = dz.atan2(dx) + flank_off;
                let sx = (tcx + ang.cos() * 19.0).clamp(6.0, obs.map_width as f32 - 6.0);
                let sz = (tcz + ang.sin() * 19.0).clamp(6.0, obs.map_height as f32 - 6.0);
                let safe_sx = if let Some((ax, az, _)) = mem.last_artillery_strike {
                    if dist_sq(sx, sz, ax, az) < 18.0 * 18.0 {
                        (tcx + ang.cos() * 13.0).clamp(6.0, obs.map_width as f32 - 6.0)
                    } else {
                        sx
                    }
                } else {
                    sx
                };
                let safe_sz = if let Some((ax, az, _)) = mem.last_artillery_strike {
                    if dist_sq(sx, sz, ax, az) < 18.0 * 18.0 {
                        (tcz + ang.sin() * 13.0).clamp(6.0, obs.map_height as f32 - 6.0)
                    } else {
                        sz
                    }
                } else {
                    sz
                };
                find_nearby_forest_tile(obs, safe_sx, safe_sz, 10, &claimed_forest).unwrap_or_else(
                    || obs.find_nearest_fair_passable(UnitKind::Infantry, safe_sx, safe_sz, 6),
                )
            } else {
                let own_half_derricks = obs
                    .oil_derricks
                    .iter()
                    .filter(|d| {
                        dist_sq(d.x, d.z, home_x, home_z) <= dist_sq(d.x, d.z, opp_x, opp_z) * 1.02
                    })
                    .count();
                let hold_center_rush_watch =
                    !has_t2 && is_sweeper_1 && mem.enemy_rush_detected && own_half_derricks >= 1;
                let small_map = obs.map_width.min(obs.map_height) <= 210;
                // On compact 192x192 maps (`small_map`, 1 natural Derrick per side like `11019`),
                // `spotter_id` searches `flank_pref = 0` first to uncover whichever flank holds the
                // Derrick; on >= 256x256 2-Derrick maps, `spotter_id` (+1) and `sweeper_2_id` (-1)
                // sweep opposite flanks symmetrically in parallel!
                let flank_pref = if is_sweeper_2 {
                    opp_flank
                } else if small_map && own_half_derricks == 0 && mem.spotter_flank_sign == 0 {
                    0
                } else if mem.spotter_flank_sign != 0 {
                    mem.spotter_flank_sign
                } else {
                    1
                };
                let target_pt = if hold_center_rush_watch {
                    None
                } else {
                    pick_own_half_fow_frontier(obs, (home_x, home_z), (inf.x, inf.z), flank_pref)
                        .or_else(|| {
                            pick_own_half_fow_frontier(obs, (home_x, home_z), (inf.x, inf.z), 0)
                        })
                };
                if is_sweeper_1 && mem.spotter_flank_sign == 0 {
                    if let Some((tx, tz)) = target_pt {
                        let cross = (tx - home_x) * (opp_z - home_z) - (tz - home_z) * (opp_x - home_x);
                        if cross.abs() > 150.0 {
                            mem.spotter_flank_sign = if cross > 0.0 { 1 } else { -1 };
                        }
                    }
                }
                target_pt.unwrap_or_else(|| {
                    let dx = opp_x - home_x;
                    let dz = opp_z - home_z;
                    let d = (dx * dx + dz * dz).sqrt().max(1.0);
                    let trip_d = if hold_center_rush_watch {
                        (d * 0.44).clamp(36.0, 56.0)
                    } else {
                        (d * 0.42).clamp(30.0, 98.0)
                    };
                    let raw_x =
                        (home_x + (dx / d) * trip_d).clamp(8.0, obs.map_width as f32 - 8.0);
                    let raw_z =
                        (home_z + (dz / d) * trip_d).clamp(8.0, obs.map_height as f32 - 8.0);
                    find_nearby_forest_tile(obs, raw_x, raw_z, 10, &claimed_forest)
                        .unwrap_or_else(|| {
                            obs.find_nearest_fair_passable(UnitKind::Infantry, raw_x, raw_z, 8)
                        })
                })
            };
            claimed_forest.push(desired_spot);
            let (spot_cd, spot_tol, spot_prio) = if spot_for_tanks {
                (72, 5.8, CommandPriority::ArmyMovement)
            } else {
                (44, 3.0, CommandPriority::TacticalMicro)
            };
            if mem.needs_move_order(inf, desired_spot.0, desired_spot.1, obs.tick, spot_cd, spot_tol) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    spot_prio,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        x: desired_spot.0,
                        z: desired_spot.1,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![inf.id],
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: desired_spot.0,
                        z: desired_spot.1,
                    },
                ));
            }
            continue;
        }

        let is_attacker = mem.is_attacker(inf.id);
        let nearest_tank_d2 = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Tank)
            .map(|e| dist_sq(inf.x, inf.z, e.x, e.z))
            .min_by(f32::total_cmp);
        let nearest_enemy_d2 = obs
            .enemy_units
            .iter()
            .map(|e| dist_sq(inf.x, inf.z, e.x, e.z))
            .min_by(f32::total_cmp);

        // 2. Fortify / Unfortify Discipline (Round 6 weapon-range aware!):
        //    - Rifles shoot Inf/Eng at <= 16.0 tiles; Bazookas shoot Tank/Heli/Bldg at <= 28.0 tiles.
        //    - CRITICAL FIX: If our base/building is under attack (`base_under_threat`) and a Fortified
        //      Infantry has NO valid weapon target in range (e.g. enemy Bazooka squad shelling our
        //      2,000-HP Barracks from 24-28 tiles away!), unfortify IMMEDIATELY to close into 16.0 Rifle range!
        let blocking_pending_build = mem.pending_build.is_some_and(|pb| {
            let (fx, fz) = pb.kind.footprint();
            (inf.x - pb.x).abs() <= (fx as f32 * 0.5 + 1.5)
                && (inf.z - pb.z).abs() <= (fz as f32 * 0.5 + 1.5)
        });
        let has_rifle_target_in_range = obs.enemy_units.iter().any(|e| {
            matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer)
                && dist_sq(inf.x, inf.z, e.x, e.z) <= 15.8 * 15.8
        });
        let has_bazooka_target_in_range = obs.enemy_units.iter().any(|e| {
            matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter)
                && dist_sq(inf.x, inf.z, e.x, e.z) <= 27.8 * 27.8
        }) || obs.enemy_buildings.iter().any(|b| {
            b.kind.is_production() && dist_sq(inf.x, inf.z, b.x, b.z) <= 27.5 * 27.5
        });
        let has_any_weapon_target = has_rifle_target_in_range || has_bazooka_target_in_range;

        if inf.is_fortified() || inf.is_fortifying() {
            // Focus-fire enemy Helicopters or Tanks in 28.0-tile Bazooka range while staying fortified!
            if inf.is_fortified() && !blocking_pending_build {
                if let Some(heli_t) = obs
                    .enemy_units
                    .iter()
                    .filter(|e| {
                        e.kind == UnitKind::Helicopter
                            && dist_sq(inf.x, inf.z, e.x, e.z) <= 27.8 * 27.8
                    })
                    .min_by(|a, b| a.hp.total_cmp(&b.hp))
                {
                    if mem.needs_attack_order(inf, heli_t.id, obs.tick, 24) {
                        inf_attack_batches
                            .entry(heli_t.id)
                            .or_default()
                            .push(inf.id);
                    }
                    continue;
                }
            }

            // ONLY unfortify during a base attack if an enemy is ACTUALLY stationary-sieging one of our
            // buildings (< 29.5t & !is_moving, or building already < 93% HP) while we have 0 targets in range!
            // NEVER unfortify while a 29-Infantry rush wave is actively marching toward our fortified wall!
            let bldg_being_out_ranged = obs.my_buildings.iter().any(|b| {
                b.kind.is_production()
                    && (b.hp < b.max_hp * 0.93
                        || obs.enemy_units.iter().any(|e| {
                            !e.is_moving() && dist_sq(e.x, e.z, b.x, b.z) <= 29.5 * 29.5
                        }))
            });
            let out_of_range_during_base_siege = bldg_being_out_ranged
                && !inf.is_fortifying()
                && !has_any_weapon_target
                && !obs.enemy_units.iter().any(|e| {
                    e.is_moving() && dist_sq(inf.x, inf.z, e.x, e.z) <= 30.0 * 30.0
                });
            let close_base_combat = obs.enemy_units.iter().any(|e| {
                obs.my_buildings
                    .iter()
                    .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 28.0 * 28.0)
            });
            let in_defensive_zone = dist_sq(inf.x, inf.z, home_x, home_z) < 32.0 * 32.0;
            let should_unfortify = blocking_pending_build
                || out_of_range_during_base_siege
                || (is_attacker
                    && !rush_defense_mode
                    && !close_base_combat
                    && !has_any_weapon_target
                    && !inf.is_fortifying())
                || (!rush_defense_mode
                    && !base_under_threat
                    && !has_any_weapon_target
                    && !inf.is_fortifying()
                    && !in_defensive_zone);
            if !should_unfortify {
                continue;
            }
            // Round 10 `dac20ca` Auto-Packup: `Move`, `FormationMove`, `AttackMove` & `Garrison` now
            // automatically pack up fortified Infantry (`2.0s`) and execute the order! Fall through
            // directly to issue the destination order in 1 command (zero separate `Fortify(false)` APM wasted!).
            fortified_count = fortified_count.saturating_sub(1);
        }
        if blocking_pending_build {
            let (sx, sz) = mem.staging_point(obs, 11.0);
            let clear_cd = if inf.is_fortified() { 56 } else { 18 };
            if mem.needs_move_order(inf, sx, sz, obs.tick, clear_cd, 2.0) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        x: sx,
                        z: sz,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![inf.id],
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: sx,
                        z: sz,
                    },
                ));
            }
            continue;
        }

        if inf.is_fortified() || inf.is_fortifying() {
            // Unfortifying via direct movement (`should_unfortify == true`): skip re-fortifying!
            if is_attacker {
                attack_group.push(inf.id);
            } else {
                staging_group.push(inf.id);
            }
            continue;
        }

        let d_home2 = dist_sq(inf.x, inf.z, home_x, home_z);
        let near_own_half = d_home2 < 56.0 * 56.0;
        // Only fortify on the forward/lateral side of home so our rear-tucked Factory sites stay 100% clear!
        let forward_dot =
            (inf.x - home_x) * (opp_x - home_x) + (inf.z - home_z) * (opp_z - home_z);
        let not_in_rear_build_zone = forward_dot >= -25.0 || d_home2 > 18.0 * 18.0;
        // CRITICAL R6 FORTIFY RULE: Fortifying takes 3.5s during which the Infantry CANNOT SHOOT and
        // still takes 1.0x damage! NEVER start digging in while enemy Rifles are already within 17.2t
        // shooting at us (shoot back immediately instead!); dig in BEFORE enemy Rifles close < 17.2t!
        let enemy_rifles_firing_on_us = obs.enemy_units.iter().any(|e| {
            e.kind == UnitKind::Infantry && dist_sq(inf.x, inf.z, e.x, e.z) < 17.2 * 17.2
        });
        let tank_closing = !enemy_rifles_firing_on_us
            && nearest_tank_d2.is_some_and(|d2| d2 <= 27.2 * 27.2);
        let heli_closing = !enemy_rifles_firing_on_us
            && obs.enemy_units.iter().any(|e| {
                e.kind == UnitKind::Helicopter && dist_sq(inf.x, inf.z, e.x, e.z) <= 27.2 * 27.2
            });
        // Dig in when enemy Infantry are approaching at 18.5..42.0 tiles so 3.5s fortify finishes BEFORE they reach 16.0t!
        let pre_contact_brace = !is_attacker
            && near_own_half
            && not_in_rear_build_zone
            && !enemy_rifles_firing_on_us
            && nearest_enemy_d2.is_some_and(|d2| (18.2 * 18.2..=40.0 * 40.0).contains(&d2));
        // Proactive pre-contact Barracks wall at 9.5..18.5 tiles ahead (`13.8 + 16.0 = 29.8t > 28.0t` enemy Bazookas!)
        let proactive_rush_wall = !is_attacker
            && rush_defense_mode
            && !enemy_rifles_firing_on_us
            && not_in_rear_build_zone
            && (9.2 * 9.2..=18.8 * 18.8).contains(&d_home2)
            && !inf.is_moving();
        let defensive_ring_hold = !is_attacker
            && !base_under_threat
            && not_in_rear_build_zone
            && d_home2 > 8.5 * 8.5
            && d_home2 < 30.0 * 30.0
            && !inf.is_moving();

        // Fast AA Garrison shortcut: if a Heli is closing and an open Civilian Building is within 6.5t,
        // garrisoning takes <1.6s (vs 3.5s fortify) for instant 28.0-range AA Bazookas!
        let quick_aa_garrison = heli_closing
            && obs.civilian_buildings.iter().any(|c| {
                garrison_candidates.get(&c.id).copied().unwrap_or(0) > 0
                    && dist_sq(inf.x, inf.z, c.x, c.z) <= 6.5 * 6.5
            });

        if !quick_aa_garrison
            && (tank_closing
                || heli_closing
                || proactive_rush_wall
                || ((pre_contact_brace || defensive_ring_hold) && fortified_count < max_fortified))
            && mem.needs_fortify_order(inf, true, obs.tick)
        {
            fortify_on.push(inf.id);
            fortified_count += 1;
            continue;
        }

        // 3. Garrison nearby Civilian Buildings for instant 28.0-range Bazookas + building HP shield
        let allow_garrison =
            quick_aa_garrison || !is_attacker || (obs.enemy_buildings.is_empty() && !inf.is_busy);
        let garr_range = if quick_aa_garrison {
            6.5
        } else if is_attacker {
            22.0
        } else {
            42.0
        };
        if allow_garrison {
            if let Some(civ) = obs
                .civilian_buildings
                .iter()
                .filter(|c| {
                    garrison_candidates.get(&c.id).copied().unwrap_or(0) > 0
                        && dist_sq(inf.x, inf.z, c.x, c.z) < garr_range * garr_range
                })
                .min_by(|a, b| {
                    dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                })
            {
                if mem.needs_work_order(inf, civ.id, obs.tick, 35) {
                    if let Some(slots) = garrison_candidates.get_mut(&civ.id) {
                        *slots = slots.saturating_sub(1);
                    }
                    garrison_batches.entry(civ.id).or_default().push(inf.id);
                    continue;
                }
            }
        }

        // 4. Anti-Air Intercept Move: Rifles NO LONGER shoot Helicopters! If an enemy Helicopter is at
        //    27.3..42.0 tiles, step into 23.5-tile AA Bazooka range so we Fortify on the next tick!
        if let Some(heli_target) = obs
            .enemy_units
            .iter()
            .filter(|e| {
                e.kind == UnitKind::Helicopter
                    && (27.2 * 27.2..=42.0 * 42.0).contains(&dist_sq(inf.x, inf.z, e.x, e.z))
            })
            .min_by(|a, b| {
                dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
            })
        {
            let dx = heli_target.x - inf.x;
            let dz = heli_target.z - inf.z;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let step = (d - 23.0).max(3.0);
            let raw_x = (inf.x + (dx / d) * step).clamp(6.0, obs.map_width as f32 - 6.0);
            let raw_z = (inf.z + (dz / d) * step).clamp(6.0, obs.map_height as f32 - 6.0);
            let (ax, az) = obs.find_nearest_fair_passable(UnitKind::Infantry, raw_x, raw_z, 6);
            if mem.needs_move_order(inf, ax, az, obs.tick, 18, 2.4) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        x: ax,
                        z: az,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![inf.id],
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: ax,
                        z: az,
                    },
                ));
            }
            continue;
        }

        // 4b. Snipe exposed enemy Repairing Engineers within 18.5 tiles!
        if let Some(eng_target) = obs
            .enemy_units
            .iter()
            .filter(|e| {
                e.kind == UnitKind::Engineer
                    && dist_sq(inf.x, inf.z, e.x, e.z) < 18.5 * 18.5
                    && !obs.enemy_buildings.iter().any(|b| {
                        // Stay out of allied Tank splash around buildings!
                        dist_sq(e.x, e.z, b.x, b.z) < 6.5 * 6.5
                            && obs
                                .my_units
                                .iter()
                                .chain(obs.ally_units.iter())
                                .any(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, b.x, b.z) < 26.0 * 26.0)
                    })
            })
            .min_by(|a, b| {
                dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
            })
        {
            if mem.needs_attack_order(inf, eng_target.id, obs.tick, 28) {
                inf_attack_batches
                    .entry(eng_target.id)
                    .or_default()
                    .push(inf.id);
            }
            continue;
        }

        // 4c. Clear explosive blast zone (< 7.0 tiles of enemy building while allied Tanks/Helis shell it)
        if let Some(eb) = obs.enemy_buildings.iter().find(|b| {
            b.kind.is_production()
                && dist_sq(inf.x, inf.z, b.x, b.z) < 7.0 * 7.0
                && obs
                    .my_units
                    .iter()
                    .chain(obs.ally_units.iter())
                    .any(|a| {
                        matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter)
                            && dist_sq(a.x, a.z, b.x, b.z) < 28.0 * 28.0
                    })
        }) {
            let (bx, bz) = siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 11.8, true);
            if mem.needs_move_order(inf, bx, bz, obs.tick, 20, 2.2) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        x: bx,
                        z: bz,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![inf.id],
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: bx,
                        z: bz,
                    },
                ));
            }
            continue;
        }

        // 4d. Clear enemy Fortified Infantry for our Tanks! (Tank shells deal 0.095x to Fortified Inf,
        //     whereas Infantry Rifles deal full 9.8 DPS and flush dug-in Bazooka defenders!)
        if is_attacker {
            if let Some(fort_inf) = obs
                .enemy_units
                .iter()
                .filter(|e| {
                    e.kind == UnitKind::Infantry
                        && e.is_fortified()
                        && dist_sq(inf.x, inf.z, e.x, e.z) < 28.0 * 28.0
                })
                .min_by(|a, b| {
                    let sa = a.hp * 0.4 + dist_sq(inf.x, inf.z, a.x, a.z).sqrt();
                    let sb = b.hp * 0.4 + dist_sq(inf.x, inf.z, b.x, b.z).sqrt();
                    sa.total_cmp(&sb)
                })
            {
                if mem.needs_attack_order(inf, fort_inf.id, obs.tick, 24) {
                    inf_attack_batches
                        .entry(fort_inf.id)
                        .or_default()
                        .push(inf.id);
                }
                continue;
            }
        }

        // 4e. Bazooka building siege ONLY when no allied Tanks are already shelling it (note: requires Fortify or 3s stationary!)
        if is_attacker && nearest_enemy_d2.is_none_or(|d2| d2 > 17.5 * 17.5) {
            if let Some(eb) = obs
                .enemy_buildings
                .iter()
                .filter(|b| {
                    b.kind.is_production()
                        && dist_sq(inf.x, inf.z, b.x, b.z) < 46.0 * 46.0
                        && !obs
                            .my_units
                            .iter()
                            .chain(obs.ally_units.iter())
                            .any(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, b.x, b.z) < 53.0 * 53.0)
                })
                .min_by(|a, b| {
                    dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                })
            {
                if dist_sq(inf.x, inf.z, eb.x, eb.z) <= 26.5 * 26.5
                    && not_in_rear_build_zone
                    && mem.needs_fortify_order(inf, true, obs.tick)
                {
                    fortify_on.push(inf.id);
                    fortified_count += 1;
                } else if mem.needs_attack_order(inf, eb.id, obs.tick, 40) {
                    inf_attack_batches.entry(eb.id).or_default().push(inf.id);
                }
                continue;
            }
        }

        // 5. Group maneuver or Forest-cover staging
        if is_attacker {
            attack_group.push(inf.id);
        } else {
            staging_group.push(inf.id);
        }
    }

    if !hold_fire_on.is_empty() {
        out_cmds.push(PrioritizedCmd::with_commit(
            CommandPriority::TacticalMicro,
            PlayerCommand::HoldFire {
                player_id: obs.player_id,
                unit_ids: hold_fire_on.clone(),
                enable: Some(true),
            },
            CommitAction::HoldFireOrder {
                unit_ids: hold_fire_on,
                enable: true,
            },
        ));
    }
    if !hold_fire_off.is_empty() {
        out_cmds.push(PrioritizedCmd::with_commit(
            CommandPriority::CriticalSurvival,
            PlayerCommand::HoldFire {
                player_id: obs.player_id,
                unit_ids: hold_fire_off.clone(),
                enable: Some(false),
            },
            CommitAction::HoldFireOrder {
                unit_ids: hold_fire_off,
                enable: false,
            },
        ));
    }
    if !fortify_on.is_empty() {
        out_cmds.push(PrioritizedCmd::with_commit(
            CommandPriority::CriticalSurvival,
            PlayerCommand::Fortify {
                player_id: obs.player_id,
                unit_ids: fortify_on.clone(),
                enable: Some(true),
                shift_queue: false,
            },
            CommitAction::UnitOrder {
                unit_ids: fortify_on,
                kind_tag: ORDER_FORTIFY,
                target_id: 1,
                x: 0.0,
                z: 0.0,
            },
        ));
    }
    for (bid, uids) in garrison_batches {
        out_cmds.push(PrioritizedCmd::with_commit(
            CommandPriority::TacticalMicro,
            PlayerCommand::Garrison {
                player_id: obs.player_id,
                unit_ids: uids.clone(),
                building_id: bid,
                shift_queue: false,
            },
            CommitAction::UnitOrder {
                unit_ids: uids,
                kind_tag: ORDER_WORK,
                target_id: bid,
                x: 0.0,
                z: 0.0,
            },
        ));
    }
    for (tid, uids) in inf_attack_batches {
        out_cmds.push(PrioritizedCmd::with_commit(
            CommandPriority::TacticalMicro,
            PlayerCommand::AttackEntity {
                player_id: obs.player_id,
                unit_ids: uids.clone(),
                target_id: tid,
                shift_queue: false,
            },
            CommitAction::UnitOrder {
                unit_ids: uids,
                kind_tag: ORDER_ATTACK,
                target_id: tid,
                x: 0.0,
                z: 0.0,
            },
        ));
    }

    if !attack_group.is_empty() {
        // Combined-Arms Forward Screen & Mobile SAM Escort:
        // When marching with friendly attacking Tanks (and not inside an enemy building's 26-tile splash zone),
        // lead 3.6 tiles AHEAD of our Tank spearhead so our 5-8 Infantry screen spots 20..24t Tank targets,
        // blocks enemy Tank crush, and shreds Helicopters/Bazookas before they reach our Tanks!
        let (obj_x, obj_z) = pick_ground_combat_target(obs, mem, genome, false, true);
        let near_enemy_bldg = !attacking_tanks.is_empty()
            && obs.enemy_buildings.iter().any(|b| {
                b.kind.is_production()
                    && attacking_tanks
                        .iter()
                        .any(|t| dist_sq(t.x, t.z, b.x, b.z) < 28.0 * 28.0)
            });
        let escort_tank_spearhead = !attacking_tanks.is_empty()
            && (mem.enemy_has_active_air(obs.tick) || !near_enemy_bldg);
        let (tx, tz) = if escort_tank_spearhead {
            let t_ids: Vec<u32> = attacking_tanks.iter().map(|t| t.id).collect();
            let (tcx, tcz) = vanguard_tank_centroid(
                &attacking_tanks,
                &t_ids,
                obj_x,
                obj_z,
                home_x,
                home_z,
            );
            let dx = obj_x - tcx;
            let dz = obj_z - tcz;
            // Hold a steady +-28 deg off-axis flank 10.5 tiles ahead (NEVER zig-zagging across our own
            // Tanks' central barrels every 9s, which previously wasted ~10 APM and caused LOF_BLOCKED!):
            let wing_sign = if obs.player_id.is_multiple_of(2) { 0.48 } else { -0.48 };
            let ang = dz.atan2(dx) + wing_sign;
            let lead_x = (tcx + ang.cos() * 10.5).clamp(6.0, obs.map_width as f32 - 6.0);
            let lead_z = (tcz + ang.sin() * 10.5).clamp(6.0, obs.map_height as f32 - 6.0);
            obs.find_nearest_fair_passable(UnitKind::Infantry, lead_x, lead_z, 6)
        } else {
            (obj_x, obj_z)
        };
        let filtered: Vec<u32> = attack_group
            .into_iter()
            .filter(|&id| {
                infantry
                    .iter()
                    .find(|u| u.id == id)
                    .is_some_and(|u| {
                        let cd = if u.is_fortified() { 58 } else { 44 };
                        mem.needs_move_order(u, tx, tz, obs.tick, cd, 3.8)
                    })
            })
            .collect();
        if !filtered.is_empty() {
            if filtered.len() >= 3 && !obs.enemy_units.is_empty() {
                let (cx, cz) = unit_group_centroid(&infantry, &filtered, home_x, home_z);
                let dx = tx - cx;
                let dz = tz - cz;
                let d = (dx * dx + dz * dz).sqrt().max(1.0);
                let facing = dz.atan2(dx);
                let (fx, fz) = if d > 13.0 && d < 36.0 {
                    let raw_x = (tx - (dx / d) * 11.8).clamp(5.0, obs.map_width as f32 - 5.0);
                    let raw_z = (tz - (dz / d) * 11.8).clamp(5.0, obs.map_height as f32 - 5.0);
                    obs.find_nearest_fair_passable(UnitKind::Infantry, raw_x, raw_z, 6)
                } else {
                    (tx, tz)
                };
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::ArmyMovement,
                    PlayerCommand::FormationMove {
                        player_id: obs.player_id,
                        unit_ids: filtered.clone(),
                        center_x: fx,
                        center_z: fz,
                        facing_rad: facing,
                        spacing: 3.0,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: filtered,
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: fx,
                        z: fz,
                    },
                ));
            } else {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::ArmyMovement,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: filtered.clone(),
                        x: tx,
                        z: tz,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: filtered,
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: tx,
                        z: tz,
                    },
                ));
            }
        }
    }

    if !staging_group.is_empty() {
        let (base_tx, base_tz) = pick_ground_combat_target(obs, mem, genome, false, false);
        // Snap defensive staging to nearby Forest cover if available when base is calm!
        let (tx, tz) = if !base_under_threat {
            find_nearby_forest_tile(obs, base_tx, base_tz, 9, &claimed_forest)
                .unwrap_or((base_tx, base_tz))
        } else {
            (base_tx, base_tz)
        };
        let filtered: Vec<u32> = staging_group
            .into_iter()
            .filter(|&id| {
                infantry
                    .iter()
                    .find(|u| u.id == id)
                    .is_some_and(|u| {
                        let cd = if u.is_fortified() { 58 } else { 52 };
                        mem.needs_move_order(u, tx, tz, obs.tick, cd, 4.0)
                    })
            })
            .collect();
        if !filtered.is_empty() {
            if filtered.len() >= 3 && !base_under_threat {
                let facing = (tz - home_z).atan2(tx - home_x);
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::ArmyMovement,
                    PlayerCommand::FormationMove {
                        player_id: obs.player_id,
                        unit_ids: filtered.clone(),
                        center_x: tx,
                        center_z: tz,
                        facing_rad: facing,
                        spacing: 3.0,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: filtered,
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: tx,
                        z: tz,
                    },
                ));
            } else {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::ArmyMovement,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: filtered.clone(),
                        x: tx,
                        z: tz,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: filtered,
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: tx,
                        z: tz,
                    },
                ));
            }
        }
    }
}

/// Tank micro:
/// - Damaged front-line Tank micro-pullback behind healthy allies (preserves 40.8 DPS & denies 200 scrap!)
/// - Safe Engineer/Infantry crush + active enemy-side scrap crush denial
/// - Anti-Bazooka 20-tile kiting (24.0 cannon vs 13.0 bazooka!)
/// - Repair-Engineer priority sniping & lowest-HP enemy Tank Lanchester focus-fire
/// - 21.4-tile spotted artillery siege concave (outranges 18.0 enemy building vision & 20.0 Tank vision!)
pub fn micro_tanks(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    params: &Params,
    out_cmds: &mut Vec<PrioritizedCmd>,
) {
    // 0a. Emergency EjectDocked Rescue: eject any docked Tank immediately if its Factory is
    //     endangered (< 42% HP, or < 70% HP with enemies <= 24t) or urgently needed in a base breach!
    let base_intruders = obs
        .enemy_units
        .iter()
        .filter(|e| {
            e.kind != UnitKind::Engineer
                && obs.my_buildings.iter().any(|b| {
                    b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 28.0 * 28.0
                })
        })
        .count();
    for fac in &obs.my_buildings {
        if fac.kind == BuildingKind::Factory && fac.is_complete() && fac.is_repairing_unit() {
            let enemy_close = obs
                .enemy_units
                .iter()
                .any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, fac.x, fac.z) < 24.0 * 24.0);
            let docked_healed_enough = obs.my_units.iter().any(|u| {
                u.kind == UnitKind::Tank
                    && u.is_docked()
                    && u.hp >= u.max_hp * 0.76
                    && dist_sq(u.x, u.z, fac.x, fac.z) < 8.0 * 8.0
            });
            if fac.hp < fac.max_hp * 0.42
                || (fac.hp < fac.max_hp * 0.70 && enemy_close)
                || (base_intruders >= 3 && docked_healed_enough)
            {
                out_cmds.push(PrioritizedCmd::new(
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::EjectDocked {
                        player_id: obs.player_id,
                        building_id: fac.id,
                    },
                ));
            }
        }
    }

    // Active (non-docked) Tanks eligible for battlefield micro
    let tanks: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .collect();
    if tanks.is_empty() {
        return;
    }

    let (home_x, home_z) = mem.home(obs);
    let (vanguard_obj_x, vanguard_obj_z) = pick_ground_combat_target(obs, mem, genome, true, true);
    let team_tanks: Vec<ObservedUnit> = tanks
        .iter()
        .copied()
        .chain(
            obs.ally_units
                .iter()
                .copied()
                .filter(|u| u.kind == UnitKind::Tank && !u.is_docked()),
        )
        .collect();
    let team_tank_ids: Vec<u32> = team_tanks.iter().map(|t| t.id).collect();
    let (all_tcx, all_tcz) = vanguard_tank_centroid(
        &team_tanks,
        &team_tank_ids,
        vanguard_obj_x,
        vanguard_obj_z,
        home_x,
        home_z,
    );

    // Free, safe own Factories available for 70 HP/s Dock Repair to 100% HP (`RepairAtBuilding`)
    let mut free_factories: Vec<&ObservedBuilding> = obs
        .my_buildings
        .iter()
        .filter(|b| {
            b.kind == BuildingKind::Factory
                && b.is_complete()
                && !b.is_repairing_unit()
                && b.hp > b.max_hp * 0.58
                && !obs.enemy_units.iter().any(|e| {
                    e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, b.x, b.z) < 25.0 * 25.0
                })
                && !mem.docking_vehicles.values().any(|&(bid, _)| bid == b.id)
        })
        .collect();

    // Army-wide synchronized 54.0-tile focus-fire target (skipping enemy Tanks obscured inside SmokeClouds!):
    let shared_focus_tank_id = obs
        .enemy_units
        .iter()
        .filter(|e| {
            e.kind == UnitKind::Tank
                && dist_sq(all_tcx, all_tcz, e.x, e.z) < 56.0 * 56.0
                && !obs
                    .smoke_clouds
                    .iter()
                    .any(|s| s.remaining_sec > 0.5 && dist_sq(e.x, e.z, s.x, s.z) < s.radius * s.radius)
        })
        .min_by(|a, b| {
            let sa = (a.hp / a.max_hp.max(1.0)) * 38.0 + dist_sq(all_tcx, all_tcz, a.x, a.z).sqrt() * 0.42;
            let sb = (b.hp / b.max_hp.max(1.0)) * 38.0 + dist_sq(all_tcx, all_tcz, b.x, b.z).sqrt() * 0.42;
            sa.total_cmp(&sb)
        })
        .map(|e| e.id);

    let mut attack_tanks: Vec<u32> = Vec::new();
    let mut staging_tanks: Vec<u32> = Vec::new();
    let mut tank_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut eng_snipes_assigned = 0usize;

    for tank in &tanks {
        let is_attacker = mem.is_attacker(tank.id);
        let active_regroup_retreat =
            obs.tick < mem.regroup_until_tick && dist_sq(tank.x, tank.z, home_x, home_z) > 58.0 * 58.0;

        // 0b. Keep Tanks clear of our own pending 15s Artillery impact zone!
        if let Some((ax, az, _)) = mem.last_artillery_strike {
            if dist_sq(tank.x, tank.z, ax, az) < 17.8 * 17.8 {
                let away_x = tank.x - ax + (home_x - ax) * 0.25;
                let away_z = tank.z - az + (home_z - az) * 0.25;
                let ad = (away_x * away_x + away_z * away_z).sqrt().max(0.5);
                let raw_x = (ax + (away_x / ad) * 20.5).clamp(5.0, obs.map_width as f32 - 5.0);
                let raw_z = (az + (away_z / ad) * 20.5).clamp(5.0, obs.map_height as f32 - 5.0);
                let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 6);
                if mem.needs_move_order(tank, rx, rz, obs.tick, 14, 2.2) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::CriticalSurvival,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![tank.id],
                            x: rx,
                            z: rz,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![tank.id],
                            kind_tag: ORDER_MOVE,
                            target_id: 0,
                            x: rx,
                            z: rz,
                        },
                    ));
                }
                continue;
            }
        }

        // 0c. Continue in-flight Factory Dock Repair order without interrupting it!
        if let Some(&(bid, issued_t)) = mem.docking_vehicles.get(&tank.id) {
            if let Some(fac) = obs.my_buildings.iter().find(|b| b.id == bid && b.is_complete()) {
                if !fac.is_repairing_unit()
                    && obs.tick.saturating_sub(issued_t) > 140
                    && !tank.is_busy
                    && !tank.is_moving()
                {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::CriticalSurvival,
                        PlayerCommand::RepairAtBuilding {
                            player_id: obs.player_id,
                            unit_ids: vec![tank.id],
                            building_id: fac.id,
                            shift_queue: false,
                        },
                        CommitAction::DockingVehicle {
                            unit_id: tank.id,
                            bldg_id: fac.id,
                            x: fac.x,
                            z: fac.z,
                        },
                    ));
                }
                continue;
            }
        }

        // Nearest unsmoked enemy Tank distance (for 1.65x rear-armor turn safety!)
        let nearest_enemy_tank = obs
            .enemy_units
            .iter()
            .filter(|e| {
                e.kind == UnitKind::Tank
                    && !obs.smoke_clouds.iter().any(|s| {
                        s.remaining_sec > 0.5
                            && (dist_sq(e.x, e.z, s.x, s.z) < s.radius * s.radius
                                || dist_sq(tank.x, tank.z, s.x, s.z) < s.radius * s.radius)
                    })
            })
            .min_by(|a, b| {
                dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))
            });
        let nearest_enemy_tank_d = nearest_enemy_tank
            .map(|e| dist_sq(tank.x, tank.z, e.x, e.z).sqrt())
            .unwrap_or(999.0);
        // True when an unsmoked enemy Tank is within 51.5t cannon reach AND enemy vision (self 30t or
        // enemy spotter/structure) lights up our Tank — turning 180 deg here flips 0.65x front glacis
        // to 1.65x rear armor (2.54x incoming damage!), so NEVER spin our rear to live enemy Tank fire!
        let spotted_for_enemy_cannons = nearest_enemy_tank_d <= 31.8
            || obs.enemy_units.iter().any(|e| {
                let vr = match e.kind {
                    UnitKind::Infantry => 28.0,
                    UnitKind::Helicopter => 40.0,
                    UnitKind::Engineer => 22.5,
                    UnitKind::Tank => 31.8,
                };
                dist_sq(tank.x, tank.z, e.x, e.z) <= vr * vr
            })
            || obs
                .enemy_buildings
                .iter()
                .any(|b| dist_sq(tank.x, tank.z, b.x, b.z) <= 21.0 * 21.0)
            || obs
                .oil_derricks
                .iter()
                .any(|d| d.team != obs.team_id && d.team != NEUTRAL_ID && dist_sq(tank.x, tank.z, d.x, d.z) <= 11.5 * 11.5);
        let live_enemy_cannon_on_us = nearest_enemy_tank_d < 51.5 && spotted_for_enemy_cannons;

        // 0d. Factory Dock Repair (`RepairAtBuilding`: 70 HP/s to 100% HP = $600 swing per saved Tank!):
        //     - Map-wide combat dock (`< combat_dock_hp` up to `245t`) ONLY when rear-armor-safe (`!live_enemy_cannon_on_us`,
        //       e.g. out of 51.5t range, unspotted > 31.8t behind screen, SmokeCloud-screened, OR Factory right behind <= 18t!).
        //     - Between-wave top-off (`< 72%` HP) when near Factory (`<= 44t`) with no close enemies.
        if !free_factories.is_empty() && (team_tanks.len() >= 2 || nearest_enemy_tank_d >= 54.5) {
            let rear_safe_for_dock = !live_enemy_cannon_on_us
                || free_factories
                    .iter()
                    .any(|f| dist_sq(tank.x, tank.z, f.x, f.z) <= 18.0 * 18.0);
            let want_combat_dock = tank.hp < tank.max_hp * params.combat_dock_hp
                && rear_safe_for_dock
                && free_factories
                    .iter()
                    .any(|f| dist_sq(tank.x, tank.z, f.x, f.z) <= 245.0 * 245.0);
            let want_topoff_dock = tank.hp < tank.max_hp * 0.72
                && nearest_enemy_tank_d >= 54.5
                && !obs
                    .enemy_units
                    .iter()
                    .any(|e| dist_sq(tank.x, tank.z, e.x, e.z) < 30.0 * 30.0)
                && free_factories
                    .iter()
                    .any(|f| dist_sq(tank.x, tank.z, f.x, f.z) <= 44.0 * 44.0);
            if want_combat_dock || want_topoff_dock {
                let best_idx = free_factories
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        dist_sq(tank.x, tank.z, a.x, a.z)
                            .total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))
                    })
                    .map(|(i, _)| i)
                    .unwrap();
                let fac = free_factories.swap_remove(best_idx);
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::RepairAtBuilding {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        building_id: fac.id,
                        shift_queue: false,
                    },
                    CommitAction::DockingVehicle {
                        unit_id: tank.id,
                        bldg_id: fac.id,
                        x: fac.x,
                        z: fac.z,
                    },
                ));
                continue;
            }
        }

        // 0e. Step healthy offensive Tanks out of active SmokeClouds (smoke clamps cannon range from 54t -> 3.5t!)
        if tank.hp >= tank.max_hp * 0.52 {
            if let Some(sc) = obs.smoke_clouds.iter().find(|s| {
                s.remaining_sec > 1.0
                    && dist_sq(tank.x, tank.z, s.x, s.z) < (s.radius + 0.6).powi(2)
            }) {
                let lat_x = -(home_z - sc.z);
                let lat_z = home_x - sc.x;
                let ld = (lat_x * lat_x + lat_z * lat_z).sqrt().max(1.0);
                let side = if tank.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                let raw_x = (sc.x + (lat_x / ld) * side * (sc.radius + 2.8))
                    .clamp(5.0, obs.map_width as f32 - 5.0);
                let raw_z = (sc.z + (lat_z / ld) * side * (sc.radius + 2.8))
                    .clamp(5.0, obs.map_height as f32 - 5.0);
                let (ox, oz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 6);
                if mem.needs_move_order(tank, ox, oz, obs.tick, 16, 2.2) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::TacticalMicro,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![tank.id],
                            x: ox,
                            z: oz,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![tank.id],
                            kind_tag: ORDER_MOVE,
                            target_id: 0,
                            x: ox,
                            z: oz,
                        },
                    ));
                }
                continue;
            }
        }

        // 0f. Front-Glacis-Preserving (`0.65x`!) Two-Tier Wounded Step-Back:
        //     - Moderate damage (`35%..49.5%` HP): step back to `46.2t` (STILL INSIDE `54.0t` CANNON RANGE
        //       so our Tank keeps firing 40.8 DPS in the 4v4!!), behind healthy front-row Tanks and outside
        //       `30.0t` enemy Tank self-vision where `field_medic_id` heals it live at `28 HP/s`!
        //     - Critical damage (`< 35%` HP): step all the way out to `56.2t` for safe Factory Dock / Medic!
        if tank.hp < tank.max_hp * 0.47 {
            mem.wounded_tank_until.insert(tank.id, obs.tick + 80);
        }
        // CRITICAL REAR-ARMOR RULE: Driving backward turns the hull 180 deg (`0.65x` -> `1.65x` = 2.54x dmg)!
        // Only step back when `!live_enemy_cannon_on_us` (unspotted > 31.8t behind front row, smoked, or vs Bazookas only)!
        let is_wounded_pullback = tank.hp < tank.max_hp * 0.495
            && !live_enemy_cannon_on_us
            && mem
                .wounded_tank_until
                .get(&tank.id)
                .is_some_and(|&until| obs.tick < until);
        if is_wounded_pullback {
            let healthy_ally_tank = team_tanks.iter().any(|o| {
                o.id != tank.id
                    && o.hp > o.max_hp * 0.54
                    && dist_sq(o.x, o.z, tank.x, tank.z) < 34.0 * 34.0
            });
            if healthy_ally_tank {
                let tank_standoff = if tank.hp < tank.max_hp * 0.35 {
                    56.2_f32
                } else {
                    46.2_f32
                };
                let pullback_threat = if let Some(et) = nearest_enemy_tank {
                    if nearest_enemy_tank_d < tank_standoff - 1.2 {
                        Some((et.x, et.z, tank_standoff))
                    } else {
                        None
                    }
                } else {
                    obs.enemy_units
                        .iter()
                        .filter(|e| {
                            e.kind == UnitKind::Infantry
                                && (e.is_fortified() || (!e.is_moving() && !e.is_fortifying()))
                                && dist_sq(tank.x, tank.z, e.x, e.z) < 31.2 * 31.2
                        })
                        .min_by(|a, b| {
                            dist_sq(tank.x, tank.z, a.x, a.z)
                                .total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))
                        })
                        .map(|inf_e| (inf_e.x, inf_e.z, 33.8_f32))
                };
                if let Some((th_x, th_z, safe_standoff)) = pullback_threat {
                    let away_x = (tank.x - th_x) + (home_x - tank.x) * 0.28;
                    let away_z = (tank.z - th_z) + (home_z - tank.z) * 0.28;
                    let ad = (away_x * away_x + away_z * away_z).sqrt().max(0.5);
                    let raw_x = (th_x + (away_x / ad) * safe_standoff)
                        .clamp(5.0, obs.map_width as f32 - 5.0);
                    let raw_z = (th_z + (away_z / ad) * safe_standoff)
                        .clamp(5.0, obs.map_height as f32 - 5.0);
                    let (kx, kz) =
                        obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 6);
                    let face_enemy = (th_z - kz).atan2(th_x - kx);
                    if mem.needs_move_order(tank, kx, kz, obs.tick, 18, 2.6) {
                        out_cmds.push(PrioritizedCmd::with_commit(
                            CommandPriority::CriticalSurvival,
                            PlayerCommand::FormationMove {
                                player_id: obs.player_id,
                                unit_ids: vec![tank.id],
                                center_x: kx,
                                center_z: kz,
                                facing_rad: face_enemy,
                                spacing: 4.4,
                                shift_queue: false,
                            },
                            CommitAction::UnitOrder {
                                unit_ids: vec![tank.id],
                                kind_tag: ORDER_MOVE,
                                target_id: 0,
                                x: kx,
                                z: kz,
                            },
                        ));
                    }
                    continue;
                }
            }
        }

        // 0g. Instant `UNIT_FLAG_LOF_BLOCKED` Lateral Concave Sidestep (`tank.is_lof_blocked()`):
        let lof_ready_to_sidestep = tank.is_lof_blocked()
            && (!tank.is_moving()
                || mem.last_unit_order.get(&tank.id).is_some_and(|o| {
                    o.kind_tag == ORDER_ATTACK && obs.tick.saturating_sub(o.tick) >= 18
                }));
        if lof_ready_to_sidestep {
            let ref_target = nearest_enemy_tank
                .map(|e| (e.x, e.z))
                .or_else(|| {
                    obs.enemy_buildings
                        .iter()
                        .filter(|b| b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 55.0 * 55.0)
                        .min_by(|a, b| dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z)))
                        .map(|b| (b.x, b.z))
                })
                .unwrap_or((vanguard_obj_x, vanguard_obj_z));
            let fdx = ref_target.0 - tank.x;
            let fdz = ref_target.1 - tank.z;
            let fd = (fdx * fdx + fdz * fdz).sqrt().max(1.0);
            let face_enemy = fdz.atan2(fdx);
            let perp_x = -fdz / fd;
            let perp_z = fdx / fd;
            let blocker_cross = obs
                .my_units
                .iter()
                .chain(obs.ally_units.iter())
                .filter(|o| o.id != tank.id && !o.kind.is_air() && !o.is_docked() && dist_sq(o.x, o.z, tank.x, tank.z) < 9.5 * 9.5)
                .min_by(|a, b| dist_sq(a.x, a.z, tank.x, tank.z).total_cmp(&dist_sq(b.x, b.z, tank.x, tank.z)))
                .map(|b| (b.x - tank.x) * perp_x + (b.z - tank.z) * perp_z);
            let side = if let Some(bc) = blocker_cross {
                if bc > 0.05 { -1.0 } else if bc < -0.05 { 1.0 } else if tank.id.is_multiple_of(2) { 1.0 } else { -1.0 }
            } else if tank.id.is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let raw_x = (tank.x + perp_x * side * 5.0 + (fdx / fd) * 0.8)
                .clamp(5.0, obs.map_width as f32 - 5.0);
            let raw_z = (tank.z + perp_z * side * 5.0 + (fdz / fd) * 0.8)
                .clamp(5.0, obs.map_height as f32 - 5.0);
            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 5);
            if mem.needs_move_order(tank, sx, sz, obs.tick, 34, 2.2) {
                mem.lof_sidestep_until.insert(tank.id, obs.tick + 22);
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::TacticalMicro,
                    PlayerCommand::FormationMove {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        center_x: sx,
                        center_z: sz,
                        facing_rad: face_enemy,
                        spacing: 4.6,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![tank.id],
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: sx,
                        z: sz,
                    },
                ));
                continue;
            }
        }

        // 1. Opportunistic Safe Crush on unfortified enemy Engineers / isolated Infantry
        let crush_r2 = 14.0 * 14.0;
        let crush_victim = if tank.hp >= tank.max_hp * 0.52 {
            obs.enemy_units
                .iter()
                .filter(|e| {
                    let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                    if !matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer)
                        || e.is_fortified()
                        || (e.is_fortifying() && d2 >= 7.5 * 7.5)
                        || e.is_garrisoned()
                        || d2 >= crush_r2
                        || !obs.terrain.is_terrain_passable(UnitKind::Tank, e.x, e.z)
                    {
                        return false;
                    }
                    let hostile_inf_around = obs
                        .enemy_units
                        .iter()
                        .filter(|o| {
                            o.kind == UnitKind::Infantry
                                && !o.is_garrisoned()
                                && dist_sq(o.x, o.z, e.x, e.z) < 14.0 * 14.0
                        })
                        .count();
                    // Never crush-dive into 2+ unfortified Bazooka Infantry!
                    if hostile_inf_around >= 2 {
                        return false;
                    }
                    let enemy_tanks_guarding = obs.enemy_units.iter().any(|o| {
                        o.kind == UnitKind::Tank && dist_sq(o.x, o.z, e.x, e.z) < 18.0 * 18.0
                    });
                    if enemy_tanks_guarding && e.kind != UnitKind::Engineer {
                        return false;
                    }
                    // Never drive into friendly splash zone around a building being shelled
                    !obs.enemy_buildings.iter().any(|eb| {
                        eb.kind.is_production()
                            && dist_sq(e.x, e.z, eb.x, eb.z) < 6.0 * 6.0
                            && tanks
                                .iter()
                                .filter(|a| dist_sq(a.x, a.z, eb.x, eb.z) < 26.0 * 26.0)
                                .count()
                                >= 2
                    })
                })
                .min_by(|a, b| {
                    let sa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt()
                        * if a.kind == UnitKind::Engineer { 0.72 } else { 1.0 };
                    let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt()
                        * if b.kind == UnitKind::Engineer { 0.72 } else { 1.0 };
                    sa.total_cmp(&sb)
                })
        } else {
            None
        };

        if let Some(victim) = crush_victim {
            let dx = victim.x - tank.x;
            let dz = victim.z - tank.z;
            let d = (dx * dx + dz * dz).sqrt().max(0.5);
            let mut target = (victim.x, victim.z);
            for over in [2.4_f32, 1.3, 0.7] {
                let ox = (victim.x + (dx / d) * over).clamp(4.0, obs.map_width as f32 - 4.0);
                let oz = (victim.z + (dz / d) * over).clamp(4.0, obs.map_height as f32 - 4.0);
                if obs.terrain.is_terrain_passable(UnitKind::Tank, ox, oz) {
                    target = (ox, oz);
                    break;
                }
            }
            if mem.needs_move_order(tank, target.0, target.1, obs.tick, 10, 1.4) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        x: target.0,
                        z: target.1,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![tank.id],
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: target.0,
                        z: target.1,
                    },
                ));
            }
            continue;
        }

        // 1a. Anti-Bazooka Range-Advantage Step-Back (`54.0t` Tank Cannon vs `28.0t` Enemy Bazookas!):
        //     NEVER stand at `20..27t` inside `3+` enemy Bazookas (`100+ DPS`) while fighting enemy Tanks!
        //     Step back to `32.2t` via `0.65x`-facing `FormationMove` whenever doing so drops enemy
        //     Bazookas to 0 DPS while keeping enemy Tanks/buildings inside our `54.0t` cannon range!
        let defending_own_bldg = obs
            .my_buildings
            .iter()
            .chain(obs.ally_buildings.iter())
            .any(|b| b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 26.0 * 26.0);
        let enemy_bldg_in_cannon = obs.enemy_buildings.iter().any(|b| {
            b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 53.0 * 53.0
        });
        let has_teammate_t = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
        let ally_tank_r = if has_teammate_t { 34.0 } else { 24.0 };
        let local_ally_tanks = team_tanks
            .iter()
            .filter(|o| dist_sq(o.x, o.z, tank.x, tank.z) < ally_tank_r * ally_tank_r)
            .count()
            .max(1);
        let mut threat_sum_x = 0.0_f32;
        let mut threat_sum_z = 0.0_f32;
        let mut close_bazooka_cnt = 0usize;
        for e in &obs.enemy_units {
            if e.kind == UnitKind::Infantry && !e.is_garrisoned() {
                let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                let active_bazooka = e.is_fortified() || (!e.is_moving() && !e.is_fortifying());
                if active_bazooka && d2 < 28.4 * 28.4 {
                    threat_sum_x += e.x;
                    threat_sum_z += e.z;
                    close_bazooka_cnt += 1;
                }
            }
        }
        for &cid in mem.contested_civ_buildings.keys() {
            if let Some(c) = obs.civilian_buildings.iter().find(|b| b.id == cid) {
                let civ_extra = ((c.footprint_x.max(c.footprint_z) as f32) - 3.0).max(0.0) * 0.5;
                let max_r = 28.6 + civ_extra;
                if dist_sq(tank.x, tank.z, c.x, c.z) < max_r * max_r {
                    threat_sum_x += c.x * 2.0;
                    threat_sum_z += c.z * 2.0;
                    close_bazooka_cnt += 2;
                }
            }
        }
        let vis_enemy_tanks_all = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Tank)
            .count();
        let overwhelming_armor_here = (team_tanks.len() >= 4
            && vis_enemy_tanks_all == 0
            && close_bazooka_cnt <= team_tanks.len())
            || (team_tanks.len() >= 6 && team_tanks.len() >= vis_enemy_tanks_all * 2 + 2);
        if !defending_own_bldg
            && !overwhelming_armor_here
            && !live_enemy_cannon_on_us
            && close_bazooka_cnt >= 2
        {
            let ex = threat_sum_x / (close_bazooka_cnt as f32);
            let ez = threat_sum_z / (close_bazooka_cnt as f32);
            let away_x = (tank.x - ex) + (home_x - tank.x) * 0.30;
            let away_z = (tank.z - ez) + (home_z - tank.z) * 0.30;
            let ad = (away_x * away_x + away_z * away_z).sqrt().max(0.5);
            let raw_x = (ex + (away_x / ad) * 32.4).clamp(5.0, obs.map_width as f32 - 5.0);
            let raw_z = (ez + (away_z / ad) * 32.4).clamp(5.0, obs.map_height as f32 - 5.0);
            let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 6);
            let keeps_enemy_tank_in_cannon = nearest_enemy_tank.is_none_or(|et| {
                dist_sq(kx, kz, et.x, et.z) <= 51.5 * 51.5
            });
            let allow_bldg_standoff_step = if has_teammate_t {
                !enemy_bldg_in_cannon
            } else {
                !enemy_bldg_in_cannon
                    || obs.enemy_buildings.iter().any(|b| {
                        b.kind.is_production() && dist_sq(kx, kz, b.x, b.z) <= 52.0 * 52.0
                    })
            };
            let heavy_bazooka_override = if has_teammate_t {
                close_bazooka_cnt >= 5 && close_bazooka_cnt >= local_ally_tanks * 2
            } else {
                close_bazooka_cnt >= 4 && close_bazooka_cnt >= local_ally_tanks + 2
            };
            let should_step_out_of_bazookas = (allow_bldg_standoff_step
                && nearest_enemy_tank_d >= 49.0
                && close_bazooka_cnt >= 2)
                || (close_bazooka_cnt >= 3
                    && allow_bldg_standoff_step
                    && keeps_enemy_tank_in_cannon)
                || heavy_bazooka_override;
            if should_step_out_of_bazookas {
                let face_pt = nearest_enemy_tank.map(|et| (et.x, et.z)).unwrap_or((ex, ez));
                let face_enemy = (face_pt.1 - kz).atan2(face_pt.0 - kx);
                if mem.needs_move_order(tank, kx, kz, obs.tick, 20, 2.6) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::TacticalMicro,
                        PlayerCommand::FormationMove {
                            player_id: obs.player_id,
                            unit_ids: vec![tank.id],
                            center_x: kx,
                            center_z: kz,
                            facing_rad: face_enemy,
                            spacing: 4.2,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![tank.id],
                            kind_tag: ORDER_MOVE,
                            target_id: 0,
                            x: kx,
                            z: kz,
                        },
                    ));
                }
                continue;
            }
        }

        // 1b. Clear allied siege splash zone (< 6.5 tiles of enemy building)
        if let Some(eb) = obs.enemy_buildings.iter().find(|b| {
            b.kind.is_production()
                && dist_sq(tank.x, tank.z, b.x, b.z) < 6.5 * 6.5
                && obs
                    .my_units
                    .iter()
                    .chain(obs.ally_units.iter())
                    .any(|a| {
                        a.id != tank.id
                            && matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter)
                            && dist_sq(a.x, a.z, b.x, b.z) < 28.0 * 28.0
                    })
        }) {
            let standoff = optimal_tank_siege_standoff(obs, eb);
            let (bx, bz) = siege_arc_point(obs, eb.x, eb.z, home_x, home_z, standoff, false);
            if mem.needs_move_order(tank, bx, bz, obs.tick, 18, 2.4) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        x: bx,
                        z: bz,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![tank.id],
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: bx,
                        z: bz,
                    },
                ));
            }
            continue;
        }

        // During an active Lanchester wave abort far from home, disengage cleanly back to staging
        // whenever rear-armor-safe (never turning 1.65x rear armor mid-volley at < 46t!).
        if active_regroup_retreat && (!live_enemy_cannon_on_us || nearest_enemy_tank_d >= 46.0) {
            staging_tanks.push(tank.id);
            continue;
        }

        // Let an active 1.1s LOF-unblocking sidestep finish clearing the ally corridor (AFTER 1a
        // anti-Bazooka safety!) while the Tank's turret keeps auto-firing!
        if tank.is_moving()
            && mem
                .lof_sidestep_until
                .get(&tank.id)
                .is_some_and(|&until| obs.tick < until)
        {
            continue;
        }

        // 1c. Synchronized 54.0-Tile High-Value Focus Fire (NEVER wastes shells on 0.095x Fortified Inf!):
        let enemy_tank_near = obs
            .enemy_units
            .iter()
            .any(|e| e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < 53.8 * 53.8);
        let enemy_prod_bldg_in_range = obs.enemy_buildings.iter().any(|b| {
            b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 53.5 * 53.5
        });
        let prio_unit = obs
            .enemy_units
            .iter()
            .filter(|e| {
                let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                if d2 >= 53.6 * 53.6 {
                    return false;
                }
                // Targets inside an active SmokeCloud cannot be engaged past 3.5t!
                if d2 > 3.5 * 3.5
                    && obs.smoke_clouds.iter().any(|s| {
                        s.remaining_sec > 0.5 && dist_sq(e.x, e.z, s.x, s.z) < s.radius * s.radius
                    })
                {
                    return false;
                }
                match e.kind {
                    UnitKind::Tank => true,
                    UnitKind::Engineer => {
                        !enemy_tank_near || (e.is_working() && eng_snipes_assigned < 2)
                    }
                    // Shoot unfortified/fortifying Infantry from up to 53.6t ONLY when no enemy Tank
                    // or enemy Production Building is in range (never tickle Fortified Infantry for 9 dmg!)
                    UnitKind::Infantry => {
                        !e.is_fortified()
                            && !e.is_garrisoned()
                            && !enemy_tank_near
                            && (!enemy_prod_bldg_in_range || defending_own_bldg)
                    }
                    _ => false,
                }
            })
            .min_by(|a, b| {
                let prev_tid = mem
                    .last_unit_order
                    .get(&tank.id)
                    .filter(|o| o.kind_tag == ORDER_ATTACK)
                    .map(|o| o.target_id);
                let score = |e: &ObservedUnit| -> f32 {
                    let d = dist_sq(tank.x, tank.z, e.x, e.z).sqrt();
                    let stick = if prev_tid == Some(e.id) { -3.5 } else { 0.0 };
                    match e.kind {
                        UnitKind::Tank => {
                            let sync_bonus = if Some(e.id) == shared_focus_tank_id {
                                -32.0
                            } else {
                                0.0
                            };
                            (e.hp / e.max_hp.max(1.0)) * 34.0 + d * 0.35 + sync_bonus + stick
                        }
                        UnitKind::Engineer => {
                            let work_bonus = if e.is_working() { -14.0 } else { 0.0 };
                            d * 0.42 + 12.0 + work_bonus + stick
                        }
                        _ => (e.hp / e.max_hp.max(1.0)) * 12.0 + d * 0.45 + 24.0 + stick,
                    }
                };
                score(a).total_cmp(&score(b))
            });

        if let Some(target) = prio_unit {
            if target.kind == UnitKind::Engineer {
                eng_snipes_assigned += 1;
            }
            if mem.needs_attack_order(tank, target.id, obs.tick, 26) {
                tank_attack_batches
                    .entry(target.id)
                    .or_default()
                    .push(tank.id);
            }
            continue;
        }

        // 1d. Enemy-Side Scrap Crush Denial:
        if !enemy_tank_near && close_bazooka_cnt == 0 && tank.hp > tank.max_hp * 0.60 {
            let enemy_scrap = obs
                .visible_scrap
                .iter()
                .filter(|s| {
                    s.credit_value >= 200
                        && dist_sq(tank.x, tank.z, s.x, s.z) < 8.0 * 8.0
                        && dist_sq(home_x, home_z, s.x, s.z) > 115.0 * 115.0
                        && (obs.enemy_units.iter().any(|e| {
                            e.kind == UnitKind::Engineer && dist_sq(e.x, e.z, s.x, s.z) < 24.0 * 24.0
                        }) || obs.enemy_buildings.iter().any(|b| {
                            b.kind.is_production() && dist_sq(b.x, b.z, s.x, s.z) < 28.0 * 28.0
                        }))
                        && obs.terrain.is_terrain_passable(UnitKind::Tank, s.x, s.z)
                })
                .min_by(|a, b| {
                    dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))
                });
            if let Some(sc) = enemy_scrap {
                if mem.needs_move_order(tank, sc.x, sc.z, obs.tick, 18, 0.9) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::TacticalMicro,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![tank.id],
                            x: sc.x,
                            z: sc.z,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![tank.id],
                            kind_tag: ORDER_MOVE,
                            target_id: 0,
                            x: sc.x,
                            z: sc.z,
                        },
                    ));
                }
                continue;
            }
        }

        // 2a. Priority Bunker-Busting: Collapse active small/damaged enemy-garrisoned Civilian Bunkers!
        //     Never stall an active production-building siege to dump 24 shells into a 4,500-HP CivilianTower!
        if !enemy_tank_near {
            if let Some(bunker) = obs
                .civilian_buildings
                .iter()
                .filter(|c| {
                    let civ_extra = ((c.footprint_x.max(c.footprint_z) as f32) - 3.0).max(0.0) * 0.5;
                    let quick_collapse = (c.hp - c.max_hp * 0.25) <= 1350.0
                        || dist_sq(tank.x, tank.z, c.x, c.z) < (29.0 + civ_extra).powi(2);
                    c.team != obs.team_id
                        && c.hp > c.max_hp * 0.25
                        && (!enemy_prod_bldg_in_range || quick_collapse)
                        && mem.contested_civ_buildings.contains_key(&c.id)
                        && dist_sq(tank.x, tank.z, c.x, c.z) < 53.5 * 53.5
                })
                .min_by(|a, b| {
                    let rem_a = (a.hp - a.max_hp * 0.25).max(0.0) * 0.025;
                    let rem_b = (b.hp - b.max_hp * 0.25).max(0.0) * 0.025;
                    let sa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.55 + rem_a;
                    let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.55 + rem_b;
                    sa.total_cmp(&sb)
                })
            {
                if mem.needs_attack_order(tank, bunker.id, obs.tick, 32) {
                    tank_attack_batches.entry(bunker.id).or_default().push(tank.id);
                }
                continue;
            }
        }
        // 2b. Long-Range 54.0-Tile Building Siege (halved HP: 2000 Barracks / 3000 Factory!):
        //    NOTE: `prio_unit` ALREADY handled any shootable enemy Tank within 53.6t! So if we reach
        //    `siege_bldg` and `b` is live in FoW within 53.0t, ALWAYS shell `b` instead of stalling
        //    because an out-of-range enemy Tank is hiding 25t behind `b`!
        let vis_enemy_tanks = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Tank)
            .count();
        let siege_bldg = obs
            .enemy_buildings
            .iter()
            .filter(|b| {
                let in_direct_cannon =
                    obs.fow_at(b.x, b.z) == FowState::Visible && dist_sq(tank.x, tank.z, b.x, b.z) <= 53.2 * 53.2;
                let finishing_blow = b.hp < b.max_hp * if tanks.len() >= 3 { 0.55 } else { 0.40 };
                let enemy_tank_guarding = obs.enemy_units.iter().any(|e| {
                    e.kind == UnitKind::Tank && dist_sq(e.x, e.z, b.x, b.z) < 30.0 * 30.0
                });
                let we_outnumber_armor = tanks.len() >= vis_enemy_tanks + 2;
                b.kind.is_production()
                    && (is_attacker || dist_sq(tank.x, tank.z, b.x, b.z) < 53.8 * 53.8)
                    && (in_direct_cannon
                        || finishing_blow
                        || we_outnumber_armor
                        || (!enemy_tank_near && !enemy_tank_guarding))
            })
            .min_by(|a, b| {
                let kw = |k: BuildingKind| match k {
                    BuildingKind::Factory => 0.0,
                    BuildingKind::Helipad => 2.0,
                    _ => 7.0,
                };
                let sa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.65
                    + (a.hp / a.max_hp.max(1.0)) * 34.0
                    + kw(a.kind);
                let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.65
                    + (b.hp / b.max_hp.max(1.0)) * 34.0
                    + kw(b.kind);
                sa.total_cmp(&sb)
            });

        if let Some(bldg) = siege_bldg {
            let d2 = dist_sq(tank.x, tank.z, bldg.x, bldg.z);
            let live_vis = obs.fow_at(bldg.x, bldg.z) == FowState::Visible;
            if live_vis && d2 <= 53.0 * 53.0 {
                // Target is live in FoW and inside 54.0 cannon range -> lock turret straight onto `bldg.id`!
                if mem.needs_attack_order(tank, bldg.id, obs.tick, 36) {
                    tank_attack_batches.entry(bldg.id).or_default().push(tank.id);
                }
                continue;
            }
            // CRITICAL R8 FIX: When `bldg` is in Shroud (`!live_vis`) or > 53.0t away, NEVER issue
            // individual per-Tank `Move` orders to a single `(sx, sz)` pixel (which bypassed
            // `FormationMove`, burned 7x APM, outran Spotters/Infantry by 65 tiles, and stacked all
            // 7 Tanks single-file with `LOF_BLOCKED` into enemy Bazookas!). Fall through to
            // `attack_tanks` so our Vanguard marches in line-abreast `FormationMove` paced with Spotters!
        }

        // 3. Demolish enemy-garrisoned Civilian Buildings from 30..53t cannon standoff (outside 28t Bazookas!)
        if !enemy_tank_near {
            if let Some(civ) = obs
                .civilian_buildings
                .iter()
                .filter(|c| {
                    c.team != obs.team_id
                        && mem.contested_civ_buildings.contains_key(&c.id)
                        && dist_sq(tank.x, tank.z, c.x, c.z) < 62.0 * 62.0
                })
                .min_by(|a, b| {
                    let sa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.65
                        + (a.hp / a.max_hp.max(1.0)) * 40.0;
                    let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.65
                        + (b.hp / b.max_hp.max(1.0)) * 40.0;
                    sa.total_cmp(&sb)
                })
            {
                if mem.needs_attack_order(tank, civ.id, obs.tick, 38) {
                    tank_attack_batches.entry(civ.id).or_default().push(tank.id);
                }
                continue;
            }
        }

        // 3b. Suppressive cannon fire on Fortified Bazooka blockers ONLY when zero enemy Tanks,
        //     unfortified units, bunkers, or production buildings are in 53.6t cannon range.
        //     CRITICAL R9 FIX: NEVER freeze movement (`continue`) at `33..52.5t` from `fort_blocker`!
        //     Advance in formation down to `30.5..32.5t` (still strictly outside `28.0t` Bazookas, 21t
        //     closer so Spotters + 54t cannons reach the enemy Factory behind `fort_blocker`!), and roll
        //     straight through once `overwhelming_armor` (`>= 4` Tanks vs `0` enemy Tanks & `<= N` blockers)!
        if !enemy_tank_near && !enemy_prod_bldg_in_range {
            let fort_blockers_near: Vec<&ObservedUnit> = obs
                .enemy_units
                .iter()
                .filter(|e| {
                    e.kind == UnitKind::Infantry
                        && e.is_fortified()
                        && dist_sq(tank.x, tank.z, e.x, e.z) < 52.5 * 52.5
                })
                .collect();
            if let Some(fort_blocker) = fort_blockers_near.iter().copied().min_by(|a, b| {
                let sa = a.hp * 0.5 + dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.4;
                let sb = b.hp * 0.5 + dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.4;
                sa.total_cmp(&sb)
            }) {
                let fb_d2 = dist_sq(tank.x, tank.z, fort_blocker.x, fort_blocker.z);
                let overwhelming_armor = (team_tanks.len() >= 4
                    && vis_enemy_tanks == 0
                    && fort_blockers_near.len() <= team_tanks.len())
                    || (team_tanks.len() >= 6 && team_tanks.len() >= vis_enemy_tanks * 2 + 3);
                if !overwhelming_armor && (29.0 * 29.0..=32.5 * 32.5).contains(&fb_d2) {
                    if mem.needs_attack_order(tank, fort_blocker.id, obs.tick, 36) {
                        tank_attack_batches
                            .entry(fort_blocker.id)
                            .or_default()
                            .push(tank.id);
                    }
                    continue;
                }
            }
        }

        // 4. Stationary Cannon Sweet-Spot (29.5..51.5 tiles, excluding 0.095x Fortified Infantry!)
        if !tank.is_moving() {
            let in_sweet_spot = obs.enemy_units.iter().any(|e| {
                !e.kind.is_air()
                    && !e.is_fortified()
                    && (29.5 * 29.5..=51.5 * 51.5).contains(&dist_sq(tank.x, tank.z, e.x, e.z))
            });
            if in_sweet_spot {
                continue;
            }
        }

        if is_attacker {
            attack_tanks.push(tank.id);
        } else {
            staging_tanks.push(tank.id);
        }
    }

    for (tid, uids) in tank_attack_batches {
        out_cmds.push(PrioritizedCmd::with_commit(
            CommandPriority::TacticalMicro,
            PlayerCommand::AttackEntity {
                player_id: obs.player_id,
                unit_ids: uids.clone(),
                target_id: tid,
                shift_queue: false,
            },
            CommitAction::UnitOrder {
                unit_ids: uids,
                kind_tag: ORDER_ATTACK,
                target_id: tid,
                x: 0.0,
                z: 0.0,
            },
        ));
    }

    if !attack_tanks.is_empty() {
        let (raw_tx, raw_tz) = pick_ground_combat_target(obs, mem, genome, true, true);

        // Split `attack_tanks` into:
        // 1. Optional 2-Tank Multi-Bridge Flank Detachment (`UrbanRiver` choke breaker when >= 4 Tanks!)
        // 2. Vanguard Spearhead (`<= 34t` of lead Tank: deploys in line-abreast `FormationMove` facing enemy!)
        // 3. Reinforcing Stream (`> 34t` behind lead Tank: streams directly forward to join Vanguard!)
        let mut remaining_attack_ids = attack_tanks;
        if obs.terrain.bridges.len() >= 2 && remaining_attack_ids.len() >= 4 {
            let (temp_vcx, temp_vcz) =
                vanguard_tank_centroid(&tanks, &remaining_attack_ids, raw_tx, raw_tz, home_x, home_z);
            let primary_br = obs.terrain.bridges.iter().min_by(|a, b| {
                let amx = (a.x0 + a.x1) * 0.5;
                let amz = (a.z0 + a.z1) * 0.5;
                let bmx = (b.x0 + b.x1) * 0.5;
                let bmz = (b.z0 + b.z1) * 0.5;
                let da = dist_sq(amx, amz, temp_vcx, temp_vcz).sqrt()
                    + dist_sq(amx, amz, raw_tx, raw_tz).sqrt();
                let db = dist_sq(bmx, bmz, temp_vcx, temp_vcz).sqrt()
                    + dist_sq(bmx, bmz, raw_tx, raw_tz).sqrt();
                da.total_cmp(&db)
            });
            if let Some(pbr) = primary_br {
                let pmx = (pbr.x0 + pbr.x1) * 0.5;
                let pmz = (pbr.z0 + pbr.z1) * 0.5;
                let primary_contested = dist_sq(temp_vcx, temp_vcz, pmx, pmz) < 58.0 * 58.0
                    && (obs.enemy_units.iter().any(|e| {
                        e.kind == UnitKind::Tank && dist_sq(e.x, e.z, pmx, pmz) < 38.0 * 38.0
                    }) || obs
                        .enemy_units
                        .iter()
                        .filter(|e| {
                            e.kind == UnitKind::Infantry
                                && e.is_fortified()
                                && dist_sq(e.x, e.z, pmx, pmz) < 34.0 * 34.0
                        })
                        .count()
                        >= 2);
                if primary_contested || remaining_attack_ids.len() >= 9 {
                    let flank_count = if remaining_attack_ids.len() >= 6 {
                        (remaining_attack_ids.len() / 3).clamp(2, 4)
                    } else {
                        2
                    };
                    let alt_br = obs
                        .terrain
                        .bridges
                        .iter()
                        .filter(|br| {
                            let bmx = (br.x0 + br.x1) * 0.5;
                            let bmz = (br.z0 + br.z1) * 0.5;
                            dist_sq(bmx, bmz, pmx, pmz) > 28.0 * 28.0
                                && !obs.enemy_units.iter().any(|e| {
                                    e.kind == UnitKind::Tank
                                        && dist_sq(e.x, e.z, bmx, bmz) < 34.0 * 34.0
                                })
                        })
                        .min_by(|a, b| {
                            let amx = (a.x0 + a.x1) * 0.5;
                            let amz = (a.z0 + a.z1) * 0.5;
                            let bmx = (b.x0 + b.x1) * 0.5;
                            let bmz = (b.z0 + b.z1) * 0.5;
                            let da = dist_sq(amx, amz, temp_vcx, temp_vcz).sqrt()
                                + dist_sq(amx, amz, raw_tx, raw_tz).sqrt() * 0.7;
                            let db = dist_sq(bmx, bmz, temp_vcx, temp_vcz).sqrt()
                                + dist_sq(bmx, bmz, raw_tx, raw_tz).sqrt() * 0.7;
                            da.total_cmp(&db)
                        });
                    if let Some(abr) = alt_br {
                        let amx = (abr.x0 + abr.x1) * 0.5;
                        let amz = (abr.z0 + abr.z1) * 0.5;
                        remaining_attack_ids.sort_by(|&ia, &ib| {
                            let ta = tanks.iter().find(|t| t.id == ia).unwrap();
                            let tb = tanks.iter().find(|t| t.id == ib).unwrap();
                            dist_sq(ta.x, ta.z, amx, amz).total_cmp(&dist_sq(tb.x, tb.z, amx, amz))
                        });
                        let flank_ids: Vec<u32> =
                            remaining_attack_ids.drain(0..flank_count).collect();
                        let (fcx, fcz) = unit_group_centroid(&tanks, &flank_ids, home_x, home_z);
                        // Step across the alternate bridge exit, then strike `(raw_tx, raw_tz)`!
                        let (flank_tx, flank_tz) = if dist_sq(fcx, fcz, amx, amz) > 22.0 * 22.0
                            && dist_sq(fcx, fcz, raw_tx, raw_tz) > dist_sq(amx, amz, raw_tx, raw_tz)
                        {
                            let dx = raw_tx - amx;
                            let dz = raw_tz - amz;
                            let d = (dx * dx + dz * dz).sqrt().max(1.0);
                            obs.find_nearest_fair_passable(
                                UnitKind::Tank,
                                (amx + (dx / d) * 14.0).clamp(5.0, obs.map_width as f32 - 5.0),
                                (amz + (dz / d) * 14.0).clamp(5.0, obs.map_height as f32 - 5.0),
                                8,
                            )
                        } else {
                            (raw_tx, raw_tz)
                        };
                        let flank_facing = (flank_tz - fcz).atan2(flank_tx - fcx);
                        let flank_filtered: Vec<u32> = flank_ids
                            .into_iter()
                            .filter(|&id| {
                                tanks
                                    .iter()
                                    .find(|u| u.id == id)
                                    .is_some_and(|u| {
                                        mem.needs_move_order(u, flank_tx, flank_tz, obs.tick, 34, 3.5)
                                    })
                            })
                            .collect();
                        if !flank_filtered.is_empty() {
                            out_cmds.push(PrioritizedCmd::with_commit(
                                CommandPriority::ArmyMovement,
                                PlayerCommand::FormationMove {
                                    player_id: obs.player_id,
                                    unit_ids: flank_filtered.clone(),
                                    center_x: flank_tx,
                                    center_z: flank_tz,
                                    facing_rad: flank_facing,
                                    spacing: 4.8,
                                    shift_queue: false,
                                },
                                CommitAction::UnitOrder {
                                    unit_ids: flank_filtered,
                                    kind_tag: ORDER_MOVE,
                                    target_id: 0,
                                    x: flank_tx,
                                    z: flank_tz,
                                },
                            ));
                        }
                    }
                }
            }
        }

        let lead_tank = remaining_attack_ids
            .iter()
            .filter_map(|&id| tanks.iter().find(|t| t.id == id))
            .min_by(|a, b| {
                dist_sq(a.x, a.z, raw_tx, raw_tz).total_cmp(&dist_sq(b.x, b.z, raw_tx, raw_tz))
            })
            .copied();

        let mut vanguard_ids = Vec::new();
        let mut reinforcing_ids = Vec::new();
        if let Some(lead) = lead_tank {
            for id in remaining_attack_ids {
                if let Some(t) = tanks.iter().find(|u| u.id == id) {
                    if dist_sq(t.x, t.z, lead.x, lead.z) <= 34.0 * 34.0 {
                        vanguard_ids.push(id);
                    } else {
                        reinforcing_ids.push(id);
                    }
                }
            }
        }

        let (tcx, tcz) = unit_group_centroid(&tanks, &vanguard_ids, home_x, home_z);
        let enemy_in_engagement = obs
            .enemy_units
            .iter()
            .any(|e| !e.kind.is_air() && dist_sq(tcx, tcz, e.x, e.z) < 53.0 * 53.0);

        // Combined-Arms March & Forward-Only Combat Cohesion Leash (matches `task-64` Spotter pacing
        // while `< 9` Tanks so 4-5 Tanks NEVER charge unspotted into enemy base Bazookas; unleashes
        // once we amass `>= 9` overwhelming Tanks to finish off turtling bases!):
        let vis_enemy_tanks_now = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Tank)
            .count();
        let vis_enemy_fort_now = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Infantry && e.is_fortified())
            .count();
        let overwhelming_push = (team_tanks.len() >= 4
            && vis_enemy_tanks_now == 0
            && vis_enemy_fort_now <= team_tanks.len())
            || (team_tanks.len() >= 6 && team_tanks.len() >= vis_enemy_tanks_now * 2 + 1)
            || (tanks.len() >= 7 && tanks.len() >= vis_enemy_tanks_now + 4);
        let mut inf_sx = 0.0_f32;
        let mut inf_sz = 0.0_f32;
        let mut inf_cnt = 0usize;
        for u in &obs.my_units {
            if u.kind == UnitKind::Infantry
                && !u.is_garrisoned()
                && (mem.is_attacker(u.id)
                    || Some(u.id) == mem.spotter_id
                    || Some(u.id) == mem.sweeper_2_id)
                && Some(u.id) != mem.observer_id
                && Some(u.id) != mem.observer_2_id
                && dist_sq(u.x, u.z, tcx, tcz) < 32.0 * 32.0
            {
                inf_sx += u.x;
                inf_sz += u.z;
                inf_cnt += 1;
            }
        }
        let (tx, tz) = if !overwhelming_push && !enemy_in_engagement && inf_cnt >= 1 {
            let icx = inf_sx / (inf_cnt as f32);
            let icz = inf_sz / (inf_cnt as f32);
            let d_tank_obj = dist_sq(tcx, tcz, raw_tx, raw_tz).sqrt();
            let d_inf_obj = dist_sq(icx, icz, raw_tx, raw_tz).sqrt();
            if d_inf_obj > d_tank_obj + 3.5 && d_tank_obj > 34.0 {
                let dx = raw_tx - tcx;
                let dz = raw_tz - tcz;
                let d = (dx * dx + dz * dz).sqrt().max(1.0);
                let step = (d_tank_obj - (d_inf_obj - 6.0)).clamp(2.5, 10.0);
                let lx = (tcx + (dx / d) * step).clamp(5.0, obs.map_width as f32 - 5.0);
                let lz = (tcz + (dz / d) * step).clamp(5.0, obs.map_height as f32 - 5.0);
                obs.find_nearest_fair_passable(UnitKind::Tank, lx, lz, 8)
            } else {
                (raw_tx, raw_tz)
            }
        } else {
            (raw_tx, raw_tz)
        };

        let visible_ground_enemy = obs.enemy_units.iter().any(|e| !e.kind.is_air());
        let have_forward_spotter = obs
            .my_units
            .iter()
            .chain(obs.ally_units.iter())
            .any(|u| {
                u.kind != UnitKind::Tank
                    && !u.is_docked()
                    && dist_sq(u.x, u.z, tx, tz) <= (u.kind.vision_radius() - 0.5).powi(2)
            });
        // Hold 39.5t when forward-spotted (54.0t cannon outranges Bazookas & unspotted Tanks!),
        // or 29.5t when self-spotting (inside 30.0t Tank vision, STILL outside 28.0t Bazookas!).
        let line_standoff = if have_forward_spotter { 39.5 } else { 29.5 };
        let target_is_bldg_siege_arc = obs
            .enemy_buildings
            .iter()
            .any(|b| b.kind.is_production() && dist_sq(tx, tz, b.x, b.z) <= 47.5 * 47.5);
        let (mut fx, mut fz, facing) = if target_is_bldg_siege_arc {
            let near_eb = obs
                .enemy_buildings
                .iter()
                .filter(|b| b.kind.is_production())
                .min_by(|a, b| dist_sq(tx, tz, a.x, a.z).total_cmp(&dist_sq(tx, tz, b.x, b.z)));
            let ang = near_eb
                .map(|b| (b.z - tz).atan2(b.x - tx))
                .unwrap_or_else(|| (tz - tcz).atan2(tx - tcx));
            (tx, tz, ang)
        } else if visible_ground_enemy {
            let dx = tx - tcx;
            let dz = tz - tcz;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let ang = dz.atan2(dx);
            if d > line_standoff + 0.5 && d < 72.0 {
                // Ensure snapped standoff point never lands inside 30.0t of fortified enemy Bazookas!
                let mut chosen = None;
                for extra_r in [0.0_f32, 3.5, 7.0] {
                    let try_r = line_standoff + extra_r;
                    let raw_x = (tx - (dx / d) * try_r).clamp(5.0, obs.map_width as f32 - 5.0);
                    let raw_z = (tz - (dz / d) * try_r).clamp(5.0, obs.map_height as f32 - 5.0);
                    let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 6);
                    let clear_baz = overwhelming_push
                        || !obs.enemy_units.iter().any(|e| {
                            e.kind == UnitKind::Infantry
                                && (e.is_fortified() || (!e.is_moving() && !e.is_fortifying()))
                                && dist_sq(px, pz, e.x, e.z) < 29.8 * 29.8
                        });
                    if clear_baz {
                        chosen = Some((px, pz));
                        break;
                    }
                    if chosen.is_none() {
                        chosen = Some((px, pz));
                    }
                }
                let (px, pz) = chosen.unwrap_or((tx, tz));
                (px, pz, ang)
            } else {
                (tx, tz, ang)
            }
        } else {
            let ang = (tz - tcz).atan2(tx - tcx);
            (tx, tz, ang)
        };

        // 2v2 Wing De-Confliction: when teammate Tanks are pushing nearby, offset left/right wings
        // laterally by +-7.5t perpendicular to `facing` so 2 friendly vanguards form 1 wide concave
        // instead of stacking on the exact same center pixels with LOF_BLOCKED!
        let (distinct_allies, team_slot) = team_role_info(obs);
        if distinct_allies >= 1
            && obs
                .ally_units
                .iter()
                .any(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, fx, fz) < 42.0 * 42.0)
        {
            let wing_side = if team_slot.is_multiple_of(2) { -1.0 } else { 1.0 };
            let perp_x = -facing.sin();
            let perp_z = facing.cos();
            let wx = (fx + perp_x * wing_side * 7.5).clamp(5.0, obs.map_width as f32 - 5.0);
            let wz = (fz + perp_z * wing_side * 7.5).clamp(5.0, obs.map_height as f32 - 5.0);
            let (pwx, pwz) = obs.find_nearest_fair_passable(UnitKind::Tank, wx, wz, 6);
            if obs.is_fair_passable(UnitKind::Tank, pwx, pwz) {
                fx = pwx;
                fz = pwz;
            }
        }

        let filtered: Vec<u32> = vanguard_ids
            .into_iter()
            .filter(|&id| {
                tanks
                    .iter()
                    .find(|u| u.id == id)
                    .is_some_and(|u| mem.needs_move_order(u, fx, fz, obs.tick, 38, 3.8))
            })
            .collect();

        if !filtered.is_empty() {
            // ALWAYS deploy >= 2 Vanguard Tanks via `FormationMove` (even while marching into Shroud!)
            // so our armor arrives in a 4.8t-spaced line-abreast concave with 0.65x front glacis and 0% LOF_BLOCKED!
            if filtered.len() >= 2 || visible_ground_enemy {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::ArmyMovement,
                    PlayerCommand::FormationMove {
                        player_id: obs.player_id,
                        unit_ids: filtered.clone(),
                        center_x: fx,
                        center_z: fz,
                        facing_rad: facing,
                        spacing: 4.8,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: filtered,
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: fx,
                        z: fz,
                    },
                ));
            } else {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::ArmyMovement,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: filtered.clone(),
                        x: fx,
                        z: fz,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: filtered,
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: fx,
                        z: fz,
                    },
                ));
            }
        }

        // Stream trailing reinforcements straight forward to merge behind the Vanguard concave!
        if !reinforcing_ids.is_empty() {
            let r_filtered: Vec<u32> = reinforcing_ids
                .into_iter()
                .filter(|&id| {
                    tanks
                        .iter()
                        .find(|u| u.id == id)
                        .is_some_and(|u| mem.needs_move_order(u, tcx, tcz, obs.tick, 46, 5.8))
                })
                .collect();
            if !r_filtered.is_empty() {
                let (rcx, rcz) = unit_group_centroid(&tanks, &r_filtered, home_x, home_z);
                let r_facing = (tcz - rcz).atan2(tcx - rcx);
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::ArmyMovement,
                    PlayerCommand::FormationMove {
                        player_id: obs.player_id,
                        unit_ids: r_filtered.clone(),
                        center_x: tcx,
                        center_z: tcz,
                        facing_rad: r_facing,
                        spacing: 4.6,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: r_filtered,
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: tcx,
                        z: tcz,
                    },
                ));
            }
        }
    }

    if !staging_tanks.is_empty() {
        let (tx, tz) = pick_ground_combat_target(obs, mem, genome, true, false);
        let filtered: Vec<u32> = staging_tanks
            .into_iter()
            .filter(|&id| {
                tanks
                    .iter()
                    .find(|u| u.id == id)
                    .is_some_and(|u| mem.needs_move_order(u, tx, tz, obs.tick, 44, 3.8))
            })
            .collect();
        if !filtered.is_empty() {
            if filtered.len() >= 2 && obs.enemy_units.is_empty() {
                let facing = (tz - home_z).atan2(tx - home_x);
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::ArmyMovement,
                    PlayerCommand::FormationMove {
                        player_id: obs.player_id,
                        unit_ids: filtered.clone(),
                        center_x: tx,
                        center_z: tz,
                        facing_rad: facing,
                        spacing: 4.4,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: filtered,
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: tx,
                        z: tz,
                    },
                ));
            } else {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::ArmyMovement,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: filtered.clone(),
                        x: tx,
                        z: tz,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: filtered,
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: tx,
                        z: tz,
                    },
                ));
            }
        }
    }
}

/// Helicopter micro:
/// - Mandatory manual Helipad reload + between-wave top-offs + damaged preservation retreat
/// - 16-Angle Vector-Field Hover Standoff (`19.0` tiles = inside `21.0` rocket range, strictly OUTSIDE
///   `16.0` enemy Infantry Rifle range! Never uses `AttackEntity` near Infantry!)
/// - Air-to-air interception, Engineer snipes, Tank hunts, and AWACS spotting for friendly Tanks.
pub fn micro_helicopters(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    _genome: &BotGenome,
    out_cmds: &mut Vec<PrioritizedCmd>,
) {
    // 0. Emergency EjectDocked Rescue on endangered Helipads
    for pad in &obs.my_buildings {
        if pad.kind == BuildingKind::Helipad && pad.is_complete() && pad.is_repairing_unit() {
            let enemy_close = obs
                .enemy_units
                .iter()
                .any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, pad.x, pad.z) < 24.0 * 24.0);
            if pad.hp < pad.max_hp * 0.42 || (pad.hp < pad.max_hp * 0.70 && enemy_close) {
                out_cmds.push(PrioritizedCmd::new(
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::EjectDocked {
                        player_id: obs.player_id,
                        building_id: pad.id,
                    },
                ));
            }
        }
    }

    let helis: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked())
        .collect();
    if helis.is_empty() {
        return;
    }

    let friendly_pads: Vec<&ObservedBuilding> = obs
        .my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .filter(|b| b.kind == BuildingKind::Helipad && b.is_complete())
        .collect();

    let (home_x, home_z) = mem.home(obs);
    let mut claimed_hover_pts: Vec<(f32, f32)> = Vec::new();

    for heli in &helis {
        // Round 6 AA Rule: Rifles NO LONGER shoot Helicopters! Only Fortified/Garrisoned/3.0s-stationary
        // Infantry fire 28.0-range AA Bazookas (plus enemy loaded Helicopters at 21.0 range)!
        let close_aa_cnt = obs
            .enemy_units
            .iter()
            .filter(|e| {
                (e.kind == UnitKind::Infantry
                    && (e.is_fortified() || (!e.is_moving() && !e.is_fortifying()))
                    && dist_sq(e.x, e.z, heli.x, heli.z) < 29.2 * 29.2)
                    || (e.kind == UnitKind::Helicopter
                        && e.rocket_count > 0
                        && dist_sq(e.x, e.z, heli.x, heli.z) < 22.5 * 22.5)
            })
            .count()
            + mem
                .contested_civ_buildings
                .keys()
                .filter(|&&cid| {
                    obs.civilian_buildings.iter().any(|c| {
                        let civ_extra = ((c.footprint_x.max(c.footprint_z) as f32) - 3.0).max(0.0) * 0.5;
                        let r = 29.2 + civ_extra;
                        c.id == cid && dist_sq(c.x, c.z, heli.x, heli.z) < r * r
                    })
                })
                .count();

        // 1. Smart Helipad Reload & Damaged Preservation Retreat
        //    (If no friendly Helipad survives, keep fighting with infinite 17.0-range autocannon!)
        if !friendly_pads.is_empty() {
            let low_hp_danger = heli.rocket_count < defaults().helicopter.max_rockets
                && (heli.hp < heli.max_hp * 0.54
                    || (heli.hp < heli.max_hp * 0.78 && heli.rocket_count <= 3)
                    || (close_aa_cnt >= 2 && heli.hp < heli.max_hp * 0.78));
            let out_of_rockets = heli.rocket_count <= 1 || heli.is_low_ammo();
            let between_waves_topoff = obs.enemy_units.is_empty()
                && heli.rocket_count <= 5
                && friendly_pads
                    .iter()
                    .any(|p| dist_sq(heli.x, heli.z, p.x, p.z) < 70.0 * 70.0);

            if out_of_rockets || low_hp_danger || between_waves_topoff || mem.reloading_helis.contains(&heli.id)
            {
                if heli.rocket_count >= defaults().helicopter.max_rockets && heli.hp >= heli.max_hp * 0.95 {
                    mem.reloading_helis.remove(&heli.id);
                } else {
                    let at_helipad = friendly_pads
                        .iter()
                        .any(|p| dist_sq(heli.x, heli.z, p.x, p.z) <= 4.6 * 4.6);
                    let prev_ord = mem.last_unit_order.get(&heli.id).copied();
                    let already_heading_pad = mem.reloading_helis.contains(&heli.id)
                        && (at_helipad
                            || (heli.is_busy
                                && prev_ord.is_some_and(|o| {
                                    (o.kind_tag == ORDER_RELOAD || o.kind_tag == ORDER_DOCK)
                                        && obs.tick.saturating_sub(o.tick) < 160
                                })));

                    if !already_heading_pad {
                        let own_pad = obs
                            .my_buildings
                            .iter()
                            .filter(|b| {
                                b.kind == BuildingKind::Helipad
                                    && b.is_complete()
                                    && !b.is_repairing_unit()
                            })
                            .min_by(|a, b| {
                                dist_sq(heli.x, heli.z, a.x, a.z)
                                    .total_cmp(&dist_sq(heli.x, heli.z, b.x, b.z))
                            });
                        // Round 7 Upgrade: `RepairAtBuilding` on an own Helipad BOTH heals 50 HP/s to
                        // 100% HP AND reloads all 8 rockets in one dock!
                        if heli.hp < heli.max_hp * 0.94 {
                            if let Some(op) = own_pad {
                                out_cmds.push(PrioritizedCmd::with_commit(
                                    CommandPriority::CriticalSurvival,
                                    PlayerCommand::RepairAtBuilding {
                                        player_id: obs.player_id,
                                        unit_ids: vec![heli.id],
                                        building_id: op.id,
                                        shift_queue: false,
                                    },
                                    CommitAction::ReloadingHeli {
                                        heli_id: heli.id,
                                        pad_id: op.id,
                                        x: op.x,
                                        z: op.z,
                                    },
                                ));
                                continue;
                            }
                        }
                        let pad = friendly_pads
                            .iter()
                            .min_by(|a, b| {
                                let pa = if a.is_reloading_heli() || a.is_repairing_unit() {
                                    950.0
                                } else {
                                    0.0
                                } + dist_sq(heli.x, heli.z, a.x, a.z);
                                let pb = if b.is_reloading_heli() || b.is_repairing_unit() {
                                    950.0
                                } else {
                                    0.0
                                } + dist_sq(heli.x, heli.z, b.x, b.z);
                                pa.total_cmp(&pb)
                            })
                            .copied()
                            .unwrap();
                        out_cmds.push(PrioritizedCmd::with_commit(
                            CommandPriority::CriticalSurvival,
                            PlayerCommand::HelipadReload {
                                player_id: obs.player_id,
                                heli_ids: vec![heli.id],
                                helipad_id: pad.id,
                                shift_queue: false,
                            },
                            CommitAction::ReloadingHeli {
                                heli_id: heli.id,
                                pad_id: pad.id,
                                x: pad.x,
                                z: pad.z,
                            },
                        ));
                    }
                    continue;
                }
            }
        }

        // 1b. Immediate Anti-AA Bazooka Evasion (< 29.2 tiles of Fortified/Stationary enemy Infantry!)
        let aa_bazooka_danger = close_aa_cnt >= 1;
        let friendly_tanks_near: Vec<ObservedUnit> = obs
            .my_units
            .iter()
            .copied()
            .filter(|u| u.kind == UnitKind::Tank)
            .chain(
                obs.ally_units
                    .iter()
                    .copied()
                    .filter(|a| a.kind == UnitKind::Tank),
            )
            .collect();

        // 2. Priority Combat Target Selection:
        //    Enemy Helicopter -> Exposed Enemy Engineer/Tank -> Unfortified Moving Inf -> Base Intruder
        let best_unit_target = obs
            .enemy_units
            .iter()
            .filter(|e| {
                if e.kind == UnitKind::Helicopter && heli.rocket_count == 0 {
                    return false;
                }
                matches!(
                    e.kind,
                    UnitKind::Helicopter | UnitKind::Tank | UnitKind::Engineer
                ) || (e.kind == UnitKind::Infantry && (e.is_moving() || e.is_fortifying()))
                    || dist_sq(e.x, e.z, home_x, home_z) < 52.0 * 52.0
            })
            .min_by(|a, b| {
                let score = |e: &ObservedUnit| -> f32 {
                    let d = dist_sq(heli.x, heli.z, e.x, e.z).sqrt();
                    let aa_near_e = obs
                        .enemy_units
                        .iter()
                        .filter(|o| {
                            o.kind == UnitKind::Infantry
                                && (o.is_fortified() || (!o.is_moving() && !o.is_fortifying()))
                                && dist_sq(o.x, o.z, e.x, e.z) < 28.5 * 28.5
                        })
                        .count() as f32;
                    let base_mult = match e.kind {
                        UnitKind::Helicopter => 0.42,
                        UnitKind::Tank => 0.52,
                        UnitKind::Engineer => 0.58,
                        UnitKind::Infantry => 0.95,
                    };
                    let hp_bias = (e.hp / e.max_hp.max(1.0)) * 18.0;
                    d * base_mult + hp_bias + aa_near_e * 22.0
                };
                score(a).total_cmp(&score(b))
            });

        if let Some(target) = best_unit_target {
            if target.kind == UnitKind::Helicopter && heli.rocket_count > 0 {
                if mem.needs_attack_order(heli, target.id, obs.tick, 22) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::TacticalMicro,
                        PlayerCommand::AttackEntity {
                            player_id: obs.player_id,
                            unit_ids: vec![heli.id],
                            target_id: target.id,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![heli.id],
                            kind_tag: ORDER_ATTACK,
                            target_id: target.id,
                            x: target.x,
                            z: target.z,
                        },
                    ));
                }
                continue;
            }

            let standoff = if target.kind == UnitKind::Infantry || heli.rocket_count == 0 {
                15.6
            } else {
                19.2
            };
            let (hx, hz) = pick_safe_heli_hover(
                obs,
                mem,
                heli,
                target.x,
                target.z,
                standoff,
                home_x,
                home_z,
                &claimed_hover_pts,
            );
            let aa_at_hover = count_enemy_aa_at(obs, mem, hx, hz, 28.8);

            // AWACS 39.0-Vision Artillery Spotter Mode: if diving to 19t puts our $650 Heli inside 2+
            // 28.0-range AA Bazookas (or 1+ while friendly 54-range Tanks are nearby!), hover at 33.5t
            // from the nearest AA threat toward `target` — 100% immune to AA while lighting up the target
            // for our 54.0-range Tank battery!
            if aa_at_hover >= 2 || (aa_at_hover >= 1 && !friendly_tanks_near.is_empty()) {
                let (ax, az) = pick_safe_heli_hover(
                    obs,
                    mem,
                    heli,
                    target.x,
                    target.z,
                    33.5,
                    home_x,
                    home_z,
                    &claimed_hover_pts,
                );
                claimed_hover_pts.push((ax, az));
                if mem.needs_move_order(heli, ax, az, obs.tick, 16, 2.5) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        if aa_bazooka_danger {
                            CommandPriority::CriticalSurvival
                        } else {
                            CommandPriority::TacticalMicro
                        },
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![heli.id],
                            x: ax,
                            z: az,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![heli.id],
                            kind_tag: ORDER_MOVE,
                            target_id: 0,
                            x: ax,
                            z: az,
                        },
                    ));
                }
            } else if aa_bazooka_danger || aa_at_hover >= 1 {
                claimed_hover_pts.push((hx, hz));
                if mem.needs_move_order(heli, hx, hz, obs.tick, 16, 2.2) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::TacticalMicro,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![heli.id],
                            x: hx,
                            z: hz,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![heli.id],
                            kind_tag: ORDER_MOVE,
                            target_id: 0,
                            x: hx,
                            z: hz,
                        },
                    ));
                }
            } else if mem.needs_attack_order(heli, target.id, obs.tick, 26) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::TacticalMicro,
                    PlayerCommand::AttackEntity {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        target_id: target.id,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![heli.id],
                        kind_tag: ORDER_ATTACK,
                        target_id: target.id,
                        x: target.x,
                        z: target.z,
                    },
                ));
            }
            continue;
        }

        // 3. Enemy Production Building Raid (or 33.5t AWACS Spotting for 54-range Tanks if AA-defended!)
        let best_bldg = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production())
            .min_by(|a, b| {
                let sa = dist_sq(heli.x, heli.z, a.x, a.z).sqrt()
                    + (a.hp / a.max_hp.max(1.0)) * 28.0;
                let sb = dist_sq(heli.x, heli.z, b.x, b.z).sqrt()
                    + (b.hp / b.max_hp.max(1.0)) * 28.0;
                sa.total_cmp(&sb)
            });

        if let Some(bldg) = best_bldg {
            let standoff = if heli.rocket_count > 0 { 19.2 } else { 15.8 };
            let (hx, hz) = pick_safe_heli_hover(
                obs,
                mem,
                heli,
                bldg.x,
                bldg.z,
                standoff,
                home_x,
                home_z,
                &claimed_hover_pts,
            );
            let aa_at_hover = count_enemy_aa_at(obs, mem, hx, hz, 28.8);
            if aa_at_hover >= 1 && !friendly_tanks_near.is_empty() {
                let (ax, az) = pick_safe_heli_hover(
                    obs,
                    mem,
                    heli,
                    bldg.x,
                    bldg.z,
                    33.5,
                    home_x,
                    home_z,
                    &claimed_hover_pts,
                );
                claimed_hover_pts.push((ax, az));
                if mem.needs_move_order(heli, ax, az, obs.tick, 18, 2.5) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::TacticalMicro,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![heli.id],
                            x: ax,
                            z: az,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![heli.id],
                            kind_tag: ORDER_MOVE,
                            target_id: 0,
                            x: ax,
                            z: az,
                        },
                    ));
                }
            } else if aa_bazooka_danger || aa_at_hover >= 1 {
                claimed_hover_pts.push((hx, hz));
                if mem.needs_move_order(heli, hx, hz, obs.tick, 18, 2.4) {
                    out_cmds.push(PrioritizedCmd::with_commit(
                        CommandPriority::TacticalMicro,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![heli.id],
                            x: hx,
                            z: hz,
                            shift_queue: false,
                        },
                        CommitAction::UnitOrder {
                            unit_ids: vec![heli.id],
                            kind_tag: ORDER_MOVE,
                            target_id: 0,
                            x: hx,
                            z: hz,
                        },
                    ));
                }
            } else if mem.needs_attack_order(heli, bldg.id, obs.tick, 32) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::TacticalMicro,
                    PlayerCommand::AttackEntity {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        target_id: bldg.id,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![heli.id],
                        kind_tag: ORDER_ATTACK,
                        target_id: bldg.id,
                        x: bldg.x,
                        z: bldg.z,
                    },
                ));
            }
            continue;
        }

        // 3b. Pure AA-Bazooka evasion retreat if no high-value target is visible nearby
        if aa_bazooka_danger {
            let (sx, sz) = pick_safe_heli_hover(
                obs,
                mem,
                heli,
                home_x,
                home_z,
                14.0,
                home_x,
                home_z,
                &claimed_hover_pts,
            );
            if mem.needs_move_order(heli, sx, sz, obs.tick, 12, 2.5) {
                out_cmds.push(PrioritizedCmd::with_commit(
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        x: sx,
                        z: sz,
                        shift_queue: false,
                    },
                    CommitAction::UnitOrder {
                        unit_ids: vec![heli.id],
                        kind_tag: ORDER_MOVE,
                        target_id: 0,
                        x: sx,
                        z: sz,
                    },
                ));
            }
            continue;
        }

        // 4. AWACS Escort (`12.0` tiles AHEAD of our Tank spearhead -> `12 + 39 = 51` tiles spotting for 54t cannons!)
        let attacking_tanks: Vec<ObservedUnit> = obs
            .my_units
            .iter()
            .copied()
            .filter(|u| u.kind == UnitKind::Tank && mem.is_attacker(u.id))
            .chain(
                obs.ally_units
                    .iter()
                    .copied()
                    .filter(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, home_x, home_z) > 60.0 * 60.0),
            )
            .collect();

        let (sx, sz) = if !attacking_tanks.is_empty() {
            let ids: Vec<u32> = attacking_tanks.iter().map(|t| t.id).collect();
            let (ox, oz) = pick_exploration_target(
                obs,
                home_x,
                home_z,
                &mem.remembered_enemy_buildings,
                mem.scout_phase,
                true,
            );
            let (tcx, tcz) =
                vanguard_tank_centroid(&attacking_tanks, &ids, ox, oz, home_x, home_z);
            let dx = ox - tcx;
            let dz = oz - tcz;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            (
                (tcx + (dx / d) * 11.0).clamp(8.0, obs.map_width as f32 - 8.0),
                (tcz + (dz / d) * 11.0).clamp(8.0, obs.map_height as f32 - 8.0),
            )
        } else if !mem.is_attacker(heli.id) {
            mem.staging_point(obs, 20.0)
        } else {
            pick_exploration_target(
                obs,
                home_x,
                home_z,
                &mem.remembered_enemy_buildings,
                mem.scout_phase.wrapping_add(heli.id),
                true,
            )
        };

        if mem.needs_move_order(heli, sx, sz, obs.tick, 34, 4.0) {
            out_cmds.push(PrioritizedCmd::with_commit(
                CommandPriority::ArmyMovement,
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    x: sx,
                    z: sz,
                    shift_queue: false,
                },
                CommitAction::UnitOrder {
                    unit_ids: vec![heli.id],
                    kind_tag: ORDER_MOVE,
                    target_id: 0,
                    x: sx,
                    z: sz,
                },
            ));
        }
    }
}

fn count_enemy_aa_at(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    x: f32,
    z: f32,
    radius: f32,
) -> usize {
    let r2 = radius * radius;
    let inf_aa = obs
        .enemy_units
        .iter()
        .filter(|e| {
            e.kind == UnitKind::Infantry
                && !e.is_garrisoned()
                && (e.is_fortified() || (!e.is_moving() && !e.is_fortifying()))
                && dist_sq(x, z, e.x, e.z) < r2
        })
        .count();
    let civ_aa = mem
        .contested_civ_buildings
        .keys()
        .filter(|&&cid| {
            obs.civilian_buildings.iter().any(|c| {
                let civ_extra = ((c.footprint_x.max(c.footprint_z) as f32) - 3.0).max(0.0) * 0.5;
                let r = radius + civ_extra;
                c.id == cid && dist_sq(x, z, c.x, c.z) < r * r
            })
        })
        .count();
    inf_aa + civ_aa
}

/// Samples 16 candidate hover positions around `(tx, tz)` at `standoff` radius to avoid `28.0`-tile
/// Fortified/Stationary enemy AA Bazookas while keeping clean rocket/gun or 39.0-tile AWACS LOS!
#[allow(clippy::too_many_arguments)]
fn pick_safe_heli_hover(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    heli: &ObservedUnit,
    tx: f32,
    tz: f32,
    standoff: f32,
    home_x: f32,
    home_z: f32,
    claimed: &[(f32, f32)],
) -> (f32, f32) {
    let base_ang = (heli.z - tz).atan2(heli.x - tx);
    let max_x = obs.map_width as f32 - 6.0;
    let max_z = obs.map_height as f32 - 6.0;
    let mut best_pt = (
        (tx + base_ang.cos() * standoff).clamp(6.0, max_x),
        (tz + base_ang.sin() * standoff).clamp(6.0, max_z),
    );
    let mut best_score = f32::NEG_INFINITY;

    for s in 0..16 {
        let ang = base_ang + (s as f32) * (std::f32::consts::TAU / 16.0);
        let cx = (tx + ang.cos() * standoff).clamp(6.0, max_x);
        let cz = (tz + ang.sin() * standoff).clamp(6.0, max_z);

        let mut score = 0.0_f32;
        let d_target = dist_sq(cx, cz, tx, tz).sqrt();
        score -= (d_target - standoff).abs() * 6.0;

        let d_heli = dist_sq(cx, cz, heli.x, heli.z).sqrt();
        score -= d_heli * 0.50;

        let d_home = dist_sq(cx, cz, home_x, home_z).sqrt();
        score -= d_home * 0.08;

        // Round 6 AA: penalize 28.0-tile Fortified/Stationary Bazookas heavily; moving Inf have 0 AA!
        for e in &obs.enemy_units {
            if e.kind == UnitKind::Infantry && !e.is_garrisoned() {
                let de = dist_sq(cx, cz, e.x, e.z).sqrt();
                if e.is_fortified() {
                    if de < 30.2 {
                        score -= (30.5 - de) * 46.0;
                    }
                } else if !e.is_moving() && !e.is_fortifying() {
                    if de < 29.5 {
                        score -= (29.8 - de) * 32.0;
                    }
                } else if de < 13.5 {
                    score -= (14.0 - de) * 8.0;
                }
            } else if e.kind == UnitKind::Helicopter && e.rocket_count > 0 {
                let de = dist_sq(cx, cz, e.x, e.z).sqrt();
                if de < 22.5 {
                    score -= (23.0 - de) * 30.0;
                }
            }
        }
        for &cid in mem.contested_civ_buildings.keys() {
            if let Some(c) = obs.civilian_buildings.iter().find(|b| b.id == cid) {
                let civ_extra = ((c.footprint_x.max(c.footprint_z) as f32) - 3.0).max(0.0) * 0.5;
                let lim = 30.2 + civ_extra;
                let de = dist_sq(cx, cz, c.x, c.z).sqrt();
                if de < lim {
                    score -= (lim + 0.3 - de) * 46.0;
                }
            }
        }

        for &(ox, oz) in claimed {
            let dc = dist_sq(cx, cz, ox, oz).sqrt();
            if dc < 4.5 {
                score -= (4.5 - dc) * 14.0;
            }
        }

        if score > best_score {
            best_score = score;
            best_pt = (cx, cz);
        }
    }

    best_pt
}

/// Returns `42.5` tiles when a forward Spotter/Helicopter is lighting up `bldg` (or `31.2` tiles during
/// an overwhelming armor close-out so rear-row Tanks also enter `54.0` cannon range while staying
/// outside `28.0` Bazookas!), else `29.2` tiles for self-spotted (`30.0` vision) siege!
fn optimal_tank_siege_standoff(obs: &BotObservation<'_>, bldg: &ObservedBuilding) -> f32 {
    let team_tanks = obs
        .my_units
        .iter()
        .chain(obs.ally_units.iter())
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .count();
    let vis_enemy_tanks = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Tank)
        .count();
    let fort_near_bldg = obs
        .enemy_units
        .iter()
        .filter(|e| {
            e.kind == UnitKind::Infantry
                && e.is_fortified()
                && dist_sq(e.x, e.z, bldg.x, bldg.z) < 30.0 * 30.0
        })
        .count();
    let overwhelming_closeout = (team_tanks >= 5 && vis_enemy_tanks == 0 && fort_near_bldg <= 3)
        || (team_tanks >= 7 && team_tanks >= vis_enemy_tanks * 2 + 2);
    if overwhelming_closeout {
        return 31.0;
    }
    let spotted_by_non_tank = obs
        .my_units
        .iter()
        .chain(obs.ally_units.iter())
        .any(|u| {
            u.kind != UnitKind::Tank
                && !u.is_docked()
                && dist_sq(u.x, u.z, bldg.x, bldg.z) <= (u.kind.vision_radius() - 0.8).powi(2)
        });
    let tanks_lighting_bldg = obs
        .my_units
        .iter()
        .chain(obs.ally_units.iter())
        .filter(|u| {
            u.kind == UnitKind::Tank
                && !u.is_docked()
                && dist_sq(u.x, u.z, bldg.x, bldg.z) <= 29.6 * 29.6
        })
        .count();
    if obs.fow_at(bldg.x, bldg.z) == FowState::Visible
        && (spotted_by_non_tank || tanks_lighting_bldg >= 1)
    {
        36.8
    } else {
        29.2
    }
}

/// Chooses the main ground objective (base defense -> staging -> enemy structures/units -> FoW recon).
fn pick_ground_combat_target(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    _genome: &BotGenome,
    prefer_buildings: bool,
    is_attacker: bool,
) -> (f32, f32) {
    let (home_x, home_z) = mem.home(obs);

    // 1. Defend own & teammate production buildings immediately against base intruders!
    //    NEVER yank a distant attacking Vanguard across the map over a lone enemy Engineer or 1-2 light
    //    scouts when home defenders / intact structures can handle them!
    let intruders: Vec<&ObservedUnit> = obs
        .enemy_units
        .iter()
        .filter(|e| {
            if is_attacker && e.kind == UnitKind::Engineer {
                return false;
            }
            if prefer_buildings && e.kind.is_air() {
                return false;
            }
            if dist_sq(e.x, e.z, home_x, home_z) < 52.0 * 52.0 {
                return true;
            }
            obs.my_buildings
                .iter()
                .chain(obs.ally_buildings.iter())
                .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 42.0 * 42.0)
        })
        .collect();
    let ignore_minor_raid_for_vanguard = if is_attacker && !intruders.is_empty() {
        let intruder_power: f32 = intruders
            .iter()
            .map(|e| match e.kind {
                UnitKind::Tank | UnitKind::Helicopter => 4.0,
                UnitKind::Infantry => 1.0,
                UnitKind::Engineer => 0.0,
            })
            .sum();
        let home_def_power: f32 = obs
            .my_units
            .iter()
            .filter(|u| !mem.is_attacker(u.id) && !u.is_docked())
            .chain(obs.ally_units.iter().filter(|a| !a.is_docked()))
            .filter(|u| dist_sq(u.x, u.z, home_x, home_z) < 64.0 * 64.0)
            .map(|u| match u.kind {
                UnitKind::Tank | UnitKind::Helicopter => 4.0,
                UnitKind::Infantry => 1.0,
                UnitKind::Engineer => 0.0,
            })
            .sum();
        let vanguard_already_deep = obs.my_units.iter().any(|u| {
            mem.is_attacker(u.id)
                && u.kind == UnitKind::Tank
                && dist_sq(u.x, u.z, home_x, home_z) > 74.0 * 74.0
        });
        let any_bldg_hurt = obs
            .my_buildings
            .iter()
            .chain(obs.ally_buildings.iter())
            .any(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.78);
        vanguard_already_deep
            && !any_bldg_hurt
            && intruder_power <= 2.5
            && (home_def_power >= intruder_power || intruder_power <= 1.0)
    } else {
        false
    };
    if !ignore_minor_raid_for_vanguard {
        if let Some(threat) = intruders
            .into_iter()
            .min_by(|a, b| {
                dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
            })
        {
        // Round 6 Fix: Enemy Bazooka squads shell our 2,000-HP Barracks from up to 28.0 tiles!
        // Never clamp defending Infantry to `<= 9.8` tiles from home (`28 - 9.8 = 18.2 > 16.0` Rifle range!!);
        // close to `d - 12.2` whenever `threat` is within `34.0` tiles of any friendly building so EVERY
        // defender fires inside 16.0-tile Rifle range!
        if !is_attacker {
            let has_t2 = obs.my_buildings.iter().any(|b| {
                matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad) && b.is_complete()
            });
            let near_friendly_bldg = obs
                .my_buildings
                .iter()
                .chain(obs.ally_buildings.iter())
                .any(|b| b.kind.is_production() && dist_sq(threat.x, threat.z, b.x, b.z) < 34.0 * 34.0);
            let dx = threat.x - home_x;
            let dz = threat.z - home_z;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            if prefer_buildings {
                // CRITICAL: Defending/staging Tanks (`54.0` cannon range!) MUST hold 31.5t back from
                // `threat` (behind our Fortified Infantry wall, outside 28.0t enemy Bazookas!) instead
                // of solo-diving onto `(threat.x, threat.z)`!
                let tank_hold_d = (d - 31.5).clamp(7.5, 16.5);
                let tx = (home_x + (dx / d) * tank_hold_d).clamp(6.0, obs.map_width as f32 - 6.0);
                let tz = (home_z + (dz / d) * tank_hold_d).clamp(6.0, obs.map_height as f32 - 6.0);
                return obs.find_nearest_fair_passable(UnitKind::Tank, tx, tz, 6);
            }
            let hold_d = if !has_t2 && !near_friendly_bldg {
                (d - 13.0).clamp(8.5, 14.5)
            } else {
                (d - 12.2).clamp(6.5, 24.0)
            };
            let hx = (home_x + (dx / d) * hold_d).clamp(6.0, obs.map_width as f32 - 6.0);
            let hz = (home_z + (dz / d) * hold_d).clamp(6.0, obs.map_height as f32 - 6.0);
            return find_nearby_forest_tile(obs, hx, hz, 4, &[])
                .unwrap_or_else(|| obs.find_nearest_fair_passable(UnitKind::Infantry, hx, hz, 6));
            }
            return (threat.x, threat.z);
        }
    }

    // 1b. Defensive forward staging arc (ONLY intercept lone 1-2 unit Derrick raiders with unfortified
    //     Infantry — NEVER trickle solo staging Tanks 85t out into an enemy Bazooka army!)
    if !is_attacker {
        if !prefer_buildings && !mem.enemy_rush_detected {
            if let Some(raider) = obs
                .enemy_units
                .iter()
                .filter(|e| {
                    (mem.recent_enemy_inf < 8 || e.kind == UnitKind::Engineer)
                        && obs.oil_derricks.iter().any(|d| {
                            (d.team == obs.team_id
                                || (d.is_capturing() && d.garrison_count == obs.team_id)
                                || d.team == NEUTRAL_ID)
                                && dist_sq(d.x, d.z, home_x, home_z) <= 105.0 * 105.0
                                && dist_sq(e.x, e.z, d.x, d.z) <= 29.0 * 29.0
                                && obs
                                    .enemy_units
                                    .iter()
                                    .filter(|o| dist_sq(o.x, o.z, d.x, d.z) <= 30.0 * 30.0)
                                    .count()
                                    <= 3
                        })
                })
                .min_by(|a, b| {
                    dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
                })
            {
                return (raider.x, raider.z);
            }
        }

        let has_t2 = obs.my_buildings.iter().any(|b| {
            matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad) && b.is_complete()
        });
        // When enemy Helicopters are active, tuck staged Tanks (prefer_buildings == true) at 11.5 tiles
        // BEHIND our 17.5-tile Rifle Infantry AA screen so Helicopters can NEVER snipe staged Tanks for free!
        // NEVER stage non-attacking Tanks (`prefer_buildings == true`) IN FRONT OF our Infantry wall!
        // Keeping staged Tanks at 11.5..14.0t (behind our 13.8..18.5t Infantry screen) protects fresh
        // Tanks from 28.0-range Bazooka ambushes while their 54.0-range cannons still cover 65+ tiles!
        let enemy_within_75 = obs
            .enemy_units
            .iter()
            .any(|e| dist_sq(e.x, e.z, home_x, home_z) < 75.0 * 75.0);
        let stage_d = if mem.enemy_has_active_air(obs.tick) {
            if prefer_buildings { 11.5 } else { 17.5 }
        } else if has_t2 {
            if prefer_buildings {
                if enemy_within_75 || mem.recent_enemy_inf >= 10 {
                    11.5
                } else {
                    14.5
                }
            } else {
                18.5
            }
        } else if mem.enemy_rush_detected {
            // 13.8t forward wall + 16.0t Rifle range = 29.8t coverage (> 28.0t enemy Bazookas!!)!
            13.8
        } else {
            15.5
        };
        return mem.staging_point(obs, stage_d);
    }

    // 2. Attack visible enemy production buildings on clean center/flank concaves
    if prefer_buildings {
        if let Some(eb) = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production())
            .min_by(|a, b| {
                let sa = dist_sq(a.x, a.z, home_x, home_z).sqrt()
                    + (a.hp / a.max_hp.max(1.0)) * 45.0;
                let sb = dist_sq(b.x, b.z, home_x, home_z).sqrt()
                    + (b.hp / b.max_hp.max(1.0)) * 45.0;
                sa.total_cmp(&sb)
            })
        {
            let standoff = optimal_tank_siege_standoff(obs, eb);
            return siege_arc_point(obs, eb.x, eb.z, home_x, home_z, standoff, false);
        }
    }

    // 3. Engage visible enemy combat units (keeping clean standoff around enemy buildings)
    if let Some(enemy) = obs
        .enemy_units
        .iter()
        .filter(|e| !prefer_buildings || !e.kind.is_air())
        .min_by(|a, b| {
            dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
        })
    {
        if let Some(eb) = obs
            .enemy_buildings
            .iter()
            .find(|b| b.kind.is_production() && dist_sq(enemy.x, enemy.z, b.x, b.z) < 9.5 * 9.5)
        {
            return if prefer_buildings {
                let standoff = optimal_tank_siege_standoff(obs, eb);
                siege_arc_point(obs, eb.x, eb.z, home_x, home_z, standoff, false)
            } else {
                siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 11.5, true)
            };
        }
        return (enemy.x, enemy.z);
    }

    // 4. Visible enemy buildings for Infantry flank wings
    if let Some(eb) = obs
        .enemy_buildings
        .iter()
        .filter(|b| b.kind.is_production())
        .min_by(|a, b| {
            dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
        })
    {
        return siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 11.2, true);
    }

    // 5. Remembered enemy production building or committed FoW recon sector
    if !mem.remembered_enemy_buildings.is_empty() {
        return pick_exploration_target(
            obs,
            home_x,
            home_z,
            &mem.remembered_enemy_buildings,
            mem.scout_phase,
            false,
        );
    }
    if let Some((sx, sz, _)) = mem.committed_sector {
        return (sx, sz);
    }
    pick_exploration_target(
        obs,
        home_x,
        home_z,
        &mem.remembered_enemy_buildings,
        mem.scout_phase,
        false,
    )
}

/// Computes a standoff siege coordinate around `(bx, bz)`:
/// - Tanks (`flank_wings == false`) hold the direct center firing concave.
/// - Infantry (`flank_wings == true`) fan out onto outer flank wings (`+-72 deg`) so they NEVER
///   walk through Tank firing corridors or trigger friendly-fire hold-fire!
fn siege_arc_point(
    obs: &BotObservation<'_>,
    bx: f32,
    bz: f32,
    home_x: f32,
    home_z: f32,
    standoff: f32,
    flank_wings: bool,
) -> (f32, f32) {
    let base_ang = (home_z - bz).atan2(home_x - bx);
    let offset = if flank_wings {
        let side = if obs.player_id.is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let wing_slot = ((obs.player_id as usize / 2) % 4) as f32;
        side * (1.22 + wing_slot * 0.22)
    } else {
        let slot = ((obs.player_id as usize) % 5) as f32 - 2.0;
        slot * 0.26
    };
    let min_dist_sq = (standoff * 0.74).powi(2);
    let max_x = obs.map_width as f32 - 6.0;
    let max_z = obs.map_height as f32 - 6.0;
    let nav_kind = if flank_wings {
        UnitKind::Infantry
    } else {
        UnitKind::Tank
    };
    for cand_ang in [
        base_ang + offset,
        base_ang - offset,
        base_ang,
        base_ang + 0.36,
        base_ang - 0.36,
        base_ang + 0.68,
        base_ang - 0.68,
    ] {
        for r_try in [standoff, standoff + 3.2] {
            let raw_x = (bx + cand_ang.cos() * r_try).clamp(6.0, max_x);
            let raw_z = (bz + cand_ang.sin() * r_try).clamp(6.0, max_z);
            if dist_sq(raw_x, raw_z, bx, bz) < min_dist_sq {
                continue;
            }
            let (px, pz) = obs.find_nearest_fair_passable(nav_kind, raw_x, raw_z, 6);
            // For Tank standoff arcs, NEVER snap inside `standoff - 1.5` or inside `29.2t` of visible
            // enemy Fortified Bazooka Infantry (our 54t cannon still hits `bldg` from up to 53t!).
            let keep_standoff = flank_wings || dist_sq(px, pz, bx, bz) >= (standoff - 1.5).powi(2);
            let clear_of_bazookas = flank_wings
                || !obs.enemy_units.iter().any(|e| {
                    e.kind == UnitKind::Infantry
                        && e.is_fortified()
                        && dist_sq(px, pz, e.x, e.z) < 29.2 * 29.2
                })
                || dist_sq(px, pz, bx, bz) > 51.5 * 51.5;
            if keep_standoff && clear_of_bazookas && obs.is_fair_passable(nav_kind, px, pz) {
                return (px, pz);
            }
        }
    }
    let raw_x = (bx + base_ang.cos() * standoff).clamp(6.0, max_x);
    let raw_z = (bz + base_ang.sin() * standoff).clamp(6.0, max_z);
    obs.find_nearest_fair_passable(nav_kind, raw_x, raw_z, 8)
}

/// Home-anchored symmetric FoW frontier sweep across our own half of the map (`flank_pref` = `+1`
/// left/primary flank, `-1` right/opposite flank, `0` either), prioritizing elevated walkable peaks
/// first so 2 sweepers uncover ALL natural Oil Derricks symmetrically on every spawn side!
fn pick_own_half_fow_frontier(
    obs: &BotObservation<'_>,
    home: (f32, f32),
    scout_pos: (f32, f32),
    flank_pref: i8,
) -> Option<(f32, f32)> {
    let (hx, hz) = home;
    let (sx, sz) = scout_pos;
    let w = obs.map_width as f32;
    let h = obs.map_height as f32;
    let ox = (w - hx).clamp(16.0, w - 16.0);
    let oz = (h - hz).clamp(16.0, h - 16.0);
    let ax_x = ox - hx;
    let ax_z = oz - hz;

    let map_diag = (w * w + h * h).sqrt();
    let max_sweep_r = (map_diag * 0.43).clamp(124.0, 198.0);
    let mut best: Option<(f32, f32, f32)> = None;
    let step = 16.0_f32;
    for kz in -12..=12 {
        let z = hz + (kz as f32) * step;
        if z < 12.0 || z > h - 12.0 {
            continue;
        }
        for kx in -12..=12 {
            let x = hx + (kx as f32) * step;
            if x < 12.0 || x > w - 12.0 {
                continue;
            }
            let dh2 = dist_sq(x, z, hx, hz);
            let do2 = dist_sq(x, z, ox, oz);
            if dh2 >= 26.0 * 26.0
                && dh2 <= max_sweep_r * max_sweep_r
                && dh2 <= do2 * 1.02
                && obs.fow_at(x, z) == FowState::Unexplored
            {
                let cross = (x - hx) * ax_z - (z - hz) * ax_x;
                if flank_pref > 0 && cross < -180.0 {
                    continue;
                }
                if flank_pref < 0 && cross > 180.0 {
                    continue;
                }
                let (fx, fz) = if obs.terrain.is_terrain_passable(UnitKind::Infantry, x, z) {
                    (x, z)
                } else {
                    obs.find_nearest_fair_passable(UnitKind::Infantry, x, z, 6)
                };
                if obs.fow_at(fx, fz) == FowState::Unexplored
                    && obs.terrain.is_terrain_passable(UnitKind::Infantry, fx, fz)
                {
                    let elev = obs.terrain.sample_height(fx, fz);
                    let d_scout = dist_sq(fx, fz, sx, sz).sqrt();
                    let dh = dist_sq(fx, fz, hx, hz).sqrt();
                    let score = elev * 7.5 - d_scout * 0.42 - (dh - 66.0).abs() * 0.14;
                    if best.is_none_or(|b| score > b.0) {
                        best = Some((score, fx, fz));
                    }
                }
            }
        }
    }
    best.map(|(_, x, z)| (x, z))
}

/// Searches static terrain for a nearby passable `TerrainCell::Forest` tile (`0.60x` dmg + `3.2t`
/// stealth + Tank-crush immunity), falling back to `TerrainCell::Crops` (`0.80x` dmg + `12.0t`
/// stealth on open `Farmland`!) when no Forest is within `radius`.
fn find_nearby_forest_tile(
    obs: &BotObservation<'_>,
    cx: f32,
    cz: f32,
    radius: i32,
    claimed: &[(f32, f32)],
) -> Option<(f32, f32)> {
    let bx = cx.floor() as i32;
    let bz = cz.floor() as i32;
    let w = obs.map_width as i32;
    let h = obs.map_height as i32;

    let mut best_forest: Option<(f32, f32, f32)> = None;
    let mut best_crops: Option<(f32, f32, f32)> = None;
    for dz in -radius..=radius {
        let iz = bz + dz;
        if iz < 4 || iz >= h - 4 {
            continue;
        }
        for dx in -radius..=radius {
            let ix = bx + dx;
            if ix < 4 || ix >= w - 4 {
                continue;
            }
            let cell = obs.terrain.cell_at(ix as u32, iz as u32);
            if !matches!(cell, TerrainCell::Forest | TerrainCell::Crops) {
                continue;
            }
            let fx = ix as f32 + 0.5;
            let fz = iz as f32 + 0.5;
            if !obs.is_fair_passable(UnitKind::Infantry, fx, fz) {
                continue;
            }
            if claimed.iter().any(|&(ox, oz)| dist_sq(fx, fz, ox, oz) < 2.4 * 2.4) {
                continue;
            }
            let d = dist_sq(fx, fz, cx, cz).sqrt();
            let elev_bonus = (obs.terrain.sample_height(fx, fz) - 1.0).max(0.0) * 2.5;
            let score = d - elev_bonus;
            if cell == TerrainCell::Forest {
                if best_forest.is_none_or(|b| score < b.0) {
                    best_forest = Some((score, fx, fz));
                }
            } else if best_crops.is_none_or(|b| score < b.0) {
                best_crops = Some((score, fx, fz));
            }
        }
    }
    best_forest
        .or(best_crops)
        .map(|(_, x, z)| (x, z))
}

#[inline]
pub fn dist_sq(ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    let dx = ax - bx;
    let dz = az - bz;
    dx * dx + dz * dz
}

/// Returns `true` if `(px, pz)` is safe for a Field Combat Medic Engineer:
/// - `>= 23.5t` from all visible enemy Infantry/Helicopters, AND
/// - `>= 53.5t` from visible enemy Tanks, OR (`>= 35.5t` — outside `30.0t` enemy Tank self-vision! —
///   and screened behind at least 1 closer healthier friendly/ally Tank).
fn is_point_safe_for_field_medic(obs: &BotObservation<'_>, px: f32, pz: f32) -> bool {
    for e in &obs.enemy_units {
        match e.kind {
            UnitKind::Engineer => {}
            UnitKind::Tank => {
                let d2 = dist_sq(e.x, e.z, px, pz);
                if d2 < 35.5 * 35.5 {
                    return false;
                }
                if d2 < 53.5 * 53.5 {
                    let screened = obs
                        .my_units
                        .iter()
                        .chain(obs.ally_units.iter())
                        .any(|t| {
                            t.kind == UnitKind::Tank
                                && !t.is_docked()
                                && t.hp > t.max_hp * 0.50
                                && dist_sq(t.x, t.z, e.x, e.z) + 20.0 < d2
                        });
                    if !screened {
                        return false;
                    }
                }
            }
            _ => {
                if dist_sq(e.x, e.z, px, pz) < 23.5 * 23.5 {
                    return false;
                }
            }
        }
    }
    true
}

#[inline]
fn is_tank_safe_for_field_medic(obs: &BotObservation<'_>, tank: &ObservedUnit) -> bool {
    is_point_safe_for_field_medic(obs, tank.x, tank.z)
}

fn unit_group_centroid(
    units: &[ObservedUnit],
    ids: &[u32],
    fallback_x: f32,
    fallback_z: f32,
) -> (f32, f32) {
    let mut sx = 0.0_f32;
    let mut sz = 0.0_f32;
    let mut cnt = 0usize;
    for u in units {
        if ids.contains(&u.id) {
            sx += u.x;
            sz += u.z;
            cnt += 1;
        }
    }
    if cnt > 0 {
        (sx / cnt as f32, sz / cnt as f32)
    } else {
        (fallback_x, fallback_z)
    }
}

/// Computes the centroid of the forward **Vanguard Tank Cluster** (`<= 34.0t` of the Tank closest
/// to `(obj_x, obj_z)`), so newly spawned reinforcements leaving home NEVER yank forward Spotters,
/// escorting Infantry, Field Medics, or synchronized focus-fire 70+ tiles backward to midfield!
fn vanguard_tank_centroid(
    units: &[ObservedUnit],
    ids: &[u32],
    obj_x: f32,
    obj_z: f32,
    fallback_x: f32,
    fallback_z: f32,
) -> (f32, f32) {
    let lead = units
        .iter()
        .filter(|u| ids.contains(&u.id))
        .min_by(|a, b| dist_sq(a.x, a.z, obj_x, obj_z).total_cmp(&dist_sq(b.x, b.z, obj_x, obj_z)));
    let Some(lead_u) = lead else {
        return (fallback_x, fallback_z);
    };
    let mut sx = 0.0_f32;
    let mut sz = 0.0_f32;
    let mut cnt = 0usize;
    for u in units {
        if ids.contains(&u.id) && dist_sq(u.x, u.z, lead_u.x, lead_u.z) <= 34.0 * 34.0 {
            sx += u.x;
            sz += u.z;
            cnt += 1;
        }
    }
    if cnt > 0 {
        (sx / cnt as f32, sz / cnt as f32)
    } else {
        (lead_u.x, lead_u.z)
    }
}

/// Squared distance from point `(px, pz)` to line segment `(ax, az) -> (bx, bz)`.
#[inline]
fn point_to_segment_dist_sq(px: f32, pz: f32, ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    let vx = bx - ax;
    let vz = bz - az;
    let len2 = vx * vx + vz * vz;
    if len2 <= 1e-4 {
        return dist_sq(px, pz, ax, az);
    }
    let t = (((px - ax) * vx + (pz - az) * vz) / len2).clamp(0.0, 1.0);
    dist_sq(px, pz, ax + t * vx, az + t * vz)
}

/// Round 7 Off-Map Support & Team Comms Controller:
/// - `ArtilleryCall` ($1,000 / 60s cd): `11.25t`-scatter `FowState::Visible` surgical strikes on enemy
///   production buildings, fortified bridge/base Bazooka walls (`0.75x` dmg vs `0.095x` Tank shells!),
///   and static Tank/Bunker clusters — strictly friendly-fire safe (`>= 18t` from own buildings/units).
/// - `SmokeCall` ($500 / 30s cd): blinds backline enemy Tank/Bazooka batteries while we focus-fire their
///   front Tank 4v1, or screens retreating wounded Tanks / under-fire own buildings!
/// - `MapPing` (rate-limited, low-APM `Housekeeping`): `Defend`, `Attack`, and `Scrap` team coordination.
pub fn micro_support_abilities(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    out_cmds: &mut Vec<PrioritizedCmd>,
) {
    let (home_x, home_z) = mem.home(obs);
    let mut avail_credits = obs.economy.credits;

    let friendly_safe_for_arty = |tx: f32, tz: f32, fow: FowState| -> bool {
        let min_bldg_r = if fow == FowState::Visible { 19.0 } else { 31.0 };
        let min_unit_r = if fow == FowState::Visible { 17.5 } else { 29.0 };
        !obs.my_buildings
            .iter()
            .chain(obs.ally_buildings.iter())
            .any(|b| dist_sq(b.x, b.z, tx, tz) < min_bldg_r * min_bldg_r)
            && !obs
                .my_units
                .iter()
                .chain(obs.ally_units.iter())
                .any(|u| !u.is_docked() && dist_sq(u.x, u.z, tx, tz) < min_unit_r * min_unit_r)
    };

    let has_t2 = obs.my_buildings.iter().any(|b| {
        matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad) && b.is_complete()
    });
    let my_active_tanks = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .count();

    let (distinct_allies_sup, team_slot_sup) = team_role_info(obs);
    let banking_major_tech = mem.saving_second_factory
        || (mem.enemy_has_active_air(obs.tick)
            && !obs
                .my_buildings
                .iter()
                .chain(obs.ally_buildings.iter())
                .any(|b| b.kind == BuildingKind::Helipad));
    let my_2v2_arty_window = distinct_allies_sup == 0
        || (((obs.tick / 24) as usize) + team_slot_sup).is_multiple_of(2);
    let ally_recently_pinged_arty = |tx: f32, tz: f32| -> bool {
        obs.team_pings.iter().any(|p| {
            p.player_id != obs.player_id
                && p.kind == MapPingKind::Attack
                && p.age_ticks <= 280
                && dist_sq(p.x, p.z, tx, tz) < 24.0 * 24.0
        })
    };

    // 1. `ArtilleryCall` ($1,000, 60.0s cooldown) — strictly POST-T2 (`has_t2` & `>= 3` Tanks, or
    //    rich surplus `>= 2400 cr`), NEVER draining our `$2,200` 2nd-Factory / counter-air Helipad
    //    savings (`!banking_major_tech`), and staggered + ping-deduplicated in 2v2!
    let mut just_fired_arty: Option<(f32, f32)> = None;
    if has_t2
        && (my_active_tanks >= 3 || avail_credits >= 2400.0)
        && (!banking_major_tech || avail_credits >= 3200.0)
        && my_2v2_arty_window
        && mem.pending_build.is_none()
        && obs.economy.artillery_cooldown_sec <= 0.0
        && avail_credits >= 1000.0
        && mem
            .last_artillery_strike
            .is_none_or(|(_, _, t)| obs.tick.saturating_sub(t) > 100)
    {
        let mut best_arty: Option<(f32, f32, f32)> = None;

        // 1a. Live Visible enemy production buildings (`11.25t` tight scatter, offset +4.5t into
        //     enemy base interior / neighboring structure so forward Spotters stay outside 17.5t FF!)
        for eb in &obs.enemy_buildings {
            if !eb.kind.is_production() {
                continue;
            }
            let fow = obs.fow_at(eb.x, eb.z);
            if fow == FowState::Unexplored {
                continue;
            }
            if fow != FowState::Visible && avail_credits < 1800.0 && obs.tick < 9600 {
                continue;
            }
            let neighbor_eb = obs.enemy_buildings.iter().find(|ob| {
                ob.id != eb.id
                    && ob.kind.is_production()
                    && dist_sq(ob.x, ob.z, eb.x, eb.z) <= 20.0 * 20.0
            });
            let (aim_x, aim_z) = if let Some(nb) = neighbor_eb {
                (
                    (eb.x * 0.65 + nb.x * 0.35).clamp(6.0, obs.map_width as f32 - 6.0),
                    (eb.z * 0.65 + nb.z * 0.35).clamp(6.0, obs.map_height as f32 - 6.0),
                )
            } else {
                let away_x = eb.x - home_x;
                let away_z = eb.z - home_z;
                let ad = (away_x * away_x + away_z * away_z).sqrt().max(1.0);
                (
                    (eb.x + (away_x / ad) * 4.2).clamp(6.0, obs.map_width as f32 - 6.0),
                    (eb.z + (away_z / ad) * 4.2).clamp(6.0, obs.map_height as f32 - 6.0),
                )
            };
            let aim_fow = obs.fow_at(aim_x, aim_z);
            let (final_x, final_z, final_fow) =
                if aim_fow == FowState::Visible && friendly_safe_for_arty(aim_x, aim_z, aim_fow) {
                    (aim_x, aim_z, aim_fow)
                } else if friendly_safe_for_arty(eb.x, eb.z, fow) {
                    (eb.x, eb.z, fow)
                } else {
                    continue;
                };
            if ally_recently_pinged_arty(final_x, final_z) {
                continue;
            }
            let nearby_defenders = obs
                .enemy_units
                .iter()
                .filter(|e| dist_sq(e.x, e.z, final_x, final_z) < 13.0 * 13.0)
                .count() as f32;
            let dual_bldg_bonus = if neighbor_eb.is_some() { 24.0 } else { 0.0 };
            let kind_score = match eb.kind {
                BuildingKind::Factory => 115.0,
                BuildingKind::Helipad => 100.0,
                BuildingKind::Barracks => 92.0,
                _ => 40.0,
            };
            let vis_bonus = if final_fow == FowState::Visible { 55.0 } else { 0.0 };
            let score = kind_score + vis_bonus + dual_bldg_bonus + nearby_defenders * 14.0;
            if best_arty.is_none_or(|b| score > b.0) {
                best_arty = Some((score, final_x, final_z));
            }
        }

        // 1b. Dense Visible STATIONARY / FORTIFIED enemy cluster (`15.0s` warning misses moving units;
        //     only target dug-in Fortified Bazooka walls, Garrisoned Bunkers, & static siege lines!)
        for e in &obs.enemy_units {
            if e.kind.is_air() || e.is_moving() || obs.fow_at(e.x, e.z) != FowState::Visible {
                continue;
            }
            let mut cluster_val = 0.0_f32;
            let mut cx = 0.0_f32;
            let mut cz = 0.0_f32;
            let mut fort_or_static_cnt = 0usize;
            for o in &obs.enemy_units {
                if !o.kind.is_air() && !o.is_moving() && dist_sq(e.x, e.z, o.x, o.z) <= 10.0 * 10.0 {
                    let w = match o.kind {
                        UnitKind::Infantry if o.is_fortified() => 26.0,
                        UnitKind::Tank => 24.0,
                        UnitKind::Engineer if o.is_working() => 20.0,
                        _ => 0.0,
                    };
                    if w > 0.0 {
                        cluster_val += w;
                        cx += o.x;
                        cz += o.z;
                        fort_or_static_cnt += 1;
                    }
                }
            }
            if fort_or_static_cnt >= 4 && cluster_val >= 92.0 {
                cx /= fort_or_static_cnt as f32;
                cz /= fort_or_static_cnt as f32;
                if obs.fow_at(cx, cz) == FowState::Visible
                    && !ally_recently_pinged_arty(cx, cz)
                    && friendly_safe_for_arty(cx, cz, FowState::Visible)
                    && best_arty.is_none_or(|b| cluster_val > b.0)
                {
                    best_arty = Some((cluster_val, cx, cz));
                }
            }
        }

        // 1c. Shroud fallback on remembered enemy Factory/Barracks when pushing with >= 4 Tanks or rich
        if best_arty.is_none() && (my_active_tanks >= 4 || avail_credits >= 1650.0 || obs.tick >= 9600) {
            for rb in &mem.remembered_enemy_buildings {
                let fow = obs.fow_at(rb.x, rb.z);
                if fow != FowState::Unexplored
                    && !ally_recently_pinged_arty(rb.x, rb.z)
                    && friendly_safe_for_arty(rb.x, rb.z, fow)
                {
                    let score = match rb.kind {
                        BuildingKind::Factory => 75.0,
                        BuildingKind::Helipad => 68.0,
                        _ => 60.0,
                    };
                    if best_arty.is_none_or(|b| score > b.0) {
                        best_arty = Some((score, rb.x, rb.z));
                    }
                }
            }
        }

        if let Some((_, ax, az)) = best_arty {
            let ax = ax.clamp(6.0, obs.map_width as f32 - 6.0);
            let az = az.clamp(6.0, obs.map_height as f32 - 6.0);
            out_cmds.push(PrioritizedCmd::with_commit(
                CommandPriority::TacticalMicro,
                PlayerCommand::ArtilleryCall {
                    player_id: obs.player_id,
                    x: ax,
                    z: az,
                },
                CommitAction::ArtilleryStrike { x: ax, z: az },
            ));
            just_fired_arty = Some((ax, az));
            avail_credits -= 1000.0;
        }
    }

    // 2. `SmokeCall` ($500, 30.0s cooldown) — strictly surplus-gated (`>= $820` unless saving an
    //    endangered own building, NEVER burning our Tank/Helipad/2nd-Factory savings or double-smoking in 2v2!)
    let my_2v2_smoke_window = distinct_allies_sup == 0
        || (((obs.tick / 160) as usize) + team_slot_sup).is_multiple_of(2);
    let critical_bldg_under_fire = obs
        .my_buildings
        .iter()
        .any(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.58);
    if has_t2
        && mem.pending_build.is_none()
        && obs.economy.smoke_cooldown_sec <= 0.0
        && avail_credits >= if critical_bldg_under_fire { 500.0 } else { 820.0 }
        && (!banking_major_tech || critical_bldg_under_fire || avail_credits >= 2500.0)
        && (my_2v2_smoke_window || critical_bldg_under_fire)
        && mem
            .last_smoke_strike
            .is_none_or(|(_, _, t)| obs.tick.saturating_sub(t) > 100)
    {
        let already_smoked = |x: f32, z: f32| -> bool {
            obs.smoke_clouds
                .iter()
                .any(|s| s.remaining_sec > 4.0 && dist_sq(s.x, s.z, x, z) < 9.5 * 9.5)
        };
        let mut smoke_pt: Option<(f32, f32)> = None;

        let active_tanks: Vec<ObservedUnit> = obs
            .my_units
            .iter()
            .copied()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
            .collect();

        // 2a. Screen retreating / heavily-wounded friendly Tanks from 54t enemy Tank LoS!
        let wounded_under_fire: Vec<ObservedUnit> = active_tanks
            .iter()
            .copied()
            .filter(|t| {
                (t.hp < t.max_hp * 0.50 || obs.tick < mem.regroup_until_tick)
                    && obs.enemy_units.iter().any(|e| {
                        e.kind == UnitKind::Tank && dist_sq(e.x, e.z, t.x, t.z) < 53.5 * 53.5
                    })
            })
            .collect();
        if wounded_under_fire.len() >= 2
            || (wounded_under_fire.len() == 1 && obs.tick < mem.regroup_until_tick)
        {
            let w_ids: Vec<u32> = wounded_under_fire.iter().map(|t| t.id).collect();
            let (wx, wz) = unit_group_centroid(&wounded_under_fire, &w_ids, home_x, home_z);
            if let Some(et) = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind == UnitKind::Tank)
                .min_by(|a, b| dist_sq(wx, wz, a.x, a.z).total_cmp(&dist_sq(wx, wz, b.x, b.z)))
            {
                let dx = et.x - wx;
                let dz = et.z - wz;
                let d = (dx * dx + dz * dz).sqrt().max(1.0);
                if d > 16.0 {
                    let sx = (wx + (dx / d) * 10.5).clamp(6.0, obs.map_width as f32 - 6.0);
                    let sz = (wz + (dz / d) * 10.5).clamp(6.0, obs.map_height as f32 - 6.0);
                    if obs.fow_at(sx, sz) != FowState::Unexplored && !already_smoked(sx, sz) {
                        smoke_pt = Some((sx, sz));
                    }
                }
            }
        }

        // 2b. Defeat-in-Detail Backline Blind (Sightline-Safe!):
        //     Drop smoke ONLY on secondary enemy Tanks / Fortified Bazooka batteries that sit STRICTLY
        //     BEHIND our primary focus target (`>= 8.5t` deeper) OR `>= 10.5t` off our sightline corridor
        //     to `front_focus` AND `avoid_bldg`, so we NEVER block our own FoW sightline onto the enemy
        //     Factory or primary focus Tank!
        if smoke_pt.is_none() && active_tanks.len() >= 2 {
            let opp_x = (obs.map_width as f32 - home_x).clamp(16.0, obs.map_width as f32 - 16.0);
            let opp_z = (obs.map_height as f32 - home_z).clamp(16.0, obs.map_height as f32 - 16.0);
            let t_ids: Vec<u32> = active_tanks.iter().map(|t| t.id).collect();
            let (tcx, tcz) =
                vanguard_tank_centroid(&active_tanks, &t_ids, opp_x, opp_z, home_x, home_z);
            let front_focus = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind == UnitKind::Tank && dist_sq(tcx, tcz, e.x, e.z) < 54.5 * 54.5)
                .min_by(|a, b| {
                    let sa = (a.hp / a.max_hp.max(1.0)) * 38.0 + dist_sq(tcx, tcz, a.x, a.z).sqrt() * 0.42;
                    let sb = (b.hp / b.max_hp.max(1.0)) * 38.0 + dist_sq(tcx, tcz, b.x, b.z).sqrt() * 0.42;
                    sa.total_cmp(&sb)
                });
            let avoid_bldg = obs
                .enemy_buildings
                .iter()
                .filter(|b| b.kind.is_production() && dist_sq(tcx, tcz, b.x, b.z) < 58.0 * 58.0)
                .min_by(|a, b| dist_sq(tcx, tcz, a.x, a.z).total_cmp(&dist_sq(tcx, tcz, b.x, b.z)));

            let blocks_sightline = |sx: f32, sz: f32, tx: f32, tz: f32| -> bool {
                let d_smoke = dist_sq(tcx, tcz, sx, sz).sqrt();
                let d_tgt = dist_sq(tcx, tcz, tx, tz).sqrt();
                if d_smoke >= d_tgt + 8.5 {
                    return false;
                }
                point_to_segment_dist_sq(sx, sz, tcx, tcz, tx, tz) < 10.8 * 10.8
            };

            let mut best_blind: Option<(f32, f32, f32)> = None;
            for cand in &obs.enemy_units {
                if cand.kind.is_air() || obs.fow_at(cand.x, cand.z) == FowState::Unexplored {
                    continue;
                }
                if dist_sq(cand.x, cand.z, tcx, tcz) < 18.0 * 18.0
                    || dist_sq(cand.x, cand.z, tcx, tcz) > 60.0 * 60.0
                    || already_smoked(cand.x, cand.z)
                {
                    continue;
                }
                if front_focus.is_some_and(|f| dist_sq(cand.x, cand.z, f.x, f.z) < 11.5 * 11.5) {
                    continue;
                }
                if avoid_bldg.is_some_and(|b| dist_sq(cand.x, cand.z, b.x, b.z) < 11.5 * 11.5) {
                    continue;
                }
                if active_tanks
                    .iter()
                    .any(|t| dist_sq(t.x, t.z, cand.x, cand.z) < 13.0 * 13.0)
                {
                    continue;
                }
                let mut blind_val = 0.0_f32;
                for o in &obs.enemy_units {
                    if dist_sq(cand.x, cand.z, o.x, o.z) <= 7.2 * 7.2 {
                        blind_val += match o.kind {
                            UnitKind::Tank => 28.0,
                            UnitKind::Infantry if o.is_fortified() || !o.is_moving() => 15.0,
                            _ => 0.0,
                        };
                    }
                }
                if blind_val >= 28.0 && best_blind.is_none_or(|b| blind_val > b.0) {
                    let dx = tcx - cand.x;
                    let dz = tcz - cand.z;
                    let d = (dx * dx + dz * dz).sqrt().max(1.0);
                    let sx = (cand.x + (dx / d) * 2.5).clamp(6.0, obs.map_width as f32 - 6.0);
                    let sz = (cand.z + (dz / d) * 2.5).clamp(6.0, obs.map_height as f32 - 6.0);
                    let blocks_focus = front_focus.is_some_and(|f| blocks_sightline(sx, sz, f.x, f.z));
                    let blocks_bldg = avoid_bldg.is_some_and(|b| blocks_sightline(sx, sz, b.x, b.z));
                    if !blocks_focus
                        && !blocks_bldg
                        && obs.fow_at(sx, sz) != FowState::Unexplored
                        && !already_smoked(sx, sz)
                    {
                        best_blind = Some((blind_val, sx, sz));
                    }
                }
            }
            if let Some((_, sx, sz)) = best_blind {
                smoke_pt = Some((sx, sz));
            }
        }

        // 2c. Shield an own damaged production building being shelled from long range (> 20t)
        if smoke_pt.is_none() {
            if let Some(ub) = obs.my_buildings.iter().find(|b| {
                b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.68
            }) {
                if let Some(sheller) = obs
                    .enemy_units
                    .iter()
                    .filter(|e| {
                        matches!(e.kind, UnitKind::Tank | UnitKind::Infantry)
                            && (20.0 * 20.0..=55.0 * 55.0).contains(&dist_sq(e.x, e.z, ub.x, ub.z))
                    })
                    .min_by(|a, b| {
                        dist_sq(ub.x, ub.z, a.x, a.z).total_cmp(&dist_sq(ub.x, ub.z, b.x, b.z))
                    })
                {
                    let dx = sheller.x - ub.x;
                    let dz = sheller.z - ub.z;
                    let d = (dx * dx + dz * dz).sqrt().max(1.0);
                    let sx = (ub.x + (dx / d) * 10.0).clamp(6.0, obs.map_width as f32 - 6.0);
                    let sz = (ub.z + (dz / d) * 10.0).clamp(6.0, obs.map_height as f32 - 6.0);
                    if obs.fow_at(sx, sz) != FowState::Unexplored && !already_smoked(sx, sz) {
                        smoke_pt = Some((sx, sz));
                    }
                }
            }
        }

        if let Some((sx, sz)) = smoke_pt {
            out_cmds.push(PrioritizedCmd::with_commit(
                CommandPriority::TacticalMicro,
                PlayerCommand::SmokeCall {
                    player_id: obs.player_id,
                    x: sx,
                    z: sz,
                },
                CommitAction::SmokeStrike { x: sx, z: sz },
            ));
        }
    }

    // 3. Tactical Team `MapPing` (STRICTLY 2v2+ ONLY — zero APM wasted in 1v1!)
    let has_teammates = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
    let ping_cd = if just_fired_arty.is_some() { 45 } else { 420 };
    if has_teammates
        && mem
            .last_ping_tick
            .is_none_or(|t| obs.tick.saturating_sub(t) >= ping_cd)
    {
        let base_attacker = obs.enemy_units.iter().find(|e| {
            e.kind != UnitKind::Engineer
                && obs
                    .my_buildings
                    .iter()
                    .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 34.0 * 34.0)
        });
        let ping_choice = if let Some((ax, az)) = just_fired_arty {
            Some((MapPingKind::Attack, ax, az))
        } else if let Some(att) = base_attacker {
            Some((MapPingKind::Defend, att.x, att.z))
        } else if let Some((ax, az, t)) = mem.last_artillery_strike {
            if obs.tick.saturating_sub(t) <= 30 {
                Some((MapPingKind::Attack, ax, az))
            } else {
                None
            }
        } else if !mem.committed_attackers.is_empty()
            && obs.tick.saturating_sub(mem.wave_state_tick) <= 24
        {
            obs.enemy_buildings
                .iter()
                .find(|b| b.kind.is_production())
                .map(|b| (MapPingKind::Attack, b.x, b.z))
                .or_else(|| {
                    mem.remembered_enemy_buildings
                        .first()
                        .map(|rb| (MapPingKind::Attack, rb.x, rb.z))
                })
        } else {
            None
        };

        if let Some((kind, px, pz)) = ping_choice {
            out_cmds.push(PrioritizedCmd::with_commit(
                CommandPriority::Housekeeping,
                PlayerCommand::MapPing {
                    player_id: obs.player_id,
                    kind,
                    x: px,
                    z: pz,
                },
                CommitAction::MapPingSent,
            ));
        }
    }
}

/// Deterministic priority-sorted 80-APM budgeter that:
/// 1. Reserves rolling 60s APM cushion for `CriticalSurvival`, `MacroProduction`, and `TacticalMicro`
///    by deferring `Housekeeping`/`ArmyMovement` when rolling 60s headroom drops low,
/// 2. Stops cleanly when `apm.available_budget(tick) == 0` (`0` internal & `0` arena APM drops!), and
/// 3. Commits tactical memory ONLY for admitted commands.
pub fn admit_and_commit_prioritized(
    apm: &mut ApmLimiter,
    mem: &mut TacticalMemory,
    tick: u32,
    cmds: Vec<PlayerCommandOrPrio>,
) -> Vec<PlayerCommand> {
    while let Some(&front) = mem.admitted_cmd_ticks.front() {
        if tick.saturating_sub(front) >= APM_WINDOW_TICKS {
            mem.admitted_cmd_ticks.pop_front();
        } else {
            break;
        }
    }
    if cmds.is_empty() {
        return Vec::new();
    }
    let mut indexed: Vec<(usize, PrioritizedCmd)> = cmds.into_iter().enumerate().collect();
    indexed.sort_by_key(|(idx, pc)| (pc.priority, *idx));

    let mut admitted = Vec::new();
    for (_, pc) in indexed {
        if apm.available_budget(tick) == 0 {
            break;
        }
        let window_rem = (MAX_APM as usize).saturating_sub(mem.admitted_cmd_ticks.len());
        if pc.priority == CommandPriority::Housekeeping {
            let is_ping = matches!(pc.cmd, PlayerCommand::MapPing { .. });
            let is_rally = matches!(pc.cmd, PlayerCommand::SetRally { .. });
            if (is_ping && window_rem <= 16) || (!is_rally && window_rem <= 8) {
                continue;
            }
        } else if pc.priority == CommandPriority::ArmyMovement && window_rem <= 3 {
            continue;
        }
        if apm.try_consume(tick) {
            mem.admitted_cmd_ticks.push_back(tick);
            mem.apply_commit(tick, pc.commit);
            admitted.push(pc.cmd);
        }
    }
    admitted
}

type PlayerCommandOrPrio = PrioritizedCmd;
