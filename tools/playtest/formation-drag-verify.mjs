#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import {
  createInstrumentedPage,
  launchPlaytestBrowser,
  startVitePreview,
} from './lib/browser.mjs';
import {
  UnitFlags,
  UnitKind,
  addFinding,
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
  getPathingTelemetry,
  getSelectedSummary,
  projectWorld,
  realDragBox,
  stepAndRender,
} from './lib/checks.mjs';
import { renderFilmstrip, saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/formation_drag_r1';

async function realRightDragWithPreview(sess, x0, y0, x1, y1, previewOutPath) {
  await sess.page.mouse.move(x0, y0);
  await sess.page.mouse.down({ button: 'right' });
  await sess.page.mouse.move(x1, y1, { steps: 12 });
  await sess.waitFrames(3);
  const previewBuf = await sess.page.screenshot({ type: 'png', timeout: 60000 });
  if (previewOutPath) saveScreenshot(previewBuf, previewOutPath);
  await sess.page.mouse.up({ button: 'right' });
  await sess.waitFrames(2);
  return previewBuf;
}

async function selectUnitsByWorldBounds(sess, units) {
  const pts = [];
  for (const u of units) {
    const p = await projectWorld(sess.page, u.x, u.kind === UnitKind.Tank ? 0.7 : 0.5, u.z);
    if (p && p.visible && p.x > 25 && p.x < 1255 && p.y > 70 && p.y < 660) {
      pts.push(p);
    }
  }
  if (pts.length === 0) return { unitCount: 0, entityIds: [] };
  const minX = Math.max(15, Math.min(...pts.map((p) => p.x)) - 22);
  const maxX = Math.min(1265, Math.max(...pts.map((p) => p.x)) + 22);
  const minY = Math.max(65, Math.min(...pts.map((p) => p.y)) - 22);
  const maxY = Math.min(670, Math.max(...pts.map((p) => p.y)) + 22);
  await realDragBox(sess, minX, minY, maxX, maxY, 'left');
  await sess.waitFrames(2);
  return getSelectedSummary(sess.page);
}

async function runFormationCase(sess, browser, outDir, res, spec) {
  await sess.page.evaluate(async (scenario) => {
    await window.__RTS__.loadScenario(scenario);
    await window.__RTS__.setPaused(true);
  }, spec.scenario);
  await sess.waitFrames(4);
  if (spec.preStepTicks > 0) {
    await stepAndRender(sess, spec.preStepTicks, res);
  }

  const owned = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
  const pool = owned.filter(spec.unitFilter);
  const cx = pool.reduce((a, u) => a + u.x, 0) / Math.max(1, pool.length);
  const cz = pool.reduce((a, u) => a + u.z, 0) / Math.max(1, pool.length);
  const camX = spec.camOffset ? cx + spec.camOffset[0] : cx;
  const camZ = spec.camOffset ? cz + spec.camOffset[1] : cz;

  await sess.page.evaluate(
    ({ hh, x, z }) => window.__RTS__.setZoom(hh, x, z),
    { hh: spec.zoomH ?? 20, x: camX, z: camZ }
  );
  await sess.waitFrames(3);

  const sel = await selectUnitsByWorldBounds(sess, pool);
  if (sel.unitCount < 2) {
    addFinding(res, 'P1', '@playtester', `FORM_SELECT_EMPTY_${spec.id}`, `Selected only ${sel.unitCount} units for ${spec.id}`);
    return null;
  }

  const p0 = await projectWorld(sess.page, camX + spec.dragStart[0], 0.5, camZ + spec.dragStart[1]);
  const p1 = await projectWorld(sess.page, camX + spec.dragEnd[0], 0.5, camZ + spec.dragEnd[1]);
  if (!p0 || !p1) {
    addFinding(res, 'P1', '@playtester', `FORM_DRAG_PROJ_${spec.id}`, `Failed to project drag endpoints for ${spec.id}`);
    return null;
  }

  const clampX = (v) => Math.max(40, Math.min(1240, v));
  const clampY = (v) => Math.max(85, Math.min(640, v));

  const previewPath = path.join(outDir, `form_${spec.id}_preview.png`);
  const previewBuf = await realRightDragWithPreview(
    sess,
    clampX(p0.x),
    clampY(p0.y),
    clampX(p1.x),
    clampY(p1.y),
    previewPath
  );
  res.screenshots.push(previewPath);

  await stepAndRender(sess, spec.midTicks ?? 30, res);
  const midTel = await getPathingTelemetry(sess.page);
  const midBuf = await sess.page.screenshot({ type: 'png', timeout: 60000 });

  await stepAndRender(sess, spec.settleTicks ?? 70, res);
  const endTel = await getPathingTelemetry(sess.page);
  const endOwned = await sess.page.evaluate((ids) => {
    const set = new Set(ids);
    return window.__RTS__.getOwnedUnits().filter((u) => set.has(u.entityId));
  }, sel.entityIds);

  const settledPath = path.join(outDir, `form_${spec.id}_settled.png`);
  const endBuf = await sess.page.screenshot({ type: 'png', timeout: 60000 });
  saveScreenshot(endBuf, settledPath);
  res.screenshots.push(settledPath);

  // Check pairwise overlaps & footprint legality on settled formation
  const fpTerr = endTel?.footprintTerrainViolations ?? 0;
  const fpBldg = endTel?.footprintBuildingViolations ?? 0;
  const movingLeft = endOwned.filter((u) => (u.flags & UnitFlags.Moving) !== 0).length;

  const stripPath = path.join(outDir, `form_${spec.id}_strip.png`);
  await renderFilmstrip(
    browser,
    [
      { label: `${spec.title}: Drag Preview`, subtitle: `n=${sel.unitCount} real right-drag`, buffer: previewBuf },
      {
        label: `Mid-Move (+${((spec.midTicks ?? 30) * 0.05).toFixed(1)}s)`,
        subtitle: `fp:${midTel?.footprintTerrainViolations ?? 0}/${midTel?.footprintBuildingViolations ?? 0} gOv:${midTel?.groundOverlapPairs ?? 0}`,
        buffer: midBuf,
      },
      {
        label: `Settled (+${(((spec.midTicks ?? 30) + (spec.settleTicks ?? 70)) * 0.05).toFixed(1)}s)`,
        subtitle: `fp:${fpTerr}/${fpBldg} gOv:${endTel?.groundOverlapPairs ?? 0} moving:${movingLeft}`,
        buffer: endBuf,
      },
    ],
    stripPath,
    { title: `FORMATION HILL-CLIMB LIVE BROWSER: ${spec.title}`, columns: 3 }
  );
  res.filmstrips.push(stripPath);

  if (fpTerr > 0 || fpBldg > 0) {
    addFinding(
      res,
      'P0',
      '@rust-sim',
      `FORM_FP_VIOLATION_${spec.id}`,
      `Formation ${spec.id} had footprint violations: terrain=${fpTerr}, building=${fpBldg}`
    );
  }

  return {
    id: spec.id,
    selectedCount: sel.unitCount,
    aliveAfter: endOwned.length,
    movingLeft,
    fpTerr,
    fpBldg,
    groundOverlapPairs: endTel?.groundOverlapPairs ?? 0,
    stripPath,
  };
}

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
  }
  fs.mkdirSync(outDir, { recursive: true });

  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();
  const vp = { width: 1280, height: 720 };
  const res = createSliceResult('formation_drag_live_verify', vp);

  try {
    const sess = await createInstrumentedPage(browser, preview.url, vp);
    try {
      await checkEnvironment(sess, preview.headers, res);

      const cases = [
        {
          id: 'short_drag_wrap',
          title: '1. Short Drag Multi-Row Wrap (Infantry)',
          scenario: 'bridge_pathing',
          preStepTicks: 0,
          unitFilter: (u) => u.kind === UnitKind.Infantry,
          zoomH: 18,
          camOffset: [-3, 3],
          dragStart: [-4, -4],
          dragEnd: [1, 1], // short ~7-tile drag forcing multi-row wrap!
          midTicks: 30,
          settleTicks: 75,
        },
        {
          id: 'wide_scrambled',
          title: '2. Wide Non-Crossing Line (Infantry)',
          scenario: 'bridge_pathing',
          preStepTicks: 0,
          unitFilter: (u) => u.kind === UnitKind.Infantry,
          zoomH: 21,
          camOffset: [-5, 5],
          dragStart: [-11, -11],
          dragEnd: [3, 3], // wide ~20-tile screen-vertical line
          midTicks: 30,
          settleTicks: 75,
        },
        {
          id: 'mixed_tank_infantry',
          title: '3. Mixed Tank + Infantry Formation',
          scenario: 'bridge_pathing',
          preStepTicks: 0,
          unitFilter: (u) => u.kind === UnitKind.Tank || u.kind === UnitKind.Infantry,
          zoomH: 23,
          camOffset: [-6, 4],
          dragStart: [-10, -10],
          dragEnd: [4, 4],
          midTicks: 40,
          settleTicks: 90,
        },
        {
          id: 'near_river_forest',
          title: '4. Near-River / Forest Terrain-Snapped Line',
          scenario: 'forest_garrison_ambush',
          preStepTicks: 0,
          unitFilter: (u) => u.kind === UnitKind.Infantry && (u.flags & UnitFlags.Garrisoned) === 0,
          zoomH: 19,
          camOffset: [2, -2],
          dragStart: [-6, -9],
          dragEnd: [8, 5], // crosses near forest/river edge -> slots snap cleanly!
          midTicks: 35,
          settleTicks: 80,
        },
      ];

      res.metrics.cases = [];
      for (const c of cases) {
        const out = await runFormationCase(sess, browser, outDir, res, c);
        if (out) res.metrics.cases.push(out);
      }

      checkRuntimeErrors(sess, res);
    } finally {
      await sess.close();
    }
  } finally {
    await browser.close();
    await preview.stop();
  }

  const reportPath = path.join(outDir, 'formation_drag_report.json');
  fs.writeFileSync(reportPath, JSON.stringify({ generatedAt: new Date().toISOString(), result: res }, null, 2));
  console.log('\n=== LIVE FORMATION DRAG VERIFICATION SUMMARY ===');
  console.log(`Passed: ${res.passed} | Findings: ${res.findings.length} | Cases: ${res.metrics.cases?.length ?? 0}`);
  for (const c of res.metrics.cases ?? []) {
    console.log(`- ${c.id}: n=${c.selectedCount} alive=${c.aliveAfter} movingLeft=${c.movingLeft} fp=${c.fpTerr}/${c.fpBldg} gOv=${c.groundOverlapPairs}`);
  }
  console.log(`Report: ${reportPath}`);
  process.exit(res.passed ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
