/**
 * Web Worker host for multi-core `rts-wasm` (ABI v2, `--features parallel`,
 * SharedArrayBuffer + `wasm-bindgen-rayon`) with stepped playtest & checkpoint RPCs.
 */

import { HeaderWord, SNAPSHOT_HEADER_WORDS, type WasmBufferPointers } from './abi';
import {
  createWasmSim,
  isSharedBuffer,
  loadWasmModule,
  readBufferPointers,
  type SimSetup,
  type WasmSim,
} from './wasmModule';

export type WorkerInboundMessage =
  | { type: 'init'; setup: SimSetup; wasmModuleUrl: string }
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
  | { type: 'can_place_building'; reqId: number; gx: number; gz: number; kind: number; teamId: number }
  | {
      type: 'export_bug_report';
      reqId: number;
      clientMetaJson: string;
      description: string;
      screenshotPngB64: string;
    }
  | { type: 'load_bug_report'; reqId: number; json: string }
  | {
      type: 'init_multiplayer_terrain';
      reqId: number;
      seed: number;
      mapWidth: number;
      mapHeight: number;
      teamCount: number;
    };

export type WorkerOutboundMessage =
  | {
      type: 'shared_ready';
      memoryBuffer: SharedArrayBuffer;
      frontIndex: number;
      ptrs: WasmBufferPointers;
      parallelEnabled: boolean;
      mapFeaturesJson: string;
      aiCatalogJson: string;
      activeBotProfilesJson: string;
      playerIncomes: number[];
      gitCommit: string;
    }
  | {
      type: 'swap';
      memoryBuffer: SharedArrayBuffer;
      frontIndex: number;
      ptrs: WasmBufferPointers;
      lastTickMs: number;
      playerIncomes: number[];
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
    }
  | {
      type: 'use_main_thread_wasm';
    }
  | {
      type: 'fallback';
      reason: string;
    };

function readTick(sim: WasmSim, memoryBuffer: ArrayBufferLike): number {
  const hdr = new Uint32Array(memoryBuffer, sim.snapshot_header_ptr(), SNAPSHOT_HEADER_WORDS);
  return hdr[HeaderWord.Tick];
}

function readPlayerIncomes(sim: WasmSim): number[] {
  const out = new Array<number>(32);
  for (let p = 0; p < 32; p++) {
    out[p] = sim.player_income_per_sec(p);
  }
  return out;
}

let timerId: number | null = null;
let activeSim: WasmSim | null = null;
let activeMemory: WebAssembly.Memory | null = null;
let workerPaused = false;

self.onmessage = async (event: MessageEvent<WorkerInboundMessage>) => {
  const data = event.data;
  if (!data) return;

  if (data.type === 'init') {
    try {
      const { mod, memory } = await loadWasmModule(data.wasmModuleUrl);
      if (!isSharedBuffer(memory.buffer)) {
        self.postMessage({ type: 'use_main_thread_wasm' } satisfies WorkerOutboundMessage);
        return;
      }
      if (mod.initThreadPool && self.crossOriginIsolated) {
        const threads = Math.min(4, Math.max(1, navigator.hardwareConcurrency || 2));
        await mod.initThreadPool(threads);
      }

      const sim = createWasmSim(mod, data.setup);
      activeSim = sim;
      activeMemory = memory;
      workerPaused = false;

      self.postMessage({
        type: 'shared_ready',
        memoryBuffer: memory.buffer,
        frontIndex: sim.front_buffer_index(),
        ptrs: readBufferPointers(sim, memory.buffer),
        parallelEnabled: sim.parallel_enabled(),
        mapFeaturesJson: sim.map_features_json(),
        aiCatalogJson: mod.ai_catalog_json(),
        activeBotProfilesJson: sim.active_bot_profiles_json(),
        playerIncomes: readPlayerIncomes(sim),
        gitCommit: mod.build_git_commit().trim(),
      } satisfies WorkerOutboundMessage);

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
          activeSim.set_last_tick_ms(tickMs);
          const swapMsg: WorkerOutboundMessage = {
            type: 'swap',
            memoryBuffer: activeMemory.buffer as unknown as SharedArrayBuffer,
            frontIndex: activeSim.front_buffer_index(),
            ptrs: readBufferPointers(activeSim, activeMemory.buffer),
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
        reason: err instanceof Error ? err.message : String(err),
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
      activeSim.load_scenario(data.name);
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        memoryBuffer: activeMemory.buffer as unknown as SharedArrayBuffer,
        frontIndex: activeSim.front_buffer_index(),
        ptrs: readBufferPointers(activeSim, activeMemory.buffer),
        tick: readTick(activeSim, activeMemory.buffer),
        mapFeaturesJson: activeSim.map_features_json(),
        activeBotProfilesJson: activeSim.active_bot_profiles_json(),
        playerIncomes: readPlayerIncomes(activeSim),
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'load_checkpoint') {
      activeSim.load_checkpoint(data.bytes);
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        memoryBuffer: activeMemory.buffer as unknown as SharedArrayBuffer,
        frontIndex: activeSim.front_buffer_index(),
        ptrs: readBufferPointers(activeSim, activeMemory.buffer),
        tick: readTick(activeSim, activeMemory.buffer),
        mapFeaturesJson: activeSim.map_features_json(),
        activeBotProfilesJson: activeSim.active_bot_profiles_json(),
        playerIncomes: readPlayerIncomes(activeSim),
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'save_checkpoint') {
      const bytes = activeSim.save_checkpoint();
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        bytes,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'set_paused') {
      workerPaused = data.paused;
      activeSim.set_paused(data.paused);
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        paused: workerPaused,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'step_ticks') {
      const count = Math.max(1, data.count | 0);
      const t0 = performance.now();
      activeSim.step_ticks(count);
      const tickMs = (performance.now() - t0) / count;
      activeSim.set_last_tick_ms(tickMs);
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        memoryBuffer: activeMemory.buffer as unknown as SharedArrayBuffer,
        frontIndex: activeSim.front_buffer_index(),
        ptrs: readBufferPointers(activeSim, activeMemory.buffer),
        tick: readTick(activeSim, activeMemory.buffer),
        playerIncomes: readPlayerIncomes(activeSim),
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'get_pathing_telemetry') {
      const json = activeSim.pathing_telemetry_json();
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        json,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'load_bug_report') {
      activeSim.load_bug_report_state(data.json);
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        memoryBuffer: activeMemory.buffer as unknown as SharedArrayBuffer,
        frontIndex: activeSim.front_buffer_index(),
        ptrs: readBufferPointers(activeSim, activeMemory.buffer),
        tick: readTick(activeSim, activeMemory.buffer),
        mapFeaturesJson: activeSim.map_features_json(),
        activeBotProfilesJson: activeSim.active_bot_profiles_json(),
        playerIncomes: readPlayerIncomes(activeSim),
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'reset_motion_metrics') {
      activeSim.reset_motion_metrics();
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'preview_formation_slots') {
      const slots = activeSim.preview_formation_slots(data.x0, data.z0, data.x1, data.z1);
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        slots,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'get_selected_order_chains') {
      const json = activeSim.selected_order_chains_json();
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        json,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'select_entity_ids') {
      activeSim.select_building_ids(new Uint32Array(0));
      activeSim.select_entity_ids(data.ids);
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        memoryBuffer: activeMemory.buffer as unknown as SharedArrayBuffer,
        frontIndex: activeSim.front_buffer_index(),
        ptrs: readBufferPointers(activeSim, activeMemory.buffer),
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'can_place_building') {
      const canPlace = activeSim.can_place_building(data.gx, data.gz, data.kind, data.teamId);
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        canPlace,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'init_multiplayer_terrain') {
      workerPaused = true;
      const safeTeams = Math.max(2, Math.min(8, data.teamCount | 0));
      activeSim.init_multiplayer_map(data.seed, data.mapWidth, data.mapHeight, safeTeams);
      const ptrs = readBufferPointers(activeSim, activeMemory.buffer);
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
      self.postMessage({
        type: 'rpc_result',
        reqId: data.reqId,
        ok: true,
        mapFeaturesJson: activeSim.map_features_json(),
        terrainHeights,
        terrainTypes,
        riverSdf,
      } satisfies WorkerOutboundMessage);
    } else if (data.type === 'export_bug_report') {
      const json = activeSim.export_bug_report_with_details_json(
        data.description,
        data.screenshotPngB64,
        data.clientMetaJson
      );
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
