import fs from 'node:fs';
import path from 'node:path';
import {
  addFinding,
  auditHudLayout,
  auditPathingSample,
  getPathingTelemetry,
  realClickScreen,
  realDragBox,
  resetMotionMetrics,
  setPaused,
  stepAndRender,
} from '../lib/checks.mjs';
import { renderBurstStrip, renderFilmstrip, saveScreenshot } from '../lib/filmstrip.mjs';

function fmtV2Subtitle(t) {
  if (!t) return 'no telemetry';
  return `t#${t.tick} mov:${t.movingUnits} stk:${t.stuckMovingUnits} fp:${t.footprintTerrainViolations}/${t.footprintBuildingViolations} gOv:${t.groundOverlapPairs}(${t.severeGroundOverlapPairs}) aOv:${t.airOverlapPairs}(${t.severeAirOverlapPairs}) thr:${t.angularThrashEvents} tor:${t.avgPathTortuosity.toFixed(2)}`;
}

/**
 * Upgrade #2 — Worst-Moment Mined 32p Slices runner.
 * Reads the manifest written by `rts-soak --mine-worst DIR`, loads each mined `.oastate` checkpoint,
 * pans camera directly to the mined hotspot `(x, z)`, captures 0.15s burst strips
 * (both labeled and raw blind-critic versions) + strategic overview, and enforces
 * footprint legality + motion + overlap + HUD gates.
 */
export async function runMinedSliceEntry({
  session,
  browser,
  outDir,
  blindDir,
  entry,
  manifestDir,
  result,
}) {
  const filePath = path.isAbsolute(entry.filename ?? entry.path ?? '')
    ? entry.filename ?? entry.path
    : path.join(manifestDir, entry.filename ?? entry.file ?? entry.path);

  if (!fs.existsSync(filePath)) {
    addFinding(
      result,
      'P0',
      '@rust-ai',
      'MINED_CHECKPOINT_MISSING',
      `Mined checkpoint file missing: ${filePath}`
    );
    return null;
  }

  const bytes = Array.from(fs.readFileSync(filePath));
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
      'MINED_CHECKPOINT_LOAD_FAILED',
      `Failed loading mined checkpoint ${filePath}: ${loadRes.error}`
    );
    return null;
  }

  await setPaused(session, true);
  // Enable omniscient view when auditing a mined hotspot so all teams at the hotspot are visually clear!
  // Also keep a standard team-FoW strategic shot for comparison.
  await session.page.evaluate(() => {
    window.__RTS__?.setOmniscient?.(true);
  });
  await session.waitFrames(3);

  const hx = entry.hotspot?.x ?? entry.hotspot_x ?? 128;
  const hz = entry.hotspot?.z ?? entry.hotspot_z ?? 128;
  await session.page.evaluate(({ x, z }) => window.__RTS__.setZoom(24, x, z), { x: hx, z: hz });
  await session.waitFrames(4);

  const tag = result.sliceId;
  await resetMotionMetrics(session);
  const tel0 = await getPathingTelemetry(session.page);
  const status0 = await session.page.evaluate(() => window.__RTS__.getStatus());

  const shotT0Path = path.join(outDir, `${tag}_hotspot_t0.png`);
  const bufT0 = await session.page.screenshot({ type: 'png' });
  saveScreenshot(bufT0, shotT0Path);
  result.screenshots.push(shotT0Path);

  // Also save raw clean tactical screenshot for @blind-critic
  let blindShotPath = null;
  if (blindDir) {
    blindShotPath = path.join(blindDir, `${tag}_tactical.png`);
    saveScreenshot(bufT0, blindShotPath);
  }

  // Audit initial hotspot snapshot
  auditPathingSample(tel0, `${tag} t0`, result, {
    maxStuckP0: Math.max(10, Math.ceil((tel0?.movingUnits ?? 0) * 0.15)),
    maxStuckP1: Math.max(5, Math.ceil((tel0?.movingUnits ?? 0) * 0.08)),
    maxSevereGroundP0: 2,
    maxSevereGroundP1: 0,
    maxGroundPairsP1: 10,
    maxSevereAirP0: 1,
    maxSevereAirP1: 0,
    maxAirPairsP1: 4,
    maxFootprintTerrainP0: 0,
    maxFootprintBuildingP0: 0,
  });

  // Issue real box-select + move if any owned units are in view
  await realDragBox(session, 260, 150, 1020, 540, 'left');
  await realClickScreen(session, 720, 340, 'right');

  // Upgrade #3: Capture 6-frame 0.15s burst strip (3 ticks apart = 150ms each!)
  await resetMotionMetrics(session);
  const burstFrames = [];
  for (let f = 0; f < 6; f++) {
    if (f > 0) await stepAndRender(session, 3, result);
    const tel = await getPathingTelemetry(session.page);
    const buf = await session.page.screenshot({ type: 'png' });
    burstFrames.push({
      label: `t+${(f * 0.15).toFixed(2)}s`,
      subtitle: fmtV2Subtitle(tel),
      buffer: buf,
    });
  }

  const burstPath = path.join(outDir, `burst_${tag}.png`);
  await renderBurstStrip(browser, burstFrames, burstPath, {
    title: `BURST 0.15s: ${tag} (${entry.match_name ?? entry.matchName ?? '32p'} @ (${Math.round(hx)},${Math.round(hz)}))`,
    blind: false,
  });
  result.filmstrips.push(burstPath);

  let blindBurstPath = null;
  if (blindDir) {
    blindBurstPath = path.join(blindDir, `blind_burst_${tag}.png`);
    await renderBurstStrip(browser, burstFrames, blindBurstPath, { blind: true });
  }

  // Step another 40 ticks (+2.0s) and audit continuous motion telemetry!
  await stepAndRender(session, 40, result);
  const telAfter = await getPathingTelemetry(session.page);
  auditPathingSample(telAfter, `${tag} +2.75s motion`, result, {
    maxStuckP0: Math.max(10, Math.ceil((telAfter?.movingUnits ?? 0) * 0.15)),
    maxStuckP1: Math.max(5, Math.ceil((telAfter?.movingUnits ?? 0) * 0.08)),
    maxSevereGroundP0: 2,
    maxSevereGroundP1: 0,
    maxGroundPairsP1: 10,
    maxSevereAirP0: 1,
    maxSevereAirP1: 0,
    maxAirPairsP1: 4,
    maxFootprintTerrainP0: 0,
    maxFootprintBuildingP0: 0,
    checkMotionMetrics: true,
    maxTortuosityP0: 3.5,
    maxTortuosityP1: 2.5,
    maxThrashP0: 30,
    maxThrashP1: 14,
    maxStutterP1: Math.max(120, (telAfter?.movingUnits ?? 20) * 4),
  });

  // Strategic full-map screenshot (also saved for @blind-critic on 4-team maps!)
  await session.page.evaluate(() => window.__RTS__.setZoom(142, 128, 128));
  await session.waitFrames(4);
  const stratBuf = await session.page.screenshot({ type: 'png' });
  const stratPath = path.join(outDir, `${tag}_strategic.png`);
  saveScreenshot(stratBuf, stratPath);
  result.screenshots.push(stratPath);

  let blindStratPath = null;
  if (blindDir) {
    blindStratPath = path.join(blindDir, `${tag}_strategic.png`);
    saveScreenshot(stratBuf, blindStratPath);
  }

  const hud = await auditHudLayout(session, tag, result);
  result.metrics = {
    ...result.metrics,
    entry,
    bytes: bytes.length,
    tick0: status0.tick,
    hotspot: { x: hx, z: hz },
    tel0,
    telAfter,
    hud,
    blindAssets: { tactical: blindShotPath, burst: blindBurstPath, strategic: blindStratPath },
  };

  return {
    tag,
    entry,
    blindAssets: { tactical: blindShotPath, burst: blindBurstPath, strategic: blindStratPath },
    tel0,
    telAfter,
  };
}
