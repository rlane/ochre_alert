import type { BuildingKind, UnitKind } from './abi';

interface Queueable {
  /** Do it after the orders that the units already have. */
  shiftQueue?: boolean;
}

/** `undefined` means toggle. */
export type Enable = boolean | undefined;

/**
 * Everything the player can order, like `PlayerCommand` in `crates/rts-sim/src/types.rs`.
 *
 * To add a command, add it here, in both encoders (`toRingCommand` in `commandRing.ts` for the
 * local simulation, `writeCommand` in `../net/commandWire.ts` for the server) and in `commands.ts`,
 * which the UI calls. The compiler reports a missing encoder.
 *
 * The local simulation acts on its own selection and ignores the unit IDs, except of `build`.
 */
export type GameCommand =
  | ({ type: 'move'; unitIds: number[]; x: number; z: number } & Queueable)
  | ({
      type: 'formationMove';
      unitIds: number[];
      /** Anchor point (front line for drag, or center when `centered` is true). */
      x0: number;
      z0: number;
      x1: number;
      z1: number;
      /** Target formation depth in rows (0 or omitted = default ~square). */
      depth?: number;
      /** Explicit spacing multiplier [1.0..2.7]; if omitted, derived from drag length. */
      spacingMult?: number;
      /** True to center the formation on (x0, z0) instead of anchoring the front line there. */
      centered?: boolean;
    } & Queueable)
  | ({ type: 'attackEntity'; unitIds: number[]; targetId: number } & Queueable)
  | { type: 'stop'; unitIds: number[] }
  | { type: 'fortify'; unitIds: number[]; enable: Enable }
  | { type: 'holdFire'; unitIds: number[]; enable: Enable }
  | ({ type: 'garrison'; unitIds: number[]; buildingId: number } & Queueable)
  | { type: 'ungarrison'; buildingId: number }
  /**
   * The infantry and engineers board the helicopters. `targetId` is one more unit, or 0; if it is
   * a helicopter, only that one takes passengers.
   */
  | ({ type: 'loadTransport'; unitIds: number[]; targetId: number } & Queueable)
  /** Without `at`, each helicopter lets its passengers out where it is. */
  | ({
      type: 'unloadTransport';
      unitIds: number[];
      at?: { x: number; z: number };
    } & Queueable)
  /** `buildingId` 0 means the nearest. */
  | ({ type: 'repairAtBuilding'; unitIds: number[]; buildingId: number } & Queueable)
  | { type: 'ejectDocked'; buildingId: number }
  | ({
      type: 'build';
      engineerId: number;
      kind: BuildingKind;
      x: number;
      z: number;
    } & Queueable)
  | ({ type: 'repairOrAssist'; engineerIds: number[]; buildingId: number } & Queueable)
  | ({ type: 'repairUnit'; engineerIds: number[]; unitId: number } & Queueable)
  | ({
      type: 'collectScrap';
      engineerIds: number[];
      scrapId: number;
      x: number;
      z: number;
    } & Queueable)
  | {
      type: 'engineerAuto';
      engineerIds: number[];
      repair: boolean;
      scrap: boolean;
      /** Around where to collect scrap. */
      centerX: number;
      centerZ: number;
    }
  | { type: 'queueUnit'; buildingId: number; kind: UnitKind }
  | { type: 'cancelQueue'; buildingId: number; slot: number }
  | { type: 'setRally'; buildingId: number; x: number; z: number }
  | { type: 'artilleryCall'; x: number; z: number }
  | { type: 'smokeCall'; x: number; z: number };

/** Where commands go in a multiplayer match. */
export interface CommandSink {
  sendCommand(command: GameCommand): void;
}

/** How both encoders write `Enable`. */
export function enableCode(enable: Enable): number {
  if (enable === undefined) return 0;
  return enable ? 1 : 2;
}

/** Tight-to-loose RMB-drag constants matching `crates/rts-sim/src/formation.rs`. */
export const DRAG_TIGHT_TILES = 3.0;
export const DRAG_LOOSE_TILES = 22.0;
export const DRAG_MAX_SPACING_MULT = 2.7;
const PACKED_FORMATION_BASE = 1000.0;

/** Maps player drag length (in tiles) to a tight-to-loose spacing multiplier `[1.0, 2.7]`. */
export function dragLenToSpacingMult(dragLen: number): number {
  const t = Math.max(0, Math.min(1, (dragLen - DRAG_TIGHT_TILES) / (DRAG_LOOSE_TILES - DRAG_TIGHT_TILES)));
  return 1.0 + (DRAG_MAX_SPACING_MULT - 1.0) * t;
}

/** Default approximately square depth (rows per archetype), matching `default_formation_depth`. */
export function defaultFormationDepth(maxGroupCount: number, numGroups = 1): number {
  if (maxGroupCount <= 1) return 1;
  const eff = maxGroupCount / Math.max(1, numGroups);
  return Math.max(1, Math.min(maxGroupCount, Math.round(Math.sqrt(eff))));
}

/** Packs `(spacingMult, depth, centered)` into the negative `spacing: f32` sentinel. */
export function encodePlayerFormationSpacing(
  spacingMult: number,
  depth: number,
  centered: boolean
): number {
  const spNorm = Math.max(
    0,
    Math.min(1, (spacingMult - 1.0) / (DRAG_MAX_SPACING_MULT - 1.0))
  );
  const spQ = Math.round(spNorm * 255) & 0xff;
  const dQ = Math.max(0, Math.min(127, Math.round(depth))) & 0x7f;
  const cBit = centered ? 1 : 0;
  const code = cBit | (dQ << 1) | (spQ << 8);
  return -(PACKED_FORMATION_BASE + code);
}

/**
 * Direction and spacing for a formation move. Matches `rts-sim::formation`:
 * - Negative values in `(-1000, 0)` carry `-dragLen` with default ~square depth and front anchor.
 * - Negative values `<= -1000` carry packed `(centered, depth, spacingMult)`.
 */
export function formationParams(
  c: Extract<GameCommand, { type: 'formationMove' }>
): { facing: number; spacing: number } {
  const dx = c.x1 - c.x0;
  const dz = c.z1 - c.z0;
  const len = Math.max(0.1, Math.hypot(dx, dz));
  const facing = Math.atan2(dz, dx);
  const depth = c.depth ?? 0;
  const centered = Boolean(c.centered);
  if (depth === 0 && !centered && c.spacingMult === undefined) {
    return { facing, spacing: -Math.min(500, len) };
  }
  const spacingMult = c.spacingMult ?? dragLenToSpacingMult(len);
  return { facing, spacing: encodePlayerFormationSpacing(spacingMult, depth, centered) };
}
