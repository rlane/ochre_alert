import type { Vec2 } from './geom2d';
import { vertex, type Facing, type MeshBuilder, type Rgb } from './meshBuilder';
import { CURB_HEIGHT, CURB_SKIRT, type CurbColors } from './roadProfile';

/** A cut across a road, junction edge or bridge, to put strips of paint and curb between two. */
export interface Edge {
  readonly inner: Vec2;
  readonly outer: Vec2;
  readonly y: number;
}

/** A level strip between two cuts. */
export function addStrip(builder: MeshBuilder, from: Edge, to: Edge, color: Rgb): void {
  builder.quad(
    vertex(from.outer, from.y),
    vertex(from.inner, from.y),
    vertex(to.inner, to.y),
    vertex(to.outer, to.y),
    color
  );
}

/** A vertical face from `a` to `b`. */
export function addWall(
  builder: MeshBuilder,
  a: { at: Vec2; bottom: number; top: number },
  b: { at: Vec2; bottom: number; top: number },
  color: Rgb,
  facing: Facing
): void {
  builder.quad(
    vertex(a.at, a.bottom),
    vertex(b.at, b.bottom),
    vertex(b.at, b.top),
    vertex(a.at, a.top),
    color,
    facing
  );
}

/** The curb along the asphalt, whose height is the `y` of both cuts. */
export function addRoadCurb(
  curbs: MeshBuilder,
  from: Edge,
  to: Edge,
  outward: Vec2,
  colors: CurbColors
): void {
  const raise = (edge: Edge) => ({ ...edge, y: edge.y + CURB_HEIGHT });
  const side = ({ outer, y }: Edge) => ({ at: outer, bottom: y - CURB_SKIRT, top: y + CURB_HEIGHT });
  addStrip(curbs, raise(from), raise(to), colors.top);
  addWall(curbs, side(from), side(to), colors.side, outward);
}
