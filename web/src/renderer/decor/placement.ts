import { showFlattenedCrops } from '../../bridge/flattenedCrops';
import { TerrainKind } from '../../bridge/abi';
import type { MapFeatures } from '../../bridge/mapFeatures';
import type { DecorDesign } from './designs';
import type { Ground } from './patchMesh';
import { random, type Near } from './sketch';
import { findForks, findSpots } from './spots';

export interface Footprint {
  x: number;
  z: number;
  halfX: number;
  halfZ: number;
  /** Which civilian design it is, or `oil-derrick`. */
  design?: string;
}

export interface DecorMap {
  width: number;
  height: number;
  types: Uint8Array;
  features: MapFeatures;
  heightAt: Ground;
  /** Shrubs, small trees and other things that stand on open ground already. */
  occupied: readonly { x: number; z: number; radius: number }[];
}

export interface DecorItem {
  design: DecorDesign;
  x: number;
  z: number;
  /** Rotation about the vertical axis. */
  angle: number;
  scale: number;
}

interface Pass {
  designs: readonly DecorDesign[];
  /** Distance between places that may get something. */
  step: number;
  /** How many of those places do. */
  share: number;
  scale: readonly [number, number];
}

/** From here on, half the length of a design counts as large. */
const LARGE = 5;
/** Tries at each place, because much of the open ground is narrow. */
const ATTEMPTS = 5;
/** Items this far apart, along x and z together, have nothing to do with each other. */
const FAR = 30;
/** Kept free beside roads and squares, whose edges are drawn a little wider than their tiles. */
const ROAD_MARGIN = 0.45;
const HOUSE_MARGIN = 0.3;
/** Kept free before bridges, where a track may have widened to the whole width of the bridge. */
const BRIDGE_REACH = 7;
/** How close a road, house, forest or field must be to count as near. */
const NEAR = 5;
/** Least distance between two of the same design at the spots that they are made for. */
const SPOT_SPACING: Record<string, number> = { lantern: 4, 'melon-cart': 20, 'tractor-ruts': 24, skis: 6, 'trail-sign': 12, 'bale-stack': 12 };
/** Of a design with favourite surroundings, how many are kept in others, and how close they are in the favourite ones. */
const ELSEWHERE = 0.3;
const FAVOURED_SPACING = 7;
const GROUP_CELL = 22;
/** Directions in which the outline of an item is checked. */
const DIRECTIONS = Array.from({ length: 16 }, (_, i) => [Math.cos((i * Math.PI) / 8), Math.sin((i * Math.PI) / 8)] as const);

/**
 * Chooses where decorations stand. The same map with the same buildings always gets the same ones.
 * They stay off roads, water, slopes, buildings, each other, and what stands there already.
 * Flattened crops count as standing, so that nothing moves when a player rejoins.
 */
export function placeDecor(all: readonly DecorDesign[], current: DecorMap, buildings: readonly Footprint[]): DecorItem[] {
  const map = { ...current, types: current.types.slice() };
  showFlattenedCrops(map.types, []);
  const { width, height, types, heightAt } = map;
  const roads = new RoadMap(map);
  const kindAt = (x: number, z: number): TerrainKind =>
    x < 1 || z < 1 || x >= width - 1 || z >= height - 1
      ? TerrainKind.Cliff
      : types[Math.floor(z) * width + Math.floor(x)];
  const hasNearby = (x: number, z: number, kind: TerrainKind): boolean =>
    [1.5, 3, 4.5].some((r) => DIRECTIONS.some(([c, s]) => kindAt(x + c * r, z + s * r) === kind));
  const isClose = (x: number, z: number, margin: number) => (b: Footprint) =>
    Math.abs(x - b.x) < b.halfX + margin && Math.abs(z - b.z) < b.halfZ + margin;
  const isBuilt = (x: number, z: number, margin: number): boolean => buildings.some(isClose(x, z, margin));
  const homes = buildings.filter(({ design }) => design && design !== 'oil-derrick');
  const fields = map.features.fields ?? [];
  const nearestField = (x: number, z: number) => {
    let best = { gap: Infinity, field: undefined as (typeof fields)[number] | undefined };
    for (const field of fields) {
      const [c, s, dx, dz] = [Math.cos(field.angle_rad), Math.sin(field.angle_rad), x - field.x, z - field.z];
      const gap = Math.hypot(
        Math.max(0, Math.abs(dx * c + dz * s) - field.half_x),
        Math.max(0, Math.abs(dz * c - dx * s) - field.half_z)
      );
      if (gap < best.gap) best = { gap, field };
    }
    return best.field;
  };
  const occupied = new Map<number, { x: number; z: number; radius: number }[]>();
  for (const thing of map.occupied) {
    const cell = Math.floor(thing.z) * width + Math.floor(thing.x);
    occupied.set(cell, [...(occupied.get(cell) ?? []), thing]);
  }

  const isFree = (item: DecorItem): boolean => {
    const { design, x, z } = item;
    const isCover = design.layer === 'ground';
    const middle = heightAt(x, z);
    const isGood = (px: number, pz: number, r: number) => {
      const kind = kindAt(px, pz);
      // Meadows may reach under the trees
      if (kind !== TerrainKind.Open && !(isCover && r > 0 && kind === TerrainKind.Forest)) return false;
      if (roads.gapAt(px, pz) < ROAD_MARGIN || isBuilt(px, pz, HOUSE_MARGIN)) return false;
      return Math.abs(heightAt(px, pz) - middle) <= (isCover ? 0.25 : 0.12) * r + 0.02;
    };
    if (!isGood(x, z, 0)) return false;
    for (const [c, s] of DIRECTIONS) {
      const reach = reachOf(item, c, s);
      for (let share = 1; share > 0 && reach * share > 0.4; share -= Math.min(1, 1 / reach)) {
        const r = reach * share;
        if (!isGood(x + c * r, z + s * r, r)) return false;
      }
    }
    if (isCover) return true;
    const far = Math.ceil(Math.max(...design.halfSize) * item.scale + 1);
    for (let iz = Math.floor(z) - far; iz <= z + far; iz++) {
      for (let ix = Math.floor(x) - far; ix <= x + far; ix++) {
        for (const o of occupied.get(iz * width + ix) ?? []) {
          const [dx, dz] = [o.x - x, o.z - z];
          const gap = Math.hypot(dx, dz);
          if (gap < o.radius || gap < reachOf(item, dx / gap, dz / gap) + o.radius) return false;
        }
      }
    }
    return true;
  };

  const items: DecorItem[] = [];
  const familyOf = (d: DecorDesign): string => d.family ?? d.id;
  const used = new Map<string, number>();
  const isTooClose = (item: DecorItem, gapToSame: number): boolean =>
    items.some((other) => {
      const [dx, dz] = [other.x - item.x, other.z - item.z];
      if (Math.abs(dx) + Math.abs(dz) > FAR) return false;
      const gap = Math.hypot(dx, dz);
      if (familyOf(other.design) === familyOf(item.design) && gap < gapToSame) return true;
      return gap < 0.01 || gap < reachOf(item, dx / gap, dz / gap) + reachOf(other, dx / gap, dz / gap);
    });

  const fill = ({ designs, step, share, scale: [low, high] }: Pass, salt: number): void => {
    if (designs.length === 0) return;
    for (let cz = 0; cz * step < height; cz++) {
      for (let cx = 0; cx * step < width; cx++) {
        const rnd = (k: number) => random(cx * 7919 + cz * 104729 + salt * 1000 + k);
        if (rnd(0) > share) continue;
        for (let attempt = 0; attempt < ATTEMPTS; attempt++) {
          const k = attempt * 10;
          const [x, z] = [(cx + rnd(k + 1)) * step, (cz + rnd(k + 2)) * step];
          if (kindAt(x, z) !== TerrainKind.Open) continue;
          const road = roads.at(x, z);
          const near = new Set<Near>();
          if (road.gap < NEAR) near.add(road.isVillage ? 'village' : 'road');
          if (homes.some(isClose(x, z, NEAR))) near.add('house');
          if (hasNearby(x, z, TerrainKind.Forest)) near.add('forest');
          if (hasNearby(x, z, TerrainKind.Crops)) near.add('field');
          const field = near.has('field') ? nearestField(x, z) : undefined;
          if (field?.kind === 'grain') near.add('grain');
          if (near.size === 0 && !isBuilt(x, z, NEAR)) near.add('open');
          if (hasNearby(x, z, TerrainKind.Cliff)) near.add('hill');
          if (hasNearby(x, z, TerrainKind.Water)) near.add('water');
          const neighbours = buildings.filter(isClose(x, z, NEAR)).map((b) => b.design);
          const fits = designs.filter(
            (d) =>
              (d.near.some((n) => near.has(n)) || (!d.spots && d.beside?.some((b) => neighbours.includes(b)))) &&
              (used.get(familyOf(d)) ?? 0) < (d.most ?? Infinity)
          );
          let pick = rnd(k + 3) * fits.reduce((sum, { weight }) => sum + weight, 0);
          const design = fits.find(({ weight }) => (pick -= weight) <= 0);
          if (!design) continue;
          if (design.isGrouped && !isInGroup(x, z)) continue;
          const isFavoured = design.favours?.some((n) => near.has(n));
          if (design.favours && !isFavoured && rnd(k + 6) > ELSEWHERE) continue;
          const angle =
            design.turn === 'fixed' ? (rnd(k + 5) - 0.5) * 0.5
            : design.turn === 'road' && road.gap < Infinity ? road.angle
            : design.turn === 'field' && field ? -field.angle_rad
            : rnd(k + 5) * Math.PI * 2;
          const item = { design, x, z, angle, scale: low + rnd(k + 4) * (high - low) };
          const gapToSame = isFavoured ? FAVOURED_SPACING : spacing(design);
          if (isTooClose(item, gapToSame) || !isFree(item)) continue;
          items.push(item);
          used.set(familyOf(design), (used.get(familyOf(design)) ?? 0) + 1);
          break;
        }
      }
    }
  };
  // What belongs to a certain spot comes first
  const forks = findForks(map.features.roads);
  for (const design of all) {
    for (const spot of findSpots(design, map, buildings, forks)) {
      if ((used.get(familyOf(design)) ?? 0) >= (design.most ?? Infinity)) break;
      for (const way of spot) {
        const pieces = way.map(({ x, z, angle, scale }) => ({ design, x, z, angle: design.turn === 'fixed' ? 0 : angle, scale }));
        if (pieces.some((item) => isTooClose(item, SPOT_SPACING[design.id] ?? 0) || !isFree(item))) continue;
        items.push(...pieces);
        used.set(familyOf(design), (used.get(familyOf(design)) ?? 0) + pieces.length);
        break;
      }
    }
  }

  const isLarge = (d: DecorDesign) => d.layer === 'ground' && d.halfSize[0] >= LARGE;
  const isThing = (d: DecorDesign) => d.layer === 'low' || d.layer === 'tall';
  // The largest first, while there is still space for them
  const passes: Pass[] = [
    { designs: all.filter((d) => d.layer === 'scene'), step: 24, share: 1, scale: [0.92, 1.08] },
    { designs: all.filter(isLarge), step: 12, share: 0.75, scale: [0.8, 1.1] },
    { designs: all.filter(isThing), step: 7, share: 0.5, scale: [0.92, 1.08] },
    { designs: all.filter((d) => d.layer === 'ground' && !isLarge(d)), step: 7, share: 0.62, scale: [0.85, 1.25] },
  ];
  passes.forEach(fill);
  return items;
}

/** How far an item reaches in a direction. */
export function reachOf({ design: { halfSize }, angle, scale }: DecorItem, dx: number, dz: number): number {
  const [c, s] = [Math.cos(angle), Math.sin(angle)];
  return scale / Math.hypot((dx * c - dz * s) / halfSize[0], (dx * s + dz * c) / halfSize[1]);
}

/** Patches of land about 40 tiles wide, a bit less than half of the map. */
function isInGroup(x: number, z: number): boolean {
  const [cx, cz] = [Math.floor(x / GROUP_CELL), Math.floor(z / GROUP_CELL)];
  const smooth = (t: number) => t * t * (3 - 2 * t);
  const [fx, fz] = [smooth(x / GROUP_CELL - cx), smooth(z / GROUP_CELL - cz)];
  const at = (ix: number, iz: number) => random(ix * 7919 + iz * 104729 + 77);
  const [near, far] = [cz, cz + 1].map((iz) => at(cx, iz) * (1 - fx) + at(cx + 1, iz) * fx);
  return near * (1 - fz) + far * fz > 0.5;
}

/** Least distance between two of the same design. */
function spacing({ layer, halfSize, isGrouped }: DecorDesign): number {
  if (isGrouped) return 0;
  return layer === 'ground' ? Math.max(11, halfSize[0] * 2.6) : 20;
}

interface NearestRoad {
  /** Distance from its edge, up to `NEAR`; infinite if it is farther away. */
  gap: number;
  /** Rotation about the vertical axis that turns +x along it. */
  angle: number;
  isVillage: boolean;
}

/** Distance from roads, squares and bridges for each corner of the tiles. */
class RoadMap {
  private readonly gaps: Float32Array;
  private readonly nearest: Int32Array;
  private readonly segments: { angle: number; isVillage: boolean }[] = [];

  constructor(private readonly map: DecorMap) {
    const { width, height, features } = map;
    this.gaps = new Float32Array(width * height).fill(Infinity);
    this.nearest = new Int32Array(width * height).fill(-1);
    for (const { points, width: w, kind } of features.roads) {
      for (let i = 1; i < points.length; i++) this.addLine(points[i - 1], points[i], w / 2, kind === 'BrickStreet');
    }
    for (const { x0, z0, x1, z1, width: w, ramp_len } of features.bridges) {
      const length = Math.hypot(x1 - x0, z1 - z0) || 1;
      const [ux, uz] = [((x1 - x0) / length) * (ramp_len + BRIDGE_REACH), ((z1 - z0) / length) * (ramp_len + BRIDGE_REACH)];
      this.addLine([x0 - ux, z0 - uz], [x1 + ux, z1 + uz], w / 2 + 1, false);
    }
    for (const p of features.plazas) {
      const [c, s] = [Math.cos(p.angle_rad), Math.sin(p.angle_rad)];
      this.stamp(p.x, p.z, Math.hypot(p.half_x, p.half_z), (dx, dz) => {
        const [ox, oz] = [Math.abs(dx * c + dz * s) - p.half_x, Math.abs(dz * c - dx * s) - p.half_z];
        return Math.hypot(Math.max(0, ox), Math.max(0, oz)) + Math.min(0, Math.max(ox, oz));
      }, -1);
    }
    for (const { x, z, radius } of features.round_squares ?? []) {
      this.stamp(x, z, radius, (dx, dz) => Math.hypot(dx, dz) - radius, -1);
    }
  }

  public at(x: number, z: number): NearestRoad {
    const i = this.nearest[Math.round(z) * this.map.width + Math.round(x)] ?? -1;
    if (i < 0) return { gap: Infinity, angle: 0, isVillage: false };
    return { gap: this.gapAt(x, z), ...this.segments[i] };
  }

  /** Between the corners of a tile, distances change evenly. */
  public gapAt(x: number, z: number): number {
    const { width } = this.map;
    const [ix, iz] = [Math.floor(x), Math.floor(z)];
    const [fx, fz] = [x - ix, z - iz];
    const i = iz * width + ix;
    const [a, b, c, d] = [this.gaps[i], this.gaps[i + 1], this.gaps[i + width], this.gaps[i + width + 1]];
    if (!isFinite(a + b + c + d)) return Math.min(a, b, c, d);
    return (a * (1 - fx) + b * fx) * (1 - fz) + (c * (1 - fx) + d * fx) * fz;
  }

  private addLine(a: readonly [number, number], b: readonly [number, number], halfWidth: number, isVillage: boolean): void {
    const [dx, dz] = [b[0] - a[0], b[1] - a[1]];
    const squared = dx * dx + dz * dz || 1;
    const [mx, mz] = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
    this.segments.push({ angle: -Math.atan2(dz, dx), isVillage });
    this.stamp(mx, mz, Math.sqrt(squared) / 2 + halfWidth, (px, pz) => {
      const t = Math.max(-0.5, Math.min(0.5, (px * dx + pz * dz) / squared));
      return Math.hypot(px - dx * t, pz - dz * t) - halfWidth;
    }, this.segments.length - 1);
  }

  /** `gap` is the distance from something for an offset from its middle. */
  private stamp(x: number, z: number, radius: number, gap: (dx: number, dz: number) => number, segment: number): void {
    const { width, height } = this.map;
    const far = radius + NEAR + 1.5;
    for (let iz = Math.max(0, Math.ceil(z - far)); iz <= Math.min(height - 1, z + far); iz++) {
      for (let ix = Math.max(0, Math.ceil(x - far)); ix <= Math.min(width - 1, x + far); ix++) {
        const d = gap(ix - x, iz - z);
        const i = iz * width + ix;
        if (d >= this.gaps[i] || d > NEAR + 1.5) continue;
        this.gaps[i] = d;
        this.nearest[i] = segment;
      }
    }
  }
}
