// Slices for the lobby, the F9 bug report dialog and rejoining a multiplayer match.
import fs from 'node:fs';
import path from 'node:path';
import { BuildingKind } from '../lib/generated/enums.mjs';
import { createInstrumentedPage } from '../lib/browser.mjs';
import { addFinding, checkRuntimeErrors, stepAndRender } from '../lib/checks.mjs';
import { saveScreenshot } from '../lib/filmstrip.mjs';
import { startRtsServer } from '../lib/server.mjs';

const POLL = { polling: 150, timeout: 25000 };
/** For what has to wait for the first frame of a map, which can take most of a minute in software. */
const FIRST_FRAME_POLL = { polling: 150, timeout: 120000 };
const HD = { width: 1920, height: 1080 };

function expectThat(result, ok, code, message, details) {
  if (!ok) {
    const suffix = details === undefined ? '' : `: ${JSON.stringify(details)}`;
    addFinding(result, 'P0', '@web-frontend', code, message + suffix);
  }
}

/** Call before opening a multiplayer tab, which connects at once to the address it has. */
export const setServerAddress = (page, server) =>
  page.evaluate((address) => {
    const el = document.querySelector('#host-server-input');
    el.value = address;
    el.dispatchEvent(new Event('input'));
  }, `ws://127.0.0.1:${server.port}`);

async function capture(session, result, outDir, name) {
  const file = path.join(outDir, name);
  saveScreenshot(await session.page.screenshot({ type: 'png', timeout: 60000 }), file);
  result.screenshots.push(file);
}

/** The open dialog must fit the window, and its controls must fit the dialog. */
async function checkDialogFits(session, result, label) {
  const audit = await session.page.evaluate(() => {
    const card = document.querySelector('.modal-backdrop:not(.hidden) .modal-card');
    if (!card) return { missing: true };
    const r = card.getBoundingClientRect();
    const outside = (a, b, slack) =>
      a.left < b.left - slack || a.top < b.top - slack || a.right > b.right + slack || a.bottom > b.bottom + slack;
    const win = { left: 0, top: 0, right: window.innerWidth, bottom: window.innerHeight };
    return {
      outsideWindow: outside(r, win, 1),
      scrolls: card.scrollHeight > card.clientHeight + 4 || card.scrollWidth > card.clientWidth + 4,
      clipped: Array.from(card.querySelectorAll('button, select, input, textarea'))
        .filter((el) => {
          const c = el.getBoundingClientRect();
          return c.width > 0 && c.height > 0 && outside(c, r, 2);
        })
        .map((el) => el.id || el.className),
    };
  });
  const ok = !audit.missing && !audit.outsideWindow && !audit.scrolls && audit.clipped.length === 0;
  expectThat(result, ok, 'DIALOG_LAYOUT', `Dialog missing or does not fit (${label})`, audit);
}

const optionValues = (page, selector) =>
  page.evaluate((s) => Array.from(document.querySelectorAll(`${s} option`), (o) => o.value), selector);

const readStatus = (page) => page.evaluate(() => window.__RTS__.getStatus());

/** Every bot can be picked, and the picked bots are the ones that play. */
export async function runLobbyAiPicker({ session, outDir, result }) {
  const { page } = session;
  const catalog = await page.evaluate(() => window.__RTS__.getAiCatalog().map((bot) => bot.id));
  expectThat(result, catalog.length > 1, 'AI_CATALOG_EMPTY', 'AI catalog has no choices', catalog);
  const single = await optionValues(page, '#sk-opponent-ai');
  expectThat(
    result,
    catalog.every((id) => single.includes(id)),
    'AI_OPTIONS_MISSING',
    'Opponent list lacks some catalog bots',
    { catalog, single }
  );

  for (const [preset, slots] of [['1v1', 0], ['1v1v1v1', 3], ['2v2', 3], ['4v4', 7], ['benchmark', 0]]) {
    await page.selectOption('#sk-preset', preset);
    await session.waitFrames(2);
    const count = await page.evaluate(() => {
      const roster = document.querySelector('#sk-roster-wrap');
      return roster.classList.contains('hidden') ? 0 : roster.querySelectorAll('.ai-slot-select').length;
    });
    expectThat(result, count === slots, 'AI_SLOT_COUNT', `${preset} should show ${slots} AI slots`, count);
    await checkDialogFits(session, result, preset);
  }
  await page.selectOption('#sk-preset', '4v4');
  await capture(session, result, outDir, 'lobby_4v4.png');

  const launch = async (expected) => {
    await page.click('#sk-launch');
    await page.waitForFunction(() => !window.__RTS__.isStartupLobbyOpen(), null, POLL);
    await session.waitFrames(6);
    await page.evaluate(() => window.__RTS__.setPaused(true));
    const active = await page.evaluate(() =>
      Object.fromEntries(window.__RTS__.getActiveBotProfiles().map((b) => [b.player_id, b.profile_id]))
    );
    const same = JSON.stringify(active) === JSON.stringify(expected);
    expectThat(result, same, 'WRONG_BOTS', `Expected bots ${JSON.stringify(expected)}`, active);
  };

  const [botA, botB] = catalog.slice(-2);
  const botC = catalog[0];
  await page.selectOption('#sk-preset', '1v1');
  await page.selectOption('#sk-opponent-ai', botA);
  await launch({ 1: botA });

  // No bot may drive the human's side.
  const owned = () =>
    page.evaluate(() => window.__RTS__.getOwnedUnits().map((u) => [u.entityId, u.x.toFixed(1), u.z.toFixed(1)]));
  const before = await owned();
  await stepAndRender(session, 120, result);
  const after = await owned();
  const still = before.length > 0 && JSON.stringify(before) === JSON.stringify(after);
  expectThat(result, still, 'HUMAN_UNITS_MOVED', 'Human units moved without orders', { before, after });

  await page.click('#btn-lobby');
  await page.selectOption('#sk-preset', '2v2');
  const roster = { 1: botA, 2: botB, 3: botC };
  for (const [player, bot] of Object.entries(roster)) {
    await page.selectOption(`.ai-slot-select[data-player-id="${player}"]`, bot);
  }
  await launch(roster);

  await page.setViewportSize(HD);
  await page.click('#btn-lobby');
  await page.selectOption('#sk-preset', '4v4');
  await session.waitFrames(2);
  await checkDialogFits(session, result, '4v4 at 1080p');
}

/** Loading a bug report from the lobby, including a bad file and the same file twice. */
export async function runLobbyBugReport({ session, outDir, result }) {
  const { page } = session;
  const report = await page.evaluate(async () => {
    await window.__RTS__.loadScenario('heli_reload_micro');
    await window.__RTS__.setPaused(true);
    await window.__RTS__.stepTicks(50);
    return { tick: window.__RTS__.getStatus().tick, json: await window.__RTS__.exportBugReportJson('Lobby load check') };
  });
  const good = path.join(outDir, 'lobby_load.oabug.json');
  const bad = path.join(outDir, 'lobby_load_invalid.oabug.json');
  fs.writeFileSync(good, report.json);
  fs.writeFileSync(bad, '{"format":"ochre-alert-bug-report","version":1,"broken":true}');

  await page.evaluate(() => window.__RTS__.openLobby('skirmish'));
  const input = page.locator('#lobby-bugreport-file');
  await input.setInputFiles(bad);
  const showedError = await page
    .waitForSelector('#lobby-bugreport-error:not(.hidden)', { timeout: 5000 })
    .then((el) => el.textContent())
    .catch(() => '');
  expectThat(result, Boolean(showedError?.trim()), 'NO_LOAD_ERROR', 'An invalid report showed no error');
  await checkDialogFits(session, result, 'load error');
  await capture(session, result, outDir, 'lobby_load_error.png');

  for (const attempt of ['first', 'second']) {
    // Move on, so that loading is what brings back the reported tick.
    await page.evaluate(() => window.__RTS__.stepTicks(20));
    await page.evaluate(() => window.__RTS__.openLobby('skirmish'));
    await input.setInputFiles(good);
    // The lobby closes before the report's state is there, and the map is drawn after that.
    const isLoaded = (tick) => {
      const s = window.__RTS__.getStatus();
      if (!document.querySelector('#match-loading.hidden')) return false;
      return s.tick === tick && s.isPaused && !document.querySelector('.modal-backdrop:not(.hidden) #lobby-close');
    };
    await page.waitForFunction(isLoaded, report.tick, POLL).catch(() => {});
    const st = await readStatus(page);
    const ok = st.tick === report.tick && st.isPaused;
    expectThat(result, ok, 'REPORT_NOT_LOADED', `The ${attempt} load should pause at tick ${report.tick}`, {
      tick: st.tick,
      paused: st.isPaused,
    });
  }
}

/** F9: the game freezes, typing stays in the dialog, and closing restores the pause state. */
export async function runBugReportDialog({ session, outDir, result }) {
  const { page } = session;
  const read = () =>
    page.evaluate(() => {
      const s = window.__RTS__.getStatus();
      return {
        open: window.__RTS__.isBugReportModalOpen(),
        paused: window.__RTS__.isPaused(),
        audioPaused: window.__RTS__.isAudioPaused(),
        frozen: [s.tick, window.__RTS__.getAnimationTimeSec(), s.cameraTargetX, s.cameraTargetZ, s.frustumHalfH],
        selected: window.__RTS__.getSelectedSummary().unitCount,
        help: window.__RTS__.isHelpOpen(),
        focus: document.activeElement?.id ?? null,
        text: document.getElementById('bug-report-description')?.value ?? '',
      };
    });
  const waitOpen = (open) =>
    page.waitForFunction((o) => window.__RTS__.isBugReportModalOpen() === o, open, { polling: 50, timeout: 10000 });
  const openDialog = async () => {
    await page.keyboard.press('F9');
    await waitOpen(true);
    await page.waitForTimeout(150);
  };
  const saveWith = async (action) => {
    const download = page.waitForEvent('download', { timeout: 10000 });
    await action();
    const file = path.join(outDir, (await download).suggestedFilename());
    await (await download).saveAs(file);
    await waitOpen(false);
    await page.waitForTimeout(150);
    return fs.readFileSync(file, 'utf8');
  };

  await page.evaluate(async () => {
    await window.__RTS__.loadScenario('heli_reload_micro');
    await window.__RTS__.selectOwnedUnits();
    await window.__RTS__.setPaused(false);
  });
  await page.mouse.click(640, 360);
  await session.waitFrames(3);

  await openDialog();
  const opened = await read();
  expectThat(result, opened.paused && opened.audioPaused, 'F9_NOT_PAUSED', 'F9 did not pause game and audio', opened);
  expectThat(result, opened.focus === 'bug-report-description', 'F9_NOT_FOCUSED', 'Text box is not focused', opened.focus);
  await checkDialogFits(session, result, 'F9 dialog');
  await capture(session, result, outDir, 'bug_report_dialog.png');

  const text = 'Hotkeys p x z r h w a s d 1 ? must stay in the text box';
  await page.keyboard.type(text, { delay: 15 });
  await page.waitForTimeout(500);
  const typed = await read();
  expectThat(result, typed.text === text, 'F9_TEXT_LOST', 'Typed text differs', typed.text);
  const unchanged =
    typed.paused &&
    !typed.help &&
    typed.selected === opened.selected &&
    JSON.stringify(typed.frozen) === JSON.stringify(opened.frozen);
  expectThat(result, unchanged, 'F9_KEYS_LEAKED', 'Typing changed the game', { opened, typed });

  const json = await saveWith(() => page.keyboard.press('Control+Enter'));
  const saved = await read();
  expectThat(result, !saved.paused && !saved.audioPaused, 'F9_NOT_RESUMED', 'Game did not resume after saving', saved);

  const report = JSON.parse(json);
  const png = Buffer.from((report.screenshot_png_b64 ?? '').replace(/^data:image\/png;base64,/, ''), 'base64');
  const contents = {
    description: report.description === text,
    commit: Boolean(report.git_commit),
    screenshot: png.length > 5000 && png.subarray(1, 4).toString() === 'PNG',
    state: (report.current_state_b64?.length ?? 0) > 1000,
    camera: Boolean(report.client_meta?.camera),
    selection: Boolean(report.client_meta?.selection),
    errors: Array.isArray(report.client_meta?.recent_errors),
  };
  expectThat(result, Object.values(contents).every(Boolean), 'REPORT_INCOMPLETE', 'Saved report lacks data', contents);
  const reloaded = await page.evaluate((raw) => window.__RTS__.loadBugReportJson(raw), json);
  expectThat(result, reloaded !== false, 'REPORT_RELOAD', 'Saved report does not load');

  for (const paused of [false, true]) {
    await page.evaluate((p) => window.__RTS__.setPaused(p), paused);
    await openDialog();
    await page.keyboard.press('Escape');
    await waitOpen(false);
    const cancelled = await read();
    expectThat(result, cancelled.paused === paused, 'F9_CANCEL_PAUSE', `Cancel should leave paused=${paused}`);
  }
  await openDialog();
  await saveWith(() => page.getByRole('button', { name: /Save Bug Report/i }).click());
  expectThat(result, (await read()).paused, 'F9_SAVE_PAUSE', 'Saving while paused should stay paused');

  await page.setViewportSize(HD);
  await openDialog();
  await checkDialogFits(session, result, 'F9 dialog at 1080p');
}

/** Host and join through the lobby, then rejoin after a page reload and after a dropped connection. */
export async function runMpRejoin({ session: joiner, browser, previewUrl, outDir, result }) {
  const matchName = 'Rejoin Ops';
  const server = await startRtsServer();
  let host = null;
  try {
    const useServer = (page) => setServerAddress(page, server);
    const inMatch = (page, afterTick) =>
      page.waitForFunction(
        (minTick) => {
          const s = window.__RTS__?.getStatus?.();
          return s && !window.__RTS__.isStartupLobbyOpen() && s.netPhase === 'IN_MATCH' && s.tick > minTick && s.ownedUnitCount > 0;
        },
        afterTick,
        FIRST_FRAME_POLL
      );
    // Pages rendered in software starve each other, above all while one loads, so keep them small.
    const FULL = joiner.page.viewportSize();
    const MEDIUM = { width: 640, height: 360 };
    const SMALL = { width: 160, height: 90 };
    const identity = async () => {
      const s = await readStatus(joiner.page);
      return { player: s.localPlayerId, team: s.localTeamId };
    };

    await joiner.page.setViewportSize(MEDIUM);
    host = await createInstrumentedPage(browser, previewUrl, MEDIUM);
    await useServer(host.page);
    await host.page.click('button[data-tab="host"]');
    await host.page.waitForSelector('#host-create-btn:not([disabled])');
    await host.page.fill('#host-match-name', matchName);
    await host.page.fill('#host-max-players', '2');
    await host.page.click('#host-create-btn');
    await host.page.waitForSelector('#host-lobby-view:not(.hidden)');

    const { page } = joiner;
    await useServer(page);
    await page.click('button[data-tab="join"]');
    await page.locator('#join-lobby-list .mp-directory-row', { hasText: matchName }).locator('.mp-join-row-btn').click();
    await page.waitForSelector('#join-slot-list .mp-slot-row-self');
    await host.page.click('#host-start-btn');
    await Promise.all([host.page.setViewportSize(SMALL), page.setViewportSize(SMALL)]);
    await Promise.all([inMatch(host.page, 3), inMatch(page, 3)]);
    const original = await identity();
    const tickBeforeReload = (await readStatus(page)).tick;

    await page.reload({ waitUntil: 'domcontentloaded' });
    await page.waitForFunction(
      (name) => document.querySelector('#lobby-rejoin-banner:not(.hidden) #lobby-rejoin-btn')?.textContent?.includes(name),
      matchName,
      FIRST_FRAME_POLL
    );
    await page.setViewportSize(FULL);
    await capture(joiner, result, outDir, 'rejoin_banner.png');
    await page.click('button[data-tab="join"]');
    const row = page.locator('#join-lobby-list .mp-directory-row-rejoin', { hasText: matchName });
    await row.locator('.mp-rejoin-row-btn').click();
    await page.setViewportSize(SMALL);
    await inMatch(page, tickBeforeReload);
    const rejoined = await identity();
    const same = (a) => JSON.stringify(a) === JSON.stringify(original);
    expectThat(result, same(rejoined), 'REJOIN_IDENTITY', 'Rejoined as someone else', { original, rejoined });

    // The rejoined player must still be in control.
    const unit = await page.evaluate(() => {
      const u = window.__RTS__.getOwnedUnits()[0];
      window.__RTS__.selectOwnedUnits();
      window.__RTS__.issueMoveSelected(u.x + (u.x > 128 ? -8 : 8), u.z + (u.z > 128 ? -6 : 6));
      return { ...u, tick: window.__RTS__.getStatus().tick };
    });
    // Counted in ticks, since a single frame may take longer than the whole walk.
    const outcome = await page.waitForFunction(
      (u) => {
        const now = window.__RTS__.getOwnedUnits().find((x) => x.entityId === u.entityId);
        if (now && Math.hypot(now.x - u.x, now.z - u.z) >= 1.2) return 'moved';
        return window.__RTS__.getStatus().tick > u.tick + 400 ? 'ignored' : null;
      },
      unit,
      FIRST_FRAME_POLL
    );
    const moved = (await outcome.jsonValue()) === 'moved';
    expectThat(result, moved, 'REJOIN_NO_CONTROL', 'The unit ignored a move order after rejoining');

    // The client only has the map and the buildings that the server tells it about.
    const site = await page.evaluate(
      async ({ kind, build }) => {
        const rts = window.__RTS__;
        const base = rts.getOwnedUnits()[0];
        const edgeIsFree = await rts.canPlaceBuilding(0, 0, kind);
        for (let r = 5; r <= 30; r += 3) {
          for (const [dx, dz] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
            const [x, z] = [Math.round(base.x + dx * r), Math.round(base.z + dz * r)];
            if (!(await rts.canPlaceBuilding(x, z, kind))) continue;
            rts.selectOwnedUnits();
            rts[build](kind, x, z);
            return { x, z, kind, edgeIsFree };
          }
        }
        return { edgeIsFree };
      },
      { kind: BuildingKind.Barracks, build: 'issueBuildOrder' }
    );
    const isBuilt = await page
      .waitForFunction(() => window.__RTS__.getOwnedBuildings().length > 0, null, POLL)
      .then(() => true)
      .catch(() => false);
    const freeAfterwards = isBuilt && (await page.evaluate((s) => window.__RTS__.canPlaceBuilding(s.x, s.z, s.kind), site));
    const placementOk = !site.edgeIsFree && isBuilt && !freeAfterwards;
    expectThat(result, placementOk, 'MP_PLACEMENT', 'Unexpected placement answers', { site, isBuilt, freeAfterwards });

    // With no other human left, a dropped connection must recover by itself.
    checkRuntimeErrors(host, result);
    await host.close();
    host = null;
    const tickBeforeDrop = (await readStatus(page)).tick;
    await page.evaluate(() => window.__RTS__.simulateDisconnect());
    await page.waitForSelector('#reconnect-banner:not(.hidden)', { timeout: 8000 });
    await page.waitForFunction(() => document.querySelector('#reconnect-banner').classList.contains('hidden'), null, POLL);
    await inMatch(page, tickBeforeDrop + 5);
    const reconnected = await identity();
    expectThat(result, same(reconnected), 'RECONNECT_IDENTITY', 'Reconnected as someone else', { original, reconnected });
    await page.setViewportSize(FULL);
    await joiner.waitFrames(3);
    await capture(joiner, result, outDir, 'reconnected.png');
  } finally {
    await host?.close();
    await server.stop();
  }
}

/** Without the simulation the game can't run, and must say so instead of showing a blank page. */
export async function runLoadFailure({ session, previewUrl, outDir, result }) {
  const { page } = session;
  await page.route('**/*.wasm', (route) => route.abort());
  await page.goto(previewUrl, { waitUntil: 'domcontentloaded' });
  await page.waitForSelector('#load-failure', POLL);
  const reason = await page.textContent('#load-failure-reason');
  expectThat(result, reason.trim() !== '', 'NO_FAILURE_REASON', 'The failure screen gives no reason');
  await checkDialogFits(session, result, 'load failure');
  await capture(session, result, outDir, 'load_failure.png');

  await page.unroute('**/*.wasm');
  // The blocked requests and the failed start are what this slice is about.
  for (const log of [session.consoleErrors, session.pageErrors, session.failedRequests]) log.length = 0;
  await page.click('#load-failure-reload');
  await page.waitForFunction(() => Boolean(window.__RTS__?.isStartupLobbyOpen()), null, POLL);
}
