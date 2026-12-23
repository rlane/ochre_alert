// Generated from the Rust simulation by crates/rts-sim/tests/client_constants.rs. Do not edit.
// To update: UPDATE_GOLDEN=1 cargo test -p rts-sim --test client_constants

import { BuildingKind, UnitKind } from './abi';

export const SIM_TICK_HZ = 20;
export const SIM_TICK_DT = 0.05;
export const DEFAULT_MAP_WIDTH = 256;
export const DEFAULT_MAP_HEIGHT = 256;
export const STARTING_CREDITS = 1500;
export const PASSIVE_INCOME_PER_SEC = 10;
export const DEFAULT_UNIT_CAP = 120;
export const ENGINEER_AUTO_REPAIR_RADIUS = 26;
export const HELI_MAX_ROCKETS = 8;
export const TANK_SHELL_GRAVITY = 18;
export const SAME_TEAM_BUILDING_KEEPOUT_TILES = 6;

export const ARTILLERY_COST = 1000;
export const ARTILLERY_COOLDOWN_SEC = 60;
export const ARTILLERY_IMPACT_DELAY_SEC = 15;
export const ARTILLERY_VISIBLE_RADIUS = 11.25;
export const ARTILLERY_SHROUD_RADIUS = 27;
export const SMOKE_COST = 500;
export const SMOKE_COOLDOWN_SEC = 30;
export const SMOKE_IMPACT_DELAY_SEC = 6;
export const SMOKE_VISIBLE_RADIUS = 11.25;
export const SMOKE_SHROUD_RADIUS = 27;
export const SMOKE_CLOUD_RADIUS = 7;
export const SMOKE_CLOUD_DURATION_SEC = 25;

/** Indexed by AI difficulty. */
export const AI_INCOME_MULTIPLIERS = [0.7, 1.0, 1.3, 1.6];

/** Extra credits per second per player per Oil Derrick, by team size. */
export const DERRICK_INCOME_PER_PLAYER = [3.0, 3.0, 2.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];

export const UNIT_COSTS: Record<UnitKind, number> = {
  [UnitKind.Engineer]: 100,
  [UnitKind.Infantry]: 80,
  [UnitKind.Tank]: 400,
  [UnitKind.Helicopter]: 650,
};

export const UNIT_SUPPLY: Record<UnitKind, number> = {
  [UnitKind.Engineer]: 1,
  [UnitKind.Infantry]: 1,
  [UnitKind.Tank]: 3,
  [UnitKind.Helicopter]: 4,
};

export const UNIT_MAX_HP: Record<UnitKind, number> = {
  [UnitKind.Engineer]: 60,
  [UnitKind.Infantry]: 80,
  [UnitKind.Tank]: 550,
  [UnitKind.Helicopter]: 260,
};

/** Range of the main weapon (rifle, cannon, rockets); 0 if unarmed. */
export const UNIT_WEAPON_RANGE: Record<UnitKind, number> = {
  [UnitKind.Engineer]: 0,
  [UnitKind.Infantry]: 16,
  [UnitKind.Tank]: 54,
  [UnitKind.Helicopter]: 21,
};

/** 0 for buildings that players cannot build. */
export const BUILDING_COSTS: Record<BuildingKind, number> = {
  [BuildingKind.Barracks]: 1200,
  [BuildingKind.Factory]: 2200,
  [BuildingKind.Helipad]: 2000,
  [BuildingKind.CivilianSmall]: 0,
  [BuildingKind.CivilianLarge]: 0,
  [BuildingKind.OilDerrick]: 0,
  [BuildingKind.CivilianBlock]: 0,
  [BuildingKind.CivilianTower]: 0,
};

export const BUILDING_MAX_HP: Record<BuildingKind, number> = {
  [BuildingKind.Barracks]: 2000,
  [BuildingKind.Factory]: 3000,
  [BuildingKind.Helipad]: 2500,
  [BuildingKind.CivilianSmall]: 900,
  [BuildingKind.CivilianLarge]: 1800,
  [BuildingKind.OilDerrick]: 10000,
  [BuildingKind.CivilianBlock]: 2800,
  [BuildingKind.CivilianTower]: 4500,
};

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

export const BUILDING_GARRISON_CAPACITY: Record<BuildingKind, number> = {
  [BuildingKind.Barracks]: 0,
  [BuildingKind.Factory]: 0,
  [BuildingKind.Helipad]: 0,
  [BuildingKind.CivilianSmall]: 6,
  [BuildingKind.CivilianLarge]: 12,
  [BuildingKind.OilDerrick]: 0,
  [BuildingKind.CivilianBlock]: 16,
  [BuildingKind.CivilianTower]: 20,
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
