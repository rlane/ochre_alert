import { FT, random, spread, winding, type DecorDesign, type Sketch } from './sketch';

const SAND_LIGHT = 0xdab577;
const SAND_SHADE = 0xa87d48;
const ROCK = 0xc08a58;
const ROCK_DARK = 0x9a6840;
const LIMESTONE = 0xe6d6b4;
const LIME_SHADE = 0xc9b48c;
const BONE = 0xf4ead2;
const CLAY = 0xc0673c;
const WOOD = 0x8d6844;
const CONCRETE = 0xb0aa9e;
const DRY = 0xc9ad60;
const CACTUS = 0x6d9a4c;
const TEAL = 0x2f9c98;
const RUST = 0x8a4a2c;

function jar(s: Sketch, x: number, z: number, h: number, color = CLAY): void {
  s.lathe(color, [[h * 0.16, 0], [h * 0.34, h * 0.35], [h * 0.36, h * 0.58], [h * 0.16, h * 0.86], [h * 0.22, h]], [x, 0, z], 7);
  s.drum(0x4a2a1c, h * 0.16, 0.012, [x, h, z], 5);
}

/** Oval pad between two points. */
function pad(s: Sketch, x: number, y: number, z: number, w: number, h: number, turn: number, lean: number): void {
  s.lump(CACTUS, [w, h, w * 0.32], [x + lean * 0.1, y, z], turn, true);
  for (const k of [-0.25, 0.05, 0.3]) s.pebble(k > 0 ? 0xd8483c : 0xf0b43a, [0.1, 0.1, 0.1], [x + lean * 0.1 + Math.cos(turn) * k * w, y + h * (0.93 - Math.abs(k) * 0.5), z - Math.sin(turn) * k * w], k);
}

function pear(s: Sketch): void {
  pad(s, 0, 0, 0, 0.62, 0.62, 0.5, 0);
  pad(s, 0.38, 0.05, 0.3, 0.52, 0.5, -0.5, 0.3);
  pad(s, -0.42, 0, 0.25, 0.54, 0.56, 1.2, -0.3);
  pad(s, 0.12, 0.52, -0.05, 0.5, 0.52, 0.1, 0.4);
  pad(s, -0.3, 0.5, 0.12, 0.42, 0.44, 1, -0.5);
  pad(s, 0.52, 0.45, 0.3, 0.36, 0.38, -0.8, 0.5);
  pad(s, -0.12, 0.02, -0.5, 0.48, 0.44, 0.2, 0);
  s.lump(ROCK, [0.34, 0.2, 0.28], [0.75, 0, -0.3], 1);
}

function rubble(s: Sketch): void {
  s.patch(0xa39a88, [2, 1.6], [0, 0], 0.7, 0.45, 52, 0.4);
  s.lump(CONCRETE, [1.7, 0.42, 1.3], [0, 0, 0], 0.4);
  const slabs = [[-0.35, 0.28, 0.1, 0.9, 0.35], [0.4, 0.2, -0.25, 0.7, -0.4], [0.15, 0.14, 0.62, 0.6, 0.2], [-0.8, 0.02, -0.45, 0.5, 0.1]] as const;
  for (const [x, y, z, w, tilt] of slabs) s.box(x > 0 ? 0xc4beb1 : 0x989286, w, 0.13, w * 0.7, [x, y, z], [tilt, x * 4, tilt * 0.8]);
  for (const [x, z, dx] of [[-0.3, 0.1, -0.35], [-0.15, 0.2, 0.1], [0.45, -0.2, 0.3]] as const) {
    s.limb(RUST, [x, 0.3, z], [x + dx * 0.5, 0.85, z + 0.05], 0.022, 0.022, 4);
    s.limb(RUST, [x + dx * 0.5, 0.85, z + 0.05], [x + dx * 1.4, 1, z + 0.15], 0.022, 0.02, 4);
  }
  s.box(LIMESTONE, 0.95, 0.75, 0.14, [-0.1, 0, -0.75]);
  s.box(LIMESTONE, 0.4, 0.3, 0.14, [-0.37, 0.74, -0.75]);
  s.box(TEAL, 0.96, 0.3, 0.04, [-0.1, 0.25, -0.67]);
  spread(8, 1.5, 6).forEach(([x, z, k], i) => s.lump(i % 2 ? CONCRETE : 0xb5714e, [0.2 + k * 0.1, 0.14, 0.18], [x, 0, z], i));
}

function cart(s: Sketch, cloth: number): void {
  s.box(TEAL, 1.5, 0.09, 0.86, [0, 0.52, 0]);
  for (const z of [-0.4, 0.4]) s.box(TEAL, 1.5, 0.2, 0.06, [0, 0.58, z]);
  for (const x of [-0.72, 0.72]) s.box(TEAL, 0.06, 0.2, 0.8, [x, 0.58, 0]);
  for (const z of [-0.5, 0.5]) {
    s.pipe(0x4b3626, 0.38, 0.07, [0.25, 0.38, z], 'z', 9);
    s.pipe(0xe0b050, 0.27, 0.085, [0.25, 0.38, z], 'z', 9);
    s.limb(WOOD, [-0.7, 0.56, z * 0.7], [-1.35, 0.62, z * 0.7], 0.035);
    s.box(WOOD, 0.07, 0.54, 0.07, [-0.62, 0, z * 0.74]);
  }
  let i = 0;
  for (const [y, xs, zs] of [[0.6, [-0.5, -0.17, 0.17, 0.5], [-0.22, 0.04, 0.28]], [0.8, [-0.33, 0, 0.33], [-0.1, 0.16]]] as const)
    for (const x of xs) for (const z of zs) s.pebble(i++ % 4 === 1 ? 0xe9b83c : 0x3f8a3c, [0.32, 0.2, 0.27], [x, y, z]);
  s.limb(BONE, [-0.1, 0.6, -0.1], [-0.1, 2, -0.1], 0.03);
  s.parasol([-0.1, 1.76, -0.1], 1.02, 0.38, [cloth, BONE]);
}

/** Draws a jittered honeycomb of dried-clay cracks inside the given inclusion test. */
function crackedClay(
  s: Sketch,
  size: number,
  maxRow: number,
  maxCol: number,
  inside: (x: number, z: number) => number,
  seed: number,
  color = 0x7d5a34,
  width = 0.028
): void {
  const lines: [number, number, number, number][] = [];
  const done = new Set<string>();
  const corner = (x: number, z: number): [number, number] => {
    const j = Math.sin(Math.round(x * 50) * 12.9 + Math.round(z * 50) * 78.2 + seed) * 43758.5;
    const f = j - Math.floor(j);
    return [x + (f - 0.5) * size * 0.88, z + (((f * 7) % 1) - 0.5) * size * 0.88];
  };
  for (let row = -maxRow; row <= maxRow; row++) for (let col = -maxCol; col <= maxCol; col++) {
    const [cx, cz] = [(col + (row % 2 ? 0.5 : 0)) * size * 1.732, row * size * 1.5];
    for (let i = 0; i < 6; i++) {
      const at = (k: number): [number, number] => [cx + Math.sin((k * Math.PI) / 3) * size, cz + Math.cos((k * Math.PI) / 3) * size];
      const [a, b] = [at(i), at(i + 1)];
      const mid = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
      const key = mid.map((v) => Math.round(v * 50)).join();
      const out = inside(mid[0], mid[1]);
      if (done.has(key) || out > 1) continue;
      done.add(key);
      const [p, q] = [corner(...a), corner(...b)];
      if (random(done.size + seed * 17) > out * 0.75 - 0.2) lines.push([...p, ...q]);
    }
  }
  s.cracks(color, lines, width, 0.8);
}

export const DESERT_DECOR: readonly DecorDesign[] = [
  {
    id: 'sand-drift',
    family: 'sand-drift',
    name: 'Crescent dune',
    layer: 'ground',
    halfSize: [2.6, 3.1],
    near: ['open', 'house', 'road'],
    weight: 0.65,
    turn: 'fixed',
    draw(s) {
      const crescent = (cx: number, cz: number, k: number) => {
        const arc = (r: number, dx: number) => Array.from({ length: 13 }, (_, i): [number, number] => {
          const a = -1.35 + (i / 12) * 2.7;
          return [cx + (Math.cos(a) * r + dx) * k, cz + Math.sin(a) * r * 1.15 * k];
        });
        s.track(SAND_SHADE, arc(1.75, 0.15), 1 * k, 0.75);
        s.track(SAND_LIGHT, arc(1.6, -0.25), 1.15 * k, 0.95);
        s.track(0xe2c086, arc(1.66, -0.02), 0.28 * k, 0.9);
      };
      crescent(-0.6, -0.5, 1.15);
      crescent(1.3, 1.6, 0.6);
      crescent(1.2, -2.2, 0.5);
    },
  },
  {
    id: 'sand-drift-b',
    family: 'sand-drift',
    name: 'Wind-rippled ridge',
    layer: 'ground',
    halfSize: [3.3, 2.3],
    near: ['open', 'house', 'road'],
    weight: 0.6,
    turn: 'fixed',
    draw(s) {
      // Sweeping gently curved sand ridge with parallel wind-ripple ribs trailing behind
      const ridge = (cx: number, cz: number, len: number, curve: number, w: number) => {
        const line = (dx: number) => Array.from({ length: 13 }, (_, i): [number, number] => {
          const t = i / 12 - 0.5;
          return [cx + (0.25 - t * t) * curve + t * len * 0.22 + dx, cz + t * len];
        });
        s.track(SAND_SHADE, line(w * 0.24), w * 1.0, 0.72);
        s.track(SAND_LIGHT, line(-w * 0.22), w * 1.12, 0.94);
        s.track(0xe6c68e, line(0), w * 0.26, 0.9);
      };
      ridge(-0.45, 0.0, 3.9, 1.35, 0.98);
      ridge(1.15, -0.4, 2.6, 0.85, 0.66);
      ridge(-1.85, 0.5, 2.1, 0.65, 0.56);
    },
  },
  {
    id: 'sand-drift-c',
    family: 'sand-drift',
    name: 'Twin barchan dunes',
    layer: 'ground',
    halfSize: [3.1, 2.7],
    near: ['open', 'house', 'road'],
    weight: 0.55,
    turn: 'fixed',
    draw(s) {
      s.patch(0xd7b377, [2.8, 2.2], [-0.2, 0.1], 0.45, 0.25, 63, 0.4);
      const crescent = (cx: number, cz: number, k: number, span: number) => {
        const arc = (r: number, dx: number) => Array.from({ length: 13 }, (_, i): [number, number] => {
          const a = -span + (i / 12) * span * 2;
          return [cx + (Math.cos(a) * r + dx) * k, cz + Math.sin(a) * r * 1.1 * k];
        });
        s.track(SAND_SHADE, arc(1.65, 0.18), 0.95 * k, 0.74);
        s.track(SAND_LIGHT, arc(1.5, -0.24), 1.1 * k, 0.94);
        s.track(0xe4c288, arc(1.58, -0.02), 0.26 * k, 0.9);
      };
      crescent(-1.25, 0.75, 0.88, 1.25);
      crescent(0.85, -0.85, 0.92, 1.3);
      for (const [x, z, i] of [[-0.2, 1.7, 1], [1.9, -1.65, 2], [-1.9, -0.6, 3]] as const) {
        s.tuft(DRY, 2.4 * FT, [x, 0, z], 5, i + 77);
      }
    },
  },
  {
    id: 'clay-pan',
    family: 'clay-pan',
    name: 'Cracked clay pan',
    layer: 'ground',
    halfSize: [3.1, 2.4],
    near: ['open'],
    weight: 0.55,
    draw(s) {
      s.patch(0xdcc7a0, [3.2, 2.5], [0, 0], 0.95, 0.75, 41, 0.25);
      s.patch(0xc7a97c, [1.7, 1.2], [0.2, 0], 0.6, 0.3, 42);
      crackedClay(s, 0.19, 8, 9, (x, z) => Math.hypot(x / 2.45, z / 1.9), 0);
    },
  },
  {
    id: 'clay-pan-b',
    family: 'clay-pan',
    name: 'Alkali flat',
    layer: 'ground',
    halfSize: [3.8, 1.9],
    near: ['open'],
    weight: 0.5,
    draw(s) {
      // Long sun-bleached playa strip with wider mud plates and dry rim pebbles
      s.patch(0xe4d4b2, [3.9, 1.95], [0, 0], 0.94, 0.74, 71, 0.28);
      s.patch(0xcfb284, [2.6, 1.05], [-0.25, 0.05], 0.62, 0.32, 73, 0.3);
      crackedClay(s, 0.25, 6, 9, (x, z) => Math.hypot(x / 3.15, z / 1.45), 11, 0x745330, 0.032);
      spread(14, 3.2, 19).forEach(([x, z, k], i) => {
        if (Math.hypot(x / 2.6, z / 1.2) < 0.85) return;
        const r = (1.1 + k * 2.2) * FT;
        s.pebble(i % 2 ? LIME_SHADE : ROCK, [r * 1.3, r * 0.65, r], [x, 0, z * 0.48], i + 40);
      });
    },
  },
  {
    id: 'clay-pan-c',
    family: 'clay-pan',
    name: 'Twin baked pools',
    layer: 'ground',
    halfSize: [2.9, 2.7],
    near: ['open'],
    weight: 0.45,
    draw(s) {
      // Two overlapping irregular dried-up mud pools with denser fine cracks
      s.patch(0xd8c196, [2.1, 1.8], [-0.75, 0.55], 0.94, 0.72, 79, 0.28);
      s.patch(0xdcc8a2, [1.75, 1.55], [1.05, -0.75], 0.94, 0.72, 83, 0.28);
      s.patch(0xc29e6c, [1.2, 0.95], [-0.8, 0.55], 0.62, 0.32, 89);
      s.patch(0xc8a676, [0.95, 0.8], [1.1, -0.75], 0.58, 0.32, 97);
      crackedClay(
        s,
        0.165,
        9,
        10,
        (x, z) => Math.min(Math.hypot((x + 0.75) / 1.65, (z - 0.55) / 1.38), Math.hypot((x - 1.05) / 1.38, (z + 0.75) / 1.18)),
        23,
        0x7a5632,
        0.024
      );
    },
  },
  {
    id: 'gravel',
    family: 'gravel',
    name: 'Stony ground',
    layer: 'ground',
    halfSize: [2.7, 2.1],
    near: ['open', 'road', 'house'],
    weight: 0.72,
    draw(s) {
      s.patch(0xa98760, [2.9, 2.2], [0, 0], 0.75, 0.4, 44, 0.4);
      s.patch(0x94714a, [1.3, 0.8], [-0.6, 0.2], 0.6, 0.3, 45, 0.4);
      spread(85, 2.4, 5).forEach(([x, z, k], i) => {
        const r = (1 + k * k * k * 4) * FT;
        s.pebble([ROCK, ROCK_DARK, LIME_SHADE][i % 3], [r * 1.3, r * 0.7, r], [x, 0, z * 0.75], i);
      });
      spread(16, 2.1, 8).forEach(([x, z], i) => s.tuft(DRY, 2.6 * FT, [x, 0, z * 0.75], 6, i));
    },
  },
  {
    id: 'gravel-b',
    family: 'gravel',
    name: 'Rocky scree strip',
    layer: 'ground',
    halfSize: [3.5, 1.7],
    near: ['open', 'road', 'house'],
    weight: 0.68,
    draw(s) {
      // Elongated desert pavement with low limestone boulders anchoring one flank
      s.patch(0xa48058, [3.6, 1.75], [0, 0], 0.76, 0.42, 62, 0.4);
      s.patch(0x8e6b46, [2.1, 0.75], [0.5, -0.2], 0.62, 0.32, 64, 0.38);
      for (const [x, z, w, h, c] of [[-1.6, -0.35, 0.56, 0.24, ROCK], [-1.25, -0.1, 0.34, 0.16, LIME_SHADE], [1.45, 0.32, 0.5, 0.22, ROCK_DARK], [0.25, -0.5, 0.38, 0.18, LIMESTONE]] as const) {
        s.lump(c, [w, h, w * 0.82], [x, 0, z], x * 2 + z);
      }
      spread(72, 3.0, 17).forEach(([x, z, k], i) => {
        const r = (1 + k * k * k * 3.8) * FT;
        s.pebble([ROCK_DARK, ROCK, LIME_SHADE][i % 3], [r * 1.35, r * 0.68, r], [x, 0, z * 0.45], i + 30);
      });
      spread(12, 2.8, 22).forEach(([x, z], i) => s.tuft(DRY, 2.5 * FT, [x, 0, z * 0.46], 5, i + 50));
    },
  },
  {
    id: 'gravel-c',
    family: 'gravel',
    name: 'Boulder scree',
    layer: 'ground',
    halfSize: [2.5, 2.5],
    near: ['open', 'road', 'house'],
    weight: 0.6,
    draw(s) {
      // Twin-lobed rocky patch with clustered angular desert stones and hardy dry scrub
      s.patch(0xb29068, [2.2, 1.9], [-0.45, 0.45], 0.74, 0.42, 68, 0.4);
      s.patch(0x9a7852, [1.8, 1.6], [0.75, -0.55], 0.7, 0.38, 70, 0.42);
      for (const [x, z, w, h, c] of [
        [-0.75, 0.5, 0.62, 0.28, ROCK],
        [-0.35, 0.78, 0.38, 0.18, LIMESTONE],
        [-1.1, 0.22, 0.34, 0.16, ROCK_DARK],
        [0.9, -0.6, 0.54, 0.24, ROCK_DARK],
        [1.22, -0.35, 0.32, 0.16, LIME_SHADE],
        [0.2, -1.2, 0.36, 0.18, ROCK],
      ] as const) {
        s.lump(c, [w, h, w * 0.85], [x, 0, z], x * 3 - z);
      }
      spread(56, 2.1, 29).forEach(([x, z, k], i) => {
        const r = (1.1 + k * k * 3.2) * FT;
        s.pebble([ROCK, LIME_SHADE, ROCK_DARK][i % 3], [r * 1.25, r * 0.7, r], [x, 0, z * 0.9], i + 80);
      });
      spread(14, 1.95, 33).forEach(([x, z], i) => s.tuft(i % 3 ? DRY : 0x8e9148, 2.8 * FT, [x, 0, z * 0.9], 6, i + 110));
    },
  },
  {
    id: 'prickly-pear',
    name: 'Prickly pear',
    layer: 'low',
    halfSize: [1.1, 0.8],
    near: ['open', 'house', 'road'],
    weight: 1.3,
    draw(s) {
      s.patch(0xa98a58, [1.2, 0.9], [0, 0], 0.65, 0.4, 46);
      for (const [x, z, k, a] of [[-0.35, -0.1, 0.42, 0], [0.35, 0.05, 0.36, 1.2], [0, 0.45, 0.27, 2.4], [0.75, -0.3, 0.2, 0.6]] as const) s.copy(k, [x, z], a, () => pear(s));
    },
  },
  {
    id: 'sandstone',
    name: 'Layered sandstone',
    layer: 'low',
    halfSize: [1.6, 1.3],
    near: ['open', 'hill'],
    weight: 1,
    draw(s) {
      s.patch(0xa87d48, [2, 1.5], [0, 0], 0.55, 0.45, 48);
      const stack = (x: number, z: number, k: number, layers: number) => {
        let y = -0.04;
        for (let i = 0; i < layers; i++) {
          const r = k * (1 - i * 0.13 + (i % 2 ? 0.1 : 0));
          const h = 0.17 * k * (i % 2 ? 0.75 : 1.25);
          const geo = i % 2 ? LIMESTONE : i % 4 ? ROCK_DARK : ROCK;
          s.lathe(geo, [[r * 0.74, 0], [r * 0.8, h * 0.5], [r * 0.72, h]], [x + i * 0.05 * k, y, z - i * 0.03 * k], 7);
          y += h - 0.005;
        }
      };
      stack(-0.35, -0.15, 1, 5);
      stack(0.75, 0.4, 0.62, 3);
      stack(-0.6, 0.95, 0.4, 2);
      s.lump(ROCK, [0.3, 0.2, 0.26], [0.9, 0, -0.6], 2);
    },
  },
  {
    id: 'clay-jars',
    name: 'Potter’s yard',
    layer: 'low',
    halfSize: [0.9, 0.6],
    spots: ['building'],
    beside: ['desert-courtyard-house', 'desert-terrace-house', 'desert-vaulted-house', 'desert-beehive-house', 'desert-wind-catcher', 'desert-merchant-house', 'desert-souk'],
    share: 0.5,
    near: [],
    weight: 0.6,
    draw(s) {
      s.patch(0xb98f5a, [1.1, 0.8], [0, 0], 0.6, 0.5, 51, 0.3);
      for (const [cx, color] of [[-0.42, TEAL], [0.42, 0xc98f3c]] as const) {
        s.box(LIMESTONE, 0.72, 0.012, 0.9, [cx, 0, 0]);
        for (const z of [-0.36, 0.36]) s.box(color, 0.72, 0.024, 0.08, [cx, 0, z]);
        for (let i = 0; i < 15; i++) {
          const [x, z, k] = [cx + ((i % 3) - 1) * 0.2, (Math.floor(i / 3) - 2) * 0.165, random(i + cx * 100 + 70)];
          s.copy(1, [x, z], 0, () => jar(s, 0, 0, (2.2 + k * 1.9) * FT, [CLAY, 0xd0854f, 0xb35630][i % 3]));
        }
      }
    },
  },
  {
    id: 'dry-wash',
    name: 'Dry stream bed',
    layer: 'ground',
    halfSize: [4.6, 1.4],
    near: ['open', 'road'],
    weight: 1.2,
    most: 10,
    draw(s) {
      s.track(0xa1753f, winding(10, 0.9, 0, 24), 1.15, 0.7);
      s.track(0xe0cda4, winding(9.6, 0.9, 0, 24), 0.7, 0.95);
      s.track(0xc2a578, winding(8.4, 0.9, 0.06, 24), 0.2, 0.8);
      winding(8.6, 0.9, 0, 60).forEach(([x, z], i) => {
        const [k, m] = [random(i + 90), random(i + 190)];
        const r = (1 + k * k * 3) * FT;
        s.pebble(i % 2 ? LIME_SHADE : ROCK_DARK, [r * 1.3, r * 0.7, r], [x, 0, z + (m - 0.5) * 0.75], i);
      });
      winding(8, 0.9, 0.5, 9).forEach(([x, z], i) => (i % 3 ? s.tuft(DRY, 3 * FT, [x, 0, z], 7, i) : s.bush(0x7f8f3e, (2 + random(i) * 1.5) * FT, [x, 0, z])));
    },
  },
  {
    id: 'rubble',
    name: 'Rubble heap',
    layer: 'low',
    halfSize: [1.1, 0.9],
    spots: ['building'],
    beside: ['desert-unfinished-house', 'oil-derrick'],
    share: 0.7,
    near: ['open'],
    weight: 0.6,
    draw(s) {
      s.copy(0.55, [0, 0], 0, () => rubble(s));
      spread(26, 1, 6).forEach(([x, z, k], i) => s.box(i % 2 ? CONCRETE : 0xb5714e, (1 + k * 2) * FT, 0.03, 1.4 * FT, [x, 0, z], [0, k * 6, 0]));
    },
  },
  {
    id: 'acacia',
    name: 'Flat-topped acacia',
    layer: 'tall',
    isTree: true,
    halfSize: [1.4, 1.4],
    near: ['open', 'house', 'road'],
    weight: 1.1,
    draw(s) {
      s.patch(0xa98a58, [1.8, 1.4], [0.2, 0], 0.55, 0.4, 54);
      s.copy(0.78, [0, 0], 0, () => {
        s.limb(WOOD, [0, -0.05, 0], [0.18, 0.85, 0.05], 0.075, 0.055, 6);
        const tips = [[-0.7, 2, -0.15], [0.85, 2.08, 0.05], [0.15, 2.2, -0.65], [0.1, 1.95, 0.7]] as const;
        for (const [x, y, z] of tips) s.limb(WOOD, [0.17, 0.8, 0.05], [x, y, z], 0.04, 0.02, 5);
        for (const [i, [x, y, z]] of tips.entries()) {
          const w = [1.5, 1.6, 1.35, 1.1][i];
          s.lump(0x7f8f3e, [w, 0.13, w * 0.85], [x, y - 0.04, z], i);
          s.lump(0x9db04e, [w * 0.7, 0.12, w * 0.6], [x - 0.05, y + 0.05, z - 0.03], i + 1);
        }
      });
    },
  },
  {
    id: 'melon-cart',
    name: 'Street market',
    layer: 'scene',
    halfSize: [1.2, 0.8],
    spots: ['building', 'square', 'corner'],
    beside: ['desert-souk', 'desert-corner-shop', 'desert-shophouses'],
    near: [],
    weight: 0.5,
    most: 12,
    turn: 'fixed',
    draw(s) {
      s.patch(0xb98f5a, [1.3, 1], [0, 0], 0.55, 0.5, 58, 0.3);
      const cloths = [TEAL, 0xe0a030, 0x6f9a4c, 0xc9743c, TEAL, 0xe0a030];
      for (let i = 0; i < 6; i++) s.copy(0.235, [((i % 3) - 1) * 0.72 + (random(i + 8) - 0.5) * 0.12, i > 2 ? 0.38 : -0.38], (random(i + 20) - 0.5) * 0.7 + (i > 2 ? Math.PI : 0), () => cart(s, cloths[i]));
    },
  },
  {
    id: 'ruins',
    name: 'Broken colonnade',
    layer: 'scene',
    halfSize: [2.3, 1.2],
    near: ['open'],
    weight: 0.4,
    most: 2,
    turn: 'fixed',
    draw(s) {
      s.patch(0xb8925c, [2.8, 1.7], [0, 0], 0.65, 0.55, 56);
      for (let i = 0; i < 13; i++) for (let k = 0; k < 4; k++) {
        const m = random(i * 5 + k + 300);
        if (m < 0.16 + Math.abs(i - 6) * 0.05) continue;
        s.box(m > 0.6 ? LIMESTONE : LIME_SHADE, 0.31, 0.03 + m * 0.012, 0.31, [(i - 6) * 0.33, 0, (k - 1) * 0.33]);
      }
      const [r, high, row] = [1.75 * FT, 28 * FT, -0.62];
      [1, 1, 1, 0.55, 0.12, 1, 0.3].forEach((share, i) => {
        const x = (i - 3) * 0.62;
        s.box(LIME_SHADE, 0.24, 0.07, 0.24, [x, 0, row]);
        s.drum(LIMESTONE, r, high * share, [x, 0.07, row], 9, r * (1 - share * 0.12));
        for (let y = 0.25; y < high * share; y += 0.24) s.drum(LIME_SHADE, r * 1.02, 0.014, [x, y, row], 9);
        if (share < 1) return;
        s.drum(LIMESTONE, r * 0.9, 0.08, [x, 0.07 + high, row], 9, r * 1.6);
        s.box(LIME_SHADE, 0.27, 0.05, 0.27, [x, 0.15 + high, row]);
      });
      s.box(LIMESTONE, 1.5, 0.13, 0.2, [-1.24, 0.2 + high, row]);
      s.box(LIME_SHADE, 1.56, 0.04, 0.26, [-1.24, 0.33 + high, row]);
      for (const [x, z, a] of [[0.25, 0.1, 0.3], [0.62, 0.22, 0.35], [1, 0.3, 0.2], [-0.7, 0.75, 1.2]] as const) s.limb(LIMESTONE, [x - Math.cos(a) * 0.14, r, z - Math.sin(a) * 0.14], [x + Math.cos(a) * 0.14, r, z + Math.sin(a) * 0.14], r, r, 9);
      spread(20, 2, 7).forEach(([x, z, k], i) => s.lump(i % 2 ? LIMESTONE : LIME_SHADE, [(1 + k * 2.5) * FT, (1 + k) * FT, 2 * FT], [x, 0, z * 0.7], i));
      spread(12, 2, 3).forEach(([x, z], i) => s.tuft(DRY, 2.8 * FT, [x, 0, z * 0.7], 6, i));
    },
  },
];
