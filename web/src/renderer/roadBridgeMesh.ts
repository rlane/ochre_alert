import * as THREE from 'three';
import type { BridgeSpan, CrosswalkMarker, MapFeatures, RiverSpline, RoadPolyline, UrbanPlaza } from '../bridge/mapFeatures';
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
 * Returns true if world point (x, z) falls inside any oriented bridge (optionally including ramps).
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
    const rampExt = includeRamps ? Math.max(0, (br.ramp_len || 2.5) - 0.55) : 0;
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
 * Returns true if point (x, z) falls inside the asphalt width of a DIFFERENT paved road
 * (so curbs & lane lines stop cleanly at 4-way and T-junction intersections!).
 */
function isPointInOtherPavedRoad(
  x: number,
  z: number,
  selfIdx: number,
  allRoads: readonly RoadPolyline[]
): boolean {
  for (let r = 0; r < allRoads.length; r++) {
    if (r === selfIdx) continue;
    const other = allRoads[r];
    if (other.kind === 'DirtTrack') continue;
    const halfW = other.width * 0.54;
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
 * Returns true if (px, pz) sits within a zebra crosswalk band (so road centerlines break cleanly!).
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
    if (along <= 1.25 && across <= cw.width * 0.65) return true;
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
  const rawPts = road.points;
  if (rawPts.length < 2) return;

  // Subdivide segments every ~1.25 world units so ribbons follow terrain elevation smoothly
  // while preserving crisp mitered corners at every control vertex.
  const pts: [number, number][] = [];
  for (let i = 0; i < rawPts.length - 1; i++) {
    const [ax, az] = rawPts[i];
    const [bx, bz] = rawPts[i + 1];
    const segLen = Math.hypot(bx - ax, bz - az);
    const steps = Math.max(1, Math.ceil(segLen / 1.25));
    for (let s = 0; s < steps; s++) {
      const t = s / steps;
      pts.push([ax + (bx - ax) * t, az + (bz - az) * t]);
    }
  }
  pts.push(rawPts[rawPts.length - 1]);

  const halfW = road.width * 0.5;
  const isDirt = road.kind === 'DirtTrack';
  const isHighway = road.kind === 'Highway';
  const curbW = isDirt ? 0 : isHighway ? 0.34 : 0.28;
  const roadLift = isDirt ? 0.065 : 0.135;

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
      miterScale[i] = Math.min(1.52, 1.0 / Math.max(0.55, dot));
    }
  }

  // Smooth octagonal asphalt elbow join pads at sharp 45°/90° polyline bends (zero inner-corner gap!)
  if (!isDirt) {
    for (let i = 1; i < nPts - 1; i++) {
      if (!isCorner[i]) continue;
      const cx = pts[i][0];
      const cz = pts[i][1];
      if (isPointInAnyBridge(cx, cz, bridges, 0.0, 0.56, false)) continue;
      const cy = sampleRoadSurfaceY(cx, cz, mapWidth, mapHeight, heights, riverSdf) + roadLift + 0.008;
      const rPad = halfW + 0.06;
      const sides = 8;
      for (let s = 0; s < sides; s++) {
        const a0 = (s / sides) * Math.PI * 2;
        const a1 = ((s + 1) / sides) * Math.PI * 2;
        pushTri(
          asphaltBuilder,
          cx, cy, cz, 0.5, 0.5,
          cx + Math.cos(a1) * rPad, cy, cz + Math.sin(a1) * rPad, 0.5 + Math.cos(a1) * 0.5, 0.5 + Math.sin(a1) * 0.5,
          cx + Math.cos(a0) * rPad, cy, cz + Math.sin(a0) * rPad, 0.5 + Math.cos(a0) * 0.5, 0.5 + Math.sin(a0) * 0.5,
          1, 1, 1
        );
      }
    }
  }

  for (let i = 0; i < nPts - 1; i++) {
    const mx = (pts[i][0] + pts[i + 1][0]) * 0.5;
    const mz = (pts[i][1] + pts[i + 1][1]) * 0.5;
    // Skip road segments spanning directly over a bridge's main deck (bridge deck owns that asphalt!)
    if (isPointInAnyBridge(mx, mz, bridges, -0.25, 0.54, false)) continue;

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
    const cy0 = (ly0 + ry0) * 0.5 + 0.012;
    const cy1 = (ly1 + ry1) * 0.5 + 0.012;

    const v0 = cumDist[i] * 0.18;
    const v1 = cumDist[i + 1] * 0.18;

    if (isDirt) {
      // Feathered 3-strip country dirt track (soft alpha 0 at edges -> 1 in center!)
      const edgeW0 = (halfW + 0.55) * miterScale[i];
      const edgeW1 = (halfW + 0.55) * miterScale[i + 1];
      const olx0 = pts[i][0] + leftX[i] * edgeW0;
      const olz0 = pts[i][1] + leftZ[i] * edgeW0;
      const orx0 = pts[i][0] - leftX[i] * edgeW0;
      const orz0 = pts[i][1] - leftZ[i] * edgeW0;
      const olx1 = pts[i + 1][0] + leftX[i + 1] * edgeW1;
      const olz1 = pts[i + 1][1] + leftZ[i + 1] * edgeW1;
      const orx1 = pts[i + 1][0] - leftX[i + 1] * edgeW1;
      const orz1 = pts[i + 1][1] - leftZ[i + 1] * edgeW1;

      const oly0 = sampleRoadSurfaceY(olx0, olz0, mapWidth, mapHeight, heights, riverSdf) + 0.025;
      const ory0 = sampleRoadSurfaceY(orx0, orz0, mapWidth, mapHeight, heights, riverSdf) + 0.025;
      const oly1 = sampleRoadSurfaceY(olx1, olz1, mapWidth, mapHeight, heights, riverSdf) + 0.025;
      const ory1 = sampleRoadSurfaceY(orx1, orz1, mapWidth, mapHeight, heights, riverSdf) + 0.025;

      // Core dirt strip
      pushQuad(
        dirtBuilder,
        lx0, ly0, lz0, 0.2, v0,
        rx0, ry0, rz0, 0.8, v0,
        rx1, ry1, rz1, 0.8, v1,
        lx1, ly1, lz1, 0.2, v1,
        1, 1, 1, 0.94, 0.94, 0.94, 0.94
      );
      // Left feather skirt
      pushQuad(
        dirtBuilder,
        olx0, oly0, olz0, 0.0, v0,
        lx0, ly0, lz0, 0.2, v0,
        lx1, ly1, lz1, 0.2, v1,
        olx1, oly1, olz1, 0.0, v1,
        1, 1, 1, 0.0, 0.94, 0.94, 0.0
      );
      // Right feather skirt
      pushQuad(
        dirtBuilder,
        rx0, ry0, rz0, 0.8, v0,
        orx0, ory0, orz0, 1.0, v0,
        orx1, ory1, orz1, 1.0, v1,
        rx1, ry1, rz1, 0.8, v1,
        1, 1, 1, 0.94, 0.0, 0.0, 0.94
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

    // --- Raised Concrete Side Curbs (skip edges inside another road's intersection OR bridge ramp apron!) ---
    const inJunction = isPointInOtherPavedRoad(mx, mz, roadIdx, allRoads);
    const inBridgeRamp = isPointInAnyBridge(mx, mz, bridges, 0.25, 0.56, true);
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
    const leftEdgeBlocked =
      inJunction ||
      inBridgeRamp ||
      isPointInOtherPavedRoad(lMidX, lMidZ, roadIdx, allRoads) ||
      isPointInSelfRoadOtherSegment(lMidX, lMidZ, i, pts, halfW * 0.96);
    const rightEdgeBlocked =
      inJunction ||
      inBridgeRamp ||
      isPointInOtherPavedRoad(rMidX, rMidZ, roadIdx, allRoads) ||
      isPointInSelfRoadOtherSegment(rMidX, rMidZ, i, pts, halfW * 0.96);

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

    // Subtle pale white shoulder lines on Highways (skip inside bridge ramp & sharp self-bends!)
    if (isHighway) {
      if (!inBridgeRamp) for (const side of [-1, 1]) {
        if ((side > 0 && leftEdgeBlocked) || (side < 0 && rightEdgeBlocked)) continue;
        const s0 = shoulderInset0 * side;
        const s1 = shoulderInset1 * side;
        const a0x = pts[i][0] + leftX[i] * (s0 + lineHalfW * 0.7);
        const a0z = pts[i][1] + leftZ[i] * (s0 + lineHalfW * 0.7);
        const b0x = pts[i][0] + leftX[i] * (s0 - lineHalfW * 0.7);
        const b0z = pts[i][1] + leftZ[i] * (s0 - lineHalfW * 0.7);
        const a1x = pts[i + 1][0] + leftX[i + 1] * (s1 + lineHalfW * 0.7);
        const a1z = pts[i + 1][1] + leftZ[i + 1] * (s1 + lineHalfW * 0.7);
        const b1x = pts[i + 1][0] + leftX[i + 1] * (s1 - lineHalfW * 0.7);
        const b1z = pts[i + 1][1] + leftZ[i + 1] * (s1 - lineHalfW * 0.7);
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
 * Builds weathered concrete flagstone Urban Plazas with crisp beveled stone curb rims
 * framing civilian town blocks.
 */
function appendUrbanPlaza(
  plaza: UrbanPlaza,
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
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

  // Subdivide plaza finely (1.5m) so it hugs terrain elevation cleanly with zero grass poke-through
  const segX = Math.max(4, Math.ceil((hx * 2) / 1.5));
  const segZ = Math.max(4, Math.ceil((hz * 2) / 1.5));
  const uvScale = 0.22;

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

      const minPlazaY = WATER_LEVEL_Y + 0.72;
      const ay = Math.max(minPlazaY, sampleTerrainSafe(ax, az, mapWidth, mapHeight, heights)) + 0.085;
      const by = Math.max(minPlazaY, sampleTerrainSafe(bx, bz, mapWidth, mapHeight, heights)) + 0.085;
      const cy = Math.max(minPlazaY, sampleTerrainSafe(cx, cz, mapWidth, mapHeight, heights)) + 0.085;
      const dy = Math.max(minPlazaY, sampleTerrainSafe(dx, dz, mapWidth, mapHeight, heights)) + 0.085;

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

  // Crisp beveled concrete curb perimeter anchoring plaza into surrounding meadow
  const corners: [number, number][] = [
    toWorld(-hx, -hz),
    toWorld(-hx, hz),
    toWorld(hx, hz),
    toWorld(hx, -hz),
  ];
  const outerCorners: [number, number][] = [
    toWorld(-hx - 0.36, -hz - 0.36),
    toWorld(-hx - 0.36, hz + 0.36),
    toWorld(hx + 0.36, hz + 0.36),
    toWorld(hx + 0.36, -hz - 0.36),
  ];

  const minPlazaY = WATER_LEVEL_Y + 0.72;
  for (let e = 0; e < 4; e++) {
    const next = (e + 1) & 3;
    const [ix0, iz0] = corners[e];
    const [ix1, iz1] = corners[next];
    const [ox0, oz0] = outerCorners[e];
    const [ox1, oz1] = outerCorners[next];
    const iy0 = Math.max(minPlazaY, sampleTerrainSafe(ix0, iz0, mapWidth, mapHeight, heights)) + 0.115;
    const iy1 = Math.max(minPlazaY, sampleTerrainSafe(ix1, iz1, mapWidth, mapHeight, heights)) + 0.115;
    const oy0 = iy0 - 0.36;
    const oy1 = iy1 - 0.36;
    const outNx = (ox0 + ox1) * 0.5 - plaza.x;
    const outNz = (oz0 + oz1) * 0.5 - plaza.z;
    pushQuad(
      curbBuilder,
      ox0, iy0, oz0, 0, 0,
      ix0, iy0, iz0, 0.2, 0,
      ix1, iy1, iz1, 0.2, 1,
      ox1, iy1, oz1, 0, 1,
      0.82, 0.80, 0.76
    );
    pushQuad(
      curbBuilder,
      ox0, oy0, oz0, 0, 0,
      ox0, iy0, oz0, 0.2, 0,
      ox1, iy1, oz1, 0.2, 1,
      ox1, oy1, oz1, 0, 1,
      0.58, 0.56, 0.53, 1, 1, 1, 1,
      outNx, 0, outNz
    );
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
  const rampLen = Math.max(1.5, Math.min(br.ramp_len || 2.5, spanLen * 0.3));
  const deckY = br.deck_height + 0.08;

  // Compute ground approach heights right at the start & end of the approach ramps
  const startGroundY =
    sampleRoadSurfaceY(br.x0 - ux * rampLen, br.z0 - uz * rampLen, mapWidth, mapHeight, heights, riverSdf) + 0.135;
  const endGroundY =
    sampleRoadSurfaceY(br.x1 + ux * rampLen, br.z1 + uz * rampLen, mapWidth, mapHeight, heights, riverSdf) + 0.135;

  // Profile samples along bridge: [-rampLen (tapered ramp toe), 0 (deck start), spanLen (deck end), spanLen + rampLen (tapered ramp toe)]
  const approachHalfW = Math.min(halfW, 2.55);
  const profileS: number[] = [-rampLen, 0, spanLen, spanLen + rampLen];
  const profileY: number[] = [startGroundY, deckY, deckY, endGroundY];
  const profileHalfW: number[] = [approachHalfW, halfW, halfW, approachHalfW];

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
    const v0 = (s0 + rampLen) * 0.18;
    const v1 = (s1 + rampLen) * 0.18;

    const [lx0, lz0] = pt(s0, hw0);
    const [rx0, rz0] = pt(s0, -hw0);
    const [lx1, lz1] = pt(s1, hw1);
    const [rx1, rz1] = pt(s1, -hw1);

    // Asphalt deck surface
    pushQuad(
      deckBuilder,
      lx0, y0, lz0, 0.0, v0,
      rx0, y0, rz0, 1.0, v0,
      rx1, y1, rz1, 1.0, v1,
      lx1, y1, lz1, 0.0, v1,
      1.04, 1.04, 1.06
    );

    // Painted double-yellow centerline + flared shoulder stripes across deck & tapered ramps
    const mLift = 0.02;
    for (const off of [-0.1, 0.1]) {
      const [a0x, a0z] = pt(s0, off + 0.048);
      const [b0x, b0z] = pt(s0, off - 0.048);
      const [a1x, a1z] = pt(s1, off + 0.048);
      const [b1x, b1z] = pt(s1, off - 0.048);
      pushQuad(
        markingBuilder,
        a0x, y0 + mLift, a0z, 0, 0,
        b0x, y0 + mLift, b0z, 1, 0,
        b1x, y1 + mLift, b1z, 1, 1,
        a1x, y1 + mLift, a1z, 0, 1,
        0.90, 0.74, 0.24
      );
    }
    for (const side of [-1, 1]) {
      const edgeLat0 = side * (hw0 - 0.24);
      const edgeLat1 = side * (hw1 - 0.24);
      const [a0x, a0z] = pt(s0, edgeLat0 + 0.045);
      const [b0x, b0z] = pt(s0, edgeLat0 - 0.045);
      const [a1x, a1z] = pt(s1, edgeLat1 + 0.045);
      const [b1x, b1z] = pt(s1, edgeLat1 - 0.045);
      pushQuad(
        markingBuilder,
        a0x, y0 + mLift, a0z, 0, 0,
        b0x, y0 + mLift, b0z, 1, 0,
        b1x, y1 + mLift, b1z, 1, 1,
        a1x, y1 + mLift, a1z, 0, 1,
        0.82, 0.83, 0.84
      );
    }

    // 2. Heavy 3D Masonry Side Walls plunging below water + Tapered Stone Parapet Wing Curbs!
    const parapetW = seg === 1 ? 0.44 : 0.36;
    const parapetH = seg === 1 ? 0.34 : 0.14;
    const wallU0 = (s0 + rampLen) * 0.24;
    const wallU1 = (s1 + rampLen) * 0.24;

    for (const side of [1, -1]) {
      const innerLat0 = side * hw0;
      const innerLat1 = side * hw1;
      const outerLat0 = side * (hw0 + parapetW);
      const outerLat1 = side * (hw1 + parapetW);
      const [ix0, iz0] = pt(s0, innerLat0);
      const [ix1, iz1] = pt(s1, innerLat1);
      const [ox0, oz0] = pt(s0, outerLat0);
      const [ox1, oz1] = pt(s1, outerLat1);

      const pTop0 = y0 + parapetH;
      const pTop1 = y1 + parapetH;
      const wallBot = seg === 1 ? WALL_BOTTOM_Y : Math.min(y0, y1) - 0.65;

      // Parapet top coping cap (+Y), inner parapet face (facing roadway), outer masonry wall (facing water)
      pushQuad(
        curbBuilder,
        ox0, pTop0, oz0, 0, wallU0,
        ix0, pTop0, iz0, 0.4, wallU0,
        ix1, pTop1, iz1, 0.4, wallU1,
        ox1, pTop1, oz1, 0, wallU1,
        0.86, 0.85, 0.82
      );
      // Inner vertical parapet face (facing roadway: -side * n)
      pushQuad(
        curbBuilder,
        ix0, y0, iz0, 0.2, wallU0,
        ix1, y1, iz1, 0.2, wallU1,
        ix1, pTop1, iz1, 0, wallU1,
        ix0, pTop0, iz0, 0, wallU0,
        0.68, 0.67, 0.64, 1, 1, 1, 1,
        -side * nx, 0, -side * nz
      );
      // Outer masonry wall face (facing outward away from deck: +side * n) plunging deep into river
      pushQuad(
        masonryBuilder,
        ox0, wallBot, oz0, wallU0, 0.0,
        ox1, wallBot, oz1, wallU1, 0.0,
        ox1, pTop1, oz1, wallU1, 1.0,
        ox0, pTop0, oz0, wallU0, 1.0,
        1, 1, 1, 1, 1, 1, 1,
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

  // 1. Urban concrete flagstone plazas
  for (let i = 0; i < features.plazas.length; i++) {
    appendUrbanPlaza(features.plazas[i], mapWidth, mapHeight, heights, plazaBuilder, curbBuilder);
  }

  // 2. Vector roads (Highway, UrbanStreet, DirtTrack)
  for (let i = 0; i < features.roads.length; i++) {
    appendRoadPolyline(
      i,
      features.roads,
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

  // Plazas (weathered concrete flagstones + subtle normal relief)
  addMesh(
    plazaBuilder,
    new THREE.MeshStandardMaterial({
      map: textures.plazaAlbedo,
      normalMap: textures.plazaNormal,
      normalScale: new THREE.Vector2(0.55, 0.55),
      roughness: 0.88,
      metalness: 0.04,
      polygonOffset: true,
      polygonOffsetFactor: -1,
      polygonOffsetUnits: -1,
    }),
    false,
    true,
    1
  );

  // Feathered country dirt tracks
  addMesh(
    dirtBuilder,
    new THREE.MeshStandardMaterial({
      map: textures.dirtAlbedo,
      normalMap: textures.dirtNormal,
      normalScale: new THREE.Vector2(0.65, 0.65),
      vertexColors: true,
      transparent: true,
      roughness: 0.94,
      metalness: 0.0,
      depthWrite: false,
      polygonOffset: true,
      polygonOffsetFactor: -1,
      polygonOffsetUnits: -1,
    }),
    false,
    true,
    2,
    true
  );

  // Paved Asphalt Roads & Bridge Decks
  addMesh(
    asphaltBuilder,
    new THREE.MeshStandardMaterial({
      map: textures.asphaltAlbedo,
      normalMap: textures.asphaltNormal,
      normalScale: new THREE.Vector2(0.55, 0.55),
      vertexColors: true,
      roughness: 0.82,
      metalness: 0.06,
      polygonOffset: true,
      polygonOffsetFactor: -2,
      polygonOffsetUnits: -2,
    }),
    true,
    true,
    3
  );

  // Road Curbs, Plaza Edges, Seawall Coping & Bridge Parapets
  addMesh(
    curbBuilder,
    new THREE.MeshStandardMaterial({
      vertexColors: true,
      roughness: 0.84,
      metalness: 0.05,
    }),
    true,
    true,
    4
  );

  // Cut-Stone Ashlar Masonry Seawalls & Bridge Abutments/Piers
  addMesh(
    masonryBuilder,
    new THREE.MeshStandardMaterial({
      map: textures.seawallAlbedo,
      normalMap: textures.seawallNormal,
      normalScale: new THREE.Vector2(0.85, 0.85),
      vertexColors: true,
      roughness: 0.86,
      metalness: 0.04,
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
