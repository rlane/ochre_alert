//! Persistent per-match tactical memory, enemy tracking, battle ledger, and strategic mode.
//! Uses exclusively `BTreeMap` / `BTreeSet` for 100% deterministic iteration.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{BuildingKind, MapPingKind, ProjectileKind, UnitKind, SIM_TICK_HZ};

use crate::observe::{BotObservation, ObservedNoise};

use super::genes::Params;
use super::plans::Playbook;
use super::rush::Rush;
use super::geom::{axis_progress, clamp_map, dist_sq, lerp_pt, local_power, tank_centroid, Pt};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum StrategyMode {
    #[default]
    Opening,
    CreepAmbush,
    PincerAssault,
    BaseDefense,
    Regroup,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct EnemyUnitTrack {
    pub id: u32,
    pub kind: UnitKind,
    pub x: f32,
    pub z: f32,
    pub vx: f32,
    pub vz: f32,
    pub heading: Option<f32>,
    pub hp: f32,
    pub last_seen_tick: u32,
    pub stationary_ticks: u32,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct EnemyBldgMemory {
    pub id: u32,
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub last_seen_tick: u32,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct HeardContact {
    pub kind: ProjectileKind,
    pub x: f32,
    pub z: f32,
    pub tick: u32,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct RaidMission {
    pub derrick_id: u32,
    pub target_x: f32,
    pub target_z: f32,
    pub flank_sign: f32,
    pub started_tick: u32,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Memory {
    /// The plan for this match. It never changes during one.
    pub playbook: Playbook,
    pub rush: Rush,
    pub home: Option<Pt>,
    pub enemy_base_guess: Pt,
    pub is_team_mode: bool,
    pub is_crowded_team: bool,
    pub teammate_rank: u8,

    pub mode: StrategyMode,
    pub mode_since_tick: u32,
    pub exited_opening: bool,
    pub hold_frac: f32,
    pub last_creep_tick: u32,
    pub regroup_until_tick: u32,

    /// Enemy unit tracking (inferred velocity/heading + stationary timer for artillery).
    pub enemy_units: BTreeMap<u32, EnemyUnitTrack>,
    pub enemy_buildings: BTreeMap<u32, EnemyBldgMemory>,
    pub heard_noises: Vec<HeardContact>,

    /// Battle ledger: estimates enemy tank army & detects post-battle leads to press!
    pub est_enemy_tanks: f32,
    pub seen_scrap_ids: BTreeSet<u32>,
    pub my_prev_tank_ids: BTreeSet<u32>,
    pub enemy_tanks_killed_recent: f32,
    pub my_tanks_lost_recent: f32,

    /// Synchronized pincer wing & home reserve tracking.
    pub flank_sign: f32,
    pub pincer_target: Option<Pt>,
    pub pincer_wing_ids: BTreeSet<u32>,
    pub pincer_committed: bool,
    pub home_reserve_ids: BTreeSet<u32>,

    /// Surgical Derrick raid detachment + per-derrick backoff after failed raids.
    pub raid: Option<RaidMission>,
    pub raid_tank_ids: BTreeSet<u32>,
    pub raid_eng_id: Option<u32>,
    pub raid_backoff_until: BTreeMap<u32, u32>,

    /// Sticky role / command throttling caches (keeps APM crisp and eliminates order jitter!).
    pub unit_last_cmd_tick: BTreeMap<u32, u32>,
    pub eng_derrick_target: BTreeMap<u32, u32>,
    pub spotter_ids: BTreeSet<u32>,
    pub flank_watcher_ids: BTreeSet<u32>,
    pub last_focus_tick: u32,
    pub last_form_tick: u32,
    pub last_flank_form_tick: u32,
    pub last_form_anchor: Option<(Pt, f32)>,
    pub last_flank_anchor: Option<(Pt, f32)>,
    pub last_hf_tick: BTreeMap<u32, u32>,
    pub prev_inf_hp: BTreeMap<u32, f32>,
    pub last_ping_tick: u32,
    pub ally_attack_ping: Option<(Pt, u32)>,
    pub ally_defend_ping: Option<(Pt, u32)>,

    /// Exact opening QueueUnit counters & live Engineer-in-queue tracker.
    pub opening_eng_queued: u8,
    pub opening_inf_queued: u8,
    pub air_helis_queued: u8,
    pub queued_eng_ticks: Vec<u32>,
    pub prev_eng_count: usize,
    /// Pending build guard `(engineer_id, issued_tick)`.
    pub pending_build_eng: Option<(u32, u32)>,
    pub base_threat: Option<Pt>,
    /// Short-lived reserve latches for high-value Artillery / defensive Smoke calls!
    pub saving_for_arty_until: u32,
    pub saving_for_smoke_until: u32,
    /// Air-threat memory: last tick & peak simultaneous enemy Helicopters observed.
    pub enemy_air_seen_tick: u32,
    pub enemy_air_peak: usize,
    pub enemy_helipad_seen: bool,
    /// Last tick we observed heavy enemy Infantry/Bazooka mass or an early infantry rush.
    pub enemy_inf_heavy_tick: u32,
    pub enemy_rush_seen_tick: u32,
    pub enemy_rush_inf_peak: usize,
    /// One-way latch once a genuine early infantry rush is detected.
    pub rush_occurred: bool,
}

impl Memory {
    /// Returns true if enemy Helicopters or a Helipad were observed within the last 240s.
    #[inline]
    pub fn enemy_air_active(&self, tick: u32) -> bool {
        self.enemy_air_seen_tick > 0 && tick.saturating_sub(self.enemy_air_seen_tick) <= 4800
    }
    /// Returns true if heavy enemy Infantry/Bazooka mass was observed within the last 150s.
    #[inline]
    pub fn enemy_inf_heavy(&self, tick: u32) -> bool {
        self.enemy_inf_heavy_tick > 0 && tick.saturating_sub(self.enemy_inf_heavy_tick) <= 3000
    }
    /// Returns true while defending against an early/mid mass-infantry rush until Tanks break it.
    pub fn rush_defense_active(&self, obs: &BotObservation<'_>) -> bool {
        let big = self.enemy_rush_inf_peak >= if self.is_team_mode { 10 } else { 5 };
        let latch = if big { if self.playbook == Playbook::Air { 720 } else { 1500 } } else { 400 };
        if self.enemy_rush_seen_tick == 0 || obs.tick.saturating_sub(self.enemy_rush_seen_tick) > latch {
            return false;
        }
        let home = self.home_pt(obs);
        let team_tanks = obs.my_units.iter().chain(obs.ally_units.iter())
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
        let near_inf = obs.enemy_units.iter()
            .filter(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, home.0, home.1) <= 64.0 * 64.0).count();
        let tank_clear = if self.is_team_mode { 6 } else { 3 };
        team_tanks < tank_clear || near_inf >= 4
    }
    pub fn record_admitted(&mut self, cmds: &[rts_sim::PlayerCommand], tick: u32) {
        for cmd in cmds {
            if let rts_sim::PlayerCommand::QueueUnit { kind, .. } = cmd {
                if *kind == UnitKind::Engineer {
                    self.opening_eng_queued = self.opening_eng_queued.saturating_add(1);
                    self.queued_eng_ticks.push(tick);
                } else if *kind == UnitKind::Infantry {
                    self.opening_inf_queued = self.opening_inf_queued.saturating_add(1);
                } else if *kind == UnitKind::Helicopter {
                    self.air_helis_queued = self.air_helis_queued.saturating_add(1);
                }
            }
        }
    }

    pub fn record_noises(&mut self, noises: &[ObservedNoise], tick: u32) {
        for n in noises {
            self.heard_noises.push(HeardContact {
                kind: n.kind,
                x: n.x,
                z: n.z,
                tick: tick.saturating_sub(n.age_ticks),
            });
        }
        if self.heard_noises.len() > 64 {
            let drain = self.heard_noises.len() - 64;
            self.heard_noises.drain(0..drain);
        }
    }

    pub fn home_pt(&self, obs: &BotObservation<'_>) -> Pt {
        self.home.unwrap_or_else(|| {
            obs.my_buildings.first().map(|b| (b.x, b.z))
                .or_else(|| obs.my_units.first().map(|u| (u.x, u.z)))
                .unwrap_or((obs.map_width as f32 * 0.2, obs.map_height as f32 * 0.2))
        })
    }

    pub fn refresh(&mut self, obs: &BotObservation<'_>, params: &Params) {
        let tick = obs.tick;
        let (mw, mh) = (obs.map_width as f32, obs.map_height as f32);
        if self.home.is_none() {
            let h = obs.my_units.first().map(|u| (u.x, u.z))
                .or_else(|| obs.my_buildings.first().map(|b| (b.x, b.z)))
                .unwrap_or((mw * 0.2, mh * 0.2));
            self.home = Some(h);
            self.enemy_base_guess = clamp_map(obs, mw - h.0, mh - h.1, 16.0);
            self.hold_frac = params.hold_line_frac;
            self.flank_sign = if obs.player_id % 2 == 0 { 1.0 } else { -1.0 };
        }
        let mut ally_ids: BTreeSet<u8> = BTreeSet::new();
        for u in &obs.ally_units { ally_ids.insert(u.owner); }
        for b in &obs.ally_buildings { ally_ids.insert(b.owner); }
        if !ally_ids.is_empty() {
            self.is_team_mode = true;
            self.is_crowded_team = ally_ids.len() >= 2;
            self.teammate_rank = ally_ids.iter().filter(|&&id| id < obs.player_id).count() as u8;
            if self.mode == StrategyMode::Opening {
                self.flank_sign = if self.teammate_rank % 2 == 0 { 1.0 } else { -1.0 };
            }
        }
        self.refresh_contacts(obs, tick);
        self.refresh_ledger_and_caches(obs, tick);
        self.refresh_enemy_estimate(obs, tick);
        self.base_threat = self.detect_base_threat(obs);
        self.update_strategy(obs, params);
        super::tank_combat::update_raid_mission(self, obs, params);
    }

    /// Updates live enemy unit tracks, remembered enemy production buildings, noises, and ally pings.
    fn refresh_contacts(&mut self, obs: &BotObservation<'_>, tick: u32) {
        for eu in &obs.enemy_units {
            if eu.kind == UnitKind::Helicopter {
                self.enemy_air_seen_tick = tick;
                if tick <= 5200 {
                    self.enemy_helipad_seen = true;
                }
            }
            if let Some(prev) = self.enemy_units.get_mut(&eu.id) {
                let dt_ticks = tick.saturating_sub(prev.last_seen_tick).max(1);
                let dt_sec = dt_ticks as f32 / SIM_TICK_HZ as f32;
                let dx = eu.x - prev.x;
                let dz = eu.z - prev.z;
                let moved = dx.hypot(dz);
                if dt_sec > 0.01 && dt_sec < 4.0 {
                    prev.vx = dx / dt_sec;
                    prev.vz = dz / dt_sec;
                    if moved > 0.35 {
                        prev.heading = Some(dz.atan2(dx));
                        prev.stationary_ticks = 0;
                    } else {
                        prev.stationary_ticks = prev.stationary_ticks.saturating_add(dt_ticks);
                    }
                } else {
                    prev.stationary_ticks = 0;
                }
                prev.x = eu.x;
                prev.z = eu.z;
                prev.hp = eu.hp;
                prev.last_seen_tick = tick;
            } else {
                self.enemy_units.insert(eu.id, EnemyUnitTrack {
                    id: eu.id, kind: eu.kind, x: eu.x, z: eu.z, vx: 0.0, vz: 0.0,
                    heading: None, hp: eu.hp, last_seen_tick: tick, stationary_ticks: 0,
                });
            }
        }
        let live_enemy_ids: BTreeSet<u32> = obs.enemy_units.iter().map(|u| u.id).collect();
        self.enemy_units.retain(|id, tr| {
            live_enemy_ids.contains(id)
                || (tick.saturating_sub(tr.last_seen_tick) <= 240
                    && obs.fow_at(tr.x, tr.z) != rts_sim::types::FowState::Visible)
        });
        let live_helis = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter).count();
        if live_helis > 0 {
            self.enemy_air_peak = self.enemy_air_peak.max(live_helis);
        } else if tick.saturating_sub(self.enemy_air_seen_tick) > 2400 && tick % 240 < 6 {
            self.enemy_air_peak = self.enemy_air_peak.saturating_sub(1);
        }
        let tracked_inf = self.enemy_units.values().filter(|e| e.kind == UnitKind::Infantry).count();
        if tracked_inf >= if self.is_team_mode { 6 } else { 5 } {
            self.enemy_inf_heavy_tick = tick;
        }
        let (home, enemy) = (self.home_pt(obs), self.enemy_base_guess);
        let base_dist = super::geom::dist(home.0, home.1, enemy.0, enemy.1).max(80.0);
        let home_r = (base_dist * 0.42).clamp(42.0, 60.0);
        let base_r = (base_dist * 0.30).clamp(34.0, 46.0);
        let seen_et = self.enemy_units.values().filter(|e| e.kind == UnitKind::Tank).count();
        let team_tanks = obs.my_units.iter().chain(obs.ally_units.iter())
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
        // Count enemy Infantry crossing midfield OR marching toward home (never stationary base guards!).
        let fwd_inf = self.enemy_units.values()
            .filter(|e| e.kind == UnitKind::Infantry && axis_progress((e.x, e.z), home, enemy) <= 0.62).count();
        let (hx, hz) = (home.0 - enemy.0, home.1 - enemy.1);
        let hlen = hx.hypot(hz).max(1.0);
        let to_home = (hx / hlen, hz / hlen);
        let advancing_inf = self.enemy_units.values().filter(|e| {
            e.kind == UnitKind::Infantry && axis_progress((e.x, e.z), home, enemy) <= 0.85
                && (e.vx * to_home.0 + e.vz * to_home.1) > 1.2
        }).count();
        let home_inf = obs.enemy_units.iter()
            .filter(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, home.0, home.1) <= home_r * home_r).count();
        let base_inf = obs.enemy_units.iter()
            .filter(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, home.0, home.1) <= base_r * base_r).count();
        let bldg_hurt = obs.my_buildings.iter().any(|b| b.kind.is_production() && b.hp < b.max_hp * 0.90);
        let mass_early_inf = tick < 2800 && seen_et == 0 && tracked_inf >= if self.is_team_mode { 16 } else { 10 };
        let early_wave = tick < 3000 && seen_et == 0
            && (fwd_inf >= if self.is_team_mode { 10 } else { 5 }
                || advancing_inf >= if self.is_team_mode { 8 } else { 5 }
                || mass_early_inf);
        let home_wave = tick < 4800 && team_tanks < if self.is_team_mode { 5 } else { 3 }
            && home_inf >= if self.is_team_mode { 6 } else { 4 };
        let base_wave = tick < 4800 && team_tanks < if self.is_team_mode { 4 } else { 3 }
            && if self.is_team_mode { base_inf >= 5 || (base_inf >= 3 && bldg_hurt) } else { base_inf >= 3 || (base_inf >= 2 && bldg_hurt) };
        if early_wave || home_wave || base_wave {
            self.enemy_rush_seen_tick = tick;
            self.enemy_inf_heavy_tick = tick;
            let wave_n = fwd_inf.max(advancing_inf).max(home_inf).max(if mass_early_inf { tracked_inf } else { 0 });
            self.enemy_rush_inf_peak = self.enemy_rush_inf_peak.max(wave_n);
            if self.enemy_rush_inf_peak >= if self.is_team_mode { 10 } else { 5 } { self.rush_occurred = true; }
        } else if tick.saturating_sub(self.enemy_rush_seen_tick) > 600 && tick % 240 < 6 {
            self.enemy_rush_inf_peak = self.enemy_rush_inf_peak.saturating_sub(1);
        }

        let live_eb_ids: BTreeSet<u32> = obs.enemy_buildings.iter().map(|b| b.id).collect();
        for eb in &obs.enemy_buildings {
            if eb.kind == BuildingKind::Helipad {
                self.enemy_air_seen_tick = tick;
                self.enemy_helipad_seen = true;
            }
            if eb.kind.is_production() {
                self.enemy_buildings.insert(eb.id, EnemyBldgMemory {
                    id: eb.id, kind: eb.kind, x: eb.x, z: eb.z, last_seen_tick: tick,
                });
            }
        }
        self.enemy_buildings.retain(|id, mem_b| {
            live_eb_ids.contains(id) || obs.fow_at(mem_b.x, mem_b.z) != rts_sim::types::FowState::Visible
        });
        if !self.enemy_buildings.is_empty() {
            let n = self.enemy_buildings.len() as f32;
            let sx: f32 = self.enemy_buildings.values().map(|b| b.x).sum();
            let sz: f32 = self.enemy_buildings.values().map(|b| b.z).sum();
            self.enemy_base_guess = (sx / n, sz / n);
        }

        self.heard_noises.retain(|n| tick.saturating_sub(n.tick) <= 80);
        self.ally_attack_ping = None;
        self.ally_defend_ping = None;
        for p in obs.team_pings.iter().filter(|p| p.player_id != obs.player_id) {
            match p.kind {
                MapPingKind::Attack if self.ally_attack_ping.is_none_or(|(_, t)| p.tick > t) => {
                    self.ally_attack_ping = Some(((p.x, p.z), p.tick));
                }
                MapPingKind::Defend if self.ally_defend_ping.is_none_or(|(_, t)| p.tick > t) => {
                    self.ally_defend_ping = Some(((p.x, p.z), p.tick));
                }
                _ => {}
            }
        }
    }

    /// Prunes dead unit IDs from sticky caches and updates the recent Tank kill/loss ledger.
    fn refresh_ledger_and_caches(&mut self, obs: &BotObservation<'_>, tick: u32) {
        let my_alive: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        let my_tanks_now: BTreeSet<u32> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).map(|u| u.id).collect();
        let lost_this_step = self.my_prev_tank_ids.iter().filter(|id| !my_tanks_now.contains(id)).count() as f32;
        self.my_prev_tank_ids = my_tanks_now;
        let fresh_tank_scrap = obs.visible_scrap.iter().filter(|s| s.credit_value >= 180 && self.seen_scrap_ids.insert(s.id)).count() as f32;
        self.enemy_tanks_killed_recent = (self.enemy_tanks_killed_recent * 0.992 + (fresh_tank_scrap - lost_this_step).max(0.0)).min(25.0);
        self.my_tanks_lost_recent = (self.my_tanks_lost_recent * 0.992 + lost_this_step).min(25.0);

        self.unit_last_cmd_tick.retain(|id, _| my_alive.contains(id));
        self.last_hf_tick.retain(|id, _| my_alive.contains(id));
        self.prev_inf_hp.retain(|id, _| my_alive.contains(id));
        self.eng_derrick_target.retain(|id, _| my_alive.contains(id));
        self.spotter_ids.retain(|id| my_alive.contains(id));
        self.flank_watcher_ids.retain(|id| my_alive.contains(id));
        self.pincer_wing_ids.retain(|id| my_alive.contains(id));
        self.home_reserve_ids.retain(|id| my_alive.contains(id));
        self.raid_tank_ids.retain(|id| my_alive.contains(id));
        if self.raid_eng_id.is_some_and(|id| !my_alive.contains(&id)) { self.raid_eng_id = None; }
        let pending_limit = if self.is_crowded_team { 420 } else { 180 };
        if self.pending_build_eng.is_some_and(|(eid, issued)| !my_alive.contains(&eid) || tick.saturating_sub(issued) > pending_limit) {
            self.pending_build_eng = None;
        }
        let eng_now = obs.my_units.iter().filter(|u| u.kind == UnitKind::Engineer).count();
        let brk_q: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).map(|b| b.queue_len).sum();
        if brk_q == 0 {
            self.queued_eng_ticks.clear();
        } else {
            for _ in 0..eng_now.saturating_sub(self.prev_eng_count) {
                if !self.queued_eng_ticks.is_empty() { self.queued_eng_ticks.remove(0); }
            }
            self.queued_eng_ticks.retain(|&t| tick.saturating_sub(t) <= 280);
            self.queued_eng_ticks.truncate(brk_q);
        }
        self.prev_eng_count = eng_now;
    }

    /// Refreshes estimated enemy Tank count from symmetric FoW-safe Derrick share, time prior, and kills.
    fn refresh_enemy_estimate(&mut self, obs: &BotObservation<'_>, tick: u32) {
        let sec = tick as f32 / SIM_TICK_HZ as f32;
        let team_scale = if self.is_team_mode { 2.0 } else { 1.0 };
        let home = self.home_pt(obs);
        let enemy = self.enemy_base_guess;
        let map_min_d = if obs.map_width >= 320 { 6.0 } else if obs.map_width >= 256 { 4.0 } else { 2.0 };
        let my_half_d = obs.oil_derricks.iter()
            .filter(|d| axis_progress((d.x, d.z), home, enemy) <= 0.52)
            .count() as f32;
        let total_d = (obs.oil_derricks.len() as f32).max(my_half_d * 2.0).max(map_min_d);
        let my_d = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count() as f32;
        let opp_d = obs.oil_derricks.iter()
            .filter(|d| d.team != obs.team_id && d.team != rts_sim::types::NEUTRAL_ID)
            .count() as f32;
        // Symmetric FoW-safe estimate: unexplored enemy-half Derricks count as enemy-owned after t=130s!
        let est_opp_d = if sec >= 130.0 { (total_d - my_d).max(opp_d) } else { opp_d };
        let derrick_pay = if self.is_team_mode { 5.0 } else { 4.0 };
        let est_opp_inc = 10.0 * team_scale + est_opp_d * derrick_pay;
        let tanks_per_sec = (est_opp_inc / 460.0).min(team_scale / 16.5);
        let air_discount: f32 = if self.enemy_helipad_seen || self.enemy_air_active(tick) { 0.72 } else { 1.0 };
        let seen_et = self.enemy_units.values().filter(|e| e.kind == UnitKind::Tank).count() as f32;
        let inf_discount: f32 = if self.enemy_rush_inf_peak >= 8 && seen_et < 0.5 && tick < 9600 {
            0.45
        } else if self.enemy_inf_heavy(tick) && seen_et < 0.5 {
            0.70
        } else {
            1.0
        };
        let prior_tanks = if sec < 160.0 { 0.0 } else { ((sec - 160.0) * tanks_per_sec * air_discount.min(inf_discount)).min(34.0 * team_scale) };
        let prior_adj = (prior_tanks - self.enemy_tanks_killed_recent * 0.85).max(0.0);
        if seen_et > self.est_enemy_tanks {
            self.est_enemy_tanks = seen_et;
        } else {
            let target_est = seen_et.max(prior_adj * 0.95);
            self.est_enemy_tanks = self.est_enemy_tanks * 0.92 + target_est * 0.08;
        }
    }

    fn detect_base_threat(&self, obs: &BotObservation<'_>) -> Option<Pt> {
        let has_factory = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
        let mut closest: Option<(f32, Pt)> = None;
        for b in obs.my_buildings.iter().chain(obs.ally_buildings.iter()).filter(|b| b.kind.is_production()) {
            let nearby_inf = obs.enemy_units.iter()
                .filter(|eu| eu.kind != UnitKind::Engineer && dist_sq(b.x, b.z, eu.x, eu.z) <= 44.0 * 44.0).count();
            let bldg_hurt = b.hp < b.max_hp - 1.0;
            for eu in obs.enemy_units.iter().filter(|eu| eu.kind != UnitKind::Engineer) {
                let d2 = dist_sq(b.x, b.z, eu.x, eu.z);
                let max_r = if eu.kind == UnitKind::Tank { 52.0 }
                    else if !has_factory { if bldg_hurt || nearby_inf >= 2 { 46.0 } else { 24.0 } }
                    else if nearby_inf >= 2 || bldg_hurt { 50.0 }
                    else { 38.0 };
                if d2 <= max_r * max_r {
                    let prio_d2 = if eu.kind == UnitKind::Tank { d2 * 0.5 } else { d2 };
                    if closest.is_none_or(|c| prio_d2 < c.0) { closest = Some((prio_d2, (eu.x, eu.z))); }
                }
            }
        }
        closest.map(|c| c.1)
    }

    fn update_strategy(&mut self, obs: &BotObservation<'_>, params: &Params) {
        let tick = obs.tick;
        let home = self.home_pt(obs);
        let enemy = self.enemy_base_guess;

        let my_tanks: Vec<_> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
        let ally_tanks_n = obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
        let heli_ok = |u: &&crate::observe::ObservedUnit| u.kind == UnitKind::Helicopter && !u.is_docked() && u.hp >= u.max_hp * 0.50;
        let (air_bonus, ally_air_bonus) = if self.playbook == Playbook::Air && my_tanks.len() >= 4 {
            (obs.my_units.iter().filter(heli_ok).count(), obs.ally_units.iter().filter(heli_ok).count())
        } else { (0, 0) };
        let team_tanks = my_tanks.len() + ally_tanks_n + air_bonus + ally_air_bonus;
        let my_healthy_tanks = my_tanks.iter().filter(|u| u.hp >= u.max_hp * params.dock_hp_frac).count() + air_bonus;

        if self.base_threat.is_some() && !my_tanks.is_empty() {
            let near_threat_enemies = self.base_threat.map_or(0, |(tx, tz)| {
                obs.enemy_units.iter().filter(|e| !e.kind.is_air() && dist_sq(e.x, e.z, tx, tz) <= 45.0 * 45.0).count()
            });
            if near_threat_enemies >= 2
                || self.rush_defense_active(obs)
                || obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, home.0, home.1) < 62.0 * 62.0)
            {
                if self.mode != StrategyMode::BaseDefense {
                    self.mode = StrategyMode::BaseDefense;
                    self.mode_since_tick = tick;
                    self.pincer_committed = false;
                }
                return;
            }
        }

        let has_factory = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
        let min_exit_opening = if self.is_team_mode { 6 } else { 3 };
        if !self.exited_opening {
            if (!has_factory && team_tanks < min_exit_opening) || team_tanks < min_exit_opening {
                self.mode = StrategyMode::Opening;
                return;
            }
            self.exited_opening = true;
        }

        if self.mode == StrategyMode::Opening || self.mode == StrategyMode::BaseDefense {
            self.mode = StrategyMode::CreepAmbush;
            self.mode_since_tick = tick;
        }

        if my_tanks.is_empty() {
            return;
        }

        let (cx, cz) = tank_centroid(&my_tanks).unwrap_or_else(|| lerp_pt(home, enemy, self.hold_frac));
        let friendly_r = if self.is_team_mode { 82.0 } else { 62.0 };
        let friendly_local = local_power(obs, cx, cz, friendly_r, true);
        let enemy_local = local_power(obs, cx, cz, 62.0, false);
        let my_tanks_near = obs.my_units.iter().chain(obs.ally_units.iter())
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && dist_sq(u.x, u.z, cx, cz) <= friendly_r * friendly_r)
            .count();
        let enemy_tanks_near = obs.enemy_units.iter()
            .filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, cx, cz) <= 62.0 * 62.0)
            .count();

        if self.mode == StrategyMode::Regroup {
            let elapsed = tick.saturating_sub(self.mode_since_tick);
            let pursued = enemy_tanks_near > 0
                && obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, cx, cz) <= 50.0 * 50.0);
            if tick >= self.regroup_until_tick {
                if (pursued || enemy_tanks_near >= my_tanks_near + 3) && enemy_local > friendly_local * 1.12 && elapsed < 520 {
                    self.regroup_until_tick = tick + 60;
                } else {
                    self.mode = StrategyMode::CreepAmbush;
                    self.mode_since_tick = tick;
                }
            } else if elapsed >= 160 && !pursued && enemy_local <= friendly_local * 0.85 {
                self.mode = StrategyMode::CreepAmbush;
                self.mode_since_tick = tick;
            }
            return;
        }

        let close_brawl = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, cx, cz) <= 30.0 * 30.0);
        let losing_trade = self.my_tanks_lost_recent >= self.enemy_tanks_killed_recent + 0.9;
        let winning_globally = !losing_trade && team_tanks as f32 >= (self.est_enemy_tanks * 1.32).max(9.0);
        let eff_retreat = params.retreat_ratio
            * if self.is_team_mode { 1.06 } else { 1.0 }
            * if winning_globally { 1.08 } else { 1.0 }
            * if close_brawl && !losing_trade { 1.04 } else { 1.0 };
        let out_tanked = enemy_tanks_near >= 3 && enemy_tanks_near >= my_tanks_near + 3 && enemy_local > friendly_local * 1.15;
        let early_outnumbered = ((!self.is_team_mode && my_tanks.len() <= 3 && enemy_tanks_near >= my_tanks_near + 2)
            || (self.is_team_mode && my_tanks_near <= 3 && enemy_tanks_near >= my_tanks_near + 3))
            && enemy_local > friendly_local * 1.22;
        let even_battle_pullback = !self.is_team_mode
            && enemy_tanks_near >= 3
            && enemy_tanks_near >= my_tanks_near
            && enemy_local >= friendly_local * 0.98
            && self.my_tanks_lost_recent >= 1.6
            && self.my_tanks_lost_recent >= self.enemy_tanks_killed_recent + 1.0;
        let losing_badly = enemy_local > 12.0 && enemy_local > friendly_local * 1.10
            && self.my_tanks_lost_recent >= 2.2 && self.my_tanks_lost_recent >= self.enemy_tanks_killed_recent + 1.8;
        let under_unseen_fire = self.heard_noises.iter().any(|n| {
            n.kind == ProjectileKind::TankShell && tick.saturating_sub(n.tick) <= 60 && dist_sq(n.x, n.z, cx, cz) <= 64.0 * 64.0
        }) || obs.enemy_units.iter().any(|e| {
            matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter) && dist_sq(e.x, e.z, cx, cz) <= 62.0 * 62.0
        });
        let blind_bleed = under_unseen_fire
            && !(my_tanks_near >= 10 && enemy_tanks_near <= 2)
            && self.my_tanks_lost_recent >= 2.6
            && self.my_tanks_lost_recent >= self.enemy_tanks_killed_recent + 2.0;
        let can_retreat = tick.saturating_sub(self.mode_since_tick) >= 120 || my_tanks_near <= 2 || blind_bleed;
        if can_retreat
            && (blind_bleed
                || (enemy_tanks_near >= 2
                    && enemy_local > 10.0
                    && (enemy_local > friendly_local * eff_retreat
                        || out_tanked
                        || early_outnumbered
                        || even_battle_pullback
                        || losing_badly)))
        {
            self.mode = StrategyMode::Regroup;
            self.mode_since_tick = tick;
            self.regroup_until_tick = tick + 240;
            self.pincer_committed = false;
            self.pincer_wing_ids.clear();
            self.my_tanks_lost_recent *= 0.45;
            self.enemy_tanks_killed_recent *= 0.45;
            let min_hold: f32 = if self.is_team_mode { 0.42 } else { 0.36 };
            self.hold_frac = (self.hold_frac - 0.07).clamp(min_hold.min(params.hold_line_frac), params.hold_line_frac);
            return;
        }

        if self.mode == StrategyMode::CreepAmbush {
            self.update_creep_and_launch(
                obs, params, &my_tanks, team_tanks, my_healthy_tanks, friendly_local, enemy_local,
            );
        } else if self.mode == StrategyMode::PincerAssault {
            self.pincer_target = Some(self.pick_pincer_target(obs));
            let elapsed = tick.saturating_sub(self.mode_since_tick);
            let sieging_empty_base = my_healthy_tanks >= 3
                && enemy_tanks_near == 0
                && (obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(b.x, b.z, cx, cz) <= 58.0 * 58.0)
                    || self.enemy_buildings.values().any(|b| dist_sq(b.x, b.z, cx, cz) <= 68.0 * 68.0));
            let stalled_outnumbered = elapsed >= 80 && enemy_local > friendly_local * 1.22;
            let bleeding_tanks = !sieging_empty_base
                && elapsed >= 60
                && self.my_tanks_lost_recent >= self.enemy_tanks_killed_recent + 2.5
                && enemy_local > friendly_local * 0.90;
            let squad_depleted = !sieging_empty_base
                && my_healthy_tanks < if self.is_team_mode { 5 } else { 6 }
                && ally_tanks_n < if self.is_team_mode { 7 } else { 5 };
            if stalled_outnumbered || bleeding_tanks || squad_depleted {
                self.mode = StrategyMode::Regroup;
                self.mode_since_tick = tick;
                self.regroup_until_tick = tick + 240;
                self.pincer_committed = false;
                self.pincer_wing_ids.clear();
                self.hold_frac = self.hold_frac.min(params.hold_line_frac);
            }
        }
    }

    /// Advances the holding line methodically and decides when to launch `PincerAssault`.
    #[allow(clippy::too_many_arguments)]
    fn update_creep_and_launch(
        &mut self, obs: &BotObservation<'_>, params: &Params, my_tanks: &[&crate::observe::ObservedUnit],
        team_tanks: usize, my_healthy_tanks: usize, friendly_local: f32, enemy_local: f32,
    ) {
        let (tick, home, enemy) = (obs.tick, self.home_pt(obs), self.enemy_base_guess);
        let front_tanks = my_tanks.iter().filter(|t| axis_progress((t.x, t.z), home, enemy) >= self.hold_frac - 0.14).count();
        if tick.saturating_sub(self.last_creep_tick) >= 640 && team_tanks >= if self.is_team_mode { 14 } else { 8 }
            && front_tanks >= 4 && enemy_local <= friendly_local * 0.80
        {
            let max_creep = if obs.map_width <= 192 { if team_tanks >= 14 { 0.56 } else { 0.50 } }
                else if team_tanks >= 14 { 0.62 } else { 0.54 };
            self.hold_frac = (self.hold_frac + params.creep_step_pct as f32 * 0.01).min(max_creep);
            self.last_creep_tick = tick;
        }
        let strong_enough = team_tanks >= if self.is_team_mode { 20 } else { 11 }
            && my_healthy_tanks >= if self.is_team_mode { 9 } else { 10 };
        let ratio = team_tanks as f32 / self.est_enemy_tanks.max(6.0);
        let battle_won_push = self.enemy_tanks_killed_recent >= if self.is_team_mode { 7.5 } else { 4.5 }
            && self.enemy_tanks_killed_recent >= self.my_tanks_lost_recent + 2.5
            && team_tanks >= if self.is_team_mode { 16 } else { 10 }
            && my_healthy_tanks >= if self.is_team_mode { 7 } else { 10 }
            && ratio >= 1.14 && enemy_local <= friendly_local * 0.72;
        let ally_called = self.is_team_mode && team_tanks >= 15 && my_healthy_tanks >= 6
            && self.ally_attack_ping.is_some_and(|(_, t)| tick.saturating_sub(t) <= 240);
        let late_decisive = tick >= 13_800 && team_tanks >= if self.is_team_mode { 24 } else { 14 } && ratio >= 1.12;
        let seen_et = self.enemy_units.values().filter(|e| e.kind == UnitKind::Tank).count();
        let broken_wave_push = self.rush_occurred && !self.rush_defense_active(obs) && tick < 10_800
            && seen_et == 0 && team_tanks >= if self.is_team_mode { 14 } else { 8 }
            && my_healthy_tanks >= 7 && ratio >= 1.35;
        let max_army_push = ((if self.is_team_mode { team_tanks >= 36 } else { my_healthy_tanks >= 20 }) && ratio >= 1.05)
            || (team_tanks >= if self.is_team_mode { 44 } else { 24 } && seen_et <= 4);
        let blind_ok = seen_et > 0 || team_tanks >= if self.is_team_mode { 34 } else { 22 };

        if (strong_enough && blind_ok && ratio >= params.strike_advantage)
            || battle_won_push || ally_called || broken_wave_push || late_decisive || max_army_push
        {
            self.mode = StrategyMode::PincerAssault;
            self.mode_since_tick = tick;
            self.pincer_committed = false;
            self.pincer_target = Some(self.pick_pincer_target(obs));
        }
    }

    fn pick_pincer_target(&self, obs: &BotObservation<'_>) -> Pt {
        let enemy_tanks: Vec<_> = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).collect();
        if enemy_tanks.len() >= 3 {
            let n = enemy_tanks.len() as f32;
            return (enemy_tanks.iter().map(|e| e.x).sum::<f32>() / n, enemy_tanks.iter().map(|e| e.z).sum::<f32>() / n);
        }
        if let Some(b) = self.enemy_buildings.values().min_by_key(|b| match b.kind {
            BuildingKind::Factory => 0,
            BuildingKind::Helipad => 1,
            BuildingKind::Barracks => 2,
            _ => 3,
        }) {
            return (b.x, b.z);
        }
        if let Some((pt, t)) = self.ally_attack_ping {
            if obs.tick.saturating_sub(t) <= 300 {
                return pt;
            }
        }
        self.enemy_base_guess
    }

    /// Returns true if `unit_id` hasn't been ordered within `cooldown_ticks`.
    #[inline]
    pub fn can_order(&self, unit_id: u32, tick: u32, cooldown_ticks: u32) -> bool {
        self.unit_last_cmd_tick
            .get(&unit_id)
            .is_none_or(|&last| tick.saturating_sub(last) >= cooldown_ticks)
    }

    pub fn mark_ordered(&mut self, ids: &[u32], tick: u32) {
        for &id in ids {
            self.unit_last_cmd_tick.insert(id, tick);
        }
    }
}
