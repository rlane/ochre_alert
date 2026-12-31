import * as THREE from 'three';
import type { RadioLinkInfo, SpottedShooterInfo } from '../../bridge/spottingInfo';
import { InstancedPool, LineBuffer } from '../instancing';
import type { WorldContext } from './frame';
import type { VisibleSurface } from './surface';

interface SmoothedCircle {
  x: number;
  z: number;
  radius: number;
}

interface TargetDisc {
  x: number;
  y: number;
  z: number;
  radius: number;
  color: THREE.Color;
}

const RING_SEGMENTS = 48;
const ARC_STEPS = 16;
const ERROR_DISC_OPACITY = 0.11;
const ERROR_RING_OPACITY = 0.82;
const CARRIER_LINE_OPACITY = 0.24;

const COLOR_CYAN = new THREE.Color(0x5eead4);
const COLOR_EMERALD = new THREE.Color(0x4ef28e);
const COLOR_AMBER = new THREE.Color(0xf59e0b);
const COLOR_ACQUIRING = new THREE.Color(0x7dd3fc);
const COLOR_LINK_BRACKETED = new THREE.Color(0x67e8f9);
const COLOR_LINK_UNBRACKETED = new THREE.Color(0xfbbf24);

/**
 * Selection-only spotting overlay:
 * - Shrinking terrain-draped error circles for selected Tanks firing indirectly
 * - Subtle dotted radio carrier arcs from spotters to supported shooters
 */
export class SpottingOverlay {
  public readonly meshes: readonly THREE.Object3D[];
  private readonly ringMaterial: THREE.LineBasicMaterial;
  private readonly discMaterial: THREE.MeshBasicMaterial;
  private readonly carrierMaterial: THREE.LineBasicMaterial;

  private readonly rings: LineBuffer;
  private readonly discs: InstancedPool;
  private readonly carriers: LineBuffer;

  private readonly smoothed = new Map<number, SmoothedCircle>();
  private readonly targetDiscs = new Map<number, TargetDisc>();
  private readonly seenIds = new Set<number>();
  private readonly colorTmp = new THREE.Color();
  private readonly matrixTmp = new THREE.Matrix4();
  private readonly posTmp = new THREE.Vector3();
  private readonly p0Tmp = new THREE.Vector3();
  private readonly p1Tmp = new THREE.Vector3();
  private readonly quatTmp = new THREE.Quaternion();
  private readonly scaleTmp = new THREE.Vector3();

  constructor(
    private readonly context: WorldContext,
    private readonly surface: VisibleSurface
  ) {
    this.ringMaterial = new THREE.LineBasicMaterial({
      vertexColors: true,
      transparent: true,
      opacity: ERROR_RING_OPACITY,
      depthWrite: false,
      depthTest: false,
    });
    this.rings = new LineBuffer(16384, this.ringMaterial, 17);

    const discGeo = new THREE.CircleGeometry(1, RING_SEGMENTS).rotateX(-Math.PI * 0.5);
    this.discMaterial = new THREE.MeshBasicMaterial({
      color: 0xffffff,
      side: THREE.DoubleSide,
      transparent: true,
      opacity: ERROR_DISC_OPACITY,
      depthWrite: false,
      depthTest: false,
    });
    this.discs = new InstancedPool(discGeo, this.discMaterial, 256, {
      colored: true,
      renderOrder: 16,
    });

    this.carrierMaterial = new THREE.LineBasicMaterial({
      vertexColors: true,
      transparent: true,
      opacity: CARRIER_LINE_OPACITY,
      depthWrite: false,
      depthTest: false,
    });
    this.carriers = new LineBuffer(8192, this.carrierMaterial, 18);

    this.meshes = [this.discs.mesh, this.rings.mesh, this.carriers.mesh];
  }

  public clear(): void {
    this.smoothed.clear();
    this.targetDiscs.clear();
  }

  public update(): void {
    const { sim, frame } = this.context;
    const info = sim.spotting.getSelected();
    this.rings.begin();
    this.discs.begin();
    this.carriers.begin();

    if (info.shooters.length === 0 && info.radio_links.length === 0) {
      this.smoothed.clear();
      this.targetDiscs.clear();
      this.flush(0);
      return;
    }

    const overlayOpacity = Math.max(frame.worldOpacity, 0.55);
    const smoothT = 1 - Math.exp(-9 * Math.max(frame.dt, 0.016));
    this.seenIds.clear();
    this.targetDiscs.clear();

    for (const shooter of info.shooters) {
      this.seenIds.add(shooter.unit_id);
      this.drawErrorCircle(shooter, smoothT, frame.seconds);
    }
    for (const id of this.smoothed.keys()) {
      if (!this.seenIds.has(id)) this.smoothed.delete(id);
    }
    for (const disc of this.targetDiscs.values()) {
      this.posTmp.set(disc.x, disc.y, disc.z);
      this.quatTmp.identity();
      this.scaleTmp.set(disc.radius, 1, disc.radius);
      this.matrixTmp.compose(this.posTmp, this.quatTmp, this.scaleTmp);
      this.discs.add(this.matrixTmp, disc.color);
    }

    for (const link of info.radio_links) {
      this.drawRadioLink(link);
    }

    this.flush(overlayOpacity);
  }

  private flush(opacity: number): void {
    this.ringMaterial.opacity = ERROR_RING_OPACITY * opacity;
    this.discMaterial.opacity = ERROR_DISC_OPACITY * opacity;
    this.carrierMaterial.opacity = CARRIER_LINE_OPACITY * opacity;

    this.rings.flush();
    this.discs.flush();
    this.carriers.flush();
  }

  private drawErrorCircle(shooter: SpottedShooterInfo, smoothT: number, seconds: number): void {
    const targetRadius = Math.max(0.35, shooter.error_radius);
    let state = this.smoothed.get(shooter.unit_id);
    if (!state) {
      state = { x: shooter.aim_x, z: shooter.aim_z, radius: targetRadius };
      this.smoothed.set(shooter.unit_id, state);
    } else {
      state.x += (shooter.aim_x - state.x) * smoothT;
      state.z += (shooter.aim_z - state.z) * smoothT;
      state.radius += (targetRadius - state.radius) * smoothT;
    }

    const { x, z, radius } = state;
    const y = this.surface.markHeight(x, z, 0.32);

    if (shooter.pending_call_in) {
      this.colorTmp.copy(COLOR_ACQUIRING);
    } else if (shooter.bracket_spotter_id === 0) {
      this.colorTmp.copy(COLOR_AMBER);
    } else {
      const ratio = Math.max(
        0,
        Math.min(1, shooter.bracket_steps / Math.max(1, shooter.bracket_max_steps))
      );
      this.colorTmp.copy(COLOR_CYAN).lerp(COLOR_EMERALD, ratio);
    }

    const drawRadius = shooter.pending_call_in
      ? radius * (0.94 + 0.06 * Math.sin(seconds * 6.0))
      : radius;

    // Deduplicate filled translucent discs per target so 20 tanks don't stack to ~90% opacity.
    const existingDisc = this.targetDiscs.get(shooter.target_id);
    if (!existingDisc) {
      this.targetDiscs.set(shooter.target_id, {
        x,
        y,
        z,
        radius: drawRadius,
        color: this.colorTmp.clone(),
      });
    } else if (drawRadius > existingDisc.radius) {
      existingDisc.x = x;
      existingDisc.y = y;
      existingDisc.z = z;
      existingDisc.radius = drawRadius;
      existingDisc.color.copy(this.colorTmp);
    }

    // Segmented dashed ring draped over terrain (every other segment dashed when unbracketed/acquiring).
    const step = shooter.bracket_spotter_id === 0 || shooter.pending_call_in ? 2 : 1;
    const lift = 0.36;
    for (let i = 0; i < RING_SEGMENTS; i += step) {
      const a0 = (i / RING_SEGMENTS) * Math.PI * 2;
      const a1 = ((i + 1) / RING_SEGMENTS) * Math.PI * 2;
      const x0 = x + Math.cos(a0) * drawRadius;
      const z0 = z + Math.sin(a0) * drawRadius;
      const x1 = x + Math.cos(a1) * drawRadius;
      const z1 = z + Math.sin(a1) * drawRadius;
      this.rings.add(
        x0,
        this.surface.markHeight(x0, z0, lift),
        z0,
        x1,
        this.surface.markHeight(x1, z1, lift),
        z1,
        this.colorTmp
      );
    }

    // Subtle center crosshair ticks.
    const cross = Math.max(0.28, Math.min(0.9, drawRadius * 0.28));
    this.rings.add(x - cross, y + 0.04, z, x + cross, y + 0.04, z, this.colorTmp);
    this.rings.add(x, y + 0.04, z - cross, x, y + 0.04, z + cross, this.colorTmp);
  }

  private sampleArc(
    fromX: number,
    fromY: number,
    fromZ: number,
    toX: number,
    toY: number,
    toZ: number,
    arcLift: number,
    t: number,
    out: THREE.Vector3
  ): void {
    const x = fromX + (toX - fromX) * t;
    const z = fromZ + (toZ - fromZ) * t;
    const ground = this.surface.markHeight(x, z, 0.9);
    const base = fromY + (toY - fromY) * t + 0.9;
    out.set(x, Math.max(ground, base) + arcLift * Math.sin(Math.PI * t), z);
  }

  private drawRadioLink(link: RadioLinkInfo): void {
    const dist = Math.hypot(link.to_x - link.from_x, link.to_z - link.from_z);
    if (dist < 1.0) return;

    const color = link.is_bracketed ? COLOR_LINK_BRACKETED : COLOR_LINK_UNBRACKETED;
    const arcLift = Math.min(6.0, Math.max(1.2, dist * 0.14));

    // Faint dotted carrier line along the arc.
    for (let i = 0; i < ARC_STEPS; i += 2) {
      this.sampleArc(
        link.from_x,
        link.from_y,
        link.from_z,
        link.to_x,
        link.to_y,
        link.to_z,
        arcLift,
        i / ARC_STEPS,
        this.p0Tmp
      );
      this.sampleArc(
        link.from_x,
        link.from_y,
        link.from_z,
        link.to_x,
        link.to_y,
        link.to_z,
        arcLift,
        (i + 1) / ARC_STEPS,
        this.p1Tmp
      );
      this.carriers.add(
        this.p0Tmp.x,
        this.p0Tmp.y,
        this.p0Tmp.z,
        this.p1Tmp.x,
        this.p1Tmp.y,
        this.p1Tmp.z,
        color
      );
    }
  }
}
