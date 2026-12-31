import {
  HudWord,
  MAX_SMOKE_CLOUDS,
  SIM_TICK_DT,
  STARTING_CREDITS,
  attachSnapshotViews,
  type SnapshotViews,
  type UnitKind,
} from './abi';
import { setGameVars, vars, type GameVars } from './gameVars';
import {
  DEFAULT_AI_CATALOG,
  DEFAULT_AI_DIFFICULTY,
  clampAiDifficulty,
  parseActiveBotProfilesJson,
  parseAiCatalogJson,
  type ActiveBotProfileInfo,
  type AiProfileInfo,
  type BotThought,
} from './aiCatalog';
import { pushRingCommand, toRingCommand, type RingCommand } from './commandRing';
import { Commands } from './commands';
import { FormationPreview } from './formationPreview';
import type { CommandSink, GameCommand } from './gameCommand';
import {
  emptyMapFeatures,
  parseMapBuildingsJson,
  parseMapFeaturesJson,
  type MapBuilding,
  type MapFeatures,
} from './mapFeatures';
import { OrderChains } from './orderChains';
import { BuildingPlacement } from './placement';
import type { ProductionQueueItem } from './production';
import { Selection } from './selection';
import { SpottingQuery } from './spottingInfo';
import { startSimHost, type SimHost } from './simHost';
import type { SimRequestArgs, SimRequestKind, SimRequestResult, SimUpdate } from './simSession';
import { SnapshotReader } from './snapshotReader';
import { TallBuildings } from './tallBuildings';
import { isSharedBuffer, type SimSetup } from './wasmModule';

declare const __GIT_COMMIT__: string;

export interface PathingTelemetryReport {
  tick: number;
  unit_count: number;
  moving_count: number;
  stuck_moving_count: number;
  heading_jitter_count: number;
  ground_overlap_pairs: number;
  severe_ground_overlap_pairs: number;
  air_overlap_pairs: number;
  severe_air_overlap_pairs: number;
  worst_overlap_ratio: number;
  min_neighbor_dist: number;
  illegal_terrain_count: number;
  building_overlap_count: number;
  footprint_terrain_violations: number;
  footprint_building_violations: number;
  avg_arrival_spread: number;
  avg_path_tortuosity: number;
  angular_thrash_events: number;
  stutter_ticks: number;
  chokepoint_crossings: number;
  [key: string]: unknown;
}

export type DataSourceMode =
  | 'WASM_RAYON'
  | 'WASM_LIVE'
  | 'NOT_LOADED'
  | 'MULTIPLAYER'
  | 'SPECTATOR'
  | 'REPLAY';

type ExternalMode = 'MULTIPLAYER' | 'SPECTATOR' | 'REPLAY';

/** A match that runs elsewhere, and only shows its snapshots here. */
interface ExternalMatch {
  mode: ExternalMode;
  commandSink: CommandSink | null;
  step: (dt: number) => void;
}

export interface ActiveFlareSync {
  x: number;
  y: number;
  z: number;
  scatterRadius: number;
  totalSec: number;
  elapsedSec: number;
  isSmoke: boolean;
  team: number;
  wasVisible: boolean;
}

export interface ActivePingSync {
  x: number;
  y: number;
  z: number;
  playerId: number;
  team: number;
  kind: number;
  ageSec: number;
}

export interface RecentNoiseSync {
  x: number;
  y: number;
  z: number;
  kind: number;
  ageSec: number;
}

export interface SimUiSync {
  tick: number;
  winnerTeam: number | null;
  paused: boolean;
  canRewind: boolean;
  buildingQueues: Array<{ buildingId: number; items: number[]; progress: number }>;
  buildingRallyPoints: Array<{ buildingId: number; x: number; z: number }>;
  activeFlares: ActiveFlareSync[];
  activePings: ActivePingSync[];
  recentNoises: RecentNoiseSync[];
}

export interface PlayerHudTelemetry {
  credits: number;
  incomePerSec: number;
  unitCapUsed: number;
  unitCapMax: number;
  engineerRespawnSec: number;
  winnerTeam: number | null; // null = match in progress
  artilleryCooldownSec: number;
  smokeCooldownSec: number;
  smokeCloudCount: number;
}

async function waitForPendingCoiReload(): Promise<boolean> {
  if (globalThis.crossOriginIsolated === true) {
    return false;
  }
  const reloadPromise = (
    globalThis as typeof globalThis & { __COI_RELOAD_PROMISE__?: Promise<boolean> }
  ).__COI_RELOAD_PROMISE__;
  if (!reloadPromise) {
    return false;
  }
  try {
    return Boolean(await reloadPromise);
  } catch {
    return false;
  }
}

/**
 * For playtests: with `?plan=air` in the address, bots that have a plan of this name always follow
 * it in skirmishes. Without it, each bot gets a random one of its plans.
 */
function withPlanFromUrl(profileId: string): string {
  const plan = new URLSearchParams(globalThis.location?.search).get('plan');
  return plan ? `${profileId}#${plan}` : profileId;
}

/**
 * The match that the client shows: from a local simulation (`docs/WASM_BRIDGE_ABI.md`), a server
 * or a replay. The rest of the client doesn't need to know which.
 */
export class SimBridge extends SnapshotReader {
  public readonly selection = new Selection(this);
  public readonly orders = new OrderChains(this);
  public readonly spotting = new SpottingQuery(this);
  public readonly formationPreview = new FormationPreview(this);
  public readonly placement = new BuildingPlacement(this);
  public readonly tallBuildings = new TallBuildings(this);
  public readonly commands = new Commands(this);

  public localPlayerId = 0;
  public localTeamId = 0;
  /** Team of every player in the current multiplayer match, or null offline. */
  public multiplayerTeams: readonly number[] | null = null;
  /** Both by building entity ID. */
  public readonly buildingRallyPoints = new Map<number, { x: number; z: number }>();
  public readonly buildingQueues = new Map<number, ProductionQueueItem[]>();
  public telemetry: PlayerHudTelemetry = {
    credits: STARTING_CREDITS,
    incomePerSec: vars.economy.passive_income,
    unitCapUsed: 0,
    unitCapMax: vars.economy.unit_cap,
    engineerRespawnSec: 0,
    winnerTeam: null,
    artilleryCooldownSec: 0,
    smokeCooldownSec: 0,
    smokeCloudCount: 0,
  };

  /** Called if the simulation worker dies mid-match; the sim is frozen until the next `init`. */
  public onWorkerCrash: (() => void) | null = null;

  /** Called for each thought of a bot in the local simulation. */
  public onBotThought: ((thought: BotThought) => void) | null = null;

  /** At most one of these is set. */
  private host: SimHost | null = null;
  private external: ExternalMatch | null = null;
  /** Generated the map of the multiplayer match, and still answers questions about it. */
  private multiplayerMapHost: SimHost | null = null;
  /** Changes when the source does, so that a simulation that starts too late can tell. */
  private sourceVersion = 0;
  private pausedState = false;

  /** Views of the two snapshots that the simulation alternates between. */
  private viewCache: [SnapshotViews | null, SnapshotViews | null] = [null, null];

  private cachedMapFeatures: MapFeatures = emptyMapFeatures();
  private cachedMapBuildings: MapBuilding[] = [];
  private cachedAiCatalog: AiProfileInfo[] = [...DEFAULT_AI_CATALOG];
  private cachedActiveBotProfiles: ActiveBotProfileInfo[] = [];
  private cachedCheatsAllowed = false;
  private cachedIsSkirmish = false;
  private cachedCanRewind = false;
  private cachedPlayerIncomes: number[] | null = null;
  private cachedGitCommit: string | null =
    typeof __GIT_COMMIT__ === 'string' && __GIT_COMMIT__.trim().length > 0
      ? __GIT_COMMIT__.trim()
      : null;

  // --- Source of the match ---

  /** Starts a local simulation: a skirmish if the player and team counts are set, else the benchmark. */
  public async init(
    seed = 1337,
    unitCount = 2000,
    skirmishPlayers?: number,
    skirmishTeams?: number,
    botProfiles?: readonly string[],
    mapWidth?: number,
    mapHeight?: number,
    aiDifficulty = DEFAULT_AI_DIFFICULTY,
    mapId?: string,
    layout?: Uint8Array,
    allowCheats = false
  ): Promise<void> {
    this.multiplayerTeams = null;
    this.detachSource();
    const version = this.sourceVersion;
    const setup: SimSetup = {
      seed,
      unitCount,
      skirmishPlayers,
      skirmishTeams,
      botProfilesJson:
        botProfiles && botProfiles.length > 0
          ? JSON.stringify(botProfiles.map(withPlanFromUrl))
          : undefined,
      mapWidth,
      mapHeight,
      aiDifficulty: clampAiDifficulty(aiDifficulty),
      mapId,
      layout,
      allowCheats,
    };

    // If coi-serviceworker.js is about to reload the page once to enable crossOriginIsolated,
    // don't load a simulation that is thrown away at once.
    if (await waitForPendingCoiReload()) {
      await new Promise<void>((resolve) => {
        globalThis.setTimeout(resolve, 2000);
      });
    }

    const isCurrent = () => version === this.sourceVersion;
    let started: SimHost | null = null;
    const host = await startSimHost(
      setup,
      (update) => {
        if (isCurrent()) this.show(update);
      },
      () => {
        if (started && this.multiplayerMapHost === started) this.multiplayerMapHost = null;
        if (!isCurrent()) return;
        this.host = null;
        this.onWorkerCrash?.();
      }
    );
    if (!isCurrent()) {
      host.dispose();
      return;
    }
    started = host;
    this.host = host;
    this.cachedAiCatalog = parseAiCatalogJson(host.info.aiCatalogJson);
    this.cachedGitCommit = host.info.gitCommit || this.cachedGitCommit;
  }

  /** Shows a match whose snapshots `NetClient` or `ReplayPlayer` writes to `views`. */
  public attachExternalMode(
    mode: ExternalMode,
    views: SnapshotViews,
    commandSink: CommandSink | null,
    step: (dt: number) => void
  ): void {
    const mapHost = mode === 'MULTIPLAYER' ? this.host : null;
    if (mapHost) this.host = null; // Keeps `detachSource` from stopping it.
    this.detachSource();
    this.multiplayerMapHost = mapHost;
    this.external = { mode, commandSink, step };
    this.views = views;
    this.selection.reset();
  }

  public dispose(): void {
    this.detachSource();
  }

  private detachSource(): void {
    this.sourceVersion++;
    this.host?.dispose();
    this.host = null;
    this.multiplayerMapHost?.dispose();
    this.multiplayerMapHost = null;
    this.external = null;
    this.pausedState = false;
    this.cachedCheatsAllowed = false;
    this.cachedIsSkirmish = false;
    this.cachedCanRewind = false;
    setGameVars();
    this.viewCache = [null, null];
    this.cachedPlayerIncomes = null;
    this.telemetry.artilleryCooldownSec = 0;
    this.telemetry.smokeCooldownSec = 0;
    this.telemetry.smokeCloudCount = 0;
    this.resetMatchState();
  }

  /** Forgets everything about the last match that the snapshot doesn't hold. */
  private resetMatchState(): void {
    this.selection.reset();
    this.orders.reset();
    this.spotting.reset();
    this.formationPreview.reset();
    this.commands.formationMemory.clear();
    this.placement.reset();
    this.buildingQueues.clear();
    this.buildingRallyPoints.clear();
  }

  private show(update: SimUpdate): void {
    const { memoryBuffer, frontIndex, ptrs, playerIncomes, botThoughts, world } = update;
    const slot = frontIndex & 1;
    let views = this.viewCache[slot];
    if (
      !views ||
      views.backing !== memoryBuffer ||
      views.headerU32.byteOffset !== ptrs.headerPtr ||
      views.terrainHeights.byteOffset !== ptrs.terrainHeightsPtr ||
      views.terrainTypes.byteOffset !== ptrs.terrainTypesPtr ||
      views.fowGrid.byteOffset !== ptrs.fowGridPtr ||
      (views.riverSdf?.byteOffset ?? 0) !== (ptrs.riverSdfPtr ?? 0) ||
      (ptrs.smokeCloudsPtr ? views.smokeClouds.byteOffset !== ptrs.smokeCloudsPtr : false)
    ) {
      views = attachSnapshotViews(memoryBuffer, isSharedBuffer(memoryBuffer), ptrs);
      this.viewCache[slot] = views;
    }
    this.views = views;
    this.cachedPlayerIncomes = playerIncomes;
    this.cachedIsSkirmish = update.isSkirmish;
    this.cachedCanRewind = update.canRewind;
    if (world) {
      this.cachedMapFeatures = parseMapFeaturesJson(world.mapFeaturesJson) ?? emptyMapFeatures();
      this.cachedMapBuildings = parseMapBuildingsJson(world.mapBuildingsJson);
      this.cachedActiveBotProfiles = parseActiveBotProfilesJson(world.activeBotProfilesJson);
      this.cachedCheatsAllowed = world.cheatsAllowed;
      setGameVars(JSON.parse(world.gameVarsJson) as GameVars);
    }
    for (const thought of botThoughts) this.onBotThought?.(thought);
  }

  /** Whether scenarios and checkpoints can be loaded without calling `init` first. */
  public get hasLocalSim(): boolean {
    return this.host !== null;
  }

  /** Whether the active match is an offline skirmish (supports rewind). */
  public get isSkirmish(): boolean {
    return this.host !== null && this.cachedIsSkirmish;
  }

  /** Whether rewinding is available right now. */
  public get canRewind(): boolean {
    return this.host !== null && this.cachedCanRewind;
  }

  /** Whether the user is a player, and not only watching. */
  public get isPlaying(): boolean {
    const mode = this.external?.mode;
    return this.localPlayerId !== 255 && mode !== 'SPECTATOR' && mode !== 'REPLAY';
  }

  /** Whether the user can select what `owner` has: players only their own, those who watch all. */
  public canSelect(owner: number): boolean {
    return !this.isPlaying || owner === this.localPlayerId;
  }

  /** Where commands go instead of to the local simulation. */
  public get commandSink(): CommandSink | null {
    return this.external?.commandSink ?? null;
  }

  public get dataSource(): DataSourceMode {
    if (this.external) return this.external.mode;
    if (!this.host) return 'NOT_LOADED';
    return this.host.info.parallelEnabled ? 'WASM_RAYON' : 'WASM_LIVE';
  }

  public get isParallelEnabled(): boolean {
    return this.host?.info.parallelEnabled ?? false;
  }

  public get isSharedArrayBufferActive(): boolean {
    return (
      typeof SharedArrayBuffer !== 'undefined' &&
      globalThis.crossOriginIsolated === true &&
      (this.views.isShared || this.hasLocalSim)
    );
  }

  public get isLinearMemoryShared(): boolean {
    return this.views.isShared;
  }

  // --- Requests to the local simulation ---

  /** Rejects with an `Error` if there is no local simulation, or it refuses. */
  public request<K extends SimRequestKind>(
    kind: K,
    args: SimRequestArgs<K>
  ): Promise<SimRequestResult<K>> {
    return this.host
      ? this.host.request(kind, args)
      : Promise.reject(new Error('There is no local simulation'));
  }

  /** Finds no problem if there is nobody to ask: the simulation checks every order itself. */
  public async requestPlacementProblem(
    args: SimRequestArgs<'placement_problem'>
  ): Promise<string | undefined> {
    const host = this.commandSink ? this.multiplayerMapHost : this.host;
    try {
      return await host?.request('placement_problem', args);
    } catch {
      return undefined; // It was stopped.
    }
  }

  /** Returns `false` if the queue of the local simulation is full, or the user only watches. */
  public issue(command: GameCommand): boolean {
    if (!this.isPlaying) return false;
    if (!this.commandSink) return this.pushLocalCommand(toRingCommand(command));
    this.commandSink.sendCommand(command);
    return true;
  }

  /**
   * For what only concerns the local simulation, such as the selection. Does nothing if commands go
   * elsewhere.
   */
  public pushLocalCommand(command: RingCommand): boolean {
    if (this.commandSink) return false;
    return pushRingCommand(this.views, this.localPlayerId, this.localTeamId, command);
  }

  public get isPaused(): boolean {
    return this.pausedState;
  }

  public async setPaused(paused: boolean): Promise<void> {
    this.pausedState = paused;
    await this.host?.setPaused(paused);
  }

  /** Runs ticks at once, also while paused, and returns the number of the last one. */
  public async stepTicks(count: number): Promise<number> {
    if (this.host) {
      await this.host.request('step_ticks', { count: Math.max(1, count | 0) });
      this.syncHud();
      this.selection.refresh();
    }
    return this.getTick();
  }

  public loadScenario(name: string): Promise<boolean> {
    return this.loadMatch('load_scenario', { name });
  }

  public loadCheckpoint(bytes: Uint8Array): Promise<boolean> {
    return this.loadMatch('load_checkpoint', { bytes });
  }

  public loadBugReportState(json: string): Promise<boolean> {
    return this.loadMatch('load_bug_report', { json });
  }

  /** Returns `false` without a local simulation. */
  private async loadMatch<K extends 'load_scenario' | 'load_checkpoint' | 'load_bug_report'>(
    kind: K,
    args: SimRequestArgs<K>
  ): Promise<boolean> {
    if (!this.host) return false;
    await this.host.request(kind, args);
    this.resetMatchState();
    this.syncHud();
    this.selection.refresh();
    return true;
  }

  public async saveCheckpoint(): Promise<Uint8Array | null> {
    return this.host ? this.host.request('save_checkpoint', {}) : null;
  }

  public async saveGame(uiStateJson: string): Promise<Uint8Array | null> {
    return this.host ? this.host.request('save_game', { uiStateJson }) : null;
  }

  public async loadGame(
    bytes: Uint8Array
  ): Promise<{ uiStateJson: string; simUiSync: SimUiSync } | null> {
    const host = this.host;
    if (!host) return null;
    host.setIgnoreTicks(true);
    try {
      const raw = await host.request('load_game', { bytes });
      const parsed = JSON.parse(raw) as { uiStateJson: string; simUiSync: SimUiSync };
      this.applySimUiSync(parsed.simUiSync);
      return parsed;
    } finally {
      host.setIgnoreTicks(false);
    }
  }

  public async rewindTicks(ticksBack: number, pauseAfter = true): Promise<SimUiSync | null> {
    const host = this.host;
    if (!host) return null;
    host.setIgnoreTicks(true);
    try {
      const raw = await host.request('rewind_ticks', { ticksBack, pauseAfter });
      const simUiSync = JSON.parse(raw) as SimUiSync;
      this.applySimUiSync(simUiSync);
      return simUiSync;
    } finally {
      host.setIgnoreTicks(false);
    }
  }

  private applySimUiSync(sync: SimUiSync): void {
    this.resetMatchState();
    this.tallBuildings.reset();
    this.commands.resetRoundRobin();
    for (const q of sync.buildingQueues) {
      this.buildingQueues.set(
        q.buildingId,
        q.items.map((unitKind, i) => ({ unitKind, progress: i === 0 ? q.progress : 0 }))
      );
    }
    for (const r of sync.buildingRallyPoints) {
      this.buildingRallyPoints.set(r.buildingId, { x: r.x, z: r.z });
    }
    this.pausedState = sync.paused;
    this.cachedCanRewind = sync.canRewind;
    this.host?.syncPaused(sync.paused);
    this.syncHud();
    this.selection.syncFromSnapshot();
  }

  /** Null without a local simulation, or if the report could not be made. */
  public async exportBugReportJson(
    clientMeta: Record<string, unknown>,
    description = '',
    screenshotPngB64 = ''
  ): Promise<string | null> {
    const clientMetaJson = JSON.stringify(clientMeta);
    try {
      return await this.request('export_bug_report', {
        clientMetaJson,
        description,
        screenshotPngB64,
      });
    } catch {
      return null;
    }
  }

  /** Whether `runConsoleCommand` works in this match. */
  public get cheatsAllowed(): boolean {
    return this.cachedCheatsAllowed;
  }

  /** Runs a command that cheats, and returns what it says. Rejects if something is wrong with it. */
  public async runConsoleCommand(input: string): Promise<string> {
    const version = this.sourceVersion;
    const { text, gameVarsJson } = await this.request('run_console_command', { input });
    if (version === this.sourceVersion) {
      setGameVars(JSON.parse(gameVarsJson) as GameVars);
      this.syncHud();
    }
    return text;
  }

  public async resetMotionMetrics(): Promise<void> {
    await this.host?.request('reset_motion_metrics', {});
  }

  public async getPathingTelemetry(): Promise<PathingTelemetryReport> {
    return JSON.parse(await this.request('get_pathing_telemetry', {})) as PathingTelemetryReport;
  }

  /**
   * Builds the map of a multiplayer match from the `layout` that the server sent, and copies its
   * terrain to `targetViews`. Call before `attachExternalMode`.
   */
  public async prepareMultiplayerTerrain(
    targetViews: SnapshotViews,
    seed: number,
    mapWidth: number,
    mapHeight: number,
    teamCount: number,
    mapId: string,
    layout: Uint8Array
  ): Promise<boolean> {
    if (!this.host) await this.init(1337, 0, 2, 2);
    const { heights, types, riverSdf } = await this.request('init_multiplayer_terrain', {
      seed,
      mapWidth,
      mapHeight,
      teamCount: Math.max(2, Math.min(4, teamCount | 0)),
      mapId,
      layout,
    });
    if (
      heights.length !== targetViews.terrainHeights.length ||
      types.length !== targetViews.terrainTypes.length
    ) {
      return false;
    }
    targetViews.terrainHeights.set(heights);
    targetViews.terrainTypes.set(types);
    targetViews.riverSdf = riverSdf;
    return true;
  }

  // --- Every frame ---

  public step(frameDt: number): void {
    const dt = Math.min(frameDt, 0.05);
    if (this.external) {
      // Replays have their own pause and speed.
      if (!this.pausedState || this.external.mode === 'REPLAY') this.external.step(dt);
    } else {
      this.host?.advance(dt);
      this.syncHud();
    }
    this.selection.refresh();
    this.orders.update();
  }

  /** Time since the last tick, or 0 if the source interpolates by itself. */
  public get interpolationDeltaSec(): number {
    return this.host ? Math.min(this.host.subTickSec, SIM_TICK_DT) : 0;
  }

  /**
   * Normalized sub-tick interpolation factor `[0, 1]` between `Prev` and `Pos` for simulated
   * projectiles (`TankShell`, `Bazooka`, `HeliRocket`). Freezes cleanly when paused and returns
   * `1.0` for multiplayer/replay where `NetClient` steps ballistics per render frame.
   */
  public get projectileInterpAlpha(): number {
    return this.host ? Math.max(0, Math.min(1, this.host.subTickSec / SIM_TICK_DT)) : 1;
  }

  private syncHud(): void {
    if (!this.host) return;
    const hu = this.views.hudU32;
    const hf = this.views.hudF32;

    this.localPlayerId = hu[HudWord.LocalPlayerId];
    this.localTeamId = hu[HudWord.LocalTeamId];
    this.telemetry.credits = Math.floor(hf[HudWord.Credits]);
    this.telemetry.incomePerSec = hf[HudWord.IncomePerSec];
    this.telemetry.unitCapUsed = hu[HudWord.UnitCount];
    this.telemetry.unitCapMax = hu[HudWord.UnitCap] || vars.economy.unit_cap;
    this.telemetry.engineerRespawnSec = hf[HudWord.EngineerRespawnSec];

    const rawArtyCd = hf[HudWord.ArtilleryCooldownSec];
    this.telemetry.artilleryCooldownSec =
      Number.isFinite(rawArtyCd) && rawArtyCd > 0 ? rawArtyCd : 0;
    const rawSmokeCd = hf[HudWord.SmokeCooldownSec];
    this.telemetry.smokeCooldownSec =
      Number.isFinite(rawSmokeCd) && rawSmokeCd > 0 ? rawSmokeCd : 0;
    this.telemetry.smokeCloudCount = Math.min(MAX_SMOKE_CLOUDS, hu[HudWord.SmokeCloudCount] | 0);

    const winTeam = hu[HudWord.WinningTeam];
    this.telemetry.winnerTeam = winTeam === 255 ? null : winTeam;

    const selBldgId = hu[HudWord.SelectedBuildingId];
    const qLen = Math.min(20, hu[HudWord.SelectedBuildingQueueLen]);
    if (selBldgId > 0) {
      const prog = hf[HudWord.SelectedBuildingProgress];
      const p0 = hu[HudWord.SelectedBuildingQueuePacked0];
      const p1 = hu[HudWord.SelectedBuildingQueuePacked1];
      const prevQueue = this.buildingQueues.get(selBldgId);
      const items: ProductionQueueItem[] = [];
      for (let i = 0; i < qLen; i++) {
        let kind: UnitKind;
        if (i < 8) {
          const word = i < 4 ? p0 : p1;
          kind = (word >>> ((i & 3) * 8)) & 0xff;
        } else {
          kind = prevQueue?.[i]?.unitKind ?? (p0 & 0xff);
        }
        items.push({ unitKind: kind, progress: i === 0 ? prog : 0 });
      }
      this.buildingQueues.set(selBldgId, items);
    }
  }

  // --- About the match ---

  public getMapFeatures(): MapFeatures {
    return this.cachedMapFeatures;
  }

  public getMapBuildings(): readonly MapBuilding[] {
    return this.cachedMapBuildings;
  }

  public getGitCommit(): string | null {
    return this.cachedGitCommit;
  }

  public getAiCatalog(): AiProfileInfo[] {
    return this.cachedAiCatalog.map((p) => ({ ...p }));
  }

  public getActiveBotProfiles(): ActiveBotProfileInfo[] {
    return this.cachedActiveBotProfiles.map((b) => ({ ...b }));
  }

  /**
   * Returns authoritative passive income (cr/s) for any player slot `0..31`
   * (including AI difficulty base-income scaling and captured Oil Derricks).
   */
  public getPlayerIncome(playerId: number): number {
    const known = this.cachedPlayerIncomes?.[playerId];
    if (known !== undefined) return known;
    return playerId === this.localPlayerId ? this.telemetry.incomePerSec : 0;
  }

  /** Number of players on each team. Offline, the human is always on team 0. */
  public getTeamSizes(): Map<number, number> {
    const teams = this.multiplayerTeams ?? [
      0,
      ...this.cachedActiveBotProfiles.map((b) => b.team_id),
    ];
    const sizes = new Map<number, number>();
    for (const t of teams) sizes.set(t, (sizes.get(t) ?? 0) + 1);
    return sizes;
  }

  public getCredits(): number {
    return this.telemetry.credits;
  }

  public getArtilleryCooldownSec(): number {
    return this.telemetry.artilleryCooldownSec;
  }

  public getArtilleryCost(): number {
    return vars.artillery.cost;
  }

  public getSmokeCooldownSec(): number {
    return this.telemetry.smokeCooldownSec;
  }

  public getSmokeCost(): number {
    return vars.smoke.cost;
  }

  public getSmokeCloudCount(): number {
    return Math.min(MAX_SMOKE_CLOUDS, this.views.hudU32[HudWord.SmokeCloudCount] | 0);
  }

  public get smokeClouds(): Float32Array {
    return this.views.smokeClouds;
  }
}
