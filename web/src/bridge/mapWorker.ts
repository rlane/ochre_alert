/** Generates map layouts off the main thread, one at a time, for `mapLayouts.ts`. */

export interface MapWorkerRequest {
  id: number;
  /** Builds of `rts_wasm.js` to try, best first. */
  moduleUrls: string[];
  mapId: string;
  seed: number;
  teams: number;
  size: number;
}

/** `bytes` is empty if the layout could not be made. */
export interface MapWorkerReply {
  id: number;
  bytes: Uint8Array;
}

type Generate = (mapId: string, seed: number, teams: number, size: number) => Uint8Array;
let loading: Promise<Generate> | null = null;

async function load(moduleUrls: string[]): Promise<Generate> {
  let reason: unknown = new Error('no WASM build');
  for (const url of moduleUrls) {
    try {
      const mod = await import(/* @vite-ignore */ url);
      await mod.default();
      return mod.generate_map_layout as Generate;
    } catch (err) {
      reason = err;
    }
  }
  throw reason;
}

self.onmessage = async (event: MessageEvent<MapWorkerRequest>) => {
  const { id, moduleUrls, mapId, seed, teams, size } = event.data;
  let bytes = new Uint8Array();
  try {
    loading ??= load(moduleUrls);
    bytes = new Uint8Array((await loading)(mapId, seed, teams, size));
  } catch (err) {
    console.warn('Could not generate a map layout', err);
  }
  self.postMessage({ id, bytes } satisfies MapWorkerReply);
};
