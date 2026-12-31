import type { RoadJunction, RoadKind } from '../../bridge/mapFeatures';
import type { BridgeShape } from './bridgeShape';
import {
  angleBetween,
  between,
  bezierInterior,
  direction,
  directionOfAngle,
  distance,
  leftOf,
  locate,
  move,
  normalizeAngle,
  reverse,
  type Vec2,
} from './geom2d';
import { createRoad, isDirt, type Road } from './roadNetwork';
import { curbWidth } from './roadProfile';

/** Arms closer together than this are one road. */
const SAME_ARM_ANGLE = 0.17;
/** How much the direction of a road can differ from that of its arm. */
const MATCHING_ARM_ANGLE = 0.42;

/** Where one road joins a junction. */
interface JunctionArm {
  angle: number;
  halfWidth: number;
  kind: RoadKind;
  /** From the center to where the road's own asphalt starts. */
  mouthDistance: number;
}

/** The curb between two neighboring arms. */
export interface JunctionCorner {
  readonly points: readonly Vec2[];
  readonly hasEdgeLine: boolean;
}

/** One piece of asphalt that joins three or more paved roads. */
export interface Junction {
  readonly center: Vec2;
  readonly arms: readonly JunctionArm[];
  /** The edge of the asphalt: the mouths of the arms, and the corners between them. */
  readonly outline: readonly Vec2[];
  readonly corners: readonly JunctionCorner[];
  readonly curbWidth: number;
  /** Of its surface. */
  readonly kind: RoadKind;
}

export function createJunctions(
  mapJunctions: readonly RoadJunction[],
  bridges: readonly BridgeShape[],
  roads: readonly Road[]
): Junction[] {
  const isOnBridge = (p: Vec2) =>
    bridges.some((b) => b.isInRectangle(p, { margin: 1, widthShare: 0.85, withRamps: true }));
  const hubs = mapJunctions
    .filter((junction) => !isOnBridge(junction))
    .map((junction) => ({ junction, arms: createArms(junction, roads) }))
    .filter(({ arms }) => arms.length >= 3)
    .map(({ junction, arms }) => createJunction({ x: junction.x, z: junction.z }, arms));
  return [...hubs, ...createTwoArmJunctions(hubs, bridges, roads)];
}

/**
 * Synthesizes rounded corner junctions where two distinct paved polylines share an endpoint at a
 * bend (e.g. L-corners on `industrial_canals` or base bends on `timberline`), which the sim's
 * `>= 3`-arm junction detector omits.
 */
function createTwoArmJunctions(
  existing: readonly Junction[],
  bridges: readonly BridgeShape[],
  roads: readonly Road[]
): Junction[] {
  const isOnBridge = (p: Vec2) =>
    bridges.some((b) => b.isInRectangle(p, { margin: 1, widthShare: 0.85, withRamps: true }));
  interface EndpointCluster {
    center: Vec2;
    roadIndices: Set<number>;
    rawArms: { angle: number; halfWidth: number; kind: RoadKind }[];
  }
  const clusters: EndpointCluster[] = [];
  roads.forEach((road, roadIdx) => {
    if (isDirt(road) || road.points.length < 2) return;
    const ends: [Vec2, Vec2][] = [
      [road.points[0], road.points[1]],
      [road.points.at(-1)!, road.points.at(-2)!],
    ];
    for (const [end, next] of ends) {
      if (distance(end, next) < 0.25) continue;
      const angle = Math.atan2(next.z - end.z, next.x - end.x);
      const arm = { angle, halfWidth: road.halfWidth, kind: road.kind };
      const cluster = clusters.find((c) => distance(c.center, end) < 1.15);
      if (cluster) {
        cluster.roadIndices.add(roadIdx);
        cluster.rawArms.push(arm);
      } else {
        clusters.push({
          center: { x: end.x, z: end.z },
          roadIndices: new Set([roadIdx]),
          rawArms: [arm],
        });
      }
    }
  });

  const corners: Junction[] = [];
  for (const cluster of clusters) {
    if (cluster.roadIndices.size < 2) continue;
    const { center } = cluster;
    if (isOnBridge(center)) continue;
    if (existing.some((j) => distance(j.center, center) < 2.2)) continue;
    if (corners.some((j) => distance(j.center, center) < 2.2)) continue;
    const maxHw = Math.max(...cluster.rawArms.map((a) => a.halfWidth));
    const arms = createArms(
      {
        x: center.x,
        z: center.z,
        radius: Math.max(maxHw * 1.35, 3.4),
        arms: cluster.rawArms.map((a) => ({
          angle_rad: a.angle,
          half_width: a.halfWidth,
          kind: a.kind,
        })),
      },
      roads
    );
    if (arms.length !== 2) continue;
    const bend = angleBetween(arms[0].angle, arms[1].angle);
    if (bend <= 0.22 || bend >= Math.PI - 0.14) continue;
    corners.push(createJunction(center, arms));
  }
  return corners;
}

/** Whether `p` is on the asphalt, or up to `pad` outside of it. */
export function isOnJunction({ center, outline }: Junction, p: Vec2, pad: number): boolean {
  const fromCenter = distance(center, p);
  if (fromCenter <= Math.max(0.01, pad)) return true;
  // Every point of the outline is visible from the center, so moving `p` towards it is as good as
  // making the outline larger.
  const q = move(center, direction(center, p), fromCenter - pad);
  return isInPolygon(q, outline);
}

/**
 * The paved roads without the parts that are on junctions, which splits those that pass through
 * one. The other roads stay as they are.
 */
export function trimRoads(roads: readonly Road[], junctions: readonly Junction[]): Road[] {
  return roads.flatMap((road) => {
    if (isDirt(road)) return [road];
    const trim = (points: readonly Vec2[]) => trimStart(points, junctions, road.kind);
    return splitAtJunctions(road.points, junctions)
      .map((points) => trim(points))
      .map((points) => [...trim([...points].reverse())].reverse())
      .filter((points) => points.length >= 2)
      .map((points, i) =>
        createRoad(
          {
            kind: road.kind,
            width: road.halfWidth * 2,
            // They stay where they are, so any part can have them.
            crosswalks: i === 0 ? [...road.crosswalks] : [],
          },
          points
        )
      );
  });
}

function createArms(junction: RoadJunction, roads: readonly Road[]): JunctionArm[] {
  const { arms: mapArms, radius } = junction;
  const sorted = mapArms
    .filter((arm) => arm.kind !== 'DirtTrack')
    .map((arm) => {
      const halfWidth = Math.max(1.2, arm.half_width);
      const reach = arm.kind === 'BrickStreet' ? STREET_REACH : Math.max(7.5, halfWidth * 2.1);
      return {
        angle: normalizeAngle(directionOfRoad(roads, junction, arm.angle_rad, reach)),
        halfWidth,
        kind: arm.kind,
        mouthDistance: Math.max(radius, halfWidth + 1.35),
      };
    })
    .sort((a, b) => a.angle - b.angle);

  const arms: JunctionArm[] = [];
  for (const arm of sorted) {
    const same = arms.find((other) => angleBetween(other.angle, arm.angle) < SAME_ARM_ANGLE);
    if (!same) {
      arms.push(arm);
    } else if (arm.halfWidth > same.halfWidth) {
      same.halfWidth = arm.halfWidth;
      same.kind = arm.kind;
    }
  }
  return arms;
}

function createJunction(center: Vec2, arms: JunctionArm[]): Junction {
  const pairs = arms.map((arm, i) => [arm, arms[(i + 1) % arms.length]] as const);
  for (const [arm, next] of pairs) moveMouthsPastCorner(arm, next);

  const corners = pairs.map(([arm, next]) => ({
    points: cornerCurve(center, arm, next),
    hasEdgeLine: arm.kind === 'Highway' || next.kind === 'Highway',
  }));
  const kind = arms.some((arm) => arm.kind === 'Highway')
    ? 'Highway'
    : arms.every((arm) => arm.kind === 'BrickStreet')
      ? 'BrickStreet'
      : 'UrbanStreet';
  const maxWidth = 2 * Math.max(...arms.map((arm) => arm.halfWidth));
  return {
    center,
    arms,
    outline: corners.flatMap(({ points }, i) => [
      mouthEdge(center, arms[i], -1),
      ...points.slice(0, -1),
    ]),
    corners,
    curbWidth: curbWidth(kind, maxWidth),
    kind,
  };
}

/** Whether the edges of two arms meet: they neither point the same way, nor away from each other. */
const doEdgesMeet = (angle: number) => angle > 0.22 && angle < Math.PI - 0.14;

/** How far from the center the left edge of `arm` meets the right edge of `next`. */
const edgeCrossing = (arm: JunctionArm, next: JunctionArm, angle: number): number =>
  (arm.halfWidth * Math.cos(angle) + next.halfWidth) / Math.sin(angle);

/** Leaves room for a round corner between two neighboring arms. */
function moveMouthsPastCorner(arm: JunctionArm, next: JunctionArm): void {
  const angle = normalizeAngle(next.angle - arm.angle);
  let armDistance = Math.max(arm.halfWidth, next.halfWidth) + 1.45;
  let nextDistance = armDistance;
  if (doEdgesMeet(angle)) {
    const cornerSize = angle < 1.1 ? 1.35 : 1.75;
    const limit = Math.max(11.5, (arm.halfWidth + next.halfWidth) * 2.2 + 2);
    armDistance = Math.min(limit, edgeCrossing(arm, next, angle) + cornerSize);
    nextDistance = Math.min(limit, edgeCrossing(next, arm, angle) + cornerSize);
  }
  arm.mouthDistance = Math.max(arm.mouthDistance, armDistance);
  next.mouthDistance = Math.max(next.mouthDistance, nextDistance);
}

/** `side`: 1 for the left edge of the arm, seen from the center, and -1 for the right one. */
function mouthEdge(center: Vec2, arm: JunctionArm, side: 1 | -1): Vec2 {
  const outward = directionOfAngle(arm.angle);
  return move(
    move(center, outward, arm.mouthDistance),
    leftOf(outward),
    side * arm.halfWidth
  );
}

/** From the left edge of the mouth of `arm` to the right edge of the mouth of `next`. */
function cornerCurve(center: Vec2, arm: JunctionArm, next: JunctionArm): Vec2[] {
  const start = mouthEdge(center, arm, 1);
  const end = mouthEdge(center, next, -1);
  const angle = normalizeAngle(next.angle - arm.angle);
  if (doEdgesMeet(angle)) {
    const toStart = directionOfAngle(arm.angle);
    const corner = move(start, toStart, edgeCrossing(arm, next, angle) - arm.mouthDistance);
    return [start, ...bezierInterior(start, corner, end, 8), end];
  }
  if (angle <= Math.PI + 0.14) {
    return [start, between(start, end, 0.25), between(start, end), between(start, end, 0.75), end];
  }
  const interior =
    roundedCorner(start, arm, end, next) ??
    arcAround(center, start, end, Math.max(arm.halfWidth, next.halfWidth) + 0.65);
  return [start, ...interior, end];
}

/** The outside of a bend: straight along both arms, with a round corner. Null if it doesn't fit. */
function roundedCorner(
  start: Vec2,
  arm: JunctionArm,
  end: Vec2,
  next: JunctionArm
): Vec2[] | null {
  const inward = reverse(directionOfAngle(arm.angle));
  const nextInward = reverse(directionOfAngle(next.angle));
  const determinant = inward.z * nextInward.x - inward.x * nextInward.z;
  if (Math.abs(determinant) <= 0.08) return null;

  // How far the edges of both arms go on until they meet.
  const gap = { x: end.x - start.x, z: end.z - start.z };
  const length = (gap.z * nextInward.x - gap.x * nextInward.z) / determinant;
  const nextLength = (inward.x * gap.z - inward.z * gap.x) / determinant;
  const fits = (l: number) => l > 0.6 && l < 34;
  if (!fits(length) || !fits(nextLength)) return null;

  const corner = move(start, inward, length);
  const cornerSize = Math.min(2.8, Math.min(length, nextLength) * 0.62);
  const curveStart = move(corner, inward, -cornerSize);
  const curveEnd = move(corner, nextInward, -cornerSize);
  return [
    ...(length - cornerSize > 0.35 ? [between(start, curveStart)] : []),
    curveStart,
    ...bezierInterior(curveStart, corner, curveEnd, 10),
    curveEnd,
    ...(nextLength - cornerSize > 0.35 ? [between(curveEnd, end)] : []),
  ];
}

function arcAround(center: Vec2, start: Vec2, end: Vec2, radius: number): Vec2[] {
  const angleTo = (p: Vec2) => Math.atan2(p.z - center.z, p.x - center.x);
  const startAngle = angleTo(start);
  const sweep = normalizeAngle(angleTo(end) - startAngle);
  const points: Vec2[] = [];
  for (let i = 1; i < 10; i++) {
    points.push(move(center, directionOfAngle(startAngle + (sweep * i) / 10), radius));
  }
  return points;
}

function isInPolygon(p: Vec2, polygon: readonly Vec2[]): boolean {
  let isInside = false;
  polygon.forEach((a, i) => {
    const b = polygon.at(i - 1)!;
    const crosses = a.z > p.z !== b.z > p.z;
    if (crosses && p.x < a.x + ((b.x - a.x) * (p.z - a.z)) / (b.z - a.z)) isInside = !isInside;
  });
  return isInside;
}

function splitAtJunctions(points: readonly Vec2[], junctions: readonly Junction[]): Vec2[][] {
  const parts: Vec2[][] = [];
  let part = [points[0]];
  const splitAt = (p: Vec2) => {
    part.push(p);
    parts.push(part);
    part = [p];
  };
  for (let i = 0; i + 1 < points.length; i++) {
    const [a, b] = [points[i], points[i + 1]];
    const length = distance(a, b);
    junctions
      .map(({ center }) => ({ center, ...locate(center, a, direction(a, b)) }))
      .filter(({ along, left }) => {
        const isInside = along > 0.01 * length && along < 0.99 * length;
        return length > 0.5 && isInside && Math.abs(left) < 0.85;
      })
      .sort((p, q) => p.along - q.along)
      .forEach(({ center }) => splitAt(center));

    const isLast = i + 2 === points.length;
    if (!isLast && junctions.some(({ center }) => distance(center, b) < 0.9)) splitAt(b);
    else part.push(b);
  }
  parts.push(part);

  // The two ends of a ring are one stretch of road, unless a junction is there.
  const isRing = parts.length >= 2 && distance(points[0], points.at(-1)!) < 0.05;
  if (isRing && !junctions.some(({ center }) => distance(center, points[0]) < 0.95)) {
    const last = parts.pop()!;
    parts[0] = [...last, ...parts[0].slice(1)];
  }
  return parts;
}

/** If the road starts on a junction, lets it start flush at the mouth. Empty if nothing remains. */
function trimStart(
  points: readonly Vec2[],
  junctions: readonly Junction[],
  kind: RoadKind
): readonly Vec2[] {
  if (points.length < 2) return [];
  const start = points[0];
  const junction = junctions.find(({ center }) => distance(center, start) < 0.95);
  const arm = junction && findArm(junction, points, kind);
  if (!arm) return points;
  return alignWithMouth(points, junction.center, arm);
}

/**
 * Cuts a paved road where it crosses the straight mouth plane of `arm` and blends any curved road
 * smoothly into the mouth with a C1-aligned collar so curbs, edge lines, and asphalt meet flush.
 */
function alignWithMouth(
  points: readonly Vec2[],
  center: Vec2,
  { angle, mouthDistance }: JunctionArm
): readonly Vec2[] {
  const outward = directionOfAngle(angle);
  const mouth = move(center, outward, mouthDistance);
  let cutPt: Vec2 | null = null;
  let tailStart = -1;
  for (let i = 0; i + 1 < points.length; i++) {
    const a = points[i];
    const b = points[i + 1];
    const aAlong = locate(a, center, outward).along;
    const bAlong = locate(b, center, outward).along;
    if (aAlong <= mouthDistance + 1e-4 && bAlong >= mouthDistance - 1e-4 && bAlong > aAlong + 1e-6) {
      const t = Math.max(0, Math.min(1, (mouthDistance - aAlong) / (bAlong - aAlong)));
      cutPt = between(a, b, t);
      tailStart = i + 1;
      break;
    }
  }
  if (!cutPt || tailStart < 0) return [];
  const tail = points.slice(tailStart).filter((p, i) => i > 0 || distance(p, cutPt) > 0.02);
  if (tail.length === 0) return [];

  // Fast path: straight road already aligned with the mouth plane.
  const outAngle = Math.atan2(tail[0].z - cutPt.z, tail[0].x - cutPt.x);
  if (distance(cutPt, mouth) < 0.03 && angleBetween(outAngle, angle) < 0.015) {
    return [mouth, ...tail];
  }

  const poly = [cutPt, ...tail];
  let totalLen = 0;
  for (let i = 0; i + 1 < poly.length; i++) totalLen += distance(poly[i], poly[i + 1]);
  if (totalLen < 0.05) return [];

  const blendDist = Math.min(4.5, totalLen * 0.5);
  let walked = 0;
  let p1 = poly.at(-1)!;
  let t1 = direction(poly.at(-2)!, poly.at(-1)!);
  let restTail: Vec2[] = [];
  for (let i = 0; i + 1 < poly.length; i++) {
    const segLen = distance(poly[i], poly[i + 1]);
    if (walked + segLen >= blendDist && segLen > 1e-5) {
      const f = (blendDist - walked) / segLen;
      p1 = between(poly[i], poly[i + 1], f);
      t1 = direction(poly[i], poly[i + 1]);
      restTail = poly.slice(i + 1).filter((p) => distance(p, p1) > 0.02);
      break;
    }
    walked += segLen;
  }

  const collar = move(mouth, outward, 0.35);
  if (blendDist < 0.8) {
    return [mouth, collar, ...restTail];
  }
  const handleLen = Math.min(distance(collar, p1) * 0.42, 2.2);
  const c1 = move(collar, outward, handleLen);
  const c2 = move(p1, reverse(t1), handleLen);
  const bezier: Vec2[] = [];
  const steps = 6;
  for (let s = 1; s < steps; s++) {
    bezier.push(cubicBezier(collar, c1, c2, p1, s / steps));
  }
  return [mouth, collar, ...bezier, p1, ...restTail];
}

function cubicBezier(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: number): Vec2 {
  const u = 1 - t;
  const w0 = u * u * u;
  const w1 = 3 * u * u * t;
  const w2 = 3 * u * t * t;
  const w3 = t * t * t;
  return {
    x: w0 * p0.x + w1 * p1.x + w2 * p2.x + w3 * p3.x,
    z: w0 * p0.z + w1 * p1.z + w2 * p2.z + w3 * p3.z,
  };
}

/** Village streets bend, so what counts is where the street is at the edge of the junction. */
const STREET_REACH = 5.5;

/** Where a paved road leaving `center` at `angle` actually sits `reach` tiles away. */
function directionOfRoad(
  roads: readonly Road[],
  center: Vec2,
  angle: number,
  reach: number
): number {
  const angleTo = (from: Vec2, to: Vec2) => Math.atan2(to.z - from.z, to.x - from.x);
  for (const road of roads) {
    if (isDirt(road)) continue;
    for (const path of [road.points, [...road.points].reverse()]) {
      const start = path.findIndex(
        (p, i) =>
          i + 1 < path.length &&
          distance(p, center) <= 0.95 &&
          angleBetween(angleTo(p, path[i + 1]), angle) <= 0.05
      );
      if (start < 0) continue;
      const end = path.findIndex((p, i) => i > start && distance(p, center) >= reach);
      if (end < 0) {
        const last = path.at(-1)!;
        return distance(center, last) > 0.25 ? angleTo(center, last) : angle;
      }
      const [near, far] = [distance(path[end - 1], center), distance(path[end], center)];
      return angleTo(
        center,
        between(path[end - 1], path[end], Math.max(0, (reach - near) / Math.max(1e-5, far - near)))
      );
    }
  }
  return angle;
}

function findArm(
  { center, arms }: Junction,
  points: readonly Vec2[],
  kind: RoadKind
): JunctionArm | undefined {
  const start = points[0];
  const initAngle = Math.atan2(points[1].z - start.z, points[1].x - start.x);
  const reach =
    kind === 'BrickStreet'
      ? STREET_REACH
      : Math.max(7.5, Math.max(...arms.map((a) => a.halfWidth)) * 2.1);
  let reachAngle = initAngle;
  for (let i = 1; i < points.length; i++) {
    if (distance(points[i], center) >= reach) {
      const prev = distance(points[i - 1], center);
      const curr = distance(points[i], center);
      const target = between(
        points[i - 1],
        points[i],
        Math.max(0, (reach - prev) / Math.max(1e-5, curr - prev))
      );
      reachAngle = Math.atan2(target.z - center.z, target.x - center.x);
      break;
    }
    reachAngle = Math.atan2(points[i].z - center.z, points[i].x - center.x);
  }
  const turn = (arm: JunctionArm) =>
    Math.min(angleBetween(arm.angle, initAngle), angleBetween(arm.angle, reachAngle));
  return arms
    .filter((arm) => turn(arm) < Math.max(MATCHING_ARM_ANGLE, 0.55))
    .sort((a, b) => turn(a) - turn(b))[0];
}
