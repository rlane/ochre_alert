import { UnitFlags, UnitKind, UNIT_SIZE_SCALE } from '../../bridge/abi';
import { IconIndex } from '../iconAtlas';

/** Sizes of what is shown around a unit. */
export interface UnitLook {
  /** Radius of the ring when selected, and of the one that marks the player's own units. */
  selectionRing: number;
  ownUnitRing: number;
  /** Width of the health bar, and its height above the unit. */
  barWidth: number;
  barY: number;
  badgeSize: number;
}

const PERSON = {
  selectionRing: 0.9 * UNIT_SIZE_SCALE,
  ownUnitRing: 0.84 * UNIT_SIZE_SCALE,
  barWidth: 1.25 * UNIT_SIZE_SCALE,
  badgeSize: 0.62,
};
const VEHICLE = {
  selectionRing: 1.45 * UNIT_SIZE_SCALE,
  ownUnitRing: 1.38 * UNIT_SIZE_SCALE,
  barWidth: 2.0 * UNIT_SIZE_SCALE,
  badgeSize: 0.72,
};

export const UNIT_LOOKS: Record<UnitKind, UnitLook> = {
  [UnitKind.Engineer]: { ...PERSON, barY: 1.45 * UNIT_SIZE_SCALE },
  [UnitKind.Infantry]: { ...PERSON, barY: 1.45 * UNIT_SIZE_SCALE },
  [UnitKind.Tank]: { ...VEHICLE, barY: 1.9 * UNIT_SIZE_SCALE },
  [UnitKind.Helicopter]: { ...VEHICLE, barY: 2.1 * UNIT_SIZE_SCALE },
};

export interface IconLook {
  icon: IconIndex;
  /** Relative to `WorldFrame.iconScale`. */
  size: number;
}

const ENGINEER: IconLook = { icon: IconIndex.Engineer, size: 0.82 };
const INFANTRY: IconLook = { icon: IconIndex.Infantry, size: 0.76 };
const FORTIFIED_INFANTRY: IconLook = { icon: IconIndex.InfantryFortified, size: 0.92 };
const TANK: IconLook = { icon: IconIndex.Tank, size: 1.08 };
const LOADED_HELI: IconLook = { icon: IconIndex.HeliLoaded, size: 1.12 };
const EMPTY_HELI: IconLook = { icon: IconIndex.HeliEmpty, size: 1.12 };

export function unitIcon(kind: UnitKind, flags: number, rockets: number): IconLook {
  switch (kind) {
    case UnitKind.Engineer:
      return ENGINEER;
    case UnitKind.Infantry:
      return flags & UnitFlags.Fortified ? FORTIFIED_INFANTRY : INFANTRY;
    case UnitKind.Tank:
      return TANK;
    case UnitKind.Helicopter:
      return rockets > 0 ? LOADED_HELI : EMPTY_HELI;
  }
}

/** Height of the icon of a unit above it. */
export const UNIT_ICON_Y = 2.2;
/** How deep a fortified soldier stands in the sand bags. */
export const FORTIFIED_DEPTH = 0.1 * UNIT_SIZE_SCALE;
