import type { CrosswalkMarker, RoadKind, RoadPolyline } from '../../bridge/mapFeatures';
import { direction, distance, distanceToSegment, locate, type Vec2 } from './geom2d';
import { curbWidth } from './roadProfile';

export interface Road {
  readonly kind: RoadKind;
  readonly halfWidth: number;
  /** 0 for a dirt track. */
  readonly curbWidth: number;
  readonly points: readonly Vec2[];
  readonly crosswalks: readonly CrosswalkMarker[];
  /** Around the points, without the width. */
  readonly bounds: { minX: number; maxX: number; minZ: number; maxZ: number };
}

export function createRoad(
  { kind, width, crosswalks }: Pick<RoadPolyline, 'kind' | 'width' | 'crosswalks'>,
  points: readonly Vec2[]
): Road {
  const xs = points.map((p) => p.x);
  const zs = points.map((p) => p.z);
  return {
    kind,
    halfWidth: width / 2,
    curbWidth: curbWidth(kind, width),
    points,
    crosswalks,
    bounds: {
      minX: Math.min(...xs),
      maxX: Math.max(...xs),
      minZ: Math.min(...zs),
      maxZ: Math.max(...zs),
    },
  };
}

export const isDirt = (road: Road): boolean => road.kind === 'DirtTrack';

/** Infinity if it is more than `limit`. */
export function distanceToRoad(road: Road, p: Vec2, limit: number): number {
  const { minX, maxX, minZ, maxZ } = road.bounds;
  if (p.x < minX - limit || p.x > maxX + limit || p.z < minZ - limit || p.z > maxZ + limit) {
    return Infinity;
  }
  let nearest = Infinity;
  for (let i = 0; i + 1 < road.points.length; i++) {
    nearest = Math.min(nearest, distanceToSegment(p, road.points[i], road.points[i + 1]));
  }
  return nearest <= limit ? nearest : Infinity;
}

const isOnRoad = (road: Road, p: Vec2, pad: number): boolean =>
  distanceToRoad(road, p, road.halfWidth + pad) < Infinity;

/** Like `isOnRoad`, but the road ends square, `endInset` short of its ends, and not in half circles. */
function isBetweenRoadEnds(road: Road, p: Vec2, pad: number, endInset: number): boolean {
  if (!isOnRoad(road, p, pad)) return false;
  const { points } = road;
  return points.slice(1).some((b, i) => {
    const a = points[i];
    const { along } = locate(p, a, direction(a, b));
    if (i === 0 && along < endInset) return false;
    if (i === points.length - 2 && along > distance(a, b) - endInset) return false;
    return distanceToSegment(p, a, b) <= road.halfWidth + pad;
  });
}

export class RoadNetwork {
  constructor(public readonly roads: readonly Road[]) {}

  /** Whether `p` is on the asphalt of any road but `except`, or up to `pad` outside of it. */
  public isOnPavedRoad(p: Vec2, pad: number, except?: Road): boolean {
    return this.roads.some((road) => road !== except && !isDirt(road) && isOnRoad(road, p, pad));
  }

  /** Like `isOnPavedRoad`, but only between the ends of a road and at least `endInset` from them. */
  public isAlongPavedRoad(p: Vec2, pad: number, endInset: number): boolean {
    return this.roads.some((road) => !isDirt(road) && isBetweenRoadEnds(road, p, pad, endInset));
  }

  /** Curbs and edge lines leave a gap where this is true. */
  public isOnDirtTrack(p: Vec2, pad = 0.18): boolean {
    return this.roads.some((road) => isDirt(road) && isOnRoad(road, p, pad));
  }

  /** The paved road that leads to `p`, the nearest one up to `limit` away. */
  public findPavedRoadAt(p: Vec2, limit: number): Road | null {
    let found: Road | null = null;
    let nearest = limit;
    for (const road of this.roads) {
      const d = isDirt(road) ? Infinity : distanceToRoad(road, p, nearest);
      if (d < nearest) {
        nearest = d;
        found = road;
      }
    }
    return found;
  }
}
