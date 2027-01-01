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

function build(
  palette: BiomePalette,
  features = village,
  types = new Uint8Array(SIZE * SIZE).fill(TerrainKind.Open)
) {
  const n = SIZE * SIZE;
  const visuals = buildFoliagePropsVisuals(
    SIZE,
    SIZE,
    new Float32Array(n).fill(1),
    types,
    new Float32Array(n).fill(20),
    features,
    createConifer(null),
    palette
  );
  const draw = () => {
    visuals.syncFow(new Uint8Array(n), types, true, true);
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

  it('restores crushed props on rewind and export/restore round-trip', () => {
    const { visuals, draw } = build(SNOW_BIOME);
    const before = draw();
    visuals.crushUnder(before[0].x + 0.2, before[0].z, 0.5, 100);
    visuals.crushUnder(before[1].x + 0.2, before[1].z, 1.0, 500);
    const saved = visuals.exportCrushed();
    expect(saved.items.length).toBeGreaterThanOrEqual(2);

    visuals.rewindCrushed(200);
    const afterRewind = draw();
    expect(afterRewind[0].height).toBeLessThan(before[0].height * 0.6);
    expect(afterRewind[1].height).toBeCloseTo(before[1].height, 3);

    // Rewound prop can be crushed again.
    visuals.crushUnder(before[1].x + 0.2, before[1].z, 0.2, 300);
    expect(draw()[1].height).toBeLessThan(before[1].height * 0.6);

    visuals.restoreCrushed(saved);
    const restored = draw();
    expect(restored[0].height).toBeLessThan(before[0].height * 0.6);
    expect(restored[1].height).toBeLessThan(before[1].height * 0.6);
  });
});

describe('crops', () => {
  const field: MapFeatures = {
    ...emptyMapFeatures(),
    fields: [{ x: 32, z: 32, half_x: 10, half_z: 10, angle_rad: 0.3, kind: 'grain' }],
  };
  const isFlattened = (x: number) => x < 32;
  const flatten = (types: Uint8Array) => {
    for (let i = 0; i < types.length; i++) {
      if (isFlattened(i % SIZE)) types[i] = TerrainKind.FlattenedCrops;
    }
  };

  it('lie down where they are flattened, and only there', () => {
    const types = new Uint8Array(SIZE * SIZE).fill(TerrainKind.Crops);
    const { draw } = build(TEMPERATE_BIOME, field, types);
    const before = draw();
    expect(before.length).toBeGreaterThan(20);
    flatten(types);
    const after = draw();
    expect(after).toHaveLength(before.length);
    after.forEach(({ x, height }, i) => {
      // Clumps on the border may go either way.
      if (x < 31) expect(height).toBeLessThan(before[i].height * 0.3);
      if (x > 33) expect(height).toBe(before[i].height);
    });
  });

  it('show a track that is one tile wide, wherever it is', () => {
    for (let row = 28; row < 36; row++) {
      const types = new Uint8Array(SIZE * SIZE).fill(TerrainKind.Crops);
      const { draw } = build(TEMPERATE_BIOME, { ...field, fields: [{ ...field.fields![0], angle_rad: 0 }] }, types);
      const before = draw();
      types.fill(TerrainKind.FlattenedCrops, row * SIZE, (row + 1) * SIZE);
      const flat = draw().filter(({ height }, i) => height < before[i].height * 0.3);
      expect(flat.length, `row ${row}`).toBeGreaterThan(8);
      for (const { z } of flat) expect(Math.abs(z - row - 0.5)).toBeLessThanOrEqual(1);
    }
  });

  it('look the same if they were flattened before the terrain was built', () => {
    const types = new Uint8Array(SIZE * SIZE).fill(TerrainKind.Crops);
    const { draw } = build(TEMPERATE_BIOME, field, types);
    flatten(types);
    expect(build(TEMPERATE_BIOME, field, types).draw()).toEqual(draw());
  });

  it('stand back up after invalidateFoliage when terrain reverts', () => {
    const types = new Uint8Array(SIZE * SIZE).fill(TerrainKind.Crops);
    const { visuals, draw } = build(TEMPERATE_BIOME, field, types);
    const before = draw();
    expect(before.length).toBeGreaterThan(20);
    flatten(types);
    const flat = draw();
    expect(flat.some(({ x, height }, i) => x < 31 && height < before[i].height * 0.3)).toBe(true);

    types.fill(TerrainKind.Crops);
    visuals.invalidateFoliage();
    const restored = draw();
    expect(restored).toEqual(before);
  });

  it('smoothly fades decorative shrubs, snowdrifts, and snowmen with altitude instead of popping', () => {
    const { visuals } = build(SNOW_BIOME);
    const meshes = visuals.group.children as THREE.InstancedMesh[];
    expect(meshes.length).toBeGreaterThanOrEqual(4); // tree, rock, drift, snowman

    visuals.setCanopyVisible(true, 18);
    const midOpaque = meshes.filter((m) => (m.material as THREE.MeshLambertMaterial).opacity === 1);
    expect(midOpaque.length).toBe(meshes.length);

    visuals.setCanopyVisible(true, 50);
    const fading = meshes.filter((m) => {
      const mat = m.material as THREE.MeshLambertMaterial;
      return mat.transparent && mat.opacity > 0.2 && mat.opacity < 0.8 && m.visible;
    });
    expect(fading.length).toBeGreaterThanOrEqual(2);

    visuals.setCanopyVisible(true, 68);
    const hidden = meshes.filter((m) => !m.visible);
    expect(hidden.length).toBe(fading.length);
    // Trees and rocks stay visible at strategic zoom.
    const visible = meshes.filter((m) => m.visible);
    expect(visible.length).toBeGreaterThanOrEqual(2);
  });
});
