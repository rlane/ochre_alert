import { getDefaultGameServerHost, resolveGameServerUrl } from './serverUrl';
import { commitOf, hasUncommittedChanges, versionedServerUrl, versionProblem } from './serverVersion';
import {
  ABI_VERSION,
  BUILDING_FOOTPRINTS,
  BUILDING_STRIDE_WORDS,
  BuildingFlags,
  BuildingKind,
  BuildingWord,
  DEFAULT_MAP_HEIGHT,
  DEFAULT_MAP_WIDTH,
  HeaderWord,
  HudWord,
  MAX_SMOKE_CLOUDS,
  PROJECTILE_STRIDE_WORDS,
  ProjectileFlags,
  ProjectileKind,
  ProjectileWord,
  SCRAP_STRIDE_WORDS,
  SIM_TICK_DT,
  SMOKE_CLOUD_STRIDE_WORDS,
  ScrapWord,
  SmokeCloudWord,
  TANK_SHELL_GRAVITY,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
  createLocalSnapshotViews,
  packBuildingFlagsSize,
  packProjectileMeta,
  packScrapValue,
  packU16x2,
  packU8x4,
  type SnapshotViews,
  TerrainKind,
} from '../bridge/abi';
import type { BotThought } from '../bridge/aiCatalog';
import { showFlattenedCrops } from '../bridge/flattenedCrops';
import type { CommandSink, GameCommand } from '../bridge/gameCommand';
import type { ProductionQueueItem } from '../bridge/production';
import type { PlayerHudTelemetry } from '../bridge/simBridge';
import type { PingKind } from '../renderer/vfx/teamMarks';
import { toWireCommands } from './commandWire';
import {
  BinaryReader,
  BinaryWriter,
  ClientOpcode,
  NET_CMD_FLAG_SHIFT_QUEUE,
  NetCommandOpcode,
  ServerOpcode,
  decodeFowRle,
  decodeServerLobbyJson,
  dequantizeBallisticVel,
  dequantizeHeading,
  dequantizeRatio,
  dequantizeUnitVel,
  dequantizeWorldXZ,
  dequantizeWorldY,
  encodeClientLobbyJson,
  pingCodeToKind,
  pingKindToCode,
  quantizeWorldXZ,
  quantizeZoom,
  readBuildingQueue,
  readPlayerEconomy,
  readQuantizedBuilding,
  readQuantizedScrap,
  readQuantizedUnit,
  readTileRuns,
  NET_IMPACT_BUILDING_COLLAPSE,
  type ClientLobbyJsonMessage,
  type LobbyDetailMessage,
  type LobbyErrorMessage,
  type LobbyLeftMessage,
  type LobbyListMessage,
  type LobbyPlayerSlot,
  type MatchSessionMessage,
  type ServerInfoMessage,
  type MatchStartPayload,
  type NetArtilleryFlareEvent,
  type NetBazookaLaserFxEvent,
  type NetBuildingState,
  type NetCreditPopupEvent,
  type NetFireBallisticEvent,
  type NetImpactEvent,
  type NetNoiseEvent,
  type NetScrapState,
  type NetShotFxEvent,
  type NetTacticalAlertEvent,
  type NetTeamDrawEvent,
  type NetTeamPingEvent,
  type NetUnitState,
} from './netProtocol';

export type ConnectionPhase =
  | 'DISCONNECTED'
  | 'CONNECTING'
  | 'LOBBY'
  | 'IN_MATCH'
  | 'RECONNECTING';

export type LobbyServerStatus = 'connecting' | 'connected' | 'offline' | 'incompatible';

/** How often the lobby looks again for a server of its version. */
const VERSION_RETRY_MS = 10_000;
/** After this many attempts, a second apart, a match counts as lost. */
const MAX_VERSION_SEARCHES_IN_MATCH = 10;

export interface NetClientCallbacks {
  onPhaseChange?: (phase: ConnectionPhase, detail?: string) => void;
  onServerStatus?: (status: LobbyServerStatus) => void;
  /** No server of this version was found. The lobby keeps looking, but a match is lost. */
  onIncompatibleServer?: (message: string, wasInMatch: boolean) => void;
  /** Connected to a server of this version, but the host runs another one by default. */
  onOtherVersionIsDefault?: () => void;
  onLobbyList?: (list: LobbyListMessage) => void;
  onLobbyDetail?: (detail: LobbyDetailMessage) => void;
  onLobbyLeft?: (left: LobbyLeftMessage) => void;
  onLobbyError?: (err: LobbyErrorMessage) => void;
  onMatchSession?: (session: MatchSessionMessage) => void;
  onMatchStart?: (start: MatchStartPayload) => void;
  /** The whole world state was replaced (join, reconnect or spectator view switch). */
  onBaseline?: () => void;
  onShotFx?: (fx: NetShotFxEvent) => void;
  onImpact?: (impact: NetImpactEvent) => void;
  onCreditPopup?: (popup: NetCreditPopupEvent) => void;
  onTacticalAlert?: (alert: NetTacticalAlertEvent) => void;
  onArtilleryFlare?: (flare: NetArtilleryFlareEvent) => void;
  /** Gunfire that the player's team hears but does not see. */
  onNoise?: (noise: NetNoiseEvent) => void;
  /** Crimson laser aiming beams from bazooka-mode infantry. */
  onBazookaLaserFx?: (fx: NetBazookaLaserFxEvent) => void;
  onTeamPing?: (ping: NetTeamPingEvent) => void;
  onTeamDraw?: (draw: NetTeamDrawEvent) => void;
  onBotThought?: (thought: BotThought) => void;
  onMatchEnded?: (winnerTeam: number) => void;
  onEconomy?: (telemetry: Partial<PlayerHudTelemetry>) => void;
  onProductionQueues?: (queues: Map<number, ProductionQueueItem[]>) => void;
  onError?: (msg: string) => void;
}

interface InterpUnitSlot {
  prevX: number;
  prevY: number;
  prevZ: number;
  prevHull: number;
  prevTurret: number;
  renderX: number;
  renderY: number;
  renderZ: number;
  renderHull: number;
  renderTurret: number;
  cur: NetUnitState;
  lastUpdateMs: number;
  interpDurMs: number;
}

function lerpAngle(a: number, b: number, t: number): number {
  let diff = b - a;
  while (diff > Math.PI) diff -= Math.PI * 2;
  while (diff < -Math.PI) diff += Math.PI * 2;
  return a + diff * t;
}

function buildingCollisionHeight(kind: BuildingKind): number {
  switch (kind) {
    case BuildingKind.Factory:
    case BuildingKind.OilDerrick:
      return 6.0;
    case BuildingKind.Barracks:
    case BuildingKind.CivilianLarge:
      return 5.0;
    case BuildingKind.CivilianBlock:
      return 6.0;
    case BuildingKind.CivilianTower:
      return 9.0;
    case BuildingKind.Helipad:
    case BuildingKind.CivilianSmall:
    default:
      return 4.2;
  }
}

/**
 * Exact 2D swept segment-vs-AABB intersection returning earliest hit parameter `t` in `[0, 1]`,
 * matching `rts-sim/src/combat/geometry.rs::seg_aabb_hit_2d`.
 */
function segAabbHit2D(
  x0: number,
  z0: number,
  dx: number,
  dz: number,
  minX: number,
  maxX: number,
  minZ: number,
  maxZ: number
): number | null {
  let tMin = 0.0;
  let tMax = 1.0;

  if (Math.abs(dx) < 1e-6) {
    if (x0 < minX || x0 > maxX) return null;
  } else {
    const inv = 1.0 / dx;
    let t1 = (minX - x0) * inv;
    let t2 = (maxX - x0) * inv;
    if (t1 > t2) {
      const tmp = t1;
      t1 = t2;
      t2 = tmp;
    }
    if (t1 > tMin) tMin = t1;
    if (t2 < tMax) tMax = t2;
    if (tMin > tMax) return null;
  }

  if (Math.abs(dz) < 1e-6) {
    if (z0 < minZ || z0 > maxZ) return null;
  } else {
    const inv = 1.0 / dz;
    let t1 = (minZ - z0) * inv;
    let t2 = (maxZ - z0) * inv;
    if (t1 > t2) {
      const tmp = t1;
      t1 = t2;
      t2 = tmp;
    }
    if (t1 > tMin) tMin = t1;
    if (t2 < tMax) tMax = t2;
    if (tMin > tMax) return null;
  }

  return tMin >= 0.0 && tMin <= 1.0 ? tMin : null;
}

function pointToSegDistSq2D(
  px: number,
  pz: number,
  ax: number,
  az: number,
  bx: number,
  bz: number
): number {
  const dx = bx - ax;
  const dz = bz - az;
  const len2 = dx * dx + dz * dz;
  if (len2 < 1e-6) {
    const ex = px - ax;
    const ez = pz - az;
    return ex * ex + ez * ez;
  }
  const t = Math.max(0, Math.min(1, ((px - ax) * dx + (pz - az) * dz) / len2));
  const cx = ax + dx * t;
  const cz = az + dz * t;
  const ex = px - cx;
  const ez = pz - cz;
  return ex * ex + ez * ez;
}

interface ActiveBallistic {
  kind: number;
  teamId: number;
  x: number;
  y: number;
  z: number;
  prevX: number;
  prevY: number;
  prevZ: number;
  vx: number;
  vy: number;
  vz: number;
  age: number;
  maxAge: number;
}

/**
 * Authoritative Multiplayer WebSocket Client implementing `docs/NET_PROTOCOL.md` (v1)
 * byte-for-byte with:
 * - Zero-copy SnapshotViews output (reuses the exact same WebGL2 instanced renderer!)
 * - Smooth ~85 ms entity interpolation + client-side fire-and-forget ballistic stepping
 * - FullBaselineSnapshot (RLE FoW + entities + economy + queues) & dirty-masked DeltaSnapshot
 * - Automatic mid-match reconnection using `u64` `reconnect_token` + baseline restoration
 * - Camera frustum interest reporting, spectator team view switching, & team pings/drawings
 */
export class NetClient implements CommandSink {
  public views: SnapshotViews;
  /** Tiles of flattened crops that the server told of. */
  private flattenedCrops: number[] = [];
  public phase: ConnectionPhase = 'DISCONNECTED';
  public serverUrl = resolveGameServerUrl(getDefaultGameServerHost());
  public serverStatus: LobbyServerStatus = 'offline';
  public playerName = 'Commander';
  public localPlayerId = 0;
  public localTeamId = 0;
  public reconnectToken = 0n;
  public activeMatchId = 0;
  public activeMatchName = '';
  public rttMs = 0;
  public lastAckedTick = 0;
  public baselineCount = 0;
  public deltaCount = 0;

  private ws: WebSocket | null = null;
  /** The server on the open connection runs the same version as this client. */
  private isServerChecked = false;
  /**
   * Whether to connect to the address of this version. A host that runs several versions side by
   * side has its default one at the plain address.
   */
  private useVersionedUrl = false;
  /** Why the server at the plain address is unsuitable, until a suitable one is found. */
  private versionMismatch: string | null = null;
  private failedVersionSearches = 0;
  private readonly callbacks: NetClientCallbacks;
  private reconnectAttempts = 0;
  private reconnectTimer: number | null = null;
  private lobbyRetryTimer: number | null = null;
  private lobbyAutoRetry = false;
  private pendingRejoin: {
    matchId: number;
    reconnectToken: string;
    commanderName?: string;
  } | null = null;
  private pingTimer: number | null = null;
  private intentionalDisconnect = false;
  private clientSeq = 1;
  private nextStrokeId = 1;

  // Entity mirrors keyed by entityId
  private readonly units = new Map<number, InterpUnitSlot>();
  private readonly buildings = new Map<number, NetBuildingState>();
  private readonly scrap = new Map<number, NetScrapState>();
  private readonly selectedIds = new Set<number>();
  private readonly queues = new Map<number, ProductionQueueItem[]>();
  private readonly activeBallistics: ActiveBallistic[] = [];
  private readonly sentCommandLog: Array<{
    tick: number;
    seq: number;
    opcode: number;
    shiftQueue: boolean;
  }> = [];
  private lastMapSeed = 0;
  private lastMapId = 'alpine_village';
  private lastMatchTeamCount = 0;
  private lastMatchPlayerCount = 0;
  private lastMatchPlayers: LobbyPlayerSlot[] = [];
  private avgDeltaIntervalMs = 65;
  private lastDeltaArrivalMs = 0;
  private lastStepWallMs = 0;

  // Rolling 1.0-second WebSocket RX/TX bandwidth buckets (20 × 50ms slots, zero per-frame alloc)
  private static readonly BW_BUCKET_MS = 50;
  private static readonly BW_BUCKET_COUNT = 20;
  private readonly bwRxBuckets = new Uint32Array(NetClient.BW_BUCKET_COUNT);
  private readonly bwTxBuckets = new Uint32Array(NetClient.BW_BUCKET_COUNT);
  private bwLastSlot = 0;

  /** `getClientBuild` returns the commit that this client was built from. */
  constructor(
    callbacks: NetClientCallbacks = {},
    private readonly getClientBuild: () => string | null = () => null
  ) {
    this.callbacks = callbacks;
    this.views = createLocalSnapshotViews(true);
    this.views.headerU32[HeaderWord.AbiVersion] = ABI_VERSION;
    this.views.headerF32[HeaderWord.TickDtSec] = SIM_TICK_DT;
    this.views.headerU32[HeaderWord.MapWidth] = DEFAULT_MAP_WIDTH;
    this.views.headerU32[HeaderWord.MapHeight] = DEFAULT_MAP_HEIGHT;
  }

  /**
   * Connects to the multi-match lobby server using the `0x0B`/`0x8A` LobbyJson protocol
   * with automatic 1-second retry whenever offline (no manual Connect button required!).
   */
  public connectLobbyServer(url: string): void {
    this.lobbyAutoRetry = true;
    this.intentionalDisconnect = false;

    // Keep existing open/connecting socket if targeting the exact same server URL
    if (
      this.serverUrl === url &&
      this.ws &&
      (this.ws.readyState === WebSocket.OPEN || this.ws.readyState === WebSocket.CONNECTING)
    ) {
      if (this.isServerChecked && this.ws.readyState === WebSocket.OPEN) {
        this.setServerStatus('connected');
        this.sendLobbyJson({ type: 'list_lobbies' });
      }
      return;
    }

    this.serverUrl = url;
    this.forgetServerVersion();
    this.openLobbySocket(url, false);
  }

  private openLobbySocket(url: string, isRetry: boolean): void {
    this.clearLobbyRetryTimer();
    this.closeSocketOnly();
    if (!isRetry) {
      this.setServerStatus('connecting');
    }

    try {
      const commit = commitOf(this.getClientBuild());
      const isVersioned = this.useVersionedUrl && commit !== null;
      const ws = new WebSocket(isVersioned ? versionedServerUrl(url, commit) : url);
      ws.binaryType = 'arraybuffer';
      this.ws = ws;

      ws.onopen = () => {
        if (this.ws !== ws) return;
        this.reconnectAttempts = 0;
        this.isServerChecked = false;
      };

      ws.onmessage = (ev: MessageEvent) => {
        if (ev.data instanceof ArrayBuffer) {
          this.recordRxBytes(ev.data.byteLength);
          this.handleBinaryMessage(ev.data);
        } else if (typeof Blob !== 'undefined' && ev.data instanceof Blob) {
          this.recordRxBytes(ev.data.size);
        } else if (typeof ev.data === 'string') {
          this.recordRxBytes(ev.data.length);
        }
      };

      ws.onerror = () => {
        // Silent in auto-retry directory mode; onclose schedules the 1s retry cleanly
      };

      ws.onclose = () => {
        if (this.ws === ws) {
          this.ws = null;
        }
        this.stopPingLoop();
        if (this.useVersionedUrl && !this.isServerChecked) {
          this.useVersionedUrl = false;
          if (this.versionMismatch !== null) {
            this.handleMissingVersion(this.versionMismatch);
            return;
          }
        }
        this.setServerStatus('offline');
        if (this.intentionalDisconnect) {
          this.setPhase('DISCONNECTED');
          return;
        }
        if (
          (this.phase === 'IN_MATCH' || this.phase === 'RECONNECTING') &&
          this.reconnectToken !== 0n
        ) {
          this.scheduleReconnect();
          return;
        }
        this.setPhase('DISCONNECTED', 'Offline · retrying');
        if (this.lobbyAutoRetry) {
          this.scheduleLobbyRetry();
        }
      };
    } catch {
      this.setServerStatus('offline');
      if (
        (this.phase === 'IN_MATCH' || this.phase === 'RECONNECTING') &&
        this.reconnectToken !== 0n
      ) {
        this.scheduleReconnect();
        return;
      }
      this.setPhase('DISCONNECTED', 'Offline · retrying');
      if (this.lobbyAutoRetry) {
        this.scheduleLobbyRetry();
      }
    }
  }

  /**
   * Connects (or reuses an open lobby socket) and sends `0x0B rejoin_match` to seamlessly
   * restore an active match session after a browser refresh or mid-match reconnect.
   */
  public rejoinMatch(
    url: string,
    matchId: number,
    reconnectToken: string,
    commanderName?: string,
    matchName?: string
  ): void {
    this.clearLobbyRetryTimer();
    this.clearReconnectTimer();
    this.intentionalDisconnect = false;
    this.lobbyAutoRetry = false;
    this.activeMatchId = matchId;
    if (matchName) {
      this.activeMatchName = matchName;
    }
    if (commanderName) {
      this.playerName = commanderName;
    }
    try {
      this.reconnectToken = BigInt(reconnectToken);
    } catch {
      this.reconnectToken = 0n;
    }

    if (this.serverUrl === url && this.isServerChecked && this.isSocketOpen()) {
      this.pendingRejoin = null;
      this.sendLobbyJson({
        type: 'rejoin_match',
        match_id: matchId,
        reconnect_token: reconnectToken,
        ...(commanderName ? { commander_name: commanderName } : {}),
      });
      return;
    }

    if (this.serverUrl !== url) this.forgetServerVersion();
    this.serverUrl = url;
    this.pendingRejoin = { matchId, reconnectToken, commanderName };
    if (this.ws && this.ws.readyState === WebSocket.CONNECTING) {
      return;
    }
    this.openLobbySocket(url, false);
  }

  /** Goes on with a new connection if the server runs the same version as this client. */
  private greetServer(info: ServerInfoMessage | null): void {
    const clientBuild = this.getClientBuild();
    const problem = versionProblem(info, clientBuild);
    if (problem) {
      this.closeSocketOnly();
      if (this.useVersionedUrl || commitOf(clientBuild) === null) {
        this.useVersionedUrl = false;
        this.handleMissingVersion(problem);
      } else {
        this.versionMismatch = problem;
        this.useVersionedUrl = true;
        this.openLobbySocket(this.serverUrl, true);
      }
      return;
    }
    this.versionMismatch = null;
    this.failedVersionSearches = 0;
    if (hasUncommittedChanges(info?.git_commit) || hasUncommittedChanges(clientBuild)) {
      console.warn(
        `The server or this client has uncommitted changes, so they may differ (server ${info?.git_commit}, client ${clientBuild}).`
      );
    }
    this.isServerChecked = true;
    this.setServerStatus('connected');
    this.startPingLoop();
    if (this.useVersionedUrl) this.callbacks.onOtherVersionIsDefault?.();
    if (this.pendingRejoin) {
      const req = this.pendingRejoin;
      this.pendingRejoin = null;
      this.sendLobbyJson({
        type: 'rejoin_match',
        match_id: req.matchId,
        reconnect_token: req.reconnectToken,
        ...(req.commanderName ? { commander_name: req.commanderName } : {}),
      });
      return;
    }
    if (this.phase === 'RECONNECTING' && this.activeMatchId > 0 && this.reconnectToken !== 0n) {
      this.sendLobbyJson({
        type: 'rejoin_match',
        match_id: this.activeMatchId,
        reconnect_token: this.reconnectToken.toString(),
        ...(this.playerName ? { commander_name: this.playerName } : {}),
      });
      return;
    }
    if (this.phase !== 'IN_MATCH') {
      this.setPhase('LOBBY', 'Connected');
    }
    this.sendLobbyJson({ type: 'list_lobbies' });
  }

  private forgetServerVersion(): void {
    this.useVersionedUrl = false;
    this.versionMismatch = null;
    this.failedVersionSearches = 0;
  }

  /** The host has no server of this version, at least not now. */
  private handleMissingVersion(problem: string): void {
    this.versionMismatch = null;
    this.failedVersionSearches++;
    const wasInMatch = this.phase === 'IN_MATCH' || this.phase === 'RECONNECTING';
    if (wasInMatch && this.failedVersionSearches < MAX_VERSION_SEARCHES_IN_MATCH) {
      this.scheduleReconnect(); // Its server may just be restarting.
      return;
    }
    if (wasInMatch || !this.lobbyAutoRetry) {
      this.disconnect(true);
    } else {
      if (this.serverStatus !== 'incompatible') this.setServerStatus('offline');
      this.setPhase('DISCONNECTED', 'Different version · retrying');
      this.scheduleLobbyRetry(VERSION_RETRY_MS);
    }
    this.setServerStatus('incompatible');
    this.callbacks.onIncompatibleServer?.(problem, wasInMatch);
  }

  private scheduleLobbyRetry(delayMs = 1000): void {
    this.clearLobbyRetryTimer();
    this.lobbyRetryTimer = window.setTimeout(() => {
      this.lobbyRetryTimer = null;
      if (!this.lobbyAutoRetry || this.intentionalDisconnect) return;
      if (this.ws && (this.ws.readyState === WebSocket.OPEN || this.ws.readyState === WebSocket.CONNECTING)) {
        return;
      }
      this.openLobbySocket(this.serverUrl, true);
    }, delayMs);
  }

  private clearLobbyRetryTimer(): void {
    if (this.lobbyRetryTimer !== null) {
      window.clearTimeout(this.lobbyRetryTimer);
      this.lobbyRetryTimer = null;
    }
  }

  /**
   * Stops background 1s lobby auto-retry when switching away from Host/Join Multiplayer tabs
   * or closing the lobby (never disrupts an active live `IN_MATCH` or `RECONNECTING` connection).
   */
  public stopLobbyAutoConnect(): void {
    this.lobbyAutoRetry = false;
    this.clearLobbyRetryTimer();
    if (this.phase !== 'IN_MATCH' && this.phase !== 'RECONNECTING') {
      this.intentionalDisconnect = true;
      this.pendingRejoin = null;
      this.closeSocketOnly();
      this.setServerStatus('offline');
      this.setPhase('DISCONNECTED');
    }
  }

  public sendLobbyJson(msg: ClientLobbyJsonMessage): boolean {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
      return false;
    }
    this.sendRaw(encodeClientLobbyJson(msg));
    return true;
  }

  public isSocketOpen(): boolean {
    return Boolean(this.ws && this.ws.readyState === WebSocket.OPEN);
  }

  /**
   * Simulates an abrupt network drop (keeps reconnectToken intact so automatic
   * mid-match reconnection triggers immediately!). Useful for verification tests.
   */
  public simulateNetworkDrop(): void {
    this.intentionalDisconnect = false;
    if (this.ws) {
      this.ws.close();
    }
  }

  public disconnect(clearToken = true): void {
    this.intentionalDisconnect = true;
    this.lobbyAutoRetry = false;
    this.pendingRejoin = null;
    this.clearLobbyRetryTimer();
    this.clearReconnectTimer();
    if (clearToken) {
      this.reconnectToken = 0n;
      this.activeMatchId = 0;
      this.activeMatchName = '';
    }
    this.closeSocketOnly();
    this.setServerStatus('offline');
    this.setPhase('DISCONNECTED');
  }

  private clearReconnectTimer(): void {
    if (this.reconnectTimer !== null) {
      window.clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
  }

  private closeSocketOnly(): void {
    this.stopPingLoop();
    this.resetBandwidthWindow();
    this.isServerChecked = false;
    if (this.ws) {
      this.ws.onopen = null;
      this.ws.onclose = null;
      this.ws.onerror = null;
      this.ws.onmessage = null;
      try {
        this.ws.close();
      } catch {
        // ignore
      }
      this.ws = null;
    }
  }

  private scheduleReconnect(): void {
    this.clearReconnectTimer();
    this.reconnectAttempts++;
    const label = this.activeMatchName
      ? `Reconnecting to ${this.activeMatchName}…`
      : 'Reconnecting to match…';
    this.setPhase('RECONNECTING', label);
    this.reconnectTimer = window.setTimeout(() => {
      this.reconnectTimer = null;
      if (this.intentionalDisconnect || this.reconnectToken === 0n) return;
      this.pendingRejoin = {
        matchId: this.activeMatchId,
        reconnectToken: this.reconnectToken.toString(),
        commanderName: this.playerName,
      };
      this.openLobbySocket(this.serverUrl, true);
    }, 1000);
  }

  private setServerStatus(status: LobbyServerStatus): void {
    if (this.serverStatus === status) return;
    this.serverStatus = status;
    this.callbacks.onServerStatus?.(status);
  }

  private setPhase(phase: ConnectionPhase, detail?: string): void {
    this.phase = phase;
    this.callbacks.onPhaseChange?.(phase, detail);
  }

  private startPingLoop(): void {
    this.stopPingLoop();
    this.pingTimer = window.setInterval(() => {
      if (this.ws?.readyState === WebSocket.OPEN) {
        const w = new BinaryWriter(16);
        w.writeU8(ClientOpcode.Ping);
        w.writeU64(BigInt(Math.round(performance.now())));
        this.sendRaw(w.finish());
      }
    }, 2000);
  }

  private stopPingLoop(): void {
    if (this.pingTimer !== null) {
      window.clearInterval(this.pingTimer);
      this.pingTimer = null;
    }
  }

  private advanceBandwidthWindow(nowMs: number): number {
    const slot = Math.floor(nowMs / NetClient.BW_BUCKET_MS);
    if (this.bwLastSlot === 0) {
      this.bwLastSlot = slot;
      return slot;
    }
    const diff = slot - this.bwLastSlot;
    if (diff > 0) {
      const clearCount = Math.min(NetClient.BW_BUCKET_COUNT, diff);
      for (let i = 1; i <= clearCount; i++) {
        const idx = (this.bwLastSlot + i) % NetClient.BW_BUCKET_COUNT;
        this.bwRxBuckets[idx] = 0;
        this.bwTxBuckets[idx] = 0;
      }
      this.bwLastSlot = slot;
    }
    return slot;
  }

  private resetBandwidthWindow(): void {
    this.bwRxBuckets.fill(0);
    this.bwTxBuckets.fill(0);
    this.bwLastSlot = 0;
  }

  private recordRxBytes(bytes: number): void {
    if (bytes <= 0) return;
    const slot = this.advanceBandwidthWindow(performance.now());
    this.bwRxBuckets[slot % NetClient.BW_BUCKET_COUNT] += bytes;
  }

  private recordTxBytes(bytes: number): void {
    if (bytes <= 0) return;
    const slot = this.advanceBandwidthWindow(performance.now());
    this.bwTxBuckets[slot % NetClient.BW_BUCKET_COUNT] += bytes;
  }

  /**
   * Returns actual WebSocket receive & transmit rates over a rolling 1.0-second window
   * in KB/s (`1024` bytes = `1 KB`), decaying smoothly to `0` when idle.
   */
  public getBandwidthKBps(): { rxKBps: number; txKBps: number } {
    this.advanceBandwidthWindow(performance.now());
    let rxBytes = 0;
    let txBytes = 0;
    for (let i = 0; i < NetClient.BW_BUCKET_COUNT; i++) {
      rxBytes += this.bwRxBuckets[i];
      txBytes += this.bwTxBuckets[i];
    }
    return {
      rxKBps: rxBytes / 1024,
      txKBps: txBytes / 1024,
    };
  }

  private sendRaw(bytes: Uint8Array): void {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      this.recordTxBytes(bytes.byteLength);
      this.ws.send(bytes);
    }
  }

  // --- Client -> Server Encoders (Section 4 of NET_PROTOCOL.md) ---

  /**
   * Cleanly resets render-interpolation clocks and drains stale queued ballistics after a
   * browser tab switch or >250 ms main-thread pause so newly fired Bazookas and Tank shells
   * never disappear midair or drift out of sync with authoritative server snapshots.
   */
  public resetInterpolationAfterPause(): void {
    const now = performance.now();
    this.activeBallistics.length = 0;
    this.lastDeltaArrivalMs = 0;
    this.avgDeltaIntervalMs = 65;
    this.lastStepWallMs = now;
    for (const slot of this.units.values()) {
      const u = slot.cur;
      slot.prevX = u.x;
      slot.prevY = u.y;
      slot.prevZ = u.z;
      slot.prevHull = u.hullHeading;
      slot.prevTurret = u.turretHeading;
      slot.renderX = u.x;
      slot.renderY = u.y;
      slot.renderZ = u.z;
      slot.renderHull = u.hullHeading;
      slot.renderTurret = u.turretHeading;
      slot.lastUpdateMs = now;
      slot.interpDurMs = 65;
    }
    this.views.headerU32[HeaderWord.ProjectileCount] = 0;
  }

  private sampleTerrainHeight(x: number, z: number): number {
    const w = this.views.headerU32[HeaderWord.MapWidth] || DEFAULT_MAP_WIDTH;
    const h = this.views.headerU32[HeaderWord.MapHeight] || DEFAULT_MAP_HEIGHT;
    const heights = this.views.terrainHeights;
    if (w <= 0 || h <= 0 || heights.length < w * h) return 0;
    const cx = Math.max(0, Math.min(w - 1, x));
    const cz = Math.max(0, Math.min(h - 1, z));
    const x0 = Math.floor(cx);
    const z0 = Math.floor(cz);
    const x1 = Math.min(w - 1, x0 + 1);
    const z1 = Math.min(h - 1, z0 + 1);
    const fx = cx - x0;
    const fz = cz - z0;
    const h00 = heights[z0 * w + x0] ?? 0;
    const h10 = heights[z0 * w + x1] ?? h00;
    const h01 = heights[z1 * w + x0] ?? h00;
    const h11 = heights[z1 * w + x1] ?? h00;
    const hx0 = h00 + (h10 - h00) * fx;
    const hx1 = h01 + (h11 - h01) * fx;
    return hx0 + (hx1 - hx0) * fz;
  }

  private doesBallisticHitBuilding(
    x0: number,
    y0: number,
    z0: number,
    x1: number,
    y1: number,
    z1: number
  ): boolean {
    const dx = x1 - x0;
    const dz = z1 - z0;
    const dy = y1 - y0;
    const minSegX = Math.min(x0, x1) - 4.0;
    const maxSegX = Math.max(x0, x1) + 4.0;
    const minSegZ = Math.min(z0, z1) - 4.0;
    const maxSegZ = Math.max(z0, z1) + 4.0;
    for (const b of this.buildings.values()) {
      if (
        (b.flags & BuildingFlags.Alive) === 0 ||
        (b.flags & BuildingFlags.Ruined) !== 0
      ) {
        continue;
      }
      if (b.x < minSegX || b.x > maxSegX || b.z < minSegZ || b.z > maxSegZ) {
        continue;
      }
      const [defX, defZ] = BUILDING_FOOTPRINTS[b.kind];
      const hx = (b.fpX > 0 ? b.fpX : defX) * 0.5 + 0.12;
      const hz = (b.fpZ > 0 ? b.fpZ : defZ) * 0.5 + 0.12;
      const t = segAabbHit2D(x0, z0, dx, dz, b.x - hx, b.x + hx, b.z - hz, b.z + hz);
      if (t !== null) {
        const hitY = y0 + dy * t;
        if (hitY <= b.y + buildingCollisionHeight(b.kind)) {
          return true;
        }
      }
    }
    return false;
  }

  public sendSnapshotAck(ackTick: number): void {
    const w = new BinaryWriter(8);
    w.writeU8(ClientOpcode.SnapshotAck);
    w.writeU32(ackTick);
    this.sendRaw(w.finish());
  }

  public sendSetSpectatorView(teamId: number): void {
    const w = new BinaryWriter(4);
    w.writeU8(ClientOpcode.SetSpectatorView);
    w.writeU8(teamId & 0xff);
    this.sendRaw(w.finish());
  }

  public sendCameraInterest(
    minX: number,
    minZ: number,
    maxX: number,
    maxZ: number,
    zoom: number
  ): void {
    if (this.phase !== 'IN_MATCH') return;
    const w = new BinaryWriter(16);
    w.writeU8(ClientOpcode.CameraInterest);
    w.writeU16(quantizeWorldXZ(minX));
    w.writeU16(quantizeWorldXZ(minZ));
    w.writeU16(quantizeWorldXZ(maxX));
    w.writeU16(quantizeWorldXZ(maxZ));
    w.writeU16(quantizeZoom(zoom));
    this.sendRaw(w.finish());
  }

  public sendTeamPing(x: number, z: number, kind: PingKind): void {
    if (this.phase !== 'IN_MATCH') return;
    const w = new BinaryWriter(12);
    w.writeU8(ClientOpcode.TeamPing);
    w.writeU8(pingKindToCode(kind));
    w.writeU16(quantizeWorldXZ(x));
    w.writeU16(quantizeWorldXZ(z));
    this.sendRaw(w.finish());
  }

  public sendTeamDrawStroke(coords: number[]): void {
    if (this.phase !== 'IN_MATCH' || coords.length < 4) return;
    const ptCount = Math.min(64, coords.length >> 1);
    const w = new BinaryWriter(8 + ptCount * 4);
    w.writeU8(ClientOpcode.TeamDrawStroke);
    w.writeU32(this.nextStrokeId++);
    w.writeU8(ptCount);
    for (let i = 0; i < ptCount; i++) {
      w.writeU16(quantizeWorldXZ(coords[i * 2]));
      w.writeU16(quantizeWorldXZ(coords[i * 2 + 1]));
    }
    this.sendRaw(w.finish());
  }

  private beginPlayerCommand(subOp: NetCommandOpcode, shiftQueue: boolean): BinaryWriter {
    const seq = this.clientSeq++;
    this.sentCommandLog.push({
      tick: this.lastAckedTick,
      seq,
      opcode: subOp,
      shiftQueue,
    });
    if (this.sentCommandLog.length > 256) {
      this.sentCommandLog.splice(0, this.sentCommandLog.length - 256);
    }
    const w = new BinaryWriter(64);
    w.writeU8(ClientOpcode.PlayerCommand);
    w.writeU32(seq);
    w.writeU8(shiftQueue ? NET_CMD_FLAG_SHIFT_QUEUE : 0);
    w.writeU8(subOp);
    return w;
  }

  public getClientBugReportSnapshot(): {
    serverUrl: string;
    phase: ConnectionPhase;
    rttMs: number;
    lastAckedTick: number;
    mapSeed: number;
    mapId: string;
    playerCount: number;
    teamCount: number;
    botProfiles: string[];
    activeBotProfiles: Array<{
      player_id: number;
      team_id: number;
      display_name: string;
    }>;
    baselineCount: number;
    deltaCount: number;
    unitCount: number;
    buildingCount: number;
    scrapCount: number;
    recentSentCommands: Array<{ tick: number; seq: number; opcode: number; shiftQueue: boolean }>;
  } {
    const aiPlayers = this.lastMatchPlayers.filter((p) => p.isAi);
    const botProfiles = aiPlayers.map((p) => p.name);
    const activeBotProfiles = aiPlayers.map((p) => ({
      player_id: p.playerId,
      team_id: p.teamId,
      display_name: p.name,
    }));
    return {
      serverUrl: this.serverUrl,
      phase: this.phase,
      rttMs: this.rttMs,
      lastAckedTick: this.lastAckedTick,
      mapSeed: this.lastMapSeed,
      mapId: this.lastMapId,
      playerCount: this.lastMatchPlayerCount,
      teamCount: this.lastMatchTeamCount,
      botProfiles,
      activeBotProfiles,
      baselineCount: this.baselineCount,
      deltaCount: this.deltaCount,
      unitCount: this.units.size,
      buildingCount: this.buildings.size,
      scrapCount: this.scrap.size,
      recentSentCommands: this.sentCommandLog.map((c) => ({ ...c })),
    };
  }

  public sendCommand(command: GameCommand): void {
    const shiftQueue = 'shiftQueue' in command && command.shiftQueue === true;
    for (const { opcode, write } of toWireCommands(command)) {
      const w = this.beginPlayerCommand(opcode, shiftQueue);
      write(w);
      this.sendRaw(w.finish());
    }
  }

  // --- Server -> Client Decoders (Section 5 & 6 of NET_PROTOCOL.md) ---

  private handleBinaryMessage(data: ArrayBuffer): void {
    if (data.byteLength < 1) return;
    const r = new BinaryReader(data);
    const opcode = r.readU8() as ServerOpcode;

    switch (opcode) {
      case ServerOpcode.MatchStart:
        this.decodeMatchStart(r);
        break;
      case ServerOpcode.FullBaselineSnapshot:
        this.decodeFullBaseline(r);
        break;
      case ServerOpcode.DeltaSnapshot:
        this.decodeDeltaSnapshot(r);
        break;
      case ServerOpcode.TeamPingBroadcast: {
        const playerId = r.readU8();
        const teamId = r.readU8();
        const kind = pingCodeToKind(r.readU8());
        const x = dequantizeWorldXZ(r.readU16());
        const z = dequantizeWorldXZ(r.readU16());
        const tick = r.readU32();
        this.callbacks.onTeamPing?.({ playerId, teamId, kind, x, z, tick });
        break;
      }
      case ServerOpcode.TeamDrawBroadcast: {
        const playerId = r.readU8();
        const teamId = r.readU8();
        const strokeId = r.readU32();
        const tick = r.readU32();
        const ptCount = r.readU8();
        const coords: number[] = [];
        for (let i = 0; i < ptCount; i++) {
          coords.push(dequantizeWorldXZ(r.readU16()), dequantizeWorldXZ(r.readU16()));
        }
        this.callbacks.onTeamDraw?.({ playerId, teamId, strokeId, tick, coords });
        break;
      }
      case ServerOpcode.BotThought: {
        const playerId = r.readU8();
        const isShift = r.readBool();
        const tick = r.readU32();
        const text = r.readMessageString();
        const player = this.lastMatchPlayers.find((p) => p.playerId === playerId);
        if (!player) break;
        this.callbacks.onBotThought?.({
          playerId,
          teamId: player.teamId,
          name: player.name,
          tick,
          isShift,
          text,
        });
        break;
      }
      case ServerOpcode.MatchEnded: {
        r.readU32(); // tick
        const winningTeam = r.readU8();
        r.readU8(); // reason
        this.callbacks.onMatchEnded?.(winningTeam);
        break;
      }
      case ServerOpcode.Pong: {
        const clientTimeMs = Number(r.readU64());
        r.readU32(); // server_tick
        this.rttMs = Math.max(1, Math.round(performance.now() - clientTimeMs));
        break;
      }
      case ServerOpcode.Ping: {
        const serverTimeMs = r.readU64();
        const w = new BinaryWriter(12);
        w.writeU8(ClientOpcode.Pong);
        w.writeU64(serverTimeMs);
        this.sendRaw(w.finish());
        break;
      }
      case ServerOpcode.LobbyJson: {
        const msg = decodeServerLobbyJson(r);
        if (!msg) break;
        if (!this.isServerChecked) {
          this.greetServer(msg.type === 'server_info' ? msg : null);
          break;
        }
        if (msg.type === 'lobby_list') {
          this.callbacks.onLobbyList?.(msg);
        } else if (msg.type === 'lobby_detail') {
          this.callbacks.onLobbyDetail?.(msg);
        } else if (msg.type === 'lobby_left') {
          this.callbacks.onLobbyLeft?.(msg);
        } else if (msg.type === 'match_session') {
          this.activeMatchId = msg.match_id;
          this.activeMatchName = msg.match_name;
          this.pendingRejoin = null;
          this.clearReconnectTimer();
          try {
            this.reconnectToken = BigInt(msg.reconnect_token);
          } catch {
            // keep existing token if malformed
          }
          this.callbacks.onMatchSession?.(msg);
        } else if (msg.type === 'lobby_error') {
          if (msg.code === 'rejoin_failed') {
            this.clearReconnectTimer();
            this.pendingRejoin = null;
            this.reconnectToken = 0n;
            this.activeMatchId = 0;
            this.activeMatchName = '';
            if (this.phase === 'RECONNECTING') {
              this.setPhase(this.isSocketOpen() ? 'LOBBY' : 'DISCONNECTED');
            }
          }
          this.callbacks.onLobbyError?.(msg);
        }
        break;
      }
      case ServerOpcode.Error: {
        const code = r.readU8();
        const message = r.readMessageString();
        this.callbacks.onError?.(`Server Error #${code}: ${message}`);
        break;
      }
    }
  }

  private decodeMatchStart(r: BinaryReader): void {
    const mapSeed = r.readU64();
    const mapWidth = r.readU16();
    const mapHeight = r.readU16();
    const tickHz = r.readU16();
    const localPlayerId = r.readU8();
    const localTeamId = r.readU8();
    const isSpectator = r.readBool();
    const reconnectToken = r.readU64();
    const unitCap = r.readU16();

    const rosterCount = r.readU8();
    const players: LobbyPlayerSlot[] = [];
    for (let i = 0; i < rosterCount; i++) {
      const playerId = r.readU8();
      const teamId = r.readU8();
      const isAi = r.readBool();
      const name = r.readShortString();
      players.push({
        playerId,
        teamId,
        isAi,
        isConnected: true,
        isSpectator: false,
        name,
      });
    }

    const teamCount = r.readU8();
    const mapId = r.readShortString();
    const layout = r.readByteBlob().slice(); // outlives the network buffer
    const tileHash = r.readU64();

    this.localPlayerId = localPlayerId;
    this.localTeamId = localTeamId;
    this.reconnectToken = reconnectToken;
    this.lastMapSeed = Number(mapSeed);
    this.lastMapId = mapId || 'alpine_village';
    this.lastMatchTeamCount = teamCount;
    this.lastMatchPlayerCount = Math.max(players.length, teamCount);
    this.lastMatchPlayers = players;
    this.sentCommandLog.length = 0;

    if (this.views.terrainHeights.length !== mapWidth * mapHeight) {
      this.views = createLocalSnapshotViews(true, mapWidth, mapHeight);
      this.views.headerU32[HeaderWord.AbiVersion] = ABI_VERSION;
      this.views.headerF32[HeaderWord.TickDtSec] = SIM_TICK_DT;
    }
    this.views.headerU32[HeaderWord.MapWidth] = mapWidth;
    this.views.headerU32[HeaderWord.MapHeight] = mapHeight;
    this.setPhase('IN_MATCH', isSpectator ? 'Spectating Match' : 'Live Authoritative Match');

    this.callbacks.onMatchStart?.({
      mapSeed,
      mapWidth,
      mapHeight,
      teamCount,
      tickHz,
      localPlayerId,
      localTeamId,
      isSpectator,
      reconnectToken,
      unitCap,
      players,
      mapId,
      layout,
      tileHash,
    });
  }

  private decodeFullBaseline(r: BinaryReader): void {
    const tick = r.readU32();
    const mapWidth = r.readU16();
    const mapHeight = r.readU16();
    r.readU8(); // viewer_team
    const fowRle = r.readByteBlob();
    decodeFowRle(fowRle, this.views.fowGrid, mapWidth * mapHeight);

    const playerCount = r.readU8();
    for (let i = 0; i < playerCount; i++) {
      const eco = readPlayerEconomy(r);
      if (eco.playerId === this.localPlayerId) {
        this.callbacks.onEconomy?.({
          credits: eco.credits,
          incomePerSec: eco.incomePerSec,
          unitCapUsed: eco.unitCount,
          unitCapMax: eco.unitCap,
          engineerRespawnSec: eco.engineerRespawnTicks / 20,
        });
      }
    }

    this.queues.clear();
    const qCount = r.readU16();
    for (let i = 0; i < qCount; i++) {
      const bq = readBuildingQueue(r);
      this.queues.set(
        bq.buildingId,
        bq.queue.map((uk, idx) => ({ unitKind: uk, progress: idx === 0 ? bq.progress : 0 }))
      );
    }
    this.callbacks.onProductionQueues?.(this.queues);

    this.units.clear();
    this.activeBallistics.length = 0;
    const uCount = r.readU16();
    const now = performance.now();
    this.lastDeltaArrivalMs = now;
    for (let i = 0; i < uCount; i++) {
      const u = readQuantizedUnit(r);
      this.units.set(u.entityId, {
        prevX: u.x,
        prevY: u.y,
        prevZ: u.z,
        prevHull: u.hullHeading,
        prevTurret: u.turretHeading,
        renderX: u.x,
        renderY: u.y,
        renderZ: u.z,
        renderHull: u.hullHeading,
        renderTurret: u.turretHeading,
        cur: u,
        lastUpdateMs: now,
        interpDurMs: 75,
      });
    }

    this.buildings.clear();
    const bCount = r.readU16();
    for (let i = 0; i < bCount; i++) {
      const b = readQuantizedBuilding(r);
      this.buildings.set(b.entityId, b);
    }

    this.scrap.clear();
    const sCount = r.readU16();
    for (let i = 0; i < sCount; i++) {
      const s = readQuantizedScrap(r);
      this.scrap.set(s.entityId, s);
    }

    this.flattenedCrops = readTileRuns(r);
    this.showFlattenedCrops();

    this.lastAckedTick = tick;
    this.baselineCount++;
    this.callbacks.onBaseline?.();
    this.views.hudU32[HudWord.SmokeCloudCount] = 0;
    this.views.headerU32[HeaderWord.Tick] = tick;
    this.views.headerF32[HeaderWord.SimTimeSec] = tick * SIM_TICK_DT;
    this.sendSnapshotAck(tick);
  }

  /** Writes the flattened crops that the server told of to the terrain. */
  public showFlattenedCrops(): void {
    showFlattenedCrops(this.views.terrainTypes, this.flattenedCrops);
  }

  private decodeDeltaSnapshot(r: BinaryReader): void {
    const tick = r.readU32();
    r.readU32(); // base_tick

    // 1. Economy updates
    const pCount = r.readU8();
    for (let i = 0; i < pCount; i++) {
      const eco = readPlayerEconomy(r);
      if (eco.playerId === this.localPlayerId) {
        this.callbacks.onEconomy?.({
          credits: eco.credits,
          incomePerSec: eco.incomePerSec,
          unitCapUsed: eco.unitCount,
          unitCapMax: eco.unitCap,
          engineerRespawnSec: eco.engineerRespawnTicks / 20,
        });
      }
    }

    // 2. Production queue updates
    const qCount = r.readU16();
    if (qCount > 0) {
      for (let i = 0; i < qCount; i++) {
        const bq = readBuildingQueue(r);
        if (bq.queue.length === 0) {
          this.queues.delete(bq.buildingId);
        } else {
          this.queues.set(
            bq.buildingId,
            bq.queue.map((uk, idx) => ({ unitKind: uk, progress: idx === 0 ? bq.progress : 0 }))
          );
        }
      }
      this.callbacks.onProductionQueues?.(this.queues);
    }

    // 3. FoW incremental patch runs
    const fowPatchCount = r.readU16();
    const fow = this.views.fowGrid;
    for (let i = 0; i < fowPatchCount; i++) {
      const startIdx = r.readU32();
      const len = r.readU16();
      const state = r.readU8();
      const end = Math.min(fow.length, startIdx + len);
      fow.fill(state, startIdx, end);
    }

    const now = performance.now();
    // Detect background tab / render-loop pause bursts so queued deltas never poison
    // interpolation intervals, unit poses, or stale ballistic lists!
    const isCatchupBurst =
      (typeof document !== 'undefined' && document.hidden) ||
      (this.lastStepWallMs > 0 && now - this.lastStepWallMs > 250);
    if (isCatchupBurst) {
      this.activeBallistics.length = 0;
      this.lastDeltaArrivalMs = 0;
      this.avgDeltaIntervalMs = 65;
    } else {
      if (this.lastDeltaArrivalMs > 0) {
        const dtArrival = now - this.lastDeltaArrivalMs;
        if (dtArrival > 5 && dtArrival < 400) {
          this.avgDeltaIntervalMs = this.avgDeltaIntervalMs * 0.8 + dtArrival * 0.2;
        }
      }
      this.lastDeltaArrivalMs = now;
    }
    const adaptiveInterpMs = Math.max(55, Math.min(130, this.avgDeltaIntervalMs * 1.15));

    // 4. Units created / updated / destroyed
    const uCreated = r.readU16();
    for (let i = 0; i < uCreated; i++) {
      const u = readQuantizedUnit(r);
      this.units.set(u.entityId, {
        prevX: u.x,
        prevY: u.y,
        prevZ: u.z,
        prevHull: u.hullHeading,
        prevTurret: u.turretHeading,
        renderX: u.x,
        renderY: u.y,
        renderZ: u.z,
        renderHull: u.hullHeading,
        renderTurret: u.turretHeading,
        cur: u,
        lastUpdateMs: now,
        interpDurMs: adaptiveInterpMs,
      });
    }

    const uUpdated = r.readU16();
    for (let i = 0; i < uUpdated; i++) {
      const entityId = r.readU32();
      const mask = r.readU8();
      const slot = this.units.get(entityId);
      const u = slot?.cur;

      let nx = u?.x ?? 0;
      let nz = u?.z ?? 0;
      let ny = u?.y ?? 0;
      let vx = u?.vx ?? 0;
      let vz = u?.vz ?? 0;
      let hull = u?.hullHeading ?? 0;
      let turret = u?.turretHeading ?? 0;
      let hp = u?.hp ?? 100;
      let flags = u?.flags ?? 0;
      let rockets = u?.rockets ?? 0;

      if (mask & 0x01) {
        nx = dequantizeWorldXZ(r.readU16());
        nz = dequantizeWorldXZ(r.readU16());
      }
      if (mask & 0x02) ny = dequantizeWorldY(r.readI16());
      if (mask & 0x04) {
        vx = dequantizeUnitVel(r.readI8());
        vz = dequantizeUnitVel(r.readI8());
      }
      if (mask & 0x08) hull = dequantizeHeading(r.readU8());
      if (mask & 0x10) turret = dequantizeHeading(r.readU8());
      if (mask & 0x20) hp = r.readU16();
      if (mask & 0x40) flags = r.readU16();
      if (mask & 0x80) rockets = r.readU8();

      if (slot && u) {
        const jumpD2 =
          (nx - slot.renderX) * (nx - slot.renderX) + (nz - slot.renderZ) * (nz - slot.renderZ);
        if (isCatchupBurst || jumpD2 > 36.0) {
          // Snap cleanly while hidden / catching up / large teleport so units never streak
          slot.prevX = nx;
          slot.prevY = ny;
          slot.prevZ = nz;
          slot.prevHull = hull;
          slot.prevTurret = turret;
          slot.renderX = nx;
          slot.renderY = ny;
          slot.renderZ = nz;
          slot.renderHull = hull;
          slot.renderTurret = turret;
        } else {
          // Blend smoothly from currently rendered pose (eliminates jitter snaps / rubber-banding!)
          slot.prevX = slot.renderX;
          slot.prevY = slot.renderY;
          slot.prevZ = slot.renderZ;
          slot.prevHull = slot.renderHull;
          slot.prevTurret = slot.renderTurret;
        }
        u.x = nx;
        u.y = ny;
        u.z = nz;
        u.vx = vx;
        u.vz = vz;
        u.hullHeading = hull;
        u.turretHeading = turret;
        u.hp = hp;
        u.maxHp = Math.max(u.maxHp, hp, 1);
        u.hpRatio = Math.min(1, hp / u.maxHp);
        u.flags = flags;
        u.rockets = rockets;
        slot.lastUpdateMs = now;
        slot.interpDurMs = adaptiveInterpMs;
      }
    }

    const uDestroyed = r.readU16();
    for (let i = 0; i < uDestroyed; i++) {
      const id = r.readU32();
      this.units.delete(id);
      this.selectedIds.delete(id);
    }

    // 5. Buildings created / updated / destroyed
    const bCreated = r.readU16();
    for (let i = 0; i < bCreated; i++) {
      const b = readQuantizedBuilding(r);
      this.buildings.set(b.entityId, b);
    }

    const bUpdated = r.readU16();
    for (let i = 0; i < bUpdated; i++) {
      const entityId = r.readU32();
      const mask = r.readU8();
      const b = this.buildings.get(entityId);
      let hp = b?.hp ?? 1000;
      let prog = b?.buildProgress ?? 1;
      let gar = b?.garrisonCount ?? 0;
      let flags = b?.flags ?? 0;
      let team = b?.teamId ?? 0;
      let owner = b?.ownerId ?? 0;

      if (mask & 0x01) hp = r.readU16();
      if (mask & 0x02) prog = dequantizeRatio(r.readU8());
      if (mask & 0x04) gar = r.readU8();
      if (mask & 0x08) flags = r.readU16();
      if (mask & 0x10) {
        team = r.readU8();
        owner = r.readU8();
      }
      if (b) {
        b.hp = hp;
        b.maxHp = Math.max(b.maxHp, hp, 1);
        b.hpRatio = Math.min(1, hp / b.maxHp);
        b.buildProgress = prog;
        b.garrisonCount = gar;
        b.flags = flags;
        b.teamId = team;
        b.ownerId = owner;
      }
    }

    const bDestroyed = r.readU16();
    for (let i = 0; i < bDestroyed; i++) {
      this.buildings.delete(r.readU32());
    }

    // 6. Scrap created / updated / destroyed
    const sCreated = r.readU16();
    for (let i = 0; i < sCreated; i++) {
      const s = readQuantizedScrap(r);
      this.scrap.set(s.entityId, s);
    }

    const sUpdated = r.readU16();
    for (let i = 0; i < sUpdated; i++) {
      const entityId = r.readU32();
      const mask = r.readU8();
      const s = this.scrap.get(entityId);
      let credits = s?.credits ?? 0;
      let flags = s?.flags ?? 0;
      if (mask & 0x01) credits = r.readU16();
      if (mask & 0x02) flags = r.readU8();
      if (s) {
        s.credits = credits;
        s.flags = flags;
      }
    }

    const sDestroyed = r.readU16();
    for (let i = 0; i < sDestroyed; i++) {
      this.scrap.delete(r.readU32());
    }

    // 7. Fire-and-forget Ballistic FX
    const shotCount = r.readU16();
    for (let i = 0; i < shotCount; i++) {
      const fx: NetShotFxEvent = {
        kind: r.readU8(),
        teamId: r.readU8(),
        x0: dequantizeWorldXZ(r.readU16()),
        y0: dequantizeWorldY(r.readI16()),
        z0: dequantizeWorldXZ(r.readU16()),
        x1: dequantizeWorldXZ(r.readU16()),
        y1: dequantizeWorldY(r.readI16()),
        z1: dequantizeWorldXZ(r.readU16()),
      };
      // Dispatched directly to VfxLayer as fast flying 3D projectile bolts (never full-span static lines!)
      this.callbacks.onShotFx?.(fx);
    }

    const balCount = r.readU16();
    for (let i = 0; i < balCount; i++) {
      const ev: NetFireBallisticEvent = {
        kind: r.readU8(),
        teamId: r.readU8(),
        x: dequantizeWorldXZ(r.readU16()),
        y: dequantizeWorldY(r.readI16()),
        z: dequantizeWorldXZ(r.readU16()),
        vx: dequantizeBallisticVel(r.readI16()),
        vy: dequantizeBallisticVel(r.readI16()),
        vz: dequantizeBallisticVel(r.readI16()),
      };
      if (isCatchupBurst) continue;
      this.activeBallistics.push({
        kind: ev.kind,
        teamId: ev.teamId,
        x: ev.x,
        y: ev.y,
        z: ev.z,
        prevX: ev.x,
        prevY: ev.y,
        prevZ: ev.z,
        vx: ev.vx,
        vy: ev.vy,
        vz: ev.vz,
        age: 0,
        maxAge: 3.5,
      });
      if (this.activeBallistics.length > 256) this.activeBallistics.shift();
    }

    const impactCount = r.readU16();
    for (let i = 0; i < impactCount; i++) {
      const imp: NetImpactEvent = {
        kind: r.readU8(),
        x: dequantizeWorldXZ(r.readU16()),
        y: dequantizeWorldY(r.readI16()),
        z: dequantizeWorldXZ(r.readU16()),
        radius: r.readU8() / 16.0,
        flags: r.readU8(),
      };
      if (!isCatchupBurst && imp.kind < NET_IMPACT_BUILDING_COLLAPSE) {
        // Prune the matching client-stepped ballistic near this impact:
        // prefer exact projectile kind match first (so a Tank explosion near firing Infantry
        // NEVER prunes a newly launched Bazooka midair!), checking distance to swept segment.
        let bestIdx = -1;
        let bestD2 = 25.0; // within 5.0 tiles for same-kind match
        for (let j = 0; j < this.activeBallistics.length; j++) {
          const b = this.activeBallistics[j];
          if (b.kind !== imp.kind) continue;
          const d2 = pointToSegDistSq2D(imp.x, imp.z, b.prevX, b.prevZ, b.x, b.z);
          if (d2 < bestD2) {
            bestD2 = d2;
            bestIdx = j;
          }
        }
        if (bestIdx < 0) {
          let fallbackD2 = 6.25; // tighter 2.5-tile fallback only for in-flight older projectiles
          for (let j = 0; j < this.activeBallistics.length; j++) {
            const b = this.activeBallistics[j];
            if (b.age < 0.08) continue;
            const d2 = pointToSegDistSq2D(imp.x, imp.z, b.prevX, b.prevZ, b.x, b.z);
            if (d2 < fallbackD2) {
              fallbackD2 = d2;
              bestIdx = j;
            }
          }
        }
        if (bestIdx >= 0) {
          this.activeBallistics.splice(bestIdx, 1);
        }
      }
      this.callbacks.onImpact?.(imp);
    }

    for (const tile of readTileRuns(r)) {
      this.flattenedCrops.push(tile);
      this.views.terrainTypes[tile] = TerrainKind.FlattenedCrops;
    }

    // 8. Optional trailing CreditPopup & TacticalAlert FX (backwards-compatible)
    if (r.remaining >= 2) {
      const cpCount = r.readU16();
      for (let i = 0; i < cpCount && r.remaining >= 11; i++) {
        const popup: NetCreditPopupEvent = {
          source: r.readU8(),
          teamId: r.readU8(),
          playerId: r.readU8(),
          x: dequantizeWorldXZ(r.readU16()),
          y: dequantizeWorldY(r.readI16()),
          z: dequantizeWorldXZ(r.readU16()),
          amount: r.readU16(),
        };
        this.callbacks.onCreditPopup?.(popup);
      }
    }
    if (r.remaining >= 2) {
      const taCount = r.readU16();
      for (let i = 0; i < taCount && r.remaining >= 9; i++) {
        const alert: NetTacticalAlertEvent = {
          alertKind: r.readU8(),
          teamId: r.readU8(),
          playerId: r.readU8(),
          x: dequantizeWorldXZ(r.readU16()),
          y: dequantizeWorldY(r.readI16()),
          z: dequantizeWorldXZ(r.readU16()),
        };
        this.callbacks.onTacticalAlert?.(alert);
      }
    }
    // 9. Optional trailing ArtilleryFlare FX, cooldowns & active smoke clouds (backwards-compatible)
    if (r.remaining >= 2) {
      const afCount = r.readU16();
      for (let i = 0; i < afCount && r.remaining >= 10; i++) {
        const teamId = r.readU8();
        const playerId = r.readU8();
        const x = dequantizeWorldXZ(r.readU16());
        const y = dequantizeWorldY(r.readI16());
        const z = dequantizeWorldXZ(r.readU16());
        const scatterRadius = r.readU8() / 4.0;
        const visFlags = r.readU8();
        const isVisible = (visFlags & 1) !== 0;
        const strikeKind = (visFlags >> 1) & 0x7f;
        this.callbacks.onArtilleryFlare?.({
          teamId,
          playerId,
          x,
          y,
          z,
          scatterRadius,
          isVisible,
          strikeKind,
        });
      }
    }
    if (r.remaining >= 4) {
      const cd = r.readF32();
      if (Number.isFinite(cd) && cd >= 0 && cd <= 600) {
        this.callbacks.onEconomy?.({ artilleryCooldownSec: cd });
      }
    }
    if (r.remaining >= 4) {
      const smokeCd = r.readF32();
      if (Number.isFinite(smokeCd) && smokeCd >= 0 && smokeCd <= 600) {
        this.callbacks.onEconomy?.({ smokeCooldownSec: smokeCd });
      }
    }
    if (r.remaining >= 2) {
      const scCount = r.readU16();
      const clamped = Math.min(MAX_SMOKE_CLOUDS, scCount);
      const scBuf = this.views.smokeClouds;
      let written = 0;
      for (let i = 0; i < scCount && r.remaining >= 8; i++) {
        const sx = dequantizeWorldXZ(r.readU16());
        const sz = dequantizeWorldXZ(r.readU16());
        const radius = r.readU8() / 4.0;
        const remainingSec = r.readU16() / 10.0;
        r.readU8(); // flags (reserved)
        if (written < clamped) {
          const off = written * SMOKE_CLOUD_STRIDE_WORDS;
          scBuf[off + SmokeCloudWord.PosX] = sx;
          scBuf[off + SmokeCloudWord.PosZ] = sz;
          scBuf[off + SmokeCloudWord.Radius] = radius;
          scBuf[off + SmokeCloudWord.RemainingSec] = remainingSec;
          written++;
        }
      }
      this.views.hudU32[HudWord.SmokeCloudCount] = written;
      this.callbacks.onEconomy?.({ smokeCloudCount: written });
    }
    // 10. Optional trailing gunfire that was heard
    if (r.remaining >= 2) {
      const count = r.readU16();
      for (let i = 0; i < count && r.remaining >= 5; i++) {
        this.callbacks.onNoise?.({
          kind: r.readU8(),
          x: dequantizeWorldXZ(r.readU16()),
          z: dequantizeWorldXZ(r.readU16()),
        });
      }
    }
    // 11. Optional trailing bazooka laser aiming beams (backwards-compatible)
    if (r.remaining >= 2) {
      const count = r.readU16();
      for (let i = 0; i < count && r.remaining >= 14; i++) {
        this.callbacks.onBazookaLaserFx?.({
          teamId: r.readU8(),
          progress: r.readU8() / 255,
          x0: dequantizeWorldXZ(r.readU16()),
          y0: dequantizeWorldY(r.readI16()),
          z0: dequantizeWorldXZ(r.readU16()),
          x1: dequantizeWorldXZ(r.readU16()),
          y1: dequantizeWorldY(r.readI16()),
          z1: dequantizeWorldXZ(r.readU16()),
        });
      }
    }

    this.lastAckedTick = tick;
    this.deltaCount++;
    this.views.headerU32[HeaderWord.Tick] = tick;
    this.views.headerF32[HeaderWord.SimTimeSec] = tick * SIM_TICK_DT;
    this.sendSnapshotAck(tick);
  }

  /**
   * Preserves local unit selection flags across incoming multiplayer snapshot writes,
   * interpolates units smoothly (~85 ms window), and steps visual ballistic arcs.
   */
  public stepInterpolation(dt: number): void {
    const now = performance.now();
    const wallGapMs = this.lastStepWallMs > 0 ? now - this.lastStepWallMs : 0;
    if (wallGapMs > 250 || dt > 0.25) {
      this.resetInterpolationAfterPause();
    } else {
      this.lastStepWallMs = now;
    }
    const uf32 = this.views.unitsF32;
    const uu32 = this.views.unitsU32;

    // Capture current local selection flags from previous frame
    const prevCount = this.views.headerU32[HeaderWord.UnitCount];
    this.selectedIds.clear();
    for (let i = 0; i < prevCount; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      if (uu32[base + UnitWord.Flags] & UnitFlags.Selected) {
        this.selectedIds.add(uu32[base + UnitWord.EntityId]);
      }
    }

    let uIdx = 0;
    for (const slot of this.units.values()) {
      const u = slot.cur;
      const elapsedMs = Math.max(0, now - slot.lastUpdateMs);
      const dur = Math.max(45, slot.interpDurMs);
      let x: number;
      let y: number;
      let z: number;
      let hull: number;
      let turret: number;

      if (elapsedMs <= dur) {
        const alpha = elapsedMs / dur;
        x = slot.prevX + (u.x - slot.prevX) * alpha;
        y = slot.prevY + (u.y - slot.prevY) * alpha;
        z = slot.prevZ + (u.z - slot.prevZ) * alpha;
        hull = lerpAngle(slot.prevHull, u.hullHeading, alpha);
        turret = lerpAngle(slot.prevTurret, u.turretHeading, alpha);
      } else {
        // Gentle capped velocity dead-reckoning (<= 110ms) bridges jitter bursts smoothly without teleporting
        const extraSec = Math.min(0.11, (elapsedMs - dur) * 0.001);
        x = u.x + u.vx * extraSec;
        y = u.y;
        z = u.z + u.vz * extraSec;
        hull = u.hullHeading;
        turret = u.turretHeading;
      }

      slot.renderX = x;
      slot.renderY = y;
      slot.renderZ = z;
      slot.renderHull = hull;
      slot.renderTurret = turret;

      const base = uIdx * UNIT_STRIDE_WORDS;
      uf32[base + UnitWord.PosX] = x;
      uf32[base + UnitWord.PosY] = y;
      uf32[base + UnitWord.PosZ] = z;
      uf32[base + UnitWord.VelX] = u.vx;
      uf32[base + UnitWord.VelZ] = u.vz;
      uf32[base + UnitWord.HullHeading] = hull;
      uf32[base + UnitWord.TurretHeading] = turret;
      uf32[base + UnitWord.HpRatio] = u.hpRatio;
      uu32[base + UnitWord.EntityId] = u.entityId;
      uu32[base + UnitWord.MetaPacked] = packU8x4(u.kind, u.teamId, u.ownerId, u.rockets);
      const selBit = this.selectedIds.has(u.entityId) ? UnitFlags.Selected : 0;
      // Unpack MP wire suppression bit (`0x0100`) to canonical ABI v2 `UnitFlags.Suppressed` (`0x10000`)
      // and Infantry-only wire bit (`0x0200`) to `UnitFlags.BazookaMode` (Helicopters keep `0x0200` as LowAmmo).
      const suppressedBit = (u.flags & 0x0100) !== 0 ? UnitFlags.Suppressed : 0;
      const isInfBazooka = u.kind === UnitKind.Infantry && (u.flags & 0x0200) !== 0;
      const bazookaBit = isInfBazooka ? UnitFlags.BazookaMode : 0;
      const flagMask = u.kind === UnitKind.Infantry ? ~(0x0100 | 0x0200) : ~0x0100;
      uu32[base + UnitWord.Flags] =
        (u.flags & flagMask) | UnitFlags.Alive | selBit | suppressedBit | bazookaBit;
      uu32[base + UnitWord.HpPacked] = packU16x2(u.hp, u.maxHp);
      uIdx++;
    }
    this.views.headerU32[HeaderWord.UnitCount] = uIdx;

    // Pack buildings
    const bf32 = this.views.buildingsF32;
    const bu32 = this.views.buildingsU32;
    let bIdx = 0;
    for (const b of this.buildings.values()) {
      const base = bIdx * BUILDING_STRIDE_WORDS;
      bf32[base + BuildingWord.PosX] = b.x;
      bf32[base + BuildingWord.PosY] = b.y;
      bf32[base + BuildingWord.PosZ] = b.z;
      bf32[base + BuildingWord.HpRatio] = b.hpRatio;
      bf32[base + BuildingWord.BuildProgress] = b.buildProgress;
      bu32[base + BuildingWord.EntityId] = b.entityId;
      bu32[base + BuildingWord.MetaPacked] = packU8x4(b.kind, b.teamId, b.ownerId, b.garrisonCount);
      bu32[base + BuildingWord.FlagsSize] = packBuildingFlagsSize(b.flags, b.fpX, b.fpZ, b.look);
      bIdx++;
    }
    this.views.headerU32[HeaderWord.BuildingCount] = bIdx;

    // Pack scrap
    const sf32 = this.views.scrapF32;
    const su32 = this.views.scrapU32;
    let sIdx = 0;
    for (const s of this.scrap.values()) {
      const base = sIdx * SCRAP_STRIDE_WORDS;
      sf32[base + ScrapWord.PosX] = s.x;
      sf32[base + ScrapWord.PosY] = s.y;
      sf32[base + ScrapWord.PosZ] = s.z;
      sf32[base + ScrapWord.Rotation] = s.rotation;
      su32[base + ScrapWord.EntityId] = s.entityId;
      su32[base + ScrapWord.ValuePacked] = packScrapValue(s.credits, s.sourceKind, s.flags);
      sIdx++;
    }
    this.views.headerU32[HeaderWord.ScrapCount] = sIdx;

    // Pack stepped ballistic ordnance
    const pf32 = this.views.projectilesF32;
    const pu32 = this.views.projectilesU32;
    let pIdx = 0;

    const stepDt = Math.max(0, Math.min(dt, 0.05));
    const mapW = this.views.headerU32[HeaderWord.MapWidth] || DEFAULT_MAP_WIDTH;
    const mapH = this.views.headerU32[HeaderWord.MapHeight] || DEFAULT_MAP_HEIGHT;
    for (let i = this.activeBallistics.length - 1; i >= 0; i--) {
      const b = this.activeBallistics[i];
      b.age += stepDt;
      b.prevX = b.x;
      b.prevY = b.y;
      b.prevZ = b.z;
      // Match sim (`combat/ordnance.rs`): ONLY TankShell has gravity; Bazooka & HeliRocket fly straight!
      if (b.kind === ProjectileKind.TankShell) {
        b.vy -= TANK_SHELL_GRAVITY * stepDt;
      }
      b.x += b.vx * stepDt;
      b.y += b.vy * stepDt;
      b.z += b.vz * stepDt;

      const outOfBounds = b.x < 0 || b.x > mapW || b.z < 0 || b.z > mapH;
      const groundY = this.sampleTerrainHeight(b.x, b.z);
      const hitGround =
        b.kind === ProjectileKind.TankShell ||
        b.kind === ProjectileKind.ArtilleryShell ||
        b.kind === ProjectileKind.SmokeShell
          ? b.y <= groundY
          : b.y < -0.5 || (b.age > 0.08 && b.y <= groundY - 0.15);
      // Test TankShell swept segment collision against all alive non-ruined buildings so MP shells
      // ALWAYS vanish cleanly at building walls instead of flying through structures!
      const hitBuilding =
        b.kind === ProjectileKind.TankShell &&
        this.doesBallisticHitBuilding(b.prevX, b.prevY, b.prevZ, b.x, b.y, b.z);

      if (b.age >= b.maxAge || outOfBounds || hitGround || hitBuilding) {
        this.activeBallistics.splice(i, 1);
        continue;
      }
      const pb = pIdx * PROJECTILE_STRIDE_WORDS;
      pf32[pb + ProjectileWord.PrevX] = b.prevX;
      pf32[pb + ProjectileWord.PrevY] = b.prevY;
      pf32[pb + ProjectileWord.PrevZ] = b.prevZ;
      pf32[pb + ProjectileWord.PosX] = b.x;
      pf32[pb + ProjectileWord.PosY] = b.y;
      pf32[pb + ProjectileWord.PosZ] = b.z;
      pu32[pb + ProjectileWord.MetaPacked] = packProjectileMeta(
        b.kind,
        b.teamId,
        ProjectileFlags.Active
      );
      pf32[pb + ProjectileWord.AgeSec] = b.age;
      pIdx++;
    }

    this.views.headerU32[HeaderWord.ProjectileCount] = pIdx;
  }
}
