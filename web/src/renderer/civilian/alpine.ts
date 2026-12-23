import type { BuildingDesign } from './design';
import type { Kit, Vec3 } from './kit';

const STONE = 0x9aa3ae;
const RUBBLE = 0xb3b6ba;
const WHITE = 0xfff8ea;
const TIMBER = 0xc67c48;
const DARK_TIMBER = 0x9c6440;
const BEAM = 0x74482c;
const DOOR = 0x6b4430;
const RED = 0xe0513a;
const GREEN = 0x4f8f5f;
const COPPER = 0x58b59a;
const GOLD = 0xf5c63f;
const LIT = { lit: true, frame: BEAM } as const;

function apron(k: Kit, w: number, d: number): void {
  k.box(STONE, w - 0.24, 0.14, d - 0.24);
}

function logPile(k: Kit, at: Vec3, length: number, axis: 'x' | 'z'): void {
  const [x, y, z] = at;
  for (const [a, h] of [[-0.18, 0.1], [0, 0.1], [0.18, 0.1], [-0.09, 0.26], [0.09, 0.26]]) {
    k.pipe(0xb98a58, 0.09, length, axis === 'x' ? [x, y + h, z + a] : [x + a, y + h, z], axis, 6);
  }
}

/** Window with coloured shutters either side. */
function shuttered(k: Kit, x: number, y: number, color: number, w = 0.26, h = 0.34): void {
  k.pane(w, h, x, y, { lit: true, frame: WHITE });
  for (const s of [-1, 1]) k.pane(0.12, h + 0.06, x + s * (w * 0.5 + 0.12), y, { color });
}

function flowerBalcony(k: Kit, w: number, y: number, x = 0, depth = 0.32): void {
  k.balcony(BEAM, DARK_TIMBER, w, depth, x, y, 0.26);
  k.box(RED, w * 0.86, 0.1, 0.14, [x, y + 0.31, depth]);
}

/** Bulbous copper roof of a Baroque church tower. */
function onion(k: Kit, r: number, h: number, at: Vec3): void {
  k.lathe(COPPER, [[r, 0], [r * 1.18, h * 0.16], [r * 1.05, h * 0.32], [r * 0.5, h * 0.48], [r * 0.3, h * 0.58], [r * 0.42, h * 0.66], [r * 0.12, h * 0.82], [0, h]], at, 8);
}

function skis(k: Kit, x: number, y: number, color: number): void {
  k.pane(0.05, 0.8, x - 0.05, y, { color });
  k.pane(0.05, 0.8, x + 0.05, y, { color });
}

const SMALL: BuildingDesign[] = [
  {
    id: 'alpine-log-cabin',
    name: 'Log cabin',
    size: 'small',
    footprint: [3, 3],
    note: 'Round logs crossed at the corners, a field-stone chimney and stacked firewood',
    draw(k) {
      apron(k, 3, 3);
      const body = k.box(TIMBER, 2, 1.1, 1.8, [-0.1, 0.14, 0]);
      for (let i = 0; i < 5; i++) {
        const y = 0.27 + i * 0.22;
        const color = i % 2 ? 0xd08a56 : 0xb06c40;
        for (const s of [-1, 1]) {
          k.pipe(color, 0.12, 2.36, [-0.1, y, s * 0.9], 'x', 6);
          k.pipe(color, 0.12, 2.16, [-0.1 + s, y + 0.06, 0], 'z', 6);
        }
      }
      k.gable(2, 1.9, 0.95, [-0.1, 1.3, 0], { wall: DARK_TIMBER, roof: BEAM, eave: 0.3, over: 0.22, thick: 0.16 });
      k.on(body, '+x', () => {
        k.within([0, 0, 0.14], 0, () => {
          k.door(0.42, 0.72, 0.4, DOOR, BEAM);
          k.pane(0.4, 0.34, -0.38, 0.6, LIT);
        });
      });
      k.on(body, 'z', (w) => k.within([0, 0, 0.14], 0, () => k.windows(w, 2, 1, 0.34, 0.34, { y: 0.6, ...LIT })));
      k.taper(RUBBLE, [0.62, 0.55], [0.4, 0.4], 2.4, [-0.6, 0.14, -0.98]);
      logPile(k, [0.35, 0.14, -1.18], 0.9, 'x');
      k.box(0x8b8f96, 0.4, 0.08, 0.5, [1.2, 0.14, -0.4]);
    },
  },
  {
    id: 'alpine-tall-chalet',
    name: 'Tall chalet',
    size: 'small',
    footprint: [3, 2],
    note: 'Narrow plot: stone ground floor, two timber floors and flower balconies on the gable',
    draw(k) {
      apron(k, 3, 2);
      k.on(k.box(RUBBLE, 2.2, 0.7, 1.4, [-0.15, 0.14, 0]), '+x', () => k.door(0.44, 0.56, 0, DOOR, WHITE, false));
      const body = k.box(TIMBER, 2.26, 1.36, 1.46, [-0.15, 0.84, 0]);
      k.gable(2.26, 1.46, 0.72, [-0.15, 2.2, 0], { wall: DARK_TIMBER, roof: BEAM, eave: 0.16, over: 0.24 });
      k.on(body, '+x', (w) => {
        flowerBalcony(k, 1.4, 0.02);
        flowerBalcony(k, 1.4, 0.72);
        k.windows(w, 2, 2, 0.32, 0.34, { y: 0.42, dy: 0.7, ...LIT });
        k.pane(0.26, 0.26, 0, 1.68, LIT);
      });
      k.on(body, 'z', (w) => k.windows(w, 3, 2, 0.3, 0.3, { y: 0.36, dy: 0.66, ...LIT, litOfFour: 3 }));
      k.on(body, '-x', (w) => k.windows(w, 2, 2, 0.28, 0.3, { y: 0.36, dy: 0.66, ...LIT, litOfFour: 2 }));
      k.chimney(RUBBLE, 0.7, [-0.6, 2.5, 0.25], 0.28);
    },
  },
  {
    id: 'alpine-painted-house',
    name: 'Painted house',
    size: 'small',
    footprint: [3, 3],
    note: 'Tyrolean townhouse in ochre plaster with green shutters and a painted frieze',
    draw(k) {
      apron(k, 3, 3);
      const body = k.box(0xf7c363, 2.1, 1.7, 2.1, [-0.1, 0.14, 0]);
      k.band(body, WHITE, 0, 0.24, 0.03);
      k.band(body, RED, 0.86, 0.07, 0.025);
      k.gable(2.1, 2.1, 0.78, [-0.1, 1.84, 0], { wall: 0xf7c363, roof: DARK_TIMBER, eave: 0.22, over: 0.28 });
      k.on(body, '+x', () => {
        k.door(0.44, 0.52, 0, GREEN, WHITE, true);
        for (const x of [-0.68, 0.68]) for (const y of [0.55, 1.28]) shuttered(k, x, y, GREEN);
        flowerBalcony(k, 0.9, 0.96, 0, 0.3);
        k.pane(0.4, 0.44, 0, 1.3, { lit: true, frame: WHITE });
        k.pane(0.26, 0.24, 0, 2, { lit: true, frame: WHITE, arched: true });
      });
      for (const side of ['z', '-x'] as const) {
        k.on(body, side, () => {
          for (const x of [-0.58, 0.58]) for (const y of [0.55, 1.28]) shuttered(k, x, y, GREEN);
        });
      }
      k.chimney(WHITE, 0.7, [-0.55, 2.2, -0.45]);
    },
  },
  {
    id: 'alpine-a-frame',
    name: 'A-frame cabin',
    size: 'small',
    footprint: [3, 3],
    note: 'Roof down to the ground, glazed front and a sun deck',
    draw(k) {
      apron(k, 3, 3);
      const wall = [[-1.12, 0], [1.12, 0], [0, 2.45]] as const;
      k.extrude(TIMBER, wall, 2, [-0.3, 0.14, 0]);
      k.shell(0xb5523c, [[-1.28, -0.05], [0, 2.6], [1.28, -0.05]], 0.24, 2.3, [-0.3, 0.14, 0]);
      k.box(0xa87449, 0.66, 0.1, 2.3, [1, 0.14, 0]);
      for (const x of [0.7, 1.3]) for (const z of [-1.1, 1.1]) k.box(BEAM, 0.07, 0.36, 0.07, [x, 0.24, z]);
      k.box(BEAM, 0.05, 0.05, 2.2, [1.3, 0.55, 0]);
      for (const turns of [1, 3]) {
        k.within([-0.3, 0.14, 0], turns, () => k.within([0, 0, 1], 0, () => {
          k.pane(0.4, 0.66, 0, 0.42, { color: DOOR, frame: WHITE });
          for (const x of [-0.5, 0.5]) k.pane(0.4, 0.56, x, 0.46, { lit: true, frame: WHITE });
          k.pane(0.72, 0.4, 0, 1.14, { lit: true, frame: WHITE });
          k.pane(0.26, 0.28, 0, 1.68, { lit: true, frame: WHITE });
        }));
      }
      k.drum(0x3a3f46, 0.09, 1.1, [-0.7, 1.9, 0.45], 6);
      for (const s of [-1, 1]) {
        for (const [x, f, r] of [[-1.05, 0.3, 0.2], [-0.35, 0.52, 0.26], [0.4, 0.26, 0.17], [0.3, 0.74, 0.2], [-0.95, 0.8, 0.16], [-0.5, 0.12, 0.15]]) {
          k.snow(r, 0.1, [x * s - 0.3 * (1 - s), 0.33 + 2.65 * f, s * 1.28 * (1 - f)], s * 1.12);
        }
      }
    },
  },
  {
    id: 'alpine-hay-barn',
    name: 'Hay barn on stilts',
    size: 'small',
    landmark: true,
    footprint: [3, 3],
    note: 'Sun-blackened larch store raised on mushroom stones, with hay in the loft',
    draw(k) {
      apron(k, 3, 3);
      k.box(RUBBLE, 1.7, 0.34, 1.7, [-0.1, 0.14, 0]);
      for (const x of [-0.95, 0.75]) {
        for (const z of [-0.85, 0.85]) {
          k.box(BEAM, 0.16, 0.5, 0.16, [x, 0.14, z]);
          k.drum(RUBBLE, 0.26, 0.09, [x, 0.6, z], 8);
        }
      }
      const body = k.box(0x8a5a3a, 2.1, 1.05, 2.06, [-0.1, 0.7, 0]);
      for (const y of [0.18, 0.44, 0.7, 0.96]) k.band(body, 0xa8704a, y, 0.05, 0.03);
      k.gable(2.1, 2.06, 0.9, [-0.1, 1.75, 0], { wall: 0x7a4c30, roof: RUBBLE, eave: 0.24, over: 0.24, thick: 0.16 });
      k.on(body, 'x', () => {
        k.pane(0.62, 0.72, 0, 0.5, { color: 0x2e1d14, frame: TIMBER });
        k.pane(0.6, 0.38, 0, 1.36, { color: 0xe0b85a, frame: TIMBER });
      });
      for (let i = 0; i < 3; i++) k.box(TIMBER, 0.14, 0.44 - i * 0.14, 0.5, [1.02 + i * 0.13, 0.14, 0]);
      k.box(0xe0b85a, 0.34, 0.28, 0.34, [1, 0.14, 0.95], [0, 0.4, 0]);
    },
  },
  {
    id: 'alpine-crooked-farmhouse',
    name: 'L-shaped farmhouse',
    size: 'small',
    footprint: [4, 3],
    note: 'Plaster house with a crossing timber wing, wood store and red shutters',
    draw(k) {
      apron(k, 4, 3);
      const body = k.box(WHITE, 2, 1.2, 1.7, [-0.75, 0.14, -0.4]);
      k.gable(2, 1.7, 0.84, [-0.75, 1.34, -0.4], { wall: TIMBER, roof: BEAM, eave: 0.2, over: 0.2 });
      const wing = k.box(TIMBER, 1.3, 1.1, 2.2, [0.8, 0.14, 0]);
      k.gable(2.2, 1.3, 0.82, [0.8, 1.24, 0], { wall: DARK_TIMBER, roof: BEAM, axis: 'z', eave: 0.2, over: 0.2 });
      k.on(body, '-x', () => { shuttered(k, -0.4, 0.62, RED); shuttered(k, 0.4, 0.62, RED); });
      k.on(body, 'z', () => { shuttered(k, -0.5, 0.62, RED); shuttered(k, 0.2, 0.62, RED); });
      k.on(wing, 'x', (w) => k.windows(w, 3, 1, 0.34, 0.36, { y: 0.6, ...LIT }));
      k.on(wing, '+z', () => {
        k.door(0.46, 0.68, 0, DOOR, WHITE);
        k.pane(0.34, 0.3, 0, 1.28, LIT);
      });
      k.shell(BEAM, [[-0.8, 0.86], [0, 0.98]], 0.08, 1.6, [-0.95, 0.14, 0.46]);
      for (const x of [-1.65, -0.95, -0.25]) logPile(k, [x, 0.14, 0.72], 0.55, 'x');
      k.chimney(RUBBLE, 0.7, [-1.2, 1.75, -0.6]);
    },
  },
  {
    id: 'alpine-chapel',
    name: 'Wayside chapel',
    size: 'small',
    landmark: true,
    footprint: [3, 2],
    note: 'Whitewashed chapel with a copper onion dome and a gilded cross',
    draw(k) {
      apron(k, 3, 2);
      const nave = k.box(WHITE, 1.7, 1.05, 1.24, [-0.4, 0.14, 0]);
      k.gable(1.7, 1.24, 0.85, [-0.4, 1.19, 0], { wall: WHITE, roof: 0xb5523c, eave: 0.16, over: 0.08 });
      k.on(nave, 'z', (w) => k.windows(w, 3, 1, 0.2, 0.34, { y: 0.5, lit: true, frame: GOLD, arched: true }));
      const tower = k.box(WHITE, 0.82, 2.05, 0.82, [0.78, 0.14, 0]);
      k.band(tower, GOLD, 1.3, 0.07);
      k.band(tower, WHITE, 1.98, 0.1, 0.08);
      k.on(tower, 'all', () => k.pane(0.26, 0.34, 0, 1.58, { color: 0x3a2b24, frame: GOLD, arched: true }));
      k.on(tower, '+x', () => k.door(0.4, 0.5, 0, DOOR, GOLD, true));
      onion(k, 0.42, 0.95, [0.78, 2.22, 0]);
      k.cross(GOLD, 0.4, [0.78, 3.1, 0]);
    },
  },
  {
    id: 'alpine-ski-hire',
    name: 'Ski hire hut',
    size: 'small',
    landmark: true,
    footprint: [4, 3],
    note: 'Shop with a giant pair of crossed skis on the roof and racks outside',
    draw(k) {
      apron(k, 4, 3);
      const body = k.box(0x4f9fd0, 2.7, 1.2, 1.9, [-0.35, 0.14, -0.2]);
      k.band(body, WHITE, 1.02, 0.18);
      k.extrude(TIMBER, [[-0.95, 0], [0.95, 0], [0.95, 0.6]], 2.7, [-0.35, 1.34, -0.2]);
      k.shell(BEAM, [[-1.2, -0.08], [1.15, 0.67]], 0.14, 3, [-0.35, 1.34, -0.2]);
      k.on(body, '+z', () => {
        k.pane(1.3, 0.56, -0.45, 0.5, { lit: true, frame: WHITE });
        k.door(0.44, 0.74, 0.8, RED, WHITE);
        k.awning(0xe04a35, 2.5, 0.42, 0, 1);
      });
      k.on(body, '+x', () => {
        for (const [i, c] of [0xf2c230, 0xe04a35, 0x46b07c, 0xf08a2c].entries()) skis(k, -0.6 + i * 0.4, 0.56, c);
      });
      k.on(body, '-x', (w) => k.windows(w, 2, 1, 0.4, 0.4, { y: 0.55, ...LIT }));
      k.on(body, '-z', (w) => k.windows(w, 3, 1, 0.4, 0.3, { y: 0.6, ...LIT }));
      for (const s of [-1, 1]) {
        k.box(0xf2c230, 0.16, 2, 0.07, [-0.35, 1.45, 0.2 + s * 0.05], [0, 0, s * 0.62]);
        k.box(0xe04a35, 0.18, 0.3, 0.1, [-0.35 - s * 0.46, 2.94, 0.2 + s * 0.05], [0, 0, s * 0.62]);
        k.snow(0.3, 0.2, [-0.35 + s * 0.58, 1.7, 0.2 + s * 0.05]);
        k.snow(0.18, 0.2, [-0.35 + s * 0.8, 1.68, 0.28], 0.1);
      }
      k.box(BEAM, 1.6, 0.06, 0.06, [0.7, 0.62, 1.2]);
      for (const x of [0, 0.7, 1.4]) k.box(BEAM, 0.06, 0.5, 0.06, [x, 0.14, 1.2]);
      for (const [i, c] of [0xf2c230, 0x4f9fd0, 0xe04a35, 0x46b07c].entries()) k.box(c, 0.08, 0.95, 0.04, [0.15 + i * 0.36, 0.14, 1.14], [0.16, 0, 0]);
    },
  },
];

const LARGE: BuildingDesign[] = [
  {
    id: 'alpine-family-chalet',
    name: 'Three-family chalet',
    size: 'large',
    footprint: [5, 4],
    note: 'One huge low gable over three floors of full-width balconies',
    draw(k) {
      apron(k, 5, 4);
      k.on(k.box(WHITE, 3.7, 0.85, 3.1, [-0.3, 0.14, 0]), 'all', (w) => k.windows(w, 4, 1, 0.38, 0.38, { y: 0.48, ...LIT }));
      const body = k.box(TIMBER, 3.8, 1.35, 3.2, [-0.3, 0.99, 0]);
      k.gable(3.8, 3.2, 1.05, [-0.3, 2.34, 0], { wall: DARK_TIMBER, roof: BEAM, eave: 0.24, over: 0.3, thick: 0.18 });
      k.on(body, '+x', (w) => {
        flowerBalcony(k, 3.2, 0, 0, 0.46);
        flowerBalcony(k, 3.2, 0.7, 0, 0.46);
        flowerBalcony(k, 1.7, 1.42, 0, 0.42);
        k.windows(w, 4, 2, 0.4, 0.42, { y: 0.38, dy: 0.7, ...LIT, litOfFour: 3 });
        k.windows(1.3, 2, 1, 0.34, 0.34, { y: 1.78, ...LIT });
      });
      k.on(body, '-x', (w) => k.windows(w, 4, 2, 0.36, 0.36, { y: 0.36, dy: 0.66, ...LIT, litOfFour: 2 }));
      k.on(body, 'z', (w) => k.windows(w, 5, 2, 0.36, 0.36, { y: 0.36, dy: 0.66, ...LIT, litOfFour: 3 }));
      k.chimney(WHITE, 0.8, [-1, 2.9, 0.6], 0.38);
      k.chimney(WHITE, 0.7, [0.5, 2.95, -0.55], 0.32);
    },
  },
  {
    id: 'alpine-long-farm',
    name: 'House and barn',
    size: 'large',
    footprint: [7, 3],
    note: 'Family, cows and hay under one long roof, with a ramp to the hayloft',
    draw(k) {
      apron(k, 7, 3);
      const house = k.box(WHITE, 2.7, 1.4, 2.1, [1.75, 0.14, -0.1]);
      k.on(house, '+x', () => {
        for (const x of [-0.65, 0, 0.65]) shuttered(k, x, 1.02, GREEN);
        for (const x of [-0.65, 0.65]) shuttered(k, x, 0.4, GREEN);
        k.door(0.42, 0.56, 0, DOOR, TIMBER);
      });
      k.on(house, 'z', () => { for (const x of [-0.85, 0, 0.85]) for (const y of [0.4, 1.02]) shuttered(k, x, y, GREEN); });
      const barn = k.box(DARK_TIMBER, 3.6, 1.4, 2.1, [-1.4, 0.14, -0.1]);
      k.band({ ...barn }, RUBBLE, 0, 0.46, 0.04);
      k.on(barn, '+z', () => {
        k.pane(1, 0.8, 0.3, 0.92, { color: 0x3a2417, frame: TIMBER });
        for (const x of [-1.3, -0.75, 1.3]) k.pane(0.3, 0.22, x, 0.26, { lit: true });
      });
      k.on(barn, '-z', (w) => k.windows(w, 5, 1, 0.4, 0.34, { y: 0.95, color: 0x3a2417, frame: TIMBER }));
      k.on(barn, '-x', () => k.pane(0.9, 0.9, 0, 0.55, { color: 0x3a2417, frame: TIMBER }));
      k.gable(6.3, 2.1, 1.04, [-0.05, 1.54, -0.1], { wall: TIMBER, roof: BEAM, eave: 0.22, over: 0.14, thick: 0.16 });
      k.within([3.1, 1.54, -0.1], 1, () => k.pane(0.4, 0.34, 0, 0.4, LIT));
      k.extrude(RUBBLE, [[0, 0], [0.45, 0], [0.45, 0.42]], 1.1, [-1.1, 0.14, 1.4]);
      k.chimney(WHITE, 0.7, [1.6, 2.2, 0.25], 0.34);
      k.box(0xe0b85a, 0.5, 0.32, 0.4, [-2.7, 0.14, 1.12]);
      k.box(0xe0b85a, 0.5, 0.32, 0.4, [-2.15, 0.14, 1.12]);
    },
  },
  {
    id: 'alpine-gabled-row',
    name: 'Gabled townhouses',
    size: 'large',
    footprint: [6, 3],
    note: 'Three narrow houses in pink, cream and blue, each with its own height',
    draw(k) {
      apron(k, 6, 3);
      const fronts = [
        { x: -1.8, color: 0xf0a08a, h: 2, roof: BEAM },
        { x: 0, color: 0xffe6a6, h: 2.45, roof: 0xb5523c },
        { x: 1.8, color: 0x8fc0dc, h: 1.85, roof: BEAM },
      ];
      for (const { x, color, h, roof } of fronts) {
        const body = k.box(color, 1.76, h, 2.1, [x, 0.14, -0.05]);
        k.band(body, WHITE, h - 0.08, 0.08, 0.02);
        k.gable(2.1, 1.76, 1.05, [x, 0.14 + h, -0.05], { wall: color, roof, axis: 'z', eave: 0.03, over: 0.16 });
        k.on(body, 'z', () => {
          k.door(0.36, 0.5, -0.45, DOOR, WHITE, true);
          k.pane(0.56, 0.42, 0.28, 0.42, { lit: true, frame: WHITE });
          for (let y = 1.14; y < h; y += 0.66) for (const dx of [-0.42, 0.42]) shuttered(k, dx, y, x === 0 ? RED : GREEN, 0.24, 0.32);
          k.pane(0.26, 0.28, 0, h + 0.38, { lit: true, frame: WHITE, arched: true });
        });
        k.chimney(RUBBLE, 0.5, [x + 0.4, h + 0.75, -0.55], 0.26);
      }
      k.within([2.68, 0.14, -0.05], 1, () => k.windows(2.1, 3, 2, 0.28, 0.32, { y: 0.55, dy: 0.7, lit: true, frame: WHITE }));
      k.within([-2.68, 0.14, -0.05], 3, () => k.windows(2.1, 3, 2, 0.28, 0.32, { y: 0.55, dy: 0.7, lit: true, frame: WHITE }));
    },
  },
  {
    id: 'alpine-half-timbered',
    name: 'Half-timbered guesthouse',
    size: 'large',
    footprint: [5, 4],
    note: 'Dark framing on white infill, with a pointed corner turret',
    draw(k) {
      apron(k, 5, 4);
      const base = k.box(RUBBLE, 3.6, 0.9, 2.7, [-0.3, 0.14, -0.2]);
      k.on(base, 'all', (w) => k.windows(w, 3, 1, 0.42, 0.34, { y: 0.44, lit: true, frame: BEAM, arched: true }));
      const body = k.box(WHITE, 3.8, 1.3, 2.9, [-0.3, 1.04, -0.2]);
      for (const y of [0, 0.62, 1.22]) k.band(body, BEAM, y, 0.09, 0.03);
      k.on(body, 'all', (w) => {
        const n = w > 3.2 ? 5 : 4;
        for (let i = 0; i <= n; i++) k.box(BEAM, 0.08, 1.3, 0.05, [(i / n - 0.5) * (w - 0.04), 0, 0.01]);
        for (const s of [-1, 1]) k.box(BEAM, 0.07, 0.7, 0.05, [s * (w * 0.5 - w / n / 2), 0.62, 0.01], [0, 0, s * 0.7]);
        k.windows(w, n, 2, 0.32, 0.32, { y: 0.35, dy: 0.62, lit: true, dx: w / n });
      });
      k.gable(3.8, 2.9, 1.25, [-0.3, 2.34, -0.2], { wall: WHITE, roof: 0xb5523c, eave: 0.2, over: 0.2, thick: 0.16 });
      k.within([1.6, 2.34, -0.2], 1, () => {
        k.box(BEAM, 0.08, 1.2, 0.05, [0, 0, 0.02]);
        k.box(BEAM, 1.9, 0.08, 0.05, [0, 0.4, 0.02]);
        for (const x of [-0.36, 0.36]) k.pane(0.32, 0.3, x, 0.2, LIT);
      });
      k.drum(WHITE, 0.62, 3, [1.6, 0.14, 1.12], 8);
      for (const y of [1.05, 1.75, 2.45]) k.drum(BEAM, 0.65, 0.09, [1.6, y, 1.12], 8);
      for (let i = 0; i < 8; i++) {
        const a = ((i + 0.5) / 8) * Math.PI * 2;
        k.box(0xffd98a, 0.2, 0.32, 0.2, [1.6 + Math.sin(a) * 0.5, 2.68, 1.12 + Math.cos(a) * 0.5], [0, a, 0]);
      }
      k.drum(0xb5523c, 0.8, 1.25, [1.6, 3.12, 1.12], 8, 0.02);
      k.box(GOLD, 0.05, 0.3, 0.05, [1.6, 4.3, 1.12]);
      k.chimney(RUBBLE, 0.6, [-1.2, 2.9, -0.7], 0.36);
    },
  },
  {
    id: 'alpine-stone-manor',
    name: 'Stone manor',
    size: 'large',
    footprint: [5, 4],
    note: 'Grey fieldstone, white corner blocks, steep hipped slate roof with dormers',
    draw(k) {
      apron(k, 5, 4);
      const body = k.box(0xb9bcbf, 3.9, 1.9, 2.8, [-0.1, 0.14, -0.1]);
      k.band(body, WHITE, 0.92, 0.08);
      k.band(body, WHITE, 1.8, 0.12, 0.08);
      for (const x of [-1, 1]) for (const z of [-1, 1]) for (let i = 0; i < 4; i++) k.box(WHITE, i % 2 ? 0.3 : 0.4, 0.2, i % 2 ? 0.4 : 0.3, [-0.1 + x * 1.83, 0.24 + i * 0.44, -0.1 + z * 1.28]);
      for (const side of ['+z', '-z', 'x'] as const) {
        k.on(body, side, (w) => k.windows(w - 0.5, w > 3 ? 5 : 3, 2, 0.32, 0.48, { y: 0.5, dy: 0.86, frame: WHITE, litOfFour: 3, skip: (c, r) => side === '+z' && c === 2 && r === 0 }));
      }
      k.hip(0x73839a, 3.9, 2.8, 1.35, [-0.1, 2.04, -0.1], 0.16);
      for (const z of [-1, 1]) {
        for (const x of [-0.9, 0.7]) {
          const dormer = k.box(0xb9bcbf, 0.56, 0.62, 0.8, [x, 2.12, -0.1 + z * 1.02]);
          k.gable(0.9, 0.56, 0.3, [x, 2.74, -0.1 + z * 1.02], { wall: WHITE, roof: 0x73839a, axis: 'z', eave: 0.08, over: 0.05, thick: 0.08 });
          k.on(dormer, z > 0 ? '+z' : '-z', () => k.pane(0.28, 0.34, 0, 0.36, { lit: true, frame: WHITE }));
        }
      }
      k.on(body, '+z', () => {
        k.box(WHITE, 1.1, 0.1, 0.5, [0, 0.86, 0.25]);
        for (const x of [-0.45, 0.45]) k.drum(WHITE, 0.07, 0.86, [x, 0, 0.42], 6);
        k.door(0.5, 0.7, 0, RED, WHITE, false);
      });
      for (const x of [-1.6, 1.4]) k.chimney(RUBBLE, 0.95, [x, 2.4, -0.1], 0.42);
    },
  },
  {
    id: 'alpine-village-church',
    name: 'Village church',
    size: 'large',
    landmark: true,
    footprint: [6, 3],
    note: 'Baroque white nave, clock tower and green onion dome',
    draw(k) {
      apron(k, 6, 3);
      const nave = k.box(WHITE, 3.5, 1.6, 2, [-0.6, 0.14, 0]);
      k.band(nave, 0xf7c363, 0, 0.2, 0.03);
      k.gable(3.5, 2, 1.25, [-0.6, 1.74, 0], { wall: WHITE, roof: 0xb5523c, eave: 0.18, over: 0.06, thick: 0.15 });
      k.drum(WHITE, 0.8, 1.5, [-2, 0.14, 0], 8);
      k.drum(0xb5523c, 0.92, 0.8, [-2, 1.64, 0], 8, 0.05);
      k.on(nave, 'z', (w) => {
        k.windows(w, 4, 1, 0.34, 0.66, { y: 0.8, lit: true, frame: 0xf7c363, arched: true });
        for (let i = 0; i < 5; i++) k.taper(WHITE, [0.16, 0.4], [0.16, 0.1], 1.2, [(i / 4 - 0.5) * (w - 0.16), 0, 0.06]);
      });
      const tower = k.box(WHITE, 1.25, 3.3, 1.25, [1.75, 0.14, 0]);
      for (const y of [1.6, 2.4]) k.band(tower, 0xf7c363, y, 0.09, 0.05);
      k.band(tower, WHITE, 3.22, 0.14, 0.12);
      k.on(tower, 'all', () => {
        k.pane(0.6, 0.6, 0, 2, { color: 0x1f2b3a, frame: GOLD });
        k.box(GOLD, 0.05, 0.24, 0.03, [0, 2, 0.05]);
        k.box(GOLD, 0.17, 0.05, 0.03, [0.08, 1.98, 0.05]);
        k.pane(0.36, 0.34, 0, 2.76, { color: 0x3a2b24, frame: 0xf7c363, arched: true });
      });
      k.on(tower, '+x', () => k.door(0.56, 0.74, 0, DOOR, GOLD, true));
      onion(k, 0.66, 1.5, [1.75, 3.5, 0]);
      k.cross(GOLD, 0.5, [1.75, 4.9, 0]);
    },
  },
  {
    id: 'alpine-fire-station',
    name: 'Fire station',
    size: 'large',
    landmark: true,
    footprint: [5, 4],
    note: 'Two red engine doors, a hose-drying tower with a siren, and an engine outside',
    draw(k) {
      apron(k, 5, 4);
      const hall = k.box(WHITE, 3.1, 1.5, 2.5, [0.55, 0.14, -0.5]);
      k.band(hall, RED, 1.24, 0.26, 0.04);
      k.gable(3.1, 2.5, 0.9, [0.55, 1.64, -0.5], { wall: TIMBER, roof: BEAM, eave: 0.2, over: 0.2, thick: 0.16 });
      k.on(hall, '+z', () => {
        for (const x of [-0.78, 0.78]) {
          k.pane(1.16, 0.96, x, 0.5, { color: 0xd6392a, frame: 0x3a3f46 });
          for (const y of [0.34, 0.62]) k.pane(0.9, 0.12, x, y + 0.1, { color: 0xf5e9cf });
        }
      });
      k.on(hall, '+x', (w) => k.windows(w, 3, 1, 0.4, 0.5, { y: 0.66, ...LIT }));
      k.on(hall, '-z', (w) => k.windows(w, 4, 1, 0.4, 0.5, { y: 0.66, ...LIT }));
      const tower = k.box(0xe25a42, 1.15, 3.2, 1.15, [-1.6, 0.14, -0.9]);
      k.band(tower, WHITE, 1.5, 0.1);
      k.band(tower, WHITE, 2.4, 0.1);
      k.on(tower, 'all', () => {
        k.pane(0.2, 0.7, 0, 1, { lit: true, frame: WHITE });
        k.windows(1.1, 2, 1, 0.3, 0.4, { y: 2.8, color: 0x3a2b24, frame: WHITE });
      });
      k.hip(BEAM, 1.15, 1.15, 0.7, [-1.6, 3.34, -0.9], 0.2);
      k.drum(0xf2c230, 0.16, 0.24, [-1.6, 4.08, -0.9], 8, 0.24);
      const [x, z] = [-1.35, 1];
      k.box(0x20242a, 1.7, 0.16, 0.66, [x, 0.16, z]);
      k.box(0xd6392a, 1.8, 0.44, 0.68, [x, 0.3, z]);
      k.box(0x2c3947, 0.36, 0.24, 0.7, [x + 0.62, 0.62, z]);
      k.box(0xd6392a, 0.5, 0.06, 0.7, [x + 0.62, 0.86, z]);
      k.box(0xe4e6e6, 1.5, 0.07, 0.24, [x - 0.1, 0.8, z], [0, 0, 0.05]);
    },
  },
  {
    id: 'alpine-cable-car',
    name: 'Cable car station',
    size: 'large',
    landmark: true,
    footprint: [6, 4],
    note: 'Open-ended concrete hall with a bullwheel, a mast and a red cabin about to leave',
    draw(k) {
      apron(k, 6, 4);
      const base = k.box(0xa3a8ab, 3.7, 1.1, 3, [-0.95, 0.14, 0]);
      k.on(base, 'z', (w) => {
        k.windows(w, 4, 1, 0.6, 0.5, { y: 0.56, ...LIT });
      });
      k.on(base, '-x', () => k.door(0.9, 0.8, 0, RED, WHITE));
      const hall = k.box(TIMBER, 2.4, 1.3, 2.9, [-1.55, 1.24, 0]);
      k.on(hall, 'z', (w) => k.windows(w, 3, 1, 0.56, 0.6, { y: 0.7, ...LIT }));
      k.on(hall, '+x', () => k.pane(2.4, 1.1, 0, 0.6, { color: 0x2b2f36, frame: GOLD }));
      for (const z of [-1.37, 1.37]) k.box(0x7e868c, 1.3, 1.5, 0.2, [0.25, 1.24, z]);
      k.shell(0xd6392a, [[-1.75, 0.1], [1.75, 0.6]], 0.2, 4, [-0.85, 2.5, 0]);
      k.drum(0x3a424d, 0.75, 0.14, [-0.1, 2.12, 0], 12);
      k.drum(GOLD, 0.24, 0.22, [-0.1, 2.08, 0], 8);
      k.taper(0x7e868c, [0.5, 0.5], [0.24, 0.24], 3.1, [2.35, 0.14, 0]);
      k.box(0x7e868c, 0.24, 0.16, 2, [2.35, 3.2, 0]);
      for (const z of [-0.75, 0.75]) k.box(0x20242a, 3, 0.05, 0.05, [1.15, 2.7, z], [0, 0, 0.36]);
      const cabin = k.box(0xd6392a, 1, 0.75, 0.8, [1.25, 1.6, 0.75]);
      k.on(cabin, 'all', (w) => k.pane(w - 0.16, 0.34, 0, 0.46, { lit: true, frame: WHITE }));
      k.box(WHITE, 1.06, 0.08, 0.86, [1.25, 2.35, 0.75]);
      k.box(0x3a424d, 0.07, 0.4, 0.07, [1.25, 2.4, 0.75]);
    },
  },
];

const BLOCK: BuildingDesign[] = [
  {
    id: 'alpine-stepped-flats',
    name: 'Stepped chalet flats',
    size: 'block',
    footprint: [6, 6],
    note: 'Two offset gabled wings joined by a glazed stair, balconies on every floor',
    draw(k) {
      apron(k, 6, 6);
      for (const { x, z, h } of [{ x: 0.3, z: 1.35, h: 2.1 }, { x: -0.3, z: -1.35, h: 2.8 }]) {
        k.on(k.box(WHITE, 4.6, 0.8, 2.4, [x, 0.14, z]), 'all', (w) => k.windows(w, w > 3 ? 5 : 3, 1, 0.42, 0.4, { y: 0.44, ...LIT }));
        const body = k.box(TIMBER, 4.7, h, 2.5, [x, 0.94, z]);
        const rows = h > 2.5 ? 4 : 3;
        k.gable(4.7, 2.5, 1.1, [x, 0.94 + h, z], { wall: DARK_TIMBER, roof: BEAM, eave: 0.08, over: 0.3, thick: 0.18 });
        k.on(body, '+x', (w) => {
          for (let i = 0; i < rows; i++) flowerBalcony(k, 2.1, 0.02 + i * 0.68, 0, 0.29);
          k.windows(w, 3, rows, 0.36, 0.38, { y: 0.4, dy: 0.68, ...LIT, litOfFour: 3 });
        });
        k.on(body, 'z', (w) => k.windows(w, 6, rows, 0.36, 0.36, { y: 0.4, dy: 0.68, ...LIT, litOfFour: 3 }));
        k.on(body, '-x', (w) => k.windows(w, 3, rows, 0.36, 0.36, { y: 0.4, dy: 0.68, ...LIT, litOfFour: 2 }));
        k.chimney(WHITE, 0.8, [x - 1.2, 1.6 + h, z + 0.4], 0.38);
      }
      k.car(0xb8402f, [2.05, 0.14, -2.1], 1);
    },
  },
  {
    id: 'alpine-courtyard-farm',
    name: 'Courtyard farm',
    size: 'block',
    footprint: [6, 6],
    note: 'Four wings around a snowy yard, with an arched gateway and a hay cart',
    draw(k) {
      apron(k, 6, 6);
      const house = k.box(WHITE, 5.3, 1.9, 1.55, [0, 0.14, -1.9]);
      k.gable(5.3, 1.55, 1, [0, 2.04, -1.9], { wall: TIMBER, roof: 0xb5523c, eave: 0.14, over: 0.12 });
      k.on(house, 'all', (w) => { const n = w > 3 ? 6 : 2; for (let i = 0; i < n; i++) for (const y of [0.5, 1.35]) shuttered(k, (i - (n - 1) / 2) * (w / n), y, GREEN); });
      for (const s of [-1, 1]) {
        const wing = k.box(s > 0 ? DARK_TIMBER : TIMBER, 1.4, 1.3, 2.5, [s * 1.93, 0.14, 0.12]);
        k.band(wing, RUBBLE, 0, 0.4, 0.03);
        k.gable(2.5, 1.4, 0.85, [s * 1.93, 1.44, 0.12], { wall: TIMBER, roof: BEAM, axis: 'z', eave: 0.14, over: 0 });
        k.on(wing, 'x', (w) => k.windows(w, 3, 1, 0.42, 0.44, { y: 0.8, ...LIT, litOfFour: 2, color: 0x3a2417 }));
      }
      const front = k.box(WHITE, 5.3, 1.3, 1.35, [0, 0.14, 1.95]);
      k.gable(5.3, 1.35, 0.85, [0, 1.44, 1.95], { wall: TIMBER, roof: BEAM, eave: 0.14, over: 0.12 });
      const gate = k.box(WHITE, 1.5, 1.9, 1.5, [0, 0.14, 1.95]);
      k.gable(1.5, 1.5, 0.74, [0, 2.04, 1.95], { wall: WHITE, roof: 0xb5523c, axis: 'z', eave: 0.12, over: 0.12 });
      k.on(gate, 'z', () => {
        k.door(0.8, 0.8, 0, 0x3a2417, 0xf7c363, true);
        k.pane(0.4, 0.3, 0, 1.62, LIT);
      });
      k.on(front, '+z', () => { for (const x of [-2.1, -1.35, 1.35, 2.1]) shuttered(k, x, 0.66, RED); });
      k.on(front, 'x', () => k.pane(0.4, 0.4, 0, 0.7, LIT));
      k.drum(RUBBLE, 0.36, 0.3, [0.4, 0.14, 0], 8);
      k.box(0xe0b85a, 0.9, 0.5, 0.6, [-0.5, 0.3, 0.4]);
      for (const x of [-0.75, -0.25]) for (const z of [0.09, 0.71]) k.pipe(BEAM, 0.17, 0.08, [x, 0.3, z], 'z', 8);
      for (const x of [-1.4, 1.2]) k.chimney(WHITE, 0.8, [x, 2.6, -1.7], 0.36);
    },
  },
  {
    id: 'alpine-cross-gable',
    name: 'Cross-gabled apartments',
    size: 'block',
    footprint: [6, 5],
    note: 'Four rose-plaster floors, a gable on each side and white window surrounds',
    draw(k) {
      apron(k, 6, 5);
      const body = k.box(0xf0ae94, 4.9, 2.9, 3.6, [0, 0.14, 0]);
      const cross = k.box(0xffc2a8, 2, 2.9, 4.2, [0, 0.14, 0]);
      for (const b of [body, cross]) {
        k.band(b, 0xb9b3a6, 0, 0.72, 0.03);
        k.band(b, WHITE, 2.8, 0.12, 0.06);
      }
      k.gable(4.9, 3.6, 1.35, [0, 3.04, 0], { wall: 0xf0ae94, roof: 0x806860, eave: 0.1, over: 0.15, thick: 0.16 });
      k.gable(4.2, 2, 1.25, [0, 3.04, 0], { wall: 0xffc2a8, roof: 0x806860, axis: 'z', eave: 0.14, over: 0.15, thick: 0.16 });
      const look = { y: 0.4, dy: 0.76, lit: true, frame: WHITE, litOfFour: 3 } as const;
      k.on(body, 'z', () => { for (const x of [-1.72, 1.72]) k.windows(1.4, 2, 4, 0.32, 0.42, { ...look, x }); });
      k.on(body, 'x', (w) => {
        k.windows(w, 4, 4, 0.34, 0.42, look);
        k.windows(1.2, 2, 1, 0.3, 0.36, { ...look, y: 3.3 });
        for (let i = 1; i < 4; i++) k.balcony(WHITE, 0x3a424d, 1.5, 0.34, 0, i * 0.76 - 0.08, 0.26);
      });
      k.on(cross, 'z', () => {
        k.windows(2, 3, 3, 0.36, 0.44, { ...look, y: 1.16, skip: (c, r) => c === 1 && r === 0 });
        k.door(0.6, 0.62, 0, DOOR, WHITE, true);
        k.pane(0.4, 0.4, 0, 3.4, { lit: true, frame: WHITE, arched: true });
      });
      for (const x of [-1.6, 1.6]) k.chimney(0xb9b3a6, 0.9, [x, 3.7, -0.55], 0.42);
    },
  },
  {
    id: 'alpine-arcade-houses',
    name: 'Arcade houses',
    size: 'block',
    footprint: [7, 5],
    note: 'Old-town row over a covered walk; every front has its own colour and gable',
    draw(k) {
      apron(k, 7, 5);
      const fronts = [
        { x: -2.4, w: 1.6, color: 0xa3d1b0, h: 2.7 },
        { x: -0.78, w: 1.64, color: 0xf7c363, h: 3.2 },
        { x: 0.86, w: 1.64, color: 0xf0a08a, h: 2.6 },
        { x: 2.46, w: 1.56, color: 0xeadcc0, h: 3 },
      ];
      fronts.forEach(({ x, w, color, h }, i) => {
        const roof = i % 2 ? 0xb5523c : BEAM;
        const body = k.box(color, w, h, 3.8, [x, 0.14, -0.2]);
        k.gable(3.8, w, 1.05, [x, 0.14 + h, -0.2], { wall: color, roof, axis: 'z', eave: 0.01, over: 0.12, thick: 0.15 });
        k.on(body, 'z', () => {
          k.windows(w, 2, 3, 0.32, 0.4, { y: 1.3, dy: 0.7, lit: true, frame: WHITE, litOfFour: 3 });
          k.pane(0.3, 0.32, 0, h + 0.4, { lit: true, frame: WHITE });
        });
        k.on(body, '+z', () => {
          k.arcade(color, 0x2e2a2c, w, 2, 0.9, 0.5);
          k.box(roof, w, 0.08, 0.56, [0, 0.9, 0.28]);
        });
        k.on(body, '-z', () => k.door(0.4, 0.6, 0, DOOR, WHITE));
        if (i === 0 || i === 3) k.on(body, i ? '+x' : '-x', (d) => k.windows(d, 5, 3, 0.32, 0.4, { y: 0.6, dy: 0.8, lit: true, frame: WHITE, litOfFour: 2 }));
        k.chimney(RUBBLE, 0.6, [x + 0.3, h + 0.7, -1], 0.3);
      });
      const oriel = k.box(WHITE, 0.7, 1.2, 0.4, [-0.78, 1.42, 1.85]);
      k.on(oriel, '+z', () => k.windows(0.7, 2, 2, 0.24, 0.36, { y: 0.32, dy: 0.56, lit: true, frame: GOLD }));
      k.taper(COPPER, [0.8, 0.5], [0.1, 0.1], 0.5, [-0.78, 2.62, 1.85]);
    },
  },
  {
    id: 'alpine-ski-flats',
    name: 'Ski resort flats',
    size: 'block',
    footprint: [7, 5],
    note: 'Seventies resort slab: raked concrete ends, timber balconies, opposed roof slopes',
    draw(k) {
      apron(k, 7, 5);
      const halves = [
        { x: -1.55, h: 3.9, dir: 1 },
        { x: 1.55, h: 3.1, dir: -1 },
      ];
      for (const { x, h, dir } of halves) {
        const body = k.box(0xe2dbcb, 3, h, 3, [x, 0.14, -0.35]);
        const line = [[-1.5, 0], [1.5, 0], [dir > 0 ? -1.5 : 1.5, 0.95]] as const;
        k.extrude(TIMBER, line, 3, [x, 0.14 + h, -0.35], 'z');
        k.shell(BEAM, dir > 0 ? [[-1.6, 0.97], [1.52, -0.016]] : [[-1.52, -0.016], [1.6, 0.97]], 0.18, 3.5, [x, 0.14 + h, -0.35], 'z');
        const rows = Math.round(h / 0.78);
        k.on(body, 'z', (w) => {
          for (let i = 0; i < rows; i++) {
            if (i) k.balcony(0xe2dbcb, i % 2 ? TIMBER : 0xd8702f, w - 0.2, 0.44, 0, i * 0.76, 0.3);
            k.windows(w, 3, 1, 0.6, 0.46, { y: 0.44 + i * 0.76, ...LIT, litOfFour: 3 });
          }
        });
        for (const s of [-1, 1]) k.box(0xaaa498, 0.14, h, 3.9, [x + s * 1.47, 0.14, -0.35]);
        k.on(body, 'x', (w) => k.windows(w, 2, rows, 0.4, 0.4, { y: 0.5, dy: 0.76, ...LIT, litOfFour: 2 }));
      }
      const lobby = k.box(TIMBER, 2.6, 0.8, 0.9, [0, 0.14, 1.75]);
      k.on(lobby, '+z', () => { k.windows(2.6, 4, 1, 0.5, 0.5, { y: 0.42, ...LIT }); });
      k.box(BEAM, 2.9, 0.12, 1.1, [0, 0.94, 1.75]);
      k.car(0x4f9fd0, [2.35, 0.14, 2]);
      k.car(0xf2c230, [-2.35, 0.14, 2]);
    },
  },
  {
    id: 'alpine-parish-church',
    name: 'Parish church',
    size: 'block',
    landmark: true,
    footprint: [7, 5],
    note: 'Gothic stone church with transepts, buttresses and a needle spire',
    draw(k) {
      apron(k, 7, 5);
      const stone = 0xd2cec4;
      const nave = k.box(stone, 4.7, 2.1, 2.1, [-0.75, 0.14, 0]);
      const cross = k.box(stone, 1.7, 2.1, 4.4, [-1.35, 0.14, 0]);
      k.gable(4.7, 2.1, 1.6, [-0.75, 2.24, 0], { wall: stone, roof: 0x73839a, eave: 0.12, over: 0.06, thick: 0.15 });
      k.gable(4.4, 1.7, 1.45, [-1.35, 2.24, 0], { wall: stone, roof: 0x73839a, axis: 'z', eave: 0.12, over: 0.06, thick: 0.15 });
      for (const b of [nave, cross]) k.band(b, 0x8b8f96, 0, 0.26, 0.05);
      k.on(nave, 'z', () => {
        for (const x of [0.75, 1.55]) k.pane(0.34, 0.9, x, 1, { lit: true, frame: WHITE, arched: true });
        for (const x of [0.35, 1.15, 1.95]) k.taper(0xb8b6ae, [0.18, 0.6], [0.18, 0.12], 1.7, [x, 0, 0.12]);
      });
      k.on(cross, 'z', () => {
        k.pane(0.72, 1.1, 0, 1.15, { lit: true, frame: WHITE, arched: true });
        for (const x of [-0.77, 0.77]) k.taper(0xb8b6ae, [0.2, 0.3], [0.2, 0.1], 1.9, [x, 0, 0.1]);
      });
      k.on(nave, '-x', () => { for (const x of [-0.55, 0, 0.55]) k.pane(0.26, 0.9, x, 1.1, { lit: true, frame: WHITE, arched: true }); });
      const tower = k.box(stone, 1.6, 3.9, 1.6, [2.25, 0.14, 0]);
      for (const y of [1.5, 2.6, 3.8]) k.band(tower, 0xb8b6ae, y, 0.12, 0.07);
      k.on(tower, 'all', () => {
        for (const x of [-0.3, 0.3]) k.pane(0.26, 0.6, x, 3.05, { color: 0x3a2b24, frame: WHITE, arched: true });
        k.pane(0.6, 0.6, 0, 2.08, { color: 0x1f2b3a, frame: GOLD });
        k.box(GOLD, 0.05, 0.24, 0.03, [0, 2.08, 0.05]);
      });
      k.on(tower, '+x', () => {
        k.door(0.7, 0.8, 0, DOOR, WHITE, true);
        k.box(0x8b8f96, 1.1, 0.1, 0.24, [0, -0.02, 0.12]);
      });
      for (const s of [-1, 1]) for (const t of [-1, 1]) k.drum(COPPER, 0.18, 0.7, [2.25 + s * 0.68, 4.1, t * 0.68], 4, 0.01);
      k.drum(COPPER, 0.86, 2.7, [2.25, 4.04, 0], 8, 0.02);
      k.cross(GOLD, 0.45, [2.25, 6.68, 0]);
    },
  },
  {
    id: 'alpine-grand-hotel',
    name: 'Grand hotel',
    size: 'block',
    landmark: true,
    footprint: [7, 6],
    note: 'Belle Époque palace: cream fronts, slate mansard, corner turrets, red awnings',
    draw(k) {
      apron(k, 7, 6);
      const cream = 0xffeec8;
      const slate = 0x6482a0;
      const body = k.box(cream, 5.2, 3.1, 3.8, [0, 0.14, -0.5]);
      k.band(body, 0xc9b78f, 0, 0.86, 0.04);
      k.band(body, WHITE, 0.9, 0.1, 0.08);
      k.band(body, WHITE, 3, 0.14, 0.12);
      k.taper(slate, [5.4, 4], [4.4, 3], 1, [0, 3.26, -0.5]);
      k.box(slate, 4.4, 0.1, 3, [0, 4.26, -0.5]);
      const look = { dy: 0.74, lit: true, frame: WHITE, litOfFour: 3 } as const;
      k.on(body, 'all', (w) => {
        const n = w > 4 ? 7 : 5;
        k.windows(w - 0.8, n, 3, 0.32, 0.48, { ...look, y: 1.3 });
        k.windows(w - 0.8, n - 1, 1, 0.42, 0.5, { ...look, y: 0.45, arched: false });
        for (let i = 0; i < n - 2; i++) {
          k.box(slate, 0.36, 0.52, 0.4, [(i - (n - 3) / 2) * ((w - 0.8) / n), 3.24, -0.1]);
          k.pane(0.26, 0.38, (i - (n - 3) / 2) * ((w - 0.8) / n), 3.52, { lit: true });
        }
      });
      k.within([0, 0, 0], 0, () => {
        for (const x of [-2.6, 2.6]) for (const z of [-2.2, 1.35]) {
          k.drum(cream, 0.62, 3.6, [x, 0.14, z], 8);
          for (const y of [1, 3.6]) k.drum(WHITE, 0.7, 0.12, [x, y, z], 8);
          for (let i = 0; i < 8; i++) {
            const a = (i / 8) * Math.PI * 2 + Math.PI / 8;
            for (const y of [1.3, 2.2, 3]) k.box(0xffd98a, 0.2, 0.36, 0.08, [x + Math.sin(a) * 0.56, y, z + Math.cos(a) * 0.56], [0, a, 0]);
          }
          k.lathe(slate, [[0.76, 0], [0.7, 0.4], [0.4, 0.95], [0.1, 1.3], [0, 1.7]], [x, 3.72, z], 8);
          k.box(GOLD, 0.05, 0.4, 0.05, [x, 5.3, z]);
        }
      });
      k.on(body, '+z', () => {
        const porch = k.box(WHITE, 1.9, 0.12, 0.9, [0, 0.88, 0.45]);
        for (const x of [-0.85, -0.3, 0.3, 0.85]) k.drum(WHITE, 0.07, 0.88, [x, 0, 0.8], 6);
        k.door(0.8, 0.72, 0, 0x8a2a20, GOLD);
        for (const x of [-1.55, 1.55]) k.awning(0xd6392a, 0.9, 0.4, x, 0.84);
        k.box(GOLD, 1.7, 0.34, 0.08, [0, porch.y + 0.1, 0.88]);
      });
      k.box(0xd6392a, 0.7, 0.02, 0.9, [0, 0.14, 2.4]);
      for (const x of [-1.5, 1.5]) k.bush(0x3f6b4a, 0.26, [x, 0.14, 2.4]);
    },
  },
  {
    id: 'alpine-town-hall',
    name: 'Town hall',
    size: 'block',
    landmark: true,
    footprint: [6, 6],
    note: 'Red sandstone with stair-step gables, an arcade and a tall clock tower',
    draw(k) {
      apron(k, 6, 6);
      const red = 0xd9755a;
      const body = k.box(red, 3.6, 2.4, 4.2, [-0.6, 0.14, -0.3]);
      k.band(body, WHITE, 1.02, 0.1);
      k.band(body, WHITE, 2.32, 0.1);
      k.gable(4, 3.6, 1.7, [-0.6, 2.54, -0.3], { wall: red, roof: GREEN, axis: 'z', eave: 0.1, over: 0, thick: 0.14 });
      for (const z of [-2.35, 1.75]) {
        for (let i = 0; i < 5; i++) k.box(red, 3.66 - i * 0.74, 0.42, 0.22, [-0.6, 2.54 + i * 0.38, z]);
        for (let i = 0; i < 5; i++) for (const s of [-1, 1]) k.box(WHITE, 0.4, 0.06, 0.28, [-0.6 + s * (1.65 - i * 0.37), 2.96 + i * 0.38, z]);
      }
      const look = { lit: true, frame: WHITE } as const;
      k.on(body, 'z', (w) => {
        k.windows(w, 4, 1, 0.4, 0.62, { y: 1.62, ...look, arched: true });
        k.within([0, 0, 0.06], 0, () => { for (const x of [-0.5, 0.5]) k.pane(0.34, 0.5, x, 2.9, look); });
      });
      k.on(body, '+z', () => k.arcade(0xc27a62, 0x2e2a2c, 3.6, 4, 1, 0.6));
      k.on(body, '-x', (w) => { k.windows(w, 5, 2, 0.4, 0.5, { y: 0.5, dy: 1.1, ...look }); });
      k.on(body, '+x', (w) => { k.windows(w, 5, 2, 0.4, 0.5, { y: 0.5, dy: 1.1, ...look }); });
      const tower = k.box(red, 1.5, 4.8, 1.5, [1.95, 0.14, -0.9]);
      for (const y of [1.02, 2.32, 3.4, 4.7]) k.band(tower, WHITE, y, 0.1, 0.06);
      k.on(tower, 'all', () => {
        k.pane(0.3, 0.6, 0, 1.6, look);
        k.pane(0.3, 0.5, 0, 2.86, look);
        k.pane(0.86, 0.86, 0, 4.05, { color: 0xf6f1e0, frame: GOLD });
        k.box(0x20242a, 0.07, 0.36, 0.03, [0, 4.03, 0.06]);
        k.box(0x20242a, 0.28, 0.07, 0.03, [0.12, 4.01, 0.06]);
      });
      k.on(tower, '+x', () => k.door(0.5, 0.62, 0, DOOR, WHITE, true));
      k.taper(GREEN, [1.8, 1.8], [0.7, 0.7], 0.6, [1.95, 4.94, -0.9]);
      k.box(WHITE, 0.6, 0.4, 0.6, [1.95, 5.54, -0.9]);
      k.drum(GREEN, 0.55, 0.9, [1.95, 5.94, -0.9], 4, 0.02);
      k.drum(RUBBLE, 0.6, 0.24, [1.95, 0.14, 1.6], 10);
      k.drum(0x5fb6d6, 0.5, 0.03, [1.95, 0.38, 1.6], 10);
      k.drum(RUBBLE, 0.12, 0.7, [1.95, 0.3, 1.6], 6);
    },
  },
];

export const ALPINE_DESIGNS: readonly BuildingDesign[] = [...SMALL, ...LARGE, ...BLOCK];
