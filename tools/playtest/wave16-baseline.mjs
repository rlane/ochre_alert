#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import {
  createInstrumentedPage,
  launchPlaytestBrowser,
  startVitePreview,
} from './lib/browser.mjs';
import {
  UnitKind,
  checkEnvironment,
  createSliceResult,
  realClickScreen,
  stepAndRender,
} from './lib/checks.mjs';
import { saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/wave16_baseline';

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
  }
  fs.mkdirSync(outDir, { recursive: true });

  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();
  const vp = { width: 1280, height: 720 };
  const res = createSliceResult('wave16_baseline', vp);

  try {
    const sess = await createInstrumentedPage(browser, preview.url, vp);
    try {
      await checkEnvironment(sess, preview.headers, res);

      // 1 & 2. Initial 1v1 start position 3-way 45° road convergence (close-up + tactical) + Engineer selection ring on road!
      await sess.page.evaluate(async () => {
        await window.__RTS__.startSkirmish(1337, 2, 2);
        await window.__RTS__.setPaused(true);
      });
      await sess.waitFrames(4);
      const eng = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits()))[0];
      if (eng) {
        // Tactical view h=16 centered on start convergence, with Engineer selected on the road
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(16, x + 2.0, z - 2.0), eng);
        await sess.waitFrames(3);
        const visEng = await sess.page.evaluate((eid) => {
          return window.__RTS__.getVisibleEntitiesSample(64).units.find((u) => u.entityId === eid) ?? null;
        }, eng.entityId);
        if (visEng) {
          await realClickScreen(sess, visEng.sx, visEng.sy, 'left');
          await sess.waitFrames(2);
        }
        const tacShot = path.join(outDir, 'base_start_junction_tactical.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), tacShot);
        res.screenshots.push(tacShot);

        // Ultra-close-up h=7.5 centered right on the 3-way 45° road convergence!
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(7.5, x + 2.5, z - 2.0), eng);
        await sess.waitFrames(3);
        const closeShot = path.join(outDir, 'base_start_junction_closeup.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), closeShot);
        res.screenshots.push(closeShot);
      }

      // 3. Helicopter baseline: yellow rocket pods + ammo bar above + non-uniform bar borders!
      await sess.page.evaluate(async () => {
        await window.__RTS__.loadScenario('heli_reload_micro');
        await window.__RTS__.setPaused(true);
      });
      await sess.waitFrames(4);
      await stepAndRender(sess, 12, res);
      const helis = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter(
        (u) => u.kind === UnitKind.Helicopter
      );
      if (helis.length > 0) {
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(10, x + 2, z), helis[0]);
        await sess.waitFrames(3);
        const heliShot = path.join(outDir, 'base_heli_bars_and_pods.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), heliShot);
        res.screenshots.push(heliShot);
      }

      // 4. Green selection ring on road + Barracks/Factory bar borders (`combat_ui_stress`)
      await sess.page.evaluate(async () => {
        await window.__RTS__.loadScenario('combat_ui_stress');
        await window.__RTS__.setPaused(true);
      });
      await sess.waitFrames(4);
      await stepAndRender(sess, 15, res);
      const tanks = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter(
        (u) => u.kind === UnitKind.Tank
      );
      if (tanks.length > 0) {
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(10, x, z), tanks[0]);
        await sess.waitFrames(3);
        const visT = await sess.page.evaluate((eid) => {
          return window.__RTS__.getVisibleEntitiesSample(64).units.find((u) => u.entityId === eid) ?? null;
        }, tanks[0].entityId);
        if (visT) {
          await realClickScreen(sess, visT.sx, visT.sy, 'left');
          await sess.waitFrames(2);
        }
        const ringShot = path.join(outDir, 'base_selection_ring_on_road.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), ringShot);
        res.screenshots.push(ringShot);
      }

      // 5. Unit walking over crater + world-space health bar borders (`forest_garrison_ambush`)
      await sess.page.evaluate(async () => {
        await window.__RTS__.loadScenario('forest_garrison_ambush');
        await window.__RTS__.setPaused(true);
        window.__RTS__.setZoom(10.5, 114, 134);
      });
      await sess.waitFrames(4);
      await stepAndRender(sess, 110, res);
      const craterShot = path.join(outDir, 'base_unit_over_crater_and_bars.png');
      saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), craterShot);
      res.screenshots.push(craterShot);
    } finally {
      await sess.close();
    }
  } finally {
    await browser.close();
    await preview.stop();
  }

  console.log(`Captured ${res.screenshots.length} baseline PNGs -> ${outDir}`);
  for (const s of res.screenshots) console.log(`  - ${s}`);
  process.exit(0);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
