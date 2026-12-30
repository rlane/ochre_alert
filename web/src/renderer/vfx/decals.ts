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

/** What battles leave on the ground until something newer needs the space. */
export class Decals {
  public readonly meshes: readonly THREE.Object3D[];
  private readonly craters: DecalRing;
  private readonly rubble: DecalRing;
  private readonly rubbleXZ = new Float32Array(MAX_RUBBLE_PILES * 2);
  private readonly treads: DecalRing;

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
    this.craters.add(placedOnSurface(x, Math.max(MIN_HEIGHT, y), z, nx, ny, nz, angle, size));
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
  }

  public addTreadTrack(x: number, y: number, z: number, rotY: number): void {
    this.treads.add(placed(x, Math.max(MIN_HEIGHT, y) + 0.022, z, rotY));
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
  }

  /** Removes craters, rubble, and tread tracks matching `(x, z, radius)` (e.g. a collapsed bridge). */
  public clearArea(shouldRemove: (x: number, z: number, radius: number) => boolean): void {
    this.craters.removeWhere((e, o) => {
      const radius = Math.hypot(e[o], e[o + 2]) * 1.3;
      return shouldRemove(e[o + 12], e[o + 14], radius);
    });
    this.rubble.removeWhere(
      (e, o) => {
        const radius = Math.hypot(e[o], e[o + 2]);
        return shouldRemove(e[o + 12], e[o + 14], radius);
      },
      (from, to) => {
        this.rubbleXZ[to * 2] = this.rubbleXZ[from * 2];
        this.rubbleXZ[to * 2 + 1] = this.rubbleXZ[from * 2 + 1];
      }
    );
    this.treads.removeWhere((e, o) => shouldRemove(e[o + 12], e[o + 14], 0.6));
  }
}
