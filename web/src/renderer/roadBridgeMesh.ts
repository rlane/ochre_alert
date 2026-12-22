import * as THREE from 'three';
import { TerrainKind } from '../bridge/abi';
import type {
  BridgeSpan,
  CrosswalkMarker,
  MapFeatures,
  RiverSpline,
  RoadJunctionArm,
  RoadKind,
  RoadPolyline,
  UrbanPlaza,
} from '../bridge/mapFeatures';
import type { ProceduralTextureSuite } from './proceduralTextures';

const WATER_LEVEL_Y = 0.28;
const WALL_BOTTOM_Y = -0.85;

interface MeshBuilder {
  positions: number[];
  normals: number[];
  uvs: number[];
  colors: number[];
}

function createBuilder(): MeshBuilder {
  return { positions: [], normals: [], uvs: [], colors: [] };
}

function pushTri(
  b: MeshBuilder,
  ax: number, ay: number, az: number, au: number, av: number,
  bx: number, by: number, bz: number, bu: number, bv: number,
  cx: number, cy: number, cz: number, cu: number, cv: number,
  r = 1, g = 1, bl = 1,
  a0 = 1, a1 = 1, a2 = 1
): void {
  const e1x = bx - ax;
  const e1y = by - ay;
  const e1z = bz - az;
  const e2x = cx - ax;
  const e2y = cy - ay;
  const e2z = cz - az;
  let nx = e1y * e2z - e1z * e2y;
  let ny = e1z * e2x - e1x * e2z;
  let nz = e1x * e2y - e1y * e2x;
  const len = Math.hypot(nx, ny, nz) || 1;
  nx /= len;
  ny /= len;
  nz /= len;

  b.positions.push(ax, ay, az, bx, by, bz, cx, cy, cz);
  b.normals.push(nx, ny, nz, nx, ny, nz, nx, ny, nz);
  b.uvs.push(au, av, bu, bv, cu, cv);
  b.colors.push(r, g, bl, a0, r, g, bl, a1, r, g, bl, a2);
}

/**
 * Pushes a quad (a -> b -> c -> d) automatically oriented so its face normal agrees with
 * the desired outward/upward vector `(wantNx, wantNy, wantNz)` — eliminating any chance of
 * inverted winding / back-face culling!
 */
function pushQuad(
  b: MeshBuilder,
  ax: number, ay: number, az: number, au: number, av: number,
  bx: number, by: number, bz: number, bu: number, bv: number,
  cx: number, cy: number, cz: number, cu: number, cv: number,
  dx: number, dy: number, dz: number, du: number, dv: number,
  r = 1, g = 1, bl = 1,
  aa = 1, ab = 1, ac = 1, ad = 1,
  wantNx = 0, wantNy = 1, wantNz = 0
): void {
  const e1x = bx - ax;
  const e1y = by - ay;
  const e1z = bz - az;
  const e2x = cx - ax;
  const e2y = cy - ay;
  const e2z = cz - az;
  const nx = e1y * e2z - e1z * e2y;
  const ny = e1z * e2x - e1x * e2z;
  const nz = e1x * e2y - e1y * e2x;
  if (nx * wantNx + ny * wantNy + nz * wantNz >= 0) {
    pushTri(b, ax, ay, az, au, av, bx, by, bz, bu, bv, cx, cy, cz, cu, cv, r, g, bl, aa, ab, ac);
    pushTri(b, ax, ay, az, au, av, cx, cy, cz, cu, cv, dx, dy, dz, du, dv, r, g, bl, aa, ac, ad);
  } else {
    pushTri(b, ax, ay, az, au, av, dx, dy, dz, du, dv, cx, cy, cz, cu, cv, r, g, bl, aa, ad, ac);
    pushTri(b, ax, ay, az, au, av, cx, cy, cz, cu, cv, bx, by, bz, bu, bv, r, g, bl, aa, ac, ab);
  }
}

function pushTriOriented(
  b: MeshBuilder,
  ax: number, ay: number, az: number, au: number, av: number,
  bx: number, by: number, bz: number, bu: number, bv: number,
  cx: number, cy: number, cz: number, cu: number, cv: number,
  r = 1, g = 1, bl = 1,
  wantNx = 0, wantNy = 1, wantNz = 0
): void {
  const e1x = bx - ax;
  const e1y = by - ay;
  const e1z = bz - az;
  const e2x = cx - ax;
  const e2y = cy - ay;
  const e2z = cz - az;
  const nx = e1y * e2z - e1z * e2y;
  const ny = e1z * e2x - e1x * e2z;
  const nz = e1x * e2y - e1y * e2x;
  if (nx * wantNx + ny * wantNy + nz * wantNz >= 0) {
    pushTri(b, ax, ay, az, au, av, bx, by, bz, bu, bv, cx, cy, cz, cu, cv, r, g, bl);
  } else {
    pushTri(b, ax, ay, az, au, av, cx, cy, cz, cu, cv, bx, by, bz, bu, bv, r, g, bl);
  }
}

function finalizeGeometry(b: MeshBuilder, includeAlpha = false): THREE.BufferGeometry | null {
  if (b.positions.length === 0) return null;
  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.Float32BufferAttribute(b.positions, 3));
  geo.setAttribute('normal', new THREE.Float32BufferAttribute(b.normals, 3));
  geo.setAttribute('uv', new THREE.Float32BufferAttribute(b.uvs, 2));
  if (includeAlpha) {
    geo.setAttribute('color', new THREE.Float32BufferAttribute(b.colors, 4));
  } else {
    const nVerts = b.positions.length / 3;
    const rgb = new Float32Array(nVerts * 3);
    for (let i = 0; i < nVerts; i++) {
      rgb[i * 3] = b.colors[i * 4];
      rgb[i * 3 + 1] = b.colors[i * 4 + 1];
      rgb[i * 3 + 2] = b.colors[i * 4 + 2];
    }
    geo.setAttribute('color', new THREE.Float32BufferAttribute(rgb, 3));
  }
  return geo;
}

/**
 * Computes exact bridge ramp length matching `appendBridge3D`.
 */
function bridgeRampLen(br: BridgeSpan): number {
  const spanLen = Math.hypot(br.x1 - br.x0, br.z1 - br.z0);
  return Math.max(1.5, Math.min(br.ramp_len || 2.5, spanLen * 0.3));
}

/**
 * Returns true if world point (x, z) falls inside any oriented bridge (optionally including full ramps).
 */
function isPointInAnyBridge(
  x: number,
  z: number,
  bridges: readonly BridgeSpan[],
  lengthMargin = 0.0,
  widthFactor = 0.54,
  includeRamps = false
): boolean {
  for (let i = 0; i < bridges.length; i++) {
    const br = bridges[i];
    const dx = br.x1 - br.x0;
    const dz = br.z1 - br.z0;
    const len = Math.hypot(dx, dz);
    if (len < 0.01) continue;
    const ux = dx / len;
    const uz = dz / len;
    const px = x - br.x0;
    const pz = z - br.z0;
    const along = px * ux + pz * uz;
    const across = Math.abs(-px * uz + pz * ux);
    const rampExt = includeRamps ? bridgeRampLen(br) : 0;
    if (
      along >= -lengthMargin - rampExt &&
      along <= len + lengthMargin + rampExt &&
      across <= br.width * widthFactor
    ) {
      return true;
    }
  }
  return false;
}

/**
 * Finds the paved road approaching a bridge mouth point `(mx, mz)` so the bridge's
 * tapered ramp toe matches the highway's exact width and curb width 1:1 (zero gap/step!).
 */
function findApproachingRoadSpec(
  mx: number,
  mz: number,
  allRoads: readonly RoadPolyline[],
  fallbackHalfW: number
): { halfW: number; curbW: number } {
  let bestDist = Math.max(5.5, fallbackHalfW * 2.1);
  let bestHalfW = fallbackHalfW;
  let bestCurbW = fallbackHalfW >= 2.8 ? 0.38 : 0.34;
  for (let r = 0; r < allRoads.length; r++) {
    const rd = allRoads[r];
    if (rd.kind === 'DirtTrack') continue;
    const pts = rd.points;
    for (let s = 0; s < pts.length - 1; s++) {
      const [ax, az] = pts[s];
      const [bx, bz] = pts[s + 1];
      const dx = bx - ax;
      const dz = bz - az;
      const len2 = dx * dx + dz * dz;
      if (len2 < 1e-6) continue;
      const t = Math.max(0, Math.min(1, ((mx - ax) * dx + (mz - az) * dz) / len2));
      const d = Math.hypot(mx - (ax + dx * t), mz - (az + dz * t));
      if (d < bestDist) {
        bestDist = d;
        bestHalfW = Math.min(fallbackHalfW, rd.width * 0.5);
        bestCurbW = rd.kind === 'Highway' ? (rd.width >= 5.5 ? 0.38 : 0.34) : (rd.width >= 4.2 ? 0.32 : 0.28);
      }
    }
  }
  return { halfW: bestHalfW, curbW: bestCurbW };
}

/**
 * Precomputed AABBs for road polylines cached per `MapFeatures` so frequent crater surface
 * queries (`sampleVisualSurfaceInfo`) reject distant roads in O(1) without scanning segments.
 */
const roadAabbCache = new WeakMap<readonly RoadPolyline[], Float32Array>();

function getRoadAabbs(roads: readonly RoadPolyline[]): Float32Array {
  let cached = roadAabbCache.get(roads);
  if (cached) return cached;
  cached = new Float32Array(roads.length * 4);
  for (let r = 0; r < roads.length; r++) {
    const pts = roads[r].points;
    let minX = Infinity;
    let maxX = -Infinity;
    let minZ = Infinity;
    let maxZ = -Infinity;
    for (let i = 0; i < pts.length; i++) {
      const px = pts[i][0];
      const pz = pts[i][1];
      if (px < minX) minX = px;
      if (px > maxX) maxX = px;
      if (pz < minZ) minZ = pz;
      if (pz > maxZ) maxZ = pz;
    }
    const o = r * 4;
    cached[o] = minX;
    cached[o + 1] = maxX;
    cached[o + 2] = minZ;
    cached[o + 3] = maxZ;
  }
  roadAabbCache.set(roads, cached);
  return cached;
}

/**
 * Returns true if point (x, z) falls inside the asphalt width (+ optional pad) of a DIFFERENT paved road
 * (or ANY paved road when `selfIdx < 0`), so curbs & shoulder lines stop cleanly at intersections!
 */
function isPointInOtherPavedRoad(
  x: number,
  z: number,
  selfIdx: number,
  allRoads: readonly RoadPolyline[],
  pad = 0.08
): boolean {
  const aabbs = getRoadAabbs(allRoads);
  for (let r = 0; r < allRoads.length; r++) {
    if (r === selfIdx) continue;
    const other = allRoads[r];
    if (other.kind === 'DirtTrack') continue;
    const halfW = other.width * 0.5 + pad;
    const o = r * 4;
    if (x < aabbs[o] - halfW || x > aabbs[o + 1] + halfW || z < aabbs[o + 2] - halfW || z > aabbs[o + 3] + halfW) {
      continue;
    }
    const pts = other.points;
    for (let s = 0; s < pts.length - 1; s++) {
      const [ax, az] = pts[s];
      const [bx, bz] = pts[s + 1];
      const dx = bx - ax;
      const dz = bz - az;
      const len2 = dx * dx + dz * dz;
      if (len2 < 1e-6) continue;
      const t = Math.max(0, Math.min(1, ((x - ax) * dx + (z - az) * dz) / len2));
      const d = Math.hypot(x - (ax + dx * t), z - (az + dz * t));
      if (d <= halfW) return true;
    }
  }
  return false;
}

/**
 * Returns true if point (x, z) falls within the mouth of any `DirtTrack` (so paved highway curbs
 * and shoulder lines open cleanly into a driveway curb-cut apron — Ticket 3!).
 */
function isPointNearDirtTrack(
  x: number,
  z: number,
  allRoads: readonly RoadPolyline[],
  pad = 0.22
): boolean {
  const aabbs = getRoadAabbs(allRoads);
  for (let r = 0; r < allRoads.length; r++) {
    const rd = allRoads[r];
    if (rd.kind !== 'DirtTrack') continue;
    const halfW = rd.width * 0.5 + pad;
    const o = r * 4;
    if (x < aabbs[o] - halfW || x > aabbs[o + 1] + halfW || z < aabbs[o + 2] - halfW || z > aabbs[o + 3] + halfW) {
      continue;
    }
    const pts = rd.points;
    for (let s = 0; s < pts.length - 1; s++) {
      const [ax, az] = pts[s];
      const [bx, bz] = pts[s + 1];
      const dx = bx - ax;
      const dz = bz - az;
      const len2 = dx * dx + dz * dz;
      if (len2 < 1e-6) continue;
      const t = Math.max(0, Math.min(1, ((x - ax) * dx + (z - az) * dz) / len2));
      const d = Math.hypot(x - (ax + dx * t), z - (az + dz * t));
      if (d <= halfW) return true;
    }
  }
  return false;
}

/**
 * Samples terrain height along an oriented bridge deck/ramp so road ribbons and bridge
 * ramps align seamlessly with the sim's flat deck height.
 */
function sampleTerrainSafe(
  x: number,
  z: number,
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array
): number {
  const fx = Math.max(0, Math.min(mapWidth - 1.001, x));
  const fz = Math.max(0, Math.min(mapHeight - 1.001, z));
  const x0 = fx | 0;
  const z0 = fz | 0;
  const x1 = Math.min(mapWidth - 1, x0 + 1);
  const z1 = Math.min(mapHeight - 1, z0 + 1);
  const tx = fx - x0;
  const tz = fz - z0;
  const h00 = heights[z0 * mapWidth + x0];
  const h10 = heights[z0 * mapWidth + x1];
  const h01 = heights[z1 * mapWidth + x0];
  const h11 = heights[z1 * mapWidth + x1];
  const hx0 = h00 + (h10 - h00) * tx;
  const hx1 = h01 + (h11 - h01) * tx;
  return hx0 + (hx1 - hx0) * tz;
}

/**
 * Returns true if point (px, pz) falls inside the asphalt of a NON-adjacent segment of the SAME road
 * (eliminates '+' white curb crosshairs at sharp 45°/90° polyline elbows!).
 */
function isPointInSelfRoadOtherSegment(
  px: number,
  pz: number,
  segIdx: number,
  pts: readonly [number, number][],
  halfW: number
): boolean {
  for (let j = 0; j < pts.length - 1; j++) {
    if (Math.abs(j - segIdx) <= 1) continue;
    const [ax, az] = pts[j];
    const [bx, bz] = pts[j + 1];
    const dx = bx - ax;
    const dz = bz - az;
    const len2 = dx * dx + dz * dz;
    if (len2 < 1e-6) continue;
    const t = Math.max(0, Math.min(1, ((px - ax) * dx + (pz - az) * dz) / len2));
    const d = Math.hypot(px - (ax + dx * t), pz - (az + dz * t));
    if (d <= halfW) return true;
  }
  return false;
}

/**
 * Returns true if (px, pz) sits within a zebra crosswalk band (with crisp breathing margin
 * so dashed centerlines & double-yellow lines never crowd crosswalk stripes — Ticket 2!).
 */
function isPointNearCrosswalk(
  px: number,
  pz: number,
  crosswalks: readonly CrosswalkMarker[]
): boolean {
  for (let i = 0; i < crosswalks.length; i++) {
    const cw = crosswalks[i];
    const ux = Math.cos(cw.angle_rad);
    const uz = Math.sin(cw.angle_rad);
    const dx = px - cw.x;
    const dz = pz - cw.z;
    const along = Math.abs(dx * ux + dz * uz);
    const across = Math.abs(-dx * uz + dz * ux);
    if (along <= 1.85 && across <= cw.width * 0.68) return true;
  }
  return false;
}

/**
 * Catmull-Rom 1D interpolation between p1 and p2 given neighbors p0, p3.
 */
function catmullRom(p0: number, p1: number, p2: number, p3: number, t: number): number {
  const t2 = t * t;
  const t3 = t2 * t;
  return (
    0.5 *
    (2 * p1 +
      (-p0 + p2) * t +
      (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2 +
      (-p0 + 3 * p1 - 3 * p2 + p3) * t3)
  );
}
/**
 * Computes road ribbon height at (x, z), keeping dry roads cleanly above ground and never dipping
 * into river troughs near bridge ramps.
 */
function sampleRoadSurfaceY(
  x: number,
  z: number,
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  riverSdf: Float32Array
): number {
  const h = sampleTerrainSafe(x, z, mapWidth, mapHeight, heights);
  const sdf = sampleTerrainSafe(x, z, mapWidth, mapHeight, riverSdf);
  return Math.max(sdf < 0.4 ? WATER_LEVEL_Y + 0.55 : h, h);
}

/**
 * Builds an oriented road polyline (at 0°, ±45°, 90°, or curved paths!) with smooth mitered
 * joints, textured asphalt, beveled concrete curbs, lane lines, and painted zebra crosswalks.
 */
function appendRoadPolyline(
  roadIdx: number,
  allRoads: readonly RoadPolyline[],
  bridges: readonly BridgeSpan[],
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  riverSdf: Float32Array,
  asphaltBuilder: MeshBuilder,
  curbBuilder: MeshBuilder,
  markingBuilder: MeshBuilder,
  dirtBuilder: MeshBuilder
): void {
  const road = allRoads[roadIdx];
  // Exact parametric splits where this road crosses a bridge's ramp-toe plane
  const rawPts = road.points;
  if (rawPts.length < 2) return;

  const halfW = road.width * 0.5;
  const isDirt = road.kind === 'DirtTrack';
  const isHighway = road.kind === 'Highway';
  const curbW = isDirt ? 0 : isHighway ? (road.width >= 5.5 ? 0.38 : 0.34) : (road.width >= 4.2 ? 0.32 : 0.28);
  const roadLift = isDirt ? 0.065 : 0.135;

  // Subdivide segments finely (~0.65 world units) while keeping interior bend miter zones clean
  // AND insert exact intersection vertices at every bridge ramp-toe plane!
  const pts: [number, number][] = [];
  const pushUnique = (x: number, z: number) => {
    if (pts.length > 0) {
      const prev = pts[pts.length - 1];
      if (Math.hypot(x - prev[0], z - prev[1]) < 0.025) return;
    }
    pts.push([x, z]);
  };
  for (let i = 0; i < rawPts.length - 1; i++) {
    const [ax, az] = rawPts[i];
    const [bx, bz] = rawPts[i + 1];
    const segLen = Math.hypot(bx - ax, bz - az);
    const ts: number[] = [0, 1];
    // Keep intermediate subdivision vertices outside inner-corner miter zones (~3.4m from interior bends)
    // so inner curbs & shoulder lines NEVER fold backward into an 'X' or '#' overlap at 45°/90° bends!
    const startCornerMargin = !isDirt && i > 0 ? Math.min(segLen * 0.45, halfW + curbW + 0.85) : 0;
    const endCornerMargin =
      !isDirt && i + 1 < rawPts.length - 1 ? Math.min(segLen * 0.45, halfW + curbW + 0.85) : 0;
    const steps = Math.max(1, Math.ceil(segLen / 0.65));
    for (let s = 1; s < steps; s++) {
      const t = s / steps;
      const dStart = t * segLen;
      const dEnd = (1 - t) * segLen;
      if (dStart < startCornerMargin || dEnd < endCornerMargin) continue;
      ts.push(t);
    }

    // Exact parametric splits where this road crosses a bridge's ramp-toe plane
    if (road.kind !== 'DirtTrack') {
      const sdx = bx - ax;
      const sdz = bz - az;
      for (let b = 0; b < bridges.length; b++) {
        const br = bridges[b];
        const bdx = br.x1 - br.x0;
        const bdz = br.z1 - br.z0;
        const bLen = Math.hypot(bdx, bdz);
        if (bLen < 0.5) continue;
        const ux = bdx / bLen;
        const uz = bdz / bLen;
        const rLen = bridgeRampLen(br);
        const a0 = (ax - br.x0) * ux + (az - br.z0) * uz;
        const da = sdx * ux + sdz * uz;
        if (Math.abs(da) < 1e-4) continue;
        for (const targetS of [-rLen, bLen + rLen]) {
          const t = (targetS - a0) / da;
          if (t > 0.001 && t < 0.999) {
            const ix = ax + sdx * t;
            const iz = az + sdz * t;
            const across = Math.abs(-(ix - br.x0) * uz + (iz - br.z0) * ux);
            if (across <= br.width * 0.85) ts.push(t);
          }
        }
      }
    }

    ts.sort((a, b) => a - b);
    for (let k = 0; k < ts.length - 1; k++) {
      const t = ts[k];
      pushUnique(ax + (bx - ax) * t, az + (bz - az) * t);
    }
  }
  pushUnique(rawPts[rawPts.length - 1][0], rawPts[rawPts.length - 1][1]);

  // Precompute smooth clamped miter normals at every ribbon point
  const nPts = pts.length;
  const leftX = new Float32Array(nPts);
  const leftZ = new Float32Array(nPts);
  const miterScale = new Float32Array(nPts);
  const cumDist = new Float32Array(nPts);
  const isCorner = new Uint8Array(nPts);

  for (let i = 0; i < nPts; i++) {
    if (i > 0) {
      cumDist[i] = cumDist[i - 1] + Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]);
    }
    let tx0 = 0;
    let tz0 = 0;
    let tx1 = 0;
    let tz1 = 0;
    if (i > 0) {
      const dx = pts[i][0] - pts[i - 1][0];
      const dz = pts[i][1] - pts[i - 1][1];
      const l = Math.hypot(dx, dz) || 1;
      tx0 = dx / l;
      tz0 = dz / l;
    }
    if (i + 1 < nPts) {
      const dx = pts[i + 1][0] - pts[i][0];
      const dz = pts[i + 1][1] - pts[i][1];
      const l = Math.hypot(dx, dz) || 1;
      tx1 = dx / l;
      tz1 = dz / l;
    }
    if (i === 0) {
      tx0 = tx1;
      tz0 = tz1;
    } else if (i === nPts - 1) {
      tx1 = tx0;
      tz1 = tz0;
    }

    const turnDot = tx0 * tx1 + tz0 * tz1;
    if (i > 0 && i < nPts - 1 && turnDot < 0.96) {
      isCorner[i] = 1;
    }

    // Left-hand normals (-tz, tx)
    const n0x = -tz0;
    const n0z = tx0;
    const n1x = -tz1;
    const n1z = tx1;
    let mx = n0x + n1x;
    let mz = n0z + n1z;
    const mLen = Math.hypot(mx, mz);
    if (mLen < 0.05) {
      leftX[i] = n0x;
      leftZ[i] = n0z;
      miterScale[i] = 1.0;
    } else {
      mx /= mLen;
      mz /= mLen;
      const dot = mx * n0x + mz * n0z;
      leftX[i] = mx;
      leftZ[i] = mz;
      miterScale[i] = Math.min(1.85, 1.0 / Math.max(0.45, dot));
    }
  }

  // Adjacent ribbon segments already share exact mitered edge coordinates `(lx, lz)` / `(rx, rz)`,
  // so no overlapping octagonal elbow disc is needed (eliminates protruding corner flaps & Z-fighting!).
  for (let i = 0; i < nPts - 1; i++) {
    const mx = (pts[i][0] + pts[i + 1][0]) * 0.5;
    const mz = (pts[i][1] + pts[i + 1][1]) * 0.5;
    // Skip paved road segments inside any bridge + ramp span (bridge ramp welds coincidently at exact ramp toe!)
    if (!isDirt && isPointInAnyBridge(mx, mz, bridges, -0.02, 0.62, true)) continue;
    if (isDirt && isPointInAnyBridge(mx, mz, bridges, 0.0, 0.58, true)) continue;

    const w0 = halfW * miterScale[i];
    const w1 = halfW * miterScale[i + 1];

    const lx0 = pts[i][0] + leftX[i] * w0;
    const lz0 = pts[i][1] + leftZ[i] * w0;
    const rx0 = pts[i][0] - leftX[i] * w0;
    const rz0 = pts[i][1] - leftZ[i] * w0;

    const lx1 = pts[i + 1][0] + leftX[i + 1] * w1;
    const lz1 = pts[i + 1][1] + leftZ[i + 1] * w1;
    const rx1 = pts[i + 1][0] - leftX[i + 1] * w1;
    const rz1 = pts[i + 1][1] - leftZ[i + 1] * w1;

    const ly0 = sampleRoadSurfaceY(lx0, lz0, mapWidth, mapHeight, heights, riverSdf) + roadLift;
    const ry0 = sampleRoadSurfaceY(rx0, rz0, mapWidth, mapHeight, heights, riverSdf) + roadLift;
    const ly1 = sampleRoadSurfaceY(lx1, lz1, mapWidth, mapHeight, heights, riverSdf) + roadLift;
    const ry1 = sampleRoadSurfaceY(rx1, rz1, mapWidth, mapHeight, heights, riverSdf) + roadLift;
    // Match center height identically to bridge ramp toe so double-yellow lines never step!
    const cy0 = (ly0 + ry0) * 0.5;
    const cy1 = (ly1 + ry1) * 0.5;

    const v0 = cumDist[i] * 0.18;
    const v1 = cumDist[i + 1] * 0.18;

    if (isDirt) {
      // If dirt track runs deep inside a paved highway, taper alpha cleanly to 0 on asphalt shoulder (Ticket 3!)
      const p0InPaved = isPointInOtherPavedRoad(pts[i][0], pts[i][1], -1, allRoads, -0.45);
      const p1InPaved = isPointInOtherPavedRoad(pts[i + 1][0], pts[i + 1][1], -1, allRoads, -0.45);
      if (p0InPaved && p1InPaved) continue;
      const p0OnEdge = isPointInOtherPavedRoad(pts[i][0], pts[i][1], -1, allRoads, 0.45);
      const p1OnEdge = isPointInOtherPavedRoad(pts[i + 1][0], pts[i + 1][1], -1, allRoads, 0.45);
      const a0 = p0InPaved ? 0.0 : p0OnEdge ? 0.62 : 0.94;
      const a1 = p1InPaved ? 0.0 : p1OnEdge ? 0.62 : 0.94;
      const lift0 = p0OnEdge ? 0.08 : 0.0;
      const lift1 = p1OnEdge ? 0.08 : 0.0;

      // Feathered 3-strip country dirt track (soft alpha 0 at edges -> solid in center!)
      const edgeW0 = (halfW + (p0OnEdge ? 0.95 : 0.55)) * miterScale[i];
      const edgeW1 = (halfW + (p1OnEdge ? 0.95 : 0.55)) * miterScale[i + 1];
      const olx0 = pts[i][0] + leftX[i] * edgeW0;
      const olz0 = pts[i][1] + leftZ[i] * edgeW0;
      const orx0 = pts[i][0] - leftX[i] * edgeW0;
      const orz0 = pts[i][1] - leftZ[i] * edgeW0;
      const olx1 = pts[i + 1][0] + leftX[i + 1] * edgeW1;
      const olz1 = pts[i + 1][1] + leftZ[i + 1] * edgeW1;
      const orx1 = pts[i + 1][0] - leftX[i + 1] * edgeW1;
      const orz1 = pts[i + 1][1] - leftZ[i + 1] * edgeW1;

      const oly0 = sampleRoadSurfaceY(olx0, olz0, mapWidth, mapHeight, heights, riverSdf) + 0.025 + lift0;
      const ory0 = sampleRoadSurfaceY(orx0, orz0, mapWidth, mapHeight, heights, riverSdf) + 0.025 + lift0;
      const oly1 = sampleRoadSurfaceY(olx1, olz1, mapWidth, mapHeight, heights, riverSdf) + 0.025 + lift1;
      const ory1 = sampleRoadSurfaceY(orx1, orz1, mapWidth, mapHeight, heights, riverSdf) + 0.025 + lift1;

      // Core dirt strip
      pushQuad(
        dirtBuilder,
        lx0, ly0 + lift0, lz0, 0.2, v0,
        rx0, ry0 + lift0, rz0, 0.8, v0,
        rx1, ry1 + lift1, rz1, 0.8, v1,
        lx1, ly1 + lift1, lz1, 0.2, v1,
        1, 1, 1, a0, a0, a1, a1
      );
      // Left feather skirt
      pushQuad(
        dirtBuilder,
        olx0, oly0, olz0, 0.0, v0,
        lx0, ly0 + lift0, lz0, 0.2, v0,
        lx1, ly1 + lift1, lz1, 0.2, v1,
        olx1, oly1, olz1, 0.0, v1,
        1, 1, 1, 0.0, a0, a1, 0.0
      );
      // Right feather skirt
      pushQuad(
        dirtBuilder,
        rx0, ry0 + lift0, rz0, 0.8, v0,
        orx0, ory0, orz0, 1.0, v0,
        orx1, ory1, orz1, 1.0, v1,
        rx1, ry1 + lift1, rz1, 0.8, v1,
        1, 1, 1, a0, 0.0, 0.0, a1
      );
      continue;
    }

    // --- Paved Asphalt Road Surface (crowned slightly at center for crisp lighting) ---
    pushQuad(
      asphaltBuilder,
      lx0, ly0, lz0, 0.0, v0,
      pts[i][0], cy0, pts[i][1], 0.5, v0,
      pts[i + 1][0], cy1, pts[i + 1][1], 0.5, v1,
      lx1, ly1, lz1, 0.0, v1,
      1, 1, 1
    );
    pushQuad(
      asphaltBuilder,
      pts[i][0], cy0, pts[i][1], 0.5, v0,
      rx0, ry0, rz0, 1.0, v0,
      rx1, ry1, rz1, 1.0, v1,
      pts[i + 1][0], cy1, pts[i + 1][1], 0.5, v1,
      1, 1, 1
    );

    // --- Raised Concrete Side Curbs (clipped cleanly at road junctions, self-bends & dirt-track curb cuts!) ---
    const inJunction = isPointInOtherPavedRoad(mx, mz, roadIdx, allRoads, 0.14);
    const cw0 = (halfW + curbW) * miterScale[i];
    const cw1 = (halfW + curbW) * miterScale[i + 1];
    const clx0 = pts[i][0] + leftX[i] * cw0;
    const clz0 = pts[i][1] + leftZ[i] * cw0;
    const clx1 = pts[i + 1][0] + leftX[i + 1] * cw1;
    const clz1 = pts[i + 1][1] + leftZ[i + 1] * cw1;
    const crx0 = pts[i][0] - leftX[i] * cw0;
    const crz0 = pts[i][1] - leftZ[i] * cw0;
    const crx1 = pts[i + 1][0] - leftX[i + 1] * cw1;
    const crz1 = pts[i + 1][1] - leftZ[i + 1] * cw1;

    const curbH = 0.075;
    const skirtDrop = 0.16;
    const lMidX = (clx0 + clx1) * 0.5;
    const lMidZ = (clz0 + clz1) * 0.5;
    const rMidX = (crx0 + crx1) * 0.5;
    const rMidZ = (crz0 + crz1) * 0.5;
    // Guard against any backward-folding inner curb or shoulder quad on ultra-tight bends
    const segDirX = pts[i + 1][0] - pts[i][0];
    const segDirZ = pts[i + 1][1] - pts[i][1];
    const leftCurbForward = (clx1 - clx0) * segDirX + (clz1 - clz0) * segDirZ > 0.001;
    const rightCurbForward = (crx1 - crx0) * segDirX + (crz1 - crz0) * segDirZ > 0.001;
    const leftEdgeBlocked =
      !leftCurbForward ||
      inJunction ||
      isPointInOtherPavedRoad(lMidX, lMidZ, roadIdx, allRoads, 0.24) ||
      isPointInSelfRoadOtherSegment(lMidX, lMidZ, i, pts, halfW * 0.96) ||
      isPointNearDirtTrack(lMidX, lMidZ, allRoads, 0.18);
    const rightEdgeBlocked =
      !rightCurbForward ||
      inJunction ||
      isPointInOtherPavedRoad(rMidX, rMidZ, roadIdx, allRoads, 0.24) ||
      isPointInSelfRoadOtherSegment(rMidX, rMidZ, i, pts, halfW * 0.96) ||
      isPointNearDirtTrack(rMidX, rMidZ, allRoads, 0.18);

    if (!leftEdgeBlocked) {
      // Left curb top (+Y) + outer vertical edge (+left normal)
      pushQuad(
        curbBuilder,
        clx0, ly0 + curbH, clz0, 0, v0,
        lx0, ly0 + curbH, lz0, 0.12, v0,
        lx1, ly1 + curbH, lz1, 0.12, v1,
        clx1, ly1 + curbH, clz1, 0, v1,
        0.78, 0.77, 0.74
      );
      pushQuad(
        curbBuilder,
        clx0, ly0 - skirtDrop, clz0, 0, v0,
        clx1, ly1 - skirtDrop, clz1, 0, v1,
        clx1, ly1 + curbH, clz1, 0.1, v1,
        clx0, ly0 + curbH, clz0, 0.1, v0,
        0.56, 0.55, 0.52, 1, 1, 1, 1,
        leftX[i], 0, leftZ[i]
      );
    }
    if (!rightEdgeBlocked) {
      // Right curb top (+Y) + outer vertical edge (-left normal)
      pushQuad(
        curbBuilder,
        rx0, ry0 + curbH, rz0, 0.88, v0,
        crx0, ry0 + curbH, crz0, 1.0, v0,
        crx1, ry1 + curbH, crz1, 1.0, v1,
        rx1, ry1 + curbH, rz1, 0.88, v1,
        0.78, 0.77, 0.74
      );
      pushQuad(
        curbBuilder,
        crx1, ry1 - skirtDrop, crz1, 1.0, v1,
        crx0, ry0 - skirtDrop, crz0, 1.0, v0,
        crx0, ry0 + curbH, crz0, 0.9, v0,
        crx1, ry1 + curbH, crz1, 0.9, v1,
        0.56, 0.55, 0.52, 1, 1, 1, 1,
        -leftX[i], 0, -leftZ[i]
      );
    }

    if (inJunction) continue;

    // --- Painted Lane Lines (double yellow on Highway, crisp dashed white on UrbanStreet!) ---
    const markLift = 0.022;
    const shoulderInset0 = (halfW - 0.22) * miterScale[i];
    const shoulderInset1 = (halfW - 0.22) * miterScale[i + 1];
    const lineHalfW = 0.065;
    const nearCrosswalk = isPointNearCrosswalk(mx, mz, road.crosswalks);

    // Subtle pale white shoulder lines on Highways (clipped strictly at junctions, elbows & dirt curb-cuts!)
    if (isHighway) {
      for (const side of [-1, 1]) {
        if ((side > 0 && leftEdgeBlocked) || (side < 0 && rightEdgeBlocked)) continue;
        const s0 = shoulderInset0 * side;
        const s1 = shoulderInset1 * side;
        const sx0 = pts[i][0] + leftX[i] * s0;
        const sz0 = pts[i][1] + leftZ[i] * s0;
        const sx1 = pts[i + 1][0] + leftX[i + 1] * s1;
        const sz1 = pts[i + 1][1] + leftZ[i + 1] * s1;
        const sMidX = (sx0 + sx1) * 0.5;
        const sMidZ = (sz0 + sz1) * 0.5;
        if (
          isPointInOtherPavedRoad(sMidX, sMidZ, roadIdx, allRoads, 0.25) ||
          isPointInOtherPavedRoad(sx0, sz0, roadIdx, allRoads, 0.18) ||
          isPointInOtherPavedRoad(sx1, sz1, roadIdx, allRoads, 0.18) ||
          isPointInSelfRoadOtherSegment(sMidX, sMidZ, i, pts, halfW * 0.92) ||
          isPointNearDirtTrack(sMidX, sMidZ, allRoads, 0.18)
        ) {
          continue;
        }
        const a0x = sx0 + leftX[i] * (lineHalfW * 0.7);
        const a0z = sz0 + leftZ[i] * (lineHalfW * 0.7);
        const b0x = sx0 - leftX[i] * (lineHalfW * 0.7);
        const b0z = sz0 - leftZ[i] * (lineHalfW * 0.7);
        const a1x = sx1 + leftX[i + 1] * (lineHalfW * 0.7);
        const a1z = sz1 + leftZ[i + 1] * (lineHalfW * 0.7);
        const b1x = sx1 - leftX[i + 1] * (lineHalfW * 0.7);
        const b1z = sz1 - leftZ[i + 1] * (lineHalfW * 0.7);
        const y0 = (side > 0 ? ly0 : ry0) + markLift;
        const y1 = (side > 0 ? ly1 : ry1) + markLift;
        pushQuad(
          markingBuilder,
          a0x, y0, a0z, 0, 0,
          b0x, y0, b0z, 1, 0,
          b1x, y1, b1z, 1, 1,
          a1x, y1, a1z, 0, 1,
          0.78, 0.79, 0.80
        );
      }
      // Classic RA2 Highway Double-Yellow Centerline (break cleanly at crosswalks!)
      if (!nearCrosswalk) for (const off of [-0.11, 0.11]) {
        const o0 = off * miterScale[i];
        const o1 = off * miterScale[i + 1];
        const a0x = pts[i][0] + leftX[i] * (o0 + 0.05);
        const a0z = pts[i][1] + leftZ[i] * (o0 + 0.05);
        const b0x = pts[i][0] + leftX[i] * (o0 - 0.05);
        const b0z = pts[i][1] + leftZ[i] * (o0 - 0.05);
        const a1x = pts[i + 1][0] + leftX[i + 1] * (o1 + 0.05);
        const a1z = pts[i + 1][1] + leftZ[i + 1] * (o1 + 0.05);
        const b1x = pts[i + 1][0] + leftX[i + 1] * (o1 - 0.05);
        const b1z = pts[i + 1][1] + leftZ[i + 1] * (o1 - 0.05);
        pushQuad(
          markingBuilder,
          a0x, cy0 + markLift, a0z, 0, 0,
          b0x, cy0 + markLift, b0z, 1, 0,
          b1x, cy1 + markLift, b1z, 1, 1,
          a1x, cy1 + markLift, a1z, 0, 1,
          0.88, 0.72, 0.22
        );
      }
    } else if (!nearCrosswalk) {
      // Crisp dashed white centerline for Urban Streets (never paints over zebra crosswalks!)
      const dashPhase = ((cumDist[i] + cumDist[i + 1]) * 0.5) % 2.8;
      if (dashPhase < 1.45) {
        const a0x = pts[i][0] + leftX[i] * lineHalfW;
        const a0z = pts[i][1] + leftZ[i] * lineHalfW;
        const b0x = pts[i][0] - leftX[i] * lineHalfW;
        const b0z = pts[i][1] - leftZ[i] * lineHalfW;
        const a1x = pts[i + 1][0] + leftX[i + 1] * lineHalfW;
        const a1z = pts[i + 1][1] + leftZ[i + 1] * lineHalfW;
        const b1x = pts[i + 1][0] - leftX[i + 1] * lineHalfW;
        const b1z = pts[i + 1][1] - leftZ[i + 1] * lineHalfW;
        pushQuad(
          markingBuilder,
          a0x, cy0 + markLift, a0z, 0, 0,
          b0x, cy0 + markLift, b0z, 1, 0,
          b1x, cy1 + markLift, b1z, 1, 1,
          a1x, cy1 + markLift, a1z, 0, 1,
          0.88, 0.89, 0.90
        );
      }
    }
  }

  // Flared dusty gravel transition apron wherever a DirtTrack endpoint meets a paved highway (Ticket 3!)
  if (isDirt && nPts >= 2) {
    const endpoints: [number, number][] = [
      [0, 1],
      [nPts - 1, nPts - 2],
    ];
    for (const [endIdx, prevIdx] of endpoints) {
      const ex = pts[endIdx][0];
      const ez = pts[endIdx][1];
      // Only flare if this endpoint terminates right near a paved road (and not already deep inside it)
      if (
        !isPointInOtherPavedRoad(ex, ez, -1, allRoads, 1.8) ||
        isPointInOtherPavedRoad(ex, ez, -1, allRoads, -0.6)
      ) {
        continue;
      }
      const dx = ex - pts[prevIdx][0];
      const dz = ez - pts[prevIdx][1];
      const l = Math.hypot(dx, dz) || 1;
      const tx = dx / l;
      const tz = dz / l;
      const nx = -tz;
      const nz = tx;
      const apronLen = 1.65;
      const ex2 = ex + tx * apronLen;
      const ez2 = ez + tz * apronLen;
      const wBase = halfW + 0.35;
      const wFlare = halfW + 1.15;
      const y0 = sampleRoadSurfaceY(ex, ez, mapWidth, mapHeight, heights, riverSdf) + 0.145;
      const y1 = sampleRoadSurfaceY(ex2, ez2, mapWidth, mapHeight, heights, riverSdf) + 0.145;
      pushQuad(
        dirtBuilder,
        ex + nx * wBase, y0, ez + nz * wBase, 0.1, 0.0,
        ex - nx * wBase, y0, ez - nz * wBase, 0.9, 0.0,
        ex2 - nx * wFlare, y1, ez2 - nz * wFlare, 1.0, 0.4,
        ex2 + nx * wFlare, y1, ez2 + nz * wFlare, 0.0, 0.4,
        1, 1, 1, 0.82, 0.82, 0.0, 0.0
      );
    }
  }

  // --- Painted Zebra Crosswalks at marked Urban Junctions ---
  for (let c = 0; c < road.crosswalks.length; c++) {
    appendCrosswalk(road.crosswalks[c], mapWidth, mapHeight, heights, riverSdf, markingBuilder);
  }
}

function appendCrosswalk(
  cw: CrosswalkMarker,
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  riverSdf: Float32Array,
  markingBuilder: MeshBuilder
): void {
  const ux = Math.cos(cw.angle_rad);
  const uz = Math.sin(cw.angle_rad);
  const nx = -uz;
  const nz = ux;
  const stripeLen = 0.78;
  const halfLen = stripeLen * 0.5;
  const roadHalf = Math.max(1.2, cw.width * 0.44);
  const count = Math.max(4, Math.floor((roadHalf * 2) / 0.56));
  const spacing = (roadHalf * 2) / count;
  const stripeHalfW = spacing * 0.27;
  const y = sampleRoadSurfaceY(cw.x, cw.z, mapWidth, mapHeight, heights, riverSdf) + 0.165;

  for (let s = 0; s < count; s++) {
    const across = -roadHalf + (s + 0.5) * spacing;
    const cx = cw.x + nx * across;
    const cz = cw.z + nz * across;
    const ax = cx - ux * halfLen + nx * stripeHalfW;
    const az = cz - uz * halfLen + nz * stripeHalfW;
    const bx = cx - ux * halfLen - nx * stripeHalfW;
    const bz = cz - uz * halfLen - nz * stripeHalfW;
    const ccx = cx + ux * halfLen - nx * stripeHalfW;
    const ccz = cz + uz * halfLen - nz * stripeHalfW;
    const dx = cx + ux * halfLen + nx * stripeHalfW;
    const dz = cz + uz * halfLen + nz * stripeHalfW;
    pushQuad(
      markingBuilder,
      ax, y, az, 0, 0,
      bx, y, bz, 1, 0,
      ccx, y, ccz, 1, 1,
      dx, y, dz, 0, 1,
      0.90, 0.90, 0.88
    );
  }
}

/**
 * Returns true if world point `(x, z)` falls inside the exact asphalt surface (+ `pad`) of any
 * 3D bridge span or its tapered approach ramps (matching `appendBridge3D` 1:1!).
 */
function isPointInBridgeAsphalt(
  x: number,
  z: number,
  allRoads: readonly RoadPolyline[],
  bridges: readonly BridgeSpan[],
  pad = 0.0
): boolean {
  for (let i = 0; i < bridges.length; i++) {
    const br = bridges[i];
    const dx = br.x1 - br.x0;
    const dz = br.z1 - br.z0;
    const spanLen = Math.hypot(dx, dz);
    if (spanLen < 0.5) continue;
    const ux = dx / spanLen;
    const uz = dz / spanLen;
    const rampLen = bridgeRampLen(br);
    const along = (x - br.x0) * ux + (z - br.z0) * uz;
    const alongPad = Math.max(0, pad);
    if (along < -rampLen - alongPad || along > spanLen + rampLen + alongPad) continue;

    const halfW = br.width * 0.5;
    let localHalfW = halfW;
    if (along < 0) {
      const startSpec = findApproachingRoadSpec(
        br.x0 - ux * rampLen,
        br.z0 - uz * rampLen,
        allRoads,
        halfW
      );
      const t = Math.max(0, Math.min(1, (along + rampLen) / rampLen));
      localHalfW = startSpec.halfW + (halfW - startSpec.halfW) * t;
    } else if (along > spanLen) {
      const endSpec = findApproachingRoadSpec(
        br.x1 + ux * rampLen,
        br.z1 + uz * rampLen,
        allRoads,
        halfW
      );
      const t = Math.max(0, Math.min(1, (along - spanLen) / rampLen));
      localHalfW = halfW + (endSpec.halfW - halfW) * t;
    }

    const across = Math.abs(-(x - br.x0) * uz + (z - br.z0) * ux);
    if (across <= localHalfW + pad) {
      return true;
    }
  }
  return false;
}

/**
 * Returns true if world point `(x, z)` falls inside the asphalt hub (+ `pad`) of any resolved
 * multi-road junction (including rounded corner fillets).
 */
function isPointInJunctionAsphalt(
  x: number,
  z: number,
  junctions: readonly ResolvedJunction[],
  pad = 0.0
): boolean {
  for (let i = 0; i < junctions.length; i++) {
    const j = junctions[i];
    const poly = j.perimeter;
    if (poly.length < 3) continue;
    const dx = x - j.x;
    const dz = z - j.z;
    const dist = Math.hypot(dx, dz);
    if (dist > j.radius + Math.max(0, pad) + 2.5) continue;
    if (dist <= Math.max(0.01, pad)) return true;

    // Junction hub is star-shaped around `(j.x, j.z)`: shrink query radially by `pad` to expand polygon by `pad`
    const scale = (dist - pad) / dist;
    const qx = j.x + dx * scale;
    const qz = j.z + dz * scale;

    let inside = false;
    for (let a = 0, b = poly.length - 1; a < poly.length; b = a++) {
      const ax = poly[a].x;
      const az = poly[a].z;
      const bx = poly[b].x;
      const bz = poly[b].z;
      if (az > qz !== bz > qz && qx < ((bx - ax) * (qz - az)) / (bz - az) + ax) {
        inside = !inside;
      }
    }
    if (inside) return true;
  }
  return false;
}

/**
 * Builds weathered concrete flagstone Urban Plazas with crisp beveled stone curb rims
 * framing civilian town blocks and connecting flush into adjacent road, junction, and bridge curbs.
 */
function appendUrbanPlaza(
  plaza: UrbanPlaza,
  allRoads: readonly RoadPolyline[],
  bridges: readonly BridgeSpan[],
  junctions: readonly ResolvedJunction[],
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  riverSdf: Float32Array,
  plazaBuilder: MeshBuilder,
  curbBuilder: MeshBuilder
): void {
  const cos = Math.cos(plaza.angle_rad);
  const sin = Math.sin(plaza.angle_rad);
  const hx = plaza.half_x;
  const hz = plaza.half_z;

  const toWorld = (lx: number, lz: number): [number, number] => [
    plaza.x + lx * cos - lz * sin,
    plaza.z + lx * sin + lz * cos,
  ];

  // Subdivide plaza finely (1.25m) so it hugs terrain elevation cleanly with zero grass poke-through
  const segX = Math.max(4, Math.ceil((hx * 2) / 1.25));
  const segZ = Math.max(4, Math.ceil((hz * 2) / 1.25));
  const uvScale = 0.22;
  const minPlazaY = WATER_LEVEL_Y + 0.25;

  for (let iz = 0; iz < segZ; iz++) {
    const lz0 = -hz + (iz / segZ) * (hz * 2);
    const lz1 = -hz + ((iz + 1) / segZ) * (hz * 2);
    for (let ix = 0; ix < segX; ix++) {
      const lx0 = -hx + (ix / segX) * (hx * 2);
      const lx1 = -hx + ((ix + 1) / segX) * (hx * 2);

      const [ax, az] = toWorld(lx0, lz0);
      const [bx, bz] = toWorld(lx0, lz1);
      const [cx, cz] = toWorld(lx1, lz1);
      const [dx, dz] = toWorld(lx1, lz0);

      // Skip plaza tiles strictly inside paved road/junction/bridge asphalt or open water
      // (outer brick edges still tuck cleanly under road curbs & flared bridge parapets!)
      const qmx = (ax + bx + cx + dx) * 0.25;
      const qmz = (az + bz + cz + dz) * 0.25;
      if (
        isPointInOtherPavedRoad(qmx, qmz, -1, allRoads, -0.35) ||
        isPointInBridgeAsphalt(qmx, qmz, allRoads, bridges, -0.35) ||
        isPointInJunctionAsphalt(qmx, qmz, junctions, -0.35) ||
        sampleTerrainSafe(qmx, qmz, mapWidth, mapHeight, riverSdf) < 0.08
      ) {
        continue;
      }

      const ay = Math.max(minPlazaY, sampleTerrainSafe(ax, az, mapWidth, mapHeight, heights)) + 0.075;
      const by = Math.max(minPlazaY, sampleTerrainSafe(bx, bz, mapWidth, mapHeight, heights)) + 0.075;
      const cy = Math.max(minPlazaY, sampleTerrainSafe(cx, cz, mapWidth, mapHeight, heights)) + 0.075;
      const dy = Math.max(minPlazaY, sampleTerrainSafe(dx, dz, mapWidth, mapHeight, heights)) + 0.075;

      pushQuad(
        plazaBuilder,
        ax, ay, az, lx0 * uvScale, lz0 * uvScale,
        bx, by, bz, lx0 * uvScale, lz1 * uvScale,
        cx, cy, cz, lx1 * uvScale, lz1 * uvScale,
        dx, dy, dz, lx1 * uvScale, lz0 * uvScale,
        1, 1, 1
      );
    }
  }

  // Crisp beveled concrete curb perimeter anchoring plaza into meadow and connecting flush into
  // road curbs, junction fillets, and flared bridge approach parapets (zero gaps, zero stubs!).
  const curbW = 0.36;
  const curbTopLift = 0.198; // Matches road curb (+0.210) within 1.2cm -> flush join, zero Z-fighting
  const curbSkirtDrop = 0.16;
  const curbInnerBot = 0.06;

  const corners: [number, number][] = [
    toWorld(-hx, -hz),
    toWorld(-hx, hz),
    toWorld(hx, hz),
    toWorld(hx, -hz),
  ];
  // Local outward unit normals for edges 0..3: (-1,0), (0,+1), (+1,0), (0,-1)
  const localNormals: [number, number][] = [
    [-1, 0],
    [0, 1],
    [1, 0],
    [0, -1],
  ];
  const outNormals: [number, number][] = localNormals.map(([lnx, lnz]) => [
    lnx * cos - lnz * sin,
    lnx * sin + lnz * cos,
  ]);

  const sampleCurbBaseY = (x: number, z: number): number =>
    Math.max(minPlazaY, sampleRoadSurfaceY(x, z, mapWidth, mapHeight, heights, riverSdf));

  // Block strictly on asphalt (+0.06m safety margin) & open water so curbs tuck cleanly inside
  // road/junction/bridge curbs (0.28-0.62m wide) without ever spilling onto dark asphalt!
  const isBlocked = (x: number, z: number): boolean =>
    isPointInOtherPavedRoad(x, z, -1, allRoads, 0.06) ||
    isPointInBridgeAsphalt(x, z, allRoads, bridges, 0.06) ||
    isPointInJunctionAsphalt(x, z, junctions, 0.06) ||
    sampleTerrainSafe(x, z, mapWidth, mapHeight, riverSdf) < 0.08;

  // 1. Emit crisp single-quad 90° outer corner caps wherever a corner is free of roads/bridges
  const cornerEmitted: boolean[] = [false, false, false, false];
  for (let c = 0; c < 4; c++) {
    const prev = (c + 3) & 3;
    const [icx, icz] = corners[c];
    const [pnx, pnz] = outNormals[prev];
    const [cnx, cnz] = outNormals[c];
    const ppx = icx + pnx * curbW;
    const ppz = icz + pnz * curbW;
    const cpx = icx + cnx * curbW;
    const cpz = icz + cnz * curbW;
    const ocx = icx + (pnx + cnx) * curbW;
    const ocz = icz + (pnz + cnz) * curbW;

    if (
      !isBlocked(icx, icz) &&
      !isBlocked(ppx, ppz) &&
      !isBlocked(cpx, cpz) &&
      !isBlocked(ocx, ocz)
    ) {
      cornerEmitted[c] = true;
      const yIc = sampleCurbBaseY(icx, icz) + curbTopLift;
      const yPp = sampleCurbBaseY(ppx, ppz) + curbTopLift;
      const yCp = sampleCurbBaseY(cpx, cpz) + curbTopLift;
      const yOc = sampleCurbBaseY(ocx, ocz) + curbTopLift;

      // Top cap (+Y)
      pushQuad(
        curbBuilder,
        icx, yIc, icz, 0.2, 0.2,
        ppx, yPp, ppz, 0, 0.2,
        ocx, yOc, ocz, 0, 0,
        cpx, yCp, cpz, 0.2, 0,
        0.78, 0.77, 0.74
      );
      // Outer face along prev edge normal
      pushQuad(
        curbBuilder,
        ppx, yPp - curbTopLift - curbSkirtDrop, ppz, 0, 0,
        ocx, yOc - curbTopLift - curbSkirtDrop, ocz, 0, 0.2,
        ocx, yOc, ocz, 0.1, 0.2,
        ppx, yPp, ppz, 0.1, 0,
        0.56, 0.55, 0.52, 1, 1, 1, 1,
        pnx, 0, pnz
      );
      // Outer face along current edge normal
      pushQuad(
        curbBuilder,
        ocx, yOc - curbTopLift - curbSkirtDrop, ocz, 0, 0,
        cpx, yCp - curbTopLift - curbSkirtDrop, cpz, 0, 0.2,
        cpx, yCp, cpz, 0.1, 0.2,
        ocx, yOc, ocz, 0.1, 0,
        0.56, 0.55, 0.52, 1, 1, 1, 1,
        cnx, 0, cnz
      );
    }
  }

  // 2. Emit finely clipped straight curb edges with exact binary-searched joins & diagonal bridge miters
  for (let e = 0; e < 4; e++) {
    const next = (e + 1) & 3;
    const [cx0, cz0] = corners[e];
    const [cx1, cz1] = corners[next];
    const edgeLen = Math.hypot(cx1 - cx0, cz1 - cz0);
    if (edgeLen < 0.05) continue;
    const tx = (cx1 - cx0) / edgeLen;
    const tz = (cz1 - cz0) / edgeLen;
    const [onx, onz] = outNormals[e];

    const ptIn = (s: number): [number, number] => [cx0 + tx * s, cz0 + tz * s];
    const ptOut = (s: number): [number, number] => [
      cx0 + tx * s + onx * curbW,
      cz0 + tz * s + onz * curbW,
    ];
    const pairBlocked = (s: number): boolean => {
      const [ix, iz] = ptIn(s);
      const [ox, oz] = ptOut(s);
      return isBlocked(ix, iz) || isBlocked(ox, oz);
    };

    // If an adjacent edge was blocked right at a corner (flush road-adjacent plaza), extend this
    // edge by up to `curbW` so it tucks cleanly into the adjacent road curb with zero gap!
    const sStart = !cornerEmitted[e] && !pairBlocked(0) ? -curbW : 0;
    const sEnd = !cornerEmitted[next] && !pairBlocked(edgeLen) ? edgeLen + curbW : edgeLen;

    const emitCurbQuad = (sa: number, sb: number): void => {
      if (sb - sa < 0.01) return;
      const [ix0, iz0] = ptIn(sa);
      const [ix1, iz1] = ptIn(sb);
      const [ox0, oz0] = ptOut(sa);
      const [ox1, oz1] = ptOut(sb);

      const base0 = sampleCurbBaseY((ix0 + ox0) * 0.5, (iz0 + oz0) * 0.5);
      const base1 = sampleCurbBaseY((ix1 + ox1) * 0.5, (iz1 + oz1) * 0.5);
      const top0 = base0 + curbTopLift;
      const top1 = base1 + curbTopLift;
      const botOut0 = base0 - curbSkirtDrop;
      const botOut1 = base1 - curbSkirtDrop;
      const botIn0 = base0 + curbInnerBot;
      const botIn1 = base1 + curbInnerBot;

      // Curb top (+Y)
      pushQuad(
        curbBuilder,
        ox0, top0, oz0, 0, sa * 0.18,
        ix0, top0, iz0, 0.12, sa * 0.18,
        ix1, top1, iz1, 0.12, sb * 0.18,
        ox1, top1, oz1, 0, sb * 0.18,
        0.78, 0.77, 0.74
      );
      // Curb outer vertical face (+outNormal)
      pushQuad(
        curbBuilder,
        ox0, botOut0, oz0, 0, sa * 0.18,
        ox1, botOut1, oz1, 0, sb * 0.18,
        ox1, top1, oz1, 0.1, sb * 0.18,
        ox0, top0, oz0, 0.1, sa * 0.18,
        0.56, 0.55, 0.52, 1, 1, 1, 1,
        onx, 0, onz
      );
      // Curb inner vertical face (-outNormal, stepping cleanly down to brick plaza surface)
      pushQuad(
        curbBuilder,
        ix1, botIn1, iz1, 0.1, sb * 0.18,
        ix0, botIn0, iz0, 0.1, sa * 0.18,
        ix0, top0, iz0, 0, sa * 0.18,
        ix1, top1, iz1, 0, sb * 0.18,
        0.64, 0.63, 0.60, 1, 1, 1, 1,
        -onx, 0, -onz
      );
    };

    // Diagonal miter cap when meeting an oblique curb (e.g., flared bridge approach ramp)
    const emitMiterCap = (sSplit: number, dir: 1 | -1): void => {
      const probe = sSplit + dir * 0.015;
      const [pix, piz] = ptIn(probe);
      const [pox, poz] = ptOut(probe);
      const inHit = isBlocked(pix, piz);
      const outHit = isBlocked(pox, poz);
      if (inHit === outHit) return;

      const limit =
        dir > 0
          ? Math.min(sEnd, sSplit + 0.85)
          : Math.max(sStart, sSplit - 0.85);
      if (Math.abs(limit - sSplit) < 0.015) return;

      let lo = sSplit;
      let hi = limit;
      const testOther = (s: number): boolean => {
        const [px, pz] = inHit ? ptOut(s) : ptIn(s);
        return isBlocked(px, pz);
      };
      // Only emit an oblique miter when the other side stays unblocked at probe AND cleanly hits
      // the same road/bridge boundary within 0.85m (prevents needle triangles on parallel grazes).
      if (testOther(probe) || !testOther(hi)) return;
      for (let iter = 0; iter < 8; iter++) {
        const mid = (lo + hi) * 0.5;
        if (testOther(mid)) {
          hi = mid;
        } else {
          lo = mid;
        }
      }
      const sOther = lo;
      if (Math.abs(sOther - sSplit) < 0.015) return;

      const [ix0, iz0] = ptIn(sSplit);
      const [ox0, oz0] = ptOut(sSplit);
      const base0 = sampleCurbBaseY((ix0 + ox0) * 0.5, (iz0 + oz0) * 0.5);
      const top0 = base0 + curbTopLift;

      if (!inHit) {
        // Inner side continues to sOther while outer side stops at sSplit
        const [ix1, iz1] = ptIn(sOther);
        const base1 = sampleCurbBaseY(ix1, iz1);
        const top1 = base1 + curbTopLift;
        pushTriOriented(
          curbBuilder,
          ix0, top0, iz0, 0.12, 0,
          ox0, top0, oz0, 0, 0,
          ix1, top1, iz1, 0.12, 1,
          0.78, 0.77, 0.74,
          0, 1, 0
        );
        pushQuad(
          curbBuilder,
          ix1, base1 + curbInnerBot, iz1, 0.1, 1,
          ix0, base0 + curbInnerBot, iz0, 0.1, 0,
          ix0, top0, iz0, 0, 0,
          ix1, top1, iz1, 0, 1,
          0.64, 0.63, 0.60, 1, 1, 1, 1,
          -onx, 0, -onz
        );
      } else {
        // Outer side continues to sOther while inner side stops at sSplit
        const [ox1, oz1] = ptOut(sOther);
        const base1 = sampleCurbBaseY(ox1, oz1);
        const top1 = base1 + curbTopLift;
        pushTriOriented(
          curbBuilder,
          ix0, top0, iz0, 0.12, 0,
          ox0, top0, oz0, 0, 0,
          ox1, top1, oz1, 0, 1,
          0.78, 0.77, 0.74,
          0, 1, 0
        );
        pushQuad(
          curbBuilder,
          ox0, base0 - curbSkirtDrop, oz0, 0, 0,
          ox1, base1 - curbSkirtDrop, oz1, 0, 1,
          ox1, top1, oz1, 0.1, 1,
          ox0, top0, oz0, 0.1, 0,
          0.56, 0.55, 0.52, 1, 1, 1, 1,
          onx, 0, onz
        );
      }
    };

    const spanLen = sEnd - sStart;
    const steps = Math.max(8, Math.ceil(spanLen / 0.25));
    let prevS = sStart;
    let prevBlk = pairBlocked(prevS);
    for (let i = 1; i <= steps; i++) {
      const curS = sStart + (spanLen * i) / steps;
      const curBlk = pairBlocked(curS);
      if (!prevBlk && !curBlk) {
        emitCurbQuad(prevS, curS);
      } else if (prevBlk !== curBlk) {
        // Binary search exact boundary to < 1mm precision
        let lo = prevS;
        let hi = curS;
        for (let iter = 0; iter < 8; iter++) {
          const mid = (lo + hi) * 0.5;
          if (pairBlocked(mid) === prevBlk) {
            lo = mid;
          } else {
            hi = mid;
          }
        }
        if (!prevBlk) {
          emitCurbQuad(prevS, lo);
          emitMiterCap(lo, 1);
        } else {
          emitMiterCap(hi, -1);
          emitCurbQuad(hi, curS);
        }
      }
      prevS = curS;
      prevBlk = curBlk;
    }
  }
}

/**
 * Builds smooth Catmull-Rom 3D Cut-Stone Ashlar Masonry River Seawalls with weathered stone
 * coping & clean masonry end-caps along every river segment marked `UrbanSeawall`!
 */
function appendUrbanSeawalls(
  river: RiverSpline,
  bridges: readonly BridgeSpan[],
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  seawallBuilder: MeshBuilder,
  curbBuilder: MeshBuilder
): void {
  const raw = river.points;
  if (raw.length < 2) return;

  // Subdivide river spline smoothly with Catmull-Rom so seawalls curve gracefully with zero kinks!
  interface DenseRiverPt {
    x: number;
    z: number;
    hw: number;
    seawall: boolean;
  }
  const dense: DenseRiverPt[] = [];
  const SUBDIV = 5;
  for (let i = 0; i < raw.length - 1; i++) {
    const p0 = raw[Math.max(0, i - 1)];
    const p1 = raw[i];
    const p2 = raw[i + 1];
    const p3 = raw[Math.min(raw.length - 1, i + 2)];
    const segSeawall = p1.bank_style === 'UrbanSeawall' && p2.bank_style === 'UrbanSeawall';
    const steps = SUBDIV;
    for (let s = 0; s < steps; s++) {
      const t = s / steps;
      dense.push({
        x: catmullRom(p0.x, p1.x, p2.x, p3.x, t),
        z: catmullRom(p0.z, p1.z, p2.z, p3.z, t),
        hw: p1.half_width + (p2.half_width - p1.half_width) * t,
        seawall: segSeawall,
      });
    }
  }
  const lastRaw = raw[raw.length - 1];
  dense.push({
    x: lastRaw.x,
    z: lastRaw.z,
    hw: lastRaw.half_width,
    seawall: lastRaw.bank_style === 'UrbanSeawall',
  });

  const n = dense.length;
  const nxArr = new Float32Array(n);
  const nzArr = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    const p0 = dense[Math.max(0, i - 1)];
    const p1 = dense[Math.min(n - 1, i + 1)];
    const dx = p1.x - p0.x;
    const dz = p1.z - p0.z;
    const len = Math.hypot(dx, dz) || 1;
    nxArr[i] = -dz / len;
    nzArr[i] = dx / len;
  }

  const copeW = 0.88;
  for (const side of [1, -1]) {
    let runDist = 0;
    let prevActive = false;
    let prevBx = 0;
    let prevBz = 0;
    let prevIx = 0;
    let prevIz = 0;
    let prevTopY = 0;
    let prevTanX = 0;
    let prevTanZ = 0;

    for (let i = 0; i < n - 1; i++) {
      const a = dense[i];
      const b = dense[i + 1];
      const segLen = Math.hypot(b.x - a.x, b.z - a.z);
      const bx0 = a.x + nxArr[i] * a.hw * side;
      const bz0 = a.z + nzArr[i] * a.hw * side;
      const bx1 = b.x + nxArr[i + 1] * b.hw * side;
      const bz1 = b.z + nzArr[i + 1] * b.hw * side;
      const midX = (bx0 + bx1) * 0.5;
      const midZ = (bz0 + bz1) * 0.5;

      const active =
        a.seawall &&
        !isPointInAnyBridge(midX, midZ, bridges, 1.1, 0.52, false);

      if (!active) {
        // Cap end of previous seawall run cleanly into riverbank
        if (prevActive) {
          pushQuad(
            seawallBuilder,
            prevBx, WALL_BOTTOM_Y, prevBz, 0, 0,
            prevIx, WALL_BOTTOM_Y, prevIz, 0.35, 0,
            prevIx, prevTopY, prevIz, 0.35, 1,
            prevBx, prevTopY, prevBz, 0, 1,
            0.88, 0.88, 0.88, 1, 1, 1, 1,
            prevTanX, 0, prevTanZ
          );
        }
        prevActive = false;
        runDist += segLen;
        continue;
      }

      const landX0 = a.x + nxArr[i] * (a.hw + 1.5) * side;
      const landZ0 = a.z + nzArr[i] * (a.hw + 1.5) * side;
      const landX1 = b.x + nxArr[i + 1] * (b.hw + 1.5) * side;
      const landZ1 = b.z + nzArr[i + 1] * (b.hw + 1.5) * side;
      const topY0 = Math.max(WATER_LEVEL_Y + 0.86, sampleTerrainSafe(landX0, landZ0, mapWidth, mapHeight, heights) + 0.14);
      const topY1 = Math.max(WATER_LEVEL_Y + 0.86, sampleTerrainSafe(landX1, landZ1, mapWidth, mapHeight, heights) + 0.14);

      const ix0 = a.x + nxArr[i] * (a.hw + copeW) * side;
      const iz0 = a.z + nzArr[i] * (a.hw + copeW) * side;
      const ix1 = b.x + nxArr[i + 1] * (b.hw + copeW) * side;
      const iz1 = b.z + nzArr[i + 1] * (b.hw + copeW) * side;

      const tanX = (b.x - a.x) / (segLen || 1);
      const tanZ = (b.z - a.z) / (segLen || 1);

      // Start-cap when beginning a seawall run
      if (!prevActive) {
        pushQuad(
          seawallBuilder,
          bx0, WALL_BOTTOM_Y, bz0, 0, 0,
          ix0, WALL_BOTTOM_Y, iz0, 0.35, 0,
          ix0, topY0, iz0, 0.35, 1,
          bx0, topY0, bz0, 0, 1,
          0.88, 0.88, 0.88, 1, 1, 1, 1,
          -tanX, 0, -tanZ
        );
      }

      const u0 = runDist * 0.25;
      const u1 = (runDist + segLen) * 0.25;
      const faceNx = -(nxArr[i] + nxArr[i + 1]) * 0.5 * side;
      const faceNz = -(nzArr[i] + nzArr[i + 1]) * 0.5 * side;

      // Water-facing smooth ashlar masonry seawall
      pushQuad(
        seawallBuilder,
        bx0, WALL_BOTTOM_Y, bz0, u0, 0.0,
        bx1, WALL_BOTTOM_Y, bz1, u1, 0.0,
        bx1, topY1, bz1, u1, 1.0,
        bx0, topY0, bz0, u0, 1.0,
        1, 1, 1, 1, 1, 1, 1,
        faceNx, 0, faceNz
      );
      // Weathered stone coping promenade cap (+Y)
      pushQuad(
        curbBuilder,
        ix0, topY0, iz0, u0, 0.0,
        bx0, topY0, bz0, u0, 0.5,
        bx1, topY1, bz1, u1, 0.5,
        ix1, topY1, iz1, u1, 0.0,
        0.66, 0.64, 0.60
      );
      // Subtle inland skirt anchoring coping into ground
      pushQuad(
        curbBuilder,
        ix0, topY0 - 0.35, iz0, u0, 0.0,
        ix1, topY1 - 0.35, iz1, u1, 0.0,
        ix1, topY1, iz1, u1, 0.2,
        ix0, topY0, iz0, u0, 0.2,
        0.48, 0.46, 0.43, 1, 1, 1, 1,
        -faceNx, 0, -faceNz
      );

      prevActive = true;
      prevBx = bx1;
      prevBz = bz1;
      prevIx = ix1;
      prevIz = iz1;
      prevTopY = topY1;
      prevTanX = tanX;
      prevTanZ = tanZ;
      runDist += segLen;
    }
    if (prevActive) {
      pushQuad(
        seawallBuilder,
        prevBx, WALL_BOTTOM_Y, prevBz, 0, 0,
        prevIx, WALL_BOTTOM_Y, prevIz, 0.35, 0,
        prevIx, prevTopY, prevIz, 0.35, 1,
        prevBx, prevTopY, prevBz, 0, 1,
        0.88, 0.88, 0.88, 1, 1, 1, 1,
        prevTanX, 0, prevTanZ
      );
    }
  }
}

/**
 * Builds a true 3D oriented Masonry Bridge (`0°`, `±45°`, `90°`, or any angle!) with:
 * - Flat asphalt deck at exact `deck_height` + painted lane stripes
 * - Smooth sloped concrete/asphalt approach ramps joining roads cleanly
 * - Heavy ashlar masonry side walls, submerged concrete piers, and flared abutment walls
 * - Raised beveled stone parapets & dark steel guardrails along both sides (zero jaggedness!)
 */
function appendBridge3D(
  br: BridgeSpan,
  allRoads: readonly RoadPolyline[],
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  riverSdf: Float32Array,
  deckBuilder: MeshBuilder,
  masonryBuilder: MeshBuilder,
  curbBuilder: MeshBuilder,
  markingBuilder: MeshBuilder,
  railBuilder: MeshBuilder
): void {
  const dx = br.x1 - br.x0;
  const dz = br.z1 - br.z0;
  const spanLen = Math.hypot(dx, dz);
  if (spanLen < 0.5) return;

  const ux = dx / spanLen;
  const uz = dz / spanLen;
  const nx = -uz; // left unit vector
  const nz = ux;
  const halfW = br.width * 0.5;
  const rampLen = bridgeRampLen(br);
  const deckY = br.deck_height + 0.08;

  const startToeX = br.x0 - ux * rampLen;
  const startToeZ = br.z0 - uz * rampLen;
  const endToeX = br.x1 + ux * rampLen;
  const endToeZ = br.z1 + uz * rampLen;

  // Match ramp mouth width & curb width 1:1 to the exact approaching road (Ticket 1!)
  const startSpec = findApproachingRoadSpec(startToeX, startToeZ, allRoads, halfW);
  const endSpec = findApproachingRoadSpec(endToeX, endToeZ, allRoads, halfW);

  // Compute exact ground approach heights right at the ramp toes (coincident with road ribbon!)
  const startGroundY =
    sampleRoadSurfaceY(startToeX, startToeZ, mapWidth, mapHeight, heights, riverSdf) + 0.135;
  const endGroundY =
    sampleRoadSurfaceY(endToeX, endToeZ, mapWidth, mapHeight, heights, riverSdf) + 0.135;

  // Profile samples along bridge: [-rampLen (welded ramp toe), 0 (deck start), spanLen (deck end), spanLen + rampLen (welded ramp toe)]
  const profileS: number[] = [-rampLen, 0, spanLen, spanLen + rampLen];
  const profileY: number[] = [startGroundY, deckY, deckY, endGroundY];
  const profileHalfW: number[] = [startSpec.halfW, halfW, halfW, endSpec.halfW];
  const bridgeCurbW = Math.max(0.44, Math.min(0.62, halfW * 0.16));
  const profileCurbW: number[] = [startSpec.curbW, bridgeCurbW, bridgeCurbW, endSpec.curbW];
  const profileParapetH: number[] = [0.075, 0.34, 0.34, 0.075];

  const pt = (s: number, lat: number): [number, number] => [
    br.x0 + ux * s + nx * lat,
    br.z0 + uz * s + nz * lat,
  ];

  // 1. Flat Bridge Asphalt Deck + Tapered Sloped Approach Ramps + Lane Stripes
  for (let seg = 0; seg < profileS.length - 1; seg++) {
    const s0 = profileS[seg];
    const s1 = profileS[seg + 1];
    const y0 = profileY[seg];
    const y1 = profileY[seg + 1];
    const hw0 = profileHalfW[seg];
    const hw1 = profileHalfW[seg + 1];
    const cw0 = profileCurbW[seg];
    const cw1 = profileCurbW[seg + 1];
    const ph0 = profileParapetH[seg];
    const ph1 = profileParapetH[seg + 1];
    // Asphalt deck surface (extend ramp toes 0.22m under approaching road asphalt to seal any 1px hairline seam!)
    const sDeck0 = seg === 0 ? s0 - 0.22 : s0;
    const sDeck1 = seg === 2 ? s1 + 0.22 : s1;
    const [dlx0, dlz0] = pt(sDeck0, hw0);
    const [drx0, drz0] = pt(sDeck0, -hw0);
    const [dlx1, dlz1] = pt(sDeck1, hw1);
    const [drx1, drz1] = pt(sDeck1, -hw1);
    const dy0 = seg === 0 ? y0 - 0.002 : y0;
    const dy1 = seg === 2 ? y1 - 0.002 : y1;
    pushQuad(
      deckBuilder,
      dlx0, dy0, dlz0, 0.0, (sDeck0 + rampLen) * 0.18,
      drx0, dy0, drz0, 1.0, (sDeck0 + rampLen) * 0.18,
      drx1, dy1, drz1, 1.0, (sDeck1 + rampLen) * 0.18,
      dlx1, dy1, dlz1, 0.0, (sDeck1 + rampLen) * 0.18,
      1.0, 1.0, 1.0
    );

    // Painted double-yellow centerline + flared shoulder stripes (exact 1:1 match to Highway road!)
    const mLift = 0.022;
    for (const off of [-0.11, 0.11]) {
      const [a0x, a0z] = pt(s0, off + 0.05);
      const [b0x, b0z] = pt(s0, off - 0.05);
      const [a1x, a1z] = pt(s1, off + 0.05);
      const [b1x, b1z] = pt(s1, off - 0.05);
      pushQuad(
        markingBuilder,
        a0x, y0 + mLift, a0z, 0, 0,
        b0x, y0 + mLift, b0z, 1, 0,
        b1x, y1 + mLift, b1z, 1, 1,
        a1x, y1 + mLift, a1z, 0, 1,
        0.88, 0.72, 0.22
      );
    }
    for (const side of [-1, 1]) {
      const edgeLat0 = side * (hw0 - 0.22);
      const edgeLat1 = side * (hw1 - 0.22);
      const [a0x, a0z] = pt(s0, edgeLat0 + 0.0455);
      const [b0x, b0z] = pt(s0, edgeLat0 - 0.0455);
      const [a1x, a1z] = pt(s1, edgeLat1 + 0.0455);
      const [b1x, b1z] = pt(s1, edgeLat1 - 0.0455);
      pushQuad(
        markingBuilder,
        a0x, y0 + mLift, a0z, 0, 0,
        b0x, y0 + mLift, b0z, 1, 0,
        b1x, y1 + mLift, b1z, 1, 1,
        a1x, y1 + mLift, a1z, 0, 1,
        0.78, 0.79, 0.80
      );
    }

    // 2. Heavy 3D Masonry Side Walls plunging below water + Welded Tapered Stone Parapet Wing Curbs!
    const wallU0 = (s0 + rampLen) * 0.24;
    const wallU1 = (s1 + rampLen) * 0.24;

    for (const side of [1, -1]) {
      const innerLat0 = side * hw0;
      const innerLat1 = side * hw1;
      const outerLat0 = side * (hw0 + cw0);
      const outerLat1 = side * (hw1 + cw1);
      const [ix0, iz0] = pt(s0, innerLat0);
      const [ix1, iz1] = pt(s1, innerLat1);
      const [ox0, oz0] = pt(s0, outerLat0);
      const [ox1, oz1] = pt(s1, outerLat1);

      const pTop0 = y0 + ph0;
      const pTop1 = y1 + ph1;
      const wallBot = seg === 1 ? WALL_BOTTOM_Y : Math.min(y0, y1) - 0.45;

      // Parapet top coping cap (+Y) smoothly welded from road curb color/height into bridge parapet!
      pushQuad(
        curbBuilder,
        ox0, pTop0, oz0, 0, wallU0,
        ix0, pTop0, iz0, 0.4, wallU0,
        ix1, pTop1, iz1, 0.4, wallU1,
        ox1, pTop1, oz1, 0, wallU1,
        seg === 1 ? 0.84 : 0.78, seg === 1 ? 0.83 : 0.77, seg === 1 ? 0.80 : 0.74
      );
      // Inner vertical parapet face (facing roadway: -side * n)
      pushQuad(
        curbBuilder,
        ix0, y0, iz0, 0.2, wallU0,
        ix1, y1, iz1, 0.2, wallU1,
        ix1, pTop1, iz1, 0, wallU1,
        ix0, pTop0, iz0, 0, wallU0,
        0.64, 0.63, 0.60, 1, 1, 1, 1,
        -side * nx, 0, -side * nz
      );
      // Outer masonry wall face (facing outward away from deck: +side * n)
      pushQuad(
        seg === 1 ? masonryBuilder : curbBuilder,
        ox0, wallBot, oz0, wallU0, 0.0,
        ox1, wallBot, oz1, wallU1, 0.0,
        ox1, pTop1, oz1, wallU1, 1.0,
        ox0, pTop0, oz0, wallU0, 1.0,
        seg === 1 ? 1 : 0.56, seg === 1 ? 1 : 0.55, seg === 1 ? 1 : 0.52, 1, 1, 1, 1,
        side * nx, 0, side * nz
      );
    }
  }

  // 3. Flared Masonry Abutment Buttresses & Submerged River Piers along the main span
  const pierCount = Math.max(2, Math.round(spanLen / 4.2));
  for (let p = 0; p <= pierCount; p++) {
    const s = (p / pierCount) * spanLen;
    const isEndAbutment = p === 0 || p === pierCount;
    const pierHalfL = isEndAbutment ? 0.65 : 0.42;
    const pierOut = isEndAbutment ? 0.88 : 0.72;
    const topY = deckY + (isEndAbutment ? 0.46 : 0.32);

    for (const side of [1, -1]) {
      const lat0 = side * (halfW + 0.38);
      const lat1 = side * (halfW + pierOut);
      const minLat = Math.min(lat0, lat1);
      const maxLat = Math.max(lat0, lat1);

      const [c00x, c00z] = pt(s - pierHalfL, minLat);
      const [c10x, c10z] = pt(s + pierHalfL, minLat);
      const [c11x, c11z] = pt(s + pierHalfL, maxLat);
      const [c01x, c01z] = pt(s - pierHalfL, maxLat);

      // Pier top cap (+Y)
      pushQuad(
        curbBuilder,
        c00x, topY, c00z, 0, 0,
        c01x, topY, c01z, 0, 1,
        c11x, topY, c11z, 1, 1,
        c10x, topY, c10z, 1, 0,
        0.82, 0.80, 0.76
      );
      // 4 strictly outward-facing vertical pier faces plunging into water
      pushQuad(masonryBuilder, c10x, WALL_BOTTOM_Y, c10z, 0.5, 0, c00x, WALL_BOTTOM_Y, c00z, 0, 0, c00x, topY, c00z, 0, 1, c10x, topY, c10z, 0.5, 1, 0.92, 0.92, 0.92, 1, 1, 1, 1, -nx, 0, -nz);
      pushQuad(masonryBuilder, c11x, WALL_BOTTOM_Y, c11z, 0.5, 0, c10x, WALL_BOTTOM_Y, c10z, 0, 0, c10x, topY, c10z, 0, 1, c11x, topY, c11z, 0.5, 1, 0.96, 0.96, 0.96, 1, 1, 1, 1, ux, 0, uz);
      pushQuad(masonryBuilder, c01x, WALL_BOTTOM_Y, c01z, 0.5, 0, c11x, WALL_BOTTOM_Y, c11z, 0, 0, c11x, topY, c11z, 0, 1, c01x, topY, c01z, 0.5, 1, 0.92, 0.92, 0.92, 1, 1, 1, 1, nx, 0, nz);
      pushQuad(masonryBuilder, c00x, WALL_BOTTOM_Y, c00z, 0.5, 0, c01x, WALL_BOTTOM_Y, c01z, 0, 0, c01x, topY, c01z, 0, 1, c00x, topY, c00z, 0.5, 1, 0.88, 0.88, 0.88, 1, 1, 1, 1, -ux, 0, -uz);
    }
  }

  // 4. Continuous Oriented Steel Guardrails + Stanchion Posts along both sides of the main span
  const railBarHalf = 0.055;
  const railY = deckY + 0.64;
  const postBaseY = deckY + 0.32;
  const postCount = Math.max(3, Math.round(spanLen / 2.1));

  for (const side of [1, -1]) {
    const railLat = side * (halfW + 0.22);
    const [a0x, a0z] = pt(0, railLat + railBarHalf);
    const [b0x, b0z] = pt(0, railLat - railBarHalf);
    const [a1x, a1z] = pt(spanLen, railLat + railBarHalf);
    const [b1x, b1z] = pt(spanLen, railLat - railBarHalf);

    // Top steel beam (+Y top + +n left face + -n right face)
    pushQuad(railBuilder, a0x, railY + 0.08, a0z, 0, 0, b0x, railY + 0.08, b0z, 1, 0, b1x, railY + 0.08, b1z, 1, 1, a1x, railY + 0.08, a1z, 0, 1, 0.52, 0.56, 0.62);
    pushQuad(railBuilder, a0x, railY - 0.04, a0z, 0, 0, a1x, railY - 0.04, a1z, 1, 0, a1x, railY + 0.08, a1z, 1, 1, a0x, railY + 0.08, a0z, 0, 1, 0.34, 0.37, 0.42, 1, 1, 1, 1, nx, 0, nz);
    pushQuad(railBuilder, b1x, railY - 0.04, b1z, 0, 0, b0x, railY - 0.04, b0z, 1, 0, b0x, railY + 0.08, b0z, 1, 1, b1x, railY + 0.08, b1z, 0, 1, 0.34, 0.37, 0.42, 1, 1, 1, 1, -nx, 0, -nz);

    // Vertical stanchion posts (strictly outward-facing winding)
    const pHalf = 0.065;
    for (let k = 0; k <= postCount; k++) {
      const ps = (k / postCount) * spanLen;
      const [p00x, p00z] = pt(ps - pHalf, railLat - pHalf);
      const [p10x, p10z] = pt(ps + pHalf, railLat - pHalf);
      const [p11x, p11z] = pt(ps + pHalf, railLat + pHalf);
      const [p01x, p01z] = pt(ps - pHalf, railLat + pHalf);
      pushQuad(railBuilder, p10x, postBaseY, p10z, 1, 0, p00x, postBaseY, p00z, 0, 0, p00x, railY, p00z, 0, 1, p10x, railY, p10z, 1, 1, 0.28, 0.31, 0.35, 1, 1, 1, 1, -nx, 0, -nz);
      pushQuad(railBuilder, p11x, postBaseY, p11z, 1, 0, p10x, postBaseY, p10z, 0, 0, p10x, railY, p10z, 0, 1, p11x, railY, p11z, 1, 1, 0.36, 0.40, 0.45, 1, 1, 1, 1, ux, 0, uz);
      pushQuad(railBuilder, p01x, postBaseY, p01z, 1, 0, p11x, postBaseY, p11z, 0, 0, p11x, railY, p11z, 0, 1, p01x, railY, p01z, 1, 1, 0.28, 0.31, 0.35, 1, 1, 1, 1, nx, 0, nz);
      pushQuad(railBuilder, p00x, postBaseY, p00z, 1, 0, p01x, postBaseY, p01z, 0, 0, p01x, railY, p01z, 0, 1, p00x, railY, p00z, 1, 1, 0.36, 0.40, 0.45, 1, 1, 1, 1, -ux, 0, -uz);
    }
  }
}

/**
 * Resolved junction hub with exact per-arm trim distances computed from adjacent-arm
 * edge intersections so incoming road ribbons weld flush onto the unified asphalt hub
 * with zero blunt overlaps, zero interior curbs, and smooth curved outer curb fillets.
 */
interface JunctionBoundaryPt {
  x: number;
  z: number;
}

interface ResolvedJunctionArm {
  angle: number; // normalized [0, 2*PI)
  halfW: number;
  kind: RoadKind;
  trimDist: number;
}

interface ResolvedJunction {
  x: number;
  z: number;
  radius: number;
  arms: ResolvedJunctionArm[];
  perimeter: JunctionBoundaryPt[];
  filletCurves: Array<{ pts: JunctionBoundaryPt[]; isHighway: boolean }>;
}

function buildJunctionPerimeterAndFillets(
  jx: number,
  jz: number,
  arms: readonly ResolvedJunctionArm[]
): {
  perimeter: JunctionBoundaryPt[];
  filletCurves: Array<{ pts: JunctionBoundaryPt[]; isHighway: boolean }>;
} {
  const n = arms.length;
  const perimeter: JunctionBoundaryPt[] = [];
  const filletCurves: Array<{ pts: JunctionBoundaryPt[]; isHighway: boolean }> = [];

  for (let k = 0; k < n; k++) {
    const cur = arms[k];
    const next = arms[(k + 1) % n];

    const dx0 = Math.cos(cur.angle);
    const dz0 = Math.sin(cur.angle);
    const nx0 = -dz0;
    const nz0 = dx0;

    const dx1 = Math.cos(next.angle);
    const dz1 = Math.sin(next.angle);
    const nx1 = -dz1;
    const nz1 = dx1;

    const pMinusX = jx + dx0 * cur.trimDist - nx0 * cur.halfW;
    const pMinusZ = jz + dz0 * cur.trimDist - nz0 * cur.halfW;
    const pPlusX = jx + dx0 * cur.trimDist + nx0 * cur.halfW;
    const pPlusZ = jz + dz0 * cur.trimDist + nz0 * cur.halfW;

    const nMinusX = jx + dx1 * next.trimDist - nx1 * next.halfW;
    const nMinusZ = jz + dz1 * next.trimDist - nz1 * next.halfW;

    perimeter.push({ x: pMinusX, z: pMinusZ });
    perimeter.push({ x: pPlusX, z: pPlusZ });

    const dTheta = normAngle2Pi(next.angle - cur.angle);
    const curvePts: JunctionBoundaryPt[] = [{ x: pPlusX, z: pPlusZ }];

    if (dTheta > 0.22 && dTheta < Math.PI - 0.14) {
      const sinT = Math.sin(dTheta);
      const cosT = Math.cos(dTheta);
      const tInt = (cur.halfW * cosT + next.halfW) / sinT;
      const vx = jx + dx0 * tInt + nx0 * cur.halfW;
      const vz = jz + dz0 * tInt + nz0 * cur.halfW;
      const segs = 8;
      for (let s = 1; s < segs; s++) {
        const t = s / segs;
        const omt = 1 - t;
        curvePts.push({
          x: omt * omt * pPlusX + 2 * omt * t * vx + t * t * nMinusX,
          z: omt * omt * pPlusZ + 2 * omt * t * vz + t * t * nMinusZ,
        });
      }
    } else if (dTheta <= Math.PI + 0.14) {
      const segs = 4;
      for (let s = 1; s < segs; s++) {
        const t = s / segs;
        curvePts.push({
          x: pPlusX + (nMinusX - pPlusX) * t,
          z: pPlusZ + (nMinusZ - pPlusZ) * t,
        });
      }
    } else {
      const t0x = -dx0;
      const t0z = -dz0;
      const t1x = -dx1;
      const t1z = -dz1;
      const det = t0z * t1x - t0x * t1z;
      let builtRoundedFork = false;
      if (Math.abs(det) > 0.08) {
        const rx = nMinusX - pPlusX;
        const rz = nMinusZ - pPlusZ;
        const s0 = (-rx * t1z + rz * t1x) / det;
        const s1 = (t0x * rz - t0z * rx) / det;
        if (s0 > 0.6 && s1 > 0.6 && s0 < 34 && s1 < 34) {
          const vx = pPlusX + t0x * s0;
          const vz = pPlusZ + t0z * s0;
          const rCurve = Math.min(2.8, Math.min(s0, s1) * 0.62);
          const q0x = pPlusX + t0x * (s0 - rCurve);
          const q0z = pPlusZ + t0z * (s0 - rCurve);
          const q1x = nMinusX + t1x * (s1 - rCurve);
          const q1z = nMinusZ + t1z * (s1 - rCurve);
          if (s0 - rCurve > 0.35) {
            curvePts.push({ x: (pPlusX + q0x) * 0.5, z: (pPlusZ + q0z) * 0.5 });
          }
          curvePts.push({ x: q0x, z: q0z });
          const segs = 10;
          for (let s = 1; s < segs; s++) {
            const t = s / segs;
            const omt = 1 - t;
            curvePts.push({
              x: omt * omt * q0x + 2 * omt * t * vx + t * t * q1x,
              z: omt * omt * q0z + 2 * omt * t * vz + t * t * q1z,
            });
          }
          curvePts.push({ x: q1x, z: q1z });
          if (s1 - rCurve > 0.35) {
            curvePts.push({ x: (q1x + nMinusX) * 0.5, z: (q1z + nMinusZ) * 0.5 });
          }
          builtRoundedFork = true;
        }
      }
      if (!builtRoundedFork) {
        const rBack = Math.max(cur.halfW, next.halfW) + 0.65;
        const aStart = normAngle2Pi(Math.atan2(pPlusZ - jz, pPlusX - jx));
        const sweep = normAngle2Pi(Math.atan2(nMinusZ - jz, nMinusX - jx) - aStart);
        const segs = 10;
        for (let s = 1; s < segs; s++) {
          const a = aStart + (sweep * s) / segs;
          curvePts.push({ x: jx + Math.cos(a) * rBack, z: jz + Math.sin(a) * rBack });
        }
      }
    }

    curvePts.push({ x: nMinusX, z: nMinusZ });

    for (let p = 1; p < curvePts.length - 1; p++) {
      perimeter.push(curvePts[p]);
    }
    filletCurves.push({
      pts: curvePts,
      isHighway: cur.kind === 'Highway' || next.kind === 'Highway',
    });
  }

  return { perimeter, filletCurves };
}

function normAngle2Pi(a: number): number {
  const tau = Math.PI * 2;
  let r = a % tau;
  if (r < 0) r += tau;
  return r;
}

function angleDiffAbs(a: number, b: number): number {
  let d = Math.abs(normAngle2Pi(a) - normAngle2Pi(b));
  if (d > Math.PI) d = Math.PI * 2 - d;
  return d;
}

/**
 * Builds resolved multi-road paved junctions from `features.junctions` plus automatic
 * client-side fallback detection from `features.roads` (for legacy checkpoints / mock mode).
 */
function resolveRoadJunctions(
  features: MapFeatures,
  bridges: readonly BridgeSpan[]
): ResolvedJunction[] {
  const rawList: Array<{ x: number; z: number; radius: number; arms: RoadJunctionArm[] }> = [];

  if (features.junctions && features.junctions.length > 0) {
    for (const j of features.junctions) {
      const pavedArms = j.arms.filter((a) => a.kind !== 'DirtTrack');
      if (pavedArms.length >= 3) {
        rawList.push({ x: j.x, z: j.z, radius: j.radius, arms: pavedArms });
      }
    }
  } else {
    // Fallback detection: cluster shared paved road endpoints / vertices with >= 3 outgoing arms
    const clusters: Array<{ x: number; z: number; arms: RoadJunctionArm[] }> = [];
    const addArmAt = (vx: number, vz: number, ox: number, oz: number, halfW: number, kind: RoadKind) => {
      const dx = ox - vx;
      const dz = oz - vz;
      if (Math.hypot(dx, dz) < 0.25) return;
      const angle_rad = Math.atan2(dz, dx);
      let c = clusters.find((cl) => Math.hypot(cl.x - vx, cl.z - vz) < 1.15);
      if (!c) {
        c = { x: vx, z: vz, arms: [] };
        clusters.push(c);
      }
      c.arms.push({ angle_rad, half_width: halfW, kind });
    };

    for (const rd of features.roads) {
      if (rd.kind === 'DirtTrack' || rd.points.length < 2) continue;
      const hw = rd.width * 0.5;
      for (let i = 0; i < rd.points.length; i++) {
        const [px, pz] = rd.points[i];
        if (i > 0) addArmAt(px, pz, rd.points[i - 1][0], rd.points[i - 1][1], hw, rd.kind);
        if (i + 1 < rd.points.length) {
          addArmAt(px, pz, rd.points[i + 1][0], rd.points[i + 1][1], hw, rd.kind);
        }
      }
    }
    for (const c of clusters) {
      if (c.arms.length >= 3) {
        const maxHw = Math.max(2.2, ...c.arms.map((a) => a.half_width));
        rawList.push({ x: c.x, z: c.z, radius: maxHw + 1.6, arms: c.arms });
      }
    }
  }

  const resolved: ResolvedJunction[] = [];
  for (const raw of rawList) {
    if (isPointInAnyBridge(raw.x, raw.z, bridges, 1.0, 0.85, true)) continue;

    // Normalize & deduplicate arms within ~10 deg
    const sorted = raw.arms
      .map((a) => ({
        angle: normAngle2Pi(a.angle_rad),
        halfW: Math.max(1.2, a.half_width),
        kind: a.kind,
        trimDist: Math.max(raw.radius || 3.4, a.half_width + 1.35),
      }))
      .sort((a, b) => a.angle - b.angle);

    const arms: ResolvedJunctionArm[] = [];
    for (const arm of sorted) {
      const dup = arms.find((e) => angleDiffAbs(e.angle, arm.angle) < 0.17);
      if (dup) {
        if (arm.halfW > dup.halfW) {
          dup.halfW = arm.halfW;
          dup.kind = arm.kind;
        }
      } else {
        arms.push(arm);
      }
    }
    if (arms.length < 3) continue;

    // Compute exact per-arm trimDist from adjacent-arm outer-edge intersection + smooth fillet setback
    const n = arms.length;
    for (let k = 0; k < n; k++) {
      const cur = arms[k];
      const next = arms[(k + 1) % n];
      const dTheta = normAngle2Pi(next.angle - cur.angle);
      if (dTheta > 0.22 && dTheta < Math.PI - 0.14) {
        const sinT = Math.sin(dTheta);
        const cosT = Math.cos(dTheta);
        const tCur = (cur.halfW * cosT + next.halfW) / sinT;
        const tNext = (next.halfW * cosT + cur.halfW) / sinT;
        // Larger setback on 90° corners for generous curb return; compact smooth gore nose on 45° forks
        const filletSetback = dTheta < 1.1 ? 1.35 : 1.75;
        const maxTrim = Math.max(11.5, (cur.halfW + next.halfW) * 2.2 + 2.0);
        cur.trimDist = Math.max(cur.trimDist, Math.min(maxTrim, tCur + filletSetback));
        next.trimDist = Math.max(next.trimDist, Math.min(maxTrim, tNext + filletSetback));
      } else {
        const baseD = Math.max(cur.halfW, next.halfW) + 1.45;
        cur.trimDist = Math.max(cur.trimDist, baseD);
        next.trimDist = Math.max(next.trimDist, baseD);
      }
    }

    const geom = buildJunctionPerimeterAndFillets(raw.x, raw.z, arms);
    resolved.push({
      x: raw.x,
      z: raw.z,
      radius: Math.max(raw.radius || 3.4, ...arms.map((a) => a.trimDist)),
      arms,
      perimeter: geom.perimeter,
      filletCurves: geom.filletCurves,
    });
  }

  return resolved;
}

function findMatchingJunctionArm(
  j: ResolvedJunction,
  dirX: number,
  dirZ: number
): ResolvedJunctionArm | null {
  const ang = normAngle2Pi(Math.atan2(dirZ, dirX));
  let best: ResolvedJunctionArm | null = null;
  let bestDiff = 0.42; // ~24 deg tolerance
  for (const arm of j.arms) {
    const diff = angleDiffAbs(arm.angle, ang);
    if (diff < bestDiff) {
      bestDiff = diff;
      best = arm;
    }
  }
  return best;
}

function trimPolylineStart(pts: [number, number][], trimLen: number): [number, number][] {
  if (pts.length < 2 || trimLen <= 0.01) return pts;
  let rem = trimLen;
  for (let i = 0; i < pts.length - 1; i++) {
    const [ax, az] = pts[i];
    const [bx, bz] = pts[i + 1];
    const seg = Math.hypot(bx - ax, bz - az);
    if (seg < 1e-4) continue;
    if (rem < seg - 0.05) {
      const t = rem / seg;
      return [[ax + (bx - ax) * t, az + (bz - az) * t], ...pts.slice(i + 1)];
    }
    rem -= seg;
  }
  return [];
}

function trimPolylineEnd(pts: [number, number][], trimLen: number): [number, number][] {
  if (pts.length < 2 || trimLen <= 0.01) return pts;
  const rev = [...pts].reverse();
  const trimmed = trimPolylineStart(rev, trimLen);
  return trimmed.reverse();
}

/**
 * Splits & trims every paved road polyline cleanly at resolved junction arm mouths so road ribbons,
 * curbs, shoulders, and centerlines weld flush to the junction perimeter with zero overlap!
 */
function trimRoadsAtJunctions(
  roads: readonly RoadPolyline[],
  junctions: readonly ResolvedJunction[]
): RoadPolyline[] {
  if (junctions.length === 0) return [...roads];
  const out: RoadPolyline[] = [];

  for (const rd of roads) {
    if (rd.kind === 'DirtTrack' || rd.points.length < 2) {
      out.push(rd);
      continue;
    }

    // First split polyline at any interior vertex or segment interior passing directly through a junction
    const chunks: [number, number][][] = [];
    let cur: [number, number][] = [rd.points[0]];

    for (let i = 0; i < rd.points.length - 1; i++) {
      const [ax, az] = rd.points[i];
      const [bx, bz] = rd.points[i + 1];
      const dx = bx - ax;
      const dz = bz - az;
      const len2 = dx * dx + dz * dz;
      const len = Math.sqrt(len2);

      // Find any junctions lying strictly inside this segment (t in (0.01, 0.99))
      const splits: Array<{ t: number; x: number; z: number }> = [];
      if (len > 0.5) {
        for (const j of junctions) {
          const t = ((j.x - ax) * dx + (j.z - az) * dz) / len2;
          if (t > 0.01 && t < 0.99) {
            const px = ax + dx * t;
            const pz = az + dz * t;
            if (Math.hypot(j.x - px, j.z - pz) < 0.85) {
              splits.push({ t, x: j.x, z: j.z });
            }
          }
        }
      }
      splits.sort((a, b) => a.t - b.t);

      for (const sp of splits) {
        cur.push([sp.x, sp.z]);
        if (cur.length >= 2) chunks.push(cur);
        cur = [[sp.x, sp.z]];
      }

      cur.push([bx, bz]);
      // If bx, bz itself is an interior vertex sitting on a junction, split here too
      if (i + 1 < rd.points.length - 1) {
        const hitJ = junctions.find((j) => Math.hypot(j.x - bx, j.z - bz) < 0.9);
        if (hitJ) {
          if (cur.length >= 2) chunks.push(cur);
          cur = [[bx, bz]];
        }
      }
    }
    if (cur.length >= 2) chunks.push(cur);

    // Trim each chunk's start and end cleanly to the exact armTrimDist of any junction it touches
    let crosswalksAttached = false;
    for (let c of chunks) {
      if (c.length < 2) continue;
      // Start endpoint
      const sJ = junctions.find((j) => Math.hypot(j.x - c[0][0], j.z - c[0][1]) < 0.95);
      if (sJ) {
        const arm = findMatchingJunctionArm(sJ, c[1][0] - c[0][0], c[1][1] - c[0][1]);
        if (arm) {
          // Account for slight offset if endpoint isn't exactly at (sJ.x, sJ.z)
          const off = Math.hypot(c[0][0] - sJ.x, c[0][1] - sJ.z);
          c = trimPolylineStart(c, Math.max(0, arm.trimDist - off));
        }
      }
      if (c.length < 2) continue;
      // End endpoint
      const last = c.length - 1;
      const eJ = junctions.find((j) => Math.hypot(j.x - c[last][0], j.z - c[last][1]) < 0.95);
      if (eJ) {
        const arm = findMatchingJunctionArm(
          eJ,
          c[last - 1][0] - c[last][0],
          c[last - 1][1] - c[last][1]
        );
        if (arm) {
          const off = Math.hypot(c[last][0] - eJ.x, c[last][1] - eJ.z);
          c = trimPolylineEnd(c, Math.max(0, arm.trimDist - off));
        }
      }
      if (c.length >= 2) {
        out.push({
          kind: rd.kind,
          width: rd.width,
          points: c,
          crosswalks: crosswalksAttached ? [] : rd.crosswalks,
        });
        crosswalksAttached = true;
      }
    }
  }

  return out;
}

/**
 * Renders one unified, continuous asphalt junction hub with smooth tangential outer curb fillets
 * and highway shoulder edge lines (zero overlapping blunt road ends, zero interior curb crossings!).
 */
function appendRoadJunction(
  j: ResolvedJunction,
  allRoads: readonly RoadPolyline[],
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  riverSdf: Float32Array,
  asphaltBuilder: MeshBuilder,
  curbBuilder: MeshBuilder,
  markingBuilder: MeshBuilder
): void {
  const n = j.arms.length;
  if (n < 3) return;

  const roadLift = 0.135;
  const curbH = 0.075;
  const skirtDrop = 0.16;
  const markLift = 0.022;
  const isHighwayHub = j.arms.some((a) => a.kind === 'Highway');
  const maxArmHalfW = Math.max(...j.arms.map((a) => a.halfW));
  const curbW = isHighwayHub ? (maxArmHalfW >= 2.75 ? 0.38 : 0.34) : (maxArmHalfW >= 2.1 ? 0.32 : 0.28);
  const uvScale = 0.2;

  const cyCenter = sampleRoadSurfaceY(j.x, j.z, mapWidth, mapHeight, heights, riverSdf) + roadLift;
  const perimeter = j.perimeter;
  const filletCurves = j.filletCurves;

  // 1. Unified seamless asphalt hub fan from (j.x, j.z) to every perimeter edge
  const pCount = perimeter.length;
  for (let i = 0; i < pCount; i++) {
    const a = perimeter[i];
    const b = perimeter[(i + 1) % pCount];
    const ay = sampleRoadSurfaceY(a.x, a.z, mapWidth, mapHeight, heights, riverSdf) + roadLift;
    const by = sampleRoadSurfaceY(b.x, b.z, mapWidth, mapHeight, heights, riverSdf) + roadLift;
    pushTri(
      asphaltBuilder,
      j.x, cyCenter, j.z, 0.5, 0.5,
      a.x, ay, a.z, 0.5 + (a.x - j.x) * uvScale, 0.5 + (a.z - j.z) * uvScale,
      b.x, by, b.z, 0.5 + (b.x - j.x) * uvScale, 0.5 + (b.z - j.z) * uvScale,
      1, 1, 1
    );
    // Ensure upward normal regardless of winding
    const lastIdx = asphaltBuilder.normals.length - 2;
    if (asphaltBuilder.normals[lastIdx] < 0) {
      // Swap last two vertices so +Y normal faces up cleanly
      const pi = asphaltBuilder.positions.length;
      for (let k = 0; k < 3; k++) {
        const tmp = asphaltBuilder.positions[pi - 6 + k];
        asphaltBuilder.positions[pi - 6 + k] = asphaltBuilder.positions[pi - 3 + k];
        asphaltBuilder.positions[pi - 3 + k] = tmp;
      }
      const ui = asphaltBuilder.uvs.length;
      for (let k = 0; k < 2; k++) {
        const tmp = asphaltBuilder.uvs[ui - 4 + k];
        asphaltBuilder.uvs[ui - 4 + k] = asphaltBuilder.uvs[ui - 2 + k];
        asphaltBuilder.uvs[ui - 2 + k] = tmp;
      }
      for (let v = 0; v < 3; v++) {
        asphaltBuilder.normals[asphaltBuilder.normals.length - 9 + v * 3] *= -1;
        asphaltBuilder.normals[asphaltBuilder.normals.length - 8 + v * 3] *= -1;
        asphaltBuilder.normals[asphaltBuilder.normals.length - 7 + v * 3] *= -1;
      }
    }
  }

  // 2. Smooth raised concrete outer curbs & subtle highway shoulder edge lines along ONLY outer fillets
  for (const fc of filletCurves) {
    const pts = fc.pts;
    const m = pts.length;
    if (m < 2) continue;

    // Precompute smooth vertex outward normals (away from junction asphalt)
    const outX = new Float32Array(m);
    const outZ = new Float32Array(m);
    const dist = new Float32Array(m);
    for (let i = 0; i < m; i++) {
      if (i > 0) dist[i] = dist[i - 1] + Math.hypot(pts[i].x - pts[i - 1].x, pts[i].z - pts[i - 1].z);
      let nx = 0;
      let nz = 0;
      if (i > 0) {
        const ex = pts[i].x - pts[i - 1].x;
        const ez = pts[i].z - pts[i - 1].z;
        const l = Math.hypot(ex, ez) || 1;
        nx += ez / l;
        nz += -ex / l;
      }
      if (i + 1 < m) {
        const ex = pts[i + 1].x - pts[i].x;
        const ez = pts[i + 1].z - pts[i].z;
        const l = Math.hypot(ex, ez) || 1;
        nx += ez / l;
        nz += -ex / l;
      }
      const nl = Math.hypot(nx, nz) || 1;
      outX[i] = nx / nl;
      outZ[i] = nz / nl;
    }

    for (let i = 0; i < m - 1; i++) {
      const a = pts[i];
      const b = pts[i + 1];
      const segLen = Math.hypot(b.x - a.x, b.z - a.z);
      if (segLen < 0.02) continue;
      const midX = (a.x + b.x) * 0.5 + ((outX[i] + outX[i + 1]) * 0.5) * (curbW * 0.5);
      const midZ = (a.z + b.z) * 0.5 + ((outZ[i] + outZ[i + 1]) * 0.5) * (curbW * 0.5);
      if (isPointNearDirtTrack(midX, midZ, allRoads, 0.2)) continue;

      const ay = sampleRoadSurfaceY(a.x, a.z, mapWidth, mapHeight, heights, riverSdf) + roadLift;
      const by = sampleRoadSurfaceY(b.x, b.z, mapWidth, mapHeight, heights, riverSdf) + roadLift;
      const caX = a.x + outX[i] * curbW;
      const caZ = a.z + outZ[i] * curbW;
      const cbX = b.x + outX[i + 1] * curbW;
      const cbZ = b.z + outZ[i + 1] * curbW;
      const v0 = dist[i] * 0.18;
      const v1 = dist[i + 1] * 0.18;

      // Guard against tight gore inner fold-back
      const dirDot = (cbX - caX) * (b.x - a.x) + (cbZ - caZ) * (b.z - a.z);
      if (dirDot > 0.0005) {
        // Curb top (+Y)
        pushQuad(
          curbBuilder,
          caX, ay + curbH, caZ, 0, v0,
          a.x, ay + curbH, a.z, 0.12, v0,
          b.x, by + curbH, b.z, 0.12, v1,
          cbX, by + curbH, cbZ, 0, v1,
          0.78, 0.77, 0.74
        );
        // Curb outer vertical face
        pushQuad(
          curbBuilder,
          caX, ay - skirtDrop, caZ, 0, v0,
          cbX, by - skirtDrop, cbZ, 0, v1,
          cbX, by + curbH, cbZ, 0.1, v1,
          caX, ay + curbH, caZ, 0.1, v0,
          0.56, 0.55, 0.52, 1, 1, 1, 1,
          (outX[i] + outX[i + 1]) * 0.5, 0, (outZ[i] + outZ[i + 1]) * 0.5
        );
      }

      // Subtle continuous pale-white highway edge line wrapping smoothly around outer curb fillet
      if (fc.isHighway) {
        const inset = 0.22;
        const lineHalf = 0.045;
        const iaX = a.x - outX[i] * (inset - lineHalf);
        const iaZ = a.z - outZ[i] * (inset - lineHalf);
        const oaX = a.x - outX[i] * (inset + lineHalf);
        const oaZ = a.z - outZ[i] * (inset + lineHalf);
        const ibX = b.x - outX[i + 1] * (inset - lineHalf);
        const ibZ = b.z - outZ[i + 1] * (inset - lineHalf);
        const obX = b.x - outX[i + 1] * (inset + lineHalf);
        const obZ = b.z - outZ[i + 1] * (inset + lineHalf);
        pushQuad(
          markingBuilder,
          iaX, ay + markLift, iaZ, 0, 0,
          oaX, ay + markLift, oaZ, 1, 0,
          obX, by + markLift, obZ, 1, 1,
          ibX, by + markLift, ibZ, 0, 1,
          0.78, 0.79, 0.8
        );
      }
    }
  }
}

export interface VisualSurfaceSample {
  y: number;
  /** Non-null when `(x, z)` lies on a bridge deck/ramp: remaining distance to the nearest parapet edge. */
  bridgeEdgeClearance: number | null;
}

/**
 * Samples the exact rendered surface elevation at world `(x, z)` matching `buildRoadBridgeVisuals`
 * (including terrain heightfield, urban plazas + perimeter curbs, paved roads + curbs + junctions,
 * dirt tracks, and true 3D bridge decks & sloped approach ramps).
 *
 * Returns `null` strictly over open river water (off bridges) so scorch decals never float on water.
 */
export function sampleVisualSurfaceInfo(
  x: number,
  z: number,
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  /** Rendered ground heights (`TerrainVisuals.surfaceHeights`); roads and plazas use `heights`. */
  surfaceHeights: Float32Array,
  riverSdf: Float32Array | null,
  terrainTypes: Uint8Array,
  features: MapFeatures | null
): VisualSurfaceSample | null {
  const sampleRoadY = (px: number, pz: number): number => {
    const h = sampleTerrainSafe(px, pz, mapWidth, mapHeight, heights);
    if (!riverSdf) return h;
    const sdf = sampleTerrainSafe(px, pz, mapWidth, mapHeight, riverSdf);
    return Math.max(sdf < 0.4 ? WATER_LEVEL_Y + 0.55 : h, h);
  };

  // 1. Check 3D bridges & sloped approach ramps first (matches `appendBridge3D` 1:1!)
  if (features && features.bridges.length > 0) {
    for (let i = 0; i < features.bridges.length; i++) {
      const br = features.bridges[i];
      const dx = br.x1 - br.x0;
      const dz = br.z1 - br.z0;
      const spanLen = Math.hypot(dx, dz);
      if (spanLen < 0.5) continue;
      const ux = dx / spanLen;
      const uz = dz / spanLen;
      const rampLen = bridgeRampLen(br);
      const along = (x - br.x0) * ux + (z - br.z0) * uz;
      if (along < -rampLen - 0.22 || along > spanLen + rampLen + 0.22) continue;

      const halfW = br.width * 0.5;
      const startToeX = br.x0 - ux * rampLen;
      const startToeZ = br.z0 - uz * rampLen;
      const endToeX = br.x1 + ux * rampLen;
      const endToeZ = br.z1 + uz * rampLen;

      let localHalfW = halfW;
      if (along < 0) {
        const startSpec = findApproachingRoadSpec(startToeX, startToeZ, features.roads, halfW);
        const t = Math.max(0, Math.min(1, (along + rampLen) / rampLen));
        localHalfW = startSpec.halfW + (halfW - startSpec.halfW) * t;
      } else if (along > spanLen) {
        const endSpec = findApproachingRoadSpec(endToeX, endToeZ, features.roads, halfW);
        const t = Math.max(0, Math.min(1, (along - spanLen) / rampLen));
        localHalfW = halfW + (endSpec.halfW - halfW) * t;
      }

      const across = Math.abs(-(x - br.x0) * uz + (z - br.z0) * ux);
      if (across <= localHalfW + 0.08) {
        const deckY = br.deck_height + 0.08;
        let y: number;
        if (along < 0) {
          const startGroundY = sampleRoadY(startToeX, startToeZ) + 0.135;
          const t = Math.max(0, Math.min(1, (along + rampLen) / rampLen));
          y = startGroundY + (deckY - startGroundY) * t;
        } else if (along > spanLen) {
          const endGroundY = sampleRoadY(endToeX, endToeZ) + 0.135;
          const t = Math.max(0, Math.min(1, (along - spanLen) / rampLen));
          y = deckY + (endGroundY - deckY) * t;
        } else {
          y = deckY;
        }
        return {
          y,
          bridgeEdgeClearance: Math.max(0, localHalfW - across),
        };
      }
    }
  }

  // 2. Reject open river water (not on a bridge deck/ramp)
  const ix = Math.max(0, Math.min(mapWidth - 1, x | 0));
  const iz = Math.max(0, Math.min(mapHeight - 1, z | 0));
  const cell = terrainTypes[iz * mapWidth + ix] as TerrainKind;
  const sdf = riverSdf ? sampleTerrainSafe(x, z, mapWidth, mapHeight, riverSdf) : cell === TerrainKind.Water ? -1.0 : 1.0;
  if (cell === TerrainKind.Water || sdf < 0.05) {
    return null;
  }

  // 3. Base height for paved surfaces, and the rendered ground height
  const baseH = Math.max(WATER_LEVEL_Y + 0.04, sampleTerrainSafe(x, z, mapWidth, mapHeight, heights));
  let surfaceY = Math.max(
    WATER_LEVEL_Y + 0.02,
    sampleTerrainSafe(x, z, mapWidth, mapHeight, surfaceHeights)
  );

  if (features) {
    // 4. Urban concrete flagstone plazas (+0.075 interior, +0.105 beveled curb rim)
    const minPlazaY = WATER_LEVEL_Y + 0.25;
    for (let i = 0; i < features.plazas.length; i++) {
      const plaza = features.plazas[i];
      const dx = x - plaza.x;
      const dz = z - plaza.z;
      const cos = Math.cos(plaza.angle_rad);
      const sin = Math.sin(plaza.angle_rad);
      const lx = dx * cos + dz * sin;
      const lz = -dx * sin + dz * cos;
      const ax = Math.abs(lx);
      const az = Math.abs(lz);
      if (ax <= plaza.half_x + 0.38 && az <= plaza.half_z + 0.38) {
        const onCurb =
          (ax > plaza.half_x || az > plaza.half_z) &&
          !isPointInOtherPavedRoad(x, z, -1, features.roads, 0.06);
        const plazaY = Math.max(minPlazaY, baseH) + (onCurb ? 0.198 : 0.075);
        if (plazaY > surfaceY) surfaceY = plazaY;
      }
    }

    // 5. Paved roads (+0.135 asphalt, +0.21 side curb) & Dirt tracks (+0.065)
    const roadAabbs = getRoadAabbs(features.roads);
    for (let r = 0; r < features.roads.length; r++) {
      const rd = features.roads[r];
      const pts = rd.points;
      if (pts.length < 2) continue;
      const halfW = rd.width * 0.5;
      const isDirt = rd.kind === 'DirtTrack';
      const isHighway = rd.kind === 'Highway';
      const curbW = isDirt
        ? 0
        : isHighway
          ? rd.width >= 5.5
            ? 0.38
            : 0.34
          : rd.width >= 4.2
            ? 0.32
            : 0.28;
      const maxCheckDist = isDirt ? halfW + 0.55 : halfW + curbW + 0.05;
      const o = r * 4;
      if (
        x < roadAabbs[o] - maxCheckDist ||
        x > roadAabbs[o + 1] + maxCheckDist ||
        z < roadAabbs[o + 2] - maxCheckDist ||
        z > roadAabbs[o + 3] + maxCheckDist
      ) {
        continue;
      }

      let minDist = Infinity;
      for (let s = 0; s < pts.length - 1; s++) {
        const [ax, az] = pts[s];
        const [bx, bz] = pts[s + 1];
        const sdx = bx - ax;
        const sdz = bz - az;
        const len2 = sdx * sdx + sdz * sdz;
        if (len2 < 1e-6) continue;
        const t = Math.max(0, Math.min(1, ((x - ax) * sdx + (z - az) * sdz) / len2));
        const d = Math.hypot(x - (ax + sdx * t), z - (az + sdz * t));
        if (d < minDist) minDist = d;
      }
      if (minDist <= maxCheckDist) {
        const roadBaseY = sampleRoadY(x, z);
        if (isDirt) {
          const dirtY = roadBaseY + 0.065;
          if (dirtY > surfaceY) surfaceY = dirtY;
        } else if (minDist <= halfW + 0.02) {
          const roadY = roadBaseY + 0.135;
          if (roadY > surfaceY) surfaceY = roadY;
        } else if (
          !isPointInOtherPavedRoad(x, z, r, features.roads, 0.24) &&
          !isPointNearDirtTrack(x, z, features.roads, 0.18)
        ) {
          // Only raise for side curb if not inside an intersecting paved road or dirt curb-cut
          const curbY = roadBaseY + 0.135 + 0.075;
          if (curbY > surfaceY) surfaceY = curbY;
        }
      }
    }

    // 6. Multi-road paved junctions
    for (let j = 0; j < features.junctions.length; j++) {
      const junc = features.junctions[j];
      if (Math.hypot(x - junc.x, z - junc.z) <= junc.radius + 0.35) {
        const jY = sampleRoadY(x, z) + 0.135;
        if (jY > surfaceY) surfaceY = jY;
      }
    }
  }

  // Fallback for Road / Bridge cells in mock/legacy modes lacking vector MapFeatures
  if (cell === TerrainKind.Road) {
    const fallbackRoadY = baseH + 0.135;
    if (fallbackRoadY > surfaceY) surfaceY = fallbackRoadY;
  } else if (cell === TerrainKind.Bridge) {
    const fallbackBridgeY = Math.max(baseH + 0.135, 1.98);
    if (fallbackBridgeY > surfaceY) surfaceY = fallbackBridgeY;
  }

  return { y: surfaceY, bridgeEdgeClearance: null };
}

export interface RoadBridgeVisuals {
  group: THREE.Group;
  dispose: () => void;
}

/**
 * Builds all vector roads (0° / ±45° / 90° / curved), weathered urban plazas,
 * 3D cut-stone urban river seawalls, and true 3D masonry bridges in ~6 lean draw calls!
 */
export function buildRoadBridgeVisuals(
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  riverSdf: Float32Array,
  features: MapFeatures,
  textures: ProceduralTextureSuite
): RoadBridgeVisuals {
  const group = new THREE.Group();
  const geometries: THREE.BufferGeometry[] = [];
  const materials: THREE.Material[] = [];

  const asphaltBuilder = createBuilder();
  const dirtBuilder = createBuilder();
  const curbBuilder = createBuilder();
  const markingBuilder = createBuilder();
  const plazaBuilder = createBuilder();
  const masonryBuilder = createBuilder();
  const railBuilder = createBuilder();

  // 1. Resolve multi-road asphalt junctions first so urban plaza curbs & road ribbons clip cleanly
  const resolvedJunctions = resolveRoadJunctions(features, features.bridges);
  const trimmedRoads = trimRoadsAtJunctions(features.roads, resolvedJunctions);

  // 2. Urban concrete flagstone plazas (curbs connect flush to road, junction & flared bridge curbs!)
  for (let i = 0; i < features.plazas.length; i++) {
    appendUrbanPlaza(
      features.plazas[i],
      features.roads,
      features.bridges,
      resolvedJunctions,
      mapWidth,
      mapHeight,
      heights,
      riverSdf,
      plazaBuilder,
      curbBuilder
    );
  }

  for (let i = 0; i < resolvedJunctions.length; i++) {
    appendRoadJunction(
      resolvedJunctions[i],
      trimmedRoads,
      mapWidth,
      mapHeight,
      heights,
      riverSdf,
      asphaltBuilder,
      curbBuilder,
      markingBuilder
    );
  }

  for (let i = 0; i < trimmedRoads.length; i++) {
    appendRoadPolyline(
      i,
      trimmedRoads,
      features.bridges,
      mapWidth,
      mapHeight,
      heights,
      riverSdf,
      asphaltBuilder,
      curbBuilder,
      markingBuilder,
      dirtBuilder
    );
  }

  // 3. Urban cut-stone river seawalls
  for (let i = 0; i < features.rivers.length; i++) {
    appendUrbanSeawalls(
      features.rivers[i],
      features.bridges,
      mapWidth,
      mapHeight,
      heights,
      masonryBuilder,
      curbBuilder
    );
  }

  // 4. True 3D Masonry Bridges at exact 0°, ±45°, and 90° screen angles
  for (let i = 0; i < features.bridges.length; i++) {
    appendBridge3D(
      features.bridges[i],
      features.roads,
      mapWidth,
      mapHeight,
      heights,
      riverSdf,
      asphaltBuilder,
      masonryBuilder,
      curbBuilder,
      markingBuilder,
      railBuilder
    );
  }

  const addMesh = (
    builder: MeshBuilder,
    mat: THREE.Material,
    castShadow: boolean,
    receiveShadow: boolean,
    renderOrder = 0,
    includeAlpha = false
  ) => {
    const geo = finalizeGeometry(builder, includeAlpha);
    if (!geo) return;
    geometries.push(geo);
    materials.push(mat);
    const mesh = new THREE.Mesh(geo, mat);
    mesh.castShadow = castShadow;
    mesh.receiveShadow = receiveShadow;
    mesh.renderOrder = renderOrder;
    group.add(mesh);
  };

  // Plazas (weathered concrete flagstones + subtle normal relief; matte Lambert avoids GGX cost)
  addMesh(
    plazaBuilder,
    new THREE.MeshLambertMaterial({
      map: textures.plazaAlbedo,
      normalMap: textures.plazaNormal,
      normalScale: new THREE.Vector2(0.55, 0.55),
      polygonOffset: true,
      polygonOffsetFactor: -1,
      polygonOffsetUnits: -1,
    }),
    false,
    true,
    1
  );

  // Feathered country dirt tracks (renderOrder 4 so dusty gravel apron feathers smoothly onto highway shoulder!)
  addMesh(
    dirtBuilder,
    new THREE.MeshLambertMaterial({
      map: textures.dirtAlbedo,
      normalMap: textures.dirtNormal,
      normalScale: new THREE.Vector2(0.65, 0.65),
      vertexColors: true,
      transparent: true,
      depthWrite: false,
      polygonOffset: true,
      polygonOffsetFactor: -3,
      polygonOffsetUnits: -3,
    }),
    false,
    true,
    4,
    true
  );

  // Paved Asphalt Roads & Bridge Decks
  addMesh(
    asphaltBuilder,
    new THREE.MeshLambertMaterial({
      map: textures.asphaltAlbedo,
      normalMap: textures.asphaltNormal,
      normalScale: new THREE.Vector2(0.55, 0.55),
      vertexColors: true,
      polygonOffset: true,
      polygonOffsetFactor: -2,
      polygonOffsetUnits: -2,
    }),
    false,
    true,
    3
  );

  // Road Curbs, Plaza Edges, Seawall Coping & Bridge Parapets
  addMesh(
    curbBuilder,
    new THREE.MeshLambertMaterial({
      vertexColors: true,
    }),
    true,
    true,
    4
  );

  // Cut-Stone Ashlar Masonry Seawalls & Bridge Abutments/Piers
  addMesh(
    masonryBuilder,
    new THREE.MeshLambertMaterial({
      map: textures.seawallAlbedo,
      normalMap: textures.seawallNormal,
      normalScale: new THREE.Vector2(0.85, 0.85),
      vertexColors: true,
    }),
    true,
    true,
    4
  );

  // Crisp Lane Markings & Zebra Crosswalks (polygon-offset above asphalt -> zero z-fighting!)
  addMesh(
    markingBuilder,
    new THREE.MeshLambertMaterial({
      vertexColors: true,
      polygonOffset: true,
      polygonOffsetFactor: -4,
      polygonOffsetUnits: -4,
    }),
    false,
    true,
    5
  );

  // Steel Bridge Guardrails & Stanchions
  addMesh(
    railBuilder,
    new THREE.MeshStandardMaterial({
      vertexColors: true,
      roughness: 0.45,
      metalness: 0.45,
    }),
    true,
    true,
    6
  );

  return {
    group,
    dispose: () => {
      for (const g of geometries) g.dispose();
      for (const m of materials) m.dispose();
    },
  };
}
