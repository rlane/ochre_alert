// Finds defects of a model that are easy to miss in one picture: surfaces that flicker, holes in
// shadows, and parts that float. Used by the tests and by `tools/building-study`.
import * as THREE from 'three';
import type { BiomePalette } from '../biomes';
import type { BuildingDesign } from './design';
import { buildDesign, drawDesign } from './index';
import type { Kit } from './kit';

/** Surfaces of different colours closer than this flicker when the game is zoomed out. */
const MIN_SEPARATION = 0.01;
/** Overlaps smaller than this, in square tiles, are less than a pixel. */
const MIN_OVERLAP = 0.0015;
/** Distance between the points where shadows are tested. */
const SAMPLE = 0.11;

const VIEW = new THREE.Vector3(1, Math.SQRT2 * 0.82, 1).normalize();
/** Towards the sun, as in `lighting.ts`. */
const SUN = new THREE.Vector3(-64, 96, -42).normalize();
/** Buildings are drawn in four directions, so each has four suns and four cameras. */
const turned = (v: THREE.Vector3) => [0, 1, 2, 3].map((i) => v.clone().applyAxisAngle(THREE.Object3D.DEFAULT_UP, (i * Math.PI) / 2));
const VIEWS = turned(VIEW);
const SUNS = turned(SUN);

interface Tri {
  a: THREE.Vector3;
  b: THREE.Vector3;
  c: THREE.Vector3;
  n: THREE.Vector3;
  part: number;
  color: string;
  area: number;
}

export interface Defect {
  kind: 'flicker' | 'collision' | 'open part' | 'shadow gap' | 'floating part';
  /** Square tiles, or number of open edges or parts. */
  amount: number;
  parts: number[];
  at: [number, number, number];
  detail: string;
}

/** Whether any camera sees a point of a surface, past things closer than `ignore`. */
type IsSeen = (p: THREE.Vector3, normal: THREE.Vector3, ignore?: number) => boolean;

/** Numbers per triangle in a `RayGrid`: three edges and the depth, each as `x * u + y * v + z`. */
const STRIDE = 12;

/** Looks up triangles along one direction, by the squares they cover seen from there. */
class RayGrid {
  private readonly cells = new Map<number, number[]>();
  private readonly u = new THREE.Vector3();
  private readonly v = new THREE.Vector3();
  private readonly planes: Float64Array;

  constructor(private readonly tris: readonly Tri[], private readonly dir: THREE.Vector3) {
    this.u.crossVectors(dir, THREE.Object3D.DEFAULT_UP).normalize();
    this.v.crossVectors(dir, this.u);
    this.planes = new Float64Array(tris.length * STRIDE);
    tris.forEach((t, index) => {
      const slope = t.n.dot(dir);
      if (Math.abs(slope) < 1e-6) return;
      const flat = [t.a, t.b, t.c].map((p) => [p.dot(this.u), p.dot(this.v)]);
      const twice = (flat[1][0] - flat[0][0]) * (flat[2][1] - flat[0][1]) - (flat[1][1] - flat[0][1]) * (flat[2][0] - flat[0][0]);
      const sign = Math.sign(twice);
      flat.forEach(([pu, pv], k) => {
        const [qu, qv] = flat[(k + 1) % 3];
        this.planes.set([(pv - qv) * sign, (qu - pu) * sign, (pu * qv - pv * qu) * sign], index * STRIDE + k * 3);
      });
      this.planes.set([-t.n.dot(this.u) / slope, -t.n.dot(this.v) / slope, t.n.dot(t.a) / slope], index * STRIDE + 9);
      const [us, vs] = [flat.map((p) => p[0]), flat.map((p) => p[1])];
      for (let i = cell(Math.min(...us)); i <= cell(Math.max(...us)); i++) {
        for (let j = cell(Math.min(...vs)); j <= cell(Math.max(...vs)); j++) {
          const list = this.cells.get(i * 4096 + j);
          if (list) list.push(index);
          else this.cells.set(i * 4096 + j, [index]);
        }
      }
    });
  }

  /** Calls `hit` with the distance to every triangle on the line through `p`, until it returns true. */
  public along(p: THREE.Vector3, hit: (distance: number, tri: Tri) => boolean): boolean {
    const [u, v] = [p.dot(this.u), p.dot(this.v)];
    const list = this.cells.get(cell(u) * 4096 + cell(v));
    if (!list) return false;
    const from = p.dot(this.dir);
    const e = this.planes;
    for (const index of list) {
      const k = index * STRIDE;
      if (e[k] * u + e[k + 1] * v + e[k + 2] < -1e-9) continue;
      if (e[k + 3] * u + e[k + 4] * v + e[k + 5] < -1e-9) continue;
      if (e[k + 6] * u + e[k + 7] * v + e[k + 8] < -1e-9) continue;
      if (hit(e[k + 9] * u + e[k + 10] * v + e[k + 11] - from, this.tris[index])) return true;
    }
    return false;
  }
}

const cell = (x: number) => Math.floor(x / 0.12) + 1024;

function contains({ a, b, c, n }: Tri, x: number, y: number, z: number): boolean {
  const side = (p: THREE.Vector3, q: THREE.Vector3) => {
    const [ex, ey, ez] = [q.x - p.x, q.y - p.y, q.z - p.z];
    const [dx, dy, dz] = [x - p.x, y - p.y, z - p.z];
    return (ey * dz - ez * dy) * n.x + (ez * dx - ex * dz) * n.y + (ex * dy - ey * dx) * n.z;
  };
  return side(a, b) >= -1e-7 && side(b, c) >= -1e-7 && side(c, a) >= -1e-7;
}

function trianglesOf(design: BuildingDesign, palette: BiomePalette): { tris: Tri[]; kit: Kit } {
  const kit = drawDesign(design);
  const { position, color } = buildDesign(design, palette).attributes;
  const tris: Tri[] = [];
  let i = 0;
  kit.parts.forEach(({ geo }, part) => {
    const end = i + (geo.index?.count ?? geo.attributes.position.count);
    for (; i < end; i += 3) {
      const [a, b, c] = [0, 1, 2].map((k) => new THREE.Vector3().fromBufferAttribute(position, i + k));
      const n = new THREE.Vector3().crossVectors(b.clone().sub(a), c.clone().sub(a));
      const area = n.length() / 2;
      if (area < 1e-6) continue;
      const rgb = [color.getX(i), color.getY(i), color.getZ(i)].map((v) => v.toFixed(2)).join();
      tris.push({ a, b, c, n: n.normalize(), part, color: rgb, area });
    }
  });
  return { tris, kit };
}

export function findDefects(design: BuildingDesign, palette: BiomePalette, shadowBias = 0): Defect[] {
  const { tris, kit } = trianglesOf(design, palette);
  const views = VIEWS.map((dir) => new RayGrid(tris, dir));
  const isSeen: IsSeen = (p, n, ignore = MIN_SEPARATION * 2) => {
    const eye = p.clone().addScaledVector(n, 0.002);
    return views.some((grid, i) => n.dot(VIEWS[i]) > 0.02 && !grid.along(eye, (s) => s > ignore));
  };
  return [...flicker(tris, isSeen), ...collisions(kit, isSeen), ...openParts(kit), ...shadowGaps(tris, kit, isSeen, shadowBias), ...floating(kit, tris)];
}

/** Same-facing surfaces of different colours, almost in one plane, that overlap where a camera sees them. */
function flicker(tris: Tri[], isSeen: IsSeen): Defect[] {
  const planes = new Map<string, Tri[]>();
  const round = (v: number) => Math.round(v * 200);
  for (const t of tris) {
    if (t.n.y < -0.5) continue;
    const key = [t.n.x, t.n.y, t.n.z].map(round).join();
    const list = planes.get(key);
    if (list) list.push(t);
    else planes.set(key, [t]);
  }
  const found = new Map<string, Defect>();
  for (const list of planes.values()) {
    const sorted = list.map((t) => ({ t, w: t.a.dot(t.n) })).sort((p, q) => p.w - q.w);
    sorted.forEach(({ t, w }, i) => {
      for (let j = i + 1; j < sorted.length && sorted[j].w - w < MIN_SEPARATION - 1e-5; j++) {
        const other = sorted[j].t;
        if (other.color === t.color) continue;
        const { area, middle } = overlap(t, other);
        if (area < 1e-5 || !isSeen(middle, t.n)) continue;
        const key = `${Math.min(t.part, other.part)}-${Math.max(t.part, other.part)}`;
        const defect = found.get(key);
        if (defect) defect.amount += area;
        else {
          found.set(key, {
            kind: 'flicker',
            amount: area,
            parts: [t.part, other.part],
            at: middle.toArray(),
            detail: `${(sorted[j].w - w).toFixed(4)} apart, facing ${t.n.toArray().map((v) => v.toFixed(1)).join()}`,
          });
        }
      }
    });
  }
  return [...found.values()].filter((d) => d.amount > MIN_OVERLAP);
}

/** Area that two triangles in nearly the same plane have in common, and its middle. */
function overlap(t: Tri, o: Tri): { area: number; middle: THREE.Vector3 } {
  const u = t.b.clone().sub(t.a).normalize();
  const v = new THREE.Vector3().crossVectors(t.n, u);
  const flat = (p: THREE.Vector3) => [p.clone().sub(t.a).dot(u), p.clone().sub(t.a).dot(v)];
  let shape = [o.a, o.b, o.c].map(flat);
  const edges = [t.a, t.b, t.c].map(flat);
  for (let i = 0; i < 3 && shape.length; i++) {
    const [p, q] = [edges[i], edges[(i + 1) % 3]];
    const side = ([x, y]: number[]) => (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]);
    shape = shape.flatMap((a, k) => {
      const b = shape[(k + 1) % shape.length];
      const [sa, sb] = [side(a), side(b)];
      const cut = sa >= 0 !== sb >= 0 ? [[a[0] + ((b[0] - a[0]) * sa) / (sa - sb), a[1] + ((b[1] - a[1]) * sa) / (sa - sb)]] : [];
      return sa >= 0 ? [a, ...cut] : cut;
    });
  }
  let area = 0;
  shape.forEach(([x, y], k) => {
    const [x2, y2] = shape[(k + 1) % shape.length];
    area += (x * y2 - x2 * y) / 2;
  });
  const n = Math.max(1, shape.length);
  const [mx, my] = [shape.reduce((s, p) => s + p[0], 0) / n, shape.reduce((s, p) => s + p[1], 0) / n];
  return { area: Math.abs(area), middle: t.a.clone().addScaledVector(u, mx).addScaledVector(v, my) };
}

/** Windows and doors that cut into each other instead of lying one inside the other. */
function collisions(kit: Kit, isSeen: IsSeen): Defect[] {
  const panes = kit.parts.flatMap(({ geo }, part) => {
    if (geo.type !== 'PlaneGeometry') return [];
    const box = new THREE.Box3().setFromBufferAttribute(geo.attributes.position as THREE.BufferAttribute);
    return [{ part, box: box.expandByScalar(0.06), n: new THREE.Vector3().fromBufferAttribute(geo.attributes.normal, 0) }];
  });
  return panes.flatMap((p, i) =>
    panes.slice(i + 1).flatMap((q): Defect[] => {
      if (p.n.dot(q.n) < 0.99 || !p.box.intersectsBox(q.box)) return [];
      const both = p.box.clone().intersect(q.box);
      const size = both.getSize(new THREE.Vector3()).subScalar(0.12);
      const across = Math.abs(p.n.x) > 0.5 ? size.z : size.x;
      const flat = (b: THREE.Box3) => b.clone().expandByVector(p.n.clone().set(Math.abs(p.n.x), Math.abs(p.n.y), Math.abs(p.n.z)));
      if (across < 0.01 || size.y < 0.01 || flat(p.box).containsBox(q.box) || flat(q.box).containsBox(p.box)) return [];
      const at = both.getCenter(new THREE.Vector3());
      if (!isSeen(at.clone().addScaledVector(p.n, 0.06), p.n)) return [];
      return [{ kind: 'collision', amount: across * size.y, parts: [p.part, q.part], at: at.toArray(), detail: '' }];
    })
  );
}

/** Solids with holes. Shadows are drawn from the far sides, so a missing side lets light through. */
function openParts(kit: Kit): Defect[] {
  return kit.parts.flatMap(({ geo }, part): Defect[] => {
    if (geo.type === 'PlaneGeometry') return [];
    const position = geo.attributes.position;
    const at = (i: number) => {
      const k = geo.index ? geo.index.getX(i) : i;
      return [position.getX(k), position.getY(k), position.getZ(k)].map((v) => Math.round(v * 2000)).join();
    };
    const edges = new Map<string, number>();
    for (let i = 0; i < (geo.index?.count ?? position.count); i += 3) {
      const ring = [at(i), at(i + 1), at(i + 2)];
      if (new Set(ring).size < 3) continue;
      ring.forEach((p, k) => {
        const q = ring[(k + 1) % 3];
        const [key, step] = p < q ? [`${p}|${q}`, 1] : [`${q}|${p}`, -1];
        edges.set(key, (edges.get(key) ?? 0) + step);
      });
    }
    const open = [...edges].filter(([, balance]) => balance !== 0);
    if (!open.length) return [];
    const [x, y, z] = open[0][0].split('|')[0].split(',').map((v) => Number(v) / 2000);
    return [{ kind: 'open part', amount: open.length, parts: [part], at: [x, y, z], detail: geo.type }];
  });
}

/** Places that the sun can't reach, but where the shadow map would let it through. */
function shadowGaps(tris: Tri[], kit: Kit, isSeen: IsSeen, bias: number): Defect[] {
  const ground: Tri[] = [
    [new THREE.Vector3(-7, 0, -7), new THREE.Vector3(-7, 0, 7), new THREE.Vector3(7, 0, 7)],
    [new THREE.Vector3(-7, 0, -7), new THREE.Vector3(7, 0, 7), new THREE.Vector3(7, 0, -7)],
  ].map(([a, b, c]) => ({ a, b, c, n: new THREE.Vector3(0, 1, 0), part: -1, color: '', area: 98 }));
  // Windows and signs have no thickness, and the wall behind them casts their shadow
  const solid = tris.filter((t) => kit.parts[t.part].geo.type !== 'PlaneGeometry');
  const worst = new Map<number, Defect>();
  SUNS.forEach((sun) => {
    const grid = new RayGrid(solid, sun);
    const gaps = new Map<number, Defect>();
    for (const t of [...tris, ...ground]) {
      if (t.n.dot(sun) < 0.05) continue;
      forSamples(t, SAMPLE, (p, area) => {
        let blocker = -1;
        let isDrawn = false;
        grid.along(p, (s, o) => {
          if (blocker < 0 && s > 0.02) blocker = o.part;
          isDrawn = o.n.dot(sun) < 0 && s > bias - 0.01;
          return isDrawn;
        });
        if (blocker < 0 || isDrawn || !isSeen(p, t.n, 0)) return;
        const gap = gaps.get(blocker);
        if (gap) gap.amount += area;
        else gaps.set(blocker, { kind: 'shadow gap', amount: area, parts: [blocker, t.part], at: p.toArray(), detail: 'of the first part on the second' });
      });
    }
    for (const [part, gap] of gaps) if (gap.amount > (worst.get(part)?.amount ?? 0)) worst.set(part, gap);
  });
  return [...worst.values()].filter((d) => d.amount > SAMPLE * SAMPLE * 2.5);
}

/** Points spread evenly over a triangle, each with its share of the area. */
function forSamples(t: Tri, step: number, visit: (p: THREE.Vector3, area: number) => void): void {
  const n = Math.max(1, Math.ceil(Math.max(t.a.distanceTo(t.b), t.b.distanceTo(t.c), t.c.distanceTo(t.a)) / step));
  if (n < 2) return void visit(new THREE.Vector3().add(t.a).add(t.b).add(t.c).divideScalar(3), t.area);
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n - i; j++) {
      const [f, g] = [(i + 1 / 3) / n, (j + 1 / 3) / n];
      const p = t.a.clone().multiplyScalar(1 - f - g).addScaledVector(t.b, f).addScaledVector(t.c, g);
      visit(p, (t.area / n / n) * (j < n - i - 1 ? 2 : 1));
    }
  }
}

/** Windows and signs may stand this far off their wall, other parts only a hair. */
const NEAR_PANE = 0.09;
const NEAR = 0.012;

/** Parts that touch nothing which stands on the ground. */
function floating(kit: Kit, tris: Tri[]): Defect[] {
  const parts = kit.parts.map((_, i) => ({ tris: [] as Tri[], box: new THREE.Box3(), root: i }));
  for (const t of tris) {
    parts[t.part].tris.push(t);
    for (const p of [t.a, t.b, t.c]) parts[t.part].box.expandByPoint(p);
  }
  const find = (i: number): number => (parts[i].root === i ? i : (parts[i].root = find(parts[i].root)));
  const reach = kit.parts.map(({ geo }) => (geo.type === 'PlaneGeometry' ? NEAR_PANE : NEAR));
  for (let i = 0; i < parts.length; i++) {
    for (let j = i + 1; j < parts.length; j++) {
      const gap = Math.max(reach[i], reach[j]);
      const [mine, other] = [parts[i].box.clone().expandByScalar(gap), parts[j].box.clone().expandByScalar(gap)];
      if (!mine.intersectsBox(parts[j].box) || find(i) === find(j)) continue;
      const near = (list: Tri[], box: THREE.Box3) => list.filter((t) => box.intersectsTriangle(new THREE.Triangle(t.a, t.b, t.c)));
      const [p, q] = [near(parts[i].tris, other), near(parts[j].tris, mine)];
      if (p.some((s) => q.some((t) => touch(s, t, gap) || touch(t, s, gap)))) parts[find(i)].root = find(j);
    }
  }
  const grounded = new Set(parts.flatMap(({ box }, i) => (box.min.y < 0.02 ? [find(i)] : [])));
  const groups = new Map<number, number[]>();
  parts.forEach(({ tris: own }, i) => {
    if (own.length > 0 && !grounded.has(find(i))) groups.set(find(i), [...(groups.get(find(i)) ?? []), i]);
  });
  const down = new RayGrid(tris, new THREE.Vector3(0.001, -1, 0.001).normalize());
  return [...groups.values()].map((group): Defect => {
    let drop = Infinity;
    for (const t of group.flatMap((i) => parts[i].tris)) {
      for (const p of [t.a, t.b, t.c]) {
        down.along(p, (s, o) => {
          if (s > 0 && s < drop && !group.includes(o.part)) drop = s;
          return false;
        });
      }
    }
    const at = parts[group[0]].box.getCenter(new THREE.Vector3()).toArray();
    return { kind: 'floating part', amount: group.length, parts: group, at, detail: `${drop.toFixed(3)} above what is below` };
  });
}

/** Whether a corner of `s` is next to `t`, or an edge of `s` goes through it. */
function touch(s: Tri, t: Tri, near: number): boolean {
  const height = [s.a, s.b, s.c].map((p) => p.clone().sub(t.a).dot(t.n));
  const triangle = new THREE.Triangle(t.a, t.b, t.c);
  const at = new THREE.Vector3();
  return [s.a, s.b, s.c].some((p, i) => {
    if (Math.abs(height[i]) < near && triangle.closestPointToPoint(p, at).distanceTo(p) < near) return true;
    const k = (i + 1) % 3;
    if (height[i] > 0 === height[k] > 0) return false;
    at.lerpVectors(p, [s.a, s.b, s.c][k], height[i] / (height[i] - height[k]));
    return contains(t, at.x, at.y, at.z);
  });
}
