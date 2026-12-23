//! Shared platform-independent multi-core RTS simulation (`rts-sim`) for **Ochre Alert**.
//!
//! Powers both the native authoritative server (`rts-server`), AI bots (`rts-ai`),
//! 32-player soak tests (`rts-soak`), and browser WebAssembly runtime (`rts-wasm`).

pub mod abi;
pub mod battle;
mod bits;
pub mod checkpoint;
pub mod combat;
pub mod digest;
pub mod formation;
pub mod fow;
pub mod map_check;
pub mod map_features;
pub mod map_layout;
pub mod mapgen;
pub mod pathfind;
mod placement_rule;
pub mod scenarios;
pub mod sim;
pub mod soa;
pub mod spatial;
pub mod terrain;
pub mod types;
pub mod view;
pub mod wall_pathing;

pub use abi::{
    CommandRingBuffer, CommandType, DoubleBufferedSnapshots, RenderSnapshotBuffer, SimCommand,
    ABI_VERSION, FX_KIND_ARTILLERY_FLARE, FX_KIND_BUILDING_COLLAPSE, FX_KIND_CREDIT_POPUP,
    FX_KIND_IMPACT_EXPLOSION, FX_KIND_MAP_PING, FX_KIND_ORDNANCE_LAUNCH, FX_KIND_SHOT_TRACER,
    FX_KIND_TACTICAL_ALERT, FX_KIND_UNIT_DEATH, HUD_ARTILLERY_COOLDOWN_SEC, HUD_ARTILLERY_COST,
    HUD_SMOKE_CLOUD_COUNT, HUD_SMOKE_COOLDOWN_SEC, MAX_SMOKE_CLOUDS, PLAYER_HUD_WORDS,
    SMOKE_CLOUD_STRIDE_WORDS, SMOKE_POS_X, SMOKE_POS_Z, SMOKE_RADIUS, SMOKE_REMAINING_SEC,
};
pub use battle::DEFAULT_BATTLE_UNITS;
pub use checkpoint::{WorldCheckpoint, CHECKPOINT_MAGIC, CHECKPOINT_VERSION};
pub use fow::FowSystem;
pub use map_features::{
    BankStyle, BiomeKind, BridgeSpan, BridgeStyle, CliffRidge, CrosswalkMarker, ForestCluster,
    ForestSpecies, JunctionArm, MapFeatures, MapTier, RiverPoint, RiverSpline, RoadJunction,
    RoadKind, RoadPolyline, RockOutcrop, UrbanPlaza, BRIDGE_DECK_HEIGHT, SCREEN_0_DEG,
    SCREEN_90_DEG, SCREEN_NEG_45_DEG, SCREEN_POS_45_DEG,
};
pub use pathfind::{FlowFieldCache, NavLayer};
pub use placement_rule::{placement_problem, PlacementProblem, Site};
pub use scenarios::SCENARIO_NAMES;
pub use sim::{PathingTelemetry, World};
pub use soa::{BuildingStore, ProjectileSpawn, ProjectileStore, ScrapStore, UnitSpawn, UnitStore};
pub use spatial::SpatialHash;
pub use terrain::{
    generate_map, generate_procedural_map, generate_procedural_map_with_features,
    CivilianPlacement, MapMetadata, SpawnRegion, TerrainGrid, BUILDING_FOREST_CLEARANCE_TILES,
    SAME_TEAM_BUILDING_KEEPOUT_TILES,
};
pub use types::{
    ai_income_multiplier_for_difficulty, engineer_building_repair_mult, is_pos_in_smoke,
    oil_derrick_income_per_player, ActiveMapPing, ArtilleryFlareEvent, BuildingKind,
    CreditPopupEvent, FireBallisticEvent, FowState, ImpactEvent, MapBiome, MapId, MapPingFxEvent,
    MapPingKind, MatchConfig, MatchStatus, MechanicsCounters, PendingArtilleryStrike,
    PlayerCommand, PlayerSlotConfig, PlayerState, ProductionQueue, ProjectileKind, ShotFxEvent,
    SmokeCloud, TacticalAlertEvent, TerrainCell, UnitDeathEvent, UnitKind, UnitOrder, WorldFxQueue,
    ALERT_KIND_BUILDING_UNDER_ATTACK, ALERT_KIND_DERRICK_CAPTURED, ALERT_KIND_ENGINEER_RESPAWNED,
    ALERT_KIND_UNIT_UNDER_ATTACK, ARTILLERY_COOLDOWN_SEC, ARTILLERY_CORE_DAMAGE, ARTILLERY_COST,
    ARTILLERY_FLIGHT_SEC, ARTILLERY_SHELL_COUNT, ARTILLERY_SHELL_INTERVAL_TICKS,
    ARTILLERY_SHROUD_SCATTER_RADIUS, ARTILLERY_SPLASH_RADIUS, ARTILLERY_SUPPRESSION_AMOUNT,
    ARTILLERY_SUPPRESSION_RADIUS, ARTILLERY_VISIBLE_SCATTER_RADIUS,
    ARTILLERY_VS_FORTIFIED_INF_MULT, ARTILLERY_WARNING_SEC, BLDG_FLAG_CAPTURING,
    BLDG_FLAG_REPAIRING_UNIT, CREDIT_SOURCE_DERRICK_BOUNTY, CREDIT_SOURCE_SCRAP,
    DEFAULT_MAP_HEIGHT, DEFAULT_MAP_WIDTH, DEFAULT_UNIT_CAP, ENGINEER_BUILDING_REPAIR_HP_PER_SEC,
    ENGINEER_FALLBACK_RESPAWN_COOLDOWN_SEC, ENGINEER_GARRISON_REPAIR_HP_CAP_RATIO,
    ENGINEER_RESPAWN_COOLDOWN_SEC, ENGINEER_TANK_REPAIR_HP_CAP_RATIO,
    ENGINEER_TANK_REPAIR_HP_PER_SEC, FACTORY_REPAIR_HP_PER_SEC, HELIPAD_RELOAD_SEC,
    HELIPAD_REPAIR_HP_PER_SEC, HELI_HOVER_ALTITUDE, HELI_MAX_ROCKETS, INFANTRY_REGEN_DELAY_SEC,
    INFANTRY_REGEN_HP_PER_SEC, INFANTRY_REGEN_MAX_HP_RATIO, MAP_PING_DURATION_TICKS,
    MAP_PING_MAX_PER_TEAM, MAP_PING_RATE_LIMIT_TICKS, MAP_SIZE_HUGE, MAP_SIZE_LARGE,
    MAP_SIZE_MEDIUM, MAP_SIZE_SMALL, MAX_PLAYERS, MAX_TEAMS, MIN_COVER_FORTIFY_DAMAGE_MULT,
    NEUTRAL_ID, OIL_DERRICK_CAPTURE_BOUNTY, OIL_DERRICK_CAPTURE_SEC, PARALLEL_ENABLED,
    PASSIVE_INCOME_PER_SEC, REPAIR_BROKE_CREDITS_THRESHOLD, REPAIR_BROKE_SPEED_MULT,
    REPAIR_COST_RATIO, SIM_TICK_DT, SIM_TICK_HZ, SMOKE_CLOSE_VISION_RADIUS,
    SMOKE_CLOUD_DURATION_SEC, SMOKE_CLOUD_RADIUS, SMOKE_COOLDOWN_SEC, SMOKE_COST,
    SMOKE_IMPACT_DELAY_SEC, SMOKE_SHELL_COUNT, STARTING_CREDITS, SUPPRESSION_BULLET_AMOUNT,
    SUPPRESSION_DECAY_PER_SEC, SUPPRESSION_FLAG_THRESHOLD, SUPPRESSION_HOLD_SEC,
    SUPPRESSION_MOVE_SLOW_MAX, SUPPRESSION_RADIUS, SUPPRESSION_ROCKET_AMOUNT,
    SUPPRESSION_SPREAD_INCREASE_MAX, SUPPRESSION_TANK_RELOAD_INCREASE_MAX,
    SUPPRESSION_TANK_SHELL_AMOUNT, TANK_BASE_RELOAD_SEC, TANK_EMPTY_RACK_RELOAD_SPEED,
    TANK_READY_RACK_MAX, TANK_READY_RACK_REFILL_SEC, UNIT_FLAG_DOCKED, UNIT_FLAG_HOLD_FIRE,
    UNIT_FLAG_LOF_BLOCKED, UNIT_FLAG_SUPPRESSED,
};

#[cfg(test)]
mod tests;
