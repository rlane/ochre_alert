import * as THREE from 'three';
import type { ColoredPart } from '../geometries';

export type Vec3 = readonly [number, number, number];
/** `[across, up]` points. */
type Line = readonly (readonly [number, number])[];
/** One wall of a body, or several: `x` is both ends along x, `z` both along z. */
export type Sides = '+x' | '-x' | '+z' | '-z' | 'x' | 'z' | 'all';

/** Quarter turns that bring +z to face each side. */
const TURNS = { '+z': 0, '+x': 1, '-z': 2, '-x': 3 } as const;
type Side = keyof typeof TURNS;
const SIDES: Record<Sides, readonly Side[]> = {
  '+x': ['+x'],
  '-x': ['-x'],
  '+z': ['+z'],
  '-z': ['-z'],
  x: ['+x', '-x'],
  z: ['+z', '-z'],
  all: ['+x', '-x', '+z', '-z'],
};

export const GLASS = 0x334152;
export const LAMPLIGHT = 0xffcf7a;
const LAMPLIGHT_GLOW = 2.2;
/** Distance between surfaces one in front of the other; less than 0.01 flickers. */
const LAYER = 0.014;

/** An upright box that other things are attached to. `y` is its underside. */
export interface Body {
  w: number;
  h: number;
  d: number;
  x: number;
  y: number;
  z: number;
}

export interface PaneOptions {
  color?: number;
  frame?: number;
  lit?: boolean;
  /** Rounds the top. */
  arched?: boolean;
}

export interface GridOptions extends PaneOptions {
  /** Middle of the lowest row above the body's underside. */
  y: number;
  /** Distance between rows. */
  dy?: number;
  /** Distance between columns; by default they fill the wall evenly. */
  dx?: number;
  x?: number;
  /** Leaves out windows, by column and row. */
  skip?: (column: number, row: number) => boolean;
  /** Lights this many windows out of four, and leaves the others dark. */
  litOfFour?: number;
  sill?: number;
}

export interface GableOptions {
  wall: number;
  roof: number;
  /** Which way the ridge runs. */
  axis?: 'x' | 'z';
  /** How far the roof reaches past the walls below its slopes, and past its gable ends. */
  eave?: number;
  over?: number;
  thick?: number;
}

/**
 * Builds a low-poly building out of coloured parts. +x is the front, y = 0 the ground. Windows and
 * doors are single quads just off the wall, which keeps detailed fronts cheap.
 */
export class Kit {
  public readonly parts: ColoredPart[] = [];
  private frame = new THREE.Matrix4();

  /** Draws in a frame that is moved and turned by quarter turns. */
  public within([x, y, z]: Vec3, turns: number, draw: () => void): void {
    const outer = this.frame;
    this.frame = outer
      .clone()
      .multiply(new THREE.Matrix4().makeTranslation(x, y, z))
      .multiply(new THREE.Matrix4().makeRotationY(turns * Math.PI * 0.5));
    draw();
    this.frame = outer;
  }

  /** Draws on walls of a body: x runs along the wall, y up from its underside, and z = 0 is the wall. */
  public on(body: Body, sides: Sides, draw: (width: number) => void): void {
    for (const side of SIDES[sides]) {
      const isAlongX = side === '+x' || side === '-x';
      this.within([body.x, body.y, body.z], TURNS[side], () => {
        this.within([0, 0, (isAlongX ? body.w : body.d) * 0.5], 0, () => draw(isAlongX ? body.d : body.w));
      });
    }
  }

  private add(geo: THREE.BufferGeometry, color: number, at: Vec3, rot: Vec3 = [0, 0, 0], glow = 1): void {
    geo.applyMatrix4(new THREE.Matrix4().makeRotationFromEuler(new THREE.Euler(...rot)));
    geo.translate(...at);
    geo.applyMatrix4(this.frame);
    this.parts.push({ geo, color, glow });
  }

  /**
   * Moves windows, doors, and signs out from the wall until nothing else lies in the same plane.
   * Call it when everything is drawn.
   */
  public separate(): void {
    const boxes = this.parts.map(({ geo }) => new THREE.Box3().setFromBufferAttribute(geo.attributes.position as THREE.BufferAttribute));
    this.parts.forEach(({ geo }, i) => {
      if (!isFlat(geo)) return;
      const box = boxes[i];
      const size = box.getSize(new THREE.Vector3());
      const axis = size.x < 1e-4 ? 'x' : size.z < 1e-4 ? 'z' : null;
      if (!axis) return;
      const other = axis === 'x' ? 'z' : 'x';
      const sign = Math.sign(new THREE.Vector3().fromBufferAttribute(geo.attributes.normal, 0)[axis]);
      const near = boxes
        .filter((b, k) => {
          if (k === i || (k > i && isFlat(this.parts[k].geo))) return false;
          const overlaps = (a: 'x' | 'y' | 'z') => Math.min(b.max[a], box.max[a]) - Math.max(b.min[a], box.min[a]) > 0.004;
          return overlaps(other) && overlaps('y');
        })
        .map((b) => (sign > 0 ? b.max[axis] : -b.min[axis]))
        .sort((a, b) => a - b);
      const from = box.min[axis] * sign;
      let plane = from;
      for (const face of near) if (Math.abs(face - plane) < LAYER - 1e-4) plane = face + LAYER;
      if (plane === from) return;
      const move = new THREE.Vector3();
      move[axis] = (plane - from) * sign;
      geo.translate(move.x, 0, move.z);
      box.translate(move);
    });
  }

  // --- Solids. `at` is the middle of the underside. ---

  public box(color: number, w: number, h: number, d: number, at: Vec3 = [0, 0, 0], rot?: Vec3): Body {
    const [x, y, z] = at;
    this.add(new THREE.BoxGeometry(w, h, d), color, [x, y + h * 0.5, z], rot);
    return { w, h, d, x, y, z };
  }

  /** Round post, drum, cone or tapered shaft. */
  public drum(color: number, r: number, h: number, at: Vec3, sides = 10, topR = r): void {
    this.add(new THREE.CylinderGeometry(topR, r, h, sides), color, [at[0], at[1] + h * 0.5, at[2]]);
  }

  /** Cylinder lying along x or z; `at` is its middle. */
  public pipe(color: number, r: number, length: number, at: Vec3, axis: 'x' | 'z', sides = 8): void {
    const rot: Vec3 = axis === 'x' ? [0, 0, Math.PI * 0.5] : [Math.PI * 0.5, 0, 0];
    this.add(new THREE.CylinderGeometry(r, r, length, sides), color, at, rot);
  }

  /** Bar through `middle` that leans out of the vertical by `lean`, in the direction `turn` (0 is +z). */
  public leaning(color: number, w: number, length: number, middle: Vec3, lean: number, turn: number): void {
    const geo = new THREE.BoxGeometry(w, length, w);
    geo.rotateX(lean);
    geo.rotateY(turn);
    this.add(geo, color, middle);
  }

  /** Heap of snow, or a patch of it on a roof that slopes by `tilt` towards +z. */
  public snow(r: number, h: number, at: Vec3, tilt = 0): void {
    const [x, y, z] = at;
    this.add(new THREE.CylinderGeometry(r * 0.7, r, h, 7), 0xf7fbff, [x, y, z], [tilt, 0, 0]);
  }

  /** Half a sphere, stretched to height `h`. */
  public dome(color: number, r: number, h: number, at: Vec3, sides = 12): void {
    const arc = Array.from({ length: 6 }, (_, i) => {
      const a = (i / 5) * Math.PI * 0.5;
      return [Math.cos(a) * r, Math.sin(a) * h] as const;
    });
    arc[5] = [0, h];
    this.lathe(color, arc, at, sides);
  }

  /**
   * Body of revolution through `[radius, height]` points, such as an onion dome.
   * Closed at both ends, because shadows are drawn from the far sides of solids.
   */
  public lathe(color: number, points: readonly (readonly [number, number])[], at: Vec3, sides = 10): void {
    const outline = points.map(([r, y]) => new THREE.Vector2(r, y));
    const [first, last] = [outline[0], outline[outline.length - 1]];
    if (first.x > 0) outline.unshift(new THREE.Vector2(0, first.y));
    if (last.x > 0) outline.push(new THREE.Vector2(0, last.y));
    this.add(new THREE.LatheGeometry(outline, sides), color, at);
  }

  /** Box whose top has another size: hipped and mansard roofs, pyramids, battered walls. */
  public taper(color: number, [w, d]: readonly [number, number], [tw, td]: readonly [number, number], h: number, at: Vec3): void {
    const ring = (hw: number, hd: number, y: number) => [
      [-hw, y, -hd],
      [-hw, y, hd],
      [hw, y, hd],
      [hw, y, -hd],
    ];
    const low = ring(w * 0.5, d * 0.5, 0);
    const top = ring(tw * 0.5, td * 0.5, h);
    const tris: number[][] = [];
    for (let i = 0; i < 4; i++) {
      const j = (i + 1) % 4;
      tris.push(low[i], low[j], top[j], low[i], top[j], top[i]);
    }
    tris.push(top[0], top[1], top[2], top[0], top[2], top[3], low[0], low[2], low[1], low[0], low[3], low[2]);
    this.add(triangles(tris), color, at);
  }

  /** Convex outline of `[across, up]` points, drawn out along x or z. */
  public extrude(color: number, outline: readonly (readonly [number, number])[], length: number, at: Vec3, axis: 'x' | 'z' = 'x'): void {
    let area = 0;
    outline.forEach(([a, b], i) => {
      const [c, d] = outline[(i + 1) % outline.length];
      area += a * d - c * b;
    });
    const ring = area > 0 ? outline : [...outline].reverse();
    const l = length * 0.5;
    const front = ring.map(([a, y]) => [a, y, l]);
    const back = ring.map(([a, y]) => [a, y, -l]);
    const tris: number[][] = [];
    for (let i = 1; i + 1 < ring.length; i++) {
      tris.push(front[0], front[i], front[i + 1], back[0], back[i + 1], back[i]);
    }
    for (let i = 0; i < ring.length; i++) {
      const j = (i + 1) % ring.length;
      tris.push(back[i], back[j], front[j], back[i], front[j], front[i]);
    }
    this.add(triangles(tris), color, at, axis === 'x' ? [0, Math.PI * 0.5, 0] : undefined);
  }

  /** Roof covering of even thickness along a line of `[across, up]` points. */
  public shell(color: number, line: Line, thick: number, length: number, at: Vec3, axis: 'x' | 'z' = 'x'): void {
    this.layer(color, line, line.map(([a, y]) => [a, y + thick] as const), length, at, axis);
  }

  /** One solid between two lines with the same number of points. Separate slabs would show their ends along the ridge. */
  private layer(color: number, inner: Line, outer: Line, length: number, at: Vec3, axis: 'x' | 'z'): void {
    const isLeftToRight = inner[inner.length - 1][0] > inner[0][0];
    const [low, high] = isLeftToRight ? [inner, outer] : [[...inner].reverse(), [...outer].reverse()];
    const point = ([a, y]: readonly [number, number], end: 1 | -1) => [a, y, end * length * 0.5];
    const tris: number[][] = [];
    const quad = (a: number[], b: number[], c: number[], d: number[]) => tris.push(a, b, c, a, c, d);
    const last = low.length - 1;
    for (let i = 0; i < last; i++) {
      const j = i + 1;
      quad(point(low[i], 1), point(low[j], 1), point(high[j], 1), point(high[i], 1));
      quad(point(low[j], -1), point(low[i], -1), point(high[i], -1), point(high[j], -1));
      quad(point(high[i], 1), point(high[j], 1), point(high[j], -1), point(high[i], -1));
      quad(point(low[i], -1), point(low[j], -1), point(low[j], 1), point(low[i], 1));
    }
    quad(point(low[0], -1), point(low[0], 1), point(high[0], 1), point(high[0], -1));
    quad(point(low[last], 1), point(low[last], -1), point(high[last], -1), point(high[last], 1));
    this.add(triangles(tris), color, at, axis === 'x' ? [0, Math.PI * 0.5, 0] : undefined);
  }

  // --- Roofs. `at` is the middle of the wall top. ---

  /**
   * Pitched roof with solid gable ends over a room `length` along the ridge and `span` across. The
   * camera sees the far slope edge-on, as a dotted line, if `rise` is 1 to 1.16 times half of `span`.
   */
  public gable(length: number, span: number, rise: number, at: Vec3, options: GableOptions): void {
    const { wall, roof, axis = 'x', eave = 0.18, over = 0.16, thick = 0.13 } = options;
    const half = span * 0.5;
    const drop = (eave * rise) / half;
    this.extrude(wall, [[-half, 0], [half, 0], [0, rise]], length, at, axis);
    this.shell(roof, [[-half - eave, -drop], [0, rise], [half + eave, -drop]], thick, length + over * 2, at, axis);
  }

  /** Barn roof with a steep lower and a shallow upper slope. */
  public gambrel(length: number, span: number, rise: number, at: Vec3, options: GableOptions): void {
    const { wall, roof, axis = 'x', eave = 0.12, over = 0.16, thick = 0.12 } = options;
    const half = span * 0.5;
    const [knee, kneeY] = [half * 0.66, rise * 0.62];
    this.extrude(wall, [[-half, 0], [half, 0], [knee, kneeY], [0, rise], [-knee, kneeY]], length, at, axis);
    this.shell(
      roof,
      [[-half - eave, -0.1], [-knee, kneeY], [0, rise], [knee, kneeY], [half + eave, -0.1]],
      thick,
      length + over * 2,
      at,
      axis
    );
  }

  /** Hipped roof; the ridge runs along the longer side. */
  public hip(color: number, w: number, d: number, rise: number, at: Vec3, eave = 0.18): void {
    const [x, y, z] = at;
    const [bw, bd] = [w + eave * 2, d + eave * 2];
    this.box(color, bw, 0.1, bd, [x, y - 0.02, z]);
    this.taper(color, [bw, bd], [Math.max(0.02, bw - bd), Math.max(0.02, bd - bw)], rise, [x, y + 0.08, z]);
  }

  /** Half-round covering of even thickness outside an arc. */
  public arc(color: number, span: number, rise: number, thick: number, length: number, at: Vec3, axis: 'x' | 'z' = 'x', steps = 8): void {
    this.layer(color, arcPoints(span, rise, steps), arcPoints(span + thick * 2, rise + thick, steps), length, at, axis);
  }

  /** Half-round vault with a solid front and back. */
  public vault(length: number, span: number, rise: number, at: Vec3, wall: number, roof: number, axis: 'x' | 'z' = 'x', steps = 8): void {
    this.extrude(wall, arcPoints(span, rise, steps), length, at, axis);
    this.arc(roof, span, rise, 0.06, length + 0.12, at, axis, steps);
  }

  /** Flat roof behind a low wall on top of a body. */
  public parapet(body: Body, wall: number, deck: number, h = 0.18, t = 0.12): void {
    const { w, d, x, z } = body;
    const y = body.y + body.h;
    this.box(deck, w - t, 0.05, d - t, [x, y, z]);
    for (const s of [-1, 1]) {
      this.box(wall, w, h, t, [x, y, z + s * (d - t) * 0.5]);
      this.box(wall, t, h, d - t * 2, [x + s * (w - t) * 0.5, y, z]);
    }
  }

  /** Course of masonry that stands out from a body all around. `y` is above its underside. */
  public band(body: Body, color: number, y: number, h = 0.1, out = 0.05): void {
    this.box(color, body.w + out * 2, h, body.d + out * 2, [body.x, body.y + y, body.z]);
  }

  // --- On walls; see `on`. ---

  /** A window, door or panel; `y` is its middle. */
  public pane(w: number, h: number, x: number, y: number, options: PaneOptions = {}): void {
    const { color = GLASS, frame, lit = false, arched = false } = options;
    const draw = (pw: number, ph: number, z: number, c: number, glow: number) => {
      this.add(arched ? archPane(pw, ph) : new THREE.PlaneGeometry(pw, ph), c, [x, y, z], undefined, glow);
    };
    if (frame !== undefined) draw(w + 0.1, h + 0.1, 0.018, frame, 1);
    draw(w, h, 0.034, lit ? LAMPLIGHT : color, lit ? LAMPLIGHT_GLOW : 1);
  }

  /** Rows of windows centred on the wall. */
  public windows(width: number, cols: number, rows: number, w: number, h: number, options: GridOptions): void {
    const { y, dy = 0.8, dx = width / cols, x = 0, litOfFour, sill } = options;
    for (let r = 0; r < rows; r++) {
      for (let c = 0; c < cols; c++) {
        if (options.skip?.(c, r)) continue;
        const lit = litOfFour === undefined ? options.lit : (c * 7 + r * 5 + c * r) % 4 < litOfFour;
        const px = x + (c - (cols - 1) * 0.5) * dx;
        this.pane(w, h, px, y + r * dy, { ...options, lit });
        if (sill !== undefined) this.box(sill, w + 0.12, 0.06, 0.1, [px, y + r * dy - h * 0.5 - 0.08, 0.05]);
      }
    }
  }

  public door(w: number, h: number, x: number, color: number, frame?: number, arched = false): void {
    this.pane(w, h, x, h * 0.5 + 0.02, { color, frame, arched });
  }

  /** Sloping cloth or sheet roof; `y` is where it meets the wall. */
  public awning(color: number, w: number, depth: number, x: number, y: number, drop = 0.18): void {
    this.extrude(color, [[0, y], [depth, y - drop], [depth, y - drop + 0.06], [0, y + 0.06]].map(([a, b]) => [-a, b] as const), w, [x, 0, 0], 'x');
  }

  /**
   * Slab with a railing on its three open sides; `y` is the slab. At a `joined` end (-1 is left) it
   * runs on around an inner corner into another balcony.
   */
  public balcony(slab: number, rail: number, w: number, depth: number, x: number, y: number, h = 0.3, joined: readonly number[] = []): void {
    this.box(slab, w, 0.07, depth, [x, y, depth * 0.5]);
    const [left, right] = [-1, 1].map((s) => (joined.includes(s) ? depth - 0.05 : 0));
    this.box(rail, w - left - right, h, 0.05, [x + (left - right) * 0.5, y + 0.07, depth - 0.025]);
    for (const s of [-1, 1]) if (!joined.includes(s)) this.box(rail, 0.05, h, depth - 0.05, [x + s * (w * 0.5 - 0.025), y + 0.07, depth * 0.5 - 0.025]);
  }

  /** Row of round arches in front of a wall, with `n` openings of dark shade between piers. */
  public arcade(wall: number, shade: number, width: number, n: number, h: number, depth: number, y = 0): void {
    const pitch = width / n;
    this.box(wall, width, h, depth, [0, y, depth * 0.5]);
    this.within([0, y, depth], 0, () => {
      for (let i = 0; i < n; i++) {
        const w = pitch * 0.62;
        const tall = Math.max(0.1, h * 0.82 - w * 0.5);
        this.pane(w, tall, (i - (n - 1) * 0.5) * pitch, tall * 0.5, { color: shade, arched: true });
      }
    });
  }

  // --- Things on roofs and in yards ---

  public chimney(color: number, h: number, at: Vec3, w = 0.3): void {
    this.box(color, w, h, w, at);
    this.box(0x4d4742, w + 0.08, 0.07, w + 0.08, [at[0], at[1] + h, at[2]]);
  }

  public aircon(at: Vec3, w = 0.55): void {
    // Reaches below `at`, so that it stands on whatever roof covering is there
    this.box(0x8d979f, w, 0.4, w * 0.85, [at[0], at[1] - 0.1, at[2]]);
    this.drum(0x4b545c, w * 0.3, 0.04, [at[0], at[1] + 0.3, at[2]], 8);
  }

  public waterTank(color: number, at: Vec3, r = 0.24): void {
    this.drum(color, r, r * 1.7 + 0.14, [at[0], at[1] - 0.06, at[2]], 8);
    this.drum(color, r, r * 0.35, [at[0], at[1] + 0.08 + r * 1.7, at[2]], 8, r * 0.3);
  }

  public dish(at: Vec3, r = 0.2): void {
    this.box(0x6b747c, 0.05, 0.2, 0.05, at);
    this.add(new THREE.CylinderGeometry(r, r * 0.3, 0.09, 8), 0xe4e6e6, [at[0], at[1] + 0.28, at[2]], [0.75, 0.6, 0]);
  }

  /** `at` is on the ground; the car points along x, or z when turned. */
  public car(color: number, at: Vec3, turns = 0): void {
    this.within(at, turns, () => {
      this.box(0x20242a, 1.16, 0.17, 0.52);
      this.box(color, 1.24, 0.2, 0.56, [0, 0.14, 0]);
      this.taper(0x2c3947, [0.78, 0.52], [0.52, 0.44], 0.18, [-0.06, 0.34, 0]);
      this.box(color, 0.5, 0.03, 0.44, [-0.06, 0.52, 0]);
    });
  }

  public palm(at: Vec3, h = 1.3): void {
    const [x, y, z] = at;
    this.drum(0x8a6a45, 0.08, h, at, 5, 0.05);
    for (let i = 0; i < 6; i++) {
      const a = (i / 6) * Math.PI * 2;
      const leaf = new THREE.ConeGeometry(0.13, 0.72, 3);
      leaf.scale(1, 1, 0.35);
      leaf.rotateZ(-Math.PI * 0.62);
      leaf.translate(0.3, -0.08, 0);
      leaf.rotateY(a);
      this.add(leaf, i % 2 ? 0x5f8a3c : 0x4d7833, [x, y + h, z]);
    }
  }

  public bush(color: number, r: number, at: Vec3): void {
    this.add(new THREE.IcosahedronGeometry(r, 0), color, [at[0], at[1] + r * 0.7, at[2]]);
  }

  /** Christian cross on a roof or tower. */
  public cross(color: number, h: number, at: Vec3): void {
    this.box(color, 0.07, h, 0.07, at);
    this.box(color, 0.07, 0.07, h * 0.55, [at[0], at[1] + h * 0.6, at[2]]);
  }
}

function arcPoints(span: number, rise: number, steps: number): [number, number][] {
  return Array.from({ length: steps + 1 }, (_, i) => {
    const a = Math.PI * (1 - i / steps);
    return [Math.cos(a) * span * 0.5, Math.sin(a) * rise];
  });
}

function isFlat(geo: THREE.BufferGeometry): boolean {
  return geo.type === 'PlaneGeometry';
}

/** Upright rectangle with half a disc on top. */
function archPane(w: number, h: number): THREE.BufferGeometry {
  const ring = [[-w / 2, -h / 2], [w / 2, -h / 2]];
  for (let i = 0; i <= 6; i++) {
    const a = (i / 6) * Math.PI;
    ring.push([Math.cos(a) * w * 0.5, h / 2 + Math.sin(a) * w * 0.5]);
  }
  const geo = triangles(ring.slice(1, -1).flatMap(([x, y], i) => [[...ring[0], 0], [x, y, 0], [...ring[i + 2], 0]]));
  geo.computeVertexNormals();
  return Object.assign(geo, { type: 'PlaneGeometry' });
}

function triangles(points: number[][]): THREE.BufferGeometry {
  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.BufferAttribute(new Float32Array(points.flat()), 3));
  return geo;
}
