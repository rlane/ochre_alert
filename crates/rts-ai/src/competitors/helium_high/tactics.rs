//! Combined-arms unit micro-controllers (Engineer, Infantry, Tank, Helicopter).
//!
//! Strictly consumes FoW-filtered [`BotObservation`] and emits prioritized [`PlayerCommand`]s
//! via [`CmdQueue`] so tactical memory only mutates for admitted commands.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::vars::{defaults, DefaultStats};
use rts_sim::types::{BuildingKind, PlayerCommand, TerrainCell, UnitKind, NEUTRAL_ID};

use crate::apm::CommandPriority;
use crate::genome::BotGenome;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};
use super::cmd::{CmdEffect, CmdQueue, EngRole};
use super::planner::{desired_next_building, find_build_site, pick_exploration_target, EnemyIntel, TechFocus};

/// Tracks an in-flight `BuildOrder` (remember: site is NOT reserved until Engineer arrives!).
#[derive(Debug, Clone, Copy)]
pub struct PendingBuild {
    pub engineer_id: u32,
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub issued_tick: u32,
}

/// Persistent tactical memory for a single bot across decision ticks.
#[derive(Debug, Clone, Default)]
pub struct TacticalMemory {
    pub home_pos: Option<(f32, f32)>,
    pub pending_build: Option<PendingBuild>,
    pub build_retry_count: u32,
    pub rallied_buildings: Vec<u32>,
    /// Helicopters currently returning to / reloading at a friendly Helipad.
    pub reloading_helis: BTreeSet<u32>,
    /// Last-seen positions of enemy production buildings (remembered even in shroud).
    pub remembered_enemy_buildings: Vec<(f32, f32)>,
    /// Civilian building IDs recently observed housing revealed enemy fire or already under
    /// allied urban demolition (100% FoW-fair).
    pub contested_civ_buildings: BTreeMap<u32, u32>,
    /// Committed exploration/attack sector so armies don't oscillate mid-march.
    pub committed_sector: Option<(f32, f32, u32)>,
    /// Units already released into an active combined-arms assault wave (newly built units stage first!).
    pub committed_attackers: BTreeSet<u32>,
    pub wave_state_tick: u32,
    /// Cooldown tick per unit ID (ONLY updated for APM-admitted commands!).
    pub last_order_tick: BTreeMap<u32, u32>,
    /// Last role issued to each friendly Engineer (to preempt salvage for urgent build/repair).
    pub eng_roles: BTreeMap<u32, EngRole>,
    /// Synchronized group-order ticks for Infantry & Tank formations.
    pub last_inf_group_cmd_tick: u32,
    pub last_tank_group_cmd_tick: u32,
    /// Regroup cooldown tick after aborting an outgunned forward wave (Lanchester discipline).
    pub regroup_until_tick: u32,
    /// Brief window to emit an immediate CriticalSurvival retreat Move after a wave abort.
    pub abort_retreat_until: u32,
    /// Dedicated pre-Factory FoW scout Infantry (spots own-half Oil Derricks + early rushes).
    pub scout_id: Option<u32>,
    /// Dedicated pre-Factory perimeter observer Infantry (watches mirrored enemy base for rush buildup).
    pub observer_id: Option<u32>,
    pub scout_step: u8,
    pub scout_phase: u32,
    /// Tracks every unique own Tank ID ever seen (latches `opening_armor_secured` once >= 2).
    pub seen_own_tank_ids: BTreeSet<u32>,
    /// Hysteresis set for wounded Tanks pulling back to 22.6t (enter <46%, hold <52%).
    pub wounded_tanks: BTreeSet<u32>,
    /// Last tick a real early Infantry rush was confirmed in FoW.
    pub rush_detected_tick: u32,
    /// Last tick >= 8 enemy Infantry were spotted anywhere (pre-Factory, no armor).
    pub mass_inf_seen_tick: u32,
    /// FoW-derived opponent tech intelligence persisted across shroud cycles.
    pub intel: EnemyIntel,
}

impl TacticalMemory {
    /// Updates `home_pos`, prunes dead units/reloads, updates FoW-only intel, and refreshes waves.
    pub fn refresh(&mut self, obs: &BotObservation<'_>, genome: &BotGenome) {
        // 1. Anchor home_pos to our own production building, starting/respawned Engineer, or ally building.
        if let Some(b) = obs.my_buildings.first() {
            self.home_pos = Some((b.x, b.z));
        } else if self.home_pos.is_none() || obs.my_units.iter().any(|u| u.kind == UnitKind::Engineer) {
            if let Some(eng) = obs.my_units.iter().find(|u| u.kind == UnitKind::Engineer) {
                if obs.my_buildings.is_empty() || self.home_pos.is_none() {
                    self.home_pos = Some((eng.x, eng.z));
                }
            } else if let Some(ally_b) = obs.ally_buildings.first() {
                self.home_pos = Some((ally_b.x, ally_b.z));
            }
        }

        // 2. Update FoW-only enemy intelligence (never forgets air/armor the moment it dips into shroud!)
        for u in &obs.my_units {
            if u.kind == UnitKind::Tank {
                self.seen_own_tank_ids.insert(u.id);
            }
        }
        self.intel.opening_armor_secured = self.seen_own_tank_ids.len() >= 2;
        self.wounded_tanks.retain(|&tid| {
            obs.my_units
                .iter()
                .find(|u| u.id == tid && u.kind == UnitKind::Tank)
                .is_some_and(|u| u.hp < u.max_hp * 0.52)
        });

        let (hx_r, hz_r) = self.home(obs);
        let map_mid_x = obs.map_width as f32 * 0.5;
        let map_mid_z = obs.map_height as f32 * 0.5;
        let half_diag_sq = dist_sq(hx_r, hz_r, map_mid_x, map_mid_z);
        let mut inf_now = 0usize;
        let mut inf_crossed_mid = 0usize;
        let mut atk_near_home = 0usize;
        for e in &obs.enemy_units {
            match e.kind {
                UnitKind::Helicopter => {
                    self.intel.ever_saw_air = true;
                    self.intel.last_air_seen_tick = obs.tick;
                }
                UnitKind::Tank => {
                    self.intel.ever_saw_armor = true;
                }
                UnitKind::Infantry => {
                    inf_now += 1;
                    if dist_sq(e.x, e.z, hx_r, hz_r) < half_diag_sq * 1.00 {
                        inf_crossed_mid += 1;
                    }
                    if dist_sq(e.x, e.z, hx_r, hz_r) < 38.0 * 38.0 {
                        atk_near_home += 1;
                    }
                }
                UnitKind::Engineer => {}
            }
        }
        if inf_now > self.intel.peak_inf_seen {
            self.intel.peak_inf_seen = inf_now;
        }
        let has_fac_intel = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
        if !has_fac_intel && obs.tick < 4400 {
            if !self.intel.ever_saw_armor && inf_now >= 8 {
                self.mass_inf_seen_tick = obs.tick;
                self.intel.enemy_mass_inf_seen = true;
            } else if self.intel.enemy_mass_inf_seen
                && (self.intel.ever_saw_armor || obs.tick.saturating_sub(self.mass_inf_seen_tick) > 480)
            {
                self.intel.enemy_mass_inf_seen = false;
            }

            let real_rush = !self.intel.ever_saw_armor
                && (inf_crossed_mid >= 4 || (atk_near_home >= 3 && obs.tick < 3800));
            if real_rush {
                self.rush_detected_tick = obs.tick;
                self.intel.rush_detected = true;
            } else if self.intel.rush_detected
                && (self.intel.ever_saw_armor
                    || (obs.tick.saturating_sub(self.rush_detected_tick) > 240
                        && inf_crossed_mid == 0
                        && atk_near_home == 0))
            {
                self.intel.rush_detected = false;
            }
        } else if has_fac_intel {
            self.intel.rush_detected = false;
            self.intel.enemy_mass_inf_seen = false;
        }
        for eb in &obs.enemy_buildings {
            match eb.kind {
                BuildingKind::Helipad => {
                    self.intel.ever_saw_air = true;
                    self.intel.last_air_seen_tick = obs.tick;
                }
                BuildingKind::Factory => {
                    self.intel.ever_saw_armor = true;
                }
                _ => {}
            }
        }

        // 3. Clear pending_build once the foundation appears nearby, or if Engineer died / timed out
        if let Some(pb) = self.pending_build {
            let eng_alive = obs.my_units.iter().any(|u| u.id == pb.engineer_id);
            let foundation_spawned = obs.my_buildings.iter().any(|b| {
                b.kind == pb.kind && dist_sq(b.x, b.z, pb.x, pb.z) < 9.0 * 9.0
            });
            let timed_out = obs.tick.saturating_sub(pb.issued_tick) > 220;
            if foundation_spawned {
                self.pending_build = None;
                self.build_retry_count = 0;
            } else if !eng_alive || timed_out {
                self.pending_build = None;
                self.build_retry_count = self.build_retry_count.wrapping_add(1);
            }
        }

        // 4. Prune reloading_helis once reloaded to full rockets or destroyed
        self.reloading_helis.retain(|&hid| {
            obs.my_units
                .iter()
                .find(|u| u.id == hid)
                .is_some_and(|u| u.rocket_count < defaults().helicopter.max_rockets)
        });

        // 5. Prune dead units periodically
        if obs.tick.is_multiple_of(100) {
            let alive: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
            self.last_order_tick.retain(|id, _| alive.contains(id));
            self.eng_roles.retain(|id, _| alive.contains(id));
        }

        // 6. Record visible enemy production buildings in memory, and remove cleared ones in live vision
        for eb in &obs.enemy_buildings {
            if eb.kind.is_production()
                && !self
                    .remembered_enemy_buildings
                    .iter()
                    .any(|&(rx, rz)| dist_sq(rx, rz, eb.x, eb.z) < 8.0 * 8.0)
            {
                self.remembered_enemy_buildings.push((eb.x, eb.z));
            }
        }
        self.remembered_enemy_buildings.retain(|&(rx, rz)| {
            if obs.fow_at(rx, rz) != rts_sim::FowState::Visible {
                return true;
            }
            obs.enemy_buildings
                .iter()
                .any(|eb| eb.kind.is_production() && dist_sq(eb.x, eb.z, rx, rz) < 9.0 * 9.0)
        });

        // 6b. Track contested / enemy-garrisoned civilian buildings (100% FoW-fair)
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

        // 7. Advance committed exploration sector only once scouted/cleared or timed out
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
            let timed_out = obs.tick.saturating_sub(set_tick) > 450;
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

        // 8. Per-wave reserve release (prevents 1-by-1 trickle feeding!)
        let alive_ids: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        self.committed_attackers.retain(|id| alive_ids.contains(id));

        let mut reserve_ids: Vec<u32> = Vec::new();
        let mut reserve_power = 0usize;
        let mut reserve_tanks = 0usize;
        for u in &obs.my_units {
            if self.committed_attackers.contains(&u.id) || u.is_garrisoned() {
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
        let committed_tanks_alive = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && self.committed_attackers.contains(&u.id))
            .count();
        let waited_long = obs.tick.saturating_sub(self.wave_state_tick)
            >= if has_factory {
                genome.wave_max_wait_ticks.max(460)
            } else {
                genome.wave_max_wait_ticks
            };
        let near_cap = (obs.economy.unit_count as usize) * 4 >= (obs.economy.unit_cap as usize) * 3;
        let team_under_attack = obs.enemy_units.iter().any(|e| {
            obs.my_buildings
                .iter()
                .chain(obs.ally_buildings.iter())
                .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 48.0 * 48.0)
        });
        let enemy_base_known =
            !obs.enemy_buildings.is_empty() || !self.remembered_enemy_buildings.is_empty();
        let enemy_bldg_low = obs
            .enemy_buildings
            .iter()
            .any(|b| b.kind.is_production() && b.hp < b.max_hp * 0.45);
        let (hx, hz) = self.home(obs);

        // Recall lone surviving Tanks OR abort locally outgunned forward waves (Lanchester discipline!)
        if has_factory && committed_tanks_alive >= 1 && !enemy_bldg_low && !team_under_attack {
            let fwd_attackers: Vec<&ObservedUnit> = obs
                .my_units
                .iter()
                .filter(|u| {
                    self.committed_attackers.contains(&u.id)
                        && dist_sq(u.x, u.z, hx, hz) > 54.0 * 54.0
                        && matches!(u.kind, UnitKind::Tank | UnitKind::Infantry | UnitKind::Helicopter)
                })
                .collect();
            if committed_tanks_alive == 1 {
                if let Some(lt) = fwd_attackers.iter().find(|u| u.kind == UnitKind::Tank) {
                    let enemy_close = obs
                        .enemy_units
                        .iter()
                        .any(|e| !e.kind.is_air() && dist_sq(e.x, e.z, lt.x, lt.z) < 24.0 * 24.0);
                    if !enemy_close {
                        self.committed_attackers.remove(&lt.id);
                    }
                }
            }
            if !fwd_attackers.is_empty() {
                let mut cx = 0.0_f32;
                let mut cz = 0.0_f32;
                let mut my_pwr = 0.0_f32;
                for u in &fwd_attackers {
                    cx += u.x;
                    cz += u.z;
                    let hp_pct = (u.hp / u.max_hp.max(1.0)).clamp(0.1, 1.0);
                    my_pwr += match u.kind {
                        UnitKind::Tank => 4.0 * hp_pct,
                        UnitKind::Helicopter => 3.8 * hp_pct,
                        UnitKind::Infantry => 1.0 * hp_pct,
                        UnitKind::Engineer => 0.0,
                    };
                }
                cx /= fwd_attackers.len() as f32;
                cz /= fwd_attackers.len() as f32;
                // Count nearby allied units supporting the wave too
                for a in &obs.ally_units {
                    if dist_sq(a.x, a.z, cx, cz) < 32.0 * 32.0 {
                        let hp_pct = (a.hp / a.max_hp.max(1.0)).clamp(0.1, 1.0);
                        my_pwr += match a.kind {
                            UnitKind::Tank => 4.0 * hp_pct,
                            UnitKind::Helicopter => 3.8 * hp_pct,
                            UnitKind::Infantry => 1.0 * hp_pct,
                            UnitKind::Engineer => 0.0,
                        };
                    }
                }
                let mut en_pwr = 0.0_f32;
                let friendly_aa_near = fwd_attackers
                    .iter()
                    .filter(|u| u.kind == UnitKind::Infantry)
                    .count()
                    + obs
                        .ally_units
                        .iter()
                        .filter(|a| a.kind == UnitKind::Infantry && dist_sq(a.x, a.z, cx, cz) < 32.0 * 32.0)
                        .count();
                for e in &obs.enemy_units {
                    if dist_sq(e.x, e.z, cx, cz) < 34.0 * 34.0 {
                        let hp_pct = (e.hp / e.max_hp.max(1.0)).clamp(0.1, 1.0);
                        let fort = if e.is_fortified() { 1.55 } else { 1.0 };
                        en_pwr += match e.kind {
                            UnitKind::Tank => 4.0 * hp_pct,
                            UnitKind::Helicopter => {
                                // Infantry rifles shred Helicopters (44.4 DPS vs air)!
                                if friendly_aa_near >= 5 { 1.5 * hp_pct } else { 3.5 * hp_pct }
                            }
                            UnitKind::Infantry => 1.0 * hp_pct * fort,
                            UnitKind::Engineer => 0.0,
                        };
                    }
                }
                let near_enemy_prod = obs
                    .enemy_buildings
                    .iter()
                    .any(|b| b.kind.is_production() && dist_sq(b.x, b.z, cx, cz) < 30.0 * 30.0);
                let finishing_near = obs
                    .enemy_buildings
                    .iter()
                    .any(|b| b.kind.is_production() && b.hp < b.max_hp * 0.50 && dist_sq(b.x, b.z, cx, cz) < 28.0 * 28.0);
                if near_enemy_prod && en_pwr > 0.0 {
                    en_pwr += 1.6;
                }
                let abort_mult = if near_enemy_prod { 1.15 } else { 1.24 };
                if !finishing_near && en_pwr > my_pwr * abort_mult && en_pwr >= 4.0 {
                    self.committed_attackers.clear();
                    self.regroup_until_tick = obs.tick + 120;
                    self.abort_retreat_until = obs.tick + 24;
                    self.wave_state_tick = obs.tick;
                }
            }
        }

        let in_regroup = obs.tick < self.regroup_until_tick;
        // CRITICAL FIX (caught in R2v1 loss dumps vs carbon_med & opus_med!):
        // NEVER assume `!ever_saw_armor` means the opponent has no Tanks — in FoW they just
        // haven't walked into vision yet! Sending 2 Tanks at t=350s donated 400 cr scrap into
        // their 3-Tank defense and lost the game on the spot!
        // Only push early with 2 Tanks on CONFIRMED pure Infantry rush (7+ Inf seen, 0 armor/air).
        let confirmed_inf_rush = !self.intel.ever_saw_armor
            && !self.intel.ever_saw_air
            && self.intel.peak_inf_seen >= 7;
        let enough_for_wave = if in_regroup && !near_cap {
            false
        } else if !has_t2 {
            // Fast-Factory opening discipline: hold opening Infantry defensively in Forest/fortify!
            reserve_power >= 12 || (near_cap && reserve_power >= 4)
        } else if confirmed_inf_rush {
            // Confirmed Infantry rush (no armor, no air): push with 2+ Tanks + screen!
            (reserve_tanks >= 2 && reserve_power >= 10)
                || reserve_tanks >= 3
                || reserve_power >= 13
                || (committed_tanks_alive >= 2 && reserve_tanks >= 1 && reserve_power >= 4)
                || (near_cap && reserve_power >= 3)
                || (waited_long && reserve_tanks >= 2)
        } else {
            // Default vs unknown / armor / air / mirror / turtle: hold disciplined 3-4 Tank mass wave!
            (reserve_tanks >= genome.wave_tanks_threshold && reserve_power >= genome.wave_power_threshold)
                || reserve_tanks >= 4
                || (committed_tanks_alive >= 3 && reserve_tanks >= 2)
                || (enemy_base_known && reserve_tanks >= 3 && reserve_power >= 12)
                || (near_cap && reserve_power >= 3)
                || (waited_long && (reserve_tanks >= 3 || reserve_power >= 12))
        };

        if enough_for_wave {
            for id in reserve_ids {
                self.committed_attackers.insert(id);
            }
            self.wave_state_tick = obs.tick;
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
}

/// Runs Engineer micro: construction, preemptive repair/assist, cooperative build, safe scrap salvage.
pub fn micro_engineers(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    focus: TechFocus,
    allow_full_tech: bool,
    genome: &BotGenome,
    queue: &mut CmdQueue,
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
    let mut assigned: BTreeSet<u32> = BTreeSet::new();
    let mut claimed_scrap: BTreeSet<u32> = BTreeSet::new();
    if let Some(pb) = mem.pending_build {
        assigned.insert(pb.engineer_id);
    }

    // 1. Construct needed production building (Barracks -> Factory -> surplus Helipad / 2nd Factory)
    if mem.pending_build.is_none() {
        if let Some((bkind, min_credits, _)) =
            desired_next_building(obs, focus, allow_full_tech, genome, mem.intel)
        {
            if obs.economy.credits >= min_credits {
                // Allow idle OR salvaging Engineers to drop scrap for an urgent building!
                if let Some(builder) = engineers
                    .iter()
                    .filter(|e| {
                        if assigned.contains(&e.id) {
                            return false;
                        }
                        let role = mem.eng_roles.get(&e.id).copied();
                        !e.is_working()
                            || matches!(role, Some(EngRole::Salvage | EngRole::AutoMode | EngRole::CaptureDerrick))
                            || bkind == BuildingKind::Barracks
                    })
                    .min_by(|a, b| {
                        let wa = a.is_working() as u8;
                        let wb = b.is_working() as u8;
                        wa.cmp(&wb).then_with(|| {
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
                        let prio = if obs.my_buildings.is_empty() || bkind == BuildingKind::Barracks {
                            CommandPriority::CriticalSurvival
                        } else {
                            CommandPriority::MacroProduction
                        };
                        let pb = PendingBuild {
                            engineer_id: builder.id,
                            kind: bkind,
                            x: bx,
                            z: bz,
                            issued_tick: obs.tick,
                        };
                        queue.push_sub(
                            prio,
                            5,
                            CmdEffect::PendingBuild(pb, builder.id),
                            PlayerCommand::BuildOrder {
                                player_id: obs.player_id,
                                engineer_id: builder.id,
                                kind: bkind,
                                x: bx,
                                z: bz,
                                shift_queue: false,
                            },
                        );
                        assigned.insert(builder.id);
                    }
                }
            }
        }
    }

    // 2. Cooperative assist on incomplete friendly OR teammate buildings + repair damaged structures
    let mut repair_targets: Vec<&ObservedBuilding> = obs
        .my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .filter(|b| !b.is_complete() || b.is_damaged())
        .collect();
    repair_targets.sort_by(|a, b| {
        let score = |x: &ObservedBuilding| -> f32 {
            let own_bonus = if x.owner == obs.player_id { 0.0 } else { 18.0 };
            let hp_pct = x.hp / x.max_hp.max(1.0);
            // Urgent damaged own building takes top priority (140-238 HP/s saves the game!)
            let urg_bonus = if x.owner == obs.player_id && x.is_complete() && hp_pct < 0.72 {
                -15.0
            } else if !x.is_complete() {
                0.0
            } else {
                8.0
            };
            own_bonus + urg_bonus + hp_pct * 20.0
        };
        score(a).total_cmp(&score(b))
    });

    for eng in &engineers {
        if assigned.contains(&eng.id) {
            continue;
        }
        let eng_since = obs
            .tick
            .saturating_sub(mem.last_order_tick.get(&eng.id).copied().unwrap_or(0));
        let last_role = mem.eng_roles.get(&eng.id).copied();

        // 2a. Emergency retreat for exposed Engineers away from home base!
        if dist_sq(eng.x, eng.z, home_x, home_z) > 18.0 * 18.0 {
            let enemy_threat_close = obs.enemy_units.iter().any(|e| {
                e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, eng.x, eng.z) < 18.0 * 18.0
            });
            if enemy_threat_close {
                if eng_since >= 15 {
                    let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Engineer, home_x, home_z, 8);
                    queue.push_sub(
                        CommandPriority::CriticalSurvival,
                        15,
                        CmdEffect::EngRole(eng.id, EngRole::Retreat),
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![eng.id],
                            x: rx,
                            z: rz,
                            shift_queue: false,
                        },
                    );
                }
                assigned.insert(eng.id);
                continue;
            }
        }

        // 2b. Stacked Combat Repair/Assist (2-3 Eng = 238-336 HP/s, out-healing 4-5 Tanks!)
        //     Preempt Salvage, AutoMode, AND Derrick Capture for threatened/damaged own buildings!
        //     Only skip if 2+ close Infantry rifles (< 15.5t) would instantly melt the 60 HP Engineer.
        let home_threat_near = obs.enemy_units.iter().any(|e| {
            obs.my_buildings
                .iter()
                .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 36.0 * 36.0)
        });
        let repair_r2 = genome.repair_search_radius * genome.repair_search_radius;
        if let Some(target) = repair_targets.iter().find(|b| {
            if dist_sq(eng.x, eng.z, b.x, b.z) > repair_r2 {
                return false;
            }
            if !b.is_complete() {
                return true;
            }
            let close_rifles = obs
                .enemy_units
                .iter()
                .filter(|e| {
                    matches!(e.kind, UnitKind::Infantry | UnitKind::Helicopter)
                        && dist_sq(e.x, e.z, b.x, b.z) < 15.5 * 15.5
                })
                .count();
            let my_defenders_shielding = obs
                .my_units
                .iter()
                .filter(|u| u.kind == UnitKind::Infantry && dist_sq(u.x, u.z, b.x, b.z) < 18.0 * 18.0)
                .count();
            // Keep 140-238 HP/s Barracks repair running during a rush when our wall shields it!
            let rush_shielded = mem.intel.rush_detected
                && my_defenders_shielding >= 4
                && b.owner == obs.player_id
                && b.hp < b.max_hp * 0.85
                && close_rifles < 6;
            let last_stand = b.owner == obs.player_id && b.hp < b.max_hp * 0.45;
            close_rifles < 2 || rush_shielded || last_stand
        }) {
            let urgent_own = target.owner == obs.player_id
                && (!target.is_complete()
                    || target.hp < target.max_hp * 0.90
                    || (home_threat_near && target.hp < target.max_hp * 0.99));
            let can_preempt = !eng.is_working()
                || (urgent_own
                    && (last_role != Some(EngRole::Build) || target.is_complete())
                    && matches!(
                        last_role,
                        None | Some(EngRole::Salvage | EngRole::AutoMode | EngRole::CaptureDerrick | EngRole::Stage)
                    ));
            if can_preempt {
                let prio = if target.owner == obs.player_id
                    && target.is_complete()
                    && (target.hp < target.max_hp * 0.78 || home_threat_near)
                {
                    CommandPriority::CriticalSurvival
                } else {
                    CommandPriority::TacticalMicro
                };
                if (!eng.is_busy && eng_since >= 16)
                    || (urgent_own && last_role != Some(EngRole::Repair) && eng_since >= 12)
                    || (home_threat_near && eng_since >= 25)
                    || eng_since >= 55
                {
                    queue.push_sub(
                        prio,
                        8,
                        CmdEffect::EngRole(eng.id, EngRole::Repair),
                        PlayerCommand::RepairOrAssist {
                            player_id: obs.player_id,
                            engineer_ids: vec![eng.id],
                            building_id: target.id,
                            shift_queue: false,
                        },
                    );
                }
                assigned.insert(eng.id);
                continue;
            }
        }

        // Don't interrupt an Engineer actively building, repairing, or capturing a Derrick
        // — EXCEPT recall pre-Factory Derrick Engineers via distance-scaled credits (< 72% done) or on committed rush!
        let recall_for_factory = {
            let has_fac = obs
                .my_buildings
                .iter()
                .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
            let finishing_derrick = obs.oil_derricks.iter().any(|d| {
                d.team != obs.team_id
                    && d.is_capturing()
                    && d.garrison_count == obs.team_id
                    && d.build_progress >= 0.72
            });
            let walk_s = dist_sq(eng.x, eng.z, home_x, home_z).sqrt() / 3.6;
            let recall_cr = (2050.0 - walk_s * 12.0).clamp(1680.0, 1920.0);
            !has_fac
                && last_role == Some(EngRole::CaptureDerrick)
                && ((obs.economy.credits >= recall_cr && !finishing_derrick) || mem.intel.rush_detected)
        };
        if recall_for_factory {
            if eng_since >= 15 {
                let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Engineer, home_x, home_z, 8);
                queue.push_sub(
                    CommandPriority::CriticalSurvival,
                    12,
                    CmdEffect::EngRole(eng.id, EngRole::Retreat),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![eng.id],
                        x: rx,
                        z: rz,
                        shift_queue: false,
                    },
                );
            }
            assigned.insert(eng.id);
            continue;
        }
        if eng.is_working() && !matches!(last_role, Some(EngRole::Salvage | EngRole::AutoMode)) {
            assigned.insert(eng.id);
            continue;
        }

        // 2c. Pre-stage spare Engineer beside an in-flight BuildOrder for instant 1.7x cooperative build!
        if let Some(pb) = mem.pending_build {
            if dist_sq(eng.x, eng.z, pb.x, pb.z) > 7.5 * 7.5 && (!eng.is_busy || eng_since >= 35) {
                let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, pb.x, pb.z, 6);
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    20,
                    CmdEffect::EngRole(eng.id, EngRole::Stage),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![eng.id],
                        x: sx,
                        z: sz,
                        shift_queue: false,
                    },
                );
                assigned.insert(eng.id);
                continue;
            }
        }

        // 2d. Capture indestructible Oil Derricks (+1.0 cr/s team-wide income, 60s/net_eng via RepairOrAssist!)
        //     Pre-Factory: send up to 2 idle Engineers (30s co-op!) while credits < 1700 (recall for Factory).
        let has_barracks_complete = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Barracks && b.is_complete());
        let has_factory_now = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
        let pre_fac_saving_ready = !has_factory_now && obs.economy.credits >= 1700.0;
        let allow_derrick_cap = has_barracks_complete
            && mem.pending_build.is_none()
            && !home_threat_near
            && !mem.intel.rush_detected
            && (!pre_fac_saving_ready || obs.oil_derricks.iter().any(|d| d.team != obs.team_id && d.is_capturing() && d.garrison_count == obs.team_id && d.build_progress >= 0.72))
            && (has_factory_now || engineers.len() >= 2);
        if allow_derrick_cap {
            let best_derrick = obs
                .oil_derricks
                .iter()
                .filter(|d| {
                    if d.team == obs.team_id {
                        return false;
                    }
                    let dh2 = dist_sq(d.x, d.z, home_x, home_z);
                    let map_scale = (obs.map_width.min(obs.map_height) as f32 / 256.0).max(0.75);
                    let max_r = (if has_factory_now { 165.0 } else { 140.0 }) * map_scale;
                    if dh2 > max_r * max_r {
                        return false;
                    }
                    // Never send unarmed Engineers into active enemy combat around a Derrick
                    let immediate_danger = obs.enemy_units.iter().any(|e| {
                        e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, d.x, d.z) < 17.0 * 17.0
                    });
                    if immediate_danger {
                        return false;
                    }
                    let mid_danger = obs.enemy_units.iter().any(|e| {
                        e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, d.x, d.z) < 25.0 * 25.0
                    });
                    if mid_danger {
                        let friendly_guard = obs
                            .my_units
                            .iter()
                            .chain(obs.ally_units.iter())
                            .filter(|a| {
                                matches!(a.kind, UnitKind::Tank | UnitKind::Infantry)
                                    && dist_sq(a.x, a.z, d.x, d.z) < 18.0 * 18.0
                            })
                            .count();
                        if friendly_guard < 2 {
                            return false;
                        }
                    }
                    true
                })
                .min_by(|a, b| {
                    // Prefer already-partially-captured (friendly) or closer neutral Derricks
                    let ba = if a.is_capturing() && a.garrison_count == obs.team_id { -400.0 } else { 0.0 };
                    let bb = if b.is_capturing() && b.garrison_count == obs.team_id { -400.0 } else { 0.0 };
                    let sa = dist_sq(eng.x, eng.z, a.x, a.z) + ba;
                    let sb = dist_sq(eng.x, eng.z, b.x, b.z) + bb;
                    sa.total_cmp(&sb)
                });
            // Pre-Factory: allow 2-Eng co-op capture (30s instead of 60s!) when safe; post-Factory 2 with 3 Engs.
            let already_capping = engineers
                .iter()
                .filter(|e| mem.eng_roles.get(&e.id).copied() == Some(EngRole::CaptureDerrick))
                .count();
            let cap_limit = if engineers.len() >= 2 && (!has_factory_now || engineers.len() >= 3) {
                2
            } else {
                1
            };
            if let Some(derrick) = best_derrick {
                if already_capping < cap_limit || last_role == Some(EngRole::CaptureDerrick) {
                    if (!eng.is_busy && eng_since >= 16)
                        || (last_role != Some(EngRole::CaptureDerrick) && eng_since >= 24)
                        || eng_since >= 100
                    {
                        queue.push_sub(
                            CommandPriority::TacticalMicro,
                            28,
                            CmdEffect::EngRole(eng.id, EngRole::CaptureDerrick),
                            PlayerCommand::RepairOrAssist {
                                player_id: obs.player_id,
                                engineer_ids: vec![eng.id],
                                building_id: derrick.id,
                                shift_queue: false,
                            },
                        );
                    }
                    assigned.insert(eng.id);
                    continue;
                }
            }
        }

        // 3. Reclaim visible 50% vehicle/aircraft scrap (high-value! 1 Tank scrap = 200 cr = 20s income!)
        //    Escort-aware safety check: grab scrap aggressively when clear or guarded by allies.
        let scrap_r2 = genome.scrap_search_radius * genome.scrap_search_radius;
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
                // Pre-Factory vs committed Infantry rush: keep Engineers safely close to base!
                if !has_factory_now && mem.intel.rush_detected && dist_sq(s.x, s.z, home_x, home_z) > 28.0 * 28.0 {
                    return false;
                }
                // Never run into immediate enemy fire (< 13.5 tiles)
                let immediate_danger = obs.enemy_units.iter().any(|e| {
                    e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, s.x, s.z) < 13.5 * 13.5
                });
                if immediate_danger {
                    return false;
                }
                // Between 13.5..21.5 tiles, allow if escorted by 1+ friendly Tank or 2+ Infantry
                let mid_danger = obs.enemy_units.iter().any(|e| {
                    e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, s.x, s.z) < 21.5 * 21.5
                });
                if mid_danger {
                    let friendly_tanks = obs
                        .my_units
                        .iter()
                        .chain(obs.ally_units.iter())
                        .filter(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, s.x, s.z) < 18.0 * 18.0)
                        .count();
                    let friendly_inf = obs
                        .my_units
                        .iter()
                        .chain(obs.ally_units.iter())
                        .filter(|a| a.kind == UnitKind::Infantry && dist_sq(a.x, a.z, s.x, s.z) < 16.0 * 16.0)
                        .count();
                    if friendly_tanks == 0 && friendly_inf < 2 {
                        return false;
                    }
                }
                let near_enemy_bldg = obs
                    .enemy_buildings
                    .iter()
                    .any(|b| b.kind.is_production() && dist_sq(b.x, b.z, s.x, s.z) < 16.0 * 16.0);
                !near_enemy_bldg
            })
            .min_by(|a, b| {
                let sa = dist_sq(eng.x, eng.z, a.x, a.z) / (a.credit_value.max(20) as f32);
                let sb = dist_sq(eng.x, eng.z, b.x, b.z) / (b.credit_value.max(20) as f32);
                sa.total_cmp(&sb)
            });

        if let Some(scrap) = best_scrap {
            claimed_scrap.insert(scrap.id);
            if (!eng.is_busy && eng_since >= 25) || eng_since >= 55 {
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    35,
                    CmdEffect::EngRole(eng.id, EngRole::Salvage),
                    PlayerCommand::CollectScrap {
                        player_id: obs.player_id,
                        engineer_ids: vec![eng.id],
                        scrap_id: scrap.id,
                        x: scrap.x,
                        z: scrap.z,
                        radius: 52.0,
                        shift_queue: false,
                    },
                );
            }
            assigned.insert(eng.id);
            continue;
        }

        // 4. Enable Auto-Repair + safe home-centered Area Scrap Reclaim (Housekeeping priority)
        let rx = (home_x * 0.80 + (obs.map_width as f32 * 0.5) * 0.20)
            .clamp(8.0, obs.map_width as f32 - 8.0);
        let rz = (home_z * 0.80 + (obs.map_height as f32 * 0.5) * 0.20)
            .clamp(8.0, obs.map_height as f32 - 8.0);
        if !eng.auto_mode_enabled {
            queue.push_sub(
                CommandPriority::Housekeeping,
                120,
                CmdEffect::EngRole(eng.id, EngRole::AutoMode),
                PlayerCommand::EngineerAutoMode {
                    player_id: obs.player_id,
                    engineer_ids: vec![eng.id],
                    auto_repair: true,
                    auto_reclaim: true,
                    reclaim_center_x: rx,
                    reclaim_center_z: rz,
                    reclaim_radius: 44.0,
                },
            );
            continue;
        }

        // 5. Return idle Engineers home after distant salvage so they stay safe & ready to repair/build
        if !eng.is_busy && eng_since >= 90 && dist_sq(eng.x, eng.z, home_x, home_z) > 22.0 * 22.0 {
            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, home_x, home_z, 8);
            queue.push_sub(
                CommandPriority::ArmyMovement,
                90,
                CmdEffect::EngRole(eng.id, EngRole::Stage),
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![eng.id],
                    x: sx,
                    z: sz,
                    shift_queue: false,
                },
            );
        }
    }
}

/// Runs Infantry micro:
/// - **Forest stealth & cover** (`0.60x` dmg, `0.204x` = ~4.9x EHP when fortified + crush-immune!)
/// - Early anti-crush fortify (accounting for 3.5s dig-in time!)
/// - Smart civilian building garrisoning & safe pre-collapse ejection
/// - Anti-air focus-fire (44.4 DPS rifles vs Helicopters)
pub fn micro_infantry(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    queue: &mut CmdQueue,
) {
    let (home_x, home_z) = mem.home(obs);

    // 0. Check garrisoned Infantry for safe pre-collapse ejection or emergency base recall
    let base_under_attack = obs
        .enemy_units
        .iter()
        .filter(|e| {
            obs.my_buildings
                .iter()
                .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 26.0 * 26.0)
        })
        .count()
        >= 2;
    let mut ungarrison_bldgs: Vec<u32> = Vec::new();
    for civ in &obs.civilian_buildings {
        if civ.team != obs.team_id || civ.garrison_count == 0 {
            continue;
        }
        let has_my_inf = obs
            .my_units
            .iter()
            .any(|u| u.kind == UnitKind::Infantry && u.is_garrisoned() && dist_sq(u.x, u.z, civ.x, civ.z) < 7.0 * 7.0);
        if !has_my_inf {
            continue;
        }
        let enemy_near_civ = obs
            .enemy_units
            .iter()
            .any(|e| dist_sq(e.x, e.z, civ.x, civ.z) < 20.0 * 20.0);
        let collapsing = civ.hp < civ.max_hp * 0.34;
        if collapsing || (base_under_attack && !enemy_near_civ && dist_sq(civ.x, civ.z, home_x, home_z) > 28.0 * 28.0) {
            ungarrison_bldgs.push(civ.id);
        }
    }
    for bid in ungarrison_bldgs {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            15,
            CmdEffect::None,
            PlayerCommand::Ungarrison {
                player_id: obs.player_id,
                building_id: bid,
            },
        );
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

    let mut garrison_candidates: BTreeMap<u32, u8> = BTreeMap::new();
    for civ in &obs.civilian_buildings {
        if civ.hp > civ.max_hp * 0.42
            && (civ.team == NEUTRAL_ID || civ.team == obs.team_id)
            && civ.garrison_count < civ.kind.garrison_capacity()
        {
            let slots = civ.kind.garrison_capacity().saturating_sub(civ.garrison_count).min(3);
            garrison_candidates.insert(civ.id, slots);
        }
    }

    // Track already-occupied forest cover tiles so defending Infantry spread out cleanly
    let mut occupied_forest: Vec<(f32, f32)> = infantry
        .iter()
        .filter(|u| is_forest_at(obs, u.x, u.z))
        .map(|u| (u.x, u.z))
        .collect();

    let defending_pressure = obs.enemy_units.iter().any(|e| {
        dist_sq(e.x, e.z, home_x, home_z) < 38.0 * 38.0
    });
    let has_factory_def = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let mut fortified_count = infantry.iter().filter(|u| u.is_fortified() || u.is_fortifying()).count();
    let max_fortified = if defending_pressure {
        // When defending a rush or armor push, fortify aggressively (~3-5x EHP + triggers rush abort!)
        if mem.intel.peak_inf_seen >= 6 && !has_factory_def {
            infantry.len()
        } else {
            ((infantry.len() as f32 * 0.80).ceil() as usize).clamp(2, 10)
        }
    } else {
        ((infantry.len() as f32 * 0.40).ceil() as usize).clamp(2, 5)
    };

    let mut attack_group: Vec<u32> = Vec::new();
    let mut staging_group: Vec<u32> = Vec::new();
    let mut fortify_crit: Vec<u32> = Vec::new();
    let mut fortify_def: Vec<u32> = Vec::new();
    let mut fortify_off: Vec<u32> = Vec::new();
    let mut garrison_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut inf_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut aa_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

    // Immediate CriticalSurvival retreat on Lanchester wave abort (instead of dying in place!)
    // During an early Infantry rush, pull staging tight to Barracks (8.5t) so reinforcements form
    // ONE cohesive fortified wall instead of bleeding 1-by-1 at 20t!
    let aborting_now = obs.tick < mem.abort_retreat_until;
    let eff_staging_dist = if mem.intel.rush_detected && obs.tick < 4400 {
        11.0
    } else if mem.intel.enemy_mass_inf_seen && obs.tick < 4400 {
        13.5
    } else {
        genome.staging_dist
    };
    let staging_pt = mem.staging_point(obs, eff_staging_dist);
    if aborting_now {
        let mut retreat_inf: Vec<u32> = Vec::new();
        for inf in &infantry {
            if !inf.is_fortified() && !inf.is_fortifying() && dist_sq(inf.x, inf.z, home_x, home_z) > 46.0 * 46.0 {
                retreat_inf.push(inf.id);
            }
        }
        if !retreat_inf.is_empty() {
            queue.push_sub(
                CommandPriority::CriticalSurvival,
                10,
                CmdEffect::UnitOrders(retreat_inf.clone()),
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: retreat_inf,
                    x: staging_pt.0,
                    z: staging_pt.1,
                    shift_queue: false,
                },
            );
        }
    }

    // Dual-role pre-Factory FoW recon (100% FoW-fair symmetric map intuition!):
    // - Inf #1 (`scout_id`): sweeps own-half elevation-weighted unexplored flanks IMMEDIATELY
    //   to spot natural Oil Derricks first (cuts Factory timing <255s!).
    // - Inf #2 (`observer_id`): watches ~34t outside mirrored enemy base, kiting <22.5t WITHOUT
    //   clearing, and recalls at tick 2600 if no rush / mass Infantry buildup is active!
    let has_factory_inf = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    if mem.observer_id.is_some_and(|oid| !infantry.iter().any(|u| u.id == oid)) {
        mem.observer_id = None;
    }
    if mem.scout_id.is_some_and(|sid| !infantry.iter().any(|u| u.id == sid)) {
        mem.scout_id = None;
    }
    let recall_observer_quiet = obs.tick >= 2600
        && !mem.intel.rush_detected
        && !mem.intel.enemy_mass_inf_seen
        && obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry).count() < 5;
    if !has_factory_inf && !defending_pressure && !mem.intel.rush_detected && obs.tick < 4200 {
        if mem.scout_id.is_none() && obs.oil_derricks.len() < 2 {
            if let Some(s) = infantry.iter().find(|u| !u.is_fortified() && !u.is_fortifying() && Some(u.id) != mem.observer_id) {
                mem.scout_id = Some(s.id);
            }
        }
        if !recall_observer_quiet && mem.observer_id.is_none() && infantry.len() >= 2 {
            if let Some(s) = infantry.iter().find(|u| !u.is_fortified() && !u.is_fortifying() && Some(u.id) != mem.scout_id) {
                mem.observer_id = Some(s.id);
            }
        } else if recall_observer_quiet || mem.intel.ever_saw_armor {
            mem.observer_id = None;
        }
    } else if has_factory_inf || defending_pressure || mem.intel.rush_detected {
        mem.observer_id = None;
        mem.scout_id = None;
    }
    if obs.oil_derricks.len() >= 2 {
        mem.scout_id = None;
    }
    let active_observer_id = mem.observer_id;
    let active_scout_id = mem.scout_id;
    let opp_hx = (obs.map_width as f32 - home_x).clamp(16.0, obs.map_width as f32 - 16.0);
    let opp_hz = (obs.map_height as f32 - home_z).clamp(16.0, obs.map_height as f32 - 16.0);
    let dx_foe = home_x - opp_hx;
    let dz_foe = home_z - opp_hz;
    let d_foe = (dx_foe * dx_foe + dz_foe * dz_foe).sqrt().max(1.0);
    let obs_watch_raw = (
        (opp_hx + (dx_foe / d_foe) * 34.0).clamp(14.0, obs.map_width as f32 - 14.0),
        (opp_hz + (dz_foe / d_foe) * 34.0).clamp(14.0, obs.map_height as f32 - 14.0),
    );
    let obs_watch = obs.find_nearest_fair_passable(UnitKind::Infantry, obs_watch_raw.0, obs_watch_raw.1, 10);

    let cx_map = obs.map_width as f32 * 0.5;
    let cz_map = obs.map_height as f32 * 0.5;
    let dx_mc = cx_map - home_x;
    let dz_mc = cz_map - home_z;
    let d_mc = (dx_mc * dx_mc + dz_mc * dz_mc).sqrt().max(1.0);
    let ux_mc = dx_mc / d_mc;
    let uz_mc = dz_mc / d_mc;
    let px_mc = -uz_mc;
    let pz_mc = ux_mc;
    let scout_waypoints = [
        (home_x + ux_mc * (d_mc * 0.45) + px_mc * 34.0, home_z + uz_mc * (d_mc * 0.45) + pz_mc * 34.0),
        (home_x + ux_mc * (d_mc * 0.48) - px_mc * 34.0, home_z + uz_mc * (d_mc * 0.48) - pz_mc * 34.0),
        (home_x + ux_mc * (d_mc * 0.72) + px_mc * 18.0, home_z + uz_mc * (d_mc * 0.72) + pz_mc * 18.0),
        (home_x + ux_mc * (d_mc * 0.72) - px_mc * 18.0, home_z + uz_mc * (d_mc * 0.72) - pz_mc * 18.0),
    ];

    for inf in &infantry {
        let is_attacker = mem.is_attacker(inf.id);
        let in_forest = is_forest_at(obs, inf.x, inf.z);
        let inf_last = mem.last_order_tick.get(&inf.id).copied().unwrap_or(0);
        let inf_since = obs.tick.saturating_sub(inf_last);

        // Perimeter observer (kites 14t away on <22.5t contact WITHOUT clearing observer_id!)
        if active_observer_id == Some(inf.id) && !inf.is_fortified() && !inf.is_fortifying() {
            if let Some(threat) = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, inf.x, inf.z) < 22.5 * 22.5)
                .min_by(|a, b| dist_sq(a.x, a.z, inf.x, inf.z).total_cmp(&dist_sq(b.x, b.z, inf.x, inf.z)))
            {
                if inf_since >= 8 {
                    let ax = inf.x - threat.x;
                    let az = inf.z - threat.z;
                    let ad = (ax * ax + az * az).sqrt().max(0.5);
                    let kx = (inf.x + (ax / ad) * 14.0).clamp(8.0, obs.map_width as f32 - 8.0);
                    let kz = (inf.z + (az / ad) * 14.0).clamp(8.0, obs.map_height as f32 - 8.0);
                    let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Infantry, kx, kz, 6);
                    queue.push_sub(
                        CommandPriority::CriticalSurvival,
                        14,
                        CmdEffect::UnitOrders(vec![inf.id]),
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            x: rx,
                            z: rz,
                            shift_queue: false,
                        },
                    );
                }
                continue;
            }
            if dist_sq(inf.x, inf.z, obs_watch.0, obs_watch.1) > 10.0 * 10.0 && (!inf.is_busy || inf_since >= 65) {
                queue.push_sub(
                    CommandPriority::ArmyMovement,
                    28,
                    CmdEffect::UnitOrders(vec![inf.id]),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        x: obs_watch.0,
                        z: obs_watch.1,
                        shift_queue: false,
                    },
                );
            }
            continue;
        }

        // Natural-half Oil Derrick scout (kites 10t away on <19t contact WITHOUT clearing scout_id!)
        if active_scout_id == Some(inf.id) && !inf.is_fortified() && !inf.is_fortifying() {
            if let Some(threat) = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, inf.x, inf.z) < 19.0 * 19.0)
                .min_by(|a, b| dist_sq(a.x, a.z, inf.x, inf.z).total_cmp(&dist_sq(b.x, b.z, inf.x, inf.z)))
            {
                if inf_since >= 12 {
                    let ax = inf.x - threat.x;
                    let az = inf.z - threat.z;
                    let ad = (ax * ax + az * az).sqrt().max(0.5);
                    let kx = (inf.x + (ax / ad) * 10.0).clamp(8.0, obs.map_width as f32 - 8.0);
                    let kz = (inf.z + (az / ad) * 10.0).clamp(8.0, obs.map_height as f32 - 8.0);
                    let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Infantry, kx, kz, 6);
                    queue.push_sub(
                        CommandPriority::CriticalSurvival,
                        14,
                        CmdEffect::UnitOrders(vec![inf.id]),
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            x: rx,
                            z: rz,
                            shift_queue: false,
                        },
                    );
                }
                continue;
            }
            let raw_wp = scout_waypoints[(mem.scout_step as usize) % scout_waypoints.len()];
            let wp_x = raw_wp.0.clamp(12.0, obs.map_width as f32 - 12.0);
            let wp_z = raw_wp.1.clamp(12.0, obs.map_height as f32 - 12.0);
            // Bias toward elevated static terrain inside our own half (Oil Derricks sit on hills/clearings)
            let mut best_wp = obs.find_nearest_fair_passable(UnitKind::Infantry, wp_x, wp_z, 10);
            let mut best_h = obs.terrain.sample_height(best_wp.0, best_wp.1);
            for oz in [-12.0_f32, -6.0, 0.0, 6.0, 12.0] {
                for ox in [-12.0_f32, -6.0, 0.0, 6.0, 12.0] {
                    let cx = (wp_x + ox).clamp(12.0, obs.map_width as f32 - 12.0);
                    let cz = (wp_z + oz).clamp(12.0, obs.map_height as f32 - 12.0);
                    let dh2 = dist_sq(cx, cz, home_x, home_z);
                    let do2 = dist_sq(cx, cz, opp_hx, opp_hz);
                    if dh2 <= do2 * 1.04 && obs.terrain.is_terrain_passable(UnitKind::Infantry, cx, cz) {
                        let hh = obs.terrain.sample_height(cx, cz);
                        if hh > best_h + 0.15 && obs.fow_at(cx, cz) != rts_sim::FowState::Visible {
                            best_h = hh;
                            best_wp = (cx, cz);
                        }
                    }
                }
            }
            if dist_sq(inf.x, inf.z, best_wp.0, best_wp.1) < 12.0 * 12.0
                || obs.fow_at(best_wp.0, best_wp.1) == rts_sim::FowState::Visible
            {
                mem.scout_step = mem.scout_step.wrapping_add(1);
            }
            if !inf.is_busy || inf_since >= 55 {
                queue.push_sub(
                    CommandPriority::ArmyMovement,
                    30,
                    CmdEffect::UnitOrders(vec![inf.id]),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        x: best_wp.0,
                        z: best_wp.1,
                        shift_queue: false,
                    },
                );
            }
            continue;
        }

        let nearest_tank_d2 = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Tank)
            .map(|e| dist_sq(inf.x, inf.z, e.x, e.z))
            .min_by(f32::total_cmp);
        let nearest_ground_d2 = obs
            .enemy_units
            .iter()
            .filter(|e| !e.kind.is_air())
            .map(|e| dist_sq(inf.x, inf.z, e.x, e.z))
            .min_by(f32::total_cmp);
        let nearest_heli_d2 = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Helicopter)
            .map(|e| dist_sq(inf.x, inf.z, e.x, e.z))
            .min_by(f32::total_cmp);
        let nearest_enemy_d2 = nearest_ground_d2
            .into_iter()
            .chain(nearest_heli_d2)
            .min_by(f32::total_cmp);

        // 1. Fortify / Unfortify logic
        if inf.is_fortified() || inf.is_fortifying() {
            let ground_close = nearest_ground_d2.is_some_and(|d2| d2 < 26.0 * 26.0);
            let tank_close_att = nearest_tank_d2.is_some_and(|d2| d2 < 17.5 * 17.5);
            let ground_close_att = nearest_ground_d2.is_some_and(|d2| d2 < 16.0 * 16.0);
            let heli_just_outside_rifle = nearest_heli_d2
                .is_some_and(|d2| d2 > 16.0 * 16.0 && d2 < 26.0 * 26.0);
            let enemy_nearby = nearest_enemy_d2.is_some_and(|d2| d2 < 31.0 * 31.0);
            let near_home = dist_sq(inf.x, inf.z, home_x, home_z) < 30.0 * 30.0;
            // Unfortify if: (a) attacking & not in immediate crush/close brawl, (b) defender coast clear,
            // or (c) need to step closer to shred a kiting Helicopter!
            let should_advance = (is_attacker && !tank_close_att && !ground_close_att)
                || (!enemy_nearby && !near_home)
                || (heli_just_outside_rifle && !ground_close);
            if should_advance && !inf.is_fortifying() {
                fortify_off.push(inf.id);
                fortified_count = fortified_count.saturating_sub(1);
            }
            continue;
        }

        // Anti-armor & Anti-air emergency fortify: fortified Infantry unlock Bazookas vs Tanks & Helicopters!
        let tank_closing_crit = nearest_tank_d2.is_some_and(|d2| {
            if is_attacker {
                d2 < 14.5 * 14.5
            } else {
                d2 < 18.5 * 18.5
            }
        });
        let heli_in_bazooka_range = obs.enemy_units.iter().any(|e| {
            e.kind == UnitKind::Helicopter && dist_sq(inf.x, inf.z, e.x, e.z) <= 14.5 * 14.5
        });
        let tank_closing_def = !is_attacker && nearest_tank_d2.is_some_and(|d2| d2 < 21.5 * 21.5);
        let frontline_hold = !is_attacker
            && nearest_ground_d2.is_some_and(|d2| d2 <= 22.0 * 22.0);
        // Proactive chokepoint/defensive fortify on Forest OR staging perimeter (3x-4.9x EHP!)
        let guard_fortify = !is_attacker
            && !inf.is_moving()
            && dist_sq(inf.x, inf.z, home_x, home_z) >= 8.0 * 8.0
            && dist_sq(inf.x, inf.z, home_x, home_z) <= 42.0 * 42.0
            && (in_forest || defending_pressure || fortified_count < 3);

        if tank_closing_crit || heli_in_bazooka_range {
            fortify_crit.push(inf.id);
            fortified_count += 1;
            continue;
        }
        if (tank_closing_def || frontline_hold || guard_fortify) && fortified_count < max_fortified {
            fortify_def.push(inf.id);
            fortified_count += 1;
            continue;
        }

        // 2. Anti-Air focus-fire FIRST (Infantry rifles deal 44.4 DPS vs Helicopters!)
        if let Some(heli_target) = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Helicopter && dist_sq(inf.x, inf.z, e.x, e.z) < 28.0 * 28.0)
            .min_by(|a, b| {
                let sa = a.hp + dist_sq(inf.x, inf.z, a.x, a.z).sqrt() * 4.0;
                let sb = b.hp + dist_sq(inf.x, inf.z, b.x, b.z).sqrt() * 4.0;
                sa.total_cmp(&sb)
            })
        {
            if (!inf.is_busy && inf_since >= 22) || inf_since >= 60 {
                aa_attack_batches.entry(heli_target.id).or_default().push(inf.id);
            }
            continue;
        }

        // 3. Garrison nearby defensible civilian buildings — SKIP during early Infantry rush/buildup!
        //    (`opus_med` R3 `demolishers` Bazooka-raze civilian houses; open fortified Barracks walls win!)
        let allow_garrison = !mem.intel.rush_detected
            && !mem.intel.enemy_mass_inf_seen
            && (!is_attacker || (obs.enemy_buildings.is_empty() && !inf.is_busy && inf_since >= 40));
        let garr_range = if is_attacker { 24.0 } else { 42.0 };
        if allow_garrison && (!inf.is_busy || !inf.is_moving()) && inf_since >= 25 && !in_forest {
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

        // 4. Defenders seek nearby forward Forest cover tiles when safe (0.60x dmg + stealth + crush-proof!)
        if !is_attacker
            && !in_forest
            && !defending_pressure
            && !inf.is_busy
            && inf_since >= 35
        {
            if let Some((fx, fz)) = find_forest_cover_slot(
                obs,
                staging_pt.0,
                staging_pt.1,
                home_x,
                home_z,
                &occupied_forest,
                9.0,
                28.0,
            ) {
                occupied_forest.push((fx, fz));
                queue.push_sub(
                    CommandPriority::ArmyMovement,
                    50,
                    CmdEffect::UnitOrders(vec![inf.id]),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        x: fx,
                        z: fz,
                        shift_queue: false,
                    },
                );
                continue;
            }
        }

        // 5. Focus-fire visible enemy production buildings with Bazookas ONLY when friendly Tanks
        //    are not already sieging it (avoids friendly-fire hold-fire blocking!).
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
                        .any(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, b.x, b.z) < 28.0 * 28.0);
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

        // 6. Clear explosive blast zone around enemy production buildings sieged by Tanks/Helis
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
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    40,
                    CmdEffect::UnitOrders(vec![inf.id]),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        x: bx,
                        z: bz,
                        shift_queue: false,
                    },
                );
            }
            continue;
        }

        // 7. Collect mobile Infantry for coordinated attack wave or staging defense
        if (!inf.is_busy && inf_since >= 40) || inf_since >= 120 {
            if is_attacker {
                attack_group.push(inf.id);
            } else if !in_forest {
                staging_group.push(inf.id);
            }
        }
    }

    if !fortify_crit.is_empty() {
        queue.push_sub(
            CommandPriority::CriticalSurvival,
            5,
            CmdEffect::UnitOrders(fortify_crit.clone()),
            PlayerCommand::Fortify {
                player_id: obs.player_id,
                unit_ids: fortify_crit,
                enable: Some(true),
                shift_queue: false,
            },
        );
    }
    if !fortify_def.is_empty() {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            25,
            CmdEffect::UnitOrders(fortify_def.clone()),
            PlayerCommand::Fortify {
                player_id: obs.player_id,
                unit_ids: fortify_def,
                enable: Some(true),
                shift_queue: false,
            },
        );
    }
    if !fortify_off.is_empty() {
        queue.push_sub(
            CommandPriority::ArmyMovement,
            60,
            CmdEffect::UnitOrders(fortify_off.clone()),
            PlayerCommand::Fortify {
                player_id: obs.player_id,
                unit_ids: fortify_off,
                enable: Some(false),
                shift_queue: false,
            },
        );
    }
    for (bid, uids) in garrison_batches {
        queue.push_sub(
            CommandPriority::ArmyMovement,
            35,
            CmdEffect::UnitOrders(uids.clone()),
            PlayerCommand::Garrison {
                player_id: obs.player_id,
                unit_ids: uids,
                building_id: bid,
                shift_queue: false,
            },
        );
    }
    for (tid, uids) in aa_attack_batches {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            8,
            CmdEffect::UnitOrders(uids.clone()),
            PlayerCommand::AttackEntity {
                player_id: obs.player_id,
                unit_ids: uids,
                target_id: tid,
                shift_queue: false,
            },
        );
    }
    for (tid, uids) in inf_attack_batches {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            30,
            CmdEffect::UnitOrders(uids.clone()),
            PlayerCommand::AttackEntity {
                player_id: obs.player_id,
                unit_ids: uids,
                target_id: tid,
                shift_queue: false,
            },
        );
    }

    if !attack_group.is_empty() {
        let (mut tx, mut tz) = pick_ground_combat_target(obs, mem, genome, false, true);
        // Screen +3.5t ahead of nearby attacking Tanks so Infantry spot (20-24t cannon!) and soak first contact!
        let (cx, cz) = unit_group_centroid(&infantry, &attack_group, home_x, home_z);
        let lead_tanks: Vec<&ObservedUnit> = obs
            .my_units
            .iter()
            .filter(|u| {
                u.kind == UnitKind::Tank
                    && mem.is_attacker(u.id)
                    && dist_sq(u.x, u.z, cx, cz) < 40.0 * 40.0
            })
            .collect();
        let enemy_in_brawl = obs
            .enemy_units
            .iter()
            .any(|e| !e.kind.is_air() && dist_sq(e.x, e.z, cx, cz) < 16.0 * 16.0);
        if !lead_tanks.is_empty() && !enemy_in_brawl {
            let tcx = lead_tanks.iter().map(|u| u.x).sum::<f32>() / (lead_tanks.len() as f32);
            let tcz = lead_tanks.iter().map(|u| u.z).sum::<f32>() / (lead_tanks.len() as f32);
            let tdx = tx - tcx;
            let tdz = tz - tcz;
            let td = (tdx * tdx + tdz * tdz).sqrt().max(1.0);
            if td > 12.0 {
                let raw_sx = (tcx + (tdx / td) * 3.5).clamp(6.0, obs.map_width as f32 - 6.0);
                let raw_sz = (tcz + (tdz / td) * 3.5).clamp(6.0, obs.map_height as f32 - 6.0);
                let d_inf_to_tgt = dist_sq(cx, cz, tx, tz).sqrt();
                if d_inf_to_tgt + 2.0 > td && td > 14.0 {
                    let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Infantry, raw_sx, raw_sz, 6);
                    tx = sx;
                    tz = sz;
                }
            }
        }
        if attack_group.len() >= 3 && !obs.enemy_units.is_empty() {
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
            queue.push_sub(
                CommandPriority::ArmyMovement,
                25,
                CmdEffect::InfGroup(attack_group.clone()),
                PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: attack_group,
                    center_x: fx,
                    center_z: fz,
                    facing_rad: facing,
                    spacing: genome.formation_spacing_inf.max(2.8),
                    shift_queue: false,
                },
            );
        } else {
            queue.push_sub(
                CommandPriority::ArmyMovement,
                25,
                CmdEffect::InfGroup(attack_group.clone()),
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: attack_group,
                    x: tx,
                    z: tz,
                    shift_queue: false,
                },
            );
        }
    }

    if !staging_group.is_empty() {
        let (tx, tz) = pick_ground_combat_target(obs, mem, genome, false, false);
        if staging_group.len() >= 3 && obs.enemy_units.is_empty() {
            let facing = (tz - home_z).atan2(tx - home_x);
            queue.push_sub(
                CommandPriority::ArmyMovement,
                45,
                CmdEffect::UnitOrders(staging_group.clone()),
                PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: staging_group,
                    center_x: tx,
                    center_z: tz,
                    facing_rad: facing,
                    spacing: genome.formation_spacing_inf.max(2.8),
                    shift_queue: false,
                },
            );
        } else {
            queue.push_sub(
                CommandPriority::ArmyMovement,
                45,
                CmdEffect::UnitOrders(staging_group.clone()),
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: staging_group,
                    x: tx,
                    z: tz,
                    shift_queue: false,
                },
            );
        }
    }
}

/// Runs Tank micro:
/// - **Low-HP pull-back** behind healthy Tank line (saves 400 cr + denies 200 scrap!)
/// - **Stationary cannon sweet-spot** (removes `+0.09` move-spread penalty & uses 20-24 spotter range!)
/// - **Priority sniping of enemy Engineers** (60 HP = 1 shell stops 140-238 HP/s repair!)
/// - Anti-Bazooka kiting (14.5 -> 19.5 standoff), safe crush, building siege, spread concaves
pub fn micro_tanks(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    queue: &mut CmdQueue,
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
    // Immediate CriticalSurvival retreat Move on Lanchester wave abort (don't die in place!)
    if obs.tick < mem.abort_retreat_until {
        let staging_pt = mem.staging_point(obs, genome.staging_dist);
        let retreat_tanks: Vec<u32> = tanks
            .iter()
            .filter(|t| dist_sq(t.x, t.z, home_x, home_z) > 46.0 * 46.0)
            .map(|t| t.id)
            .collect();
        if !retreat_tanks.is_empty() {
            queue.push_sub(
                CommandPriority::CriticalSurvival,
                8,
                CmdEffect::UnitOrders(retreat_tanks.clone()),
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: retreat_tanks,
                    x: staging_pt.0,
                    z: staging_pt.1,
                    shift_queue: false,
                },
            );
            return;
        }
    }
    let mut attack_tanks: Vec<u32> = Vec::new();
    let mut staging_tanks: Vec<u32> = Vec::new();
    let mut tank_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut eng_snipe_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    // Cap Engineer-sniping to AT MOST 1 Tank per enemy Engineer so 1 bait Engineer can't pull
    // our entire Tank line off focus-firing enemy Tanks!
    // Army-wide synchronized Tank focus-fire target computed from ENGAGED / ATTACKER Tanks only
    // (prevents home/staging Tanks from skewing frontline target selection!)
    let (all_t_cx, all_t_cz) = {
        let focus_tanks: Vec<&ObservedUnit> = tanks
            .iter()
            .filter(|t| {
                mem.is_attacker(t.id)
                    || obs
                        .enemy_units
                        .iter()
                        .any(|e| !e.kind.is_air() && dist_sq(e.x, e.z, t.x, t.z) < 32.0 * 32.0)
            })
            .collect();
        let src: &[&ObservedUnit] = if focus_tanks.is_empty() { &[] } else { &focus_tanks };
        if !src.is_empty() {
            let mut sx = 0.0_f32;
            let mut sz = 0.0_f32;
            for t in src {
                sx += t.x;
                sz += t.z;
            }
            (sx / (src.len() as f32), sz / (src.len() as f32))
        } else {
            let mut sx = 0.0_f32;
            let mut sz = 0.0_f32;
            for t in &tanks {
                sx += t.x;
                sz += t.z;
            }
            (sx / (tanks.len() as f32), sz / (tanks.len() as f32))
        }
    };
    let shared_focus_tank_id: Option<u32> = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, all_t_cx, all_t_cz) < 30.0 * 30.0)
        .min_by(|a, b| {
            let sa = (a.hp / a.max_hp.max(1.0)) * 42.0 + dist_sq(a.x, a.z, all_t_cx, all_t_cz).sqrt() * 0.55;
            let sb = (b.hp / b.max_hp.max(1.0)) * 42.0 + dist_sq(b.x, b.z, all_t_cx, all_t_cz).sqrt() * 0.55;
            sa.total_cmp(&sb)
        })
        .map(|e| e.id);

    let mut eng_snipe_claimed: BTreeSet<u32> = BTreeSet::new();

    for tank in &tanks {
        let is_attacker = mem.is_attacker(tank.id);
        let last = mem.last_order_tick.get(&tank.id).copied().unwrap_or(0);
        let tank_since = obs.tick.saturating_sub(last);

        // 1. Opportunistic Tank Crush on nearby unfortified enemy Engineers / Infantry
        let crush_r2 = 15.5 * 15.5;
        let can_safely_crush = tank.hp >= tank.max_hp * 0.45;
        let crush_victim = if can_safely_crush {
            obs.enemy_units
                .iter()
                .filter(|e| {
                    let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                    if !matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer)
                        || e.is_fortified()
                        || (e.is_fortifying() && d2 >= 8.5 * 8.5)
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
                    let friendly_tanks_near = obs
                        .my_units
                        .iter()
                        .chain(obs.ally_units.iter())
                        .filter(|a| {
                            a.kind == UnitKind::Tank
                                && dist_sq(a.x, a.z, tank.x, tank.z) < 16.0 * 16.0
                        })
                        .count();
                    if hostile_inf_around >= 2 && friendly_tanks_near < 2 {
                        return false;
                    }
                    if hostile_inf_around >= 4 {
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
                        * if a.kind == UnitKind::Engineer { 0.70 } else { 1.0 };
                    let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt()
                        * if b.kind == UnitKind::Engineer { 0.70 } else { 1.0 };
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
                for over in [2.5_f32, 1.4, 0.8] {
                    let ox = (victim.x + (dx / d) * over).clamp(4.0, obs.map_width as f32 - 4.0);
                    let oz = (victim.z + (dz / d) * over).clamp(4.0, obs.map_height as f32 - 4.0);
                    if obs.terrain.is_terrain_passable(UnitKind::Tank, ox, oz) {
                        target = (ox, oz);
                        break;
                    }
                }
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    12,
                    CmdEffect::UnitOrders(vec![tank.id]),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        x: target.0,
                        z: target.1,
                        shift_queue: false,
                    },
                );
            }
            continue;
        }

        // 2. Anti-Bazooka Kiting: Tank cannon range 24.0 vs Bazooka 13.0!
        let mut threat_sum_x = 0.0_f32;
        let mut threat_sum_z = 0.0_f32;
        let mut close_inf_cnt = 0usize;
        let mut has_fort_close = false;
        for e in &obs.enemy_units {
            if e.kind == UnitKind::Infantry && !e.is_garrisoned() {
                if dist_sq(tank.x, tank.z, e.x, e.z) < 14.5 * 14.5 {
                    threat_sum_x += e.x;
                    threat_sum_z += e.z;
                    close_inf_cnt += 1;
                    if e.is_fortified() {
                        has_fort_close = true;
                    }
                }
            }
        }
        let should_kite = close_inf_cnt >= 2
            || (close_inf_cnt >= 1 && (has_fort_close || tank.hp < tank.max_hp * 0.55));
        if should_kite {
            if tank_since >= 18 {
                let ex = threat_sum_x / (close_inf_cnt as f32);
                let ez = threat_sum_z / (close_inf_cnt as f32);
                let away_x = tank.x - ex;
                let away_z = tank.z - ez;
                let ad = (away_x * away_x + away_z * away_z).sqrt().max(0.5);
                let raw_x = (ex + (away_x / ad) * 19.5).clamp(5.0, obs.map_width as f32 - 5.0);
                let raw_z = (ez + (away_z / ad) * 19.5).clamp(5.0, obs.map_height as f32 - 5.0);
                let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 6);
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    10,
                    CmdEffect::UnitOrders(vec![tank.id]),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        x: kx,
                        z: kz,
                        shift_queue: false,
                    },
                );
            }
            continue;
        }

        // 2b. Sticky firing wounded Tank pullback (< 46% enter, < 52% hold): step to 22.6t
        //     behind a healthier allied Tank (>= 54% HP), shedding aggro while STAYING inside
        //     24.0t cannon range for continuous 40.8 DPS!
        let is_wounded = tank.hp < tank.max_hp * 0.46 || mem.wounded_tanks.contains(&tank.id);
        if is_wounded {
            let finishing_bldg = obs
                .enemy_buildings
                .iter()
                .any(|b| b.kind.is_production() && b.hp < b.max_hp * 0.30 && dist_sq(tank.x, tank.z, b.x, b.z) < 26.0 * 26.0);
            if !finishing_bldg {
                if let Some(threat) = obs
                    .enemy_units
                    .iter()
                    .filter(|e| !e.kind.is_air() && e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, tank.x, tank.z) < 23.5 * 23.5)
                    .min_by(|a, b| dist_sq(a.x, a.z, tank.x, tank.z).total_cmp(&dist_sq(b.x, b.z, tank.x, tank.z)))
                {
                    let my_d = dist_sq(tank.x, tank.z, threat.x, threat.z).sqrt();
                    let healthier_ally = obs
                        .my_units
                        .iter()
                        .chain(obs.ally_units.iter())
                        .any(|a| {
                            a.id != tank.id
                                && a.kind == UnitKind::Tank
                                && a.hp >= a.max_hp * 0.54
                                && dist_sq(a.x, a.z, tank.x, tank.z) < 18.0 * 18.0
                                && dist_sq(a.x, a.z, threat.x, threat.z).sqrt() < my_d + 1.5
                        });
                    if healthier_ally && my_d < 22.0 {
                        mem.wounded_tanks.insert(tank.id);
                        if tank_since >= 12 {
                            let away_x = tank.x - threat.x;
                            let away_z = tank.z - threat.z;
                            let ad = (away_x * away_x + away_z * away_z).sqrt().max(0.5);
                            let raw_x = (threat.x + (away_x / ad) * 22.6).clamp(5.0, obs.map_width as f32 - 5.0);
                            let raw_z = (threat.z + (away_z / ad) * 22.6).clamp(5.0, obs.map_height as f32 - 5.0);
                            let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 6);
                            queue.push_sub(
                                CommandPriority::CriticalSurvival,
                                12,
                                CmdEffect::UnitOrders(vec![tank.id]),
                                PlayerCommand::Move {
                                    player_id: obs.player_id,
                                    unit_ids: vec![tank.id],
                                    x: rx,
                                    z: rz,
                                    shift_queue: false,
                                },
                            );
                        }
                        continue;
                    }
                }
            }
        }

        // 2c. Clear explosive blast zone (< 6 tiles) of enemy production buildings while allies siege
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
                let (bx, bz) = siege_arc_point(obs, eb.x, eb.z, home_x, home_z, genome.tank_siege_standoff, false);
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    20,
                    CmdEffect::UnitOrders(vec![tank.id]),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        x: bx,
                        z: bz,
                        shift_queue: false,
                    },
                );
            }
            continue;
        }

        // 3. Priority #1 snipe: assign AT MOST 1 Tank per enemy Engineer (stops 140-238 HP/s repair
        //    without baiting our entire Tank line off enemy Tanks!)
        let enemy_tank_in_range = obs
            .enemy_units
            .iter()
            .any(|e| e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < 25.0 * 25.0);
        if let Some(eng_target) = obs
            .enemy_units
            .iter()
            .filter(|e| {
                e.kind == UnitKind::Engineer
                    && dist_sq(tank.x, tank.z, e.x, e.z) < 24.5 * 24.5
                    && (!enemy_tank_in_range || !eng_snipe_claimed.contains(&e.id))
            })
            .min_by(|a, b| dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z)))
        {
            eng_snipe_claimed.insert(eng_target.id);
            if (!tank.is_busy && tank_since >= 25) || tank_since >= 65 {
                eng_snipe_batches.entry(eng_target.id).or_default().push(tank.id);
            }
            continue;
        }

        // 4. Army-wide synchronized focus-fire on lead enemy Tank (deletes enemy DPS cleanly!)
        if let Some(target) = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < 25.0 * 25.0)
            .min_by(|a, b| {
                let fa = if shared_focus_tank_id == Some(a.id) { -26.0 } else { 0.0 };
                let fb = if shared_focus_tank_id == Some(b.id) { -26.0 } else { 0.0 };
                let sa = (a.hp / a.max_hp.max(1.0)) * 30.0 + dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.75 + fa;
                let sb = (b.hp / b.max_hp.max(1.0)) * 30.0 + dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.75 + fb;
                sa.total_cmp(&sb)
            })
        {
            let td2 = dist_sq(tank.x, tank.z, target.x, target.z);
            if (!tank.is_busy && tank_since >= 22) || (shared_focus_tank_id == Some(target.id) && td2 <= 22.8 * 22.8 && tank_since >= 36) || tank_since >= 65 {
                tank_attack_batches.entry(target.id).or_default().push(tank.id);
            }
            continue;
        }

        // 6. Direct siege focus-fire on enemy production building from cannon standoff
        let enemy_tank_near = obs
            .enemy_units
            .iter()
            .any(|e| e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < 24.0 * 24.0);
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
                    && (finishing_blow || (!enemy_tank_near && !close_inf_near && !enemy_tank_guarding))
            })
            .min_by(|a, b| {
                let sa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt() + (a.hp / a.max_hp.max(1.0)) * 35.0;
                let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt() + (b.hp / b.max_hp.max(1.0)) * 35.0;
                sa.total_cmp(&sb)
            });

        if let Some(bldg) = siege_bldg {
            let bd2 = dist_sq(tank.x, tank.z, bldg.x, bldg.z);
            // Spotted artillery standoff: if stationary in 18.5..23.2 tiles, hold position for
            // pinpoint zero-spread shells instead of marching inside 18.0 return-fire range!
            if !tank.is_moving() && bd2 >= 18.5 * 18.5 && bd2 <= 23.2 * 23.2 {
                continue;
            }
            if (!tank.is_busy && tank_since >= 35) || tank_since >= 85 {
                tank_attack_batches.entry(bldg.id).or_default().push(tank.id);
            }
            continue;
        }

        // 7. Demolish contested / enemy-garrisoned civilian buildings from cannon standoff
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
                    let ga = if mem.contested_civ_buildings.contains_key(&a.id) { 0.0 } else { 22.0 };
                    let gb = if mem.contested_civ_buildings.contains_key(&b.id) { 0.0 } else { 22.0 };
                    let sa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.65
                        + (a.hp / a.max_hp.max(1.0)) * 45.0
                        + ga;
                    let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.65
                        + (b.hp / b.max_hp.max(1.0)) * 45.0
                        + gb;
                    sa.total_cmp(&sb)
                });

            if let Some(civ) = contested_civ {
                if (!tank.is_busy && tank_since >= 35) || tank_since >= 65 {
                    tank_attack_batches.entry(civ.id).or_default().push(tank.id);
                }
                continue;
            }
        }

        // 7b. Stationary cannon sweet-spot vs Infantry/Engineers when no high-value Tank/bldg focus
        if !tank.is_moving() {
            let in_sweet_spot = obs.enemy_units.iter().any(|e| {
                if e.kind.is_air() {
                    return false;
                }
                let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                d2 >= 15.5 * 15.5 && d2 <= 22.5 * 22.5
            });
            if in_sweet_spot {
                continue;
            }
        }

        // 8. Opportunistic Scrap Denial: when safely near an enemy scrap pile far from home
        //    with no friendly Engineer close and no enemy threat nearby, drive over it to destroy it!
        if is_attacker && !tank.is_busy && tank_since >= 50 && dist_sq(tank.x, tank.z, home_x, home_z) > 65.0 * 65.0 {
            let no_enemy_close = !obs.enemy_units.iter().any(|e| {
                !e.kind.is_air() && e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, tank.x, tank.z) < 22.0 * 22.0
            });
            let no_my_eng_close = !obs.my_units.iter().any(|u| {
                u.kind == UnitKind::Engineer && dist_sq(u.x, u.z, tank.x, tank.z) < 35.0 * 35.0
            });
            if no_enemy_close && no_my_eng_close {
                if let Some(scrap) = obs
                    .visible_scrap
                    .iter()
                    .find(|s| dist_sq(s.x, s.z, tank.x, tank.z) < 11.0 * 11.0)
                {
                    if obs.terrain.is_terrain_passable(UnitKind::Tank, scrap.x, scrap.z) {
                        queue.push_sub(
                            CommandPriority::ArmyMovement,
                            85,
                            CmdEffect::UnitOrders(vec![tank.id]),
                            PlayerCommand::Move {
                                player_id: obs.player_id,
                                unit_ids: vec![tank.id],
                                x: scrap.x,
                                z: scrap.z,
                                shift_queue: false,
                            },
                        );
                        continue;
                    }
                }
            }
        }

        // De-clump friendly Tanks stacked < 3.1 tiles apart (prevents Friendly Fire Hold-Fire!)
        let clumped = tanks.iter().any(|other| {
            other.id != tank.id && dist_sq(tank.x, tank.z, other.x, other.z) < 3.1 * 3.1
        });
        if (!tank.is_busy && tank_since >= 38) || (clumped && tank_since >= 55) || tank_since >= 115 {
            if is_attacker {
                attack_tanks.push(tank.id);
            } else {
                staging_tanks.push(tank.id);
            }
        }
    }

    for (tid, uids) in eng_snipe_batches {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            6,
            CmdEffect::UnitOrders(uids.clone()),
            PlayerCommand::AttackEntity {
                player_id: obs.player_id,
                unit_ids: uids,
                target_id: tid,
                shift_queue: false,
            },
        );
    }
    for (tid, uids) in tank_attack_batches {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            18,
            CmdEffect::UnitOrders(uids.clone()),
            PlayerCommand::AttackEntity {
                player_id: obs.player_id,
                unit_ids: uids,
                target_id: tid,
                shift_queue: false,
            },
        );
    }

    if !attack_tanks.is_empty() {
        let (mut tx, mut tz) = pick_ground_combat_target(obs, mem, genome, true, true);
        let (tcx, tcz) = unit_group_centroid(&tanks, &attack_tanks, home_x, home_z);
        // Combined-arms leash: anchor ONLY to nearby Infantry (< 38t from Tank centroid) so
        // trailing reinforcements from home never yank our Tank line backward!
        let att_infs: Vec<&ObservedUnit> = obs
            .my_units
            .iter()
            .filter(|u| {
                u.kind == UnitKind::Infantry
                    && !u.is_garrisoned()
                    && !u.is_fortified()
                    && mem.is_attacker(u.id)
                    && dist_sq(u.x, u.z, tcx, tcz) < 38.0 * 38.0
            })
            .collect();
        let enemy_near_tanks = obs
            .enemy_units
            .iter()
            .any(|e| !e.kind.is_air() && dist_sq(e.x, e.z, tcx, tcz) < 24.0 * 24.0);
        if !enemy_near_tanks && att_infs.len() >= 2 && dist_sq(tcx, tcz, home_x, home_z) > 45.0 * 45.0 {
            let icx = att_infs.iter().map(|u| u.x).sum::<f32>() / (att_infs.len() as f32);
            let icz = att_infs.iter().map(|u| u.z).sum::<f32>() / (att_infs.len() as f32);
            let d_t_tgt = dist_sq(tcx, tcz, tx, tz).sqrt();
            let d_i_tgt = dist_sq(icx, icz, tx, tz).sqrt();
            if d_t_tgt + 5.0 < d_i_tgt {
                let ddx = tx - icx;
                let ddz = tz - icz;
                let dd = (ddx * ddx + ddz * ddz).sqrt().max(1.0);
                // Keep Tanks slightly behind the Infantry screen so Infantry spot & soak first volleys!
                let lx = (icx - (ddx / dd) * 1.5).clamp(6.0, obs.map_width as f32 - 6.0);
                let lz = (icz - (ddz / dd) * 1.5).clamp(6.0, obs.map_height as f32 - 6.0);
                let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Tank, lx, lz, 6);
                tx = px;
                tz = pz;
            }
        }
        let visible_ground_enemy = obs.enemy_units.iter().any(|e| !e.kind.is_air());
        if visible_ground_enemy {
            let (cx, cz) = (tcx, tcz);
            let dx = tx - cx;
            let dz = tz - cz;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let facing = dz.atan2(dx);
            let (fx, fz) = if d > 19.5 && d < 50.0 {
                let raw_x = (tx - (dx / d) * 19.0).clamp(5.0, obs.map_width as f32 - 5.0);
                let raw_z = (tz - (dz / d) * 19.0).clamp(5.0, obs.map_height as f32 - 5.0);
                obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8)
            } else {
                (tx, tz)
            };
            if attack_tanks.len() >= 2 {
                queue.push_sub(
                    CommandPriority::ArmyMovement,
                    15,
                    CmdEffect::TankGroup(attack_tanks.clone()),
                    PlayerCommand::FormationMove {
                        player_id: obs.player_id,
                        unit_ids: attack_tanks,
                        center_x: fx,
                        center_z: fz,
                        facing_rad: facing,
                        spacing: genome.formation_spacing_tank.max(4.4),
                        shift_queue: false,
                    },
                );
            } else {
                queue.push_sub(
                    CommandPriority::ArmyMovement,
                    15,
                    CmdEffect::TankGroup(attack_tanks.clone()),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: attack_tanks,
                        x: fx,
                        z: fz,
                        shift_queue: false,
                    },
                );
            }
        } else {
            queue.push_sub(
                CommandPriority::ArmyMovement,
                20,
                CmdEffect::TankGroup(attack_tanks.clone()),
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: attack_tanks,
                    x: tx,
                    z: tz,
                    shift_queue: false,
                },
            );
        }
    }

    if !staging_tanks.is_empty() {
        let (tx, tz) = pick_ground_combat_target(obs, mem, genome, true, false);
        if staging_tanks.len() >= 2 && obs.enemy_units.is_empty() && obs.enemy_buildings.is_empty() {
            let facing = (tz - home_z).atan2(tx - home_x);
            queue.push_sub(
                CommandPriority::ArmyMovement,
                40,
                CmdEffect::UnitOrders(staging_tanks.clone()),
                PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: staging_tanks,
                    center_x: tx,
                    center_z: tz,
                    facing_rad: facing,
                    spacing: genome.formation_spacing_tank.max(4.2),
                    shift_queue: false,
                },
            );
        } else {
            queue.push_sub(
                CommandPriority::ArmyMovement,
                40,
                CmdEffect::UnitOrders(staging_tanks.clone()),
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: staging_tanks,
                    x: tx,
                    z: tz,
                    shift_queue: false,
                },
            );
        }
    }
}

/// Runs Helicopter micro:
/// - **Batched manual return to friendly Helipad to reload rockets**
/// - **Strict `Move` standoff at `18.5-20.0` tiles** (NEVER dives to `14.0` inside `16.0` Infantry rifle range!)
/// - Air-to-air intercept, Engineer/Tank sniping, FoW recon sweeps
pub fn micro_helicopters(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    queue: &mut CmdQueue,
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
    let mut reload_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

    for heli in &helis {
        // 1. MANDATORY MANUAL HELIPAD RELOAD (use 7/8 rockets when healthy, retreat early if damaged!)
        let needs_reload = heli.rocket_count <= 1
            || heli.is_low_ammo()
            || (heli.rocket_count < defaults().helicopter.max_rockets && heli.hp < heli.max_hp * 0.72);
        if needs_reload || mem.reloading_helis.contains(&heli.id) {
            if heli.rocket_count >= defaults().helicopter.max_rockets {
                mem.reloading_helis.remove(&heli.id);
            } else if !friendly_pads.is_empty() {
                let already_ordered = mem.reloading_helis.contains(&heli.id);
                let at_helipad = friendly_pads
                    .iter()
                    .any(|p| dist_sq(heli.x, heli.z, p.x, p.z) <= 4.8 * 4.8);
                let last = mem.last_order_tick.get(&heli.id).copied().unwrap_or(0);
                // NEVER interrupt a Helicopter hovering on a Helipad completing its 4s reload!
                if !already_ordered || (!at_helipad && !heli.is_busy && obs.tick.saturating_sub(last) >= 160) {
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
                    reload_batches.entry(pad.id).or_default().push(heli.id);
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

        let standoff_dist = if heli.rocket_count > 0 {
            genome.heli_standoff_dist.clamp(18.5, 20.0)
        } else {
            16.5 // Ground gun range is 17.0 > Infantry rifle range 16.0!
        };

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
                        UnitKind::Helicopter if heli.rocket_count > 0 => 0.45,
                        UnitKind::Tank => 0.55,
                        UnitKind::Engineer => 0.72,
                        UnitKind::Infantry => 1.5,
                        UnitKind::Helicopter => 99.0,
                    };
                    d * mult
                };
                score(a).total_cmp(&score(b))
            });

        if let Some(target) = high_value_target {
            let aa_near = !target.kind.is_air()
                && obs.enemy_units.iter().any(|e| {
                    e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, target.x, target.z) < 16.5 * 16.5
                });
            if aa_near {
                let (sx, sz) = heli_standoff_pos(obs, target.x, target.z, home_x, home_z, standoff_dist);
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    14,
                    CmdEffect::UnitOrders(vec![heli.id]),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        x: sx,
                        z: sz,
                        shift_queue: false,
                    },
                );
            } else {
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    14,
                    CmdEffect::UnitOrders(vec![heli.id]),
                    PlayerCommand::AttackEntity {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        target_id: target.id,
                        shift_queue: false,
                    },
                );
            }
            continue;
        }

        let best_bldg = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production())
            .min_by(|a, b| {
                let sa = dist_sq(heli.x, heli.z, a.x, a.z).sqrt() + (a.hp / a.max_hp.max(1.0)) * 25.0;
                let sb = dist_sq(heli.x, heli.z, b.x, b.z).sqrt() + (b.hp / b.max_hp.max(1.0)) * 25.0;
                sa.total_cmp(&sb)
            });

        if let Some(bldg) = best_bldg {
            let aa_near = obs.enemy_units.iter().any(|e| {
                e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, bldg.x, bldg.z) < 17.0 * 17.0
            });
            if aa_near || heli.rocket_count == 0 {
                let (sx, sz) = heli_standoff_pos(obs, bldg.x, bldg.z, home_x, home_z, standoff_dist);
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    22,
                    CmdEffect::UnitOrders(vec![heli.id]),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        x: sx,
                        z: sz,
                        shift_queue: false,
                    },
                );
            } else {
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    22,
                    CmdEffect::UnitOrders(vec![heli.id]),
                    PlayerCommand::AttackEntity {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        target_id: bldg.id,
                        shift_queue: false,
                    },
                );
            }
            continue;
        }

        // 2b. Rocket-strike confirmed enemy-garrisoned civilian buildings from safe standoff!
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
                let (sx, sz) = heli_standoff_pos(obs, civ.x, civ.z, home_x, home_z, 19.0);
                queue.push_sub(
                    CommandPriority::TacticalMicro,
                    32,
                    CmdEffect::UnitOrders(vec![heli.id]),
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        x: sx,
                        z: sz,
                        shift_queue: false,
                    },
                );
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
        queue.push_sub(
            CommandPriority::ArmyMovement,
            55,
            CmdEffect::UnitOrders(vec![heli.id]),
            PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: vec![heli.id],
                x: sx,
                z: sz,
                shift_queue: false,
            },
        );
    }

    for (pad_id, hids) in reload_batches {
        queue.push_sub(
            CommandPriority::CriticalSurvival,
            2,
            CmdEffect::ReloadHelis(hids.clone()),
            PlayerCommand::HelipadReload {
                player_id: obs.player_id,
                heli_ids: hids,
                helipad_id: pad_id,
                shift_queue: false,
            },
        );
    }
}

/// Computes a safe hovering standoff point between `target` and `home` outside Infantry rifle range.
fn heli_standoff_pos(
    obs: &BotObservation<'_>,
    tx: f32,
    tz: f32,
    home_x: f32,
    home_z: f32,
    standoff: f32,
) -> (f32, f32) {
    let dx = home_x - tx;
    let dz = home_z - tz;
    let d = (dx * dx + dz * dz).sqrt().max(1.0);
    let sx = (tx + (dx / d) * standoff).clamp(5.0, obs.map_width as f32 - 5.0);
    let sz = (tz + (dz / d) * standoff).clamp(5.0, obs.map_height as f32 - 5.0);
    (sx, sz)
}

#[inline]
fn is_forest_at(obs: &BotObservation<'_>, x: f32, z: f32) -> bool {
    let ix = x.floor() as i32;
    let iz = z.floor() as i32;
    if ix < 0 || iz < 0 || ix >= obs.map_width as i32 || iz >= obs.map_height as i32 {
        return false;
    }
    obs.terrain.cell_at(ix as u32, iz as u32) == TerrainCell::Forest
}

/// Finds a spread static-terrain `Forest` cover tile near `(anchor_x, anchor_z)` within
/// `[min_home, max_home]` tiles of home base (100% FoW-fair static terrain lookup!).
fn find_forest_cover_slot(
    obs: &BotObservation<'_>,
    anchor_x: f32,
    anchor_z: f32,
    home_x: f32,
    home_z: f32,
    occupied: &[(f32, f32)],
    min_home: f32,
    max_home: f32,
) -> Option<(f32, f32)> {
    let w = obs.map_width as i32;
    let h = obs.map_height as i32;
    let min_h2 = min_home * min_home;
    let max_h2 = max_home * max_home;
    let mut best: Option<(f32, f32, f32)> = None;

    let ax = anchor_x.floor() as i32;
    let az = anchor_z.floor() as i32;
    // Sample every 2 tiles in a 18-tile radius around the forward staging anchor
    for dz in (-18..=18).step_by(2) {
        let iz = az + dz;
        if iz < 4 || iz >= h - 4 {
            continue;
        }
        for dx in (-18..=18).step_by(2) {
            let ix = ax + dx;
            if ix < 4 || ix >= w - 4 {
                continue;
            }
            if obs.terrain.cell_at(ix as u32, iz as u32) != TerrainCell::Forest {
                continue;
            }
            let cx = ix as f32 + 0.5;
            let cz = iz as f32 + 0.5;
            let dh2 = dist_sq(cx, cz, home_x, home_z);
            if dh2 < min_h2 || dh2 > max_h2 {
                continue;
            }
            if occupied.iter().any(|&(ox, oz)| dist_sq(cx, cz, ox, oz) < 2.8 * 2.8) {
                continue;
            }
            let score = dist_sq(cx, cz, anchor_x, anchor_z);
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, cx, cz));
            }
        }
    }
    best.map(|(_, x, z)| (x, z))
}

/// Chooses the main ground objective (defend base -> visible enemy unit/building -> FoW exploration).
fn pick_ground_combat_target(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    genome: &BotGenome,
    prefer_buildings: bool,
    is_attacker: bool,
) -> (f32, f32) {
    let (home_x, home_z) = mem.home(obs);

    // 1. Defend own & teammate production buildings if any enemy is threatening our bases!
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
            obs.ally_buildings
                .iter()
                .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 46.0 * 46.0)
        })
        .min_by(|a, b| {
            dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
        })
    {
        return (threat.x, threat.z);
    }

    // 1b. If staging for a coordinated wave and base is safe, check for contested neutral/ally Oil Derrick first
    if !is_attacker {
        if mem.intel.rush_detected && obs.tick < 4400 {
            return mem.staging_point(obs, 11.0);
        }
        if mem.intel.enemy_mass_inf_seen && obs.tick < 4400 {
            return mem.staging_point(obs, 13.5);
        }
        if let Some(derrick) = obs
            .oil_derricks
            .iter()
            .filter(|d| {
                d.is_capturing()
                    && d.garrison_count != obs.team_id
                    && d.garrison_count != NEUTRAL_ID
                    && dist_sq(d.x, d.z, home_x, home_z) < 88.0 * 88.0
            })
            .min_by(|a, b| dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z)))
        {
            return (derrick.x, derrick.z);
        }
        return mem.staging_point(obs, genome.staging_dist);
    }

    // 2. Attack visible enemy production buildings from clean firing concave
    if prefer_buildings {
        if let Some(eb) = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production())
            .min_by(|a, b| {
                dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
            })
        {
            return siege_arc_point(obs, eb.x, eb.z, home_x, home_z, genome.tank_siege_standoff, false);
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
                siege_arc_point(obs, eb.x, eb.z, home_x, home_z, genome.tank_siege_standoff, false)
            } else {
                siege_arc_point(obs, eb.x, eb.z, home_x, home_z, genome.inf_flank_standoff + 0.5, true)
            };
        }
        if prefer_buildings && enemy.is_garrisoned() {
            if let Some(civ) = obs
                .civilian_buildings
                .iter()
                .find(|c| c.team != obs.team_id && dist_sq(enemy.x, enemy.z, c.x, c.z) < 6.5 * 6.5)
            {
                return siege_arc_point(obs, civ.x, civ.z, home_x, home_z, genome.tank_siege_standoff + 0.5, false);
            }
        }
        return (enemy.x, enemy.z);
    }

    // 4. Visible enemy buildings for Infantry: flank on the wings at bazooka standoff
    if let Some(eb) = obs
        .enemy_buildings
        .iter()
        .filter(|b| b.kind.is_production())
        .min_by(|a, b| {
            dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
        })
    {
        return siege_arc_point(obs, eb.x, eb.z, home_x, home_z, genome.inf_flank_standoff, true);
    }

    // 5. Push remembered enemy building or committed FoW exploration sector
    if let Some(&(rx, rz)) = mem.remembered_enemy_buildings.first() {
        return (rx, rz);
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
        let side = if obs.player_id.is_multiple_of(2) { 1.0 } else { -1.0 };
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
