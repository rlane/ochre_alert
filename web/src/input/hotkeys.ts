import {
  BuildingFlags,
  BuildingKind,
  UnitFlags,
  UnitKind,
  UnitWord,
  isCivilian,
} from '../bridge/abi';
import { buildingCost, unitVars, vars } from '../bridge/gameVars';
import { UNIT_NAMES } from '../bridge/names';
import { getMultiBuildingProductionOptions } from '../bridge/production';
import { heliPassengers } from '../bridge/records';
import type { SimBridge } from '../bridge/simBridge';
import type { BuildingInfo } from '../bridge/snapshotReader';
import type { InputCallbacks, InputController } from './inputController';

/**
 * Everything the player can do with a key or a button of the command bar. The keyboard, the
 * command bar and the help screen all read this table; to add an action, add it here.
 */

export interface ActionContext {
  sim: SimBridge;
  input: InputController;
  callbacks: InputCallbacks;
}

interface Hotkey {
  /** `KeyboardEvent.code`: the place of the key, whatever the keyboard layout. */
  code: string;
  /** How the key is shown to the player. */
  label: string;
  /** Only with or without Shift; by default either. */
  shift?: boolean;
  /** Also matches when the key types this character. */
  character?: string;
  /** Keeps the browser from doing its own thing with the key. */
  preventDefault?: boolean;
}

interface ActionButton {
  label: string | ((ctx: ActionContext) => string);
  title?: string;
  isShown: (ctx: ActionContext) => boolean;
  /** Whether what the button does is on. */
  isActive?: (ctx: ActionContext) => boolean;
  isEnabled?: (ctx: ActionContext) => boolean;
}

export interface Action {
  id: string;
  hotkey?: Hotkey;
  /** What the help screen says. */
  help?: string | (() => string);
  button?: ActionButton;
  /** Not for those who only watch. */
  isOrder?: boolean;
  /** If this returns false, the key goes to the next action with the same key. */
  applies?: (ctx: ActionContext) => boolean;
  run: (ctx: ActionContext, shift: boolean) => void;
}

function hasSelected({ sim }: ActionContext, kind: UnitKind): boolean {
  return sim.selection.basesOfKind(kind).length > 0;
}

function isNothingSelected({ sim }: ActionContext): boolean {
  return sim.selection.count === 0 && sim.selection.buildingIds.length === 0;
}

// --- Training units ---

const PRODUCTION_KEYS = ['Z', 'X', 'C', 'V'] as const;

/** The unit that the button in this position trains. */
function unitInSlot({ sim }: ActionContext, slot: number): UnitKind | undefined {
  const kinds = sim.selection.productionBuildings().map((b) => b.kind);
  return getMultiBuildingProductionOptions(kinds)[slot];
}

function canAfford({ sim }: ActionContext, unit: UnitKind): boolean {
  return sim.getCredits() >= unitVars(unit).cost;
}

const TRAIN_ACTIONS: Action[] = PRODUCTION_KEYS.map((key, slot) => ({
  id: `train${slot + 1}`,
  isOrder: true,
  hotkey: { code: `Key${key}`, label: key },
  button: {
    label: (ctx) => {
      const unit = unitInSlot(ctx, slot)!;
      return `${UNIT_NAMES[unit]} ($${unitVars(unit).cost})`;
    },
    title: 'Queue 1 unit · Shift: queue 5',
    isShown: (ctx) => unitInSlot(ctx, slot) !== undefined,
    isEnabled: (ctx) => canAfford(ctx, unitInSlot(ctx, slot)!),
  },
  applies: (ctx) => unitInSlot(ctx, slot) !== undefined,
  run: (ctx, shift) => {
    const unit = unitInSlot(ctx, slot)!;
    if (!canAfford(ctx, unit)) return;
    if (shift) {
      ctx.sim.commands.queueUnitInSelected(unit, 5);
    } else {
      ctx.sim.commands.queueUnitInSelected(unit);
    }
  },
}));

// --- Placing buildings ---

function buildAction(id: string, key: string, kind: BuildingKind, name: string): Action {
  return {
    id,
    isOrder: true,
    hotkey: { code: `Key${key}`, label: key },
    help: `Build ${name}`,
    button: {
      label: () => `${name} $${buildingCost(kind)}`,
      isShown: (ctx) => hasSelected(ctx, UnitKind.Engineer),
      isActive: ({ input }) => input.buildGhost.active && input.buildGhost.kind === kind,
    },
    run: ({ input }) => input.startBuildPlacement(kind),
  };
}

// --- Letting units out ---

function isServicing(b: BuildingInfo): boolean {
  return (b.flags & (BuildingFlags.RepairingUnit | BuildingFlags.ReloadingHeli)) !== 0;
}

/** The selected building to eject a unit from; one that holds a unit if possible. */
function findDock({ sim }: ActionContext): BuildingInfo | undefined {
  const docks = sim.selection
    .productionBuildings()
    .filter((b) => b.kind === BuildingKind.Factory || b.kind === BuildingKind.Helipad)
    .filter((b) => (b.flags & BuildingFlags.UnderConstruction) === 0);
  return docks.find(isServicing) ?? docks[0];
}

/** The selected building if units can garrison it. */
function findGarrison({ sim }: ActionContext): BuildingInfo | null {
  if (sim.selection.buildingIds.length !== 1) return null;
  const b = sim.findBuildingById(sim.selection.buildingId);
  return b && isCivilian(b.kind) ? b : null;
}

// --- Helicopters with passengers ---

function canLoad(ctx: ActionContext): boolean {
  return (
    hasSelected(ctx, UnitKind.Helicopter) &&
    (hasSelected(ctx, UnitKind.Infantry) || hasSelected(ctx, UnitKind.Engineer))
  );
}

function hasPassengers({ sim }: ActionContext): boolean {
  const { unitsU32 } = sim.views;
  return sim.selection
    .basesOfKind(UnitKind.Helicopter)
    .some((base) => heliPassengers(unitsU32[base + UnitWord.MetaPacked] >>> 24) > 0);
}

// --- The table ---

/**
 * In the order of the buttons. When several actions have the same key, the first that applies
 * gets it.
 */
export const ACTIONS: readonly Action[] = [
  // Buildings
  ...TRAIN_ACTIONS,
  {
    id: 'cancelTraining',
    isOrder: true,
    button: {
      label: 'Cancel Last',
      isShown: (ctx) => unitInSlot(ctx, 0) !== undefined,
      isEnabled: ({ sim }) =>
        sim.selection
          .productionBuildings()
          .some((b) => (sim.buildingQueues.get(b.entityId)?.length ?? 0) > 0),
    },
    run: ({ sim }) => void sim.commands.cancelQueueInSelected(),
  },

  // Engineers
  buildAction('buildBarracks', 'B', BuildingKind.Barracks, 'Barracks'),
  buildAction('buildFactory', 'V', BuildingKind.Factory, 'Factory'),
  buildAction('buildHelipad', 'N', BuildingKind.Helipad, 'Helipad'),
  {
    id: 'autoRepair',
    isOrder: true,
    hotkey: { code: 'KeyQ', label: 'Q' },
    help: 'Toggle Auto-Repair',
    button: {
      label: 'Auto-Repair',
      isShown: (ctx) => hasSelected(ctx, UnitKind.Engineer),
      isActive: ({ sim }) =>
        sim.selection.countMode(UnitKind.Engineer, UnitFlags.AutoRepair).all,
    },
    applies: (ctx) => hasSelected(ctx, UnitKind.Engineer),
    run: ({ sim }) => sim.commands.toggleEngineerAuto('repair'),
  },
  {
    id: 'areaScrap',
    isOrder: true,
    hotkey: { code: 'KeyG', label: 'G' },
    help: 'Toggle Area-Scrap',
    button: {
      label: 'Area-Scrap',
      isShown: (ctx) => hasSelected(ctx, UnitKind.Engineer),
      isActive: ({ sim }) => sim.selection.countMode(UnitKind.Engineer, UnitFlags.AutoScrap).all,
    },
    applies: (ctx) => hasSelected(ctx, UnitKind.Engineer),
    run: ({ sim }) => sim.commands.toggleEngineerAuto('reclaim'),
  },

  // Helicopters with passengers
  {
    id: 'load',
    isOrder: true,
    hotkey: { code: 'KeyL', label: 'L' },
    help: 'Selected Infantry & Engineers board selected Helicopters',
    button: {
      label: 'Load',
      title: 'Helicopters land and take the infantry and engineers aboard',
      isShown: canLoad,
    },
    applies: canLoad,
    run: ({ sim }, shift) => void sim.commands.loadTransport(0, shift),
  },
  {
    id: 'unload',
    isOrder: true,
    hotkey: { code: 'KeyU', label: 'U' },
    help: 'Unload Helicopter here',
    button: {
      label: 'Unload',
      title: 'Land here and let the passengers out (Ctrl + RMB: there)',
      isShown: hasPassengers,
    },
    applies: hasPassengers,
    run: ({ sim }, shift) => void sim.commands.unloadTransport(undefined, shift),
  },

  // Infantry
  {
    id: 'fortify',
    isOrder: true,
    hotkey: { code: 'KeyF', label: 'F' },
    help: 'Fortify Infantry (armor cover & instant Bazooka)',
    button: {
      label: 'Fortify',
      title:
        'Dig in sandbags — armor cover & instant Bazookas vs tanks, buildings & helicopters',
      isShown: (ctx) => hasSelected(ctx, UnitKind.Infantry),
    },
    run: ({ sim }) => sim.commands.fortify(true),
  },
  {
    id: 'unfortify',
    isOrder: true,
    hotkey: { code: 'KeyU', label: 'U' },
    help: 'Unfortify',
    button: {
      label: 'Unfortify',
      title:
        'Pack up sandbags to move (unfortified Infantry fire Bazookas after 3s stationary)',
      isShown: (ctx) => hasSelected(ctx, UnitKind.Infantry),
    },
    applies: (ctx) => hasSelected(ctx, UnitKind.Infantry),
    run: ({ sim }) => sim.commands.fortify(false),
  },
  {
    id: 'ungarrison',
    isOrder: true,
    hotkey: { code: 'KeyU', label: 'U' },
    help: 'Ungarrison',
    button: { label: 'Ungarrison', isShown: (ctx) => findGarrison(ctx) !== null },
    applies: (ctx) => findGarrison(ctx) !== null,
    run: (ctx) => ctx.sim.commands.ungarrison(findGarrison(ctx)!.entityId),
  },
  {
    id: 'eject',
    isOrder: true,
    hotkey: { code: 'KeyU', label: 'U' },
    help: 'Eject',
    button: {
      label: 'Eject',
      isShown: (ctx) => findDock(ctx) !== undefined,
      isActive: (ctx) => isServicing(findDock(ctx)!),
      isEnabled: (ctx) => isServicing(findDock(ctx)!),
    },
    applies: (ctx) => findDock(ctx) !== undefined,
    run: (ctx) => ctx.sim.commands.ejectDocked(findDock(ctx)!.entityId),
  },
  {
    id: 'holdFire',
    isOrder: true,
    hotkey: { code: 'KeyC', label: 'C' },
    help: 'Toggle Infantry Hold-Fire',
    button: {
      label: 'Hold Fire',
      isShown: (ctx) => hasSelected(ctx, UnitKind.Infantry),
      isActive: ({ sim }) => sim.selection.countMode(UnitKind.Infantry, UnitFlags.HoldFire).all,
    },
    run: ({ sim }) => sim.commands.toggleHoldFire(),
  },

  // Tanks and helicopters
  {
    id: 'returnToBase',
    isOrder: true,
    hotkey: { code: 'KeyR', label: 'R' },
    help: 'Return Heli to Helipad / Tank to Factory',
    button: {
      label: (ctx) => {
        if (!hasSelected(ctx, UnitKind.Helicopter)) return 'Factory Repair';
        return hasSelected(ctx, UnitKind.Tank) ? 'Repair & Reload' : 'Helipad Reload';
      },
      isShown: (ctx) =>
        hasSelected(ctx, UnitKind.Tank) || hasSelected(ctx, UnitKind.Helicopter),
    },
    applies: (ctx) => hasSelected(ctx, UnitKind.Tank) || hasSelected(ctx, UnitKind.Helicopter),
    run: ({ sim }, shift) => void sim.commands.repairAtBuilding(0, 0, 0, shift),
  },

  // All units
  {
    id: 'stop',
    isOrder: true,
    hotkey: { code: 'KeyX', label: 'X' },
    help: 'Stop selected units',
    button: { label: 'Stop', isShown: ({ sim }) => sim.selection.count > 0 },
    run: ({ sim }) => sim.commands.stop(),
  },

  // Nothing selected
  {
    id: 'jumpToBase',
    hotkey: { code: 'KeyH', label: 'H' },
    help: 'Jump to base',
    button: { label: 'Jump Base', isShown: isNothingSelected },
    run: ({ input }) => input.jumpToHomeBase(),
  },
  {
    id: 'cycleEngineer',
    hotkey: { code: 'KeyE', label: 'E' },
    help: 'Cycle friendly Engineer',
    button: { label: 'Cycle Engineer', isShown: isNothingSelected },
    run: ({ input }) => input.cycleFriendlyEngineer(),
  },

  // Support; the HUD has its own buttons for these
  {
    id: 'artillery',
    isOrder: true,
    hotkey: { code: 'KeyK', label: 'K' },
    help: () => `Artillery Barrage ($${vars.artillery.cost})`,
    run: ({ input }) => input.toggleArtilleryMode(),
  },
  {
    id: 'smoke',
    isOrder: true,
    hotkey: { code: 'KeyM', label: 'M' },
    help: () => `Smoke Barrage ($${vars.smoke.cost})`,
    run: ({ input }) => input.toggleSmokeMode(),
  },

  // Camera
  {
    id: 'toggleMapZoom',
    hotkey: { code: 'Tab', label: 'Tab', preventDefault: true },
    help: 'Toggle tactical / full map',
    run: ({ input }) => input.toggleMapZoom(),
  },
  {
    id: 'jumpToAlert',
    hotkey: { code: 'Space', label: 'Space', preventDefault: true },
    help: 'Jump to last alert / ping',
    applies: ({ callbacks }) => !callbacks.isHelpOpen?.(),
    run: ({ input }) => void input.jumpToLastAlert(),
  },

  // System
  {
    id: 'pause',
    hotkey: { code: 'KeyP', label: 'P' },
    help: 'Pause offline skirmish',
    applies: ({ sim }) =>
      sim.dataSource !== 'MULTIPLAYER' &&
      sim.dataSource !== 'SPECTATOR' &&
      sim.dataSource !== 'REPLAY',
    run: ({ callbacks }) => callbacks.onTogglePause?.(),
  },
  {
    id: 'bugReport',
    hotkey: { code: 'F9', label: 'F9', shift: false, preventDefault: true },
    help: 'Pause & open Bug Report dialog',
    run: ({ callbacks }) => callbacks.onSaveBugReport?.(),
  },
  {
    id: 'perfStats',
    hotkey: { code: 'F9', label: 'Shift + F9', shift: true, preventDefault: true },
    help: 'Download GPU/perf stats JSON',
    run: ({ callbacks }) => callbacks.onDownloadPerfStats?.(),
  },
  {
    id: 'help',
    hotkey: { code: 'Slash', label: '?', shift: true, character: '?', preventDefault: true },
    help: 'Toggle this help screen',
    run: ({ callbacks }) => callbacks.onToggleHelp?.(),
  },
  {
    id: 'console',
    hotkey: { code: 'Slash', label: '/', shift: false, character: '/', preventDefault: true },
    help: 'Console',
    run: ({ callbacks }) => callbacks.onOpenConsole?.(),
  },
  {
    id: 'cancel',
    hotkey: { code: 'Escape', label: 'Esc' },
    help: 'Cancel mode / Close',
    run: ({ input }) => input.cancel(),
  },
];

export function getAction(id: string): Action {
  const action = ACTIONS.find((a) => a.id === id);
  if (!action) throw new Error(`There is no action ${id}`);
  return action;
}

function isAllowed(action: Action, { sim }: ActionContext): boolean {
  return !action.isOrder || sim.isPlaying;
}

/** The actions that have a button in the command bar now. */
export function shownActions(ctx: ActionContext): Action[] {
  return ACTIONS.filter((a) => isAllowed(a, ctx) && a.button?.isShown(ctx));
}

export function findActionForKey(
  e: Pick<KeyboardEvent, 'code' | 'key' | 'shiftKey'>,
  ctx: ActionContext
): Action | undefined {
  const matches = (key: Hotkey): boolean =>
    (key.character !== undefined && key.character === e.key) ||
    (key.code === e.code && (key.shift === undefined || key.shift === e.shiftKey));
  return ACTIONS.find(
    (a) => a.hotkey && matches(a.hotkey) && isAllowed(a, ctx) && (a.applies?.(ctx) ?? true)
  );
}

// --- Help screen ---

/** One row: actions that share a key, or the keys and text of something that is not an action. */
type HelpRow = { actions: string[] } | { keys: string; text: string };

export const HELP_SECTIONS: readonly { title: string; rows: readonly HelpRow[] }[] = [
  {
    title: 'Camera',
    rows: [
      { keys: 'WASD / Arrows / MMB', text: 'Pan camera' },
      { keys: 'Mouse Wheel', text: 'Zoom toward cursor' },
      { actions: ['toggleMapZoom'] },
      { actions: ['jumpToBase'] },
      { actions: ['jumpToAlert'] },
    ],
  },
  {
    title: 'Selection & Control Groups',
    rows: [
      { keys: 'LMB / Drag', text: 'Select unit(s) or building' },
      { keys: 'Double-Click', text: 'All visible of same type' },
      { keys: 'Shift + Click', text: 'Add / remove unit or building' },
      { keys: 'Click / Shift + Badge', text: 'Select only / remove unit type' },
      { keys: 'Ctrl + 1..9', text: 'Bind units or buildings' },
      { keys: '1..9', text: 'Recall control group' },
      { keys: 'Double-Tap 1..9', text: 'Recall & center camera' },
    ],
  },
  {
    title: 'Unit Orders',
    rows: [
      { keys: 'RMB', text: 'Move (preserves last formation, or ~square)' },
      { keys: 'RMB Drag + Wheel / Q,E / -,+', text: 'Formation move (distance = spacing, wheel/keys = rows)' },
      { keys: 'Shift + RMB', text: 'Queue order' },
      { actions: ['fortify'] },
      { keys: 'Cover', text: 'Forests & houses hide Infantry well, crops lightly' },
      { keys: 'High ground', text: 'Ground units see and shoot further from hills' },
      { keys: 'Pulses', text: 'Enemy gunfire heard: ◆ rifle or gun, ▲ rocket, ● tank cannon' },
      { actions: ['holdFire'] },
      { actions: ['unload', 'unfortify', 'ungarrison', 'eject'] },
      { actions: ['returnToBase'] },
      { actions: ['load'] },
      { keys: 'RMB own Helicopter', text: 'Infantry & Engineers board it' },
      { keys: 'Ctrl + RMB', text: 'Helicopters land there & let passengers out' },
      { actions: ['stop'] },
      { actions: ['cycleEngineer'] },
      { actions: ['artillery'] },
      { actions: ['smoke'] },
    ],
  },
  {
    title: 'Engineer',
    rows: [
      { actions: ['buildBarracks'] },
      { actions: ['buildFactory'] },
      { actions: ['buildHelipad'] },
      { actions: ['autoRepair'] },
      { actions: ['areaScrap'] },
      { keys: 'RMB House', text: 'Repair ours if damaged, else garrison (repairs it slowly)' },
      { keys: 'Ctrl + RMB House', text: 'Always garrison' },
    ],
  },
  {
    title: 'Production Buildings',
    rows: [
      { keys: PRODUCTION_KEYS.join(' / '), text: 'Queue unit (Barracks: Z=Inf, X=Eng)' },
      { keys: `Shift + ${PRODUCTION_KEYS.join(' / ')}`, text: 'Queue 5 units (or Shift + Click button)' },
      { keys: 'RMB Ground', text: 'Set rally point on selected' },
    ],
  },
  {
    title: 'Team & System',
    rows: [
      { keys: 'Alt + Drag', text: 'Freehand map drawing' },
      { actions: ['pause'] },
      { actions: ['bugReport'] },
      { actions: ['perfStats'] },
      { actions: ['help'] },
      { actions: ['console'] },
      { actions: ['cancel'] },
    ],
  },
];

export function describeHelpRow(row: HelpRow): { keys: string; text: string } {
  if ('keys' in row) return row;
  const actions = row.actions.map(getAction);
  return {
    keys: actions[0].hotkey!.label,
    text: actions.map((a) => (typeof a.help === 'function' ? a.help() : a.help)).join(' / '),
  };
}
