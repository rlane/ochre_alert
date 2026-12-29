import * as THREE from 'three';
import { vars } from '../../bridge/gameVars';
import { InstancedPool } from '../instancing';
import { placed, placedTilted } from '../transforms';
import { jitter, random } from './random';
import type { SmokePuffs } from './smokePuffs';
import { Slots, advance, restart, type Slot } from './slots';

const MAX_FLARES = 16;
const SMOKE_INTERVAL_SEC = 0.11;
const THUMP_INTERVAL_SEC = 0.5;

export interface ArtilleryFlare extends Slot {
  x: number;
  z: number;
  /** For a smoke barrage. */
  isSmoke: boolean;
  /** Time since the last puff of signal smoke. */
  sincePuff: number;
  thumps: number;
  baseSimTick: number;
}

/** What differs between the two kinds of barrage. */
interface BarrageStyle {
  marker: number;
  canister: number;
  signalSmoke: readonly [number, number];
  firstSmoke: number;
  shade: number;
  /** Shots that are heard from afar before the impact. */
  thumps: number;
  firstThumpSec: number;
}

const EXPLOSIVE: BarrageStyle = {
  marker: 0xff5a2a,
  canister: 0xc93a1e,
  signalSmoke: [0xd9381e, 0xe84f24],
  firstSmoke: 0xdc3e1f,
  shade: 0.58,
  thumps: 6,
  firstThumpSec: 2.2,
};
const SMOKE: BarrageStyle = {
  marker: 0x9be2ff,
  canister: 0x9fb5c8,
  signalSmoke: [0xcbdbe8, 0xdce8f2],
  firstSmoke: 0xcad9e8,
  shade: 0.82,
  thumps: 4,
  firstThumpSec: 1.5,
};

/** Marks where a barrage is about to come down: signal smoke above a crosshair on the ground. */
export class ArtilleryFlares {
  public readonly meshes: readonly THREE.Object3D[];
  public currentSimTick = 0;
  private readonly slots = new Slots<ArtilleryFlare>(MAX_FLARES, () => ({
    active: false,
    age: 0,
    maxAge: 0,
    x: 0,
    z: 0,
    isSmoke: false,
    sincePuff: 0,
    thumps: 0,
    baseSimTick: 0,
  }));
  private readonly canisters: InstancedPool;
  private readonly rings: InstancedPool;
  private readonly crosshairs: InstancedPool;
  private readonly color = new THREE.Color();

  constructor(private readonly smoke: SmokePuffs) {
    const colored = true;
    this.canisters = new InstancedPool(
      new THREE.CylinderGeometry(0.18, 0.22, 0.56, 10),
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        transparent: true,
        depthTest: true,
        depthWrite: false,
      }),
      MAX_FLARES,
      { colored, renderOrder: 22 }
    );
    const ringGeometry = new THREE.RingGeometry(0.84, 1.0, 36);
    ringGeometry.rotateX(-Math.PI * 0.5);
    this.rings = new InstancedPool(ringGeometry, createGroundMaterial(), MAX_FLARES, {
      colored,
      renderOrder: 24,
    });
    this.crosshairs = new InstancedPool(createCrosshair(), createGroundMaterial(), MAX_FLARES, {
      colored,
      renderOrder: 24,
    });
    this.meshes = [this.rings.mesh, this.crosshairs.mesh, this.canisters.mesh];
  }

  /** Including those that aren't `active`. */
  public get all(): readonly ArtilleryFlare[] {
    return this.slots.all;
  }

  public spawn(x: number, y: number, z: number, seconds: number, isSmoke: boolean): void {
    const maxAge = Math.max(1.0, seconds || vars.artillery.delay);
    // The player's own barrage shows at once, and again when the simulation reports it.
    for (const flare of this.slots.all) {
      if (!flare.active || flare.age > 1.2 || flare.isSmoke !== isSmoke) continue;
      const dx = flare.x - x;
      const dz = flare.z - z;
      if (dx * dx + dz * dz <= 4.0) {
        flare.maxAge = maxAge;
        return;
      }
    }

    const flare = this.slots.startFree(maxAge) ?? restart(this.oldest(), maxAge);
    flare.x = x;
    flare.z = z;
    flare.isSmoke = isSmoke;
    flare.sincePuff = 0;
    flare.thumps = 0;
    flare.baseSimTick = this.currentSimTick;
    for (let p = 0; p < 2; p++) {
      this.smoke.spawn(
        x + jitter(0.25),
        Math.max(0.32, y) + 0.18 + p * 0.22,
        z + jitter(0.25),
        {
          from: 0.34,
          to: 1.5,
          seconds: 5.2,
          shade: 0.65,
          color: (isSmoke ? SMOKE : EXPLOSIVE).firstSmoke,
          rise: 3.0 + random() * 0.45,
          drag: 0.996,
          spread: 0.32,
          windX: 0.22,
          windZ: 0.12,
        }
      );
    }
  }

  /** Spawns a flare already in progress (after save-load or rewind), skipping past thump audio. */
  public spawnAtAge(
    x: number,
    _y: number,
    z: number,
    totalSec: number,
    elapsedSec: number,
    isSmoke: boolean
  ): void {
    const maxAge = Math.max(1.0, totalSec || (isSmoke ? vars.smoke.delay : vars.artillery.delay));
    if (elapsedSec >= maxAge) return;
    const age = Math.max(0, elapsedSec);
    const flare = this.slots.startFree(maxAge) ?? restart(this.oldest(), maxAge);
    flare.x = x;
    flare.z = z;
    flare.isSmoke = isSmoke;
    flare.age = age;
    flare.sincePuff = 0;
    const style = isSmoke ? SMOKE : EXPLOSIVE;
    let thumps = 0;
    while (
      thumps < style.thumps &&
      age >= style.firstThumpSec + thumps * THUMP_INTERVAL_SEC
    ) {
      thumps++;
    }
    flare.thumps = thumps;
    flare.baseSimTick = this.currentSimTick - Math.round(age * 20);
  }

  /** Expires or fast-forwards active flares by simulation tick after stutters or tab hides. */
  public advanceToSimTick(simTick: number): void {
    this.currentSimTick = simTick;
    for (const flare of this.slots.all) {
      if (!flare.active) continue;
      const simAge = Math.max(0, (simTick - flare.baseSimTick) / 20);
      if (simAge >= flare.maxAge) {
        flare.active = false;
        continue;
      }
      if (simAge > flare.age) {
        flare.age = simAge;
        const style = flare.isSmoke ? SMOKE : EXPLOSIVE;
        while (
          flare.thumps < style.thumps &&
          flare.age >= style.firstThumpSec + flare.thumps * THUMP_INTERVAL_SEC
        ) {
          flare.thumps++;
        }
      }
    }
  }

  private oldest(): ArtilleryFlare {
    return this.slots.all.reduce((oldest, flare) => (flare.age > oldest.age ? flare : oldest));
  }

  /** `onThump` is called for each shot that is heard from afar. */
  public update(
    dt: number,
    worldOpacity: number,
    sampleHeight: (x: number, z: number) => number,
    onThump?: (x: number, z: number, isSmoke: boolean) => void
  ): void {
    const show = worldOpacity > 0.02;
    setOpacity(this.canisters, 0.9 * worldOpacity);
    setOpacity(this.rings, 0.86 * worldOpacity);
    setOpacity(this.crosshairs, 0.9 * worldOpacity);
    this.canisters.begin();
    this.rings.begin();
    this.crosshairs.begin();

    for (const flare of this.slots.all) {
      if (!advance(flare, dt)) continue;
      const { x, z, isSmoke } = flare;
      const style = isSmoke ? SMOKE : EXPLOSIVE;
      const y = Math.max(0.35, sampleHeight(x, z));
      if (dt > 0) {
        while (
          flare.thumps < style.thumps &&
          flare.age >= style.firstThumpSec + flare.thumps * THUMP_INTERVAL_SEC
        ) {
          flare.thumps++;
          onThump?.(x, z, isSmoke);
        }
        this.emitSmoke(flare, y, style, dt);
      }
      if (!show) continue;

      const t = flare.age / flare.maxAge;
      const fade = t > 0.88 ? Math.max(0.08, 1.0 - (t - 0.88) / 0.12) : 1.0;
      this.color.setHex(style.canister).multiplyScalar(fade);
      this.canisters.add(placedTilted(x, y + 0.24, z, 0, 0, 0.25), this.color);
      this.color.setHex(style.marker).multiplyScalar(fade);
      this.rings.add(placed(x, y + 0.32, z, 0, 1.65, 1, 1.65), this.color);
      this.crosshairs.add(placed(x, y + 0.34, z, 0, 2.45, 1, 2.45), this.color);
    }

    this.canisters.flush();
    this.rings.flush();
    this.crosshairs.flush();
  }

  private emitSmoke(flare: ArtilleryFlare, y: number, style: BarrageStyle, dt: number): void {
    if (flare.age >= flare.maxAge - 0.5) return;
    flare.sincePuff += dt;
    while (flare.sincePuff >= SMOKE_INTERVAL_SEC) {
      flare.sincePuff -= SMOKE_INTERVAL_SEC;
      const color = style.signalSmoke[random() > 0.5 ? 0 : 1];
      this.smoke.spawn(flare.x + jitter(0.28), y + 0.18, flare.z + jitter(0.28), {
        from: 0.34,
        to: 1.58,
        seconds: 5.2,
        shade: style.shade,
        color,
        rise: 3.05 + random() * 0.5,
        drag: 0.996,
        spread: 0.34,
        windX: 0.24,
        windZ: 0.14,
      });
    }
  }

  public clear(): void {
    this.slots.clear();
    this.canisters.clear();
    this.rings.clear();
    this.crosshairs.clear();
  }
}

function setOpacity(pool: InstancedPool, opacity: number): void {
  (pool.mesh.material as THREE.Material).opacity = opacity;
}

function createGroundMaterial(): THREE.Material {
  return new THREE.MeshBasicMaterial({
    color: 0xffffff,
    side: THREE.DoubleSide,
    transparent: true,
    depthTest: false,
    depthWrite: false,
    polygonOffset: true,
    polygonOffsetFactor: -4,
    polygonOffsetUnits: -4,
  });
}

/** Four flat arms that leave the middle free. */
function createCrosshair(): THREE.BufferGeometry {
  const width = 0.085;
  const inner = 0.24;
  const outer = 1.0;
  const corners: number[] = [];
  const addArm = (x0: number, z0: number, x1: number, z1: number) => {
    corners.push(x0, 0, z0, x1, 0, z0, x1, 0, z1, x0, 0, z0, x1, 0, z1, x0, 0, z1);
  };
  addArm(-outer, -width, -inner, width);
  addArm(inner, -width, outer, width);
  addArm(-width, -outer, width, -inner);
  addArm(-width, inner, width, outer);
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(corners, 3));
  return geometry;
}
