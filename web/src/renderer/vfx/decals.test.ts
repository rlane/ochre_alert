import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import type { LowPolyGeometrySet } from '../geometries';
import { DecalRing } from '../instancing';
import { Decals } from './decals';

function makeDecals(): Decals {
  const box = new THREE.BoxGeometry(1, 1, 1);
  const plane = new THREE.PlaneGeometry(1, 1);
  const geometries = {
    rubblePile: box,
    treadTrack: plane,
  } as unknown as LowPolyGeometrySet;
  const texture = new THREE.DataTexture(new Uint8Array([0, 0, 0, 255]), 1, 1);
  return new Decals(geometries, texture);
}

describe('DecalRing.removeWhere', () => {
  it('compacts surviving instances in place and resets count when all removed', () => {
    const ring = new DecalRing(
      new THREE.PlaneGeometry(1, 1),
      new THREE.MeshBasicMaterial(),
      8
    );
    const addAt = (x: number, z: number) => {
      const m = new THREE.Matrix4().makeTranslation(x, 0, z);
      ring.add(m);
    };
    addAt(10, 10);
    addAt(50, 50);
    addAt(20, 20);
    addAt(52, 50);

    const removed = ring.removeWhere((e, o) => Math.abs(e[o + 12] - 50) < 5);
    expect(removed).toBe(2);
    expect(ring.count).toBe(2);
    expect(ring.mesh.count).toBe(2);

    const arr = ring.mesh.instanceMatrix.array as Float32Array;
    expect(arr[12]).toBeCloseTo(10);
    expect(arr[14]).toBeCloseTo(10);
    expect(arr[16 + 12]).toBeCloseTo(20);
    expect(arr[16 + 14]).toBeCloseTo(20);

    expect(ring.removeWhere(() => true)).toBe(2);
    expect(ring.count).toBe(0);
    expect(ring.mesh.count).toBe(0);
  });
});

describe('Decals.clearArea', () => {
  it('removes craters, rubble, and treads in a collapsed bridge zone while keeping dry-land decals', () => {
    const decals = makeDecals();

    decals.addCrater(50, 1.5, 50, 3.0);
    decals.addCrater(52, 1.5, 50, 3.0);
    decals.addCrater(10, 1.0, 10, 3.0);

    decals.addRubble(50, 1.5, 50, 1.2);
    decals.addRubble(10, 1.0, 10, 1.2);

    decals.addTreadTrack(50, 1.5, 50, 0);
    decals.addTreadTrack(10, 1.0, 10, 0);

    expect(decals.craterCount).toBe(3);
    expect(decals.rubbleCount).toBe(2);
    expect(decals.hasRubbleNear(50, 50, 1.5)).toBe(true);
    expect(decals.hasRubbleNear(10, 10, 1.5)).toBe(true);

    decals.clearArea((x, z) => Math.abs(x - 50) < 5 && Math.abs(z - 50) < 5);

    expect(decals.craterCount).toBe(1);
    expect(decals.rubbleCount).toBe(1);
    expect(decals.hasRubbleNear(10, 10, 1.5)).toBe(true);
    expect(decals.hasRubbleNear(50, 50, 1.5)).toBe(false);
  });
});
