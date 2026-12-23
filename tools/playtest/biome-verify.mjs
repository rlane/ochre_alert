#!/usr/bin/env node
// Checks that a map's biome stays readable in play, and that changing biome leaks no textures.
// usage: node tools/playtest/biome-verify.mjs <outDir> [mapId/teams] [--pictures]
// (default map alpine_village/4; --pictures leaves out the slow switching check)
// Takes pictures of a battle between all teams on open ground (team colours, health bars, tracks,
// craters, smoke), then of the fog of war, then switches between that map and Farmland ten times.
// Needs a WASM build and `npm run build` in web/ first.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { createInstrumentedPage, launchPlaytestBrowser, startVitePreview } from './lib/browser.mjs';

const args = process.argv.slice(2);
const picturesOnly = args.includes('--pictures');
const [outDir, map = 'alpine_village/4'] = args.filter((a) => !a.startsWith('--'));
if (!outDir) throw new Error('usage: biome-verify.mjs <outDir> [mapId/teams]');
fs.mkdirSync(outDir, { recursive: true });
const [mapId, teams] = map.split('/');

function makeScene(id, teamCount, ...flags) {
  const file = path.join(outDir, `${id}-${teamCount}${flags.join('')}.oastate`);
  const out = execFileSync(
    'cargo',
    ['run', '--release', '-q', '-p', 'rts-sim', '--example', 'map_scene', '--', id, teamCount, file, ...flags],
    { encoding: 'utf8' }
  );
  return { bytes: Array.from(fs.readFileSync(file)), at: out.trim().split(',').map(Number) };
}

const server = await startVitePreview();
const browser = await launchPlaytestBrowser();
const problems = [];
try {
  const session = await createInstrumentedPage(browser, server.url, { width: 1600, height: 1000 });
  const { page, waitFrames } = session;
  await page.addStyleTag({ content: '#app > :not(canvas) { visibility: hidden !important; }' });
  const load = (bytes) => page.evaluate((b) => window.__RTS__.loadCheckpoint(b), bytes);
  // The game drops effects after any frame longer than 0.25 s, and software rendering is slower than
  // that. So run the page's clock at a quarter of real speed, and play in a small window.
  await page.evaluate(() => {
    const start = performance.now();
    const realFrame = window.requestAnimationFrame.bind(window);
    window.requestAnimationFrame = (cb) => realFrame((now) => cb(start + (now - start) / 4));
  });
  const play = async (gameMs) => {
    await page.setViewportSize({ width: 320, height: 200 });
    await page.evaluate(() => window.__RTS__.setPaused(false));
    await page.waitForTimeout(gameMs * 4);
    await page.evaluate(() => window.__RTS__.setPaused(true));
    await page.setViewportSize({ width: 1600, height: 1000 });
  };
  const shot = async (name, zoom, [x, z]) => {
    await page.evaluate(([zm, px, pz]) => window.__RTS__.setZoom(zm, px, pz), [zoom, x, z]);
    await waitFrames(4);
    await page.screenshot({ path: path.join(outDir, `${mapId}-${teams}-${name}.png`) });
  };

  const battle = makeScene(mapId, teams, '--battle');
  await page.setViewportSize({ width: 320, height: 200 });
  await load(battle.bytes);
  await page.evaluate(() => window.__RTS__.setOmniscient(true));
  await page.evaluate(([x, z]) => window.__RTS__.setZoom(18, x, z), battle.at);
  await page.evaluate(() => window.__RTS__.selectOwnedUnits());
  await play(1500);
  await shot('battle', 18, battle.at);
  const called = await page.evaluate(
    ([x, z]) => [window.__RTS__.issueArtilleryCall(x, z + 3), window.__RTS__.issueSmokeCall(x + 9, z - 9)],
    battle.at
  );
  console.log('artillery and smoke called:', called);
  await play(6000);
  const craters = await page.evaluate(() => window.__RTS__.getRendererPerfStats().craterCount);
  console.log('craters:', craters);
  if (!craters) problems.push('the battle left no craters to look at');
  await shot('aftermath', 18, battle.at);
  await page.evaluate(() => window.__RTS__.setOmniscient(false));
  await shot('fog', 60, battle.at);
  await shot('fog-close', 24, battle.at);

  if (!picturesOnly) {
    const scenes = [makeScene(mapId, teams), makeScene('farmland', 2)];
    const counts = [];
    for (let i = 0; i <= 10; i++) {
      for (const scene of scenes) {
        await load(scene.bytes);
        await waitFrames(3);
      }
      counts.push(
        await page.evaluate(() => {
          const { textures, geometries } = window.__RTS__.getRendererPerfStats();
          return { textures, geometries };
        })
      );
    }
    const [first, last] = [counts[0], counts[counts.length - 1]];
    console.log('after 1 switch:', first, 'after 10 more:', last);
    if (last.textures > first.textures) problems.push(`textures grew from ${first.textures} to ${last.textures}`);
    if (last.geometries > first.geometries) {
      problems.push(`geometries grew from ${first.geometries} to ${last.geometries}`);
    }
  }
  problems.push(...session.pageErrors, ...session.consoleErrors);
} finally {
  await browser.close();
  await server.stop();
}
for (const p of problems) console.error('PROBLEM', p);
process.exit(problems.length ? 1 : 0);
