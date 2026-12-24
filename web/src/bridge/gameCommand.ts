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
      /** Where the line starts and ends. */
      x0: number;
      z0: number;
      x1: number;
      z1: number;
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

/**
 * Direction and spacing for a formation along a dragged line. A negative spacing means the length
 * of the line: see `rts-sim::drag_line_to_formation_params`.
 */
export function formationParams(
  { x0, z0, x1, z1 }: Extract<GameCommand, { type: 'formationMove' }>
): { facing: number; spacing: number } {
  const dx = x1 - x0;
  const dz = z1 - z0;
  return { facing: Math.atan2(dz, dx), spacing: -Math.max(0.1, Math.hypot(dx, dz)) };
}
