import type { CrosswalkMarker } from '../../bridge/mapFeatures';
import type { BridgeShape } from './bridgeShape';
import { addDirtUpToRamp, rampToesOf, TRACK_OVERRUN, trackWidthsAt, type RampToe } from './dirtRamps';
import {
  between,
  direction,
  directionOfAngle,
  distance,
  distanceToSegment,
  dot,
  leftOf,
  lerp,
  locate,
  move,
  normalize,
  reverse,
  type Vec2,
} from './geom2d';
import type { RoadGround } from './ground';
import type { PavedEnd, RoadLayout, TrackEnd } from './layout';
import { vertex, type MeshBuilder, type Rgb } from './meshBuilder';
import { surfaceTint, type RoadBuilders } from './roadBuilders';
import { isDirt, type Road } from './roadNetwork';
import {
  ASPHALT_LIFT,
  ASPHALT_TEXTURE_SCALE,
  BRICK_TEXTURE_SCALE,
  CENTER_LINE_HALF_WIDTH,
  CENTER_LINES,
  DIRT_LIFT,
  EDGE_LINE_HALF_WIDTH,
  EDGE_LINE_INSET,
  EDGE_LINE_PAINT,
  MARKING_LIFT,
  curbColors,
} from './roadProfile';
import { addRoadCurb, addStrip } from './strips';

/** Roads follow the ground in steps of this length. */
const STEP = 0.65;

const DASH_PAINT: Rgb = [0.88, 0.89, 0.9];
const DASH_HALF_WIDTH = 0.065;
const DASH_LENGTH = 1.45;
const DASH_PERIOD = 2.8;

const CROSSWALK_PAINT: Rgb = [0.9, 0.9, 0.88];
/** Half the length along the road without a center line, around a crosswalk. */
const CROSSWALK_CLEARANCE = 1.85;

const DIRT_ALPHA = 0.94;
const DIRT_EDGE_LIFT = 0.025;
/** How far a track runs on under the end of a paved road, so that no gap shows between them. */
const DIRT_UNDER_PAVING = 0.35;

/** How high the center line is above the ground at least. */
const CENTER_CLEARANCE = 0.1;

/** Of the ground under the road. */
type BaseHeight = (p: Vec2) => number;

/** A cut across a road. */
class RoadCut {
  public readonly leftY: number;
  public readonly rightY: number;
  /** Of the center line. The road is flat from side to side, unless the ground bulges, as on a hill's ramp. */
  public readonly centerY: number;

  constructor(
    public readonly center: Vec2,
    public readonly left: Vec2,
    /** How much wider the road is here than at a right angle to it, in a bend. */
    private readonly stretch: number,
    /** Of the texture along the road. */
    public readonly v: number,
    halfWidth: number,
    base: BaseHeight,
    lift: number
  ) {
    this.leftY = base(this.at(halfWidth)) + lift;
    this.rightY = base(this.at(-halfWidth)) + lift;
    const flat = lerp(this.leftY, this.rightY, 0.5);
    this.centerY = Math.max(flat, base(center) + CENTER_CLEARANCE);
  }

  /** `offset` is not stretched in a bend. */
  public at(left: number, offset = 0): Vec2 {
    return move(this.center, this.left, left * this.stretch + offset);
  }
}

export function addRoad(layout: RoadLayout, road: Road, builders: RoadBuilders): void {
  const points = subdivide(road, layout.bridges);
  if (points.length < 2) return;
  const base = baseOf(layout, road);
  const cuts = cutAt(points, road, base);
  const bridgeShare = isDirt(road)
    ? { margin: layout.isVillage ? -TRACK_OVERRUN : 0, widthShare: 0.58, withRamps: true }
    : { margin: -0.02, widthShare: 0.62, withRamps: true };

  // Elsewhere, tracks end square before the ramp.
  const toes = layout.isVillage && isDirt(road) ? layout.bridges.flatMap(rampToesOf) : [];

  let along = 0;
  for (let i = 0; i + 1 < cuts.length; i++) {
    const [from, to] = [cuts[i], cuts[i + 1]];
    const length = distance(from.center, to.center);
    const middle = between(from.center, to.center);
    if (!layout.bridges.some((bridge) => bridge.isInRectangle(middle, bridgeShare))) {
      if (isDirt(road)) addDirt(layout, road, from, to, base, toes, builders.dirt);
      else addPavement(layout, road, points, i, from, to, along + length / 2, builders);
    }
    along += length;
  }

  if (isDirt(road)) {
    addApron(layout, road, points[1], points[0], builders.dirt);
    addApron(layout, road, points.at(-2)!, points.at(-1)!, builders.dirt);
  }
  for (const crosswalk of road.crosswalks) {
    addCrosswalk(crosswalk, layout.ground, builders.markings);
  }
}

/** Adds points so that the road follows the ground, and so that it ends where a ramp starts. */
function subdivide(road: Road, bridges: readonly BridgeShape[]): Vec2[] {
  const { points } = road;
  const result = [points[0]];
  const add = (p: Vec2) => {
    if (distance(result.at(-1)!, p) >= 0.025) result.push(p);
  };
  for (let i = 0; i + 1 < points.length; i++) {
    const [a, b] = [points[i], points[i + 1]];
    const length = distance(a, b);
    // No points close to a bend, where the curbs on the inside would overlap.
    const clearance = isDirt(road)
      ? 0
      : Math.min(length * 0.45, road.halfWidth + road.curbWidth + 0.85);
    const min = i > 0 ? clearance : 0;
    const max = length - (i + 2 < points.length ? clearance : 0);

    const steps = Math.max(1, Math.ceil(length / STEP));
    const stops: number[] = [];
    for (let s = 1; s < steps; s++) {
      const stop = (s / steps) * length;
      if (stop >= min && stop <= max) stops.push(stop);
    }
    if (!isDirt(road)) stops.push(...bridges.flatMap((bridge) => findRampEnds(a, b, bridge)));
    stops.sort((p, q) => p - q);
    for (const stop of stops) add(between(a, b, stop / length));
    add(b);
  }
  return result;
}

/** How far from `a`, on the way to `b`, the ramps of `bridge` end. */
function findRampEnds(a: Vec2, b: Vec2, bridge: BridgeShape): number[] {
  const length = distance(a, b);
  const start = bridge.locate(a).along;
  const advance = bridge.locate(b).along - start;
  if (Math.abs(advance) < 1e-4) return [];
  return [-bridge.rampLength, bridge.length + bridge.rampLength]
    .map((end) => (end - start) / advance)
    .filter((t) => t > 0.001 && t < 0.999)
    .filter((t) => Math.abs(bridge.locate(between(a, b, t)).left) <= bridge.halfWidth * 1.7)
    .map((t) => t * length);
}

/** The ground under a ramp is as high as the ramp, and a track is cut only after it got there. */
function baseOf({ ground, bridges, isVillage }: RoadLayout, road: Road): BaseHeight {
  if (!isVillage || !isDirt(road)) return (p) => ground.roadBase(p);
  return (p) => ground.roadBase(bridges.reduce((q, bridge) => bridge.moveOffRamp(q), p));
}

function cutAt(points: readonly Vec2[], road: Road, base: BaseHeight): RoadCut[] {
  const lift = isDirt(road) ? DIRT_LIFT : ASPHALT_LIFT;
  let along = 0;
  return points.map((p, i) => {
    if (i > 0) along += distance(points[i - 1], p);
    const before = direction(points[Math.max(1, i) - 1], points[Math.max(1, i)]);
    const last = points.length - 1;
    const after = direction(points[Math.min(last - 1, i)], points[Math.min(last - 1, i) + 1]);

    // In a bend, halfway between both directions, and longer to reach both edges.
    const sum = { x: before.x + after.x, z: before.z + after.z };
    const isUTurn = Math.hypot(sum.x, sum.z) < 0.05;
    const forward = isUTurn ? before : normalize(sum);
    const stretch = isUTurn ? 1 : Math.min(1.85, 1 / Math.max(0.45, dot(forward, before)));
    const v = along * (road.kind === 'BrickStreet' ? BRICK_TEXTURE_SCALE : ASPHALT_TEXTURE_SCALE);
    return new RoadCut(p, leftOf(forward), stretch, v, road.halfWidth, base, lift);
  });
}

function addPavement(
  layout: RoadLayout,
  road: Road,
  points: readonly Vec2[],
  segment: number,
  from: RoadCut,
  to: RoadCut,
  along: number,
  { asphalt, bricks, curbs, markings, paving }: RoadBuilders
): void {
  const { network } = layout;
  const { halfWidth } = road;
  const isBrick = road.kind === 'BrickStreet';
  const surface = isBrick ? bricks : asphalt;
  // Asphalt has one texture from side to side. Bricks keep their size.
  const u = (side: 1 | 0 | -1) =>
    isBrick ? side * halfWidth * BRICK_TEXTURE_SCALE : (1 - side) / 2;
  // For snow, alpha tells how far from the sides a place on brick is. On asphalt, it shows wheel tracks.
  const corner = (cut: RoadCut, side: 1 | -1) =>
    vertex(cut.at(side * halfWidth), side > 0 ? cut.leftY : cut.rightY, u(side), cut.v, isBrick ? 0 : 1);
  const center = (cut: RoadCut) => vertex(cut.center, cut.centerY, u(0), cut.v);
  const tint = surfaceTint(road.kind, paving);
  surface.quad(corner(from, 1), center(from), center(to), corner(to, 1), tint);
  surface.quad(center(from), corner(from, -1), corner(to, -1), center(to), tint);

  // Curbs and lines stop where other roads join.
  const middle = between(from.center, to.center);
  if (network.isOnPavedRoad(middle, 0.14, road)) return;

  const isOnSameRoad = (p: Vec2, limit: number) =>
    points.some(
      (a, i) =>
        i + 1 < points.length &&
        Math.abs(i - segment) > 1 &&
        distanceToSegment(p, a, points[i + 1]) <= limit
    );
  const isFree = (p: Vec2, pad: number, share: number) =>
    !network.isOnPavedRoad(p, pad, road) &&
    !isOnSameRoad(p, halfWidth * share) &&
    !network.isOnDirtTrack(p);

  const forward = { x: to.center.x - from.center.x, z: to.center.z - from.center.z };
  for (const side of [1, -1] as const) {
    const y = (cut: RoadCut) => (side > 0 ? cut.leftY : cut.rightY);
    const curb = (cut: RoadCut) => ({
      inner: cut.at(side * halfWidth),
      outer: cut.at(side * (halfWidth + road.curbWidth)),
      y: y(cut),
    });
    const [start, end] = [curb(from), curb(to)];
    // On the inside of a tight bend, the curb would run backwards.
    const isForward =
      dot({ x: end.outer.x - start.outer.x, z: end.outer.z - start.outer.z }, forward) > 0.001;
    const curbMiddle = between(start.outer, end.outer);
    if (!isForward || !isFree(curbMiddle, 0.24, 0.96)) continue;
    if (layout.isOnRoundSquare(curbMiddle, 0.1)) continue;
    const outward = side > 0 ? from.left : reverse(from.left);
    addRoadCurb(curbs, start, end, outward, curbColors(road.kind));

    if (road.kind !== 'Highway') continue;
    const line = side * (halfWidth - EDGE_LINE_INSET);
    const ends = [from.at(line), to.at(line)];
    if (ends.some((p) => network.isOnPavedRoad(p, 0.18, road))) continue;
    if (!isFree(between(ends[0], ends[1]), 0.25, 0.92)) continue;
    addLine(markings, from, to, line, EDGE_LINE_HALF_WIDTH, EDGE_LINE_PAINT, y);
  }

  if (isBrick) return;
  if (isAtCrosswalk(middle, road.crosswalks)) return;
  if (road.kind === 'Highway') {
    for (const line of CENTER_LINES) {
      addLine(markings, from, to, line, CENTER_LINE_HALF_WIDTH, paving.centreLine);
    }
  } else if (along % DASH_PERIOD < DASH_LENGTH) {
    addLine(markings, from, to, 0, DASH_HALF_WIDTH, DASH_PAINT);
  }
}

/** `left`: from the middle of the road. */
function addLine(
  markings: MeshBuilder,
  from: RoadCut,
  to: RoadCut,
  left: number,
  halfWidth: number,
  paint: Rgb,
  y = (cut: RoadCut) => cut.centerY
): void {
  const edge = (cut: RoadCut) => ({
    outer: cut.at(left, halfWidth),
    inner: cut.at(left, -halfWidth),
    y: y(cut) + MARKING_LIFT,
  });
  addStrip(markings, edge(from), edge(to), paint);
}

function isAtCrosswalk(p: Vec2, crosswalks: readonly CrosswalkMarker[]): boolean {
  return crosswalks.some((crosswalk) => {
    const { along, left } = locate(p, crosswalk, directionOfAngle(crosswalk.angle_rad));
    return Math.abs(along) <= CROSSWALK_CLEARANCE && Math.abs(left) <= crosswalk.width * 0.68;
  });
}

/** Stripes from side to side of the road. */
function addCrosswalk(
  crosswalk: CrosswalkMarker,
  ground: RoadGround,
  markings: MeshBuilder
): void {
  const halfLength = 0.39;
  const halfWidth = Math.max(1.2, crosswalk.width * 0.44);
  const count = Math.max(4, Math.floor((halfWidth * 2) / 0.56));
  const spacing = (halfWidth * 2) / count;
  const forward = directionOfAngle(crosswalk.angle_rad);
  const y = ground.roadBase(crosswalk) + 0.165;
  for (let i = 0; i < count; i++) {
    const middle = move(crosswalk, leftOf(forward), -halfWidth + (i + 0.5) * spacing);
    const edge = (along: number) => ({
      outer: move(move(middle, forward, along), leftOf(forward), spacing * 0.27),
      inner: move(move(middle, forward, along), leftOf(forward), -spacing * 0.27),
      y,
    });
    addStrip(markings, edge(-halfLength), edge(halfLength), CROSSWALK_PAINT);
  }
}

/** The track fades out at its sides, and where it runs into a paved road. */
function addDirt(
  { network }: RoadLayout,
  { halfWidth }: Road,
  from: RoadCut,
  to: RoadCut,
  base: BaseHeight,
  toes: readonly RampToe[],
  dirt: MeshBuilder
): void {
  const isOnRoad = (cut: RoadCut) => network.isAlongPavedRoad(cut.center, -0.45, DIRT_UNDER_PAVING);
  if (isOnRoad(from) && isOnRoad(to)) return;

  // From left to right: the edge, both sides of the track, and the other edge.
  const strip = (cut: RoadCut) => {
    const isAtRoad = network.isAlongPavedRoad(cut.center, 0.45, DIRT_UNDER_PAVING);
    const alpha = isOnRoad(cut) ? 0 : isAtRoad ? 0.62 : DIRT_ALPHA;
    const lift = isAtRoad ? 0.08 : 0;
    const fade = isAtRoad ? 0.95 : 0.55;
    const widths = trackWidthsAt(cut.center, cut.left, halfWidth, toes);
    const sideVertex = (left: number, u: number) => {
      const p = cut.at(left);
      return vertex(p, base(p) + DIRT_LIFT + lift, u, cut.v, alpha);
    };
    const edgeVertex = (left: number, u: number) => {
      const p = cut.at(left);
      return vertex(p, base(p) + DIRT_EDGE_LIFT + lift, u, cut.v, 0);
    };
    return [
      edgeVertex(widths.left + fade, 0),
      sideVertex(widths.left, 0.2),
      sideVertex(-widths.right, 0.8),
      edgeVertex(-widths.right - fade, 1),
    ];
  };
  const start = strip(from);
  const end = strip(to);
  for (const i of [0, 1, 2]) {
    addDirtUpToRamp(dirt, [start[i], start[i + 1], end[i + 1], end[i]], toes);
  }
}

/** Rounds off a dead-end paved road with a semicircular surface cap, wrap-around curb, and highway edge line. */
export function addPavedEnd(
  layout: RoadLayout,
  end: PavedEnd,
  { asphalt, bricks, curbs, markings, paving }: RoadBuilders
): void {
  const { center, outward, halfWidth, curbWidth, kind } = end;
  const isBrick = kind === 'BrickStreet';
  const surface = isBrick ? bricks : asphalt;
  const textureScale = isBrick ? BRICK_TEXTURE_SCALE : ASPHALT_TEXTURE_SCALE;
  const left = leftOf(outward);
  const tint = surfaceTint(kind, paving);
  const segments = 16;
  const baseY = (p: Vec2) => layout.ground.roadBase(p) + ASPHALT_LIFT;
  const midV = vertex(center, baseY(center), 0.5, 0.5, isBrick ? 1 : 0);

  const dirAt = (i: number): Vec2 => {
    // Sweep from +left (+pi/2) through outward (0) to -left (-pi/2)
    const theta = (0.5 - i / segments) * Math.PI;
    const c = Math.cos(theta);
    const s = Math.sin(theta);
    return { x: outward.x * c + left.x * s, z: outward.z * c + left.z * s };
  };
  const arcDirs = Array.from({ length: segments + 1 }, (_, i) => dirAt(i));
  const innerPts = arcDirs.map((d) => move(center, d, halfWidth));
  const outerPts = arcDirs.map((d) => move(center, d, halfWidth + curbWidth));
  const colors = curbColors(kind);

  for (let i = 0; i < segments; i++) {
    const p0 = innerPts[i];
    const p1 = innerPts[i + 1];
    surface.triangle(
      midV,
      vertex(p0, baseY(p0), 0.5 + (p0.x - center.x) * textureScale, 0.5 + (p0.z - center.z) * textureScale, isBrick ? 0 : 0),
      vertex(p1, baseY(p1), 0.5 + (p1.x - center.x) * textureScale, 0.5 + (p1.z - center.z) * textureScale, isBrick ? 0 : 0),
      tint
    );
    const start = { inner: p0, outer: outerPts[i], y: baseY(p0) };
    const stop = { inner: p1, outer: outerPts[i + 1], y: baseY(p1) };
    const outMid = normalize({ x: arcDirs[i].x + arcDirs[i + 1].x, z: arcDirs[i].z + arcDirs[i + 1].z });
    addRoadCurb(curbs, start, stop, outMid, colors);
    if (kind === 'Highway') {
      const e0 = {
        inner: move(center, arcDirs[i], halfWidth - EDGE_LINE_INSET - EDGE_LINE_HALF_WIDTH),
        outer: move(center, arcDirs[i], halfWidth - EDGE_LINE_INSET + EDGE_LINE_HALF_WIDTH),
        y: baseY(p0) + MARKING_LIFT,
      };
      const e1 = {
        inner: move(center, arcDirs[i + 1], halfWidth - EDGE_LINE_INSET - EDGE_LINE_HALF_WIDTH),
        outer: move(center, arcDirs[i + 1], halfWidth - EDGE_LINE_INSET + EDGE_LINE_HALF_WIDTH),
        y: baseY(p1) + MARKING_LIFT,
      };
      addStrip(markings, e0, e1, EDGE_LINE_PAINT);
    }
  }
}

/** Rounds off a track that ends in the open, and fills the gaps where several meet. */
export function addTrackEnd(
  ground: RoadGround,
  { center, halfWidth }: TrackEnd,
  dirt: MeshBuilder
): void {
  const segments = 20;
  const corner = (i: number, radius: number, lift: number, alpha: number) => {
    const p = move(center, directionOfAngle((i / segments) * Math.PI * 2), radius);
    const u = 0.5 + ((p.x - center.x) / halfWidth) * 0.3;
    const v = (p.z - center.z) * ASPHALT_TEXTURE_SCALE;
    return vertex(p, ground.roadBase(p) + lift, u, v, alpha);
  };
  const middle = corner(0, 0, DIRT_LIFT, DIRT_ALPHA);
  const side = (i: number) => corner(i, halfWidth, DIRT_LIFT, DIRT_ALPHA);
  const edge = (i: number) => corner(i, halfWidth + 0.55, DIRT_EDGE_LIFT, 0);
  for (let i = 0; i < segments; i++) {
    dirt.triangle(middle, side(i), side(i + 1));
    dirt.quad(side(i), side(i + 1), edge(i + 1), edge(i));
  }
}

/** Spreads the end of a track over the edge of the paved road that it meets. */
function addApron(
  { network, ground }: RoadLayout,
  { halfWidth }: Road,
  before: Vec2,
  end: Vec2,
  dirt: MeshBuilder
): void {
  if (!network.isOnPavedRoad(end, 1.8) || network.isOnPavedRoad(end, -0.6)) return;
  const forward = direction(before, end);
  const left = leftOf(forward);
  const tip = move(end, forward, 1.65);
  const y = ground.roadBase(end) + 0.145;
  const tipY = ground.roadBase(tip) + 0.145;
  dirt.quad(
    vertex(move(end, left, halfWidth + 0.35), y, 0.1, 0, 0.82),
    vertex(move(end, left, -halfWidth - 0.35), y, 0.9, 0, 0.82),
    vertex(move(tip, left, -halfWidth - 1.15), tipY, 1, 0.4, 0),
    vertex(move(tip, left, halfWidth + 1.15), tipY, 0, 0.4, 0)
  );
}
