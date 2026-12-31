import { beforeEach, describe, expect, it, vi } from 'vitest';
import { MAP_GENERATOR_VERSION, preferredMapWasmUrls } from './mapLayouts';
import { clearLoadedMapGenerators, generateWithFallback, type MapWasmModule } from './mapWorker';

beforeEach(() => {
  clearLoadedMapGenerators();
  vi.stubGlobal('location', { href: 'http://localhost:8091/' });
});

describe('preferredMapWasmUrls', () => {
  it('prefers threaded WASM under cross-origin isolation with SharedArrayBuffer', () => {
    const urls = preferredMapWasmUrls(true, true, true);
    expect(urls).toHaveLength(2);
    expect(urls[0]).toMatch(/\/wasm\/rts_wasm\.js$/);
    expect(urls[1]).toMatch(/\/wasm-single\/rts_wasm\.js$/);
  });

  it('prefers single-threaded WASM when not cross-origin isolated', () => {
    const urls = preferredMapWasmUrls(false, false, true);
    expect(urls).toHaveLength(2);
    expect(urls[0]).toMatch(/\/wasm-single\/rts_wasm\.js$/);
    expect(urls[1]).toMatch(/\/wasm\/rts_wasm\.js$/);
  });

  it('returns only threaded WASM when no single build exists', () => {
    const urls = preferredMapWasmUrls(false, false, false);
    expect(urls).toHaveLength(1);
    expect(urls[0]).toMatch(/\/wasm\/rts_wasm\.js$/);
  });
});

describe('generateWithFallback', () => {
  it('skips a build with mismatched generator version', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const stale: MapWasmModule = {
      default: () => Promise.resolve(undefined),
      map_generator_version: () => MAP_GENERATOR_VERSION - 1,
      generate_map_layout: () => new Uint8Array([9, 9]),
    };
    const fresh: MapWasmModule = {
      default: () => Promise.resolve(undefined),
      map_generator_version: () => MAP_GENERATOR_VERSION,
      generate_map_layout: () => new Uint8Array([1, 2, 3]),
    };
    const importer = (url: string) => Promise.resolve(url === 'stale' ? stale : fresh);
    const out = await generateWithFallback(
      ['stale', 'fresh'],
      MAP_GENERATOR_VERSION,
      'timberline',
      42,
      2,
      256,
      importer
    );
    expect(Array.from(out)).toEqual([1, 2, 3]);
    expect(warn).toHaveBeenCalledOnce();
    warn.mockRestore();
  });

  it('falls back to the next URL when the first returns empty bytes for a map', async () => {
    const olderSameVer: MapWasmModule = {
      default: () => Promise.resolve(undefined),
      map_generator_version: () => MAP_GENERATOR_VERSION,
      generate_map_layout: (mapId) => (mapId === 'farmland' ? new Uint8Array([7]) : new Uint8Array()),
    };
    const complete: MapWasmModule = {
      default: () => Promise.resolve(undefined),
      map_generator_version: () => MAP_GENERATOR_VERSION,
      generate_map_layout: () => new Uint8Array([4, 5]),
    };
    const importer = (url: string) => Promise.resolve(url === 'old' ? olderSameVer : complete);
    const out = await generateWithFallback(
      ['old', 'new'],
      MAP_GENERATOR_VERSION,
      'pacific_atoll',
      1,
      2,
      192,
      importer
    );
    expect(Array.from(out)).toEqual([4, 5]);
  });
});
