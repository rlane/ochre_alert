import * as THREE from 'three';
import { expect, test, vi } from 'vitest';
import {
  BUILDING_STRIDE_WORDS,
  BuildingFlags,
  BuildingKind,
  BuildingWord,
  FowState,
  HeaderWord,
  ProjectileKind,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitWord,
  createLocalSnapshotViews,
} from '../bridge/abi';
import { FormationMemory } from '../bridge/formationMemory';
import { emptyMapFeatures } from '../bridge/mapFeatures';
import { Selection } from '../bridge/selection';
import { SimBridge } from '../bridge/simBridge';
import type { SimHost } from '../bridge/simHost';
import { TEMPERATE_BIOME } from '../renderer/biomes';
import { FowGhostTracker } from '../renderer/fowGhosts';
import { FowOverlay } from '../renderer/fowOverlay';
import { ArtilleryFlares } from '../renderer/vfx/artilleryFlares';
import { Decals } from '../renderer/vfx/decals';
import { NoisePulses } from '../renderer/vfx/noisePulses';
import { SmokePuffs } from '../renderer/vfx/smokePuffs';
import { TeamMarks } from '../renderer/vfx/teamMarks';
import { BuildingRenderer } from '../renderer/world/buildings';
import { ClientRewindHistory } from './savedUiState';

function makeSimStub() {
  const views = createLocalSnapshotViews(true);
  const sim = {
    views,
    getUnitCount: () => views.headerU32[HeaderWord.UnitCount],
    getBuildingCount: () => views.headerU32[HeaderWord.BuildingCount],
    canSelect: () => true,
    pushLocalCommand: () => true,
    findBuildingById: () => null,
  } as unknown as SimBridge;
  return { sim, views };
}

test('Selection.syncFromSnapshot restores both unit and building selection flags', () => {
  const { sim, views } = makeSimStub();
  const sel = new Selection(sim);
  views.headerU32[HeaderWord.UnitCount] = 2;
  views.unitsU32[UnitWord.EntityId] = 10;
  views.unitsU32[UnitWord.Flags] = UnitFlags.Alive | UnitFlags.Selected;
  views.unitsU32[UNIT_STRIDE_WORDS + UnitWord.EntityId] = 11;
  views.unitsU32[UNIT_STRIDE_WORDS + UnitWord.Flags] = UnitFlags.Alive;

  views.headerU32[HeaderWord.BuildingCount] = 2;
  views.buildingsU32[BuildingWord.EntityId] = 20;
  views.buildingsU32[BuildingWord.FlagsSize] = BuildingFlags.Alive | BuildingFlags.Selected;
  views.buildingsU32[BUILDING_STRIDE_WORDS + BuildingWord.EntityId] = 21;
  views.buildingsU32[BUILDING_STRIDE_WORDS + BuildingWord.FlagsSize] = BuildingFlags.Alive;

  sel.syncFromSnapshot();
  expect(sel.unitIds()).toEqual([10]);
  expect(sel.buildingIds).toEqual([20]);
});

test('FormationMemory exportState and restoreState roundtrip cleanly', () => {
  const mem = new FormationMemory();
  mem.record([1, 2, 3], 2, 1.5, 0.75);
  mem.recordDestination([1, 2, 3], 40, 50);
  const snap = mem.exportState();
  mem.clear();
  expect(mem.lookup([1, 2, 3])).toBeNull();
  mem.restoreState(snap);
  expect(mem.lookup([1, 2, 3])).toMatchObject({ depth: 2, spacingMult: 1.5, facingRad: 0.75 });
  expect(mem.lookupQueuedOrigin([1, 2, 3])).toEqual({ x: 40, z: 50 });
});

test('Decals rewindToTick and export/restore preserve exact counts', () => {
  const geo = new THREE.BoxGeometry(1, 1, 1);
  const tex = new THREE.Texture();
  const decals = new Decals(
    { rubblePile: geo, treadTrack: geo } as never,
    tex
  );
  decals.currentSimTick = 100;
  decals.addCrater(10, 0.5, 10, 3);
  decals.addRubble(20, 0.5, 20, 1);
  decals.currentSimTick = 500;
  decals.addCrater(30, 0.5, 30, 3);
  decals.addRubble(40, 0.5, 40, 1);

  const saved = decals.exportState();
  expect(decals.craterCount).toBe(2);
  expect(decals.rubbleCount).toBe(2);

  decals.rewindToTick(200);
  expect(decals.craterCount).toBe(1);
  expect(decals.rubbleCount).toBe(1);

  decals.restoreState(saved);
  expect(decals.craterCount).toBe(2);
  expect(decals.rubbleCount).toBe(2);
  geo.dispose();
  tex.dispose();
});

test('ArtilleryFlares.spawnAtAge skips past distant thump audio', () => {
  const smoke = new SmokePuffs();
  const flares = new ArtilleryFlares(smoke);
  const onThump = vi.fn();
  // Explosive flare: firstThumpSec=2.2, interval=0.5, 6 thumps total.
  // Spawning at age 3.3s skips thumps at 2.2, 2.7, 3.2 (3 thumps already heard).
  flares.spawnAtAge(50, 0, 50, 15, 3.3, false);
  flares.update(0.05, 1, () => 0, onThump);
  expect(onThump).not.toHaveBeenCalled();
  // Advancing past 3.7s triggers the 4th thump only once.
  flares.update(0.5, 1, () => 0, onThump);
  expect(onThump).toHaveBeenCalledTimes(1);
});

test('ClientRewindHistory mirrors thinning cadence and truncates cleanly', () => {
  const h = new ClientRewindHistory();
  const mk = (tick: number, ids: number[]) => ({
    tick,
    controlGroups: [{ group: 1, unitIds: ids, buildingIds: [] }],
    lastAlertPos: { x: tick, z: tick },
    formationMemory: { nextGroupId: 1, byUnitId: [], lastQueuedDest: [] },
    botThoughts: { lines: [], waiting: [], shownTexts: [] },
  });
  h.seedAnchor(mk(0, [1]));
  for (let t = 100; t <= 6200; t += 100) {
    if (h.shouldCapture(t)) h.push(mk(t, [t]));
  }
  expect(h.length).toBeLessThan(30);
  expect(h.bestAtOrBefore(0)?.controlGroups[0].unitIds).toEqual([1]);
  expect(h.bestAtOrBefore(6150)?.tick).toBe(6100);
  h.truncateAfter(600);
  expect(h.bestAtOrBefore(6200)?.tick).toBeLessThanOrEqual(600);
});

test('Decals ring wrap-around, treads, and hasRubbleNear after rewind', () => {
  const geo = new THREE.BoxGeometry(1, 1, 1);
  const tex = new THREE.Texture();
  const decals = new Decals({ rubblePile: geo, treadTrack: geo } as never, tex);

  // Fill craters past 512 capacity: 400 at tick 100, 200 at tick 500 (total 600 -> wraps 88 old).
  decals.currentSimTick = 100;
  for (let i = 0; i < 400; i++) decals.addCrater(i, 0.5, 0, 2);
  decals.currentSimTick = 500;
  for (let i = 0; i < 200; i++) decals.addCrater(i, 0.5, 5, 2);
  expect(decals.craterCount).toBe(512);

  // Fill rubble past 128 capacity: 100 at tick 100, 50 at tick 500 (total 150 -> wraps 22 old).
  decals.currentSimTick = 100;
  for (let i = 0; i < 100; i++) decals.addRubble(i * 4, 0.5, 0, 1);
  decals.currentSimTick = 500;
  for (let i = 0; i < 50; i++) decals.addRubble(i * 4, 0.5, 20, 1);
  expect(decals.rubbleCount).toBe(128);
  expect(decals.hasRubbleNear(0, 20, 1.5)).toBe(true);
  // Oldest tick-100 rubble at x=0 was evicted; x=99*4 survived.
  expect(decals.hasRubbleNear(99 * 4, 0, 1.5)).toBe(true);

  // Treads past 384 capacity.
  decals.currentSimTick = 100;
  for (let i = 0; i < 300; i++) decals.addTreadTrack(i, 0.5, 10, 0);
  decals.currentSimTick = 500;
  for (let i = 0; i < 120; i++) decals.addTreadTrack(i, 0.5, 12, 0);

  const snap = decals.exportState();
  expect(snap.craters).toHaveLength(512);
  expect(snap.rubble).toHaveLength(128);
  expect(snap.treads).toHaveLength(384);

  decals.rewindToTick(200);
  expect(decals.craterCount).toBe(312);
  expect(decals.rubbleCount).toBe(78);
  expect(decals.hasRubbleNear(0, 20, 1.5)).toBe(false);
  expect(decals.hasRubbleNear(99 * 4, 0, 1.5)).toBe(true);
  expect(decals.exportState().treads).toHaveLength(264);

  decals.restoreState(snap);
  expect(decals.craterCount).toBe(512);
  expect(decals.rubbleCount).toBe(128);
  expect(decals.hasRubbleNear(0, 20, 1.5)).toBe(true);
  expect(decals.exportState().treads).toHaveLength(384);

  geo.dispose();
  tex.dispose();
});

test('ArtilleryFlares.spawnAtAge handles smoke flares and expired ages', () => {
  const smoke = new SmokePuffs();
  const flares = new ArtilleryFlares(smoke);
  const onThump = vi.fn();

  // Expired flare must not spawn.
  flares.spawnAtAge(10, 0, 10, 6, 6.0, true);
  flares.spawnAtAge(10, 0, 10, 6, 7.2, true);
  expect(flares.all.filter((f) => f.active)).toHaveLength(0);

  // Smoke flare: firstThumpSec=1.5, interval=0.5, 4 thumps total (1.5, 2.0, 2.5, 3.0).
  // Spawning at age 2.1s skips 1.5 and 2.0 -> 2 remaining (2.5 and 3.0).
  flares.spawnAtAge(40, 0, 40, 6, 2.1, true);
  expect(flares.all.filter((f) => f.active)).toHaveLength(1);
  flares.update(0.05, 1, () => 0, onThump);
  expect(onThump).not.toHaveBeenCalled();
  flares.update(0.5, 1, () => 0, onThump);
  expect(onThump).toHaveBeenCalledTimes(1);
  expect(onThump).toHaveBeenLastCalledWith(40, 40, true);
  flares.update(0.5, 1, () => 0, onThump);
  expect(onThump).toHaveBeenCalledTimes(2);
  flares.update(0.5, 1, () => 0, onThump);
  expect(onThump).toHaveBeenCalledTimes(2);
});

test('TeamMarks and NoisePulses restore/rewind cleanly', () => {
  const marks = new TeamMarks();
  marks.addPingAtAge(10, 20, 'attack', 2.0);
  marks.addPingAtAge(30, 40, 'defend', 7.5); // expired
  expect(marks.pings).toHaveLength(1);
  expect(marks.pings[0].age).toBeCloseTo(2.0);

  marks.currentSimTick = 100;
  marks.addDrawing([1, 2, 3, 4], 0xff0000);
  marks.currentSimTick = 500;
  marks.addDrawing([5, 6, 7, 8], 0x00ff00);
  const snap = marks.exportState();
  expect(snap.drawings).toHaveLength(2);
  expect(snap.drawings.map((d) => d.simTick)).toEqual([100, 500]);

  marks.rewindToTick(200);
  expect(marks.pings).toHaveLength(0);
  expect(marks.drawings).toHaveLength(1);
  expect(marks.drawings[0].simTick).toBe(100);

  marks.restoreState(snap);
  expect(marks.drawings).toHaveLength(2);
  expect(marks.drawings[1].simTick).toBe(500);

  const noises = new NoisePulses();
  noises.spawnAtAge(10, 10, ProjectileKind.RifleTracer, 1.5); // expired
  expect(noises.count).toBe(0);
  noises.spawnAtAge(10, 10, ProjectileKind.TankShell, 0.4);
  noises.spawnAtAge(11, 10, ProjectileKind.TankShell, 0.2); // deduped within SAME_PLACE
  expect(noises.count).toBe(1);
  noises.spawnAtAge(40, 40, ProjectileKind.RifleTracer, 0.1);
  expect(noises.count).toBe(2);
});

test('FowGhostTracker exportState/restoreState preserves ghosts and live enemies', () => {
  const views = createLocalSnapshotViews(true);
  const mapW = 16;
  const mapH = 16;
  views.fowGrid.fill(FowState.Visible);
  views.headerU32[HeaderWord.UnitCount] = 1;
  views.unitsU32[UnitWord.EntityId] = 77;
  views.unitsU32[UnitWord.Flags] = UnitFlags.Alive;
  views.unitsU32[UnitWord.MetaPacked] = (1 << 8) | (1 << 16); // team 1, owner 1
  views.unitsF32[UnitWord.PosX] = 4.5;
  views.unitsF32[UnitWord.PosZ] = 4.5;

  const tracker = new FowGhostTracker();
  tracker.update(views, 1, mapW, mapH, 0, 10, true, false, false);
  // Move tile into shroud so the enemy becomes a ghost.
  views.fowGrid.fill(FowState.Shroud);
  tracker.update(views, 1, mapW, mapH, 0, 12, true, false, false);
  expect(tracker.count).toBe(1);

  // Add a second live visible enemy at (8.5, 8.5).
  views.fowGrid[8 * mapW + 8] = FowState.Visible;
  views.headerU32[HeaderWord.UnitCount] = 2;
  const b = UNIT_STRIDE_WORDS;
  views.unitsU32[b + UnitWord.EntityId] = 88;
  views.unitsU32[b + UnitWord.Flags] = UnitFlags.Alive;
  views.unitsU32[b + UnitWord.MetaPacked] = (1 << 8) | (1 << 16);
  views.unitsF32[b + UnitWord.PosX] = 8.5;
  views.unitsF32[b + UnitWord.PosZ] = 8.5;
  tracker.update(views, 2, mapW, mapH, 0, 14, true, false, false);

  const saved = tracker.exportState();
  expect(saved.ghosts.map((g) => g.unitId)).toEqual([77]);
  expect(saved.liveVisibleEnemies.map((r) => r.unitId)).toEqual([88]);

  tracker.clear();
  expect(tracker.count).toBe(0);
  tracker.restoreState(saved);
  expect(tracker.count).toBe(1);
  expect(tracker.getGhosts().get(77)?.lastSeenSimTimeSec).toBe(10);

  // Hiding tile (8, 8) immediately turns restored live enemy 88 into a ghost!
  views.fowGrid[8 * mapW + 8] = FowState.Shroud;
  tracker.update(views, 2, mapW, mapH, 0, 15, true, false, false);
  expect(tracker.count).toBe(2);
  expect(tracker.getGhosts().has(88)).toBe(true);
});

test('FowOverlay.invalidate forces full recomputation back to unexplored', () => {
  const size = 8;
  const heights = new Float32Array(size * size);
  const overlay = new FowOverlay(size, size, heights);
  const fow = new Uint8Array(size * size).fill(FowState.Visible);
  overlay.sync(fow, false);
  expect(overlay.mesh.visible).toBe(false);

  fow.fill(FowState.Unexplored);
  overlay.invalidate();
  overlay.sync(fow, false);
  expect(overlay.mesh.visible).toBe(true);
  const tex = (overlay as unknown as { fogAlpha: Uint8Array }).fogAlpha;
  expect(tex[0]).toBe(255);
  overlay.dispose();
});

test('BuildingRenderer.syncAfterRestore avoids false collapse and derrick capture SFX', () => {
  const { sim, views } = makeSimStub();
  const simExt = sim as unknown as SimBridge & {
    localTeamId: number;
    selection: { hasBuilding: (id: number) => boolean };
    getMapFeatures: () => ReturnType<typeof emptyMapFeatures>;
    getMapWidth: () => number;
    getMapHeight: () => number;
  };
  simExt.localTeamId = 0;
  simExt.selection = { hasBuilding: () => false } as unknown as Selection;
  simExt.getMapFeatures = () => emptyMapFeatures();
  simExt.getMapWidth = () => 32;
  simExt.getMapHeight = () => 32;

  const writeBldg = (
    idx: number,
    id: number,
    kind: BuildingKind,
    team: number,
    x: number,
    z: number
  ) => {
    const base = idx * BUILDING_STRIDE_WORDS;
    views.buildingsU32[base + BuildingWord.EntityId] = id;
    views.buildingsU32[base + BuildingWord.MetaPacked] = kind | (team << 8) | (team << 16);
    views.buildingsU32[base + BuildingWord.FlagsSize] = BuildingFlags.Alive;
    views.buildingsF32[base + BuildingWord.PosX] = x;
    views.buildingsF32[base + BuildingWord.PosZ] = z;
    views.buildingsF32[base + BuildingWord.HpRatio] = 1.0;
  };

  // Frame 1: Barracks (id 10) + Team 1 OilDerrick (id 20)
  views.headerU32[HeaderWord.BuildingCount] = 2;
  writeBldg(0, 10, BuildingKind.Barracks, 0, 8, 8);
  writeBldg(1, 20, BuildingKind.OilDerrick, 1, 12, 12);

  const spawnExplosion = vi.fn();
  const addRubble = vi.fn();
  const playWorld = vi.fn();
  const context = {
    sim: simExt,
    frame: {
      number: 1,
      seconds: 1,
      zoom: 20,
      isMuted: false,
      showWorld: true,
      showIcons: false,
      isVisible: () => true,
      isExplored: () => true,
      isOnScreen: () => true,
      isTurnOf: () => false,
    },
    vfx: {
      spawnExplosion,
      spawnDamageFire: vi.fn(),
      decals: { hasRubbleNear: () => false, addRubble },
      smoke: { spawn: vi.fn() },
    },
    sfx: { playWorld },
    icons: { add: vi.fn(), addBracket: vi.fn() },
    rings: { addSelection: vi.fn() },
    controlGroupOf: () => 0,
  };
  const geo = new THREE.BoxGeometry(1, 1, 1);
  const mat = new THREE.MeshBasicMaterial();
  const renderer = new BuildingRenderer(
    context as never,
    { placeCrater: () => ({ y: 0, nx: 0, ny: 1, nz: 0 }) } as never,
    {
      barracks: geo,
      factory: geo,
      helipad: geo,
      oilDerrick: geo,
      oilPumpjackBeam: geo,
      rubblePile: geo,
      garrisonFlag: geo,
    } as never,
    { team: mat, neutral: mat, civilian: mat } as never,
    TEMPERATE_BIOME
  );

  renderer.update();
  expect(spawnExplosion).not.toHaveBeenCalled();
  expect(playWorld).not.toHaveBeenCalled();

  // Rewind removes Barracks (id 10) and reverts OilDerrick (id 20) back to Team 0.
  views.headerU32[HeaderWord.BuildingCount] = 1;
  writeBldg(0, 20, BuildingKind.OilDerrick, 0, 12, 12);
  context.frame.number = 2;
  renderer.syncAfterRestore(simExt, context.frame.number);
  renderer.update();

  expect(spawnExplosion).not.toHaveBeenCalled();
  expect(addRubble).not.toHaveBeenCalled();
  expect(playWorld).not.toHaveBeenCalled();
  geo.dispose();
  mat.dispose();
});

test('SimBridge toggles host.setIgnoreTicks around loadGame and rewindTicks', async () => {
  const bridge = new SimBridge();
  const calls: string[] = [];
  const syncJson = JSON.stringify({
    tick: 100,
    winnerTeam: null,
    paused: true,
    canRewind: false,
    buildingQueues: [],
    buildingRallyPoints: [],
    activeFlares: [],
    activePings: [],
    recentNoises: [],
  });
  let failNext = false;
  const mockHost = {
    setIgnoreTicks: (ignore: boolean) => calls.push(`ignore:${ignore}`),
    syncPaused: () => calls.push('syncPaused'),
    request: (kind: string) => {
      calls.push(`req:${kind}`);
      if (failNext) return Promise.reject(new Error('boom'));
      return Promise.resolve(
        kind === 'load_game'
          ? JSON.stringify({ uiStateJson: '{}', simUiSync: JSON.parse(syncJson) })
          : syncJson
      );
    },
  } as unknown as SimHost;
  (bridge as unknown as { host: SimHost }).host = mockHost;

  await bridge.loadGame(new Uint8Array([1, 2, 3]));
  expect(calls).toEqual(['ignore:true', 'req:load_game', 'syncPaused', 'ignore:false']);

  calls.length = 0;
  await bridge.rewindTicks(600, true);
  expect(calls).toEqual(['ignore:true', 'req:rewind_ticks', 'syncPaused', 'ignore:false']);

  calls.length = 0;
  failNext = true;
  await expect(bridge.rewindTicks(600, true)).rejects.toThrow('boom');
  expect(calls).toEqual(['ignore:true', 'req:rewind_ticks', 'ignore:false']);
});

test('Selection.reset preserves building Selected flag in snapshot for syncFromSnapshot (M1)', () => {
  const { sim, views } = makeSimStub();
  const sel = new Selection(sim);
  views.headerU32[HeaderWord.BuildingCount] = 1;
  views.buildingsU32[BuildingWord.EntityId] = 42;
  views.buildingsU32[BuildingWord.FlagsSize] = BuildingFlags.Alive | BuildingFlags.Selected;

  sel.reset();
  expect(sel.buildingIds).toEqual([]);
  sel.syncFromSnapshot();
  expect(sel.buildingIds).toEqual([42]);
});

test('ClientRewindHistory aligns captures after unaligned anchor and skips churn (M4)', () => {
  const h = new ClientRewindHistory();
  const mk = (tick: number) => ({
    tick,
    controlGroups: [],
    lastAlertPos: { x: 0, z: 0 },
    formationMemory: { nextGroupId: 1, byUnitId: [], lastQueuedDest: [] },
    botThoughts: { lines: [], waiting: [], shownTexts: [] },
  });
  h.seedAnchor(mk(937));
  expect(h.nextCaptureTick(999)).toBeNull();
  expect(h.nextCaptureTick(1000)).toBe(1000);
  h.push(mk(1000));
  for (let t = 1001; t < 1100; t++) {
    expect(h.nextCaptureTick(t)).toBeNull();
  }
  // Frame skipping over 1100 captures bucket 1100 cleanly.
  expect(h.nextCaptureTick(1134)).toBe(1100);
  h.push(mk(1100));
  expect(h.length).toBe(3);
  expect(h.bestAtOrBefore(950)?.tick).toBe(937);
  expect(h.bestAtOrBefore(1099)?.tick).toBe(1000);
  expect(h.bestAtOrBefore(1134)?.tick).toBe(1100);

  // Parity with Rust thinning across 0..30_000 (keeps anchor 0 and 6000 multiples).
  const h2 = new ClientRewindHistory();
  h2.seedAnchor(mk(0));
  for (let t = 100; t <= 30_000; t += 100) {
    const b = h2.nextCaptureTick(t);
    if (b !== null) h2.push(mk(b));
  }
  expect(h2.length).toBeLessThan(40);
  expect(h2.bestAtOrBefore(0)?.tick).toBe(0);
  expect(h2.bestAtOrBefore(6000)?.tick).toBe(6000);
});

test('ArtilleryFlares.advanceToSimTick keeps flares on short stutter and expires after tab hide (M5)', () => {
  const smoke = new SmokePuffs();
  const flares = new ArtilleryFlares(smoke);
  const onThump = vi.fn();

  flares.currentSimTick = 100;
  flares.spawn(20, 0, 20, 15, false);
  expect(flares.all.filter((f) => f.active)).toHaveLength(1);

  // 1-tick stutter keeps the flare active.
  flares.advanceToSimTick(101);
  expect(flares.all.filter((f) => f.active)).toHaveLength(1);

  // 80-tick (4s) jump advances thumps silently past 2.2, 2.7, 3.2, 3.7 without phantom audio.
  flares.advanceToSimTick(180);
  flares.update(0.05, 1, () => 0, onThump);
  expect(onThump).not.toHaveBeenCalled();

  // 1200-tick (60s) tab hide expires the flare completely.
  flares.advanceToSimTick(1300);
  expect(flares.all.filter((f) => f.active)).toHaveLength(0);
});

test('SimBridge uses captured host in finally even if host is cleared mid-request', async () => {
  const bridge = new SimBridge();
  const calls: string[] = [];
  const mockHost = {
    setIgnoreTicks: (ignore: boolean) => calls.push(`ignore:${ignore}`),
    syncPaused: () => {},
    request: () => {
      // Simulate match replacement / worker crash clearing bridge.host mid-flight.
      (bridge as unknown as { host: SimHost | null }).host = null;
      return Promise.reject(new Error('worker crashed'));
    },
  } as unknown as SimHost;
  (bridge as unknown as { host: SimHost }).host = mockHost;

  await expect(bridge.rewindTicks(600, true)).rejects.toThrow('worker crashed');
  expect(calls).toEqual(['ignore:true', 'ignore:false']);
});
