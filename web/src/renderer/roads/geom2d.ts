/** A point or a direction on the ground. */
export interface Vec2 {
  readonly x: number;
  readonly z: number;
}

const TAU = Math.PI * 2;

/** `from`, moved by `distance` in `direction`. */
export const move = (from: Vec2, direction: Vec2, distance: number): Vec2 => ({
  x: from.x + direction.x * distance,
  z: from.z + direction.z * distance,
});

export const lerp = (a: number, b: number, t: number): number => a + (b - a) * t;

export const between = (a: Vec2, b: Vec2, t = 0.5): Vec2 => ({
  x: lerp(a.x, b.x, t),
  z: lerp(a.z, b.z, t),
});

export const dot = (a: Vec2, b: Vec2): number => a.x * b.x + a.z * b.z;

export const reverse = (v: Vec2): Vec2 => ({ x: -v.x, z: -v.z });

export const distance = (a: Vec2, b: Vec2): number => Math.hypot(b.x - a.x, b.z - a.z);

/** Of length 1, or 0 if `v` is. */
export function normalize(v: Vec2): Vec2 {
  const length = Math.hypot(v.x, v.z) || 1;
  return { x: v.x / length, z: v.z / length };
}

export const direction = (from: Vec2, to: Vec2): Vec2 =>
  normalize({ x: to.x - from.x, z: to.z - from.z });

export const directionOfAngle = (angle: number): Vec2 => ({
  x: Math.cos(angle),
  z: Math.sin(angle),
});

/** A quarter turn from +x to +z. Everything here that has a left side means this one. */
export const leftOf = (v: Vec2): Vec2 => ({ x: -v.z, z: v.x });

/** `p` relative to `origin`: how far it is along `forward`, and how far to the left. */
export function locate(p: Vec2, origin: Vec2, forward: Vec2): { along: number; left: number } {
  const offset = { x: p.x - origin.x, z: p.z - origin.z };
  return { along: dot(offset, forward), left: dot(offset, leftOf(forward)) };
}

export function distanceToSegment(p: Vec2, a: Vec2, b: Vec2): number {
  const dx = b.x - a.x;
  const dz = b.z - a.z;
  const lengthSquared = dx * dx + dz * dz;
  if (lengthSquared < 1e-6) return distance(p, a);
  const t = ((p.x - a.x) * dx + (p.z - a.z) * dz) / lengthSquared;
  return distance(p, between(a, b, Math.max(0, Math.min(1, t))));
}

/** In [0, 2π). */
export function normalizeAngle(angle: number): number {
  const rest = angle % TAU;
  return rest < 0 ? rest + TAU : rest;
}

/** In [0, π]. */
export function angleBetween(a: number, b: number): number {
  const difference = Math.abs(normalizeAngle(a) - normalizeAngle(b));
  return Math.min(difference, TAU - difference);
}

/** The points between the ends of a quadratic Bézier curve, without the ends. */
export function bezierInterior(start: Vec2, control: Vec2, end: Vec2, segments: number): Vec2[] {
  const points: Vec2[] = [];
  for (let s = 1; s < segments; s++) {
    const t = s / segments;
    points.push(between(between(start, control, t), between(control, end, t), t));
  }
  return points;
}

/** Interpolates between `p1` and `p2`. */
export function catmullRom(p0: number, p1: number, p2: number, p3: number, t: number): number {
  return (
    0.5 *
    (2 * p1 +
      (p2 - p0) * t +
      (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t +
      (3 * p1 - p0 - 3 * p2 + p3) * t * t * t)
  );
}
