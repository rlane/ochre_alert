import { expect, test } from 'vitest';
import { sculptedTerrainY } from './terrainMesh';

test('ground away from rivers keeps its simulated height', () => {
  expect(sculptedTerrainY(3.2, 5)).toBe(3.2);
});

test('banks slope down to the shore', () => {
  const bank = sculptedTerrainY(3.2, 0.5);
  expect(bank).toBeGreaterThan(sculptedTerrainY(3.2, 0));
  expect(bank).toBeLessThan(3.2);
});
