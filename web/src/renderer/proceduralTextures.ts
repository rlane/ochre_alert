import * as THREE from 'three';

/**
 * Biome-extensible visual palette configuration.
 * Default is Temperate Countryside & River Town (Red Alert 2 visual bar),
 * architected cleanly so Desert and Snow biomes can swap parameters later.
 */
export interface BiomePalette {
  name: 'temperate' | 'desert' | 'snow';
  grassRich: number;
  grassWarm: number;
  grassForest: number;
  dirt: number;
  cliffLight: number;
  cliffDark: number;
  sandBank: number;
  waterDeep: [number, number, number];
  waterMid: [number, number, number];
  waterShoal: [number, number, number];
  waterFoam: [number, number, number];
  coniferTints: readonly number[];
  broadleafTints: readonly number[];
  shrubTints: readonly number[];
  rockTints: readonly number[];
}

export const TEMPERATE_BIOME: BiomePalette = {
  name: 'temperate',
  grassRich: 0x528038,
  grassWarm: 0x739441,
  grassForest: 0x35582b,
  dirt: 0x7c6449,
  cliffLight: 0x867c6c,
  cliffDark: 0x4f4940,
  sandBank: 0xa5926e,
  // True linear-space deep RA2 slate-navy water constants
  waterDeep: [0.010, 0.042, 0.112],
  waterMid: [0.019, 0.078, 0.178],
  waterShoal: [0.044, 0.165, 0.255],
  waterFoam: [0.19, 0.32, 0.42],
  // Per-instance tint multipliers (paired with shaded vertex colors in geometries/foliageProps)
  coniferTints: [0xeaf4e6, 0xd4e8ce, 0xf2f2da, 0xc8deca],
  broadleafTints: [0x7eb856, 0x9cc862, 0x69a44a, 0xb8ca5c, 0xc4ac54],
  shrubTints: [0x6ea84d, 0x86ba5c, 0x5d9444],
  rockTints: [0xcac6bc, 0xb6b4ac, 0xd8d0c2],
};

export interface ProceduralTextureSuite {
  grassAlbedo: THREE.DataTexture;
  grassNormal: THREE.DataTexture;
  dirtAlbedo: THREE.DataTexture;
  dirtNormal: THREE.DataTexture;
  cliffAlbedo: THREE.DataTexture;
  cliffNormal: THREE.DataTexture;
  asphaltAlbedo: THREE.DataTexture;
  asphaltNormal: THREE.DataTexture;
  plazaAlbedo: THREE.DataTexture;
  plazaNormal: THREE.DataTexture;
  brickAlbedo: THREE.DataTexture;
  brickNormal: THREE.DataTexture;
  sandBankAlbedo: THREE.DataTexture;
  sandBankNormal: THREE.DataTexture;
  seawallAlbedo: THREE.DataTexture;
  seawallNormal: THREE.DataTexture;
  craterDecal: THREE.DataTexture;
  dispose: () => void;
}

const TEX_SIZE = 512;

// Deterministic fast tileable hash in [0, 1)
function tileHash(ix: number, iy: number, period: number, seed: number): number {
  const wx = ((ix % period) + period) % period;
  const wy = ((iy % period) + period) % period;
  let h = (wx * 374761393 + wy * 668265263 + seed * 1442695041) | 0;
  h = ((h ^ (h >>> 13)) * 1274126177) | 0;
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

// Smooth tileable value noise at integer frequency `period`
function tileValueNoise(u: number, v: number, period: number, seed: number): number {
  const fx = u * period;
  const fy = v * period;
  const x0 = Math.floor(fx);
  const y0 = Math.floor(fy);
  const tx = fx - x0;
  const ty = fy - y0;
  const sx = tx * tx * (3 - 2 * tx);
  const sy = ty * ty * (3 - 2 * ty);

  const n00 = tileHash(x0, y0, period, seed);
  const n10 = tileHash(x0 + 1, y0, period, seed);
  const n01 = tileHash(x0, y0 + 1, period, seed);
  const n11 = tileHash(x0 + 1, y0 + 1, period, seed);

  const nx0 = n00 + (n10 - n00) * sx;
  const nx1 = n01 + (n11 - n01) * sx;
  return nx0 + (nx1 - nx0) * sy;
}

// Tileable multi-octave fBM in [0, 1]
function tileFbm(u: number, v: number, basePeriod: number, octaves: number, seed: number): number {
  let sum = 0;
  let amp = 0.5;
  let norm = 0;
  let p = basePeriod;
  for (let o = 0; o < octaves; o++) {
    sum += tileValueNoise(u, v, p, seed + o * 97) * amp;
    norm += amp;
    amp *= 0.5;
    p *= 2;
  }
  return sum / norm;
}

// Tileable Worley cellular distance (f1 and edge f2-f1) for cobblestones / pebbles / rock cracks
function tileWorley(
  u: number,
  v: number,
  cells: number,
  seed: number
): { f1: number; edge: number; id: number } {
  const fx = u * cells;
  const fy = v * cells;
  const cx = Math.floor(fx);
  const cy = Math.floor(fy);
  let d1 = 99;
  let d2 = 99;
  let bestId = 0;

  for (let dy = -1; dy <= 1; dy++) {
    for (let dx = -1; dx <= 1; dx++) {
      const nx = cx + dx;
      const ny = cy + dy;
      const px = nx + 0.14 + tileHash(nx, ny, cells, seed) * 0.72;
      const py = ny + 0.14 + tileHash(nx, ny, cells, seed + 53) * 0.72;
      const rx = px - fx;
      const ry = py - fy;
      const dist = Math.sqrt(rx * rx + ry * ry);
      if (dist < d1) {
        d2 = d1;
        d1 = dist;
        bestId = tileHash(nx, ny, cells, seed + 131);
      } else if (dist < d2) {
        d2 = dist;
      }
    }
  }
  return { f1: d1, edge: d2 - d1, id: bestId };
}

function clampByte(v: number): number {
  return v < 0 ? 0 : v > 255 ? 255 : v | 0;
}

function buildNormalFromHeight(heightMap: Float32Array, size: number, strength: number): Uint8Array<ArrayBuffer> {
  const out = new Uint8Array(size * size * 4);
  const mask = size - 1;
  for (let y = 0; y < size; y++) {
    const ym = (y - 1) & mask;
    const yp = (y + 1) & mask;
    for (let x = 0; x < size; x++) {
      const xm = (x - 1) & mask;
      const xp = (x + 1) & mask;
      // Sobel filter for crisp seamless normal relief
      const tl = heightMap[ym * size + xm];
      const tc = heightMap[ym * size + x];
      const tr = heightMap[ym * size + xp];
      const ml = heightMap[y * size + xm];
      const mr = heightMap[y * size + xp];
      const bl = heightMap[yp * size + xm];
      const bc = heightMap[yp * size + x];
      const br = heightMap[yp * size + xp];

      const dx = (tr + 2 * mr + br - (tl + 2 * ml + bl)) * strength;
      const dy = (bl + 2 * bc + br - (tl + 2 * tc + tr)) * strength;
      let nx = -dx;
      let ny = -dy;
      let nz = 1.0;
      const invLen = 1 / Math.sqrt(nx * nx + ny * ny + nz * nz);
      nx *= invLen;
      ny *= invLen;
      nz *= invLen;

      const idx = (y * size + x) * 4;
      out[idx] = clampByte((nx * 0.5 + 0.5) * 255);
      out[idx + 1] = clampByte((ny * 0.5 + 0.5) * 255);
      out[idx + 2] = clampByte((nz * 0.5 + 0.5) * 255);
      out[idx + 3] = 255;
    }
  }
  return out;
}

function makeDataTexture(
  data: Uint8Array<ArrayBuffer>,
  size: number,
  isColor: boolean,
  maxAnisotropy: number,
  repeat = true
): THREE.DataTexture {
  const tex = new THREE.DataTexture(data, size, size, THREE.RGBAFormat);
  tex.wrapS = repeat ? THREE.RepeatWrapping : THREE.ClampToEdgeWrapping;
  tex.wrapT = repeat ? THREE.RepeatWrapping : THREE.ClampToEdgeWrapping;
  tex.magFilter = THREE.LinearFilter;
  tex.minFilter = THREE.LinearMipmapLinearFilter;
  tex.generateMipmaps = true;
  // Cap anisotropy to 4x: at the fixed ~35° isometric pitch, max geometric foreshortening is <2:1,
  // so 16x AF wastes TMU cycles on iGPUs with no visible sharpness gain.
  tex.anisotropy = Math.min(4, Math.max(1, maxAnisotropy));
  tex.colorSpace = isColor ? THREE.SRGBColorSpace : THREE.NoColorSpace;
  tex.needsUpdate = true;
  return tex;
}

/**
 * Generates the entire seamless 512×512 procedural albedo + normal texture suite
 * once at startup (~35–60 ms total, zero network fetches, zero per-frame GC).
 */
export function createProceduralTextureSuite(maxAnisotropy = 8): ProceduralTextureSuite {
  const N = TEX_SIZE;
  const pixels = N * N;

  // --- 1. Lush Temperate Meadow Grass (painterly RA2 olive-emerald + blades + clover) ---
  const grassCol = new Uint8Array(pixels * 4);
  const grassH = new Float32Array(pixels);
  for (let y = 0; y < N; y++) {
    const v = y / N;
    for (let x = 0; x < N; x++) {
      const u = x / N;
      const idx = y * N + x;
      const macro = tileFbm(u, v, 4, 4, 11);
      const med = tileFbm(u, v, 16, 3, 29);
      // Directional grass blade / tuft crispness
      const bladesA = tileValueNoise(u, v * 0.45, 64, 47);
      const bladesB = tileValueNoise(u * 0.6 + v * 0.35, v, 96, 73);
      const micro = tileHash(x, y, N, 91);

      // Natural clover / sunlit patch variation (rich RA2 temperate meadow range)
      const warmPatch = Math.max(0, Math.min(1, (macro - 0.36) * 2.2));
      const tuft = bladesA * 0.55 + bladesB * 0.45;
      const soilPeek = Math.max(0, 0.24 - med) * 2.1;

      let r = 74 + warmPatch * 34 + (tuft - 0.5) * 32 + (micro - 0.5) * 14;
      let g = 114 + warmPatch * 30 + (tuft - 0.5) * 40 + (micro - 0.5) * 16;
      let b = 46 + warmPatch * 10 + (tuft - 0.5) * 18 + (micro - 0.5) * 10;

      // Subtle warm earth peeking through deeper tufts
      r = r * (1 - soilPeek) + 106 * soilPeek;
      g = g * (1 - soilPeek) + 86 * soilPeek;
      b = b * (1 - soilPeek) + 56 * soilPeek;

      // Occasional tiny pale wildflower / dry straw speckle
      if (micro > 0.992 && med > 0.52) {
        r += 48;
        g += 46;
        b += 24;
      }

      const o = idx * 4;
      grassCol[o] = clampByte(r);
      grassCol[o + 1] = clampByte(g);
      grassCol[o + 2] = clampByte(b);
      grassCol[o + 3] = 255;
      grassH[idx] = macro * 0.22 + med * 0.28 + tuft * 0.42 + micro * 0.08;
    }
  }
  const grassNorm = buildNormalFromHeight(grassH, N, 2.2);

  // --- 2. Organic Earth / Packed Country Dirt Track ---
  const dirtCol = new Uint8Array(pixels * 4);
  const dirtH = new Float32Array(pixels);
  for (let y = 0; y < N; y++) {
    const v = y / N;
    for (let x = 0; x < N; x++) {
      const u = x / N;
      const idx = y * N + x;
      const macro = tileFbm(u, v, 4, 4, 211);
      const med = tileFbm(u, v, 20, 3, 239);
      const grain = tileHash(x, y, N, 263);
      const pebble = tileWorley(u, v, 28, 281);
      const isPebble = pebble.f1 < 0.22 ? (0.22 - pebble.f1) / 0.22 : 0;

      let r = 122 + (macro - 0.5) * 34 + (med - 0.5) * 26 + (grain - 0.5) * 18;
      let g = 97 + (macro - 0.5) * 28 + (med - 0.5) * 22 + (grain - 0.5) * 14;
      let b = 69 + (macro - 0.5) * 20 + (med - 0.5) * 16 + (grain - 0.5) * 12;

      if (isPebble > 0) {
        const pShade = 126 + pebble.id * 48;
        r = r * (1 - isPebble * 0.7) + pShade * isPebble * 0.7;
        g = g * (1 - isPebble * 0.7) + pShade * 0.94 * isPebble * 0.7;
        b = b * (1 - isPebble * 0.7) + pShade * 0.84 * isPebble * 0.7;
      }

      const o = idx * 4;
      dirtCol[o] = clampByte(r);
      dirtCol[o + 1] = clampByte(g);
      dirtCol[o + 2] = clampByte(b);
      dirtCol[o + 3] = 255;
      dirtH[idx] = macro * 0.25 + med * 0.35 + grain * 0.15 + isPebble * 0.45;
    }
  }
  const dirtNorm = buildNormalFromHeight(dirtH, N, 2.8);

  // --- 3. Striated Layered Rocky Cliff Stone (deep geological strata & crevices!) ---
  const cliffCol = new Uint8Array(pixels * 4);
  const cliffH = new Float32Array(pixels);
  for (let y = 0; y < N; y++) {
    const v = y / N;
    for (let x = 0; x < N; x++) {
      const u = x / N;
      const idx = y * N + x;
      const warp = tileFbm(u, v, 4, 3, 307) * 0.12;
      // Horizontal sedimentary rock strata + vertical fracture fissures
      const strata =
        Math.sin((v + warp) * Math.PI * 16) * 0.5 +
        Math.sin((v * 2.0 + warp * 1.4) * Math.PI * 16 + 1.3) * 0.28;
      const block = tileWorley(u, v + warp * 0.5, 10, 331);
      const crack = block.edge < 0.08 ? 1.0 - block.edge / 0.08 : 0.0;
      const fine = tileFbm(u, v, 24, 3, 359);

      const lit = 0.5 + strata * 0.24 + (fine - 0.5) * 0.28 + (block.id - 0.5) * 0.16;
      const crevice = 1.0 - crack * 0.52;
      // Warm grey-ochre slate stone
      const r = (108 + lit * 48) * crevice;
      const g = (102 + lit * 44) * crevice;
      const b = (92 + lit * 38) * crevice;

      const o = idx * 4;
      cliffCol[o] = clampByte(r);
      cliffCol[o + 1] = clampByte(g);
      cliffCol[o + 2] = clampByte(b);
      cliffCol[o + 3] = 255;
      cliffH[idx] = (0.5 + strata * 0.3 + fine * 0.2) * (1 - crack * 0.7);
    }
  }
  const cliffNorm = buildNormalFromHeight(cliffH, N, 4.4);

  // --- 4. Weathered Dark Charcoal Asphalt (aggregate grain + subtle tire polish) ---
  const aspCol = new Uint8Array(pixels * 4);
  const aspH = new Float32Array(pixels);
  for (let y = 0; y < N; y++) {
    const v = y / N;
    for (let x = 0; x < N; x++) {
      const u = x / N;
      const idx = y * N + x;
      const macro = tileFbm(u, v, 4, 3, 409);
      const med = tileFbm(u, v, 24, 2, 433);
      const speck = tileHash(x, y, N, 457);
      const speck2 = tileHash(x >> 1, y >> 1, N >> 1, 479);
      // Subtle weathered asphalt crack lines
      const crackCell = tileWorley(u, v, 6, 491);
      const microCrack = crackCell.edge < 0.018 ? 1.0 - crackCell.edge / 0.018 : 0.0;
      // Subtle longitudinal wheel-track darkening along road U (~0.27 & ~0.73)
      const trackL = Math.exp(-Math.pow((u - 0.27) * 9.5, 2));
      const trackR = Math.exp(-Math.pow((u - 0.73) * 9.5, 2));
      const wear = (trackL + trackR) * 7.5;

      const base =
        66 + (macro - 0.5) * 14 + (med - 0.5) * 10 + (speck - 0.5) * 20 + (speck2 - 0.5) * 12 - wear;
      const cVal = base * (1 - microCrack * 0.38);

      const o = idx * 4;
      aspCol[o] = clampByte(cVal * 0.96);
      aspCol[o + 1] = clampByte(cVal * 1.0);
      aspCol[o + 2] = clampByte(cVal * 1.07);
      aspCol[o + 3] = 255;
      aspH[idx] = 0.5 + (speck - 0.5) * 0.25 + (med - 0.5) * 0.18 - microCrack * 0.45;
    }
  }
  const aspNorm = buildNormalFromHeight(aspH, N, 1.8);

  // --- 5. Weathered Urban Concrete Flagstone Plaza & Sidewalk Slabs ---
  const plazaCol = new Uint8Array(pixels * 4);
  const plazaH = new Float32Array(pixels);
  const SLABS = 8;
  for (let y = 0; y < N; y++) {
    const v = y / N;
    for (let x = 0; x < N; x++) {
      const u = x / N;
      const idx = y * N + x;
      const row = Math.floor(v * SLABS);
      const stagger = (row & 1) * 0.5;
      const su = u * SLABS + stagger;
      const sv = v * SLABS;
      const colIdx = Math.floor(su);
      const fx = su - colIdx;
      const fy = sv - row;

      const borderDist = Math.min(fx, 1 - fx, fy, 1 - fy);
      const grout = borderDist < 0.042 ? 1.0 - borderDist / 0.042 : 0.0;
      const bevel = borderDist < 0.09 ? Math.min(1, (borderDist - 0.042) / 0.048) : 1.0;

      const slabTint = tileHash(colIdx, row, SLABS, 521);
      const weather = tileFbm(u, v, 6, 3, 547);
      const grain = tileHash(x, y, N, 571);

      // Warm-cool weathered European concrete paving slabs (reads cleanly under military units!)
      let r = 148 + (slabTint - 0.5) * 20 + (weather - 0.5) * 24 + (grain - 0.5) * 12;
      let g = 143 + (slabTint - 0.5) * 18 + (weather - 0.5) * 22 + (grain - 0.5) * 12;
      let b = 134 + (slabTint - 0.5) * 16 + (weather - 0.5) * 20 + (grain - 0.5) * 12;

      const groutShade = 1 - grout * 0.42;
      r *= groutShade;
      g *= groutShade;
      b *= groutShade;

      const o = idx * 4;
      plazaCol[o] = clampByte(r);
      plazaCol[o + 1] = clampByte(g);
      plazaCol[o + 2] = clampByte(b);
      plazaCol[o + 3] = 255;
      plazaH[idx] = 0.25 + bevel * 0.55 * (1 - grout) + (grain - 0.5) * 0.1 + weather * 0.12;
    }
  }
  const plazaNorm = buildNormalFromHeight(plazaH, N, 2.4);

  // --- 5b. Village Brick Paving: basket weave, pairs of bricks turning a quarter in alternate cells ---
  const brickCol = new Uint8Array(pixels * 4);
  const brickH = new Float32Array(pixels);
  const WEAVE = 8;
  for (let y = 0; y < N; y++) {
    const v = y / N;
    for (let x = 0; x < N; x++) {
      const u = x / N;
      const idx = y * N + x;
      const cu = Math.floor(u * WEAVE);
      const cv = Math.floor(v * WEAVE);
      const turned = ((cu + cv) & 1) === 1;
      const fu = u * WEAVE - cu;
      const fv = v * WEAVE - cv;
      // `across` runs over the two bricks of a cell, `along` follows their length
      const across = (turned ? fu : fv) * 2;
      const along = turned ? fv : fu;
      const half = Math.min(1, Math.floor(across));
      const fa = across - half;
      const jointDist = Math.min(fa * 0.5, (1 - fa) * 0.5, along, 1 - along);
      const joint = jointDist < 0.035 ? 1 - jointDist / 0.035 : 0;

      const brickTint = tileHash(cu * 2 + half, cv, WEAVE * 2, 811);
      const weather = tileFbm(u, v, 5, 3, 823);
      const grain = tileHash(x, y, N, 827);
      const shade = 1 + (brickTint - 0.5) * 0.2 + (weather - 0.5) * 0.18 + (grain - 0.5) * 0.08;
      const mix = joint * 0.75;
      const o = idx * 4;
      brickCol[o] = clampByte((turned ? 158 : 174) * shade * (1 - mix) + 118 * mix);
      brickCol[o + 1] = clampByte((turned ? 78 : 89) * shade * (1 - mix) + 98 * mix);
      brickCol[o + 2] = clampByte((turned ? 53 : 63) * shade * (1 - mix) + 82 * mix);
      brickCol[o + 3] = 255;
      brickH[idx] = 0.7 - joint * 0.4 + (brickTint - 0.5) * 0.12 + (grain - 0.5) * 0.08;
    }
  }
  const brickNorm = buildNormalFromHeight(brickH, N, 2.0);

  // --- 6. Rural Sandy / Pebble Riverbank ---
  const bankCol = new Uint8Array(pixels * 4);
  const bankH = new Float32Array(pixels);
  for (let y = 0; y < N; y++) {
    const v = y / N;
    for (let x = 0; x < N; x++) {
      const u = x / N;
      const idx = y * N + x;
      const macro = tileFbm(u, v, 4, 3, 607);
      const ripple = Math.sin(u * Math.PI * 10 + macro * 3.5) * 0.5 + 0.5;
      const pebble = tileWorley(u, v, 34, 631);
      const pBump = pebble.f1 < 0.27 ? (0.27 - pebble.f1) / 0.27 : 0;
      const grain = tileHash(x, y, N, 653);

      let r = 158 + (macro - 0.5) * 28 + (ripple - 0.5) * 14 + (grain - 0.5) * 16;
      let g = 141 + (macro - 0.5) * 24 + (ripple - 0.5) * 12 + (grain - 0.5) * 14;
      let b = 108 + (macro - 0.5) * 20 + (ripple - 0.5) * 10 + (grain - 0.5) * 12;

      if (pBump > 0) {
        const tone = 96 + pebble.id * 70;
        r = r * (1 - pBump * 0.65) + tone * pBump * 0.65;
        g = g * (1 - pBump * 0.65) + tone * 0.96 * pBump * 0.65;
        b = b * (1 - pBump * 0.65) + tone * 0.88 * pBump * 0.65;
      }

      const o = idx * 4;
      bankCol[o] = clampByte(r);
      bankCol[o + 1] = clampByte(g);
      bankCol[o + 2] = clampByte(b);
      bankCol[o + 3] = 255;
      bankH[idx] = macro * 0.22 + ripple * 0.16 + pBump * 0.52 + grain * 0.1;
    }
  }
  const bankNorm = buildNormalFromHeight(bankH, N, 2.6);

  // --- 7. Cut-Stone Ashlar Masonry Seawall & Bridge Abutment Courses ---
  const wallCol = new Uint8Array(pixels * 4);
  const wallH = new Float32Array(pixels);
  const COURSES = 8;
  const BLOCKS = 4;
  for (let y = 0; y < N; y++) {
    const v = y / N; // 0 = bottom (waterline), 1 = top (coping)
    for (let x = 0; x < N; x++) {
      const u = x / N;
      const idx = y * N + x;
      const course = Math.floor(v * COURSES);
      const stagger = (course & 1) * 0.5;
      const bu = u * BLOCKS + stagger;
      const bv = v * COURSES;
      const bIdx = Math.floor(bu);
      const fx = bu - bIdx;
      const fy = bv - course;

      const mortarX = Math.min(fx, 1 - fx);
      const mortarY = Math.min(fy, 1 - fy);
      const mortar = mortarX < 0.035 || mortarY < 0.06 ? 1.0 : 0.0;
      const blockTone = tileHash(bIdx, course, BLOCKS * 2, 709);
      const weather = tileFbm(u, v, 8, 3, 733);
      const grain = tileHash(x, y, N, 757);

      // Dark damp moss / waterline staining along the bottom third (RA2 Ref #07 Liberty Island!)
      const wetFactor = Math.max(0, Math.min(1, (0.34 - v) / 0.34));
      const copingBand = v > 0.88 ? 1.0 : 0.0;

      let r = 136 + (blockTone - 0.5) * 28 + (weather - 0.5) * 24 + (grain - 0.5) * 14;
      let g = 132 + (blockTone - 0.5) * 26 + (weather - 0.5) * 22 + (grain - 0.5) * 14;
      let b = 122 + (blockTone - 0.5) * 24 + (weather - 0.5) * 20 + (grain - 0.5) * 14;

      if (copingBand > 0) {
        r = 172 + (weather - 0.5) * 16;
        g = 168 + (weather - 0.5) * 16;
        b = 158 + (weather - 0.5) * 14;
      } else {
        // Damp mossy darkening near waterline
        r *= 1 - wetFactor * 0.44;
        g *= 1 - wetFactor * 0.34;
        b *= 1 - wetFactor * 0.48;
      }

      if (mortar > 0 && copingBand === 0) {
        r *= 0.52;
        g *= 0.52;
        b *= 0.52;
      }

      const o = idx * 4;
      wallCol[o] = clampByte(r);
      wallCol[o + 1] = clampByte(g);
      wallCol[o + 2] = clampByte(b);
      wallCol[o + 3] = 255;
      wallH[idx] = mortar > 0 && copingBand === 0 ? 0.15 : 0.72 + (blockTone - 0.5) * 0.18 + grain * 0.1;
    }
  }
  const wallNorm = buildNormalFromHeight(wallH, N, 3.2);

  // --- 8. Textured Ragged Dirt-Rimmed Blast Crater Decal (256×256 RGBA alpha feathered) ---
  const CN = 256;
  const craterData = new Uint8Array(CN * CN * 4);
  for (let y = 0; y < CN; y++) {
    const dy = (y / (CN - 1)) * 2 - 1;
    for (let x = 0; x < CN; x++) {
      const dx = (x / (CN - 1)) * 2 - 1;
      const dist = Math.sqrt(dx * dx + dy * dy);
      const ang = Math.atan2(dy, dx);
      // Organic ragged blast petals + soil scatter
      const nAng =
        Math.sin(ang * 7 + 0.5) * 0.065 +
        Math.cos(ang * 13 - 1.1) * 0.045 +
        (tileFbm(x / CN, y / CN, 10, 3, 829) - 0.5) * 0.18;
      const r = dist + nAng;
      const grain = tileHash(x, y, CN, 853);

      let cr = 26;
      let cg = 22;
      let cb = 19;
      let ca = 0;

      if (r < 0.38) {
        // Deep charred black-ash blast pit
        cr = 22 + grain * 12;
        cg = 19 + grain * 10;
        cb = 17 + grain * 9;
        ca = 240;
      } else if (r < 0.68) {
        // Exposed warm brown subsoil crater rim (RA2 Ref #09!)
        const t = (r - 0.38) / 0.3;
        cr = 32 * (1 - t) + (108 + grain * 24) * t;
        cg = 26 * (1 - t) + (82 + grain * 18) * t;
        cb = 22 * (1 - t) + (56 + grain * 14) * t;
        ca = 230;
      } else if (r < 0.96) {
        // Feathered outer dirt/soot blast scatter
        const t = (r - 0.68) / 0.28;
        cr = 92 + grain * 20;
        cg = 72 + grain * 16;
        cb = 50 + grain * 12;
        ca = Math.round((1 - t * t) * 195);
      }

      const o = (y * CN + x) * 4;
      craterData[o] = clampByte(cr);
      craterData[o + 1] = clampByte(cg);
      craterData[o + 2] = clampByte(cb);
      craterData[o + 3] = clampByte(ca);
    }
  }

  const grassAlbedo = makeDataTexture(grassCol, N, true, maxAnisotropy);
  const grassNormal = makeDataTexture(grassNorm, N, false, maxAnisotropy);
  const dirtAlbedo = makeDataTexture(dirtCol, N, true, maxAnisotropy);
  const dirtNormal = makeDataTexture(dirtNorm, N, false, maxAnisotropy);
  const cliffAlbedo = makeDataTexture(cliffCol, N, true, maxAnisotropy);
  const cliffNormal = makeDataTexture(cliffNorm, N, false, maxAnisotropy);
  const asphaltAlbedo = makeDataTexture(aspCol, N, true, maxAnisotropy);
  const asphaltNormal = makeDataTexture(aspNorm, N, false, maxAnisotropy);
  const plazaAlbedo = makeDataTexture(plazaCol, N, true, maxAnisotropy);
  const plazaNormal = makeDataTexture(plazaNorm, N, false, maxAnisotropy);
  const brickAlbedo = makeDataTexture(brickCol, N, true, maxAnisotropy);
  const brickNormal = makeDataTexture(brickNorm, N, false, maxAnisotropy);
  const sandBankAlbedo = makeDataTexture(bankCol, N, true, maxAnisotropy);
  const sandBankNormal = makeDataTexture(bankNorm, N, false, maxAnisotropy);
  const seawallAlbedo = makeDataTexture(wallCol, N, true, maxAnisotropy);
  const seawallNormal = makeDataTexture(wallNorm, N, false, maxAnisotropy);
  const craterDecal = makeDataTexture(craterData, CN, true, maxAnisotropy, false);

  return {
    grassAlbedo,
    grassNormal,
    dirtAlbedo,
    dirtNormal,
    cliffAlbedo,
    cliffNormal,
    asphaltAlbedo,
    asphaltNormal,
    plazaAlbedo,
    plazaNormal,
    brickAlbedo,
    brickNormal,
    sandBankAlbedo,
    sandBankNormal,
    seawallAlbedo,
    seawallNormal,
    craterDecal,
    dispose: () => {
      grassAlbedo.dispose();
      grassNormal.dispose();
      dirtAlbedo.dispose();
      dirtNormal.dispose();
      cliffAlbedo.dispose();
      cliffNormal.dispose();
      asphaltAlbedo.dispose();
      asphaltNormal.dispose();
      plazaAlbedo.dispose();
      plazaNormal.dispose();
      brickAlbedo.dispose();
      brickNormal.dispose();
      sandBankAlbedo.dispose();
      sandBankNormal.dispose();
      seawallAlbedo.dispose();
      seawallNormal.dispose();
      craterDecal.dispose();
    },
  };
}
