import { expect, test } from 'vitest';
import { TEMPERATE_BIOME } from './biomes';
import { createProceduralTextureSuite } from './proceduralTextures';

/** Mean colour difference between column (or row) `i` and the next one, wrapping at the edge. */
function stepAt(data: ArrayLike<number>, size: number, i: number, alongU: boolean): number {
  const next = (i + 1) % size;
  let sum = 0;
  for (let j = 0; j < size; j++) {
    const a = alongU ? j * size + i : i * size + j;
    const b = alongU ? j * size + next : next * size + j;
    for (let c = 0; c < 3; c++) sum += Math.abs(data[a * 4 + c] - data[b * 4 + c]);
  }
  return sum / (size * 3);
}

// Temperate only: its strong grass blades show a seam best, and making the textures takes seconds.
test('ground cover and dirt have no seam where they repeat', { timeout: 30_000 }, () => {
  const suite = createProceduralTextureSuite(TEMPERATE_BIOME, 1);
  for (const name of ['grassAlbedo', 'grassNormal', 'dirtAlbedo', 'dirtNormal'] as const) {
    const { data, width } = suite[name].image as { data: Uint8Array; width: number };
    for (const alongU of [true, false]) {
      let largest = 0;
      for (let i = 0; i < width - 1; i++) largest = Math.max(largest, stepAt(data, width, i, alongU));
      const edge = stepAt(data, width, width - 1, alongU);
      expect(edge, `${name} along ${alongU ? 'u' : 'v'}`).toBeLessThanOrEqual(largest * 1.02);
    }
  }
  suite.dispose();
});
