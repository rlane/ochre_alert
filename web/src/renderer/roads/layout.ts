import type { MapFeatures, RiverSpline, RoundSquare, UrbanPlaza } from '../../bridge/mapFeatures';
import { BridgeShape } from './bridgeShape';
import type { RoadKind } from '../../bridge/mapFeatures';
import { direction, distance, locate, type Vec2 } from './geom2d';
import type { RoadGround } from './ground';
import { createJunctions, isOnJunction, trimRoads, type Junction } from './junctions';
import { createRoad, isDirt, RoadNetwork, type Road } from './roadNetwork';
import { leadStreetsToBridges } from './villageStreets';

/** The end of a dirt track in the open, such as at a base. */
export interface TrackEnd {
  readonly center: Vec2;
  readonly halfWidth: number;
}

/** The open dead end of a paved road, which receives a semicircular cap and wrap-around curb. */
export interface PavedEnd {
  readonly center: Vec2;
  /** Unit vector pointing away from the road into the open ground. */
  readonly outward: Vec2;
  readonly halfWidth: number;
  readonly curbWidth: number;
  readonly kind: RoadKind;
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
  public readonly trackEnds: readonly TrackEnd[];
  public readonly pavedEnds: readonly PavedEnd[];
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
        .map((bridge, bridgeIndex) => ({ bridge, bridgeIndex }))
        .filter(({ bridge: b }) => Math.hypot(b.x1 - b.x0, b.z1 - b.z0) >= 0.5)
        .map(({ bridge, bridgeIndex }) => new BridgeShape(bridge, network, ground, bridgeIndex));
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
    this.trackEnds = this.findTrackEnds(roads);
    this.pavedEnds = this.findPavedEnds(roads);
  }

  private isOnPlaza(p: Vec2, pad: number): boolean {
    return this.plazas.some((plaza) => {
      const c = Math.cos(-plaza.angle_rad);
      const s = Math.sin(-plaza.angle_rad);
      const dx = p.x - plaza.x;
      const dz = p.z - plaza.z;
      return (
        Math.abs(dx * c - dz * s) <= plaza.half_x + pad &&
        Math.abs(dx * s + dz * c) <= plaza.half_z + pad
      );
    });
  }

  /** Finds open dead-end tips of paved roads that don't meet a junction, bridge, plaza, border, or other road. */
  private findPavedEnds(roads: readonly Road[]): PavedEnd[] {
    const ends: PavedEnd[] = [];
    const underBridge = { margin: 1.5, widthShare: 0.9, withRamps: true };
    const { width, height } = this.ground;
    for (const road of roads) {
      if (isDirt(road) || road.points.length < 2) continue;
      const pairs: [Vec2, Vec2][] = [
        [road.points[0], road.points[1]],
        [road.points.at(-1)!, road.points.at(-2)!],
      ];
      for (const [end, prev] of pairs) {
        if (distance(end, prev) < 0.25) continue;
        if (end.x <= 0.5 || end.z <= 0.5 || end.x >= width - 0.5 || end.z >= height - 0.5) continue;
        if (this.junctions.some((j) => distance(j.center, end) < 1.2 || isOnJunction(j, end, 0.8))) {
          continue;
        }
        if (this.bridges.some((b) => b.isInRectangle(end, underBridge))) continue;
        if (this.isOnRoundSquare(end, 0.8) || this.isOnPlaza(end, 0.8)) continue;
        if (this.wholeRoads.isOnPavedRoad(end, 0.8, road)) continue;
        // Skip rings where both ends of the same road meet.
        if (road.points.length > 2 && distance(road.points[0], road.points.at(-1)!) < 0.8) continue;
        const outward = direction(prev, end);
        // Also ignore endpoints sitting near the interior of the same road polyline.
        const onSelf = road.points.some(
          (a, i) =>
            i + 1 < road.points.length &&
            distance(a, end) > 0.8 &&
            distance(road.points[i + 1], end) > 0.8 &&
            Math.abs(locate(end, a, direction(a, road.points[i + 1])).left) < road.halfWidth + 0.8 &&
            locate(end, a, direction(a, road.points[i + 1])).along >= 0 &&
            locate(end, a, direction(a, road.points[i + 1])).along <= distance(a, road.points[i + 1])
        );
        if (onSelf) continue;
        ends.push({
          center: end,
          outward,
          halfWidth: road.halfWidth,
          curbWidth: road.curbWidth,
          kind: road.kind,
        });
      }
    }
    return ends;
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
