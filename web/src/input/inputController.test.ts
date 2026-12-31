import { beforeEach, expect, test, vi } from 'vitest';
import {
  BUILDING_STRIDE_WORDS,
  BuildingFlags,
  BuildingKind,
  BuildingWord,
  HeaderWord,
  UnitFlags,
  UnitKind,
  UnitWord,
  UNIT_STRIDE_WORDS,
} from '../bridge/abi';
import { dragLenToSpacingMult, formationParams, type GameCommand } from '../bridge/gameCommand';
import { SimBridge } from '../bridge/simBridge';
import { InputController } from './inputController';

const ENEMY_NEAR = 71;
const ENEMY_FAR = 70;

/** Two enemy units; screen position is simply (world x, world z). */
function setup() {
  const buf = new ArrayBuffer(2 * UNIT_STRIDE_WORDS * 4);
  const unitsF32 = new Float32Array(buf);
  const unitsU32 = new Uint32Array(buf);
  [
    { id: ENEMY_FAR, x: 120 },
    { id: ENEMY_NEAR, x: 102 },
  ].forEach(({ id, x }, i) => {
    const b = i * UNIT_STRIDE_WORDS;
    unitsF32[b + UnitWord.PosX] = x;
    unitsF32[b + UnitWord.PosZ] = 100;
    unitsU32[b + UnitWord.EntityId] = id;
    unitsU32[b + UnitWord.MetaPacked] = UnitKind.Tank | (1 << 8) | (1 << 16);
    unitsU32[b + UnitWord.Flags] = UnitFlags.Alive;
  });
  const win = Object.assign(new EventTarget(), { closest: () => null });
  vi.stubGlobal('window', win);
  vi.stubGlobal('document', { activeElement: null });
  const sim = {
    localPlayerId: 0,
    localTeamId: 0,
    isPlaying: true,
    canSelect(owner: number) {
      return !this.isPlaying || owner === this.localPlayerId;
    },
    interpolationDeltaSec: 0,
    selection: { buildingIds: [], productionBuildings: () => [] },
    commands: { toggleHoldFire: vi.fn() },
    tallBuildings: { drawnY: (_kind: UnitKind, _x: number, y: number) => y },
    views: { unitsF32, unitsU32 },
    getUnitCount: () => 2,
  };
  const camera = {
    worldToScreen: (x: number, _y: number, z: number, _r: unknown, out: { x: number; y: number }) =>
      Object.assign(out, { x, y: z }),
  };
  const input = new InputController(
    new EventTarget() as never,
    { style: {}, classList: { add() {}, remove() {}, toggle() {} } } as never,
    camera as never,
    sim as never,
    {}
  );
  const key = (type: string, code: string, repeat = false) =>
    win.dispatchEvent(Object.assign(new Event(type), { code, key: '', repeat }));
  return { input, sim, win, key };
}

beforeEach(() => vi.unstubAllGlobals());

test('holding a key triggers its action once', () => {
  const { sim, key } = setup();
  key('keydown', 'KeyC');
  key('keydown', 'KeyC', true);
  key('keydown', 'KeyC', true);
  expect(sim.commands.toggleHoldFire).toHaveBeenCalledTimes(1);
});

test('losing window focus releases held keys', () => {
  const { input, win, key } = setup();
  key('keydown', 'KeyW');
  expect(input.isCameraInteracting()).toBe(true);
  win.dispatchEvent(new Event('blur'));
  expect(input.isCameraInteracting()).toBe(false);
});

test('picks the nearest unit in range, not the first', () => {
  const { input, sim } = setup();
  const pick = (x: number) =>
    input['pickUnitAt'](x, 100, {} as never, () => true);
  const idAt = (i: number) => sim.views.unitsU32[i * UNIT_STRIDE_WORDS + UnitWord.EntityId];
  expect(idAt(pick(100))).toBe(ENEMY_NEAR);
  expect(idAt(pick(119))).toBe(ENEMY_FAR);
  expect(pick(400)).toBe(-1);
});

test('players select only their own units, those who watch any that they see', () => {
  const { input, sim } = setup();
  expect(input['canSelectUnit'](0)).toBe(false);
  sim.isPlaying = false;
  expect(input['canSelectUnit'](0)).toBe(true);
  input['callbacks'].isUnitHidden = (i) => i === 0;
  expect(input['canSelectUnit'](0)).toBe(false);
  expect(input['canSelectUnit'](1)).toBe(true);
});

function setupFormationSim(unitSpecs: Array<{ id: number; kind: UnitKind; x: number; z: number }>) {
  const win = Object.assign(new EventTarget(), { closest: () => null });
  vi.stubGlobal('window', win);
  vi.stubGlobal('document', { activeElement: null });
  const sim = new SimBridge();
  const issued: GameCommand[] = [];
  sim.attachExternalMode('MULTIPLAYER', sim.views, { sendCommand: (c) => issued.push(c) }, () => {});
  const { unitsF32, unitsU32, headerU32 } = sim.views;
  unitSpecs.forEach((u, i) => {
    const b = i * UNIT_STRIDE_WORDS;
    unitsF32[b + UnitWord.PosX] = u.x;
    unitsF32[b + UnitWord.PosZ] = u.z;
    unitsU32[b + UnitWord.EntityId] = u.id;
    unitsU32[b + UnitWord.MetaPacked] = u.kind;
    unitsU32[b + UnitWord.Flags] = UnitFlags.Alive;
  });
  headerU32[HeaderWord.UnitCount] = unitSpecs.length;
  sim.selection.selectUnits(unitSpecs.map((u) => u.id));

  const canvas = Object.assign(new EventTarget(), {
    style: {},
    getBoundingClientRect: () => ({ left: 0, top: 0, width: 800, height: 600 }),
  });
  const zoomAtCursor = vi.fn();
  const camera = {
    zoomAtCursor,
    screenToGround: (cx: number, cy: number, _r: unknown, out: { x: number; y: number; z: number }) => {
      out.x = cx;
      out.y = 1;
      out.z = cy;
      return true;
    },
    screenToRay: () => {},
    getIconBlend: () => 0,
    worldToScreen: (x: number, _y: number, z: number, _r: unknown, out: { x: number; y: number }) =>
      Object.assign(out, { x, y: z }),
  };
  const input = new InputController(
    canvas as never,
    { style: {}, classList: { add() {}, remove() {}, toggle() {} } } as never,
    camera as never,
    sim,
    {}
  );
  return { sim, input, canvas, win, issued, zoomAtCursor };
}

test('RMB drag wheel adjusts formation depth without zooming camera and remembers depth', () => {
  const units = Array.from({ length: 9 }, (_, i) => ({
    id: 10 + i,
    kind: UnitKind.Infantry,
    x: 20 + i,
    z: 20,
  }));
  const { input, canvas, win, issued, zoomAtCursor } = setupFormationSim(units);

  // Start RMB drag at (50, 50): 9 infantry -> default ~square depth = 3
  canvas.dispatchEvent(Object.assign(new Event('mousedown'), { button: 2, clientX: 50, clientY: 50 }));
  expect(input.formationPreview.active).toBe(true);
  expect(input.formationPreview.depth).toBe(3);

  // Scroll up (deltaY < 0) -> deeper (4, then 5); camera must NOT zoom
  canvas.dispatchEvent(
    Object.assign(new Event('wheel'), { deltaY: -100, clientX: 50, clientY: 50, preventDefault() {} })
  );
  canvas.dispatchEvent(
    Object.assign(new Event('wheel'), { deltaY: -100, clientX: 50, clientY: 50, preventDefault() {} })
  );
  expect(input.formationPreview.depth).toBe(5);
  expect(zoomAtCursor).not.toHaveBeenCalled();

  // Scroll down (deltaY > 0) -> shallower (4)
  canvas.dispatchEvent(
    Object.assign(new Event('wheel'), { deltaY: 100, clientX: 50, clientY: 50, preventDefault() {} })
  );
  expect(input.formationPreview.depth).toBe(4);

  // Drag 12.5 tiles East -> release RMB
  win.dispatchEvent(Object.assign(new Event('mousemove'), { clientX: 62.5, clientY: 50 }));
  win.dispatchEvent(Object.assign(new Event('mouseup'), { button: 2, clientX: 62.5, clientY: 50 }));

  expect(issued).toHaveLength(1);
  expect(issued[0]).toMatchObject({
    type: 'formationMove',
    x0: 50,
    z0: 50,
    x1: 62.5,
    z1: 50,
    depth: 4,
  });

  // Next RMB drag with same group starts from remembered depth (4), not ~square (3)
  canvas.dispatchEvent(Object.assign(new Event('mousedown'), { button: 2, clientX: 80, clientY: 50 }));
  expect(input.formationPreview.depth).toBe(4);
  win.dispatchEvent(Object.assign(new Event('mouseup'), { button: 2, clientX: 80, clientY: 50 }));
});

test('keyboard shortcuts adjust formation rows while holding RMB without triggering unit actions', () => {
  const units = Array.from({ length: 6 }, (_, i) => ({
    id: 50 + i,
    kind: UnitKind.Engineer,
    x: 20 + i,
    z: 20,
  }));
  const { sim, input, canvas, win, issued } = setupFormationSim(units);
  const toggleAuto = vi.spyOn(sim.commands, 'toggleEngineerAuto');

  // 6 engineers -> default ~square depth = 2
  canvas.dispatchEvent(Object.assign(new Event('mousedown'), { button: 2, clientX: 40, clientY: 40 }));
  expect(input.formationPreview.depth).toBe(2);

  const pressKey = (code: string) =>
    win.dispatchEvent(Object.assign(new Event('keydown'), { code, key: '', preventDefault() {} }));

  pressKey('KeyE');
  expect(input.formationPreview.depth).toBe(3);
  pressKey('Equal');
  expect(input.formationPreview.depth).toBe(4);
  pressKey('BracketRight');
  expect(input.formationPreview.depth).toBe(5);
  pressKey('KeyQ');
  expect(input.formationPreview.depth).toBe(4);
  pressKey('Minus');
  expect(input.formationPreview.depth).toBe(3);
  pressKey('BracketLeft');
  expect(input.formationPreview.depth).toBe(2);

  // Q during RMB drag must NOT toggle Engineer Auto-Repair
  expect(toggleAuto).not.toHaveBeenCalled();

  win.dispatchEvent(Object.assign(new Event('mousemove'), { clientX: 50, clientY: 40 }));
  win.dispatchEvent(Object.assign(new Event('mouseup'), { button: 2, clientX: 50, clientY: 40 }));
  expect(issued[0]).toMatchObject({ type: 'formationMove', depth: 2 });
});

test('simple RMB move preserves remembered formation across casualties and resets when mixed', () => {
  const units = Array.from({ length: 7 }, (_, i) => ({
    id: 100 + i,
    kind: UnitKind.Infantry,
    x: 10,
    z: 10,
  }));
  const { sim, issued } = setupFormationSim(units);

  // 1. Unformed group -> simple RMB move defaults to ~square (depth=0, spacingMult=1.0, centered=true)
  sim.selection.selectUnits([100, 101, 102, 103, 104, 105]);
  sim.commands.move(40, 10);
  expect(issued[0]).toMatchObject({
    type: 'formationMove',
    x0: 40,
    z0: 10,
    depth: 0,
    spacingMult: 1.0,
    centered: true,
  });
  expect(formationParams(issued[0] as Extract<GameCommand, { type: 'formationMove' }>).facing).toBeCloseTo(0, 4);

  // 2. Explicit formation drag with depth=1 and 12.5-tile drag (loose spacing)
  sim.commands.formationLine(50, 50, 50, 62.5, false, 1);
  const expectedSpacing = dragLenToSpacingMult(12.5);

  // 3. Casualty / sub-selection of 4 units from that same formation -> simple RMB move South preserves depth=1 & spacing
  sim.selection.selectUnits([100, 101, 102, 103]);
  sim.commands.move(10, 60);
  const preserved = issued[2] as Extract<GameCommand, { type: 'formationMove' }>;
  expect(preserved).toMatchObject({
    type: 'formationMove',
    x0: 10,
    z0: 60,
    depth: 1,
    centered: true,
  });
  expect(preserved.spacingMult).toBeCloseTo(expectedSpacing, 4);
  expect(formationParams(preserved).facing).toBeCloseTo(Math.PI / 2, 4);

  // 4. Mixing in unformed unit 106 -> resets to ~square (depth=0, spacingMult=1.0)
  sim.selection.selectUnits([100, 101, 102, 106]);
  sim.commands.move(60, 60);
  expect(issued[3]).toMatchObject({
    type: 'formationMove',
    x0: 60,
    z0: 60,
    depth: 0,
    spacingMult: 1.0,
    centered: true,
  });
});

test('batch queueing spreads 5 units across selected buildings and respects queue cap 20', () => {
  const sim = new SimBridge();
  const { buildingsU32, buildingsF32, headerU32 } = sim.views;
  [200, 201].forEach((id, i) => {
    const b = i * BUILDING_STRIDE_WORDS;
    buildingsU32[b + BuildingWord.EntityId] = id;
    buildingsU32[b + BuildingWord.MetaPacked] = BuildingKind.Barracks;
    buildingsU32[b + BuildingWord.FlagsSize] = BuildingFlags.Alive;
    buildingsF32[b + BuildingWord.HpRatio] = 1;
    buildingsF32[b + BuildingWord.BuildProgress] = 1;
  });
  headerU32[HeaderWord.BuildingCount] = 2;
  sim.telemetry.credits = 10000;
  sim.telemetry.unitCapUsed = 0;
  sim.telemetry.unitCapMax = 120;
  sim.selection.selectBuildings([200, 201]);

  // Queue 5 -> split 3 and 2 across the two Barracks
  expect(sim.commands.queueUnitInSelected(UnitKind.Infantry, 5)).toBe(true);
  const q0 = sim.buildingQueues.get(200)?.length ?? 0;
  const q1 = sim.buildingQueues.get(201)?.length ?? 0;
  expect(q0 + q1).toBe(5);
  expect(Math.abs(q0 - q1)).toBe(1);

  // Queue up to 20 per building (40 total across 2 Barracks), then further queues stop
  for (let i = 0; i < 10; i++) sim.commands.queueUnitInSelected(UnitKind.Infantry, 5);
  expect(sim.buildingQueues.get(200)?.length).toBe(20);
  expect(sim.buildingQueues.get(201)?.length).toBe(20);
  expect(sim.commands.queueUnitInSelected(UnitKind.Infantry, 5)).toBe(false);
});

test('Ctrl+click force-attacks an intact bridge across its full oriented span', () => {
  const bBuf = new ArrayBuffer(BUILDING_STRIDE_WORDS * 4);
  const buildingsF32 = new Float32Array(bBuf);
  const buildingsU32 = new Uint32Array(bBuf);
  const bridgeId = 501;
  buildingsU32[BuildingWord.EntityId] = bridgeId;
  buildingsU32[BuildingWord.MetaPacked] = BuildingKind.Bridge | (255 << 8) | (255 << 16);
  // look=0 indexes bridge 0 in mapFeatures.bridges
  buildingsU32[BuildingWord.FlagsSize] = BuildingFlags.Alive | (0 << 24);
  buildingsF32[BuildingWord.PosX] = 100;
  buildingsF32[BuildingWord.PosY] = 1.6;
  buildingsF32[BuildingWord.PosZ] = 100;
  buildingsF32[BuildingWord.HpRatio] = 0.8;

  const uBuf = new ArrayBuffer(UNIT_STRIDE_WORDS * 4);
  const unitsF32 = new Float32Array(uBuf);
  const unitsU32 = new Uint32Array(uBuf);
  unitsU32[UnitWord.EntityId] = 10;
  unitsU32[UnitWord.MetaPacked] = UnitKind.Tank;
  unitsU32[UnitWord.Flags] = UnitFlags.Alive;

  const win = Object.assign(new EventTarget(), { closest: () => null });
  vi.stubGlobal('window', win);
  vi.stubGlobal('document', { activeElement: null });
  const attackEntity = vi.fn();
  const repairOrAssist = vi.fn();
  const canvas = Object.assign(new EventTarget(), {
    style: {},
    getBoundingClientRect: () => ({ left: 0, top: 0, width: 800, height: 600 }),
  });
  const sim = {
    localPlayerId: 0,
    localTeamId: 0,
    isPlaying: true,
    selection: {
      count: 1,
      indices: [0],
      buildingIds: [],
      unitIds: () => [10],
      unitIdsOfKind: (k: UnitKind) => (k === UnitKind.Engineer ? [10] : []),
      productionBuildings: () => [],
    },
    commands: { attackEntity, repairOrAssist },
    views: { buildingsF32, buildingsU32, unitsF32, unitsU32 },
    getBuildingCount: () => 1,
    getUnitCount: () => 0,
    getMapFeatures: () => ({
      bridges: [
        {
          x0: 92,
          z0: 92,
          x1: 108,
          z1: 108,
          width: 10,
          deck_height: 1.6,
          ramp_len: 3.2,
          destructible: true,
        },
      ],
    }),
  };
  const camera = {
    screenToRay: (x: number, y: number, _r: unknown, out: { origin: { set: (a: number, b: number, c: number) => void }; direction: { set: (a: number, b: number, c: number) => void } }) => {
      out.origin.set(x, 40, y);
      out.direction.set(0, -1, 0);
    },
    getIconBlend: () => 0,
  };
  const input = new InputController(
    canvas as never,
    { style: {}, classList: { add() {}, remove() {}, toggle() {} } } as never,
    camera as never,
    sim as never,
    {}
  );

  // Off-center along the diagonal bridge span (far from center 100,100) hits the bridge
  expect(input['pickBuildingAt'](106, 106, {} as never)?.entityId).toBe(bridgeId);
  // Empty water in the AABB corner outside the diagonal bridge misses
  expect(input['pickBuildingAt'](92, 108, {} as never)).toBeNull();

  // Ctrl+LMB triggers attackEntity
  const evt = Object.assign(new Event('mousedown', { cancelable: true }), {
    button: 0,
    clientX: 106,
    clientY: 106,
    ctrlKey: true,
    metaKey: false,
    shiftKey: false,
    altKey: false,
  });
  canvas.dispatchEvent(evt);
  expect(attackEntity).toHaveBeenCalledTimes(1);
  expect(attackEntity).toHaveBeenCalledWith(bridgeId, 100, 100, false);
  expect(repairOrAssist).not.toHaveBeenCalled();

  // Ctrl+RMB prioritizes force-attack over engineer repair on an intact damaged bridge
  expect(input['tryContextRightClick'](106, 106, {} as never, false, true)).toBe(true);
  expect(attackEntity).toHaveBeenCalledTimes(2);
  expect(repairOrAssist).not.toHaveBeenCalled();
});
