import * as THREE from 'three';
import { InstancedPool } from '../instancing';
import { placed } from '../transforms';
import { jitter, random } from './random';
import { Slots, advance, type Slot } from './slots';

export interface SmokePuffStyle {
  /** Size when it appears and when it is gone. */
  from: number;
  to: number;
  seconds: number;
  /** From 0 (black) to 1 (white). A `color` replaces it. */
  shade: number;
  color?: number;
  /** Upward speed at the start. Varies if not given. */
  rise?: number;
  /** What is left of the upward speed after 1/60 s. */
  drag?: number;
  /** How much the horizontal speed varies. */
  spread?: number;
  /** Horizontal speed. */
  windX?: number;
  windZ?: number;
}

interface SmokePuff extends Slot {
  x: number;
  y: number;
  z: number;
  vx: number;
  vy: number;
  vz: number;
  drag: number;
  from: number;
  to: number;
  shade: number;
  color: number | undefined;
}

/** Puffs that rise, grow and fade: explosions, burning buildings, rocket trails and so on. */
export class SmokePuffs {
  private readonly pool = new InstancedPool(
    new THREE.IcosahedronGeometry(0.55, 0),
    new THREE.MeshLambertMaterial({
      color: 0xffffff,
      transparent: true,
      opacity: 0.72,
      depthWrite: false,
    }),
    512,
    { colored: true, renderOrder: 15 }
  );
  private readonly slots = new Slots<SmokePuff>(this.pool.capacity, () => ({
    active: false,
    age: 0,
    maxAge: 0,
    x: 0,
    y: 0,
    z: 0,
    vx: 0,
    vy: 0,
    vz: 0,
    drag: 0,
    from: 0,
    to: 0,
    shade: 0,
    color: undefined,
  }));
  private readonly color = new THREE.Color();

  public get mesh(): THREE.Object3D {
    return this.pool.mesh;
  }

  public spawn(x: number, y: number, z: number, style: SmokePuffStyle): void {
    const { spread = 0.7 } = style;
    const puff = this.slots.start(style.seconds);
    puff.x = x + jitter(0.35);
    puff.y = y;
    puff.z = z + jitter(0.35);
    puff.vx = (style.windX ?? 0) + jitter(spread);
    puff.vy = style.rise ?? 1.1 + random() * 1.15;
    puff.vz = (style.windZ ?? 0) + jitter(spread);
    puff.drag = style.drag ?? 0.96;
    puff.from = style.from;
    puff.to = style.to;
    puff.shade = style.shade;
    puff.color = style.color;
  }

  public update(dt: number): void {
    this.pool.begin();
    for (const puff of this.slots.all) {
      if (!advance(puff, dt)) continue;
      const t = puff.age / puff.maxAge;
      puff.x += puff.vx * dt;
      puff.y += puff.vy * dt;
      puff.z += puff.vz * dt;
      if (dt > 0) puff.vy *= Math.pow(puff.drag, dt * 60);

      const size = puff.from + (puff.to - puff.from) * t;
      const fade = 1 - t * 0.72;
      if (puff.color !== undefined) {
        this.color.setHex(puff.color).multiplyScalar(0.52 + 0.48 * fade);
      } else {
        const grey = puff.shade * fade + (1 - fade) * 0.14;
        this.color.setRGB(grey, grey, grey * 1.03);
      }
      this.pool.add(placed(puff.x, puff.y, puff.z, 0, size, size * 0.82, size), this.color);
    }
    this.pool.flush();
  }

  public clear(): void {
    this.slots.clear();
    this.pool.clear();
  }
}
