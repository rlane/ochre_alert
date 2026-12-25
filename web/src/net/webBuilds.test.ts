import { afterEach, expect, test, vi } from 'vitest';
import { pageOfBuild, publishedCommit, siteRoot } from './webBuilds';

afterEach(() => vi.unstubAllGlobals());

test('only builds at a versioned address belong to a site with several', () => {
  expect(siteRoot('/ochre_alert/v/0123456789ab/')).toBe('/ochre_alert/');
  expect(siteRoot('/v/0123456789ab/')).toBe('/');
  expect(siteRoot('/ochre_alert/')).toBeNull();
  expect(siteRoot('/')).toBeNull();
});

test('reads which build is published', async () => {
  const answers = [
    Response.json({ commit: '0123456789ab' }),
    Response.json({ commit: '../evil' }),
    new Response('', { status: 404 }),
    new Response('<html>'),
  ];
  vi.stubGlobal('fetch', () => Promise.resolve(answers.shift()));
  expect(await publishedCommit('/g/')).toBe('0123456789ab');
  expect(await publishedCommit('/g/')).toBeNull();
  expect(await publishedCommit('/g/')).toBeNull();
  expect(await publishedCommit('/g/')).toBeNull();
  expect(await publishedCommit(null)).toBeNull();
});

test('finds the page of an earlier build if the site still has it', async () => {
  vi.stubGlobal('fetch', (url: string) =>
    Promise.resolve(new Response('', { status: url === '/g/v/0123456789ab/' ? 200 : 404 }))
  );
  expect(await pageOfBuild('0123456789ab-dirty', '/g/')).toBe('/g/v/0123456789ab/');
  expect(await pageOfBuild('ba9876543210', '/g/')).toBeNull();
  expect(await pageOfBuild('unknown', '/g/')).toBeNull();
});
