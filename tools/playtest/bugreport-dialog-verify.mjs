#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import {
  createInstrumentedPage,
  launchPlaytestBrowser,
  startVitePreview,
} from './lib/browser.mjs';
import {
  addFinding,
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
} from './lib/checks.mjs';
import { saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/bugreport_dialog_verify';
const LEGACY_BUG_REPORT =
  '/tmp/rts-bugreport/ochre-alert-bugreport-tick-24381-2026-12-20T05-47-01.oabug.json';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function auditBugReportModalGeometry(page, label, res) {
  const geo = await page.evaluate(() => {
    const textarea = document.getElementById('bug-report-description');
    const card = textarea?.closest('.modal-card, [class*="modal"]') ?? null;
    if (!textarea || !card) return { found: false };
    const r = card.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    return {
      found: true,
      width: Math.round(r.width),
      height: Math.round(r.height),
      left: Math.round(r.left),
      top: Math.round(r.top),
      right: Math.round(r.right),
      bottom: Math.round(r.bottom),
      vw,
      vh,
      fitsViewport: r.left >= 0 && r.top >= 0 && r.right <= vw + 1 && r.bottom <= vh + 1,
      overflowY: card.scrollHeight > card.clientHeight + 3,
      overflowX: card.scrollWidth > card.clientWidth + 3,
      scrollH: card.scrollHeight,
      clientH: card.clientHeight,
      activeElementId: document.activeElement?.id ?? null,
    };
  });
  if (!geo.found) {
    addFinding(res, 'P0', '@web-frontend', 'BUG_MODAL_NOT_FOUND', `Bug report modal not found at ${label}`);
  } else {
    if (!geo.fitsViewport) {
      addFinding(res, 'P1', '@web-frontend', 'BUG_MODAL_CLIPPED', `Bug report modal clipped at ${label}`, geo);
    }
    if (geo.overflowY || geo.overflowX) {
      addFinding(res, 'P1', '@web-frontend', 'BUG_MODAL_SCROLLBAR', `Bug report modal has scrollbar overflow at ${label}`, geo);
    }
  }
  return geo;
}

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
  }
  fs.mkdirSync(outDir, { recursive: true });

  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();
  const vp720 = { width: 1280, height: 720 };
  const res = createSliceResult('bugreport_dialog_verify', vp720);
  const checks = {};
  res.metrics.checks = checks;

  try {
    // =========================================================================
    // 1. 1280x720 Full Functional + Isolation + Pause Restoration + Backcompat
    // =========================================================================
    const sess = await createInstrumentedPage(browser, preview.url, vp720);
    try {
      await checkEnvironment(sess, preview.headers, res);

      await sess.page.evaluate(async () => {
        await window.__RTS__.loadScenario('heli_reload_micro');
        await window.__RTS__.selectOwnedUnits();
        await window.__RTS__.setPaused(false);
      });
      await sess.page.mouse.click(640, 360);
      await sess.waitFrames(3);

      const beforeF9 = await sess.page.evaluate(() => ({
        status: window.__RTS__.getStatus(),
        sel: window.__RTS__.getSelectedSummary(),
        audioPaused: window.__RTS__.isAudioPaused(),
      }));

      // Press F9 during live unpaused gameplay!
      await sess.page.keyboard.press('F9');
      await sleep(250);

      const onOpen0 = await sess.page.evaluate(() => ({
        paused: window.__RTS__.isPaused(),
        audioPaused: window.__RTS__.isAudioPaused(),
        modalOpen: typeof window.__RTS__.isBugReportModalOpen === 'function' ? window.__RTS__.isBugReportModalOpen() : null,
        tick: window.__RTS__.getStatus().tick,
        animT: window.__RTS__.getAnimationTimeSec(),
        activeId: document.activeElement?.id ?? null,
        cam: {
          x: window.__RTS__.getStatus().cameraTargetX,
          z: window.__RTS__.getStatus().cameraTargetZ,
          h: window.__RTS__.getStatus().frustumHalfH,
        },
        selCount: window.__RTS__.getSelectedSummary().unitCount,
      }));

      const geo720 = await auditBugReportModalGeometry(sess.page, '1280x720', res);

      // Verify sim tick & animations remain 100% frozen while modal is open
      await sleep(750);
      const onOpen1 = await sess.page.evaluate(() => ({
        paused: window.__RTS__.isPaused(),
        tick: window.__RTS__.getStatus().tick,
        animT: window.__RTS__.getAnimationTimeSec(),
      }));

      // Capture clean open modal screenshot at 1280x720 (before typing)
      const modal720Path = path.join(outDir, 'dialog_open_1280x720.png');
      saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), modal720Path);
      res.screenshots.push(modal720Path);

      checks.openAndFreeze = {
        wasUnpausedBeforeF9: !beforeF9.status.isPaused,
        pausedOnF9: onOpen0.paused,
        audioPausedOnF9: onOpen0.audioPaused,
        modalOpen: onOpen0.modalOpen,
        textareaAutoFocused: onOpen0.activeId === 'bug-report-description',
        tickFrozen: onOpen1.tick === onOpen0.tick,
        animFrozen: Math.abs(onOpen1.animT - onOpen0.animT) < 1e-6,
        geo720,
      };
      if (!onOpen0.paused || !onOpen0.audioPaused) {
        addFinding(res, 'P0', '@web-frontend', 'F9_DID_NOT_PAUSE', 'Pressing F9 did not pause sim and WebAudio', checks.openAndFreeze);
      }
      if (onOpen0.modalOpen === false || onOpen0.activeId !== 'bug-report-description') {
        addFinding(res, 'P0', '@web-frontend', 'F9_MODAL_NOT_FOCUSED', `F9 modal did not open/auto-focus #bug-report-description (modalOpen=${onOpen0.modalOpen}, activeId=${onOpen0.activeId})`);
      }
      if (onOpen1.tick !== onOpen0.tick || Math.abs(onOpen1.animT - onOpen0.animT) >= 1e-6) {
        addFinding(res, 'P0', '@web-frontend', 'F9_MODAL_NOT_FROZEN', `Game/animations drifted while F9 modal open: tick ${onOpen0.tick}->${onOpen1.tick}, anim ${onOpen0.animT}->${onOpen1.animT}`);
      }

      // --- Strict Hotkey & Camera Isolation Test ---
      const testDesc =
        'Heli shadow & road check: pressing p x z r h w a s d 1 ? must stay in textarea only!';
      await sess.page.keyboard.type(testDesc, { delay: 15 });
      await sleep(150);

      const afterTyping = await sess.page.evaluate(() => ({
        textareaVal: document.getElementById('bug-report-description')?.value ?? '',
        paused: window.__RTS__.isPaused(),
        helpOpen: window.__RTS__.isHelpOpen(),
        tick: window.__RTS__.getStatus().tick,
        cam: {
          x: window.__RTS__.getStatus().cameraTargetX,
          z: window.__RTS__.getStatus().cameraTargetZ,
          h: window.__RTS__.getStatus().frustumHalfH,
        },
        selCount: window.__RTS__.getSelectedSummary().unitCount,
      }));
      const camDrift =
        Math.hypot(afterTyping.cam.x - onOpen0.cam.x, afterTyping.cam.z - onOpen0.cam.z) +
        Math.abs(afterTyping.cam.h - onOpen0.cam.h);

      checks.hotkeyIsolation = {
        exactTextMatch: afterTyping.textareaVal === testDesc,
        stillPaused: afterTyping.paused,
        helpDidNotOpen: !afterTyping.helpOpen,
        tickUnchanged: afterTyping.tick === onOpen0.tick,
        camDrift: Number(camDrift.toFixed(4)),
        selUnchanged: afterTyping.selCount === onOpen0.selCount,
      };
      if (afterTyping.textareaVal !== testDesc) {
        addFinding(res, 'P0', '@web-frontend', 'TEXTAREA_DROPPED_KEYS', `Expected "${testDesc}", got "${afterTyping.textareaVal}"`);
      }
      if (!afterTyping.paused || afterTyping.helpOpen || afterTyping.tick !== onOpen0.tick || camDrift > 0.01) {
        addFinding(res, 'P0', '@web-frontend', 'HOTKEY_LEAKED_FROM_MODAL', 'Typing hotkeys in bug report textarea leaked to game/camera/help', checks.hotkeyIsolation);
      }

      // --- Submit via Ctrl+Enter & Verify Download + Embedded Screenshot + Resume ---
      const dlPromise = sess.page.waitForEvent('download', { timeout: 10000 }).catch(() => null);
      await sess.page.keyboard.press('Control+Enter');
      const dl = await dlPromise;
      await sleep(250);

      const afterSave = await sess.page.evaluate(() => ({
        paused: window.__RTS__.isPaused(),
        audioPaused: window.__RTS__.isAudioPaused(),
        modalOpen: typeof window.__RTS__.isBugReportModalOpen === 'function' ? window.__RTS__.isBugReportModalOpen() : null,
        toastText: Array.from(document.querySelectorAll('.hud-toast, .toast, [class*="toast"]'))
          .map((t) => t.textContent?.trim() ?? '')
          .join(' | '),
      }));

      if (!dl) {
        addFinding(res, 'P0', '@web-frontend', 'CTRL_ENTER_NO_DOWNLOAD', 'Pressing Ctrl+Enter in bug report dialog did not trigger download');
      } else {
        const filename = dl.suggestedFilename();
        const savedJsonPath = path.join(outDir, filename);
        await dl.saveAs(savedJsonPath);
        const rawJson = fs.readFileSync(savedJsonPath, 'utf8');
        const parsed = JSON.parse(rawJson);

        // Extract and validate embedded screenshot_png_b64
        const b64 = typeof parsed.screenshot_png_b64 === 'string'
          ? parsed.screenshot_png_b64.replace(/^data:image\/png;base64,/, '')
          : '';
        const pngBuf = b64 ? Buffer.from(b64, 'base64') : Buffer.alloc(0);
        const isPng =
          pngBuf.length > 5000 &&
          pngBuf[0] === 0x89 &&
          pngBuf[1] === 0x50 &&
          pngBuf[2] === 0x4e &&
          pngBuf[3] === 0x47;
        let extractedPngPath = null;
        if (isPng) {
          extractedPngPath = path.join(outDir, 'extracted_live_screenshot.png');
          fs.writeFileSync(extractedPngPath, pngBuf);
          res.screenshots.push(extractedPngPath);
        }

        const recentErrs = parsed?.client_meta?.recent_errors ?? parsed?.client_meta?.recentErrors;
        const hasWebglInfo = Boolean(
          parsed?.client_meta?.webgl ||
            parsed?.client_meta?.webglRenderer ||
            parsed?.client_meta?.renderer
        );

        // Verify the exported bundle reloads cleanly via loadBugReportJson!
        const reloadOk = await sess.page.evaluate(async (raw) => {
          const ok = await window.__RTS__.loadBugReportJson(raw);
          return ok !== false;
        }, rawJson);

        checks.saveAndBundle = {
          filename,
          bytes: rawJson.length,
          descriptionMatch: parsed.description === testDesc,
          gitCommit: parsed.git_commit ?? null,
          screenshotPngBytes: pngBuf.length,
          screenshotValidPng: isPng,
          extractedPngPath,
          hasRecentErrorsArray: Array.isArray(recentErrs),
          hasWebglInfo,
          hasCameraMeta: Boolean(parsed?.client_meta?.camera),
          hasSelectionMeta: Boolean(parsed?.client_meta?.selection),
          hasCurrentStateB64: typeof parsed.current_state_b64 === 'string' && parsed.current_state_b64.length > 1000,
          reloadOk,
          modalClosedAfterSave: afterSave.modalOpen === false,
          resumedUnpausedAfterSave: afterSave.paused === false && afterSave.audioPaused === false,
          toastText: afterSave.toastText,
        };

        if (parsed.description !== testDesc) {
          addFinding(res, 'P0', '@web-frontend', 'BUNDLE_DESCRIPTION_MISMATCH', `Saved description mismatch: got "${parsed.description}"`);
        }
        if (!parsed.git_commit || typeof parsed.git_commit !== 'string') {
          addFinding(res, 'P1', '@rust-sim', 'BUNDLE_MISSING_GIT_COMMIT', `git_commit missing or empty: ${JSON.stringify(parsed.git_commit)}`);
        }
        if (!isPng) {
          addFinding(res, 'P0', '@web-frontend', 'BUNDLE_INVALID_SCREENSHOT', `Embedded screenshot_png_b64 invalid or too small (${pngBuf.length} bytes)`);
        }
        if (!Array.isArray(recentErrs) || !hasWebglInfo) {
          addFinding(res, 'P1', '@web-frontend', 'BUNDLE_MISSING_DIAGNOSTICS', `client_meta missing recent_errors (${Array.isArray(recentErrs)}) or WebGL info (${hasWebglInfo})`, parsed?.client_meta);
        }
        if (!reloadOk) {
          addFinding(res, 'P0', '@rust-sim', 'BUNDLE_RELOAD_FAILED', 'Newly exported .oabug.json failed to reload via loadBugReportJson');
        }
        if (afterSave.modalOpen !== false || afterSave.paused !== false || afterSave.audioPaused !== false) {
          addFinding(res, 'P0', '@web-frontend', 'PAUSE_NOT_RESTORED_AFTER_SAVE', 'Unpaused game did not resume cleanly after saving F9 bug report', afterSave);
        }
      }

      // --- Pause State Restoration Checks (Cancel & Already-Paused) ---
      // (a) Unpaused -> F9 -> Esc Cancel -> must resume unpaused!
      await sess.page.evaluate(async () => { await window.__RTS__.setPaused(false); });
      await sleep(100);
      await sess.page.keyboard.press('F9');
      await sleep(150);
      const pausedOnF9Cancel = await sess.page.evaluate(() => window.__RTS__.isPaused());
      await sess.page.keyboard.press('Escape');
      await sleep(150);
      const afterUnpausedCancel = await sess.page.evaluate(() => ({
        paused: window.__RTS__.isPaused(),
        modalOpen: typeof window.__RTS__.isBugReportModalOpen === 'function' ? window.__RTS__.isBugReportModalOpen() : null,
      }));

      // (b) Already Paused (P) -> F9 -> Esc Cancel -> must STAY paused!
      await sess.page.keyboard.press('p');
      await sleep(150);
      const pausedBeforeF9 = await sess.page.evaluate(() => window.__RTS__.isPaused());
      await sess.page.keyboard.press('F9');
      await sleep(150);
      await sess.page.keyboard.press('Escape');
      await sleep(150);
      const afterPausedCancel = await sess.page.evaluate(() => ({
        paused: window.__RTS__.isPaused(),
        modalOpen: typeof window.__RTS__.isBugReportModalOpen === 'function' ? window.__RTS__.isBugReportModalOpen() : null,
      }));

      // (c) Already Paused -> F9 -> Save button click -> must download AND STAY paused!
      await sess.page.keyboard.press('F9');
      await sleep(150);
      await sess.page.keyboard.type('Already paused save check');
      const dl2Promise = sess.page.waitForEvent('download', { timeout: 10000 }).catch(() => null);
      const clickedSave = await sess.page.evaluate(() => {
        const btns = Array.from(document.querySelectorAll('button')).filter((b) => {
          const r = b.getBoundingClientRect();
          return r.width > 0 && r.height > 0 && /Save Bug Report/i.test(b.textContent ?? '');
        });
        if (btns.length === 0) return false;
        btns[0].click();
        return true;
      });
      const dl2 = await dl2Promise;
      await sleep(200);
      const afterPausedSave = await sess.page.evaluate(() => ({
        paused: window.__RTS__.isPaused(),
        modalOpen: typeof window.__RTS__.isBugReportModalOpen === 'function' ? window.__RTS__.isBugReportModalOpen() : null,
      }));

      checks.pauseRestoration = {
        pausedOnF9Cancel,
        unpausedResumedOnEsc: afterUnpausedCancel.paused === false && afterUnpausedCancel.modalOpen === false,
        pausedBeforeF9,
        pausedStayedPausedOnEsc: afterPausedCancel.paused === true && afterPausedCancel.modalOpen === false,
        clickedSave,
        pausedSaveDownloaded: Boolean(dl2),
        pausedStayedPausedOnSave: afterPausedSave.paused === true && afterPausedSave.modalOpen === false,
      };
      if (
        !pausedOnF9Cancel ||
        !checks.pauseRestoration.unpausedResumedOnEsc ||
        !pausedBeforeF9 ||
        !checks.pauseRestoration.pausedStayedPausedOnEsc ||
        !checks.pauseRestoration.pausedSaveDownloaded ||
        !checks.pauseRestoration.pausedStayedPausedOnSave
      ) {
        addFinding(res, 'P0', '@web-frontend', 'PAUSE_RESTORATION_BROKEN', 'Prior pause state was not restored cleanly across F9 Save/Cancel', checks.pauseRestoration);
      }

      // --- Help Modal Check (?) ---
      await sess.page.keyboard.press('?');
      await sess.waitFrames(2);
      const helpText = await sess.page.evaluate(() => {
        const m = document.querySelector('.modal-backdrop:not(.hidden) .modal-card');
        return m?.textContent ?? '';
      });
      const helpDocumentsF9Dialog = /F9/i.test(helpText) && /Pause.*Bug Report|Bug Report.*dialog/i.test(helpText);
      checks.helpModal = { helpDocumentsF9Dialog };
      if (!helpDocumentsF9Dialog) {
        addFinding(res, 'P1', '@web-frontend', 'HELP_MODAL_F9_TEXT', 'Help modal does not clearly document F9 Pause & Bug Report dialog');
      }
      await sess.page.keyboard.press('Escape');
      await sess.waitFrames(2);

      // --- Backwards Compatibility: Load Existing Legacy /tmp/rts-bugreport File ---
      let legacyLoad = { fileExists: fs.existsSync(LEGACY_BUG_REPORT), ok: false, tick: null };
      if (legacyLoad.fileExists) {
        const legacyRaw = fs.readFileSync(LEGACY_BUG_REPORT, 'utf8');
        const ok = await sess.page.evaluate(async (raw) => {
          const r = await window.__RTS__.loadBugReportJson(raw);
          await window.__RTS__.setPaused(true);
          return r !== false;
        }, legacyRaw);
        await sess.waitFrames(3);
        const st = await sess.page.evaluate(() => window.__RTS__.getStatus());
        legacyLoad = { fileExists: true, ok, tick: st.tick };
        if (!ok || st.tick !== 24381) {
          addFinding(res, 'P0', '@rust-sim', 'LEGACY_BUGREPORT_LOAD_FAILED', `Failed to load legacy tick-24381.oabug.json: ok=${ok}, tick=${st.tick}`);
        }
      }
      checks.legacyBackcompat = legacyLoad;

      checkRuntimeErrors(sess, res);
    } finally {
      await sess.close();
    }

    // =========================================================================
    // 2. 1920x1080 Responsive Modal Check + Screenshot
    // =========================================================================
    const vp1080 = { width: 1920, height: 1080 };
    const sess1080 = await createInstrumentedPage(browser, preview.url, vp1080);
    try {
      await sess1080.page.evaluate(async () => {
        await window.__RTS__.loadScenario('heli_reload_micro');
        await window.__RTS__.setPaused(false);
      });
      await sess1080.waitFrames(3);
      await sess1080.page.keyboard.press('F9');
      await sleep(250);
      const geo1080 = await auditBugReportModalGeometry(sess1080.page, '1920x1080', res);
      checks.geo1080 = geo1080;

      const modal1080Path = path.join(outDir, 'dialog_open_1920x1080.png');
      saveScreenshot(await sess1080.page.screenshot({ type: 'png', timeout: 90000 }), modal1080Path);
      res.screenshots.push(modal1080Path);
      checkRuntimeErrors(sess1080, res);
    } finally {
      await sess1080.close();
    }
  } finally {
    await browser.close();
    await preview.stop();
  }

  const reportPath = path.join(outDir, 'bugreport_dialog_report.json');
  fs.writeFileSync(reportPath, JSON.stringify(res, null, 2));

  console.log(`\n=== BugReport Dialog Verify (${res.passed ? 'PASS' : 'FAIL'}) ===`);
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
