/**
 * The game variables of the current match, such as costs and ranges. Cheats can change them in the
 * middle of it, so read `vars` whenever a value is needed, and don't keep copies.
 */

import { BuildingKind, UnitKind } from './generated/abi';
import { DEFAULT_GAME_VARS } from './generated/gameVars';

export type GameVars = typeof DEFAULT_GAME_VARS;

export let vars: GameVars = DEFAULT_GAME_VARS;

/** Without an argument, goes back to the defaults. */
export function setGameVars(values: GameVars = DEFAULT_GAME_VARS): void {
  vars = values;
}

export function unitVars(kind: UnitKind): GameVars['units']['tank'] {
  const { units } = vars;
  switch (kind) {
    case UnitKind.Engineer:
      return units.engineer;
    case UnitKind.Infantry:
      return units.infantry;
    case UnitKind.Tank:
      return units.tank;
    case UnitKind.Helicopter:
      return units.helicopter;
  }
}

function buildingVars(kind: BuildingKind): { max_hp: number; cost?: number; garrison?: number } {
  const { buildings } = vars;
  switch (kind) {
    case BuildingKind.Barracks:
      return buildings.barracks;
    case BuildingKind.Factory:
      return buildings.factory;
    case BuildingKind.Helipad:
      return buildings.helipad;
    case BuildingKind.CivilianSmall:
      return buildings.civilian_small;
    case BuildingKind.CivilianLarge:
      return buildings.civilian_large;
    case BuildingKind.CivilianBlock:
      return buildings.civilian_block;
    case BuildingKind.CivilianTower:
      return buildings.civilian_tower;
    case BuildingKind.OilDerrick:
      return buildings.oil_derrick;
    case BuildingKind.Bridge:
      return buildings.bridge;
  }
}

export function buildingMaxHp(kind: BuildingKind): number {
  return buildingVars(kind).max_hp;
}

/** 0 for buildings that players cannot build. */
export function buildingCost(kind: BuildingKind): number {
  return buildingVars(kind).cost ?? 0;
}

/** How many infantry fit inside. */
export function garrisonCapacity(kind: BuildingKind): number {
  return buildingVars(kind).garrison ?? 0;
}

/** Range of the main weapon (rifle, cannon, rockets); 0 if unarmed. */
export function weaponRange(kind: UnitKind): number {
  switch (kind) {
    case UnitKind.Engineer:
      return 0;
    case UnitKind.Infantry:
      return vars.weapons.rifle.range;
    case UnitKind.Tank:
      return vars.weapons.tank_cannon.range;
    case UnitKind.Helicopter:
      return vars.weapons.heli_rocket.range;
  }
}

/** Range of the unit's active weapon, accounting for Infantry Bazooka mode. */
export function unitWeaponRange(kind: UnitKind, bazookaMode: boolean): number {
  if (kind === UnitKind.Infantry && bazookaMode) {
    return vars.weapons.bazooka.range;
  }
  return weaponRange(kind);
}

/** Direct vision range of a unit at height `y`, matching the simulation's high-ground rule. */
export function directVisionRange(kind: UnitKind, y: number): number {
  const base = unitVars(kind).vision;
  if (kind === UnitKind.Helicopter) return base;
  return base + Math.max(0, y - 1) * vars.fog.high_ground_vision;
}

/** What to multiply the range with for a unit at height `y`, as the simulation does. */
export function highGroundRangeMult(kind: UnitKind, y: number): number {
  if (kind === UnitKind.Helicopter) return 1;
  return 1 + Math.max(0, y - 1) * vars.fog.high_ground_range;
}

/** Credits per second that a derrick gives each player of a team with `playersPerTeam`. */
export function derrickIncome(playersPerTeam: number): number {
  const { income_solo, income_small_team, income_large_team } = vars.oil_derrick;
  if (playersPerTeam <= 1) return income_solo;
  return playersPerTeam <= 4 ? income_small_team : income_large_team;
}
