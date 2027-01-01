//! Fixed 20 Hz simulation tick pipeline (`World`) for Ochre Alert.
//!
//! Supports both:
//! - Full playable matches (`World::new_match`) up to 32 players / 8 teams with
//!   spatial hashing, multi-layer LRU flow fields, parallel per-team FoW, two-tier
//!   ballistics with full friendly fire, fortify, stealth, tank crush, civilian
//!   garrison collapse, manual Helipad reloads, cooperative Engineers, and auto-respawn.

mod barrages;
mod combat_step;
mod commands;
mod crops;
mod economy;
mod footprint;
mod groups;
mod hearing;
mod orders;
mod placement;
mod selection;
mod steering;
mod telemetry;
mod visibility;

pub use crops::FlattenedCrops;
pub use telemetry::PathingTelemetry;
pub use visibility::LastSeenCivState;

use crate::checkpoint::WorldCheckpoint;
use crate::combat::{resolve_tank_crush, PlannedCombat};
use crate::fow::FowSystem;
use crate::map_features::MapFeatures;
use crate::map_layout::{self, layout_for_seed};
use crate::pathfind::FlowFieldCache;
use crate::soa::{BuildingStore, ProjectileStore, ScrapStore, UnitSpawn, UnitStore};
use crate::spatial::SpatialHash;
use crate::spotting::{SpotDemand, SpottingSystem};
use crate::terrain::{MapMetadata, TerrainGrid};
use crate::types::{
    clamp_team_count, nearest_map_size, ActiveMapPing, MapPingFxEvent, MatchConfig, MatchStatus,
    MechanicsCounters, Noise, PendingArtilleryStrike, PlayerState, SmokeCloud, UnitKind,
    WorldFxQueue, MAP_PING_DURATION_TICKS, MAX_PLAYERS, MAX_TEAMS, NEUTRAL_ID, SIM_TICK_DT,
    UNIT_FLAG_ALIVE,
};
use crate::vars::{defaults, GameVars};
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
    flags: u32,
    reached_goal: bool,
    steer: (f32, f32),
    want: (f32, f32),
    way_rank: u8,
    calm_ticks: u8,
    /// New post, if it changes.
    post: Option<(f32, f32)>,
}

/// Complete authoritative/client simulation world state.
///
/// Architectural invariant: serialized fields (`vars`, `tick`, `players`, `units`, `buildings`,
/// `scrap`, `projectiles`, `flattened_crops`, `fow`, `terrain.{heights,cells,bridges,obstacle_version}`,
/// `pending_artillery`, `smoke_clouds`, `map_pings`, `noises`, `pending_map_ping_fx`, alert/ping
/// throttles, `last_seen_civ`) are the sole source of simulation truth. Derived caches (`spatial`,
/// `flow_fields`, `terrain.{building_occ,river_sdf,fow}`, and `*_scratch` vectors) must remain
/// strictly pure functions of authoritative state so checkpoint restore and rewind never diverge.
#[derive(Debug, Clone)]
pub struct World {
    /// Game variables. Change them with [`World::set_vars`].
    pub vars: GameVars,
    /// Whether [`World::run_console_command`] works.
    pub cheats_allowed: bool,
    pub tick: u32,
    pub paused: bool,
    headless: bool,
    pub match_status: MatchStatus,
    pub team_count: u8,
    pub local_player_id: u8,
    pub local_team_id: u8,
    pub selected_building_id: u32,

    next_entity_id: u32,
    pub map_metadata: Option<MapMetadata>,
    pub map_features: MapFeatures,
    pub terrain: TerrainGrid,
    pub flattened_crops: FlattenedCrops,
    pub spatial: SpatialHash,
    pub flow_fields: FlowFieldCache,
    pub fow: FowSystem,
    /// Multi-spotter indirect fire tracks (latency, error, capacity, bracketing).
    pub spotting: SpottingSystem,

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
    /// Recent gunfire that some team has heard, but not seen.
    pub noises: Vec<Noise>,
    /// Per-tick map ping FX events (cleared each tick alongside `self.fx`).
    pub fx_map_pings: Vec<MapPingFxEvent>,
    /// Map ping FX events queued between `step()` calls so `SimBridge::tick()` always publishes them.
    pub(crate) pending_map_ping_fx: Vec<MapPingFxEvent>,

    unit_step_scratch: Vec<UnitStepOut>,
    combat_aim_scratch: Vec<Option<PlannedCombat>>,
    spot_demands_scratch: Vec<Vec<SpotDemand>>,
    infantry_no_enemy_scratch: Vec<bool>,
    prev_pos_scratch: Vec<(f32, f32)>,
    sep_push_x: Vec<f32>,
    sep_push_z: Vec<f32>,
    sep_contacts: Vec<u8>,

    // Per-player tactical under-attack alert & map-ping throttle timestamps
    last_bldg_alert_tick: [u32; MAX_PLAYERS],
    last_unit_alert_tick: [u32; MAX_PLAYERS],
    last_map_ping_tick: [Option<u32>; MAX_PLAYERS],

    // Continuous per-tick motion telemetry counters (resettable via `reset_motion_metrics()`)
    motion_angular_thrash_events: u32,
    motion_stutter_ticks: u32,
    motion_chokepoint_crossings: u32,
}

/// Tiles between the starting engineers of a team, if there is room.
const SPAWN_SPACING: f32 = 12.0;

/// Where the `slot`-th of `team_size` players starts, relative to the center of a spawn region.
///
/// The places are the points of a triangular grid from the center outwards, so that everyone is
/// equally far from their nearest teammates. The grid shrinks if the team would not fit in `radius`.
/// It is turned by `heading`, so that teams on opposite sides of the map start alike.
fn spawn_offset(slot: usize, team_size: usize, radius: f32, heading: f32) -> (f32, f32) {
    // In units of the spacing. Three rings have room for 37 players, more than there can be.
    let mut points: Vec<(f32, f32)> = Vec::with_capacity(37);
    for row in -3_i32..=3 {
        for column in -3_i32..=3 {
            if (row + column).abs() <= 3 {
                let along = column as f32 + row as f32 * 0.5;
                points.push((along, row as f32 * 0.75_f32.sqrt()));
            }
        }
    }
    let dist = |&(x, z): &(f32, f32)| (x * x + z * z).sqrt();
    // The first ones after the center are beside it, seen from the center of the map. Distances
    // are rounded so that those of a ring count as equal.
    let order = |p: &(f32, f32)| {
        (
            (dist(p) * 100.0).round() as i32,
            (-p.0.abs() * 100.0) as i32,
        )
    };
    points.sort_by_key(order);
    let outermost = dist(&points[team_size.clamp(1, points.len()) - 1]);
    let spacing = SPAWN_SPACING.min(radius / outermost.max(1e-3));
    let (side, forward) = points[slot % points.len()];
    let (sin, cos) = heading.sin_cos();
    (
        (forward * cos - side * sin) * spacing,
        (forward * sin + side * cos) * spacing,
    )
}

impl World {
    /// Creates an empty world backed by `terrain`.
    pub fn new(terrain: TerrainGrid, unit_capacity: usize) -> Self {
        let w = terrain.width;
        let h = terrain.height;
        Self {
            vars: defaults().clone(),
            cheats_allowed: false,
            tick: 0,
            paused: false,
            headless: false,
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
            spotting: SpottingSystem::new(2),
            terrain,
            flattened_crops: FlattenedCrops::default(),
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
            noises: Vec::new(),
            fx_map_pings: Vec::new(),
            pending_map_ping_fx: Vec::new(),
            unit_step_scratch: Vec::with_capacity(unit_capacity),
            combat_aim_scratch: Vec::with_capacity(unit_capacity),
            spot_demands_scratch: Vec::with_capacity(unit_capacity),
            infantry_no_enemy_scratch: Vec::with_capacity(unit_capacity),
            prev_pos_scratch: Vec::with_capacity(unit_capacity),
            sep_push_x: Vec::with_capacity(unit_capacity),
            sep_push_z: Vec::with_capacity(unit_capacity),
            sep_contacts: Vec::new(),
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
        let (terrain, meta, features) = match &config.layout {
            Some(layout) => map_layout::build(layout),
            None => {
                let size = nearest_map_size(config.map_width, config.map_height);
                let teams = clamp_team_count(config.team_count);
                let layout = layout_for_seed(config.map, config.seed, teams, size);
                map_layout::build(&layout.expect("maps come in this size and team count"))
            }
        };
        let est_units = (config.players.len() * (config.unit_cap_per_player as usize)).min(2400);
        let mut world = Self::new(terrain, est_units.max(128));
        world.map_features = features;
        world.team_count = meta.team_count;
        world.fow = FowSystem::new(world.terrain.width, world.terrain.height, world.team_count);
        world.spotting = SpottingSystem::new(world.team_count);

        // Spawn destructible civilian buildings from map metadata and register footprints
        for civ in &meta.civilian_buildings {
            let y = world.terrain.sample_height(civ.x, civ.z);
            let id = world.alloc_entity_id();
            let (fx, fz) = civ.footprint();
            let i = world.buildings.spawn(
                &world.vars,
                id,
                civ.kind,
                NEUTRAL_ID,
                NEUTRAL_ID,
                civ.x,
                y,
                civ.z,
                1.0,
                0,
            );
            world.buildings.set_look(i, civ.look);
            world
                .terrain
                .set_building_footprint(id, civ.x, civ.z, fx, fz, true);
        }

        // Spawn targetable, destructible, repairable bridge entities without occupying ground tiles
        let bridges_snapshot = world.terrain.bridges.clone();
        for (bridge_idx, b) in bridges_snapshot.iter().enumerate() {
            if !b.destructible {
                continue;
            }
            let [cx, cz] = b.center();
            let id = world.alloc_entity_id();
            let flags = if b.destroyed {
                crate::types::BLDG_FLAG_RUINED
            } else {
                0
            };
            let bi = world.buildings.spawn(
                &world.vars,
                id,
                crate::types::BuildingKind::Bridge,
                NEUTRAL_ID,
                NEUTRAL_ID,
                cx,
                b.deck_height,
                cz,
                1.0,
                flags,
            );
            world.buildings.look[bi] = bridge_idx as u8;
            if b.destroyed {
                world.buildings.hp[bi] = 0.0;
            }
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
        let mut team_sizes = [0usize; 8];
        for p in &config.players {
            team_sizes[(p.team_id % world.team_count) as usize] += 1;
        }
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
            let team_size = team_sizes[tid];
            let to_center = (world.terrain.height as f32 * 0.5 - sr.center_z)
                .atan2(world.terrain.width as f32 * 0.5 - sr.center_x);
            let (dx, dz) = spawn_offset(slot_in_team, team_size, sr.radius, to_center);
            let raw_x = (sr.center_x + dx).clamp(4.0, world.terrain.width as f32 - 4.0);
            let raw_z = (sr.center_z + dz).clamp(4.0, world.terrain.height as f32 - 4.0);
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

            world.units.spawn(
                &world.vars,
                UnitSpawn {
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
                },
            );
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
            .update(&world.vars, &world.terrain, &world.units, &world.buildings);
        world.update_last_seen_civilian_buildings();
        world
            .fow
            .sync_tile_grid(world.local_team_id, &mut world.terrain);
        world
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

    pub(crate) fn alert_throttle_snapshot(&self) -> (Vec<u32>, Vec<u32>, Vec<Option<u32>>) {
        (
            self.last_bldg_alert_tick.to_vec(),
            self.last_unit_alert_tick.to_vec(),
            self.last_map_ping_tick.to_vec(),
        )
    }

    /// Validates and reconstructs a live [`World`] from a deserialized [`WorldCheckpoint`].
    pub fn try_from_checkpoint_struct(mut cp: WorldCheckpoint) -> Result<Self, String> {
        cp.validate()?;
        Ok(Self::from_checkpoint_struct(cp))
    }

    /// Reconstructs a live [`World`] from a deserialized [`WorldCheckpoint`].
    pub fn from_checkpoint_struct(mut cp: WorldCheckpoint) -> Self {
        cp.units.rebuild_index();
        cp.buildings.rebuild_index();
        cp.scrap.rebuild_index();
        cp.projectiles.fill_missing_columns();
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
        cp.terrain.rebuild_building_occ(&cp.buildings);
        let mut last_bldg_alert_tick = [0; MAX_PLAYERS];
        for (dst, &src) in last_bldg_alert_tick
            .iter_mut()
            .zip(cp.last_bldg_alert_tick.iter())
        {
            *dst = src;
        }
        let mut last_unit_alert_tick = [0; MAX_PLAYERS];
        for (dst, &src) in last_unit_alert_tick
            .iter_mut()
            .zip(cp.last_unit_alert_tick.iter())
        {
            *dst = src;
        }
        let mut last_map_ping_tick = [None; MAX_PLAYERS];
        if !cp.last_map_ping_tick.is_empty() {
            for (dst, &src) in last_map_ping_tick
                .iter_mut()
                .zip(cp.last_map_ping_tick.iter())
            {
                *dst = src;
            }
        } else {
            for ping in &cp.map_pings {
                let pid = ping.player_id as usize;
                if pid < MAX_PLAYERS {
                    last_map_ping_tick[pid] = Some(
                        last_map_ping_tick[pid].map_or(ping.tick, |prev: u32| prev.max(ping.tick)),
                    );
                }
            }
        }
        let cap = cp.units.len().max(128);
        let mut world = Self {
            vars: cp.vars.unwrap_or_else(|| defaults().clone()),
            cheats_allowed: cp.cheats_allowed,
            tick: cp.tick,
            paused: cp.paused,
            headless: false,
            match_status: cp.match_status,
            team_count: cp.team_count,
            local_player_id: cp.local_player_id,
            local_team_id: cp.local_team_id,
            selected_building_id: cp.selected_building_id,
            next_entity_id: cp.next_entity_id.max(1),
            map_metadata: cp.map_metadata,
            map_features: cp.map_features,
            spatial: SpatialHash::new(w, h),
            flow_fields: {
                let mut fields = FlowFieldCache::new(w, h);
                fields.restore_dug_in(cp.dug_in);
                fields
            },
            fow: cp.fow,
            spotting: if cp.spotting.teams.len() >= (cp.team_count as usize).max(1) {
                cp.spotting
            } else {
                let mut s = cp.spotting;
                s.teams
                    .resize_with((cp.team_count as usize).clamp(1, MAX_TEAMS), Vec::new);
                s
            },
            terrain: cp.terrain,
            flattened_crops: cp.flattened_crops,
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
            noises: cp.noises,
            fx_map_pings: Vec::new(),
            pending_map_ping_fx: cp.pending_map_ping_fx,
            unit_step_scratch: Vec::with_capacity(cap),
            combat_aim_scratch: Vec::with_capacity(cap),
            spot_demands_scratch: Vec::with_capacity(cap),
            infantry_no_enemy_scratch: Vec::with_capacity(cap),
            prev_pos_scratch: Vec::with_capacity(cap),
            sep_push_x: Vec::with_capacity(cap),
            sep_push_z: Vec::with_capacity(cap),
            sep_contacts: Vec::new(),
            last_bldg_alert_tick,
            last_unit_alert_tick,
            last_map_ping_tick,
            motion_angular_thrash_events: 0,
            motion_stutter_ticks: 0,
            motion_chokepoint_crossings: 0,
        };
        world
            .spatial
            .rebuild(&world.units, &world.buildings, &world.scrap);
        world.update_last_seen_civilian_buildings();
        world
            .fow
            .sync_tile_grid(world.local_team_id, &mut world.terrain);
        world.reset_motion_metrics();
        world
    }

    #[inline]
    pub fn set_headless(&mut self, headless: bool) {
        self.headless = headless;
    }

    #[inline]
    pub fn is_headless(&self) -> bool {
        self.headless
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
        // Passengers can't do anything until the helicopter lets them out.
        if self.units.owner[ui] != player_id || self.units.transport_id[ui] != 0 {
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
        self.forget_old_noises();

        let dt = SIM_TICK_DT;
        self.rebuild_spatial_hash();
        self.prepare_order_targets_and_flow_fields();

        self.move_units(dt);
        self.resolve_iterative_separation(4);
        self.resolve_footprint_clearance();
        self.measure_velocities(dt);
        self.update_stationary_timers(dt);
        if !self.headless {
            self.record_motion_telemetry();
        }
        if self.tick.is_multiple_of(5) {
            self.detect_stuck_units();
        }
        self.rebuild_spatial_hash();

        self.carry_out_orders(dt);
        resolve_tank_crush(
            &mut self.units,
            &mut self.scrap,
            &self.spatial,
            &mut self.counters,
        );
        self.flatten_crops_under_tanks();
        self.step_stealth_and_fow(dt);
        self.step_combat();
        self.refill_ready_racks(dt);
        self.step_economy_production_victory(dt);
        // Units and buildings have died and been created.
        self.rebuild_spatial_hash();
    }

    fn rebuild_spatial_hash(&mut self) {
        self.spatial
            .rebuild(&self.units, &self.buildings, &self.scrap);
    }

    /// Tanks reload their ready rack while the cannon isn't firing.
    fn refill_ready_racks(&mut self, dt: f32) {
        for i in 0..self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) != 0
                && self.units.kind[i] == UnitKind::Tank as u8
                && self.units.weapon_cd[i] <= 0.0
                && self.units.ready_rack[i] < self.vars.tank.ready_rack
            {
                self.units.ready_rack_refill_sec[i] += dt;
                while self.units.ready_rack_refill_sec[i] + 1e-4
                    >= self.vars.tank.ready_rack_refill_time
                    && self.units.ready_rack[i] < self.vars.tank.ready_rack
                {
                    self.units.ready_rack_refill_sec[i] = (self.units.ready_rack_refill_sec[i]
                        - self.vars.tank.ready_rack_refill_time)
                        .max(0.0);
                    self.units.ready_rack[i] += 1;
                }
                if self.units.ready_rack[i] >= self.vars.tank.ready_rack {
                    self.units.ready_rack_refill_sec[i] = 0.0;
                }
            }
        }
    }
}
