//! Fixed 20 Hz simulation tick pipeline (`World`) for Ochre Alert.
//!
//! Supports both:
//! - Full playable matches (`World::new_match`) up to 32 players / 8 teams with
//!   spatial hashing, multi-layer LRU flow fields, parallel per-team FoW, two-tier
//!   ballistics with full friendly fire, fortify, stealth, tank crush, civilian
//!   garrison collapse, manual Helipad reloads, cooperative Engineers, and auto-respawn.
//! - Phase 0 stress-test demo mode (`World::new_phase0_demo`) with 2,000 autonomous units.

use std::f32::consts::TAU;

#[cfg(feature = "parallel")]
use rayon::prelude::*;

use crate::abi::{
    CommandType, SimCommand, CMD_FLAG_ADDITIVE, CMD_FLAG_FORMATION, CMD_FLAG_SHIFT_QUEUE,
    CMD_FLAG_SUBTRACTIVE,
};
use crate::combat::{
    acquire_and_plan_fire, cleanup_destroyed_entities, execute_fire_actions, resolve_tank_crush,
    step_ordnance_and_splash, FireAction,
};
use crate::demo::generate_phase0_demo;
use crate::fow::FowSystem;
use crate::pathfind::{FlowFieldCache, NavLayer};
use crate::soa::{BuildingStore, ProjectileStore, ScrapStore, UnitSpawn, UnitStore};
use crate::spatial::SpatialHash;
use crate::terrain::{generate_procedural_map, MapMetadata, TerrainGrid};
use crate::types::{
    turn_toward, BuildingKind, MatchConfig, MatchStatus, MechanicsCounters, PlayerCommand,
    PlayerState, ProjectileKind, TerrainCell, UnitKind, UnitOrder, WorldFxQueue, BLDG_FLAG_ALIVE,
    BLDG_FLAG_PRODUCING, BLDG_FLAG_RELOADING_HELI, BLDG_FLAG_SELECTED,
    BLDG_FLAG_UNDER_CONSTRUCTION, BUILD_CANCEL_REFUND_RATIO, DEFAULT_DEMO_UNITS,
    ENGINEER_RESPAWN_COOLDOWN_SEC, ENGINEER_SALVAGE_SEC, FORTIFY_DIG_IN_SEC, FORTIFY_PACK_UP_SEC,
    HELIPAD_RELOAD_SEC, HELI_HOVER_ALTITUDE, HELI_MAX_ROCKETS, NEUTRAL_ID, PROJ_FLAG_IMPACTED,
    SCRAP_FLAG_ACTIVE, SCRAP_FLAG_SALVAGING, SIM_TICK_DT, STEALTH_DETECT_RADIUS, UNIT_FLAG_ALIVE,
    UNIT_FLAG_FORTIFIED, UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_LOW_AMMO,
    UNIT_FLAG_MOVING, UNIT_FLAG_REVEALED, UNIT_FLAG_SELECTED, UNIT_FLAG_SHOOTING,
    UNIT_FLAG_STEALTH, UNIT_FLAG_WORKING,
};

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

    unit_step_scratch: Vec<UnitStepOut>,
    combat_aim_scratch: Vec<Option<(f32, Option<FireAction>)>>,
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
            unit_step_scratch: Vec::with_capacity(unit_capacity),
            combat_aim_scratch: Vec::with_capacity(unit_capacity),
        }
    }

    /// Creates a full playable match (1v1 up to 16v16 / 8v8v8v8) per DESIGN.md Section 2.
    ///
    /// Each player starts in their team's spawn zone with **1 Engineer** and `starting_credits`.
    pub fn new_match(config: MatchConfig) -> Self {
        let (terrain, meta) = generate_procedural_map(
            config.seed,
            config.map_width,
            config.map_height,
            config.team_count,
            config.biome,
        );
        let est_units = (config.players.len() * (config.unit_cap_per_player as usize)).min(2400);
        let mut world = Self::new(terrain, est_units.max(128));
        world.team_count = config.team_count.clamp(2, 8);
        world.fow = FowSystem::new(config.map_width, config.map_height, world.team_count);
        world.demo_mode = false;

        // Spawn destructible civilian buildings from map metadata and register footprints
        for civ in &meta.civilian_buildings {
            let y = world.terrain.sample_height(civ.x, civ.z);
            let id = world.alloc_entity_id();
            let (fx, fz) = civ.kind.footprint();
            world
                .buildings
                .spawn(id, civ.kind, NEUTRAL_ID, NEUTRAL_ID, civ.x, y, civ.z, 1.0, 0);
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
                unit_count: 0,
                unit_cap: config.unit_cap_per_player,
                engineer_respawn_timer: 0.0,
                has_built_production: false,
                total_scrap_collected: 0,
                units_killed: 0,
                units_lost: 0,
            })
            .collect();

        let mut team_slot_counts = [0usize; 8];
        for p in &config.players {
            let pid = p.player_id as usize;
            let tid = (p.team_id % world.team_count) as usize;
            world.players[pid] = PlayerState {
                player_id: p.player_id,
                team_id: tid as u8,
                credits: config.starting_credits,
                passive_income_per_sec: config.passive_income_per_sec,
                unit_count: 1,
                unit_cap: config.unit_cap_per_player,
                engineer_respawn_timer: 0.0,
                has_built_production: false,
                total_scrap_collected: 0,
                units_killed: 0,
                units_lost: 0,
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
            let raw_x = (sr.center_x + ang.cos() * dist).clamp(4.0, world.terrain.width as f32 - 4.0);
            let raw_z = (sr.center_z + ang.sin() * dist).clamp(4.0, world.terrain.height as f32 - 4.0);
            let (px, pz) = world
                .terrain
                .find_nearest_passable(UnitKind::Engineer, raw_x, raw_z, 12);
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
        world.spatial.rebuild(&world.units, &world.buildings, &world.scrap);
        world.fow.update(&world.terrain, &world.units, &world.buildings);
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
        self.fow.is_unit_visible_to_team(&self.units, unit_idx, viewer_team)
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

    /// Takes the accumulated FX events from the latest tick and leaves `self.fx` empty.
    pub fn drain_fx_events(&mut self) -> WorldFxQueue {
        std::mem::take(&mut self.fx)
    }

    /// Spawns a unit directly (convenient for tests, scenarios, and production completion).
    pub fn spawn_match_unit(
        &mut self,
        kind: UnitKind,
        team: u8,
        owner: u8,
        x: f32,
        z: f32,
        heading: f32,
    ) -> u32 {
        let (px, pz) = if kind.is_air() {
            (
                x.clamp(2.5, self.terrain.width as f32 - 2.5),
                z.clamp(2.5, self.terrain.height as f32 - 2.5),
            )
        } else {
            self.terrain.find_nearest_passable(kind, x, z, 10)
        };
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
            ps.unit_count = ps.unit_count.saturating_add(1);
        }
        id
    }

    /// Spawns a building directly and registers its terrain footprint (useful for tests & build arrival).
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
        self.terrain
            .set_building_footprint(id, x, z, fx, fz, true);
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

    /// Validates and applies a [`PlayerCommand`] from a human client or AI bot.
    pub fn apply_player_command(&mut self, cmd: PlayerCommand) {
        match cmd {
            PlayerCommand::Move {
                player_id,
                unit_ids,
                x,
                z,
                shift_queue,
            } => {
                let cx = x.clamp(2.5, self.terrain.width as f32 - 2.5);
                let cz = z.clamp(2.5, self.terrain.height as f32 - 2.5);
                let count = unit_ids.len().max(1);
                let cols = ((count as f32).sqrt().ceil() as usize).max(1);
                for (slot, uid) in unit_ids.into_iter().enumerate() {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        let ox = ((slot % cols) as f32 - (cols.saturating_sub(1) as f32) * 0.5) * 2.1;
                        let oz = ((slot / cols) as f32) * 2.1;
                        let tx = (cx + ox).clamp(2.5, self.terrain.width as f32 - 2.5);
                        let tz = (cz + oz).clamp(2.5, self.terrain.height as f32 - 2.5);
                        self.push_unit_order(ui, UnitOrder::Move { x: tx, z: tz }, shift_queue);
                    }
                }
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
                let count = unit_ids.len().max(1);
                let step = spacing.clamp(1.2, 6.0);
                let cols = ((count as f32).sqrt().ceil() as usize).max(1);
                let right_x = -facing_rad.sin();
                let right_z = facing_rad.cos();
                let back_x = -facing_rad.cos();
                let back_z = -facing_rad.sin();
                let max_x = self.terrain.width as f32 - 2.5;
                let max_z = self.terrain.height as f32 - 2.5;

                for (slot, uid) in unit_ids.into_iter().enumerate() {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        let row = slot / cols;
                        let col = slot % cols;
                        let lateral = (col as f32 - (cols.saturating_sub(1) as f32) * 0.5) * step;
                        let depth = (row as f32) * step;
                        let tx = (center_x + lateral * right_x + depth * back_x).clamp(2.5, max_x);
                        let tz = (center_z + lateral * right_z + depth * back_z).clamp(2.5, max_z);
                        self.push_unit_order(ui, UnitOrder::Move { x: tx, z: tz }, shift_queue);
                    }
                }
            }
            PlayerCommand::AttackMove {
                player_id,
                unit_ids,
                x,
                z,
                shift_queue,
            } => {
                let cx = x.clamp(2.5, self.terrain.width as f32 - 2.5);
                let cz = z.clamp(2.5, self.terrain.height as f32 - 2.5);
                for uid in unit_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        self.push_unit_order(ui, UnitOrder::AttackMove { x: cx, z: cz }, shift_queue);
                    }
                }
            }
            PlayerCommand::AttackEntity {
                player_id,
                unit_ids,
                target_id,
                shift_queue,
            } => {
                for uid in unit_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        self.push_unit_order(ui, UnitOrder::AttackEntity { target_id }, shift_queue);
                    }
                }
            }
            PlayerCommand::Stop {
                player_id,
                unit_ids,
            } => {
                for uid in unit_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        self.units.order_queue[ui].clear();
                        self.units.target_x[ui] = self.units.pos_x[ui];
                        self.units.target_z[ui] = self.units.pos_z[ui];
                        self.units.vel_x[ui] = 0.0;
                        self.units.vel_z[ui] = 0.0;
                        self.units.flags[ui] &= !(UNIT_FLAG_MOVING | UNIT_FLAG_WORKING);
                        self.units.has_manual_order[ui] = 1;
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
                        let currently_fort =
                            (self.units.flags[ui] & UNIT_FLAG_FORTIFIED) != 0 || self.units.fortify_target[ui] == 1;
                        let desired = enable.unwrap_or(!currently_fort);
                        self.push_unit_order(ui, UnitOrder::Fortify { enable: desired }, shift_queue);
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
                            self.push_unit_order(ui, UnitOrder::Garrison { building_id }, shift_queue);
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
                let bx = self.buildings.pos_x[bi];
                let bz = self.buildings.pos_z[bi];
                let occupants = self.buildings.garrison_units[bi].clone();
                let mut ejected_ids = Vec::new();
                for (slot, uid) in occupants.into_iter().enumerate() {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        let ang = (slot as f32) * 1.05;
                        let rx = (bx + ang.cos() * 3.0).clamp(2.5, self.terrain.width as f32 - 2.5);
                        let rz = (bz + ang.sin() * 3.0).clamp(2.5, self.terrain.height as f32 - 2.5);
                        let (ex, ez) = self
                            .terrain
                            .find_nearest_passable(UnitKind::Infantry, rx, rz, 8);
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
                    self.buildings.garrison_count[bi] = self.buildings.garrison_units[bi].len() as u8;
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
                let team = self.player_team(player_id);
                for uid in heli_ids {
                    if let Some(ui) = self.owned_unit_index(player_id, uid) {
                        if self.units.kind[ui] != UnitKind::Helicopter as u8 {
                            continue;
                        }
                        let pad_id = if helipad_id != 0 {
                            helipad_id
                        } else {
                            self.find_nearest_friendly_helipad(
                                team,
                                self.units.pos_x[ui],
                                self.units.pos_z[ui],
                            )
                            .unwrap_or(0)
                        };
                        if pad_id != 0 {
                            self.push_unit_order(
                                ui,
                                UnitOrder::HelipadReload { helipad_id: pad_id },
                                shift_queue,
                            );
                        }
                    }
                }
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
                let bkind = BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
                if !bkind.can_produce(kind) || self.buildings.queue[bi].items.len() >= 8 {
                    return;
                }
                let cost = kind.credit_cost() as f32;
                let Some(ps) = self.players.get_mut(player_id as usize) else {
                    return;
                };
                if ps.credits < cost {
                    return;
                }
                // Upfront payment (DESIGN.md Section 3)
                ps.credits -= cost;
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
                    // 100% refund on canceled queued unit (DESIGN.md Section 3)
                    if let Some(ps) = self.players.get_mut(player_id as usize) {
                        ps.credits += removed.credit_cost() as f32;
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
            self.units.order_queue[ui].clear();
        }
        self.units.order_queue[ui].push_back(order);
        self.units.has_manual_order[ui] = 1;
        // If moving while fortified in demo mode, unfortify immediately; in match mode, pack up cleanly
        if matches!(order, UnitOrder::Move { .. } | UnitOrder::AttackMove { .. }) {
            if self.demo_mode {
                self.units.flags[ui] &= !UNIT_FLAG_FORTIFIED;
            } else if (self.units.flags[ui] & UNIT_FLAG_FORTIFIED) != 0 {
                self.units.fortify_target[ui] = 0;
                self.units.fortify_timer[ui] = FORTIFY_PACK_UP_SEC;
                self.units.flags[ui] |= UNIT_FLAG_FORTIFYING;
            }
        }
    }

    fn find_nearest_friendly_helipad(&self, team: u8, x: f32, z: f32) -> Option<u32> {
        let mut best: Option<(f32, u32)> = None;
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
                || self.buildings.team[bi] != team
                || self.buildings.kind[bi] != BuildingKind::Helipad as u8
            {
                continue;
            }
            let d_sq = (self.buildings.pos_x[bi] - x).powi(2) + (self.buildings.pos_z[bi] - z).powi(2);
            if best.is_none_or(|b| d_sq < b.0) {
                best = Some((d_sq, self.buildings.ids[bi]));
            }
        }
        best.map(|b| b.1)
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
                    if self.demo_mode || self.units.owner[ui] == player_id {
                        if subtractive {
                            self.units.flags[ui] &= !UNIT_FLAG_SELECTED;
                        } else {
                            self.units.flags[ui] |= UNIT_FLAG_SELECTED;
                        }
                    }
                } else if let Some(bi) = self.buildings.index_of(cmd.target_entity_id) {
                    let is_civ = BuildingKind::from_u8(self.buildings.kind[bi])
                        .is_some_and(|k| k.is_civilian());
                    if self.demo_mode || self.buildings.owner[bi] == player_id || is_civ {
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
                for f in &mut self.buildings.flags {
                    *f &= !BLDG_FLAG_SELECTED;
                }
                if let Some(bi) = self.buildings.index_of(cmd.target_entity_id) {
                    let is_civ = BuildingKind::from_u8(self.buildings.kind[bi])
                        .is_some_and(|k| k.is_civilian());
                    if self.demo_mode || self.buildings.owner[bi] == player_id || is_civ {
                        self.buildings.flags[bi] |= BLDG_FLAG_SELECTED;
                        self.selected_building_id = cmd.target_entity_id;
                    } else {
                        self.selected_building_id = 0;
                    }
                } else {
                    self.selected_building_id = 0;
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
                    if (self.units.flags[i] & UNIT_FLAG_GARRISONED) != 0 {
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
            CommandType::AttackMove => {
                if self.demo_mode {
                    self.issue_demo_move_to_selected(cmd.arg0, cmd.arg1, 0.0, 2.4, false);
                } else {
                    let unit_ids = self.selected_unit_ids(player_id);
                    self.apply_player_command(PlayerCommand::AttackMove {
                        player_id,
                        unit_ids,
                        x: cmd.arg0,
                        z: cmd.arg1,
                        shift_queue: shift,
                    });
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
                if self.demo_mode {
                    for i in 0..self.units.len() {
                        if (self.units.flags[i] & UNIT_FLAG_SELECTED) != 0
                            && self.units.kind[i] == UnitKind::Infantry as u8
                        {
                            if (self.units.flags[i] & UNIT_FLAG_FORTIFIED) != 0 {
                                self.units.flags[i] &= !UNIT_FLAG_FORTIFIED;
                            } else {
                                self.units.flags[i] |= UNIT_FLAG_FORTIFIED;
                                self.units.flags[i] &= !UNIT_FLAG_MOVING;
                                self.units.vel_x[i] = 0.0;
                                self.units.vel_z[i] = 0.0;
                            }
                        }
                    }
                } else {
                    let unit_ids = self.selected_unit_ids(player_id);
                    self.apply_player_command(PlayerCommand::Fortify {
                        player_id,
                        unit_ids,
                        enable: None,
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
                *self = World::new_match(MatchConfig::symmetric(seed, players, teams));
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

        compute_demo_unit_steps(&self.units, &self.terrain, self.tick, &mut self.unit_step_scratch);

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
        compute_match_unit_steps(
            &self.units,
            &self.terrain,
            &self.spatial,
            &self.flow_fields,
            self.tick,
            &mut self.unit_step_scratch,
        );

        for i in 0..n {
            let out = self.unit_step_scratch[i];
            self.units.pos_x[i] = out.pos_x;
            self.units.pos_y[i] = out.pos_y;
            self.units.pos_z[i] = out.pos_z;
            self.units.vel_x[i] = out.vel_x;
            self.units.vel_z[i] = out.vel_z;
            self.units.hull_heading[i] = out.hull_heading;
            self.units.turret_heading[i] = out.turret_heading;
            self.units.flags[i] = out.flags;
            self.units.weapon_cd[i] = (self.units.weapon_cd[i] - dt).max(0.0);
            self.units.secondary_cd[i] = (self.units.secondary_cd[i] - dt).max(0.0);

            if out.reached_goal
                && matches!(
                    self.units.order_queue[i].front(),
                    Some(UnitOrder::Move { .. } | UnitOrder::AttackMove { .. })
                )
            {
                self.units.order_queue[i].pop_front();
            }
        }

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

        // 7. Economy, production queues, Engineer auto-respawn, victory check
        self.step_economy_production_victory(dt);
    }

    fn prepare_order_targets_and_flow_fields(&mut self) {
        let mut ff_requests: Vec<(NavLayer, f32, f32)> = Vec::new();

        for i in 0..self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) == 0
                || (self.units.flags[i] & UNIT_FLAG_GARRISONED) != 0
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
                    let mut best_bldg: Option<(f32, u32)> = None;
                    self.spatial.for_each_building(px, pz, 26.0, |bi| {
                        if self.buildings.team[bi] != team
                            || (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                        {
                            return;
                        }
                        let needs_work = (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION)
                            != 0
                            || self.buildings.hp[bi] < self.buildings.max_hp[bi] - 1.0;
                        if needs_work {
                            let d_sq = (self.buildings.pos_x[bi] - px).powi(2)
                                + (self.buildings.pos_z[bi] - pz).powi(2);
                            if best_bldg.is_none_or(|b| d_sq < b.0) {
                                best_bldg = Some((d_sq, self.buildings.ids[bi]));
                            }
                        }
                    });
                    if let Some((_, bid)) = best_bldg {
                        self.units.order_queue[i].push_back(UnitOrder::RepairOrAssist { building_id: bid });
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
                        self.units.order_queue[i].push_back(UnitOrder::CollectScrap { scrap_id: sid });
                    }
                }
            }

            let Some(order) = self.units.order_queue[i].front().copied() else {
                self.units.target_x[i] = self.units.pos_x[i];
                self.units.target_z[i] = self.units.pos_z[i];
                continue;
            };

            let goal = match order {
                UnitOrder::Move { x, z } | UnitOrder::AttackMove { x, z } => Some((x, z)),
                UnitOrder::Build { x, z, .. } => Some((x, z)),
                UnitOrder::AttackEntity { target_id } => {
                    if let Some(ti) = self.units.index_of(target_id) {
                        Some((self.units.pos_x[ti], self.units.pos_z[ti]))
                    } else if let Some(bi) = self.buildings.index_of(target_id) {
                        Some((self.buildings.pos_x[bi], self.buildings.pos_z[bi]))
                    } else {
                        self.units.order_queue[i].pop_front();
                        None
                    }
                }
                UnitOrder::Garrison { building_id } | UnitOrder::RepairOrAssist { building_id } => {
                    if let Some(bi) = self.buildings.index_of(building_id) {
                        Some((self.buildings.pos_x[bi], self.buildings.pos_z[bi]))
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
                    self.spatial.for_each_scrap(center_x, center_z, radius, |si| {
                        if !self.fow.is_scrap_visible_to_team(&self.scrap, si, team) {
                            return;
                        }
                        let d_sq = (self.scrap.pos_x[si] - px).powi(2)
                            + (self.scrap.pos_z[si] - pz).powi(2);
                        if best.is_none_or(|b| d_sq < b.0) {
                            best = Some((d_sq, self.scrap.pos_x[si], self.scrap.pos_z[si], self.scrap.ids[si]));
                        }
                    });
                    if let Some((_, sx, sz, sid)) = best {
                        self.units.order_queue[i].push_front(UnitOrder::CollectScrap { scrap_id: sid });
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
                let dist_sq = (gx - self.units.pos_x[i]).powi(2) + (gz - self.units.pos_z[i]).powi(2);
                if dist_sq > 36.0 {
                    if let Some(layer) = NavLayer::for_unit(kind) {
                        ff_requests.push((layer, gx, gz));
                    }
                }
            } else {
                self.units.target_x[i] = self.units.pos_x[i];
                self.units.target_z[i] = self.units.pos_z[i];
            }
        }

        // Limit new field computes per tick for bounded 20 Hz frame time
        if ff_requests.len() > 16 {
            ff_requests.truncate(16);
        }
        self.flow_fields
            .ensure_fields(&self.terrain, &ff_requests, self.tick);
    }

    fn step_unit_mechanics(&mut self, dt: f32) {
        // Reset per-tick engineer work counters and helipad flags
        self.buildings.engineers_working.fill(0);
        for f in &mut self.buildings.flags {
            *f &= !BLDG_FLAG_RELOADING_HELI;
        }
        for f in &mut self.scrap.flags {
            *f &= !SCRAP_FLAG_SALVAGING;
        }

        let mut i = 0;
        while i < self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) == 0 {
                i += 1;
                continue;
            }
            self.units.flags[i] &= !UNIT_FLAG_WORKING;
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);

            // 1. Infantry Fortify transition timer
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

            match order {
                UnitOrder::Fortify { enable } => {
                    if kind == UnitKind::Infantry {
                        let already = (self.units.flags[i] & UNIT_FLAG_FORTIFIED) != 0;
                        if enable != already && (self.units.flags[i] & UNIT_FLAG_FORTIFYING) == 0 {
                            self.units.fortify_target[i] = if enable { 1 } else { 0 };
                            self.units.fortify_timer[i] = if enable {
                                FORTIFY_DIG_IN_SEC
                            } else {
                                FORTIFY_PACK_UP_SEC
                            };
                            self.units.flags[i] |= UNIT_FLAG_FORTIFYING;
                        }
                    }
                    self.units.order_queue[i].pop_front();
                }
                UnitOrder::Garrison { building_id } => {
                    if kind == UnitKind::Infantry {
                        if let Some(bi) = self.buildings.index_of(building_id) {
                            let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                                .unwrap_or(BuildingKind::CivilianSmall);
                            let d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[i]).powi(2)
                                + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2);
                            if bkind.is_civilian() && d_sq <= 4.5 * 4.5 {
                                let cap = bkind.garrison_capacity() as usize;
                                let my_team = self.units.team[i];
                                let enemy_inside = self.buildings.garrison_units[bi].iter().any(|&uid| {
                                    self.units
                                        .index_of(uid)
                                        .is_some_and(|oi| self.units.team[oi] != my_team)
                                });
                                if !enemy_inside && self.buildings.garrison_units[bi].len() < cap {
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
                                    self.units.flags[i] &= !(UNIT_FLAG_MOVING | UNIT_FLAG_FORTIFIED);
                                    self.counters.garrisons_entered += 1;
                                }
                                self.units.order_queue[i].pop_front();
                            }
                        } else {
                            self.units.order_queue[i].pop_front();
                        }
                    } else {
                        self.units.order_queue[i].pop_front();
                    }
                }
                UnitOrder::Build {
                    kind: bkind,
                    x,
                    z,
                } => {
                    // DESIGN.md Section 3: site is NOT reserved or paid until Engineer arrives!
                    let d_sq = (x - self.units.pos_x[i]).powi(2) + (z - self.units.pos_z[i]).powi(2);
                    if d_sq <= 5.2 * 5.2 {
                        let owner = self.units.owner[i];
                        let team = self.units.team[i];
                        let cost = bkind.credit_cost() as f32;
                        let can_afford = self
                            .players
                            .get(owner as usize)
                            .is_some_and(|p| p.credits >= cost);

                        if can_afford && self.terrain.can_place_building(bkind, x, z) {
                            self.players[owner as usize].credits -= cost;
                            let bid = self.spawn_match_building(bkind, team, owner, x, z, 0.05);
                            // Push Engineer clear of footprint if standing inside it
                            if !self
                                .terrain
                                .is_passable(UnitKind::Engineer, self.units.pos_x[i], self.units.pos_z[i])
                            {
                                let (ex, ez) = self.terrain.find_nearest_passable(
                                    UnitKind::Engineer,
                                    self.units.pos_x[i],
                                    self.units.pos_z[i],
                                    6,
                                );
                                self.units.pos_x[i] = ex;
                                self.units.pos_z[i] = ez;
                            }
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
                        if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                            || self.buildings.team[bi] != self.units.team[i]
                        {
                            self.units.order_queue[i].pop_front();
                        } else {
                            let d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[i]).powi(2)
                                + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2);
                            let reach = (self.buildings.footprint_x[bi].max(self.buildings.footprint_z[bi]) as f32)
                                * 0.65
                                + 3.2;
                            if d_sq <= reach * reach {
                                self.units.flags[i] |= UNIT_FLAG_WORKING;
                                self.buildings.engineers_working[bi] =
                                    self.buildings.engineers_working[bi].saturating_add(1);
                                let done = (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                                    && self.buildings.hp[bi] >= self.buildings.max_hp[bi] - 0.5;
                                if done {
                                    self.units.order_queue[i].pop_front();
                                }
                            }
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
                                    let owner = self.units.owner[i] as usize;
                                    if let Some(ps) = self.players.get_mut(owner) {
                                        ps.credits += val as f32;
                                        ps.total_scrap_collected += val as u32;
                                    }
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
                                self.units.reload_progress[i] = 0.0;
                                self.units.order_queue[i].pop_front();
                            } else {
                                let d_sq = (self.buildings.pos_x[bi] - self.units.pos_x[i]).powi(2)
                                    + (self.buildings.pos_z[bi] - self.units.pos_z[i]).powi(2);
                                if d_sq <= 3.8 * 3.8 {
                                    let uid = self.units.ids[i];
                                    let cur_slot = self.buildings.reloading_heli_id[bi];
                                    let slot_free = cur_slot == 0
                                        || cur_slot == uid
                                        || self.units.index_of(cur_slot).is_none();
                                    if slot_free {
                                        self.buildings.reloading_heli_id[bi] = uid;
                                        self.buildings.flags[bi] |= BLDG_FLAG_RELOADING_HELI;
                                        self.units.reload_progress[i] += dt;
                                        if self.units.reload_progress[i] >= HELIPAD_RELOAD_SEC {
                                            self.units.rocket_count[i] = HELI_MAX_ROCKETS;
                                            self.units.flags[i] &= !UNIT_FLAG_LOW_AMMO;
                                            self.units.reload_progress[i] = 0.0;
                                            self.buildings.reloading_heli_id[bi] = 0;
                                            self.counters.heli_reloads_completed += 1;
                                            self.units.order_queue[i].pop_front();
                                        }
                                    }
                                }
                            }
                        } else {
                            self.units.reload_progress[i] = 0.0;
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

        // Apply stacked cooperative Engineer construction & repair progress to buildings
        for bi in 0..self.buildings.len() {
            let eng_n = self.buildings.engineers_working[bi];
            if eng_n == 0 || (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            // Cooperative stacking with gentle diminishing returns: 1.0 + 0.7 * (n - 1)
            let work_mult = 1.0 + 0.7 * ((eng_n - 1) as f32);
            let bkind = BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);

            if (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0 {
                let delta_prog = (dt * work_mult) / bkind.build_time_sec().max(1.0);
                let prev = self.buildings.build_progress[bi];
                let next = (prev + delta_prog).min(1.0);
                self.buildings.build_progress[bi] = next;
                let hp_gain = (next - prev) * self.buildings.max_hp[bi];
                self.buildings.hp[bi] = (self.buildings.hp[bi] + hp_gain).min(self.buildings.max_hp[bi]);
                if next >= 1.0 {
                    self.buildings.flags[bi] &= !BLDG_FLAG_UNDER_CONSTRUCTION;
                    self.counters.buildings_constructed += 1;
                }
            } else if self.buildings.hp[bi] < self.buildings.max_hp[bi] {
                let repair_rate = 140.0 * work_mult;
                self.buildings.hp[bi] =
                    (self.buildings.hp[bi] + repair_rate * dt).min(self.buildings.max_hp[bi]);
            }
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

                self.spatial.for_each_ground_unit(px, pz, STEALTH_DETECT_RADIUS + 0.5, |oi| {
                    if enemy_close || oi == i || self.units.team[oi] == my_team {
                        return;
                    }
                    let d_sq = (self.units.pos_x[oi] - px).powi(2) + (self.units.pos_z[oi] - pz).powi(2);
                    if d_sq <= det_sq {
                        enemy_close = true;
                    }
                });
                if !enemy_close {
                    self.spatial.for_each_air_unit(px, pz, STEALTH_DETECT_RADIUS + 0.5, |oi| {
                        if enemy_close || self.units.team[oi] == my_team {
                            return;
                        }
                        let d_sq = (self.units.pos_x[oi] - px).powi(2) + (self.units.pos_z[oi] - pz).powi(2);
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

        // Parallel per-team FoW update + local team tile grid copy
        self.fow.update(&self.terrain, &self.units, &self.buildings);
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
                    *slot = acquire_and_plan_fire(i, tick, units, buildings, spatial, fow, forced);
                });
        }

        #[cfg(not(feature = "parallel"))]
        {
            for (i, slot) in self.combat_aim_scratch.iter_mut().enumerate() {
                let forced = match units.order_queue[i].front() {
                    Some(UnitOrder::AttackEntity { target_id }) => *target_id,
                    _ => 0,
                };
                *slot = acquire_and_plan_fire(i, tick, units, buildings, spatial, fow, forced);
            }
        }

        // Update turret/aim headings & gather deterministic fire batch
        let mut actions: Vec<FireAction> = Vec::new();
        for i in 0..n {
            if let Some((aim_angle, maybe_action)) = self.combat_aim_scratch[i] {
                let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                if kind == UnitKind::Tank {
                    self.units.turret_heading[i] = turn_toward(
                        self.units.turret_heading[i],
                        aim_angle,
                        kind.turret_turn_rate() * SIM_TICK_DT,
                    );
                } else {
                    self.units.turret_heading[i] = aim_angle;
                }
                if let Some(act) = maybe_action {
                    actions.push(act);
                }
            }
        }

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

        step_ordnance_and_splash(
            &mut self.projectiles,
            &mut self.units,
            &mut self.buildings,
            &mut self.scrap,
            &self.terrain,
            &self.spatial,
            &mut self.fx,
            &mut self.counters,
        );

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
        // 1. Fixed passive income (+10 credits/s)
        for p in &mut self.players {
            p.credits += p.passive_income_per_sec * dt;
        }

        // 2. Production building queues & unit spawning
        let mut spawns: Vec<(UnitKind, u8, u8, f32, f32, f32, f32)> = Vec::new();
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
            let owner = self.buildings.owner[bi];
            let team = self.buildings.team[bi];

            self.buildings.queue[bi].progress_sec += dt;
            if self.buildings.queue[bi].progress_sec >= unit_kind.build_time_sec() {
                let under_cap = self
                    .players
                    .get(owner as usize)
                    .is_some_and(|p| p.unit_count < p.unit_cap);
                if under_cap {
                    self.buildings.queue[bi].items.remove(0);
                    self.buildings.queue[bi].progress_sec = 0.0;
                    if self.buildings.queue[bi].items.is_empty() {
                        self.buildings.flags[bi] &= !BLDG_FLAG_PRODUCING;
                    }
                    let sx = self.buildings.pos_x[bi] + (self.buildings.footprint_x[bi] as f32) * 0.6 + 1.0;
                    let sz = self.buildings.pos_z[bi] + (self.buildings.footprint_z[bi] as f32) * 0.6 + 1.0;
                    let rx = self.buildings.queue[bi].rally_x;
                    let rz = self.buildings.queue[bi].rally_z;
                    spawns.push((unit_kind, team, owner, sx, sz, rx, rz));
                }
            }
        }

        for (kind, team, owner, sx, sz, rx, rz) in spawns {
            let heading = (rz - sz).atan2(rx - sx);
            let uid = self.spawn_match_unit(kind, team, owner, sx, sz, heading);
            if let Some(ui) = self.units.index_of(uid) {
                if (rx - sx).powi(2) + (rz - sz).powi(2) > 4.0 {
                    self.units.order_queue[ui].push_back(UnitOrder::Move { x: rx, z: rz });
                }
            }
        }

        // 3. Automatic Engineer Respawn (DESIGN.md Section 2):
        // If a player has 0 Engineers and 0 Barracks, respawn a free Engineer at the safest
        // surviving teammate Barracks after ENGINEER_RESPAWN_COOLDOWN_SEC.
        let p_len = self.players.len();
        let mut eng_counts = vec![0u32; p_len];
        let mut own_barracks = vec![0u32; p_len];
        let mut team_barracks: Vec<Vec<usize>> = vec![Vec::new(); self.team_count as usize];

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
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                && (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
                && self.buildings.kind[bi] == BuildingKind::Barracks as u8
            {
                let o = self.buildings.owner[bi] as usize;
                let t = self.buildings.team[bi] as usize;
                if o < p_len {
                    own_barracks[o] += 1;
                }
                if t < team_barracks.len() {
                    team_barracks[t].push(bi);
                }
            }
        }

        let mut respawns: Vec<(u8, u8, f32, f32)> = Vec::new();
        for pid in 0..p_len {
            if self.players[pid].passive_income_per_sec <= 0.0 {
                continue;
            }
            let tid = self.players[pid].team_id as usize;
            if eng_counts[pid] == 0 && own_barracks[pid] == 0 {
                if tid < team_barracks.len() && !team_barracks[tid].is_empty() {
                    self.players[pid].engineer_respawn_timer += dt;
                    if self.players[pid].engineer_respawn_timer >= ENGINEER_RESPAWN_COOLDOWN_SEC {
                        // Pick rear-most/safest teammate Barracks (farthest from map center)
                        let cx = self.terrain.width as f32 * 0.5;
                        let cz = self.terrain.height as f32 * 0.5;
                        let best_bi = *team_barracks[tid]
                            .iter()
                            .max_by(|&&a, &&b| {
                                let da = (self.buildings.pos_x[a] - cx).powi(2)
                                    + (self.buildings.pos_z[a] - cz).powi(2);
                                let db = (self.buildings.pos_x[b] - cx).powi(2)
                                    + (self.buildings.pos_z[b] - cz).powi(2);
                                da.total_cmp(&db)
                            })
                            .unwrap();
                        let sx = self.buildings.pos_x[best_bi] + 3.2;
                        let sz = self.buildings.pos_z[best_bi] + 3.2;
                        respawns.push((self.players[pid].team_id, pid as u8, sx, sz));
                        self.players[pid].engineer_respawn_timer = 0.0;
                    }
                }
            } else {
                self.players[pid].engineer_respawn_timer = 0.0;
            }
        }

        for (team, owner, sx, sz) in respawns {
            self.spawn_match_unit(UnitKind::Engineer, team, owner, sx, sz, 0.0);
            self.counters.engineer_respawns += 1;
        }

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
                let bk = BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::CivilianSmall);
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
// Parallel Unit Steering (Match Mode)
// ---------------------------------------------------------------------------

fn compute_match_unit_steps(
    units: &UnitStore,
    terrain: &TerrainGrid,
    spatial: &SpatialHash,
    flow_fields: &FlowFieldCache,
    tick: u32,
    out_slice: &mut [UnitStepOut],
) {
    #[cfg(feature = "parallel")]
    {
        out_slice.par_iter_mut().enumerate().for_each(|(i, out)| {
            *out = step_single_match_unit(i, units, terrain, spatial, flow_fields, tick);
        });
    }

    #[cfg(not(feature = "parallel"))]
    {
        for (i, out) in out_slice.iter_mut().enumerate() {
            *out = step_single_match_unit(i, units, terrain, spatial, flow_fields, tick);
        }
    }
}

#[inline]
fn step_single_match_unit(
    i: usize,
    units: &UnitStore,
    terrain: &TerrainGrid,
    spatial: &SpatialHash,
    flow_fields: &FlowFieldCache,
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

    if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & UNIT_FLAG_GARRISONED) != 0 {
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
        };
    }

    let mut vel_x = 0.0_f32;
    let mut vel_z = 0.0_f32;
    let mut reached_goal = false;

    let immobile = (flags & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;

    if !immobile {
        let dx = target_x - pos_x;
        let dz = target_z - pos_z;
        let dist_sq = dx * dx + dz * dz;

        // Stop threshold depends on order type (e.g., AttackEntity holds at weapon range)
        let stop_r = match units.order_queue[i].front() {
            Some(UnitOrder::AttackEntity { .. }) => match kind {
                UnitKind::Tank => 18.0,
                UnitKind::Helicopter => 14.0,
                UnitKind::Infantry => 11.0,
                UnitKind::Engineer => 2.5,
            },
            Some(UnitOrder::Build { .. }) => 4.2,
            Some(UnitOrder::RepairOrAssist { .. }) => 4.2,
            Some(UnitOrder::Garrison { .. }) => 3.5,
            Some(UnitOrder::CollectScrap { .. }) => 2.5,
            Some(UnitOrder::HelipadReload { .. }) => 2.2,
            _ => 1.6,
        };

        if dist_sq <= stop_r * stop_r {
            reached_goal = true;
            flags &= !UNIT_FLAG_MOVING;
        } else {
            let (mut steer_x, mut steer_z) = if let Some(layer) = NavLayer::for_unit(kind) {
                if dist_sq > 36.0 {
                    flow_fields.sample_direction(layer, pos_x, pos_z, target_x, target_z)
                } else {
                    let len = dist_sq.sqrt();
                    (dx / len, dz / len)
                }
            } else {
                let len = dist_sq.sqrt();
                (dx / len, dz / len)
            };

            // Local separation steering via read-only spatial hash
            let my_r = kind.radius();
            let sep_r = my_r * 2.6;
            let mut sep_x = 0.0_f32;
            let mut sep_z = 0.0_f32;
            let mut sep_visit = |oi: usize| {
                if oi == i {
                    return;
                }
                let ox = pos_x - units.pos_x[oi];
                let oz = pos_z - units.pos_z[oi];
                let d_sq = ox * ox + oz * oz;
                if d_sq > 1e-4 && d_sq < sep_r * sep_r {
                    let d = d_sq.sqrt();
                    let push = (sep_r - d) / sep_r;
                    sep_x += (ox / d) * push;
                    sep_z += (oz / d) * push;
                }
            };
            if kind.is_air() {
                spatial.for_each_air_unit(pos_x, pos_z, sep_r, &mut sep_visit);
            } else {
                spatial.for_each_ground_unit(pos_x, pos_z, sep_r, &mut sep_visit);
            }

            steer_x += sep_x * 0.45;
            steer_z += sep_z * 0.45;
            let slen = (steer_x * steer_x + steer_z * steer_z).sqrt();
            if slen > 1e-4 {
                steer_x /= slen;
                steer_z /= slen;
            }

            let desired_heading = steer_z.atan2(steer_x);
            hull = turn_toward(hull, desired_heading, kind.hull_turn_rate() * dt);

            let cell = terrain.cell_at_world(pos_x, pos_z);
            let speed = kind.move_speed() * cell.speed_multiplier(kind);
            let step_vx = hull.cos() * speed;
            let step_vz = hull.sin() * speed;
            let cand_x = (pos_x + step_vx * dt).clamp(min_b, max_x);
            let cand_z = (pos_z + step_vz * dt).clamp(min_b, max_z);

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
            } else {
                flags &= !UNIT_FLAG_MOVING;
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

    if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & UNIT_FLAG_GARRISONED) != 0 {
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
        };
    }

    let mut vel_x = 0.0_f32;
    let mut vel_z = 0.0_f32;
    let mut spawn_tracer = false;

    if (flags & UNIT_FLAG_FORTIFIED) != 0 {
        flags &= !UNIT_FLAG_MOVING;
        let scan_angle = (128.0 - pos_z).atan2(128.0 - pos_x) + 0.35 * (sim_time * 0.9 + phase).sin();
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
        let aim = (sector_z - pos_z).atan2(sector_x - pos_x) + 0.55 * (sim_time * 0.75 + phase).sin();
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
        let dist_center_sq = (pos_x - 128.0).powi(2) + (pos_z - 128.0).powi(2);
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

/// Unused TAU import guard if needed by callers.
#[allow(dead_code)]
const _TAU_REF: f32 = TAU;
