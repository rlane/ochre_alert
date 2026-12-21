#!/usr/bin/env node
/**
 * Wave-10 Playwright Verification Script:
 *  1. Map Size Selector & Defaults (Skirmish 1v1->Small, 4v4->Medium; Host MP 2->Small, 12->Large, 24->Huge;
 *     zero overflow at 1280x720; Small 192x192 -> 2 Oil Derricks, Large 320x320 -> 6 Oil Derricks)
 *  2. Smooth Zoom Cross-Fade & Forests Visible in Strategic Zoom (h=36, h=66, h=115 on same battlefield)
 *  3. Subtle Heavy-Suppression Indicator (UnitFlags.Suppressed 0x10000 in live combat)
 *  4. Lower Muffled Gunshot Audio (close-up vs zoomed-out with WebAudio unlocked, 0 errors)
 *  5. Live Multiplayer Tab-Switch Interpolation (visibilitychange hidden -> 1.2s -> visible) +
 *     Host Lobby & Join Directory/Lobby Map Size Display
 *  6. Zero console/page/WebGL errors
 *
 * Run via:
 *   timeout 180 node tools/playtest/wave10-verify.mjs
 */

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import zlib from 'node:zlib';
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
  '/home/rlane/.gemini/antigravity-cli/brain/6329a83e-6858-4a58-8512-2915e214c01b/wave10_verify';

const UNIT_FLAG_SUPPRESSED = 0x10000;
const BUILDING_KIND_OIL_DERRICK = 5;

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

async function checkLobbyFitsViewport(page, label) {
  return page.evaluate((lbl) => {
    const card = document.querySelector('.lobby-modal-card, .lobby-card, #lobby-modal .modal-card');
    if (!card) {
      // Fallback: find the visible child inside #lobby-overlay or #startup-lobby
      const overlay = document.querySelector('#startup-lobby, #lobby-overlay, .lobby-overlay');
      const rect = overlay ? overlay.getBoundingClientRect() : null;
      return {
        label: lbl,
        found: Boolean(rect),
        fitsVertically: rect ? rect.top >= -1 && rect.bottom <= window.innerHeight + 1 : false,
        fitsHorizontally: rect ? rect.left >= -1 && rect.right <= window.innerWidth + 1 : false,
        scrollOverflowY: overlay ? overlay.scrollHeight - overlay.clientHeight : 0,
      };
    }
    const r = card.getBoundingClientRect();
    return {
      label: lbl,
      found: true,
      top: Math.round(r.top),
      bottom: Math.round(r.bottom),
      left: Math.round(r.left),
      right: Math.round(r.right),
      viewportW: window.innerWidth,
      viewportH: window.innerHeight,
      fitsVertically: r.top >= -1 && r.bottom <= window.innerHeight + 1,
      fitsHorizontally: r.left >= -1 && r.right <= window.innerWidth + 1,
      scrollOverflowY: Math.max(0, card.scrollHeight - card.clientHeight),
    };
  }, label);
}

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
  }
  fs.mkdirSync(outDir, { recursive: true });

  const vp = { width: 1280, height: 720 };
  const res = createSliceResult('wave10_verify', vp);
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

    // =========================================================================
    // 1. MAP SIZE SELECTOR & DEFAULTS (OFFLINE SKIRMISH + SMALL & LARGE LAUNCH)
    // =========================================================================
    console.log('[1/5] Verifying Offline Skirmish Map Size Selector, Defaults & Oil Derricks...');
    const simSess = await createInstrumentedPage(browser, preview.url, vp);
    activeSessions.add(simSess);
    await checkEnvironment(simSess, null, res);

    // Ensure startup lobby is open on Skirmish tab
    await simSess.page.evaluate(() => {
      if (!window.__RTS__.isStartupLobbyOpen()) window.__RTS__.openLobby('skirmish');
    });
    await simSess.page.click('button[data-tab="skirmish"]');
    await simSess.waitFrames(2);

    const sk1v1Default = await simSess.page.evaluate(() => {
      const preset = document.querySelector('#sk-preset');
      const mapSize = document.querySelector('#sk-map-size');
      const selectedText = mapSize?.options?.[mapSize.selectedIndex]?.textContent?.trim() || '';
      return {
        preset: preset?.value || '',
        mapSize: mapSize?.value || '',
        selectedText,
      };
    });
    const sk1v1Layout = await checkLobbyFitsViewport(simSess.page, 'skirmish_1v1');

    // Switch to 4v4 and verify auto-default to Medium (256x256)
    await simSess.page.selectOption('#sk-preset', '4v4');
    await simSess.waitFrames(2);
    const sk4v4Default = await simSess.page.evaluate(() => {
      const preset = document.querySelector('#sk-preset');
      const mapSize = document.querySelector('#sk-map-size');
      const selectedText = mapSize?.options?.[mapSize.selectedIndex]?.textContent?.trim() || '';
      return {
        preset: preset?.value || '',
        mapSize: mapSize?.value || '',
        selectedText,
      };
    });
    const sk4v4Layout = await checkLobbyFitsViewport(simSess.page, 'skirmish_4v4');

    // Capture 01_skirmish_map_size_720p.png (showing 4v4 + Medium 256x256 cleanly fitting in 720p)
    await capturePng(
      simSess.page,
      path.join(outDir, '01_skirmish_map_size_720p.png'),
      res
    );

    res.metrics.skirmishDefaults = {
      sk1v1Default,
      sk1v1Layout,
      sk4v4Default,
      sk4v4Layout,
    };
    console.log('  Skirmish defaults:', JSON.stringify({ sk1v1Default, sk4v4Default, sk1v1Layout, sk4v4Layout }));

    if (sk1v1Default.preset !== '1v1' || sk1v1Default.mapSize !== 'small') {
      addFinding(res, 'P0', '@playtester-next', 'SKIRMISH_1V1_DEFAULT_WRONG', `Expected 1v1->small, got ${JSON.stringify(sk1v1Default)}`);
    }
    if (sk4v4Default.preset !== '4v4' || sk4v4Default.mapSize !== 'medium') {
      addFinding(res, 'P0', '@playtester-next', 'SKIRMISH_4V4_DEFAULT_WRONG', `Expected 4v4->medium, got ${JSON.stringify(sk4v4Default)}`);
    }
    if (!sk1v1Layout.fitsVertically || !sk1v1Layout.fitsHorizontally || !sk4v4Layout.fitsVertically || !sk4v4Layout.fitsHorizontally) {
      addFinding(res, 'P1', '@playtester-next', 'SKIRMISH_LOBBY_OVERFLOW_720P', `Skirmish lobby overflow at 720p: ${JSON.stringify({ sk1v1Layout, sk4v4Layout })}`);
    }

    // Helper to inspect authoritative map dimensions & Oil Derrick count directly from live WASM checkpoint
    async function inspectSkirmishMap(page, seed, players, teams, mapW, mapH) {
      const { mapWidth, mapHeight, checkpointBytes } = await page.evaluate(
        async ({ seed, players, teams, mapW, mapH }) => {
          await window.__RTS__.startSkirmish(seed, players, teams, undefined, mapW, mapH);
          await window.__RTS__.setPaused(true);
          await window.__RTS__.stepTicks(1);
          await new Promise((r) => requestAnimationFrame(r));
          const st = window.__RTS__.getStatus();
          const bytes = await window.__RTS__.saveCheckpoint();
          return {
            mapWidth: st.mapWidth,
            mapHeight: st.mapHeight,
            checkpointBytes: bytes,
          };
        },
        { seed, players, teams, mapW, mapH }
      );
      if (!checkpointBytes || checkpointBytes.length <= 12) {
        return { mapWidth, mapHeight, oilDerrickCount: -1, totalBuildings: 0 };
      }
      const buf = Buffer.from(checkpointBytes);
      const codec = buf.readUInt16LE(6);
      const payload = buf.subarray(12);
      const rawJson =
        codec === 0
          ? payload.toString('utf8')
          : zlib.inflateRawSync(payload).toString('utf8');
      const cp = JSON.parse(rawJson);
      const kinds = Array.isArray(cp?.buildings?.kind) ? cp.buildings.kind : [];
      const oilDerrickCount = kinds.filter((k) => k === BUILDING_KIND_OIL_DERRICK).length;
      return {
        mapWidth,
        mapHeight,
        oilDerrickCount,
        totalBuildings: kinds.length,
      };
    }

    // Launch Small (192x192) skirmish -> verify mapWidth===192, mapHeight===192, 2 Oil Derricks
    const smallInfo = await inspectSkirmishMap(simSess.page, 1337, 2, 2, 192, 192);
    console.log('  Small (192x192) skirmish:', JSON.stringify(smallInfo));
    res.metrics.smallSkirmish = smallInfo;
    if (smallInfo.mapWidth !== 192 || smallInfo.mapHeight !== 192 || smallInfo.oilDerrickCount !== 2) {
      addFinding(res, 'P0', '@playtester-next', 'SMALL_MAP_VERIFY_FAIL', `Expected 192x192 & 2 Oil Derricks, got ${JSON.stringify(smallInfo)}`);
    }

    // Launch Large (320x320) skirmish -> verify mapWidth===320, mapHeight===320, 6 Oil Derricks
    const largeInfo = await inspectSkirmishMap(simSess.page, 1337, 8, 2, 320, 320);
    console.log('  Large (320x320) skirmish:', JSON.stringify(largeInfo));
    res.metrics.largeSkirmish = largeInfo;
    if (largeInfo.mapWidth !== 320 || largeInfo.mapHeight !== 320 || largeInfo.oilDerrickCount !== 6) {
      addFinding(res, 'P0', '@playtester-next', 'LARGE_MAP_VERIFY_FAIL', `Expected 320x320 & 6 Oil Derricks, got ${JSON.stringify(largeInfo)}`);
    }

    // =========================================================================
    // 2. SMOOTH ZOOM CROSS-FADE & FORESTS VISIBLE IN STRATEGIC ZOOM
    // =========================================================================
    console.log('[2/5] Capturing Zoom Cross-Fade (h=36, h=66, h=115) & Forests in Strategic Zoom...');
    const zoomCenter = await simSess.page.evaluate(async () => {
      await window.__RTS__.loadScenario('combat_ui_stress');
      await window.__RTS__.setPaused(true);
      window.__RTS__.setOmniscient(true);
      await window.__RTS__.stepTicks(25);
      // Center on the rich combat + buildings + surrounding forests area
      const cx = 104;
      const cz = 156;
      window.__RTS__.setZoom(36, cx, cz);
      await new Promise((r) => requestAnimationFrame(r));
      await new Promise((r) => requestAnimationFrame(r));
      return { cx, cz, st36: window.__RTS__.getStatus() };
    });
    await capturePng(simSess.page, path.join(outDir, '03_zoom_tactical_h36.png'), res);

    const st66 = await simSess.page.evaluate(async ({ cx, cz }) => {
      window.__RTS__.setZoom(66, cx, cz);
      await new Promise((r) => requestAnimationFrame(r));
      await new Promise((r) => requestAnimationFrame(r));
      return window.__RTS__.getStatus();
    }, zoomCenter);
    await capturePng(simSess.page, path.join(outDir, '04_zoom_midfade_h66.png'), res);

    const st115 = await simSess.page.evaluate(async ({ cx, cz }) => {
      window.__RTS__.setZoom(115, cx, cz);
      await new Promise((r) => requestAnimationFrame(r));
      await new Promise((r) => requestAnimationFrame(r));
      return window.__RTS__.getStatus();
    }, zoomCenter);
    await capturePng(simSess.page, path.join(outDir, '05_zoom_strategic_forests_h115.png'), res);

    res.metrics.zoomCrossFade = {
      h36: { frustumHalfH: zoomCenter.st36.frustumHalfH, zoomMode: zoomCenter.st36.zoomMode },
      h66: { frustumHalfH: st66.frustumHalfH, zoomMode: st66.zoomMode },
      h115: { frustumHalfH: st115.frustumHalfH, zoomMode: st115.zoomMode },
    };
    console.log('  Zoom modes:', JSON.stringify(res.metrics.zoomCrossFade));

    // =========================================================================
    // 3. SUBTLE HEAVY-SUPPRESSION INDICATOR (UnitFlags.Suppressed 0x10000)
    // =========================================================================
    console.log('[3/5] Verifying Heavy-Suppression Indicator (UnitFlags.Suppressed 0x10000) in combat...');
    const supInfo = await simSess.page.evaluate(async (SUP_FLAG) => {
      await window.__RTS__.loadScenario('combat_ui_stress');
      await window.__RTS__.setPaused(true);
      window.__RTS__.setOmniscient(true);
      window.__RTS__.setZoom(90, 100, 165);

      let found = [];
      let stepped = 0;
      for (let i = 0; i < 60; i++) {
        await window.__RTS__.stepTicks(3);
        stepped += 3;
        await new Promise((r) => requestAnimationFrame(r));
        const units = window.__RTS__.getVisibleEntitiesSample(600).units;
        const sup = units.filter((u) => (u.flags & SUP_FLAG) !== 0);
        if (sup.length >= 2 || (sup.length >= 1 && stepped >= 30)) {
          found = sup;
          break;
        }
      }

      if (found.length > 0) {
        // Focus closely on the first suppressed unit cluster so the subtle orange-red double-chevron badge is crisp
        const focus = found[0];
        window.__RTS__.setZoom(13, focus.x, focus.z);
        await new Promise((r) => requestAnimationFrame(r));
        await new Promise((r) => requestAnimationFrame(r));
      }

      return {
        stepped,
        suppressedCount: found.length,
        sample: found.slice(0, 6).map((u) => ({
          entityId: u.entityId,
          kind: u.kind,
          team: u.team,
          hpRatio: Number(u.hpRatio.toFixed(2)),
          x: Number(u.x.toFixed(1)),
          z: Number(u.z.toFixed(1)),
        })),
      };
    }, UNIT_FLAG_SUPPRESSED);
    res.metrics.suppression = supInfo;
    console.log('  Suppression check:', JSON.stringify(supInfo));

    if (supInfo.suppressedCount < 1) {
      addFinding(
        res,
        'P0',
        '@playtester-next',
        'SUPPRESSION_NOT_TRIGGERED',
        `UnitFlags.Suppressed (0x10000) did not trigger during combat_ui_stress: ${JSON.stringify(supInfo)}`
      );
    }
    await capturePng(simSess.page, path.join(outDir, '06_suppression_badge_combat.png'), res);

    // =========================================================================
    // 4. LOWER MUFFLED GUNSHOT AUDIO (CLOSE-UP VS ZOOMED-OUT, WEBAUDIO UNLOCKED)
    // =========================================================================
    console.log('[4/5] Exercising Rifle Gunshot Audio (close-up vs zoomed-out, WebAudio unlocked)...');
    // User gesture click to unlock WebAudio
    await simSess.page.mouse.click(640, 360);
    await simSess.page.setViewportSize({ width: 320, height: 180 });
    const audioCheck = await simSess.page.evaluate(async () => {
      window.__RTS__.setMuted(false);
      await window.__RTS__.loadScenario('combat_ui_stress');
      window.__RTS__.setZoom(14, 86, 168);
      await window.__RTS__.setPaused(false);
      let closeTracers = 0;
      const t0 = performance.now();
      while (performance.now() - t0 < 900) {
        await new Promise((r) => requestAnimationFrame(r));
        closeTracers = Math.max(closeTracers, window.__RTS__.getActiveFlyingTracerCount());
      }
      const closeAudioPaused = window.__RTS__.isAudioPaused();

      window.__RTS__.setZoom(115, 86, 168);
      let farTracers = 0;
      const t1 = performance.now();
      while (performance.now() - t1 < 900) {
        await new Promise((r) => requestAnimationFrame(r));
        farTracers = Math.max(farTracers, window.__RTS__.getActiveFlyingTracerCount());
      }
      const farAudioPaused = window.__RTS__.isAudioPaused();
      await window.__RTS__.setPaused(true);
      return {
        muted: window.__RTS__.isMuted(),
        closeAudioPaused,
        farAudioPaused,
        closeTracers,
        farTracers,
      };
    });
    res.metrics.audioCheck = audioCheck;
    console.log('  Audio check:', JSON.stringify(audioCheck));
    if (audioCheck.muted || audioCheck.closeAudioPaused || audioCheck.farAudioPaused) {
      addFinding(res, 'P1', '@playtester-next', 'AUDIO_STATE_UNEXPECTED', `Unexpected audio state: ${JSON.stringify(audioCheck)}`);
    }

    // Close simSess before opening Host + Joiner so at most 2 WebGL contexts exist at once
    collectErrors(simSess, 'sim');
    await closeSessionSafe(simSess);
    activeSessions.delete(simSess);

    // =========================================================================
    // 5. HOST MP MAP SIZE DEFAULTS + JOIN DIRECTORY/LOBBY + TAB-SWITCH INTERP
    // =========================================================================
    console.log('[5/5] Verifying Host/Join Map Size UI & Multiplayer Tab-Switch Interpolation...');
    const serverPort = await findFreePort(18240);
    rtsServer = await startRtsServer({
      port: serverPort,
      maxMatches: 2,
      emptyMatchGraceSecs: 15,
      tickHz: 20,
    });
    console.log(`  Started rts-server on 127.0.0.1:${serverPort}`);

    const hostSess = await createInstrumentedPage(browser, preview.url, vp);
    activeSessions.add(hostSess);
    await hostSess.page.evaluate(() => {
      if (!window.__RTS__.isStartupLobbyOpen()) window.__RTS__.openLobby('host');
    });
    await hostSess.page.fill('#lobby-commander-name', 'Wave10Host');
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

    // Test Host Create Match auto-defaults: 2 -> small, 12 -> large, 24 -> huge
    const hostDefaults = {};
    for (const n of [2, 12, 24]) {
      await hostSess.page.fill('#host-max-players', String(n));
      await hostSess.page.dispatchEvent('#host-max-players', 'input');
      await hostSess.page.dispatchEvent('#host-max-players', 'change');
      await sleep(50);
      hostDefaults[`p${n}`] = await hostSess.page.evaluate(() => {
        const sel = document.querySelector('#host-map-size');
        return {
          value: sel?.value || '',
          text: sel?.options?.[sel.selectedIndex]?.textContent?.trim() || '',
        };
      });
    }
    // Set back to 2 players -> should auto-default back to small
    await hostSess.page.fill('#host-max-players', '2');
    await hostSess.page.dispatchEvent('#host-max-players', 'input');
    await hostSess.page.dispatchEvent('#host-max-players', 'change');
    await sleep(50);
    hostDefaults.p2Return = await hostSess.page.evaluate(() => document.querySelector('#host-map-size')?.value || '');

    const hostCreateLayout = await checkLobbyFitsViewport(hostSess.page, 'host_create');
    console.log('  Host map size defaults:', JSON.stringify({ hostDefaults, hostCreateLayout }));
    res.metrics.hostDefaults = { hostDefaults, hostCreateLayout };

    if (hostDefaults.p2?.value !== 'small') {
      addFinding(res, 'P0', '@playtester-next', 'HOST_2P_DEFAULT_WRONG', `Expected 2p->small, got ${JSON.stringify(hostDefaults.p2)}`);
    }
    if (hostDefaults.p12?.value !== 'large') {
      addFinding(res, 'P0', '@playtester-next', 'HOST_12P_DEFAULT_WRONG', `Expected 12p->large, got ${JSON.stringify(hostDefaults.p12)}`);
    }
    if (hostDefaults.p24?.value !== 'huge') {
      addFinding(res, 'P0', '@playtester-next', 'HOST_24P_DEFAULT_WRONG', `Expected 24p->huge, got ${JSON.stringify(hostDefaults.p24)}`);
    }
    if (!hostCreateLayout.fitsVertically || !hostCreateLayout.fitsHorizontally) {
      addFinding(res, 'P1', '@playtester-next', 'HOST_CREATE_OVERFLOW_720P', `Host Create Match overflow at 720p: ${JSON.stringify(hostCreateLayout)}`);
    }

    // Create 2p match "Wave10 Ops" (Small 192x192)
    await hostSess.page.fill('#host-match-name', 'Wave10 Ops');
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
    await hostSess.waitFrames(2);

    const hostLobbyState = await hostSess.page.evaluate(() => {
      const sel = document.querySelector('#host-lobby-map-size');
      return {
        mapSizeVal: sel?.value || '',
        mapSizeText: sel?.options?.[sel.selectedIndex]?.textContent?.trim() || '',
      };
    });
    const hostLobbyLayout = await checkLobbyFitsViewport(hostSess.page, 'host_lobby');
    await capturePng(hostSess.page, path.join(outDir, '02_host_lobby_map_size_720p.png'), res);
    res.metrics.hostLobbyState = { hostLobbyState, hostLobbyLayout };
    console.log('  Host Match Lobby:', JSON.stringify({ hostLobbyState, hostLobbyLayout }));
    if (hostLobbyState.mapSizeVal !== 'small') {
      addFinding(res, 'P0', '@playtester-next', 'HOST_LOBBY_MAP_SIZE_WRONG', `Expected host lobby map size 'small', got ${JSON.stringify(hostLobbyState)}`);
    }
    if (!hostLobbyLayout.fitsVertically || !hostLobbyLayout.fitsHorizontally) {
      addFinding(res, 'P1', '@playtester-next', 'HOST_LOBBY_OVERFLOW_720P', `Host Match Lobby overflow at 720p: ${JSON.stringify(hostLobbyLayout)}`);
    }

    // Shrink Host viewport so SwiftShader stays snappy while Joiner runs at 720p
    await hostSess.page.setViewportSize({ width: 320, height: 180 });

    // Joiner checks directory & lobby Map Size display
    const joinSess = await createInstrumentedPage(browser, preview.url, vp);
    activeSessions.add(joinSess);
    await joinSess.page.evaluate(() => {
      if (!window.__RTS__.isStartupLobbyOpen()) window.__RTS__.openLobby('join');
    });
    await joinSess.page.fill('#lobby-commander-name', 'Wave10Join');
    await joinSess.page.dispatchEvent('#lobby-commander-name', 'change');
    await joinSess.page.click('button[data-tab="join"]');
    await joinSess.page.fill('#join-server-input', `127.0.0.1:${serverPort}`);
    await joinSess.page.press('#join-server-input', 'Enter');
    await joinSess.page.evaluate(() => document.querySelector('#join-server-input')?.blur());

    await joinSess.page.waitForFunction(
      () => {
        const status = document.querySelector('#join-conn-status')?.textContent || '';
        const rows = Array.from(document.querySelectorAll('#join-lobby-list .mp-directory-row'));
        return /Connected/i.test(status) && rows.some((r) => (r.textContent || '').includes('Wave10 Ops'));
      },
      null,
      { timeout: 10000 }
    );
    const joinDirText = await joinSess.page.evaluate(() => {
      const row = Array.from(document.querySelectorAll('#join-lobby-list .mp-directory-row')).find((r) =>
        (r.textContent || '').includes('Wave10 Ops')
      );
      return row?.textContent?.replace(/\s+/g, ' ').trim() || '';
    });
    console.log('  Join Directory row:', joinDirText);
    if (!/Small|192/i.test(joinDirText)) {
      addFinding(res, 'P0', '@playtester-next', 'JOIN_DIR_MISSING_MAP_SIZE', `Join directory row missing Map Size badge: "${joinDirText}"`);
    }

    await sleep(200);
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
    const joinLobbyMeta = await joinSess.page.evaluate(
      () => document.querySelector('#join-lobby-meta')?.textContent?.replace(/\s+/g, ' ').trim() || ''
    );
    console.log('  Join Lobby meta:', joinLobbyMeta);
    res.metrics.joinMapSizeDisplay = { joinDirText, joinLobbyMeta };
    if (!/Small|192/i.test(joinLobbyMeta)) {
      addFinding(res, 'P0', '@playtester-next', 'JOIN_LOBBY_MISSING_MAP_SIZE', `Join lobby meta missing Map Size chip: "${joinLobbyMeta}"`);
    }

    // Start Match -> verify both enter live match on 192x192 map
    await hostSess.page.click('#host-start-btn');
    await Promise.all(
      [
        ['Host', hostSess],
        ['Joiner', joinSess],
      ].map(async ([label, sess]) => {
        await sess.page.waitForFunction(
          () => {
            const st = window.__RTS__?.getStatus?.();
            return (
              !window.__RTS__.isStartupLobbyOpen() &&
              st &&
              st.netPhase === 'IN_MATCH' &&
              st.tick > 3 &&
              st.ownedUnitCount > 0
            );
          },
          null,
          { polling: 150, timeout: 30000 }
        );
        console.log(`  OK: ${label} entered live MP match`);
      })
    );

    const mpStartStatus = await joinSess.page.evaluate(() => window.__RTS__.getStatus());
    if (mpStartStatus.mapWidth !== 192 || mpStartStatus.mapHeight !== 192) {
      addFinding(res, 'P0', '@playtester-next', 'MP_SMALL_MAP_DIMS_WRONG', `Expected 192x192 in live MP match, got ${mpStartStatus.mapWidth}x${mpStartStatus.mapHeight}`);
    }

    // Simulate tab-switch visibilitychange: hidden -> wait ~1.2s -> visible -> verify smooth post-return interpolation
    const beforeTabSwitch = await joinSess.page.evaluate(() => {
      const st = window.__RTS__.getStatus();
      const eng = window.__RTS__.getOwnedUnits()[0] || null;
      return { tick: st.tick, ownedUnitCount: st.ownedUnitCount, eng };
    });

    await joinSess.page.evaluate(() => {
      Object.defineProperty(document, 'visibilityState', {
        configurable: true,
        get: () => 'hidden',
      });
      Object.defineProperty(document, 'hidden', {
        configurable: true,
        get: () => true,
      });
      document.dispatchEvent(new Event('visibilitychange'));
    });

    await sleep(1250);

    await joinSess.page.evaluate(() => {
      Object.defineProperty(document, 'visibilityState', {
        configurable: true,
        get: () => 'visible',
      });
      Object.defineProperty(document, 'hidden', {
        configurable: true,
        get: () => false,
      });
      document.dispatchEvent(new Event('visibilitychange'));
    });

    // Issue a live Move command after returning from tab switch and verify smooth tick progression & unit movement
    const postTabMove = await joinSess.page.evaluate(async () => {
      window.__RTS__.jumpHome();
      window.__RTS__.selectOwnedUnits();
      const units = window.__RTS__.getOwnedUnits();
      const eng = units[0];
      if (!eng) return { ok: false, reason: 'no owned units' };
      const st0 = window.__RTS__.getStatus();
      const tx = Math.max(10, Math.min(st0.mapWidth - 10, eng.x + (eng.x > st0.mapWidth / 2 ? -8 : 8)));
      const tz = Math.max(10, Math.min(st0.mapHeight - 10, eng.z + (eng.z > st0.mapHeight / 2 ? -6 : 6)));
      window.__RTS__.issueMoveSelected(tx, tz);
      return { ok: true, engId: eng.entityId, startX: eng.x, startZ: eng.z, tickAtReturn: st0.tick };
    });

    if (postTabMove.ok) {
      await joinSess.page
        .waitForFunction(
          ({ engId, startX, startZ }) => {
            const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === engId);
            return Boolean(u && Math.hypot(u.x - startX, u.z - startZ) >= 1.2);
          },
          postTabMove,
          { polling: 150, timeout: 6000 }
        )
        .catch(() => {});
    }

    const afterTabSwitch = await joinSess.page.evaluate((engId) => {
      const st = window.__RTS__.getStatus();
      const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === engId);
      return {
        tick: st.tick,
        netPhase: st.netPhase,
        ownedUnitCount: st.ownedUnitCount,
        engPos: u ? { x: Number(u.x.toFixed(2)), z: Number(u.z.toFixed(2)) } : null,
      };
    }, postTabMove.engId ?? -1);

    const movedDist =
      postTabMove.ok && afterTabSwitch.engPos
        ? Number(Math.hypot(afterTabSwitch.engPos.x - postTabMove.startX, afterTabSwitch.engPos.z - postTabMove.startZ).toFixed(2))
        : 0;
    res.metrics.tabSwitchInterp = {
      beforeTick: beforeTabSwitch.tick,
      tickAtReturn: postTabMove.tickAtReturn,
      afterTick: afterTabSwitch.tick,
      netPhase: afterTabSwitch.netPhase,
      movedDist,
    };
    console.log('  Tab-switch interpolation check:', JSON.stringify(res.metrics.tabSwitchInterp));
    if (
      afterTabSwitch.netPhase !== 'IN_MATCH' ||
      afterTabSwitch.tick <= beforeTabSwitch.tick + 10 ||
      movedDist < 1.2
    ) {
      addFinding(
        res,
        'P0',
        '@playtester-next',
        'MP_TAB_SWITCH_INTERP_FAIL',
        `Post tab-switch MP state/movement failed: ${JSON.stringify(res.metrics.tabSwitchInterp)}`
      );
    }

    collectErrors(hostSess, 'host');
    collectErrors(joinSess, 'join');
    await closeSessionSafe(hostSess);
    activeSessions.delete(hostSess);
    await closeSessionSafe(joinSess);
    activeSessions.delete(joinSess);
    await rtsServer.stop();
    rtsServer = null;

    // =========================================================================
    // 6. ZERO CONSOLE / PAGE / WEBGL ERRORS
    // =========================================================================
    if (allConsoleErrors.length > 0) {
      addFinding(res, 'P0', '@playtester-next', 'CONSOLE_ERRORS', `Console errors: ${JSON.stringify(allConsoleErrors)}`);
    }
    if (allPageErrors.length > 0) {
      addFinding(res, 'P0', '@playtester-next', 'PAGE_ERRORS', `Page errors: ${JSON.stringify(allPageErrors)}`);
    }

    const reportPath = path.join(outDir, 'report.json');
    fs.writeFileSync(reportPath, JSON.stringify(res, null, 2));

    console.log(`\n=== WAVE-10 VERIFY SUMMARY ===`);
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
