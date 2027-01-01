#!/usr/bin/env node
/**
 * End-to-end Playwright verification for unified Save/Load (`OASV` v1)
 * and 30-second offline skirmish Rewind.
 *
 * Tests:
 * 1. Mode gating: `#btn-rewind` hidden in Benchmark, Scenario (`opening_build`), and Replay;
 *    visible only in offline Skirmish; disabled at tick 0 and right after `loadGame()`.
 * 2. Rich Save/Load UI & cross-biome/cross-seed `loadGame()` parity:
 *    - 10 queued units on an unselected Barracks, custom rally point, control groups 1 (units)
 *      & 2 (building), artillery + smoke flares, ping + freehand drawing, bot thought DOM,
 *      custom camera pan/zoom.
 *    - Capture downsampled 160x90 canvas snapshot A, switch to a different seed & biome
 *      (`urban_desert`), mutate state, call `loadGame()`, capture snapshot B, verify mean
 *      per-channel RGB diff < 8, exact UI/DOM/sim restoration, and forward step of 100 ticks.
 * 3. Rewind UI & isolated timing:
 *    - Preserve custom camera position across rewind, cancel active tool mode (`ping`),
 *      verify `PAUSED` banner + toast, log pure `rewind30s()` latency separately from frames,
 *      multi-click `#btn-rewind` back to tick 0 (`00:00`), and verify disabled state.
 * 4. `#btn-victory-rewind` appears on victory overlay in skirmish and clears game-over.
 */

import assert from 'node:assert/strict';
import {
  createInstrumentedPage,
  launchPlaytestBrowser,
  startVitePreview,
} from './lib/browser.mjs';
import {
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
  stepAndRender,
} from './lib/checks.mjs';

async function captureThumb(page) {
  return page.evaluate(async () => {
    const canvas = document.querySelector('canvas');
    if (!canvas) throw new Error('canvas not found');
    const w = 160;
    const h = 90;
    const off = document.createElement('canvas');
    off.width = w;
    off.height = h;
    const ctx = off.getContext('2d');
    let rgb = new Array(w * h * 3).fill(0);
    // Retry briefly if rAF fires between WebGL buffer swap/clear and FrameLoop draw.
    for (let attempt = 0; attempt < 5; attempt++) {
      const dataUrl = await new Promise((resolve) =>
        requestAnimationFrame(() => resolve(canvas.toDataURL('image/png')))
      );
      const img = new Image();
      await new Promise((resolve, reject) => {
        img.onload = resolve;
        img.onerror = reject;
        img.src = dataUrl;
      });
      ctx.drawImage(img, 0, 0, w, h);
      const data = ctx.getImageData(0, 0, w, h).data;
      let nonZero = false;
      for (let i = 0, j = 0; i < data.length; i += 4, j += 3) {
        rgb[j] = data[i];
        rgb[j + 1] = data[i + 1];
        rgb[j + 2] = data[i + 2];
        if (data[i] | data[i + 1] | data[i + 2]) nonZero = true;
      }
      if (nonZero) break;
    }
    return rgb;
  });
}

function meanChannelDiff(a, b) {
  assert.equal(a.length, b.length, 'thumbnail buffers must have same length');
  let sum = 0;
  for (let i = 0; i < a.length; i++) sum += Math.abs(a[i] - b[i]);
  return sum / a.length;
}

async function main() {
  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();
  const vp = { width: 1280, height: 720 };
  const res = createSliceResult('rewind_save_verify', vp);

  try {
    const sess = await createInstrumentedPage(browser, preview.url, vp);
    const { page } = sess;
    try {
      await checkEnvironment(sess, preview.headers, res);

      // 1a. Benchmark hides rewind button
      await page.evaluate(async () => {
        await window.__RTS__.startBenchmark(42, 40);
        await window.__RTS__.setPaused(true);
      });
      await sess.waitFrames(4);
      assert.equal(
        await page.evaluate(() => window.__RTS__.getHudSummary().rewindHidden),
        true,
        'rewind button must be hidden in benchmark mode'
      );

      // 1b. Scenario hides rewind button
      const loadedScenario = await page.evaluate(async () => {
        const ok = await window.__RTS__.loadScenario('opening_build');
        await window.__RTS__.setPaused(true);
        return ok;
      });
      assert.equal(loadedScenario, true, 'opening_build scenario should load');
      await sess.waitFrames(4);
      assert.equal(
        await page.evaluate(() => window.__RTS__.getHudSummary().rewindHidden),
        true,
        'rewind button must be hidden in scenario mode'
      );

      // 1c. Replay hides rewind button
      await page.evaluate(async () => {
        await window.__RTS__.startLocalReplay();
      });
      await sess.waitFrames(4);
      assert.equal(
        await page.evaluate(() => window.__RTS__.getHudSummary().rewindHidden),
        true,
        'rewind button must be hidden in replay mode'
      );

      // 2. Skirmish (`farmland`, seed 101) shows rewind button, disabled at tick 0
      await page.evaluate(async () => {
        await window.__RTS__.startSkirmish(
          101,
          2,
          2,
          undefined,
          256,
          256,
          1,
          'farmland',
          true
        );
        await window.__RTS__.setPaused(true);
        if (window.__RTS__.getStatus().tick > 0) {
          await window.__RTS__.rewind30s();
        }
      });
      await sess.waitFrames(4);
      const startState = await page.evaluate(() => ({
        hud: window.__RTS__.getHudSummary(),
        isSkirmish: window.__RTS__.isSkirmish(),
        canRewind: window.__RTS__.canRewind(),
        tick: window.__RTS__.getStatus().tick,
      }));
      assert.equal(startState.isSkirmish, true);
      assert.equal(startState.hud.rewindHidden, false, 'rewind button must be visible in skirmish');
      assert.equal(startState.hud.rewindDisabled, true, 'rewind button must be disabled at tick 0');
      assert.equal(startState.canRewind, false);
      assert.equal(startState.tick, 0);

      // 3. Build rich UI + sim state on `farmland` seed 101, then saveGame()
      await page.evaluate(() => {
        window.__RTS__.selectOwnedUnits();
        window.__RTS__.bindControlGroup(1);
        window.__RTS__.setZoom(24, 96, 84);
      });
      // Advance long enough for economy & AI to build, and to generate rewind history.
      await stepAndRender(sess, 640);

      const setupInfo = await page.evaluate(async () => {
        const units = window.__RTS__.getOwnedUnits();
        const bldgs = window.__RTS__.getOwnedBuildings();
        const eng = units.find((u) => u.kind === 0) ?? units[0];
        const barracks = bldgs.find((b) => b.kind === 0);
        let placed = false;
        if (!barracks && eng) {
          const baseX = Math.round(eng.x);
          const baseZ = Math.round(eng.z);
          outer: for (let r = 3; r <= 12; r++) {
            for (let dx = -r; dx <= r; dx += 2) {
              for (let dz = -r; dz <= r; dz += 2) {
                if (Math.abs(dx) !== r && Math.abs(dz) !== r) continue;
                const gx = baseX + dx;
                const gz = baseZ + dz;
                if (await window.__RTS__.canPlaceBuilding(gx, gz, 0, 0)) {
                  window.__RTS__.issueBuildOrder(0, gx, gz);
                  placed = true;
                  break outer;
                }
              }
            }
          }
        }
        return {
          hasBarracks: Boolean(barracks),
          placed,
          engX: eng?.x ?? 96,
          engZ: eng?.z ?? 84,
        };
      });
      if (!setupInfo.hasBarracks) {
        await stepAndRender(sess, 260);
      }

      await page.evaluate(async () => {
        await window.__RTS__.runConsoleCommand('credits 5000');
      });
      const preSaveSetup = await page.evaluate(() => {
        const bldgs = window.__RTS__.getOwnedBuildings();
        const barracks = bldgs.find((b) => b.kind === 0);
        if (!barracks) {
          return { foundBarracks: false, bldgCount: bldgs.length };
        }
        const bid = barracks.entityId;
        const creditsBefore = window.__RTS__.getStatus().credits;
        // Issue artillery & smoke flares while credits are full, near the owned barracks (visible).
        const artOk = window.__RTS__.issueArtilleryCall(barracks.x + 5, barracks.z + 5);
        const smkOk = window.__RTS__.issueSmokeCall(barracks.x + 8, barracks.z + 2);
        // Select barracks and bind control group 2.
        window.__RTS__.selectBuilding(bid, false);
        window.__RTS__.bindControlGroup(2);
        // Queue 10 Infantry (kind = 1).
        for (let i = 0; i < 10; i++) window.__RTS__.queueUnit(bid, 1);
        // Set custom rally point.
        window.__RTS__.setBuildingRally(bid, barracks.x + 12, barracks.z + 8);
        // Unselect barracks by selecting units (so we test unselected building queue restore!).
        window.__RTS__.selectOwnedUnits();
        window.__RTS__.bindControlGroup(1);
        // Add ping, drawing, and bot thought.
        window.__RTS__.addPing(barracks.x + 6, barracks.z + 6, 'attack');
        window.__RTS__.addDrawing(
          [barracks.x, barracks.z, barracks.x + 8, barracks.z + 4, barracks.x + 12, barracks.z + 10],
          0x38bdf8
        );
        window.__RTS__.showBotThought({
          playerId: 1,
          teamId: 1,
          name: 'TestBot',
          text: 'Holding the ridge for save parity!',
          tick: window.__RTS__.getStatus().tick,
        });
        window.__RTS__.setZoom(24, barracks.x + 4, barracks.z + 4);
        return {
          foundBarracks: true,
          barracksId: bid,
          creditsBefore,
          artOk,
          smkOk,
          rallyX: barracks.x + 12,
          rallyZ: barracks.z + 8,
        };
      });
      console.log('preSaveSetup:', JSON.stringify(preSaveSetup));
      assert.equal(preSaveSetup.foundBarracks, true, 'barracks should be built before save');
      assert.equal(preSaveSetup.artOk, true, 'artillery call should succeed');
      assert.equal(preSaveSetup.smkOk, true, 'smoke call should succeed');
      // Step exactly 1 tick so flare FX events emitted on command execution aren't cleared by a later tick.
      await stepAndRender(sess, 1);
      await sess.waitFrames(6);

      const beforeSave = await page.evaluate(async () => {
        const status = window.__RTS__.getStatus();
        const hud = window.__RTS__.getHudSummary();
        const terrainHash = window.__RTS__.getTerrainHash();
        const ui = window.__RTS__.exportUiState();
        const queues = window.__RTS__.getBuildingQueues();
        const rallies = window.__RTS__.getBuildingRallyPoints();
        const flareCount = window.__RTS__.getFlareCount();
        const pingCount = window.__RTS__.getActivePingCount();
        const drawingCount = window.__RTS__.getDrawingCount();
        const thoughtTexts = window.__RTS__.getBotThoughtTexts();
        const t0 = performance.now();
        const bytes = await window.__RTS__.saveGame();
        const saveMs = performance.now() - t0;
        return {
          status,
          hud,
          terrainHash,
          ui,
          queues,
          rallies,
          flareCount,
          pingCount,
          drawingCount,
          thoughtTexts,
          bytes,
          saveMs,
        };
      });
      assert.ok(beforeSave.bytes && beforeSave.bytes.length > 0, 'saveGame must return bytes');
      assert.ok(beforeSave.bytes.length < 1_000_000, `saveGame blob too large: ${beforeSave.bytes.length}`);
      assert.ok(beforeSave.status.tick >= 640, 'tick should have advanced');
      assert.ok(beforeSave.pingCount >= 1, 'ping should be active before save');
      assert.ok(beforeSave.drawingCount >= 1, 'drawing should be active before save');
      assert.equal(beforeSave.flareCount, 2, `both artillery and smoke flares should be active before save, got ${beforeSave.flareCount}`);
      assert.ok(
        beforeSave.thoughtTexts.some((t) => t.includes('Holding the ridge')),
        `bot thought DOM should be visible before save, got: ${JSON.stringify(beforeSave.thoughtTexts)}`
      );
      if (preSaveSetup.foundBarracks) {
        const q = beforeSave.queues.find((e) => e.buildingId === preSaveSetup.barracksId);
        assert.ok(q && q.items.length === 10, `expected 10 queued units on barracks before save, got ${q?.items.length ?? 0}`);
        const r = beforeSave.rallies.find((e) => e.buildingId === preSaveSetup.barracksId);
        assert.ok(r, 'custom rally should exist before save');
      } else {
        console.log('NOTE: Barracks not finished before save; skipping barracks-specific assertions');
      }
      console.log(
        `WASM saveGame: ${beforeSave.bytes.length} bytes in ${beforeSave.saveMs.toFixed(1)}ms ` +
          `(barracks=${preSaveSetup.foundBarracks}, flares=${beforeSave.flareCount}, ` +
          `pings=${beforeSave.pingCount}, drawings=${beforeSave.drawingCount}, ` +
          `thoughts=${beforeSave.thoughtTexts.length})`
      );

      const thumbBefore = await captureThumb(page);

      // 4. Switch to a DIFFERENT seed & biome (`urban_desert`, seed 999), mutate state, then loadGame()
      await page.evaluate(async () => {
        await window.__RTS__.startSkirmish(
          999,
          2,
          2,
          undefined,
          256,
          256,
          1,
          'urban_desert',
          true
        );
        await window.__RTS__.setPaused(true);
        window.__RTS__.setZoom(45, 180, 170);
        window.__RTS__.bindControlGroup(2);
      });
      await stepAndRender(sess, 120);
      const otherHash = await page.evaluate(() => window.__RTS__.getTerrainHash());
      assert.notEqual(otherHash, beforeSave.terrainHash, 'different biome/seed must have different terrain hash');

      const loadedRes = await page.evaluate(async (bytes) => {
        const t0 = performance.now();
        const ok = await window.__RTS__.loadGame(bytes);
        return { ok, loadMs: performance.now() - t0 };
      }, beforeSave.bytes);
      assert.equal(loadedRes.ok, true, 'loadGame must succeed across biome/seed');
      console.log(`WASM loadGame (cross-biome incl. rebuildTerrain): ${loadedRes.loadMs.toFixed(1)}ms`);

      await sess.waitFrames(6);
      const afterLoad = await page.evaluate(() => ({
        status: window.__RTS__.getStatus(),
        terrainHash: window.__RTS__.getTerrainHash(),
        ui: window.__RTS__.exportUiState(),
        hud: window.__RTS__.getHudSummary(),
        queues: window.__RTS__.getBuildingQueues(),
        rallies: window.__RTS__.getBuildingRallyPoints(),
        flareCount: window.__RTS__.getFlareCount(),
        pingCount: window.__RTS__.getActivePingCount(),
        drawingCount: window.__RTS__.getDrawingCount(),
        thoughtTexts: window.__RTS__.getBotThoughtTexts(),
        canRewind: window.__RTS__.canRewind(),
      }));
      assert.equal(afterLoad.status.tick, beforeSave.status.tick, 'loaded tick must match');
      assert.equal(afterLoad.terrainHash, beforeSave.terrainHash, 'terrain hash must match original biome/seed');
      assert.ok(
        Math.abs(afterLoad.status.cameraTargetX - beforeSave.status.cameraTargetX) < 1,
        'camera X restored'
      );
      assert.ok(
        Math.abs(afterLoad.status.cameraTargetZ - beforeSave.status.cameraTargetZ) < 1,
        'camera Z restored'
      );
      assert.ok(
        Math.abs(afterLoad.status.frustumHalfH - beforeSave.status.frustumHalfH) < 0.5,
        'camera zoom restored'
      );
      assert.equal(afterLoad.canRewind, false, 'cannot rewind behind loaded save anchor');
      assert.equal(afterLoad.hud.credits, beforeSave.hud.credits, 'HUD credits text restored');
      assert.equal(afterLoad.hud.rewindDisabled, true, '#btn-rewind must be disabled right after loadGame');
      assert.deepEqual(afterLoad.ui.controlGroups, beforeSave.ui.controlGroups);
      assert.equal(afterLoad.queues.length, beforeSave.queues.length, 'building queues count restored');
      assert.deepEqual(
        afterLoad.queues.map((q) => ({ id: q.buildingId, items: q.items.map((i) => i.unitKind) })),
        beforeSave.queues.map((q) => ({ id: q.buildingId, items: q.items.map((i) => i.unitKind) })),
        'building queues restored'
      );
      assert.deepEqual(afterLoad.rallies, beforeSave.rallies, 'custom rallies restored');
      assert.equal(afterLoad.flareCount, beforeSave.flareCount, 'flare count restored');
      assert.equal(afterLoad.pingCount, beforeSave.pingCount, 'ping count restored');
      assert.equal(afterLoad.drawingCount, beforeSave.drawingCount, 'drawing count restored');
      assert.ok(
        afterLoad.thoughtTexts.some((t) => t.includes('Holding the ridge')),
        `bot thought DOM must be restored, got: ${JSON.stringify(afterLoad.thoughtTexts)}`
      );

      const thumbAfter = await captureThumb(page);
      const meanRgb = (arr) => {
        let r = 0, g = 0, b = 0;
        const px = arr.length / 3;
        for (let i = 0; i < arr.length; i += 3) {
          r += arr[i]; g += arr[i + 1]; b += arr[i + 2];
        }
        return [r / px, g / px, b / px].map((v) => Number(v.toFixed(1)));
      };
      const imgDiff = meanChannelDiff(thumbBefore, thumbAfter);
      console.log(
        `Canvas 160x90 mean per-channel diff after cross-biome loadGame: ${imgDiff.toFixed(2)} ` +
          `(before=${JSON.stringify(meanRgb(thumbBefore))}, after=${JSON.stringify(meanRgb(thumbAfter))})`
      );
      assert.ok(imgDiff < 3, `canvas visual parity diff too high: ${imgDiff.toFixed(2)}`);

      // Forward step 100 ticks cleanly after loadGame.
      await stepAndRender(sess, 100);
      const afterForward = await page.evaluate(() => window.__RTS__.getStatus().tick);
      assert.equal(afterForward, beforeSave.status.tick + 100, 'forward step of 100 ticks after loadGame');

      // Corrupt loadGame must return false cleanly and leave the active match intact (M8).
      const corruptRes = await page.evaluate(async () => {
        const tickBefore = window.__RTS__.getStatus().tick;
        const ok = await window.__RTS__.loadGame([0x4f, 0x41, 0x53, 0x56, 1, 0, 0, 0, 9, 9]);
        const tickAfter = window.__RTS__.getStatus().tick;
        return { ok, tickBefore, tickAfter };
      });
      assert.equal(corruptRes.ok, false, 'corrupt save bytes must fail cleanly');
      assert.equal(corruptRes.tickAfter, corruptRes.tickBefore, 'active match must stay intact on failed load');

      // Selected building stays selected across rewind (M1).
      const selRewindRes = await page.evaluate(async () => {
        const b = window.__RTS__.getOwnedBuildings().find((x) => x.kind === 0);
        if (!b) return { ok: false, skipped: true };
        window.__RTS__.selectBuilding(b.entityId, false);
        await window.__RTS__.stepTicks(620);
        const selBefore = window.__RTS__.getSelectedBuildingIds();
        await window.__RTS__.rewind30s();
        const selAfter = window.__RTS__.getSelectedBuildingIds();
        return { ok: true, id: b.entityId, selBefore, selAfter };
      });
      assert.equal(selRewindRes.ok, true, 'barracks should exist for M1 rewind selection test');
      assert.ok(selRewindRes.selBefore.includes(selRewindRes.id), 'barracks should be selected before rewind');
      assert.ok(selRewindRes.selAfter.includes(selRewindRes.id), 'barracks must stay selected after rewind (M1)');

      // 5. Fresh skirmish: isolated pure rewind30s() latency + camera/tool/toast + multi-click rewind
      await page.evaluate(async () => {
        await window.__RTS__.startSkirmish(202, 2, 2);
        await window.__RTS__.setPaused(true);
      });
      await stepAndRender(sess, 1250);
      await sess.waitFrames(3);
      await page.evaluate(() => {
        window.__RTS__.setZoom(28, 110, 102);
        window.__RTS__.setPingMode('attack');
      });
      const beforeRewind = await page.evaluate(() => ({
        tick: window.__RTS__.getStatus().tick,
        tool: window.__RTS__.getActiveToolMode(),
      }));
      assert.ok(beforeRewind.tick >= 1200);
      assert.equal(beforeRewind.tool, 'ping', 'ping tool mode should be active before rewind');

      const pureRewind = await page.evaluate(async () => {
        const t0 = performance.now();
        const ok = await window.__RTS__.rewind30s();
        const ms = performance.now() - t0;
        return { ok, ms };
      });
      assert.equal(pureRewind.ok, true, 'pure rewind30s() must succeed');
      console.log(`Pure WASM+bridge rewind30s() (excl. rendering): ${pureRewind.ms.toFixed(1)}ms`);
      assert.ok(pureRewind.ms < 250, `pure rewind30s() too slow: ${pureRewind.ms.toFixed(1)}ms`);

      await sess.waitFrames(6);
      const afterFirst = await page.evaluate(() => ({
        status: window.__RTS__.getStatus(),
        paused: window.__RTS__.isPaused(),
        tool: window.__RTS__.getActiveToolMode(),
        hud: window.__RTS__.getHudSummary(),
      }));
      assert.equal(afterFirst.paused, true, 'rewind must auto-pause');
      assert.equal(afterFirst.status.tick, beforeRewind.tick - 600, 'first rewind steps back 600 ticks');
      assert.ok(Math.abs(afterFirst.status.cameraTargetX - 110) < 1, 'camera X preserved on rewind');
      assert.ok(Math.abs(afterFirst.status.cameraTargetZ - 102) < 1, 'camera Z preserved on rewind');
      assert.equal(afterFirst.tool, 'none', 'active tool mode cancelled on rewind');
      assert.equal(afterFirst.hud.pausedBannerVisible, true, 'PAUSED banner visible after rewind');
      assert.ok(
        afterFirst.hud.toastText.includes('Rewound'),
        `rewind toast should be shown, got: ${JSON.stringify(afterFirst.hud.toastText)}`
      );

      const btnRewindStart = Date.now();
      await page.click('#btn-rewind');
      await sess.waitFrames(6);
      const afterSecond = await page.evaluate(() => window.__RTS__.getStatus().tick);
      console.log(`#btn-rewind (incl. 6 frames): ${Date.now() - btnRewindStart}ms`);
      assert.equal(afterSecond, beforeRewind.tick - 1200, 'second rewind steps back another 600 ticks');

      await page.click('#btn-rewind');
      await sess.waitFrames(6);
      const afterThird = await page.evaluate(() => ({
        tick: window.__RTS__.getStatus().tick,
        canRewind: window.__RTS__.canRewind(),
        hud: window.__RTS__.getHudSummary(),
      }));
      assert.equal(afterThird.tick, 0, 'third rewind clamps to tick 0');
      assert.equal(afterThird.canRewind, false);
      assert.equal(afterThird.hud.rewindDisabled, true);

      // Unpaused rewind + concurrent P keypress must stay paused without UI/sim desync (M2).
      await stepAndRender(sess, 100);
      await page.evaluate(async () => {
        await window.__RTS__.setPaused(false);
        const rewindPromise = window.__RTS__.rewind30s();
        document.body.dispatchEvent(
          new KeyboardEvent('keydown', { key: 'p', code: 'KeyP', bubbles: true })
        );
        await rewindPromise;
      });
      await sess.waitFrames(4);
      const afterRace = await page.evaluate(() => ({
        paused: window.__RTS__.isPaused(),
        hud: window.__RTS__.getHudSummary(),
        tickA: window.__RTS__.getStatus().tick,
      }));
      await page.waitForTimeout(250);
      const tickB = await page.evaluate(() => window.__RTS__.getStatus().tick);
      assert.equal(afterRace.paused, true, 'concurrent P during rewind must stay paused (M2)');
      assert.equal(afterRace.hud.pausedBannerVisible, true, 'PAUSED banner must match sim');
      assert.equal(tickB, afterRace.tickA, 'sim must remain paused (no drift)');

      // Live unpaused worker concurrency: let real-time ticks stream, then fire concurrent P + rapid double-click rewind.
      await page.evaluate(async () => {
        await window.__RTS__.setPaused(false);
      });
      await page.waitForTimeout(400);
      // The rewind to tick 0 above disabled the button until a HUD frame sees the new ticks, which
      // can take over a second with software rendering. Clicking a disabled button does nothing.
      await page.waitForSelector('#btn-rewind:enabled');
      const tickBeforeLive = await page.evaluate(() => {
        const btn = document.querySelector('#btn-rewind');
        const tick = window.__RTS__.getStatus().tick;
        document.body.dispatchEvent(
          new KeyboardEvent('keydown', { key: 'p', code: 'KeyP', bubbles: true })
        );
        btn?.click();
        btn?.click();
        return tick;
      });
      await sess.waitFrames(6);
      const liveAfter = await page.evaluate(() => ({
        paused: window.__RTS__.isPaused(),
        hud: window.__RTS__.getHudSummary(),
        tickA: window.__RTS__.getStatus().tick,
      }));
      await page.waitForTimeout(250);
      const liveTickB = await page.evaluate(() => window.__RTS__.getStatus().tick);
      assert.equal(liveAfter.paused, true, 'live unpaused rewind + P must end paused');
      assert.equal(liveAfter.hud.pausedBannerVisible, true, 'PAUSED banner must show after live rewind');
      assert.ok(
        liveAfter.tickA < tickBeforeLive,
        `live rewind must go back: tick ${tickBeforeLive} -> ${liveAfter.tickA}`
      );
      assert.equal(liveTickB, liveAfter.tickA, 'live sim must stay paused after rewind');

      // 6. Victory overlay rewind button
      await stepAndRender(sess, 100);
      await page.evaluate(() => window.__RTS__.showGameOver(1));
      await sess.waitFrames(4);
      const vBtnHidden = await page.$eval('#btn-victory-rewind', (el) =>
        el.classList.contains('hidden')
      );
      assert.equal(vBtnHidden, false, 'victory rewind button must show in skirmish');
      await page.click('#btn-victory-rewind');
      await sess.waitFrames(6);
      const afterVictoryRewind = await page.evaluate(() => ({
        tick: window.__RTS__.getStatus().tick,
        paused: window.__RTS__.isPaused(),
        overlayHidden: document.querySelector('#victory-overlay')?.classList.contains('hidden'),
      }));
      assert.equal(afterVictoryRewind.tick, 0);
      assert.equal(afterVictoryRewind.paused, true);
      assert.equal(afterVictoryRewind.overlayHidden, true);

      checkRuntimeErrors(sess, res);
      assert.equal(res.findings.length, 0, `unexpected findings: ${JSON.stringify(res.findings)}`);
      console.log('PASS: rewind-save-verify completed cleanly');
    } finally {
      await sess.close();
    }
  } finally {
    await browser.close();
    await preview.stop();
  }
}

main().catch((err) => {
  console.error('FAIL:', err);
  process.exit(1);
});
