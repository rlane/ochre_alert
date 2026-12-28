// Slices for the replays of skirmishes that the client uploads.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createInstrumentedPage } from '../lib/browser.mjs';
import { addFinding } from '../lib/checks.mjs';
import { BuildingKind } from '../lib/generated/enums.mjs';
import { saveScreenshot } from '../lib/filmstrip.mjs';
import { startRtsServer } from '../lib/server.mjs';
import { setServerAddress } from './ui.mjs';

/**
 * Plays skirmishes with the mouse and keyboard, leaves one, loses one, and checks that a local
 * server accepts their replays, which it only does if its simulation goes exactly as the one in the
 * browser did. Then checks that nothing is sent if the player turned it off or cheated.
 */
export async function runSkirmishReplay({ session, outDir, result }) {
  await playAndUpload(session, outDir, result, 'threads');
}

/** The same with the simulation without threads. */
export async function runSkirmishReplayMainThread({ session: idle, browser, previewUrl, outDir, result }) {
  await idle.page.setViewportSize({ width: 16, height: 16 }); // Leave the processor to the page under test.
  const isolated = await createInstrumentedPage(browser, previewUrl, undefined, { isolated: false });
  try {
    await playAndUpload(isolated, outDir, result, 'main_thread');
  } finally {
    await isolated.close();
  }
}

async function playAndUpload(session, outDir, result, name) {
  const { page } = session;
  const check = (what, ok, detail = '') => {
    if (!ok) addFinding(result, 'P0', '@web-frontend', 'SKIRMISH_REPLAY', `Not so: ${what} ${detail}`);
  };
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'oa-skirmish-'));
  const saved = () => {
    const files = fs.existsSync(path.join(dir, 'skirmish')) ? fs.readdirSync(path.join(dir, 'skirmish')) : [];
    return files.filter((f) => f.endsWith('.oareplay')).length;
  };
  const outcomes = [];
  page.on('console', (msg) => {
    if (msg.text().startsWith('Skirmish replay ')) outcomes.push(msg.text());
  });
  const outcome = async (n) => {
    for (let i = 0; i < 600 && outcomes.length < n; i++) await page.waitForTimeout(100);
    return outcomes[n - 1] ?? 'no answer';
  };
  const gameServer = await startRtsServer(['--replay-dir', dir]);
  const status = () => page.evaluate(() => window.__RTS__.getStatus());
  const step = (ticks) => page.evaluate((n) => window.__RTS__.stepTicks(n), ticks);

  const start = async ({ cheats = false } = {}) => {
    await page.click('button[data-tab="skirmish"]');
    await page.selectOption('#sk-preset', '1v1');
    await page.setChecked('#sk-allow-cheats', cheats);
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
  const leave = async () => {
    await page.evaluate(() => window.__RTS__.openLobby());
    await page.click('#lobby-leave-match');
    await page.click('#lobby-leave-match');
    await page.waitForFunction(() => window.__RTS__.isStartupLobbyOpen(), null, { timeout: 60000 });
  };
  /** Has the Engineer, which is selected at the start, build next to it. */
  const buildBarracks = async () => {
    const isPlaced = await page.evaluate(async (kind) => {
      const rts = window.__RTS__;
      rts.selectOwnedUnits();
      const { x, z } = rts.getOwnedUnits()[0];
      for (let i = 0; i < 40; i++) {
        const [gx, gz] = [x + Math.cos(i) * (5 + i / 4), z + Math.sin(i) * (5 + i / 4)].map(Math.round);
        if (await rts.canPlaceBuilding(gx, gz, kind)) {
          rts.issueBuildOrder(kind, gx, gz);
          return true;
        }
      }
      return false;
    }, BuildingKind.Barracks);
    check('there is room for a Barracks', isPlaced);
  };
  /** Builds a Barracks and Infantry, and orders everybody about while the match runs. */
  const play = async () => {
    await buildBarracks();
    await step(700);
    for (let i = 0; i < 12; i++) {
      await page.evaluate(() => {
        const barracks = window.__RTS__.getOwnedBuildings()[0];
        const at = barracks && window.__RTS__.projectWorldToScreen(barracks.x, 1, barracks.z);
        return at && { x: at.x, y: at.y };
      }).then((at) => at && page.mouse.click(at.x, at.y));
      const infantry = page.locator('.hud-selection button', { hasText: /Infantry/i }).first();
      if (await infantry.isVisible()) await infantry.click();
      await step(60);
      // Selects with a box, by control group, and one by one, while ticks go by.
      await page.mouse.move(250, 120);
      await page.mouse.down();
      await page.mouse.move(1000, 520, { steps: 4 });
      await page.mouse.up();
      await page.keyboard.press(i % 3 === 0 ? 'Control+1' : '1');
      await page.mouse.click(300 + ((i * 97) % 600), 150 + ((i * 61) % 350), { button: 'right' });
      if (i % 4 === 3) await page.keyboard.press('KeyF');
      await page.waitForTimeout(300);
    }
  };

  try {
    await setServerAddress(page, gameServer);
    await page.click('button[data-tab="skirmish"]');
    check('sharing is on at first', await page.isChecked('#sk-share-replays'));
    const file = path.join(outDir, `skirmish_replay_${name}.png`);
    saveScreenshot(await page.screenshot({ type: 'png' }), file);
    result.screenshots.push(file);

    await start();
    const wantsThreads = name === 'threads';
    check('it is the right simulation', (await status()).parallelEnabled === wantsThreads);
    await play();
    const { tick, ownedUnitCount } = await status();
    check('the player has units', ownedUnitCount > 2, `(${ownedUnitCount})`);
    await leave();
    check(`the match left at tick ${tick} is saved`, (await outcome(1)) === 'Skirmish replay saved', outcomes[0]);

    await start();
    await play();
    for (let i = 0; i < 60 && !(await page.locator('.game-over, #game-over').first().isVisible()); i++) {
      await step(600);
      await page.waitForTimeout(100);
      if (outcomes.length > 1) break;
    }
    check('the lost match is saved', (await outcome(2)) === 'Skirmish replay saved', outcomes[1]);
    check('there are 2 replays', saved() === 2, `(${saved()})`);
    await leave();

    await start({ cheats: true });
    await buildBarracks();
    await step(1500);
    await leave();
    await page.uncheck('#sk-share-replays');
    await start();
    await buildBarracks();
    await step(1500);
    await leave();
    await page.waitForTimeout(3000);
    check('nothing else is sent', outcomes.length === 2, outcomes.slice(2).join());
    check('there are still 2 replays', saved() === 2, `(${saved()})`);
    await page.click('button[data-tab="skirmish"]');
    await page.check('#sk-share-replays');
    result.notes = [...(result.notes ?? []), ...outcomes];
  } finally {
    await gameServer.stop();
    fs.writeFileSync(path.join(outDir, `skirmish_replay_${name}_server.log`), gameServer.logs.join(''));
    const kept = path.join(outDir, `skirmish_replay_${name}`);
    fs.rmSync(kept, { recursive: true, force: true });
    fs.cpSync(dir, kept, { recursive: true });
    fs.rmSync(dir, { recursive: true, force: true });
  }
}
