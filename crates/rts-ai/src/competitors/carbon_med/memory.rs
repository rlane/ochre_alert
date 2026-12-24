//! Persistent FoW tactical memory, order deduplication, rush/air intelligence, and 2nd-Factory latch.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use rts_sim::types::{BuildingKind, FowState, UnitKind};
use rts_sim::vars::defaults;
use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::genes::Params;
use super::orders::{CommitAction, IssuedOrder, PendingBuild, PrioritizedCmd, RememberedBuilding, ORDER_ATTACK, ORDER_DOCK, ORDER_FORTIFY, ORDER_MOVE, ORDER_RELOAD, ORDER_WORK};
use super::placement::{find_build_site_with_fallback, is_valid_build_site_relaxed};
use super::recon::{civ_extra_r, dist_sq, has_complete_t2, has_teammate, opp_base, pick_exploration_target, step_clamped};
use super::wave::refresh_wave_controller;

#[derive(Debug, Clone, Default)]
pub struct TacticalMemory {
    pub home_pos: Option<(f32, f32)>,
    pub pending_build: Option<PendingBuild>, pub build_retry_count: u32, pub failed_build_sites: Vec<(f32, f32)>,
    pub rallied_buildings: BTreeSet<u32>, pub reloading_helis: BTreeSet<u32>,
    pub remembered_enemy_buildings: Vec<RememberedBuilding>, pub contested_civ_buildings: BTreeMap<u32, u32>,
    pub committed_sector: Option<(f32, f32, u32)>, pub committed_attackers: BTreeSet<u32>,
    pub wave_state_tick: u32, pub regroup_until_tick: u32,
    pub last_unit_order: BTreeMap<u32, IssuedOrder>, pub last_hold_fire_order: BTreeMap<u32, (bool, u32)>,
    pub last_eng_queued_tick: Option<u32>, pub admitted_cmd_ticks: VecDeque<u32>,
    pub spotter_id: Option<u32>, pub sweeper_2_id: Option<u32>, pub observer_id: Option<u32>,
    pub pre_t2_spotter_used: bool, pub pre_t2_observer_attempts: u8, pub scout_phase: u32, pub spotter_flank_sign: i8,
    pub seen_own_tank_ids: BTreeSet<u32>, pub field_medic_id: Option<u32>,
    pub wounded_tank_until: BTreeMap<u32, u32>, pub lof_sidestep_until: BTreeMap<u32, u32>,
    pub docking_vehicles: BTreeMap<u32, (u32, u32)>, pub prev_own_hp: BTreeMap<u32, f32>,
    pub last_artillery_strike: Option<(f32, f32, u32)>, pub last_smoke_strike: Option<(f32, f32, u32)>, pub last_ping_tick: Option<u32>,
    pub prev_own_eng_pos: BTreeMap<u32, (f32, f32)>, pub engineer_death_zones: Vec<(f32, f32, u32)>,
    pub saving_second_factory: bool, pub saving_second_factory_since: u32, pub second_factory_cooldown_until: u32,
    pub enemy_rush_detected: bool, pub enemy_rush_advancing: bool, pub blunted_enemy_rush: bool,
    pub last_rush_advance_tick: Option<u32>, pub peak_pre_t2_enemy_inf: usize,
    pub seen_enemy_inf_ticks: BTreeMap<u32, u32>, pub seen_enemy_t2_bldg: bool,
    pub last_seen_enemy_air_tick: Option<u32>, pub peak_enemy_air_seen: usize,
    pub recent_enemy_inf: usize, pub recent_enemy_tanks: usize, pub recent_enemy_helis: usize, pub last_intel_decay_tick: u32,
}

impl TacticalMemory {
    #[inline] pub fn distinct_enemy_inf_recent(&self) -> usize { self.seen_enemy_inf_ticks.len() }
    #[inline] pub fn has_pending_engineer(&self, tick: u32) -> bool { self.last_eng_queued_tick.is_some_and(|t| tick.saturating_sub(t) < 126) }
    #[inline] pub fn is_attacker(&self, unit_id: u32) -> bool { self.committed_attackers.contains(&unit_id) }

    #[inline]
    pub fn enemy_has_active_air(&self, tick: u32) -> bool {
        self.last_seen_enemy_air_tick.is_some_and(|t| tick.saturating_sub(t) <= 960)
            || self.remembered_enemy_buildings.iter().any(|b| b.kind == BuildingKind::Helipad)
    }

    pub fn home(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        self.home_pos.unwrap_or((obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5))
    }

    pub fn safe_rear_point(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        let (hx, hz) = self.home(obs);
        let (rx, rz) = step_clamped(obs, hx, hz, hx - obs.map_width as f32 * 0.5, hz - obs.map_height as f32 * 0.5, 1.0, 7.5, 6.0);
        obs.find_nearest_fair_passable(UnitKind::Engineer, rx, rz, 8)
    }

    pub fn staging_point(&self, obs: &BotObservation<'_>, staging_dist: f32) -> (f32, f32) {
        let (hx, hz) = self.home(obs);
        let (sx, sz) = step_clamped(obs, hx, hz, obs.map_width as f32 * 0.5 - hx, obs.map_height as f32 * 0.5 - hz, 1.0, staging_dist, 8.0);
        obs.find_nearest_fair_passable(UnitKind::Tank, sx, sz, 10)
    }

    pub fn needs_move_order(&self, unit: &ObservedUnit, tx: f32, tz: f32, now: u32, min_cd: u32, tol: f32) -> bool {
        if dist_sq(unit.x, unit.z, tx, tz) <= (tol * 0.72).powi(2) && !unit.is_moving() { return false; }
        let Some(prev) = self.last_unit_order.get(&unit.id) else { return true; };
        let dt = now.saturating_sub(prev.tick);
        if dt < min_cd { return false; }
        if prev.kind_tag == ORDER_MOVE && dist_sq(prev.x, prev.z, tx, tz) <= tol * tol {
            if (unit.is_busy || unit.is_moving()) && dt < 320 { return false; }
            if !unit.is_moving() && dist_sq(prev.x, prev.z, tx, tz) <= (tol * 0.85).powi(2) && dt < 240 { return false; }
        }
        true
    }

    pub fn filter_stale_moves(&self, units: &[ObservedUnit], ids: Vec<u32>, tx: f32, tz: f32, now: u32, cd_fn: impl Fn(&ObservedUnit) -> u32, tol: f32) -> Vec<u32> {
        ids.into_iter().filter(|&id| units.iter().find(|u| u.id == id).is_some_and(|u| self.needs_move_order(u, tx, tz, now, cd_fn(u), tol))).collect()
    }

    pub fn needs_attack_order(&self, unit: &ObservedUnit, target_id: u32, now: u32, min_cd: u32) -> bool {
        !self.last_unit_order.get(&unit.id).is_some_and(|p| {
            let dt = now.saturating_sub(p.tick);
            dt < min_cd || (p.kind_tag == ORDER_ATTACK && p.target_id == target_id && (unit.is_busy || unit.is_shooting() || unit.is_fortified()) && dt < 320)
        })
    }

    pub fn needs_work_order(&self, unit: &ObservedUnit, target_id: u32, now: u32, min_cd: u32) -> bool {
        !self.last_unit_order.get(&unit.id).is_some_and(|p| {
            let dt = now.saturating_sub(p.tick);
            dt < min_cd || (p.kind_tag == ORDER_WORK && p.target_id == target_id && (unit.is_busy || unit.is_working()) && dt < 360)
        })
    }

    pub fn needs_fortify_order(&self, unit: &ObservedUnit, enable: bool, now: u32) -> bool {
        !self.last_unit_order.get(&unit.id).is_some_and(|p| p.kind_tag == ORDER_FORTIFY && p.target_id == u32::from(enable) && now.saturating_sub(p.tick) < 36)
    }

    pub fn needs_hold_fire_order(&self, unit: &ObservedUnit, enable: bool, now: u32) -> bool {
        unit.is_hold_fire() != enable && !self.last_hold_fire_order.get(&unit.id).is_some_and(|&(en, t)| en == enable && now.saturating_sub(t) < 30)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_move(&self, obs: &BotObservation<'_>, out: &mut Vec<PrioritizedCmd>, prio: CommandPriority, u: &ObservedUnit, tx: f32, tz: f32, cd: u32, tol: f32) {
        if self.needs_move_order(u, tx, tz, obs.tick, cd, tol) { out.push(PrioritizedCmd::move_units(prio, obs.player_id, vec![u.id], tx, tz)); }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_work_bldg(&self, obs: &BotObservation<'_>, out: &mut Vec<PrioritizedCmd>, prio: CommandPriority, u: &ObservedUnit, bid: u32, bx: f32, bz: f32, cd: u32) {
        if self.needs_work_order(u, bid, obs.tick, cd) { out.push(PrioritizedCmd::work_bldg(prio, obs.player_id, vec![u.id], bid, bx, bz)); }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn dodge_artillery(&self, obs: &BotObservation<'_>, out: &mut Vec<PrioritizedCmd>, u: &ObservedUnit, hx: f32, hz: f32, r: f32, step: f32, margin: f32) -> bool {
        let Some((ax, az, _)) = self.last_artillery_strike else { return false; };
        if dist_sq(u.x, u.z, ax, az) >= r * r { return false; }
        let (raw_x, raw_z) = step_clamped(obs, ax, az, u.x - ax + (hx - ax) * 0.25, u.z - az + (hz - az) * 0.25, 0.5, step, margin);
        let (rx, rz) = obs.find_nearest_fair_passable(u.kind, raw_x, raw_z, 6);
        self.push_move(obs, out, CommandPriority::CriticalSurvival, u, rx, rz, 14, 2.2);
        true
    }

    pub fn apply_commit(&mut self, tick: u32, commit: CommitAction) {
        match commit {
            CommitAction::None => {}
            CommitAction::PendingBuild(mut pb) => {
                pb.issued_tick = tick;
                self.pending_build = Some(pb);
                self.last_unit_order.insert(pb.engineer_id, IssuedOrder { tick, kind_tag: ORDER_WORK, target_id: 0, x: pb.x, z: pb.z });
            }
            CommitAction::QueuedEngineer(_) => self.last_eng_queued_tick = Some(tick),
            CommitAction::RalliedBuilding(bid) => { self.rallied_buildings.insert(bid); }
            CommitAction::ReloadingHeli { heli_id, pad_id, x, z } => {
                self.reloading_helis.insert(heli_id);
                self.last_unit_order.insert(heli_id, IssuedOrder { tick, kind_tag: ORDER_RELOAD, target_id: pad_id, x, z });
            }
            CommitAction::DockingVehicle { unit_id, bldg_id, x, z } => {
                self.docking_vehicles.insert(unit_id, (bldg_id, tick));
                self.last_unit_order.insert(unit_id, IssuedOrder { tick, kind_tag: ORDER_DOCK, target_id: bldg_id, x, z });
            }
            CommitAction::ArtilleryStrike { x, z } => self.last_artillery_strike = Some((x, z, tick)),
            CommitAction::SmokeStrike { x, z } => self.last_smoke_strike = Some((x, z, tick)),
            CommitAction::MapPingSent => self.last_ping_tick = Some(tick),
            CommitAction::HoldFireOrder { unit_ids, enable } => { for uid in unit_ids { self.last_hold_fire_order.insert(uid, (enable, tick)); } }
            CommitAction::UnitOrder { unit_ids, kind_tag, target_id, x, z } => {
                for uid in unit_ids { self.last_unit_order.insert(uid, IssuedOrder { tick, kind_tag, target_id, x, z }); }
            }
        }
    }

    pub fn refresh(&mut self, obs: &BotObservation<'_>, params: &Params) {
        if let Some(b) = obs.my_buildings.iter().find(|b| b.kind == BuildingKind::Barracks).or_else(|| obs.my_buildings.first()) {
            if self.home_pos.is_none() || obs.my_buildings.len() == 1 { self.home_pos = Some((b.x, b.z)); }
        } else if let Some(eng) = obs.my_units.iter().find(|u| u.kind == UnitKind::Engineer) {
            if obs.my_buildings.is_empty() || self.home_pos.is_none() { self.home_pos = Some((eng.x, eng.z)); }
        } else if let Some(ally_b) = obs.ally_buildings.first() {
            if self.home_pos.is_none() { self.home_pos = Some((ally_b.x, ally_b.z)); }
        }

        if let Some(pb) = self.pending_build {
            let eng = obs.my_units.iter().find(|u| u.id == pb.engineer_id);
            let spawned = obs.my_buildings.iter().any(|b| b.kind == pb.kind && dist_sq(b.x, b.z, pb.x, pb.z) < 9.0 * 9.0);
            let dt = obs.tick.saturating_sub(pb.issued_tick);
            let failed = (dt > 10 && eng.is_some_and(|e| !e.is_busy && !e.is_working()))
                || dt > 680 || (dt > 110 && eng.is_some_and(|e| dist_sq(e.x, e.z, pb.x, pb.z) < 6.5 * 6.5))
                || !is_valid_build_site_relaxed(obs, pb.kind, pb.x, pb.z);
            if spawned {
                (self.pending_build, self.build_retry_count) = (None, 0);
                self.failed_build_sites.clear();
            } else if eng.is_none() || failed {
                if failed {
                    if self.failed_build_sites.len() >= 32 { self.failed_build_sites.remove(0); }
                    self.failed_build_sites.push((pb.x, pb.z));
                }
                self.pending_build = None;
                self.build_retry_count = self.build_retry_count.wrapping_add(1);
            }
        }

        self.reloading_helis.retain(|&hid| {
            obs.my_units.iter().find(|u| u.id == hid).is_some_and(|u| u.is_docked() || u.rocket_count < defaults().helicopter.max_rockets || u.hp < u.max_hp * 0.96)
        });
        self.docking_vehicles.retain(|&uid, &mut (bid, issued_t)| {
            let bldg_ok = obs.my_buildings.iter().any(|b| b.id == bid && b.is_complete() && b.hp > b.max_hp * 0.42);
            obs.my_units.iter().find(|u| u.id == uid).is_some_and(|u| bldg_ok && (u.is_docked() || (u.hp < u.max_hp * 0.99 && obs.tick.saturating_sub(issued_t) < 340)))
        });
        if self.field_medic_id.is_some_and(|mid| !obs.my_units.iter().any(|u| u.id == mid && u.kind == UnitKind::Engineer)) { self.field_medic_id = None; }
        if self.last_artillery_strike.is_some_and(|(_, _, t)| obs.tick.saturating_sub(t) > 350) { self.last_artillery_strike = None; }

        let alive_ids: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        for (&eid, &(ex, ez)) in &self.prev_own_eng_pos {
            if !alive_ids.contains(&eid) {
                if self.engineer_death_zones.len() >= 16 { self.engineer_death_zones.remove(0); }
                self.engineer_death_zones.push((ex, ez, obs.tick));
            }
        }
        self.prev_own_eng_pos.clear();
        for u in &obs.my_units {
            if u.kind == UnitKind::Tank { self.seen_own_tank_ids.insert(u.id); }
            else if u.kind == UnitKind::Engineer { self.prev_own_eng_pos.insert(u.id, (u.x, u.z)); }
        }
        self.engineer_death_zones.retain(|&(_, _, dt)| obs.tick.saturating_sub(dt) <= 1400);
        if obs.tick.is_multiple_of(64) {
            self.last_unit_order.retain(|id, _| alive_ids.contains(id));
            self.last_hold_fire_order.retain(|id, _| alive_ids.contains(id));
            self.wounded_tank_until.retain(|id, until| alive_ids.contains(id) && obs.tick < *until);
            self.lof_sidestep_until.retain(|id, until| alive_ids.contains(id) && obs.tick < *until);
            self.prev_own_hp.retain(|id, _| alive_ids.contains(id));
        }
        for slot in [&mut self.spotter_id, &mut self.sweeper_2_id, &mut self.observer_id] {
            if slot.is_some_and(|sid| !obs.my_units.iter().any(|u| u.id == sid && u.kind == UnitKind::Infantry && !u.is_garrisoned() && !u.is_fortified())) { *slot = None; }
        }
        if self.seen_enemy_t2_bldg || (obs.tick >= if obs.map_width.max(obs.map_height) >= 300 { 3300 } else { 2600 } && !self.enemy_rush_detected) || obs.tick >= 4100 {
            self.observer_id = None;
        }

        for eb in &obs.enemy_buildings {
            if !eb.kind.is_production() { continue; }
            let rec = RememberedBuilding { id: eb.id, kind: eb.kind, x: eb.x, z: eb.z, last_hp_ratio: (eb.hp / eb.max_hp.max(1.0)).clamp(0.0, 1.0), last_seen_tick: obs.tick };
            if let Some(ex) = self.remembered_enemy_buildings.iter_mut().find(|r| r.id == eb.id || dist_sq(r.x, r.z, eb.x, eb.z) < 7.5 * 7.5) { *ex = rec; }
            else { self.remembered_enemy_buildings.push(rec); }
            if eb.kind == BuildingKind::Helipad {
                self.last_seen_enemy_air_tick = Some(obs.tick);
                self.peak_enemy_air_seen = self.peak_enemy_air_seen.max(1);
            }
        }
        self.remembered_enemy_buildings.retain(|r| obs.fow_at(r.x, r.z) != FowState::Visible || obs.enemy_buildings.iter().any(|eb| eb.kind.is_production() && dist_sq(eb.x, eb.z, r.x, r.z) < 8.5 * 8.5));

        let (hx, hz) = self.home(obs);
        let (ox, oz) = obs.enemy_buildings.iter().find(|b| b.kind.is_production()).map(|b| (b.x, b.z))
            .or_else(|| self.remembered_enemy_buildings.first().map(|b| (b.x, b.z)))
            .unwrap_or_else(|| opp_base(obs, hx, hz));
        let close_rush_r2 = (dist_sq(hx, hz, ox, oz).sqrt().max(80.0) * 0.40).clamp(42.0, 72.0).powi(2);
        let (mut vis_inf, mut vis_tanks, mut vis_helis, mut close_rushers, mut crossed_mid_inf) = (0, 0, 0, 0, 0);
        for e in &obs.enemy_units {
            match e.kind {
                UnitKind::Infantry => {
                    vis_inf += 1;
                    self.seen_enemy_inf_ticks.insert(e.id, obs.tick);
                    let (dh2, do2) = (dist_sq(e.x, e.z, hx, hz), dist_sq(e.x, e.z, ox, oz));
                    if dh2 < close_rush_r2 && dh2 < do2 * 0.78 { close_rushers += 1; }
                    if dh2 < do2 * 0.72 { crossed_mid_inf += 1; }
                }
                UnitKind::Tank => vis_tanks += 1,
                UnitKind::Helicopter => vis_helis += 1,
                UnitKind::Engineer => {}
            }
        }
        self.seen_enemy_inf_ticks.retain(|_, seen_t| obs.tick.saturating_sub(*seen_t) <= 560);
        if obs.enemy_buildings.iter().any(|b| matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad)) || vis_tanks > 0 || vis_helis > 0 { self.seen_enemy_t2_bldg = true; }
        if vis_helis > 0 {
            self.last_seen_enemy_air_tick = Some(obs.tick);
            self.peak_enemy_air_seen = self.peak_enemy_air_seen.max(vis_helis);
        }
        if obs.tick.saturating_sub(self.last_intel_decay_tick) >= 160 {
            self.last_intel_decay_tick = obs.tick;
            self.recent_enemy_inf = self.recent_enemy_inf.saturating_sub(1);
            self.recent_enemy_tanks = self.recent_enemy_tanks.saturating_sub(1);
            self.recent_enemy_helis = self.recent_enemy_helis.saturating_sub(1);
            if vis_helis < self.peak_enemy_air_seen && obs.tick.saturating_sub(self.last_seen_enemy_air_tick.unwrap_or(0)) >= 320 {
                self.peak_enemy_air_seen = self.peak_enemy_air_seen.saturating_sub(1).max(vis_helis);
            }
        }
        let distinct_inf = self.seen_enemy_inf_ticks.len();
        self.recent_enemy_inf = self.recent_enemy_inf.max(vis_inf).max(distinct_inf);
        self.recent_enemy_tanks = self.recent_enemy_tanks.max(vis_tanks);
        self.recent_enemy_helis = self.recent_enemy_helis.max(vis_helis);

        let has_t2 = has_complete_t2(obs);
        if !has_t2 { self.peak_pre_t2_enemy_inf = self.peak_pre_t2_enemy_inf.max(vis_inf).max(distinct_inf); }
        if self.seen_enemy_t2_bldg {
            (self.blunted_enemy_rush, self.enemy_rush_detected, self.enemy_rush_advancing) = (false, false, false);
        } else if !has_t2 {
            let tm = if has_teammate(obs) { 2 } else { 1 };
            let real_mass = distinct_inf >= 6 * tm || vis_inf >= 5 * tm || close_rushers >= 4 * tm;
            let early_mass = (distinct_inf >= 8 * tm && obs.tick <= 1900) || vis_inf >= 9 * tm + 1;
            let early_probe = obs.tick <= if obs.map_width.max(obs.map_height) >= 300 { 3800 } else { 3200 }
                && real_mass && (crossed_mid_inf >= 3 * tm + 1 || close_rushers >= 2 * tm + 1);
            if real_mass && (crossed_mid_inf >= 4 * tm || close_rushers >= 3 * tm) {
                self.last_rush_advance_tick = Some(obs.tick);
                (self.enemy_rush_advancing, self.enemy_rush_detected, self.blunted_enemy_rush) = (true, true, true);
            } else if self.last_rush_advance_tick.is_none_or(|t| obs.tick.saturating_sub(t) > 220) {
                self.enemy_rush_advancing = false;
            }
            if distinct_inf >= 10 * tm + 1 || early_mass || early_probe { (self.enemy_rush_detected, self.blunted_enemy_rush) = (true, true); }
        } else {
            (self.enemy_rush_detected, self.enemy_rush_advancing) = (false, false);
        }

        self.refresh_second_factory_and_bunkers(obs, params, hx, hz);

        if let Some((sx, sz, set_tick)) = self.committed_sector {
            let cleared = obs.fow_at(sx, sz) == FowState::Visible
                && !obs.enemy_buildings.iter().any(|eb| eb.kind.is_production() && dist_sq(eb.x, eb.z, sx, sz) < 28.0 * 28.0)
                && !obs.enemy_units.iter().any(|eu| dist_sq(eu.x, eu.z, sx, sz) < 24.0 * 24.0);
            if cleared || obs.tick.saturating_sub(set_tick) > 420 {
                self.committed_sector = None;
                self.scout_phase = self.scout_phase.wrapping_add(1);
            }
        }
        if self.committed_sector.is_none() {
            let (nx, nz) = pick_exploration_target(obs, hx, hz, &self.remembered_enemy_buildings, self.scout_phase, false);
            self.committed_sector = Some((nx, nz, obs.tick));
        }
        refresh_wave_controller(self, obs, params, &alive_ids, hx, hz, ox, oz, vis_tanks, has_t2);
    }

    fn refresh_second_factory_and_bunkers(&mut self, obs: &BotObservation<'_>, params: &Params, hx: f32, hz: f32) {
        let own_facs = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory).count() + usize::from(self.pending_build.is_some_and(|pb| pb.kind == BuildingKind::Factory));
        let own_complete_facs = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory && b.is_complete()).count();
        let my_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
        let owned_derricks = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
        let base_sieged = obs.my_buildings.iter().any(|b| b.kind.is_production() && ((b.is_complete() && b.hp < b.max_hp * 0.75) || obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, b.x, b.z) < 42.0 * 42.0)));
        let air_unanswered = self.enemy_has_active_air(obs.tick) && !obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad);
        let can_fit = !self.saving_second_factory || obs.economy.credits < 2050.0 || {
            let eng_pos = obs.my_units.iter().find(|u| u.kind == UnitKind::Engineer).map(|u| (u.x, u.z));
            find_build_site_with_fallback(obs, BuildingKind::Factory, hx, hz, eng_pos, obs.player_id, self.build_retry_count, &self.failed_build_sites).is_some()
        };
        let timed_out = self.saving_second_factory && obs.tick.saturating_sub(self.saving_second_factory_since) > 1000;
        if own_facs >= 2 || own_complete_facs == 0 || base_sieged || air_unanswered || my_tanks < 3 || !can_fit || timed_out {
            if self.saving_second_factory && (timed_out || !can_fit) { self.second_factory_cooldown_until = obs.tick + 600; }
            self.saving_second_factory = false;
        } else if !self.saving_second_factory && obs.tick >= self.second_factory_cooldown_until {
            let (tm, ally_facs) = (has_teammate(obs), obs.ally_buildings.iter().filter(|b| b.kind == BuildingKind::Factory).count());
            let lead_3d = owned_derricks >= 3 && my_tanks >= params.second_factory_tanks && my_tanks + 1 >= self.recent_enemy_tanks && (!tm || ally_facs < 2 || obs.economy.credits >= 800.0);
            let lead_2d = owned_derricks >= 2 && my_tanks >= params.second_factory_tanks + 1 && my_tanks >= self.recent_enemy_tanks + 2 && obs.economy.credits >= if tm { 750.0 } else { 550.0 } && (!tm || ally_facs < 2);
            if lead_3d || lead_2d || (obs.economy.credits >= 1350.0 && my_tanks >= params.second_factory_tanks.saturating_sub(1)) {
                (self.saving_second_factory, self.saving_second_factory_since) = (true, obs.tick);
            }
        }

        for u in &obs.my_units {
            if let Some(&old_hp) = self.prev_own_hp.get(&u.id) {
                let dmg = old_hp - u.hp;
                if dmg >= 18.0 {
                    let shooting_tanks = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && !u.kind.is_air() && e.is_shooting() && dist_sq(u.x, u.z, e.x, e.z) <= 55.0 * 55.0).count();
                    let other_explains = obs.enemy_units.iter().any(|e| match e.kind {
                        UnitKind::Helicopter => (e.rocket_count > 0 || !u.kind.is_air()) && dist_sq(u.x, u.z, e.x, e.z) <= 23.0 * 23.0,
                        UnitKind::Infantry if matches!(u.kind, UnitKind::Tank | UnitKind::Helicopter) => !e.is_moving() && dist_sq(u.x, u.z, e.x, e.z) <= 29.0 * 29.0,
                        UnitKind::Infantry => dist_sq(u.x, u.z, e.x, e.z) <= 17.5 * 17.5,
                        _ => false,
                    });
                    if !(self.recent_enemy_tanks >= 1 && !u.kind.is_air() && dmg >= 52.0 && shooting_tanks == 0) && !other_explains && (shooting_tanks == 0 || dmg > (shooting_tanks as f32) * 105.0 + 15.0) {
                        if let Some(civ) = obs.civilian_buildings.iter()
                            .filter(|c| c.team != obs.team_id && c.hp > c.max_hp * 0.25 && dist_sq(u.x, u.z, c.x, c.z) <= (28.8 + civ_extra_r(c)).powi(2))
                            .min_by(|a, b| dist_sq(u.x, u.z, a.x, a.z).total_cmp(&dist_sq(u.x, u.z, b.x, b.z)))
                        {
                            self.contested_civ_buildings.insert(civ.id, obs.tick);
                        }
                    }
                }
            }
            self.prev_own_hp.insert(u.id, u.hp);
        }
        for e in &obs.enemy_units {
            if e.is_garrisoned() {
                if let Some(civ) = obs.civilian_buildings.iter().find(|c| c.team != obs.team_id && dist_sq(e.x, e.z, c.x, c.z) < ((c.footprint_x.max(c.footprint_z) as f32) * 0.5 + 3.0).powi(2)) {
                    self.contested_civ_buildings.insert(civ.id, obs.tick);
                }
            }
        }
        for c in &obs.civilian_buildings {
            if c.team != obs.team_id && c.hp < c.max_hp * 0.92 && c.hp > c.max_hp * 0.25 && obs.fow_at(c.x, c.z) == FowState::Visible {
                self.contested_civ_buildings.insert(c.id, obs.tick);
            }
        }
        self.contested_civ_buildings.retain(|&cid, seen_t| obs.tick.saturating_sub(*seen_t) <= 260 && obs.civilian_buildings.iter().any(|c| c.id == cid && c.team != obs.team_id && c.hp > c.max_hp * 0.25));
    }
}
