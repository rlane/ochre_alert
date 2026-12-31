import * as THREE from 'three';
import type { LowPolyGeometrySet } from '../geometries';
import { DecalRing } from '../instancing';
import { placed, placedOnSurface } from '../transforms';
import { random } from './random';

const MAX_RUBBLE_PILES = 128;
/** Nothing lies lower, so that water doesn't cover it. */
const MIN_HEIGHT = 0.32;

/** Where a crater goes: a point on the surface, and the surface's normal there. */
export interface CraterPlacement {
  y: number;
  nx: number;
  ny: number;
  nz: number;
  /** Replaces the radius of the explosion where that would be too large. */
  radius?: number;
}

export interface DecalEntrySnapshot {
  t: number;
  m: number[];
  x?: number;
  z?: number;
}

export interface DecalsSnapshot {
  craters: DecalEntrySnapshot[];
  rubble: DecalEntrySnapshot[];
  treads: DecalEntrySnapshot[];
}

interface DecalRingMeta {
  capacity: number;
  ticks: Int32Array;
  next: number;
  used: number;
  /** Optional XZ coordinates (for rubble dedupe). */
  xz?: Float32Array;
}

function collectChronological(
  ring: DecalRing,
  meta: DecalRingMeta
): DecalEntrySnapshot[] {
  const arr = ring.mesh.instanceMatrix.array as Float32Array;
  const out: DecalEntrySnapshot[] = [];
  const start = meta.used >= meta.capacity ? meta.next : 0;
  for (let k = 0; k < meta.used; k++) {
    const idx = (start + k) % meta.capacity;
    const entry: DecalEntrySnapshot = {
      t: meta.ticks[idx],
      m: Array.from(arr.subarray(idx * 16, idx * 16 + 16)),
    };
    if (meta.xz) {
      entry.x = meta.xz[idx * 2];
      entry.z = meta.xz[idx * 2 + 1];
    }
    out.push(entry);
  }
  return out;
}

function restoreRing(
  ring: DecalRing,
  meta: DecalRingMeta,
  items: readonly DecalEntrySnapshot[],
  matScratch: THREE.Matrix4
): void {
  ring.clear();
  meta.next = 0;
  meta.used = 0;
  const startIdx = Math.max(0, items.length - meta.capacity);
  for (let i = startIdx; i < items.length; i++) {
    const item = items[i];
    if (item.m.length !== 16) continue;
    matScratch.fromArray(item.m);
    const idx = ring.add(matScratch);
    meta.ticks[idx] = item.t;
    meta.next = (idx + 1) % meta.capacity;
    meta.used = Math.max(meta.used, idx + 1);
    if (meta.xz && item.x !== undefined && item.z !== undefined) {
      meta.xz[idx * 2] = item.x;
      meta.xz[idx * 2 + 1] = item.z;
    }
  }
  ring.flush();
}

/** What battles leave on the ground until something newer needs the space. */
export class Decals {
  public readonly meshes: readonly THREE.Object3D[];
  public currentSimTick = 0;
  private readonly craters: DecalRing;
  private readonly craterMeta: DecalRingMeta;
  private readonly rubble: DecalRing;
  private readonly rubbleXZ = new Float32Array(MAX_RUBBLE_PILES * 2);
  private readonly rubbleMeta: DecalRingMeta;
  private readonly treads: DecalRing;
  private readonly treadMeta: DecalRingMeta;
  private readonly matScratch = new THREE.Matrix4();

  constructor(geometries: LowPolyGeometrySet, craterTexture: THREE.Texture) {
    const craterGeometry = new THREE.PlaneGeometry(2.6, 2.6);
    craterGeometry.rotateX(-Math.PI * 0.5);
    this.craters = new DecalRing(
      craterGeometry,
      new THREE.MeshLambertMaterial({
        map: craterTexture,
        transparent: true,
        depthTest: true,
        depthWrite: false,
        polygonOffset: true,
        polygonOffsetFactor: -5,
        polygonOffsetUnits: -5,
      }),
      512,
      { renderOrder: 7 }
    );
    this.rubble = new DecalRing(
      geometries.rubblePile,
      new THREE.MeshLambertMaterial({ vertexColors: true }),
      MAX_RUBBLE_PILES,
      { castShadow: true, receiveShadow: true, renderOrder: 7 }
    );
    this.treads = new DecalRing(
      geometries.treadTrack,
      new THREE.MeshBasicMaterial({
        vertexColors: true,
        transparent: true,
        opacity: 0.34,
        depthWrite: false,
        polygonOffset: true,
        polygonOffsetFactor: -0.5,
        polygonOffsetUnits: -1,
      }),
      384,
      { renderOrder: 6 }
    );
    this.meshes = [this.craters.mesh, this.rubble.mesh, this.treads.mesh];
    this.craterMeta = { capacity: 512, ticks: new Int32Array(512), next: 0, used: 0 };
    this.rubbleMeta = {
      capacity: MAX_RUBBLE_PILES,
      ticks: new Int32Array(MAX_RUBBLE_PILES),
      next: 0,
      used: 0,
      xz: this.rubbleXZ,
    };
    this.treadMeta = { capacity: 384, ticks: new Int32Array(384), next: 0, used: 0 };
  }

  public get craterCount(): number {
    return this.craters.count;
  }

  public get rubbleCount(): number {
    return this.rubble.count;
  }

  public addCrater(
    x: number,
    y: number,
    z: number,
    radius: number,
    nx = 0,
    ny = 1,
    nz = 0
  ): void {
    const size = Math.max(0.6, Math.min(2.6, radius * 0.52));
    const angle = random() * Math.PI * 2;
    const index = this.craters.add(
      placedOnSurface(x, Math.max(MIN_HEIGHT, y), z, nx, ny, nz, angle, size)
    );
    this.craterMeta.ticks[index] = this.currentSimTick;
    this.craterMeta.next = (index + 1) % this.craterMeta.capacity;
    this.craterMeta.used = Math.max(this.craterMeta.used, index + 1);
  }

  public hasRubbleNear(x: number, z: number, radius: number): boolean {
    for (let i = 0; i < this.rubble.count; i++) {
      const dx = this.rubbleXZ[i * 2] - x;
      const dz = this.rubbleXZ[i * 2 + 1] - z;
      if (dx * dx + dz * dz <= radius * radius) return true;
    }
    return false;
  }

  /** Does nothing if there is some already. */
  public addRubble(x: number, y: number, z: number, size: number): void {
    if (this.hasRubbleNear(x, z, 1.8)) return;
    const angle = random() * Math.PI * 2;
    const index = this.rubble.add(
      placed(x, Math.max(MIN_HEIGHT, y), z, angle, size, size, size)
    );
    this.rubbleXZ[index * 2] = x;
    this.rubbleXZ[index * 2 + 1] = z;
    this.rubbleMeta.ticks[index] = this.currentSimTick;
    this.rubbleMeta.next = (index + 1) % this.rubbleMeta.capacity;
    this.rubbleMeta.used = Math.max(this.rubbleMeta.used, index + 1);
  }

  public addTreadTrack(x: number, y: number, z: number, rotY: number): void {
    const index = this.treads.add(placed(x, Math.max(MIN_HEIGHT, y) + 0.022, z, rotY));
    this.treadMeta.ticks[index] = this.currentSimTick;
    this.treadMeta.next = (index + 1) % this.treadMeta.capacity;
    this.treadMeta.used = Math.max(this.treadMeta.used, index + 1);
  }

  public rewindToTick(maxTick: number): void {
    const keepCraters = collectChronological(this.craters, this.craterMeta).filter(
      (e) => e.t <= maxTick
    );
    const keepRubble = collectChronological(this.rubble, this.rubbleMeta).filter(
      (e) => e.t <= maxTick
    );
    const keepTreads = collectChronological(this.treads, this.treadMeta).filter(
      (e) => e.t <= maxTick
    );
    restoreRing(this.craters, this.craterMeta, keepCraters, this.matScratch);
    restoreRing(this.rubble, this.rubbleMeta, keepRubble, this.matScratch);
    restoreRing(this.treads, this.treadMeta, keepTreads, this.matScratch);
  }

  public exportState(): DecalsSnapshot {
    return {
      craters: collectChronological(this.craters, this.craterMeta),
      rubble: collectChronological(this.rubble, this.rubbleMeta),
      treads: collectChronological(this.treads, this.treadMeta),
    };
  }

  public restoreState(snap: DecalsSnapshot | undefined): void {
    if (!snap) {
      this.clear();
      return;
    }
    restoreRing(this.craters, this.craterMeta, snap.craters, this.matScratch);
    restoreRing(this.rubble, this.rubbleMeta, snap.rubble, this.matScratch);
    restoreRing(this.treads, this.treadMeta, snap.treads, this.matScratch);
  }

  public flush(): void {
    this.craters.flush();
    this.rubble.flush();
    this.treads.flush();
  }

  public clear(): void {
    this.craters.clear();
    this.rubble.clear();
    this.treads.clear();
    this.craterMeta.next = this.craterMeta.used = 0;
    this.rubbleMeta.next = this.rubbleMeta.used = 0;
    this.treadMeta.next = this.treadMeta.used = 0;
  }

  /** Removes craters, rubble, and tread tracks matching `(x, z, radius)` (e.g. a collapsed bridge). */
  public clearArea(shouldRemove: (x: number, z: number, radius: number) => boolean): void {
    const syncMeta = (ring: DecalRing, meta: DecalRingMeta, removed: number): void => {
      if (removed > 0) {
        meta.used = ring.count;
        meta.next = ring.count % meta.capacity;
      }
    };

    const removedCraters = this.craters.removeWhere(
      (e, o) => {
        const radius = Math.hypot(e[o], e[o + 2]) * 1.3;
        return shouldRemove(e[o + 12], e[o + 14], radius);
      },
      (from, to) => {
        this.craterMeta.ticks[to] = this.craterMeta.ticks[from];
      }
    );
    syncMeta(this.craters, this.craterMeta, removedCraters);

    const removedRubble = this.rubble.removeWhere(
      (e, o) => {
        const radius = Math.hypot(e[o], e[o + 2]);
        return shouldRemove(e[o + 12], e[o + 14], radius);
      },
      (from, to) => {
        this.rubbleXZ[to * 2] = this.rubbleXZ[from * 2];
        this.rubbleXZ[to * 2 + 1] = this.rubbleXZ[from * 2 + 1];
        this.rubbleMeta.ticks[to] = this.rubbleMeta.ticks[from];
      }
    );
    syncMeta(this.rubble, this.rubbleMeta, removedRubble);

    const removedTreads = this.treads.removeWhere(
      (e, o) => shouldRemove(e[o + 12], e[o + 14], 0.6),
      (from, to) => {
        this.treadMeta.ticks[to] = this.treadMeta.ticks[from];
      }
    );
    syncMeta(this.treads, this.treadMeta, removedTreads);
  }
}
