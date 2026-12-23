#!/usr/bin/env node
// Launches every authored map in every size from the skirmish menu, the way a player would, and checks
// that the match runs on that layout. The menu offers two and four teams, not three.
// The window is small because the match behind the menu is drawn in software.
// usage: node tools/playtest/map-menu-verify.mjs [outDir] [mapId]   (needs a WASM build and `npm run build`)
import fs from 'node:fs';
import path from 'node:path';
import { createInstrumentedPage, launchPlaytestBrowser, startVitePreview } from './lib/browser.mjs';

const hashes = JSON.parse(
  fs.readFileSync(new URL('../../crates/rts-sim/maps/cell-hashes.json', import.meta.url), 'utf8')
);
const [outDir, onlyMap] = process.argv.slice(2);
if (outDir) fs.mkdirSync(outDir, { recursive: true });
const server = await startVitePreview();
const browser = await launchPlaytestBrowser();
const problems = [];
try {
  const session = await createInstrumentedPage(browser, server.url, { width: 800, height: 500 });
  const { page, waitFrames } = session;
  const openMenu = async () => {
    await page.evaluate(() => window.__RTS__.openLobby('skirmish'));
    await page.click('button[data-tab="skirmish"]');
  };
  await openMenu();
  const listed = await page.$$eval('#sk-map option', (os) => os.map((o) => ({ id: o.value, label: o.textContent })));
  const maps = listed.filter((m) => m.id !== 'classic' && (!onlyMap || m.id === onlyMap));
  if (!maps.length) problems.push('no maps in the menu');
  for (const { id, label } of maps) {
    for (const [size, tiles] of [['small', 192], ['medium', 256], ['large', 320], ['huge', 384]]) {
      for (const [teams, preset] of [[2, '1v1'], [4, '1v1v1v1']]) {
        await openMenu();
        await page.selectOption('#sk-map', id);
        await page.selectOption('#sk-preset', preset);
        await page.selectOption('#sk-map-size', size);
        const key = `${id}/${teams}/${tiles}`;
        if (outDir) await page.screenshot({ path: path.join(outDir, `menu-${key.replaceAll('/', '-')}.png`) });
        await page.click('#sk-launch');
        await waitFrames(2);
        const got = await page.evaluate(() => window.__RTS__.getTerrainHash());
        console.log(got === hashes[key] ? 'ok      ' : 'MISMATCH', key, got);
        if (got !== hashes[key]) problems.push(`${label}: ${key} started on other terrain`);
      }
    }
  }
  problems.push(...session.pageErrors, ...session.consoleErrors);
} finally {
  await browser.close();
  await server.stop();
}
for (const p of problems) console.error('PROBLEM', p);
process.exit(problems.length ? 1 : 0);
