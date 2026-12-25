import * as THREE from 'three';
import type { UnitRecord } from '../../bridge/records';
import { InstancedPool, uploadFirst } from '../instancing';
import { GAIT_ATTRIBUTE, type PersonDesign } from '../people';
import type { WorldFrame } from './frame';
import type { WorldMaterials } from './materials';

const SLOTS = 8192;
/** Tiles per second. Slower units, such as those pushed aside, only take part of a step. */
const FULL_WALK_SPEED = 1.5;
/** How fast a walk starts and ends, per second. */
const BLEND_RATE = 7;
/** In tiles. */
const BREATH = 0.007;

/** People of one design, who walk as fast as they move. */
export class PeoplePool {
  private readonly pool: InstancedPool;
  private readonly gaits: THREE.InstancedBufferAttribute;
  /** By unit: the phase of the step in radians, and how much of the walk is shown. */
  private readonly phase = new Float32Array(SLOTS);
  private readonly walk = new Float32Array(SLOTS);

  constructor(
    model: THREE.BufferGeometry,
    private readonly design: PersonDesign,
    materials: WorldMaterials,
    capacity: number
  ) {
    // Shares the vertices with `model`, which others draw without a walk.
    const geometry = new THREE.BufferGeometry();
    for (const [name, attribute] of Object.entries(model.attributes)) {
      geometry.setAttribute(name, attribute);
    }
    this.gaits = new THREE.InstancedBufferAttribute(new Float32Array(capacity * 3), 3);
    this.gaits.setUsage(THREE.DynamicDrawUsage);
    geometry.setAttribute(GAIT_ATTRIBUTE, this.gaits);
    const { surface, depth } = materials.createWalking(design);
    this.pool = new InstancedPool(geometry, surface, capacity, { colored: true, castShadow: true });
    this.pool.mesh.customDepthMaterial = depth;
    this.clear();
  }

  public get mesh(): THREE.InstancedMesh {
    return this.pool.mesh;
  }

  /** Forgets the steps. Not everyone starts with the same foot. */
  public clear(): void {
    for (let slot = 0; slot < SLOTS; slot++) this.phase[slot] = (slot * 2.4) % (Math.PI * 2);
    this.walk.fill(0);
  }

  public begin(): void {
    this.pool.begin();
  }

  public add(unit: UnitRecord, matrix: THREE.Matrix4, color: THREE.Color, frame: WorldFrame): void {
    if (this.pool.isFull) return;
    const slot = unit.id % SLOTS;
    const speed = Math.hypot(unit.velX, unit.velZ);
    const target = Math.min(1, speed / FULL_WALK_SPEED);
    const step = frame.dt * BLEND_RATE;
    const walk = this.walk[slot] + Math.max(-step, Math.min(step, target - this.walk[slot]));
    const turn = Math.PI * 2;
    const phase = (this.phase[slot] + ((speed * frame.dt) / this.design.gait.cycle) * turn) % turn;
    this.walk[slot] = walk;
    this.phase[slot] = phase;
    const breath = BREATH * (1 - walk) * Math.sin(frame.seconds * 2.4 + slot * 1.7);
    this.gaits.setXYZ(this.pool.count, phase, walk, breath);
    this.pool.add(matrix, color);
  }

  public flush(): void {
    this.pool.flush();
    if (this.pool.count > 0) uploadFirst(this.gaits, this.pool.count);
  }
}
