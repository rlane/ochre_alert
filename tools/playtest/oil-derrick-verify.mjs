#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import {
  createInstrumentedPage,
  launchPlaytestBrowser,
  startVitePreview,
} from './lib/browser.mjs';
import {
  BuildingFlags,
  BuildingKind,
  UnitKind,
  addFinding,
  auditHudLayout,
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
  getSelectedSummary,
  projectWorld,
  realClickScreen,
  realDragBox,
  stepAndRender,
} from './lib/checks.mjs';
import { renderBurstStrip, renderFilmstrip, saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/oil_derrick_r1';

async function getDerricks(page) {
  return page.evaluate((kind) => {
    const vis = window.__RTS__.getVisibleEntitiesSample(256);
    return vis.buildings.filter((b) => b.kind === kind);
  }, BuildingKind.OilDerrick);
}

async function getDerrickById(page, entityId) {
  return page.evaluate((eid) => {
    const vis = window.__RTS__.getVisibleEntitiesSample(256);
    return vis.buildings.find((b) => b.entityId === eid) ?? null;
  }, entityId);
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
    // CHECK 1: oil_derrick_capture — Indestructibility, 3D AABB Picking, Minimal HUD,
    //          Solo 60s Capture Rate, 3-Eng Coop 20s Capture, +1/s HUD Income, Rocking Pumpjack
    // =========================================================================
    if (want('check1')) {
      const vp = { width: 1280, height: 720 };
      const res = createSliceResult('oil_derrick_capture_mechanics', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);

        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('oil_derrick_capture');
          await window.__RTS__.setPaused(true);
          // Zoom out briefly to discover all visible Oil Derricks
          window.__RTS__.setZoom(140, 128, 128);
        });
        await sess.waitFrames(4);

        const initialDerricks = await getDerricks(sess.page);
        const owned0 = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
        const engineers = owned0.filter((u) => u.kind === UnitKind.Engineer);
        const tanks = owned0.filter((u) => u.kind === UnitKind.Tank);

        // Identify SW hilltop Derrick (y > 2.5, has 3 Engineers nearby) & Flank Derrick (y <= 2.5, has 1 Engineer nearby)
        const hilltopDerrick = initialDerricks.find((d) => d.y > 2.5 && d.team === 255) ?? initialDerricks[0];
        const flankDerrick = initialDerricks.find((d) => d.y <= 2.5 && d.team === 255) ?? initialDerricks[1];

        res.metrics.initialSetup = {
          derrickCount: initialDerricks.length,
          engineerCount: engineers.length,
          tankCount: tanks.length,
          hilltopDerrick,
          flankDerrick,
        };

        if (!hilltopDerrick || !flankDerrick) {
          addFinding(
            res,
            'P0',
            '@rust-sim',
            'OIL_DERRICK_SCENARIO_MISSING',
            `Expected hilltop & flank Oil Derricks in oil_derrick_capture, found ${initialDerricks.length}`
          );
        } else {
          // 1A. Full 3D Ray-vs-AABB Click Picking + Clean Minimal Neutral HUD Card
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(12, x, z), hilltopDerrick);
          await sess.waitFrames(4);

          const probes = [
            { label: 'NE_pad', dx: 1.45, dy: 0.45, dz: -1.45 },
            { label: 'NW_pad', dx: -1.45, dy: 0.45, dz: -1.45 },
            { label: 'SE_pad', dx: 1.45, dy: 0.45, dz: 1.45 },
            { label: 'tower_top', dx: 0.0, dy: 3.4, dz: 0.0 },
          ];
          const nearUnits = await sess.page.evaluate(() => window.__RTS__.getVisibleEntitiesSample(128).units);
          let pickHits = 0;
          let pickAttempts = 0;
          const pickDetails = [];
          for (const p of probes) {
            const pt = await projectWorld(
              sess.page,
              hilltopDerrick.x + p.dx,
              hilltopDerrick.y + p.dy,
              hilltopDerrick.z + p.dz
            );
            if (!pt || !pt.visible) continue;
            if (nearUnits.some((u) => Math.hypot(u.sx - pt.x, u.sy - pt.y) < 16)) {
              pickDetails.push({ label: p.label, skipped: 'unit_occluded' });
              continue;
            }
            pickAttempts++;
            await sess.page.keyboard.press('Escape');
            await sess.waitFrames(1);
            await realClickScreen(sess, pt.x, pt.y, 'left');
            await sess.waitFrames(2);
            const selB = await sess.page.evaluate(() => ({
              ids: window.__RTS__.getSelectedBuildingIds?.() ?? [],
              summary: window.__RTS__.getSelectedSummary(),
            }));
            const ok =
              selB.ids.includes(hilltopDerrick.entityId) ||
              selB.summary?.buildingId === hilltopDerrick.entityId;
            if (ok) pickHits++;
            pickDetails.push({ label: p.label, ok, selected: selB.ids });
          }

          const neutralHudText = await sess.page.evaluate(() => {
            const panel = document.querySelector('#selection-panel, .hud-bottom-left, #hud-selection');
            return (panel ? panel.innerText : document.body.innerText).replace(/\s+/g, ' ');
          });
          res.metrics.aabbPick = { hits: pickHits, attempts: pickAttempts, details: pickDetails, neutralHudText };

          if (pickAttempts > 0 && pickHits < pickAttempts) {
            addFinding(
              res,
              'P1',
              '@web-frontend',
              'OIL_DERRICK_AABB_PICK_MISS',
              `Oil Derrick missed 3D AABB outer clicks (${pickHits}/${pickAttempts}): ${JSON.stringify(pickDetails)}`
            );
          }
          if (!/OIL DERRICK/i.test(neutralHudText) || !/Neutral/i.test(neutralHudText)) {
            addFinding(
              res,
              'P1',
              '@web-frontend',
              'OIL_DERRICK_HUD_TEXT',
              `Expected minimal "OIL DERRICK" + "Neutral" card, got: ${neutralHudText}`
            );
          }
          if (/\d+%\s*HP/i.test(neutralHudText)) {
            addFinding(
              res,
              'P1',
              '@web-frontend',
              'OIL_DERRICK_SHOWS_HP',
              `Indestructible Oil Derrick HUD should not display HP%: ${neutralHudText}`
            );
          }

          const neutralShot = path.join(outDir, 'od_neutral_hilltop_closeup.png');
          saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), neutralShot);
          res.screenshots.push(neutralShot);

          // 1B. Indestructibility Check: order friendly Tank to attack hilltop Oil Derrick, step 60 ticks
          if (tanks.length > 0) {
            const tank = tanks[0];
            await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(14, x, z), {
              x: (tank.x + hilltopDerrick.x) * 0.5,
              z: (tank.z + hilltopDerrick.z) * 0.5,
            });
            await sess.waitFrames(2);
            const visTank = await sess.page.evaluate((eid) => {
              return window.__RTS__.getVisibleEntitiesSample(128).units.find((u) => u.entityId === eid) ?? null;
            }, tank.entityId);
            if (visTank) {
              await realClickScreen(sess, visTank.sx, visTank.sy, 'left');
              await sess.waitFrames(1);
              const dPt = await projectWorld(sess.page, hilltopDerrick.x, hilltopDerrick.y + 1.2, hilltopDerrick.z);
              await realClickScreen(sess, dPt.x, dPt.y, 'right');
              await stepAndRender(sess, 60, res);
            }
            const afterAttack = await getDerrickById(sess.page, hilltopDerrick.entityId);
            res.metrics.indestructibility = afterAttack;
            if (!afterAttack || afterAttack.hpRatio < 0.999 || (afterAttack.flags & BuildingFlags.Ruined) !== 0) {
              addFinding(
                res,
                'P0',
                '@rust-sim',
                'OIL_DERRICK_TOOK_DAMAGE',
                `Oil Derrick must be strictly indestructible; after Tank attack: ${JSON.stringify(afterAttack)}`
              );
            }
          }

          // 1C. Solo 60s Capture Rate Check on Off-Road Flank Oil Derrick
          const flankEng = engineers
            .slice()
            .sort(
              (a, b) =>
                Math.hypot(a.x - flankDerrick.x, a.z - flankDerrick.z) -
                Math.hypot(b.x - flankDerrick.x, b.z - flankDerrick.z)
            )[0];
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(11, x, z), flankDerrick);
          await sess.waitFrames(3);
          const flankShot = path.join(outDir, 'od_flank_town_derrick.png');
          saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), flankShot);
          res.screenshots.push(flankShot);

          const visFlankEng = await sess.page.evaluate((eid) => {
            return window.__RTS__.getVisibleEntitiesSample(128).units.find((u) => u.entityId === eid) ?? null;
          }, flankEng.entityId);
          if (visFlankEng) {
            await realClickScreen(sess, visFlankEng.sx, visFlankEng.sy, 'left');
            await sess.waitFrames(2);
            const fPt = await projectWorld(sess.page, flankDerrick.x, flankDerrick.y + 1.2, flankDerrick.z);
            await realClickScreen(sess, fPt.x, fPt.y, 'right');

            // Step until Engineer arrives and BLDG_FLAG_CAPTURING activates
            let capStart = null;
            for (let s = 0; s < 12; s++) {
              await stepAndRender(sess, 10, res);
              const d = await getDerrickById(sess.page, flankDerrick.entityId);
              if (d && (d.flags & BuildingFlags.Capturing) !== 0 && d.buildProgress > 0.005) {
                capStart = d;
                break;
              }
            }
            if (!capStart) {
              addFinding(
                res,
                'P0',
                '@rust-sim',
                'SOLO_CAPTURE_NOT_STARTED',
                `1 Engineer RMB on flank Oil Derrick did not trigger BLDG_FLAG_CAPTURING`
              );
            } else {
              // Step exactly 200 ticks (10.0s) -> expect delta = 10/60 = 0.1667!
              await stepAndRender(sess, 200, res);
              const capAfter10s = await getDerrickById(sess.page, flankDerrick.entityId);
              const delta10s = capAfter10s ? capAfter10s.buildProgress - capStart.buildProgress : 0;
              res.metrics.soloCapture = {
                startProgress: Number(capStart.buildProgress.toFixed(4)),
                after10sProgress: capAfter10s ? Number(capAfter10s.buildProgress.toFixed(4)) : null,
                delta10s: Number(delta10s.toFixed(4)),
                expectedDelta10s: 0.1667,
                captureTeam: capAfter10s?.garrison ?? null,
                capturingFlag: Boolean((capAfter10s?.flags ?? 0) & BuildingFlags.Capturing),
              };
              if (Math.abs(delta10s - 10 / 60) > 0.025) {
                addFinding(
                  res,
                  'P1',
                  '@rust-sim',
                  'SOLO_CAPTURE_RATE_MISMATCH',
                  `Solo 10s capture delta=${delta10s.toFixed(4)}, expected ~0.1667 (60s total)`
                );
              }
              // Select the capturing Oil Derrick to verify live "Capturing (XX%)" pill & blue bar!
              const fPtSel = await projectWorld(sess.page, flankDerrick.x, flankDerrick.y + 1.5, flankDerrick.z);
              await realClickScreen(sess, fPtSel.x, fPtSel.y, 'left');
              await sess.waitFrames(2);
              const soloShot = path.join(outDir, 'od_solo_capturing_progress.png');
              saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), soloShot);
              res.screenshots.push(soloShot);
            }
          }

          // 1D. 3-Engineer Cooperative 20s Capture + Live HUD Income (+10/s -> +11/s) + Rocking Pumpjack Burst!
          const incomeBefore = await sess.page.evaluate(() => {
            const el = document.getElementById('hud-income');
            return el ? el.textContent.trim() : null;
          });
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(13, x, z), hilltopDerrick);
          await sess.waitFrames(3);

          // Box-select the 3 Engineers around hilltop Derrick (excluding Tank)
          const hillEngs = engineers
            .filter((e) => Math.hypot(e.x - hilltopDerrick.x, e.z - hilltopDerrick.z) < 10)
            .slice(0, 3);
          const engPts = [];
          for (const e of hillEngs) {
            const p = await projectWorld(sess.page, e.x, hilltopDerrick.y + 0.5, e.z);
            if (p && p.visible) engPts.push(p);
          }
          if (engPts.length >= 2) {
            const minX = Math.max(20, Math.min(...engPts.map((p) => p.x)) - 22);
            const maxX = Math.min(1260, Math.max(...engPts.map((p) => p.x)) + 22);
            const minY = Math.max(70, Math.min(...engPts.map((p) => p.y)) - 22);
            const maxY = Math.min(650, Math.max(...engPts.map((p) => p.y)) + 22);
            await realDragBox(sess, minX, minY, maxX, maxY, 'left');
            await sess.waitFrames(2);
          }
          const selCoop = await getSelectedSummary(sess.page);
          const hPt = await projectWorld(sess.page, hilltopDerrick.x, hilltopDerrick.y + 1.2, hilltopDerrick.z);
          await realClickScreen(sess, hPt.x, hPt.y, 'right');

          // Step 200 ticks (10.0s): with 3 Engineers, capture should be ~45%-55%!
          await stepAndRender(sess, 200, res);
          const coopMid = await getDerrickById(sess.page, hilltopDerrick.entityId);
          const coopShot = path.join(outDir, 'od_coop_3eng_capturing.png');
          saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), coopShot);
          res.screenshots.push(coopShot);

          // Step another 240 ticks (12.0s, total 22s > 20s): hilltop Oil Derrick must complete capture!
          await stepAndRender(sess, 240, res);
          const coopDone = await getDerrickById(sess.page, hilltopDerrick.entityId);
          const incomeAfter = await sess.page.evaluate(() => {
            const el = document.getElementById('hud-income');
            return el ? el.textContent.trim() : null;
          });

          // Select captured hilltop Derrick to verify HUD card ("Team 1 (+1/s per player)")
          await realClickScreen(sess, hPt.x, hPt.y, 'left');
          await sess.waitFrames(2);
          const capturedHudText = await sess.page.evaluate(() => {
            const panel = document.querySelector('#selection-panel, .hud-bottom-left, #hud-selection');
            return (panel ? panel.innerText : document.body.innerText).replace(/\s+/g, ' ');
          });
          const capturedShot = path.join(outDir, 'od_captured_hilltop_hud.png');
          saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), capturedShot);
          res.screenshots.push(capturedShot);

          res.metrics.coopCapture = {
            selectedEngineers: selCoop.byKind?.engineer ?? 0,
            mid10sProgress: coopMid ? Number(coopMid.buildProgress.toFixed(4)) : null,
            finalTeam: coopDone?.team ?? null,
            finalCapturingFlag: Boolean((coopDone?.flags ?? 0) & BuildingFlags.Capturing),
            incomeBefore,
            incomeAfter,
            capturedHudText,
          };

          if ((coopMid?.buildProgress ?? 0) < 0.30 || (coopMid?.buildProgress ?? 1) > 0.75) {
            addFinding(
              res,
              'P1',
              '@rust-sim',
              'COOP_CAPTURE_SPEED_OFF',
              `3-Engineer 10s progress=${coopMid?.buildProgress}, expected ~0.45-0.55`
            );
          }
          if (coopDone?.team !== 0) {
            addFinding(
              res,
              'P0',
              '@rust-sim',
              'COOP_CAPTURE_DID_NOT_FLIP',
              `Hilltop Oil Derrick did not flip to team 0 after 22s of 3-Engineer capture: ${JSON.stringify(coopDone)}`
            );
          }
          if (incomeBefore !== '+10/s' || !/\+1[12]\/s/.test(incomeAfter || '')) {
            addFinding(
              res,
              'P1',
              '@web-frontend',
              'HUD_INCOME_NOT_UPDATED',
              `Expected top-right #hud-income to update from +10/s to +11/s (or +12/s if flank also finished), got ${incomeBefore} -> ${incomeAfter}`
            );
          }

          // 1E. Animated Rocking Pumpjack 0.15s Burst Strip (zoomed ultra-close h=6.5 on captured Oil Derrick!)
          await sess.page.evaluate(({ x, z }) => {
            window.__RTS__.setZoom(6.5, x, z);
            window.__RTS__.setPaused(false);
          }, hilltopDerrick);
          await sess.waitFrames(2);
          const pumpFrames = [];
          for (let f = 0; f < 6; f++) {
            // Advance ~3 render frames per capture so pumpjack visibly cycles through its full up/down stroke!
            await sess.waitFrames(3);
            pumpFrames.push({
              label: `Stroke frame #${f + 1}`,
              subtitle: `Captured Team 1 (live pumpjack)`,
              buffer: await sess.page.screenshot({ type: 'png', timeout: 60000 }),
            });
          }
          await sess.page.evaluate(() => window.__RTS__.setPaused(true));
          const pumpBurstPath = path.join(outDir, 'od_burst_pumpjack_rocking.png');
          await renderBurstStrip(browser, pumpFrames, pumpBurstPath, {
            title: 'OIL DERRICK ANIMATED ROCKING PUMPJACK: Captured Walking-Beam Cycle (Ultra-Closeup h=6.5)',
            blind: false,
          });
          res.filmstrips.push(pumpBurstPath);
        }

        res.metrics.hudAudit = await auditHudLayout(sess, 'oil_derrick_1280x720', res);
        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }

    // =========================================================================
    // CHECK 2: 2-Team & 4-Team Oil Derrick Map Placement, Grounding & Strategic Icons
    // =========================================================================
    if (want('check2')) {
      const vp = { width: 1280, height: 720 };
      const res = createSliceResult('oil_derrick_maps_and_strategic_icons', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);

        // 2A. 2-Team Map (startBenchmarkDemo omniscient)
        await sess.page.evaluate(async () => {
          await window.__RTS__.startBenchmarkDemo(1337, 60);
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(142, 128, 128);
        });
        await sess.waitFrames(4);
        const derricks2T = await getDerricks(sess.page);
        const strat2T = path.join(outDir, 'od_strategic_icons_2team.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), strat2T);
        res.screenshots.push(strat2T);

        // Ultra-close-up grounding shot of a 2-team hilltop Oil Derrick!
        const hill2T = derricks2T.find((d) => d.y > 2.5) ?? derricks2T[0];
        if (hill2T) {
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(9.5, x, z), hill2T);
          await sess.waitFrames(4);
          const g2 = path.join(outDir, 'od_2team_hilltop_grounding.png');
          saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), g2);
          res.screenshots.push(g2);
        }

        // 2B. 4-Team Map (startSkirmish 32p 4-team): verify 4 symmetric hilltops + scout nearest hilltop Oil Derrick!
        await sess.page.evaluate(async () => {
          await window.__RTS__.startSkirmish(1337, 32, 4);
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(142, 128, 128);
        });
        await sess.waitFrames(4);
        const mf4 = await sess.page.evaluate(() => window.__RTS__.getMapFeatures?.() ?? null);
        const cliffs4 = mf4?.cliffs ?? [];

        // Send starting Engineer to the nearest 4-team hilltop so live FoW reveals the hilltop Oil Derrick!
        const eng4 = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).find(
          (u) => u.kind === UnitKind.Engineer
        );
        let nearestCliff = cliffs4[0];
        if (eng4 && cliffs4.length > 0) {
          nearestCliff = cliffs4
            .slice()
            .sort((a, b) => Math.hypot(a.x - eng4.x, a.z - eng4.z) - Math.hypot(b.x - eng4.x, b.z - eng4.z))[0];
          await sess.page.evaluate(
            ({ x, z }) => window.__RTS__.setZoom(38, x, z),
            { x: (eng4.x + nearestCliff.x) * 0.5, z: (eng4.z + nearestCliff.z) * 0.5 }
          );
          await sess.waitFrames(2);
          const eVis = await sess.page.evaluate((eid) => {
            return window.__RTS__.getVisibleEntitiesSample(128).units.find((u) => u.entityId === eid) ?? null;
          }, eng4.entityId);
          if (eVis) {
            await realClickScreen(sess, eVis.sx, eVis.sy, 'left');
            await sess.waitFrames(1);
            const cPt = await projectWorld(sess.page, nearestCliff.x, 3.5, nearestCliff.z);
            if (cPt && cPt.visible) {
              await realClickScreen(sess, cPt.x, cPt.y, 'right');
            }
          }
          // Step until our Engineer scouts the hilltop Oil Derrick (max 300 ticks = 15s)
          for (let s = 0; s < 15; s++) {
            await stepAndRender(sess, 20, res);
            const dNow = await getDerricks(sess.page);
            if (dNow.length > 0) break;
          }
        }

        await sess.page.evaluate(() => window.__RTS__.setZoom(142, 128, 128));
        await sess.waitFrames(3);
        const derricks4T = await getDerricks(sess.page);
        const strat4T = path.join(outDir, 'od_strategic_icons_4team.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), strat4T);
        res.screenshots.push(strat4T);

        const hill4T = derricks4T[0];
        if (hill4T) {
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(9.5, x, z), hill4T);
          await sess.waitFrames(4);
          const g4 = path.join(outDir, 'od_4team_hilltop_grounding.png');
          saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), g4);
          res.screenshots.push(g4);
        }

        res.metrics.mapPlacement = {
          twoTeamCount: derricks2T.length,
          twoTeamCoords: derricks2T.map((d) => ({ x: Number(d.x.toFixed(1)), y: Number(d.y.toFixed(2)), z: Number(d.z.toFixed(1)) })),
          fourTeamCliffs: cliffs4.length,
          fourTeamRevealedDerricks: derricks4T.length,
          fourTeamCoords: derricks4T.map((d) => ({ x: Number(d.x.toFixed(1)), y: Number(d.y.toFixed(2)), z: Number(d.z.toFixed(1)) })),
        };

        if (derricks2T.length < 4) {
          addFinding(res, 'P1', '@rust-sim', 'TWO_TEAM_DERRICK_COUNT', `Expected >= 4 Oil Derricks on 2-team map, found ${derricks2T.length}`);
        }
        if (cliffs4.length < 4 || derricks4T.length < 1) {
          addFinding(
            res,
            'P1',
            '@rust-sim',
            'FOUR_TEAM_DERRICK_MISSING',
            `Expected 4 symmetric hilltops and >=1 revealed hilltop Oil Derrick on 4-team map, got cliffs=${cliffs4.length}, revealed=${derricks4T.length}`
          );
        }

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
  const reportPath = path.join(outDir, 'oil_derrick_report.json');
  fs.writeFileSync(reportPath, JSON.stringify({ generatedAt: new Date().toISOString(), summary: { p0, p1, allGreen: p0 === 0 && p1 === 0 }, results }, null, 2));

  console.log('\n=== OIL DERRICK VERIFICATION SUMMARY ===');
  console.log(`Checks: ${results.filter((r) => r.passed).length}/${results.length} passed | P0=${p0} | P1=${p1}`);
  for (const r of results) {
    console.log(`- [${r.passed ? 'PASS' : 'FAIL'}] ${r.sliceId}: findings=${r.findings.length}`);
    for (const f of r.findings) {
      console.log(`    ${f.severity} (${f.owner}) [${f.code}]: ${f.message}`);
    }
  }
  console.log(`Report: ${reportPath}`);
  process.exit(p0 === 0 && p1 === 0 ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
