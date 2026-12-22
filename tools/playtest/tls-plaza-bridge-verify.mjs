#!/usr/bin/env node
/**
 * Bounded-timeout Playwright verification script for:
 *  1. Bug Report #1 (tick-4562) — Town Plazas & Flush White Curb Joins (Small 192x192, seed=367194)
 *  2. Bug Report #2 (tick-8968) — Tank #32 Hitting Fortified Infantry #51 on Bridge
 *  3. Engineer Repair of Friendly-Garrisoned Civilian Building (<= 2/3 HP) & Auto-Pause on Game Over
 *  4. Web UI wss:// Default & Live `rts-server serve --no-tls` + `ws://` Connect ("TLS Test Match")
 *
 * Run via:
 *   timeout 180 node tools/playtest/tls-plaza-bridge-verify.mjs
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
  BuildingKind,
  UnitKind,
  addFinding,
  checkEnvironment,
  createSliceResult,
  projectWorld,
  realClickScreen,
  stepAndRender,
} from './lib/checks.mjs';
import { saveScreenshot } from './lib/filmstrip.mjs';

// Must match DEFAULT_GAME_SERVER_HOST in web/src/net/serverUrl.ts.
const DEFAULT_SERVER_HOST = 'ochre-alert.snowfinch-hue.ts.net:8443';
const DEFAULT_WSS_URL = `wss://${DEFAULT_SERVER_HOST}`;

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/4f0b93e7-ccf6-4123-b27f-54fd8b408818/tls_plaza_bridge_verify';

const TICK_4562_PATH =
  '/tmp/rts-bugreport/ochre-alert-bugreport-tick-4562-2026-12-21T16-51-35.oabug.json';
const TICK_8968_PATH =
  '/tmp/rts-bugreport/ochre-alert-bugreport-tick-8968-2026-12-21T16-55-26.oabug.json';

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

async function startRtsServerNoTls(port) {
  const bin = findServerBinary();
  const args = ['serve', '--port', String(port), '--no-tls'];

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
    await sleep(100);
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

async function capturePng(page, filePath, res) {
  const buf = await page.screenshot({ type: 'png', timeout: 30000 });
  saveScreenshot(buf, filePath);
  res.screenshots.push(filePath);
  return filePath;
}

async function waitFrames(page, count = 4) {
  await page.evaluate(
    (n) =>
      new Promise((resolve) => {
        let i = 0;
        const step = () => {
          if (++i >= n) resolve();
          else requestAnimationFrame(step);
        };
        requestAnimationFrame(step);
      }),
    count
  );
}

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
  }
  fs.mkdirSync(outDir, { recursive: true });

  const vp = { width: 1280, height: 720 };
  const res = createSliceResult('tls_plaza_bridge_verify', vp);

  let preview = null;
  let browser = null;
  let session = null;
  let rtsServer = null;
  let exitCode = 0;

  try {
    preview = await startVitePreview();
    browser = await launchPlaytestBrowser();
    session = await createInstrumentedPage(browser, preview.url, vp);

    await checkEnvironment(session, preview.headers, res);
    const { page } = session;

    // =========================================================================
    // 1. BUG REPORT #1 (tick-4562) — TOWN PLAZAS & FLUSH WHITE CURB JOINS
    // =========================================================================
    console.log('[1/4] Verifying Small 192x192 seed=367194 town plazas & tick-4562 bug report...');
    await page.evaluate(async () => {
      await window.__RTS__.startSkirmish(367194, 2, 2, ['standard'], 192, 192);
      await window.__RTS__.setPaused(true);
      window.__RTS__.setOmniscient(true);
      // Walk starting Engineer into the west river town (79.29, 106.9) so both civilian buildings are explored & exported in FoW
      window.__RTS__.selectOwnedUnits();
      window.__RTS__.issueMoveSelected(79.29, 106.9);
    });
    for (let i = 0; i < 25; i++) {
      await page.evaluate(() => window.__RTS__.stepTicks(20));
      const arrived = await page.evaluate(() => {
        const owned = window.__RTS__.getOwnedUnits();
        const eng = owned.find((u) => u.kind === 0);
        return eng ? Math.hypot(eng.x - 79.29, eng.z - 106.9) < 12 : false;
      });
      if (arrived) break;
    }
    await page.evaluate(() => {
      window.__RTS__.setZoom(13.8, 79.29, 106.9);
    });
    await waitFrames(page, 4);

    const plazaAudit = await page.evaluate(() => {
      const mf = window.__RTS__.getMapFeatures();
      const vis = window.__RTS__.getVisibleEntitiesSample(256);
      const plazas = mf.plazas ?? [];
      // CivilianSmall = 3, CivilianLarge = 4
      const civs = (vis.buildings ?? []).filter(
        (b) => b.kind === 3 || b.kind === 4
      );
      const nearCivs = civs
        .filter((b) => Math.hypot(b.x - 79.29, b.z - 106.9) < 35)
        .map((b) => {
          // Footprints from types.rs: CivilianLarge (4) = 5x4 (halfX=2.5, halfZ=2.0), CivilianSmall (3) = 4x4 (halfX=2.0, halfZ=2.0)
          const halfX = b.kind === 4 ? 2.5 : 2.0;
          const halfZ = b.kind === 4 ? 2.0 : 2.0;
          const corners = [
            [-halfX, -halfZ],
            [halfX, -halfZ],
            [halfX, halfZ],
            [-halfX, halfZ],
          ];
          let margins = null;
          for (const p of plazas) {
            const cos = Math.cos(-p.angle_rad);
            const sin = Math.sin(-p.angle_rad);
            const centerU = (b.x - p.x) * cos - (b.z - p.z) * sin;
            const centerV = (b.x - p.x) * sin + (b.z - p.z) * cos;
            if (Math.abs(centerU) <= p.half_x && Math.abs(centerV) <= p.half_z) {
              let minU = Infinity;
              let maxU = -Infinity;
              let minV = Infinity;
              let maxV = -Infinity;
              for (const [dx, dz] of corners) {
                const wx = b.x + dx - p.x;
                const wz = b.z + dz - p.z;
                const u = wx * cos - wz * sin;
                const v = wx * sin + wz * cos;
                if (u < minU) minU = u;
                if (u > maxU) maxU = u;
                if (v < minV) minV = v;
                if (v > maxV) maxV = v;
              }
              margins = {
                uNeg: +(minU - -p.half_x).toFixed(2),
                uPos: +(p.half_x - maxU).toFixed(2),
                vNeg: +(minV - -p.half_z).toFixed(2),
                vPos: +(p.half_z - maxV).toFixed(2),
              };
              break;
            }
          }
          const strictlyInside =
            margins !== null &&
            margins.uNeg > 0.3 &&
            margins.uPos > 0.3 &&
            margins.vNeg > 0.3 &&
            margins.vPos > 0.3;
          return {
            entityId: b.entityId,
            kind: b.kind === 4 ? 'CivilianLarge' : 'CivilianSmall',
            x: +b.x.toFixed(2),
            z: +b.z.toFixed(2),
            strictlyInside,
            margins,
          };
        });
      return { plazaCount: plazas.length, nearCivs };
    });

    res.metrics.plazaAudit = plazaAudit;
    console.log('  Plaza audit:', JSON.stringify(plazaAudit));

    const nwLarge = plazaAudit.nearCivs.find((c) => c.kind === 'CivilianLarge');
    const swSmall = plazaAudit.nearCivs.find((c) => c.kind === 'CivilianSmall');
    if (!nwLarge || !nwLarge.strictlyInside) {
      addFinding(
        res,
        'P0',
        '@playtester-tls',
        'PLAZA_LARGE_OUTSIDE',
        `NW CivilianLarge not strictly inside brick plaza: ${JSON.stringify(nwLarge)}`
      );
    }
    if (!swSmall || !swSmall.strictlyInside) {
      addFinding(
        res,
        'P0',
        '@playtester-tls',
        'PLAZA_SMALL_OUTSIDE',
        `SW CivilianSmall not strictly inside brick plaza: ${JSON.stringify(swSmall)}`
      );
    }

    const shot1 = path.join(outDir, '01_plazas_and_curbs_after.png');
    await capturePng(page, shot1, res);

    // Also verify tick-4562 loads cleanly via loadBugReportJson
    if (!fs.existsSync(TICK_4562_PATH)) {
      addFinding(res, 'P0', '@playtester-tls', 'MISSING_TICK_4562', `Missing ${TICK_4562_PATH}`);
    } else {
      const raw4562 = fs.readFileSync(TICK_4562_PATH, 'utf8');
      const load4562Ok = await page.evaluate(async (raw) => {
        const ok = await window.__RTS__.loadBugReportJson(raw);
        await window.__RTS__.setPaused(true);
        window.__RTS__.setZoom(13.8, 79.29, 106.9);
        return ok;
      }, raw4562);
      await waitFrames(page, 6);
      const tick4562Status = await page.evaluate(() => window.__RTS__.getStatus());
      res.metrics.tick4562 = { loadOk: load4562Ok, tick: tick4562Status.tick };
      console.log('  tick-4562 load:', JSON.stringify(res.metrics.tick4562));
      if (!load4562Ok || tick4562Status.tick !== 4562) {
        addFinding(
          res,
          'P0',
          '@playtester-tls',
          'TICK_4562_LOAD_FAILED',
          `tick-4562 load failed: ${JSON.stringify(res.metrics.tick4562)}`
        );
      }
    }

    // =========================================================================
    // 2. BUG REPORT #2 (tick-8968) — TANK #32 HITTING INFANTRY #51 ON BRIDGE
    // =========================================================================
    console.log('[2/4] Verifying tick-8968 Tank #32 hitting fortified Infantry #51 on bridge...');
    if (!fs.existsSync(TICK_8968_PATH)) {
      addFinding(res, 'P0', '@playtester-tls', 'MISSING_TICK_8968', `Missing ${TICK_8968_PATH}`);
    } else {
      const raw8968 = fs.readFileSync(TICK_8968_PATH, 'utf8');
      const init8968 = await page.evaluate(async (raw) => {
        const ok = await window.__RTS__.loadBugReportJson(raw);
        await window.__RTS__.setPaused(true);
        window.__RTS__.setOmniscient(true);
        const vis = window.__RTS__.getVisibleEntitiesSample(512);
        const tank32 = (vis.units ?? []).find((u) => u.entityId === 32) ?? null;
        const inf51 = (vis.units ?? []).find((u) => u.entityId === 51) ?? null;
        if (tank32 && inf51) {
          window.__RTS__.setZoom(12.5, (tank32.x + inf51.x) * 0.5, (tank32.z + inf51.z) * 0.5);
        }
        return { ok, tick: window.__RTS__.getStatus().tick, tank32, inf51 };
      }, raw8968);

      if (!init8968.ok || !init8968.tank32 || !init8968.inf51) {
        addFinding(
          res,
          'P0',
          '@playtester-tls',
          'TICK_8968_INIT_FAILED',
          `Failed to load tick-8968 or find Tank #32 / Infantry #51: ${JSON.stringify(init8968)}`
        );
      } else {
        const startHp51 = init8968.inf51.hpRatio;
        let minHp51 = startHp51;
        let killedTick = -1;
        let capturedMidShot = false;
        const shot2 = path.join(outDir, '02_bridge_tank_hits_after.png');
        const hpHistory = [{ tick: init8968.tick, hpRatio: +startHp51.toFixed(3) }];

        for (let step = 0; step < 15; step++) {
          await page.evaluate(() => window.__RTS__.stepTicks(10));
          const snap = await page.evaluate(() => {
            const vis = window.__RTS__.getVisibleEntitiesSample(512);
            const tank32 = (vis.units ?? []).find((u) => u.entityId === 32) ?? null;
            const inf51 = (vis.units ?? []).find((u) => u.entityId === 51) ?? null;
            return {
              tick: window.__RTS__.getStatus().tick,
              shells: window.__RTS__.getActiveTankShellCount(),
              tank32: tank32 ? { x: +tank32.x.toFixed(2), z: +tank32.z.toFixed(2), hpRatio: +tank32.hpRatio.toFixed(3) } : null,
              inf51: inf51 ? { x: +inf51.x.toFixed(2), z: +inf51.z.toFixed(2), hpRatio: +inf51.hpRatio.toFixed(3) } : null,
            };
          });
          if (!snap.inf51) {
            minHp51 = 0;
            if (killedTick < 0) killedTick = snap.tick;
            hpHistory.push({ tick: snap.tick, hpRatio: 0, killed: true });
            if (!capturedMidShot) {
              await waitFrames(page, 3);
              await capturePng(page, shot2, res);
              capturedMidShot = true;
            }
            break;
          } else {
            if (snap.inf51.hpRatio < minHp51) minHp51 = snap.inf51.hpRatio;
            hpHistory.push({ tick: snap.tick, hpRatio: snap.inf51.hpRatio, shells: snap.shells });
            // Capture action screenshot as soon as Infantry #51 is clearly damaged
            if (!capturedMidShot && snap.inf51.hpRatio < startHp51 - 0.15) {
              await waitFrames(page, 3);
              await capturePng(page, shot2, res);
              capturedMidShot = true;
            }
          }
        }
        if (!capturedMidShot) {
          await waitFrames(page, 3);
          await capturePng(page, shot2, res);
        }

        res.metrics.tick8968 = {
          startHp51: +startHp51.toFixed(3),
          minHp51: +minHp51.toFixed(3),
          killedTick,
          hpHistory,
        };
        console.log('  tick-8968 combat:', JSON.stringify(res.metrics.tick8968));

        if (minHp51 >= startHp51 - 0.15) {
          addFinding(
            res,
            'P0',
            '@playtester-tls',
            'TANK_32_MISSED_INF_51',
            `Tank #32 failed to damage Infantry #51 over 150 ticks (startHp=${startHp51.toFixed(3)}, minHp=${minHp51.toFixed(3)})`
          );
        }
      }
    }

    // =========================================================================
    // 3A. ENGINEER REPAIR OF FRIENDLY-GARRISONED CIVILIAN BUILDING (<= 2/3 HP)
    // =========================================================================
    console.log('[3a/4] Verifying Engineer repair of friendly-garrisoned Civilian Building (<= 2/3 HP)...');
    {
      // tick-8968 already has friendly-garrisoned Civilian Building #7 at (67.5, 87.5) with hpRatio=0.211, garrison=1
      // AND friendly Engineer #9 right nearby at (65.5, 117.2)!
      const raw8968Repair = fs.readFileSync(TICK_8968_PATH, 'utf8');
      await page.evaluate(async (raw) => {
        await window.__RTS__.loadBugReportJson(raw);
        await window.__RTS__.setPaused(true);
        window.__RTS__.setOmniscient(true);
        window.__RTS__.setZoom(16, 65.5, 117.2);
      }, raw8968Repair);
      await waitFrames(page, 2);

      const engVis = await page.evaluate(() => {
        const vis = window.__RTS__.getVisibleEntitiesSample(512);
        return (vis.units ?? []).find((u) => u.entityId === 9) ?? null;
      });
      await page.evaluate(() => {
        window.__RTS__.setZoom(16, 67.5, 87.5);
      });
      await waitFrames(page, 2);
      const civInit = await page.evaluate(() => {
        const vis = window.__RTS__.getVisibleEntitiesSample(512);
        return (vis.buildings ?? []).find((b) => b.entityId === 7) ?? null;
      });

      if (!engVis || !civInit || civInit.team !== 0 || civInit.garrison < 1 || civInit.hpRatio >= 2 / 3) {
        addFinding(
          res,
          'P0',
          '@playtester-tls',
          'GARRISON_REPAIR_SETUP_FAILED',
          `Unexpected tick-8968 civ #7 / eng #9 state: eng=${JSON.stringify(engVis)}, civ=${JSON.stringify(civInit)}`
        );
      } else {
        // Select Engineer #9 (left-click) and order it to repair friendly-garrisoned Civilian Building #7 (right-click)
        await page.evaluate(() => window.__RTS__.setZoom(16, 65.5, 117.2));
        await waitFrames(page, 2);
        const engClick = await page.evaluate(() => {
          const vis = window.__RTS__.getVisibleEntitiesSample(512);
          return (vis.units ?? []).find((u) => u.entityId === 9) ?? null;
        });
        await realClickScreen(session, engClick.sx, engClick.sy, 'left');
        await waitFrames(page, 1);

        await page.evaluate(() => window.__RTS__.setZoom(16, 67.5, 87.5));
        await waitFrames(page, 2);
        const civClick = await page.evaluate(() => {
          const vis = window.__RTS__.getVisibleEntitiesSample(512);
          return (vis.buildings ?? []).find((b) => b.entityId === 7) ?? null;
        });
        await realClickScreen(session, civClick.sx, civClick.sy, 'right');
        await waitFrames(page, 1);

        const startRepairHp = civClick.hpRatio;
        let peakHp = startRepairHp;
        let climbed = false;
        let exceededCap = false;
        const capTarget = 2 / 3;
        const hpTrace = [+startRepairHp.toFixed(4)];

        for (let i = 0; i < 60; i++) {
          await page.evaluate(() => window.__RTS__.stepTicks(20));
          const cur = await page.evaluate(() => {
            const vis = window.__RTS__.getVisibleEntitiesSample(512);
            const civ = (vis.buildings ?? []).find((b) => b.entityId === 7) ?? null;
            return civ ? { hpRatio: civ.hpRatio, garrison: civ.garrison } : null;
          });
          if (!cur) break;
          if (cur.hpRatio > startRepairHp + 0.05) climbed = true;
          if (cur.hpRatio > peakHp) peakHp = cur.hpRatio;
          if (cur.hpRatio > capTarget + 0.008) exceededCap = true;
          if (i % 4 === 0 || Math.abs(cur.hpRatio - capTarget) < 0.01) {
            hpTrace.push(+cur.hpRatio.toFixed(4));
          }
          if (climbed && Math.abs(cur.hpRatio - capTarget) < 0.004) {
            // Step 40 more ticks to prove repair stops strictly at 2/3 HP!
            await page.evaluate(() => window.__RTS__.stepTicks(40));
            const settled = await page.evaluate(() => {
              const vis = window.__RTS__.getVisibleEntitiesSample(512);
              const civ = (vis.buildings ?? []).find((b) => b.entityId === 7) ?? null;
              return civ ? civ.hpRatio : null;
            });
            if (settled !== null) {
              hpTrace.push(+settled.toFixed(4));
              if (settled > peakHp) peakHp = settled;
              if (settled > capTarget + 0.008) exceededCap = true;
            }
            break;
          }
        }

        res.metrics.engineerCivRepair = {
          civId: 7,
          engId: 9,
          startRepairHp: +startRepairHp.toFixed(4),
          peakHp: +peakHp.toFixed(4),
          capTarget: +capTarget.toFixed(4),
          climbed,
          exceededCap,
          hpTrace,
        };
        console.log('  Engineer garrisoned civ repair:', JSON.stringify(res.metrics.engineerCivRepair));

        if (!climbed || exceededCap || peakHp < capTarget - 0.02) {
          addFinding(
            res,
            'P0',
            '@playtester-tls',
            'ENGINEER_CIV_REPAIR_FAILED',
            `Engineer garrisoned Civilian Building repair failed: ${JSON.stringify(res.metrics.engineerCivRepair)}`
          );
        }
      }
    }

    // =========================================================================
    // 3B. AUTO-PAUSE ON GAME OVER (DEFEAT — enemy wave destroys our 2 Helipads)
    // =========================================================================
    console.log('[3b/4] Verifying Auto-Pause on Game Over...');
    await page.evaluate(async () => {
      await window.__RTS__.loadScenario('heli_reload_micro');
      await window.__RTS__.setPaused(true);
      window.__RTS__.setOmniscient(true);
      // Fly all 6 Helicopters far NW to (10, 10) so they do not intercept Team 1's 5 Tanks + 4 Helicopters
      window.__RTS__.selectOwnedUnits();
      window.__RTS__.issueMoveSelected(10, 10);
      window.__RTS__.setZoom(18, 67, 194);
    });
    await waitFrames(page, 2);

    // Send our starting Engineer right into the approaching enemy wave at (106, 148) so it dies cleanly too
    const myEngInit = await page.evaluate(() => {
      const owned = window.__RTS__.getOwnedUnits();
      return owned.find((u) => u.kind === 0) ?? null;
    });
    if (myEngInit) {
      await page.evaluate(({ x, z }) => window.__RTS__.setZoom(14, x, z), myEngInit);
      await waitFrames(page, 2);
      const eScr = await projectWorld(page, myEngInit.x, 0.5, myEngInit.z);
      await realClickScreen(session, eScr.x, eScr.y, 'left');
      await waitFrames(page, 1);
      await page.evaluate(() => {
        window.__RTS__.issueMoveSelected(106, 148);
        window.__RTS__.setZoom(18, 67, 194);
      });
    }

    // Step in batches until our Engineer is dead and only 1 of our Helipads remains below 8% HP (1-2 shots from Defeat,
    // so even at headless software-WebGL FPS the unpaused RAF loop finishes it within ~2-4 seconds!)
    let myPadCount = 2;
    let lowestPadHp = 1.0;
    let myEngs = 1;
    for (let i = 0; i < 180; i++) {
      const stepSize = myPadCount <= 1 && lowestPadHp < 0.30 ? 5 : 20;
      await page.evaluate((n) => window.__RTS__.stepTicks(n), stepSize);
      const st = await page.evaluate(() => {
        const ownedB = window.__RTS__.getOwnedBuildings();
        const ownedU = window.__RTS__.getOwnedUnits();
        const vis = window.__RTS__.getVisibleEntitiesSample(512);
        const myPads = (vis.buildings ?? []).filter((b) => b.owner === 0 && b.kind === 2);
        const minHp = myPads.length > 0 ? Math.min(...myPads.map((p) => p.hpRatio)) : 0;
        const engCount = ownedU.filter((u) => u.kind === 0).length;
        return {
          tick: window.__RTS__.getStatus().tick,
          ownedBCount: ownedB.length,
          minHp,
          engCount,
        };
      });
      myPadCount = st.ownedBCount;
      lowestPadHp = st.minHp;
      myEngs = st.engCount;
      if (myPadCount === 0 || (myPadCount <= 1 && lowestPadHp < 0.08 && myEngs === 0)) break;
    }
    console.log('  heli_reload_micro pre-unpause:', JSON.stringify({ myPadCount, lowestPadHp, myEngs }));

    // Now UNPAUSE so the live RAF loop runs through the actual Game Over transition & triggers auto-pause!
    await page.evaluate(async () => {
      await window.__RTS__.setPaused(false);
    });

    const gameOverDeadline = Date.now() + 20000;
    let gameOverState = null;
    while (Date.now() < gameOverDeadline) {
      const st = await page.evaluate(() => {
        const overlay = document.querySelector('#victory-overlay');
        const pausedBanner = document.querySelector('#paused-banner');
        const title = document.querySelector('#victory-title')?.textContent?.trim() ?? '';
        return {
          tick: window.__RTS__.getStatus().tick,
          isPaused: window.__RTS__.isPaused(),
          isAudioPaused: window.__RTS__.isAudioPaused(),
          overlayVisible: overlay ? !overlay.classList.contains('hidden') : false,
          pausedBannerHidden: pausedBanner ? pausedBanner.classList.contains('hidden') : false,
          title,
        };
      });
      if (st.overlayVisible) {
        gameOverState = st;
        break;
      }
      await sleep(150);
    }

    if (!gameOverState) {
      addFinding(res, 'P0', '@playtester-tls', 'GAME_OVER_NOT_REACHED', `Game Over overlay did not appear within 20s (myPadCount=${myPadCount}, lowestPadHp=${lowestPadHp})`);
    } else {
      // Wait 550ms and confirm sim tick stays strictly frozen!
      const tickBeforeFreeze = gameOverState.tick;
      await sleep(550);
      const afterFreeze = await page.evaluate(() => {
        const overlay = document.querySelector('#victory-overlay');
        const pausedBanner = document.querySelector('#paused-banner');
        return {
          tick: window.__RTS__.getStatus().tick,
          isPaused: window.__RTS__.isPaused(),
          isAudioPaused: window.__RTS__.isAudioPaused(),
          overlayVisible: overlay ? !overlay.classList.contains('hidden') : false,
          pausedBannerHidden: pausedBanner ? pausedBanner.classList.contains('hidden') : false,
        };
      });

      res.metrics.gameOverAutoPause = {
        title: gameOverState.title,
        tickBeforeFreeze,
        tickAfter550ms: afterFreeze.tick,
        tickFrozen: afterFreeze.tick === tickBeforeFreeze,
        isPaused: afterFreeze.isPaused,
        isAudioPaused: afterFreeze.isAudioPaused,
        overlayVisible: afterFreeze.overlayVisible,
        pausedBannerHidden: afterFreeze.pausedBannerHidden,
      };
      console.log('  Game Over auto-pause:', JSON.stringify(res.metrics.gameOverAutoPause));

      if (
        !afterFreeze.isPaused ||
        !afterFreeze.isAudioPaused ||
        afterFreeze.tick !== tickBeforeFreeze ||
        !afterFreeze.overlayVisible ||
        !afterFreeze.pausedBannerHidden
      ) {
        addFinding(
          res,
          'P0',
          '@playtester-tls',
          'GAME_OVER_AUTO_PAUSE_FAILED',
          `Game Over auto-pause check failed: ${JSON.stringify(res.metrics.gameOverAutoPause)}`
        );
      }

      const shot3 = path.join(outDir, '03_game_over_auto_paused.png');
      await capturePng(page, shot3, res);
    }

    // =========================================================================
    // 4. WEB UI wss:// DEFAULT & LIVE `rts-server serve --no-tls` + ws:// CONNECT
    // =========================================================================
    console.log('[4/4] Verifying Web UI wss:// default & live rts-server serve --no-tls + ws:// connect...');
    // Spy on window.WebSocket to capture attempted URLs
    await page.evaluate(() => {
      window.__WS_URLS__ = [];
      const NativeWS = window.WebSocket;
      window.WebSocket = function SpyWebSocket(url, protocols) {
        window.__WS_URLS__.push(String(url));
        return protocols !== undefined ? new NativeWS(url, protocols) : new NativeWS(url);
      };
      window.WebSocket.prototype = NativeWS.prototype;
      window.WebSocket.CONNECTING = NativeWS.CONNECTING;
      window.WebSocket.OPEN = NativeWS.OPEN;
      window.WebSocket.CLOSING = NativeWS.CLOSING;
      window.WebSocket.CLOSED = NativeWS.CLOSED;
    });

    // Clear any saved server host so the default Game Server host is exercised
    await page.evaluate(() => {
      try {
        localStorage.removeItem('ochre_alert_server_host');
      } catch {}
      window.__RTS__.openLobby('host');
    });
    await sleep(600);

    const hostDefaultCheck = await page.evaluate(() => {
      const serverInput = document.querySelector('#host-server-input');
      const bodyText = document.body.innerText ?? '';
      const hasWebSocketText = /websocket/i.test(bodyText);
      const wsUrls = Array.isArray(window.__WS_URLS__) ? [...window.__WS_URLS__] : [];
      return {
        defaultValue: serverInput ? serverInput.value : null,
        hasWebSocketText,
        wsUrls,
      };
    });
    res.metrics.hostDefaultCheck = hostDefaultCheck;
    console.log('  Host default check:', JSON.stringify(hostDefaultCheck));

    if (hostDefaultCheck.defaultValue !== DEFAULT_SERVER_HOST) {
      addFinding(
        res,
        'P0',
        '@playtester-tls',
        'HOST_DEFAULT_MISMATCH',
        `Expected Game Server default '${DEFAULT_SERVER_HOST}', got '${hostDefaultCheck.defaultValue}'`
      );
    }
    if (hostDefaultCheck.hasWebSocketText) {
      addFinding(
        res,
        'P0',
        '@playtester-tls',
        'WEBSOCKET_TEXT_IN_DOM',
        'Found forbidden "WebSocket" text in DOM'
      );
    }
    if (!hostDefaultCheck.wsUrls.some((u) => u === DEFAULT_WSS_URL || u === `${DEFAULT_WSS_URL}/`)) {
      addFinding(
        res,
        'P0',
        '@playtester-tls',
        'DEFAULT_WSS_NOT_ATTEMPTED',
        `Expected default ${DEFAULT_WSS_URL} attempt, saw: ${JSON.stringify(hostDefaultCheck.wsUrls)}`
      );
    }

    // Spawn live rts-server serve --port <PORT> --no-tls
    const serverPort = await findFreePort(18420);
    rtsServer = await startRtsServerNoTls(serverPort);
    const wsOverrideUrl = `ws://127.0.0.1:${serverPort}`;

    await page.fill('#host-server-input', wsOverrideUrl);
    await page.dispatchEvent('#host-server-input', 'change');

    // Wait for auto-connect ("Connected") and Create Match button enabled
    const connDeadline = Date.now() + 12000;
    let connected = false;
    while (Date.now() < connDeadline) {
      const st = await page.evaluate(() => {
        const pill = document.querySelector('#host-conn-status')?.textContent?.trim() ?? '';
        const btn = document.querySelector('#host-create-btn');
        return { pill, disabled: btn ? btn.disabled : true };
      });
      if (/connected/i.test(st.pill) && !st.disabled) {
        connected = true;
        break;
      }
      await sleep(150);
    }

    if (!connected) {
      addFinding(
        res,
        'P0',
        '@playtester-tls',
        'WS_OVERRIDE_CONNECT_FAILED',
        `Failed to connect to ${wsOverrideUrl}. Server logs:\n${rtsServer.logs.join('')}`
      );
    } else {
      await page.fill('#host-match-name', 'TLS Test Match');
      await page.click('#host-create-btn');

      // Wait for host lobby view to appear with "TLS Test Match"
      const lobbyDeadline = Date.now() + 10000;
      let matchCreated = false;
      let lobbyTitle = '';
      while (Date.now() < lobbyDeadline) {
        const st = await page.evaluate(() => {
          const view = document.querySelector('#host-lobby-view');
          const title = document.querySelector('#host-lobby-title')?.textContent?.trim() ?? '';
          return {
            visible: view ? !view.classList.contains('hidden') : false,
            title,
          };
        });
        if (st.visible && st.title === 'TLS Test Match') {
          matchCreated = true;
          lobbyTitle = st.title;
          break;
        }
        await sleep(150);
      }

      res.metrics.wsOverrideConnect = {
        wsOverrideUrl,
        connected,
        matchCreated,
        lobbyTitle,
      };
      console.log('  ws:// override connect:', JSON.stringify(res.metrics.wsOverrideConnect));

      if (!matchCreated) {
        addFinding(
          res,
          'P0',
          '@playtester-tls',
          'CREATE_MATCH_FAILED',
          `Create Match "TLS Test Match" did not open host lobby view`
        );
      }

      const shot4 = path.join(outDir, '04_host_ws_override_connected.png');
      await capturePng(page, shot4, res);
    }

    // =========================================================================
    // RUNTIME ERROR CHECK (0 unexpected console / page / WebGL errors)
    // =========================================================================
    const webglDiag = await session.getWebGlDiagnostics();
    // Filter out ONLY the expected connection-refused message from the intentional offline wss://127.0.0.1:8080 default probe
    const unexpectedConsoleErrors = session.consoleErrors.filter(
      (msg) => !msg.includes('wss://127.0.0.1:8080')
    );
    const unexpectedPageErrors = session.pageErrors;
    const unexpectedWebglErrors = webglDiag.ok ? [] : [webglDiag];
    const unexpectedRequestFailures = session.failedRequests.filter(
      (r) => !String(r).includes('127.0.0.1:8080')
    );

    res.metrics.runtimeErrors = {
      unexpectedConsoleErrors,
      unexpectedPageErrors,
      unexpectedWebglErrors,
      unexpectedRequestFailures,
      expectedDefaultWssProbeErrors: session.consoleErrors.length - unexpectedConsoleErrors.length,
    };

    if (
      unexpectedConsoleErrors.length > 0 ||
      unexpectedPageErrors.length > 0 ||
      unexpectedWebglErrors.length > 0
    ) {
      addFinding(
        res,
        'P0',
        '@playtester-tls',
        'RUNTIME_ERRORS',
        `Unexpected runtime errors: console=${JSON.stringify(unexpectedConsoleErrors)}, page=${JSON.stringify(unexpectedPageErrors)}, webgl=${JSON.stringify(unexpectedWebglErrors)}`
      );
    }

    const reportPath = path.join(outDir, 'tls_plaza_bridge_verify.json');
    fs.writeFileSync(reportPath, JSON.stringify(res, null, 2));
    console.log('\nReport written to:', reportPath);
    console.log('Findings:', res.findings.length);
    if (res.findings.length > 0) {
      for (const f of res.findings) {
        console.error(`  [${f.severity}] ${f.code}: ${f.message}`);
      }
      exitCode = 1;
    } else {
      console.log('ALL CHECKS PASSED WITH 0 ERRORS!');
    }
  } catch (err) {
    console.error('Fatal error:', err);
    exitCode = 1;
  } finally {
    if (session) {
      try {
        await session.page.evaluate(() => {
          try {
            window.__RTS__?.disconnectMultiplayer?.();
          } catch {}
        });
      } catch {}
      try {
        await session.close();
      } catch {}
    }
    if (browser) {
      try {
        await browser.close();
      } catch {}
    }
    if (rtsServer) {
      try {
        await rtsServer.stop();
      } catch {}
    }
    if (preview) {
      try {
        await preview.stop();
      } catch {}
    }
    process.exit(exitCode);
  }
}

main();
