/**
 * Web Worker host for multi-core `rts-wasm` (ABI v2, `--features parallel`,
 * SharedArrayBuffer + `wasm-bindgen-rayon`) with stepped playtest & checkpoint RPCs.
 */

import {
  HeaderWord,
  HudWord,
  MAX_FX_EVENTS,
  PLAYER_HUD_WORDS,
  SNAPSHOT_HEADER_WORDS,
  type WasmBufferPointers,
} from './abi';

export type WorkerInboundMessage =
  | {
      type: 'init';
      seed: number;
      unitCount: number;
      skirmishPlayers?: number;
      skirmishTeams?: number;
      botProfilesJson?: string;
      mapWidth?: number;
      mapHeight?: number;
      aiDifficulty?: number;
      wasmModuleUrl?: string;
    }
  | { type: 'load_scenario'; reqId: number; name: string }
  | { type: 'load_checkpoint'; reqId: number; bytes: Uint8Array }
  | { type: 'save_checkpoint'; reqId: number }
  | { type: 'set_paused'; reqId: number; paused: boolean }
  | { type: 'step_ticks'; reqId: number; count: number }
  | { type: 'get_pathing_telemetry'; reqId: number }
  | { type: 'reset_motion_metrics'; reqId: number }
  | { type: 'preview_formation_slots'; reqId: number; x0: number; z0: number; x1: number; z1: number }
  | { type: 'get_selected_order_chains'; reqId: number }
  | { type: 'select_entity_ids'; reqId: number; ids: Uint32Array }
  | { type: 'select_building_ids'; reqId: number; ids: Uint32Array }
  | { type: 'can_place_building'; reqId: number; gx: number; gz: number; kind: number; teamId: number }
  | {
      type: 'export_bug_report';
      reqId: number;
      clientMetaJson: string;
      description?: string;
      screenshotPngB64?: string;
    }
  | { type: 'load_bug_report'; reqId: number; json: string }
  | {
      type: 'init_multiplayer_terrain';
      reqId: number;
      seed: number;
      mapWidth: number;
      mapHeight: number;
      playerCount: number;
      teamCount: number;
    };

export type WorkerOutboundMessage =
  | {
      type: 'shared_ready';
      memoryBuffer: SharedArrayBuffer;
      frontIndex: number;
      ptrs: WasmBufferPointers;
      parallelEnabled: boolean;
      abiVersion: number;
      mapFeaturesJson?: string;
      aiCatalogJson?: string;
      activeBotProfilesJson?: string;
      playerIncomes?: number[];
      gitCommit?: string;
    }
  | {
      type: 'swap';
      memoryBuffer: SharedArrayBuffer;
      frontIndex: number;
      ptrs: WasmBufferPointers;
      lastTickMs: number;
      playerIncomes?: number[];
    }
  | {
      type: 'rpc_result';
      reqId: number;
      ok: boolean;
      error?: string;
      memoryBuffer?: SharedArrayBuffer;
      frontIndex?: number;
      ptrs?: WasmBufferPointers;
      tick?: number;
      paused?: boolean;
      json?: string;
      mapFeaturesJson?: string;
      activeBotProfilesJson?: string;
      playerIncomes?: number[];
      bytes?: Uint8Array;
      slots?: Float32Array;
      canPlace?: boolean;
      terrainHeights?: Float32Array;
      terrainTypes?: Uint8Array;
      riverSdf?: Float32Array;
      gitCommit?: string;
    }
  | {
      type: 'use_main_thread_wasm';
    }
  | {
      type: 'fallback';
      reason: string;
    };

interface WasmSimBridgeInstance {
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
  // Stepped playtest & checkpoint exports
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

function readPointers(
  sim: WasmSimBridgeInstance,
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
    fxEventsPtr:
      typeof sim.fx_events_ptr === 'function' ? sim.fx_events_ptr() : sim.projectiles_ptr(),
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
    maxFxEvents:
      typeof sim.hud_ptr === 'function' ? hud[HudWord.MaxFxEvents] || MAX_FX_EVENTS : MAX_FX_EVENTS,
    mapWidth: hdr[HeaderWord.MapWidth],
    mapHeight: hdr[HeaderWord.MapHeight],
    cmdCapacity: cmdHdr[2] || 1024,
  };
}

function readTick(sim: WasmSimBridgeInstance, memoryBuffer: ArrayBufferLike): number {
  const hdr = new Uint32Array(memoryBuffer, sim.snapshot_header_ptr(), SNAPSHOT_HEADER_WORDS);
  return hdr[HeaderWord.Tick];
}

function readPlayerIncomes(sim: WasmSimBridgeInstance): number[] | undefined {
  if (typeof sim.player_income_per_sec !== 'function') return undefined;
  const out = new Array<number>(32);
  for (let p = 0; p < 32; p++) {
    out[p] = sim.player_income_per_sec(p);
  }
  return out;
}

let timerId: number | null = null;
let activeSim: WasmSimBridgeInstance | null = null;
let activeMemory: WebAssembly.Memory | null = null;
let workerPaused = false;

self.onmessage = async (event: MessageEvent<WorkerInboundMessage>) => {
  const data = event.data;
  if (!data) return;

  if (data.type === 'init') {
    try {
      const rawBase = import.meta.env.BASE_URL || '/';
      const base = rawBase.endsWith('/') ? rawBase : `${rawBase}/`;
      const wasmModuleUrl =
        data.wasmModuleUrl ?? new URL(`${base}wasm/rts_wasm.js`, self.location.origin).href;
      const mod = await import(/* @vite-ignore */ wasmModuleUrl);
      const wasmExports = typeof mod.default === 'function' ? await mod.default() : null;
      const memory: WebAssembly.Memory | undefined = wasmExports?.memory;

      if (!memory) {
        throw new Error('rts_wasm init did not expose WebAssembly.Memory');
      }

      const isSharedMem =
        typeof SharedArrayBuffer !== 'undefined' && memory.buffer instanceof SharedArrayBuffer;

      if (!isSharedMem) {
        const msg: WorkerOutboundMessage = { type: 'use_main_thread_wasm' };
        self.postMessage(msg);
        return;
      }

      if (typeof mod.initThreadPool === 'function' && self.crossOriginIsolated) {
        const threads = Math.min(4, Math.max(1, navigator.hardwareConcurrency || 2));
        await mod.initThreadPool(threads);
      }

      if (typeof mod.SimBridge !== 'function') {
        throw new Error('rts_wasm.js missing SimBridge export');
      }

      let sim: WasmSimBridgeInstance;
      if (data.skirmishPlayers && data.skirmishTeams) {
        if (typeof mod.SimBridge.new_skirmish_with_bots_configured === 'function') {
          sim = mod.SimBridge.new_skirmish_with_bots_configured(
            data.seed,
            data.skirmishPlayers,
            data.skirmishTeams,
            data.mapWidth ?? 256,
            data.mapHeight ?? 256,
            data.botProfilesJson ?? '[]',
            data.aiDifficulty ?? 1
          );
        } else if (
          (data.mapWidth || data.mapHeight) &&
          typeof mod.SimBridge.new_skirmish_with_bots_sized === 'function'
        ) {
          sim = mod.SimBridge.new_skirmish_with_bots_sized(
            data.seed,
            data.skirmishPlayers,
            data.skirmishTeams,
            data.mapWidth ?? 256,
            data.mapHeight ?? 256,
            data.botProfilesJson ?? '[]'
          );
        } else if (
          data.botProfilesJson &&
          typeof mod.SimBridge.new_skirmish_with_bots === 'function'
        ) {
          sim = mod.SimBridge.new_skirmish_with_bots(
            data.seed,
            data.skirmishPlayers,
            data.skirmishTeams,
            data.botProfilesJson
          );
        } else if (typeof mod.SimBridge.new_skirmish === 'function') {
          sim = mod.SimBridge.new_skirmish(data.seed, data.skirmishPlayers, data.skirmishTeams);
        } else {
          sim = new mod.SimBridge(data.seed, data.unitCount);
        }
      } else {
        sim = new mod.SimBridge(data.seed, data.unitCount);
      }

      activeSim = sim;
      activeMemory = memory;
      workerPaused = false;

      const aiCatalogJson =
        typeof mod.ai_catalog_json === 'function'
          ? mod.ai_catalog_json()
          : typeof sim.ai_catalog_json === 'function'
            ? sim.ai_catalog_json()
            : undefined;
      const activeBotProfilesJson =
        typeof sim.active_bot_profiles_json === 'function'
          ? sim.active_bot_profiles_json()
          : undefined;
      const gitCommit =
        typeof mod.build_git_commit === 'function'
          ? mod.build_git_commit()
          : typeof mod.SimBridge?.build_git_commit === 'function'
            ? mod.SimBridge.build_git_commit()
            : typeof sim.build_git_commit === 'function'
              ? sim.build_git_commit()
              : undefined;

      const ptrs = readPointers(sim, memory.buffer);
      const readyMsg: WorkerOutboundMessage = {
        type: 'shared_ready',
        memoryBuffer: memory.buffer as SharedArrayBuffer,
        frontIndex: sim.front_buffer_index(),
        ptrs,
        parallelEnabled:
          typeof sim.parallel_enabled === 'function' ? Boolean(sim.parallel_enabled()) : false,
        abiVersion: typeof sim.abi_version === 'function' ? Number(sim.abi_version()) : 2,
        mapFeaturesJson:
          typeof sim.map_features_json === 'function' ? sim.map_features_json() : undefined,
        aiCatalogJson,
        activeBotProfilesJson,
        playerIncomes: readPlayerIncomes(sim),
        gitCommit: typeof gitCommit === 'string' && gitCommit.trim() ? gitCommit.trim() : undefined,
      };
      self.postMessage(readyMsg);

      let lastTime = performance.now();
      timerId = self.setInterval(() => {
        if (!activeSim || !activeMemory) return;
        const now = performance.now();
        const dtMs = Math.min(100, now - lastTime);
        lastTime = now;
        if (workerPaused) return;

        const t0 = performance.now();
        const steps = activeSim.step_elapsed_ms(dtMs, 4);
        if (steps > 0) {
          const tickMs = (performance.now() - t0) / steps;
          if (typeof activeSim.set_last_tick_ms === 'function') {
            activeSim.set_last_tick_ms(tickMs);
          }
          const swapMsg: WorkerOutboundMessage = {
            type: 'swap',
            memoryBuffer: activeMemory.buffer as unknown as SharedArrayBuffer,
            frontIndex: activeSim.front_buffer_index(),
            ptrs: readPointers(activeSim, activeMemory.buffer),
            lastTickMs: tickMs,
            playerIncomes: readPlayerIncomes(activeSim),
          };
          self.postMessage(swapMsg);
        }
      }, 16);
    } catch (err) {
      if (timerId !== null) {
        self.clearInterval(timerId);
        timerId = null;
      }
      const msg: WorkerOutboundMessage = {
        type: 'fallback',
        reason: err instanceof Error ? err.message : 'WASM binary not built yet',
      };
      self.postMessage(msg);
    }
    return;
  }

  // Handle stepped playtest / checkpoint RPCs
  if (!activeSim || !activeMemory) {
    self.postMessage({
      type: 'rpc_result',
      reqId: data.reqId,
      ok: false,
      error: 'WASM SimBridge not initialized',
    } satisfies WorkerOutboundMessage);
    return;
  }

  try {
    if (data.type === 'load_scenario') {
      if (typeof activeSim.load_scenario !== 'function') {
        throw new Error('load_scenario not exported by current WASM binary');
      }
      activeSim.load_scenario(data.name);
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        memoryBuffer: activeMemory.buffer as unknown as SharedArrayBuffer,
        frontIndex: activeSim.front_buffer_index(),
        ptrs: readPointers(activeSim, activeMemory.buffer),
        tick: readTick(activeSim, activeMemory.buffer),
        mapFeaturesJson:
          typeof activeSim.map_features_json === 'function'
            ? activeSim.map_features_json()
            : undefined,
        activeBotProfilesJson:
          typeof activeSim.active_bot_profiles_json === 'function'
            ? activeSim.active_bot_profiles_json()
            : undefined,
        playerIncomes: readPlayerIncomes(activeSim),
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'load_checkpoint') {
      if (typeof activeSim.load_checkpoint !== 'function') {
        throw new Error('load_checkpoint not exported by current WASM binary');
      }
      activeSim.load_checkpoint(data.bytes);
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        memoryBuffer: activeMemory.buffer as unknown as SharedArrayBuffer,
        frontIndex: activeSim.front_buffer_index(),
        ptrs: readPointers(activeSim, activeMemory.buffer),
        tick: readTick(activeSim, activeMemory.buffer),
        mapFeaturesJson:
          typeof activeSim.map_features_json === 'function'
            ? activeSim.map_features_json()
            : undefined,
        activeBotProfilesJson:
          typeof activeSim.active_bot_profiles_json === 'function'
            ? activeSim.active_bot_profiles_json()
            : undefined,
        playerIncomes: readPlayerIncomes(activeSim),
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'save_checkpoint') {
      if (typeof activeSim.save_checkpoint !== 'function') {
        throw new Error('save_checkpoint not exported by current WASM binary');
      }
      const bytes = activeSim.save_checkpoint();
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        bytes,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'set_paused') {
      workerPaused = data.paused;
      if (typeof activeSim.set_paused === 'function') {
        activeSim.set_paused(data.paused);
      }
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        paused: workerPaused,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'step_ticks') {
      const count = Math.max(1, data.count | 0);
      const t0 = performance.now();
      if (typeof activeSim.step_ticks === 'function') {
        activeSim.step_ticks(count);
      } else {
        const wasPaused = workerPaused;
        if (wasPaused && typeof activeSim.set_paused === 'function') {
          activeSim.set_paused(false);
        }
        for (let i = 0; i < count; i++) {
          activeSim.tick();
        }
        if (wasPaused && typeof activeSim.set_paused === 'function') {
          activeSim.set_paused(true);
        }
      }
      const tickMs = (performance.now() - t0) / count;
      if (typeof activeSim.set_last_tick_ms === 'function') {
        activeSim.set_last_tick_ms(tickMs);
      }
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        memoryBuffer: activeMemory.buffer as unknown as SharedArrayBuffer,
        frontIndex: activeSim.front_buffer_index(),
        ptrs: readPointers(activeSim, activeMemory.buffer),
        tick: readTick(activeSim, activeMemory.buffer),
        playerIncomes: readPlayerIncomes(activeSim),
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'get_pathing_telemetry') {
      if (typeof activeSim.pathing_telemetry_json !== 'function') {
        throw new Error('pathing_telemetry_json not exported by current WASM binary');
      }
      const json = activeSim.pathing_telemetry_json();
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        json,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'load_bug_report') {
      if (typeof activeSim.load_bug_report_state !== 'function') {
        throw new Error('load_bug_report_state not exported by current WASM binary');
      }
      activeSim.load_bug_report_state(data.json);
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        memoryBuffer: activeMemory.buffer as unknown as SharedArrayBuffer,
        frontIndex: activeSim.front_buffer_index(),
        ptrs: readPointers(activeSim, activeMemory.buffer),
        tick: readTick(activeSim, activeMemory.buffer),
        mapFeaturesJson:
          typeof activeSim.map_features_json === 'function'
            ? activeSim.map_features_json()
            : undefined,
        activeBotProfilesJson:
          typeof activeSim.active_bot_profiles_json === 'function'
            ? activeSim.active_bot_profiles_json()
            : undefined,
        playerIncomes: readPlayerIncomes(activeSim),
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'reset_motion_metrics') {
      if (typeof activeSim.reset_motion_metrics === 'function') {
        activeSim.reset_motion_metrics();
      }
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'preview_formation_slots') {
      const slots =
        typeof activeSim.preview_formation_slots === 'function'
          ? activeSim.preview_formation_slots(data.x0, data.z0, data.x1, data.z1)
          : new Float32Array(0);
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        slots,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'get_selected_order_chains') {
      const json =
        typeof activeSim.selected_order_chains_json === 'function'
          ? activeSim.selected_order_chains_json()
          : '[]';
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        json,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'select_entity_ids') {
      if (typeof activeSim.select_building_ids === 'function') {
        activeSim.select_building_ids(new Uint32Array(0));
      }
      if (typeof activeSim.select_entity_ids === 'function') {
        activeSim.select_entity_ids(data.ids);
      }
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        memoryBuffer: activeMemory.buffer as unknown as SharedArrayBuffer,
        frontIndex: activeSim.front_buffer_index(),
        ptrs: readPointers(activeSim, activeMemory.buffer),
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'select_building_ids') {
      if (typeof activeSim.select_entity_ids === 'function') {
        activeSim.select_entity_ids(new Uint32Array(0));
      }
      if (typeof activeSim.select_building_ids === 'function') {
        activeSim.select_building_ids(data.ids);
      }
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        memoryBuffer: activeMemory.buffer as unknown as SharedArrayBuffer,
        frontIndex: activeSim.front_buffer_index(),
        ptrs: readPointers(activeSim, activeMemory.buffer),
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'can_place_building') {
      const canPlace =
        typeof activeSim.can_place_building === 'function'
          ? Boolean(activeSim.can_place_building(data.gx, data.gz, data.kind, data.teamId))
          : undefined;
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: canPlace !== undefined,
        canPlace,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'init_multiplayer_terrain') {
      workerPaused = true;
      const safeTeams = Math.max(2, Math.min(8, data.teamCount | 0));
      const safePlayers = Math.max(safeTeams, Math.min(32, data.playerCount | 0));
      if (typeof activeSim.init_multiplayer_map === 'function') {
        activeSim.init_multiplayer_map(data.seed, data.mapWidth, data.mapHeight, safeTeams);
      } else if (typeof activeSim.start_skirmish === 'function') {
        activeSim.start_skirmish(data.seed >>> 0, safePlayers, safeTeams);
      } else {
        throw new Error('WASM SimBridge missing multiplayer terrain initializer');
      }
      const ptrs = readPointers(activeSim, activeMemory.buffer);
      const cells = ptrs.mapWidth * ptrs.mapHeight;
      const terrainHeights = new Float32Array(
        new Float32Array(activeMemory.buffer, ptrs.terrainHeightsPtr, cells)
      );
      const terrainTypes = new Uint8Array(
        new Uint8Array(activeMemory.buffer, ptrs.terrainTypesPtr, cells)
      );
      const riverSdf =
        ptrs.riverSdfPtr && ptrs.riverSdfLen === cells
          ? new Float32Array(new Float32Array(activeMemory.buffer, ptrs.riverSdfPtr, cells))
          : undefined;
      const rawCommit =
        typeof activeSim.build_git_commit === 'function' ? activeSim.build_git_commit() : undefined;
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        mapFeaturesJson:
          typeof activeSim.map_features_json === 'function'
            ? activeSim.map_features_json()
            : undefined,
        terrainHeights,
        terrainTypes,
        riverSdf,
        gitCommit: typeof rawCommit === 'string' && rawCommit.trim() ? rawCommit.trim() : undefined,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'export_bug_report') {
      const description = data.description ?? '';
      const screenshotPngB64 = data.screenshotPngB64 ?? '';
      let json: string;
      if (typeof activeSim.export_bug_report_with_details_json === 'function') {
        json = activeSim.export_bug_report_with_details_json(
          description,
          screenshotPngB64,
          data.clientMetaJson
        );
      } else if (typeof activeSim.export_bug_report_json === 'function') {
        const raw = activeSim.export_bug_report_json(data.clientMetaJson);
        if (description || screenshotPngB64) {
          const parsed = JSON.parse(raw) as Record<string, unknown>;
          parsed.description = description;
          if (screenshotPngB64) {
            parsed.screenshot_png_b64 = screenshotPngB64;
          }
          json = JSON.stringify(parsed, null, 2);
        } else {
          json = raw;
        }
      } else {
        throw new Error('export_bug_report_json not exported by current WASM binary');
      }
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        json,
      } satisfies WorkerOutboundMessage);
    }
  } catch (err) {
    self.postMessage({
      type: 'rpc_result',
      reqId: data.reqId,
      ok: false,
      error: err instanceof Error ? err.message : String(err),
    } satisfies WorkerOutboundMessage);
  }
};
