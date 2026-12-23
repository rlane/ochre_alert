import * as THREE from 'three';
import { describe, expect, test } from 'vitest';
import { DecalRing, InstancedAttributes, InstancedPool, LineBuffer } from './instancing';
import { placed, placedAlong, placedOnSurface } from './transforms';

const geometry = new THREE.BufferGeometry();
const material = new THREE.MeshBasicMaterial();
const red = new THREE.Color(1, 0, 0);

const xOf = (mesh: THREE.InstancedMesh, index: number) => mesh.instanceMatrix.array[index * 16 + 12];

describe('InstancedPool', () => {
  test('draws and uploads only what was added since begin', () => {
    const pool = new InstancedPool(geometry, material, 4, { colored: true });
    for (const x of [1, 2, 3]) pool.add(placed(x, 0, 0), red);
    pool.flush();
    expect(pool.mesh.count).toBe(3);

    pool.begin();
    pool.add(placed(9, 0, 0), red);
    expect(pool.mesh.count).toBe(3); // Until the flush
    pool.flush();
    expect(pool.mesh.count).toBe(1);
    expect(xOf(pool.mesh, 0)).toBe(9);
    expect(pool.mesh.instanceMatrix.updateRanges).toEqual([{ start: 0, count: 16 }]);
    expect(pool.mesh.instanceColor?.updateRanges).toEqual([{ start: 0, count: 3 }]);
  });

  test('ignores what does not fit', () => {
    const pool = new InstancedPool(geometry, material, 2);
    for (const x of [1, 2, 3]) pool.add(placed(x, 0, 0));
    pool.flush();
    expect(pool.isFull).toBe(true);
    expect(pool.mesh.count).toBe(2);
    expect(xOf(pool.mesh, 1)).toBe(2);
  });

  test('uploads nothing when empty', () => {
    const pool = new InstancedPool(geometry, material, 2);
    const { version } = pool.mesh.instanceMatrix;
    pool.flush();
    expect(pool.mesh.instanceMatrix.version).toBe(version);
  });
});

describe('DecalRing', () => {
  test('replaces the oldest when full, and uploads what changed', () => {
    const ring = new DecalRing(geometry, material, 3);
    expect([1, 2, 3].map((x) => ring.add(placed(x, 0, 0)))).toEqual([0, 1, 2]);
    ring.flush();
    expect(ring.add(placed(4, 0, 0))).toBe(0);
    ring.flush();
    expect(ring.count).toBe(3);
    expect([0, 1, 2].map((i) => xOf(ring.mesh, i))).toEqual([4, 2, 3]);
    expect(ring.mesh.instanceMatrix.updateRanges).toEqual([{ start: 0, count: 16 }]);

    const { version } = ring.mesh.instanceMatrix;
    ring.flush();
    expect(ring.mesh.instanceMatrix.version).toBe(version);
  });

  test('starts over after clear', () => {
    const ring = new DecalRing(geometry, material, 3);
    ring.add(placed(1, 0, 0));
    ring.clear();
    expect(ring.count).toBe(0);
    expect(ring.add(placed(2, 0, 0))).toBe(0);
    expect(ring.mesh.count).toBe(1);
  });
});

test('LineBuffer keeps segments whole', () => {
  const lines = new LineBuffer(2, new THREE.LineBasicMaterial({ vertexColors: true }), 5);
  for (const x of [1, 2, 3]) lines.add(x, 0, 0, x, 1, 0, red);
  lines.flush();
  expect(lines.count).toBe(2);
  expect(lines.mesh.geometry.drawRange.count).toBe(4);
  expect(Array.from(lines.mesh.geometry.attributes.position.array)).toEqual([
    1, 0, 0, 1, 1, 0, 2, 0, 0, 2, 1, 0,
  ]);
  expect(Array.from(lines.mesh.geometry.attributes.color.array.slice(9))).toEqual([1, 0, 0]);
});

test('InstancedAttributes writes each attribute in its own size', () => {
  const instances = new InstancedAttributes(new THREE.PlaneGeometry(1, 1), 2, { aPos: 3, aSize: 1 });
  for (const x of [1, 2, 3]) {
    if (!instances.add()) continue;
    instances.set('aPos', x, x + 0.5, x + 0.75);
    instances.set('aSize', x * 10);
  }
  instances.flush();
  const { aPos, aSize, uv } = instances.geometry.attributes;
  expect(instances.geometry.instanceCount).toBe(2);
  expect(Array.from(aPos.array)).toEqual([1, 1.5, 1.75, 2, 2.5, 2.75]);
  expect(Array.from(aSize.array)).toEqual([10, 20]);
  expect(uv).toBeDefined();
});

describe('transforms', () => {
  const apply = (m: THREE.Matrix4, x: number, y: number, z: number) =>
    new THREE.Vector3(x, y, z).applyMatrix4(m).toArray().map((v) => Math.round(v * 1e6) / 1e6 + 0);

  test('placedAlong turns +Z into the direction', () => {
    expect(apply(placedAlong(1, 2, 3, 5, 0, 0, 1, 1, 2), 0, 0, 1)).toEqual([3, 2, 3]);
    expect(apply(placedAlong(1, 2, 3, 0, 0, 0, 1, 1, 1), 0, 0, 1)).toEqual([1, 2, 4]);
  });

  test('placedOnSurface turns +Y into the normal', () => {
    expect(apply(placedOnSurface(0, 0, 0, 2, 0, 0, 1.2, 3), 0, 1, 0)).toEqual([1, 0, 0]);
  });
});
