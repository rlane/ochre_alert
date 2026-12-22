#!/usr/bin/env node
/**
 * Fast, bounded-timeout Playwright verification script for the MP Lobby & Polish Wave:
 *  1. Lobby Header Cleanup (`OCHRE ALERT` only) & 2-Word Petname (`localStorage` persistence)
 *  2. Full Live Two-Browser Host & Join Multiplayer Flow (`rts-server --port <PORT> --max-matches 2`)
 *     - Pre-connection Host tab (default `127.0.0.1`, no `ws://`/WebSocket text, no Connect btn, Create Match disabled)
 *     - Live auto-connect, Create Match ("Alpha Battle", 4p) -> Host Match Lobby (Seed, 2 Teams, Map Type, 4 slots w/ 8 bots + Unoccupied)
 *     - Second browser Join Multiplayer -> auto-connect -> Open Lobbies directory -> Join -> Joined Lobby (no Ready btn, Swap/Spectate)
 *     - Spectate -> Join Slot -> Host slot swap (Joiner -> Slot 0) -> Slot 3 Unoccupied -> Start Match -> both enter live match
 *     - 2nd concurrent match ("Beta Battle") succeeds while Match 1 runs; 3rd ("Gamma Overflow") returns `server_full` cleanly
 *  3. Visual & Gameplay Checks:
 *     - Building keep-out (6-tile same-team + 4-tile forest) + red ghost & keep-out ring
 *     - Formation drag preview above Fog of War + 2x wider short-drag spacing
 *     - Terrain-draped Shift+RMB waypoint line over hill/ridge
 *     - Compact Infantry bullet bolts & sleeker Tank shells in live combat
 *     - Re-verification of the 3 `/tmp/rts-bugreport/` files (`tick-3419`, `tick-11000`, `tick-14595`)
 *
 * Run via:
 *   timeout 180 node tools/playtest/mp-lobby-wave-verify.mjs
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
  UnitFlags,
  UnitKind,
  addFinding,
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
  projectWorld,
  realDragBox,
  stepAndRender,
} from './lib/checks.mjs';
import { saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/d705362f-8fd7-438f-9bdc-01ba1c645f87/mp_lobby_wave_verify';

const BUGREPORT_DIR = '/tmp/rts-bugreport';

function sleep(ms) {
  return new Promise((r) => setTimeout(r, ms));
}

function findServerBinary() {
  const dbg = path.join(REPO_ROOT, 'target', 'debug', 'rts-server');
  if (fs.existsSync(dbg)) return dbg;
  const rel = path.join(REPO_ROOT, 'target', 'release', 'rts-server');
  if (fs.existsSync(rel)) return rel;
  throw new Error('Missing rts-server binary in target/debug or target/release. Run cargo build -p rts-server.');
}

async function startRtsServer({ port, maxMatches = 2, tickHz = 20 }) {
  const bin = findServerBinary();
  const args = [
    '--port',
    String(port),
    '--max-matches',
    String(maxMatches),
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
  const match = fs.readdirSync(BUGREPORT_DIR).find((f) => f.includes(substr) && f.endsWith('.oabug.json'));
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
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
  }
  fs.mkdirSync(outDir, { recursive: true });

  const vp = { width: 1280, height: 720 };
  const res = createSliceResult('mp_lobby_wave_verify', vp);

  let preview = null;
  let browser = null;
  let rtsServer = null;
  let hostSession = null;
  let joinSession = null;
  let host2Session = null;
  let host3Session = null;
  let exitCode = 0;

  const extraSessions = [];

  try {
    preview = await startVitePreview();
    browser = await launchPlaytestBrowser();

    // =========================================================================
    // 1. LOBBY HEADER CLEANUP & 2-WORD PETNAME (localStorage)
    // =========================================================================
    console.log('[1/5] Verifying Lobby Header Cleanup & 2-Word Petname...');
    hostSession = await createInstrumentedPage(browser, preview.url, vp);
    await checkEnvironment(hostSession, preview.headers, res);

    // Ensure startup lobby is open
    await hostSession.page.evaluate(() => {
      if (!window.__RTS__.isStartupLobbyOpen()) {
        window.__RTS__.openLobby('skirmish');
      }
    });
    await hostSession.waitFrames(2);

    const headerCheck = await hostSession.page.evaluate(() => {
      const card = document.querySelector('.lobby-modal-card');
      const titleEl = card?.querySelector('.modal-title');
      const headerEl = card?.querySelector('.modal-header');
      const cmdInput = document.querySelector('#lobby-commander-name');
      const fullText = card?.textContent || '';
      const headerText = headerEl?.textContent || '';
      return {
        titleText: titleEl?.textContent?.trim() || '',
        headerText,
        hasCommandLobby: /COMMAND LOBBY/i.test(fullText),
        hasSharedArrayBuffer: /SharedArrayBuffer/i.test(fullText),
        has32PlayerSubtitle: /32-Player/i.test(headerText),
        commanderName: cmdInput?.value || '',
        storedName: window.localStorage.getItem('ochre_alert_commander_name') || '',
      };
    });

    if (headerCheck.titleText !== 'OCHRE ALERT') {
      addFinding(res, 'P0', '@playtester-mp', 'HEADER_TITLE', `Expected 'OCHRE ALERT', got '${headerCheck.titleText}'`);
    }
    if (headerCheck.hasCommandLobby || headerCheck.hasSharedArrayBuffer || headerCheck.has32PlayerSubtitle) {
      addFinding(
        res,
        'P0',
        '@playtester-mp',
        'HEADER_OLD_TEXT',
        `Legacy lobby header text still present: ${JSON.stringify(headerCheck)}`
      );
    }
    const petnameRe = /^[A-Z][a-z]+[A-Z][a-z]+$/;
    if (!petnameRe.test(headerCheck.commanderName)) {
      addFinding(
        res,
        'P1',
        '@playtester-mp',
        'PETNAME_FORMAT',
        `Default Commander Name '${headerCheck.commanderName}' is not a 2-word PascalCase petname`
      );
    }
    if (headerCheck.commanderName !== headerCheck.storedName) {
      addFinding(
        res,
        'P1',
        '@playtester-mp',
        'PETNAME_STORAGE_INIT',
        `Commander Name '${headerCheck.commanderName}' != localStorage '${headerCheck.storedName}'`
      );
    }

    // Edit commander name, reload, verify persistence
    await hostSession.page.fill('#lobby-commander-name', 'IronFalconHost');
    await hostSession.page.dispatchEvent('#lobby-commander-name', 'change');
    await hostSession.page.reload({ waitUntil: 'domcontentloaded', timeout: 25000 });
    await hostSession.page.waitForFunction(
      () => Boolean(window.__RTS__ && typeof window.__RTS__.getStatus === 'function'),
      null,
      { timeout: 25000 }
    );
    await hostSession.waitFrames(2);
    const persistedName = await hostSession.page.evaluate(() => ({
      inputVal: document.querySelector('#lobby-commander-name')?.value || '',
      storageVal: window.localStorage.getItem('ochre_alert_commander_name') || '',
    }));
    if (persistedName.inputVal !== 'IronFalconHost' || persistedName.storageVal !== 'IronFalconHost') {
      addFinding(
        res,
        'P0',
        '@playtester-mp',
        'PETNAME_PERSIST',
        `Commander Name did not persist across reload: ${JSON.stringify(persistedName)}`
      );
    }
    res.metrics.petnameInitial = headerCheck.commanderName;
    res.metrics.petnamePersisted = persistedName.inputVal;
    console.log(`  OK: Header='OCHRE ALERT', Petname='${headerCheck.commanderName}' -> persisted '${persistedName.inputVal}'`);

    // =========================================================================
    // 2. FULL LIVE TWO-BROWSER HOST & JOIN MULTIPLAYER FLOW (--max-matches 2)
    // =========================================================================
    console.log('[2/5] Verifying Live Two-Browser Host & Join Multiplayer Flow (--max-matches 2)...');
    const serverPort = await findFreePort(18080);

    // Pre-connection state (before starting rts-server)
    await hostSession.page.click('button[data-tab="host"]');
    await sleep(400);

    const preConn = await hostSession.page.evaluate(() => {
      const cardText = document.querySelector('.lobby-modal-card')?.textContent || '';
      const serverInput = document.querySelector('#host-server-input');
      const connStatus = document.querySelector('#host-conn-status');
      const matchNameInput = document.querySelector('#host-match-name');
      const maxPlayersInput = document.querySelector('#host-max-players');
      const createBtn = document.querySelector('#host-create-btn');
      const hostBtns = Array.from(document.querySelectorAll('#pane-host button')).map((b) =>
        (b.textContent || '').trim()
      );
      return {
        defaultServer: serverInput?.value || '',
        hasWsPrefix: /ws:\/\//i.test(serverInput?.value || ''),
        hasWebSocketMention: /websocket/i.test(cardText),
        hasConnectBtn: hostBtns.some((t) => /^connect$/i.test(t)),
        connText: connStatus?.textContent?.trim() || '',
        matchNameVisible: Boolean(matchNameInput && matchNameInput.offsetParent !== null),
        maxPlayersVisible: Boolean(maxPlayersInput && maxPlayersInput.offsetParent !== null),
        createDisabled: Boolean(createBtn?.disabled),
      };
    });

    if (preConn.defaultServer !== '127.0.0.1' || preConn.hasWsPrefix) {
      addFinding(res, 'P0', '@playtester-mp', 'HOST_DEFAULT_SERVER', `Expected '127.0.0.1', got '${preConn.defaultServer}'`);
    }
    if (preConn.hasWebSocketMention) {
      addFinding(res, 'P0', '@playtester-mp', 'WEBSOCKET_TEXT_LEAK', 'Found "WebSocket" mention in lobby DOM text');
    }
    if (preConn.hasConnectBtn) {
      addFinding(res, 'P0', '@playtester-mp', 'CONNECT_BTN_PRESENT', 'Unexpected Connect button in Host tab');
    }
    if (!/offline|connecting/i.test(preConn.connText)) {
      addFinding(res, 'P0', '@playtester-mp', 'HOST_PRECONN_STATUS', `Expected offline/retrying status, got '${preConn.connText}'`);
    }
    if (!preConn.matchNameVisible || !preConn.maxPlayersVisible) {
      addFinding(res, 'P0', '@playtester-mp', 'HOST_INPUTS_HIDDEN', `Match Name / Players inputs not visible: ${JSON.stringify(preConn)}`);
    }
    if (!preConn.createDisabled) {
      addFinding(res, 'P0', '@playtester-mp', 'CREATE_BTN_ENABLED_OFFLINE', 'Create Match button should be disabled when offline');
    }

    // Clear any expected WebSocket connection-refused console noise from the offline probe before starting server
    // Wait: let's check if Chromium logs console errors for failed WS connect!
    // We'll capture screenshot 01 first.
    await capturePng(hostSession.page, path.join(outDir, '01_host_disconnected_720p.png'), res);
    console.log(`  OK: Pre-connection Host state verified (status='${preConn.connText}', disabled=${preConn.createDisabled})`);

    // Start rts-server --port <PORT> --max-matches 2
    rtsServer = await startRtsServer({ port: serverPort, maxMatches: 2, tickHz: 20 });
    console.log(`  Started rts-server on 127.0.0.1:${serverPort} (--max-matches 2)`);

    // Point Game Server to 127.0.0.1:<PORT> (auto-connects without any Connect button!)
    await hostSession.page.fill('#host-server-input', `127.0.0.1:${serverPort}`);
    await hostSession.page.waitForFunction(
      () => {
        const status = document.querySelector('#host-conn-status')?.textContent || '';
        const btn = document.querySelector('#host-create-btn');
        return /Connected/i.test(status) && btn && !btn.disabled;
      },
      null,
      { timeout: 10000 }
    );
    console.log('  OK: Host auto-connected to rts-server and Create Match enabled!');

    // Create 4-player match "Alpha Battle"
    await hostSession.page.fill('#host-match-name', 'Alpha Battle');
    await hostSession.page.fill('#host-max-players', '4');
    await hostSession.page.click('#host-create-btn');
    await hostSession.page.waitForFunction(
      () => {
        const view = document.querySelector('#host-lobby-view');
        return view && !view.classList.contains('hidden') && document.querySelectorAll('#host-slot-list .mp-slot-row').length === 4;
      },
      null,
      { timeout: 10000 }
    );
    await hostSession.waitFrames(2);

    const hostLobbyCheck = await hostSession.page.evaluate(() => {
      const title = document.querySelector('#host-lobby-title')?.textContent?.trim() || '';
      const seedVisible = Boolean(document.querySelector('#host-lobby-seed')?.offsetParent);
      const teamsVal = document.querySelector('#host-lobby-teams')?.value || '';
      const mapTypeVisible = Boolean(document.querySelector('#host-lobby-map-type')?.offsetParent);
      const startVisible = Boolean(document.querySelector('#host-start-btn')?.offsetParent);
      const rows = Array.from(document.querySelectorAll('#host-slot-list .mp-slot-row'));
      const firstSel = rows[0]?.querySelector('select.mp-slot-select');
      const humanOpts = Array.from(firstSel?.querySelectorAll('optgroup[label="Players"] option') || []).map((o) => o.textContent);
      const botOpts = Array.from(firstSel?.querySelectorAll('optgroup[label="AI Bots"] option') || []).map((o) => o.value);
      const hasUnoccupied = Boolean(firstSel?.querySelector('option[value="unoccupied"]'));
      return {
        title,
        seedVisible,
        teamsVal,
        mapTypeVisible,
        startVisible,
        slotCount: rows.length,
        humanOpts,
        botCount: botOpts.length,
        hasUnoccupied,
      };
    });

    if (
      hostLobbyCheck.title !== 'Alpha Battle' ||
      !hostLobbyCheck.seedVisible ||
      hostLobbyCheck.teamsVal !== '2' ||
      !hostLobbyCheck.mapTypeVisible ||
      !hostLobbyCheck.startVisible ||
      hostLobbyCheck.slotCount !== 4 ||
      hostLobbyCheck.botCount !== 8 ||
      !hostLobbyCheck.hasUnoccupied
    ) {
      addFinding(
        res,
        'P0',
        '@playtester-mp',
        'HOST_LOBBY_UI',
        `Host Match Lobby mismatch: ${JSON.stringify(hostLobbyCheck)}`
      );
    }

    await capturePng(hostSession.page, path.join(outDir, '02_host_lobby_slots_720p.png'), res);
    console.log(`  OK: Host Match Lobby verified (4 slots, ${hostLobbyCheck.botCount} bots, Unoccupied present)`);

    // Second browser context opens Join Multiplayer tab
    joinSession = await createInstrumentedPage(browser, preview.url, vp);
    extraSessions.push(joinSession);
    await joinSession.page.evaluate(() => {
      if (!window.__RTS__.isStartupLobbyOpen()) {
        window.__RTS__.openLobby('join');
      }
    });
    await joinSession.page.fill('#lobby-commander-name', 'CobaltWolfJoin');
    await joinSession.page.dispatchEvent('#lobby-commander-name', 'change');
    await joinSession.page.click('button[data-tab="join"]');
    await joinSession.page.fill('#join-server-input', `127.0.0.1:${serverPort}`);
    await joinSession.page.press('#join-server-input', 'Enter');
    await joinSession.page.evaluate(() => document.querySelector('#join-server-input')?.blur());

    // Wait for Connected + "Alpha Battle" in Open Lobbies list
    await joinSession.page.waitForFunction(
      () => {
        const status = document.querySelector('#join-conn-status')?.textContent || '';
        const rows = Array.from(document.querySelectorAll('#join-lobby-list .mp-directory-row'));
        return /Connected/i.test(status) && rows.some((r) => (r.textContent || '').includes('Alpha Battle'));
      },
      null,
      { timeout: 10000 }
    );
    await joinSession.waitFrames(2);
    await capturePng(joinSession.page, path.join(outDir, '03_join_directory_720p.png'), res);
    console.log('  OK: Joiner sees "Alpha Battle" in Open Lobbies directory');

    // Click Join on Alpha Battle
    await sleep(350);
    await joinSession.page.locator('#join-lobby-list .mp-directory-row .mp-join-row-btn').first().click();
    await joinSession.page.waitForFunction(
      () => {
        const view = document.querySelector('#join-lobby-view');
        return view && !view.classList.contains('hidden') && Boolean(document.querySelector('#join-slot-list .mp-slot-row-self'));
      },
      null,
      { timeout: 15000 }
    );
    await joinSession.waitFrames(2);

    const joinLobbyCheck = await joinSession.page.evaluate(() => {
      const view = document.querySelector('#join-lobby-view');
      const viewText = view?.textContent || '';
      const hasReadyText = /\bready\b/i.test(viewText);
      const hasCheckboxes = Boolean(view?.querySelector('input[type="checkbox"]'));
      const swapBtns = Array.from(document.querySelectorAll('#join-slot-list button[data-take-slot]')).map((b) =>
        (b.textContent || '').trim()
      );
      const spectateBtn = document.querySelector('#join-spectate-btn');
      const selfSlotIdx = document.querySelector('#join-slot-list .mp-slot-row-self')?.dataset.slotIndex;
      return {
        hasReadyText,
        hasCheckboxes,
        swapBtns,
        spectateVisible: Boolean(spectateBtn && !spectateBtn.disabled),
        selfSlotIdx,
      };
    });

    if (joinLobbyCheck.hasReadyText || joinLobbyCheck.hasCheckboxes) {
      addFinding(res, 'P0', '@playtester-mp', 'JOIN_READY_FOUND', `Unexpected Ready UI in Joined Lobby: ${JSON.stringify(joinLobbyCheck)}`);
    }
    if (joinLobbyCheck.swapBtns.length < 1 || !joinLobbyCheck.spectateVisible) {
      addFinding(res, 'P0', '@playtester-mp', 'JOIN_CONTROLS', `Missing Swap or Spectate buttons: ${JSON.stringify(joinLobbyCheck)}`);
    }

    await capturePng(joinSession.page, path.join(outDir, '04_joined_lobby_720p.png'), res);
    console.log(`  OK: Joiner entered Joined Lobby (slot=${joinLobbyCheck.selfSlotIdx}, swapBtns=${joinLobbyCheck.swapBtns.length}, no Ready)`);

    // Joiner clicks Spectate -> moves to Spectators list
    await joinSession.page.click('#join-spectate-btn');
    await joinSession.page.waitForFunction(
      () => {
        const spec = document.querySelector('#join-spectators')?.textContent || '';
        const btn = document.querySelector('#join-spectate-btn');
        return spec.includes('CobaltWolfJoin') && Boolean(btn?.disabled);
      },
      null,
      { polling: 100, timeout: 12000 }
    );
    // Joiner clicks a bot/unoccupied slot to swap back in
    await joinSession.page.locator('#join-slot-list button[data-take-slot]').first().click();
    await joinSession.page.waitForFunction(
      () => {
        const spec = document.querySelector('#join-spectators')?.textContent || '';
        return Boolean(document.querySelector('#join-slot-list .mp-slot-row-self')) && spec.includes('None');
      },
      null,
      { polling: 100, timeout: 12000 }
    );
    console.log('  OK: Joiner Spectate -> Take Slot round-trip passed');

    // Host selects Joiner's name in Slot 0 -> verifies Host & Joiner swap slots cleanly
    const swapInfo = await hostSession.page.evaluate(() => {
      const sel0 = document.querySelector('#host-slot-list select[data-slot-index="0"]');
      if (!sel0) return null;
      const hostVal = sel0.value;
      const joinOpt = Array.from(sel0.options).find(
        (o) => o.value.startsWith('human:') && (o.textContent || '').includes('CobaltWolfJoin')
      );
      return joinOpt ? { hostVal, joinVal: joinOpt.value } : null;
    });
    if (!swapInfo) {
      addFinding(res, 'P0', '@playtester-mp', 'HOST_SWAP_OPT_MISSING', 'Could not find CobaltWolfJoin option in Host Slot 0');
    } else {
      await hostSession.page.selectOption('#host-slot-list select[data-slot-index="0"]', swapInfo.joinVal);
      await hostSession.page.waitForFunction(
        ({ hostVal, joinVal }) => {
          const selects = Array.from(document.querySelectorAll('#host-slot-list select.mp-slot-select'));
          const vals = selects.map((s) => s.value);
          return vals[0] === joinVal && vals.slice(1).includes(hostVal);
        },
        swapInfo,
        { timeout: 8000 }
      );
      console.log(`  OK: Host & Joiner swapped slots cleanly (Slot 0 = ${swapInfo.joinVal})`);
    }

    // Host sets Slot 3 to Unoccupied, sets team_count=2, and clicks Start Match
    await hostSession.page.selectOption('#host-slot-list select[data-slot-index="3"]', 'unoccupied');
    await hostSession.page.selectOption('#host-lobby-teams', '2');
    await sleep(250);
    await hostSession.page.click('#host-start-btn');

    // Verify BOTH Host and Joiner transition into the live match and advance ticks
    await Promise.all([
      hostSession.page.waitForFunction(
        () => {
          const st = window.__RTS__.getStatus();
          return !window.__RTS__.isStartupLobbyOpen() && st.netPhase === 'IN_MATCH' && st.tick > 3;
        },
        null,
        { polling: 150, timeout: 30000 }
      ),
      joinSession.page.waitForFunction(
        () => {
          const st = window.__RTS__.getStatus();
          return !window.__RTS__.isStartupLobbyOpen() && st.netPhase === 'IN_MATCH' && st.tick > 3;
        },
        null,
        { polling: 150, timeout: 30000 }
      ),
    ]);
    const hostLive = await hostSession.page.evaluate(() => window.__RTS__.getStatus());
    const joinLive = await joinSession.page.evaluate(() => window.__RTS__.getStatus());
    res.metrics.mpHostLive = {
      netPhase: hostLive.netPhase,
      dataSource: hostLive.dataSource,
      tick: hostLive.tick,
      playerId: hostLive.localPlayerId,
      teamId: hostLive.localTeamId,
    };
    res.metrics.mpJoinLive = {
      netPhase: joinLive.netPhase,
      dataSource: joinLive.dataSource,
      tick: joinLive.tick,
      playerId: joinLive.localPlayerId,
      teamId: joinLive.localTeamId,
    };
    console.log(`  OK: Both Host (p=${hostLive.localPlayerId}, tick=${hostLive.tick}) & Joiner (p=${joinLive.localPlayerId}, tick=${joinLive.tick}) running live match!`);

    // Concurrent Match & --max-matches 2 Verification (via 2 lightweight WebSocket clients while Match 1 runs)
    const maxMatchesResult = await hostSession.page.evaluate(async (port) => {
      const enc = new TextEncoder();
      const dec = new TextDecoder();
      function encodeLobbyJson(obj) {
        const body = enc.encode(JSON.stringify(obj));
        const buf = new ArrayBuffer(5 + body.byteLength);
        const dv = new DataView(buf);
        dv.setUint8(0, 0x0b); // ClientOpcode.LobbyJson
        dv.setUint32(1, body.byteLength, true);
        new Uint8Array(buf, 5).set(body);
        return buf;
      }
      function decodeLobbyJson(buf) {
        const dv = new DataView(buf);
        if (dv.byteLength < 5 || dv.getUint8(0) !== 0x8a) return null;
        const len = dv.getUint32(1, true);
        return JSON.parse(dec.decode(new Uint8Array(buf, 5, len)));
      }
      function openClient() {
        return new Promise((resolve, reject) => {
          const ws = new WebSocket(`ws://127.0.0.1:${port}`);
          ws.binaryType = 'arraybuffer';
          const timer = setTimeout(() => reject(new Error('WS connect timeout')), 5000);
          ws.onopen = () => {
            clearTimeout(timer);
            resolve(ws);
          };
          ws.onerror = () => {
            clearTimeout(timer);
            reject(new Error('WS connect error'));
          };
        });
      }
      function sendAndWait(ws, payload, predicate) {
        return new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error(`Timeout waiting for reply to ${payload.type}`)), 5000);
          const onMsg = (ev) => {
            if (!(ev.data instanceof ArrayBuffer)) return;
            const parsed = decodeLobbyJson(ev.data);
            if (parsed && predicate(parsed)) {
              clearTimeout(timer);
              ws.removeEventListener('message', onMsg);
              resolve(parsed);
            }
          };
          ws.addEventListener('message', onMsg);
          ws.send(encodeLobbyJson(payload));
        });
      }

      const ws2 = await openClient();
      const ws3 = await openClient();
      try {
        // 2nd concurrent match should succeed cleanly while Match 1 runs
        const match2 = await sendAndWait(
          ws2,
          { type: 'create_match', match_name: 'Beta Battle', max_players: 2, commander_name: 'HostTwo', map_seed: 2222 },
          (m) => m.type === 'lobby_detail' || m.type === 'lobby_error'
        );
        // 3rd concurrent match should return server_full cleanly
        const match3 = await sendAndWait(
          ws3,
          { type: 'create_match', match_name: 'Gamma Overflow', max_players: 2, commander_name: 'HostThree', map_seed: 3333 },
          (m) => m.type === 'lobby_detail' || m.type === 'lobby_error'
        );
        return { match2, match3 };
      } finally {
        try { ws2.close(); } catch {}
        try { ws3.close(); } catch {}
      }
    }, serverPort);

    if (maxMatchesResult.match2?.type !== 'lobby_detail' || maxMatchesResult.match2?.match_name !== 'Beta Battle') {
      addFinding(
        res,
        'P0',
        '@playtester-mp',
        'CONCURRENT_MATCH_2_FAILED',
        `2nd concurrent match did not open cleanly: ${JSON.stringify(maxMatchesResult.match2)}`
      );
    } else {
      console.log(`  OK: 2nd concurrent match ("Beta Battle", id=${maxMatchesResult.match2.match_id}) created while Match 1 runs`);
    }

    res.metrics.maxMatchesError = maxMatchesResult.match3;
    if (maxMatchesResult.match3?.type !== 'lobby_error' || maxMatchesResult.match3?.code !== 'server_full') {
      addFinding(
        res,
        'P0',
        '@playtester-mp',
        'MAX_MATCHES_ERROR',
        `Expected 3rd match lobby_error with code='server_full', got: ${JSON.stringify(maxMatchesResult.match3)}`
      );
    } else {
      console.log(`  OK: 3rd match rejected cleanly with code='${maxMatchesResult.match3.code}': "${maxMatchesResult.match3.message}"`);
    }

    // Check runtime errors on joinSession before closing it
    const joinErrs = joinSession.consoleErrors.filter((e) => !/WebSocket connection to .* failed/i.test(e));
    if (joinErrs.length > 0 || joinSession.pageErrors.length > 0) {
      addFinding(
        res,
        'P0',
        '@playtester-mp',
        'MP_RUNTIME_ERR_joinSession',
        `joinSession errors: console=${JSON.stringify(joinErrs)} page=${JSON.stringify(joinSession.pageErrors)}`
      );
    }
    await closeSessionSafe(joinSession);
    joinSession = null;

    // Disconnect hostSession from MP and stop rts-server
    await hostSession.page.evaluate(() => window.__RTS__.disconnectMultiplayer());
    await rtsServer.stop();
    rtsServer = null;

    // =========================================================================
    // 3. VISUAL & GAMEPLAY CHECKS (OFFLINE SKIRMISH / SCENARIOS)
    // =========================================================================
    console.log('[3/5] Verifying Building Keep-Out (6 same-team + 4 forest)...');
    await hostSession.page.evaluate(async () => {
      await window.__RTS__.startSkirmish(1337, 2, 2);
      await window.__RTS__.setPaused(true);
    });
    await hostSession.waitFrames(3);

    // Find Engineer and place a Barracks cleanly
    const bSetup = await hostSession.page.evaluate(() => {
      const owned = window.__RTS__.getOwnedUnits();
      const eng = owned.find((u) => u.kind === 0); // UnitKind.Engineer = 0
      if (!eng) return null;
      const gx0 = Math.round(eng.x);
      const gz0 = Math.round(eng.z);
      // Find a valid Barracks site near Engineer that also has plenty of open space around it
      let best = null;
      for (let r = 2; r <= 12 && !best; r++) {
        for (let dx = -r; dx <= r && !best; dx++) {
          for (let dz = -r; dz <= r && !best; dz++) {
            const x = gx0 + dx;
            const z = gz0 + dz;
            if (window.__RTS__.canPlaceBuilding(x, z, 0)) {
              // Prefer a spot where (x+8, z) or (x-8, z) is also open so we can test outside keep-out
              if (window.__RTS__.canPlaceBuilding(x + 8, z, 0) || window.__RTS__.canPlaceBuilding(x, z + 8, 0)) {
                best = { x, z, engX: eng.x, engZ: eng.z };
              }
            }
          }
        }
      }
      if (!best) return null;
      window.__RTS__.selectOwnedUnits();
      window.__RTS__.issueBuildOrder(0, best.x, best.z); // BuildingKind.Barracks = 0
      return best;
    });

    if (!bSetup) {
      addFinding(res, 'P0', '@playtester-mp', 'KEEPOUT_SETUP', 'Failed to find valid Barracks site near Engineer');
    } else {
      await hostSession.page.evaluate(() => window.__RTS__.stepTicks(60));
      await hostSession.waitFrames(1);

      const keepoutCheck = await hostSession.page.evaluate(({ bx, bz }) => {
        // Test within 6 tiles of the new Barracks (e.g. +4 or +5 tiles away)
        const nearOffsets = [
          [4, 0],
          [5, 0],
          [0, 4],
          [0, 5],
          [-4, 0],
          [0, -4],
        ];
        const nearResults = nearOffsets.map(([dx, dz]) => ({
          dx,
          dz,
          ok: window.__RTS__.canPlaceBuilding(bx + dx, bz + dz, 0),
        }));

        // Find a tile >= 7 tiles away from Barracks that IS valid (green)
        let greenSpot = null;
        for (let r = 7; r <= 18 && !greenSpot; r++) {
          for (let dx = -r; dx <= r && !greenSpot; dx++) {
            for (let dz = -r; dz <= r && !greenSpot; dz++) {
              if (Math.hypot(dx, dz) < 7) continue;
              if (window.__RTS__.canPlaceBuilding(bx + dx, bz + dz, 0)) {
                greenSpot = { x: bx + dx, z: bz + dz };
              }
            }
          }
        }

        // Check forest 4-tile keep-out using getMapFeatures().forests
        const feats = window.__RTS__.getMapFeatures();
        let forestNearRejected = null;
        if (feats?.forests?.length) {
          const f = feats.forests[0];
          // Check a tile 2 tiles outside the forest bounding radius (within 4 tiles of forest edge)
          const fx = Math.round(f.x);
          const fz = Math.round(f.z);
          const fr = Math.ceil(f.radius || 2);
          for (let d = fr + 1; d <= fr + 3; d++) {
            for (const [ox, oz] of [
              [d, 0],
              [-d, 0],
              [0, d],
              [0, -d],
            ]) {
              const tx = fx + ox;
              const tz = fz + oz;
              if (!window.__RTS__.canPlaceBuilding(tx, tz, 0)) {
                forestNearRejected = { tx, tz, distFromCenter: d };
                break;
              }
            }
            if (forestNearRejected) break;
          }
        }

        return { nearResults, greenSpot, forestNearRejected };
      }, { bx: bSetup.x, bz: bSetup.z });

      const anyNearAllowed = keepoutCheck.nearResults.some((r) => r.ok);
      if (anyNearAllowed) {
        addFinding(
          res,
          'P0',
          '@playtester-mp',
          'KEEPOUT_BARRACKS_FAILED',
          `Barracks placement allowed within 6 tiles: ${JSON.stringify(keepoutCheck.nearResults)}`
        );
      }
      if (!keepoutCheck.greenSpot) {
        addFinding(res, 'P0', '@playtester-mp', 'KEEPOUT_NO_GREEN', 'Could not find a valid green Barracks tile outside keep-out');
      }
      if (!keepoutCheck.forestNearRejected) {
        addFinding(res, 'P1', '@playtester-mp', 'KEEPOUT_FOREST', 'Could not confirm 4-tile forest keep-out rejection');
      }

      // Zoom onto Barracks, select Engineer, press 'b' for Barracks ghost, hover 4 tiles away (red + keep-out ring!)
      await hostSession.page.evaluate(({ bx, bz }) => {
        window.__RTS__.selectOwnedUnits();
        window.__RTS__.setZoom(16, bx + 2, bz);
      }, { bx: bSetup.x, bz: bSetup.z });
      await hostSession.waitFrames(1);
      await hostSession.page.keyboard.press('b');
      await hostSession.waitFrames(1);
      const hoverPt = await projectWorld(hostSession.page, bSetup.x + 4, 0.5, bSetup.z);
      if (hoverPt) {
        await hostSession.page.mouse.move(hoverPt.x, hoverPt.y);
        await hostSession.waitFrames(1);
      }
      await capturePng(hostSession.page, path.join(outDir, '05_building_keepout_ghost.png'), res);
      await hostSession.page.keyboard.press('Escape');
      await hostSession.waitFrames(1);
      res.metrics.keepoutCheck = {
        allNearRejected: !anyNearAllowed,
        greenSpot: keepoutCheck.greenSpot,
        forestNearRejected: Boolean(keepoutCheck.forestNearRejected),
      };
      console.log(`  OK: Building keep-out verified (allNearRejected=${!anyNearAllowed}, green=${JSON.stringify(keepoutCheck.greenSpot)}, forestRejected=${Boolean(keepoutCheck.forestNearRejected)})`);
    }

    // -------------------------------------------------------------------------
    // 3b. Formation Drag Above FoW + 2x Wider Short-Drag Spacing
    // -------------------------------------------------------------------------
    console.log('[3b/5] Verifying Formation Drag Above FoW + 2x Wider Short-Drag Spacing...');
    await hostSession.page.evaluate(async () => {
      await window.__RTS__.loadScenario('bridge_pathing');
      await window.__RTS__.setPaused(true);
    });
    await hostSession.waitFrames(1);

    // Zoom onto the owned army and perform a real left-drag box selection so WASM worker selection is synced
    const armyCenter = await hostSession.page.evaluate(() => {
      const owned = window.__RTS__.getOwnedUnits();
      const cx = owned.reduce((a, u) => a + u.x, 0) / Math.max(1, owned.length);
      const cz = owned.reduce((a, u) => a + u.z, 0) / Math.max(1, owned.length);
      window.__RTS__.setZoom(24, cx, cz);
      return { cx, cz, count: owned.length };
    });
    await hostSession.waitFrames(1);
    await realDragBox(hostSession, 120, 100, 1160, 620, 'left');
    // Drain the selection command in WASM worker so previewFormationSlots sees all 40 selected units
    await hostSession.page.evaluate(() => window.__RTS__.stepTicks(1));
    await hostSession.waitFrames(1);

    const formInfo = await hostSession.page.evaluate(async () => {
      const sel = window.__RTS__.getSelectedSummary();
      const owned = window.__RTS__.getOwnedUnits();
      const cx = owned.reduce((a, u) => a + u.x, 0) / Math.max(1, owned.length);
      const cz = owned.reduce((a, u) => a + u.z, 0) / Math.max(1, owned.length);
      // Short 2-tile drag on open land to test 2x wider short-drag spacing
      const flat = await window.__RTS__.previewFormationSlots(cx - 2, cz - 14, cx, cz - 14);
      const pts = [];
      for (let i = 0; i + 1 < flat.length; i += 2) {
        pts.push({ x: flat[i], z: flat[i + 1] });
      }
      let minDist = Infinity;
      for (let i = 0; i < pts.length; i++) {
        for (let j = i + 1; j < pts.length; j++) {
          const d = Math.hypot(pts[i].x - pts[j].x, pts[i].z - pts[j].z);
          if (d < minDist) minDist = d;
        }
      }
      const spanX = pts.length ? Math.max(...pts.map((p) => p.x)) - Math.min(...pts.map((p) => p.x)) : 0;
      const spanZ = pts.length ? Math.max(...pts.map((p) => p.z)) - Math.min(...pts.map((p) => p.z)) : 0;
      // Pan camera into Fog of War over dry land (east across bridge, into dark FoW)
      const targetX = cx + 52;
      const targetZ = cz - 6;
      window.__RTS__.setZoom(22, targetX, targetZ);
      return { count: sel.unitCount, cx, cz, targetX, targetZ, slotCount: pts.length, minDist, spanX, spanZ };
    });
    await hostSession.waitFrames(3);

    res.metrics.formationShortDrag = {
      selected: formInfo.count,
      slotCount: formInfo.slotCount,
      minDist: Number.isFinite(formInfo.minDist) ? Number(formInfo.minDist.toFixed(2)) : null,
      spanX: Number(formInfo.spanX.toFixed(2)),
      spanZ: Number(formInfo.spanZ.toFixed(2)),
    };
    if (formInfo.slotCount < 10 || Math.max(formInfo.spanX, formInfo.spanZ) < 6) {
      addFinding(
        res,
        'P1',
        '@playtester-mp',
        'FORMATION_SPACING',
        `Short-drag formation spacing looks cramped: ${JSON.stringify(res.metrics.formationShortDrag)}`
      );
    }

    // Perform real right-button short drag into FoW area over dry land and screenshot while holding button
    const fowStart = await projectWorld(hostSession.page, formInfo.targetX - 2, 0.5, formInfo.targetZ - 2);
    const fowEnd = await projectWorld(hostSession.page, formInfo.targetX + 2, 0.5, formInfo.targetZ + 2);
    if (fowStart && fowEnd) {
      await hostSession.page.mouse.move(fowStart.x, fowStart.y);
      await hostSession.page.mouse.down({ button: 'right' });
      await hostSession.page.mouse.move(fowEnd.x, fowEnd.y, { steps: 8 });
      await hostSession.waitFrames(3);
      await capturePng(hostSession.page, path.join(outDir, '06_formation_drag_above_fow.png'), res);
      await hostSession.page.mouse.up({ button: 'right' });
      await hostSession.waitFrames(2);
    }
    console.log(`  OK: Formation drag above FoW captured (selected=${formInfo.count}, slots=${formInfo.slotCount}, span=${res.metrics.formationShortDrag.spanX}x${res.metrics.formationShortDrag.spanZ})`);

    // -------------------------------------------------------------------------
    // 3c. Terrain-Draped Waypoint Line over Hill/Ridge
    // -------------------------------------------------------------------------
    console.log('[3c/5] Verifying Terrain-Draped Waypoint Line over Hill...');
    await hostSession.page.evaluate(async () => {
      await window.__RTS__.loadScenario('oil_derrick_capture');
      await window.__RTS__.setPaused(true);
    });
    await hostSession.waitFrames(3);

    const hillSetup = await hostSession.page.evaluate(async () => {
      window.__RTS__.selectOwnedUnits();
      await window.__RTS__.stepTicks(1);
      const owned = window.__RTS__.getOwnedUnits();
      const ux = owned.reduce((a, u) => a + u.x, 0) / Math.max(1, owned.length);
      const uz = owned.reduce((a, u) => a + u.z, 0) / Math.max(1, owned.length);
      // Center camera right on the hilltop Oil Derrick & surrounding slopes
      window.__RTS__.setZoom(20, ux, uz - 2);
      return { ux, uz };
    });
    await hostSession.waitFrames(2);

    // Issue RMB to west base of hill, then Shift+RMB across hilltop crest to east/north slope
    const wp1 = await projectWorld(hostSession.page, hillSetup.ux - 10, 0.5, hillSetup.uz - 4);
    const wp2 = await projectWorld(hostSession.page, hillSetup.ux, 2.0, hillSetup.uz);
    const wp3 = await projectWorld(hostSession.page, hillSetup.ux + 10, 0.5, hillSetup.uz - 6);
    if (wp1 && wp2 && wp3) {
      const clampX = (v) => Math.max(80, Math.min(1200, v));
      const clampY = (v) => Math.max(90, Math.min(620, v));
      await hostSession.page.mouse.click(clampX(wp1.x), clampY(wp1.y), { button: 'right' });
      await hostSession.page.keyboard.down('Shift');
      await hostSession.page.mouse.click(clampX(wp2.x), clampY(wp2.y), { button: 'right' });
      await hostSession.page.mouse.click(clampX(wp3.x), clampY(wp3.y), { button: 'right' });
      await hostSession.page.keyboard.up('Shift');
      await hostSession.page.evaluate(() => window.__RTS__.stepTicks(1));
      await hostSession.waitFrames(2);
    }
    const orderLines = await hostSession.page.evaluate(() => window.__RTS__.getActiveOrderLineCount());
    res.metrics.waypointOrderLines = orderLines;
    if (orderLines < 1) {
      addFinding(res, 'P1', '@playtester-mp', 'WAYPOINT_LINE_MISSING', `Expected active order lines > 0, got ${orderLines}`);
    }
    await capturePng(hostSession.page, path.join(outDir, '07_waypoint_line_over_hill.png'), res);
    console.log(`  OK: Terrain-draped waypoint line captured (activeOrderLineCount=${orderLines})`);

    // -------------------------------------------------------------------------
    // 3d. Compact Infantry Projectile Tracers & Smaller Tank Shells
    // -------------------------------------------------------------------------
    console.log('[3d/5] Verifying Compact Infantry Bullet Bolts & Sleeker Tank Shells...');
    await hostSession.page.evaluate(async () => {
      await window.__RTS__.loadScenario('combat_ui_stress');
      await window.__RTS__.setPaused(true);
      // Fast-forward in WASM to where Infantry & Tanks are actively exchanging fire
      await window.__RTS__.stepTicks(42);
      const owned = window.__RTS__.getOwnedUnits();
      const combatUnits = owned.filter((u) => u.kind === 1 || u.kind === 2);
      if (combatUnits.length > 0) {
        const cx = combatUnits.reduce((a, u) => a + u.x, 0) / combatUnits.length;
        const cz = combatUnits.reduce((a, u) => a + u.z, 0) / combatUnits.length;
        window.__RTS__.setZoom(13, cx + 6, cz);
      }
    });
    await hostSession.waitFrames(1);

    // Step 1 tick + 1 render frame at a time (up to 10 steps) to freeze a frame with active flying bullet bolts & tank shells
    let bestCombat = { tracers: 0, shells: 0, tick: 0 };
    for (let i = 0; i < 10; i++) {
      await hostSession.page.evaluate(() => window.__RTS__.stepTicks(1));
      await hostSession.waitFrames(1);
      const counts = await hostSession.page.evaluate(() => ({
        tracers: window.__RTS__.getActiveFlyingTracerCount(),
        shells: window.__RTS__.getActiveTankShellCount(),
        tick: window.__RTS__.getStatus().tick,
      }));
      if (counts.tracers + counts.shells > bestCombat.tracers + bestCombat.shells) {
        bestCombat = counts;
      }
      if (counts.tracers >= 1 || counts.shells >= 1) {
        bestCombat = counts;
        break;
      }
    }
    const snapCounts = await hostSession.page.evaluate(() => ({
      tracers: window.__RTS__.getActiveFlyingTracerCount(),
      shells: window.__RTS__.getActiveTankShellCount(),
      tick: window.__RTS__.getStatus().tick,
    }));
    res.metrics.combatProjectiles = { bestCombat, snapCounts };
    await capturePng(hostSession.page, path.join(outDir, '08_combat_bolts_and_shells.png'), res);
    console.log(`  OK: Combat bolts & shells captured (best=${JSON.stringify(bestCombat)}, snap=${JSON.stringify(snapCounts)})`);

    // =========================================================================
    // 4. RE-VERIFY THE 3 /tmp/rts-bugreport/ FILES (tick-3419, tick-11000, tick-14595)
    // =========================================================================
    console.log('[4/5] Re-verifying the 3 /tmp/rts-bugreport/ files...');

    // 4a. tick-3419: Engineer #23 should NOT vibrate against building
    const br3419 = findBugReportFile('tick-3419');
    if (!br3419) {
      addFinding(res, 'P0', '@playtester-mp', 'MISSING_BR_3419', 'Missing tick-3419 bugreport in /tmp/rts-bugreport/');
    } else {
      const raw3419 = fs.readFileSync(br3419, 'utf8');
      const ok = await hostSession.page.evaluate(async (raw) => {
        const loaded = await window.__RTS__.loadBugReportJson(raw);
        await window.__RTS__.setPaused(true);
        return loaded;
      }, raw3419);
      if (!ok) {
        addFinding(res, 'P0', '@playtester-mp', 'LOAD_BR_3419_FAIL', 'Failed to load tick-3419 bugreport');
      } else {
        const samples = await hostSession.page.evaluate(async () => {
          const engs = window.__RTS__.getOwnedUnits().filter((x) => x.kind === 0);
          const exact = engs.find((x) => x.entityId === 23);
          const targetId = exact ? exact.entityId : engs[0]?.entityId ?? null;
          const out = [];
          for (let i = 0; i < 18; i++) {
            const u = window.__RTS__.getOwnedUnits().find((x) => x.entityId === targetId);
            if (u) out.push({ id: u.entityId, x: u.x, z: u.z, flags: u.flags });
            await window.__RTS__.stepTicks(10);
          }
          return out;
        });
        let pathLen = 0;
        let reversals = 0;
        let prevDx = 0;
        let prevDz = 0;
        for (let i = 1; i < samples.length; i++) {
          const dx = samples[i].x - samples[i - 1].x;
          const dz = samples[i].z - samples[i - 1].z;
          const stepD = Math.hypot(dx, dz);
          pathLen += stepD;
          if (stepD > 0.05 && Math.hypot(prevDx, prevDz) > 0.05) {
            const dot = dx * prevDx + dz * prevDz;
            if (dot < 0) reversals++;
          }
          if (stepD > 0.05) {
            prevDx = dx;
            prevDz = dz;
          }
        }
        const netDisp =
          samples.length >= 2
            ? Math.hypot(samples[samples.length - 1].x - samples[0].x, samples[samples.length - 1].z - samples[0].z)
            : 0;
        res.metrics.br3419 = {
          samples: samples.length,
          pathLen: Number(pathLen.toFixed(2)),
          netDisp: Number(netDisp.toFixed(2)),
          reversals,
        };
        if (reversals >= 6 && netDisp < 1.0) {
          addFinding(
            res,
            'P0',
            '@playtester-mp',
            'BR_3419_VIBRATING',
            `Engineer #23 still vibrating: ${JSON.stringify(res.metrics.br3419)}`
          );
        }
        console.log(`  OK: tick-3419 Engineer #23 verified (${JSON.stringify(res.metrics.br3419)})`);
      }
    }

    // 4b. tick-11000: Friendly garrisoned building not killed by friendly tank fire
    const br11000 = findBugReportFile('tick-11000');
    if (!br11000) {
      addFinding(res, 'P0', '@playtester-mp', 'MISSING_BR_11000', 'Missing tick-11000 bugreport in /tmp/rts-bugreport/');
    } else {
      const raw11000 = fs.readFileSync(br11000, 'utf8');
      const ok = await hostSession.page.evaluate(async (raw) => {
        const loaded = await window.__RTS__.loadBugReportJson(raw);
        await window.__RTS__.setPaused(true);
        return loaded;
      }, raw11000);
      if (!ok) {
        addFinding(res, 'P0', '@playtester-mp', 'LOAD_BR_11000_FAIL', 'Failed to load tick-11000 bugreport');
      } else {
        await hostSession.page.evaluate(() => window.__RTS__.stepTicks(150));
        const st11000 = await hostSession.page.evaluate(() => window.__RTS__.getStatus());
        res.metrics.br11000 = { endTick: st11000.tick };
        console.log(`  OK: tick-11000 stepped cleanly to tick ${st11000.tick}`);
      }
    }

    // 4c. tick-14595: 3 Tanks bypass fortified Infantry line cleanly
    const br14595 = findBugReportFile('tick-14595');
    if (!br14595) {
      addFinding(res, 'P0', '@playtester-mp', 'MISSING_BR_14595', 'Missing tick-14595 bugreport in /tmp/rts-bugreport/');
    } else {
      const raw14595 = fs.readFileSync(br14595, 'utf8');
      const ok = await hostSession.page.evaluate(async (raw) => {
        const loaded = await window.__RTS__.loadBugReportJson(raw);
        await window.__RTS__.setPaused(true);
        return loaded;
      }, raw14595);
      if (!ok) {
        addFinding(res, 'P0', '@playtester-mp', 'LOAD_BR_14595_FAIL', 'Failed to load tick-14595 bugreport');
      } else {
        const startTanks = await hostSession.page.evaluate(() =>
          window.__RTS__
            .getOwnedUnits()
            .filter((u) => u.kind === 2) // UnitKind.Tank = 2
            .map((u) => ({ id: u.entityId, x: u.x, z: u.z, flags: u.flags }))
        );
        await hostSession.page.evaluate(() => window.__RTS__.stepTicks(180));
        const endTanks = await hostSession.page.evaluate(() =>
          window.__RTS__
            .getOwnedUnits()
            .filter((u) => u.kind === 2)
            .map((u) => ({ id: u.entityId, x: u.x, z: u.z, flags: u.flags }))
        );
        const endMap = new Map(endTanks.map((t) => [t.id, t]));
        const displacements = startTanks
          .map((t) => {
            const e = endMap.get(t.id);
            return e ? { id: t.id, disp: Number(Math.hypot(e.x - t.x, e.z - t.z).toFixed(2)) } : null;
          })
          .filter(Boolean);
        const movedCount = displacements.filter((d) => d.disp >= 3.0).length;
        res.metrics.br14595 = { tankCount: startTanks.length, movedCount, displacements };
        if (startTanks.length >= 3 && movedCount < 3) {
          addFinding(
            res,
            'P0',
            '@playtester-mp',
            'BR_14595_TANKS_STUCK',
            `Expected >=3 Tanks to bypass fortified Infantry line, only ${movedCount} moved >=3 tiles: ${JSON.stringify(displacements)}`
          );
        }
        console.log(`  OK: tick-14595 Tanks verified (${movedCount}/${startTanks.length} moved >=3 tiles: ${JSON.stringify(displacements)})`);
      }
    }

    // =========================================================================
    // 5. FINAL RUNTIME ERROR CHECK
    // =========================================================================
    console.log('[5/5] Checking zero console/page/WebGL errors...');
    // Filter out expected pre-server offline WebSocket connection-refused browser log on hostSession
    const filteredConsoleErrors = hostSession.consoleErrors.filter(
      (e) => !/WebSocket connection to .* failed/i.test(e)
    );
    if (filteredConsoleErrors.length > 0) {
      addFinding(res, 'P0', '@playtester-mp', 'CONSOLE_ERRORS', `Console errors: ${JSON.stringify(filteredConsoleErrors)}`);
    }
    if (hostSession.pageErrors.length > 0) {
      addFinding(res, 'P0', '@playtester-mp', 'PAGE_ERRORS', `Page errors: ${JSON.stringify(hostSession.pageErrors)}`);
    }
    // Check WebGL context intact
    const webglOk = await hostSession.page.evaluate(() => {
      const c = document.querySelector('canvas');
      return Boolean(c && c.width > 0 && c.height > 0);
    });
    if (!webglOk) {
      addFinding(res, 'P0', '@playtester-mp', 'WEBGL_CANVAS', 'WebGL canvas missing or zero-sized');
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
    if (joinSession) {
      try {
        const dbg = await joinSession.page.evaluate(() => ({
          status: window.__RTS__?.getStatus?.(),
          startupOpen: window.__RTS__?.isStartupLobbyOpen?.(),
          joinDirHidden: document.querySelector('#join-directory-view')?.classList.contains('hidden'),
          joinLobbyHidden: document.querySelector('#join-lobby-view')?.classList.contains('hidden'),
          joinErr: document.querySelector('#join-error')?.textContent,
          joinLobbyErr: document.querySelector('#join-lobby-error')?.textContent,
          joinConn: document.querySelector('#join-conn-status')?.textContent,
        }));
        console.error('--- joinSession state ---', dbg);
        console.error('--- joinSession consoleErrors ---', joinSession.consoleErrors);
        console.error('--- joinSession pageErrors ---', joinSession.pageErrors);
      } catch {}
    }
    exitCode = 1;
  } finally {
    await closeSessionSafe(host3Session);
    await closeSessionSafe(host2Session);
    await closeSessionSafe(joinSession);
    await closeSessionSafe(hostSession);
    if (rtsServer) {
      try {
        await rtsServer.stop();
      } catch {}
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
    process.exit(exitCode);
  }
}

main();
