//! Persistent per-match tactical memory, enemy tracking, battle ledger, and strategic mode.
//! Uses exclusively `BTreeMap` / `BTreeSet` for 100% deterministic iteration.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{BuildingKind, MapPingKind, ProjectileKind, UnitKind, NEUTRAL_ID, SIM_TICK_HZ};

use crate::observe::{BotObservation, ObservedNoise};

use super::genes::Params;
use super::geom::{axis_progress, clamp_map, dist, dist_sq, lerp_pt, local_power, tank_centroid, Pt};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StrategyMode {
    #[default]
    Opening,
    CreepAmbush,
    PincerAssault,
    BaseDefense,
    Regroup,
}

#[derive(Debug, Clone, Copy)]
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

#[derive(Debug, Clone, Copy)]
pub struct EnemyBldgMemory {
    pub id: u32,
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub last_seen_tick: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct HeardContact {
    pub kind: ProjectileKind,
    pub x: f32,
    pub z: f32,
    pub tick: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct RaidMission {
    pub derrick_id: u32,
    pub target_x: f32,
    pub target_z: f32,
    pub flank_sign: f32,
    pub started_tick: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Memory {
    pub home: Option<Pt>,
    pub enemy_base_guess: Pt,
    pub is_team_mode: bool,
    pub teammate_rank: u8,

    pub mode: StrategyMode,
    pub mode_since_tick: u32,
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

    /// Synchronized pincer wing tracking.
    pub flank_sign: f32,
    pub pincer_target: Option<Pt>,
    pub pincer_wing_ids: BTreeSet<u32>,
    pub pincer_committed: bool,

    /// Surgical Derrick raid detachment.
    pub raid: Option<RaidMission>,
    pub raid_tank_ids: BTreeSet<u32>,
    pub raid_eng_id: Option<u32>,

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

    /// Exact opening QueueUnit counters (eliminates pre-Factory Infantry over-queuing!).
    pub opening_eng_queued: u8,
    pub opening_inf_queued: u8,
    /// Pre-queued opening counters & pending build guard `(engineer_id, issued_tick)`.
    pub pending_build_eng: Option<(u32, u32)>,
    pub base_threat: Option<Pt>,
    /// Short-lived reserve latch when a high-value stationary enemy cluster is in view for Artillery!
    pub saving_for_arty_until: u32,
}

impl Memory {
    pub fn record_admitted(&mut self, cmds: &[rts_sim::PlayerCommand]) {
        for cmd in cmds {
            if let rts_sim::PlayerCommand::QueueUnit { kind, .. } = cmd {
                if *kind == UnitKind::Engineer {
                    self.opening_eng_queued = self.opening_eng_queued.saturating_add(1);
                } else if *kind == UnitKind::Infantry {
                    self.opening_inf_queued = self.opening_inf_queued.saturating_add(1);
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
            obs.my_buildings
                .first()
                .map(|b| (b.x, b.z))
                .or_else(|| obs.my_units.first().map(|u| (u.x, u.z)))
                .unwrap_or((obs.map_width as f32 * 0.2, obs.map_height as f32 * 0.2))
        })
    }

    pub fn refresh(&mut self, obs: &BotObservation<'_>, params: &Params) {
        let tick = obs.tick;
        let mw = obs.map_width as f32;
        let mh = obs.map_height as f32;

        // 1. Initialize home, mirror enemy guess, and 2v2 teammate rank deterministically.
        if self.home.is_none() {
            let h = obs
                .my_units
                .first()
                .map(|u| (u.x, u.z))
                .or_else(|| obs.my_buildings.first().map(|b| (b.x, b.z)))
                .unwrap_or((mw * 0.2, mh * 0.2));
            self.home = Some(h);
            self.enemy_base_guess = clamp_map(obs, mw - h.0, mh - h.1, 16.0);
            self.hold_frac = params.hold_line_frac;
            self.flank_sign = if obs.player_id % 2 == 0 { 1.0 } else { -1.0 };
        }

        // Detect 2v2 / team mode from ally units/buildings.
        let mut ally_ids: BTreeSet<u8> = BTreeSet::new();
        for u in &obs.ally_units {
            ally_ids.insert(u.owner);
        }
        for b in &obs.ally_buildings {
            ally_ids.insert(b.owner);
        }
        if !ally_ids.is_empty() {
            self.is_team_mode = true;
            self.teammate_rank = ally_ids.iter().filter(|&&id| id < obs.player_id).count() as u8;
            // In 2v2, Teammate 0 defaults to +1 flank, Teammate 1 to -1 flank for automatic double-envelopment!
            if self.mode == StrategyMode::Opening {
                self.flank_sign = if self.teammate_rank % 2 == 0 { 1.0 } else { -1.0 };
            }
        }

        // 2. Refresh live enemy unit tracks (heading, speed, stationary duration).
        for eu in &obs.enemy_units {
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
                self.enemy_units.insert(
                    eu.id,
                    EnemyUnitTrack {
                        id: eu.id,
                        kind: eu.kind,
                        x: eu.x,
                        z: eu.z,
                        vx: 0.0,
                        vz: 0.0,
                        heading: None,
                        hp: eu.hp,
                        last_seen_tick: tick,
                        stationary_ticks: 0,
                    },
                );
            }
        }
        // Expire stale enemy unit tracks (> 12s unseen or where we now have live vision and they're gone).
        let live_enemy_ids: BTreeSet<u32> = obs.enemy_units.iter().map(|u| u.id).collect();
        self.enemy_units.retain(|id, tr| {
            if live_enemy_ids.contains(id) {
                return true;
            }
            if tick.saturating_sub(tr.last_seen_tick) > 240 {
                return false;
            }
            // If we currently see the spot and the unit is gone, drop it.
            obs.fow_at(tr.x, tr.z) != rts_sim::types::FowState::Visible
        });

        // 3. Refresh remembered enemy production buildings & update enemy_base_guess.
        let live_eb_ids: BTreeSet<u32> = obs.enemy_buildings.iter().map(|b| b.id).collect();
        for eb in &obs.enemy_buildings {
            if eb.kind.is_production() {
                self.enemy_buildings.insert(
                    eb.id,
                    EnemyBldgMemory {
                        id: eb.id,
                        kind: eb.kind,
                        x: eb.x,
                        z: eb.z,
                        last_seen_tick: tick,
                    },
                );
            }
        }
        self.enemy_buildings.retain(|id, mem_b| {
            live_eb_ids.contains(id)
                || obs.fow_at(mem_b.x, mem_b.z) != rts_sim::types::FowState::Visible
        });
        if let Some(first_eb) = self.enemy_buildings.values().next() {
            let (mut sx, mut sz, mut n) = (0.0_f32, 0.0_f32, 0.0_f32);
            for b in self.enemy_buildings.values() {
                sx += b.x;
                sz += b.z;
                n += 1.0;
            }
            if n > 0.0 {
                self.enemy_base_guess = (sx / n, sz / n);
            } else {
                self.enemy_base_guess = (first_eb.x, first_eb.z);
            }
        }

        // Expire old noises (> 4s).
        self.heard_noises
            .retain(|n| tick.saturating_sub(n.tick) <= 80);

        // 4. Read team pings (2v2 coordination).
        self.ally_attack_ping = None;
        self.ally_defend_ping = None;
        for p in &obs.team_pings {
            if p.player_id == obs.player_id {
                continue;
            }
            match p.kind {
                MapPingKind::Attack => {
                    if self.ally_attack_ping.is_none_or(|(_, t)| p.tick > t) {
                        self.ally_attack_ping = Some(((p.x, p.z), p.tick));
                    }
                }
                MapPingKind::Defend => {
                    if self.ally_defend_ping.is_none_or(|(_, t)| p.tick > t) {
                        self.ally_defend_ping = Some(((p.x, p.z), p.tick));
                    }
                }
                _ => {}
            }
        }

        // 5. Prune dead unit IDs from caches & update battle kill ledger.
        let my_alive: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        let my_tanks_now: BTreeSet<u32> = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank)
            .map(|u| u.id)
            .collect();
        let lost_this_step = self
            .my_prev_tank_ids
            .iter()
            .filter(|id| !my_tanks_now.contains(id))
            .count() as f32;
        self.my_prev_tank_ids = my_tanks_now;

        let mut fresh_tank_scrap = 0.0_f32;
        for s in &obs.visible_scrap {
            if s.credit_value >= 180 && self.seen_scrap_ids.insert(s.id) {
                fresh_tank_scrap += 1.0;
            }
        }
        // Decay recent battle counters slowly (~60s half-life) and add newly inferred kills.
        self.enemy_tanks_killed_recent =
            (self.enemy_tanks_killed_recent * 0.992 + (fresh_tank_scrap - lost_this_step).max(0.0))
                .min(25.0);
        self.my_tanks_lost_recent = (self.my_tanks_lost_recent * 0.992 + lost_this_step).min(25.0);

        self.unit_last_cmd_tick.retain(|id, _| my_alive.contains(id));
        self.last_hf_tick.retain(|id, _| my_alive.contains(id));
        self.prev_inf_hp.retain(|id, _| my_alive.contains(id));
        self.eng_derrick_target.retain(|id, _| my_alive.contains(id));
        self.spotter_ids.retain(|id| my_alive.contains(id));
        self.flank_watcher_ids.retain(|id| my_alive.contains(id));
        self.pincer_wing_ids.retain(|id| my_alive.contains(id));
        self.raid_tank_ids.retain(|id| my_alive.contains(id));
        if self.raid_eng_id.is_some_and(|id| !my_alive.contains(&id)) {
            self.raid_eng_id = None;
        }
        if let Some((eid, issued)) = self.pending_build_eng {
            if !my_alive.contains(&eid) || tick.saturating_sub(issued) > 180 {
                self.pending_build_eng = None;
            }
        }

        // 6. Update estimated enemy tank strength (symmetric economy prior + live sightings - confirmed kills).
        let sec = tick as f32 / SIM_TICK_HZ as f32;
        let team_scale = if self.is_team_mode { 2.0 } else { 1.0 };
        let prior_tanks = if sec < 170.0 {
            0.0
        } else {
            ((sec - 170.0) / 20.0 * team_scale).min(26.0 * team_scale)
        };
        let seen_enemy_tanks = self
            .enemy_units
            .values()
            .filter(|e| e.kind == UnitKind::Tank)
            .count() as f32;
        let prior_adj = (prior_tanks - self.enemy_tanks_killed_recent * 0.85).max(0.0);
        if seen_enemy_tanks > self.est_enemy_tanks {
            self.est_enemy_tanks = seen_enemy_tanks;
        } else {
            let target_est = seen_enemy_tanks.max(prior_adj * 0.72);
            self.est_enemy_tanks = self.est_enemy_tanks * 0.94 + target_est * 0.06;
        }

        // 7. Detect threats near own/ally production buildings.
        self.base_threat = self.detect_base_threat(obs);

        // 8. Update strategic mode & methodical territorial creep!
        self.update_strategy(obs, params);

        // 9. Update surgical Derrick raid detachment.
        self.update_raid_mission(obs, params);
    }

    fn detect_base_threat(&self, obs: &BotObservation<'_>) -> Option<Pt> {
        let mut closest: Option<(f32, Pt)> = None;
        for b in obs.my_buildings.iter().chain(obs.ally_buildings.iter()) {
            if !b.kind.is_production() {
                continue;
            }
            for eu in &obs.enemy_units {
                let d2 = dist_sq(b.x, b.z, eu.x, eu.z);
                if d2 <= 56.0 * 56.0 {
                    let prio_d2 = if eu.kind == UnitKind::Tank {
                        d2 * 0.5
                    } else {
                        d2
                    };
                    if closest.is_none_or(|c| prio_d2 < c.0) {
                        closest = Some((prio_d2, (eu.x, eu.z)));
                    }
                }
            }
        }
        closest.map(|c| c.1)
    }

    fn update_strategy(&mut self, obs: &BotObservation<'_>, params: &Params) {
        let tick = obs.tick;
        let home = self.home_pt(obs);
        let enemy = self.enemy_base_guess;

        let my_tanks: Vec<_> = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
            .collect();
        let ally_tanks_n = obs
            .ally_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
            .count();
        let team_tanks = my_tanks.len() + ally_tanks_n;
        let my_healthy_tanks = my_tanks
            .iter()
            .filter(|u| u.hp >= u.max_hp * params.dock_hp_frac)
            .count();

        // Check base defense first.
        if self.base_threat.is_some() && !my_tanks.is_empty() {
            let near_threat_enemies = self
                .base_threat
                .map(|(tx, tz)| {
                    obs.enemy_units
                        .iter()
                        .filter(|e| dist_sq(e.x, e.z, tx, tz) <= 45.0 * 45.0)
                        .count()
                })
                .unwrap_or(0);
            if near_threat_enemies >= 2
                || obs
                    .enemy_units
                    .iter()
                    .any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, home.0, home.1) < 62.0 * 62.0)
            {
                if self.mode != StrategyMode::BaseDefense {
                    self.mode = StrategyMode::BaseDefense;
                    self.mode_since_tick = tick;
                    self.pincer_committed = false;
                }
                return;
            }
        }

        // Still in opening until we have at least 4 team Tanks (prevents early 2-Tank feeding!).
        let has_factory = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
        let min_exit_opening = if self.is_team_mode { 6 } else { 3 };
        if !has_factory || team_tanks < min_exit_opening {
            self.mode = StrategyMode::Opening;
            return;
        }

        if self.mode == StrategyMode::Opening || self.mode == StrategyMode::BaseDefense {
            self.mode = StrategyMode::CreepAmbush;
            self.mode_since_tick = tick;
        }

        // Regroup timer expiration.
        if self.mode == StrategyMode::Regroup {
            if tick >= self.regroup_until_tick {
                self.mode = StrategyMode::CreepAmbush;
                self.mode_since_tick = tick;
            }
            return;
        }

        // Compute local power balance around our tank centroid.
        let (cx, cz) = tank_centroid(&my_tanks).unwrap_or_else(|| lerp_pt(home, enemy, self.hold_frac));
        let friendly_local = local_power(obs, cx, cz, 56.0, true);
        let enemy_local = local_power(obs, cx, cz, 62.0, false);

        // Retreat check: if severely outnumbered locally, pull back into ambush/regroup!
        let winning_globally = team_tanks as f32 >= (self.est_enemy_tanks * 1.25).max(8.0);
        let eff_retreat = if winning_globally {
            params.retreat_ratio * 1.18
        } else {
            params.retreat_ratio
        };
        if enemy_local > 6.0 && enemy_local > friendly_local * eff_retreat {
            self.mode = StrategyMode::Regroup;
            self.mode_since_tick = tick;
            self.regroup_until_tick = tick + 160;
            self.pincer_committed = false;
            self.pincer_wing_ids.clear();
            let step_f = params.creep_step_pct as f32 * 0.01;
            self.hold_frac = (self.hold_frac - step_f).max(params.hold_line_frac * 0.9);
            return;
        }

        // Methodical territorial creep while in CreepAmbush!
        if self.mode == StrategyMode::CreepAmbush {
            // Creep forward every 30s once we have a real army (>= 6 Tanks in 1v1, >= 10 in 2v2)
            // and no heavy enemy blob blocking us.
            let front_tanks = my_tanks
                .iter()
                .filter(|t| axis_progress((t.x, t.z), home, enemy) >= self.hold_frac - 0.14)
                .count();
            // Cap forward creep more conservatively on small 192 maps and until army is dominant!
            let creep_min_tanks = if self.is_team_mode { 14 } else { 8 };
            if tick.saturating_sub(self.last_creep_tick) >= 640
                && team_tanks >= creep_min_tanks
                && front_tanks >= 4
                && enemy_local <= friendly_local * 0.80
            {
                let max_creep = if obs.map_width <= 192 {
                    if team_tanks >= 12 { 0.62 } else { 0.52 }
                } else if team_tanks >= 12 {
                    0.70
                } else {
                    0.58
                };
                let step_f = params.creep_step_pct as f32 * 0.01;
                self.hold_frac = (self.hold_frac + step_f).min(max_creep);
                self.last_creep_tick = tick;
            }

            // Decide whether to launch a Synchronized Pincer Assault!
            let min_strike_tanks = if self.is_team_mode { 20 } else { 11 };
            let strong_enough = team_tanks >= min_strike_tanks
                && my_healthy_tanks >= if self.is_team_mode { 8 } else { 9 };
            let ratio = team_tanks as f32 / self.est_enemy_tanks.max(5.0);
            let battle_won_push =
                self.enemy_tanks_killed_recent >= 3.0
                    && my_healthy_tanks >= if self.is_team_mode { 7 } else { 6 }
                    && enemy_local <= friendly_local * 0.78;
            let ally_called = self.is_team_mode
                && team_tanks >= 16
                && my_healthy_tanks >= 7
                && self
                    .ally_attack_ping
                    .is_some_and(|(_, t)| tick.saturating_sub(t) <= 240);
            let late_decisive = tick >= 14_000 && team_tanks >= if self.is_team_mode { 24 } else { 12 };

            if (strong_enough && ratio >= params.strike_advantage)
                || battle_won_push
                || ally_called
                || late_decisive
            {
                self.mode = StrategyMode::PincerAssault;
                self.mode_since_tick = tick;
                self.pincer_committed = false;
                self.pincer_target = Some(self.pick_pincer_target(obs));
            }
        } else if self.mode == StrategyMode::PincerAssault {
            // Refresh pincer target toward live enemy cluster or remembered base.
            self.pincer_target = Some(self.pick_pincer_target(obs));
            if my_healthy_tanks < 4 && ally_tanks_n < 5 {
                self.mode = StrategyMode::CreepAmbush;
                self.mode_since_tick = tick;
                self.pincer_committed = false;
                self.pincer_wing_ids.clear();
            }
        }
    }

    fn pick_pincer_target(&self, obs: &BotObservation<'_>) -> Pt {
        // 1. Live enemy Tank centroid (if >= 3 visible).
        let enemy_tanks: Vec<_> = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Tank)
            .collect();
        if enemy_tanks.len() >= 3 {
            let sx: f32 = enemy_tanks.iter().map(|e| e.x).sum();
            let sz: f32 = enemy_tanks.iter().map(|e| e.z).sum();
            let n = enemy_tanks.len() as f32;
            return (sx / n, sz / n);
        }
        // 2. Remembered enemy Factory / Barracks.
        if let Some(fac) = self
            .enemy_buildings
            .values()
            .find(|b| b.kind == BuildingKind::Factory)
        {
            return (fac.x, fac.z);
        }
        if let Some(b) = self.enemy_buildings.values().next() {
            return (b.x, b.z);
        }
        // 3. Ally attack ping in 2v2.
        if let Some((pt, t)) = self.ally_attack_ping {
            if obs.tick.saturating_sub(t) <= 300 {
                return pt;
            }
        }
        self.enemy_base_guess
    }

    fn update_raid_mission(&mut self, obs: &BotObservation<'_>, params: &Params) {
        let tick = obs.tick;
        // Cancel raid if defending base, regrouping, or target derrick is now ours!
        if matches!(
            self.mode,
            StrategyMode::Opening | StrategyMode::BaseDefense | StrategyMode::Regroup
        ) {
            self.raid = None;
            self.raid_tank_ids.clear();
            self.raid_eng_id = None;
            return;
        }

        if let Some(r) = self.raid {
            let still_hostile = obs
                .oil_derricks
                .iter()
                .find(|d| d.id == r.derrick_id)
                .is_some_and(|d| d.team != obs.team_id);
            let expired = tick.saturating_sub(r.started_tick) > 2400;
            // Abort if heavy enemy tanks guard that derrick (>= 4 tanks).
            let heavy_guard = self
                .enemy_units
                .values()
                .filter(|e| {
                    e.kind == UnitKind::Tank && dist_sq(e.x, e.z, r.target_x, r.target_z) < 42.0 * 42.0
                })
                .count()
                >= 4;
            if !still_hostile || expired || heavy_guard {
                self.raid = None;
                self.raid_tank_ids.clear();
                self.raid_eng_id = None;
            }
            return;
        }

        // Launch a surgical Derrick steal when we have enough Tanks and spot an undefended enemy/neutral Derrick!
        let my_healthy_tanks: Vec<_> = obs
            .my_units
            .iter()
            .filter(|u| {
                u.kind == UnitKind::Tank
                    && !u.is_docked()
                    && u.hp >= u.max_hp * 0.65
                    && !self.pincer_wing_ids.contains(&u.id)
            })
            .collect();
        let my_eng_count = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Engineer)
            .count();
        if my_healthy_tanks.len() < params.raid_min_tanks || my_eng_count < 2 {
            return;
        }

        // In 2v2, require solid team mass before detaching a raid squad so we never weaken the main fight!
        let team_tanks_now = my_healthy_tanks.len()
            + obs
                .ally_units
                .iter()
                .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
                .count();
        if self.is_team_mode
            && (team_tanks_now < 18
                || (self.teammate_rank == 0 && my_healthy_tanks.len() < params.raid_min_tanks + 4))
        {
            return;
        }

        let home = self.home_pt(obs);
        let enemy = self.enemy_base_guess;
        let best_derrick = obs
            .oil_derricks
            .iter()
            .filter(|d| d.team != obs.team_id)
            .filter(|d| {
                // Must not be heavily guarded by recently seen enemy tanks.
                let guards = self
                    .enemy_units
                    .values()
                    .filter(|e| {
                        e.kind == UnitKind::Tank && dist_sq(e.x, e.z, d.x, d.z) < 44.0 * 44.0
                    })
                    .count();
                guards <= 1
            })
            .min_by(|a, b| {
                // Prefer neutral or enemy derricks closest to midline / off-center flanks!
                let score = |d: &&crate::observe::ObservedBuilding| {
                    let d_home = dist(d.x, d.z, home.0, home.1);
                    let d_enemy = dist(d.x, d.z, enemy.0, enemy.1);
                    let neutral_bonus = if d.team == NEUTRAL_ID { -35.0 } else { 0.0 };
                    d_home - d_enemy * 0.25 + neutral_bonus
                };
                score(a).total_cmp(&score(b))
            });

        if let Some(d) = best_derrick {
            // Pick 2 closest healthy tanks (3 if >= 12 tanks) for the raid detachment.
            let raid_n = if my_healthy_tanks.len() >= 12 { 3 } else { 2 };
            let mut sorted = my_healthy_tanks;
            sorted.sort_by(|a, b| {
                dist_sq(a.x, a.z, d.x, d.z).total_cmp(&dist_sq(b.x, b.z, d.x, d.z))
            });
            for t in sorted.into_iter().take(raid_n) {
                self.raid_tank_ids.insert(t.id);
            }
            // Pick closest non-home engineer to accompany and capture!
            let eng = obs
                .my_units
                .iter()
                .filter(|u| u.kind == UnitKind::Engineer)
                .min_by(|a, b| {
                    dist_sq(a.x, a.z, d.x, d.z).total_cmp(&dist_sq(b.x, b.z, d.x, d.z))
                });
            self.raid_eng_id = eng.map(|e| e.id);
            self.raid = Some(RaidMission {
                derrick_id: d.id,
                target_x: d.x,
                target_z: d.z,
                flank_sign: -self.flank_sign,
                started_tick: tick,
            });
        }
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
