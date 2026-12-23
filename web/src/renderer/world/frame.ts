import type { SfxEngine } from '../../audio/sfxEngine';
import { FowState } from '../../bridge/abi';
import type { SimBridge } from '../../bridge/simBridge';
import type { StrategicIsoCamera } from '../camera';
import type { VfxLayer } from '../vfxLayer';
import type { GroundRings } from './groundRings';
import type { IconLayer } from './icons';

/**
 * Details that are only shown when zoomed in further than this. The unit is that of
 * `StrategicIsoCamera.frustumHalfH`: half the height of the view, in tiles.
 */
export const MAX_ZOOM = {
  statusBars: 80,
  workEffects: 56,
  diggingDust: 52,
  treadTracks: 48,
  /** Bars of units that are damaged but not selected, and marks on hidden infantry. */
  unselectedUnitBars: 44,
} as const;

/** What drawing the world needs to know about the current frame. */
export class WorldFrame {
  /** Since the last frame, in seconds. 0 while paused. */
  public dt = 0;
  /** The sum of all `dt`. */
  public seconds = 0;
  /** Counts the frames that weren't paused. */
  public number = 0;
  public isPaused = false;
  /** After the tab was in the background, so that not everything explodes at once. */
  public isMuted = false;

  /** Whether units of other teams are shown wherever they are. */
  public isOmniscient = false;
  public zoom = 0;
  /** 0 when zoomed in, 1 when zoomed so far out that icons replace the world. Between: both. */
  public iconBlend = 0;
  public showWorld = true;
  public showIcons = false;
  /** Size of an icon with the size 1. */
  public iconScale = 0;

  private isFogLifted = false;
  private halfWidth = 0;
  private halfDepth = 0;

  constructor(
    private readonly sim: SimBridge,
    private readonly camera: StrategicIsoCamera
  ) {}

  public start(dt: number, isPaused: boolean): void {
    this.isPaused = isPaused;
    this.dt = isPaused ? 0 : dt;
    this.seconds += this.dt;
    if (!isPaused) this.number++;
  }

  /** Call after the camera has moved. */
  public look(isOmniscient: boolean, hasFog: boolean): void {
    const { camera } = this;
    this.isOmniscient = isOmniscient;
    this.isFogLifted = isOmniscient || !hasFog;
    this.zoom = camera.frustumHalfH;
    this.iconBlend = camera.getIconBlend();
    this.showWorld = this.worldOpacity > 0.01;
    this.showIcons = this.iconBlend > 0.01;
    this.iconScale = this.zoom * 0.042;
    // Wide enough for what is tall, and for what casts a shadow into the view.
    this.halfWidth = this.zoom * camera.getGroundAspect() + 18;
    this.halfDepth = this.zoom / camera.getIsoPitchSin() + 20;
  }

  public get worldOpacity(): number {
    return 1 - this.iconBlend;
  }

  /** True in one of `interval` frames, which differs between things with different `index`. */
  public isTurnOf(index: number, interval: number): boolean {
    return (this.number + index) % interval === 0;
  }

  /** `size` is how far it extends beyond what the usual margin allows for. */
  public isOnScreen(x: number, z: number, size = 0): boolean {
    const { targetX, targetZ, groundRight, groundForward } = this.camera;
    const dx = x - targetX;
    const dz = z - targetZ;
    return (
      Math.abs(dx * groundRight.x + dz * groundRight.z) <= this.halfWidth + size &&
      Math.abs(dx * groundForward.x + dz * groundForward.z) <= this.halfDepth + size
    );
  }

  /** Whether the player sees this place now. */
  public isVisible(x: number, z: number): boolean {
    return this.isFogLifted || this.fogAt(x, z) === FowState.Visible;
  }

  /** Whether the player has ever seen this place. */
  public isExplored(x: number, z: number): boolean {
    return this.isFogLifted || this.fogAt(x, z) >= FowState.Shroud;
  }

  private fogAt(x: number, z: number): FowState {
    const { sim } = this;
    return sim.views.fowGrid[tileIndex(sim, x, z)];
  }
}

/** Index of a tile in the grids of the map. Outside the map, that of the nearest tile. */
export function tileIndex(sim: SimBridge, x: number, z: number): number {
  const width = sim.getMapWidth();
  const height = sim.getMapHeight();
  const column = Math.max(0, Math.min(width - 1, x | 0));
  const row = Math.max(0, Math.min(height - 1, z | 0));
  return row * width + column;
}

/** What the classes that draw the world share. */
export interface WorldContext {
  sim: SimBridge;
  frame: WorldFrame;
  vfx: VfxLayer;
  sfx: SfxEngine;
  icons: IconLayer;
  rings: GroundRings;
  /** From 1 to 9, or 0 if it is in none. */
  controlGroupOf: (entityId: number) => number;
}
