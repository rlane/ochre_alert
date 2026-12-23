import * as THREE from 'three';
import { InstancedPool } from '../instancing';
import { placedAlong } from '../transforms';

const MAX_TRACERS = 384;

interface BulletStyle {
  speed: number;
  length: number;
  width: number;
}

const RIFLE: BulletStyle = { speed: 114, length: 0.58, width: 0.135 };
const HELI_GUN: BulletStyle = { speed: 138, length: 0.88, width: 0.165 };
const HELI_GUN_COLOR = 0xffe066;
const RIFLE_COLORS: readonly number[] = [0xa8e6ff, 0xffb3a7, 0xfff099];
const OTHER_RIFLE_COLOR = 0x99f6d4;

interface Tracer {
  active: boolean;
  /** Where it was fired. */
  x: number;
  y: number;
  z: number;
  /** Has the length 1. */
  dirX: number;
  dirY: number;
  dirZ: number;
  distance: number;
  traveled: number;
  length: number;
  style: BulletStyle;
  color: number;
}

const colorOf = (isHeliGun: boolean, team: number) =>
  isHeliGun ? HELI_GUN_COLOR : (RIFLE_COLORS[team] ?? OTHER_RIFLE_COLOR);

/** Bullets on their way. The simulation only says who shot where: rifles hit at once. */
export class Tracers {
  private readonly pool: InstancedPool;
  private next = 0;
  private readonly slots: Tracer[] = Array.from({ length: MAX_TRACERS }, () => ({
    active: false,
    x: 0,
    y: 0,
    z: 0,
    dirX: 0,
    dirY: 0,
    dirZ: 1,
    distance: 0,
    traveled: 0,
    length: 0,
    style: RIFLE,
    color: 0,
  }));
  private readonly color = new THREE.Color();

  constructor(bullet: THREE.BufferGeometry) {
    this.pool = new InstancedPool(
      bullet,
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        vertexColors: true,
        transparent: true,
        opacity: 0.96,
        depthWrite: false,
      }),
      MAX_TRACERS,
      { colored: true, renderOrder: 16 }
    );
  }

  public get mesh(): THREE.Object3D {
    return this.pool.mesh;
  }

  /** How many are drawn. */
  public get count(): number {
    return this.pool.mesh.count;
  }

  /** Shoots from `(x, y, z)` at `(toX, toY, toZ)`. */
  public spawn(
    x: number,
    y: number,
    z: number,
    toX: number,
    toY: number,
    toZ: number,
    isHeliGun: boolean,
    team: number
  ): void {
    const dx = toX - x;
    const dy = toY - y;
    const dz = toZ - z;
    const distance = Math.hypot(dx, dy, dz);
    if (distance < 0.25) return;

    const tracer = this.slots[this.next];
    this.next = (this.next + 1) % MAX_TRACERS;
    tracer.active = true;
    tracer.x = x;
    tracer.y = y;
    tracer.z = z;
    tracer.dirX = dx / distance;
    tracer.dirY = dy / distance;
    tracer.dirZ = dz / distance;
    tracer.distance = distance;
    tracer.style = isHeliGun ? HELI_GUN : RIFLE;
    tracer.length = Math.min(distance, tracer.style.length);
    // Starts outside the barrel, so that the first frame shows it.
    tracer.traveled = Math.min(distance, tracer.length * 0.85);
    tracer.color = colorOf(isHeliGun, team);
  }

  /** Call before `addSimulated`, every frame. */
  public begin(): void {
    this.pool.begin();
  }

  /** Draws a bullet that the simulation moves, in this frame only. */
  public addSimulated(
    x: number,
    y: number,
    z: number,
    dx: number,
    dy: number,
    dz: number,
    isHeliGun: boolean,
    team: number
  ): void {
    const { width, length } = isHeliGun ? HELI_GUN : RIFLE;
    this.color.setHex(colorOf(isHeliGun, team));
    this.pool.add(placedAlong(x, y, z, dx, dy, dz, width, width, length), this.color);
  }

  public update(dt: number): void {
    for (const tracer of this.slots) {
      if (!tracer.active) continue;
      const { dirX, dirY, dirZ, distance, style } = tracer;
      tracer.traveled += style.speed * dt;
      const tail = Math.max(0, tracer.traveled - tracer.length);
      const head = Math.min(distance, tracer.traveled);
      if (tail >= distance || head <= tail + 0.04) {
        tracer.active = false;
        continue;
      }
      const middle = (tail + head) * 0.5;
      this.color.setHex(tracer.color);
      this.pool.add(
        placedAlong(
          tracer.x + dirX * middle,
          tracer.y + dirY * middle,
          tracer.z + dirZ * middle,
          dirX,
          dirY,
          dirZ,
          style.width,
          style.width,
          Math.min(tracer.length, head - tail)
        ),
        this.color
      );
    }
    this.pool.flush();
  }

  public clear(): void {
    for (const tracer of this.slots) tracer.active = false;
    this.pool.clear();
  }
}
