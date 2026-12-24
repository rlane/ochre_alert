import { beforeEach, expect, test } from 'vitest';
import { HELI_AUX_PASSENGERS_SHIFT, HeaderWord, UNIT_STRIDE_WORDS, UnitFlags, UnitKind, UnitWord } from './abi';
import type { GameCommand } from './gameCommand';
import { UnitRecord } from './records';
import { SimBridge } from './simBridge';

const [ENGINEER, SOLDIER, TANK, HELI, OTHER_HELI] = [100, 101, 102, 103, 104];
const KINDS = [
  UnitKind.Engineer,
  UnitKind.Infantry,
  UnitKind.Tank,
  UnitKind.Helicopter,
  UnitKind.Helicopter,
];

let sim: SimBridge;
let issued: GameCommand[];

beforeEach(() => {
  sim = new SimBridge();
  const { unitsU32, headerU32 } = sim.views;
  KINDS.forEach((kind, i) => {
    const base = i * UNIT_STRIDE_WORDS;
    unitsU32[base + UnitWord.EntityId] = 100 + i;
    unitsU32[base + UnitWord.MetaPacked] = kind;
    unitsU32[base + UnitWord.Flags] = UnitFlags.Alive;
  });
  headerU32[HeaderWord.UnitCount] = KINDS.length;
  issued = [];
  sim.issue = (command) => {
    issued.push(command);
    return true;
  };
});

test('only infantry and engineers board, all into the helicopter that was clicked', () => {
  sim.selection.selectUnits([ENGINEER, SOLDIER, TANK, OTHER_HELI]);
  expect(sim.commands.loadTransport(HELI)).toBe(true);
  expect(issued).toEqual([
    {
      type: 'loadTransport',
      unitIds: [HELI, SOLDIER, ENGINEER],
      targetId: HELI,
      shiftQueue: false,
    },
  ]);
});

test('loading needs both a helicopter and somebody to board it', () => {
  sim.selection.selectUnits([ENGINEER, TANK]);
  expect(sim.commands.loadTransport()).toBe(false);
  sim.selection.selectUnits([HELI]);
  expect(sim.commands.loadTransport()).toBe(false);
  expect(sim.commands.loadTransport(SOLDIER)).toBe(true);
  expect(issued).toHaveLength(1);
});

test('passengers leave the selection, but a docked helicopter stays in it', () => {
  sim.selection.selectUnits([SOLDIER, HELI]);
  for (const i of [1, 3]) {
    sim.views.unitsU32[i * UNIT_STRIDE_WORDS + UnitWord.Flags] |= UnitFlags.Docked;
  }
  sim.selection.refresh();
  expect(sim.selection.unitIds()).toEqual([HELI]);
});

test('unpacks rockets and passengers', () => {
  const aux = 5 | (6 << HELI_AUX_PASSENGERS_SHIFT);
  sim.views.unitsU32[3 * UNIT_STRIDE_WORDS + UnitWord.MetaPacked] |= aux << 24;
  const unit = new UnitRecord().read(sim.views, 3);
  expect([unit.rockets, unit.passengers]).toEqual([5, 6]);
});
