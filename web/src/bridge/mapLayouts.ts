import type { MapWorkerReply, MapWorkerRequest } from './mapWorker';
import { hasSingleWasmBuild, wasmModuleUrl } from './simHost';

/** Must equal `GENERATOR_VERSION` in `crates/rts-sim/src/mapgen`; `check-map-parity.mjs` compares them. */
export const MAP_GENERATOR_VERSION = 5;

/** Seed that stands for a map's standard layout. */
export const STANDARD_LAYOUT_SEED = 0;

export interface LayoutSettings {
  mapId: string;
  teams: number;
  size: number;
  seed: number;
}

/** The parts of `MapLayout` in `crates/rts-sim/src/map_layout.rs` that the menu draws. */
export interface MapLayoutData {
  /** 0 for a standard layout, which a seed also gets if it has no layout of its own. */
  generator_version: number;
  size: number;
  bases: [number, number][];
  rivers: [x: number, z: number, halfWidth: number][][];
  ocean_base?: boolean;
  water_bodies?: {
    c: [number, number];
    rx: number;
    rz: number;
    angle_rad: number;
    polygon?: [number, number][];
    is_island?: boolean;
  }[];
  bridges: {
    a: [number, number];
    b: [number, number];
    width: number;
    infantry_only?: boolean;
    destructible?: boolean;
  }[];
  fords?: { a: [number, number]; b: [number, number]; width: number }[];
  roads: { kind: string; width: number; points: [number, number][] }[];
  buildings: [kind: string, x: number, z: number, look?: number][];
  building_reach?: [number, 'tank' | 'infantry' | 'air'][];
  forest_runs: [z: number, x: number, length: number][];
  crop_runs: { grain: [number, number, number][]; corn: [number, number, number][] };
  cliffs: {
    c: [number, number];
    rx: number;
    rz: number;
    angle_rad: number;
    ramp_angle_rad?: number | null;
    extra_ramps?: number[];
    polygon?: [number, number][];
    ramp_portals?: [number, number, number][];
    allow_spawn?: boolean;
    flat_top?: boolean;
  }[];
  squares: ([x: number, z: number] | [x: number, z: number, angleRad: number])[];
}

export interface GeneratedLayout {
  /** Encoded form, which starts a match on this layout. */
  bytes: Uint8Array;
  data: MapLayoutData;
}

/** FNV-1a hash of terrain tiles, equal to `MapLayout::tile_hash`. */
export function tileHash(tiles: Uint8Array): bigint {
  let h = 0xcbf29ce484222325n;
  for (const tile of tiles) h = BigInt.asUintN(64, (h ^ BigInt(tile)) * 0x100000001b3n);
  return h;
}

/** Code that players share to play the same map, such as `farmland-4-320-v4-81732`. */
export function formatMapCode({ mapId, teams, size, seed }: LayoutSettings): string {
  const layout = seed === STANDARD_LAYOUT_SEED ? 'standard' : `v${MAP_GENERATOR_VERSION}-${seed}`;
  return `${mapId.replaceAll('_', '-')}-${teams}-${size}-${layout}`;
}

/** Reads a map code. The caller checks that the map and its settings exist. Returns a message on failure. */
export function parseMapCode(code: string): LayoutSettings | string {
  const m = /^([a-z-]+)-(\d)-(\d{3})-(?:standard|v(\d+)-([1-9]\d{0,8}))$/.exec(code.trim().toLowerCase());
  if (!m) return 'This is not a map code. A code looks like farmland-4-320-v4-81732.';
  const [, map, teams, size, version, seed] = m;
  if (version !== undefined && Number(version) !== MAP_GENERATOR_VERSION) {
    return 'This map code is from another version of the game.';
  }
  return {
    mapId: map.replaceAll('-', '_'),
    teams: Number(teams),
    size: Number(size),
    seed: Number(seed ?? STANDARD_LAYOUT_SEED),
  };
}

const CACHE_SIZE = 8;

interface Job {
  key: string;
  settings: LayoutSettings;
  resolve: (layout: GeneratedLayout | null) => void;
}

/** Makes layouts for the menu. While one is being made, only the newest of the other requests is kept. */
export class MapLayouts {
  private worker: Worker | null = null;
  private running: (Job & { id: number }) | null = null;
  private waiting: Job | null = null;
  private nextId = 1;
  private readonly cache = new Map<string, Promise<GeneratedLayout | null>>();
  private readonly finished = new Map<string, GeneratedLayout>();

  /** A layout that has been made already. */
  public ready(settings: LayoutSettings): GeneratedLayout | null {
    return this.finished.get(formatMapCode(settings)) ?? null;
  }

  /** Resolves to null if the layout cannot be made or a newer request replaced this one. */
  public get(settings: LayoutSettings): Promise<GeneratedLayout | null> {
    const key = formatMapCode(settings);
    const known = this.cache.get(key);
    if (known) return known;
    const made = new Promise<GeneratedLayout | null>((resolve) => {
      this.waiting?.resolve(null);
      this.waiting = { key, settings, resolve };
    });
    this.cache.set(key, made);
    void made.then((layout) => {
      if (layout) this.finished.set(key, layout);
      else this.cache.delete(key);
      for (const old of [...this.finished.keys()].slice(0, -CACHE_SIZE)) {
        this.finished.delete(old);
        this.cache.delete(old);
      }
    });
    this.startNext();
    return made;
  }

  private startNext(): void {
    if (this.running || !this.waiting) return;
    this.running = { ...this.waiting, id: this.nextId++ };
    this.waiting = null;
    const { id, settings } = this.running;
    try {
      this.worker ??= this.createWorker();
      this.worker.postMessage({
        id,
        moduleUrls: preferredMapWasmUrls(),
        expectedGeneratorVersion: MAP_GENERATOR_VERSION,
        ...settings,
      } satisfies MapWorkerRequest);
    } catch {
      this.finish(null);
    }
  }

  private createWorker(): Worker {
    const worker = new Worker(new URL('./mapWorker.ts', import.meta.url), { type: 'module' });
    worker.onmessage = async (event: MessageEvent<MapWorkerReply>) => {
      const { id, bytes } = event.data;
      const layout = bytes.length > 0 ? await decodeLayout(bytes).catch(() => null) : null;
      if (this.running?.id === id) this.finish(layout);
    };
    worker.onerror = () => {
      worker.terminate();
      this.worker = null;
      this.finish(null);
    };
    return worker;
  }

  private finish(layout: GeneratedLayout | null): void {
    const job = this.running;
    this.running = null;
    job?.resolve(layout);
    this.startNext();
  }
}

/**
 * Orders candidate WASM URLs for the map preview worker. Under cross-origin isolation, prefer the
 * threaded build so previews match the active simulation build rather than a potentially stale
 * single-threaded fallback.
 */
export function preferredMapWasmUrls(
  isolated = globalThis.crossOriginIsolated === true,
  hasSab = typeof SharedArrayBuffer !== 'undefined',
  hasSingle = hasSingleWasmBuild()
): string[] {
  const threaded = wasmModuleUrl('threaded');
  if (!hasSingle) return [threaded];
  const single = wasmModuleUrl('single');
  return isolated && hasSab ? [threaded, single] : [single, threaded];
}

async function decodeLayout(bytes: Uint8Array): Promise<GeneratedLayout> {
  const json = new Blob([bytes as BlobPart]).stream().pipeThrough(new DecompressionStream('deflate'));
  return { bytes, data: (await new Response(json).json()) as MapLayoutData };
}
