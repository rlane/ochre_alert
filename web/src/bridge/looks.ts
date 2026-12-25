import { CIVILIAN_DESIGNS, LOOK_END_ON } from './generated/balance';

/**
 * Height of the roof of each of `CIVILIAN_DESIGNS`, without masts and thin spires. The tests compare
 * them with the models.
 */
const ROOF_HEIGHTS: readonly number[] = [
  2.3, 2.9, 2.7, 2.6, 2.7, 2.2, 2.7, 2.0, // alpine small
  3.8, 2.7, 3.6, 4.0, 3.3, 4.6, 3.9, 3.3, // alpine large
  4.9, 3.1, 4.7, 4.4, 5.1, 6.0, 5.0, 6.3, // alpine block
  2.8, 1.7, 2.7, 3.0, 1.5, 3.0, 2.1, 1.6, // farmland small
  4.1, 3.8, 2.3, 2.6, 2.3, 2.1, 2.7, 4.4, // farmland large
  4.1, 5.7, 5.2, 3.5, 5.5, 6.5, 5.4, 2.2, // farmland block
  1.7, 2.5, 1.9, 2.5, 1.9, 2.7, 2.4, 3.5, // desert small
  3.0, 4.3, 2.8, 4.2, 2.4, 4.0, 2.3, 3.1, // desert large
  5.6, 4.5, 4.9, 4.2, 4.9, 4.9, 4.2, 3.6, // desert block
  8.0, 8.0, 7.5, 7.7, 7.7, 7.4, 7.2, 5.9, // desert tower
];

/**
 * The `look` of a building says which model it has and which way it stands: see
 * `crates/rts-sim/src/civilian.rs`. It is 0 for buildings that only come in one model.
 */
export function designIndexOf(look: number): number {
  return (look & ~LOOK_END_ON) - 1;
}

/** The name of a civilian design, such as `alpine-chapel`. */
export function designNameOf(look: number): string | undefined {
  return CIVILIAN_DESIGNS[designIndexOf(look)]?.[0];
}

export function isEndOn(look: number): boolean {
  return (look & LOOK_END_ON) !== 0;
}

/** Height of the roof, or undefined for buildings that only come in one model. */
export function roofHeightOf(look: number): number | undefined {
  return ROOF_HEIGHTS[designIndexOf(look)];
}

/** Tiles along the map's x and z, or undefined for buildings that only come in one model. */
export function footprintOf(look: number): readonly [number, number] | undefined {
  const design = CIVILIAN_DESIGNS[designIndexOf(look)];
  if (!design) return undefined;
  const [, , sizeX, sizeZ] = design;
  return isEndOn(look) ? [sizeZ, sizeX] : [sizeX, sizeZ];
}
