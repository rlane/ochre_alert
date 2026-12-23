import * as THREE from 'three';
import { InstancedPool } from '../instancing';
import { placed } from '../transforms';
import { Slots, advance, restart, type Slot } from './slots';

const SECONDS = 0.52;

interface OrderRipple extends Slot {
  x: number;
  z: number;
  color: number;
}

/** Rings that close in on the spot where the player sent units. */
export class OrderRipples {
  private readonly pool: InstancedPool;
  private readonly slots = new Slots<OrderRipple>(32, () => ({
    active: false,
    age: 0,
    maxAge: 0,
    x: 0,
    z: 0,
    color: 0,
  }));
  private readonly color = new THREE.Color();

  constructor() {
    const geometry = new THREE.RingGeometry(0.72, 1.0, 20);
    geometry.rotateX(-Math.PI * 0.5);
    this.pool = new InstancedPool(
      geometry,
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        side: THREE.DoubleSide,
        transparent: true,
        opacity: 0.88,
        depthTest: false,
      }),
      this.slots.all.length,
      { colored: true, renderOrder: 23 }
    );
  }

  public get mesh(): THREE.Object3D {
    return this.pool.mesh;
  }

  public spawn(x: number, z: number, isAttack: boolean): void {
    const ripple = this.slots.startFree(SECONDS) ?? restart(this.slots.all[0], SECONDS);
    ripple.x = x;
    ripple.z = z;
    ripple.color = isAttack ? 0xff595e : 0x4ef28e;
  }

  public update(
    dt: number,
    frustumHalfH: number,
    sampleHeight: (x: number, z: number) => number
  ): void {
    this.pool.begin();
    const size = Math.max(1.2, frustumHalfH * 0.042);
    for (const ripple of this.slots.all) {
      if (!advance(ripple, dt)) continue;
      const { x, z } = ripple;
      const t = ripple.age / ripple.maxAge;
      const radius = size * (1.35 - t * 0.95);
      const y = Math.max(0.35, sampleHeight(x, z)) + 0.32;
      this.color.setHex(ripple.color).multiplyScalar(1.0 - t * 0.55);
      this.pool.add(placed(x, y, z, 0, radius, 1, radius), this.color);
    }
    this.pool.flush();
  }

  public clear(): void {
    this.slots.clear();
    this.pool.clear();
  }
}
