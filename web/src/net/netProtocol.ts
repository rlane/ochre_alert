/**
 * Binary WebSocket wire protocol codec matching `docs/NET_PROTOCOL.md` (v2)
 * byte-for-byte. All multi-byte numbers are little-endian (`DataView(..., true)`).
 */

import {
  BuildingKind,
  UnitKind,
} from '../bridge/abi';
import { buildingMaxHp, unitVars } from '../bridge/gameVars';
import { isDevServer } from '../buildInfo';
import type { PingKind } from '../renderer/vfx/teamMarks';

export const NET_PROTOCOL_VERSION = 6;
export const DEFAULT_TICK_HZ = 20;
export const MAX_PLAYERS = 32;
export const OMNISCIENT_TEAM = 255;
export const NO_PLAYER = 255;

export const NET_CMD_FLAG_SHIFT_QUEUE = 0x01;

// Client -> Server Opcodes (0x03..0x0C)
export const enum ClientOpcode {
  PlayerCommand = 0x03,
  TeamPing = 0x04,
  TeamDrawStroke = 0x05,
  CameraInterest = 0x06,
  SnapshotAck = 0x07,
  Ping = 0x08,
  Pong = 0x09,
  SetSpectatorView = 0x0a,
  LobbyJson = 0x0b,
  SkirmishReplay = 0x0c,
}

// NetCommand Sub-Opcodes inside 0x03 PlayerCommand (0x01..0x1a)
export const enum NetCommandOpcode {
  Move = 0x01,
  FormationMove = 0x02,
  AttackMove = 0x03,
  AttackEntity = 0x04,
  Stop = 0x05,
  Fortify = 0x06,
  Garrison = 0x07,
  Ungarrison = 0x08,
  BuildOrder = 0x09,
  RepairOrAssist = 0x0a,
  CollectScrap = 0x0b,
  ToggleAutoRepair = 0x0c,
  ToggleAreaCollect = 0x0d,
  HelipadReload = 0x0e,
  QueueUnit = 0x0f,
  CancelQueue = 0x10,
  CancelBuilding = 0x11,
  SetRally = 0x12,
  HoldFire = 0x13,
  RepairUnit = 0x14,
  RepairAtBuilding = 0x15,
  EjectDocked = 0x16,
  ArtilleryCall = 0x17,
  SmokeCall = 0x18,
  LoadTransport = 0x19,
  UnloadTransport = 0x1a,
}

// Server -> Client Opcodes (0x82..0x8F)
export const enum ServerOpcode {
  MatchStart = 0x82,
  FullBaselineSnapshot = 0x83,
  DeltaSnapshot = 0x84,
  TeamPingBroadcast = 0x85,
  TeamDrawBroadcast = 0x86,
  MatchEnded = 0x87,
  Pong = 0x88,
  Ping = 0x89,
  LobbyJson = 0x8a,
  BotThought = 0x8b,
  Error = 0x8f,
}

export interface MapSpec {
  /** Mirrors `MapId::id` in `rts-sim`. */
  id: string;
  /** Lobby `map_type` label; mirrors `SUPPORTED_MAP_TYPES` in `rts-proto`. */
  label: string;
  /** Experimental maps only selectable when served by a dev server (`ochre-env=dev`). */
  devOnly?: boolean;
}

export const SUPPORTED_MAPS: readonly MapSpec[] = [
  { id: 'alpine_village', label: 'Alpine Village' },
  { id: 'urban_desert', label: 'Urban Desert' },
  { id: 'farmland', label: 'Farmland' },
  { id: 'timberline', label: 'Timberline', devOnly: true },
  { id: 'high_rim_basin', label: 'High-Rim Basin', devOnly: true },
  { id: 'industrial_canals', label: 'Industrial Canals', devOnly: true },
  { id: 'red_rock_mesa', label: 'Red-Rock Mesa', devOnly: true },
  { id: 'great_lake', label: 'Great Lake', devOnly: true },
  { id: 'pacific_atoll', label: 'Pacific Atoll', devOnly: true },
];

/** Maps selectable in Skirmish and Host menus for the current runtime environment. */
export function getEnabledMaps(includeDevMaps = isDevServer()): readonly MapSpec[] {
  return includeDevMaps ? SUPPORTED_MAPS : SUPPORTED_MAPS.filter((m) => !m.devOnly);
}

export function getMapSpecByLabel(label: string): MapSpec {
  return SUPPORTED_MAPS.find((m) => m.label === label) ?? SUPPORTED_MAPS[0];
}

export type MapSizeId = 'small' | 'medium' | 'large' | 'huge';

export interface MapSizeSpec {
  id: MapSizeId;
  label: string;
  shortLabel: string;
  width: number;
  height: number;
}

export const SUPPORTED_MAP_SIZES: readonly MapSizeSpec[] = [
  { id: 'small', label: 'Small · 192×192', shortLabel: 'Small (192×192)', width: 192, height: 192 },
  { id: 'medium', label: 'Medium · 256×256', shortLabel: 'Medium (256×256)', width: 256, height: 256 },
  { id: 'large', label: 'Large · 320×320', shortLabel: 'Large (320×320)', width: 320, height: 320 },
  { id: 'huge', label: 'Huge · 384×384', shortLabel: 'Huge (384×384)', width: 384, height: 384 },
] as const;

export function getMapSizeSpec(size?: string): MapSizeSpec {
  return SUPPORTED_MAP_SIZES.find((s) => s.id === size) ?? SUPPORTED_MAP_SIZES[1];
}

export function defaultMapSizeForPlayers(maxPlayers: number): MapSizeId {
  if (maxPlayers <= 2) return 'small';
  if (maxPlayers <= 8) return 'medium';
  if (maxPlayers <= 16) return 'large';
  return 'huge';
}

export function formatMapSizeBadge(
  mapSize?: string,
  mapWidth?: number,
  mapHeight?: number
): string {
  if (mapSize) {
    const spec = SUPPORTED_MAP_SIZES.find((s) => s.id === mapSize);
    if (spec) return spec.label;
  }
  if (mapWidth && mapHeight) {
    const byDims = SUPPORTED_MAP_SIZES.find((s) => s.width === mapWidth && s.height === mapHeight);
    if (byDims) return byDims.label;
    return `${mapWidth}×${mapHeight}`;
  }
  return SUPPORTED_MAP_SIZES[1].label;
}

export interface LobbyListEntry {
  match_id: number;
  match_name: string;
  host_name: string;
  human_count: number;
  disconnected_humans?: number;
  max_players: number;
  team_count: number;
  map_type: string;
  map_size?: MapSizeId;
  map_width?: number;
  map_height?: number;
  in_progress: boolean;
}

export interface LobbyListMessage {
  type: 'lobby_list';
  max_matches: number;
  active_matches: number;
  lobbies: LobbyListEntry[];
}

export type LobbySlotOccupant =
  | { kind: 'human'; client_id: number; name: string }
  | { kind: 'bot'; profile: string }
  | { kind: 'unoccupied' };

export type AssignSlotTarget =
  | { kind: 'human'; client_id: number }
  | { kind: 'bot'; profile: string }
  | { kind: 'unoccupied' };

export interface LobbyDetailSlot {
  slot_index: number;
  team_id: number;
  occupant: LobbySlotOccupant;
}

export interface LobbyHumanInfo {
  client_id: number;
  name: string;
}

export interface LobbyDetailMessage {
  type: 'lobby_detail';
  match_id: number;
  match_name: string;
  host_client_id: number;
  your_client_id: number;
  map_seed: number;
  team_count: number;
  map_type: string;
  map_size?: MapSizeId;
  map_width?: number;
  map_height?: number;
  max_players: number;
  ai_difficulty?: number;
  slots: LobbyDetailSlot[];
  spectators: LobbyHumanInfo[];
  connected_humans: LobbyHumanInfo[];
}

export interface LobbyLeftMessage {
  type: 'lobby_left';
  match_id: number;
  reason: string;
}

export interface LobbyErrorMessage {
  type: 'lobby_error';
  code: string;
  message: string;
}

export interface MatchSessionMessage {
  type: 'match_session';
  match_id: number;
  match_name: string;
  player_id: number;
  team_id: number;
  is_spectator: boolean;
  map_seed: number;
  map_type: string;
  map_size?: MapSizeId;
  map_width?: number;
  map_height?: number;
  reconnect_token: string;
}

export type ServerLobbyJsonMessage =
  | LobbyListMessage
  | ServerInfoMessage
  | LobbyDetailMessage
  | LobbyLeftMessage
  | LobbyErrorMessage
  | MatchSessionMessage
  | SkirmishReplayResultMessage;

/** Answers `SkirmishReplay`. */
export interface SkirmishReplayResultMessage {
  type: 'skirmish_replay_result';
  accepted: boolean;
  /** Why not, or empty. */
  reason: string;
}

/** The first message on every connection. */
export interface ServerInfoMessage {
  type: 'server_info';
  /** Commit the server was built from, ending in `-dirty` if there were uncommitted changes. */
  git_commit: string;
  /** Clients of other commits may play. */
  allow_any_version: boolean;
}

export type ClientLobbyJsonMessage =
  | { type: 'list_lobbies' }
  | {
      type: 'create_match';
      match_name: string;
      max_players: number;
      commander_name: string;
      map_seed?: number;
      team_count?: number;
      map_type?: string;
      map_size?: MapSizeId;
      ai_difficulty?: number;
    }
  | { type: 'join_lobby'; match_id: number; commander_name: string }
  | {
      type: 'rejoin_match';
      match_id: number;
      reconnect_token: string;
      commander_name?: string;
    }
  | { type: 'leave_lobby' }
  | {
      type: 'update_lobby_settings';
      map_seed?: number;
      team_count?: number;
      map_type?: string;
      map_size?: MapSizeId;
      match_name?: string;
      ai_difficulty?: number;
    }
  | { type: 'assign_slot'; slot_index: number; occupant: AssignSlotTarget }
  | { type: 'take_slot'; slot_index: number }
  | { type: 'spectate' }
  | { type: 'start_match' };

// --- Quantization Helpers (Section 2 of NET_PROTOCOL.md) ---

export function quantizeWorldXZ(v: number): number {
  return Math.round(Math.max(0, Math.min(1023.984, v)) * 64.0) & 0xffff;
}

export function dequantizeWorldXZ(q: number): number {
  return (q & 0xffff) / 64.0;
}

export function dequantizeWorldY(q: number): number {
  return q / 64.0;
}

export function dequantizeUnitVel(q: number): number {
  return q / 8.0;
}

export function dequantizeBallisticVel(q: number): number {
  return q / 64.0;
}

export function dequantizeHeading(q: number): number {
  return (q & 0xff) * ((Math.PI * 2) / 256.0);
}

export function dequantizeRatio(q: number): number {
  return (q & 0xff) / 255.0;
}

export function quantizeZoom(z: number): number {
  return Math.round(Math.max(0, Math.min(1023.984, z)) * 64.0) & 0xffff;
}

export function pingKindToCode(kind: PingKind): number {
  switch (kind) {
    case 'attack':
      return 0;
    case 'defend':
      return 1;
    case 'scrap':
      return 2;
    case 'repair':
      return 3;
  }
}

export function pingCodeToKind(code: number): PingKind {
  switch (code) {
    case 0:
      return 'attack';
    case 1:
      return 'defend';
    case 2:
      return 'scrap';
    case 3:
      return 'repair';
    default:
      return 'attack';
  }
}

// --- Low-level Little-Endian Binary Writer & Reader ---

const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder();

export class BinaryWriter {
  private buf: ArrayBuffer;
  private view: DataView;
  private u8: Uint8Array;
  private offset = 0;

  constructor(initialBytes = 256) {
    this.buf = new ArrayBuffer(initialBytes);
    this.view = new DataView(this.buf);
    this.u8 = new Uint8Array(this.buf);
  }

  private ensure(extra: number): void {
    if (this.offset + extra <= this.buf.byteLength) return;
    let nextCap = this.buf.byteLength * 2;
    while (nextCap < this.offset + extra) nextCap *= 2;
    const next = new ArrayBuffer(nextCap);
    new Uint8Array(next).set(this.u8.subarray(0, this.offset));
    this.buf = next;
    this.view = new DataView(this.buf);
    this.u8 = new Uint8Array(this.buf);
  }

  public writeU8(v: number): void {
    this.ensure(1);
    this.view.setUint8(this.offset++, v & 0xff);
  }

  public writeBool(v: boolean): void {
    this.writeU8(v ? 1 : 0);
  }

  public writeU16(v: number): void {
    this.ensure(2);
    this.view.setUint16(this.offset, v & 0xffff, true);
    this.offset += 2;
  }

  public writeU32(v: number): void {
    this.ensure(4);
    this.view.setUint32(this.offset, v >>> 0, true);
    this.offset += 4;
  }

  public writeU64(v: bigint): void {
    this.ensure(8);
    this.view.setBigUint64(this.offset, v, true);
    this.offset += 8;
  }

  public writeF32(v: number): void {
    this.ensure(4);
    this.view.setFloat32(this.offset, v, true);
    this.offset += 4;
  }

  public writeShortString(s: string): void {
    const enc = textEncoder.encode(s).subarray(0, 64);
    this.writeU8(enc.byteLength);
    this.ensure(enc.byteLength);
    this.u8.set(enc, this.offset);
    this.offset += enc.byteLength;
  }

  public writeU32Vec(ids: number[]): void {
    const len = Math.min(65535, ids.length);
    this.writeU16(len);
    for (let i = 0; i < len; i++) {
      this.writeU32(ids[i]);
    }
  }

  public writeByteBlob(bytes: Uint8Array): void {
    this.writeU32(bytes.byteLength);
    this.ensure(bytes.byteLength);
    this.u8.set(bytes, this.offset);
    this.offset += bytes.byteLength;
  }

  public finish(): Uint8Array {
    return this.u8.slice(0, this.offset);
  }
}

export function encodeClientLobbyJson(msg: ClientLobbyJsonMessage): Uint8Array {
  const payload = textEncoder.encode(JSON.stringify(msg));
  const w = new BinaryWriter(5 + payload.byteLength);
  w.writeU8(ClientOpcode.LobbyJson);
  w.writeByteBlob(payload);
  return w.finish();
}

export function encodeSkirmishReplay(recording: Uint8Array): Uint8Array {
  const w = new BinaryWriter(5 + recording.byteLength);
  w.writeU8(ClientOpcode.SkirmishReplay);
  w.writeByteBlob(recording);
  return w.finish();
}

export function decodeServerLobbyJson(r: BinaryReader): ServerLobbyJsonMessage | null {
  if (r.remaining < 4) return null;
  const blob = r.readByteBlob();
  try {
    const parsed = JSON.parse(textDecoder.decode(blob)) as ServerLobbyJsonMessage;
    if (parsed && typeof parsed === 'object' && typeof parsed.type === 'string') {
      return parsed;
    }
  } catch {
    // Ignore malformed JSON frame
  }
  return null;
}

export class BinaryReader {
  private readonly view: DataView;
  private readonly u8: Uint8Array;
  public offset = 0;

  constructor(data: ArrayBuffer | Uint8Array) {
    if (data instanceof Uint8Array) {
      this.u8 = data;
      this.view = new DataView(data.buffer, data.byteOffset, data.byteLength);
    } else {
      this.u8 = new Uint8Array(data);
      this.view = new DataView(data);
    }
  }

  public get remaining(): number {
    return this.u8.byteLength - this.offset;
  }

  public readU8(): number {
    return this.view.getUint8(this.offset++);
  }

  public readI8(): number {
    return this.view.getInt8(this.offset++);
  }

  public readBool(): boolean {
    return this.readU8() !== 0;
  }

  public readU16(): number {
    const v = this.view.getUint16(this.offset, true);
    this.offset += 2;
    return v;
  }

  public readI16(): number {
    const v = this.view.getInt16(this.offset, true);
    this.offset += 2;
    return v;
  }

  public readU32(): number {
    const v = this.view.getUint32(this.offset, true);
    this.offset += 4;
    return v;
  }

  public readU64(): bigint {
    const v = this.view.getBigUint64(this.offset, true);
    this.offset += 8;
    return v;
  }

  public readF32(): number {
    const v = this.view.getFloat32(this.offset, true);
    this.offset += 4;
    return v;
  }

  public readShortString(): string {
    const len = this.readU8();
    const slice = this.u8.subarray(this.offset, this.offset + len);
    this.offset += len;
    return textDecoder.decode(slice);
  }

  public readMessageString(): string {
    const len = this.readU16();
    const slice = this.u8.subarray(this.offset, this.offset + len);
    this.offset += len;
    return textDecoder.decode(slice);
  }

  public readByteBlob(): Uint8Array {
    const len = this.readU32();
    const slice = this.u8.subarray(this.offset, this.offset + len);
    this.offset += len;
    return slice;
  }
}

/**
 * Decodes Section 3.1 FoW RLE stream directly into `outFow` with zero allocations.
 */
export function decodeFowRle(rle: Uint8Array, outFow: Uint8Array, expectedCells: number): void {
  let src = 0;
  let dst = 0;
  const srcLen = rle.length;
  const maxDst = Math.min(expectedCells, outFow.length);

  while (src < srcLen && dst < maxDst) {
    const header = rle[src++];
    const state = (header >>> 6) & 0x03;
    const extended = (header & 0x20) !== 0;
    let runLen: number;
    if (!extended) {
      runLen = (header & 0x1f) + 1;
    } else {
      if (src >= srcLen) break;
      const lo = rle[src++];
      runLen = (((header & 0x1f) << 8) | lo) + 1;
    }
    const end = Math.min(maxDst, dst + runLen);
    outFow.fill(state, dst, end);
    dst = end;
  }
}

// --- Decoded Protocol Structs ---

export interface LobbyPlayerSlot {
  playerId: number;
  teamId: number;
  isAi: boolean;
  isConnected: boolean;
  isSpectator: boolean;
  name: string;
}

export interface MatchStartPayload {
  mapSeed: bigint;
  mapWidth: number;
  mapHeight: number;
  teamCount: number;
  tickHz: number;
  localPlayerId: number;
  localTeamId: number;
  isSpectator: boolean;
  reconnectToken: bigint;
  unitCap: number;
  players: LobbyPlayerSlot[];
  mapId: string;
  /** Encoded map layout to build the terrain from. */
  layout: Uint8Array;
  /** FNV-1a hash of the server's terrain tiles. */
  tileHash: bigint;
}

export interface NetUnitState {
  entityId: number;
  kind: UnitKind;
  teamId: number;
  ownerId: number;
  x: number;
  y: number;
  z: number;
  vx: number;
  vz: number;
  hullHeading: number;
  turretHeading: number;
  hp: number;
  maxHp: number;
  hpRatio: number;
  rockets: number;
  flags: number;
}

export interface NetBuildingState {
  entityId: number;
  kind: BuildingKind;
  teamId: number;
  ownerId: number;
  x: number;
  y: number;
  z: number;
  hp: number;
  maxHp: number;
  hpRatio: number;
  buildProgress: number;
  garrisonCount: number;
  flags: number;
  fpX: number;
  fpZ: number;
  look: number;
}

export interface NetScrapState {
  entityId: number;
  x: number;
  y: number;
  z: number;
  rotation: number;
  credits: number;
  sourceKind: number;
  flags: number;
}

export interface NetPlayerEconomy {
  playerId: number;
  teamId: number;
  credits: number;
  incomePerSec: number;
  unitCount: number;
  unitCap: number;
  engineerRespawnTicks: number;
  buildingCount: number;
  alive: boolean;
}

export interface NetBuildingQueue {
  buildingId: number;
  progress: number;
  queue: UnitKind[];
}

export interface NetShotFxEvent {
  kind: number;
  teamId: number;
  x0: number;
  y0: number;
  z0: number;
  x1: number;
  y1: number;
  z1: number;
}

export interface NetFireBallisticEvent {
  kind: number;
  teamId: number;
  x: number;
  y: number;
  z: number;
  vx: number;
  vy: number;
  vz: number;
}

/** `NetImpactEvent.kind` for a collapsing building; `flags` is `1 | footprintX << 1`. */
export const NET_IMPACT_BUILDING_COLLAPSE = 7;
/** `NetImpactEvent.kind` for a unit's death; `flags` is its `UnitKind`. */
export const NET_IMPACT_UNIT_DEATH = 8;

export interface NetImpactEvent {
  /** A `ProjectileKind`, or one of the `NET_IMPACT_*` values. */
  kind: number;
  x: number;
  y: number;
  z: number;
  radius: number;
  flags: number;
}

export interface NetCreditPopupEvent {
  source: number;
  teamId: number;
  playerId: number;
  x: number;
  y: number;
  z: number;
  amount: number;
}

export interface NetTacticalAlertEvent {
  alertKind: number;
  teamId: number;
  playerId: number;
  x: number;
  y: number;
  z: number;
}

export interface NetNoiseEvent {
  /** `ProjectileKind` */
  kind: number;
  x: number;
  z: number;
}

export interface NetBazookaLaserFxEvent {
  teamId: number;
  progress: number;
  x0: number;
  y0: number;
  z0: number;
  x1: number;
  y1: number;
  z1: number;
}

export interface NetArtilleryFlareEvent {
  teamId: number;
  playerId: number;
  x: number;
  y: number;
  z: number;
  scatterRadius: number;
  isVisible: boolean;
  /** `0` = Artillery Barrage, `1` = Smoke Barrage */
  strikeKind: number;
}

export interface NetTeamPingEvent {
  playerId: number;
  teamId: number;
  x: number;
  z: number;
  kind: PingKind;
  tick: number;
}

export interface NetTeamDrawEvent {
  playerId: number;
  teamId: number;
  strokeId: number;
  tick: number;
  coords: number[];
}

export function readQuantizedUnit(r: BinaryReader): NetUnitState {
  const entityId = r.readU32();
  const kind = r.readU8() as UnitKind;
  const teamId = r.readU8();
  const ownerId = r.readU8();
  const x = dequantizeWorldXZ(r.readU16());
  const z = dequantizeWorldXZ(r.readU16());
  const y = dequantizeWorldY(r.readI16());
  const vx = dequantizeUnitVel(r.readI8());
  const vz = dequantizeUnitVel(r.readI8());
  const hullHeading = dequantizeHeading(r.readU8());
  const turretHeading = dequantizeHeading(r.readU8());
  const hp = r.readU16();
  const flags = r.readU16();
  const rockets = r.readU8();
  const maxHp = Math.max(unitVars(kind).max_hp, hp, 1);
  return {
    entityId,
    kind,
    teamId,
    ownerId,
    x,
    y,
    z,
    vx,
    vz,
    hullHeading,
    turretHeading,
    hp,
    maxHp,
    hpRatio: Math.min(1, hp / maxHp),
    rockets,
    flags,
  };
}

export function readQuantizedBuilding(r: BinaryReader): NetBuildingState {
  const entityId = r.readU32();
  const kind = r.readU8() as BuildingKind;
  const teamId = r.readU8();
  const ownerId = r.readU8();
  const x = dequantizeWorldXZ(r.readU16());
  const z = dequantizeWorldXZ(r.readU16());
  const y = dequantizeWorldY(r.readI16());
  const hp = r.readU16();
  const buildProgress = dequantizeRatio(r.readU8());
  const garrisonCount = r.readU8();
  const flags = r.readU16();
  const fpX = r.readU8();
  const fpZ = r.readU8();
  const look = r.readU8();
  const maxHp = Math.max(buildingMaxHp(kind), hp, 1);
  return {
    entityId,
    kind,
    teamId,
    ownerId,
    x,
    y,
    z,
    hp,
    maxHp,
    hpRatio: Math.min(1, hp / maxHp),
    buildProgress,
    garrisonCount,
    flags,
    fpX,
    fpZ,
    look,
  };
}

export function readQuantizedScrap(r: BinaryReader): NetScrapState {
  const entityId = r.readU32();
  const x = dequantizeWorldXZ(r.readU16());
  const y = dequantizeWorldY(r.readI16());
  const z = dequantizeWorldXZ(r.readU16());
  const rotation = dequantizeHeading(r.readU8());
  const credits = r.readU16();
  const sourceKind = r.readU8();
  const flags = r.readU8();
  return { entityId, x, y, z, rotation, credits, sourceKind, flags };
}

/** Tiles listed as runs of consecutive ones. */
export function readTileRuns(r: BinaryReader): number[] {
  const tiles: number[] = [];
  const count = r.readU16();
  for (let i = 0; i < count; i++) {
    const start = r.readU32();
    const len = r.readU16();
    for (let tile = start; tile < start + len; tile++) tiles.push(tile);
  }
  return tiles;
}

export function readPlayerEconomy(r: BinaryReader): NetPlayerEconomy {
  const playerId = r.readU8();
  const teamId = r.readU8();
  const credits = r.readU32();
  const incomePerSec = r.readU16() / 10.0;
  const unitCount = r.readU16();
  const unitCap = r.readU16();
  const engineerRespawnTicks = r.readU16();
  const buildingCount = r.readU8();
  const alive = r.readBool();
  return {
    playerId,
    teamId,
    credits,
    incomePerSec,
    unitCount,
    unitCap,
    engineerRespawnTicks,
    buildingCount,
    alive,
  };
}

export function readBuildingQueue(r: BinaryReader): NetBuildingQueue {
  const buildingId = r.readU32();
  const progress = dequantizeRatio(r.readU8());
  const qLen = r.readU8();
  const queue: UnitKind[] = [];
  for (let i = 0; i < qLen; i++) {
    queue.push(r.readU8());
  }
  return { buildingId, progress, queue };
}
