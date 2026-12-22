// Moves through every kind of match and checks what each switch leaves behind. The game runs the
// simulation in a worker, or on the main thread where the page isn't cross-origin isolated.
import { createInstrumentedPage } from '../lib/browser.mjs';
import { addFinding, checkRuntimeErrors } from '../lib/checks.mjs';
import { BuildingKind, UnitFlags } from '../lib/generated/enums.mjs';
import { startRtsServer } from '../lib/server.mjs';

const SMALL = { width: 320, height: 180 }; // Software rendering is slow.

/** What the player would notice about the current mode. */
const readMode = (page) =>
  page.evaluate(async () => {
    const s = window.__RTS__.getStatus();
    const meta = JSON.parse(await window.__RTS__.exportBugReportJson('', '')).client_meta;
    return {
      source: s.dataSource,
      demo: s.isDemoMode,
      paused: s.isPaused,
      player: s.localPlayerId,
      map: [s.mapWidth, s.mapHeight],
      net: s.netPhase,
      fow: s.fowEnabled,
      omniscient: meta.ui.omniscientView,
      lobby: meta.ui.lobbyOpen,
      bots: meta.activeBotProfiles.length,
      savedSession: Object.keys(localStorage).some((k) => /mp.*session/i.test(k)),
    };
  });

async function exerciseModes(page, result, source) {
  const check = (ok, code, message, details) => {
    if (!ok) addFinding(result, 'P0', '@web-frontend', code, `${source}: ${message}: ${JSON.stringify(details)}`);
  };
  const local = { source, demo: false, paused: false, player: 0, net: 'DISCONNECTED', lobby: false, savedSession: false };
  const expectMode = async (label, expected) => {
    const mode = await readMode(page);
    const wrong = Object.keys(expected).filter((k) => JSON.stringify(mode[k]) !== JSON.stringify(expected[k]));
    check(wrong.length === 0, 'WRONG_MODE_STATE', `after ${label}, wrong ${wrong.join(', ')}`, { mode, expected });
  };

  /** The simulation answers queries and obeys orders. */
  const checkInControl = async (label) => {
    const r = await page.evaluate(async (hiddenFlags) => {
      const rts = window.__RTS__;
      await rts.setPaused(true);
      const selected = rts.selectOwnedUnits();
      const before = rts.getOwnedUnits();
      const at = before[0];
      const to = { x: at.x + (at.x > 100 ? -12 : 12), z: at.z + (at.z > 100 ? -12 : 12) };
      await rts.stepTicks(1); // Selecting units is a command, and takes effect in the next tick.
      const slots = await rts.previewFormationSlots(to.x, to.z, to.x + 6, to.z);
      rts.issueMoveSelected(to.x, to.z);
      const tick = rts.getStatus().tick;
      const steppedTo = await rts.stepTicks(40);
      rts.getSelectedOrderChains();
      await new Promise((resolve) => setTimeout(resolve, 100));
      const after = rts.getOwnedUnits();
      const telemetry = await rts.getPathingTelemetry();
      const result = {
        selected,
        // Units that died or were garrisoned since are no longer selected.
        survivors: after.filter((u) => before.some((b) => b.entityId === u.entityId) && !(u.flags & hiddenFlags)).length,
        stillSelected: rts.getSelectedSummary().unitCount,
        slots: slots.length,
        ticks: [steppedTo - tick, rts.getStatus().tick - tick],
        moved: after.some((u) => before.some((b) => b.entityId === u.entityId && Math.hypot(u.x - b.x, u.z - b.z) > 1)),
        telemetryTick: telemetry.tick - tick,
        income: rts.getPlayerIncome(0) > 0,
        features: Object.keys(rts.getMapFeatures()).length > 0,
      };
      await rts.setPaused(false);
      return result;
    }, UnitFlags.Garrisoned | UnitFlags.Docked);
    const ok =
      r.selected > 0 &&
      r.survivors > 0 &&
      r.stillSelected === r.survivors &&
      r.slots === r.selected * 2 &&
      r.ticks.every((t) => t === 40) &&
      r.telemetryTick === 40 &&
      r.moved &&
      r.income &&
      r.features;
    check(ok, 'NOT_IN_CONTROL', `after ${label}, the simulation does not respond properly`, r);
  };

  await page.evaluate(() => window.__RTS__.startSkirmish(11, 4, 2, undefined, 192, 192));
  const skirmish = { ...local, map: [192, 192], fow: true, omniscient: false, bots: 3 };
  await expectMode('a skirmish', skirmish);
  await checkInControl('a skirmish');

  // Building placement: the base itself is taken, and somewhere near it is free.
  const placement = await page.evaluate(async (kind) => {
    const rts = window.__RTS__;
    const base = rts.getOwnedBuildings()[0] ?? rts.getOwnedUnits()[0];
    const ask = async (x, z) => {
      rts.canPlaceBuilding(x, z, kind);
      await new Promise((resolve) => setTimeout(resolve, 60)); // The worker answers later.
      return rts.canPlaceBuilding(x, z, kind);
    };
    const out = { edge: await ask(0, 0), free: 0, blocked: 0 };
    for (let r = 6; r <= 30; r += 6) {
      for (const [dx, dz] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
        if (await ask(Math.round(base.x + dx * r), Math.round(base.z + dz * r))) out.free++;
        else out.blocked++;
      }
    }
    return out;
  }, BuildingKind.Barracks);
  check(!placement.edge && placement.free > 0, 'PLACEMENT', 'unexpected placement answers', placement);

  const saved = await page.evaluate(async () => {
    const rts = window.__RTS__;
    await rts.setPaused(true);
    const tick = rts.getStatus().tick;
    return { tick, bytes: await rts.saveCheckpoint(), report: await rts.exportBugReportJson('modes', '') };
  });
  await page.evaluate(() => window.__RTS__.startBenchmarkDemo(7, 300));
  await expectMode('the benchmark', { ...local, demo: true, fow: false, omniscient: true, bots: 0 });

  const loadedTick = await page.evaluate(async (bytes) => {
    if (!(await window.__RTS__.loadCheckpoint(bytes))) return -1;
    return window.__RTS__.getStatus().tick;
  }, saved.bytes);
  check(loadedTick >= saved.tick && loadedTick < saved.tick + 60, 'CHECKPOINT_TICK', 'checkpoint is at the wrong tick', { loadedTick, saved: saved.tick });
  await expectMode('a checkpoint', skirmish);
  await checkInControl('a checkpoint');

  await page.evaluate(() => window.__RTS__.loadScenario('bridge_pathing'));
  await expectMode('a scenario', { ...local, fow: true, omniscient: false });
  await checkInControl('a scenario');

  await page.evaluate(async (json) => {
    await window.__RTS__.setPaused(true);
    await window.__RTS__.loadBugReportJson(json);
  }, saved.report);
  await expectMode('a bug report', { ...skirmish, paused: true });
  const reportTick = await page.evaluate(() => window.__RTS__.getStatus().tick);
  check(reportTick === saved.tick, 'REPORT_TICK', 'bug report is at the wrong tick', { reportTick, saved: saved.tick });
  await checkInControl('a bug report');

  const playReplay = async () => {
    await page.evaluate(() => window.__RTS__.openLobby('replay'));
    await page.evaluate(() => document.querySelector('#rp-watch-local').click());
  };
  await playReplay();
  await expectMode('starting a replay', { source: 'REPLAY', omniscient: true, lobby: false, paused: false });
  // Replays shut the simulation down, so this has to start it again.
  await page.evaluate(() => window.__RTS__.loadScenario('bridge_pathing'));
  await expectMode('a scenario from a replay', { ...local, fow: true, omniscient: false });
  await checkInControl('a scenario from a replay');

  /** Joins a new match, then calls `leave`. A server accepts one such direct match at a time. */
  const visitMatch = async (seed, leave) => {
    const server = await startRtsServer();
    try {
      await page.evaluate((url) => window.__RTS__.connectMultiplayer(url), `ws://127.0.0.1:${server.port}`);
      await page.waitForFunction(() => window.__RTS__.getStatus().netPhase === 'LOBBY', null, { polling: 100, timeout: 15000 });
      await page.evaluate((s) => window.__RTS__.startMultiplayerMatch(s), seed);
      await page.waitForFunction(
        () => {
          const s = window.__RTS__.getStatus();
          return s.netPhase === 'IN_MATCH' && s.dataSource === 'MULTIPLAYER' && s.tick > 3 && s.ownedUnitCount > 0;
        },
        null,
        { polling: 100, timeout: 30000 }
      );
      await expectMode('joining a match', { source: 'MULTIPLAYER', omniscient: false, lobby: false, paused: false });
      const features = await page.evaluate(() => Object.keys(window.__RTS__.getMapFeatures()).length);
      check(features > 0, 'MP_TERRAIN', 'multiplayer map has no features', features);
      await leave();
    } finally {
      await server.stop();
    }
  };

  await visitMatch(21, () => page.evaluate(() => window.__RTS__.startSkirmish(12, 2, 2)));
  await expectMode('leaving a match for a skirmish', { ...local, map: [256, 256], fow: true, omniscient: false, bots: 1 });
  await checkInControl('leaving a match for a skirmish');

  // After a replay there is no simulation to take the terrain from.
  await playReplay();
  await visitMatch(22, () => page.evaluate(() => window.__RTS__.loadScenario('opening_build')));
  await expectMode('leaving a match for a scenario', { ...local, fow: true, omniscient: false });
}

export async function runModeSwitching({ session, result }) {
  await session.page.setViewportSize(SMALL);
  await exerciseModes(session.page, result, 'WASM_RAYON');
}

export async function runModeSwitchingMainThread({ session: idle, browser, previewUrl, result }) {
  await idle.page.setViewportSize({ width: 16, height: 16 }); // Leave the processor to the page under test.
  const session = await createInstrumentedPage(browser, previewUrl, SMALL, { isolated: false });
  try {
    await exerciseModes(session.page, result, 'WASM_LIVE');
    checkRuntimeErrors(session, result);
  } finally {
    await session.close();
  }
}
