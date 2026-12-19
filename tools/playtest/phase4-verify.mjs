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
  auditHudLayout,
  auditPathingSample,
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
  getPathingTelemetry,
  projectWorld,
  realClickScreen,
  realDragBox,
  setPaused,
  stepAndRender,
} from './lib/checks.mjs';
import { renderBurstStrip, renderFilmstrip, saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/phase4_r1';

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
    // CHECK 1: Phase 4 Combat VFX, Craters, Explosions, Tank Recoil & 0.15s Burst
    // =========================================================================
    {
      const vp = { width: 1280, height: 720 };
      const res = createSliceResult('p4_combat_vfx_craters', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('bridge_pathing');
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(18, 128, 128);
        });
        await sess.waitFrames(4);

        // Advance into peak bridge tank/infantry combat so shells, tracers, explosions & craters are visible!
        await stepAndRender(sess, 65, res);
        const burstFrames = [];
        for (let f = 0; f < 6; f++) {
          if (f > 0) await stepAndRender(sess, 3, res);
          const tel = await getPathingTelemetry(sess.page);
          const buf = await sess.page.screenshot({ type: 'png' });
          if (f === 2) {
            const closePath = path.join(outDir, 'p4_combat_closeup_vfx.png');
            saveScreenshot(buf, closePath);
            res.screenshots.push(closePath);
          }
          burstFrames.push({
            label: `t+${(f * 0.15).toFixed(2)}s`,
            subtitle: `t#${tel?.tick ?? 0} fp:${tel?.footprintTerrainViolations ?? 0}/${tel?.footprintBuildingViolations ?? 0} gOv:${tel?.groundOverlapPairs ?? 0}`,
            buffer: buf,
          });
        }
        const burstPath = path.join(outDir, 'p4_burst_combat_vfx.png');
        await renderBurstStrip(browser, burstFrames, burstPath, {
          title: 'PHASE 4: Combat VFX, Muzzle Flashes, Explosions & Scorch Craters (0.15s Burst)',
          blind: false,
        });
        res.filmstrips.push(burstPath);

        const tel = await getPathingTelemetry(sess.page);
        auditPathingSample(tel, 'p4_combat_vfx_craters', res, {
          maxFootprintTerrainP0: 0,
          maxFootprintBuildingP0: 0,
        });
        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }

    // =========================================================================
    // CHECK 2: Upgraded Units, Buildings, Engineer Weld Sparks, Helicopters + Urban Siege Rubble
    // =========================================================================
    {
      const vp = { width: 1280, height: 720 };
      const res = createSliceResult('p4_art_buildings_sparks_rubble', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);

        // 2A. Base structures + Helicopters + Engineer welding sparks!
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('combat_ui_stress');
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(4);
        const bldgs = await sess.page.evaluate(() => window.__RTS__.getOwnedBuildings());
        const fac = bldgs.find((b) => b.kind === BuildingKind.Factory) ?? bldgs[0];
        if (fac) {
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(18, x + 5, z - 2), fac);
          await sess.waitFrames(3);
        }
        // Step 20 ticks so Engineer actively repairs damaged Factory (weld sparks!) and Helis tilt/fire!
        await stepAndRender(sess, 20, res);
        const baseShot = path.join(outDir, 'p4_base_units_weld_sparks.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), baseShot);
        res.screenshots.push(baseShot);

        // 2B. Urban siege -> Civilian Block collapse -> persistent rubble pile + craters!
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('forest_garrison_ambush');
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(18, 114, 134);
        });
        await sess.waitFrames(4);
        const siegeFrames = [];
        siegeFrames.push({
          label: 'Before Collapse',
          subtitle: 'Garrisoned Civilian Block',
          buffer: await sess.page.screenshot({ type: 'png' }),
        });
        await stepAndRender(sess, 100, res);
        siegeFrames.push({
          label: 'Under Siege (+5s)',
          subtitle: 'Tank shells, craters & smoke',
          buffer: await sess.page.screenshot({ type: 'png' }),
        });
        await stepAndRender(sess, 110, res);
        const rubbleBuf = await sess.page.screenshot({ type: 'png' });
        const rubbleShot = path.join(outDir, 'p4_urban_siege_rubble.png');
        saveScreenshot(rubbleBuf, rubbleShot);
        res.screenshots.push(rubbleShot);
        siegeFrames.push({
          label: 'Collapsed Rubble (+10.5s)',
          subtitle: 'Persistent rubble & craters',
          buffer: rubbleBuf,
        });

        const siegeStrip = path.join(outDir, 'p4_filmstrip_urban_siege_rubble.png');
        await renderFilmstrip(browser, siegeFrames, siegeStrip, {
          title: 'PHASE 4: Urban Siege -> Civilian Collapse -> Persistent Rubble & Scorch Craters',
          columns: 3,
        });
        res.filmstrips.push(siegeStrip);

        // 2C. Tactical -> Mid -> Strategic zoom trio on strategic_zoom_32p
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('strategic_zoom_32p');
          await window.__RTS__.setPaused(true);
        });
        await stepAndRender(sess, 40, res);
        const zoomFrames = [];
        for (const [label, h] of [
          ['Tactical Zoom', 24],
          ['Mid Zoom', 68],
          ['Strategic Full Map', 142],
        ]) {
          await sess.page.evaluate((hh) => window.__RTS__.setZoom(hh, 128, 128), h);
          await sess.waitFrames(4);
          zoomFrames.push({ label, subtitle: `frustum=${h}`, buffer: await sess.page.screenshot({ type: 'png' }) });
        }
        const zoomStrip = path.join(outDir, 'p4_strategic_zoom_trio.png');
        await renderFilmstrip(browser, zoomFrames, zoomStrip, {
          title: 'PHASE 4: 32-Player Tactical -> Mid -> Full-Map Strategic Zoom',
          columns: 3,
        });
        res.filmstrips.push(zoomStrip);

        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }

    // =========================================================================
    // CHECK 3: Procedural Web Audio SFX, Lower-Right Mute Icon + [M] Hotkey + Help Modal + 1080p HUD
    // =========================================================================
    {
      const vp = { width: 1920, height: 1080 };
      const res = createSliceResult('p4_audio_mute_and_hud_1080p', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);
        await sess.waitFrames(5);

        // Trigger user gesture to unlock Web Audio cleanly with 0 console errors
        await realClickScreen(sess, 640, 360, 'left');
        await sess.waitFrames(2);

        // Locate lower-right mute button right next to '?' help icon
        const cornerBtns = await sess.page.evaluate(() => {
          const all = Array.from(document.querySelectorAll('#hud-root button, #app button'));
          const br = all
            .map((b) => {
              const r = b.getBoundingClientRect();
              return {
                id: b.id,
                className: b.className,
                text: (b.textContent || '').trim(),
                title: b.getAttribute('title') || '',
                ariaLabel: b.getAttribute('aria-label') || '',
                left: Math.round(r.left),
                top: Math.round(r.top),
                width: Math.round(r.width),
                height: Math.round(r.height),
              };
            })
            .filter((x) => x.width > 0 && x.left > window.innerWidth - 160 && x.top > window.innerHeight - 100);
          const muteBtn = br.find((b) => /mute|audio|sound|sfx/i.test(`${b.id} ${b.title} ${b.ariaLabel} ${b.className}`));
          const helpBtn = br.find((b) => b.text === '?' || /help/i.test(b.id));
          const initialMuted =
            typeof window.__RTS__?.isMuted === 'function'
              ? window.__RTS__.isMuted()
              : typeof window.__RTS__?.getAudioState === 'function'
                ? window.__RTS__.getAudioState()?.muted
                : null;
          return { br, muteBtn, helpBtn, initialMuted };
        });
        res.metrics.lowerRightCorner = cornerBtns;

        if (!cornerBtns.muteBtn) {
          addFinding(res, 'P1', '@web-frontend', 'P4_MUTE_BTN_MISSING', `Lower-right mute button missing next to '?': ${JSON.stringify(cornerBtns.br)}`);
        }
        if (cornerBtns.br.length > 2) {
          addFinding(res, 'P1', '@web-frontend', 'P4_LOWER_RIGHT_CLUTTER', `Expected only 2 compact icons (mute + '?') in lower-right, found ${cornerBtns.br.length}`);
        }

        // Toggle mute via [M] hotkey
        await sess.page.keyboard.press('KeyM');
        await sess.waitFrames(2);
        const afterM1 = await sess.page.evaluate(() => ({
          muted:
            typeof window.__RTS__?.isMuted === 'function'
              ? window.__RTS__.isMuted()
              : window.__RTS__?.getAudioState?.()?.muted ?? null,
          btnClass: document.getElementById('btn-mute')?.className ?? '',
        }));
        await sess.page.keyboard.press('KeyM');
        await sess.waitFrames(2);
        const afterM2 = await sess.page.evaluate(() => ({
          muted:
            typeof window.__RTS__?.isMuted === 'function'
              ? window.__RTS__.isMuted()
              : window.__RTS__?.getAudioState?.()?.muted ?? null,
          btnClass: document.getElementById('btn-mute')?.className ?? '',
        }));

        // Also test clicking the mute button directly!
        let afterClick = null;
        if (cornerBtns.muteBtn) {
          await realClickScreen(
            sess,
            cornerBtns.muteBtn.left + cornerBtns.muteBtn.width * 0.5,
            cornerBtns.muteBtn.top + cornerBtns.muteBtn.height * 0.5,
            'left'
          );
          afterClick = await sess.page.evaluate(() => ({
            muted:
              typeof window.__RTS__?.isMuted === 'function'
                ? window.__RTS__.isMuted()
                : window.__RTS__?.getAudioState?.()?.muted ?? null,
          }));
          // Unmute back
          await sess.page.keyboard.press('KeyM');
          await sess.waitFrames(2);
        }

        res.metrics.muteToggle = { initial: cornerBtns.initialMuted, afterM1, afterM2, afterClick };
        if (cornerBtns.initialMuted !== null) {
          if (afterM1.muted === cornerBtns.initialMuted) {
            addFinding(res, 'P1', '@web-frontend', 'P4_M_HOTKEY_NO_TOGGLE', `Pressing [M] did not toggle mute state (${cornerBtns.initialMuted} -> ${afterM1.muted})`);
          }
          if (afterM2.muted !== cornerBtns.initialMuted) {
            addFinding(res, 'P1', '@web-frontend', 'P4_M_HOTKEY_NO_UNTGL', `Pressing [M] twice did not restore mute state`);
          }
          if (afterClick && afterClick.muted === cornerBtns.initialMuted) {
            addFinding(res, 'P1', '@web-frontend', 'P4_MUTE_CLICK_NO_TOGGLE', `Clicking lower-right mute button did not toggle mute state`);
          }
        }

        const hud1080 = path.join(outDir, 'p4_hud_1920x1080.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), hud1080);
        res.screenshots.push(hud1080);

        // Verify '?' Help Modal documents [M] Mute accurately!
        await sess.page.keyboard.press('Shift+Slash');
        await sess.waitFrames(3);
        const helpHasMute = await sess.page.evaluate(() => {
          const modal = document.querySelector('.help-modal, #help-modal, [data-modal="help"]');
          const text = (modal ? modal.innerText : document.body.innerText).replace(/\s+/g, ' ');
          return /\bM\b[^A-Za-z0-9]{1,8}(toggle )?(mute|audio|sound)/i.test(text);
        });
        const helpShot = path.join(outDir, 'p4_help_modal_with_mute.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), helpShot);
        res.screenshots.push(helpShot);
        if (!helpHasMute) {
          addFinding(res, 'P1', '@web-frontend', 'P4_HELP_MISSING_MUTE', "Help modal does not document [M] Mute audio shortcut");
        }
        await sess.page.keyboard.press('Escape');
        await sess.waitFrames(2);

        // Verify renderer perf hook is exported
        const perfStats = await sess.page.evaluate(() => window.__RTS__?.getRendererPerfStats?.() ?? null);
        res.metrics.perfStatsSample = perfStats;
        if (!perfStats) {
          addFinding(res, 'P1', '@web-frontend', 'P4_PERF_STATS_HOOK_MISSING', 'window.__RTS__.getRendererPerfStats() not exported');
        }

        res.metrics.hudAudit = await auditHudLayout(sess, 'p4_1920x1080', res);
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
  fs.writeFileSync(path.join(outDir, 'phase4_report.json'), JSON.stringify(report, null, 2));

  console.log('\n=== PHASE 4 VERIFICATION SUMMARY ===');
  console.log(`Checks: ${results.filter((r) => r.passed).length}/${results.length} passed | P0=${p0} | P1=${p1}`);
  for (const r of results) {
    console.log(`- [${r.passed ? 'PASS' : 'FAIL'}] ${r.sliceId} (${r.viewport}): findings=${r.findings.length}`);
    for (const f of r.findings) {
      console.log(`    ${f.severity} (${f.owner}) [${f.code}]: ${f.message}`);
    }
  }
  console.log(`Report: ${path.join(outDir, 'phase4_report.json')}`);
  process.exit(p0 === 0 && p1 === 0 ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
