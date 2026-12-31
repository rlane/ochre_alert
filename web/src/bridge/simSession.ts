/**
 * One running simulation and everything that can be asked of it.
 *
 * The same code runs in the worker (`wasmWorker.ts`) and, where threads aren't available, on the
 * main thread; `simHost.ts` hides which. To add a request, add its arguments and result to
 * `SimRequests` and its implementation to `HANDLERS`.
 */

import type { WasmBufferPointers } from './abi';
import type { BotThought } from './aiCatalog';
import {
  createWasmSim,
  readBufferPointers,
  type SimSetup,
  type WasmModule,
  type WasmSim,
} from './wasmModule';

export interface SimRequests {
  load_scenario: { args: { name: string }; result: void };
  load_checkpoint: { args: { bytes: Uint8Array }; result: void };
  load_bug_report: { args: { json: string }; result: void };
  save_checkpoint: { args: Record<string, never>; result: Uint8Array };
  save_game: { args: { uiStateJson: string }; result: Uint8Array };
  load_game: { args: { bytes: Uint8Array }; result: string };
  rewind_ticks: { args: { ticksBack: number; pauseAfter: boolean }; result: string };
  /** The skirmish so far, for the server. Empty if there is none worth sending. */
  export_recording: { args: Record<string, never>; result: Uint8Array };
  export_bug_report: {
    args: { clientMetaJson: string; description: string; screenshotPngB64: string };
    result: string;
  };
  set_paused: { args: { paused: boolean }; result: void };
  step_ticks: { args: { count: number }; result: number };
  select_entity_ids: { args: { ids: Uint32Array }; result: void };
  /** Generates the map of a multiplayer match, and stops the local simulation. */
  init_multiplayer_terrain: {
    args: {
      seed: number;
      mapWidth: number;
      mapHeight: number;
      teamCount: number;
      mapId: string;
      /** Encoded map layout. */
      layout: Uint8Array;
    };
    result: TerrainCopy;
  };
  get_pathing_telemetry: { args: Record<string, never>; result: string };
  reset_motion_metrics: { args: Record<string, never>; result: void };
  /** `x, z` per selected unit. */
  preview_formation_slots: {
    args: { x0: number; z0: number; x1: number; z1: number; depth: number };
    result: Float32Array;
  };
  get_selected_order_chains: { args: Record<string, never>; result: string };
  get_selected_spotting_info: {
    args: { unitIds: Uint32Array; buildingIds: Uint32Array };
    result: string;
  };
  run_console_command: { args: { input: string }; result: { text: string; gameVarsJson: string } };
  /** What keeps a building from standing somewhere, if anything. See `BuildingPlacement`. */
  placement_problem: {
    args: { gx: number; gz: number; kind: number; teamId: number; knownBuildings?: Float32Array };
    result: string | undefined;
  };
}

export type SimRequestKind = keyof SimRequests;
export type SimRequestArgs<K extends SimRequestKind> = SimRequests[K]['args'];
export type SimRequestResult<K extends SimRequestKind> = SimRequests[K]['result'];

export interface TerrainCopy {
  heights: Float32Array;
  types: Uint8Array;
  riverSdf: Float32Array | null;
}

/** Where the latest snapshot is, and what the client keeps next to it. */
export interface SimUpdate {
  memoryBuffer: ArrayBufferLike;
  frontIndex: number;
  ptrs: WasmBufferPointers;
  playerIncomes: number[];
  /** What the bots thought since the last update. */
  botThoughts: BotThought[];
  isSkirmish: boolean;
  canRewind: boolean;
  /** Set when the match or map was replaced. */
  world?: {
    mapFeaturesJson: string;
    mapBuildingsJson: string;
    activeBotProfilesJson: string;
    gameVarsJson: string;
    cheatsAllowed: boolean;
  };
}

/** What stays the same for as long as the simulation runs. */
export interface SimInfo {
  parallelEnabled: boolean;
  aiCatalogJson: string;
  gitCommit: string;
}

type Handlers = {
  [K in SimRequestKind]: (session: SimSession, args: SimRequestArgs<K>) => SimRequestResult<K>;
};

const HANDLERS: Handlers = {
  load_scenario: ({ sim }, { name }) => sim.load_scenario(name),
  load_checkpoint: ({ sim }, { bytes }) => sim.load_checkpoint(bytes),
  load_bug_report: ({ sim }, { json }) => sim.load_bug_report_state(json),
  save_checkpoint: ({ sim }) => sim.save_checkpoint(),
  save_game: ({ sim }, { uiStateJson }) => sim.save_game(uiStateJson),
  load_game: (session, { bytes }) => {
    const raw = session.sim.load_game(bytes);
    try {
      const parsed = JSON.parse(raw) as { simUiSync?: { paused?: boolean } };
      session.paused = Boolean(parsed.simUiSync?.paused);
    } catch {
      session.paused = false;
    }
    return raw;
  },
  rewind_ticks: (session, { ticksBack, pauseAfter }) => {
    const raw = session.sim.rewind_ticks(ticksBack, pauseAfter);
    session.paused = pauseAfter;
    return raw;
  },
  export_recording: ({ sim }) => sim.export_recording(),
  export_bug_report: ({ sim }, { clientMetaJson, description, screenshotPngB64 }) =>
    sim.export_bug_report_with_details_json(description, screenshotPngB64, clientMetaJson),
  set_paused: (session, { paused }) => {
    session.paused = paused;
    session.sim.set_paused(paused);
  },
  step_ticks: (session, { count }) =>
    session.timeTicks(() => {
      session.sim.step_ticks(count);
      return count;
    }),
  select_entity_ids: ({ sim }, { ids }) => {
    sim.select_building_ids(new Uint32Array(0));
    sim.select_entity_ids(ids);
  },
  init_multiplayer_terrain: (
    session,
    { seed, mapWidth, mapHeight, teamCount, mapId, layout }
  ) => {
    session.paused = true;
    session.sim.init_multiplayer_map(seed, mapWidth, mapHeight, teamCount, mapId, layout);
    return session.copyTerrain();
  },
  get_pathing_telemetry: ({ sim }) => sim.pathing_telemetry_json(),
  reset_motion_metrics: ({ sim }) => sim.reset_motion_metrics(),
  preview_formation_slots: ({ sim }, { x0, z0, x1, z1, depth }) =>
    sim.preview_formation_slots(x0, z0, x1, z1, depth),
  get_selected_order_chains: ({ sim }) => sim.selected_order_chains_json(),
  get_selected_spotting_info: ({ sim }, { unitIds, buildingIds }) =>
    sim.selected_spotting_info_json(unitIds, buildingIds),
  run_console_command: ({ sim }, { input }) => {
    const text = sim.run_console_command(input);
    return { text, gameVarsJson: sim.game_vars_json() };
  },
  placement_problem: ({ sim }, { gx, gz, kind, teamId, knownBuildings }) =>
    sim.placement_problem(gx, gz, kind, teamId, knownBuildings),
};

/** Requests that replace the match or the map. */
const REPLACES_WORLD: ReadonlySet<SimRequestKind> = new Set<SimRequestKind>([
  'load_scenario',
  'load_checkpoint',
  'load_bug_report',
  'load_game',
  'rewind_ticks',
  'init_multiplayer_terrain',
]);

/** Other requests after which there is a new snapshot. */
const CHANGES_SNAPSHOT: ReadonlySet<SimRequestKind> = new Set<SimRequestKind>([
  'step_ticks',
  'select_entity_ids',
  'run_console_command',
]);

export class SimSession {
  public readonly sim: WasmSim;
  public readonly info: SimInfo;
  public paused = false;

  constructor(
    mod: WasmModule,
    private readonly memory: WebAssembly.Memory,
    setup: SimSetup
  ) {
    this.sim = createWasmSim(mod, setup);
    this.info = {
      parallelEnabled: this.sim.parallel_enabled(),
      aiCatalogJson: mod.ai_catalog_json(),
      gitCommit: mod.build_git_commit().trim(),
    };
  }

  /** Carries out a request. The update is null if the last one still holds. */
  public handle<K extends SimRequestKind>(
    kind: K,
    args: SimRequestArgs<K>
  ): { result: SimRequestResult<K>; update: SimUpdate | null } {
    const bufferBefore = this.memory.buffer;
    const handler: Handlers[K] = HANDLERS[kind];
    const result = handler(this, args);
    const replacesWorld = REPLACES_WORLD.has(kind);
    const isStale =
      replacesWorld || CHANGES_SNAPSHOT.has(kind) || this.memory.buffer !== bufferBefore;
    return { result, update: isStale ? this.describe(replacesWorld) : null };
  }

  /** Runs the ticks that are due after `elapsedMs`, and returns how many. */
  public advance(elapsedMs: number): number {
    return this.paused ? 0 : this.timeTicks(() => this.sim.step_elapsed_ms(elapsedMs, 4));
  }

  /** Where the latest snapshot is. Any call into the simulation can move it. */
  public describe(includeWorld: boolean): SimUpdate {
    // Texts take memory, which can make it grow, and that replaces the buffer. So read them first.
    const world = includeWorld
      ? {
          mapFeaturesJson: this.sim.map_features_json(),
          mapBuildingsJson: this.sim.map_buildings_json(),
          activeBotProfilesJson: this.sim.active_bot_profiles_json(),
          gameVarsJson: this.sim.game_vars_json(),
          cheatsAllowed: this.sim.cheats_allowed(),
        }
      : undefined;
    const thoughtsJson = this.sim.take_bot_thoughts_json();
    const buffer = this.memory.buffer;
    return {
      memoryBuffer: buffer,
      frontIndex: this.sim.front_buffer_index(),
      ptrs: readBufferPointers(this.sim, buffer),
      playerIncomes: Array.from({ length: 32 }, (_, p) => this.sim.player_income_per_sec(p)),
      botThoughts: thoughtsJson ? (JSON.parse(thoughtsJson) as BotThought[]) : [],
      isSkirmish: this.sim.is_skirmish(),
      canRewind: this.sim.can_rewind(),
      world,
    };
  }

  /** Measures how long each of the ticks takes that `run` executes. */
  public timeTicks(run: () => number): number {
    const start = performance.now();
    const ticks = run();
    if (ticks > 0) {
      this.sim.set_last_tick_ms((performance.now() - start) / ticks);
    }
    return ticks;
  }

  public copyTerrain(): TerrainCopy {
    const buffer = this.memory.buffer;
    const ptrs = readBufferPointers(this.sim, buffer);
    const cells = ptrs.mapWidth * ptrs.mapHeight;
    // The inner array is a view of WASM memory, and the outer one a copy of it.
    return {
      heights: new Float32Array(new Float32Array(buffer, ptrs.terrainHeightsPtr, cells)),
      types: new Uint8Array(new Uint8Array(buffer, ptrs.terrainTypesPtr, cells)),
      riverSdf:
        ptrs.riverSdfPtr && ptrs.riverSdfLen === cells
          ? new Float32Array(new Float32Array(buffer, ptrs.riverSdfPtr, cells))
          : null,
    };
  }
}
