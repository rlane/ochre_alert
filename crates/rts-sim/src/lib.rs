//! Shared platform-independent multi-core RTS simulation (`rts-sim`) for **Ochre Alert**.
//!
//! Powers both the native authoritative server (`rts-server`), AI bots (`rts-ai`),
//! 32-player soak tests (`rts-soak`), and browser WebAssembly runtime (`rts-wasm`).

pub mod abi;
pub mod battle;
mod bits;
pub mod checkpoint;
pub mod civilian;
pub mod combat;
pub mod console;
pub mod digest;
mod farm_roads;
pub mod formation;
pub mod fow;
pub mod map_check;
pub mod map_features;
pub mod map_layout;
pub mod mapgen;
pub mod pathfind;
mod placement_rule;
mod proving_ground;
pub mod scenarios;
pub mod sim;
pub mod soa;
pub mod spatial;
pub mod spotting;
pub mod terrain;
pub mod types;
pub mod vars;
pub mod view;

pub use abi::{
    CommandRingBuffer, CommandType, DoubleBufferedSnapshots, RenderSnapshotBuffer, SimCommand,
    ABI_VERSION, FX_KIND_ARTILLERY_FLARE, FX_KIND_BAZOOKA_LASER, FX_KIND_BUILDING_COLLAPSE,
    FX_KIND_CREDIT_POPUP, FX_KIND_IMPACT_EXPLOSION, FX_KIND_MAP_PING, FX_KIND_NOISE,
    FX_KIND_ORDNANCE_LAUNCH, FX_KIND_SHOT_TRACER, FX_KIND_TACTICAL_ALERT, FX_KIND_UNIT_DEATH,
    HUD_ARTILLERY_COOLDOWN_SEC, HUD_ARTILLERY_COST, HUD_SMOKE_CLOUD_COUNT, HUD_SMOKE_COOLDOWN_SEC,
    MAX_SMOKE_CLOUDS, PLAYER_HUD_WORDS, SMOKE_CLOUD_STRIDE_WORDS, SMOKE_POS_X, SMOKE_POS_Z,
    SMOKE_RADIUS, SMOKE_REMAINING_SEC,
};
pub use battle::DEFAULT_BATTLE_UNITS;
pub use checkpoint::{
    compress_envelope_fast, decompress_envelope, WorldCheckpoint, CHECKPOINT_MAGIC,
    CHECKPOINT_VERSION,
};
pub use console::ConsoleReply;
pub use fow::FowSystem;
pub use map_features::{
    BiomeKind, BridgeSpan, CliffRidge, CrosswalkMarker, FordSpan, ForestSpecies, JunctionArm,
    MapFeatures, MapTier, RiverPoint, RiverSpline, RoadJunction, RoadKind, RoadPolyline,
    UrbanPlaza, WaterBody, BRIDGE_DECK_HEIGHT, SCREEN_0_DEG, SCREEN_90_DEG,
};
pub use pathfind::{FlowFieldCache, NavLayer};
pub use placement_rule::{placement_problem, PlacementProblem, Site};
pub use scenarios::SCENARIO_NAMES;
pub use sim::{PathingTelemetry, World};
pub use soa::{BuildingStore, ProjectileSpawn, ProjectileStore, ScrapStore, UnitSpawn, UnitStore};
pub use spatial::SpatialHash;
pub use spotting::{SpotDemand, SpotReport, SpotTrack, SpottingSystem};
pub use terrain::{
    CivilianPlacement, MapMetadata, SpawnRegion, TerrainGrid, BUILDING_FOREST_CLEARANCE_TILES,
    SAME_TEAM_BUILDING_KEEPOUT_TILES,
};
pub use types::{
    ai_income_multiplier_for_difficulty, clamp_team_count, engineer_building_repair_mult,
    is_pos_in_smoke, nearest_map_size, ActiveMapPing, ArtilleryFlareEvent, BazookaLaserFxEvent,
    BuildingKind, CreditPopupEvent, FireBallisticEvent, FowState, ImpactEvent, KillCause, MapBiome,
    MapId, MapPingFxEvent, MapPingKind, MatchConfig, MatchStatus, MechanicsCounters, Noise,
    PendingArtilleryStrike, PlayerCommand, PlayerSlotConfig, PlayerState, ProductionQueue,
    ProjectileKind, ShotFxEvent, SmokeCloud, TacticalAlertEvent, TerrainCell, UnitDeathEvent,
    UnitKind, UnitOrder, WorldFxQueue, ALERT_KIND_BUILDING_UNDER_ATTACK,
    ALERT_KIND_DERRICK_CAPTURED, ALERT_KIND_ENGINEER_RESPAWNED, ALERT_KIND_UNIT_UNDER_ATTACK,
    ARTILLERY_FLIGHT_SEC, BLDG_FLAG_CAPTURING, BLDG_FLAG_REPAIRING_UNIT,
    CREDIT_SOURCE_DERRICK_BOUNTY, CREDIT_SOURCE_SCRAP, DEFAULT_MAP_HEIGHT, DEFAULT_MAP_WIDTH,
    HELI_HOVER_ALTITUDE, KILL_CAUSES, MAP_PING_DURATION_TICKS, MAP_PING_MAX_PER_TEAM,
    MAP_PING_RATE_LIMIT_TICKS, MAP_SIZES, MAP_SIZE_HUGE, MAP_SIZE_LARGE, MAP_SIZE_MEDIUM,
    MAP_SIZE_SMALL, MAP_TEAM_COUNTS, MAX_PLAYERS, MAX_TEAMS, NEUTRAL_ID, PARALLEL_ENABLED,
    SIM_TICK_DT, SIM_TICK_HZ, STARTING_CREDITS, UNIT_FLAG_BAZOOKA_MODE, UNIT_FLAG_DOCKED,
    UNIT_FLAG_HOLD_FIRE, UNIT_FLAG_LOF_BLOCKED, UNIT_FLAG_SUPPRESSED,
};
pub use vars::{defaults, DefaultStats, GameVars};

#[cfg(test)]
mod tests;
