import {
  between,
  direction,
  distance,
  dot,
  leftOf,
  move,
  normalize,
  reverse,
  type Vec2,
} from './geom2d';
import { isOnJunction, type Junction, type JunctionCorner } from './junctions';
import type { RoadLayout } from './layout';
import { vertex } from './meshBuilder';
import { surfaceTint, type RoadBuilders } from './roadBuilders';
import {
  ASPHALT_LIFT,
  BRICK_TEXTURE_SCALE,
  CURB_HEIGHT,
  curbColors,
  EDGE_LINE_HALF_WIDTH,
  EDGE_LINE_INSET,
  EDGE_LINE_PAINT,
  MARKING_LIFT,
} from './roadProfile';
import { addRoadCurb, addStrip } from './strips';

const ASPHALT_SCALE = 0.2;

export function addJunction(layout: RoadLayout, junction: Junction, builders: RoadBuilders): void {
  const { center, outline, kind } = junction;
  const isBrick = kind === 'BrickStreet';
  const surface = isBrick ? builders.bricks : builders.asphalt;
  const textureScale = isBrick ? BRICK_TEXTURE_SCALE : ASPHALT_SCALE;
  const asphaltY = (p: Vec2) => layout.ground.roadBase(p) + ASPHALT_LIFT;
  const corner = (p: Vec2, alpha = 0.5) =>
    vertex(
      p,
      asphaltY(p),
      0.5 + (p.x - center.x) * textureScale,
      0.5 + (p.z - center.z) * textureScale,
      // Without wheel tracks: the texture repeats here, and so would they
      isBrick ? alpha : 0
    );
  const tint = surfaceTint(kind, builders.paving);
  outline.forEach((p, i) => {
    const next = outline[(i + 1) % outline.length];
    surface.triangle(corner(center, 1), corner(p), corner(next), tint);
  });
  for (const each of junction.corners) {
    addCorner(layout, each, junction, asphaltY, builders);
  }
}

/** The curb, and the line along it. */
function addCorner(
  { network, junctions }: RoadLayout,
  { points, hasEdgeLine }: JunctionCorner,
  junction: Junction,
  asphaltY: (p: Vec2) => number,
  { curbs, markings }: RoadBuilders
): void {
  const { curbWidth, kind } = junction;
  const outward = points.map((_, i) => outwardAt(points, i));
  const outerPts = points.map((p, i) => move(p, outward[i], curbWidth));

  // On acute inner corners (e.g. 33°–60°), the outer curb offset folds backwards past itself.
  // Collapse each contiguous backward run into a single miter tip instead of dropping curb quads.
  let runStart = -1;
  const collapseRun = (lo: number, hi: number) => {
    const prevA = Math.max(0, lo - 1);
    const nextB = Math.min(points.length - 1, hi + 2);
    const tip = intersectLines(
      outerPts[prevA],
      outerPts[lo],
      outerPts[nextB],
      outerPts[hi + 1]
    );
    const fallback = between(outerPts[lo], outerPts[hi + 1]);
    const apex = between(points[lo], points[hi + 1]);
    const chosen =
      tip && distance(tip, apex) <= curbWidth * 2.4
        ? tip
        : fallback;
    for (let k = lo; k <= hi + 1; k++) {
      outerPts[k] = chosen;
    }
  };
  for (let i = 0; i + 1 < points.length; i++) {
    const [a, b] = [points[i], points[i + 1]];
    const curbDir = { x: outerPts[i + 1].x - outerPts[i].x, z: outerPts[i + 1].z - outerPts[i].z };
    const backwards =
      distance(a, b) >= 0.02 && dot(curbDir, { x: b.x - a.x, z: b.z - a.z }) <= 0.0005;
    if (backwards) {
      if (runStart < 0) runStart = i;
    } else if (runStart >= 0) {
      collapseRun(runStart, i - 1);
      runStart = -1;
    }
  }
  if (runStart >= 0) collapseRun(runStart, points.length - 2);

  /** `from` and `to`: how far outside of the asphalt, negative on it. */
  const edge = (i: number, from: number, to: number, lift = 0) => ({
    inner: move(points[i], outward[i], from),
    outer: move(points[i], outward[i], to),
    y: asphaltY(points[i]) + lift,
  });
  const curbEdge = (i: number) => ({
    inner: points[i],
    outer: outerPts[i],
    y: asphaltY(points[i]),
  });
  const colors = curbColors(kind);
  for (let i = 0; i + 1 < points.length; i++) {
    const [a, b] = [points[i], points[i + 1]];
    if (distance(a, b) < 0.02) continue;
    const start = curbEdge(i);
    const end = curbEdge(i + 1);
    const middle = between(between(start.inner, start.outer), between(end.inner, end.outer));
    if (network.isOnDirtTrack(middle, 0.2)) continue;
    // Junctions that are close together overlap.
    if (junctions.some((other) => other !== junction && isOnJunction(other, middle, 0))) continue;

    if (distance(start.outer, end.outer) < 1e-4) {
      // Miter-collapsed acute corner segment: emit a watertight top triangle without a zero-width wall.
      curbs.triangle(
        vertex(start.outer, start.y + CURB_HEIGHT),
        vertex(start.inner, start.y + CURB_HEIGHT),
        vertex(end.inner, end.y + CURB_HEIGHT),
        colors.top
      );
    } else {
      addRoadCurb(curbs, start, end, between(outward[i], outward[i + 1]), colors);
    }
    if (hasEdgeLine) {
      const line = (at: number) =>
        edge(
          at,
          -EDGE_LINE_INSET - EDGE_LINE_HALF_WIDTH,
          -EDGE_LINE_INSET + EDGE_LINE_HALF_WIDTH,
          MARKING_LIFT
        );
      addStrip(markings, line(i), line(i + 1), EDGE_LINE_PAINT);
    }
  }
}

function intersectLines(a1: Vec2, a2: Vec2, b1: Vec2, b2: Vec2): Vec2 | null {
  const rx = a2.x - a1.x;
  const rz = a2.z - a1.z;
  const sx = b2.x - b1.x;
  const sz = b2.z - b1.z;
  const denom = rx * sz - rz * sx;
  if (Math.abs(denom) < 1e-5) return null;
  const t = ((b1.x - a1.x) * sz - (b1.z - a1.z) * sx) / denom;
  return { x: a1.x + rx * t, z: a1.z + rz * t };
}

/** The points go around the junction with the asphalt on their left. */
function outwardAt(points: readonly Vec2[], i: number): Vec2 {
  const none = { x: 0, z: 0 };
  const before = i > 0 ? direction(points[i - 1], points[i]) : none;
  const after = i + 1 < points.length ? direction(points[i], points[i + 1]) : none;
  return reverse(leftOf(normalize({ x: before.x + after.x, z: before.z + after.z })));
}
