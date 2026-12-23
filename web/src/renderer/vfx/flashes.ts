import * as THREE from 'three';
import { InstancedPool } from '../instancing';
import { placed } from '../transforms';
import { Slots, advance, type Slot } from './slots';

/** A flash that lasts longer burns like a fire: it rises, and starts yellow instead of white. */
const FIRE_SECONDS = 0.12;

interface Flash extends Slot {
  x: number;
  y: number;
  z: number;
  size: number;
  color: number;
}

/** Muzzle flashes, and flames in explosions and on burning buildings. */
export class Flashes {
  private readonly pool = new InstancedPool(
    new THREE.OctahedronGeometry(0.45, 0),
    new THREE.MeshBasicMaterial({
      color: 0xffffff,
      transparent: true,
      opacity: 0.95,
      depthWrite: false,
    }),
    96,
    { colored: true, renderOrder: 18 }
  );
  private readonly slots = new Slots<Flash>(this.pool.capacity, () => ({
    active: false,
    age: 0,
    maxAge: 0,
    x: 0,
    y: 0,
    z: 0,
    size: 0,
    color: 0,
  }));
  private readonly color = new THREE.Color();

  public get mesh(): THREE.Object3D {
    return this.pool.mesh;
  }

  public spawn(
    x: number,
    y: number,
    z: number,
    size: number,
    color: number,
    seconds = 0.09
  ): void {
    const flash = this.slots.start(seconds);
    flash.x = x;
    flash.y = y;
    flash.z = z;
    flash.size = size;
    flash.color = color;
  }

  public update(dt: number): void {
    this.pool.begin();
    for (const flash of this.slots.all) {
      if (!advance(flash, dt)) continue;
      const { x, y, z } = flash;
      const t = flash.age / flash.maxAge;
      if (flash.maxAge > FIRE_SECONDS) {
        const size = flash.size * (1.05 - t * 0.55);
        this.color.setHex(t < 0.24 ? 0xffd166 : flash.color);
        this.pool.add(placed(x, y + t * 0.45, z, 0, size, size * 1.28, size), this.color);
      } else {
        const size = flash.size * (1.15 - t * 0.85);
        this.color.setHex(t < 0.45 ? 0xffffff : flash.color);
        this.pool.add(placed(x, y, z, 0, size, size, size), this.color);
      }
    }
    this.pool.flush();
  }

  public clear(): void {
    this.slots.clear();
    this.pool.clear();
  }
}
