import type { BridgeShape } from './bridgeShape';
import {
  between,
  direction,
  distance,
  move,
  reverse,
  type Vec2,
} from './geom2d';
import { createRoad, type Road } from './roadNetwork';

/** The end of a ramp. */
interface RampEnd {
  at: Vec2;
  /** Away from the bridge. */
  outward: Vec2;
}

/** A street that starts this close to the end of a ramp leads to it. */
const MAX_GAP = 1.6;
/** How long the bend towards the ramp is, at least. */
const BEND_LENGTH = 5;
const BEND_STEPS = 6;

/**
 * Bends brick streets towards the bridges that they lead to, so that the bricks meet the ramp in one
 * straight line at whatever angle the bridge is. Leaves out streets that only run below a bridge.
 */
export function leadStreetsToBridges(
  roads: readonly Road[],
  bridges: readonly BridgeShape[]
): Road[] {
  const ends = bridges.flatMap((bridge): RampEnd[] => [
    { at: bridge.at(-bridge.rampLength), outward: reverse(bridge.forward) },
    { at: bridge.at(bridge.length + bridge.rampLength), outward: bridge.forward },
  ]);
  return roads.flatMap((road) => {
    if (road.kind !== 'BrickStreet') return [road];
    const { points } = road;
    const middle = between(points[0], points.at(-1)!);
    const isBelowBridge = bridges.some((bridge) =>
      bridge.isInRectangle(middle, { margin: 0, widthShare: 0.5, withRamps: true })
    );
    if (points.length === 2 && isBelowBridge) return [];
    const bent = bendStart([...bendStart(points, ends)].reverse(), ends);
    return [
      createRoad(
        { kind: road.kind, width: road.halfWidth * 2, crosswalks: [...road.crosswalks] },
        [...bent].reverse()
      ),
    ];
  });
}

function bendStart(points: readonly Vec2[], ends: readonly RampEnd[]): readonly Vec2[] {
  const ramp = ends.find(({ at }) => distance(at, points[0]) < MAX_GAP);
  if (!ramp) return points;
  let last = 1;
  while (last < points.length - 2 && distance(points[last], ramp.at) < BEND_LENGTH) last++;
  const end = points[last];
  const onward =
    last + 1 < points.length
      ? direction(end, points[last + 1])
      : direction(points[last - 1], end);
  const reach = distance(ramp.at, end) * 0.4;
  const [c1, c2] = [move(ramp.at, ramp.outward, reach), move(end, onward, -reach)];
  const bend = Array.from({ length: BEND_STEPS + 1 }, (_, i) =>
    cubicBezier(ramp.at, c1, c2, end, i / BEND_STEPS)
  );
  return [...bend, ...points.slice(last + 1)];
}

function cubicBezier(a: Vec2, b: Vec2, c: Vec2, d: Vec2, t: number): Vec2 {
  const bc = between(b, c, t);
  return between(
    between(between(a, b, t), bc, t),
    between(bc, between(c, d, t), t),
    t
  );
}
