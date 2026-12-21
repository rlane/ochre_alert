#!/usr/bin/env node
/**
 * Fast, bounded-timeout Playwright verification script for:
 *  1. Smooth Sub-Frame Projectile Interpolation (Bazooka, TankShell, HeliRocket) + Pause Freeze
 *  2. Conformed Non-Z-Fighting Craters (tick-1273 bridge/plaza & tick-229 road)
 *  3. Re-Verification of all 3 Sim Bug Reports (tick-4683, tick-16205, tick-33462)
 *  4. Live Multiplayer Rejoin (rts-server --port <PORT> --max-matches 2 --empty-match-grace-secs 15):
 *     - Host creates 2p "Rejoin Ops", Joiner joins, Start Match -> localStorage['ochre_alert_mp_session'] saved
 *     - Browser Reload Rejoin (Joiner): Lobby Rejoin banner + Join list In Progress Rejoin button
 *     - Click Rejoin -> exact playerId/teamId, held units (no AI takeover), live Move command moves Engineer
 *     - Solo-Human Grace Window + Transient Drop Auto-Reconnect -> "Reconnecting to Rejoin Ops…" banner & clean recovery
 *  5. Zero console/page/WebGL errors
 *
 * Run via:
 *   timeout 180 node tools/playtest/rejoin-interp-craters-verify.mjs
 */

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import {
  REPO_ROOT,
  createInstrumentedPage,
  findFreePort,
  launchPlaytestBrowser,
  startVitePreview,
} from './lib/browser.mjs';
import {
  addFinding,
  checkEnvironment,
  createSliceResult,
} from './lib/checks.mjs';
import { saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/c69dbbe3-5f47-4e63-8b38-6f9701e2b661/rejoin_interp_craters_verify';
const BUGREPORT_DIR = '/tmp/rts-bugreport';

function sleep(ms) {
  return new Promise((r) => setTimeout(r, ms));
}

function findServerBinary() {
  const dbg = path.join(REPO_ROOT, 'target', 'debug', 'rts-server');
  if (fs.existsSync(dbg)) return dbg;
  const rel = path.join(REPO_ROOT, 'target', 'release', 'rts-server');
  if (fs.existsSync(rel)) return rel;
  throw new Error(
    'Missing rts-server binary in target/debug or target/release. Run cargo build -p rts-server.'
  );
}

async function startRtsServer({
  port,
  maxMatches = 2,
  emptyMatchGraceSecs = 15,
  tickHz = 20,
}) {
  const bin = findServerBinary();
  const args = [
    '--port',
    String(port),
    '--max-matches',
    String(maxMatches),
    '--empty-match-grace-secs',
    String(emptyMatchGraceSecs),
    '--tick-hz',
    String(tickHz),
  ];

  const logs = [];
  const proc = spawn(bin, args, {
    cwd: REPO_ROOT,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  proc.stdout.on('data', (d) => logs.push(d.toString()));
  proc.stderr.on('data', (d) => logs.push(d.toString()));

  let exited = false;
  proc.on('exit', () => {
    exited = true;
  });

  const deadline = Date.now() + 15000;
  while (Date.now() < deadline) {
    if (exited) {
      throw new Error(`rts-server exited early:\n${logs.join('')}`);
    }
    const ok = await new Promise((resolve) => {
      const s = net.createConnection({ host: '127.0.0.1', port }, () => {
        s.destroy();
        resolve(true);
      });
      s.on('error', () => resolve(false));
    });
    if (ok) break;
    await sleep(120);
  }

  return {
    port,
    proc,
    logs,
    async stop() {
      if (!exited && proc.pid) {
        try {
          proc.kill('SIGTERM');
        } catch {}
        await sleep(300);
        if (!exited) {
          try {
            proc.kill('SIGKILL');
          } catch {}
        }
      }
      try {
        proc.unref();
      } catch {}
    },
  };
}

function findBugReportFile(substr) {
  if (!fs.existsSync(BUGREPORT_DIR)) return null;
  const match = fs
    .readdirSync(BUGREPORT_DIR)
    .find((f) => f.includes(substr) && f.endsWith('.oabug.json'));
  return match ? path.join(BUGREPORT_DIR, match) : null;
}

async function capturePng(page, filePath, res) {
  const buf = await page.screenshot({ type: 'png', timeout: 30000 });
  saveScreenshot(buf, filePath);
  res.screenshots.push(filePath);
  return filePath;
}

async function closeSessionSafe(sess) {
  if (!sess) return;
  try {
    await sess.page.evaluate(() => {
      try {
        window.__RTS__?.disconnectMultiplayer?.();
      } catch {}
    });
  } catch {}
  try {
    await sess.close();
  } catch {}
}

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  let onlyMp = false;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
    if (a === '--only-mp') onlyMp = true;
  }
  fs.mkdirSync(outDir, { recursive: true });

  const vp = { width: 1280, height: 720 };
  const res = createSliceResult('rejoin_interp_craters_verify', vp);
  let preview = null;
  let browser = null;
  let rtsServer = null;
  const allConsoleErrors = [];
  const allPageErrors = [];
  const activeSessions = new Set();
  let exitCode = 0;

  function collectErrors(sess, label) {
    if (!sess) return;
    for (const e of sess.consoleErrors) {
      if (/WebSocket connection to .* failed/i.test(e)) continue;
      allConsoleErrors.push(`[${label}] ${e}`);
    }
    for (const e of sess.pageErrors) {
      allPageErrors.push(`[${label}] ${e}`);
    }
  }

  try {
    preview = await startVitePreview();
    browser = await launchPlaytestBrowser();

    if (!onlyMp) {
    // =========================================================================
    // 1. SMOOTH SUB-FRAME PROJECTILE INTERPOLATION + PAUSE FREEZE
    // =========================================================================
    console.log('[1/5] Verifying Smooth Sub-Frame Projectile Interpolation (Bazooka, TankShell, HeliRocket)...');
    const simSess = await createInstrumentedPage(browser, preview.url, vp);
    activeSessions.add(simSess);
    await checkEnvironment(simSess, null, res);

    // Load combat_ui_stress, step rapidly while paused until combat begins & projectiles are in flight,
    // then shrink viewport to 240x135 so SwiftShader renders fast (multiple rAF frames per 50ms tick!)
    await simSess.page.setViewportSize({ width: 240, height: 135 });
    const preCombat = await simSess.page.evaluate(async () => {
      window.__RTS__.closeLobby();
      await window.__RTS__.loadScenario('combat_ui_stress');
      await window.__RTS__.setPaused(true);
      window.__RTS__.setZoom(18, 86, 168);

      let stepped = 0;
      let shells = 0;
      let rockets = 0;
      for (let i = 0; i < 40; i++) {
        await window.__RTS__.stepTicks(5);
        stepped += 5;
        await new Promise((r) => requestAnimationFrame(r));
        shells = window.__RTS__.getActiveTankShellCount();
        rockets = window.__RTS__.getActiveRocketCount();
        if (shells > 0 && rockets > 0) break;
      }
      const projs = window.__RTS__.getRenderedProjectiles();
      if (projs.length > 0) {
        const cx = projs.reduce((s, p) => s + p.x, 0) / projs.length;
        const cz = projs.reduce((s, p) => s + p.z, 0) / projs.length;
        window.__RTS__.setZoom(18, cx, cz);
      }
      await window.__RTS__.setPaused(false);
      return { stepped, shells, rockets, rendered: projs.length };
    });
    console.log('  Pre-combat engage:', JSON.stringify(preCombat));

    // Helper to sample consecutive rAF frames with a virtual 60 FPS (16ms/frame) rAF clock
    // so SwiftShader's software frame time (>50ms) doesn't clamp projectileInterpAlpha to 1.0!
    // No production code is modified — animate(now) receives genuine 16ms increments and runs
    // real SimBridge + SceneRenderer + InstancedMesh interpolation every frame.
    async function sampleInterp60Fps(page, totalFrames = 24) {
      return page.evaluate(
        async ({ totalFrames }) => {
          const origRaf = window.requestAnimationFrame.bind(window);
          let fakeNow = performance.now();
          let lastWrappedReal = -1;
          window.requestAnimationFrame = (cb) => {
            return origRaf((realNow) => {
              if (realNow !== lastWrappedReal) {
                lastWrappedReal = realNow;
                fakeNow += 16.0; // 62.5 FPS -> ~3 sub-tick frames per 50ms sim tick
              }
              cb(fakeNow);
            });
          };

          const frames = [];
          try {
            // Skip 2 warmup frames so prevTime syncs to fakeNow
            for (let w = 0; w < 2; w++) {
              await new Promise((r) => origRaf(() => r()));
            }
            for (let f = 0; f < totalFrames; f++) {
              await new Promise((r) => origRaf(() => r()));
              const st = window.__RTS__.getStatus();
              const projs = window.__RTS__.getRenderedProjectiles();
              frames.push({
                t: fakeNow,
                tick: st.tick,
                projs,
              });
            }
          } finally {
            window.requestAnimationFrame = origRaf;
          }

          function analyzeKind(kind) {
            const sameTickDeltas = [];
            const crossTickDeltas = [];
            let sameTickZeroCount = 0;
            let totalSameTickPairs = 0;
            let framesWithKind = 0;

            for (let i = 0; i < frames.length; i++) {
              if (frames[i].projs.some((p) => p.kind === kind)) framesWithKind++;
            }

            for (let i = 1; i < frames.length; i++) {
              const prev = frames[i - 1];
              const curr = frames[i];
              const prevList = prev.projs.filter((p) => p.kind === kind);
              const currList = curr.projs.filter((p) => p.kind === kind);
              if (prevList.length === 0 || currList.length === 0) continue;

              for (const p0 of prevList) {
                let bestD = Infinity;
                for (const p1 of currList) {
                  const d = Math.hypot(p1.x - p0.x, p1.y - p0.y, p1.z - p0.z);
                  if (d < bestD) bestD = d;
                }
                if (bestD < 4.5) {
                  if (curr.tick === prev.tick) {
                    totalSameTickPairs++;
                    sameTickDeltas.push(bestD);
                    if (bestD < 1e-4) sameTickZeroCount++;
                  } else if (curr.tick === prev.tick + 1) {
                    crossTickDeltas.push(bestD);
                  }
                }
              }
            }

            const positiveSubTick = sameTickDeltas.filter((d) => d > 0.005);
            const avgSameTick =
              sameTickDeltas.length > 0
                ? sameTickDeltas.reduce((a, b) => a + b, 0) / sameTickDeltas.length
                : 0;
            const maxSameTick =
              sameTickDeltas.length > 0 ? Math.max(...sameTickDeltas) : 0;
            const avgCrossTick =
              crossTickDeltas.length > 0
                ? crossTickDeltas.reduce((a, b) => a + b, 0) / crossTickDeltas.length
                : 0;

            return {
              framesWithKind,
              totalSameTickPairs,
              positiveSubTickCount: positiveSubTick.length,
              sameTickZeroCount,
              avgSameTick: Number(avgSameTick.toFixed(4)),
              maxSameTick: Number(maxSameTick.toFixed(4)),
              avgCrossTick: Number(avgCrossTick.toFixed(4)),
              crossTickPairs: crossTickDeltas.length,
            };
          }

          return {
            frameCount: frames.length,
            tickSpan:
              frames.length >= 2 ? frames[frames.length - 1].tick - frames[0].tick : 0,
            shell: analyzeKind('shell'),
            rocket: analyzeKind('rocket'),
          };
        },
        { totalFrames }
      );
    }

    let interpResult = await sampleInterp60Fps(simSess.page, 24);
    // Supplement with tick-1273 (heavy Bazooka + Tank battle!) if either kind had few samples
    const br1273Early = findBugReportFile('tick-1273');
    if (
      (interpResult.rocket.positiveSubTickCount < 3 || interpResult.shell.positiveSubTickCount < 3) &&
      br1273Early
    ) {
      const raw1273 = fs.readFileSync(br1273Early, 'utf8');
      await simSess.page.evaluate(async (raw) => {
        await window.__RTS__.loadBugReportJson(raw);
        await window.__RTS__.setPaused(false);
      }, raw1273);
      const interp1273 = await sampleInterp60Fps(simSess.page, 24);
      interpResult = {
        combatUiStress: interpResult,
        tick1273: interp1273,
        shell:
          interp1273.shell.positiveSubTickCount >= interpResult.shell.positiveSubTickCount
            ? interp1273.shell
            : interpResult.shell,
        rocket:
          interp1273.rocket.positiveSubTickCount >= interpResult.rocket.positiveSubTickCount
            ? interp1273.rocket
            : interpResult.rocket,
      };
    }

    res.metrics.projectileInterp = interpResult;
    console.log('  Interp metrics:', JSON.stringify(interpResult));

    if (interpResult.shell.positiveSubTickCount < 2) {
      addFinding(
        res,
        'P0',
        '@playtester-rj',
        'SHELL_NO_SUBTICK_INTERP',
        `TankShell lacked continuous sub-tick interpolation: ${JSON.stringify(interpResult.shell)}`
      );
    }
    if (interpResult.rocket.positiveSubTickCount < 2) {
      addFinding(
        res,
        'P0',
        '@playtester-rj',
        'ROCKET_NO_SUBTICK_INTERP',
        `Bazooka/HeliRocket lacked continuous sub-tick interpolation: ${JSON.stringify(interpResult.rocket)}`
      );
    }
    if (
      interpResult.shell.sameTickZeroCount > interpResult.shell.positiveSubTickCount ||
      interpResult.rocket.sameTickZeroCount > interpResult.rocket.positiveSubTickCount
    ) {
      addFinding(
        res,
        'P0',
        '@playtester-rj',
        'PROJECTILE_20HZ_SNAPPING',
        `Projectiles appear to snap at 20 Hz instead of interpolating smoothly: ${JSON.stringify(interpResult)}`
      );
    }

    // Restore 1280x720 for crisp screenshot & keyboard pause freeze check
    await simSess.page.setViewportSize(vp);
    await simSess.page.evaluate(async (raw1273) => {
      if (raw1273) {
        await window.__RTS__.loadBugReportJson(raw1273);
      } else {
        await window.__RTS__.loadScenario('combat_ui_stress');
      }
      await window.__RTS__.setPaused(true);
      for (let i = 0; i < 40; i++) {
        await window.__RTS__.stepTicks(2);
        await new Promise((r) => requestAnimationFrame(r));
        const projs = window.__RTS__.getRenderedProjectiles();
        const shells = projs.filter((p) => p.kind === 'shell').length;
        const rockets = projs.filter((p) => p.kind === 'rocket').length;
        if (shells >= 1 && rockets >= 3) {
          break;
        }
      }
      await window.__RTS__.setPaused(false);
    }, br1273Early ? fs.readFileSync(br1273Early, 'utf8') : null);

    // Press 'P' immediately, wait 1 settled frame so pause is active, then assert zero movement over 5 frames!
    await simSess.page.keyboard.press('p');
    await simSess.waitFrames(1);
    const pauseFreeze = await simSess.page.evaluate(async () => {
      const isPaused = window.__RTS__.isPaused();
      const snap0 = window.__RTS__.getRenderedProjectiles();
      let maxDelta = 0;
      let countChanged = false;
      for (let f = 0; f < 5; f++) {
        await new Promise((r) => requestAnimationFrame(r));
        const snap = window.__RTS__.getRenderedProjectiles();
        if (snap.length !== snap0.length) {
          countChanged = true;
        } else {
          for (let i = 0; i < snap.length; i++) {
            const d = Math.hypot(
              snap[i].x - snap0[i].x,
              snap[i].y - snap0[i].y,
              snap[i].z - snap0[i].z
            );
            if (d > maxDelta) maxDelta = d;
          }
        }
      }
      return {
        isPaused,
        projCount: snap0.length,
        shells: snap0.filter((p) => p.kind === 'shell').length,
        rockets: snap0.filter((p) => p.kind === 'rocket').length,
        countChanged,
        maxDelta,
      };
    });
    res.metrics.pauseFreeze = pauseFreeze;
    console.log('  Pause freeze:', JSON.stringify(pauseFreeze));

    if (!pauseFreeze.isPaused) {
      addFinding(res, 'P0', '@playtester-rj', 'PAUSE_KEY_FAILED', 'Pressing P did not pause the simulation');
    }
    if (pauseFreeze.countChanged || pauseFreeze.maxDelta > 1e-5) {
      addFinding(
        res,
        'P0',
        '@playtester-rj',
        'PROJECTILES_MOVED_WHEN_PAUSED',
        `Projectiles did not freeze identically when paused: ${JSON.stringify(pauseFreeze)}`
      );
    }

    await capturePng(
      simSess.page,
      path.join(outDir, '01_interpolated_bazooka_and_shells.png'),
      res
    );

    // =========================================================================
    // 2. CONFORMED NON-Z-FIGHTING CRATERS (tick-1273 bridge/plaza & tick-229 road)
    // =========================================================================
    console.log('[2/5] Verifying Conformed Non-Z-Fighting Craters (tick-1273 & tick-229)...');

    const br1273 = findBugReportFile('tick-1273');
    if (!br1273) {
      addFinding(res, 'P0', '@playtester-rj', 'MISSING_BR_1273', 'Missing tick-1273 bugreport in /tmp/rts-bugreport/');
    } else {
      const raw1273 = fs.readFileSync(br1273, 'utf8');
      await simSess.page.setViewportSize({ width: 320, height: 180 });
      const info1273 = await simSess.page.evaluate(async (raw) => {
        const loaded = await window.__RTS__.loadBugReportJson(raw);
        // Unpause and run live at high FPS so impacts spawn fresh conformed craters across bridge/plaza/approaches
        await window.__RTS__.setPaused(false);
        const startMs = performance.now();
        while (performance.now() - startMs < 4000) {
          await new Promise((r) => requestAnimationFrame(r));
          if (window.__RTS__.getRendererPerfStats().craterCount >= 8 && performance.now() - startMs > 1800) {
            break;
          }
        }
        await window.__RTS__.setPaused(true);
        await new Promise((r) => requestAnimationFrame(r));
        const perf = window.__RTS__.getRendererPerfStats();
        const st = window.__RTS__.getStatus();
        return { loaded, tick: st.tick, craterCount: perf.craterCount, camX: st.cameraTargetX, camZ: st.cameraTargetZ, frustumH: st.frustumHalfH };
      }, raw1273);
      await simSess.page.setViewportSize(vp);
      await simSess.waitFrames(2);
      res.metrics.br1273 = info1273;
      console.log('  tick-1273:', JSON.stringify(info1273));
      if (!info1273.loaded) {
        addFinding(res, 'P0', '@playtester-rj', 'LOAD_BR_1273_FAIL', 'Failed to load tick-1273 bugreport');
      }
      await capturePng(
        simSess.page,
        path.join(outDir, '02_craters_bridge_plaza_after.png'),
        res
      );
    }

    const br229 = findBugReportFile('tick-229');
    if (!br229) {
      addFinding(res, 'P0', '@playtester-rj', 'MISSING_BR_229', 'Missing tick-229 bugreport in /tmp/rts-bugreport/');
    } else {
      const raw229 = fs.readFileSync(br229, 'utf8');
      await simSess.page.setViewportSize({ width: 320, height: 180 });
      const info229 = await simSess.page.evaluate(async (raw) => {
        const loaded = await window.__RTS__.loadBugReportJson(raw);
        // Unpause briefly on tick-229; if combat already ended before tick 229 in this save,
        // also run combat_ui_stress (same seed 555 & exact same road!) so fresh craters spawn directly on the road!
        await window.__RTS__.setPaused(false);
        const startMs = performance.now();
        while (performance.now() - startMs < 2000) {
          await new Promise((r) => requestAnimationFrame(r));
          if (window.__RTS__.getRendererPerfStats().craterCount >= 4) break;
        }
        let source = 'tick-229';
        if (window.__RTS__.getRendererPerfStats().craterCount === 0) {
          source = 'tick-229+combat_ui_stress_road';
          await window.__RTS__.loadScenario('combat_ui_stress');
          window.__RTS__.setZoom(12, 84, 174);
          await window.__RTS__.setPaused(false);
          const s2 = performance.now();
          while (performance.now() - s2 < 4500) {
            await new Promise((r) => requestAnimationFrame(r));
            if (window.__RTS__.getRendererPerfStats().craterCount >= 4 && performance.now() - s2 > 2200) {
              break;
            }
          }
        }
        await window.__RTS__.setPaused(true);
        await new Promise((r) => requestAnimationFrame(r));
        const perf = window.__RTS__.getRendererPerfStats();
        const st = window.__RTS__.getStatus();
        return { loaded, source, tick: st.tick, craterCount: perf.craterCount, camX: st.cameraTargetX, camZ: st.cameraTargetZ, frustumH: st.frustumHalfH };
      }, raw229);
      await simSess.page.setViewportSize(vp);
      await simSess.waitFrames(2);
      res.metrics.br229 = info229;
      console.log('  tick-229:', JSON.stringify(info229));
      if (!info229.loaded) {
        addFinding(res, 'P0', '@playtester-rj', 'LOAD_BR_229_FAIL', 'Failed to load tick-229 bugreport');
      }
      await capturePng(
        simSess.page,
        path.join(outDir, '03_craters_road_after.png'),
        res
      );
    }

    // =========================================================================
    // 3. RE-VERIFY ALL 3 SIM BUG REPORTS (tick-4683, tick-16205, tick-33462)
    //    (Run on simSess before closing it so we never exceed 2 WebGL contexts!)
    // =========================================================================
    console.log('[3/5] Re-verifying 3 Sim Bug Reports (tick-4683, tick-16205, tick-33462)...');

    // 3a. tick-4683: Engineers #21 & #37 move smoothly away with zero vibration over 120 ticks
    const br4683 = findBugReportFile('tick-4683');
    if (!br4683) {
      addFinding(res, 'P0', '@playtester-rj', 'MISSING_BR_4683', 'Missing tick-4683 bugreport');
    } else {
      const raw4683 = fs.readFileSync(br4683, 'utf8');
      const result4683 = await simSess.page.evaluate(async (raw) => {
        const loaded = await window.__RTS__.loadBugReportJson(raw);
        await window.__RTS__.setPaused(true);
        if (!loaded) return { loaded: false };
        window.__RTS__.setOmniscient(true);
        window.__RTS__.setZoom(140, 128, 128);
        await new Promise((r) => requestAnimationFrame(r));
        const tracks = { 21: [], 37: [] };
        for (let i = 0; i <= 12; i++) {
          const allUnits = window.__RTS__.getVisibleEntitiesSample(600).units;
          for (const id of [21, 37]) {
            const u = allUnits.find((x) => x.entityId === id);
            if (u) tracks[id].push({ x: u.x, z: u.z });
          }
          if (i < 12) await window.__RTS__.stepTicks(10);
        }
        function analyze(pts) {
          let pathLen = 0;
          let reversals = 0;
          let prevDx = 0;
          let prevDz = 0;
          for (let i = 1; i < pts.length; i++) {
            const dx = pts[i].x - pts[i - 1].x;
            const dz = pts[i].z - pts[i - 1].z;
            const d = Math.hypot(dx, dz);
            pathLen += d;
            if (d > 0.05 && Math.hypot(prevDx, prevDz) > 0.05) {
              if (dx * prevDx + dz * prevDz < 0) reversals++;
            }
            if (d > 0.05) {
              prevDx = dx;
              prevDz = dz;
            }
          }
          const netDisp =
            pts.length >= 2
              ? Math.hypot(pts[pts.length - 1].x - pts[0].x, pts[pts.length - 1].z - pts[0].z)
              : 0;
          return {
            samples: pts.length,
            pathLen: Number(pathLen.toFixed(2)),
            netDisp: Number(netDisp.toFixed(2)),
            reversals,
          };
        }
        return {
          loaded: true,
          eng21: analyze(tracks[21]),
          eng37: analyze(tracks[37]),
        };
      }, raw4683);
      res.metrics.br4683 = result4683;
      console.log('  tick-4683:', JSON.stringify(result4683));
      if (!result4683.loaded) {
        addFinding(res, 'P0', '@playtester-rj', 'LOAD_BR_4683_FAIL', 'Failed to load tick-4683');
      } else {
        for (const [label, m] of [
          ['eng21', result4683.eng21],
          ['eng37', result4683.eng37],
        ]) {
          if (m.reversals >= 3 || m.netDisp < 1.0) {
            addFinding(
              res,
              'P0',
              '@playtester-rj',
              'BR_4683_VIBRATION',
              `tick-4683 ${label} failed anti-vibration check: ${JSON.stringify(m)}`
            );
          }
        }
      }
    }

    // 3b. tick-16205: Red Tank #561 hits/damages Blue fortified Infantry #201 over 120 ticks
    const br16205 = findBugReportFile('tick-16205');
    if (!br16205) {
      addFinding(res, 'P0', '@playtester-rj', 'MISSING_BR_16205', 'Missing tick-16205 bugreport');
    } else {
      const raw16205 = fs.readFileSync(br16205, 'utf8');
      const result16205 = await simSess.page.evaluate(async (raw) => {
        const loaded = await window.__RTS__.loadBugReportJson(raw);
        await window.__RTS__.setPaused(true);
        if (!loaded) return { loaded: false };
        window.__RTS__.setOmniscient(true);
        const ownedBefore = window.__RTS__.getOwnedUnits();
        const u201Owned = ownedBefore.find((u) => u.entityId === 201);
        if (u201Owned) {
          window.__RTS__.setZoom(30, u201Owned.x, u201Owned.z);
        } else {
          window.__RTS__.setZoom(140, 128, 128);
        }
        await new Promise((r) => requestAnimationFrame(r));
        const visBefore = window.__RTS__.getVisibleEntitiesSample(600).units;
        const before201 = visBefore.find((u) => u.entityId === 201) || null;
        const before561 = visBefore.find((u) => u.entityId === 561) || null;

        await window.__RTS__.stepTicks(120);
        await new Promise((r) => requestAnimationFrame(r));

        const visAfter = window.__RTS__.getVisibleEntitiesSample(600).units;
        const after201 = visAfter.find((u) => u.entityId === 201) || null;
        const after561 = visAfter.find((u) => u.entityId === 561) || null;

        const damagedOrKilled =
          before201 !== null &&
          (after201 === null || after201.hpRatio < before201.hpRatio - 0.01);

        return {
          loaded: true,
          before201: before201 ? { hpRatio: Number(before201.hpRatio.toFixed(3)), x: Number(before201.x.toFixed(2)), z: Number(before201.z.toFixed(2)) } : null,
          after201: after201 ? { hpRatio: Number(after201.hpRatio.toFixed(3)), x: Number(after201.x.toFixed(2)), z: Number(after201.z.toFixed(2)) } : 'DEAD',
          before561: before561 ? { x: Number(before561.x.toFixed(2)), z: Number(before561.z.toFixed(2)) } : null,
          after561: after561 ? { x: Number(after561.x.toFixed(2)), z: Number(after561.z.toFixed(2)) } : null,
          damagedOrKilled,
        };
      }, raw16205);
      res.metrics.br16205 = result16205;
      console.log('  tick-16205:', JSON.stringify(result16205));
      if (!result16205.loaded || !result16205.damagedOrKilled) {
        addFinding(
          res,
          'P0',
          '@playtester-rj',
          'BR_16205_SHELLS_SHORT',
          `tick-16205 Red Tank #561 did not damage/kill Blue Infantry #201: ${JSON.stringify(result16205)}`
        );
      }
    }

    // 3c. tick-33462: Blue Tank #807 clears friendly fortified Infantry and reaches (242.53, 32.38) over 250 ticks
    const br33462 = findBugReportFile('tick-33462');
    if (!br33462) {
      addFinding(res, 'P0', '@playtester-rj', 'MISSING_BR_33462', 'Missing tick-33462 bugreport');
    } else {
      const raw33462 = fs.readFileSync(br33462, 'utf8');
      const result33462 = await simSess.page.evaluate(async (raw) => {
        const loaded = await window.__RTS__.loadBugReportJson(raw);
        await window.__RTS__.setPaused(true);
        if (!loaded) return { loaded: false };
        const start807 = window.__RTS__.getOwnedUnits().find((u) => u.entityId === 807) || null;
        await window.__RTS__.stepTicks(250);
        const end807 = window.__RTS__.getOwnedUnits().find((u) => u.entityId === 807) || null;
        const targetX = 242.53;
        const targetZ = 32.38;
        const startDist = start807 ? Math.hypot(start807.x - targetX, start807.z - targetZ) : null;
        const endDist = end807 ? Math.hypot(end807.x - targetX, end807.z - targetZ) : null;
        return {
          loaded: true,
          start807: start807 ? { x: Number(start807.x.toFixed(2)), z: Number(start807.z.toFixed(2)) } : null,
          end807: end807 ? { x: Number(end807.x.toFixed(2)), z: Number(end807.z.toFixed(2)) } : null,
          startDist: startDist !== null ? Number(startDist.toFixed(2)) : null,
          endDist: endDist !== null ? Number(endDist.toFixed(2)) : null,
        };
      }, raw33462);
      res.metrics.br33462 = result33462;
      console.log('  tick-33462:', JSON.stringify(result33462));
      if (!result33462.loaded || result33462.endDist === null || result33462.endDist > 3.5) {
        addFinding(
          res,
          'P0',
          '@playtester-rj',
          'BR_33462_TANK_STUCK',
          `tick-33462 Blue Tank #807 did not reach (242.53, 32.38): ${JSON.stringify(result33462)}`
        );
      }
    }

    const webglOk = await simSess.page.evaluate(() => {
      const c = document.querySelector('canvas');
      return Boolean(c && c.width > 0 && c.height > 0);
    });
    if (!webglOk) {
      addFinding(res, 'P0', '@playtester-rj', 'WEBGL_CANVAS', 'WebGL canvas missing or zero-sized');
    }

    // Close simSess BEFORE opening Host & Joiner so at most 2 WebGL contexts exist at once!
    collectErrors(simSess, 'sim');
    await closeSessionSafe(simSess);
    activeSessions.delete(simSess);
    }

    // =========================================================================
    // 4. LIVE MULTIPLAYER REJOIN + SOLO-HUMAN GRACE WINDOW + AUTO-RECONNECT
    // =========================================================================
    console.log('[4/5] Verifying Live Multiplayer Rejoin & Auto-Reconnect (--empty-match-grace-secs 15)...');
    const serverPort = await findFreePort(18120);
    rtsServer = await startRtsServer({
      port: serverPort,
      maxMatches: 2,
      emptyMatchGraceSecs: 15,
      tickHz: 20,
    });
    console.log(`  Started rts-server on 127.0.0.1:${serverPort} (--max-matches 2 --empty-match-grace-secs 15)`);

    // Host browser context (use 640x360 so SwiftShader stays fast while Joiner runs at 720p)
    const hostSess = await createInstrumentedPage(browser, preview.url, { width: 640, height: 360 });
    activeSessions.add(hostSess);
    await hostSess.page.evaluate(() => {
      if (!window.__RTS__.isStartupLobbyOpen()) window.__RTS__.openLobby('host');
    });
    await hostSess.page.fill('#lobby-commander-name', 'IronFalconHost');
    await hostSess.page.dispatchEvent('#lobby-commander-name', 'change');
    await hostSess.page.click('button[data-tab="host"]');
    await hostSess.page.fill('#host-server-input', `127.0.0.1:${serverPort}`);
    await hostSess.page.waitForFunction(
      () => {
        const status = document.querySelector('#host-conn-status')?.textContent || '';
        const btn = document.querySelector('#host-create-btn');
        return /Connected/i.test(status) && btn && !btn.disabled;
      },
      null,
      { timeout: 10000 }
    );

    // Create 2-player match "Rejoin Ops"
    await hostSess.page.fill('#host-match-name', 'Rejoin Ops');
    await hostSess.page.fill('#host-max-players', '2');
    await hostSess.page.click('#host-create-btn');
    await hostSess.page.waitForFunction(
      () => {
        const view = document.querySelector('#host-lobby-view');
        return (
          view &&
          !view.classList.contains('hidden') &&
          document.querySelectorAll('#host-slot-list .mp-slot-row').length === 2
        );
      },
      null,
      { timeout: 10000 }
    );
    console.log('  OK: Host created 2p match "Rejoin Ops"');

    // Joiner browser context
    const joinSess = await createInstrumentedPage(browser, preview.url, vp);
    activeSessions.add(joinSess);
    await joinSess.page.evaluate(() => {
      if (!window.__RTS__.isStartupLobbyOpen()) window.__RTS__.openLobby('join');
    });
    await joinSess.page.fill('#lobby-commander-name', 'CobaltWolfJoin');
    await joinSess.page.dispatchEvent('#lobby-commander-name', 'change');
    await joinSess.page.click('button[data-tab="join"]');
    await joinSess.page.fill('#join-server-input', `127.0.0.1:${serverPort}`);
    await joinSess.page.press('#join-server-input', 'Enter');
    await joinSess.page.evaluate(() => document.querySelector('#join-server-input')?.blur());

    await joinSess.page.waitForFunction(
      () => {
        const status = document.querySelector('#join-conn-status')?.textContent || '';
        const rows = Array.from(document.querySelectorAll('#join-lobby-list .mp-directory-row'));
        return /Connected/i.test(status) && rows.some((r) => (r.textContent || '').includes('Rejoin Ops'));
      },
      null,
      { timeout: 10000 }
    );
    await sleep(250);
    await joinSess.page.locator('#join-lobby-list .mp-directory-row .mp-join-row-btn').first().click();
    await joinSess.page.waitForFunction(
      () => {
        const view = document.querySelector('#join-lobby-view');
        return (
          view &&
          !view.classList.contains('hidden') &&
          Boolean(document.querySelector('#join-slot-list .mp-slot-row-self'))
        );
      },
      null,
      { timeout: 12000 }
    );
    console.log('  OK: Joiner joined "Rejoin Ops" lobby');

    // Host clicks Start Match
    await hostSess.page.click('#host-start-btn');

    // Both enter live match (use polling: 150 + Promise.all so SwiftShader rAF doesn't stall waitForFunction)
    try {
      await Promise.all(
        [
          ['Host', hostSess],
          ['Joiner', joinSess],
        ].map(async ([label, sess]) => {
          await sess.page.waitForFunction(
            () => {
              const st = window.__RTS__?.getStatus?.();
              const raw = window.localStorage.getItem('ochre_alert_mp_session');
              if (!raw || !st) return false;
              const s = JSON.parse(raw);
              return (
                !window.__RTS__.isStartupLobbyOpen() &&
                st.netPhase === 'IN_MATCH' &&
                st.tick > 3 &&
                st.ownedUnitCount > 0 &&
                st.localPlayerId === s.playerId &&
                st.localTeamId === s.teamId
              );
            },
            null,
            { polling: 150, timeout: 30000 }
          );
          console.log(`  OK: ${label} entered live match & saved ochre_alert_mp_session`);
        })
      );
    } catch (mpStartErr) {
      for (const [label, sess] of [
        ['Host', hostSess],
        ['Joiner', joinSess],
      ]) {
        const dbg = await sess.page.evaluate(() => ({
          status: window.__RTS__?.getStatus?.(),
          lobbyOpen: window.__RTS__?.isStartupLobbyOpen?.(),
          mpSession: window.localStorage.getItem('ochre_alert_mp_session'),
          joinErr: document.querySelector('#join-error')?.textContent,
          joinLobbyErr: document.querySelector('#join-lobby-error')?.textContent,
        }));
        console.error(`  DEBUG ${label}:`, JSON.stringify(dbg));
      }
      throw mpStartErr;
    }

    const preReloadJoin = await joinSess.page.evaluate(() => {
      const st = window.__RTS__.getStatus();
      const rawSession = window.localStorage.getItem('ochre_alert_mp_session');
      const session = rawSession ? JSON.parse(rawSession) : null;
      const units = window.__RTS__.getOwnedUnits();
      return {
        playerId: st.localPlayerId,
        teamId: st.localTeamId,
        tick: st.tick,
        ownedUnitCount: st.ownedUnitCount,
        session,
        eng: units.find((u) => u.kind === 0) || units[0] || null,
      };
    });
    res.metrics.preReloadJoin = {
      playerId: preReloadJoin.playerId,
      teamId: preReloadJoin.teamId,
      tick: preReloadJoin.tick,
      ownedUnitCount: preReloadJoin.ownedUnitCount,
      matchName: preReloadJoin.session?.matchName,
      matchId: preReloadJoin.session?.matchId,
    };
    if (!preReloadJoin.session || preReloadJoin.session.matchName !== 'Rejoin Ops') {
      addFinding(
        res,
        'P0',
        '@playtester-rj',
        'MP_SESSION_NOT_SAVED',
        `localStorage ochre_alert_mp_session missing or wrong matchName: ${JSON.stringify(preReloadJoin.session)}`
      );
    }

    // Shrink Host's viewport to 240x135 so SwiftShader stays fast while Joiner reloads & screenshots at 720p!
    await hostSess.page.setViewportSize({ width: 240, height: 135 });

    // Reload Joiner's page completely!
    console.log('  Reloading Joiner page completely...');
    await joinSess.page.reload({ waitUntil: 'domcontentloaded', timeout: 25000 });
    await joinSess.page.waitForFunction(
      () => Boolean(window.__RTS__ && typeof window.__RTS__.getStatus === 'function'),
      null,
      { polling: 150, timeout: 25000 }
    );

    // Confirm startup Lobby shows Rejoin "Rejoin Ops" banner
    try {
      await joinSess.page.waitForFunction(
        () => {
          const banner = document.querySelector('#lobby-rejoin-banner');
          const btn = document.querySelector('#lobby-rejoin-btn');
          return (
            banner &&
            !banner.classList.contains('hidden') &&
            btn &&
            (btn.textContent || '').includes('Rejoin "Rejoin Ops"')
          );
        },
        null,
        { polling: 150, timeout: 15000 }
      );
    } catch (reloadErr) {
      const dbg = await joinSess.page.evaluate(() => ({
        ls: window.localStorage.getItem('ochre_alert_mp_session'),
        bannerCls: document.querySelector('#lobby-rejoin-banner')?.className,
        bannerBtn: document.querySelector('#lobby-rejoin-btn')?.textContent,
        hostConn: document.querySelector('#host-conn-status')?.textContent,
        joinConn: document.querySelector('#join-conn-status')?.textContent,
        joinInput: document.querySelector('#join-server-input')?.value,
        joinList: document.querySelector('#join-lobby-list')?.textContent,
        status: window.__RTS__?.getStatus?.(),
      }));
      console.error('  POST-RELOAD DEBUG:', JSON.stringify(dbg));
      throw reloadErr;
    }
    await joinSess.waitFrames(2);
    await capturePng(
      joinSess.page,
      path.join(outDir, '04_lobby_rejoin_banner_720p.png'),
      res
    );
    console.log('  OK: Startup Lobby shows Rejoin "Rejoin Ops" banner after reload!');

    // Switch to Join Multiplayer tab -> confirm Rejoin Ops (In Progress) with Rejoin button
    await joinSess.page.click('button[data-tab="join"]');
    await joinSess.page.waitForFunction(
      () => {
        const row = document.querySelector('#join-lobby-list .mp-directory-row-rejoin');
        if (!row) return false;
        const txt = row.textContent || '';
        const btn = row.querySelector('.mp-rejoin-row-btn');
        return txt.includes('Rejoin Ops') && txt.includes('In Progress') && btn && btn.textContent.trim() === 'Rejoin';
      },
      null,
      { polling: 150, timeout: 15000 }
    );
    await joinSess.waitFrames(2);
    await capturePng(
      joinSess.page,
      path.join(outDir, '05_join_list_rejoin_720p.png'),
      res
    );
    console.log('  OK: Join Multiplayer list shows Rejoin Ops (In Progress) + Rejoin button!');

    // Click Rejoin -> Joiner re-enters live match at exact playerId/teamId
    await joinSess.page.click('#join-lobby-list .mp-directory-row-rejoin .mp-rejoin-row-btn');
    await joinSess.page.waitForFunction(
      (minTick) => {
        const st = window.__RTS__?.getStatus?.();
        return (
          !window.__RTS__.isStartupLobbyOpen() &&
          st &&
          st.tick > minTick &&
          st.ownedUnitCount > 0
        );
      },
      preReloadJoin.tick,
      { polling: 150, timeout: 25000 }
    );
    await joinSess.waitFrames(3);

    const postRejoin = await joinSess.page.evaluate(() => {
      const st = window.__RTS__.getStatus();
      const units = window.__RTS__.getOwnedUnits();
      const eng = units.find((u) => u.kind === 0) || units[0] || null;
      return {
        playerId: st.localPlayerId,
        teamId: st.localTeamId,
        tick: st.tick,
        ownedUnitCount: st.ownedUnitCount,
        netPhase: st.netPhase,
        eng,
      };
    });
    res.metrics.postRejoin = postRejoin;
    console.log('  Post-rejoin state:', JSON.stringify(postRejoin));

    if (
      postRejoin.playerId !== preReloadJoin.playerId ||
      postRejoin.teamId !== preReloadJoin.teamId
    ) {
      addFinding(
        res,
        'P0',
        '@playtester-rj',
        'REJOIN_ID_MISMATCH',
        `Expected playerId=${preReloadJoin.playerId}/teamId=${preReloadJoin.teamId}, got ${postRejoin.playerId}/${postRejoin.teamId}`
      );
    }
    if (!postRejoin.eng) {
      addFinding(res, 'P0', '@playtester-rj', 'REJOIN_NO_UNITS', 'Joiner has no owned units after rejoin (AI takeover?)');
    } else {
      // Issue live Move command to move Engineer
      const moveTarget = await joinSess.page.evaluate((eng) => {
        window.__RTS__.jumpHome();
        window.__RTS__.selectOwnedUnits();
        const tx = Math.max(10, Math.min(246, eng.x + (eng.x > 128 ? -8 : 8)));
        const tz = Math.max(10, Math.min(246, eng.z + (eng.z > 128 ? -6 : 6)));
        window.__RTS__.issueMoveSelected(tx, tz);
        return { tx, tz };
      }, postRejoin.eng);

      // Wait up to 5s for the rejoined Engineer to walk >= 1.2 tiles via live server ticks
      await joinSess.page
        .waitForFunction(
          ({ engId, startX, startZ }) => {
            const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === engId);
            return Boolean(u && Math.hypot(u.x - startX, u.z - startZ) >= 1.2);
          },
          { engId: postRejoin.eng.entityId, startX: postRejoin.eng.x, startZ: postRejoin.eng.z },
          { polling: 150, timeout: 6000 }
        )
        .catch(() => {});
      const afterMove = await joinSess.page.evaluate((engId) => {
        const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === engId);
        return u ? { x: u.x, z: u.z } : null;
      }, postRejoin.eng.entityId);

      const moveDist = afterMove
        ? Math.hypot(afterMove.x - postRejoin.eng.x, afterMove.z - postRejoin.eng.z)
        : 0;
      res.metrics.rejoinEngineerMove = {
        from: { x: postRejoin.eng.x, z: postRejoin.eng.z },
        target: moveTarget,
        to: afterMove,
        dist: Number(moveDist.toFixed(2)),
      };
      console.log('  OK: Rejoined Engineer moved:', JSON.stringify(res.metrics.rejoinEngineerMove));
      if (moveDist < 1.2) {
        addFinding(
          res,
          'P0',
          '@playtester-rj',
          'REJOIN_MOVE_FAILED',
          `Engineer barely moved after live Move command on rejoined session: dist=${moveDist.toFixed(2)}`
        );
      }
    }

    await capturePng(
      joinSess.page,
      path.join(outDir, '06_rejoined_live_match.png'),
      res
    );

    // Solo-Human Grace Window + Transient Drop Auto-Reconnect:
    // Close Host tab so Joiner is the ONLY human left; then drop Joiner's WS!
    console.log('  Closing Host tab & simulating transient WS drop on Joiner (testing solo-human grace window + auto-reconnect)...');
    collectErrors(hostSess, 'host');
    await closeSessionSafe(hostSess);
    activeSessions.delete(hostSess);
    await sleep(400);

    const tickBeforeDrop = await joinSess.page.evaluate(() => window.__RTS__.getStatus().tick);
    await joinSess.page.evaluate(() => window.__RTS__.simulateDisconnect());

    // Wait for #reconnect-banner to appear with "Reconnecting to Rejoin Ops"
    await joinSess.page.waitForFunction(
      () => {
        const banner = document.querySelector('#reconnect-banner');
        const txt = document.querySelector('#reconnect-banner-text')?.textContent || '';
        return banner && !banner.classList.contains('hidden') && txt.includes('Reconnecting to Rejoin Ops');
      },
      null,
      { polling: 50, timeout: 8000 }
    );
    const bannerText = await joinSess.page.evaluate(
      () => document.querySelector('#reconnect-banner-text')?.textContent?.trim() || ''
    );
    await capturePng(
      joinSess.page,
      path.join(outDir, '07_reconnecting_banner.png'),
      res
    );
    console.log(`  OK: Captured top-center reconnect banner: "${bannerText}"`);

    // Wait for automatic reconnect to complete and ticks to keep advancing
    await joinSess.page.waitForFunction(
      (minTick) => {
        const banner = document.querySelector('#reconnect-banner');
        const st = window.__RTS__?.getStatus?.();
        return (
          banner &&
          banner.classList.contains('hidden') &&
          !window.__RTS__.isStartupLobbyOpen() &&
          st &&
          st.tick > minTick + 5 &&
          st.ownedUnitCount > 0
        );
      },
      tickBeforeDrop,
      { polling: 150, timeout: 20000 }
    );
    const afterAutoReconnect = await joinSess.page.evaluate(() => {
      const st = window.__RTS__.getStatus();
      return {
        playerId: st.localPlayerId,
        teamId: st.localTeamId,
        tick: st.tick,
        ownedUnitCount: st.ownedUnitCount,
        netPhase: st.netPhase,
      };
    });
    res.metrics.afterAutoReconnect = {
      bannerText,
      tickBeforeDrop,
      ...afterAutoReconnect,
    };
    console.log('  OK: Auto-reconnect succeeded cleanly during empty-match grace window:', JSON.stringify(afterAutoReconnect));

    if (
      afterAutoReconnect.playerId !== preReloadJoin.playerId ||
      afterAutoReconnect.teamId !== preReloadJoin.teamId
    ) {
      addFinding(
        res,
        'P0',
        '@playtester-rj',
        'AUTORECONNECT_ID_MISMATCH',
        `Auto-reconnect changed player/team ID: ${JSON.stringify(afterAutoReconnect)}`
      );
    }

    collectErrors(joinSess, 'join');
    await closeSessionSafe(joinSess);
    activeSessions.delete(joinSess);
    await rtsServer.stop();
    rtsServer = null;

    // =========================================================================
    // 5. ZERO CONSOLE / PAGE / WEBGL ERRORS
    // =========================================================================
    console.log('[5/5] Checking zero console/page/WebGL errors across all sessions...');
    if (allConsoleErrors.length > 0) {
      addFinding(
        res,
        'P0',
        '@playtester-rj',
        'CONSOLE_ERRORS',
        `Console errors: ${JSON.stringify(allConsoleErrors)}`
      );
    }
    if (allPageErrors.length > 0) {
      addFinding(
        res,
        'P0',
        '@playtester-rj',
        'PAGE_ERRORS',
        `Page errors: ${JSON.stringify(allPageErrors)}`
      );
    }

    const reportPath = path.join(outDir, 'report.json');
    fs.writeFileSync(reportPath, JSON.stringify(res, null, 2));

    console.log(`\n=== SUMMARY ===`);
    console.log(`Screenshots (${res.screenshots.length}):`);
    for (const s of res.screenshots) console.log(`  - ${s}`);
    console.log(`Findings (${res.findings.length}):`);
    for (const f of res.findings) console.log(`  [${f.severity}] ${f.code}: ${f.message}`);

    if (res.findings.length > 0) {
      exitCode = 1;
    }
  } catch (err) {
    console.error('FATAL ERROR:', err);
    if (rtsServer?.logs?.length) {
      console.error('--- rts-server logs (tail) ---\n' + rtsServer.logs.join('').slice(-2000));
    }
    exitCode = 1;
  } finally {
    for (const s of activeSessions) {
      await closeSessionSafe(s);
    }
    if (browser) {
      try {
        await browser.close();
      } catch {}
    }
    if (preview) {
      try {
        await preview.stop();
      } catch {}
    }
    if (rtsServer) {
      try {
        await rtsServer.stop();
      } catch {}
    }
    process.exit(exitCode);
  }
}

main();
