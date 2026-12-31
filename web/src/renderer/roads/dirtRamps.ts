import type { BridgeSection, BridgeShape } from './bridgeShape';
import { dot, leftOf, lerp, move, reverse, type Vec2 } from './geom2d';
import type { MeshBuilder, Vertex } from './meshBuilder';

/** A track is drawn on past the end of a ramp for this long before it is cut there. */
export const TRACK_OVERRUN = 3;
/** Over this length, a track climbs from the ground to the end of a ramp. */
const CLIMB = 1.2;
/** Longer than a piece of a track. */
const PIECE_LENGTH = 2.8;

/** Over this length before a ramp, a track widens to the whole width of the ramp. */
const FLARE = 6;

/** The low end of a bridge ramp. */
export interface RampToe {
  readonly center: Vec2;
  /** Away from the bridge. */
  readonly outward: Vec2;
  readonly y: number;
  /** Of the ramp with its curbs. */
  readonly halfWidth: number;
  /** Tracks belong to this ramp up to this far to its left and right. */
  readonly reach: number;
}

export function rampToesOf(bridge: BridgeShape): RampToe[] {
  const reach = bridge.halfWidth + 4;
  const [start, , , end] = bridge.sections;
  const width = (section: BridgeSection) =>
    section.halfWidth + (section.roadKind ? section.curbWidth : 0);
  return [
    { center: bridge.at(start.along), outward: reverse(bridge.forward), y: start.y, halfWidth: width(start), reach },
    { center: bridge.at(end.along), outward: bridge.forward, y: end.y, halfWidth: width(end), reach },
  ];
}

/** How far a track reaches to its left and right at `center`, where `left` is to its left. */
export function trackWidthsAt(
  center: Vec2,
  left: Vec2,
  halfWidth: number,
  toes: readonly RampToe[]
): { left: number; right: number } {
  const widths = { left: halfWidth, right: halfWidth };
  for (const toe of toes) {
    const outside = distanceOutside(toe, center);
    const across = leftOf(toe.outward);
    const aside = dot({ x: center.x - toe.center.x, z: center.z - toe.center.z }, across);
    if (outside < -TRACK_OVERRUN - 1 || outside > FLARE) continue;
    if (Math.abs(aside) > toe.halfWidth + 1.5) continue;
    const t = Math.max(0, outside) / FLARE;
    const share = 1 - t * t * (3 - 2 * t);
    for (const side of [1, -1]) {
      const corner = move(toe.center, across, side * toe.halfWidth);
      const reach = dot({ x: corner.x - center.x, z: corner.z - center.z }, left);
      if (reach > 0) widths.left = Math.max(widths.left, lerp(halfWidth, reach, share));
      else widths.right = Math.max(widths.right, lerp(halfWidth, -reach, share));
    }
  }
  return widths;
}

/**
 * Adds a piece of a track, cut off where a ramp begins and raised to meet it. The two must not
 * overlap: the polygon offset of dirt is stronger and grows with the zoom distance, so that a track
 * under a ramp would show through it.
 */
export function addDirtUpToRamp(
  dirt: MeshBuilder,
  corners: readonly [Vertex, Vertex, Vertex, Vertex],
  toes: readonly RampToe[]
): void {
  const toe = toes.find((each) => isNear(each, corners));
  if (!toe) {
    dirt.quad(...corners);
    return;
  }
  const outside = (v: Vertex) => distanceOutside(toe, v);
  const kept = corners.flatMap((v, i) => {
    const next = corners[(i + 1) % corners.length];
    const [d, dNext] = [outside(v), outside(next)];
    const crossing = d >= 0 !== dNext >= 0 ? [mix(v, next, d / (d - dNext))] : [];
    return d >= 0 ? [v, ...crossing] : crossing;
  });
  const raised = kept.map((v) => {
    const t = Math.min(1, Math.max(0, outside(v)) / CLIMB);
    return { ...v, y: lerp(toe.y, v.y, t * t * (3 - 2 * t)) };
  });
  for (let i = 1; i + 1 < raised.length; i++) dirt.triangle(raised[0], raised[i], raised[i + 1]);
}

const distanceOutside = ({ center, outward }: RampToe, p: Vec2): number =>
  dot({ x: p.x - center.x, z: p.z - center.z }, outward);

function isNear(toe: RampToe, corners: readonly Vertex[]): boolean {
  const mean = (key: 'x' | 'z') => corners.reduce((sum, v) => sum + v[key], 0) / corners.length;
  const middle = { x: mean('x'), z: mean('z') };
  const outside = distanceOutside(toe, middle);
  const aside = dot(
    { x: middle.x - toe.center.x, z: middle.z - toe.center.z },
    leftOf(toe.outward)
  );
  return (
    outside > -TRACK_OVERRUN - 1 &&
    outside < CLIMB + PIECE_LENGTH &&
    Math.abs(aside) <= toe.halfWidth + 1.5
  );
}

const mix = (a: Vertex, b: Vertex, t: number): Vertex => ({
  x: lerp(a.x, b.x, t),
  y: lerp(a.y, b.y, t),
  z: lerp(a.z, b.z, t),
  u: lerp(a.u, b.u, t),
  v: lerp(a.v, b.v, t),
  alpha: lerp(a.alpha, b.alpha, t),
});
