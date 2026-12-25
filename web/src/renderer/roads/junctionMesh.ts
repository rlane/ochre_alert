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
  /** `from` and `to`: how far outside of the asphalt, negative on it. */
  const edge = (i: number, from: number, to: number, lift = 0) => ({
    inner: move(points[i], outward[i], from),
    outer: move(points[i], outward[i], to),
    y: asphaltY(points[i]) + lift,
  });
  for (let i = 0; i + 1 < points.length; i++) {
    const [a, b] = [points[i], points[i + 1]];
    if (distance(a, b) < 0.02) continue;
    const start = edge(i, 0, curbWidth);
    const end = edge(i + 1, 0, curbWidth);
    const middle = between(between(start.inner, start.outer), between(end.inner, end.outer));
    if (network.isOnDirtTrack(middle, 0.2)) continue;
    // Junctions that are close together overlap.
    if (junctions.some((other) => other !== junction && isOnJunction(other, middle, 0))) continue;

    // On the inside of a tight bend, the curb would run backwards.
    const curbDirection = { x: end.outer.x - start.outer.x, z: end.outer.z - start.outer.z };
    if (dot(curbDirection, { x: b.x - a.x, z: b.z - a.z }) > 0.0005) {
      addRoadCurb(curbs, start, end, between(outward[i], outward[i + 1]), curbColors(kind));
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

/** The points go around the junction with the asphalt on their left. */
function outwardAt(points: readonly Vec2[], i: number): Vec2 {
  const none = { x: 0, z: 0 };
  const before = i > 0 ? direction(points[i - 1], points[i]) : none;
  const after = i + 1 < points.length ? direction(points[i], points[i + 1]) : none;
  return reverse(leftOf(normalize({ x: before.x + after.x, z: before.z + after.z })));
}
