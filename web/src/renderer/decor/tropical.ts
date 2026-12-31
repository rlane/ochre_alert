import { FT, random, spread, type DecorDesign } from './sketch';

const SAND = 0xead49c;
const SAND_LIGHT = 0xf4e4b8;
const CORAL = 0xdcd2be;
const CORAL_SHADE = 0xb8ae9a;
const DRIFTWOOD = 0xa99272;
const WOOD = 0x8d6946;
const WOOD_LIGHT = 0xb89668;
const BAMBOO = 0xc6b06c;
const THATCH = 0xd4b668;
const FERN = 0x4b943a;
const FERN_LIGHT = 0x6cb448;
const HIBISCUS_RED = 0xe2423a;
const HIBISCUS_GOLD = 0xf4c438;
const SHELL = 0xf6ede0;
const SKIFF_BLUE = 0x2e7ea6;
const COCONUT = 0x6c4c2e;
const COCONUT_GREEN = 0x6da638;

export const TROPICAL_DECOR: readonly DecorDesign[] = [
  {
    id: 'trop-sand-patch',
    family: 'trop-sand',
    name: 'Coral sand drift',
    layer: 'ground',
    halfSize: [3.2, 2.5],
    near: ['open', 'water', 'road'],
    weight: 1.2,
    draw(s) {
      s.patch(SAND, [3.0, 2.3], [0, 0], 0.58, 0.45, 13, 0.42);
      s.patch(SAND_LIGHT, [1.6, 1.2], [0.55, -0.28], 0.48, 0.35, 17, 0.35);
      spread(10, 1.8, 21).forEach(([x, z], i) => {
        s.pebble(SHELL, [0.11, 0.06, 0.09], [x, 0, z], i * 0.9);
      });
    },
  },
  {
    id: 'trop-shell-bed',
    family: 'trop-sand',
    name: 'Seashell scatter',
    layer: 'ground',
    halfSize: [2.4, 2.0],
    near: ['open', 'water'],
    favours: ['water'],
    weight: 0.95,
    draw(s) {
      s.patch(SAND_LIGHT, [2.1, 1.7], [0, 0], 0.48, 0.4, 27, 0.4);
      spread(14, 1.5, 31).forEach(([x, z, k], i) => {
        const col = i % 3 === 0 ? 0xf2c8bc : SHELL;
        s.pebble(col, [0.1 + k * 0.07, 0.06, 0.09 + k * 0.05], [x, 0, z], i * 1.1);
      });
    },
  },
  {
    id: 'trop-hibiscus-patch',
    family: 'trop-flora',
    name: 'Tropical hibiscus patch',
    layer: 'ground',
    halfSize: [3.8, 3.0],
    near: ['open', 'forest', 'house'],
    isGrouped: true,
    weight: 1.0,
    draw(s) {
      s.patch(0x4c8a36, [3.5, 2.7], [0, 0], 0.62, 0.45, 39, 0.4);
      s.patch(0x64a43c, [1.9, 1.4], [0.8, 0.4], 0.48, 0.3, 43, 0.38);
      spread(20, 2.5, 47).forEach(([x, z], i) => {
        s.fleck(i % 2 === 0 ? HIBISCUS_RED : HIBISCUS_GOLD, (1.2 + random(i + 51) * 0.7) * FT, [x, 1.2 * FT, z]);
      });
      spread(18, 2.8, 55).forEach(([x, z], i) => s.tuft(FERN_LIGHT, 2.8 * FT, [x, 0, z], 4, i + 6));
    },
  },
  {
    id: 'trop-grass-tufts',
    family: 'trop-flora',
    name: 'Coastal sea oats',
    layer: 'ground',
    halfSize: [2.8, 2.4],
    near: ['open', 'water', 'forest'],
    weight: 1.15,
    draw(s) {
      s.patch(0x7aa444, [2.2, 1.8], [0, 0], 0.38, 0.32, 63, 0.4);
      spread(16, 2.0, 67).forEach(([x, z], i) => {
        s.tuft(i % 3 === 0 ? 0xc2b862 : FERN_LIGHT, (3.6 + random(i + 71) * 1.4) * FT, [x, 0, z], 5, i + 13);
      });
    },
  },
  {
    id: 'trop-coral-outcrop',
    family: 'trop-rock',
    name: 'Coral limestone outcrop',
    layer: 'low',
    halfSize: [1.45, 1.25],
    near: ['open', 'water', 'forest'],
    weight: 0.9,
    draw(s) {
      s.patch(SAND, [1.35, 1.15], [0, 0], 0.46, 0.42, 73, 0.4);
      s.lump(CORAL, [1.1, 0.56, 0.88], [-0.14, 0, 0.08], 0.5);
      s.lump(CORAL_SHADE, [0.76, 0.42, 0.68], [0.48, 0, -0.22], 1.7);
      s.pebble(CORAL, [0.42, 0.24, 0.36], [-0.62, 0, -0.34], 0.9);
      s.tuft(FERN, 3.2 * FT, [0.18, 0, 0.46], 4, 29);
    },
  },
  {
    id: 'trop-driftwood',
    family: 'trop-wood',
    name: 'Weathered driftwood log',
    layer: 'low',
    halfSize: [1.65, 0.75],
    near: ['open', 'water'],
    favours: ['water'],
    weight: 0.75,
    draw(s) {
      s.patch(SAND_LIGHT, [1.5, 0.6], [0, 0], 0.42, 0.4, 83, 0.35);
      s.limb(DRIFTWOOD, [-1.1, 0.16, -0.06], [1.0, 0.18, 0.1], 0.19, 0.13, 8);
      s.limb(DRIFTWOOD, [0.22, 0.18, 0.05], [0.76, 0.38, -0.32], 0.09, 0.05, 6);
      s.tuft(FERN_LIGHT, 2.9 * FT, [-0.55, 0, 0.26], 4, 31);
    },
  },
  {
    id: 'trop-fern-cluster',
    family: 'trop-fern',
    name: 'Tropical fern cluster',
    layer: 'low',
    halfSize: [1.25, 1.25],
    near: ['open', 'forest', 'house'],
    weight: 1.0,
    draw(s) {
      s.patch(0x3e6a2c, [1.05, 1.0], [0, 0], 0.52, 0.4, 91, 0.4);
      for (let i = 0; i < 7; i++) {
        const a = (i / 7) * Math.PI * 2 + 0.2;
        const tipX = Math.cos(a) * 0.85;
        const tipZ = Math.sin(a) * 0.85;
        s.plank(i % 2 ? FERN : FERN_LIGHT, [0, 0.12, 0], [tipX, 0.34, tipZ], 0.2, 0.04);
      }
      s.lump(FERN, [0.58, 0.34, 0.58], [0, 0.02, 0], 0.3, true);
    },
  },
  {
    id: 'trop-beach-umbrella',
    family: 'trop-umbrella',
    name: 'Beach parasol',
    layer: 'low',
    halfSize: [1.3, 1.3],
    near: ['open', 'house', 'water'],
    weight: 0.55,
    draw(s) {
      s.box(0xdcb46a, 1.35, 0.03, 0.86, [0.1, 0, 0.18], [0, 0.22, 0]);
      s.limb(WOOD_LIGHT, [-0.1, 0, -0.1], [-0.04, 1.65, -0.06], 0.04);
      s.parasol([-0.04, 1.48, -0.06], 0.96, 0.38, [0xe2563c, SHELL]);
    },
  },
  {
    id: 'trop-cargo-crates',
    family: 'trop-crates',
    name: 'Island supply crates',
    layer: 'low',
    halfSize: [1.2, 1.0],
    spots: ['building', 'street'],
    near: ['house', 'road', 'open'],
    weight: 0.6,
    draw(s) {
      s.box(WOOD, 0.72, 0.56, 0.62, [-0.26, 0, -0.06], [0, 0.16, 0]);
      s.box(WOOD_LIGHT, 0.48, 0.42, 0.46, [0.36, 0, 0.12], [0, -0.32, 0]);
      s.drum(BAMBOO, 0.22, 0.14, [-0.26, 0.56, -0.06], 9);
    },
  },
  {
    id: 'trop-bamboo-shelter',
    family: 'trop-shelter',
    name: 'Bamboo sun shelter',
    layer: 'tall',
    halfSize: [1.65, 1.35],
    near: ['open', 'house'],
    weight: 0.35,
    most: 10,
    draw(s) {
      s.patch(SAND, [1.5, 1.2], [0, 0], 0.48, 0.45, 97, 0.3);
      for (const x of [-0.95, 0.95]) {
        s.limb(BAMBOO, [x, 0, -0.68], [x, 1.68, -0.68], 0.065);
        s.limb(BAMBOO, [x, 0, 0.68], [x, 1.38, 0.68], 0.065);
      }
      s.box(THATCH, 2.3, 0.14, 1.72, [0, 1.56, 0], [0.22, 0, 0]);
      s.box(0xbca054, 2.32, 0.08, 1.76, [0, 1.66, 0], [0.22, 0, 0]);
    },
  },
  {
    id: 'trop-coconuts',
    family: 'trop-coconut',
    name: 'Coconut cluster',
    layer: 'low',
    halfSize: [0.95, 0.95],
    near: ['open', 'forest', 'water'],
    weight: 0.85,
    draw(s) {
      s.pebble(COCONUT, [0.28, 0.24, 0.26], [-0.18, 0, 0.08], 0.4);
      s.pebble(COCONUT_GREEN, [0.26, 0.22, 0.26], [0.16, 0, -0.06], 1.2);
      s.pebble(COCONUT, [0.24, 0.2, 0.24], [0.02, 0, 0.24], 2.1);
      s.plank(FERN, [-0.55, 0.06, -0.3], [0.58, 0.12, 0.18], 0.18, 0.03);
    },
  },
  {
    id: 'trop-skiff',
    family: 'trop-skiff',
    name: 'Beached wooden skiff',
    layer: 'low',
    halfSize: [1.65, 0.85],
    near: ['water', 'open'],
    favours: ['water'],
    weight: 0.45,
    most: 12,
    draw(s) {
      s.patch(SAND, [1.5, 0.72], [0, 0], 0.48, 0.45, 101, 0.35);
      s.taper(SKIFF_BLUE, [1.9, 0.62], [2.4, 0.86], 0.38, [0, 0, 0]);
      s.box(WOOD_LIGHT, 1.8, 0.08, 0.66, [0, 0.32, 0]);
      for (const x of [-0.45, 0.45]) s.box(WOOD, 0.16, 0.06, 0.74, [x, 0.36, 0]);
      s.plank(WOOD_LIGHT, [-0.85, 0.4, -0.18], [0.85, 0.42, 0.18], 0.08, 0.03);
    },
  },
];
