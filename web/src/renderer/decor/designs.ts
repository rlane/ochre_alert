import type * as THREE from 'three';
import type { BiomePalette } from '../biomes';
import { coverUpperFaces, mergeColoredParts } from '../geometries';
import { ALPINE_DECOR } from './alpine';
import { DESERT_DECOR } from './desert';
import { FARMLAND_DECOR } from './farmland';
import { INDUSTRIAL_DECOR } from './industrial';
import { Sketch, type DecorBiome, type DecorDesign, type Patch } from './sketch';
import { TROPICAL_DECOR } from './tropical';

export type { DecorBiome, DecorDesign } from './sketch';

/** Decorations by the look of the map that they are for. */
export const DECOR: Record<DecorBiome, readonly DecorDesign[]> = {
  alpine: ALPINE_DECOR,
  farmland: FARMLAND_DECOR,
  desert: DESERT_DECOR,
  industrial: INDUSTRIAL_DECOR,
  tropical: TROPICAL_DECOR,
};

export interface DecorModel {
  /** Null if everything lies flat on the ground. */
  solid: THREE.BufferGeometry | null;
  patches: Patch[];
}

export function buildDecor(design: DecorDesign, palette: BiomePalette): DecorModel {
  const sketch = new Sketch();
  design.draw(sketch);
  const corners = sketch.parts.map(({ geo }) => ({
    count: geo.index?.count ?? geo.attributes.position.count,
    isBlade: sketch.blades.has(geo),
  }));
  const solid = sketch.parts.length > 0 ? mergeColoredParts(sketch.parts) : null;
  if (solid && palette.snowCover !== null && design.id !== 'lantern') {
    coverUpperFaces(solid, palette.snowCover, 0.9, 0.8);
  }
  solid?.deleteAttribute('aTeamMask');
  let start = 0;
  for (const { count, isBlade } of corners) {
    if (isBlade) for (let i = start; i < start + count; i++) solid!.attributes.normal.setXYZ(i, 0, 1, 0);
    start += count;
  }
  return { solid, patches: sketch.patches };
}
