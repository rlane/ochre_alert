//! Combined-arms unit micro-controllers (Engineer, Infantry, Tank, Helicopter).
//!
//! Strictly consumes FoW-filtered [`BotObservation`] and emits prioritized [`PlayerCommand`]s.
//! Owned exclusively by **Gemini Hydrogen High** (`hydrogen-high`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use rts_sim::vars::{defaults, DefaultStats};
use rts_sim::types::{
    BuildingKind, PlayerCommand, TerrainCell, UnitKind, NEUTRAL_ID,
};

use crate::apm::CommandPriority;
use crate::genome::BotGenome;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::planner::{
    desired_next_building, find_build_site, pick_exploration_target, TechFocus, ThreatIntel,
};

/// Tracks an in-flight `BuildOrder` (remember: site is NOT reserved until Engineer arrives!).
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct PendingBuild {
    pub engineer_id: u32,
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub issued_tick: u32,
}

/// Persistent tactical memory for a single bot across decision ticks.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct TacticalMemory {
    pub home_pos: Option<(f32, f32)>,
    pub pending_build: Option<PendingBuild>,
    pub build_retry_count: u32,
    pub rallied_buildings: Vec<u32>,
    /// Per-building FIFO queue tracking so we never double-queue Engineers/Units.
    pub pending_queues: BTreeMap<u32, VecDeque<UnitKind>>,
    /// Helicopters currently returning to / reloading at a friendly Helipad.
    pub reloading_helis: BTreeSet<u32>,
    /// Last-seen positions & kinds of enemy production buildings (remembered even in shroud).
    pub remembered_enemy_kinds: Vec<(f32, f32, BuildingKind)>,
    /// Cached `(x, z)` list of remembered enemy production buildings for planner queries.
    pub remembered_enemy_buildings: Vec<(f32, f32)>,
    /// Civilian building IDs recently observed firing garrisoned enemy shots (`id -> last_seen_tick`).
    pub contested_civ_buildings: BTreeMap<u32, u32>,
    /// Committed exploration/attack sector so armies don't oscillate mid-march.
    pub committed_sector: Option<(f32, f32, u32)>,
    /// Designated early forward scout / tank-spotter Infantry ID.
    pub scout_unit_id: Option<u32>,
    /// Dedicated pre-T2 perimeter observer Infantry ID (spots mass rushes early).
    pub observer_unit_id: Option<u32>,
    /// Units already released into an active combined-arms assault wave.
    pub committed_attackers: BTreeSet<u32>,
    pub wave_state_tick: u32,
    pub wave_regroup_until_tick: u32,
    pub recent_enemy_inf_peak: usize,
    pub recent_enemy_inf_tick: u32,
    pub recent_advancing_inf_tick: u32,
    pub t2_online_tick: Option<u32>,
    /// Cooldown tick per unit ID to avoid spamming redundant orders every tick.
    pub last_order_tick: BTreeMap<u32, u32>,
    pub last_inf_group_cmd_tick: u32,
    pub last_tank_group_cmd_tick: u32,
    pub scout_phase: u32,
}

impl TacticalMemory {
    /// Updates `home_pos`, prunes dead units/reloads, refreshes enemy memory, and releases waves.
    pub fn refresh(&mut self, obs: &BotObservation<'_>, genome: &BotGenome) {
        // 1. Anchor home_pos to own production building, Engineer, or teammate building.
        if let Some(b) = obs.my_buildings.first() {
            self.home_pos = Some((b.x, b.z));
        } else if self.home_pos.is_none()
            || obs.my_units.iter().any(|u| u.kind == UnitKind::Engineer)
        {
            if let Some(eng) = obs.my_units.iter().find(|u| u.kind == UnitKind::Engineer) {
                if obs.my_buildings.is_empty() || self.home_pos.is_none() {
                    self.home_pos = Some((eng.x, eng.z));
                }
            } else if let Some(ally_b) = obs.ally_buildings.first() {
                self.home_pos = Some((ally_b.x, ally_b.z));
            }
        }

        // 2. Clear pending_build once foundation spawns, Engineer dies, Engineer becomes idle after
        //    arriving without enough credits/clear site, or build times out.
        if let Some(pb) = self.pending_build {
            let eng_opt = obs.my_units.iter().find(|u| u.id == pb.engineer_id);
            let foundation_spawned = obs.my_buildings.iter().any(|b| {
                b.kind == pb.kind && dist_sq(b.x, b.z, pb.x, pb.z) < 9.0 * 9.0
            });
            let arrived_failed = eng_opt.is_some_and(|e| {
                !e.is_busy && obs.tick.saturating_sub(pb.issued_tick) >= 18
            });
            let timed_out = obs.tick.saturating_sub(pb.issued_tick) > 200;
            if foundation_spawned {
                self.pending_build = None;
                self.build_retry_count = 0;
            } else if eng_opt.is_none() || arrived_failed || timed_out {
                self.pending_build = None;
                self.build_retry_count = self.build_retry_count.wrapping_add(1);
            }
        }

        // 3. Prune reloading_helis once reloaded to full rockets or destroyed
        self.reloading_helis.retain(|&hid| {
            obs.my_units
                .iter()
                .find(|u| u.id == hid)
                .is_some_and(|u| u.rocket_count < defaults().helicopter.max_rockets)
        });

        // 4. Prune dead units periodically
        if obs.tick.is_multiple_of(100) {
            let alive: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
            self.last_order_tick.retain(|id, _| alive.contains(id));
        }
        if let Some(sid) = self.scout_unit_id {
            if !obs
                .my_units
                .iter()
                .any(|u| u.id == sid && u.kind == UnitKind::Infantry)
            {
                self.scout_unit_id = None;
            }
        }
        if let Some(oid) = self.observer_unit_id {
            if !obs
                .my_units
                .iter()
                .any(|u| u.id == oid && u.kind == UnitKind::Infantry)
            {
                self.observer_unit_id = None;
            }
        }

        // 5. Record visible enemy production buildings in memory, and remove cleared ones in live vision
        for eb in &obs.enemy_buildings {
            if eb.kind.is_production()
                && !self
                    .remembered_enemy_kinds
                    .iter()
                    .any(|&(rx, rz, _)| dist_sq(rx, rz, eb.x, eb.z) < 8.0 * 8.0)
            {
                self.remembered_enemy_kinds.push((eb.x, eb.z, eb.kind));
            }
        }
        self.remembered_enemy_kinds.retain(|&(rx, rz, _)| {
            if obs.fow_at(rx, rz) != rts_sim::FowState::Visible {
                return true;
            }
            obs.enemy_buildings
                .iter()
                .any(|eb| eb.kind.is_production() && dist_sq(eb.x, eb.z, rx, rz) < 9.0 * 9.0)
        });
        self.remembered_enemy_buildings = self
            .remembered_enemy_kinds
            .iter()
            .map(|&(x, z, _)| (x, z))
            .collect();

        // 5b. Track civilian buildings observed housing revealed enemy fire or damaged in combat
        for e in &obs.enemy_units {
            if e.is_garrisoned() {
                if let Some(civ) = obs
                    .civilian_buildings
                    .iter()
                    .find(|c| c.team != obs.team_id && dist_sq(e.x, e.z, c.x, c.z) < 6.5 * 6.5)
                {
                    self.contested_civ_buildings.insert(civ.id, obs.tick);
                }
            }
        }
        for c in &obs.civilian_buildings {
            if c.team != obs.team_id
                && c.hp < c.max_hp * 0.92
                && obs.fow_at(c.x, c.z) == rts_sim::FowState::Visible
            {
                self.contested_civ_buildings.insert(c.id, obs.tick);
            }
        }
        self.contested_civ_buildings.retain(|&cid, seen_tick| {
            obs.tick.saturating_sub(*seen_tick) <= 500
                && obs
                    .civilian_buildings
                    .iter()
                    .any(|c| c.id == cid && c.team != obs.team_id)
        });

        // 6. Advance committed exploration sector only once scouted/cleared or timed out
        if let Some((sx, sz, set_tick)) = self.committed_sector {
            let cleared = obs.fow_at(sx, sz) == rts_sim::FowState::Visible
                && !obs
                    .enemy_buildings
                    .iter()
                    .any(|eb| eb.kind.is_production() && dist_sq(eb.x, eb.z, sx, sz) < 26.0 * 26.0)
                && !obs
                    .enemy_units
                    .iter()
                    .any(|eu| dist_sq(eu.x, eu.z, sx, sz) < 22.0 * 22.0);
            let timed_out = obs.tick.saturating_sub(set_tick) > 420;
            if cleared || timed_out {
                self.committed_sector = None;
                self.scout_phase = self.scout_phase.wrapping_add(1);
            }
        }
        if self.committed_sector.is_none() {
            let (hx, hz) = self.home(obs);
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

        // 7. Wire up rush memory + early own-half Derrick scout & enemy-perimeter observer!
        let (hx, hz) = self.home(obs);
        let w = obs.map_width as f32;
        let h = obs.map_height as f32;
        let opp_x = (w - hx).clamp(12.0, w - 12.0);
        let opp_z = (h - hz).clamp(12.0, h - 12.0);

        let mut live_enemy_inf = 0usize;
        let mut live_enemy_eng = 0usize;
        let mut live_enemy_inf_mid_or_home = 0usize;
        let mut near_home_hostiles = 0usize;
        let mut near_home_heavy = false;
        for e in &obs.enemy_units {
            match e.kind {
                UnitKind::Infantry => {
                    live_enemy_inf += 1;
                    if dist_sq(e.x, e.z, hx, hz) < dist_sq(e.x, e.z, opp_x, opp_z) * 1.15 {
                        live_enemy_inf_mid_or_home += 1;
                    }
                }
                UnitKind::Engineer => live_enemy_eng += 1,
                _ => {}
            }
            if e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, hx, hz) < 44.0 * 44.0 {
                near_home_hostiles += 1;
                if matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter) {
                    near_home_heavy = true;
                }
            }
        }
        let enemy_has_t2_now = obs
            .enemy_buildings
            .iter()
            .any(|b| matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad))
            || self
                .remembered_enemy_kinds
                .iter()
                .any(|&(_, _, k)| matches!(k, BuildingKind::Factory | BuildingKind::Helipad))
            || obs
                .enemy_units
                .iter()
                .any(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter));
        let my_inf_alive_cnt = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Infantry)
            .count();
        let own_bldg_hit = obs
            .my_buildings
            .iter()
            .any(|b| b.is_complete() && b.hp < b.max_hp * 0.92);
        let advancing_rush_now = !enemy_has_t2_now
            && (live_enemy_inf_mid_or_home >= 4
                || (near_home_hostiles >= 5 && !near_home_heavy)
                || (own_bldg_hit && near_home_hostiles >= 2));
        let confirmed_inf_rush = advancing_rush_now
            || (!enemy_has_t2_now
                && obs.tick < 3000
                && (live_enemy_inf >= 9 || (live_enemy_inf >= 7 && live_enemy_eng <= 1)));
        let enemies_within_70 = obs
            .enemy_units
            .iter()
            .any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, hx, hz) < 70.0 * 70.0);
        if enemy_has_t2_now {
            self.recent_enemy_inf_peak = 0;
            self.recent_advancing_inf_tick = 0;
        } else if advancing_rush_now {
            let latch_val = live_enemy_inf.max(live_enemy_inf_mid_or_home + 3).max(8);
            if latch_val >= self.recent_enemy_inf_peak {
                self.recent_enemy_inf_peak = latch_val;
            }
            self.recent_enemy_inf_tick = obs.tick;
            self.recent_advancing_inf_tick = obs.tick;
        } else if confirmed_inf_rush {
            let latch_val = live_enemy_inf.max(7);
            if latch_val >= self.recent_enemy_inf_peak {
                self.recent_enemy_inf_peak = latch_val;
                self.recent_enemy_inf_tick = obs.tick;
            }
        } else if self.recent_enemy_inf_peak > 0
            && ((!self.advancing_rush_active(obs.tick)
                && !enemies_within_70
                && obs.tick.saturating_sub(self.recent_enemy_inf_tick) > 250)
                || obs.tick.saturating_sub(self.recent_enemy_inf_tick) > 900
                || (!enemies_within_70
                    && my_inf_alive_cnt >= 9
                    && obs.tick.saturating_sub(self.recent_enemy_inf_tick) > 350))
        {
            self.recent_enemy_inf_peak = 0;
        }

        let home_under_attack = near_home_hostiles >= 2 || near_home_heavy || own_bldg_hit;
        let has_t2_early = obs
            .my_buildings
            .iter()
            .any(|b| matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad) && b.is_complete());
        if has_t2_early || enemy_has_t2_now || obs.tick >= 2600 {
            self.observer_unit_id = None;
        }

        // Scout #1 goes out IMMEDIATELY on Infantry #1 (t~32s) to reveal all own-half natural Derricks!
        if self.scout_unit_id.is_none() && !home_under_attack && !self.advancing_rush_active(obs.tick) {
            let inf_list: Vec<&ObservedUnit> = obs
                .my_units
                .iter()
                .filter(|u| {
                    u.kind == UnitKind::Infantry
                        && !u.is_garrisoned()
                        && !u.is_fortified()
                        && self.observer_unit_id != Some(u.id)
                        && !self.committed_attackers.contains(&u.id)
                })
                .collect();
            let min_inf_for_scout = if has_t2_early { 3 } else { 1 };
            if inf_list.len() >= min_inf_for_scout {
                let cx = w * 0.5;
                let cz = h * 0.5;
                if let Some(scout) = inf_list
                    .iter()
                    .min_by(|a, b| dist_sq(a.x, a.z, cx, cz).total_cmp(&dist_sq(b.x, b.z, cx, cz)))
                {
                    self.scout_unit_id = Some(scout.id);
                }
            }
        }
        // Observer #1 goes out on Infantry #2 (~t=35s) once to cover the main enemy lane & recall at t=130s/enemy T2!
        if !has_t2_early
            && !enemy_has_t2_now
            && obs.tick < 1100
            && self.observer_unit_id.is_none()
            && self.scout_unit_id.is_some()
            && !home_under_attack
            && !self.advancing_rush_active(obs.tick)
            && my_inf_alive_cnt >= 2
        {
            if let Some(obs_inf) = obs
                .my_units
                .iter()
                .filter(|u| {
                    u.kind == UnitKind::Infantry
                        && !u.is_garrisoned()
                        && !u.is_fortified()
                        && self.scout_unit_id != Some(u.id)
                        && !self.committed_attackers.contains(&u.id)
                })
                .min_by(|a, b| dist_sq(a.x, a.z, opp_x, opp_z).total_cmp(&dist_sq(b.x, b.z, opp_x, opp_z)))
            {
                self.observer_unit_id = Some(obs_inf.id);
            }
        }

        // 8. Per-wave reserve release (prevents 1-by-1 trickle feeding!)
        let alive_ids: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        self.committed_attackers.retain(|id| alive_ids.contains(id));

        let mut reserve_ids: Vec<u32> = Vec::new();
        let mut reserve_power = 0usize;
        let mut reserve_tanks = 0usize;
        for u in &obs.my_units {
            if self.committed_attackers.contains(&u.id)
                || u.is_garrisoned()
                || self.scout_unit_id == Some(u.id)
                || self.observer_unit_id == Some(u.id)
            {
                continue;
            }
            match u.kind {
                UnitKind::Infantry => {
                    reserve_ids.push(u.id);
                    reserve_power += 1;
                }
                UnitKind::Tank => {
                    reserve_ids.push(u.id);
                    reserve_power += 3;
                    reserve_tanks += 1;
                }
                UnitKind::Helicopter if u.rocket_count > 0 => {
                    reserve_ids.push(u.id);
                    reserve_power += 3;
                }
                _ => {}
            }
        }

        let has_factory = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
        let has_helipad = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
        let has_t2 = has_factory || has_helipad;
        if has_t2 && self.t2_online_tick.is_none() {
            // Reset wave timer the moment T2 comes online so Tank #1 doesn't immediately
            // trigger `waited_long` and suicide alone!
            self.t2_online_tick = Some(obs.tick);
            self.wave_state_tick = obs.tick;
        }
        let committed_tanks_alive = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && self.committed_attackers.contains(&u.id))
            .count();
        let waited_long = obs.tick.saturating_sub(self.wave_state_tick)
            >= if has_factory {
                1900
            } else {
                genome.wave_max_wait_ticks
            };
        let near_cap = (obs.economy.unit_count as usize) * 4 >= (obs.economy.unit_cap as usize) * 3;
        let ally_under_attack = obs.enemy_units.iter().any(|e| {
            e.kind != UnitKind::Engineer
                && obs
                    .ally_buildings
                    .iter()
                    .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 46.0 * 46.0)
        });

        let enemy_has_air = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Helicopter)
            || obs
                .enemy_buildings
                .iter()
                .any(|b| b.kind == BuildingKind::Helipad)
            || self
                .remembered_enemy_kinds
                .iter()
                .any(|&(_, _, k)| k == BuildingKind::Helipad);
        let enemy_has_armor = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank)
            || obs
                .enemy_buildings
                .iter()
                .any(|b| b.kind == BuildingKind::Factory)
            || self
                .remembered_enemy_kinds
                .iter()
                .any(|&(_, _, k)| k == BuildingKind::Factory);
        let pure_air_enemy = enemy_has_air && !enemy_has_armor;

        // Never mark home defenders as committed_attackers when our own base is under attack
        // or while regrouping after an unfavorable forward engagement!
        let regroupping = obs.tick < self.wave_regroup_until_tick;
        let enough_for_wave = if home_under_attack || regroupping {
            false
        } else if !has_t2 {
            // Pre-T2 discipline: hold opening Infantry defensively (except designated scout!)
            // unless an ally is attacked or we massed a real counter-push (9+ power).
            (ally_under_attack && reserve_power >= 2)
                || reserve_power >= 9
                || (near_cap && reserve_power >= 4)
        } else if pure_air_enemy {
            // Against pure air raids, build a strong AA Infantry umbrella around 3+ Tanks
            // before pushing (never march small 2-Tank squads that Helis farm for 200cr scrap!).
            (ally_under_attack && reserve_power >= 4)
                || (reserve_tanks >= 3 && reserve_power >= 17)
                || reserve_tanks >= 4
                || (committed_tanks_alive >= 3 && reserve_power >= 7)
                || (near_cap && reserve_power >= 4)
                || (waited_long && reserve_tanks >= 2 && reserve_power >= 14)
        } else if !enemy_has_armor && !enemy_has_air && has_factory {
            // Early 2-Tank + 4-Inf mid-map/Derrick contest wave before enemy armor appears!
            (ally_under_attack && reserve_power >= 3)
                || (reserve_tanks >= 2 && reserve_power >= 10)
                || (committed_tanks_alive >= 2 && reserve_power >= 4)
                || (near_cap && reserve_power >= 3)
        } else {
            // Cohesive 3-Tank + 5-Inf combined-arms push (matches carbon_med / sonnet_high armor waves!)
            (ally_under_attack && reserve_power >= 4)
                || reserve_tanks >= 4
                || (reserve_tanks >= 3 && reserve_power >= 14)
                || (committed_tanks_alive >= 3 && reserve_power >= 5)
                || (near_cap && reserve_power >= 4)
                || (waited_long && reserve_tanks >= 3)
        };

        if enough_for_wave {
            for id in reserve_ids {
                self.committed_attackers.insert(id);
            }
            self.wave_state_tick = obs.tick;
        }

        // 9. Wire up wave_regroup_until_tick: disengage clearly outnumbered forward waves
        //    (>= 1.38x local enemy power outside <32t finishing siege) + lone-Tank recall.
        let mut fwd_units: Vec<&ObservedUnit> = Vec::new();
        let mut my_fwd_power = 0.0_f32;
        let mut fwd_heavy = 0usize;
        let mut sum_fx = 0.0_f32;
        let mut sum_fz = 0.0_f32;
        for u in &obs.my_units {
            if self.committed_attackers.contains(&u.id)
                && u.kind != UnitKind::Engineer
                && dist_sq(u.x, u.z, hx, hz) > 54.0 * 54.0
            {
                let hp_f = (u.hp / u.max_hp.max(1.0)).clamp(0.2, 1.0);
                let w = match u.kind {
                    UnitKind::Tank => {
                        fwd_heavy += 1;
                        4.2
                    }
                    UnitKind::Helicopter if u.rocket_count > 0 => {
                        fwd_heavy += 1;
                        4.0
                    }
                    UnitKind::Helicopter => 2.0,
                    _ => 1.0,
                };
                my_fwd_power += w * hp_f;
                sum_fx += u.x;
                sum_fz += u.z;
                fwd_units.push(u);
            }
        }
        if fwd_heavy >= 1 && !fwd_units.is_empty() && !home_under_attack {
            let fcx = sum_fx / (fwd_units.len() as f32);
            let fcz = sum_fz / (fwd_units.len() as f32);
            let mut en_fwd_power = 0.0_f32;
            for e in &obs.enemy_units {
                if e.kind == UnitKind::Engineer || dist_sq(e.x, e.z, fcx, fcz) >= 34.0 * 34.0 {
                    continue;
                }
                let hp_f = (e.hp / e.max_hp.max(1.0)).clamp(0.2, 1.0);
                let mut w = match e.kind {
                    UnitKind::Tank => 4.2,
                    UnitKind::Helicopter => 3.8,
                    UnitKind::Infantry => {
                        if e.is_fortified() { 1.5 } else { 1.0 }
                    }
                    UnitKind::Engineer => 0.0,
                };
                if e.is_garrisoned() {
                    w *= 1.3;
                }
                en_fwd_power += w * hp_f;
            }
            let finishing_bldg = obs.enemy_buildings.iter().any(|b| {
                b.kind.is_production()
                    && b.hp < b.max_hp * 0.45
                    && dist_sq(b.x, b.z, fcx, fcz) < 32.0 * 32.0
            });
            if en_fwd_power > my_fwd_power * 1.38 && en_fwd_power >= 8.0 && !finishing_bldg {
                for u in fwd_units {
                    self.committed_attackers.remove(&u.id);
                }
                self.wave_regroup_until_tick = obs.tick + 120;
                self.wave_state_tick = obs.tick;
            }
        }

        if committed_tanks_alive == 1 && !home_under_attack {
            let lone_far = obs.my_units.iter().find(|u| {
                u.kind == UnitKind::Tank
                    && self.committed_attackers.contains(&u.id)
                    && dist_sq(u.x, u.z, hx, hz) > 48.0 * 48.0
            });
            if let Some(lt) = lone_far {
                let outnumbered = obs
                    .enemy_units
                    .iter()
                    .filter(|e| {
                        matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter)
                            && dist_sq(e.x, e.z, lt.x, lt.z) < 32.0 * 32.0
                    })
                    .count()
                    >= 2;
                let finishing_bldg = obs.enemy_buildings.iter().any(|b| {
                    b.kind.is_production() && b.hp < b.max_hp * 0.35 && dist_sq(b.x, b.z, lt.x, lt.z) < 28.0 * 28.0
                });
                if outnumbered && !finishing_bldg {
                    self.committed_attackers.remove(&lt.id);
                }
            }
        }
    }

    /// Updates tactical memory ONLY for commands that actually passed the 80 APM limiter.
    /// Guarantees zero phantom state from dropped commands!
    pub fn record_admitted_commands(&mut self, tick: u32, cmds: &[PlayerCommand]) {
        for cmd in cmds {
            match cmd {
                PlayerCommand::QueueUnit {
                    building_id, kind, ..
                } => {
                    self.pending_queues
                        .entry(*building_id)
                        .or_default()
                        .push_back(*kind);
                }
                PlayerCommand::SetRally { building_id, .. } => {
                    if !self.rallied_buildings.contains(building_id) {
                        self.rallied_buildings.push(*building_id);
                    }
                }
                PlayerCommand::BuildOrder {
                    engineer_id,
                    kind,
                    x,
                    z,
                    ..
                } => {
                    self.pending_build = Some(PendingBuild {
                        engineer_id: *engineer_id,
                        kind: *kind,
                        x: *x,
                        z: *z,
                        issued_tick: tick,
                    });
                    self.last_order_tick.insert(*engineer_id, tick);
                }
                PlayerCommand::HelipadReload { heli_ids, .. } => {
                    for &id in heli_ids {
                        self.reloading_helis.insert(id);
                        self.last_order_tick.insert(id, tick);
                    }
                }
                PlayerCommand::Move { unit_ids, .. }
                | PlayerCommand::FormationMove { unit_ids, .. }
                | PlayerCommand::AttackMove { unit_ids, .. }
                | PlayerCommand::AttackEntity { unit_ids, .. }
                | PlayerCommand::Stop { unit_ids, .. }
                | PlayerCommand::Fortify { unit_ids, .. }
                | PlayerCommand::Garrison { unit_ids, .. } => {
                    for &id in unit_ids {
                        self.last_order_tick.insert(id, tick);
                    }
                }
                PlayerCommand::RepairOrAssist { engineer_ids, .. }
                | PlayerCommand::CollectScrap { engineer_ids, .. }
                | PlayerCommand::EngineerAutoMode { engineer_ids, .. } => {
                    for &id in engineer_ids {
                        self.last_order_tick.insert(id, tick);
                    }
                }
                _ => {}
            }
        }
    }

    #[inline]
    pub fn is_attacker(&self, unit_id: u32) -> bool {
        self.committed_attackers.contains(&unit_id)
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

    pub fn home(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        self.home_pos
            .unwrap_or((obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5))
    }

    #[inline]
    pub fn advancing_rush_active(&self, tick: u32) -> bool {
        self.recent_advancing_inf_tick > 0 && tick.saturating_sub(self.recent_advancing_inf_tick) <= 280
    }
}

/// Runs Engineer micro: construction, defensive repair priority, Oil Derrick capture, safe 50% scrap salvage, auto-mode.
/// Returns credits reserved by any `BuildOrder` issued this tick so `plan_production` won't steal them.
pub fn micro_engineers(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    focus: TechFocus,
    allow_full_tech: bool,
    genome: &BotGenome,
    intel: &ThreatIntel,
    out_cmds: &mut Vec<(CommandPriority, PlayerCommand)>,
) -> f32 {
    let engineers: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Engineer)
        .collect();
    if engineers.is_empty() {
        return 0.0;
    }

    let (home_x, home_z) = mem.home(obs);
    let mut assigned: BTreeSet<u32> = BTreeSet::new();
    let mut claimed_scrap: BTreeSet<u32> = BTreeSet::new();
    let mut claimed_derricks: BTreeMap<u32, usize> = BTreeMap::new();
    let mut reserved_build_credits = 0.0_f32;
    if let Some(pb) = mem.pending_build {
        assigned.insert(pb.engineer_id);
        reserved_build_credits = pb.kind.credit_cost() as f32;
    }

    // 1. Construct needed production building (Barracks -> Factory -> Helipad)
    if mem.pending_build.is_none() {
        if let Some((bkind, _)) =
            desired_next_building(obs, focus, allow_full_tech, genome, intel)
        {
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
                if let Some((bx, bz)) = find_build_site(
                    obs,
                    bkind,
                    home_x,
                    home_z,
                    obs.player_id,
                    mem.build_retry_count,
                ) {
                    // Travel-time-aware credit dispatch so Engineer arrives just as credits hit cost!
                    let travel_dist = dist_sq(builder.x, builder.z, bx, bz).sqrt();
                    let travel_sec = (travel_dist - 4.0).max(0.0) / 3.6;
                    let cost = bkind.credit_cost() as f32;
                    let min_dispatch = if obs.my_buildings.is_empty() {
                        cost
                    } else {
                        (cost - (travel_sec * 8.5).min(95.0)).max(0.0)
                    };
                    if obs.economy.credits >= min_dispatch {
                        out_cmds.push((
                            CommandPriority::MacroProduction,
                            PlayerCommand::BuildOrder {
                                player_id: obs.player_id,
                                engineer_id: builder.id,
                                kind: bkind,
                                x: bx,
                                z: bz,
                                shift_queue: false,
                            },
                        ));
                        assigned.insert(builder.id);
                        reserved_build_credits = cost;
                    }
                }
            }
        }
    }

    // 2. Cooperative assist & high-priority defensive repair
    let mut repair_targets: Vec<&ObservedBuilding> = obs
        .my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .filter(|b| !b.is_complete() || b.is_damaged())
        .collect();
    repair_targets.sort_by(|a, b| {
        let score = |x: &ObservedBuilding| -> f32 {
            let own_bonus = if x.owner == obs.player_id { 0.0 } else { 22.0 };
            let under_siege = obs.enemy_units.iter().any(|e| {
                e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, x.x, x.z) < 26.0 * 26.0
            });
            // Urgent damaged own building under fire outranks everything!
            let siege_bonus = if x.owner == obs.player_id && under_siege && x.is_damaged() {
                -15.0
            } else {
                0.0
            };
            let inc_bonus = if !x.is_complete() { 0.0 } else { 8.0 };
            let hp_pct = (x.hp / x.max_hp.max(1.0)) * 20.0;
            own_bonus + siege_bonus + inc_bonus + hp_pct
        };
        score(a).total_cmp(&score(b))
    });

    let has_t2_complete = obs
        .my_buildings
        .iter()
        .any(|b| matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad) && b.is_complete());
    let tank_alive_cnt = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank)
        .count();
    let home_bldg_critical = obs
        .my_buildings
        .iter()
        .any(|b| b.is_complete() && b.hp < b.max_hp * 0.88);

    for (eng_idx, eng) in engineers.iter().enumerate() {
        if assigned.contains(&eng.id) {
            continue;
        }

        let eng_since = obs
            .tick
            .saturating_sub(mem.last_order_tick.get(&eng.id).copied().unwrap_or(0));

        // 2a. Emergency retreat for exposed Engineers away from home (EVEN if capturing a Derrick)!
        let away_from_home = dist_sq(eng.x, eng.z, home_x, home_z) > 15.0 * 15.0;
        let enemy_threat_close = obs.enemy_units.iter().any(|e| {
            e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, eng.x, eng.z) < 19.5 * 19.5
        });
        if (away_from_home && enemy_threat_close) || (eng.hp < eng.max_hp * 0.90 && enemy_threat_close)
        {
            if eng_since >= 12 {
                let (rx, rz) = safe_home_anchor(obs, home_x, home_z);
                out_cmds.push((
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![eng.id],
                        x: rx,
                        z: rz,
                        shift_queue: false,
                    },
                ));
            }
            assigned.insert(eng.id);
            continue;
        }

        // Travel-time dynamic Engineer recall so 2 Engineers ALWAYS build Factory 1.7x regardless of Derrick distance,
        // and NEVER recall Derrick Engineers merely for fake-rush Infantry sitting at the enemy's own base!
        let eng_home_d = dist_sq(eng.x, eng.z, home_x, home_z).sqrt();
        let recall_credits = (2200.0 - ((eng_home_d / 3.6) + 5.0) * 13.0).clamp(1400.0, 1920.0);
        let near_factory_dispatch = !has_t2_complete
            && obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Barracks)
            && !obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory)
            && obs.economy.credits >= recall_credits;
        let working_on_home = dist_sq(eng.x, eng.z, home_x, home_z) <= 22.0 * 22.0;
        let finishing_derrick = eng.is_working()
            && obs.oil_derricks.iter().any(|d| {
                d.team != obs.team_id
                    && dist_sq(eng.x, eng.z, d.x, d.z) < 9.0 * 9.0
                    && d.is_capturing()
                    && d.garrison_count == obs.team_id
                    && d.build_progress >= 0.80
            });
        let real_rush_recall = intel.advancing_rush || intel.attackers_near_home >= 3;
        if (near_factory_dispatch || real_rush_recall)
            && away_from_home
            && !working_on_home
            && (!near_factory_dispatch || !finishing_derrick)
        {
            if eng_since >= 12 {
                let (rx, rz) = safe_home_anchor(obs, home_x, home_z);
                out_cmds.push((
                    CommandPriority::MacroProduction,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![eng.id],
                        x: rx,
                        z: rz,
                        shift_queue: false,
                    },
                ));
            }
            assigned.insert(eng.id);
            continue;
        }
        if eng.is_working() {
            if working_on_home || !home_bldg_critical {
                assigned.insert(eng.id);
                continue;
            }
        }

        // 2b. Repair damaged or assist incomplete buildings from the SAFE (building-shielded) side!
        let repair_r2 = genome.repair_search_radius * genome.repair_search_radius;
        if let Some(target) = repair_targets
            .iter()
            .find(|b| dist_sq(eng.x, eng.z, b.x, b.z) <= repair_r2)
        {
            if (!eng.is_busy && eng_since >= 15) || eng_since >= 48 {
                // Check if non-Engineer enemies are shooting near this building
                let mut ex_sum = 0.0_f32;
                let mut ez_sum = 0.0_f32;
                let mut near_cnt = 0usize;
                for e in &obs.enemy_units {
                    if e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, target.x, target.z) < 21.0 * 21.0 {
                        ex_sum += e.x;
                        ez_sum += e.z;
                        near_cnt += 1;
                    }
                }
                let under_siege = near_cnt > 0;
                if under_siege && target.owner == obs.player_id {
                    // Position 4.2 tiles on the opposite side of the building from enemies
                    // so the building blocks rifle rays and keeps Engineer outside 16-tile range!
                    let ex = ex_sum / near_cnt as f32;
                    let ez = ez_sum / near_cnt as f32;
                    let dx = target.x - ex;
                    let dz = target.z - ez;
                    let d = (dx * dx + dz * dz).sqrt().max(1.0);
                    let raw_sx = (target.x + (dx / d) * 4.2).clamp(4.0, obs.map_width as f32 - 4.0);
                    let raw_sz = (target.z + (dz / d) * 4.2).clamp(4.0, obs.map_height as f32 - 4.0);
                    let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, raw_sx, raw_sz, 4);
                    if dist_sq(eng.x, eng.z, sx, sz) > 3.6 * 3.6 {
                        out_cmds.push((
                            CommandPriority::CriticalSurvival,
                            PlayerCommand::Move {
                                player_id: obs.player_id,
                                unit_ids: vec![eng.id],
                                x: sx,
                                z: sz,
                                shift_queue: false,
                            },
                        ));
                    } else {
                        out_cmds.push((
                            CommandPriority::CriticalSurvival,
                            PlayerCommand::RepairOrAssist {
                                player_id: obs.player_id,
                                engineer_ids: vec![eng.id],
                                building_id: target.id,
                                shift_queue: false,
                            },
                        ));
                    }
                } else {
                    out_cmds.push((
                        CommandPriority::TacticalMicro,
                        PlayerCommand::RepairOrAssist {
                            player_id: obs.player_id,
                            engineer_ids: vec![eng.id],
                            building_id: target.id,
                            shift_queue: false,
                        },
                    ));
                }
            }
            assigned.insert(eng.id);
            continue;
        }

        // 2c. Pre-stage spare Engineer beside an in-flight BuildOrder for instant 1.7x build!
        if let Some(pb) = mem.pending_build {
            if dist_sq(eng.x, eng.z, pb.x, pb.z) > 7.5 * 7.5 && (!eng.is_busy || eng_since >= 35)
            {
                let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, pb.x, pb.z, 6);
                out_cmds.push((
                    CommandPriority::MacroProduction,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![eng.id],
                        x: sx,
                        z: sz,
                        shift_queue: false,
                    },
                ));
                assigned.insert(eng.id);
                continue;
            }
        }

        // 3. Reclaim visible 50% scrap whenever safe OR actively escorted by stronger friendly army!
        let scrap_r2 = genome.scrap_search_radius.max(135.0).powi(2);
        let best_scrap = obs
            .visible_scrap
            .iter()
            .filter(|s| {
                if claimed_scrap.contains(&s.id) {
                    return false;
                }
                let d2 = dist_sq(eng.x, eng.z, s.x, s.z);
                if d2 > scrap_r2 {
                    return false;
                }
                let near_enemy_bldg = obs
                    .enemy_buildings
                    .iter()
                    .any(|b| b.kind.is_production() && dist_sq(b.x, b.z, s.x, s.z) < 18.0 * 18.0);
                if near_enemy_bldg {
                    return false;
                }
                let mut fr_pow = 0.0_f32;
                for a in obs.my_units.iter().chain(obs.ally_units.iter()) {
                    if a.kind != UnitKind::Engineer && dist_sq(a.x, a.z, s.x, s.z) < 22.0 * 22.0 {
                        fr_pow += match a.kind {
                            UnitKind::Tank => 3.5,
                            UnitKind::Helicopter => 3.0,
                            _ => 1.0,
                        };
                    }
                }
                let mut en_pow = 0.0_f32;
                let mut point_blank = false;
                for e in &obs.enemy_units {
                    if e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, s.x, s.z) < 23.0 * 23.0 {
                        en_pow += match e.kind {
                            UnitKind::Tank => 3.5,
                            UnitKind::Helicopter => 3.0,
                            _ => 1.0,
                        };
                        if dist_sq(e.x, e.z, s.x, s.z) < 12.5 * 12.5 {
                            point_blank = true;
                        }
                    }
                }
                let mx = (eng.x + s.x) * 0.5;
                let mz = (eng.z + s.z) * 0.5;
                let mid_ambush = fr_pow < 3.5
                    && obs.enemy_units.iter().any(|e| {
                        e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, mx, mz) < 15.0 * 15.0
                    });
                let escorted_safe = !point_blank
                    && fr_pow >= 4.0
                    && fr_pow >= en_pow * 1.55;
                let clear = en_pow == 0.0 && !mid_ambush;
                clear || escorted_safe
            })
            .min_by(|a, b| {
                let sa = dist_sq(eng.x, eng.z, a.x, a.z) / (a.credit_value.max(20) as f32);
                let sb = dist_sq(eng.x, eng.z, b.x, b.z) / (b.credit_value.max(20) as f32);
                sa.total_cmp(&sb)
            });

        if let Some(scrap) = best_scrap {
            claimed_scrap.insert(scrap.id);
            if (!eng.is_busy && eng_since >= 30) || eng_since >= 65 {
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::CollectScrap {
                        player_id: obs.player_id,
                        engineer_ids: vec![eng.id],
                        scrap_id: scrap.id,
                        x: scrap.x,
                        z: scrap.z,
                        radius: 40.0,
                        shift_queue: false,
                    },
                ));
            }
            assigned.insert(eng.id);
            continue;
        }

        // 3b. Half-Map Geometry Oil Derrick Capture (zero fixed 74t/105t radius blind spots!):
        //     - Pre-Factory: co-op capture any safe own-half Derrick (d_home <= d_opp * 1.02) whenever
        //       credits remain below the travel-time cutoff and no rush actually crosses midfield!
        //     - Post-Factory: 3rd Engineer (eng_idx >= 2, >= 1 Tank) captures own-half/neutral Derricks.
        let has_barracks = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Barracks && b.is_complete());
        let pre_factory_derrick_ok = has_barracks
            && !has_t2_complete
            && mem.pending_build.is_none()
            && !obs.my_buildings.iter().any(|b| !b.is_complete())
            && !home_bldg_critical
            && !intel.advancing_rush
            && intel.attackers_near_home == 0;
        let post_factory_derrick_ok = has_t2_complete
            && tank_alive_cnt >= 1
            && eng_idx >= 2
            && !home_bldg_critical
            && intel.attackers_near_home == 0;
        if pre_factory_derrick_ok || post_factory_derrick_ok {
            let w = obs.map_width as f32;
            let h = obs.map_height as f32;
            let opp_x = (w - home_x).clamp(12.0, w - 12.0);
            let opp_z = (h - home_z).clamp(12.0, h - 12.0);
            let opp_mult2 = if pre_factory_derrick_ok { 1.04 } else { 1.12 };
            let max_per_d = if pre_factory_derrick_ok { 2 } else { 1 };
            let best_derrick = obs
                .oil_derricks
                .iter()
                .filter(|d| {
                    if d.team == obs.team_id {
                        return false;
                    }
                    let d2h = dist_sq(home_x, home_z, d.x, d.z);
                    let d2o = dist_sq(opp_x, opp_z, d.x, d.z);
                    if d2h > d2o * opp_mult2 {
                        return false;
                    }
                    if pre_factory_derrick_ok {
                        let dh = d2h.sqrt();
                        let start_cutoff = (2150.0 - ((dh / 3.6) + 10.0) * 12.0).clamp(1350.0, 1850.0);
                        if obs.economy.credits >= start_cutoff {
                            return false;
                        }
                    }
                    if claimed_derricks.get(&d.id).copied().unwrap_or(0) >= max_per_d {
                        return false;
                    }
                    let mx = (eng.x + d.x) * 0.5;
                    let mz = (eng.z + d.z) * 0.5;
                    let danger = obs.enemy_units.iter().any(|e| {
                        e.kind != UnitKind::Engineer
                            && (dist_sq(e.x, e.z, d.x, d.z) < 26.0 * 26.0
                                || dist_sq(e.x, e.z, mx, mz) < 19.0 * 19.0)
                    });
                    !danger
                })
                .min_by(|a, b| {
                    let score_d = |d: &ObservedBuilding| -> f32 {
                        let dist_e = dist_sq(eng.x, eng.z, d.x, d.z).sqrt();
                        let dist_h = dist_sq(home_x, home_z, d.x, d.z).sqrt();
                        let prog_bonus = if d.is_capturing() && d.garrison_count == obs.team_id {
                            -35.0 * d.build_progress
                        } else if d.team != NEUTRAL_ID || d.is_capturing() {
                            -12.0
                        } else {
                            0.0
                        };
                        dist_e + dist_h * 0.45 + prog_bonus
                    };
                    score_d(a).total_cmp(&score_d(b))
                });

            if let Some(derrick) = best_derrick {
                *claimed_derricks.entry(derrick.id).or_insert(0) += 1;
                if (!eng.is_busy && eng_since >= 45) || eng_since >= 110 {
                    out_cmds.push((
                        CommandPriority::TacticalMicro,
                        PlayerCommand::RepairOrAssist {
                            player_id: obs.player_id,
                            engineer_ids: vec![eng.id],
                            building_id: derrick.id,
                            shift_queue: false,
                        },
                    ));
                }
                assigned.insert(eng.id);
                continue;
            }
        }

        // 4. Enable Auto-Repair + safe-perimeter Auto-Reclaim
        if !eng.auto_mode_enabled {
            let rx = (home_x * 0.85 + (obs.map_width as f32 * 0.5) * 0.15)
                .clamp(8.0, obs.map_width as f32 - 8.0);
            let rz = (home_z * 0.85 + (obs.map_height as f32 * 0.5) * 0.15)
                .clamp(8.0, obs.map_height as f32 - 8.0);
            out_cmds.push((
                CommandPriority::Housekeeping,
                PlayerCommand::EngineerAutoMode {
                    player_id: obs.player_id,
                    engineer_ids: vec![eng.id],
                    auto_repair: true,
                    auto_reclaim: true,
                    reclaim_center_x: rx,
                    reclaim_center_z: rz,
                    reclaim_radius: 36.0,
                },
            ));
            continue;
        }

        // 5. Return idle Engineers safely behind home buildings
        if !eng.is_busy && eng_since >= 75 && dist_sq(eng.x, eng.z, home_x, home_z) > 16.0 * 16.0
        {
            let (sx, sz) = safe_home_anchor(obs, home_x, home_z);
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![eng.id],
                    x: sx,
                    z: sz,
                    shift_queue: false,
                },
            ));
        }
    }
    reserved_build_credits
}

/// Runs Infantry micro: forward scouting/spotting, forest stealth ambush, garrisoning,
/// anti-crush fortify, anti-air focus-fire, and spread flanking concaves.
pub fn micro_infantry(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    intel: &ThreatIntel,
    out_cmds: &mut Vec<(CommandPriority, PlayerCommand)>,
) {
    let infantry: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_garrisoned())
        .collect();
    if infantry.is_empty() {
        return;
    }

    let (home_x, home_z) = mem.home(obs);

    // Pre-collapse Ungarrison: evacuate our Infantry before a damaged civilian building collapses
    // (collapse ejects survivors at 25% HP -> ungarrisoning at < 36% saves full-HP Infantry!).
    let my_garrisoned_pos: Vec<(f32, f32)> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Infantry && u.is_garrisoned())
        .map(|u| (u.x, u.z))
        .collect();
    if !my_garrisoned_pos.is_empty() {
        for civ in &obs.civilian_buildings {
            if civ.team == obs.team_id
                && civ.garrison_count > 0
                && civ.hp < civ.max_hp * 0.36
                && my_garrisoned_pos
                    .iter()
                    .any(|&(ux, uz)| dist_sq(ux, uz, civ.x, civ.z) < 5.0 * 5.0)
            {
                out_cmds.push((
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::Ungarrison {
                        player_id: obs.player_id,
                        building_id: civ.id,
                    },
                ));
            }
        }
    }

    let mut garrison_candidates: BTreeMap<u32, u8> = BTreeMap::new();
    for civ in &obs.civilian_buildings {
        if civ.hp > civ.max_hp * 0.35
            && (civ.team == NEUTRAL_ID || civ.team == obs.team_id)
            && civ.garrison_count < civ.kind.garrison_capacity()
        {
            let slots = civ
                .kind
                .garrison_capacity()
                .saturating_sub(civ.garrison_count)
                .min(4);
            garrison_candidates.insert(civ.id, slots);
        }
    }

    let rush_wall_mode = !obs
        .my_buildings
        .iter()
        .any(|b| matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad) && b.is_complete())
        && (intel.advancing_rush
            || intel.attackers_near_home >= 3
            || (obs.tick < 2600 && mem.recent_enemy_inf_peak >= 8));
    let enemy_air_now = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Helicopter);
    let mut fortified_count = infantry
        .iter()
        .filter(|u| u.is_fortified() || u.is_fortifying())
        .count();
    let fort_ratio = if rush_wall_mode {
        0.82
    } else if enemy_air_now {
        0.72
    } else {
        0.36
    };
    let max_fortified = ((infantry.len() as f32 * fort_ratio).round() as usize).clamp(2, 15);

    let mut attack_group: Vec<u32> = Vec::new();
    let mut staging_group: Vec<u32> = Vec::new();
    let mut retreat_group: Vec<u32> = Vec::new();
    let mut fortify_on: Vec<u32> = Vec::new();
    let mut fortify_urgent: Vec<u32> = Vec::new();
    let mut fortify_off: Vec<u32> = Vec::new();
    let mut garrison_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut inf_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let regroup_active = obs.tick < mem.wave_regroup_until_tick;

    for inf in &infantry {
        let is_scout = mem.scout_unit_id == Some(inf.id);
        let is_observer = mem.observer_unit_id == Some(inf.id);
        let is_attacker = mem.is_attacker(inf.id);
        let is_forward_inf = is_attacker || dist_sq(inf.x, inf.z, home_x, home_z) > 42.0 * 42.0;
        let inf_last = mem.last_order_tick.get(&inf.id).copied().unwrap_or(0);
        let inf_since = obs.tick.saturating_sub(inf_last);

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

        // 0a. Pre-T2 Enemy-Base Perimeter Observer: flanked ±1.05 rad off enemy lane (~27.5t from opp),
        //     kiting <18.5t threats to 23.5t so it survives until t=130s!
        if is_observer {
            if inf_since >= 18 {
                let close_threat = obs
                    .enemy_units
                    .iter()
                    .filter(|e| e.kind != UnitKind::Engineer && dist_sq(inf.x, inf.z, e.x, e.z) < 18.5 * 18.5)
                    .min_by(|a, b| {
                        dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                    });
                if let Some(threat) = close_threat {
                    let dx = inf.x - threat.x;
                    let dz = inf.z - threat.z;
                    let d = (dx * dx + dz * dz).sqrt().max(0.5);
                    let rx = (threat.x + (dx / d) * 23.5).clamp(5.0, obs.map_width as f32 - 5.0);
                    let rz = (threat.z + (dz / d) * 23.5).clamp(5.0, obs.map_height as f32 - 5.0);
                    let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6);
                    out_cmds.push((
                        CommandPriority::CriticalSurvival,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            x: sx,
                            z: sz,
                            shift_queue: false,
                        },
                    ));
                } else if !inf.is_busy || inf_since >= 50 {
                    let w = obs.map_width as f32;
                    let h = obs.map_height as f32;
                    let opp_x = (w - home_x).clamp(12.0, w - 12.0);
                    let opp_z = (h - home_z).clamp(12.0, h - 12.0);
                    let dx = home_x - opp_x;
                    let dz = home_z - opp_z;
                    let d = (dx * dx + dz * dz).sqrt().max(1.0);
                    let rx = (opp_x + (dx / d) * 26.5).clamp(10.0, w - 10.0);
                    let rz = (opp_z + (dz / d) * 26.5).clamp(10.0, h - 10.0);
                    let (ox, oz) = prefer_forest_or_passable(obs, rx, rz, 6);
                    if dist_sq(inf.x, inf.z, ox, oz) > 6.0 * 6.0 {
                        out_cmds.push((
                            CommandPriority::ArmyMovement,
                            PlayerCommand::Move {
                                player_id: obs.player_id,
                                unit_ids: vec![inf.id],
                                x: ox,
                                z: oz,
                                shift_queue: false,
                            },
                        ));
                    }
                }
            }
            continue;
        }

        // 0b. Dedicated Own-Half Derrick Scout / Tank-Spotter micro (100% FoW-legal!)
        if is_scout {
            // If an enemy Tank is right on top of the scout, emergency fortify to survive & keep spotting!
            if !inf.is_fortified()
                && !inf.is_fortifying()
                && nearest_tank_d2.is_some_and(|d2| d2 < 12.5 * 12.5)
            {
                fortify_urgent.push(inf.id);
                continue;
            }
            if inf.is_fortified() || inf.is_fortifying() {
                if nearest_enemy_d2.is_none_or(|d2| d2 > 28.0 * 28.0) && !inf.is_fortifying() {
                    fortify_off.push(inf.id);
                }
                continue;
            }
            if inf_since >= 25 {
                // If outnumbered close up without nearby allies, kite to forest or spot standoff (19.5 tiles)
                let close_threat = obs
                    .enemy_units
                    .iter()
                    .filter(|e| e.kind != UnitKind::Engineer && dist_sq(inf.x, inf.z, e.x, e.z) < 16.5 * 16.5)
                    .min_by(|a, b| {
                        dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                    });
                if let Some(threat) = close_threat {
                    let dx = inf.x - threat.x;
                    let dz = inf.z - threat.z;
                    let d = (dx * dx + dz * dz).sqrt().max(0.5);
                    let rx = (threat.x + (dx / d) * 19.5).clamp(5.0, obs.map_width as f32 - 5.0);
                    let rz = (threat.z + (dz / d) * 19.5).clamp(5.0, obs.map_height as f32 - 5.0);
                    let (sx, sz) = prefer_forest_or_passable(obs, rx, rz, 8);
                    out_cmds.push((
                        CommandPriority::TacticalMicro,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            x: sx,
                            z: sz,
                            shift_queue: false,
                        },
                    ));
                } else if let Some((wx, wz)) = own_half_derrick_scout_waypoint(obs, home_x, home_z) {
                    if dist_sq(inf.x, inf.z, wx, wz) > 6.0 * 6.0 && (!inf.is_busy || inf_since >= 45)
                    {
                        out_cmds.push((
                            CommandPriority::ArmyMovement,
                            PlayerCommand::Move {
                                player_id: obs.player_id,
                                unit_ids: vec![inf.id],
                                x: wx,
                                z: wz,
                                shift_queue: false,
                            },
                        ));
                    }
                } else if let Some(eb) = obs
                    .enemy_buildings
                    .iter()
                    .find(|b| b.kind.is_production())
                {
                    // Spotter standoff: sit at ~20.5 tiles (in Forest if available) so 24-range Tanks fire for free!
                    let (sx, sz) = siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 20.5, true);
                    let (fx, fz) = prefer_forest_or_passable(obs, sx, sz, 6);
                    if dist_sq(inf.x, inf.z, fx, fz) > 4.0 * 4.0 && (!inf.is_busy || inf_since >= 45)
                    {
                        out_cmds.push((
                            CommandPriority::ArmyMovement,
                            PlayerCommand::Move {
                                player_id: obs.player_id,
                                unit_ids: vec![inf.id],
                                x: fx,
                                z: fz,
                                shift_queue: false,
                            },
                        ));
                    }
                } else if !inf.is_busy || inf_since >= 55 {
                    let target = if let Some((sx, sz, _)) = mem.committed_sector {
                        (sx, sz)
                    } else {
                        pick_exploration_target(
                            obs,
                            home_x,
                            home_z,
                            &mem.remembered_enemy_buildings,
                            mem.scout_phase,
                            false,
                        )
                    };
                    let (fx, fz) = prefer_forest_or_passable(obs, target.0, target.1, 8);
                    out_cmds.push((
                        CommandPriority::ArmyMovement,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            x: fx,
                            z: fz,
                            shift_queue: false,
                        },
                    ));
                }
            }
            continue;
        }

        // 1. Fortify / Unfortify logic (never toggle-thrash at home!)
        let non_tank_in_range = obs.enemy_units.iter().any(|e| {
            !matches!(e.kind, UnitKind::Tank | UnitKind::Engineer)
                && dist_sq(inf.x, inf.z, e.x, e.z) < 17.5 * 17.5
        });
        let tank_shelling_out_of_range = nearest_tank_d2
            .is_some_and(|d2| (13.5 * 13.5..=25.5 * 25.5).contains(&d2))
            && !non_tank_in_range;

        if inf.is_fortified() || inf.is_fortifying() {
            let enemy_nearby = nearest_enemy_d2.is_some_and(|d2| d2 < 27.0 * 27.0);
            let near_home = dist_sq(inf.x, inf.z, home_x, home_z) < 28.0 * 28.0;
            let should_advance =
                (regroup_active && is_forward_inf) || (!enemy_nearby && (is_attacker || !near_home));
            if should_advance && !inf.is_fortifying() {
                fortify_off.push(inf.id);
                fortified_count = fortified_count.saturating_sub(1);
            }
            continue;
        }

        // Sync forward Infantry retreat with wave_regroup_until_tick so Tanks never strand them!
        if regroup_active && is_forward_inf {
            if inf_since >= 12 {
                retreat_group.push(inf.id);
            }
            continue;
        }

        // Anti-armor & Anti-air emergency fortify: fortified Infantry unlock Bazookas vs Tanks & Helicopters!
        let tank_closing = nearest_tank_d2.is_some_and(|d2| d2 < 14.5 * 14.5);
        let heli_closing = obs.enemy_units.iter().any(|e| {
            e.kind == UnitKind::Helicopter && dist_sq(inf.x, inf.z, e.x, e.z) <= 14.5 * 14.5
        });
        if tank_closing || heli_closing {
            fortify_urgent.push(inf.id);
            fortified_count += 1;
            continue;
        }

        // Tactical frontline (<= 15.5t inside weapon range; tight Barracks arc during rush!) / Forest-stealth fortify!
        let in_forest = obs.terrain.cell_at_world(inf.x, inf.z) == TerrainCell::Forest;
        let frontline_hold = !is_attacker
            && !tank_shelling_out_of_range
            && (nearest_enemy_d2.is_some_and(|d2| (7.5 * 7.5..=15.5 * 15.5).contains(&d2))
                || (rush_wall_mode && dist_sq(inf.x, inf.z, home_x, home_z) <= 13.0 * 13.0));
        let forest_ambush_hold = !is_attacker
            && !tank_shelling_out_of_range
            && in_forest
            && !inf.is_moving()
            && dist_sq(inf.x, inf.z, home_x, home_z) < 55.0 * 55.0;
        let guard_fortify = !is_attacker
            && !tank_shelling_out_of_range
            && fortified_count < if rush_wall_mode { 12 } else if enemy_air_now { 8 } else { 3 }
            && (rush_wall_mode || enemy_air_now || inf.id % 3 == 0)
            && dist_sq(inf.x, inf.z, home_x, home_z) > if rush_wall_mode { 4.5 * 4.5 } else { 9.0 * 9.0 }
            && dist_sq(inf.x, inf.z, home_x, home_z) < if rush_wall_mode { 18.0 * 18.0 } else { 40.0 * 40.0 }
            && !inf.is_moving();

        if (frontline_hold || forest_ambush_hold || guard_fortify)
            && fortified_count < max_fortified
        {
            fortify_on.push(inf.id);
            fortified_count += 1;
            continue;
        }

        // 2. Garrison nearby civilian buildings (disabled during rush_wall_mode so demolishers get no value!)
        let allow_garrison = !rush_wall_mode
            && (!is_attacker || (obs.enemy_buildings.is_empty() && !inf.is_busy && inf_since >= 40));
        let garr_range = if is_attacker {
            (genome.inf_garrison_range * 0.45).min(24.0)
        } else {
            genome.inf_garrison_range.min(44.0)
        };
        if allow_garrison && (!inf.is_busy || !inf.is_moving()) && inf_since >= 25 {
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
                if let Some(slots) = garrison_candidates.get_mut(&civ.id) {
                    *slots = slots.saturating_sub(1);
                }
                garrison_batches.entry(civ.id).or_default().push(inf.id);
                continue;
            }
        }

        // 2a. Anti-Air focus-fire: Infantry rifles deal 44.4 DPS vs Helicopters!
        if let Some(heli_target) = obs
            .enemy_units
            .iter()
            .filter(|e| {
                e.kind == UnitKind::Helicopter && dist_sq(inf.x, inf.z, e.x, e.z) < 25.0 * 25.0
            })
            .min_by(|a, b| {
                let sa = a.hp + dist_sq(inf.x, inf.z, a.x, a.z).sqrt() * 4.0;
                let sb = b.hp + dist_sq(inf.x, inf.z, b.x, b.z).sqrt() * 4.0;
                sa.total_cmp(&sb)
            })
        {
            if (!inf.is_busy && inf_since >= 20) || inf_since >= 55 {
                inf_attack_batches
                    .entry(heli_target.id)
                    .or_default()
                    .push(inf.id);
            }
            continue;
        }

        // 2b. Focus-fire enemy production buildings ONLY when allied Tanks aren't sieging it
        if is_attacker && nearest_enemy_d2.is_none_or(|d2| d2 > 18.0 * 18.0) {
            if let Some(eb) = obs
                .enemy_buildings
                .iter()
                .filter(|b| {
                    if !b.kind.is_production() || dist_sq(inf.x, inf.z, b.x, b.z) >= 48.0 * 48.0 {
                        return false;
                    }
                    let allied_tanks_sieging = obs
                        .my_units
                        .iter()
                        .chain(obs.ally_units.iter())
                        .any(|a| {
                            a.kind == UnitKind::Tank
                                && dist_sq(a.x, a.z, b.x, b.z) < 28.0 * 28.0
                        });
                    !allied_tanks_sieging
                })
                .min_by(|a, b| {
                    dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                })
            {
                if (!inf.is_busy && inf_since >= 35) || inf_since >= 80 {
                    inf_attack_batches.entry(eb.id).or_default().push(inf.id);
                }
                continue;
            }
        }

        // 2c. Step clear of allied Tank/Heli splash around sieged enemy buildings
        if let Some(eb) = obs.enemy_buildings.iter().find(|b| {
            b.kind.is_production()
                && dist_sq(inf.x, inf.z, b.x, b.z) < 6.5 * 6.5
                && obs
                    .my_units
                    .iter()
                    .chain(obs.ally_units.iter())
                    .any(|a| {
                        matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter)
                            && dist_sq(a.x, a.z, b.x, b.z) < 28.0 * 28.0
                    })
        }) {
            if inf_since >= 25 {
                let (bx, bz) = siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 11.5, true);
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        x: bx,
                        z: bz,
                        shift_queue: false,
                    },
                ));
            }
            continue;
        }

        // 3. Collect mobile Infantry for coordinated attack wave or staging defense
        if (!inf.is_busy && inf_since >= 40) || inf_since >= 120 {
            if is_attacker {
                attack_group.push(inf.id);
            } else {
                staging_group.push(inf.id);
            }
        }
    }

    if !fortify_urgent.is_empty() {
        out_cmds.push((
            CommandPriority::CriticalSurvival,
            PlayerCommand::Fortify {
                player_id: obs.player_id,
                unit_ids: fortify_urgent,
                enable: Some(true),
                shift_queue: false,
            },
        ));
    }
    if !fortify_on.is_empty() {
        out_cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::Fortify {
                player_id: obs.player_id,
                unit_ids: fortify_on,
                enable: Some(true),
                shift_queue: false,
            },
        ));
    }
    if !fortify_off.is_empty() {
        out_cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::Fortify {
                player_id: obs.player_id,
                unit_ids: fortify_off,
                enable: Some(false),
                shift_queue: false,
            },
        ));
    }
    for (bid, uids) in garrison_batches {
        out_cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::Garrison {
                player_id: obs.player_id,
                unit_ids: uids,
                building_id: bid,
                shift_queue: false,
            },
        ));
    }
    for (tid, uids) in inf_attack_batches {
        out_cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::AttackEntity {
                player_id: obs.player_id,
                unit_ids: uids,
                target_id: tid,
                shift_queue: false,
            },
        ));
    }

    if !retreat_group.is_empty() {
        let (sx, sz) = mem.staging_point(obs, genome.staging_dist.min(16.0));
        out_cmds.push((
            CommandPriority::CriticalSurvival,
            PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: retreat_group,
                x: sx,
                z: sz,
                shift_queue: false,
            },
        ));
    }

    if !attack_group.is_empty() {
        let (tx, tz) = pick_ground_combat_target(obs, mem, genome, false, true);
        mem.last_inf_group_cmd_tick = obs.tick;
        if attack_group.len() >= 3 && !obs.enemy_units.is_empty() {
            let (cx, cz) = unit_group_centroid(&infantry, &attack_group, home_x, home_z);
            let dx = tx - cx;
            let dz = tz - cz;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let facing = dz.atan2(dx);
            let (fx, fz) = if d > 13.0 && d < 36.0 {
                let raw_x = (tx - (dx / d) * 11.5).clamp(5.0, obs.map_width as f32 - 5.0);
                let raw_z = (tz - (dz / d) * 11.5).clamp(5.0, obs.map_height as f32 - 5.0);
                obs.find_nearest_fair_passable(UnitKind::Infantry, raw_x, raw_z, 6)
            } else {
                (tx, tz)
            };
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: attack_group,
                    center_x: fx,
                    center_z: fz,
                    facing_rad: facing,
                    spacing: genome.formation_spacing_inf.max(2.9),
                    shift_queue: false,
                },
            ));
        } else {
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: attack_group,
                    x: tx,
                    z: tz,
                    shift_queue: false,
                },
            ));
        }
    }

    if !staging_group.is_empty() {
        let (raw_tx, raw_tz) = pick_ground_combat_target(obs, mem, genome, false, false);
        // Only tuck into Forest if Forest is close (<= 8 tiles) to the staging point
        let (tx, tz) = if obs.enemy_units.is_empty() {
            prefer_forest_or_passable(obs, raw_tx, raw_tz, 8)
        } else {
            (raw_tx, raw_tz)
        };
        if staging_group.len() >= 3 && obs.enemy_units.is_empty() {
            let facing = (tz - home_z).atan2(tx - home_x);
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: staging_group,
                    center_x: tx,
                    center_z: tz,
                    facing_rad: facing,
                    spacing: genome.formation_spacing_inf.max(2.8),
                    shift_queue: false,
                },
            ));
        } else {
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: staging_group,
                    x: tx,
                    z: tz,
                    shift_queue: false,
                },
            ));
        }
    }
}

/// Runs Tank micro: safe crush, anti-bazooka kiting, stationary cannon sweet-spot,
/// scrap denial, Engineer/low-HP Tank sniping, and wide-concave building siege.
pub fn micro_tanks(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    out_cmds: &mut Vec<(CommandPriority, PlayerCommand)>,
) {
    let tanks: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Tank)
        .collect();
    if tanks.is_empty() {
        return;
    }

    let (home_x, home_z) = mem.home(obs);
    let mut attack_tanks: Vec<u32> = Vec::new();
    let mut staging_tanks: Vec<u32> = Vec::new();
    let mut tank_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut eng_snipe_counts: BTreeMap<u32, usize> = BTreeMap::new();

    // Coordinated Tank-duel focus target across frontline Tanks <= 23.0 tiles (lowest HP first)
    let fwd_tank_ids: Vec<u32> = tanks
        .iter()
        .filter(|t| mem.is_attacker(t.id) || dist_sq(t.x, t.z, home_x, home_z) > 34.0 * 34.0)
        .map(|t| t.id)
        .collect();
    let focus_ids = if fwd_tank_ids.is_empty() {
        tanks.iter().map(|t| t.id).collect()
    } else {
        fwd_tank_ids
    };
    let (tcx, tcz) = unit_group_centroid(&tanks, &focus_ids, home_x, home_z);
    let shared_focus_tank = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Tank && dist_sq(tcx, tcz, e.x, e.z) <= 26.0 * 26.0)
        .min_by(|a, b| {
            let sa = (a.hp / a.max_hp.max(1.0)) * 45.0 + dist_sq(tcx, tcz, a.x, a.z).sqrt();
            let sb = (b.hp / b.max_hp.max(1.0)) * 45.0 + dist_sq(tcx, tcz, b.x, b.z).sqrt();
            sa.total_cmp(&sb)
        });

    for tank in &tanks {
        let is_attacker = mem.is_attacker(tank.id);
        let last = mem.last_order_tick.get(&tank.id).copied().unwrap_or(0);
        let tank_since = obs.tick.saturating_sub(last);

        // 0. Home-anchored Damaged Tank Pullback (< 38% HP): rotate > 25.0t away from ground threats
        //    behind healthy allied Tanks (>= 50% HP) OR toward safe home anchor even when solo!
        if tank.hp < tank.max_hp * 0.38 {
            let mut threat_x = 0.0_f32;
            let mut threat_z = 0.0_f32;
            let mut threat_cnt = 0usize;
            for e in &obs.enemy_units {
                if !e.kind.is_air() && dist_sq(tank.x, tank.z, e.x, e.z) < 23.5 * 23.5 {
                    threat_x += e.x;
                    threat_z += e.z;
                    threat_cnt += 1;
                }
            }
            let finishing_bldg = obs.enemy_buildings.iter().any(|b| {
                b.kind.is_production()
                    && b.hp < b.max_hp * 0.35
                    && dist_sq(tank.x, tank.z, b.x, b.z) < 24.0 * 24.0
            });
            let healthy_ally = tanks
                .iter()
                .filter(|a| {
                    a.id != tank.id
                        && a.hp >= a.max_hp * 0.50
                        && dist_sq(a.x, a.z, tank.x, tank.z) < 34.0 * 34.0
                })
                .min_by(|a, b| {
                    dist_sq(a.x, a.z, tank.x, tank.z).total_cmp(&dist_sq(b.x, b.z, tank.x, tank.z))
                });
            let can_fallback_home = dist_sq(tank.x, tank.z, home_x, home_z) > 22.0 * 22.0;
            if threat_cnt > 0 && !finishing_bldg && (healthy_ally.is_some() || can_fallback_home) {
                if tank_since >= 12 {
                    let tx = threat_x / (threat_cnt as f32);
                    let tz = threat_z / (threat_cnt as f32);
                    let (ax, az) = healthy_ally
                        .map(|a| (a.x, a.z))
                        .unwrap_or_else(|| safe_home_anchor(obs, home_x, home_z));
                    let dx = ax - tx;
                    let dz = az - tz;
                    let d = (dx * dx + dz * dz).sqrt().max(1.0);
                    let desired_r = (d + 5.5).max(25.0);
                    let raw_x = (tx + (dx / d) * desired_r).clamp(5.0, obs.map_width as f32 - 5.0);
                    let raw_z = (tz + (dz / d) * desired_r).clamp(5.0, obs.map_height as f32 - 5.0);
                    let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 6);
                    out_cmds.push((
                        CommandPriority::CriticalSurvival,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![tank.id],
                            x: px,
                            z: pz,
                            shift_queue: false,
                        },
                    ));
                }
                continue;
            }
        }

        // Immediate retreat Move when wave regroup cooldown just triggered
        if !is_attacker && obs.tick < mem.wave_regroup_until_tick && tank_since >= 12 {
            staging_tanks.push(tank.id);
            continue;
        }

        // 1. Anti-Bazooka Kiting BEFORE Crush (24.0 cannon range vs 13.0 Bazooka range!)
        //    Never kite-oscillate when an enemy Tank is dueling us within 22.5 tiles
        //    (spinning in place with +0.09 moving spread loses Tank-vs-Tank duels!).
        let enemy_tank_dueling = obs
            .enemy_units
            .iter()
            .any(|e| e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < 22.5 * 22.5);
        let mut threat_sum_x = 0.0_f32;
        let mut threat_sum_z = 0.0_f32;
        let mut close_inf_cnt = 0usize;
        let mut has_fort_close = false;
        for e in &obs.enemy_units {
            if e.kind == UnitKind::Infantry && !e.is_garrisoned() {
                if dist_sq(tank.x, tank.z, e.x, e.z) < 14.0 * 14.0 {
                    threat_sum_x += e.x;
                    threat_sum_z += e.z;
                    close_inf_cnt += 1;
                    if e.is_fortified() {
                        has_fort_close = true;
                    }
                }
            }
        }
        let should_kite = close_inf_cnt >= 3
            || ((!enemy_tank_dueling || tank.hp < tank.max_hp * 0.36)
                && (close_inf_cnt >= 2
                    || (close_inf_cnt >= 1 && (has_fort_close || tank.hp < tank.max_hp * 0.55))));
        if should_kite {
            if tank_since >= 18 {
                let ex = threat_sum_x / (close_inf_cnt as f32);
                let ez = threat_sum_z / (close_inf_cnt as f32);
                let away_x = tank.x - ex;
                let away_z = tank.z - ez;
                let ad = (away_x * away_x + away_z * away_z).sqrt().max(0.5);
                let raw_x = (ex + (away_x / ad) * 19.8).clamp(5.0, obs.map_width as f32 - 5.0);
                let raw_z = (ez + (away_z / ad) * 19.8).clamp(5.0, obs.map_height as f32 - 5.0);
                let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 6);
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        x: kx,
                        z: kz,
                        shift_queue: false,
                    },
                ));
            }
            continue;
        }

        // 1a. Ultra-safe Opportunistic Tank Crush on isolated unfortified Infantry or Engineers
        let max_crush_r = genome.tank_crush_radius.min(12.5);
        let crush_r2 = max_crush_r * max_crush_r;
        let enemy_tank_very_close = obs
            .enemy_units
            .iter()
            .any(|e| e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < 20.0 * 20.0);
        let can_safely_crush =
            tank.hp >= tank.max_hp * 0.65 && !enemy_tank_very_close && close_inf_cnt <= 1;

        let crush_victim = if can_safely_crush {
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
                    if hostile_inf_around >= 2 {
                        return false;
                    }
                    !obs.enemy_buildings.iter().any(|eb| {
                        eb.kind.is_production()
                            && dist_sq(e.x, e.z, eb.x, eb.z) < 5.5 * 5.5
                            && obs
                                .my_units
                                .iter()
                                .chain(obs.ally_units.iter())
                                .filter(|a| {
                                    a.kind == UnitKind::Tank
                                        && dist_sq(a.x, a.z, eb.x, eb.z) < 26.0 * 26.0
                                })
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
            let retrack_cd = if d < 12.0 { 8 } else { 14 };
            if tank_since >= retrack_cd {
                let mut target = (victim.x, victim.z);
                for over in [2.4_f32, 1.3, 0.7] {
                    let ox = (victim.x + (dx / d) * over).clamp(4.0, obs.map_width as f32 - 4.0);
                    let oz = (victim.z + (dz / d) * over).clamp(4.0, obs.map_height as f32 - 4.0);
                    if obs.terrain.is_terrain_passable(UnitKind::Tank, ox, oz) {
                        target = (ox, oz);
                        break;
                    }
                }
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        x: target.0,
                        z: target.1,
                        shift_queue: false,
                    },
                ));
            }
            continue;
        }

        // 1b. Clear explosive blast zone (< 6 tiles of sieged enemy production buildings)
        if let Some(eb) = obs.enemy_buildings.iter().find(|b| {
            b.kind.is_production()
                && dist_sq(tank.x, tank.z, b.x, b.z) < 6.0 * 6.0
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
            if tank_since >= 20 {
                let (bx, bz) = siege_arc_point(
                    obs,
                    eb.x,
                    eb.z,
                    home_x,
                    home_z,
                    genome.tank_siege_standoff,
                    false,
                );
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        x: bx,
                        z: bz,
                        shift_queue: false,
                    },
                ));
            }
            continue;
        }

        // 1c. Scrap Denial: if high-value scrap (>= 200cr) lies close (< 9.5 tiles) near enemies
        //     and NO friendly Engineer is nearby to salvage it, roll over it to deny enemy salvage!
        if is_attacker && !obs.enemy_units.is_empty() && tank_since >= 25 {
            if let Some(deny_scrap) = obs.visible_scrap.iter().find(|s| {
                s.credit_value >= 200
                    && dist_sq(tank.x, tank.z, s.x, s.z) < 9.5 * 9.5
                    && obs.terrain.is_terrain_passable(UnitKind::Tank, s.x, s.z)
                    && !obs.my_units.iter().chain(obs.ally_units.iter()).any(|a| {
                        a.kind == UnitKind::Engineer && dist_sq(a.x, a.z, s.x, s.z) < 26.0 * 26.0
                    })
                    && obs.enemy_units.iter().any(|e| {
                        e.kind == UnitKind::Engineer && dist_sq(e.x, e.z, s.x, s.z) < 28.0 * 28.0
                    })
            }) {
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        x: deny_scrap.x,
                        z: deny_scrap.z,
                        shift_queue: false,
                    },
                ));
                continue;
            }
        }

        // 1d. Stationary cannon sweet-spot (15.5..=22.8 tiles): focus-fire shared_focus_tank
        //     up to 23.0t regardless of HP so opening volleys insta-delete one Tank cleanly!
        if !tank.is_moving() {
            let in_sweet_spot = obs.enemy_units.iter().any(|e| {
                !e.kind.is_air()
                    && dist_sq(tank.x, tank.z, e.x, e.z) >= 15.5 * 15.5
                    && dist_sq(tank.x, tank.z, e.x, e.z) <= 22.8 * 22.8
            });
            let focus_finish = shared_focus_tank.is_some_and(|ft| {
                dist_sq(tank.x, tank.z, ft.x, ft.z) <= 23.0 * 23.0
            });
            let eng_snipe_ok = obs.enemy_units.iter().any(|e| {
                e.kind == UnitKind::Engineer
                    && (!enemy_tank_dueling || e.is_working())
                    && dist_sq(tank.x, tank.z, e.x, e.z) <= 20.0 * 20.0
                    && eng_snipe_counts.get(&e.id).copied().unwrap_or(0) == 0
            });
            if in_sweet_spot && !focus_finish && !eng_snipe_ok {
                continue;
            }
        }

        // 1e. Coordinated Tank focus-fire (<= 23.0 tiles regardless of HP!) + capped working-Engineer sniping:
        let prio_unit = obs
            .enemy_units
            .iter()
            .filter(|e| {
                let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                if e.kind == UnitKind::Engineer && d2 < 23.5 * 23.5 {
                    let already_sniped = eng_snipe_counts.get(&e.id).copied().unwrap_or(0);
                    if enemy_tank_dueling && (!e.is_working() || already_sniped >= 1) {
                        return false;
                    }
                    let guarded = obs.enemy_units.iter().any(|o| {
                        o.kind != UnitKind::Engineer && dist_sq(o.x, o.z, e.x, e.z) < 14.0 * 14.0
                    });
                    return !guarded || d2 <= 20.0 * 20.0;
                }
                if e.kind == UnitKind::Tank && d2 <= 23.0 * 23.0 {
                    let is_shared = shared_focus_tank.is_some_and(|ft| ft.id == e.id);
                    let can_engage = is_shared
                        || d2 <= 18.2 * 18.2
                        || e.hp < e.max_hp * 0.68
                        || tank.is_moving();
                    let inf_screen = !enemy_tank_dueling
                        && obs.enemy_units.iter().any(|o| {
                            o.kind == UnitKind::Infantry && dist_sq(o.x, o.z, e.x, e.z) < 12.0 * 12.0
                        });
                    return can_engage && !inf_screen;
                }
                false
            })
            .min_by(|a, b| {
                let score = |e: &ObservedUnit| -> f32 {
                    let d = dist_sq(tank.x, tank.z, e.x, e.z).sqrt();
                    if e.kind == UnitKind::Engineer {
                        if enemy_tank_dueling { d * 0.65 + 14.0 } else { d * 0.40 }
                    } else {
                        let shared_bonus = if shared_focus_tank.is_some_and(|ft| ft.id == e.id) {
                            -22.0
                        } else {
                            0.0
                        };
                        (e.hp / e.max_hp.max(1.0)) * 40.0 + d * 0.35 + 4.0 + shared_bonus
                    }
                };
                score(a).total_cmp(&score(b))
            });
        if let Some(target) = prio_unit {
            if target.kind == UnitKind::Engineer {
                *eng_snipe_counts.entry(target.id).or_insert(0) += 1;
            }
            let fast_switch = shared_focus_tank.is_some_and(|ft| ft.id == target.id)
                && target.hp < target.max_hp * 0.55
                && tank_since >= 35;
            if (!tank.is_busy && tank_since >= 25) || fast_switch || tank_since >= 58 {
                tank_attack_batches
                    .entry(target.id)
                    .or_default()
                    .push(tank.id);
            }
            continue;
        }

        // 2. Direct siege focus-fire on enemy production building (avoid clustering if > 2 Tanks)
        let enemy_tank_near = obs.enemy_units.iter().any(|e| {
            e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < 24.0 * 24.0
        });
        let close_inf_near = obs.enemy_units.iter().any(|e| {
            e.kind == UnitKind::Infantry
                && !e.is_garrisoned()
                && dist_sq(tank.x, tank.z, e.x, e.z) < 13.5 * 13.5
        });
        let siege_bldg = obs
            .enemy_buildings
            .iter()
            .filter(|b| {
                let finishing_blow = b.hp < b.max_hp * 0.45;
                let enemy_tank_guarding = obs.enemy_units.iter().any(|e| {
                    e.kind == UnitKind::Tank && dist_sq(e.x, e.z, b.x, b.z) < 18.0 * 18.0
                });
                b.kind.is_production()
                    && (is_attacker || dist_sq(tank.x, tank.z, b.x, b.z) < 48.0 * 48.0)
                    && (finishing_blow
                        || (!enemy_tank_near && !close_inf_near && !enemy_tank_guarding))
            })
            .min_by(|a, b| {
                let sa =
                    dist_sq(tank.x, tank.z, a.x, a.z).sqrt() + (a.hp / a.max_hp.max(1.0)) * 30.0;
                let sb =
                    dist_sq(tank.x, tank.z, b.x, b.z).sqrt() + (b.hp / b.max_hp.max(1.0)) * 30.0;
                sa.total_cmp(&sb)
            });

        if let Some(bldg) = siege_bldg {
            // Only focus-fire AttackEntity when <= 2 Tanks or finishing a low-HP building;
            // larger Tank packs use wide FormationMove concaves so all Tanks fire without blocking LoF!
            let finishing = bldg.hp < bldg.max_hp * 0.40;
            if tanks.len() <= 2 || finishing {
                if (!tank.is_busy && tank_since >= 35) || tank_since >= 80 {
                    tank_attack_batches
                        .entry(bldg.id)
                        .or_default()
                        .push(tank.id);
                }
                continue;
            }
        }

        // 3. Demolish contested / enemy-garrisoned civilian buildings from 18-tile cannon standoff
        if !enemy_tank_near && !close_inf_near {
            let contested_civ = obs
                .civilian_buildings
                .iter()
                .filter(|c| {
                    if c.team == obs.team_id {
                        return false;
                    }
                    let known = mem.contested_civ_buildings.contains_key(&c.id);
                    let max_r = if known { 62.0 } else { 38.0 };
                    dist_sq(tank.x, tank.z, c.x, c.z) < max_r * max_r
                        && (known
                            || obs
                                .enemy_units
                                .iter()
                                .any(|e| dist_sq(e.x, e.z, c.x, c.z) < 16.0 * 16.0))
                })
                .min_by(|a, b| {
                    let ga = if mem.contested_civ_buildings.contains_key(&a.id) {
                        0.0
                    } else {
                        22.0
                    };
                    let gb = if mem.contested_civ_buildings.contains_key(&b.id) {
                        0.0
                    } else {
                        22.0
                    };
                    let sa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.65
                        + (a.hp / a.max_hp.max(1.0)) * 45.0
                        + ga;
                    let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.65
                        + (b.hp / b.max_hp.max(1.0)) * 45.0
                        + gb;
                    sa.total_cmp(&sb)
                });

            if let Some(civ) = contested_civ {
                if (!tank.is_busy && tank_since >= 30) || tank_since >= 65 {
                    tank_attack_batches.entry(civ.id).or_default().push(tank.id);
                }
                continue;
            }
        }

        if (!tank.is_busy && tank_since >= 35) || tank_since >= 115 {
            if is_attacker {
                attack_tanks.push(tank.id);
            } else {
                staging_tanks.push(tank.id);
            }
        }
    }

    for (tid, uids) in tank_attack_batches {
        out_cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::AttackEntity {
                player_id: obs.player_id,
                unit_ids: uids,
                target_id: tid,
                shift_queue: false,
            },
        ));
    }

    if !attack_tanks.is_empty() {
        let ((tx, tz), is_standoff_arc) =
            pick_ground_combat_target_ex(obs, mem, genome, true, true);
        mem.last_tank_group_cmd_tick = obs.tick;
        let visible_ground_enemy = obs.enemy_units.iter().any(|e| !e.kind.is_air())
            || obs
                .enemy_buildings
                .iter()
                .any(|b| b.kind.is_production());

        if visible_ground_enemy {
            let (cx, cz) = unit_group_centroid(&tanks, &attack_tanks, home_x, home_z);
            let dx = tx - cx;
            let dz = tz - cz;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let facing = dz.atan2(dx);
            // Fix double-standoff bug: never subtract another 20.8 tiles if target is already a siege_arc_point!
            let (fx, fz) = if !is_standoff_arc && d > 21.5 && d < 54.0 {
                let raw_x = (tx - (dx / d) * 20.8).clamp(5.0, obs.map_width as f32 - 5.0);
                let raw_z = (tz - (dz / d) * 20.8).clamp(5.0, obs.map_height as f32 - 5.0);
                obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8)
            } else {
                (tx, tz)
            };
            if attack_tanks.len() >= 2 && d <= 44.0 {
                out_cmds.push((
                    CommandPriority::ArmyMovement,
                    PlayerCommand::FormationMove {
                        player_id: obs.player_id,
                        unit_ids: attack_tanks,
                        center_x: fx,
                        center_z: fz,
                        facing_rad: facing,
                        spacing: genome.formation_spacing_tank.max(4.6),
                        shift_queue: false,
                    },
                ));
            } else {
                out_cmds.push((
                    CommandPriority::ArmyMovement,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: attack_tanks,
                        x: fx,
                        z: fz,
                        shift_queue: false,
                    },
                ));
            }
        } else {
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: attack_tanks,
                    x: tx,
                    z: tz,
                    shift_queue: false,
                },
            ));
        }
    }

    if !staging_tanks.is_empty() {
        let ((tx, tz), is_standoff_arc) = pick_ground_combat_target_ex(obs, mem, genome, true, false);
        let visible_ground_enemy = obs.enemy_units.iter().any(|e| !e.kind.is_air());
        if obs.tick < mem.wave_regroup_until_tick {
            let (sx, sz) = mem.staging_point(obs, genome.staging_dist.min(15.0));
            out_cmds.push((
                CommandPriority::CriticalSurvival,
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: staging_tanks,
                    x: sx,
                    z: sz,
                    shift_queue: false,
                },
            ));
        } else if visible_ground_enemy && !is_standoff_arc {
            let (cx, cz) = unit_group_centroid(&tanks, &staging_tanks, home_x, home_z);
            let dx = tx - cx;
            let dz = tz - cz;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let facing = dz.atan2(dx);
            let raw_x = (tx - (dx / d) * 20.5).clamp(5.0, obs.map_width as f32 - 5.0);
            let raw_z = (tz - (dz / d) * 20.5).clamp(5.0, obs.map_height as f32 - 5.0);
            let (fx, fz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8);
            let clear_of_base = dist_sq(fx, fz, home_x, home_z) >= 8.0 * 8.0;
            if d > 22.5 {
                if staging_tanks.len() >= 2 && d <= 44.0 {
                    out_cmds.push((
                        CommandPriority::ArmyMovement,
                        PlayerCommand::FormationMove {
                            player_id: obs.player_id,
                            unit_ids: staging_tanks,
                            center_x: fx,
                            center_z: fz,
                            facing_rad: facing,
                            spacing: genome.formation_spacing_tank.max(4.6),
                            shift_queue: false,
                        },
                    ));
                } else {
                    out_cmds.push((
                        CommandPriority::ArmyMovement,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: staging_tanks,
                            x: fx,
                            z: fz,
                            shift_queue: false,
                        },
                    ));
                }
            } else if d < 15.5 && clear_of_base {
                // Too close to enemy Bazookas/Tanks: back off to 20.5 standoff instead of raw-Move dive!
                out_cmds.push((
                    CommandPriority::ArmyMovement,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: staging_tanks,
                        x: fx,
                        z: fz,
                        shift_queue: false,
                    },
                ));
            }
        } else if staging_tanks.len() >= 2 && obs.enemy_units.is_empty() && obs.enemy_buildings.is_empty()
        {
            let facing = (tz - home_z).atan2(tx - home_x);
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: staging_tanks,
                    center_x: tx,
                    center_z: tz,
                    facing_rad: facing,
                    spacing: genome.formation_spacing_tank.max(4.4),
                    shift_queue: false,
                },
            ));
        } else {
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: staging_tanks,
                    x: tx,
                    z: tz,
                    shift_queue: false,
                },
            ));
        }
    }
}

/// Runs Helicopter micro: manual Helipad reload, 18.5-tile AA-safe rocket standoff,
/// air-to-air interception, anti-armor raids, and FoW recon sweeps.
pub fn micro_helicopters(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    out_cmds: &mut Vec<(CommandPriority, PlayerCommand)>,
) {
    let helis: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Helicopter)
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

    for (h_idx, heli) in helis.iter().enumerate() {
        // 1. MANDATORY MANUAL HELIPAD RELOAD
        let needs_reload = heli.rocket_count <= genome.heli_reload_rockets
            || heli.is_low_ammo()
            || (heli.rocket_count < defaults().helicopter.max_rockets
                && heli.hp < heli.max_hp * genome.heli_retreat_hp_ratio);
        if needs_reload || mem.reloading_helis.contains(&heli.id) {
            if heli.rocket_count >= defaults().helicopter.max_rockets {
                mem.reloading_helis.remove(&heli.id);
            } else if !friendly_pads.is_empty() {
                let already_ordered = mem.reloading_helis.contains(&heli.id);
                let at_helipad = friendly_pads
                    .iter()
                    .any(|p| dist_sq(heli.x, heli.z, p.x, p.z) <= 4.8 * 4.8);
                let last = mem.last_order_tick.get(&heli.id).copied().unwrap_or(0);
                if !already_ordered
                    || (!at_helipad && !heli.is_busy && obs.tick.saturating_sub(last) >= 160)
                {
                    let pad = friendly_pads
                        .iter()
                        .min_by(|a, b| {
                            let pa = if a.is_reloading_heli() { 900.0 } else { 0.0 }
                                + dist_sq(heli.x, heli.z, a.x, a.z);
                            let pb = if b.is_reloading_heli() { 900.0 } else { 0.0 }
                                + dist_sq(heli.x, heli.z, b.x, b.z);
                            pa.total_cmp(&pb)
                        })
                        .copied()
                        .unwrap();
                    out_cmds.push((
                        CommandPriority::CriticalSurvival,
                        PlayerCommand::HelipadReload {
                            player_id: obs.player_id,
                            heli_ids: vec![heli.id],
                            helipad_id: pad.id,
                            shift_queue: false,
                        },
                    ));
                }
                continue;
            }
        }

        // 2. Loaded Helicopter combat targeting
        let last = mem.last_order_tick.get(&heli.id).copied().unwrap_or(0);
        let heli_since = obs.tick.saturating_sub(last);
        if (heli.is_busy && heli_since < 35) || heli_since < 18 {
            continue;
        }

        let high_value_target = obs
            .enemy_units
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    UnitKind::Helicopter | UnitKind::Tank | UnitKind::Engineer
                ) || dist_sq(e.x, e.z, home_x, home_z) < 48.0 * 48.0
            })
            .min_by(|a, b| {
                let score = |e: &ObservedUnit| -> f32 {
                    let d = dist_sq(heli.x, heli.z, e.x, e.z).sqrt();
                    let mult = match e.kind {
                        UnitKind::Helicopter if heli.rocket_count > 0 => 0.42,
                        UnitKind::Tank => 0.55,
                        UnitKind::Engineer => 0.80,
                        UnitKind::Infantry => 1.55,
                        UnitKind::Helicopter => 99.0,
                    };
                    d * mult
                };
                score(a).total_cmp(&score(b))
            });

        if let Some(target) = high_value_target {
            let aa_near = !target.kind.is_air()
                && heli.rocket_count > 0
                && obs.enemy_units.iter().any(|e| {
                    e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, target.x, target.z) < 17.5 * 17.5
                });
            if aa_near {
                // Hover at 18.5-19.5 tile rocket standoff (outside 16-tile rifle range!) with lateral fan
                let base_ang = (home_z - target.z).atan2(home_x - target.x);
                let fan = ((h_idx % 5) as f32 - 2.0) * 0.28;
                let ang = base_ang + fan;
                let sx = (target.x + ang.cos() * genome.heli_standoff_dist.max(18.5))
                    .clamp(5.0, obs.map_width as f32 - 5.0);
                let sz = (target.z + ang.sin() * genome.heli_standoff_dist.max(18.5))
                    .clamp(5.0, obs.map_height as f32 - 5.0);
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        x: sx,
                        z: sz,
                        shift_queue: false,
                    },
                ));
            } else {
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::AttackEntity {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        target_id: target.id,
                        shift_queue: false,
                    },
                ));
            }
            continue;
        }

        let best_bldg = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production())
            .min_by(|a, b| {
                let sa =
                    dist_sq(heli.x, heli.z, a.x, a.z).sqrt() + (a.hp / a.max_hp.max(1.0)) * 25.0;
                let sb =
                    dist_sq(heli.x, heli.z, b.x, b.z).sqrt() + (b.hp / b.max_hp.max(1.0)) * 25.0;
                sa.total_cmp(&sb)
            });

        if let Some(bldg) = best_bldg {
            let aa_near = heli.rocket_count > 0
                && obs.enemy_units.iter().any(|e| {
                    e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, bldg.x, bldg.z) < 18.0 * 18.0
                });
            if aa_near {
                let base_ang = (home_z - bldg.z).atan2(home_x - bldg.x);
                let fan = ((h_idx % 5) as f32 - 2.0) * 0.28;
                let ang = base_ang + fan;
                let sx = (bldg.x + ang.cos() * genome.heli_standoff_dist.max(18.5))
                    .clamp(5.0, obs.map_width as f32 - 5.0);
                let sz = (bldg.z + ang.sin() * genome.heli_standoff_dist.max(18.5))
                    .clamp(5.0, obs.map_height as f32 - 5.0);
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        x: sx,
                        z: sz,
                        shift_queue: false,
                    },
                ));
            } else {
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::AttackEntity {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        target_id: bldg.id,
                        shift_queue: false,
                    },
                ));
            }
            continue;
        }

        // 2b. Rocket-strike confirmed contested civilian buildings
        if heli.rocket_count > 3 {
            let best_civ = obs
                .civilian_buildings
                .iter()
                .filter(|c| {
                    c.team != obs.team_id
                        && mem.contested_civ_buildings.contains_key(&c.id)
                        && dist_sq(heli.x, heli.z, c.x, c.z) < 90.0 * 90.0
                })
                .min_by(|a, b| {
                    let sa = dist_sq(heli.x, heli.z, a.x, a.z).sqrt() * 0.6
                        + (a.hp / a.max_hp.max(1.0)) * 45.0;
                    let sb = dist_sq(heli.x, heli.z, b.x, b.z).sqrt() * 0.6
                        + (b.hp / b.max_hp.max(1.0)) * 45.0;
                    sa.total_cmp(&sb)
                });
            if let Some(civ) = best_civ {
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::AttackEntity {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        target_id: civ.id,
                        shift_queue: false,
                    },
                ));
                continue;
            }
        }

        // 3. Fast air recon sweep over unexplored/shrouded sectors
        let (sx, sz) = pick_exploration_target(
            obs,
            home_x,
            home_z,
            &mem.remembered_enemy_buildings,
            mem.scout_phase.wrapping_add(heli.id),
            true,
        );
        out_cmds.push((
            CommandPriority::ArmyMovement,
            PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: vec![heli.id],
                x: sx,
                z: sz,
                shift_queue: false,
            },
        ));
    }
}

/// Chooses the main ground objective (defend base -> visible enemy unit/building -> FoW exploration).
fn pick_ground_combat_target(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    genome: &BotGenome,
    prefer_buildings: bool,
    is_attacker: bool,
) -> (f32, f32) {
    pick_ground_combat_target_ex(obs, mem, genome, prefer_buildings, is_attacker).0
}

fn pick_ground_combat_target_ex(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    genome: &BotGenome,
    prefer_buildings: bool,
    is_attacker: bool,
) -> ((f32, f32), bool) {
    let (home_x, home_z) = mem.home(obs);

    // 1. Defend own & teammate production buildings (and nearby Oil Derricks against raiders!)
    if let Some(threat) = obs
        .enemy_units
        .iter()
        .filter(|e| {
            if prefer_buildings && e.kind.is_air() {
                return false;
            }
            if dist_sq(e.x, e.z, home_x, home_z) < 52.0 * 52.0 {
                return true;
            }
            if obs
                .ally_buildings
                .iter()
                .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 46.0 * 46.0)
            {
                return true;
            }
            false
        })
        .min_by(|a, b| {
            dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
        })
    {
        return ((threat.x, threat.z), false);
    }

    // 1b. If staging for a coordinated wave and base is safe, mass at forward staging point
    if !is_attacker {
        return (mem.staging_point(obs, genome.staging_dist.min(15.0)), false);
    }

    // 2. Attack visible enemy production buildings
    if prefer_buildings {
        if let Some(eb) = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production())
            .min_by(|a, b| {
                dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
            })
        {
            return (
                siege_arc_point(
                    obs,
                    eb.x,
                    eb.z,
                    home_x,
                    home_z,
                    genome.tank_siege_standoff.max(20.8),
                    false,
                ),
                true,
            );
        }
    }

    // 3. Engage nearest visible enemy unit (ground-only for Tanks)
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
                (
                    siege_arc_point(
                        obs,
                        eb.x,
                        eb.z,
                        home_x,
                        home_z,
                        genome.tank_siege_standoff,
                        false,
                    ),
                    true,
                )
            } else {
                (
                    siege_arc_point(
                        obs,
                        eb.x,
                        eb.z,
                        home_x,
                        home_z,
                        genome.inf_flank_standoff + 0.5,
                        true,
                    ),
                    true,
                )
            };
        }
        if prefer_buildings && enemy.is_garrisoned() {
            if let Some(civ) = obs
                .civilian_buildings
                .iter()
                .find(|c| c.team != obs.team_id && dist_sq(enemy.x, enemy.z, c.x, c.z) < 6.5 * 6.5)
            {
                return (
                    siege_arc_point(
                        obs,
                        civ.x,
                        civ.z,
                        home_x,
                        home_z,
                        genome.tank_siege_standoff + 0.5,
                        false,
                    ),
                    true,
                );
            }
        }
        return ((enemy.x, enemy.z), false);
    }

    // 4. Visible enemy buildings for Infantry: flank on wings
    if let Some(eb) = obs
        .enemy_buildings
        .iter()
        .filter(|b| b.kind.is_production())
        .min_by(|a, b| {
            dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
        })
    {
        return (
            siege_arc_point(obs, eb.x, eb.z, home_x, home_z, genome.inf_flank_standoff, true),
            true,
        );
    }

    // 5. Push remembered enemy building or committed FoW exploration sector
    if let Some(&(rx, rz)) = mem.remembered_enemy_buildings.first() {
        return ((rx, rz), false);
    }
    if let Some((sx, sz, _)) = mem.committed_sector {
        return ((sx, sz), false);
    }
    (
        pick_exploration_target(
            obs,
            home_x,
            home_z,
            &mem.remembered_enemy_buildings,
            mem.scout_phase,
            false,
        ),
        false,
    )
}

/// Computes a per-player standoff siege point on a clean firing concave around `(bx, bz)`.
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
        side * (1.15 + wing_slot * 0.24)
    } else {
        let slot = ((obs.player_id as usize) % 7) as f32 - 3.0;
        slot * 0.34
    };
    let min_dist_sq = (standoff * 0.72).powi(2);
    let max_x = obs.map_width as f32 - 6.0;
    let max_z = obs.map_height as f32 - 6.0;
    for cand_ang in [base_ang + offset, base_ang - offset, base_ang] {
        let raw_x = (bx + cand_ang.cos() * standoff).clamp(6.0, max_x);
        let raw_z = (bz + cand_ang.sin() * standoff).clamp(6.0, max_z);
        if dist_sq(raw_x, raw_z, bx, bz) >= min_dist_sq {
            return obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8);
        }
    }
    let raw_x = (bx + base_ang.cos() * standoff).clamp(6.0, max_x);
    let raw_z = (bz + base_ang.sin() * standoff).clamp(6.0, max_z);
    obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8)
}

/// Finds a safe anchor slightly behind `home` (away from map center) for idle Engineers.
fn safe_home_anchor(obs: &BotObservation<'_>, home_x: f32, home_z: f32) -> (f32, f32) {
    let cx = obs.map_width as f32 * 0.5;
    let cz = obs.map_height as f32 * 0.5;
    let dx = home_x - cx;
    let dz = home_z - cz;
    let d = (dx * dx + dz * dz).sqrt().max(1.0);
    let raw_x = (home_x + (dx / d) * 6.5).clamp(6.0, obs.map_width as f32 - 6.0);
    let raw_z = (home_z + (dz / d) * 6.5).clamp(6.0, obs.map_height as f32 - 6.0);
    obs.find_nearest_fair_passable(UnitKind::Engineer, raw_x, raw_z, 8)
}

/// Finds the nearest passable `TerrainCell::Forest` tile within `max_radius` tiles of `(x, z)`
/// (100% static terrain query — strictly FoW-fair!), or falls back to `find_nearest_fair_passable`.
fn prefer_forest_or_passable(
    obs: &BotObservation<'_>,
    x: f32,
    z: f32,
    max_radius: i32,
) -> (f32, f32) {
    let cx = x.clamp(4.0, obs.map_width as f32 - 4.0);
    let cz = z.clamp(4.0, obs.map_height as f32 - 4.0);
    let bx = cx.floor() as i32;
    let bz = cz.floor() as i32;
    let w = obs.map_width as i32;
    let h = obs.map_height as i32;

    if bx >= 3
        && bx < w - 3
        && bz >= 3
        && bz < h - 3
        && obs.terrain.cell_at(bx as u32, bz as u32) == TerrainCell::Forest
        && obs.is_fair_passable(UnitKind::Infantry, cx, cz)
    {
        return (cx, cz);
    }

    let mut best: Option<(i32, f32, f32)> = None;
    for r in 1..=max_radius {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs() != r && dz.abs() != r {
                    continue;
                }
                let ix = bx + dx;
                let iz = bz + dz;
                if ix < 3 || ix >= w - 3 || iz < 3 || iz >= h - 3 {
                    continue;
                }
                if obs.terrain.cell_at(ix as u32, iz as u32) == TerrainCell::Forest {
                    let tx = ix as f32 + 0.5;
                    let tz = iz as f32 + 0.5;
                    if obs.is_fair_passable(UnitKind::Infantry, tx, tz) {
                        let d2 = dx * dx + dz * dz;
                        if best.is_none_or(|b| d2 < b.0) {
                            best = Some((d2, tx, tz));
                        }
                    }
                }
            }
        }
        if let Some((_, fx, fz)) = best {
            return (fx, fz);
        }
    }

    obs.find_nearest_fair_passable(UnitKind::Infantry, cx, cz, 8)
}

/// Strictly own-half static-terrain waypoint sweep for Infantry #1 until >= 1 natural Derrick
/// is revealed (highest own-half hilltop via `sample_height` + ±36° flanks, never entering foe side!).
fn own_half_derrick_scout_waypoint(
    obs: &BotObservation<'_>,
    home_x: f32,
    home_z: f32,
) -> Option<(f32, f32)> {
    let has_t2 = obs.my_buildings.iter().any(|b| {
        matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad) && b.is_complete()
    });
    if has_t2 || obs.tick >= 2600 {
        return None;
    }
    let w = obs.map_width as f32;
    let h = obs.map_height as f32;
    let cx = w * 0.5;
    let cz = h * 0.5;
    let opp_x = (w - home_x).clamp(12.0, w - 12.0);
    let opp_z = (h - home_z).clamp(12.0, h - 12.0);
    let own_half_found = obs
        .oil_derricks
        .iter()
        .filter(|d| dist_sq(home_x, home_z, d.x, d.z) <= dist_sq(opp_x, opp_z, d.x, d.z) * 1.04)
        .count();
    if own_half_found >= 2 {
        return None;
    }

    let max_r = (w.hypot(h) * 0.44).clamp(78.0, 145.0);
    let max_r2 = max_r * max_r;
    let mut best_hill: Option<(f32, f32, f32)> = None;
    let mut gz = 14usize;
    while gz + 14 < obs.map_height as usize {
        let mut gx = 14usize;
        while gx + 14 < obs.map_width as usize {
            let tx = gx as f32 + 0.5;
            let tz = gz as f32 + 0.5;
            let d2h = dist_sq(tx, tz, home_x, home_z);
            let d2o = dist_sq(tx, tz, opp_x, opp_z);
            if d2h >= 26.0 * 26.0
                && d2h <= max_r2
                && d2h < d2o * 0.96
                && obs.is_fair_passable(UnitKind::Infantry, tx, tz)
            {
                let elev = obs.terrain.sample_height(tx, tz);
                let score = elev - d2h.sqrt() * 0.012;
                if best_hill.is_none_or(|b| score > b.0) {
                    best_hill = Some((score, tx, tz));
                }
            }
            gx += 8;
        }
        gz += 8;
    }

    let base_ang = (cz - home_z).atan2(cx - home_x);
    let flank_r = (w.min(h) * 0.31).clamp(46.0, 96.0);
    let mut cands: Vec<(f32, f32)> = Vec::with_capacity(3);
    if let Some((_, hx, hz)) = best_hill {
        cands.push((hx, hz));
    }
    for ang_off in [0.64_f32, -0.64_f32] {
        let ang = base_ang + ang_off;
        let fx = (home_x + ang.cos() * flank_r).clamp(12.0, w - 12.0);
        let fz = (home_z + ang.sin() * flank_r).clamp(12.0, h - 12.0);
        cands.push(obs.find_nearest_fair_passable(UnitKind::Infantry, fx, fz, 8));
    }

    for (wx, wz) in cands {
        if obs.fow_at(wx, wz) == rts_sim::FowState::Unexplored {
            return Some((wx, wz));
        }
    }
    None
}

#[inline]
fn dist_sq(ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    let dx = ax - bx;
    let dz = az - bz;
    dx * dx + dz * dz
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
