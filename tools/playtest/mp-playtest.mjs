#!/usr/bin/env node
import { spawn } from 'node:child_process';
import fs from 'node:fs';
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
  auditHudLayout,
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
  realClickScreen,
  realDragBox,
} from './lib/checks.mjs';
import { renderBurstStrip, saveScreenshot } from './lib/filmstrip.mjs';
import { ImpairedWsProxy } from './ws-proxy.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/v2_mp';

function findServerBinary() {
  const rel = path.join(REPO_ROOT, 'target', 'release', 'rts-server');
  if (fs.existsSync(rel)) return { cmd: rel, args: [] };
  const dbg = path.join(REPO_ROOT, 'target', 'debug', 'rts-server');
  if (fs.existsSync(dbg)) return { cmd: dbg, args: [] };
  return { cmd: 'cargo', args: ['run', '--release', '-p', 'rts-server', '--'] };
}

async function startRtsServer({ port, teams = 2, seed = 42 }) {
  const bin = findServerBinary();
  const fullArgs = [
    ...bin.args,
    '--bind',
    `127.0.0.1:${port}`,
    '--tick-hz',
    '20',
    '--max-players',
    '32',
    '--teams',
    String(teams),
    '--seed',
    String(seed),
  ];

  const logs = [];
  const proc = spawn(bin.cmd, fullArgs, {
    cwd: REPO_ROOT,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  proc.stdout.on('data', (d) => logs.push(d.toString()));
  proc.stderr.on('data', (d) => logs.push(d.toString()));

  let exited = false;
  proc.on('exit', () => {
    exited = true;
  });

  // Wait until TCP port is accepting connections
  const deadline = Date.now() + 30000;
  const net = await import('node:net');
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
    await new Promise((r) => setTimeout(r, 200));
  }

  return {
    port,
    logs,
    async stop() {
      if (!exited && proc.pid) {
        proc.kill('SIGTERM');
        await new Promise((r) => setTimeout(r, 300));
        if (!exited) proc.kill('SIGKILL');
      }
      proc.unref();
    },
  };
}

export async function runMpPlaytest({
  outDir = DEFAULT_OUT_DIR,
  blindDir = null,
  rttMs = 120,
  jitterMs = 30,
  teams = 2,
  seed = 42,
} = {}) {
  fs.mkdirSync(outDir, { recursive: true });
  if (blindDir) fs.mkdirSync(blindDir, { recursive: true });

  const srvPort = await findFreePort(9120);
  const server = await startRtsServer({ port: srvPort, teams, seed });
  const proxy = new ImpairedWsProxy({
    targetHost: '127.0.0.1',
    targetPort: srvPort,
    rttMs,
    jitterMs,
  });
  const proxyInfo = await proxy.start();
  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();

  const vp = { width: 1280, height: 720 };
  const result = createSliceResult('mp_impaired_latency_32p', vp);

  try {
    const session = await createInstrumentedPage(browser, preview.url, vp);
    try {
      await checkEnvironment(session, preview.headers, result);

      // Connect through the impaired latency/jitter WebSocket proxy!
      await session.page.evaluate((wsUrl) => {
        window.__RTS__.connectMultiplayer(wsUrl, 'Playtester', 0, false);
      }, proxyInfo.url);

      await session.page.waitForFunction(
        () => window.__RTS__.getStatus().netPhase === 'LOBBY',
        null,
        { timeout: 15000 }
      );

      // Launch 32-player match (1 human + 31 AI backfill)
      await session.page.evaluate(
        ({ seed, teams }) => {
          window.__RTS__.startMultiplayerMatch(seed, teams, true);
        },
        { seed, teams }
      );

      await session.page.waitForFunction(
        () => {
          const s = window.__RTS__.getStatus();
          return s.netPhase === 'IN_MATCH' && s.baselineCount >= 1 && s.deltaCount >= 5;
        },
        null,
        { timeout: 20000 }
      );

      // Let 32p match run ~2.5s under 120ms ± 30ms RTT so AI teammates build/move and ping settles
      await new Promise((r) => setTimeout(r, 2500));
      await session.waitFrames(3);

      const stBefore = await session.page.evaluate(() => window.__RTS__.getStatus());
      const ownedBefore = await session.page.evaluate(() => window.__RTS__.getOwnedUnits());

      // Verify FoW is active
      if (!stBefore.fowEnabled) {
        addFinding(result, 'P0', '@web-frontend', 'MP_FOW_DISABLED', 'FoW not enabled in live MP match');
      }

      // Issue REAL mouse selection + right-click move under 120ms RTT & capture immediate local feedback!
      await session.page.evaluate(() => window.__RTS__.jumpHome());
      await session.waitFrames(3);
      await realDragBox(session, 440, 220, 840, 480, 'left');
      await realClickScreen(session, 760, 320, 'right');

      // Capture 6-frame true 0.15s real-time burst strip under impaired 120ms ± 30ms latency!
      // Copy WebGL canvas into 6 offscreen 2D canvases inside RAF first (fast, ~15ms/frame)
      // and defer PNG encoding until after the burst so live server ticks advance ~3 ticks/frame!
      const rawBurst = await session.page.evaluate(async () => {
        const src = document.getElementById('viewport');
        const captures = [];
        const start = performance.now();
        for (let f = 0; f < 6; f++) {
          const target = start + f * 150;
          while (performance.now() < target) {
            await new Promise((r) => requestAnimationFrame(r));
          }
          const rec = await new Promise((resolve) =>
            requestAnimationFrame(() => {
              const c = document.createElement('canvas');
              c.width = 640;
              c.height = 360;
              const g = c.getContext('2d');
              if (g && src) {
                g.drawImage(src, 0, 0, 640, 360);
              }
              const st = window.__RTS__.getStatus();
              resolve({
                canvas: c,
                elapsedMs: Math.round(performance.now() - start),
                tick: st.tick,
                rttMs: Math.round(st.rttMs),
                deltaCount: st.deltaCount,
                unitCount: st.unitCount,
              });
            })
          );
          captures.push(rec);
        }
        return captures.map((cap) => ({
          elapsedMs: cap.elapsedMs,
          tick: cap.tick,
          rttMs: cap.rttMs,
          deltaCount: cap.deltaCount,
          unitCount: cap.unitCount,
          dataUrl: cap.canvas.toDataURL('image/png'),
        }));
      });

      const burstFrames = rawBurst.map((cap, f) => ({
        label: `MP t+${(cap.elapsedMs / 1000).toFixed(2)}s`,
        subtitle: `t#${cap.tick} rtt:${cap.rttMs}ms d:${cap.deltaCount} u:${cap.unitCount}`,
        buffer: Buffer.from(cap.dataUrl.replace(/^data:image\/png;base64,/, ''), 'base64'),
      }));

      // Verify burst tick spacing stayed sub-second (not multi-second screenshot stall!)
      const tickSpan =
        rawBurst.length >= 2 ? rawBurst[rawBurst.length - 1].tick - rawBurst[0].tick : 0;
      if (tickSpan > 45) {
        addFinding(
          result,
          'P1',
          '@web-frontend',
          'MP_BURST_SPAN_TOO_WIDE',
          `6-frame MP burst spanned ${tickSpan} ticks (expected <= 45 ticks for sub-second continuity)`
        );
      }

      const burstPath = path.join(outDir, 'burst_mp_impaired_120ms.png');
      await renderBurstStrip(browser, burstFrames, burstPath, {
        title: `MP 32p (${rttMs}ms ± ${jitterMs}ms RTT) — 0.15s Live Motion Burst (span=${tickSpan}t)`,
        blind: false,
      });
      result.filmstrips.push(burstPath);

      let blindBurstPath = null;
      if (blindDir) {
        blindBurstPath = path.join(blindDir, 'blind_burst_mp_impaired.png');
        await renderBurstStrip(browser, burstFrames, blindBurstPath, { blind: true });
      }

      const preDropStatus = await session.page.evaluate(() => window.__RTS__.getStatus());
      const preDropTick = preDropStatus.tick;
      const preDropBaselines = preDropStatus.baselineCount;
      const preDropDeltas = preDropStatus.deltaCount;

      // Abruptly sever the TCP/WS connection at the proxy mid-battle!
      const dropped = proxy.dropAllConnections();
      if (dropped < 1) {
        addFinding(
          result,
          'P1',
          '@web-frontend',
          'MP_PROXY_NO_ACTIVE_CONN',
          'Proxy had 0 active connections when attempting mid-battle drop'
        );
      }

      // Wait for automatic reconnect with reconnectToken + fresh baseline + advancing deltas!
      let reconnected = false;
      try {
        await session.page.waitForFunction(
          ({ prevBase, prevTick }) => {
            const s = window.__RTS__.getStatus();
            return (
              s.netPhase === 'IN_MATCH' &&
              s.baselineCount > prevBase &&
              s.tick > prevTick + 8 &&
              s.deltaCount > 5
            );
          },
          { prevBase: preDropBaselines, prevTick: preDropTick },
          { timeout: 15000 }
        );
        reconnected = true;
      } catch {
        reconnected = false;
      }

      await session.waitFrames(4);
      const postStatus = await session.page.evaluate(() => window.__RTS__.getStatus());

      // Check for duplicate/ghost entity IDs after reconnect!
      const dupCheck = await session.page.evaluate(() => {
        const sample = window.__RTS__.getVisibleEntitiesSample?.(512);
        const owned = window.__RTS__.getOwnedUnits?.() ?? [];
        const unitIds = new Set();
        let dupUnits = 0;
        for (const u of sample?.units ?? []) {
          if (unitIds.has(u.entityId)) dupUnits++;
          unitIds.add(u.entityId);
        }
        const ownedIds = new Set();
        let dupOwned = 0;
        for (const u of owned) {
          if (ownedIds.has(u.entityId)) dupOwned++;
          ownedIds.add(u.entityId);
        }
        const bldgIds = new Set();
        let dupBldgs = 0;
        for (const b of sample?.buildings ?? []) {
          if (bldgIds.has(b.entityId)) dupBldgs++;
          bldgIds.add(b.entityId);
        }
        return { dupUnits, dupOwned, dupBldgs, visibleUnits: unitIds.size, ownedCount: ownedIds.size };
      });

      if (!reconnected) {
        addFinding(
          result,
          'P0',
          '@web-frontend',
          'MP_RECONNECT_FAILED',
          `Automatic reconnect after proxy TCP drop failed (phase=${postStatus.netPhase}, baselines ${preDropBaselines}->${postStatus.baselineCount}, tick ${preDropTick}->${postStatus.tick})`
        );
      }
      if (dupCheck.dupUnits > 0 || dupCheck.dupOwned > 0 || dupCheck.dupBldgs > 0) {
        addFinding(
          result,
          'P0',
          '@web-frontend',
          'MP_GHOST_DUPLICATE_ENTITIES',
          `Duplicate/ghost entities detected after reconnect: ${JSON.stringify(dupCheck)}`
        );
      }

      // Capture post-reconnect tactical & strategic views
      const postTacPath = path.join(outDir, 'mp_post_reconnect_tactical.png');
      const postTacBuf = await session.page.screenshot({ type: 'png' });
      saveScreenshot(postTacBuf, postTacPath);
      result.screenshots.push(postTacPath);

      await session.page.evaluate(() => window.__RTS__.setZoom(142, 128, 128));
      await session.waitFrames(4);
      const postStratPath = path.join(outDir, 'mp_post_reconnect_strategic.png');
      saveScreenshot(await session.page.screenshot({ type: 'png' }), postStratPath);
      result.screenshots.push(postStratPath);

      const hud = await auditHudLayout(session, 'mp_impaired_latency_32p', result);
      const glEnd = await session.getWebGlDiagnostics();
      if (!glEnd.ok) {
        addFinding(result, 'P0', '@web-frontend', 'WEBGL_ERROR_MP', JSON.stringify(glEnd));
      }
      checkRuntimeErrors(session, result);

      result.metrics = {
        ...result.metrics,
        proxyConfig: { rttMs, jitterMs },
        proxyStats: proxy.stats,
        stBefore,
        ownedBeforeCount: ownedBefore.length,
        preDrop: { tick: preDropTick, baselines: preDropBaselines, deltas: preDropDeltas },
        postReconnect: {
          reconnected,
          tick: postStatus.tick,
          baselines: postStatus.baselineCount,
          deltas: postStatus.deltaCount,
          rttMs: postStatus.rttMs,
          fowEnabled: postStatus.fowEnabled,
        },
        dupCheck,
        hud,
        blindBurstPath,
      };

      await session.page.evaluate(() => window.__RTS__.disconnectMultiplayer());
    } finally {
      await session.close();
    }
  } finally {
    await browser.close();
    await preview.stop();
    await proxy.stop();
    await server.stop();
  }

  return result;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const args = process.argv.slice(2);
  let outDir = DEFAULT_OUT_DIR;
  let blindDir = null;
  for (const a of args) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
    if (a.startsWith('--blind-dir=')) blindDir = a.slice('--blind-dir='.length);
  }
  runMpPlaytest({ outDir, blindDir })
    .then((res) => {
      fs.writeFileSync(path.join(outDir, 'mp_report.json'), JSON.stringify(res, null, 2));
      console.log(
        `[MP PLAYTEST] ${res.passed ? 'PASS' : 'FAIL'} | findings=${res.findings.length} | reconnect=${res.metrics?.postReconnect?.reconnected} | rtt=${Math.round(res.metrics?.postReconnect?.rttMs ?? 0)}ms`
      );
      for (const f of res.findings) {
        console.log(`  ${f.severity} (${f.owner}) [${f.code}]: ${f.message}`);
      }
      process.exit(res.passed ? 0 : 1);
    })
    .catch((err) => {
      console.error(err);
      process.exit(2);
    });
}
