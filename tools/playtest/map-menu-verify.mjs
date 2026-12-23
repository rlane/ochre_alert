#!/usr/bin/env node
// Launches every authored map from the skirmish menu, the way a player would, and checks that the
// match runs on that layout and that sizes and presets the map lacks cannot be picked.
// usage: node tools/playtest/map-menu-verify.mjs [outDir]   (needs a WASM build and `npm run build`)
import fs from 'node:fs';
import path from 'node:path';
import { createInstrumentedPage, launchPlaytestBrowser, startVitePreview } from './lib/browser.mjs';

const hashes = JSON.parse(
  fs.readFileSync(new URL('../../crates/rts-sim/maps/cell-hashes.json', import.meta.url), 'utf8')
);
const outDir = process.argv[2];
if (outDir) fs.mkdirSync(outDir, { recursive: true });
const server = await startVitePreview();
const browser = await launchPlaytestBrowser();
const problems = [];
try {
  const session = await createInstrumentedPage(browser, server.url, { width: 1600, height: 1000 });
  const { page, waitFrames } = session;
  const openMenu = async () => {
    await page.evaluate(() => window.__RTS__.openLobby('skirmish'));
    await page.click('button[data-tab="skirmish"]');
  };
  await openMenu();
  const maps = await page.$$eval('#sk-map option', (os) =>
    os.map((o) => ({ id: o.value, label: o.textContent })).filter((o) => o.id !== 'classic')
  );
  for (const { id, label } of maps) {
    await openMenu();
    await page.selectOption('#sk-preset', '1v1');
    await page.selectOption('#sk-map', id);
    const menu = await page.evaluate(() => ({
      size: document.querySelector('#sk-map-size').value,
      sizeLocked: document.querySelector('#sk-map-size').disabled,
      ffaLocked: document.querySelector('#sk-preset option[value="1v1v1v1"]').disabled,
    }));
    if (menu.size !== 'medium' || !menu.sizeLocked) problems.push(`${label}: size is not fixed`);
    for (const teams of menu.ffaLocked ? [2] : [2, 4]) {
      await openMenu();
      await page.selectOption('#sk-map', id);
      await page.selectOption('#sk-preset', teams === 2 ? '1v1' : '1v1v1v1');
      if (outDir && teams === 2) await page.screenshot({ path: path.join(outDir, `menu-${id}.png`) });
      await page.click('#sk-launch');
      await waitFrames(10);
      const got = await page.evaluate(() => window.__RTS__.getTerrainHash());
      const key = `${id}/${teams}`;
      console.log(got === hashes[key] ? 'ok      ' : 'MISMATCH', key, got);
      if (got !== hashes[key]) problems.push(`${label}: ${teams} teams started on other terrain`);
      if (outDir) await page.screenshot({ path: path.join(outDir, `start-${id}-${teams}.png`) });
    }
  }
  problems.push(...session.pageErrors, ...session.consoleErrors);
} finally {
  await browser.close();
  await server.stop();
}
for (const p of problems) console.error('PROBLEM', p);
process.exit(problems.length ? 1 : 0);
