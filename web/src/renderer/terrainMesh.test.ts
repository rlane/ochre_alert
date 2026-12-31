import { expect, test } from 'vitest';
import {
  parseMapFeaturesJson,
  type BiomeKind,
} from '../bridge/mapFeatures';
import { biomePalette } from './biomes';
import { sculptedTerrainY } from './terrainMesh';

test('ground away from rivers keeps its simulated height', () => {
  expect(sculptedTerrainY(3.2, 5)).toBe(3.2);
});

test('banks slope down to the shore', () => {
  const bank = sculptedTerrainY(3.2, 0.5);
  expect(bank).toBeGreaterThan(sculptedTerrainY(3.2, 0));
  expect(bank).toBeLessThan(3.2);
});

test('all biome kinds resolve to distinct biome palettes', () => {
  const kinds: BiomeKind[] = [
    'Temperate',
    'Desert',
    'Snow',
    'IndustrialQuays',
    'Badlands',
    'TropicalAtoll',
  ];
  const names = kinds.map((k) => biomePalette(k).name);
  expect(new Set(names).size).toBe(kinds.length);
  expect(biomePalette('TropicalAtoll').palms).toBe(true);
  expect(biomePalette('TropicalAtoll').waterShoalRange).toBeGreaterThan(4);
  expect(biomePalette('Badlands').palms).toBe(false);
  expect(biomePalette('IndustrialQuays').bankWidth).toBeLessThan(2);
  const iqForest = biomePalette('IndustrialQuays').forestFloorColor;
  expect(iqForest).toBeDefined();
  expect(iqForest![1]).toBeGreaterThan(iqForest![0] * 2);
  expect(iqForest![1]).toBeGreaterThan(iqForest![2] * 2);
});

test('parseMapFeaturesJson preserves ocean_base, water_bodies, and cliff flat_top', () => {
  const parsed = parseMapFeaturesJson(
    JSON.stringify({
      schema_version: 1,
      biome: 'TropicalAtoll',
      ocean_base: true,
      rivers: [],
      water_bodies: [
        { x: 128, z: 128, rx: 24, rz: 18, angle_rad: 0.25, is_island: true },
      ],
      roads: [],
      junctions: [],
      bridges: [],
      plazas: [],
      cliffs: [
        {
          x: 64,
          z: 64,
          rx: 16,
          rz: 16,
          angle_rad: 0,
          top_height: 4.2,
          ramp_angle_rad: null,
          flat_top: true,
        },
      ],
      forest_species: 'Mixed',
    })
  );
  expect(parsed).not.toBeNull();
  expect(parsed?.biome).toBe('TropicalAtoll');
  expect(parsed?.ocean_base).toBe(true);
  expect(parsed?.water_bodies).toHaveLength(1);
  expect(parsed?.water_bodies?.[0].is_island).toBe(true);
  expect(parsed?.cliffs[0].flat_top).toBe(true);
});
