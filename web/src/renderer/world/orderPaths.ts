import * as THREE from 'three';
import { InstancedPool, LineBuffer } from '../instancing';
import { placed } from '../transforms';
import type { WorldContext } from './frame';
import type { VisibleSurface } from './surface';

const ATTACK_COLOR = new THREE.Color(0xff595e);
const WORK_COLOR = new THREE.Color(0xffd43b);
const MOVE_COLOR = new THREE.Color(0x4ef28e);
const WORK_ORDERS = ['build', 'repair', 'scrap', 'reload', 'garrison', 'load', 'unload'];
/** Height above the ground. */
const LIFT = 0.28;
/** Lines follow the ground in steps of this length. */
const STEP = 1.5;

/** Lines from the selected units to the places of their orders. */
export class OrderPaths {
  public readonly meshes: readonly THREE.Object3D[];
  private readonly lines: LineBuffer;
  private readonly nodes: InstancedPool;
  private legs = 0;

  constructor(
    private readonly context: WorldContext,
    private readonly surface: VisibleSurface
  ) {
    this.lines = new LineBuffer(
      32768,
      new THREE.LineBasicMaterial({
        vertexColors: true,
        transparent: true,
        opacity: 0.84,
        depthWrite: false,
        polygonOffset: true,
        polygonOffsetFactor: -8,
        polygonOffsetUnits: -8,
      }),
      14
    );
    this.nodes = new InstancedPool(
      new THREE.CircleGeometry(0.46, 4).rotateX(-Math.PI * 0.5),
      new THREE.MeshBasicMaterial({
        color: 0xffffff,
        side: THREE.DoubleSide,
        transparent: true,
        opacity: 0.9,
        depthWrite: false,
        polygonOffset: true,
        polygonOffsetFactor: -7,
        polygonOffsetUnits: -7,
      }),
      2048,
      { colored: true, renderOrder: 15 }
    );
    this.meshes = [this.lines.mesh, this.nodes.mesh];
  }

  /** How many lines from one place to the next are shown. */
  public get legCount(): number {
    return this.legs;
  }

  public update(): void {
    const { sim, frame } = this.context;
    const nodeSize = Math.max(0.75, Math.min(2.1, frame.zoom * 0.028));
    this.legs = 0;
    this.lines.begin();
    this.nodes.begin();
    for (const chain of sim.orders.getSelected()) {
      let { x, z } = chain;
      for (const waypoint of chain.waypoints) {
        const color = colorOf(waypoint.kind);
        this.addLeg(x, z, waypoint.x, waypoint.z, color);
        ({ x, z } = waypoint);
        const y = this.surface.markHeight(x, z, LIFT) + 0.05;
        this.nodes.add(placed(x, y, z, Math.PI * 0.25, nodeSize, 1, nodeSize), color);
      }
    }
    this.lines.flush();
    this.nodes.flush();
  }

  private addLeg(
    fromX: number,
    fromZ: number,
    toX: number,
    toZ: number,
    color: THREE.Color
  ): void {
    if (this.lines.isFull) return;
    this.legs++;
    const { surface } = this;
    const distance = Math.hypot(toX - fromX, toZ - fromZ);
    const steps = Math.max(1, Math.min(128, Math.ceil(distance / STEP)));
    let x = fromX;
    let z = fromZ;
    let y = surface.markHeight(x, z, LIFT);
    for (let step = 1; step <= steps; step++) {
      const nextX = fromX + ((toX - fromX) * step) / steps;
      const nextZ = fromZ + ((toZ - fromZ) * step) / steps;
      const nextY = surface.markHeight(nextX, nextZ, LIFT);
      // Not lower than the middle of the step, so that it doesn't go through a ridge.
      const middleY = surface.markHeight((x + nextX) * 0.5, (z + nextZ) * 0.5, LIFT);
      this.lines.add(x, Math.max(y, middleY), z, nextX, Math.max(nextY, middleY), nextZ, color);
      x = nextX;
      y = nextY;
      z = nextZ;
    }
  }
}

function colorOf(orderKind: string): THREE.Color {
  const kind = orderKind.toLowerCase();
  if (kind.includes('attack')) return ATTACK_COLOR;
  return WORK_ORDERS.some((work) => kind.includes(work)) ? WORK_COLOR : MOVE_COLOR;
}
