import type { Kit } from './kit';

/** Decides hit points and garrison size, as `BuildingKind` does. */
export type SizeClass = 'small' | 'large' | 'block' | 'tower';
export type CivilianBiome = 'alpine' | 'farmland' | 'desert';

/** One model of a civilian building. */
export interface BuildingDesign {
  id: string;
  name: string;
  size: SizeClass;
  /** Meant to be rare: at most a few on one map. */
  landmark?: boolean;
  /** Tiles along x and z. */
  footprint: readonly [number, number];
  /** What it is, in a few words. */
  note: string;
  draw(kit: Kit): void;
}
