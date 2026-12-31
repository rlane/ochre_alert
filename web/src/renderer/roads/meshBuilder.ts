import * as THREE from 'three';
import type { Vec2 } from './geom2d';

export type Rgb = readonly [number, number, number];

export interface Vertex {
  x: number;
  y: number;
  z: number;
  u: number;
  v: number;
  alpha: number;
}

/** The side from which a face is visible: from above, or from a horizontal direction. */
export type Facing = 'up' | Vec2;

const WHITE: Rgb = [1, 1, 1];

/** `u` and `v` only matter for materials that have a texture. */
export const vertex = (at: Vec2, y: number, u = 0, v = 0, alpha = 1): Vertex => ({
  x: at.x,
  y,
  z: at.z,
  u,
  v,
  alpha,
});

export interface MeshBounds {
  readonly maxX: number;
  readonly maxZ: number;
}

/** Collects flat-shaded triangles for one mesh. */
export class MeshBuilder {
  private readonly positions: number[] = [];
  private readonly normals: number[] = [];
  private readonly uvs: number[] = [];
  private readonly colors: number[] = [];

  /** `withAlpha`: whether the vertices' alpha is used. `bounds`: optional [0..maxX]×[0..maxZ] clip. */
  constructor(
    private readonly withAlpha = false,
    private readonly bounds?: MeshBounds
  ) {}

  /** The order of the corners doesn't matter. */
  public triangle(a: Vertex, b: Vertex, c: Vertex, color: Rgb = WHITE, facing: Facing = 'up'): void {
    const normal = normalOf(a, b, c);
    if (isTowards(normal, facing)) this.push([a, b, c], normal, color);
    else this.push([a, c, b], { x: -normal.x, y: -normal.y, z: -normal.z }, color);
  }

  /** The corners are given in either direction around the quad. */
  public quad(
    a: Vertex,
    b: Vertex,
    c: Vertex,
    d: Vertex,
    color: Rgb = WHITE,
    facing: Facing = 'up'
  ): void {
    // The first triangle decides for both: the second one can have no area.
    const isForward = isTowards(normalOf(a, b, c), facing);
    const [second, last] = isForward ? [b, d] : [d, b];
    this.push([a, second, c], normalOf(a, second, c), color);
    this.push([a, c, last], normalOf(a, c, last), color);
  }

  /** Null if nothing was added. */
  public build(): THREE.BufferGeometry | null {
    if (this.positions.length === 0) return null;
    const geometry = new THREE.BufferGeometry();
    const add = (name: string, values: number[], size: number) =>
      geometry.setAttribute(name, new THREE.Float32BufferAttribute(values, size));
    add('position', this.positions, 3);
    add('normal', this.normals, 3);
    add('uv', this.uvs, 2);
    add('color', this.colors, this.withAlpha ? 4 : 3);
    return geometry;
  }

  private push(corners: Vertex[], normal: THREE.Vector3Like, color: Rgb): void {
    const bounds = this.bounds;
    if (bounds && corners.some((v) => v.x < 0 || v.x > bounds.maxX || v.z < 0 || v.z > bounds.maxZ)) {
      const clipped = clipTriangleToBounds(corners, bounds);
      for (let i = 1; i + 1 < clipped.length; i++) {
        this.emit([clipped[0], clipped[i], clipped[i + 1]], normal, color);
      }
      return;
    }
    this.emit(corners, normal, color);
  }

  private emit(corners: Vertex[], normal: THREE.Vector3Like, color: Rgb): void {
    for (const { x, y, z, u, v, alpha } of corners) {
      this.positions.push(x, y, z);
      this.normals.push(normal.x, normal.y, normal.z);
      this.uvs.push(u, v);
      this.colors.push(...color);
      if (this.withAlpha) this.colors.push(alpha);
    }
  }
}

function lerpVertex(a: Vertex, b: Vertex, t: number): Vertex {
  return {
    x: a.x + (b.x - a.x) * t,
    y: a.y + (b.y - a.y) * t,
    z: a.z + (b.z - a.z) * t,
    u: a.u + (b.u - a.u) * t,
    v: a.v + (b.v - a.v) * t,
    alpha: a.alpha + (b.alpha - a.alpha) * t,
  };
}

function clipPolygonPlane(poly: Vertex[], signedDist: (v: Vertex) => number): Vertex[] {
  if (poly.length === 0) return [];
  const out: Vertex[] = [];
  for (let i = 0; i < poly.length; i++) {
    const a = poly[i];
    const b = poly[(i + 1) % poly.length];
    const da = signedDist(a);
    const db = signedDist(b);
    const inA = da >= 0;
    const inB = db >= 0;
    if (inA) out.push(a);
    if (inA !== inB) {
      const denom = da - db;
      const t = Math.abs(denom) > 1e-9 ? Math.max(0, Math.min(1, da / denom)) : 0;
      out.push(lerpVertex(a, b, t));
    }
  }
  return out;
}

function clipTriangleToBounds(tri: Vertex[], bounds: MeshBounds): Vertex[] {
  let poly = tri;
  poly = clipPolygonPlane(poly, (v) => v.x);
  poly = clipPolygonPlane(poly, (v) => bounds.maxX - v.x);
  poly = clipPolygonPlane(poly, (v) => v.z);
  poly = clipPolygonPlane(poly, (v) => bounds.maxZ - v.z);
  return poly;
}

function normalOf(a: Vertex, b: Vertex, c: Vertex): THREE.Vector3Like {
  const e1 = { x: b.x - a.x, y: b.y - a.y, z: b.z - a.z };
  const e2 = { x: c.x - a.x, y: c.y - a.y, z: c.z - a.z };
  const x = e1.y * e2.z - e1.z * e2.y;
  const y = e1.z * e2.x - e1.x * e2.z;
  const z = e1.x * e2.y - e1.y * e2.x;
  const length = Math.hypot(x, y, z) || 1;
  return { x: x / length, y: y / length, z: z / length };
}

const isTowards = (normal: THREE.Vector3Like, facing: Facing): boolean =>
  (facing === 'up' ? normal.y : normal.x * facing.x + normal.z * facing.z) >= 0;
