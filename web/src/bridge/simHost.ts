/**
 * Starts a simulation in the best way that the page allows, and talks to it the same way in
 * either case: in a worker with threads, or on the main thread.
 */

import { SIM_TICK_DT } from './abi';
import {
  SimSession,
  type SimInfo,
  type SimRequestArgs,
  type SimRequestKind,
  type SimRequestResult,
  type SimUpdate,
} from './simSession';
import { loadWasmModule, type SimSetup } from './wasmModule';
import type { WorkerInboundMessage, WorkerOutboundMessage } from './wasmWorker';

declare const __HAS_WASM_PKG__: boolean;
declare const __HAS_WASM_SINGLE_PKG__: boolean;

/** Generating a large map takes a few seconds on a slow machine. */
const WORKER_START_TIMEOUT_MS = 15000;

type WasmBuild = 'threaded' | 'single';
type UpdateListener = (update: SimUpdate) => void;

export abstract class SimHost {
  /** Seconds since the last tick, for interpolation. At most one tick. */
  public subTickSec = 0;
  protected paused = false;
  protected ignoreTicks = false;

  protected constructor(
    public readonly info: SimInfo,
    protected readonly onUpdate: UpdateListener
  ) {}

  /** Rejects with an `Error` if the simulation refuses or can't be reached. */
  public abstract request<K extends SimRequestKind>(
    kind: K,
    args: SimRequestArgs<K>
  ): Promise<SimRequestResult<K>>;

  /** Call every frame. `frameSec` is the time since the last call. */
  public abstract advance(frameSec: number): void;

  public abstract dispose(): void;

  public setPaused(paused: boolean): Promise<void> {
    this.paused = paused;
    return this.request('set_paused', { paused });
  }

  public syncPaused(paused: boolean): void {
    this.paused = paused;
    if (paused) this.subTickSec = SIM_TICK_DT;
  }

  public setIgnoreTicks(ignore: boolean): void {
    this.ignoreTicks = ignore;
  }

  /** Shows a snapshot that a request led to. */
  protected showResult(update: SimUpdate): void {
    // Without ticks to interpolate between, show the snapshot itself and not the one before.
    this.subTickSec = this.paused ? SIM_TICK_DT : 0;
    this.onUpdate(update);
  }
}

class MainThreadHost extends SimHost {
  private constructor(
    private readonly session: SimSession,
    onUpdate: UpdateListener
  ) {
    super(session.info, onUpdate);
    onUpdate(session.describe(true));
  }

  public static async start(
    build: WasmBuild,
    setup: SimSetup,
    onUpdate: UpdateListener
  ): Promise<MainThreadHost> {
    const { mod, memory } = await loadWasmModule(wasmModuleUrl(build));
    return new MainThreadHost(new SimSession(mod, memory, setup), onUpdate);
  }

  public request<K extends SimRequestKind>(
    kind: K,
    args: SimRequestArgs<K>
  ): Promise<SimRequestResult<K>> {
    // Runs at once, and turns an exception into a rejection.
    return new Promise((resolve) => {
      const { result, update } = this.session.handle(kind, args);
      if (update) this.showResult(update);
      resolve(result);
    });
  }

  public advance(frameSec: number): void {
    if (this.paused) return;
    const ticks = this.session.advance(frameSec * 1000);
    const sinceTick = this.subTickSec + frameSec - ticks * SIM_TICK_DT;
    this.subTickSec = ticks > 0 ? Math.max(0, Math.min(SIM_TICK_DT, sinceTick)) : sinceTick;
    if (ticks > 0) this.onUpdate(this.session.describe(false));
  }

  public dispose(): void {
    // The session is garbage once this host is.
  }
}

interface PendingRequest {
  resolve: (result: SimRequestResult<SimRequestKind>) => void;
  reject: (err: Error) => void;
}

/** How trying to start a worker ended. */
type WorkerStart = { host: WorkerHost } | { failure: 'not_shared' | 'broken'; reason: string };

class WorkerHost extends SimHost {
  private nextReqId = 1;
  private readonly pending = new Map<number, PendingRequest>();

  private constructor(
    private readonly worker: Worker,
    info: SimInfo,
    firstUpdate: SimUpdate,
    onUpdate: UpdateListener,
    onCrash: () => void
  ) {
    super(info, onUpdate);
    worker.onmessage = (ev: MessageEvent<WorkerOutboundMessage>) => this.receive(ev.data);
    worker.onerror = () => {
      this.dispose();
      onCrash();
    };
    onUpdate(firstUpdate);
  }

  public static start(
    setup: SimSetup,
    onUpdate: UpdateListener,
    onCrash: () => void
  ): Promise<WorkerStart> {
    return new Promise((resolve) => {
      let worker: Worker;
      try {
        worker = new Worker(new URL('./wasmWorker.ts', import.meta.url), { type: 'module' });
      } catch (err) {
        resolve({ failure: 'not_shared', reason: errorText(err) });
        return;
      }
      const fail = (failure: 'not_shared' | 'broken', reason: string) => {
        globalThis.clearTimeout(timeout);
        worker.terminate();
        resolve({ failure, reason });
      };
      const timeout = globalThis.setTimeout(
        () => fail('broken', 'The simulation worker did not start in time.'),
        WORKER_START_TIMEOUT_MS
      );
      worker.onerror = () => fail('not_shared', 'The simulation worker crashed.');
      worker.onmessage = ({ data }: MessageEvent<WorkerOutboundMessage>) => {
        if (data.type === 'ready') {
          globalThis.clearTimeout(timeout);
          resolve({ host: new WorkerHost(worker, data.info, data.update, onUpdate, onCrash) });
        } else if (data.type === 'not_shared') {
          fail('not_shared', 'The threaded simulation was built without threads.');
        } else if (data.type === 'failed') {
          fail('broken', data.reason);
        }
      };
      const message: WorkerInboundMessage = {
        type: 'init',
        setup,
        wasmModuleUrl: wasmModuleUrl('threaded'),
      };
      worker.postMessage(message);
    });
  }

  private receive(message: WorkerOutboundMessage): void {
    switch (message.type) {
      case 'ticked':
        if (this.ignoreTicks) return;
        if (!this.paused) this.subTickSec = 0;
        this.onUpdate(message.update);
        break;
      case 'reply':
        if (message.update) this.showResult(message.update);
        this.takePending(message.reqId)?.resolve(message.result);
        break;
      case 'request_failed':
        this.takePending(message.reqId)?.reject(new Error(message.error));
        break;
    }
  }

  private takePending(reqId: number): PendingRequest | undefined {
    const pending = this.pending.get(reqId);
    this.pending.delete(reqId);
    return pending;
  }

  public request<K extends SimRequestKind>(
    kind: K,
    args: SimRequestArgs<K>
  ): Promise<SimRequestResult<K>> {
    const reqId = this.nextReqId++;
    return new Promise((resolve, reject) => {
      this.pending.set(reqId, { resolve, reject });
      this.worker.postMessage({ type: 'request', reqId, kind, args });
    });
  }

  public advance(frameSec: number): void {
    // The worker runs ticks on its own timer.
    if (!this.paused) this.subTickSec = Math.min(this.subTickSec + frameSec, SIM_TICK_DT);
  }

  public dispose(): void {
    this.worker.terminate();
    for (const { reject } of this.pending.values()) {
      reject(new Error('The simulation was stopped'));
    }
    this.pending.clear();
  }
}

export function wasmModuleUrl(build: WasmBuild): string {
  const rawBase = import.meta.env.BASE_URL || '/';
  const base = rawBase.endsWith('/') ? rawBase : `${rawBase}/`;
  const dir = build === 'single' ? 'wasm-single' : 'wasm';
  return new URL(`${base}${dir}/rts_wasm.js`, globalThis.location.href).href;
}

function errorText(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

export function hasSingleWasmBuild(): boolean {
  return typeof __HAS_WASM_SINGLE_PKG__ !== 'undefined' && __HAS_WASM_SINGLE_PKG__;
}

/**
 * Starts a simulation: in a worker if the page may share memory with one, or else on the main
 * thread, which needs the build without threads if the page isn't cross-origin isolated.
 * Throws if nothing works. `onUpdate` gets the first snapshot before this returns.
 */
export async function startSimHost(
  setup: SimSetup,
  onUpdate: UpdateListener,
  onCrash: () => void
): Promise<SimHost> {
  const hasThreadedBuild = typeof __HAS_WASM_PKG__ !== 'undefined' && __HAS_WASM_PKG__;
  const hasSingleBuild = hasSingleWasmBuild();
  if (!hasThreadedBuild) {
    throw new Error('The simulation has not been built: run scripts/build-wasm.sh.');
  }

  let error = '';
  let mainThreadBuilds: WasmBuild[] = ['single', 'threaded'];
  const canShareMemory =
    globalThis.crossOriginIsolated === true &&
    typeof SharedArrayBuffer !== 'undefined' &&
    typeof Worker !== 'undefined';
  if (canShareMemory) {
    const start = await WorkerHost.start(setup, onUpdate, onCrash);
    if ('host' in start) return start.host;
    error = start.reason;
    mainThreadBuilds = start.failure === 'not_shared' ? ['threaded', 'single'] : ['single'];
  }

  for (const build of mainThreadBuilds) {
    if (build === 'single' && !hasSingleBuild) continue;
    try {
      return await MainThreadHost.start(build, setup, onUpdate);
    } catch (err) {
      error = errorText(err);
      console.warn(`The ${build} simulation did not start:`, err);
    }
  }
  throw new Error(error);
}
