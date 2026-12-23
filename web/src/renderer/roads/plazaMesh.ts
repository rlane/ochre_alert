import type { UrbanPlaza } from '../../bridge/mapFeatures';
import {
  between,
  direction,
  directionOfAngle,
  distance,
  leftOf,
  lerp,
  move,
  reverse,
  type Vec2,
} from './geom2d';
import type { RoadLayout } from './layout';
import { vertex, type MeshBuilder } from './meshBuilder';
import type { RoadBuilders } from './roadBuilders';
import {
  CURB_INNER_SIDE,
  CURB_SIDE,
  CURB_SKIRT,
  CURB_TOP,
  PLAZA_CURB_LIFT,
  PLAZA_LIFT,
} from './roadProfile';
import { addStrip, addWall } from './strips';

const TILE_SIZE = 1.25;
const TEXTURE_SCALE = 0.22;
/** Tiles are left out where their middle is this far inside of a road, whose curb covers the rest. */
const TILE_OVERLAP = 0.35;

export const PLAZA_CURB_WIDTH = 0.36;
/** The curb starts this far from the asphalt, under the curb of the road. */
const CURB_CLEARANCE = 0.06;
/** Where the inner side of the curb ends, just below the tiles. */
const CURB_INNER_BOTTOM = 0.06;
/** The longest piece of curb that ends at an angle, where it meets a road askew. */
const MAX_MITER = 0.85;
/** Pieces of curb shorter than this are left out. */
const MIN_CURB_LENGTH = 0.01;
const MIN_MITER = 0.015;

/** A corner of the plaza, and the side of it that starts there. */
interface Side {
  start: Vec2;
  end: Vec2;
  outward: Vec2;
}

/** Whether a road, junction, bridge or the river leaves no room for the curb of a plaza at `p`. */
export const isPlazaCurbBlocked = (layout: RoadLayout, p: Vec2): boolean =>
  layout.isOnAsphalt(p, CURB_CLEARANCE) || isAtRiver(layout, p);

export function addPlaza(layout: RoadLayout, plaza: UrbanPlaza, builders: RoadBuilders): void {
  addTiles(layout, plaza, builders.plazas);

  const sides = sidesOf(plaza);
  const hasCorner = sides.map((side, i) => addCorner(layout, sides.at(i - 1)!, side, builders.curbs));
  sides.forEach((side, i) => {
    new SideCurb(layout, side, builders.curbs).add(hasCorner[i], hasCorner[(i + 1) % 4]);
  });
}

const isAtRiver = ({ ground }: RoadLayout, p: Vec2): boolean => ground.distanceToRiver(p) < 0.08;

function toWorld({ x, z, angle_rad }: UrbanPlaza, right: number, forward: number): Vec2 {
  const xAxis = directionOfAngle(angle_rad);
  return move(move({ x, z }, xAxis, right), leftOf(xAxis), forward);
}

function sidesOf(plaza: UrbanPlaza): Side[] {
  const { half_x: x, half_z: z } = plaza;
  const corners = [
    toWorld(plaza, -x, -z),
    toWorld(plaza, -x, z),
    toWorld(plaza, x, z),
    toWorld(plaza, x, -z),
  ];
  const xAxis = directionOfAngle(plaza.angle_rad);
  const outward = [reverse(xAxis), leftOf(xAxis), xAxis, reverse(leftOf(xAxis))];
  return corners.map((start, i) => ({
    start,
    end: corners[(i + 1) % 4],
    outward: outward[i],
  }));
}

function addTiles(layout: RoadLayout, plaza: UrbanPlaza, tiles: MeshBuilder): void {
  const { half_x: halfX, half_z: halfZ } = plaza;
  const countX = Math.max(4, Math.ceil((halfX * 2) / TILE_SIZE));
  const countZ = Math.max(4, Math.ceil((halfZ * 2) / TILE_SIZE));
  const corner = (ix: number, iz: number) => {
    const x = lerp(-halfX, halfX, ix / countX);
    const z = lerp(-halfZ, halfZ, iz / countZ);
    const p = toWorld(plaza, x, z);
    const y = layout.ground.plazaBase(p) + PLAZA_LIFT;
    return vertex(p, y, x * TEXTURE_SCALE, z * TEXTURE_SCALE);
  };
  for (let iz = 0; iz < countZ; iz++) {
    for (let ix = 0; ix < countX; ix++) {
      const [a, c] = [corner(ix, iz), corner(ix + 1, iz + 1)];
      const middle = between(a, c);
      if (layout.isOnAsphalt(middle, -TILE_OVERLAP) || isAtRiver(layout, middle)) continue;
      tiles.quad(a, corner(ix, iz + 1), c, corner(ix + 1, iz));
    }
  }
}

/** Where two sides meet. Returns false, and adds nothing, if there is no room. */
function addCorner(layout: RoadLayout, previous: Side, side: Side, curbs: MeshBuilder): boolean {
  const inner = side.start;
  const onPrevious = move(inner, previous.outward, PLAZA_CURB_WIDTH);
  const onSide = move(inner, side.outward, PLAZA_CURB_WIDTH);
  const outer = move(onPrevious, side.outward, PLAZA_CURB_WIDTH);
  if ([inner, onPrevious, onSide, outer].some((p) => isPlazaCurbBlocked(layout, p))) return false;

  const base = (p: Vec2) => layout.ground.plazaCurbBase(p);
  const top = (p: Vec2) => vertex(p, base(p) + PLAZA_CURB_LIFT);
  const wall = (at: Vec2) => ({
    at,
    bottom: base(at) - CURB_SKIRT,
    top: base(at) + PLAZA_CURB_LIFT,
  });
  curbs.quad(top(inner), top(onPrevious), top(outer), top(onSide), CURB_TOP);
  addWall(curbs, wall(onPrevious), wall(outer), CURB_SIDE, previous.outward);
  addWall(curbs, wall(outer), wall(onSide), CURB_SIDE, side.outward);
  return true;
}

/** The curb along one side. Positions on it are distances from its start. */
class SideCurb {
  private readonly length: number;
  private readonly forward: Vec2;

  constructor(
    private readonly layout: RoadLayout,
    private readonly side: Side,
    private readonly curbs: MeshBuilder
  ) {
    this.length = distance(side.start, side.end);
    this.forward = direction(side.start, side.end);
  }

  /**
   * Adds the curb wherever there is room. Without a corner, it goes on to where the corner would
   * end, to reach the curb of the road that is in the way.
   */
  public add(hasStartCorner: boolean, hasEndCorner: boolean): void {
    const { length } = this;
    const isExtended = (hasCorner: boolean, end: number) => !hasCorner && !this.isBlocked(end);
    const start = isExtended(hasStartCorner, 0) ? -PLAZA_CURB_WIDTH : 0;
    const end = isExtended(hasEndCorner, length) ? length + PLAZA_CURB_WIDTH : length;

    const isBlocked = (at: number) => this.isBlocked(at);
    const steps = Math.max(8, Math.ceil((end - start) / 0.25));
    let from = start;
    let isFromBlocked = isBlocked(from);
    for (let i = 1; i <= steps; i++) {
      const to = lerp(start, end, i / steps);
      const isToBlocked = isBlocked(to);
      if (!isFromBlocked && !isToBlocked) {
        this.addPiece(from, to);
      } else if (!isFromBlocked) {
        const last = findChange(from, to, isBlocked);
        this.addPiece(from, last);
        this.addMiter(last, Math.min(end, last + MAX_MITER));
      } else if (!isToBlocked) {
        const first = findChange(to, from, isBlocked);
        this.addMiter(first, Math.max(start, first - MAX_MITER));
        this.addPiece(first, to);
      }
      from = to;
      isFromBlocked = isToBlocked;
    }
  }

  private innerAt(at: number): Vec2 {
    return move(this.side.start, this.forward, at);
  }

  private outerAt(at: number): Vec2 {
    return move(this.innerAt(at), this.side.outward, PLAZA_CURB_WIDTH);
  }

  private isBlocked(at: number): boolean {
    return this.isPointBlocked(this.innerAt(at)) || this.isPointBlocked(this.outerAt(at));
  }

  private isPointBlocked(p: Vec2): boolean {
    return isPlazaCurbBlocked(this.layout, p);
  }

  private baseAt(p: Vec2): number {
    return this.layout.ground.plazaCurbBase(p);
  }

  private addPiece(from: number, to: number): void {
    if (to - from < MIN_CURB_LENGTH) return;
    const cut = (at: number) => {
      const [inner, outer] = [this.innerAt(at), this.outerAt(at)];
      const base = this.baseAt(between(inner, outer));
      return { inner, outer, base, y: base + PLAZA_CURB_LIFT };
    };
    const [start, end] = [cut(from), cut(to)];
    addStrip(this.curbs, start, end, CURB_TOP);
    this.addOuterSide(start.outer, start.base, end.outer, end.base);
    this.addInnerSide(start.inner, start.base, end.inner, end.base);
  }

  /**
   * Where the curb meets a road askew, one of its edges can go on for longer than the other, which
   * leaves a triangle between `from`, where the whole curb ends, and `limit` at most.
   */
  private addMiter(from: number, limit: number): void {
    if (Math.abs(limit - from) < MIN_MITER) return;
    const probe = from + Math.sign(limit - from) * MIN_MITER;
    const isInnerBlocked = this.isPointBlocked(this.innerAt(probe));
    const isOuterBlocked = this.isPointBlocked(this.outerAt(probe));
    if (isInnerBlocked === isOuterBlocked) return;

    const longerEdge = (at: number) => (isInnerBlocked ? this.outerAt(at) : this.innerAt(at));
    const isBlocked = (at: number) => this.isPointBlocked(longerEdge(at));
    // It must reach the road, or else both are nearly parallel.
    if (!isBlocked(limit)) return;
    const end = findChange(from, limit, isBlocked);
    if (Math.abs(end - from) < MIN_MITER) return;

    const [inner, outer, tip] = [this.innerAt(from), this.outerAt(from), longerEdge(end)];
    const base = this.baseAt(between(inner, outer));
    const tipBase = this.baseAt(tip);
    const top = (p: Vec2, pBase: number) => vertex(p, pBase + PLAZA_CURB_LIFT);
    this.curbs.triangle(top(inner, base), top(outer, base), top(tip, tipBase), CURB_TOP);
    if (isInnerBlocked) this.addOuterSide(outer, base, tip, tipBase);
    else this.addInnerSide(inner, base, tip, tipBase);
  }

  private addOuterSide(a: Vec2, aBase: number, b: Vec2, bBase: number): void {
    const end = (at: Vec2, base: number) => ({
      at,
      bottom: base - CURB_SKIRT,
      top: base + PLAZA_CURB_LIFT,
    });
    addWall(this.curbs, end(a, aBase), end(b, bBase), CURB_SIDE, this.side.outward);
  }

  private addInnerSide(a: Vec2, aBase: number, b: Vec2, bBase: number): void {
    const end = (at: Vec2, base: number) => ({
      at,
      bottom: base + CURB_INNER_BOTTOM,
      top: base + PLAZA_CURB_LIFT,
    });
    // From b to a, so that it is split into triangles like the outer side as seen from outside.
    addWall(this.curbs, end(b, bBase), end(a, aBase), CURB_INNER_SIDE, reverse(this.side.outward));
  }
}

/** The last position from `free` towards `blocked` where `isBlocked` is still false. */
function findChange(
  free: number,
  blocked: number,
  isBlocked: (at: number) => boolean
): number {
  for (let i = 0; i < 8; i++) {
    const middle = lerp(free, blocked, 0.5);
    if (isBlocked(middle)) blocked = middle;
    else free = middle;
  }
  return free;
}
