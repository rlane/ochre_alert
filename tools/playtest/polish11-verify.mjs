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
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/polish11_r1';

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
  }
  fs.mkdirSync(outDir, { recursive: true });

  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();
  const results = [];
  const vp = { width: 1280, height: 720 };

  try {
    // =========================================================================
    // CHECK 1: Infantry Zero-Vibration Burst + Wider Spacing + Tank Turret 5s Return
    // =========================================================================
    {
      const res = createSliceResult('p11_movement_spacing_turret', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);

        // 1A. Infantry zero-vibration 0.15s burst strip on `infantry_bridge`
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('infantry_bridge');
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(16, 128, 128);
        });
        await sess.waitFrames(4);
        await resetMotionMetrics(sess);

        // Advance until Infantry are crossing bridge
        await stepAndRender(sess, 40, res);

        const burstFrames = [];
        const unitTrails = new Map(); // id -> [{x, z}]
        for (let f = 0; f < 6; f++) {
          if (f > 0) await stepAndRender(sess, 3, res);
          const tel = await getPathingTelemetry(sess.page);
          const owned = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
          for (const u of owned) {
            if (!unitTrails.has(u.entityId)) unitTrails.set(u.entityId, []);
            unitTrails.get(u.entityId).push({ x: u.x, z: u.z });
          }
          burstFrames.push({
            label: `t+${(f * 0.15).toFixed(2)}s`,
            subtitle: `t#${tel?.tick ?? 0} fp:${tel?.footprintTerrainViolations ?? 0}/${tel?.footprintBuildingViolations ?? 0} gOv:${tel?.groundOverlapPairs ?? 0} thr:${tel?.angularThrashEvents ?? 0} minD:${(tel?.minGroundNeighborDist ?? 0).toFixed(2)}`,
            buffer: await sess.page.screenshot({ type: 'png' }),
          });
        }

        // Detect ping-pong vibration: consecutive displacement vectors reversing > 120 deg!
        let vibratingUnits = 0;
        for (const [, pts] of unitTrails) {
          let reversals = 0;
          for (let i = 1; i + 1 < pts.length; i++) {
            const dx0 = pts[i].x - pts[i - 1].x;
            const dz0 = pts[i].z - pts[i - 1].z;
            const dx1 = pts[i + 1].x - pts[i].x;
            const dz1 = pts[i + 1].z - pts[i].z;
            const l0 = Math.hypot(dx0, dz0);
            const l1 = Math.hypot(dx1, dz1);
            if (l0 > 0.04 && l1 > 0.04) {
              const cos = (dx0 * dx1 + dz0 * dz1) / (l0 * l1);
              if (cos < -0.5) reversals++;
            }
          }
          if (reversals >= 2) vibratingUnits++;
        }
        res.metrics.infantryVibration = { trackedUnits: unitTrails.size, vibratingUnits };
        if (vibratingUnits > 0) {
          addFinding(
            res,
            'P1',
            '@rust-sim',
            'P11_INFANTRY_VIBRATION',
            `${vibratingUnits}/${unitTrails.size} Infantry exhibited ping-pong vibration reversals in 0.15s burst`
          );
        }

        const burstPath = path.join(outDir, 'p11_burst_infantry_smooth.png');
        await renderBurstStrip(browser, burstFrames, burstPath, {
          title: 'P11 #2: Infantry Zero-Vibration & Wider Spacing (0.15s Burst)',
          blind: false,
        });
        res.filmstrips.push(burstPath);

        const telInf = await getPathingTelemetry(sess.page);
        res.metrics.infantryBridgeTelemetry = telInf?.raw;
        auditPathingSample(telInf, 'p11_infantry_bridge', res, {
          maxFootprintTerrainP0: 0,
          maxFootprintBuildingP0: 0,
          checkMotionMetrics: true,
          maxThrashP1: 2,
        });

        // 1B. Wider friendly spacing visual close-up on `bridge_pathing`
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('bridge_pathing');
          await window.__RTS__.setPaused(true);
          window.__RTS__.setZoom(20, 128, 128);
        });
        await sess.waitFrames(3);
        await stepAndRender(sess, 60, res);
        const telBp = await getPathingTelemetry(sess.page);
        res.metrics.bridgeSpacingTelemetry = telBp?.raw;
        const spacingShot = path.join(outDir, 'p11_wider_friendly_spacing.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), spacingShot);
        res.screenshots.push(spacingShot);

        // 1C. Tank Turret 5s Return-to-Forward check
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('combat_ui_stress');
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(4);
        const tanks0 = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter(
          (u) => u.kind === UnitKind.Tank
        );
        if (tanks0.length > 0) {
          const tc = {
            x: tanks0.reduce((a, u) => a + u.x, 0) / tanks0.length,
            z: tanks0.reduce((a, u) => a + u.z, 0) / tanks0.length,
          };
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(18, x, z), tc);
          await sess.waitFrames(3);

          // Step 25 ticks so Tanks engage nearby Red enemies (rotating turrets off-axis)
          await stepAndRender(sess, 25, res);
          const engagedShot = path.join(outDir, 'p11_turret_engaged.png');
          saveScreenshot(await sess.page.screenshot({ type: 'png' }), engagedShot);
          res.screenshots.push(engagedShot);

          // Move Tanks back west out of enemy combat range (and stop) -> wait 120 ticks (6.0s > 5.0s)!
          const tankPt = await projectWorld(sess.page, tanks0[0].x, 0.7, tanks0[0].z);
          if (tankPt && tankPt.visible) {
            await realDragBox(sess, 300, 180, 950, 520, 'left');
            await realClickScreen(sess, 220, 360, 'right'); // retreat west out of range
            await stepAndRender(sess, 60, res);
            await sess.page.keyboard.press('KeyX'); // Stop so hull stays steady
            await stepAndRender(sess, 125, res); // > 5.0s with no target!
            const tNow = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter(
              (u) => u.kind === UnitKind.Tank
            );
            if (tNow.length > 0) {
              await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(16, x, z), tNow[0]);
              await sess.waitFrames(3);
            }
            const recenteredShot = path.join(outDir, 'p11_turret_recentered.png');
            saveScreenshot(await sess.page.screenshot({ type: 'png' }), recenteredShot);
            res.screenshots.push(recenteredShot);
          }
        }

        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }

    // =========================================================================
    // CHECK 2: Multi-Building Selection, Building Control Groups, Health-Bar Group Badge,
    //          and Fresh Engineer Area-Scrap 1-Click Fix
    // =========================================================================
    {
      const res = createSliceResult('p11_multibldg_badges_engineer', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);
        await sess.page.evaluate(async () => {
          await window.__RTS__.loadScenario('combat_ui_stress');
          await window.__RTS__.setPaused(true);
        });
        await sess.waitFrames(4);

        // 2A. Control group badge on top-left of selected units' health bars!
        const owned0 = await sess.page.evaluate(() => window.__RTS__.getOwnedUnits());
        const tanks = owned0.filter((u) => u.kind === UnitKind.Tank);
        const tc = {
          x: tanks.reduce((a, u) => a + u.x, 0) / Math.max(1, tanks.length),
          z: tanks.reduce((a, u) => a + u.z, 0) / Math.max(1, tanks.length),
        };
        await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(14, x, z), tc);
        await sess.waitFrames(3);

        await realDragBox(sess, 280, 160, 1020, 560, 'left');
        const selG1 = await getSelectedSummary(sess.page);
        await sess.page.keyboard.down('Control');
        await sess.page.keyboard.press('Digit1');
        await sess.page.keyboard.up('Control');
        await sess.waitFrames(2);
        await sess.page.keyboard.press('Escape');
        await sess.waitFrames(2);
        await sess.page.keyboard.press('Digit1');
        await sess.waitFrames(4);

        const badgeMeta = await sess.page.evaluate((ids) => {
          const fn = window.__RTS__?.getControlGroupForEntity;
          return {
            hasHook: typeof fn === 'function',
            groups: typeof fn === 'function' ? ids.map((id) => ({ id, group: fn(id) })) : [],
          };
        }, selG1?.entityIds ?? []);
        res.metrics.controlGroupBadge = badgeMeta;
        if (badgeMeta.hasHook && badgeMeta.groups.some((g) => g.group !== 1)) {
          addFinding(
            res,
            'P1',
            '@web-frontend',
            'P11_GROUP_BADGE_MAP_MISMATCH',
            `getControlGroupForEntity did not return 1 for all group-1 units: ${JSON.stringify(badgeMeta.groups)}`
          );
        }

        const badgeShot = path.join(outDir, 'p11_control_group_badge_closeup.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), badgeShot);
        res.screenshots.push(badgeShot);

        // 2B. Multi-Building Selection (Shift+Click 2+ buildings, Bind Ctrl+4, Recall 4, Double-Tap 4)
        const bldgs0 = await sess.page.evaluate(() => window.__RTS__.getOwnedBuildings());
        const barracks = bldgs0.find((b) => b.kind === BuildingKind.Barracks);
        const factory = bldgs0.find((b) => b.kind === BuildingKind.Factory);
        const helipad = bldgs0.find((b) => b.kind === BuildingKind.Helipad);

        if (barracks && factory) {
          const bc = { x: (barracks.x + factory.x) * 0.5, z: (barracks.z + factory.z) * 0.5 };
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(22, x, z), bc);
          await sess.waitFrames(3);

          const pBar = await projectWorld(sess.page, barracks.x, 1.0, barracks.z);
          const pFac = await projectWorld(sess.page, factory.x, 1.0, factory.z);

          // Click Barracks, then Shift+Click Factory!
          await realClickScreen(sess, pBar.x, pBar.y, 'left');
          await sess.page.keyboard.down('Shift');
          await realClickScreen(sess, pFac.x, pFac.y, 'left');
          await sess.page.keyboard.up('Shift');
          await sess.waitFrames(3);

          const multiSelIds = await sess.page.evaluate(() =>
            window.__RTS__?.getSelectedBuildingIds?.() ?? []
          );
          res.metrics.multiBuildingShiftSelect = {
            expected: [barracks.entityId, factory.entityId].sort((a, b) => a - b),
            actual: [...multiSelIds].sort((a, b) => a - b),
          };
          if (multiSelIds.length < 2) {
            addFinding(
              res,
              'P0',
              '@web-frontend',
              'P11_MULTI_BLDG_SHIFT_FAILED',
              `Shift+Clicking Barracks + Factory selected only ${multiSelIds.length} building(s): ${JSON.stringify(multiSelIds)}`
            );
          }

          const multiShot = path.join(outDir, 'p11_multi_building_selected.png');
          saveScreenshot(await sess.page.screenshot({ type: 'png' }), multiShot);
          res.screenshots.push(multiShot);

          // Bind selected buildings to Ctrl+4!
          await sess.page.keyboard.down('Control');
          await sess.page.keyboard.press('Digit4');
          await sess.page.keyboard.up('Control');
          await sess.waitFrames(2);

          // Clear selection & pan far away
          await sess.page.keyboard.press('Escape');
          await sess.page.evaluate(() => window.__RTS__.setZoom(24, 210, 45));
          await sess.waitFrames(3);

          // Press '4' once -> must recall EXACT bound buildings!
          await sess.page.keyboard.press('Digit4');
          await sess.waitFrames(3);
          const recalledBldgs = await sess.page.evaluate(() =>
            window.__RTS__?.getSelectedBuildingIds?.() ?? []
          );
          res.metrics.buildingGroupRecall = {
            expected: [...multiSelIds].sort((a, b) => a - b),
            recalled: [...recalledBldgs].sort((a, b) => a - b),
          };
          if (
            recalledBldgs.length !== multiSelIds.length ||
            !multiSelIds.every((id) => recalledBldgs.includes(id))
          ) {
            addFinding(
              res,
              'P0',
              '@web-frontend',
              'P11_BLDG_GROUP_RECALL_FAILED',
              `Pressing '4' failed to recall bound buildings: expected ${JSON.stringify(multiSelIds)}, got ${JSON.stringify(recalledBldgs)}`
            );
          }

          // Double-tap '4' -> must center camera on building centroid!
          await sess.page.keyboard.press('Digit4');
          await new Promise((r) => setTimeout(r, 110));
          await sess.page.keyboard.press('Digit4');
          await sess.waitFrames(30);
          const camAfter4 = await sess.page.evaluate(() => window.__RTS__.getStatus());
          const bDist = Math.hypot(camAfter4.cameraTargetX - bc.x, camAfter4.cameraTargetZ - bc.z);
          res.metrics.buildingGroupDoubleTap = {
            expected: bc,
            actual: { x: Number(camAfter4.cameraTargetX.toFixed(2)), z: Number(camAfter4.cameraTargetZ.toFixed(2)) },
            dist: Number(bDist.toFixed(2)),
          };
          if (bDist > 4.5) {
            addFinding(
              res,
              'P1',
              '@web-frontend',
              'P11_BLDG_GROUP_DOUBLETAP_FAILED',
              `Double-tapping '4' did not center camera on bound buildings (dist=${bDist.toFixed(2)} > 4.5)`
            );
          }
        }

        // 2C. Fresh Engineer Area-Scrap Bug Fix (old Engineer ON -> new Engineer NOT highlighted -> 1 click activates!)
        const engsBefore = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter(
          (u) => u.kind === UnitKind.Engineer
        );
        if (engsBefore.length > 0 && barracks) {
          // Select an existing Engineer and turn Area-Scrap ON!
          const oldEng = engsBefore[0];
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(20, x, z), oldEng);
          await sess.waitFrames(3);
          const pOld = await projectWorld(sess.page, oldEng.x, 0.55, oldEng.z);
          if (pOld && pOld.visible) {
            await realClickScreen(sess, pOld.x, pOld.y, 'left');
            await sess.page.keyboard.press('KeyG');
            await stepAndRender(sess, 4, res);
          }

          // Click Barracks, clear any pre-queued units, and train a BRAND-NEW Engineer via [Z] (slot 0)!
          await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(20, x, z), barracks);
          await sess.waitFrames(3);
          const pBar = await projectWorld(sess.page, barracks.x, 1.0, barracks.z);
          await realClickScreen(sess, pBar.x, pBar.y, 'left');
          const cancelBtn = sess.page.locator('.hud-selection button', { hasText: /Cancel Last/i }).first();
          for (let c = 0; c < 4; c++) {
            if ((await cancelBtn.count()) > 0 && (await cancelBtn.isEnabled())) {
              await cancelBtn.click();
              await stepAndRender(sess, 2, res);
            } else {
              break;
            }
          }
          await sess.page.keyboard.press('KeyZ');
          // Wait 180 ticks (9s > 6s Engineer build time)
          await stepAndRender(sess, 180, res);

          const engsAfter = (await sess.page.evaluate(() => window.__RTS__.getOwnedUnits())).filter(
            (u) => u.kind === UnitKind.Engineer
          );
          const oldIds = new Set(engsBefore.map((u) => u.entityId));
          const freshEng = engsAfter.find((u) => !oldIds.has(u.entityId));

          if (!freshEng) {
            addFinding(res, 'P1', '@rust-sim', 'P11_FRESH_ENG_NOT_SPAWNED', 'Queued Engineer at Barracks did not spawn after 7s');
          } else {
            await sess.page.evaluate(({ x, z }) => window.__RTS__.setZoom(18, x, z), freshEng);
            await sess.waitFrames(3);
            const pFresh = await projectWorld(sess.page, freshEng.x, 0.55, freshEng.z);
            await realClickScreen(sess, pFresh.x, pFresh.y, 'left');
            await sess.waitFrames(3);

            const beforeClickState = await sess.page.evaluate(() => {
              const btn = Array.from(document.querySelectorAll('.hud-selection button')).find((b) =>
                /area-scrap/i.test(b.textContent || '')
              );
              return {
                found: Boolean(btn),
                active: Boolean(btn && btn.classList.contains('active')),
                text: btn?.textContent?.trim() ?? null,
              };
            });
            const unhlShot = path.join(outDir, 'p11_fresh_engineer_unhighlighted.png');
            saveScreenshot(await sess.page.screenshot({ type: 'png' }), unhlShot);
            res.screenshots.push(unhlShot);

            if (!beforeClickState.found) {
              addFinding(res, 'P1', '@web-frontend', 'P11_AREA_SCRAP_BTN_MISSING', 'Area-Scrap button missing when fresh Engineer selected');
            } else if (beforeClickState.active) {
              addFinding(
                res,
                'P0',
                '@web-frontend',
                'P11_FRESH_ENG_STALE_HIGHLIGHT',
                'Brand-new Engineer started with [G] Area-Scrap button ALREADY highlighted (stale global state bug!)'
              );
            }

            // Click Area-Scrap ONCE (using real button click!) -> MUST activate immediately on click #1!
            const scrapBtn = sess.page.locator('.hud-selection button', { hasText: /Area-Scrap/i }).first();
            if ((await scrapBtn.count()) > 0) {
              await scrapBtn.click();
              await stepAndRender(sess, 3, res);
            }

            const afterClickState = await sess.page.evaluate((eid) => {
              const btn = Array.from(document.querySelectorAll('.hud-selection button')).find((b) =>
                /area-scrap/i.test(b.textContent || '')
              );
              const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === eid);
              return {
                active: Boolean(btn && btn.classList.contains('active')),
                flags: u?.flags ?? 0,
              };
            }, freshEng.entityId);

            const actShot = path.join(outDir, 'p11_fresh_engineer_activated_one_click.png');
            saveScreenshot(await sess.page.screenshot({ type: 'png' }), actShot);
            res.screenshots.push(actShot);

            res.metrics.freshEngineerAreaScrap = {
              freshEngId: freshEng.entityId,
              beforeClickState,
              afterClickState,
            };
            if (!afterClickState.active) {
              addFinding(
                res,
                'P0',
                '@web-frontend',
                'P11_FRESH_ENG_TWO_CLICK_BUG',
                `Clicking [G] Area-Scrap ONCE on fresh Engineer #${freshEng.entityId} did NOT highlight/activate it (flags=${afterClickState.flags})`
              );
            }
          }
        }

        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }

    // =========================================================================
    // CHECK 3: Skirmish Pause [P] (10 FPS Cap + PAUSED Badge) & [?] Help Modal + Lower-Right [?] Icon
    // =========================================================================
    {
      const res = createSliceResult('p11_pause_10fps_and_help_modal', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);
        await sess.waitFrames(6);

        // 3A. Verify compact lower-right '?' icon exists & sits cleanly in bottom-right corner
        const helpBtnCheck = await sess.page.evaluate(() => {
          const btns = Array.from(document.querySelectorAll('#hud-root button, #app button'));
          const qBtn = btns.find((b) => (b.textContent || '').trim() === '?');
          if (!qBtn) return { found: false };
          const r = qBtn.getBoundingClientRect();
          return {
            found: true,
            id: qBtn.id,
            rect: { left: Math.round(r.left), top: Math.round(r.top), width: Math.round(r.width), height: Math.round(r.height) },
            inBottomRight: r.left > window.innerWidth - 120 && r.top > window.innerHeight - 120,
          };
        });
        res.metrics.helpIcon = helpBtnCheck;
        if (!helpBtnCheck.found || !helpBtnCheck.inBottomRight) {
          addFinding(
            res,
            'P1',
            '@web-frontend',
            'P11_HELP_ICON_MISSING',
            `Compact lower-right '?' help icon missing or misplaced: ${JSON.stringify(helpBtnCheck)}`
          );
        }

        // 3B. Press '?' (Shift+Slash) -> opens Help Modal with accurate active keybindings & ZERO stale ones!
        await sess.page.keyboard.press('Shift+Slash');
        await sess.waitFrames(4);
        const helpOpen1 = await sess.page.evaluate(() => {
          const isOpen = window.__RTS__?.isHelpOpen?.() ?? false;
          const modal = document.querySelector('.help-modal, #help-modal, [data-modal="help"]');
          const rawText = modal ? modal.innerText : document.body.innerText;
          const text = rawText.replace(/\s+/g, ' ');
          return {
            isOpen,
            hasModalEl: Boolean(modal),
            hasPauseKey: /\bP\b[^A-Za-z0-9]{1,8}pause/i.test(text),
            hasHelpKey: /\?[^A-Za-z0-9]{1,8}(toggle this )?help/i.test(text),
            hasCtrlGroups: /ctrl\s*\+\s*1/i.test(text),
            hasFortifyUnfortify: /\bF\b.*fortify/i.test(text) && /\bU\b.*unfortify/i.test(text),
            hasEngShortcuts: /\bQ\b.*repair/i.test(text) && /\bG\b.*scrap/i.test(text),
            hasStaleAtkMove: /atk-?move|attack-?move/i.test(text),
            hasStaleFowToggle: /toggle.*fow|fow.*toggle/i.test(text),
          };
        });
        res.metrics.helpModal = helpOpen1;
        const helpShot = path.join(outDir, 'p11_help_modal_open.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), helpShot);
        res.screenshots.push(helpShot);

        if (!helpOpen1.isOpen) {
          addFinding(res, 'P0', '@web-frontend', 'P11_HELP_KEY_NO_OPEN', "Pressing '?' did not open the Help modal");
        }
        if (!helpOpen1.hasPauseKey || !helpOpen1.hasCtrlGroups || !helpOpen1.hasFortifyUnfortify || !helpOpen1.hasEngShortcuts) {
          addFinding(res, 'P1', '@web-frontend', 'P11_HELP_MISSING_KEYS', `Help modal missing active keybindings: ${JSON.stringify(helpOpen1)}`);
        }
        if (helpOpen1.hasStaleAtkMove || helpOpen1.hasStaleFowToggle) {
          addFinding(res, 'P1', '@web-frontend', 'P11_HELP_STALE_KEYS', `Help modal lists removed/stale shortcuts: ${JSON.stringify(helpOpen1)}`);
        }

        // Press Escape -> closes Help Modal!
        await sess.page.keyboard.press('Escape');
        await sess.waitFrames(3);
        const helpClosed = await sess.page.evaluate(() => window.__RTS__?.isHelpOpen?.() ?? false);
        if (helpClosed) {
          addFinding(res, 'P1', '@web-frontend', 'P11_HELP_ESC_FAILED', 'Pressing Escape did not close the Help modal');
        }

        // Click lower-right '?' icon -> opens Help Modal, then press '?' -> closes!
        if (helpBtnCheck.found) {
          const cx = helpBtnCheck.rect.left + helpBtnCheck.rect.width * 0.5;
          const cy = helpBtnCheck.rect.top + helpBtnCheck.rect.height * 0.5;
          await realClickScreen(sess, cx, cy, 'left');
          const openByClick = await sess.page.evaluate(() => window.__RTS__?.isHelpOpen?.() ?? false);
          if (!openByClick) {
            addFinding(res, 'P1', '@web-frontend', 'P11_HELP_CLICK_FAILED', "Clicking lower-right '?' icon did not open Help modal");
          }
          await sess.page.keyboard.press('Escape');
          await sess.waitFrames(2);
        }

        // 3C. Skirmish Pause [P] -> ticks freeze, PAUSED badge visible, render throttled <= 13 FPS!
        await sess.page.keyboard.press('KeyP');
        await sess.waitFrames(4);
        const pauseInfo0 = await sess.page.evaluate(() => {
          const st = window.__RTS__.getStatus();
          return {
            isSkirmishPaused: window.__RTS__?.isSkirmishPaused?.() ?? st.isPaused,
            tick0: st.tick,
            hasPausedBadge: /\bpaused\b/i.test(document.getElementById('hud-root')?.innerText ?? ''),
          };
        });
        const pauseShot = path.join(outDir, 'p11_paused_badge.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png' }), pauseShot);
        res.screenshots.push(pauseShot);

        // Wait 1.1s while paused and check ticks didn't advance AND actual rendered frames/sec <= 13!
        const framesBefore = await sess.page.evaluate(() => window.__RTS__?.getRenderedFrameCount?.() ?? null);
        const tPauseStart = Date.now();
        await new Promise((r) => setTimeout(r, 1100));
        const elapsedSec = (Date.now() - tPauseStart) / 1000;
        const pauseInfo1 = await sess.page.evaluate(() => {
          const st = window.__RTS__.getStatus();
          const fps = typeof window.__RTS__?.getFps === 'function' ? window.__RTS__.getFps() : Number((document.getElementById('hud-fps')?.textContent || '0').replace(/[^0-9.]/g, ''));
          const framesAfter = window.__RTS__?.getRenderedFrameCount?.() ?? null;
          return { tick1: st.tick, fps, framesAfter };
        });
        const actualRenderFps =
          framesBefore !== null && pauseInfo1.framesAfter !== null
            ? Number(((pauseInfo1.framesAfter - framesBefore) / elapsedSec).toFixed(2))
            : pauseInfo1.fps;
        pauseInfo1.actualRenderFps = actualRenderFps;

        // Unpause with [P] and verify ticks resume!
        await sess.page.keyboard.press('KeyP');
        await new Promise((r) => setTimeout(r, 600));
        const unpauseInfo = await sess.page.evaluate(() => {
          const st = window.__RTS__.getStatus();
          return {
            isSkirmishPaused: window.__RTS__?.isSkirmishPaused?.() ?? st.isPaused,
            tick2: st.tick,
            hasPausedBadge: /\bpaused\b/i.test(document.getElementById('hud-root')?.innerText ?? ''),
          };
        });

        res.metrics.skirmishPause = { pauseInfo0, pauseInfo1, unpauseInfo };
        if (!pauseInfo0.isSkirmishPaused) {
          addFinding(res, 'P0', '@web-frontend', 'P11_PAUSE_KEY_FAILED', "Pressing 'P' did not pause offline skirmish");
        }
        if (!pauseInfo0.hasPausedBadge) {
          addFinding(res, 'P1', '@web-frontend', 'P11_PAUSED_BADGE_MISSING', 'PAUSED badge not visible while skirmish is paused');
        }
        if (pauseInfo1.tick1 > pauseInfo0.tick0 + 1) {
          addFinding(res, 'P0', '@web-frontend', 'P11_PAUSE_TICKS_ADVANCED', `Sim ticks advanced while paused (${pauseInfo0.tick0} -> ${pauseInfo1.tick1})`);
        }
        if (pauseInfo1.fps > 13.5) {
          addFinding(res, 'P1', '@web-frontend', 'P11_PAUSE_NOT_THROTTLED_10FPS', `FPS while paused was ${pauseInfo1.fps} (> 13.5; expected throttled ~10 FPS)`);
        }
        if (unpauseInfo.isSkirmishPaused || unpauseInfo.tick2 <= pauseInfo1.tick1) {
          addFinding(res, 'P0', '@web-frontend', 'P11_UNPAUSE_FAILED', `Pressing 'P' again failed to resume ticking (${pauseInfo1.tick1} -> ${unpauseInfo.tick2})`);
        }

        res.metrics.hudAudit = await auditHudLayout(sess, 'p11_pause_and_help', res);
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
  fs.writeFileSync(path.join(outDir, 'polish11_report.json'), JSON.stringify(report, null, 2));

  console.log('\n=== POLISH-11 VERIFICATION SUMMARY ===');
  console.log(`Checks: ${results.filter((r) => r.passed).length}/${results.length} passed | P0=${p0} | P1=${p1}`);
  for (const r of results) {
    console.log(`- [${r.passed ? 'PASS' : 'FAIL'}] ${r.sliceId} (${r.viewport}): findings=${r.findings.length}`);
    for (const f of r.findings) {
      console.log(`    ${f.severity} (${f.owner}) [${f.code}]: ${f.message}`);
    }
  }
  console.log(`Report: ${path.join(outDir, 'polish11_report.json')}`);
  process.exit(p0 === 0 && p1 === 0 ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
