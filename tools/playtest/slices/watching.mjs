// Orders for a building that isn't finished, and what those who only watch can select.
import fs from 'node:fs';
import path from 'node:path';
import {
  BuildingKind,
  UnitFlags,
  UnitKind,
  addFinding,
  projectWorld,
  realClickScreen,
  setPaused,
  stepAndRender,
} from '../lib/checks.mjs';
import { startRtsServer } from '../lib/server.mjs';

const checker = (result) => (ok, code, message, details) => {
  if (!ok) addFinding(result, 'P0', '@web-frontend', code, `${message}: ${JSON.stringify(details)}`);
};

/** The texts of the selection panel, and the labels of the command bar. */
const readPanel = (page) =>
  page.evaluate(() => ({
    pills: [...document.querySelectorAll('.unit-pill')].map((e) => e.textContent),
    buttons: [...document.querySelectorAll('.cmd-btn[data-action]')]
      .filter((e) => e.offsetParent !== null)
      .map((e) => e.dataset.action),
  }));

async function screenshot(page, outDir, name, result) {
  const file = path.join(outDir, name);
  fs.writeFileSync(file, await page.screenshot({ type: 'png' }));
  result.screenshots.push(file);
}

export async function runQueueEarly({ session, outDir, result }) {
  const { page } = session;
  const check = checker(result);
  await page.evaluate(() => window.__RTS__.loadScenario('opening_build'));
  await setPaused(session, true);
  const site = await page.evaluate(async (kinds) => {
    const rts = window.__RTS__;
    const engineer = rts.getOwnedUnits().find((u) => u.kind === kinds.engineer);
    rts.selectOwnedUnits();
    for (let r = 6; r <= 14; r += 2) {
      for (const [dx, dz] of [[1, 0], [0, 1], [-1, 0], [0, -1]]) {
        const [x, z] = [Math.round(engineer.x + dx * r), Math.round(engineer.z + dz * r)];
        if (!(await rts.canPlaceBuilding(x, z, kinds.barracks))) continue;
        rts.issueBuildOrder(kinds.barracks, x, z);
        return { x, z };
      }
    }
    return null;
  }, { engineer: UnitKind.Engineer, barracks: BuildingKind.Barracks });
  check(site, 'NO_SITE', 'no place for a Barracks', site);

  const barracks = () => page.evaluate(() => window.__RTS__.getOwnedBuildings()[0]);
  let building;
  for (let i = 0; i < 20 && !building; i++) {
    await stepAndRender(session, 20, result);
    building = await barracks();
  }
  check(building && building.buildProgress < 0.6, 'NOT_BUILDING', 'no unfinished Barracks', building);
  if (!building) return;
  await page.evaluate(() => window.__RTS__.jumpHome());
  await session.waitFrames(30);
  const at = await projectWorld(page, building.x, 0.5, building.z);
  await realClickScreen(session, at.x, at.y);
  await page.keyboard.press('KeyZ');
  await page.keyboard.press('KeyZ');
  const rally = await projectWorld(page, building.x + 9, 0.2, building.z + 9);
  await realClickScreen(session, rally.x, rally.y, 'right');
  await stepAndRender(session, 2, result);
  const panel = await readPanel(page);
  await screenshot(page, outDir, 'queue_early.png', result);
  check(panel.pills.some((p) => p.startsWith('Constructing')), 'PANEL', 'no construction progress', panel);
  check(panel.pills.some((p) => p.startsWith('Queue (2)')), 'QUEUE', 'the queue is not shown', panel);
  check(panel.buttons.includes('train1') && !panel.buttons.includes('eject'), 'BUTTONS', 'wrong buttons', panel);

  const infantry = () =>
    page.evaluate((k) => window.__RTS__.getOwnedUnits().filter((u) => u.kind === k), UnitKind.Infantry);
  const queued = await infantry();
  check(queued.length === 0, 'TOO_EARLY', 'trained in an unfinished building', queued);
  let trained = [];
  for (let i = 0; i < 40 && trained.length < 2; i++) {
    await stepAndRender(session, 40, result);
    trained = await infantry();
  }
  await stepAndRender(session, 160, result);
  trained = await infantry();
  check(trained.length === 2, 'NOT_TRAINED', 'the queued Infantry never came', trained);
  const isAtRally = (u) => Math.hypot(u.x - building.x - 9, u.z - building.z - 9) < 5;
  check(trained.every(isAtRally), 'RALLY', 'not at the rally point', { building, trained });
}

/** Clicks things of every owner, and tries to order them around. */
async function inspect(session, name, outDir, result) {
  const { page } = session;
  const check = checker(result);
  const sample = () => page.evaluate(() => window.__RTS__.getVisibleEntitiesSample(500));
  const hidden = UnitFlags.Garrisoned | UnitFlags.Docked;
  // The sample has only what is on the screen.
  const zoomTo = async (...args) => {
    await page.evaluate((a) => window.__RTS__.setZoom(...a), args);
    await session.waitFrames(3);
  };
  await zoomTo(150, 128, 128);
  const { units } = await sample();
  for (const team of [0, 1]) {
    const candidates = units.filter((u) => u.team === team && !(u.flags & hidden));
    const unit = candidates.find((u) => !(u.flags & UnitFlags.Moving)) ?? candidates[0];
    check(unit, 'NO_UNIT', `${name}: no unit of team ${team}`, units.length);
    if (!unit) continue;
    await zoomTo(14, unit.x, unit.z);
    // It may walk on before the click arrives.
    let at;
    let picked;
    for (let attempt = 0; attempt < 8 && picked?.entityIds[0] !== unit.entityId; attempt++) {
      const now = (await sample()).units.find((u) => u.entityId === unit.entityId) ?? unit;
      at = { x: now.sx, y: now.sy };
      await page.mouse.click(at.x, at.y);
      await session.waitFrames(1);
      picked = await page.evaluate(() => window.__RTS__.getSelectedSummary());
      if (picked.entityIds[0] !== unit.entityId) await zoomTo(14, now.x, now.z);
    }
    await session.waitFrames(4);
    const panel = await readPanel(page);
    check(picked.entityIds[0] === unit.entityId, 'NOT_SELECTED', `${name}: cannot select a unit of team ${team}`, { at, picked });
    check(panel.pills.includes(`Team ${team + 1}`), 'PANEL', `${name}: wrong panel`, panel);
    check(panel.buttons.length === 0, 'BUTTONS', `${name}: shows orders`, panel);
    await realClickScreen(session, at.x + 60, at.y + 30, 'right');
    await page.keyboard.press('KeyX');
    await session.waitFrames(20);
    const after = await page.evaluate(() => ({
      orders: window.__RTS__.getSelectedOrderChains().length,
      units: window.__RTS__.getSelectedSummary().unitCount,
    }));
    check(after.orders === 0, 'ORDERED', `${name}: gave an order`, after);
    check(after.units === 1, 'SELECTION_LOST', `${name}: the selection did not last`, after);
    await screenshot(page, outDir, `watching_${name}_team${team + 1}.png`, result);
  }
}

export async function runWatching({ session, outDir, result }) {
  const { page } = session;
  await page.setViewportSize({ width: 640, height: 400 }); // Software rendering is slow.
  // Combat, so that there are units to see with marks on them.
  await page.evaluate(() => window.__RTS__.loadScenario('bridge_pathing'));
  await setPaused(session, false);
  const startTick = await page.evaluate(() => window.__RTS__.getStatus().tick);
  await page.waitForFunction((t) => window.__RTS__.getStatus().tick > t + 40, startTick, { polling: 100, timeout: 60000 });
  await session.waitFrames(5); // Each records at most one keyframe.
  await page.evaluate(() => window.__RTS__.openLobby('replay'));
  await page.evaluate(() => document.querySelector('#rp-watch-local').click());
  await session.waitFrames(5); // Until the slider has its range.
  await page.evaluate(() => {
    const slider = document.querySelector('#rp-slider');
    slider.value = slider.max;
    slider.dispatchEvent(new Event('input'));
  });
  await session.waitFrames(5);
  await inspect(session, 'replay', outDir, result);

  const server = await startRtsServer();
  try {
    await page.evaluate((url) => window.__RTS__.connectMultiplayer(url), `ws://127.0.0.1:${server.port}`);
    await page.waitForFunction(() => window.__RTS__.getStatus().netPhase === 'LOBBY', null, { polling: 100, timeout: 15000 });
    await page.evaluate(() => window.__RTS__.startMultiplayerMatch(21, 2, 4, true));
    await page.waitForFunction(
      () => {
        const s = window.__RTS__.getStatus();
        return s.dataSource === 'SPECTATOR' && s.tick > 40 && s.unitCount > 1;
      },
      null,
      { polling: 100, timeout: 30000 }
    );
    await inspect(session, 'spectator', outDir, result);
  } finally {
    await page.evaluate(() => window.__RTS__.disconnectMultiplayer());
    await server.stop();
  }
}
