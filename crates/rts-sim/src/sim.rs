//! Fixed 20 Hz simulation tick pipeline (`World`) for Ochre Alert.
//!
//! Supports both:
//! - Full playable matches (`World::new_match`) up to 32 players / 8 teams with
//!   spatial hashing, multi-layer LRU flow fields, parallel per-team FoW, two-tier
//!   ballistics with full friendly fire, fortify, stealth, tank crush, civilian
//!   garrison collapse, manual Helipad reloads, cooperative Engineers, and auto-respawn.
//! - Phase 0 stress-test demo mode (`World::new_phase0_demo`) with 2,000 autonomous units.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};

#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::abi::{
    CommandType, SimCommand, CMD_FLAG_ADDITIVE, CMD_FLAG_FORMATION, CMD_FLAG_SHIFT_QUEUE,
    CMD_FLAG_SUBTRACTIVE,
};
use crate::checkpoint::WorldCheckpoint;
use crate::combat::{
    acquire_and_plan_fire_detailed, cleanup_destroyed_entities, execute_fire_actions,
    resolve_tank_crush, step_ordnance_and_splash, FireAction, PlannedCombat,
};
use crate::demo::generate_phase0_demo;
use crate::fow::FowSystem;
use crate::map_features::MapFeatures;
use crate::pathfind::{FlowFieldCache, NavLayer};
use crate::soa::{
    BuildingStore, ProjectileSpawn, ProjectileStore, ScrapStore, UnitSpawn, UnitStore,
};
use crate::spatial::SpatialHash;
use crate::terrain::{
    generate_procedural_map_with_features, MapMetadata, TerrainGrid, FOOTPRINT_OFFSETS_8,
    SAME_TEAM_BUILDING_KEEPOUT_TILES,
};
use crate::types::{
    engineer_building_repair_mult, is_pos_in_smoke, oil_derrick_income_per_player, turn_toward,
    wrap_angle, ActiveMapPing, ArtilleryFlareEvent, BuildingKind, CreditPopupEvent, FowState,
    MapPingFxEvent, MapPingKind, MatchConfig, MatchStatus, MechanicsCounters,
    PendingArtilleryStrike, PlayerCommand, PlayerState, ProjectileKind, Rng, SmokeCloud,
    TacticalAlertEvent, TerrainCell, UnitKind, UnitOrder, WorldFxQueue,
    ALERT_KIND_BUILDING_UNDER_ATTACK, ALERT_KIND_DERRICK_CAPTURED, ALERT_KIND_ENGINEER_RESPAWNED,
    ALERT_KIND_UNIT_UNDER_ATTACK, ARTILLERY_COOLDOWN_SEC, ARTILLERY_CORE_DAMAGE, ARTILLERY_COST,
    ARTILLERY_FLIGHT_SEC, ARTILLERY_SHELL_COUNT, ARTILLERY_SHELL_INTERVAL_TICKS,
    ARTILLERY_SHROUD_SCATTER_RADIUS, ARTILLERY_SPLASH_RADIUS, ARTILLERY_VISIBLE_SCATTER_RADIUS,
    ARTILLERY_WARNING_SEC, BLDG_FLAG_ALIVE, BLDG_FLAG_CAPTURING, BLDG_FLAG_PRODUCING,
    BLDG_FLAG_RELOADING_HELI, BLDG_FLAG_REPAIRING_UNIT, BLDG_FLAG_RUINED, BLDG_FLAG_SELECTED,
    BLDG_FLAG_UNDER_CONSTRUCTION, BUILD_CANCEL_REFUND_RATIO, CREDIT_SOURCE_DERRICK_BOUNTY,
    CREDIT_SOURCE_SCRAP, DEFAULT_DEMO_UNITS, ENGINEER_AUTO_REPAIR_RADIUS,
    ENGINEER_BUILDING_REPAIR_HP_PER_SEC, ENGINEER_FALLBACK_RESPAWN_COOLDOWN_SEC,
    ENGINEER_GARRISON_REPAIR_HP_CAP_RATIO, ENGINEER_RESPAWN_COOLDOWN_SEC, ENGINEER_SALVAGE_SEC,
    ENGINEER_TANK_REPAIR_HP_CAP_RATIO, ENGINEER_TANK_REPAIR_HP_PER_SEC, FACTORY_REPAIR_HP_PER_SEC,
    FORTIFY_DIG_IN_SEC, FORTIFY_PACK_UP_SEC, HELIPAD_RELOAD_SEC, HELIPAD_REPAIR_HP_PER_SEC,
    HELI_HOVER_ALTITUDE, HELI_MAX_ROCKETS, INFANTRY_REGEN_DELAY_SEC, INFANTRY_REGEN_HP_PER_SEC,
    INFANTRY_REGEN_MAX_HP_RATIO, MAP_PING_DURATION_TICKS, MAP_PING_MAX_PER_TEAM,
    MAP_PING_RATE_LIMIT_TICKS, MAX_PLAYERS, MAX_TEAMS, NEUTRAL_ID, OIL_DERRICK_CAPTURE_BOUNTY,
    OIL_DERRICK_CAPTURE_DECAY_PER_SEC, OIL_DERRICK_CAPTURE_HOLD_TICKS, OIL_DERRICK_CAPTURE_SEC,
    PROJ_FLAG_IMPACTED, REPAIR_BROKE_CREDITS_THRESHOLD, REPAIR_BROKE_SPEED_MULT, REPAIR_COST_RATIO,
    SCRAP_FLAG_ACTIVE, SCRAP_FLAG_SALVAGING, SIM_TICK_DT, SIM_TICK_HZ, SMOKE_CLOSE_VISION_RADIUS,
    SMOKE_CLOUD_RADIUS, SMOKE_COOLDOWN_SEC, SMOKE_COST, SMOKE_IMPACT_DELAY_SEC, SMOKE_SHELL_COUNT,
    STEALTH_DETECT_RADIUS, SUPPRESSION_DECAY_PER_SEC, SUPPRESSION_FLAG_THRESHOLD,
    SUPPRESSION_MOVE_SLOW_MAX, TANK_READY_RACK_MAX, TANK_READY_RACK_REFILL_SEC, UNIT_FLAG_ALIVE,
    UNIT_FLAG_AUTO_REPAIR, UNIT_FLAG_AUTO_SCRAP, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED,
    UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_HOLD_FIRE, UNIT_FLAG_LOF_BLOCKED,
    UNIT_FLAG_LOW_AMMO, UNIT_FLAG_MOVING, UNIT_FLAG_REVEALED, UNIT_FLAG_SELECTED,
    UNIT_FLAG_SHOOTING, UNIT_FLAG_STEALTH, UNIT_FLAG_SUPPRESSED, UNIT_FLAG_WORKING,
};

/// Quantitative pathing, steering, footprint legality, and continuous motion diagnostics for automated playtesting.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PathingTelemetry {
    pub tick: u32,
    pub unit_count: usize,
    pub moving_count: usize,
    pub stuck_moving_count: usize,
    pub heading_jitter_count: usize,
    pub ground_overlap_pairs: usize,
    pub severe_ground_overlap_pairs: usize,
    pub air_overlap_pairs: usize,
    pub severe_air_overlap_pairs: usize,
    pub worst_overlap_ratio: f32,
    pub min_neighbor_dist: f32,
    pub illegal_terrain_count: usize,
    pub building_overlap_count: usize,
    pub avg_arrival_spread: f32,
    /// Ground units whose 8-point perimeter radius touches impassable terrain (Water/Cliff/Forest for Tanks).
    pub footprint_terrain_violations: u32,
    /// Ground units whose 8-point perimeter radius overlaps a building footprint/AABB.
    pub footprint_building_violations: u32,
    /// Mean path tortuosity (`arc_length / net_displacement`) across active movers since last reset (`1.0` = straight).
    pub avg_path_tortuosity: f32,
    /// Count of hull heading reversals `> 110°` within `0.5 s` since last `reset_motion_metrics()`.
    pub angular_thrash_events: u32,
    /// Count of mid-transit unit-ticks where an active mover dropped to near-zero speed since last reset.
    pub stutter_ticks: u32,
    /// Count of ground units completing full river/bridge crossings since last `reset_motion_metrics()`.
    pub chokepoint_crossings: u32,
}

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

/// Sticky last-seen state of a Civilian Building stored per team for Fog-of-War memory (#27).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastSeenCivState {
    pub team: u8,
    pub owner: u8,
    pub garrison_count: u8,
    pub ruined: bool,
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

/// Whether a unit must pack up its fortification to carry out `order`.
#[inline]
fn order_requires_unfortified(order: &UnitOrder) -> bool {
    matches!(
        order,
        UnitOrder::Move { .. } | UnitOrder::FormationSlot { .. } | UnitOrder::Garrison { .. }
    )
}

/// HP a unit may be short of its maximum and still count as fully repaired. Every docking check
/// shares this: if they differ, a unit can be evicted from its bay before its repair completes.
const FULL_HP_TOLERANCE: f32 = 0.05;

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

    /// Resets the continuous per-tick motion telemetry window (`avg_path_tortuosity`,
    /// `angular_thrash_events`, `stutter_ticks`, `chokepoint_crossings`).
    pub fn reset_motion_metrics(&mut self) {
        self.motion_angular_thrash_events = 0;
        self.motion_stutter_ticks = 0;
        self.motion_chokepoint_crossings = 0;
        let n = self.units.len();
        for i in 0..n {
            let px = self.units.pos_x[i];
            let pz = self.units.pos_z[i];
            self.units.motion_start_x[i] = px;
            self.units.motion_start_z[i] = pz;
            self.units.motion_arc_len[i] = 0.0;
            self.units.heading_hist_len[i] = 0;
            self.units.heading_hist_head[i] = 0;
            let on_br = self.terrain.is_on_bridge_deck(px, pz)
                || self.terrain.cell_at_world(px, pz) == TerrainCell::Bridge;
            self.units.on_bridge[i] = u8::from(on_br);
            self.units.bridge_entry_x[i] = px;
            self.units.bridge_entry_z[i] = pz;
        }
    }

    /// Rebuilds spatial hash and refreshes per-team FoW immediately (used by scenarios & checkpoints).
    pub fn refresh_spatial_and_fow(&mut self) {
        self.spatial
            .rebuild(&self.units, &self.buildings, &self.scrap);
        self.fow.update_with_smoke(
            &self.terrain,
            &self.units,
            &self.buildings,
            &self.smoke_clouds,
        );
        self.update_last_seen_civilian_buildings();
        self.fow.write_to_tile_grid(
            self.local_team_id,
            &mut self.terrain.fow,
            self.terrain.width,
            self.terrain.height,
        );
    }

    /// Returns a slice of all currently active battlefield smoke clouds (for `rts-server` & ABI snapshots).
    #[inline]
    pub fn active_smoke_clouds(&self) -> &[SmokeCloud] {
        &self.smoke_clouds
    }

    /// Computes quantitative pathing, overlap/bunching, jitter, and terrain compliance metrics.
    pub fn compute_pathing_telemetry(&self) -> PathingTelemetry {
        let n = self.units.len();
        let mut tel = PathingTelemetry {
            tick: self.tick,
            unit_count: 0,
            worst_overlap_ratio: 1.0,
            min_neighbor_dist: f32::MAX,
            ..Default::default()
        };

        let mut nearest_sum = 0.0_f32;
        let mut nearest_cnt = 0usize;

        for i in 0..n {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0 || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            tel.unit_count += 1;

            let kind_i = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            let xi = self.units.pos_x[i];
            let zi = self.units.pos_z[i];
            let ri = kind_i.radius();

            if (fi & UNIT_FLAG_MOVING) != 0 {
                tel.moving_count += 1;
            }
            if self.units.stuck_ticks.get(i).copied().unwrap_or(0) >= 15 {
                tel.stuck_moving_count += 1;
            }
            if self.units.heading_flip_ticks.get(i).copied().unwrap_or(0) > 0 {
                tel.heading_jitter_count += 1;
            }

            if !kind_i.is_air() {
                if !self.terrain.is_terrain_passable(kind_i, xi, zi) {
                    tel.illegal_terrain_count += 1;
                }
                let ix = (xi.floor() as i32).clamp(0, self.terrain.width as i32 - 1) as u32;
                let iz = (zi.floor() as i32).clamp(0, self.terrain.height as i32 - 1) as u32;
                if self.terrain.building_at(ix, iz) != 0 {
                    tel.building_overlap_count += 1;
                }
                if let Some(layer) = NavLayer::for_unit(kind_i) {
                    if !self
                        .terrain
                        .is_footprint_terrain_passable(xi, zi, ri, layer)
                    {
                        tel.footprint_terrain_violations += 1;
                    }
                }
                if !self.terrain.is_footprint_building_clear(xi, zi, ri)
                    || has_footprint_building_aabb_violation(
                        &self.buildings,
                        &self.spatial,
                        xi,
                        zi,
                        ri,
                    )
                {
                    tel.footprint_building_violations += 1;
                }
            }

            let mut best_d = f32::MAX;
            let mut visit = |j: usize| {
                if j == i || j >= n {
                    return;
                }
                let fj = self.units.flags[j];
                if (fj & UNIT_FLAG_ALIVE) == 0
                    || (fj & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                {
                    return;
                }
                let kind_j = UnitKind::from_u8(self.units.kind[j]).unwrap_or(UnitKind::Infantry);
                let d = ((self.units.pos_x[j] - xi).powi(2) + (self.units.pos_z[j] - zi).powi(2))
                    .sqrt();
                if d < best_d {
                    best_d = d;
                }
                if j > i {
                    // Ignore intentional tank-crush contact vs unfortified enemy infantry/engineer
                    let crush_pair = !kind_i.is_air()
                        && self.units.team[i] != self.units.team[j]
                        && ((kind_i == UnitKind::Tank
                            && matches!(kind_j, UnitKind::Infantry | UnitKind::Engineer)
                            && (fj & UNIT_FLAG_FORTIFIED) == 0)
                            || (kind_j == UnitKind::Tank
                                && matches!(kind_i, UnitKind::Infantry | UnitKind::Engineer)
                                && (fi & UNIT_FLAG_FORTIFIED) == 0));
                    if crush_pair {
                        return;
                    }
                    let min_sep = ri + kind_j.radius();
                    let ratio = d / min_sep.max(0.1);
                    if ratio < tel.worst_overlap_ratio {
                        tel.worst_overlap_ratio = ratio;
                    }
                    if d < tel.min_neighbor_dist {
                        tel.min_neighbor_dist = d;
                    }
                    if kind_i.is_air() {
                        if ratio < 0.80 {
                            tel.air_overlap_pairs += 1;
                        }
                        if ratio < 0.55 {
                            tel.severe_air_overlap_pairs += 1;
                        }
                    } else {
                        if ratio < 0.80 {
                            tel.ground_overlap_pairs += 1;
                        }
                        if ratio < 0.55 {
                            tel.severe_ground_overlap_pairs += 1;
                        }
                    }
                }
            };

            if kind_i.is_air() {
                self.spatial.for_each_air_unit(xi, zi, 12.0, &mut visit);
            } else {
                self.spatial.for_each_ground_unit(xi, zi, 12.0, &mut visit);
            }

            if best_d < f32::MAX {
                nearest_sum += best_d;
                nearest_cnt += 1;
            }
        }

        if tel.min_neighbor_dist == f32::MAX {
            tel.min_neighbor_dist = 0.0;
        }
        tel.avg_arrival_spread = if nearest_cnt > 0 {
            nearest_sum / (nearest_cnt as f32)
        } else {
            0.0
        };

        // Continuous motion telemetry over active window since last `reset_motion_metrics()`
        let mut tort_sum = 0.0_f32;
        let mut tort_cnt = 0usize;
        for i in 0..n {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0 || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let arc = self.units.motion_arc_len.get(i).copied().unwrap_or(0.0);
            if arc >= 2.0 {
                let dx = self.units.pos_x[i] - self.units.motion_start_x[i];
                let dz = self.units.pos_z[i] - self.units.motion_start_z[i];
                let net = (dx * dx + dz * dz).sqrt();
                let ratio = (arc / net.max(0.5)).clamp(1.0, 10.0);
                tort_sum += ratio;
                tort_cnt += 1;
            }
        }
        tel.avg_path_tortuosity = if tort_cnt > 0 {
            tort_sum / (tort_cnt as f32)
        } else {
            1.0
        };
        tel.angular_thrash_events = self.motion_angular_thrash_events;
        tel.stutter_ticks = self.motion_stutter_ticks;
        tel.chokepoint_crossings = self.motion_chokepoint_crossings;
        tel
    }

    // -----------------------------------------------------------------------
    // Public Query API (for `rts-server`, `rts-ai`, `rts-soak`, `rts-wasm`)
    // -----------------------------------------------------------------------

    #[inline]
    pub fn team_fow_grid(&self, team: u8) -> Option<&[u8]> {
        self.fow.team_grid(team)
    }

    #[inline]
    pub fn fow_grid_dims(&self) -> (usize, usize) {
        (self.fow.fow_w, self.fow.fow_h)
    }

    #[inline]
    pub fn is_unit_visible_to_team(&self, unit_idx: usize, viewer_team: u8) -> bool {
        let flags = self.units.flags[unit_idx];
        if (flags & UNIT_FLAG_ALIVE) == 0 {
            return false;
        }
        if self.units.team[unit_idx] == viewer_team
            || viewer_team == NEUTRAL_ID
            || self.fow.omniscient_override
        {
            return true;
        }
        if (flags & UNIT_FLAG_DOCKED) != 0 {
            return false;
        }
        if !self.smoke_clouds.is_empty() {
            let ux = self.units.pos_x[unit_idx];
            let uz = self.units.pos_z[unit_idx];
            if is_pos_in_smoke(&self.smoke_clouds, ux, uz) {
                let close_r = SMOKE_CLOSE_VISION_RADIUS;
                let close_r_sq = close_r * close_r;
                let mut has_close_observer = false;
                self.spatial
                    .for_each_ground_unit(ux, uz, close_r + 0.5, |oi| {
                        if has_close_observer
                            || self.units.team[oi] != viewer_team
                            || (self.units.flags[oi] & UNIT_FLAG_ALIVE) == 0
                            || (self.units.flags[oi] & UNIT_FLAG_DOCKED) != 0
                        {
                            return;
                        }
                        let dx = self.units.pos_x[oi] - ux;
                        let dz = self.units.pos_z[oi] - uz;
                        if dx * dx + dz * dz <= close_r_sq {
                            has_close_observer = true;
                        }
                    });
                if !has_close_observer {
                    self.spatial.for_each_air_unit(ux, uz, close_r + 0.5, |oi| {
                        if has_close_observer
                            || self.units.team[oi] != viewer_team
                            || (self.units.flags[oi] & UNIT_FLAG_ALIVE) == 0
                            || (self.units.flags[oi] & UNIT_FLAG_DOCKED) != 0
                        {
                            return;
                        }
                        let dx = self.units.pos_x[oi] - ux;
                        let dz = self.units.pos_z[oi] - uz;
                        if dx * dx + dz * dz <= close_r_sq {
                            has_close_observer = true;
                        }
                    });
                }
                if !has_close_observer {
                    self.spatial.for_each_building(ux, uz, close_r + 3.0, |bi| {
                        if has_close_observer
                            || self.buildings.team[bi] != viewer_team
                            || (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                        {
                            return;
                        }
                        let dx = self.buildings.pos_x[bi] - ux;
                        let dz = self.buildings.pos_z[bi] - uz;
                        if dx * dx + dz * dz <= close_r_sq {
                            has_close_observer = true;
                        }
                    });
                }
                if !has_close_observer {
                    return false;
                }
                let stealthed = (flags & (UNIT_FLAG_STEALTH | UNIT_FLAG_GARRISONED)) != 0;
                return !(stealthed && (flags & UNIT_FLAG_REVEALED) == 0);
            }
        }
        self.fow
            .is_unit_visible_to_team(&self.units, unit_idx, viewer_team)
    }

    #[inline]
    pub fn is_scrap_visible_to_team(&self, scrap_idx: usize, viewer_team: u8) -> bool {
        self.fow
            .is_scrap_visible_to_team(&self.scrap, scrap_idx, viewer_team)
    }

    #[inline]
    pub fn is_building_visible_to_team(&self, bldg_idx: usize, viewer_team: u8) -> bool {
        self.fow
            .is_building_visible_to_team(&self.buildings, bldg_idx, viewer_team)
    }

    /// Returns the occupant `(team_id, owner_id)` for a garrisoned civilian building, if any.
    #[inline]
    pub fn building_garrison_occupant(&self, bldg_idx: usize) -> Option<(u8, u8)> {
        let occupants = self.buildings.garrison_units.get(bldg_idx)?;
        for &uid in occupants {
            if let Some(ui) = self.units.index_of(uid) {
                return Some((self.units.team[ui], self.units.owner[ui]));
            }
        }
        None
    }

    /// Returns the maximum repairable HP cap for building `bldg_idx` when repaired by `team`,
    /// or `None` if `team` cannot repair this building (dead, enemy, Oil Derrick, ruined, or
    /// un-garrisoned / enemy-garrisoned Civilian Building).
    #[inline]
    pub fn building_repair_cap_for_team(&self, bldg_idx: usize, team: u8) -> Option<f32> {
        if bldg_idx >= self.buildings.len()
            || (self.buildings.flags[bldg_idx] & BLDG_FLAG_ALIVE) == 0
        {
            return None;
        }
        let bkind = BuildingKind::from_u8(self.buildings.kind[bldg_idx])?;
        if bkind.is_oil_derrick() {
            return None;
        }
        if bkind.is_civilian() {
            if (self.buildings.flags[bldg_idx] & BLDG_FLAG_RUINED) != 0 {
                return None;
            }
            let (occ_team, _) = self.building_garrison_occupant(bldg_idx)?;
            if occ_team == team {
                Some(self.buildings.max_hp[bldg_idx] * ENGINEER_GARRISON_REPAIR_HP_CAP_RATIO)
            } else {
                None
            }
        } else if self.buildings.team[bldg_idx] == team {
            Some(self.buildings.max_hp[bldg_idx])
        } else {
            None
        }
    }

    /// Checks whether `team` can legally place `kind` centered at world `(cx, cz)`, enforcing:
    /// 1. Open buildable terrain (`river_sdf >= 0.75`, `building_occ == 0`)
    /// 2. `4`-tile forest clearance (no `TerrainCell::Forest` within 4 tiles Chebyshev of any footprint cell)
    /// 3. Non-overlap against all alive buildings
    /// 4. `6`-tile edge-to-edge keep-out gap against all alive same-team production buildings (`Barracks`/`Factory`/`Helipad`).
    pub fn can_place_building_at_for_team(
        &self,
        kind: BuildingKind,
        cx: f32,
        cz: f32,
        team: u8,
    ) -> bool {
        if !self
            .terrain
            .can_place_building_with_forest_clearance_at(kind, cx, cz)
        {
            return false;
        }
        let (fp_x, fp_z) = kind.footprint();
        let hx_a = (fp_x as f32) * 0.5;
        let hz_a = (fp_z as f32) * 0.5;
        let enforce_team_keepout = team != NEUTRAL_ID && kind.is_production();

        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            let hx_b = (self.buildings.footprint_x[bi] as f32) * 0.5;
            let hz_b = (self.buildings.footprint_z[bi] as f32) * 0.5;
            let gap_x = (cx - self.buildings.pos_x[bi]).abs() - (hx_a + hx_b);
            let gap_z = (cz - self.buildings.pos_z[bi]).abs() - (hz_a + hz_b);
            let edge_gap = gap_x.max(gap_z);

            if edge_gap < -0.01 {
                return false;
            }
            if enforce_team_keepout && self.buildings.team[bi] == team {
                let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                    .unwrap_or(BuildingKind::Barracks);
                if bkind.is_production() && edge_gap < SAME_TEAM_BUILDING_KEEPOUT_TILES - 1e-4 {
                    return false;
                }
            }
        }
        true
    }

    /// Integer-grid building placement helper enforcing `4`-tile forest clearance and `6`-tile
    /// same-team building keep-out (shared by sim, AI bots, and `SimBridge::can_place_building`).
    #[inline]
    pub fn can_place_building_for_team(
        &self,
        gx: i32,
        gz: i32,
        kind: BuildingKind,
        team: u8,
    ) -> bool {
        self.can_place_building_at_for_team(kind, gx as f32, gz as f32, team)
    }

    /// Returns the sticky last-seen Civilian Building state for `viewer_team` and `building_id` (#27).
    #[inline]
    pub fn last_seen_civ_state(
        &self,
        viewer_team: u8,
        building_id: u32,
    ) -> Option<LastSeenCivState> {
        self.last_seen_civ
            .get(viewer_team as usize)
            .and_then(|map| map.get(&building_id).copied())
    }

    /// Updates each team's sticky last-seen Civilian Building memory whenever a Civilian Building
    /// lies inside that team's live Visible (non-FoW) vision (#27).
    pub fn update_last_seen_civilian_buildings(&mut self) {
        let teams_n = (self.team_count as usize).clamp(1, MAX_TEAMS);
        if self.last_seen_civ.len() < teams_n {
            self.last_seen_civ.resize_with(teams_n, HashMap::new);
        }
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            let bkind =
                BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
            if !bkind.is_civilian() {
                continue;
            }
            let bid = self.buildings.ids[bi];
            let bx = self.buildings.pos_x[bi];
            let bz = self.buildings.pos_z[bi];
            let garr_count = self.buildings.garrison_count[bi];
            let ruined = (self.buildings.flags[bi] & BLDG_FLAG_RUINED) != 0;
            let (occ_team, occ_owner) = if garr_count > 0 {
                self.building_garrison_occupant(bi)
                    .unwrap_or((self.buildings.team[bi], self.buildings.owner[bi]))
            } else {
                (NEUTRAL_ID, NEUTRAL_ID)
            };
            let live_state = LastSeenCivState {
                team: occ_team,
                owner: occ_owner,
                garrison_count: garr_count,
                ruined,
            };
            for (t_idx, team_map) in self.last_seen_civ.iter_mut().enumerate().take(teams_n) {
                let team_id = t_idx as u8;
                if occ_team == team_id || self.fow.is_live_visible(team_id, bx, bz) {
                    team_map.insert(bid, live_state);
                }
            }
        }
    }

    /// Exports every selected local-player unit's full queued order chain as JSON (#9):
    /// `Array<{ unit_id: number, x: number, z: number, waypoints: Array<{ kind: string, x: number, z: number }> }>`.
    pub fn selected_order_chains_json(&self, player_id: u8) -> String {
        #[derive(Serialize)]
        struct Waypoint {
            kind: &'static str,
            x: f32,
            z: f32,
        }
        #[derive(Serialize)]
        struct Chain {
            unit_id: u32,
            x: f32,
            z: f32,
            waypoints: Vec<Waypoint>,
        }

        let viewer_team = if self.demo_mode {
            NEUTRAL_ID
        } else {
            self.player_team(player_id)
        };
        let mut chains: Vec<Chain> = Vec::new();
        for i in 0..self.units.len() {
            let flags = self.units.flags[i];
            if (flags & UNIT_FLAG_ALIVE) == 0
                || (flags & UNIT_FLAG_SELECTED) == 0
                || (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            if !self.demo_mode && self.units.owner[i] != player_id {
                continue;
            }
            if self.units.order_queue[i].is_empty() {
                continue;
            }
            let ux = self.units.pos_x[i];
            let uz = self.units.pos_z[i];
            let mut prev_x = ux;
            let mut prev_z = uz;
            let mut waypoints: Vec<Waypoint> = Vec::with_capacity(self.units.order_queue[i].len());
            for &ord in &self.units.order_queue[i] {
                let resolved: Option<(&'static str, f32, f32)> = match ord {
                    UnitOrder::Move { x, z } => Some(("move", x, z)),
                    UnitOrder::FormationSlot { x, z, .. } => Some(("formation", x, z)),
                    UnitOrder::AttackEntity { target_id } => {
                        if let Some(ti) = self.units.index_of(target_id) {
                            if (self.units.flags[ti] & UNIT_FLAG_ALIVE) != 0
                                && (self.demo_mode || self.is_unit_visible_to_team(ti, viewer_team))
                            {
                                Some(("attack", self.units.pos_x[ti], self.units.pos_z[ti]))
                            } else {
                                None
                            }
                        } else if let Some(bi) = self.buildings.index_of(target_id) {
                            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0 {
                                Some(("attack", self.buildings.pos_x[bi], self.buildings.pos_z[bi]))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                    UnitOrder::Fortify { enable } => {
                        Some((if enable { "fortify" } else { "unfortify" }, prev_x, prev_z))
                    }
                    UnitOrder::Garrison { building_id } => self
                        .buildings
                        .index_of(building_id)
                        .filter(|&bi| (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0)
                        .map(|bi| {
                            (
                                "garrison",
                                self.buildings.pos_x[bi],
                                self.buildings.pos_z[bi],
                            )
                        }),
                    UnitOrder::Build { x, z, .. } => Some(("build", x, z)),
                    UnitOrder::RepairOrAssist { building_id } => self
                        .buildings
                        .index_of(building_id)
                        .filter(|&bi| (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0)
                        .map(|bi| ("repair", self.buildings.pos_x[bi], self.buildings.pos_z[bi])),
                    UnitOrder::RepairUnit { unit_id } => self
                        .units
                        .index_of(unit_id)
                        .filter(|&ti| (self.units.flags[ti] & UNIT_FLAG_ALIVE) != 0)
                        .map(|ti| ("repair_unit", self.units.pos_x[ti], self.units.pos_z[ti])),
                    UnitOrder::CollectScrap { scrap_id } => self
                        .scrap
                        .index_of(scrap_id)
                        .filter(|&si| (self.scrap.flags[si] & SCRAP_FLAG_ACTIVE) != 0)
                        .map(|si| ("scrap", self.scrap.pos_x[si], self.scrap.pos_z[si])),
                    UnitOrder::AreaCollectScrap {
                        center_x, center_z, ..
                    } => Some(("scrap", center_x, center_z)),
                    UnitOrder::HelipadReload { helipad_id } => self
                        .buildings
                        .index_of(helipad_id)
                        .filter(|&bi| (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0)
                        .map(|bi| ("reload", self.buildings.pos_x[bi], self.buildings.pos_z[bi])),
                    UnitOrder::RepairAtBuilding { building_id } => self
                        .buildings
                        .index_of(building_id)
                        .filter(|&bi| (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0)
                        .map(|bi| {
                            (
                                "repair_at_building",
                                self.buildings.pos_x[bi],
                                self.buildings.pos_z[bi],
                            )
                        }),
                };
                if let Some((kind, wx, wz)) = resolved {
                    prev_x = wx;
                    prev_z = wz;
                    waypoints.push(Waypoint { kind, x: wx, z: wz });
                }
            }
            if !waypoints.is_empty() {
                chains.push(Chain {
                    unit_id: self.units.ids[i],
                    x: ux,
                    z: uz,
                    waypoints,
                });
            }
        }
        serde_json::to_string(&chains).unwrap_or_else(|_| "[]".to_string())
    }

    #[inline]
    pub fn player_state(&self, player_id: u8) -> Option<&PlayerState> {
        self.players.get(player_id as usize)
    }

    /// Weighted supply currently used by live units owned by `player_id` (Engineer=1, Infantry=1, Tank=3, Heli=4).
    pub fn player_live_supply(&self, player_id: u8) -> u32 {
        let mut total = 0u32;
        for i in 0..self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) != 0 && self.units.owner[i] == player_id {
                let k = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                total += k.supply_cost();
            }
        }
        total
    }

    /// Weighted supply currently reserved by queued production items owned by `player_id`.
    pub fn player_queued_supply(&self, player_id: u8) -> u32 {
        let mut total = 0u32;
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                && self.buildings.owner[bi] == player_id
            {
                for &k in &self.buildings.queue[bi].items {
                    total += k.supply_cost();
                }
            }
        }
        total
    }

    /// Total weighted supply used by `player_id` (live units + queued production).
    #[inline]
    pub fn player_supply_used(&self, player_id: u8) -> u32 {
        self.player_live_supply(player_id) + self.player_queued_supply(player_id)
    }

    /// Weighted supply cap for `player_id`.
    #[inline]
    pub fn player_unit_cap(&self, player_id: u8) -> u32 {
        self.players
            .get(player_id as usize)
            .map_or(0, |p| p.unit_cap as u32)
    }

    /// Synchronizes every player's `PlayerState::unit_count` with exact live + queued weighted supply.
    pub fn sync_player_supply_counts(&mut self) {
        let p_len = self.players.len();
        if p_len == 0 {
            return;
        }
        let mut totals = vec![0u32; p_len];
        for i in 0..self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) != 0 {
                let o = self.units.owner[i] as usize;
                if o < p_len {
                    let k = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                    totals[o] += k.supply_cost();
                }
            }
        }
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0 {
                let o = self.buildings.owner[bi] as usize;
                if o < p_len {
                    for &k in &self.buildings.queue[bi].items {
                        totals[o] += k.supply_cost();
                    }
                }
            }
        }
        for (pid, &s) in totals.iter().enumerate() {
            self.players[pid].unit_count = s.min(u16::MAX as u32) as u16;
        }
    }

    #[inline]
    pub fn winner_team(&self) -> Option<u8> {
        match self.match_status {
            MatchStatus::Victory { winning_team } => Some(winning_team),
            _ => None,
        }
    }

    /// Finds the nearest world position where `kind`'s full 8-point footprint (`radius + margin`)
    /// clears both terrain and exact alive building AABBs.
    fn find_footprint_clear_pos(
        &self,
        kind: UnitKind,
        x: f32,
        z: f32,
        margin: f32,
        max_radius: i32,
    ) -> (f32, f32) {
        let min_b = (2.0 + kind.radius() + margin).min(6.0);
        let cx = x.clamp(min_b, self.terrain.width as f32 - min_b);
        let cz = z.clamp(min_b, self.terrain.height as f32 - min_b);
        if kind.is_air() {
            return (cx, cz);
        }
        let check_r = kind.radius() + margin;
        if self
            .terrain
            .is_unit_footprint_passable(kind, cx, cz, margin)
            && is_clear_of_building_aabbs_scan(&self.buildings, cx, cz, check_r)
        {
            return (cx, cz);
        }
        let base_x = cx.floor() as i32;
        let base_z = cz.floor() as i32;
        for r in 1..=max_radius {
            let mut best: Option<(f32, f32, f32)> = None;
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    let tx = (base_x + dx) as f32 + 0.5;
                    let tz = (base_z + dz) as f32 + 0.5;
                    if self
                        .terrain
                        .is_unit_footprint_passable(kind, tx, tz, margin)
                        && is_clear_of_building_aabbs_scan(&self.buildings, tx, tz, check_r)
                    {
                        let d_sq = (tx - cx).powi(2) + (tz - cz).powi(2);
                        if best.is_none_or(|b| d_sq < b.0) {
                            best = Some((d_sq, tx, tz));
                        }
                    }
                }
            }
            if let Some((_, bx, bz)) = best {
                return (bx, bz);
            }
        }
        self.terrain
            .find_nearest_footprint_passable(kind, cx, cz, margin, max_radius)
    }

    /// Finds a passable tile near `(x, z)` clear of existing same-layer units so newly spawned
    /// or respawned units never stack onto allies at busy Barracks/Factory egresses.
    fn find_clear_unit_spawn(&self, kind: UnitKind, team: u8, x: f32, z: f32) -> (f32, f32) {
        let min_b = 2.5_f32;
        let max_x = self.terrain.width as f32 - 2.5;
        let max_z = self.terrain.height as f32 - 2.5;
        let cx = x.clamp(min_b, max_x);
        let cz = z.clamp(min_b, max_z);
        let my_r = kind.radius();
        let is_air = kind.is_air();

        let is_clear = |tx: f32, tz: f32| -> bool {
            if !is_air {
                let margin = kind.footprint_clearance_margin();
                if !self
                    .terrain
                    .is_unit_footprint_passable(kind, tx, tz, margin)
                    || !is_clear_of_building_aabbs_scan(&self.buildings, tx, tz, my_r + margin)
                {
                    return false;
                }
            }
            for i in 0..self.units.len() {
                let f = self.units.flags[i];
                if (f & UNIT_FLAG_ALIVE) == 0
                    || (f & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                {
                    continue;
                }
                let ok = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                if ok.is_air() != is_air {
                    continue;
                }
                let mult = if self.units.team[i] == team {
                    1.38
                } else {
                    0.95
                };
                let min_d = (my_r + ok.radius()) * mult;
                let d_sq = (self.units.pos_x[i] - tx).powi(2) + (self.units.pos_z[i] - tz).powi(2);
                if d_sq < min_d * min_d {
                    return false;
                }
            }
            true
        };

        if is_clear(cx, cz) {
            return (cx, cz);
        }

        let step = (my_r * 2.15).max(1.5);
        for ring in 1..=8 {
            let r = (ring as f32) * step;
            let samples = 8 * ring;
            for s in 0..samples {
                let ang = (s as f32) * TAU / (samples as f32);
                let tx = (cx + ang.cos() * r).clamp(min_b, max_x);
                let tz = (cz + ang.sin() * r).clamp(min_b, max_z);
                if is_clear(tx, tz) {
                    return (tx, tz);
                }
            }
        }

        if is_air {
            (cx, cz)
        } else {
            self.terrain.find_nearest_footprint_passable(
                kind,
                cx,
                cz,
                kind.footprint_clearance_margin(),
                10,
            )
        }
    }

    /// Finds a clear unit spawn position strictly in front of a production building's doorway/bay.
    /// Matches `web/src/renderer/geometries.ts` + `sceneRenderer.ts` (`+X` door for `team != 1`,
    /// `-X` door for `team == 1`), fanning across `±Z` and outward in `door_dir` when busy.
    fn find_building_door_spawn(
        &self,
        bkind: BuildingKind,
        bteam: u8,
        bx: f32,
        bz: f32,
        unit_kind: UnitKind,
        unit_team: u8,
    ) -> (f32, f32, f32) {
        let door_dir = if bteam == 1 { -1.0_f32 } else { 1.0_f32 };
        let door_heading = if bteam == 1 {
            std::f32::consts::PI
        } else {
            0.0_f32
        };
        let min_b = 2.5_f32;
        let max_x = self.terrain.width as f32 - 2.5;
        let max_z = self.terrain.height as f32 - 2.5;
        let my_r = unit_kind.radius();
        let is_air = unit_kind.is_air();

        let is_clear = |tx: f32, tz: f32| -> bool {
            if !is_air {
                let margin = unit_kind.footprint_clearance_margin();
                if !self
                    .terrain
                    .is_unit_footprint_passable(unit_kind, tx, tz, margin)
                    || !is_clear_of_building_aabbs_scan(&self.buildings, tx, tz, my_r + margin)
                {
                    return false;
                }
            }
            for ui in 0..self.units.len() {
                let f = self.units.flags[ui];
                if (f & UNIT_FLAG_ALIVE) == 0
                    || (f & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                {
                    continue;
                }
                let ok = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry);
                if ok.is_air() != is_air {
                    continue;
                }
                let same_team = self.units.team[ui] == unit_team;
                let mult = if !same_team {
                    1.05
                } else if unit_kind == UnitKind::Tank && ok == UnitKind::Tank {
                    1.38
                } else {
                    1.40
                };
                let min_d = (my_r + ok.radius()) * mult;
                let d_sq =
                    (self.units.pos_x[ui] - tx).powi(2) + (self.units.pos_z[ui] - tz).powi(2);
                if d_sq < min_d * min_d {
                    return false;
                }
            }
            true
        };

        let (base_dist, depth_steps, lat_steps): (f32, &[f32], &[f32]) = match bkind {
            BuildingKind::Barracks => (2.85, &[0.0, 1.25, 2.5, 3.75], &[0.0, 1.2, -1.2, 2.4, -2.4]),
            BuildingKind::Factory => (4.15, &[0.0, 2.2, 4.4], &[0.0, 2.3, -2.3, 4.2, -4.2]),
            _ => (2.8, &[0.0, 2.0], &[0.0, 2.0, -2.0]),
        };

        for &d_off in depth_steps {
            let tx = (bx + door_dir * (base_dist + d_off)).clamp(min_b, max_x);
            for &z_off in lat_steps {
                let tz = (bz + z_off).clamp(min_b, max_z);
                if is_clear(tx, tz) {
                    return (tx, tz, door_heading);
                }
            }
        }

        let fallback_x = (bx + door_dir * base_dist).clamp(min_b, max_x);
        let (fx, fz) = self.find_clear_unit_spawn(unit_kind, unit_team, fallback_x, bz);
        (fx, fz, door_heading)
    }

    /// Spawns a unit at a clear, non-overlapping passable tile near `(x, z)`.
    pub fn spawn_match_unit(
        &mut self,
        kind: UnitKind,
        team: u8,
        owner: u8,
        x: f32,
        z: f32,
        heading: f32,
    ) -> u32 {
        let (px, pz) = self.find_clear_unit_spawn(kind, team, x, z);
        let ground_y = self.terrain.sample_height(px, pz);
        let py = if kind.is_air() {
            ground_y.max(0.0) + HELI_HOVER_ALTITUDE
        } else {
            ground_y
        };
        let id = self.alloc_entity_id();
        let rockets = if kind == UnitKind::Helicopter {
            HELI_MAX_ROCKETS
        } else {
            0
        };
        let extra_flags = if kind == UnitKind::Infantry
            && self.terrain.cell_at_world(px, pz) == TerrainCell::Forest
        {
            UNIT_FLAG_STEALTH
        } else {
            0
        };
        self.units.spawn(UnitSpawn {
            id,
            kind,
            team,
            owner,
            pos_x: px,
            pos_y: py,
            pos_z: pz,
            heading,
            target_x: px,
            target_z: pz,
            rocket_count: rockets,
            extra_flags,
            phase: ((id % 64) as f32) * 0.1,
        });
        if let Some(ps) = self.players.get_mut(owner as usize) {
            ps.unit_count = ps.unit_count.saturating_add(kind.supply_cost() as u16);
        }
        id
    }

    /// Spawns a building directly and registers its terrain footprint (pushing overlapping ground units clear).
    pub fn spawn_match_building(
        &mut self,
        kind: BuildingKind,
        team: u8,
        owner: u8,
        x: f32,
        z: f32,
        build_progress: f32,
    ) -> u32 {
        let y = self.terrain.sample_height(x, z);
        let id = self.alloc_entity_id();
        let (fx, fz) = kind.footprint();
        self.buildings
            .spawn(id, kind, team, owner, x, y, z, build_progress, 0);
        self.terrain.set_building_footprint(id, x, z, fx, fz, true);
        // Push any non-garrisoned ground units standing inside the newly claimed footprint clear
        for ui in 0..self.units.len() {
            let flags = self.units.flags[ui];
            if (flags & UNIT_FLAG_ALIVE) == 0
                || (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let uk = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry);
            if uk.is_air() {
                continue;
            }
            let ux = self.units.pos_x[ui];
            let uz = self.units.pos_z[ui];
            let margin = uk.footprint_clearance_margin();
            let clear = self.terrain.is_unit_footprint_passable(uk, ux, uz, margin)
                && is_clear_of_building_aabbs_scan(&self.buildings, ux, uz, uk.radius() + margin);
            if !clear {
                let (nx, nz) = self.find_footprint_clear_pos(uk, ux, uz, margin, 8);
                self.units.pos_x[ui] = nx;
                self.units.pos_z[ui] = nz;
                self.units.pos_y[ui] = self.terrain.sample_height(nx, nz);
                if (self.units.target_x[ui] - ux).abs() < 0.5
                    && (self.units.target_z[ui] - uz).abs() < 0.5
                {
                    self.units.target_x[ui] = nx;
                    self.units.target_z[ui] = nz;
                }
            }
        }
        if kind.is_production() {
            if let Some(ps) = self.players.get_mut(owner as usize) {
                ps.has_built_production = true;
            }
        }
        id
    }

    // -----------------------------------------------------------------------
    // Authoritative PlayerCommand Ingestion
    // -----------------------------------------------------------------------

    /// Computes the exact multi-row, radius-aware, terrain-snapped formation slots `[x0, z0, ...]`
    /// for `player_id`'s currently selected units along drag line `(x0, z0) -> (x1, z1)`.
    ///
    /// Matches `PlayerCommand::FormationMove` with `facing_rad = atan2(z1-z0, x1-x0) - PI/2` and
    /// `spacing = max(0.25, hypot(x1-x0, z1-z0) / max(1, N-1))` bit-for-bit.
    pub fn preview_formation_slots(
        &self,
        player_id: u8,
        x0: f32,
        z0: f32,
        x1: f32,
        z1: f32,
    ) -> Vec<f32> {
        let selected_ids = self.selected_unit_ids(player_id);
        let inputs: Vec<crate::formation::FormationUnitInput> = selected_ids
            .into_iter()
            .filter_map(|uid| self.owned_unit_index(player_id, uid))
            .map(|ui| crate::formation::FormationUnitInput {
                unit_idx: ui,
                kind: UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry),
                pos_x: self.units.pos_x[ui],
                pos_z: self.units.pos_z[ui],
            })
            .collect();
        if inputs.is_empty() {
            return Vec::new();
        }
        let (cx, cz, facing_rad, spacing) =
            crate::formation::drag_line_to_formation_params(x0, z0, x1, z1);
        let assignments = crate::formation::compute_formation_assignments(
            &inputs,
            cx,
            cz,
            facing_rad,
            spacing,
            &self.terrain,
            &self.buildings,
            &self.spatial,
        );
        let mut out = Vec::with_capacity(assignments.len() * 2);
        for a in assignments {
            out.push(a.slot_x);
            out.push(a.slot_z);
        }
        out
    }

    /// Validates and applies a [`PlayerCommand`] from a human client or AI bot.
    pub fn apply_player_command(&mut self, cmd: PlayerCommand) {
        match cmd {
            PlayerCommand::Move {
                player_id,
                unit_ids,
                x,
                z,
                shift_queue,
            }
            | PlayerCommand::AttackMove {
                player_id,
                unit_ids,
                x,
                z,
                shift_queue,
            } => {
                self.assign_dispersed_group_order(player_id, unit_ids, x, z, shift_queue);
            }
            PlayerCommand::FormationMove {
                player_id,
                unit_ids,
                center_x,
                center_z,
                facing_rad,
                spacing,
                shift_queue,
            } => {
                let inputs: Vec<crate::formation::FormationUnitInput> = unit_ids
                    .into_iter()
                    .filter_map(|uid| self.owned_unit_index(player_id, uid))
                    .map(|ui| crate::formation::FormationUnitInput {
                        unit_idx: ui,
                        kind: UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry),
                        pos_x: self.units.pos_x[ui],
                        pos_z: self.units.pos_z[ui],
                    })
                    .collect();
                if inputs.is_empty() {
                    return;
                }
                let assignments = crate::formation::compute_formation_assignments(
                    &inputs,
                    center_x,
                    center_z,
                    facing_rad,
                    spacing,
                    &self.terrain,
                    &self.buildings,
                    &self.spatial,
                );
                for a in assignments {
                    self.push_unit_order(
                        a.unit_idx,
                        UnitOrder::FormationSlot {
                            x: a.slot_x,
                            z: a.slot_z,
                            facing_rad: a.facing_rad,
                        },
                        shift_queue,
                    );
                }
            }
            PlayerCommand::AttackEntity {
                player_id,
                unit_ids,
                target_id,
                shift_queue,
            } => {
                // Indestructible structures (Oil Derricks) cannot be attacked.
                if let Some(bi) = self.buildings.index_of(target_id) {
                    if BuildingKind::from_u8(self.buildings.kind[bi])
                        .is_some_and(BuildingKind::is_indestructible)
                    {
                        return;
                    }
                }
                for uid in unit_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        self.push_unit_order(
                            ui,
                            UnitOrder::AttackEntity { target_id },
                            shift_queue,
                        );
                    }
                }
            }
            PlayerCommand::Stop {
                player_id,
                unit_ids,
            } => {
                for uid in unit_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        if (self.units.flags[ui] & UNIT_FLAG_DOCKED) != 0 {
                            self.eject_docked_unit_by_index(ui, false);
                        }
                        self.units.order_queue[ui].clear();
                        self.units.target_x[ui] = self.units.pos_x[ui];
                        self.units.target_z[ui] = self.units.pos_z[ui];
                        self.units.vel_x[ui] = 0.0;
                        self.units.vel_z[ui] = 0.0;
                        self.units.flags[ui] &= !(UNIT_FLAG_MOVING | UNIT_FLAG_WORKING);
                        self.units.has_manual_order[ui] = 1;
                        self.units.formation_arrived[ui] = 0;
                        if self.units.kind[ui] == UnitKind::Helicopter as u8 {
                            self.units.reload_progress[ui] = 0.0;
                            self.release_helipad_slot_for_heli(uid);
                        }
                    }
                }
            }
            PlayerCommand::Fortify {
                player_id,
                unit_ids,
                enable,
                shift_queue,
            } => {
                for uid in unit_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        if self.units.kind[ui] != UnitKind::Infantry as u8 {
                            continue;
                        }
                        let is_fort = (self.units.flags[ui] & UNIT_FLAG_FORTIFIED) != 0;
                        let is_trans = (self.units.flags[ui] & UNIT_FLAG_FORTIFYING) != 0;
                        let currently_fort = if is_trans {
                            self.units.fortify_target[ui] == 1
                        } else {
                            is_fort
                        };
                        let desired = enable.unwrap_or(!currently_fort);
                        // Explicit Fortify/Unfortify skips units already in the desired state
                        if enable.is_some() && desired == currently_fort {
                            continue;
                        }
                        self.push_unit_order(
                            ui,
                            UnitOrder::Fortify { enable: desired },
                            shift_queue,
                        );
                    }
                }
            }
            PlayerCommand::Garrison {
                player_id,
                unit_ids,
                building_id,
                shift_queue,
            } => {
                for uid in unit_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        if self.units.kind[ui] == UnitKind::Infantry as u8 {
                            self.push_unit_order(
                                ui,
                                UnitOrder::Garrison { building_id },
                                shift_queue,
                            );
                        }
                    }
                }
            }
            PlayerCommand::Ungarrison {
                player_id,
                building_id,
            } => {
                let Some(bi) = self.buildings.index_of(building_id) else {
                    return;
                };
                let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                    .unwrap_or(BuildingKind::CivilianSmall);
                if matches!(bkind, BuildingKind::Factory | BuildingKind::Helipad) {
                    self.eject_docked_unit(player_id, building_id);
                    return;
                }
                let bx = self.buildings.pos_x[bi];
                let bz = self.buildings.pos_z[bi];
                let occupants = self.buildings.garrison_units[bi].clone();
                let mut ejected_ids = Vec::new();
                for (slot, uid) in occupants.into_iter().enumerate() {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        let ang = (slot as f32) * 1.05;
                        let rx = (bx + ang.cos() * 3.0).clamp(2.5, self.terrain.width as f32 - 2.5);
                        let rz =
                            (bz + ang.sin() * 3.0).clamp(2.5, self.terrain.height as f32 - 2.5);
                        let (ex, ez) = self.find_clear_unit_spawn(
                            UnitKind::Infantry,
                            self.units.team[ui],
                            rx,
                            rz,
                        );
                        self.units.pos_x[ui] = ex;
                        self.units.pos_z[ui] = ez;
                        self.units.pos_y[ui] = self.terrain.sample_height(ex, ez);
                        self.units.target_x[ui] = ex;
                        self.units.target_z[ui] = ez;
                        self.units.garrison_building_id[ui] = 0;
                        self.units.flags[ui] &= !(UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH);
                        ejected_ids.push(uid);
                    }
                }
                if !ejected_ids.is_empty() {
                    self.buildings.garrison_units[bi].retain(|id| !ejected_ids.contains(id));
                    self.buildings.garrison_count[bi] =
                        self.buildings.garrison_units[bi].len() as u8;
                }
            }
            PlayerCommand::BuildOrder {
                player_id,
                engineer_id,
                kind,
                x,
                z,
                shift_queue,
            } => {
                if !kind.is_production() {
                    return;
                }
                if let Some(ui) = self.owned_unit_index(player_id, engineer_id) {
                    if self.units.kind[ui] == UnitKind::Engineer as u8 {
                        // Site is NOT reserved or paid until the Engineer physically arrives!
                        let cx = x.clamp(4.0, self.terrain.width as f32 - 4.0);
                        let cz = z.clamp(4.0, self.terrain.height as f32 - 4.0);
                        self.push_unit_order(
                            ui,
                            UnitOrder::Build { kind, x: cx, z: cz },
                            shift_queue,
                        );
                    }
                }
            }
            PlayerCommand::RepairOrAssist {
                player_id,
                engineer_ids,
                building_id,
                shift_queue,
            } => {
                // If target entity ID is a friendly Tank unit, dispatch Engineer field tank repair (capped at 50% HP)!
                if let Some(ti) = self.units.index_of(building_id) {
                    let my_team = self.player_team(player_id);
                    if (self.units.flags[ti] & UNIT_FLAG_ALIVE) != 0
                        && (self.units.flags[ti] & UNIT_FLAG_DOCKED) == 0
                        && self.units.kind[ti] == UnitKind::Tank as u8
                        && self.units.team[ti] == my_team
                    {
                        self.order_repair_unit(player_id, &engineer_ids, building_id, shift_queue);
                        return;
                    }
                }
                for uid in engineer_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        if self.units.kind[ui] == UnitKind::Engineer as u8 {
                            self.push_unit_order(
                                ui,
                                UnitOrder::RepairOrAssist { building_id },
                                shift_queue,
                            );
                        }
                    }
                }
            }
            PlayerCommand::CollectScrap {
                player_id,
                engineer_ids,
                scrap_id,
                x,
                z,
                radius,
                shift_queue,
            } => {
                for uid in engineer_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        if self.units.kind[ui] == UnitKind::Engineer as u8 {
                            let order = if scrap_id != 0 {
                                UnitOrder::CollectScrap { scrap_id }
                            } else {
                                UnitOrder::AreaCollectScrap {
                                    center_x: x,
                                    center_z: z,
                                    radius: radius.clamp(6.0, 64.0),
                                }
                            };
                            self.push_unit_order(ui, order, shift_queue);
                        }
                    }
                }
            }
            PlayerCommand::EngineerAutoMode {
                player_id,
                engineer_ids,
                auto_repair,
                auto_reclaim,
                reclaim_center_x,
                reclaim_center_z,
                reclaim_radius,
            } => {
                for uid in engineer_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        if self.units.kind[ui] == UnitKind::Engineer as u8 {
                            self.units.auto_repair[ui] = if auto_repair { 1 } else { 0 };
                            self.units.auto_reclaim[ui] = if auto_reclaim { 1 } else { 0 };
                            if auto_repair {
                                self.units.flags[ui] |= UNIT_FLAG_AUTO_REPAIR;
                            } else {
                                self.units.flags[ui] &= !UNIT_FLAG_AUTO_REPAIR;
                            }
                            if auto_reclaim {
                                self.units.flags[ui] |= UNIT_FLAG_AUTO_SCRAP;
                            } else {
                                self.units.flags[ui] &= !UNIT_FLAG_AUTO_SCRAP;
                            }
                            self.units.reclaim_center_x[ui] = reclaim_center_x;
                            self.units.reclaim_center_z[ui] = reclaim_center_z;
                            self.units.reclaim_radius[ui] = reclaim_radius.clamp(8.0, 64.0);
                        }
                    }
                }
            }
            PlayerCommand::HelipadReload {
                player_id,
                heli_ids,
                helipad_id,
                shift_queue,
            } => {
                self.order_repair_at_building(player_id, &heli_ids, helipad_id, shift_queue);
            }
            PlayerCommand::QueueUnit {
                player_id,
                building_id,
                kind,
            } => {
                let Some(bi) = self.buildings.index_of(building_id) else {
                    return;
                };
                if self.buildings.owner[bi] != player_id
                    || (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                    || (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
                {
                    return;
                }
                let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                    .unwrap_or(BuildingKind::Barracks);
                if !bkind.can_produce(kind) || self.buildings.queue[bi].items.len() >= 8 {
                    return;
                }
                let cost = kind.credit_cost() as f32;
                let supply_used = self.player_supply_used(player_id);
                let Some(ps) = self.players.get_mut(player_id as usize) else {
                    return;
                };
                if ps.credits < cost || supply_used + kind.supply_cost() > ps.unit_cap as u32 {
                    return;
                }
                // Upfront payment + weighted supply reservation (DESIGN.md Section 3)
                ps.credits -= cost;
                ps.unit_count = (supply_used + kind.supply_cost()).min(u16::MAX as u32) as u16;
                self.buildings.queue[bi].items.push(kind);
                self.buildings.flags[bi] |= BLDG_FLAG_PRODUCING;
            }
            PlayerCommand::CancelQueue {
                player_id,
                building_id,
                slot,
            } => {
                let Some(bi) = self.buildings.index_of(building_id) else {
                    return;
                };
                if self.buildings.owner[bi] != player_id {
                    return;
                }
                // Cancel incomplete building if slot == usize::MAX, else cancel queued unit
                if (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
                    && self.buildings.queue[bi].items.is_empty()
                {
                    let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                        .unwrap_or(BuildingKind::Barracks);
                    let unbuilt = (1.0 - self.buildings.build_progress[bi]).clamp(0.0, 1.0);
                    let refund = (bkind.credit_cost() as f32) * unbuilt * BUILD_CANCEL_REFUND_RATIO;
                    if let Some(ps) = self.players.get_mut(player_id as usize) {
                        ps.credits += refund;
                    }
                    self.buildings.hp[bi] = 0.0;
                    self.buildings.flags[bi] &= !BLDG_FLAG_ALIVE;
                    self.sync_player_supply_counts();
                    return;
                }
                if slot < self.buildings.queue[bi].items.len() {
                    let removed = self.buildings.queue[bi].items.remove(slot);
                    if slot == 0 {
                        self.buildings.queue[bi].progress_sec = 0.0;
                    }
                    if self.buildings.queue[bi].items.is_empty() {
                        self.buildings.flags[bi] &= !BLDG_FLAG_PRODUCING;
                    }
                    // 100% refund & supply release on canceled queued unit (DESIGN.md Section 3)
                    if let Some(ps) = self.players.get_mut(player_id as usize) {
                        ps.credits += removed.credit_cost() as f32;
                        ps.unit_count = ps.unit_count.saturating_sub(removed.supply_cost() as u16);
                    }
                }
            }
            PlayerCommand::SetRally {
                player_id,
                building_id,
                x,
                z,
            } => {
                if let Some(bi) = self.buildings.index_of(building_id) {
                    if self.buildings.owner[bi] == player_id {
                        self.buildings.queue[bi].rally_x =
                            x.clamp(2.5, self.terrain.width as f32 - 2.5);
                        self.buildings.queue[bi].rally_z =
                            z.clamp(2.5, self.terrain.height as f32 - 2.5);
                    }
                }
            }
            PlayerCommand::HoldFire {
                player_id,
                unit_ids,
                enable,
            } => {
                let mut expanded: Vec<u32> = Vec::with_capacity(unit_ids.len());
                for id in unit_ids {
                    if let Some(bi) = self.buildings.index_of(id) {
                        expanded.extend_from_slice(&self.buildings.garrison_units[bi]);
                    } else {
                        expanded.push(id);
                    }
                }
                self.set_hold_fire(player_id, &expanded, enable);
            }
            PlayerCommand::RepairUnit {
                player_id,
                engineer_ids,
                unit_id,
                shift_queue,
            } => {
                self.order_repair_unit(player_id, &engineer_ids, unit_id, shift_queue);
            }
            PlayerCommand::RepairAtBuilding {
                player_id,
                unit_ids,
                building_id,
                shift_queue,
            } => {
                self.order_repair_at_building(player_id, &unit_ids, building_id, shift_queue);
            }
            PlayerCommand::EjectDocked {
                player_id,
                building_id,
            } => {
                self.eject_docked_unit(player_id, building_id);
            }
            PlayerCommand::ArtilleryCall { player_id, x, z } => {
                self.call_artillery(player_id, x, z);
            }
            PlayerCommand::SmokeCall { player_id, x, z } => {
                self.call_smoke(player_id, x, z);
            }
            PlayerCommand::MapPing {
                player_id,
                kind,
                x,
                z,
            } => {
                self.push_map_ping(player_id, kind, x, z);
            }
        }
    }

    /// Pushes a team-only tactical map ping for `player_id` at `(x, z)` with per-player rate
    /// limiting (`MAP_PING_RATE_LIMIT_TICKS = 40` ticks / 2 s), clamping to map bounds, automatic
    /// expiration (`MAP_PING_DURATION_TICKS = 300` ticks / 15 s), and cap (`32` per team).
    /// Returns `true` if accepted.
    pub fn push_map_ping(&mut self, player_id: u8, kind: MapPingKind, x: f32, z: f32) -> bool {
        if !x.is_finite() || !z.is_finite() {
            return false;
        }
        let pid = player_id as usize;
        let Some(ps) = self.players.get(pid) else {
            return false;
        };
        let team_id = ps.team_id;
        if pid < MAX_PLAYERS {
            if let Some(last_tick) = self.last_map_ping_tick[pid] {
                if self.tick.saturating_sub(last_tick) < MAP_PING_RATE_LIMIT_TICKS {
                    return false;
                }
            }
        }

        let max_x = (self.terrain.width as f32 - 1.0).max(1.0);
        let max_z = (self.terrain.height as f32 - 1.0).max(1.0);
        let cx = x.clamp(1.0, max_x);
        let cz = z.clamp(1.0, max_z);

        let now = self.tick;
        self.map_pings
            .retain(|p| now.saturating_sub(p.tick) <= MAP_PING_DURATION_TICKS);
        let mut team_count = self
            .map_pings
            .iter()
            .filter(|p| p.team_id == team_id)
            .count();
        while team_count >= MAP_PING_MAX_PER_TEAM {
            if let Some(pos) = self.map_pings.iter().position(|p| p.team_id == team_id) {
                self.map_pings.remove(pos);
                team_count -= 1;
            } else {
                break;
            }
        }

        self.map_pings.push(ActiveMapPing {
            player_id,
            team_id,
            kind,
            x: cx,
            z: cz,
            tick: now,
        });
        let ground_y = self.terrain.sample_height(cx, cz);
        let fx_ev = MapPingFxEvent {
            pos: [cx, ground_y, cz],
            kind,
            team: team_id,
            player_id,
        };
        self.fx_map_pings.push(fx_ev);
        self.pending_map_ping_fx.push(fx_ev);
        if pid < MAX_PLAYERS {
            self.last_map_ping_tick[pid] = Some(now);
        }
        true
    }

    /// Toggles or explicitly sets Hold-Fire / Ambush mode (`UNIT_FLAG_HOLD_FIRE`) on owned Infantry.
    ///
    /// When `enable` is `None`, uses group-sync toggle: if any targeted Infantry has Hold-Fire OFF,
    /// enables Hold-Fire for all targeted Infantry; otherwise disables it for all.
    pub fn set_hold_fire(&mut self, player_id: u8, unit_ids: &[u32], enable: Option<bool>) {
        let mut inf_indices = Vec::new();
        for &uid in unit_ids {
            if let Some(ui) = self.owned_unit_index(player_id, uid) {
                if self.units.kind[ui] == UnitKind::Infantry as u8 {
                    inf_indices.push(ui);
                }
            }
        }
        if inf_indices.is_empty() {
            return;
        }
        let desired = enable.unwrap_or_else(|| {
            inf_indices
                .iter()
                .any(|&ui| (self.units.flags[ui] & UNIT_FLAG_HOLD_FIRE) == 0)
        });
        for ui in inf_indices {
            if desired {
                self.units.flags[ui] |= UNIT_FLAG_HOLD_FIRE;
            } else {
                self.units.flags[ui] &= !UNIT_FLAG_HOLD_FIRE;
            }
        }
    }

    /// Orders owned Engineers to field-repair a friendly damaged Tank (up to `50%` of Tank `max_hp`).
    pub fn order_repair_unit(
        &mut self,
        player_id: u8,
        engineer_ids: &[u32],
        target_unit_id: u32,
        shift_queue: bool,
    ) {
        let Some(ti) = self.units.index_of(target_unit_id) else {
            return;
        };
        let my_team = self.player_team(player_id);
        if (self.units.flags[ti] & UNIT_FLAG_ALIVE) == 0
            || (self.units.flags[ti] & UNIT_FLAG_DOCKED) != 0
            || self.units.kind[ti] != UnitKind::Tank as u8
            || self.units.team[ti] != my_team
        {
            return;
        }
        for &uid in engineer_ids {
            if let Some(ui) = self.owned_unit_index(player_id, uid) {
                if self.units.kind[ui] == UnitKind::Engineer as u8 {
                    self.push_unit_order(
                        ui,
                        UnitOrder::RepairUnit {
                            unit_id: target_unit_id,
                        },
                        shift_queue,
                    );
                }
            }
        }
    }

    /// Orders owned Tanks to dock inside a friendly completed Factory for 100% HP repair, and/or
    /// owned Helicopters to dock inside a friendly completed Helipad for reload + 100% HP repair.
    /// When `building_id == 0`, auto-assigns each unit needing service to the nearest free matching building.
    pub fn order_repair_at_building(
        &mut self,
        player_id: u8,
        unit_ids: &[u32],
        building_id: u32,
        shift_queue: bool,
    ) {
        let team = self.player_team(player_id);
        let explicit_bkind = if building_id != 0 {
            self.buildings.index_of(building_id).and_then(|bi| {
                if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                    && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                    && self.buildings.team[bi] == team
                {
                    BuildingKind::from_u8(self.buildings.kind[bi])
                } else {
                    None
                }
            })
        } else {
            None
        };

        let mut assigned_pads: Vec<u32> = Vec::new();
        let mut assigned_factories: Vec<u32> = Vec::new();
        for &uid in unit_ids {
            let Some(ui) = self.owned_unit_index(player_id, uid) else {
                continue;
            };
            let uk = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry);
            match uk {
                UnitKind::Helicopter => {
                    if building_id != 0 && explicit_bkind != Some(BuildingKind::Helipad) {
                        continue;
                    }
                    let needs_service = self.units.rocket_count[ui] < HELI_MAX_ROCKETS
                        || self.unit_needs_hp_repair(ui);
                    // For auto-assign (`building_id == 0`, hotkey `R`), skip helicopters that
                    // already have BOTH full rockets AND full HP so they never clog pads.
                    if building_id == 0 && !needs_service {
                        continue;
                    }
                    let pad_id = if building_id != 0 {
                        building_id
                    } else {
                        self.find_nearest_friendly_helipad(
                            team,
                            self.units.pos_x[ui],
                            self.units.pos_z[ui],
                            &assigned_pads,
                        )
                        .unwrap_or(0)
                    };
                    if pad_id != 0 {
                        assigned_pads.push(pad_id);
                        self.push_unit_order(
                            ui,
                            UnitOrder::HelipadReload { helipad_id: pad_id },
                            shift_queue,
                        );
                    }
                }
                UnitKind::Tank => {
                    if building_id != 0 && explicit_bkind != Some(BuildingKind::Factory) {
                        continue;
                    }
                    let needs_repair = self.unit_needs_hp_repair(ui);
                    if building_id == 0 && !needs_repair {
                        continue;
                    }
                    let fac_id = if building_id != 0 {
                        building_id
                    } else {
                        self.find_nearest_friendly_factory(
                            team,
                            self.units.pos_x[ui],
                            self.units.pos_z[ui],
                            &assigned_factories,
                        )
                        .unwrap_or(0)
                    };
                    if fac_id != 0 {
                        assigned_factories.push(fac_id);
                        self.push_unit_order(
                            ui,
                            UnitOrder::RepairAtBuilding {
                                building_id: fac_id,
                            },
                            shift_queue,
                        );
                    }
                }
                _ => {}
            }
        }
    }

    /// Immediately ejects any unit currently docked inside `building_id` (Factory or Helipad) at its
    /// current HP and releases the service slot. Returns `true` if a unit was ejected.
    pub fn eject_docked_unit(&mut self, player_id: u8, building_id: u32) -> bool {
        let Some(bi) = self.buildings.index_of(building_id) else {
            return false;
        };
        let slot_uid = self.buildings.reloading_heli_id[bi];
        if slot_uid == 0 {
            return false;
        }
        let Some(ui) = self.units.index_of(slot_uid) else {
            self.buildings.reloading_heli_id[bi] = 0;
            self.buildings.flags[bi] &= !(BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT);
            return false;
        };
        if !self.demo_mode
            && self.buildings.owner[bi] != player_id
            && self.units.owner[ui] != player_id
        {
            return false;
        }
        self.eject_docked_unit_internal(ui, bi, false);
        true
    }

    /// Authoritative Artillery Call ($1,000, 60s per-player cooldown, requires Explored/Visible FoW).
    ///
    /// Deducts credits & starts cooldown immediately, emits `ArtilleryFlareEvent` (`sub_kind = 0`,
    /// `warning_sec = 15.0`, visible to calling team unconditionally and to any other team with live
    /// `FowState::Visible` vision at the target), and queues a `PendingArtilleryStrike` that drops
    /// `6` heavy shells spaced every `0.5s`, with the 1st shell impacting at exact `15.0s` (`300` ticks).
    pub fn call_artillery(&mut self, player_id: u8, target_x: f32, target_z: f32) -> bool {
        self.call_barrage_internal(player_id, target_x, target_z, false)
    }

    /// Authoritative Smoke Barrage Call ($500, 30s per-player cooldown, requires Explored/Visible FoW).
    ///
    /// Deducts credits & starts cooldown immediately, emits `ArtilleryFlareEvent` (`sub_kind = 1`,
    /// `warning_sec = 6.0`, visible to calling team + live-vision observers), and queues a
    /// `PendingArtilleryStrike` (`is_smoke = true`) that drops `4` zero-damage `SmokeShell` canisters
    /// spaced every `0.5s` with identical Visible/Shroud scatter, 1st impact at exact `6.0s` (`120` ticks).
    pub fn call_smoke(&mut self, player_id: u8, target_x: f32, target_z: f32) -> bool {
        self.call_barrage_internal(player_id, target_x, target_z, true)
    }

    fn call_barrage_internal(
        &mut self,
        player_id: u8,
        target_x: f32,
        target_z: f32,
        is_smoke: bool,
    ) -> bool {
        if !target_x.is_finite() || !target_z.is_finite() {
            return false;
        }
        let map_w = self.terrain.width as f32;
        let map_h = self.terrain.height as f32;
        if target_x < 0.0 || target_x > map_w || target_z < 0.0 || target_z > map_h {
            return false;
        }
        let tx = target_x.clamp(1.0, (map_w - 1.0).max(1.0));
        let tz = target_z.clamp(1.0, (map_h - 1.0).max(1.0));

        let (cost, cooldown_sec, total_delay_sec, shell_count) = if is_smoke {
            (
                SMOKE_COST,
                SMOKE_COOLDOWN_SEC,
                SMOKE_IMPACT_DELAY_SEC,
                SMOKE_SHELL_COUNT,
            )
        } else {
            (
                ARTILLERY_COST,
                ARTILLERY_COOLDOWN_SEC,
                ARTILLERY_WARNING_SEC,
                ARTILLERY_SHELL_COUNT,
            )
        };

        let Some(ps) = self.players.get(player_id as usize) else {
            return false;
        };
        let cur_cd = if is_smoke {
            ps.smoke_cooldown_sec
        } else {
            ps.artillery_cooldown_sec
        };
        if ps.credits < cost || cur_cd > 0.0 {
            return false;
        }
        let team_id = ps.team_id;
        let fow_state = self.fow.state_at(team_id, tx, tz);
        // Strictly reject Unexplored (0) cells; allow Shroud (1) and Visible (2)
        if fow_state == FowState::Unexplored {
            return false;
        }

        // Deduct cost upfront & arm per-player cooldown
        let ps_mut = &mut self.players[player_id as usize];
        ps_mut.credits -= cost;
        if is_smoke {
            ps_mut.smoke_cooldown_sec = cooldown_sec;
        } else {
            ps_mut.artillery_cooldown_sec = cooldown_sec;
        }

        let was_visible = fow_state == FowState::Visible;
        let seed = ((self.tick as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            ^ ((player_id as u64) << 48)
            ^ ((tx.to_bits() as u64) << 16)
            ^ (tz.to_bits() as u64)
            ^ ((self.pending_artillery.len() as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
            ^ (if is_smoke { 0x94D0_49BB_1331_11EB } else { 0 });
        let mut rng = Rng::new(seed);

        let bias_ang = rng.range_f32(0.0, TAU);
        let bias_r = if was_visible {
            rng.range_f32(0.0, 2.25)
        } else {
            rng.range_f32(9.0, 18.0)
        };
        let aim_center_x = (tx + bias_ang.cos() * bias_r).clamp(1.0, (map_w - 1.0).max(1.0));
        let aim_center_z = (tz + bias_ang.sin() * bias_r).clamp(1.0, (map_h - 1.0).max(1.0));
        // Pre-spawn wait = total call-to-first-impact minus 0.75s (15-tick) shell descent flight
        // -> Artillery: (15.0 - 0.75) * 20 = 285 ticks wait, spawns tick 286, impacts tick 300 (15.0s)
        // -> Smoke:     (6.0  - 0.75) * 20 = 105 ticks wait, spawns tick 106, impacts tick 120 (6.0s)
        let pre_spawn_ticks = ((total_delay_sec - ARTILLERY_FLIGHT_SEC).max(0.0)
            * (SIM_TICK_HZ as f32))
            .round() as u16;

        self.pending_artillery.push(PendingArtilleryStrike {
            player_id,
            team_id,
            target_x: tx,
            target_z: tz,
            aim_center_x,
            aim_center_z,
            was_visible,
            warning_ticks_remaining: pre_spawn_ticks,
            shells_remaining: shell_count,
            next_shell_ticks: 0,
            rng_seed: rng.next_u64(),
            is_smoke,
            flare_emitted: false,
        });

        let ground_y = self.terrain.sample_height(tx, tz);
        self.fx.artillery_flares.push(ArtilleryFlareEvent {
            pos: [tx, ground_y, tz],
            scatter_radius: if was_visible {
                ARTILLERY_VISIBLE_SCATTER_RADIUS
            } else {
                ARTILLERY_SHROUD_SCATTER_RADIUS
            },
            warning_sec: total_delay_sec,
            was_visible,
            team: team_id,
            player_id,
            is_smoke,
        });
        true
    }

    /// Advances active `PendingArtilleryStrike` warning timers and spawns descending
    /// `ProjectileKind::ArtilleryShell` / `ProjectileKind::SmokeShell` ordnance deterministically.
    fn step_pending_artillery(&mut self) {
        if self.pending_artillery.is_empty() {
            return;
        }
        let max_x = (self.terrain.width as f32 - 1.0).max(1.0);
        let max_z = (self.terrain.height as f32 - 1.0).max(1.0);

        let mut idx = 0usize;
        while idx < self.pending_artillery.len() {
            // Emit the ArtilleryFlare FX on the first tick after call_artillery()/call_smoke() so that
            // `world.step()`'s start-of-tick `self.fx.clear()` never erases flares queued
            // by command-ring / network commands applied just before `world.step()`.
            if !self.pending_artillery[idx].flare_emitted {
                self.pending_artillery[idx].flare_emitted = true;
                let s = &self.pending_artillery[idx];
                let ground_y = self.terrain.sample_height(s.target_x, s.target_z);
                self.fx.artillery_flares.push(ArtilleryFlareEvent {
                    pos: [s.target_x, ground_y, s.target_z],
                    scatter_radius: if s.was_visible {
                        ARTILLERY_VISIBLE_SCATTER_RADIUS
                    } else {
                        ARTILLERY_SHROUD_SCATTER_RADIUS
                    },
                    warning_sec: if s.is_smoke {
                        SMOKE_IMPACT_DELAY_SEC
                    } else {
                        ARTILLERY_WARNING_SEC
                    },
                    was_visible: s.was_visible,
                    team: s.team_id,
                    player_id: s.player_id,
                    is_smoke: s.is_smoke,
                });
            }
            let strike = &mut self.pending_artillery[idx];
            if strike.warning_ticks_remaining > 0 {
                strike.warning_ticks_remaining -= 1;
                idx += 1;
                continue;
            }
            if strike.next_shell_ticks > 0 {
                strike.next_shell_ticks -= 1;
                idx += 1;
                continue;
            }
            if strike.shells_remaining > 0 {
                let mut rng = Rng::new(strike.rng_seed);
                // Deterministic Box-Muller 2D Gaussian radial scatter clamped to max scatter radius
                let sigma = if strike.was_visible {
                    4.8_f32
                } else {
                    15.75_f32
                };
                let max_r = if strike.was_visible {
                    ARTILLERY_VISIBLE_SCATTER_RADIUS
                } else {
                    ARTILLERY_SHROUD_SCATTER_RADIUS
                };
                let u1 = rng.next_f32().clamp(1e-6, 1.0);
                let u2 = rng.next_f32();
                let r = ((-2.0 * u1.ln()).sqrt() * sigma).min(max_r);
                let theta = u2 * TAU;
                let impact_x = (strike.aim_center_x + theta.cos() * r).clamp(1.0, max_x);
                let impact_z = (strike.aim_center_z + theta.sin() * r).clamp(1.0, max_z);
                let impact_y = self.terrain.sample_height(impact_x, impact_z);

                // Steep descent from y = impact_y + 60.0 with slight horizontal drift (~8 tiles)
                // over exact 0.75 s (15 ticks) flight time straight into each impact point
                let drift_ang = if strike.team_id == 1 {
                    std::f32::consts::PI
                } else {
                    0.0_f32
                } + rng.range_f32(-0.22, 0.22);
                let drift_dist = 8.0_f32;
                let spawn_x = (impact_x - drift_ang.cos() * drift_dist).clamp(0.5, max_x);
                let spawn_z = (impact_z - drift_ang.sin() * drift_dist).clamp(0.5, max_z);
                let spawn_y = impact_y + 60.0;
                let flight_t = ARTILLERY_FLIGHT_SEC;

                let (kind, damage, splash_radius) = if strike.is_smoke {
                    (ProjectileKind::SmokeShell, 0.0, SMOKE_CLOUD_RADIUS)
                } else {
                    (
                        ProjectileKind::ArtilleryShell,
                        ARTILLERY_CORE_DAMAGE,
                        ARTILLERY_SPLASH_RADIUS,
                    )
                };

                self.projectiles.spawn_ordnance(ProjectileSpawn {
                    x: spawn_x,
                    y: spawn_y,
                    z: spawn_z,
                    vx: (impact_x - spawn_x) / flight_t,
                    vy: (impact_y - spawn_y - 0.01) / flight_t,
                    vz: (impact_z - spawn_z) / flight_t,
                    kind,
                    team: strike.team_id,
                    owner: strike.player_id,
                    source_id: 0,
                    damage,
                    splash_radius,
                    siege_mult: 1.0,
                    hits_air: false,
                    max_age_sec: flight_t + 0.25,
                });

                strike.rng_seed = rng.next_u64();
                strike.shells_remaining -= 1;
                if strike.shells_remaining > 0 {
                    strike.next_shell_ticks = ARTILLERY_SHELL_INTERVAL_TICKS.saturating_sub(1);
                }
            }

            if self.pending_artillery[idx].shells_remaining == 0 {
                self.pending_artillery.remove(idx);
            } else {
                idx += 1;
            }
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

    fn push_unit_order(&mut self, ui: usize, order: UnitOrder, shift_queue: bool) {
        if !shift_queue {
            let same_dock_order = match (self.units.order_queue[ui].front(), order) {
                (
                    Some(UnitOrder::HelipadReload { helipad_id: prev }),
                    UnitOrder::HelipadReload { helipad_id: next },
                ) => *prev == next,
                (
                    Some(UnitOrder::RepairAtBuilding { building_id: prev }),
                    UnitOrder::RepairAtBuilding { building_id: next },
                ) => *prev == next,
                _ => false,
            };
            if !same_dock_order {
                if (self.units.flags[ui] & UNIT_FLAG_DOCKED) != 0 {
                    self.eject_docked_unit_by_index(ui, false);
                }
                if self.units.kind[ui] == UnitKind::Helicopter as u8 {
                    self.units.reload_progress[ui] = 0.0;
                    let uid = self.units.ids[ui];
                    self.release_helipad_slot_for_heli(uid);
                }
            }
            // Helicopter retreat nose-lock release: if player issues an explicit Move/Formation
            // order strictly > 90° (with 5° margin so exact 90° sideways strafing stays nose-locked)
            // away from current combat target/facing, immediately release nose-lock so the
            // Helicopter turns forward and flees at full 10.5 speed!
            if self.units.kind[ui] == UnitKind::Helicopter as u8 {
                const RETREAT_ORDER_RAD: f32 = FRAC_PI_2 + 0.09; // ~95°
                match order {
                    UnitOrder::Move { x, z } | UnitOrder::FormationSlot { x, z, .. } => {
                        let dx = x - self.units.pos_x[ui];
                        let dz = z - self.units.pos_z[ui];
                        if dx * dx + dz * dz > 2.25 {
                            let move_ang = dz.atan2(dx);
                            let ref_aim = if self.units.no_target_ticks[ui] < 12 {
                                self.units.last_combat_aim[ui]
                            } else {
                                self.units.hull_heading[ui]
                            };
                            if wrap_angle(move_ang - ref_aim).abs() > RETREAT_ORDER_RAD {
                                self.units.heli_retreat_mode[ui] = 1;
                                self.units.no_target_ticks[ui] =
                                    self.units.no_target_ticks[ui].max(12);
                            } else {
                                self.units.heli_retreat_mode[ui] = 0;
                            }
                        } else {
                            self.units.heli_retreat_mode[ui] = 0;
                        }
                    }
                    _ => {
                        self.units.heli_retreat_mode[ui] = 0;
                    }
                }
            }
            self.units.order_queue[ui].clear();
            self.units.formation_arrived[ui] = 0;
        }
        self.units.order_queue[ui].push_back(order);
        self.units.has_manual_order[ui] = 1;
        self.units.stuck_ticks[ui] = 0;
        self.units.osc_ticks[ui] = 0;
        self.units.escape_ticks[ui] = 0;
        self.units.osc_settle_ticks[ui] = 0;
        self.units.progress_anchor_x[ui] = self.units.pos_x[ui];
        self.units.progress_anchor_z[ui] = self.units.pos_z[ui];
        if !shift_queue {
            self.units.heading_hist_len[ui] = 0;
            self.units.heading_hist_head[ui] = 0;
        }
        if order_requires_unfortified(&order) {
            if self.demo_mode {
                self.units.flags[ui] &= !UNIT_FLAG_FORTIFIED;
            } else {
                self.set_fortify_target(ui, false);
            }
        }
    }

    /// Starts digging in or packing up. No-op if the unit is already in, or already heading to,
    /// the requested state. Reversing mid-transition keeps the progress made so far, so repeated
    /// orders never restart the timer.
    fn set_fortify_target(&mut self, ui: usize, enable: bool) {
        let transitioning = (self.units.flags[ui] & UNIT_FLAG_FORTIFYING) != 0;
        let fortified = (self.units.flags[ui] & UNIT_FLAG_FORTIFIED) != 0;
        let heading_to_fortified = if transitioning {
            self.units.fortify_target[ui] == 1
        } else {
            fortified
        };
        if enable == heading_to_fortified {
            return;
        }
        let progress = if !transitioning {
            f32::from(u8::from(fortified))
        } else if heading_to_fortified {
            (1.0 - self.units.fortify_timer[ui] / FORTIFY_DIG_IN_SEC).clamp(0.0, 1.0)
        } else {
            (self.units.fortify_timer[ui] / FORTIFY_PACK_UP_SEC).clamp(0.0, 1.0)
        };
        self.units.fortify_target[ui] = u8::from(enable);
        self.units.fortify_timer[ui] = if enable {
            ((1.0 - progress) * FORTIFY_DIG_IN_SEC).max(SIM_TICK_DT)
        } else {
            (progress * FORTIFY_PACK_UP_SEC).max(SIM_TICK_DT)
        };
        self.units.flags[ui] |= UNIT_FLAG_FORTIFYING;
    }

    /// Distributes Move group goals in a radius-aware centered grid so units arrive in crisp,
    /// non-overlapping formations while automatically firing on the move with moving-accuracy spread.
    fn assign_dispersed_group_order(
        &mut self,
        player_id: u8,
        unit_ids: Vec<u32>,
        dest_x: f32,
        dest_z: f32,
        shift_queue: bool,
    ) {
        let owned: Vec<usize> = unit_ids
            .into_iter()
            .filter_map(|uid| self.owned_unit_index(player_id, uid))
            .collect();
        if owned.is_empty() {
            return;
        }
        let cx = dest_x.clamp(2.5, self.terrain.width as f32 - 2.5);
        let cz = dest_z.clamp(2.5, self.terrain.height as f32 - 2.5);
        let count = owned.len();
        if count == 1 {
            let ui = owned[0];
            let kind = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry);
            let (tx, tz) = if kind.is_air() {
                (cx, cz)
            } else {
                self.find_footprint_clear_pos(kind, cx, cz, kind.footprint_clearance_margin(), 8)
            };
            self.push_unit_order(ui, UnitOrder::Move { x: tx, z: tz }, shift_queue);
            return;
        }

        let max_r = owned
            .iter()
            .map(|&ui| UnitKind::from_u8(self.units.kind[ui]).map_or(0.55, UnitKind::radius))
            .fold(0.55_f32, f32::max);
        let step = (max_r * 3.15).max(1.95);
        let cols = ((count as f32).sqrt().ceil() as usize).max(1);
        let rows = count.div_ceil(cols);
        let max_x = self.terrain.width as f32 - 2.5;
        let max_z = self.terrain.height as f32 - 2.5;

        // Orient formation grid perpendicular to the group's approach direction
        let mut avg_x = 0.0_f32;
        let mut avg_z = 0.0_f32;
        for &ui in &owned {
            avg_x += self.units.pos_x[ui];
            avg_z += self.units.pos_z[ui];
        }
        avg_x /= count as f32;
        avg_z /= count as f32;
        let approach = (cz - avg_z).atan2(cx - avg_x);
        let right_x = -approach.sin();
        let right_z = approach.cos();
        let back_x = -approach.cos();
        let back_z = -approach.sin();

        for (slot, ui) in owned.into_iter().enumerate() {
            let kind = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry);
            let row = slot / cols;
            let col = slot % cols;
            let lateral = (col as f32 - (cols.saturating_sub(1) as f32) * 0.5) * step;
            let depth = (row as f32 - (rows.saturating_sub(1) as f32) * 0.5) * step;
            let raw_x = (cx + lateral * right_x + depth * back_x).clamp(2.5, max_x);
            let raw_z = (cz + lateral * right_z + depth * back_z).clamp(2.5, max_z);
            let (tx, tz) = if kind.is_air() {
                (raw_x, raw_z)
            } else {
                self.find_footprint_clear_pos(
                    kind,
                    raw_x,
                    raw_z,
                    kind.footprint_clearance_margin(),
                    8,
                )
            };
            self.push_unit_order(ui, UnitOrder::Move { x: tx, z: tz }, shift_queue);
        }
    }

    /// Atomically replaces `player_id`'s unit selection with the exact surviving live, non-garrisoned
    /// owned unit `entity_ids` (used for rock-solid control-group recall `1..9`).
    /// Leaves building selection intact so mixed unit+building control groups can recall cleanly.
    pub fn select_entity_ids(&mut self, player_id: u8, entity_ids: &[u32]) -> u32 {
        for f in &mut self.units.flags {
            *f &= !UNIT_FLAG_SELECTED;
        }

        let mut selected = 0u32;
        for &eid in entity_ids {
            if let Some(ui) = self.units.index_of(eid) {
                let flags = self.units.flags[ui];
                if (flags & UNIT_FLAG_ALIVE) != 0
                    && (flags & UNIT_FLAG_GARRISONED) == 0
                    && (self.demo_mode || self.units.owner[ui] == player_id)
                {
                    if (self.units.flags[ui] & UNIT_FLAG_SELECTED) == 0 {
                        selected += 1;
                    }
                    self.units.flags[ui] |= UNIT_FLAG_SELECTED;
                }
            }
        }
        selected
    }

    /// Atomically replaces `player_id`'s building selection with the exact surviving alive
    /// owned (or civilian) building `building_ids` (supports multi-building selection & control groups).
    pub fn select_building_ids(&mut self, player_id: u8, building_ids: &[u32]) -> u32 {
        for f in &mut self.buildings.flags {
            *f &= !BLDG_FLAG_SELECTED;
        }
        self.selected_building_id = 0;

        let mut selected = 0u32;
        for &bid in building_ids {
            if let Some(bi) = self.buildings.index_of(bid) {
                if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                    continue;
                }
                let is_selectable_neutral = BuildingKind::from_u8(self.buildings.kind[bi])
                    .is_some_and(|k| k.is_civilian() || k.is_oil_derrick());
                if self.demo_mode || self.buildings.owner[bi] == player_id || is_selectable_neutral
                {
                    if (self.buildings.flags[bi] & BLDG_FLAG_SELECTED) == 0 {
                        selected += 1;
                    }
                    self.buildings.flags[bi] |= BLDG_FLAG_SELECTED;
                    if self.selected_building_id == 0 {
                        self.selected_building_id = bid;
                    }
                }
            }
        }
        selected
    }

    /// Maximum horizontal distance (tiles) from a Helipad center within which a Helicopter can
    /// dock and reload/repair.
    const HELIPAD_DOCK_RADIUS: f32 = 4.2;

    /// Returns `true` iff building `bi` is an alive completed Helipad or Factory whose single
    /// service slot (`reloading_heli_id[bi]`) is STILL actively held by a valid same-team unit
    /// needing service (`Helipad`: Helicopter needing rockets OR HP; `Factory`: Tank needing HP).
    fn is_building_service_slot_occupied(&self, bi: usize) -> bool {
        if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
            || (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
        {
            return false;
        }
        let bkind =
            BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        let cur_id = self.buildings.reloading_heli_id[bi];
        if cur_id == 0 {
            return false;
        }
        let Some(ui) = self.units.index_of(cur_id) else {
            return false;
        };
        if (self.units.flags[ui] & UNIT_FLAG_ALIVE) == 0
            || self.units.team[ui] != self.buildings.team[bi]
        {
            return false;
        }
        let bid = self.buildings.ids[bi];
        let docked_here = (self.units.flags[ui] & UNIT_FLAG_DOCKED) != 0
            && self.units.docked_building_id[ui] == bid;

        match bkind {
            BuildingKind::Helipad => {
                if self.units.kind[ui] != UnitKind::Helicopter as u8 {
                    return false;
                }
                let needs_service =
                    self.units.rocket_count[ui] < HELI_MAX_ROCKETS || self.unit_needs_hp_repair(ui);
                if !needs_service {
                    return false;
                }
                let has_matching_order = matches!(
                    self.units.order_queue[ui].front(),
                    Some(UnitOrder::HelipadReload { helipad_id }) if *helipad_id == bid
                ) || matches!(
                    self.units.order_queue[ui].front(),
                    Some(UnitOrder::RepairAtBuilding { building_id }) if *building_id == bid
                );
                if !has_matching_order {
                    return false;
                }
                if docked_here {
                    return true;
                }
                let d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[ui]).powi(2)
                    + (self.buildings.pos_z[bi] - self.units.pos_z[ui]).powi(2);
                d_sq <= Self::HELIPAD_DOCK_RADIUS * Self::HELIPAD_DOCK_RADIUS
            }
            BuildingKind::Factory => {
                if self.units.kind[ui] != UnitKind::Tank as u8 {
                    return false;
                }
                if !self.unit_needs_hp_repair(ui) {
                    return false;
                }
                let has_matching_order = matches!(
                    self.units.order_queue[ui].front(),
                    Some(UnitOrder::RepairAtBuilding { building_id }) if *building_id == bid
                );
                has_matching_order && docked_here
            }
            _ => false,
        }
    }

    #[inline]
    fn unit_needs_hp_repair(&self, ui: usize) -> bool {
        self.units.hp[ui] < self.units.max_hp[ui] - FULL_HP_TOLERANCE
    }

    /// Backwards-compatible alias for Helipad slot occupancy check.
    #[inline]
    fn is_helipad_actively_occupied(&self, bi: usize) -> bool {
        self.is_building_service_slot_occupied(bi)
    }

    /// Clears any building service occupancy slot currently referencing `unit_id`.
    fn release_helipad_slot_for_heli(&mut self, unit_id: u32) {
        if unit_id == 0 {
            return;
        }
        for bi in 0..self.buildings.len() {
            if self.buildings.reloading_heli_id[bi] == unit_id {
                self.buildings.reloading_heli_id[bi] = 0;
                self.buildings.flags[bi] &= !(BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT);
            }
        }
    }

    /// Ejects docked unit `ui` from whatever Factory/Helipad it is currently docked inside.
    fn eject_docked_unit_by_index(&mut self, ui: usize, move_to_rally: bool) {
        let bid = self.units.docked_building_id[ui];
        if let Some(bi) = self.buildings.index_of(bid) {
            self.eject_docked_unit_internal(ui, bi, move_to_rally);
        } else {
            let uid = self.units.ids[ui];
            self.units.flags[ui] &= !UNIT_FLAG_DOCKED;
            self.units.docked_building_id[ui] = 0;
            self.units.reload_progress[ui] = 0.0;
            self.release_helipad_slot_for_heli(uid);
        }
    }

    /// Places docked unit `ui` outside building `bi`'s front door at its current HP,
    /// releases `bi`'s service slot, and optionally moves toward `bi`'s rally point.
    fn eject_docked_unit_internal(&mut self, ui: usize, bi: usize, move_to_rally: bool) {
        let uid = self.units.ids[ui];
        let bid = self.buildings.ids[bi];
        let uk = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Tank);
        let uteam = self.units.team[ui];
        let bkind = BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Factory);
        let bteam = self.buildings.team[bi];
        let bx = self.buildings.pos_x[bi];
        let bz = self.buildings.pos_z[bi];
        let rx = self.buildings.queue[bi].rally_x;
        let rz = self.buildings.queue[bi].rally_z;

        let (sx, sz, door_heading) = self.find_building_door_spawn(bkind, bteam, bx, bz, uk, uteam);
        let ground_y = self.terrain.sample_height(sx, sz);
        let sy = if uk.is_air() {
            ground_y.max(0.0) + HELI_HOVER_ALTITUDE
        } else {
            ground_y
        };
        let rally_dist_sq = (rx - sx).powi(2) + (rz - sz).powi(2);
        let heading = if move_to_rally && rally_dist_sq > 4.0 {
            (rz - sz).atan2(rx - sx)
        } else {
            door_heading
        };

        self.units.pos_x[ui] = sx;
        self.units.pos_y[ui] = sy;
        self.units.pos_z[ui] = sz;
        self.units.target_x[ui] = sx;
        self.units.target_z[ui] = sz;
        self.units.vel_x[ui] = 0.0;
        self.units.vel_z[ui] = 0.0;
        self.units.hull_heading[ui] = heading;
        self.units.turret_heading[ui] = heading;
        self.units.flags[ui] &= !(UNIT_FLAG_DOCKED | UNIT_FLAG_MOVING | UNIT_FLAG_WORKING);
        self.units.docked_building_id[ui] = 0;
        self.units.reload_progress[ui] = 0.0;

        if self.buildings.reloading_heli_id[bi] == uid {
            self.buildings.reloading_heli_id[bi] = 0;
        }
        self.buildings.flags[bi] &= !(BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT);

        if matches!(
            self.units.order_queue[ui].front(),
            Some(UnitOrder::RepairAtBuilding { building_id }) if *building_id == bid
        ) || matches!(
            self.units.order_queue[ui].front(),
            Some(UnitOrder::HelipadReload { helipad_id }) if *helipad_id == bid
        ) {
            self.units.order_queue[ui].pop_front();
        }

        if move_to_rally && self.units.order_queue[ui].is_empty() && rally_dist_sq > 4.0 {
            let (gx, gz) = if uk.is_air() {
                (rx, rz)
            } else {
                self.terrain.find_nearest_footprint_passable(
                    uk,
                    rx,
                    rz,
                    uk.footprint_clearance_margin(),
                    6,
                )
            };
            self.units.order_queue[ui].push_back(UnitOrder::Move { x: gx, z: gz });
        }
    }

    fn find_nearest_friendly_factory(
        &self,
        team: u8,
        x: f32,
        z: f32,
        already_assigned: &[u32],
    ) -> Option<u32> {
        let mut best_free: Option<(f32, u32)> = None;
        let mut best_any: Option<(f32, u32)> = None;
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
                || self.buildings.team[bi] != team
                || self.buildings.kind[bi] != BuildingKind::Factory as u8
            {
                continue;
            }
            let fid = self.buildings.ids[bi];
            let d_sq =
                (self.buildings.pos_x[bi] - x).powi(2) + (self.buildings.pos_z[bi] - z).powi(2);
            if best_any.is_none_or(|b| d_sq < b.0) {
                best_any = Some((d_sq, fid));
            }
            let free =
                !self.is_building_service_slot_occupied(bi) && !already_assigned.contains(&fid);
            if free && best_free.is_none_or(|b| d_sq < b.0) {
                best_free = Some((d_sq, fid));
            }
        }
        best_free.or(best_any).map(|b| b.1)
    }

    fn find_nearest_friendly_helipad(
        &self,
        team: u8,
        x: f32,
        z: f32,
        already_assigned: &[u32],
    ) -> Option<u32> {
        let mut best_free: Option<(f32, u32)> = None;
        let mut best_any: Option<(f32, u32)> = None;
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
                || self.buildings.team[bi] != team
                || self.buildings.kind[bi] != BuildingKind::Helipad as u8
            {
                continue;
            }
            let pid = self.buildings.ids[bi];
            let d_sq =
                (self.buildings.pos_x[bi] - x).powi(2) + (self.buildings.pos_z[bi] - z).powi(2);
            if best_any.is_none_or(|b| d_sq < b.0) {
                best_any = Some((d_sq, pid));
            }
            let free = !self.is_helipad_actively_occupied(bi) && !already_assigned.contains(&pid);
            if free && best_free.is_none_or(|b| d_sq < b.0) {
                best_free = Some((d_sq, pid));
            }
        }
        best_free.or(best_any).map(|b| b.1)
    }

    fn selected_unit_ids(&self, player_id: u8) -> Vec<u32> {
        let mut ids = Vec::new();
        for (i, &flag) in self.units.flags.iter().enumerate() {
            if (flag & UNIT_FLAG_SELECTED) != 0
                && (self.demo_mode || self.units.owner[i] == player_id)
            {
                ids.push(self.units.ids[i]);
            }
        }
        ids
    }

    // -----------------------------------------------------------------------
    // Flat ABI Command Ring Ingestion (WASM / UI Bridge v1 + v2)
    // -----------------------------------------------------------------------

    /// Applies one decoded inbound [`SimCommand`] from the WASM SPSC ring buffer.
    pub fn apply_command(&mut self, cmd: SimCommand) {
        let shift = (cmd.flags & CMD_FLAG_SHIFT_QUEUE) != 0;
        let player_id = cmd.player_id;

        match cmd.cmd_type {
            CommandType::Noop => {}
            CommandType::SetSimPaused => {
                self.paused = cmd.param0 != 0;
            }
            CommandType::SetCameraBounds => {
                self.camera_bounds = [cmd.arg0, cmd.arg1, cmd.arg2, cmd.arg3];
            }
            CommandType::ClearSelection => {
                for f in &mut self.units.flags {
                    *f &= !UNIT_FLAG_SELECTED;
                }
                for f in &mut self.buildings.flags {
                    *f &= !BLDG_FLAG_SELECTED;
                }
                self.selected_building_id = 0;
            }
            CommandType::SelectEntity => {
                let additive = (cmd.flags & CMD_FLAG_ADDITIVE) != 0;
                let subtractive = (cmd.flags & CMD_FLAG_SUBTRACTIVE) != 0;
                if !additive && !subtractive {
                    for f in &mut self.units.flags {
                        *f &= !UNIT_FLAG_SELECTED;
                    }
                    for f in &mut self.buildings.flags {
                        *f &= !BLDG_FLAG_SELECTED;
                    }
                    self.selected_building_id = 0;
                }
                if let Some(ui) = self.units.index_of(cmd.target_entity_id) {
                    let flags = self.units.flags[ui];
                    if (flags & UNIT_FLAG_ALIVE) != 0
                        && (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) == 0
                        && (self.demo_mode || self.units.owner[ui] == player_id)
                    {
                        if subtractive {
                            self.units.flags[ui] &= !UNIT_FLAG_SELECTED;
                        } else {
                            self.units.flags[ui] |= UNIT_FLAG_SELECTED;
                        }
                    }
                } else if let Some(bi) = self.buildings.index_of(cmd.target_entity_id) {
                    let is_selectable_neutral = BuildingKind::from_u8(self.buildings.kind[bi])
                        .is_some_and(|k| k.is_civilian() || k.is_oil_derrick());
                    if self.demo_mode
                        || self.buildings.owner[bi] == player_id
                        || is_selectable_neutral
                    {
                        if subtractive {
                            self.buildings.flags[bi] &= !BLDG_FLAG_SELECTED;
                            if self.selected_building_id == cmd.target_entity_id {
                                self.selected_building_id = 0;
                            }
                        } else {
                            self.buildings.flags[bi] |= BLDG_FLAG_SELECTED;
                            self.selected_building_id = cmd.target_entity_id;
                        }
                    }
                }
            }
            CommandType::SelectBuilding => {
                let shift_toggle = (cmd.flags & (CMD_FLAG_SHIFT_QUEUE | CMD_FLAG_ADDITIVE)) != 0;
                if !shift_toggle {
                    for f in &mut self.buildings.flags {
                        *f &= !BLDG_FLAG_SELECTED;
                    }
                    self.selected_building_id = 0;
                }
                if let Some(bi) = self.buildings.index_of(cmd.target_entity_id) {
                    let alive = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0;
                    let is_selectable_neutral = BuildingKind::from_u8(self.buildings.kind[bi])
                        .is_some_and(|k| k.is_civilian() || k.is_oil_derrick());
                    if alive
                        && (self.demo_mode
                            || self.buildings.owner[bi] == player_id
                            || is_selectable_neutral)
                    {
                        if shift_toggle && (self.buildings.flags[bi] & BLDG_FLAG_SELECTED) != 0 {
                            self.buildings.flags[bi] &= !BLDG_FLAG_SELECTED;
                            if self.selected_building_id == cmd.target_entity_id {
                                self.selected_building_id = (0..self.buildings.len())
                                    .find(|&k| (self.buildings.flags[k] & BLDG_FLAG_SELECTED) != 0)
                                    .map_or(0, |k| self.buildings.ids[k]);
                            }
                        } else {
                            self.buildings.flags[bi] |= BLDG_FLAG_SELECTED;
                            self.selected_building_id = cmd.target_entity_id;
                        }
                    }
                }
            }
            CommandType::SelectBox => {
                let min_x = cmd.arg0.min(cmd.arg2);
                let max_x = cmd.arg0.max(cmd.arg2);
                let min_z = cmd.arg1.min(cmd.arg3);
                let max_z = cmd.arg1.max(cmd.arg3);
                let additive = (cmd.flags & CMD_FLAG_ADDITIVE) != 0;
                let subtractive = (cmd.flags & CMD_FLAG_SUBTRACTIVE) != 0;

                for i in 0..self.units.len() {
                    if (self.units.flags[i] & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0 {
                        continue;
                    }
                    let own_ok = self.demo_mode || self.units.owner[i] == player_id;
                    let inside = own_ok
                        && self.units.pos_x[i] >= min_x
                        && self.units.pos_x[i] <= max_x
                        && self.units.pos_z[i] >= min_z
                        && self.units.pos_z[i] <= max_z;
                    if subtractive {
                        if inside {
                            self.units.flags[i] &= !UNIT_FLAG_SELECTED;
                        }
                    } else if additive {
                        if inside {
                            self.units.flags[i] |= UNIT_FLAG_SELECTED;
                        }
                    } else if inside {
                        self.units.flags[i] |= UNIT_FLAG_SELECTED;
                    } else {
                        self.units.flags[i] &= !UNIT_FLAG_SELECTED;
                    }
                }
            }
            CommandType::Move => {
                if self.demo_mode {
                    self.issue_demo_move_to_selected(
                        cmd.arg0,
                        cmd.arg1,
                        cmd.arg2,
                        cmd.arg3,
                        (cmd.flags & CMD_FLAG_FORMATION) != 0,
                    );
                } else {
                    let unit_ids = self.selected_unit_ids(player_id);
                    if (cmd.flags & CMD_FLAG_FORMATION) != 0 {
                        self.apply_player_command(PlayerCommand::FormationMove {
                            player_id,
                            unit_ids,
                            center_x: cmd.arg0,
                            center_z: cmd.arg1,
                            facing_rad: cmd.arg2,
                            spacing: cmd.arg3,
                            shift_queue: shift,
                        });
                    } else {
                        self.apply_player_command(PlayerCommand::Move {
                            player_id,
                            unit_ids,
                            x: cmd.arg0,
                            z: cmd.arg1,
                            shift_queue: shift,
                        });
                    }
                }
            }
            CommandType::AttackEntity => {
                let unit_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::AttackEntity {
                    player_id,
                    unit_ids,
                    target_id: cmd.target_entity_id,
                    shift_queue: shift,
                });
            }
            CommandType::Stop => {
                let unit_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::Stop {
                    player_id,
                    unit_ids,
                });
            }
            CommandType::ToggleFortify => {
                let explicit_enable = match cmd.param0 {
                    1 => Some(true),
                    2 => Some(false),
                    _ => None,
                };
                if self.demo_mode {
                    for i in 0..self.units.len() {
                        if (self.units.flags[i] & UNIT_FLAG_SELECTED) != 0
                            && self.units.kind[i] == UnitKind::Infantry as u8
                        {
                            let currently = (self.units.flags[i] & UNIT_FLAG_FORTIFIED) != 0;
                            let desired = explicit_enable.unwrap_or(!currently);
                            if desired {
                                self.units.flags[i] |= UNIT_FLAG_FORTIFIED;
                                self.units.flags[i] &= !UNIT_FLAG_MOVING;
                                self.units.vel_x[i] = 0.0;
                                self.units.vel_z[i] = 0.0;
                            } else {
                                self.units.flags[i] &= !UNIT_FLAG_FORTIFIED;
                            }
                        }
                    }
                } else {
                    let unit_ids = self.selected_unit_ids(player_id);
                    self.apply_player_command(PlayerCommand::Fortify {
                        player_id,
                        unit_ids,
                        enable: explicit_enable,
                        shift_queue: shift,
                    });
                }
            }
            CommandType::Garrison => {
                let unit_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::Garrison {
                    player_id,
                    unit_ids,
                    building_id: cmd.target_entity_id,
                    shift_queue: shift,
                });
            }
            CommandType::Ungarrison => {
                self.apply_player_command(PlayerCommand::Ungarrison {
                    player_id,
                    building_id: cmd.target_entity_id,
                });
            }
            CommandType::BuildStructure => {
                if let Some(kind) = BuildingKind::from_u8(cmd.param0 as u8) {
                    let eng_id = if cmd.target_entity_id != 0 {
                        cmd.target_entity_id
                    } else {
                        self.selected_unit_ids(player_id)
                            .into_iter()
                            .find(|&id| {
                                self.units
                                    .index_of(id)
                                    .is_some_and(|i| self.units.kind[i] == UnitKind::Engineer as u8)
                            })
                            .unwrap_or(0)
                    };
                    if eng_id != 0 {
                        self.apply_player_command(PlayerCommand::BuildOrder {
                            player_id,
                            engineer_id: eng_id,
                            kind,
                            x: cmd.arg0,
                            z: cmd.arg1,
                            shift_queue: shift,
                        });
                    }
                }
            }
            CommandType::RepairOrAssist => {
                let engineer_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::RepairOrAssist {
                    player_id,
                    engineer_ids,
                    building_id: cmd.target_entity_id,
                    shift_queue: shift,
                });
            }
            CommandType::CollectScrap => {
                let engineer_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::CollectScrap {
                    player_id,
                    engineer_ids,
                    scrap_id: cmd.target_entity_id,
                    x: cmd.arg0,
                    z: cmd.arg1,
                    radius: if cmd.arg2 > 1.0 { cmd.arg2 } else { 24.0 },
                    shift_queue: shift,
                });
            }
            CommandType::SetEngineerAuto => {
                let engineer_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::EngineerAutoMode {
                    player_id,
                    engineer_ids,
                    auto_repair: (cmd.param0 & 1) != 0,
                    auto_reclaim: (cmd.param0 & 2) != 0,
                    reclaim_center_x: cmd.arg0,
                    reclaim_center_z: cmd.arg1,
                    reclaim_radius: if cmd.arg2 > 1.0 { cmd.arg2 } else { 24.0 },
                });
            }
            CommandType::QueueUnit => {
                if let Some(kind) = UnitKind::from_u8(cmd.param0 as u8) {
                    let bid = if cmd.target_entity_id != 0 {
                        cmd.target_entity_id
                    } else {
                        self.selected_building_id
                    };
                    self.apply_player_command(PlayerCommand::QueueUnit {
                        player_id,
                        building_id: bid,
                        kind,
                    });
                }
            }
            CommandType::CancelQueue => {
                let bid = if cmd.target_entity_id != 0 {
                    cmd.target_entity_id
                } else {
                    self.selected_building_id
                };
                self.apply_player_command(PlayerCommand::CancelQueue {
                    player_id,
                    building_id: bid,
                    slot: cmd.param0 as usize,
                });
            }
            CommandType::SetRally => {
                let bid = if cmd.target_entity_id != 0 {
                    cmd.target_entity_id
                } else {
                    self.selected_building_id
                };
                self.apply_player_command(PlayerCommand::SetRally {
                    player_id,
                    building_id: bid,
                    x: cmd.arg0,
                    z: cmd.arg1,
                });
            }
            CommandType::ReturnToHelipad => {
                let heli_ids = self.selected_unit_ids(player_id);
                self.apply_player_command(PlayerCommand::HelipadReload {
                    player_id,
                    heli_ids,
                    helipad_id: cmd.target_entity_id,
                    shift_queue: shift,
                });
            }
            CommandType::ResetDemo => {
                let seed = if cmd.param0 == 0 {
                    42
                } else {
                    cmd.param0 as u64
                };
                let count = if cmd.target_entity_id == 0 {
                    DEFAULT_DEMO_UNITS
                } else {
                    cmd.target_entity_id as usize
                };
                *self = generate_phase0_demo(seed, count);
            }
            CommandType::StartSkirmish => {
                let seed = if cmd.param0 == 0 {
                    42
                } else {
                    cmd.param0 as u64
                };
                let packed = cmd.target_entity_id;
                let players = ((packed & 0xFF) as u8).max(2);
                let teams = (((packed >> 8) & 0xFF) as u8).max(2);
                let cfg = if cmd.arg0 >= 64.0 && cmd.arg1 >= 64.0 {
                    MatchConfig::symmetric_sized(
                        seed,
                        players,
                        teams,
                        cmd.arg0.round() as u32,
                        cmd.arg1.round() as u32,
                    )
                } else {
                    MatchConfig::symmetric(seed, players, teams)
                };
                *self = World::new_match(cfg);
            }
            CommandType::HoldFire => {
                let explicit_enable = match cmd.param0 {
                    1 => Some(true),
                    2 => Some(false),
                    _ => None,
                };
                let mut unit_ids = self.selected_unit_ids(player_id);
                // If no field units are selected and a garrisoned Civilian Building is selected,
                // apply Hold-Fire cleanly to owned garrisoned Infantry inside it!
                if unit_ids.is_empty() && self.selected_building_id != 0 {
                    if let Some(bi) = self.buildings.index_of(self.selected_building_id) {
                        unit_ids = self.buildings.garrison_units[bi].clone();
                    }
                }
                self.set_hold_fire(player_id, &unit_ids, explicit_enable);
            }
            CommandType::RepairUnit => {
                let engineer_ids = self.selected_unit_ids(player_id);
                self.order_repair_unit(player_id, &engineer_ids, cmd.target_entity_id, shift);
            }
            CommandType::RepairAtBuilding => {
                let unit_ids = self.selected_unit_ids(player_id);
                self.order_repair_at_building(player_id, &unit_ids, cmd.target_entity_id, shift);
            }
            CommandType::EjectDocked => {
                let bid = if cmd.target_entity_id != 0 {
                    cmd.target_entity_id
                } else {
                    self.selected_building_id
                };
                self.eject_docked_unit(player_id, bid);
            }
            CommandType::ArtilleryCall => {
                self.call_artillery(player_id, cmd.arg0, cmd.arg1);
            }
            CommandType::SmokeCall => {
                self.call_smoke(player_id, cmd.arg0, cmd.arg1);
            }
            CommandType::MapPing => {
                if let Some(kind) = MapPingKind::from_u8(cmd.param0 as u8) {
                    self.push_map_ping(player_id, kind, cmd.arg0, cmd.arg1);
                }
            }
        }
    }

    fn issue_demo_move_to_selected(
        &mut self,
        dest_x: f32,
        dest_z: f32,
        facing_rad: f32,
        spacing: f32,
        use_formation: bool,
    ) {
        let mut selected_indices = Vec::new();
        for (i, &flag) in self.units.flags.iter().enumerate() {
            if (flag & UNIT_FLAG_SELECTED) != 0 {
                selected_indices.push(i);
            }
        }
        let count = selected_indices.len();
        if count == 0 {
            return;
        }

        let step = if spacing > 0.5 { spacing } else { 2.4 };
        let cols = ((count as f32).sqrt().ceil() as usize).max(1);
        let right_x = -facing_rad.sin();
        let right_z = facing_rad.cos();
        let back_x = -facing_rad.cos();
        let back_z = -facing_rad.sin();

        let max_x = self.terrain.width as f32 - 3.0;
        let max_z = self.terrain.height as f32 - 3.0;

        for (slot, &unit_idx) in selected_indices.iter().enumerate() {
            let kind = UnitKind::from_u8(self.units.kind[unit_idx]).unwrap_or(UnitKind::Infantry);
            let (ox, oz) = if use_formation {
                let row = slot / cols;
                let col = slot % cols;
                let lateral = (col as f32 - (cols.saturating_sub(1) as f32) * 0.5) * step;
                let depth = (row as f32) * step;
                (
                    lateral * right_x + depth * back_x,
                    lateral * right_z + depth * back_z,
                )
            } else {
                let row = slot / cols;
                let col = slot % cols;
                (
                    (col as f32 - (cols.saturating_sub(1) as f32) * 0.5) * step,
                    (row as f32) * step,
                )
            };

            let raw_x = (dest_x + ox).clamp(3.0, max_x);
            let raw_z = (dest_z + oz).clamp(3.0, max_z);
            let (tx, tz) = if kind.is_air() {
                (raw_x, raw_z)
            } else {
                self.terrain.find_nearest_passable(kind, raw_x, raw_z, 12)
            };

            self.units.target_x[unit_idx] = tx;
            self.units.target_z[unit_idx] = tz;
            self.units.has_manual_order[unit_idx] = 1;
            self.units.flags[unit_idx] &= !UNIT_FLAG_FORTIFIED;
        }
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

    fn step_demo_mode(&mut self) {
        let n = self.units.len();
        if self.unit_step_scratch.len() != n {
            self.unit_step_scratch.resize(n, UnitStepOut::default());
        }

        compute_demo_unit_steps(
            &self.units,
            &self.terrain,
            self.tick,
            &mut self.unit_step_scratch,
        );

        let mut tracer_budget: usize = 16;
        for i in 0..n {
            let out = self.unit_step_scratch[i];
            self.units.pos_x[i] = out.pos_x;
            self.units.pos_y[i] = out.pos_y;
            self.units.pos_z[i] = out.pos_z;
            self.units.vel_x[i] = out.vel_x;
            self.units.vel_z[i] = out.vel_z;
            self.units.hull_heading[i] = out.hull_heading;
            self.units.turret_heading[i] = out.turret_heading;
            self.units.target_x[i] = out.target_x;
            self.units.target_z[i] = out.target_z;
            self.units.flags[i] = out.flags;
            self.units.has_manual_order[i] = out.has_manual_order;

            if out.spawn_tracer && tracer_budget > 0 && self.projectiles.len() < 512 {
                tracer_budget -= 1;
                let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                let (proj_kind, speed, max_age, muzzle_y) = match kind {
                    UnitKind::Tank => (ProjectileKind::TankShell, 44.0, 0.45, 0.85),
                    UnitKind::Helicopter => {
                        if self.units.rocket_count[i] > 0 {
                            (ProjectileKind::HeliRocket, 36.0, 0.55, -0.35)
                        } else {
                            (ProjectileKind::HeliGunTracer, 58.0, 0.28, -0.35)
                        }
                    }
                    UnitKind::Infantry => (ProjectileKind::RifleTracer, 64.0, 0.22, 0.55),
                    UnitKind::Engineer => continue,
                };
                let dir_x = out.turret_heading.cos();
                let dir_z = out.turret_heading.sin();
                let vel_y = match proj_kind {
                    ProjectileKind::HeliRocket => -4.5,
                    ProjectileKind::HeliGunTracer => -8.0,
                    _ => 0.4,
                };
                self.projectiles.spawn(
                    out.pos_x + dir_x * 0.9,
                    out.pos_y + muzzle_y,
                    out.pos_z + dir_z * 0.9,
                    dir_x * speed,
                    vel_y,
                    dir_z * speed,
                    proj_kind,
                    self.units.team[i],
                    max_age,
                );
            }
        }

        step_demo_projectiles(&mut self.projectiles, &self.terrain);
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

    /// Firm iterative physical separation (ground layer & air layer independently).
    ///
    /// - Resolves unit-unit overlaps over `iterations` relaxation passes using the spatial hash.
    /// - Preserves Tank crush (moving Tanks do NOT separate away from unfortified enemy Infantry/Engineers).
    /// - Fortified Infantry have zero displacement weight (immovable sandbags).
    /// - Reloading Helicopters have zero displacement weight so waiting Helicopters orbit cleanly.
    /// - Clamps every ground displacement to `terrain.is_passable` so separation NEVER pushes
    ///   a Tank into Forest/Water/Cliff or any unit into a Building footprint.
    fn resolve_iterative_separation(&mut self, iterations: usize) {
        let n = self.units.len();
        if n <= 1 {
            return;
        }
        let min_b = 2.0_f32;
        let max_x = self.terrain.width as f32 - 2.0;
        let max_z = self.terrain.height as f32 - 2.0;
        let sim_time = (self.tick as f32) * SIM_TICK_DT;

        self.sep_push_x.resize(n, 0.0);
        self.sep_push_z.resize(n, 0.0);

        for _iter in 0..iterations {
            self.spatial.rebuild_units_only(&self.units);
            self.sep_push_x.fill(0.0);
            self.sep_push_z.fill(0.0);
            let push_x = &mut self.sep_push_x;
            let push_z = &mut self.sep_push_z;

            for i in 0..n {
                let fi = self.units.flags[i];
                if (fi & UNIT_FLAG_ALIVE) == 0
                    || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                {
                    continue;
                }
                let kind_i = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                let ri = kind_i.radius();
                let xi = self.units.pos_x[i];
                let zi = self.units.pos_z[i];
                let i_air = kind_i.is_air();
                let i_fort = (fi & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;
                let i_moving = (fi & UNIT_FLAG_MOVING) != 0;
                let i_reloading = i_air && self.units.reload_progress[i] > 0.0;
                let i_immovable = i_fort || i_reloading;

                let query_r = (ri + 1.35) * 1.52;
                let mut resolve_pair = |j: usize| {
                    if j <= i {
                        return;
                    }
                    let fj = self.units.flags[j];
                    if (fj & UNIT_FLAG_ALIVE) == 0
                        || (fj & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                    {
                        return;
                    }
                    let j_fort = (fj & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;
                    let j_reloading = i_air && self.units.reload_progress[j] > 0.0;
                    let j_immovable = j_fort || j_reloading;
                    // Fast skip for fortified-vs-fortified pairs (huge speedup in 120-unit entrenched blobs!)
                    if i_immovable && j_immovable {
                        return;
                    }
                    let kind_j =
                        UnitKind::from_u8(self.units.kind[j]).unwrap_or(UnitKind::Infantry);
                    let rj = kind_j.radius();
                    let j_moving = (fj & UNIT_FLAG_MOVING) != 0;
                    let same_team = self.units.team[i] == self.units.team[j];

                    // Preserve Tank Crush: do NOT push a moving Tank away from unfortified enemy Infantry/Engineer!
                    if !i_air && !same_team {
                        let i_crushes_j = kind_i == UnitKind::Tank
                            && i_moving
                            && matches!(kind_j, UnitKind::Infantry | UnitKind::Engineer)
                            && !j_fort;
                        let j_crushes_i = kind_j == UnitKind::Tank
                            && j_moving
                            && matches!(kind_i, UnitKind::Infantry | UnitKind::Engineer)
                            && !i_fort;
                        if i_crushes_j || j_crushes_i {
                            return;
                        }
                    }

                    // Generous, readable spacing between friendly units while keeping enemy contact crisp
                    let sep_mult = if same_team {
                        if kind_i == UnitKind::Tank && kind_j == UnitKind::Tank {
                            1.38
                        } else {
                            1.42
                        }
                    } else {
                        1.12
                    };
                    let min_dist = (ri + rj) * sep_mult;
                    let dx = self.units.pos_x[j] - xi;
                    let dz = self.units.pos_z[j] - zi;
                    let d_sq = dx * dx + dz * dz;
                    if d_sq >= min_dist * min_dist {
                        return;
                    }

                    let (nx, nz, dist) = if d_sq > 1e-6 {
                        let d = d_sq.sqrt();
                        (dx / d, dz / d, d)
                    } else {
                        let ang = ((self.units.ids[i].wrapping_mul(2654435761)
                            ^ self.units.ids[j].wrapping_mul(40503))
                            % 360) as f32
                            * (TAU / 360.0);
                        (ang.cos(), ang.sin(), 0.0)
                    };

                    let pen = min_dist - dist;
                    // Gentle relaxation on micro-contacts prevents separation ping-pong vibration
                    let relax = if same_team && pen < 0.14 { 0.50 } else { 0.85 };
                    let overlap = pen * relax;
                    let (wi, wj) = if i_fort || i_reloading {
                        if j_fort || j_reloading {
                            (0.0, 0.0)
                        } else {
                            (0.0, 1.0)
                        }
                    } else if j_fort || j_reloading {
                        (1.0, 0.0)
                    } else if i_moving && !j_moving {
                        if kind_i == UnitKind::Tank
                            && matches!(kind_j, UnitKind::Infantry | UnitKind::Engineer)
                            && same_team
                        {
                            // Allied foot soldiers step smoothly aside for rolling friendly armor
                            (0.25, 0.75)
                        } else {
                            (0.72, 0.28)
                        }
                    } else if !i_moving && j_moving {
                        if kind_j == UnitKind::Tank
                            && matches!(kind_i, UnitKind::Infantry | UnitKind::Engineer)
                            && same_team
                        {
                            (0.75, 0.25)
                        } else {
                            (0.28, 0.72)
                        }
                    } else {
                        (0.5, 0.5)
                    };

                    push_x[i] -= nx * overlap * wi;
                    push_z[i] -= nz * overlap * wi;
                    push_x[j] += nx * overlap * wj;
                    push_z[j] += nz * overlap * wj;
                };

                if i_air {
                    self.spatial
                        .for_each_air_unit(xi, zi, query_r, &mut resolve_pair);
                } else {
                    self.spatial
                        .for_each_ground_unit(xi, zi, query_r, &mut resolve_pair);
                }
            }

            // Apply clamped displacements strictly respecting terrain & building passability
            let mut any_moved = false;
            for i in 0..n {
                let mut dx = self.sep_push_x[i];
                let mut dz = self.sep_push_z[i];
                let mag_sq = dx * dx + dz * dz;
                if mag_sq < 1e-7 {
                    continue;
                }
                let mag = mag_sq.sqrt();
                let max_step = 1.25_f32;
                if mag > max_step {
                    dx *= max_step / mag;
                    dz *= max_step / mag;
                }

                let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                let ox = self.units.pos_x[i];
                let oz = self.units.pos_z[i];
                let nx = (ox + dx).clamp(min_b, max_x);
                let nz = (oz + dz).clamp(min_b, max_z);
                let margin = kind.footprint_clearance_margin();

                if kind.is_air()
                    || is_unit_footprint_fully_clear(
                        &self.terrain,
                        &self.buildings,
                        &self.spatial,
                        kind,
                        nx,
                        nz,
                        margin,
                    )
                {
                    self.units.pos_x[i] = nx;
                    self.units.pos_z[i] = nz;
                    any_moved = true;
                } else if is_unit_footprint_fully_clear(
                    &self.terrain,
                    &self.buildings,
                    &self.spatial,
                    kind,
                    nx,
                    oz,
                    margin,
                ) {
                    self.units.pos_x[i] = nx;
                    any_moved = true;
                } else if is_unit_footprint_fully_clear(
                    &self.terrain,
                    &self.buildings,
                    &self.spatial,
                    kind,
                    ox,
                    nz,
                    margin,
                ) {
                    self.units.pos_z[i] = nz;
                    any_moved = true;
                } else {
                    // Half-step along displacement if full step grazed a bank or wall
                    let hx = (ox + dx * 0.5).clamp(min_b, max_x);
                    let hz = (oz + dz * 0.5).clamp(min_b, max_z);
                    if is_unit_footprint_fully_clear(
                        &self.terrain,
                        &self.buildings,
                        &self.spatial,
                        kind,
                        hx,
                        hz,
                        margin,
                    ) {
                        self.units.pos_x[i] = hx;
                        self.units.pos_z[i] = hz;
                        any_moved = true;
                    }
                }
            }
            if !any_moved {
                break;
            }
        }

        // Refresh Y elevation / hover altitude after final separation pass
        for i in 0..n {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0 || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            let ground_y = self
                .terrain
                .sample_height(self.units.pos_x[i], self.units.pos_z[i]);
            self.units.pos_y[i] = if kind.is_air() {
                ground_y.max(0.0)
                    + HELI_HOVER_ALTITUDE
                    + 0.22 * (sim_time * 2.4 + self.units.phase[i]).sin()
            } else {
                ground_y
            };
        }
    }

    /// Gently nudges any ground unit whose 8-point footprint violates impassable terrain or a
    /// building AABB (e.g., from legacy checkpoints or newly placed structures) back onto legal ground.
    fn resolve_footprint_clearance(&mut self) {
        let n = self.units.len();
        let min_b = 2.0_f32;
        let max_x = self.terrain.width as f32 - 2.0;
        let max_z = self.terrain.height as f32 - 2.0;

        for i in 0..n {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0 || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            if kind.is_air() {
                continue;
            }
            let r = kind.radius();
            let mut px = self.units.pos_x[i];
            let mut pz = self.units.pos_z[i];

            if is_unit_footprint_fully_clear(
                &self.terrain,
                &self.buildings,
                &self.spatial,
                kind,
                px,
                pz,
                0.0,
            ) {
                continue;
            }

            let margin = kind.footprint_clearance_margin();
            for _ in 0..4 {
                let (tx, tz, t_viol) =
                    self.terrain
                        .footprint_clearance_vector(kind, px, pz, r + margin);
                let (bx, bz, b_viol) = building_aabb_clearance_vector(
                    &self.buildings,
                    &self.spatial,
                    px,
                    pz,
                    r + margin,
                );
                if t_viol == 0 && b_viol == 0 {
                    break;
                }
                let vx = tx + bx;
                let vz = tz + bz;
                let vlen = (vx * vx + vz * vz).sqrt();
                if vlen > 1e-4 {
                    px = (px + (vx / vlen) * 0.45).clamp(min_b, max_x);
                    pz = (pz + (vz / vlen) * 0.45).clamp(min_b, max_z);
                    if is_unit_footprint_fully_clear(
                        &self.terrain,
                        &self.buildings,
                        &self.spatial,
                        kind,
                        px,
                        pz,
                        0.0,
                    ) {
                        break;
                    }
                } else {
                    break;
                }
            }

            if !is_unit_footprint_fully_clear(
                &self.terrain,
                &self.buildings,
                &self.spatial,
                kind,
                px,
                pz,
                0.0,
            ) {
                (px, pz) = self.find_footprint_clear_pos(kind, px, pz, margin, 6);
            }

            self.units.pos_x[i] = px;
            self.units.pos_z[i] = pz;
            self.units.pos_y[i] = self.terrain.sample_height(px, pz);
        }
    }

    /// Updates continuous per-tick motion telemetry after movement, separation, and footprint clearance.
    fn record_motion_telemetry(&mut self) {
        const THRASH_RAD: f32 = 1.919_862_2; // 110 degrees
        let n = self.units.len().min(self.prev_pos_scratch.len());
        for i in 0..n {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0 || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            let (prev_x, prev_z) = self.prev_pos_scratch[i];
            let cur_x = self.units.pos_x[i];
            let cur_z = self.units.pos_z[i];
            let step_dist = ((cur_x - prev_x).powi(2) + (cur_z - prev_z).powi(2)).sqrt();

            // 1. Arc length accumulation for path tortuosity
            if step_dist > 1e-4 {
                self.units.motion_arc_len[i] += step_dist;
            }

            let active_move = matches!(
                self.units.order_queue[i].front(),
                Some(UnitOrder::Move { .. } | UnitOrder::FormationSlot { .. })
            );
            let immobile = (fi & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;

            // 2. Angular thrash detection: hull heading reversal > 110° within 0.5 s (10 ticks)
            //    (skip Infantry & Helicopters actively locking hull facing onto combat targets).
            let combat_aim_locked = matches!(kind, UnitKind::Infantry | UnitKind::Helicopter)
                && self.units.no_target_ticks[i] < 12;
            if active_move && !immobile && !combat_aim_locked && (fi & UNIT_FLAG_MOVING) != 0 {
                let hull = self.units.hull_heading[i];
                let hist_len = self.units.heading_hist_len[i] as usize;
                let mut thrashed = false;
                for &prev_h in self.units.heading_hist[i].iter().take(hist_len) {
                    if wrap_angle(hull - prev_h).abs() > THRASH_RAD {
                        thrashed = true;
                        break;
                    }
                }
                if thrashed {
                    self.motion_angular_thrash_events =
                        self.motion_angular_thrash_events.saturating_add(1);
                    self.units.heading_hist_len[i] = 0;
                    self.units.heading_hist_head[i] = 0;
                } else {
                    let head = self.units.heading_hist_head[i] as usize;
                    self.units.heading_hist[i][head] = hull;
                    self.units.heading_hist_head[i] = ((head + 1) % 10) as u8;
                    if hist_len < 10 {
                        self.units.heading_hist_len[i] = (hist_len + 1) as u8;
                    }
                }
            } else {
                self.units.heading_hist_len[i] = 0;
                self.units.heading_hist_head[i] = 0;
            }

            // 3. Mid-transit stutter ticks: active mover far from target dropping to near-zero speed
            let actively_fighting =
                self.units.weapon_cd[i] > 0.0 || self.units.secondary_cd[i] > 0.0;
            let yielding = self
                .unit_step_scratch
                .get(i)
                .is_some_and(|o| o.yielding_to_ally);
            if active_move
                && !actively_fighting
                && !yielding
                && !immobile
                && self.units.motion_arc_len[i] > 0.5
            {
                let gx = self.units.target_x[i] - cur_x;
                let gz = self.units.target_z[i] - cur_z;
                if gx * gx + gz * gz > 20.25 {
                    let expected_step = kind.move_speed() * SIM_TICK_DT;
                    if step_dist < expected_step * 0.10 {
                        self.motion_stutter_ticks = self.motion_stutter_ticks.saturating_add(1);
                    }
                }
            }

            // 4. Chokepoint (river/bridge) crossings completed
            if !kind.is_air() {
                let on_br = self.terrain.is_on_bridge_deck(cur_x, cur_z)
                    || self.terrain.cell_at_world(cur_x, cur_z) == TerrainCell::Bridge;
                if on_br {
                    if self.units.on_bridge[i] == 0 {
                        self.units.on_bridge[i] = 1;
                        self.units.bridge_entry_x[i] = cur_x;
                        self.units.bridge_entry_z[i] = cur_z;
                    }
                } else if self.units.on_bridge[i] != 0 {
                    let bx = cur_x - self.units.bridge_entry_x[i];
                    let bz = cur_z - self.units.bridge_entry_z[i];
                    if bx * bx + bz * bz >= 16.0 {
                        self.motion_chokepoint_crossings =
                            self.motion_chokepoint_crossings.saturating_add(1);
                    }
                    self.units.on_bridge[i] = 0;
                }
            }
        }
    }

    fn prepare_order_targets_and_flow_fields(&mut self) {
        let mut ff_requests: Vec<(NavLayer, f32, f32)> = Vec::new();

        for i in 0..self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) == 0
                || (self.units.flags[i] & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);

            // Auto-repair / Auto-reclaim idle Engineers
            if kind == UnitKind::Engineer && self.units.order_queue[i].is_empty() {
                let team = self.units.team[i];
                let px = self.units.pos_x[i];
                let pz = self.units.pos_z[i];

                if self.units.auto_repair[i] != 0 {
                    // Priority 1: damaged/under-construction friendly production buildings
                    // Priority 2: damaged friendly-garrisoned Civilian Buildings (< 2/3 HP)
                    let mut best_prod_bldg: Option<(f32, u32)> = None;
                    let mut best_civ_bldg: Option<(f32, u32)> = None;
                    self.spatial
                        .for_each_building(px, pz, ENGINEER_AUTO_REPAIR_RADIUS, |bi| {
                            let Some(cap_hp) = self.building_repair_cap_for_team(bi, team) else {
                                return;
                            };
                            let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                                .unwrap_or(BuildingKind::Barracks);
                            let under_const =
                                (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0;
                            let needs_work = if bkind.is_civilian() {
                                self.buildings.hp[bi] < cap_hp - 0.5
                            } else {
                                under_const || self.buildings.hp[bi] < cap_hp - 1.0
                            };
                            if needs_work {
                                let d_sq = (self.buildings.pos_x[bi] - px).powi(2)
                                    + (self.buildings.pos_z[bi] - pz).powi(2);
                                if bkind.is_civilian() {
                                    if best_civ_bldg.is_none_or(|b| d_sq < b.0) {
                                        best_civ_bldg = Some((d_sq, self.buildings.ids[bi]));
                                    }
                                } else if best_prod_bldg.is_none_or(|b| d_sq < b.0) {
                                    best_prod_bldg = Some((d_sq, self.buildings.ids[bi]));
                                }
                            }
                        });
                    if let Some((_, bid)) = best_prod_bldg.or(best_civ_bldg) {
                        self.units.order_queue[i]
                            .push_back(UnitOrder::RepairOrAssist { building_id: bid });
                    } else {
                        // Priority 3: nearby damaged friendly Tanks (< 50% HP)
                        let mut best_tank: Option<(f32, u32)> = None;
                        self.spatial.for_each_ground_unit(
                            px,
                            pz,
                            ENGINEER_AUTO_REPAIR_RADIUS,
                            |ti| {
                                if ti == i || self.units.team[ti] != team {
                                    return;
                                }
                                let tf = self.units.flags[ti];
                                if (tf & UNIT_FLAG_ALIVE) == 0
                                    || (tf & UNIT_FLAG_DOCKED) != 0
                                    || self.units.kind[ti] != UnitKind::Tank as u8
                                {
                                    return;
                                }
                                let cap_hp =
                                    self.units.max_hp[ti] * ENGINEER_TANK_REPAIR_HP_CAP_RATIO;
                                if self.units.hp[ti] < cap_hp - 0.5 {
                                    let d_sq = (self.units.pos_x[ti] - px).powi(2)
                                        + (self.units.pos_z[ti] - pz).powi(2);
                                    if best_tank.is_none_or(|b| d_sq < b.0) {
                                        best_tank = Some((d_sq, self.units.ids[ti]));
                                    }
                                }
                            },
                        );
                        if let Some((_, tid)) = best_tank {
                            self.units.order_queue[i]
                                .push_back(UnitOrder::RepairUnit { unit_id: tid });
                        }
                    }
                }

                if self.units.order_queue[i].is_empty() && self.units.auto_reclaim[i] != 0 {
                    let rcx = self.units.reclaim_center_x[i];
                    let rcz = self.units.reclaim_center_z[i];
                    let rad = self.units.reclaim_radius[i];
                    let mut best_scrap: Option<(f32, u32)> = None;
                    self.spatial.for_each_scrap(rcx, rcz, rad, |si| {
                        if !self.fow.is_scrap_visible_to_team(&self.scrap, si, team) {
                            return;
                        }
                        let d_sq = (self.scrap.pos_x[si] - px).powi(2)
                            + (self.scrap.pos_z[si] - pz).powi(2);
                        if best_scrap.is_none_or(|b| d_sq < b.0) {
                            best_scrap = Some((d_sq, self.scrap.ids[si]));
                        }
                    });
                    if let Some((_, sid)) = best_scrap {
                        self.units.order_queue[i]
                            .push_back(UnitOrder::CollectScrap { scrap_id: sid });
                    }
                }
            }

            let Some(order) = self.units.order_queue[i].front().copied() else {
                self.units.target_x[i] = self.units.pos_x[i];
                self.units.target_z[i] = self.units.pos_z[i];
                continue;
            };

            let goal = match order {
                UnitOrder::Move { x, z } => Some((x, z)),
                UnitOrder::FormationSlot { x, z, .. } => Some((x, z)),
                UnitOrder::Build { x, z, .. } => Some((x, z)),
                UnitOrder::AttackEntity { target_id } => {
                    if let Some(ti) = self.units.index_of(target_id) {
                        let tf = self.units.flags[ti];
                        if (tf & UNIT_FLAG_ALIVE) != 0 && (tf & UNIT_FLAG_DOCKED) == 0 {
                            Some((self.units.pos_x[ti], self.units.pos_z[ti]))
                        } else {
                            self.units.order_queue[i].pop_front();
                            None
                        }
                    } else if let Some(bi) = self.buildings.index_of(target_id) {
                        if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0 {
                            Some((self.buildings.pos_x[bi], self.buildings.pos_z[bi]))
                        } else {
                            self.units.order_queue[i].pop_front();
                            None
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                        None
                    }
                }
                UnitOrder::Garrison { building_id } => {
                    if let Some(bi) = self.buildings.index_of(building_id) {
                        let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                            .unwrap_or(BuildingKind::Barracks);
                        let alive = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0;
                        let cap = bkind.garrison_capacity() as usize;
                        let my_team = self.units.team[i];
                        let bx = self.buildings.pos_x[bi];
                        let bz = self.buildings.pos_z[bi];
                        let d_sq =
                            (bx - self.units.pos_x[i]).powi(2) + (bz - self.units.pos_z[i]).powi(2);
                        let mut friendly_inside = false;
                        let mut enemy_inside = false;
                        let mut enemy_revealed = false;
                        for &uid in &self.buildings.garrison_units[bi] {
                            if let Some(oi) = self.units.index_of(uid) {
                                if self.units.team[oi] == my_team {
                                    friendly_inside = true;
                                } else {
                                    enemy_inside = true;
                                    if (self.units.flags[oi] & UNIT_FLAG_REVEALED) != 0 {
                                        enemy_revealed = true;
                                    }
                                }
                            }
                        }
                        let full = self.buildings.garrison_units[bi].len() >= cap;
                        let enter_r = (self.buildings.footprint_x[bi]
                            .max(self.buildings.footprint_z[bi])
                            as f32)
                            * 0.5
                            + 3.0;
                        let probe_r = enter_r + 2.0;
                        let known_blocked = !alive
                            || !bkind.is_civilian()
                            || (friendly_inside && full)
                            || (enemy_inside && enemy_revealed)
                            || (d_sq <= probe_r * probe_r && (full || enemy_inside));
                        if known_blocked {
                            self.units.order_queue[i].pop_front();
                            self.units.flags[i] &= !UNIT_FLAG_MOVING;
                            self.units.stuck_ticks[i] = 0;
                            None
                        } else {
                            Some((bx, bz))
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                        self.units.flags[i] &= !UNIT_FLAG_MOVING;
                        self.units.stuck_ticks[i] = 0;
                        None
                    }
                }
                UnitOrder::RepairOrAssist { building_id } => {
                    if let Some(bi) = self.buildings.index_of(building_id) {
                        let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                            .unwrap_or(BuildingKind::Barracks);
                        let my_team = self.units.team[i];
                        let alive = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0;
                        let valid = if !alive {
                            false
                        } else if bkind.is_oil_derrick() {
                            self.buildings.team[bi] != my_team
                        } else if let Some(cap_hp) = self.building_repair_cap_for_team(bi, my_team)
                        {
                            if bkind.is_civilian() {
                                self.buildings.hp[bi] < cap_hp - 0.05
                            } else {
                                true
                            }
                        } else {
                            false
                        };
                        if valid {
                            Some((self.buildings.pos_x[bi], self.buildings.pos_z[bi]))
                        } else {
                            self.units.order_queue[i].pop_front();
                            None
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                        None
                    }
                }
                UnitOrder::RepairUnit { unit_id } => {
                    if let Some(ti) = self.units.index_of(unit_id) {
                        let tf = self.units.flags[ti];
                        let cap_hp = self.units.max_hp[ti] * ENGINEER_TANK_REPAIR_HP_CAP_RATIO;
                        if (tf & UNIT_FLAG_ALIVE) != 0
                            && (tf & UNIT_FLAG_DOCKED) == 0
                            && self.units.kind[ti] == UnitKind::Tank as u8
                            && self.units.team[ti] == self.units.team[i]
                            && self.units.hp[ti] < cap_hp - 0.05
                        {
                            Some((self.units.pos_x[ti], self.units.pos_z[ti]))
                        } else {
                            self.units.order_queue[i].pop_front();
                            None
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                        None
                    }
                }
                UnitOrder::RepairAtBuilding { building_id } => {
                    if let Some(bi) = self.buildings.index_of(building_id) {
                        let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                            .unwrap_or(BuildingKind::Factory);
                        let valid_bldg = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                            && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                            && self.buildings.team[bi] == self.units.team[i];
                        if !valid_bldg {
                            self.units.order_queue[i].pop_front();
                            None
                        } else if bkind == BuildingKind::Factory {
                            let door_dir = if self.buildings.team[bi] == 1 {
                                -1.0_f32
                            } else {
                                1.0_f32
                            };
                            let dx = (self.buildings.pos_x[bi] + door_dir * 4.35)
                                .clamp(2.5, self.terrain.width as f32 - 2.5);
                            let dz = self.buildings.pos_z[bi]
                                .clamp(2.5, self.terrain.height as f32 - 2.5);
                            Some((dx, dz))
                        } else {
                            Some((self.buildings.pos_x[bi], self.buildings.pos_z[bi]))
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                        None
                    }
                }
                UnitOrder::CollectScrap { scrap_id } => {
                    if let Some(si) = self.scrap.index_of(scrap_id) {
                        Some((self.scrap.pos_x[si], self.scrap.pos_z[si]))
                    } else {
                        self.units.order_queue[i].pop_front();
                        None
                    }
                }
                UnitOrder::AreaCollectScrap {
                    center_x,
                    center_z,
                    radius,
                } => {
                    let team = self.units.team[i];
                    let px = self.units.pos_x[i];
                    let pz = self.units.pos_z[i];
                    let mut best: Option<(f32, f32, f32, u32)> = None;
                    self.spatial
                        .for_each_scrap(center_x, center_z, radius, |si| {
                            if !self.fow.is_scrap_visible_to_team(&self.scrap, si, team) {
                                return;
                            }
                            let d_sq = (self.scrap.pos_x[si] - px).powi(2)
                                + (self.scrap.pos_z[si] - pz).powi(2);
                            if best.is_none_or(|b| d_sq < b.0) {
                                best = Some((
                                    d_sq,
                                    self.scrap.pos_x[si],
                                    self.scrap.pos_z[si],
                                    self.scrap.ids[si],
                                ));
                            }
                        });
                    if let Some((_, sx, sz, sid)) = best {
                        self.units.order_queue[i]
                            .push_front(UnitOrder::CollectScrap { scrap_id: sid });
                        Some((sx, sz))
                    } else {
                        Some((center_x, center_z))
                    }
                }
                UnitOrder::HelipadReload { helipad_id } => {
                    if let Some(bi) = self.buildings.index_of(helipad_id) {
                        Some((self.buildings.pos_x[bi], self.buildings.pos_z[bi]))
                    } else {
                        self.units.order_queue[i].pop_front();
                        None
                    }
                }
                UnitOrder::Fortify { .. } => None,
            };

            if let Some((gx, gz)) = goal {
                self.units.target_x[i] = gx;
                self.units.target_z[i] = gz;
                let dist_sq =
                    (gx - self.units.pos_x[i]).powi(2) + (gz - self.units.pos_z[i]).powi(2);
                if dist_sq > 9.0 {
                    if let Some(layer) = NavLayer::for_unit(kind) {
                        ff_requests.push((layer, gx, gz));
                    }
                }
            } else {
                self.units.target_x[i] = self.units.pos_x[i];
                self.units.target_z[i] = self.units.pos_z[i];
            }
        }

        // Pass all requests into bucket-deduplicated LRU flow-field cache (zero thrashing)
        self.flow_fields
            .ensure_fields(&self.terrain, &ff_requests, self.tick);
    }

    fn step_unit_mechanics(&mut self, dt: f32) {
        // Reset per-tick engineer work counters and building service flags
        self.buildings.engineers_working.fill(0);
        for bi in 0..self.buildings.len() {
            self.buildings.flags[bi] &= !(BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT);
            // Reclaim any leaked Factory/Helipad slot whose previous occupant moved away, cancelled
            // its service order, finished repair/reload, or died (prevents permanent lockouts!).
            let slot_uid = self.buildings.reloading_heli_id[bi];
            if slot_uid != 0 && !self.is_building_service_slot_occupied(bi) {
                let bid = self.buildings.ids[bi];
                if let Some(ui) = self.units.index_of(slot_uid) {
                    if (self.units.flags[ui] & UNIT_FLAG_DOCKED) != 0
                        && self.units.docked_building_id[ui] == bid
                    {
                        self.eject_docked_unit_internal(ui, bi, false);
                    }
                }
                self.buildings.reloading_heli_id[bi] = 0;
            }
        }
        for f in &mut self.scrap.flags {
            *f &= !SCRAP_FLAG_SALVAGING;
        }
        // Per-building cooperative Oil Derrick capture tallies: (eng_count[team], last_owner[team], owner_mask[team])
        let mut derrick_caps: Vec<([u8; MAX_TEAMS], [u8; MAX_TEAMS], [u32; MAX_TEAMS])> =
            vec![([0u8; MAX_TEAMS], [0u8; MAX_TEAMS], [0u32; MAX_TEAMS]); self.buildings.len()];
        // Per-building repairing Engineer owner IDs (for continuous 18% credit cost deduction)
        let mut bldg_repair_owners: Vec<Vec<u8>> = vec![Vec::new(); self.buildings.len()];
        // Per-Tank field repairing Engineer owner IDs (for cooperative 28 HP/s repair capped at 50% HP)
        let mut tank_repair_owners: Vec<(usize, Vec<u8>)> = Vec::new();

        let mut i = 0;
        while i < self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) == 0 {
                i += 1;
                continue;
            }
            self.units.flags[i] &= !UNIT_FLAG_WORKING;
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);

            // Clear stale Helicopter reload progress whenever not actively holding a dock/reload order
            if kind == UnitKind::Helicopter
                && !matches!(
                    self.units.order_queue[i].front(),
                    Some(UnitOrder::HelipadReload { .. } | UnitOrder::RepairAtBuilding { .. })
                )
            {
                self.units.reload_progress[i] = 0.0;
            }

            // Belt-and-suspenders supply & visibility invariant (tick-131697 audit):
            // 1. If a unit is marked DOCKED without a valid alive building actively holding its slot
            //    and matching dock order, eject it immediately so no unit is ever invisibly stuck!
            if (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0 {
                let uid = self.units.ids[i];
                let bid = self.units.docked_building_id[i];
                let has_dock_ord = matches!(
                    self.units.order_queue[i].front(),
                    Some(UnitOrder::HelipadReload { .. } | UnitOrder::RepairAtBuilding { .. })
                );
                let valid_slot = bid != 0
                    && self.buildings.index_of(bid).is_some_and(|bi| {
                        (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                            && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                            && self.buildings.reloading_heli_id[bi] == uid
                    });
                if !has_dock_ord || !valid_slot {
                    self.eject_docked_unit_by_index(i, false);
                }
            }

            // 2. If a unit is marked GARRISONED without a valid alive civilian building referencing it,
            //    immediately un-garrison it onto passable ground so no invisible ghost leaks supply!
            if (self.units.flags[i] & UNIT_FLAG_GARRISONED) != 0 {
                let uid = self.units.ids[i];
                let gbid = self.units.garrison_building_id[i];
                let valid_garr = gbid != 0
                    && self.buildings.index_of(gbid).is_some_and(|bi| {
                        (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                            && BuildingKind::from_u8(self.buildings.kind[bi])
                                .is_some_and(BuildingKind::is_civilian)
                            && self.buildings.garrison_units[bi].contains(&uid)
                    });
                if !valid_garr {
                    let (ex, ez) = self.find_clear_unit_spawn(
                        UnitKind::Infantry,
                        self.units.team[i],
                        self.units.pos_x[i],
                        self.units.pos_z[i],
                    );
                    self.units.pos_x[i] = ex;
                    self.units.pos_z[i] = ez;
                    self.units.pos_y[i] = self.terrain.sample_height(ex, ez);
                    self.units.target_x[i] = ex;
                    self.units.target_z[i] = ez;
                    self.units.garrison_building_id[i] = 0;
                    self.units.flags[i] &= !(UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH);
                }
            }

            // 1. Infantry slow passive HP healing (ground & garrisoned: 1.0 HP/s after 10.0 s out of combat,
            //    strictly capped at 65% of max_hp without ever lowering HP if already >= 65%)
            if kind == UnitKind::Infantry {
                self.units.time_since_damaged[i] =
                    (self.units.time_since_damaged[i] + dt).min(60.0);
                let regen_cap = self.units.max_hp[i] * INFANTRY_REGEN_MAX_HP_RATIO;
                if self.units.time_since_damaged[i] >= INFANTRY_REGEN_DELAY_SEC
                    && self.units.hp[i] > 0.0
                    && self.units.hp[i] < regen_cap
                {
                    self.units.hp[i] =
                        (self.units.hp[i] + INFANTRY_REGEN_HP_PER_SEC * dt).min(regen_cap);
                }
            }

            // 2. Infantry Fortify transition timer
            if kind == UnitKind::Infantry && (self.units.flags[i] & UNIT_FLAG_FORTIFYING) != 0 {
                self.units.fortify_timer[i] -= dt;
                if self.units.fortify_timer[i] <= 0.0 {
                    self.units.fortify_timer[i] = 0.0;
                    self.units.flags[i] &= !UNIT_FLAG_FORTIFYING;
                    if self.units.fortify_target[i] == 1 {
                        self.units.flags[i] |= UNIT_FLAG_FORTIFIED;
                        self.counters.fortifies_completed += 1;
                    } else {
                        self.units.flags[i] &= !UNIT_FLAG_FORTIFIED;
                    }
                }
            }

            let Some(order) = self.units.order_queue[i].front().copied() else {
                i += 1;
                continue;
            };

            // A queued order can reach the front after the unit has dug in.
            if order_requires_unfortified(&order) {
                self.set_fortify_target(i, false);
            }

            match order {
                UnitOrder::Fortify { enable } => {
                    if kind == UnitKind::Infantry {
                        self.set_fortify_target(i, enable);
                    }
                    self.units.order_queue[i].pop_front();
                }
                UnitOrder::Garrison { building_id } => {
                    if kind == UnitKind::Infantry
                        && (self.units.flags[i] & UNIT_FLAG_GARRISONED) == 0
                    {
                        if let Some(bi) = self.buildings.index_of(building_id) {
                            let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                                .unwrap_or(BuildingKind::CivilianSmall);
                            let alive = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0;
                            let cap = bkind.garrison_capacity() as usize;
                            let my_team = self.units.team[i];
                            let d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[i]).powi(2)
                                + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2);
                            let mut friendly_inside = false;
                            let mut enemy_inside = false;
                            for &uid in &self.buildings.garrison_units[bi] {
                                if let Some(oi) = self.units.index_of(uid) {
                                    if self.units.team[oi] == my_team {
                                        friendly_inside = true;
                                    } else {
                                        enemy_inside = true;
                                    }
                                }
                            }
                            let full = self.buildings.garrison_units[bi].len() >= cap;
                            let enter_r = (self.buildings.footprint_x[bi]
                                .max(self.buildings.footprint_z[bi])
                                as f32)
                                * 0.5
                                + 3.0;
                            let probe_r = enter_r + 2.0;
                            if !alive || !bkind.is_civilian() || (friendly_inside && full) {
                                self.units.order_queue[i].pop_front();
                                self.units.flags[i] &= !UNIT_FLAG_MOVING;
                                self.units.stuck_ticks[i] = 0;
                            } else if d_sq <= enter_r * enter_r {
                                if !enemy_inside && !full {
                                    let uid = self.units.ids[i];
                                    self.buildings.garrison_units[bi].push(uid);
                                    self.buildings.garrison_count[bi] =
                                        self.buildings.garrison_units[bi].len() as u8;
                                    self.units.garrison_building_id[i] = building_id;
                                    self.units.pos_x[i] = self.buildings.pos_x[bi];
                                    self.units.pos_z[i] = self.buildings.pos_z[bi];
                                    self.units.vel_x[i] = 0.0;
                                    self.units.vel_z[i] = 0.0;
                                    self.units.flags[i] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;
                                    self.units.flags[i] &= !(UNIT_FLAG_MOVING
                                        | UNIT_FLAG_FORTIFIED
                                        | UNIT_FLAG_FORTIFYING);
                                    self.units.fortify_target[i] = 0;
                                    self.units.fortify_timer[i] = 0.0;
                                    self.counters.garrisons_entered += 1;
                                } else {
                                    self.units.flags[i] &= !UNIT_FLAG_MOVING;
                                }
                                self.units.stuck_ticks[i] = 0;
                                self.units.order_queue[i].pop_front();
                            } else if d_sq <= probe_r * probe_r && (full || enemy_inside) {
                                self.units.flags[i] &= !UNIT_FLAG_MOVING;
                                self.units.stuck_ticks[i] = 0;
                                self.units.order_queue[i].pop_front();
                            }
                        } else {
                            self.units.flags[i] &= !UNIT_FLAG_MOVING;
                            self.units.stuck_ticks[i] = 0;
                            self.units.order_queue[i].pop_front();
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                    }
                }
                UnitOrder::Build { kind: bkind, x, z } => {
                    // DESIGN.md Section 3: site is NOT reserved or paid until Engineer arrives!
                    let (fx, fz) = bkind.footprint();
                    let build_trigger_r = (fx.max(fz) as f32) * 0.5 + 3.2;
                    let d_sq =
                        (x - self.units.pos_x[i]).powi(2) + (z - self.units.pos_z[i]).powi(2);
                    if d_sq <= build_trigger_r * build_trigger_r {
                        let owner = self.units.owner[i];
                        let team = self.units.team[i];
                        let cost = bkind.credit_cost() as f32;
                        let can_afford = self
                            .players
                            .get(owner as usize)
                            .is_some_and(|p| p.credits >= cost);

                        if can_afford && self.can_place_building_at_for_team(bkind, x, z, team) {
                            self.players[owner as usize].credits -= cost;
                            let bid = self.spawn_match_building(bkind, team, owner, x, z, 0.05);
                            // Ensure Engineer stands cleanly outside the building's collision & pushout envelope
                            let emargin = UnitKind::Engineer.footprint_clearance_margin() + 0.25;
                            let ux = self.units.pos_x[i];
                            let uz = self.units.pos_z[i];
                            if !self.terrain.is_unit_footprint_passable(
                                UnitKind::Engineer,
                                ux,
                                uz,
                                emargin,
                            ) || !is_clear_of_building_aabbs_scan(
                                &self.buildings,
                                ux,
                                uz,
                                UnitKind::Engineer.radius() + emargin,
                            ) {
                                let (ex, ez) = self.find_footprint_clear_pos(
                                    UnitKind::Engineer,
                                    ux,
                                    uz,
                                    emargin,
                                    6,
                                );
                                self.units.pos_x[i] = ex;
                                self.units.pos_z[i] = ez;
                                self.units.pos_y[i] = self.terrain.sample_height(ex, ez);
                            }
                            // Halt cleanly facing the newly started construction site (zero vibration!)
                            let bx_now = self.units.pos_x[i];
                            let bz_now = self.units.pos_z[i];
                            self.units.vel_x[i] = 0.0;
                            self.units.vel_z[i] = 0.0;
                            self.units.hull_heading[i] = (z - bz_now).atan2(x - bx_now);
                            self.units.flags[i] =
                                (self.units.flags[i] & !UNIT_FLAG_MOVING) | UNIT_FLAG_WORKING;
                            self.units.order_queue[i].pop_front();
                            self.units.order_queue[i]
                                .push_front(UnitOrder::RepairOrAssist { building_id: bid });
                        } else {
                            // Blocked or insufficient funds upon arrival -> order fails cleanly, no charge
                            self.units.order_queue[i].pop_front();
                        }
                    }
                }
                UnitOrder::RepairOrAssist { building_id } => {
                    if let Some(bi) = self.buildings.index_of(building_id) {
                        let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                            .unwrap_or(BuildingKind::Barracks);
                        if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                            self.units.order_queue[i].pop_front();
                        } else if bkind.is_oil_derrick() {
                            let my_team = self.units.team[i];
                            if self.buildings.team[bi] == my_team {
                                // Already captured by our team -> order complete!
                                self.units.order_queue[i].pop_front();
                            } else {
                                let d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[i]).powi(2)
                                    + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2);
                                let reach = (self.buildings.footprint_x[bi]
                                    .max(self.buildings.footprint_z[bi])
                                    as f32)
                                    * 0.65
                                    + 3.2;
                                if d_sq <= reach * reach {
                                    self.units.flags[i] |= UNIT_FLAG_WORKING;
                                    let t = my_team as usize;
                                    if bi < derrick_caps.len() && t < MAX_TEAMS {
                                        let eng_owner = self.units.owner[i];
                                        derrick_caps[bi].0[t] =
                                            derrick_caps[bi].0[t].saturating_add(1);
                                        derrick_caps[bi].1[t] = eng_owner;
                                        if (eng_owner as usize) < MAX_PLAYERS {
                                            derrick_caps[bi].2[t] |= 1u32 << eng_owner;
                                        }
                                    }
                                }
                            }
                        } else if let Some(cap_hp) =
                            self.building_repair_cap_for_team(bi, self.units.team[i])
                        {
                            let under_const =
                                (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0;
                            let done_threshold = if bkind.is_civilian() { 0.05 } else { 0.5 };
                            if !under_const && self.buildings.hp[bi] >= cap_hp - done_threshold {
                                self.units.order_queue[i].pop_front();
                            } else {
                                let d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[i]).powi(2)
                                    + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2);
                                let reach = (self.buildings.footprint_x[bi]
                                    .max(self.buildings.footprint_z[bi])
                                    as f32)
                                    * 0.65
                                    + 3.2;
                                if d_sq <= reach * reach {
                                    self.units.flags[i] |= UNIT_FLAG_WORKING;
                                    self.buildings.engineers_working[bi] =
                                        self.buildings.engineers_working[bi].saturating_add(1);
                                    if bi < bldg_repair_owners.len() {
                                        bldg_repair_owners[bi].push(self.units.owner[i]);
                                    }
                                }
                            }
                        } else {
                            self.units.order_queue[i].pop_front();
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                    }
                }
                UnitOrder::RepairUnit { unit_id } => {
                    if kind == UnitKind::Engineer {
                        if let Some(ti) = self.units.index_of(unit_id) {
                            let tf = self.units.flags[ti];
                            let cap_hp = self.units.max_hp[ti] * ENGINEER_TANK_REPAIR_HP_CAP_RATIO;
                            let valid = (tf & UNIT_FLAG_ALIVE) != 0
                                && (tf & UNIT_FLAG_DOCKED) == 0
                                && self.units.kind[ti] == UnitKind::Tank as u8
                                && self.units.team[ti] == self.units.team[i]
                                && self.units.hp[ti] < cap_hp - 0.05;
                            if !valid {
                                self.units.order_queue[i].pop_front();
                            } else {
                                let d_sq = (self.units.pos_x[ti] - self.units.pos_x[i]).powi(2)
                                    + (self.units.pos_z[ti] - self.units.pos_z[i]).powi(2);
                                if d_sq <= 3.9 * 3.9 {
                                    self.units.flags[i] |= UNIT_FLAG_WORKING;
                                    let eng_owner = self.units.owner[i];
                                    if let Some((_, owners)) =
                                        tank_repair_owners.iter_mut().find(|(idx, _)| *idx == ti)
                                    {
                                        owners.push(eng_owner);
                                    } else {
                                        tank_repair_owners.push((ti, vec![eng_owner]));
                                    }
                                }
                            }
                        } else {
                            self.units.order_queue[i].pop_front();
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                    }
                }
                UnitOrder::CollectScrap { scrap_id } => {
                    if let Some(si) = self.scrap.index_of(scrap_id) {
                        if (self.scrap.flags[si] & SCRAP_FLAG_ACTIVE) == 0 {
                            self.units.salvage_progress[i] = 0.0;
                            self.units.order_queue[i].pop_front();
                        } else {
                            let d_sq = (self.scrap.pos_x[si] - self.units.pos_x[i]).powi(2)
                                + (self.scrap.pos_z[si] - self.units.pos_z[i]).powi(2);
                            if d_sq <= 3.5 * 3.5 {
                                self.units.flags[i] |= UNIT_FLAG_WORKING;
                                self.scrap.flags[si] |= SCRAP_FLAG_SALVAGING;
                                self.units.salvage_progress[i] += dt;
                                if self.units.salvage_progress[i] >= ENGINEER_SALVAGE_SEC {
                                    let val = self.scrap.credit_value[si];
                                    let owner = self.units.owner[i];
                                    if let Some(ps) = self.players.get_mut(owner as usize) {
                                        ps.credits += val as f32;
                                        ps.total_scrap_collected += val as u32;
                                    }
                                    self.fx.credit_popups.push(CreditPopupEvent {
                                        pos: [
                                            self.scrap.pos_x[si],
                                            self.scrap.pos_y[si] + 1.0,
                                            self.scrap.pos_z[si],
                                        ],
                                        amount: val as f32,
                                        player_id: owner,
                                        team: self.units.team[i],
                                        source: CREDIT_SOURCE_SCRAP,
                                    });
                                    self.scrap.flags[si] &= !SCRAP_FLAG_ACTIVE;
                                    self.counters.scrap_collected += 1;
                                    self.units.salvage_progress[i] = 0.0;
                                    self.units.order_queue[i].pop_front();
                                }
                            }
                        }
                    } else {
                        self.units.salvage_progress[i] = 0.0;
                        self.units.order_queue[i].pop_front();
                    }
                }
                UnitOrder::HelipadReload { helipad_id } => {
                    if kind == UnitKind::Helicopter {
                        if let Some(bi) = self.buildings.index_of(helipad_id) {
                            let pad_ok = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                                && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                                && self.buildings.team[bi] == self.units.team[i]
                                && self.buildings.kind[bi] == BuildingKind::Helipad as u8;
                            if !pad_ok {
                                if (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0 {
                                    self.eject_docked_unit_by_index(i, false);
                                }
                                self.units.reload_progress[i] = 0.0;
                                self.units.order_queue[i].pop_front();
                            } else {
                                let uid = self.units.ids[i];
                                let already_docked = (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0
                                    && self.units.docked_building_id[i] == helipad_id
                                    && self.buildings.reloading_heli_id[bi] == uid;
                                let d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[i]).powi(2)
                                    + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2);
                                let dock_r_sq =
                                    Self::HELIPAD_DOCK_RADIUS * Self::HELIPAD_DOCK_RADIUS;

                                if already_docked || d_sq <= dock_r_sq {
                                    let needs_rockets =
                                        self.units.rocket_count[i] < HELI_MAX_ROCKETS;
                                    let needs_hp = self.unit_needs_hp_repair(i);
                                    if !needs_rockets && !needs_hp {
                                        if already_docked {
                                            self.units.hp[i] = self.units.max_hp[i];
                                            self.eject_docked_unit_internal(i, bi, true);
                                        } else {
                                            self.units.reload_progress[i] = 0.0;
                                            self.units.flags[i] &= !UNIT_FLAG_LOW_AMMO;
                                            self.units.order_queue[i].pop_front();
                                        }
                                    } else {
                                        let cur_slot = self.buildings.reloading_heli_id[bi];
                                        let slot_free = cur_slot == 0
                                            || cur_slot == uid
                                            || !self.is_building_service_slot_occupied(bi);
                                        if slot_free {
                                            // Enter Helipad hangar bay (one at a time, UNIT_FLAG_DOCKED)
                                            self.buildings.reloading_heli_id[bi] = uid;
                                            self.buildings.flags[bi] |= BLDG_FLAG_RELOADING_HELI;
                                            self.units.docked_building_id[i] = helipad_id;
                                            self.units.flags[i] |= UNIT_FLAG_DOCKED;
                                            self.units.flags[i] &= !(UNIT_FLAG_MOVING
                                                | UNIT_FLAG_SHOOTING
                                                | UNIT_FLAG_LOF_BLOCKED);
                                            self.units.pos_x[i] = self.buildings.pos_x[bi];
                                            self.units.pos_z[i] = self.buildings.pos_z[bi];
                                            self.units.vel_x[i] = 0.0;
                                            self.units.vel_z[i] = 0.0;

                                            // Reload rockets if < 8
                                            if needs_rockets {
                                                self.units.reload_progress[i] += dt;
                                                if self.units.reload_progress[i]
                                                    >= HELIPAD_RELOAD_SEC
                                                {
                                                    self.units.rocket_count[i] = HELI_MAX_ROCKETS;
                                                    self.units.flags[i] &= !UNIT_FLAG_LOW_AMMO;
                                                    self.units.reload_progress[i] = 0.0;
                                                    self.counters.heli_reloads_completed += 1;
                                                }
                                            }
                                            // Repair HP at 50 HP/s to 100% HP (18% cost, 50% speed if broke)
                                            if needs_hp {
                                                self.buildings.flags[bi] |=
                                                    BLDG_FLAG_REPAIRING_UNIT;
                                                let owner = self.units.owner[i];
                                                let max_hp = self.units.max_hp[i];
                                                let missing = (max_hp - self.units.hp[i]).max(0.0);
                                                let gain = apply_paid_repair_hp(
                                                    &mut self.players,
                                                    owner,
                                                    UnitKind::Helicopter.credit_cost(),
                                                    max_hp,
                                                    HELIPAD_REPAIR_HP_PER_SEC * dt,
                                                    missing,
                                                );
                                                self.units.hp[i] =
                                                    (self.units.hp[i] + gain).min(max_hp);
                                            }

                                            // Auto-exit once BOTH full rockets AND 100% HP
                                            let done_rockets =
                                                self.units.rocket_count[i] >= HELI_MAX_ROCKETS;
                                            let done_hp = !self.unit_needs_hp_repair(i);
                                            if done_rockets && done_hp {
                                                self.units.hp[i] = self.units.max_hp[i];
                                                self.eject_docked_unit_internal(i, bi, true);
                                            }
                                        }
                                    }
                                } else {
                                    self.units.reload_progress[i] = 0.0;
                                }
                            }
                        } else {
                            if (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0 {
                                self.eject_docked_unit_by_index(i, false);
                            }
                            self.units.reload_progress[i] = 0.0;
                            self.units.order_queue[i].pop_front();
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                    }
                }
                UnitOrder::RepairAtBuilding { building_id } => {
                    if kind == UnitKind::Tank {
                        if let Some(bi) = self.buildings.index_of(building_id) {
                            let fac_ok = (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                                && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                                && self.buildings.team[bi] == self.units.team[i]
                                && self.buildings.kind[bi] == BuildingKind::Factory as u8;
                            if !fac_ok {
                                if (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0 {
                                    self.eject_docked_unit_by_index(i, false);
                                }
                                self.units.order_queue[i].pop_front();
                            } else {
                                let uid = self.units.ids[i];
                                let already_docked = (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0
                                    && self.units.docked_building_id[i] == building_id
                                    && self.buildings.reloading_heli_id[bi] == uid;
                                let door_dir = if self.buildings.team[bi] == 1 {
                                    -1.0_f32
                                } else {
                                    1.0_f32
                                };
                                let door_x = self.buildings.pos_x[bi] + door_dir * 4.35;
                                let door_z = self.buildings.pos_z[bi];
                                let door_d_sq = (door_x - self.units.pos_x[i]).powi(2)
                                    + (door_z - self.units.pos_z[i]).powi(2);
                                let center_d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[i])
                                    .powi(2)
                                    + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2);
                                let in_entry_range =
                                    door_d_sq <= 2.75 * 2.75 || center_d_sq <= 5.6 * 5.6;

                                if already_docked || in_entry_range {
                                    let needs_hp = self.unit_needs_hp_repair(i);
                                    if !needs_hp {
                                        if already_docked {
                                            self.units.hp[i] = self.units.max_hp[i];
                                            self.eject_docked_unit_internal(i, bi, true);
                                        } else {
                                            self.units.order_queue[i].pop_front();
                                        }
                                    } else {
                                        let cur_slot = self.buildings.reloading_heli_id[bi];
                                        let slot_free = cur_slot == 0
                                            || cur_slot == uid
                                            || !self.is_building_service_slot_occupied(bi);
                                        if slot_free {
                                            // Enter Factory repair bay (one at a time, UNIT_FLAG_DOCKED)
                                            self.buildings.reloading_heli_id[bi] = uid;
                                            self.buildings.flags[bi] |= BLDG_FLAG_REPAIRING_UNIT;
                                            self.units.docked_building_id[i] = building_id;
                                            self.units.flags[i] |= UNIT_FLAG_DOCKED;
                                            self.units.flags[i] &= !(UNIT_FLAG_MOVING
                                                | UNIT_FLAG_SHOOTING
                                                | UNIT_FLAG_LOF_BLOCKED);
                                            self.units.pos_x[i] = self.buildings.pos_x[bi];
                                            self.units.pos_z[i] = self.buildings.pos_z[bi];
                                            self.units.vel_x[i] = 0.0;
                                            self.units.vel_z[i] = 0.0;

                                            // Repair Tank at 70 HP/s to 100% HP (18% cost, 50% speed if broke)
                                            let owner = self.units.owner[i];
                                            let max_hp = self.units.max_hp[i];
                                            let missing = (max_hp - self.units.hp[i]).max(0.0);
                                            let gain = apply_paid_repair_hp(
                                                &mut self.players,
                                                owner,
                                                UnitKind::Tank.credit_cost(),
                                                max_hp,
                                                FACTORY_REPAIR_HP_PER_SEC * dt,
                                                missing,
                                            );
                                            self.units.hp[i] =
                                                (self.units.hp[i] + gain).min(max_hp);

                                            if !self.unit_needs_hp_repair(i) {
                                                self.units.hp[i] = max_hp;
                                                self.eject_docked_unit_internal(i, bi, true);
                                            }
                                        }
                                    }
                                }
                            }
                        } else {
                            if (self.units.flags[i] & UNIT_FLAG_DOCKED) != 0 {
                                self.eject_docked_unit_by_index(i, false);
                            }
                            self.units.order_queue[i].pop_front();
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                    }
                }
                _ => {}
            }

            i += 1;
        }

        // Apply stacked cooperative Engineer construction & paid repair progress to buildings
        for bi in 0..self.buildings.len() {
            let eng_n = self.buildings.engineers_working[bi];
            if eng_n == 0 || (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            // Cooperative stacking with gentle diminishing returns: 1.0 + 0.7 * (n - 1)
            let work_mult = 1.0 + 0.7 * ((eng_n - 1) as f32);
            let bkind =
                BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);

            if (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0 {
                let delta_prog = (dt * work_mult) / bkind.build_time_sec().max(1.0);
                let prev = self.buildings.build_progress[bi];
                let next = (prev + delta_prog).min(1.0);
                self.buildings.build_progress[bi] = next;
                let hp_gain = (next - prev) * self.buildings.max_hp[bi];
                self.buildings.hp[bi] =
                    (self.buildings.hp[bi] + hp_gain).min(self.buildings.max_hp[bi]);
                if next >= 1.0 {
                    self.buildings.flags[bi] &= !BLDG_FLAG_UNDER_CONSTRUCTION;
                    self.counters.buildings_constructed += 1;
                }
            } else {
                let cap_hp = if bkind.is_civilian() {
                    if (self.buildings.flags[bi] & BLDG_FLAG_RUINED) != 0
                        || self.building_garrison_occupant(bi).is_none()
                    {
                        continue;
                    }
                    self.buildings.max_hp[bi] * ENGINEER_GARRISON_REPAIR_HP_CAP_RATIO
                } else {
                    self.buildings.max_hp[bi]
                };
                if self.buildings.hp[bi] < cap_hp {
                    // Geometric diminishing returns for building repair: 1st=1.0, 2nd=+0.5, 3rd=+0.25, ...
                    let repair_mult = engineer_building_repair_mult(eng_n as usize);
                    let max_hp = self.buildings.max_hp[bi];
                    let owners = &bldg_repair_owners[bi];
                    let n_contrib = owners.len().max(1) as f32;
                    let per_eng_nominal =
                        (ENGINEER_BUILDING_REPAIR_HP_PER_SEC * repair_mult * dt) / n_contrib;
                    let mut remaining = (cap_hp - self.buildings.hp[bi]).max(0.0);
                    let mut total_gain = 0.0_f32;
                    for &owner in owners {
                        if remaining <= 0.0 {
                            break;
                        }
                        let gain = apply_paid_repair_hp(
                            &mut self.players,
                            owner,
                            bkind.credit_cost(),
                            max_hp,
                            per_eng_nominal,
                            remaining,
                        );
                        total_gain += gain;
                        remaining = (remaining - gain).max(0.0);
                    }
                    self.buildings.hp[bi] = (self.buildings.hp[bi] + total_gain).min(cap_hp);
                }
            }
        }

        // Apply cooperative Engineer field repair to friendly Tanks (28 HP/s solo, capped strictly at 50% HP!)
        for (ti, owners) in tank_repair_owners {
            if ti >= self.units.len()
                || (self.units.flags[ti] & UNIT_FLAG_ALIVE) == 0
                || (self.units.flags[ti] & UNIT_FLAG_DOCKED) != 0
            {
                continue;
            }
            let max_hp = self.units.max_hp[ti];
            let cap_hp = max_hp * ENGINEER_TANK_REPAIR_HP_CAP_RATIO;
            let mut remaining = (cap_hp - self.units.hp[ti]).max(0.0);
            if remaining <= 0.0 {
                continue;
            }
            let n = owners.len().max(1);
            let work_mult = 1.0 + 0.7 * ((n - 1) as f32);
            let per_eng_nominal = (ENGINEER_TANK_REPAIR_HP_PER_SEC * work_mult * dt) / (n as f32);
            let mut total_gain = 0.0_f32;
            for &owner in &owners {
                if remaining <= 0.0 {
                    break;
                }
                let gain = apply_paid_repair_hp(
                    &mut self.players,
                    owner,
                    UnitKind::Tank.credit_cost(),
                    max_hp,
                    per_eng_nominal,
                    remaining,
                );
                total_gain += gain;
                remaining = (remaining - gain).max(0.0);
            }
            self.units.hp[ti] = (self.units.hp[ti] + total_gain).min(cap_hp);
        }

        // Apply 40-second linear cooperative Engineer capture, grace hold, decay, and +$250 bounty on Oil Derricks
        let mut any_derrick_flipped = false;
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || self.buildings.kind[bi] != BuildingKind::OilDerrick as u8
            {
                continue;
            }
            let counts = derrick_caps
                .get(bi)
                .map(|c| c.0)
                .unwrap_or([0u8; MAX_TEAMS]);
            let owners = derrick_caps
                .get(bi)
                .map(|c| c.1)
                .unwrap_or([0u8; MAX_TEAMS]);
            let owner_masks = derrick_caps
                .get(bi)
                .map(|c| c.2)
                .unwrap_or([0u32; MAX_TEAMS]);

            let mut best_team = NEUTRAL_ID;
            let mut best_cnt = 0u8;
            let mut second_cnt = 0u8;
            for (t, &cnt) in counts.iter().enumerate() {
                if cnt == 0 || (t as u8) == self.buildings.team[bi] {
                    continue;
                }
                if cnt > best_cnt {
                    second_cnt = best_cnt;
                    best_cnt = cnt;
                    best_team = t as u8;
                } else if cnt > second_cnt {
                    second_cnt = cnt;
                }
            }

            if best_cnt > second_cnt {
                let net_eng = (best_cnt - second_cnt) as f32;
                let delta = (net_eng * dt) / OIL_DERRICK_CAPTURE_SEC;
                let cur_team = self.buildings.capture_team[bi];
                let mut cur_prog = self.buildings.capture_progress[bi];

                if cur_team != NEUTRAL_ID && cur_team != best_team && cur_prog > 0.0 {
                    // Unwind opposing team's partial capture progress first
                    cur_prog -= delta;
                    if cur_prog <= 0.0 {
                        self.buildings.capture_team[bi] = best_team;
                        self.buildings.capture_progress[bi] = (-cur_prog).min(1.0);
                    } else {
                        self.buildings.capture_progress[bi] = cur_prog;
                    }
                } else {
                    self.buildings.capture_team[bi] = best_team;
                    self.buildings.capture_progress[bi] = (cur_prog + delta).min(1.0);
                }
                self.buildings.capture_hold_ticks[bi] = OIL_DERRICK_CAPTURE_HOLD_TICKS;

                if self.buildings.capture_team[bi] == best_team
                    && self.buildings.capture_progress[bi] >= 1.0 - 1e-6
                {
                    let prev_team = self.buildings.team[bi];
                    let bx = self.buildings.pos_x[bi];
                    let by = self.buildings.pos_y[bi];
                    let bz = self.buildings.pos_z[bi];
                    self.buildings.team[bi] = best_team;
                    self.buildings.owner[bi] = owners[best_team as usize];
                    self.buildings.capture_team[bi] = NEUTRAL_ID;
                    self.buildings.capture_progress[bi] = 0.0;
                    self.buildings.capture_hold_ticks[bi] = 0;
                    self.counters.derricks_captured =
                        self.counters.derricks_captured.saturating_add(1);
                    any_derrick_flipped = true;

                    // Award one-time +$250 capture bounty split evenly across distinct contributing owners
                    let mask = owner_masks[best_team as usize];
                    let n_distinct = mask.count_ones();
                    if n_distinct > 0 {
                        let share = OIL_DERRICK_CAPTURE_BOUNTY / (n_distinct as f32);
                        for pid in 0..MAX_PLAYERS {
                            if (mask & (1u32 << pid)) != 0 {
                                if let Some(ps) = self.players.get_mut(pid) {
                                    ps.credits += share;
                                }
                                self.fx.credit_popups.push(CreditPopupEvent {
                                    pos: [bx, by + 2.5, bz],
                                    amount: share,
                                    player_id: pid as u8,
                                    team: best_team,
                                    source: CREDIT_SOURCE_DERRICK_BOUNTY,
                                });
                            }
                        }
                    } else {
                        let fallback_owner = owners[best_team as usize];
                        if let Some(ps) = self.players.get_mut(fallback_owner as usize) {
                            ps.credits += OIL_DERRICK_CAPTURE_BOUNTY;
                        }
                        self.fx.credit_popups.push(CreditPopupEvent {
                            pos: [bx, by + 2.5, bz],
                            amount: OIL_DERRICK_CAPTURE_BOUNTY,
                            player_id: fallback_owner,
                            team: best_team,
                            source: CREDIT_SOURCE_DERRICK_BOUNTY,
                        });
                    }

                    // Emit tactical alerts for capturing team (and previous owning team if stolen)
                    self.fx.alerts.push(TacticalAlertEvent {
                        pos: [bx, by, bz],
                        alert_kind: ALERT_KIND_DERRICK_CAPTURED,
                        team: best_team,
                        player_id: NEUTRAL_ID,
                    });
                    if prev_team != NEUTRAL_ID && prev_team != best_team {
                        self.fx.alerts.push(TacticalAlertEvent {
                            pos: [bx, by, bz],
                            alert_kind: ALERT_KIND_DERRICK_CAPTURED,
                            team: prev_team,
                            player_id: NEUTRAL_ID,
                        });
                    }
                }
            } else if best_cnt > 0 {
                // Contested tie: hold current progress without decaying
                self.buildings.capture_hold_ticks[bi] = OIL_DERRICK_CAPTURE_HOLD_TICKS;
            } else if self.buildings.capture_progress[bi] > 0.0 {
                if self.buildings.capture_hold_ticks[bi] > 0 {
                    self.buildings.capture_hold_ticks[bi] -= 1;
                } else {
                    let decayed = (self.buildings.capture_progress[bi]
                        - OIL_DERRICK_CAPTURE_DECAY_PER_SEC * dt)
                        .max(0.0);
                    self.buildings.capture_progress[bi] = decayed;
                    if decayed <= 0.0 {
                        self.buildings.capture_team[bi] = NEUTRAL_ID;
                    }
                }
            } else {
                self.buildings.capture_team[bi] = NEUTRAL_ID;
            }

            if self.buildings.capture_team[bi] != NEUTRAL_ID
                && self.buildings.capture_progress[bi] > 0.0
            {
                self.buildings.flags[bi] |= BLDG_FLAG_CAPTURING;
            } else {
                self.buildings.flags[bi] &= !BLDG_FLAG_CAPTURING;
            }
        }

        if any_derrick_flipped {
            self.refresh_team_derrick_incomes();
        }
    }

    /// Synchronizes every active player's `passive_income_per_sec` with their team's owned
    /// Oil Derricks scaled sub-linearly by team size (`+3 cr/s` 1v1, `+2 cr/s` 2v2–4v4, `+1 cr/s` 5v5+).
    pub fn refresh_team_derrick_incomes(&mut self) {
        let mut derricks_by_team = [0u32; MAX_TEAMS];
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || self.buildings.kind[bi] != BuildingKind::OilDerrick as u8
            {
                continue;
            }
            let t = self.buildings.team[bi] as usize;
            if t < MAX_TEAMS {
                derricks_by_team[t] += 1;
            }
        }
        let mut team_sizes = [0usize; MAX_TEAMS];
        for p in &self.players {
            if p.passive_income_per_sec > 0.0 && p.base_passive_income_per_sec > 0.0 {
                let t = p.team_id as usize;
                if t < MAX_TEAMS {
                    team_sizes[t] += 1;
                }
            }
        }
        for p in &mut self.players {
            if p.passive_income_per_sec <= 0.0 || p.base_passive_income_per_sec <= 0.0 {
                p.derrick_income_bonus = 0.0;
                continue;
            }
            let t = p.team_id as usize;
            let bonus = if t < MAX_TEAMS {
                let per_derrick = oil_derrick_income_per_player(team_sizes[t].max(1));
                (derricks_by_team[t] as f32) * per_derrick
            } else {
                0.0
            };
            p.derrick_income_bonus = bonus;
            p.passive_income_per_sec = p.base_passive_income_per_sec + bonus;
        }
    }

    fn step_stealth_and_fow(&mut self, dt: f32) {
        // Decay firing reveal timers and check close proximity stealth detection
        let det_sq = STEALTH_DETECT_RADIUS * STEALTH_DETECT_RADIUS;
        for i in 0..self.units.len() {
            let flags = self.units.flags[i];
            if (flags & UNIT_FLAG_ALIVE) == 0 {
                continue;
            }
            if self.units.reveal_timer[i] > 0.0 {
                self.units.reveal_timer[i] = (self.units.reveal_timer[i] - dt).max(0.0);
            }

            let is_stealth = (flags & (UNIT_FLAG_STEALTH | UNIT_FLAG_GARRISONED)) != 0;
            if is_stealth {
                let px = self.units.pos_x[i];
                let pz = self.units.pos_z[i];
                let my_team = self.units.team[i];
                let mut enemy_close = false;

                self.spatial
                    .for_each_ground_unit(px, pz, STEALTH_DETECT_RADIUS + 0.5, |oi| {
                        if enemy_close || oi == i || self.units.team[oi] == my_team {
                            return;
                        }
                        let d_sq = (self.units.pos_x[oi] - px).powi(2)
                            + (self.units.pos_z[oi] - pz).powi(2);
                        if d_sq <= det_sq {
                            enemy_close = true;
                        }
                    });
                if !enemy_close {
                    self.spatial
                        .for_each_air_unit(px, pz, STEALTH_DETECT_RADIUS + 0.5, |oi| {
                            if enemy_close || self.units.team[oi] == my_team {
                                return;
                            }
                            let d_sq = (self.units.pos_x[oi] - px).powi(2)
                                + (self.units.pos_z[oi] - pz).powi(2);
                            if d_sq <= det_sq {
                                enemy_close = true;
                            }
                        });
                }

                if enemy_close || self.units.reveal_timer[i] > 0.0 {
                    self.units.flags[i] |= UNIT_FLAG_REVEALED;
                } else {
                    self.units.flags[i] &= !UNIT_FLAG_REVEALED;
                }
            } else {
                self.units.flags[i] &= !UNIT_FLAG_REVEALED;
            }
        }

        // Decay active smoke clouds before FoW update so vision restores cleanly at exact expiration
        if !self.smoke_clouds.is_empty() {
            self.smoke_clouds.retain_mut(|c| {
                c.remaining_sec -= dt;
                c.remaining_sec > 1e-3
            });
        }

        // Parallel per-team FoW update (with smoke LoS blocking) + sticky last-seen Civilian Buildings (#27)
        self.fow.update_with_smoke(
            &self.terrain,
            &self.units,
            &self.buildings,
            &self.smoke_clouds,
        );
        self.update_last_seen_civilian_buildings();
        self.fow.write_to_tile_grid(
            self.local_team_id,
            &mut self.terrain.fow,
            self.terrain.width,
            self.terrain.height,
        );
    }

    fn step_combat(&mut self) {
        let n = self.units.len();
        if self.combat_aim_scratch.len() != n {
            self.combat_aim_scratch.resize(n, None);
        }

        let units = &self.units;
        let buildings = &self.buildings;
        let spatial = &self.spatial;
        let fow = &self.fow;
        let terrain = &self.terrain;
        let smoke_clouds = &self.smoke_clouds;
        let tick = self.tick;

        #[cfg(feature = "parallel")]
        {
            self.combat_aim_scratch
                .par_iter_mut()
                .enumerate()
                .for_each(|(i, slot)| {
                    let forced = match units.order_queue[i].front() {
                        Some(UnitOrder::AttackEntity { target_id }) => *target_id,
                        _ => 0,
                    };
                    *slot = acquire_and_plan_fire_detailed(
                        i,
                        tick,
                        units,
                        buildings,
                        spatial,
                        fow,
                        Some(terrain),
                        smoke_clouds,
                        forced,
                    );
                });
        }

        #[cfg(not(feature = "parallel"))]
        {
            for (i, slot) in self.combat_aim_scratch.iter_mut().enumerate() {
                let forced = match units.order_queue[i].front() {
                    Some(UnitOrder::AttackEntity { target_id }) => *target_id,
                    _ => 0,
                };
                *slot = acquire_and_plan_fire_detailed(
                    i,
                    tick,
                    units,
                    buildings,
                    spatial,
                    fow,
                    Some(terrain),
                    smoke_clouds,
                    forced,
                );
            }
        }

        // Update turret/aim headings (#4 Tank turret reset ONLY while moving, #17 Tank turn-in-place
        // toward target when stopped, Helicopter retreat nose-lock, and LOF-blocked indicator)
        // & gather deterministic fire batch
        let mut actions: Vec<FireAction> = Vec::new();
        for i in 0..n {
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            let speed_sq = self.units.vel_x[i] * self.units.vel_x[i]
                + self.units.vel_z[i] * self.units.vel_z[i];
            let is_moving_fast = speed_sq > 0.25 * 0.25;

            if let Some(plan) = self.combat_aim_scratch[i] {
                let aim_angle = plan.aim_angle;
                if plan.lof_blocked {
                    self.units.flags[i] |= UNIT_FLAG_LOF_BLOCKED;
                } else {
                    self.units.flags[i] &= !UNIT_FLAG_LOF_BLOCKED;
                }
                self.units.last_combat_aim[i] = aim_angle;

                if kind == UnitKind::Tank {
                    self.units.no_target_ticks[i] = 0;
                    // Stopped Tanks keep hull facing fixed and rotate ONLY their turret toward enemies.
                    self.units.turret_heading[i] = turn_toward(
                        self.units.turret_heading[i],
                        aim_angle,
                        kind.turret_turn_rate() * SIM_TICK_DT,
                    );
                } else if kind == UnitKind::Infantry {
                    self.units.no_target_ticks[i] = 0;
                    // Infantry always face their combat target even when walking backwards or strafing!
                    self.units.hull_heading[i] = aim_angle;
                    self.units.turret_heading[i] = aim_angle;
                } else if kind == UnitKind::Helicopter {
                    // Release nose-lock on retreat: if player ordered Move/Formation strictly > 90°
                    // away from combat target (or actively flying > 130° away), let the Helicopter
                    // turn forward and flee at full 10.5 speed instead of reverse-crawling at 45%!
                    let retreating = match self.units.order_queue[i].front().copied() {
                        Some(UnitOrder::Move { x, z } | UnitOrder::FormationSlot { x, z, .. }) => {
                            let dx = x - self.units.pos_x[i];
                            let dz = z - self.units.pos_z[i];
                            if dx * dx + dz * dz > 2.25 {
                                let ang_diff = wrap_angle(dz.atan2(dx) - aim_angle).abs();
                                if self.units.heli_retreat_mode[i] != 0 || ang_diff > 2.27 {
                                    self.units.heli_retreat_mode[i] = 1;
                                    true
                                } else {
                                    false
                                }
                            } else {
                                self.units.heli_retreat_mode[i] = 0;
                                false
                            }
                        }
                        _ => {
                            self.units.heli_retreat_mode[i] = 0;
                            false
                        }
                    };
                    if retreating {
                        self.units.no_target_ticks[i] = self.units.no_target_ticks[i].max(12);
                    } else {
                        self.units.no_target_ticks[i] = 0;
                        // Helicopters rotate their nose (`hull_heading`) smoothly toward their target
                        // to align rockets (±9°) and chin gun (±22.5°) while hovering or strafing!
                        let new_h = turn_toward(
                            self.units.hull_heading[i],
                            aim_angle,
                            kind.hull_turn_rate() * SIM_TICK_DT,
                        );
                        self.units.hull_heading[i] = new_h;
                        self.units.turret_heading[i] = new_h;
                    }
                } else {
                    self.units.no_target_ticks[i] = 0;
                    self.units.turret_heading[i] = aim_angle;
                }
                if let Some(act) = plan.action {
                    actions.push(act);
                }
            } else {
                self.units.flags[i] &= !UNIT_FLAG_LOF_BLOCKED;
                if kind == UnitKind::Tank {
                    // #4: Moving Tanks reset turret forward after 5.0 s (100 ticks) without a target;
                    // stopped Tanks that arrived at a FormationSlot smoothly recenter turret to forward
                    // hull/formation facing after 3.0 s (60 ticks) without a target; regular stopped
                    // non-formation Tanks keep holding their last combat turret aim!
                    let in_formation_rest = !is_moving_fast
                        && (self.units.formation_arrived[i] != 0
                            || matches!(
                                self.units.order_queue[i].front(),
                                Some(UnitOrder::FormationSlot { .. })
                            ));
                    if is_moving_fast {
                        self.units.no_target_ticks[i] =
                            self.units.no_target_ticks[i].saturating_add(1);
                        if self.units.no_target_ticks[i] >= 100 {
                            let hull = self.units.hull_heading[i];
                            self.units.turret_heading[i] = turn_toward(
                                self.units.turret_heading[i],
                                hull,
                                kind.turret_turn_rate() * SIM_TICK_DT,
                            );
                        }
                    } else if in_formation_rest {
                        self.units.no_target_ticks[i] =
                            self.units.no_target_ticks[i].saturating_add(1);
                        if self.units.no_target_ticks[i] >= 60 {
                            let hull = self.units.hull_heading[i];
                            self.units.turret_heading[i] = turn_toward(
                                self.units.turret_heading[i],
                                hull,
                                kind.turret_turn_rate() * SIM_TICK_DT,
                            );
                        }
                    }
                } else {
                    self.units.no_target_ticks[i] = self.units.no_target_ticks[i].saturating_add(1);
                }
            }
        }

        let alerts_before_combat = self.fx.alerts.len();

        execute_fire_actions(
            &actions,
            &mut self.units,
            &mut self.buildings,
            &mut self.projectiles,
            &self.terrain,
            &self.spatial,
            &mut self.fx,
            &mut self.counters,
        );

        self.step_pending_artillery();

        let spawned_smoke = step_ordnance_and_splash(
            &mut self.projectiles,
            &mut self.units,
            &mut self.buildings,
            &mut self.scrap,
            &self.terrain,
            &self.spatial,
            &mut self.fx,
            &mut self.counters,
            &mut self.smoke_clouds,
        );
        if spawned_smoke {
            self.fow.update_with_smoke(
                &self.terrain,
                &self.units,
                &self.buildings,
                &self.smoke_clouds,
            );
            self.fow.write_to_tile_grid(
                self.local_team_id,
                &mut self.terrain.fow,
                self.terrain.width,
                self.terrain.height,
            );
        }

        // Throttle high-frequency under-attack tactical alerts (5.0s = 100 ticks per player per type)
        if self.fx.alerts.len() > alerts_before_combat {
            const ALERT_COOLDOWN_TICKS: u32 = 100;
            let raw_tail = self.fx.alerts.split_off(alerts_before_combat);
            for ev in raw_tail {
                let pid = ev.player_id as usize;
                let keep = match ev.alert_kind {
                    ALERT_KIND_BUILDING_UNDER_ATTACK => {
                        if pid < MAX_PLAYERS
                            && (self.last_bldg_alert_tick[pid] == 0
                                || self.tick.saturating_sub(self.last_bldg_alert_tick[pid])
                                    >= ALERT_COOLDOWN_TICKS)
                        {
                            self.last_bldg_alert_tick[pid] = self.tick.max(1);
                            true
                        } else {
                            false
                        }
                    }
                    ALERT_KIND_UNIT_UNDER_ATTACK => {
                        if pid < MAX_PLAYERS
                            && (self.last_unit_alert_tick[pid] == 0
                                || self.tick.saturating_sub(self.last_unit_alert_tick[pid])
                                    >= ALERT_COOLDOWN_TICKS)
                        {
                            self.last_unit_alert_tick[pid] = self.tick.max(1);
                            true
                        } else {
                            false
                        }
                    }
                    _ => true,
                };
                if keep {
                    self.fx.alerts.push(ev);
                }
            }
        }

        cleanup_destroyed_entities(
            &mut self.units,
            &mut self.buildings,
            &mut self.scrap,
            &mut self.terrain,
            &mut self.players,
            &mut self.next_entity_id,
            &mut self.fx,
            &mut self.counters,
        );
    }

    fn step_economy_production_victory(&mut self, dt: f32) {
        // 1. Fixed passive income (+10 credits/s base + sub-linear Oil Derrick bonus) & Artillery/Smoke cooldowns
        self.refresh_team_derrick_incomes();
        for p in &mut self.players {
            p.credits += p.passive_income_per_sec * dt;
            if p.artillery_cooldown_sec > 0.0 {
                p.artillery_cooldown_sec = (p.artillery_cooldown_sec - dt).max(0.0);
            }
            if p.smoke_cooldown_sec > 0.0 {
                p.smoke_cooldown_sec = (p.smoke_cooldown_sec - dt).max(0.0);
            }
        }

        // 2. Production building queues & unit spawning (weighted supply cap)
        struct TrainedSpawn {
            bkind: BuildingKind,
            kind: UnitKind,
            team: u8,
            owner: u8,
            bx: f32,
            bz: f32,
            rx: f32,
            rz: f32,
        }
        let mut spawns: Vec<TrainedSpawn> = Vec::new();
        let mut live_supply_by_player = vec![0u32; self.players.len()];
        for ui in 0..self.units.len() {
            if (self.units.flags[ui] & UNIT_FLAG_ALIVE) != 0 {
                let o = self.units.owner[ui] as usize;
                if o < live_supply_by_player.len() {
                    let k = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry);
                    live_supply_by_player[o] += k.supply_cost();
                }
            }
        }

        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
            {
                continue;
            }
            if self.buildings.queue[bi].items.is_empty() {
                self.buildings.flags[bi] &= !BLDG_FLAG_PRODUCING;
                continue;
            }
            self.buildings.flags[bi] |= BLDG_FLAG_PRODUCING;
            let unit_kind = self.buildings.queue[bi].items[0];
            let bkind =
                BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
            let owner = self.buildings.owner[bi];
            let team = self.buildings.team[bi];

            self.buildings.queue[bi].progress_sec += dt;
            if self.buildings.queue[bi].progress_sec >= unit_kind.build_time_sec() {
                let unit_supply = unit_kind.supply_cost();
                let under_cap = self.players.get(owner as usize).is_some_and(|p| {
                    live_supply_by_player[owner as usize] + unit_supply <= p.unit_cap as u32
                });
                if under_cap {
                    live_supply_by_player[owner as usize] += unit_supply;
                    self.buildings.queue[bi].items.remove(0);
                    self.buildings.queue[bi].progress_sec = 0.0;
                    if self.buildings.queue[bi].items.is_empty() {
                        self.buildings.flags[bi] &= !BLDG_FLAG_PRODUCING;
                    }
                    // Release queued supply now; `spawn_match_unit` adds live supply immediately below
                    if let Some(ps) = self.players.get_mut(owner as usize) {
                        ps.unit_count = ps.unit_count.saturating_sub(unit_supply as u16);
                    }
                    spawns.push(TrainedSpawn {
                        bkind,
                        kind: unit_kind,
                        team,
                        owner,
                        bx: self.buildings.pos_x[bi],
                        bz: self.buildings.pos_z[bi],
                        rx: self.buildings.queue[bi].rally_x,
                        rz: self.buildings.queue[bi].rally_z,
                    });
                } else {
                    self.buildings.queue[bi].progress_sec = unit_kind.build_time_sec();
                }
            }
        }

        for TrainedSpawn {
            bkind,
            kind,
            team,
            owner,
            bx,
            bz,
            rx,
            rz,
        } in spawns
        {
            let (sx, sz, door_heading) =
                self.find_building_door_spawn(bkind, team, bx, bz, kind, team);
            let rally_dist_sq = (rx - sx).powi(2) + (rz - sz).powi(2);
            let heading = if rally_dist_sq > 4.0 {
                (rz - sz).atan2(rx - sx)
            } else {
                door_heading
            };
            let uid = self.spawn_match_unit(kind, team, owner, sx, sz, heading);
            if let Some(ui) = self.units.index_of(uid) {
                if rally_dist_sq > 4.0 {
                    // Spread rallied units into a neat 3x3 cluster around the rally point
                    let slot = (uid as usize) % 9;
                    let step = (kind.radius() * 2.6).max(1.8);
                    let ox = ((slot % 3) as f32 - 1.0) * step;
                    let oz = ((slot / 3) as f32 - 1.0) * step;
                    let raw_x = (rx + ox).clamp(2.5, self.terrain.width as f32 - 2.5);
                    let raw_z = (rz + oz).clamp(2.5, self.terrain.height as f32 - 2.5);
                    let (gx, gz) = if kind.is_air() {
                        (raw_x, raw_z)
                    } else {
                        self.terrain.find_nearest_passable(kind, raw_x, raw_z, 6)
                    };
                    self.units.order_queue[ui].push_back(UnitOrder::Move { x: gx, z: gz });
                }
            }
        }

        // 3. Automatic Engineer Respawn (DESIGN.md Section 2 + Fallback Soft-Lock Protection):
        // If a player has 0 Engineers and 0 Barracks:
        //   - First check surviving teammate Barracks (12.0s cooldown)
        //   - Fallback to any surviving friendly (own or teammate) Factory or Helipad (18.0s cooldown)
        let p_len = self.players.len();
        let mut eng_counts = vec![0u32; p_len];
        let mut own_barracks = vec![0u32; p_len];
        let mut team_barracks: Vec<Vec<usize>> = vec![Vec::new(); self.team_count as usize];
        let mut team_fallback_prod: Vec<Vec<usize>> = vec![Vec::new(); self.team_count as usize];

        for ui in 0..self.units.len() {
            if (self.units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                && self.units.kind[ui] == UnitKind::Engineer as u8
            {
                let o = self.units.owner[ui] as usize;
                if o < p_len {
                    eng_counts[o] += 1;
                }
            }
        }

        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
            {
                continue;
            }
            let bkind =
                BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
            let o = self.buildings.owner[bi] as usize;
            let t = self.buildings.team[bi] as usize;
            if bkind == BuildingKind::Barracks {
                if o < p_len {
                    own_barracks[o] += 1;
                }
                if t < team_barracks.len() {
                    team_barracks[t].push(bi);
                }
            } else if matches!(bkind, BuildingKind::Factory | BuildingKind::Helipad)
                && t < team_fallback_prod.len()
            {
                team_fallback_prod[t].push(bi);
            }
        }

        let mut respawns: Vec<(u8, u8, BuildingKind, u8, f32, f32)> = Vec::new();
        let cx = self.terrain.width as f32 * 0.5;
        let cz = self.terrain.height as f32 * 0.5;
        for pid in 0..p_len {
            if self.players[pid].passive_income_per_sec <= 0.0 {
                continue;
            }
            let tid = self.players[pid].team_id as usize;
            if eng_counts[pid] == 0 && own_barracks[pid] == 0 {
                let candidate = if tid < team_barracks.len() && !team_barracks[tid].is_empty() {
                    Some((&team_barracks[tid], ENGINEER_RESPAWN_COOLDOWN_SEC))
                } else if tid < team_fallback_prod.len() && !team_fallback_prod[tid].is_empty() {
                    Some((
                        &team_fallback_prod[tid],
                        ENGINEER_FALLBACK_RESPAWN_COOLDOWN_SEC,
                    ))
                } else {
                    None
                };

                if let Some((pool, cooldown_sec)) = candidate {
                    self.players[pid].engineer_respawn_timer += dt;
                    if self.players[pid].engineer_respawn_timer >= cooldown_sec {
                        // Pick rear-most/safest friendly structure (farthest from map center)
                        let best_bi = *pool
                            .iter()
                            .max_by(|&&a, &&b| {
                                let da = (self.buildings.pos_x[a] - cx).powi(2)
                                    + (self.buildings.pos_z[a] - cz).powi(2);
                                let db = (self.buildings.pos_x[b] - cx).powi(2)
                                    + (self.buildings.pos_z[b] - cz).powi(2);
                                da.total_cmp(&db)
                            })
                            .unwrap();
                        let bkind = BuildingKind::from_u8(self.buildings.kind[best_bi])
                            .unwrap_or(BuildingKind::Barracks);
                        let bx = self.buildings.pos_x[best_bi];
                        let bz = self.buildings.pos_z[best_bi];
                        let bteam = self.buildings.team[best_bi];
                        respawns.push((self.players[pid].team_id, pid as u8, bkind, bteam, bx, bz));
                        self.players[pid].engineer_respawn_timer = 0.0;
                    }
                } else {
                    self.players[pid].engineer_respawn_timer = 0.0;
                }
            } else {
                self.players[pid].engineer_respawn_timer = 0.0;
            }
        }

        for (team, owner, bkind, bteam, bx, bz) in respawns {
            let (sx, sz, door_heading) =
                self.find_building_door_spawn(bkind, bteam, bx, bz, UnitKind::Engineer, team);
            let sy = self.terrain.sample_height(sx, sz);
            self.spawn_match_unit(UnitKind::Engineer, team, owner, sx, sz, door_heading);
            self.counters.engineer_respawns += 1;
            self.fx.alerts.push(TacticalAlertEvent {
                pos: [sx, sy, sz],
                alert_kind: ALERT_KIND_ENGINEER_RESPAWNED,
                team,
                player_id: owner,
            });
        }

        self.sync_player_supply_counts();

        // 4. Victory condition (DESIGN.md Section 2):
        // A team wins when ALL enemy production buildings (Barracks, Factory, Helipad) are destroyed.
        if self.match_status == MatchStatus::InProgress && !self.players.is_empty() {
            let mut team_has_prod = vec![false; self.team_count as usize];
            let mut team_ever_built = vec![false; self.team_count as usize];
            let mut team_has_eng = vec![false; self.team_count as usize];

            for p in &self.players {
                let t = p.team_id as usize;
                if t < team_ever_built.len() && p.has_built_production {
                    team_ever_built[t] = true;
                }
            }
            for bi in 0..self.buildings.len() {
                if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                    continue;
                }
                let bk = BuildingKind::from_u8(self.buildings.kind[bi])
                    .unwrap_or(BuildingKind::CivilianSmall);
                let t = self.buildings.team[bi] as usize;
                if bk.is_production() && t < team_has_prod.len() {
                    team_has_prod[t] = true;
                }
            }
            for ui in 0..self.units.len() {
                if (self.units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                    && self.units.kind[ui] == UnitKind::Engineer as u8
                {
                    let t = self.units.team[ui] as usize;
                    if t < team_has_eng.len() {
                        team_has_eng[t] = true;
                    }
                }
            }

            let any_team_built = team_ever_built.iter().any(|&b| b);
            // A team is still alive if it has a production building OR (hasn't built yet AND still has an Engineer)
            let alive_teams: Vec<u8> = (0..self.team_count as usize)
                .filter(|&t| team_has_prod[t] || (!team_ever_built[t] && team_has_eng[t]))
                .map(|t| t as u8)
                .collect();

            if any_team_built || self.tick > 100 {
                if alive_teams.len() == 1 {
                    self.match_status = MatchStatus::Victory {
                        winning_team: alive_teams[0],
                    };
                } else if alive_teams.is_empty() {
                    self.match_status = MatchStatus::Draw;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Paid Repair Helper (18% proportional cost, 50% speed free when broke < 50 cr)
// ---------------------------------------------------------------------------

#[inline]
fn apply_paid_repair_hp(
    players: &mut [PlayerState],
    owner: u8,
    credit_cost: u16,
    max_hp: f32,
    nominal_hp: f32,
    remaining_missing: f32,
) -> f32 {
    if remaining_missing <= 0.0 || nominal_hp <= 0.0 {
        return 0.0;
    }
    let full_gain = nominal_hp.min(remaining_missing);
    if credit_cost == 0 {
        return full_gain;
    }
    let cost_per_hp = REPAIR_COST_RATIO * (credit_cost as f32) / max_hp.max(1.0);
    let tick_cost = full_gain * cost_per_hp;
    if let Some(ps) = players.get_mut(owner as usize) {
        if ps.credits >= REPAIR_BROKE_CREDITS_THRESHOLD && ps.credits >= tick_cost {
            ps.credits -= tick_cost;
            return full_gain;
        }
    }
    (nominal_hp * REPAIR_BROKE_SPEED_MULT).min(remaining_missing)
}

// ---------------------------------------------------------------------------
// Footprint Building AABB Clearance Helpers
// ---------------------------------------------------------------------------

/// Checks whether a circle `(x, z, radius)` clears every alive building AABB via full scan
/// (used during spawn/build setup before the spatial hash is refreshed).
#[inline]
fn is_clear_of_building_aabbs_scan(buildings: &BuildingStore, x: f32, z: f32, radius: f32) -> bool {
    let r_sq = radius * radius;
    for bi in 0..buildings.len() {
        if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
            continue;
        }
        let hx = (buildings.footprint_x[bi] as f32) * 0.5;
        let hz = (buildings.footprint_z[bi] as f32) * 0.5;
        let dx = ((x - buildings.pos_x[bi]).abs() - hx).max(0.0);
        let dz = ((z - buildings.pos_z[bi]).abs() - hz).max(0.0);
        if dx * dx + dz * dz < r_sq {
            return false;
        }
    }
    true
}

/// Checks whether a circle `(x, z, radius)` clears all nearby alive building AABBs using the spatial hash.
#[inline]
fn is_clear_of_building_aabbs(
    buildings: &BuildingStore,
    spatial: &SpatialHash,
    x: f32,
    z: f32,
    radius: f32,
) -> bool {
    let r_sq = radius * radius;
    let mut clear = true;
    spatial.for_each_building(x, z, radius + 3.8, |bi| {
        if !clear || (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
            return;
        }
        let hx = (buildings.footprint_x[bi] as f32) * 0.5;
        let hz = (buildings.footprint_z[bi] as f32) * 0.5;
        let dx = ((x - buildings.pos_x[bi]).abs() - hx).max(0.0);
        let dz = ((z - buildings.pos_z[bi]).abs() - hz).max(0.0);
        if dx * dx + dz * dz < r_sq {
            clear = false;
        }
    });
    clear
}

/// Checks whether center or any of the 8 perimeter points at `radius` falls strictly inside a building AABB.
#[inline]
fn has_footprint_building_aabb_violation(
    buildings: &BuildingStore,
    spatial: &SpatialHash,
    x: f32,
    z: f32,
    radius: f32,
) -> bool {
    let mut violated = false;
    spatial.for_each_building(x, z, radius + 3.8, |bi| {
        if violated || (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
            return;
        }
        let bx = buildings.pos_x[bi];
        let bz = buildings.pos_z[bi];
        let hx = (buildings.footprint_x[bi] as f32) * 0.5;
        let hz = (buildings.footprint_z[bi] as f32) * 0.5;
        if (x - bx).abs() < hx && (z - bz).abs() < hz {
            violated = true;
            return;
        }
        for &(ox, oz) in &FOOTPRINT_OFFSETS_8 {
            let px = x + ox * radius;
            let pz = z + oz * radius;
            if (px - bx).abs() < hx && (pz - bz).abs() < hz {
                violated = true;
                return;
            }
        }
    });
    violated
}

/// Computes an outward unit vector pushing a ground footprint away from any overlapping building AABBs.
fn building_aabb_clearance_vector(
    buildings: &BuildingStore,
    spatial: &SpatialHash,
    x: f32,
    z: f32,
    radius: f32,
) -> (f32, f32, u32) {
    let r_sq = radius * radius;
    let mut push_x = 0.0_f32;
    let mut push_z = 0.0_f32;
    let mut viols = 0u32;
    spatial.for_each_building(x, z, radius + 3.8, |bi| {
        if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
            return;
        }
        let bx = buildings.pos_x[bi];
        let bz = buildings.pos_z[bi];
        let hx = (buildings.footprint_x[bi] as f32) * 0.5;
        let hz = (buildings.footprint_z[bi] as f32) * 0.5;
        let rx = x - bx;
        let rz = z - bz;
        let dx = (rx.abs() - hx).max(0.0);
        let dz = (rz.abs() - hz).max(0.0);
        if dx * dx + dz * dz < r_sq {
            viols += 1;
            let len = (rx * rx + rz * rz).sqrt();
            if len > 1e-4 {
                push_x += rx / len;
                push_z += rz / len;
            } else {
                push_x += 1.0;
            }
        }
    });
    let len = (push_x * push_x + push_z * push_z).sqrt();
    if len > 1e-4 {
        (push_x / len, push_z / len, viols)
    } else {
        (0.0, 0.0, viols)
    }
}

/// Combined 8-point terrain + building occupancy + exact building AABB clearance check for a unit.
#[inline]
fn is_unit_footprint_fully_clear(
    terrain: &TerrainGrid,
    buildings: &BuildingStore,
    spatial: &SpatialHash,
    kind: UnitKind,
    x: f32,
    z: f32,
    margin: f32,
) -> bool {
    if kind.is_air() {
        return terrain.is_terrain_passable(kind, x, z);
    }
    terrain.is_unit_footprint_passable(kind, x, z, margin)
        && is_clear_of_building_aabbs(buildings, spatial, x, z, kind.radius() + margin)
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

#[inline]
#[allow(clippy::too_many_arguments)]
fn step_single_match_unit(
    i: usize,
    units: &UnitStore,
    buildings: &BuildingStore,
    terrain: &TerrainGrid,
    spatial: &SpatialHash,
    flow_fields: &FlowFieldCache,
    fow: &FowSystem,
    tick: u32,
) -> UnitStepOut {
    let dt = SIM_TICK_DT;
    let sim_time = (tick as f32) * dt;
    let kind = UnitKind::from_u8(units.kind[i]).unwrap_or(UnitKind::Infantry);
    let mut pos_x = units.pos_x[i];
    let mut pos_z = units.pos_z[i];
    let mut hull = units.hull_heading[i];
    let mut turret = units.turret_heading[i];
    let target_x = units.target_x[i];
    let target_z = units.target_z[i];
    let mut flags = units.flags[i] & !UNIT_FLAG_SHOOTING;
    let phase = units.phase[i];

    let min_b = 2.0_f32;
    let max_x = terrain.width as f32 - 2.0;
    let max_z = terrain.height as f32 - 2.0;

    if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0 {
        return UnitStepOut {
            pos_x,
            pos_y: units.pos_y[i],
            pos_z,
            vel_x: 0.0,
            vel_z: 0.0,
            hull_heading: hull,
            turret_heading: turret,
            target_x,
            target_z,
            flags: flags & !UNIT_FLAG_MOVING,
            has_manual_order: units.has_manual_order[i],
            spawn_tracer: false,
            reached_goal: false,
            yielding_to_ally: false,
            wall_bypass_side: 0,
            wall_bypass_ticks: 0,
            escape_heading: hull,
            escape_ticks: 0,
            osc_settle_ticks: 0,
        };
    }

    let mut vel_x = 0.0_f32;
    let mut vel_z = 0.0_f32;
    let mut reached_goal = false;
    let mut yielding_to_ally = false;
    let prev_wall_side = units.wall_bypass_side.get(i).copied().unwrap_or(0);
    let prev_wall_ticks = units.wall_bypass_ticks.get(i).copied().unwrap_or(0);
    let mut out_wall_side = 0i8;
    let mut out_wall_ticks = 0u8;
    let prev_escape_heading = units.escape_heading.get(i).copied().unwrap_or(hull);
    let prev_escape_ticks = units.escape_ticks.get(i).copied().unwrap_or(0);
    let prev_osc_ticks = units.osc_ticks.get(i).copied().unwrap_or(0);
    let prev_settle_ticks = units.osc_settle_ticks.get(i).copied().unwrap_or(0);
    let mut out_escape_heading = prev_escape_heading;
    let mut out_escape_ticks = 0u8;
    let mut out_settle_ticks = 0u8;

    let immobile = (flags & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;

    // Unified Move semantics (#10): units continue advancing while automatically firing at
    // enemies in range (with moving-accuracy spread penalty applied in `combat.rs`).
    if !immobile {
        let dx = target_x - pos_x;
        let dz = target_z - pos_z;
        let dist_sq = dx * dx + dz * dz;

        // Stop threshold depends on order type (e.g., AttackEntity holds at weapon range)
        let front_order = units.order_queue[i].front().copied();
        let formation_facing = match front_order {
            Some(UnitOrder::FormationSlot { facing_rad, .. }) => Some(facing_rad),
            _ => None,
        };
        let is_formation_slot = formation_facing.is_some();
        let is_working = (units.flags[i] & UNIT_FLAG_WORKING) != 0;
        let stop_r = match front_order {
            Some(UnitOrder::FormationSlot { .. }) => 0.22,
            Some(UnitOrder::AttackEntity { target_id }) => match kind {
                UnitKind::Tank => {
                    let my_team = units.team[i];
                    let target_vis = units
                        .index_of(target_id)
                        .is_some_and(|ti| fow.is_unit_visible_to_team(units, ti, my_team))
                        || buildings.index_of(target_id).is_some_and(|bi| {
                            fow.is_live_visible(my_team, buildings.pos_x[bi], buildings.pos_z[bi])
                        });
                    if target_vis {
                        52.0
                    } else {
                        27.0
                    }
                }
                UnitKind::Helicopter => 14.0,
                UnitKind::Infantry => {
                    let is_baz_target = buildings.index_of(target_id).is_some()
                        || units.index_of(target_id).is_some_and(|ti| {
                            matches!(
                                UnitKind::from_u8(units.kind[ti]),
                                Some(UnitKind::Tank | UnitKind::Helicopter)
                            )
                        });
                    if is_baz_target {
                        22.5
                    } else {
                        12.5
                    }
                }
                UnitKind::Engineer => 2.5,
            },
            Some(UnitOrder::Build { kind: bkind, .. }) => {
                let (fx, fz) = bkind.footprint();
                // Clean standoff strictly outside the building AABB + clearance pushout zone
                (fx.max(fz) as f32) * 0.5 + kind.radius() + 1.95
            }
            Some(UnitOrder::RepairOrAssist { building_id }) => {
                let fp_max = buildings.index_of(building_id).map_or(4.0, |bi| {
                    buildings.footprint_x[bi].max(buildings.footprint_z[bi]) as f32
                });
                let base_standoff = fp_max * 0.5 + kind.radius() + 1.95;
                // Hysteresis: once actively channeling (`UNIT_FLAG_WORKING`) inside work reach,
                // stay completely stationary (`vel = 0`) instead of creeping into the building wall!
                if is_working {
                    (fp_max * 0.65 + 2.85).max(base_standoff + 0.65)
                } else {
                    base_standoff
                }
            }
            Some(UnitOrder::RepairUnit { .. }) => {
                // Clean non-vibrating standoff outside Tank separation radius (1.25 + 0.55 = 1.80, sep ~2.57);
                // matches work reach (3.9) once working so Engineer halts immediately on first repair tick!
                if is_working {
                    3.9
                } else {
                    3.0
                }
            }
            Some(UnitOrder::RepairAtBuilding { building_id }) => {
                // Approach Factory front door closely if slot is open; wait politely outside if another Tank is inside
                let slot_busy = buildings
                    .index_of(building_id)
                    .is_some_and(|bi| buildings.reloading_heli_id[bi] != 0);
                if slot_busy {
                    3.4
                } else {
                    1.8
                }
            }
            Some(UnitOrder::Garrison { .. }) => 3.5,
            Some(UnitOrder::CollectScrap { .. }) => 2.5,
            Some(UnitOrder::HelipadReload { helipad_id }) => {
                let slot_busy = buildings.index_of(helipad_id).is_some_and(|bi| {
                    let slot = buildings.reloading_heli_id[bi];
                    slot != 0 && slot != units.ids[i]
                });
                if units.reload_progress[i] > 0.0 || slot_busy {
                    3.2
                } else {
                    1.6
                }
            }
            _ => 1.6,
        };

        let was_moving = (units.flags[i] & UNIT_FLAG_MOVING) != 0;
        // Hysteresis for FormationSlot: arrive at <= 0.22, stay quietly parked up to 0.34
        // while nearby teammates finish passing, and re-seat cleanly if pushed > 0.34 tiles.
        let effective_stop_r = if is_formation_slot && !was_moving {
            0.34
        } else {
            stop_r
        };

        if dist_sq <= effective_stop_r * effective_stop_r {
            if matches!(
                front_order,
                Some(
                    UnitOrder::Build { .. }
                        | UnitOrder::RepairOrAssist { .. }
                        | UnitOrder::RepairUnit { .. }
                )
            ) && dist_sq > 1e-4
            {
                // Halt cleanly with vel = 0 and face the structure or Tank being worked on
                let face_target = dz.atan2(dx);
                hull = turn_toward(hull, face_target, kind.hull_turn_rate() * dt);
                reached_goal = true;
                flags &= !UNIT_FLAG_MOVING;
            } else if let Some(slot_facing) = formation_facing {
                let margin = kind.footprint_clearance_margin();
                let target_ok = kind.is_air()
                    || is_unit_footprint_fully_clear(
                        terrain, buildings, spatial, kind, target_x, target_z, margin,
                    );
                if target_ok && dist_sq <= stop_r * stop_r && dist_sq > 1e-4 {
                    pos_x = target_x;
                    pos_z = target_z;
                }
                let inf_combat_facing = matches!(kind, UnitKind::Infantry | UnitKind::Tank)
                    && units.no_target_ticks[i] < 12;
                if !inf_combat_facing {
                    hull = turn_toward(hull, slot_facing, kind.hull_turn_rate() * dt);
                }
                // Keep FormationSlot active (quietly parked) while any nearby same-team unit
                // is still moving/settling, so if a passing teammate nudges us aside we step
                // right back onto our exact slot once they clear!
                // Also: if an allied Tank (or same-layer ally) is driving directly toward our
                // parked spot, proactively sidestep perpendicular to its velocity to let it pass!
                let my_team = units.team[i];
                let settle_q = (kind.radius() * 4.5 + 4.5).max(7.0);
                let mut nearby_ally_settling = false;
                let mut yield_for_oncoming: Option<(f32, f32, f32)> = None; // (d_sq, ovx, ovz)
                let mut check_settling = |oi: usize| {
                    if oi == i || units.team[oi] != my_team {
                        return;
                    }
                    let of = units.flags[oi];
                    if (of & UNIT_FLAG_ALIVE) == 0
                        || (of & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                    {
                        return;
                    }
                    if (of & UNIT_FLAG_MOVING) != 0 {
                        nearby_ally_settling = true;
                        let ko = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                        let dxo = pos_x - units.pos_x[oi];
                        let dzo = pos_z - units.pos_z[oi];
                        let d_sq = dxo * dxo + dzo * dzo;
                        let yield_r = (kind.radius() + ko.radius()) * 2.25;
                        if d_sq > 1e-4 && d_sq < yield_r * yield_r {
                            let ovx = units.vel_x[oi];
                            let ovz = units.vel_z[oi];
                            let ospd = (ovx * ovx + ovz * ovz).sqrt();
                            if ospd > 0.4 {
                                let d = d_sq.sqrt();
                                // Is the moving ally heading directly at our parked position?
                                let align = (dxo * ovx + dzo * ovz) / (d * ospd);
                                // Yield eagerly to oncoming allied Tanks, or any closely blocked ally
                                let should_yield = align > 0.65
                                    && (ko == UnitKind::Tank
                                        || d < (kind.radius() + ko.radius()) * 1.65);
                                if should_yield && yield_for_oncoming.is_none_or(|y| d_sq < y.0) {
                                    yield_for_oncoming = Some((d_sq, ovx, ovz));
                                }
                            }
                        }
                    }
                };
                if kind.is_air() {
                    spatial.for_each_air_unit(pos_x, pos_z, settle_q, &mut check_settling);
                } else {
                    spatial.for_each_ground_unit(pos_x, pos_z, settle_q, &mut check_settling);
                }

                if let Some((_, ovx, ovz)) = yield_for_oncoming {
                    let olen = (ovx * ovx + ovz * ovz).sqrt().max(1e-4);
                    let perp_x = -ovz / olen;
                    let perp_z = ovx / olen;
                    // Step perpendicular to the oncoming ally's path (away from its centerline)
                    let side = if (units.ids[i] & 1) == 0 { 1.0 } else { -1.0 };
                    let margin = kind.footprint_clearance_margin();
                    let supp = units
                        .suppression
                        .get(i)
                        .copied()
                        .unwrap_or(0.0)
                        .clamp(0.0, 1.0);
                    let supp_speed_mult = if matches!(kind, UnitKind::Infantry | UnitKind::Engineer)
                    {
                        1.0 - SUPPRESSION_MOVE_SLOW_MAX * supp
                    } else {
                        1.0
                    };
                    let step_spd = kind.move_speed() * 0.85 * supp_speed_mult;
                    let try_step = |s: f32| -> Option<(f32, f32, f32, f32)> {
                        let vx = perp_x * s * step_spd;
                        let vz = perp_z * s * step_spd;
                        let nx = (pos_x + vx * dt).clamp(min_b, max_x);
                        let nz = (pos_z + vz * dt).clamp(min_b, max_z);
                        let ok = kind.is_air()
                            || is_unit_footprint_fully_clear(
                                terrain, buildings, spatial, kind, nx, nz, margin,
                            );
                        ok.then_some((nx, nz, vx, vz))
                    };
                    if let Some((nx, nz, vx, vz)) = try_step(side).or_else(|| try_step(-side)) {
                        pos_x = nx;
                        pos_z = nz;
                        vel_x = vx;
                        vel_z = vz;
                        flags |= UNIT_FLAG_MOVING;
                    } else {
                        flags &= !UNIT_FLAG_MOVING;
                    }
                } else {
                    let facing_aligned =
                        inf_combat_facing || wrap_angle(slot_facing - hull).abs() < 0.08;
                    if !nearby_ally_settling && facing_aligned && dist_sq <= stop_r * stop_r {
                        reached_goal = true;
                    }
                    flags &= !UNIT_FLAG_MOVING;
                }
            } else if matches!(front_order, Some(UnitOrder::AttackEntity { .. })) {
                // Halt cleanly inside weapon range and face the AttackEntity target
                // (so unfortified Infantry are already facing a Building/Tank/Helicopter ready to fortify!)
                if dist_sq > 1e-4 && kind != UnitKind::Tank {
                    let face_target = dz.atan2(dx);
                    hull = turn_toward(hull, face_target, kind.hull_turn_rate() * dt);
                }
                reached_goal = true;
                flags &= !UNIT_FLAG_MOVING;
            } else {
                reached_goal = true;
                flags &= !UNIT_FLAG_MOVING;
            }
        } else {
            let my_r = kind.radius();
            let dist = dist_sq.sqrt();
            let goal_dir_x = dx / dist;
            let goal_dir_z = dz / dist;

            // Crowd-aware arrival completion applies ONLY to generic single-point Move blobs
            // when stationary non-fortified allies are ACTUALLY settled near our destination
            // (`o_goal_dist <= 0.65 * crowd_r` and closer to our goal than we are — NEVER an
            // unrelated or fortified friendly wall standing 8+ tiles short of our destination!).
            let is_move_like = matches!(front_order, Some(UnitOrder::Move { .. }));
            let (crowd_r, arrived_blob_r) = if kind == UnitKind::Tank {
                (7.5_f32, 6.2_f32)
            } else {
                let cr = (my_r * 8.5).max(10.5);
                (cr, cr)
            };
            let arrived_blob_r_sq = arrived_blob_r * arrived_blob_r;
            let mut blocking_allies = 0u32;
            let mut direct_arrived_blocker = false;
            if is_move_like && dist <= crowd_r && prev_wall_ticks == 0 {
                let my_team = units.team[i];
                let mut count_allies = |oi: usize| {
                    if oi == i || units.team[oi] != my_team {
                        return;
                    }
                    let of = units.flags[oi];
                    if (of & UNIT_FLAG_ALIVE) == 0
                        || (of & UNIT_FLAG_MOVING) != 0
                        || (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0
                    {
                        return;
                    }
                    // Only count arrived allies genuinely settled near our destination
                    // (within 65% of crowd_r — excludes walls standing 8+ tiles short of goal).
                    let odx = units.pos_x[oi] - target_x;
                    let odz = units.pos_z[oi] - target_z;
                    if odx * odx + odz * odz > arrived_blob_r_sq {
                        return;
                    }
                    let ko = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                    let ax = units.pos_x[oi] - pos_x;
                    let az = units.pos_z[oi] - pos_z;
                    let ad_sq = ax * ax + az * az;
                    let check_r = (my_r + ko.radius()) * 2.1;
                    let dot = ax * goal_dir_x + az * goal_dir_z;
                    if ad_sq < check_r * check_r && dot > 0.0 {
                        blocking_allies += 1;
                        let close_r = (my_r + ko.radius()) * 1.75;
                        if ad_sq < close_r * close_r && dot > ad_sq.sqrt() * 0.55 {
                            direct_arrived_blocker = true;
                        }
                    }
                };
                if kind.is_air() {
                    spatial.for_each_air_unit(pos_x, pos_z, my_r * 4.5 + 1.5, &mut count_allies);
                } else {
                    spatial.for_each_ground_unit(pos_x, pos_z, my_r * 4.5 + 1.5, &mut count_allies);
                }
            }

            if is_move_like
                && dist <= crowd_r
                && prev_wall_ticks == 0
                && (direct_arrived_blocker
                    || blocking_allies >= 2
                    || (units.stuck_ticks[i] >= 10 && blocking_allies >= 1))
            {
                reached_goal = true;
                flags &= !UNIT_FLAG_MOVING;
            } else {
                let (mut steer_x, mut steer_z) = if let Some(layer) = NavLayer::for_unit(kind) {
                    if dist_sq > 9.0
                        && (prev_wall_ticks == 0
                            || !terrain.is_unit_footprint_passable(
                                kind,
                                pos_x + goal_dir_x * (my_r * 2.5),
                                pos_z + goal_dir_z * (my_r * 2.5),
                                kind.footprint_clearance_margin(),
                            ))
                    {
                        flow_fields
                            .sample_direction(layer, pos_x, pos_z, target_x, target_z, terrain)
                    } else {
                        (goal_dir_x, goal_dir_z)
                    }
                } else {
                    (goal_dir_x, goal_dir_z)
                };

                let margin = kind.footprint_clearance_margin();
                let can_move_to = |cx: f32, cz: f32| -> bool {
                    kind.is_air()
                        || is_unit_footprint_fully_clear(
                            terrain, buildings, spatial, kind, cx, cz, margin,
                        )
                };

                // Local avoidance, forward-cone detour detection & separation steering via spatial hash
                let sep_r = (my_r * 3.0).max(2.0);
                let mut sep_x = 0.0_f32;
                let mut sep_z = 0.0_f32;
                let my_team = units.team[i];
                let base_dir_x = steer_x;
                let base_dir_z = steer_z;

                // Track closest slower/stationary/oncoming friendly blocker in the forward cone
                // (dist_sq, is_stationary, is_static_wall, is_oncoming, to_x, to_z)
                let mut closest_blocker: Option<(f32, bool, bool, bool, f32, f32)> = None;
                // Track an approaching friendly Tank when we are an unfortified Infantry/Engineer
                // holding or near a FormationSlot so we politely sidestep perpendicular to its path!
                let mut incoming_ally_tank: Option<(f32, f32, f32)> = None; // (dist_sq, tank_vx, tank_vz)
                let my_nominal_speed = kind.move_speed();

                let mut sep_visit = |oi: usize| {
                    if oi == i {
                        return;
                    }
                    let of = units.flags[oi];
                    if (of & UNIT_FLAG_ALIVE) == 0
                        || (of & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                    {
                        return;
                    }
                    let kind_o = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                    let same_team = units.team[oi] == my_team;
                    // Tanks stay on course to crush unfortified enemy Infantry/Engineers
                    if kind == UnitKind::Tank
                        && !same_team
                        && matches!(kind_o, UnitKind::Infantry | UnitKind::Engineer)
                        && (of & UNIT_FLAG_FORTIFIED) == 0
                    {
                        return;
                    }
                    let to_x = units.pos_x[oi] - pos_x;
                    let to_z = units.pos_z[oi] - pos_z;
                    let d_sq = to_x * to_x + to_z * to_z;

                    // Infantry/Engineer yield proactively to an oncoming moving allied Tank whose
                    // corridor actually intersects us, so heavy armor rolls cleanly to the front rank!
                    if is_formation_slot
                        && same_team
                        && matches!(kind, UnitKind::Infantry | UnitKind::Engineer)
                        && kind_o == UnitKind::Tank
                        && (of & UNIT_FLAG_MOVING) != 0
                        && d_sq > 1e-4
                        && d_sq < 16.0
                    {
                        let ovx = units.vel_x[oi];
                        let ovz = units.vel_z[oi];
                        let ospd_sq = ovx * ovx + ovz * ovz;
                        if ospd_sq > 0.25 {
                            let ospd = ospd_sq.sqrt();
                            let tdx = ovx / ospd;
                            let tdz = ovz / ospd;
                            // Vector from Tank toward us is (-to_x, -to_z)
                            let along = (-to_x) * tdx + (-to_z) * tdz;
                            let lateral = ((-to_x) * (-tdz) + (-to_z) * tdx).abs();
                            if along > 0.0
                                && lateral < (my_r + kind_o.radius()) * 1.55
                                && incoming_ally_tank.is_none_or(|t| d_sq < t.0)
                            {
                                incoming_ally_tank = Some((d_sq, ovx, ovz));
                            }
                        }
                    }

                    let pair_mult = if same_team {
                        if is_formation_slot {
                            // Tanks keep crisp path through allied foot soldiers who step aside
                            if kind == UnitKind::Tank
                                && matches!(kind_o, UnitKind::Infantry | UnitKind::Engineer)
                                && (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) == 0
                            {
                                1.10
                            } else if kind == UnitKind::Tank && kind_o == UnitKind::Tank {
                                1.32
                            } else {
                                1.35
                            }
                        } else if kind == UnitKind::Tank && kind_o == UnitKind::Tank {
                            1.44
                        } else {
                            1.48
                        }
                    } else {
                        1.28
                    };
                    let pair_r = (my_r + kind_o.radius()) * pair_mult;
                    if d_sq > 1e-4 && d_sq < pair_r * pair_r {
                        let d = d_sq.sqrt();
                        let push = (pair_r - d) / pair_r;
                        sep_x -= (to_x / d) * push;
                        sep_z -= (to_z / d) * push;
                    }
                    // Detect slower, stationary, or oncoming friendly blocker ahead in our forward cone
                    if same_team {
                        // Rolling FormationSlot Tanks let allied foot soldiers sidestep instead of swerving wide
                        let tank_passing_inf = is_formation_slot
                            && kind == UnitKind::Tank
                            && matches!(kind_o, UnitKind::Infantry | UnitKind::Engineer)
                            && (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) == 0;
                        if !tank_passing_inf {
                            let cone_mult = if prev_wall_ticks > 0 {
                                2.35
                            } else if is_formation_slot {
                                1.75
                            } else {
                                1.90
                            };
                            let cone_r = (my_r + kind_o.radius()) * cone_mult;
                            if d_sq > 1e-4 && d_sq < cone_r * cone_r {
                                let d = d_sq.sqrt();
                                let (ref_dir_x, ref_dir_z) = if prev_wall_ticks > 0 {
                                    (goal_dir_x, goal_dir_z)
                                } else {
                                    (base_dir_x, base_dir_z)
                                };
                                let fwd = (to_x * ref_dir_x + to_z * ref_dir_z) / d;
                                let o_fwd_speed =
                                    units.vel_x[oi] * ref_dir_x + units.vel_z[oi] * ref_dir_z;
                                let o_stat = (of & UNIT_FLAG_MOVING) == 0
                                    || (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;
                                let o_is_fort =
                                    (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;
                                let o_ally_bypassing =
                                    units.wall_bypass_ticks.get(oi).copied().unwrap_or(0) > 0
                                        && units.wall_bypass_side.get(oi).copied().unwrap_or(0)
                                            != 0;
                                let o_idle_wall = (of & UNIT_FLAG_MOVING) == 0
                                    && (units.order_queue[oi].is_empty()
                                        || matches!(
                                            units.order_queue[oi].front(),
                                            Some(UnitOrder::AttackEntity { .. })
                                        ));
                                // For `FormationSlot` orders, only treat immobile fortified walls
                                // (or allies already bypassing one) as a static wall so unfortified
                                // formation squadmates keep using smooth courtesy-sidestep without thrash!
                                let o_static_wall = if is_formation_slot {
                                    o_is_fort || o_ally_bypassing
                                } else {
                                    o_is_fort || o_ally_bypassing || o_idle_wall
                                };
                                let o_oncoming = !o_stat && o_fwd_speed < -0.25;
                                let o_spd_sq = units.vel_x[oi] * units.vel_x[oi]
                                    + units.vel_z[oi] * units.vel_z[oi];
                                // When already committed to a friendly-wall bypass lane, ignore
                                // squadmates briskly moving along the same bypass lane!
                                let o_slow_blocker = if prev_wall_side != 0 {
                                    o_static_wall || o_spd_sq < (my_nominal_speed * 0.35).powi(2)
                                } else {
                                    o_stat || o_oncoming || o_fwd_speed < my_nominal_speed * 0.55
                                };
                                let min_fwd = if prev_wall_ticks > 0 && o_static_wall {
                                    0.25
                                } else {
                                    0.55
                                };
                                let perp = (to_x * (-ref_dir_z) + to_z * ref_dir_x).abs();
                                let in_corridor =
                                    !o_static_wall || perp < (my_r + kind_o.radius()) * 1.44;
                                if fwd > min_fwd
                                    && in_corridor
                                    && o_slow_blocker
                                    && closest_blocker.is_none_or(|b| d_sq < b.0)
                                {
                                    closest_blocker =
                                        Some((d_sq, o_stat, o_static_wall, o_oncoming, to_x, to_z));
                                }
                            }
                        }
                    }
                };
                if kind.is_air() {
                    spatial.for_each_air_unit(pos_x, pos_z, sep_r + 1.8, &mut sep_visit);
                } else {
                    spatial.for_each_ground_unit(pos_x, pos_z, sep_r + 1.8, &mut sep_visit);
                }

                // Cap separation bias so units glide smoothly without oscillating; fade separation
                // gently in the final 1.2 tiles of a FormationSlot so settled neighbors don't pull off-slot.
                let sep_len = (sep_x * sep_x + sep_z * sep_z).sqrt();
                if sep_len > 0.45 {
                    sep_x *= 0.45 / sep_len;
                    sep_z *= 0.45 / sep_len;
                }
                let sep_weight = if is_formation_slot && dist < 1.6 {
                    0.40 * (dist / 1.6).clamp(0.15, 1.0)
                } else {
                    0.40
                };
                steer_x += sep_x * sep_weight;
                steer_z += sep_z * sep_weight;

                // Proactive armor-courtesy sidestep: if an allied Tank is bearing down on us,
                // step cleanly perpendicular to the Tank's travel line until it clears!
                let mut yield_behind_blocker = false;
                if let Some((_, tvx, tvz)) = incoming_ally_tank {
                    let tlen = (tvx * tvx + tvz * tvz).sqrt().max(1e-4);
                    let tdx = tvx / tlen;
                    let tdz = tvz / tlen;
                    // Perpendiculars to Tank velocity
                    let perp_x = -tdz;
                    let perp_z = tdx;
                    let side = if (units.ids[i] & 1) == 0 { 1.0 } else { -1.0 };
                    let probe = 1.6_f32;
                    let pref_ok = can_move_to(
                        (pos_x + perp_x * side * probe).clamp(min_b, max_x),
                        (pos_z + perp_z * side * probe).clamp(min_b, max_z),
                    );
                    let alt_ok = can_move_to(
                        (pos_x - perp_x * side * probe).clamp(min_b, max_x),
                        (pos_z - perp_z * side * probe).clamp(min_b, max_z),
                    );
                    let chosen = if pref_ok {
                        side
                    } else if alt_ok {
                        -side
                    } else {
                        side
                    };
                    steer_x = perp_x * chosen;
                    steer_z = perp_z * chosen;
                } else if let Some((
                    b_d_sq,
                    b_stationary,
                    b_static_wall,
                    b_oncoming,
                    _b_to_x,
                    _b_to_z,
                )) = closest_blocker
                {
                    let left_x = -base_dir_z;
                    let left_z = base_dir_x;
                    let probe_d = (my_r * 2.2).max(1.3);

                    // Friendly-Wall Flank-Bypass Scanner (#2 + tick-14595 fix): works for BOTH
                    // `Move` and `FormationSlot` orders when hitting a fortified/idle friendly wall
                    // (excluding units already settling right at their final goal/slot!).
                    let b_goal_sq =
                        (pos_x + _b_to_x - target_x).powi(2) + (pos_z + _b_to_z - target_z).powi(2);
                    let settling_at_goal = if is_formation_slot {
                        dist <= 4.5 || b_goal_sq <= 5.0 * 5.0
                    } else {
                        is_move_like
                            && ((dist <= crowd_r && blocking_allies > 0)
                                || b_goal_sq <= arrived_blob_r_sq)
                    };
                    let flank_scan = if !kind.is_air()
                        && !b_oncoming
                        && !settling_at_goal
                        && (b_static_wall || prev_wall_ticks > 0)
                    {
                        crate::wall_pathing::scan_friendly_wall_flank(
                            i,
                            kind,
                            my_team,
                            pos_x,
                            pos_z,
                            goal_dir_x,
                            goal_dir_z,
                            prev_wall_side,
                            units,
                            terrain,
                            spatial,
                            can_move_to,
                        )
                    } else {
                        crate::wall_pathing::FlankScanResult::Blocked
                    };

                    match flank_scan {
                        crate::wall_pathing::FlankScanResult::ClearAhead => {
                            // Wide passable gap straight ahead (e.g. sparse fortified Infantry):
                            // cancel any stale wall-bypass commitment and drive cleanly through!
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                        }
                        crate::wall_pathing::FlankScanResult::Bypass(plan) => {
                            let single_unit_thresh = (my_r * 2.6).max(2.2);
                            let tight_bump_sq = (my_r * 3.6).powi(2);
                            let scallop_sq = ((my_r + 0.55) * 1.72).powi(2);
                            if plan.gap_dist <= single_unit_thresh {
                                // Single stationary blocker / scattered cluster edge: if a Tank
                                // on a Move order is already nose-to-sandbag, peel slightly away
                                // from the blocker normal; keep FormationSlot & Infantry arcs crisp!
                                if kind == UnitKind::Tank
                                    && !is_formation_slot
                                    && b_d_sq < scallop_sq
                                {
                                    steer_x = plan.tangent_x * 0.88 - plan.normal_x * 0.47;
                                    steer_z = plan.tangent_z * 0.88 - plan.normal_z * 0.47;
                                } else {
                                    steer_x = base_dir_x * 0.64 + plan.tangent_x * 0.77;
                                    steer_z = base_dir_z * 0.64 + plan.tangent_z * 0.77;
                                }
                                if prev_wall_ticks > 0 {
                                    out_wall_side = if plan.side > 0.0 { 1 } else { -1 };
                                    out_wall_ticks = prev_wall_ticks.saturating_sub(1);
                                }
                            } else {
                                // Multi-unit friendly wall: commit flank side & glide smoothly along
                                // the true wall-face tangent (`plan.tangent_x/z`) around the open end!
                                // If tucked inside the separation scallop between two wall units, blend
                                // strongly outward along `-plan.normal` so the unit steps cleanly outside
                                // the wall's separation envelope instead of catching on the next unit!
                                out_wall_side = if plan.side > 0.0 { 1 } else { -1 };
                                out_wall_ticks = 32;
                                let away_w = if b_d_sq < scallop_sq {
                                    0.65
                                } else if b_d_sq < tight_bump_sq {
                                    0.30
                                } else {
                                    0.0
                                };
                                steer_x =
                                    plan.tangent_x * (1.0 - away_w * 0.30) - plan.normal_x * away_w;
                                steer_z =
                                    plan.tangent_z * (1.0 - away_w * 0.30) - plan.normal_z * away_w;
                            }
                        }
                        crate::wall_pathing::FlankScanResult::Blocked => {
                            // Right-Hand Rule (COLREGs): oncoming units BOTH bear right (-1.0) so they
                            // pass port-to-port with 0 deadlock & 0 thrash; steady per-unit sign otherwise.
                            let prefer_left = if b_oncoming {
                                false
                            } else if prev_wall_side != 0 {
                                prev_wall_side > 0
                            } else {
                                (units.ids[i] & 1) == 0
                            };
                            let mut detoured = false;
                            // Try gentle 44° arc first, then wider 74° arc on FormationSlot for narrow banks
                            let arcs: &[(f32, f32)] = if is_formation_slot {
                                &[(0.72, 0.69), (0.28, 0.96)]
                            } else {
                                &[(0.72, 0.69), (0.18, 0.98)]
                            };
                            for &(fwd_w, side_w) in arcs {
                                let left_ok = can_move_to(
                                    (pos_x + (base_dir_x * fwd_w + left_x * side_w) * probe_d)
                                        .clamp(min_b, max_x),
                                    (pos_z + (base_dir_z * fwd_w + left_z * side_w) * probe_d)
                                        .clamp(min_b, max_z),
                                );
                                let right_ok = can_move_to(
                                    (pos_x + (base_dir_x * fwd_w - left_x * side_w) * probe_d)
                                        .clamp(min_b, max_x),
                                    (pos_z + (base_dir_z * fwd_w - left_z * side_w) * probe_d)
                                        .clamp(min_b, max_z),
                                );
                                if left_ok || right_ok {
                                    let side = if (prefer_left && left_ok) || !right_ok {
                                        1.0_f32
                                    } else {
                                        -1.0_f32
                                    };
                                    steer_x = base_dir_x * fwd_w + left_x * side * side_w;
                                    steer_z = base_dir_z * fwd_w + left_z * side * side_w;
                                    detoured = true;
                                    break;
                                }
                            }
                            if !detoured
                                && b_stationary
                                && b_d_sq < (my_r * 3.0).powi(2)
                                && !is_formation_slot
                            {
                                // No passable detour around a stationary ally -> yield cleanly instead of shoving!
                                yield_behind_blocker = true;
                            }
                        }
                    }
                } else if !kind.is_air()
                    && prev_wall_ticks > 0
                    && prev_wall_side != 0
                    && (!is_formation_slot || dist > 3.5)
                {
                    // Rounding the corner of a friendly wall: keep flank memory alive until we
                    // have strictly passed the wall-end unit's plane (`fwd < -0.6`), never cutting
                    // diagonally back into the corner unit!
                    out_wall_side = prev_wall_side;
                    out_wall_ticks = prev_wall_ticks - 1;
                    let left_x = -goal_dir_z;
                    let left_z = goal_dir_x;
                    let side_f = prev_wall_side as f32;
                    let mut corner_vec: Option<(f32, f32, f32, f32)> = None; // (d_sq, ox, oz, inward)
                    let probe_r = (my_r * 4.8).max(4.0);
                    spatial.for_each_ground_unit(pos_x, pos_z, probe_r + 1.5, |oi| {
                        if oi == i || units.team[oi] != my_team {
                            return;
                        }
                        let of = units.flags[oi];
                        if (of & UNIT_FLAG_ALIVE) == 0
                            || (of & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                        {
                            return;
                        }
                        let ko = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                        let is_wall = (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0
                            || ((of & UNIT_FLAG_MOVING) == 0
                                && (units.order_queue[oi].is_empty()
                                    || matches!(
                                        units.order_queue[oi].front(),
                                        Some(UnitOrder::AttackEntity { .. })
                                    )));
                        if !is_wall {
                            return;
                        }
                        let ox = units.pos_x[oi] - pos_x;
                        let oz = units.pos_z[oi] - pos_z;
                        let d_sq = ox * ox + oz * oz;
                        let chk = (my_r + ko.radius()) * 3.15;
                        if d_sq > 1e-4 && d_sq < chk * chk {
                            let fwd = ox * goal_dir_x + oz * goal_dir_z;
                            let inward = -(ox * left_x + oz * left_z) * side_f;
                            if fwd > -0.65 && corner_vec.is_none_or(|c| d_sq < c.0) {
                                corner_vec = Some((d_sq, ox, oz, inward));
                            }
                        }
                    });
                    if let Some((cd_sq, cox, coz, inward)) = corner_vec {
                        let cd = cd_sq.sqrt().max(1e-4);
                        let cnx = cox / cd;
                        let cnz = coz / cd;
                        let (cand_sx, cand_sz, next_ticks) = if inward < 0.35 {
                            // Still approaching the end of a diagonal/offset wall in our flank
                            // direction: keep gliding smoothly outward along `left * side_f` (and
                            // away from the wall normal) until we genuinely clear the corner unit!
                            (
                                left_x * side_f * 0.92 - cnx * 0.32,
                                left_z * side_f * 0.92 - cnz * 0.32,
                                out_wall_ticks.max(12),
                            )
                        } else {
                            // Past the corner unit laterally: sweep cleanly forward around it!
                            let mut tx = -cnz;
                            let mut tz = cnx;
                            if tx * goal_dir_x + tz * goal_dir_z < 0.0 {
                                tx = -tx;
                                tz = -tz;
                            }
                            (
                                tx * 0.94 - cnx * 0.25,
                                tz * 0.94 - cnz * 0.25,
                                out_wall_ticks.max(10),
                            )
                        };
                        let clen = (cand_sx * cand_sx + cand_sz * cand_sz).sqrt().max(1e-4);
                        let probe = (my_r * 2.1).max(1.15);
                        let px_probe = (pos_x + (cand_sx / clen) * probe).clamp(min_b, max_x);
                        let pz_probe = (pos_z + (cand_sz / clen) * probe).clamp(min_b, max_z);
                        if can_move_to(px_probe, pz_probe) {
                            steer_x = cand_sx;
                            steer_z = cand_sz;
                            out_wall_ticks = next_ticks;
                        } else {
                            // Corner-rounding tangent runs straight into a building/terrain wall
                            // (e.g., pinched between a Barracks and a fortified cluster): drop stale
                            // wall-bypass state so obstacle-aware escape can take the open side!
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                        }
                    }
                }

                let slen = (steer_x * steer_x + steer_z * steer_z).sqrt();
                if slen > 1e-4 {
                    steer_x /= slen;
                    steer_z /= slen;
                }

                // Helper: true if `(qx, qz)` overlaps a stationary/fortified same-team unit.
                let is_static_ally_at = |qx: f32, qz: f32| -> bool {
                    if kind.is_air() {
                        return false;
                    }
                    let mut hit = false;
                    spatial.for_each_ground_unit(qx, qz, my_r + 1.85, |oi| {
                        if hit || oi == i || units.team[oi] != my_team {
                            return;
                        }
                        let of = units.flags[oi];
                        if (of & UNIT_FLAG_ALIVE) == 0
                            || (of & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                        {
                            return;
                        }
                        let is_static = (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0
                            || (of & UNIT_FLAG_MOVING) == 0;
                        if !is_static {
                            return;
                        }
                        let ko = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                        let r_min = (my_r + ko.radius()) * 1.32;
                        let adx = units.pos_x[oi] - qx;
                        let adz = units.pos_z[oi] - qz;
                        if adx * adx + adz * adz < r_min * r_min {
                            hit = true;
                        }
                    });
                    hit
                };

                // Systematic Anti-Oscillation & Smart Pinch Escape (ground units):
                // Replaces blind ±0.85 rad stuck peel with obstacle-aware 12-direction escape
                // probing, heading commitment, and zero-jitter settling when truly boxed in!
                if !kind.is_air() && !yield_behind_blocker && !(is_formation_slot && dist < 3.0) {
                    let probe1 = (my_r * 2.0).max(1.1);
                    let probe2 = (my_r * 4.2).max(2.3);
                    let dir_clear = |ax: f32, az: f32, d: f32| -> bool {
                        let qx = (pos_x + ax * d).clamp(min_b, max_x);
                        let qz = (pos_z + az * d).clamp(min_b, max_z);
                        can_move_to(qx, qz) && !is_static_ally_at(qx, qz)
                    };

                    let find_pinch_escape = || -> Option<f32> {
                        let prev_vx = units.vel_x[i];
                        let prev_vz = units.vel_z[i];
                        let prev_spd = (prev_vx * prev_vx + prev_vz * prev_vz).sqrt();
                        let (pvx, pvz) = if prev_spd > 0.25 {
                            (prev_vx / prev_spd, prev_vz / prev_spd)
                        } else {
                            (0.0, 0.0)
                        };
                        let probe3 = probe2 * 1.65;
                        let probe4 = probe2 * 2.40;
                        let mut best: Option<(f32, f32)> = None;
                        // Pass 0: require 2-step clearance (`probe1` & `probe2`); Pass 1: `probe1` only
                        for require_far in [true, false] {
                            for k in 0..12 {
                                let ang = (k as f32) * (TAU / 12.0);
                                let ax = ang.cos();
                                let az = ang.sin();
                                if !dir_clear(ax, az, probe1) {
                                    continue;
                                }
                                if require_far && !dir_clear(ax, az, probe2) {
                                    continue;
                                }
                                // Reward genuinely deep open corridors (e.g. passing around a
                                // 4x4 building + fortified cluster) and strongly align with true
                                // `goal_dir` rather than the flow-field direction that led into the pinch!
                                let mut depth_bonus = 0.0_f32;
                                if dir_clear(ax, az, probe3) {
                                    depth_bonus += 0.55;
                                    if dir_clear(ax, az, probe4) {
                                        depth_bonus += 0.55;
                                    }
                                }
                                let goal_align = ax * goal_dir_x + az * goal_dir_z;
                                let persist = ax * pvx + az * pvz;
                                // Slight penalty for going straight back along the flow-field ray
                                // when that direction differs from `goal_dir` and caused a pinch
                                let ff_trap_pen =
                                    if (base_dir_x * goal_dir_x + base_dir_z * goal_dir_z) < 0.65
                                        && (ax * base_dir_x + az * base_dir_z) > 0.70
                                    {
                                        -0.65
                                    } else {
                                        0.0
                                    };
                                let score =
                                    goal_align * 1.25 + persist * 0.25 + depth_bonus + ff_trap_pen;
                                if best.is_none_or(|b| score > b.0) {
                                    best = Some((score, ang));
                                }
                            }
                            if best.is_some() {
                                break;
                            }
                        }
                        best.map(|(_, ang)| ang)
                    };

                    if prev_settle_ticks > 0 {
                        // Boxed-in settle cooldown: stay 100% still (`vel = 0`, zero jitter) until
                        // cooldown ticks down or a periodic re-check discovers an open escape gap!
                        let recheck = prev_settle_ticks == 1 || prev_settle_ticks.is_multiple_of(6);
                        if recheck {
                            if let Some(esc_ang) = find_pinch_escape() {
                                out_escape_heading = esc_ang;
                                out_escape_ticks = 44;
                                out_settle_ticks = 0;
                                out_wall_side = 0;
                                out_wall_ticks = 0;
                                steer_x = esc_ang.cos();
                                steer_z = esc_ang.sin();
                            } else {
                                out_settle_ticks = prev_settle_ticks.saturating_sub(1).max(6);
                                yield_behind_blocker = true;
                            }
                        } else {
                            out_settle_ticks = prev_settle_ticks - 1;
                            yield_behind_blocker = true;
                        }
                    } else if prev_escape_ticks > 0 {
                        let ex = prev_escape_heading.cos();
                        let ez = prev_escape_heading.sin();
                        // Release early ONLY once the true `goal_dir` corridor is completely clear
                        // (3 depth probes: `probe1`, `probe2`, `probe2 * 1.55`) — NEVER abort escape
                        // to follow a static flow field back into the fortified cluster we just fled!
                        let goal_corridor_open = prev_escape_ticks <= 36
                            && dir_clear(goal_dir_x, goal_dir_z, probe1)
                            && dir_clear(goal_dir_x, goal_dir_z, probe2)
                            && dir_clear(goal_dir_x, goal_dir_z, probe2 * 1.55);
                        if goal_corridor_open {
                            // Clear of the building/cluster corner: steer smoothly toward goal!
                            steer_x = goal_dir_x;
                            steer_z = goal_dir_z;
                            out_escape_ticks = 0;
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                        } else if dir_clear(ex, ez, probe1) {
                            steer_x = ex;
                            steer_z = ez;
                            out_escape_heading = prev_escape_heading;
                            out_escape_ticks = prev_escape_ticks - 1;
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                        } else if let Some(esc_ang) = find_pinch_escape() {
                            steer_x = esc_ang.cos();
                            steer_z = esc_ang.sin();
                            out_escape_heading = esc_ang;
                            out_escape_ticks = 44;
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                        } else {
                            out_escape_ticks = 0;
                            out_settle_ticks = 12;
                            yield_behind_blocker = true;
                        }
                    } else if (out_wall_side == 0
                        && units.stuck_ticks.get(i).copied().unwrap_or(0) >= 10)
                        || prev_osc_ticks
                            >= if out_wall_side != 0 || is_formation_slot {
                                7
                            } else {
                                4
                            }
                    {
                        if let Some(esc_ang) = find_pinch_escape() {
                            steer_x = esc_ang.cos();
                            steer_z = esc_ang.sin();
                            out_escape_heading = esc_ang;
                            out_escape_ticks = 48;
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                        } else {
                            // Completely boxed in on all 360° -> settle cleanly to vel=0 (0 vibration!)
                            out_settle_ticks = 12;
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                            yield_behind_blocker = true;
                        }
                    }
                }

                if yield_behind_blocker {
                    flags &= !UNIT_FLAG_MOVING;
                    yielding_to_ally = true;
                    if is_move_like && dist <= crowd_r {
                        reached_goal = true;
                    }
                } else {
                    let desired_heading = steer_z.atan2(steer_x);
                    let cell = terrain.cell_at_world(pos_x, pos_z);
                    let supp = units
                        .suppression
                        .get(i)
                        .copied()
                        .unwrap_or(0.0)
                        .clamp(0.0, 1.0);
                    let supp_speed_mult = if matches!(kind, UnitKind::Infantry | UnitKind::Engineer)
                    {
                        1.0 - SUPPRESSION_MOVE_SLOW_MAX * supp
                    } else {
                        1.0
                    };
                    let base_speed =
                        kind.move_speed() * cell.speed_multiplier(kind) * supp_speed_mult;

                    // Infantry keep facing their active/recent combat target (even while walking
                    // backwards or strafing!) and smoothly turn back to movement velocity after
                    // 12 ticks (0.6 s) without a combat target. Foot soldiers step immediately
                    // along `desired_heading` (no vehicle-style U-turn overshoot).
                    let inf_combat_facing =
                        kind == UnitKind::Infantry && units.no_target_ticks[i] < 12;
                    let heli_retreating = kind == UnitKind::Helicopter
                        && units.heli_retreat_mode[i] != 0
                        && matches!(
                            front_order,
                            Some(UnitOrder::Move { .. } | UnitOrder::FormationSlot { .. })
                        );
                    let heli_combat_facing = kind == UnitKind::Helicopter
                        && units.no_target_ticks[i] < 12
                        && !heli_retreating;
                    let pre_heading_err = wrap_angle(desired_heading - hull).abs();
                    let tank_zero_vel = (units.vel_x[i] * units.vel_x[i]
                        + units.vel_z[i] * units.vel_z[i])
                        <= 0.25 * 0.25;
                    // #17: Tanks smoothly pivot in place when stopped (`vel <= 0.25`), settling
                    // into a FormationSlot, OR facing into a friendly wall/sandbag while
                    // initiating a wall-bypass turn!
                    let pivoting_in_place = (kind == UnitKind::Tank
                        && ((pre_heading_err > 0.85
                            && out_wall_side == 0
                            && (tank_zero_vel || is_formation_slot))
                            || (out_wall_side != 0 && pre_heading_err > 1.35)))
                        || (is_formation_slot
                            && kind == UnitKind::Helicopter
                            && !heli_combat_facing
                            && pre_heading_err > 0.85);
                    let turn_rate =
                        if (pivoting_in_place && is_formation_slot) || out_wall_side != 0 {
                            kind.hull_turn_rate() * 1.35
                        } else {
                            kind.hull_turn_rate()
                        };
                    // Foot soldiers stepping sideways for an allied Tank strafe smoothly without
                    // spinning their torso 180° back and forth (0 angular thrash).
                    let sidestepping_for_armor = incoming_ally_tank.is_some()
                        && matches!(kind, UnitKind::Infantry | UnitKind::Engineer);
                    if !inf_combat_facing && !heli_combat_facing && !sidestepping_for_armor {
                        hull = turn_toward(hull, desired_heading, turn_rate * dt);
                    }
                    let move_heading = match kind {
                        UnitKind::Infantry | UnitKind::Engineer => desired_heading,
                        UnitKind::Tank => hull,
                        UnitKind::Helicopter => {
                            if heli_combat_facing {
                                // Strafe/reverse along `desired_heading` while nose stays locked on target
                                desired_heading
                            } else {
                                hull
                            }
                        }
                    };

                    // FormationSlot exact arrival snap & smooth deceleration (0 overshoot, 0 orbiting)
                    let post_heading_err = wrap_angle(desired_heading - hull).abs();
                    if is_formation_slot
                        && dist <= base_speed * dt * 1.15
                        && (matches!(kind, UnitKind::Infantry | UnitKind::Engineer)
                            || heli_combat_facing
                            || post_heading_err < 0.90)
                        && can_move_to(target_x, target_z)
                    {
                        pos_x = target_x;
                        pos_z = target_z;
                        if let Some(slot_facing) = formation_facing {
                            if !inf_combat_facing && !heli_combat_facing {
                                hull = turn_toward(hull, slot_facing, kind.hull_turn_rate() * dt);
                            }
                        }
                        // Hold slot quietly for 1+ ticks until nearby teammates finish passing
                        flags &= !UNIT_FLAG_MOVING;
                    } else if pivoting_in_place {
                        // Tracked Tank / Helicopter pivots cleanly on the spot before rolling out
                        // (prevents wide U-turn arcs & neighbor collisions on 90°/180° turns).
                        flags |= UNIT_FLAG_MOVING;
                        yielding_to_ally = true;
                    } else {
                        let mut speed = base_speed;
                        if kind == UnitKind::Helicopter {
                            // Slower off-axis strafing/reversing when moving away from helicopter nose facing
                            speed *=
                                crate::combat::helicopter_strafe_speed_mult(move_heading, hull);
                        }
                        if is_formation_slot {
                            // Decelerate smoothly in the final 1.35 tiles for crisp slot settling
                            let decel_r = (base_speed * 0.42).max(1.35);
                            if dist < decel_r {
                                speed *= (dist / decel_r).clamp(0.32, 1.0);
                            }
                            // Slow forward roll while finishing a medium vehicle turn
                            if matches!(kind, UnitKind::Tank | UnitKind::Helicopter)
                                && post_heading_err > 0.35
                            {
                                speed *= (1.0 - (post_heading_err - 0.35) / 0.65).clamp(0.25, 1.0);
                            }
                        }

                        let mut step_vx = move_heading.cos() * speed;
                        let mut step_vz = move_heading.sin() * speed;

                        // Kill vibration via convoy velocity matching: clamp inward closing speed toward
                        // any adjacent friendly unit to at most that ally's outward speed (0 if stationary)!
                        let mut blocked_by_ally = false;
                        let mut blocked_by_static_ally = false;
                        let mut primary_block_n: Option<(f32, f32)> = None;
                        let mut damp_inward = |oi: usize| {
                            if oi == i || units.team[oi] != my_team {
                                return;
                            }
                            let of = units.flags[oi];
                            if (of & UNIT_FLAG_ALIVE) == 0
                                || (of & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                            {
                                return;
                            }
                            let ko =
                                UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                            let contact_mult = if is_formation_slot {
                                // Slightly tighter active-transit clearance so units pass smoothly
                                // between adjacent formation columns without wedging; friendly Tanks
                                // roll smoothly past allied Infantry who step aside and re-seat.
                                if kind == UnitKind::Tank
                                    && matches!(ko, UnitKind::Infantry | UnitKind::Engineer)
                                    && (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) == 0
                                {
                                    1.06
                                } else if kind == UnitKind::Tank && ko == UnitKind::Tank {
                                    1.24
                                } else {
                                    1.28
                                }
                            } else if kind == UnitKind::Tank && ko == UnitKind::Tank {
                                1.39
                            } else {
                                1.43
                            };
                            let contact_r = (my_r + ko.radius()) * contact_mult;
                            let ax = units.pos_x[oi] - pos_x;
                            let az = units.pos_z[oi] - pos_z;
                            let d_sq = ax * ax + az * az;
                            if d_sq > 1e-6 && d_sq < contact_r * contact_r {
                                let d = d_sq.sqrt();
                                let nx = ax / d;
                                let nz = az / d;
                                let vn = step_vx * nx + step_vz * nz;
                                let ally_vn =
                                    (units.vel_x[oi] * nx + units.vel_z[oi] * nz).max(0.0);
                                if vn > ally_vn {
                                    let excess = vn - ally_vn;
                                    step_vx -= nx * excess;
                                    step_vz -= nz * excess;
                                    blocked_by_ally = true;
                                    if (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0 {
                                        blocked_by_static_ally = true;
                                    }
                                    if primary_block_n.is_none() {
                                        primary_block_n = Some((nx, nz));
                                    }
                                }
                            }
                        };
                        if kind.is_air() {
                            spatial.for_each_air_unit(
                                pos_x,
                                pos_z,
                                my_r * 3.0 + 1.5,
                                &mut damp_inward,
                            );
                        } else {
                            spatial.for_each_ground_unit(
                                pos_x,
                                pos_z,
                                my_r * 3.0 + 1.5,
                                &mut damp_inward,
                            );
                        }

                        // If a FormationSlot, Wall-Bypass, or in-transit Move unit (`dist > crowd_r`)
                        // got head-on blocked by a friendly ally, apply a smooth tangential courtesy
                        // slide (trying BOTH sides if the preferred side is occupied by a static ally!)
                        // so tracked Tanks glide around scattered sandbags instead of freezing!
                        let mut eff_speed_sq = step_vx * step_vx + step_vz * step_vz;
                        if (is_formation_slot
                            || out_wall_side != 0
                            || (is_move_like && dist > crowd_r))
                            && blocked_by_ally
                            && eff_speed_sq < (speed * 0.40) * (speed * 0.40)
                        {
                            if out_wall_side != 0 {
                                step_vx = steer_x * speed * 0.72;
                                step_vz = steer_z * speed * 0.72;
                                eff_speed_sq = step_vx * step_vx + step_vz * step_vz;
                            } else if let Some((nx, nz)) = primary_block_n {
                                let tx = -nz;
                                let tz = nx;
                                let g_dot = tx * goal_dir_x + tz * goal_dir_z;
                                let pref_sign = if g_dot.abs() > 0.12 {
                                    g_dot.signum()
                                } else if (units.ids[i] & 1) == 0 {
                                    1.0
                                } else {
                                    -1.0
                                };
                                let signs: &[f32] = if blocked_by_static_ally {
                                    &[pref_sign, -pref_sign]
                                } else {
                                    &[pref_sign]
                                };
                                for &sign in signs {
                                    let probe_x = (pos_x + tx * sign * (my_r * 1.6).max(0.9))
                                        .clamp(min_b, max_x);
                                    let probe_z = (pos_z + tz * sign * (my_r * 1.6).max(0.9))
                                        .clamp(min_b, max_z);
                                    if is_formation_slot
                                        || (can_move_to(probe_x, probe_z)
                                            && !is_static_ally_at(probe_x, probe_z))
                                    {
                                        step_vx = tx * sign * speed * 0.65;
                                        step_vz = tz * sign * speed * 0.65;
                                        eff_speed_sq = step_vx * step_vx + step_vz * step_vz;
                                        if kind == UnitKind::Tank && blocked_by_static_ally {
                                            hull = turn_toward(
                                                hull,
                                                (tz * sign).atan2(tx * sign),
                                                kind.hull_turn_rate() * 1.35 * dt,
                                            );
                                        }
                                        break;
                                    }
                                }
                            }
                        }

                        if eff_speed_sq < (speed * 0.35) * (speed * 0.35) {
                            // Wedged behind allies with no clear tangential path -> stop cleanly (0 vibration).
                            // IMPORTANT (tick-75298 fix): only treat as polite `yielding_to_ally` when
                            // blocked by a MOVING ally! When frozen against a static/fortified ally, keep
                            // `yielding_to_ally = false` so stuck/pinch escape fires within 0.5s!
                            flags &= !UNIT_FLAG_MOVING;
                            yielding_to_ally = blocked_by_ally && !blocked_by_static_ally;
                            if blocked_by_ally
                                && is_move_like
                                && dist <= crowd_r
                                && blocking_allies > 0
                                && out_wall_side == 0
                            {
                                reached_goal = true;
                            }
                        } else {
                            let cand_x = (pos_x + step_vx * dt).clamp(min_b, max_x);
                            let cand_z = (pos_z + step_vz * dt).clamp(min_b, max_z);

                            if can_move_to(cand_x, cand_z) {
                                pos_x = cand_x;
                                pos_z = cand_z;
                                vel_x = step_vx;
                                vel_z = step_vz;
                                flags |= UNIT_FLAG_MOVING;
                            } else {
                                // Smooth normal-projected & footprint-aware tangent wall-sliding
                                // (handles building corners, 45° diagonal bridges, riverbanks, and
                                // avoids bouncing back into stationary/fortified friendly clusters!).
                                let mut slid = false;
                                if !kind.is_air() {
                                    let (tx, tz, t_viol) = terrain.footprint_clearance_vector(
                                        kind,
                                        cand_x,
                                        cand_z,
                                        my_r + margin,
                                    );
                                    let (bx, bz, b_viol) = building_aabb_clearance_vector(
                                        buildings,
                                        spatial,
                                        cand_x,
                                        cand_z,
                                        my_r + margin,
                                    );
                                    if t_viol > 0 || b_viol > 0 {
                                        let nx = tx + bx;
                                        let nz = tz + bz;
                                        let nlen = (nx * nx + nz * nz).sqrt();
                                        if nlen > 1e-4 {
                                            let ux = nx / nlen;
                                            let uz = nz / nlen;
                                            // Remove inward component along obstacle normal (-u)
                                            let vn = step_vx * ux + step_vz * uz;
                                            let mut pvx =
                                                if vn < 0.0 { step_vx - ux * vn } else { step_vx };
                                            let mut pvz =
                                                if vn < 0.0 { step_vz - uz * vn } else { step_vz };
                                            let p_len = (pvx * pvx + pvz * pvz).sqrt();
                                            if p_len < speed * 0.25 {
                                                // Head-on impact: pick tangent aligned with previous
                                                // velocity / bypass side / goal so we glide consistently.
                                                let tan_x = -uz;
                                                let tan_z = ux;
                                                let ref_x = if units.vel_x[i] * units.vel_x[i]
                                                    + units.vel_z[i] * units.vel_z[i]
                                                    > 0.25
                                                {
                                                    units.vel_x[i]
                                                } else {
                                                    goal_dir_x
                                                };
                                                let ref_z = if units.vel_x[i] * units.vel_x[i]
                                                    + units.vel_z[i] * units.vel_z[i]
                                                    > 0.25
                                                {
                                                    units.vel_z[i]
                                                } else {
                                                    goal_dir_z
                                                };
                                                let t_sign = if tan_x * ref_x + tan_z * ref_z >= 0.0
                                                {
                                                    1.0
                                                } else {
                                                    -1.0
                                                };
                                                pvx = tan_x * t_sign * speed * 0.85;
                                                pvz = tan_z * t_sign * speed * 0.85;
                                            } else {
                                                let scale = (speed * 0.85) / p_len;
                                                pvx *= scale;
                                                pvz *= scale;
                                            }
                                            let sx = (pos_x + pvx * dt).clamp(min_b, max_x);
                                            let sz = (pos_z + pvz * dt).clamp(min_b, max_z);
                                            if can_move_to(sx, sz) && !is_static_ally_at(sx, sz) {
                                                pos_x = sx;
                                                pos_z = sz;
                                                vel_x = pvx;
                                                vel_z = pvz;
                                                let ang = pvz.atan2(pvx);
                                                if !inf_combat_facing {
                                                    hull = turn_toward(
                                                        hull,
                                                        ang,
                                                        kind.hull_turn_rate() * dt,
                                                    );
                                                }
                                                flags |= UNIT_FLAG_MOVING;
                                                slid = true;
                                            }
                                        }
                                    }
                                }

                                if !slid {
                                    // Order slide probes by current velocity/bypass consistency so
                                    // wall-sliding never flips +/- tick-to-tick!
                                    let prefer_pos = if out_wall_side != 0 {
                                        out_wall_side > 0
                                    } else {
                                        let cross = move_heading.cos() * units.vel_z[i]
                                            - move_heading.sin() * units.vel_x[i];
                                        if cross.abs() > 0.15 {
                                            cross > 0.0
                                        } else {
                                            (units.ids[i] & 1) == 0
                                        }
                                    };
                                    let slide_mags: [f32; 4] = [0.35, 0.72, 1.12, 1.48];
                                    let first_s = if prefer_pos { 1.0_f32 } else { -1.0_f32 };
                                    'slide: for &mag in &slide_mags {
                                        for &s in &[first_s, -first_s] {
                                            let ang = move_heading + mag * s;
                                            let svx = ang.cos() * speed * 0.85;
                                            let svz = ang.sin() * speed * 0.85;
                                            let sx = (pos_x + svx * dt).clamp(min_b, max_x);
                                            let sz = (pos_z + svz * dt).clamp(min_b, max_z);
                                            if can_move_to(sx, sz) && !is_static_ally_at(sx, sz) {
                                                pos_x = sx;
                                                pos_z = sz;
                                                vel_x = svx;
                                                vel_z = svz;
                                                if !inf_combat_facing {
                                                    hull = turn_toward(
                                                        hull,
                                                        ang,
                                                        kind.hull_turn_rate() * dt,
                                                    );
                                                }
                                                flags |= UNIT_FLAG_MOVING;
                                                slid = true;
                                                break 'slide;
                                            }
                                        }
                                    }
                                }
                                if !slid {
                                    if can_move_to(cand_x, pos_z) {
                                        pos_x = cand_x;
                                        vel_x = step_vx;
                                        flags |= UNIT_FLAG_MOVING;
                                    } else if can_move_to(pos_x, cand_z) {
                                        pos_z = cand_z;
                                        vel_z = step_vz;
                                        flags |= UNIT_FLAG_MOVING;
                                    } else if !can_move_to(pos_x, pos_z) {
                                        // Currently grazing an edge (e.g. legacy checkpoint): steer smoothly inland
                                        let (tx, tz, _) = terrain.footprint_clearance_vector(
                                            kind,
                                            pos_x,
                                            pos_z,
                                            my_r + margin,
                                        );
                                        let (bx, bz, _) = building_aabb_clearance_vector(
                                            buildings,
                                            spatial,
                                            pos_x,
                                            pos_z,
                                            my_r + margin,
                                        );
                                        let vx = tx + bx;
                                        let vz = tz + bz;
                                        let vlen = (vx * vx + vz * vz).sqrt();
                                        if vlen > 1e-4 {
                                            let svx = (vx / vlen) * speed * 0.75;
                                            let svz = (vz / vlen) * speed * 0.75;
                                            pos_x = (pos_x + svx * dt).clamp(min_b, max_x);
                                            pos_z = (pos_z + svz * dt).clamp(min_b, max_z);
                                            vel_x = svx;
                                            vel_z = svz;
                                            flags |= UNIT_FLAG_MOVING;
                                        } else {
                                            flags &= !UNIT_FLAG_MOVING;
                                        }
                                    } else {
                                        flags &= !UNIT_FLAG_MOVING;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    } else {
        flags &= !UNIT_FLAG_MOVING;
    }

    if kind != UnitKind::Tank {
        turret = hull;
    }

    let ground_y = terrain.sample_height(pos_x, pos_z);
    let pos_y = if kind.is_air() {
        ground_y.max(0.0) + HELI_HOVER_ALTITUDE + 0.22 * (sim_time * 2.4 + phase).sin()
    } else {
        ground_y
    };

    // Infantry stealth in Forests
    if kind == UnitKind::Infantry {
        if terrain.cell_at_world(pos_x, pos_z) == TerrainCell::Forest {
            flags |= UNIT_FLAG_STEALTH;
        } else {
            flags &= !UNIT_FLAG_STEALTH;
        }
    }

    if kind == UnitKind::Helicopter {
        if units.rocket_count[i] == 0 {
            flags |= UNIT_FLAG_LOW_AMMO;
        } else {
            flags &= !UNIT_FLAG_LOW_AMMO;
        }
    }

    UnitStepOut {
        pos_x,
        pos_y,
        pos_z,
        vel_x,
        vel_z,
        hull_heading: hull,
        turret_heading: turret,
        target_x,
        target_z,
        flags,
        has_manual_order: units.has_manual_order[i],
        spawn_tracer: false,
        reached_goal,
        yielding_to_ally,
        wall_bypass_side: out_wall_side,
        wall_bypass_ticks: out_wall_ticks,
        escape_heading: out_escape_heading,
        escape_ticks: out_escape_ticks,
        osc_settle_ticks: out_settle_ticks,
    }
}

// ---------------------------------------------------------------------------
// Phase 0 Demo Mode Parallel Stepping (Preserved for Benchmarks & Tests)
// ---------------------------------------------------------------------------

fn compute_demo_unit_steps(
    units: &UnitStore,
    terrain: &TerrainGrid,
    tick: u32,
    out_slice: &mut [UnitStepOut],
) {
    #[cfg(feature = "parallel")]
    {
        out_slice.par_iter_mut().enumerate().for_each(|(i, out)| {
            *out = step_single_demo_unit(i, units, terrain, tick);
        });
    }

    #[cfg(not(feature = "parallel"))]
    {
        for (i, out) in out_slice.iter_mut().enumerate() {
            *out = step_single_demo_unit(i, units, terrain, tick);
        }
    }
}

#[inline]
fn step_single_demo_unit(
    i: usize,
    units: &UnitStore,
    terrain: &TerrainGrid,
    tick: u32,
) -> UnitStepOut {
    let dt = SIM_TICK_DT;
    let sim_time = (tick as f32) * dt;
    let id = units.ids[i];
    let kind = UnitKind::from_u8(units.kind[i]).unwrap_or(UnitKind::Infantry);
    let team = units.team[i];

    let mut pos_x = units.pos_x[i];
    let mut pos_z = units.pos_z[i];
    let mut hull = units.hull_heading[i];
    let mut turret = units.turret_heading[i];
    let mut target_x = units.target_x[i];
    let mut target_z = units.target_z[i];
    let mut flags = units.flags[i] & !UNIT_FLAG_SHOOTING;
    let mut has_manual = units.has_manual_order[i];
    let phase = units.phase[i];
    let rockets = units.rocket_count[i];

    let min_bound = 2.0_f32;
    let max_x = terrain.width as f32 - 2.0;
    let max_z = terrain.height as f32 - 2.0;

    if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0 {
        return UnitStepOut {
            pos_x,
            pos_y: units.pos_y[i],
            pos_z,
            vel_x: 0.0,
            vel_z: 0.0,
            hull_heading: hull,
            turret_heading: turret,
            target_x,
            target_z,
            flags: flags & !UNIT_FLAG_MOVING,
            has_manual_order: has_manual,
            spawn_tracer: false,
            reached_goal: false,
            yielding_to_ally: false,
            wall_bypass_side: 0,
            wall_bypass_ticks: 0,
            escape_heading: hull,
            escape_ticks: 0,
            osc_settle_ticks: 0,
        };
    }

    let mut vel_x = 0.0_f32;
    let mut vel_z = 0.0_f32;
    let mut spawn_tracer = false;

    if (flags & UNIT_FLAG_FORTIFIED) != 0 {
        flags &= !UNIT_FLAG_MOVING;
        let map_cx = terrain.width as f32 * 0.5;
        let map_cz = terrain.height as f32 * 0.5;
        let scan_angle =
            (map_cz - pos_z).atan2(map_cx - pos_x) + 0.35 * (sim_time * 0.9 + phase).sin();
        hull = turn_toward(hull, scan_angle, 2.0 * dt);
        turret = hull;
    } else {
        let mut dx = target_x - pos_x;
        let mut dz = target_z - pos_z;
        let dist_sq = dx * dx + dz * dz;

        if dist_sq < 6.25 {
            if has_manual != 0 {
                flags &= !UNIT_FLAG_MOVING;
                has_manual = 0;
            } else {
                let (nx, nz) = next_demo_waypoint(
                    id,
                    tick,
                    team,
                    kind,
                    units.home_x[i],
                    units.home_z[i],
                    terrain,
                );
                target_x = nx;
                target_z = nz;
                dx = target_x - pos_x;
                dz = target_z - pos_z;
            }
        }

        let new_dist_sq = dx * dx + dz * dz;
        if new_dist_sq > 0.25 {
            let desired_heading = dz.atan2(dx);
            hull = turn_toward(hull, desired_heading, kind.hull_turn_rate() * dt);

            let cell = terrain.cell_at_world(pos_x, pos_z);
            let speed = kind.move_speed() * cell.speed_multiplier(kind);

            let step_vx = hull.cos() * speed;
            let step_vz = hull.sin() * speed;
            let cand_x = (pos_x + step_vx * dt).clamp(min_bound, max_x);
            let cand_z = (pos_z + step_vz * dt).clamp(min_bound, max_z);

            if kind.is_air() || terrain.is_passable(kind, cand_x, cand_z) {
                pos_x = cand_x;
                pos_z = cand_z;
                vel_x = step_vx;
                vel_z = step_vz;
                flags |= UNIT_FLAG_MOVING;
            } else if terrain.is_passable(kind, cand_x, pos_z) {
                pos_x = cand_x;
                vel_x = step_vx;
                flags |= UNIT_FLAG_MOVING;
            } else if terrain.is_passable(kind, pos_x, cand_z) {
                pos_z = cand_z;
                vel_z = step_vz;
                flags |= UNIT_FLAG_MOVING;
            } else if has_manual == 0 {
                let (nx, nz) = next_demo_waypoint(
                    id.wrapping_add(17),
                    tick.wrapping_add(31),
                    team,
                    kind,
                    units.home_x[i],
                    units.home_z[i],
                    terrain,
                );
                target_x = nx;
                target_z = nz;
                flags &= !UNIT_FLAG_MOVING;
            } else {
                flags &= !UNIT_FLAG_MOVING;
            }
        } else {
            flags &= !UNIT_FLAG_MOVING;
        }
    }

    if kind == UnitKind::Tank {
        let sector_x = if team == 0 { 148.0 } else { 108.0 };
        let sector_z = if team == 0 { 108.0 } else { 148.0 };
        let aim =
            (sector_z - pos_z).atan2(sector_x - pos_x) + 0.55 * (sim_time * 0.75 + phase).sin();
        turret = turn_toward(turret, aim, kind.turret_turn_rate() * dt);
    } else {
        turret = hull;
    }

    let ground_y = terrain.sample_height(pos_x, pos_z);
    let pos_y = if kind.is_air() {
        ground_y.max(0.0) + HELI_HOVER_ALTITUDE + 0.22 * (sim_time * 2.4 + phase).sin()
    } else {
        ground_y
    };

    if kind == UnitKind::Infantry {
        if terrain.cell_at_world(pos_x, pos_z) == TerrainCell::Forest {
            flags |= UNIT_FLAG_STEALTH;
        } else {
            flags &= !UNIT_FLAG_STEALTH;
        }
    }

    if kind == UnitKind::Helicopter {
        if rockets == 0 {
            flags |= UNIT_FLAG_LOW_AMMO;
        } else {
            flags &= !UNIT_FLAG_LOW_AMMO;
        }
    }

    if kind != UnitKind::Engineer {
        let map_cx = terrain.width as f32 * 0.5;
        let map_cz = terrain.height as f32 * 0.5;
        let dist_center_sq = (pos_x - map_cx).powi(2) + (pos_z - map_cz).powi(2);
        if dist_center_sq < 62.0 * 62.0
            && (tick.wrapping_add(id.wrapping_mul(13))).is_multiple_of(73)
        {
            flags |= UNIT_FLAG_SHOOTING;
            spawn_tracer = true;
        }
    }

    UnitStepOut {
        pos_x,
        pos_y,
        pos_z,
        vel_x,
        vel_z,
        hull_heading: hull,
        turret_heading: turret,
        target_x,
        target_z,
        flags,
        has_manual_order: has_manual,
        spawn_tracer,
        reached_goal: false,
        yielding_to_ally: false,
        wall_bypass_side: 0,
        wall_bypass_ticks: 0,
        escape_heading: hull,
        escape_ticks: 0,
        osc_settle_ticks: 0,
    }
}

#[inline]
fn next_demo_waypoint(
    id: u32,
    tick: u32,
    team: u8,
    kind: UnitKind,
    home_x: f32,
    home_z: f32,
    terrain: &TerrainGrid,
) -> (f32, f32) {
    let mut h = (id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (tick as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 30;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;

    let u0 = ((h & 0xFFFF) as f32) / 65535.0;
    let u1 = (((h >> 16) & 0xFFFF) as f32) / 65535.0;
    let choice = ((h >> 32) % 6) as usize;

    let (cx, cz, spread) = if kind.is_air() {
        let air_anchors: [(f32, f32); 6] = [
            (128.0, 128.0),
            (72.0, 72.0),
            (184.0, 184.0),
            (64.0, 192.0),
            (192.0, 64.0),
            (128.0, 48.0),
        ];
        let (ax, az) = air_anchors[choice];
        (ax, az, 46.0)
    } else if kind == UnitKind::Engineer {
        if team == 0 {
            let anchors = [
                (44.0, 212.0),
                (82.0, 174.0),
                (108.0, 148.0),
                (home_x, home_z),
                (58.0, 206.0),
                (94.0, 162.0),
            ];
            let (ax, az) = anchors[choice];
            (ax, az, 18.0)
        } else {
            let anchors = [
                (212.0, 44.0),
                (174.0, 82.0),
                (148.0, 108.0),
                (home_x, home_z),
                (198.0, 50.0),
                (162.0, 94.0),
            ];
            let (ax, az) = anchors[choice];
            (ax, az, 18.0)
        }
    } else if team == 0 {
        let anchors = [
            (126.0, 130.0),
            (76.0, 80.0),
            (176.0, 180.0),
            (96.0, 156.0),
            (64.0, 186.0),
            (home_x, home_z),
        ];
        let (ax, az) = anchors[choice];
        (ax, az, 26.0)
    } else {
        let anchors = [
            (130.0, 126.0),
            (80.0, 76.0),
            (180.0, 176.0),
            (160.0, 100.0),
            (192.0, 70.0),
            (home_x, home_z),
        ];
        let (ax, az) = anchors[choice];
        (ax, az, 26.0)
    };

    let raw_x = (cx + (u0 - 0.5) * 2.0 * spread).clamp(4.0, terrain.width as f32 - 4.0);
    let raw_z = (cz + (u1 - 0.5) * 2.0 * spread).clamp(4.0, terrain.height as f32 - 4.0);

    if kind.is_air() {
        (raw_x, raw_z)
    } else {
        terrain.find_nearest_passable(kind, raw_x, raw_z, 10)
    }
}

fn step_demo_projectiles(projs: &mut ProjectileStore, terrain: &TerrainGrid) {
    let dt = SIM_TICK_DT;
    let max_x = terrain.width as f32 - 1.0;
    let max_z = terrain.height as f32 - 1.0;

    let mut i = 0;
    while i < projs.len() {
        projs.prev_x[i] = projs.pos_x[i];
        projs.prev_y[i] = projs.pos_y[i];
        projs.prev_z[i] = projs.pos_z[i];

        projs.pos_x[i] += projs.vel_x[i] * dt;
        projs.pos_y[i] += projs.vel_y[i] * dt;
        projs.pos_z[i] += projs.vel_z[i] * dt;
        projs.age_sec[i] += dt;

        let out_of_bounds = projs.pos_x[i] < 0.0
            || projs.pos_x[i] > max_x
            || projs.pos_z[i] < 0.0
            || projs.pos_z[i] > max_z;
        let hit_ground = projs.pos_y[i] <= terrain.sample_height(projs.pos_x[i], projs.pos_z[i]);
        let expired = projs.age_sec[i] >= projs.max_age_sec[i];

        if hit_ground && (projs.flags[i] & PROJ_FLAG_IMPACTED) == 0 {
            projs.flags[i] |= PROJ_FLAG_IMPACTED;
        }

        if out_of_bounds || expired || hit_ground {
            projs.swap_remove(i);
        } else {
            i += 1;
        }
    }
}
