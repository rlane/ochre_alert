/**
 * Runs the threaded simulation (`wasm/`, on `wasm-bindgen-rayon`) in a Web Worker, so that ticks
 * don't hold up rendering. The page reads the snapshots straight from shared memory.
 */

import {
  SimSession,
  type SimInfo,
  type SimRequestArgs,
  type SimRequestKind,
  type SimRequestResult,
  type SimUpdate,
} from './simSession';
import { isSharedBuffer, loadWasmModule, type SimSetup } from './wasmModule';

type RequestMessage = {
  [K in SimRequestKind]: { type: 'request'; reqId: number; kind: K; args: SimRequestArgs<K> };
}[SimRequestKind];

export type WorkerInboundMessage =
  | { type: 'init'; setup: SimSetup; wasmModuleUrl: string }
  | RequestMessage;

export type WorkerOutboundMessage =
  | { type: 'ready'; info: SimInfo; update: SimUpdate }
  /** `wasm/` was built without threads, so it can't share its memory with the page. */
  | { type: 'not_shared' }
  | { type: 'failed'; reason: string }
  | { type: 'ticked'; update: SimUpdate }
  | {
      type: 'reply';
      reqId: number;
      result: SimRequestResult<SimRequestKind>;
      update: SimUpdate | null;
    }
  | { type: 'request_failed'; reqId: number; error: string };

const TIMER_MS = 16;

function post(message: WorkerOutboundMessage): void {
  self.postMessage(message);
}

function errorText(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

let session: SimSession | null = null;

async function init(setup: SimSetup, wasmModuleUrl: string): Promise<void> {
  const { mod, memory } = await loadWasmModule(wasmModuleUrl);
  if (!isSharedBuffer(memory.buffer)) {
    post({ type: 'not_shared' });
    return;
  }
  if (mod.initThreadPool && self.crossOriginIsolated) {
    const threads = Math.min(4, Math.max(1, navigator.hardwareConcurrency || 2));
    await mod.initThreadPool(threads);
  }

  const started = new SimSession(mod, memory, setup);
  session = started;
  post({ type: 'ready', info: started.info, update: started.describe(true) });

  let lastTime = performance.now();
  self.setInterval(() => {
    const now = performance.now();
    const elapsedMs = Math.min(100, now - lastTime);
    lastTime = now;
    if (started.advance(elapsedMs) > 0) {
      post({ type: 'ticked', update: started.describe(false) });
    }
  }, TIMER_MS);
}

self.onmessage = async (event: MessageEvent<WorkerInboundMessage>) => {
  const message = event.data;
  if (message.type === 'init') {
    try {
      await init(message.setup, message.wasmModuleUrl);
    } catch (err) {
      post({ type: 'failed', reason: errorText(err) });
    }
    return;
  }

  const { reqId } = message;
  try {
    if (!session) throw new Error('The simulation has not started');
    post({ type: 'reply', reqId, ...session.handle(message.kind, message.args) });
  } catch (err) {
    post({ type: 'request_failed', reqId, error: errorText(err) });
  }
};
