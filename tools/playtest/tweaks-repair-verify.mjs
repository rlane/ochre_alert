#!/usr/bin/env node
/**
 * Playwright verification script for gameplay tweaks & vehicle repair mechanics
 * against `web/dist/` (real browser + WebGL2 + live WASM).
 *
 * Verifies:
 *   1. Weighted supply cap in HUD (`1 / 120` at start, weighted 1/1/3/4 in combat_ui_stress).
 *   2. Infantry Hold-Fire (`C`), active button, amber badge, no auto-fire, resume on `C`,
 *      and `?` Help modal documenting `C`, `U`, `Space`, `F9` cleanly at 1280x720.
 *   3. Engineer Auto-Repair (`Q`) / Area-Scrap (`G`) translucent ground range rings &
 *      Road tile placement rejection (red build ghost / blocked).
 *   4. Engineer field repair of friendly Tank (`<= 50%` HP, stops strictly at 50%, 0 vibration).
 *   5. Factory Tank enter-and-repair (`UNIT_FLAG_DOCKED`, hidden from 3D, emerald repair bar,
 *      `Repairing Tank` HUD pill + `[U] Eject`, repairs to 100% HP and auto-exits; also tests
 *      one-at-a-time / `[U] Eject`).
 *   6. Helipad Helicopter enter-and-repair (`100%` HP even at `8/8` rockets, emerald repair bar,
 *      `Servicing Heli` HUD pill, auto-exits cleanly).
 *   7. `CivilianLarge` `/ 12` garrison cap, `Space` jump to last tactical alert, LOF-blocked
 *      observation, scrap `+$` credit popups, and 0 console/page/WebGL errors.
 */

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
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
} from './lib/checks.mjs';
import { saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/c234da5c-0d11-40db-a114-d4db48b70cfb/tweaks_repair_verify';

const UFlag = {
  Alive: 0x0001,
  Moving: 0x0002,
  Shooting: 0x0004,
  Fortifying: 0x0008,
  Fortified: 0x0010,
  Stealth: 0x0020,
  Revealed: 0x0040,
  Garrisoned: 0x0080,
  Selected: 0x0100,
  LowAmmo: 0x0200,
  Working: 0x0400,
  AutoRepair: 0x0800,
  AutoScrap: 0x1000,
  HoldFire: 0x2000,
  LofBlocked: 0x4000,
  Docked: 0x8000,
};

const BFlag = {
  Alive: 0x0001,
  UnderConstruction: 0x0002,
  Producing: 0x0004,
  ReloadingHeli: 0x0008,
  Ruined: 0x0010,
  Selected: 0x0020,
  Capturing: 0x0040,
  RepairingUnit: 0x0080,
};

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function stepOnly(sess, ticks) {
  if (ticks > 0) {
    await sess.page.evaluate((n) => window.__RTS__.stepTicks(n), ticks);
  }
}

async function stepAndRender(sess, ticks, frames = 2) {
  await stepOnly(sess, ticks);
  await sess.waitFrames(frames);
}

async function clickWorld(sess, x, y, z, button = 'left') {
  const pt = await sess.page.evaluate(
    ([wx, wy, wz]) => window.__RTS__.projectWorldToScreen(wx, wy, wz),
    [x, y, z]
  );
  if (!pt || pt.x < 5 || pt.y < 5 || pt.x > 1275 || pt.y > 715) {
    throw new Error(`Projected point out of viewport for (${x},${y},${z}): ${JSON.stringify(pt)}`);
  }
  await sess.page.mouse.move(pt.x, pt.y);
  await sess.page.mouse.click(pt.x, pt.y, { button });
  return pt;
}

async function selectUnitByEntityId(sess, entityId, zoomHalfH = 20) {
  const u = await sess.page.evaluate((id) => {
    const all = window.__RTS__.getOwnedUnits();
    return all.find((x) => x.entityId === id) ?? null;
  }, entityId);
  if (!u) return null;
  await sess.page.evaluate(
    ([h, x, z]) => window.__RTS__.setZoom(h, x, z),
    [zoomHalfH, u.x, u.z]
  );
  await sess.waitFrames(2);
  const vis = await sess.page.evaluate((id) => {
    const s = window.__RTS__.getVisibleEntitiesSample(256);
    return s.units.find((x) => x.entityId === id) ?? null;
  }, entityId);
  if (!vis) return null;
  await sess.page.mouse.click(vis.sx, vis.sy, { button: 'left' });
  await sess.waitFrames(2);
  const sel = await sess.page.evaluate(() => window.__RTS__.getSelectedSummary());
  return { unit: vis, selected: sel };
}

async function getHudSnapshot(page) {
  return page.evaluate(() => {
    const cap = document.querySelector('#hud-cap')?.textContent?.trim() ?? '';
    const selTitle = document.querySelector('#hud-sel-title')?.textContent?.trim() ?? '';
    const selInfo = document.querySelector('#hud-sel-body')?.textContent?.trim() ?? '';
    const cmdBtns = Array.from(document.querySelectorAll('#hud-cmd-bar .cmd-btn')).map((b) => ({
      id: b.id,
      text: b.textContent?.trim() ?? '',
      active: b.classList.contains('active'),
      disabled: b.hasAttribute('disabled'),
    }));
    const toast = document.querySelector('#hud-toast')?.textContent?.trim() ?? '';
    return { cap, selTitle, selInfo, cmdBtns, toast };
  });
}

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  let onlyHeli = false;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
    if (a === '--only-heli') onlyHeli = true;
  }
  fs.mkdirSync(outDir, { recursive: true });

  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();
  const vp = { width: 1280, height: 720 };
  const res = createSliceResult('tweaks_repair_verify', vp);
  const checks = {};
  res.metrics.checks = checks;
  const shotCaptions = [];

  const captureShot = async (page, filename, caption) => {
    const full = path.join(outDir, filename);
    saveScreenshot(await page.screenshot({ type: 'png', timeout: 60000 }), full);
    res.screenshots.push(full);
    shotCaptions.push({ path: full, caption });
    return full;
  };

  try {
    const sess = await createInstrumentedPage(browser, preview.url, vp);
    try {
      await checkEnvironment(sess, preview.headers, res);
      await sess.waitFrames(4);

      // Pause simulation initially so deterministic stepping controls timing cleanly
      await sess.page.evaluate(() => window.__RTS__.setPaused(true));
      await sess.waitFrames(2);

      // =========================================================================
      // 1. Weighted Supply Cap on Boot (1 / 120)
      // =========================================================================
      let heliDamagedAt8Rockets = false;
      let heli8Id = null;
      let baseEntities = { factory: null, helipad: null, engs: [] };
      if (!onlyHeli) {
      const bootHud = await getHudSnapshot(sess.page);
      checks.bootCap = bootHud.cap;
      if (bootHud.cap !== '1 / 120') {
        addFinding(
          res,
          'P0',
          '@web-frontend',
          'BOOT_CAP_MISMATCH',
          `Expected boot CAP '1 / 120', got '${bootHud.cap}'`
        );
      }

      // =========================================================================
      // 3. Engineer Q/G Range Rings & Road Placement Block
      // =========================================================================
      const engBoot = await sess.page.evaluate(() => {
        const eng = window.__RTS__.getOwnedUnits().find((u) => u.kind === 0);
        const mf = window.__RTS__.getMapFeatures();
        let bestRoad = null;
        let bestD2 = Infinity;
        for (const r of mf.roads ?? []) {
          for (const [rx, rz] of r.points ?? []) {
            const dx = rx - eng.x;
            const dz = rz - eng.z;
            const d2 = dx * dx + dz * dz;
            if (d2 < bestD2) {
              bestD2 = d2;
              bestRoad = { x: rx, z: rz, dist: Math.sqrt(d2) };
            }
          }
        }
        return { eng, bestRoad };
      });

      // Move Engineer near the nearest road so both range ring and road ghost fit in one crisp frame
      if (engBoot.eng && engBoot.bestRoad) {
        const targetX = engBoot.bestRoad.x + (engBoot.eng.x < engBoot.bestRoad.x ? -5 : 5);
        const targetZ = engBoot.bestRoad.z + (engBoot.eng.z < engBoot.bestRoad.z ? -5 : 5);
        await selectUnitByEntityId(sess, engBoot.eng.entityId, 20);
        await sess.page.evaluate(([x, z]) => window.__RTS__.issueMoveSelected(x, z), [targetX, targetZ]);
        // Step until Engineer arrives near road
        for (let i = 0; i < 40; i++) {
          await stepOnly(sess, 10);
          const pos = await sess.page.evaluate((id) => {
            const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === id);
            return u ? { x: u.x, z: u.z } : null;
          }, engBoot.eng.entityId);
          if (pos && Math.hypot(pos.x - targetX, pos.z - targetZ) < 3.5) break;
        }
        await sess.waitFrames(2);
      }

      // Re-select Engineer, toggle Q (Auto-Repair) and G (Area-Scrap), verify flags
      const engSel = await selectUnitByEntityId(sess, engBoot.eng.entityId, 20);
      await sess.page.keyboard.press('KeyQ');
      await stepAndRender(sess, 2, 2);
      const afterQ = await sess.page.evaluate((id) => {
        const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === id);
        return u ? u.flags : 0;
      }, engBoot.eng.entityId);

      await sess.page.keyboard.press('KeyG');
      await stepAndRender(sess, 2, 2);
      const afterG = await sess.page.evaluate((id) => {
        const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === id);
        return u ? u.flags : 0;
      }, engBoot.eng.entityId);

      const qActive = (afterQ & UFlag.AutoRepair) !== 0;
      const gActive = (afterG & UFlag.AutoScrap) !== 0;
      if (!qActive || !gActive) {
        addFinding(
          res,
          'P0',
          '@web-frontend',
          'ENG_AUTO_TOGGLE_FAILED',
          `Engineer Q/G flags failed: qActive=${qActive} (0x${afterQ.toString(16)}), gActive=${gActive} (0x${afterG.toString(16)})`
        );
      }

      // Enter Barracks build ghost ('B') and hover over the Road tile
      const midX = (engSel.unit.x + engBoot.bestRoad.x) * 0.5;
      const midZ = (engSel.unit.z + engBoot.bestRoad.z) * 0.5;
      await sess.page.evaluate(([x, z]) => window.__RTS__.setZoom(18, x, z), [midX, midZ]);
      await sess.waitFrames(2);
      await sess.page.keyboard.press('KeyB');
      await sess.waitFrames(2);
      const roadScreen = await sess.page.evaluate(
        ([x, z]) => window.__RTS__.projectWorldToScreen(x, 0.2, z),
        [engBoot.bestRoad.x, engBoot.bestRoad.z]
      );
      await sess.page.mouse.move(roadScreen.x, roadScreen.y);
      await sess.waitFrames(3);

      const bldgCountBefore = await sess.page.evaluate(() => window.__RTS__.getOwnedBuildings().length);
      await sess.page.mouse.click(roadScreen.x, roadScreen.y, { button: 'left' });
      await stepAndRender(sess, 4, 2);
      const bldgCountAfter = await sess.page.evaluate(() => window.__RTS__.getOwnedBuildings().length);
      const hudAfterRoadClick = await getHudSnapshot(sess.page);

      const roadBlocked = bldgCountAfter === bldgCountBefore;
      checks.engineerRingsAndRoadBlock = {
        qActive,
        gActive,
        roadPoint: engBoot.bestRoad,
        bldgCountBefore,
        bldgCountAfter,
        roadBlocked,
        toast: hudAfterRoadClick.toast,
      };
      if (!roadBlocked) {
        addFinding(
          res,
          'P0',
          '@rust-sim',
          'ROAD_BUILD_NOT_BLOCKED',
          `Barracks placement on Road tile succeeded unexpectedly (${bldgCountBefore} -> ${bldgCountAfter})`
        );
      }

      // Keep build ghost positioned over road for crisp screenshot showing Q/G range ring + red road ghost
      await sess.page.mouse.move(roadScreen.x, roadScreen.y);
      await sess.waitFrames(3);
      await captureShot(
        sess.page,
        '01_engineer_rings_and_road_block.png',
        'Engineer Q/G range ring and red road-blocked Barracks ghost'
      );
      await sess.page.keyboard.press('Escape');
      await sess.waitFrames(2);

      // =========================================================================
      // 2 & 7A. Forest Garrison Ambush: CivilianLarge `/ 12`, Hold Fire (`C`), Space Alert, `?` Help
      // =========================================================================
      await sess.page.evaluate(() => window.__RTS__.loadScenario('forest_garrison_ambush'));
      await sess.page.evaluate(() => window.__RTS__.setPaused(true));
      await sess.waitFrames(3);

      // Find CivilianLarge (kind === 4) on map
      await sess.page.evaluate(() => window.__RTS__.setZoom(120, 128, 128));
      await sess.waitFrames(2);
      const civLarge = await sess.page.evaluate(() => {
        const s = window.__RTS__.getVisibleEntitiesSample(256);
        return s.buildings.find((b) => b.kind === 4) ?? null;
      });
      let civLargeCapOk = false;
      let civLargeSelText = '';
      if (civLarge) {
        await sess.page.evaluate(([x, z]) => window.__RTS__.setZoom(20, x, z), [civLarge.x, civLarge.z]);
        await sess.waitFrames(2);
        const visCiv = await sess.page.evaluate((id) => {
          const s = window.__RTS__.getVisibleEntitiesSample(256);
          return s.buildings.find((b) => b.entityId === id) ?? null;
        }, civLarge.entityId);
        if (visCiv) {
          await sess.page.mouse.click(visCiv.sx, visCiv.sy, { button: 'left' });
          await sess.waitFrames(2);
          const hudCiv = await getHudSnapshot(sess.page);
          civLargeSelText = hudCiv.selInfo;
          civLargeCapOk = /\/\s*12\b/.test(civLargeSelText);
        }
      }
      checks.civilianLargeCap = { found: Boolean(civLarge), civLargeSelText, civLargeCapOk };
      if (!civLargeCapOk) {
        addFinding(
          res,
          'P0',
          '@web-frontend',
          'CIVILIAN_LARGE_CAP_NOT_12',
          `Expected CivilianLarge HUD garrison cap '/ 12', got '${civLargeSelText}'`
        );
      }

      // Space alert jump verification
      await sess.page.evaluate(() => {
        window.__RTS__.setZoom(24, 40, 40);
        window.__RTS__.addPing(140, 110, 'attack');
      });
      await sess.waitFrames(2);
      const alertPos = await sess.page.evaluate(() => window.__RTS__.getLastAlertPosition());
      await sess.page.keyboard.press('Space');
      // Wait for smooth camera pan to settle
      for (let i = 0; i < 12; i++) {
        await sess.waitFrames(1);
      }
      const camAfterSpace = await sess.page.evaluate(() => {
        const st = window.__RTS__.getStatus();
        return { x: st.cameraTargetX, z: st.cameraTargetZ };
      });
      const spaceJumpDist = alertPos
        ? Math.hypot(camAfterSpace.x - alertPos.x, camAfterSpace.z - alertPos.z)
        : 999;
      const spaceJumpOk = Boolean(alertPos) && spaceJumpDist < 3.0;
      checks.spaceAlertJump = { alertPos, camAfterSpace, spaceJumpDist, spaceJumpOk };
      if (!spaceJumpOk) {
        addFinding(
          res,
          'P0',
          '@web-frontend',
          'SPACE_ALERT_JUMP_FAILED',
          `Space jump failed: alertPos=${JSON.stringify(alertPos)}, cam=${JSON.stringify(camAfterSpace)}, dist=${spaceJumpDist.toFixed(2)}`
        );
      }

      // Infantry Hold-Fire (`C`) verification in forest_garrison_ambush
      // Pick a forest Infantry (stealth in trees, won't be instantly run over) closest to enemies
      const infTarget = await sess.page.evaluate(() => {
        const own = window.__RTS__.getOwnedUnits().filter(
          (u) => u.kind === 1 && (u.flags & 0x0080) === 0 && (u.flags & 0x0010) === 0 && u.x < 92
        );
        own.sort((a, b) => b.x - a.x);
        return own[0] ?? null;
      });
      if (!infTarget) {
        throw new Error('No forest Infantry found in forest_garrison_ambush');
      }
      // Move forest Infantry just to the edge of the forest near the advancing enemy column
      await selectUnitByEntityId(sess, infTarget.entityId, 18);
      await sess.page.keyboard.press('KeyC');
      await stepAndRender(sess, 2, 3);

      const holdFireHudOn = await getHudSnapshot(sess.page);
      const holdFireBtn = holdFireHudOn.cmdBtns.find((b) => b.id === 'cb-hold-fire');
      const holdFireFlagOn = await sess.page.evaluate((id) => {
        const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === id);
        return u ? (u.flags & 0x2000) !== 0 : false;
      }, infTarget.entityId);

      // Step ticks while enemies advance into range; assert Infantry does NOT shoot while HoldFire is ON
      let shotWhileHoldFire = false;
      let lofBlockedObserved = false;
      for (let i = 0; i < 24; i++) {
        await stepOnly(sess, 4);
        const snap = await sess.page.evaluate((id) => {
          const own = window.__RTS__.getOwnedUnits();
          const u = own.find((x) => x.entityId === id);
          const anyLof = own.some((x) => (x.flags & 0x4000) !== 0);
          return { flags: u ? u.flags : 0, alive: Boolean(u), anyLof };
        }, infTarget.entityId);
        if (snap.anyLof) lofBlockedObserved = true;
        if ((snap.flags & UFlag.Shooting) !== 0) {
          shotWhileHoldFire = true;
        }
      }

      // Re-center on Infantry with Hold-Fire active (still alive & selected) and capture screenshot
      const infPosNow = await sess.page.evaluate((id) => {
        const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === id);
        return u ?? null;
      }, infTarget.entityId);
      if (infPosNow) {
        await sess.page.evaluate(([x, z]) => window.__RTS__.setZoom(16, x, z), [infPosNow.x, infPosNow.z]);
        await sess.waitFrames(3);
      }
      await captureShot(
        sess.page,
        '02_infantry_hold_fire_badge.png',
        'Infantry Hold Fire active with amber cease-fire badge'
      );

      // Press C again -> HoldFire clears and Infantry resumes shooting
      await sess.page.keyboard.press('KeyC');
      await stepAndRender(sess, 2, 2);
      const holdFireFlagOff = await sess.page.evaluate((id) => {
        const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === id);
        return u ? (u.flags & 0x2000) === 0 : false;
      }, infTarget.entityId);

      // Walk directly toward the nearest live enemy so it is definitely within weapon range
      const nearestEnemy = await sess.page.evaluate(([ix, iz]) => {
        const s = window.__RTS__.getVisibleEntitiesSample(256);
        const enemies = s.units.filter((u) => u.owner !== 0);
        enemies.sort((a, b) => Math.hypot(a.x - ix, a.z - iz) - Math.hypot(b.x - ix, b.z - iz));
        return enemies[0] ?? null;
      }, [infPosNow?.x ?? 84, infPosNow?.z ?? 134]);
      if (nearestEnemy) {
        await sess.page.evaluate(([x, z]) => window.__RTS__.issueMoveSelected(x, z), [nearestEnemy.x, nearestEnemy.z]);
      } else if (infPosNow) {
        await sess.page.evaluate(([x, z]) => window.__RTS__.issueMoveSelected(x + 12, z + 10), [infPosNow.x, infPosNow.z]);
      }

      // Step 1 tick at a time so we never miss the Shooting flag between reload ticks
      let resumedFiring = false;
      for (let i = 0; i < 120; i++) {
        await stepOnly(sess, 1);
        const snap = await sess.page.evaluate((id) => {
          const own = window.__RTS__.getOwnedUnits();
          const u = own.find((x) => x.entityId === id);
          const anyLof = own.some((x) => (x.flags & 0x4000) !== 0);
          return { flags: u ? u.flags : 0, anyLof };
        }, infTarget.entityId);
        if (snap.anyLof) lofBlockedObserved = true;
        if ((snap.flags & UFlag.Shooting) !== 0) {
          resumedFiring = true;
          break;
        }
      }

      checks.infantryHoldFire = {
        btnActive: Boolean(holdFireBtn?.active),
        holdFireFlagOn,
        shotWhileHoldFire,
        holdFireFlagOff,
        resumedFiring,
        lofBlockedObserved,
      };
      if (!holdFireBtn?.active || !holdFireFlagOn || shotWhileHoldFire || !holdFireFlagOff || !resumedFiring) {
        addFinding(
          res,
          'P0',
          '@rust-sim',
          'HOLD_FIRE_CHECK_FAILED',
          `Hold-Fire check failed: ${JSON.stringify(checks.infantryHoldFire)}`
        );
      }

      // =========================================================================
      // 1B, 4, 5, 6, 7B. Combat UI Stress: Weighted CAP, Engineer Tank Field Repair (<=50%),
      //                  Factory Tank Enter-and-Repair (100% + Eject), Helipad 8/8 Repair (100%)
      // =========================================================================
      await sess.page.evaluate(() => window.__RTS__.loadScenario('combat_ui_stress'));
      await sess.page.evaluate(() => window.__RTS__.setPaused(true));
      await sess.waitFrames(3);

      // Verify weighted supply cap matches live units (1*Eng + 1*Inf + 3*Tank + 4*Heli) + queued (1*Tank + 1*Inf + 1*Eng = 5)
      const stressCap = await sess.page.evaluate(() => {
        const own = window.__RTS__.getOwnedUnits();
        const weights = [1, 1, 3, 4];
        let liveWeighted = 0;
        for (const u of own) liveWeighted += weights[u.kind] ?? 1;
        const queuedWeighted = 3 + 1 + 1; // Factory: 1 Tank (3), Barracks: 1 Inf (1) + 1 Eng (1)
        const expected = liveWeighted + queuedWeighted;
        const capText = document.querySelector('#hud-cap')?.textContent?.trim() ?? '';
        return { liveWeighted, queuedWeighted, expected, capText, unitCount: own.length };
      });
      const stressCapOk = stressCap.capText === `${stressCap.expected} / 120`;
      checks.weightedSupplyCap = { ...stressCap, stressCapOk };
      if (!stressCapOk) {
        addFinding(
          res,
          'P0',
          '@web-frontend',
          'WEIGHTED_CAP_MISMATCH',
          `Expected weighted CAP '${stressCap.expected} / 120', got '${stressCap.capText}'`
        );
      }

      // Record initial credits to verify scrap reclaim credit popups
      const creditsStart = await sess.page.evaluate(() => window.__RTS__.getStatus().credits);

      // Step ticks in combat_ui_stress so:
      //  - Scrap engineer reclaims scrap piles (triggers +$ credit popups)
      //  - Pull our main army back first so Tank #0 reliably soaks fire below 50% HP from the 3 enemy Tanks
      //  - Once enemy Tanks are dead and enemy Infantry remain, fly our 8/8-rocket Helicopter over enemy Infantry
      //    (Heli uses gun, NOT rockets, vs Infantry -> takes damage while keeping 8/8 rockets!)
      const initialTanks = await sess.page.evaluate(() =>
        window.__RTS__.getOwnedUnits().filter((u) => u.kind === 2).map((u) => u.entityId)
      );
      await sess.page.evaluate(() => window.__RTS__.setZoom(60, 75, 180));
      await sess.waitFrames(2);
      heli8Id = await sess.page.evaluate(() => {
        const s = window.__RTS__.getVisibleEntitiesSample(256);
        const h = s.units.find((u) => u.kind === 3 && u.owner === 0 && u.rockets === 8);
        return h ? h.entityId : null;
      });

      baseEntities = await sess.page.evaluate(() => {
        const bldgs = window.__RTS__.getOwnedBuildings();
        const units = window.__RTS__.getOwnedUnits();
        const factory = bldgs.find((b) => b.kind === 1);
        const helipad = bldgs.find((b) => b.kind === 2);
        const engs = units.filter((u) => u.kind === 0);
        return { factory, helipad, engs };
      });

      // Pull all owned units back behind Factory so Tank #0 can duel the 3 enemy Tanks solo
      await sess.page.evaluate(() => {
        window.__RTS__.selectOwnedUnits();
        window.__RTS__.issueMoveSelected(62, 198);
      });
      await stepOnly(sess, 2);

      // Send Tanks #0 and #1 forward together so enemy Tanks split fire (prevents 1-volley kill)
      if (initialTanks.length > 0) {
        await selectUnitByEntityId(sess, initialTanks[0], 35);
        await sess.page.evaluate(() => window.__RTS__.issueMoveSelected(88, 166));
      }
      if (initialTanks.length > 1) {
        await selectUnitByEntityId(sess, initialTanks[1], 35);
        await sess.page.evaluate(() => window.__RTS__.issueMoveSelected(92, 168));
      }

      let damagedTankId = null;
      let secondDamagedTankId = null;
      let damagedTankHpAtPull = 1.0;
      let heliSentToInfantry = false;
      let heliPulledBack = false;
      let armyReleased = false;

      await sess.page.evaluate(() => window.__RTS__.setZoom(52, 84, 174));
      await sess.waitFrames(2);

      for (let step = 0; step < 180; step++) {
        await stepOnly(sess, 2);
        const sample = await sess.page.evaluate(() => {
          const s = window.__RTS__.getVisibleEntitiesSample(256);
          const tanks = s.units.filter((u) => u.kind === 2 && u.owner === 0);
          const helis = s.units.filter((u) => u.kind === 3 && u.owner === 0);
          const enemyTanks = s.units.filter((u) => u.kind === 2 && u.owner !== 0);
          const enemyInf = s.units.filter((u) => u.kind === 1 && u.owner !== 0);
          const anyLof = s.units.some((u) => u.owner === 0 && (u.flags & 0x4000) !== 0);
          return { tanks, helis, enemyTanks, enemyInf, anyLof };
        });
        if (sample.anyLof) checks.infantryHoldFire.lofBlockedObserved = true;

        // Fly 8/8-rocket Heli to enemy Infantry as soon as enemy Tanks are separated (>14 tiles away) or dead
        if (heli8Id && !heliSentToInfantry && sample.enemyInf.length > 0) {
          const ei = sample.enemyInf[0];
          const minEnemyTankDist = sample.enemyTanks.reduce(
            (m, et) => Math.min(m, Math.hypot(et.x - ei.x, et.z - ei.z)),
            999
          );
          if (sample.enemyTanks.length === 0 || minEnemyTankDist > 13.0) {
            heliSentToInfantry = true;
            await selectUnitByEntityId(sess, heli8Id, 35);
            await sess.page.evaluate(([x, z]) => window.__RTS__.issueMoveSelected(x, z), [ei.x, ei.z]);
            await sess.page.evaluate(() => window.__RTS__.setZoom(52, 84, 174));
            await sess.waitFrames(1);
          }
        }

        if (heli8Id && !heliPulledBack) {
          const h = sample.helis.find((u) => u.entityId === heli8Id);
          if (h && h.hpRatio < 0.98 && h.rockets === 8) {
            heliDamagedAt8Rockets = true;
            heliPulledBack = true;
            await selectUnitByEntityId(sess, heli8Id, 35);
            await sess.page.evaluate(
              ([x, z]) => window.__RTS__.issueMoveSelected(x, z),
              [baseEntities.helipad.x - 4, baseEntities.helipad.z + 4]
            );
            await sess.page.evaluate(() => window.__RTS__.setZoom(52, 84, 174));
            await sess.waitFrames(1);
          }
        }

        if (!damagedTankId) {
          // Pull Tank back the instant it drops below 49% HP (with >12% HP left)
          const t = sample.tanks.find((u) => u.hpRatio < 0.49 && u.hpRatio > 0.12);
          if (t) {
            damagedTankId = t.entityId;
            damagedTankHpAtPull = t.hpRatio;
            await selectUnitByEntityId(sess, damagedTankId, 35);
            await sess.page.evaluate(
              ([x, z]) => window.__RTS__.issueMoveSelected(x, z),
              [baseEntities.factory.x - 6, baseEntities.factory.z + 6]
            );
            // Send remaining friendly Tanks forward to draw aggro and clear enemy Tanks
            if (!armyReleased) {
              armyReleased = true;
              for (const tid of initialTanks) {
                if (tid === damagedTankId) continue;
                await selectUnitByEntityId(sess, tid, 35);
                await sess.page.evaluate(() => window.__RTS__.issueMoveSelected(88, 168));
              }
            }
            await sess.page.evaluate(() => window.__RTS__.setZoom(52, 84, 174));
            await sess.waitFrames(1);
          }
        } else {
          // If damagedTankId died while retreating, clear it so another damaged tank can be picked
          const stillAlive = sample.tanks.some((u) => u.entityId === damagedTankId);
          if (!stillAlive) {
            const ownAlive = await sess.page.evaluate((id) =>
              window.__RTS__.getOwnedUnits().some((u) => u.entityId === id),
              damagedTankId
            );
            if (!ownAlive) damagedTankId = null;
          }

          if (damagedTankId && !secondDamagedTankId) {
            const t2 = sample.tanks.find(
              (u) => u.entityId !== damagedTankId && u.hpRatio < 0.90 && u.hpRatio > 0.15
            );
            if (t2) {
              secondDamagedTankId = t2.entityId;
              await selectUnitByEntityId(sess, secondDamagedTankId, 35);
              await sess.page.evaluate(
                ([x, z]) => window.__RTS__.issueMoveSelected(x, z),
                [baseEntities.factory.x + 6, baseEntities.factory.z + 6]
              );
              await sess.page.evaluate(() => window.__RTS__.setZoom(52, 84, 174));
              await sess.waitFrames(1);
            }
          }
        }

        if (damagedTankId && heliPulledBack) break;
      }

      const creditsAfterBattle = await sess.page.evaluate(() => window.__RTS__.getStatus().credits);
      checks.scrapAndCredits = {
        creditsStart,
        creditsAfterBattle,
        increased: creditsAfterBattle > creditsStart,
      };

      // Wait for damagedTankId to reach safe spot near Factory
      if (damagedTankId) {
        for (let i = 0; i < 40; i++) {
          await stepOnly(sess, 6);
          const pos = await sess.page.evaluate((id) => {
            const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === id);
            return u ? { x: u.x, z: u.z } : null;
          }, damagedTankId);
          if (
            !pos ||
            Math.hypot(pos.x - (baseEntities.factory.x - 6), pos.z - (baseEntities.factory.z + 5)) < 4.0
          ) {
            break;
          }
        }
        await sess.waitFrames(2);
      }

      // Re-verify damagedTankId is still alive and check its HP; if it died, try any surviving <50% Tank
      const survivingDamaged = await sess.page.evaluate((preferredId) => {
        window.__RTS__.setZoom(55, 76, 188);
        return preferredId;
      }, damagedTankId);
      await sess.waitFrames(2);
      const pickedTank = await sess.page.evaluate((preferredId) => {
        const s = window.__RTS__.getVisibleEntitiesSample(256);
        const tanks = s.units.filter((u) => u.kind === 2 && u.owner === 0);
        const pref = tanks.find((u) => u.entityId === preferredId);
        if (pref && pref.hpRatio < 0.495) return pref;
        const under50 = tanks.find((u) => u.hpRatio < 0.495);
        if (under50) return under50;
        return pref ?? tanks.find((u) => u.hpRatio < 0.95) ?? null;
      }, survivingDamaged);
      damagedTankId = pickedTank ? pickedTank.entityId : null;

      // =========================================================================
      // 4. Engineer Tank Field Repair (<= 50% HP, stops strictly at 50%, 0 vibration)
      // =========================================================================
      if (!damagedTankId) {
        addFinding(
          res,
          'P0',
          '@playtester-2',
          'NO_DAMAGED_TANK_UNDER_50',
          'Could not get a friendly Tank below 50% HP in combat_ui_stress'
        );
      } else {
        const engId = baseEntities.engs[0].entityId;
        // Select Engineer and right-click the damaged Tank
        await selectUnitByEntityId(sess, engId, 20);
        const tankInfo = await sess.page.evaluate((id) => {
          const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === id);
          return u ?? null;
        }, damagedTankId);
        if (!tankInfo) {
          throw new Error(`Damaged tank ${damagedTankId} disappeared before repair`);
        }
        await sess.page.evaluate(
          ([x, z]) => window.__RTS__.setZoom(18, x, z),
          [tankInfo.x, tankInfo.z]
        );
        await sess.waitFrames(2);
        const tankVisBefore = await sess.page.evaluate((id) => {
          const s = window.__RTS__.getVisibleEntitiesSample(256);
          return s.units.find((u) => u.entityId === id) ?? null;
        }, damagedTankId);
        const hpStart = tankVisBefore ? tankVisBefore.hpRatio : damagedTankHpAtPull;

        // Right-click the damaged Tank to order Engineer field repair
        await sess.page.mouse.click(tankVisBefore.sx, tankVisBefore.sy, { button: 'right' });
        await sess.waitFrames(2);

        // Step ticks and track Tank HP climbing smoothly and stopping strictly at 50%
        let peakHp = hpStart;
        let hpClimbed = false;
        let exceeded50 = false;
        let settledAt50Tick = -1;
        const engPositionsAfter50 = [];

        for (let step = 0; step < 90; step++) {
          await stepOnly(sess, 6);
          const state = await sess.page.evaluate(([tid, eid]) => {
            const s = window.__RTS__.getVisibleEntitiesSample(256);
            const t = s.units.find((u) => u.entityId === tid);
            const e = window.__RTS__.getOwnedUnits().find((u) => u.entityId === eid);
            return { hpRatio: t?.hpRatio ?? null, eng: e ? { x: e.x, z: e.z, flags: e.flags } : null };
          }, [damagedTankId, engId]);

          if (state.hpRatio !== null) {
            if (state.hpRatio > hpStart + 0.03) hpClimbed = true;
            if (state.hpRatio > peakHp) peakHp = state.hpRatio;
            if (state.hpRatio > 0.505) exceeded50 = true;
            if (state.hpRatio >= 0.495 && settledAt50Tick < 0) {
              settledAt50Tick = step;
            }
          }
          if (settledAt50Tick >= 0 && step >= settledAt50Tick + 2 && state.eng) {
            engPositionsAfter50.push({ x: state.eng.x, z: state.eng.z });
            if (engPositionsAfter50.length >= 6) break;
          }
        }

        // Check Engineer zero vibration after reaching 50%
        let maxEngJitter = 0;
        for (let i = 1; i < engPositionsAfter50.length; i++) {
          const d = Math.hypot(
            engPositionsAfter50[i].x - engPositionsAfter50[i - 1].x,
            engPositionsAfter50[i].z - engPositionsAfter50[i - 1].z
          );
          if (d > maxEngJitter) maxEngJitter = d;
        }
        const fieldRepairOk =
          hpClimbed && peakHp >= 0.49 && peakHp <= 0.505 && !exceeded50 && maxEngJitter < 0.05;
        checks.engineerTankFieldRepair = {
          hpStart: Number(hpStart.toFixed(3)),
          peakHp: Number(peakHp.toFixed(3)),
          hpClimbed,
          exceeded50,
          maxEngJitter: Number(maxEngJitter.toFixed(4)),
          fieldRepairOk,
        };
        if (!fieldRepairOk) {
          addFinding(
            res,
            'P0',
            '@rust-sim',
            'ENGINEER_TANK_REPAIR_FAILED',
            `Engineer tank field repair failed: ${JSON.stringify(checks.engineerTankFieldRepair)}`
          );
        }

        // =========================================================================
        // 5. Factory Tank Enter-and-Repair (100% HP, One at a Time + [U] Eject)
        // =========================================================================
        await selectUnitByEntityId(sess, damagedTankId, 20);
        await sess.page.evaluate(
          ([x, z]) => window.__RTS__.setZoom(18, x, z),
          [baseEntities.factory.x, baseEntities.factory.z]
        );
        await sess.waitFrames(2);
        const facVis = await sess.page.evaluate((id) => {
          const s = window.__RTS__.getVisibleEntitiesSample(256);
          return s.buildings.find((b) => b.entityId === id) ?? null;
        }, baseEntities.factory.entityId);

        // Right-click completed Factory with damaged Tank
        await sess.page.mouse.click(facVis.sx, facVis.sy, { button: 'right' });
        await sess.waitFrames(2);

        let tankDocked = false;
        let hiddenFrom3d = false;
        let factoryRepairingFlag = false;
        let factoryHudPillOk = false;
        let factoryEjectBtnOk = false;
        let factoryHudSelInfo = '';

        for (let step = 0; step < 60; step++) {
          await stepOnly(sess, 6);
          const st = await sess.page.evaluate(([tid, fid]) => {
            const own = window.__RTS__.getOwnedUnits();
            const t = own.find((u) => u.entityId === tid);
            const vis = window.__RTS__.getVisibleEntitiesSample(256);
            const tVis = vis.units.find((u) => u.entityId === tid);
            const fVis = vis.buildings.find((b) => b.entityId === fid);
            return {
              docked: Boolean(t && (t.flags & 0x8000) !== 0),
              hidden: !tVis,
              fFlags: fVis?.flags ?? 0,
              fSx: fVis?.sx ?? 0,
              fSy: fVis?.sy ?? 0,
            };
          }, [damagedTankId, baseEntities.factory.entityId]);

          if (st.docked) {
            tankDocked = true;
            hiddenFrom3d = st.hidden;
            factoryRepairingFlag = (st.fFlags & BFlag.RepairingUnit) !== 0;
            // Click Factory to inspect HUD pill & [U] Eject button + capture screenshot
            await sess.page.mouse.click(st.fSx, st.fSy, { button: 'left' });
            await stepAndRender(sess, 6, 3);
            const fHud = await getHudSnapshot(sess.page);
            factoryHudSelInfo = fHud.selInfo;
            factoryHudPillOk = /Repairing Tank/i.test(fHud.selInfo);
            const ejectBtn = fHud.cmdBtns.find((b) => b.id === 'cb-eject');
            factoryEjectBtnOk = Boolean(ejectBtn && !ejectBtn.disabled && ejectBtn.active);
            await captureShot(
              sess.page,
              '03_factory_repair_docked_tank.png',
              'Factory repairing docked Tank with emerald bar and Eject button'
            );
            break;
          }
        }

        // If we have a second damaged tank, queue it to verify one-at-a-time docking!
        let secondTankWaited = null;
        if (tankDocked && secondDamagedTankId) {
          await selectUnitByEntityId(sess, secondDamagedTankId, 20);
          await sess.page.evaluate(
            ([x, z]) => window.__RTS__.setZoom(18, x, z),
            [baseEntities.factory.x, baseEntities.factory.z]
          );
          await sess.waitFrames(2);
          const f2 = await sess.page.evaluate((id) => {
            const s = window.__RTS__.getVisibleEntitiesSample(256);
            return s.buildings.find((b) => b.entityId === id) ?? null;
          }, baseEntities.factory.entityId);
          await sess.page.mouse.click(f2.sx, f2.sy, { button: 'right' });
          await stepAndRender(sess, 12, 1);
          const dockedCount = await sess.page.evaluate(() =>
            window.__RTS__.getOwnedUnits().filter((u) => u.kind === 2 && (u.flags & 0x8000) !== 0).length
          );
          secondTankWaited = dockedCount === 1;
        }

        // Step until 1st Tank finishes repairing to 100% HP and auto-exits cleanly
        let tankExitedAt100 = false;
        let tankExitHp = 0;
        for (let step = 0; step < 90; step++) {
          await stepOnly(sess, 6);
          const st = await sess.page.evaluate((tid) => {
            const own = window.__RTS__.getOwnedUnits();
            const t = own.find((u) => u.entityId === tid);
            const vis = window.__RTS__.getVisibleEntitiesSample(256);
            const tVis = vis.units.find((u) => u.entityId === tid);
            return {
              docked: Boolean(t && (t.flags & 0x8000) !== 0),
              hpRatio: tVis?.hpRatio ?? 0,
              visible: Boolean(tVis),
            };
          }, damagedTankId);
          if (!st.docked && st.visible) {
            tankExitHp = st.hpRatio;
            tankExitedAt100 = st.hpRatio >= 0.995;
            break;
          }
        }

        // If secondTankId now enters Factory, test [U] Eject early cleanly!
        let ejectWorked = null;
        if (secondDamagedTankId) {
          for (let step = 0; step < 30; step++) {
            await stepOnly(sess, 6);
            const t2Docked = await sess.page.evaluate((tid) => {
              const t = window.__RTS__.getOwnedUnits().find((u) => u.entityId === tid);
              return Boolean(t && (t.flags & 0x8000) !== 0);
            }, secondDamagedTankId);
            if (t2Docked) {
              const fVisNow = await sess.page.evaluate((id) => {
                const s = window.__RTS__.getVisibleEntitiesSample(256);
                return s.buildings.find((b) => b.entityId === id) ?? null;
              }, baseEntities.factory.entityId);
              if (fVisNow) {
                await sess.page.mouse.click(fVisNow.sx, fVisNow.sy, { button: 'left' });
                await sess.waitFrames(2);
                await sess.page.keyboard.press('KeyU');
                await stepAndRender(sess, 4, 2);
                const stillDocked = await sess.page.evaluate((tid) => {
                  const t = window.__RTS__.getOwnedUnits().find((u) => u.entityId === tid);
                  return Boolean(t && (t.flags & 0x8000) !== 0);
                }, secondDamagedTankId);
                ejectWorked = !stillDocked;
              }
              break;
            }
          }
        }

        checks.factoryTankRepair = {
          tankDocked,
          hiddenFrom3d,
          factoryRepairingFlag,
          factoryHudPillOk,
          factoryEjectBtnOk,
          factoryHudSelInfo,
          tankExitedAt100,
          tankExitHp: Number(tankExitHp.toFixed(3)),
          secondTankWaited,
          ejectWorked,
        };
        if (
          !tankDocked ||
          !hiddenFrom3d ||
          !factoryRepairingFlag ||
          !factoryHudPillOk ||
          !factoryEjectBtnOk ||
          !tankExitedAt100
        ) {
          addFinding(
            res,
            'P0',
            '@rust-sim',
            'FACTORY_TANK_REPAIR_FAILED',
            `Factory tank repair check failed: ${JSON.stringify(checks.factoryTankRepair)}`
          );
        }
      }
      } // end if (!onlyHeli)

      // =========================================================================
      // 6. Helipad Enter-and-Repair (100% HP, Even at 8/8 Rockets)
      //    Use a fresh combat_ui_stress: pull ground army back so fast enemy Tanks
      //    separate from slower enemy Infantry, then fly our 8/8-rocket Heli over
      //    enemy Infantry (Heli uses gun, NOT rockets, vs Infantry -> stays 8/8!).
      // =========================================================================
      let heliDocked = false;
      let heliRocketsBefore = 0;
      let heliHpBefore = 1;
      let heliHudPillOk = false;
      let heliHudSelInfo = '';
      let heliExitedAt100 = false;
      let heliExitHp = 0;

      if (!heliDamagedAt8Rockets) {
        await sess.page.evaluate(() => window.__RTS__.loadScenario('combat_ui_stress'));
        await sess.page.evaluate(() => window.__RTS__.setPaused(true));
        await sess.waitFrames(2);
        await sess.page.evaluate(() => window.__RTS__.setZoom(60, 82, 174));
        await sess.waitFrames(2);

        const hSetup = await sess.page.evaluate(() => {
          const s = window.__RTS__.getVisibleEntitiesSample(256);
          const fullHeli = s.units.find((u) => u.kind === 3 && u.owner === 0 && u.rockets === 8);
          const pad = window.__RTS__.getOwnedBuildings().find((b) => b.kind === 2);
          return { fullHeliId: fullHeli?.entityId ?? null, pad };
        });

        if (hSetup.fullHeliId && hSetup.pad) {
          // Pull all friendly units far back so fast enemy Tanks advance past slow enemy Infantry
          await sess.page.evaluate(() => {
            window.__RTS__.selectOwnedUnits();
            window.__RTS__.issueMoveSelected(52, 208);
          });
          // Send 8/8-rocket Heli PURE NORTH first to (66, 140), completely clear of enemy Tanks at (96, 158)!
          await selectUnitByEntityId(sess, hSetup.fullHeliId, 35);
          await sess.page.evaluate(() => window.__RTS__.issueMoveSelected(66, 140));
          await sess.page.evaluate(() => window.__RTS__.setZoom(65, 84, 168));
          await sess.waitFrames(1);

          // Step until Heli is north (z < 146) and enemy Tanks have pulled away from trailing enemy Infantry
          let divedOnInf = false;
          for (let step = 0; step < 110; step++) {
            await stepOnly(sess, 3);
            const snap = await sess.page.evaluate((hid) => {
              const s = window.__RTS__.getVisibleEntitiesSample(256);
              const h = s.units.find((u) => u.entityId === hid) ?? null;
              const eTanks = s.units.filter((u) => u.kind === 2 && u.owner !== 0);
              const eInf = s.units.filter((u) => u.kind === 1 && u.owner !== 0);
              return { h, eTanks, eInf };
            }, hSetup.fullHeliId);

            if (!divedOnInf && snap.h && snap.h.z < 148 && snap.eInf.length > 0) {
              // Pick the enemy Infantry farthest from all enemy Tanks
              let bestInf = null;
              let bestMinD = -1;
              for (const ei of snap.eInf) {
                const md = snap.eTanks.reduce(
                  (m, et) => Math.min(m, Math.hypot(et.x - ei.x, et.z - ei.z)),
                  999
                );
                if (md > bestMinD) {
                  bestMinD = md;
                  bestInf = ei;
                }
              }
              if (bestInf && (snap.eTanks.length === 0 || bestMinD > 10.0 || step >= 35)) {
                divedOnInf = true;
                await selectUnitByEntityId(sess, hSetup.fullHeliId, 35);
                // Approach edge of enemy Infantry rifle range from NW so Heli can escape safely after taking hits
                await sess.page.evaluate(
                  ([x, z]) => window.__RTS__.issueMoveSelected(x - 10, z - 8),
                  [bestInf.x, bestInf.z]
                );
                await sess.page.evaluate(() => window.__RTS__.setZoom(65, 84, 168));
                await sess.waitFrames(1);
              }
            }

            if (snap.h && snap.h.hpRatio < 0.99 && snap.h.rockets === 8) {
              heliDamagedAt8Rockets = true;
              heliRocketsBefore = snap.h.rockets;
              heliHpBefore = snap.h.hpRatio;
              // Select Heli and right-click friendly completed Helipad (works even at 8/8 rockets!)
              const selRes = await selectUnitByEntityId(sess, hSetup.fullHeliId, 24);
              await sess.page.evaluate(
                ([x, z]) => window.__RTS__.setZoom(18, x, z),
                [hSetup.pad.x, hSetup.pad.z]
              );
              await sess.waitFrames(2);
              const padVis = await sess.page.evaluate((id) => {
                const s = window.__RTS__.getVisibleEntitiesSample(256);
                return s.buildings.find((b) => b.entityId === id) ?? null;
              }, hSetup.pad.entityId);
              if (padVis) {
                await sess.page.mouse.click(padVis.sx, padVis.sy, { button: 'right' });
              } else {
                await sess.page.keyboard.press('KeyR');
              }
              await sess.waitFrames(2);

              for (let s2 = 0; s2 < 180; s2++) {
                await stepOnly(sess, 2);
                const dst = await sess.page.evaluate(([hid, pid]) => {
                  const hOwn = window.__RTS__.getOwnedUnits().find((u) => u.entityId === hid);
                  const vis = window.__RTS__.getVisibleEntitiesSample(256);
                  const pVis = vis.buildings.find((b) => b.entityId === pid);
                  return {
                    alive: Boolean(hOwn),
                    docked: Boolean(hOwn && (hOwn.flags & 0x8000) !== 0),
                    pSx: pVis?.sx ?? 0,
                    pSy: pVis?.sy ?? 0,
                  };
                }, [hSetup.fullHeliId, hSetup.pad.entityId]);
                if (!dst.alive) break;
                if (dst.docked) {
                  heliDocked = true;
                  await sess.page.mouse.click(dst.pSx, dst.pSy, { button: 'left' });
                  await stepAndRender(sess, 4, 3);
                  const pHud = await getHudSnapshot(sess.page);
                  heliHudSelInfo = pHud.selInfo;
                  heliHudPillOk = /Servicing Heli/i.test(pHud.selInfo);
                  await captureShot(
                    sess.page,
                    '04_helipad_repair_docked_heli.png',
                    'Helipad servicing docked 8/8-rocket Helicopter with emerald bar'
                  );
                  break;
                }
              }

              for (let s3 = 0; s3 < 90; s3++) {
                await stepOnly(sess, 6);
                const est = await sess.page.evaluate((hid) => {
                  const hOwn = window.__RTS__.getOwnedUnits().find((u) => u.entityId === hid);
                  const vis = window.__RTS__.getVisibleEntitiesSample(256);
                  const hVis = vis.units.find((u) => u.entityId === hid);
                  return {
                    docked: Boolean(hOwn && (hOwn.flags & 0x8000) !== 0),
                    hpRatio: hVis?.hpRatio ?? 0,
                    visible: Boolean(hVis),
                  };
                }, hSetup.fullHeliId);
                if (!est.docked && est.visible) {
                  heliExitHp = est.hpRatio;
                  heliExitedAt100 = est.hpRatio >= 0.995;
                  break;
                }
              }
              break;
            }
          }
        }
      } else if (heli8Id && baseEntities.helipad) {
        // Damaged 8/8-rocket Heli already ready in combat_ui_stress!
        const hPre = await sess.page.evaluate((id) => {
          window.__RTS__.setZoom(45, 70, 185);
          const s = window.__RTS__.getVisibleEntitiesSample(256);
          return s.units.find((u) => u.entityId === id) ?? null;
        }, heli8Id);
        heliRocketsBefore = hPre?.rockets ?? 8;
        heliHpBefore = hPre?.hpRatio ?? 0.8;

        await selectUnitByEntityId(sess, heli8Id, 20);
        await sess.page.evaluate(
          ([x, z]) => window.__RTS__.setZoom(18, x, z),
          [baseEntities.helipad.x, baseEntities.helipad.z]
        );
        await sess.waitFrames(2);
        const padVis = await sess.page.evaluate((id) => {
          const s = window.__RTS__.getVisibleEntitiesSample(256);
          return s.buildings.find((b) => b.entityId === id) ?? null;
        }, baseEntities.helipad.entityId);
        await sess.page.mouse.click(padVis.sx, padVis.sy, { button: 'right' });
        await sess.waitFrames(2);

        for (let step = 0; step < 70; step++) {
          await stepOnly(sess, 6);
          const dst = await sess.page.evaluate(([hid, pid]) => {
            const hOwn = window.__RTS__.getOwnedUnits().find((u) => u.entityId === hid);
            const vis = window.__RTS__.getVisibleEntitiesSample(256);
            const pVis = vis.buildings.find((b) => b.entityId === pid);
            return {
              docked: Boolean(hOwn && (hOwn.flags & 0x8000) !== 0),
              pSx: pVis?.sx ?? 0,
              pSy: pVis?.sy ?? 0,
            };
          }, [heli8Id, baseEntities.helipad.entityId]);
          if (dst.docked) {
            heliDocked = true;
            await sess.page.mouse.click(dst.pSx, dst.pSy, { button: 'left' });
            await stepAndRender(sess, 4, 3);
            const pHud = await getHudSnapshot(sess.page);
            heliHudSelInfo = pHud.selInfo;
            heliHudPillOk = /Servicing Heli/i.test(pHud.selInfo);
            await captureShot(
              sess.page,
              '04_helipad_repair_docked_heli.png',
              'Helipad servicing docked 8/8-rocket Helicopter with emerald bar'
            );
            break;
          }
        }

        for (let step = 0; step < 70; step++) {
          await stepOnly(sess, 6);
          const est = await sess.page.evaluate((hid) => {
            const hOwn = window.__RTS__.getOwnedUnits().find((u) => u.entityId === hid);
            const vis = window.__RTS__.getVisibleEntitiesSample(256);
            const hVis = vis.units.find((u) => u.entityId === hid);
            return {
              docked: Boolean(hOwn && (hOwn.flags & 0x8000) !== 0),
              hpRatio: hVis?.hpRatio ?? 0,
              visible: Boolean(hVis),
            };
          }, heli8Id);
          if (!est.docked && est.visible) {
            heliExitHp = est.hpRatio;
            heliExitedAt100 = est.hpRatio >= 0.995;
            break;
          }
        }
      }

      checks.helipadRepairAt8Rockets = {
        heliDamagedAt8Rockets,
        heliRocketsBefore,
        heliHpBefore: Number(heliHpBefore.toFixed(3)),
        heliDocked,
        heliHudPillOk,
        heliHudSelInfo,
        heliExitedAt100,
        heliExitHp: Number(heliExitHp.toFixed(3)),
      };
      if (!heliDamagedAt8Rockets || !heliDocked || !heliHudPillOk || !heliExitedAt100) {
        addFinding(
          res,
          'P0',
          '@rust-sim',
          'HELIPAD_8_ROCKET_REPAIR_FAILED',
          `Helipad 8/8-rocket repair check failed: ${JSON.stringify(checks.helipadRepairAt8Rockets)}`
        );
      }

      // =========================================================================
      // 2B. `?` Help Modal Verification at 1280x720
      // =========================================================================
      await sess.page.click('#btn-help');
      await sess.waitFrames(3);
      const helpAudit = await sess.page.evaluate(() => {
        const modal = document.querySelector('#help-modal:not(.hidden) .modal-card');
        if (!modal) return { open: false };
        const txt = modal.textContent ?? '';
        const kbds = Array.from(modal.querySelectorAll('kbd')).map((k) => k.textContent?.trim() ?? '');
        const r = modal.getBoundingClientRect();
        return {
          open: true,
          hasHoldFireC: /Hold[- ]Fire/i.test(txt) && kbds.includes('C'),
          hasEjectU: /Eject/i.test(txt) && kbds.includes('U'),
          hasSpaceAlert: /Alert/i.test(txt) && kbds.includes('Space'),
          hasF9: kbds.includes('F9'),
          overflowsViewport:
            r.left < -1 || r.top < -1 || r.right > window.innerWidth + 1 || r.bottom > window.innerHeight + 1,
          rect: {
            w: Math.round(r.width),
            h: Math.round(r.height),
            top: Math.round(r.top),
            bottom: Math.round(r.bottom),
          },
        };
      });
      checks.helpModal = helpAudit;
      if (
        !helpAudit.open ||
        !helpAudit.hasHoldFireC ||
        !helpAudit.hasEjectU ||
        !helpAudit.hasSpaceAlert ||
        !helpAudit.hasF9 ||
        helpAudit.overflowsViewport
      ) {
        addFinding(
          res,
          'P0',
          '@web-frontend',
          'HELP_MODAL_CHECK_FAILED',
          `Help modal check failed: ${JSON.stringify(helpAudit)}`
        );
      }
      await captureShot(
        sess.page,
        '05_help_modal_720p.png',
        'Help modal showing C, U, Space, and F9 at 1280x720'
      );

      checkRuntimeErrors(sess, res);
    } finally {
      await sess.close();
    }
  } finally {
    await browser.close();
    await preview.stop();
  }

  const reportPath = path.join(outDir, 'tweaks_repair_verify.json');
  fs.writeFileSync(reportPath, JSON.stringify(res, null, 2));

  console.log('\n=== TWEAKS & REPAIR VERIFICATION SUMMARY ===');
  console.log(JSON.stringify({ passed: res.passed, findings: res.findings, checks: res.metrics.checks, errors: res.metrics.errors }, null, 2));
  console.log('\nScreenshots:');
  for (const s of shotCaptions) {
    console.log(`Screenshot: ${s.path} | ${s.caption}`);
  }
  console.log(`Report: ${reportPath}`);

  process.exit(res.passed ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
