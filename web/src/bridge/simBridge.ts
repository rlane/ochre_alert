import {
  ARTILLERY_COST,
  BUILDING_STRIDE_WORDS,
  BuildingFlags,
  BuildingKind,
  BuildingWord,
  COMMAND_RING_CAPACITY,
  COMMAND_STRIDE_WORDS,
  CommandFlags,
  CommandRingHeaderWord,
  CommandType,
  CommandWord,
  FowState,
  HeaderWord,
  HudWord,
  MAX_FX_EVENTS,
  MAX_SMOKE_CLOUDS,
  MAX_UNITS,
  PLAYER_HUD_WORDS,
  SIM_TICK_DT,
  SMOKE_COST,
  SNAPSHOT_HEADER_WORDS,
  SimFlags,
  TerrainKind,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
  attachSnapshotViews,
  createLocalSnapshotViews,
  packCommandSender,
  type SnapshotViews,
  type WasmBufferPointers,
} from './abi';
import {
  DEFAULT_AI_CATALOG,
  DEFAULT_AI_DIFFICULTY,
  DEFAULT_AI_PROFILE_ID,
  aiIncomeMultiplierForDifficulty,
  clampAiDifficulty,
  parseActiveBotProfilesJson,
  parseAiCatalogJson,
  type ActiveBotProfileInfo,
  type AiProfileInfo,
} from './aiCatalog';
import {
  emptyMapFeatures,
  parseMapFeaturesJson,
  type MapFeatures,
} from './mapFeatures';
import { MockTypedArraySim } from './mockSim';
import { footprintTileBounds } from './placementRules';
import type { WorkerInboundMessage, WorkerOutboundMessage } from './wasmWorker';

declare const __HAS_WASM_PKG__: boolean;
declare const __HAS_WASM_SINGLE_PKG__: boolean;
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
  | 'LOCAL_TYPED_ARRAY'
  | 'MULTIPLAYER'
  | 'SPECTATOR'
  | 'REPLAY';

export interface ProductionQueueItem {
  unitKind: UnitKind;
  progress: number; // 0..1
}

export interface PlayerHudTelemetry {
  credits: number;
  incomePerSec: number;
  unitCapUsed: number;
  unitCapMax: number;
  engineerRespawnSec: number;
  winnerTeam: number | null; // null = match in progress
  artilleryCooldownSec: number;
  artilleryCost: number;
  smokeCooldownSec: number;
  smokeCost: number;
  smokeCloudCount: number;
}

export interface PlayerOrderTarget {
  x: number;
  z: number;
  issuedTick: number;
  sawMoving: boolean;
}

export interface OrderChainWaypoint {
  kind: string;
  x: number;
  z: number;
}

export interface UnitOrderChain {
  unit_id: number;
  x: number;
  z: number;
  waypoints: OrderChainWaypoint[];
}

export interface ExternalCommandSink {
  sendMove(unitIds: number[], x: number, z: number, shiftQueue: boolean): void;
  sendFormationMove(unitIds: number[], x0: number, z0: number, x1: number, z1: number, shiftQueue: boolean): void;
  sendAttackEntity(unitIds: number[], targetEntityId: number, shiftQueue: boolean): void;
  sendStop(unitIds: number[]): void;
  sendFortify(unitIds: number[], mode: number): void;
  sendGarrison(unitIds: number[], buildingId: number, shiftQueue: boolean): void;
  sendUngarrison(buildingId: number): void;
  sendBuildOrder(engineerId: number, kind: BuildingKind, x: number, z: number, shiftQueue: boolean): void;
  sendRepairOrAssist(engineerIds: number[], buildingId: number, shiftQueue: boolean): void;
  sendCollectScrap(engineerIds: number[], scrapId: number, x: number, z: number, shiftQueue: boolean): void;
  sendEngineerAutoMode(engineerIds: number[], autoRepair: boolean, autoReclaim: boolean, cx: number, cz: number): void;
  sendReturnToHelipad(heliIds: number[], helipadId: number, shiftQueue: boolean): void;
  sendQueueUnit(buildingId: number, unitKind: UnitKind): void;
  sendCancelQueue(buildingId: number, slot: number): void;
  sendSetRally(buildingId: number, x: number, z: number): void;
  sendHoldFire(unitIds: number[], mode: number): void;
  sendRepairUnit(engineerIds: number[], targetUnitId: number, shiftQueue: boolean): void;
  sendRepairAtBuilding(unitIds: number[], buildingId: number, shiftQueue: boolean): void;
  sendEjectDocked(buildingId: number): void;
  sendArtilleryCall(x: number, z: number): void;
  sendSmokeCall(x: number, z: number): void;
}

interface DirectWasmSim {
  tick(): void;
  step_elapsed_ms(elapsedMs: number, maxSteps: number): number;
  front_buffer_index(): number;
  snapshot_header_ptr(): number;
  hud_ptr?(): number;
  units_ptr(): number;
  buildings_ptr(): number;
  scrap_ptr(): number;
  projectiles_ptr(): number;
  fx_events_ptr?(): number;
  smoke_clouds_ptr?(): number;
  terrain_heights_ptr(): number;
  terrain_types_ptr(): number;
  river_sdf_ptr?(): number;
  river_sdf_len?(): number;
  map_features_json?(): string;
  fow_grid_ptr(): number;
  command_ring_header_ptr(): number;
  command_ring_data_ptr(): number;
  abi_version(): number;
  parallel_enabled(): boolean;
  set_last_tick_ms?(ms: number): void;
  load_scenario?(name: string): void;
  load_checkpoint?(bytes: Uint8Array): void;
  save_checkpoint?(): Uint8Array;
  set_paused?(paused: boolean): void;
  is_paused?(): boolean;
  step_ticks?(count: number): void;
  pathing_telemetry_json?(): string;
  reset_motion_metrics?(): void;
  preview_formation_slots?(x0: number, z0: number, x1: number, z1: number): Float32Array;
  selected_order_chains_json?(): string;
  select_entity_ids?(ids: Uint32Array): number;
  select_building_ids?(ids: Uint32Array): number;
  can_place_building?(gx: number, gz: number, kind: number, teamId: number): boolean;
  ai_catalog_json?(): string;
  active_bot_profiles_json?(): string;
  export_bug_report_json?(clientMetaJson: string): string;
  export_bug_report_with_details_json?(
    description: string,
    screenshotPngB64: string,
    clientMetaJson: string
  ): string;
  load_bug_report_state?(json: string): void;
  start_skirmish?(seed: number, playerCount: number, teamCount: number): void;
  init_multiplayer_map?(
    seed: number,
    mapWidth: number,
    mapHeight: number,
    teamCount: number
  ): void;
  build_git_commit?(): string;
  start_skirmish_with_bots?(
    seed: number,
    playerCount: number,
    teamCount: number,
    botProfilesJson: string
  ): void;
  start_skirmish_with_bots_sized?(
    seed: number,
    playerCount: number,
    teamCount: number,
    mapWidth: number,
    mapHeight: number,
    botProfilesJson: string
  ): void;
  start_skirmish_with_bots_configured?(
    seed: number,
    playerCount: number,
    teamCount: number,
    mapWidth: number,
    mapHeight: number,
    botProfilesJson: string,
    aiDifficulty: number
  ): void;
  player_income_per_sec?(playerId: number): number;
}

export function getBuildingProductionOptions(kind: BuildingKind): readonly UnitKind[] {
  if (kind === BuildingKind.Barracks) return [UnitKind.Infantry, UnitKind.Engineer];
  if (kind === BuildingKind.Factory) return [UnitKind.Tank];
  if (kind === BuildingKind.Helipad) return [UnitKind.Helicopter];
  return [];
}

export function getMultiBuildingProductionOptions(kinds: readonly BuildingKind[]): UnitKind[] {
  const out: UnitKind[] = [];
  const seen = new Set<UnitKind>();
  // Preserve stable canonical order: Barracks -> Factory -> Helipad
  const order: BuildingKind[] = [BuildingKind.Barracks, BuildingKind.Factory, BuildingKind.Helipad];
  for (const bk of order) {
    if (!kinds.includes(bk)) continue;
    for (const uk of getBuildingProductionOptions(bk)) {
      if (!seen.has(uk)) {
        seen.add(uk);
        out.push(uk);
      }
    }
  }
  return out;
}

export function buildingCanProduceUnit(bKind: BuildingKind, uKind: UnitKind): boolean {
  return getBuildingProductionOptions(bKind).includes(uKind);
}

export const UNIT_COSTS: Record<UnitKind, number> = {
  [UnitKind.Engineer]: 100,
  [UnitKind.Infantry]: 80,
  [UnitKind.Tank]: 400,
  [UnitKind.Helicopter]: 650,
};

export const BUILDING_COSTS: Record<number, number> = {
  [BuildingKind.Barracks]: 1200,
  [BuildingKind.Factory]: 2200,
  [BuildingKind.Helipad]: 2000,
};

export const BUILDING_FOREST_CLEARANCE_TILES = 4;
export const SAME_TEAM_BUILDING_KEEPOUT_TILES = 6.0;

export function getBuildingFootprint(kind: BuildingKind): [number, number] {
  switch (kind) {
    case BuildingKind.Barracks:
      return [4, 4];
    case BuildingKind.Factory:
      return [5, 5];
    case BuildingKind.Helipad:
      return [4, 4];
    case BuildingKind.CivilianSmall:
      return [3, 3];
    case BuildingKind.CivilianLarge:
      return [5, 4];
    case BuildingKind.OilDerrick:
      return [4, 4];
    default:
      return [4, 4];
  }
}

function resolveWasmModuleUrl(variant: 'threaded' | 'single' = 'threaded'): string {
  const rawBase = import.meta.env.BASE_URL || '/';
  const base = rawBase.endsWith('/') ? rawBase : `${rawBase}/`;
  const dir = variant === 'single' ? 'wasm-single' : 'wasm';
  return new URL(`${base}${dir}/rts_wasm.js`, globalThis.location.href).href;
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
 * Frontend zero-copy bridge to simulation snapshot buffers (`docs/WASM_BRIDGE_ABI.md`)
 * and multiplayer / replay feeds.
 */
export class SimBridge {
  public views: SnapshotViews;
  public readonly selectedIndices = new Uint32Array(MAX_UNITS);
  public selectedCount = 0;
  public readonly selectedBuildingIds: number[] = [];
  private readonly selectedBuildingSet = new Set<number>();
  private queueRoundRobin = 0;
  private cachedMapFeatures: MapFeatures = emptyMapFeatures();
  private cachedAiCatalog: AiProfileInfo[] = [...DEFAULT_AI_CATALOG];
  private cachedActiveBotProfiles: ActiveBotProfileInfo[] = [];
  private cachedPlayerIncomes: number[] | null = null;
  private lastSkirmishAiDifficulty = DEFAULT_AI_DIFFICULTY;
  private lastSkirmishPlayerCount = 2;
  private cachedGitCommit: string | null =
    typeof __GIT_COMMIT__ === 'string' && __GIT_COMMIT__.trim().length > 0
      ? __GIT_COMMIT__.trim()
      : null;
  private cachedPreviewSlots: Float32Array | null = null;
  private previewReqKey = '';
  private previewInFlight = false;
  private cachedWasmOrderChains: UnitOrderChain[] = [];
  private hasWasmOrderChains = false;
  private orderChainsReqKey = '';
  private orderChainsInFlight = false;
  private canPlaceCacheKey = '';
  private canPlaceCacheValue: boolean | null = null;
  private canPlaceInFlight = false;
  private canPlaceWasmSupported = true;
  /** Called if the simulation worker dies mid-match; the sim is frozen until the next `init`. */
  public onWorkerCrash: (() => void) | null = null;
  /** Team of every player in the current multiplayer match, or null offline. */
  public multiplayerTeams: readonly number[] | null = null;
  private orderVersion = 0;
  public readonly localOrderChains = new Map<number, OrderChainWaypoint[]>();
  private readonly fallbackOrderChains: UnitOrderChain[] = [];
  private readonly seenOrderIds = new Set<number>();
  private readonly liveBuildingIds = new Set<number>();

  public getMapFeatures(): MapFeatures {
    return this.cachedMapFeatures;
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
    const pid = playerId | 0;
    if (pid < 0 || pid >= 32) return 0;
    if (this.directWasmSim && typeof this.directWasmSim.player_income_per_sec === 'function') {
      return this.directWasmSim.player_income_per_sec(pid);
    }
    if (this.cachedPlayerIncomes && pid < this.cachedPlayerIncomes.length) {
      return this.cachedPlayerIncomes[pid];
    }
    if (pid === this.localPlayerId) {
      return this.telemetry.incomePerSec;
    }
    if (pid < this.lastSkirmishPlayerCount) {
      return 10 * aiIncomeMultiplierForDifficulty(this.lastSkirmishAiDifficulty);
    }
    return 0;
  }

  public clearFormationPreviewCache(): void {
    this.cachedPreviewSlots = null;
    this.previewReqKey = '';
  }

  /**
   * Non-blocking per-frame accessor for selected units' multi-hop Shift+RMB order chains.
   * Uses authoritative `SimBridge::selected_order_chains_json()` when available in WASM,
   * with a clean client-side fallback for mock/multiplayer/pre-WASM builds.
   */
  public getSelectedOrderChains(): readonly UnitOrderChain[] {
    if (this.selectedCount === 0) {
      if (this.cachedWasmOrderChains.length > 0) {
        this.cachedWasmOrderChains = [];
      }
      this.orderChainsReqKey = '';
      return this.cachedWasmOrderChains;
    }

    const tick = this.getTick();
    const key = `${tick}:${this.selectedCount}:${this.orderVersion}`;
    if (key !== this.orderChainsReqKey) {
      if (
        this.directWasmSim &&
        typeof this.directWasmSim.selected_order_chains_json === 'function'
      ) {
        this.orderChainsReqKey = key;
        this.hasWasmOrderChains = true;
        try {
          const parsed = JSON.parse(this.directWasmSim.selected_order_chains_json());
          this.cachedWasmOrderChains = Array.isArray(parsed) ? (parsed as UnitOrderChain[]) : [];
        } catch {
          this.cachedWasmOrderChains = [];
        }
      } else if (this.worker && !this.orderChainsInFlight) {
        this.orderChainsReqKey = key;
        this.orderChainsInFlight = true;
        void this.sendWorkerRpc({ type: 'get_selected_order_chains' })
          .then((res) => {
            if (res.ok && typeof res.json === 'string') {
              try {
                const parsed = JSON.parse(res.json);
                if (Array.isArray(parsed)) {
                  if (parsed.length > 0) {
                    this.hasWasmOrderChains = true;
                  }
                  this.cachedWasmOrderChains = parsed as UnitOrderChain[];
                }
              } catch {
                this.cachedWasmOrderChains = [];
              }
            }
          })
          .finally(() => {
            this.orderChainsInFlight = false;
          });
      }
    }

    if (this.hasWasmOrderChains || this.cachedWasmOrderChains.length > 0) {
      return this.cachedWasmOrderChains;
    }

    // Fallback when WASM selected_order_chains_json() is not yet present or in mock/multiplayer mode
    this.fallbackOrderChains.length = 0;
    if (this.localOrderChains.size === 0) return this.fallbackOrderChains;
    const f32 = this.views.unitsF32;
    const u32 = this.views.unitsU32;
    for (let i = 0; i < this.selectedCount; i++) {
      const idx = this.selectedIndices[i];
      const base = idx * UNIT_STRIDE_WORDS;
      const entityId = u32[base + UnitWord.EntityId];
      const wps = this.localOrderChains.get(entityId);
      if (wps && wps.length > 0) {
        this.fallbackOrderChains.push({
          unit_id: entityId,
          x: f32[base + UnitWord.PosX],
          z: f32[base + UnitWord.PosZ],
          waypoints: wps,
        });
      }
    }
    return this.fallbackOrderChains;
  }

  /**
   * Queries exact radius-aware, multi-row, terrain-snapped formation slots from `rts-wasm`
   * (`SimBridge::preview_formation_slots`).
   */
  public async previewFormationSlots(
    x0: number,
    z0: number,
    x1: number,
    z1: number
  ): Promise<Float32Array> {
    if (this.worker) {
      const res = await this.sendWorkerRpc({
        type: 'preview_formation_slots',
        x0,
        z0,
        x1,
        z1,
      });
      if (res.ok && res.slots) {
        this.cachedPreviewSlots = res.slots;
        return res.slots;
      }
      return new Float32Array(0);
    }
    if (
      this.directWasmSim &&
      typeof this.directWasmSim.preview_formation_slots === 'function'
    ) {
      const slots = this.directWasmSim.preview_formation_slots(x0, z0, x1, z1);
      this.cachedPreviewSlots = slots;
      return slots;
    }
    return new Float32Array(0);
  }

  /**
   * Non-blocking per-frame accessor for live right-drag formation preview dots.
   * Refreshes asynchronously from the WASM worker (or synchronously in direct WASM mode)
   * whenever the drag endpoints or selection count change.
   */
  public getFormationPreviewSlots(
    x0: number,
    z0: number,
    x1: number,
    z1: number
  ): Float32Array | null {
    if (this.selectedCount === 0) return null;
    const key = `${this.selectedCount}:${x0.toFixed(1)},${z0.toFixed(1)},${x1.toFixed(1)},${z1.toFixed(1)}`;
    if (key !== this.previewReqKey) {
      if (
        this.directWasmSim &&
        typeof this.directWasmSim.preview_formation_slots === 'function'
      ) {
        this.previewReqKey = key;
        this.cachedPreviewSlots = this.directWasmSim.preview_formation_slots(x0, z0, x1, z1);
      } else if (this.worker && !this.previewInFlight) {
        this.previewReqKey = key;
        this.previewInFlight = true;
        void this.sendWorkerRpc({
          type: 'preview_formation_slots',
          x0,
          z0,
          x1,
          z1,
        })
          .then((res) => {
            if (res.ok && res.slots) {
              this.cachedPreviewSlots = res.slots;
            }
          })
          .finally(() => {
            this.previewInFlight = false;
          });
      }
    }
    return this.cachedPreviewSlots;
  }

  public get selectedBuildingId(): number {
    return this.selectedBuildingIds[0] ?? 0;
  }

  public isBuildingSelected(entityId: number): boolean {
    return entityId > 0 && this.selectedBuildingSet.has(entityId);
  }

  public localPlayerId = 0;
  public localTeamId = 0;

  // Active player-issued order targets strictly keyed by stable entity_id (immune to swap_remove)
  public readonly playerOrderTargets = new Map<number, PlayerOrderTarget>();
  public readonly buildingRallyPoints = new Map<number, { x: number; z: number }>();
  public readonly buildingQueues = new Map<number, ProductionQueueItem[]>();

  public telemetry: PlayerHudTelemetry = {
    credits: 1500,
    incomePerSec: 10,
    unitCapUsed: 0,
    unitCapMax: 120,
    engineerRespawnSec: 0,
    winnerTeam: null,
    artilleryCooldownSec: 0,
    artilleryCost: ARTILLERY_COST,
    smokeCooldownSec: 0,
    smokeCost: SMOKE_COST,
    smokeCloudCount: 0,
  };

  private externalSink: ExternalCommandSink | null = null;
  private externalStepHook: ((dt: number) => void) | null = null;

  private mockSim: MockTypedArraySim | null = null;
  private directWasmSim: DirectWasmSim | null = null;
  private directWasmMemory: WebAssembly.Memory | null = null;
  private worker: Worker | null = null;
  private nextRpcId = 1;
  private readonly pendingRpcs = new Map<
    number,
    (res: Extract<WorkerOutboundMessage, { type: 'rpc_result' }>) => void
  >();
  private pausedState = false;

  private wasmViewCache: [SnapshotViews | null, SnapshotViews | null] = [null, null];
  private wasmViewBacking: ArrayBufferLike | null = null;

  private sourceMode: DataSourceMode = 'LOCAL_TYPED_ARRAY';
  private parallelEnabled = false;
  private statusReason = 'Initializing simulation...';
  private accumulator = 0;
  private measuredTickMs = 0;
  private subTickSec = 0;
  private creditsFloat = 1500;

  constructor() {
    this.views = createLocalSnapshotViews(true);
  }

  public async init(
    seed = 1337,
    unitCount = 2000,
    skirmishPlayers?: number,
    skirmishTeams?: number,
    botProfiles?: readonly string[],
    mapWidth?: number,
    mapHeight?: number,
    aiDifficulty = DEFAULT_AI_DIFFICULTY
  ): Promise<void> {
    this.multiplayerTeams = null;
    this.detachExternalMode();
    this.disposeWasm();
    this.playerOrderTargets.clear();
    this.localOrderChains.clear();
    this.cachedWasmOrderChains = [];
    this.orderChainsReqKey = '';
    this.hasWasmOrderChains = false;
    this.cachedPlayerIncomes = null;
    const clampedDifficulty = clampAiDifficulty(aiDifficulty);
    this.lastSkirmishAiDifficulty = clampedDifficulty;
    this.lastSkirmishPlayerCount = skirmishPlayers ?? 2;
    this.buildingQueues.clear();
    this.buildingRallyPoints.clear();
    this.selectedCount = 0;
    this.telemetry.artilleryCooldownSec = 0;
    this.telemetry.smokeCooldownSec = 0;
    this.telemetry.smokeCloudCount = 0;
    this.clearSelectedBuildingsLocal();

    const botProfilesJson =
      botProfiles && botProfiles.length > 0 ? JSON.stringify(botProfiles) : undefined;
    const hasWasmPkg = typeof __HAS_WASM_PKG__ !== 'undefined' ? __HAS_WASM_PKG__ : false;
    const hasWasmSinglePkg =
      typeof __HAS_WASM_SINGLE_PKG__ !== 'undefined' ? __HAS_WASM_SINGLE_PKG__ : false;
    const isSkirmish = Boolean(skirmishPlayers && skirmishTeams);

    // If coi-serviceworker.js is actively triggering a one-shot reload to enable
    // crossOriginIsolated, skip downloading/booting WASM on the doomed document.
    if (await waitForPendingCoiReload()) {
      this.statusReason = 'Enabling cross-origin isolation...';
      await new Promise<void>((resolve) => {
        globalThis.setTimeout(resolve, 2000);
      });
    }

    if (!hasWasmPkg) {
      this.activateLocalFallback(
        'Local ABI v2 TypedArray Sim (WASM binary not built)',
        isSkirmish,
        skirmishPlayers,
        skirmishTeams,
        botProfiles,
        mapWidth,
        mapHeight
      );
      return;
    }

    const canUseThreadedWasm =
      globalThis.crossOriginIsolated === true &&
      typeof SharedArrayBuffer !== 'undefined' &&
      typeof Worker !== 'undefined';

    if (canUseThreadedWasm) {
      const workerOutcome = await this.tryBootWasmWorker(
        seed,
        unitCount,
        skirmishPlayers,
        skirmishTeams,
        botProfilesJson,
        mapWidth,
        mapHeight,
        clampedDifficulty
      );
      if (workerOutcome === 'shared_ready') {
        return;
      }

      // If `wasm/` was built single-threaded (`use_main_thread_wasm`), boot it directly first;
      // otherwise worker/threaded boot failed, so prefer `wasm-single/` fallback.
      const directVariants: Array<'threaded' | 'single'> =
        workerOutcome === 'use_main_thread_wasm'
          ? hasWasmSinglePkg
            ? ['threaded', 'single']
            : ['threaded']
          : hasWasmSinglePkg
            ? ['single']
            : [];

      for (const variant of directVariants) {
        const ok = await this.tryBootDirectWasm(
          seed,
          unitCount,
          skirmishPlayers,
          skirmishTeams,
          botProfilesJson,
          mapWidth,
          mapHeight,
          variant,
          clampedDifficulty
        );
        if (ok) return;
      }
    } else {
      // Non-isolated environment (e.g. Service Workers blocked / Shift+Reload):
      // boot single-threaded WASM directly from `wasm-single/`, falling back to
      // `wasm/` if `wasm-single/` was not built locally.
      const directVariants: Array<'single' | 'threaded'> = hasWasmSinglePkg
        ? ['single', 'threaded']
        : ['threaded'];

      for (const variant of directVariants) {
        const ok = await this.tryBootDirectWasm(
          seed,
          unitCount,
          skirmishPlayers,
          skirmishTeams,
          botProfilesJson,
          mapWidth,
          mapHeight,
          variant,
          clampedDifficulty
        );
        if (ok) return;
      }
    }

    this.activateLocalFallback(
      'Local ABI v2 TypedArray Sim (WASM fallback)',
      isSkirmish,
      skirmishPlayers,
      skirmishTeams,
      botProfiles,
      mapWidth,
      mapHeight
    );
  }

  /**
   * Switches this bridge to consume snapshots written by `NetClient` or `ReplayPlayer`
   * directly into `this.views`, reusing the exact same zero-copy WebGL2 renderer!
   */
  public attachExternalMode(
    mode: 'MULTIPLAYER' | 'SPECTATOR' | 'REPLAY',
    views: SnapshotViews,
    sink: ExternalCommandSink | null,
    stepHook: (dt: number) => void,
    statusNote: string
  ): void {
    this.disposeWasm();
    this.mockSim = null;
    this.sourceMode = mode;
    this.parallelEnabled = false;
    this.statusReason = statusNote;
    this.views = views;
    this.externalSink = sink;
    this.externalStepHook = stepHook;
    this.selectedCount = 0;
    this.telemetry.artilleryCooldownSec = 0;
    this.telemetry.smokeCooldownSec = 0;
    this.telemetry.smokeCloudCount = 0;
    this.clearSelectedBuildingsLocal();
    this.playerOrderTargets.clear();
    this.localOrderChains.clear();
    this.cachedWasmOrderChains = [];
    this.orderChainsReqKey = '';
    this.hasWasmOrderChains = false;
    this.buildingQueues.clear();
    this.buildingRallyPoints.clear();
  }

  public detachExternalMode(): void {
    this.externalSink = null;
    this.externalStepHook = null;
  }

  private disposeWasm(): void {
    this.worker?.terminate();
    this.worker = null;
    for (const resolve of this.pendingRpcs.values()) {
      resolve({ type: 'rpc_result', reqId: 0, ok: false, error: 'Worker disposed' });
    }
    this.pendingRpcs.clear();
    this.directWasmSim = null;
    this.directWasmMemory = null;
    this.wasmViewCache = [null, null];
    this.wasmViewBacking = null;
    this.pausedState = false;
  }

  private activateLocalFallback(
    reason: string,
    skirmishMode = false,
    skirmishPlayers?: number,
    skirmishTeams?: number,
    botProfiles?: readonly string[],
    mapWidth?: number,
    mapHeight?: number
  ): void {
    this.sourceMode = 'LOCAL_TYPED_ARRAY';
    this.parallelEnabled = false;
    this.statusReason = reason;
    this.views = createLocalSnapshotViews(true, mapWidth, mapHeight);
    this.mockSim = new MockTypedArraySim(this.views, skirmishMode);
    this.cachedMapFeatures = this.mockSim.getMapFeatures();
    if (skirmishMode && skirmishPlayers && skirmishTeams) {
      const bots: ActiveBotProfileInfo[] = [];
      for (let p = 1; p < skirmishPlayers; p++) {
        const pid = botProfiles?.[p - 1] ?? DEFAULT_AI_PROFILE_ID;
        const info = this.cachedAiCatalog.find((c) => c.id === pid) ?? this.cachedAiCatalog[0];
        bots.push({
          player_id: p,
          team_id: p % skirmishTeams,
          profile_id: info.id,
          display_name: info.display_name,
        });
      }
      this.cachedActiveBotProfiles = bots;
    } else {
      this.cachedActiveBotProfiles = [];
    }
  }

  private tryBootWasmWorker(
    seed: number,
    unitCount: number,
    skirmishPlayers?: number,
    skirmishTeams?: number,
    botProfilesJson?: string,
    mapWidth?: number,
    mapHeight?: number,
    aiDifficulty = DEFAULT_AI_DIFFICULTY
  ): Promise<'shared_ready' | 'use_main_thread_wasm' | 'fallback'> {
    if (
      typeof Worker === 'undefined' ||
      typeof SharedArrayBuffer === 'undefined' ||
      globalThis.crossOriginIsolated !== true
    ) {
      return Promise.resolve('use_main_thread_wasm');
    }

    return new Promise((resolve) => {
      let settled = false;
      const finish = (outcome: 'shared_ready' | 'use_main_thread_wasm' | 'fallback') => {
        if (settled) return;
        settled = true;
        resolve(outcome);
      };

      const timeout = window.setTimeout(() => {
        this.worker?.terminate();
        this.worker = null;
        finish('fallback');
      }, 6000);

      try {
        this.canPlaceWasmSupported = true;
        this.worker = new Worker(new URL('./wasmWorker.ts', import.meta.url), {
          type: 'module',
        });

        this.worker.onmessage = (ev: MessageEvent<WorkerOutboundMessage>) => {
          const msg = ev.data;
          if (msg.type === 'shared_ready') {
            window.clearTimeout(timeout);
            this.sourceMode = msg.parallelEnabled ? 'WASM_RAYON' : 'WASM_LIVE';
            this.parallelEnabled = msg.parallelEnabled;
            this.statusReason = msg.parallelEnabled
              ? 'rts-wasm (rayon SharedArrayBuffer)'
              : 'rts-wasm (worker SharedArrayBuffer)';
            this.bindWasmViews(msg.memoryBuffer, true, msg.frontIndex, msg.ptrs);
            this.cachedMapFeatures = parseMapFeaturesJson(msg.mapFeaturesJson) ?? emptyMapFeatures();
            if (msg.aiCatalogJson) {
              this.cachedAiCatalog = parseAiCatalogJson(msg.aiCatalogJson);
            }
            if (msg.activeBotProfilesJson !== undefined) {
              this.cachedActiveBotProfiles = parseActiveBotProfilesJson(msg.activeBotProfilesJson);
            }
            if (msg.playerIncomes) {
              this.cachedPlayerIncomes = msg.playerIncomes;
            }
            if (msg.gitCommit && msg.gitCommit.trim()) {
              this.cachedGitCommit = msg.gitCommit.trim();
            }
            finish('shared_ready');
          } else if (msg.type === 'swap') {
            this.measuredTickMs = msg.lastTickMs;
            if (!this.pausedState) {
              this.subTickSec = 0;
            }
            if (msg.playerIncomes) {
              this.cachedPlayerIncomes = msg.playerIncomes;
            }
            this.bindWasmViews(msg.memoryBuffer, true, msg.frontIndex, msg.ptrs);
          } else if (msg.type === 'rpc_result') {
            if (msg.memoryBuffer && msg.ptrs !== undefined && msg.frontIndex !== undefined) {
              this.subTickSec = this.pausedState ? SIM_TICK_DT : 0;
              this.bindWasmViews(msg.memoryBuffer, true, msg.frontIndex, msg.ptrs);
            }
            if (msg.mapFeaturesJson !== undefined) {
              this.cachedMapFeatures = parseMapFeaturesJson(msg.mapFeaturesJson) ?? emptyMapFeatures();
            }
            if (msg.activeBotProfilesJson !== undefined) {
              this.cachedActiveBotProfiles = parseActiveBotProfilesJson(msg.activeBotProfilesJson);
            }
            if (msg.playerIncomes) {
              this.cachedPlayerIncomes = msg.playerIncomes;
            }
            if (msg.gitCommit && msg.gitCommit.trim()) {
              this.cachedGitCommit = msg.gitCommit.trim();
            }
            const resolver = this.pendingRpcs.get(msg.reqId);
            if (resolver) {
              this.pendingRpcs.delete(msg.reqId);
              resolver(msg);
            }
          } else if (msg.type === 'use_main_thread_wasm') {
            window.clearTimeout(timeout);
            this.worker?.terminate();
            this.worker = null;
            finish('use_main_thread_wasm');
          } else {
            window.clearTimeout(timeout);
            this.worker?.terminate();
            this.worker = null;
            finish('fallback');
          }
        };

        this.worker.onerror = () => {
          const crashedAfterBoot = settled;
          window.clearTimeout(timeout);
          this.worker?.terminate();
          this.worker = null;
          for (const resolveRpc of this.pendingRpcs.values()) {
            resolveRpc({ type: 'rpc_result', reqId: 0, ok: false, error: 'Worker runtime error' });
          }
          this.pendingRpcs.clear();
          finish('use_main_thread_wasm');
          if (crashedAfterBoot) this.onWorkerCrash?.();
        };

        this.worker.postMessage({
          type: 'init',
          seed,
          unitCount,
          skirmishPlayers,
          skirmishTeams,
          botProfilesJson,
          mapWidth,
          mapHeight,
          aiDifficulty,
          wasmModuleUrl: resolveWasmModuleUrl('threaded'),
        });
      } catch {
        window.clearTimeout(timeout);
        finish('use_main_thread_wasm');
      }
    });
  }

  private async tryBootDirectWasm(
    seed: number,
    unitCount: number,
    skirmishPlayers?: number,
    skirmishTeams?: number,
    botProfilesJson?: string,
    mapWidth?: number,
    mapHeight?: number,
    variant: 'threaded' | 'single' = 'threaded',
    aiDifficulty = DEFAULT_AI_DIFFICULTY
  ): Promise<boolean> {
    try {
      const wasmModuleUrl = resolveWasmModuleUrl(variant);
      const mod = await import(/* @vite-ignore */ wasmModuleUrl);
      const wasmExports = typeof mod.default === 'function' ? await mod.default() : null;
      const memory: WebAssembly.Memory | undefined = wasmExports?.memory;
      if (!memory || typeof mod.SimBridge !== 'function') {
        return false;
      }

      let sim: DirectWasmSim;
      if (skirmishPlayers && skirmishTeams) {
        if (typeof mod.SimBridge.new_skirmish_with_bots_configured === 'function') {
          sim = mod.SimBridge.new_skirmish_with_bots_configured(
            seed,
            skirmishPlayers,
            skirmishTeams,
            mapWidth ?? 256,
            mapHeight ?? 256,
            botProfilesJson ?? '[]',
            aiDifficulty
          );
        } else if (
          (mapWidth || mapHeight) &&
          typeof mod.SimBridge.new_skirmish_with_bots_sized === 'function'
        ) {
          sim = mod.SimBridge.new_skirmish_with_bots_sized(
            seed,
            skirmishPlayers,
            skirmishTeams,
            mapWidth ?? 256,
            mapHeight ?? 256,
            botProfilesJson ?? '[]'
          );
        } else if (botProfilesJson && typeof mod.SimBridge.new_skirmish_with_bots === 'function') {
          sim = mod.SimBridge.new_skirmish_with_bots(
            seed,
            skirmishPlayers,
            skirmishTeams,
            botProfilesJson
          );
        } else if (typeof mod.SimBridge.new_skirmish === 'function') {
          sim = mod.SimBridge.new_skirmish(seed, skirmishPlayers, skirmishTeams);
        } else {
          sim = new mod.SimBridge(seed, unitCount);
        }
      } else {
        sim = new mod.SimBridge(seed, unitCount);
      }
      this.directWasmSim = sim;
      this.directWasmMemory = memory;
      const isShared =
        typeof SharedArrayBuffer !== 'undefined' && memory.buffer instanceof SharedArrayBuffer;

      const ptrs = this.readDirectWasmPointers(sim, memory.buffer);
      this.bindWasmViews(memory.buffer, isShared, sim.front_buffer_index(), ptrs);
      this.cachedMapFeatures =
        typeof sim.map_features_json === 'function'
          ? parseMapFeaturesJson(sim.map_features_json()) ?? emptyMapFeatures()
          : emptyMapFeatures();
      const catJson =
        typeof mod.ai_catalog_json === 'function'
          ? mod.ai_catalog_json()
          : typeof sim.ai_catalog_json === 'function'
            ? sim.ai_catalog_json()
            : undefined;
      if (catJson) {
        this.cachedAiCatalog = parseAiCatalogJson(catJson);
      }
      if (typeof sim.active_bot_profiles_json === 'function') {
        this.cachedActiveBotProfiles = parseActiveBotProfilesJson(sim.active_bot_profiles_json());
      }
      const wasmCommit =
        typeof mod.build_git_commit === 'function'
          ? mod.build_git_commit()
          : typeof mod.SimBridge?.build_git_commit === 'function'
            ? mod.SimBridge.build_git_commit()
            : typeof sim.build_git_commit === 'function'
              ? sim.build_git_commit()
              : undefined;
      if (typeof wasmCommit === 'string' && wasmCommit.trim()) {
        this.cachedGitCommit = wasmCommit.trim();
      }

      this.parallelEnabled =
        typeof sim.parallel_enabled === 'function' ? Boolean(sim.parallel_enabled()) : false;
      this.sourceMode = this.parallelEnabled ? 'WASM_RAYON' : 'WASM_LIVE';
      this.statusReason = 'rts-wasm (zero-copy linear memory)';
      return true;
    } catch {
      return false;
    }
  }

  private readDirectWasmPointers(
    sim: DirectWasmSim,
    memoryBuffer: ArrayBufferLike
  ): WasmBufferPointers {
    const headerPtr = sim.snapshot_header_ptr();
    const hdr = new Uint32Array(memoryBuffer, headerPtr, SNAPSHOT_HEADER_WORDS);
    const hudPtr = typeof sim.hud_ptr === 'function' ? sim.hud_ptr() : headerPtr;
    const hud = new Uint32Array(memoryBuffer, hudPtr, PLAYER_HUD_WORDS);
    const cmdHeaderPtr = sim.command_ring_header_ptr();
    const cmdHdr = new Uint32Array(memoryBuffer, cmdHeaderPtr, 4);

    return {
      headerPtr,
      hudPtr,
      unitsPtr: sim.units_ptr(),
      buildingsPtr: sim.buildings_ptr(),
      scrapPtr: sim.scrap_ptr(),
      projectilesPtr: sim.projectiles_ptr(),
      fxEventsPtr: typeof sim.fx_events_ptr === 'function' ? sim.fx_events_ptr() : sim.projectiles_ptr(),
      smokeCloudsPtr: typeof sim.smoke_clouds_ptr === 'function' ? sim.smoke_clouds_ptr() : 0,
      terrainHeightsPtr: sim.terrain_heights_ptr(),
      terrainTypesPtr: sim.terrain_types_ptr(),
      riverSdfPtr: typeof sim.river_sdf_ptr === 'function' ? sim.river_sdf_ptr() : 0,
      riverSdfLen: typeof sim.river_sdf_len === 'function' ? sim.river_sdf_len() : 0,
      fowGridPtr: sim.fow_grid_ptr(),
      cmdHeaderPtr,
      cmdRingPtr: sim.command_ring_data_ptr(),
      maxUnits: hdr[HeaderWord.MaxUnits],
      maxBuildings: hdr[HeaderWord.MaxBuildings],
      maxScrap: hdr[HeaderWord.MaxScrap],
      maxProjectiles: hdr[HeaderWord.MaxProjectiles],
      maxFxEvents: typeof sim.hud_ptr === 'function' ? (hud[HudWord.MaxFxEvents] || MAX_FX_EVENTS) : MAX_FX_EVENTS,
      mapWidth: hdr[HeaderWord.MapWidth],
      mapHeight: hdr[HeaderWord.MapHeight],
      cmdCapacity: cmdHdr[2] || COMMAND_RING_CAPACITY,
    };
  }

  private bindWasmViews(
    backing: ArrayBufferLike,
    isShared: boolean,
    frontIndex: number,
    ptrs: WasmBufferPointers
  ): void {
    const idx = frontIndex & 1;
    if (this.wasmViewBacking !== backing) {
      this.wasmViewBacking = backing;
      this.wasmViewCache = [null, null];
    }
    let cached = this.wasmViewCache[idx];
    if (
      !cached ||
      cached.headerU32.byteOffset !== ptrs.headerPtr ||
      cached.terrainHeights.byteOffset !== ptrs.terrainHeightsPtr ||
      cached.terrainTypes.byteOffset !== ptrs.terrainTypesPtr ||
      cached.fowGrid.byteOffset !== ptrs.fowGridPtr ||
      (cached.riverSdf?.byteOffset ?? 0) !== (ptrs.riverSdfPtr ?? 0) ||
      (ptrs.smokeCloudsPtr ? cached.smokeClouds.byteOffset !== ptrs.smokeCloudsPtr : false)
    ) {
      cached = attachSnapshotViews(backing, isShared, ptrs);
      this.wasmViewCache[idx] = cached;
    }
    this.views = cached;
  }

  public get dataSource(): DataSourceMode {
    return this.sourceMode;
  }

  public get isPaused(): boolean {
    return this.pausedState;
  }

  private sendWorkerRpc(
    payload:
      | { type: 'load_scenario'; name: string }
      | { type: 'load_checkpoint'; bytes: Uint8Array }
      | { type: 'save_checkpoint' }
      | { type: 'set_paused'; paused: boolean }
      | { type: 'step_ticks'; count: number }
      | { type: 'get_pathing_telemetry' }
      | { type: 'reset_motion_metrics' }
      | { type: 'preview_formation_slots'; x0: number; z0: number; x1: number; z1: number }
      | { type: 'get_selected_order_chains' }
      | { type: 'select_entity_ids'; ids: Uint32Array }
      | { type: 'select_building_ids'; ids: Uint32Array }
      | { type: 'can_place_building'; gx: number; gz: number; kind: number; teamId: number }
      | {
          type: 'export_bug_report';
          clientMetaJson: string;
          description?: string;
          screenshotPngB64?: string;
        }
      | { type: 'load_bug_report'; json: string }
      | {
          type: 'init_multiplayer_terrain';
          seed: number;
          mapWidth: number;
          mapHeight: number;
          playerCount: number;
          teamCount: number;
        }
  ): Promise<Extract<WorkerOutboundMessage, { type: 'rpc_result' }>> {
    if (!this.worker) {
      return Promise.resolve({
        type: 'rpc_result',
        reqId: 0,
        ok: false,
        error: 'Worker not active',
      });
    }
    const reqId = this.nextRpcId++;
    return new Promise((resolve) => {
      this.pendingRpcs.set(reqId, resolve);
      this.worker!.postMessage({ ...payload, reqId } as WorkerInboundMessage);
    });
  }

  /**
   * Rebinds zero-copy TypedArray views immediately if direct (non-shared) WASM linear
   * memory grew during a large allocation (e.g., checkpoint or bug report export).
   */
  private ensureDirectWasmViewsFresh(): void {
    if (!this.directWasmSim || !this.directWasmMemory) return;
    const buf = this.directWasmMemory.buffer;
    if (this.wasmViewBacking !== buf) {
      const isShared =
        typeof SharedArrayBuffer !== 'undefined' && buf instanceof SharedArrayBuffer;
      const ptrs = this.readDirectWasmPointers(this.directWasmSim, buf);
      this.bindWasmViews(buf, isShared, this.directWasmSim.front_buffer_index(), ptrs);
    }
  }

  public async setPaused(paused: boolean): Promise<void> {
    this.pausedState = paused;
    if (this.worker) {
      const res = await this.sendWorkerRpc({ type: 'set_paused', paused });
      if (!res.ok) {
        const msg = res.error ?? 'WASM set_paused failed';
        console.error('[WASM_RPC_ERROR] set_paused:', msg);
        throw new Error(msg);
      }
      return;
    }
    if (this.directWasmSim && typeof this.directWasmSim.set_paused === 'function') {
      this.directWasmSim.set_paused(paused);
      this.ensureDirectWasmViewsFresh();
    } else if (this.mockSim) {
      this.pushCommand(CommandType.SetSimPaused, CommandFlags.None, 0, paused ? 1 : 0);
    }
  }

  public async stepTicks(count: number): Promise<number> {
    const n = Math.max(1, count | 0);
    if (this.worker) {
      const res = await this.sendWorkerRpc({ type: 'step_ticks', count: n });
      if (!res.ok) {
        const msg = res.error ?? 'WASM step_ticks failed';
        console.error('[WASM_RPC_ERROR] step_ticks:', msg);
        throw new Error(msg);
      }
      this.syncHudFromAbiV2();
      this.refreshSelectedCache();
      return res.tick ?? this.getTick();
    }
    if (this.directWasmSim && this.directWasmMemory) {
      if (typeof this.directWasmSim.step_ticks === 'function') {
        this.directWasmSim.step_ticks(n);
      } else {
        for (let i = 0; i < n; i++) this.directWasmSim.tick();
      }
      const buf = this.directWasmMemory.buffer;
      const isShared =
        typeof SharedArrayBuffer !== 'undefined' && buf instanceof SharedArrayBuffer;
      this.subTickSec = this.pausedState ? SIM_TICK_DT : 0;
      this.bindWasmViews(
        buf,
        isShared,
        this.directWasmSim.front_buffer_index(),
        this.readDirectWasmPointers(this.directWasmSim, buf)
      );
      this.syncHudFromAbiV2();
      this.refreshSelectedCache();
      return this.getTick();
    }
    if (this.mockSim) {
      for (let i = 0; i < n; i++) this.mockSim.step(SIM_TICK_DT);
      this.refreshSelectedCache();
      return this.getTick();
    }
    return this.getTick();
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

  /** Whether scenarios and checkpoints can be loaded without calling `init` first. */
  public get hasLocalSim(): boolean {
    return this.worker !== null || this.directWasmSim !== null;
  }

  public async loadScenario(name: string): Promise<boolean> {
    this.detachExternalMode();
    if (this.worker) {
      const res = await this.sendWorkerRpc({ type: 'load_scenario', name });
      if (!res.ok) {
        const msg = res.error ?? `WASM load_scenario(${name}) failed`;
        console.error('[WASM_RPC_ERROR] load_scenario:', msg);
        throw new Error(msg);
      }
      this.selectedCount = 0;
      this.clearSelectedBuildingsLocal();
      this.playerOrderTargets.clear();
      this.buildingQueues.clear();
      this.buildingRallyPoints.clear();
      this.syncHudFromAbiV2();
      this.refreshSelectedCache();
      return true;
    }
    if (this.directWasmSim && this.directWasmMemory && typeof this.directWasmSim.load_scenario === 'function') {
      this.directWasmSim.load_scenario(name);
      const buf = this.directWasmMemory.buffer;
      const isShared =
        typeof SharedArrayBuffer !== 'undefined' && buf instanceof SharedArrayBuffer;
      this.subTickSec = this.pausedState ? SIM_TICK_DT : 0;
      this.bindWasmViews(
        buf,
        isShared,
        this.directWasmSim.front_buffer_index(),
        this.readDirectWasmPointers(this.directWasmSim, buf)
      );
      this.cachedMapFeatures =
        typeof this.directWasmSim.map_features_json === 'function'
          ? parseMapFeaturesJson(this.directWasmSim.map_features_json()) ?? emptyMapFeatures()
          : emptyMapFeatures();
      if (typeof this.directWasmSim.active_bot_profiles_json === 'function') {
        this.cachedActiveBotProfiles = parseActiveBotProfilesJson(
          this.directWasmSim.active_bot_profiles_json()
        );
      }
      this.selectedCount = 0;
      this.clearSelectedBuildingsLocal();
      this.playerOrderTargets.clear();
      this.buildingQueues.clear();
      this.buildingRallyPoints.clear();
      this.syncHudFromAbiV2();
      this.refreshSelectedCache();
      return true;
    }
    return false;
  }

  public async loadCheckpoint(bytes: Uint8Array): Promise<boolean> {
    this.detachExternalMode();
    if (this.worker) {
      const res = await this.sendWorkerRpc({ type: 'load_checkpoint', bytes });
      if (!res.ok) {
        const msg = res.error ?? 'WASM load_checkpoint failed';
        console.error('[WASM_RPC_ERROR] load_checkpoint:', msg);
        throw new Error(msg);
      }
      this.selectedCount = 0;
      this.clearSelectedBuildingsLocal();
      this.playerOrderTargets.clear();
      this.buildingQueues.clear();
      this.buildingRallyPoints.clear();
      this.syncHudFromAbiV2();
      this.refreshSelectedCache();
      return true;
    }
    if (
      this.directWasmSim &&
      this.directWasmMemory &&
      typeof this.directWasmSim.load_checkpoint === 'function'
    ) {
      this.directWasmSim.load_checkpoint(bytes);
      const buf = this.directWasmMemory.buffer;
      const isShared =
        typeof SharedArrayBuffer !== 'undefined' && buf instanceof SharedArrayBuffer;
      this.subTickSec = this.pausedState ? SIM_TICK_DT : 0;
      this.bindWasmViews(
        buf,
        isShared,
        this.directWasmSim.front_buffer_index(),
        this.readDirectWasmPointers(this.directWasmSim, buf)
      );
      this.cachedMapFeatures =
        typeof this.directWasmSim.map_features_json === 'function'
          ? parseMapFeaturesJson(this.directWasmSim.map_features_json()) ?? emptyMapFeatures()
          : emptyMapFeatures();
      if (typeof this.directWasmSim.active_bot_profiles_json === 'function') {
        this.cachedActiveBotProfiles = parseActiveBotProfilesJson(
          this.directWasmSim.active_bot_profiles_json()
        );
      }
      this.selectedCount = 0;
      this.clearSelectedBuildingsLocal();
      this.playerOrderTargets.clear();
      this.buildingQueues.clear();
      this.buildingRallyPoints.clear();
      this.syncHudFromAbiV2();
      this.refreshSelectedCache();
      return true;
    }
    return false;
  }

  public async saveCheckpoint(): Promise<Uint8Array | null> {
    if (this.worker) {
      const res = await this.sendWorkerRpc({ type: 'save_checkpoint' });
      if (!res.ok) {
        const msg = res.error ?? 'WASM save_checkpoint failed';
        console.error('[WASM_RPC_ERROR] save_checkpoint:', msg);
        throw new Error(msg);
      }
      return res.bytes ?? null;
    }
    if (this.directWasmSim && typeof this.directWasmSim.save_checkpoint === 'function') {
      const bytes = this.directWasmSim.save_checkpoint();
      this.ensureDirectWasmViewsFresh();
      return bytes;
    }
    return null;
  }

  public async exportBugReportJson(
    clientMeta: Record<string, unknown>,
    description = '',
    screenshotPngB64 = ''
  ): Promise<string | null> {
    const metaJson = JSON.stringify(clientMeta);
    if (this.worker) {
      const res = await this.sendWorkerRpc({
        type: 'export_bug_report',
        clientMetaJson: metaJson,
        description,
        screenshotPngB64,
      });
      if (res.ok && res.json) return res.json;
      return null;
    }
    if (this.directWasmSim) {
      if (typeof this.directWasmSim.export_bug_report_with_details_json === 'function') {
        const out = this.directWasmSim.export_bug_report_with_details_json(
          description,
          screenshotPngB64,
          metaJson
        );
        this.ensureDirectWasmViewsFresh();
        return out;
      }
      if (typeof this.directWasmSim.export_bug_report_json === 'function') {
        const raw = this.directWasmSim.export_bug_report_json(metaJson);
        this.ensureDirectWasmViewsFresh();
        if (description || screenshotPngB64) {
          const parsed = JSON.parse(raw) as Record<string, unknown>;
          parsed.description = description;
          if (screenshotPngB64) {
            parsed.screenshot_png_b64 = screenshotPngB64;
          }
          return JSON.stringify(parsed, null, 2);
        }
        return raw;
      }
    }
    return null;
  }

  public async loadBugReportState(json: string): Promise<boolean> {
    this.detachExternalMode();
    if (this.worker) {
      const res = await this.sendWorkerRpc({ type: 'load_bug_report', json });
      if (!res.ok) {
        const msg = res.error ?? 'WASM load_bug_report_state failed';
        throw new Error(msg);
      }
      this.selectedCount = 0;
      this.clearSelectedBuildingsLocal();
      this.playerOrderTargets.clear();
      this.buildingQueues.clear();
      this.buildingRallyPoints.clear();
      this.syncHudFromAbiV2();
      this.refreshSelectedCache();
      return true;
    }
    if (
      this.directWasmSim &&
      this.directWasmMemory &&
      typeof this.directWasmSim.load_bug_report_state === 'function'
    ) {
      this.directWasmSim.load_bug_report_state(json);
      const buf = this.directWasmMemory.buffer;
      const isShared =
        typeof SharedArrayBuffer !== 'undefined' && buf instanceof SharedArrayBuffer;
      this.subTickSec = this.pausedState ? SIM_TICK_DT : 0;
      this.bindWasmViews(
        buf,
        isShared,
        this.directWasmSim.front_buffer_index(),
        this.readDirectWasmPointers(this.directWasmSim, buf)
      );
      this.cachedMapFeatures =
        typeof this.directWasmSim.map_features_json === 'function'
          ? parseMapFeaturesJson(this.directWasmSim.map_features_json()) ?? emptyMapFeatures()
          : emptyMapFeatures();
      if (typeof this.directWasmSim.active_bot_profiles_json === 'function') {
        this.cachedActiveBotProfiles = parseActiveBotProfilesJson(
          this.directWasmSim.active_bot_profiles_json()
        );
      }
      this.selectedCount = 0;
      this.clearSelectedBuildingsLocal();
      this.playerOrderTargets.clear();
      this.buildingQueues.clear();
      this.buildingRallyPoints.clear();
      this.syncHudFromAbiV2();
      this.refreshSelectedCache();
      return true;
    }
    return false;
  }

  public async resetMotionMetrics(): Promise<void> {
    if (this.worker) {
      const res = await this.sendWorkerRpc({ type: 'reset_motion_metrics' });
      if (!res.ok) {
        const msg = res.error ?? 'WASM reset_motion_metrics failed';
        console.error('[WASM_RPC_ERROR] reset_motion_metrics:', msg);
        throw new Error(msg);
      }
      return;
    }
    if (this.directWasmSim && typeof this.directWasmSim.reset_motion_metrics === 'function') {
      this.directWasmSim.reset_motion_metrics();
    }
  }

  public async getPathingTelemetry(): Promise<PathingTelemetryReport> {
    if (this.worker) {
      const res = await this.sendWorkerRpc({ type: 'get_pathing_telemetry' });
      if (!res.ok || !res.json) {
        const msg = res.error ?? 'WASM pathing_telemetry_json failed';
        console.error('[WASM_RPC_ERROR] get_pathing_telemetry:', msg);
        throw new Error(msg);
      }
      return JSON.parse(res.json) as PathingTelemetryReport;
    }
    if (this.directWasmSim && typeof this.directWasmSim.pathing_telemetry_json === 'function') {
      return JSON.parse(this.directWasmSim.pathing_telemetry_json()) as PathingTelemetryReport;
    }
    return this.computeFallbackPathingTelemetry();
  }

  private computeFallbackPathingTelemetry(): PathingTelemetryReport {
    const count = this.getUnitCount();
    const f32 = this.views.unitsF32;
    const u32 = this.views.unitsU32;
    let moving = 0;
    let groundOverlap = 0;
    let severeGround = 0;
    let airOverlap = 0;
    let severeAir = 0;
    let worstRatio = 0;
    let minNeighbor = 999;

    const rad = (k: UnitKind) => (k === UnitKind.Tank ? 1.25 : k === UnitKind.Helicopter ? 1.2 : 0.55);

    for (let i = 0; i < count; i++) {
      const bi = i * UNIT_STRIDE_WORDS;
      const fi = u32[bi + UnitWord.Flags];
      if ((fi & UnitFlags.Alive) === 0 || (fi & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0) continue;
      if (fi & UnitFlags.Moving) moving++;
      const ki = (u32[bi + UnitWord.MetaPacked] & 0xff) as UnitKind;
      const airI = ki === UnitKind.Helicopter;
      const xi = f32[bi + UnitWord.PosX];
      const zi = f32[bi + UnitWord.PosZ];
      const ri = rad(ki);

      for (let j = i + 1; j < count; j++) {
        const bj = j * UNIT_STRIDE_WORDS;
        const fj = u32[bj + UnitWord.Flags];
        if ((fj & UnitFlags.Alive) === 0 || (fj & (UnitFlags.Garrisoned | UnitFlags.Docked)) !== 0) continue;
        const kj = (u32[bj + UnitWord.MetaPacked] & 0xff) as UnitKind;
        if ((kj === UnitKind.Helicopter) !== airI) continue;
        const dx = f32[bj + UnitWord.PosX] - xi;
        const dz = f32[bj + UnitWord.PosZ] - zi;
        const minD = ri + rad(kj);
        const d2 = dx * dx + dz * dz;
        const d = Math.sqrt(d2);
        if (d < minNeighbor) minNeighbor = d;
        if (d < minD) {
          const ratio = (minD - d) / minD;
          if (airI) {
            airOverlap++;
            if (ratio > 0.35) severeAir++;
          } else {
            groundOverlap++;
            if (ratio > 0.35) severeGround++;
          }
          if (ratio > worstRatio) worstRatio = ratio;
        }
      }
    }

    return {
      tick: this.getTick(),
      unit_count: count,
      moving_count: moving,
      stuck_moving_count: 0,
      heading_jitter_count: 0,
      ground_overlap_pairs: groundOverlap,
      severe_ground_overlap_pairs: severeGround,
      air_overlap_pairs: airOverlap,
      severe_air_overlap_pairs: severeAir,
      worst_overlap_ratio: worstRatio,
      min_neighbor_dist: minNeighbor === 999 ? 0 : minNeighbor,
      illegal_terrain_count: 0,
      building_overlap_count: 0,
      footprint_terrain_violations: 0,
      footprint_building_violations: 0,
      avg_arrival_spread: 0,
      avg_path_tortuosity: 1.0,
      angular_thrash_events: 0,
      stutter_ticks: 0,
      chokepoint_crossings: 0,
    };
  }

  public get isDemoMode(): boolean {
    return (this.views.headerU32[HeaderWord.SimFlags] & SimFlags.DemoWorld) !== 0;
  }

  public get isParallelEnabled(): boolean {
    return this.parallelEnabled;
  }

  public get statusNote(): string {
    return this.statusReason;
  }

  public get isSharedArrayBufferActive(): boolean {
    return (
      typeof SharedArrayBuffer !== 'undefined' &&
      globalThis.crossOriginIsolated === true &&
      (this.views.isShared ||
        this.sourceMode === 'WASM_RAYON' ||
        this.sourceMode === 'WASM_LIVE')
    );
  }

  public get isLinearMemoryShared(): boolean {
    return this.views.isShared;
  }

  public get interpolationDeltaSec(): number {
    return this.sourceMode === 'WASM_RAYON' || this.sourceMode === 'WASM_LIVE'
      ? Math.min(this.subTickSec, SIM_TICK_DT)
      : 0;
  }

  /**
   * Normalized sub-tick interpolation factor `[0, 1]` between `Prev` and `Pos` for simulated
   * projectiles (`TankShell`, `Bazooka`, `HeliRocket`). Freezes cleanly when paused and returns
   * `1.0` for multiplayer/replay where `NetClient` steps ballistics per render frame.
   */
  public get projectileInterpAlpha(): number {
    if (this.sourceMode === 'WASM_RAYON' || this.sourceMode === 'WASM_LIVE') {
      return Math.max(0, Math.min(1, this.subTickSec / SIM_TICK_DT));
    }
    if (this.sourceMode === 'LOCAL_TYPED_ARRAY') {
      return Math.max(0, Math.min(1, this.accumulator / (SIM_TICK_DT * 0.5)));
    }
    return 1.0;
  }

  public step(frameDt: number): void {
    const clampedDt = Math.min(frameDt, 0.05);

    if (this.externalStepHook) {
      if (!this.pausedState || this.sourceMode === 'REPLAY') {
        this.externalStepHook(clampedDt);
      }
      this.refreshSelectedCache();
      return;
    }

    if (this.pausedState) {
      this.ensureDirectWasmViewsFresh();
      this.syncHudFromAbiV2();
      this.refreshSelectedCache();
      return;
    }

    this.creditsFloat += clampedDt * this.telemetry.incomePerSec;

    if (this.sourceMode === 'LOCAL_TYPED_ARRAY' && this.mockSim) {
      this.accumulator += clampedDt;
      const subDt = SIM_TICK_DT * 0.5;
      while (this.accumulator >= subDt) {
        this.mockSim.step(subDt);
        this.accumulator -= subDt;
      }
      this.telemetry.credits = this.mockSim.getCredits();
    } else if (this.directWasmSim && this.directWasmMemory) {
      this.ensureDirectWasmViewsFresh();
      this.subTickSec += clampedDt;
      const t0 = performance.now();
      const steps = this.directWasmSim.step_elapsed_ms(clampedDt * 1000, 4);
      if (steps > 0) {
        this.measuredTickMs = (performance.now() - t0) / steps;
        if (typeof this.directWasmSim.set_last_tick_ms === 'function') {
          this.directWasmSim.set_last_tick_ms(this.measuredTickMs);
        }
        this.subTickSec = Math.max(0, Math.min(SIM_TICK_DT, this.subTickSec - steps * SIM_TICK_DT));
        const buf = this.directWasmMemory.buffer;
        const isShared =
          typeof SharedArrayBuffer !== 'undefined' && buf instanceof SharedArrayBuffer;
        const ptrs = this.readDirectWasmPointers(this.directWasmSim, buf);
        this.bindWasmViews(buf, isShared, this.directWasmSim.front_buffer_index(), ptrs);
      }
      this.telemetry.credits = Math.floor(this.creditsFloat);
    } else {
      this.subTickSec = Math.min(this.subTickSec + clampedDt, SIM_TICK_DT);
      this.telemetry.credits = Math.floor(this.creditsFloat);
    }

    this.syncHudFromAbiV2();
    this.refreshSelectedCache();
  }

  private syncHudFromAbiV2(): void {
    if (this.sourceMode !== 'WASM_RAYON' && this.sourceMode !== 'WASM_LIVE') return;
    if (this.views.headerU32[HeaderWord.AbiVersion] < 2) return;
    const hu = this.views.hudU32;
    const hf = this.views.hudF32;

    this.localPlayerId = hu[HudWord.LocalPlayerId];
    this.localTeamId = hu[HudWord.LocalTeamId];
    this.telemetry.credits = Math.floor(hf[HudWord.Credits]);
    this.telemetry.incomePerSec = hf[HudWord.IncomePerSec];
    this.telemetry.unitCapUsed = hu[HudWord.UnitCount];
    this.telemetry.unitCapMax = hu[HudWord.UnitCap] || 120;
    this.telemetry.engineerRespawnSec = hf[HudWord.EngineerRespawnSec];

    const rawArtyCd = hf[HudWord.ArtilleryCooldownSec];
    this.telemetry.artilleryCooldownSec =
      Number.isFinite(rawArtyCd) && rawArtyCd > 0 && rawArtyCd <= 600 ? rawArtyCd : 0;
    const rawArtyCost = hu[HudWord.ArtilleryCost];
    this.telemetry.artilleryCost =
      rawArtyCost >= 100 && rawArtyCost <= 100000 ? rawArtyCost : ARTILLERY_COST;
    const rawSmokeCd = hf[HudWord.SmokeCooldownSec];
    this.telemetry.smokeCooldownSec =
      Number.isFinite(rawSmokeCd) && rawSmokeCd > 0 && rawSmokeCd <= 600 ? rawSmokeCd : 0;
    this.telemetry.smokeCost = SMOKE_COST;
    this.telemetry.smokeCloudCount = Math.min(MAX_SMOKE_CLOUDS, hu[HudWord.SmokeCloudCount] | 0);

    const winTeam = hu[HudWord.WinningTeam];
    this.telemetry.winnerTeam = winTeam === 255 ? null : winTeam;

    const selBldgId = hu[HudWord.SelectedBuildingId];
    const qLen = Math.min(8, hu[HudWord.SelectedBuildingQueueLen]);
    if (selBldgId > 0) {
      const prog = hf[HudWord.SelectedBuildingProgress];
      const p0 = hu[HudWord.SelectedBuildingQueuePacked0];
      const p1 = hu[HudWord.SelectedBuildingQueuePacked1];
      const items: ProductionQueueItem[] = [];
      for (let i = 0; i < qLen; i++) {
        const word = i < 4 ? p0 : p1;
        const kind = ((word >>> ((i & 3) * 8)) & 0xff) as UnitKind;
        items.push({ unitKind: kind, progress: i === 0 ? prog : 0 });
      }
      this.buildingQueues.set(selBldgId, items);
    }
  }

  public refreshSelectedCache(): void {
    const count = this.getUnitCount();
    const f32 = this.views.unitsF32;
    const u32 = this.views.unitsU32;
    const trackOrders = this.playerOrderTargets.size > 0;
    const curTick = this.getTick();
    if (trackOrders) {
      this.seenOrderIds.clear();
    }

    let n = 0;
    let ownedSupply = 0;
    for (let i = 0; i < count; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const flags = u32[base + UnitWord.Flags];
      const alive = (flags & UnitFlags.Alive) !== 0;
      const garrisoned = (flags & UnitFlags.Garrisoned) !== 0;
      const docked = (flags & UnitFlags.Docked) !== 0;
      if (alive && !garrisoned && (flags & UnitFlags.Selected) !== 0) {
        this.selectedIndices[n++] = i;
      }
      const meta = u32[base + UnitWord.MetaPacked];
      const owner = (meta >>> 16) & 0xff;
      if (owner === this.localPlayerId && alive) {
        const kind = (meta & 0xff) as UnitKind;
        ownedSupply += kind === UnitKind.Helicopter ? 4 : kind === UnitKind.Tank ? 3 : 1;
      }

      if (trackOrders && alive && !garrisoned && !docked) {
        const entityId = u32[base + UnitWord.EntityId];
        const ord = this.playerOrderTargets.get(entityId);
        if (ord) {
          this.seenOrderIds.add(entityId);
          const dx = f32[base + UnitWord.PosX] - ord.x;
          const dz = f32[base + UnitWord.PosZ] - ord.z;
          const moving = (flags & UnitFlags.Moving) !== 0;
          if (moving) ord.sawMoving = true;
          if (
            dx * dx + dz * dz < 1.8 * 1.8 ||
            (ord.sawMoving && !moving) ||
            (!ord.sawMoving && curTick - ord.issuedTick >= 4)
          ) {
            const chain = this.localOrderChains.get(entityId);
            if (chain && chain.length > 1) {
              chain.shift();
              ord.x = chain[0].x;
              ord.z = chain[0].z;
              ord.issuedTick = curTick;
              ord.sawMoving = false;
            } else {
              this.playerOrderTargets.delete(entityId);
              this.localOrderChains.delete(entityId);
            }
          }
        }
      }
    }

    if (trackOrders) {
      for (const id of this.playerOrderTargets.keys()) {
        if (!this.seenOrderIds.has(id)) {
          this.playerOrderTargets.delete(id);
          this.localOrderChains.delete(id);
        }
      }
    }

    this.selectedCount = n;
    // In WASM_RAYON / WASM_LIVE / MULTIPLAYER, authoritative weighted supply (live + queued)
    // comes directly from PlayerHudBuffer / NetPlayerEconomy; only compute locally for mock fallback.
    if (this.sourceMode === 'LOCAL_TYPED_ARRAY') {
      this.telemetry.unitCapUsed = ownedSupply;
    }

    // Prune dead/destroyed buildings from selectedBuildingIds
    if (this.selectedBuildingIds.length > 0) {
      const bCount = this.getBuildingCount();
      const bu32 = this.views.buildingsU32;
      this.liveBuildingIds.clear();
      for (let i = 0; i < bCount; i++) {
        const b = i * BUILDING_STRIDE_WORDS;
        const bFlags = bu32[b + BuildingWord.FlagsSize] & 0xffff;
        if ((bFlags & 0x0001) !== 0) {
          this.liveBuildingIds.add(bu32[b + BuildingWord.EntityId]);
        }
      }
      let write = 0;
      for (let i = 0; i < this.selectedBuildingIds.length; i++) {
        const bid = this.selectedBuildingIds[i];
        if (this.liveBuildingIds.has(bid)) {
          this.selectedBuildingIds[write++] = bid;
        } else {
          this.selectedBuildingSet.delete(bid);
        }
      }
      this.selectedBuildingIds.length = write;
    }
  }

  public getSelectedEntityIds(): number[] {
    const ids: number[] = [];
    const u32 = this.views.unitsU32;
    for (let i = 0; i < this.selectedCount; i++) {
      const idx = this.selectedIndices[i];
      const id = u32[idx * UNIT_STRIDE_WORDS + UnitWord.EntityId];
      if (id > 0) ids.push(id);
    }
    return ids;
  }

  public getSelectedEntityIdsOfKind(kind: UnitKind): number[] {
    const ids: number[] = [];
    const u32 = this.views.unitsU32;
    for (let i = 0; i < this.selectedCount; i++) {
      const idx = this.selectedIndices[i];
      const base = idx * UNIT_STRIDE_WORDS;
      if (((u32[base + UnitWord.MetaPacked] & 0xff) as UnitKind) === kind) {
        const id = u32[base + UnitWord.EntityId];
        if (id > 0) ids.push(id);
      }
    }
    return ids;
  }

  public findBuildingById(entityId: number): {
    index: number;
    kind: BuildingKind;
    team: number;
    owner: number;
    x: number;
    y: number;
    z: number;
    hpRatio: number;
    buildProgress: number;
    garrison: number;
    flags: number;
  } | null {
    if (entityId === 0) return null;
    const count = this.getBuildingCount();
    const f32 = this.views.buildingsF32;
    const u32 = this.views.buildingsU32;
    for (let i = 0; i < count; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      if (u32[b + BuildingWord.EntityId] === entityId) {
        const meta = u32[b + BuildingWord.MetaPacked];
        return {
          index: i,
          kind: (meta & 0xff) as BuildingKind,
          team: (meta >>> 8) & 0xff,
          owner: (meta >>> 16) & 0xff,
          garrison: (meta >>> 24) & 0xff,
          x: f32[b + BuildingWord.PosX],
          y: f32[b + BuildingWord.PosY],
          z: f32[b + BuildingWord.PosZ],
          hpRatio: f32[b + BuildingWord.HpRatio],
          buildProgress: f32[b + BuildingWord.BuildProgress],
          flags: u32[b + BuildingWord.FlagsSize] & 0xffff,
        };
      }
    }
    return null;
  }

  public getUnitCount(): number {
    return this.views.headerU32[HeaderWord.UnitCount];
  }

  public getBuildingCount(): number {
    return this.views.headerU32[HeaderWord.BuildingCount];
  }

  public getScrapCount(): number {
    return this.views.headerU32[HeaderWord.ScrapCount];
  }

  public getProjectileCount(): number {
    return this.views.headerU32[HeaderWord.ProjectileCount];
  }

  public getMapWidth(): number {
    return this.views.headerU32[HeaderWord.MapWidth] || 256;
  }

  public getMapHeight(): number {
    return this.views.headerU32[HeaderWord.MapHeight] || 256;
  }

  public getTick(): number {
    return this.views.headerU32[HeaderWord.Tick];
  }

  public getSimTimeSec(): number {
    return this.views.headerF32[HeaderWord.SimTimeSec];
  }

  public getLastTickMs(): number {
    const hdrMs = this.views.headerF32[HeaderWord.LastTickMs];
    return hdrMs > 0 ? hdrMs : this.measuredTickMs;
  }

  public getCredits(): number {
    return this.telemetry.credits;
  }

  public getArtilleryCooldownSec(): number {
    return this.telemetry.artilleryCooldownSec;
  }

  public getArtilleryCost(): number {
    return this.telemetry.artilleryCost || ARTILLERY_COST;
  }

  public getSmokeCooldownSec(): number {
    return this.telemetry.smokeCooldownSec;
  }

  public getSmokeCost(): number {
    return this.telemetry.smokeCost || SMOKE_COST;
  }

  public getSmokeCloudCount(): number {
    return Math.min(MAX_SMOKE_CLOUDS, this.views.hudU32[HudWord.SmokeCloudCount] | 0);
  }

  public get smokeClouds(): Float32Array {
    return this.views.smokeClouds;
  }

  public getFowStateAt(x: number, z: number): FowState {
    const w = this.getMapWidth();
    const h = this.getMapHeight();
    const fow = this.views.fowGrid;
    if (w <= 0 || h <= 0 || fow.length < w * h) return FowState.Visible;
    const ix = Math.max(0, Math.min(w - 1, Math.floor(x)));
    const iz = Math.max(0, Math.min(h - 1, Math.floor(z)));
    return fow[iz * w + ix] as FowState;
  }

  /**
   * Generates the exact authoritative terrain heightfield, cell types, smooth river SDF,
   * and vector `MapFeatures` matching the server's `(seed, mapWidth, mapHeight, teamCount)`
   * and copies them into `targetViews` before attaching multiplayer mode.
   */
  public async prepareMultiplayerTerrain(
    targetViews: SnapshotViews,
    seed: number,
    mapWidth: number,
    mapHeight: number,
    playerCount: number,
    teamCount: number
  ): Promise<boolean> {
    const safeTeams = Math.max(2, Math.min(8, teamCount | 0));
    const safePlayers = Math.max(safeTeams, Math.min(32, playerCount | 0));
    const seedU32 = seed >>> 0;
    const expectedCells = mapWidth * mapHeight;

    const applyCopiedTerrain = (
      heights: Float32Array,
      types: Uint8Array,
      riverSdf: Float32Array | null | undefined
    ): boolean => {
      if (
        heights.length !== targetViews.terrainHeights.length ||
        types.length !== targetViews.terrainTypes.length
      ) {
        return false;
      }
      targetViews.terrainHeights.set(heights);
      targetViews.terrainTypes.set(types);
      targetViews.riverSdf =
        riverSdf && riverSdf.length === expectedCells ? new Float32Array(riverSdf) : null;
      return true;
    };

    // Fast path 1: reuse active WASM worker (~15ms, zero worker respawn)
    if (this.worker) {
      const res = await this.sendWorkerRpc({
        type: 'init_multiplayer_terrain',
        seed,
        mapWidth,
        mapHeight,
        playerCount: safePlayers,
        teamCount: safeTeams,
      });
      if (res.ok && res.terrainHeights && res.terrainTypes) {
        return applyCopiedTerrain(res.terrainHeights, res.terrainTypes, res.riverSdf);
      }
    }

    // Fast path 2: reuse active direct main-thread WASM instance
    if (this.directWasmSim && this.directWasmMemory) {
      if (typeof this.directWasmSim.init_multiplayer_map === 'function') {
        this.directWasmSim.init_multiplayer_map(seed, mapWidth, mapHeight, safeTeams);
      } else if (typeof this.directWasmSim.start_skirmish === 'function') {
        this.directWasmSim.start_skirmish(seedU32, safePlayers, safeTeams);
      }
      const buf = this.directWasmMemory.buffer;
      const isShared =
        typeof SharedArrayBuffer !== 'undefined' && buf instanceof SharedArrayBuffer;
      this.subTickSec = this.pausedState ? SIM_TICK_DT : 0;
      this.bindWasmViews(
        buf,
        isShared,
        this.directWasmSim.front_buffer_index(),
        this.readDirectWasmPointers(this.directWasmSim, buf)
      );
      this.cachedMapFeatures =
        typeof this.directWasmSim.map_features_json === 'function'
          ? parseMapFeaturesJson(this.directWasmSim.map_features_json()) ?? emptyMapFeatures()
          : emptyMapFeatures();
      return applyCopiedTerrain(
        this.views.terrainHeights,
        this.views.terrainTypes,
        this.views.riverSdf
      );
    }

    // Path 3: boot fresh WASM (e.g. joining a subsequent multiplayer match after prior disposeWasm)
    await this.init(seedU32, 0, safePlayers, safeTeams, undefined, mapWidth, mapHeight);
    if (
      (this.getMapWidth() !== mapWidth || this.getMapHeight() !== mapHeight || seed !== seedU32) &&
      (this.worker || this.directWasmSim)
    ) {
      return this.prepareMultiplayerTerrain(
        targetViews,
        seed,
        mapWidth,
        mapHeight,
        safePlayers,
        safeTeams
      );
    }
    return applyCopiedTerrain(
      this.views.terrainHeights,
      this.views.terrainTypes,
      this.views.riverSdf
    );
  }

  public sampleHeight(x: number, z: number): number {
    const w = this.getMapWidth();
    const h = this.getMapHeight();
    if (w <= 0 || h <= 0) return 0;
    const cx = Math.max(0, Math.min(w - 1, x));
    const cz = Math.max(0, Math.min(h - 1, z));
    const x0 = Math.floor(cx);
    const z0 = Math.floor(cz);
    const x1 = Math.min(w - 1, x0 + 1);
    const z1 = Math.min(h - 1, z0 + 1);
    const fx = cx - x0;
    const fz = cz - z0;
    const heights = this.views.terrainHeights;
    const h00 = heights[z0 * w + x0] ?? 0;
    const h10 = heights[z0 * w + x1] ?? h00;
    const h01 = heights[z1 * w + x0] ?? h00;
    const h11 = heights[z1 * w + x1] ?? h00;
    const hx0 = h00 + (h10 - h00) * fx;
    const hx1 = h01 + (h11 - h01) * fx;
    return hx0 + (hx1 - hx0) * fz;
  }

  /**
   * Local mirror of `rts-sim::World::can_place_building_for_team` with descriptive reason:
   * - Open terrain, `river_sdf >= 0.75`, margin >= 3 from map border
   * - 4-tile Chebyshev forest clearance from every footprint cell
   * - 6-tile Chebyshev edge-to-edge keep-out from alive same-team Barracks/Factory/Helipad
   * - Non-overlap with all other alive buildings
   */
  private evaluateBuildingPlacementLocal(
    gx: number,
    gz: number,
    kind: BuildingKind,
    teamId: number
  ): { valid: boolean; reason: string } {
    const mapW = this.getMapWidth();
    const mapH = this.getMapHeight();
    const types = this.views.terrainTypes;
    const riverSdf = this.views.riverSdf;
    const hasRiverSdf = riverSdf !== null && riverSdf.length === mapW * mapH;
    const [fx, fz] = getBuildingFootprint(kind);
    const {
      minX: minFootX,
      maxX: maxFootX,
      minZ: minFootZ,
      maxZ: maxFootZ,
    } = footprintTileBounds(gx, gz, fx, fz);

    // 1. Footprint terrain + river SDF check
    for (let iz = minFootZ; iz <= maxFootZ; iz++) {
      if (iz < 3 || iz >= mapH - 3) {
        return { valid: false, reason: 'Too close to map edge' };
      }
      const row = iz * mapW;
      for (let ix = minFootX; ix <= maxFootX; ix++) {
        if (ix < 3 || ix >= mapW - 3) {
          return { valid: false, reason: 'Too close to map edge' };
        }
        const cell = types[row + ix] as TerrainKind;
        if (cell !== TerrainKind.Open) {
          if (cell === TerrainKind.Road || cell === TerrainKind.Bridge) {
            return { valid: false, reason: 'Cannot build on road or bridge' };
          }
          if (cell === TerrainKind.Forest) {
            return { valid: false, reason: 'Too close to forest (4-tile clearance required)' };
          }
          return { valid: false, reason: 'Blocked terrain (must build on open ground)' };
        }
        if (hasRiverSdf && riverSdf![row + ix] < 0.75) {
          return { valid: false, reason: 'Too close to river bank' };
        }
      }
    }

    // 2. 4-tile Chebyshev forest clearance around every footprint cell
    const fMinX = Math.max(0, minFootX - BUILDING_FOREST_CLEARANCE_TILES);
    const fMaxX = Math.min(mapW - 1, maxFootX + BUILDING_FOREST_CLEARANCE_TILES);
    const fMinZ = Math.max(0, minFootZ - BUILDING_FOREST_CLEARANCE_TILES);
    const fMaxZ = Math.min(mapH - 1, maxFootZ + BUILDING_FOREST_CLEARANCE_TILES);
    for (let iz = fMinZ; iz <= fMaxZ; iz++) {
      const row = iz * mapW;
      for (let ix = fMinX; ix <= fMaxX; ix++) {
        if ((types[row + ix] as TerrainKind) === TerrainKind.Forest) {
          return { valid: false, reason: 'Too close to forest (4-tile clearance required)' };
        }
      }
    }

    // 3. Existing buildings: 6-tile same-team keep-out + non-overlap with other structures
    const bCount = this.getBuildingCount();
    const bf32 = this.views.buildingsF32;
    const bu32 = this.views.buildingsU32;
    const hxA = fx * 0.5;
    const hzA = fz * 0.5;
    for (let i = 0; i < bCount; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      const flagsSize = bu32[b + BuildingWord.FlagsSize];
      const bFlags = flagsSize & 0xffff;
      if ((bFlags & BuildingFlags.Alive) === 0 || (bFlags & BuildingFlags.Ruined) !== 0) continue;

      const meta = bu32[b + BuildingWord.MetaPacked];
      const bKind = (meta & 0xff) as BuildingKind;
      const bTeam = (meta >>> 8) & 0xff;
      const [bfx, bfz] = getBuildingFootprint(bKind);
      const hxB = bfx * 0.5;
      const hzB = bfz * 0.5;
      const dx = Math.abs(bf32[b + BuildingWord.PosX] - gx);
      const dz = Math.abs(bf32[b + BuildingWord.PosZ] - gz);
      const edgeGap = Math.max(dx - (hxA + hxB), dz - (hzA + hzB));

      const isTeamProd =
        bTeam === teamId &&
        (bKind === BuildingKind.Barracks ||
          bKind === BuildingKind.Factory ||
          bKind === BuildingKind.Helipad);
      if (isTeamProd) {
        if (edgeGap < SAME_TEAM_BUILDING_KEEPOUT_TILES) {
          return {
            valid: false,
            reason: 'Too close to friendly building (6-tile clearance required)',
          };
        }
      } else if (edgeGap < 0.0) {
        return { valid: false, reason: 'Site blocked by existing structure' };
      }
    }

    return { valid: true, reason: '' };
  }

  /**
   * Authoritative building placement validity check wired to `SimBridge::can_place_building`
   * when available in WASM, with an exact local fallback matching `rts-sim` keep-out rules
   * (6-tile same-team building keep-out + 4-tile forest clearance + road/water/cliff block).
   */
  public canPlaceBuilding(
    gx: number,
    gz: number,
    kind: BuildingKind,
    teamId = this.localTeamId
  ): boolean {
    const ix = gx | 0;
    const iz = gz | 0;
    if (this.directWasmSim && typeof this.directWasmSim.can_place_building === 'function') {
      return Boolean(this.directWasmSim.can_place_building(ix, iz, kind, teamId));
    }
    if (this.worker && this.canPlaceWasmSupported) {
      const key = `${this.getBuildingCount()}:${ix},${iz},${kind},${teamId}`;
      if (key === this.canPlaceCacheKey && this.canPlaceCacheValue !== null) {
        return this.canPlaceCacheValue;
      }
      if (!this.canPlaceInFlight) {
        this.canPlaceInFlight = true;
        void this.sendWorkerRpc({
          type: 'can_place_building',
          gx: ix,
          gz: iz,
          kind,
          teamId,
        })
          .then((res) => {
            if (res.ok && typeof res.canPlace === 'boolean') {
              this.canPlaceCacheKey = key;
              this.canPlaceCacheValue = res.canPlace;
            } else if (!res.ok && !res.error) {
              // No error means this WASM build lacks the call; real failures may be temporary.
              this.canPlaceWasmSupported = false;
            }
          })
          .finally(() => {
            this.canPlaceInFlight = false;
          });
      }
    }
    return this.evaluateBuildingPlacementLocal(ix, iz, kind, teamId).valid;
  }

  public checkBuildingPlacement(
    gx: number,
    gz: number,
    kind: BuildingKind,
    teamId = this.localTeamId
  ): { valid: boolean; reason: string } {
    const local = this.evaluateBuildingPlacementLocal(gx | 0, gz | 0, kind, teamId);
    const wasmOk = this.canPlaceBuilding(gx | 0, gz | 0, kind, teamId);
    if (!wasmOk) {
      return {
        valid: false,
        reason: local.reason || 'Invalid placement (6-tile friendly / 4-tile forest keep-out)',
      };
    }
    return local;
  }

  public pushCommand(
    cmdType: CommandType,
    cmdFlags = CommandFlags.None,
    targetEntityId = 0,
    param0 = 0,
    arg0 = 0,
    arg1 = 0,
    arg2 = 0,
    arg3 = 0
  ): boolean {
    const ch = this.views.cmdHeader;
    const capacity = ch[CommandRingHeaderWord.Capacity] || COMMAND_RING_CAPACITY;
    const writeIdx = this.views.isShared
      ? Atomics.load(ch, CommandRingHeaderWord.WriteIdx)
      : ch[CommandRingHeaderWord.WriteIdx];
    const readIdx = this.views.isShared
      ? Atomics.load(ch, CommandRingHeaderWord.ReadIdx)
      : ch[CommandRingHeaderWord.ReadIdx];

    if (((writeIdx - readIdx) >>> 0) >= capacity - 1) {
      return false;
    }

    const slot = (writeIdx & (capacity - 1)) * COMMAND_STRIDE_WORDS;
    const cu = this.views.cmdRingU32;
    const cf = this.views.cmdRingF32;

    cu[slot + CommandWord.CmdType] = cmdType;
    cu[slot + CommandWord.SenderFlags] = packCommandSender(
      this.localPlayerId,
      this.localTeamId,
      cmdFlags
    );
    cu[slot + CommandWord.TargetEntityId] = targetEntityId;
    cu[slot + CommandWord.Param0] = param0;
    cf[slot + CommandWord.Arg0] = arg0;
    cf[slot + CommandWord.Arg1] = arg1;
    cf[slot + CommandWord.Arg2] = arg2;
    cf[slot + CommandWord.Arg3] = arg3;

    const nextWrite = (writeIdx + 1) >>> 0;
    if (this.views.isShared) {
      Atomics.store(ch, CommandRingHeaderWord.WriteIdx, nextWrite);
    } else {
      ch[CommandRingHeaderWord.WriteIdx] = nextWrite;
    }
    return true;
  }

  private clearSelectedBuildingsLocal(): void {
    this.selectedBuildingIds.length = 0;
    this.selectedBuildingSet.clear();
    const bCount = this.getBuildingCount();
    const bu32 = this.views.buildingsU32;
    for (let i = 0; i < bCount; i++) {
      bu32[i * BUILDING_STRIDE_WORDS + BuildingWord.FlagsSize] &= ~0x0020;
    }
  }

  private setBuildingSelectedFlagLocal(buildingId: number, selected: boolean): void {
    const bCount = this.getBuildingCount();
    const bu32 = this.views.buildingsU32;
    for (let i = 0; i < bCount; i++) {
      const off = i * BUILDING_STRIDE_WORDS;
      if (bu32[off + BuildingWord.EntityId] === buildingId) {
        if (selected) {
          bu32[off + BuildingWord.FlagsSize] |= 0x0020;
        } else {
          bu32[off + BuildingWord.FlagsSize] &= ~0x0020;
        }
        return;
      }
    }
  }

  public clearSelection(): void {
    this.clearSelectedBuildingsLocal();
    if (!this.externalSink) {
      this.pushCommand(CommandType.ClearSelection);
    }
    const count = this.getUnitCount();
    const u32 = this.views.unitsU32;
    for (let i = 0; i < count; i++) {
      u32[i * UNIT_STRIDE_WORDS + UnitWord.Flags] &= ~UnitFlags.Selected;
    }
    this.selectedCount = 0;
  }

  public selectBuilding(buildingId: number, additive = false): void {
    if (buildingId <= 0) {
      if (!additive) this.clearSelection();
      return;
    }
    if (!additive) {
      this.clearSelection();
      this.selectedBuildingIds.push(buildingId);
      this.selectedBuildingSet.add(buildingId);
      this.setBuildingSelectedFlagLocal(buildingId, true);
      if (!this.externalSink) {
        this.pushCommand(CommandType.SelectBuilding, CommandFlags.None, buildingId);
      }
      return;
    }

    // Additive Shift+Click on building: clear any unit selection first, then toggle building
    if (this.selectedCount > 0) {
      this.clearSelection();
    }
    if (this.selectedBuildingSet.has(buildingId)) {
      this.selectedBuildingSet.delete(buildingId);
      const idx = this.selectedBuildingIds.indexOf(buildingId);
      if (idx !== -1) this.selectedBuildingIds.splice(idx, 1);
      this.setBuildingSelectedFlagLocal(buildingId, false);
    } else {
      this.selectedBuildingIds.push(buildingId);
      this.selectedBuildingSet.add(buildingId);
      this.setBuildingSelectedFlagLocal(buildingId, true);
    }
    if (!this.externalSink) {
      this.pushCommand(CommandType.SelectBuilding, CommandFlags.ShiftQueue, buildingId);
    }
  }

  public selectBuildingsByEntityIds(buildingIds: readonly number[]): {
    survivingIds: number[];
    centroidX: number;
    centroidZ: number;
  } {
    this.clearSelection();
    if (buildingIds.length === 0) {
      return { survivingIds: [], centroidX: 0, centroidZ: 0 };
    }

    const wanted = new Set<number>(buildingIds);
    const bCount = this.getBuildingCount();
    const bf32 = this.views.buildingsF32;
    const bu32 = this.views.buildingsU32;
    const survivingIds: number[] = [];
    let sumX = 0;
    let sumZ = 0;

    for (let i = 0; i < bCount; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      const flags = bu32[b + BuildingWord.FlagsSize] & 0xffff;
      if ((flags & 0x0001) === 0) continue;
      const entityId = bu32[b + BuildingWord.EntityId];
      if (!wanted.has(entityId)) continue;
      const meta = bu32[b + BuildingWord.MetaPacked];
      const owner = (meta >>> 16) & 0xff;
      const kind = (meta & 0xff) as BuildingKind;
      const isInspectable =
        kind === BuildingKind.CivilianSmall ||
        kind === BuildingKind.CivilianLarge ||
        kind === BuildingKind.OilDerrick;
      if (owner !== this.localPlayerId && !isInspectable) continue;

      this.selectedBuildingIds.push(entityId);
      this.selectedBuildingSet.add(entityId);
      bu32[b + BuildingWord.FlagsSize] |= 0x0020;
      if (!this.externalSink) {
        const cmdFlag = survivingIds.length === 0 ? CommandFlags.None : CommandFlags.ShiftQueue;
        this.pushCommand(CommandType.SelectBuilding, cmdFlag, entityId);
      }
      survivingIds.push(entityId);
      sumX += bf32[b + BuildingWord.PosX];
      sumZ += bf32[b + BuildingWord.PosZ];
    }

    const n = survivingIds.length;
    return {
      survivingIds,
      centroidX: n > 0 ? sumX / n : 0,
      centroidZ: n > 0 ? sumZ / n : 0,
    };
  }

  public getSelectedProductionBuildings(): Array<{
    entityId: number;
    kind: BuildingKind;
    x: number;
    y: number;
    z: number;
    hpRatio: number;
    buildProgress: number;
    flags: number;
  }> {
    const out: Array<{
      entityId: number;
      kind: BuildingKind;
      x: number;
      y: number;
      z: number;
      hpRatio: number;
      buildProgress: number;
      flags: number;
    }> = [];
    for (const bid of this.selectedBuildingIds) {
      const b = this.findBuildingById(bid);
      if (!b) continue;
      if (b.owner !== this.localPlayerId) continue;
      if ((b.flags & 0x0002) !== 0) continue; // UnderConstruction
      if (
        b.kind === BuildingKind.Barracks ||
        b.kind === BuildingKind.Factory ||
        b.kind === BuildingKind.Helipad
      ) {
        out.push({
          entityId: bid,
          kind: b.kind,
          x: b.x,
          y: b.y,
          z: b.z,
          hpRatio: b.hpRatio,
          buildProgress: b.buildProgress,
          flags: b.flags,
        });
      }
    }
    return out;
  }

  public setUnitSelectedLocal(unitIndex: number, selected: boolean): void {
    if (this.selectedBuildingIds.length > 0) {
      this.clearSelectedBuildingsLocal();
    }
    const u32 = this.views.unitsU32;
    const base = unitIndex * UNIT_STRIDE_WORDS;
    const entityId = u32[base + UnitWord.EntityId];
    if (selected) {
      u32[base + UnitWord.Flags] |= UnitFlags.Selected;
      if (!this.externalSink) {
        this.pushCommand(CommandType.SelectEntity, CommandFlags.Additive, entityId);
      }
    } else {
      u32[base + UnitWord.Flags] &= ~UnitFlags.Selected;
      if (!this.externalSink) {
        this.pushCommand(CommandType.SelectEntity, CommandFlags.Subtractive, entityId);
      }
    }
  }

  private clearSelectionLocalOnly(): void {
    this.clearSelectedBuildingsLocal();
    const count = this.getUnitCount();
    const u32 = this.views.unitsU32;
    for (let i = 0; i < count; i++) {
      u32[i * UNIT_STRIDE_WORDS + UnitWord.Flags] &= ~UnitFlags.Selected;
    }
    this.selectedCount = 0;
  }

  public selectUnitsByEntityIds(entityIds: readonly number[]): {
    survivingIds: number[];
    centroidX: number;
    centroidZ: number;
  } {
    const canAtomicWasmSelect =
      !this.externalSink &&
      (Boolean(this.worker) ||
        (this.directWasmSim !== null &&
          typeof this.directWasmSim.select_entity_ids === 'function'));

    if (canAtomicWasmSelect) {
      this.clearSelectionLocalOnly();
    } else {
      this.clearSelection();
    }

    if (entityIds.length === 0 || this.localPlayerId === 255) {
      if (canAtomicWasmSelect) {
        if (this.worker) {
          void this.sendWorkerRpc({ type: 'select_entity_ids', ids: new Uint32Array(0) });
        } else if (this.directWasmSim?.select_entity_ids) {
          this.directWasmSim.select_building_ids?.(new Uint32Array(0));
          this.directWasmSim.select_entity_ids(new Uint32Array(0));
        }
      }
      this.refreshSelectedCache();
      return { survivingIds: [], centroidX: 0, centroidZ: 0 };
    }

    const wanted = new Set<number>(entityIds);
    const count = this.getUnitCount();
    const f32 = this.views.unitsF32;
    const u32 = this.views.unitsU32;
    const survivingIds: number[] = [];
    let sumX = 0;
    let sumZ = 0;

    for (let i = 0; i < count; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const flags = u32[base + UnitWord.Flags];
      // Allow selecting UNIT_FLAG_DOCKED units via control group so Move/Stop immediately pulls them out!
      if ((flags & UnitFlags.Alive) === 0 || (flags & UnitFlags.Garrisoned) !== 0) continue;
      const owner = (u32[base + UnitWord.MetaPacked] >>> 16) & 0xff;
      if (owner !== this.localPlayerId) continue;
      const entityId = u32[base + UnitWord.EntityId];
      if (!wanted.has(entityId)) continue;

      if (canAtomicWasmSelect) {
        u32[base + UnitWord.Flags] |= UnitFlags.Selected;
      } else {
        this.setUnitSelectedLocal(i, true);
      }
      survivingIds.push(entityId);
      sumX += f32[base + UnitWord.PosX];
      sumZ += f32[base + UnitWord.PosZ];
    }

    if (canAtomicWasmSelect) {
      const idArr = Uint32Array.from(survivingIds);
      if (this.worker) {
        void this.sendWorkerRpc({ type: 'select_entity_ids', ids: idArr });
      } else if (this.directWasmSim?.select_entity_ids) {
        this.directWasmSim.select_building_ids?.(new Uint32Array(0));
        this.directWasmSim.select_entity_ids(idArr);
      }
    }

    this.refreshSelectedCache();
    const n = survivingIds.length;
    return {
      survivingIds,
      centroidX: n > 0 ? sumX / n : 0,
      centroidZ: n > 0 ? sumZ / n : 0,
    };
  }

  private setOrderTargetForEntity(
    entityId: number,
    x: number,
    z: number,
    shiftQueue: boolean,
    kind = 'move'
  ): void {
    if (entityId <= 0) return;
    this.orderVersion = (this.orderVersion + 1) >>> 0;
    if (shiftQueue) {
      const existing = this.localOrderChains.get(entityId);
      if (existing && existing.length > 0) {
        if (existing.length < 24) {
          existing.push({ kind, x, z });
        }
      } else {
        this.localOrderChains.set(entityId, [{ kind, x, z }]);
      }
      if (this.playerOrderTargets.has(entityId)) return;
    } else {
      this.localOrderChains.set(entityId, [{ kind, x, z }]);
    }
    this.playerOrderTargets.set(entityId, {
      x,
      z,
      issuedTick: this.getTick(),
      sawMoving: false,
    });
  }

  public issueMove(tx: number, tz: number, shiftQueue = false): void {
    if (this.selectedCount === 0) return;
    const unitIds = this.getSelectedEntityIds();
    for (let i = 0; i < unitIds.length; i++) {
      this.setOrderTargetForEntity(unitIds[i], tx, tz, shiftQueue, 'move');
    }
    if (this.externalSink) {
      this.externalSink.sendMove(unitIds, tx, tz, shiftQueue);
      return;
    }
    const flags = shiftQueue ? CommandFlags.ShiftQueue : CommandFlags.None;
    this.pushCommand(CommandType.Move, flags, 0, 0, tx, tz, 0, 2.4);
  }

  public issueFormationLine(
    x0: number,
    z0: number,
    x1: number,
    z1: number,
    shiftQueue = false
  ): void {
    if (this.selectedCount === 0) return;
    const dx = x1 - x0;
    const dz = z1 - z0;
    const len = Math.hypot(dx, dz);
    if (len < 1.5) {
      this.issueMove(x0, z0, shiftQueue);
      return;
    }
    // Reversed-axis RMB drag contract matching `rts-sim::drag_line_to_formation_params`:
    // anchor at drag start (x0, z0), facing directly along start->end, negative spacing = -dragLen!
    const facing = Math.atan2(dz, dx);
    const spacing = -Math.max(0.1, len);
    const unitIds = this.getSelectedEntityIds();
    const slots = this.cachedPreviewSlots;
    const hasExactSlots = slots !== null && slots.length >= unitIds.length * 2;
    for (let i = 0; i < unitIds.length; i++) {
      if (hasExactSlots) {
        this.setOrderTargetForEntity(unitIds[i], slots[i * 2], slots[i * 2 + 1], shiftQueue, 'formation');
      } else {
        this.setOrderTargetForEntity(unitIds[i], x0, z0, shiftQueue, 'formation');
      }
    }
    if (this.externalSink) {
      this.externalSink.sendFormationMove(unitIds, x0, z0, x1, z1, shiftQueue);
      return;
    }
    const flags = CommandFlags.Formation | (shiftQueue ? CommandFlags.ShiftQueue : 0);
    this.pushCommand(CommandType.Move, flags, 0, 0, x0, z0, facing, spacing);
  }

  public issueAttackEntity(targetEntityId: number, x: number, z: number, shiftQueue = false): void {
    if (this.selectedCount === 0) return;
    const unitIds = this.getSelectedEntityIds();
    for (let i = 0; i < unitIds.length; i++) {
      this.setOrderTargetForEntity(unitIds[i], x, z, shiftQueue, 'attack');
    }
    if (this.externalSink) {
      this.externalSink.sendAttackEntity(unitIds, targetEntityId, shiftQueue);
      return;
    }
    this.pushCommand(
      CommandType.AttackEntity,
      shiftQueue ? CommandFlags.ShiftQueue : CommandFlags.None,
      targetEntityId,
      0,
      x,
      z,
      0,
      0
    );
  }

  public issueFortify(mode: 'fortify' | 'unfortify'): void {
    const infIds = this.getSelectedEntityIdsOfKind(UnitKind.Infantry);
    if (infIds.length === 0) return;
    const modeCode = mode === 'fortify' ? 1 : 2;
    if (mode === 'fortify') {
      this.orderVersion = (this.orderVersion + 1) >>> 0;
      for (let i = 0; i < infIds.length; i++) {
        this.playerOrderTargets.delete(infIds[i]);
        this.localOrderChains.delete(infIds[i]);
      }
    }
    if (this.externalSink) {
      this.externalSink.sendFortify(infIds, modeCode);
      return;
    }
    this.pushCommand(CommandType.ToggleFortify, CommandFlags.None, 0, modeCode);
  }

  public issueStop(): void {
    if (this.selectedCount === 0) return;
    const unitIds = this.getSelectedEntityIds();
    this.orderVersion = (this.orderVersion + 1) >>> 0;
    for (let i = 0; i < unitIds.length; i++) {
      this.playerOrderTargets.delete(unitIds[i]);
      this.localOrderChains.delete(unitIds[i]);
    }
    if (this.externalSink) {
      this.externalSink.sendStop(unitIds);
      return;
    }
    this.pushCommand(CommandType.Stop);
  }

  public issueBuildOrder(kind: BuildingKind, x: number, z: number, shiftQueue = false): boolean {
    const engineers = this.getSelectedEntityIdsOfKind(UnitKind.Engineer);
    if (engineers.length === 0) return false;
    const primaryEngId = engineers[0];
    this.setOrderTargetForEntity(primaryEngId, x, z, shiftQueue, 'build');
    if (this.externalSink) {
      this.externalSink.sendBuildOrder(primaryEngId, kind, x, z, shiftQueue);
      return true;
    }
    return this.pushCommand(
      CommandType.BuildStructure,
      shiftQueue ? CommandFlags.ShiftQueue : CommandFlags.None,
      primaryEngId,
      kind,
      x,
      z,
      0,
      0
    );
  }

  public issueRepairOrAssist(buildingId: number, x: number, z: number, shiftQueue = false): boolean {
    const engineers = this.getSelectedEntityIdsOfKind(UnitKind.Engineer);
    if (engineers.length === 0) return false;
    for (let i = 0; i < engineers.length; i++) {
      this.setOrderTargetForEntity(engineers[i], x, z, shiftQueue, 'repair');
    }
    if (this.externalSink) {
      this.externalSink.sendRepairOrAssist(engineers, buildingId, shiftQueue);
      return true;
    }
    return this.pushCommand(
      CommandType.RepairOrAssist,
      shiftQueue ? CommandFlags.ShiftQueue : CommandFlags.None,
      buildingId,
      0,
      x,
      z,
      0,
      0
    );
  }

  public issueCollectScrap(scrapId: number, x: number, z: number, shiftQueue = false): boolean {
    const engineers = this.getSelectedEntityIdsOfKind(UnitKind.Engineer);
    if (engineers.length === 0) return false;
    for (let i = 0; i < engineers.length; i++) {
      this.setOrderTargetForEntity(engineers[i], x, z, shiftQueue, 'scrap');
    }
    if (this.externalSink) {
      this.externalSink.sendCollectScrap(engineers, scrapId, x, z, shiftQueue);
      return true;
    }
    return this.pushCommand(
      CommandType.CollectScrap,
      shiftQueue ? CommandFlags.ShiftQueue : CommandFlags.None,
      scrapId,
      0,
      x,
      z,
      24,
      0
    );
  }

  public getSelectedEngineerAutoState(): {
    count: number;
    allAutoRepair: boolean;
    allAutoScrap: boolean;
    anyAutoRepair: boolean;
    anyAutoScrap: boolean;
  } {
    const u32 = this.views.unitsU32;
    let count = 0;
    let repCount = 0;
    let scrCount = 0;
    for (let i = 0; i < this.selectedCount; i++) {
      const base = this.selectedIndices[i] * UNIT_STRIDE_WORDS;
      const meta = u32[base + UnitWord.MetaPacked];
      if (((meta & 0xff) as UnitKind) !== UnitKind.Engineer) continue;
      const flags = u32[base + UnitWord.Flags];
      count++;
      if ((flags & UnitFlags.AutoRepair) !== 0) repCount++;
      if ((flags & UnitFlags.AutoScrap) !== 0) scrCount++;
    }
    return {
      count,
      allAutoRepair: count > 0 && repCount === count,
      allAutoScrap: count > 0 && scrCount === count,
      anyAutoRepair: repCount > 0,
      anyAutoScrap: scrCount > 0,
    };
  }

  public issueToggleEngineerAuto(mode: 'repair' | 'reclaim', cx: number, cz: number): void {
    const state = this.getSelectedEngineerAutoState();
    if (state.count === 0) return;

    // If ANY selected Engineer lacks the mode, enable it; disable only if ALL already have it.
    const nextRepair = mode === 'repair' ? !state.allAutoRepair : state.anyAutoRepair;
    const nextScrap = mode === 'reclaim' ? !state.allAutoScrap : state.anyAutoScrap;

    // Immediately reflect on local selected Engineer flags so HUD stays responsive within the same frame
    const u32 = this.views.unitsU32;
    const f32 = this.views.unitsF32;
    let sumX = 0;
    let sumZ = 0;
    let engCount = 0;
    for (let i = 0; i < this.selectedCount; i++) {
      const base = this.selectedIndices[i] * UNIT_STRIDE_WORDS;
      if (((u32[base + UnitWord.MetaPacked] & 0xff) as UnitKind) !== UnitKind.Engineer) continue;
      let f = u32[base + UnitWord.Flags] & ~(UnitFlags.AutoRepair | UnitFlags.AutoScrap);
      if (nextRepair) f |= UnitFlags.AutoRepair;
      if (nextScrap) f |= UnitFlags.AutoScrap;
      u32[base + UnitWord.Flags] = f;
      sumX += f32[base + UnitWord.PosX];
      sumZ += f32[base + UnitWord.PosZ];
      engCount++;
    }

    const centerX = engCount > 0 ? sumX / engCount : cx;
    const centerZ = engCount > 0 ? sumZ / engCount : cz;

    const engineers = this.getSelectedEntityIdsOfKind(UnitKind.Engineer);
    if (this.externalSink && engineers.length > 0) {
      this.externalSink.sendEngineerAutoMode(engineers, nextRepair, nextScrap, centerX, centerZ);
      return;
    }
    const mask = (nextRepair ? 1 : 0) | (nextScrap ? 2 : 0);
    this.pushCommand(CommandType.SetEngineerAuto, CommandFlags.None, 0, mask, centerX, centerZ, 28, 0);
  }

  public getSelectedInfantryHoldFireState(): {
    count: number;
    allHoldFire: boolean;
    anyHoldFire: boolean;
  } {
    const u32 = this.views.unitsU32;
    let count = 0;
    let hfCount = 0;
    for (let i = 0; i < this.selectedCount; i++) {
      const base = this.selectedIndices[i] * UNIT_STRIDE_WORDS;
      if (((u32[base + UnitWord.MetaPacked] & 0xff) as UnitKind) !== UnitKind.Infantry) continue;
      count++;
      if ((u32[base + UnitWord.Flags] & UnitFlags.HoldFire) !== 0) hfCount++;
    }
    return {
      count,
      allHoldFire: count > 0 && hfCount === count,
      anyHoldFire: hfCount > 0,
    };
  }

  public issueHoldFire(mode: 'toggle' | 'on' | 'off' = 'toggle'): void {
    const infIds = this.getSelectedEntityIdsOfKind(UnitKind.Infantry);
    const selBldg = this.selectedBuildingId > 0 ? this.findBuildingById(this.selectedBuildingId) : null;
    const isCivBldg =
      selBldg !== null &&
      (selBldg.kind === BuildingKind.CivilianSmall || selBldg.kind === BuildingKind.CivilianLarge);
    if (infIds.length === 0 && !isCivBldg) return;

    const param0 = mode === 'on' ? 1 : mode === 'off' ? 2 : 0;
    if (infIds.length > 0) {
      const state = this.getSelectedInfantryHoldFireState();
      const nextEnable = mode === 'on' ? true : mode === 'off' ? false : !state.allHoldFire;
      const u32 = this.views.unitsU32;
      for (let i = 0; i < this.selectedCount; i++) {
        const base = this.selectedIndices[i] * UNIT_STRIDE_WORDS;
        if (((u32[base + UnitWord.MetaPacked] & 0xff) as UnitKind) !== UnitKind.Infantry) continue;
        if (nextEnable) {
          u32[base + UnitWord.Flags] |= UnitFlags.HoldFire;
        } else {
          u32[base + UnitWord.Flags] &= ~UnitFlags.HoldFire;
        }
      }
    }

    if (this.externalSink) {
      this.externalSink.sendHoldFire(infIds, param0);
      return;
    }
    this.pushCommand(CommandType.HoldFire, CommandFlags.None, 0, param0);
  }

  public issueRepairUnit(targetUnitId: number, x: number, z: number, shiftQueue = false): boolean {
    const engineers = this.getSelectedEntityIdsOfKind(UnitKind.Engineer);
    if (engineers.length === 0 || targetUnitId <= 0) return false;
    for (let i = 0; i < engineers.length; i++) {
      this.setOrderTargetForEntity(engineers[i], x, z, shiftQueue, 'repair');
    }
    if (this.externalSink) {
      this.externalSink.sendRepairUnit(engineers, targetUnitId, shiftQueue);
      return true;
    }
    return this.pushCommand(
      CommandType.RepairUnit,
      shiftQueue ? CommandFlags.ShiftQueue : CommandFlags.None,
      targetUnitId,
      0,
      x,
      z,
      0,
      0
    );
  }

  public issueRepairAtBuilding(
    buildingId: number,
    x = 0,
    z = 0,
    shiftQueue = false
  ): boolean {
    const b = buildingId > 0 ? this.findBuildingById(buildingId) : null;
    const unitIds =
      b?.kind === BuildingKind.Factory
        ? this.getSelectedEntityIdsOfKind(UnitKind.Tank)
        : b?.kind === BuildingKind.Helipad
          ? this.getSelectedEntityIdsOfKind(UnitKind.Helicopter)
          : [
              ...this.getSelectedEntityIdsOfKind(UnitKind.Tank),
              ...this.getSelectedEntityIdsOfKind(UnitKind.Helicopter),
            ];
    if (unitIds.length === 0) return false;
    const tx = b ? b.x : x;
    const tz = b ? b.z : z;
    if (b || (tx !== 0 || tz !== 0)) {
      for (let i = 0; i < unitIds.length; i++) {
        this.setOrderTargetForEntity(unitIds[i], tx, tz, shiftQueue, 'repair');
      }
    } else {
      this.orderVersion = (this.orderVersion + 1) >>> 0;
    }
    if (this.externalSink) {
      this.externalSink.sendRepairAtBuilding(unitIds, buildingId, shiftQueue);
      return true;
    }
    return this.pushCommand(
      CommandType.RepairAtBuilding,
      shiftQueue ? CommandFlags.ShiftQueue : CommandFlags.None,
      buildingId,
      0,
      tx,
      tz,
      0,
      0
    );
  }

  public issueEjectDocked(buildingId: number): void {
    if (this.externalSink) {
      this.externalSink.sendEjectDocked(buildingId);
      return;
    }
    this.pushCommand(CommandType.EjectDocked, CommandFlags.None, buildingId);
  }

  public issueArtilleryCall(x: number, z: number): boolean {
    if (
      this.localPlayerId === 255 ||
      this.sourceMode === 'SPECTATOR' ||
      this.sourceMode === 'REPLAY' ||
      this.telemetry.winnerTeam !== null
    ) {
      return false;
    }
    const cost = this.getArtilleryCost();
    if (this.getCredits() < cost || this.getArtilleryCooldownSec() > 0) {
      return false;
    }
    if (this.getFowStateAt(x, z) === FowState.Unexplored) {
      return false;
    }
    if (this.externalSink) {
      this.externalSink.sendArtilleryCall(x, z);
      return true;
    }
    return this.pushCommand(CommandType.ArtilleryCall, CommandFlags.None, 0, 0, x, z, 0, 0);
  }

  public issueSmokeCall(x: number, z: number): boolean {
    if (
      this.localPlayerId === 255 ||
      this.sourceMode === 'SPECTATOR' ||
      this.sourceMode === 'REPLAY' ||
      this.telemetry.winnerTeam !== null
    ) {
      return false;
    }
    const cost = this.getSmokeCost();
    if (this.getCredits() < cost || this.getSmokeCooldownSec() > 0) {
      return false;
    }
    if (this.getFowStateAt(x, z) === FowState.Unexplored) {
      return false;
    }
    if (this.externalSink) {
      this.externalSink.sendSmokeCall(x, z);
      return true;
    }
    return this.pushCommand(CommandType.SmokeCall, CommandFlags.None, 0, 0, x, z, 0, 0);
  }

  public issueMapPing(pingCode: number, x: number, z: number): boolean {
    if (
      this.localPlayerId === 255 ||
      this.sourceMode === 'SPECTATOR' ||
      this.sourceMode === 'REPLAY' ||
      this.externalSink
    ) {
      return false;
    }
    return this.pushCommand(
      CommandType.MapPing,
      CommandFlags.None,
      0,
      pingCode & 0xff,
      x,
      z,
      0,
      0
    );
  }

  public issueGarrison(buildingId: number, x: number, z: number, shiftQueue = false): boolean {
    const inf = this.getSelectedEntityIdsOfKind(UnitKind.Infantry);
    if (inf.length === 0) return false;
    for (let i = 0; i < inf.length; i++) {
      this.setOrderTargetForEntity(inf[i], x, z, shiftQueue, 'garrison');
    }
    if (this.externalSink) {
      this.externalSink.sendGarrison(inf, buildingId, shiftQueue);
      return true;
    }
    return this.pushCommand(
      CommandType.Garrison,
      shiftQueue ? CommandFlags.ShiftQueue : CommandFlags.None,
      buildingId,
      0,
      x,
      z,
      0,
      0
    );
  }

  public issueUngarrison(buildingId: number): void {
    if (this.externalSink) {
      this.externalSink.sendUngarrison(buildingId);
      return;
    }
    this.pushCommand(CommandType.Ungarrison, CommandFlags.None, buildingId);
  }

  public issueReturnToHelipad(helipadId = 0, shiftQueue = false): boolean {
    const helis = this.getSelectedEntityIdsOfKind(UnitKind.Helicopter);
    if (helis.length === 0) return false;
    const pad = helipadId > 0 ? this.findBuildingById(helipadId) : null;
    if (pad) {
      for (let i = 0; i < helis.length; i++) {
        this.setOrderTargetForEntity(helis[i], pad.x, pad.z, shiftQueue);
      }
    }
    if (this.externalSink) {
      this.externalSink.sendReturnToHelipad(helis, helipadId, shiftQueue);
      return true;
    }
    return this.pushCommand(
      CommandType.ReturnToHelipad,
      shiftQueue ? CommandFlags.ShiftQueue : CommandFlags.None,
      helipadId
    );
  }

  public issueQueueUnit(buildingId: number, unitKind: UnitKind): boolean {
    if (buildingId === 0) return false;
    if (this.externalSink) {
      this.externalSink.sendQueueUnit(buildingId, unitKind);
      return true;
    }
    // Optimistic local queue display for offline feedback
    const cost = UNIT_COSTS[unitKind];
    if (this.telemetry.credits >= cost) {
      this.telemetry.credits -= cost;
      this.creditsFloat = Math.max(0, this.creditsFloat - cost);
      const q = this.buildingQueues.get(buildingId) ?? [];
      if (q.length < 8) {
        q.push({ unitKind, progress: 0 });
        this.buildingQueues.set(buildingId, q);
      }
    }
    return this.pushCommand(CommandType.QueueUnit, CommandFlags.None, buildingId, unitKind);
  }

  public issueQueueUnitDistributed(unitKind: UnitKind): boolean {
    const prods = this.getSelectedProductionBuildings().filter((b) =>
      buildingCanProduceUnit(b.kind, unitKind)
    );
    if (prods.length === 0) return false;
    // Choose compatible selected building with the shortest queue (round-robin tie-break)
    let best = prods[0];
    let bestLen = (this.buildingQueues.get(best.entityId) ?? []).length;
    const start = this.queueRoundRobin % prods.length;
    for (let offset = 0; offset < prods.length; offset++) {
      const candidate = prods[(start + offset) % prods.length];
      const qLen = (this.buildingQueues.get(candidate.entityId) ?? []).length;
      if (offset === 0 || qLen < bestLen) {
        best = candidate;
        bestLen = qLen;
      }
    }
    this.queueRoundRobin = (this.queueRoundRobin + 1) >>> 0;
    return this.issueQueueUnit(best.entityId, unitKind);
  }

  public issueCancelQueue(buildingId: number, slot: number): void {
    if (this.externalSink) {
      this.externalSink.sendCancelQueue(buildingId, slot);
      return;
    }
    this.pushCommand(CommandType.CancelQueue, CommandFlags.None, buildingId, slot);
    const q = this.buildingQueues.get(buildingId);
    if (q && slot >= 0 && slot < q.length) {
      const [removed] = q.splice(slot, 1);
      this.creditsFloat += UNIT_COSTS[removed.unitKind];
    }
  }

  public issueCancelQueueDistributed(): boolean {
    const prods = this.getSelectedProductionBuildings();
    let bestId = 0;
    let bestLen = 0;
    for (const b of prods) {
      const qLen = (this.buildingQueues.get(b.entityId) ?? []).length;
      if (qLen > bestLen) {
        bestLen = qLen;
        bestId = b.entityId;
      }
    }
    if (bestId === 0 || bestLen === 0) return false;
    this.issueCancelQueue(bestId, bestLen - 1);
    return true;
  }

  public issueSetRally(buildingId: number, x: number, z: number): void {
    if (buildingId === 0) return;
    this.buildingRallyPoints.set(buildingId, { x, z });
    if (this.externalSink) {
      this.externalSink.sendSetRally(buildingId, x, z);
      return;
    }
    this.pushCommand(CommandType.SetRally, CommandFlags.None, buildingId, 0, x, z, 0, 0);
  }

  public issueSetRallyForSelected(x: number, z: number): number {
    const prods = this.getSelectedProductionBuildings();
    for (const b of prods) {
      this.issueSetRally(b.entityId, x, z);
    }
    return prods.length;
  }

  public dispose(): void {
    this.disposeWasm();
  }
}
