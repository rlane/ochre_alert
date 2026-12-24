import { describe, expect, it } from 'vitest';
import { BuildingKind } from '../../bridge/abi';
import { CIVILIAN_DESIGNS } from '../../bridge/generated/balance';
import { roofHeightOf } from '../../bridge/looks';
import { DESERT_BIOME, SNOW_BIOME, TEMPERATE_BIOME } from '../biomes';
import { ALL_DESIGNS, buildDesign, DESIGNS, type CivilianBiome, type SizeClass } from './index';
import { findRoof } from './roof';

const PALETTES = { alpine: SNOW_BIOME, farmland: TEMPERATE_BIOME, desert: DESERT_BIOME };
/** Tall buildings hide what is behind them; triangles cost time in the shadow pass too. */
const LIMITS: Record<SizeClass, { area: [number, number]; height: number; triangles: number }> = {
  small: { area: [6, 12], height: 4, triangles: 1300 },
  large: { area: [15, 25], height: 5.6, triangles: 2200 },
  block: { area: [28, 42], height: 7.4, triangles: 3200 },
  tower: { area: [49, 64], height: 8.8, triangles: 3600 },
};
/** Eaves and palm leaves above this may hang over the edge of the footprint a little. */
const TANK_HEIGHT = 1.3;
const SIZES: Record<CivilianBiome, SizeClass[]> = {
  alpine: ['small', 'large', 'block'],
  farmland: ['small', 'large', 'block'],
  desert: ['small', 'large', 'block', 'tower'],
};

const KINDS: Record<SizeClass, BuildingKind> = {
  small: BuildingKind.CivilianSmall,
  large: BuildingKind.CivilianLarge,
  block: BuildingKind.CivilianBlock,
  tower: BuildingKind.CivilianTower,
};

it('has the same designs as the simulation', () => {
  const designs = ALL_DESIGNS.map((d) => [d.id, KINDS[d.size], ...d.footprint, d.landmark ?? false]);
  expect(designs).toEqual(CIVILIAN_DESIGNS);
});

describe.each(Object.keys(DESIGNS) as CivilianBiome[])('%s buildings', (biome) => {
  it('has eight designs of each size, three of them landmarks', () => {
    for (const size of SIZES[biome]) {
      const designs = DESIGNS[biome].filter((d) => d.size === size);
      expect(designs).toHaveLength(8);
      expect(designs.filter((d) => d.landmark)).toHaveLength(3);
    }
    expect(DESIGNS[biome]).toHaveLength(SIZES[biome].length * 8);
    expect(new Set(DESIGNS[biome].map((d) => d.id)).size).toBe(DESIGNS[biome].length);
  });

  it.each(DESIGNS[biome].map((design) => [design.id, design] as const))('%s fits its footprint and budget', (_id, design) => {
    const geometry = buildDesign(design, PALETTES[biome]);
    const position = geometry.attributes.position;
    const [w, d] = design.footprint;
    let [low, high, onGround, overhead] = [Infinity, -Infinity, -Infinity, -Infinity];
    for (let i = 0; i < position.count; i++) {
      const y = position.getY(i);
      const beyond = Math.max(Math.abs(position.getX(i)) - w / 2, Math.abs(position.getZ(i)) - d / 2);
      [low, high] = [Math.min(low, y), Math.max(high, y)];
      if (y < TANK_HEIGHT) onGround = Math.max(onGround, beyond);
      else overhead = Math.max(overhead, beyond);
    }
    const limits = LIMITS[design.size];
    expect(w * d).toBeGreaterThanOrEqual(limits.area[0]);
    expect(w * d).toBeLessThanOrEqual(limits.area[1]);
    expect(onGround, 'tiles beyond the footprint').toBeLessThanOrEqual(0.02);
    expect(overhead, 'overhang').toBeLessThanOrEqual(0.25);
    expect(low).toBeGreaterThanOrEqual(-0.12);
    expect(high, 'height').toBeLessThanOrEqual(limits.height);
    const { height, y } = findRoof(geometry, w, d);
    expect(y).toBeGreaterThan(1);
    const listed = roofHeightOf(ALL_DESIGNS.indexOf(design) + 1);
    expect(Math.abs((listed ?? 0) - height), 'height in looks.ts').toBeLessThan(0.11);
    expect(geometry.attributes.position.count / 3, 'triangles').toBeLessThanOrEqual(limits.triangles);
  });
});
