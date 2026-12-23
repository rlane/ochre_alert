#!/usr/bin/env node
// Starts a skirmish on another map from the menu and leaves it again, the way a player would. Checks
// that the old map is covered until the new one is drawn, and that "Leave Match" asks first and then
// returns to the lobby. Then leaves a match on a local server and rejoins it. Also checks that the form
// that hosts a match does not ask for a map size.
// usage: node tools/playtest/leave-match-verify.mjs [outDir]
//        (needs scripts/build-wasm.sh, `npm run build`, and `cargo build -p rts-server`)
import fs from 'node:fs';
import path from 'node:path';
import { createInstrumentedPage, launchPlaytestBrowser, startVitePreview } from './lib/browser.mjs';
import { startRtsServer } from './lib/server.mjs';

const [outDir] = process.argv.slice(2);
if (outDir) fs.mkdirSync(outDir, { recursive: true });
const server = await startVitePreview();
const gameServer = await startRtsServer();
const gameServerUrl = `ws://127.0.0.1:${gameServer.port}`;
const browser = await launchPlaytestBrowser();
const problems = [];
const check = (what, ok, detail = '') => {
  console.log(ok ? 'ok      ' : 'MISMATCH', what, detail);
  if (!ok) problems.push(what);
};
try {
  const { page, pageErrors } = await createInstrumentedPage(browser, server.url, { width: 800, height: 500 });
  await page.waitForFunction(() => window.__RTS__, null, { timeout: 60000 });
  const shot = async (name) => outDir && page.screenshot({ path: path.join(outDir, `${name}.png`) });
  const isShown = (selector) => page.locator(selector).isVisible();

  check('no match to leave at startup', !(await isShown('#lobby-leave-match')));
  await page.click('button[data-tab="host"]');
  check('host form has no map size', (await page.locator('#host-create-view select').count()) === 0);
  await shot('host');

  await page.click('button[data-tab="skirmish"]');
  await page.selectOption('#sk-map', 'urban_desert');
  // Notes, on every frame, whether the player can see the map. The lobby has a black backdrop.
  await page.evaluate(() => {
    const hidden = (id) => document.getElementById(id).classList.contains('hidden');
    window.seenMapWidths = new Set();
    const look = () => {
      if (hidden('match-loading') && !document.querySelector('.lobby-startup-backdrop:not(.hidden)')) {
        window.seenMapWidths.add(window.__RTS__.getStatus().mapWidth);
      }
      requestAnimationFrame(look);
    };
    look();
  });
  await page.click('#sk-launch');
  await page.waitForFunction(() => !document.getElementById('match-loading').classList.contains('hidden'));
  await shot('loading');
  await page.waitForFunction(() => document.getElementById('match-loading').classList.contains('hidden'), null, {
    timeout: 60000,
  });
  await shot('started');
  // The backdrop is 256 tiles wide, and the 1v1 preset plays on 192.
  const seen = await page.evaluate(() => [...window.seenMapWidths]);
  check('only the new map was seen', JSON.stringify(seen) === '[192]', JSON.stringify(seen));

  await page.evaluate(() => window.__RTS__.openLobby('skirmish'));
  check('a match can be left', await isShown('#lobby-leave-match'));
  await shot('lobby');
  await page.click('#lobby-leave-match');
  check('leaving asks first', (await page.textContent('#lobby-leave-match')) === 'Really leave?');
  await page.click('#lobby-leave-match');
  await page.waitForFunction(() => document.querySelector('.lobby-startup-backdrop:not(.hidden)'), null, {
    timeout: 60000,
  });
  check('no match to leave afterwards', !(await isShown('#lobby-leave-match')));
  check('nothing to close to', !(await isShown('#lobby-close')));
  await shot('left');

  const inMatch = () => window.__RTS__.getStatus().dataSource === 'MULTIPLAYER';
  await page.evaluate((url) => window.__RTS__.connectMultiplayer(url), gameServerUrl);
  await page.waitForFunction(() => document.querySelector('#join-conn-status.mp-conn-online'));
  await page.evaluate(() => window.__RTS__.startMultiplayerMatch(1337, 2, 2));
  await page.waitForFunction(inMatch, null, { timeout: 60000 });
  await page.waitForFunction(() => document.getElementById('match-loading').classList.contains('hidden'));
  await page.evaluate(() => window.__RTS__.openLobby('join'));
  await page.click('#lobby-leave-match');
  await page.click('#lobby-leave-match');
  await page.waitForFunction(() => document.querySelector('.lobby-startup-backdrop:not(.hidden)'), null, {
    timeout: 60000,
  });
  check('left the match on the server', !(await page.evaluate(inMatch)));
  await page.locator('#lobby-rejoin-btn').waitFor({ timeout: 15000 });
  await shot('rejoin');
  await page.click('#lobby-rejoin-btn');
  await page.waitForFunction(inMatch, null, { timeout: 60000 });
  check('rejoined the match', true);
  check('no page errors', pageErrors.length === 0, pageErrors.join('\n'));
} finally {
  await browser.close();
  await gameServer.stop();
  await server.stop();
}
console.log(problems.length ? `FAILED: ${problems.join('; ')}` : 'PASSED');
process.exitCode = problems.length ? 1 : 0;
