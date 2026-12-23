import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import { TerrainKind } from '../bridge/abi';
import { emptyMapFeatures, type MapFeatures } from '../bridge/mapFeatures';
import { SNOW_BIOME, TEMPERATE_BIOME, type BiomePalette } from './biomes';
import { buildFoliagePropsVisuals } from './foliageProps';
import { createConifer } from './geometries';
import { placeVillageDecor } from './villageDecor';

const SIZE = 64;

/** A brick street through the middle, with a square on it, and nothing else. */
const village: MapFeatures = {
  ...emptyMapFeatures(),
  roads: [{ kind: 'BrickStreet', width: 5, points: [[4, 32], [60, 32]], crosswalks: [] }],
  round_squares: [{ x: 32, z: 32, radius: 7 }],
};

const decor = placeVillageDecor(village, () => true);

function build(palette: BiomePalette, features = village) {
  const n = SIZE * SIZE;
  const visuals = buildFoliagePropsVisuals(
    SIZE,
    SIZE,
    new Float32Array(n).fill(1),
    new Uint8Array(n).fill(TerrainKind.Open),
    new Float32Array(n).fill(20),
    features,
    createConifer(null),
    palette
  );
  const draw = () => {
    visuals.syncFow(new Uint8Array(n), true, true);
    const meshes = visuals.group.children as THREE.InstancedMesh[];
    return meshes.flatMap((mesh) =>
      Array.from({ length: mesh.count }, (_, i) => {
        const matrix = new THREE.Matrix4();
        mesh.getMatrixAt(i, matrix);
        const { min, max } = new THREE.Box3()
          .setFromBufferAttribute(mesh.geometry.attributes.position as THREE.BufferAttribute)
          .applyMatrix4(matrix);
        return { x: matrix.elements[12], z: matrix.elements[14], height: max.y - Math.max(1, min.y) };
      })
    );
  };
  return { visuals, draw };
}

describe('village decorations', () => {
  it('are of every kind, and the same each time', () => {
    expect(new Set(decor.map(({ kind }) => kind)).size).toBe(4);
    expect(placeVillageDecor(village, () => true)).toEqual(decor);
  });

  it('stay off the street and the square', () => {
    const drawn = build(SNOW_BIOME).draw();
    expect(drawn.length).toBeGreaterThan(20);
    for (const { x, z } of drawn) {
      expect(Math.abs(z - 32), `at ${x}, ${z}`).toBeGreaterThan(2.5);
      expect(Math.hypot(x - 32, z - 32), `at ${x}, ${z}`).toBeGreaterThan(7);
    }
  });

  it('are only in snow, and only in villages', () => {
    expect(build(TEMPERATE_BIOME).draw()).toEqual([]);
    expect(build(SNOW_BIOME, emptyMapFeatures()).draw()).toEqual([]);
  });

  it('make way for buildings and come back after them', () => {
    const { visuals, draw } = build(SNOW_BIOME);
    const before = draw();
    visuals.clearUnder([{ x: 32, z: 16, halfX: 8, halfZ: 8 }]);
    const during = draw();
    expect(during.length).toBeLessThan(before.length);
    expect(during.some(({ x, z }) => Math.abs(x - 32) < 8 && Math.abs(z - 16) < 8)).toBe(false);
    visuals.clearUnder([]);
    expect(draw()).toEqual(before);
  });

  it('are flat after a tank drove over them, and stay so', () => {
    const { visuals, draw } = build(SNOW_BIOME);
    const before = draw();
    for (const { x, z } of before.slice(0, 10)) visuals.crushUnder(x + 0.5, z, 0.7);
    const after = draw();
    expect(after).toHaveLength(before.length);
    after.slice(0, 10).forEach(({ height }, i) => {
      expect(height).toBeLessThan(before[i].height * 0.6);
    });
    visuals.crushUnder(before[0].x, before[0].z, 0);
    expect(draw()).toEqual(after);
  });
});
