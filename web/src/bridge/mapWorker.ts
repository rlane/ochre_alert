/** Generates map layouts off the main thread, one at a time, for `mapLayouts.ts`. */

export interface MapWorkerRequest {
  id: number;
  /** Builds of `rts_wasm.js` to try, best first. */
  moduleUrls: string[];
  /** Expected `map_generator_version()`, if known; mismatched builds are skipped. */
  expectedGeneratorVersion?: number;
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

export type MapGeneratorFn = (mapId: string, seed: number, teams: number, size: number) => Uint8Array;

export interface MapWasmModule {
  default(): Promise<unknown>;
  generate_map_layout: MapGeneratorFn;
  map_generator_version?: () => number;
}

const loadedGenerators = new Map<string, MapGeneratorFn | null>();

export async function generateWithFallback(
  moduleUrls: string[],
  expectedGeneratorVersion: number | undefined,
  mapId: string,
  seed: number,
  teams: number,
  size: number,
  importModule: (url: string) => Promise<MapWasmModule> = (url) =>
    import(/* @vite-ignore */ url) as Promise<MapWasmModule>
): Promise<Uint8Array<ArrayBuffer>> {
  let reason: unknown = new Error('no WASM build');
  let sawCandidate = false;
  for (const url of moduleUrls) {
    let gen = loadedGenerators.get(url);
    if (gen === undefined) {
      try {
        const mod = await importModule(url);
        await mod.default();
        const ver =
          typeof mod.map_generator_version === 'function' ? mod.map_generator_version() : undefined;
        if (
          expectedGeneratorVersion !== undefined &&
          ver !== undefined &&
          ver !== expectedGeneratorVersion
        ) {
          console.warn(
            `Skipping map WASM build ${url}: generator version ${ver} != expected ${expectedGeneratorVersion}`
          );
          loadedGenerators.set(url, null);
          reason = new Error(`generator version mismatch (${ver} != ${expectedGeneratorVersion})`);
          continue;
        }
        gen = mod.generate_map_layout as MapGeneratorFn;
        loadedGenerators.set(url, gen);
      } catch (err) {
        reason = err;
        loadedGenerators.set(url, null);
        continue;
      }
    }
    if (gen === null) continue;
    sawCandidate = true;
    const bytes = new Uint8Array(gen(mapId, seed, teams, size));
    if (bytes.length > 0) return bytes;
  }
  if (!sawCandidate) throw reason;
  return new Uint8Array();
}

export function clearLoadedMapGenerators(): void {
  loadedGenerators.clear();
}

if (typeof self !== 'undefined' && typeof self.postMessage === 'function') {
  self.onmessage = async (event: MessageEvent<MapWorkerRequest>) => {
    const { id, moduleUrls, expectedGeneratorVersion, mapId, seed, teams, size } = event.data;
    let bytes = new Uint8Array();
    try {
      bytes = await generateWithFallback(
        moduleUrls,
        expectedGeneratorVersion,
        mapId,
        seed,
        teams,
        size
      );
    } catch (err) {
      console.warn('Could not generate a map layout', err);
    }
    self.postMessage({ id, bytes } satisfies MapWorkerReply);
  };
}
