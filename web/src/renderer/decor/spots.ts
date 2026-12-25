// Finds the places that suit some decorations best: signs where roads fork, lanterns along a street.
import { TerrainKind } from '../../bridge/abi';
import type { CropField, RoadPolyline } from '../../bridge/mapFeatures';
import type { DecorMap, Footprint } from './placement';
import { random, type DecorDesign, type Spots } from './sketch';

export interface Place {
  x: number;
  z: number;
  /** Rotation about the vertical axis. */
  angle: number;
  scale: number;
}

/** Ways to use one spot, best first. All places of a way are used, or none. */
export type Spot = readonly (readonly Place[])[];

/** Where at least three roads leave a point. */
export interface Fork {
  x: number;
  z: number;
  /** Directions in which roads leave, ascending. */
  arms: number[];
  hasTrack: boolean;
}

/** How far along a road its direction at a fork is measured, and how long it must be to count. */
const ARM = 9;
const SHORTEST_ARM = 5;
/** Roads that leave in nearly the same direction are one. */
const SAME_DIRECTION = 0.3;
/** How far from the middle of a fork something may stand and still belong to it. */
export const FORK_REACH = 14;
const LANTERN_STEP = 5;
/** Free ground between a road or a field and what stands along it. */
const VERGE = 0.6;
const LONGEST_RUN = 4;
/** Longest and shortest way from a road to a field that wheel tracks cover, in tiles. */
const RUTS = [6, 13] as const;

export function findSpots(design: DecorDesign, map: DecorMap, buildings: readonly Footprint[], forks: readonly Fork[]): Spot[] {
  const { roads } = map.features;
  return (design.spots ?? []).flatMap((kind: Spots): Spot[] => {
    switch (kind) {
      case 'fork':
        return forks.filter((f) => f.hasTrack).map(aroundFork);
      case 'corner':
        return shuffle(forks.filter((f) => !f.hasTrack)).map(aroundFork);
      case 'square':
        return besideSquares(design, map);
      case 'building':
        return buildings
          .filter((b, i) => design.beside?.includes(b.design ?? '') && random(i * 31 + b.x * 7) < (design.share ?? 1))
          .map((b) => aroundBuilding(design, b));
      case 'street':
        return roads.filter((r) => r.kind === 'BrickStreet').flatMap((road) => alongStreet(road, design));
      case 'track':
        return roads.filter((r) => r.kind === 'DirtTrack').flatMap((road, i) => alongTrack(road, design, i));
      case 'field':
        return (map.features.fields ?? []).flatMap((field, i) => alongField(field, design, i));
      case 'fieldCorner':
        return (map.features.fields ?? []).map((field) => atFieldCorners(field, design));
      case 'fieldRoad':
        return roads.filter((r) => r.kind === 'DirtTrack').flatMap((road) => fromRoadToField(road, design, map));
    }
  });
}

export function findForks(roads: readonly RoadPolyline[]): Fork[] {
  const lines = roads.map((road) => new Line(road.points));
  const candidates = lines.flatMap((line, i) => [
    line.at(0),
    line.at(line.length),
    ...lines.slice(i + 1).flatMap((other) => crossings(line, other)),
  ]);
  const forks: Fork[] = [];
  for (const { x, z } of candidates) {
    if (forks.some((f) => Math.hypot(f.x - x, f.z - z) < 8)) continue;
    const arms: number[] = [];
    let hasTrack = false;
    lines.forEach((line, i) => {
      const { along, gap } = line.nearest(x, z);
      if (gap > roads[i].width / 2 + 1) return;
      for (const [reach, way] of [[along, -1], [line.length - along, 1]]) {
        if (reach < SHORTEST_ARM) continue;
        const end = line.at(along + way * Math.min(reach, ARM));
        const angle = Math.atan2(end.z - z, end.x - x);
        hasTrack ||= roads[i].kind === 'DirtTrack';
        if (!arms.some((a) => Math.abs(Math.atan2(Math.sin(a - angle), Math.cos(a - angle))) < SAME_DIRECTION)) arms.push(angle);
      }
    });
    if (arms.length >= 3) forks.push({ x, z, arms: arms.sort((a, b) => a - b), hasTrack });
  }
  return forks;
}

/** Between the roads, as close to the fork as possible. */
function aroundFork({ x, z, arms }: Fork): Spot {
  const places: Place[][] = [];
  for (let d = 2; d <= FORK_REACH; d += 0.5) {
    arms.forEach((arm, i) => {
      const next = i + 1 < arms.length ? arms[i + 1] : arms[0] + Math.PI * 2;
      const middle = (arm + next) / 2;
      places.push([{ x: x + Math.cos(middle) * d, z: z + Math.sin(middle) * d, angle: 0, scale: 1 }]);
    });
  }
  return places;
}

function besideSquares(design: DecorDesign, { features }: DecorMap): Spot[] {
  const reach = Math.max(...design.halfSize) + VERGE;
  const round = (features.round_squares ?? []).map(({ x, z, radius }): Spot =>
    [0.5, 1.5, 3].flatMap((extra) =>
      Array.from({ length: 24 }, (_, i) => {
        const a = (i / 24) * Math.PI * 2 + 0.8;
        const d = radius + reach + extra;
        return [{ x: x + Math.cos(a) * d, z: z + Math.sin(a) * d, angle: Math.PI / 2 - a, scale: 1 }];
      })
    )
  );
  const paved = features.plazas.map((p): Spot => {
    const sides = aroundBox(p.half_x, p.half_z, () => reach);
    const [c, s] = [Math.cos(p.angle_rad), Math.sin(p.angle_rad)];
    return sides.map(({ x, z, angle }) => [
      { x: p.x + x * c - z * s, z: p.z + x * s + z * c, angle: angle - p.angle_rad, scale: 1 },
    ]);
  });
  return shuffle([...round, ...paved]);
}

/** Along the walls. */
function aroundBuilding(design: DecorDesign, b: Footprint): Spot {
  const [length, depth] = design.halfSize;
  const sides = aroundBox(b.halfX, b.halfZ, () => (design.turn === 'fixed' ? length : depth) * 1.05 + VERGE);
  const first = Math.floor(random(b.x * 13 + b.z) * sides.length);
  return [...sides.slice(first), ...sides.slice(0, first)].map(({ x, z, angle }) => [{ x: b.x + x, z: b.z + z, angle, scale: 1 }]);
}

function aroundBox(halfX: number, halfZ: number, gap: () => number): { x: number; z: number; angle: number }[] {
  return [0, 1].flatMap((farther) =>
    [0, -0.6, 0.6].flatMap((share) =>
      [1, -1].flatMap((side) => [
        { x: share * halfX, z: side * (halfZ + gap() + farther), angle: 0 },
        { x: side * (halfX + gap() + farther), z: share * halfZ, angle: Math.PI / 2 },
      ])
    )
  );
}

/** One every few tiles, on alternate sides if there is room. */
function alongStreet(road: RoadPolyline, design: DecorDesign): Spot[] {
  const line = new Line(road.points);
  const out = road.width / 2 + design.halfSize[1] + VERGE;
  return Array.from({ length: Math.floor(line.length / LANTERN_STEP) }, (_, i) => {
    const side = i % 2 ? 1 : -1;
    return [0, -1, 1].flatMap((shift) =>
      [side, -side].map((s) => [beside(line, (i + 0.5) * LANTERN_STEP + shift, s * out)])
    );
  });
}

/** Runs of one to four pieces, with the longest first at each spot. */
function alongTrack(road: RoadPolyline, design: DecorDesign, salt: number): Spot[] {
  const line = new Line(road.points);
  const step = design.halfSize[0] * 2;
  const spots: Spot[] = [];
  for (const side of [1, -1]) {
    let from = 4 + random(salt * 17 + side) * 20;
    for (let k = 0; from < line.length - 4; k++) {
      const pieces = 1 + Math.floor(random(salt * 53 + side * 7 + k) * LONGEST_RUN);
      const start = from;
      spots.push(
        run(pieces, (i, extra) => beside(line, start + (i + 0.5) * step, side * (road.width / 2 + design.halfSize[1] + VERGE + extra)))
      );
      from += pieces * step + 14 + random(salt * 71 + side * 11 + k) * 30;
    }
  }
  return spots;
}

/** A run along one or two sides of a field. */
function alongField(field: CropField, design: DecorDesign, salt: number): Spot[] {
  const step = design.halfSize[0] * 2;
  return [0, 1, 2, 3]
    .filter((side) => random(salt * 91 + side) < 0.35)
    .map((side) => {
      const isLong = side % 2 === 0;
      const way = side < 2 ? 1 : -1;
      const [half, edge] = isLong ? [field.half_x, field.half_z] : [field.half_z, field.half_x];
      const pieces = Math.max(1, Math.min(LONGEST_RUN, Math.floor((half * 1.6) / step)));
      const start = -half + random(salt * 37 + side) * Math.max(0, half * 2 - pieces * step);
      return run(pieces, (i, extra) => {
        const [along, out] = [start + (i + 0.5) * step, way * (edge + VERGE + design.halfSize[1] + extra * 1.5)];
        return inField(field, isLong ? along : out, isLong ? out : along, isLong ? 0 : Math.PI / 2);
      });
    });
}

function atFieldCorners(field: CropField, design: DecorDesign): Spot {
  const out = design.halfSize[1] + VERGE;
  return [0, 1.5, 3].flatMap((extra) =>
    [[1, 1], [-1, -1], [1, -1], [-1, 1]].map(([sx, sz]) => [
      inField(field, sx * (field.half_x - design.halfSize[0]), sz * (field.half_z + out + extra), 0),
    ])
  );
}

/** Tracks that leave the road and end at the crops. */
function fromRoadToField(road: RoadPolyline, design: DecorDesign, { types, width, height }: DecorMap): Spot[] {
  const line = new Line(road.points);
  const spots: Spot[] = [];
  for (let along = 6; along < line.length - 6; along += 5) {
    for (const side of [1, -1]) {
      const { x, z, ux, uz } = line.at(along);
      const ways = [0, 0.4, -0.4].flatMap((lean): Place[][] => {
        const [c, s] = [Math.cos(lean), Math.sin(lean)];
        const [dx, dz] = [side * (-uz * c - ux * s), side * (ux * c - uz * s)];
        const edge = road.width / 2 / c;
        for (let d = edge + 1; d < edge + RUTS[1]; d += 0.5) {
          const [px, pz] = [Math.floor(x + dx * d), Math.floor(z + dz * d)];
          if (px < 1 || pz < 1 || px >= width - 1 || pz >= height - 1) return [];
          const kind: TerrainKind = types[pz * width + px];
          if (kind === TerrainKind.Open || kind === TerrainKind.Road) continue;
          const way = d - edge;
          if (kind !== TerrainKind.Crops || way < RUTS[0]) return [];
          const middle = edge + way / 2;
          return [[{ x: x + dx * middle, z: z + dz * middle, angle: -Math.atan2(dz, dx), scale: (way / 2 - 0.55) / design.halfSize[0] }]];
        }
        return [];
      });
      if (ways.length > 0) spots.push(ways);
    }
  }
  return shuffle(spots);
}

/** Tries a run at growing distances from its edge, then a shorter one. */
function run(pieces: number, piece: (index: number, extra: number) => Place): Spot {
  return Array.from({ length: pieces }, (_, less) => pieces - less).flatMap((count) =>
    [0, 0.5, 1, 2].map((extra) => Array.from({ length: count }, (_, i) => piece(i, extra)))
  );
}

function beside(line: Line, along: number, out: number): Place {
  const { x, z, ux, uz } = line.at(along);
  return { x: x - uz * out, z: z + ux * out, angle: -Math.atan2(uz, ux), scale: 1 };
}

/** `x` and `z` run along the sides of the field. */
function inField(field: CropField, x: number, z: number, turn: number): Place {
  const [c, s] = [Math.cos(field.angle_rad), Math.sin(field.angle_rad)];
  return { x: field.x + x * c - z * s, z: field.z + x * s + z * c, angle: turn - field.angle_rad, scale: 1 };
}

function shuffle<T>(list: readonly T[]): T[] {
  return list
    .map((value, i) => ({ value, order: random(i * 101 + 7) }))
    .sort((a, b) => a.order - b.order)
    .map(({ value }) => value);
}

function crossings(a: Line, b: Line): { x: number; z: number }[] {
  const found: { x: number; z: number }[] = [];
  for (let i = 1; i < a.points.length; i++) {
    const [[ax, az], [bx, bz]] = [a.points[i - 1], a.points[i]];
    for (let k = 1; k < b.points.length; k++) {
      const [[cx, cz], [dx, dz]] = [b.points[k - 1], b.points[k]];
      const area = (bx - ax) * (dz - cz) - (bz - az) * (dx - cx);
      if (Math.abs(area) < 1e-6) continue;
      const t = ((cx - ax) * (dz - cz) - (cz - az) * (dx - cx)) / area;
      const u = ((cx - ax) * (bz - az) - (cz - az) * (bx - ax)) / area;
      if (t >= 0 && t <= 1 && u >= 0 && u <= 1) found.push({ x: ax + (bx - ax) * t, z: az + (bz - az) * t });
    }
  }
  return found;
}

/** A road's middle line, measured from its start. */
class Line {
  public readonly length: number;
  private readonly starts: number[] = [];

  constructor(public readonly points: readonly (readonly [number, number])[]) {
    let length = 0;
    points.forEach(([x, z], i) => {
      if (i > 0) length += Math.hypot(x - points[i - 1][0], z - points[i - 1][1]);
      this.starts.push(length);
    });
    this.length = length;
  }

  /** The point after a distance, and the direction of the road there. */
  public at(along: number): { x: number; z: number; ux: number; uz: number } {
    const { points, starts } = this;
    const next = starts.findIndex((s, i) => i > 0 && s >= along);
    const i = next < 0 ? points.length - 1 : next;
    const [[ax, az], [bx, bz]] = [points[i - 1], points[i]];
    const length = starts[i] - starts[i - 1] || 1;
    const t = Math.max(0, Math.min(1, (along - starts[i - 1]) / length));
    return { x: ax + (bx - ax) * t, z: az + (bz - az) * t, ux: (bx - ax) / length, uz: (bz - az) / length };
  }

  public nearest(x: number, z: number): { along: number; gap: number } {
    let best = { along: 0, gap: Infinity };
    for (let i = 1; i < this.points.length; i++) {
      const [[ax, az], [bx, bz]] = [this.points[i - 1], this.points[i]];
      const [dx, dz] = [bx - ax, bz - az];
      const t = Math.max(0, Math.min(1, ((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz || 1)));
      const gap = Math.hypot(x - ax - dx * t, z - az - dz * t);
      if (gap < best.gap) best = { along: this.starts[i - 1] + t * Math.hypot(dx, dz), gap };
    }
    return best;
  }
}
