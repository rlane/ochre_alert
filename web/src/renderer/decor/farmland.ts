import { FT, random, spread, winding, type DecorDesign, type Sketch } from './sketch';

const HAY = 0xe3bd58;
const HAY_DARK = 0xbf9540;
const WOOD = 0xa88a68;
const DARK_WOOD = 0x6e5138;
const WHITE = 0xfffbf0;
const STEEL = 0xc6cdd2;
const RED = 0xd1452f;
const DIRT = 0x86683f;
const GRASS = 0x9cae48;
const DRY_GRASS = 0xc4b45c;
const PUMPKIN = 0xec7d22;
const COAT = 0x96704a;
const YELLOW_FLOWER = 0xf5d13c;

function roundBale(s: Sketch, x: number, z: number, turn: number, r = 0.6): void {
  const [c, d] = [Math.cos(turn) * 0.42, Math.sin(turn) * 0.42];
  s.limb(HAY, [x - c, r, z - d], [x + c, r, z + d], r, r, 12);
  for (const k of [-0.66, -0.22, 0.22, 0.66]) s.limb(0xd3aa48, [x + c * (k - 0.1), r, z + d * (k - 0.1)], [x + c * (k + 0.1), r, z + d * (k + 0.1)], r + 0.012, r + 0.012, 12);
  s.limb(HAY_DARK, [x - c * 1.03, r, z - d * 1.03], [x + c * 1.03, r, z + d * 1.03], r * 0.62, r * 0.62, 10);
  s.limb(HAY, [x - c * 1.06, r, z - d * 1.06], [x + c * 1.06, r, z + d * 1.06], r * 0.3, r * 0.3, 8);
}

function pumpkin(s: Sketch, x: number, z: number, r: number): void {
  s.lathe(PUMPKIN, [[r * 0.5, 0], [r, r * 0.45], [r * 0.95, r * 0.95], [r * 0.4, r * 1.3]], [x, 0, z], 7);
  s.limb(0x55702f, [x, r * 1.2, z], [x + r * 0.2, r * 1.75, z], r * 0.16, r * 0.1, 4);
}

function scarecrow(s: Sketch): void {
  s.box(DARK_WOOD, 0.08, 1.75, 0.08, [0, 0, 0]);
  s.box(DARK_WOOD, 0.07, 0.07, 1.7, [0, 1.2, 0]);
  s.taper(COAT, [0.3, 0.44], [0.32, 0.56], 0.56, [0, 0.76, 0]);
  for (const z of [-1, 1]) {
    s.box(COAT, 0.2, 0.2, 0.42, [0, 1.13, z * 0.46]);
    s.lump(HAY, [0.16, 0.24, 0.2], [0, 1.1, z * 0.75], z);
    s.box(0x6f6a55, 0.2, 0.5, 0.18, [0, 0.3, z * 0.12]);
    s.tuft(HAY, 0.16, [0, 0.16, z * 0.13], 4, z + 2);
  }
  for (const y of [0.88, 1.08]) s.box(0x6a4a2e, 0.33, 0.05, 0.54, [0, y, 0]);
  s.box(0x6a4a2e, 0.335, 0.5, 0.05, [0, 0.8, 0]);
  s.lump(0xe8cfa0, [0.34, 0.32, 0.34], [0, 1.46, 0], 0, true);
  for (const z of [-0.07, 0.07]) s.box(0x33271e, 0.05, 0.06, 0.05, [0.16, 1.53, z]);
  s.drum(HAY_DARK, 0.29, 0.04, [-0.05, 1.77, 0], 10);
  s.drum(HAY, 0.18, 0.24, [-0.05, 1.8, 0], 8, 0.11);
  s.drum(COAT, 0.185, 0.06, [-0.05, 1.81, 0], 8);
  s.lump(0x1f2126, [0.26, 0.13, 0.14], [0.02, 1.26, 0.6], 1.3, true);
  s.lump(0x1f2126, [0.12, 0.1, 0.11], [0.07, 1.4, 0.7], 0, true);
  s.limb(0xe8a020, [0.08, 1.44, 0.74], [0.12, 1.43, 0.84], 0.025, 0.005, 4);
  s.tuft(GRASS, 0.3, [0.2, 0, 0.1], 5, 3);
}

export const FARMLAND_DECOR: readonly DecorDesign[] = [
  {
    id: 'wildflowers',
    family: 'wildflowers',
    name: 'Wildflower meadow',
    layer: 'ground',
    halfSize: [5.8, 4.6],
    near: ['open', 'forest', 'road'],
    weight: 0.8,
    isGrouped: true,
    draw(s) {
      s.patch(0x4a6a24, [6.2, 4.8], [0, 0], 0.85, 0.5, 5, 0.4);
      s.patch(0x7d9438, [3.2, 2.1], [1.4, 0.8], 0.7, 0.3, 6, 0.4);
      s.patch(0x7d9438, [1.9, 1.3], [-2.8, -1.3], 0.6, 0.3, 7, 0.4);
      const colors = [RED, WHITE, 0x6f8af0, YELLOW_FLOWER];
      // Each drift is one colour, thick in the middle and thin at the edge
      spread(26, 4.3, 2).forEach(([cx, cz, k], d) => {
        s.patch(colors[d % 4], [0.7 + k * 0.6, 0.48 + k * 0.42], [cx * 1.05, cz * 0.78], d % 4 === 1 ? 0.2 : 0.34, 0.2, d + 70, 0.5);
        spread(22, 0.55 + k * 0.6, d + 3).forEach(([x, z, m], i) => {
          s.fleck(colors[(i % 6 ? d : d + 1) % 4], (0.9 + m * 0.7) * FT, [cx + x * 1.25, 1.1 * FT, (cz + z) * 0.75]);
        });
      });
      spread(64, 4.8, 6).forEach(([x, z], i) => s.tuft(GRASS, 2.4 * FT, [x, 0, z * 0.75], 4, i));
    },
  },
  {
    id: 'wildflowers-b',
    family: 'wildflowers',
    name: 'Buttercup swale',
    layer: 'ground',
    halfSize: [6.2, 3.3],
    near: ['open', 'forest', 'road'],
    weight: 0.75,
    isGrouped: true,
    draw(s) {
      // Elongated curving meadow ribbon rich in buttercups and daisies
      s.patch(0x527528, [6.4, 3.4], [0, 0], 0.84, 0.48, 33, 0.42);
      s.patch(0x889e3c, [3.6, 1.5], [-1.3, 0.4], 0.68, 0.3, 35, 0.4);
      s.patch(0x7c9436, [2.4, 1.2], [2.4, -0.5], 0.65, 0.3, 37, 0.4);
      const colors = [YELLOW_FLOWER, WHITE, YELLOW_FLOWER, 0x828ee8];
      spread(24, 4.6, 14).forEach(([cx, cz, k], d) => {
        const px = cx * 1.05;
        const pz = cz * 0.52 + Math.sin(cx * 0.7) * 0.35;
        s.patch(colors[d % 4], [0.75 + k * 0.55, 0.42 + k * 0.35], [px, pz], d % 4 === 1 ? 0.22 : 0.34, 0.2, d + 110, 0.5);
        spread(20, 0.5 + k * 0.55, d + 17).forEach(([x, z, m], i) => {
          s.fleck(colors[(i % 5 ? d : d + 1) % 4], (0.85 + m * 0.65) * FT, [px + x * 1.15, 1.1 * FT, pz + z * 0.65]);
        });
      });
      spread(58, 5.1, 18).forEach(([x, z], i) => s.tuft(GRASS, 2.5 * FT, [x, 0, z * 0.52], 4, i + 90));
    },
  },
  {
    id: 'wildflowers-c',
    family: 'wildflowers',
    name: 'Poppy glade',
    layer: 'ground',
    halfSize: [5.2, 4.7],
    near: ['open', 'forest', 'road'],
    weight: 0.65,
    isGrouped: true,
    draw(s) {
      // Twin-lobed clover-shaped glade accented with crimson poppies and cornflowers
      s.patch(0x3f6420, [3.8, 3.5], [-1.3, 0.7], 0.85, 0.5, 43, 0.4);
      s.patch(0x4b7026, [3.4, 3.1], [1.6, -0.9], 0.85, 0.5, 47, 0.4);
      s.patch(0x728e34, [2.1, 1.7], [0.2, 0.2], 0.65, 0.3, 49, 0.4);
      const colors = [RED, 0x5478e8, RED, WHITE, 0x6f8af0];
      spread(22, 3.8, 25).forEach(([cx, cz, k], d) => {
        const px = cx * 0.98 + (d % 2 ? 0.4 : -0.4);
        const pz = cz * 0.92 + (d % 2 ? -0.3 : 0.3);
        s.patch(colors[d % 5], [0.68 + k * 0.55, 0.54 + k * 0.45], [px, pz], colors[d % 5] === WHITE ? 0.2 : 0.35, 0.22, d + 150, 0.48);
        spread(20, 0.5 + k * 0.55, d + 31).forEach(([x, z, m], i) => {
          s.fleck(colors[(i % 6 ? d : d + 1) % 5], (0.9 + m * 0.7) * FT, [px + x, 1.1 * FT, pz + z * 0.9]);
        });
      });
      spread(68, 4.2, 29).forEach(([x, z], i) => s.tuft(GRASS, 2.5 * FT, [x, 0, z * 0.88], 4, i + 170));
    },
  },
  {
    id: 'long-grass',
    name: 'Long grass',
    layer: 'ground',
    halfSize: [2.6, 2],
    near: ['open', 'forest', 'field', 'road'],
    weight: 2.4,
    favours: ['field', 'water'],
    draw(s) {
      s.patch(0x6a8a2c, [3, 2.2], [0, 0], 0.6, 0.3, 12, 0.45);
      s.patch(0x8f9a40, [1.6, 1.1], [-0.4, 0.2], 0.4, 0.2, 13, 0.4);
      spread(95, 2.2, 7).forEach(([x, z, k], i) => s.tuft(i % 3 ? GRASS : DRY_GRASS, (3.2 + k * 1.8) * FT, [x, 0, z * 0.75], 6, i + 3));
    },
  },
  {
    id: 'mud-puddle',
    name: 'Mud and puddles',
    layer: 'ground',
    halfSize: [1.9, 1.4],
    beside: ['farmland-gambrel-barn', 'farmland-stable', 'farmland-dairy', 'farmland-machine-shed'],
    near: ['road'],
    weight: 1,
    draw(s) {
      s.patch(DIRT, [2, 1.4], [0, 0], 0.85, 0.5, 14, 0.45);
      s.patch(0x5f4a30, [1.2, 0.8], [0.1, 0], 0.85, 0.5, 15, 0.4);
      for (const o of [-0.14, 0.14]) s.track(0x4d3b26, winding(3.6, 0.25, o + 0.15, 12), 0.1, 0.9);
      s.patch(0x587f92, [0.55, 0.26], [0.2, -0.25], 0.95, 0.86, 16, 0.35);
      s.patch(0x587f92, [0.32, 0.2], [-0.65, 0.35], 0.95, 0.84, 17, 0.35);
      s.patch(0x587f92, [0.24, 0.13], [0.85, 0.4], 0.95, 0.82, 18, 0.35);
      spread(22, 1.8, 9).forEach(([x, z], i) => Math.hypot(x, z) > 0.9 && s.tuft(GRASS, 2.5 * FT, [x, 0, z * 0.75], 5, i));
    },
  },
  {
    id: 'tractor-ruts',
    name: 'Tractor ruts',
    layer: 'ground',
    halfSize: [4.6, 1.3],
    spots: ['fieldRoad'],
    near: [],
    weight: 1.1,
    most: 24,
    draw(s) {
      s.track(0xa3a351, winding(10, 0.8, 0, 22), 0.75, 0.5);
      for (const o of [-0.155, 0.155]) {
        s.track(DIRT, winding(10, 0.8, o, 22), 0.15, 1);
        s.track(DIRT, winding(9, 0.5, o + 0.55, 22), 0.13, 0.55);
      }
    },
  },
  {
    id: 'round-bales',
    name: 'Round bales',
    layer: 'low',
    halfSize: [2.5, 1.7],
    near: ['grain'],
    weight: 1.2,
    turn: 'field',
    draw(s) {
      s.patch(0x8f9a40, [3, 2.2], [0, 0], 0.6, 0.35, 21, 0.4);
      for (const z of [-0.9, -0.3, 0.3, 0.9]) s.track(0xb5aa52, [[-2.4, z], [-1.2, z], [1.2, z], [2.4, z]], 0.4, 0.4);
      for (let i = 0; i < 12; i++) {
        const [x, z] = [-1.75 + (i % 4) * 1.1 + random(i + 3) * 0.55, -0.9 + Math.floor(i / 4) * 0.85 + (random(i + 30) - 0.5) * 0.22];
        s.copy(0.225, [x, z], 0, () => roundBale(s, 0, 0, random(i + 60) * 1.4 - 0.2));
      }
    },
  },
  {
    id: 'bale-stack',
    name: 'Bale stack',
    layer: 'low',
    halfSize: [1.4, 0.9],
    spots: ['building', 'fieldCorner'],
    beside: ['farmland-gambrel-barn', 'farmland-stable', 'farmland-dairy', 'farmland-machine-shed'],
    near: [],
    weight: 0.6,
    draw(s) {
      s.patch(0xb0a24c, [1.6, 1.1], [0, 0], 0.65, 0.45, 23, 0.4);
      const [l, w] = [8 * FT, 4 * FT];
      for (let row = 0; row < 3; row++) for (let i = 0; i < 6 - (row === 2 ? 2 : row); i++) for (const z of [-0.5, 0.5]) {
        const x = (i - 2.5) * l;
        s.box((i + row) % 2 ? HAY : 0xd8b04c, l * 0.96, w * 0.95, w * 0.95, [x, row * w, z * w]);
        for (const k of [-0.25, 0.25]) s.box(HAY_DARK, 0.012, w * 0.97, w * 0.98, [x + k * l, row * w, z * w]);
      }
      s.box(0x77803f, l * 2.1, 0.02, w * 2.15, [-2 * l, 3 * w, 0]);
      for (const z of [-1, 1]) s.box(0x77803f, l * 2.1, w * 1.1, 0.02, [-2 * l, 1.9 * w, z * w * 1.07]);
      s.box(0x77803f, 0.02, w * 1.1, w * 2.15, [-3.05 * l, 1.9 * w, 0]);
      s.box(HAY, l, w, w, [1.7 * l, 0, 2.4 * w], [0, 0.6, 0]);
    },
  },
  {
    id: 'split-fence',
    name: 'Split-rail fence',
    layer: 'low',
    halfSize: [2.5, 0.4],
    spots: ['track', 'field'],
    near: [],
    weight: 1.4,
    turn: 'road',
    draw(s) {
      const n = 12;
      const at = (i: number): [number, number] => [(i - n / 2) * 9 * FT, i % 2 ? 0.09 : -0.09];
      for (let i = 0; i < n; i++) {
        const [[x0, z0], [x1, z1]] = [at(i), at(i + 1)];
        const [dx, dz] = [(x1 - x0) * 0.08, (z1 - z0) * 0.08];
        for (let r = 0; r < (i === 7 ? 1 : 4); r++) {
          const y = (0.6 + r * 1.2 + (i % 2) * 0.35) * FT;
          s.limb(r % 2 ? WOOD : 0x94795a, [x0 - dx, y, z0 - dz], [x1 + dx, y, z1 + dz], 0.018, 0.016, 5);
        }
        for (const k of [0.25, 0.7]) s.tuft(GRASS, 2.4 * FT, [x0 + (x1 - x0) * k, 0, z0 + (z1 - z0) * k + 0.05], 5, i + k * 10);
      }
      s.limb(WOOD, [0.5, 0.15, 0.05], [0.8, 0.02, 0.28], 0.018, 0.016, 5);
    },
  },
  {
    id: 'sprinkler',
    name: 'Wheel-line sprinkler',
    layer: 'low',
    halfSize: [3.2, 0.7],
    near: ['field', 'open'],
    weight: 0.8,
    most: 10,
    turn: 'field',
    draw(s) {
      s.patch(0x3f6a22, [3.3, 0.9], [0, 0.25], 0.8, 0.5, 25, 0.3);
      const [r, reach] = [3 * FT, 3];
      s.pipe(STEEL, 0.02, reach * 2, [0, r, 0], 'x', 5);
      for (let k = 0; k <= 6; k++) {
        const x = (k - 3) * 0.96;
        for (let i = 0; i < 10; i++) {
          const [a, b] = [(i / 10) * 6.283, ((i + 1) / 10) * 6.283];
          s.limb(STEEL, [x, r + Math.sin(a) * r, Math.cos(a) * r], [x, r + Math.sin(b) * r, Math.cos(b) * r], 0.013, 0.013, 4);
          if (i % 2) s.limb(0x8f989f, [x, r, 0], [x, r + Math.sin(a) * r, Math.cos(a) * r], 0.008, 0.008, 3);
        }
        if (k < 6) s.limb(STEEL, [x + 0.48, r, 0], [x + 0.48, r + 0.07, 0], 0.012, 0.012, 4);
      }
      // The motor that moves the line
      s.box(YELLOW_FLOWER, 0.24, 0.12, 0.2, [0.48, 0.09, 0]);
      for (const x of [0.4, 0.56]) for (const z of [-0.13, 0.13]) s.pipe(0x26282c, 0.06, 0.04, [x, 0.06, z], 'x', 8);
    },
  },
  {
    id: 'pumpkins',
    name: 'Pumpkin field',
    layer: 'low',
    halfSize: [2.2, 1.5],
    spots: ['building'],
    beside: ['farmland-clapboard-farmhouse', 'farmland-ranch-house', 'farmland-foursquare', 'farmland-saltbox', 'farmland-victorian', 'farmland-farm-stand'],
    share: 0.6,
    near: [],
    weight: 0.9,
    draw(s) {
      s.patch(0x6b4c2e, [2.3, 1.7], [0, 0], 0.9, 0.75, 27, 0.2);
      for (let row = 0; row < 6; row++) {
        const z = (row - 2.5) * 0.42;
        const half = 1.7 - Math.abs(row - 2.5) * 0.18;
        s.track(0x5b9440, winding(half * 2.1, 0.03, z, 12), 0.2, 0.9);
        for (let x = -half; x < half; x += 0.36) {
          const k = random(Math.round(x * 100) + row * 17 + 500);
          if (k > 0.25) pumpkin(s, x + k * 0.1, z + (k - 0.6) * 0.16, (1.8 + k * 1.3) * FT);
        }
      }
    },
  },
  {
    id: 'beehives',
    name: 'Beehives',
    layer: 'low',
    halfSize: [1, 0.5],
    near: ['forest'],
    weight: 0.5,
    draw(s) {
      s.patch(0x5d8a35, [1.1, 0.7], [0, 0], 0.7, 0.4, 29, 0.4);
      const colors = [WHITE, 0x9fcbd6, 0xf0cf6a, 0xe9a08c, 0xb9d6a0];
      for (let i = 0; i < 14; i++) {
        const [x, z] = [((i % 7) - 3) * 0.24 + (i > 6 ? 0.1 : 0), i > 6 ? 0.24 : -0.2];
        const tall = 2.6 + (i % 3) * 0.9;
        s.box(DARK_WOOD, 0.115, 0.03, 0.11, [x, 0, z]);
        s.box(colors[i % 5], 0.11, 0.07, 0.1, [x, 0.03, z]);
        s.box(colors[(i * 3 + 1) % 5], 0.106, tall * FT - 0.07, 0.096, [x, 0.1, z]);
        s.box(0xb9c0c4, 0.13, 0.02, 0.12, [x, 0.03 + tall * FT, z]);
      }
    },
  },
  {
    id: 'scarecrow',
    name: 'Scarecrow',
    layer: 'tall',
    halfSize: [0.4, 0.4],
    near: ['field'],
    weight: 0.7,
    turn: 'fixed',
    draw(s) {
      s.copy(0.225, [0, 0], 0, () => scarecrow(s));
    },
  },
  {
    id: 'swing-oak',
    name: 'Lone oak with swing',
    layer: 'scene',
    isTree: true,
    halfSize: [2, 2],
    near: ['open', 'house'],
    weight: 0.5,
    most: 7,
    draw(s) {
      s.patch(0x6d8a34, [3, 2.5], [0, 0], 0.65, 0.5, 31);
      s.patch(DIRT, [0.3, 0.22], [1.2, 1], 0.8, 0.4, 32);
      s.limb(0x7c5838, [0, -0.05, 0], [0.05, 1.6, 0], 0.15, 0.1, 8);
      s.limb(0x7c5838, [0, 1.3, 0], [1.25, 1.95, 1.05], 0.06, 0.035, 5);
      s.limb(0x7c5838, [0, 1.3, 0], [-0.9, 2.2, -0.5], 0.06, 0.035, 5);
      for (const [x, y, z, r, c] of [[-0.9, 1.75, 0.5, 1.7, 0x4c7a30], [0.9, 1.8, -0.7, 1.8, 0x55842f], [-0.5, 1.8, -0.9, 1.7, 0x4c7a30], [0.9, 1.95, 0.75, 1.5, 0x5d9034], [0, 2.4, 0, 2.2, 0x6fa23c], [-0.6, 2.6, 0.3, 1.3, 0x7fb044], [0.55, 2.65, -0.3, 1.4, 0x7fb044]] as const) s.lump(c, [r, r * 0.66, r], [x, y - 0.2, z], x + z);
      for (const k of [-0.03, 0.03]) s.limb(0xd8c79a, [1.2 + k, 1.9, 1 - k], [1.2 + k, 0.25, 1 - k], 0.008, 0.008, 3);
      for (let i = 0; i < 10; i++) {
        const [a, b] = [(i / 10) * 6.283, ((i + 1) / 10) * 6.283];
        const p = (t: number): [number, number, number] => [1.2 + Math.cos(t) * 0.045, 0.2 + Math.sin(t) * 0.06, 1 - Math.cos(t) * 0.045];
        s.limb(0x26282c, p(a), p(b), 0.02, 0.02, 4);
      }
    },
  },
];

