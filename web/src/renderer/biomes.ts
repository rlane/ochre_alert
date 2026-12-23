import type { BiomeKind } from '../bridge/mapFeatures';

export type Rgb = readonly [number, number, number];

/** Colour of a ground texture in sRGB bytes: a base, plus how far three sizes of noise move each channel. */
export interface SurfaceTone {
  base: Rgb;
  macro: Rgb;
  mid: Rgb;
  grain: Rgb;
}

/** Linear-space multipliers for paved surfaces, and the paint of avenue centre lines. */
export interface Paving {
  avenue: Rgb;
  street: Rgb;
  square: Rgb;
  centreLine: Rgb;
}

/**
 * Everything that makes one biome look different from another. Colours of units, buildings
 * that players own, and effects are the same everywhere.
 */
export interface BiomePalette {
  name: 'temperate' | 'snow' | 'desert';
  light: {
    skyColor: number;
    groundBounce: number;
    skyIntensity: number;
    sunColor: number;
    sunIntensity: number;
    fillColor: number;
    fillIntensity: number;
  };
  /** The main ground cover: grass, snow or sand. */
  ground: SurfaceTone & {
    /** Earth showing through between tufts, and how strongly. */
    bare: Rgb;
    bareStrength: number;
    /** Added to scattered single pixels, such as wildflowers. */
    speck: Rgb;
    bumpStrength: number;
    /** Height of wind ripples; 0 for none. */
    ripples: number;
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
  /** Forest trees are palms, and palms and dry scrub decorate squares and open ground. */
  palms: boolean;
  paving: Paving;
  /** Snow lying on the upper faces of trees, rocks and civilian roofs. */
  snowCover: number | null;
}

export const PLAIN_PAVING: Paving = {
  avenue: [1, 1, 1],
  street: [1, 1, 1],
  square: [1, 1, 1],
  centreLine: [0.88, 0.72, 0.22],
};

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
    ripples: 0,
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
  palms: false,
  paving: PLAIN_PAVING,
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
    ripples: 0,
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
  palms: false,
  paving: PLAIN_PAVING,
  snowCover: 0xf7fbff,
};

/** Hot, dry city: rippled sand, pale stone, dark avenues between lighter side streets. */
export const DESERT_BIOME: BiomePalette = {
  name: 'desert',
  light: {
    skyColor: 0xfff0d8,
    groundBounce: 0x6e5a40,
    skyIntensity: 0.92,
    sunColor: 0xffeccc,
    sunIntensity: 1.68,
    fillColor: 0xffe8d0,
    fillIntensity: 0.52,
  },
  ground: {
    base: [190, 158, 108],
    macro: [18, 16, 12],
    mid: [8, 7, 5],
    grain: [12, 11, 8],
    bare: [180, 142, 90],
    bareStrength: 1.4,
    speck: [-34, -30, -22],
    bumpStrength: 1.6,
    ripples: 0.5,
  },
  dirt: { base: [150, 114, 72], macro: [30, 25, 18], mid: [24, 20, 15], grain: [18, 15, 12] },
  cliff: { base: [92, 54, 28], lit: [62, 46, 30] },
  bank: { base: [186, 156, 104], macro: [24, 20, 16], mid: [14, 12, 10], grain: [14, 12, 10] },
  groundTintLow: [0.9, 0.87, 0.82],
  groundTintHigh: [1.06, 1.05, 1.02],
  forestFloorTint: [0.8, 0.86, 0.78],
  wornPatches: 0.12,
  wetBank: 0.6,
  cliffCover: 0.15,
  waterDeep: [0.010, 0.085, 0.115],
  waterMid: [0.020, 0.150, 0.180],
  waterShoal: [0.070, 0.300, 0.300],
  waterFoam: [0.34, 0.46, 0.44],
  coniferTints: [0x8fae58, 0x9db862, 0x84a24e],
  broadleafTints: [0x8fae58, 0x9db862, 0xa8b45e],
  shrubTints: [0xb09a58, 0xa38c50, 0x98934e],
  rockTints: [0xc89c68, 0xb88c5c, 0xd4aa74],
  palms: true,
  paving: {
    avenue: [1.6, 1.5, 1.48],
    street: [4.2, 3.75, 3.3],
    square: [2.1, 1.75, 1.2],
    centreLine: [0.87, 0.73, 0.42],
  },
  snowCover: null,
};

export function biomePalette(kind: BiomeKind): BiomePalette {
  switch (kind) {
    case 'Snow':
      return SNOW_BIOME;
    case 'Desert':
      return DESERT_BIOME;
    default:
      return TEMPERATE_BIOME;
  }
}
