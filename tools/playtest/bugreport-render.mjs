#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import {
  createInstrumentedPage,
  defaultOutDir,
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
  stepAndRender,
} from './lib/checks.mjs';
import { renderFilmstrip, saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR = defaultOutDir('bugreport-render');

function shortLabelForFile(filename) {
  // e.g. ochre-alert-bugreport-tick-2897-2026-12-20T05-14-50.oabug.json -> tick2897_051450
  const m = filename.match(/tick-(\d+)-\d{4}-\d{2}-\d{2}T(\d{2})-(\d{2})-(\d{2})/);
  if (m) return `tick${m[1]}_${m[2]}${m[3]}${m[4]}`;
  return filename.replace(/\.oabug\.json$/i, '').replace(/[^a-zA-Z0-9_-]+/g, '_');
}

async function main() {
  let reportDir = null;
  let outDir = DEFAULT_OUT_DIR;
  let tag = 'before';
  let verifyFixes = false;

  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--dir=')) reportDir = a.slice('--dir='.length);
    else if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
    else if (a.startsWith('--tag=')) tag = a.slice('--tag='.length);
    else if (a === '--verify-fixes') verifyFixes = true;
  }

  if (!reportDir) {
    console.error('Usage: bugreport-render.mjs --dir=DIRECTORY_OF_OABUG_FILES [--out-dir=DIR] [--tag=NAME]');
    process.exit(2);
  }
  fs.mkdirSync(outDir, { recursive: true });
  const files = fs
    .readdirSync(reportDir)
    .filter((f) => f.endsWith('.oabug.json'))
    .sort((a, b) => {
      const ta = Number(a.match(/tick-(\d+)/)?.[1] ?? 0);
      const tb = Number(b.match(/tick-(\d+)/)?.[1] ?? 0);
      return ta !== tb ? ta - tb : a.localeCompare(b);
    });

  if (files.length === 0) {
    console.error(`No .oabug.json files found in ${reportDir}`);
    process.exit(2);
  }

  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();
  const vp = { width: 1280, height: 720 };
  const res = createSliceResult(`bugreport_${tag}`, vp);
  res.metrics.reports = [];

  try {
    const sess = await createInstrumentedPage(browser, preview.url, vp);
    try {
      await checkEnvironment(sess, preview.headers, res);

      const hasLoader = await sess.page.evaluate(
        () => typeof window.__RTS__?.loadBugReportJson === 'function'
      );
      if (!hasLoader) {
        addFinding(
          res,
          'P0',
          '@web-frontend',
          'NO_BUGREPORT_LOADER',
          'window.__RTS__.loadBugReportJson is not exposed'
        );
        throw new Error('window.__RTS__.loadBugReportJson is not exposed');
      }

      for (const file of files) {
        const fullPath = path.join(reportDir, file);
        const jsonStr = fs.readFileSync(fullPath, 'utf8');
        const parsed = JSON.parse(jsonStr);
        const shortName = shortLabelForFile(file);

        const loadResult = await sess.page.evaluate(async (raw) => {
          const ok = await window.__RTS__.loadBugReportJson(raw);
          await window.__RTS__.setPaused(true);
          return ok;
        }, jsonStr);

        if (loadResult === false) {
          addFinding(
            res,
            'P0',
            '@web-frontend',
            'LOAD_BUGREPORT_FAILED',
            `loadBugReportJson returned false for ${file}`
          );
          continue;
        }

        // Ensure exact saved camera view is restored
        const cam = parsed?.client_meta?.camera;
        if (cam && typeof cam.frustumHalfH === 'number') {
          await sess.page.evaluate(
            ({ h, x, z }) => window.__RTS__.setZoom(h, x, z),
            { h: cam.frustumHalfH, x: cam.targetX, z: cam.targetZ }
          );
        }
        await sess.waitFrames(5);

        const status = await sess.page.evaluate(() => window.__RTS__.getStatus());
        const visible = await sess.page.evaluate(() => window.__RTS__.getVisibleEntitiesSample(128));
        const ownedUnits = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
        const ownedBldgs = await sess.page.evaluate(() => window.__RTS__.getOwnedBuildings());

        const shotPath = path.join(outDir, `${tag}_${shortName}.png`);
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), shotPath);
        res.screenshots.push(shotPath);

        // Extract any embedded live user screenshot (screenshot_png_b64) alongside the re-rendered PNG
        let embeddedScreenshotPath = null;
        let embeddedScreenshotBytes = 0;
        if (typeof parsed.screenshot_png_b64 === 'string' && parsed.screenshot_png_b64.length > 0) {
          const cleanB64 = parsed.screenshot_png_b64.replace(/^data:image\/png;base64,/, '');
          const pngBuf = Buffer.from(cleanB64, 'base64');
          embeddedScreenshotBytes = pngBuf.length;
          if (pngBuf.length >= 8 && pngBuf[0] === 0x89 && pngBuf[1] === 0x50 && pngBuf[2] === 0x4e && pngBuf[3] === 0x47) {
            embeddedScreenshotPath = path.join(outDir, `${tag}_${shortName}_embedded.png`);
            fs.writeFileSync(embeddedScreenshotPath, pngBuf);
            res.screenshots.push(embeddedScreenshotPath);
          }
        }

        const recentErrors = Array.isArray(parsed?.client_meta?.recent_errors)
          ? parsed.client_meta.recent_errors
          : Array.isArray(parsed?.client_meta?.recentErrors)
            ? parsed.client_meta.recentErrors
            : [];

        const helis = visible.units.filter((u) => u.kind === UnitKind.Helicopter);
        const helipads = visible.buildings.filter((b) => b.kind === BuildingKind.Helipad);
        const civBldgs = visible.buildings.filter(
          (b) => b.kind === BuildingKind.CivilianSmall || b.kind === BuildingKind.CivilianLarge
        );

        const reportMeta = {
          file,
          shortName,
          screenshot: shotPath,
          embeddedScreenshot: embeddedScreenshotPath,
          embeddedScreenshotBytes,
          description: typeof parsed.description === 'string' ? parsed.description : '',
          gitCommit: parsed.git_commit ?? null,
          recentErrorCount: recentErrors.length,
          recentErrors: recentErrors.slice(0, 10),
          expectedTick: parsed.tick,
          loadedTick: status.tick,
          camera: cam ?? null,
          visibleUnits: visible.units.length,
          visibleBuildings: visible.buildings.length,
          visibleHelis: helis.map((h) => ({
            entityId: h.entityId,
            x: +h.x.toFixed(2),
            z: +h.z.toFixed(2),
            rockets: h.rockets,
            hpRatio: +h.hpRatio.toFixed(2),
            flags: h.flags,
          })),
          visibleHelipads: helipads.map((p) => ({
            entityId: p.entityId,
            x: +p.x.toFixed(2),
            z: +p.z.toFixed(2),
            flags: p.flags,
          })),
          visibleCivilianBuildings: civBldgs.length,
          ownedUnitCount: ownedUnits.length,
          ownedBuildingCount: ownedBldgs.length,
        };
        res.metrics.reports.push(reportMeta);

        // On --verify-fixes (AFTER pass), also run live verification on the exact bug-report states!
        if (verifyFixes && parsed.tick === 24381) {
          // Verify #4: Heli 86 from the exact tick-24381 report MUST reload cleanly on unoccupied helipad!
          const startHeli = visible.units.find((u) => u.entityId === 86) ?? helis[0] ?? null;
          const startRockets = startHeli?.rockets ?? null;
          const reloadFrames = [];

          // Step up to 260 ticks (13s) observing whether heli 86 reloads to full rockets (8)!
          // First let the active reload order run; also test pressing R if still not reloading after 20 ticks.
          let reloadedTick = null;
          let maxRocketsSeen = startRockets ?? 0;
          let finalHeli = startHeli;

          for (let step = 0; step < 26; step++) {
            const curSample = await sess.page.evaluate(() => window.__RTS__.getVisibleEntitiesSample(128));
            const hNow = curSample.units.find((u) => u.entityId === 86) ?? null;
            const curTick = (await sess.page.evaluate(() => window.__RTS__.getStatus())).tick;
            if (hNow) {
              finalHeli = hNow;
              if (hNow.rockets > maxRocketsSeen) maxRocketsSeen = hNow.rockets;
            }
            if (step === 0 || step === 4 || step === 10 || (hNow && hNow.rockets >= 8 && reloadFrames.length < 4)) {
              const buf = await sess.page.screenshot({ type: 'png', timeout: 60000 });
              reloadFrames.push({
                label: `tick=${curTick}`,
                subtitle: hNow
                  ? `heli86 rockets=${hNow.rockets}/8 pos=(${hNow.x.toFixed(1)},${hNow.z.toFixed(1)})`
                  : 'heli86 offscreen',
                buffer: buf,
              });
            }
            if (hNow && hNow.rockets >= 8) {
              reloadedTick = curTick;
              break;
            }
            await stepAndRender(sess, 10, res);
          }

          if (reloadFrames.length > 0) {
            const stripPath = path.join(outDir, `${tag}_heli86_reload_progression.png`);
            await renderFilmstrip(browser, reloadFrames, stripPath, {
              title: 'Bug Report #4 (tick-24381): Helicopter 86 Reload Verification',
              columns: 2,
            });
            res.filmstrips.push(stripPath);
          }

          res.metrics.heli86ReloadCheck = {
            startRockets,
            maxRocketsSeen,
            reloadedTick,
            finalHeli: finalHeli
              ? {
                  entityId: finalHeli.entityId,
                  x: +finalHeli.x.toFixed(2),
                  z: +finalHeli.z.toFixed(2),
                  rockets: finalHeli.rockets,
                  flags: finalHeli.flags,
                }
              : null,
          };

          if (reloadedTick === null) {
            addFinding(
              res,
              'P0',
              '@rust-sim',
              'HELI86_STILL_FAILED_RELOAD',
              `Heli 86 in tick-24381 did not reload to 8 rockets within 260 ticks (start=${startRockets}, max=${maxRocketsSeen})`,
              res.metrics.heli86ReloadCheck
            );
          }
        }

        // On --verify-fixes for road corner Z-fighting (tick-2897 05-14-50), capture a 2-angle close-up check!
        if (verifyFixes && file.includes('05-14-50') && cam) {
          const zfFrames = [];
          const zoomOffsets = [
            { h: 6.5, dx: 0, dz: 0, label: 'h=6.5 center' },
            { h: 7.5, dx: 1.8, dz: -1.4, label: 'h=7.5 pan-NE' },
            { h: 9.5, dx: -1.5, dz: 1.5, label: 'h=9.5 pan-SW' },
            { h: 12.0, dx: 0, dz: 0, label: 'h=12.0 wide' },
          ];
          for (const zf of zoomOffsets) {
            await sess.page.evaluate(
              ({ h, x, z }) => window.__RTS__.setZoom(h, x, z),
              { h: zf.h, x: cam.targetX + zf.dx, z: cam.targetZ + zf.dz }
            );
            await sess.waitFrames(3);
            zfFrames.push({
              label: zf.label,
              subtitle: `road corner (${(cam.targetX + zf.dx).toFixed(1)}, ${(cam.targetZ + zf.dz).toFixed(1)})`,
              buffer: await sess.page.screenshot({ type: 'png', timeout: 60000 }),
            });
          }
          const zfStrip = path.join(outDir, `${tag}_road_corner_zfight_strip.png`);
          await renderFilmstrip(browser, zfFrames, zfStrip, {
            title: 'Bug Report #2 (tick-2897): Road Corner Multi-Zoom Z-Fighting Check',
            columns: 2,
          });
          res.filmstrips.push(zfStrip);
        }
      }

      checkRuntimeErrors(sess, res);
    } finally {
      await sess.close();
    }
  } finally {
    await browser.close();
    await preview.stop();
  }

  const reportPath = path.join(outDir, `bugreport_${tag}_report.json`);
  fs.writeFileSync(reportPath, JSON.stringify(res, null, 2));

  console.log(`\n=== BugReport Render [${tag}] (${res.passed ? 'PASS' : 'FAIL'}) ===`);
  console.log(`Report: ${reportPath}`);
  for (const r of res.metrics.reports) {
    console.log(
      `  * ${r.file}: tick=${r.loadedTick} commit=${r.gitCommit ?? 'n/a'} errors=${r.recentErrorCount} embeddedPng=${r.embeddedScreenshotBytes}B` +
        (r.description ? ` desc="${r.description.replace(/\s+/g, ' ').slice(0, 120)}"` : '')
    );
    if (r.recentErrorCount > 0) {
      for (const err of r.recentErrors) console.log(`      err: ${typeof err === 'string' ? err : JSON.stringify(err)}`);
    }
  }
  console.log(`Findings: ${res.findings.length}`);
  for (const f of res.findings) {
    console.log(`  [${f.severity}] (${f.owner}) ${f.code}: ${f.message}`);
  }
  console.log(`Screenshots (${res.screenshots.length}):`);
  for (const s of res.screenshots) console.log(`  - ${s}`);
  console.log(`Filmstrips (${res.filmstrips.length}):`);
  for (const s of res.filmstrips) console.log(`  - ${s}`);

  process.exit(res.passed ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
