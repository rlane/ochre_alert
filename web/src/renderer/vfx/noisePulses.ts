import * as THREE from 'three';
import { ProjectileKind } from '../../bridge/abi';
import { InstancedPool } from '../instancing';
import { placed } from '../transforms';
import { Slots, advance, restart, type Slot } from './slots';

const SECONDS = 1.5;
/** More than that at once would hide the battle. */
const MAX_PULSES = 24;
/** Shots of the same weapon this close together, in tiles, are one noise. */
const SAME_PLACE = 3;
const RINGS_PER_PULSE = 2;

/** Which weapon it is, is told by the shape in the middle. */
type Loudness = 'smallArms' | 'rocket' | 'cannon';
const LOOKS: Record<Loudness, { color: number; size: number; corners: number }> = {
  smallArms: { color: 0xffe066, size: 0.8, corners: 4 },
  rocket: { color: 0xff922b, size: 1.1, corners: 3 },
  cannon: { color: 0xff5a4d, size: 1.45, corners: 24 },
};

function loudnessOf(kind: ProjectileKind): Loudness {
  switch (kind) {
    case ProjectileKind.RifleTracer:
    case ProjectileKind.HeliGunTracer:
      return 'smallArms';
    case ProjectileKind.TankShell:
      return 'cannon';
    default:
      return 'rocket';
  }
}

interface Pulse extends Slot {
  x: number;
  z: number;
  loudness: Loudness;
}

/** Shows where gunfire was heard that the player's team can't see. */
export class NoisePulses {
  private readonly slots = new Slots<Pulse>(MAX_PULSES, () => ({
    active: false,
    age: 0,
    maxAge: 0,
    x: 0,
    z: 0,
    loudness: 'smallArms',
  }));
  private readonly rings: InstancedPool;
  private readonly cores: Record<Loudness, InstancedPool>;
  private readonly color = new THREE.Color();

  constructor() {
    const material = () =>
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        side: THREE.DoubleSide,
        transparent: true,
        opacity: 0.85,
        depthTest: false,
      });
    const ring = new THREE.RingGeometry(0.86, 1.0, 28);
    ring.rotateX(-Math.PI * 0.5);
    const options = { colored: true, renderOrder: 23 };
    this.rings = new InstancedPool(ring, material(), MAX_PULSES * RINGS_PER_PULSE, options);
    const core = ({ corners }: { corners: number }) => {
      const geometry = new THREE.CircleGeometry(1, corners, Math.PI * 0.25);
      geometry.rotateX(-Math.PI * 0.5);
      return new InstancedPool(geometry, material(), MAX_PULSES, options);
    };
    this.cores = {
      smallArms: core(LOOKS.smallArms),
      rocket: core(LOOKS.rocket),
      cannon: core(LOOKS.cannon),
    };
  }

  public get meshes(): THREE.Object3D[] {
    return [this.rings.mesh, ...Object.values(this.cores).map((pool) => pool.mesh)];
  }

  public get count(): number {
    return this.slots.all.filter((pulse) => pulse.active).length;
  }

  /** Returns whether this is a new noise, and not one that goes on. */
  public spawn(x: number, z: number, kind: ProjectileKind): boolean {
    const loudness = loudnessOf(kind);
    let oldest = this.slots.all[0];
    for (const pulse of this.slots.all) {
      if (!pulse.active) continue;
      if (pulse.loudness === loudness && Math.hypot(pulse.x - x, pulse.z - z) < SAME_PLACE) {
        // The rings go on from where they are.
        pulse.x = x;
        pulse.z = z;
        pulse.maxAge = pulse.age + SECONDS;
        return false;
      }
      if (pulse.age > oldest.age) oldest = pulse;
    }
    const pulse = this.slots.startFree(SECONDS) ?? restart(oldest, SECONDS);
    pulse.x = x;
    pulse.z = z;
    pulse.loudness = loudness;
    return true;
  }

  public spawnAtAge(x: number, z: number, kind: ProjectileKind, ageSec: number): void {
    if (ageSec >= SECONDS) return;
    const loudness = loudnessOf(kind);
    let oldest = this.slots.all[0];
    for (const pulse of this.slots.all) {
      if (!pulse.active) continue;
      if (pulse.loudness === loudness && Math.hypot(pulse.x - x, pulse.z - z) < SAME_PLACE) {
        return;
      }
      if (pulse.age > oldest.age) oldest = pulse;
    }
    const pulse = this.slots.startFree(SECONDS) ?? restart(oldest, SECONDS);
    pulse.x = x;
    pulse.z = z;
    pulse.loudness = loudness;
    pulse.age = Math.max(0, ageSec);
  }

  public update(
    dt: number,
    frustumHalfH: number,
    sampleHeight: (x: number, z: number) => number
  ): void {
    this.rings.begin();
    for (const pool of Object.values(this.cores)) pool.begin();
    const zoom = Math.max(1.0, frustumHalfH * 0.034);
    for (const pulse of this.slots.all) {
      if (!advance(pulse, dt)) continue;
      const { x, z, age, loudness } = pulse;
      const { color, size } = LOOKS[loudness];
      const y = Math.max(0.5, sampleHeight(x, z)) + 0.5;
      const fade = Math.min(1, (pulse.maxAge - age) / SECONDS);
      const scale = zoom * size;
      for (let i = 0; i < RINGS_PER_PULSE; i++) {
        const t = (age / SECONDS + i / RINGS_PER_PULSE) % 1;
        const radius = scale * (1 + t * 2.4);
        this.color.setHex(color).multiplyScalar(fade * (1 - t * 0.7));
        this.rings.add(placed(x, y, z, 0, radius, 1, radius), this.color);
      }
      this.color.setHex(color).multiplyScalar(0.35 + 0.65 * fade);
      const core = scale * 0.6;
      this.cores[loudness].add(placed(x, y, z, 0, core, 1, core), this.color);
    }
    this.rings.flush();
    for (const pool of Object.values(this.cores)) pool.flush();
  }

  public clear(): void {
    this.slots.clear();
    this.rings.clear();
    for (const pool of Object.values(this.cores)) pool.clear();
  }
}
