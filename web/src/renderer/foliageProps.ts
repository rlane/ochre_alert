import * as THREE from 'three';
import { FowState, TerrainKind } from '../bridge/abi';
import type { CropField, CropKind, MapFeatures } from '../bridge/mapFeatures';
import type { BiomePalette } from './biomes';
import { decorFade } from './decor/groundDecor';
import type { DecorMap, Footprint } from './decor/placement';
import { coverUpperFaces, createConifer } from './geometries';
import { distanceToSegment } from './roads/geom2d';
import { placeVillageDecor, type DecorKind } from './villageDecor';

interface PartSpec {
  geo: THREE.BufferGeometry;
  color: number;
  /** 1.0 = receives foliage instanceColor tint; 0.0 = preserves natural bark/stone vertex color (still FoW-dimmed) */
  tintMask?: number;
}

function mergeSimpleParts(parts: PartSpec[]): THREE.BufferGeometry {
  let totalVerts = 0;
  const nonIndexed: { geo: THREE.BufferGeometry; color: THREE.Color; tintMask: number }[] = [];
  for (const p of parts) {
    const g = p.geo.index ? p.geo.toNonIndexed() : p.geo;
    g.computeVertexNormals();
    totalVerts += g.attributes.position.count;
    nonIndexed.push({ geo: g, color: new THREE.Color(p.color), tintMask: p.tintMask ?? 1.0 });
  }

  const pos = new Float32Array(totalVerts * 3);
  const norm = new Float32Array(totalVerts * 3);
  const col = new Float32Array(totalVerts * 3);
  const mask = new Float32Array(totalVerts);
  let offset = 0;

  for (const item of nonIndexed) {
    const pAttr = item.geo.attributes.position;
    const nAttr = item.geo.attributes.normal;
    const count = pAttr.count;
    for (let i = 0; i < count; i++) {
      const i3 = (offset + i) * 3;
      pos[i3] = pAttr.getX(i);
      pos[i3 + 1] = pAttr.getY(i);
      pos[i3 + 2] = pAttr.getZ(i);
      norm[i3] = nAttr.getX(i);
      norm[i3 + 1] = nAttr.getY(i);
      norm[i3 + 2] = nAttr.getZ(i);
      col[i3] = item.color.r;
      col[i3 + 1] = item.color.g;
      col[i3 + 2] = item.color.b;
      mask[offset + i] = item.tintMask;
    }
    offset += count;
    item.geo.dispose();
  }

  const out = new THREE.BufferGeometry();
  out.setAttribute('position', new THREE.BufferAttribute(pos, 3));
  out.setAttribute('normal', new THREE.BufferAttribute(norm, 3));
  out.setAttribute('color', new THREE.BufferAttribute(col, 3));
  out.setAttribute('aTintMask', new THREE.BufferAttribute(mask, 1));
  return out;
}

/**
 * Multi-lobe rounded deciduous oak/maple tree (RA2 temperate woodland silhouette:
 * warm furrowed wood trunk + 7 overlapping rounded crown puffs shaded dark-under / sunlit-top,
 * grounded cleanly by real directional sun shadows without any black fake AO disc!).
 */
function buildBroadleafTreeGeometry(): THREE.BufferGeometry {
  const parts: PartSpec[] = [];

  // Sturdy warm wood trunk with slight root flare (tintMask: 0 -> keeps natural brown bark, never green-crushed!)
  const trunk = new THREE.CylinderGeometry(0.17, 0.30, 1.62, 6);
  trunk.translate(0, 0.78, 0);
  parts.push({ geo: trunk, color: 0x7c5838, tintMask: 0.0 });

  // Lower shaded canopy lobes (darker undersides -> deep RA2 volume!)
  const lobeData: [number, number, number, number, number, number, number][] = [
    [-0.52, 1.72, 0.34, 0.88, 0.72, 0.85, 0x8ea884],
    [0.54, 1.78, -0.28, 0.86, 0.72, 0.82, 0x9ab58d],
    [0.12, 1.76, 0.56, 0.82, 0.68, 0.80, 0x8ea884],
    [-0.24, 1.84, -0.52, 0.84, 0.70, 0.82, 0x9db88f],
    // Sunlit upper crown dome
    [0.04, 2.38, 0.02, 1.02, 0.82, 0.98, 0xc8deae],
    [-0.36, 2.22, 0.22, 0.68, 0.60, 0.66, 0xbcd4a2],
    [0.38, 2.18, 0.16, 0.66, 0.58, 0.64, 0xb4ce9c],
  ];
  for (const [lx, ly, lz, sx, sy, sz, col] of lobeData) {
    // Low-poly icosahedron (20 tris/lobe instead of 80 -> 3.1x fewer vertices per broadleaf tree!)
    const puff = new THREE.IcosahedronGeometry(1.0, 0);
    puff.scale(sx, sy, sz);
    puff.translate(lx, ly, lz);
    parts.push({ geo: puff, color: col, tintMask: 1.0 });
  }
  return mergeSimpleParts(parts);
}

/** Date palm: a slightly leaning ringed trunk under a crown of long drooping fronds. */
function buildPalmGeometry(): THREE.BufferGeometry {
  const parts: PartSpec[] = [];
  const lean = 0.1;
  for (let k = 0; k < 4; k++) {
    const seg = new THREE.CylinderGeometry(0.13 - k * 0.01, 0.18 - k * 0.012, 0.78, 6);
    seg.translate(k * lean, 0.39 + k * 0.76, 0);
    parts.push({ geo: seg, color: k % 2 ? 0x8a6a45 : 0x7a5c3b, tintMask: 0 });
  }
  const [topX, topY] = [4 * lean, 3.08];
  const fronds = 9;
  for (let k = 0; k < fronds; k++) {
    // Each frond rises a little from the crown, then droops: two flat tapering blades
    for (const [from, len, width, pitch, y, color] of [
      [0, 1.0, 0.24, 0.22, 0, 0xd8e8b8],
      [0.92, 1.05, 0.22, -0.72, 0.2, 0xb4cc94],
    ] as const) {
      const blade = new THREE.ConeGeometry(width, len, 4);
      blade.scale(1, 1, 0.28);
      blade.rotateY(Math.PI * 0.5);
      blade.rotateZ(-Math.PI * 0.5);
      blade.translate(len * 0.5, 0, 0);
      blade.rotateX(Math.PI * 0.5);
      blade.rotateZ(pitch);
      blade.translate(from, y, 0);
      blade.rotateY((k / fronds) * Math.PI * 2 + (from ? 0 : 0.04));
      blade.translate(topX, topY, 0);
      parts.push({ geo: blade, color });
    }
  }
  return mergeSimpleParts(parts);
}

/**
 * Low organic multi-tuft undergrowth bush / shrub clustering forest skirts & riverbanks.
 */
function buildShrubGeometry(): THREE.BufferGeometry {
  const parts: PartSpec[] = [];
  const tuples: [number, number, number, number, number, number, number][] = [
    [0, 0.34, 0, 0.62, 0.44, 0.58, 0xb8d09e],
    [-0.36, 0.26, 0.22, 0.46, 0.34, 0.44, 0x92ad82],
    [0.34, 0.28, -0.18, 0.48, 0.36, 0.45, 0xa2bc8f],
  ];
  for (const [x, y, z, sx, sy, sz, col] of tuples) {
    const g = new THREE.DodecahedronGeometry(1.0, 0);
    g.scale(sx, sy, sz);
    g.translate(x, y, z);
    parts.push({ geo: g, color: col });
  }
  return mergeSimpleParts(parts);
}

/**
 * Sculpted faceted granite rock outcrop with dark base crevice & sunlit top facets.
 */
function buildRockOutcropGeometry(): THREE.BufferGeometry {
  const parts: PartSpec[] = [];
  const main = new THREE.DodecahedronGeometry(1.0, 0);
  main.scale(1.15, 0.68, 0.92);
  main.rotateY(0.4);
  main.translate(0, 0.42, 0);
  parts.push({ geo: main, color: 0xbcb8ae });

  const side = new THREE.DodecahedronGeometry(0.68, 0);
  side.scale(1.05, 0.58, 0.88);
  side.rotateY(1.8);
  side.translate(0.72, 0.28, 0.32);
  parts.push({ geo: side, color: 0x98958e });

  const small = new THREE.DodecahedronGeometry(0.46, 0);
  small.scale(1.1, 0.5, 0.95);
  small.translate(-0.62, 0.2, -0.28);
  parts.push({ geo: small, color: 0x86847d });

  return mergeSimpleParts(parts);
}

/** Of a tank, for what it drives over. */
const CRUSH_REACH = 1.15;
/** How flat things are after a tank drove over them. */
const CRUSHED_HEIGHT = { rock: 0.4, drift: 0.2, snowman: 0.14 };

/** A low heap of snow, longer along x. */
function buildSnowdriftGeometry(): THREE.BufferGeometry {
  const heap = (radius: number, x: number, z: number, height: number): PartSpec => {
    const geo = new THREE.IcosahedronGeometry(radius, 1);
    geo.scale(1.35, height / radius, 0.8);
    geo.translate(x, 0, z);
    return { geo, color: 0xffffff };
  };
  return mergeSimpleParts([heap(0.72, -0.12, 0, 0.36), heap(0.46, 0.62, 0.1, 0.24), heap(0.4, -0.78, -0.08, 0.2)]);
}

/** Looks along +x. */
function buildSnowmanGeometry(): THREE.BufferGeometry {
  const parts: PartSpec[] = [];
  const ball = (radius: number, y: number) => {
    const geo = new THREE.IcosahedronGeometry(radius, 1);
    geo.translate(0, y, 0);
    parts.push({ geo, color: 0xffffff });
  };
  ball(0.52, 0.42);
  ball(0.37, 1.06);
  ball(0.26, 1.56);
  const add = (geo: THREE.BufferGeometry, x: number, y: number, z: number, color: number) => {
    geo.translate(x, y, z);
    parts.push({ geo, color });
  };
  add(new THREE.CylinderGeometry(0.3, 0.3, 0.05, 8), 0, 1.76, 0, 0x23262c);
  add(new THREE.CylinderGeometry(0.18, 0.2, 0.32, 8), 0, 1.93, 0, 0x23262c);
  add(new THREE.CylinderGeometry(0.29, 0.31, 0.12, 8), 0, 1.33, 0, 0xb8322c);
  const nose = new THREE.ConeGeometry(0.06, 0.32, 5);
  nose.rotateZ(-Math.PI / 2);
  add(nose, 0.36, 1.56, 0, 0xe8862a);
  for (const side of [1, -1]) {
    add(new THREE.BoxGeometry(0.06, 0.07, 0.07), 0.23, 1.65, side * 0.1, 0x1c1e22);
    const arm = new THREE.CylinderGeometry(0.025, 0.035, 0.62, 4);
    arm.rotateX(side * 1.05);
    add(arm, 0, 1.24, side * 0.56, 0x5c4330);
  }
  for (const y of [0.92, 1.12]) add(new THREE.BoxGeometry(0.05, 0.07, 0.07), 0.36, y, 0, 0x1c1e22);
  return mergeSimpleParts(parts);
}

const CROP_TINTS: Record<CropKind, readonly number[]> = {
  grain: [0xdcb347, 0xd2a63c, 0xe4c05a],
  corn: [0x7fb03e, 0x8cbd48, 0x719f38],
};

const TROPICAL_CROP_TINTS: Record<CropKind, readonly number[]> = {
  grain: [0x4ca64a, 0x3e9644, 0x5cb24e],
  corn: [0x78b83c, 0x68a834, 0x88c448],
};

/** Lush taro / pineapple rosettes in close tropical rows (used on `tropical_atoll` for `grain`). */
function buildTropicalTaroGeometry(): THREE.BufferGeometry {
  const parts: PartSpec[] = [];
  for (let row = 0; row < 3; row++) {
    for (let col = 0; col < 3; col++) {
      const cx = -0.66 + col * 0.66 + (hash2D(col, row, 61) - 0.5) * 0.16;
      const cz = -0.66 + row * 0.66 + (hash2D(col, row, 62) - 0.5) * 0.16;
      const baseAngle = hash2D(col, row, 63) * Math.PI * 2;
      const leaves = 6;
      for (let k = 0; k < leaves; k++) {
        const len = 0.38 + hash2D(col * 7 + k, row, 64) * 0.12;
        const blade = buildCornLeafBlade(len, 0.21);
        blade.rotateX(0.08);
        blade.rotateZ(0.32);
        blade.rotateY(baseAngle + (k / leaves) * Math.PI * 2);
        blade.translate(cx, 0.22 + (k % 2) * 0.06, cz);
        parts.push({ geo: blade, color: k % 2 ? 0xe0f2cc : 0xffffff });
      }
      const stem = new THREE.CylinderGeometry(0.08, 0.11, 0.24, 5);
      stem.translate(cx, 0.12, cz);
      parts.push({ geo: stem, color: 0xb0d894 });
      if ((row + col) % 2 === 0) {
        const fruit = new THREE.ConeGeometry(0.08, 0.22, 5);
        fruit.translate(cx, 0.26, cz);
        parts.push({ geo: fruit, color: 0xeab63e, tintMask: 0 });
      }
    }
  }
  return shadeByHeight(mergeSimpleParts(parts), 0.55, 0.54);
}

/** Tall jointed sugarcane stalks with arching blades & feathery plumes (`tropical_atoll` `corn`). */
function buildTropicalSugarcaneGeometry(): THREE.BufferGeometry {
  const parts: PartSpec[] = [];
  for (let gz = 0; gz < 3; gz++) {
    for (let gx = 0; gx < 3; gx++) {
      const x = -0.66 + gx * 0.66 + (hash2D(gx, gz, 71) - 0.5) * 0.22;
      const z = -0.66 + gz * 0.66 + (hash2D(gx, gz, 72) - 0.5) * 0.22;
      const h = 1.08 + hash2D(gx, gz, 73) * 0.34;
      const leanX = (hash2D(gx, gz, 74) - 0.5) * 0.18;
      const leanZ = (hash2D(gx, gz, 75) - 0.5) * 0.18;
      const baseAngle = hash2D(gx, gz, 76) * Math.PI * 2;
      const stalk = new THREE.CylinderGeometry(0.04, 0.056, h, 4, 1, true);
      stalk.translate(0, h * 0.5, 0);
      stalk.rotateX(leanX);
      stalk.rotateZ(leanZ);
      stalk.translate(x, 0, z);
      parts.push({ geo: stalk, color: 0xd0e292, tintMask: 0 });

      for (let k = 0; k < 4; k++) {
        const yFrac = 0.42 + k * 0.16;
        const len = 0.5 + hash2D(gx * 5 + k, gz, 77) * 0.14;
        const blade = buildCornLeafBlade(len, 0.125);
        blade.rotateY(baseAngle + k * 1.65);
        blade.translate(0, yFrac * h, 0);
        blade.rotateX(leanX);
        blade.rotateZ(leanZ);
        blade.translate(x, 0, z);
        parts.push({ geo: blade, color: k % 2 ? 0xdcf0ba : 0xffffff });
      }
      const topX = x - Math.sin(leanZ) * h;
      const topY = Math.cos(leanX) * Math.cos(leanZ) * h;
      const topZ = z + Math.sin(leanX) * h;
      const plume = new THREE.ConeGeometry(0.075, 0.32, 4, 1, true);
      plume.translate(topX, topY + 0.1, topZ);
      parts.push({ geo: plume, color: 0xf0e4c8, tintMask: 0 });
    }
  }
  return shadeByHeight(mergeSimpleParts(parts), 1.35, 0.52);
}

/** Height and brightness of flattened crops, relative to standing ones. */
const FLATTENED_CROP_HEIGHT = 0.14;
const FLATTENED_CROP_BRIGHTNESS = 0.8;
/** Tiles covered by one crop clump in each direction. */
const CROP_CLUMP_SIZE = 2;

/** Darkens the foot of each plant, so rows read as standing stems and not as flat blocks. */
function shadeByHeight(geo: THREE.BufferGeometry, topY: number, footShade: number): THREE.BufferGeometry {
  const pos = geo.attributes.position;
  const col = geo.attributes.color;
  for (let i = 0; i < pos.count; i++) {
    const t = Math.min(1, Math.max(0, pos.getY(i) / topY));
    const m = footShade + (1 - footShade) * t;
    col.setXYZ(i, col.getX(i) * m, col.getY(i) * m, col.getZ(i) * m);
  }
  return geo;
}

/** Four close rows of ripe grain running along local x: ragged leaning tufts with no visible base. */
function buildGrainGeometry(): THREE.BufferGeometry {
  const parts: PartSpec[] = [];
  for (let row = 0; row < 4; row++) {
    for (let i = 0; i < 4; i++) {
      const h = 0.52 + hash2D(i, row, 11) * 0.2;
      const tuft = new THREE.ConeGeometry(0.36, h, 4, 1, true);
      tuft.rotateY(hash2D(i, row, 12) * Math.PI);
      tuft.rotateZ((hash2D(i, row, 13) - 0.5) * 0.3);
      tuft.translate(
        -0.75 + i * 0.5 + (hash2D(i, row, 14) - 0.5) * 0.16,
        h * 0.5,
        -0.75 + row * 0.5 + (hash2D(i, row, 15) - 0.5) * 0.16
      );
      parts.push({ geo: tuft, color: (i + row) % 3 ? 0xffffff : 0xf0e2c0 });
    }
  }
  return shadeByHeight(mergeSimpleParts(parts), 0.6, 0.5);
}

/** Double-sided arching corn leaf blade extending along +x, rising then drooping at the tip. */
function buildCornLeafBlade(len: number, midWidth: number): THREE.BufferGeometry {
  const w0 = midWidth * 0.36;
  const r0 = 0.02;
  const r1 = len * 0.54;
  const y1 = len * 0.34;
  const r2 = len;
  const y2 = -len * 0.12;
  const bl: [number, number, number] = [r0, 0, -w0];
  const br: [number, number, number] = [r0, 0, w0];
  const ml: [number, number, number] = [r1, y1, -midWidth];
  const mr: [number, number, number] = [r1, y1, midWidth];
  const tip: [number, number, number] = [r2, y2, 0];
  // Top face (+Y normal) and bottom face (-Y normal) so leaves remain visible from every camera angle.
  const verts = [
    ...bl, ...mr, ...ml,
    ...bl, ...br, ...mr,
    ...ml, ...mr, ...tip,
    ...bl, ...ml, ...mr,
    ...bl, ...mr, ...br,
    ...ml, ...tip, ...mr,
  ];
  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute(verts, 3));
  return geo;
}

/**
 * Symmetric jittered 3x3 clump of corn stalks with slender stems, splayed arching leaf blades,
 * occasional golden ears, and feathery tan tassels. Symmetric base spacing lets 90° clump
 * rotations tile seamlessly without checkerboard seams.
 */
function buildCornGeometry(): THREE.BufferGeometry {
  const parts: PartSpec[] = [];
  const leafFracs = [0.18, 0.34, 0.5, 0.66, 0.8];
  const leafColors = [0xd4e6b4, 0xe8f4ce, 0xffffff, 0xe0eeb4, 0xd8eab8];
  for (let gz = 0; gz < 3; gz++) {
    for (let gx = 0; gx < 3; gx++) {
      const x = -0.67 + gx * 0.67 + (hash2D(gx, gz, 21) - 0.5) * 0.22;
      const z = -0.67 + gz * 0.67 + (hash2D(gx, gz, 22) - 0.5) * 0.22;
      const h = 0.92 + hash2D(gx, gz, 23) * 0.28;
      const leanX = (hash2D(gx, gz, 24) - 0.5) * 0.12;
      const leanZ = (hash2D(gx, gz, 25) - 0.5) * 0.12;
      const baseAngle = hash2D(gx, gz, 26) * Math.PI * 2;

      const stalk = new THREE.CylinderGeometry(0.044, 0.068, h, 4, 1, true);
      stalk.translate(0, h * 0.5, 0);
      stalk.rotateX(leanX);
      stalk.rotateZ(leanZ);
      stalk.translate(x, 0, z);
      parts.push({ geo: stalk, color: 0xcbe09e });

      for (let k = 0; k < leafFracs.length; k++) {
        const yFrac = leafFracs[k];
        const len = (0.44 + hash2D(gx * 5 + k, gz, 27) * 0.12) * (1.12 - yFrac * 0.25);
        const blade = buildCornLeafBlade(len, 0.145);
        blade.rotateY(baseAngle + k * 2.25 + (hash2D(gx, gz * 5 + k, 28) - 0.5) * 0.35);
        blade.translate(0, yFrac * h, 0);
        blade.rotateX(leanX);
        blade.rotateZ(leanZ);
        blade.translate(x, 0, z);
        parts.push({ geo: blade, color: leafColors[(k + gx + gz) % leafColors.length] });
      }

      // Occasional golden corn ear peeking out from the mid-stalk
      if ((gx + gz) % 2 === 0) {
        const ear = new THREE.ConeGeometry(0.055, 0.2, 4, 1, true);
        ear.translate(0, 0.1, 0);
        ear.rotateZ(-0.55);
        ear.rotateY(baseAngle + 1.1);
        ear.translate(0, h * 0.48, 0);
        ear.rotateX(leanX);
        ear.rotateZ(leanZ);
        ear.translate(x, 0, z);
        parts.push({ geo: ear, color: 0xecc84e, tintMask: 0 });
      }

      // Three-spike feathery tan tassel at the top of the stalk
      const topX = x - Math.sin(leanZ) * h;
      const topY = Math.cos(leanX) * Math.cos(leanZ) * h;
      const topZ = z + Math.sin(leanX) * h;
      for (let t = 0; t < 3; t++) {
        const spikeH = t === 0 ? 0.26 : 0.2;
        const spike = new THREE.ConeGeometry(0.03, spikeH, 3, 1, true);
        spike.translate(0, spikeH * 0.5, 0);
        if (t > 0) {
          spike.rotateZ(0.45);
          spike.rotateY(baseAngle + t * Math.PI + 0.4);
        }
        spike.translate(topX, topY - 0.02, topZ);
        parts.push({ geo: spike, color: 0xe4c878, tintMask: 0 });
      }
    }
  }
  return shadeByHeight(mergeSimpleParts(parts), 1.05, 0.52);
}

/** Position relative to the field's edge: below 1 inside its rectangle, larger further out. */
function fieldDistance(f: CropField, x: number, z: number): number {
  const c = Math.cos(f.angle_rad);
  const s = Math.sin(f.angle_rad);
  const dx = x - f.x;
  const dz = z - f.z;
  return Math.max(Math.abs(dx * c + dz * s) / f.half_x, Math.abs(-dx * s + dz * c) / f.half_z);
}

function hash2D(x: number, z: number, salt: number): number {
  let h = (Math.imul(x, 374761393) + Math.imul(z, 668265263) + Math.imul(salt, 1442695041)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

interface InstancedPropLayer {
  mesh: THREE.InstancedMesh;
  count: number;
  cellIndices: Int32Array;
  baseMatrices: Float32Array;
  baseColors: Float32Array;
  /** 1 = never draw this instance (crops and decorations under a building). */
  hidden?: Uint8Array;
  /** For crops, which tanks flatten: the four tiles that each instance covers. */
  coveredCells?: Int32Array;
}

/** Free ground between buildings and the decorations of a village. */
const DECOR_MARGIN = 0.8;

export type { Footprint } from './decor/placement';

export interface FoliageCrushedSnapshot {
  items: Array<{ layerIdx: number; index: number; kind: DecorKind; heading: number; tick: number }>;
}

export interface FoliagePropsVisuals {
  group: THREE.Group;
  /** What stands on open ground, or reaches over it. */
  occupied: DecorMap['occupied'];
  setCanopyVisible: (visible: boolean, zoom?: number) => void;
  /** Shows what the viewer has explored. `terrainTypes` tells which crops are flattened. */
  syncFow: (
    fowGrid: Uint8Array,
    terrainTypes: Uint8Array,
    omniscient: boolean,
    fowEnabled: boolean
  ) => void;
  /** Hides crops and decorations under the given building footprints; applied by the next `syncFow`. */
  clearUnder: (footprints: readonly Footprint[]) => void;
  /** Flattens the decorations that a tank at this place drives over. */
  crushUnder: (x: number, z: number, heading: number, simTick?: number) => void;
  invalidateFoliage: () => void;
  rewindCrushed: (maxTick: number) => void;
  exportCrushed: () => FoliageCrushedSnapshot;
  restoreCrushed: (snap: FoliageCrushedSnapshot | undefined) => void;
  dispose: () => void;
}

/**
 * Builds 4 lean InstancedMesh foliage & prop layers (Conifer Pines, Broadleaf Deciduous Trees,
 * Undergrowth Shrubs, Sculpted Granite Rock Outcrops) with directional shadows and strict FoW sync.
 */
export function buildFoliagePropsVisuals(
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  types: Uint8Array,
  riverSdf: Float32Array,
  features: MapFeatures,
  coniferGeo: THREE.BufferGeometry,
  palette: BiomePalette
): FoliagePropsVisuals {
  const group = new THREE.Group();
  const ownedGeos: THREE.BufferGeometry[] = [];
  const ownedMats: THREE.Material[] = [];

  const broadleafGeo = buildBroadleafTreeGeometry();
  const shrubGeo = buildShrubGeometry();
  const rockGeo = buildRockOutcropGeometry();
  ownedGeos.push(broadleafGeo, shrubGeo, rockGeo);
  const snow = palette.snowCover;
  let pineGeo = coniferGeo;
  if (snow !== null) {
    pineGeo = createConifer(snow);
    ownedGeos.push(pineGeo);
    coverUpperFaces(broadleafGeo, snow, 1.9);
    coverUpperFaces(shrubGeo, snow, 0.2);
    coverUpperFaces(rockGeo, snow, 0.3);
  }

  const sampleH = (x: number, z: number): number => {
    const ix = Math.max(0, Math.min(mapWidth - 1, Math.round(x)));
    const iz = Math.max(0, Math.min(mapHeight - 1, Math.round(z)));
    return heights[iz * mapWidth + ix];
  };

  const sampleSdf = (x: number, z: number): number => {
    const ix = Math.max(0, Math.min(mapWidth - 1, Math.round(x)));
    const iz = Math.max(0, Math.min(mapHeight - 1, Math.round(z)));
    return riverSdf[iz * mapWidth + ix];
  };

  // Keep trees & shrubs off sheer cliff rock faces (boulders only on cliffs — Ticket 4!)
  const isSteepOrCliff = (x: number, z: number): boolean => {
    const ix = Math.max(1, Math.min(mapWidth - 2, Math.round(x)));
    const iz = Math.max(1, Math.min(mapHeight - 2, Math.round(z)));
    for (let dz = -1; dz <= 1; dz++) {
      for (let dx = -1; dx <= 1; dx++) {
        if ((types[(iz + dz) * mapWidth + (ix + dx)] as TerrainKind) === TerrainKind.Cliff) {
          return true;
        }
      }
    }
    const dhx = Math.abs(heights[iz * mapWidth + (ix + 1)] - heights[iz * mapWidth + (ix - 1)]) * 0.5;
    const dhz = Math.abs(heights[(iz + 1) * mapWidth + ix] - heights[(iz - 1) * mapWidth + ix]) * 0.5;
    return Math.hypot(dhx, dhz) > 0.34;
  };

  const isOnRoadOrPlaza = (x: number, z: number, pad = 1.4): boolean => {
    if (features.round_squares?.some((q) => Math.hypot(x - q.x, z - q.z) <= q.radius + pad)) return true;
    for (let i = 0; i < features.plazas.length; i++) {
      const p = features.plazas[i];
      const dx = x - p.x;
      const dz = z - p.z;
      const cos = Math.cos(-p.angle_rad);
      const sin = Math.sin(-p.angle_rad);
      const lx = dx * cos - dz * sin;
      const lz = dx * sin + dz * cos;
      if (Math.abs(lx) <= p.half_x + pad && Math.abs(lz) <= p.half_z + pad) return true;
    }
    for (let i = 0; i < features.bridges.length; i++) {
      const br = features.bridges[i];
      const dx = br.x1 - br.x0;
      const dz = br.z1 - br.z0;
      const len = Math.hypot(dx, dz) || 1;
      const ux = dx / len;
      const uz = dz / len;
      const px = x - br.x0;
      const pz = z - br.z0;
      const along = px * ux + pz * uz;
      const across = Math.abs(-px * uz + pz * ux);
      if (along >= -br.ramp_len - 1 && along <= len + br.ramp_len + 1 && across <= br.width * 0.5 + pad) {
        return true;
      }
    }
    return false;
  };

  /** Where a track may have widened to the whole width of a bridge. */
  const isBeforeBridge = (x: number, z: number): boolean =>
    features.bridges.some((bridge) => {
      const length = Math.hypot(bridge.x1 - bridge.x0, bridge.z1 - bridge.z0) || 1;
      const [ux, uz] = [(bridge.x1 - bridge.x0) / length, (bridge.z1 - bridge.z0) / length];
      const [px, pz] = [x - bridge.x0, z - bridge.z0];
      const along = px * ux + pz * uz;
      const across = Math.abs(-px * uz + pz * ux);
      const reach = bridge.ramp_len + 7;
      return along > -reach && along < length + reach && across < bridge.width / 2 + 1.5;
    });

  // Lists of [x, y, z, rotY, sx, sy, sz, cellIdx, colorHex]
  const conifers: number[] = [];
  const broadleafs: number[] = [];
  const palms: number[] = [];
  const shrubs: number[] = [];
  const rocks: number[] = [];

  // 1. Forest Trees (conifers + broadleaf deciduous) & Forest-Edge Shrubs
  for (let z = 2; z < mapHeight - 2; z++) {
    for (let x = 2; x < mapWidth - 2; x++) {
      const idx = z * mapWidth + x;
      const kind = types[idx] as TerrainKind;

      if (kind === TerrainKind.Forest) {
        // Organic jittered spacing (~every 2.8 tiles) -> lush natural canopy without grid rows!
        if (x % 3 !== 1 || z % 3 !== 1) continue;
        const jx = x + 0.5 + (hash2D(x, z, 11) - 0.5) * 1.35;
        const jz = z + 0.5 + (hash2D(x, z, 23) - 0.5) * 1.35;
        const cix = Math.max(0, Math.min(mapWidth - 1, Math.round(jx)));
        const ciz = Math.max(0, Math.min(mapHeight - 1, Math.round(jz)));
        const ck = types[ciz * mapWidth + cix] as TerrainKind;
        if (ck === TerrainKind.Road || ck === TerrainKind.Water || ck === TerrainKind.Bridge || ck === TerrainKind.Cliff) continue;
        if (sampleSdf(jx, jz) < 1.3 || isOnRoadOrPlaza(jx, jz, 1.4) || isSteepOrCliff(jx, jz)) continue;

        const h = sampleH(jx, jz);
        const rotY = hash2D(x, z, 37) * Math.PI * 2;
        const species = features.forest_species;
        const pick = hash2D(x, z, 53);
        const isBroadleaf =
          species === 'Broadleaf' || (species === 'Mixed' && pick > 0.44);

        if (palette.palms) {
          const sc = 0.85 + hash2D(x, z, 71) * 0.4;
          const tints = palette.broadleafTints;
          const colHex = tints[Math.floor(hash2D(x, z, 97) * tints.length)];
          palms.push(jx, h, jz, rotY, sc, sc, sc, ciz * mapWidth + cix, colHex);
        } else if (isBroadleaf) {
          const sc = 0.78 + hash2D(x, z, 71) * 0.48;
          const sy = sc * (0.88 + hash2D(x, z, 83) * 0.28);
          const tints = palette.broadleafTints;
          const colHex = tints[Math.floor(hash2D(x, z, 97) * tints.length)];
          broadleafs.push(jx, h, jz, rotY, sc, sy, sc, ciz * mapWidth + cix, colHex);
        } else {
          const sc = 0.84 + hash2D(x, z, 71) * 0.46;
          const sy = sc * (0.94 + hash2D(x, z, 83) * 0.26);
          const tints = palette.coniferTints;
          const colHex = tints[Math.floor(hash2D(x, z, 97) * tints.length)];
          conifers.push(jx, h, jz, rotY, sc, sy, sc, ciz * mapWidth + cix, colHex);
        }

        // Tuck an undergrowth shrub near forest edges for organic ground transition
        if (hash2D(x, z, 113) > 0.56) {
          const sx = jx + (hash2D(x, z, 127) - 0.5) * 1.9;
          const sz = jz + (hash2D(x, z, 139) - 0.5) * 1.9;
          const six = Math.max(0, Math.min(mapWidth - 1, Math.round(sx)));
          const siz = Math.max(0, Math.min(mapHeight - 1, Math.round(sz)));
          const sk = types[siz * mapWidth + six] as TerrainKind;
          if (
            sk !== TerrainKind.Road &&
            sk !== TerrainKind.Water &&
            sk !== TerrainKind.Bridge &&
            sk !== TerrainKind.Cliff &&
            sampleSdf(sx, sz) > 1.3 &&
            !isSteepOrCliff(sx, sz)
          ) {
            const bSc = 0.65 + hash2D(x, z, 151) * 0.52;
            const bCol = palette.shrubTints[Math.floor(hash2D(x, z, 163) * palette.shrubTints.length)];
            shrubs.push(sx, sampleH(sx, sz), sz, rotY + 1.1, bSc, bSc * 0.9, bSc, siz * mapWidth + six, bCol);
          }
        }
      } else if (kind === TerrainKind.Open) {
        // Subtle scattered rural shrubs along natural riverbanks & cliff skirts (never blocking roads!)
        if ((x & 3) === 0 && (z & 3) === 0) {
          const sdf = riverSdf[idx];
          if (sdf > 2.2 && sdf < 5.0 && hash2D(x, z, 181) > 0.72 && !isOnRoadOrPlaza(x, z, 2.2)) {
            const sx = x + (hash2D(x, z, 193) - 0.5) * 1.4;
            const sz = z + (hash2D(x, z, 211) - 0.5) * 1.4;
            const bSc = 0.58 + hash2D(x, z, 223) * 0.45;
            const bCol = palette.shrubTints[Math.floor(hash2D(x, z, 233) * palette.shrubTints.length)];
            shrubs.push(sx, sampleH(sx, sz), sz, hash2D(x, z, 241) * 6.28, bSc, bSc * 0.85, bSc, idx, bCol);
          }
        }
      } else if (kind === TerrainKind.Cliff) {
        // Scattered sculpted granite boulders grounding cliff bases & ridges
        if ((x % 5 === 2) && (z % 5 === 2) && hash2D(x, z, 307) > 0.66) {
          const rx = x + (hash2D(x, z, 313) - 0.5) * 1.2;
          const rz = z + (hash2D(x, z, 317) - 0.5) * 1.2;
          const rSc = 0.55 + hash2D(x, z, 331) * 0.6;
          const rCol = palette.rockTints[Math.floor(hash2D(x, z, 347) * palette.rockTints.length)];
          rocks.push(rx, sampleH(rx, rz) - 0.08, rz, hash2D(x, z, 353) * 6.28, rSc, rSc * 0.85, rSc, idx, rCol);
        }
      }
    }
  }

  // Decoration that does not affect play: palms at the corners of squares, scrub on open sand
  if (palette.palms) {
    for (const p of features.plazas) {
      const cos = Math.cos(p.angle_rad);
      const sin = Math.sin(p.angle_rad);
      for (const [cx, cz] of [[-1, -1], [-1, 1], [1, -1], [1, 1]]) {
        const lx = cx * (p.half_x - 1.5);
        const lz = cz * (p.half_z - 1.5);
        const x = p.x + lx * cos - lz * sin;
        const z = p.z + lx * sin + lz * cos;
        const cell = Math.round(z) * mapWidth + Math.round(x);
        // Slanting avenues cut the corners off some squares
        if ([-1, 1, -mapWidth, mapWidth].some((d) => types[cell + d] === TerrainKind.Road)) continue;
        const sc = 0.95 + hash2D(Math.round(x), Math.round(z), 71) * 0.3;
        palms.push(x, sampleH(x, z), z, hash2D(Math.round(x), Math.round(z), 37) * 6.28, sc, sc, sc, cell, palette.broadleafTints[0]);
      }
    }
    for (let z = 4; z < mapHeight - 4; z += 5) {
      for (let x = 4; x < mapWidth - 4; x += 5) {
        if (hash2D(x, z, 431) > 0.24) continue;
        const sx = x + (hash2D(x, z, 433) - 0.5) * 4;
        const sz = z + (hash2D(x, z, 439) - 0.5) * 4;
        const cell = Math.round(sz) * mapWidth + Math.round(sx);
        if (types[cell] !== TerrainKind.Open || isOnRoadOrPlaza(sx, sz, 1.2) || isSteepOrCliff(sx, sz)) continue;
        const sc = 0.4 + hash2D(x, z, 443) * 0.4;
        const tint = palette.shrubTints[Math.floor(hash2D(x, z, 449) * palette.shrubTints.length)];
        shrubs.push(sx, sampleH(sx, sz), sz, hash2D(x, z, 457) * 6.28, sc, sc * 0.8, sc, cell, tint);
      }
    }
  }

  // 2. Crop rows: clumps on each field's own rotated grid, drawn only where the tile has crops
  const crops: Record<CropKind, number[]> = { grain: [], corn: [] };
  const fields = features.fields ?? [];
  for (const field of fields) {
    const c = Math.cos(field.angle_rad);
    const s = Math.sin(field.angle_rad);
    // Field outlines are rounded and may bulge past the rectangle
    const reachX = field.half_x * 1.4;
    const reachZ = field.half_z * 1.4;
    for (let lz = -reachZ; lz <= reachZ; lz += CROP_CLUMP_SIZE) {
      for (let lx = -reachX; lx <= reachX; lx += CROP_CLUMP_SIZE) {
        const x = field.x + lx * c - lz * s;
        const z = field.z + lx * s + lz * c;
        const ix = Math.floor(x);
        const iz = Math.floor(z);
        if (ix < 1 || iz < 1 || ix >= mapWidth - 1 || iz >= mapHeight - 1) continue;
        const cell = iz * mapWidth + ix;
        const ground = types[cell] as TerrainKind;
        if (ground !== TerrainKind.Crops && ground !== TerrainKind.FlattenedCrops) continue;
        const own = fieldDistance(field, x, z);
        if (fields.some((o) => o !== field && fieldDistance(o, x, z) < own)) continue;
        const tints = (palette.name === 'tropical_atoll' ? TROPICAL_CROP_TINTS : CROP_TINTS)[
          field.kind
        ];
        const quarterTurn = Math.floor(hash2D(ix, iz, 419) * 4) * (Math.PI / 2);
        crops[field.kind].push(
          x,
          sampleH(x, z),
          z,
          -field.angle_rad + quarterTurn,
          1,
          0.88 + hash2D(ix, iz, 401) * 0.26,
          1,
          cell,
          tints[Math.floor(hash2D(ix, iz, 409) * tints.length)]
        );
      }
    }
  }

  const createLayer = (
    list: number[],
    geo: THREE.BufferGeometry,
    castShadow: boolean,
    useTintMask = false
  ): InstancedPropLayer | null => {
    const count = Math.floor(list.length / 9);
    if (count === 0) return null;
    // Per-fragment MeshLambertMaterial avoids expensive GGX specular BRDF on matte foliage/rocks.
    // When `useTintMask` is enabled, bark trunks (aTintMask=0) preserve natural wood color while
    // still dimming smoothly in Fog of War shroud, and canopy lobes (aTintMask=1) take full tint!
    const mat = new THREE.MeshLambertMaterial({
      vertexColors: true,
    });
    if (useTintMask) {
      const maskAttrName = geo.attributes.aTintMask ? 'aTintMask' : 'aTeamMask';
      if (geo.attributes[maskAttrName]) {
        mat.onBeforeCompile = (shader) => {
          shader.vertexShader = shader.vertexShader
            .replace(
              '#include <common>',
              `#include <common>\nattribute float ${maskAttrName};`
            )
            .replace(
              '#include <color_vertex>',
              `#if defined( USE_COLOR_ALPHA )
  vColor = vec4( 1.0 );
#elif defined( USE_COLOR ) || defined( USE_INSTANCING_COLOR )
  vColor = vec3( 1.0 );
#endif
#ifdef USE_COLOR
  vColor *= color;
#endif
#ifdef USE_INSTANCING_COLOR
  float fowDim = clamp( max( instanceColor.r, max( instanceColor.g, instanceColor.b ) ) / 0.34, 0.44, 1.0 );
  vColor.xyz *= mix( vec3( fowDim ), instanceColor.xyz, ${maskAttrName} );
#endif`
            );
        };
        mat.customProgramCacheKey = () => `ochre-foliage-tint-mask-${maskAttrName}-v1`;
      }
    }
    ownedMats.push(mat);

    const mesh = new THREE.InstancedMesh(geo, mat, count);
    mesh.castShadow = castShadow;
    mesh.receiveShadow = true;
    mesh.frustumCulled = false;

    const cellIndices = new Int32Array(count);
    const baseMatrices = new Float32Array(count * 16);
    const baseColors = new Float32Array(count * 3);
    const dummy = new THREE.Object3D();
    const col = new THREE.Color();

    for (let i = 0; i < count; i++) {
      const o = i * 9;
      dummy.position.set(list[o], list[o + 1], list[o + 2]);
      dummy.rotation.set(0, list[o + 3], 0);
      dummy.scale.set(list[o + 4], list[o + 5], list[o + 6]);
      dummy.updateMatrix();
      mesh.setMatrixAt(i, dummy.matrix);
      baseMatrices.set(dummy.matrix.elements, i * 16);
      cellIndices[i] = list[o + 7];

      col.setHex(list[o + 8]);
      baseColors[i * 3] = col.r;
      baseColors[i * 3 + 1] = col.g;
      baseColors[i * 3 + 2] = col.b;
      mesh.setColorAt(i, col);
    }
    mesh.instanceMatrix.needsUpdate = true;
    if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
    group.add(mesh);
    return { mesh, count, cellIndices, baseMatrices, baseColors };
  };

  const layers: InstancedPropLayer[] = [];
  const coniferLayer = createLayer(conifers, pineGeo, true, true);
  const broadleafLayer = createLayer(broadleafs, broadleafGeo, true, true);
  let palmLayer: InstancedPropLayer | null = null;
  if (palms.length > 0) {
    const palmGeo = buildPalmGeometry();
    ownedGeos.push(palmGeo);
    palmLayer = createLayer(palms, palmGeo, true, true);
  }
  // Low ground-hugging shrubs receive shadows without adding geometry to the shadow pass
  const shrubLayer = createLayer(shrubs, shrubGeo, false, snow !== null);
  const rockLayer = createLayer(rocks, rockGeo, true, snow !== null);
  if (coniferLayer) layers.push(coniferLayer);
  if (broadleafLayer) layers.push(broadleafLayer);
  if (palmLayer) layers.push(palmLayer);
  const fadingDecorLayers: { layer: InstancedPropLayer; castsShadow: boolean }[] = [];
  if (shrubLayer) {
    layers.push(shrubLayer);
    fadingDecorLayers.push({ layer: shrubLayer, castsShadow: false });
  }
  if (rockLayer) layers.push(rockLayer);

  /** The tiles in the middle of the quarters of each crop clump. */
  const coveredCells = ({ count, baseMatrices: m }: InstancedPropLayer): Int32Array => {
    const cells = new Int32Array(count * 4);
    const offset = CROP_CLUMP_SIZE / 4;
    for (let i = 0; i < cells.length; i++) {
      const o = (i >> 2) * 16;
      const lx = i & 1 ? offset : -offset;
      const lz = i & 2 ? offset : -offset;
      const x = Math.floor(m[o + 12] + m[o] * lx + m[o + 8] * lz);
      const z = Math.floor(m[o + 14] + m[o + 2] * lx + m[o + 10] * lz);
      cells[i] = z * mapWidth + x;
    }
    return cells;
  };

  /** What buildings take the place of, and up to how far from their footprints. */
  const clearableLayers: { layer: InstancedPropLayer; margin: number }[] = [];
  for (const kind of ['grain', 'corn'] as const) {
    if (crops[kind].length === 0) continue;
    const isTropical = palette.name === 'tropical_atoll';
    const geo =
      kind === 'grain'
        ? isTropical
          ? buildTropicalTaroGeometry()
          : buildGrainGeometry()
        : isTropical
          ? buildTropicalSugarcaneGeometry()
          : buildCornGeometry();
    ownedGeos.push(geo);
    const layer = createLayer(crops[kind], geo, false, true);
    if (!layer) continue;
    layer.hidden = new Uint8Array(layer.count);
    layer.coveredCells = coveredCells(layer);
    layers.push(layer);
    clearableLayers.push({ layer, margin: CROP_CLUMP_SIZE * 0.6 });
  }

  /** Decorations that nothing has driven over yet, by the tile that they are on. */
  const uncrushed = new Map<number, { layer: InstancedPropLayer; index: number; kind: DecorKind; radius: number }[]>();
  if (snow !== null) {
    const isOnRoad = (x: number, z: number, pad: number): boolean =>
      features.roads.some(({ points, width }) =>
        points.some(
          ([bx, bz], i) =>
            i > 0 &&
            distanceToSegment({ x, z }, { x: points[i - 1][0], z: points[i - 1][1] }, { x: bx, z: bz }) <
              width / 2 + pad
        )
      );
    const isFree = (x: number, z: number, radius: number): boolean => {
      if (sampleSdf(x, z) < radius + 0.8 || isOnRoadOrPlaza(x, z, radius + 0.3) || isSteepOrCliff(x, z)) return false;
      if (isBeforeBridge(x, z) || isOnRoad(x, z, radius + 0.35)) return false;
      for (const [dx, dz] of [[0, 0], [radius, 0], [-radius, 0], [0, radius], [0, -radius]]) {
        const [ix, iz] = [Math.floor(x + dx), Math.floor(z + dz)];
        if (ix < 1 || iz < 1 || ix >= mapWidth - 1 || iz >= mapHeight - 1) return false;
        if ((types[iz * mapWidth + ix] as TerrainKind) !== TerrainKind.Open) return false;
      }
      return true;
    };
    const tints: Record<DecorKind, readonly number[]> = {
      tree: palette.coniferTints,
      rock: palette.rockTints,
      drift: [0xdfe8f3, 0xe8eff8],
      snowman: [0xf4f8ff],
    };
    const decor = placeVillageDecor(features, isFree);
    for (const kind of ['tree', 'rock', 'drift', 'snowman'] as const) {
      const items = decor.filter((item) => item.kind === kind);
      const list = items.flatMap(({ x, z, angle, scale }, i) => {
        const cell = Math.floor(z) * mapWidth + Math.floor(x);
        const y = sampleH(x, z) - (kind === 'rock' ? 0.08 : 0);
        return [x, y, z, angle, scale, scale, scale, cell, tints[kind][i % tints[kind].length]];
      });
      const geo =
        kind === 'tree' ? pineGeo
        : kind === 'rock' ? rockGeo
        : kind === 'drift' ? buildSnowdriftGeometry()
        : buildSnowmanGeometry();
      if (kind === 'drift' || kind === 'snowman') ownedGeos.push(geo);
      const castsShadow = kind !== 'drift';
      const layer = createLayer(list, geo, castsShadow, kind === 'tree' || kind === 'rock');
      if (!layer) continue;
      layer.hidden = new Uint8Array(layer.count);
      layers.push(layer);
      if (kind === 'drift' || kind === 'snowman') {
        fadingDecorLayers.push({ layer, castsShadow });
      }
      clearableLayers.push({ layer, margin: DECOR_MARGIN });
      items.forEach(({ scale }, index) => {
        const cell = layer.cellIndices[index];
        const entry = { layer, index, kind, radius: kind === 'tree' ? 0.3 : scale * 0.6 };
        uncrushed.set(cell, [...(uncrushed.get(cell) ?? []), entry]);
      });
    }
  }

  /** Half of its tiles are enough: a track can be just one tile wide. */
  const isMostlyFlat = (terrainTypes: Uint8Array, cells: Int32Array, index: number): boolean => {
    let flattened = 0;
    for (let i = index * 4; i < index * 4 + 4; i++) {
      if (terrainTypes[cells[i]] === TerrainKind.FlattenedCrops) flattened++;
    }
    return flattened >= 2;
  };

  const lastLayerSigs = new Int32Array(layers.length);
  lastLayerSigs.fill(-1);
  let lastShowAll = false;

  const syncFow: FoliagePropsVisuals['syncFow'] = (fowGrid, terrainTypes, omniscient, fowEnabled) => {
    if (layers.length === 0) return;
    const showAll = omniscient || !fowEnabled || fowGrid.length < mapWidth * mapHeight;
    const showAllChanged = showAll !== lastShowAll;
    lastShowAll = showAll;

    for (let l = 0; l < layers.length; l++) {
      const layer = layers[l];
      const { mesh, count, cellIndices, baseMatrices, baseColors, hidden, coveredCells } = layer;
      let sig = showAll ? -2 : 17;
      if (!showAll) {
        for (let i = 0; i < count; i++) {
          sig = (sig * 31 + fowGrid[cellIndices[i]]) | 0;
        }
      }
      if (coveredCells) {
        // Crops never stand up again, so their number tells whether any changed.
        let flattened = 0;
        for (let i = 0; i < coveredCells.length; i++) {
          if (terrainTypes[coveredCells[i]] === TerrainKind.FlattenedCrops) flattened++;
        }
        sig = (sig * 31 + flattened) | 0;
      }
      if (!showAllChanged && sig === lastLayerSigs[l]) continue;
      lastLayerSigs[l] = sig;

      const matArr = mesh.instanceMatrix.array as Float32Array;
      const colArr = mesh.instanceColor ? (mesh.instanceColor.array as Float32Array) : null;
      let out = 0;
      for (let i = 0; i < count; i++) {
        const state = showAll ? FowState.Visible : fowGrid[cellIndices[i]];
        if (state === FowState.Unexplored || hidden?.[i]) continue;
        const srcM = i * 16;
        const dstM = out * 16;
        for (let k = 0; k < 16; k++) {
          matArr[dstM + k] = baseMatrices[srcM + k];
        }
        const isFlat = coveredCells !== undefined && isMostlyFlat(terrainTypes, coveredCells, i);
        if (isFlat) matArr[dstM + 5] *= FLATTENED_CROP_HEIGHT;
        if (colArr) {
          const c3 = i * 3;
          const dstC = out * 3;
          const mul =
            (state === FowState.Shroud ? 0.44 : 1.0) * (isFlat ? FLATTENED_CROP_BRIGHTNESS : 1.0);
          colArr[dstC] = baseColors[c3] * mul;
          colArr[dstC + 1] = baseColors[c3 + 1] * mul;
          colArr[dstC + 2] = baseColors[c3 + 2] * mul;
        }
        out++;
      }
      mesh.count = out;
      if (out > 0) {
        mesh.instanceMatrix.clearUpdateRanges();
        mesh.instanceMatrix.addUpdateRange(0, out * 16);
        mesh.instanceMatrix.needsUpdate = true;
        if (mesh.instanceColor) {
          mesh.instanceColor.clearUpdateRanges();
          mesh.instanceColor.addUpdateRange(0, out * 3);
          mesh.instanceColor.needsUpdate = true;
        }
      }
    }
  };

  const crushed = { matrix: new THREE.Matrix4(), step: new THREE.Matrix4(), axis: new THREE.Vector3() };
  type CrushedItem = {
    layer: InstancedPropLayer;
    layerIdx: number;
    index: number;
    kind: DecorKind;
    heading: number;
    tick: number;
    origMatrix: Float32Array;
  };
  const crushedLog: CrushedItem[] = [];
  const allUncrushedEntries: Array<{
    cell: number;
    layer: InstancedPropLayer;
    index: number;
    kind: DecorKind;
    radius: number;
  }> = [];
  for (const [cell, list] of uncrushed.entries()) {
    for (const e of list) allUncrushedEntries.push({ cell, ...e });
  }

  /** A tree falls over in the direction of the tank, and anything else is pressed into the ground. */
  const crush = (
    layer: InstancedPropLayer,
    index: number,
    kind: DecorKind,
    heading: number,
    tick: number
  ): void => {
    const origMatrix = layer.baseMatrices.slice(index * 16, index * 16 + 16);
    const { matrix, step, axis } = crushed;
    matrix.fromArray(layer.baseMatrices, index * 16);
    const [x, y, z] = [matrix.elements[12], matrix.elements[13], matrix.elements[14]];
    matrix.setPosition(0, 0, 0);
    if (kind === 'tree') {
      axis.set(Math.sin(heading), 0, -Math.cos(heading));
      matrix.premultiply(step.makeRotationAxis(axis, Math.PI / 2 - 0.06));
      matrix.premultiply(step.makeScale(1, 0.32, 1));
      matrix.premultiply(step.makeTranslation(x, y + 0.16, z));
    } else {
      matrix.premultiply(step.makeScale(1.2, CRUSHED_HEIGHT[kind], 1.2));
      matrix.premultiply(step.makeTranslation(x, y, z));
    }
    matrix.toArray(layer.baseMatrices, index * 16);
    const layerIdx = layers.indexOf(layer);
    lastLayerSigs[layerIdx] = -1;
    crushedLog.push({ layer, layerIdx, index, kind, heading, tick, origMatrix });
  };

  const crushUnder = (x: number, z: number, heading: number, simTick = 0): void => {
    if (uncrushed.size === 0) return;
    for (let iz = Math.floor(z) - 2; iz <= Math.floor(z) + 2; iz++) {
      for (let ix = Math.floor(x) - 2; ix <= Math.floor(x) + 2; ix++) {
        const cell = iz * mapWidth + ix;
        const items = uncrushed.get(cell);
        if (!items) continue;
        const left = items.filter(({ layer, index, kind, radius }) => {
          const dx = layer.baseMatrices[index * 16 + 12] - x;
          const dz = layer.baseMatrices[index * 16 + 14] - z;
          if (Math.hypot(dx, dz) > CRUSH_REACH + radius) return true;
          crush(layer, index, kind, heading, simTick);
          return false;
        });
        if (left.length > 0) uncrushed.set(cell, left);
        else uncrushed.delete(cell);
      }
    }
  };

  const invalidateFoliage = (): void => {
    lastLayerSigs.fill(-1);
  };

  const rebuildUncrushed = (): void => {
    const crushedKeys = new Set(crushedLog.map((c) => `${c.layerIdx}:${c.index}`));
    uncrushed.clear();
    for (const e of allUncrushedEntries) {
      const layerIdx = layers.indexOf(e.layer);
      if (crushedKeys.has(`${layerIdx}:${e.index}`)) continue;
      const list = uncrushed.get(e.cell);
      const entry = { layer: e.layer, index: e.index, kind: e.kind, radius: e.radius };
      if (list) list.push(entry);
      else uncrushed.set(e.cell, [entry]);
    }
  };

  const rewindCrushed = (maxTick: number): void => {
    let changed = false;
    for (let i = crushedLog.length - 1; i >= 0; i--) {
      const item = crushedLog[i];
      if (item.tick <= maxTick) continue;
      item.layer.baseMatrices.set(item.origMatrix, item.index * 16);
      lastLayerSigs[item.layerIdx] = -1;
      crushedLog.splice(i, 1);
      changed = true;
    }
    if (changed) rebuildUncrushed();
  };

  const exportCrushed = (): FoliageCrushedSnapshot => ({
    items: crushedLog.map((c) => ({
      layerIdx: c.layerIdx,
      index: c.index,
      kind: c.kind,
      heading: c.heading,
      tick: c.tick,
    })),
  });

  const restoreCrushed = (snap: FoliageCrushedSnapshot | undefined): void => {
    for (let i = crushedLog.length - 1; i >= 0; i--) {
      const item = crushedLog[i];
      item.layer.baseMatrices.set(item.origMatrix, item.index * 16);
      lastLayerSigs[item.layerIdx] = -1;
    }
    crushedLog.length = 0;
    if (snap) {
      for (const s of snap.items) {
        const layer = layers[s.layerIdx];
        if (!layer || s.index < 0 || s.index >= layer.count) continue;
        crush(layer, s.index, s.kind, s.heading, s.tick);
      }
    }
    rebuildUncrushed();
    invalidateFoliage();
  };

  const clearUnder = (footprints: readonly Footprint[]): void => {
    for (const { layer, margin } of clearableLayers) {
      for (let i = 0; i < layer.count; i++) {
        const x = layer.baseMatrices[i * 16 + 12];
        const z = layer.baseMatrices[i * 16 + 14];
        layer.hidden![i] = footprints.some(
          (f) => Math.abs(x - f.x) < f.halfX + margin && Math.abs(z - f.z) < f.halfZ + margin
        )
          ? 1
          : 0;
      }
      lastLayerSigs[layers.indexOf(layer)] = -1;
    }
  };

  const setCanopyVisible = (visible: boolean, zoom?: number): void => {
    // Keep 3D forest trees (conifers, broadleafs, palms) AND cliff rocks visible at strategic zoom.
    if (coniferLayer) coniferLayer.mesh.visible = true;
    if (broadleafLayer) broadleafLayer.mesh.visible = true;
    if (palmLayer) palmLayer.mesh.visible = true;
    if (rockLayer) rockLayer.mesh.visible = true;
    // Smoothly fade out purely decorative shrubs/snowdrifts/snowmen with altitude instead of popping.
    const fade = visible ? (zoom === undefined ? 1 : decorFade(zoom)) : 0;
    const isFading = fade < 0.995;
    for (const { layer, castsShadow } of fadingDecorLayers) {
      const mat = layer.mesh.material as THREE.MeshLambertMaterial;
      if (mat.transparent !== isFading) {
        mat.transparent = isFading;
        mat.depthWrite = !isFading;
        mat.needsUpdate = true;
      }
      mat.opacity = fade;
      layer.mesh.visible = fade > 0.005;
      layer.mesh.castShadow = castsShadow && fade > 0.05;
    }
  };

  const occupied = layers
    .filter((layer) => !clearableLayers.some((c) => c.layer === layer && c.margin !== DECOR_MARGIN))
    .flatMap(({ count, baseMatrices }) =>
      Array.from({ length: count }, (_, i) => {
        const at = i * 16;
        const scale = Math.hypot(baseMatrices[at], baseMatrices[at + 2]);
        return { x: baseMatrices[at + 12], z: baseMatrices[at + 14], radius: scale * 0.7 };
      })
    );

  return {
    group,
    occupied,
    setCanopyVisible,
    syncFow,
    clearUnder,
    crushUnder,
    invalidateFoliage,
    rewindCrushed,
    exportCrushed,
    restoreCrushed,
    dispose: () => {
      for (const g of ownedGeos) g.dispose();
      for (const m of ownedMats) m.dispose();
    },
  };
}
