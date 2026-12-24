/**
 * Typed-array views of the simulation's memory. The record layouts, enums and flags come from
 * the Rust simulation (`crates/rts-sim/src/abi.rs`) through `./generated/abi`.
 *
 * All records consist exclusively of 32-bit little-endian words (f32 / u32) with
 * zero implicit padding and zero per-frame JS object allocations.
 */

import {
  ABI_VERSION,
  BUILDING_STRIDE_WORDS,
  BuildingKind,
  COMMAND_RING_CAPACITY,
  COMMAND_RING_HEADER_WORDS,
  COMMAND_STRIDE_WORDS,
  FX_EVENT_STRIDE_WORDS,
  HudWord,
  MAX_BUILDINGS,
  MAX_FX_EVENTS,
  MAX_PROJECTILES,
  MAX_SCRAP,
  MAX_SMOKE_CLOUDS,
  MAX_UNITS,
  PLAYER_HUD_WORDS,
  PROJECTILE_STRIDE_WORDS,
  SCRAP_STRIDE_WORDS,
  SMOKE_CLOUD_STRIDE_WORDS,
  SNAPSHOT_HEADER_WORDS,
  UNIT_STRIDE_WORDS,
} from './generated/abi';
import { DEFAULT_MAP_HEIGHT, DEFAULT_MAP_WIDTH, STARTING_CREDITS } from './generated/balance';
import { DEFAULT_GAME_VARS } from './generated/gameVars';

export * from './generated/abi';
export * from './generated/balance';

/** Radius (tiles) that Engineers with Area-Scrap on collect from. Clients choose this. */
export const AREA_SCRAP_RADIUS = 28;

/** Whether units can garrison it. */
export function isCivilian(kind: BuildingKind): boolean {
  return (
    kind === BuildingKind.CivilianSmall ||
    kind === BuildingKind.CivilianLarge ||
    kind === BuildingKind.CivilianBlock ||
    kind === BuildingKind.CivilianTower
  );
}

const BYTES_PER_WORD = 4;

/** Word offsets of a command record; matches `SimCommand::encode_words` in Rust. */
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

export function packBuildingFlagsSize(
  flagsU16: number,
  fpX: number,
  fpZ: number,
  look: number
): number {
  return (
    ((flagsU16 & 0xffff) | ((fpX & 0xf) << 16) | ((fpZ & 0xf) << 20) | ((look & 0xff) << 24)) >>> 0
  );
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
  off = align8(off + SNAPSHOT_HEADER_WORDS * BYTES_PER_WORD);

  const hudOffset = off;
  off = align8(off + PLAYER_HUD_WORDS * BYTES_PER_WORD);

  const unitsOffset = off;
  off = align8(off + MAX_UNITS * UNIT_STRIDE_WORDS * BYTES_PER_WORD);

  const buildingsOffset = off;
  off = align8(off + MAX_BUILDINGS * BUILDING_STRIDE_WORDS * BYTES_PER_WORD);

  const scrapOffset = off;
  off = align8(off + MAX_SCRAP * SCRAP_STRIDE_WORDS * BYTES_PER_WORD);

  const projectilesOffset = off;
  off = align8(off + MAX_PROJECTILES * PROJECTILE_STRIDE_WORDS * BYTES_PER_WORD);

  const fxEventsOffset = off;
  off = align8(off + MAX_FX_EVENTS * FX_EVENT_STRIDE_WORDS * BYTES_PER_WORD);

  const smokeCloudsOffset = off;
  off = align8(off + MAX_SMOKE_CLOUDS * SMOKE_CLOUD_STRIDE_WORDS * BYTES_PER_WORD);

  const terrainHeightsOffset = off;
  off = align8(off + cells * 4);

  const terrainTypesOffset = off;
  off = align8(off + cells);

  const fowGridOffset = off;
  off = align8(off + cells);

  const cmdHeaderOffset = off;
  off = align8(off + COMMAND_RING_HEADER_WORDS * BYTES_PER_WORD);

  const cmdRingOffset = off;
  off = align8(off + COMMAND_RING_CAPACITY * COMMAND_STRIDE_WORDS * BYTES_PER_WORD);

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
  views.hudF32[HudWord.Credits] = STARTING_CREDITS;
  views.hudF32[HudWord.IncomePerSec] = DEFAULT_GAME_VARS.economy.passive_income;
  views.hudU32[HudWord.UnitCap] = DEFAULT_GAME_VARS.economy.unit_cap;
  views.hudU32[HudWord.WinningTeam] = 255;
  views.hudU32[HudWord.MaxFxEvents] = MAX_FX_EVENTS;
  views.hudF32[HudWord.ArtilleryCooldownSec] = 0;
  views.hudU32[HudWord.ArtilleryCost] = DEFAULT_GAME_VARS.artillery.cost;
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

/** Throws if the loaded WASM module lays out memory differently from this client. */
export function checkAbiVersion(wasmVersion: number): void {
  if (wasmVersion !== ABI_VERSION) {
    const message =
      `The WASM module has ABI version ${wasmVersion}, but this client needs ${ABI_VERSION}. ` +
      'Rebuild it with scripts/build-wasm.sh, or reload without the browser cache.';
    console.error(message);
    throw new Error(message);
  }
}
