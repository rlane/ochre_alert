import { afterEach, expect, test, vi } from 'vitest';
import { getBuildInfo, getEnvLabel } from './buildInfo';

afterEach(() => {
  vi.unstubAllGlobals();
});

test('getEnvLabel and getBuildInfo omit label when meta tag is absent', () => {
  vi.stubGlobal('__GIT_COMMIT__', '0123456789ab');
  vi.stubGlobal('__BUILD_TIME__', '2026-12-30T18:00:00.000Z');
  expect(getEnvLabel()).toBeNull();
  expect(getBuildInfo()).toEqual({
    label: '0123456 · 2026-12-30 18:00 UTC',
    title: 'Build 0123456789ab (2026-12-30T18:00:00.000Z)',
  });
});

test('getEnvLabel and getBuildInfo prefix label when ochre-env meta tag is set', () => {
  vi.stubGlobal('__GIT_COMMIT__', '0123456789ab');
  vi.stubGlobal('__BUILD_TIME__', '2026-12-30T18:00:00.000Z');
  vi.stubGlobal('document', {
    querySelector: (selector: string) =>
      selector === 'meta[name="ochre-env"]'
        ? { getAttribute: (name: string) => (name === 'content' ? 'dev' : null) }
        : null,
  });
  expect(getEnvLabel()).toBe('dev');
  expect(getBuildInfo()).toEqual({
    label: 'DEV · 0123456 · 2026-12-30 18:00 UTC',
    title: '[DEV] Build 0123456789ab (2026-12-30T18:00:00.000Z)',
  });
});
