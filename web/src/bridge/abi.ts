/**
 * Zero-copy typed-array ABI matching `/home/rlane/rts/docs/WASM_BRIDGE_ABI.md` (v2)
 * byte-for-byte.
 *
 * All records consist exclusively of 32-bit little-endian words (f32 / u32) with
 * zero implicit padding and zero per-frame JS object allocations.
 */

export const ABI_VERSION = 2;
export const SIM_TICK_HZ = 20;
export const SIM_TICK_DT = 0.05;

export const DEFAULT_MAP_WIDTH = 256;
export const DEFAULT_MAP_HEIGHT = 256;
export const DEFAULT_MAP_CELLS = DEFAULT_MAP_WIDTH * DEFAULT_MAP_HEIGHT;

export const MAX_UNITS = 4096;
export const MAX_BUILDINGS = 1024;
export const MAX_SCRAP = 2048;
export const MAX_PROJECTILES = 2048;
export const MAX_FX_EVENTS = 512;
export const COMMAND_RING_CAPACITY = 1024;

export const SNAPSHOT_HEADER_WORDS = 16;
export const SNAPSHOT_HEADER_BYTES = SNAPSHOT_HEADER_WORDS * 4; // 64 B

export const HUD_WORDS = 20;
export const PLAYER_HUD_WORDS = HUD_WORDS;
export const PLAYER_HUD_BYTES = PLAYER_HUD_WORDS * 4; // 80 B

export const ARTILLERY_COST = 1000;
export const ARTILLERY_COOLDOWN_SEC = 60;
export const ARTILLERY_IMPACT_DELAY_SEC = 15.0;
export const ARTILLERY_WARNING_SEC = ARTILLERY_IMPACT_DELAY_SEC;
export const ARTILLERY_VISIBLE_RADIUS = 11.25;
export const ARTILLERY_SHROUD_RADIUS = 27.0;

export const SMOKE_COST = 500;
export const SMOKE_COOLDOWN_SEC = 30;
export const SMOKE_IMPACT_DELAY_SEC = 6.0;
export const SMOKE_VISIBLE_RADIUS = 11.25;
export const SMOKE_SHROUD_RADIUS = 27.0;
export const SMOKE_CLOUD_RADIUS = 7.0;
export const SMOKE_CLOUD_DURATION_SEC = 25.0;

export const MAX_SMOKE_CLOUDS = 64;
export const SMOKE_CLOUD_STRIDE_WORDS = 4;
export const SMOKE_CLOUD_STRIDE_BYTES = SMOKE_CLOUD_STRIDE_WORDS * 4; // 16 B

export const UNIT_STRIDE_WORDS = 12;
export const UNIT_STRIDE_BYTES = UNIT_STRIDE_WORDS * 4; // 48 B

export const BUILDING_STRIDE_WORDS = 8;
export const BUILDING_STRIDE_BYTES = BUILDING_STRIDE_WORDS * 4; // 32 B

export const SCRAP_STRIDE_WORDS = 6;
export const SCRAP_STRIDE_BYTES = SCRAP_STRIDE_WORDS * 4; // 24 B

export const PROJECTILE_STRIDE_WORDS = 8;
export const PROJECTILE_STRIDE_BYTES = PROJECTILE_STRIDE_WORDS * 4; // 32 B

export const FX_EVENT_STRIDE_WORDS = 8;
export const FX_EVENT_STRIDE_BYTES = FX_EVENT_STRIDE_WORDS * 4; // 32 B

export const COMMAND_RING_HEADER_WORDS = 4;
export const COMMAND_RING_HEADER_BYTES = COMMAND_RING_HEADER_WORDS * 4; // 16 B

export const COMMAND_STRIDE_WORDS = 8;
export const COMMAND_STRIDE_BYTES = COMMAND_STRIDE_WORDS * 4; // 32 B

// --- Enums ---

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
  Suppressed = 0x10000,
}

export const enum BuildingKind {
  Barracks = 0,
  Factory = 1,
  Helipad = 2,
  CivilianSmall = 3,
  CivilianLarge = 4,
  OilDerrick = 5,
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
  Active = 0x0001,
  ImpactedThisTick = 0x0002,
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
}

export const enum ScrapFlags {
  Active = 0x01,
  BeingSalvaged = 0x02,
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

export const enum SimFlags {
  ParallelEnabled = 1 << 0,
  Paused = 1 << 1,
  DemoWorld = 1 << 2,
  MatchOver = 1 << 3,
}

export const enum CommandType {
  Noop = 0,
  Move = 1,
  AttackMove = 2,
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
  ResetDemo = 13,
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
  LocalPlayerId = 0, // u32
  LocalTeamId = 1, // u32
  Credits = 2, // f32
  IncomePerSec = 3, // f32
  UnitCount = 4, // u32
  UnitCap = 5, // u32
  MatchStatus = 6, // u32 (0..3)
  WinningTeam = 7, // u32 (255 = none)
  EngineerRespawnSec = 8, // f32
  SelectedBuildingId = 9, // u32
  SelectedBuildingQueueLen = 10, // u32
  SelectedBuildingProgress = 11, // f32
  SelectedBuildingQueuePacked0 = 12, // u32 (slots 0..3)
  SelectedBuildingQueuePacked1 = 13, // u32 (slots 4..7)
  FxEventCount = 14, // u32
  MaxFxEvents = 15, // u32
  ArtilleryCooldownSec = 16, // f32
  ArtilleryCost = 17, // u32
  SmokeCooldownSec = 18, // f32
  SmokeCloudCount = 19, // u32
}

export const enum SmokeCloudWord {
  PosX = 0, // f32
  PosZ = 1, // f32
  Radius = 2, // f32
  RemainingSec = 3, // f32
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

export const enum FxEventWord {
  PosX = 0, // f32
  PosY = 1, // f32
  PosZ = 2, // f32
  EndX = 3, // f32
  EndY = 4, // f32
  EndZ = 5, // f32
  MetaPacked = 6, // u32: fx_kind | (proj_kind << 8) | (team_id << 16)
  ScaleOrAge = 7, // f32
}

export const enum CommandRingHeaderWord {
  WriteIdx = 0,
  ReadIdx = 1,
  Capacity = 2,
  StrideWords = 3,
}

export const enum CommandWord {
  CmdType = 0,
  SenderFlags = 1,
  TargetEntityId = 2,
  Param0 = 3,
  Arg0 = 4,
  Arg1 = 5,
  Arg2 = 6,
  Arg3 = 7,
}

// --- Packing helpers ---

export function packU8x4(b0: number, b1: number, b2: number, b3: number): number {
  return (
    ((b0 & 0xff) |
      ((b1 & 0xff) << 8) |
      ((b2 & 0xff) << 16) |
      ((b3 & 0xff) << 24)) >>>
    0
  );
}

export function packU16x2(lo: number, hi: number): number {
  return ((lo & 0xffff) | ((hi & 0xffff) << 16)) >>> 0;
}

export function packBuildingFlagsSize(flagsU16: number, fpX: number, fpZ: number): number {
  return ((flagsU16 & 0xffff) | ((fpX & 0xff) << 16) | ((fpZ & 0xff) << 24)) >>> 0;
}

export function packScrapValue(creditsU16: number, srcKind: number, flagsU8: number): number {
  return ((creditsU16 & 0xffff) | ((srcKind & 0xff) << 16) | ((flagsU8 & 0xff) << 24)) >>> 0;
}

export function packProjectileMeta(kind: number, teamId: number, flagsU16: number): number {
  return ((kind & 0xff) | ((teamId & 0xff) << 8) | ((flagsU16 & 0xffff) << 16)) >>> 0;
}

export function packCommandSender(playerId: number, teamId: number, cmdFlagsU16: number): number {
  return ((playerId & 0xff) | ((teamId & 0xff) << 8) | ((cmdFlagsU16 & 0xffff) << 16)) >>> 0;
}

// --- Zero-copy view bundle ---

export interface SnapshotViews {
  readonly backing: ArrayBufferLike;
  readonly isShared: boolean;
  readonly headerU32: Uint32Array;
  readonly headerF32: Float32Array;
  readonly hudU32: Uint32Array;
  readonly hudF32: Float32Array;
  readonly unitsF32: Float32Array;
  readonly unitsU32: Uint32Array;
  readonly buildingsF32: Float32Array;
  readonly buildingsU32: Uint32Array;
  readonly scrapF32: Float32Array;
  readonly scrapU32: Uint32Array;
  readonly projectilesF32: Float32Array;
  readonly projectilesU32: Uint32Array;
  readonly fxEventsF32: Float32Array;
  readonly fxEventsU32: Uint32Array;
  readonly smokeClouds: Float32Array;
  readonly terrainHeights: Float32Array;
  readonly terrainTypes: Uint8Array;
  riverSdf: Float32Array | null;
  readonly fowGrid: Uint8Array;
  readonly cmdHeader: Uint32Array;
  readonly cmdRingU32: Uint32Array;
  readonly cmdRingF32: Float32Array;
}

export interface SnapshotBufferLayout {
  headerOffset: number;
  hudOffset: number;
  unitsOffset: number;
  buildingsOffset: number;
  scrapOffset: number;
  projectilesOffset: number;
  fxEventsOffset: number;
  smokeCloudsOffset: number;
  terrainHeightsOffset: number;
  terrainTypesOffset: number;
  fowGridOffset: number;
  cmdHeaderOffset: number;
  cmdRingOffset: number;
  totalBytes: number;
}

function align8(n: number): number {
  return (n + 7) & ~7;
}

export function computeLocalBufferLayout(
  mapWidth = DEFAULT_MAP_WIDTH,
  mapHeight = DEFAULT_MAP_HEIGHT
): SnapshotBufferLayout {
  const cells = mapWidth * mapHeight;
  let off = 0;

  const headerOffset = off;
  off = align8(off + SNAPSHOT_HEADER_BYTES);

  const hudOffset = off;
  off = align8(off + PLAYER_HUD_BYTES);

  const unitsOffset = off;
  off = align8(off + MAX_UNITS * UNIT_STRIDE_BYTES);

  const buildingsOffset = off;
  off = align8(off + MAX_BUILDINGS * BUILDING_STRIDE_BYTES);

  const scrapOffset = off;
  off = align8(off + MAX_SCRAP * SCRAP_STRIDE_BYTES);

  const projectilesOffset = off;
  off = align8(off + MAX_PROJECTILES * PROJECTILE_STRIDE_BYTES);

  const fxEventsOffset = off;
  off = align8(off + MAX_FX_EVENTS * FX_EVENT_STRIDE_BYTES);

  const smokeCloudsOffset = off;
  off = align8(off + MAX_SMOKE_CLOUDS * SMOKE_CLOUD_STRIDE_BYTES);

  const terrainHeightsOffset = off;
  off = align8(off + cells * 4);

  const terrainTypesOffset = off;
  off = align8(off + cells);

  const fowGridOffset = off;
  off = align8(off + cells);

  const cmdHeaderOffset = off;
  off = align8(off + COMMAND_RING_HEADER_BYTES);

  const cmdRingOffset = off;
  off = align8(off + COMMAND_RING_CAPACITY * COMMAND_STRIDE_BYTES);

  return {
    headerOffset,
    hudOffset,
    unitsOffset,
    buildingsOffset,
    scrapOffset,
    projectilesOffset,
    fxEventsOffset,
    smokeCloudsOffset,
    terrainHeightsOffset,
    terrainTypesOffset,
    fowGridOffset,
    cmdHeaderOffset,
    cmdRingOffset,
    totalBytes: off,
  };
}

export function createLocalSnapshotViews(
  preferShared = true,
  mapWidth = DEFAULT_MAP_WIDTH,
  mapHeight = DEFAULT_MAP_HEIGHT
): SnapshotViews {
  const layout = computeLocalBufferLayout(mapWidth, mapHeight);
  const canUseSAB =
    preferShared &&
    typeof SharedArrayBuffer !== 'undefined' &&
    globalThis.crossOriginIsolated === true;
  const backing: ArrayBufferLike = canUseSAB
    ? new SharedArrayBuffer(layout.totalBytes)
    : new ArrayBuffer(layout.totalBytes);

  const views = attachSnapshotViews(backing, canUseSAB, {
    headerPtr: layout.headerOffset,
    hudPtr: layout.hudOffset,
    unitsPtr: layout.unitsOffset,
    buildingsPtr: layout.buildingsOffset,
    scrapPtr: layout.scrapOffset,
    projectilesPtr: layout.projectilesOffset,
    fxEventsPtr: layout.fxEventsOffset,
    smokeCloudsPtr: layout.smokeCloudsOffset,
    terrainHeightsPtr: layout.terrainHeightsOffset,
    terrainTypesPtr: layout.terrainTypesOffset,
    fowGridPtr: layout.fowGridOffset,
    cmdHeaderPtr: layout.cmdHeaderOffset,
    cmdRingPtr: layout.cmdRingOffset,
    maxUnits: MAX_UNITS,
    maxBuildings: MAX_BUILDINGS,
    maxScrap: MAX_SCRAP,
    maxProjectiles: MAX_PROJECTILES,
    maxFxEvents: MAX_FX_EVENTS,
    mapWidth,
    mapHeight,
    cmdCapacity: COMMAND_RING_CAPACITY,
  });

  // Default local HUD values
  views.hudF32[HudWord.Credits] = 1500;
  views.hudF32[HudWord.IncomePerSec] = 10;
  views.hudU32[HudWord.UnitCap] = 120;
  views.hudU32[HudWord.WinningTeam] = 255;
  views.hudU32[HudWord.MaxFxEvents] = MAX_FX_EVENTS;
  views.hudF32[HudWord.ArtilleryCooldownSec] = 0;
  views.hudU32[HudWord.ArtilleryCost] = ARTILLERY_COST;
  views.hudF32[HudWord.SmokeCooldownSec] = 0;
  views.hudU32[HudWord.SmokeCloudCount] = 0;
  return views;
}

export interface WasmBufferPointers {
  headerPtr: number;
  hudPtr: number;
  unitsPtr: number;
  buildingsPtr: number;
  scrapPtr: number;
  projectilesPtr: number;
  fxEventsPtr: number;
  smokeCloudsPtr?: number;
  terrainHeightsPtr: number;
  terrainTypesPtr: number;
  riverSdfPtr?: number;
  riverSdfLen?: number;
  fowGridPtr: number;
  cmdHeaderPtr: number;
  cmdRingPtr: number;
  maxUnits: number;
  maxBuildings: number;
  maxScrap: number;
  maxProjectiles: number;
  maxFxEvents: number;
  mapWidth: number;
  mapHeight: number;
  cmdCapacity: number;
}

/**
 * Constructs zero-copy TypedArray views directly over either WASM linear memory
 * or a local SharedArrayBuffer/ArrayBuffer using exact ABI v2 pointers.
 */
export function attachSnapshotViews(
  backing: ArrayBufferLike,
  isShared: boolean,
  p: WasmBufferPointers
): SnapshotViews {
  const cells = p.mapWidth * p.mapHeight;
  const maxFx = Math.max(1, p.maxFxEvents || MAX_FX_EVENTS);
  return {
    backing,
    isShared,
    headerU32: new Uint32Array(backing, p.headerPtr, SNAPSHOT_HEADER_WORDS),
    headerF32: new Float32Array(backing, p.headerPtr, SNAPSHOT_HEADER_WORDS),
    hudU32: new Uint32Array(backing, p.hudPtr, PLAYER_HUD_WORDS),
    hudF32: new Float32Array(backing, p.hudPtr, PLAYER_HUD_WORDS),
    unitsF32: new Float32Array(backing, p.unitsPtr, p.maxUnits * UNIT_STRIDE_WORDS),
    unitsU32: new Uint32Array(backing, p.unitsPtr, p.maxUnits * UNIT_STRIDE_WORDS),
    buildingsF32: new Float32Array(backing, p.buildingsPtr, p.maxBuildings * BUILDING_STRIDE_WORDS),
    buildingsU32: new Uint32Array(backing, p.buildingsPtr, p.maxBuildings * BUILDING_STRIDE_WORDS),
    scrapF32: new Float32Array(backing, p.scrapPtr, p.maxScrap * SCRAP_STRIDE_WORDS),
    scrapU32: new Uint32Array(backing, p.scrapPtr, p.maxScrap * SCRAP_STRIDE_WORDS),
    projectilesF32: new Float32Array(
      backing,
      p.projectilesPtr,
      p.maxProjectiles * PROJECTILE_STRIDE_WORDS
    ),
    projectilesU32: new Uint32Array(
      backing,
      p.projectilesPtr,
      p.maxProjectiles * PROJECTILE_STRIDE_WORDS
    ),
    fxEventsF32: new Float32Array(backing, p.fxEventsPtr, maxFx * FX_EVENT_STRIDE_WORDS),
    fxEventsU32: new Uint32Array(backing, p.fxEventsPtr, maxFx * FX_EVENT_STRIDE_WORDS),
    smokeClouds:
      p.smokeCloudsPtr && p.smokeCloudsPtr > 0
        ? new Float32Array(backing, p.smokeCloudsPtr, MAX_SMOKE_CLOUDS * SMOKE_CLOUD_STRIDE_WORDS)
        : new Float32Array(MAX_SMOKE_CLOUDS * SMOKE_CLOUD_STRIDE_WORDS),
    terrainHeights: new Float32Array(backing, p.terrainHeightsPtr, cells),
    terrainTypes: new Uint8Array(backing, p.terrainTypesPtr, cells),
    riverSdf:
      p.riverSdfPtr && p.riverSdfLen && p.riverSdfLen === cells
        ? new Float32Array(backing, p.riverSdfPtr, cells)
        : null,
    fowGrid: new Uint8Array(backing, p.fowGridPtr, cells),
    cmdHeader: new Uint32Array(backing, p.cmdHeaderPtr, COMMAND_RING_HEADER_WORDS),
    cmdRingU32: new Uint32Array(backing, p.cmdRingPtr, p.cmdCapacity * COMMAND_STRIDE_WORDS),
    cmdRingF32: new Float32Array(backing, p.cmdRingPtr, p.cmdCapacity * COMMAND_STRIDE_WORDS),
  };
}
