import { expect, test } from 'vitest';
import { sculptedTerrainY } from './terrainMesh';

test('ground away from rivers keeps its simulated height', () => {
  expect(sculptedTerrainY(3.2, 5, 0)).toBe(3.2);
});

test('banks slope down to the shore, and seawalls tuck the ground below it', () => {
  const bank = sculptedTerrainY(3.2, 0.5, 0);
  expect(bank).toBeGreaterThan(sculptedTerrainY(3.2, 0, 0));
  expect(bank).toBeLessThan(3.2);
  expect(sculptedTerrainY(3.2, 0.5, 1)).toBeLessThan(bank);
});
