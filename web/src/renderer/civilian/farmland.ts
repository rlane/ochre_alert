import type { BuildingDesign } from './design';
import { GLASS, type Body, type Kit, type Vec3 } from './kit';

const CONCRETE = 0xb3ada0;
const GRAVEL = 0xa8987c;
const ASPHALT = 0x6d7278;
const WHITE = 0xfffbf0;
const RED = 0xe0553f;
const DARK_RED = 0xa83a2a;
const BRICK = 0xc96f52;
const TIN = 0xc6cdd2;
const DARK_TIN = 0x8f989f;
const SHINGLE = 0x7d7f8a;
const BROWN_SHINGLE = 0x8f7060;
const WOOD = 0xb98a5c;
const DOOR = 0x6b4430;
const SHADE = 0x4a3a34;
const YELLOW = 0xf7c93e;
const HAY = 0xf0cd68;
const LEAF = 0x5f9c46;
const FRAMED = { frame: WHITE } as const;

function apron(k: Kit, w: number, d: number, color = GRAVEL): void {
  k.box(color, w - 0.2, 0.12, d - 0.2);
}

/** Lines of clapboard or corrugation around a body. */
function boards(k: Kit, body: Body, color: number, from: number, to: number, step = 0.26): void {
  for (let y = from; y < to; y += step) k.band(body, color, y, 0.035, 0.012);
}

function porch(k: Kit, w: number, depth: number, y: number, posts: number, roof: number): void {
  k.box(WOOD, w, 0.1, depth, [0, 0, depth * 0.5]);
  for (let i = 0; i < posts; i++) k.box(WHITE, 0.08, y, 0.08, [(i / (posts - 1) - 0.5) * (w - 0.12), 0, depth - 0.06]);
  k.awning(roof, w + 0.16, depth + 0.1, 0, y + 0.18, 0.2);
}

function silo(k: Kit, x: number, z: number, r: number, h: number, color = TIN, cap = DARK_TIN): void {
  k.drum(color, r, h, [x, 0.12, z], 12);
  for (let y = 0.6; y < h; y += 0.55) k.drum(DARK_TIN, r + 0.03, 0.06, [x, y, z], 12);
  k.dome(cap, r + 0.03, r * 0.75, [x, 0.12 + h, z], 12);
}

/** Corrugated grain bin with a conical lid. */
function bin(k: Kit, x: number, z: number, r: number, h: number): void {
  k.drum(TIN, r, h, [x, 0.12, z], 12);
  for (let y = 0.45; y < h; y += 0.36) k.drum(0xa3acb2, r + 0.025, 0.05, [x, y, z], 12);
  k.drum(DARK_TIN, r + 0.06, r * 0.5, [x, 0.12 + h, z], 12, 0.12);
  k.drum(YELLOW, 0.14, 0.12, [x, 0.12 + h + r * 0.5, z], 8);
}

function barnDoor(k: Kit, w: number, h: number, x: number): void {
  k.pane(w, h, x, h * 0.5 + 0.03, { color: DARK_RED, frame: WHITE });
  const a = Math.atan2(h, w * 0.5);
  for (const s of [-1, 1]) {
    k.box(WHITE, 0.07, h, 0.04, [x, 0.03, 0.05]);
    k.box(WHITE, 0.06, Math.hypot(h, w * 0.5) * 0.94, 0.04, [x + s * w * 0.25, 0.05, 0.05], [0, 0, s * (Math.PI / 2 - a)]);
  }
}

function cupola(k: Kit, at: Vec3, roof: number): void {
  const [x, y, z] = at;
  k.box(WHITE, 0.42, 0.42, 0.42, at);
  k.on({ w: 0.42, h: 0.42, d: 0.42, x, y, z }, 'all', () => k.pane(0.22, 0.2, 0, 0.26, { color: SHADE }));
  k.taper(roof, [0.6, 0.6], [0.02, 0.02], 0.34, [x, y + 0.42, z]);
}

/** Pickup truck pointing along x. */
function pickup(k: Kit, color: number, at: Vec3, turns = 0): void {
  k.within(at, turns, () => {
    k.box(0x2a2e34, 1.3, 0.15, 0.6, [0, 0.03, 0]);
    k.box(color, 1.4, 0.2, 0.6, [0, 0.16, 0]);
    k.box(SHADE, 0.56, 0.02, 0.46, [-0.38, 0.36, 0]);
    k.taper(GLASS, [0.5, 0.56], [0.36, 0.48], 0.2, [0.18, 0.36, 0]);
    k.box(color, 0.36, 0.03, 0.48, [0.18, 0.56, 0]);
  });
}

function tractor(k: Kit, color: number, at: Vec3, turns = 0): void {
  k.within(at, turns, () => {
    k.box(color, 0.9, 0.28, 0.36, [0.1, 0.24, 0]);
    k.box(GLASS, 0.36, 0.34, 0.4, [-0.24, 0.48, 0]);
    k.box(color, 0.44, 0.05, 0.48, [-0.24, 0.82, 0]);
    for (const s of [-1, 1]) {
      k.pipe(0x2a2e34, 0.3, 0.16, [-0.3, 0.3, s * 0.32], 'z', 10);
      k.pipe(0x2a2e34, 0.16, 0.12, [0.42, 0.16, s * 0.26], 'z', 8);
      k.pipe(YELLOW, 0.14, 0.18, [-0.3, 0.3, s * 0.32], 'z', 8);
    }
    k.box(0x2a2e34, 0.05, 0.3, 0.05, [0.3, 0.5, 0]);
  });
}

function bales(k: Kit, at: Vec3, n: number, axis: 'x' | 'z' = 'x'): void {
  const [x, y, z] = at;
  for (let i = 0; i < n; i++) {
    const o = i * 0.46;
    k.pipe(HAY, 0.22, 0.42, axis === 'x' ? [x + o, y + 0.22, z] : [x, y + 0.22, z + o], axis === 'x' ? 'z' : 'x', 9);
  }
}

const SMALL: BuildingDesign[] = [
  {
    id: 'farmland-clapboard-farmhouse',
    name: 'Clapboard farmhouse',
    size: 'small',
    footprint: [3, 3],
    note: 'Two white storeys, a steep front gable and a full-width porch',
    draw(k) {
      apron(k, 3, 3, LEAF);
      const body = k.box(WHITE, 1.8, 1.7, 2, [-0.3, 0.12, 0]);
      boards(k, body, 0xd9d4c4, 0.2, 1.7);
      k.gable(1.8, 2, 0.95, [-0.3, 1.82, 0], { wall: WHITE, roof: SHINGLE, eave: 0.18, over: 0.14 });
      k.on(body, '+x', () => {
        porch(k, 2.2, 0.62, 0.84, 4, SHINGLE);
        k.door(0.34, 0.66, 0, 0x3f7f8f, WHITE);
        for (const x of [-0.62, 0.62]) for (const y of [0.52, 1.34]) k.pane(0.3, 0.42, x, y, { frame: 0x3f7f8f });
        k.pane(0.3, 0.42, 0, 1.34, { frame: 0x3f7f8f });
        k.pane(0.28, 0.3, 0, 2, { frame: 0x3f7f8f });
      });
      k.on(body, 'z', (w) => k.windows(w, 2, 2, 0.3, 0.42, { y: 0.52, dy: 0.82, frame: 0x3f7f8f }));
      k.on(body, '-x', (w) => k.windows(w, 3, 2, 0.3, 0.42, { y: 0.52, dy: 0.82, frame: 0x3f7f8f }));
      k.chimney(BRICK, 0.8, [-0.8, 2.3, 0.4]);
    },
  },
  {
    id: 'farmland-ranch-house',
    name: 'Ranch house',
    size: 'small',
    footprint: [4, 3],
    note: 'Long low bungalow with a brick chimney breast and a pickup under the carport',
    draw(k) {
      apron(k, 4, 3, LEAF);
      const body = k.box(0xf0cf94, 2.5, 1, 1.9, [-0.55, 0.12, -0.15]);
      k.band(body, BRICK, 0, 0.36, 0.03);
      k.gable(3.6, 1.9, 0.6, [0, 1.12, -0.15], { wall: WHITE, roof: BROWN_SHINGLE, eave: 0.22, over: 0.05 });
      k.box(GRAVEL, 1, 0.04, 2.5, [1.3, 0.12, 0]);
      for (const z of [-0.95, 0.65]) k.box(WHITE, 0.09, 1, 0.09, [1.72, 0.12, z]);
      k.on(body, '+z', () => {
        k.pane(0.9, 0.42, -0.6, 0.62, FRAMED);
        k.door(0.36, 0.7, 0.2, RED, WHITE);
        k.pane(0.42, 0.4, 0.84, 0.62, FRAMED);
      });
      k.on(body, '-z', (w) => k.windows(w, 4, 1, 0.36, 0.36, { y: 0.64, ...FRAMED }));
      k.on(body, '-x', (w) => k.windows(w, 2, 1, 0.36, 0.36, { y: 0.64, ...FRAMED }));
      k.box(BRICK, 0.55, 1.95, 0.36, [-1.2, 0.12, -1.1]);
      pickup(k, 0x4f9fd0, [1.25, 0.16, 0.15], 3);
    },
  },
  {
    id: 'farmland-foursquare',
    name: 'Foursquare house',
    size: 'small',
    footprint: [3, 3],
    note: 'Square sage-green house under a hipped roof with a big front dormer',
    draw(k) {
      apron(k, 3, 3, LEAF);
      const body = k.box(0xa9c49a, 2.1, 1.65, 2.1, [-0.2, 0.12, 0]);
      k.band(body, WHITE, 0.84, 0.08);
      k.band(body, CONCRETE, 0, 0.16, 0.03);
      k.hip(BROWN_SHINGLE, 2.1, 2.1, 0.9, [-0.2, 1.8, 0], 0.22);
      const dormer = k.box(0xa9c49a, 0.7, 0.42, 0.76, [0.5, 1.94, 0]);
      k.hip(BROWN_SHINGLE, 0.7, 0.76, 0.28, [0.5, 2.36, 0], 0.09);
      k.on(dormer, '+x', () => k.windows(0.7, 2, 1, 0.24, 0.24, { y: 0.22, ...FRAMED }));
      k.on(body, '+x', () => {
        porch(k, 2.1, 0.5, 0.8, 3, BROWN_SHINGLE);
        k.door(0.36, 0.66, -0.5, DOOR, WHITE);
        k.pane(0.6, 0.42, 0.4, 0.5, FRAMED);
        k.windows(2, 2, 1, 0.42, 0.42, { y: 1.28, ...FRAMED });
      });
      for (const side of ['z', '-x'] as const) k.on(body, side, (w) => k.windows(w, 2, 2, 0.36, 0.42, { y: 0.5, dy: 0.78, ...FRAMED }));
      k.chimney(BRICK, 0.7, [-0.8, 2.1, -0.5]);
    },
  },
  {
    id: 'farmland-saltbox',
    name: 'Saltbox cottage',
    size: 'small',
    footprint: [3, 3],
    note: 'Sky-blue boards, a long lean-to roof at the back and a stone chimney in the middle',
    draw(k) {
      apron(k, 3, 3, LEAF);
      const body = k.box(0x86bfe0, 2.3, 1.45, 1.2, [0, 0.12, 0.45]);
      boards(k, body, 0x6fa6c8, 0.2, 1.4);
      k.extrude(0x86bfe0, [[-1.05, 0], [1.35, 0], [1.35, 0.7], [-0.45, 2.3], [-1.05, 1.45]], 2.3, [0, 0.12, 0]);
      k.shell(SHINGLE, [[-1.25, 1.18], [-0.45, 2.3], [1.42, 0.64]], 0.13, 2.6, [0, 0.12, 0]);
      k.on(body, '+z', () => {
        k.door(0.36, 0.7, 0, YELLOW, WHITE);
        for (const x of [-0.72, 0.72]) { k.pane(0.38, 0.4, x, 0.56, FRAMED); k.pane(0.34, 0.32, x, 1.14, FRAMED); }
        k.box(CONCRETE, 0.6, 0.08, 0.3, [0, 0, 0.15]);
      });
      k.on(body, 'x', () => { k.pane(0.34, 0.4, 0, 0.56, FRAMED); k.pane(0.3, 0.32, 0.05, 1.3, FRAMED); });
      k.chimney(CONCRETE, 0.9, [0, 2, 0.35], 0.44);
      for (const x of [-1, -0.7, 0.7, 1]) k.bush(x > 0 ? 0xe07a9a : LEAF, 0.16, [x, 0.12, 1.22]);
    },
  },
  {
    id: 'farmland-mobile-home',
    name: 'Mobile home',
    size: 'small',
    footprint: [4, 2],
    note: 'Turquoise-striped trailer on blocks with a sun awning, steps and a gas bottle',
    draw(k) {
      apron(k, 4, 2, 0x8fae5a);
      k.box(SHADE, 3, 0.2, 1, [-0.1, 0.12, -0.15]);
      const body = k.box(WHITE, 3.3, 0.95, 1.15, [-0.1, 0.32, -0.15]);
      k.band(body, 0x3fb0ac, 0.24, 0.2, 0.02);
      k.vault(3.3, 1.15, 0.2, [-0.1, 1.27, -0.15], WHITE, TIN, 'x', 4);
      k.on(body, '+z', () => {
        k.door(0.34, 0.76, 0.3, RED, WHITE);
        for (const x of [-1.2, -0.55, 1.1]) k.pane(0.42, 0.34, x, 0.64, FRAMED);
        k.awning(0x3fb0ac, 1.7, 0.55, -0.5, 0.96, 0.14);
        for (const x of [-1.3, 0.3]) k.box(WHITE, 0.05, 1.02, 0.05, [x, -0.2, 0.56]);
      });
      k.on(body, '-z', (w) => k.windows(w, 4, 1, 0.42, 0.34, { y: 0.64, ...FRAMED }));
      k.on(body, 'x', () => k.pane(0.6, 0.36, 0, 0.64, FRAMED));
      k.box(WOOD, 0.5, 0.18, 0.3, [0.2, 0.12, 0.6]);
      k.pipe(TIN, 0.17, 0.6, [1.35, 0.3, 0.72], 'x');
      k.dish([-1.3, 1.44, -0.2]);
      k.aircon([0.8, 1.42, -0.15], 0.42);
    },
  },
  {
    id: 'farmland-schoolhouse',
    name: 'One-room schoolhouse',
    size: 'small',
    landmark: true,
    footprint: [3, 3],
    note: 'Bright red boards, white trim, a bell tower and a flagpole',
    draw(k) {
      apron(k, 3, 3, LEAF);
      const body = k.box(RED, 2.1, 1.2, 1.7, [-0.25, 0.12, 0]);
      k.band(body, WHITE, 0, 0.12, 0.03);
      k.band(body, WHITE, 1.1, 0.1, 0.03);
      k.gable(2.1, 1.7, 0.85, [-0.25, 1.32, 0], { wall: RED, roof: SHINGLE, eave: 0.18, over: 0.12 });
      k.on(body, 'z', (w) => k.windows(w, 3, 1, 0.3, 0.6, { y: 0.62, ...FRAMED }));
      k.on(body, '+x', () => {
        k.door(0.5, 0.74, 0, WHITE, SHADE);
        for (const x of [-0.58, 0.58]) k.pane(0.26, 0.5, x, 0.6, FRAMED);
        k.box(CONCRETE, 0.8, 0.08, 0.34, [0, 0, 0.17]);
      });
      const tower = k.box(RED, 0.62, 0.8, 0.62, [0.4, 1.8, 0]);
      k.on(tower, 'all', () => k.pane(0.32, 0.34, 0, 0.5, { color: YELLOW, frame: WHITE, arched: true }));
      k.taper(SHINGLE, [0.84, 0.84], [0.02, 0.02], 0.62, [0.4, 2.6, 0]);
      k.box(TIN, 0.05, 2, 0.05, [1.15, 0.12, 1.05]);
      k.box(0x4f7fd0, 0.5, 0.3, 0.03, [0.9, 1.78, 1.05]);
    },
  },
  {
    id: 'farmland-farm-stand',
    name: 'Farm stand',
    size: 'small',
    landmark: true,
    footprint: [3, 3],
    note: 'Roadside produce stall under a pumpkin the size of a car',
    draw(k) {
      apron(k, 3, 3);
      const body = k.box(0x7fb45f, 2, 1.1, 1.2, [-0.1, 0.12, -0.5]);
      boards(k, body, 0x6a9c4e, 0.15, 1.1);
      k.box(WHITE, 2.3, 0.12, 1.5, [-0.1, 1.22, -0.5]);
      k.on(body, '+z', () => {
        k.pane(1.6, 0.5, 0, 0.72, { color: SHADE, frame: WHITE });
        for (let i = 0; i < 7; i++) k.within([(i - 3) * 0.33, 0, 0], 0, () => k.awning(i % 2 ? WHITE : RED, 0.33, 0.75, 0, 1.12, 0.26));
      });
      k.on(body, 'x', () => k.pane(0.46, 0.4, 0, 0.66, FRAMED));
      k.on(body, '-z', () => k.door(0.4, 0.76, 0, WHITE));
      for (const [i, c] of [0xf08a2c, RED, YELLOW, 0x7fb45f].entries()) {
        k.box(WOOD, 0.46, 0.26, 0.5, [-0.85 + i * 0.5, 0.12, 0.72], [0.18, 0, 0]);
        k.box(c, 0.38, 0.1, 0.42, [-0.85 + i * 0.5, 0.34, 0.74], [0.18, 0, 0]);
      }
      k.lathe(0xf58a28, [[0, 0], [0.45, 0.04], [0.72, 0.3], [0.72, 0.62], [0.45, 0.88], [0, 0.82]], [-0.1, 1.32, -0.5], 10);
      for (let i = 0; i < 5; i++) k.within([-0.1, 1.32, -0.5], 0, () => k.box(0xd9701c, 0.07, 0.4, 0.07, [Math.sin(i * 1.257) * 0.72, 0.26, Math.cos(i * 1.257) * 0.72]));
      k.box(LEAF, 0.13, 0.26, 0.13, [-0.1, 2.16, -0.5], [0, 0, 0.3]);
      bales(k, [1.05, 0.12, 0.2], 2, 'z');
    },
  },
  {
    id: 'farmland-wind-pump',
    name: 'Wind pump',
    size: 'small',
    landmark: true,
    footprint: [3, 3],
    note: 'Steel windmill over a tin pump house, with a round stock tank',
    draw(k) {
      apron(k, 3, 3);
      const body = k.box(TIN, 1.4, 1, 1.5, [-0.55, 0.12, -0.45]);
      boards(k, body, 0xa3acb2, 0.12, 1, 0.2);
      k.gable(1.4, 1.5, 0.42, [-0.55, 1.12, -0.45], { wall: TIN, roof: RED, eave: 0.14, over: 0.12 });
      k.on(body, 'x', () => k.door(0.5, 0.76, 0, 0x4f9fd0, WHITE));
      k.on(body, 'z', () => k.pane(0.44, 0.34, 0, 0.6, FRAMED));
      const [x, z] = [0.72, -0.5];
      for (const sx of [-1, 1]) for (const sz of [-1, 1]) k.box(DARK_TIN, 0.07, 2.55, 0.07, [x + sx * 0.2, 0.12, z + sz * 0.2], [-sz * 0.1, 0, sx * 0.1]);
      for (const [y, r] of [[0.8, 0.52], [1.5, 0.4], [2.1, 0.28]]) k.box(TIN, r, 0.05, r, [x, y, z]);
      k.within([x + 0.2, 2.66, z], 1, () => {
        for (let i = 0; i < 10; i++) {
          const a = (i / 10) * Math.PI * 2;
          k.box(i % 2 ? WHITE : RED, 0.22, 0.56, 0.03, [Math.sin(a) * 0.42, -0.28 + Math.cos(a) * 0.42, 0], [0, 0, -a]);
        }
        k.pipe(YELLOW, 0.1, 0.14, [0, 0, 0], 'z');
      });
      k.box(DARK_TIN, 0.6, 0.05, 0.05, [x - 0.15, 2.64, z]);
      k.box(RED, 0.34, 0.34, 0.03, [x - 0.5, 2.5, z]);
      k.drum(TIN, 0.6, 0.4, [0.5, 0.12, 0.75], 12);
      k.drum(0x62bfe0, 0.52, 0.03, [0.5, 0.52, 0.75], 12);
      k.pipe(DARK_TIN, 0.05, 1.1, [0.7, 0.62, 0.1], 'z', 6);
    },
  },
];

const LARGE: BuildingDesign[] = [
  {
    id: 'farmland-gambrel-barn',
    name: 'Gambrel dairy barn',
    size: 'large',
    footprint: [6, 4],
    note: 'Big red hip-roofed barn, two blue silos and round bales',
    draw(k) {
      apron(k, 6, 4);
      const body = k.box(RED, 3.8, 1.35, 2.9, [0.75, 0.12, -0.2]);
      k.band(body, CONCRETE, 0, 0.2, 0.03);
      k.gambrel(3.8, 2.9, 1.75, [0.75, 1.47, -0.2], { wall: RED, roof: DARK_TIN });
      k.on(body, 'x', () => {
        barnDoor(k, 1.3, 1.15, 0);
        k.pane(0.6, 0.55, 0, 2.1, { color: SHADE, frame: WHITE });
        for (const x of [-1.05, 1.05]) k.pane(0.34, 0.36, x, 0.75, FRAMED);
        k.box(WHITE, 0.08, 0.08, 0.4, [0, 2.8, 0.2]);
      });
      k.on(body, 'z', (w) => k.windows(w, 5, 1, 0.36, 0.36, { y: 0.78, ...FRAMED }));
      for (const x of [-0.2, 1.7]) cupola(k, [x, 3.18, -0.2], RED);
      silo(k, -1.95, -0.95, 0.62, 3.5, 0x5a93c8, WHITE);
      silo(k, -1.95, 0.55, 0.55, 2.7, TIN);
      bales(k, [-0.6, 0.12, 1.55], 4);
      tractor(k, LEAF, [2, 0.12, 1.55]);
    },
  },
  {
    id: 'farmland-victorian',
    name: 'Victorian farmhouse',
    size: 'large',
    footprint: [5, 4],
    note: 'Yellow Queen Anne with a round corner turret and a wraparound porch',
    draw(k) {
      apron(k, 5, 4, LEAF);
      const yellow = 0xffdf85;
      const body = k.box(yellow, 3, 2.1, 2.3, [-0.4, 0.12, -0.45]);
      boards(k, body, 0xe5c26a, 0.3, 2.1, 0.3);
      k.band(body, WHITE, 1.04, 0.09);
      k.gable(3, 2.3, 1.2, [-0.4, 2.22, -0.45], { wall: yellow, roof: 0x9a5a52, eave: 0.16, over: 0.14 });
      const cross = k.box(yellow, 1.3, 2.1, 2.7, [-0.9, 0.12, -0.35]);
      k.gable(2.7, 1.3, 1.05, [-0.9, 2.22, -0.35], { wall: 0xf0a08a, roof: 0x9a5a52, axis: 'z', eave: 0.12, over: 0.12 });
      k.on(cross, 'z', () => { k.windows(1.3, 2, 2, 0.32, 0.5, { y: 0.56, dy: 0.98, ...FRAMED }); k.pane(0.3, 0.34, 0, 2.45, { ...FRAMED, arched: true }); });
      k.on(body, 'x', (w) => k.windows(w, 3, 2, 0.32, 0.5, { y: 0.56, dy: 0.98, ...FRAMED }));
      k.on(body, '-z', (w) => k.windows(w, 4, 2, 0.32, 0.5, { y: 0.56, dy: 0.98, ...FRAMED }));
      k.drum(yellow, 0.68, 2.75, [1.15, 0.12, 0.75], 8);
      for (const y of [1.14, 2.75]) k.drum(WHITE, 0.74, 0.1, [1.15, y, 0.75], 8);
      for (let i = 0; i < 8; i++) {
        const a = ((i + 0.5) / 8) * Math.PI * 2;
        for (const y of [1.5, 2.2]) k.box(GLASS, 0.28, 0.42, 0.06, [1.15 + Math.sin(a) * 0.62, y, 0.75 + Math.cos(a) * 0.62], [0, a, 0]);
      }
      k.drum(0x9a5a52, 0.9, 1.25, [1.15, 2.85, 0.75], 8, 0.02);
      k.box(YELLOW, 0.05, 0.36, 0.05, [1.15, 4.05, 0.75]);
      k.box(WOOD, 4, 0.12, 0.75, [0, 0.12, 1.35]);
      k.box(0x9a5a52, 4.1, 0.1, 0.85, [0, 1.02, 1.35]);
      k.box(0x9a5a52, 0.7, 0.1, 2.4, [1.75, 1.02, 0.3]);
      for (let i = 0; i < 6; i++) k.box(WHITE, 0.08, 0.86, 0.08, [-1.9 + i * 0.78, 0.18, 1.66]);
      for (const z of [-0.8, 0.2, 1]) k.box(WHITE, 0.08, 0.86, 0.08, [2.02, 0.18, z]);
      k.box(WHITE, 3, 0.26, 0.05, [-0.4, 0.24, 1.7]);
      k.on(body, '+z', () => k.door(0.42, 0.74, 0.6, RED, WHITE));
      for (const x of [-1.6, 0.4]) k.chimney(BRICK, 0.9, [x, 2.9, -0.75], 0.32);
    },
  },
  {
    id: 'farmland-machine-shed',
    name: 'Arched machine shed',
    size: 'large',
    footprint: [5, 4],
    note: 'Corrugated half-round shed with the doors open on a combine harvester',
    draw(k) {
      apron(k, 5, 4);
      k.vault(3.3, 3.3, 2.1, [-0.65, 0.12, 0], 0xd5dade, TIN, 'x', 10);
      for (let i = 0; i < 6; i++) k.shell(0xa3acb2, arch(3.42, 2.17), 0.05, 0.08, [-2.1 + i * 0.58, 0.12, 0]);
      k.within([-0.65, 0.12, 0], 1, () => k.within([0, 0, 1.65], 0, () => {
        k.pane(2.1, 1.45, 0, 0.74, { color: SHADE, frame: YELLOW });
        for (const s of [-1, 1]) k.box(0x5a93c8, 0.6, 1.45, 0.07, [s * 1.4, 0, 0.1]);
        k.pane(0.7, 0.26, 0, 1.76, { frame: WHITE });
      }));
      k.within([-2.3, 0.12, 0], 3, () => { k.pane(1, 1, 0, 0.52, { color: 0x5a93c8, frame: WHITE }); });
      // Combine harvester
      k.box(LEAF, 1.3, 0.62, 0.9, [1, 0.4, 0]);
      k.box(GLASS, 0.36, 0.42, 0.7, [1.45, 0.9, 0]);
      k.box(LEAF, 0.44, 0.06, 0.78, [1.45, 1.32, 0]);
      k.pipe(YELLOW, 0.17, 1.6, [2.05, 0.3, 0], 'z', 6);
      for (const s of [-1, 1]) { k.pipe(0x2a2e34, 0.34, 0.2, [1.3, 0.44, s * 0.52], 'z', 10); k.pipe(YELLOW, 0.17, 0.24, [1.3, 0.44, s * 0.52], 'z', 8); }
      for (const [x, z] of [[-1.9, 1.75], [-1.5, 1.75], [-1.1, 1.75]]) k.drum(x === -1.5 ? RED : 0x5a93c8, 0.15, 0.42, [x, 0.12, z], 8);
    },
  },
  {
    id: 'farmland-stable',
    name: 'Horse stable',
    size: 'large',
    footprint: [7, 3],
    note: 'Long white stable with green half-doors, cupolas and a paddock fence',
    draw(k) {
      apron(k, 7, 3, LEAF);
      const green = 0x4a9468;
      const body = k.box(WHITE, 6.1, 1.15, 1.7, [0, 0.12, -0.35]);
      k.band(body, CONCRETE, 0, 0.18, 0.03);
      k.gable(6.1, 1.7, 0.95, [0, 1.27, -0.35], { wall: WHITE, roof: green, eave: 0.3, over: 0.16 });
      const mid = k.box(WHITE, 1.5, 1.5, 2.2, [0, 0.12, -0.25]);
      k.gable(2.2, 1.5, 0.85, [0, 1.62, -0.25], { wall: WHITE, roof: green, axis: 'z', eave: 0.16, over: 0.14 });
      k.on(mid, 'z', () => { k.door(0.86, 1.1, 0, green, WHITE); k.pane(0.4, 0.34, 0, 1.75, { color: SHADE, frame: green }); });
      k.on(body, 'z', () => {
        for (const x of [-2.6, -1.9, -1.2, 1.2, 1.9, 2.6]) {
          k.pane(0.42, 0.42, x, 0.32, { color: green, frame: SHADE });
          k.pane(0.42, 0.34, x, 0.74, { color: SHADE, frame: green });
        }
      });
      k.on(body, 'x', () => { k.door(0.7, 0.9, 0, green, WHITE); k.pane(0.34, 0.3, 0, 1.4, { color: SHADE, frame: green }); });
      for (const x of [-1.8, 1.8]) cupola(k, [x, 2.16, -0.35], green);
      for (const y of [0.36, 0.58]) k.box(WHITE, 5, 0.06, 0.05, [-0.6, y, 1.3]);
      for (let i = 0; i < 6; i++) k.box(WHITE, 0.08, 0.6, 0.08, [-3.05 + i * 0.98, 0.12, 1.3]);
      k.box(WOOD, 0.8, 0.26, 0.3, [-1.9, 0.12, 0.98]);
      bales(k, [2.4, 0.12, 1.1], 2);
    },
  },
  {
    id: 'farmland-storefronts',
    name: 'Main Street stores',
    size: 'large',
    footprint: [5, 4],
    note: 'Brick hardware store and a tall painted false front with striped awnings',
    draw(k) {
      apron(k, 5, 4, CONCRETE);
      const brick = k.box(BRICK, 2.3, 2.1, 3, [-1.15, 0.12, -0.25]);
      k.parapet(brick, 0xb5604a, 0x8a8f94, 0.24, 0.16);
      k.band(brick, WHITE, 1.02, 0.12, 0.06);
      const store = k.box(0x6fc0b4, 2.1, 1.5, 3, [1.1, 0.12, -0.25]);
      k.gable(3, 2.1, 0.55, [1.1, 1.62, -0.25], { wall: 0x6fc0b4, roof: SHINGLE, axis: 'z', eave: 0.08, over: 0 });
      k.box(0x6fc0b4, 2.24, 2.3, 0.14, [1.1, 0.12, 1.3]);
      k.box(0x6fc0b4, 1.2, 0.36, 0.14, [1.1, 2.42, 1.3]);
      k.box(WHITE, 2.4, 0.1, 0.26, [1.1, 2.38, 1.3]);
      k.box(WHITE, 1.36, 0.1, 0.26, [1.1, 2.76, 1.3]);
      k.on(brick, '+z', () => {
        for (const x of [-0.7, 0.7]) k.pane(0.7, 0.6, x, 0.46, FRAMED);
        k.door(0.42, 0.74, 0, LEAF, WHITE);
        k.windows(2.3, 3, 1, 0.34, 0.5, { y: 1.52, ...FRAMED, arched: true });
        k.box(YELLOW, 1.7, 0.2, 0.08, [0, 1.06, 0.06]);
      });
      k.within([1.1, 0.12, 1.37], 0, () => {
        for (const x of [-0.62, 0.62]) k.pane(0.66, 0.6, x, 0.46, FRAMED);
        k.door(0.4, 0.74, 0, RED, WHITE);
        k.pane(1.7, 0.42, 0, 1.6, { color: WHITE, frame: RED });
        k.pane(1.2, 0.12, 0, 1.6, { color: RED });
        for (let i = 0; i < 7; i++) k.awning(i % 2 ? WHITE : RED, 0.3, 0.48, (i - 3) * 0.3, 1.14, 0.2);
      });
      k.within([-1.15, 0.12, 1.25], 0, () => { for (let i = 0; i < 7; i++) k.awning(i % 2 ? WHITE : LEAF, 0.3, 0.5, (i - 3) * 0.3, 0.98, 0.18); });
      k.on(brick, '-x', (w) => k.windows(w, 4, 2, 0.34, 0.46, { y: 0.5, dy: 1.02, ...FRAMED }));
      k.on(store, '+x', (w) => k.windows(w, 3, 1, 0.36, 0.46, { y: 0.76, ...FRAMED }));
      for (const b of [brick, store]) k.on(b, '-z', () => { k.door(0.5, 0.8, 0.4, DOOR, WHITE); k.pane(0.4, 0.4, -0.5, 0.7, FRAMED); });
      k.aircon([-1.5, 2.3, -0.8], 0.6);
      k.waterTank(WOOD, [-0.7, 2.3, -0.9], 0.34);
      pickup(k, 0xf08a2c, [1.5, 0.12, 1.64]);
    },
  },
  {
    id: 'farmland-gas-station',
    name: 'Gas station',
    size: 'large',
    landmark: true,
    footprint: [6, 4],
    note: 'Fifties service station: swept canopy, red pumps and a giant round roadside sign',
    draw(k) {
      apron(k, 6, 4, ASPHALT);
      const shop = k.box(WHITE, 4, 1.25, 1.4, [-0.6, 0.12, -1.05]);
      k.band(shop, RED, 0.94, 0.2, 0.05);
      k.box(WHITE, 4.3, 0.12, 1.65, [-0.6, 1.37, -1.02]);
      k.on(shop, '+z', () => {
        for (const x of [-1.45, -0.45]) k.pane(0.84, 0.78, x, 0.42, { color: 0x9aa6ae, frame: RED });
        k.pane(1, 0.62, 1.2, 0.5, FRAMED);
        k.door(0.4, 0.76, 0.42, RED, WHITE);
      });
      k.on(shop, 'x', () => k.pane(0.8, 0.56, 0, 0.52, FRAMED));
      k.on(shop, '-z', (w) => k.windows(w, 4, 1, 0.4, 0.3, { y: 0.66, ...FRAMED }));
      k.extrude(WHITE, [[-1.1, 1.62], [1.2, 1.85], [1.2, 2.05], [-1.1, 1.78]], 3.1, [-0.3, 0, 0.4]);
      k.extrude(RED, [[-1.16, 1.6], [-1.1, 1.6], [-1.1, 1.82], [-1.16, 1.82]], 3.16, [-0.3, 0, 0.4]);
      for (const x of [-1.4, 0.8]) k.box(WHITE, 0.16, 1.6, 0.16, [x, 0.12, 0.85]);
      k.box(CONCRETE, 2.8, 0.1, 0.5, [-0.3, 0.12, 0.85]);
      for (const x of [-0.85, 0.25]) {
        k.box(RED, 0.34, 0.66, 0.26, [x, 0.22, 0.85]);
        k.box(WHITE, 0.36, 0.2, 0.28, [x, 0.56, 0.85]);
        k.drum(WHITE, 0.13, 0.2, [x, 0.88, 0.85], 8);
      }
      k.box(DARK_TIN, 0.14, 3.1, 0.14, [2.45, 0.12, 0.9]);
      k.within([2.45, 3.25, 0.9], 0, () => { k.pipe(RED, 0.8, 0.22, [0, 0, 0], 'z', 16); k.pipe(WHITE, 0.62, 0.28, [0, 0, 0], 'z', 16); k.box(RED, 0.8, 0.24, 0.32, [0, -0.12, 0]); });
      k.box(YELLOW, 0.8, 0.36, 0.14, [2.45, 1.85, 0.9]);
      pickup(k, 0x62bfb4, [-0.3, 0.14, 1.5]);
      for (const x of [1.75, 2.05]) k.drum(0x33383e, 0.16, 0.34, [x, 0.12, -1.3], 8);
    },
  },
  {
    id: 'farmland-diner',
    name: 'Roadside diner',
    size: 'large',
    landmark: true,
    footprint: [7, 3],
    note: 'Chrome rail-car diner with a neon band and a colossal coffee cup on the roof',
    draw(k) {
      apron(k, 7, 3, ASPHALT);
      const body = k.box(0xdfe5e9, 4.7, 1.15, 1.6, [-0.3, 0.12, -0.3]);
      for (const x of [-2.65, 2.05]) k.drum(0xdfe5e9, 0.8, 1.15, [x, 0.12, -0.3], 14);
      const wide = { ...body, w: 5.1 };
      k.band(wide, RED, 0.2, 0.14, 0.03);
      k.band(wide, 0x53c7c0, 1, 0.12, 0.05);
      k.vault(4.7, 1.6, 0.42, [-0.3, 1.27, -0.3], 0xdfe5e9, TIN, 'x', 8);
      for (const x of [-2.65, 2.05]) k.dome(TIN, 0.83, 0.46, [x, 1.27, -0.3], 14);
      k.on(body, 'z', () => {
        for (let i = 0; i < 7; i++) if (i !== 3) k.pane(0.52, 0.46, (i - 3) * 0.65, 0.66, { lit: i % 3 !== 1, frame: RED });
      });
      const door = k.box(RED, 0.8, 1.2, 0.4, [-0.3, 0.12, 0.6]);
      k.on(door, '+z', () => k.pane(0.44, 0.84, 0, 0.46, { frame: WHITE }));
      k.box(0x53c7c0, 1, 0.12, 0.6, [-0.3, 1.32, 0.65]);
      k.lathe(WHITE, [[0, 0], [0.42, 0.02], [0.68, 0.5], [0.76, 1.05], [0.66, 1.05]], [-0.9, 1.72, -0.3], 14);
      k.drum(0x7a4a2c, 0.68, 0.03, [-0.9, 2.66, -0.3], 14);
      k.drum(RED, 0.74, 0.14, [-0.9, 2.24, -0.3], 14, 0.77);
      for (const [y, h] of [[2, 0.12], [2.5, 0.12]]) k.box(WHITE, 0.5, h, 0.16, [-0.02, y, -0.3]);
      k.box(WHITE, 0.14, 0.62, 0.16, [0.24, 2, -0.3]);
      k.box(DARK_TIN, 0.12, 2.4, 0.12, [2.45, 0.12, 1.05]);
      k.box(RED, 0.9, 0.9, 0.18, [2.3, 1.7, 1.05]);
      k.box(YELLOW, 0.7, 0.22, 0.22, [2.3, 2.2, 1.05]);
      k.box(WHITE, 0.7, 0.1, 0.22, [2.3, 1.94, 1.05]);
      k.car(0xf08a2c, [-1.9, 0.12, 1.05]);
      k.car(0x5a93c8, [0.9, 0.12, 1.05]);
    },
  },
  {
    id: 'farmland-church',
    name: 'Country church',
    size: 'large',
    landmark: true,
    footprint: [6, 3],
    note: 'White timber church with coloured glass and a tall shingled steeple',
    draw(k) {
      apron(k, 6, 3, LEAF);
      const nave = k.box(WHITE, 3.7, 1.55, 1.9, [-0.7, 0.12, 0]);
      boards(k, nave, 0xd9d4c4, 0.25, 1.5);
      k.gable(3.7, 1.9, 1.25, [-0.7, 1.67, 0], { wall: WHITE, roof: SHINGLE, eave: 0.18, over: 0.12 });
      k.on(nave, 'z', (w) => { for (let i = 0; i < 5; i++) k.pane(0.32, 0.64, (i - 2) * (w / 5), 0.76, { color: [0x4f7fd0, 0xe0553f, YELLOW, 0x4a9468, 0x9a6ad0][i], frame: SHADE, arched: true }); });
      k.on(nave, '-x', () => k.pane(0.7, 0.8, 0, 1.1, { color: 0x4f7fd0, frame: SHADE, arched: true }));
      const tower = k.box(WHITE, 1.15, 2.6, 1.15, [1.65, 0.12, 0]);
      boards(k, tower, 0xd9d4c4, 0.25, 2.5);
      k.band(tower, WHITE, 2.5, 0.12, 0.1);
      const belfry = k.box(WHITE, 0.86, 0.8, 0.86, [1.65, 2.74, 0]);
      k.on(belfry, 'all', () => k.pane(0.4, 0.4, 0, 0.32, { color: SHADE, arched: true }));
      k.taper(SHINGLE, [1.05, 1.05], [0.02, 0.02], 1.6, [1.65, 3.54, 0]);
      k.cross(YELLOW, 0.46, [1.65, 5.04, 0]);
      k.on(tower, '+x', () => {
        k.door(0.6, 0.72, 0, RED, WHITE, true);
        k.pane(0.4, 0.4, 0, 1.7, { color: YELLOW, frame: SHADE, arched: true });
        k.box(CONCRETE, 0.9, 0.12, 0.44, [0, 0, 0.22]);
      });
      for (const z of [-1.1, 1.1]) k.bush(0x7cb85c, 0.24, [2.4, 0.12, z]);
      for (const x of [-2.2, -1.7, -1.2]) k.box(CONCRETE, 0.22, 0.3, 0.09, [x, 0.12, 1.2]);
    },
  },
];

/** Half-round line for the ribs of a vault. */
function arch(span: number, rise: number): [number, number][] {
  return Array.from({ length: 11 }, (_, i) => {
    const a = Math.PI * (1 - i / 10);
    return [Math.cos(a) * span * 0.5, Math.sin(a) * rise];
  });
}

const BLOCK: BuildingDesign[] = [
  {
    id: 'farmland-dairy',
    name: 'Dairy complex',
    size: 'block',
    footprint: [7, 6],
    note: 'Two joined barns and a milking parlour round a yard, with three silos',
    draw(k) {
      apron(k, 7, 6);
      const long = k.box(RED, 5.9, 1.4, 2.2, [0.1, 0.12, -1.6]);
      k.gambrel(5.9, 2.2, 1.45, [0.1, 1.52, -1.6], { wall: RED, roof: DARK_TIN });
      const wing = k.box(RED, 2.3, 1.4, 2.9, [1.8, 0.12, 0.9]);
      k.gambrel(3, 2.3, 1.45, [1.8, 1.52, 0.9], { wall: RED, roof: DARK_TIN, axis: 'z' });
      k.on(wing, '+z', () => { barnDoor(k, 1.2, 1.15, 0); k.pane(0.5, 0.5, 0, 2, { color: SHADE, frame: WHITE }); });
      k.on(long, 'x', () => { barnDoor(k, 1.1, 1.1, 0); k.pane(0.5, 0.5, 0, 2, { color: SHADE, frame: WHITE }); });
      k.on(long, 'z', (w) => k.windows(w, 7, 1, 0.36, 0.36, { y: 0.85, ...FRAMED }));
      k.on(wing, 'x', (w) => k.windows(w, 4, 1, 0.36, 0.36, { y: 0.85, ...FRAMED }));
      for (const x of [-1.8, 0.1]) cupola(k, [x, 2.94, -1.6], RED);
      cupola(k, [1.8, 2.94, 0.7], RED);
      const parlour = k.box(WHITE, 1.7, 0.95, 1.2, [-0.2, 0.12, 0.1]);
      k.box(0x5a93c8, 1.9, 0.1, 1.4, [-0.2, 1.07, 0.1]);
      k.on(parlour, '+z', () => { k.door(0.4, 0.72, 0.4, 0x5a93c8, WHITE); k.pane(0.6, 0.36, -0.35, 0.56, FRAMED); });
      silo(k, -2.75, 0.2, 0.55, 3.6, 0x5a93c8, WHITE);
      silo(k, -2.75, 1.4, 0.55, 3, 0x5a93c8, WHITE);
      silo(k, -1.75, 0.75, 0.4, 2.2, TIN);
      k.pipe(TIN, 0.32, 1.3, [-1.1, 0.5, 2.2], 'x', 10);
      k.box(0x2a2e34, 1.6, 0.16, 0.5, [-0.95, 0.14, 2.2]);
      k.box(RED, 0.44, 0.52, 0.6, [0.05, 0.26, 2.2]);
      bales(k, [-2.8, 0.12, 2.5], 2);
    },
  },
  {
    id: 'farmland-grain-bins',
    name: 'Grain bins',
    size: 'block',
    footprint: [6, 6],
    note: 'Five steel bins fed by a bucket elevator and spouts, plus a scale house',
    draw(k) {
      apron(k, 6, 6);
      bin(k, -1.65, -1.65, 1.15, 2.7);
      bin(k, 1.5, -1.65, 1.15, 2.7);
      bin(k, -1.75, 1.3, 1, 2.1);
      bin(k, 0.35, 0.9, 0.68, 1.7);
      const [x, z] = [-0.05, -0.85];
      k.box(0x5a93c8, 0.34, 4.9, 0.34, [x, 0.12, z]);
      for (const sx of [-1, 1]) for (const sz of [-1, 1]) k.box(DARK_TIN, 0.06, 4.9, 0.06, [x + sx * 0.3, 0.12, z + sz * 0.3]);
      for (let y = 0.8; y < 5; y += 0.7) k.box(DARK_TIN, 0.68, 0.05, 0.68, [x, y, z]);
      k.box(YELLOW, 0.8, 0.5, 0.7, [x, 5, z]);
      k.taper(YELLOW, [0.8, 0.7], [0.3, 0.3], 0.24, [x, 5.5, z]);
      for (const [tx, ty, tz] of [[-1.65, 3.5, -1.65], [1.5, 3.5, -1.65], [-1.75, 2.8, 1.3], [0.35, 2.2, 0.9]] as Vec3[]) spout(k, [x, 5, z], [tx, ty, tz]);
      const house = k.box(WHITE, 1.4, 1, 1.2, [1.95, 0.12, 1]);
      k.gable(1.4, 1.2, 0.45, [1.95, 1.12, 1], { wall: WHITE, roof: RED, eave: 0.12, over: 0.1 });
      k.on(house, 'all', (w) => k.windows(w, 2, 1, 0.32, 0.36, { y: 0.6, ...FRAMED }));
      k.box(DARK_TIN, 2.6, 0.04, 0.9, [1.3, 0.12, 2.35]);
      k.box(HAY, 1.1, 0.34, 0.56, [0.9, 0.42, 2.35]);
      k.box(RED, 1.2, 0.4, 0.62, [0.9, 0.28, 2.35]);
      k.box(0x2a2e34, 1.8, 0.16, 0.5, [1.2, 0.14, 2.35]);
      k.box(RED, 0.42, 0.56, 0.6, [1.95, 0.26, 2.35]);
    },
  },
  {
    id: 'farmland-main-street',
    name: 'Main Street corner',
    size: 'block',
    footprint: [6, 6],
    note: 'Three-storey brick corner block: arched windows, bold cornice, painted wall advert',
    draw(k) {
      apron(k, 6, 6, CONCRETE);
      const body = k.box(BRICK, 4.9, 3.3, 4.9, [-0.1, 0.12, -0.1]);
      k.band(body, 0xe8d9b8, 1.06, 0.14, 0.08);
      k.band(body, 0xe8d9b8, 2.16, 0.08, 0.04);
      k.band(body, 0xe8d9b8, 3.1, 0.22, 0.14);
      k.parapet(body, 0xb5604a, 0x8a8f94, 0.34, 0.2);
      for (const side of ['+z', '+x', '-z', '-x'] as const) {
        k.on(body, side, (w) => {
          if (side === '-x') {
            k.pane(3.4, 1.5, 0, 2.05, { color: 0x3f8f92, frame: WHITE });
            k.pane(2.6, 0.3, 0, 2.4, { color: WHITE });
            k.pane(1.9, 0.2, 0, 1.9, { color: YELLOW });
          } else {
            k.windows(w - 0.3, 6, 2, 0.36, 0.56, { y: 1.6, dy: 1.04, frame: 0xe8d9b8, arched: true });
          }
          if (side === '-z') return;
          const colors = side === '+z' ? [LEAF, RED] : [0x4f7fd0, 0xf08a2c];
          for (const s of [-1, 1]) {
            for (const x of [-0.72, 0.72]) k.pane(0.72, 0.66, s * 1.2 + x, 0.46, FRAMED);
            k.door(0.4, 0.78, s * 1.2, DOOR, WHITE);
            k.awning(colors[s > 0 ? 1 : 0], 2.1, 0.46, s * 1.2, 1.02, 0.22);
          }
        });
      }
      k.box(0xe8d9b8, 1.6, 0.6, 0.24, [-0.1, 3.7, 2.25]);
      for (const [x, z] of [[-1.4, 1], [1.2, -1.2]]) k.aircon([x, 3.47, z], 0.8);
      k.box(0xb5604a, 1.1, 0.7, 1, [1.2, 3.45, 0.8]);
      for (const sx of [-1, 1]) for (const sz of [-1, 1]) k.box(DARK_TIN, 0.07, 0.6, 0.07, [-1.2 + sx * 0.35, 3.45, -1.2 + sz * 0.35]);
      k.drum(WOOD, 0.56, 0.85, [-1.2, 4.05, -1.2], 10);
      k.drum(DARK_TIN, 0.64, 0.4, [-1.2, 4.9, -1.2], 10, 0.03);
    },
  },
  {
    id: 'farmland-garden-flats',
    name: 'Garden apartments',
    size: 'block',
    footprint: [7, 5],
    note: 'Three plain storeys of brick and cream siding with white balconies and parking',
    draw(k) {
      apron(k, 7, 5, LEAF);
      k.box(ASPHALT, 6.6, 0.03, 1.1, [0, 0.12, 1.8]);
      const body = k.box(0xf5e3bd, 6, 2.5, 2.6, [0, 0.12, -0.7]);
      k.band(body, BRICK, 0, 0.86, 0.03);
      k.gable(6, 2.6, 0.95, [0, 2.62, -0.7], { wall: 0xf5e3bd, roof: BROWN_SHINGLE, eave: 0.2, over: 0.16 });
      for (const x of [-1.9, 1.9]) {
        const bay = k.box(BRICK, 1.5, 2.5, 3, [x, 0.12, -0.7]);
        k.gable(3, 1.5, 0.75, [x, 2.62, -0.7], { wall: WHITE, roof: BROWN_SHINGLE, axis: 'z', eave: 0.12, over: 0.14 });
        k.on(bay, 'z', () => k.windows(1.5, 2, 3, 0.36, 0.46, { y: 0.5, dy: 0.82, ...FRAMED }));
      }
      k.on(body, 'z', () => {
        for (const x of [-0.62, 0.62]) for (let i = 0; i < 3; i++) {
          if (i) k.balcony(WHITE, WHITE, 1.05, 0.46, x, i * 0.82 - 0.02, 0.28);
          k.pane(0.62, 0.56, x, 0.42 + i * 0.82, FRAMED);
        }
      });
      k.on(body, 'x', (w) => k.windows(w, 3, 3, 0.36, 0.46, { y: 0.5, dy: 0.82, ...FRAMED }));
      for (const [i, c] of [RED, 0x5a93c8, 0xf5f1e6].entries()) k.car(c, [-2 + i * 1.8, 0.15, 1.8], 0);
      for (const x of [-2.9, 2.9]) k.bush(0x7cb85c, 0.34, [x, 0.12, 1]);
    },
  },
  {
    id: 'farmland-feed-mill',
    name: 'Feed mill',
    size: 'block',
    footprint: [7, 5],
    note: 'Weathered timber mill stepping up to a headhouse, with a loading dock',
    draw(k) {
      apron(k, 7, 5);
      const tall = k.box(0xd8a266, 2.4, 3.6, 2.7, [-1.6, 0.12, -0.6]);
      boards(k, tall, 0xb98450, 0.2, 3.6, 0.3);
      k.gable(2.4, 2.7, 0.7, [-1.6, 3.72, -0.6], { wall: 0xd8a266, roof: DARK_TIN, eave: 0.14, over: 0.12 });
      const head = k.box(TIN, 1.5, 0.95, 1.1, [-1.6, 4.1, -0.6]);
      k.gable(1.5, 1.1, 0.4, [-1.6, 5.05, -0.6], { wall: TIN, roof: RED, eave: 0.1, over: 0.1 });
      k.on(head, 'all', (w) => k.windows(w, 2, 1, 0.28, 0.3, { y: 0.55, ...FRAMED }));
      const low = k.box(0xd8a266, 3.4, 1.7, 2.7, [1.3, 0.12, -0.6]);
      boards(k, low, 0xb98450, 0.2, 1.7, 0.3);
      k.gable(3.4, 2.7, 0.8, [1.3, 1.82, -0.6], { wall: 0xd8a266, roof: RED, eave: 0.16, over: 0.12 });
      k.on(tall, 'all', () => {
        k.pane(1.8, 0.86, 0, 2.7, { color: RED, frame: WHITE });
        k.pane(1.3, 0.16, 0, 2.86, { color: WHITE });
        k.pane(0.9, 0.12, 0, 2.54, { color: YELLOW });
        k.windows(2, 2, 2, 0.32, 0.36, { y: 0.7, dy: 0.8, ...FRAMED });
      });
      k.on(low, '+z', () => {
        k.box(CONCRETE, 3.4, 0.36, 0.7, [0, 0, 0.35]);
        for (const x of [-0.9, 0.5]) k.pane(0.86, 0.84, x, 0.82, { color: LEAF, frame: WHITE });
        k.awning(DARK_TIN, 3.4, 0.9, 0, 1.6, 0.22);
        for (const [i, c] of [HAY, 0xe8d9b8, HAY].entries()) k.box(c, 0.36, 0.2 + i * 0.08, 0.3, [-1.45 + i * 0.4, 0.36, 0.5]);
      });
      k.on(low, 'x', (w) => k.windows(w, 3, 1, 0.38, 0.4, { y: 0.95, ...FRAMED }));
      bin(k, -2.5, 1.65, 0.62, 1.6);
      pickup(k, WHITE, [0.6, 0.12, 1.85]);
      tractor(k, RED, [2.6, 0.12, 1.75]);
    },
  },
  {
    id: 'farmland-grain-elevator',
    name: 'Grain elevator',
    size: 'block',
    landmark: true,
    footprint: [7, 4],
    note: 'Row of white concrete silos and a headhouse, the skyscraper of the prairie',
    draw(k) {
      apron(k, 7, 4);
      const pale = 0xf6efe0;
      for (let i = 0; i < 4; i++) for (const z of [-0.95, 0.35]) k.drum(pale, 0.68, 4.6, [-1.05 + i * 1.24, 0.12, z], 12);
      k.box(pale, 4.6, 4.6, 0.8, [0.8, 0.12, -0.3]);
      const gallery = k.box(TIN, 4.9, 0.75, 1.3, [0.8, 4.72, -0.3]);
      k.gable(4.9, 1.3, 0.34, [0.8, 5.47, -0.3], { wall: TIN, roof: DARK_TIN, eave: 0.08, over: 0.06 });
      k.on(gallery, 'z', (w) => k.windows(w, 8, 1, 0.34, 0.3, { y: 0.4, ...FRAMED }));
      const head = k.box(pale, 1.6, 6.3, 2.2, [-2.4, 0.12, -0.3]);
      k.band(head, RED, 6.1, 0.24, 0.06);
      k.box(DARK_TIN, 1.4, 0.06, 2, [-2.4, 6.44, -0.3]);
      k.on(head, 'all', (w) => {
        k.windows(w, 2, 2, 0.32, 0.36, { y: 4.2, dy: 1.1, ...FRAMED });
        k.windows(w, 2, 2, 0.32, 0.36, { y: 1.5, dy: 0.9, ...FRAMED });
      });
      k.within([0.8, 0, 1.03], 0, () => {
        for (const [i, c] of [RED, YELLOW, RED].entries()) k.box(c, 4.3, i === 1 ? 0.5 : 0.14, 0.06, [0, 3.1 + [0, 0.16, 0.68][i], 0]);
      });
      const drive = k.box(TIN, 2.6, 1.1, 1, [0.4, 0.12, 1.25]);
      k.box(RED, 2.8, 0.1, 1.15, [0.4, 1.22, 1.25]);
      k.on(drive, 'x', () => k.door(0.76, 0.92, 0, SHADE, YELLOW));
      k.on(drive, '+z', (w) => k.windows(w, 3, 1, 0.4, 0.34, { y: 0.66, ...FRAMED }));
      k.box(HAY, 0.9, 0.3, 0.5, [2.6, 0.4, 1.3]);
      k.box(0x5a93c8, 1, 0.4, 0.56, [2.6, 0.26, 1.3]);
    },
  },
  {
    id: 'farmland-courthouse',
    name: 'County courthouse',
    size: 'block',
    landmark: true,
    footprint: [6, 6],
    note: 'Limestone columns on every side and a clock cupola under a copper dome',
    draw(k) {
      apron(k, 6, 6, LEAF);
      const lime = 0xf3e6c8;
      const body = k.box(lime, 4.2, 2.4, 3.6, [0, 0.12, 0]);
      k.band(body, 0xcdbd98, 0, 0.6, 0.06);
      k.band(body, WHITE, 2.22, 0.2, 0.12);
      k.parapet(body, lime, 0x9a9a90, 0.24, 0.18);
      k.on(body, 'all', (w) => {
        k.windows(w, w > 4 ? 6 : 5, 1, 0.34, 0.36, { y: 0.34, ...FRAMED });
        k.windows(w, w > 4 ? 6 : 5, 1, 0.36, 0.9, { y: 1.36, ...FRAMED });
      });
      for (const side of ['x', 'z'] as const) {
        k.on(body, side, () => {
          k.box(lime, 2.3, 0.6, 0.72, [0, 0, 0.36]);
          for (const x of [-0.95, -0.32, 0.32, 0.95]) k.drum(WHITE, 0.12, 1.55, [x, 0.6, 0.58], 8);
          k.box(WHITE, 2.4, 0.16, 0.78, [0, 2.15, 0.39]);
          k.extrude(lime, [[-1.2, 0], [1.2, 0], [0, 0.6]], 0.76, [0, 2.31, 0.38], 'z');
          k.pane(0.56, 1, 0, 1.16, { color: DOOR, frame: YELLOW });
        });
      }
      k.on(body, 'x', () => { for (let i = 0; i < 2; i++) k.box(0xcdbd98, 1.7, 0.4 - i * 0.2, 0.18, [0, 0, 0.72 + i * 0.05]); });
      const base = k.box(lime, 1.7, 0.7, 1.7, [0, 2.6, 0]);
      k.band(base, WHITE, 0.62, 0.1, 0.08);
      k.drum(WHITE, 0.7, 1.15, [0, 3.3, 0], 8);
      k.on({ w: 1.3, h: 1, d: 1.3, x: 0, y: 3.3, z: 0 }, 'all', () => { k.pane(0.44, 0.44, 0, 0.66, { color: 0xf6f1e0, frame: SHADE }); k.box(SHADE, 0.05, 0.2, 0.02, [0, 0.64, 0.05]); });
      k.drum(WHITE, 0.82, 0.12, [0, 4.42, 0], 8);
      k.dome(0x58b59a, 0.76, 0.85, [0, 4.52, 0], 10);
      k.drum(YELLOW, 0.14, 0.36, [0, 5.3, 0], 6, 0.04);
      for (const [x, z] of [[-2.4, 2.4], [2.4, 2.4], [2.4, -2.4], [-2.4, -2.4]]) k.bush(0x7cb85c, 0.32, [x, 0.12, z]);
    },
  },
  {
    id: 'farmland-motel',
    name: 'Highway motel',
    size: 'block',
    landmark: true,
    footprint: [7, 6],
    note: 'L-shaped motor court with a pool, coloured doors and an arrow sign',
    draw(k) {
      apron(k, 7, 6, ASPHALT);
      const cream = 0xffe9c4;
      const colors = [0x3fb0ac, 0xf08a2c, 0xe07a9a, YELLOW];
      const back = k.box(cream, 6.4, 1.9, 1.5, [0, 0.12, -2]);
      const side = k.box(cream, 1.5, 1.9, 3.7, [-2.45, 0.12, 0.6]);
      k.box(0x3fb0ac, 6.6, 0.14, 1.9, [0, 2.02, -1.85]);
      k.box(0x3fb0ac, 1.9, 0.14, 3.9, [-2.3, 2.02, 0.75]);
      const rooms = (n: number, w: number) => {
        k.box(CONCRETE, w, 0.08, 0.55, [0, 0.9, 0.27]);
        k.box(WHITE, w, 0.24, 0.04, [0, 0.98, 0.52]);
        for (let i = 0; i < n; i++) {
          const x = (i - (n - 1) / 2) * (w / n);
          for (const y of [0, 0.98]) {
            k.pane(0.32, 0.68, x - 0.24, y + 0.36, { color: colors[(i + (y ? 2 : 0)) % 4], frame: WHITE });
            k.pane(0.4, 0.36, x + 0.24, y + 0.46, FRAMED);
          }
          k.box(WHITE, 0.07, 1.9, 0.07, [x + w / n / 2, 0, 0.5]);
        }
      };
      k.on(back, '+z', () => k.within([0.75, 0, 0], 0, () => rooms(4, 4.8)));
      k.on(side, '+x', () => rooms(3, 3.6));
      k.on(back, '-z', (w) => k.windows(w, 6, 2, 0.36, 0.26, { y: 0.6, dy: 0.96, ...FRAMED }));
      k.on(side, '-x', (w) => k.windows(w, 4, 2, 0.36, 0.26, { y: 0.6, dy: 0.96, ...FRAMED }));
      k.box(WHITE, 2.2, 0.08, 1.5, [0.7, 0.12, 0.6]);
      k.box(0x55cdee, 1.8, 0.03, 1.1, [0.7, 0.19, 0.6]);
      k.box(RED, 0.2, 0.05, 0.5, [1.6, 0.28, 1.6]);
      k.box(YELLOW, 0.2, 0.05, 0.5, [1.2, 0.28, 1.6]);
      k.car(RED, [-1, 0.12, -0.62], 1);
      k.car(0x62bfb4, [2.6, 0.12, -0.6], 1);
      k.box(DARK_TIN, 0.14, 3.4, 0.14, [2.7, 0.12, 2.3]);
      k.box(RED, 1.35, 0.75, 0.2, [2.4, 2.75, 2.3]);
      k.box(WHITE, 1, 0.24, 0.26, [2.4, 3, 2.3]);
      k.box(0x3fb0ac, 1.1, 0.4, 0.2, [2.4, 2.28, 2.3]);
      k.extrude(YELLOW, [[-0.75, 0.2], [-0.3, 0.5], [-0.3, -0.1]], 0.22, [2.3, 3.5, 2.3], 'z');
      k.box(YELLOW, 1, 0.24, 0.22, [2.5, 3.58, 2.3]);
    },
  },
];

/** Sloping pipe between two points. */
function spout(k: Kit, from: Vec3, to: Vec3): void {
  const [dx, dy, dz] = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
  const flat = Math.hypot(dx, dz);
  const length = Math.hypot(flat, dy);
  // Leans a box out of the vertical in the direction of the target
  const lean = Math.atan2(flat, dy);
  const turn = Math.atan2(dx, dz);
  k.leaning(TIN, 0.12, length, [(from[0] + to[0]) / 2, (from[1] + to[1]) / 2, (from[2] + to[2]) / 2], lean, turn);
}

export const FARMLAND_DESIGNS: readonly BuildingDesign[] = [...SMALL, ...LARGE, ...BLOCK];
