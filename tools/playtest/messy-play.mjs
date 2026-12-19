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
  UnitFlags,
  BuildingKind,
  addFinding,
  auditHudLayout,
  auditPathingSample,
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
  getPathingTelemetry,
  getSelectedSummary,
  projectWorld,
  realClickScreen,
  realDragBox,
  resetMotionMetrics,
  setPaused,
  stepAndRender,
} from './lib/checks.mjs';
import { renderFilmstrip, saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/v2_messy';

/**
 * Upgrade #4:
 * Part A — Goal-Driven 90–120s 1v1 Offline Skirmish from tick 0 using ONLY real
 *          Playwright mouse & keyboard inputs (NO selectOwnedUnits/issueBuildOrder cheats!).
 * Part B — Messy Human Input Fuzzing Pass (±6-10px jittered clicks on moving units,
 *          mixed-unit box select across river+forest, rapid move/cancel spam,
 *          [B] build ghost + Esc cancel + building click-select, simultaneous pan + zoom).
 */
export async function runMessyAndSkirmishSession({ outDir = DEFAULT_OUT_DIR } = {}) {
  fs.mkdirSync(outDir, { recursive: true });
  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();

  const results = [];
  const vp = { width: 1280, height: 720 };

  try {
    // =========================================================================
    // PART A: Goal-Driven 1v1 Offline Skirmish from Tick 0 (Pure Real Inputs!)
    // =========================================================================
    const resA = createSliceResult('skirmish_1v1_real_input_session', vp);
    const sessA = await createInstrumentedPage(browser, preview.url, vp);
    try {
      await checkEnvironment(sessA, preview.headers, resA);
      await setPaused(sessA, true);
      await sessA.page.evaluate(() => window.__RTS__.jumpHome());
      await sessA.waitFrames(3);

      const frames = [];
      const snap = async (label, sub) => {
        const buf = await sessA.page.screenshot({ type: 'png' });
        frames.push({ label, subtitle: sub, buffer: buf });
        return buf;
      };

      const st0 = await sessA.page.evaluate(() => window.__RTS__.getStatus());
      await snap('t=0s (Skirmish Start)', `$${Math.round(st0.credits)} u:${st0.ownedUnitCount}`);

      // 1. Real box-select starting Engineer (center of screen)
      await realDragBox(sessA, 580, 300, 700, 420, 'left');
      let sel = await getSelectedSummary(sessA.page);
      if ((sel?.unitCount ?? 0) === 0) {
        await sessA.page.keyboard.press('KeyE');
        await sessA.waitFrames(2);
        sel = await getSelectedSummary(sessA.page);
      }

      // 2. Press [B] -> real click open ground to build Barracks
      await sessA.page.keyboard.press('KeyB');
      await sessA.waitFrames(2);
      const eng0 = (await sessA.page.evaluate(() => window.__RTS__.getOwnedUnits()))[0];
      let barracksStarted = false;
      for (const [dx, dz] of [
        [6, 0],
        [0, 6],
        [-6, 0],
        [0, -6],
        [7, 5],
        [-7, -5],
      ]) {
        const pt = await projectWorld(sessA.page, eng0.x + dx, 0.2, eng0.z + dz);
        if (!pt || !pt.visible || pt.x < 80 || pt.x > 1200 || pt.y < 90 || pt.y > 540) continue;
        await sessA.page.mouse.move(pt.x, pt.y);
        await sessA.waitFrames(2);
        await sessA.page.mouse.click(pt.x, pt.y, { button: 'left' });
        await stepAndRender(sessA, 60, resA);
        const bldgs = await sessA.page.evaluate(() => window.__RTS__.getOwnedBuildings());
        if (bldgs.length > 0) {
          barracksStarted = true;
          break;
        }
        await sessA.page.keyboard.press('KeyB');
        await sessA.waitFrames(1);
      }

      if (!barracksStarted) {
        addFinding(
          resA,
          'P0',
          '@web-frontend',
          'SKIRMISH_REAL_BUILD_BARRACKS_FAILED',
          'Pure real-input [B]+LMB failed to start Barracks in 1v1 skirmish'
        );
      }

      // Step 540 ticks (27s) so Barracks finishes construction cleanly!
      await stepAndRender(sessA, 540, resA);
      const bldgsAfterBar = await sessA.page.evaluate(() => window.__RTS__.getOwnedBuildings());
      const bar = bldgsAfterBar.find((b) => b.kind === BuildingKind.Barracks);
      await snap(
        't=30s (Barracks Ready)',
        `bldgs:${bldgsAfterBar.length} prog:${(bar?.buildProgress ?? 0).toFixed(2)}`
      );

      // 3. Real click Barracks -> click HUD "+ Infantry" button 4 times!
      let queuedInfClicks = 0;
      if (bar) {
        const bPt = await projectWorld(sessA.page, bar.x, 1.0, bar.z);
        if (bPt && bPt.visible) {
          await realClickScreen(sessA, bPt.x, bPt.y, 'left');
          const infBtn = sessA.page.locator('.hud-selection button', { hasText: /Infantry/i }).first();
          if ((await infBtn.count()) > 0) {
            for (let q = 0; q < 4; q++) {
              await infBtn.click();
              queuedInfClicks++;
              await sessA.waitFrames(1);
            }
          }
        }
      }

      // Step 400 ticks (20s) for Infantry to train and credits to accumulate
      await stepAndRender(sessA, 400, resA);
      const unitsMid = await sessA.page.evaluate(() => window.__RTS__.getOwnedUnits());
      const infCountMid = unitsMid.filter((u) => u.kind === UnitKind.Infantry).length;
      await snap('t=50s (Infantry Produced)', `owned:${unitsMid.length} inf:${infCountMid}`);

      if (queuedInfClicks > 0 && infCountMid < 2) {
        addFinding(
          resA,
          'P1',
          '@web-frontend',
          'SKIRMISH_INFANTRY_TRAIN_LOW',
          `Clicked +Infantry ${queuedInfClicks}x at Barracks but only ${infCountMid} Infantry spawned after 20s`
        );
      }

      // 4. Real drag box-select trained army -> right-click push toward center + press [F] Fortify on arrival!
      await realDragBox(sessA, 220, 120, 1080, 560, 'left');
      await realClickScreen(sessA, 920, 220, 'right');
      await resetMotionMetrics(sessA);
      await stepAndRender(sessA, 160, resA); // +8s march
      await sessA.page.keyboard.press('KeyF'); // Fortify Infantry!
      await stepAndRender(sessA, 120, resA); // +6s dig-in & skirmish

      const telEnd = await getPathingTelemetry(sessA.page);
      const unitsEnd = await sessA.page.evaluate(() => window.__RTS__.getOwnedUnits());
      const fortifiedCount = unitsEnd.filter(
        (u) => (u.flags & (UnitFlags.Fortifying | UnitFlags.Fortified)) !== 0
      ).length;
      await snap(
        't=65s (Advance & Fortify)',
        `u:${unitsEnd.length} fort:${fortifiedCount} fp:${telEnd?.footprintTerrainViolations ?? 0}/${telEnd?.footprintBuildingViolations ?? 0}`
      );

      auditPathingSample(telEnd, 'skirmish_1v1_real_input', resA, {
        maxFootprintTerrainP0: 0,
        maxFootprintBuildingP0: 0,
        checkMotionMetrics: true,
      });

      const hudA = await auditHudLayout(sessA, 'skirmish_1v1_real_input', resA);
      checkRuntimeErrors(sessA, resA);

      const stripA = path.join(outDir, 'filmstrip_skirmish_1v1_real_input.png');
      await renderFilmstrip(browser, frames, stripA, {
        title: 'UPGRADE #4A: Goal-Driven 1v1 Skirmish (100% Real Mouse/Keyboard Inputs)',
        columns: 2,
      });
      resA.filmstrips.push(stripA);
      resA.metrics = {
        ...resA.metrics,
        barracksStarted,
        queuedInfClicks,
        infCountMid,
        fortifiedCount,
        telEnd,
        hudA,
      };
    } finally {
      await sessA.close();
    }
    results.push(resA);

    // =========================================================================
    // PART B: Messy Human Input Fuzzing Pass
    // =========================================================================
    const resB = createSliceResult('messy_human_input_fuzz', vp);
    const sessB = await createInstrumentedPage(browser, preview.url, vp);
    try {
      await checkEnvironment(sessB, preview.headers, resB);
      await sessB.page.evaluate(async () => {
        await window.__RTS__.loadScenario('combat_ui_stress');
        await window.__RTS__.setPaused(true);
      });
      await sessB.waitFrames(4);

      const units0 = await sessB.page.evaluate(() => window.__RTS__.getOwnedUnits());
      const cx = units0.reduce((a, u) => a + u.x, 0) / Math.max(1, units0.length);
      const cz = units0.reduce((a, u) => a + u.z, 0) / Math.max(1, units0.length);
      await sessB.page.evaluate(({ x, z }) => window.__RTS__.setZoom(24, x, z), { x: cx, z: cz });
      await sessB.waitFrames(3);

      // 1. Mixed-unit box-select (Tanks + Infantry + Helis + Engineers) -> order across terrain
      await realDragBox(sessB, 180, 100, 1120, 560, 'left');
      const mixedSel = await getSelectedSummary(sessB.page);

      // 2. Rapid move / stop / attack-move / cancel spam!
      await realClickScreen(sessB, 840, 320, 'right');
      await stepAndRender(sessB, 6, resB);
      await sessB.page.keyboard.press('KeyX'); // Stop
      await realClickScreen(sessB, 460, 290, 'right');
      await stepAndRender(sessB, 6, resB);
      await sessB.page.keyboard.down('Shift');
      await sessB.page.keyboard.press('KeyA');
      await sessB.page.keyboard.up('Shift');
      await sessB.page.keyboard.press('Escape'); // Cancel armed attack-move
      await realClickScreen(sessB, 780, 360, 'right');
      await stepAndRender(sessB, 10, resB);

      // 3. ±6–10 px jittered clicks on moving units!
      const sampleUnits = await sessB.page.evaluate(() => {
        const s = window.__RTS__.getVisibleEntitiesSample?.(128);
        return (s?.units ?? []).filter((u) => u.owner === 0).slice(0, 8);
      });
      let jitterAttempts = 0;
      let jitterHits = 0;
      const offsets = [
        [7, -6],
        [-8, 6],
        [6, 8],
        [-7, -7],
        [9, 4],
        [-6, 9],
        [8, -5],
        [-9, -4],
      ];
      for (let i = 0; i < sampleUnits.length; i++) {
        const u = sampleUnits[i];
        const [ox, oy] = offsets[i % offsets.length];
        const px = u.sx + ox;
        const py = u.sy + oy;
        if (px < 40 || px > 1240 || py < 80 || py > 560) continue;
        jitterAttempts++;
        await realClickScreen(sessB, px, py, 'left');
        const s = await getSelectedSummary(sessB.page);
        if ((s?.unitCount ?? 0) >= 1) jitterHits++;
        await stepAndRender(sessB, 2, resB); // units keep moving between clicks!
      }
      const jitterHitRate = jitterAttempts > 0 ? jitterHits / jitterAttempts : 1;
      if (jitterAttempts >= 4 && jitterHitRate < 0.75) {
        addFinding(
          resB,
          'P1',
          '@web-frontend',
          'JITTER_CLICK_PICK_RATE_LOW',
          `±6-10px jittered click-pick hit rate on moving units was ${(jitterHitRate * 100).toFixed(0)}% (${jitterHits}/${jitterAttempts}, expected >= 75%)`
        );
      }

      // 4. [E] select Engineer -> [B] build ghost -> Esc cancel -> click-select Barracks
      await sessB.page.keyboard.press('KeyE');
      await sessB.waitFrames(2);
      await sessB.page.keyboard.press('KeyB');
      await sessB.waitFrames(2);
      await sessB.page.mouse.move(640, 360);
      await sessB.waitFrames(2);
      await sessB.page.keyboard.press('Escape'); // Cancel build ghost!
      await sessB.waitFrames(2);

      const bldgs = await sessB.page.evaluate(() => window.__RTS__.getOwnedBuildings());
      const bar = bldgs.find((b) => b.kind === BuildingKind.Barracks) ?? bldgs[0];
      let bldgPickedAfterCancel = false;
      if (bar) {
        const bp = await projectWorld(sessB.page, bar.x, 1.0, bar.z);
        if (bp && bp.visible) {
          await realClickScreen(sessB, bp.x, bp.y, 'left');
          const sb = await getSelectedSummary(sessB.page);
          bldgPickedAfterCancel = sb?.buildingId === bar.entityId;
          if (!bldgPickedAfterCancel) {
            addFinding(
              resB,
              'P1',
              '@web-frontend',
              'POST_CANCEL_BUILDING_PICK_FAILED',
              `After [B] -> [Esc] cancel, clicking Barracks #${bar.entityId} returned buildingId=${sb?.buildingId}`
            );
          }
        }
      }

      // 5. Simultaneous WASD pan + mouse wheel zoom!
      await sessB.page.keyboard.down('KeyD');
      await sessB.page.keyboard.down('KeyW');
      await sessB.page.mouse.move(640, 360);
      await sessB.page.mouse.wheel(0, 260);
      await sessB.waitFrames(10);
      await sessB.page.mouse.wheel(0, -220);
      await sessB.waitFrames(10);
      await sessB.page.keyboard.up('KeyD');
      await sessB.page.keyboard.up('KeyW');
      await sessB.waitFrames(4);

      const fuzzShot = path.join(outDir, 'messy_fuzz_end.png');
      saveScreenshot(await sessB.page.screenshot({ type: 'png' }), fuzzShot);
      resB.screenshots.push(fuzzShot);

      const telB = await getPathingTelemetry(sessB.page);
      auditPathingSample(telB, 'messy_human_input_fuzz', resB, {
        maxFootprintTerrainP0: 0,
        maxFootprintBuildingP0: 0,
      });
      const hudB = await auditHudLayout(sessB, 'messy_human_input_fuzz', resB);
      checkRuntimeErrors(sessB, resB);

      resB.metrics = {
        ...resB.metrics,
        mixedSel,
        jitterClickPick: { jitterHits, jitterAttempts, jitterHitRate },
        bldgPickedAfterCancel,
        telB,
        hudB,
      };
    } finally {
      await sessB.close();
    }
    results.push(resB);
  } finally {
    await browser.close();
    await preview.stop();
  }

  return results;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const args = process.argv.slice(2);
  let outDir = DEFAULT_OUT_DIR;
  for (const a of args) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
  }
  runMessyAndSkirmishSession({ outDir })
    .then((results) => {
      fs.writeFileSync(path.join(outDir, 'messy_report.json'), JSON.stringify(results, null, 2));
      let allGreen = true;
      for (const r of results) {
        if (!r.passed) allGreen = false;
        console.log(`[${r.passed ? 'PASS' : 'FAIL'}] ${r.sliceId}: findings=${r.findings.length}`);
        for (const f of r.findings) {
          console.log(`  ${f.severity} (${f.owner}) [${f.code}]: ${f.message}`);
        }
      }
      process.exit(allGreen ? 0 : 1);
    })
    .catch((err) => {
      console.error(err);
      process.exit(2);
    });
}
