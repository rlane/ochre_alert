import type { RiverSpline } from '../../bridge/mapFeatures';
import {
  between,
  catmullRom,
  direction,
  distance,
  leftOf,
  lerp,
  move,
  reverse,
  type Vec2,
} from './geom2d';
import type { RoadLayout } from './layout';
import { vertex, type Facing, type Rgb } from './meshBuilder';
import type { RoadBuilders } from './roadBuilders';
import { WALL_BOTTOM, WATER_LEVEL } from './roadProfile';
import { addStrip, addWall } from './strips';

const POINTS_PER_SEGMENT = 5;
const WALL_WIDTH = 0.88;
const TEXTURE_SCALE = 0.25;
const TOP_COLOR: Rgb = [0.66, 0.64, 0.6];
const LAND_SIDE_COLOR: Rgb = [0.48, 0.46, 0.43];
const WATER_SIDE_COLOR: Rgb = [1, 1, 1];
const END_COLOR: Rgb = [0.88, 0.88, 0.88];

interface RiverPoint {
  center: Vec2;
  halfWidth: number;
  /** Whether the banks are walls from here to the next point. */
  hasWalls: boolean;
}

/** A cut across the wall. */
interface WallCut {
  /** At the water. */
  inner: Vec2;
  /** On land. */
  outer: Vec2;
  y: number;
  /** Of the texture. */
  u: number;
}

/** Walls on both sides of the river, where it flows through a town. */
export function addSeawalls(layout: RoadLayout, river: RiverSpline, builders: RoadBuilders): void {
  if (river.points.length < 2) return;
  const points = smooth(river);
  const left = points.map((_, i) =>
    leftOf(
      direction(points[Math.max(0, i - 1)].center, points[Math.min(points.length - 1, i + 1)].center)
    )
  );
  for (const side of [1, -1]) {
    const towardsLand = left.map((v) => (side > 0 ? v : reverse(v)));
    addBank(layout, points, towardsLand, builders);
  }
}

function smooth({ points }: RiverSpline): RiverPoint[] {
  const isWall = (i: number) => points[i].bank_style === 'UrbanSeawall';
  const last = points.length - 1;
  const result: RiverPoint[] = [];
  for (let i = 0; i < last; i++) {
    const [p0, p1, p2, p3] = [Math.max(0, i - 1), i, i + 1, Math.min(last, i + 2)].map(
      (at) => points[at]
    );
    for (let s = 0; s < POINTS_PER_SEGMENT; s++) {
      const t = s / POINTS_PER_SEGMENT;
      result.push({
        center: {
          x: catmullRom(p0.x, p1.x, p2.x, p3.x, t),
          z: catmullRom(p0.z, p1.z, p2.z, p3.z, t),
        },
        halfWidth: lerp(p1.half_width, p2.half_width, t),
        hasWalls: isWall(i) && isWall(i + 1),
      });
    }
  }
  const { x, z, half_width: halfWidth } = points[last];
  result.push({ center: { x, z }, halfWidth, hasWalls: false });
  return result;
}

function addBank(
  { ground, bridges }: RoadLayout,
  points: readonly RiverPoint[],
  towardsLand: readonly Vec2[],
  { masonry, curbs }: RoadBuilders
): void {
  const bankAt = (i: number, inland: number) =>
    move(points[i].center, towardsLand[i], points[i].halfWidth + inland);
  const cut = (i: number, along: number): WallCut => ({
    inner: bankAt(i, 0),
    outer: bankAt(i, WALL_WIDTH),
    y: Math.max(WATER_LEVEL + 0.86, ground.terrainHeight(bankAt(i, 1.5)) + 0.14),
    u: along * TEXTURE_SCALE,
  });
  const addMasonry = (a: Vec2, b: Vec2, from: WallCut, to: WallCut, color: Rgb, facing: Facing) =>
    masonry.quad(
      vertex(a, WALL_BOTTOM, from.u, 0),
      vertex(b, WALL_BOTTOM, to.u, 0),
      vertex(b, to.y, to.u, 1),
      vertex(a, from.y, from.u, 1),
      color,
      facing
    );
  /** Closes the wall at either end. */
  const addEnd = (at: WallCut, facing: Vec2) =>
    addMasonry(at.inner, at.outer, { ...at, u: 0 }, { ...at, u: 0.35 }, END_COLOR, facing);

  let along = 0;
  /** Where the wall ends so far, if there is one, and its direction there. */
  let end: { cut: WallCut; forward: Vec2 } | null = null;
  for (let i = 0; i + 1 < points.length; i++) {
    const [a, b] = [points[i], points[i + 1]];
    const length = distance(a.center, b.center);
    const middle = between(bankAt(i, 0), bankAt(i + 1, 0));
    const hasWall =
      a.hasWalls &&
      !bridges.some((bridge) =>
        bridge.isInRectangle(middle, { margin: 1.1, widthShare: 0.52, withRamps: false })
      );
    if (hasWall) {
      const from = cut(i, along);
      const to = cut(i + 1, along + length);
      const forward = direction(a.center, b.center);
      const landward = between(towardsLand[i], towardsLand[i + 1]);
      if (!end) addEnd(from, reverse(forward));
      addMasonry(from.inner, to.inner, from, to, WATER_SIDE_COLOR, reverse(landward));
      addStrip(curbs, from, to, TOP_COLOR);
      const landSide = ({ outer, y }: WallCut) => ({ at: outer, bottom: y - 0.35, top: y });
      addWall(curbs, landSide(from), landSide(to), LAND_SIDE_COLOR, landward);
      end = { cut: to, forward };
    } else if (end) {
      addEnd(end.cut, end.forward);
      end = null;
    }
    along += length;
  }
  if (end) addEnd(end.cut, end.forward);
}
