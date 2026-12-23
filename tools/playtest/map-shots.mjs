#!/usr/bin/env node
// Screenshots authored maps in the real client, for comparison with docs/maps/images.
// usage: node tools/playtest/map-shots.mjs <outDir> [mapId/teams[/size[/seed]] ...]   (size 192, 256, 320 or 384; default 256)
//        seed 0, the default, is the standard layout
//        [--units] adds squads, garrisons and helicopters around some buildings
//        [--at=x,z,zoom] adds one extra close-up per map
//        [--views=full,mid,close] picks the standard views (--views= for none)
// Needs a WASM build and `npm run build` in web/ first.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { createInstrumentedPage, launchPlaytestBrowser, startVitePreview } from './lib/browser.mjs';

const args = process.argv.slice(2);
const at = args.filter((a) => a.startsWith('--at=')).map((a) => a.slice(5).split(',').map(Number));
const sceneFlags = args.filter((a) => a === '--units');
const viewArg = args.find((a) => a.startsWith('--views='))?.slice(8).split(',');
const [outDir, ...wanted] = args.filter((a) => !a.startsWith('--'));
if (!outDir) throw new Error('usage: map-shots.mjs <outDir> [mapId/teams[/size[/seed]] ...] [--at=x,z,zoom]');
fs.mkdirSync(outDir, { recursive: true });
const maps = wanted.length
  ? wanted
  : ['alpine_village', 'urban_desert', 'farmland'].flatMap((id) => [2, 3, 4].map((teams) => `${id}/${teams}`));

const server = await startVitePreview();
const browser = await launchPlaytestBrowser();
let failed = false;
try {
  const session = await createInstrumentedPage(browser, server.url, { width: 1600, height: 1000 });
  const { page, waitFrames } = session;
  page.on('console', (m) => m.text().startsWith('loaded and built') && console.log(' ', m.text()));
  await page.addStyleTag({ content: '#app > :not(canvas) { visibility: hidden !important; }' });
  for (const map of maps) {
    const [mapId, teams, size = '256', seed = '0'] = map.split('/');
    const name = [mapId, teams, ...(size === '256' ? [] : [size]), ...(seed === '0' ? [] : [`seed${seed}`])].join('-');
    const started = Date.now();
    const scene = path.join(outDir, `${name}.oastate`);
    execFileSync(
      'cargo',
      ['run', '--release', '-q', '-p', 'rts-sim', '--example', 'map_scene', '--', mapId, teams, scene, `--size=${size}`, `--seed=${seed}`, ...sceneFlags],
      { stdio: 'inherit' }
    );
    await page.evaluate(
      async (bytes) => {
        const r = window.__RTS__;
        const start = performance.now();
        await r.loadCheckpoint(bytes);
        console.log(`loaded and built in ${Math.round(performance.now() - start)} ms`);
        await r.setPaused(true);
        r.setOmniscient(true);
      },
      Array.from(fs.readFileSync(scene))
    );
    const views = [
      ['full', size / 2, size / 2, size * 0.41],
      ['mid', size / 2, size / 2, 42],
      ['close', size / 2, size / 2, 18],
    ].filter(([view]) => !viewArg || viewArg.includes(view));
    views.push(
      ...at.map(([x, z, zoom], i) => [`at${i}`, x, z, zoom])
    );
    for (const [view, x, z, zoom] of views) {
      await page.evaluate(([zm, px, pz]) => window.__RTS__.setZoom(zm, px, pz), [zoom, x, z]);
      await waitFrames(4);
      await page.screenshot({ path: path.join(outDir, `${name}-${view}.png`) });
      const perf = await page.evaluate(() => window.__RTS__.getRendererPerfStats());
      console.log(map, view, 'draw calls', perf.calls ?? perf.drawCalls, 'triangles', perf.triangles);
    }
    console.log(map, 'done in', Date.now() - started, 'ms');
  }
  if (session.pageErrors.length || session.consoleErrors.length) {
    failed = true;
    console.error('page errors:', session.pageErrors, session.consoleErrors);
  }
} finally {
  await browser.close();
  await server.stop();
}
process.exit(failed ? 1 : 0);
