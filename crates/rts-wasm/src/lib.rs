//! WebAssembly client simulation runtime & zero-copy `SharedArrayBuffer` bridge for **Ochre Alert**.
//!
//! Exposes [`SimBridge`] to TypeScript matching `docs/WASM_BRIDGE_ABI.md` (v2)
//! byte-for-byte with zero per-frame JS allocations.

use std::sync::Arc;

use wasm_bindgen::prelude::*;

use rts_ai::{BotDifficulty, BotManager, BotProfile, ManagedBot};
use rts_proto::{
    BugReportBundle, BugReportCheat, BugReportInitialSetup, BugReportSelectionEvent,
    BugReportSimCommand,
};
use rts_sim::abi::{
    CommandRingBuffer, CommandType, DoubleBufferedSnapshots, SimCommand, ABI_VERSION,
    DEFAULT_COMMAND_RING_CAPACITY,
};
use rts_sim::map_layout::{self, MapLayout};
use rts_sim::vars::defaults;
use rts_sim::{
    BuildingKind, MapId, MatchConfig, World, DEFAULT_BATTLE_UNITS, NEUTRAL_ID, PARALLEL_ENABLED,
    SIM_TICK_DT,
};

#[cfg(all(target_arch = "wasm32", feature = "parallel"))]
pub use wasm_bindgen_rayon::init_thread_pool;

/// Internal tick-0 command & selection recorder backing `.oabug.json` bug report export & replay.
#[derive(Clone)]
struct RecordingState {
    mode: String,
    map_seed: u64,
    initial_setup: BugReportInitialSetup,
    initial_state_bytes: Option<Vec<u8>>,
    sim_commands: Vec<BugReportSimCommand>,
    cheats: Vec<BugReportCheat>,
    selections: Vec<BugReportSelectionEvent>,
}

/// Zero-copy WASM bridge owning the simulation [`World`], embedded offline skirmish
/// AI bots ([`BotManager`]), double-buffered flat render snapshots, HUD telemetry,
/// FX event buffer, SPSC inbound command ring, and deterministic bug-report recorder.
#[wasm_bindgen]
pub struct SimBridge {
    world: World,
    bots: BotManager,
    snapshots: DoubleBufferedSnapshots,
    command_ring: CommandRingBuffer,
    accum_ms: f32,
    recording: RecordingState,
}

fn bot_profile_ids(bots: &BotManager) -> Vec<String> {
    bots.bots.iter().map(ManagedBot::spec).collect()
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = Math, js_name = random)]
    fn js_random() -> f64;
}

/// Gives each bot of a new match a plan: the one that its entry in `specs` names, such as
/// `neon_high#air`, or else a random one. The map seed must not decide it, or players could learn
/// what the bots do on a map. Outside a browser, bots without a named plan follow their first one.
fn assign_plans(bots: &mut BotManager, specs: &[String]) {
    for (i, bot) in bots.bots.iter_mut().enumerate() {
        let named = !specs.is_empty() && bot.follow_spec(&specs[i % specs.len()]);
        #[cfg(target_arch = "wasm32")]
        if !named {
            bot.draw_plan(js_random().to_bits());
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = named;
    }
}

/// Repeats the plans of a recorded match. Bots of old records followed their first plan.
fn restore_plans(bots: &mut BotManager, specs: &[String]) {
    if !specs.is_empty() {
        for (i, bot) in bots.bots.iter_mut().enumerate() {
            bot.follow_spec(&specs[i % specs.len()]);
        }
    }
}

fn parse_bot_specs(bot_profiles_json: &str) -> Vec<String> {
    serde_json::from_str(bot_profiles_json).unwrap_or_default()
}

/// Auto-selects the local player's starting Engineer at tick 0 on skirmish start (#22).
fn auto_select_starting_engineer(world: &mut World) {
    let local_pid = world.local_player_id;
    let eng_id = (0..world.units.len())
        .find(|&i| {
            world.units.owner[i] == local_pid
                && world.units.kind[i] == rts_sim::UnitKind::Engineer as u8
        })
        .map(|i| world.units.ids[i]);
    if let Some(id) = eng_id {
        world.select_entity_ids(local_pid, &[id]);
    }
}

fn new_benchmark(seed: u64, unit_count: usize) -> World {
    let mut world = World::new_battle(seed, unit_count);
    world.local_team_id = NEUTRAL_ID;
    world
}

fn build_bots_for_world_and_setup(world: &World, setup: &BugReportInitialSetup) -> BotManager {
    if setup.kind == "benchmark" {
        return BotManager::default();
    }
    if setup.kind == "scenario" {
        let name = setup.scenario_name.as_deref().unwrap_or("");
        let slots: Vec<(u8, u8, bool)> = world
            .players
            .iter()
            .map(|p| {
                let enable_ai = matches!(name, "opening_build" | "strategic_zoom_32p")
                    && p.player_id != world.local_player_id;
                (p.player_id, p.team_id, enable_ai)
            })
            .collect();
        return BotManager::for_world_players(&slots, BotDifficulty::Normal, false);
    }
    let mut ai_idx = 0usize;
    let slots: Vec<(u8, u8, bool, BotProfile)> = world
        .players
        .iter()
        .map(|p| {
            let is_ai = p.player_id != world.local_player_id;
            let profile = if is_ai && !setup.bot_profiles.is_empty() {
                let id = &setup.bot_profiles[ai_idx % setup.bot_profiles.len()];
                ai_idx += 1;
                BotProfile::from_id(id.trim()).unwrap_or_default()
            } else {
                BotProfile::default()
            };
            (p.player_id, p.team_id, is_ai, profile)
        })
        .collect();
    let difficulty = BotDifficulty::from_u8(setup.ai_difficulty);
    let mut bots = BotManager::for_world_players_with_profiles(&slots, difficulty, false);
    restore_plans(&mut bots, &setup.bot_profiles);
    bots
}

fn parse_bot_profiles_json(bot_profiles_json: &str) -> Vec<BotProfile> {
    parse_bot_specs(bot_profiles_json)
        .into_iter()
        .map(|id| BotProfile::from_id(id.trim()).unwrap_or_default())
        .collect()
}

fn skirmish_config(
    seed: u64,
    player_count: u8,
    team_count: u8,
    map_width: u16,
    map_height: u16,
    ai_difficulty: u8,
) -> MatchConfig {
    let mut config = MatchConfig::symmetric_sized(
        seed,
        player_count,
        team_count,
        map_width as u32,
        map_height as u32,
    );
    config.ai_income_multiplier = rts_sim::ai_income_multiplier_for_difficulty(ai_difficulty);
    config
}

/// Parses the optional map ID JavaScript passes; missing or unknown IDs mean the default map.
fn parse_map_id(map_id: Option<String>) -> MapId {
    map_id
        .and_then(|id| MapId::from_id(&id))
        .unwrap_or_default()
}

/// Reads an encoded layout, unless it belongs to another match. Without one, the world makes its own.
fn decode_layout(bytes: Option<Vec<u8>>, config: &MatchConfig) -> Option<Arc<MapLayout>> {
    let layout = MapLayout::decode(&bytes.filter(|b| !b.is_empty())?).ok()?;
    let fits = layout.map == config.map
        && layout.seed as f64 == config.seed as f64 // JavaScript passes seeds as doubles
        && layout.teams == config.team_count
        && (layout.size, layout.size) == (config.map_width, config.map_height);
    fits.then(|| Arc::new(layout))
}

/// Generates the layout that a seed stands for: zlib-compressed JSON for the menu's picture and for
/// starting the match. Empty for unsupported settings.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn generate_map_layout(map_id: String, seed: f64, team_count: u8, size: u16) -> Vec<u8> {
    MapId::from_id(&map_id)
        .and_then(|map| map_layout::layout_for_seed(map, seed as u64, team_count, u32::from(size)))
        .map(|layout| layout.encode())
        .unwrap_or_default()
}

/// Version of the map generator, which share codes carry.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn map_generator_version() -> u8 {
    rts_sim::mapgen::GENERATOR_VERSION
}

/// Map layout `world` was generated from.
fn world_map(world: &World) -> MapId {
    world
        .map_metadata
        .as_ref()
        .map_or_else(MapId::default, |m| m.map)
}

fn build_skirmish_bots(config: &MatchConfig) -> BotManager {
    let slots: Vec<(u8, u8, bool)> = config
        .players
        .iter()
        .map(|p| (p.player_id, p.team_id, p.is_ai))
        .collect();
    BotManager::for_world_players(&slots, BotDifficulty::Normal, false)
}

fn build_skirmish_bots_with_profiles_and_difficulty(
    config: &MatchConfig,
    bot_profiles_json: &str,
    difficulty: BotDifficulty,
) -> BotManager {
    let parsed = parse_bot_profiles_json(bot_profiles_json);
    let mut ai_idx = 0usize;
    let slots: Vec<(u8, u8, bool, BotProfile)> = config
        .players
        .iter()
        .map(|p| {
            let profile = if p.is_ai {
                let prof = if parsed.is_empty() {
                    BotProfile::default()
                } else {
                    parsed[ai_idx % parsed.len()]
                };
                ai_idx += 1;
                prof
            } else {
                BotProfile::default()
            };
            (p.player_id, p.team_id, p.is_ai, profile)
        })
        .collect();
    BotManager::for_world_players_with_profiles(&slots, difficulty, false)
}

/// Returns the JSON catalog of all available AI bot profiles (`id`, `display_name`, `tagline`, `elo`).
#[wasm_bindgen]
pub fn ai_catalog_json() -> String {
    BotProfile::catalog_json()
}

/// Returns the embedded build git commit hash (`OA_GIT_COMMIT`), or empty string if unset.
#[wasm_bindgen]
pub fn build_git_commit() -> String {
    option_env!("OA_GIT_COMMIT")
        .map(str::trim)
        .unwrap_or("")
        .to_string()
}

#[wasm_bindgen]
impl SimBridge {
    /// Starts the benchmark: a battle of `unit_count` units (0 for the default), watched by a
    /// viewer who sees everything.
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32, unit_count: u32) -> Self {
        let count = if unit_count == 0 {
            DEFAULT_BATTLE_UNITS
        } else {
            unit_count as usize
        };
        let world = new_benchmark(seed as u64, count);
        let player_count = world.players.len() as u8;
        let initial_state_bytes = world.to_checkpoint_bytes().ok();
        let mut snapshots = DoubleBufferedSnapshots::with_default_capacities(count);
        snapshots.publish(&world, 0.0);

        let map = world_map(&world);
        Self {
            world,
            bots: BotManager::default(),
            snapshots,
            command_ring: CommandRingBuffer::new(DEFAULT_COMMAND_RING_CAPACITY),
            accum_ms: 0.0,
            recording: RecordingState {
                mode: "benchmark".to_string(),
                map_seed: seed as u64,
                initial_setup: BugReportInitialSetup {
                    kind: "benchmark".to_string(),
                    scenario_name: None,
                    player_count,
                    team_count: 2,
                    bot_profiles: Vec::new(),
                    map,
                    ..BugReportInitialSetup::default()
                },
                initial_state_bytes,
                sim_commands: Vec::new(),
                cheats: Vec::new(),
                selections: Vec::new(),
            },
        }
    }

    /// Returns the JSON catalog of all available AI bot profiles (`id`, `display_name`, `tagline`, `elo`).
    pub fn ai_catalog_json() -> String {
        BotProfile::catalog_json()
    }

    /// Returns the embedded build git commit hash (`OA_GIT_COMMIT`), or empty string if unset.
    pub fn build_git_commit() -> String {
        crate::build_git_commit()
    }

    /// Creates a paused multiplayer/spectator map bridge whose terrain (`heights`, `cells`,
    /// `river_sdf`) and [`rts_sim::MapFeatures`] are built from the `layout` that the server sent,
    /// with embedded AI disabled. Tiles match the server's exactly; heights may differ by rounding.
    pub fn new_multiplayer_map(
        seed: f64,
        map_width: u16,
        map_height: u16,
        team_count: u8,
        map_id: Option<String>,
        layout: Option<Vec<u8>>,
    ) -> Self {
        let mut bridge = Self::new(42, 16);
        bridge.init_multiplayer_map(seed, map_width, map_height, team_count, map_id, layout);
        bridge
    }

    /// Rebuilds the terrain in-place from the parameters of a `MatchStart`, disables embedded offline AI bots,
    /// drains stale ring commands, pauses local stepping, and publishes an updated snapshot header.
    pub fn init_multiplayer_map(
        &mut self,
        seed: f64,
        map_width: u16,
        map_height: u16,
        team_count: u8,
        map_id: Option<String>,
        layout: Option<Vec<u8>>,
    ) {
        let seed_u64 = if seed.is_finite() && seed >= 0.0 {
            seed as u64
        } else {
            42
        };
        let map_size = rts_sim::nearest_map_size(map_width.into(), map_height.into());
        let teams = rts_sim::clamp_team_count(team_count);
        let mut cfg = MatchConfig {
            seed: seed_u64,
            map_width: map_size,
            map_height: map_size,
            map: parse_map_id(map_id),
            layout: None,
            team_count: teams,
            unit_cap_per_player: 120,
            starting_credits: rts_sim::STARTING_CREDITS,
            passive_income_per_sec: defaults().economy.passive_income,
            ai_income_multiplier: 1.0,
            players: Vec::new(),
        };
        cfg.layout = decode_layout(layout, &cfg);
        self.bots = BotManager::default();
        self.discard_pending_commands();
        self.world = World::new_match(cfg);
        self.world.paused = true;
        self.accum_ms = 0.0;
        self.recording = RecordingState {
            mode: "multiplayer".to_string(),
            map_seed: seed_u64,
            initial_setup: BugReportInitialSetup {
                kind: "multiplayer".to_string(),
                scenario_name: None,
                player_count: 0,
                team_count: teams,
                bot_profiles: Vec::new(),
                map: world_map(&self.world),
                ..BugReportInitialSetup::default()
            },
            initial_state_bytes: None,
            sim_commands: Vec::new(),
            cheats: Vec::new(),
            selections: Vec::new(),
        };
        self.snapshots.publish(&self.world, 0.0);
    }

    /// Creates a playable Phase 1+ offline skirmish match with embedded `rts-ai` bots
    /// controlling all AI slots (`player_id > 0`).
    pub fn new_skirmish(seed: u32, player_count: u8, team_count: u8) -> Self {
        let config = MatchConfig::symmetric(seed as u64, player_count, team_count);
        let mut bots = build_skirmish_bots(&config);
        assign_plans(&mut bots, &[]);
        let profiles = bot_profile_ids(&bots);
        let mut world = World::new_match(config);
        auto_select_starting_engineer(&mut world);
        let mut snapshots = DoubleBufferedSnapshots::with_default_capacities(DEFAULT_BATTLE_UNITS);
        snapshots.publish(&world, 0.0);

        let map = world_map(&world);
        Self {
            world,
            bots,
            snapshots,
            command_ring: CommandRingBuffer::new(DEFAULT_COMMAND_RING_CAPACITY),
            accum_ms: 0.0,
            recording: RecordingState {
                mode: "skirmish".to_string(),
                map_seed: seed as u64,
                initial_setup: BugReportInitialSetup {
                    kind: "skirmish".to_string(),
                    scenario_name: None,
                    player_count,
                    team_count,
                    bot_profiles: profiles,
                    map,
                    ..BugReportInitialSetup::default()
                },
                initial_state_bytes: None,
                sim_commands: Vec::new(),
                cheats: Vec::new(),
                selections: Vec::new(),
            },
        }
    }

    /// Creates a playable offline skirmish match assigning specific `BotProfile` IDs from
    /// `bot_profiles_json` (a JSON array of profile IDs mapped sequentially to each AI slot,
    /// cycling if fewer entries are provided and using the default bot for unknown IDs).
    pub fn new_skirmish_with_bots(
        seed: u32,
        player_count: u8,
        team_count: u8,
        bot_profiles_json: &str,
    ) -> Self {
        Self::new_skirmish_with_bots_sized(
            seed,
            player_count,
            team_count,
            rts_sim::DEFAULT_MAP_WIDTH as u16,
            rts_sim::DEFAULT_MAP_HEIGHT as u16,
            bot_profiles_json,
            None,
        )
    }

    /// Creates a playable offline skirmish match with explicit `(map_width, map_height)` dimensions
    /// (`192×192`, `256×256`, `320×320`, `384×384`) and specific `BotProfile` IDs from
    /// `bot_profiles_json` (at Normal difficulty / `1.0x` AI base income).
    pub fn new_skirmish_with_bots_sized(
        seed: u32,
        player_count: u8,
        team_count: u8,
        map_width: u16,
        map_height: u16,
        bot_profiles_json: &str,
        map_id: Option<String>,
    ) -> Self {
        Self::new_skirmish_with_bots_configured(
            seed,
            player_count,
            team_count,
            map_width,
            map_height,
            bot_profiles_json,
            1,
            map_id,
            None,
        )
    }

    /// Creates a playable offline skirmish match with explicit `(map_width, map_height)` dimensions,
    /// `bot_profiles_json` (defaulting empty/unknown entries to `BotProfile::default()`),
    /// and `ai_difficulty` (`0=Easy: 0.70x`, `1=Normal: 1.00x`, `2=Hard: 1.30x`, `3=Brutal: 1.60x`).
    #[allow(clippy::too_many_arguments)]
    pub fn new_skirmish_with_bots_configured(
        seed: u32,
        player_count: u8,
        team_count: u8,
        map_width: u16,
        map_height: u16,
        bot_profiles_json: &str,
        ai_difficulty: u8,
        map_id: Option<String>,
        layout: Option<Vec<u8>>,
    ) -> Self {
        let mut config = skirmish_config(
            seed as u64,
            player_count,
            team_count,
            map_width,
            map_height,
            ai_difficulty,
        );
        config.map = parse_map_id(map_id);
        config.layout = decode_layout(layout, &config);
        let difficulty = BotDifficulty::from_u8(ai_difficulty);
        let mut bots = build_skirmish_bots_with_profiles_and_difficulty(
            &config,
            bot_profiles_json,
            difficulty,
        );
        assign_plans(&mut bots, &parse_bot_specs(bot_profiles_json));
        let profiles = bot_profile_ids(&bots);
        let mut world = World::new_match(config);
        auto_select_starting_engineer(&mut world);
        let mut snapshots = DoubleBufferedSnapshots::with_default_capacities(DEFAULT_BATTLE_UNITS);
        snapshots.publish(&world, 0.0);

        let map = world_map(&world);
        Self {
            world,
            bots,
            snapshots,
            command_ring: CommandRingBuffer::new(DEFAULT_COMMAND_RING_CAPACITY),
            accum_ms: 0.0,
            recording: RecordingState {
                mode: "skirmish".to_string(),
                map_seed: seed as u64,
                initial_setup: BugReportInitialSetup {
                    kind: "skirmish".to_string(),
                    scenario_name: None,
                    player_count,
                    team_count,
                    bot_profiles: profiles,
                    ai_difficulty,
                    map,
                    allow_cheats: false,
                },
                initial_state_bytes: None,
                sim_commands: Vec::new(),
                cheats: Vec::new(),
                selections: Vec::new(),
            },
        }
    }

    /// Switches the active world into a playable offline skirmish match with `rts-ai` opponents.
    pub fn start_skirmish(&mut self, seed: u32, player_count: u8, team_count: u8) {
        self.discard_pending_commands();
        self.begin_default_skirmish(seed, player_count, team_count);
    }

    /// Switches the active world into a playable offline skirmish match with specific `BotProfile`
    /// IDs from `bot_profiles_json` (mapped sequentially to AI slots, cycling/defaulting cleanly).
    pub fn start_skirmish_with_bots(
        &mut self,
        seed: u32,
        player_count: u8,
        team_count: u8,
        bot_profiles_json: &str,
    ) {
        self.start_skirmish_with_bots_sized(
            seed,
            player_count,
            team_count,
            rts_sim::DEFAULT_MAP_WIDTH as u16,
            rts_sim::DEFAULT_MAP_HEIGHT as u16,
            bot_profiles_json,
            None,
        );
    }

    /// Switches the active world into a playable offline skirmish match with explicit
    /// `(map_width, map_height)` dimensions (`192×192`, `256×256`, `320×320`, `384×384`)
    /// and specific `BotProfile` IDs from `bot_profiles_json` (at Normal difficulty / `1.0x`).
    #[allow(clippy::too_many_arguments)]
    pub fn start_skirmish_with_bots_sized(
        &mut self,
        seed: u32,
        player_count: u8,
        team_count: u8,
        map_width: u16,
        map_height: u16,
        bot_profiles_json: &str,
        map_id: Option<String>,
    ) {
        self.start_skirmish_with_bots_configured(
            seed,
            player_count,
            team_count,
            map_width,
            map_height,
            bot_profiles_json,
            1,
            map_id,
            None,
        );
    }

    /// Switches the active world into a playable offline skirmish match with explicit
    /// `(map_width, map_height)`, `bot_profiles_json`, and `ai_difficulty`
    /// (`0=Easy: 0.70x`, `1=Normal: 1.00x`, `2=Hard: 1.30x`, `3=Brutal: 1.60x`).
    #[allow(clippy::too_many_arguments)]
    pub fn start_skirmish_with_bots_configured(
        &mut self,
        seed: u32,
        player_count: u8,
        team_count: u8,
        map_width: u16,
        map_height: u16,
        bot_profiles_json: &str,
        ai_difficulty: u8,
        map_id: Option<String>,
        layout: Option<Vec<u8>>,
    ) {
        self.discard_pending_commands();
        let mut config = skirmish_config(
            seed as u64,
            player_count,
            team_count,
            map_width,
            map_height,
            ai_difficulty,
        );
        config.map = parse_map_id(map_id);
        config.layout = decode_layout(layout, &config);
        let mut bots = build_skirmish_bots_with_profiles_and_difficulty(
            &config,
            bot_profiles_json,
            BotDifficulty::from_u8(ai_difficulty),
        );
        assign_plans(&mut bots, &parse_bot_specs(bot_profiles_json));
        self.begin_skirmish(config, bots, player_count, team_count, ai_difficulty);
    }

    /// Returns JSON array `[{"player_id":1,"team_id":1,"profile_id":"opus_med","display_name":"Opus Med"}, ...]`
    /// of the resolved active AI bot profiles in the current match.
    pub fn active_bot_profiles_json(&self) -> String {
        self.bots.active_profiles_json()
    }

    /// Returns what the bots thought since the last call as a JSON array of `BotThought`s, or an
    /// empty string if there is nothing new.
    pub fn take_bot_thoughts_json(&mut self) -> String {
        let thoughts = self.bots.take_thoughts();
        if thoughts.is_empty() {
            return String::new();
        }
        serde_json::to_string(&thoughts).unwrap_or_default()
    }

    /// Loads one of the deterministic playtest scenarios (`opening_build`, `bridge_pathing`,
    /// `forest_garrison_ambush`, `heli_reload_micro`, `strategic_zoom_32p`, `combat_ui_stress`,
    /// `oil_derrick_capture`).
    pub fn load_scenario(&mut self, name: &str) -> Result<(), JsValue> {
        let world = World::new_scenario(name).map_err(|e| JsValue::from_str(&e))?;
        self.discard_pending_commands();
        let slots: Vec<(u8, u8, bool)> = world
            .players
            .iter()
            .map(|p| {
                // Enable AI bots for open-ended skirmish scenarios; keep micro-scenarios deterministic
                let enable_ai = matches!(name, "opening_build" | "strategic_zoom_32p")
                    && p.player_id != world.local_player_id;
                (p.player_id, p.team_id, enable_ai)
            })
            .collect();
        self.bots = BotManager::for_world_players(&slots, BotDifficulty::Normal, false);
        let player_count = world.players.len().min(u8::MAX as usize) as u8;
        let team_count = world
            .players
            .iter()
            .map(|p| p.team_id)
            .max()
            .map(|m| m.saturating_add(1))
            .unwrap_or(2);
        let profiles = bot_profile_ids(&self.bots);
        self.world = world;
        self.accum_ms = 0.0;
        self.recording = RecordingState {
            mode: "scenario".to_string(),
            map_seed: self
                .world
                .map_metadata
                .as_ref()
                .map(|m| m.seed)
                .unwrap_or(0),
            initial_setup: BugReportInitialSetup {
                kind: "scenario".to_string(),
                scenario_name: Some(name.to_string()),
                player_count,
                team_count,
                bot_profiles: profiles,
                map: world_map(&self.world),
                ..BugReportInitialSetup::default()
            },
            initial_state_bytes: None,
            sim_commands: Vec::new(),
            cheats: Vec::new(),
            selections: Vec::new(),
        };
        self.snapshots.publish(&self.world, 0.0);
        Ok(())
    }

    /// Loads a forkable `.oastate` checkpoint (supports zstd, deflate, and raw encodings).
    pub fn load_checkpoint(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        let world = World::from_checkpoint_bytes(bytes).map_err(|e| JsValue::from_str(&e))?;
        self.discard_pending_commands();
        let slots: Vec<(u8, u8, bool)> = world
            .players
            .iter()
            .map(|p| (p.player_id, p.team_id, p.player_id != world.local_player_id))
            .collect();
        self.bots = if world.local_team_id == NEUTRAL_ID {
            BotManager::default()
        } else {
            BotManager::for_world_players(&slots, BotDifficulty::Normal, false)
        };
        let player_count = world.players.len().min(u8::MAX as usize) as u8;
        let team_count = world
            .players
            .iter()
            .map(|p| p.team_id)
            .max()
            .map(|m| m.saturating_add(1))
            .unwrap_or(2);
        let profiles = bot_profile_ids(&self.bots);
        self.world = world;
        self.accum_ms = 0.0;
        self.recording = RecordingState {
            mode: "checkpoint".to_string(),
            map_seed: self
                .world
                .map_metadata
                .as_ref()
                .map(|m| m.seed)
                .unwrap_or(0),
            initial_setup: BugReportInitialSetup {
                kind: "checkpoint".to_string(),
                scenario_name: None,
                player_count,
                team_count,
                bot_profiles: profiles,
                map: world_map(&self.world),
                allow_cheats: self.world.cheats_allowed,
                ..BugReportInitialSetup::default()
            },
            initial_state_bytes: Some(bytes.to_vec()),
            sim_commands: Vec::new(),
            cheats: Vec::new(),
            selections: Vec::new(),
        };
        self.snapshots.publish(&self.world, 0.0);
        Ok(())
    }

    /// Saves the current simulation world to forkable `.oastate` checkpoint bytes.
    pub fn save_checkpoint(&self) -> Result<Vec<u8>, JsValue> {
        self.world
            .to_checkpoint_bytes()
            .map_err(|e| JsValue::from_str(&e))
    }

    /// Exports a self-contained `.oabug.json` v1 bug report bundle containing the initial setup,
    /// complete unbounded tick-0 command & selection replay log, current `.oastate` state snapshot
    /// (base64), embedded build `git_commit`, and caller-supplied client metadata JSON.
    pub fn export_bug_report_json(&self, client_meta_json: &str) -> Result<String, JsValue> {
        self.export_bug_report_with_details_json("", "", client_meta_json)
    }

    /// Exports a self-contained `.oabug.json` v1 bug report bundle including a user-authored
    /// `description`, optional base64-encoded PNG `screenshot_png_b64` (raw base64 or
    /// `data:image/png;base64,...` data URL), build `git_commit` (`OA_GIT_COMMIT`), full tick-0
    /// command/selection replay log, current `.oastate` state snapshot, and `client_meta_json`.
    pub fn export_bug_report_with_details_json(
        &self,
        description: &str,
        screenshot_png_b64: &str,
        client_meta_json: &str,
    ) -> Result<String, JsValue> {
        let client_meta = if client_meta_json.trim().is_empty() {
            serde_json::json!({})
        } else {
            serde_json::from_str(client_meta_json)
                .unwrap_or_else(|_| serde_json::json!({ "raw": client_meta_json }))
        };
        let current_state = self
            .world
            .to_checkpoint_bytes()
            .map_err(|e| JsValue::from_str(&e))?;
        let trimmed_shot = screenshot_png_b64.trim();
        let clean_shot = trimmed_shot
            .strip_prefix("data:image/png;base64,")
            .unwrap_or(trimmed_shot);
        let screenshot_opt = (!clean_shot.is_empty()).then(|| clean_shot.to_string());
        let git_commit = option_env!("OA_GIT_COMMIT")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let mut bundle = BugReportBundle::new(
            self.recording.mode.clone(),
            self.world.tick,
            self.recording.map_seed,
            self.world.terrain.width as u16,
            self.world.terrain.height as u16,
            self.world.local_player_id,
            self.world.local_team_id,
            self.recording.initial_setup.clone(),
            Vec::new(),
            self.recording.initial_state_bytes.as_deref(),
            &current_state,
            None,
            client_meta,
        )
        .with_details(description.trim(), screenshot_opt, git_commit);
        bundle.replay_sim_commands = self.recording.sim_commands.clone();
        bundle.selection_events = self.recording.selections.clone();
        bundle.cheats = self.recording.cheats.clone();
        bundle.to_json_pretty().map_err(|e| JsValue::from_str(&e))
    }

    /// Immediately restores the exact reported state snapshot embedded inside a `.oabug.json` bundle.
    pub fn load_bug_report_state(&mut self, json: &str) -> Result<(), JsValue> {
        let bundle = BugReportBundle::from_json(json).map_err(|e| JsValue::from_str(&e))?;
        let state_bytes = bundle
            .decode_current_state_bytes()
            .map_err(|e| JsValue::from_str(&e))?;
        let world =
            World::from_checkpoint_bytes(&state_bytes).map_err(|e| JsValue::from_str(&e))?;
        self.discard_pending_commands();
        self.bots = build_bots_for_world_and_setup(&world, &bundle.initial_setup);
        self.world = world;
        self.accum_ms = 0.0;
        self.recording = RecordingState {
            mode: bundle.mode,
            map_seed: bundle.map_seed,
            initial_setup: bundle.initial_setup,
            initial_state_bytes: Some(state_bytes),
            sim_commands: Vec::new(),
            cheats: Vec::new(),
            selections: Vec::new(),
        };
        self.snapshots.publish(&self.world, 0.0);
        Ok(())
    }

    /// Deterministically replays a `.oabug.json` bundle from its initial state (tick 0 or initial
    /// checkpoint) up to `bundle.tick`, re-applying every recorded selection & ring command.
    /// Returns the final reached tick.
    pub fn replay_bug_report_json(&mut self, json: &str) -> Result<u32, JsValue> {
        let bundle = BugReportBundle::from_json(json).map_err(|e| JsValue::from_str(&e))?;
        let init_state = bundle
            .decode_initial_state_bytes()
            .map_err(|e| JsValue::from_str(&e))?;

        self.discard_pending_commands();
        if let Some(ref bytes) = init_state {
            let world = World::from_checkpoint_bytes(bytes).map_err(|e| JsValue::from_str(&e))?;
            self.bots = build_bots_for_world_and_setup(&world, &bundle.initial_setup);
            self.world = world;
        } else {
            match bundle.initial_setup.kind.as_str() {
                "scenario" => {
                    let name = bundle
                        .initial_setup
                        .scenario_name
                        .as_deref()
                        .unwrap_or("opening_build");
                    self.load_scenario(name)?;
                }
                "skirmish" | "multiplayer" => {
                    let mw = if bundle.map_width >= 64 {
                        bundle.map_width
                    } else {
                        rts_sim::DEFAULT_MAP_WIDTH as u16
                    };
                    let mh = if bundle.map_height >= 64 {
                        bundle.map_height
                    } else {
                        rts_sim::DEFAULT_MAP_HEIGHT as u16
                    };
                    let setup = &bundle.initial_setup;
                    let mut config = skirmish_config(
                        bundle.map_seed,
                        setup.player_count,
                        setup.team_count,
                        mw,
                        mh,
                        setup.ai_difficulty,
                    );
                    config.map = setup.map;
                    let mut bots = build_skirmish_bots_with_profiles_and_difficulty(
                        &config,
                        &serde_json::to_string(&setup.bot_profiles).unwrap_or_default(),
                        BotDifficulty::from_u8(setup.ai_difficulty),
                    );
                    restore_plans(&mut bots, &setup.bot_profiles);
                    self.begin_skirmish(
                        config,
                        bots,
                        setup.player_count,
                        setup.team_count,
                        setup.ai_difficulty,
                    );
                }
                "benchmark" => {
                    self.world = new_benchmark(bundle.map_seed, DEFAULT_BATTLE_UNITS);
                    self.bots = BotManager::default();
                }
                other => {
                    return Err(JsValue::from_str(&format!(
                        "unsupported bug report initial setup kind '{other}'"
                    )));
                }
            }
        }

        if bundle.initial_setup.allow_cheats {
            self.world.cheats_allowed = true;
        }
        self.world.paused = false;
        let mut cheats = bundle.cheats.iter().peekable();
        let mut sel_idx = 0usize;
        let mut cmd_idx = 0usize;
        while self.world.tick < bundle.tick {
            let t = self.world.tick;
            while let Some(cheat) = cheats.next_if(|c| c.tick <= t) {
                self.world
                    .run_console_command(&cheat.input)
                    .map_err(|e| JsValue::from_str(&e))?;
            }
            while sel_idx < bundle.selection_events.len()
                && bundle.selection_events[sel_idx].tick <= t
            {
                let ev = &bundle.selection_events[sel_idx];
                if ev.is_building {
                    self.world
                        .select_building_ids(self.world.local_player_id, &ev.ids);
                } else {
                    self.world
                        .select_entity_ids(self.world.local_player_id, &ev.ids);
                }
                sel_idx += 1;
            }
            while cmd_idx < bundle.replay_sim_commands.len()
                && bundle.replay_sim_commands[cmd_idx].tick <= t
            {
                let rc = &bundle.replay_sim_commands[cmd_idx];
                let cmd_type = CommandType::from_u32(rc.cmd_type);
                if cmd_type != CommandType::SetSimPaused {
                    let cmd = SimCommand {
                        cmd_type,
                        player_id: rc.player_id,
                        team_id: rc.team_id,
                        flags: rc.flags,
                        target_entity_id: rc.target_entity_id,
                        param0: rc.param0,
                        arg0: rc.args[0],
                        arg1: rc.args[1],
                        arg2: rc.args[2],
                        arg3: rc.args[3],
                    };
                    self.world.apply_command(cmd);
                }
                cmd_idx += 1;
            }

            if !self.world.paused {
                self.bots.step_world(&mut self.world);
            }
            self.world.step();
            if self.world.tick == t {
                break;
            }
        }

        self.bots.take_thoughts(); // They are old news.

        // Apply any trailing cheats and selection events captured at bundle.tick
        for cheat in cheats {
            self.world
                .run_console_command(&cheat.input)
                .map_err(|e| JsValue::from_str(&e))?;
        }
        while sel_idx < bundle.selection_events.len()
            && bundle.selection_events[sel_idx].tick <= bundle.tick
        {
            let ev = &bundle.selection_events[sel_idx];
            if ev.is_building {
                self.world
                    .select_building_ids(self.world.local_player_id, &ev.ids);
            } else {
                self.world
                    .select_entity_ids(self.world.local_player_id, &ev.ids);
            }
            sel_idx += 1;
        }

        self.accum_ms = 0.0;
        self.recording = RecordingState {
            mode: bundle.mode,
            map_seed: bundle.map_seed,
            initial_setup: bundle.initial_setup,
            initial_state_bytes: init_state,
            sim_commands: bundle.replay_sim_commands,
            cheats: bundle.cheats,
            selections: bundle.selection_events,
        };
        self.snapshots.publish(&self.world, 0.0);
        Ok(self.world.tick)
    }

    /// Lets [`Self::run_console_command`] work until another match replaces this one.
    pub fn allow_cheats(&mut self) {
        self.world.cheats_allowed = true;
        self.recording.initial_setup.allow_cheats = true;
    }

    pub fn cheats_allowed(&self) -> bool {
        self.world.cheats_allowed
    }

    /// Runs a console command that cheats, and returns what to print. Also works while paused.
    pub fn run_console_command(&mut self, input: &str) -> Result<String, JsValue> {
        let reply = self
            .world
            .run_console_command(input)
            .map_err(|e| JsValue::from_str(&e))?;
        if reply.is_cheat {
            self.recording.cheats.push(BugReportCheat {
                tick: self.world.tick,
                input: input.to_string(),
            });
            self.snapshots.publish(&self.world, 0.0);
        }
        Ok(reply.text)
    }

    /// The values of all game variables, nested as in `game_vars.toml`.
    pub fn game_vars_json(&self) -> String {
        self.world.vars.to_json().to_string()
    }

    /// Pauses or resumes simulation stepping (publishes updated `SIM_FLAG_PAUSED` immediately).
    pub fn set_paused(&mut self, paused: bool) {
        self.world.paused = paused;
        self.snapshots.publish(&self.world, 0.0);
    }

    /// Returns whether simulation stepping is currently paused.
    pub fn is_paused(&self) -> bool {
        self.world.paused
    }

    /// Deterministically advances exactly `count` 20 Hz ticks (works even while paused).
    pub fn step_ticks(&mut self, count: u32) {
        let was_paused = self.world.paused;
        self.world.paused = false;
        for _ in 0..count {
            self.tick();
        }
        self.world.paused = was_paused;
        if was_paused {
            self.snapshots.publish(&self.world, 0.0);
        }
    }

    /// Returns JSON-serialized [`rts_sim::PathingTelemetry`] for automated playtesting.
    pub fn pathing_telemetry_json(&self) -> String {
        let tel = self.world.compute_pathing_telemetry();
        serde_json::to_string(&tel).unwrap_or_else(|_| "{}".to_string())
    }

    /// Resets continuous per-tick motion telemetry (`avg_path_tortuosity`, `angular_thrash_events`,
    /// `stutter_ticks`, `chokepoint_crossings`) before starting a measured playtest motion phase.
    pub fn reset_motion_metrics(&mut self) {
        self.world.reset_motion_metrics();
    }

    /// Computes the exact multi-row, radius-aware, terrain-snapped formation preview slots
    /// (`Float32Array` of `[x0, z0, x1, z1, ...]`) for the local player's currently selected units
    /// along right-drag vector `(x0, z0) -> (x1, z1)` with optional row `depth` (`0` = ~square).
    pub fn preview_formation_slots(
        &self,
        x0: f32,
        z0: f32,
        x1: f32,
        z1: f32,
        depth: u32,
    ) -> Vec<f32> {
        self.world
            .preview_formation_slots(self.world.local_player_id, x0, z0, x1, z1, depth)
    }

    /// Why `team_id` can't place a building with its center at `(gx, gz)`, or `undefined` if it can.
    ///
    /// `known_buildings` has six numbers for each building: its kind and team, the `x` and `z` of
    /// its center, and its size along both. They replace the buildings of this simulation, which in multiplayer has only
    /// the map.
    pub fn placement_problem(
        &self,
        gx: i32,
        gz: i32,
        kind: u8,
        team_id: u8,
        known_buildings: Option<Vec<f32>>,
    ) -> Option<String> {
        let Some(kind) = BuildingKind::from_u8(kind) else {
            return Some("Unknown building".into());
        };
        let (x, z) = (gx as f32, gz as f32);
        let problem = match known_buildings {
            None => self.world.placement_problem(kind, x, z, team_id),
            Some(known) => {
                let sites = known.as_chunks::<6>().0.iter().filter_map(
                    |&[k, team, x, z, size_x, size_z]| {
                        Some(rts_sim::Site {
                            kind: BuildingKind::from_u8(k as u8)?,
                            team: team as u8,
                            x,
                            z,
                            footprint: (size_x as u8, size_z as u8),
                        })
                    },
                );
                rts_sim::placement_problem(&self.world.terrain, sites, kind, x, z, team_id)
            }
        };
        problem.map(|p| p.message())
    }

    /// Exports the full Shift+RMB queued order chains for all currently selected local-player units (#9)
    /// as JSON: `Array<{ unit_id: number, x: number, z: number, waypoints: Array<{ kind: string, x: number, z: number }> }>`.
    pub fn selected_order_chains_json(&self) -> String {
        self.world
            .selected_order_chains_json(self.world.local_player_id)
    }

    /// Atomically replaces the local player's unit selection with the exact surviving live owned
    /// `entity_ids` (used for rock-solid control group recall `1..9`) and publishes immediately.
    pub fn select_entity_ids(&mut self, entity_ids: &[u32]) -> u32 {
        self.recording.selections.push(BugReportSelectionEvent {
            tick: self.world.tick,
            is_building: false,
            ids: entity_ids.to_vec(),
        });
        let count = self
            .world
            .select_entity_ids(self.world.local_player_id, entity_ids);
        self.snapshots.publish(&self.world, 0.0);
        count
    }

    /// Atomically replaces the local player's building selection with the exact surviving alive
    /// owned (or civilian) `building_ids` (multi-building selection & control groups) and publishes immediately.
    pub fn select_building_ids(&mut self, building_ids: &[u32]) -> u32 {
        self.recording.selections.push(BugReportSelectionEvent {
            tick: self.world.tick,
            is_building: true,
            ids: building_ids.to_vec(),
        });
        let count = self
            .world
            .select_building_ids(self.world.local_player_id, building_ids);
        self.snapshots.publish(&self.world, 0.0);
        count
    }

    /// Drains inbound commands from the SPSC ring buffer, steps embedded AI bots (in skirmish),
    /// advances one fixed 20 Hz tick, writes into the inactive snapshot buffer, and swaps.
    pub fn tick(&mut self) {
        while let Some(cmd) = self.command_ring.pop() {
            match cmd.cmd_type {
                CommandType::StartSkirmish => {
                    let seed = if cmd.param0 == 0 { 42 } else { cmd.param0 };
                    let players = ((cmd.target_entity_id & 0xFF) as u8).max(2);
                    let teams = (((cmd.target_entity_id >> 8) & 0xFF) as u8).max(2);
                    // Commands queued after this one belong to the new match, so keep them.
                    if cmd.arg0 >= 64.0 && cmd.arg1 >= 64.0 {
                        let (w, h) = (cmd.arg0.round() as u16, cmd.arg1.round() as u16);
                        let config = skirmish_config(seed as u64, players, teams, w, h, 1);
                        let mut bots = build_skirmish_bots_with_profiles_and_difficulty(
                            &config,
                            "[]",
                            BotDifficulty::Normal,
                        );
                        assign_plans(&mut bots, &[]);
                        self.begin_skirmish(config, bots, players, teams, 1);
                    } else {
                        self.begin_default_skirmish(seed, players, teams);
                    }
                }
                _ => {
                    if cmd.cmd_type != CommandType::Noop
                        && cmd.cmd_type != CommandType::SetCameraBounds
                    {
                        self.recording.sim_commands.push(BugReportSimCommand {
                            tick: self.world.tick,
                            cmd_type: cmd.cmd_type as u32,
                            player_id: cmd.player_id,
                            team_id: cmd.team_id,
                            flags: cmd.flags,
                            target_entity_id: cmd.target_entity_id,
                            param0: cmd.param0,
                            args: [cmd.arg0, cmd.arg1, cmd.arg2, cmd.arg3],
                        });
                    }
                    self.world.apply_command(cmd);
                }
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        let start = std::time::Instant::now();

        if !self.world.paused {
            self.bots.step_world(&mut self.world);
        }
        self.world.step();

        #[cfg(not(target_arch = "wasm32"))]
        let last_tick_ms = start.elapsed().as_secs_f32() * 1000.0;
        #[cfg(target_arch = "wasm32")]
        let last_tick_ms = 0.0_f32;

        self.snapshots.publish(&self.world, last_tick_ms);
    }

    /// Fixed-timestep accumulator helper (50 ms per 20 Hz tick, capped at `max_steps`).
    /// Returns the number of simulation ticks executed.
    pub fn step_elapsed_ms(&mut self, elapsed_ms: f32, max_steps: u32) -> u32 {
        let step_ms = SIM_TICK_DT * 1000.0;
        let cap = max_steps.max(1);
        let max_accum = step_ms * (cap as f32);
        self.accum_ms = (self.accum_ms + elapsed_ms.max(0.0)).min(max_accum);

        let mut executed = 0u32;
        while self.accum_ms >= step_ms && executed < cap {
            self.tick();
            self.accum_ms -= step_ms;
            executed += 1;
        }
        executed
    }

    /// Current front snapshot buffer index (`0` or `1`). Flips after every `tick()`.
    pub fn front_buffer_index(&self) -> u32 {
        self.snapshots.front_index()
    }

    /// Byte offset of `SnapshotHeader` (`16 x u32` = 64 B) in WASM linear memory.
    pub fn snapshot_header_ptr(&self) -> usize {
        self.snapshots.front().header.as_ptr() as usize
    }

    /// Byte offset of flat `UnitRenderRecord` array (`max_units * 12 x u32`) in WASM memory.
    pub fn units_ptr(&self) -> usize {
        self.snapshots.front().units.as_ptr() as usize
    }

    /// Byte offset of flat `BuildingRenderRecord` array (`max_buildings * 8 x u32`) in WASM memory.
    pub fn buildings_ptr(&self) -> usize {
        self.snapshots.front().buildings.as_ptr() as usize
    }

    /// Byte offset of flat `ScrapRenderRecord` array (`max_scrap * 6 x u32`) in WASM memory.
    pub fn scrap_ptr(&self) -> usize {
        self.snapshots.front().scrap.as_ptr() as usize
    }

    /// Byte offset of flat `ProjectileRenderRecord` array (`max_projectiles * 8 x u32`) in WASM memory.
    pub fn projectiles_ptr(&self) -> usize {
        self.snapshots.front().projectiles.as_ptr() as usize
    }

    /// Byte offset of `PlayerHudBuffer` (`20 x u32` = 80 B, ABI v2) in WASM memory.
    pub fn hud_ptr(&self) -> usize {
        self.snapshots.front().hud.as_ptr() as usize
    }

    /// Byte offset of flat `FxEventRecord` array (`max_fx_events * 8 x u32`, ABI v2) in WASM memory.
    pub fn fx_events_ptr(&self) -> usize {
        self.snapshots.front().fx_events.as_ptr() as usize
    }

    /// Byte offset of flat `SmokeCloudRenderRecord` array (`MAX_SMOKE_CLOUDS * 4 x f32`, ABI v2) in WASM memory.
    pub fn smoke_clouds_ptr(&self) -> usize {
        self.snapshots.front().smoke_clouds.as_ptr() as usize
    }

    /// Byte offset of `terrain_heights` (`Float32Array`, `map_width * map_height`).
    pub fn terrain_heights_ptr(&self) -> usize {
        self.world.terrain.heights.as_ptr() as usize
    }

    /// Byte offset of `terrain_types` (`Uint8Array`, `map_width * map_height`), as far as the
    /// viewer knows them.
    pub fn terrain_types_ptr(&self) -> usize {
        self.snapshots.front().terrain_types.as_ptr() as usize
    }

    /// Byte offset of `fow_grid` (`Uint8Array`, `map_width * map_height`).
    pub fn fow_grid_ptr(&self) -> usize {
        self.world.terrain.fow.as_ptr() as usize
    }

    /// Byte offset of continuous `river_sdf` (`Float32Array`, `map_width * map_height`;
    /// `< 0` inside river, `0` shoreline, `> 0` on land, row-major `z * map_width + x`).
    pub fn river_sdf_ptr(&self) -> usize {
        self.world.terrain.river_sdf.as_ptr() as usize
    }

    /// Element count of `river_sdf` (`map_width * map_height`).
    pub fn river_sdf_len(&self) -> u32 {
        self.world.terrain.river_sdf.len() as u32
    }

    /// Returns JSON-serialized [`rts_sim::MapFeatures`] (rivers, `0°`/`±45°`/`90°` vector roads &
    /// 3D bridges, urban plazas, sculpted cliffs, organic forests, and rock outcrops).
    pub fn map_features_json(&self) -> String {
        self.world
            .map_features
            .to_json()
            .unwrap_or_else(|_| "{}".to_string())
    }

    /// Initial neutral buildings on the map (civilian buildings and oil derricks), as JSON for
    /// placing client-side ground decorations before those buildings are scouted.
    pub fn map_buildings_json(&self) -> String {
        let buildings: Vec<serde_json::Value> = self
            .world
            .map_metadata
            .as_ref()
            .map(|meta| {
                meta.civilian_buildings
                    .iter()
                    .map(|b| {
                        let (fx, fz) = b.footprint();
                        let design = if b.kind.is_oil_derrick() {
                            Some("oil-derrick")
                        } else {
                            b.look.design().map(|d| d.id)
                        };
                        match design {
                            Some(design) => serde_json::json!({
                                "x": b.x,
                                "z": b.z,
                                "half_x": fx as f32 * 0.5,
                                "half_z": fz as f32 * 0.5,
                                "design": design,
                            }),
                            None => serde_json::json!({
                                "x": b.x,
                                "z": b.z,
                                "half_x": fx as f32 * 0.5,
                                "half_z": fz as f32 * 0.5,
                            }),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        serde_json::Value::Array(buildings).to_string()
    }

    /// Weighted supply currently used by `player_id` (live units + queued production).
    pub fn player_supply_used(&self, player_id: u8) -> u32 {
        self.world.player_supply_used(player_id)
    }

    /// Weighted supply cap for `player_id`.
    pub fn player_unit_cap(&self, player_id: u8) -> u32 {
        self.world.player_unit_cap(player_id)
    }

    /// Live passive credit income per second for `player_id` (base income scaled by AI difficulty
    /// + sub-linear Oil Derrick bonus).
    pub fn player_income_per_sec(&self, player_id: u8) -> f32 {
        self.world
            .player_state(player_id)
            .map_or(0.0, |ps| ps.passive_income_per_sec)
    }

    /// Byte offset of `CommandRingHeader` (`4 x u32` = 16 B) in WASM memory.
    pub fn command_ring_header_ptr(&self) -> usize {
        self.command_ring.header_ptr() as usize
    }

    /// Byte offset of `CommandRecord` ring data (`capacity * 8 x u32`) in WASM memory.
    pub fn command_ring_data_ptr(&self) -> usize {
        self.command_ring.data_ptr() as usize
    }

    /// Updates `last_tick_ms` in the current front snapshot header (for JS `performance.now()` timing).
    pub fn set_last_tick_ms(&mut self, ms: f32) {
        self.snapshots.set_front_last_tick_ms(ms);
    }

    /// Returns ABI version (`2`).
    pub fn abi_version(&self) -> u32 {
        ABI_VERSION
    }

    /// True when compiled with multi-core `rayon` enabled.
    pub fn parallel_enabled(&self) -> bool {
        PARALLEL_ENABLED
    }
}

impl SimBridge {
    /// Drops commands still queued for the world being replaced; their entity ids and player
    /// would otherwise be applied to the new one.
    fn discard_pending_commands(&mut self) {
        while self.command_ring.pop().is_some() {}
    }

    fn begin_default_skirmish(&mut self, seed: u32, player_count: u8, team_count: u8) {
        let config = MatchConfig::symmetric(seed as u64, player_count, team_count);
        let mut bots = build_skirmish_bots(&config);
        assign_plans(&mut bots, &[]);
        self.begin_skirmish(config, bots, player_count, team_count, 1);
    }

    fn begin_skirmish(
        &mut self,
        config: MatchConfig,
        bots: BotManager,
        player_count: u8,
        team_count: u8,
        ai_difficulty: u8,
    ) {
        self.recording = RecordingState {
            mode: "skirmish".to_string(),
            map_seed: config.seed,
            initial_setup: BugReportInitialSetup {
                kind: "skirmish".to_string(),
                scenario_name: None,
                player_count,
                team_count,
                bot_profiles: bot_profile_ids(&bots),
                ai_difficulty,
                map: config.map,
                allow_cheats: false,
            },
            initial_state_bytes: None,
            sim_commands: Vec::new(),
            cheats: Vec::new(),
            selections: Vec::new(),
        };
        self.bots = bots;
        self.world = World::new_match(config);
        auto_select_starting_engineer(&mut self.world);
        self.accum_ms = 0.0;
        self.snapshots.publish(&self.world, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rts_sim::abi::{
        CommandType, SimCommand, HDR_ABI_VERSION, HDR_TICK, HDR_UNIT_COUNT, HUD_CREDITS,
        UNIT_FLAGS, UNIT_STRIDE_WORDS,
    };
    use rts_sim::types::UNIT_FLAG_SELECTED;

    /// Finds `name(params)` in `source` and returns how many parameters it takes, ignoring `self`.
    fn param_count(source: &str, name: &str, prefix: &str) -> Option<usize> {
        let start = source.find(&format!("{prefix}{name}("))? + prefix.len() + name.len() + 1;
        let params = &source[start..start + source[start..].find(')')?];
        Some(
            params
                .split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty() && !p.ends_with("self"))
                .count(),
        )
    }

    /// The web client calls these methods without checking that they exist.
    #[test]
    fn every_method_the_web_client_declares_is_exported() {
        let client = include_str!("../../../web/src/bridge/wasmModule.ts");
        let rust = include_str!("lib.rs");
        let begin = client
            .find("// wasm-interface-begin")
            .expect("begin marker");
        let end = client.find("// wasm-interface-end").expect("end marker");

        let mut checked = 0;
        for line in client[begin..end].lines() {
            // A method is declared as `  name(...`, indented by exactly two spaces.
            let Some((name, _)) = line.strip_prefix("  ").and_then(|l| l.split_once('(')) else {
                continue;
            };
            if name.is_empty()
                || !name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || "_0123456789".contains(c))
            {
                continue;
            }
            let in_client = param_count(&client[begin..end], name, "  ");
            let in_rust = param_count(rust, name, "pub fn ");
            assert!(
                in_rust.is_some(),
                "wasmModule.ts declares {name}, which rts-wasm doesn't export"
            );
            assert_eq!(
                in_client, in_rust,
                "{name} takes a different number of arguments in Rust"
            );
            checked += 1;
        }
        assert!(
            checked >= 40,
            "only found {checked} methods; has the format of wasmModule.ts changed?"
        );
    }

    #[test]
    fn bridge_initializes_swaps_buffers_and_processes_command_ring() {
        let mut bridge = SimBridge::new(42, 256);
        assert_eq!(bridge.abi_version(), ABI_VERSION);
        assert_eq!(bridge.front_buffer_index(), 1);
        assert_ne!(bridge.snapshot_header_ptr(), 0);
        assert_ne!(bridge.units_ptr(), 0);
        assert_ne!(bridge.buildings_ptr(), 0);
        assert_ne!(bridge.scrap_ptr(), 0);
        assert_ne!(bridge.projectiles_ptr(), 0);
        assert_ne!(bridge.hud_ptr(), 0);
        assert_ne!(bridge.fx_events_ptr(), 0);
        assert_ne!(bridge.smoke_clouds_ptr(), 0);
        assert_ne!(bridge.terrain_heights_ptr(), 0);
        assert_ne!(bridge.terrain_types_ptr(), 0);
        assert_ne!(bridge.river_sdf_ptr(), 0);
        assert_eq!(bridge.river_sdf_len(), 256 * 256);
        assert_ne!(bridge.fow_grid_ptr(), 0);
        assert_ne!(bridge.command_ring_header_ptr(), 0);
        assert_ne!(bridge.command_ring_data_ptr(), 0);

        let mf_json = bridge.map_features_json();
        assert!(mf_json.contains("\"rivers\""));
        assert!(mf_json.contains("\"bridges\""));
        assert!(mf_json.contains("\"roads\""));
        assert!(mf_json.contains("\"plazas\""));
        assert!(mf_json.contains("\"cliffs\""));
        assert!(mf_json.contains("\"forest_species\""));

        let pushed = bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::SelectBox,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 0,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 256.0,
            arg3: 256.0,
        });
        assert!(pushed);

        let steps = bridge.step_elapsed_ms(110.0, 4);
        assert_eq!(steps, 2);

        let front = bridge.snapshots.front();
        assert_eq!(front.header[HDR_ABI_VERSION], ABI_VERSION);
        assert_eq!(front.header[HDR_TICK], 2);
        assert_eq!(front.header[HDR_UNIT_COUNT], 256);

        let flags0 = front.units[UNIT_FLAGS];
        assert_ne!(flags0 & UNIT_FLAG_SELECTED, 0);
        assert_eq!(front.units.len() % UNIT_STRIDE_WORDS, 0);
    }

    #[test]
    fn bridge_skirmish_mode_populates_hud_fow_and_runs_ai() {
        let mut bridge = SimBridge::new_skirmish(7, 2, 2);
        let init_bldgs = bridge.world.buildings.len();
        for _ in 0..160 {
            bridge.tick();
        }
        let front = bridge.snapshots.front();
        assert!(f32::from_bits(front.hud[HUD_CREDITS]) >= 1500.0);
        assert!(front.header[HDR_UNIT_COUNT] >= 1);
        assert!(
            bridge.world.buildings.len() > init_bldgs,
            "embedded rts-ai opponent should construct its opening Barracks in offline skirmish"
        );
    }

    #[test]
    fn skirmish_1v1_gives_human_exclusive_control_of_team0_while_ai_runs_team1() {
        use rts_sim::{BuildingKind, SIM_TICK_DT, STARTING_CREDITS};

        // 1v1: Player 0 (Team 0) is Human; Player 1 (Team 1) is AI
        let mut bridge = SimBridge::new_skirmish(42, 2, 2);
        assert_eq!(bridge.bots.bots.len(), 1);
        assert!(
            bridge
                .bots
                .bots
                .iter()
                .all(|b| b.player_id != 0 && b.team_id != 0),
            "Team 0 / Player 0 must have zero AI bots in 1v1 skirmish"
        );

        // Also check 4-team solo FFA: 0 bots on Team 0, 3 AI bots on Teams 1..3
        let ffa = SimBridge::new_skirmish(42, 4, 4);
        assert_eq!(ffa.bots.bots.len(), 3);
        assert!(ffa
            .bots
            .bots
            .iter()
            .all(|b| b.player_id != 0 && b.team_id != 0));

        // Capture Player 0's starting Engineer state
        let eng0_idx = (0..bridge.world.units.len())
            .find(|&i| bridge.world.units.owner[i] == 0)
            .expect("Player 0 should have a starting Engineer");
        let eng0_id = bridge.world.units.ids[eng0_idx];
        let start_x = bridge.world.units.pos_x[eng0_idx];
        let start_z = bridge.world.units.pos_z[eng0_idx];

        // Run 200 ticks (10 seconds) with ZERO human commands
        for _ in 0..200 {
            bridge.tick();
        }

        // Team 0 (Human) MUST remain completely idle with 0 AI buildings and exact passive credits
        let eng0_after = bridge.world.units.index_of(eng0_id).unwrap();
        assert!((bridge.world.units.pos_x[eng0_after] - start_x).abs() < 1e-4);
        assert!((bridge.world.units.pos_z[eng0_after] - start_z).abs() < 1e-4);
        let team0_bldgs = bridge
            .world
            .buildings
            .team
            .iter()
            .filter(|&&t| t == 0)
            .count();
        assert_eq!(team0_bldgs, 0, "Team 0 must have 0 autonomous AI buildings");

        let expected_p0_credits =
            STARTING_CREDITS + 200.0 * SIM_TICK_DT * defaults().economy.passive_income;
        let p0_credits = bridge.world.player_state(0).unwrap().credits;
        assert!(
            (p0_credits - expected_p0_credits).abs() < 0.5,
            "Player 0 credits should only rise by passive income: got {p0_credits}, expected {expected_p0_credits}"
        );

        // Team 1 (AI) MUST have expanded autonomously and spent credits
        let team1_bldgs = bridge
            .world
            .buildings
            .team
            .iter()
            .filter(|&&t| t == 1)
            .count();
        assert!(
            team1_bldgs >= 1,
            "Team 1 AI should autonomously construct a Barracks"
        );
        let p1_credits = bridge.world.player_state(1).unwrap().credits;
        assert!(
            p1_credits < expected_p0_credits - 800.0,
            "Team 1 AI should have spent credits on expansion (got {p1_credits})"
        );

        // Now issue human SelectEntity + Move + BuildStructure (Barracks) for Player 0 via CommandRingBuffer
        // Pick the nearest legal off-road Open site around Player 0's Engineer so the build order always lands cleanly.
        let (build_x, build_z) = (4i32..=18)
            .flat_map(|r| {
                [
                    (start_x + r as f32, start_z),
                    (start_x, start_z + r as f32),
                    (start_x - r as f32, start_z),
                    (start_x, start_z - r as f32),
                    (start_x + r as f32, start_z + r as f32),
                    (start_x + r as f32, start_z - r as f32),
                    (start_x - r as f32, start_z + r as f32),
                    (start_x - r as f32, start_z - r as f32),
                ]
            })
            .find(|&(cx, cz)| {
                bridge
                    .world
                    .terrain
                    .can_place_building(BuildingKind::Barracks, cx, cz)
            })
            .expect("expected a legal off-road Barracks site near Player 0's Engineer");
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::SelectEntity,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: eng0_id,
            param0: 0,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 0.0,
            arg3: 0.0,
        }));
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::Move,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 0,
            arg0: start_x + 4.0,
            arg1: start_z,
            arg2: 0.0,
            arg3: 0.0,
        }));
        bridge.tick();
        for _ in 0..30 {
            bridge.tick();
        }
        let eng0_moved = bridge.world.units.index_of(eng0_id).unwrap();
        assert!(
            bridge.world.units.pos_x[eng0_moved] > start_x + 1.5,
            "Human Move command should move Player 0's Engineer"
        );

        // Order Player 0's Engineer to construct a Barracks
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::BuildStructure,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: eng0_id,
            param0: BuildingKind::Barracks as u32,
            arg0: build_x,
            arg1: build_z,
            arg2: 0.0,
            arg3: 0.0,
        }));
        for _ in 0..140 {
            bridge.tick();
            if bridge.world.buildings.team.contains(&0) {
                break;
            }
        }
        let team0_bldgs_after = bridge
            .world
            .buildings
            .team
            .iter()
            .zip(bridge.world.buildings.owner.iter())
            .filter(|&(&t, &o)| t == 0 && o == 0)
            .count();
        assert_eq!(
            team0_bldgs_after, 1,
            "Player 0's Engineer should arrive and start constructing Player 0's Barracks"
        );
    }

    #[test]
    fn bridge_stepped_playtest_scenarios_checkpoints_and_telemetry() {
        let mut bridge = SimBridge::new_skirmish(1, 2, 2);
        bridge.load_scenario("bridge_pathing").unwrap();
        bridge.set_paused(true);
        assert!(bridge.is_paused());

        // Normal tick() does not advance while paused
        bridge.tick();
        assert_eq!(bridge.world.tick, 0);

        // step_ticks() advances deterministically even while paused, keeping paused state intact
        bridge.reset_motion_metrics();
        bridge.step_ticks(30);
        assert_eq!(bridge.world.tick, 30);
        assert!(bridge.is_paused());

        let tel_json = bridge.pathing_telemetry_json();
        assert!(tel_json.contains("\"severe_ground_overlap_pairs\""));
        assert!(tel_json.contains("\"illegal_terrain_count\":0"));
        assert!(tel_json.contains("\"footprint_terrain_violations\":0"));
        assert!(tel_json.contains("\"footprint_building_violations\":0"));
        assert!(tel_json.contains("\"avg_path_tortuosity\""));
        assert!(tel_json.contains("\"angular_thrash_events\""));
        assert!(tel_json.contains("\"stutter_ticks\""));
        assert!(tel_json.contains("\"chokepoint_crossings\""));

        // Save and reload .oastate checkpoint cleanly
        let cp = bridge.save_checkpoint().unwrap();
        let mut restored = SimBridge::new(1, 16);
        restored.load_checkpoint(&cp).unwrap();
        assert_eq!(restored.world.tick, 30);
        assert_eq!(restored.world.units.len(), bridge.world.units.len());
    }

    #[test]
    fn bridge_preview_formation_slots_returns_exact_non_overlapping_pairs() {
        let mut bridge = SimBridge::new_skirmish(42, 2, 2);
        bridge.load_scenario("bridge_pathing").unwrap();
        let team0_ids: Vec<u32> = (0..bridge.world.units.len())
            .filter(|&i| bridge.world.units.owner[i] == 0)
            .take(12)
            .map(|i| bridge.world.units.ids[i])
            .collect();
        let sel = bridge.select_entity_ids(&team0_ids);
        assert_eq!(sel, 12);

        let slots = bridge.preview_formation_slots(92.0, 146.0, 114.0, 146.0, 0);
        assert_eq!(slots.len(), 24, "expected 12 * 2 f32 coordinates");
        for pair in slots.as_chunks::<2>().0 {
            assert!(pair[0].is_finite() && pair[1].is_finite());
        }

        // Verify oil_derrick_capture scenario loads cleanly and exposes neutral Oil Derricks
        bridge.load_scenario("oil_derrick_capture").unwrap();
        let derrick_cnt = bridge
            .world
            .buildings
            .kind
            .iter()
            .filter(|&&k| k == rts_sim::BuildingKind::OilDerrick as u8)
            .count();
        assert_eq!(
            derrick_cnt, 4,
            "oil_derrick_capture should expose 4 Oil Derricks"
        );
    }

    #[test]
    fn bridge_ai_catalog_and_skirmish_with_specific_and_heterogeneous_bots() {
        let cat_free = ai_catalog_json();
        let cat_method = SimBridge::ai_catalog_json();
        assert_eq!(cat_free, cat_method);
        let parsed: serde_json::Value =
            serde_json::from_str(&cat_free).expect("valid catalog JSON");
        let entries = parsed.as_array().expect("catalog is JSON array");
        let expected_ids = [
            "sonnet_high",
            "carbon_med",
            "neon_high",
            "helium_high",
            "opus_med",
        ];
        assert_eq!(entries.len(), expected_ids.len());
        for expected_id in expected_ids {
            assert!(
                entries.iter().any(|e| e["id"] == expected_id),
                "missing bot profile '{expected_id}' in catalog JSON"
            );
        }

        // 1v1 against Opus Med: Player 0 remains strictly human (0 autonomous moves over 120 ticks)
        // while Player 1 (opus_med) actively moves/builds/expands.
        let mut bridge = SimBridge::new_skirmish_with_bots(42, 2, 2, r#"["opus_med"]"#);
        let active: serde_json::Value =
            serde_json::from_str(&bridge.active_bot_profiles_json()).expect("valid active JSON");
        let active_arr = active.as_array().unwrap();
        assert_eq!(active_arr.len(), 1);
        assert_eq!(active_arr[0]["player_id"], 1);
        assert_eq!(active_arr[0]["team_id"], 1);
        assert_eq!(active_arr[0]["profile_id"], "opus_med");
        assert_eq!(active_arr[0]["display_name"], "Opus Med");

        let eng0_idx = (0..bridge.world.units.len())
            .find(|&i| bridge.world.units.owner[i] == 0)
            .expect("Player 0 starting Engineer");
        let eng0_id = bridge.world.units.ids[eng0_idx];
        let p0_start = (
            bridge.world.units.pos_x[eng0_idx],
            bridge.world.units.pos_z[eng0_idx],
        );

        let eng1_idx = (0..bridge.world.units.len())
            .find(|&i| bridge.world.units.owner[i] == 1)
            .expect("Player 1 starting Engineer");
        let eng1_id = bridge.world.units.ids[eng1_idx];
        let p1_start = (
            bridge.world.units.pos_x[eng1_idx],
            bridge.world.units.pos_z[eng1_idx],
        );
        let init_bldgs = bridge.world.buildings.len();

        for _ in 0..160 {
            bridge.tick();
        }

        let eng0_after = bridge.world.units.index_of(eng0_id).unwrap();
        assert!(
            (bridge.world.units.pos_x[eng0_after] - p0_start.0).abs() < 1e-4
                && (bridge.world.units.pos_z[eng0_after] - p0_start.1).abs() < 1e-4,
            "Player 0 must remain strictly human with zero autonomous moves"
        );
        let p1_moved = bridge.world.units.index_of(eng1_id).is_some_and(|i| {
            (bridge.world.units.pos_x[i] - p1_start.0).abs() > 0.25
                || (bridge.world.units.pos_z[i] - p1_start.1).abs() > 0.25
        });
        assert!(
            bridge.world.buildings.len() > init_bldgs || p1_moved,
            "Player 1 (opus_med) should actively build or expand within 160 ticks"
        );

        // 2v2 heterogeneous mix + unknown ID fallback
        bridge.start_skirmish_with_bots(42, 4, 2, r#"["sonnet_high","opus_med","unknown_bot"]"#);
        let active2: serde_json::Value =
            serde_json::from_str(&bridge.active_bot_profiles_json()).expect("valid 2v2 JSON");
        let arr2 = active2.as_array().unwrap();
        assert_eq!(arr2.len(), 3);
        assert_eq!(arr2[0]["profile_id"], "sonnet_high");
        assert_eq!(arr2[1]["profile_id"], "opus_med");
        assert_eq!(arr2[2]["profile_id"], BotProfile::default().id());
        for _ in 0..40 {
            bridge.tick();
        }
    }

    #[test]
    fn bridge_bug_report_export_loads_state_and_replays_deterministically_from_tick_0() {
        use rts_sim::BuildingKind;

        let mut bridge = SimBridge::new_skirmish_with_bots(42, 2, 2, r#"["opus_med"]"#);
        let eng0_idx = (0..bridge.world.units.len())
            .find(|&i| bridge.world.units.owner[i] == 0)
            .expect("Player 0 Engineer");
        let eng0_id = bridge.world.units.ids[eng0_idx];
        let (sx, sz) = (
            bridge.world.units.pos_x[eng0_idx],
            bridge.world.units.pos_z[eng0_idx],
        );

        // Step 10 ticks, select Engineer, issue Move, step 20 ticks, issue BuildStructure, step 70 ticks
        for _ in 0..10 {
            bridge.tick();
        }
        assert_eq!(bridge.select_entity_ids(&[eng0_id]), 1);
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::Move,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 0,
            arg0: sx + 5.0,
            arg1: sz,
            arg2: 0.0,
            arg3: 0.0,
        }));
        for _ in 0..20 {
            bridge.tick();
        }
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::BuildStructure,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: eng0_id,
            param0: BuildingKind::Barracks as u32,
            arg0: sx + 10.0,
            arg1: sz,
            arg2: 0.0,
            arg3: 0.0,
        }));
        for _ in 0..70 {
            bridge.tick();
        }
        assert_eq!(bridge.world.tick, 100);

        let report_json = bridge
            .export_bug_report_json(r#"{"note":"wave16-roundtrip","fps":60}"#)
            .expect("export_bug_report_json should succeed");
        let bundle = BugReportBundle::from_json(&report_json).expect("valid BugReportBundle JSON");
        assert_eq!(bundle.mode, "skirmish");
        assert_eq!(bundle.tick, 100);
        assert_eq!(bundle.map_seed, 42);
        // The report also names the plan that the bot follows
        assert_eq!(bundle.initial_setup.bot_profiles.len(), 1);
        assert_eq!(
            bundle.initial_setup.bot_profiles[0].split('#').next(),
            Some("opus_med")
        );
        assert_eq!(bundle.client_meta["note"], "wave16-roundtrip");
        assert_eq!(bundle.selection_events.len(), 1);
        assert_eq!(bundle.replay_sim_commands.len(), 2);

        let orig_eng = bridge.world.units.index_of(eng0_id).unwrap();
        let orig_pos = (
            bridge.world.units.pos_x[orig_eng],
            bridge.world.units.pos_z[orig_eng],
        );
        let orig_units = bridge.world.units.len();
        let orig_bldgs = bridge.world.buildings.len();
        let orig_p0_cred = bridge.world.player_state(0).unwrap().credits;
        let orig_p1_cred = bridge.world.player_state(1).unwrap().credits;

        // 1. State snapshot restore matches exact world state
        let mut loaded = SimBridge::new(1, 16);
        loaded
            .load_bug_report_state(&report_json)
            .expect("load_bug_report_state should succeed");
        assert_eq!(loaded.world.tick, 100);
        assert_eq!(loaded.world.units.len(), orig_units);
        assert_eq!(loaded.world.buildings.len(), orig_bldgs);
        let load_eng = loaded.world.units.index_of(eng0_id).unwrap();
        assert!((loaded.world.units.pos_x[load_eng] - orig_pos.0).abs() < 1e-5);
        assert!((loaded.world.units.pos_z[load_eng] - orig_pos.1).abs() < 1e-5);

        // 2. Deterministic tick-0 replay reaches exact identical state at tick 100
        let mut replayed = SimBridge::new(1, 16);
        let reached = replayed
            .replay_bug_report_json(&report_json)
            .expect("replay_bug_report_json should succeed");
        assert_eq!(reached, 100);
        assert_eq!(replayed.world.units.len(), orig_units);
        assert_eq!(replayed.world.buildings.len(), orig_bldgs);
        let rep_eng = replayed.world.units.index_of(eng0_id).unwrap();
        assert!(
            (replayed.world.units.pos_x[rep_eng] - orig_pos.0).abs() < 1e-4
                && (replayed.world.units.pos_z[rep_eng] - orig_pos.1).abs() < 1e-4,
            "tick-0 replay Engineer pos mismatch: {:?} vs {:?}",
            (
                replayed.world.units.pos_x[rep_eng],
                replayed.world.units.pos_z[rep_eng]
            ),
            orig_pos
        );
        assert!((replayed.world.player_state(0).unwrap().credits - orig_p0_cred).abs() < 1e-3);
        assert!((replayed.world.player_state(1).unwrap().credits - orig_p1_cred).abs() < 1e-3);
    }

    #[test]
    fn bridge_load_bug_report_state_recovers_stuck_helipad_reload_cleanly() {
        use rts_sim::{BuildingKind, PlayerCommand, UnitKind};

        let mut src = SimBridge::new_skirmish(1337, 2, 2);
        let pad_id = src
            .world
            .spawn_match_building(BuildingKind::Helipad, 0, 0, 48.0, 200.0, 1.0);
        let heli_old = src
            .world
            .spawn_match_unit(UnitKind::Helicopter, 0, 0, 50.0, 186.0, 0.0);
        let heli_empty = src
            .world
            .spawn_match_unit(UnitKind::Helicopter, 0, 0, 49.5, 200.2, 0.0);
        let ei = src.world.units.index_of(heli_empty).unwrap();
        src.world.units.rocket_count[ei] = 0;
        let oi = src.world.units.index_of(heli_old).unwrap();
        src.world.units.reload_progress[oi] = 1.60;
        let pi = src.world.buildings.index_of(pad_id).unwrap();
        src.world.buildings.reloading_heli_id[pi] = heli_old;
        src.world
            .apply_player_command(PlayerCommand::HelipadReload {
                player_id: 0,
                heli_ids: vec![heli_empty],
                helipad_id: pad_id,
                shift_queue: false,
            });
        let report_json = src.export_bug_report_json("{}").unwrap();

        let mut restored = SimBridge::new(1, 16);
        restored.load_bug_report_state(&report_json).unwrap();
        restored.step_ticks(120);
        let ei2 = restored.world.units.index_of(heli_empty).unwrap();
        assert_eq!(
            restored.world.units.rocket_count[ei2],
            defaults().helicopter.max_rockets,
            "loaded bug report with leaked helipad slot must reclaim slot and reload empty heli"
        );
    }

    #[test]
    fn bridge_bug_report_with_details_roundtrip_and_legacy_backwards_compat() {
        let mut bridge = SimBridge::new_skirmish(99, 2, 2);
        let eng_id = (0..bridge.world.units.len())
            .find(|&i| bridge.world.units.owner[i] == 0)
            .map(|i| bridge.world.units.ids[i])
            .unwrap();
        assert_eq!(bridge.select_entity_ids(&[eng_id]), 1);
        for _ in 0..25 {
            bridge.tick();
        }

        // Minimal valid 1x1 PNG header/bytes encoded as base64 (also verify data-URL prefix stripping)
        let fake_png: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4];
        let b64 = rts_proto::encode_base64(fake_png);
        let data_url = format!("data:image/png;base64,{b64}");

        let detailed_json = bridge
            .export_bug_report_with_details_json(
                "  Units got stuck near bridge  ",
                &data_url,
                r#"{"recent_errors":["warn: test"],"viewport":{"w":1280,"h":720}}"#,
            )
            .expect("export_bug_report_with_details_json should succeed");

        let bundle = BugReportBundle::from_json(&detailed_json).expect("valid detailed bundle");
        assert_eq!(bundle.description, "Units got stuck near bridge");
        assert_eq!(
            bundle.decode_screenshot_png_bytes().unwrap().as_deref(),
            Some(fake_png)
        );
        assert_eq!(
            bundle.git_commit,
            option_env!("OA_GIT_COMMIT")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        );
        assert_eq!(bundle.client_meta["recent_errors"][0], "warn: test");
        assert_eq!(bundle.tick, 25);

        // Verify loading detailed bundle works cleanly
        let mut loaded_new = SimBridge::new(1, 16);
        loaded_new
            .load_bug_report_state(&detailed_json)
            .expect("load detailed bundle");
        assert_eq!(loaded_new.world.tick, 25);

        // Strip new optional fields to simulate a legacy pre-#353 `.oabug.json` bundle
        let mut legacy_val: serde_json::Value = serde_json::from_str(&detailed_json).unwrap();
        let obj = legacy_val.as_object_mut().unwrap();
        obj.remove("description");
        obj.remove("screenshot_png_b64");
        obj.remove("git_commit");
        let legacy_json = serde_json::to_string(&legacy_val).unwrap();

        let mut loaded_legacy = SimBridge::new(1, 16);
        loaded_legacy
            .load_bug_report_state(&legacy_json)
            .expect("load legacy bundle without description/screenshot/git_commit");
        assert_eq!(loaded_legacy.world.tick, 25);

        let mut replayed_legacy = SimBridge::new(1, 16);
        let reached = replayed_legacy
            .replay_bug_report_json(&legacy_json)
            .expect("replay legacy bundle cleanly from tick 0");
        assert_eq!(reached, 25);
    }

    #[test]
    fn bridge_new_opcodes_hold_fire_repair_unit_dock_eject_and_weighted_supply() {
        use rts_sim::{
            BuildingKind, UnitKind, BLDG_FLAG_REPAIRING_UNIT, UNIT_FLAG_DOCKED, UNIT_FLAG_HOLD_FIRE,
        };

        let mut bridge = SimBridge::new_skirmish(77, 2, 2);
        bridge.world = World::new_match(MatchConfig::on_proving_ground(2));
        assert_eq!(bridge.player_unit_cap(0), 120);
        assert_eq!(bridge.player_supply_used(0), 1); // 1 starting Engineer

        let inf = bridge
            .world
            .spawn_match_unit(UnitKind::Infantry, 0, 0, 50.0, 200.0, 0.0);
        let tank = bridge
            .world
            .spawn_match_unit(UnitKind::Tank, 0, 0, 56.0, 200.0, 0.0);
        let fac = bridge
            .world
            .spawn_match_building(BuildingKind::Factory, 0, 0, 62.0, 200.0, 1.0);
        assert_eq!(bridge.player_supply_used(0), 1 + 1 + 3);

        // 1. CommandType::HoldFire via ring buffer
        assert_eq!(bridge.select_entity_ids(&[inf]), 1);
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::HoldFire,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 1, // explicit ON
            arg0: 0.0,
            arg1: 0.0,
            arg2: 0.0,
            arg3: 0.0,
        }));
        bridge.tick();
        let ii = bridge.world.units.index_of(inf).unwrap();
        assert_ne!(bridge.world.units.flags[ii] & UNIT_FLAG_HOLD_FIRE, 0);

        // 2. CommandType::RepairAtBuilding + CommandType::EjectDocked via ring buffer
        let ti = bridge.world.units.index_of(tank).unwrap();
        bridge.world.units.hp[ti] = 200.0;
        assert_eq!(bridge.select_entity_ids(&[tank]), 1);
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::RepairAtBuilding,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: fac,
            param0: 0,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 0.0,
            arg3: 0.0,
        }));
        for _ in 0..15 {
            bridge.tick();
        }
        let ti2 = bridge.world.units.index_of(tank).unwrap();
        let fi2 = bridge.world.buildings.index_of(fac).unwrap();
        assert_ne!(bridge.world.units.flags[ti2] & UNIT_FLAG_DOCKED, 0);
        assert_ne!(
            bridge.world.buildings.flags[fi2] & BLDG_FLAG_REPAIRING_UNIT,
            0
        );

        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::EjectDocked,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: fac,
            param0: 0,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 0.0,
            arg3: 0.0,
        }));
        bridge.tick();
        let ti3 = bridge.world.units.index_of(tank).unwrap();
        assert_eq!(bridge.world.units.flags[ti3] & UNIT_FLAG_DOCKED, 0);
    }

    #[test]
    fn wave28_09_selected_order_chains_json_exports_multi_hop_and_entity_targets() {
        use rts_sim::{BuildingKind, UnitKind};

        let mut bridge = SimBridge::new_skirmish(88, 2, 2);
        let inf = bridge
            .world
            .spawn_match_unit(UnitKind::Infantry, 0, 0, 50.0, 200.0, 0.0);
        let tank = bridge
            .world
            .spawn_match_unit(UnitKind::Tank, 0, 0, 56.0, 200.0, 0.0);
        let fac = bridge
            .world
            .spawn_match_building(BuildingKind::Factory, 0, 0, 68.0, 198.0, 1.0);
        let enemy_bldg =
            bridge
                .world
                .spawn_match_building(BuildingKind::Barracks, 1, 1, 90.0, 196.0, 1.0);
        let tank_idx = bridge.world.units.index_of(tank).unwrap();
        bridge.world.units.hp[tank_idx] = 250.0;

        assert_eq!(bridge.select_entity_ids(&[inf, tank]), 2);

        // Queue multi-hop Shift+RMB orders: Move -> Shift+Move -> Shift+AttackEntity
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::Move,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 0,
            arg0: 62.0,
            arg1: 194.0,
            arg2: 0.0,
            arg3: 0.0,
        }));
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::Move,
            player_id: 0,
            team_id: 0,
            flags: rts_sim::abi::CMD_FLAG_SHIFT_QUEUE,
            target_entity_id: 0,
            param0: 0,
            arg0: 76.0,
            arg1: 190.0,
            arg2: 0.0,
            arg3: 0.0,
        }));
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::AttackEntity,
            player_id: 0,
            team_id: 0,
            flags: rts_sim::abi::CMD_FLAG_SHIFT_QUEUE,
            target_entity_id: enemy_bldg,
            param0: 0,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 0.0,
            arg3: 0.0,
        }));
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::RepairAtBuilding,
            player_id: 0,
            team_id: 0,
            flags: rts_sim::abi::CMD_FLAG_SHIFT_QUEUE,
            target_entity_id: fac,
            param0: 0,
            arg0: 0.0,
            arg1: 0.0,
            arg2: 0.0,
            arg3: 0.0,
        }));
        bridge.tick();

        let json_str = bridge.selected_order_chains_json();
        let parsed: serde_json::Value =
            serde_json::from_str(&json_str).expect("selected_order_chains_json must be valid JSON");
        let arr = parsed.as_array().expect("top-level JSON array");
        assert_eq!(
            arr.len(),
            2,
            "both selected units with queued orders must appear"
        );

        let tank_chain = arr
            .iter()
            .find(|e| e["unit_id"].as_u64() == Some(tank as u64))
            .expect("tank chain present");
        let wps = tank_chain["waypoints"].as_array().unwrap();
        assert_eq!(
            wps.len(),
            4,
            "tank should have Move -> Move -> Attack -> RepairAtBuilding"
        );
        assert_eq!(wps[0]["kind"], "move");
        assert_eq!(wps[1]["kind"], "move");
        assert_eq!(wps[2]["kind"], "attack");
        assert!((wps[2]["x"].as_f64().unwrap() - 90.0).abs() < 1e-3);
        assert!((wps[2]["z"].as_f64().unwrap() - 196.0).abs() < 1e-3);
        assert_eq!(wps[3]["kind"], "repair_at_building");
        assert!((wps[3]["x"].as_f64().unwrap() - 68.0).abs() < 1e-3);
        assert!((wps[3]["z"].as_f64().unwrap() - 198.0).abs() < 1e-3);
    }

    #[test]
    fn wave28_22_skirmish_auto_selects_starting_engineer_at_tick_0() {
        use rts_sim::abi::UNIT_ENTITY_ID;
        use rts_sim::UnitKind;

        let check_selected = |bridge: &SimBridge, label: &str| {
            let eng0_idx = (0..bridge.world.units.len())
                .find(|&i| {
                    bridge.world.units.owner[i] == 0
                        && bridge.world.units.kind[i] == UnitKind::Engineer as u8
                })
                .expect("Player 0 starting Engineer");
            let eng0_id = bridge.world.units.ids[eng0_idx];
            assert_ne!(
                bridge.world.units.flags[eng0_idx] & UNIT_FLAG_SELECTED,
                0,
                "{label}: Player 0 starting Engineer must be selected in world state at tick 0"
            );
            let front = bridge.snapshots.front();
            let count = front.header[HDR_UNIT_COUNT] as usize;
            let mut found_selected = false;
            for k in 0..count {
                let base = k * UNIT_STRIDE_WORDS;
                if front.units[base + UNIT_ENTITY_ID] == eng0_id {
                    assert_ne!(
                        front.units[base + UNIT_FLAGS] & UNIT_FLAG_SELECTED,
                        0,
                        "{label}: starting Engineer must be selected in tick-0 snapshot"
                    );
                    found_selected = true;
                }
            }
            assert!(
                found_selected,
                "{label}: starting Engineer must appear in tick-0 snapshot"
            );
        };

        let mut b1 = SimBridge::new_skirmish(42, 2, 2);
        check_selected(&b1, "new_skirmish");

        let b2 = SimBridge::new_skirmish_with_bots(43, 2, 2, r#"["opus_med"]"#);
        check_selected(&b2, "new_skirmish_with_bots");

        b1.start_skirmish(44, 2, 2);
        check_selected(&b1, "start_skirmish");

        b1.start_skirmish_with_bots(45, 4, 2, r#"["sonnet_high"]"#);
        check_selected(&b1, "start_skirmish_with_bots");
    }

    #[test]
    fn multiplayer_map_init_matches_server_4team_terrain_and_features_exactly() {
        use rts_sim::abi::{HDR_MAP_HEIGHT, HDR_MAP_WIDTH};

        // Start from default 2-team skirmish boot (seed 1337, 2 teams), then switch to
        // an 8v8v8v8 4-team multiplayer match (seed 346977, 256x256, team_count=4) from #406.
        let mut bridge = SimBridge::new_skirmish(1337, 2, 2);
        bridge.init_multiplayer_map(346_977.0, 256, 256, 4, None, None);

        let server_world = World::new_match(MatchConfig::symmetric(346_977, 32, 4));
        let wrong_2team = World::new_match(MatchConfig::symmetric(346_977, 32, 2));

        assert_eq!(bridge.world.team_count, 4);
        assert!(
            bridge.is_paused(),
            "multiplayer map bridge should pause local sim stepping"
        );
        assert!(
            bridge.bots.bots.is_empty(),
            "multiplayer map bridge must disable offline AI bots"
        );
        assert_eq!(bridge.world.terrain.width, 256);
        assert_eq!(bridge.world.terrain.height, 256);
        assert_eq!(bridge.snapshots.front().header[HDR_MAP_WIDTH], 256);
        assert_eq!(bridge.snapshots.front().header[HDR_MAP_HEIGHT], 256);

        // Terrain heights, cells, river_sdf, and MapFeatures must match rts-server bit-for-bit!
        assert_eq!(bridge.world.terrain.heights, server_world.terrain.heights);
        assert_eq!(bridge.world.terrain.cells, server_world.terrain.cells);
        assert_eq!(
            bridge.world.terrain.river_sdf,
            server_world.terrain.river_sdf
        );
        assert_eq!(
            bridge.map_features_json(),
            server_world.map_features.to_json().unwrap()
        );

        // Sanity check: 4-team map is genuinely distinct from 2-team map on the same seed
        assert_ne!(bridge.world.terrain.heights, wrong_2team.terrain.heights);

        // Also verify static constructor `new_multiplayer_map` produces identical terrain
        let direct = SimBridge::new_multiplayer_map(346_977.0, 256, 256, 4, None, None);
        assert_eq!(direct.world.terrain.heights, server_world.terrain.heights);
        assert_eq!(
            direct.world.terrain.river_sdf,
            server_world.terrain.river_sdf
        );
        assert_eq!(direct.map_features_json(), bridge.map_features_json());

        // An authored map must arrive by its ID alone
        let mut config = MatchConfig::symmetric(9, 6, 3);
        config.map = MapId::AlpineVillage;
        let alpine = World::new_match(config);
        bridge.init_multiplayer_map(9.0, 256, 256, 3, Some("alpine_village".to_string()), None);
        assert_eq!(world_map(&bridge.world), MapId::AlpineVillage);
        assert_eq!(bridge.world.terrain.heights, alpine.terrain.heights);
        assert_eq!(bridge.world.terrain.cells, alpine.terrain.cells);
        assert_eq!(
            bridge.map_features_json(),
            alpine.map_features.to_json().unwrap()
        );

        // Sanity check: map_buildings_json() exposes all neutral map buildings even before any are scouted.
        let map_buildings: Vec<serde_json::Value> =
            serde_json::from_str(&bridge.map_buildings_json()).expect("valid map_buildings JSON");
        assert_eq!(
            map_buildings.len(),
            alpine
                .map_metadata
                .as_ref()
                .unwrap()
                .civilian_buildings
                .len()
        );
        assert!(!map_buildings.is_empty());

        // Local tick() stays paused at tick 0
        bridge.tick();
        assert_eq!(bridge.world.tick, 0);
    }

    #[test]
    fn placement_uses_the_known_buildings_if_there_are_any() {
        let mut bridge = SimBridge::new_skirmish(42, 2, 2);
        for iz in 105..=145_u32 {
            for ix in 105..=145_u32 {
                let terrain = &mut bridge.world.terrain;
                terrain.set_cell(ix, iz, rts_sim::TerrainCell::Open, 1.0);
                let idx = terrain.index(ix, iz);
                terrain.river_sdf[idx] = 50.0;
            }
        }
        bridge.world.buildings = rts_sim::BuildingStore::with_capacity(8);
        let barracks = BuildingKind::Barracks as u8;
        let ask = |bridge: &SimBridge, gx: i32, team: u8, known: Option<&[f32]>| {
            bridge.placement_problem(gx, 120, barracks, team, known.map(<[f32]>::to_vec))
        };

        assert_eq!(ask(&bridge, 120, 0, None), None);
        assert!(bridge.placement_problem(120, 120, 99, 0, None).is_some());

        // The same building, once in the simulation and once only known.
        let known = [barracks as f32, 0.0, 120.0, 120.0, 4.0, 4.0];
        let from_known: Vec<_> = (115..=135)
            .flat_map(|gx| [(gx, 0), (gx, 1)])
            .map(|(gx, team)| ask(&bridge, gx, team, Some(&known)))
            .collect();
        bridge
            .world
            .spawn_match_building(BuildingKind::Barracks, 0, 0, 120.0, 120.0, 1.0);
        let from_world: Vec<_> = (115..=135)
            .flat_map(|gx| [(gx, 0), (gx, 1)])
            .map(|(gx, team)| ask(&bridge, gx, team, None))
            .collect();
        assert_eq!(from_known, from_world);
        assert!(from_world.contains(&None));
        assert!(ask(&bridge, 129, 0, None).unwrap().contains("6-tile"));

        // Without buildings that the player knows about, the site is free.
        assert_eq!(ask(&bridge, 120, 0, Some(&[])), None);
    }

    #[test]
    fn wasm_sized_skirmish_all_four_map_tiers_and_suppressed_flag_abi() {
        use rts_sim::abi::{
            HDR_MAP_HEIGHT, HDR_MAP_WIDTH, HDR_UNIT_COUNT, UNIT_ENTITY_ID, UNIT_FLAGS,
            UNIT_STRIDE_WORDS,
        };
        use rts_sim::{BuildingKind, UNIT_FLAG_SUPPRESSED};

        let tiers = [(192u16, 4usize), (256, 6), (320, 8), (384, 10)];
        let mut bridge =
            SimBridge::new_skirmish_with_bots_sized(42, 2, 2, 192, 192, r#"["sonnet_high"]"#, None);

        for (dim, expected_derricks) in tiers {
            bridge.start_skirmish_with_bots_sized(42, 4, 2, dim, dim, r#"["opus_med"]"#, None);
            let front = bridge.snapshots.front();
            assert_eq!(front.header[HDR_MAP_WIDTH], dim as u32);
            assert_eq!(front.header[HDR_MAP_HEIGHT], dim as u32);
            assert_eq!(bridge.river_sdf_len(), (dim as u32) * (dim as u32));
            let derricks = (0..bridge.world.buildings.len())
                .filter(|&bi| bridge.world.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
                .count();
            assert_eq!(derricks, expected_derricks);
            bridge.step_ticks(5);
            assert_eq!(bridge.world.tick, 5);
        }

        // Verify UNIT_FLAG_SUPPRESSED (0x0001_0000) propagates into WASM RenderSnapshotBuffer
        let uid0 = bridge.world.units.ids[0];
        bridge.world.units.suppression[0] = 0.80;
        bridge.world.units.suppression_hold_sec[0] = 1.0;
        bridge.world.units.flags[0] |= UNIT_FLAG_SUPPRESSED;
        bridge.step_ticks(1);
        let front = bridge.snapshots.front();
        let count = front.header[HDR_UNIT_COUNT] as usize;
        let mut found = false;
        for k in 0..count {
            let base = k * UNIT_STRIDE_WORDS;
            if front.units[base + UNIT_ENTITY_ID] == uid0 {
                assert_ne!(front.units[base + UNIT_FLAGS] & UNIT_FLAG_SUPPRESSED, 0);
                found = true;
            }
        }
        assert!(
            found,
            "Suppressed unit must appear in WASM snapshot with UNIT_FLAG_SUPPRESSED"
        );
    }

    #[test]
    fn wasm_artillery_call_ring_command_hud_words_and_flare_abi() {
        use rts_sim::abi::{
            FX_END_X, FX_END_Y, FX_END_Z, FX_EVENT_STRIDE_WORDS, FX_KIND_ARTILLERY_FLARE,
            FX_META_PACKED, FX_SCALE_OR_AGE, HDR_PROJECTILE_COUNT, HUD_ARTILLERY_COOLDOWN_SEC,
            HUD_ARTILLERY_COST, HUD_CREDITS, HUD_FX_EVENT_COUNT, HUD_SMOKE_CLOUD_COUNT,
            HUD_SMOKE_COOLDOWN_SEC, PLAYER_HUD_WORDS, PROJECTILE_STRIDE_WORDS, PROJ_META_PACKED,
        };
        use rts_sim::ProjectileKind;

        let mut bridge = SimBridge::new_skirmish(42, 2, 2);
        bridge.world.players[0].credits = 3500.0;
        let tx = bridge.world.units.pos_x[0];
        let tz = bridge.world.units.pos_z[0];

        // Push CommandType::ArtilleryCall (opcode 28) via lock-free SPSC command ring
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::ArtilleryCall,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 0,
            arg0: tx,
            arg1: tz,
            arg2: 0.0,
            arg3: 0.0,
        }));
        bridge.tick();

        let front = bridge.snapshots.front();
        assert_eq!(front.hud.len(), PLAYER_HUD_WORDS);
        assert_eq!(PLAYER_HUD_WORDS, 20);
        assert!(f32::from_bits(front.hud[HUD_CREDITS]) < 3500.0 - defaults().artillery.cost + 10.0);
        let cd = f32::from_bits(front.hud[HUD_ARTILLERY_COOLDOWN_SEC]);
        let expected_cd = defaults().artillery.cooldown - SIM_TICK_DT;
        assert!(
            (cd - expected_cd).abs() < 0.1,
            "HUD[16] artillery_cooldown_sec expected ~{expected_cd:.2}, got {cd}"
        );
        assert_eq!(
            front.hud[HUD_ARTILLERY_COST],
            defaults().artillery.cost as u32
        );
        assert!((f32::from_bits(front.hud[HUD_SMOKE_COOLDOWN_SEC]) - 0.0).abs() < 1e-6);
        assert_eq!(front.hud[HUD_SMOKE_CLOUD_COUNT], 0);

        let fx_n = front.hud[HUD_FX_EVENT_COUNT] as usize;
        let mut saw_flare = false;
        for k in 0..fx_n {
            let base = k * FX_EVENT_STRIDE_WORDS;
            let meta = front.fx_events[base + FX_META_PACKED];
            if (meta & 0xFF) as u8 == FX_KIND_ARTILLERY_FLARE {
                saw_flare = true;
                assert_eq!(
                    ((meta >> 8) & 0xFF) as u8,
                    0,
                    "Artillery flare sub_kind must be 0"
                );
                assert!(
                    (f32::from_bits(front.fx_events[base + FX_END_X])
                        - defaults().artillery.scatter_visible)
                        .abs()
                        < 1e-3
                );
                assert!(
                    (f32::from_bits(front.fx_events[base + FX_END_Y]) - defaults().artillery.delay)
                        .abs()
                        < 1e-3
                );
                assert!((f32::from_bits(front.fx_events[base + FX_END_Z]) - 1.0).abs() < 1e-3);
                assert!(
                    (f32::from_bits(front.fx_events[base + FX_SCALE_OR_AGE])
                        - defaults().artillery.delay)
                        .abs()
                        < 1e-3
                );
            }
        }
        assert!(
            saw_flare,
            "ArtilleryCall via WASM ring must emit FX_KIND_ARTILLERY_FLARE (7)"
        );

        // Step past 14.25s pre-spawn delay (285 ticks) and confirm ProjectileKind::ArtilleryShell (5) spawns in snapshot!
        let mut saw_artillery_proj = false;
        for _ in 0..305 {
            bridge.tick();
            let f = bridge.snapshots.front();
            let pn = f.header[HDR_PROJECTILE_COUNT] as usize;
            for p in 0..pn {
                let pkind =
                    (f.projectiles[p * PROJECTILE_STRIDE_WORDS + PROJ_META_PACKED] & 0xFF) as u8;
                if pkind == ProjectileKind::ArtilleryShell as u8 {
                    saw_artillery_proj = true;
                }
            }
        }
        assert!(
            saw_artillery_proj,
            "Descending ProjectileKind::ArtilleryShell (5) must appear in WASM projectile buffer"
        );
    }

    #[test]
    fn wasm_smoke_call_ring_command_hud_words_flare_and_live_smoke_cloud_buffer() {
        use rts_sim::abi::{
            FX_END_X, FX_END_Y, FX_END_Z, FX_EVENT_STRIDE_WORDS, FX_KIND_ARTILLERY_FLARE,
            FX_KIND_IMPACT_EXPLOSION, FX_META_PACKED, FX_SCALE_OR_AGE, HDR_PROJECTILE_COUNT,
            HUD_CREDITS, HUD_FX_EVENT_COUNT, HUD_SMOKE_CLOUD_COUNT, HUD_SMOKE_COOLDOWN_SEC,
            PROJECTILE_STRIDE_WORDS, PROJ_META_PACKED, SMOKE_CLOUD_STRIDE_WORDS, SMOKE_POS_X,
            SMOKE_POS_Z, SMOKE_RADIUS, SMOKE_REMAINING_SEC,
        };
        use rts_sim::ProjectileKind;

        let mut bridge = SimBridge::new_skirmish(42, 2, 2);
        bridge.world.players[0].credits = 2000.0;
        let tx = bridge.world.units.pos_x[0];
        let tz = bridge.world.units.pos_z[0];

        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::SmokeCall,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 0,
            arg0: tx,
            arg1: tz,
            arg2: 0.0,
            arg3: 0.0,
        }));
        bridge.tick();

        let front = bridge.snapshots.front();
        assert!(f32::from_bits(front.hud[HUD_CREDITS]) < 2000.0 - defaults().smoke.cost + 10.0);
        let cd = f32::from_bits(front.hud[HUD_SMOKE_COOLDOWN_SEC]);
        let expected_cd = defaults().smoke.cooldown - SIM_TICK_DT;
        assert!(
            (cd - expected_cd).abs() < 0.1,
            "HUD[18] smoke_cooldown_sec expected ~{expected_cd:.2}, got {cd}"
        );
        assert_eq!(front.hud[HUD_SMOKE_CLOUD_COUNT], 0);

        let fx_n = front.hud[HUD_FX_EVENT_COUNT] as usize;
        let mut saw_smoke_flare = false;
        for k in 0..fx_n {
            let base = k * FX_EVENT_STRIDE_WORDS;
            let meta = front.fx_events[base + FX_META_PACKED];
            if (meta & 0xFF) as u8 == FX_KIND_ARTILLERY_FLARE {
                saw_smoke_flare = true;
                assert_eq!(
                    ((meta >> 8) & 0xFF) as u8,
                    1,
                    "Smoke flare sub_kind must be 1"
                );
                assert!(
                    (f32::from_bits(front.fx_events[base + FX_END_X])
                        - defaults().smoke.scatter_visible)
                        .abs()
                        < 1e-3
                );
                assert!(
                    (f32::from_bits(front.fx_events[base + FX_END_Y]) - defaults().smoke.delay)
                        .abs()
                        < 1e-3
                );
                assert!((f32::from_bits(front.fx_events[base + FX_END_Z]) - 1.0).abs() < 1e-3);
                assert!(
                    (f32::from_bits(front.fx_events[base + FX_SCALE_OR_AGE])
                        - defaults().smoke.delay)
                        .abs()
                        < 1e-3
                );
            }
        }
        assert!(
            saw_smoke_flare,
            "SmokeCall via WASM ring must emit FX_KIND_ARTILLERY_FLARE with sub_kind=1"
        );

        // Step across 6.0s first impact + 3 more shells every 0.5s (total 160 ticks)
        // The shells may land where the team sees nothing, which would hide their impacts
        bridge.world.fow.reveal_to(Some(0));
        let mut saw_smoke_proj = false;
        let mut saw_smoke_impact = false;
        for _ in 0..160 {
            bridge.tick();
            let f = bridge.snapshots.front();
            let pn = f.header[HDR_PROJECTILE_COUNT] as usize;
            for p in 0..pn {
                let pkind =
                    (f.projectiles[p * PROJECTILE_STRIDE_WORDS + PROJ_META_PACKED] & 0xFF) as u8;
                if pkind == ProjectileKind::SmokeShell as u8 {
                    saw_smoke_proj = true;
                }
            }
            let fn_cnt = f.hud[HUD_FX_EVENT_COUNT] as usize;
            for k in 0..fn_cnt {
                let base = k * FX_EVENT_STRIDE_WORDS;
                let meta = f.fx_events[base + FX_META_PACKED];
                if (meta & 0xFF) as u8 == FX_KIND_IMPACT_EXPLOSION
                    && ((meta >> 8) & 0xFF) as u8 == ProjectileKind::SmokeShell as u8
                {
                    saw_smoke_impact = true;
                    assert!(
                        (f32::from_bits(f.fx_events[base + FX_END_X])
                            - defaults().smoke.cloud_radius)
                            .abs()
                            < 1e-3
                    );
                }
            }
        }
        assert!(
            saw_smoke_proj,
            "Descending ProjectileKind::SmokeShell (6) must appear in WASM snapshot"
        );
        assert!(
            saw_smoke_impact,
            "SmokeShell impact must emit ImpactExplosion with sub_kind=6"
        );

        let f = bridge.snapshots.front();
        assert_eq!(f.hud[HUD_SMOKE_CLOUD_COUNT], defaults().smoke.shells as u32);
        for c in 0..(defaults().smoke.shells as usize) {
            let base = c * SMOKE_CLOUD_STRIDE_WORDS;
            let cx = f32::from_bits(f.smoke_clouds[base + SMOKE_POS_X]);
            let cz = f32::from_bits(f.smoke_clouds[base + SMOKE_POS_Z]);
            let r = f32::from_bits(f.smoke_clouds[base + SMOKE_RADIUS]);
            let rem = f32::from_bits(f.smoke_clouds[base + SMOKE_REMAINING_SEC]);
            assert!(cx.is_finite() && cz.is_finite());
            assert!((r - defaults().smoke.cloud_radius).abs() < 1e-3);
            assert!(rem > 0.0 && rem <= defaults().smoke.cloud_time);
        }
    }

    #[test]
    fn wasm_configured_skirmish_difficulty_incomes_default_bot_and_map_ping_fx() {
        use rts_sim::abi::{
            FX_EVENT_STRIDE_WORDS, FX_KIND_MAP_PING, FX_META_PACKED, FX_POS_X, FX_POS_Z,
            HUD_FX_EVENT_COUNT,
        };
        use rts_sim::MapPingKind;

        for (diff, expected_ai_income) in [(0u8, 7.0_f32), (1, 10.0), (2, 13.0), (3, 16.0)] {
            let mut bridge = SimBridge::new_skirmish_with_bots_configured(
                77, 2, 2, 256, 256, "[]", diff, None, None,
            );
            assert!(
                (bridge.player_income_per_sec(0) - 10.0).abs() < 1e-4,
                "Human player 0 must stay at 10.0 cr/s across all difficulties"
            );
            assert!(
                (bridge.player_income_per_sec(1) - expected_ai_income).abs() < 1e-4,
                "AI player 1 at diff={diff} expected {expected_ai_income}, got {}",
                bridge.player_income_per_sec(1)
            );
            // Empty bot_profiles_json means the default bot
            let active: serde_json::Value =
                serde_json::from_str(&bridge.active_bot_profiles_json()).unwrap();
            assert_eq!(active[0]["profile_id"], BotProfile::default().id());

            // Also verify start_skirmish_with_bots_configured mutates in-place cleanly
            bridge.start_skirmish_with_bots_configured(
                78,
                2,
                2,
                256,
                256,
                r#"["opus_med"]"#,
                3,
                None,
                None,
            );
            assert!((bridge.player_income_per_sec(0) - 10.0).abs() < 1e-4);
            assert!((bridge.player_income_per_sec(1) - 16.0).abs() < 1e-4);
        }

        // Verify CommandType::MapPing = 30 emits FX_KIND_MAP_PING = 8 strictly for Team 0 (never Team 1!)
        let mut bridge = SimBridge::new_skirmish_with_bots_configured(
            99,
            2,
            2,
            256,
            256,
            r#"["neon_high"]"#,
            1,
            None,
            None,
        );
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::MapPing,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: MapPingKind::Defend as u32,
            arg0: 112.0,
            arg1: 144.0,
            arg2: 0.0,
            arg3: 0.0,
        }));
        assert!(bridge.command_ring.push(&SimCommand {
            cmd_type: CommandType::MapPing,
            player_id: 1,
            team_id: 1,
            flags: 0,
            target_entity_id: 0,
            param0: MapPingKind::Attack as u32,
            arg0: 200.0,
            arg1: 200.0,
            arg2: 0.0,
            arg3: 0.0,
        }));
        bridge.tick();

        let front = bridge.snapshots.front();
        let fx_cnt = front.hud[HUD_FX_EVENT_COUNT] as usize;
        let mut saw_own_ping = false;
        for k in 0..fx_cnt {
            let base = k * FX_EVENT_STRIDE_WORDS;
            let meta = front.fx_events[base + FX_META_PACKED];
            if (meta & 0xFF) as u8 == FX_KIND_MAP_PING {
                let kind = ((meta >> 8) & 0xFF) as u8;
                let team = ((meta >> 16) & 0xFF) as u8;
                let pid = ((meta >> 24) & 0xFF) as u8;
                assert_eq!(
                    team, 0,
                    "Enemy Team 1 map ping must NEVER appear in Team 0 WASM snapshot"
                );
                if pid == 0 && kind == MapPingKind::Defend as u8 {
                    let px = f32::from_bits(front.fx_events[base + FX_POS_X]);
                    let pz = f32::from_bits(front.fx_events[base + FX_POS_Z]);
                    assert!((px - 112.0).abs() < 0.1 && (pz - 144.0).abs() < 0.1);
                    saw_own_ping = true;
                }
            }
        }
        assert!(
            saw_own_ping,
            "CommandType::MapPing (30) must publish FX_KIND_MAP_PING (8)"
        );
    }

    #[test]
    fn bug_report_replay_uses_the_recorded_difficulty() {
        let mut bridge =
            SimBridge::new_skirmish_with_bots_configured(9, 2, 2, 192, 192, "[]", 3, None, None);
        bridge.step_ticks(400);
        let json = bridge.export_bug_report_json("{}").unwrap();
        let mut replayed = SimBridge::new(1, 16);
        replayed.replay_bug_report_json(&json).unwrap();
        assert_eq!(replayed.world.tick, bridge.world.tick);
        assert_eq!(replayed.recording.initial_setup.ai_difficulty, 3);
        assert_eq!(
            replayed.world.to_checkpoint_bytes().unwrap(),
            bridge.world.to_checkpoint_bytes().unwrap()
        );
    }

    #[test]
    fn bug_report_replay_repeats_cheats() {
        let mut bridge =
            SimBridge::new_skirmish_with_bots_configured(9, 2, 2, 192, 192, "[]", 1, None, None);
        assert!(!bridge.world.cheats_allowed);
        bridge.allow_cheats();
        bridge.step_ticks(20);
        bridge.run_console_command("credits 5000").unwrap();
        bridge
            .run_console_command("set economy.passive_income 40")
            .unwrap();
        bridge.step_ticks(100);
        bridge.run_console_command("fow visible").unwrap();
        bridge
            .run_console_command("import [units.engineer]\nspeed = 9\nmax_hp = 500")
            .unwrap();
        bridge.run_console_command("list").unwrap();
        bridge.step_ticks(80);
        bridge.run_console_command("credits 7").unwrap();
        assert_eq!(bridge.recording.cheats.len(), 5);

        let json = bridge.export_bug_report_json("{}").unwrap();
        let mut replayed = SimBridge::new(1, 16);
        replayed.replay_bug_report_json(&json).unwrap();
        let mut loaded = SimBridge::new(1, 16);
        loaded.load_bug_report_state(&json).unwrap();
        assert_eq!(replayed.world.state_digest(), bridge.world.state_digest());
        for other in [&replayed, &loaded] {
            assert_eq!(other.world.vars, bridge.world.vars);
            assert!(other.world.cheats_allowed);
            assert_eq!(
                other.world.fow.state_at(0, 1.0, 1.0),
                rts_sim::FowState::Visible
            );
        }
        replayed.start_skirmish(5, 2, 2);
        assert_eq!(&replayed.world.vars, defaults());
        assert!(!replayed.world.cheats_allowed);
    }

    #[test]
    fn loading_a_world_discards_commands_queued_for_the_old_one() {
        let loads: [fn(&mut SimBridge); 4] = [
            |b| b.load_scenario("opening_build").unwrap(),
            |b| b.load_checkpoint(&b.save_checkpoint().unwrap()).unwrap(),
            |b| b.start_skirmish(5, 2, 2),
            |b| b.start_skirmish_with_bots(5, 2, 2, "[]"),
        ];
        for load in loads {
            let mut bridge = SimBridge::new_skirmish(4, 2, 2);
            let mut words = [0; rts_sim::abi::COMMAND_STRIDE_WORDS];
            words[0] = CommandType::SetSimPaused as u32;
            assert!(bridge.command_ring.push(&SimCommand::decode_words(words)));
            load(&mut bridge);
            assert!(bridge.command_ring.pop().is_none());
        }
    }
}
