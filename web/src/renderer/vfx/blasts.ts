import * as THREE from 'three';
import { InstancedPool } from '../instancing';
import { placed } from '../transforms';
import { Slots, advance, type Slot } from './slots';

const MAX_BLASTS = 128;

interface Blast extends Slot {
  x: number;
  y: number;
  z: number;
  radius: number;
  color: number;
}

/** The fireball of an explosion, with a shock wave that spreads on the ground. */
export class Blasts {
  public readonly meshes: readonly THREE.Object3D[];
  private readonly rings: InstancedPool;
  private readonly cores: InstancedPool;
  private readonly slots = new Slots<Blast>(MAX_BLASTS, () => ({
    active: false,
    age: 0,
    maxAge: 0,
    x: 0,
    y: 0,
    z: 0,
    radius: 0,
    color: 0,
  }));
  private readonly color = new THREE.Color();

  constructor() {
    const ringGeometry = new THREE.RingGeometry(0.68, 1.0, 20);
    ringGeometry.rotateX(-Math.PI * 0.5);
    this.rings = new InstancedPool(
      ringGeometry,
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        side: THREE.DoubleSide,
        transparent: true,
        opacity: 0.82,
        depthWrite: false,
      }),
      MAX_BLASTS,
      { colored: true, renderOrder: 16 }
    );
    this.cores = new InstancedPool(
      new THREE.IcosahedronGeometry(0.75, 0),
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        opacity: 0.88,
        depthWrite: false,
      }),
      MAX_BLASTS,
      { colored: true, renderOrder: 17 }
    );
    this.meshes = [this.rings.mesh, this.cores.mesh];
  }

  /** `y` is the height of the ground. Does nothing if too many are playing. */
  public spawn(
    x: number,
    y: number,
    z: number,
    radius: number,
    color: number,
    seconds: number
  ): void {
    const blast = this.slots.startFree(seconds);
    if (!blast) return;
    blast.x = x;
    blast.y = y;
    blast.z = z;
    blast.radius = radius;
    blast.color = color;
  }

  public update(dt: number): void {
    this.rings.begin();
    this.cores.begin();
    for (const blast of this.slots.all) {
      if (!advance(blast, dt)) continue;
      const { x, y, z, radius, color } = blast;
      const t = blast.age / blast.maxAge;
      const ring = radius * (0.25 + t * 0.95);
      this.color.setHex(color).multiplyScalar(1 - t * 0.55);
      this.rings.add(placed(x, y + 0.22, z, 0, ring, 1, ring), this.color);
      const core = radius * 0.52 * (1 - t);
      this.color.setHex(t < 0.35 ? 0xfff3bf : color);
      this.cores.add(placed(x, y + 0.55 + t * 0.8, z, 0, core, core, core), this.color);
    }
    this.rings.flush();
    this.cores.flush();
  }

  public clear(): void {
    this.slots.clear();
    this.rings.clear();
    this.cores.clear();
  }
}
