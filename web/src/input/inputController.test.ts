import { beforeEach, expect, test, vi } from 'vitest';
import { UnitFlags, UnitKind, UnitWord, UNIT_STRIDE_WORDS } from '../bridge/abi';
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
