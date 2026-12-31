import { FT, random, spread, type DecorDesign, type Sketch } from './sketch';

const CONCRETE = 0x9aa0a6;
const CONCRETE_DARK = 0x6f757c;
const ASPHALT = 0x45494e;
const RUST = 0x8b4a30;
const STEEL = 0x7c8791;
const STEEL_DARK = 0x485058;
const YELLOW = 0xdcae30;
const RED = 0xa93c32;
const BLUE = 0x355c82;
const TEAL = 0x377278;
const WOOD = 0x997854;
const WOOD_DARK = 0x6d5238;
const WEED = 0x627c44;
const GREEN_BIN = 0x3b6142;

function container(s: Sketch, color: number, ribs: number): void {
  s.patch(0x55595e, [1.5, 0.72], [0, 0], 0.42, 0.55, 11, 0.2);
  s.box(color, 2.35, 0.96, 0.96, [0, 0.02, 0]);
  s.box(STEEL_DARK, 2.38, 0.07, 0.99, [0, 0, 0]);
  s.box(color, 2.38, 0.06, 0.99, [0, 0.95, 0]);
  for (let i = -4; i <= 4; i++) {
    s.box(ribs, 0.07, 0.86, 1.0, [i * 0.24, 0.07, 0]);
  }
  for (const z of [-0.26, 0.26]) {
    s.box(STEEL, 0.04, 0.84, 0.05, [1.18, 0.08, z]);
  }
}

function barrel(s: Sketch, color: number, x: number, z: number): void {
  s.drum(color, 0.22, 0.62, [x, 0, z], 9);
  for (const y of [0.18, 0.44]) s.drum(STEEL_DARK, 0.232, 0.035, [x, y, z], 9);
  s.drum(STEEL_DARK, 0.19, 0.02, [x, 0.62, z], 8);
}

function industrialLamp(s: Sketch): void {
  s.drum(CONCRETE_DARK, 0.2, 0.24, [0, 0, 0], 8, 0.16);
  s.drum(STEEL_DARK, 0.065, 2.15, [0, 0.22, 0], 6, 0.045);
  s.plank(STEEL_DARK, [0, 2.3, 0], [0.55, 2.46, 0], 0.07, 0.06);
  s.box(STEEL, 0.34, 0.1, 0.2, [0.58, 2.42, 0]);
  s.box(0xffe09c, 0.26, 0.05, 0.15, [0.58, 2.39, 0]);
  s.parts[s.parts.length - 1].glow = 2;
}

export const INDUSTRIAL_DECOR: readonly DecorDesign[] = [
  {
    id: 'ind-oil-stain',
    family: 'ind-ground',
    name: 'Oil stain patch',
    layer: 'ground',
    halfSize: [2.8, 2.2],
    near: ['open', 'road', 'house'],
    weight: 1.1,
    draw(s) {
      s.patch(0x52565c, [2.6, 2.0], [0, 0], 0.55, 0.42, 19, 0.4);
      s.patch(0x3a3d42, [1.3, 1.0], [0.35, -0.2], 0.62, 0.35, 23, 0.45);
      s.patch(0x6e6a62, [1.1, 0.8], [-0.9, 0.45], 0.45, 0.3, 29, 0.35);
    },
  },
  {
    id: 'ind-concrete-cracks',
    family: 'ind-ground',
    name: 'Cracked concrete slab',
    layer: 'ground',
    halfSize: [3.2, 2.6],
    near: ['open', 'road', 'house'],
    weight: 1.2,
    draw(s) {
      s.patch(0x7c8187, [3.0, 2.4], [0, 0], 0.65, 0.48, 31, 0.3);
      s.cracks(
        0x3e4246,
        [
          [-2.1, -0.9, -0.8, -0.2],
          [-0.8, -0.2, 0.6, 0.5],
          [0.6, 0.5, 1.9, 0.1],
          [-0.8, -0.2, -0.3, 1.2],
          [0.6, 0.5, 1.1, -1.1],
        ],
        0.04,
        0.78
      );
      spread(8, 1.9, 37).forEach(([x, z], i) => {
        if (random(i + 41) > 0.45) s.tuft(WEED, 2.8 * FT, [x, 0, z], 4, i + 17);
      });
    },
  },
  {
    id: 'ind-asphalt-wear',
    family: 'ind-ground',
    name: 'Asphalt tire wear',
    layer: 'ground',
    halfSize: [3.4, 2.0],
    near: ['open', 'road', 'water'],
    weight: 0.95,
    turn: 'road',
    draw(s) {
      s.patch(ASPHALT, [3.0, 1.6], [0, 0], 0.42, 0.35, 53, 0.35);
      s.track(0x36393e, [[-2.6, -0.45], [-0.9, -0.35], [1.0, -0.45], [2.6, -0.38]], 0.38, 0.65);
      s.track(0x36393e, [[-2.6, 0.45], [-0.9, 0.52], [1.0, 0.42], [2.6, 0.48]], 0.38, 0.65);
    },
  },
  {
    id: 'ind-container-red',
    family: 'ind-container',
    name: 'Red shipping container',
    layer: 'low',
    halfSize: [1.55, 0.85],
    near: ['open', 'road', 'water', 'house'],
    favours: ['water', 'road'],
    weight: 0.65,
    turn: 'road',
    draw(s) {
      container(s, RED, 0x8f3028);
    },
  },
  {
    id: 'ind-container-blue',
    family: 'ind-container',
    name: 'Blue shipping container',
    layer: 'low',
    halfSize: [1.55, 0.85],
    near: ['open', 'road', 'water', 'house'],
    favours: ['water', 'road'],
    weight: 0.65,
    turn: 'road',
    draw(s) {
      container(s, BLUE, 0x2b4b6b);
    },
  },
  {
    id: 'ind-container-teal',
    family: 'ind-container',
    name: 'Teal shipping container',
    layer: 'low',
    halfSize: [1.55, 0.85],
    near: ['open', 'water', 'house'],
    weight: 0.55,
    draw(s) {
      container(s, TEAL, 0x29595e);
    },
  },
  {
    id: 'ind-pallet-stack',
    family: 'ind-crates',
    name: 'Crate and pallet stack',
    layer: 'low',
    halfSize: [1.35, 1.15],
    near: ['open', 'house', 'road', 'water'],
    weight: 0.9,
    draw(s) {
      s.patch(0x63676c, [1.25, 1.0], [0, 0], 0.4, 0.5, 61, 0.3);
      s.box(WOOD_DARK, 1.1, 0.12, 0.9, [-0.25, 0, 0]);
      s.box(WOOD, 0.62, 0.54, 0.62, [-0.38, 0.12, -0.08]);
      s.box(0xb28f66, 0.42, 0.42, 0.42, [0.22, 0.12, 0.12], [0, 0.28, 0]);
      s.box(WOOD, 0.46, 0.38, 0.46, [-0.32, 0.66, -0.06], [0, -0.18, 0]);
      s.box(WOOD_DARK, 0.72, 0.1, 0.66, [0.6, 0, -0.25], [0, 0.22, 0]);
    },
  },
  {
    id: 'ind-oil-drums',
    family: 'ind-drums',
    name: 'Steel oil drums',
    layer: 'low',
    halfSize: [1.05, 1.05],
    near: ['open', 'house', 'road', 'water'],
    weight: 0.95,
    draw(s) {
      s.patch(0x4b4e52, [0.95, 0.9], [0, 0], 0.48, 0.45, 71, 0.35);
      barrel(s, BLUE, -0.26, -0.2);
      barrel(s, RED, 0.28, -0.14);
      barrel(s, YELLOW, 0.02, 0.26);
      s.pipe(RUST, 0.21, 0.6, [-0.5, 0.21, 0.3], 'x', 9);
    },
  },
  {
    id: 'ind-cable-spool',
    family: 'ind-spool',
    name: 'Industrial cable spool',
    layer: 'low',
    halfSize: [0.95, 0.95],
    near: ['open', 'road', 'house'],
    weight: 0.75,
    draw(s) {
      s.pipe(WOOD, 0.56, 0.1, [0, 0.56, -0.34], 'z', 10);
      s.pipe(WOOD, 0.56, 0.1, [0, 0.56, 0.34], 'z', 10);
      s.pipe(STEEL_DARK, 0.38, 0.58, [0, 0.56, 0], 'z', 10);
      s.pipe(WOOD_DARK, 0.14, 0.78, [0, 0.56, 0], 'z', 8);
      s.box(WOOD_DARK, 0.18, 0.1, 0.76, [0.46, 0, 0]);
      s.box(WOOD_DARK, 0.18, 0.1, 0.76, [-0.46, 0, 0]);
    },
  },
  {
    id: 'ind-jersey-barrier',
    family: 'ind-barrier',
    name: 'Concrete jersey barrier',
    layer: 'low',
    halfSize: [1.5, 0.6],
    spots: ['corner'],
    near: ['open', 'road'],
    weight: 0.8,
    turn: 'road',
    draw(s) {
      for (const x of [-0.66, 0.66]) {
        s.taper(CONCRETE, [1.18, 0.52], [1.18, 0.28], 0.56, [x, 0, 0]);
        s.box(x < 0 ? YELLOW : RED, 0.38, 0.14, 0.34, [x, 0.36, 0]);
      }
    },
  },
  {
    id: 'ind-streetlamp',
    family: 'ind-lamp',
    name: 'Dock streetlamp',
    layer: 'tall',
    halfSize: [0.85, 0.6],
    spots: ['street', 'corner'],
    near: ['road', 'open'],
    weight: 0.55,
    turn: 'road',
    draw: industrialLamp,
  },
  {
    id: 'ind-bollard',
    family: 'ind-bollard',
    name: 'Harbor bollards',
    layer: 'low',
    halfSize: [1.1, 0.6],
    near: ['water', 'road', 'open'],
    favours: ['water'],
    weight: 0.85,
    draw(s) {
      for (const x of [-0.46, 0.46]) {
        s.box(CONCRETE_DARK, 0.54, 0.12, 0.48, [x, 0, 0]);
        s.drum(YELLOW, 0.16, 0.52, [x, 0.12, 0], 8, 0.14);
        s.drum(STEEL_DARK, 0.2, 0.08, [x, 0.62, 0], 8);
      }
    },
  },
  {
    id: 'ind-dumpster',
    family: 'ind-dumpster',
    name: 'Steel dumpster',
    layer: 'low',
    halfSize: [1.2, 0.9],
    spots: ['building'],
    near: ['house', 'open'],
    weight: 0.7,
    draw(s) {
      s.box(GREEN_BIN, 1.48, 0.78, 0.88, [0, 0.06, 0]);
      s.box(STEEL_DARK, 1.52, 0.08, 0.92, [0, 0.84, 0]);
      s.box(0x2d3338, 1.46, 0.06, 0.44, [0, 0.9, -0.22], [0.12, 0, 0]);
      for (const x of [-0.56, 0.56]) {
        for (const z of [-0.3, 0.3]) s.drum(0x25282c, 0.07, 0.07, [x, 0, z], 6);
      }
    },
  },
  {
    id: 'ind-urban-shrub',
    family: 'ind-shrub',
    name: 'Concrete border shrub',
    layer: 'low',
    halfSize: [1.0, 1.0],
    near: ['open', 'forest', 'road'],
    weight: 0.95,
    draw(s) {
      s.patch(0x666c68, [0.9, 0.8], [0, 0], 0.5, 0.4, 89, 0.4);
      s.lump(WEED, [0.82, 0.5, 0.72], [-0.08, 0, 0.06], 0.4, false);
      s.lump(0x4e6836, [0.56, 0.38, 0.52], [0.24, 0, -0.18], 1.2, false);
      s.tuft(0x78924e, 3.2 * FT, [-0.38, 0, -0.28], 5, 19);
    },
  },
];
