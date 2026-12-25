import * as THREE from 'three';
import type { Patch } from './sketch';

/** Height of the ground at a point. */
export type Ground = (x: number, z: number) => number;
type Corner = readonly [x: number, z: number, alpha: number];

/** Longer edges are split, so that patches follow uneven ground. */
const MAX_EDGE = 1.5;
const LIFT = 0.03;
/** Between patches that lie on each other. */
const LAYER = 0.006;

/** The patches of a design, ready to be laid out many times. */
export interface FlatPatches {
  /** For each corner of the triangles: x, z, and lift above the ground. */
  corners: Float32Array;
  /** For each corner: red, green, blue, alpha. */
  colors: Uint8Array;
}

export function flatten(patches: readonly Patch[]): FlatPatches {
  const flat: number[] = [];
  const colors: number[] = [];
  patches.forEach(({ color, corners }, layer) => {
    const [r, g, b] = new THREE.Color(color).toArray().map((v) => Math.round(v * 255));
    const put = ([x, z, alpha]: Corner) => {
      flat.push(x, z, LIFT + layer * LAYER);
      colors.push(r, g, b, Math.round(alpha * 255));
    };
    for (let i = 0; i < corners.length; i += 3) {
      const [p, q, o] = [corners[i], corners[i + 1], corners[i + 2]];
      const up = (q[1] - p[1]) * (o[0] - p[0]) - (q[0] - p[0]) * (o[1] - p[1]);
      if (up > 0) split(p, q, o, put);
      else split(p, o, q, put);
    }
  });
  return { corners: new Float32Array(flat), colors: new Uint8Array(colors) };
}

/** Collects patches and lays them on the ground. */
export class PatchMesh {
  private readonly placed: { patches: FlatPatches; x: number; z: number; angle: number; scale: number }[] = [];

  constructor(private readonly ground: Ground) {}

  public add(patches: FlatPatches, x: number, z: number, angle: number, scale: number): void {
    this.placed.push({ patches, x, z, angle, scale });
  }

  /** Null if there are no patches. */
  public build(material: THREE.Material): THREE.Mesh | null {
    const count = this.placed.reduce((sum, { patches }) => sum + patches.corners.length / 3, 0);
    if (count === 0) return null;
    const positions = new Float32Array(count * 3);
    const colors = new Uint8Array(count * 4);
    const normals = new Int8Array(count * 3);
    let start = 0;
    for (const { patches, x, z, angle, scale } of this.placed) {
      const [c, s] = [Math.cos(angle) * scale, Math.sin(angle) * scale];
      const { corners } = patches;
      for (let i = 0; i < corners.length; i += 3) {
        const wx = x + corners[i] * c + corners[i + 1] * s;
        const wz = z - corners[i] * s + corners[i + 1] * c;
        positions[start + i] = wx;
        positions[start + i + 1] = this.ground(wx, wz) + corners[i + 2];
        positions[start + i + 2] = wz;
        normals[start + i + 1] = 127;
      }
      colors.set(patches.colors, (start / 3) * 4);
      start += corners.length;
    }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(positions, 3));
    geo.setAttribute('color', new THREE.BufferAttribute(colors, 4, true));
    geo.setAttribute('normal', new THREE.BufferAttribute(normals, 3, true));
    const mesh = new THREE.Mesh(geo, material);
    mesh.receiveShadow = true;
    return mesh;
  }
}

/** For materials of patches; other options come on top. */
export const PATCH_MATERIAL: THREE.MeshLambertMaterialParameters = {
  vertexColors: true,
  transparent: true,
  depthWrite: false,
  polygonOffset: true,
  polygonOffsetFactor: -2,
  polygonOffsetUnits: -2,
};

/** Halves the longest edge until all are short. Neighbours split a shared edge at the same point. */
function split(a: Corner, b: Corner, c: Corner, put: (corner: Corner) => void): void {
  const length = (p: Corner, q: Corner) => Math.hypot(p[0] - q[0], p[1] - q[1]);
  const [ab, bc, ca] = [length(a, b), length(b, c), length(c, a)];
  const longest = Math.max(ab, bc, ca);
  if (longest <= MAX_EDGE) {
    put(a);
    put(b);
    put(c);
    return;
  }
  if (longest === bc) return split(b, c, a, put);
  if (longest === ca) return split(c, a, b, put);
  const middle: Corner = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2];
  split(a, middle, c, put);
  split(middle, b, c, put);
}
