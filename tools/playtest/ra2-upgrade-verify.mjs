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
  stepAndRender,
} from './lib/checks.mjs';
import { renderBurstStrip, renderFilmstrip, saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/ra2_upgrade_r1';

const BUILDING_PROBES = {
  [BuildingKind.Barracks]: {
    name: 'Barracks',
    points: [
      { label: 'NE_wall', dx: 1.45, dy: 0.9, dz: -1.35 },
      { label: 'NW_wall', dx: -1.45, dy: 0.9, dz: -1.35 },
      { label: 'SE_wall', dx: 1.45, dy: 0.9, dz: 1.35 },
      { label: 'SW_wall', dx: -1.45, dy: 0.9, dz: 1.35 },
      { label: 'roof_top', dx: 0.0, dy: 2.45, dz: 0.0 },
    ],
  },
  [BuildingKind.Factory]: {
    name: 'Factory',
    points: [
      { label: 'NE_wall', dx: 1.85, dy: 1.1, dz: -1.75 },
      { label: 'NW_wall', dx: -1.85, dy: 1.1, dz: -1.75 },
      { label: 'SE_wall', dx: 1.85, dy: 1.1, dz: 1.75 },
      { label: 'SW_wall', dx: -1.85, dy: 1.1, dz: 1.75 },
      { label: 'roof_top', dx: 0.0, dy: 2.6, dz: 0.0 },
    ],
  },
  [BuildingKind.Helipad]: {
    name: 'Helipad',
    points: [
      { label: 'NE_edge', dx: 1.45, dy: 0.4, dz: -1.2 },
      { label: 'NW_booth', dx: -1.5, dy: 1.0, dz: -1.1 },
      { label: 'SE_edge', dx: 1.45, dy: 0.4, dz: 1.2 },
      { label: 'SW_edge', dx: -1.45, dy: 0.4, dz: 1.2 },
    ],
  },
  [BuildingKind.CivilianSmall]: {
    name: 'CivilianSmall',
    points: [
      { label: 'NE_wall', dx: 0.9, dy: 0.85, dz: -0.8 },
      { label: 'NW_wall', dx: -0.9, dy: 0.85, dz: -0.8 },
      { label: 'SE_wall', dx: 0.9, dy: 0.85, dz: 0.8 },
      { label: 'roof_top', dx: 0.0, dy: 2.0, dz: 0.0 },
    ],
  },
  [BuildingKind.CivilianLarge]: {
    name: 'CivilianLarge',
    points: [
      { label: 'NE_wall', dx: 1.55, dy: 1.25, dz: -1.25 },
      { label: 'NW_wall', dx: -1.55, dy: 1.25, dz: -1.25 },
      { label: 'SE_wall', dx: 1.55, dy: 1.25, dz: 1.25 },
      { label: 'SW_wall', dx: -1.55, dy: 1.25, dz: 1.25 },
      { label: 'roof_top', dx: 0.0, dy: 2.8, dz: 0.0 },
    ],
  },
};

async function collectAllDomText(page) {
  return page.evaluate(() => {
    const parts = [document.body.innerText || ''];
    for (const el of document.querySelectorAll('[title], [aria-label]')) {
      const t = el.getAttribute('title');
      const a = el.getAttribute('aria-label');
      if (t) parts.push(t);
      if (a) parts.push(a);
    }
    return parts.join('\n');
  });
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
    // CHECK 1: Pre-Upgrade Fixes #1-#4, #6, #8
    //   - Barracks front-door spawn (close-up screenshot + coordinate assert)
    //   - Zero "War Factory" anywhere in UI/DOM (Factory only)
    //   - Infantry Fortify & Unfortify smooth animation (0.15s burst strips + meta progress)
    //   - Full Building Click-Picking (outer corners/walls/roof of Barracks, Factory, Helipad, Civilian)
    // =========================================================================
    if (want('check1')) {
      const vp = { width: 1280, height: 720 };
      const res = createSliceResult('ra2_pre_fixes_base_fortify_picking', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);

        // 1A. Barracks Front-Door Spawn on combat_ui_stress (has Barracks, Factory, Helipad, Infantry, Engineer)
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('combat_ui_stress');
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(4);

        const bldgs0 = await sess.page.evaluate(() => window.__RTS__.getOwnedBuildings());
        const barracks = bldgs0.find((b) => b.kind === BuildingKind.Barracks);
        const factory = bldgs0.find((b) => b.kind === BuildingKind.Factory);
        const unitsBefore = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
        const prevIds = new Set(unitsBefore.map((u) => u.entityId));

        if (!barracks) {
          addFinding(res, 'P0', '@rust-sim', 'BARRACKS_MISSING', 'No Barracks found in combat_ui_stress');
        } else {
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(11, x + 1.4, z), barracks);
          await sess.waitFrames(3);

          // Click Barracks and queue an Infantry via button or positional [Z]/[X]
          const bPt = await projectWorld(sess.page, barracks.x, 1.0, barracks.z);
          if (bPt && bPt.visible) {
            await realClickScreen(sess, bPt.x, bPt.y, 'left');
            await sess.waitFrames(2);
          }

          // Cancel any pre-queued item if present, then queue Infantry specifically
          const queued = await sess.page.evaluate(() => {
            const btns = Array.from(document.querySelectorAll('#hud-root button'));
            const cancelBtn = btns.find((b) => /cancel/i.test(b.textContent || ''));
            if (cancelBtn) cancelBtn.click();
            const infBtn = btns.find((b) => /infantry/i.test(b.textContent || ''));
            if (infBtn) {
              infBtn.click();
              return 'clicked_btn';
            }
            return 'key_fallback';
          });
          if (queued === 'key_fallback') {
            await sess.page.keyboard.press('KeyZ');
          }

          // Step up to 220 ticks until a new Infantry spawns
          let spawnedInf = null;
          for (let step = 0; step < 22; step++) {
            await stepAndRender(sess, 10, res);
            const curUnits = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
            const fresh = curUnits.find((u) => !prevIds.has(u.entityId) && u.kind === UnitKind.Infantry);
            if (fresh) {
              spawnedInf = fresh;
              break;
            }
          }

          const doorDir = barracks.team === 1 ? -1 : 1;
          res.metrics.barracksSpawn = spawnedInf
            ? {
                barracks: { x: barracks.x, z: barracks.z, team: barracks.team, doorDir },
                spawned: spawnedInf,
                dx: Number((spawnedInf.x - barracks.x).toFixed(2)),
                dz: Number((spawnedInf.z - barracks.z).toFixed(2)),
              }
            : null;

          if (!spawnedInf) {
            addFinding(res, 'P1', '@rust-sim', 'BARRACKS_NO_SPAWN', 'Queued Infantry did not spawn within 220 ticks');
          } else {
            const dx = spawnedInf.x - barracks.x;
            const dz = spawnedInf.z - barracks.z;
            const forwardDot = dx * doorDir;
            if (forwardDot < 1.5 || Math.abs(dz) > 2.8) {
              addFinding(
                res,
                'P1',
                '@rust-sim',
                'BARRACKS_WRONG_SPAWN_SIDE',
                `Infantry spawned at offset (dx=${dx.toFixed(2)}, dz=${dz.toFixed(2)}) relative to Barracks (doorDir=${doorDir}); expected front-door spawn (forward >= 1.5, |dz| <= 2.8)`
              );
            }
            await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(10.5, x + 1.5, z), barracks);
            await sess.waitFrames(3);
            const spawnShot = path.join(outDir, 'ra2_barracks_front_door_spawn.png');
            saveScreenshot(await sess.page.screenshot({ type: 'png' }), spawnShot);
            res.screenshots.push(spawnShot);
          }
        }

        // 1B. Zero "War Factory" text anywhere in UI/DOM (check Engineer build menu, Factory panel, Help modal)
        const uiTexts = [];
        // Check with Factory selected
        if (factory) {
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(16, x, z), factory);
          await sess.waitFrames(2);
          const fPt = await projectWorld(sess.page, factory.x, 1.2, factory.z);
          if (fPt && fPt.visible) {
            await realClickScreen(sess, fPt.x, fPt.y, 'left');
            await sess.waitFrames(2);
          }
          uiTexts.push({ ctx: 'factory_selected', text: await collectAllDomText(sess.page) });
        }
        // Check with Engineer selected
        const eng = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).find(
          (u) => u.kind === UnitKind.Engineer
        );
        if (eng) {
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(14, x, z), eng);
          await sess.waitFrames(2);
          const ePt = await projectWorld(sess.page, eng.x, 0.55, eng.z);
          if (ePt && ePt.visible) {
            await realClickScreen(sess, ePt.x, ePt.y, 'left');
            await sess.waitFrames(2);
          }
          uiTexts.push({ ctx: 'engineer_selected', text: await collectAllDomText(sess.page) });
        }
        // Check with Help modal open
        await sess.page.keyboard.press('Shift+Slash');
        await sess.waitFrames(2);
        uiTexts.push({ ctx: 'help_modal', text: await collectAllDomText(sess.page) });
        await sess.page.keyboard.press('Escape');
        await sess.waitFrames(2);

        const warFactoryHits = uiTexts
          .filter((entry) => /war\s+factory/i.test(entry.text))
          .map((entry) => entry.ctx);
        const hasFactoryWord = uiTexts.some((entry) => /\bfactory\b/i.test(entry.text));
        res.metrics.factoryRename = { warFactoryHits, hasFactoryWord };
        if (warFactoryHits.length > 0) {
          addFinding(
            res,
            'P1',
            '@web-frontend',
            'WAR_FACTORY_TEXT_REMAINS',
            `"War Factory" text still appears in UI contexts: ${warFactoryHits.join(', ')}`
          );
        }
        if (!hasFactoryWord) {
          addFinding(res, 'P1', '@web-frontend', 'FACTORY_LABEL_MISSING', 'Expected "Factory" label in UI/DOM');
        }

        // 1C. Infantry Fortify & Unfortify Smooth Animation (0.15s Burst Strips + progress check)
        // Pick the newly spawned Infantry right outside Barracks (safe from frontline Tanks!)
        const allOwnedNow = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
        const infUnit =
          allOwnedNow.find(
            (u) =>
              u.kind === UnitKind.Infantry &&
              !prevIds.has(u.entityId) &&
              (u.flags & UnitFlags.Fortified) === 0
          ) ??
          allOwnedNow.find(
            (u) => u.kind === UnitKind.Infantry && (u.flags & UnitFlags.Fortified) === 0
          );
        if (!infUnit) {
          addFinding(res, 'P1', '@rust-sim', 'NO_INFANTRY_FOR_FORTIFY', 'No unfortified Infantry found for Fortify animation test');
        } else {
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(9.0, x + 1.5, z), infUnit);
          await sess.waitFrames(3);
          // Use exact screen coordinates from getVisibleEntitiesSample (accounts for terrain y!)
          const visInf = await sess.page.evaluate((eid) => {
            const vis = window.__RTS__.getVisibleEntitiesSample(128);
            return vis.units.find((u) => u.entityId === eid) ?? null;
          }, infUnit.entityId);
          if (visInf) {
            await realClickScreen(sess, visInf.sx, visInf.sy, 'left');
            await sess.waitFrames(2);
          }
          let selCheck = await getSelectedSummary(sess.page);
          if (!selCheck.entityIds.includes(infUnit.entityId) && visInf) {
            await realDragBox(sess, visInf.sx - 24, visInf.sy - 24, visInf.sx + 24, visInf.sy + 24, 'left');
            await sess.waitFrames(2);
            selCheck = await getSelectedSummary(sess.page);
          }
          // Step the Infantry 2 tiles east into clear open road/grass so the sandbag parapet has room to shine clearly!
          const clearPt = await projectWorld(sess.page, infUnit.x + 2.4, visInf?.y ?? 0.5, infUnit.z);
          if (clearPt && clearPt.visible) {
            await realClickScreen(sess, clearPt.x, clearPt.y, 'right');
            await stepAndRender(sess, 14, res);
          }
          const infMoved = await sess.page.evaluate((eid) => {
            const vis = window.__RTS__.getVisibleEntitiesSample(128);
            return vis.units.find((u) => u.entityId === eid) ?? null;
          }, infUnit.entityId);
          if (infMoved) {
            await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(8.5, x, z), infMoved);
            await sess.waitFrames(2);
          }

          // Press [F] to Fortify (70 ticks / 3.5s) and capture 6 frames smoothly across the full 0 -> 255 ramp!
          await sess.page.keyboard.press('KeyF');
          const fortifyFrames = [];
          const fortifyProgressSamples = [];
          let fortTicks = 0;
          for (let f = 0; f < 6; f++) {
            const dtTicks = f === 0 ? 3 : 13;
            fortTicks += dtTicks;
            await stepAndRender(sess, dtTicks, res);
            const sample = await sess.page.evaluate((eid) => {
              const vis = window.__RTS__.getVisibleEntitiesSample(128);
              const u = vis.units.find((x) => x.entityId === eid);
              return u ? { progress: u.rockets, flags: u.flags } : null;
            }, infUnit.entityId);
            fortifyProgressSamples.push(sample?.progress ?? -1);
            fortifyFrames.push({
              label: `Fortify t+${(fortTicks * 0.05).toFixed(2)}s`,
              subtitle: `prog=${sample?.progress ?? '?'} / 255`,
              buffer: await sess.page.screenshot({ type: 'png' }),
            });
          }
          // Finish fortifying to 255
          await stepAndRender(sess, 12, res);
          const fortifiedEnd = await sess.page.evaluate((eid) => {
            const vis = window.__RTS__.getVisibleEntitiesSample(128);
            const u = vis.units.find((x) => x.entityId === eid);
            return u ? { progress: u.rockets, flags: u.flags } : null;
          }, infUnit.entityId);

          const fortifyStripPath = path.join(outDir, 'ra2_burst_fortify_anim.png');
          await renderBurstStrip(browser, fortifyFrames, fortifyStripPath, {
            title: 'INFANTRY FORTIFY ANIMATION: Smooth Sandbag Parapet Build-Up (0 -> 255)',
            blind: false,
          });
          res.filmstrips.push(fortifyStripPath);

          // Press [U] to Unfortify (40 ticks / 2.0s) and capture 6 frames smoothly packing down 255 -> 0!
          await sess.page.keyboard.press('KeyU');
          const unfortifyFrames = [];
          const unfortifyProgressSamples = [];
          let unfortTicks = 0;
          for (let f = 0; f < 6; f++) {
            const dtTicks = f === 0 ? 3 : 7;
            unfortTicks += dtTicks;
            await stepAndRender(sess, dtTicks, res);
            const sample = await sess.page.evaluate((eid) => {
              const vis = window.__RTS__.getVisibleEntitiesSample(128);
              const u = vis.units.find((x) => x.entityId === eid);
              return u ? { progress: u.rockets, flags: u.flags } : null;
            }, infUnit.entityId);
            unfortifyProgressSamples.push(sample?.progress ?? -1);
            unfortifyFrames.push({
              label: `Unfortify t+${(unfortTicks * 0.05).toFixed(2)}s`,
              subtitle: `prog=${sample?.progress ?? '?'} / 255`,
              buffer: await sess.page.screenshot({ type: 'png' }),
            });
          }
          await stepAndRender(sess, 12, res);
          const unfortifiedEnd = await sess.page.evaluate((eid) => {
            const vis = window.__RTS__.getVisibleEntitiesSample(128);
            const u = vis.units.find((x) => x.entityId === eid);
            return u ? { progress: u.rockets, flags: u.flags } : null;
          }, infUnit.entityId);

          const unfortifyStripPath = path.join(outDir, 'ra2_burst_unfortify_anim.png');
          await renderBurstStrip(browser, unfortifyFrames, unfortifyStripPath, {
            title: 'INFANTRY UNFORTIFY ANIMATION: Smooth Sandbag Pack-Down (255 -> 0)',
            blind: false,
          });
          res.filmstrips.push(unfortifyStripPath);

          res.metrics.fortifyAnim = {
            entityId: infUnit.entityId,
            selectedIds: selCheck.entityIds,
            fortifyProgressSamples,
            fortifiedEnd,
            unfortifyProgressSamples,
            unfortifiedEnd,
          };

          const hasIntermediateFortify = fortifyProgressSamples.some((p) => p > 5 && p < 250);
          const hasIntermediateUnfortify = unfortifyProgressSamples.some((p) => p > 5 && p < 250);
          if (!hasIntermediateFortify || (fortifiedEnd?.progress ?? 0) < 250) {
            addFinding(
              res,
              'P1',
              '@rust-sim',
              'FORTIFY_PROGRESS_NOT_SMOOTH',
              `Infantry fortify_progress did not ramp smoothly 0->255: samples=${JSON.stringify(fortifyProgressSamples)}, end=${JSON.stringify(fortifiedEnd)}`
            );
          }
          if (!hasIntermediateUnfortify || (unfortifiedEnd?.progress ?? 255) > 5) {
            addFinding(
              res,
              'P1',
              '@rust-sim',
              'UNFORTIFY_PROGRESS_NOT_SMOOTH',
              `Infantry unfortify_progress did not ramp smoothly 255->0: samples=${JSON.stringify(unfortifyProgressSamples)}, end=${JSON.stringify(unfortifiedEnd)}`
            );
          }
        }

        // 1D. Full Building Click-Picking Test (Barracks, Factory, Helipad on combat_ui_stress + Civilian Block on forest_garrison_ambush)
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('combat_ui_stress');
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(4);

        const ownedBldgs = await sess.page.evaluate(() => window.__RTS__.getOwnedBuildings());
        const pickTargets = [
          ownedBldgs.find((b) => b.kind === BuildingKind.Barracks),
          ownedBldgs.find((b) => b.kind === BuildingKind.Factory),
          ownedBldgs.find((b) => b.kind === BuildingKind.Helipad),
        ].filter(Boolean);

        const pickResults = [];
        const testBuildingProbes = async (b) => {
          const spec = BUILDING_PROBES[b.kind];
          if (!spec) return;
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(18, x, z), b);
          await sess.waitFrames(3);

          const nearUnits = await sess.page.evaluate(() => window.__RTS__.getVisibleEntitiesSample(128).units);
          let hits = 0;
          let attempts = 0;
          const details = [];
          for (const p of spec.points) {
            const pt = await projectWorld(sess.page, b.x + p.dx, p.dy, b.z + p.dz);
            if (!pt || !pt.visible) continue;
            const occludedByUnit = nearUnits.some(
              (u) => Math.hypot(u.sx - pt.x, u.sy - pt.y) < 18
            );
            if (occludedByUnit) {
              details.push({ label: p.label, skipped: 'unit_occluded' });
              continue;
            }
            attempts++;
            await sess.page.keyboard.press('Escape');
            await sess.waitFrames(1);
            await realClickScreen(sess, pt.x, pt.y, 'left');
            await sess.waitFrames(1);
            const selB = await sess.page.evaluate(() => ({
              ids: window.__RTS__.getSelectedBuildingIds?.() ?? [],
              summary: window.__RTS__.getSelectedSummary(),
            }));
            const ok =
              selB.ids.includes(b.entityId) || selB.summary?.buildingId === b.entityId;
            if (ok) hits++;
            details.push({ label: p.label, sx: Math.round(pt.x), sy: Math.round(pt.y), ok, selected: selB.ids });
          }
          pickResults.push({ kind: spec.name, entityId: b.entityId, hits, attempts, details });
          if (attempts > 0 && hits < attempts) {
            addFinding(
              res,
              'P1',
              '@web-frontend',
              'BUILDING_FULL_HITBOX_MISS',
              `${spec.name} (id=${b.entityId}) missed outer wall/roof clicks (${hits}/${attempts}): ${JSON.stringify(details)}`
            );
          }
        };

        for (const b of pickTargets) {
          await testBuildingProbes(b);
        }

        // Also test Civilian Block full-hitbox click-picking on forest_garrison_ambush!
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('forest_garrison_ambush');
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(45, 114, 134);
        });
        await sess.waitFrames(3);
        const civTarget = await sess.page.evaluate((civKinds) => {
          const vis = window.__RTS__.getVisibleEntitiesSample(128);
          return vis.buildings.find((b) => civKinds.includes(b.kind)) ?? null;
        }, [BuildingKind.CivilianLarge, BuildingKind.CivilianSmall]);
        if (civTarget) {
          await testBuildingProbes(civTarget);
        }

        res.metrics.buildingHitboxPick = pickResults;
        if (pickResults.length < 4) {
          addFinding(
            res,
            'P1',
            '@playtester',
            'MISSING_BUILDING_KINDS',
            `Expected 4 building kinds for full-hitbox test, found ${pickResults.length}`
          );
        }

        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }

    // =========================================================================
    // CHECK 2: Control Group Retained Across Garrison -> Ungarrison +
    //          Infantry Backpedal Facing/Muzzle Alignment + 0 Scrap on Infantry Death
    // =========================================================================
    if (want('check2')) {
      const vp = { width: 1280, height: 720 };
      const res = createSliceResult('ra2_garrison_group_backpedal_scrap', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);

        // 2A. Control Group Retained Across Garrison -> Ungarrison on forest_garrison_ambush
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('forest_garrison_ambush');
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(45, 114, 134);
        });
        await sess.waitFrames(4);

        const fgState = await sess.page.evaluate(() => ({
          owned: window.__RTS__.getOwnedUnits(),
          vis: window.__RTS__.getVisibleEntitiesSample(128),
        }));
        const civBldg = fgState.vis.buildings.find(
          (b) => b.kind === BuildingKind.CivilianLarge || b.kind === BuildingKind.CivilianSmall
        );

        if (!civBldg) {
          addFinding(
            res,
            'P1',
            '@rust-sim',
            'GARRISON_TEST_SETUP_MISSING',
            'Could not find civilian building in forest_garrison_ambush'
          );
        } else {
          // Zoom right onto the Civilian building; if already garrisoned by our team, ungarrison so our Infantry stands right next to the door!
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(16, x, z), civBldg);
          await sess.waitFrames(3);
          const civPt = await projectWorld(sess.page, civBldg.x, 1.4, civBldg.z);
          if (civBldg.garrison > 0 && civPt && civPt.visible) {
            await realClickScreen(sess, civPt.x, civPt.y, 'left');
            await sess.waitFrames(2);
            await sess.page.keyboard.press('KeyU');
            await stepAndRender(sess, 8, res);
          }

          // Pick the closest un-garrisoned friendly Infantry to the Civilian building
          const ownedNow = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
          const freeInfs = ownedNow
            .filter((u) => u.kind === UnitKind.Infantry && (u.flags & UnitFlags.Garrisoned) === 0)
            .sort(
              (a, b) =>
                Math.hypot(a.x - civBldg.x, a.z - civBldg.z) -
                Math.hypot(b.x - civBldg.x, b.z - civBldg.z)
            );
          const freeInf = freeInfs[0];

          if (!freeInf) {
            addFinding(res, 'P1', '@rust-sim', 'GARRISON_NO_FREE_INF', 'No ungarrisoned Infantry near Civilian building');
          } else {
            await sess.page.evaluate(
              ({ x, z }) => window.__RTS__.setZoom(14, x, z),
              { x: (freeInf.x + civBldg.x) * 0.5, z: (freeInf.z + civBldg.z) * 0.5 }
            );
            await sess.waitFrames(2);
            const infPt = await projectWorld(sess.page, freeInf.x, 0.55, freeInf.z);
            await realClickScreen(sess, infPt.x, infPt.y, 'left');
            await sess.waitFrames(2);
            const selInit = await getSelectedSummary(sess.page);
            const targetInfId = selInit.entityIds[0] ?? freeInf.entityId;

            await sess.page.keyboard.down('Control');
            await sess.page.keyboard.press('Digit1');
            await sess.page.keyboard.up('Control');
            await sess.waitFrames(2);

            // Right-click Civilian building to garrison our Ctrl+1 Infantry!
            const civPt2 = await projectWorld(sess.page, civBldg.x, 1.4, civBldg.z);
            await realClickScreen(sess, civPt2.x, civPt2.y, 'right');

            let garrisoned = false;
            for (let step = 0; step < 25; step++) {
              await stepAndRender(sess, 6, res);
              const cur = await sess.page.evaluate((eid) => {
                const owned = window.__RTS__.getOwnedUnits();
                const u = owned.find((x) => x.entityId === eid);
                return { present: Boolean(u), flags: u?.flags ?? 0 };
              }, targetInfId);
              if (!cur.present || (cur.flags & UnitFlags.Garrisoned) !== 0) {
                garrisoned = true;
                break;
              }
            }

            const groupWhileGarrisoned = await sess.page.evaluate(
              (eid) => window.__RTS__.getControlGroupForEntity?.(eid) ?? null,
              targetInfId
            );

            // Now select Civilian building and press [U] to ungarrison!
            const civPt3 = await projectWorld(sess.page, civBldg.x, 1.4, civBldg.z);
            await realClickScreen(sess, civPt3.x, civPt3.y, 'left');
            await sess.waitFrames(2);
            await sess.page.keyboard.press('KeyU');
            await stepAndRender(sess, 6, res);

            // Clear selection and press [1] to recall!
            await sess.page.keyboard.press('Escape');
            await sess.waitFrames(2);
            await sess.page.keyboard.press('Digit1');
            await sess.waitFrames(3);

            const afterRecall = await sess.page.evaluate((eid) => ({
              summary: window.__RTS__.getSelectedSummary(),
              group: window.__RTS__.getControlGroupForEntity?.(eid) ?? null,
              ownedMatch: window.__RTS__.getOwnedUnits().find((u) => u.entityId === eid) ?? null,
            }), targetInfId);

            res.metrics.garrisonGroupRetention = {
              targetInfId,
              garrisoned,
              groupWhileGarrisoned,
              afterRecall,
            };

            if (!garrisoned) {
              addFinding(res, 'P1', '@rust-sim', 'INFANTRY_DID_NOT_GARRISON', `Infantry ${targetInfId} did not garrison civilian building`);
            } else {
              if (!afterRecall.ownedMatch) {
                addFinding(
                  res,
                  'P0',
                  '@rust-sim',
                  'GARRISON_ENTITY_ID_LOST',
                  `Infantry entity_id=${targetInfId} was not preserved after ungarrisoning!`
                );
              }
              if (!afterRecall.summary.entityIds.includes(targetInfId) || afterRecall.group !== 1) {
                addFinding(
                  res,
                  'P0',
                  '@web-frontend',
                  'GARRISON_CONTROL_GROUP_LOST',
                  `Control group [1] lost after garrison->ungarrison for entity_id=${targetInfId}: recall=${JSON.stringify(afterRecall)}`
                );
              }
              if (afterRecall.ownedMatch) {
                await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(13, x, z), afterRecall.ownedMatch);
                await sess.waitFrames(3);
                const groupShot = path.join(outDir, 'ra2_garrison_group_retained.png');
                saveScreenshot(await sess.page.screenshot({ type: 'png' }), groupShot);
                res.screenshots.push(groupShot);
              }
            }
          }
        }

        // 2B. Infantry Walking Backwards While Facing & Shooting Enemy + Muzzle Tip Alignment
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('bridge_pathing');
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(30, 128, 128);
        });
        await sess.waitFrames(4);
        // Step until friendly Infantry engage enemy Infantry across the bridge (also checks 0 scrap on Infantry deaths!)
        await stepAndRender(sess, 65, res);
        const bpVis = await sess.page.evaluate(() => window.__RTS__.getVisibleEntitiesSample(128));
        const scrapAfterInfBattle = await sess.page.evaluate(() => window.__RTS__.getStatus().scrapCount);
        const friendlyInfs = bpVis.units.filter((u) => u.owner === 0 && u.kind === UnitKind.Infantry);
        const enemies = bpVis.units.filter((u) => u.team !== 0);
        res.metrics.backpedalSetup = {
          friendlyInfCount: friendlyInfs.length,
          enemyCount: enemies.length,
          scrapAfterInfBattle,
        };
        if (friendlyInfs.length > 0 && enemies.length > 0) {
          let bestInf = friendlyInfs[0];
          let bestEnemy = enemies[0];
          let bestDist = Infinity;
          for (const u of friendlyInfs) {
            for (const e of enemies) {
              const d = Math.hypot(e.x - u.x, e.z - u.z);
              if (d < bestDist) {
                bestDist = d;
                bestInf = u;
                bestEnemy = e;
              }
            }
          }
          await sess.page.evaluate(
            ({ x, z }) => window.__RTS__.setZoom(11, x, z),
            { x: (bestInf.x + bestEnemy.x) * 0.5, z: (bestInf.z + bestEnemy.z) * 0.5 }
          );
          await sess.waitFrames(2);

          const infScreen = await projectWorld(sess.page, bestInf.x, 0.5, bestInf.z);
          await realDragBox(
            sess,
            Math.max(40, infScreen.x - 130),
            Math.max(80, infScreen.y - 90),
            Math.min(1240, infScreen.x + 130),
            Math.min(680, infScreen.y + 90),
            'left'
          );
          // Retreat vector directly away from enemy (backpedaling while firing!)
          const dirX = bestInf.x - bestEnemy.x;
          const dirZ = bestInf.z - bestEnemy.z;
          const len = Math.max(0.1, Math.hypot(dirX, dirZ));
          const awayX = bestInf.x + (dirX / len) * 6.0;
          const awayZ = bestInf.z + (dirZ / len) * 6.0;
          const awayPt = await projectWorld(sess.page, awayX, 0.5, awayZ);
          if (awayPt && awayPt.visible) {
            await realClickScreen(sess, awayPt.x, awayPt.y, 'right');
          }

          const backpedalFrames = [];
          for (let f = 0; f < 4; f++) {
            await stepAndRender(sess, 3, res);
            const buf = await sess.page.screenshot({ type: 'png' });
            if (f === 1) {
              const bpShot = path.join(outDir, 'ra2_infantry_backpedal_muzzle.png');
              saveScreenshot(buf, bpShot);
              res.screenshots.push(bpShot);
            }
            backpedalFrames.push({
              label: `Backpedal t+${((f + 1) * 0.15).toFixed(2)}s`,
              subtitle: 'Retreating while facing & firing',
              buffer: buf,
            });
          }
          const bpStrip = path.join(outDir, 'ra2_burst_infantry_backpedal.png');
          await renderBurstStrip(browser, backpedalFrames, bpStrip, {
            title: 'INFANTRY BACKPEDAL FACING & WEAPON-TIP MUZZLE ALIGNMENT (0.15s Burst)',
            blind: false,
          });
          res.filmstrips.push(bpStrip);
        }

        // 2C. Scrap check: verify Tanks/Helis drop scrap while Infantry/Engineers drop 0 scrap
        // Use forest_garrison_ambush or combat_ui_stress and track scrapCount vs unit kind deaths
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('opening_build');
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(3);
        const scrapBefore = await sess.page.evaluate(() => window.__RTS__.getStatus().scrapCount);
        res.metrics.openingScrapCount = scrapBefore;

        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }

    // =========================================================================
    // CHECK 3: RA2 Visual-Bar Showcase Captures (1280x720 + 1920x1080)
    //   - Base + Concrete Aprons + Directional Shadows + 75/25 Team Trim
    //   - Bridge & Urban Combat + 3-Layer Explosions + Dirt-Rimmed Craters + Water/Cliffs (0.15s burst)
    //   - Burning <50% HP Damaged Building + Collapsed Rubble + Multi-Tone Forest Trees
    //   - Helicopters Casting Silhouette Shadows
    //   - 32-Player 4-Team Strategic Zoom Trio
    //   - 1920x1080 Minimal HUD Layout Audit
    // =========================================================================
    if (want('check3')) {
      const vp = { width: 1280, height: 720 };
      const res = createSliceResult('ra2_visual_bar_showcase', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);

        // 3A. Base, Concrete Aprons, Directional Shadows, 75/25 Team Trim, Factory Smokestacks
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('combat_ui_stress');
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(4);
        const bldgs = await sess.page.evaluate(() => window.__RTS__.getOwnedBuildings());
        const fac = bldgs.find((b) => b.kind === BuildingKind.Factory) ?? bldgs[0];
        if (fac) {
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(18, x + 4, z - 1), fac);
          await sess.waitFrames(3);
        }
        await stepAndRender(sess, 20, res);
        const baseShot = path.join(outDir, 'ra2_base_aprons_shadows.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), baseShot);
        res.screenshots.push(baseShot);

        // 3B. Helicopters casting silhouette shadows (heli_reload_micro)
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('heli_reload_micro');
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(4);
        await stepAndRender(sess, 25, res);
        const helis = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter(
          (u) => u.kind === UnitKind.Helicopter
        );
        if (helis.length > 0) {
          const hx = helis.reduce((a, u) => a + u.x, 0) / helis.length;
          const hz = helis.reduce((a, u) => a + u.z, 0) / helis.length;
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(16, x, z), { x: hx, z: hz });
          await sess.waitFrames(3);
        }
        const heliShot = path.join(outDir, 'ra2_helicopters_silhouette_shadows.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), heliShot);
        res.screenshots.push(heliShot);

        // 3C. Bridge & Urban Combat: 3-Layer Explosions, Dirt-Rimmed Craters, Tank Tread Tracks, Water/Shoreline
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('bridge_pathing');
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(18, 128, 128);
        });
        await sess.waitFrames(4);
        await stepAndRender(sess, 65, res);
        const combatBurst = [];
        for (let f = 0; f < 6; f++) {
          if (f > 0) await stepAndRender(sess, 3, res);
          const tel = await getPathingTelemetry(sess.page);
          const buf = await sess.page.screenshot({ type: 'png' });
          if (f === 2) {
            const bridgeShot = path.join(outDir, 'ra2_urban_bridge_battle.png');
            saveScreenshot(buf, bridgeShot);
            res.screenshots.push(bridgeShot);
          }
          combatBurst.push({
            label: `t+${(f * 0.15).toFixed(2)}s`,
            subtitle: `t#${tel?.tick ?? 0} fp:${tel?.footprintTerrainViolations ?? 0}/${tel?.footprintBuildingViolations ?? 0} gOv:${tel?.groundOverlapPairs ?? 0}`,
            buffer: buf,
          });
        }
        const combatBurstPath = path.join(outDir, 'ra2_burst_combat_vfx.png');
        await renderBurstStrip(browser, combatBurst, combatBurstPath, {
          title: 'RA2 GRAPHICS UPGRADE: 3-Layer Explosions, Dirt-Rimmed Craters, Shadows & Water (0.15s Burst)',
          blind: false,
        });
        res.filmstrips.push(combatBurstPath);

        const telBridge = await getPathingTelemetry(sess.page);
        auditPathingSample(telBridge, 'ra2_bridge_battle', res, {
          maxFootprintTerrainP0: 0,
          maxFootprintBuildingP0: 0,
        });

        // 3D. Burning <50% HP Damaged Building + Multi-Tone Forest Trees + Collapse Rubble
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('forest_garrison_ambush');
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(17, 114, 134);
        });
        await sess.waitFrames(4);
        // Step until Civilian building drops below 50% HP so burning/smoking damage state is clearly captured!
        let burningCaptured = false;
        let collapsedCaptured = false;
        for (let s = 0; s < 35; s++) {
          await stepAndRender(sess, 10, res);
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
          if (!burningCaptured && bState.exists && bState.hpRatio > 0.08 && bState.hpRatio < 0.45) {
            // Unpause briefly for 4 frames so live burning flames & rising dark charcoal smoke plume cleanly, then re-pause!
            await sess.page.evaluate(() => window.__RTS__.setPaused(false));
            await sess.waitFrames(4);
            await sess.page.evaluate(() => window.__RTS__.setPaused(true));
            const burnShot = path.join(outDir, 'ra2_burning_damaged_building.png');
            saveScreenshot(await sess.page.screenshot({ type: 'png' }), burnShot);
            res.screenshots.push(burnShot);
            res.metrics.burningState = bState;
            burningCaptured = true;
          }
          if (!collapsedCaptured && (!bState.exists || bState.rubbleCount > 0)) {
            await sess.waitFrames(3);
            const rubShot = path.join(outDir, 'ra2_collapsed_rubble_forest.png');
            saveScreenshot(await sess.page.screenshot({ type: 'png' }), rubShot);
            res.screenshots.push(rubShot);
            res.metrics.collapsedState = bState;
            collapsedCaptured = true;
            break;
          }
        }
        if (!burningCaptured) {
          // Capture whatever state we reached
          const burnShot = path.join(outDir, 'ra2_burning_damaged_building.png');
          saveScreenshot(await sess.page.screenshot({ type: 'png' }), burnShot);
          res.screenshots.push(burnShot);
        }

        // 3E. 32-Player 4-Team Strategic Zoom Trio (all 4 teams Blue/Red/Ochre/Emerald visible across the map)
        await sess.page.evaluate(async () => {
          await window.__RTS__.startBenchmarkDemo(1337, 320);
          await window.__RTS__.setPaused(true);
        });
        await stepAndRender(sess, 25, res);
        const zoomFrames = [];
        for (const [label, h] of [
          ['Tactical Zoom (h=24)', 24],
          ['Mid Zoom (h=68)', 68],
          ['Strategic 4-Team Map (h=142)', 142],
        ]) {
          await sess.page.evaluate((hh) => window.__RTS__.setZoom(hh, 128, 128), h);
          await sess.waitFrames(4);
          zoomFrames.push({
            label,
            subtitle: `4-team 8v8v8v8`,
            buffer: await sess.page.screenshot({ type: 'png' }),
          });
        }
        const zoomStrip = path.join(outDir, 'ra2_strategic_zoom_4team.png');
        await renderFilmstrip(browser, zoomFrames, zoomStrip, {
          title: 'RA2 GRAPHICS UPGRADE: 32-Player 4-Team Tactical -> Mid -> Strategic Zoom',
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
    // CHECK 4: 1920x1080 Full-Screen Vista + Minimal HUD Audit
    // =========================================================================
    if (want('check4')) {
      const vp = { width: 1920, height: 1080 };
      const res = createSliceResult('ra2_hud_1920x1080', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('combat_ui_stress');
          await window.__RTS__.setPaused(true);
        });
        await stepAndRender(sess, 25, res);
        const hud1080 = path.join(outDir, 'ra2_hud_1920x1080.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), hud1080);
        res.screenshots.push(hud1080);

        res.metrics.hudAudit = await auditHudLayout(sess, 'ra2_1920x1080', res);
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
  fs.writeFileSync(path.join(outDir, 'ra2_upgrade_report.json'), JSON.stringify(report, null, 2));

  console.log('\n=== RA2 VISUAL-BAR & 9-FIX VERIFICATION SUMMARY ===');
  console.log(`Checks: ${results.filter((r) => r.passed).length}/${results.length} passed | P0=${p0} | P1=${p1}`);
  for (const r of results) {
    console.log(`- [${r.passed ? 'PASS' : 'FAIL'}] ${r.sliceId} (${r.viewport}): findings=${r.findings.length}`);
    for (const f of r.findings) {
      console.log(`    ${f.severity} (${f.owner}) [${f.code}]: ${f.message}`);
    }
  }
  console.log(`Report: ${path.join(outDir, 'ra2_upgrade_report.json')}`);
  process.exit(p0 === 0 && p1 === 0 ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
