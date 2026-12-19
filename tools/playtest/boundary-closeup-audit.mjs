#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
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
import { saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/boundary_audit_r1';

async function captureZoom(sess, outDir, filename, halfH, x, z, res) {
  await sess.page.evaluate(
    ({ hh, tx, tz }) => {
      window.__RTS__.setZoom(hh, tx, tz);
    },
    { hh: halfH, tx: x, tz: z }
  );
  await sess.waitFrames(4);
  const outPath = path.join(outDir, filename);
  saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), outPath);
  res.screenshots.push(outPath);
  const status = await sess.page.evaluate(() => window.__RTS__.getStatus());
  console.log(`[BOUNDARY] ${filename} -> h=${status.frustumHalfH} at (${x.toFixed(1)}, ${z.toFixed(1)})`);
  return outPath;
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
  const vp = { width: 1280, height: 720 };
  const res = createSliceResult('boundary_closeup_audit', vp);

  try {
    const sess = await createInstrumentedPage(browser, preview.url, vp);
    try {
      await checkEnvironment(sess, preview.headers, res);

      // Load clean 2-team Temperate River Town map (omniscient so b1..b7 show unobstructed terrain boundaries)
      await sess.page.evaluate(async () => {
        await window.__RTS__.startBenchmarkDemo(1337, 60);
        await window.__RTS__.setPaused(true);
      });
      await sess.waitFrames(4);

      const mf = await sess.page.evaluate(() => window.__RTS__.getMapFeatures?.() ?? null);
      if (!mf) throw new Error('window.__RTS__.getMapFeatures() unavailable');

      const b0 = mf.bridges.find((b) => Math.abs(b.screen_angle_deg) <= 5);
      const b90 = mf.bridges.find((b) => Math.abs(Math.abs(b.screen_angle_deg) - 90) <= 5);
      const b45 = mf.bridges.find((b) => Math.abs(Math.abs(b.screen_angle_deg) - 45) <= 5);
      const westPlaza = mf.plazas?.[0] ?? { x: 112, z: 144 };

      // 1. b1_road_grass_curb_junction.png: Road <-> Grass curb + 4-way crosswalk intersection
      if (want('b1')) {
        await captureZoom(
          sess,
          outDir,
          'b1_road_grass_curb_junction.png',
          6.5,
          westPlaza.x - 2.5,
          westPlaza.z + 2.5,
          res
        );
      }

      // 2. b2_bridge_0deg_abutment.png: 0° Bridge <-> Road ramp abutment & UrbanSeawall/water join
      if (want('b2') && b0) {
        await captureZoom(sess, outDir, 'b2_bridge_0deg_abutment.png', 6.5, b0.x0, b0.z0, res);
      }

      // 3. b3_bridge_45deg_abutment.png: 45° Diagonal Bridge <-> Highway ramp abutment & riverbank
      if (want('b3') && b45) {
        await captureZoom(sess, outDir, 'b3_bridge_45deg_abutment.png', 6.5, b45.x0, b45.z0, res);
      }

      // 4. b4_bridge_90deg_abutment.png: 90° Vertical Bridge <-> Highway ramp abutment & riverbank
      if (want('b4') && b90) {
        await captureZoom(sess, outDir, 'b4_bridge_90deg_abutment.png', 6.5, b90.x0, b90.z0, res);
      }

      // 5. b5_rural_riverbank_water.png: Curved Rural Riverbank <-> Sand/Pebble <-> Water <-> Meadow
      if (want('b5')) {
        let ruralShore = { x: 102, z: 102 };
        if (mf.rivers?.[0]?.points) {
          const natPts = mf.rivers[0].points.filter(
            (p) => p.bank_style === 'NaturalBank' && p.x > 45 && p.x < 210 && p.z > 45 && p.z < 210
          );
          if (natPts.length > 0) {
            const p = natPts[Math.floor(natPts.length * 0.32)];
            ruralShore = { x: p.x + p.half_width * 0.55, z: p.z - p.half_width * 0.35 };
          }
        }
        await captureZoom(sess, outDir, 'b5_rural_riverbank_water.png', 6.0, ruralShore.x, ruralShore.z, res);
      }

      // 6. b6_plaza_seawall_water.png: Urban Plaza <-> Road <-> Curved Cut-Stone Seawall <-> Water
      if (want('b6')) {
        let seawallCorner = { x: westPlaza.x + 8.5, z: westPlaza.z - 2.5 };
        if (mf.rivers?.[0]?.points) {
          const seaPts = mf.rivers[0].points.filter((p) => p.bank_style === 'UrbanSeawall');
          if (seaPts.length >= 4) {
            const p = seaPts[Math.floor(seaPts.length * 0.2)];
            seawallCorner = { x: p.x - 4.5, z: p.z + 3.5 };
          }
        }
        await captureZoom(
          sess,
          outDir,
          'b6_plaza_seawall_water.png',
          6.5,
          seawallCorner.x,
          seawallCorner.z,
          res
        );
      }

      // 7. b7_cliff_ramp_meadow_dirt.png: Sculpted Cliff Rock <-> Meadow <-> Ramp & Boulder grounding
      if (want('b7')) {
        const cliff =
          mf.cliffs?.find((c) => c.ramp_angle_rad !== null && c.ramp_angle_rad !== undefined) ??
          mf.cliffs?.[0] ??
          { x: 118, z: 32 };
        await captureZoom(sess, outDir, 'b7_cliff_ramp_meadow_dirt.png', 7.5, cliff.x + 2, cliff.z + 2, res);
      }

      // 7b. Bonus close-up of DirtTrack <-> UrbanStreet <-> Meadow <-> Forest boundary!
      if (want('b7b')) {
        const dirt = mf.roads?.find((r) => r.kind === 'DirtTrack');
        if (dirt && dirt.points?.length >= 2) {
          const dp = dirt.points[dirt.points.length - 1];
          await captureZoom(sess, outDir, 'b7b_dirt_track_road_forest.png', 6.5, dp[0], dp[1], res);
        }
      }

      // 8. b8_fow_boundary_closeup.png: Unexplored <-> Shroud <-> Live Vision FoW boundary
      if (want('b8')) {
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('forest_garrison_ambush');
          await window.__RTS__.setPaused(true);
        });
        await stepAndRender(sess, 12, res);
        await captureZoom(sess, outDir, 'b8_fow_boundary_closeup.png', 7.5, 118.5, 131.5, res);
      }

      checkRuntimeErrors(sess, res);
    } finally {
      await sess.close();
    }
  } finally {
    await browser.close();
    await preview.stop();
  }

  const reportPath = path.join(outDir, 'boundary_audit_report.json');
  fs.writeFileSync(reportPath, JSON.stringify({ generatedAt: new Date().toISOString(), result: res }, null, 2));
  console.log(`\nCaptured ${res.screenshots.length} ultra-close-up boundary PNGs -> ${outDir}`);
  process.exit(res.passed ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
