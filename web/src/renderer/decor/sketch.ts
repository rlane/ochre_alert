// What the map decorations are drawn with: solids from the building kit, a few natural shapes,
// and soft-edged patches that lie on the ground.
import * as THREE from 'three';
import { Kit, type Vec3 } from '../civilian/kit';

/** Tiles in a foot: the hull of the Tank is 1.16 tiles long, and a real one about 26 feet. */
export const FT = 1.16 / 26;

export type DecorBiome = 'alpine' | 'farmland' | 'desert' | 'industrial' | 'tropical';
/** Ground cover is flat; a scene is made of several things and is rare. */
export type DecorLayer = 'ground' | 'low' | 'tall' | 'scene';

/** What is close to a place. */
export type Near = 'open' | 'forest' | 'road' | 'house' | 'field' | 'grain' | 'village' | 'hill' | 'water';

/**
 * Kinds of spots that a design is made for: where dirt roads fork, at street corners, beside squares
 * or certain buildings, along brick streets, dirt tracks or the edges of fields, at a corner of a
 * field, and between a road and a field.
 */
export type Spots = 'fork' | 'corner' | 'square' | 'building' | 'street' | 'track' | 'field' | 'fieldCorner' | 'fieldRoad';

export interface DecorDesign {
  id: string;
  /** Variants sharing a family count as the same kind for spacing and caps. */
  family?: string;
  name: string;
  layer: DecorLayer;
  /** Falls over in one piece when a tank hits its trunk. */
  isTree?: boolean;
  /** Half of the ellipse of free ground that it needs, along x and z, in tiles. */
  halfSize: readonly [number, number];
  /** These spots are filled first. */
  spots?: readonly Spots[];
  /** Civilian designs, or `oil-derrick`, beside which it may stand. */
  beside?: readonly string[];
  /** How many of the buildings in `beside` get one, from 0 to 1. */
  share?: number;
  /** It is also scattered where any of these is close by. */
  near: readonly Near[];
  /** Much denser close to these than elsewhere. */
  favours?: readonly Near[];
  /** Grows in groups, with wide gaps between them. */
  isGrouped?: boolean;
  /** How often it is chosen, relative to others that fit there. */
  weight: number;
  /** How many a map gets at most. */
  most?: number;
  /** Turned to the camera, more or less, or along the nearest road or field; by default at random. */
  turn?: 'fixed' | 'road' | 'field';
  draw(s: Sketch): void;
}

/** Triangles on the ground: `[x, z, alpha]` for each corner. */
export interface Patch {
  color: number;
  corners: [number, number, number][];
}

export function random(seed: number): number {
  let h = Math.imul(seed ^ 0x5bd1e995, 374761393);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

export class Sketch extends Kit {
  public readonly patches: Patch[] = [];
  /** Parts that are lit like the ground below them, or else thin blades would look black. */
  public readonly blades = new Set<THREE.BufferGeometry>();

  private put(geo: THREE.BufferGeometry, color: number): void {
    this.parts.push({ geo, color });
  }

  /** Draws something at another size, place and direction. */
  public copy(scale: number, [x, z]: readonly [number, number], turn: number, draw: () => void): void {
    const [parts, patches] = [this.parts.length, this.patches.length];
    draw();
    const m = new THREE.Matrix4().makeRotationY(turn).scale(new THREE.Vector3(scale, scale, scale)).setPosition(x, 0, z);
    for (const { geo } of this.parts.slice(parts)) geo.applyMatrix4(m);
    const [c, s] = [Math.cos(turn) * scale, Math.sin(turn) * scale];
    for (const patch of this.patches.slice(patches)) patch.corners = patch.corners.map(([px, pz, a]) => [x + px * c + pz * s, z - px * s + pz * c, a]);
  }

  /** Thin hard line on the ground, for cracks. */
  public cracks(color: number, lines: readonly (readonly [number, number, number, number])[], width: number, alpha: number): void {
    this.patches.push({
      color,
      corners: lines.flatMap(([ax, az, bx, bz]) => {
        const l = Math.hypot(bx - ax, bz - az) || 1;
        const [nx, nz] = [(-(bz - az) / l) * width * 0.5, ((bx - ax) / l) * width * 0.5];
        const [p, q, r, s] = [[ax + nx, az + nz, alpha], [bx + nx, bz + nz, alpha], [bx - nx, bz - nz, alpha], [ax - nx, az - nz, alpha]] as Patch['corners'];
        return [p, q, r, p, r, s];
      }),
    });
  }

  /** Fleck of colour that stands for a clump of small flowers. */
  public fleck(color: number, r: number, [x, y, z]: Vec3): void {
    const geo = new THREE.ConeGeometry(r, r * 0.7, 4, 1, true);
    geo.translate(x, y, z);
    this.blades.add(geo);
    this.put(geo, color);
  }

  /** Boulder, snow heap or leaf ball. `at` is on the ground; a third of the shape is below it. */
  public lump(color: number, [w, h, d]: Vec3, [x, y, z]: Vec3, turn = 0, round = false): void {
    const geo = round ? new THREE.IcosahedronGeometry(0.5, 1) : new THREE.DodecahedronGeometry(0.5, 0);
    geo.rotateX(turn * 1.7);
    geo.scale(w, h * 1.5, d);
    geo.rotateY(turn);
    geo.translate(x, y + h * 0.25, z);
    this.put(geo, color);
  }

  /** Small stone, fruit or snowball, which costs less than a lump. */
  public pebble(color: number, [w, h, d]: Vec3, [x, y, z]: Vec3, turn = 0): void {
    const geo = new THREE.IcosahedronGeometry(0.5, 0);
    geo.rotateX(turn * 1.7);
    geo.scale(w, h * 1.5, d);
    geo.rotateY(turn);
    geo.translate(x, y + h * 0.25, z);
    this.put(geo, color);
  }

  /** Round bar between two points. The ends of thin ones are open. */
  public limb(color: number, from: Vec3, to: Vec3, r: number, endR = r, sides = 6): void {
    const [a, b] = [new THREE.Vector3(...from), new THREE.Vector3(...to)];
    const along = b.clone().sub(a);
    const geo = new THREE.CylinderGeometry(endR, r, along.length(), sides, 1, Math.max(r, endR) < 0.03);
    geo.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), along.normalize()));
    geo.translate(...a.add(b).multiplyScalar(0.5).toArray());
    this.put(geo, color);
  }

  /** Board between two points, `w` across and `t` thick. */
  public plank(color: number, from: Vec3, to: Vec3, w: number, t = 0.05): void {
    const [a, b] = [new THREE.Vector3(...from), new THREE.Vector3(...to)];
    const along = b.clone().sub(a);
    const geo = new THREE.BoxGeometry(along.length(), w, t);
    geo.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(1, 0, 0), along.normalize()));
    geo.translate(...a.add(b).multiplyScalar(0.5).toArray());
    this.put(geo, color);
  }

  /** Blades of grass that lean outwards. */
  public tuft(color: number, h: number, [x, y, z]: Vec3, blades = 5, seed = 1): void {
    for (let i = 0; i < blades; i++) {
      const a = (i / blades) * 6.28 + random(seed + i);
      const tall = h * (0.7 + random(seed * 7 + i) * 0.5);
      const geo = new THREE.ConeGeometry(h * 0.12, tall, 3, 1, true);
      geo.translate(0, tall * 0.5, 0);
      geo.rotateZ(-0.45);
      geo.rotateY(a);
      geo.translate(x, y - 0.01, z);
      this.blades.add(geo);
      this.put(geo, color);
    }
  }

  /** Cone in eight wedges of alternating colours. `at` is the middle of its rim. */
  public parasol([x, y, z]: Vec3, r: number, h: number, colors: readonly [number, number]): void {
    for (let i = 0; i < 8; i++) {
      const rim = [i, i + 1].map((k) => [Math.cos((k / 8) * Math.PI * 2) * r, 0, Math.sin((k / 8) * Math.PI * 2) * r]);
      const [top, low] = [[0, h, 0], [0, h - 0.06, 0]];
      const [a, b] = rim;
      const tris = [top, b, a, low, a, b, top, a, low, top, low, b, a, b, a].slice(0, 12);
      const geo = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(tris.flat(), 3));
      geo.translate(x, y, z);
      this.put(geo, colors[i % 2]);
    }
  }

  /** Irregular patch that is solid in the middle and fades out to nothing at its edge. */
  public patch(color: number, [rx, rz]: readonly [number, number], [x, z]: readonly [number, number] = [0, 0], alpha = 0.9, solid = 0.6, seed = 1, wobble = 0.3): void {
    const n = Math.max(rx, rz) < 1.4 ? 12 : 22;
    const rim = Array.from({ length: n }, (_, i) => 1 - wobble * random(seed * 31 + i));
    const at = (i: number, r: number): [number, number] => {
      const k = (rim[i % n] + rim[(i + 1) % n]) * 0.5 * r;
      const a = (i / n) * Math.PI * 2;
      return [x + Math.cos(a) * rx * k, z + Math.sin(a) * rz * k];
    };
    const rings: [number, number][] = [[0, alpha], [solid, alpha], [(1 + solid) / 2, alpha * 0.55], [1, 0]];
    const corners: Patch['corners'] = [];
    for (let k = 0; k + 1 < rings.length; k++) {
      const [[r0, a0], [r1, a1]] = [rings[k], rings[k + 1]];
      for (let i = 0; i < n; i++) {
        const [p, q, r, s] = [[...at(i, r0), a0], [...at(i + 1, r0), a0], [...at(i + 1, r1), a1], [...at(i, r1), a1]] as Patch['corners'];
        if (k > 0) corners.push(p, q, r);
        corners.push(p, r, s);
      }
    }
    this.patches.push({ color, corners });
  }

  /** Soft line on the ground, such as a rut. Fades at both ends. */
  public track(color: number, line: readonly (readonly [number, number])[], width: number, alpha = 0.8): void {
    const sides = line.map(([x, z], i) => {
      const [a, b] = [line[Math.max(0, i - 1)], line[Math.min(line.length - 1, i + 1)]];
      const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
      const [nx, nz] = [-(b[1] - a[1]) / l, (b[0] - a[0]) / l];
      const strength = i === 0 || i === line.length - 1 ? 0 : alpha;
      return [-0.5, -0.25, 0.25, 0.5].map((k): [number, number, number] => [x + nx * k * width, z + nz * k * width, Math.abs(k) === 0.5 ? 0 : strength]);
    });
    const corners: Patch['corners'] = [];
    for (let i = 0; i + 1 < sides.length; i++) {
      for (let k = 0; k < 3; k++) {
        const [p, q, r, s] = [sides[i][k], sides[i][k + 1], sides[i + 1][k + 1], sides[i + 1][k]];
        corners.push(p, q, r, p, r, s);
      }
    }
    this.patches.push({ color, corners });
  }
}

/** `n` points along a gently winding line of the given length through the origin. */
export function winding(length: number, bend: number, offset: number, n = 14): [number, number][] {
  return Array.from({ length: n }, (_, i) => {
    const t = i / (n - 1) - 0.5;
    const slope = Math.cos(t * Math.PI * 2) * bend * Math.PI * 2 / length;
    const l = Math.hypot(1, slope);
    return [t * length - (slope / l) * offset, Math.sin(t * Math.PI * 2) * bend + offset / l];
  });
}

/** Points spread evenly over a disc, without clumps. */
export function spread(n: number, r: number, seed = 1): [number, number, number][] {
  return Array.from({ length: n }, (_, i) => {
    const a = i * 2.4 + seed;
    const d = r * Math.sqrt((i + 0.4 + random(seed * 13 + i) * 0.4) / n);
    return [Math.cos(a) * d, Math.sin(a) * d, random(seed * 17 + i)];
  });
}
