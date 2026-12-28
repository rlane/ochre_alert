//! Persistent FoW tactical memory, order deduplication, rush/air intelligence, and 2nd-Factory latch.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use rts_sim::types::{BuildingKind, FowState, ProjectileKind, TerrainCell, UnitKind, NEUTRAL_ID};
use rts_sim::vars::defaults;
use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedNoise, ObservedUnit};

use super::genes::Params;
use super::plans::Playbook;
use crate::narrator::WaveCall;
use super::orders::{CommitAction, IssuedOrder, PendingBuild, PrioritizedCmd, RememberedBuilding, ORDER_ATTACK, ORDER_DOCK, ORDER_FORTIFY, ORDER_MOVE, ORDER_RELOAD, ORDER_WORK};
use super::placement::{find_build_site_with_fallback, is_valid_build_site_relaxed, team_role_info};
use super::recon::{civ_extra_r, dist_sq, has_complete_t2, has_teammate, opp_base, pick_exploration_target, step_clamped};
use super::wave::refresh_wave_controller;

#[derive(Debug, Clone, Default)]
pub struct TacticalMemory {
    pub playbook: Playbook,
    pub foreclose_flank: i8,
    pub skybaron_helis_minted: BTreeSet<u32>,
    pub airlift: super::skybaron::AirliftState,
    pub home_pos: Option<(f32, f32)>, pub pending_build: Option<PendingBuild>, pub build_retry_count: u32, pub failed_build_sites: Vec<(f32, f32)>,
    pub rallied_buildings: BTreeSet<u32>, pub reloading_helis: BTreeSet<u32>, pub remembered_enemy_buildings: Vec<RememberedBuilding>, pub contested_civ_buildings: BTreeMap<u32, u32>,
    pub committed_sector: Option<(f32, f32, u32)>, pub committed_attackers: BTreeSet<u32>, pub wave_state_tick: u32, pub regroup_until_tick: u32,
    pub wave_peak_tanks: usize, pub wave_peak_healthy: f32, pub midfield_hold_frac: f32,
    pub staging_pullback_until: u32, pub staging_prev_tanks: usize,
    pub pending_noises: Vec<ObservedNoise>, pub recent_shell_shooters: Vec<(f32, f32, u32)>, pub retreat_enemy_tanks: usize, pub retreat_enemy_tick: u32, pub last_armor_clash_tick: u32,
    pub prev_bldg_hp: BTreeMap<u32, f32>, pub base_attack_until: u32, pub base_threat_pos: Option<(f32, f32)>, pub base_intruder_pwr: f32, pub recalling_tank_ids: BTreeSet<u32>,
    /// Numbers behind the latest attack or fall-back decision (for `thoughts.rs` only).
    pub wave_call: WaveCall,
    pub last_unit_order: BTreeMap<u32, IssuedOrder>, pub last_hold_fire_order: BTreeMap<u32, (bool, u32)>, pub last_eng_queued_tick: Option<u32>, pub admitted_cmd_ticks: VecDeque<u32>,
    pub spotter_id: Option<u32>, pub sweeper_2_id: Option<u32>, pub picket_3_id: Option<u32>, pub observer_id: Option<u32>, pub pre_t2_spotter_attempts: u8, pub pre_t2_observer_attempts: u8, pub scout_phase: u32, pub spotter_flank_sign: i8,
    pub prev_enemy_tank_pos: BTreeMap<u32, (f32, f32, f32, u32)>, pub enemy_tank_facing: BTreeMap<u32, (f32, f32, u32)>,
    pub enemy_tank_kill_ticks: Vec<u32>, pub seen_scrap_ids: BTreeSet<u32>,
    pub raid_derrick_id: Option<u32>, pub raid_tank_ids: BTreeSet<u32>,
    pub seen_own_tank_ids: BTreeSet<u32>, pub field_medic_id: Option<u32>, pub wounded_tank_until: BTreeMap<u32, u32>, pub lof_sidestep_until: BTreeMap<u32, u32>,
    pub docking_vehicles: BTreeMap<u32, (u32, u32)>, pub prev_own_hp: BTreeMap<u32, f32>, pub last_hit_tick: BTreeMap<u32, u32>,
    pub last_artillery_strike: Option<(f32, f32, u32)>, pub enemy_artillery_zone: Option<(f32, f32, u32)>, pub last_smoke_strike: Option<(f32, f32, u32)>, pub last_ping_tick: Option<u32>,
    pub prev_own_eng_pos: BTreeMap<u32, (f32, f32)>, pub engineer_death_zones: Vec<(f32, f32, u32)>, pub saving_second_factory: bool, pub closeout_push: bool,
    pub enemy_rush_detected: bool, pub enemy_rush_advancing: bool, pub blunted_enemy_rush: bool, pub last_rush_advance_tick: Option<u32>, pub peak_pre_t2_enemy_inf: usize,
    pub seen_enemy_inf_ticks: BTreeMap<u32, u32>, pub seen_enemy_t2_bldg: bool, pub last_seen_enemy_air_tick: Option<u32>, pub peak_enemy_air_seen: usize,
    pub recent_enemy_inf: usize, pub recent_enemy_tanks: usize, pub recent_enemy_helis: usize, pub last_intel_decay_tick: u32,
}

impl TacticalMemory {
    #[inline] pub fn distinct_enemy_inf_recent(&self) -> usize { self.seen_enemy_inf_ticks.len() }
    #[inline] pub fn has_pending_engineer(&self, tick: u32) -> bool { self.last_eng_queued_tick.is_some_and(|t| tick.saturating_sub(t) < 126) }
    #[inline] pub fn is_attacker(&self, unit_id: u32) -> bool { self.committed_attackers.contains(&unit_id) }

    #[inline]
    pub fn enemy_has_active_air(&self, tick: u32) -> bool {
        self.last_seen_enemy_air_tick.is_some_and(|t| tick.saturating_sub(t) <= 960) || self.remembered_enemy_buildings.iter().any(|b| b.kind == BuildingKind::Helipad)
    }
    pub fn home(&self, obs: &BotObservation<'_>) -> (f32, f32) { self.home_pos.unwrap_or((obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5)) }
    /// Returns a shared 2v2 team home anchor so teammates hold identical forward midfield depth.
    pub fn team_home(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        let (hx, hz) = self.home(obs);
        if let Some(ab) = obs.ally_buildings.iter().find(|b| b.kind == BuildingKind::Barracks).or_else(|| obs.ally_buildings.iter().find(|b| b.kind.is_production())) {
            if dist_sq(hx, hz, ab.x, ab.z) <= 64.0 * 64.0 { return ((hx + ab.x) * 0.5, (hz + ab.z) * 0.5); }
        }
        (hx, hz)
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
    /// Computes an own-side midfield hold point inside the 0.25x full-value timeout zone once armor is online.
    pub fn midfield_hold_point(&self, obs: &BotObservation<'_>, for_tank: bool) -> (f32, f32) {
        if self.playbook == Playbook::Foreclose {
            return super::foreclose::staging_flank_outpost(obs, self, for_tank);
        }
        let ((own_hx, own_hz), (hx, hz)) = (self.home(obs), self.team_home(obs));
        let (cx, cz) = (obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5);
        let (tm_n, team_slot) = { let (da, sl) = team_role_info(obs); (if da >= 1 { 2 } else { 1 }, sl) };
        let team_tanks = obs.my_units.iter().chain(obs.ally_units.iter()).filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
        let min_stage_tanks = 4;
        if team_tanks < min_stage_tanks {
            return self.staging_point(obs, if for_tank { 20.5 } else { 29.5 });
        }
        let hc_d = dist_sq(hx, hz, cx, cz).sqrt().max(1.0);
        let base_frac = if self.midfield_hold_frac > 0.005 { self.midfield_hold_frac } else { 0.18 };
        let owned_d = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
        let enemy_d = obs.oil_derricks.iter().filter(|d| d.team != obs.team_id && d.team != NEUTRAL_ID).count();
        let est_clock_et = if enemy_d > owned_d && obs.tick >= 3600 { (((obs.tick - 3300) / 360) as usize * tm_n).min(10 * tm_n) } else { 0 };
        let outnumbered = self.recent_enemy_tanks > team_tanks || est_clock_et > team_tanks + tm_n;
        let pullback = obs.tick < self.regroup_until_tick || obs.tick < self.staging_pullback_until;
        let unseen_shelling = self.committed_attackers.is_empty() && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank)
            && (!self.recent_shell_shooters.is_empty() || obs.my_units.iter().any(|u| u.kind == UnitKind::Tank && self.last_hit_tick.get(&u.id).is_some_and(|&ht| obs.tick.saturating_sub(ht) <= 96)));
        let shroud_pad = if unseen_shelling { 0.12 } else { 0.0 };
        let (tank_r, r_from_c) = if tm_n == 2 {
            let creep_off = if outnumbered { 0.18 } else if team_tanks >= 8 * tm_n { -0.14 } else if team_tanks >= 5 * tm_n { -0.02 } else { 0.06 };
            let tank_frac = if pullback { (base_frac + 0.22).clamp(0.32, 0.42) } else { (base_frac + creep_off + shroud_pad).clamp(-0.08, 0.38) };
            let tr = (hc_d * tank_frac).clamp(-hc_d * 0.10, (hc_d - 22.0).max(16.0));
            (tr, if for_tank { tr } else { tr - 9.5 })
        } else {
            let creep_off = if outnumbered { 0.20 } else if team_tanks >= 13 { -0.10 } else if team_tanks >= 10 { -0.02 } else if team_tanks >= 6 { 0.06 } else { 0.14 };
            let tank_frac = if pullback { (base_frac + 0.24).clamp(0.34, 0.44) } else { (base_frac + creep_off + shroud_pad).clamp(0.02, 0.40) };
            let tr = (hc_d * tank_frac).clamp(4.0, (hc_d - 22.0).max(16.0));
            (tr, if for_tank { tr } else { (tr - 11.5).max(-2.0) })
        };
        let _ = tank_r;
        let (ux, uz) = ((hx - cx) / hc_d, (hz - cz) / hc_d);
        let wing_w = if team_tanks >= 18 { 15.5 } else { 9.5 };
        let nat_lat = (own_hx - hx) * (-uz) + (own_hz - hz) * ux;
        let wing_sign = if nat_lat.abs() > 1.5 { nat_lat.signum() } else if team_slot.is_multiple_of(2) { -1.0 } else { 1.0 };
        let wing = if tm_n == 2 { wing_sign * wing_w } else { 0.0 };
        let (mut sx, mut sz) = (cx + ux * r_from_c - uz * wing, cz + uz * r_from_c + ux * wing);
        let nav = if for_tank { UnitKind::Tank } else { UnitKind::Infantry };
        let (mut px, mut pz) = obs.find_nearest_fair_passable(nav, sx, sz, 12);
        if obs.terrain.cell_at(px.max(0.0) as u32, pz.max(0.0) as u32) == TerrainCell::Bridge {
            (sx, sz) = (px + ux * 9.0, pz + uz * 9.0);
            (px, pz) = obs.find_nearest_fair_passable(nav, sx, sz, 10);
        }
        (px, pz)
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
        let Some(p) = self.last_unit_order.get(&unit.id) else { return true; };
        let dt = now.saturating_sub(p.tick);
        if p.kind_tag != ORDER_ATTACK { return dt >= 3; }
        if p.target_id == target_id { return (!(unit.is_busy || unit.is_shooting() || unit.is_fortified()) && dt >= 16) || dt >= 320; }
        if !unit.is_busy && !unit.is_shooting() { dt >= 3 } else { dt >= min_cd }
    }
    pub fn needs_work_order(&self, unit: &ObservedUnit, target_id: u32, now: u32, min_cd: u32) -> bool {
        !self.last_unit_order.get(&unit.id).is_some_and(|p| now.saturating_sub(p.tick) < min_cd || (p.kind_tag == ORDER_WORK && p.target_id == target_id && (unit.is_busy || unit.is_working()) && now.saturating_sub(p.tick) < 360))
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
        let strike = self.enemy_artillery_zone.filter(|&(ax, az, _)| dist_sq(u.x, u.z, ax, az) < r * r)
            .or_else(|| self.last_artillery_strike.filter(|&(ax, az, _)| dist_sq(u.x, u.z, ax, az) < r * r));
        let Some((ax, az, _)) = strike else { return false; };
        let (raw_x, raw_z) = step_clamped(obs, ax, az, u.x - ax + (hx - ax) * 0.25, u.z - az + (hz - az) * 0.25, 0.5, step, margin);
        let (rx, rz) = obs.find_nearest_fair_passable(u.kind, raw_x, raw_z, 6);
        self.push_move(obs, out, CommandPriority::CriticalSurvival, u, rx, rz, 14, 2.2);
        true
    }

    /// Commits admitted command side effects into persistent tactical memory.
    pub fn apply_commit(&mut self, tick: u32, commit: CommitAction) {
        match commit {
            CommitAction::None => {}
            CommitAction::PendingBuild(mut pb) => { pb.issued_tick = tick; self.pending_build = Some(pb); self.last_unit_order.insert(pb.engineer_id, IssuedOrder { tick, kind_tag: ORDER_WORK, target_id: 0, x: pb.x, z: pb.z }); }
            CommitAction::QueuedEngineer(_) => self.last_eng_queued_tick = Some(tick),
            CommitAction::RalliedBuilding(bid) => { self.rallied_buildings.insert(bid); }
            CommitAction::ReloadingHeli { heli_id, pad_id, x, z } => { self.reloading_helis.insert(heli_id); self.last_unit_order.insert(heli_id, IssuedOrder { tick, kind_tag: ORDER_RELOAD, target_id: pad_id, x, z }); }
            CommitAction::DockingVehicle { unit_id, bldg_id, x, z } => { self.docking_vehicles.insert(unit_id, (bldg_id, tick)); self.last_unit_order.insert(unit_id, IssuedOrder { tick, kind_tag: ORDER_DOCK, target_id: bldg_id, x, z }); }
            CommitAction::ArtilleryStrike { x, z } => self.last_artillery_strike = Some((x, z, tick)),
            CommitAction::SmokeStrike { x, z } => self.last_smoke_strike = Some((x, z, tick)),
            CommitAction::MapPingSent => self.last_ping_tick = Some(tick),
            CommitAction::HoldFireOrder { unit_ids, enable } => for uid in unit_ids { self.last_hold_fire_order.insert(uid, (enable, tick)); },
            CommitAction::UnitOrder { unit_ids, kind_tag, target_id, x, z } => for uid in unit_ids { self.last_unit_order.insert(uid, IssuedOrder { tick, kind_tag, target_id, x, z }); },
        }
    }
    /// Updates home anchor, pending build status, vehicle dock/reload sets, and Engineer death zones.
    fn refresh_own_state(&mut self, obs: &BotObservation<'_>) -> BTreeSet<u32> {
        if let Some(b) = obs.my_buildings.iter().find(|b| b.kind == BuildingKind::Barracks).or_else(|| obs.my_buildings.first()) {
            if self.home_pos.is_none() || obs.my_buildings.len() == 1 { self.home_pos = Some((b.x, b.z)); }
        } else if let Some(eng) = obs.my_units.iter().find(|u| u.kind == UnitKind::Engineer).filter(|_| obs.my_buildings.is_empty() || self.home_pos.is_none()) {
            self.home_pos = Some((eng.x, eng.z));
        } else if let Some(ab) = obs.ally_buildings.first().filter(|_| self.home_pos.is_none()) { self.home_pos = Some((ab.x, ab.z)); }
        if let Some(pb) = self.pending_build {
            let (eng, dt) = (obs.my_units.iter().find(|u| u.id == pb.engineer_id), obs.tick.saturating_sub(pb.issued_tick));
            let spawned = obs.my_buildings.iter().any(|b| b.kind == pb.kind && dist_sq(b.x, b.z, pb.x, pb.z) < 9.0 * 9.0);
            let failed = (dt > 10 && eng.is_some_and(|e| !e.is_busy && !e.is_working())) || dt > 680 || (dt > 110 && eng.is_some_and(|e| dist_sq(e.x, e.z, pb.x, pb.z) < 6.5 * 6.5)) || !is_valid_build_site_relaxed(obs, pb.kind, pb.x, pb.z);
            if spawned { (self.pending_build, self.build_retry_count) = (None, 0); self.failed_build_sites.clear(); }
            else if eng.is_none() || failed {
                if failed { if self.failed_build_sites.len() >= 32 { self.failed_build_sites.remove(0); } self.failed_build_sites.push((pb.x, pb.z)); }
                (self.pending_build, self.build_retry_count) = (None, self.build_retry_count.wrapping_add(1));
            }
        }
        self.reloading_helis.retain(|&hid| obs.my_units.iter().find(|u| u.id == hid).is_some_and(|u| u.is_docked() || u.rocket_count < defaults().helicopter.max_rockets || u.hp < u.max_hp * 0.96));
        self.docking_vehicles.retain(|&uid, &mut (bid, issued_t)| {
            let bldg_ok = obs.my_buildings.iter().any(|b| b.id == bid && b.is_complete() && b.hp > b.max_hp * 0.42);
            obs.my_units.iter().find(|u| u.id == uid).is_some_and(|u| bldg_ok && (u.is_docked() || (u.hp < u.max_hp * 0.99 && obs.tick.saturating_sub(issued_t) < 340)))
        });
        if self.field_medic_id.is_some_and(|mid| !obs.my_units.iter().any(|u| u.id == mid && u.kind == UnitKind::Engineer)) { self.field_medic_id = None; }
        if self.last_artillery_strike.is_some_and(|(_, _, t)| obs.tick.saturating_sub(t) > 210) { self.last_artillery_strike = None; }
        if self.enemy_artillery_zone.is_some_and(|(_, _, t)| obs.tick.saturating_sub(t) > 160) { self.enemy_artillery_zone = None; }
        let alive_ids: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        for (&eid, &(ex, ez)) in &self.prev_own_eng_pos {
            if !alive_ids.contains(&eid) { if self.engineer_death_zones.len() >= 16 { self.engineer_death_zones.remove(0); } self.engineer_death_zones.push((ex, ez, obs.tick)); }
        }
        self.prev_own_eng_pos.clear();
        for u in &obs.my_units {
        if u.kind == UnitKind::Tank { self.seen_own_tank_ids.insert(u.id); } else if u.kind == UnitKind::Engineer { self.prev_own_eng_pos.insert(u.id, (u.x, u.z)); }
    }
    self.engineer_death_zones.retain(|&(_, _, dt)| obs.tick.saturating_sub(dt) <= 640);
    if obs.tick.is_multiple_of(64) {
        self.last_unit_order.retain(|id, _| alive_ids.contains(id)); self.last_hold_fire_order.retain(|id, _| alive_ids.contains(id));
        self.wounded_tank_until.retain(|id, until| alive_ids.contains(id) && obs.tick < *until); self.lof_sidestep_until.retain(|id, until| alive_ids.contains(id) && obs.tick < *until);
        self.prev_own_hp.retain(|id, _| alive_ids.contains(id)); self.last_hit_tick.retain(|id, _| alive_ids.contains(id));
    }
    let (hx_s, hz_s) = self.home(obs);
    let min_bunker_h = if !has_teammate(obs) && obs.map_width.min(obs.map_height) <= 210 { 28.0_f32 } else { 43.0 };
    for slot in [&mut self.spotter_id, &mut self.sweeper_2_id, &mut self.picket_3_id] {
        if slot.is_some_and(|sid| !obs.my_units.iter().any(|u| u.id == sid && u.kind == UnitKind::Infantry && !u.is_fortified() && (!u.is_garrisoned() || dist_sq(u.x, u.z, hx_s, hz_s) >= min_bunker_h * min_bunker_h))) { *slot = None; }
    }
    if self.observer_id.is_some_and(|sid| !obs.my_units.iter().any(|u| u.id == sid && u.kind == UnitKind::Infantry && !u.is_garrisoned() && !u.is_fortified())) { self.observer_id = None; }
    if self.seen_enemy_t2_bldg || (obs.tick >= if obs.map_width.max(obs.map_height) >= 300 { 3300 } else { 2600 } && !self.enemy_rush_detected) || obs.tick >= 4100 { self.observer_id = None; }
    alive_ids
}
/// Updates remembered enemy buildings, unit sighting decay counters, and pre-T2 rush intelligence.
    /// Records confirmed enemy Tank kills from fresh 200-cr scrap or visible low-HP disappearance.
    fn record_enemy_tank_kills(&mut self, obs: &BotObservation<'_>) {
        let mut new_tank_scraps = Vec::new();
        for s in &obs.visible_scrap {
            if s.credit_value >= 180 && self.seen_scrap_ids.insert(s.id) { new_tank_scraps.push((s.x, s.z)); }
        }
        let mut killed_eids = Vec::new();
        for (&eid, &(px, pz, php, pt)) in &self.prev_enemy_tank_pos {
            if pt < obs.tick && obs.tick.saturating_sub(pt) <= 18 && !obs.enemy_units.iter().any(|e| e.id == eid) {
                let scrap_here = new_tank_scraps.iter().any(|&(sx, sz)| dist_sq(px, pz, sx, sz) <= 6.0 * 6.0);
                if scrap_here || (php <= 210.0 && obs.fow_at(px, pz) == FowState::Visible) { killed_eids.push(eid); }
            }
        }
        for eid in killed_eids {
            self.prev_enemy_tank_pos.remove(&eid);
            self.enemy_tank_kill_ticks.push(obs.tick);
            self.recent_enemy_tanks = self.recent_enemy_tanks.saturating_sub(1);
        }
        self.enemy_tank_kill_ticks.retain(|&kt| obs.tick.saturating_sub(kt) <= 2400);
    }

    fn refresh_enemy_intel(&mut self, obs: &BotObservation<'_>, hx: f32, hz: f32) -> (f32, f32, usize, bool) {
    for eb in &obs.enemy_buildings {
        if !eb.kind.is_production() { continue; }
        let rec = RememberedBuilding { id: eb.id, kind: eb.kind, x: eb.x, z: eb.z, last_hp_ratio: (eb.hp / eb.max_hp.max(1.0)).clamp(0.0, 1.0), last_seen_tick: obs.tick };
        if let Some(ex) = self.remembered_enemy_buildings.iter_mut().find(|r| r.id == eb.id || dist_sq(r.x, r.z, eb.x, eb.z) < 7.5 * 7.5) { *ex = rec; } else { self.remembered_enemy_buildings.push(rec); }
        if eb.kind == BuildingKind::Helipad { self.last_seen_enemy_air_tick = Some(obs.tick); self.peak_enemy_air_seen = self.peak_enemy_air_seen.max(1); }
    }
    self.remembered_enemy_buildings.retain(|r| obs.fow_at(r.x, r.z) != FowState::Visible || obs.enemy_buildings.iter().any(|eb| eb.kind.is_production() && dist_sq(eb.x, eb.z, r.x, r.z) < 8.5 * 8.5));
    let (ox, oz) = obs.enemy_buildings.iter().find(|b| b.kind.is_production()).map(|b| (b.x, b.z)).or_else(|| self.remembered_enemy_buildings.first().map(|b| (b.x, b.z))).unwrap_or_else(|| opp_base(obs, hx, hz));
        let close_rush_r2 = (dist_sq(hx, hz, ox, oz).sqrt().max(80.0) * 0.32).clamp(38.0, 62.0).powi(2);
        let (mut vis_inf, mut vis_tanks, mut vis_helis, mut close_rushers, mut crossed_mid_inf, mut left_enemy_base_inf) = (0, 0, 0, 0, 0, 0);
        for e in &obs.enemy_units {
            match e.kind {
                UnitKind::Infantry => {
                    vis_inf += 1;
                    let (dh2, do2) = (dist_sq(e.x, e.z, hx, hz), dist_sq(e.x, e.z, ox, oz));
                    if do2 > 40.0 * 40.0 || dh2 < do2 * 0.92 {
                        self.seen_enemy_inf_ticks.insert(e.id, obs.tick);
                        left_enemy_base_inf += 1;
                    }
                    if dh2 < close_rush_r2 && dh2 < do2 * 0.78 { close_rushers += 1; }
                    if dh2 < do2 * 0.80 { crossed_mid_inf += 1; }
                }
                UnitKind::Tank => {
                    vis_tanks += 1;
                    if let Some(&(px, pz, _, pt)) = self.prev_enemy_tank_pos.get(&e.id) {
                        let d = dist_sq(e.x, e.z, px, pz).sqrt();
                        if d >= 0.18 && obs.tick.saturating_sub(pt) <= 36 {
                            self.enemy_tank_facing.insert(e.id, ((e.x - px) / d, (e.z - pz) / d, obs.tick));
                        }
                    }
                    self.prev_enemy_tank_pos.insert(e.id, (e.x, e.z, e.hp, obs.tick));
                }
                UnitKind::Helicopter => vis_helis += 1, UnitKind::Engineer => {}
            }
        }
        let mut unseen_mid_inf = 0usize;
        for (idx, n) in self.pending_noises.iter().enumerate() {
            if self.pending_noises[..idx].iter().any(|p| p.kind == n.kind && dist_sq(p.x, p.z, n.x, n.z) < 6.8 * 6.8) { continue; }
            if n.kind == ProjectileKind::TankShell {
                let ht = obs.tick.saturating_sub(n.age_ticks as u32);
                if let Some(ex) = self.recent_shell_shooters.iter_mut().find(|s| dist_sq(s.0, s.1, n.x, n.z) < 3.8 * 3.8) { *ex = (n.x, n.z, ex.2.max(ht)); }
                else if self.recent_shell_shooters.len() < 42 { self.recent_shell_shooters.push((n.x, n.z, ht)); }
            } else if matches!(n.kind, ProjectileKind::RifleTracer | ProjectileKind::Bazooka) {
                if dist_sq(n.x, n.z, hx, hz) < dist_sq(n.x, n.z, ox, oz) * 0.78 { unseen_mid_inf += 1; }
                if let Some(civ) = obs.civilian_buildings.iter().find(|c| c.team != obs.team_id && c.hp > c.max_hp * 0.25 && dist_sq(n.x, n.z, c.x, c.z) <= ((c.footprint_x.max(c.footprint_z) as f32) * 0.5 + 2.8).powi(2)) {
                    self.contested_civ_buildings.insert(civ.id, obs.tick);
                }
            } else if matches!(n.kind, ProjectileKind::HeliGunTracer | ProjectileKind::HeliRocket) { self.last_seen_enemy_air_tick = Some(obs.tick); self.peak_enemy_air_seen = self.peak_enemy_air_seen.max(1); }
        }
        self.recent_shell_shooters.retain(|&(sx, sz, ht)| {
            let dt = obs.tick.saturating_sub(ht);
            let dedup_r = (4.5 + (dt as f32) * 0.14).min(10.5);
            dt <= 200 && obs.fow_at(sx, sz) != FowState::Visible && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, sx, sz) < dedup_r * dedup_r)
        });
        self.record_enemy_tank_kills(obs);
        let unseen_cannons = self.recent_shell_shooters.len();
        let live_volley_cannons = self.recent_shell_shooters.iter().filter(|&&(_, _, ht)| obs.tick.saturating_sub(ht) <= 52).count();
        self.seen_enemy_inf_ticks.retain(|_, seen_t| obs.tick.saturating_sub(*seen_t) <= 560);
        let tm_n = if has_teammate(obs) { 2 } else { 1 };
        if obs.tick.is_multiple_of(64) {
            self.prev_enemy_tank_pos.retain(|_, &mut (_, _, _, t)| obs.tick.saturating_sub(t) <= 180);
            self.enemy_tank_facing.retain(|_, &mut (_, _, t)| obs.tick.saturating_sub(t) <= 240);
            if self.seen_scrap_ids.len() > 256 { self.seen_scrap_ids.clear(); }
        }
        let saw_t2_bldg = obs.enemy_buildings.iter().any(|b| matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad));
        if saw_t2_bldg || vis_tanks > 0 || unseen_cannons > 0 || vis_helis > 0 { self.seen_enemy_t2_bldg = true; }
        let tank_under_fire = obs.my_units.iter().any(|u| u.kind == UnitKind::Tank && self.last_hit_tick.get(&u.id).is_some_and(|&t| obs.tick.saturating_sub(t) <= 60));
        let enemy_armor_our_side = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, hx, hz) <= dist_sq(e.x, e.z, ox, oz) * 1.05)
            || self.recent_shell_shooters.iter().any(|&(sx, sz, _)| dist_sq(sx, sz, hx, hz) <= dist_sq(sx, sz, ox, oz) * 1.05);
        let real_armor_clash = vis_tanks + live_volley_cannons >= 2 * tm_n && (self.committed_attackers.len() >= 3 * tm_n || tank_under_fire || enemy_armor_our_side);
        if saw_t2_bldg || real_armor_clash { self.last_armor_clash_tick = obs.tick; }
        if vis_helis > 0 { self.last_seen_enemy_air_tick = Some(obs.tick); self.peak_enemy_air_seen = self.peak_enemy_air_seen.max(vis_helis); }
        if obs.tick.saturating_sub(self.last_intel_decay_tick) >= 160 {
            self.last_intel_decay_tick = obs.tick;
            self.recent_enemy_inf = self.recent_enemy_inf.saturating_sub(1);
            let seeing_enemy_prod = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && obs.fow_at(b.x, b.z) == FowState::Visible);
            if obs.tick.is_multiple_of(320) || seeing_enemy_prod {
                self.recent_enemy_tanks = self.recent_enemy_tanks.saturating_sub(1);
            }
            self.recent_enemy_helis = self.recent_enemy_helis.saturating_sub(1);
            if vis_helis < self.peak_enemy_air_seen && obs.tick.saturating_sub(self.last_seen_enemy_air_tick.unwrap_or(0)) >= 960 {
                self.peak_enemy_air_seen = self.peak_enemy_air_seen.saturating_sub(1).max(vis_helis);
            }
        }
        let (distinct_inf, vis_tanks_eff) = (self.seen_enemy_inf_ticks.len(), vis_tanks + live_volley_cannons);
        (self.recent_enemy_inf, self.recent_enemy_tanks, self.recent_enemy_helis) = (self.recent_enemy_inf.max(vis_inf + unseen_mid_inf).max(distinct_inf), self.recent_enemy_tanks.max(vis_tanks_eff), self.recent_enemy_helis.max(vis_helis));

        let own_tanks_now = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
        let has_t2 = has_complete_t2(obs);
        let rush_t2_done = if self.playbook == Playbook::Skybaron {
            (obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete()) && own_tanks_now >= 2) || obs.tick >= 5200
        } else {
            (has_t2 && (own_tanks_now >= 2 || close_rushers == 0)) || obs.tick >= 5200
        };
        if !rush_t2_done { self.peak_pre_t2_enemy_inf = self.peak_pre_t2_enemy_inf.max(vis_inf + unseen_mid_inf).max(distinct_inf); }
        if self.seen_enemy_t2_bldg {
            (self.blunted_enemy_rush, self.enemy_rush_detected, self.enemy_rush_advancing) = (false, false, false);
        } else if !rush_t2_done {
            let tm = if has_teammate(obs) { 2 } else { 1 };
            let _ = unseen_mid_inf;
            let real_mass = distinct_inf >= 6 * tm || left_enemy_base_inf >= 5 * tm || close_rushers >= 4 * tm;
            let early_mass = (distinct_inf >= 7 * tm && (crossed_mid_inf >= 1 || left_enemy_base_inf >= 6 * tm) && obs.tick <= 2300) || left_enemy_base_inf >= 8 * tm || vis_inf >= 11 * tm;
            let early_probe = obs.tick <= if obs.map_width.max(obs.map_height) >= 300 { 3800 } else { 3200 }
                && (close_rushers >= 3 * tm || (distinct_inf >= 6 * tm && crossed_mid_inf >= 3 * tm));
            if (real_mass && (crossed_mid_inf >= 4 * tm || close_rushers >= 3 * tm)) || close_rushers >= 3 * tm + 1 {
                self.last_rush_advance_tick = Some(obs.tick);
                (self.enemy_rush_advancing, self.enemy_rush_detected, self.blunted_enemy_rush) = (true, true, true);
            } else if self.last_rush_advance_tick.is_none_or(|t| obs.tick.saturating_sub(t) > 220) {
                self.enemy_rush_advancing = false;
            }
            if (distinct_inf >= 8 * tm && crossed_mid_inf >= 2 * tm) || distinct_inf >= 11 * tm || early_mass || early_probe {
                (self.enemy_rush_detected, self.blunted_enemy_rush) = (true, true);
            }
        } else {
            (self.enemy_rush_detected, self.enemy_rush_advancing) = (false, false);
        }
        (ox, oz, vis_tanks_eff, has_t2)
    }

    /// Refreshes all FoW tactical memory, unit tracking, enemy intel, and wave state for the tick.
    pub fn refresh(&mut self, obs: &BotObservation<'_>, params: &Params) {
        self.midfield_hold_frac = params.midfield_hold_frac;
        let alive_ids = self.refresh_own_state(obs);
        for u in &obs.my_units {
            if u.kind == UnitKind::Helicopter { self.skybaron_helis_minted.insert(u.id); }
        }
        let (hx, hz) = self.home(obs);
        let (ox, oz, vis_tanks, has_t2) = self.refresh_enemy_intel(obs, hx, hz);
        if self.playbook == Playbook::Foreclose {
            super::foreclose::refresh_flank_side(obs, self, hx, hz, ox, oz);
        }
        self.refresh_second_factory_and_bunkers(obs, params, hx, hz);
        self.refresh_base_defense_recall(obs, hx, hz, ox, oz);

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
        for &rid in &self.recalling_tank_ids { self.committed_attackers.remove(&rid); }
        if self.playbook == Playbook::Foreclose && !has_t2 {
            let home_threat = self.enemy_rush_advancing
                || obs.tick < self.base_attack_until
                || obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, hx, hz) < 66.0 * 66.0).count() >= 3
                || obs.my_buildings.iter().any(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.92);
            if home_threat {
                self.committed_attackers.clear();
            }
        }
        self.refresh_staging_pullback(obs, has_t2);
        self.refresh_derrick_raid(obs, &alive_ids, hx, hz, ox, oz, has_t2);
        self.pending_noises.clear();
    }

    /// Pulls staging armor back toward our defensive half when outnumbered or taking unanswered spotter fire.
    fn refresh_staging_pullback(&mut self, obs: &BotObservation<'_>, has_t2: bool) {
        let tm_n = if has_teammate(obs) { 2 } else { 1 };
        let team_tanks = obs.my_units.iter().chain(obs.ally_units.iter()).filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
        let all_team_tanks = obs.my_units.iter().chain(obs.ally_units.iter()).filter(|u| u.kind == UnitKind::Tank).count();
        if has_t2 && self.committed_attackers.is_empty() {
            let vis_et = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count();
            let shroud_et = self.recent_shell_shooters.iter().filter(|&&(_, _, ht)| obs.tick.saturating_sub(ht) <= 68).count();
            let live_et = vis_et + shroud_et;
            let est_et = live_et.max(self.recent_enemy_tanks);
            let hit_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && self.last_hit_tick.get(&u.id).is_some_and(|&t| obs.tick.saturating_sub(t) <= 60)).count();
            let lost_tank = all_team_tanks < self.staging_prev_tanks && (live_et > 0 || hit_tanks > 0);
            let unanswered_spotter = vis_et == 0 && hit_tanks >= 1 && (shroud_et >= 1 || hit_tanks >= 2 || lost_tank) && team_tanks <= est_et + tm_n;
            let margin = if hit_tanks >= 1 || lost_tank { 1 } else { 2 };
            let outgunned = (live_et > 0 || hit_tanks > 0) && (est_et >= team_tanks + margin || (lost_tank && est_et >= team_tanks));
            let ally_repair_ping = tm_n == 2 && team_tanks <= est_et + 2
                && obs.team_pings.iter().any(|p| p.player_id != obs.player_id && p.kind == rts_sim::types::MapPingKind::Repair && p.age_ticks <= 84);
            if unanswered_spotter || outgunned || ally_repair_ping {
                if obs.tick >= self.staging_pullback_until && !ally_repair_ping { self.wave_state_tick = obs.tick; }
                self.staging_pullback_until = self.staging_pullback_until.max(obs.tick + 180);
            }
        }
        self.staging_prev_tanks = all_team_tanks;
    }

    /// Assigns or aborts a 2-Tank flank detachment to escort an Engineer stealing a lightly guarded Oil Derrick.
    fn refresh_derrick_raid(&mut self, obs: &BotObservation<'_>, alive_ids: &BTreeSet<u32>, hx: f32, hz: f32, ox: f32, oz: f32, has_t2: bool) {
        self.raid_tank_ids.retain(|id| alive_ids.contains(id) && !self.docking_vehicles.contains_key(id) && !self.recalling_tank_ids.contains(id));
        let (da, slot) = team_role_info(obs);
        let own_tanks: Vec<&ObservedUnit> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && !self.docking_vehicles.contains_key(&u.id)).collect();
        let own_engs = obs.my_units.iter().filter(|u| u.kind == UnitKind::Engineer).count();
        let home_clear = da >= 1 || (!obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, hx, hz) < 78.0 * 78.0)
            && !obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, hx, hz) < 48.0 * 48.0));
        if has_t2 && obs.tick >= self.base_attack_until && own_tanks.len() >= 1 && home_clear {
            let owned_d_cnt = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
            let enemy_d_cnt = obs.oil_derricks.iter().filter(|d| d.team != obs.team_id && d.team != NEUTRAL_ID).count();
            let team_tanks_def = own_tanks.len() + obs.ally_units.iter().filter(|a| a.kind == UnitKind::Tank && !a.is_docked()).count();
            if let Some((d, need_t)) = obs.oil_derricks.iter().filter_map(|d| {
                if dist_sq(d.x, d.z, hx, hz) >= 68.0 * 68.0 && team_tanks_def < self.recent_enemy_tanks { return None; }
                let own_side_d = dist_sq(d.x, d.z, hx, hz) <= dist_sq(d.x, d.z, ox, oz) * 0.78 && dist_sq(d.x, d.z, ox, oz) > 84.0 * 84.0;
                let our_d = d.team == obs.team_id || (dist_sq(d.x, d.z, hx, hz) <= dist_sq(d.x, d.z, ox, oz) * 0.90 && d.is_capturing() && d.garrison_count != obs.team_id);
                let live_owned_steal = d.team == obs.team_id && ((d.is_capturing() && d.garrison_count != obs.team_id) || obs.enemy_units.iter().any(|e| e.kind == UnitKind::Engineer && dist_sq(e.x, e.z, d.x, d.z) < 16.0 * 16.0));
                let reclaim_stolen_own = da == 0 && own_tanks.len() >= 8 && own_tanks.len() >= self.recent_enemy_tanks + 1 && own_engs >= 2 && own_side_d && d.team != obs.team_id && d.team != NEUTRAL_ID && (owned_d_cnt < enemy_d_cnt || own_tanks.len() >= 10);
                let enemy_stealing = (our_d && ((d.is_capturing() && d.garrison_count != obs.team_id) || obs.enemy_units.iter().any(|e| e.kind == UnitKind::Engineer && dist_sq(e.x, e.z, d.x, d.z) < 18.0 * 18.0)))
                    || reclaim_stolen_own;
                if !enemy_stealing { return None; }
                let et_r = if da >= 1 { 38.0 } else { 50.5 };
                let et = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, d.x, d.z) < et_r * et_r).count()
                    + self.recent_shell_shooters.iter().filter(|&&(sx, sz, _)| dist_sq(sx, sz, d.x, d.z) < 50.5 * 50.5).count();
                let ei = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, d.x, d.z) < 31.0 * 31.0).count();
                let min_t = if live_owned_steal && da >= 1 && et == 0 && ei <= 2 { 1 } else if da >= 1 || (live_owned_steal && et == 0 && ei <= 2) { 2 } else { 5 };
                let can_spare = (et == 0 && own_tanks.len() >= min_t)
                    || (et <= 1 && own_tanks.len() >= et + 4)
                    || (live_owned_steal && et <= 2 && own_tanks.len() >= et + 3);
                (can_spare && !obs.ally_units.iter().any(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, d.x, d.z) < 30.0 * 30.0)).then_some((d, (et + 1).clamp(1, if live_owned_steal { 3 } else { 2 })))
            }).min_by(|(a, _), (b, _)| dist_sq(a.x, a.z, hx, hz).total_cmp(&dist_sq(b.x, b.z, hx, hz))) {
                if self.raid_derrick_id != Some(d.id) || self.raid_tank_ids.len() < need_t {
                    self.raid_derrick_id = Some(d.id);
                    self.raid_tank_ids.clear();
                    let mut sorted = own_tanks;
                    sorted.sort_by(|a, b| dist_sq(a.x, a.z, d.x, d.z).total_cmp(&dist_sq(b.x, b.z, d.x, d.z)));
                    for t in sorted.into_iter().take(need_t) { self.committed_attackers.remove(&t.id); self.raid_tank_ids.insert(t.id); }
                }
                return;
            }
        }
        let keep_active = self.raid_derrick_id.is_some() && !self.raid_tank_ids.is_empty();
        let vis_et_now = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count();
        let team_tanks_now = own_tanks.len() + obs.ally_units.iter().filter(|a| a.kind == UnitKind::Tank && !a.is_docked()).count();
        let est_front_et = self.recent_enemy_tanks.max(vis_et_now + self.recent_shell_shooters.len());
        let air_threat = self.enemy_has_active_air(obs.tick);
        let (calm_front, wave_allows, min_raid_tanks, dz_ticks, dz_r) = if da >= 1 {
            (keep_active || team_tanks_now >= est_front_et + 2, keep_active || (!air_threat && team_tanks_now >= est_front_et + 3) || own_tanks.len() >= 7, if air_threat { 7 } else { 5 }, 450, 28.0_f32)
        } else {
            (keep_active || team_tanks_now >= est_front_et + 2, keep_active || (!air_threat && team_tanks_now >= est_front_et + 3 && (self.committed_attackers.is_empty() || own_tanks.len() >= 9)) || (!self.committed_attackers.is_empty() && own_tanks.len() >= 10) || own_tanks.len() >= 10, if air_threat { 10 } else { 7 }, 720, 32.0_f32)
        };
        let heavy_enemy_air = self.peak_enemy_air_seen >= 2 || (air_threat && self.recent_enemy_helis >= 2);
        let allow_raid = self.playbook != Playbook::Foreclose && has_t2 && !heavy_enemy_air && self.recent_enemy_helis <= 1 && (!air_threat || own_tanks.len() >= min_raid_tanks) && wave_allows && (da == 0 || team_tanks_now >= 9)
            && calm_front && obs.tick >= self.regroup_until_tick && obs.tick >= self.staging_pullback_until && obs.tick >= self.base_attack_until
            && own_tanks.len() >= min_raid_tanks && own_engs >= 2 && (da == 0 || slot == 1 || !obs.ally_units.iter().any(|a| a.kind == UnitKind::Engineer));
        if !allow_raid { self.raid_derrick_id = None; self.raid_tank_ids.clear(); return; }

        let min_opp_d = if obs.map_width.min(obs.map_height) <= 210 { 44.0 } else { 50.0 };
        let (shooters, death_zones) = (&self.recent_shell_shooters, &self.engineer_death_zones);
        let derrick_safe = |dx: f32, dz: f32, active: bool, two_esc: bool| -> bool {
            let et_r = if active { 36.0 } else { 45.0 };
            let et = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, dx, dz) < et_r * et_r).count()
                + if active { 0 } else { shooters.iter().filter(|&&(sx, sz, _)| dist_sq(sx, sz, dx, dz) < 42.0 * 42.0).count() };
            let ei = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, dx, dz) < 32.0 * 32.0).count();
            et <= usize::from(active && two_esc) && ei <= 2 && dist_sq(dx, dz, ox, oz) > min_opp_d * min_opp_d
                && !obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(b.x, b.z, dx, dz) < min_opp_d * min_opp_d)
                && !death_zones.iter().any(|&(zx, zz, dt)| obs.tick.saturating_sub(dt) <= dz_ticks && dist_sq(dx, dz, zx, zz) < dz_r * dz_r)
        };
        if let Some(did) = self.raid_derrick_id {
            let two_esc = self.raid_tank_ids.len() >= 2;
            let keep = !self.raid_tank_ids.is_empty() && obs.oil_derricks.iter().find(|d| d.id == did).is_some_and(|d| d.team != obs.team_id && derrick_safe(d.x, d.z, true, two_esc));
            if !keep { self.raid_derrick_id = None; self.raid_tank_ids.clear(); }
        }
        if self.raid_derrick_id.is_none() {
            let ho_d = dist_sq(hx, hz, ox, oz).sqrt().max(1.0);
            let flank_lat = |d: &crate::observe::ObservedBuilding| (((d.x - hx) * (oz - hz) - (d.z - hz) * (ox - hx)).abs()) / ho_d;
            let cand = obs.oil_derricks.iter()
                .filter(|d| d.team != obs.team_id && (d.team != NEUTRAL_ID || dist_sq(d.x, d.z, hx, hz) > dist_sq(d.x, d.z, ox, oz) * 0.85) && derrick_safe(d.x, d.z, false, false) && !obs.ally_units.iter().any(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, d.x, d.z) < 34.0 * 34.0))
                .min_by(|a, b| {
                    let sc = |d: &crate::observe::ObservedBuilding| dist_sq(d.x, d.z, hx, hz).sqrt() - dist_sq(d.x, d.z, ox, oz).sqrt() * 0.35 - flank_lat(d) * 0.55 - if d.team != NEUTRAL_ID { 38.0 } else { 0.0 };
                    sc(a).total_cmp(&sc(b))
                });
            if let Some(d) = cand {
                let own_tanks_cnt = own_tanks.len();
                let escort_n = if own_tanks_cnt >= 9 { 2 } else { 1 };
                self.raid_derrick_id = Some(d.id);
                let mut sorted: Vec<&ObservedUnit> = own_tanks.into_iter().filter(|t| !self.committed_attackers.contains(&t.id) || own_tanks_cnt >= if da >= 1 { 7 } else { 9 }).collect();
                sorted.sort_by(|a, b| (dist_sq(a.x, a.z, d.x, d.z).sqrt() - (a.hp / a.max_hp.max(1.0)) * 30.0).total_cmp(&(dist_sq(b.x, b.z, d.x, d.z).sqrt() - (b.hp / b.max_hp.max(1.0)) * 30.0)));
                for t in sorted.into_iter().take(escort_n) { self.committed_attackers.remove(&t.id); self.raid_tank_ids.insert(t.id); }
                if self.raid_tank_ids.len() < escort_n { self.raid_derrick_id = None; self.raid_tank_ids.clear(); }
            }
        }
    }

    /// Detects visible or shroud base attacks (including 54t unseen shelling via building HP drops) and recalls Tanks.
    fn refresh_base_defense_recall(&mut self, obs: &BotObservation<'_>, hx: f32, hz: f32, ox: f32, oz: f32) {
        let mut damaged_bldg: Option<(f32, f32, f32)> = None;
        let mut live_bids = BTreeSet::new();
        for b in obs.my_buildings.iter().chain(obs.ally_buildings.iter()) {
            if !b.kind.is_production() { continue; }
            live_bids.insert(b.id);
            if let Some(&old_hp) = self.prev_bldg_hp.get(&b.id) {
                if old_hp - b.hp >= 42.0 && b.is_complete() && (b.owner == obs.player_id || b.hp < b.max_hp * 0.72) {
                    let ratio = b.hp / b.max_hp.max(1.0);
                    if damaged_bldg.is_none_or(|d| ratio < d.0) { damaged_bldg = Some((ratio, b.x, b.z)); }
                }
            }
            self.prev_bldg_hp.insert(b.id, b.hp);
        }
        if obs.tick.is_multiple_of(64) { self.prev_bldg_hp.retain(|id, _| live_bids.contains(id)); }

        let near_prod = |x: f32, z: f32, r: f32| obs.my_buildings.iter().chain(obs.ally_buildings.iter()).any(|b| b.kind.is_production() && (b.owner == obs.player_id || b.hp < b.max_hp * 0.76) && dist_sq(x, z, b.x, b.z) < r * r);
        let (mut vis_pwr, mut vis_pt, mut shroud_guns, mut shroud_pt, mut air_near_prod) = (0.0_f32, None::<(f32, f32, f32)>, 0usize, None::<(f32, f32, f32)>, false);
        for e in &obs.enemy_units {
            if e.kind.is_air() {
                if near_prod(e.x, e.z, 34.0) { air_near_prod = true; }
                continue;
            }
            if e.kind == UnitKind::Engineer || !(dist_sq(e.x, e.z, hx, hz) < 48.0 * 48.0 || near_prod(e.x, e.z, 46.0)) { continue; }
            vis_pwr += match e.kind { UnitKind::Tank => 4.2, _ => 1.0 };
            let d2 = dist_sq(e.x, e.z, hx, hz);
            if vis_pt.is_none_or(|p| d2 < p.0) { vis_pt = Some((d2, e.x, e.z)); }
        }
        for &(sx, sz, _) in &self.recent_shell_shooters {
            if dist_sq(sx, sz, hx, hz) < 51.0 * 51.0 || near_prod(sx, sz, 50.0) {
                shroud_guns += 1;
                let d2 = dist_sq(sx, sz, hx, hz);
                if shroud_pt.is_none_or(|p| d2 < p.0) { shroud_pt = Some((d2, sx, sz)); }
            }
        }
        let unseen_ground_shelling = damaged_bldg.is_some() && vis_pwr < 4.0 && (!air_near_prod || shroud_guns > 0);
        let mut threat_pwr = vis_pwr + shroud_guns as f32 * 4.2;
        if unseen_ground_shelling && threat_pwr < 12.6 { threat_pwr = 16.8; }
        let any_own_hurt = obs.my_buildings.iter().any(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.82);
        if threat_pwr >= 4.2 || unseen_ground_shelling || (any_own_hurt && threat_pwr >= 3.0) {
            (self.base_attack_until, self.base_intruder_pwr) = (obs.tick + 120, threat_pwr);
            let raw_pt = vis_pt.or(shroud_pt).map(|p| (p.1, p.2)).or_else(|| damaged_bldg.map(|(_, bx, bz)| step_clamped(obs, bx, bz, ox - bx, oz - bz, 1.0, 24.0, 8.0))).unwrap_or((hx, hz));
            let d_raw = dist_sq(hx, hz, raw_pt.0, raw_pt.1).sqrt();
            let def_pt = if d_raw > 30.0 { step_clamped(obs, hx, hz, raw_pt.0 - hx, raw_pt.1 - hz, 1.0, (d_raw - 26.0).clamp(12.0, 28.0), 8.0) } else { raw_pt };
            self.base_threat_pos = Some(obs.find_nearest_fair_passable(UnitKind::Tank, def_pt.0, def_pt.1, 8));
        } else if obs.tick >= self.base_attack_until { (self.base_threat_pos, self.base_intruder_pwr) = (None, 0.0); }

        self.recalling_tank_ids.clear();
        let Some((btx, btz)) = self.base_threat_pos.filter(|_| obs.tick < self.base_attack_until) else { return; };
        let finishing_last_eb = obs.my_buildings.iter().filter(|b| b.kind.is_production() && b.is_complete() && b.hp > 1200.0).count() >= 2
            && obs.enemy_buildings.len() == 1 && obs.enemy_buildings[0].hp < 700.0
            && obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && dist_sq(u.x, u.z, obs.enemy_buildings[0].x, obs.enemy_buildings[0].z) < 52.0 * 52.0).count() >= 4;
        if finishing_last_eb { return; }

        let ally_def = obs.ally_units.iter().filter(|a| a.kind == UnitKind::Tank && !a.is_docked() && dist_sq(a.x, a.z, btx, btz) <= 62.0 * 62.0).count();
        let need_own = if !has_teammate(obs) && (self.base_intruder_pwr >= 11.5 || any_own_hurt || unseen_ground_shelling) { usize::MAX }
            else { (((self.base_intruder_pwr / 3.2).ceil() as usize) + 2).max(4).saturating_sub(ally_def) };
        let mut own_tanks: Vec<&ObservedUnit> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
        own_tanks.sort_by(|a, b| dist_sq(a.x, a.z, btx, btz).total_cmp(&dist_sq(b.x, b.z, btx, btz)));
        for t in own_tanks.into_iter().take(need_own) {
            self.committed_attackers.remove(&t.id);
            if dist_sq(t.x, t.z, btx, btz) > 50.0 * 50.0 { self.recalling_tank_ids.insert(t.id); }
        }
    }

    /// Updates surplus 2nd-Factory flag, per-unit hit timestamps, and suspected enemy Civilian bunkers.
    fn refresh_second_factory_and_bunkers(&mut self, obs: &BotObservation<'_>, _params: &Params, hx: f32, hz: f32) {
        let own_facs = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory).count() + usize::from(self.pending_build.is_some_and(|pb| pb.kind == BuildingKind::Factory));
        let own_complete_facs = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory && b.is_complete()).count();
        let fac_busy = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete() && b.queue_len >= 1);
        let fac_double_q = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete() && b.queue_len >= 2);
        let my_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
        let ground_siege_cnt = obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && !e.kind.is_air() && obs.my_buildings.iter().any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 40.0 * 40.0)).count();
        let base_sieged = obs.my_buildings.iter().any(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.72) || ground_siege_cnt >= 3;
        let air_unanswered = self.recent_enemy_helis >= 3 && self.recent_enemy_tanks == 0 && !obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad);
        let arty_ready_soon = obs.economy.artillery_cooldown_sec <= 6.0 && (self.recent_shell_shooters.len() >= 3 || !self.remembered_enemy_buildings.is_empty() || obs.enemy_units.iter().filter(|e| !e.is_moving() && !e.kind.is_air()).count() >= 3);
        let high_supply_bank = obs.effective_supply_used() >= 96 && self.committed_attackers.is_empty() && fac_busy && obs.economy.credits >= if arty_ready_soon { 1500.0 } else { 1150.0 };
        let owned_d = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
        let calm_wave = self.committed_attackers.is_empty() || my_tanks >= 9;
        let start_fac2 = my_tanks >= 6 && fac_busy && calm_wave && (if has_teammate(obs) {
            (owned_d >= 4 && obs.economy.credits >= 850.0) || (owned_d >= 5 && fac_double_q && obs.economy.credits >= 680.0)
        } else {
            (owned_d >= 4 && obs.economy.credits >= 720.0)
                || (owned_d >= 3 && (obs.economy.credits >= 820.0 || (my_tanks >= 7 && fac_double_q && obs.economy.credits >= 680.0)))
        });
        let keep_fac2 = self.saving_second_factory && my_tanks >= 6 && calm_wave && owned_d >= if has_teammate(obs) { 4 } else { 3 } && obs.economy.credits >= 420.0;
        let surplus = high_supply_bank || start_fac2 || keep_fac2 || (fac_busy && obs.economy.credits >= 1750.0) || (fac_double_q && obs.economy.credits >= 1400.0) || obs.economy.credits >= 2150.0;
        let skip_fac2_for_pad = self.playbook == Playbook::Skybaron && !obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad);
        self.saving_second_factory = !skip_fac2_for_pad && own_facs == 1 && own_complete_facs == 1 && !base_sieged && !air_unanswered && my_tanks >= 6 && surplus && {
            let eng_pos = obs.my_units.iter().find(|u| u.kind == UnitKind::Engineer).map(|u| (u.x, u.z));
            find_build_site_with_fallback(obs, BuildingKind::Factory, hx, hz, eng_pos, obs.player_id, self.build_retry_count, &self.failed_build_sites).is_some()
        };

        let mut splash_hits: Vec<(f32, f32)> = Vec::new();
        for u in &obs.my_units {
            if let Some(&old_hp) = self.prev_own_hp.get(&u.id) {
                let dmg = old_hp - u.hp;
                if dmg >= 8.0 { self.last_hit_tick.insert(u.id, obs.tick); }
                if dmg >= 105.0 || (dmg >= 54.0 && !obs.enemy_units.iter().any(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter) && dist_sq(u.x, u.z, e.x, e.z) < 32.0 * 32.0)) {
                    splash_hits.push((u.x, u.z));
                }
                let unexplained_bunker = dmg >= 11.5 && !obs.enemy_units.iter().any(|e| dist_sq(u.x, u.z, e.x, e.z) <= 49.5 * 49.5)
                    && !self.recent_shell_shooters.iter().any(|&(sx, sz, _)| dist_sq(u.x, u.z, sx, sz) <= 52.0 * 52.0)
                    && (u.kind.is_air() || if matches!(u.kind, UnitKind::Infantry | UnitKind::Engineer) { dmg <= 40.0 } else { dmg >= 38.0 });
                if unexplained_bunker {
                    let br = if matches!(u.kind, UnitKind::Infantry | UnitKind::Engineer) { 18.8 } else { 31.8 };
                    if let Some(civ) = obs.civilian_buildings.iter().filter(|c| c.team != obs.team_id && c.hp > c.max_hp * 0.25 && dist_sq(u.x, u.z, c.x, c.z) <= (br + civ_extra_r(c)).powi(2)).min_by(|a, b| dist_sq(u.x, u.z, a.x, a.z).total_cmp(&dist_sq(u.x, u.z, b.x, b.z))) {
                        self.contested_civ_buildings.insert(civ.id, obs.tick);
                    }
                }
            }
            self.prev_own_hp.insert(u.id, u.hp);
        }
        if splash_hits.len() >= 2 {
            let (sx, sz) = splash_hits.iter().fold((0.0, 0.0), |(ax, az), &(x, z)| (ax + x, az + z));
            let n = splash_hits.len() as f32;
            self.enemy_artillery_zone = Some((sx / n, sz / n, obs.tick));
        }
        for e in &obs.enemy_units {
            if e.is_garrisoned() {
                if let Some(civ) = obs.civilian_buildings.iter().find(|c| c.team != obs.team_id && dist_sq(e.x, e.z, c.x, c.z) < ((c.footprint_x.max(c.footprint_z) as f32) * 0.5 + 3.0).powi(2)) {
                    self.contested_civ_buildings.insert(civ.id, obs.tick);
                }
            }
        }
        self.contested_civ_buildings.retain(|&cid, seen_t| obs.tick.saturating_sub(*seen_t) <= 150 && obs.civilian_buildings.iter().any(|c| c.id == cid && c.team != obs.team_id && c.hp > c.max_hp * 0.25));
    }
}
