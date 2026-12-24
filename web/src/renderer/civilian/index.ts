import type * as THREE from 'three';
import type { BiomePalette } from '../biomes';
import { coverUpperFaces, mergeColoredParts } from '../geometries';
import { ALPINE_DESIGNS } from './alpine';
import { DESERT_DESIGNS } from './desert';
import type { BuildingDesign, CivilianBiome, SizeClass } from './design';
import { FARMLAND_DESIGNS } from './farmland';
import { Kit } from './kit';

export type { BuildingDesign, CivilianBiome, SizeClass } from './design';

/** Every civilian building the map generator can choose from, by biome. */
export const DESIGNS: Record<CivilianBiome, readonly BuildingDesign[]> = {
  alpine: ALPINE_DESIGNS,
  farmland: FARMLAND_DESIGNS,
  desert: DESERT_DESIGNS,
};

/** In the order of `CIVILIAN_DESIGNS`, by which the simulation knows them. */
export const ALL_DESIGNS: readonly BuildingDesign[] = [
  ...ALPINE_DESIGNS,
  ...FARMLAND_DESIGNS,
  ...DESERT_DESIGNS,
];

/** Snow settles on roofs and balconies above this height, but not on the ground around the walls. */
const SNOW_LINE: Record<SizeClass, number> = { small: 1, large: 1, block: 1, tower: 1.5 };

/** The parts of a design, before they are merged into one geometry. */
export function drawDesign(design: BuildingDesign): Kit {
  const kit = new Kit();
  design.draw(kit);
  kit.separate();
  return kit;
}

export function buildDesign(design: BuildingDesign, palette: BiomePalette): THREE.BufferGeometry {
  const geometry = mergeColoredParts(drawDesign(design).parts);
  if (palette.snowCover !== null) coverUpperFaces(geometry, palette.snowCover, SNOW_LINE[design.size]);
  return geometry;
}
