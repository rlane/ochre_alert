import type { MapFeatures } from '../bridge/mapFeatures';

export type DecorKind = 'tree' | 'rock' | 'drift' | 'snowman';

export interface DecorItem {
  kind: DecorKind;
  x: number;
  z: number;
  /** Rotation about the vertical axis. */
  angle: number;
  scale: number;
}

/** Of an item of scale 1, for the space that it needs. */
const RADIUS: Record<DecorKind, number> = { tree: 1.1, rock: 1.1, drift: 1.1, snowman: 0.6 };

/** Distance between places along a street that may get something. */
const STREET_STEP = 2.3;
const YARD_STEP = 4;
/** How far from the streets the yards reach. */
const YARD_REACH = 13;

/**
 * Trees, rocks, snowdrifts and snowmen along the brick streets of a village and in its yards. They
 * are only there to look at: the simulation doesn't know them. The same map always gets the same ones.
 *
 * `isFree`: whether open ground without roads is all around a point, up to a distance.
 */
export function placeVillageDecor(
  features: MapFeatures,
  isFree: (x: number, z: number, radius: number) => boolean
): DecorItem[] {
  const streets = features.roads.filter((road) => road.kind === 'BrickStreet');
  const items: DecorItem[] = [];
  const add = (kind: DecorKind, x: number, z: number, angle: number, scale: number): boolean => {
    const radius = RADIUS[kind] * scale;
    if (!isFree(x, z, radius * 0.75)) return false;
    const isTaken = items.some(
      (o) => Math.hypot(o.x - x, o.z - z) < radius + RADIUS[o.kind] * o.scale
    );
    if (!isTaken) items.push({ kind, x, z, angle, scale });
    return !isTaken;
  };

  // Each square has a snowman that looks at it, if there is room between the streets
  for (const { x, z, radius } of features.round_squares ?? []) {
    const first = random(x, z, 1) * Math.PI * 2;
    for (let i = 0; i < 12; i++) {
      const angle = first + (i / 12) * Math.PI * 2;
      const from = radius + 1.5;
      const [px, pz] = [x + Math.cos(angle) * from, z + Math.sin(angle) * from];
      if (add('snowman', px, pz, Math.PI - angle, 0.95)) break;
    }
  }

  for (const { points, width } of streets) {
    let next = STREET_STEP / 2;
    let along = 0;
    for (let i = 0; i + 1 < points.length; i++) {
      const [[ax, az], [bx, bz]] = [points[i], points[i + 1]];
      const length = Math.hypot(bx - ax, bz - az);
      const [ux, uz] = [(bx - ax) / length, (bz - az) / length];
      for (; next < along + length; next += STREET_STEP) {
        const [cx, cz] = [ax + ux * (next - along), az + uz * (next - along)];
        for (const side of [1, -1]) {
          const pick = random(cx, cz, 10 + side);
          const vary = random(cx, cz, 20 + side);
          const at = (fromCurb: number): [number, number] => {
            const out = side * (width / 2 + 0.35 + fromCurb);
            return [cx - uz * out, cz + ux * out];
          };
          const streetAngle = -Math.atan2(uz, ux);
          if (pick < 0.34) add('drift', ...at(0.75), streetAngle + (vary - 0.5) * 0.5, 0.75 + vary * 0.45);
          else if (pick < 0.46) add('tree', ...at(1.4 + vary * 2), vary * 6.28, 0.55 + vary * 0.25);
          else if (pick < 0.54) add('rock', ...at(1 + vary * 2), vary * 6.28, 0.35 + vary * 0.25);
          else if (pick < 0.565) add('snowman', ...at(1.1), streetAngle + (side * Math.PI) / 2, 0.8 + vary * 0.2);
        }
      }
      along += length;
    }
  }

  const isNearStreet = (x: number, z: number) =>
    streets.some(({ points }) =>
      points.some(([px, pz], i) => {
        if (i === 0) return false;
        const [ax, az] = points[i - 1];
        const [dx, dz] = [px - ax, pz - az];
        const t = ((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz || 1);
        const c = Math.max(0, Math.min(1, t));
        return Math.hypot(x - ax - dx * c, z - az - dz * c) < YARD_REACH;
      })
    );
  const xs = streets.flatMap(({ points }) => points.map(([x]) => x));
  const zs = streets.flatMap(({ points }) => points.map(([, z]) => z));
  const cells = (values: number[]) => {
    const from = Math.floor((Math.min(...values) - YARD_REACH) / YARD_STEP);
    const to = Math.ceil((Math.max(...values) + YARD_REACH) / YARD_STEP);
    return Array.from({ length: Math.max(0, to - from) }, (_, i) => (from + i) * YARD_STEP);
  };
  if (streets.length === 0) return items;
  for (const cz of cells(zs)) {
    for (const cx of cells(xs)) {
      const pick = random(cx, cz, 31);
      if (pick > 0.36) continue;
      const x = cx + random(cx, cz, 32) * YARD_STEP;
      const z = cz + random(cx, cz, 33) * YARD_STEP;
      if (!isNearStreet(x, z)) continue;
      const vary = random(cx, cz, 34);
      if (pick < 0.15) add('drift', x, z, vary * 6.28, 0.9 + vary * 0.6);
      else if (pick < 0.27) add('tree', x, z, vary * 6.28, 0.6 + vary * 0.3);
      else if (pick < 0.35) add('rock', x, z, vary * 6.28, 0.4 + vary * 0.3);
      else add('snowman', x, z, vary * 6.28, 0.85 + vary * 0.15);
    }
  }
  return items;
}

/** In [0, 1), and the same for the same place. */
function random(x: number, z: number, salt: number): number {
  let h =
    Math.imul(Math.round(x * 8), 374761393) +
    Math.imul(Math.round(z * 8), 668265263) +
    Math.imul(salt, 1442695041);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}
