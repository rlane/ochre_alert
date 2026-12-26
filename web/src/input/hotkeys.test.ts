import { beforeEach, expect, test, vi } from 'vitest';
import {
  BUILDING_STRIDE_WORDS,
  BuildingFlags,
  BuildingKind,
  BuildingWord,
  HeaderWord,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
} from '../bridge/abi';
import { SimBridge } from '../bridge/simBridge';
import { ACTIONS, HELP_SECTIONS, describeHelpRow } from './hotkeys';
import { InputController } from './inputController';

const Engineer = UnitKind.Engineer;
const Infantry = UnitKind.Infantry;
const Tank = UnitKind.Tank;
const Helicopter = UnitKind.Helicopter;
const Barracks = BuildingKind.Barracks;
const Factory = BuildingKind.Factory;
const Helipad = BuildingKind.Helipad;
const CivilianSmall = BuildingKind.CivilianSmall;

/** Selects one new unit or building of each kind, and returns the names of the commands issued. */
function press(
  selected: {
    units?: UnitKind[];
    buildings?: BuildingKind[];
    credits?: number;
    isUnfinished?: boolean;
    isWatching?: boolean;
  },
  code: string,
  init: { shiftKey?: boolean; key?: string } = {}
): string[] {
  const win = Object.assign(new EventTarget(), { closest: () => null });
  vi.stubGlobal('window', win);
  vi.stubGlobal('document', { activeElement: null });
  const sim = new SimBridge();
  if (selected.isWatching) sim.attachExternalMode('SPECTATOR', sim.views, null, () => {});
  const { unitsU32, buildingsU32, buildingsF32, headerU32 } = sim.views;
  const units = selected.units ?? [];
  const buildings = selected.buildings ?? [];
  units.forEach((kind, i) => {
    const b = i * UNIT_STRIDE_WORDS;
    unitsU32[b + UnitWord.EntityId] = 100 + i;
    unitsU32[b + UnitWord.MetaPacked] = kind;
    unitsU32[b + UnitWord.Flags] = UnitFlags.Alive;
  });
  buildings.forEach((kind, i) => {
    const b = i * BUILDING_STRIDE_WORDS;
    buildingsU32[b + BuildingWord.EntityId] = 200 + i;
    buildingsU32[b + BuildingWord.MetaPacked] = kind;
    buildingsU32[b + BuildingWord.FlagsSize] =
      BuildingFlags.Alive | (selected.isUnfinished ? BuildingFlags.UnderConstruction : 0);
    buildingsF32[b + BuildingWord.HpRatio] = 1;
    buildingsF32[b + BuildingWord.BuildProgress] = 1;
  });
  setCounts(headerU32, units.length, buildings.length);
  sim.telemetry.credits = selected.credits ?? 100000;
  if (units.length > 0) sim.selection.selectUnits(units.map((_, i) => 100 + i));
  if (buildings.length > 0) sim.selection.selectBuildings(buildings.map((_, i) => 200 + i));

  const issued: string[] = [];
  const record = (name: string) =>
    (...args: unknown[]) => {
      issued.push([name, ...args].join(' '));
      return true;
    };
  for (const name of [
    'fortify',
    'toggleHoldFire',
    'stop',
    'repairAtBuilding',
    'toggleEngineerAuto',
    'ejectDocked',
    'ungarrison',
    'loadTransport',
    'queueUnitInSelected',
  ] as const) {
    vi.spyOn(sim.commands, name).mockImplementation(record(name));
  }
  const callbacks = {
    onTogglePause: record('pause'),
    onToggleHelp: record('help'),
    onDownloadPerfStats: record('perf'),
    onSaveBugReport: record('bugReport'),
  };
  const input = new InputController(
    Object.assign(new EventTarget(), {
      style: {},
      getBoundingClientRect: () => ({}),
    }) as never,
    { style: {}, classList: { add() {}, remove() {}, toggle() {} } } as never,
    { screenToGround: () => false } as never,
    sim,
    callbacks
  );
  vi.spyOn(input, 'startBuildPlacement').mockImplementation(record('place'));
  vi.spyOn(input, 'jumpToHomeBase').mockImplementation(record('home'));
  vi.spyOn(input, 'jumpToLastAlert').mockImplementation(record('alert'));
  vi.spyOn(input, 'toggleArtilleryMode').mockImplementation(record('artillery'));
  vi.spyOn(input, 'toggleSmokeMode').mockImplementation(record('smoke'));
  win.dispatchEvent(
    Object.assign(new Event('keydown'), { code, key: '', repeat: false, shiftKey: false, ...init })
  );
  return issued;
}

function setCounts(header: Uint32Array, units: number, buildings: number): void {
  header[HeaderWord.UnitCount] = units;
  header[HeaderWord.BuildingCount] = buildings;
}

beforeEach(() => vi.unstubAllGlobals());

test.each([
  // Z, X, C and V train units if a building is selected that can.
  [{ buildings: [Barracks] }, 'KeyZ', [`queueUnitInSelected ${Infantry}`]],
  [{ buildings: [Barracks] }, 'KeyX', [`queueUnitInSelected ${Engineer}`]],
  [{ buildings: [Factory] }, 'KeyZ', [`queueUnitInSelected ${Tank}`]],
  [{ buildings: [Helipad, Barracks] }, 'KeyC', [`queueUnitInSelected ${Helicopter}`]],
  [{ buildings: [Factory, Helipad, Barracks] }, 'KeyV', [`queueUnitInSelected ${Helicopter}`]],
  [{ buildings: [Barracks], credits: 0 }, 'KeyX', []],
  [{ units: [Infantry] }, 'KeyX', ['stop']],
  [{ units: [Infantry] }, 'KeyC', ['toggleHoldFire']],
  [{ units: [Engineer] }, 'KeyV', [`place ${Factory}`]],
  // U lets units out of whatever they are in.
  [{ units: [Infantry] }, 'KeyU', ['fortify false']],
  [{ buildings: [Factory] }, 'KeyU', ['ejectDocked 200']],
  [{ buildings: [Helipad] }, 'KeyU', ['ejectDocked 200']],
  [{ buildings: [CivilianSmall] }, 'KeyU', ['ungarrison 200']],
  [{ units: [Tank] }, 'KeyU', []],
  [{ units: [Helicopter] }, 'KeyU', []],
  [{ units: [Helicopter, Engineer] }, 'KeyL', ['loadTransport 0 false']],
  [{ units: [Helicopter, Tank] }, 'KeyL', []],
  // Unfinished buildings already take orders for units, but have nothing to eject.
  [{ buildings: [Factory], isUnfinished: true }, 'KeyZ', [`queueUnitInSelected ${Tank}`]],
  [{ buildings: [Factory], isUnfinished: true }, 'KeyU', []],
  // Who watches gives no orders.
  [{ units: [Infantry], isWatching: true }, 'KeyX', []],
  [{ units: [Helicopter, Infantry], isWatching: true }, 'KeyL', []],
  [{ units: [Engineer], isWatching: true }, 'KeyB', []],
  [{ buildings: [Barracks], isWatching: true }, 'KeyZ', []],
  [{ units: [Infantry], isWatching: true }, 'KeyH', ['home']],
  // Orders for one kind of unit.
  [{ units: [Infantry] }, 'KeyF', ['fortify true']],
  [{ units: [Engineer] }, 'KeyQ', ['toggleEngineerAuto repair']],
  [{ units: [Engineer] }, 'KeyG', ['toggleEngineerAuto reclaim']],
  [{ units: [Tank] }, 'KeyQ', []],
  [{ units: [Tank] }, 'KeyR', ['repairAtBuilding 0 0 0 false']],
  [{ units: [Helicopter, Tank] }, 'KeyR', ['repairAtBuilding 0 0 0 false']],
  [{ units: [Infantry] }, 'KeyR', []],
  [{ units: [Engineer] }, 'KeyB', [`place ${Barracks}`]],
  [{ units: [Engineer] }, 'KeyN', [`place ${Helipad}`]],
  // Always.
  [{}, 'KeyH', ['home']],
  [{}, 'Space', ['alert']],
  [{}, 'KeyK', ['artillery']],
  [{}, 'KeyM', ['smoke']],
  [{}, 'KeyP', ['pause']],
  [{}, 'F9', ['bugReport']],
])('%j %s', (selected, code, expected) => {
  expect(press(selected, code)).toEqual(expected);
});

test('shift changes some keys', () => {
  expect(press({}, 'F9', { shiftKey: true })).toEqual(['perf']);
  expect(press({ units: [Tank] }, 'KeyR', { shiftKey: true })).toEqual([
    'repairAtBuilding 0 0 0 true',
  ]);
  expect(press({}, 'Slash', { shiftKey: true })).toEqual(['help']);
  expect(press({}, 'Slash')).toEqual([]);
  // Shift + Z/X/C/V queues 5 units in selected production buildings
  expect(press({ buildings: [Barracks] }, 'KeyZ', { shiftKey: true })).toEqual([
    `queueUnitInSelected ${Infantry} 5`,
  ]);
  expect(press({ buildings: [Barracks] }, 'KeyX', { shiftKey: true })).toEqual([
    `queueUnitInSelected ${Engineer} 5`,
  ]);
  expect(press({ buildings: [Factory, Helipad, Barracks] }, 'KeyC', { shiftKey: true })).toEqual([
    `queueUnitInSelected ${Tank} 5`,
  ]);
  expect(press({ buildings: [Factory, Helipad, Barracks] }, 'KeyV', { shiftKey: true })).toEqual([
    `queueUnitInSelected ${Helicopter} 5`,
  ]);
});

test('? opens the help on every keyboard layout', () => {
  expect(press({}, 'Minus', { shiftKey: true, key: '?' })).toEqual(['help']);
});

test('every hotkey is on the help screen', () => {
  const rows = HELP_SECTIONS.flatMap((section) => section.rows);
  // Fails if a row names an action that doesn't exist.
  rows.forEach(describeHelpRow);
  const shown = rows.flatMap((row) => ('actions' in row ? row.actions : []));
  const withHelp = ACTIONS.filter((a) => a.hotkey && !a.id.startsWith('train'));
  expect([...shown].sort()).toEqual(withHelp.map((a) => a.id).sort());
});
