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
  return mapJunctions
    .filter((junction) => !isOnBridge(junction))
    .map((junction) => ({ junction, arms: createArms(junction, roads) }))
    .filter(({ arms }) => arms.length >= 3)
    .map(({ junction, arms }) => createJunction({ x: junction.x, z: junction.z }, arms));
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
    .map((arm) => ({
      angle: normalizeAngle(
        arm.kind === 'BrickStreet'
          ? directionOfStreet(roads, junction, arm.angle_rad)
          : arm.angle_rad
      ),
      halfWidth: Math.max(1.2, arm.half_width),
      kind: arm.kind,
      mouthDistance: Math.max(radius, arm.half_width + 1.35),
    }))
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

/** If the road starts on a junction, lets it start at the mouth. Empty if nothing remains. */
function trimStart(
  points: readonly Vec2[],
  junctions: readonly Junction[],
  kind: RoadKind
): readonly Vec2[] {
  if (points.length < 2) return [];
  const [start, second] = points;
  const junction = junctions.find(({ center }) => distance(center, start) < 0.95);
  const arm = junction && findArm(junction, start, second);
  if (!arm) return points;

  const rest = cutStart(points, arm.mouthDistance - distance(start, junction.center));
  return kind === 'BrickStreet' ? alignWithMouth(rest, junction.center, arm) : rest;
}

/** Without the first `rest` of the length. Empty if nothing remains. */
function cutStart(points: readonly Vec2[], rest: number): readonly Vec2[] {
  if (rest <= 0.01) return points;
  for (let i = 0; i + 1 < points.length; i++) {
    const length = distance(points[i], points[i + 1]);
    if (rest < length - 0.05) {
      return [between(points[i], points[i + 1], rest / length), ...points.slice(i + 1)];
    }
    rest -= length;
  }
  return [];
}

/** Village streets can bend right after the mouth, which would leave a gap at its side. */
function alignWithMouth(
  points: readonly Vec2[],
  center: Vec2,
  { angle, mouthDistance }: JunctionArm
): readonly Vec2[] {
  const outward = directionOfAngle(angle);
  const beyond = points.filter((p) => locate(p, center, outward).along > mouthDistance + 1.1);
  if (points.length < 2 || beyond.length === 0) return points;
  return [
    move(center, outward, mouthDistance),
    move(center, outward, mouthDistance + 0.5),
    ...beyond,
  ];
}

/** Village streets bend, so what counts is where the street is at the edge of the junction. */
const STREET_REACH = 5.5;

/** Where the street that leaves `center` at `angle` is, some way from there. */
function directionOfStreet(roads: readonly Road[], center: Vec2, angle: number): number {
  const angleTo = (from: Vec2, to: Vec2) => Math.atan2(to.z - from.z, to.x - from.x);
  for (const { kind, points } of roads) {
    if (kind !== 'BrickStreet') continue;
    for (const street of [points, [...points].reverse()]) {
      const start = street.findIndex(
        (p, i) =>
          i + 1 < street.length &&
          distance(p, center) <= 0.95 &&
          angleBetween(angleTo(p, street[i + 1]), angle) <= 0.05
      );
      if (start < 0) continue;
      const end = street.findIndex((p, i) => i > start && distance(p, center) >= STREET_REACH);
      if (end < 0) return angleTo(center, street.at(-1)!);
      const [near, far] = [distance(street[end - 1], center), distance(street[end], center)];
      return angleTo(
        center,
        between(street[end - 1], street[end], Math.max(0, (STREET_REACH - near) / (far - near)))
      );
    }
  }
  return angle;
}

function findArm({ arms }: Junction, start: Vec2, second: Vec2): JunctionArm | undefined {
  const angle = Math.atan2(second.z - start.z, second.x - start.x);
  const turn = (arm: JunctionArm) => angleBetween(arm.angle, angle);
  return arms
    .filter((arm) => turn(arm) < MATCHING_ARM_ANGLE)
    .sort((a, b) => turn(a) - turn(b))[0];
}
