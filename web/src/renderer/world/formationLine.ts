import * as THREE from 'three';
import type { SimBridge } from '../../bridge/simBridge';
import { InstancedPool } from '../instancing';
import { placed } from '../transforms';

const COLOR = 0x52ffa0;
/** Above everything else, including the fog. */
const RENDER_ORDER = 25;
/** Below this length the player has only clicked, not dragged. */
const MIN_LENGTH = 1;

/** The line that the player drags to order a formation: from `0` to `1`. */
export interface FormationPreviewState {
  active: boolean;
  x0: number;
  z0: number;
  x1: number;
  z1: number;
  unitCount: number;
}

/** An arrow along the dragged line, and dots where the units would stand. */
export class FormationLine {
  public readonly meshes: readonly THREE.Object3D[];
  private readonly ends = new THREE.BufferAttribute(new Float32Array(6), 3);
  private readonly shaft: THREE.Line;
  private readonly head: THREE.Mesh;
  private readonly dots: InstancedPool;

  constructor(private readonly sim: SimBridge) {
    const overlay = { color: COLOR, transparent: true, depthTest: false, depthWrite: false };
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', this.ends);
    this.shaft = new THREE.Line(
      geometry,
      new THREE.LineBasicMaterial({ ...overlay, opacity: 0.96 })
    );
    this.head = new THREE.Mesh(
      createArrowhead(),
      new THREE.MeshBasicMaterial({ ...overlay, opacity: 0.96, side: THREE.DoubleSide })
    );
    for (const object of [this.shaft, this.head]) {
      object.visible = false;
      object.frustumCulled = false;
      object.renderOrder = RENDER_ORDER;
    }
    this.dots = new InstancedPool(
      new THREE.CircleGeometry(0.62, 10).rotateX(-Math.PI * 0.5),
      new THREE.MeshBasicMaterial({ ...overlay, opacity: 0.95, side: THREE.DoubleSide }),
      128,
      { renderOrder: RENDER_ORDER }
    );
    this.meshes = [this.shaft, this.head, this.dots.mesh];
  }

  public update(line: FormationPreviewState, zoom: number): void {
    const { x0, z0, x1, z1 } = line;
    const isShown = line.active && line.unitCount > 0;
    const length = Math.hypot(x1 - x0, z1 - z0);
    this.shaft.visible = isShown;
    this.head.visible = isShown && length >= MIN_LENGTH;
    this.dots.begin();
    if (isShown) {
      const y0 = this.sim.sampleHeight(x0, z0) + 0.45;
      const y1 = this.sim.sampleHeight(x1, z1) + 0.45;
      this.ends.setXYZ(0, x0, y0, z0);
      this.ends.setXYZ(1, x1, y1, z1);
      this.ends.needsUpdate = true;
      const dotSize = Math.max(0.8, zoom * 0.025);
      if (length < MIN_LENGTH) {
        this.addDot(x0, y0, z0, dotSize);
      } else {
        const headSize = Math.max(0.85, Math.min(2.6, zoom * 0.038));
        this.head.position.set(x1, y1 + 0.05, z1);
        this.head.rotation.set(0, Math.atan2(x1 - x0, z1 - z0), 0);
        this.head.scale.set(headSize, 1, headSize);
        this.addUnitDots(line, length, dotSize);
      }
    } else {
      this.sim.formationPreview.reset();
    }
    this.dots.flush();
  }

  private addUnitDots(line: FormationPreviewState, length: number, size: number): void {
    const { sim } = this;
    const { x0, z0, x1, z1 } = line;
    const addDotOnGround = (x: number, z: number) =>
      this.addDot(x, sim.sampleHeight(x, z) + 0.42, z, size);
    const slots = sim.formationPreview.get(x0, z0, x1, z1);
    if (slots && slots.length >= 2) {
      for (let i = 0; i + 1 < slots.length; i += 2) addDotOnGround(slots[i], slots[i + 1]);
      return;
    }
    // In multiplayer the simulation isn't here to ask. This is nearly what it does: the longer
    // the line, the narrower and tighter the formation, from 8 units side by side to 1.
    const count = Math.min(line.unitCount, this.dots.capacity);
    const narrowness = Math.max(0, Math.min(1, (length - 4) / 18));
    const perRow = Math.max(1, Math.min(count, Math.round(8 - 7 * narrowness)));
    const sideStep = 2.8 * (2.7 - 1.7 * narrowness);
    const rowStep = 2.8 * (2 - narrowness);
    const forwardX = (x1 - x0) / length;
    const forwardZ = (z1 - z0) / length;
    for (let i = 0; i < count; i++) {
      const row = Math.floor(i / perRow);
      const inRow = Math.min(perRow, count - row * perRow);
      const side = ((i % perRow) - (inRow - 1) * 0.5) * sideStep;
      const back = row * rowStep;
      addDotOnGround(
        x0 - forwardZ * side - forwardX * back,
        z0 + forwardX * side - forwardZ * back
      );
    }
  }

  private addDot(x: number, y: number, z: number, size: number): void {
    this.dots.add(placed(x, y, z, 0, size, 1, size));
  }
}

/** Lies on the ground and points along +Z. */
function createArrowhead(): THREE.BufferGeometry {
  const shape = new THREE.Shape();
  shape.moveTo(0, 1.35);
  shape.lineTo(-0.82, -0.75);
  shape.lineTo(0, -0.35);
  shape.lineTo(0.82, -0.75);
  shape.closePath();
  return new THREE.ShapeGeometry(shape).rotateX(-Math.PI * 0.5).rotateY(Math.PI);
}
