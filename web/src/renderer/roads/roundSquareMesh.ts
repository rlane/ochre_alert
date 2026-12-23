import type { RoundSquare } from '../../bridge/mapFeatures';
import { directionOfAngle, move, reverse, type Vec2 } from './geom2d';
import type { RoadGround } from './ground';
import type { RoadLayout } from './layout';
import { vertex, type Facing, type MeshBuilder, type Rgb } from './meshBuilder';
import type { RoadBuilders } from './roadBuilders';
import { BRICK_CURB, BRICK_TEXTURE_SCALE, CURB_SKIRT, ROUND_SQUARE_LIFT } from './roadProfile';
import { addStrip, addWall } from './strips';

const EDGE_WIDTH = 0.32;
const EDGE_HEIGHT = 0.065;
const FOUNTAIN_SEGMENTS = 20;

/** Brick paving over the ends of the streets, with edge stones between them. */
export function addRoundSquare(
  { ground, network }: RoadLayout,
  square: RoundSquare,
  { bricks, curbs }: RoadBuilders
): void {
  const segments = Math.max(24, Math.round(square.radius * 6));
  const rings = Math.max(2, Math.ceil(square.radius / 1.5));
  const outward = (i: number) => directionOfAngle((i / segments) * Math.PI * 2);
  const heightAt = (p: Vec2) => ground.roadBase(p) + ROUND_SQUARE_LIFT;
  const brick = (radius: number, i: number) => {
    const p = move(square, outward(i), radius);
    return vertex(
      p,
      heightAt(p),
      (p.x - square.x) * BRICK_TEXTURE_SCALE,
      (p.z - square.z) * BRICK_TEXTURE_SCALE,
      Math.min(1, (square.radius - radius) / 2)
    );
  };
  for (let ring = 0; ring < rings; ring++) {
    const inner = (ring / rings) * square.radius;
    const outer = ((ring + 1) / rings) * square.radius;
    for (let i = 0; i < segments; i++) {
      // The first corner is on the outside: in the middle, the two inner ones are the same.
      bricks.quad(brick(outer, i), brick(outer, i + 1), brick(inner, i + 1), brick(inner, i));
    }
  }

  const edge = (i: number) => {
    const inner = move(square, outward(i), square.radius);
    return {
      inner,
      outer: move(inner, outward(i), EDGE_WIDTH),
      y: heightAt(inner) + EDGE_HEIGHT,
    };
  };
  for (let i = 0; i < segments; i++) {
    const facing = outward(i + 0.5);
    const middle = move(square, facing, square.radius + EDGE_WIDTH / 2);
    if (network.isOnPavedRoad(middle, 0.05)) continue;
    const [a, b] = [edge(i), edge(i + 1)];
    const side = ({ outer, y }: typeof a) => ({
      at: outer,
      bottom: y - EDGE_HEIGHT - CURB_SKIRT,
      top: y,
    });
    addStrip(curbs, a, b, BRICK_CURB.top);
    addWall(curbs, side(a), side(b), BRICK_CURB.side, facing);
  }
}

/** A stone rim around still water, low enough for units to drive over it without looking wrong. */
export function addFountain(ground: RoadGround, center: Vec2, builder: MeshBuilder): void {
  const base = ground.roadBase(center) + ROUND_SQUARE_LIFT;
  /** Between two circles, given as radius and height. */
  const addBand = (
    [r0, y0]: [number, number],
    [r1, y1]: [number, number],
    color: Rgb,
    facing: 'up' | 'out' | 'in' = 'up'
  ) => {
    const outward = (i: number) => directionOfAngle((i / FOUNTAIN_SEGMENTS) * Math.PI * 2);
    const at = (i: number, radius: number, y: number) =>
      vertex(move(center, outward(i), radius), base + y);
    for (let i = 0; i < FOUNTAIN_SEGMENTS; i++) {
      const out = outward(i + 0.5);
      const side: Facing = facing === 'up' ? 'up' : facing === 'out' ? out : reverse(out);
      builder.quad(at(i, r1, y1), at(i + 1, r1, y1), at(i + 1, r0, y0), at(i, r0, y0), color, side);
    }
  };
  addBand([1.55, 0.2], [1.95, 0.2], [0.74, 0.7, 0.62]);
  addBand([1.95, -0.1], [1.95, 0.2], [0.54, 0.5, 0.44], 'out');
  addBand([1.55, 0.08], [1.55, 0.2], [0.5, 0.47, 0.42], 'in');
  addBand([0.36, 0.1], [1.55, 0.1], [0.1, 0.38, 0.5]);
  addBand([0, 0.3], [0.36, 0.3], [0.78, 0.74, 0.66]);
  addBand([0.36, 0.08], [0.36, 0.3], [0.58, 0.54, 0.48], 'out');
}
