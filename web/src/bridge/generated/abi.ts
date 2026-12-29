// Generated from the Rust simulation by crates/rts-sim/tests/client_constants.rs. Do not edit.
// To update: UPDATE_GOLDEN=1 cargo test -p rts-sim --test client_constants

export const ABI_VERSION = 3;
export const SNAPSHOT_HEADER_WORDS = 16;
export const PLAYER_HUD_WORDS = 20;
export const UNIT_STRIDE_WORDS = 12;
export const BUILDING_STRIDE_WORDS = 8;
export const SCRAP_STRIDE_WORDS = 6;
export const PROJECTILE_STRIDE_WORDS = 8;
export const FX_EVENT_STRIDE_WORDS = 8;
export const SMOKE_CLOUD_STRIDE_WORDS = 4;
export const COMMAND_RING_HEADER_WORDS = 4;
export const COMMAND_STRIDE_WORDS = 8;
export const MAX_SMOKE_CLOUDS = 64;
export const MAX_UNITS = 4096;
export const MAX_BUILDINGS = 1024;
export const MAX_SCRAP = 2048;
export const MAX_PROJECTILES = 2048;
export const MAX_FX_EVENTS = 512;
export const COMMAND_RING_CAPACITY = 1024;
export const HELI_AUX_PASSENGERS_SHIFT = 5;

// --- Entity kinds, states and flags ---

export const enum UnitKind {
  Engineer = 0,
  Infantry = 1,
  Tank = 2,
  Helicopter = 3,
}

export const enum UnitFlags {
  None = 0,
  Alive = 0x0001,
  Moving = 0x0002,
  Shooting = 0x0004,
  Fortifying = 0x0008,
  Fortified = 0x0010,
  Stealth = 0x0020,
  Revealed = 0x0040,
  Garrisoned = 0x0080,
  Selected = 0x0100,
  LowAmmo = 0x0200,
  Working = 0x0400,
  AutoRepair = 0x0800,
  AutoScrap = 0x1000,
  HoldFire = 0x2000,
  LofBlocked = 0x4000,
  Docked = 0x8000,
  Suppressed = 0x00010000,
  LightCover = 0x00020000,
  BazookaMode = 0x00040000,
}

export const enum BuildingKind {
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

export const enum BuildingFlags {
  None = 0,
  Alive = 0x0001,
  UnderConstruction = 0x0002,
  Producing = 0x0004,
  ReloadingHeli = 0x0008,
  Ruined = 0x0010,
  Selected = 0x0020,
  Capturing = 0x0040,
  RepairingUnit = 0x0080,
}

export const enum TerrainKind {
  Open = 0,
  Road = 1,
  Forest = 2,
  Cliff = 3,
  Water = 4,
  Bridge = 5,
  Crops = 6,
  FlattenedCrops = 7,
  Ford = 8,
}

export const enum ProjectileKind {
  RifleTracer = 0,
  HeliGunTracer = 1,
  TankShell = 2,
  Bazooka = 3,
  HeliRocket = 4,
  ArtilleryShell = 5,
  SmokeShell = 6,
}

export const enum ProjectileFlags {
  None = 0,
  Active = 0x0001,
  Impacted = 0x0002,
}

export const enum ScrapFlags {
  None = 0,
  Active = 0x01,
  Salvaging = 0x02,
}

export const enum SimFlags {
  None = 0,
  Parallel = 0x0001,
  Paused = 0x0002,
  MatchOver = 0x0008,
}

export const enum FowState {
  Unexplored = 0,
  Shroud = 1,
  Visible = 2,
}

export const enum MatchStatus {
  InProgress = 0,
  Victory = 1,
  Defeat = 2,
  Draw = 3,
}

export const enum FxEventKind {
  ShotTracer = 0,
  ImpactExplosion = 1,
  BuildingCollapse = 2,
  OrdnanceLaunch = 3,
  UnitDeath = 4,
  CreditPopup = 5,
  TacticalAlert = 6,
  ArtilleryFlare = 7,
  MapPing = 8,
  Noise = 9,
  BazookaLaser = 10,
}

// --- Commands ---

export const enum CommandType {
  Noop = 0,
  Move = 1,
  Stop = 3,
  ToggleFortify = 4,
  SelectBox = 5,
  SelectEntity = 6,
  ClearSelection = 7,
  BuildStructure = 8,
  QueueUnit = 9,
  ReturnToHelipad = 10,
  SetCameraBounds = 11,
  SetSimPaused = 12,
  AttackEntity = 14,
  Garrison = 15,
  Ungarrison = 16,
  RepairOrAssist = 17,
  CollectScrap = 18,
  SetEngineerAuto = 19,
  CancelQueue = 20,
  SetRally = 21,
  StartSkirmish = 22,
  SelectBuilding = 23,
  HoldFire = 24,
  RepairUnit = 25,
  RepairAtBuilding = 26,
  EjectDocked = 27,
  ArtilleryCall = 28,
  SmokeCall = 29,
  MapPing = 30,
  LoadTransport = 31,
  UnloadTransport = 32,
}

export const enum CommandFlags {
  None = 0,
  ShiftQueue = 0x0001,
  Additive = 0x0002,
  Subtractive = 0x0004,
  Formation = 0x0008,
}

// --- Word offsets inside each record ---

export const enum HeaderWord {
  AbiVersion = 0,
  Tick = 1,
  SimTimeSec = 2, // f32
  TickDtSec = 3, // f32
  MapWidth = 4,
  MapHeight = 5,
  UnitCount = 6,
  BuildingCount = 7,
  ScrapCount = 8,
  ProjectileCount = 9,
  MaxUnits = 10,
  MaxBuildings = 11,
  MaxScrap = 12,
  MaxProjectiles = 13,
  LastTickMs = 14, // f32
  SimFlags = 15,
}

export const enum HudWord {
  LocalPlayerId = 0,
  LocalTeamId = 1,
  Credits = 2, // f32
  IncomePerSec = 3, // f32
  UnitCount = 4,
  UnitCap = 5,
  MatchStatus = 6, // MATCH_STATUS_*
  WinningTeam = 7, // 255 if none
  EngineerRespawnSec = 8, // f32
  SelectedBuildingId = 9,
  SelectedBuildingQueueLen = 10,
  SelectedBuildingProgress = 11, // f32
  SelectedBuildingQueuePacked0 = 12,
  SelectedBuildingQueuePacked1 = 13,
  FxEventCount = 14,
  MaxFxEvents = 15,
  ArtilleryCooldownSec = 16, // f32 remaining cooldown (0.0 when ready)
  ArtilleryCost = 17, // u32 (1000)
  SmokeCooldownSec = 18, // f32 remaining Smoke Barrage cooldown (0.0 when ready)
  SmokeCloudCount = 19, // u32 active smoke cloud count (0..=64)
}

export const enum UnitWord {
  PosX = 0,
  PosY = 1,
  PosZ = 2,
  VelX = 3,
  VelZ = 4,
  HullHeading = 5,
  TurretHeading = 6,
  HpRatio = 7,
  EntityId = 8,
  MetaPacked = 9,
  Flags = 10,
  HpPacked = 11,
}

export const enum BuildingWord {
  PosX = 0,
  PosY = 1,
  PosZ = 2,
  HpRatio = 3,
  BuildProgress = 4,
  EntityId = 5,
  MetaPacked = 6,
  FlagsSize = 7,
}

export const enum ScrapWord {
  PosX = 0,
  PosY = 1,
  PosZ = 2,
  Rotation = 3,
  EntityId = 4,
  ValuePacked = 5,
}

export const enum ProjectileWord {
  PosX = 0,
  PosY = 1,
  PosZ = 2,
  PrevX = 3,
  PrevY = 4,
  PrevZ = 5,
  MetaPacked = 6,
  AgeSec = 7,
}

export const enum SmokeCloudWord {
  PosX = 0,
  PosZ = 1,
  Radius = 2,
  RemainingSec = 3,
}

export const enum CommandRingHeaderWord {
  WriteIdx = 0,
  ReadIdx = 1,
  Capacity = 2,
  RecordWords = 3,
}

export const enum FxEventWord {
  PosX = 0,
  PosY = 1,
  PosZ = 2,
  EndX = 3,
  EndY = 4,
  EndZ = 5,
  MetaPacked = 6, // fx_kind | (proj_kind << 8) | (team_id << 16)
  ScaleOrAge = 7,
}
