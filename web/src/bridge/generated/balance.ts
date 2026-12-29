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
export const UNIT_SIZE_SCALE = 0.67;
export const REWIND_TIER1_WINDOW = 1200;
export const REWIND_TIER1_STEP = 100;
export const REWIND_TIER2A_WINDOW = 6000;
export const REWIND_TIER2A_STEP = 600;
export const REWIND_TIER2B_WINDOW = 24000;
export const REWIND_TIER2B_STEP = 2400;
export const REWIND_TIER2C_STEP = 6000;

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
  [BuildingKind.Bridge]: [4, 4],
};

/** Models of civilian buildings, in the order in which a building's `look` counts them from 1:
 * ID, kind, size along x and z, and whether it is a landmark. */
export const CIVILIAN_DESIGNS: readonly (readonly [string, BuildingKind, number, number, boolean])[] = [
  ['alpine-log-cabin', BuildingKind.CivilianSmall, 3, 3, false],
  ['alpine-tall-chalet', BuildingKind.CivilianSmall, 3, 2, false],
  ['alpine-painted-house', BuildingKind.CivilianSmall, 3, 3, false],
  ['alpine-a-frame', BuildingKind.CivilianSmall, 3, 3, false],
  ['alpine-hay-barn', BuildingKind.CivilianSmall, 3, 3, true],
  ['alpine-crooked-farmhouse', BuildingKind.CivilianSmall, 4, 3, false],
  ['alpine-chapel', BuildingKind.CivilianSmall, 3, 2, true],
  ['alpine-ski-hire', BuildingKind.CivilianSmall, 4, 3, true],
  ['alpine-family-chalet', BuildingKind.CivilianLarge, 5, 4, false],
  ['alpine-long-farm', BuildingKind.CivilianLarge, 7, 3, false],
  ['alpine-gabled-row', BuildingKind.CivilianLarge, 6, 3, false],
  ['alpine-half-timbered', BuildingKind.CivilianLarge, 5, 4, false],
  ['alpine-stone-manor', BuildingKind.CivilianLarge, 5, 4, false],
  ['alpine-village-church', BuildingKind.CivilianLarge, 6, 3, true],
  ['alpine-fire-station', BuildingKind.CivilianLarge, 5, 4, true],
  ['alpine-cable-car', BuildingKind.CivilianLarge, 6, 4, true],
  ['alpine-stepped-flats', BuildingKind.CivilianBlock, 6, 6, false],
  ['alpine-courtyard-farm', BuildingKind.CivilianBlock, 6, 6, false],
  ['alpine-cross-gable', BuildingKind.CivilianBlock, 6, 5, false],
  ['alpine-arcade-houses', BuildingKind.CivilianBlock, 7, 5, false],
  ['alpine-ski-flats', BuildingKind.CivilianBlock, 7, 5, false],
  ['alpine-parish-church', BuildingKind.CivilianBlock, 7, 5, true],
  ['alpine-grand-hotel', BuildingKind.CivilianBlock, 7, 6, true],
  ['alpine-town-hall', BuildingKind.CivilianBlock, 6, 6, true],
  ['farmland-clapboard-farmhouse', BuildingKind.CivilianSmall, 3, 3, false],
  ['farmland-ranch-house', BuildingKind.CivilianSmall, 4, 3, false],
  ['farmland-foursquare', BuildingKind.CivilianSmall, 3, 3, false],
  ['farmland-saltbox', BuildingKind.CivilianSmall, 3, 3, false],
  ['farmland-mobile-home', BuildingKind.CivilianSmall, 4, 2, false],
  ['farmland-schoolhouse', BuildingKind.CivilianSmall, 3, 3, true],
  ['farmland-farm-stand', BuildingKind.CivilianSmall, 3, 3, true],
  ['farmland-wind-pump', BuildingKind.CivilianSmall, 3, 3, true],
  ['farmland-gambrel-barn', BuildingKind.CivilianLarge, 6, 4, false],
  ['farmland-victorian', BuildingKind.CivilianLarge, 5, 4, false],
  ['farmland-machine-shed', BuildingKind.CivilianLarge, 5, 4, false],
  ['farmland-stable', BuildingKind.CivilianLarge, 7, 3, false],
  ['farmland-storefronts', BuildingKind.CivilianLarge, 5, 4, false],
  ['farmland-gas-station', BuildingKind.CivilianLarge, 6, 4, true],
  ['farmland-diner', BuildingKind.CivilianLarge, 7, 3, true],
  ['farmland-church', BuildingKind.CivilianLarge, 6, 3, true],
  ['farmland-dairy', BuildingKind.CivilianBlock, 7, 6, false],
  ['farmland-grain-bins', BuildingKind.CivilianBlock, 6, 6, false],
  ['farmland-main-street', BuildingKind.CivilianBlock, 6, 6, false],
  ['farmland-garden-flats', BuildingKind.CivilianBlock, 7, 5, false],
  ['farmland-feed-mill', BuildingKind.CivilianBlock, 7, 5, false],
  ['farmland-grain-elevator', BuildingKind.CivilianBlock, 7, 4, true],
  ['farmland-courthouse', BuildingKind.CivilianBlock, 6, 6, true],
  ['farmland-motel', BuildingKind.CivilianBlock, 7, 6, true],
  ['desert-courtyard-house', BuildingKind.CivilianSmall, 3, 3, false],
  ['desert-terrace-house', BuildingKind.CivilianSmall, 3, 3, false],
  ['desert-vaulted-house', BuildingKind.CivilianSmall, 4, 3, false],
  ['desert-beehive-house', BuildingKind.CivilianSmall, 3, 3, false],
  ['desert-unfinished-house', BuildingKind.CivilianSmall, 3, 3, false],
  ['desert-corner-shop', BuildingKind.CivilianSmall, 3, 3, true],
  ['desert-shrine', BuildingKind.CivilianSmall, 3, 3, true],
  ['desert-wind-catcher', BuildingKind.CivilianSmall, 3, 3, true],
  ['desert-riad', BuildingKind.CivilianLarge, 5, 5, false],
  ['desert-walk-up', BuildingKind.CivilianLarge, 4, 4, false],
  ['desert-shophouses', BuildingKind.CivilianLarge, 6, 3, false],
  ['desert-merchant-house', BuildingKind.CivilianLarge, 5, 4, false],
  ['desert-villa', BuildingKind.CivilianLarge, 6, 4, false],
  ['desert-mosque', BuildingKind.CivilianLarge, 5, 4, true],
  ['desert-souk', BuildingKind.CivilianLarge, 7, 3, true],
  ['desert-supermarket', BuildingKind.CivilianLarge, 6, 4, true],
  ['desert-slab-flats', BuildingKind.CivilianBlock, 7, 5, false],
  ['desert-court-flats', BuildingKind.CivilianBlock, 6, 6, false],
  ['desert-terrace-flats', BuildingKind.CivilianBlock, 6, 6, false],
  ['desert-arcade-block', BuildingKind.CivilianBlock, 6, 6, false],
  ['desert-deco-flats', BuildingKind.CivilianBlock, 6, 6, false],
  ['desert-grand-mosque', BuildingKind.CivilianBlock, 7, 6, true],
  ['desert-resort-hotel', BuildingKind.CivilianBlock, 7, 6, true],
  ['desert-mall', BuildingKind.CivilianBlock, 7, 6, true],
  ['desert-twin-towers', BuildingKind.CivilianTower, 8, 8, false],
  ['desert-stepped-office', BuildingKind.CivilianTower, 8, 8, false],
  ['desert-round-tower', BuildingKind.CivilianTower, 7, 7, false],
  ['desert-slab-tower', BuildingKind.CivilianTower, 9, 6, false],
  ['desert-lattice-office', BuildingKind.CivilianTower, 7, 7, false],
  ['desert-sail-hotel', BuildingKind.CivilianTower, 8, 7, true],
  ['desert-palace-hotel', BuildingKind.CivilianTower, 8, 8, true],
  ['desert-broadcast-centre', BuildingKind.CivilianTower, 8, 7, true],
];
/** Bit of a `look` for a building that stands a quarter turn round. */
export const LOOK_END_ON = 128;

export const BUILDING_PRODUCES: Record<BuildingKind, readonly UnitKind[]> = {
  [BuildingKind.Barracks]: [UnitKind.Engineer, UnitKind.Infantry],
  [BuildingKind.Factory]: [UnitKind.Tank],
  [BuildingKind.Helipad]: [UnitKind.Helicopter],
  [BuildingKind.CivilianSmall]: [],
  [BuildingKind.CivilianLarge]: [],
  [BuildingKind.OilDerrick]: [],
  [BuildingKind.CivilianBlock]: [],
  [BuildingKind.CivilianTower]: [],
  [BuildingKind.Bridge]: [],
};
