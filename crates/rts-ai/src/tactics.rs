//! Combined-arms unit micro-controllers (Engineer, Infantry, Tank, Helicopter).
//!
//! Strictly consumes FoW-filtered [`BotObservation`] and emits validated [`PlayerCommand`]s.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::combat::TANK_CANNON_RANGE;
use rts_sim::types::{
    BuildingKind, FowState, MapPingKind, PlayerCommand, UnitKind, HELI_MAX_ROCKETS, NEUTRAL_ID,
    UNIT_FLAG_STEALTH,
};

use crate::genome::BotGenome;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};
use crate::planner::{desired_next_building, find_build_site, pick_exploration_target, TechFocus};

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
    /// Tanks currently returning to dock inside a friendly Factory for 100% HP repair.
    pub docking_tanks: BTreeSet<u32>,
    /// Last simulation tick this bot emitted a team map ping (for clean throttling).
    pub last_ping_tick: Option<u32>,
    /// Last-seen positions of enemy production buildings (remembered even in shroud).
    pub remembered_enemy_buildings: Vec<(f32, f32)>,
    /// Civilian building IDs recently observed firing garrisoned enemy shots (`id -> last_seen_tick`).
    pub contested_civ_buildings: BTreeMap<u32, u32>,
    /// Committed exploration/attack sector so armies don't oscillate mid-march.
    pub committed_sector: Option<(f32, f32, u32)>,
    /// Units already released into an active combined-arms assault wave (newly built units stage first!).
    pub committed_attackers: BTreeSet<u32>,
    pub wave_state_tick: u32,
    /// Cooldown tick per unit ID to avoid spamming redundant orders every tick.
    pub last_order_tick: BTreeMap<u32, u32>,
    /// Synchronized group-order ticks for Infantry & Tank formations (prevents staggered 1-unit Move spam!).
    pub last_inf_group_cmd_tick: u32,
    pub last_tank_group_cmd_tick: u32,
    pub scout_phase: u32,
}

impl TacticalMemory {
    /// Updates `home_pos`, prunes dead units/reloads, and refreshes remembered enemy structures.
    pub fn refresh(&mut self, obs: &BotObservation<'_>, genome: &BotGenome) {
        // 1. Anchor home_pos to our own Barracks/Factory/Helipad, or starting/respawned Engineer, or teammate Barracks.
        if let Some(b) = obs.my_buildings.first() {
            self.home_pos = Some((b.x, b.z));
        } else if self.home_pos.is_none() || obs.my_units.iter().any(|u| u.kind == UnitKind::Engineer) {
            if let Some(eng) = obs.my_units.iter().find(|u| u.kind == UnitKind::Engineer) {
                // If we lost all buildings and respawned at a teammate Barracks, re-anchor!
                if obs.my_buildings.is_empty() || self.home_pos.is_none() {
                    self.home_pos = Some((eng.x, eng.z));
                }
            } else if let Some(ally_b) = obs.ally_buildings.first() {
                self.home_pos = Some((ally_b.x, ally_b.z));
            }
        }

        // 2. Clear pending_build once the foundation appears nearby, or if Engineer died / timed out
        if let Some(pb) = self.pending_build {
            let eng_alive = obs.my_units.iter().any(|u| u.id == pb.engineer_id);
            let foundation_spawned = obs.my_buildings.iter().any(|b| {
                b.kind == pb.kind && dist_sq(b.x, b.z, pb.x, pb.z) < 9.0 * 9.0
            });
            let timed_out = obs.tick.saturating_sub(pb.issued_tick) > 220;
            let site_blocked = !crate::planner::is_valid_build_site(obs, pb.kind, pb.x, pb.z);
            if foundation_spawned {
                self.pending_build = None;
                self.build_retry_count = 0;
            } else if !eng_alive || timed_out || site_blocked {
                self.pending_build = None;
                self.build_retry_count = self.build_retry_count.wrapping_add(1);
            }
        }

        // 3. Prune reloading_helis once reloaded to full rockets or destroyed
        self.reloading_helis.retain(|&hid| {
            obs.my_units
                .iter()
                .find(|u| u.id == hid)
                .is_some_and(|u| u.rocket_count < HELI_MAX_ROCKETS)
        });
        // 3b. Prune docking_tanks once repaired near full HP, destroyed, or timed out undocked
        self.docking_tanks.retain(|&tid| {
            obs.my_units.iter().find(|u| u.id == tid).is_some_and(|u| {
                u.is_docked()
                    || (u.hp < u.max_hp * 0.95
                        && obs
                            .tick
                            .saturating_sub(self.last_order_tick.get(&tid).copied().unwrap_or(0))
                            < 260)
            })
        });

        // 4. Prune dead units from last_order_tick periodically
        if obs.tick.is_multiple_of(100) {
            let alive: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
            self.last_order_tick.retain(|id, _| alive.contains(id));
        }

        // 5. Record visible enemy production buildings in memory, and remove cleared ones in live vision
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
            // Keep if outside live vision (shrouded) or if an enemy building is still visibly there
            if obs.fow_at(rx, rz) != rts_sim::FowState::Visible {
                return true;
            }
            obs.enemy_buildings
                .iter()
                .any(|eb| eb.kind.is_production() && dist_sq(eb.x, eb.z, rx, rz) < 9.0 * 9.0)
        });

        // 5b. Track civilian buildings observed housing revealed enemy fire or already under
        //     allied urban demolition (100% FoW-fair: only uses visible enemy fire & visible HP!)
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

        // 6. Advance committed exploration sector only once actually scouted/cleared or timed out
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

        // 7. Per-wave reserve release (prevents 1-by-1 trickle feeding!)
        let alive_ids: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        self.committed_attackers.retain(|id| alive_ids.contains(id));

        let mut reserve_ids: Vec<u32> = Vec::new();
        let mut reserve_power = 0usize;
        let mut reserve_tanks = 0usize;
        for u in &obs.my_units {
            if self.committed_attackers.contains(&u.id) || u.is_garrisoned() || u.is_docked() {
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
        let enemy_base_known =
            !obs.enemy_buildings.is_empty() || !self.remembered_enemy_buildings.is_empty();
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
        let large_team = obs.ally_units.len() + obs.ally_buildings.len() >= 3;
        let waited_long = obs.tick.saturating_sub(self.wave_state_tick)
            >= if !large_team && genome.strategy_version >= 1 && has_factory {
                genome.wave_max_wait_ticks.max(480)
            } else {
                genome.wave_max_wait_ticks
            };
        let waited_follow_up = if !large_team && genome.strategy_version >= 1 && has_factory {
            // Never trickle lone Tanks! Wait for a cohesive armor+infantry wave.
            enemy_base_known
                && obs.tick.saturating_sub(self.wave_state_tick) >= 440
                && (reserve_tanks >= 2 || reserve_power >= 8)
        } else {
            enemy_base_known
                && obs.tick.saturating_sub(self.wave_state_tick)
                    >= (genome.wave_max_wait_ticks * 3 / 5).max(80)
        };
        let near_cap = (obs.economy.unit_count as usize) * 4 >= (obs.economy.unit_cap as usize) * 3;
        let team_under_attack = genome.strategy_version >= 1
            && obs.enemy_units.iter().any(|e| {
                obs.my_buildings
                    .iter()
                    .chain(obs.ally_buildings.iter())
                    .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 48.0 * 48.0)
            });
        let small_map = obs.map_width.min(obs.map_height) <= 210;
        let enough_for_wave = if !large_team && genome.strategy_version >= 3 {
            if !has_t2 {
                // Fast-Factory opening discipline: hold our 2-4 opening Infantry defensively
                // (never feed them into enemy defenders pre-Factory!) unless base is under attack
                // or we massed a real Infantry push (8+ power).
                (team_under_attack && reserve_power >= 1)
                    || reserve_power >= 8
                    || (near_cap && reserve_power >= 4)
            } else {
                // Strike sharply with 2+ Tank timing wave as soon as Factory comes online,
                // or reinforce an already-active 2+ Tank spearhead!
                (team_under_attack && reserve_power >= 1)
                    || (reserve_tanks >= genome.wave_tanks_threshold && reserve_power >= 7)
                    || reserve_tanks >= 3
                    || reserve_power >= genome.wave_power_threshold
                    || (committed_tanks_alive >= 2 && reserve_power >= 4)
                    || (near_cap && reserve_power >= 3)
                    || (waited_long && (reserve_tanks >= 1 || reserve_power >= 6))
            }
        } else if !large_team && genome.strategy_version >= 1 && has_factory {
            (team_under_attack && reserve_power >= 1)
                || (reserve_tanks >= genome.wave_tanks_threshold && reserve_power >= 7)
                || reserve_tanks >= 3
                || reserve_power >= genome.wave_power_threshold.max(11)
                || (near_cap && reserve_power >= 3)
                || ((waited_long || waited_follow_up) && reserve_power >= 3)
        } else if !large_team && genome.strategy_version >= 2 && small_map && !has_factory {
            // On compact rush maps, hold opening Infantry defensively until we have a real pack
            // (or defend immediately if our base is attacked) instead of bleeding 1-by-1 mid-map.
            (team_under_attack && reserve_power >= 1)
                || reserve_power >= 7
                || (waited_long && reserve_power >= 5)
        } else if large_team {
            (team_under_attack && reserve_power >= 1)
                || reserve_power >= 4
                || reserve_tanks >= genome.wave_tanks_threshold
                || (enemy_base_known && reserve_power >= 3)
                || (near_cap && reserve_power >= 2)
                || ((waited_long || waited_follow_up) && reserve_power >= 1)
        } else {
            (team_under_attack && reserve_power >= 1)
                || reserve_power >= genome.wave_power_threshold
                || reserve_tanks >= genome.wave_tanks_threshold
                || (enemy_base_known && reserve_power >= genome.wave_known_base_power)
                || (near_cap && reserve_power >= 2)
                || ((waited_long || waited_follow_up) && reserve_power >= 1)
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

/// Runs Engineer micro: construction, cooperative teammate build/repair, 50% scrap salvage, auto-mode.
pub fn micro_engineers(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    focus: TechFocus,
    allow_full_tech: bool,
    genome: &BotGenome,
    out_cmds: &mut Vec<PlayerCommand>,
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

    // 1. Construct needed production building (Barracks -> Factory -> Helipad)
    if mem.pending_build.is_none() {
        if let Some((bkind, min_credits)) = desired_next_building(obs, focus, allow_full_tech, genome) {
            if obs.economy.credits >= min_credits {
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
                        out_cmds.push(PlayerCommand::BuildOrder {
                            player_id: obs.player_id,
                            engineer_id: builder.id,
                            kind: bkind,
                            x: bx,
                            z: bz,
                            shift_queue: false,
                        });
                        mem.pending_build = Some(PendingBuild {
                            engineer_id: builder.id,
                            kind: bkind,
                            x: bx,
                            z: bz,
                            issued_tick: obs.tick,
                        });
                        mem.last_order_tick.insert(builder.id, obs.tick);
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
        // Prioritize incomplete own buildings, then damaged own, then teammate incomplete/damaged
        let score = |x: &ObservedBuilding| -> f32 {
            let own_bonus = if x.owner == obs.player_id { 0.0 } else { 18.0 };
            let inc_bonus = if !x.is_complete() { 0.0 } else { 10.0 };
            let hp_pct = (x.hp / x.max_hp.max(1.0)) * 20.0;
            own_bonus + inc_bonus + hp_pct
        };
        score(a).total_cmp(&score(b))
    });

    for (eng_idx, eng) in engineers.iter().enumerate() {
        if assigned.contains(&eng.id) {
            continue;
        }
        // Let currently working Engineers finish unless idle
        if eng.is_working() {
            assigned.insert(eng.id);
            continue;
        }

        // 2a. Emergency retreat for exposed Engineers away from home base!
        let eng_since = obs
            .tick
            .saturating_sub(mem.last_order_tick.get(&eng.id).copied().unwrap_or(0));
        if genome.strategy_version >= 1 && dist_sq(eng.x, eng.z, home_x, home_z) > 20.0 * 20.0 {
            let enemy_threat_close = obs.enemy_units.iter().any(|e| {
                e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, eng.x, eng.z) < 17.5 * 17.5
            });
            if enemy_threat_close {
                if eng_since >= 15 {
                    let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Engineer, home_x, home_z, 8);
                    out_cmds.push(PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![eng.id],
                        x: rx,
                        z: rz,
                        shift_queue: false,
                    });
                    mem.last_order_tick.insert(eng.id, obs.tick);
                }
                assigned.insert(eng.id);
                continue;
            }
        }

        // Check nearby incomplete or damaged friendly/teammate building
        let repair_r2 = genome.repair_search_radius * genome.repair_search_radius;
        if let Some(target) = repair_targets
            .iter()
            .find(|b| dist_sq(eng.x, eng.z, b.x, b.z) <= repair_r2)
        {
            if (!eng.is_busy && eng_since >= 35) || eng_since >= 70 {
                out_cmds.push(PlayerCommand::RepairOrAssist {
                    player_id: obs.player_id,
                    engineer_ids: vec![eng.id],
                    building_id: target.id,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(eng.id, obs.tick);
            }
            assigned.insert(eng.id);
            continue;
        }

        // 2b. Pre-stage spare Engineer beside an in-flight BuildOrder for instant 1.7x cooperative build!
        if genome.strategy_version >= 1 {
            if let Some(pb) = mem.pending_build {
                if dist_sq(eng.x, eng.z, pb.x, pb.z) > 7.5 * 7.5 && (!eng.is_busy || eng_since >= 40) {
                    let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, pb.x, pb.z, 6);
                    out_cmds.push(PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![eng.id],
                        x: sx,
                        z: sz,
                        shift_queue: false,
                    });
                    mem.last_order_tick.insert(eng.id, obs.tick);
                    assigned.insert(eng.id);
                    continue;
                }
            }
        }

        // 2b2. Respond to recent teammate Repair / Scrap pings when idle!
        if !eng.is_busy && eng_since >= 30 {
            if let Some(rping) = obs.team_pings.iter().rev().find(|p| {
                p.player_id != obs.player_id
                    && p.kind == MapPingKind::Repair
                    && p.age_ticks <= 200
                    && dist_sq(eng.x, eng.z, p.x, p.z) <= 90.0 * 90.0
            }) {
                if let Some(tb) = repair_targets
                    .iter()
                    .find(|b| dist_sq(b.x, b.z, rping.x, rping.z) <= 20.0 * 20.0)
                {
                    out_cmds.push(PlayerCommand::RepairOrAssist {
                        player_id: obs.player_id,
                        engineer_ids: vec![eng.id],
                        building_id: tb.id,
                        shift_queue: false,
                    });
                    mem.last_order_tick.insert(eng.id, obs.tick);
                    assigned.insert(eng.id);
                    continue;
                }
                if let Some(tt) = obs
                    .my_units
                    .iter()
                    .chain(obs.ally_units.iter())
                    .find(|u| {
                        u.kind == UnitKind::Tank
                            && !u.is_docked()
                            && u.hp < u.max_hp * 0.48
                            && dist_sq(u.x, u.z, rping.x, rping.z) <= 20.0 * 20.0
                    })
                {
                    out_cmds.push(PlayerCommand::RepairUnit {
                        player_id: obs.player_id,
                        engineer_ids: vec![eng.id],
                        unit_id: tt.id,
                        shift_queue: false,
                    });
                    mem.last_order_tick.insert(eng.id, obs.tick);
                    assigned.insert(eng.id);
                    continue;
                }
            }
            if let Some(sping) = obs.team_pings.iter().rev().find(|p| {
                p.player_id != obs.player_id
                    && p.kind == MapPingKind::Scrap
                    && p.age_ticks <= 200
                    && dist_sq(eng.x, eng.z, p.x, p.z) <= 95.0 * 95.0
            }) {
                let ping_safe = !obs.enemy_units.iter().any(|e| {
                    e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, sping.x, sping.z) < 18.0 * 18.0
                });
                if ping_safe {
                    if let Some(scrap) = obs.visible_scrap.iter().find(|s| {
                        !claimed_scrap.contains(&s.id)
                            && dist_sq(s.x, s.z, sping.x, sping.z) <= 22.0 * 22.0
                    }) {
                        claimed_scrap.insert(scrap.id);
                        out_cmds.push(PlayerCommand::CollectScrap {
                            player_id: obs.player_id,
                            engineer_ids: vec![eng.id],
                            scrap_id: scrap.id,
                            x: scrap.x,
                            z: scrap.z,
                            radius: 36.0,
                            shift_queue: false,
                        });
                        mem.last_order_tick.insert(eng.id, obs.tick);
                        assigned.insert(eng.id);
                        continue;
                    }
                }
            }
        }

        // 2b3. Field-repair nearby friendly damaged Tank (< 48% HP, below 50% field-repair cap)
        if (!eng.is_busy && eng_since >= 30) || eng_since >= 70 {
            if let Some(dmg_tank) = obs
                .my_units
                .iter()
                .chain(obs.ally_units.iter())
                .filter(|u| {
                    u.kind == UnitKind::Tank
                        && !u.is_docked()
                        && u.hp < u.max_hp * 0.48
                        && dist_sq(eng.x, eng.z, u.x, u.z) <= 42.0 * 42.0
                        && !obs.enemy_units.iter().any(|e| {
                            e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, u.x, u.z) < 14.0 * 14.0
                        })
                })
                .min_by(|a, b| {
                    dist_sq(eng.x, eng.z, a.x, a.z).total_cmp(&dist_sq(eng.x, eng.z, b.x, b.z))
                })
            {
                out_cmds.push(PlayerCommand::RepairUnit {
                    player_id: obs.player_id,
                    engineer_ids: vec![eng.id],
                    unit_id: dmg_tank.id,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(eng.id, obs.tick);
                assigned.insert(eng.id);
                continue;
            }
        }

        // 2c. Capture visible neutral/enemy Oil Derricks (+1 credit/s team-wide!) with spare or
        //     post-opening Engineers, cooperating with teammates already capturing the same Derrick
        //     (unless high-value scrap wreckage is much closer nearby!).
        let has_close_scrap = obs
            .visible_scrap
            .iter()
            .any(|s| !claimed_scrap.contains(&s.id) && dist_sq(eng.x, eng.z, s.x, s.z) < 42.0 * 42.0);
        let can_capture_derrick = (eng_idx >= 1
            || (!obs.my_buildings.is_empty()
                && desired_next_building(obs, focus, allow_full_tech, genome).is_none()))
            && !has_close_scrap;
        if can_capture_derrick {
            let best_derrick = obs
                .oil_derricks
                .iter()
                .filter(|d| {
                    if d.team == obs.team_id {
                        return false;
                    }
                    let d2 = dist_sq(eng.x, eng.z, d.x, d.z);
                    if d2 > 185.0 * 185.0 {
                        return false;
                    }
                    // Avoid walking an unprotected Engineer into hostile combat units guarding the Derrick
                    // (enemy Engineers alone do not deter contesting the capture!).
                    !obs.enemy_units.iter().any(|e| {
                        !e.kind.is_air()
                            && e.kind != UnitKind::Engineer
                            && dist_sq(e.x, e.z, d.x, d.z) < 16.0 * 16.0
                    })
                })
                .min_by(|a, b| {
                    let score = |d: &ObservedBuilding| -> f32 {
                        let dist = dist_sq(eng.x, eng.z, d.x, d.z).sqrt();
                        // Strongly prioritize cooperating on a Derrick our team is already capturing!
                        let coop_bonus =
                            if d.is_capturing() && d.garrison_count == obs.team_id {
                                -45.0
                            } else {
                                0.0
                            };
                        dist + coop_bonus
                    };
                    score(a).total_cmp(&score(b))
                });

            if let Some(derrick) = best_derrick {
                if (!eng.is_busy && eng_since >= 40) || eng_since >= 90 {
                    out_cmds.push(PlayerCommand::RepairOrAssist {
                        player_id: obs.player_id,
                        engineer_ids: vec![eng.id],
                        building_id: derrick.id,
                        shift_queue: false,
                    });
                    mem.last_order_tick.insert(eng.id, obs.tick);
                }
                assigned.insert(eng.id);
                continue;
            }
        }

        // 3. Reclaim visible 50% vehicle/aircraft scrap (strictly avoid hostile combat units in 1v1;
        //    in large team battles allies screen the frontline so salvage closer to Tank/Heli wrecks!)
        let large_team = obs.ally_units.len() + obs.ally_buildings.len() >= 3;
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
                let danger_unit = if !large_team && genome.strategy_version >= 1 {
                    obs.enemy_units.iter().any(|e| {
                        e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, s.x, s.z) < 22.0 * 22.0
                    })
                } else {
                    obs.enemy_units.iter().any(|e| {
                        e.kind == UnitKind::Tank && dist_sq(e.x, e.z, s.x, s.z) < 10.0 * 10.0
                    })
                };
                let bldg_rad = if !large_team && genome.strategy_version >= 1 {
                    18.0
                } else {
                    11.0
                };
                let near_enemy_bldg = obs
                    .enemy_buildings
                    .iter()
                    .any(|b| b.kind.is_production() && dist_sq(b.x, b.z, s.x, s.z) < bldg_rad * bldg_rad);
                !danger_unit && !near_enemy_bldg
            })
            .min_by(|a, b| {
                let sa = dist_sq(eng.x, eng.z, a.x, a.z) / (a.credit_value.max(20) as f32);
                let sb = dist_sq(eng.x, eng.z, b.x, b.z) / (b.credit_value.max(20) as f32);
                sa.total_cmp(&sb)
            });

        if let Some(scrap) = best_scrap {
            claimed_scrap.insert(scrap.id);
            if (!eng.is_busy && eng_since >= 35) || eng_since >= 65 {
                out_cmds.push(PlayerCommand::CollectScrap {
                    player_id: obs.player_id,
                    engineer_ids: vec![eng.id],
                    scrap_id: scrap.id,
                    x: scrap.x,
                    z: scrap.z,
                    radius: 44.0,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(eng.id, obs.tick);
            }
            assigned.insert(eng.id);
            continue;
        }

        // 4. Enable Auto-Repair + safe-zone Area Scrap Reclaim
        let (cx, cz, rec_rad) = if !large_team && genome.strategy_version >= 1 {
            // Keep auto-reclaim centered safely near our own base / front perimeter instead of
            // pulling unarmed Engineers into deep enemy-held mid-map!
            let rx = (home_x * 0.80 + (obs.map_width as f32 * 0.5) * 0.20)
                .clamp(8.0, obs.map_width as f32 - 8.0);
            let rz = (home_z * 0.80 + (obs.map_height as f32 * 0.5) * 0.20)
                .clamp(8.0, obs.map_height as f32 - 8.0);
            (rx, rz, 42.0)
        } else {
            let rx = (home_x * 0.35 + (obs.map_width as f32 * 0.5) * 0.65)
                .clamp(8.0, obs.map_width as f32 - 8.0);
            let rz = (home_z * 0.35 + (obs.map_height as f32 * 0.5) * 0.65)
                .clamp(8.0, obs.map_height as f32 - 8.0);
            (rx, rz, 64.0)
        };
        if !eng.auto_mode_enabled {
            out_cmds.push(PlayerCommand::EngineerAutoMode {
                player_id: obs.player_id,
                engineer_ids: vec![eng.id],
                auto_repair: true,
                auto_reclaim: true,
                reclaim_center_x: cx,
                reclaim_center_z: cz,
                reclaim_radius: rec_rad,
            });
            mem.last_order_tick.insert(eng.id, obs.tick);
            continue;
        }

        // 5. Mid-map spare salvage Engineer staging (active in v0 and large team battles;
        //    disabled in 1v1 v1+ to avoid lone suicide-Engineer bleeding)
        if (genome.strategy_version == 0 || large_team)
            && eng_idx >= 1
            && mem.pending_build.is_none()
            && !eng.is_busy
            && eng_since >= 80
            && dist_sq(eng.x, eng.z, cx, cz) > 28.0 * 28.0
            && !obs
                .enemy_units
                .iter()
                .any(|e| !e.kind.is_air() && dist_sq(e.x, e.z, cx, cz) < 18.0 * 18.0)
        {
            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, cx, cz, 10);
            out_cmds.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: vec![eng.id],
                x: sx,
                z: sz,
                shift_queue: false,
            });
            mem.last_order_tick.insert(eng.id, obs.tick);
        } else if !large_team
            && genome.strategy_version >= 1
            && !eng.is_busy
            && eng_since >= 90
            && dist_sq(eng.x, eng.z, home_x, home_z) > 24.0 * 24.0
        {
            // Return idle Engineers home after finishing distant salvage so they stay safe & ready to build/repair
            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, home_x, home_z, 8);
            out_cmds.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: vec![eng.id],
                x: sx,
                z: sz,
                shift_queue: false,
            });
            mem.last_order_tick.insert(eng.id, obs.tick);
        }
    }
}

/// Runs Infantry micro: civilian building garrisoning, fortify vs tanks/frontlines, anti-air/anti-tank combat.
pub fn micro_infantry(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    out_cmds: &mut Vec<PlayerCommand>,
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
    let mut garrison_candidates: BTreeMap<u32, u8> = BTreeMap::new();
    for civ in &obs.civilian_buildings {
        if civ.hp > civ.max_hp * 0.35
            && (civ.team == NEUTRAL_ID || civ.team == obs.team_id)
            && civ.garrison_count < civ.kind.garrison_capacity()
        {
            let slots = civ.kind.garrison_capacity().saturating_sub(civ.garrison_count).min(3);
            garrison_candidates.insert(civ.id, slots);
        }
    }

    let mut fortified_count = infantry.iter().filter(|u| u.is_fortified() || u.is_fortifying()).count();
    let max_fortified = ((infantry.len() as f32 * genome.inf_fortify_max_ratio).round() as usize).clamp(1, 8);

    let mut attack_group: Vec<u32> = Vec::new();
    let mut staging_group: Vec<u32> = Vec::new();
    let mut fortify_on: Vec<u32> = Vec::new();
    let mut fortify_off: Vec<u32> = Vec::new();
    let mut hold_fire_on: Vec<u32> = Vec::new();
    let mut hold_fire_off: Vec<u32> = Vec::new();
    let mut garrison_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut inf_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

    for inf in &infantry {
        let is_attacker = mem.is_attacker(inf.id);
        let is_stealth = (inf.flags & UNIT_FLAG_STEALTH) != 0;
        // Check nearest enemy Tank, Helicopter & nearest any enemy
        let nearest_tank_d2 = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Tank)
            .map(|e| dist_sq(inf.x, inf.z, e.x, e.z))
            .min_by(f32::total_cmp);
        let nearest_heli_d2 = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Helicopter)
            .map(|e| dist_sq(inf.x, inf.z, e.x, e.z))
            .min_by(f32::total_cmp);
        let nearest_enemy_d2 = obs
            .enemy_units
            .iter()
            .map(|e| dist_sq(inf.x, inf.z, e.x, e.z))
            .min_by(f32::total_cmp);

        // 0. Forest stealth ambush Hold-Fire discipline: hold fire while healthy & hidden in Forest
        //    as an enemy Tank closes from 11..26 tiles, then open fire once within ambush range!
        let enemy_in_close_ambush = nearest_enemy_d2.is_some_and(|d2| d2 <= 11.0 * 11.0);
        let tank_in_approach_band =
            nearest_tank_d2.is_some_and(|d2| (11.0 * 11.0..=26.0 * 26.0).contains(&d2));
        if is_stealth && !inf.is_fortifying() && inf.hp >= inf.max_hp * 0.80 && tank_in_approach_band && !enemy_in_close_ambush {
            if !inf.is_hold_fire() {
                hold_fire_on.push(inf.id);
            }
            continue;
        } else if inf.is_hold_fire() && (!is_stealth || enemy_in_close_ambush || !tank_in_approach_band) {
            hold_fire_off.push(inf.id);
        }

        // 1. Fortify / Unfortify logic (fortified Infantry fire Bazookas immediately at 28.0 range
        //    with anti-crush + 40% damage reduction; unfortified Infantry can also fire Bazookas
        //    after 3.0s stationary!)
        if inf.is_fortified() || inf.is_fortifying() {
            // Stay fortified while an enemy unit is within 32 tiles or a sieged enemy building is in Bazooka range (28.0)
            let enemy_nearby = nearest_enemy_d2.is_some_and(|d2| d2 < 32.0 * 32.0);
            let bldg_in_bazooka_range = obs.enemy_buildings.iter().any(|b| {
                b.kind.is_production() && dist_sq(inf.x, inf.z, b.x, b.z) < 27.0 * 27.0
            });
            let near_home = dist_sq(inf.x, inf.z, home_x, home_z) < 28.0 * 28.0;
            let should_advance =
                !enemy_nearby && !bldg_in_bazooka_range && (is_attacker || !near_home || infantry.len() >= 5);
            if should_advance && !inf.is_fortifying() {
                fortify_off.push(inf.id);
                fortified_count = fortified_count.saturating_sub(1);
            }
            continue;
        }

        // Anti-armor & Anti-air Fortify: fortified Infantry fire Bazookas immediately (0.0s vs 3.0s
        // stationary wait when unfortified), resist Tank crush, and engage out to 28.0 tiles!
        let ft_r2 = genome.inf_fortify_tank_dist * genome.inf_fortify_tank_dist;
        let large_team = obs.ally_units.len() + obs.ally_buildings.len() >= 3;
        let tank_closing = nearest_tank_d2.is_some_and(|d2| d2 < ft_r2.max(22.0 * 22.0));
        let heli_in_bazooka_range = nearest_heli_d2.is_some_and(|d2| d2 <= 27.0 * 27.0);
        // Urgent Bazooka deployment against Tanks/Helicopters bypasses conservative idle cap
        if tank_closing || heli_in_bazooka_range {
            fortify_on.push(inf.id);
            fortified_count += 1;
            continue;
        }
        // Tactical frontline fortify when defending (don't stall an active assault wave!)
        let frontline_hold = !is_attacker
            && nearest_enemy_d2.is_some_and(|d2| (9.0 * 9.0..=21.0 * 21.0).contains(&d2));
        // Proactive chokepoint/defensive fortify for 1-2 Infantry near staging/home
        let guard_fortify = !is_attacker
            && fortified_count < 2
            && (inf.id % 4 == 0)
            && dist_sq(inf.x, inf.z, home_x, home_z) > 12.0 * 12.0
            && dist_sq(inf.x, inf.z, home_x, home_z) < 42.0 * 42.0
            && !inf.is_moving();

        if (frontline_hold || guard_fortify) && fortified_count < max_fortified {
            fortify_on.push(inf.id);
            fortified_count += 1;
            continue;
        }

        // 2. Garrison nearby civilian buildings for cover + stealth ambush
        //    (avoid hijacking committed attackers that are actively marching on discovered enemy bases)
        let inf_last = mem.last_order_tick.get(&inf.id).copied().unwrap_or(0);
        let inf_since = obs.tick.saturating_sub(inf_last);
        let allow_garrison = !is_attacker
            || (obs.enemy_buildings.is_empty() && !inf.is_busy && inf_since >= 40)
            || (large_team && inf.id.is_multiple_of(3) && inf_since >= 40);
        let garr_range = if is_attacker {
            (genome.inf_garrison_range * 0.52).min(26.0)
        } else {
            genome.inf_garrison_range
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
                if genome.strategy_version >= 2 {
                    garrison_batches.entry(civ.id).or_default().push(inf.id);
                } else {
                    out_cmds.push(PlayerCommand::Garrison {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        building_id: civ.id,
                        shift_queue: false,
                    });
                }
                mem.last_order_tick.insert(inf.id, obs.tick);
                continue;
            }
        }

        // 2a. Anti-Air close-in: move within 28.0-tile Bazooka range of nearby Helicopters
        if genome.strategy_version >= 2 {
            if let Some(heli_target) = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind == UnitKind::Helicopter && dist_sq(inf.x, inf.z, e.x, e.z) < 36.0 * 36.0)
                .min_by(|a, b| {
                    let sa = a.hp + dist_sq(inf.x, inf.z, a.x, a.z).sqrt() * 4.0;
                    let sb = b.hp + dist_sq(inf.x, inf.z, b.x, b.z).sqrt() * 4.0;
                    sa.total_cmp(&sb)
                })
            {
                if (!inf.is_busy && inf_since >= 25) || inf_since >= 65 {
                    inf_attack_batches.entry(heli_target.id).or_default().push(inf.id);
                    mem.last_order_tick.insert(inf.id, obs.tick);
                }
                continue;
            }
        }

        // 2b. Focus-fire visible enemy production buildings with Bazookas ONLY when friendly Tanks
        //     are not already sieging it (keeps Infantry out of allied Tank splash & LoF corridors
        //     under smart friendly-fire avoidance!).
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
                if (!inf.is_busy && inf_since >= 40) || inf_since >= 85 {
                    if genome.strategy_version >= 2 {
                        inf_attack_batches.entry(eb.id).or_default().push(inf.id);
                    } else {
                        out_cmds.push(PlayerCommand::AttackEntity {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            target_id: eb.id,
                            shift_queue: false,
                        });
                    }
                    mem.last_order_tick.insert(inf.id, obs.tick);
                }
                continue;
            }
        }

        // 2c. Clear explosive blast zone: if Infantry accidentally stepped within 6 tiles of an
        //     enemy production building while allied Tanks/Helicopters are sieging it, step back
        //     to bazooka standoff so allied ordnance can fire cleanly under smart FF avoidance!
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
                let (bx, bz) = siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 16.0, true);
                out_cmds.push(PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![inf.id],
                    x: bx,
                    z: bz,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(inf.id, obs.tick);
            }
            continue;
        }

        // 3. Collect mobile Infantry for coordinated attack wave or staging defense
        if (!inf.is_busy && inf_since >= 45) || inf_since >= 130 {
            if is_attacker {
                attack_group.push(inf.id);
            } else {
                staging_group.push(inf.id);
            }
        }
    }

    if !hold_fire_on.is_empty() {
        out_cmds.push(PlayerCommand::HoldFire {
            player_id: obs.player_id,
            unit_ids: hold_fire_on,
            enable: Some(true),
        });
    }
    if !hold_fire_off.is_empty() {
        out_cmds.push(PlayerCommand::HoldFire {
            player_id: obs.player_id,
            unit_ids: hold_fire_off,
            enable: Some(false),
        });
    }
    if !fortify_on.is_empty() {
        out_cmds.push(PlayerCommand::Fortify {
            player_id: obs.player_id,
            unit_ids: fortify_on,
            enable: Some(true),
            shift_queue: false,
        });
    }
    if !fortify_off.is_empty() {
        out_cmds.push(PlayerCommand::Fortify {
            player_id: obs.player_id,
            unit_ids: fortify_off,
            enable: Some(false),
            shift_queue: false,
        });
    }
    for (bid, uids) in garrison_batches {
        out_cmds.push(PlayerCommand::Garrison {
            player_id: obs.player_id,
            unit_ids: uids,
            building_id: bid,
            shift_queue: false,
        });
    }
    for (tid, uids) in inf_attack_batches {
        out_cmds.push(PlayerCommand::AttackEntity {
            player_id: obs.player_id,
            unit_ids: uids,
            target_id: tid,
            shift_queue: false,
        });
    }

    if !attack_group.is_empty() {
        let (tx, tz) = pick_ground_combat_target(obs, mem, genome, false, true);
        for &id in &attack_group {
            mem.last_order_tick.insert(id, obs.tick);
        }
        mem.last_inf_group_cmd_tick = obs.tick;
        // In v2+, fan Infantry into a spread combat concave against visible enemies to prevent
        // Tank splash wipes and eliminate friendly-fire line-of-fire blocking!
        if genome.strategy_version >= 2 && attack_group.len() >= 3 && !obs.enemy_units.is_empty() {
            let (cx, cz) = unit_group_centroid(&infantry, &attack_group, home_x, home_z);
            let dx = tx - cx;
            let dz = tz - cz;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let facing = dz.atan2(dx);
            // Position Infantry concave at ~11.5 tiles standoff when approaching close enemies
            let (fx, fz) = if d > 13.0 && d < 36.0 {
                let raw_x = (tx - (dx / d) * 11.5).clamp(5.0, obs.map_width as f32 - 5.0);
                let raw_z = (tz - (dz / d) * 11.5).clamp(5.0, obs.map_height as f32 - 5.0);
                obs.find_nearest_fair_passable(UnitKind::Infantry, raw_x, raw_z, 6)
            } else {
                (tx, tz)
            };
            out_cmds.push(PlayerCommand::FormationMove {
                player_id: obs.player_id,
                unit_ids: attack_group,
                center_x: fx,
                center_z: fz,
                facing_rad: facing,
                spacing: genome.formation_spacing_inf,
                shift_queue: false,
            });
        } else {
            out_cmds.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: attack_group,
                x: tx,
                z: tz,
                shift_queue: false,
            });
        }
    }
    if !staging_group.is_empty() {
        let (tx, tz) = pick_ground_combat_target(obs, mem, genome, false, false);
        for &id in &staging_group {
            mem.last_order_tick.insert(id, obs.tick);
        }
        if staging_group.len() >= 3 && obs.enemy_units.is_empty() {
            let facing = (tz - home_z).atan2(tx - home_x);
            out_cmds.push(PlayerCommand::FormationMove {
                player_id: obs.player_id,
                unit_ids: staging_group,
                center_x: tx,
                center_z: tz,
                facing_rad: facing,
                spacing: genome.formation_spacing_inf,
                shift_queue: false,
            });
        } else {
            out_cmds.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: staging_group,
                x: tx,
                z: tz,
                shift_queue: false,
            });
        }
    }
}

/// Runs Tank micro: crush unfortified Infantry/Engineers, siege enemy buildings & contested towns, push to victory.
pub fn micro_tanks(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    out_cmds: &mut Vec<PlayerCommand>,
) {
    let tanks: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .collect();
    if tanks.is_empty() {
        return;
    }

    let free_factories: Vec<&ObservedBuilding> = obs
        .my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .filter(|b| {
            b.kind == BuildingKind::Factory
                && b.is_complete()
                && !b.is_repairing_unit()
                && b.hp >= b.max_hp * 0.35
        })
        .collect();
    let mut claimed_factories: BTreeSet<u32> = BTreeSet::new();

    let (home_x, home_z) = mem.home(obs);
    let large_team = obs.ally_units.len() + obs.ally_buildings.len() >= 3;
    let mut attack_tanks: Vec<u32> = Vec::new();
    let mut staging_tanks: Vec<u32> = Vec::new();
    let mut tank_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

    for tank in &tanks {
        let is_attacker = mem.is_attacker(tank.id);
        let last = mem.last_order_tick.get(&tank.id).copied().unwrap_or(0);
        let tank_since = obs.tick.saturating_sub(last);

        // 0. Factory docking repair for injured Tanks (< 55% HP) when a free safe Factory exists
        if tank.hp < tank.max_hp * 0.55 {
            if mem.docking_tanks.contains(&tank.id) && tank_since < 180 {
                continue;
            }
            if let Some(fac) = free_factories
                .iter()
                .filter(|f| {
                    !claimed_factories.contains(&f.id)
                        && dist_sq(tank.x, tank.z, f.x, f.z) <= 110.0 * 110.0
                        && !obs.enemy_units.iter().any(|e| {
                            e.kind == UnitKind::Tank && dist_sq(e.x, e.z, f.x, f.z) < 16.0 * 16.0
                        })
                })
                .min_by(|a, b| {
                    dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))
                })
            {
                claimed_factories.insert(fac.id);
                mem.docking_tanks.insert(tank.id);
                mem.last_order_tick.insert(tank.id, obs.tick);
                out_cmds.push(PlayerCommand::RepairAtBuilding {
                    player_id: obs.player_id,
                    unit_ids: vec![tank.id],
                    building_id: fac.id,
                    shift_queue: false,
                });
                continue;
            }
        }

        // 1. Opportunistic Tank Crush on nearby unfortified enemy Infantry or Engineers.
        //    In 1v1 v2+: NEVER suicide-dive a lone/damaged Tank 34 tiles into a Bazooka swarm!
        //    In large team battles: spearhead armor punches through Infantry clusters with allies.
        let max_crush_r = if large_team {
            genome.tank_crush_radius.max(42.0)
        } else if genome.strategy_version >= 2 {
            genome.tank_crush_radius.min(14.5)
        } else {
            genome.tank_crush_radius
        };
        let crush_r2 = max_crush_r * max_crush_r;
        let can_safely_crush =
            large_team || genome.strategy_version < 2 || tank.hp >= tank.max_hp * 0.50;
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
                    if !large_team && genome.strategy_version >= 2 {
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
                        // Avoid diving into 3+ Bazooka Infantry unless backed by multiple Tanks
                        if hostile_inf_around >= 3 && friendly_tanks_near < 2 {
                            return false;
                        }
                        if hostile_inf_around >= 5 {
                            return false;
                        }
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
                    let score = |u: &ObservedUnit| -> f32 {
                        let base = dist_sq(tank.x, tank.z, u.x, u.z).sqrt()
                            * if u.kind == UnitKind::Engineer { 0.78 } else { 1.0 };
                        let has_cluster_neighbor = obs.enemy_units.iter().any(|o| {
                            o.id != u.id
                                && matches!(o.kind, UnitKind::Infantry | UnitKind::Engineer)
                                && !o.is_fortified()
                                && !o.is_garrisoned()
                                && dist_sq(u.x, u.z, o.x, o.z) < 4.5 * 4.5
                        });
                        if has_cluster_neighbor { base * 0.75 } else { base }
                    };
                    score(a).total_cmp(&score(b))
                })
        } else {
            None
        };

        if let Some(victim) = crush_victim {
            let dx = victim.x - tank.x;
            let dz = victim.z - tank.z;
            let d = (dx * dx + dz * dz).sqrt().max(0.5);
            let retrack_cd = if d < 14.0 { 6 } else { 12 };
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
                out_cmds.push(PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![tank.id],
                    x: target.0,
                    z: target.1,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(tank.id, obs.tick);
            }
            continue;
        }

        // 1a. Anti-Bazooka Kiting (1v1 v2+): Tank cannon range is `TANK_CANNON_RANGE` (54.0) vs Bazooka 28.0!
        //     If 2+ enemy Infantry (or fortified Infantry, or when damaged) are inside 14.5 tiles,
        //     reverse out to 19.5-tile standoff so our cannon shells them safely!
        if !large_team && genome.strategy_version >= 2 {
            let mut threat_sum_x = 0.0_f32;
            let mut threat_sum_z = 0.0_f32;
            let mut close_inf_cnt = 0usize;
            let mut has_fort_close = false;
            for e in &obs.enemy_units {
                if e.kind == UnitKind::Infantry
                    && !e.is_garrisoned()
                    && dist_sq(tank.x, tank.z, e.x, e.z) < 14.5 * 14.5
                {
                    threat_sum_x += e.x;
                    threat_sum_z += e.z;
                    close_inf_cnt += 1;
                    if e.is_fortified() {
                        has_fort_close = true;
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
                    out_cmds.push(PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        x: kx,
                        z: kz,
                        shift_queue: false,
                    });
                    mem.last_order_tick.insert(tank.id, obs.tick);
                }
                continue;
            }
        }

        // 1b. Clear explosive blast zone: if a Tank accidentally parked inside the splash zone
        //     (< 6 tiles) of an enemy production building while allies are sieging it, back off
        //     to clean cannon standoff so allied Tanks & Helis can fire freely!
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
                            && dist_sq(a.x, a.z, b.x, b.z) < TANK_CANNON_RANGE * TANK_CANNON_RANGE
                    })
        }) {
            if tank_since >= 20 {
                let (bx, bz) = siege_arc_point(obs, eb.x, eb.z, home_x, home_z, genome.tank_siege_standoff, false);
                out_cmds.push(PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![tank.id],
                    x: bx,
                    z: bz,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(tank.id, obs.tick);
            }
            continue;
        }

        // 1c. High-value focus-fire (v2+): snipe repairing enemy Engineers and focus lowest-HP
        //     enemy Tanks anywhere inside `TANK_CANNON_RANGE` (54.0 tiles when spotted!).
        if genome.strategy_version >= 2 {
            let prio_unit = obs
                .enemy_units
                .iter()
                .filter(|e| {
                    matches!(e.kind, UnitKind::Engineer | UnitKind::Tank)
                        && dist_sq(tank.x, tank.z, e.x, e.z) < TANK_CANNON_RANGE * TANK_CANNON_RANGE
                })
                .min_by(|a, b| {
                    let score = |e: &ObservedUnit| -> f32 {
                        let d = dist_sq(tank.x, tank.z, e.x, e.z).sqrt();
                        if e.kind == UnitKind::Engineer {
                            // Strongly prioritize sniping Engineers repairing buildings!
                            d * 0.45
                        } else {
                            // Focus lowest-HP Tank to eliminate enemy DPS fast
                            (e.hp / e.max_hp.max(1.0)) * 30.0 + d * 0.75 + 8.0
                        }
                    };
                    score(a).total_cmp(&score(b))
                });
            if let Some(target) = prio_unit {
                if (!tank.is_busy && tank_since >= 30) || tank_since >= 70 {
                    tank_attack_batches.entry(target.id).or_default().push(tank.id);
                    mem.last_order_tick.insert(tank.id, obs.tick);
                }
                continue;
            }
        }

        // 2. Direct siege focus-fire on enemy production building from cannon standoff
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
                    && (is_attacker
                        || dist_sq(tank.x, tank.z, b.x, b.z)
                            < TANK_CANNON_RANGE * TANK_CANNON_RANGE)
                    && (finishing_blow || (!enemy_tank_near && !close_inf_near && !enemy_tank_guarding))
            })
            .min_by(|a, b| {
                let sa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt() + (a.hp / a.max_hp.max(1.0)) * 30.0;
                let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt() + (b.hp / b.max_hp.max(1.0)) * 30.0;
                sa.total_cmp(&sb)
            });

        if let Some(bldg) = siege_bldg {
            if (!tank.is_busy && tank_since >= 40) || tank_since >= 85 {
                if genome.strategy_version >= 2 {
                    tank_attack_batches.entry(bldg.id).or_default().push(tank.id);
                } else {
                    out_cmds.push(PlayerCommand::AttackEntity {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        target_id: bldg.id,
                        shift_queue: false,
                    });
                }
                mem.last_order_tick.insert(tank.id, obs.tick);
            }
            continue;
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
                if (!tank.is_busy && tank_since >= 35) || tank_since >= 65 {
                    if genome.strategy_version >= 2 {
                        tank_attack_batches.entry(civ.id).or_default().push(tank.id);
                    } else {
                        out_cmds.push(PlayerCommand::AttackEntity {
                            player_id: obs.player_id,
                            unit_ids: vec![tank.id],
                            target_id: civ.id,
                            shift_queue: false,
                        });
                    }
                    mem.last_order_tick.insert(tank.id, obs.tick);
                }
                continue;
            }
        }

        // In v2+, if a Tank is already stationary inside optimal spotted cannon standoff
        // (`15.5..(TANK_CANNON_RANGE - 2.0)` tiles) of a visible ground enemy, let it fire
        // stationary (3x accuracy!) instead of walking closer!
        if !large_team && genome.strategy_version >= 2 && !tank.is_moving() {
            let max_sweet = TANK_CANNON_RANGE - 2.0;
            let in_sweet_spot = obs.enemy_units.iter().any(|e| {
                if e.kind.is_air() {
                    return false;
                }
                let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                (15.5 * 15.5..=max_sweet * max_sweet).contains(&d2)
            });
            if in_sweet_spot {
                continue;
            }
        }

        if (!tank.is_busy && tank_since >= 45) || tank_since >= 130 {
            if is_attacker {
                attack_tanks.push(tank.id);
            } else {
                staging_tanks.push(tank.id);
            }
        }
    }

    for (tid, uids) in tank_attack_batches {
        out_cmds.push(PlayerCommand::AttackEntity {
            player_id: obs.player_id,
            unit_ids: uids,
            target_id: tid,
            shift_queue: false,
        });
    }

    if !attack_tanks.is_empty() {
        let (tx, tz) = pick_ground_combat_target(obs, mem, genome, true, true);
        for &id in &attack_tanks {
            mem.last_order_tick.insert(id, obs.tick);
        }
        mem.last_tank_group_cmd_tick = obs.tick;
        // In v2+, deploy attacking Tanks into a wide standoff FormationMove concave at ~19.5 tiles
        // from visible ground enemies (maximizes simultaneous LoF, eliminates move-fire spread,
        // and stays cleanly outside 13-tile Bazooka range!).
        let visible_ground_enemy = obs.enemy_units.iter().any(|e| !e.kind.is_air());
        if genome.strategy_version >= 2 && visible_ground_enemy {
            let (cx, cz) = unit_group_centroid(&tanks, &attack_tanks, home_x, home_z);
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
                out_cmds.push(PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: attack_tanks,
                    center_x: fx,
                    center_z: fz,
                    facing_rad: facing,
                    spacing: genome.formation_spacing_tank.max(4.0),
                    shift_queue: false,
                });
            } else {
                out_cmds.push(PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: attack_tanks,
                    x: fx,
                    z: fz,
                    shift_queue: false,
                });
            }
        } else {
            out_cmds.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: attack_tanks,
                x: tx,
                z: tz,
                shift_queue: false,
            });
        }
    }
    if !staging_tanks.is_empty() {
        let (tx, tz) = pick_ground_combat_target(obs, mem, genome, true, false);
        for &id in &staging_tanks {
            mem.last_order_tick.insert(id, obs.tick);
        }
        if staging_tanks.len() >= 3 && obs.enemy_units.is_empty() && obs.enemy_buildings.is_empty() {
            let facing = (tz - home_z).atan2(tx - home_x);
            out_cmds.push(PlayerCommand::FormationMove {
                player_id: obs.player_id,
                unit_ids: staging_tanks,
                center_x: tx,
                center_z: tz,
                facing_rad: facing,
                spacing: genome.formation_spacing_tank,
                shift_queue: false,
            });
        } else {
            out_cmds.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: staging_tanks,
                x: tx,
                z: tz,
                shift_queue: false,
            });
        }
    }
}

/// Runs Helicopter micro: **manual return to friendly Helipad to reload rockets**,
/// air-to-air interception, anti-armor raids, and FoW recon sweeps.
pub fn micro_helicopters(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    out_cmds: &mut Vec<PlayerCommand>,
) {
    let helis: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked())
        .collect();
    if helis.is_empty() {
        return;
    }

    // All completed friendly + teammate Helipads (DESIGN.md: any friendly Helipad can reload!)
    let friendly_pads: Vec<&ObservedBuilding> = obs
        .my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .filter(|b| b.kind == BuildingKind::Helipad && b.is_complete())
        .collect();

    let (home_x, home_z) = mem.home(obs);

    for heli in &helis {
        // 0. Repair-only Helipad docking when heavily damaged (< 55% HP) even with full rockets
        if heli.rocket_count >= HELI_MAX_ROCKETS && heli.hp < heli.max_hp * 0.55 {
            if let Some(pad) = friendly_pads
                .iter()
                .filter(|p| {
                    !p.is_reloading_heli()
                        && !p.is_repairing_unit()
                        && p.hp >= p.max_hp * 0.35
                })
                .min_by(|a, b| {
                    dist_sq(heli.x, heli.z, a.x, a.z).total_cmp(&dist_sq(heli.x, heli.z, b.x, b.z))
                })
            {
                let last = mem.last_order_tick.get(&heli.id).copied().unwrap_or(0);
                if obs.tick.saturating_sub(last) >= 60 {
                    out_cmds.push(PlayerCommand::RepairAtBuilding {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        building_id: pad.id,
                        shift_queue: false,
                    });
                    mem.last_order_tick.insert(heli.id, obs.tick);
                }
                continue;
            }
        }

        // 1. MANDATORY MANUAL HELIPAD RELOAD: pull back after spending most of a salvo
        //    or taking anti-air fire after firing rockets so Helis survive the return trip!
        let needs_reload = heli.rocket_count <= genome.heli_reload_rockets
            || heli.is_low_ammo()
            || (heli.rocket_count < HELI_MAX_ROCKETS && heli.hp < heli.max_hp * genome.heli_retreat_hp_ratio);
        if needs_reload || mem.reloading_helis.contains(&heli.id) {
            if heli.rocket_count >= HELI_MAX_ROCKETS {
                mem.reloading_helis.remove(&heli.id);
            } else if !friendly_pads.is_empty() {
                let already_ordered = mem.reloading_helis.contains(&heli.id);
                let at_helipad = friendly_pads
                    .iter()
                    .any(|p| dist_sq(heli.x, heli.z, p.x, p.z) <= 4.8 * 4.8);
                let last = mem.last_order_tick.get(&heli.id).copied().unwrap_or(0);
                // NEVER interrupt a Helicopter that is already hovering on a Helipad completing its 4s reload!
                if !already_ordered || (!at_helipad && !heli.is_busy && obs.tick.saturating_sub(last) >= 180) {
                    // Prefer an unoccupied nearby Helipad, else nearest friendly Helipad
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
                    out_cmds.push(PlayerCommand::HelipadReload {
                        player_id: obs.player_id,
                        heli_ids: vec![heli.id],
                        helipad_id: pad.id,
                        shift_queue: false,
                    });
                    mem.reloading_helis.insert(heli.id);
                    mem.last_order_tick.insert(heli.id, obs.tick);
                }
                continue;
            }
        }

        // 2. Loaded Helicopter combat targeting:
        //    Priority: enemy Helicopters (air-to-air!) -> enemy Tanks/Engineers -> enemy production buildings -> recon -> Infantry
        let last = mem.last_order_tick.get(&heli.id).copied().unwrap_or(0);
        let heli_since = obs.tick.saturating_sub(last);
        if (heli.is_busy && heli_since < 40) || heli_since < 20 {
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
                        UnitKind::Helicopter if heli.rocket_count > 0 => 0.45,
                        UnitKind::Tank => 0.55,
                        UnitKind::Engineer => 0.85,
                        UnitKind::Infantry => 1.5,
                        UnitKind::Helicopter => 99.0,
                    };
                    d * mult
                };
                score(a).total_cmp(&score(b))
            });

        if let Some(target) = high_value_target {
            // Only back off from fortified/garrisoned Infantry within Bazooka reach (13.0t):
            // unfortified Infantry cannot fire Bazookas or rifles at Helicopters, and once outside
            // 14.5t standoff we issue AttackEntity so the Helicopter aligns its nose to fire rockets!
            let aa_too_close = genome.strategy_version >= 2
                && !target.kind.is_air()
                && heli.rocket_count > 0
                && obs.enemy_units.iter().any(|e| {
                    e.kind == UnitKind::Infantry
                        && (e.is_fortified() || e.is_fortifying() || e.is_garrisoned())
                        && dist_sq(e.x, e.z, heli.x, heli.z) < 14.5 * 14.5
                });
            if aa_too_close {
                // Pull back to 18.5-tile rocket standoff (outside 13-tile fortified Bazooka range!)
                let dx = home_x - target.x;
                let dz = home_z - target.z;
                let d = (dx * dx + dz * dz).sqrt().max(1.0);
                let sx = (target.x + (dx / d) * genome.heli_standoff_dist)
                    .clamp(5.0, obs.map_width as f32 - 5.0);
                let sz = (target.z + (dz / d) * genome.heli_standoff_dist)
                    .clamp(5.0, obs.map_height as f32 - 5.0);
                out_cmds.push(PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    x: sx,
                    z: sz,
                    shift_queue: false,
                });
            } else {
                out_cmds.push(PlayerCommand::AttackEntity {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    target_id: target.id,
                    shift_queue: false,
                });
            }
            mem.last_order_tick.insert(heli.id, obs.tick);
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
            let aa_near = genome.strategy_version >= 2
                && heli.rocket_count > 0
                && obs.enemy_units.iter().any(|e| {
                    e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, bldg.x, bldg.z) < 16.0 * 16.0
                });
            if aa_near {
                let dx = home_x - bldg.x;
                let dz = home_z - bldg.z;
                let d = (dx * dx + dz * dz).sqrt().max(1.0);
                let sx = (bldg.x + (dx / d) * genome.heli_standoff_dist)
                    .clamp(5.0, obs.map_width as f32 - 5.0);
                let sz = (bldg.z + (dz / d) * genome.heli_standoff_dist)
                    .clamp(5.0, obs.map_height as f32 - 5.0);
                out_cmds.push(PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    x: sx,
                    z: sz,
                    shift_queue: false,
                });
            } else {
                out_cmds.push(PlayerCommand::AttackEntity {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    target_id: bldg.id,
                    shift_queue: false,
                });
            }
            mem.last_order_tick.insert(heli.id, obs.tick);
            continue;
        }

        // 2b. Rocket-strike confirmed enemy-garrisoned / damaged contested civilian buildings
        //     from 21-tile rocket range (outside 16-tile Infantry rifle range!) to flush defenders.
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
                out_cmds.push(PlayerCommand::AttackEntity {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    target_id: civ.id,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(heli.id, obs.tick);
                continue;
            }
        }

        // 3. Fast air recon sweep over unexplored/shrouded sectors when enemy base is not yet spotted
        //    (avoid suiciding into enemy anti-air Infantry while the enemy base is still unfound!)
        let (sx, sz) = pick_exploration_target(
            obs,
            home_x,
            home_z,
            &mem.remembered_enemy_buildings,
            mem.scout_phase.wrapping_add(heli.id),
            true,
        );
        out_cmds.push(PlayerCommand::Move {
            player_id: obs.player_id,
            unit_ids: vec![heli.id],
            x: sx,
            z: sz,
            shift_queue: false,
        });
        mem.last_order_tick.insert(heli.id, obs.tick);
    }
}

/// Runs off-map support & building service abilities:
/// - Emergency `EjectDocked` when a servicing Factory/Helipad is critically damaged (`< 25%` HP)
/// - `ArtilleryCall` (`$1,000`) on clustered visible enemy buildings / fortified Infantry (FF-safe)
/// - `SmokeCall` (`$500`) to screen endangered damaged Tanks or cover Infantry advancing under Tank fire
pub fn micro_support_abilities(
    obs: &BotObservation<'_>,
    out_cmds: &mut Vec<PlayerCommand>,
) {
    // 1. Emergency eject docked vehicles from critically threatened own Factory/Helipad
    for b in &obs.my_buildings {
        if matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad)
            && b.is_complete()
            && (b.is_repairing_unit() || b.is_reloading_heli())
            && b.hp < b.max_hp * 0.25
        {
            out_cmds.push(PlayerCommand::EjectDocked {
                player_id: obs.player_id,
                building_id: b.id,
            });
        }
    }

    // Avoid starving our first T2 structure (Factory $2,200 / Helipad $2,000) when we have a
    // Barracks + Engineer and haven't placed any Factory or Helipad yet.
    let has_barracks = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Barracks);
    let has_engineer = obs.my_units.iter().any(|u| u.kind == UnitKind::Engineer);
    let has_t2 = obs
        .my_buildings
        .iter()
        .any(|b| matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad));
    let saving_for_first_t2 = has_barracks && has_engineer && !has_t2;
    let artillery_min_credits = if saving_for_first_t2 { 3200.0 } else { 1150.0 };
    let smoke_min_credits = if saving_for_first_t2 { 2700.0 } else { 650.0 };

    // 2. Off-map Artillery Call ($1,000, 60s cd): strike dense visible enemy clusters safely
    if obs.economy.artillery_cooldown_sec <= 0.01 && obs.economy.credits >= artillery_min_credits {
        let mut best_target: Option<(f32, f32, f32)> = None; // (score, x, z)
        let is_ff_safe = |tx: f32, tz: f32| -> bool {
            let safe_r2 = 15.0 * 15.0;
            !obs.my_units
                .iter()
                .chain(obs.ally_units.iter())
                .any(|u| !u.is_docked() && dist_sq(u.x, u.z, tx, tz) < safe_r2)
                && !obs
                    .my_buildings
                    .iter()
                    .chain(obs.ally_buildings.iter())
                    .any(|b| dist_sq(b.x, b.z, tx, tz) < safe_r2)
        };

        // Score clustered enemy production buildings
        for eb in &obs.enemy_buildings {
            if !eb.kind.is_production() || obs.fow_at(eb.x, eb.z) != FowState::Visible {
                continue;
            }
            if !is_ff_safe(eb.x, eb.z) {
                continue;
            }
            let near_bldgs = obs
                .enemy_buildings
                .iter()
                .filter(|o| o.kind.is_production() && dist_sq(o.x, o.z, eb.x, eb.z) <= 10.0 * 10.0)
                .count();
            let near_units = obs
                .enemy_units
                .iter()
                .filter(|u| !u.kind.is_air() && dist_sq(u.x, u.z, eb.x, eb.z) <= 10.0 * 10.0)
                .count();
            if near_bldgs >= 2 || (near_bldgs >= 1 && near_units >= 2) {
                let score = (near_bldgs as f32) * 3.0 + (near_units as f32) * 1.25;
                if best_target.is_none_or(|b| score > b.0) {
                    best_target = Some((score, eb.x, eb.z));
                }
            }
        }

        // Score clustered visible enemy ground units (>= 3 within 10 tiles, bonus for fortified Inf / Tanks)
        for eu in &obs.enemy_units {
            if eu.kind.is_air() || obs.fow_at(eu.x, eu.z) != FowState::Visible {
                continue;
            }
            let mut cnt = 0usize;
            let mut score = 0.0_f32;
            let mut sx = 0.0_f32;
            let mut sz = 0.0_f32;
            for other in &obs.enemy_units {
                if other.kind.is_air() || dist_sq(other.x, other.z, eu.x, eu.z) > 10.0 * 10.0 {
                    continue;
                }
                cnt += 1;
                sx += other.x;
                sz += other.z;
                score += match other.kind {
                    UnitKind::Tank => 2.2,
                    UnitKind::Infantry if other.is_fortified() => 2.0,
                    UnitKind::Infantry => 1.1,
                    UnitKind::Engineer => 1.0,
                    UnitKind::Helicopter => 0.0,
                };
            }
            if cnt >= 3 {
                let cx = sx / cnt as f32;
                let cz = sz / cnt as f32;
                if obs.fow_at(cx, cz) == FowState::Visible
                    && is_ff_safe(cx, cz)
                    && best_target.is_none_or(|b| score > b.0)
                {
                    best_target = Some((score, cx, cz));
                }
            }
        }

        if let Some((_, tx, tz)) = best_target {
            out_cmds.push(PlayerCommand::ArtilleryCall {
                player_id: obs.player_id,
                x: tx,
                z: tz,
            });
        }
    }

    // 3. Off-map Smoke Barrage ($500, 30s cd): screen endangered damaged Tank or advancing Infantry
    if obs.economy.smoke_cooldown_sec <= 0.01 && obs.economy.credits >= smoke_min_credits {
        let already_smoked = |x: f32, z: f32| -> bool {
            obs.smoke_clouds
                .iter()
                .any(|c| c.remaining_sec > 2.0 && dist_sq(c.x, c.z, x, z) <= 10.0 * 10.0)
        };
        let mut smoke_pos: Option<(f32, f32)> = None;

        // 3a. Screen endangered damaged Tank
        for tank in &obs.my_units {
            if tank.kind != UnitKind::Tank || tank.is_docked() || tank.hp >= tank.max_hp * 0.55 {
                continue;
            }
            if let Some(threat) = obs
                .enemy_units
                .iter()
                .filter(|e| {
                    (e.kind == UnitKind::Tank
                        || (e.kind == UnitKind::Infantry && e.is_fortified()))
                        && dist_sq(tank.x, tank.z, e.x, e.z) <= 32.0 * 32.0
                })
                .min_by(|a, b| {
                    dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))
                })
            {
                let sx = (tank.x * 0.72 + threat.x * 0.28).clamp(2.0, obs.map_width as f32 - 2.0);
                let sz = (tank.z * 0.72 + threat.z * 0.28).clamp(2.0, obs.map_height as f32 - 2.0);
                if obs.fow_at(sx, sz) != FowState::Unexplored && !already_smoked(sx, sz) {
                    smoke_pos = Some((sx, sz));
                    break;
                }
            }
        }

        // 3b. Cover advancing Infantry under heavy enemy Tank fire
        if smoke_pos.is_none() {
            for et in &obs.enemy_units {
                if et.kind != UnitKind::Tank {
                    continue;
                }
                let mut cnt = 0usize;
                let mut ix = 0.0_f32;
                let mut iz = 0.0_f32;
                for inf in &obs.my_units {
                    if inf.kind == UnitKind::Infantry && !inf.is_garrisoned() {
                        let d2 = dist_sq(inf.x, inf.z, et.x, et.z);
                        if (14.0 * 14.0..=34.0 * 34.0).contains(&d2) {
                            cnt += 1;
                            ix += inf.x;
                            iz += inf.z;
                        }
                    }
                }
                if cnt >= 2 {
                    let cx = ix / cnt as f32;
                    let cz = iz / cnt as f32;
                    let sx = (cx * 0.60 + et.x * 0.40).clamp(2.0, obs.map_width as f32 - 2.0);
                    let sz = (cz * 0.60 + et.z * 0.40).clamp(2.0, obs.map_height as f32 - 2.0);
                    if obs.fow_at(sx, sz) != FowState::Unexplored && !already_smoked(sx, sz) {
                        smoke_pos = Some((sx, sz));
                        break;
                    }
                }
            }
        }

        if let Some((sx, sz)) = smoke_pos {
            out_cmds.push(PlayerCommand::SmokeCall {
                player_id: obs.player_id,
                x: sx,
                z: sz,
            });
        }
    }
}

/// Emits throttled, actionable team map pings (`Defend`, `Repair`, `Attack`, `Scrap`)
/// so human teammates and allied bots can coordinate seamlessly.
pub fn micro_team_pings(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    out_cmds: &mut Vec<PlayerCommand>,
) {
    if mem
        .last_ping_tick
        .is_some_and(|t| obs.tick.saturating_sub(t) < 160)
    {
        return;
    }
    let has_recent_ping = |kind: MapPingKind, x: f32, z: f32| -> bool {
        obs.team_pings.iter().any(|p| {
            p.kind == kind && p.age_ticks < 160 && dist_sq(p.x, p.z, x, z) <= 24.0 * 24.0
        })
    };

    // 1. Defend: enemy combat unit threatening our production base
    if let Some(threat) = obs.enemy_units.iter().find(|e| {
        e.kind != UnitKind::Engineer
            && obs
                .my_buildings
                .iter()
                .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 45.0 * 45.0)
    }) {
        if !has_recent_ping(MapPingKind::Defend, threat.x, threat.z) {
            mem.last_ping_tick = Some(obs.tick);
            out_cmds.push(PlayerCommand::MapPing {
                player_id: obs.player_id,
                kind: MapPingKind::Defend,
                x: threat.x,
                z: threat.z,
            });
            return;
        }
    }

    // 2. Repair: damaged own production building with no own Engineer already nearby working
    if let Some(dmg_b) = obs.my_buildings.iter().find(|b| {
        b.kind.is_production()
            && b.is_complete()
            && b.hp < b.max_hp * 0.72
            && !obs.my_units.iter().any(|u| {
                u.kind == UnitKind::Engineer
                    && u.is_working()
                    && dist_sq(u.x, u.z, b.x, b.z) < 10.0 * 10.0
            })
    }) {
        if !has_recent_ping(MapPingKind::Repair, dmg_b.x, dmg_b.z) {
            mem.last_ping_tick = Some(obs.tick);
            out_cmds.push(PlayerCommand::MapPing {
                player_id: obs.player_id,
                kind: MapPingKind::Repair,
                x: dmg_b.x,
                z: dmg_b.z,
            });
            return;
        }
    }

    // 3. Attack: coordinated wave launching against a visible enemy production building
    if mem.committed_attackers.len() >= 3 {
        if let Some(eb) = obs.enemy_buildings.iter().find(|b| b.kind.is_production()) {
            if !has_recent_ping(MapPingKind::Attack, eb.x, eb.z) {
                mem.last_ping_tick = Some(obs.tick);
                out_cmds.push(PlayerCommand::MapPing {
                    player_id: obs.player_id,
                    kind: MapPingKind::Attack,
                    x: eb.x,
                    z: eb.z,
                });
                return;
            }
        }
    }

    // 4. Scrap: spotted high-value vehicle wreckage with no own Engineer nearby
    if let Some(scrap) = obs.visible_scrap.iter().find(|s| {
        s.credit_value >= 200
            && !obs
                .my_units
                .iter()
                .any(|u| u.kind == UnitKind::Engineer && dist_sq(u.x, u.z, s.x, s.z) < 24.0 * 24.0)
    }) {
        if !has_recent_ping(MapPingKind::Scrap, scrap.x, scrap.z) {
            mem.last_ping_tick = Some(obs.tick);
            out_cmds.push(PlayerCommand::MapPing {
                player_id: obs.player_id,
                kind: MapPingKind::Scrap,
                x: scrap.x,
                z: scrap.z,
            });
        }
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
            genome.strategy_version >= 1
                && obs
                    .ally_buildings
                    .iter()
                    .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 46.0 * 46.0)
        })
        .min_by(|a, b| {
            dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
        })
    {
        return (threat.x, threat.z);
    }

    // 1a. Defend nearby owned or actively capturing friendly Oil Derricks against raiders
    //     using defenders/Infantry (keep committed spearhead Tanks on the main frontline push!)
    if !is_attacker || !prefer_buildings {
        if let Some(threat) = obs
            .enemy_units
            .iter()
            .filter(|e| {
                (!prefer_buildings || !e.kind.is_air())
                    && obs.oil_derricks.iter().any(|d| {
                        (d.team == obs.team_id
                            || (d.is_capturing() && d.garrison_count == obs.team_id))
                            && dist_sq(d.x, d.z, home_x, home_z) < 65.0 * 65.0
                            && dist_sq(e.x, e.z, d.x, d.z) < 22.0 * 22.0
                    })
            })
            .min_by(|a, b| {
                dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
            })
        {
            return (threat.x, threat.z);
        }
    }

    // 1a2. Respond to recent teammate Defend map pings when our own base is not under immediate attack
    if let Some(dping) = obs.team_pings.iter().rev().find(|p| {
        p.player_id != obs.player_id && p.kind == MapPingKind::Defend && p.age_ticks <= 200
    }) {
        return (dping.x, dping.z);
    }

    // 1b. If staging for a coordinated wave and base is safe, mass at forward staging point
    if !is_attacker {
        return mem.staging_point(obs, genome.staging_dist);
    }

    // 2. Attack visible enemy production buildings (spread Tanks on a wide center firing arc
    //    and send Infantry to flank wings so Infantry never stand inside Tank LoF corridors!)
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

    // 3. Engage nearest visible enemy unit (ground-only for Tanks).
    //    If that enemy unit is hugging an enemy production building (e.g. repairing Engineer),
    //    hold at clean weapon standoff so allies never flood the building's splash danger zone!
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

    // 5. Coordinate with recent teammate Attack map pings ahead of generic FoW exploration
    if let Some(aping) = obs.team_pings.iter().rev().find(|p| {
        p.player_id != obs.player_id && p.kind == MapPingKind::Attack && p.age_ticks <= 240
    }) {
        return (aping.x, aping.z);
    }

    // 6. Push remembered enemy building or committed FoW exploration sector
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

/// Computes a per-player standoff siege point on a clean firing concave around `(bx, bz)`
/// so allied units never stack inside explosive splash radii or block each other's lines of fire.
/// When `flank_wings` is true (Infantry), positions units on the outer flanks so Tanks hold a
/// clear center firing corridor.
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
        // Spread Tanks across [-1.02, +1.02] radians along the center firing concave
        let slot = ((obs.player_id as usize) % 7) as f32 - 3.0;
        slot * 0.34
    };
    let min_dist_sq = (standoff * 0.72).powi(2);
    let max_x = obs.map_width as f32 - 6.0;
    let max_z = obs.map_height as f32 - 6.0;
    // Try primary arc angle, mirrored angle (for map-edge buildings), then interior base_ang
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
