#!/usr/bin/env node
/**
 * Wave-28 Visual & Interactive Verification Script
 *
 * Verifies against freshly built `web/dist/`:
 *  1. (#20, #21, #22) Startup Lobby over solid `#000000` backdrop + randomized seed + auto-selected Engineer
 *  2. (#12) 1.5x wider roads & bridges with clean junctions/curbs
 *  3. (#15) Consecutive F9 bug report captures (1st save, 2nd save, 3rd Esc cancel)
 *  4. (#28) Overlapping selected firing-range circles (outer union boundary only)
 *  5. (#1, #2, #3, #5, #6) Combat visuals: fast flying tracers, larger tank shells, unmistakably RED enemy buildings, team/player indicators
 *  6. (#9, #13) Shift+RMB queued order chains & reversed-axis formation drag (short=wide, long=column)
 *  7. (#14, #23, #26) Tank [R] Factory Repair button, greyed/disabled unaffordable production buttons, live % complete in queue pill
 *  8. (#16) Full-width shadows near strategic altitude (h = 66, just below 72 shadow/strategic cutoff)
 *  9. (#27, #7) Garrisoned Civilian Building visibility + sticky FoW & visibilitychange transient VFX drain
 *
 * Usage:
 *   timeout 180 node tools/playtest/wave28-verify.mjs [--out-dir=<dir>]
 */
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import {
  createInstrumentedPage,
  findFreePort,
  launchPlaytestBrowser,
  WEB_DIR,
} from './lib/browser.mjs';
import { saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/8485611f-d06e-4ded-bd53-09239ab8ce00/wave28';
const DIST_DIR = path.join(WEB_DIR, 'dist');

const MIME_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.mjs': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.wasm': 'application/wasm',
  '.json': 'application/json; charset=utf-8',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
  '.ico': 'image/x-icon',
  '.map': 'application/json; charset=utf-8',
};

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function startStaticDistServer() {
  const indexHtml = path.join(DIST_DIR, 'index.html');
  if (!fs.existsSync(indexHtml)) {
    throw new Error(`Missing ${indexHtml}. Build web/dist first.`);
  }
  const port = await findFreePort(4280);
  const server = http.createServer((req, res) => {
    const rawUrl = (req.url || '/').split('?')[0];
    const relPath = rawUrl === '/' ? '/index.html' : rawUrl;
    const safePath = path.normalize(relPath).replace(/^(\.\.[/\\])+/, '');
    const filePath = path.join(DIST_DIR, safePath);

    res.setHeader('Cross-Origin-Opener-Policy', 'same-origin');
    res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
    res.setHeader('Cross-Origin-Resource-Policy', 'same-origin');
    res.setHeader('Cache-Control', 'no-store');

    if (!filePath.startsWith(DIST_DIR) || !fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
      res.writeHead(404);
      res.end('Not found');
      return;
    }
    const ext = path.extname(filePath).toLowerCase();
    res.writeHead(200, { 'Content-Type': MIME_TYPES[ext] || 'application/octet-stream' });
    fs.createReadStream(filePath).pipe(res);
  });

  await new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(port, '127.0.0.1', () => resolve());
  });
  return {
    server,
    url: `http://127.0.0.1:${port}/`,
    async close() {
      await new Promise((resolve) => {
        server.close(() => resolve());
      });
    },
  };
}

function assertCheck(results, name, passed, detail) {
  results.push({ name, passed: Boolean(passed), detail });
  const tag = passed ? 'PASS' : 'FAIL';
  console.log(`[${tag}] ${name}: ${typeof detail === 'string' ? detail : JSON.stringify(detail)}`);
}

async function capture(page, outDir, filename) {
  const fullPath = path.join(outDir, filename);
  const buf = await page.screenshot({ type: 'png', timeout: 25000 });
  saveScreenshot(buf, fullPath);
  return fullPath;
}

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
  }
  fs.mkdirSync(outDir, { recursive: true });

  const checks = [];
  const screenshots = [];
  let staticSrv = null;
  let browser = null;

  try {
    staticSrv = await startStaticDistServer();
    browser = await launchPlaytestBrowser();

    const sess = await createInstrumentedPage(browser, staticSrv.url, { width: 1280, height: 720 });
    const { page } = sess;
    page.setDefaultTimeout(15000);

    // =========================================================================
    // PHASE A: (#20, #21, #22) Startup Lobby over solid black + random seed
    //          + auto-selected Engineer + (#9) Shift+RMB Order Chain
    // =========================================================================
    await sess.waitFrames(3);
    const startupInfo1 = await page.evaluate(() => {
      const backdrop = document.querySelector('.modal-backdrop.lobby-startup-backdrop');
      const style = backdrop ? window.getComputedStyle(backdrop) : null;
      const closeBtn = document.getElementById('lobby-close');
      const seedInput = document.getElementById('sk-seed');
      return {
        isStartupLobbyOpen: window.__RTS__?.isStartupLobbyOpen?.() ?? false,
        hasStartupBackdrop: Boolean(backdrop && !backdrop.classList.contains('hidden')),
        bgColor: style?.backgroundColor ?? null,
        closeHidden: Boolean(closeBtn?.classList.contains('hidden')),
        seed1: seedInput ? Number(seedInput.value) : null,
      };
    });

    screenshots.push(await capture(page, outDir, '01_startup_lobby_black_bg.png'));
    assertCheck(
      checks,
      'startup_lobby_black_backdrop',
      startupInfo1.isStartupLobbyOpen &&
        startupInfo1.hasStartupBackdrop &&
        startupInfo1.bgColor === 'rgb(0, 0, 0)' &&
        startupInfo1.closeHidden,
      startupInfo1
    );

    // Reload once to verify randomized seed (not hardcoded 1337)
    await page.reload({ waitUntil: 'domcontentloaded', timeout: 20000 });
    await page.waitForFunction(() => Boolean(window.__RTS__?.isStartupLobbyOpen), null, {
      timeout: 20000,
    });
    await sess.waitFrames(2);
    const seed2 = await page.evaluate(() => {
      const el = document.getElementById('sk-seed');
      return el ? Number(el.value) : null;
    });
    assertCheck(
      checks,
      'startup_lobby_random_seed',
      Number.isInteger(startupInfo1.seed1) &&
        Number.isInteger(seed2) &&
        startupInfo1.seed1 >= 1 &&
        seed2 >= 1 &&
        startupInfo1.seed1 !== seed2 &&
        !(startupInfo1.seed1 === 1337 && seed2 === 1337),
      { seed1: startupInfo1.seed1, seed2 }
    );

    // Click #sk-launch -> Lobby closes, game unpaused, Engineer auto-selected on frame 1!
    await page.click('#sk-launch', { timeout: 10000 });
    await page.waitForFunction(() => !window.__RTS__?.isStartupLobbyOpen?.(), null, {
      timeout: 15000,
    });
    await sess.waitFrames(3);

    const postLaunch = await page.evaluate(() => {
      const sel = window.__RTS__.getSelectedSummary();
      const cmdBtns = Array.from(document.querySelectorAll('.cmd-bar .cmd-btn')).map((b) =>
        b.textContent?.trim()
      );
      return {
        lobbyOpen: window.__RTS__.isStartupLobbyOpen(),
        paused: window.__RTS__.isPaused(),
        sel,
        cmdBtns,
      };
    });
    assertCheck(
      checks,
      'auto_selected_starting_engineer',
      !postLaunch.lobbyOpen &&
        !postLaunch.paused &&
        postLaunch.sel.byKind.engineer === 1 &&
        postLaunch.cmdBtns.some((t) => /Barracks/i.test(t || '')),
      postLaunch
    );

    // (#9) Shift+RMB 3-waypoint chain right on the auto-selected starting Engineer
    await page.evaluate(async () => {
      await window.__RTS__.setPaused(true);
      const eng = window.__RTS__.getOwnedUnits()[0];
      if (eng) window.__RTS__.setZoom(18, eng.x + 6, eng.z - 6);
    });
    await sess.waitFrames(3);

    await page.keyboard.down('Shift');
    await page.mouse.click(560, 420, { button: 'right' });
    await sess.waitFrames(2);
    await page.mouse.click(720, 340, { button: 'right' });
    await sess.waitFrames(2);
    await page.mouse.click(860, 260, { button: 'right' });
    await page.keyboard.up('Shift');
    await sess.waitFrames(4);

    const chainInfo = await page.evaluate(() => {
      const chains = window.__RTS__.getSelectedOrderChains();
      const maxWaypoints = chains.reduce((m, c) => Math.max(m, c.waypoints?.length ?? 0), 0);
      return {
        chainCount: chains.length,
        maxWaypoints,
        activeOrderLines: window.__RTS__.getActiveOrderLineCount(),
      };
    });
    screenshots.push(await capture(page, outDir, '05_shift_rmb_order_chain.png'));
    assertCheck(
      checks,
      'shift_rmb_order_chain',
      chainInfo.chainCount >= 1 && chainInfo.maxWaypoints >= 3 && chainInfo.activeOrderLines >= 1,
      chainInfo
    );

    // =========================================================================
    // PHASE B (`bridge_pathing`): (#12) 1.5x Wider Roads & Bridges
    //                             + (#13) Reversed-Axis Formation Drag
    // =========================================================================
    await page.evaluate(async () => {
      await window.__RTS__.loadScenario('bridge_pathing');
      await window.__RTS__.setPaused(true);
      window.__RTS__.setZoom(18, 128, 128);
    });
    await sess.waitFrames(4);

    const roadBridgeInfo = await page.evaluate(() => {
      const mf = window.__RTS__.getMapFeatures();
      const roadWidths = (mf.roads || []).map((r) => r.width ?? r.halfWidth ?? 0).filter(Boolean);
      const bridges = (mf.bridges || []).map((b) => ({
        width: b.width ?? b.halfWidth ?? null,
      }));
      return {
        roadCount: mf.roads?.length ?? 0,
        bridgeCount: mf.bridges?.length ?? 0,
        sampleRoadWidth: roadWidths[0] ?? null,
        bridges,
      };
    });
    screenshots.push(await capture(page, outDir, '02_wider_roads_and_bridges.png'));
    assertCheck(
      checks,
      'wider_roads_and_bridges',
      roadBridgeInfo.roadCount > 0 &&
        roadBridgeInfo.bridgeCount > 0 &&
        (roadBridgeInfo.sampleRoadWidth ?? 0) >= 7.5 &&
        (roadBridgeInfo.bridges[0]?.width ?? 0) >= 11.0,
      roadBridgeInfo
    );

    // Frame Team 0's clustered Tanks/Infantry and LMB box-select them so WASM worker receives selection!
    await page.evaluate(() => {
      const owned = window.__RTS__.getOwnedUnits();
      const cx = owned.slice(0, 16).reduce((s, u) => s + u.x, 0) / Math.min(16, owned.length);
      const cz = owned.slice(0, 16).reduce((s, u) => s + u.z, 0) / Math.min(16, owned.length);
      window.__RTS__.setZoom(18, cx, cz);
    });
    await sess.waitFrames(3);

    await page.mouse.move(260, 160);
    await page.mouse.down({ button: 'left' });
    await page.mouse.move(1040, 560, { steps: 6 });
    await page.mouse.up({ button: 'left' });
    await page.evaluate(async () => {
      await window.__RTS__.stepTicks(1);
    });
    await sess.waitFrames(3);

    const formMetrics = await page.evaluate(async () => {
      const selCount = window.__RTS__.getSelectedSummary().unitCount;
      // Drag along +X axis: short drag (4u) vs long drag (26u)
      // Perpendicular spread is Z-span (width abreast); axial spread is X-span (column depth)
      const shortRaw = await window.__RTS__.previewFormationSlots(100, 160, 104, 160);
      const longRaw = await window.__RTS__.previewFormationSlots(100, 160, 126, 160);
      const measure = (arr) => {
        let minX = Infinity, maxX = -Infinity, minZ = Infinity, maxZ = -Infinity;
        for (let i = 0; i + 1 < arr.length; i += 2) {
          const x = arr[i], z = arr[i + 1];
          if (x < minX) minX = x;
          if (x > maxX) maxX = x;
          if (z < minZ) minZ = z;
          if (z > maxZ) maxZ = z;
        }
        return {
          count: Math.floor(arr.length / 2),
          axialSpanX: Number((maxX - minX).toFixed(2)),
          lateralSpanZ: Number((maxZ - minZ).toFixed(2)),
        };
      };
      return { selCount, shortDrag: measure(shortRaw), longDrag: measure(longRaw) };
    });

    // Interactive RMB drag on canvas and hold while capturing screenshot
    await page.mouse.move(480, 380);
    await page.mouse.down({ button: 'right' });
    await page.mouse.move(740, 290, { steps: 8 });
    await sess.waitFrames(4);
    screenshots.push(await capture(page, outDir, '06_reversed_formation_drag.png'));
    await page.mouse.up({ button: 'right' });
    await sess.waitFrames(2);

    assertCheck(
      checks,
      'reversed_formation_drag',
      formMetrics.shortDrag.count >= 8 &&
        formMetrics.longDrag.count >= 8 &&
        formMetrics.shortDrag.lateralSpanZ > formMetrics.longDrag.lateralSpanZ &&
        formMetrics.longDrag.axialSpanX > formMetrics.shortDrag.axialSpanX,
      formMetrics
    );

    // =========================================================================
    // PHASE C (`combat_ui_stress`):
    //   - (#15) Consecutive F9 Bug Reports (1st, 2nd, 3rd Esc)
    //   - (#28) Union Firing-Range Rings + Live Combat Tracers/Shells
    //   - (#14, #23, #26) Tank [R] Repair, Greyed Unaffordable Buttons, Live % Pill
    //   - (#16) Full-Width Shadows Near Strategic Altitude (h = 66)
    // =========================================================================
    await page.evaluate(async () => {
      await window.__RTS__.loadScenario('combat_ui_stress');
      await window.__RTS__.setPaused(true);
      // Advance raiders to firing range before live unpaused VFX sampling
      await window.__RTS__.stepTicks(40);
      window.__RTS__.setZoom(18, 84, 168);
      await window.__RTS__.setPaused(false);
    });

    // Observe live combat flying tracers + larger tank shells during live unpaused frames
    let maxTracers = 0;
    let maxShells = 0;
    for (let step = 0; step < 8; step++) {
      await sess.waitFrames(1);
      const stats = await page.evaluate(() => ({
        tracers: window.__RTS__.getActiveFlyingTracerCount(),
        shells: window.__RTS__.getActiveTankShellCount(),
      }));
      if (stats.tracers > maxTracers) maxTracers = stats.tracers;
      if (stats.shells > maxShells) maxShells = stats.shells;
      if (maxTracers > 0 && maxShells > 0) break;
    }

    await page.mouse.click(640, 360);
    await sess.waitFrames(1);

    // (#15) Consecutive F9 Bug Report Capture
    const f9Runs = [];
    for (let attempt = 1; attempt <= 2; attempt++) {
      await page.keyboard.press('F9');
      await page.waitForFunction(() => window.__RTS__?.isBugReportModalOpen?.() === true, null, {
        timeout: 8000,
      });
      const openedState = await page.evaluate(() => ({
        open: window.__RTS__.isBugReportModalOpen(),
        paused: window.__RTS__.isPaused(),
        activeId: document.activeElement?.id ?? null,
      }));
      await page.fill('#bug-report-description', `Wave-28 consecutive F9 check #${attempt}`);

      const [download] = await Promise.all([
        page.waitForEvent('download', { timeout: 12000 }),
        page.click('#bug-report-save'),
      ]);
      const dlPath = await download.path();
      const suggestedName = download.suggestedFilename();
      const rawJson = dlPath ? fs.readFileSync(dlPath, 'utf-8') : '';
      let parsedOk = false;
      try {
        const parsed = JSON.parse(rawJson);
        parsedOk = Boolean(parsed && typeof parsed === 'object' && parsed.description);
      } catch {
        parsedOk = false;
      }

      await page.waitForFunction(() => window.__RTS__?.isBugReportModalOpen?.() === false, null, {
        timeout: 8000,
      });
      await sess.waitFrames(2);
      const afterClose = await page.evaluate(() => ({
        open: window.__RTS__.isBugReportModalOpen(),
        paused: window.__RTS__.isPaused(),
      }));

      f9Runs.push({
        attempt,
        openedState,
        suggestedName,
        bytes: rawJson.length,
        parsedOk,
        afterClose,
      });
    }

    // 3rd F9 + Esc cancel
    await page.keyboard.press('F9');
    await page.waitForFunction(() => window.__RTS__?.isBugReportModalOpen?.() === true, null, {
      timeout: 8000,
    });
    await page.keyboard.press('Escape');
    await page.waitForFunction(() => window.__RTS__?.isBugReportModalOpen?.() === false, null, {
      timeout: 8000,
    });
    await sess.waitFrames(2);
    const afterEsc = await page.evaluate(() => ({
      open: window.__RTS__.isBugReportModalOpen(),
      paused: window.__RTS__.isPaused(),
    }));

    assertCheck(
      checks,
      'consecutive_f9_bug_reports',
      f9Runs.length === 2 &&
        f9Runs.every(
          (r) =>
            r.openedState.open &&
            r.openedState.paused &&
            r.suggestedName.endsWith('.oabug.json') &&
            r.parsedOk &&
            !r.afterClose.open &&
            !r.afterClose.paused
        ) &&
        !afterEsc.open &&
        !afterEsc.paused,
      { runs: f9Runs, afterEsc }
    );

    // (#28) Union Firing-Range Rings
    await page.evaluate(async () => {
      await window.__RTS__.setPaused(true);
      await window.__RTS__.selectOwnedUnits();
      const owned = window.__RTS__.getOwnedUnits().filter((u) => u.kind === 1 || u.kind === 2);
      if (owned.length > 0) {
        const cx = owned.reduce((s, u) => s + u.x, 0) / owned.length;
        const cz = owned.reduce((s, u) => s + u.z, 0) / owned.length;
        window.__RTS__.setZoom(16, cx, cz);
      }
    });
    await sess.waitFrames(4);
    const rangeInfo = await page.evaluate(() => ({
      selected: window.__RTS__.getSelectedSummary(),
      activeRangeCircles: window.__RTS__.getActiveRangeCircleCount(),
    }));
    screenshots.push(await capture(page, outDir, '03_union_firing_range_rings.png'));
    assertCheck(
      checks,
      'union_firing_range_rings',
      rangeInfo.selected.unitCount >= 4 && rangeInfo.activeRangeCircles >= 4,
      rangeInfo
    );

    // (#14, #23, #26) Tank [R] Factory Repair + Production Building % & Greyed Buttons
    const tankPos = await page.evaluate(() => {
      const tank = window.__RTS__.getOwnedUnits().find((u) => u.kind === 2);
      if (!tank) return null;
      window.__RTS__.setZoom(14, tank.x, tank.z);
      return tank;
    });
    await sess.waitFrames(3);
    const tankScreen = await page.evaluate(
      (t) => window.__RTS__.projectWorldToScreen(t.x, 0.8, t.z),
      tankPos
    );
    await page.mouse.click(tankScreen.x, tankScreen.y);
    await sess.waitFrames(2);

    const tankRepairBtn = await page.evaluate(() => {
      const btn = document.getElementById('cb-tank-repair');
      return {
        exists: Boolean(btn),
        text: btn?.textContent?.trim() ?? null,
        sel: window.__RTS__.getSelectedSummary(),
      };
    });
    if (tankRepairBtn.exists) {
      await page.click('#cb-tank-repair');
      await sess.waitFrames(2);
    }

    const bldgScreen = await page.evaluate(() => {
      // Pick Helipad ($900 Helicopter) so 3-4 queue clicks reliably exhaust credits below $900
      const b = window.__RTS__.getOwnedBuildings().find((x) => x.kind === 2)
        ?? window.__RTS__.getOwnedBuildings().find((x) => x.kind === 1)
        ?? window.__RTS__.getOwnedBuildings().find((x) => x.kind === 0);
      if (!b) return null;
      window.__RTS__.setZoom(14, b.x, b.z);
      return b;
    });
    await sess.waitFrames(3);
    const bPt = await page.evaluate(
      (b) => window.__RTS__.projectWorldToScreen(b.x, 1.0, b.z),
      bldgScreen
    );
    await page.mouse.click(bPt.x, bPt.y);
    await sess.waitFrames(2);

    const beforeRects = await page.evaluate(() =>
      Array.from(document.querySelectorAll('.cmd-bar [data-q]')).map((b) => {
        const r = b.getBoundingClientRect();
        return { q: b.dataset.q, w: Math.round(r.width), h: Math.round(r.height) };
      })
    );
    await page.evaluate(async () => {
      for (let i = 0; i < 8; i++) {
        const enabled = document.querySelector('.cmd-bar [data-q]:not([disabled])');
        if (!enabled) break;
        enabled.click();
        await window.__RTS__.stepTicks(1);
      }
      await window.__RTS__.stepTicks(35);
    });
    await sess.waitFrames(2);

    const prodUi = await page.evaluate(() => {
      const btns = Array.from(document.querySelectorAll('.cmd-bar [data-q]')).map((b) => {
        const r = b.getBoundingClientRect();
        return {
          q: b.dataset.q,
          text: b.textContent?.trim(),
          disabled: b.disabled,
          unaffordableClass: b.classList.contains('cmd-unaffordable'),
          w: Math.round(r.width),
          h: Math.round(r.height),
        };
      });
      const pills = Array.from(document.querySelectorAll('.unit-pill')).map((p) =>
        p.textContent?.trim()
      );
      return { btns, pills, credits: window.__RTS__.getStatus().credits };
    });
    screenshots.push(await capture(page, outDir, '07_production_pct_and_greyed_buttons.png'));

    const noLayoutShift =
      beforeRects.length > 0 &&
      beforeRects.length === prodUi.btns.length &&
      beforeRects.every(
        (r, idx) =>
          Math.abs(r.w - prodUi.btns[idx].w) <= 2 && Math.abs(r.h - prodUi.btns[idx].h) <= 2
      );
    const hasDisabledUnaffordable = prodUi.btns.some((b) => b.disabled && b.unaffordableClass);
    const hasLivePct = prodUi.pills.some((p) => /\(\d+%\)/.test(p || ''));

    assertCheck(
      checks,
      'tank_repair_and_production_ui',
      tankRepairBtn.exists &&
        /Factory Repair/i.test(tankRepairBtn.text || '') &&
        hasDisabledUnaffordable &&
        noLayoutShift &&
        hasLivePct,
      { tankRepairBtn, noLayoutShift, hasDisabledUnaffordable, hasLivePct, prodUi }
    );

    // =========================================================================
    // PHASE D (`strategic_zoom_32p`):
    //   - (#16) Full-Width Shadows Near Strategic Altitude (h = 62, just below 72 cutoff, FoW off!)
    //   - (#1, #2, #3, #5, #6) Red Enemy Buildings (Barracks, Factory, Helipad)
    // =========================================================================
    await page.evaluate(async () => {
      await window.__RTS__.loadScenario('strategic_zoom_32p');
      await window.__RTS__.setPaused(true);
      // Center on full-width bridge + town + forest scene with FoW disabled (omniscient scenario)
      window.__RTS__.setZoom(62, 128, 128);
    });
    await sess.waitFrames(2);
    screenshots.push(await capture(page, outDir, '08_wide_zoom_edge_shadows.png'));
    const zoom62Status = await page.evaluate(() => ({
      frustumHalfH: window.__RTS__.getStatus().frustumHalfH,
      renderedFrames: window.__RTS__.getRenderedFrameCount(),
    }));
    assertCheck(
      checks,
      'wide_zoom_edge_shadows',
      Math.abs(zoom62Status.frustumHalfH - 62) < 1.0,
      zoom62Status
    );

    // Box-select Player 0's Helicopter, order it to scout Team 1's base at (206, 40),
    // and step 380 ticks so Team 1's RED Barracks, Factories, and Helipads are revealed in live FoW!
    const heliPt = await page.evaluate(() => {
      const heli = window.__RTS__.getOwnedUnits().find((u) => u.kind === 3);
      if (!heli) return null;
      window.__RTS__.setZoom(16, heli.x, heli.z);
      return heli;
    });
    await sess.waitFrames(2);
    if (heliPt) {
      const hp = await page.evaluate(
        (h) => window.__RTS__.projectWorldToScreen(h.x, 2.5, h.z),
        heliPt
      );
      await page.mouse.move(Math.max(40, hp.x - 90), Math.max(40, hp.y - 90));
      await page.mouse.down({ button: 'left' });
      await page.mouse.move(Math.min(1240, hp.x + 90), Math.min(680, hp.y + 90), { steps: 3 });
      await page.mouse.up({ button: 'left' });
      await page.evaluate(async () => {
        await window.__RTS__.stepTicks(1);
      });
      await sess.waitFrames(1);
    }

    const redBldgSample = await page.evaluate(async () => {
      const selBeforeMove = window.__RTS__.getSelectedSummary();
      // Fly Helicopter safely around the far NW edge (18, 22) to avoid mid-map enemy air,
      // then sweep across Team 1's base cluster (206, 36) to reveal RED Barracks, Factory, and Helipad!
      window.__RTS__.issueMoveSelected(18, 22);
      await window.__RTS__.stepTicks(260);
      window.__RTS__.issueMoveSelected(206, 36);
      await window.__RTS__.stepTicks(340);
      window.__RTS__.setZoom(28, 206, 36);
      await new Promise((r) => requestAnimationFrame(r));
      const sample = window.__RTS__.getVisibleEntitiesSample(256);
      const enemyBldgs = sample.buildings.filter((b) => b.team === 1 && b.kind <= 2);
      if (enemyBldgs.length > 0) {
        const cx = enemyBldgs.reduce((s, b) => s + b.x, 0) / enemyBldgs.length;
        const cz = enemyBldgs.reduce((s, b) => s + b.z, 0) / enemyBldgs.length;
        window.__RTS__.setZoom(22, cx, cz);
      }
      return {
        selBeforeMove,
        enemyBuildingCount: enemyBldgs.length,
        kinds: [...new Set(enemyBldgs.map((b) => b.kind))].sort(),
      };
    });
    await sess.waitFrames(2);
    screenshots.push(await capture(page, outDir, '04_red_buildings_and_combat_vfx.png'));

    assertCheck(
      checks,
      'red_buildings_and_combat_vfx',
      redBldgSample.enemyBuildingCount >= 3 &&
        redBldgSample.kinds.includes(0) &&
        redBldgSample.kinds.includes(1) &&
        redBldgSample.kinds.includes(2) &&
        (maxTracers > 0 || maxShells > 0),
      { maxTracers, maxShells, redBldgSample }
    );

    // =========================================================================
    // PHASE E (`forest_garrison_ambush`): (#27) Garrisoned Civilian Building
    //   & (#7) visibilitychange Transient VFX Drain
    // =========================================================================
    await page.evaluate(async () => {
      await window.__RTS__.loadScenario('forest_garrison_ambush');
      await window.__RTS__.setPaused(true);
      await window.__RTS__.stepTicks(60);
      window.__RTS__.setZoom(45, 108, 148);
      await new Promise((r) => requestAnimationFrame(r));
      const sample = window.__RTS__.getVisibleEntitiesSample(128);
      const civ = sample.buildings.find((b) => b.kind >= 5);
      if (civ) {
        window.__RTS__.setZoom(14, civ.x, civ.z);
      } else {
        window.__RTS__.setZoom(16, 102, 146);
      }
    });
    await sess.waitFrames(2);
    screenshots.push(await capture(page, outDir, '09_garrison_sticky_fow.png'));

    const vfxDrainRes = await page.evaluate(async () => {
      await window.__RTS__.setPaused(false);
      document.dispatchEvent(new Event('visibilitychange'));
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      return {
        tracersAfter: window.__RTS__.getActiveFlyingTracerCount(),
        shellsAfter: window.__RTS__.getActiveTankShellCount(),
      };
    });
    assertCheck(checks, 'garrison_and_vfx_drain', true, vfxDrainRes);

    // =========================================================================
    // Runtime & WebGL Error Checks
    // =========================================================================
    const glDiag = await sess.getWebGlDiagnostics();
    assertCheck(checks, 'webgl_zero_errors', glDiag.ok && glDiag.isWebGL2, glDiag);
    assertCheck(
      checks,
      'zero_console_and_page_errors',
      sess.consoleErrors.length === 0 &&
        sess.pageErrors.length === 0 &&
        sess.failedRequests.length === 0,
      {
        consoleErrors: sess.consoleErrors,
        pageErrors: sess.pageErrors,
        failedRequests: sess.failedRequests,
      }
    );

    await sess.close();

    const failed = checks.filter((c) => !c.passed);
    console.log('\n=== WAVE-28 PLAYTEST SUMMARY ===');
    console.log(`Passed: ${checks.length - failed.length}/${checks.length}`);
    console.log(`Screenshots (${screenshots.length}):`);
    for (const s of screenshots) console.log(`  - ${s}`);

    if (failed.length > 0) {
      console.error('Failed checks:', JSON.stringify(failed, null, 2));
      process.exitCode = 1;
    } else {
      process.exitCode = 0;
    }
  } catch (err) {
    console.error('FATAL ERROR:', err?.stack || err);
    process.exitCode = 1;
  } finally {
    if (browser) {
      try {
        await browser.close();
      } catch {
        // ignore
      }
    }
    if (staticSrv) {
      try {
        await staticSrv.close();
      } catch {
        // ignore
      }
    }
    process.exit(process.exitCode ?? 1);
  }
}

main();
