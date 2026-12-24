// Generated from the Rust simulation by crates/rts-sim/tests/client_constants.rs. Do not edit.
// To update: UPDATE_GOLDEN=1 cargo test -p rts-sim --test client_constants

import { BuildingKind, UnitKind } from './abi';

export const SIM_TICK_HZ = 20;
export const SIM_TICK_DT = 0.05;
export const DEFAULT_MAP_WIDTH = 256;
export const DEFAULT_MAP_HEIGHT = 256;
export const STARTING_CREDITS = 1500;
export const TANK_SHELL_GRAVITY = 18;
export const SAME_TEAM_BUILDING_KEEPOUT_TILES = 6;

/** Indexed by AI difficulty. */
export const AI_INCOME_MULTIPLIERS = [0.7, 1.0, 1.3, 1.6];

/** Size in tiles along X and Z. */
export const BUILDING_FOOTPRINTS: Record<BuildingKind, readonly [number, number]> = {
  [BuildingKind.Barracks]: [4, 4],
  [BuildingKind.Factory]: [5, 5],
  [BuildingKind.Helipad]: [4, 4],
  [BuildingKind.CivilianSmall]: [3, 3],
  [BuildingKind.CivilianLarge]: [5, 4],
  [BuildingKind.OilDerrick]: [4, 4],
  [BuildingKind.CivilianBlock]: [6, 6],
  [BuildingKind.CivilianTower]: [8, 8],
};

export const BUILDING_PRODUCES: Record<BuildingKind, readonly UnitKind[]> = {
  [BuildingKind.Barracks]: [UnitKind.Engineer, UnitKind.Infantry],
  [BuildingKind.Factory]: [UnitKind.Tank],
  [BuildingKind.Helipad]: [UnitKind.Helicopter],
  [BuildingKind.CivilianSmall]: [],
  [BuildingKind.CivilianLarge]: [],
  [BuildingKind.OilDerrick]: [],
  [BuildingKind.CivilianBlock]: [],
  [BuildingKind.CivilianTower]: [],
};
