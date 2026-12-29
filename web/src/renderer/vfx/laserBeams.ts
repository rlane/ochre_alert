import * as THREE from 'three';
import { InstancedPool } from '../instancing';
import { placed, placedAlong } from '../transforms';

const MAX_LASERS = 256;
/** Slightly longer than one 50 ms sim tick so consecutive updates refresh cleanly without flicker. */
const LASER_TTL_SEC = 0.085;

interface LaserSlot {
  active: boolean;
  ttl: number;
  x0: number;
  y0: number;
  z0: number;
  x1: number;
  y1: number;
  z1: number;
  progress: number;
  seed: number;
}

function hashSeed(x: number, z: number): number {
  const qx = Math.round(x * 4) | 0;
  const qz = Math.round(z * 4) | 0;
  let h = (qx * 374761393 + qz * 668265263) | 0;
  h = ((h ^ (h >>> 13)) * 1274126177) | 0;
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

/**
 * HL2-style crimson laser-pointer aiming beams from bazooka-mode infantry to their target.
 * Endpoints sweep inward in a decaying spiral as `progress` advances from 0 to 1.
 */
export class LaserBeams {
  private readonly beams: InstancedPool;
  private readonly dots: InstancedPool;
  private next = 0;
  private readonly slots: LaserSlot[] = Array.from({ length: MAX_LASERS }, () => ({
    active: false,
    ttl: 0,
    x0: 0,
    y0: 0,
    z0: 0,
    x1: 0,
    y1: 0,
    z1: 0,
    progress: 0,
    seed: 0,
  }));

  constructor() {
    this.beams = new InstancedPool(
      new THREE.BoxGeometry(1, 1, 1),
      new THREE.MeshBasicMaterial({
        color: 0xff2828,
        transparent: true,
        opacity: 0.78,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
      MAX_LASERS,
      { renderOrder: 18 }
    );
    this.dots = new InstancedPool(
      new THREE.IcosahedronGeometry(0.5, 1),
      new THREE.MeshBasicMaterial({
        color: 0xff5555,
        transparent: true,
        opacity: 0.95,
        blending: THREE.AdditiveBlending,
        depthWrite: false,
      }),
      MAX_LASERS,
      { renderOrder: 19 }
    );
  }

  public get meshes(): readonly THREE.Object3D[] {
    return [this.beams.mesh, this.dots.mesh];
  }

  public spawn(
    x0: number,
    y0: number,
    z0: number,
    x1: number,
    y1: number,
    z1: number,
    progress: number
  ): void {
    const slot = this.slots[this.next];
    this.next = (this.next + 1) % MAX_LASERS;
    slot.active = true;
    slot.ttl = LASER_TTL_SEC;
    slot.x0 = x0;
    slot.y0 = y0;
    slot.z0 = z0;
    slot.x1 = x1;
    slot.y1 = y1;
    slot.z1 = z1;
    slot.progress = Math.max(0, Math.min(1, Number.isFinite(progress) ? progress : 0));
    slot.seed = hashSeed(x0, z0);
  }

  public update(dt: number): void {
    this.beams.begin();
    this.dots.begin();
    for (const slot of this.slots) {
      if (!slot.active) continue;
      slot.ttl -= dt;
      if (slot.ttl <= 0) {
        slot.active = false;
        continue;
      }

      const p = slot.progress;
      const rem = 1 - p;
      const sweepRadius = rem * rem * 1.15;
      const angle = slot.seed * Math.PI * 2 + p * 11.5;

      const baseDx = slot.x1 - slot.x0;
      const baseDy = slot.y1 - slot.y0;
      const baseDz = slot.z1 - slot.z0;
      const horizLen = Math.hypot(baseDx, baseDz);
      const rightX = horizLen > 0.001 ? -baseDz / horizLen : 1;
      const rightZ = horizLen > 0.001 ? baseDx / horizLen : 0;

      const cosA = Math.cos(angle);
      const sinA = Math.sin(angle);
      const ex = slot.x1 + rightX * cosA * sweepRadius;
      const ey = Math.max(0.1, slot.y1 + sinA * sweepRadius * 0.55);
      const ez = slot.z1 + rightZ * cosA * sweepRadius;

      const dx = ex - slot.x0;
      const dy = ey - slot.y0;
      const dz = ez - slot.z0;
      const dist = Math.hypot(dx, dy, dz);
      if (dist < 0.05) {
        slot.active = false;
        continue;
      }

      const thickness = 0.045 + 0.03 * p;
      const midX = (slot.x0 + ex) * 0.5;
      const midY = (slot.y0 + ey) * 0.5;
      const midZ = (slot.z0 + ez) * 0.5;
      this.beams.add(placedAlong(midX, midY, midZ, dx, dy, dz, thickness, thickness, dist));

      const dotScale = 0.24 + 0.14 * p;
      this.dots.add(placed(ex, ey, ez, 0, dotScale, dotScale, dotScale));
      void baseDy;
    }
    this.beams.flush();
    this.dots.flush();
  }

  public clear(): void {
    for (const slot of this.slots) slot.active = false;
    this.beams.begin();
    this.beams.flush();
    this.dots.begin();
    this.dots.flush();
  }
}
