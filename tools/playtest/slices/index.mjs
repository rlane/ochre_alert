import fs from 'node:fs';
import path from 'node:path';
import {
  UnitKind,
  UnitFlags,
  BuildingKind,
  BuildingFlags,
  addFinding,
  auditHudLayout,
  auditPathingSample,
  getPathingTelemetry,
  getSelectedSummary,
  projectWorld,
  realClickScreen,
  realDragBox,
  resetMotionMetrics,
  setPaused,
  stepAndRender,
  testScrollZoomCursorDrift,
} from '../lib/checks.mjs';
import { renderBurstStrip, renderFilmstrip, saveScreenshot } from '../lib/filmstrip.mjs';
import { runModeSwitching, runModeSwitchingMainThread } from './modes.mjs';
import { runConsole } from './console.mjs';
import { runLeaveMatch } from './leaveMatch.mjs';
import { runSkirmishReplay, runSkirmishReplayMainThread } from './skirmishReplay.mjs';
import { runQueueEarly, runWatching } from './watching.mjs';
import { runBugReportDialog, runLobbyAiPicker, runLobbyBugReport, runLoadFailure, runMpRejoin } from './ui.mjs';

function fmtTelemetrySubtitle(t) {
  if (!t) return 'no telemetry';
  return `t#${t.tick} mov:${t.movingUnits} stk:${t.stuckMovingUnits} fp:${t.footprintTerrainViolations}/${t.footprintBuildingViolations} gOv:${t.groundOverlapPairs}(${t.severeGroundOverlapPairs}) aOv:${t.airOverlapPairs}(${t.severeAirOverlapPairs}) thr:${t.angularThrashEvents}`;
}

async function captureFrame(session, frames, label, subtitle, individualPath = null) {
  await session.waitFrames(2);
  const buffer = await session.page.screenshot({ type: 'png' });
  frames.push({ label, subtitle, buffer });
  if (individualPath) {
    saveScreenshot(buffer, individualPath);
  }
  return buffer;
}

async function loadScenarioChecked(session, name, result) {
  const ok = await session.page.evaluate(async (scenarioName) => {
    if (!window.__RTS__?.loadScenario) return { ok: false, error: 'loadScenario hook missing' };
    try {
      await window.__RTS__.loadScenario(scenarioName);
      return { ok: true };
    } catch (e) {
      return { ok: false, error: String(e) };
    }
  }, name);
  if (!ok.ok) {
    addFinding(
      result,
      'P0',
      '@web-frontend',
      'SCENARIO_LOAD_FAILED',
      `Failed to load scenario '${name}': ${ok.error}`
    );
    return false;
  }
  await session.waitFrames(4);
  return true;
}

async function getEntitiesInfo(page) {
  return page.evaluate(() => {
    const ownedUnits = window.__RTS__?.getOwnedUnits?.() ?? [];
    const ownedBuildings = window.__RTS__?.getOwnedBuildings?.() ?? [];
    const visibleSample = window.__RTS__?.getVisibleEntitiesSample?.() ?? null;
    const status = window.__RTS__?.getStatus?.() ?? {};
    return { ownedUnits, ownedBuildings, visibleSample, status };
  });
}

function centroid(items) {
  if (!items || items.length === 0) return null;
  let sx = 0;
  let sz = 0;
  for (const it of items) {
    sx += it.x;
    sz += it.z;
  }
  return { x: sx / items.length, z: sz / items.length };
}

function computeSpread(units) {
  if (!units || units.length < 2) return { minPairDist: 999, avgCentroidDist: 0, tightPairs: 0 };
  const c = centroid(units);
  let sumC = 0;
  for (const u of units) sumC += Math.hypot(u.x - c.x, u.z - c.z);

  let minPairDist = 999;
  let tightPairs = 0;
  for (let i = 0; i < units.length; i++) {
    for (let j = i + 1; j < units.length; j++) {
      // Only compare same altitude layer (air vs ground)
      const isAirI = units[i].kind === UnitKind.Helicopter;
      const isAirJ = units[j].kind === UnitKind.Helicopter;
      if (isAirI !== isAirJ) continue;
      const d = Math.hypot(units[i].x - units[j].x, units[i].z - units[j].z);
      if (d < minPairDist) minPairDist = d;
      const minAllowed =
        units[i].kind === UnitKind.Tank || units[j].kind === UnitKind.Tank ? 1.15 : 0.45;
      if (d < minAllowed) tightPairs++;
    }
  }
  return {
    minPairDist: Number(minPairDist.toFixed(3)),
    avgCentroidDist: Number((sumC / units.length).toFixed(3)),
    tightPairs,
  };
}

/**
 * SLICE 1 (PRIORITY #1): bridge_pathing
 * 20 Tanks + 20 Infantry per side crossing narrow river bridge.
 */
export async function runBridgePathing(ctx) {
  const { session, browser, outDir, result } = ctx;
  if (!(await loadScenarioChecked(session, 'bridge_pathing', result))) return;

  await setPaused(session, true);
  const info0 = await getEntitiesInfo(session.page);

  // Focus camera nicely over bridge & approaching units
  const c0 = centroid(info0.ownedUnits) ?? { x: 128, z: 128 };
  await session.page.evaluate(({ x, z }) => {
    // Center between owned units and map center (bridge)
    const cx = (x + 128) * 0.5;
    const cz = (z + 128) * 0.5;
    window.__RTS__.setZoom(28, cx, cz);
  }, c0);
  await session.waitFrames(3);

  const frames = [];
  const samples = [];

  const t0 = await getPathingTelemetry(session.page);
  samples.push({ atSec: 0, telemetry: t0, spread: computeSpread(info0.ownedUnits) });
  await captureFrame(
    session,
    frames,
    't=0.0s (initial)',
    fmtTelemetrySubtitle(t0),
    path.join(outDir, 'bridge_pathing_t0.png')
  );
  result.screenshots.push(path.join(outDir, 'bridge_pathing_t0.png'));

  // Test real drag box-select on visible owned units & real right-click move across bridge
  const projectedOwned = [];
  for (const u of info0.ownedUnits) {
    const p = await projectWorld(session.page, u.x, u.kind === UnitKind.Helicopter ? 3.5 : 0.4, u.z);
    if (p && p.visible && p.x > 40 && p.x < 1240 && p.y > 85 && p.y < 580) {
      projectedOwned.push({ u, p });
    }
  }

  let boxSelectCount = 0;
  if (projectedOwned.length >= 2) {
    const minX = Math.max(20, Math.min(...projectedOwned.map((o) => o.p.x)) - 20);
    const maxX = Math.min(1260, Math.max(...projectedOwned.map((o) => o.p.x)) + 20);
    const minY = Math.max(82, Math.min(...projectedOwned.map((o) => o.p.y)) - 20);
    const maxY = Math.min(580, Math.max(...projectedOwned.map((o) => o.p.y)) + 20);
    await realDragBox(session, minX, minY, maxX, maxY, 'left');
    const sel = await getSelectedSummary(session.page);
    boxSelectCount = sel?.unitCount ?? sel?.selectedCount ?? sel?.count ?? 0;
    result.metrics.boxSelect = {
      expectedVisible: projectedOwned.length,
      selectedCount: boxSelectCount,
    };
    if (boxSelectCount === 0) {
      addFinding(
        result,
        'P0',
        '@web-frontend',
        'BOX_SELECT_EMPTY',
        `Real drag box-select over ${projectedOwned.length} visible owned units selected 0 units`
      );
    }

    // Issue real right-click move order toward open road on far side of bridge
    // (avoid clicking directly on a neutral civilian building)
    const bridgeAcrossX = c0.x < 128 ? 142 : 114;
    const bridgeAcrossZ = 128;
    const destPt = await projectWorld(session.page, bridgeAcrossX, 0.2, bridgeAcrossZ);
    if (destPt && destPt.visible && destPt.x > 30 && destPt.x < 1250 && destPt.y > 80 && destPt.y < 600) {
      await realClickScreen(session, destPt.x, destPt.y, 'right');
    }
  }

  // Center camera right on the bridge for the crossing filmstrip
  await session.page.evaluate(() => window.__RTS__.setZoom(26, 128, 128));
  await session.waitFrames(3);
  await resetMotionMetrics(session);

  const stepSchedule = [
    { deltaTicks: 40, sec: 2.0 },
    { deltaTicks: 40, sec: 4.0 },
    { deltaTicks: 60, sec: 7.0 },
    { deltaTicks: 60, sec: 10.0 },
  ];

  const initialCentroid = centroid(info0.ownedUnits);

  for (const step of stepSchedule) {
    await stepAndRender(session, step.deltaTicks, result);
    const tel = await getPathingTelemetry(session.page);
    const infoNow = await getEntitiesInfo(session.page);
    const spread = computeSpread(infoNow.ownedUnits);
    samples.push({ atSec: step.sec, telemetry: tel, spread, aliveOwned: infoNow.ownedUnits.length });

    auditPathingSample(tel, `bridge_pathing t=${step.sec}s`, result, {
      maxStuckP0: 6,
      maxStuckP1: 2,
      maxJitterP1: 5,
      maxSevereGroundP0: 2,
      maxSevereGroundP1: 0,
      maxGroundPairsP1: 6,
      maxWorstPenetrationP0: 0.75,
      maxWorstPenetrationP1: 0.38,
      maxIllegalTerrainP0: 0,
      maxBuildingOverlapP0: 2,
      maxBuildingOverlapP1: 0,
      maxFootprintTerrainP0: 0,
      maxFootprintBuildingP0: 0,
      checkMotionMetrics: step.sec >= 7.0,
      maxTortuosityP0: 3.5,
      maxTortuosityP1: 2.4,
      maxThrashP0: 25,
      maxThrashP1: 12,
      // Cumulative over 140..200 ticks across 40+ tanks funneling through a 2-lane bridge (<6% unit-ticks)
      maxStutterP1: Math.round(step.sec * 36),
    });

    const indiv = step.sec === 7.0 ? path.join(outDir, 'bridge_pathing_t7.png') : null;
    const buf = await captureFrame(session, frames, `t=${step.sec.toFixed(1)}s`, fmtTelemetrySubtitle(tel), indiv);
    if (indiv) result.screenshots.push(indiv);
    if (step.sec === 7.0 && ctx.blindDir) {
      saveScreenshot(buf, path.join(ctx.blindDir, 'bridge_pathing_tactical.png'));
    }

    // Upgrade #3: Capture 6-frame 0.15s burst strip right during active bridge crossing (t=4.0s)!
    if (step.sec === 4.0) {
      const burstFrames = [{ label: 't+0.00s', subtitle: fmtTelemetrySubtitle(tel), buffer: buf }];
      for (let bf = 1; bf < 6; bf++) {
        await stepAndRender(session, 3, result);
        const bTel = await getPathingTelemetry(session.page);
        const bBuf = await session.page.screenshot({ type: 'png' });
        burstFrames.push({
          label: `t+${(bf * 0.15).toFixed(2)}s`,
          subtitle: fmtTelemetrySubtitle(bTel),
          buffer: bBuf,
        });
      }
      const burstOut = path.join(outDir, 'burst_bridge_pathing.png');
      await renderBurstStrip(browser, burstFrames, burstOut, {
        title: 'BURST 0.15s: bridge_pathing — Active Bridge Crossing Continuity',
        blind: false,
      });
      result.filmstrips.push(burstOut);
      if (ctx.blindDir) {
        await renderBurstStrip(
          browser,
          burstFrames,
          path.join(ctx.blindDir, 'blind_burst_bridge_pathing.png'),
          { blind: true }
        );
      }
    }
  }

  const infoEnd = await getEntitiesInfo(session.page);
  const endCentroid = centroid(infoEnd.ownedUnits);
  const progressDist =
    initialCentroid && endCentroid
      ? Math.hypot(endCentroid.x - initialCentroid.x, endCentroid.z - initialCentroid.z)
      : 0;

  result.metrics.bridgeProgressDist = Number(progressDist.toFixed(2));
  result.metrics.samples = samples;

  if (infoEnd.ownedUnits.length > 0 && progressDist < 3.0) {
    addFinding(
      result,
      'P0',
      '@rust-sim',
      'BRIDGE_STALL',
      `Owned units barely advanced toward/across bridge over 10s (centroid displacement=${progressDist.toFixed(2)} tiles)`
    );
  }

  result.metrics.hud = await auditHudLayout(session, 'bridge_pathing', result);

  const stripPath = path.join(outDir, 'filmstrip_bridge_pathing.png');
  await renderFilmstrip(browser, frames, stripPath, {
    title: 'SLICE: bridge_pathing — 20 Tanks + 20 Infantry Bridge Crossing',
    columns: 3,
  });
  result.filmstrips.push(stripPath);
}

/**
 * SLICE 2: opening_build
 * Real click-pick Engineer, B build ghost on blocked vs valid site, Barracks construction + Infantry queue.
 */
export async function runOpeningBuild(ctx) {
  const { session, browser, outDir, result } = ctx;
  if (!(await loadScenarioChecked(session, 'opening_build', result))) return;

  await setPaused(session, true);
  await session.page.evaluate(() => window.__RTS__.jumpHome());
  await session.waitFrames(3);

  const info0 = await getEntitiesInfo(session.page);
  const eng = info0.ownedUnits.find((u) => u.kind === UnitKind.Engineer) ?? info0.ownedUnits[0];
  const frames = [];

  await captureFrame(
    session,
    frames,
    't=0.0s (start)',
    `credits=$${Math.round(info0.status.credits ?? 0)} units=${info0.ownedUnits.length}`
  );

  if (!eng) {
    addFinding(result, 'P0', '@rust-sim', 'MISSING_ENGINEER', 'opening_build spawned no owned Engineer');
    return;
  }

  // 1. Real mouse click-picking on Engineer
  const engPt = await projectWorld(session.page, eng.x, 0.5, eng.z);
  if (!engPt || !engPt.visible) {
    addFinding(result, 'P0', '@web-frontend', 'PROJECT_FAILED', `Engineer at (${eng.x},${eng.z}) not visible on screen`);
  } else {
    await realClickScreen(session, engPt.x, engPt.y, 'left');
    const sel = await getSelectedSummary(session.page);
    const selCount = sel?.unitCount ?? sel?.selectedCount ?? sel?.count ?? 0;
    result.metrics.engineerClickPick = { screen: engPt, sel };
    if (selCount !== 1) {
      addFinding(
        result,
        'P0',
        '@web-frontend',
        'ENGINEER_CLICK_PICK_FAILED',
        `Real mouse click at projected Engineer (${engPt.x.toFixed(1)}, ${engPt.y.toFixed(1)}) selected ${selCount} units (expected 1)`,
        { eng, engPt, sel }
      );
      // Fallback press E so rest of slice still runs
      await session.page.keyboard.press('KeyE');
      await session.waitFrames(2);
    }
  }

  // 2. Press 'B' for Barracks build ghost & test blocked site (forest) first, then valid open ground
  await session.page.keyboard.press('KeyB');
  await session.waitFrames(2);

  const creditsBeforeBlocked = (await getEntitiesInfo(session.page)).status.credits;
  // Click clearly blocked forest/edge location (+14, -10 from engineer near tree line)
  const blockedPt = await projectWorld(session.page, eng.x + 12, 0.2, eng.z - 12);
  if (blockedPt && blockedPt.visible && blockedPt.x > 60 && blockedPt.x < 1220 && blockedPt.y > 90 && blockedPt.y < 560) {
    await session.page.mouse.move(blockedPt.x, blockedPt.y);
    await session.waitFrames(2);
    await session.page.mouse.click(blockedPt.x, blockedPt.y, { button: 'left' });
    await session.waitFrames(2);
    const afterBlocked = await getEntitiesInfo(session.page);
    result.metrics.blockedBuildAttempt = {
      screen: blockedPt,
      buildingsAfter: afterBlocked.ownedBuildings.length,
      creditsDelta: Math.round((afterBlocked.status.credits ?? 0) - (creditsBeforeBlocked ?? 0)),
    };
    if (afterBlocked.ownedBuildings.length > 0) {
      addFinding(
        result,
        'P1',
        '@web-frontend',
        'BLOCKED_BUILD_ALLOWED',
        `Build placement [B] on blocked forest site unexpectedly placed a building`
      );
    }
    // Re-arm B if needed
    await session.page.keyboard.press('KeyB');
    await session.waitFrames(2);
  }

  // Hover valid open ground near Engineer and capture build ghost
  const ghostPt = await projectWorld(session.page, eng.x + 6, 0.2, eng.z);
  if (ghostPt && ghostPt.visible) {
    await session.page.mouse.move(ghostPt.x, ghostPt.y);
    await session.waitFrames(3);
  }
  await captureFrame(
    session,
    frames,
    'Build Ghost [B]',
    'Barracks placement preview',
    path.join(outDir, 'opening_build_ghost.png')
  );
  result.screenshots.push(path.join(outDir, 'opening_build_ghost.png'));

  const creditsBefore = (await getEntitiesInfo(session.page)).status.credits;
  let placed = false;
  const candidateOffsets = [
    [6, 0],
    [0, 6],
    [-6, 0],
    [0, -6],
    [7, 5],
    [-7, 5],
    [8, -4],
  ];

  for (const [dx, dz] of candidateOffsets) {
    const pt = await projectWorld(session.page, eng.x + dx, 0.2, eng.z + dz);
    if (!pt || !pt.visible || pt.x < 60 || pt.x > 1220 || pt.y < 90 || pt.y > 560) continue;
    await session.page.mouse.move(pt.x, pt.y);
    await session.waitFrames(2);
    await session.page.mouse.click(pt.x, pt.y, { button: 'left' });
    await session.waitFrames(2);
    // Step 40 ticks (2s) to see if Engineer moves/starts building
    await stepAndRender(session, 40, result);
    const now = await getEntitiesInfo(session.page);
    const engNow = now.ownedUnits.find((u) => u.entityId === eng.entityId);
    const moved = engNow ? Math.hypot(engNow.x - eng.x, engNow.z - eng.z) : 0;
    if (now.ownedBuildings.length > 0 || moved > 0.5) {
      placed = true;
      break;
    }
    // Re-arm B if tool cancelled
    await session.page.keyboard.press('KeyB');
    await session.waitFrames(1);
  }

  // Step another 100 ticks (5s) so Engineer arrives and starts constructing Barracks
  await stepAndRender(session, 100, result);
  const mid = await getEntitiesInfo(session.page);
  const telMid = await getPathingTelemetry(session.page);
  await captureFrame(
    session,
    frames,
    't=7.0s (building)',
    `bldgs=${mid.ownedBuildings.length} $${Math.round(mid.status.credits ?? 0)}`,
    path.join(outDir, 'opening_build_constructing.png')
  );
  result.screenshots.push(path.join(outDir, 'opening_build_constructing.png'));

  if (!placed || mid.ownedBuildings.length === 0) {
    addFinding(
      result,
      'P0',
      '@web-frontend',
      'BUILD_PLACEMENT_FAILED',
      `Real keyboard [B] + LMB click failed to start Barracks construction (ownedBuildings=${mid.ownedBuildings.length}, creditsBefore=${Math.round(creditsBefore)}, creditsNow=${Math.round(mid.status.credits ?? 0)})`
    );
  } else {
    // Verify credits deducted on arrival
    const bldg = mid.ownedBuildings[0];
    result.metrics.barracksBuilt = {
      entityId: bldg.entityId,
      buildProgress: bldg.buildProgress,
      creditsBefore: Math.round(creditsBefore),
      creditsAfter: Math.round(mid.status.credits ?? 0),
    };

    // Real mouse click-picking on the Barracks itself!
    const bPt = await projectWorld(session.page, bldg.x, 1.0, bldg.z);
    if (bPt && bPt.visible) {
      await realClickScreen(session, bPt.x, bPt.y, 'left');
      const selB = await getSelectedSummary(session.page);
      result.metrics.barracksClickPick = { screen: bPt, sel: selB };
      const pickedBId = selB?.selectedBuildingId ?? selB?.buildingId ?? 0;
      if (pickedBId !== bldg.entityId) {
        addFinding(
          result,
          'P1',
          '@web-frontend',
          'BUILDING_CLICK_PICK_FAILED',
          `Real mouse click on Barracks at (${bPt.x.toFixed(1)}, ${bPt.y.toFixed(1)}) returned selectedBuildingId=${pickedBId} (expected ${bldg.entityId})`
        );
      }
    }
  }

  auditPathingSample(telMid, 'opening_build', result);
  result.metrics.hud = await auditHudLayout(session, 'opening_build', result);

  const stripPath = path.join(outDir, 'filmstrip_opening_build.png');
  await renderFilmstrip(browser, frames, stripPath, {
    title: 'SLICE: opening_build — Click-Pick, Build Ghost [B], Construction',
    columns: 3,
  });
  result.filmstrips.push(stripPath);
}

/**
 * SLICE 3: forest_garrison_ambush
 * Infantry near forests & civilian buildings vs approaching Tanks; FoW trees, Fortify [F], Garrison/Ungarrison [U].
 */
export async function runForestGarrisonAmbush(ctx) {
  const { session, browser, outDir, result } = ctx;
  if (!(await loadScenarioChecked(session, 'forest_garrison_ambush', result))) return;

  await setPaused(session, true);
  const info0 = await getEntitiesInfo(session.page);
  // Only target un-garrisoned Infantry for field click-pick & [F] fortify tests
  const fieldInfs = info0.ownedUnits.filter(
    (u) => u.kind === UnitKind.Infantry && (u.flags & UnitFlags.Garrisoned) === 0
  );
  const unfortifiedInfs = fieldInfs.filter(
    (u) => (u.flags & (UnitFlags.Fortified | UnitFlags.Fortifying)) === 0
  );
  const c0 = centroid(fieldInfs.length > 0 ? fieldInfs : info0.ownedUnits) ?? { x: 128, z: 128 };
  await session.page.evaluate(({ x, z }) => window.__RTS__.setZoom(24, x, z), c0);
  await session.waitFrames(3);

  const frames = [];
  const t0 = await getPathingTelemetry(session.page);
  await captureFrame(
    session,
    frames,
    't=0.0s (ambush setup)',
    fmtTelemetrySubtitle(t0),
    path.join(outDir, 'forest_garrison_t0.png')
  );
  result.screenshots.push(path.join(outDir, 'forest_garrison_t0.png'));

  // Click-select an un-garrisoned, unfortified Infantry and press F to test real Fortify toggle
  const targetInf = unfortifiedInfs[0] ?? fieldInfs[0];
  if (targetInf) {
    const pt = await projectWorld(session.page, targetInf.x, 0.55, targetInf.z);
    if (pt && pt.visible) {
      await realClickScreen(session, pt.x, pt.y, 'left');
      const sel = await getSelectedSummary(session.page);
      result.metrics.infantryClickPick = { targetInf, screen: pt, sel };
      const selCount = sel?.unitCount ?? sel?.selectedCount ?? sel?.count ?? 0;
      if (selCount < 1) {
        addFinding(
          result,
          'P1',
          '@web-frontend',
          'INFANTRY_CLICK_PICK_FAILED',
          `Click on un-garrisoned Infantry #${targetInf.entityId} at (${pt.x.toFixed(1)}, ${pt.y.toFixed(1)}) selected ${selCount} units`
        );
      } else {
        const pickedId = sel?.entityIds?.[0] ?? targetInf.entityId;
        await session.page.keyboard.press('KeyF');
        await stepAndRender(session, 10, result);
        const afterF = await getEntitiesInfo(session.page);
        const infNow = afterF.ownedUnits.find((u) => u.entityId === pickedId);
        const fortifying = infNow
          ? (infNow.flags & (UnitFlags.Fortifying | UnitFlags.Fortified)) !== 0
          : false;
        result.metrics.fortifyToggle = { entityId: pickedId, fortifying };
        if (!fortifying) {
          addFinding(
            result,
            'P1',
            '@rust-sim',
            'FORTIFY_HOTKEY_NO_EFFECT',
            `Pressed [F] on selected Infantry #${pickedId} but neither Fortifying nor Fortified flag set`
          );
        }
      }
    }
  }

  for (const [ticks, label] of [
    [40, 't=2.5s'],
    [50, 't=5.0s'],
    [60, 't=8.0s'],
  ]) {
    await stepAndRender(session, ticks, result);
    const tel = await getPathingTelemetry(session.page);
    auditPathingSample(tel, `forest_garrison_ambush ${label}`, result);
    const indiv = label === 't=5.0s' ? path.join(outDir, 'forest_garrison_mid.png') : null;
    const fBuf = await captureFrame(session, frames, label, fmtTelemetrySubtitle(tel), indiv);
    if (indiv) result.screenshots.push(indiv);
    if (label === 't=2.5s' && ctx.blindDir) {
      saveScreenshot(fBuf, path.join(ctx.blindDir, 'forest_garrison_ambush_tactical.png'));
      const gt = await session.page.evaluate(() => window.__RTS__.getVisibleEntitiesSample?.(128));
      result.metrics.blindGroundTruth = {
        file: 'forest_garrison_ambush_tactical.png',
        fortifiedCount: (gt?.units ?? []).filter((u) => (u.flags & 0x0010) !== 0).length,
        garrisonedBuildings: (gt?.buildings ?? []).filter((b) => (b.garrison ?? 0) > 0),
      };
    }
  }

  result.metrics.hud = await auditHudLayout(session, 'forest_garrison_ambush', result);

  const stripPath = path.join(outDir, 'filmstrip_forest_garrison_ambush.png');
  await renderFilmstrip(browser, frames, stripPath, {
    title: 'SLICE: forest_garrison_ambush — FoW Trees, Stealth, Fortify [F], Urban Siege',
    columns: 2,
  });
  result.filmstrips.push(stripPath);
}

/**
 * SLICE 4: heli_reload_micro
 * Helicopters with low/full rockets engaging Tanks + enemy Helis near Helipads; altitude click-picking & air separation.
 */
export async function runHeliReloadMicro(ctx) {
  const { session, browser, outDir, result } = ctx;
  if (!(await loadScenarioChecked(session, 'heli_reload_micro', result))) return;

  await setPaused(session, true);
  const info0 = await getEntitiesInfo(session.page);
  const helis = info0.ownedUnits.filter((u) => u.kind === UnitKind.Helicopter);
  const c0 = centroid(helis.length > 0 ? helis : info0.ownedUnits) ?? { x: 128, z: 128 };
  await session.page.evaluate(({ x, z }) => window.__RTS__.setZoom(24, x, z), c0);
  await session.waitFrames(3);

  const frames = [];
  const t0 = await getPathingTelemetry(session.page);
  await captureFrame(
    session,
    frames,
    't=0.0s (heli micro)',
    fmtTelemetrySubtitle(t0),
    path.join(outDir, 'heli_reload_t0.png')
  );
  result.screenshots.push(path.join(outDir, 'heli_reload_t0.png'));

  // Test real click-picking on a Helicopter at its actual 3D altitude!
  if (helis.length > 0) {
    const h = helis[0];
    // Helicopter mesh hovers around y ~ 3.5..4.5
    const hPt = await projectWorld(session.page, h.x, h.y ?? 3.8, h.z);
    if (hPt && hPt.visible) {
      await realClickScreen(session, hPt.x, hPt.y, 'left');
      const sel = await getSelectedSummary(session.page);
      const selCount = sel?.unitCount ?? sel?.selectedCount ?? sel?.count ?? 0;
      result.metrics.heliClickPick = { heli: h, screen: hPt, sel };
      if (selCount < 1) {
        addFinding(
          result,
          'P1',
          '@web-frontend',
          'HELI_CLICK_PICK_FAILED',
          `Real mouse click on Helicopter 3D mesh at (${hPt.x.toFixed(1)}, ${hPt.y.toFixed(1)}) selected 0 units (altitude offset picking issue)`,
          { h, hPt, sel }
        );
      } else {
        // Test [R] Helipad reload hotkey
        await session.page.keyboard.press('KeyR');
        await session.waitFrames(2);
      }
    }
  }

  for (const [ticks, label] of [
    [40, 't=2.0s'],
    [40, 't=4.0s'],
    [60, 't=7.0s'],
  ]) {
    await stepAndRender(session, ticks, result);
    const tel = await getPathingTelemetry(session.page);
    // Strict air-layer separation check!
    auditPathingSample(tel, `heli_reload_micro ${label}`, result, {
      maxSevereAirP0: 0,
      maxSevereAirP1: 0,
      maxAirPairsP1: 1,
      maxWorstPenetrationP0: 0.65,
      maxWorstPenetrationP1: 0.35,
    });
    const indiv = label === 't=4.0s' ? path.join(outDir, 'heli_reload_mid.png') : null;
    const hBuf = await captureFrame(session, frames, label, fmtTelemetrySubtitle(tel), indiv);
    if (indiv) result.screenshots.push(indiv);
    if (label === 't=2.0s' && ctx.blindDir) {
      saveScreenshot(hBuf, path.join(ctx.blindDir, 'heli_reload_micro_tactical.png'));
      const gt = await session.page.evaluate(() => window.__RTS__.getVisibleEntitiesSample?.(128));
      result.metrics.blindGroundTruth = {
        file: 'heli_reload_micro_tactical.png',
        helicopters: (gt?.units ?? [])
          .filter((u) => u.kind === 3)
          .map((u) => ({
            entityId: u.entityId,
            team: u.team,
            rockets: u.rockets,
            lowAmmo: (u.flags & 0x0200) !== 0,
            sx: Math.round(u.sx),
            sy: Math.round(u.sy),
          })),
      };
    }
  }

  result.metrics.hud = await auditHudLayout(session, 'heli_reload_micro', result);

  const stripPath = path.join(outDir, 'filmstrip_heli_reload_micro.png');
  await renderFilmstrip(browser, frames, stripPath, {
    title: 'SLICE: heli_reload_micro — Altitude Picking, Air Separation, Helipad Reload [R]',
    columns: 2,
  });
  result.filmstrips.push(stripPath);
}

/**
 * SLICE 5: strategic_zoom_32p
 * 32-player 16v16 mid-battle; scroll-wheel zoom-to-cursor drift, Tab full-map zoom, 32p pathing/bunching.
 */
export async function runStrategicZoom32p(ctx) {
  const { session, browser, outDir, result } = ctx;
  if (!(await loadScenarioChecked(session, 'strategic_zoom_32p', result))) return;

  await setPaused(session, true);
  await session.page.evaluate(() => window.__RTS__.setZoom(30, 128, 128));
  await session.waitFrames(3);

  const frames = [];
  const t0 = await getPathingTelemetry(session.page);
  await captureFrame(
    session,
    frames,
    'Tactical (32p)',
    fmtTelemetrySubtitle(t0),
    path.join(outDir, 'strategic_32p_tactical.png')
  );
  result.screenshots.push(path.join(outDir, 'strategic_32p_tactical.png'));

  // Test real scroll-wheel zoom-to-cursor drift (zooming toward off-center cursor)
  const driftOut = await testScrollZoomCursorDrift(session, 920, 260, 420);
  const driftIn = await testScrollZoomCursorDrift(session, 420, 440, -360);
  result.metrics.zoomCursorDrift = { driftOut, driftIn };
  if (driftOut.tested && driftOut.driftTiles > 4.0) {
    addFinding(
      result,
      'P1',
      '@web-frontend',
      'ZOOM_CURSOR_DRIFT',
      `Scroll-wheel zoom-out drifted ${driftOut.driftTiles} tiles from cursor ground point (>4.0)`,
      driftOut
    );
  }
  if (driftIn.tested && driftIn.driftTiles > 4.0) {
    addFinding(
      result,
      'P1',
      '@web-frontend',
      'ZOOM_CURSOR_DRIFT',
      `Scroll-wheel zoom-in drifted ${driftIn.driftTiles} tiles from cursor ground point (>4.0)`,
      driftIn
    );
  }

  // Step 40 ticks & capture MID zoom
  await stepAndRender(session, 40, result);
  await session.page.evaluate(() => window.__RTS__.setZoom(65, 128, 128));
  await session.waitFrames(3);
  const tMid = await getPathingTelemetry(session.page);
  await captureFrame(session, frames, 'Mid Zoom (t=2s)', fmtTelemetrySubtitle(tMid));

  // Press real [Tab] to toggle Full Map Strategic Zoom!
  await session.page.keyboard.press('Tab');
  await session.waitFrames(30); // let camera smooth-zoom out
  await stepAndRender(session, 60, result);
  const tStrat = await getPathingTelemetry(session.page);
  const statusStrat = await session.page.evaluate(() => window.__RTS__.getStatus());
  result.metrics.strategicZoomMode = statusStrat.zoomMode;
  await captureFrame(
    session,
    frames,
    `Strategic [Tab] (${statusStrat.zoomMode})`,
    fmtTelemetrySubtitle(tStrat),
    path.join(outDir, 'strategic_32p_fullmap.png')
  );
  result.screenshots.push(path.join(outDir, 'strategic_32p_fullmap.png'));

  if (statusStrat.zoomMode !== 'STRATEGIC') {
    addFinding(
      result,
      'P1',
      '@web-frontend',
      'TAB_STRATEGIC_ZOOM_FAILED',
      `Pressing [Tab] did not reach STRATEGIC zoom mode (got ${statusStrat.zoomMode}, frustumHalfH=${statusStrat.frustumHalfH})`
    );
  }

  // Audit 32p pathing/bunching telemetry (scaled for large 32p unit count)
  auditPathingSample(tStrat, 'strategic_zoom_32p t=5s', result, {
    maxStuckP0: Math.max(8, Math.ceil((tStrat?.movingUnits ?? 0) * 0.12)),
    maxStuckP1: Math.max(4, Math.ceil((tStrat?.movingUnits ?? 0) * 0.05)),
    maxJitterP1: Math.max(8, Math.ceil((tStrat?.movingUnits ?? 0) * 0.08)),
    maxSevereGroundP0: 4,
    maxSevereGroundP1: 0,
    maxGroundPairsP1: 12,
    maxSevereAirP0: 2,
    maxSevereAirP1: 0,
    maxAirPairsP1: 4,
    maxWorstPenetrationP0: 0.8,
    maxWorstPenetrationP1: 0.42,
    maxIllegalTerrainP0: 0,
    maxBuildingOverlapP0: 3,
    maxBuildingOverlapP1: 0,
  });

  result.metrics.hud = await auditHudLayout(session, 'strategic_zoom_32p', result);

  const stripPath = path.join(outDir, 'filmstrip_strategic_zoom_32p.png');
  await renderFilmstrip(browser, frames, stripPath, {
    title: 'SLICE: strategic_zoom_32p — 16v16 Scale, Zoom-to-Cursor & Strategic Icons',
    columns: 3,
  });
  result.filmstrips.push(stripPath);
}

/**
 * SLICE 6: combat_ui_stress
 * Mixed unit selection, right-drag formation move, damaged buildings/repair, production queues, scrap, HUD stress.
 */
export async function runCombatUiStress(ctx) {
  const { session, browser, outDir, result } = ctx;
  if (!(await loadScenarioChecked(session, 'combat_ui_stress', result))) return;

  await setPaused(session, true);
  const info0 = await getEntitiesInfo(session.page);
  const c0 = centroid(info0.ownedUnits) ?? { x: 128, z: 128 };
  await session.page.evaluate(({ x, z }) => window.__RTS__.setZoom(24, x, z), c0);
  await session.waitFrames(3);

  const frames = [];
  await captureFrame(
    session,
    frames,
    't=0.0s (combat UI)',
    `units=${info0.ownedUnits.length} bldgs=${info0.ownedBuildings.length} scrap=${info0.status.scrapCount}`
  );

  // Real drag box-select across center viewport
  await realDragBox(session, 240, 140, 1040, 540, 'left');
  const sel = await getSelectedSummary(session.page);
  result.metrics.mixedBoxSelect = sel;

  // Capture mixed-selection HUD command card
  const hudMixed = await auditHudLayout(session, 'combat_ui_stress (mixed selection)', result);
  await captureFrame(
    session,
    frames,
    'Mixed Selection HUD',
    `selected=${sel?.unitCount ?? sel?.selectedCount ?? 0}`,
    path.join(outDir, 'combat_ui_mixed_selection.png')
  );
  result.screenshots.push(path.join(outDir, 'combat_ui_mixed_selection.png'));

  // Real right-drag formation line move!
  await realDragBox(session, 520, 320, 820, 390, 'right');
  await stepAndRender(session, 60, result);
  const telForm = await getPathingTelemetry(session.page);
  auditPathingSample(telForm, 'combat_ui_stress formation', result);
  await captureFrame(
    session,
    frames,
    't=3.0s (formation move)',
    fmtTelemetrySubtitle(telForm),
    path.join(outDir, 'combat_ui_formation.png')
  );
  result.screenshots.push(path.join(outDir, 'combat_ui_formation.png'));

  // Click an owned production building to stress the production queue command card HUD!
  const prodBldg = info0.ownedBuildings.find(
    (b) =>
      b.kind === BuildingKind.Barracks ||
      b.kind === BuildingKind.Factory ||
      b.kind === BuildingKind.Helipad
  );
  if (prodBldg) {
    await session.page.evaluate(({ x, z }) => window.__RTS__.setZoom(22, x, z), prodBldg);
    await session.waitFrames(3);
    const bPt = await projectWorld(session.page, prodBldg.x, 1.2, prodBldg.z);
    if (bPt && bPt.visible) {
      await realClickScreen(session, bPt.x, bPt.y, 'left');
    }
  }
  const hudBldg = await auditHudLayout(session, 'combat_ui_stress (building queue)', result);
  await captureFrame(session, frames, 'Building Queue HUD', `bldg=${prodBldg?.entityId ?? 'none'}`);

  result.metrics.hud = { hudMixed, hudBldg };

  const stripPath = path.join(outDir, 'filmstrip_combat_ui_stress.png');
  await renderFilmstrip(browser, frames, stripPath, {
    title: 'SLICE: combat_ui_stress — Mixed Command Card, Right-Drag Formation, Production HUD',
    columns: 2,
  });
  result.filmstrips.push(stripPath);
}

/**
 * SLICE 7: replay_32p_checkpoint
 * Forked live mid-battle `.oastate` checkpoint extracted from a real 32-player `.oareplay` / `rts-soak` game!
 */
export async function runReplay32pCheckpoint(ctx) {
  const { session, browser, outDir, result, checkpointPath } = ctx;
  if (!checkpointPath || !fs.existsSync(checkpointPath)) {
    addFinding(
      result,
      'P0',
      '@rust-ai',
      'CHECKPOINT_MISSING',
      `Missing 32p replay checkpoint file: ${checkpointPath ?? '(none provided)'}`
    );
    return;
  }

  const bytes = Array.from(fs.readFileSync(checkpointPath));
  const loadRes = await session.page.evaluate(async (arr) => {
    if (!window.__RTS__?.loadCheckpoint) return { ok: false, error: 'loadCheckpoint hook missing' };
    try {
      await window.__RTS__.loadCheckpoint(new Uint8Array(arr));
      return { ok: true };
    } catch (e) {
      return { ok: false, error: String(e) };
    }
  }, bytes);

  if (!loadRes.ok) {
    addFinding(
      result,
      'P0',
      '@web-frontend',
      'CHECKPOINT_LOAD_FAILED',
      `Failed loading .oastate checkpoint (${bytes.length} B): ${loadRes.error}`
    );
    return;
  }

  await setPaused(session, true);
  await session.waitFrames(4);
  const info0 = await getEntitiesInfo(session.page);
  result.metrics.checkpointLoaded = {
    bytes: bytes.length,
    tick: info0.status.tick,
    unitCount: info0.status.unitCount,
    buildingCount: info0.status.buildingCount,
    ownedUnits: info0.ownedUnits.length,
  };

  // Focus on action center (owned units or map center)
  const focus = centroid(info0.ownedUnits) ?? { x: 128, z: 128 };
  await session.page.evaluate(({ x, z }) => window.__RTS__.setZoom(28, x, z), focus);
  await session.waitFrames(3);

  const frames = [];
  const t0 = await getPathingTelemetry(session.page);
  await captureFrame(
    session,
    frames,
    `Checkpoint t#${info0.status.tick}`,
    fmtTelemetrySubtitle(t0),
    path.join(outDir, 'replay_32p_t0.png')
  );
  result.screenshots.push(path.join(outDir, 'replay_32p_t0.png'));

  // Fork live: issue real box-select + real right-click move order!
  await realDragBox(session, 260, 150, 1020, 540, 'left');
  await realClickScreen(session, 720, 340, 'right');

  for (const [ticks, label] of [
    [40, '+2.0s forked'],
    [60, '+5.0s forked'],
  ]) {
    await stepAndRender(session, ticks, result);
    const tel = await getPathingTelemetry(session.page);
    auditPathingSample(tel, `replay_32p_checkpoint ${label}`, result, {
      maxStuckP0: Math.max(8, Math.ceil((tel?.movingUnits ?? 0) * 0.12)),
      maxStuckP1: Math.max(4, Math.ceil((tel?.movingUnits ?? 0) * 0.05)),
      maxJitterP1: Math.max(8, Math.ceil((tel?.movingUnits ?? 0) * 0.08)),
      maxSevereGroundP0: 4,
      maxSevereGroundP1: 0,
      maxGroundPairsP1: 12,
      maxSevereAirP0: 2,
      maxSevereAirP1: 0,
      maxAirPairsP1: 4,
      maxWorstPenetrationP0: 0.8,
      maxWorstPenetrationP1: 0.42,
      maxIllegalTerrainP0: 0,
      maxBuildingOverlapP0: 3,
      maxBuildingOverlapP1: 0,
    });
    await captureFrame(session, frames, label, fmtTelemetrySubtitle(tel));
  }

  // Strategic full-map overview of the forked 32p match
  await session.page.evaluate(() => window.__RTS__.setZoom(142, 128, 128));
  await session.waitFrames(4);
  const tEnd = await getPathingTelemetry(session.page);
  await captureFrame(
    session,
    frames,
    '32p Strategic View',
    fmtTelemetrySubtitle(tEnd),
    path.join(outDir, 'replay_32p_strategic.png')
  );
  result.screenshots.push(path.join(outDir, 'replay_32p_strategic.png'));

  result.metrics.hud = await auditHudLayout(session, 'replay_32p_checkpoint', result);

  const stripPath = path.join(outDir, 'filmstrip_replay_32p_checkpoint.png');
  await renderFilmstrip(browser, frames, stripPath, {
    title: `SLICE: replay_32p_checkpoint — Forked 32p Mid-Battle (.oastate, ${bytes.length} B)`,
    columns: 2,
  });
  result.filmstrips.push(stripPath);
}

export const SLICE_REGISTRY = {
  bridge_pathing: runBridgePathing,
  opening_build: runOpeningBuild,
  forest_garrison_ambush: runForestGarrisonAmbush,
  heli_reload_micro: runHeliReloadMicro,
  strategic_zoom_32p: runStrategicZoom32p,
  combat_ui_stress: runCombatUiStress,
  replay_32p_checkpoint: runReplay32pCheckpoint,
  lobby_ai_picker: runLobbyAiPicker,
  lobby_bug_report: runLobbyBugReport,
  bug_report_dialog: runBugReportDialog,
  mp_rejoin: runMpRejoin,
  load_failure: runLoadFailure,
  console: runConsole,
  leave_match: runLeaveMatch,
  skirmish_replay: runSkirmishReplay,
  skirmish_replay_main_thread: runSkirmishReplayMainThread,
  queue_early: runQueueEarly,
  watching: runWatching,
  mode_switching: runModeSwitching,
  mode_switching_main_thread: runModeSwitchingMainThread,
};
