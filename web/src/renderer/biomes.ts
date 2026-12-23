import type { BiomeKind } from '../bridge/mapFeatures';

export type Rgb = readonly [number, number, number];

/** Colour of a ground texture in sRGB bytes: a base, plus how far three sizes of noise move each channel. */
export interface SurfaceTone {
  base: Rgb;
  macro: Rgb;
  mid: Rgb;
  grain: Rgb;
}

/**
 * Everything that makes one biome look different from another. Colours of roads, units, buildings
 * that players own, and effects are the same everywhere.
 */
export interface BiomePalette {
  name: 'temperate' | 'snow';
  light: {
    skyColor: number;
    groundBounce: number;
    skyIntensity: number;
    sunColor: number;
    sunIntensity: number;
    fillColor: number;
    fillIntensity: number;
  };
  /** The main ground cover: grass or snow. */
  ground: SurfaceTone & {
    /** Earth showing through between tufts, and how strongly. */
    bare: Rgb;
    bareStrength: number;
    /** Added to scattered single pixels, such as wildflowers. */
    speck: Rgb;
    bumpStrength: number;
  };
  /** Dirt tracks, clearings and tilled soil. */
  dirt: SurfaceTone;
  cliff: { base: Rgb; lit: Rgb };
  bank: SurfaceTone;
  /** Multiplies the ground cover in low and high patches of large-scale noise. */
  groundTintLow: Rgb;
  groundTintHigh: Rgb;
  forestFloorTint: Rgb;
  /** Strength of the worn dirt patches in open ground. */
  wornPatches: number;
  /** How much the ground darkens where it is wet, right at the waterline. */
  wetBank: number;
  /** How far ground cover spreads over the flatter parts of cliffs. */
  cliffCover: number;
  // Water colours are linear-space
  waterDeep: Rgb;
  waterMid: Rgb;
  waterShoal: Rgb;
  waterFoam: Rgb;
  // Per-instance tint multipliers (paired with shaded vertex colors in geometries/foliageProps)
  coniferTints: readonly number[];
  broadleafTints: readonly number[];
  shrubTints: readonly number[];
  rockTints: readonly number[];
  /** Snow lying on the upper faces of trees, rocks and civilian roofs. */
  snowCover: number | null;
}

/** Temperate countryside and river town, the Red Alert 2 look. */
export const TEMPERATE_BIOME: BiomePalette = {
  name: 'temperate',
  light: {
    skyColor: 0xdcedff,
    groundBounce: 0x374736,
    skyIntensity: 0.92,
    sunColor: 0xfff3d8,
    sunIntensity: 1.68,
    fillColor: 0xd6e6ff,
    fillIntensity: 0.52,
  },
  ground: {
    base: [74, 114, 46],
    macro: [34, 30, 10],
    mid: [32, 40, 18],
    grain: [14, 16, 10],
    bare: [106, 86, 56],
    bareStrength: 2.1,
    speck: [48, 46, 24],
    bumpStrength: 2.2,
  },
  dirt: { base: [122, 97, 69], macro: [34, 28, 20], mid: [26, 22, 16], grain: [18, 14, 12] },
  cliff: { base: [108, 102, 92], lit: [48, 44, 38] },
  bank: { base: [158, 141, 108], macro: [28, 24, 20], mid: [14, 12, 10], grain: [16, 14, 12] },
  groundTintLow: [0.84, 0.99, 0.82],
  groundTintHigh: [1.16, 1.09, 0.82],
  forestFloorTint: [0.62, 0.74, 0.64],
  wornPatches: 0.32,
  wetBank: 0.85,
  cliffCover: 0,
  // Deep RA2 slate-navy
  waterDeep: [0.010, 0.042, 0.112],
  waterMid: [0.019, 0.078, 0.178],
  waterShoal: [0.044, 0.165, 0.255],
  waterFoam: [0.19, 0.32, 0.42],
  coniferTints: [0xeaf4e6, 0xd4e8ce, 0xf2f2da, 0xc8deca],
  broadleafTints: [0x7eb856, 0x9cc862, 0x69a44a, 0xb8ca5c, 0xc4ac54],
  shrubTints: [0x6ea84d, 0x86ba5c, 0x5d9444],
  rockTints: [0xcac6bc, 0xb6b4ac, 0xd8d0c2],
  snowCover: null,
};

/**
 * Deep winter in the mountains. The ground texture is much darker than snow should look, because
 * the sun and tone mapping brighten it: health bars and selection rings must stay brighter.
 */
export const SNOW_BIOME: BiomePalette = {
  name: 'snow',
  light: {
    skyColor: 0xdce9ff,
    groundBounce: 0x56657a,
    skyIntensity: 0.92,
    sunColor: 0xfff0dc,
    sunIntensity: 1.55,
    fillColor: 0xd6e6ff,
    fillIntensity: 0.52,
  },
  ground: {
    base: [184, 197, 213],
    macro: [22, 18, 13],
    mid: [9, 8, 7],
    grain: [6, 6, 6],
    bare: [156, 173, 198],
    bareStrength: 1.2,
    speck: [26, 26, 26],
    bumpStrength: 1.1,
  },
  dirt: { base: [112, 101, 88], macro: [30, 28, 26], mid: [26, 24, 22], grain: [18, 17, 16] },
  cliff: { base: [70, 77, 90], lit: [50, 52, 56] },
  bank: { base: [172, 194, 210], macro: [22, 20, 18], mid: [14, 13, 12], grain: [10, 10, 10] },
  groundTintLow: [0.82, 0.91, 1.04],
  groundTintHigh: [1.05, 1.03, 0.99],
  forestFloorTint: [0.74, 0.8, 0.88],
  wornPatches: 0,
  wetBank: 0.45,
  cliffCover: 0.85,
  waterDeep: [0.010, 0.040, 0.074],
  waterMid: [0.024, 0.084, 0.130],
  waterShoal: [0.080, 0.215, 0.285],
  waterFoam: [0.50, 0.62, 0.70],
  coniferTints: [0xc4d8cc, 0xb0c8bc, 0xd0dcd0, 0xa4c0b4],
  broadleafTints: [0x8c7a66, 0x9a8874, 0x7c6c5c],
  shrubTints: [0x6f8a70, 0x7d957c, 0x627c66],
  rockTints: [0x8f98a6, 0x808997, 0x9ca4b0],
  snowCover: 0xf7fbff,
};

export function biomePalette(kind: BiomeKind): BiomePalette {
  return kind === 'Snow' ? SNOW_BIOME : TEMPERATE_BIOME;
}
