import type { MapFeatures, RiverSpline, RoundSquare, UrbanPlaza } from '../../bridge/mapFeatures';
import { BridgeShape } from './bridgeShape';
import { distance, type Vec2 } from './geom2d';
import type { RoadGround } from './ground';
import { createJunctions, isOnJunction, trimRoads, type Junction } from './junctions';
import { createRoad, isDirt, RoadNetwork, type Road } from './roadNetwork';
import { leadStreetsToBridges } from './villageStreets';

/** The end of a dirt track in the open, such as at a base. */
export interface TrackEnd {
  readonly center: Vec2;
  readonly halfWidth: number;
}

/** Where the roads, junctions, bridges and plazas of the map are. */
export class RoadLayout {
  /** The roads as they are drawn: paved ones end where a junction starts. */
  public readonly network: RoadNetwork;
  public readonly junctions: readonly Junction[];
  public readonly bridges: readonly BridgeShape[];
  public readonly plazas: readonly UrbanPlaza[];
  public readonly roundSquares: readonly RoundSquare[];
  public readonly fountains: readonly Vec2[];
  public readonly rivers: readonly RiverSpline[];
  /** On the classic maps, tracks end square. */
  public readonly trackEnds: readonly TrackEnd[];
  /** Whether there are brick streets, which come with cobbled bridges. */
  public readonly isVillage: boolean;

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
    const { roads } = this.wholeRoads;
    const createBridges = (network: RoadNetwork) =>
      features.bridges
        .filter((b) => Math.hypot(b.x1 - b.x0, b.z1 - b.z0) >= 0.5)
        .map((bridge) => new BridgeShape(bridge, network, ground));
    this.isVillage = roads.some(({ kind }) => kind === 'BrickStreet');
    const bridges = createBridges(this.wholeRoads);
    this.junctions = createJunctions(features.junctions, bridges, roads);
    const trimmed = trimRoads(roads, this.junctions);
    this.network = new RoadNetwork(
      this.isVillage ? leadStreetsToBridges(trimmed, bridges) : trimmed
    );
    // The ramps are as wide as the streets, which only now lead to them.
    this.bridges = this.isVillage ? createBridges(this.network) : bridges;
    this.plazas = features.plazas;
    this.roundSquares = features.round_squares ?? [];
    this.fountains = (features.fountains ?? []).map(([x, z]) => ({ x, z }));
    this.rivers = features.rivers;
    const isClassic = features.forest_species === undefined;
    this.trackEnds = isClassic ? [] : this.findTrackEnds(roads);
  }

  /** Tracks that meet have one end in common. */
  private findTrackEnds(roads: readonly Road[]): TrackEnd[] {
    const ends = new Map<string, TrackEnd>();
    const underBridge = { margin: 1, widthShare: 0.6, withRamps: true };
    for (const { points, halfWidth } of roads.filter(isDirt)) {
      for (const center of [points[0], points.at(-1)!]) {
        if (this.bridges.some((bridge) => bridge.isInRectangle(center, underBridge))) continue;
        if (this.wholeRoads.isOnPavedRoad(center, 0.6)) continue;
        ends.set(`${center.x.toFixed(1)},${center.z.toFixed(1)}`, { center, halfWidth });
      }
    }
    return [...ends.values()];
  }

  /** Whether `p` is on a round square, or up to `pad` outside of it. */
  public isOnRoundSquare(p: Vec2, pad: number): boolean {
    return this.roundSquares.some((square) => distance(square, p) < square.radius + pad);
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
