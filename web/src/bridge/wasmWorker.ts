/**
 * Web Worker host for multi-core `rts-wasm` (ABI v2, `--features parallel`,
 * SharedArrayBuffer + `wasm-bindgen-rayon`).
 */

import {
  HeaderWord,
  HudWord,
  MAX_FX_EVENTS,
  PLAYER_HUD_WORDS,
  SNAPSHOT_HEADER_WORDS,
  type WasmBufferPointers,
} from './abi';

export interface WorkerInitMessage {
  type: 'init';
  seed: number;
  unitCount: number;
  skirmishPlayers?: number;
  skirmishTeams?: number;
}

export type WorkerOutboundMessage =
  | {
      type: 'shared_ready';
      memoryBuffer: SharedArrayBuffer;
      frontIndex: number;
      ptrs: WasmBufferPointers;
      parallelEnabled: boolean;
      abiVersion: number;
    }
  | {
      type: 'swap';
      memoryBuffer: SharedArrayBuffer;
      frontIndex: number;
      ptrs: WasmBufferPointers;
      lastTickMs: number;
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
  terrain_heights_ptr(): number;
  terrain_types_ptr(): number;
  fow_grid_ptr(): number;
  command_ring_header_ptr(): number;
  command_ring_data_ptr(): number;
  abi_version(): number;
  parallel_enabled(): boolean;
  set_last_tick_ms?(ms: number): void;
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
    fxEventsPtr: typeof sim.fx_events_ptr === 'function' ? sim.fx_events_ptr() : sim.projectiles_ptr(),
    terrainHeightsPtr: sim.terrain_heights_ptr(),
    terrainTypesPtr: sim.terrain_types_ptr(),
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
    cmdCapacity: cmdHdr[2] || 1024,
  };
}

let timerId: number | null = null;

self.onmessage = async (event: MessageEvent<WorkerInitMessage>) => {
  if (event.data?.type !== 'init') return;

  try {
    const wasmModuleUrl = new URL('/wasm/rts_wasm.js', self.location.origin).href;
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

    const sim: WasmSimBridgeInstance =
      event.data.skirmishPlayers &&
      event.data.skirmishTeams &&
      typeof mod.SimBridge.new_skirmish === 'function'
        ? mod.SimBridge.new_skirmish(
            event.data.seed,
            event.data.skirmishPlayers,
            event.data.skirmishTeams
          )
        : new mod.SimBridge(event.data.seed, event.data.unitCount);

    const ptrs = readPointers(sim, memory.buffer);

    const readyMsg: WorkerOutboundMessage = {
      type: 'shared_ready',
      memoryBuffer: memory.buffer as SharedArrayBuffer,
      frontIndex: sim.front_buffer_index(),
      ptrs,
      parallelEnabled:
        typeof sim.parallel_enabled === 'function' ? Boolean(sim.parallel_enabled()) : false,
      abiVersion: typeof sim.abi_version === 'function' ? Number(sim.abi_version()) : 2,
    };
    self.postMessage(readyMsg);

    // Pump fixed 20 Hz simulation ticks inside the worker (safe for Atomics.wait / rayon)
    let lastTime = performance.now();
    timerId = self.setInterval(() => {
      const now = performance.now();
      const dtMs = Math.min(100, now - lastTime);
      lastTime = now;

      const t0 = performance.now();
      const steps = sim.step_elapsed_ms(dtMs, 4);
      if (steps > 0) {
        const tickMs = (performance.now() - t0) / steps;
        if (typeof sim.set_last_tick_ms === 'function') {
          sim.set_last_tick_ms(tickMs);
        }
        const swapMsg: WorkerOutboundMessage = {
          type: 'swap',
          memoryBuffer: memory.buffer as unknown as SharedArrayBuffer,
          frontIndex: sim.front_buffer_index(),
          ptrs: readPointers(sim, memory.buffer),
          lastTickMs: tickMs,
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
};
