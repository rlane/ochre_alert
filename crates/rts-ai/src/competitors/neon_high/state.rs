//! Deterministic tactical memory, shadow production queues, and admitted-command state sync.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{BuildingKind, FowState, MapPingKind, PlayerCommand, ProjectileKind, UnitKind};
use rts_sim::vars::defaults;

use crate::narrator::WaveCall;
use crate::observe::{BotObservation, ObservedNoise};
use super::genes::Params;
use super::geo::{find_home_forest_spots, pick_exploration_target};
use super::helpers::{civ_rad, count_kind, dist_sq, in_r, in_r_le, min_score};

#[derive(Debug, Clone, Copy)]
pub struct PendingBuild {
    pub engineer_id: u32,
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub issued_tick: u32,
}

#[derive(Debug, Clone, Default)]
pub struct EnemyIntel {
    pub enemy_inf_rush: bool,
    pub enemy_rush_advancing: bool,
    pub rush_repelled: bool,
    pub enemy_has_armor: bool,
    pub enemy_has_air: bool,
    pub enemy_inf_peak: usize,
    pub enemy_inf_near_base: usize,
    pub enemy_tanks_near_base: usize,
    pub enemy_air_near_base: usize,
    pub enemy_total_near_base: usize,
    pub ally_under_attack: bool,
    pub own_under_attack: bool,
    pub own_bldg_taking_heavy_dmg: bool,
    pub has_unowned_derrick: bool,
    pub owned_derricks: usize,
    pub enemy_capturing_derrick: Option<(f32, f32)>,
}

#[derive(Debug, Clone, Default)]
pub struct TacticalMemory {
    pub home_pos: Option<(f32, f32)>,
    pub pending_build: Option<PendingBuild>,
    pub prestaged_site: Option<(BuildingKind, f32, f32)>,
    pub build_retry_count: u32,
    pub rallied_buildings: BTreeSet<u32>,
    pub shadow_queues: BTreeMap<u32, Vec<UnitKind>>,
    pub reloading_helis: BTreeSet<u32>,
    pub docking_units: BTreeSet<u32>,
    pub pending_artillery_target: Option<(f32, f32, f32)>,
    pub artillery_reserve_start_tick: Option<u32>,
    pub last_artillery_tick: u32,
    pub last_smoke_tick: u32,
    pub last_ping_tick: u32,
    pub ally_defend_ping: Option<(f32, f32)>,
    pub ally_attack_ping: Option<(f32, f32)>,
    pub ally_retreat_ping: Option<(f32, f32)>,
    pub last_abort_tick: u32,
    pub seen_ally_players: BTreeSet<u8>,
    pub last_attack_target: BTreeMap<u32, u32>,
    pub last_repair_target: BTreeMap<u32, u32>,
    pub remembered_enemy_buildings: Vec<(f32, f32)>,
    pub remembered_scrap: BTreeMap<u32, (f32, f32, u32, u32)>,
    pub recent_enemy_combat: BTreeMap<(i16, i16), (f32, f32, u32)>,
    pub contested_civ_buildings: BTreeMap<u32, u32>,
    pub prev_my_unit_hp: BTreeMap<u32, f32>,
    pub prev_my_bldg_hp: BTreeMap<u32, f32>,
    pub bldg_under_fire_until: BTreeMap<u32, u32>,
    pub committed_sector: Option<(f32, f32, u32)>,
    pub committed_attackers: BTreeSet<u32>,
    pub wave_state_tick: u32,
    pub regroup_until_tick: u32,
    /// Numbers behind the latest attack or fall-back decision (for `thoughts.rs` only).
    pub wave_call: WaveCall,
    pub wounded_retreat_until: BTreeMap<u32, u32>,
    pub last_order_tick: BTreeMap<u32, u32>,
    pub last_move_target: BTreeMap<u32, (f32, f32)>,
    pub scout_unit_id: Option<u32>,
    pub scout_waypoint_idx: usize,
    pub early_scout_sent: bool,
    pub scout_unit_id_2: Option<u32>,
    pub scout_waypoint_idx_2: usize,
    pub early_scout_2_sent: bool,
    pub recent_enemy_inf_seen: BTreeMap<u32, u32>,
    pub recent_enemy_eng_seen: BTreeMap<u32, u32>,
    pub seen_own_tank_ids: BTreeSet<u32>,
    pub scout_phase: u32,
    pub saving_helipad_latch: bool,
    pub home_forest_spots: Vec<(f32, f32)>,
    pub forest_cache_anchor: Option<(f32, f32)>,
    pub heard_noises: Vec<ObservedNoise>,
    pub recent_tank_shell_pos: Option<(f32, f32, u32)>,
    pub enemy_tank_pack_est: usize,
    pub enemy_tank_pack_tick: u32,
    pub enemy_tank_heading: BTreeMap<u32, (f32, f32, f32)>,
    pub known_scrap_ids: BTreeSet<u32>,
    pub prev_own_tank_count: usize,
    pub recent_enemy_tank_kills: Vec<u32>,
    pub raid_tank_ids: BTreeSet<u32>,
    pub raid_derrick_id: Option<u32>,
    pub intel: EnemyIntel,
}

impl TacticalMemory {
    pub fn refresh(&mut self, obs: &BotObservation<'_>, params: &Params) {
        if let Some(b) = obs.my_buildings.iter().find(|b| b.kind == BuildingKind::Barracks).or_else(|| obs.my_buildings.first()) {
            self.home_pos = Some((b.x, b.z));
        } else if self.home_pos.is_none() || obs.my_buildings.is_empty() {
            if let Some(e) = obs.my_units.iter().find(|u| u.kind == UnitKind::Engineer) {
                self.home_pos = Some((e.x, e.z));
            } else if let Some(b) = obs.ally_buildings.first() {
                self.home_pos = Some((b.x, b.z));
            }
        }

        let (hx, hz) = self.home(obs);
        if self.forest_cache_anchor.is_none_or(|(fx, fz)| !in_r_le(fx, fz, hx, hz, 12.0)) {
            self.forest_cache_anchor = Some((hx, hz));
            self.home_forest_spots = find_home_forest_spots(obs, hx, hz);
        }

        let my_bldg_ids: BTreeSet<u32> = obs.my_buildings.iter().map(|b| b.id).collect();
        self.shadow_queues.retain(|id, _| my_bldg_ids.contains(id));
        self.rallied_buildings.retain(|id| my_bldg_ids.contains(id));
        for b in &obs.my_buildings {
            if let Some(q) = self.shadow_queues.get_mut(&b.id) {
                if q.len() > b.queue_len { q.drain(..(q.len() - b.queue_len)); }
            }
        }

        if let Some(pb) = self.pending_build {
            let eng = obs.my_units.iter().find(|u| u.id == pb.engineer_id);
            let spawned = obs.my_buildings.iter().any(|b| b.kind == pb.kind && in_r(b.x, b.z, pb.x, pb.z, 9.5));
            let elapsed = obs.tick.saturating_sub(pb.issued_tick);
            let moving = eng.is_some_and(|e| e.is_moving() || (e.is_working() && in_r(e.x, e.z, pb.x, pb.z, 12.0)));
            let stuck_elsewhere = eng.is_some_and(|e| e.is_working() && !in_r(e.x, e.z, pb.x, pb.z, 12.0) && elapsed >= 6);
            if spawned {
                self.pending_build = None;
                self.prestaged_site = None;
                self.build_retry_count = 0;
            } else if eng.is_none() || stuck_elsewhere || (elapsed >= 12 && !moving) || elapsed > if moving { 360 } else { 120 } {
                self.pending_build = None;
                self.prestaged_site = None;
                self.build_retry_count = self.build_retry_count.wrapping_add(1);
            }
        }

        let alive_ids: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        self.sync_unit_and_intel_caches(obs, &alive_ids);
        self.update_contested_civ_buildings(obs, &my_bldg_ids);
        self.update_enemy_intel(obs);
        self.update_sector_and_helipad_latch(obs, hx, hz);
        self.update_wave_commitment(obs, &alive_ids, params);
        self.refresh_artillery_target(obs);
    }

    /// Synchronize reloading/docking trackers, ally pings, scouts, and remembered enemy/scrap locations.
    fn sync_unit_and_intel_caches(&mut self, obs: &BotObservation<'_>, alive_ids: &BTreeSet<u32>) {
        let max_rockets = defaults().helicopter.max_rockets;
        self.reloading_helis.retain(|&id| obs.my_units.iter().find(|u| u.id == id).is_some_and(|u| u.rocket_count < max_rockets));
        self.docking_units.retain(|&id| {
            obs.my_units.iter().find(|u| u.id == id).is_some_and(|u| {
                u.is_docked() || match u.kind {
                    UnitKind::Tank => u.hp < u.max_hp * 0.94,
                    UnitKind::Helicopter => u.hp < u.max_hp * 0.94 || u.rocket_count < max_rockets,
                    _ => false,
                }
            })
        });
        for owner in obs.ally_units.iter().map(|u| u.owner).chain(obs.ally_buildings.iter().map(|b| b.owner)) {
            if owner != obs.player_id { self.seen_ally_players.insert(owner); }
        }
        let latest_ping = |kind: MapPingKind, max_age: u32| {
            obs.team_pings.iter().filter(|p| p.player_id != obs.player_id && p.kind == kind && p.age_ticks <= max_age).min_by_key(|p| p.age_ticks).map(|p| (p.x, p.z))
        };
        self.ally_defend_ping = latest_ping(MapPingKind::Defend, 240);
        self.ally_attack_ping = latest_ping(MapPingKind::Attack, 220);
        self.ally_retreat_ping = latest_ping(MapPingKind::Repair, 100);

        for slot in [&mut self.scout_unit_id, &mut self.scout_unit_id_2] {
            if slot.is_some_and(|id| !alive_ids.contains(&id)) { *slot = None; }
        }
        for u in obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank) {
            self.seen_own_tank_ids.insert(u.id);
        }
        if obs.tick % 80 == 0 {
            self.last_order_tick.retain(|id, _| alive_ids.contains(id));
            self.last_move_target.retain(|id, _| alive_ids.contains(id));
            self.last_attack_target.retain(|id, _| alive_ids.contains(id));
            self.last_repair_target.retain(|id, _| alive_ids.contains(id));
            self.wounded_retreat_until.retain(|id, u| alive_ids.contains(id) && *u > obs.tick);
        }

        for eb in &obs.enemy_buildings {
            if eb.kind.is_production() && !self.remembered_enemy_buildings.iter().any(|&(rx, rz)| in_r(rx, rz, eb.x, eb.z, 8.0)) {
                self.remembered_enemy_buildings.push((eb.x, eb.z));
            }
        }
        self.remembered_enemy_buildings.retain(|&(rx, rz)| {
            obs.fow_at(rx, rz) != FowState::Visible || obs.enemy_buildings.iter().any(|eb| eb.kind.is_production() && in_r(eb.x, eb.z, rx, rz, 9.5))
        });

        let mut fresh_tank_wrecks = 0usize;
        for s in &obs.visible_scrap {
            self.remembered_scrap.insert(s.id, (s.x, s.z, s.credit_value as u32, obs.tick));
            if self.known_scrap_ids.insert(s.id) && s.credit_value >= 180 {
                fresh_tank_wrecks += 1;
            }
        }
        self.remembered_scrap.retain(|&sid, &mut (sx, sz, _, seen)| {
            obs.tick.saturating_sub(seen) <= 1600 && (obs.fow_at(sx, sz) != FowState::Visible || obs.visible_scrap.iter().any(|s| s.id == sid))
        });
        let cur_own_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
        let own_tanks_lost = self.prev_own_tank_count.saturating_sub(cur_own_tanks);
        self.prev_own_tank_count = cur_own_tanks;
        let est_enemy_kills = fresh_tank_wrecks.saturating_sub(own_tanks_lost);
        if est_enemy_kills > 0 {
            self.enemy_tank_pack_est = self.enemy_tank_pack_est.saturating_sub(est_enemy_kills);
            for _ in 0..est_enemy_kills { self.recent_enemy_tank_kills.push(obs.tick); }
        }
        self.recent_enemy_tank_kills.retain(|&t| obs.tick.saturating_sub(t) <= 700);
        // Track observed enemy Tank movement vectors so attackers can prioritize side/rear armor (1.15x/1.65x).
        for e in obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank) {
            if let Some(&(px, pz, h)) = self.enemy_tank_heading.get(&e.id) {
                let (dx, dz) = (e.x - px, e.z - pz);
                if dx * dx + dz * dz >= 0.36 {
                    self.enemy_tank_heading.insert(e.id, (e.x, e.z, dz.atan2(dx)));
                } else {
                    self.enemy_tank_heading.insert(e.id, (e.x, e.z, h));
                }
            } else {
                let (hx, hz) = self.home(obs);
                self.enemy_tank_heading.insert(e.id, (e.x, e.z, (hz - e.z).atan2(hx - e.x)));
            }
        }
        if obs.tick % 160 == 0 {
            let vis_ids: BTreeSet<u32> = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).map(|e| e.id).collect();
            self.enemy_tank_heading.retain(|id, _| vis_ids.contains(id));
        }
        self.raid_tank_ids.retain(|id| {
            obs.my_units.iter().any(|u| u.id == *id && u.kind == UnitKind::Tank && !u.is_docked() && !self.docking_units.contains(id))
        });
        if self.raid_derrick_id.is_some_and(|did| obs.oil_derricks.iter().find(|d| d.id == did).is_none_or(|d| d.team == obs.team_id)) {
            self.raid_derrick_id = None;
            self.raid_tank_ids.clear();
        }
        for e in obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer) {
            let key = ((e.x / 12.0) as i16, (e.z / 12.0) as i16);
            self.recent_enemy_combat.insert(key, (e.x, e.z, obs.tick));
        }
        for n in self.heard_noises.drain(..) {
            match n.kind {
                ProjectileKind::TankShell => {
                    self.intel.enemy_has_armor = true;
                    let t_seen = obs.tick.saturating_sub(n.age_ticks);
                    let key = ((n.x / 12.0) as i16, (n.z / 12.0) as i16);
                    self.recent_enemy_combat.insert(key, (n.x, n.z, t_seen));
                    if self.recent_tank_shell_pos.is_none_or(|(_, _, prev)| t_seen >= prev) {
                        self.recent_tank_shell_pos = Some((n.x, n.z, t_seen));
                    }
                }
                ProjectileKind::HeliRocket | ProjectileKind::HeliGunTracer => { self.intel.enemy_has_air = true; }
                ProjectileKind::Bazooka | ProjectileKind::RifleTracer => {
                    let key = ((n.x / 12.0) as i16, (n.z / 12.0) as i16);
                    self.recent_enemy_combat.insert(key, (n.x, n.z, obs.tick.saturating_sub(n.age_ticks)));
                }
                _ => {}
            }
        }
        self.recent_enemy_combat.retain(|_, &mut (rx, rz, seen)| {
            obs.tick.saturating_sub(seen) <= 360
                && (obs.fow_at(rx, rz) != FowState::Visible || obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && in_r(e.x, e.z, rx, rz, 16.0)))
        });
        if self.recent_tank_shell_pos.is_some_and(|(_, _, t)| obs.tick.saturating_sub(t) > 100) {
            self.recent_tank_shell_pos = None;
        }
        let cluster_r = if self.is_2v2() { 105.0 } else { 75.0 };
        let vis_tank_cluster = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank)
            .map(|e| obs.enemy_units.iter().filter(|o| o.kind == UnitKind::Tank && in_r(e.x, e.z, o.x, o.z, cluster_r)).count())
            .max().unwrap_or(0);
        if vis_tank_cluster >= self.enemy_tank_pack_est && vis_tank_cluster > 0 {
            self.enemy_tank_pack_est = vis_tank_cluster;
            self.enemy_tank_pack_tick = obs.tick;
        } else if self.enemy_tank_pack_est > 0 && obs.tick.saturating_sub(self.enemy_tank_pack_tick) >= 220 {
            self.enemy_tank_pack_est = self.enemy_tank_pack_est.saturating_sub(1);
            self.enemy_tank_pack_tick = obs.tick;
        }
    }

    /// Update committed FoW exploration sector and the Helipad credit-saving latch.
    fn update_sector_and_helipad_latch(&mut self, obs: &BotObservation<'_>, hx: f32, hz: f32) {
        if let Some((sx, sz, set_tick)) = self.committed_sector {
            let cleared = obs.fow_at(sx, sz) == FowState::Visible
                && !obs.enemy_buildings.iter().any(|eb| eb.kind.is_production() && in_r(eb.x, eb.z, sx, sz, 26.0))
                && !obs.enemy_units.iter().any(|eu| in_r(eu.x, eu.z, sx, sz, 22.0));
            let dim = obs.map_width.max(obs.map_height);
            let timeout = if dim >= 300 { 1400 } else if dim >= 240 { 950 } else { 680 };
            if cleared || obs.tick.saturating_sub(set_tick) > timeout {
                self.committed_sector = None;
                self.scout_phase = self.scout_phase.wrapping_add(1);
            }
        }
        if self.committed_sector.is_none() {
            let (nx, nz) = pick_exploration_target(obs, hx, hz, &self.remembered_enemy_buildings, self.scout_phase, false);
            self.committed_sector = Some((nx, nz, obs.tick));
        }

        let has_helipad = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad);
        let fac_cnt = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory && b.is_complete()).count();
        let alive_tanks = count_kind(&obs.my_units, UnitKind::Tank);
        if has_helipad || !self.intel.enemy_has_air || self.intel.own_under_attack || self.intel.own_bldg_taking_heavy_dmg {
            self.saving_helipad_latch = false;
        } else if fac_cnt >= 1 && alive_tanks >= 2 && obs.economy.credits >= 1000.0 {
            self.saving_helipad_latch = true;
        }
    }

    fn update_contested_civ_buildings(&mut self, obs: &BotObservation<'_>, my_bldg_ids: &BTreeSet<u32>) {
        for e in obs.enemy_units.iter().filter(|e| e.is_garrisoned()) {
            if let Some(c) = obs.civilian_buildings.iter().find(|c| c.team != obs.team_id && in_r(e.x, e.z, c.x, c.z, civ_rad(c) + 3.5)) {
                self.contested_civ_buildings.insert(c.id, obs.tick);
            }
        }
        let mut flag_hidden = |x: f32, z: f32, tr: f32, hr: f32, ir: f32| {
            let explained = obs.enemy_units.iter().any(|e| match e.kind {
                UnitKind::Tank => in_r(x, z, e.x, e.z, tr),
                UnitKind::Helicopter => in_r(x, z, e.x, e.z, hr),
                UnitKind::Infantry => !e.is_garrisoned() && in_r(x, z, e.x, e.z, ir),
                UnitKind::Engineer => false,
            });
            if !explained {
                if let Some(c) = min_score(obs.civilian_buildings.iter().filter(|c| c.team != obs.team_id && in_r(x, z, c.x, c.z, ir + civ_rad(c))), |c| dist_sq(x, z, c.x, c.z)) {
                    self.contested_civ_buildings.insert(c.id, obs.tick);
                }
            }
        };
        for u in &obs.my_units {
            // Only infer hidden garrison from rifle-sized hits on soft units; firing Bazookas reveal e.is_garrisoned() directly,
            // and Tank shells from FoW must never false-flag empty civilian buildings.
            if u.kind != UnitKind::Tank {
                if let Some(&p) = self.prev_my_unit_hp.get(&u.id) {
                    let dmg = p - u.hp;
                    if (10.0..=22.0).contains(&dmg) { flag_hidden(u.x, u.z, 54.5, 22.0, 20.0); }
                }
            }
        }
        self.prev_my_unit_hp.clear();
        for u in &obs.my_units { self.prev_my_unit_hp.insert(u.id, u.hp); }
        for b in &obs.my_buildings {
            if self.prev_my_bldg_hp.get(&b.id).is_some_and(|&p| p - b.hp >= 8.0) {
                self.bldg_under_fire_until.insert(b.id, obs.tick + 80);
                flag_hidden(b.x, b.z, 56.0, 24.0, 30.0);
            }
        }
        self.prev_my_bldg_hp.clear();
        for b in &obs.my_buildings { self.prev_my_bldg_hp.insert(b.id, b.hp); }
        self.bldg_under_fire_until.retain(|id, u| my_bldg_ids.contains(id) && *u > obs.tick);
        self.contested_civ_buildings.retain(|&cid, t| {
            obs.tick.saturating_sub(*t) <= 500 && obs.civilian_buildings.iter().any(|c| c.id == cid && c.team != obs.team_id)
        });
    }

    pub fn record_admitted_commands(&mut self, tick: u32, admitted: &[PlayerCommand]) {
        for cmd in admitted {
            match cmd {
                PlayerCommand::QueueUnit { building_id, kind, .. } => self.shadow_queues.entry(*building_id).or_default().push(*kind),
                PlayerCommand::SetRally { building_id, .. } => { self.rallied_buildings.insert(*building_id); }
                PlayerCommand::BuildOrder { engineer_id, kind, x, z, .. } => {
                    self.pending_build = Some(PendingBuild { engineer_id: *engineer_id, kind: *kind, x: *x, z: *z, issued_tick: tick });
                    self.last_order_tick.insert(*engineer_id, tick);
                }
                PlayerCommand::CollectScrap { engineer_ids, x, z, .. } => {
                    for &id in engineer_ids { self.last_order_tick.insert(id, tick); self.last_move_target.insert(id, (*x, *z)); self.last_repair_target.remove(&id); }
                }
                PlayerCommand::RepairOrAssist { engineer_ids: ids, building_id, .. } => {
                    for &id in ids { self.last_order_tick.insert(id, tick); self.last_repair_target.insert(id, *building_id); }
                }
                PlayerCommand::RepairUnit { engineer_ids: ids, .. }
                | PlayerCommand::EngineerAutoMode { engineer_ids: ids, .. }
                | PlayerCommand::HoldFire { unit_ids: ids, .. } => {
                    for &id in ids { self.last_order_tick.insert(id, tick); }
                }
                PlayerCommand::HelipadReload { heli_ids, .. } => {
                    for &id in heli_ids { self.reloading_helis.insert(id); self.last_order_tick.insert(id, tick); }
                }
                PlayerCommand::RepairAtBuilding { unit_ids, .. } => {
                    for &id in unit_ids {
                        self.docking_units.insert(id);
                        self.committed_attackers.remove(&id);
                        self.last_order_tick.insert(id, tick);
                        self.last_attack_target.remove(&id);
                    }
                }
                PlayerCommand::ArtilleryCall { .. } => {
                    self.last_artillery_tick = tick;
                    self.artillery_reserve_start_tick = None;
                    self.pending_artillery_target = None;
                }
                PlayerCommand::SmokeCall { .. } => self.last_smoke_tick = tick,
                PlayerCommand::MapPing { .. } => self.last_ping_tick = tick,
                PlayerCommand::Move { unit_ids, x, z, .. }
                | PlayerCommand::AttackMove { unit_ids, x, z, .. }
                | PlayerCommand::FormationMove { unit_ids, center_x: x, center_z: z, .. } => {
                    for &id in unit_ids {
                        self.last_order_tick.insert(id, tick);
                        self.last_move_target.insert(id, (*x, *z));
                        self.last_attack_target.remove(&id);
                        self.last_repair_target.remove(&id);
                    }
                }
                PlayerCommand::AttackEntity { unit_ids, target_id, .. } => {
                    for &id in unit_ids { self.last_order_tick.insert(id, tick); self.last_attack_target.insert(id, *target_id); }
                }
                PlayerCommand::Fortify { unit_ids, .. } | PlayerCommand::Garrison { unit_ids, .. } | PlayerCommand::Stop { unit_ids, .. } => {
                    for &id in unit_ids { self.last_order_tick.insert(id, tick); self.last_attack_target.remove(&id); }
                }
                _ => {}
            }
        }
    }

    pub fn queued_count(&self, kind: UnitKind) -> usize { self.shadow_queues.values().flat_map(|q| q.iter()).filter(|&&k| k == kind).count() }
    #[inline] pub fn is_attacker(&self, id: u32) -> bool { self.committed_attackers.contains(&id) }
    #[inline] pub fn ticks_since_order(&self, tick: u32, id: u32) -> u32 { tick.saturating_sub(self.last_order_tick.get(&id).copied().unwrap_or(0)) }
    #[inline] pub fn moved_near_recently(&self, id: u32, x: f32, z: f32, tol: f32) -> bool { self.last_move_target.get(&id).is_some_and(|&(lx, lz)| in_r_le(lx, lz, x, z, tol)) }
    #[inline] pub fn team_size(&self) -> usize { 1 + self.seen_ally_players.len() }
    #[inline] pub fn is_2v2(&self) -> bool { self.seen_ally_players.len() == 1 }
    #[inline] pub fn is_large_team(&self) -> bool { self.seen_ally_players.len() >= 2 }
    #[inline] pub fn is_lead_2v2_slot(&self, obs: &BotObservation<'_>) -> bool { self.seen_ally_players.iter().next().is_none_or(|&aid| obs.player_id < aid) }
    pub fn home(&self, obs: &BotObservation<'_>) -> (f32, f32) { self.home_pos.unwrap_or((obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5)) }
}
