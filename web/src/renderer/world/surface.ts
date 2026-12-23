import { TerrainKind } from '../../bridge/abi';
import type { SimBridge } from '../../bridge/simBridge';
import { sampleVisualSurfaceInfo, type VisualSurfaceSample } from '../roadBridgeMesh';
import type { CraterPlacement } from '../vfx/decals';
import { tileIndex } from './frame';

/** Placing a crater samples the surface 13 times. */
const MAX_CRATERS_PER_FRAME = 6;
/** Height of a crater above the surface. */
const CRATER_LIFT = 0.035;
/** Size of the crater's square, relative to the radius of the explosion, and half its width. */
const CRATER_SCALE = 0.52;
const CRATER_HALF_WIDTH = 1.3;
const MAX_SLOPE = 0.75;

const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(max, value));

/** The ground as it is drawn: with roads, plazas and bridges on top of the terrain. */
export class VisibleSurface {
  private cratersLeft = 0;

  constructor(
    private readonly sim: SimBridge,
    private readonly getSurfaceHeights: () => Float32Array
  ) {}

  public startFrame(): void {
    this.cratersLeft = MAX_CRATERS_PER_FRAME;
  }

  /** The height for lines and marks that lie on the ground, which can be a little above it. */
  public markHeight(x: number, z: number, lift: number): number {
    const ground = Math.max(0.35, this.sim.sampleHeight(x, z));
    switch (this.sim.views.terrainTypes[tileIndex(this.sim, x, z)]) {
      case TerrainKind.Road:
        return ground + 0.14 + lift;
      case TerrainKind.Bridge:
        return Math.max(ground + 0.18, 1.92) + lift;
      default:
        return ground + lift;
    }
  }

  /**
   * Fits the crater of an explosion to the surface. Null on water, and when there were too many
   * craters in this frame.
   */
  public placeCrater(x: number, z: number, radius: number): CraterPlacement | null {
    if (this.cratersLeft <= 0) return null;
    this.cratersLeft--;
    const center = this.sample(x, z);
    if (!center) return null;

    // On a bridge, it must not reach over the edge.
    if (center.bridgeEdgeClearance !== null) {
      const maxScale = Math.max(0.6, (center.bridgeEdgeClearance + 0.15) / CRATER_HALF_WIDTH);
      radius = Math.min(radius, maxScale / CRATER_SCALE);
    }
    const halfWidth = CRATER_HALF_WIDTH * clamp(radius * CRATER_SCALE, 0.6, 2.6);

    // Tilt it like the surface around the center.
    const reach = Math.max(0.55, halfWidth * 0.75);
    const east = this.heightAt(x + reach, z);
    const west = this.heightAt(x - reach, z);
    const south = this.heightAt(x, z + reach);
    const north = this.heightAt(x, z - reach);
    const slopeX = slopeBetween(west, center.y, east, reach);
    const slopeZ = slopeBetween(north, center.y, south, reach);

    // Lift it where the surface bulges through, such as at a curb or the crown of a road.
    let bulge = 0;
    const include = (dx: number, dz: number, height: number | null) => {
      // Much higher is a cliff or a wall.
      if (height === null || height > center.y + 0.18) return;
      bulge = Math.max(bulge, height - (center.y + slopeX * dx + slopeZ * dz));
    };
    include(reach, 0, east);
    include(-reach, 0, west);
    include(0, reach, south);
    include(0, -reach, north);
    const diagonal = reach * 0.72;
    const edge = Math.max(0.7, halfWidth * 0.94);
    for (const side of [-1, 1]) {
      include(side * edge, 0, this.heightAt(x + side * edge, z));
      include(0, side * edge, this.heightAt(x, z + side * edge));
      for (const otherSide of [-1, 1]) {
        const dx = side * diagonal;
        const dz = otherSide * diagonal;
        include(dx, dz, this.heightAt(x + dx, z + dz));
      }
    }

    const length = Math.hypot(slopeX, 1, slopeZ);
    return {
      y: center.y + Math.min(0.085, bulge) + CRATER_LIFT,
      nx: -slopeX / length,
      ny: 1 / length,
      nz: -slopeZ / length,
      radius,
    };
  }

  /** Null on water. */
  private sample(x: number, z: number): VisualSurfaceSample | null {
    const { sim } = this;
    return sampleVisualSurfaceInfo(
      x,
      z,
      sim.getMapWidth(),
      sim.getMapHeight(),
      sim.views.terrainHeights,
      this.getSurfaceHeights(),
      sim.views.riverSdf,
      sim.views.terrainTypes,
      sim.getMapFeatures()
    );
  }

  private heightAt(x: number, z: number): number | null {
    return this.sample(x, z)?.y ?? null;
  }
}

/** The slope at the middle of three heights. Steps, such as cliffs and walls, don't count. */
function slopeBetween(
  before: number | null,
  middle: number,
  after: number | null,
  distance: number
): number {
  const isStep = (height: number | null) =>
    height === null || Math.abs(height - middle) > distance * 0.85;
  const rise = isStep(after) ? null : after! - middle;
  const fall = isStep(before) ? null : middle - before!;
  const total = (rise ?? fall ?? 0) + (fall ?? rise ?? 0);
  return clamp(total / (2 * distance), -MAX_SLOPE, MAX_SLOPE);
}
