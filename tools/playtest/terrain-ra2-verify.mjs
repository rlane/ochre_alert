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
  addFinding,
  auditHudLayout,
  auditPathingSample,
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
  getPathingTelemetry,
  stepAndRender,
} from './lib/checks.mjs';
import { renderBurstStrip, renderFilmstrip, saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/terrain_ra2_r1';

function bridgeMid(b) {
  return { x: (b.x0 + b.x1) * 0.5, z: (b.z0 + b.z1) * 0.5 };
}

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  let only = null;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
    else if (a.startsWith('--only=')) only = a.slice('--only='.length);
  }
  const want = (id) => !only || only.split(',').includes(id);
  fs.mkdirSync(outDir, { recursive: true });

  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();
  const results = [];

  try {
    // =========================================================================
    // CHECK 1: Vector MapFeatures Audit + 0° / 45° / 90° Bridges & Crossing Burst
    // =========================================================================
    if (want('check1')) {
      const vp = { width: 1280, height: 720 };
      const res = createSliceResult('terrain_angles_bridges_and_pathing', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);

        // 1A. Inspect full 2-team map features + capture 0°, 90°, and ±45° bridges cleanly
        await sess.page.evaluate(async () => {
          await window.__RTS__.startBenchmarkDemo(1337, 160);
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(4);

        const mf = await sess.page.evaluate(() => window.__RTS__.getMapFeatures?.() ?? null);
        if (!mf) {
          addFinding(res, 'P0', '@web-frontend', 'MAP_FEATURES_HOOK_MISSING', 'window.__RTS__.getMapFeatures() returned null');
        } else {
          const bridgeAngles = (mf.bridges || []).map((b) => b.screen_angle_deg);
          const has0 = bridgeAngles.some((a) => Math.abs(a) <= 5);
          const has45 = bridgeAngles.some((a) => Math.abs(Math.abs(a) - 45) <= 5);
          const has90 = bridgeAngles.some((a) => Math.abs(Math.abs(a) - 90) <= 5);
          res.metrics.mapFeaturesSummary = {
            schemaVersion: mf.schema_version,
            biome: mf.biome,
            rivers: mf.rivers?.length ?? 0,
            roads: mf.roads?.length ?? 0,
            bridges: mf.bridges?.length ?? 0,
            bridgeAngles,
            has0,
            has45,
            has90,
            plazas: mf.plazas?.length ?? 0,
            cliffs: mf.cliffs?.length ?? 0,
            forests: mf.forests?.length ?? 0,
            rocks: mf.rocks?.length ?? 0,
          };

          if (!has0 || !has45 || !has90) {
            addFinding(
              res,
              'P0',
              '@rust-sim',
              'MISSING_CANONICAL_BRIDGE_ANGLES',
              `Expected bridges at 0°, ±45°, and 90° screen angles; found angles=${JSON.stringify(bridgeAngles)}`
            );
          }
          if ((mf.rivers?.length ?? 0) === 0 || (mf.plazas?.length ?? 0) === 0 || (mf.cliffs?.length ?? 0) === 0) {
            addFinding(
              res,
              'P1',
              '@rust-sim',
              'INCOMPLETE_MAP_FEATURES',
              `MapFeatures missing required geometry: ${JSON.stringify(res.metrics.mapFeaturesSummary)}`
            );
          }

          // Capture close-ups of 0°, 90°, and ±45° bridges
          const b0 = mf.bridges.find((b) => Math.abs(b.screen_angle_deg) <= 5);
          const b90 = mf.bridges.find((b) => Math.abs(Math.abs(b.screen_angle_deg) - 90) <= 5);
          const b45 = mf.bridges.find((b) => Math.abs(Math.abs(b.screen_angle_deg) - 45) <= 5);

          const bridgePanelFrames = [];
          for (const [slug, label, br] of [
            ['t2_bridge_0deg.png', 'Screen 0° Bridge (Horizontal)', b0],
            ['t2_bridge_90deg.png', 'Screen 90° Bridge (Vertical)', b90],
            ['t2_bridge_45deg.png', 'Screen 45° Bridge (Diagonal)', b45],
          ]) {
            if (!br) continue;
            const mid = bridgeMid(br);
            await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(16.5, x, z), mid);
            await sess.waitFrames(4);
            const buf = await sess.page.screenshot({ type: 'png' });
            const outPath = path.join(outDir, slug);
            saveScreenshot(buf, outPath);
            res.screenshots.push(outPath);
            bridgePanelFrames.push({
              label,
              subtitle: `angle=${br.screen_angle_deg}deg w=${br.width} (${mid.x.toFixed(0)},${mid.z.toFixed(0)})`,
              buffer: buf,
            });
          }

          if (bridgePanelFrames.length > 0) {
            const trioPath = path.join(outDir, 't2_bridges_0_45_90_trio.png');
            await renderFilmstrip(browser, bridgePanelFrames, trioPath, {
              title: 'RA2+ TERRAIN OVERHAUL: 0°, 90°, and 45° Screen-Angle Masonry Bridges & Road Approaches',
              columns: 3,
            });
            res.filmstrips.push(trioPath);
          }
        }

        // 1B. Live Bridge Crossing Combat Burst on bridge_pathing (verify fp=0/0 & smooth crossing!)
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('bridge_pathing');
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(18, 128, 128);
        });
        await sess.waitFrames(4);
        await stepAndRender(sess, 65, res);

        const burstFrames = [];
        for (let f = 0; f < 6; f++) {
          if (f > 0) await stepAndRender(sess, 3, res);
          const tel = await getPathingTelemetry(sess.page);
          const buf = await sess.page.screenshot({ type: 'png' });
          if (f === 2) {
            const shotPath = path.join(outDir, 't2_bridge_battle_closeup.png');
            saveScreenshot(buf, shotPath);
            res.screenshots.push(shotPath);
          }
          burstFrames.push({
            label: `t+${(f * 0.15).toFixed(2)}s`,
            subtitle: `t#${tel?.tick ?? 0} fp:${tel?.footprintTerrainViolations ?? 0}/${tel?.footprintBuildingViolations ?? 0} gOv:${tel?.groundOverlapPairs ?? 0}`,
            buffer: buf,
          });
        }
        const burstPath = path.join(outDir, 't2_burst_bridge_crossing.png');
        await renderBurstStrip(browser, burstFrames, burstPath, {
          title: 'RA2+ TERRAIN OVERHAUL: Bridge Battle & Crossing Burst (0.15s Intervals)',
          blind: false,
        });
        res.filmstrips.push(burstPath);

        const tel = await getPathingTelemetry(sess.page);
        auditPathingSample(tel, 'terrain_bridge_crossing', res, {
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
    // CHECK 2: Urban Seawalls & Plazas, Rural Riverbank & Meadow Splatting,
    //          Sculpted Cliffs & Mixed Foliage, FoW Tree Hiding & Battlefield Wear
    // =========================================================================
    if (want('check2')) {
      const vp = { width: 1280, height: 720 };
      const res = createSliceResult('terrain_features_splatting_seawalls_cliffs_foliage', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);

        await sess.page.evaluate(async () => {
          await window.__RTS__.startBenchmarkDemo(1337, 140);
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(4);
        const mf = await sess.page.evaluate(() => window.__RTS__.getMapFeatures?.() ?? null);

        // 2A. Urban River Town: concrete plaza, crosswalks, curbs, 3D cut-stone seawall
        const townTarget = mf?.plazas?.[0] ?? { x: 118, z: 138 };
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(16, x, z), townTarget);
        await sess.waitFrames(4);
        const plazaShot = path.join(outDir, 't2_urban_town_seawall_plaza.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), plazaShot);
        res.screenshots.push(plazaShot);

        // 2B. Curved Rural Riverbank + Lush Open Meadow Splatting + Dirt Track (zero checkerboard!)
        let ruralPt = { x: 105, z: 105 };
        if (mf?.rivers?.[0]?.points) {
          const natPts = mf.rivers[0].points.filter(
            (p) => p.bank_style === 'NaturalBank' && p.x > 40 && p.x < 216 && p.z > 40 && p.z < 216
          );
          if (natPts.length > 0) {
            ruralPt = natPts[Math.floor(natPts.length * 0.3)];
          }
        }
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(16, x, z), ruralPt);
        await sess.waitFrames(4);
        const ruralShot = path.join(outDir, 't2_rural_riverbank_meadow.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), ruralShot);
        res.screenshots.push(ruralShot);

        // 2C. Sculpted Cliff Plateau (with access ramp & shadows) + Mixed Pine/Broadleaf Foliage & Boulders
        const cliffTarget =
          mf?.cliffs?.find((c) => c.ramp_angle_rad !== null && c.ramp_angle_rad !== undefined) ??
          mf?.cliffs?.[0] ??
          { x: 118, z: 32 };
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(19, x, z), cliffTarget);
        await sess.waitFrames(4);
        const cliffShot = path.join(outDir, 't2_cliff_plateau_foliage.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), cliffShot);
        res.screenshots.push(cliffShot);

        // 2D. Mixed Forest + Boulders + Open Meadow close-up (check zero checkerboard & rich natural detail)
        const forestTarget =
          mf?.forests?.find((f) => f.species === 'Mixed' && f.x > 45 && f.x < 210 && f.z > 45 && f.z < 210) ??
          mf?.forests?.[0] ??
          { x: 96, z: 152 };
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(15, x, z), forestTarget);
        await sess.waitFrames(4);
        const forestShot = path.join(outDir, 't2_mixed_forest_meadow_closeup.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), forestShot);
        res.screenshots.push(forestShot);

        // 2E. FoW Tree Hiding + Persistent Battlefield Wear (tread tracks, 3-ring craters, burning & collapsed rubble)
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('forest_garrison_ambush');
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(17, 114, 134);
        });
        await sess.waitFrames(4);

        let wearShotCaptured = false;
        for (let s = 0; s < 14; s++) {
          await stepAndRender(sess, 25, res);
          const bState = await sess.page.evaluate((civKinds) => {
            const vis = window.__RTS__.getVisibleEntitiesSample(128);
            const civ = vis.buildings.find((b) => civKinds.includes(b.kind));
            const perf = window.__RTS__.getRendererPerfStats?.();
            return {
              hpRatio: civ ? civ.hpRatio : 0,
              exists: Boolean(civ),
              rubbleCount: perf?.rubbleCount ?? 0,
              craterCount: perf?.craterCount ?? 0,
            };
          }, [BuildingKind.CivilianLarge, BuildingKind.CivilianSmall]);
          if (bState.rubbleCount > 0 || !bState.exists) {
            await sess.waitFrames(2);
            const wearShot = path.join(outDir, 't2_fow_trees_and_wear.png');
            saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), wearShot);
            res.screenshots.push(wearShot);
            res.metrics.battlefieldWear = bState;
            wearShotCaptured = true;
            break;
          }
        }
        if (!wearShotCaptured) {
          const wearShot = path.join(outDir, 't2_fow_trees_and_wear.png');
          saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), wearShot);
          res.screenshots.push(wearShot);
        }

        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }

    // =========================================================================
    // CHECK 3: Full-Map Composition (2-Team & 4-Team Zoom Trios) + 1920x1080 Vista & HUD Audit
    // =========================================================================
    if (want('check3')) {
      // 3A. 2-Team & 4-Team Full-Map Zoom Trios (1280x720)
      {
        const vp = { width: 1280, height: 720 };
        const res = createSliceResult('terrain_full_map_composition', vp);
        const sess = await createInstrumentedPage(browser, preview.url, vp);
        try {
          await checkEnvironment(sess, preview.headers, res);

          // 2-Team River Town map zoom trio
          await sess.page.evaluate(async () => {
            await window.__RTS__.startBenchmarkDemo(1337, 260);
            await window.__RTS__.setPaused(true);
          });
          await stepAndRender(sess, 20, res);

          const frames2T = [];
          for (const [label, h] of [
            ['Tactical (h=22)', 22],
            ['Mid (h=66)', 66],
            ['Full Map Strategic (h=142)', 142],
          ]) {
            await sess.page.evaluate((hh) => window.__RTS__.setZoom(hh, 128, 128), h);
            await sess.waitFrames(4);
            const buf = await sess.page.screenshot({ type: 'png' });
            if (h === 142) {
              const full2 = path.join(outDir, 't2_full_map_2team.png');
              saveScreenshot(buf, full2);
              res.screenshots.push(full2);
            }
            frames2T.push({ label, subtitle: '2-team Temperate River Town', buffer: buf });
          }
          const trio2 = path.join(outDir, 't2_zoom_trio_2team.png');
          await renderFilmstrip(browser, frames2T, trio2, {
            title: 'RA2+ MAP COMPOSITION: 2-Team Temperate River Town (Tactical -> Mid -> Full Map)',
            columns: 3,
          });
          res.filmstrips.push(trio2);

          // 4-Team Cross-River 32-player skirmish map (omniscient terrain view)
          await sess.page.evaluate(async () => {
            await window.__RTS__.startSkirmish(1337, 32, 4);
            await window.__RTS__.setPaused(true);
            window.__RTS__.setOmniscient?.(true);
          });
          await stepAndRender(sess, 20, res);
          const mf4 = await sess.page.evaluate(() => window.__RTS__.getMapFeatures?.() ?? null);
          res.metrics.fourTeamMapFeatures = mf4
            ? {
                rivers: mf4.rivers?.length ?? 0,
                roads: mf4.roads?.length ?? 0,
                bridges: mf4.bridges?.length ?? 0,
                bridgeAngles: (mf4.bridges || []).map((b) => b.screen_angle_deg),
                plazas: mf4.plazas?.length ?? 0,
                cliffs: mf4.cliffs?.length ?? 0,
              }
            : null;

          const frames4T = [];
          for (const [label, h] of [
            ['4-Team Tactical (h=22)', 22],
            ['4-Team Mid (h=66)', 66],
            ['4-Team Full Map (h=142)', 142],
          ]) {
            await sess.page.evaluate((hh) => window.__RTS__.setZoom(hh, 128, 128), h);
            await sess.waitFrames(4);
            const buf = await sess.page.screenshot({ type: 'png' });
            if (h === 142) {
              const full4 = path.join(outDir, 't2_full_map_4team.png');
              saveScreenshot(buf, full4);
              res.screenshots.push(full4);
            }
            frames4T.push({ label, subtitle: '32p 8v8v8v8 Cross-River', buffer: buf });
          }
          const trio4 = path.join(outDir, 't2_zoom_trio_4team.png');
          await renderFilmstrip(browser, frames4T, trio4, {
            title: 'RA2+ MAP COMPOSITION: 4-Team (8v8v8v8) Cross-River Map (Tactical -> Mid -> Full Map)',
            columns: 3,
          });
          res.filmstrips.push(trio4);

          checkRuntimeErrors(sess, res);
        } finally {
          await sess.close();
        }
        results.push(res);
      }

      // 3B. 1920x1080 Full-Screen Vista + Minimal HUD Audit + Draw Call Budget
      {
        const vp = { width: 1920, height: 1080 };
        const res = createSliceResult('terrain_vista_hud_1920x1080', vp);
        const sess = await createInstrumentedPage(browser, preview.url, vp);
        try {
          await checkEnvironment(sess, preview.headers, res);
          await sess.page.evaluate(async () => {
            await window.__RTS__.loadScenario('combat_ui_stress');
            await window.__RTS__.setPaused(true);
          });
          await stepAndRender(sess, 25, res);
          const vistaShot = path.join(outDir, 't2_vista_1920x1080.png');
          saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 90000 }), vistaShot);
          res.screenshots.push(vistaShot);

          res.metrics.hudAudit = await auditHudLayout(sess, 'terrain_1920x1080', res);
          res.metrics.perfSample = await sess.page.evaluate(() => window.__RTS__.getRendererPerfStats?.() ?? null);
          if ((res.metrics.perfSample?.calls ?? 0) > 65) {
            addFinding(
              res,
              'P1',
              '@web-frontend',
              'DRAW_CALL_BUDGET_EXCEEDED',
              `Draw calls at 1080p tactical zoom = ${res.metrics.perfSample.calls} (expected <= 65)`
            );
          }
          checkRuntimeErrors(sess, res);
        } finally {
          await sess.close();
        }
        results.push(res);
      }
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

  const report = {
    generatedAt: new Date().toISOString(),
    outDir,
    summary: { p0, p1, allGreen: p0 === 0 && p1 === 0 },
    results,
  };
  fs.writeFileSync(path.join(outDir, 'terrain_ra2_report.json'), JSON.stringify(report, null, 2));

  console.log('\n=== RA2+ TERRAIN & MAP OVERHAUL VERIFICATION SUMMARY ===');
  console.log(`Checks: ${results.filter((r) => r.passed).length}/${results.length} passed | P0=${p0} | P1=${p1}`);
  for (const r of results) {
    console.log(`- [${r.passed ? 'PASS' : 'FAIL'}] ${r.sliceId} (${r.viewport}): findings=${r.findings.length}`);
    for (const f of r.findings) {
      console.log(`    ${f.severity} (${f.owner}) [${f.code}]: ${f.message}`);
    }
  }
  console.log(`Report: ${path.join(outDir, 'terrain_ra2_report.json')}`);
  process.exit(p0 === 0 && p1 === 0 ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
