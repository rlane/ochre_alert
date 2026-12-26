import { FT, random, spread, type DecorDesign, type Sketch } from './sketch';

const SNOW = 0xf7fbff;
const BARK = 0x6e4d36;
const CUT = 0xd9b07a;
const WOOD = 0x9a6b42;
const DARK_WOOD = 0x6b4730;
const RED = 0xc23a30;
const YELLOW = 0xf2c230;
const STONE = 0x8a93a1;
const ICE = 0x8fc3dc;

/** Log along x with pale ends; snow lies on the topmost ones. */
function log(s: Sketch, r: number, length: number, x: number, y: number, z: number, snowy = false): void {
  s.pipe(BARK, r, length, [x, y, z], 'x', 8);
  s.pipe(CUT, r * 0.82, length + 0.03, [x, y, z], 'x', 8);
  if (snowy) s.box(SNOW, length * 0.96, 0.07, r * 1.5, [x, y + r * 0.82, z]);
}

function sledge(s: Sketch): void {
  for (const z of [-0.3, 0.3]) {
    s.track(0x8aa3c6, [[-2.4, z], [-1.8, z], [-1.2, z], [-0.6, z]], 0.16, 0.8);
    s.plank(RED, [-0.7, 0.06, z], [0.6, 0.06, z], 0.07, 0.06);
    s.plank(RED, [0.58, 0.06, z], [0.86, 0.24, z], 0.07, 0.06);
    s.plank(RED, [0.85, 0.22, z], [0.88, 0.46, z], 0.07, 0.06);
    for (const x of [-0.5, 0.35]) s.box(DARK_WOOD, 0.07, 0.24, 0.07, [x, 0.06, z]);
  }
  s.box(WOOD, 1.36, 0.06, 0.72, [-0.05, 0.28, 0]);
  s.box(DARK_WOOD, 0.07, 0.07, 0.7, [0.88, 0.42, 0]);
  for (const [y, zs] of [[0.44, [-0.22, 0, 0.22]], [0.62, [-0.11, 0.11]]] as const) for (const z of zs) log(s, 0.11, 0.95, -0.1, y, z);
  s.box(RED, 0.06, 0.46, 0.7, [-0.1, 0.32, 0]);
  s.limb(RED, [0.88, 0.44, 0], [1.4, 0.04, 0.25], 0.025);
}

function signpost(s: Sketch): void {
  s.lump(SNOW, [0.9, 0.22, 0.8], [0, -0.03, 0], 0.4, true);
  s.drum(0x8b939c, 0.055, 2, [0, 0, 0], 6);
  for (const [y, dir, turn, color] of [[1.72, 1, 0.75, RED], [1.44, -1, 0.95, YELLOW], [1.16, 1, 0.35, YELLOW]] as const) {
    const [c, d] = [Math.cos(turn) * dir, -Math.sin(turn) * dir];
    s.plank(YELLOW, [-c * 0.12, y, -d * 0.12], [c * 0.62, y, d * 0.62], 0.22, 0.05);
    s.plank(color, [c * 0.6, y, d * 0.6], [c * 0.78, y, d * 0.78], 0.13, 0.05);
  }
  s.lump(SNOW, [0.2, 0.1, 0.2], [0, 1.99, 0], 0, true);
}

function fort(s: Sketch): void {
  s.patch(0x9fb4d2, [2, 1.7], [0, 0], 0.55, 0.4, 7);
  for (let i = 0; i < 9; i++) {
    const a = -2.36 - 1.35 + (i / 8) * 2.7;
    const [x, z] = [Math.cos(a) * 1.45, Math.sin(a) * 1.45];
    for (let row = 0; row < (i % 2 ? 2 : 3); row++) s.box(row % 2 ? 0xe4eefa : SNOW, 0.42, 0.29, 0.5 - row * 0.03, [x, row * 0.28 - 0.02, z], [0, -a, 0]);
  }
  s.limb(DARK_WOOD, [-1.03, 0.6, -1.03], [-1, 2.1, -1.06], 0.035);
  s.plank(YELLOW, [-1, 1.88, -1.06], [-0.52, 1.8, -1.5], 0.38, 0.03);
  for (const [x, y, z] of [[0, 0, 0], [0.24, 0, 0.1], [0.08, 0, 0.25], [0.12, 0.17, 0.12], [-0.6, 0, 0.6], [-0.3, 0, -0.7]] as const) s.pebble(SNOW, [0.24, 0.17, 0.24], [x, y, z]);
}

function lamp(s: Sketch): void {
  s.drum(0x2c3138, 0.17, 0.2, [0, 0, 0], 8, 0.12);
  s.drum(0x2c3138, 0.055, 1.6, [0, 0.18, 0], 6);
  s.taper(0xffd27a, [0.2, 0.2], [0.34, 0.34], 0.36, [0, 1.8, 0]);
  s.parts[s.parts.length - 1].glow = 2;
  s.box(0x2c3138, 0.24, 0.05, 0.24, [0, 1.76, 0]);
  s.taper(0x2c3138, [0.46, 0.46], [0.08, 0.08], 0.2, [0, 2.16, 0]);
  s.taper(SNOW, [0.36, 0.36], [0.1, 0.1], 0.13, [0, 2.27, 0]);
  for (let i = 0; i < 8; i++) {
    const a = (i / 8) * 6.28;
    s.pebble(i % 4 === 1 ? RED : 0x3a7a4a, [0.15, 0.12, 0.15], [0.09 + Math.cos(a) * 0.02, 1.32 + Math.sin(a) * 0.2, Math.cos(a) * 0.2], a);
  }
}

export const ALPINE_DECOR: readonly DecorDesign[] = [
  {
    id: 'frozen-pond',
    family: 'frozen-pond',
    name: 'Frozen pond',
    layer: 'ground',
    halfSize: [3.4, 2.7],
    near: ['open'],
    weight: 0.25,
    draw(s) {
      s.patch(0xffffff, [3.4, 2.7], [0, 0], 0.85, 0.75, 3, 0.18);
      s.patch(ICE, [2.9, 2.2], [0, 0], 0.95, 0.88, 3, 0.18);
      s.patch(0x6aa9c8, [1.6, 1.1], [0.3, -0.1], 0.6, 0.3, 5);
      const crack = [[-1.7, 0.3], [-0.9, 0.05], [-0.3, 0.35], [0.5, 0], [1.2, 0.3], [1.9, 0.1]] as const;
      s.track(0xf2fbff, crack, 0.12, 0.95);
      s.track(0xf2fbff, [[-0.3, 0.35], [-0.1, 0.8], [0.3, 1.1], [0.35, 1.5]], 0.1, 0.9);
      s.track(0xf2fbff, [[0.5, 0], [0.5, -0.5], [0.9, -0.9], [0.9, -1.3]], 0.1, 0.9);
      for (const [x, z, k] of [[-2.7, 0.8, 0.55], [-2.5, 1.05, 0.3], [2.5, -1.2, 0.45], [1.7, 1.75, 0.4], [1.95, 1.6, 0.25], [-1.9, -1.6, 0.35]] as const) {
        s.lump(STONE, [0.6 * k, 0.34 * k, 0.5 * k], [x, 0, z], x);
        s.lump(SNOW, [0.46 * k, 0.14 * k, 0.4 * k], [x, 0.3 * k, z], x, true);
      }
    },
  },
  {
    id: 'frozen-pond-b',
    family: 'frozen-pond',
    name: 'Frozen tarn',
    layer: 'ground',
    halfSize: [4.1, 2.2],
    near: ['open'],
    weight: 0.23,
    draw(s) {
      // Elongated kidney-shaped tarn made from two offset ice lobes
      s.patch(0xffffff, [2.7, 1.85], [-1.1, 0.25], 0.85, 0.72, 11, 0.2);
      s.patch(0xffffff, [2.4, 1.75], [1.25, -0.25], 0.85, 0.72, 13, 0.2);
      s.patch(ICE, [2.25, 1.45], [-1.1, 0.25], 0.95, 0.86, 11, 0.2);
      s.patch(ICE, [2.0, 1.38], [1.25, -0.25], 0.95, 0.86, 13, 0.2);
      s.patch(0x63a3c4, [1.5, 0.85], [-0.9, 0.15], 0.55, 0.3, 17);
      s.patch(0x74b2d0, [1.1, 0.7], [1.1, -0.2], 0.5, 0.3, 19);
      // Wind-blown snow drift partially crossing the narrow waist
      s.patch(0xeef5fc, [1.05, 0.55], [0.15, 0.85], 0.82, 0.45, 21, 0.35);
      s.track(0xf2fbff, [[-2.7, 0.45], [-1.5, 0.1], [-0.2, 0.22], [1.0, -0.32], [2.4, -0.1]], 0.11, 0.95);
      s.track(0xf2fbff, [[-1.5, 0.1], [-1.9, -0.55], [-1.6, -1.0]], 0.09, 0.88);
      s.track(0xf2fbff, [[1.0, -0.32], [1.45, 0.35], [1.8, 0.75]], 0.09, 0.88);
      for (const [x, z, k] of [[-3.1, -0.3, 0.62], [-2.8, -0.65, 0.36], [-0.2, -1.1, 0.38], [3.0, 0.55, 0.5], [2.7, 0.82, 0.28], [1.3, -1.45, 0.32]] as const) {
        s.lump(STONE, [0.64 * k, 0.36 * k, 0.52 * k], [x, 0, z], x + z);
        s.lump(SNOW, [0.48 * k, 0.15 * k, 0.42 * k], [x, 0.32 * k, z], x + z, true);
      }
    },
  },
  {
    id: 'frozen-pond-c',
    family: 'frozen-pond',
    name: 'Ice pool',
    layer: 'ground',
    halfSize: [2.7, 2.6],
    near: ['open'],
    weight: 0.22,
    draw(s) {
      // Compact rounded alpine pool with deep center and radial pressure cracks
      s.patch(0xffffff, [2.65, 2.55], [0, 0], 0.86, 0.76, 29, 0.16);
      s.patch(0x88bed8, [2.2, 2.1], [0, 0], 0.96, 0.88, 29, 0.16);
      s.patch(0x5c9cbe, [1.25, 1.15], [-0.15, 0.1], 0.65, 0.35, 31);
      const hub: readonly [number, number] = [-0.25, 0.15];
      for (const branch of [
        [hub, [0.45, 0.45], [1.1, 0.85], [1.55, 0.95]],
        [hub, [0.35, -0.35], [0.85, -0.95], [1.2, -1.4]],
        [hub, [-0.95, 0.6], [-1.55, 0.8]],
        [hub, [-0.75, -0.55], [-1.35, -1.1]],
        [hub, [0.0, 0.9], [0.15, 1.55]],
      ] as const) {
        s.track(0xf4fcff, branch, 0.1, 0.92);
      }
      for (const [x, z, k] of [[-2.05, 0.4, 0.45], [1.9, 1.0, 0.48], [1.75, 1.25, 0.28], [1.65, -1.35, 0.38], [-1.4, -1.65, 0.42], [-0.2, 2.05, 0.32]] as const) {
        s.lump(STONE, [0.58 * k, 0.32 * k, 0.5 * k], [x, 0, z], x * 2);
        s.lump(SNOW, [0.44 * k, 0.13 * k, 0.38 * k], [x, 0.28 * k, z], x * 2, true);
      }
      // Sparse winter reeds poking through the snowy bank
      for (const [x, z, i] of [[-1.95, 0.95, 1], [-1.75, 1.2, 2], [1.65, -1.6, 3], [1.85, -1.2, 4], [-1.1, -1.85, 5]] as const) {
        s.tuft(0x9a8448, 3.2 * FT, [x, 0, z], 4, i + 40);
      }
    },
  },
  {
    id: 'thawed-meadow',
    family: 'thawed-meadow',
    name: 'Thawed meadow',
    layer: 'ground',
    halfSize: [6, 4.5],
    near: ['open', 'forest', 'road'],
    weight: 0.95,
    draw(s) {
      s.patch(0x9d9a86, [6.2, 4.6], [0, 0], 0.7, 0.5, 8, 0.45);
      for (const [x, z, k] of [[-1.6, 0.4, 2.7], [2.6, -1.1, 2], [1.7, 1.9, 1.5], [-3.9, -1.2, 1.1]] as const) s.patch(0x7d7455, [k, k * 0.68], [x, z], 0.85, 0.5, k * 10, 0.45);
      spread(150, 4.9, 4).forEach(([x, z, k], i) => s.tuft(i % 3 ? 0x66572c : 0xd2b566, (2.2 + k * 1.6) * FT, [x, 0, z * 0.72], 4, i));
      spread(22, 4.4, 9).forEach(([x, z, k], i) => s.pebble(STONE, [(2 + k * 4) * FT, (1.2 + k * 2) * FT, (2 + k * 3) * FT], [x, 0, z * 0.7], i));
    },
  },
  {
    id: 'thawed-meadow-b',
    family: 'thawed-meadow',
    name: 'Wind-scoured ridge',
    layer: 'ground',
    halfSize: [6.4, 3.1],
    near: ['open', 'forest', 'road'],
    weight: 0.85,
    draw(s) {
      // Narrow wind-swept strip of bare turf and scree
      s.patch(0xa49f8a, [6.5, 3.1], [0, 0], 0.72, 0.48, 37, 0.42);
      for (const [x, z, rx, rz, sd] of [[-2.4, -0.35, 2.5, 1.25, 41], [1.4, 0.45, 2.9, 1.35, 43], [4.1, -0.3, 1.4, 0.9, 47]] as const) {
        s.patch(0x766c4e, [rx, rz], [x, z], 0.82, 0.48, sd, 0.45);
      }
      spread(120, 5.4, 19).forEach(([x, z, k], i) => s.tuft(i % 2 ? 0xcab060 : 0x6a5c30, (2.0 + k * 1.5) * FT, [x, 0, z * 0.45], 4, i + 70));
      spread(34, 5.0, 23).forEach(([x, z, k], i) => s.pebble(i % 3 ? STONE : 0x767f8c, [(2.2 + k * 4.2) * FT, (1.2 + k * 2.2) * FT, (2 + k * 3.2) * FT], [x, 0, z * 0.46], i + 30));
    },
  },
  {
    id: 'thawed-meadow-c',
    family: 'thawed-meadow',
    name: 'Twin thawed clearings',
    layer: 'ground',
    halfSize: [5.4, 4.3],
    near: ['open', 'forest', 'road'],
    weight: 0.8,
    draw(s) {
      // Two offset mossy-brown lobes leaving a snowy indentation on the flanks
      s.patch(0x96937c, [3.6, 3.1], [-1.7, 0.7], 0.72, 0.48, 53, 0.44);
      s.patch(0x9b9680, [3.2, 2.7], [1.9, -0.8], 0.72, 0.48, 59, 0.44);
      s.patch(0x706d48, [2.1, 1.7], [-1.9, 0.85], 0.84, 0.48, 61, 0.42);
      s.patch(0x7d7250, [1.85, 1.45], [2.1, -0.75], 0.84, 0.48, 67, 0.42);
      spread(80, 2.8, 31).forEach(([x, z, k], i) => s.tuft(i % 3 ? 0x625e2e : 0xc8ac5c, (2.1 + k * 1.7) * FT, [-1.7 + x, 0, 0.7 + z * 0.82], 4, i + 120));
      spread(65, 2.4, 37).forEach(([x, z, k], i) => s.tuft(i % 3 ? 0x6e6032 : 0xd6ba6a, (2.0 + k * 1.5) * FT, [1.9 + x, 0, -0.8 + z * 0.8], 4, i + 210));
      for (const [x, z, k] of [[-2.6, 1.4, 0.45], [-0.9, -0.3, 0.35], [1.8, -1.5, 0.4], [3.1, -0.2, 0.3]] as const) {
        s.lump(STONE, [0.55 * k, 0.3 * k, 0.48 * k], [x, 0, z], x * 3);
      }
      spread(16, 4.2, 41).forEach(([x, z, k], i) => s.pebble(STONE, [(1.8 + k * 3.5) * FT, (1.1 + k * 1.8) * FT, (1.8 + k * 2.8) * FT], [x, 0, z * 0.72], i + 90));
    },
  },
  {
    id: 'log-pile',
    name: 'Timber stacks',
    layer: 'low',
    halfSize: [1.3, 1],
    near: ['forest'],
    weight: 1.2,
    draw(s) {
      s.patch(0x8f7c66, [1.5, 1.1], [0, 0.1], 0.65, 0.45, 2);
      const r = 1.05 * FT;
      const stack = (x: number, z: number, wide: number) => {
        for (let row = 0; row < 4; row++) for (let i = 0; i < wide - row; i++) {
          log(s, r, (17 + random(row * 9 + i) * 2.5) * FT, x + (random(i + row * 5) - 0.5) * 0.06, r + row * r * 1.74, z + (i - (wide - row - 1) / 2) * r * 2, row === 3);
        }
      };
      stack(-0.48, -0.1, 8);
      stack(0.55, 0.1, 6);
      for (const [x, z, a] of [[0.35, 0.72, 0.3], [-0.55, 0.75, -0.15]] as const) s.limb(BARK, [x - 0.36, r, z - a * 0.36], [x + 0.36, r, z + a * 0.36], r, r, 7);
    },
  },
  {
    id: 'stumps',
    name: 'Felled clearing',
    layer: 'low',
    halfSize: [1.8, 1.5],
    near: ['forest'],
    weight: 1.6,
    draw(s) {
      s.patch(0xb79f7c, [1.9, 1.5], [0, 0], 0.6, 0.35, 6, 0.45);
      spread(13, 1.6, 3).forEach(([x, z, k]) => {
        const r = (1.4 + k * 0.7) * FT;
        s.drum(BARK, r * 1.25, (1.6 + k) * FT, [x, 0, z], 7, r);
        s.drum(CUT, r * 0.88, 0.012, [x, (1.6 + k) * FT, z], 7);
      });
      for (const [x, z, a] of [[-0.2, 0.35, 0.5], [0.5, -0.5, -0.2], [0.75, 0.6, 1]] as const) {
        const [c, d] = [Math.cos(a) * 0.55, Math.sin(a) * 0.55];
        s.limb(BARK, [x - c, 0.05, z - d], [x + c, 0.04, z + d], 1.1 * FT, 0.8 * FT, 7);
        s.limb(CUT, [x - c * 1.01, 0.05, z - d * 1.01], [x - c * 0.99, 0.05, z - d * 0.99], 0.95 * FT, 0.95 * FT, 7);
      }
      spread(26, 1.4, 5).forEach(([x, z, k]) => s.box(CUT, 0.05, 0.015, 0.03, [x, 0, z], [0, k * 6, 0]));
    },
  },
  {
    id: 'fallen-pine',
    name: 'Fallen pine',
    layer: 'low',
    halfSize: [2.1, 0.9],
    near: ['forest'],
    weight: 1.1,
    draw(s) {
      s.limb(BARK, [-1.3, 0.3, 0], [1.9, 0.16, 0.2], 0.075, 0.03, 7);
      s.limb(SNOW, [-1.2, 0.335, 0], [0.1, 0.29, 0.07], 0.05, 0.045, 6);
      s.pipe(DARK_WOOD, 0.24, 0.08, [-1.33, 0.3, 0], 'x', 9);
      for (let i = 0; i < 7; i++) {
        const a = i * 0.9;
        s.limb(DARK_WOOD, [-1.33, 0.3, 0], [-1.42, 0.3 + Math.sin(a) * 0.36, Math.cos(a) * 0.36], 0.03, 0.01, 4);
      }
      // The crown, half sunk into the snow, with some of it still on top
      for (const [x, r, l, color] of [[-0.6, 0.72, 1.1, 0x2b6240], [0.15, 0.58, 1, 0x347549], [0.85, 0.42, 1.2, 0x418a55]] as const) {
        s.limb(color, [x, 0.27, x * 0.08], [x + l, 0.2, (x + l) * 0.1], r, 0.03, 8);
        s.limb(SNOW, [x + 0.12, 0.27 + r * 0.34, x * 0.08], [x + l * 0.8, 0.27, (x + l) * 0.1], r * 0.72, 0.03, 7);
      }
    },
  },
  {
    id: 'rail-fence',
    name: 'Half-buried fence',
    layer: 'low',
    halfSize: [2.35, 0.4],
    spots: ['track'],
    near: ['house'],
    weight: 1.3,
    turn: 'road',
    draw(s) {
      const [step, high] = [9 * FT, 5 * FT];
      const sink = (i: number) => Math.max(0, i - 7) * 0.035 + (i === 3 ? 0.06 : 0);
      for (let i = 0; i < 12; i++) {
        const x = (i - 5.5) * step;
        s.box(DARK_WOOD, 0.045, high - sink(i), 0.045, [x, 0, 0]);
        s.box(SNOW, 0.06, 0.022, 0.06, [x, high - sink(i), 0]);
        if (i === 11 || i === 5) continue;
        for (const y of [1.8, 3.8]) s.plank(WOOD, [x, y * FT - sink(i), 0.035], [x + step, y * FT - sink(i + 1), 0.035], 0.04, 0.025);
      }
      s.plank(WOOD, [-0.2, 0.17, 0.04], [0.15, 0.02, 0.12], 0.04, 0.025);
      for (const [x, w, h] of [[-0.95, 0.7, 0.1], [1.75, 1.1, 0.13], [2.2, 0.6, 0.09]] as const) s.lump(SNOW, [w, h, 0.42], [x, -0.015, 0.06], 0.1, true);
    },
  },
  {
    id: 'sledge',
    name: 'Logging sledge',
    layer: 'low',
    halfSize: [1, 0.4],
    spots: ['building'],
    beside: ['alpine-log-cabin', 'alpine-tall-chalet', 'alpine-hay-barn', 'alpine-crooked-farmhouse', 'alpine-long-farm', 'alpine-courtyard-farm'],
    share: 0.6,
    near: ['village'],
    weight: 0.7,
    draw(s) {
      s.copy(0.36, [0.3, 0], 0, () => sledge(s));
      for (const z of [-0.11, 0.11]) s.track(0x7f9cc4, [[-1.6, z + 0.3], [-1, z + 0.12], [-0.5, z + 0.02], [0.1, z]], 0.08, 0.9);
    },
  },
  {
    id: 'skis',
    name: 'Ski racks',
    layer: 'low',
    halfSize: [0.8, 0.5],
    spots: ['building', 'square'],
    beside: ['alpine-ski-hire', 'alpine-cable-car', 'alpine-ski-flats', 'alpine-grand-hotel'],
    near: [],
    weight: 0.6,
    draw(s) {
      s.patch(0x9fb4d2, [1, 0.7], [0, 0], 0.5, 0.4, 5);
      const colors = [RED, 0x2f7ec2, YELLOW, 0x3b9a6d, 0xe8862a];
      for (const z of [-0.28, 0.28]) {
        for (const x of [-0.5, 0, 0.5]) s.box(DARK_WOOD, 0.035, 0.2, 0.035, [x, 0, z]);
        s.box(WOOD, 1.08, 0.03, 0.04, [0, 0.19, z]);
        for (let i = 0; i < 10; i++) for (const k of [-0.012, 0.012]) {
          const x = (i - 4.5) * 0.105 + k;
          s.plank(colors[(i * 3 + (z > 0 ? 1 : 0)) % 5], [x, 0, z + 0.1], [x, 7 * FT, z - 0.02], 0.022, 0.018);
        }
      }
    },
  },
  {
    id: 'trail-sign',
    name: 'Trail signpost',
    layer: 'tall',
    halfSize: [0.3, 0.3],
    spots: ['fork'],
    near: [],
    weight: 0.5,
    turn: 'fixed',
    draw(s) {
      s.copy(0.24, [0, 0], 0, () => signpost(s));
    },
  },
  {
    id: 'lantern',
    name: 'Village lantern',
    layer: 'tall',
    halfSize: [0.6, 0.6],
    spots: ['street'],
    near: [],
    weight: 5,
    turn: 'fixed',
    draw(s) {
      s.patch(0xffd894, [0.95, 0.95], [0, 0], 0.8, 0.15, 3, 0.05);
      s.copy(0.285, [0, 0], 0, () => lamp(s));
    },
  },
  {
    id: 'snow-fort',
    name: 'Snowball fight',
    layer: 'scene',
    halfSize: [1.1, 1],
    near: ['house', 'village'],
    weight: 0.5,
    most: 5,
    turn: 'fixed',
    draw(s) {
      s.patch(0x9fb4d2, [1.2, 0.9], [0, 0], 0.6, 0.5, 7);
      s.copy(0.29, [-0.4, -0.4], 0, () => fort(s));
      s.copy(0.29, [0.45, 0.45], Math.PI, () => fort(s));
    },
  },
];
