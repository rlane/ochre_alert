#!/usr/bin/env node
// Screenshots authored maps in the real client, for comparison with docs/maps/images.
// usage: node tools/playtest/map-shots.mjs <outDir> [mapId/teams ...]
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
if (!outDir) throw new Error('usage: map-shots.mjs <outDir> [mapId/teams ...] [--at=x,z,zoom]');
fs.mkdirSync(outDir, { recursive: true });
const maps = wanted.length ? wanted : ['alpine_village/2', 'alpine_village/3', 'alpine_village/4', 'urban_desert/2', 'farmland/2'];

const server = await startVitePreview();
const browser = await launchPlaytestBrowser();
let failed = false;
try {
  const session = await createInstrumentedPage(browser, server.url, { width: 1600, height: 1000 });
  const { page, waitFrames } = session;
  page.on('console', (m) => m.text().startsWith('loaded and built') && console.log(' ', m.text()));
  await page.addStyleTag({ content: '#app > :not(canvas) { visibility: hidden !important; }' });
  for (const map of maps) {
    const [mapId, teams] = map.split('/');
    const started = Date.now();
    const scene = path.join(outDir, `${mapId}-${teams}.oastate`);
    execFileSync(
      'cargo',
      ['run', '--release', '-q', '-p', 'rts-sim', '--example', 'map_scene', '--', mapId, teams, scene, ...sceneFlags],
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
      ['full', 128, 128, 105],
      ['mid', 128, 128, 42],
      ['close', 128, 128, 18],
    ].filter(([name]) => !viewArg || viewArg.includes(name));
    views.push(
      ...at.map(([x, z, zoom], i) => [`at${i}`, x, z, zoom])
    );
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
