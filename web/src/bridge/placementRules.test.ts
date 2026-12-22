import { expect, test } from 'vitest';
import { footprintTileBounds } from './placementRules';

test('covers exactly the footprint for even and odd sizes', () => {
  expect(footprintTileBounds(10, 20, 4, 4)).toEqual({ minX: 8, maxX: 11, minZ: 18, maxZ: 21 });
  // An odd size on an integer centre straddles one more tile: 7.5..12.5.
  expect(footprintTileBounds(10, 20, 5, 5)).toEqual({ minX: 7, maxX: 12, minZ: 17, maxZ: 22 });
  expect(footprintTileBounds(10.5, 20.5, 5, 5)).toEqual({ minX: 8, maxX: 12, minZ: 18, maxZ: 22 });
});
