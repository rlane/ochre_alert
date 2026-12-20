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
  UnitFlags,
  UnitKind,
  addFinding,
  checkEnvironment,
  auditHudLayout,
  checkRuntimeErrors,
  createSliceResult,
  realClickScreen,
  stepAndRender,
} from './lib/checks.mjs';
import { renderFilmstrip, saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/wave16_verify_r1';

async function sleep(ms) {
  return new Promise((r) => setTimeout(r, ms));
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
  const res = createSliceResult('wave16_verify', vp);
  const checks = {};
  res.metrics.checks = checks;

  try {
    const sess = await createInstrumentedPage(browser, preview.url, vp);
    try {
      await checkEnvironment(sess, preview.headers, res);

      // =========================================================================
      // SLICE A: Start Junction (#4), Selection Ring (#3), +50% Sight (#9),
      //          Engineer Build Stability (#5), Barracks Menu Order (#10),
      //          Production Progress Bar (#1), Uniform Bar Borders (#14),
      //          Help Modal (#10/#11), F9 Bug-Report Export (#11)
      // =========================================================================
      await sess.page.evaluate(async () => {
        await window.__RTS__.startSkirmish(1337, 2, 2);
        await window.__RTS__.setPaused(true);
      });
      await sess.waitFrames(4);

      const mapFeat = await sess.page.evaluate(() => window.__RTS__.getMapFeatures());
      const junctions = Array.isArray(mapFeat?.junctions) ? mapFeat.junctions : [];
      checks.item4_map_junctions = {
        junctionCount: junctions.length,
        sampleJunction: junctions[0] ?? null,
      };
      if (junctions.length === 0) {
        addFinding(
          res,
          'P1',
          '@rust-sim',
          'NO_MAP_JUNCTIONS',
          'MapFeatures.junctions is empty on 1v1 skirmish seed 1337'
        );
      }

      const startEng = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits()))[0];
      if (!startEng) {
        addFinding(res, 'P0', '@rust-sim', 'NO_START_ENGINEER', 'No starting Engineer found on skirmish start');
      } else {
        // Exact baseline framing for tactical (#4 + #9 FoW sight radius comparison)
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(16, x + 2.0, z - 2.0), startEng);
        await sess.waitFrames(3);
        const visEng = await sess.page.evaluate((eid) => {
          return window.__RTS__.getVisibleEntitiesSample(64).units.find((u) => u.entityId === eid) ?? null;
        }, startEng.entityId);
        if (visEng) {
          await realClickScreen(sess, visEng.sx, visEng.sy, 'left');
          await sess.waitFrames(2);
        }
        const tacShot = path.join(outDir, 'w16_start_junction_tactical.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), tacShot);
        res.screenshots.push(tacShot);

        // Exact baseline framing for ultra-close-up (#4 3-way 45° junction + #3 selection ring)
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(7.5, x + 2.5, z - 2.0), startEng);
        await sess.waitFrames(3);
        const closeShot = path.join(outDir, 'w16_start_junction_closeup.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), closeShot);
        res.screenshots.push(closeShot);

        // --- Item #5: Engineer Barracks build vibration ---
        // Zoom slightly out so open grass left of Engineer is on screen, press B, click open grass site
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(14, x - 3.5, z + 1.5), startEng);
        await sess.waitFrames(3);
        await sess.page.keyboard.press('b');
        await sess.waitFrames(2);

        // Try candidate build offsets on open grass near Engineer until Barracks appears
        const candidateOffsets = [
          [-5.5, 2.5],
          [-6.5, 0.0],
          [-5.0, -3.5],
          [-7.5, 4.0],
          [-4.5, 5.5],
        ];
        let barracksId = null;
        for (const [dx, dz] of candidateOffsets) {
          const proj = await sess.page.evaluate(
            ({ x, z }) => window.__RTS__.projectWorldToScreen(x, 0, z),
            { x: startEng.x + dx, z: startEng.z + dz }
          );
          if (!proj?.visible) continue;
          await sess.page.mouse.move(proj.x, proj.y);
          await sess.waitFrames(1);
          await realClickScreen(sess, proj.x, proj.y, 'left');
          await stepAndRender(sess, 5, res);
          const bldgs = await sess.page.evaluate(() => window.__RTS__.getOwnedBuildings());
          const bk = bldgs.find((b) => b.kind === BuildingKind.Barracks);
          if (bk) {
            barracksId = bk.entityId;
            break;
          }
          // Re-arm build mode if previous site was blocked
          await sess.page.keyboard.press('b');
          await sess.waitFrames(1);
        }

        if (!barracksId) {
          addFinding(res, 'P0', '@rust-sim', 'BARRACKS_BUILD_FAILED', 'Failed to place initial Barracks with Engineer via B + click');
        } else {
          // Step until Engineer reaches build site and starts advancing buildProgress
          let startedBuild = false;
          let prevProg = 0;
          for (let step = 0; step < 30; step++) {
            await stepAndRender(sess, 4, res);
            const b = await sess.page.evaluate(
              (bid) => window.__RTS__.getOwnedBuildings().find((x) => x.entityId === bid) ?? null,
              barracksId
            );
            if (b && b.buildProgress > prevProg + 0.001) {
              startedBuild = true;
              break;
            }
            if (b) prevProg = b.buildProgress;
          }

          // Focus camera on Engineer + under-construction Barracks for 0.15s (3-tick) burst strip
          const bNow = await sess.page.evaluate(
            (bid) => window.__RTS__.getOwnedBuildings().find((x) => x.entityId === bid) ?? null,
            barracksId
          );
          if (bNow) {
            await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(8.0, x, z), bNow);
            await sess.waitFrames(2);
          }

          const engPositions = [];
          const buildBurstFrames = [];
          for (let t = 0; t < 40; t++) {
            await stepAndRender(sess, 1, res);
            const e = await sess.page.evaluate(
              (eid) => window.__RTS__.getOwnedUnits().find((u) => u.entityId === eid) ?? null,
              startEng.entityId
            );
            const b = await sess.page.evaluate(
              (bid) => window.__RTS__.getOwnedBuildings().find((x) => x.entityId === bid) ?? null,
              barracksId
            );
            if (!e || !b || (b.flags & BuildingFlags.UnderConstruction) === 0) break;
            engPositions.push({ x: e.x, z: e.z, progress: b.buildProgress });
            if (buildBurstFrames.length < 4 && t % 3 === 0) {
              const buf = await sess.page.screenshot({ type: 'png', timeout: 60000 });
              buildBurstFrames.push({
                label: `t+${(t * 0.05).toFixed(2)}s`,
                subtitle: `eng=(${e.x.toFixed(3)},${e.z.toFixed(3)}) build=${Math.round(b.buildProgress * 100)}%`,
                buffer: buf,
              });
            }
          }

          let maxStepDelta = 0;
          let totalTravel = 0;
          let reversals = 0;
          let prevDx = 0;
          let prevDz = 0;
          for (let i = 1; i < engPositions.length; i++) {
            const dx = engPositions[i].x - engPositions[i - 1].x;
            const dz = engPositions[i].z - engPositions[i - 1].z;
            const d = Math.hypot(dx, dz);
            if (d > maxStepDelta) maxStepDelta = d;
            totalTravel += d;
            if (i > 1 && d > 0.002 && Math.hypot(prevDx, prevDz) > 0.002) {
              if (dx * prevDx + dz * prevDz < 0) reversals++;
            }
            prevDx = dx;
            prevDz = dz;
          }

          if (buildBurstFrames.length > 0) {
            const burstPath = path.join(outDir, 'w16_eng_build_stability_burst.png');
            await renderFilmstrip(browser, buildBurstFrames, burstPath, {
              title: 'Wave-16 #5: Engineer Barracks Build Stability (0.15s Burst)',
              columns: 2,
            });
            res.filmstrips.push(burstPath);
          }

          checks.item5_engineer_build_stability = {
            startedBuild,
            samples: engPositions.length,
            maxStepDelta: Number(maxStepDelta.toFixed(5)),
            totalTravel: Number(totalTravel.toFixed(5)),
            reversals,
          };
          if (!startedBuild || engPositions.length < 5) {
            addFinding(res, 'P1', '@rust-sim', 'ENG_BUILD_NO_PROGRESS', 'Engineer did not actively construct Barracks during observation window', checks.item5_engineer_build_stability);
          } else if (maxStepDelta > 0.03 || reversals > 0) {
            addFinding(
              res,
              'P1',
              '@rust-sim',
              'ENG_BUILD_VIBRATION',
              `Engineer vibrated while building Barracks: maxStepDelta=${maxStepDelta.toFixed(4)}, reversals=${reversals}`,
              checks.item5_engineer_build_stability
            );
          }

          // Finish building the Barracks (full build takes ~500-650 ticks)
          for (let step = 0; step < 85; step++) {
            const b = await sess.page.evaluate(
              (bid) => window.__RTS__.getOwnedBuildings().find((x) => x.entityId === bid) ?? null,
              barracksId
            );
            if (b && (b.flags & BuildingFlags.UnderConstruction) === 0) break;
            await stepAndRender(sess, 10, res);
          }

          // --- Item #10 (Barracks menu order) + Item #1 (Production progress bar) ---
          const doneB = await sess.page.evaluate(
            (bid) => window.__RTS__.getOwnedBuildings().find((x) => x.entityId === bid) ?? null,
            barracksId
          );
          if (!doneB || (doneB.flags & BuildingFlags.UnderConstruction) !== 0) {
            addFinding(res, 'P0', '@rust-sim', 'BARRACKS_INCOMPLETE', 'Barracks did not finish construction');
          } else {
            await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(8.5, x, z), doneB);
            await sess.waitFrames(3);
            const visB = await sess.page.evaluate((bid) => {
              return window.__RTS__.getVisibleEntitiesSample(64).buildings.find((b) => b.entityId === bid) ?? null;
            }, barracksId);
            if (visB) {
              await realClickScreen(sess, visB.sx, visB.sy, 'left');
              await sess.waitFrames(3);
            }

            // Verify Barracks HUD menu buttons: [Z] Infantry FIRST, [X] Engineer SECOND
            const menuButtons = await sess.page.evaluate(() => {
              return Array.from(document.querySelectorAll('.hud-selection .cmd-btn, #hud-root .cmd-btn'))
                .filter((el) => {
                  const r = el.getBoundingClientRect();
                  return r.width > 0 && r.height > 0;
                })
                .map((el) => el.textContent?.trim() ?? '');
            });
            const prodButtons = menuButtons.filter((t) => /Infantry|Engineer/i.test(t));
            const firstIsInfantryZ = prodButtons.length >= 2 && /\[Z\]/i.test(prodButtons[0]) && /Infantry/i.test(prodButtons[0]);
            const secondIsEngineerX = prodButtons.length >= 2 && /\[X\]/i.test(prodButtons[1]) && /Engineer/i.test(prodButtons[1]);
            checks.item10_barracks_menu = {
              prodButtons,
              firstIsInfantryZ,
              secondIsEngineerX,
            };
            if (!firstIsInfantryZ || !secondIsEngineerX) {
              addFinding(
                res,
                'P0',
                '@web-frontend',
                'BARRACKS_MENU_ORDER',
                `Expected [Z] Infantry first and [X] Engineer second, got: ${JSON.stringify(prodButtons)}`,
                checks.item10_barracks_menu
              );
            }

            // Press Z to queue Infantry, step mid-way to verify production progress bar (#1)
            const unitsBeforeZ = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits().length);
            await sess.page.keyboard.press('z');
            await stepAndRender(sess, 2, res);

            let prodSample = null;
            for (let step = 0; step < 25; step++) {
              await stepAndRender(sess, 3, res);
              const vis = await sess.page.evaluate((bid) => {
                return window.__RTS__.getVisibleEntitiesSample(64).buildings.find((b) => b.entityId === bid) ?? null;
              }, barracksId);
              if (vis && (vis.flags & BuildingFlags.Producing) !== 0 && vis.garrison >= 40 && vis.garrison <= 220) {
                prodSample = vis;
                break;
              }
            }

            // Capture Barracks close-up with HUD menu ([Z] Inf, [X] Eng) + cyan production bar + uniform borders!
            const prodShot = path.join(outDir, 'w16_barracks_menu_and_prod_bar.png');
            saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), prodShot);
            res.screenshots.push(prodShot);

            // Step until Infantry finishes training, then press X and verify Engineer spawns!
            for (let step = 0; step < 30; step++) {
              await stepAndRender(sess, 5, res);
              const cnt = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits().length);
              if (cnt > unitsBeforeZ) break;
            }
            const unitsAfterZ = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
            const spawnedInfantry = unitsAfterZ.some((u) => u.kind === UnitKind.Infantry);

            // Also queue Engineer with X
            const engCountBeforeX = unitsAfterZ.filter((u) => u.kind === UnitKind.Engineer).length;
            await sess.page.keyboard.press('x');
            for (let step = 0; step < 35; step++) {
              await stepAndRender(sess, 5, res);
              const engNow = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter(
                (u) => u.kind === UnitKind.Engineer
              ).length;
              if (engNow > engCountBeforeX) break;
            }
            const engCountAfterX = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter(
              (u) => u.kind === UnitKind.Engineer
            ).length;

            checks.item1_production_bar = {
              producingFlagObserved: Boolean(prodSample),
              midProgressByte: prodSample?.garrison ?? 0,
              midProgressPct: prodSample ? Math.round((prodSample.garrison / 255) * 100) : 0,
              spawnedInfantryViaZ: spawnedInfantry,
              spawnedEngineerViaX: engCountAfterX > engCountBeforeX,
            };
            if (!prodSample) {
              addFinding(
                res,
                'P0',
                '@rust-sim',
                'PROD_PROGRESS_MISSING',
                'Barracks did not expose BuildingFlags.Producing + meta>>>24 progress byte in (40..220) while training Infantry'
              );
            }
            if (!spawnedInfantry) {
              addFinding(res, 'P0', '@web-frontend', 'Z_DID_NOT_TRAIN_INFANTRY', 'Pressing Z on Barracks did not spawn Infantry');
            }
            if (engCountAfterX <= engCountBeforeX) {
              addFinding(res, 'P0', '@web-frontend', 'X_DID_NOT_TRAIN_ENGINEER', 'Pressing X on Barracks did not spawn Engineer');
            }
          }
        }
      }

      // --- Item #10 / #11: Help Modal text + F9 Bug Report Export (.oabug.json) ---
      await sess.page.keyboard.press('?');
      await sess.waitFrames(3);
      const helpInfo = await sess.page.evaluate(() => {
        const modal = document.querySelector('.modal-backdrop:not(.hidden) .modal-card');
        return {
          open: window.__RTS__.isHelpOpen(),
          text: modal?.textContent ?? '',
        };
      });
      const helpHasBarracksOrder = /Z=Inf.*X=Eng/i.test(helpInfo.text);
      const helpHasF9BugReport = /F9/i.test(helpInfo.text) && /bug report/i.test(helpInfo.text);
      checks.help_modal = {
        open: helpInfo.open,
        helpHasBarracksOrder,
        helpHasF9BugReport,
      };
      if (!helpInfo.open || !helpHasBarracksOrder || !helpHasF9BugReport) {
        addFinding(
          res,
          'P1',
          '@web-frontend',
          'HELP_MODAL_OUTDATED',
          `Help modal missing expected Wave-16 docs: open=${helpInfo.open}, barracksOrder=${helpHasBarracksOrder}, f9=${helpHasF9BugReport}`
        );
      }
      await sess.page.keyboard.press('Escape');
      await sess.waitFrames(2);

      // Press F9 and verify downloadable .oabug.json bundle + toast!
      const downloadPromise = sess.page.waitForEvent('download', { timeout: 10000 }).catch(() => null);
      await sess.page.keyboard.press('F9');
      const download = await downloadPromise;
      await sess.waitFrames(3);

      let bugReportCheck = { downloaded: false };
      if (!download) {
        addFinding(res, 'P0', '@web-frontend', 'F9_NO_DOWNLOAD', 'Pressing F9 did not trigger a .oabug.json file download');
      } else {
        const suggestedName = download.suggestedFilename();
        const savedPath = path.join(outDir, suggestedName);
        await download.saveAs(savedPath);
        const raw = fs.readFileSync(savedPath, 'utf8');
        let parsed = null;
        try {
          parsed = JSON.parse(raw);
        } catch (e) {
          addFinding(res, 'P0', '@rust-sim', 'BUG_REPORT_INVALID_JSON', `Downloaded .oabug.json is not valid JSON: ${e.message}`);
        }
        const hasReplayLog =
          Array.isArray(parsed?.replay_commands) ||
          Array.isArray(parsed?.replay_sim_commands) ||
          Boolean(parsed?.replay);
        const hasStateSnapshot =
          Boolean(parsed?.current_state_b64) ||
          Boolean(parsed?.state_snapshot) ||
          Boolean(parsed?.snapshot) ||
          Boolean(parsed?.checkpoint_b64) ||
          Boolean(parsed?.state_b64) ||
          Boolean(parsed?.state);
        const replayCmdCount =
          (Array.isArray(parsed?.replay_commands) ? parsed.replay_commands.length : 0) +
          (Array.isArray(parsed?.replay_sim_commands) ? parsed.replay_sim_commands.length : 0) +
          (Array.isArray(parsed?.replay?.commands) ? parsed.replay.commands.length : 0);

        const toastText = await sess.page.evaluate(() => {
          const toasts = Array.from(document.querySelectorAll('.hud-toast, .toast, [class*="toast"]'));
          return toasts.map((t) => t.textContent?.trim() ?? '').join(' | ');
        });

        bugReportCheck = {
          downloaded: true,
          filename: suggestedName,
          bytes: raw.length,
          format: parsed?.format ?? null,
          version: parsed?.version ?? null,
          tick: parsed?.tick ?? null,
          hasClientMeta: Boolean(parsed?.client_meta),
          hasReplayLog,
          replayCmdCount,
          hasStateSnapshot,
          topKeys: parsed ? Object.keys(parsed) : [],
          toastText,
        };
        if (!/ochre-alert-bugreport-tick-\d+.*\.oabug\.json$/.test(suggestedName)) {
          addFinding(res, 'P1', '@web-frontend', 'F9_BAD_FILENAME', `Unexpected F9 filename: ${suggestedName}`);
        }
        if (!hasStateSnapshot) {
          addFinding(
            res,
            'P0',
            '@rust-sim',
            'BUG_REPORT_NO_SNAPSHOT',
            `F9 .oabug.json missing full state snapshot (keys: ${JSON.stringify(bugReportCheck.topKeys)})`,
            bugReportCheck
          );
        }
        if (replayCmdCount === 0) {
          addFinding(
            res,
            'P1',
            '@rust-sim',
            'BUG_REPORT_EMPTY_REPLAY',
            `F9 .oabug.json has 0 recorded replay commands despite live build/train inputs (keys: ${JSON.stringify(bugReportCheck.topKeys)})`,
            bugReportCheck
          );
        }
      }
      checks.item11_bug_report = bugReportCheck;

      // =========================================================================
      // SLICE B: Helicopters (#12 below-ammo bar, #14 uniform borders, #15 no yellow pods,
      //          #16 nose-toward-target orientation) + Pause Freeze & 3s Boost (#8)
      // =========================================================================
      await sess.page.evaluate(async () => {
        await window.__RTS__.loadScenario('heli_reload_micro');
        await window.__RTS__.setPaused(true);
      });
      await sess.waitFrames(4);
      await stepAndRender(sess, 12, res);

      const helis = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter(
        (u) => u.kind === UnitKind.Helicopter
      );
      if (helis.length > 0) {
        // Exact baseline framing for heli pods + ammo bar below + uniform borders
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(10, x + 2, z), helis[0]);
        await sess.waitFrames(3);
        const heliShot = path.join(outDir, 'w16_heli_bars_and_no_pods.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), heliShot);
        res.screenshots.push(heliShot);
      }

      // --- Item #16: Helicopter rotates nose toward target while attacking ---
      // Select player helis and send them east/toward enemy forces, then capture 0.15s combat burst!
      await sess.page.evaluate(() => window.__RTS__.selectOwnedUnits());
      await sess.waitFrames(2);
      // Find enemy position in heli_reload_micro
      await sess.page.evaluate(() => window.__RTS__.setOmniscient(true));
      await sess.waitFrames(2);
      const visAllHeli = await sess.page.evaluate(() => {
        window.__RTS__.setZoom(55, 128, 128);
        return true;
      });
      await sess.waitFrames(2);
      const heliBattleInfo = await sess.page.evaluate(() => {
        const sample = window.__RTS__.getVisibleEntitiesSample(256);
        const ownedHelis = sample.units.filter((u) => u.owner === 0 && u.kind === 3);
        const enemies = sample.units.filter((u) => u.team !== 0);
        return { ownedHelis, enemies };
      });
      await sess.page.evaluate(() => window.__RTS__.setOmniscient(false));

      const heliCombatFrames = [];
      let shootingHeliSamples = 0;
      if (heliBattleInfo.ownedHelis.length > 0 && heliBattleInfo.enemies.length > 0) {
        const target = heliBattleInfo.enemies[0];
        await sess.page.evaluate(({ x, z }) => window.__RTS__.issueMoveSelected(x, z), target);
        // Step until at least one heli starts shooting!
        let combatStarted = false;
        for (let step = 0; step < 35; step++) {
          await stepAndRender(sess, 4, res);
          const ownNow = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter(
            (u) => u.kind === UnitKind.Helicopter
          );
          const shooters = ownNow.filter((u) => (u.flags & UnitFlags.Shooting) !== 0);
          if (shooters.length > 0) {
            combatStarted = true;
            shootingHeliSamples += shooters.length;
            const cx = (shooters[0].x + target.x) * 0.5;
            const cz = (shooters[0].z + target.z) * 0.5;
            await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(12, x, z), { x: cx, z: cz });
            await sess.waitFrames(2);
            break;
          }
        }
        if (combatStarted) {
          for (let f = 0; f < 4; f++) {
            const buf = await sess.page.screenshot({ type: 'png', timeout: 60000 });
            const curTick = (await sess.page.evaluate(() => window.__RTS__.getStatus())).tick;
            heliCombatFrames.push({
              label: `t+${(f * 0.15).toFixed(2)}s`,
              subtitle: `tick=${curTick} heli combat orientation`,
              buffer: buf,
            });
            await stepAndRender(sess, 3, res);
          }
          const heliBurstPath = path.join(outDir, 'w16_heli_facing_combat_burst.png');
          await renderFilmstrip(browser, heliCombatFrames, heliBurstPath, {
            title: 'Wave-16 #16: Helicopter Nose-Toward-Target Combat Burst (0.15s)',
            columns: 2,
          });
          res.filmstrips.push(heliBurstPath);
        }
      }
      checks.item16_heli_combat_burst = {
        framesCaptured: heliCombatFrames.length,
        shootingHeliSamples,
      };

      // --- Item #8: Complete Pause Freeze + WebAudio Suspend + 3s Interaction FPS Boost ---
      // Unpause first, click canvas to unlock WebAudio, wait 3 rendered frames so SwiftShader advances anim time
      await sess.page.evaluate(async () => {
        await window.__RTS__.setPaused(false);
      });
      await sess.page.mouse.click(640, 360);
      await sess.waitFrames(1);
      const animBeforeUnpaused = await sess.page.evaluate(() => ({
        t: window.__RTS__.getAnimationTimeSec(),
        audioPaused: window.__RTS__.isAudioPaused(),
        simPaused: window.__RTS__.isPaused(),
      }));
      await sess.waitFrames(4);
      const animAfterUnpaused = await sess.page.evaluate(() => ({
        t: window.__RTS__.getAnimationTimeSec(),
        audioPaused: window.__RTS__.isAudioPaused(),
        simPaused: window.__RTS__.isPaused(),
      }));

      // Press real key 'p' to pause!
      await sess.page.keyboard.press('p');
      await sleep(250);
      const pausedState0 = await sess.page.evaluate(() => ({
        t: window.__RTS__.getAnimationTimeSec(),
        audioPaused: window.__RTS__.isAudioPaused(),
        simPaused: window.__RTS__.isPaused(),
        boostActive: window.__RTS__.isPausedInteractionBoostActive(),
      }));
      const frozenBufA = await sess.page.screenshot({
        type: 'png',
        clip: { x: 0, y: 80, width: 1280, height: 520 },
        timeout: 60000,
      });
      await sleep(1200);
      const pausedState1 = await sess.page.evaluate(() => ({
        t: window.__RTS__.getAnimationTimeSec(),
        audioPaused: window.__RTS__.isAudioPaused(),
        simPaused: window.__RTS__.isPaused(),
      }));
      const frozenBufB = await sess.page.screenshot({
        type: 'png',
        clip: { x: 0, y: 80, width: 1280, height: 520 },
        timeout: 60000,
      });
      const pixelIdenticalWhilePaused = frozenBufA.equals(frozenBufB);

      // Wait out the 3-second interaction boost window (since pressing 'p' counts as keydown interaction!)
      await sleep(3200);
      const boostAfterIdle = await sess.page.evaluate(() => window.__RTS__.isPausedInteractionBoostActive());
      const fIdle0 = await sess.page.evaluate(() => window.__RTS__.getRenderedFrameCount());
      await sleep(1000);
      const fIdle1 = await sess.page.evaluate(() => window.__RTS__.getRenderedFrameCount());
      const idlePausedFps = fIdle1 - fIdle0;

      // Trigger mouse movement while paused -> boost MUST activate immediately!
      await sess.page.mouse.move(500, 300);
      await sleep(50);
      const boostOnMouseMove = await sess.page.evaluate(() => window.__RTS__.isPausedInteractionBoostActive());

      // Wait >3.1s again with zero input -> boost MUST drop back to false!
      await sleep(3250);
      const boostAfterSecondIdle = await sess.page.evaluate(() => window.__RTS__.isPausedInteractionBoostActive());

      checks.item8_pause_freeze_and_boost = {
        unpausedAnimDelta: Number((animAfterUnpaused.t - animBeforeUnpaused.t).toFixed(4)),
        unpausedAudioPaused: animAfterUnpaused.audioPaused,
        pausedSim: pausedState0.simPaused,
        pausedAudio: pausedState0.audioPaused,
        pausedAnimDelta: Number((pausedState1.t - pausedState0.t).toFixed(6)),
        pixelIdenticalWhilePaused,
        boostAfterIdle,
        idlePausedFps,
        boostOnMouseMove,
        boostAfterSecondIdle,
      };
      if (animAfterUnpaused.t <= animBeforeUnpaused.t + 0.05) {
        addFinding(res, 'P1', '@web-frontend', 'ANIM_NOT_ADVANCING_UNPAUSED', 'Animation time did not advance while unpaused', checks.item8_pause_freeze_and_boost);
      }
      if (!pausedState0.simPaused || !pausedState0.audioPaused) {
        addFinding(res, 'P0', '@web-frontend', 'PAUSE_AUDIO_NOT_SUSPENDED', 'Pressing P did not pause both sim and WebAudio', checks.item8_pause_freeze_and_boost);
      }
      if (Math.abs(pausedState1.t - pausedState0.t) > 1e-6 || !pixelIdenticalWhilePaused) {
        addFinding(
          res,
          'P0',
          '@web-frontend',
          'PAUSE_NOT_FROZEN',
          `Animations/canvas changed while paused: animDelta=${pausedState1.t - pausedState0.t}, pixelIdentical=${pixelIdenticalWhilePaused}`,
          checks.item8_pause_freeze_and_boost
        );
      }
      if (boostAfterIdle !== false || boostOnMouseMove !== true || boostAfterSecondIdle !== false) {
        addFinding(
          res,
          'P1',
          '@web-frontend',
          'PAUSE_INTERACTION_BOOST_BROKEN',
          `3s pause interaction boost mismatch: afterIdle=${boostAfterIdle}, onMove=${boostOnMouseMove}, afterSecondIdle=${boostAfterSecondIdle}`,
          checks.item8_pause_freeze_and_boost
        );
      }
      if (idlePausedFps > 12) {
        addFinding(
          res,
          'P1',
          '@web-frontend',
          'PAUSE_IDLE_FPS_NOT_CAPPED',
          `Idle paused FPS exceeded 10 FPS cap: measured ${idlePausedFps} FPS`,
          checks.item8_pause_freeze_and_boost
        );
      }

      // =========================================================================
      // SLICE C: Selection Ring on Road (#3), Craters Under Units (#6),
      //          Gunshot SFX (#13), Uniform Bar Borders (#14)
      // =========================================================================
      await sess.page.evaluate(async () => {
        await window.__RTS__.loadScenario('combat_ui_stress');
        await window.__RTS__.setPaused(true);
      });
      await sess.waitFrames(4);
      await stepAndRender(sess, 15, res);

      // Exact match for base_selection_ring_on_road.png
      const tanks = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter(
        (u) => u.kind === UnitKind.Tank
      );
      if (tanks.length > 0) {
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(10, x, z), tanks[0]);
        await sess.waitFrames(3);
        const visT = await sess.page.evaluate((eid) => {
          return window.__RTS__.getVisibleEntitiesSample(64).units.find((u) => u.entityId === eid) ?? null;
        }, tanks[0].entityId);
        if (visT) {
          await realClickScreen(sess, visT.sx, visT.sy, 'left');
          await sess.waitFrames(2);
        }
        const ringShot = path.join(outDir, 'w16_selection_ring_on_road.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), ringShot);
        res.screenshots.push(ringShot);
      }

      // Live combat unpaused briefly so layered rifle gunshot SFX (#13) fires with WebAudio unlocked,
      // AND explosive tank/rocket shells spawn craters on open grass (#6)!
      const focusBase = tanks[0] ?? { x: 96, z: 145 };
      await sess.page.evaluate(({ x, z }) => {
        window.__RTS__.setOmniscient(true);
        window.__RTS__.setZoom(45, x, z + 18);
      }, focusBase);
      await sess.waitFrames(2);
      const craterTarget = await sess.page.evaluate(() => {
        const sample = window.__RTS__.getVisibleEntitiesSample(256);
        const enemies = sample.units.filter((u) => u.team !== 0);
        // Prefer enemy tanks on open grass (south of the east-west highway) so scorch craters sit cleanly on grass!
        const grassEnemies = enemies.filter((u) => u.kind === 2);
        const chosen = grassEnemies[Math.floor(grassEnemies.length / 2)] ?? enemies[0] ?? null;
        return chosen ? { x: chosen.x, z: chosen.z } : null;
      });
      await sess.page.evaluate(() => window.__RTS__.setOmniscient(false));

      if (craterTarget) {
        // Send friendly army directly toward the grass enemy group so shells & rockets blast craters right there!
        await sess.page.evaluate(() => window.__RTS__.selectOwnedUnits());
        await sess.page.evaluate(({ x, z }) => window.__RTS__.issueMoveSelected(x, z), craterTarget);
      }

      // Unpause for ~5s during live rifle/cannon/rocket fire to exercise layered gunshot SFX (#13)
      // AND ensure explosive tank/rocket impacts spawn real persistent scorch craters (#6)!
      await sess.page.evaluate(async () => {
        await window.__RTS__.setPaused(false);
      });
      await sleep(5000);
      await sess.page.evaluate(async () => {
        await window.__RTS__.setPaused(true);
      });

      if (craterTarget) {
        // March surviving units directly onto the fresh shell-crater impact zone!
        const craterSpot = { x: craterTarget.x - 9.0, z: craterTarget.z };
        await sess.page.evaluate(() => window.__RTS__.selectOwnedUnits());
        await sess.page.evaluate(({ x, z }) => window.__RTS__.issueMoveSelected(x, z), craterSpot);
        await stepAndRender(sess, 45, res);
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(7.5, x, z), craterSpot);
        await sess.waitFrames(3);
        const craterShot = path.join(outDir, 'w16_unit_over_crater_and_bars.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), craterShot);
        res.screenshots.push(craterShot);
      }

      // =========================================================================
      // SLICE D: Friendly-Wall Pathfinding (#2) + HUD Layout Audit
      // =========================================================================
      await sess.page.evaluate(async () => {
        await window.__RTS__.loadScenario('bridge_pathing');
        await window.__RTS__.setPaused(true);
        window.__RTS__.resetMotionMetrics();
      });
      await sess.waitFrames(4);
      const bridgeUnits = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
      if (bridgeUnits.length > 0) {
        const cx = bridgeUnits.reduce((s, u) => s + u.x, 0) / bridgeUnits.length;
        const cz = bridgeUnits.reduce((s, u) => s + u.z, 0) / bridgeUnits.length;
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(18, x + 8, z), { x: cx, z: cz });
        await sess.waitFrames(2);
      }

      const pathFrames = [];
      for (let f = 0; f < 4; f++) {
        const buf = await sess.page.screenshot({ type: 'png', timeout: 60000 });
        const pt = await sess.page.evaluate(() => window.__RTS__.getPathingTelemetry());
        pathFrames.push({
          label: `t=${(f * 2.0).toFixed(1)}s`,
          subtitle: `stuck=${pt.stuck_moving_count} jitter=${pt.heading_jitter_count} gOv=${pt.ground_overlap_pairs} bOv=${pt.building_overlap_count}`,
          buffer: buf,
        });
        await stepAndRender(sess, 40, res);
      }
      const finalPathTel = await sess.page.evaluate(() => window.__RTS__.getPathingTelemetry());
      const pathStrip = path.join(outDir, 'w16_friendly_wall_pathing_strip.png');
      await renderFilmstrip(browser, pathFrames, pathStrip, {
        title: 'Wave-16 #2: Bridge & Friendly-Wall Pathing Progression',
        columns: 2,
      });
      res.filmstrips.push(pathStrip);

      checks.item2_pathing_telemetry = finalPathTel;
      if ((finalPathTel.stuck_moving_count ?? 0) > 0) {
        addFinding(
          res,
          'P1',
          '@rust-sim',
          'PATHING_STUCK_UNITS',
          `Bridge/friendly-wall pathing had ${finalPathTel.stuck_moving_count} stuck moving units`,
          finalPathTel
        );
      }

      await auditHudLayout(sess, 'wave16_1280x720', res);
      checkRuntimeErrors(sess, res);
    } finally {
      await sess.close();
    }
  } finally {
    await browser.close();
    await preview.stop();
  }

  const reportPath = path.join(outDir, 'wave16_report.json');
  fs.writeFileSync(reportPath, JSON.stringify(res, null, 2));

  console.log(`\n=== Wave-16 Verify (${res.passed ? 'PASS' : 'FAIL'}) ===`);
  console.log(`Report: ${reportPath}`);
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
