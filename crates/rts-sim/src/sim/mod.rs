//! Fixed 20 Hz simulation tick pipeline (`World`) for Ochre Alert.
//!
//! Supports both:
//! - Full playable matches (`World::new_match`) up to 32 players / 8 teams with
//!   spatial hashing, multi-layer LRU flow fields, parallel per-team FoW, two-tier
//!   ballistics with full friendly fire, fortify, stealth, tank crush, civilian
//!   garrison collapse, manual Helipad reloads, cooperative Engineers, and auto-respawn.
//! - Phase 0 stress-test demo mode (`World::new_phase0_demo`) with 2,000 autonomous units.

mod barrages;
mod combat_step;
mod commands;
mod demo_step;
mod docking;
mod economy;
mod footprint;
mod groups;
mod mechanics;
mod orders;
mod placement;
mod selection;
mod steering;
mod telemetry;
mod visibility;

pub use telemetry::PathingTelemetry;
pub use visibility::LastSeenCivState;

use crate::checkpoint::WorldCheckpoint;
use crate::combat::{resolve_tank_crush, PlannedCombat};
use crate::demo::generate_phase0_demo;
use crate::fow::FowSystem;
use crate::map_features::MapFeatures;
use crate::pathfind::FlowFieldCache;
use crate::sim::steering::step_single_match_unit;
use crate::soa::{BuildingStore, ProjectileStore, ScrapStore, UnitSpawn, UnitStore};
use crate::spatial::SpatialHash;
use crate::terrain::{generate_procedural_map_with_features, MapMetadata, TerrainGrid};
use crate::types::{
    wrap_angle, ActiveMapPing, MapPingFxEvent, MatchConfig, MatchStatus, MechanicsCounters,
    PendingArtilleryStrike, PlayerState, SmokeCloud, UnitKind, UnitOrder, WorldFxQueue,
    BLDG_FLAG_ALIVE, MAP_PING_DURATION_TICKS, MAX_PLAYERS, MAX_TEAMS, NEUTRAL_ID, SIM_TICK_DT,
    SUPPRESSION_DECAY_PER_SEC, SUPPRESSION_FLAG_THRESHOLD, TANK_READY_RACK_MAX,
    TANK_READY_RACK_REFILL_SEC, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED,
    UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_MOVING, UNIT_FLAG_SUPPRESSED,
    UNIT_FLAG_WORKING,
};
#[cfg(feature = "parallel")]
use rayon::prelude::*;
use std::collections::HashMap;

/// Parallel per-unit movement & turret step output.
#[derive(Debug, Clone, Copy, Default)]
struct UnitStepOut {
    pos_x: f32,
    pos_y: f32,
    pos_z: f32,
    vel_x: f32,
    vel_z: f32,
    hull_heading: f32,
    turret_heading: f32,
    target_x: f32,
    target_z: f32,
    flags: u32,
    has_manual_order: u8,
    spawn_tracer: bool,
    reached_goal: bool,
    yielding_to_ally: bool,
    wall_bypass_side: i8,
    wall_bypass_ticks: u8,
    escape_heading: f32,
    escape_ticks: u8,
    osc_settle_ticks: u8,
}

/// Complete authoritative/client simulation world state.
#[derive(Debug, Clone)]
pub struct World {
    pub tick: u32,
    pub paused: bool,
    pub demo_mode: bool,
    pub match_status: MatchStatus,
    pub team_count: u8,
    pub local_player_id: u8,
    pub local_team_id: u8,
    pub selected_building_id: u32,

    next_entity_id: u32,
    pub map_metadata: Option<MapMetadata>,
    pub map_features: MapFeatures,
    pub terrain: TerrainGrid,
    pub spatial: SpatialHash,
    pub flow_fields: FlowFieldCache,
    pub fow: FowSystem,

    pub players: Vec<PlayerState>,
    pub units: UnitStore,
    pub buildings: BuildingStore,
    pub scrap: ScrapStore,
    pub projectiles: ProjectileStore,

    /// Per-tick fire-and-forget ballistic/explosion FX queue (cleared at start of each `step()`).
    pub fx: WorldFxQueue,
    /// Cumulative mechanics instrumentation counters for tests & 32-player soak assertions.
    pub counters: MechanicsCounters,
    pub camera_bounds: [f32; 4],
    /// Per-team sticky last-seen Civilian Building state (`[team_idx][building_id]`) for FoW (#27).
    pub last_seen_civ: Vec<HashMap<u32, LastSeenCivState>>,
    /// Active off-map Artillery & Smoke Calls (serialized in checkpoints so rewind/reconnect preserve strikes).
    pub pending_artillery: Vec<PendingArtilleryStrike>,
    /// Live battlefield smoke clouds blocking FoW sight lines and clamping close-range visibility.
    pub smoke_clouds: Vec<SmokeCloud>,
    /// Active team tactical map pings (automatically pruned after `MAP_PING_DURATION_TICKS`, max 32/team).
    pub map_pings: Vec<ActiveMapPing>,
    /// Per-tick map ping FX events (cleared each tick alongside `self.fx`).
    pub fx_map_pings: Vec<MapPingFxEvent>,
    /// Map ping FX events queued between `step()` calls so `SimBridge::tick()` always publishes them.
    pending_map_ping_fx: Vec<MapPingFxEvent>,

    unit_step_scratch: Vec<UnitStepOut>,
    combat_aim_scratch: Vec<Option<PlannedCombat>>,
    prev_pos_scratch: Vec<(f32, f32)>,
    sep_push_x: Vec<f32>,
    sep_push_z: Vec<f32>,

    // Per-player tactical under-attack alert & map-ping throttle timestamps
    last_bldg_alert_tick: [u32; MAX_PLAYERS],
    last_unit_alert_tick: [u32; MAX_PLAYERS],
    last_map_ping_tick: [Option<u32>; MAX_PLAYERS],

    // Continuous per-tick motion telemetry counters (resettable via `reset_motion_metrics()`)
    motion_angular_thrash_events: u32,
    motion_stutter_ticks: u32,
    motion_chokepoint_crossings: u32,
}

impl World {
    /// Creates an empty world backed by `terrain`.
    pub fn new(terrain: TerrainGrid, unit_capacity: usize) -> Self {
        let w = terrain.width;
        let h = terrain.height;
        Self {
            tick: 0,
            paused: false,
            demo_mode: false,
            match_status: MatchStatus::InProgress,
            team_count: 2,
            local_player_id: 0,
            local_team_id: 0,
            selected_building_id: 0,
            next_entity_id: 1,
            map_metadata: None,
            map_features: MapFeatures::default(),
            spatial: SpatialHash::new(w, h),
            flow_fields: FlowFieldCache::new(w, h),
            fow: FowSystem::new(w, h, 2),
            terrain,
            players: Vec::new(),
            units: UnitStore::with_capacity(unit_capacity),
            buildings: BuildingStore::with_capacity(128),
            scrap: ScrapStore::with_capacity(256),
            projectiles: ProjectileStore::with_capacity(512),
            fx: WorldFxQueue::default(),
            counters: MechanicsCounters::default(),
            camera_bounds: [0.0, 0.0, w as f32, h as f32],
            last_seen_civ: vec![HashMap::new(); MAX_TEAMS],
            pending_artillery: Vec::new(),
            smoke_clouds: Vec::new(),
            map_pings: Vec::new(),
            fx_map_pings: Vec::new(),
            pending_map_ping_fx: Vec::new(),
            unit_step_scratch: Vec::with_capacity(unit_capacity),
            combat_aim_scratch: Vec::with_capacity(unit_capacity),
            prev_pos_scratch: Vec::with_capacity(unit_capacity),
            sep_push_x: Vec::with_capacity(unit_capacity),
            sep_push_z: Vec::with_capacity(unit_capacity),
            last_bldg_alert_tick: [0; MAX_PLAYERS],
            last_unit_alert_tick: [0; MAX_PLAYERS],
            last_map_ping_tick: [None; MAX_PLAYERS],
            motion_angular_thrash_events: 0,
            motion_stutter_ticks: 0,
            motion_chokepoint_crossings: 0,
        }
    }

    /// Creates a full playable match (1v1 up to 16v16 / 8v8v8v8) per DESIGN.md Section 2.
    ///
    /// Each player starts in their team's spawn zone with **1 Engineer** and `starting_credits`.
    pub fn new_match(config: MatchConfig) -> Self {
        let (terrain, meta, features) = generate_procedural_map_with_features(
            config.seed,
            config.map_width,
            config.map_height,
            config.team_count,
            config.biome,
        );
        let est_units = (config.players.len() * (config.unit_cap_per_player as usize)).min(2400);
        let mut world = Self::new(terrain, est_units.max(128));
        world.map_features = features;
        world.team_count = config.team_count.clamp(2, 8);
        world.fow = FowSystem::new(config.map_width, config.map_height, world.team_count);
        world.demo_mode = false;

        // Spawn destructible civilian buildings from map metadata and register footprints
        for civ in &meta.civilian_buildings {
            let y = world.terrain.sample_height(civ.x, civ.z);
            let id = world.alloc_entity_id();
            let (fx, fz) = civ.kind.footprint();
            world.buildings.spawn(
                id, civ.kind, NEUTRAL_ID, NEUTRAL_ID, civ.x, y, civ.z, 1.0, 0,
            );
            world
                .terrain
                .set_building_footprint(id, civ.x, civ.z, fx, fz, true);
        }

        // Group players by team to spread starting Engineers cleanly inside each spawn region
        let max_pid = config
            .players
            .iter()
            .map(|p| p.player_id as usize)
            .max()
            .unwrap_or(0);
        world.players = (0..=max_pid)
            .map(|pid| PlayerState {
                player_id: pid as u8,
                team_id: 0,
                credits: 0.0,
                passive_income_per_sec: 0.0,
                base_passive_income_per_sec: 0.0,
                derrick_income_bonus: 0.0,
                unit_count: 0,
                unit_cap: config.unit_cap_per_player,
                engineer_respawn_timer: 0.0,
                has_built_production: false,
                total_scrap_collected: 0,
                buildings_destroyed: 0,
                units_lost: 0,
                artillery_cooldown_sec: 0.0,
                smoke_cooldown_sec: 0.0,
            })
            .collect();

        let ai_mult =
            if config.ai_income_multiplier.is_finite() && config.ai_income_multiplier >= 0.0 {
                config.ai_income_multiplier
            } else {
                1.0
            };
        let mut team_slot_counts = [0usize; 8];
        for p in &config.players {
            let pid = p.player_id as usize;
            let tid = (p.team_id % world.team_count) as usize;
            let base_income = if p.is_ai {
                config.passive_income_per_sec * ai_mult
            } else {
                config.passive_income_per_sec
            };
            world.players[pid] = PlayerState {
                player_id: p.player_id,
                team_id: tid as u8,
                credits: config.starting_credits,
                passive_income_per_sec: base_income,
                base_passive_income_per_sec: base_income,
                derrick_income_bonus: 0.0,
                unit_count: 1,
                unit_cap: config.unit_cap_per_player,
                engineer_respawn_timer: 0.0,
                has_built_production: false,
                total_scrap_collected: 0,
                buildings_destroyed: 0,
                units_lost: 0,
                artillery_cooldown_sec: 0.0,
                smoke_cooldown_sec: 0.0,
            };

            let slot_in_team = team_slot_counts[tid];
            team_slot_counts[tid] += 1;

            let sr = &meta.spawn_regions[tid % meta.spawn_regions.len()];
            let ang = (slot_in_team as f32) * 1.15;
            let dist = if slot_in_team == 0 {
                0.0
            } else {
                3.5 + (slot_in_team as f32) * 1.15
            };
            let raw_x =
                (sr.center_x + ang.cos() * dist).clamp(4.0, world.terrain.width as f32 - 4.0);
            let raw_z =
                (sr.center_z + ang.sin() * dist).clamp(4.0, world.terrain.height as f32 - 4.0);
            let (px, pz) = world.terrain.find_nearest_footprint_passable(
                UnitKind::Engineer,
                raw_x,
                raw_z,
                UnitKind::Engineer.footprint_clearance_margin(),
                12,
            );
            let py = world.terrain.sample_height(px, pz);
            let heading = (world.terrain.height as f32 * 0.5 - pz)
                .atan2(world.terrain.width as f32 * 0.5 - px);
            let id = world.alloc_entity_id();

            world.units.spawn(UnitSpawn {
                id,
                kind: UnitKind::Engineer,
                team: tid as u8,
                owner: p.player_id,
                pos_x: px,
                pos_y: py,
                pos_z: pz,
                heading,
                target_x: px,
                target_z: pz,
                rocket_count: 0,
                extra_flags: 0,
                phase: (pid as f32) * 0.7,
            });
        }

        if let Some(first) = config.players.first() {
            world.local_player_id = first.player_id;
            world.local_team_id = first.team_id % world.team_count;
        }

        world.map_metadata = Some(meta);
        world
            .spatial
            .rebuild(&world.units, &world.buildings, &world.scrap);
        world
            .fow
            .update(&world.terrain, &world.units, &world.buildings);
        world.update_last_seen_civilian_buildings();
        world.fow.write_to_tile_grid(
            world.local_team_id,
            &mut world.terrain.fow,
            world.terrain.width,
            world.terrain.height,
        );
        world
    }

    /// Creates the Phase 0 256x256 demo world with `unit_count` active moving units.
    pub fn new_phase0_demo(seed: u64, unit_count: usize) -> Self {
        generate_phase0_demo(seed, unit_count)
    }

    #[inline]
    pub fn alloc_entity_id(&mut self) -> u32 {
        let id = self.next_entity_id;
        self.next_entity_id = self.next_entity_id.wrapping_add(1).max(1);
        id
    }

    #[inline]
    pub(crate) fn next_entity_id_raw(&self) -> u32 {
        self.next_entity_id
    }

    /// Reconstructs a live [`World`] from a deserialized [`WorldCheckpoint`].
    pub(crate) fn from_checkpoint_struct(mut cp: WorldCheckpoint) -> Self {
        let w = cp.terrain.width;
        let h = cp.terrain.height;
        let cells_n = (w as usize) * (h as usize);
        if cp.terrain.fow.len() != cells_n {
            cp.terrain.fow = vec![0; cells_n];
        }
        if cp.terrain.river_sdf.len() != cells_n {
            let spawn_regions = cp
                .map_metadata
                .as_ref()
                .map(|m| m.spawn_regions.as_slice())
                .unwrap_or(&[]);
            cp.terrain
                .rebuild_river_sdf(&cp.map_features, spawn_regions);
        }
        if cp.terrain.bridges.is_empty() && !cp.map_features.bridges.is_empty() {
            cp.terrain.bridges = cp.map_features.bridges.clone();
        }
        if cp.map_features.junctions.is_empty() && !cp.map_features.roads.is_empty() {
            cp.map_features.compute_road_junctions();
        }
        cp.terrain.building_occ = vec![0; cells_n];
        for bi in 0..cp.buildings.len() {
            if (cp.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0 {
                cp.terrain.set_building_footprint(
                    cp.buildings.ids[bi],
                    cp.buildings.pos_x[bi],
                    cp.buildings.pos_z[bi],
                    cp.buildings.footprint_x[bi],
                    cp.buildings.footprint_z[bi],
                    true,
                );
            }
        }
        let mut last_map_ping_tick = [None; MAX_PLAYERS];
        for ping in &cp.map_pings {
            let pid = ping.player_id as usize;
            if pid < MAX_PLAYERS {
                last_map_ping_tick[pid] = Some(
                    last_map_ping_tick[pid].map_or(ping.tick, |prev: u32| prev.max(ping.tick)),
                );
            }
        }
        let cap = cp.units.len().max(128);
        let mut world = Self {
            tick: cp.tick,
            paused: cp.paused,
            demo_mode: cp.demo_mode,
            match_status: cp.match_status,
            team_count: cp.team_count,
            local_player_id: cp.local_player_id,
            local_team_id: cp.local_team_id,
            selected_building_id: cp.selected_building_id,
            next_entity_id: cp.next_entity_id.max(1),
            map_metadata: cp.map_metadata,
            map_features: cp.map_features,
            spatial: SpatialHash::new(w, h),
            flow_fields: FlowFieldCache::new(w, h),
            fow: cp.fow,
            terrain: cp.terrain,
            players: cp.players,
            units: cp.units,
            buildings: cp.buildings,
            scrap: cp.scrap,
            projectiles: cp.projectiles,
            fx: WorldFxQueue::default(),
            counters: cp.counters,
            camera_bounds: cp.camera_bounds,
            last_seen_civ: if cp.last_seen_civ.len() >= MAX_TEAMS {
                cp.last_seen_civ
            } else {
                let mut v = cp.last_seen_civ;
                v.resize_with(MAX_TEAMS, HashMap::new);
                v
            },
            pending_artillery: cp.pending_artillery,
            smoke_clouds: cp.smoke_clouds,
            map_pings: cp.map_pings,
            fx_map_pings: Vec::new(),
            pending_map_ping_fx: Vec::new(),
            unit_step_scratch: Vec::with_capacity(cap),
            combat_aim_scratch: Vec::with_capacity(cap),
            prev_pos_scratch: Vec::with_capacity(cap),
            sep_push_x: Vec::with_capacity(cap),
            sep_push_z: Vec::with_capacity(cap),
            last_bldg_alert_tick: [0; MAX_PLAYERS],
            last_unit_alert_tick: [0; MAX_PLAYERS],
            last_map_ping_tick,
            motion_angular_thrash_events: 0,
            motion_stutter_ticks: 0,
            motion_chokepoint_crossings: 0,
        };
        world
            .spatial
            .rebuild(&world.units, &world.buildings, &world.scrap);
        world.update_last_seen_civilian_buildings();
        world.fow.write_to_tile_grid(
            world.local_team_id,
            &mut world.terrain.fow,
            world.terrain.width,
            world.terrain.height,
        );
        world.reset_motion_metrics();
        world
    }

    #[inline]
    pub fn player_state(&self, player_id: u8) -> Option<&PlayerState> {
        self.players.get(player_id as usize)
    }

    #[inline]
    pub fn winner_team(&self) -> Option<u8> {
        match self.match_status {
            MatchStatus::Victory { winning_team } => Some(winning_team),
            _ => None,
        }
    }

    #[inline]
    fn player_team(&self, player_id: u8) -> u8 {
        self.players
            .get(player_id as usize)
            .map_or(0, |p| p.team_id)
    }

    #[inline]
    fn owned_unit_index(&self, player_id: u8, unit_id: u32) -> Option<usize> {
        let ui = self.units.index_of(unit_id)?;
        if (self.units.flags[ui] & UNIT_FLAG_ALIVE) == 0 {
            return None;
        }
        if !self.demo_mode && self.units.owner[ui] != player_id {
            return None;
        }
        Some(ui)
    }

    // -----------------------------------------------------------------------
    // Fixed 20 Hz Simulation Tick
    // -----------------------------------------------------------------------

    /// Advances the simulation by one fixed 20 Hz tick (`SIM_TICK_DT = 0.05 s`).
    pub fn step(&mut self) {
        if self.paused {
            return;
        }
        self.tick = self.tick.wrapping_add(1);
        self.fx.clear();
        self.fx_map_pings.clear();
        if !self.pending_map_ping_fx.is_empty() {
            self.fx_map_pings.append(&mut self.pending_map_ping_fx);
        }
        let now = self.tick;
        self.map_pings
            .retain(|p| now.saturating_sub(p.tick) <= MAP_PING_DURATION_TICKS);

        if self.demo_mode {
            self.step_demo_mode();
        } else {
            self.step_match_mode();
        }
    }

    fn step_match_mode(&mut self) {
        let dt = SIM_TICK_DT;

        // 1. Rebuild spatial hash grid
        self.spatial
            .rebuild(&self.units, &self.buildings, &self.scrap);

        // 2. Refresh unit destinations from active orders & ensure cached flow fields
        self.prepare_order_targets_and_flow_fields();

        // 3. Parallel unit steering, flow-field sampling, separation, and elevation update
        let n = self.units.len();
        if self.unit_step_scratch.len() != n {
            self.unit_step_scratch.resize(n, UnitStepOut::default());
        }
        self.prev_pos_scratch.clear();
        self.prev_pos_scratch.reserve(n);
        for i in 0..n {
            self.prev_pos_scratch
                .push((self.units.pos_x[i], self.units.pos_z[i]));
        }
        compute_match_unit_steps(
            &self.units,
            &self.buildings,
            &self.terrain,
            &self.spatial,
            &self.flow_fields,
            &self.fow,
            self.tick,
            &mut self.unit_step_scratch,
        );

        for i in 0..n {
            let out = self.unit_step_scratch[i];
            let prev_hull = self.units.hull_heading[i];
            let dh = wrap_angle(out.hull_heading - prev_hull);
            if dh.abs() > 1.15 && dh * self.units.prev_heading_delta[i] < -0.5 {
                self.units.heading_flip_ticks[i] = 15;
            } else {
                self.units.heading_flip_ticks[i] =
                    self.units.heading_flip_ticks[i].saturating_sub(1);
            }
            if dh.abs() > 0.08 {
                self.units.prev_heading_delta[i] = dh;
            }

            self.units.pos_x[i] = out.pos_x;
            self.units.pos_y[i] = out.pos_y;
            self.units.pos_z[i] = out.pos_z;
            self.units.vel_x[i] = out.vel_x;
            self.units.vel_z[i] = out.vel_z;
            self.units.hull_heading[i] = out.hull_heading;
            self.units.turret_heading[i] = out.turret_heading;
            self.units.flags[i] = out.flags;
            self.units.wall_bypass_side[i] = out.wall_bypass_side;
            self.units.wall_bypass_ticks[i] = out.wall_bypass_ticks;
            self.units.escape_heading[i] = out.escape_heading;
            self.units.escape_ticks[i] = out.escape_ticks;
            self.units.osc_settle_ticks[i] = out.osc_settle_ticks;
            self.units.weapon_cd[i] = (self.units.weapon_cd[i] - dt).max(0.0);
            self.units.secondary_cd[i] = (self.units.secondary_cd[i] - dt).max(0.0);

            // Smooth suppression hold & decay (1.0 -> 0.0 over 4.5 s after 0.5 s hold)
            if self.units.suppression_hold_sec[i] > 0.0 {
                self.units.suppression_hold_sec[i] =
                    (self.units.suppression_hold_sec[i] - dt).max(0.0);
            } else if self.units.suppression[i] > 0.0 {
                self.units.suppression[i] =
                    (self.units.suppression[i] - SUPPRESSION_DECAY_PER_SEC * dt).max(0.0);
            }
            if self.units.suppression[i] >= SUPPRESSION_FLAG_THRESHOLD {
                self.units.flags[i] |= UNIT_FLAG_SUPPRESSED;
            } else {
                self.units.flags[i] &= !UNIT_FLAG_SUPPRESSED;
            }

            if out.reached_goal
                && matches!(
                    self.units.order_queue[i].front(),
                    Some(UnitOrder::Move { .. } | UnitOrder::FormationSlot { .. })
                )
            {
                let was_formation = matches!(
                    self.units.order_queue[i].front(),
                    Some(UnitOrder::FormationSlot { .. })
                );
                self.units.order_queue[i].pop_front();
                self.units.stuck_ticks[i] = 0;
                self.units.osc_ticks[i] = 0;
                self.units.escape_ticks[i] = 0;
                self.units.osc_settle_ticks[i] = 0;
                self.units.heli_retreat_mode[i] = 0;
                if was_formation {
                    self.units.formation_arrived[i] = 1;
                }
            }
        }

        // 3b. Hard iterative physical separation (4 relaxation passes on ground & air layers)
        self.resolve_iterative_separation(4);
        // 3c. Multi-point footprint clearance relaxation (guarantees 0 water/cliff/forest/building overhangs)
        self.resolve_footprint_clearance();
        // 3c2. Update per-unit stationary timer (`stationary_sec`: resets whenever speed > 0.25 or fortifying;
        //      unfortified ground Infantry unlock Bazookas once stationary_sec >= 3.0 s)
        for i in 0..self.units.len() {
            let fi = self.units.flags[i];
            let spd_sq = self.units.vel_x[i] * self.units.vel_x[i]
                + self.units.vel_z[i] * self.units.vel_z[i];
            if spd_sq > 0.25 * 0.25 || (fi & UNIT_FLAG_FORTIFYING) != 0 {
                self.units.stationary_sec[i] = 0.0;
            } else if (fi & UNIT_FLAG_ALIVE) != 0
                && (fi & UNIT_FLAG_DOCKED) == 0
                && (fi & UNIT_FLAG_MOVING) == 0
            {
                self.units.stationary_sec[i] = (self.units.stationary_sec[i] + dt).min(60.0);
            }
        }
        // 3d. Continuous per-tick motion telemetry (tortuosity, angular thrash > 110° in 0.5s, stutter, bridge crossings)
        self.record_motion_telemetry();

        // 3e. Systematic per-unit anti-vibration reversal & pinch-cancellation detector (runs post-separation
        //     and post-footprint-clearance so steering <-> separation <-> building-pushout fights are caught
        //     within 1-2 ticks and resolved via Smart Pinch Escape or clean zero-jitter settling!).
        for i in 0..self.units.len() {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0
                || (fi
                    & (UNIT_FLAG_GARRISONED
                        | UNIT_FLAG_DOCKED
                        | UNIT_FLAG_FORTIFIED
                        | UNIT_FLAG_FORTIFYING))
                    != 0
            {
                self.units.osc_ticks[i] = 0;
                self.units.prev_disp_x[i] = 0.0;
                self.units.prev_disp_z[i] = 0.0;
                continue;
            }
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            if kind.is_air() {
                continue;
            }
            let front_ord = self.units.order_queue[i].front().copied();
            let active_move = matches!(
                front_ord,
                Some(
                    UnitOrder::Move { .. }
                        | UnitOrder::FormationSlot { .. }
                        | UnitOrder::AttackEntity { .. }
                        | UnitOrder::Build { .. }
                        | UnitOrder::RepairOrAssist { .. }
                        | UnitOrder::CollectScrap { .. }
                        | UnitOrder::Garrison { .. }
                        | UnitOrder::RepairUnit { .. }
                        | UnitOrder::RepairAtBuilding { .. }
                )
            );
            let yielding = self
                .unit_step_scratch
                .get(i)
                .is_some_and(|o| o.yielding_to_ally);
            if !active_move || yielding || (fi & UNIT_FLAG_WORKING) != 0 {
                self.units.osc_ticks[i] = self.units.osc_ticks[i].saturating_sub(1);
                if !active_move {
                    self.units.prev_disp_x[i] = 0.0;
                    self.units.prev_disp_z[i] = 0.0;
                }
                continue;
            }

            let (px0, pz0) = self
                .prev_pos_scratch
                .get(i)
                .copied()
                .unwrap_or((self.units.pos_x[i], self.units.pos_z[i]));
            let adx = self.units.pos_x[i] - px0;
            let adz = self.units.pos_z[i] - pz0;
            let act_len = (adx * adx + adz * adz).sqrt();
            let pdx = self.units.prev_disp_x[i];
            let pdz = self.units.prev_disp_z[i];
            let prev_len = (pdx * pdx + pdz * pdz).sqrt();
            let cmd_vx = self.units.vel_x[i];
            let cmd_vz = self.units.vel_z[i];
            let cmd_step = (cmd_vx * cmd_vx + cmd_vz * cmd_vz).sqrt() * dt;

            let reversed = act_len > 0.015
                && prev_len > 0.015
                && (adx * pdx + adz * pdz) < -0.35 * act_len * prev_len;
            let pinched_back = cmd_step > 0.05
                && (act_len < cmd_step * 0.25 || (adx * cmd_vx + adz * cmd_vz) < -0.005);

            if reversed {
                self.units.osc_ticks[i] = self.units.osc_ticks[i].saturating_add(3).min(30);
            } else if pinched_back {
                self.units.osc_ticks[i] = self.units.osc_ticks[i].saturating_add(2).min(30);
            } else if act_len > 0.03
                && (prev_len <= 0.015 || (adx * pdx + adz * pdz) > 0.40 * act_len * prev_len)
            {
                self.units.osc_ticks[i] = self.units.osc_ticks[i].saturating_sub(1);
            }

            if act_len > 0.01 {
                self.units.prev_disp_x[i] = adx;
                self.units.prev_disp_z[i] = adz;
            }
        }

        // Track movement progress / stuck detection after separation settles
        if self.tick.is_multiple_of(5) {
            for i in 0..self.units.len() {
                let front_ord = self.units.order_queue[i].front().copied();
                let active_move = matches!(
                    front_ord,
                    Some(
                        UnitOrder::Move { .. }
                            | UnitOrder::FormationSlot { .. }
                            | UnitOrder::AttackEntity { .. }
                            | UnitOrder::Build { .. }
                            | UnitOrder::RepairOrAssist { .. }
                            | UnitOrder::CollectScrap { .. }
                            | UnitOrder::Garrison { .. }
                            | UnitOrder::RepairUnit { .. }
                            | UnitOrder::RepairAtBuilding { .. }
                    )
                );
                let min_far_sq = if let Some(UnitOrder::AttackEntity { target_id }) = front_ord {
                    let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                    let stop_r = match kind {
                        UnitKind::Tank => {
                            let my_team = self.units.team[i];
                            let target_vis =
                                self.units.index_of(target_id).is_some_and(|ti| {
                                    self.fow.is_unit_visible_to_team(&self.units, ti, my_team)
                                }) || self.buildings.index_of(target_id).is_some_and(|bi| {
                                    self.fow.is_live_visible(
                                        my_team,
                                        self.buildings.pos_x[bi],
                                        self.buildings.pos_z[bi],
                                    )
                                });
                            if target_vis {
                                52.0_f32
                            } else {
                                27.0_f32
                            }
                        }
                        UnitKind::Helicopter => 14.0_f32,
                        UnitKind::Infantry => {
                            let is_baz_target = self.buildings.index_of(target_id).is_some()
                                || self.units.index_of(target_id).is_some_and(|ti| {
                                    matches!(
                                        UnitKind::from_u8(self.units.kind[ti]),
                                        Some(UnitKind::Tank | UnitKind::Helicopter)
                                    )
                                });
                            if is_baz_target {
                                22.5_f32
                            } else {
                                12.5_f32
                            }
                        }
                        UnitKind::Engineer => 2.5_f32,
                    };
                    (stop_r + 1.5) * (stop_r + 1.5)
                } else if matches!(
                    front_ord,
                    Some(
                        UnitOrder::Build { .. }
                            | UnitOrder::RepairOrAssist { .. }
                            | UnitOrder::CollectScrap { .. }
                            | UnitOrder::Garrison { .. }
                            | UnitOrder::RepairUnit { .. }
                            | UnitOrder::RepairAtBuilding { .. }
                    )
                ) {
                    3.2 * 3.2
                } else {
                    20.25_f32
                };
                // Only AttackEntity stops to fight in range; Move/FormationSlot are fire-while-moving
                // so Tank cannon reload cooldowns must NEVER blind stuck detection (tick-75298 fix!).
                let actively_fighting = matches!(front_ord, Some(UnitOrder::AttackEntity { .. }))
                    && (self.units.weapon_cd[i] > 0.0 || self.units.secondary_cd[i] > 0.0);
                let actively_working = (self.units.flags[i] & UNIT_FLAG_WORKING) != 0;
                let yielding = self
                    .unit_step_scratch
                    .get(i)
                    .is_some_and(|o| o.yielding_to_ally);
                if active_move
                    && !actively_fighting
                    && !actively_working
                    && !yielding
                    && (self.units.flags[i] & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) == 0
                {
                    let dx = self.units.pos_x[i] - self.units.progress_anchor_x[i];
                    let dz = self.units.pos_z[i] - self.units.progress_anchor_z[i];
                    let gx = self.units.target_x[i] - self.units.pos_x[i];
                    let gz = self.units.target_z[i] - self.units.pos_z[i];
                    if dx * dx + dz * dz < 0.09 && gx * gx + gz * gz > min_far_sq {
                        self.units.stuck_ticks[i] = self.units.stuck_ticks[i].saturating_add(5);
                    } else {
                        self.units.stuck_ticks[i] = 0;
                        self.units.progress_anchor_x[i] = self.units.pos_x[i];
                        self.units.progress_anchor_z[i] = self.units.pos_z[i];
                    }
                } else {
                    self.units.stuck_ticks[i] = 0;
                    self.units.progress_anchor_x[i] = self.units.pos_x[i];
                    self.units.progress_anchor_z[i] = self.units.pos_z[i];
                }
            }
        }

        // Refresh spatial hash so mechanics, tank crush, and combat see exact separated positions
        self.spatial
            .rebuild(&self.units, &self.buildings, &self.scrap);

        // 4. Stances, Garrison, Engineer construction/repair/salvage, Helipad reload, Tank crush
        self.step_unit_mechanics(dt);
        resolve_tank_crush(
            &mut self.units,
            &mut self.scrap,
            &self.spatial,
            &mut self.counters,
        );

        // 5. Stealth reveal timers, proximity detection, and parallel per-team FoW
        self.step_stealth_and_fow(dt);

        // 6. Parallel target acquisition -> batched swept-ray & ordnance -> splash & cleanup
        self.step_combat();

        // 6b. Tank internal 4-shell ready-rack refill while not firing (`weapon_cd <= 0.0`)
        for i in 0..self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) != 0
                && self.units.kind[i] == UnitKind::Tank as u8
                && self.units.weapon_cd[i] <= 0.0
                && self.units.ready_rack[i] < TANK_READY_RACK_MAX
            {
                self.units.ready_rack_refill_sec[i] += dt;
                while self.units.ready_rack_refill_sec[i] + 1e-4 >= TANK_READY_RACK_REFILL_SEC
                    && self.units.ready_rack[i] < TANK_READY_RACK_MAX
                {
                    self.units.ready_rack_refill_sec[i] =
                        (self.units.ready_rack_refill_sec[i] - TANK_READY_RACK_REFILL_SEC).max(0.0);
                    self.units.ready_rack[i] += 1;
                }
                if self.units.ready_rack[i] >= TANK_READY_RACK_MAX {
                    self.units.ready_rack_refill_sec[i] = 0.0;
                }
            }
        }

        // 7. Economy, production queues, Engineer auto-respawn, victory check
        self.step_economy_production_victory(dt);

        // Keep spatial hash strictly in sync after unit/building deaths and new spawns
        self.spatial
            .rebuild(&self.units, &self.buildings, &self.scrap);
    }
}

// ---------------------------------------------------------------------------
// Parallel Unit Steering (Match Mode)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn compute_match_unit_steps(
    units: &UnitStore,
    buildings: &BuildingStore,
    terrain: &TerrainGrid,
    spatial: &SpatialHash,
    flow_fields: &FlowFieldCache,
    fow: &FowSystem,
    tick: u32,
    out_slice: &mut [UnitStepOut],
) {
    #[cfg(feature = "parallel")]
    {
        out_slice.par_iter_mut().enumerate().for_each(|(i, out)| {
            *out = step_single_match_unit(
                i,
                units,
                buildings,
                terrain,
                spatial,
                flow_fields,
                fow,
                tick,
            );
        });
    }

    #[cfg(not(feature = "parallel"))]
    {
        for (i, out) in out_slice.iter_mut().enumerate() {
            *out = step_single_match_unit(
                i,
                units,
                buildings,
                terrain,
                spatial,
                flow_fields,
                fow,
                tick,
            );
        }
    }
}
