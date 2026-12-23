#!/usr/bin/env node
// Screenshots authored maps in the real client, for comparison with docs/maps/images.
// usage: node tools/playtest/map-shots.mjs <outDir> [mapId/teams ...]
//        [--at=x,z,zoom] adds one extra close-up per map
// Needs a WASM build and `npm run build` in web/ first.
import fs from 'node:fs';
import path from 'node:path';
import { createInstrumentedPage, launchPlaytestBrowser, startVitePreview } from './lib/browser.mjs';

const args = process.argv.slice(2);
const at = args.filter((a) => a.startsWith('--at=')).map((a) => a.slice(5).split(',').map(Number));
const [outDir, ...wanted] = args.filter((a) => !a.startsWith('--'));
if (!outDir) throw new Error('usage: map-shots.mjs <outDir> [mapId/teams ...] [--at=x,z,zoom]');
fs.mkdirSync(outDir, { recursive: true });
const maps = wanted.length ? wanted : ['alpine_village/2', 'alpine_village/3', 'alpine_village/4', 'farmland/2'];

const server = await startVitePreview();
const browser = await launchPlaytestBrowser();
let failed = false;
try {
  const session = await createInstrumentedPage(browser, server.url, { width: 1600, height: 1000 });
  const { page, waitFrames } = session;
  await page.addStyleTag({ content: '#app > :not(canvas) { visibility: hidden !important; }' });
  for (const map of maps) {
    const [mapId, teams] = map.split('/');
    const started = Date.now();
    await page.evaluate(
      async ([id, n]) => {
        const r = window.__RTS__;
        await r.startSkirmish(1, n, n, undefined, 256, 256, undefined, id);
        r.setOmniscient(true);
        await r.setPaused(true);
      },
      [mapId, Number(teams)]
    );
    const views = [
      ['full', 128, 128, 105],
      ['mid', 128, 128, 42],
      ['close', 128, 128, 18],
      ...at.map(([x, z, zoom], i) => [`at${i}`, x, z, zoom]),
    ];
    for (const [name, x, z, zoom] of views) {
      await page.evaluate(([zm, px, pz]) => window.__RTS__.setZoom(zm, px, pz), [zoom, x, z]);
      await waitFrames(4);
      await page.screenshot({ path: path.join(outDir, `${mapId}-${teams}-${name}.png`) });
      const perf = await page.evaluate(() => window.__RTS__.getRendererPerfStats());
      console.log(map, name, 'draw calls', perf.calls ?? perf.drawCalls, 'triangles', perf.triangles);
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
