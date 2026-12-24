// Slice for leaving a match.
import path from 'node:path';
import { addFinding } from '../lib/checks.mjs';
import { saveScreenshot } from '../lib/filmstrip.mjs';
import { startRtsServer } from '../lib/server.mjs';
import { setServerAddress } from './ui.mjs';

/**
 * Starts a skirmish on another map from the menu and leaves it again, then does the same with a
 * match on a local server, and rejoins that. Checks that the old map is covered until the new one is
 * drawn, that "Leave Match" asks first, and that the form that hosts a match has no map size.
 */
export async function runLeaveMatch({ session, outDir, result }) {
  const { page } = session;
  const check = (what, ok, detail = '') => {
    if (!ok) addFinding(result, 'P0', '@web-frontend', 'LEAVE_MATCH', `Not so: ${what} ${detail}`);
  };
  const gameServer = await startRtsServer();
  const gameServerUrl = `ws://127.0.0.1:${gameServer.port}`;
  try {
    const shot = async (name) => {
      const file = path.join(outDir, `leave_${name}.png`);
      saveScreenshot(await page.screenshot({ type: 'png' }), file);
      result.screenshots.push(file);
    };
    const isShown = (selector) => page.locator(selector).isVisible();

    check('no match to leave at startup', !(await isShown('#lobby-leave-match')));
    await setServerAddress(page, gameServer);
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
    await page.keyboard.press('/');
    await page.keyboard.type('credits 9000');
    await page.keyboard.press('Enter');
    check('no cheats on a server', (await page.textContent('.game-console-error')).startsWith('Cheats are off'));
    await page.keyboard.press('Escape');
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
  } finally {
    await gameServer.stop();
  }
}
