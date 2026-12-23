import type { MapFeatures, RiverSpline, UrbanPlaza } from '../../bridge/mapFeatures';
import { BridgeShape } from './bridgeShape';
import type { Vec2 } from './geom2d';
import type { RoadGround } from './ground';
import { createJunctions, isOnJunction, trimRoads, type Junction } from './junctions';
import { createRoad, RoadNetwork } from './roadNetwork';

/** Where the roads, junctions, bridges and plazas of the map are. */
export class RoadLayout {
  /** The roads as they are drawn: paved ones end where a junction starts. */
  public readonly network: RoadNetwork;
  public readonly junctions: readonly Junction[];
  public readonly bridges: readonly BridgeShape[];
  public readonly plazas: readonly UrbanPlaza[];
  public readonly rivers: readonly RiverSpline[];

  /** The roads as they are on the map, through junctions and over bridges. */
  private readonly wholeRoads: RoadNetwork;

  constructor(
    features: MapFeatures,
    public readonly ground: RoadGround
  ) {
    this.wholeRoads = new RoadNetwork(
      features.roads
        .filter((road) => road.points.length >= 2)
        .map((road) =>
          createRoad(
            road,
            road.points.map(([x, z]) => ({ x, z }))
          )
        )
    );
    this.bridges = features.bridges
      .filter((b) => Math.hypot(b.x1 - b.x0, b.z1 - b.z0) >= 0.5)
      .map((bridge) => new BridgeShape(bridge, this.wholeRoads, ground));
    this.junctions = createJunctions(features.junctions, this.bridges);
    this.network = new RoadNetwork(trimRoads(this.wholeRoads.roads, this.junctions));
    this.plazas = features.plazas;
    this.rivers = features.rivers;
  }

  /** Whether `p` is on the asphalt of a road, junction or bridge, or up to `pad` outside of it. */
  public isOnAsphalt(p: Vec2, pad: number): boolean {
    return (
      this.wholeRoads.isOnPavedRoad(p, pad) ||
      this.bridges.some((bridge) => bridge.asphaltAt(p, Math.max(0, pad), pad) !== null) ||
      this.junctions.some((junction) => isOnJunction(junction, p, pad))
    );
  }
}
