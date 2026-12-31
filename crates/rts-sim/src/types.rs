//! Core domain enums, bitflags, tuning constants, commands, match config, and FX events.

use std::f32::consts::{PI, TAU};
use std::ops::RangeInclusive;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::map_layout::MapLayout;
use crate::vars::defaults;

/// Fixed simulation tick rate (20 Hz -> 50 ms budget per tick).
pub const SIM_TICK_HZ: u32 = 20;

/// Fixed simulation delta time in seconds (`1.0 / 20.0`).
pub const SIM_TICK_DT: f32 = 0.05;

/// Default map width in tile units (`+X` axis).
pub const DEFAULT_MAP_WIDTH: u32 = 256;

/// Default map height in tile units (`+Z` axis).
pub const DEFAULT_MAP_HEIGHT: u32 = 256;

/// Canonical map size tiers (square tile dimensions).
pub const MAP_SIZE_SMALL: u32 = 192;
pub const MAP_SIZE_MEDIUM: u32 = 256;
pub const MAP_SIZE_LARGE: u32 = 320;
pub const MAP_SIZE_HUGE: u32 = 384;

/// Maximum supported players in a match (16v16 / 8v8v8v8).
pub const MAX_PLAYERS: usize = 32;

/// Maximum supported teams in a match.
pub const MAX_TEAMS: usize = 8;

/// Neutral team/owner sentinel ID.
pub const NEUTRAL_ID: u8 = 255;

/// Canonical AI difficulty base-income multiplier (`0=Easy: 0.70x`, `1=Normal: 1.00x`,
/// `2=Hard: 1.30x`, `3=Brutal: 1.60x`). Human players always receive `1.00x`.
#[inline]
pub const fn ai_income_multiplier_for_difficulty(difficulty: u8) -> f32 {
    match difficulty {
        0 => 0.70,
        1 => 1.00,
        2 => 1.30,
        3 => 1.60,
        _ => 1.00,
    }
}

/// Lifetime (ticks at 20 Hz) of an active team map ping (`300` ticks = `15.0 s`).
pub const MAP_PING_DURATION_TICKS: u32 = 300;

/// Maximum simultaneously active map pings retained per team (oldest evicted if exceeded).
pub const MAP_PING_MAX_PER_TEAM: usize = 32;

/// Minimum per-player cooldown between map pings (`40` ticks = `2.0 s` at 20 Hz).
pub const MAP_PING_RATE_LIMIT_TICKS: u32 = 40;

/// Offline skirmish rewind snapshot thinning cadence (shared between `rts-wasm` and web client).
pub const REWIND_TIER1_WINDOW: u32 = 1200; // 60s at 20 Hz
pub const REWIND_TIER1_STEP: u32 = 100; // 5s
pub const REWIND_TIER2A_WINDOW: u32 = 6000; // 5 min
pub const REWIND_TIER2A_STEP: u32 = 600; // 30s
pub const REWIND_TIER2B_WINDOW: u32 = 24_000; // 20 min
pub const REWIND_TIER2B_STEP: u32 = 2400; // 2 min
pub const REWIND_TIER2C_STEP: u32 = 6000; // 5 min

/// Starting credits per player (enough to immediately order a Barracks).
pub const STARTING_CREDITS: f32 = 1500.0;

/// Geometric diminishing-returns multiplier for `n` cooperative Engineers repairing a building:
/// 1st = `1.0`, 2nd = `+0.5` (`1.5`), 3rd = `+0.25` (`1.75`), 4th = `+0.125` (`1.875`).
#[inline]
pub fn engineer_building_repair_mult(n: usize) -> f32 {
    if n == 0 {
        0.0
    } else {
        2.0 - 0.5_f32.powi((n - 1) as i32)
    }
}

// ---------------------------------------------------------------------------
// Artillery Call ($1,000 Off-Map Barrage) & Smoke Barrage ($500) Constants
// ---------------------------------------------------------------------------

/// Steep descent flight duration of Artillery and Smoke shells (seconds = 15 ticks at 20 Hz).
pub const ARTILLERY_FLIGHT_SEC: f32 = 0.75;

/// Maximum simultaneously active battlefield smoke clouds (oldest evicted if exceeded).
pub const MAX_SMOKE_CLOUDS: usize = 64;

/// Base hover altitude above ground/water for Helicopters (world Y units).
pub const HELI_HOVER_ALTITUDE: f32 = 4.2;
/// The same for a helicopter that stands on its skids.
pub const HELI_LANDED_ALTITUDE: f32 = 0.1;

/// Clients get the rockets and the passengers of a helicopter in one byte
/// (`UnitStore::aux_byte`): the rockets in the low bits, the passengers above.
pub const HELI_AUX_PASSENGERS_SHIFT: u32 = 5;
/// The most rockets that fit in there.
pub const MAX_ROCKETS: u8 = (1 << HELI_AUX_PASSENGERS_SHIFT) - 1;
/// The most passengers that fit in there.
pub const MAX_PASSENGERS: u8 = (1 << (8 - HELI_AUX_PASSENGERS_SHIFT)) - 1;

/// The `(rockets, passengers)` in the `aux_byte` of a helicopter.
#[inline]
pub const fn split_heli_aux(aux: u8) -> (u8, u8) {
    (aux & MAX_ROCKETS, aux >> HELI_AUX_PASSENGERS_SHIFT)
}

/// True when `rts-sim` is compiled with `rayon` multi-threading enabled.
#[cfg(feature = "parallel")]
pub const PARALLEL_ENABLED: bool = true;

/// False when `rts-sim` is compiled in single-threaded fallback mode.
#[cfg(not(feature = "parallel"))]
pub const PARALLEL_ENABLED: bool = false;

// ---------------------------------------------------------------------------
// Unit Status Bitflags (ABI v1 / v2)
// ---------------------------------------------------------------------------

pub const UNIT_FLAG_ALIVE: u32 = 0x0001;
pub const UNIT_FLAG_MOVING: u32 = 0x0002;
pub const UNIT_FLAG_SHOOTING: u32 = 0x0004;
pub const UNIT_FLAG_FORTIFYING: u32 = 0x0008;
pub const UNIT_FLAG_FORTIFIED: u32 = 0x0010;
pub const UNIT_FLAG_STEALTH: u32 = 0x0020;
pub const UNIT_FLAG_REVEALED: u32 = 0x0040;
pub const UNIT_FLAG_GARRISONED: u32 = 0x0080;
pub const UNIT_FLAG_SELECTED: u32 = 0x0100;
pub const UNIT_FLAG_LOW_AMMO: u32 = 0x0200;
pub const UNIT_FLAG_WORKING: u32 = 0x0400;
pub const UNIT_FLAG_AUTO_REPAIR: u32 = 0x0800;
pub const UNIT_FLAG_AUTO_SCRAP: u32 = 0x1000;
/// Infantry Hold-Fire / Ambush mode: suppresses auto-acquire (explicit `AttackEntity` still fires).
pub const UNIT_FLAG_HOLD_FIRE: u32 = 0x2000;
/// Set when a unit has a valid in-range target and ready weapon cooldown, but holds fire strictly due to friendly-fire LOF check.
pub const UNIT_FLAG_LOF_BLOCKED: u32 = 0x4000;
/// Set when a Tank or Helicopter is docked inside a Factory or Helipad for full-HP repair/reload,
/// and for passengers of a Helicopter (hidden & untargetable).
pub const UNIT_FLAG_DOCKED: u32 = 0x8000;
/// Set when a unit is heavily suppressed (`suppression >= 0.45`, ABI v2 bit 16).
pub const UNIT_FLAG_SUPPRESSED: u32 = 0x0001_0000;
/// Set with `UNIT_FLAG_STEALTH` when the cover is Crops rather than Forest. Simulation only: the
/// 16-bit wire flags are full, and clients need no more than the stealth bit.
pub const UNIT_FLAG_LIGHT_COVER: u32 = 0x0002_0000;
/// Set while Infantry is in Bazooka mode (shouldered launcher) or packing back to Rifle.
/// Carried on wire bit `0x0200` (`UNIT_FLAG_LOW_AMMO`, which is Helicopter-only) for Infantry.
pub const UNIT_FLAG_BAZOOKA_MODE: u32 = 0x0004_0000;
/// Every flag that terrain cover sets.
pub const UNIT_COVER_FLAGS: u32 = UNIT_FLAG_STEALTH | UNIT_FLAG_LIGHT_COVER;

// ---------------------------------------------------------------------------
// Building Status Bitflags (ABI v1 / v2, low 16 bits)
// ---------------------------------------------------------------------------

pub const BLDG_FLAG_ALIVE: u16 = 0x0001;
pub const BLDG_FLAG_UNDER_CONSTRUCTION: u16 = 0x0002;
pub const BLDG_FLAG_PRODUCING: u16 = 0x0004;
pub const BLDG_FLAG_RELOADING_HELI: u16 = 0x0008;
pub const BLDG_FLAG_RUINED: u16 = 0x0010;
pub const BLDG_FLAG_SELECTED: u16 = 0x0020;
/// Set on an `OilDerrick` while an Engineer team has active capture progress (`> 0.0`).
pub const BLDG_FLAG_CAPTURING: u16 = 0x0040;
/// Set on a completed `Factory` or `Helipad` while servicing/repairing a docked vehicle inside.
pub const BLDG_FLAG_REPAIRING_UNIT: u16 = 0x0080;

// ---------------------------------------------------------------------------
// Scrap & Projectile Flags (ABI v1 / v2)
// ---------------------------------------------------------------------------

pub const SCRAP_FLAG_ACTIVE: u8 = 0x01;
pub const SCRAP_FLAG_SALVAGING: u8 = 0x02;

pub const PROJ_FLAG_ACTIVE: u16 = 0x0001;
pub const PROJ_FLAG_IMPACTED: u16 = 0x0002;

// ---------------------------------------------------------------------------
// Snapshot Header Sim Flags (ABI v1 / v2)
// ---------------------------------------------------------------------------

pub const SIM_FLAG_PARALLEL: u32 = 0x0001;
pub const SIM_FLAG_PAUSED: u32 = 0x0002;
pub const SIM_FLAG_MATCH_OVER: u32 = 0x0008;

// ---------------------------------------------------------------------------
// Enums
// ---------------------------------------------------------------------------

/// Global unit size multiplier applied to body radii and weapon muzzle offsets.
/// The web client scales the rendered models by it too, through its generated constants.
pub const UNIT_SIZE_SCALE: f32 = 0.67;

/// The 4 unit archetypes defined in DESIGN.md Section 4.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UnitKind {
    Engineer = 0,
    Infantry = 1,
    Tank = 2,
    Helicopter = 3,
}

impl UnitKind {
    #[inline]
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Engineer),
            1 => Some(Self::Infantry),
            2 => Some(Self::Tank),
            3 => Some(Self::Helicopter),
            _ => None,
        }
    }

    /// Whether it can go inside civilian buildings.
    #[inline]
    pub const fn can_garrison(self) -> bool {
        matches!(self, Self::Engineer | Self::Infantry)
    }

    /// Physical collision radius in tiles (tuned for readable non-stacking separation).
    #[inline]
    pub const fn radius(self) -> f32 {
        match self {
            Self::Engineer => 0.55 * UNIT_SIZE_SCALE,
            Self::Infantry => 0.55 * UNIT_SIZE_SCALE,
            Self::Tank => 1.25 * UNIT_SIZE_SCALE,
            Self::Helicopter => 1.20 * UNIT_SIZE_SCALE,
        }
    }

    /// Extra footprint clearance margin (tiles) enforced during ground movement & separation
    /// so hulls never visually overhang water, cliffs, forests, or building walls.
    #[inline]
    pub const fn footprint_clearance_margin(self) -> f32 {
        match self {
            Self::Engineer | Self::Infantry => 0.06,
            Self::Tank => 0.14,
            Self::Helicopter => 0.0,
        }
    }

    #[inline]
    pub const fn is_air(self) -> bool {
        matches!(self, Self::Helicopter)
    }
}

/// Distinct ground passability layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NavLayer {
    /// Open, Road, Bridge, Forest (Engineers & Infantry).
    Infantry = 0,
    /// Open, Road, Bridge ONLY — blocked by Forest, Cliff, Water (Tanks).
    Tank = 1,
}

impl NavLayer {
    #[inline]
    pub const fn for_unit(kind: UnitKind) -> Option<Self> {
        match kind {
            UnitKind::Engineer | UnitKind::Infantry => Some(Self::Infantry),
            UnitKind::Tank => Some(Self::Tank),
            UnitKind::Helicopter => None,
        }
    }

    #[inline]
    pub const fn sample_unit_kind(self) -> UnitKind {
        match self {
            Self::Infantry => UnitKind::Infantry,
            Self::Tank => UnitKind::Tank,
        }
    }
}

/// Largest distance (tiles) from a building's centre to one of its walls. Spatial queries find
/// buildings by centre, so any query for building walls must reach at least this much further.
pub const MAX_BUILDING_HALF_EXTENT: f32 = 4.5;

/// The 3 player production buildings, 4 neutral destructible civilian archetypes,
/// and the neutral indestructible capturable Oil Derrick.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildingKind {
    Barracks = 0,
    Factory = 1,
    Helipad = 2,
    CivilianSmall = 3,
    CivilianLarge = 4,
    OilDerrick = 5,
    CivilianBlock = 6,
    CivilianTower = 7,
    Bridge = 8,
}

impl BuildingKind {
    #[inline]
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Barracks),
            1 => Some(Self::Factory),
            2 => Some(Self::Helipad),
            3 => Some(Self::CivilianSmall),
            4 => Some(Self::CivilianLarge),
            5 => Some(Self::OilDerrick),
            6 => Some(Self::CivilianBlock),
            7 => Some(Self::CivilianTower),
            8 => Some(Self::Bridge),
            _ => None,
        }
    }

    #[inline]
    pub const fn footprint(self) -> (u8, u8) {
        match self {
            Self::Barracks => (4, 4),
            Self::Factory => (5, 5),
            Self::Helipad => (4, 4),
            Self::CivilianSmall => (3, 3),
            Self::CivilianLarge => (5, 4),
            Self::CivilianBlock => (6, 6),
            Self::CivilianTower => (8, 8),
            Self::OilDerrick => (4, 4),
            Self::Bridge => (4, 4),
        }
    }

    #[inline]
    pub const fn is_civilian(self) -> bool {
        matches!(
            self,
            Self::CivilianSmall | Self::CivilianLarge | Self::CivilianBlock | Self::CivilianTower
        )
    }

    #[inline]
    pub const fn is_civilian_or_derrick(self) -> bool {
        self.is_civilian() || self.is_oil_derrick()
    }

    #[inline]
    pub const fn is_production(self) -> bool {
        matches!(self, Self::Barracks | Self::Factory | Self::Helipad)
    }

    #[inline]
    pub const fn is_oil_derrick(self) -> bool {
        matches!(self, Self::OilDerrick)
    }

    #[inline]
    pub const fn is_indestructible(self) -> bool {
        matches!(self, Self::OilDerrick)
    }

    #[inline]
    pub const fn is_bridge(self) -> bool {
        matches!(self, Self::Bridge)
    }

    /// True for buildings that occupy solid ground tiles and block movement/shots.
    #[inline]
    pub const fn is_solid(self) -> bool {
        !self.is_bridge()
    }

    #[inline]
    pub const fn can_produce(self, unit: UnitKind) -> bool {
        matches!(
            (self, unit),
            (Self::Barracks, UnitKind::Engineer | UnitKind::Infantry)
                | (Self::Factory, UnitKind::Tank)
                | (Self::Helipad, UnitKind::Helicopter)
        )
    }
}

/// Terrain classification per map tile (ABI v1 / v2).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TerrainCell {
    Open = 0,
    Road = 1,
    Forest = 2,
    Cliff = 3,
    Water = 4,
    Bridge = 5,
    /// Tall grain or corn: open ground for vehicles, light cover for Infantry.
    Crops = 6,
    /// Crops that a Tank drove over. Like [`Self::Crops`], but without cover.
    FlattenedCrops = 7,
    /// Shallow rocky river crossing: passable to Infantry and Engineers (slower), blocks Tanks.
    Ford = 8,
}

impl TerrainCell {
    #[inline]
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Open,
            1 => Self::Road,
            2 => Self::Forest,
            3 => Self::Cliff,
            4 => Self::Water,
            5 => Self::Bridge,
            6 => Self::Crops,
            7 => Self::FlattenedCrops,
            8 => Self::Ford,
            _ => Self::Open,
        }
    }

    /// Passability matrix matching DESIGN.md Section 5.
    #[inline]
    pub const fn is_passable(self, unit_kind: UnitKind) -> bool {
        match unit_kind {
            UnitKind::Helicopter => true,
            UnitKind::Tank => matches!(
                self,
                Self::Open | Self::Road | Self::Bridge | Self::Crops | Self::FlattenedCrops
            ),
            UnitKind::Engineer | UnitKind::Infantry => {
                matches!(
                    self,
                    Self::Open
                        | Self::Road
                        | Self::Forest
                        | Self::Bridge
                        | Self::Crops
                        | Self::FlattenedCrops
                        | Self::Ford
                )
            }
        }
    }

    /// Whether buildings may stand here.
    #[inline]
    pub const fn is_buildable(self) -> bool {
        matches!(
            self,
            Self::Open | Self::Crops | Self::FlattenedCrops | Self::Road
        )
    }

    /// Cover flags this terrain gives a unit standing on it.
    #[inline]
    pub const fn cover_flags(self, unit_kind: UnitKind) -> u32 {
        match (self, unit_kind) {
            (Self::Forest, UnitKind::Infantry) => UNIT_FLAG_STEALTH,
            (Self::Crops, UnitKind::Infantry) => UNIT_COVER_FLAGS,
            _ => 0,
        }
    }

    /// Movement speed modifier per terrain type.
    #[inline]
    pub const fn speed_multiplier(self, unit_kind: UnitKind) -> f32 {
        match (self, unit_kind) {
            (_, UnitKind::Helicopter) => 1.0,
            (Self::Road | Self::Bridge, UnitKind::Tank) => 1.28,
            (Self::Road | Self::Bridge, _) => 1.2,
            (Self::Forest, UnitKind::Infantry | UnitKind::Engineer) => 0.85,
            (Self::Ford, UnitKind::Infantry | UnitKind::Engineer) => 0.45,
            _ => 1.0,
        }
    }
}

/// Projectile / tracer kinds (ABI v1 / v2).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProjectileKind {
    RifleTracer = 0,
    HeliGunTracer = 1,
    TankShell = 2,
    Bazooka = 3,
    HeliRocket = 4,
    ArtilleryShell = 5,
    SmokeShell = 6,
}

impl ProjectileKind {
    #[inline]
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::RifleTracer,
            1 => Self::HeliGunTracer,
            2 => Self::TankShell,
            3 => Self::Bazooka,
            4 => Self::HeliRocket,
            5 => Self::ArtilleryShell,
            6 => Self::SmokeShell,
            _ => Self::RifleTracer,
        }
    }
}

/// What last hurt a unit, and so what killed it (`MechanicsCounters::deaths`).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum KillCause {
    /// Never hurt by anything we track (e.g. a unit lost with a building).
    Unknown = 0,
    Rifle = 1,
    HeliGun = 2,
    TankShell = 3,
    Bazooka = 4,
    HeliRocket = 5,
    Artillery = 6,
    /// Run over by a Tank.
    Crush = 7,
    /// A passenger lost when its Helicopter came down.
    Crash = 8,
}

/// Number of [`KillCause`] values.
pub const KILL_CAUSES: usize = 9;

impl KillCause {
    pub const ALL: [KillCause; KILL_CAUSES] = [
        Self::Unknown,
        Self::Rifle,
        Self::HeliGun,
        Self::TankShell,
        Self::Bazooka,
        Self::HeliRocket,
        Self::Artillery,
        Self::Crush,
        Self::Crash,
    ];

    /// The cause for damage done by a projectile of `kind`.
    #[inline]
    pub fn from_projectile(kind: ProjectileKind) -> Self {
        match kind {
            ProjectileKind::RifleTracer => Self::Rifle,
            ProjectileKind::HeliGunTracer => Self::HeliGun,
            ProjectileKind::TankShell => Self::TankShell,
            ProjectileKind::Bazooka => Self::Bazooka,
            ProjectileKind::HeliRocket => Self::HeliRocket,
            ProjectileKind::ArtilleryShell => Self::Artillery,
            ProjectileKind::SmokeShell => Self::Unknown,
        }
    }

    #[inline]
    pub fn from_u8(v: u8) -> Self {
        Self::ALL.get(v as usize).copied().unwrap_or(Self::Unknown)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Rifle => "Rifle",
            Self::HeliGun => "HeliGun",
            Self::TankShell => "TankShell",
            Self::Bazooka => "Bazooka",
            Self::HeliRocket => "HeliRocket",
            Self::Artillery => "Artillery",
            Self::Crush => "Crush",
            Self::Crash => "Crash",
        }
    }
}

/// Per-tile Fog of War visibility state (ABI v1 / v2).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FowState {
    Unexplored = 0,
    Shroud = 1,
    Visible = 2,
}

/// Team tactical map ping kinds (matches `rts_proto::PingKind` byte-for-byte).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MapPingKind {
    Attack = 0,
    Defend = 1,
    Scrap = 2,
    Repair = 3,
}

impl MapPingKind {
    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Attack),
            1 => Some(Self::Defend),
            2 => Some(Self::Scrap),
            3 => Some(Self::Repair),
            _ => None,
        }
    }
}

/// Active team-visible tactical map ping retained on [`crate::World`] for up to `15 s` (`300` ticks).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ActiveMapPing {
    pub player_id: u8,
    pub team_id: u8,
    pub kind: MapPingKind,
    pub x: f32,
    pub z: f32,
    pub tick: u32,
}

/// Per-tick map ping FX event emitted strictly to teammates (`FX_KIND_MAP_PING = 8`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MapPingFxEvent {
    pub pos: [f32; 3],
    pub kind: MapPingKind,
    pub team: u8,
    pub player_id: u8,
}

fn default_ai_income_multiplier() -> f32 {
    1.0
}

fn default_base_passive_income() -> f32 {
    defaults().economy.passive_income
}

// ---------------------------------------------------------------------------
// Match Configuration, Player State, Production Queues & Commands
// ---------------------------------------------------------------------------

/// Visual biome preset for data-driven map metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MapBiome {
    TemperateTown,
    DesertIndustrial,
    SnowyAlpine,
    IndustrialQuays,
    Badlands,
    TropicalAtoll,
}

/// Which map a match is played on. Each comes in many layouts, see
/// [`MapLayout`](crate::map_layout::MapLayout).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MapId {
    #[default]
    AlpineVillage,
    UrbanDesert,
    Farmland,
    Timberline,
    HighRimBasin,
    IndustrialCanals,
    RedRockMesa,
    GreatLake,
    PacificAtoll,
}

impl MapId {
    pub const ALL: [Self; 9] = [
        Self::AlpineVillage,
        Self::UrbanDesert,
        Self::Farmland,
        Self::Timberline,
        Self::HighRimBasin,
        Self::IndustrialCanals,
        Self::RedRockMesa,
        Self::GreatLake,
        Self::PacificAtoll,
    ];

    /// Stable identifier used on the wire, in replays, and in bug reports.
    pub const fn id(self) -> &'static str {
        match self {
            Self::AlpineVillage => "alpine_village",
            Self::UrbanDesert => "urban_desert",
            Self::Farmland => "farmland",
            Self::Timberline => "timberline",
            Self::HighRimBasin => "high_rim_basin",
            Self::IndustrialCanals => "industrial_canals",
            Self::RedRockMesa => "red_rock_mesa",
            Self::GreatLake => "great_lake",
            Self::PacificAtoll => "pacific_atoll",
        }
    }

    /// Parses an [`id`](Self::id).
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }
}

/// Team counts that every map has layouts for.
pub const MAP_TEAM_COUNTS: RangeInclusive<u8> = 2..=4;
/// Sizes that every map has layouts for.
pub const MAP_SIZES: [u32; 4] = [
    MAP_SIZE_SMALL,
    MAP_SIZE_MEDIUM,
    MAP_SIZE_LARGE,
    MAP_SIZE_HUGE,
];

/// Nearest team count that maps support.
pub fn clamp_team_count(teams: u8) -> u8 {
    teams.clamp(*MAP_TEAM_COUNTS.start(), *MAP_TEAM_COUNTS.end())
}

/// Nearest size that maps come in.
pub fn nearest_map_size(width: u32, height: u32) -> u32 {
    let side = width.min(height);
    MAP_SIZES
        .into_iter()
        .min_by_key(|size| size.abs_diff(side))
        .unwrap_or(DEFAULT_MAP_WIDTH)
}

/// Configuration for a single player slot in a match.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerSlotConfig {
    pub player_id: u8,
    pub team_id: u8,
    pub is_ai: bool,
    pub name: String,
}

/// Complete match configuration (1v1 up to 16v16 and multi-team e.g. 8v8v8v8).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchConfig {
    pub seed: u64,
    pub map_width: u32,
    pub map_height: u32,
    pub map: MapId,
    pub team_count: u8,
    pub unit_cap_per_player: u16,
    pub starting_credits: f32,
    pub passive_income_per_sec: f32,
    /// Base passive income multiplier applied exclusively to AI slots (`slot.is_ai == true`).
    #[serde(default = "default_ai_income_multiplier")]
    pub ai_income_multiplier: f32,
    pub players: Vec<PlayerSlotConfig>,
    /// Finished map to play on. Without one, the match makes its own from `map` and `seed`.
    #[serde(skip)]
    pub layout: Option<Arc<MapLayout>>,
}

impl MatchConfig {
    /// Creates a standard symmetric match configuration with `player_count` players split
    /// evenly across `team_count` teams on the default `256×256` map.
    pub fn symmetric(seed: u64, player_count: u8, team_count: u8) -> Self {
        Self::symmetric_sized(
            seed,
            player_count,
            team_count,
            DEFAULT_MAP_WIDTH,
            DEFAULT_MAP_HEIGHT,
        )
    }

    /// Like [`symmetric`](Self::symmetric), on a map of the supported size and team count nearest to
    /// the given ones.
    pub fn symmetric_sized(
        seed: u64,
        player_count: u8,
        team_count: u8,
        map_width: u32,
        map_height: u32,
    ) -> Self {
        let teams = clamp_team_count(team_count);
        let map_size = nearest_map_size(map_width, map_height);
        let players_n = player_count.clamp(teams, MAX_PLAYERS as u8);
        let players_per_team = (players_n as usize).div_ceil(teams as usize);
        let unit_cap = if players_per_team <= 4 {
            120
        } else if players_per_team <= 8 {
            100
        } else {
            90
        };

        let mut players = Vec::with_capacity(players_n as usize);
        for p in 0..players_n {
            let team = p % teams;
            players.push(PlayerSlotConfig {
                player_id: p,
                team_id: team,
                is_ai: p > 0,
                name: format!("Player {}", p + 1),
            });
        }

        Self {
            seed,
            map_width: map_size,
            map_height: map_size,
            map: MapId::default(),
            team_count: teams,
            unit_cap_per_player: unit_cap,
            starting_credits: STARTING_CREDITS,
            passive_income_per_sec: defaults().economy.passive_income,
            ai_income_multiplier: 1.0,
            players,
            layout: None,
        }
    }

    /// 1v1 skirmish configuration (Player 0 human vs Player 1 AI).
    pub fn skirmish_1v1(seed: u64) -> Self {
        Self::symmetric(seed, 2, 2)
    }

    /// 16v16 (32-player) large-scale team battle configuration.
    pub fn match_16v16(seed: u64) -> Self {
        Self::symmetric(seed, 32, 2)
    }

    /// 8v8v8v8 (32-player, 4-team) battle configuration.
    pub fn match_8v8v8v8(seed: u64) -> Self {
        Self::symmetric(seed, 32, 4)
    }
}

/// Live match win/loss outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchStatus {
    InProgress,
    Victory { winning_team: u8 },
    Draw,
}

/// Per-player economy, unit cap, and Engineer auto-respawn state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerState {
    pub player_id: u8,
    pub team_id: u8,
    pub credits: f32,
    pub passive_income_per_sec: f32,
    /// Base passive income before Oil Derrick bonuses (scaled by AI difficulty for AI slots).
    #[serde(default = "default_base_passive_income")]
    pub base_passive_income_per_sec: f32,
    /// Portion of `passive_income_per_sec` currently contributed by team-owned Oil Derricks.
    #[serde(default)]
    pub derrick_income_bonus: f32,
    pub unit_count: u16,
    pub unit_cap: u16,
    /// Counts up to `engineer.respawn_time` while the player has 0 Engineers & 0 Barracks.
    pub engineer_respawn_timer: f32,
    /// True once this player has owned at least one production building (for win-condition grace).
    pub has_built_production: bool,
    pub total_scrap_collected: u32,
    /// Enemy-owned buildings this player landed the final hit on.
    #[serde(default)]
    pub buildings_destroyed: u32,
    pub units_lost: u32,
    /// Remaining per-player Artillery Call cooldown in seconds (`0.0` when ready).
    #[serde(default)]
    pub artillery_cooldown_sec: f32,
    /// Remaining per-player Smoke Barrage cooldown in seconds (`0.0` when ready).
    #[serde(default)]
    pub smoke_cooldown_sec: f32,
}

/// Active off-map Artillery Call or Smoke Barrage awaiting warning delay or actively dropping shells.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingArtilleryStrike {
    pub player_id: u8,
    pub team_id: u8,
    pub target_x: f32,
    pub target_z: f32,
    pub aim_center_x: f32,
    pub aim_center_z: f32,
    pub was_visible: bool,
    pub warning_ticks_remaining: u16,
    pub shells_remaining: u8,
    pub next_shell_ticks: u16,
    pub rng_seed: u64,
    #[serde(default)]
    pub is_smoke: bool,
    #[serde(default)]
    pub flare_emitted: bool,
}

/// Active battlefield smoke cloud blocking Fog-of-War sight lines and limiting visibility
/// to close range (`smoke.vision`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SmokeCloud {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    pub remaining_sec: f32,
    pub max_duration_sec: f32,
}

/// Returns `true` if world position `(x, z)` lies inside any active smoke cloud.
#[inline]
pub fn is_pos_in_smoke(smoke_clouds: &[SmokeCloud], x: f32, z: f32) -> bool {
    for c in smoke_clouds {
        if c.remaining_sec > 0.0 {
            let dx = x - c.x;
            let dz = z - c.z;
            if dx * dx + dz * dz <= c.radius * c.radius {
                return true;
            }
        }
    }
    false
}

/// Production queue stored per production building.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProductionQueue {
    pub items: Vec<UnitKind>,
    pub progress_sec: f32,
    pub rally_x: f32,
    pub rally_z: f32,
    /// True once a player has explicitly assigned a rally point via `SetRally`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_custom_rally: bool,
}

/// Individual order stored in a unit's shift-queue.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum UnitOrder {
    Move {
        x: f32,
        z: f32,
    },
    /// Exact individual formation slot from `FormationMove` (never triggers crowd early-stop).
    FormationSlot {
        x: f32,
        z: f32,
        facing_rad: f32,
    },
    AttackEntity {
        target_id: u32,
    },
    Fortify {
        enable: bool,
    },
    Garrison {
        building_id: u32,
    },
    Build {
        kind: BuildingKind,
        x: f32,
        z: f32,
    },
    RepairOrAssist {
        building_id: u32,
    },
    /// Engineer field-repairs a friendly damaged Tank up to 50% max HP.
    RepairUnit {
        unit_id: u32,
    },
    CollectScrap {
        scrap_id: u32,
    },
    AreaCollectScrap {
        center_x: f32,
        center_z: f32,
        radius: f32,
    },
    HelipadReload {
        helipad_id: u32,
    },
    /// Tank docks inside a friendly completed Factory (or Helicopter inside Helipad) for 100% HP repair.
    RepairAtBuilding {
        building_id: u32,
    },
    /// Infantry or Engineer gets into a Helicopter, where that has a `PickUp` order.
    Board {
        transport_id: u32,
    },
    /// Helicopter lands and waits until all units with a `Board` order for it are inside.
    PickUp {
        x: f32,
        z: f32,
    },
    /// Helicopter lands and lets its passengers out.
    Unload {
        x: f32,
        z: f32,
    },
}

/// Validated gameplay command shared across `rts-sim`, `rts-proto`, `rts-server`, `rts-ai`, and `rts-wasm`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PlayerCommand {
    Move {
        player_id: u8,
        unit_ids: Vec<u32>,
        x: f32,
        z: f32,
        shift_queue: bool,
    },
    FormationMove {
        player_id: u8,
        unit_ids: Vec<u32>,
        center_x: f32,
        center_z: f32,
        facing_rad: f32,
        spacing: f32,
        shift_queue: bool,
    },
    AttackMove {
        player_id: u8,
        unit_ids: Vec<u32>,
        x: f32,
        z: f32,
        shift_queue: bool,
    },
    AttackEntity {
        player_id: u8,
        unit_ids: Vec<u32>,
        target_id: u32,
        shift_queue: bool,
    },
    Stop {
        player_id: u8,
        unit_ids: Vec<u32>,
    },
    Fortify {
        player_id: u8,
        unit_ids: Vec<u32>,
        /// `Some(true)` = dig in, `Some(false)` = pack up, `None` = toggle.
        enable: Option<bool>,
        shift_queue: bool,
    },
    Garrison {
        player_id: u8,
        unit_ids: Vec<u32>,
        building_id: u32,
        shift_queue: bool,
    },
    Ungarrison {
        player_id: u8,
        building_id: u32,
    },
    /// Specific Engineer ordered to build at `(x, z)` — site is NOT reserved or paid until arrival!
    BuildOrder {
        player_id: u8,
        engineer_id: u32,
        kind: BuildingKind,
        x: f32,
        z: f32,
        shift_queue: bool,
    },
    RepairOrAssist {
        player_id: u8,
        engineer_ids: Vec<u32>,
        building_id: u32,
        shift_queue: bool,
    },
    CollectScrap {
        player_id: u8,
        engineer_ids: Vec<u32>,
        /// Specific scrap pile ID, or `0` to area-collect around `(x, z)` within `radius`.
        scrap_id: u32,
        x: f32,
        z: f32,
        radius: f32,
        shift_queue: bool,
    },
    EngineerAutoMode {
        player_id: u8,
        engineer_ids: Vec<u32>,
        auto_repair: bool,
        auto_reclaim: bool,
        reclaim_center_x: f32,
        reclaim_center_z: f32,
        reclaim_radius: f32,
    },
    HelipadReload {
        player_id: u8,
        heli_ids: Vec<u32>,
        /// Specific friendly Helipad ID, or `0` to pick nearest friendly Helipad.
        helipad_id: u32,
        shift_queue: bool,
    },
    QueueUnit {
        player_id: u8,
        building_id: u32,
        kind: UnitKind,
    },
    CancelQueue {
        player_id: u8,
        building_id: u32,
        slot: usize,
    },
    SetRally {
        player_id: u8,
        building_id: u32,
        x: f32,
        z: f32,
    },
    /// Sets or toggles Hold-Fire / Ambush mode (`UNIT_FLAG_HOLD_FIRE`) on owned Infantry
    /// (supports direct Infantry unit IDs — including garrisoned Infantry — as well as
    /// Civilian Building IDs containing owned garrisoned Infantry).
    HoldFire {
        player_id: u8,
        unit_ids: Vec<u32>,
        /// `Some(true)` = enable Hold-Fire, `Some(false)` = disable, `None` = group-sync toggle.
        enable: Option<bool>,
    },
    /// Orders owned Engineers to field-repair a friendly damaged Tank up to `50%` max HP.
    RepairUnit {
        player_id: u8,
        engineer_ids: Vec<u32>,
        unit_id: u32,
        shift_queue: bool,
    },
    /// Orders owned Tanks to dock at a friendly completed Factory (or Helicopters at a Helipad)
    /// to repair up to `100%` HP. `building_id == 0` picks nearest free matching building.
    RepairAtBuilding {
        player_id: u8,
        unit_ids: Vec<u32>,
        building_id: u32,
        shift_queue: bool,
    },
    /// Immediately ejects any vehicle currently docked inside `building_id` (Factory or Helipad).
    EjectDocked {
        player_id: u8,
        building_id: u32,
    },
    /// Lets the Infantry and Engineers among `unit_ids` board the Helicopters among them, which
    /// land next to them. `target_id` (or `0`) is one more unit; if it is a Helicopter, only that
    /// one takes passengers.
    LoadTransport {
        player_id: u8,
        unit_ids: Vec<u32>,
        target_id: u32,
        shift_queue: bool,
    },
    /// Lets the Helicopters among `unit_ids` land and let their passengers out: near `(x, z)`, or
    /// with `here` where each of them is.
    UnloadTransport {
        player_id: u8,
        unit_ids: Vec<u32>,
        here: bool,
        x: f32,
        z: f32,
        shift_queue: bool,
    },
    /// Calls an off-map Artillery Strike (`$1,000`, `60 s` cooldown, requires Explored/Visible FoW).
    ArtilleryCall {
        player_id: u8,
        x: f32,
        z: f32,
    },
    /// Calls an off-map Smoke Barrage (`$500`, `30 s` cooldown, requires Explored/Visible FoW).
    SmokeCall {
        player_id: u8,
        x: f32,
        z: f32,
    },
    /// Emits a team-only tactical map ping (rate-limited per player, strictly isolated to own team).
    MapPing {
        player_id: u8,
        kind: MapPingKind,
        x: f32,
        z: f32,
    },
}

// ---------------------------------------------------------------------------
// Fire-and-Forget Ballistic & Explosion FX Events (Cleared Each Tick)
// ---------------------------------------------------------------------------

/// Single-tick swept-ray small-arms shot FX (Infantry rifles & Helicopter autocannons).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShotFxEvent {
    pub origin: [f32; 3],
    pub end: [f32; 3],
    pub kind: ProjectileKind,
    pub team: u8,
}

/// Active HL2-style bazooka laser-pointer aiming beam emitted each tick while Infantry locks onto a target.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BazookaLaserFxEvent {
    pub origin: [f32; 3],
    pub end: [f32; 3],
    pub team: u8,
    pub progress: f32,
}

/// One-shot multi-tick ballistic ordnance spawn FX (Tank shells, Bazookas, Helicopter rockets).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FireBallisticEvent {
    pub origin: [f32; 3],
    pub velocity: [f32; 3],
    pub kind: ProjectileKind,
    pub team: u8,
}

/// Explosive impact / building collapse FX event.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ImpactEvent {
    pub pos: [f32; 3],
    pub radius: f32,
    pub kind: ProjectileKind,
    pub team: u8,
    pub is_building_collapse: bool,
    /// `BuildingKind as u8` when `is_building_collapse` is true (0 otherwise).
    pub building_kind: u8,
    /// `[footprint_x, footprint_z]` in tiles when `is_building_collapse` is true (`[0, 0]` otherwise).
    pub footprint: [u8; 2],
}

/// One-shot unit destruction FX event (enables mid-air Heli explosions, Tank blasts, and death SFX).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UnitDeathEvent {
    pub pos: [f32; 3],
    pub heading: f32,
    pub kind: UnitKind,
    pub team: u8,
}

/// Source kind for floating credit popup FX events (`FX_KIND_CREDIT_POPUP`).
pub const CREDIT_SOURCE_SCRAP: u8 = 0;
pub const CREDIT_SOURCE_DERRICK_BOUNTY: u8 = 1;

/// One-shot floating credit award FX event (scrap salvage `+$200`/`+$325` or Oil Derrick capture `+$250`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CreditPopupEvent {
    pub pos: [f32; 3],
    pub amount: f32,
    pub player_id: u8,
    pub team: u8,
    pub source: u8,
}

/// Alert kind constants for tactical Space-jump alerts (`FX_KIND_TACTICAL_ALERT`).
pub const ALERT_KIND_DERRICK_CAPTURED: u8 = 0;
pub const ALERT_KIND_ENGINEER_RESPAWNED: u8 = 1;
pub const ALERT_KIND_BUILDING_UNDER_ATTACK: u8 = 2;
pub const ALERT_KIND_UNIT_UNDER_ATTACK: u8 = 3;

/// One-shot tactical alert event for Space jump-to-last-alert UX.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TacticalAlertEvent {
    pub pos: [f32; 3],
    pub alert_kind: u8,
    pub team: u8,
    /// Specific affected player ID (`0..31`), or `NEUTRAL_ID` (`255`) for team-wide alerts.
    pub player_id: u8,
}

/// One-shot warning flare FX event emitted when an Artillery Call or Smoke Barrage is ordered (`FX_KIND_ARTILLERY_FLARE`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ArtilleryFlareEvent {
    pub pos: [f32; 3],
    pub scatter_radius: f32,
    pub warning_sec: f32,
    pub was_visible: bool,
    pub team: u8,
    pub player_id: u8,
    /// `false` (`sub_kind = 0`) for Artillery (`15.0s`), `true` (`sub_kind = 1`) for Smoke (`6.0s`).
    #[serde(default)]
    pub is_smoke: bool,
}

/// How long the sound of a shot stays in [`crate::World::noises`] (1.5 seconds).
pub const NOISE_DURATION_TICKS: u32 = 30;

/// The sound of a weapon. It gives away where the shooter is, but not who it is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Noise {
    /// For the simulation only: nobody may learn this.
    pub shooter_id: u32,
    pub kind: ProjectileKind,
    pub x: f32,
    pub z: f32,
    /// When it was last fired.
    pub tick: u32,
    /// The teams that heard it, but could not see the shooter (bit `t` = team `t`).
    pub heard_by: u32,
}

impl Noise {
    #[inline]
    pub fn is_heard_by(&self, team: u8) -> bool {
        team < 32 && self.heard_by & (1 << team) != 0
    }
}

/// Per-tick queue of fire-and-forget combat, economy, alert, and explosion FX events.
#[derive(Debug, Clone, Default)]
pub struct WorldFxQueue {
    pub shots: Vec<ShotFxEvent>,
    pub bazooka_lasers: Vec<BazookaLaserFxEvent>,
    pub ballistics: Vec<FireBallisticEvent>,
    /// Shells and rockets that came into sight of some teams after their launch: where they are now,
    /// and those teams (bit `t` = team `t`).
    pub sighted_ballistics: Vec<(FireBallisticEvent, u32)>,
    pub impacts: Vec<ImpactEvent>,
    pub unit_deaths: Vec<UnitDeathEvent>,
    pub credit_popups: Vec<CreditPopupEvent>,
    pub alerts: Vec<TacticalAlertEvent>,
    pub artillery_flares: Vec<ArtilleryFlareEvent>,
    /// Player id credited with each enemy building destroyed this tick.
    pub building_kills: Vec<u8>,
    /// Unit index and weapon of each shot, while combat runs.
    pub gunfire: Vec<(usize, ProjectileKind)>,
}

impl WorldFxQueue {
    pub fn clear(&mut self) {
        self.shots.clear();
        self.bazooka_lasers.clear();
        self.ballistics.clear();
        self.sighted_ballistics.clear();
        self.impacts.clear();
        self.unit_deaths.clear();
        self.credit_popups.clear();
        self.alerts.clear();
        self.artillery_flares.clear();
        self.building_kills.clear();
        self.gunfire.clear();
    }
}

/// Instrumentation counters verifying all DESIGN.md mechanics during matches & soak tests.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MechanicsCounters {
    pub fortifies_completed: u64,
    pub tank_crushes: u64,
    pub garrisons_entered: u64,
    pub civilian_collapses: u64,
    pub ejected_infantry: u64,
    pub heli_rockets_fired: u64,
    pub heli_reloads_completed: u64,
    pub friendly_fire_hits: u64,
    pub scrap_spawned: u64,
    pub scrap_collected: u64,
    pub scrap_destroyed: u64,
    pub engineer_respawns: u64,
    pub buildings_constructed: u64,
    pub buildings_destroyed: u64,
    #[serde(default)]
    pub derricks_captured: u64,
    #[serde(default)]
    pub tank_hits_front: [u64; 2],
    #[serde(default)]
    pub tank_hits_side: [u64; 2],
    #[serde(default)]
    pub tank_hits_rear: [u64; 2],
    #[serde(default)]
    pub tank_dmg_front: [f32; 2],
    #[serde(default)]
    pub tank_dmg_side: [f32; 2],
    #[serde(default)]
    pub tank_dmg_rear: [f32; 2],
    #[serde(default)]
    pub spotter_assisted_hits: [u64; 2],
    #[serde(default)]
    pub spotter_assisted_dmg: [f32; 2],
    #[serde(default)]
    pub tank_engaged_ticks: [u64; 2],
    #[serde(default)]
    pub tank_lof_blocked_ticks: [u64; 2],
    #[serde(default)]
    pub build_placements_failed: [u64; 2],
    /// Units lost by team `t` (`0`/`1`), by `UnitKind as usize` and [`KillCause`] `as usize`.
    #[serde(default)]
    pub deaths: [[[u32; KILL_CAUSES]; 4]; 2],
    /// Of `deaths`, the units whose last damage came from their own team (friendly fire).
    #[serde(default)]
    pub friendly_deaths: [[u32; 4]; 2],
}

// ---------------------------------------------------------------------------
// Angle & Deterministic RNG Utilities
// ---------------------------------------------------------------------------

/// Wraps an angle in radians to `[-PI, PI]`.
#[inline]
pub fn wrap_angle(mut rad: f32) -> f32 {
    while rad > PI {
        rad -= TAU;
    }
    while rad < -PI {
        rad += TAU;
    }
    rad
}

/// Moves `current` angle toward `target` by at most `max_delta` radians.
#[inline]
pub fn turn_toward(current: f32, target: f32, max_delta: f32) -> f32 {
    let diff = wrap_angle(target - current);
    if diff.abs() <= max_delta {
        wrap_angle(target)
    } else {
        wrap_angle(current + diff.signum() * max_delta)
    }
}

/// Deterministic SplitMix64 PRNG (platform-independent across native & WASM).
#[derive(Debug, Clone, Copy)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub const fn new(seed: u64) -> Self {
        let s = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self { state: s }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// Returns a float in `[0.0, 1.0)`.
    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) * (1.0 / ((1u32 << 24) as f32))
    }

    /// Returns a float in `[min, max)`.
    #[inline]
    pub fn range_f32(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_f32()
    }
}
