#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import {
  createInstrumentedPage,
  launchPlaytestBrowser,
  startVitePreview,
} from './lib/browser.mjs';
import {
  BuildingKind,
  UnitKind,
  addFinding,
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
} from './lib/checks.mjs';
import { saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/lobby_load_bugreport_verify';
const LEGACY_BUG_REPORT =
  '/tmp/rts-bugreport/ochre-alert-bugreport-tick-24381-2026-12-20T05-47-01.oabug.json';
const NEW_FORMAT_BUG_REPORT =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/bugreport_dialog_verify/ochre-alert-bugreport-tick-50-2026-12-20T11-50-13.oabug.json';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function auditLobbyBounds(page, label, res) {
  const audit = await page.evaluate(() => {
    const card = document.querySelector('.modal-backdrop:not(.hidden) .modal-card');
    if (!card) return { missing: true };
    const r = card.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const clippedControls = [];
    for (const el of card.querySelectorAll('button, select, input')) {
      const style = window.getComputedStyle(el);
      if (style.display === 'none' || style.visibility === 'hidden') continue;
      const cr = el.getBoundingClientRect();
      if (cr.width <= 0 || cr.height <= 0) continue;
      if (cr.right > r.right + 2 || cr.left < r.left - 2 || cr.bottom > r.bottom + 2 || cr.top < r.top - 2) {
        clippedControls.push({
          id: el.id || el.className,
          text: el.textContent?.trim()?.slice(0, 30) ?? '',
          rect: { l: Math.round(cr.left), r: Math.round(cr.right), t: Math.round(cr.top), b: Math.round(cr.bottom) },
        });
      }
    }
    const loadBtn =
      card.querySelector('#btn-load-bugreport') ??
      Array.from(card.querySelectorAll('button, label')).find((b) =>
        /Load Bug Report/i.test(b.textContent ?? '')
      );
    const loadBtnVisible = Boolean(loadBtn && loadBtn.getBoundingClientRect().height > 0);
    return {
      missing: false,
      vw,
      vh,
      cardRect: {
        left: Math.round(r.left),
        top: Math.round(r.top),
        width: Math.round(r.width),
        height: Math.round(r.height),
        right: Math.round(r.right),
        bottom: Math.round(r.bottom),
      },
      overflowsViewport: r.left < -1 || r.top < -1 || r.right > vw + 1 || r.bottom > vh + 1,
      verticalScrollOverflow: card.scrollHeight > card.clientHeight + 4,
      scrollH: card.scrollHeight,
      clientH: card.clientHeight,
      clippedControls,
      loadBtnVisible,
      loadBtnText: loadBtn?.textContent?.trim() ?? null,
    };
  });

  if (audit.missing) {
    addFinding(res, 'P0', '@web-frontend', `LOBBY_MISSING_${label}`, `Lobby modal card missing in ${label}`);
  } else {
    if (!audit.loadBtnVisible) {
      addFinding(res, 'P0', '@web-frontend', `LOAD_BTN_MISSING_${label}`, `Load Bug Report button missing or hidden in ${label}`);
    }
    if (audit.overflowsViewport) {
      addFinding(res, 'P1', '@web-frontend', `LOBBY_VP_OVERFLOW_${label}`, `Lobby modal overflows viewport in ${label}`, audit);
    }
    if (audit.verticalScrollOverflow) {
      addFinding(res, 'P1', '@web-frontend', `LOBBY_SCROLLBAR_${label}`, `Lobby modal has vertical scroll overflow in ${label} (${audit.scrollH} > ${audit.clientH})`, audit);
    }
    if (audit.clippedControls.length > 0) {
      addFinding(res, 'P1', '@web-frontend', `LOBBY_CLIPPED_${label}`, `Clipped controls in ${label}`, audit.clippedControls);
    }
  }
  return audit;
}

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
  }
  fs.mkdirSync(outDir, { recursive: true });

  const invalidJsonPath = path.join(outDir, 'invalid_corrupt.oabug.json');
  fs.writeFileSync(invalidJsonPath, '{"format":"ochre-alert-bug-report","version":1,"broken":true}');

  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();
  const vp720 = { width: 1280, height: 720 };
  const res = createSliceResult('lobby_load_bugreport_verify', vp720);
  const checks = {};
  res.metrics.checks = checks;

  try {
    // =========================================================================
    // 1. 1280x720 Layout (1v1 + 4v4) + Invalid + Legacy + New-Format + Re-load
    // =========================================================================
    const sess = await createInstrumentedPage(browser, preview.url, vp720);
    try {
      await checkEnvironment(sess, preview.headers, res);
      await sess.waitFrames(4);

      // Open Lobby via top-left button
      await sess.page.click('#btn-lobby');
      await sess.waitFrames(3);

      // 1A. 1v1 Lobby layout check + screenshot
      checks.audit1v1_720p = await auditLobbyBounds(sess.page, '1v1_720p', res);
      const shot1v1 = path.join(outDir, 'lobby_load_1v1_720p.png');
      saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), shot1v1);
      res.screenshots.push(shot1v1);

      // 1B. 4v4 (7-slot roster) Lobby layout check + screenshot
      await sess.page.selectOption('#sk-preset', '4v4');
      await sess.waitFrames(3);
      checks.audit4v4_720p = await auditLobbyBounds(sess.page, '4v4_720p', res);
      const shot4v4 = path.join(outDir, 'lobby_load_4v4_720p.png');
      saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), shot4v4);
      res.screenshots.push(shot4v4);

      // Locate real <input type="file"> inside Lobby modal
      const fileInput = sess.page.locator('.modal-backdrop:not(.hidden) input[type="file"]').first();
      const inputCount = await fileInput.count();
      if (inputCount === 0) {
        addFinding(res, 'P0', '@web-frontend', 'FILE_INPUT_MISSING', 'No <input type="file"> found inside open Lobby modal');
        throw new Error('No <input type="file"> found inside Lobby modal');
      }

      // 1C. Invalid / missing-state JSON upload -> inline error stays in Lobby, 0 uncaught errors!
      await fileInput.setInputFiles(invalidJsonPath);
      await sleep(300);
      const afterInvalid = await sess.page.evaluate(() => {
        const card = document.querySelector('.modal-backdrop:not(.hidden) .modal-card');
        const errEl = card?.querySelector('[class*="err"], [class*="error"], .lobby-error, .bug-load-error');
        return {
          lobbyStillOpen: Boolean(card),
          errorText: errEl?.textContent?.trim() ?? '',
          cardTextHasError: /invalid|missing|corrupt|unsupported|error|failed|state/i.test(card?.textContent ?? ''),
        };
      });
      checks.invalidFileUpload = afterInvalid;
      if (!afterInvalid.lobbyStillOpen || (!afterInvalid.errorText && !afterInvalid.cardTextHasError)) {
        addFinding(
          res,
          'P0',
          '@web-frontend',
          'INVALID_FILE_NO_INLINE_ERROR',
          'Uploading invalid .oabug.json did not keep Lobby open with inline error message',
          afterInvalid
        );
      }

      // 1D. Real legacy /tmp/rts-bugreport/tick-24381 upload via file input!
      await fileInput.setInputFiles(LEGACY_BUG_REPORT);
      await sleep(500);
      await sess.waitFrames(5);

      const afterLegacy = await sess.page.evaluate(() => {
        const card = document.querySelector('.modal-backdrop:not(.hidden) .modal-card');
        const status = window.__RTS__.getStatus();
        const vis = window.__RTS__.getVisibleEntitiesSample(128);
        const toastText = Array.from(document.querySelectorAll('.hud-toast, .toast, [class*="toast"]'))
          .map((t) => t.textContent?.trim() ?? '')
          .join(' | ');
        return {
          lobbyClosed: !card,
          isPaused: status.isPaused,
          tick: status.tick,
          cam: { x: status.cameraTargetX, z: status.cameraTargetZ, h: status.frustumHalfH },
          hasHeli86: vis.units.some((u) => u.entityId === 86 && u.kind === 3),
          hasHelipad82: vis.buildings.some((b) => b.entityId === 82 && b.kind === 2),
          toastText,
        };
      });
      const legacyCamDrift =
        Math.hypot(afterLegacy.cam.x - 14.88, afterLegacy.cam.z - 147.96) +
        Math.abs(afterLegacy.cam.h - 14.2);
      checks.legacyUpload = { ...afterLegacy, legacyCamDrift: Number(legacyCamDrift.toFixed(3)) };

      const shotLoaded = path.join(outDir, 'loaded_legacy_tick24381.png');
      saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), shotLoaded);
      res.screenshots.push(shotLoaded);

      if (
        !afterLegacy.lobbyClosed ||
        !afterLegacy.isPaused ||
        afterLegacy.tick !== 24381 ||
        legacyCamDrift > 0.3 ||
        !afterLegacy.hasHeli86 ||
        !afterLegacy.hasHelipad82
      ) {
        addFinding(
          res,
          'P0',
          '@web-frontend',
          'LEGACY_UPLOAD_MISMATCH',
          'Legacy tick-24381 upload did not close Lobby, pause at tick 24381, snap camera, and show Heli 86 + Helipad 82',
          checks.legacyUpload
        );
      }
      if (!/24381/.test(afterLegacy.toastText)) {
        addFinding(res, 'P1', '@web-frontend', 'LEGACY_UPLOAD_NO_TOAST', `Expected toast mentioning tick 24381, got: "${afterLegacy.toastText}"`);
      }

      // 1E. New-format .oabug.json (with description) upload + same-file re-upload check!
      if (fs.existsSync(NEW_FORMAT_BUG_REPORT)) {
        await sess.page.click('#btn-lobby');
        await sess.waitFrames(3);
        const fi2 = sess.page.locator('.modal-backdrop:not(.hidden) input[type="file"]').first();
        await fi2.setInputFiles(NEW_FORMAT_BUG_REPORT);
        await sleep(500);
        await sess.waitFrames(4);

        const afterNew = await sess.page.evaluate(() => {
          const card = document.querySelector('.modal-backdrop:not(.hidden) .modal-card');
          const status = window.__RTS__.getStatus();
          const toastText = Array.from(document.querySelectorAll('.hud-toast, .toast, [class*="toast"]'))
            .map((t) => t.textContent?.trim() ?? '')
            .join(' | ');
          return {
            lobbyClosed: !card,
            isPaused: status.isPaused,
            tick: status.tick,
            toastText,
          };
        });

        // Re-open Lobby and upload the EXACT SAME file a second time (proving fileInput.value was reset!)
        await sess.page.click('#btn-lobby');
        await sess.waitFrames(2);
        const inputValBeforeReupload = await sess.page.evaluate(() => {
          const inp = document.querySelector('.modal-backdrop:not(.hidden) input[type="file"]');
          return inp ? inp.value : null;
        });
        const fi3 = sess.page.locator('.modal-backdrop:not(.hidden) input[type="file"]').first();
        await fi3.setInputFiles(NEW_FORMAT_BUG_REPORT);
        await sleep(400);
        await sess.waitFrames(3);
        const afterReupload = await sess.page.evaluate(() => ({
          lobbyClosed: !document.querySelector('.modal-backdrop:not(.hidden) .modal-card'),
          isPaused: window.__RTS__.getStatus().isPaused,
          tick: window.__RTS__.getStatus().tick,
        }));

        checks.newFormatAndReupload = {
          ...afterNew,
          toastHasDescription: /Heli shadow/i.test(afterNew.toastText),
          inputValBeforeReupload,
          reuploadOk: afterReupload.lobbyClosed && afterReupload.isPaused && afterReupload.tick === 50,
        };
        if (!afterNew.lobbyClosed || !afterNew.isPaused || afterNew.tick !== 50) {
          addFinding(res, 'P0', '@web-frontend', 'NEW_FORMAT_UPLOAD_FAILED', 'New-format .oabug.json upload failed to close Lobby & pause at tick 50', checks.newFormatAndReupload);
        }
        if (!checks.newFormatAndReupload.reuploadOk || inputValBeforeReupload !== '') {
          addFinding(res, 'P1', '@web-frontend', 'SAME_FILE_REUPLOAD_FAILED', 'File input value not reset or same-file re-upload failed', checks.newFormatAndReupload);
        }
      }

      checkRuntimeErrors(sess, res);
    } finally {
      await sess.close();
    }

    // =========================================================================
    // 2. 1920x1080 Lobby Layout Audit (4v4) + Screenshot
    // =========================================================================
    const vp1080 = { width: 1920, height: 1080 };
    const sess1080 = await createInstrumentedPage(browser, preview.url, vp1080);
    try {
      await sess1080.waitFrames(4);
      await sess1080.page.click('#btn-lobby');
      await sess1080.waitFrames(3);
      await sess1080.page.selectOption('#sk-preset', '4v4');
      await sess1080.waitFrames(3);
      checks.audit4v4_1080p = await auditLobbyBounds(sess1080.page, '4v4_1080p', res);
      const shot4v4_1080 = path.join(outDir, 'lobby_load_4v4_1080p.png');
      saveScreenshot(await sess1080.page.screenshot({ type: 'png', timeout: 90000 }), shot4v4_1080);
      res.screenshots.push(shot4v4_1080);
      checkRuntimeErrors(sess1080, res);
    } finally {
      await sess1080.close();
    }
  } finally {
    await browser.close();
    await preview.stop();
  }

  const reportPath = path.join(outDir, 'lobby_load_bugreport_report.json');
  fs.writeFileSync(reportPath, JSON.stringify(res, null, 2));

  console.log(`\n=== Lobby Load Bug Report Verify (${res.passed ? 'PASS' : 'FAIL'}) ===`);
  console.log(`Report: ${reportPath}`);
  console.log(`Findings: ${res.findings.length}`);
  for (const f of res.findings) {
    console.log(`  [${f.severity}] (${f.owner}) ${f.code}: ${f.message}`);
  }
  console.log(`Screenshots (${res.screenshots.length}):`);
  for (const s of res.screenshots) console.log(`  - ${s}`);

  process.exit(res.passed ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
