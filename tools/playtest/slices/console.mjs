// Slice for the console that `/` opens, and the cheats in it.
import fs from 'node:fs';
import path from 'node:path';
import { addFinding } from '../lib/checks.mjs';
import { saveScreenshot } from '../lib/filmstrip.mjs';

/**
 * Uses the console the way a player would: it refuses cheats in a normal skirmish, and with "Allow
 * cheats" on, its commands change the match, the HUD, and what the map shows. Exports and imports
 * the game variables, also on the game over screen.
 */
export async function runConsole({ session, outDir, result }) {
  const { page } = session;
  const check = (what, ok, detail = '') => {
    if (!ok) addFinding(result, 'P0', '@web-frontend', 'CONSOLE', `Not so: ${what} ${detail}`);
  };
  const shot = async (name) => {
    const file = path.join(outDir, `console_${name}.png`);
    saveScreenshot(await page.screenshot({ type: 'png' }), file);
    result.screenshots.push(file);
  };
  const status = () => page.evaluate(() => window.__RTS__.getStatus());
  const isOpen = () => page.locator('#game-console').isVisible();
  /** Types a command, and returns the reply. */
  const type = async (command) => {
    const entries = page.locator('.game-console-log > div');
    const before = await entries.count();
    await page.keyboard.type(command);
    await page.keyboard.press('Enter');
    await page.waitForFunction(
      (n) => document.querySelectorAll('.game-console-log > div').length >= n,
      before + 2,
      { timeout: 20000 }
    );
    return entries.last().textContent();
  };
  const start = async (allowCheats) => {
    await page.selectOption('#sk-preset', '1v1');
    await page.setChecked('#sk-allow-cheats', allowCheats);
    await page.click('#sk-launch');
    await page.waitForFunction(
      () =>
        document.querySelector('#match-loading.hidden') &&
        !document.querySelector('.modal-backdrop:not(.hidden)') &&
        window.__RTS__.getStatus().mapWidth === 192,
      null,
      { timeout: 60000 }
    );
  };

  await page.keyboard.press('/');
  check('"/" does nothing in the lobby', !(await isOpen()));
  await shot('lobby');
  await start(false);
  await page.keyboard.press('/');
  check('"/" opens the console', await isOpen());
  check('help works without cheats', (await type('help')).includes('credits <amount>'));
  await shot('help');
  const creditsBefore = (await status()).credits;
  check('cheats are refused', (await type('credits 9000')).startsWith('Cheats are off'));
  check('refused cheats do nothing', (await status()).credits < creditsBefore + 500);
  const zoom = (await status()).cameraTargetX;
  await page.keyboard.type('dddd');
  check('typing does not move the camera', (await status()).cameraTargetX === zoom);
  await page.keyboard.press('Escape');
  check('Escape closes the console', !(await isOpen()));

  await page.evaluate(() => window.__RTS__.openLobby('skirmish'));
  await start(true);
  await page.evaluate(() => window.__RTS__.setPaused(true));
  await page.keyboard.press('/');
  await type('credits 2000');
  check('credits change at once, even while paused', (await status()).credits === 2000);
  await shot('before-fow');
  const fogOf = () =>
    page.evaluate(() => window.__RTS__.getFowCounts());
  const count = async () => (await fogOf()).join(' ');
  const normal = await count();
  await type('fow explored');
  check('fow explored leaves nothing unexplored', (await fogOf())[0] === 0, await count());
  await type('fow visible');
  check('fow visible shows everything', (await fogOf()).slice(0, 2).every((n) => n === 0), await count());
  await page.waitForTimeout(500);
  await shot('fow-visible');
  await type('fow normal');
  check('fow normal ends it', (await fogOf())[1] > 0 && (await fogOf())[0] === 0, `${normal} -> ${await count()}`);

  check('list shows the variables', (await type('list units.tank')).split('\n').length === 8);
  check('get shows one', (await type('get units.tank.speed')).startsWith('units.tank.speed = '));
  check('bad names get suggestions', (await type('set tank.speed 8')).includes('units.tank.speed'));
  await type('set artillery.cost 1234');
  await type('set buildings.barracks.cost 77');
  await page.waitForFunction(() => document.querySelector('#btn-artillery-label').textContent.includes('$1234'));
  await shot('set');
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.querySelector('#hud-cmd-bar').textContent.includes('Barracks $77'));
  check('the HUD shows the new prices', true);

  const exportTo = async () => {
    await page.keyboard.press('/');
    const [download] = await Promise.all([page.waitForEvent('download'), type('export')]);
    return { name: download.suggestedFilename(), text: fs.readFileSync(await download.path(), 'utf8') };
  };
  const exported = await exportTo();
  check('export names the file', exported.name === 'game_vars.toml', exported.name);
  check('export has the change and the comments', /cost = 77\b/.test(exported.text) && exported.text.includes('# '));

  const file = { name: 'mine.toml', mimeType: 'application/toml', buffer: Buffer.from('[economy]\nunit_cap = 33\n') };
  const [chooser] = await Promise.all([
    page.waitForEvent('filechooser'),
    page.keyboard.type('import').then(() => page.keyboard.press('Enter')),
  ]);
  await chooser.setFiles(file);
  await page.waitForFunction(() => document.querySelector('.game-console-log').textContent.includes('Changed 1 variable.'));
  await page.waitForFunction(() => document.querySelector('#hud-cap').textContent.endsWith('/ 33'));
  check('import changes the match', true);
  check('the game takes no keys while typing', (await status()).isPaused);

  await page.keyboard.press('Escape');
  await page.evaluate(() => window.__RTS__.showGameOver(1));
  await page.waitForFunction(() => !document.querySelector('#victory-overlay').classList.contains('hidden'));
  const late = await exportTo();
  check('export works on the game over screen', /unit_cap = 33\b/.test(late.text));
  await shot('game-over');
  await page.click('#btn-rematch');
  await page.waitForFunction(
    () => document.querySelector('#match-loading.hidden') && window.__RTS__.getStatus().tick < 100,
    null,
    { timeout: 60000 }
  );
  await page.keyboard.press('/');
  check('a rematch allows cheats, with the default variables', (await type('get economy.unit_cap')) === 'economy.unit_cap = 120');
}
