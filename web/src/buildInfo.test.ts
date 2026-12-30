import { afterEach, expect, test, vi } from 'vitest';
import { getBuildInfo, getEnvLabel, isDevServer } from './buildInfo';
import { getEnabledMaps, SUPPORTED_MAPS } from './net/netProtocol';

afterEach(() => {
  vi.unstubAllGlobals();
});

test('getEnvLabel, isDevServer, and getBuildInfo omit label when meta tag is absent', () => {
  vi.stubGlobal('__GIT_COMMIT__', '0123456789ab');
  vi.stubGlobal('__BUILD_TIME__', '2026-12-30T18:00:00.000Z');
  expect(getEnvLabel()).toBeNull();
  expect(isDevServer()).toBe(false);
  expect(getBuildInfo()).toEqual({
    label: '0123456 · 2026-12-30 18:00 UTC',
    title: 'Build 0123456789ab (2026-12-30T18:00:00.000Z)',
  });
});

test('getEnvLabel, isDevServer, and getBuildInfo prefix label when ochre-env meta tag is set', () => {
  vi.stubGlobal('__GIT_COMMIT__', '0123456789ab');
  vi.stubGlobal('__BUILD_TIME__', '2026-12-30T18:00:00.000Z');
  vi.stubGlobal('document', {
    querySelector: (selector: string) =>
      selector === 'meta[name="ochre-env"]'
        ? { getAttribute: (name: string) => (name === 'content' ? 'dev' : null) }
        : null,
  });
  expect(getEnvLabel()).toBe('dev');
  expect(isDevServer()).toBe(true);
  expect(getBuildInfo()).toEqual({
    label: 'DEV · 0123456 · 2026-12-30 18:00 UTC',
    title: '[DEV] Build 0123456789ab (2026-12-30T18:00:00.000Z)',
  });
});

test('isDevServer is false for non-dev env labels and gates new maps via getEnabledMaps', () => {
  expect(getEnabledMaps().map((m) => m.id)).toEqual([
    'alpine_village',
    'urban_desert',
    'farmland',
  ]);

  vi.stubGlobal('document', {
    querySelector: (selector: string) =>
      selector === 'meta[name="ochre-env"]'
        ? { getAttribute: (name: string) => (name === 'content' ? 'staging' : null) }
        : null,
  });
  expect(isDevServer()).toBe(false);
  expect(getEnabledMaps().map((m) => m.id)).toEqual([
    'alpine_village',
    'urban_desert',
    'farmland',
  ]);

  vi.stubGlobal('document', {
    querySelector: (selector: string) =>
      selector === 'meta[name="ochre-env"]'
        ? { getAttribute: (name: string) => (name === 'content' ? 'DEV' : null) }
        : null,
  });
  expect(isDevServer()).toBe(true);
  expect(getEnabledMaps()).toEqual(SUPPORTED_MAPS);
});
