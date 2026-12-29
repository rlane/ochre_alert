import type { UrbanPlaza } from '../../bridge/mapFeatures';
import { directionOfAngle, locate, type Vec2 } from './geom2d';
import { isOnJunction } from './junctions';
import type { RoadLayout } from './layout';
import { isPlazaCurbBlocked, PLAZA_CURB_WIDTH } from './plazaMesh';
import { distanceToRoad, isDirt, type Road } from './roadNetwork';
import {
  ASPHALT_LIFT,
  CURB_HEIGHT,
  DIRT_LIFT,
  PLAZA_CURB_LIFT,
  PLAZA_LIFT,
  ROUND_SQUARE_LIFT,
  WATER_LEVEL,
} from './roadProfile';

/** This much of the parapets counts as the bridge, or else what hits the edge is on the ground. */
const BRIDGE_EDGE = 0.08;

export interface SurfaceSample {
  y: number;
  /** On a bridge, the distance to the edge of its asphalt. Otherwise null. */
  bridgeEdgeClearance: number | null;
}

/** Tells how high the drawn surface is: the terrain with roads, plazas and bridges on top. */
export class RoadSurface {
  constructor(
    private readonly layout: RoadLayout,
    /** Of the drawn terrain, which is lower at the river than the ground that roads are built on. */
    private readonly drawnHeights: Float32Array
  ) {}

  /** Null on open water. */
  public sample(p: Vec2): SurfaceSample | null {
    const { ground, bridges, plazas, network } = this.layout;
    for (const bridge of bridges) {
      if (bridge.destroyed) continue;
      const asphalt = bridge.asphaltAt(p, 0, BRIDGE_EDGE);
      if (asphalt) {
        return { y: asphalt.y, bridgeEdgeClearance: Math.max(0, asphalt.edgeClearance) };
      }
    }
    if (ground.isWaterCell(p) || ground.distanceToRiver(p) < 0.05) return null;

    const layers = [WATER_LEVEL + 0.02, ground.interpolate(this.drawnHeights, p)];
    for (const plaza of plazas) layers.push(this.plazaHeight(plaza, p));
    if (this.layout.isOnRoundSquare(p, 0)) layers.push(ground.roadBase(p) + ROUND_SQUARE_LIFT);
    if (this.layout.junctions.some((junction) => isOnJunction(junction, p, 0))) {
      layers.push(ground.roadBase(p) + ASPHALT_LIFT);
    } else {
      for (const road of network.roads) layers.push(this.roadHeight(road, p));
      layers.push(this.junctionCurbHeight(p));
    }
    return { y: Math.max(...layers), bridgeEdgeClearance: null };
  }

  /** The other methods return -Infinity where there is nothing. */
  private plazaHeight(plaza: UrbanPlaza, p: Vec2): number {
    const { along, left } = locate(p, plaza, directionOfAngle(plaza.angle_rad));
    const outside = Math.max(Math.abs(along) - plaza.half_x, Math.abs(left) - plaza.half_z);
    if (outside <= 0) return this.layout.ground.plazaBase(p) + PLAZA_LIFT;
    if (outside > PLAZA_CURB_WIDTH || isPlazaCurbBlocked(this.layout, p)) return -Infinity;
    return this.layout.ground.plazaCurbBase(p) + PLAZA_CURB_LIFT;
  }

  private roadHeight(road: Road, p: Vec2): number {
    const { ground, network } = this.layout;
    const fromCenter = distanceToRoad(road, p, road.halfWidth + road.curbWidth);
    if (fromCenter === Infinity) return -Infinity;
    if (isDirt(road)) return ground.roadBase(p) + DIRT_LIFT;
    if (fromCenter <= road.halfWidth) return ground.roadBase(p) + ASPHALT_LIFT;
    // Curbs stop where another road or a round square joins.
    if (this.layout.isOnRoundSquare(p, 0.1)) return -Infinity;
    if (network.isOnPavedRoad(p, 0.24, road) || network.isOnDirtTrack(p)) return -Infinity;
    return ground.roadBase(p) + ASPHALT_LIFT + CURB_HEIGHT;
  }

  private junctionCurbHeight(p: Vec2): number {
    const { ground, network, junctions } = this.layout;
    const isOnCurb = junctions.some((junction) => isOnJunction(junction, p, junction.curbWidth));
    if (!isOnCurb || network.isOnPavedRoad(p, 0) || network.isOnDirtTrack(p)) return -Infinity;
    return ground.roadBase(p) + ASPHALT_LIFT + CURB_HEIGHT;
  }
}
