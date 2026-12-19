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
  UnitFlags,
  UnitKind,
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
import { renderBurstStrip, saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/polish21_r1';

async function verifyMinimalHudAndStability(session, outDir, label, result) {
  // #13 Page title
  const title = await session.page.title();
  if (title !== 'Ochre Alert') {
    addFinding(
      result,
      'P1',
      '@web-frontend',
      'P21_13_PAGE_TITLE',
      `[${label}] Expected document.title === "Ochre Alert", got "${title}"`
    );
  }

  // #2, #3, #4, #5, #7, #10 Removed chrome checks
  const domAudit = await session.page.evaluate(() => {
    const isVis = (el) => {
      const s = window.getComputedStyle(el);
      const r = el.getBoundingClientRect();
      return s.display !== 'none' && s.visibility !== 'hidden' && Number(s.opacity) > 0 && r.width > 1 && r.height > 1;
    };
    const hud = document.getElementById('hud-root');
    const visibleText = hud ? hud.innerText : '';
    const forbiddenPatterns = [
      { id: 'P21_02_ALTITUDE', re: /\baltitude\b/i },
      { id: 'P21_02_CAMERA_MODE', re: /\bcamera mode\b/i },
      { id: 'P21_02_SHARED_MEM', re: /\bshared memory\b|\bsab ready\b/i },
      { id: 'P21_02_SIM_FEED', re: /\bsim feed\b|\bwasm rayon\b/i },
      { id: 'P21_05_TACTICAL_SEL_HDR', re: /\btactical selection\b/i },
      { id: 'P21_05_07_OCHRE_ALERT_HDR', re: /\bochre alert\b/i },
      { id: 'P21_09_RMB_RALLY', re: /rmb ground\s*=\s*rally/i },
      { id: 'P21_10_ATK_MOVE', re: /atk-?move|attack-?move/i },
    ];
    const forbiddenHits = [];
    for (const p of forbiddenPatterns) {
      if (p.re.test(visibleText)) {
        forbiddenHits.push(p.id);
      }
    }

    // #3 FoW toggle button removed
    const fowBtn = document.getElementById('btn-fow');
    const hasVisibleFowBtn =
      Boolean(fowBtn && isVis(fowBtn)) ||
      Array.from(document.querySelectorAll('#hud-root button')).some(
        (b) => isVis(b) && /^\s*fow\s*$/i.test(b.textContent || '')
      );

    // #4 Lower-right zoom slider / key reference box removed
    const zoomInputs = Array.from(document.querySelectorAll('#hud-root input[type="range"]')).filter(isVis);
    const hasZoomSliderBox =
      zoomInputs.length > 0 || /strategic zoom|wheel.*zoom|tab.*full map/i.test(visibleText);

    // #11 & #12 FPS inside top-right panel next to tick time
    const topRight = document.querySelector('.hud-economy, .hud-top-right, .hud-top > .hud-panel:last-child');
    const fpsEl = document.getElementById('hud-fps');
    const tickEl = document.getElementById('hud-tick');
    const fpsInTopRight = Boolean(topRight && fpsEl && topRight.contains(fpsEl) && isVis(fpsEl));
    const tickInTopRight = Boolean(topRight && tickEl && topRight.contains(tickEl) && isVis(tickEl));
    const fpsRect = fpsEl ? fpsEl.getBoundingClientRect() : null;
    const tickRect = tickEl ? tickEl.getBoundingClientRect() : null;
    const fpsText = fpsEl ? (fpsEl.textContent || '').trim() : '';
    const fpsNum = Number(fpsText.replace(/[^0-9.]/g, ''));

    return {
      forbiddenHits,
      hasVisibleFowBtn,
      hasZoomSliderBox,
      fpsInTopRight,
      tickInTopRight,
      fpsText,
      fpsNum,
      fpsNextToTick:
        fpsRect && tickRect ? Math.abs(fpsRect.top - tickRect.top) < 28 && Math.abs(fpsRect.left - tickRect.left) < 260 : false,
    };
  });

  for (const hit of domAudit.forbiddenHits) {
    addFinding(result, 'P1', '@web-frontend', hit, `[${label}] Forbidden removed HUD text still visible: ${hit}`);
  }
  if (domAudit.hasVisibleFowBtn) {
    addFinding(result, 'P1', '@web-frontend', 'P21_03_FOW_BTN', `[${label}] FoW toggle button is still visible in HUD`);
  }
  if (domAudit.hasZoomSliderBox) {
    addFinding(result, 'P1', '@web-frontend', 'P21_04_ZOOM_BOX', `[${label}] Lower-right zoom slider / key reference box is still visible`);
  }
  if (!domAudit.fpsInTopRight || !domAudit.tickInTopRight || !domAudit.fpsNextToTick) {
    addFinding(
      result,
      'P1',
      '@web-frontend',
      'P21_12_FPS_NEXT_TO_TICK',
      `[${label}] FPS must be inside top-right panel next to tick time: ${JSON.stringify(domAudit)}`
    );
  }

  // #11 & #12 Wait ~650ms for rolling FPS window, verify sane FPS (0 < fps < 240) and fixed-width X stability!
  await new Promise((r) => setTimeout(r, 650));
  const jitterAudit = await session.page.evaluate(async () => {
    const ids = ['hud-credits', 'hud-cap', 'hud-fps', 'hud-tick'];
    const xs = Object.fromEntries(ids.map((id) => [id, []]));
    const fpsReadings = [];
    for (let i = 0; i < 12; i++) {
      await new Promise((r) => requestAnimationFrame(r));
      for (const id of ids) {
        const el = document.getElementById(id);
        if (el) xs[id].push(el.getBoundingClientRect().left);
      }
      const f = document.getElementById('hud-fps');
      if (f) {
        const v = Number((f.textContent || '').replace(/[^0-9.]/g, ''));
        if (Number.isFinite(v)) fpsReadings.push(v);
      }
    }
    const maxShift = {};
    for (const id of ids) {
      const arr = xs[id];
      maxShift[id] = arr.length >= 2 ? Number((Math.max(...arr) - Math.min(...arr)).toFixed(2)) : 0;
    }
    return {
      maxShift,
      fpsReadings,
      minFps: fpsReadings.length ? Math.min(...fpsReadings) : 0,
      maxFps: fpsReadings.length ? Math.max(...fpsReadings) : 0,
    };
  });

  if (jitterAudit.maxFps <= 0 || jitterAudit.maxFps > 240) {
    addFinding(
      result,
      'P1',
      '@web-frontend',
      'P21_11_BOGUS_FPS',
      `[${label}] FPS reading out of sane range (0 < fps <= 240): min=${jitterAudit.minFps}, max=${jitterAudit.maxFps}`
    );
  }
  for (const [id, shift] of Object.entries(jitterAudit.maxShift)) {
    if (shift > 1.0) {
      addFinding(
        result,
        'P1',
        '@web-frontend',
        'P21_12_TOP_RIGHT_JITTER',
        `[${label}] Top-right HUD element #${id} shifted horizontally by ${shift}px (>1px) as digits updated`
      );
    }
  }

  return { title, domAudit, jitterAudit };
}

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
  }
  fs.mkdirSync(outDir, { recursive: true });

  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();
  const results = [];

  try {
    // =========================================================================
    // CHECK 1: Minimal HUD (#2-5, #11-13) + Sharp Terrain Tiles (#1) + Engineer (#6, #15, #17)
    // =========================================================================
    {
      const vp = { width: 1280, height: 720 };
      const res = createSliceResult('p21_hud_terrain_engineer', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('opening_build');
        });
        await sess.waitFrames(5);

        res.metrics.hudCheck = await verifyMinimalHudAndStability(sess, outDir, '1280x720', res);
        await setPaused(sess, true);

        // Save minimal HUD screenshot at 1280x720
        const hud720Path = path.join(outDir, 'p21_minimal_hud_1280x720.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), hud720Path);
        res.screenshots.push(hud720Path);

        // #1 Sharp terrain tiles close-up (zoom tight onto grass/road/forest/bridge edge!)
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('bridge_pathing');
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(13, 128, 128);
        });
        await sess.waitFrames(4);
        const terrainPath = path.join(outDir, 'p21_sharp_terrain_closeup.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), terrainPath);
        res.screenshots.push(terrainPath);

        // #6, #15, #17 Engineer selected -> tooltips, [Q]/[G] shortcuts, no build-dispatch toast!
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('opening_build');
          await window.__RTS__.setPaused(true);
          window.__RTS__.jumpHome();
        });
        await sess.waitFrames(4);
        await sess.page.keyboard.press('KeyE');
        await sess.waitFrames(3);

        const engCheck = await sess.page.evaluate(() => {
          const btns = Array.from(document.querySelectorAll('.hud-selection button'));
          const verboseTooltips = btns
            .filter((b) => /site claimed|paid on.*arrival/i.test(`${b.getAttribute('title') || ''} ${b.textContent || ''}`))
            .map((b) => ({ text: b.textContent?.trim(), title: b.getAttribute('title') }));
          const hasQAutoRepair = btns.some((b) => /\[Q\].*repair|repair.*\[Q\]/i.test(b.textContent || ''));
          const hasGAreaScrap = btns.some((b) => /\[G\].*scrap|scrap.*\[G\]/i.test(b.textContent || ''));
          const hasAtkMove = btns.some((b) => /atk-?move|attack-?move/i.test(b.textContent || ''));
          return { verboseTooltips, hasQAutoRepair, hasGAreaScrap, hasAtkMove, btnTexts: btns.map((b) => b.textContent?.trim()) };
        });
        res.metrics.engCheck = engCheck;

        if (engCheck.verboseTooltips.length > 0) {
          addFinding(res, 'P1', '@web-frontend', 'P21_06_VERBOSE_TOOLTIP', `Verbose build tooltip still present: ${JSON.stringify(engCheck.verboseTooltips)}`);
        }
        if (!engCheck.hasQAutoRepair || !engCheck.hasGAreaScrap) {
          addFinding(res, 'P1', '@web-frontend', 'P21_15_ENG_SHORTCUTS', `Engineer [Q] Auto-Repair / [G] Area-Scrap missing: ${JSON.stringify(engCheck.btnTexts)}`);
        }
        if (engCheck.hasAtkMove) {
          addFinding(res, 'P1', '@web-frontend', 'P21_10_ENG_ATKMOVE', `Attack-Move button still present on Engineer card`);
        }

        const engShotPath = path.join(outDir, 'p21_engineer_selected.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), engShotPath);
        res.screenshots.push(engShotPath);

        // Press Q and G to verify shortcuts don't throw & toggle cleanly
        await sess.page.keyboard.press('KeyQ');
        await sess.waitFrames(2);
        await sess.page.keyboard.press('KeyG');
        await sess.waitFrames(2);

        // #17 Issue [B] build order -> verify NO "engineer dispatched / site claimed" toast popup!
        const eng = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits()))[0];
        await sess.page.keyboard.press('KeyB');
        await sess.waitFrames(2);
        const buildPt = await projectWorld(sess.page, eng.x + 6, 0.2, eng.z);
        if (buildPt && buildPt.visible) {
          await sess.page.mouse.move(buildPt.x, buildPt.y);
          await sess.waitFrames(2);
          await sess.page.mouse.click(buildPt.x, buildPt.y, { button: 'left' });
          await sess.waitFrames(3);
        }
        const dispatchToast = await sess.page.evaluate(() => {
          const allText = document.body.innerText;
          return /engineer dispatched|site claimed|paid on arrival/i.test(allText);
        });
        if (dispatchToast) {
          addFinding(res, 'P1', '@web-frontend', 'P21_17_DISPATCH_TOAST', 'Build-dispatch verbose toast popup still shown on build order');
        }

        res.metrics.hudAudit = await auditHudLayout(sess, 'p21_hud_terrain_engineer', res);
        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }

    // =========================================================================
    // CHECK 2: Production Buildings (#7, #8, #9, #16) + Mixed Infantry (#14) + Unified Move (#10)
    // =========================================================================
    {
      const vp = { width: 1280, height: 720 };
      const res = createSliceResult('p21_buildings_fortify_move', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('combat_ui_stress');
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(4);

        const bldgs = await sess.page.evaluate(() => window.__RTS__.getOwnedBuildings());
        const barracks = bldgs.find((b) => b.kind === BuildingKind.Barracks);
        const factory = bldgs.find((b) => b.kind === BuildingKind.Factory);
        const helipad = bldgs.find((b) => b.kind === BuildingKind.Helipad);

        if (barracks) {
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(22, x, z), barracks);
          await sess.waitFrames(3);
          const bPt = await projectWorld(sess.page, barracks.x, 1.0, barracks.z);
          await realClickScreen(sess, bPt.x, bPt.y, 'left');
          await sess.waitFrames(3);

          const emptyInfo = await sess.page.evaluate(() => {
            const box = document.querySelector('.hud-selection');
            const rect = box ? box.getBoundingClientRect() : null;
            const text = box ? box.innerText : '';
            const btns = Array.from(document.querySelectorAll('.hud-selection button')).map((b) => ({
              text: b.textContent?.trim(),
              disabled: b.disabled,
            }));
            const cancelBtn = btns.find((b) => /cancel/i.test(b.text || ''));
            return {
              rect: rect ? { width: rect.width, height: rect.height, top: rect.top, bottom: rect.bottom } : null,
              hasOchreAlert: /ochre alert/i.test(text),
              hasRmbRally: /rmb ground\s*=\s*rally/i.test(text),
              cancelBtn,
              btns,
            };
          });
          res.metrics.barracksEmpty = emptyInfo;

          const barEmptyShot = path.join(outDir, 'p21_barracks_empty.png');
          saveScreenshot(await sess.page.screenshot({ type: 'png' }), barEmptyShot);
          res.screenshots.push(barEmptyShot);

          if (emptyInfo.hasOchreAlert) {
            addFinding(res, 'P1', '@web-frontend', 'P21_07_BLDG_OCHRE_TEXT', 'Barracks selection still contains "Ochre Alert" text');
          }
          if (emptyInfo.hasRmbRally) {
            addFinding(res, 'P1', '@web-frontend', 'P21_09_BLDG_RMB_RALLY', 'Barracks selection still contains "RMB Ground = Rally" text');
          }
          if (!emptyInfo.cancelBtn || !emptyInfo.cancelBtn.disabled) {
            addFinding(res, 'P1', '@web-frontend', 'P21_08_CANCEL_DISABLED', `Barracks Cancel Last must be visible & disabled when queue is empty: ${JSON.stringify(emptyInfo.btns)}`);
          }

          // #16 Index-based shortcuts: [Z] slot 0 (Engineer), [X] slot 1 (Infantry)
          const creditsBefore = (await sess.page.evaluate(() => window.__RTS__.getStatus())).credits;
          await sess.page.keyboard.press('KeyZ');
          await stepAndRender(sess, 2, res);
          await sess.page.keyboard.press('KeyX');
          await stepAndRender(sess, 2, res);

          const queuedInfo = await sess.page.evaluate(() => {
            const box = document.querySelector('.hud-selection');
            const rect = box ? box.getBoundingClientRect() : null;
            const btns = Array.from(document.querySelectorAll('.hud-selection button')).map((b) => ({
              text: b.textContent?.trim(),
              disabled: b.disabled,
            }));
            const cancelBtn = btns.find((b) => /cancel/i.test(b.text || ''));
            return {
              rect: rect ? { width: rect.width, height: rect.height, top: rect.top, bottom: rect.bottom } : null,
              cancelBtn,
              credits: window.__RTS__.getStatus().credits,
              btns,
            };
          });
          res.metrics.barracksQueued = queuedInfo;

          const barQueuedShot = path.join(outDir, 'p21_barracks_queued.png');
          saveScreenshot(await sess.page.screenshot({ type: 'png' }), barQueuedShot);
          res.screenshots.push(barQueuedShot);

          if (queuedInfo.credits >= creditsBefore - 150) {
            addFinding(res, 'P1', '@web-frontend', 'P21_16_BARRACKS_ZX', `Barracks [Z]+[X] did not deduct Engineer($100)+Infantry($80) credits: ${creditsBefore} -> ${queuedInfo.credits}`);
          }
          if (!queuedInfo.cancelBtn || queuedInfo.cancelBtn.disabled) {
            addFinding(res, 'P1', '@web-frontend', 'P21_08_CANCEL_ENABLED', `Barracks Cancel Last did not become enabled after queueing`);
          }
          if (emptyInfo.rect && queuedInfo.rect) {
            const dh = Math.abs(queuedInfo.rect.height - emptyInfo.rect.height);
            const dt = Math.abs(queuedInfo.rect.top - emptyInfo.rect.top);
            if (dh > 2 || dt > 2) {
              addFinding(
                res,
                'P1',
                '@web-frontend',
                'P21_08_LAYOUT_SHIFT',
                `Barracks selection box shifted when queueing! height ${emptyInfo.rect.height.toFixed(1)}->${queuedInfo.rect.height.toFixed(1)} (dh=${dh.toFixed(1)}), top shift=${dt.toFixed(1)}`
              );
            }
          }
        }

        // Test Factory [Z] -> Tank ($400) & Helipad [Z] -> Helicopter ($650)
        for (const [bldg, expectedCost, label] of [
          [factory, 400, 'Factory'],
          [helipad, 650, 'Helipad'],
        ]) {
          if (!bldg) continue;
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(22, x, z), bldg);
          await sess.waitFrames(3);
          const pt = await projectWorld(sess.page, bldg.x, 1.0, bldg.z);
          await realClickScreen(sess, pt.x, pt.y, 'left');
          const c0 = (await sess.page.evaluate(() => window.__RTS__.getStatus())).credits;
          await sess.page.keyboard.press('KeyZ');
          await stepAndRender(sess, 2, res);
          const c1 = (await sess.page.evaluate(() => window.__RTS__.getStatus())).credits;
          res.metrics[`${label.toLowerCase()}SlotZ`] = { c0: Math.round(c0), c1: Math.round(c1) };
          if (c0 - c1 < expectedCost - 20) {
            addFinding(res, 'P1', '@web-frontend', `P21_16_${label.toUpperCase()}_Z`, `${label} [Z] failed to queue slot 0 unit (credits ${Math.round(c0)} -> ${Math.round(c1)})`);
          }
        }

        // #14 Explicit Fortify [F] vs Unfortify [U] on mixed Infantry group!
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('forest_garrison_ambush');
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(4);
        const infs0 = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter(
          (u) => u.kind === UnitKind.Infantry && (u.flags & UnitFlags.Garrisoned) === 0
        );
        const cx = infs0.reduce((a, u) => a + u.x, 0) / Math.max(1, infs0.length);
        const cz = infs0.reduce((a, u) => a + u.z, 0) / Math.max(1, infs0.length);
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(34, x, z), { x: cx, z: cz });
        await sess.waitFrames(3);
        await realDragBox(sess, 100, 90, 1180, 620, 'left');

        const mixedInfBtns = await sess.page.evaluate(() =>
          Array.from(document.querySelectorAll('.hud-selection button')).map((b) => b.textContent?.trim())
        );
        res.metrics.mixedInfBtns = mixedInfBtns;
        const mixedShot = path.join(outDir, 'p21_mixed_infantry_hud.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), mixedShot);
        res.screenshots.push(mixedShot);

        const hasFortBtn = mixedInfBtns.some((t) => /\[F\].*Fortify/i.test(t || ''));
        const hasUnfortBtn = mixedInfBtns.some((t) => /\[U\].*Unfortify/i.test(t || ''));
        if (!hasFortBtn || !hasUnfortBtn) {
          addFinding(res, 'P1', '@web-frontend', 'P21_14_FORT_UNFORT_BTNS', `Missing separate [F] Fortify / [U] Unfortify buttons: ${JSON.stringify(mixedInfBtns)}`);
        }

        // Press [F] -> ALL selected un-garrisoned Infantry must become Fortifying/Fortified!
        await sess.page.keyboard.press('KeyF');
        await stepAndRender(sess, 10, res);
        const selIds = (await getSelectedSummary(sess.page))?.entityIds ?? [];
        const afterF = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter((u) =>
          selIds.includes(u.entityId)
        );
        const notFortAfterF = afterF.filter((u) => (u.flags & (UnitFlags.Fortifying | UnitFlags.Fortified)) === 0);
        res.metrics.afterFortify = { total: afterF.length, notFortified: notFortAfterF.length };
        if (afterF.length > 0 && notFortAfterF.length > 0) {
          addFinding(res, 'P1', '@rust-sim', 'P21_14_FORTIFY_MIXED_FAILED', `[F] left ${notFortAfterF.length}/${afterF.length} selected Infantry unfortified!`);
        }

        // Wait until fortified (~80t), then press [U] + wait pack-up (~70t) -> ALL must unfortify!
        await stepAndRender(sess, 80, res);
        await sess.page.keyboard.press('KeyU');
        await stepAndRender(sess, 70, res);
        const afterU = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter((u) =>
          selIds.includes(u.entityId)
        );
        const stillFortAfterU = afterU.filter((u) => (u.flags & (UnitFlags.Fortifying | UnitFlags.Fortified)) !== 0);
        res.metrics.afterUnfortify = { total: afterU.length, stillFortified: stillFortAfterU.length };
        if (afterU.length > 0 && stillFortAfterU.length > 0) {
          addFinding(res, 'P1', '@rust-sim', 'P21_14_UNFORTIFY_MIXED_FAILED', `[U] left ${stillFortAfterU.length}/${afterU.length} selected Infantry still fortified!`);
        }

        // #10 Unified Move fires while moving (normal RMB move on combat_ui_stress)
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('combat_ui_stress');
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(4);
        const u0 = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
        const tcx = u0.reduce((a, u) => a + u.x, 0) / Math.max(1, u0.length);
        const tcz = u0.reduce((a, u) => a + u.z, 0) / Math.max(1, u0.length);
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(24, x, z), { x: tcx, z: tcz });
        await sess.waitFrames(3);
        await realDragBox(sess, 220, 120, 1080, 560, 'left');
        const enemyBefore = await sess.page.evaluate(() => {
          const s = window.__RTS__.getVisibleEntitiesSample?.(128);
          const en = (s?.units ?? []).filter((u) => u.team !== 0);
          return { count: en.length, missingHp: en.reduce((a, u) => a + (1 - u.hpRatio), 0) };
        });
        // Normal RMB move toward enemy right side
        await realClickScreen(sess, 960, 350, 'right');
        await stepAndRender(sess, 45, res);
        const enemyAfter = await sess.page.evaluate(() => {
          const s = window.__RTS__.getVisibleEntitiesSample?.(128);
          const en = (s?.units ?? []).filter((u) => u.team !== 0);
          return { count: en.length, missingHp: en.reduce((a, u) => a + (1 - u.hpRatio), 0) };
        });
        res.metrics.moveWhileFiring = { enemyBefore, enemyAfter };
        const dealtDamage = enemyAfter.missingHp > enemyBefore.missingHp + 0.05 || enemyAfter.count < enemyBefore.count;
        if (!dealtDamage) {
          addFinding(res, 'P1', '@rust-sim', 'P21_10_MOVE_NO_FIRE', `Units under normal Move order dealt no damage while moving (${JSON.stringify(enemyBefore)} -> ${JSON.stringify(enemyAfter)})`);
        }

        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }

    // =========================================================================
    // CHECK 3: Infantry Bridge Crossing (#18) + Control Groups (#19, #20) + Order Lines (#21)
    // =========================================================================
    {
      const vp = { width: 1280, height: 720 };
      const res = createSliceResult('p21_infantry_bridge_groups_orders', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);

        // #18 Dedicated Infantry Bridge Crossing close-up + 0.15s burst strip!
        // Try dedicated `infantry_bridge` scenario if present, else `bridge_pathing`
        const loadedInfBridge = await sess.page.evaluate(async () => {
          try {
            const ok = await window.__RTS__.loadScenario('infantry_bridge');
            return Boolean(ok);
          } catch {
            return false;
          }
        });
        if (!loadedInfBridge) {
          await sess.page.evaluate(async () => {
            await window.__RTS__.loadScenario('bridge_pathing');
          });
        }
        await setPaused(sess, true);
        await sess.page.evaluate(() => window.__RTS__.setZoom(16, 128, 128));
        await sess.waitFrames(4);
        await resetMotionMetrics(sess);

        // Step until >= 6 Infantry are actively walking across the MIDDLE of the bridge deck (x in 125..133)
        for (let step = 0; step < 18; step++) {
          await stepAndRender(sess, 10, res);
          const onBridge = await sess.page.evaluate(() => {
            const s = window.__RTS__.getVisibleEntitiesSample?.(128);
            return (s?.units ?? []).filter((u) => u.kind === 1 && u.x >= 125 && u.x <= 133 && Math.abs(u.z - 128) <= 8);
          });
          if (onBridge.length >= 6) break;
        }

        const bridgeInfSample = await sess.page.evaluate(() => {
          const s = window.__RTS__.getVisibleEntitiesSample?.(128);
          return (s?.units ?? [])
            .filter((u) => u.kind === 1 && u.x >= 121 && u.x <= 135)
            .map((u) => ({ id: u.entityId, x: Number(u.x.toFixed(2)), y: Number(u.y.toFixed(2)), z: Number(u.z.toFixed(2)) }));
        });
        res.metrics.infantryOnBridge = bridgeInfSample;
        const dippedOnBridge = bridgeInfSample.filter((u) => u.x >= 125 && u.x <= 132 && u.y < 0.9);
        if (dippedOnBridge.length > 0) {
          addFinding(
            res,
            'P1',
            '@rust-sim',
            'P21_18_INFANTRY_BRIDGE_DIP',
            `${dippedOnBridge.length} Infantry on bridge deck dipped below deck height (y < 0.90): ${JSON.stringify(dippedOnBridge.slice(0, 3))}`
          );
        }

        const infClosePath = path.join(outDir, 'p21_infantry_bridge_closeup.png');
        const firstBuf = await sess.page.screenshot({ type: 'png' });
        saveScreenshot(firstBuf, infClosePath);
        res.screenshots.push(infClosePath);

        const burstFrames = [{ label: 't+0.00s', subtitle: `infOnBridge=${bridgeInfSample.length}`, buffer: firstBuf }];
        for (let f = 1; f < 6; f++) {
          await stepAndRender(sess, 3, res);
          const tel = await getPathingTelemetry(sess.page);
          burstFrames.push({
            label: `t+${(f * 0.15).toFixed(2)}s`,
            subtitle: `t#${tel?.tick ?? 0} fp:${tel?.footprintTerrainViolations ?? 0}/${tel?.footprintBuildingViolations ?? 0}`,
            buffer: await sess.page.screenshot({ type: 'png' }),
          });
        }
        const infBurstPath = path.join(outDir, 'p21_burst_infantry_bridge.png');
        await renderBurstStrip(browser, burstFrames, infBurstPath, {
          title: 'CHECK #18: Infantry Bridge Crossing (0.15s Close-Up Burst)',
          blind: false,
        });
        res.filmstrips.push(infBurstPath);

        const telBridge = await getPathingTelemetry(sess.page);
        auditPathingSample(telBridge, 'p21_infantry_bridge', res, {
          maxFootprintTerrainP0: 0,
          maxFootprintBuildingP0: 0,
        });

        // #19 & #20 Rock-Solid Entity-ID Control Groups + Double-Tap Camera Center!
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('bridge_pathing');
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(4);
        const owned0 = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
        const rearTanks = owned0.filter((u) => u.kind === UnitKind.Tank).slice(0, 6);
        const rc = {
          x: rearTanks.reduce((a, u) => a + u.x, 0) / Math.max(1, rearTanks.length),
          z: rearTanks.reduce((a, u) => a + u.z, 0) / Math.max(1, rearTanks.length),
        };
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(22, x, z), rc);
        await sess.waitFrames(3);

        // Box-select a subset of tanks -> Ctrl+1!
        await realDragBox(sess, 460, 240, 820, 480, 'left');
        const boundSel = await getSelectedSummary(sess.page);
        const boundIds = [...(boundSel?.entityIds ?? [])].sort((a, b) => a - b);
        await sess.page.keyboard.down('Control');
        await sess.page.keyboard.press('Digit1');
        await sess.page.keyboard.up('Control');
        await sess.waitFrames(2);

        // Step 70 ticks so front-line Infantry/Tanks die and trigger heavy SoA swap_remove compaction!
        await stepAndRender(sess, 70, res);

        // Clear selection & move camera far away
        await sess.page.keyboard.press('Escape');
        await sess.page.evaluate(() => window.__RTS__.setZoom(24, 30, 30));
        await sess.waitFrames(3);

        // Compute expected surviving entity IDs from boundIds
        const ownedAfterDeaths = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
        const liveMap = new Map(ownedAfterDeaths.map((u) => [u.entityId, u]));
        const expectedSurviving = boundIds.filter((id) => liveMap.has(id)).sort((a, b) => a - b);

        // Press Digit1 ONCE -> must select EXACT surviving entity IDs!
        await sess.page.keyboard.press('Digit1');
        await sess.waitFrames(3);
        const recalledSel = await getSelectedSummary(sess.page);
        const recalledIds = [...(recalledSel?.entityIds ?? [])].sort((a, b) => a - b);
        const exactMatch =
          expectedSurviving.length === recalledIds.length &&
          expectedSurviving.every((id, idx) => id === recalledIds[idx]);
        res.metrics.controlGroupRecall = {
          boundCount: boundIds.length,
          expectedSurviving,
          recalledIds,
          exactMatch,
        };
        if (boundIds.length === 0 || !exactMatch) {
          addFinding(
            res,
            'P0',
            '@web-frontend',
            'P21_19_CONTROL_GROUP_MISMATCH',
            `Ctrl+1 recall mismatch after SoA compaction! expected=${JSON.stringify(expectedSurviving)}, got=${JSON.stringify(recalledIds)}`
          );
        }

        // #20 Double-tap Digit1 within 150ms -> must center camera on group centroid!
        await sess.page.keyboard.press('Digit1');
        await new Promise((r) => setTimeout(r, 110));
        await sess.page.keyboard.press('Digit1');
        await sess.waitFrames(30); // let smooth camera lerp arrive
        const camAfterDbl = await sess.page.evaluate(() => window.__RTS__.getStatus());
        const survUnits = expectedSurviving.map((id) => liveMap.get(id)).filter(Boolean);
        const expCx = survUnits.reduce((a, u) => a + u.x, 0) / Math.max(1, survUnits.length);
        const expCz = survUnits.reduce((a, u) => a + u.z, 0) / Math.max(1, survUnits.length);
        const camDist = Math.hypot(camAfterDbl.cameraTargetX - expCx, camAfterDbl.cameraTargetZ - expCz);
        res.metrics.controlGroupDoubleTap = {
          expectedCentroid: { x: Number(expCx.toFixed(2)), z: Number(expCz.toFixed(2)) },
          cameraTarget: { x: Number(camAfterDbl.cameraTargetX.toFixed(2)), z: Number(camAfterDbl.cameraTargetZ.toFixed(2)) },
          camDist: Number(camDist.toFixed(2)),
        };
        if (survUnits.length > 0 && camDist > 4.0) {
          addFinding(
            res,
            'P1',
            '@web-frontend',
            'P21_20_DOUBLE_TAP_CENTER_FAILED',
            `Double-tapping '1' failed to center camera on group centroid (dist=${camDist.toFixed(2)} tiles > 4.0)`
          );
        }

        // #21 Order Lines Stability: no jumping when no commands given; steady when Move issued; cleared on Stop!
        await sess.page.keyboard.press('KeyX'); // Stop so no player order is active
        await stepAndRender(sess, 40, res);
        const linesWhileIdle = await sess.page.evaluate(() =>
          typeof window.__RTS__?.getActiveOrderLineCount === 'function'
            ? window.__RTS__.getActiveOrderLineCount()
            : null
        );
        // Step another 40 ticks with NO commands -> must remain 0!
        await stepAndRender(sess, 40, res);
        const linesWhileIdle2 = await sess.page.evaluate(() =>
          typeof window.__RTS__?.getActiveOrderLineCount === 'function'
            ? window.__RTS__.getActiveOrderLineCount()
            : null
        );
        // Issue ONE explicit RMB Move order
        await realClickScreen(sess, 780, 320, 'right');
        await sess.waitFrames(3);
        const linesAfterMove1 = await sess.page.evaluate(() =>
          typeof window.__RTS__?.getActiveOrderLineCount === 'function'
            ? window.__RTS__.getActiveOrderLineCount()
            : null
        );
        const orderLineShot = path.join(outDir, 'p21_order_lines_steady.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), orderLineShot);
        res.screenshots.push(orderLineShot);
        await stepAndRender(sess, 20, res);
        const linesAfterMove2 = await sess.page.evaluate(() =>
          typeof window.__RTS__?.getActiveOrderLineCount === 'function'
            ? window.__RTS__.getActiveOrderLineCount()
            : null
        );
        await sess.page.keyboard.press('KeyX'); // Stop -> clears lines
        await sess.waitFrames(3);
        const linesAfterStop = await sess.page.evaluate(() =>
          typeof window.__RTS__?.getActiveOrderLineCount === 'function'
            ? window.__RTS__.getActiveOrderLineCount()
            : null
        );
        res.metrics.orderLines = {
          idleCount1: linesWhileIdle,
          idleCount2: linesWhileIdle2,
          move1Count: linesAfterMove1,
          move2Count: linesAfterMove2,
          stopCount: linesAfterStop,
        };
        if (linesWhileIdle !== null && (linesWhileIdle > 0 || linesWhileIdle2 > 0)) {
          addFinding(res, 'P1', '@web-frontend', 'P21_21_IDLE_ORDER_LINES', `Found stray order lines while idle with no commands (t+40=${linesWhileIdle}, t+80=${linesWhileIdle2})`);
        }
        if (linesAfterMove1 !== null && linesAfterMove1 === 0) {
          addFinding(res, 'P1', '@web-frontend', 'P21_21_MOVE_NO_ORDER_LINE', `Explicit RMB Move did not produce active order lines (count=0)`);
        }
        if (linesAfterStop !== null && linesAfterStop > 0) {
          addFinding(res, 'P1', '@web-frontend', 'P21_21_STOP_ORDER_LINES', `Order lines did not clear on [X] Stop (${linesAfterStop} remaining)`);
        }

        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }

    // =========================================================================
    // CHECK 4: 1920x1080 Minimal HUD Audit (#2-5, #11-13)
    // =========================================================================
    {
      const vp = { width: 1920, height: 1080 };
      const res = createSliceResult('p21_minimal_hud_1920x1080', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);
        res.metrics.hudCheck = await verifyMinimalHudAndStability(sess, outDir, '1920x1080', res);
        res.metrics.hudAudit = await auditHudLayout(sess, '1920x1080', res);
        const shot = path.join(outDir, 'p21_minimal_hud_1920x1080.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), shot);
        res.screenshots.push(shot);
        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }
  } finally {
    await browser.close();
    await preview.stop();
  }

  let p0 = 0;
  let p1 = 0;
  for (const r of results) {
    for (const f of r.findings) {
      if (f.severity === 'P0') p0++;
      else if (f.severity === 'P1') p1++;
    }
  }

  const report = { generatedAt: new Date().toISOString(), outDir, summary: { p0, p1, allGreen: p0 === 0 && p1 === 0 }, results };
  fs.writeFileSync(path.join(outDir, 'polish21_report.json'), JSON.stringify(report, null, 2));

  console.log('\n=== POLISH-21 VERIFICATION SUMMARY ===');
  console.log(`Checks: ${results.filter((r) => r.passed).length}/${results.length} passed | P0=${p0} | P1=${p1}`);
  for (const r of results) {
    console.log(`- [${r.passed ? 'PASS' : 'FAIL'}] ${r.sliceId} (${r.viewport}): findings=${r.findings.length}`);
    for (const f of r.findings) {
      console.log(`    ${f.severity} (${f.owner}) [${f.code}]: ${f.message}`);
    }
  }
  console.log(`Report: ${path.join(outDir, 'polish21_report.json')}`);
  process.exit(p0 === 0 && p1 === 0 ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
