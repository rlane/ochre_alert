import type { BuildingDesign } from './design';
import type { Body, Kit, Sides, Vec3 } from './kit';

const PAVING = 0xc9ad83;
const ASPHALT = 0x77736e;
const MUD = 0xf0c98e;
const SAND = 0xf7dfb0;
const LIME = 0xfff3da;
const CLAY = 0xd9925c;
const DECK = 0xd9bb88;
const CONCRETE = 0xd3c8b6;
const WOOD = 0x9c683e;
const DARK = 0x54402f;
const TEAL = 0x45b3b0;
const BLUE = 0x4a90d0;
const GOLD = 0xf7c948;
const RED = 0xe0553f;
const GREEN = 0x4f9a5a;
const STEEL = 0x8d979f;
const SKY_GLASS = 0x4f8fb0;
const DEEP_GLASS = 0x355f7c;
const POOL = 0x55cdee;

function apron(k: Kit, w: number, d: number, color = PAVING): void {
  k.box(color, w - 0.2, 0.12, d - 0.2);
}

/** Flat roof with a low wall, and the ends of roof beams below it. */
function flatRoof(k: Kit, body: Body, wall: number, beams = false, h = 0.2): void {
  k.parapet(body, wall, DECK, h, 0.13);
  if (!beams) return;
  k.on(body, 'all', (w) => {
    for (let i = 0; i < Math.round(w / 0.4); i++) k.box(WOOD, 0.08, 0.08, 0.18, [(i + 0.5) * 0.4 - Math.round(w / 0.4) * 0.2, body.h - 0.24, 0.06]);
  });
}

/** Turreted corners, as on mud-brick towers. */
function merlons(k: Kit, body: Body, color: number, size = 0.18): void {
  const y = body.y + body.h;
  for (const [n, along] of [[body.w, true], [body.d, false]] as const) {
    const count = Math.max(2, Math.round(n / (size * 2.4)));
    for (let i = 0; i < count; i++) {
      const o = (i / (count - 1) - 0.5) * (n - size);
      for (const s of [-1, 1]) {
        const at: Vec3 = along ? [body.x + o, y, body.z + s * (body.d - 0.1) * 0.5] : [body.x + s * (body.w - 0.1) * 0.5, y, body.z + o];
        k.box(color, along ? size : 0.1, 0.24, along ? 0.1 : size, at);
      }
    }
  }
}

/** Latticed timber bay window. */
function mashrabiya(k: Kit, x: number, y: number, w: number, h: number): void {
  k.box(WOOD, w, h, 0.3, [x, y, 0.15]);
  k.box(DARK, w + 0.1, 0.07, 0.38, [x, y + h, 0.17]);
  k.box(DARK, w + 0.06, 0.07, 0.34, [x, y - 0.05, 0.16]);
  k.within([x, y, 0.3], 0, () => {
    k.pane(w * 0.8, h * 0.72, 0, h * 0.5, { color: DARK });
    for (let i = 1; i < 4; i++) k.box(CLAY, 0.035, h * 0.72, 0.03, [(i / 4 - 0.5) * w * 0.8, h * 0.14, 0.05]);
    for (let i = 1; i < 3; i++) k.box(CLAY, w * 0.8, 0.035, 0.03, [0, h * 0.14 + (i / 3) * h * 0.72, 0.05]);
  });
}

function minaret(k: Kit, at: Vec3, r: number, h: number, wall: number, cap: number): void {
  const [x, y, z] = at;
  k.box(wall, r * 2.2, h * 0.36, r * 2.2, at);
  k.drum(wall, r, h * 0.42, [x, y + h * 0.36, z], 8, r * 0.88);
  k.drum(GOLD, r * 1.12, 0.07, [x, y + h * 0.4, z], 8);
  k.drum(wall, r * 1.5, 0.1, [x, y + h * 0.78, z], 8);
  k.drum(cap, r * 1.5, 0.14, [x, y + h * 0.78 + 0.1, z], 8);
  k.drum(wall, r * 0.62, h * 0.14, [x, y + h * 0.78, z], 8);
  k.lathe(cap, [[r * 0.8, 0], [r * 0.86, h * 0.03], [r * 0.5, h * 0.08], [0, h * 0.14]], [x, y + h * 0.92, z], 8);
  crescent(k, [x, y + h * 1.05, z], 0.26);
}

function crescent(k: Kit, at: Vec3, h: number): void {
  k.box(GOLD, 0.05, h, 0.05, at);
  k.drum(GOLD, 0.07, 0.07, [at[0], at[1] + h * 0.35, at[2]], 6);
  k.box(GOLD, 0.06, 0.06, 0.16, [at[0], at[1] + h, at[2]]);
  for (const s of [-1, 1]) k.box(GOLD, 0.06, 0.12, 0.05, [at[0], at[1] + h, at[2] + s * 0.09]);
}

function bigDome(k: Kit, color: number, r: number, at: Vec3, drum = 0.3): void {
  k.drum(LIME, r * 1.04, drum, at, 12);
  k.lathe(color, [[r, 0], [r * 1.07, r * 0.28], [r * 0.95, r * 0.62], [r * 0.6, r * 0.95], [r * 0.22, r * 1.14], [0, r * 1.28]], [at[0], at[1] + drum, at[2]], 14);
  crescent(k, [at[0], at[1] + drum + r * 1.2, at[2]], 0.34);
}

function stripes(k: Kit, w: number, n: number, depth: number, x: number, y: number, color: number, drop = 0.2): void {
  for (let i = 0; i < n; i++) k.awning(i % 2 ? LIME : color, w / n, depth, x + (i - (n - 1) / 2) * (w / n), y, drop);
}

function crates(k: Kit, at: Vec3, colors: number[]): void {
  colors.forEach((c, i) => {
    k.box(WOOD, 0.3, 0.2, 0.32, [at[0] + i * 0.34, at[1], at[2]]);
    k.box(c, 0.24, 0.08, 0.26, [at[0] + i * 0.34, at[1] + 0.18, at[2]]);
  });
}

function laundry(k: Kit, at: Vec3, length: number): void {
  const [x, y, z] = at;
  for (const s of [-1, 1]) k.box(WOOD, 0.05, 0.5, 0.05, [x + s * length * 0.5, y, z]);
  k.box(LIME, length, 0.02, 0.02, [x, y + 0.46, z]);
  [RED, LIME, BLUE, GOLD].forEach((c, i) => k.box(c, length * 0.17, 0.26, 0.02, [x + (i - 1.5) * length * 0.23, y + 0.2, z]));
}

/** Air conditioners scattered over a wall. */
function wallUnits(k: Kit, body: Body, sides: Sides, cols: number, rows: number, y: number, dy: number): void {
  k.on(body, sides, (w) => {
    for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) {
      if ((c * 5 + r * 3) % 4 < 2) k.box(0xe4e6e6, 0.24, 0.17, 0.14, [(c + 0.5 - cols / 2) * (w / cols) + w / cols / 2 - 0.1, y + r * dy, 0.07]);
    }
  });
}

/** Horizontal glass bands on every side of a shaft. */
function glassBands(k: Kit, body: Body, color: number, floors: number, share = 0.62): void {
  const dy = body.h / floors;
  for (let i = 0; i < floors; i++) k.band(body, color, (i + 0.5 - share / 2) * dy, dy * share, 0.03);
}

const SMALL: BuildingDesign[] = [
  {
    id: 'desert-courtyard-house',
    name: 'Courtyard house',
    size: 'small',
    footprint: [3, 3],
    note: 'Mud-brick rooms around a tiny patio with a palm and a blue door',
    draw(k) {
      apron(k, 3, 3);
      const back = k.box(MUD, 2.6, 1.5, 0.95, [0, 0.12, -0.82]);
      const left = k.box(MUD, 0.97, 1.2, 1.65, [-0.82, 0.12, 0.48]);
      for (const b of [back, left]) flatRoof(k, b, MUD, true);
      const wall = k.box(SAND, 1.65, 0.85, 0.14, [0.48, 0.12, 1.25]);
      k.box(SAND, 0.14, 0.85, 1.6, [1.21, 0.12, 0.45]);
      k.on(wall, '+z', () => { k.door(0.46, 0.5, 0.1, BLUE, LIME, true); });
      k.on(back, '+x', () => k.pane(0.26, 0.34, 0, 0.95, { color: DARK, frame: LIME }));
      k.on(back, '+z', () => { k.door(0.36, 0.6, 0.35, BLUE, LIME); k.pane(0.26, 0.3, 0.95, 1.05, { color: DARK, frame: LIME }); });
      k.on(back, '-z', (w) => k.windows(w, 3, 1, 0.24, 0.3, { y: 0.95, color: DARK, frame: LIME }));
      k.on(left, '-x', (w) => k.windows(w, 2, 1, 0.24, 0.3, { y: 0.75, color: DARK, frame: LIME }));
      k.on(left, '+z', () => k.pane(0.28, 0.34, 0, 0.7, { color: DARK, frame: LIME }));
      k.palm([0.6, 0.12, 0.35], 1.55);
      k.drum(CLAY, 0.13, 0.28, [0.05, 0.12, 0.9], 7, 0.09);
      k.box(RED, 0.5, 0.04, 0.7, [-0.82, 1.36, 0.5]);
    },
  },
  {
    id: 'desert-terrace-house',
    name: 'Roof-terrace house',
    size: 'small',
    footprint: [3, 3],
    note: 'White plaster cubes, an outside stair and a vine pergola on the roof',
    draw(k) {
      apron(k, 3, 3);
      const body = k.box(LIME, 2.1, 1.25, 2.3, [-0.2, 0.12, -0.05]);
      flatRoof(k, body, LIME);
      const room = k.box(LIME, 1.05, 1, 2.05, [-0.7, 1.4, -0.05]);
      flatRoof(k, room, LIME);
      for (const z of [-0.95, 0.85]) k.box(WOOD, 0.07, 0.85, 0.07, [0.7, 1.4, z]);
      for (let i = 0; i < 6; i++) k.box(WOOD, 1.05, 0.05, 0.07, [0.32, 2.22, -0.95 + i * 0.36]);
      k.box(GREEN, 0.8, 0.08, 0.9, [0.3, 2.27, -0.5]);
      k.on(room, '+x', () => { k.door(0.34, 0.66, 0.4, TEAL); k.pane(0.4, 0.34, -0.4, 0.56, { color: DARK, frame: TEAL }); });
      k.on(room, 'z', () => k.pane(0.34, 0.34, 0, 0.56, { color: DARK, frame: TEAL }));
      k.on(body, '+z', () => { k.door(0.4, 0.62, 0.45, TEAL, SAND, true); k.pane(0.34, 0.36, -0.45, 0.68, { color: DARK, frame: TEAL }); });
      k.on(body, '-x', (w) => k.windows(w, 3, 1, 0.3, 0.34, { y: 0.68, color: DARK, frame: TEAL }));
      k.on(body, '-z', (w) => k.windows(w, 2, 1, 0.3, 0.34, { y: 0.68, color: DARK, frame: TEAL }));
      for (let i = 0; i < 6; i++) k.box(SAND, 0.42, 0.21 * (i + 1), 0.32, [1.08, 0.12, 0.98 - i * 0.32]);
      k.dish([-1, 2.45, 0.6]);
    },
  },
  {
    id: 'desert-vaulted-house',
    name: 'Vaulted house',
    size: 'small',
    footprint: [4, 3],
    note: 'Three long mud-brick barrel vaults, cool inside, with painted end walls',
    draw(k) {
      apron(k, 4, 3);
      for (let i = 0; i < 3; i++) {
        const x = (i - 1) * 1.18;
        const [h, d] = i === 1 ? [1.15, 2.6] : [0.85, 2.2];
        const body = k.box(i === 1 ? LIME : MUD, 1.16, h, d, [x, 0.12, 0]);
        k.vault(d, 1.16, 0.56, [x, 0.12 + h, 0], i === 1 ? LIME : MUD, i === 1 ? CLAY : 0xe0ae72, 'z', 8);
        k.on(body, 'z', () => {
          if (i === 1) { k.door(0.46, 0.6, 0, BLUE, TEAL, true); k.pane(0.22, 0.22, 0, 1.36, { color: DARK, frame: TEAL }); }
          else { k.pane(0.3, 0.3, 0, 0.56, { color: DARK, frame: LIME, arched: true }); }
        });
        if (i !== 1) k.on(body, i ? '+x' : '-x', (w) => k.windows(w, 3, 1, 0.24, 0.26, { y: 0.5, color: DARK, frame: LIME }));
      }
      for (const x of [-1.5, -0.75]) k.drum(CLAY, 0.13, 0.26, [x, 0.12, 1.24], 7, 0.09);
    },
  },
  {
    id: 'desert-beehive-house',
    name: 'Beehive house',
    size: 'small',
    footprint: [3, 3],
    note: 'Cluster of tall earthen cones linked by low walls',
    draw(k) {
      apron(k, 3, 3);
      const cones = [{ x: -0.62, z: -0.6, r: 0.72, h: 2.5 }, { x: 0.68, z: -0.45, r: 0.66, h: 2.1 }, { x: -0.55, z: 0.72, r: 0.6, h: 1.8 }];
      for (const { x, z, r, h } of cones) {
        k.box(MUD, r * 1.9, h * 0.34, r * 1.9, [x, 0.12, z]);
        k.lathe(0xe8b67a, [[r, 0], [r * 0.93, h * 0.2], [r * 0.68, h * 0.42], [r * 0.32, h * 0.6], [0.09, h * 0.68], [0, h * 0.68]], [x, 0.12 + h * 0.32, z], 10);
        for (const a of [0, 1.57, 3.14, 4.71]) k.box(WOOD, 0.06, 0.06, 0.24, [x + Math.sin(a) * r * 0.76, 0.12 + h * 0.62, z + Math.cos(a) * r * 0.76], [0, a, 0]);
        k.on({ w: r * 1.9, h: 1, d: r * 1.9, x, y: 0.12, z }, 'all', () => k.pane(0.2, 0.2, 0, 0.46, { color: DARK, frame: LIME }));
      }
      k.box(SAND, 0.12, 0.5, 1.2, [1.28, 0.12, 0.7]);
      k.box(SAND, 1, 0.5, 0.12, [0.84, 0.12, 1.28]);
      k.within([0.68, 0.12, 0.2], 0, () => k.door(0.4, 0.5, 0, RED, LIME, true));
      k.drum(CLAY, 0.16, 0.3, [0.5, 0.12, 0.85], 7, 0.1);
    },
  },
  {
    id: 'desert-unfinished-house',
    name: 'Unfinished house',
    size: 'small',
    footprint: [3, 3],
    note: 'Concrete-frame family house still waiting for its top floor: bare columns, tank, washing',
    draw(k) {
      apron(k, 3, 3);
      const body = k.box(SAND, 2.1, 1.7, 2, [-0.1, 0.12, -0.15]);
      for (const y of [0.8, 1.62]) k.band(body, CONCRETE, y, 0.12, 0.08);
      for (const x of [-1, 0.8]) for (const z of [-1, 0.7]) {
        k.box(CONCRETE, 0.2, 0.72, 0.2, [x, 1.82, z]);
        for (const [a, b] of [[-0.06, -0.06], [0.06, 0.06]]) k.box(CLAY, 0.03, 0.35, 0.03, [x + a, 2.52, z + b]);
      }
      k.box(0xc97a55, 0.2, 0.5, 1.4, [-1, 1.82, -0.15]);
      k.on(body, '+z', () => {
        k.door(0.4, 0.68, 0.5, GREEN, CONCRETE);
        k.pane(0.44, 0.36, -0.4, 0.5, { color: DARK, frame: LIME });
        k.balcony(CONCRETE, BLUE, 1.7, 0.38, 0, 0.84, 0.28);
        for (const x of [-0.45, 0.45]) k.pane(0.42, 0.5, x, 1.24, { color: DARK, frame: LIME });
      });
      for (const s of ['x', '-z'] as const) k.on(body, s, (w) => k.windows(w, 2, 2, 0.36, 0.36, { y: 0.5, dy: 0.76, color: DARK, frame: LIME }));
      wallUnits(k, body, '+x', 2, 2, 0.2, 0.76);
      k.waterTank(BLUE, [0.35, 1.82, -0.75], 0.26);
      laundry(k, [-0.1, 1.82, 0.3], 1.4);
    },
  },
  {
    id: 'desert-corner-shop',
    name: 'Corner shop',
    size: 'small',
    landmark: true,
    footprint: [3, 3],
    note: 'Fruit crates under striped awnings and a giant fizzy-drink bottle on the roof',
    draw(k) {
      apron(k, 3, 3);
      const body = k.box(0x7fd0c4, 2.1, 1.3, 2.1, [-0.2, 0.12, -0.2]);
      flatRoof(k, body, LIME, false, 0.3);
      for (const side of ['+x', '+z'] as const) {
        k.on(body, side, () => {
          k.pane(1.6, 0.66, 0, 0.44, { color: DARK, frame: LIME });
          stripes(k, 2, 7, 0.5, 0, 0.98, RED);
          k.box(GOLD, 1.8, 0.28, 0.07, [0, 1.22, 0.03]);
        });
      }
      k.on(body, '-x', () => { k.door(0.4, 0.74, 0.4, WOOD, LIME); k.pane(0.4, 0.34, -0.4, 0.66, { color: DARK, frame: LIME }); });
      k.on(body, '-z', () => k.windows(2, 2, 1, 0.4, 0.34, { y: 0.66, color: DARK, frame: LIME }));
      crates(k, [-1, 0.12, 1.12], [0xf58a28, RED, 0x9ccc4a, GOLD]);
      k.within([1.12, 0.12, 0.9], 1, () => crates(k, [0, 0, 0], [GOLD, 0x9ccc4a, 0xf58a28, RED]));
      k.lathe(RED, [[0.34, 0], [0.36, 0.5], [0.3, 0.72], [0.36, 0.95], [0.14, 1.35], [0.12, 1.55]], [-0.4, 1.45, -0.4], 10);
      k.drum(LIME, 0.375, 0.28, [-0.4, 1.95, -0.4], 10, 0.36);
      k.drum(GOLD, 0.15, 0.12, [-0.4, 2.98, -0.4], 8);
      k.aircon([0.5, 1.47, -0.7], 0.42);
    },
  },
  {
    id: 'desert-shrine',
    name: 'Domed shrine',
    size: 'small',
    landmark: true,
    footprint: [3, 3],
    note: 'Whitewashed cube with a green dome, corner horns and an arched porch',
    draw(k) {
      apron(k, 3, 3);
      k.box(SAND, 2.6, 0.12, 2.6, [0, 0.12, 0]);
      const body = k.box(LIME, 1.8, 1.2, 1.8, [-0.2, 0.24, 0]);
      k.band(body, TEAL, 1, 0.09, 0.025);
      for (const x of [-1, 0.6]) for (const z of [-0.8, 0.8]) k.taper(LIME, [0.24, 0.24], [0.04, 0.04], 0.42, [x, 1.44, z]);
      bigDome(k, 0x4fae7a, 0.68, [-0.2, 1.44, 0], 0.2);
      k.on(body, 'all', () => k.pane(0.5, 0.4, 0, 0.42, { color: DARK, frame: TEAL, arched: true }));
      k.within([0.7, 0.24, 0], 1, () => k.arcade(LIME, DARK, 1.6, 2, 0.8, 0.45));
      k.palm([1, 0.12, 1], 1.7);
    },
  },
  {
    id: 'desert-wind-catcher',
    name: 'Wind-catcher house',
    size: 'small',
    landmark: true,
    footprint: [3, 3],
    note: 'Persian badgir: a tall slotted tower that funnels the breeze indoors',
    draw(k) {
      apron(k, 3, 3);
      const body = k.box(MUD, 2.4, 1.15, 2.3, [-0.05, 0.12, 0]);
      flatRoof(k, body, MUD, true);
      const tower = k.box(MUD, 0.95, 2.1, 0.95, [-0.55, 1.27, -0.5]);
      k.band(tower, SAND, 0.75, 0.09);
      k.band(tower, SAND, 1.95, 0.19, 0.09);
      k.on(tower, 'all', () => { for (const x of [-0.27, 0, 0.27]) k.pane(0.15, 0.85, x, 1.38, { color: DARK, arched: true }); });
      for (const x of [-0.95, -0.55, -0.15]) k.box(WOOD, 0.06, 0.06, 1.3, [x, 2.4, -0.5]);
      k.dome(0xe0ae72, 0.52, 0.42, [0.55, 1.3, 0.35], 10);
      k.on(body, '+x', () => { k.door(0.5, 0.56, 0, TEAL, LIME, true); for (const x of [-0.72, 0.72]) k.pane(0.24, 0.3, x, 0.6, { color: DARK, frame: LIME, arched: true }); });
      k.on(body, 'z', (w) => k.windows(w, 3, 1, 0.24, 0.34, { y: 0.56, color: DARK, frame: LIME, arched: true }));
      k.on(body, '-x', (w) => k.windows(w, 2, 1, 0.24, 0.34, { y: 0.56, color: DARK, frame: LIME }));
    },
  },
];

const LARGE: BuildingDesign[] = [
  {
    id: 'desert-riad',
    name: 'Riad',
    size: 'large',
    footprint: [5, 5],
    note: 'Terracotta mansion around an arcaded court with a tiled pool and orange trees',
    draw(k) {
      apron(k, 5, 5);
      const wall = 0xe89a72;
      const wings: Body[] = [
        k.box(wall, 4.5, 2.2, 1.15, [0, 0.12, -1.67]),
        k.box(wall, 1.15, 2.2, 2.2, [-1.67, 0.12, 0]),
        k.box(wall, 4.5, 1.35, 1.1, [0, 0.12, 1.7]),
        k.box(wall, 1.1, 1.35, 2.3, [1.68, 0.12, 0]),
      ];
      for (const w of wings) flatRoof(k, w, 0xf0b088);
      k.on(wings[0], '+z', () => k.within([0.25, 0, 0], 0, () => k.arcade(LIME, DARK, 2.8, 4, 1.05, 0.2)));
      k.on(wings[1], '+x', () => k.arcade(LIME, DARK, 2.1, 3, 1.05, 0.2));
      k.on(wings[0], '+z', () => { for (const x of [-0.5, 0.3, 1.1]) k.pane(0.3, 0.4, x, 1.6, { color: DARK, frame: TEAL }); });
      for (const [i, side] of [[0, '-z'], [1, '-x']] as const) k.on(wings[i], side, (w) => k.windows(w, w > 3 ? 5 : 2, 2, 0.26, 0.4, { y: 0.6, dy: 0.95, color: DARK, frame: LIME }));
      k.on(wings[0], 'x', () => k.pane(0.3, 0.44, 0, 1.55, { color: DARK, frame: TEAL, arched: true }));
      k.on(wings[2], '+z', () => {
        k.box(LIME, 1.1, 1.5, 0.12, [0, 0, 0.04]);
        k.within([0, 0, 0.1], 0, () => k.door(0.6, 0.72, 0, TEAL, GOLD, true));
        for (const x of [-1.6, -1, 1, 1.6]) k.pane(0.22, 0.4, x, 0.72, { color: DARK, frame: LIME, arched: true });
      });
      k.on(wings[3], '+x', (w) => k.windows(w, 3, 1, 0.24, 0.4, { y: 0.72, color: DARK, frame: LIME, arched: true }));
      k.box(TEAL, 1.1, 0.12, 1.1, [0.1, 0.12, 0.1]);
      k.box(POOL, 0.86, 0.02, 0.86, [0.1, 0.24, 0.1]);
      for (const [x, z] of [[-0.7, 0.8], [0.85, -0.65]]) { k.drum(WOOD, 0.05, 0.6, [x, 0.12, z], 5); k.bush(GREEN, 0.36, [x, 0.6, z]); k.bush(0xf58a28, 0.1, [x + 0.24, 0.85, z + 0.2]); }
      k.box(RED, 0.9, 0.04, 0.6, [-1.65, 2.4, 0.3]);
      k.box(LIME, 1.1, 0.6, 0.8, [-1.5, 2.36, -1.65]);
    },
  },
  {
    id: 'desert-walk-up',
    name: 'Walk-up flats',
    size: 'large',
    footprint: [4, 4],
    note: 'Four narrow storeys, mismatched balconies, wall coolers and a crowded roof',
    draw(k) {
      apron(k, 4, 4);
      const body = k.box(0xf7d29a, 3, 3.3, 3, [-0.15, 0.12, -0.15]);
      flatRoof(k, body, CONCRETE, false, 0.26);
      for (let i = 1; i < 4; i++) k.band(body, CONCRETE, i * 0.82, 0.08, 0.05);
      const rails = [BLUE, 0xf08a5a, GREEN];
      for (const side of ['+z', '+x'] as const) {
        k.on(body, side, () => {
          for (let i = 1; i < 4; i++) for (const s of [-1, 1]) {
            if ((i + s) % 3 !== 0) k.balcony(CONCRETE, rails[(i + (s > 0 ? 1 : 0)) % 3], 1.1, 0.4, s * 0.76, i * 0.82, 0.3);
            k.pane(0.6, 0.52, s * 0.76, i * 0.82 + 0.44, { color: DARK, frame: LIME });
          }
          k.windows(3, 3, 1, 0.5, 0.42, { y: 0.46, color: DARK, frame: LIME });
        });
      }
      for (const side of ['-x', '-z'] as const) k.on(body, side, (w) => k.windows(w, 3, 4, 0.34, 0.4, { y: 0.46, dy: 0.82, color: DARK, frame: LIME }));
      wallUnits(k, body, 'all', 3, 3, 0.9, 0.82);
      k.box(0xf7d29a, 1, 0.75, 0.9, [-0.9, 3.47, -0.9]);
      k.waterTank(LIME, [0.6, 3.47, -1], 0.28);
      k.waterTank(BLUE, [0.05, 3.47, -1], 0.24);
      k.dish([0.9, 3.47, 0.3], 0.26);
      k.dish([-1.1, 3.47, 0.6], 0.22);
      laundry(k, [0, 3.47, 0.55], 1.3);
    },
  },
  {
    id: 'desert-shophouses',
    name: 'Shophouses',
    size: 'large',
    footprint: [6, 3],
    note: 'Three shops with flats above, each painted differently and shaded by cloth',
    draw(k) {
      apron(k, 6, 3);
      const units = [{ c: 0xf2a07a, h: 2.3, a: TEAL }, { c: SAND, h: 1.8, a: RED }, { c: 0x8cc8d8, h: 2.55, a: GOLD }];
      units.forEach(({ c, h, a }, i) => {
        const x = (i - 1) * 1.86;
        const body = k.box(c, 1.84, h, 2, [x, 0.12, -0.25]);
        flatRoof(k, body, LIME, false, 0.24);
        k.on(body, 'z', () => {
          k.windows(1.84, i === 1 ? 2 : 3, h > 2 ? 2 : 1, 0.28, 0.4, { y: 1.34, dy: 0.62, color: DARK, frame: LIME });
        });
        k.on(body, '+z', () => {
          k.pane(0.86, 0.62, -0.32, 0.42, { color: DARK, frame: LIME });
          k.door(0.36, 0.7, 0.52, WOOD, LIME);
          stripes(k, 1.7, 5, 0.6, 0, 1.02, a, 0.24);
        });
        k.on(body, '-z', () => k.door(0.4, 0.7, 0, WOOD, LIME));
      });
      k.within([2.78, 0.12, -0.25], 1, () => k.windows(2, 2, 2, 0.32, 0.42, { y: 0.8, dy: 0.95, color: DARK, frame: LIME }));
      k.within([-2.78, 0.12, -0.25], 3, () => k.windows(2, 2, 2, 0.32, 0.42, { y: 0.7, dy: 0.9, color: DARK, frame: LIME }));
      crates(k, [-2.4, 0.12, 1.15], [RED, 0x9ccc4a, GOLD]);
      for (const [j, c] of [RED, BLUE, GOLD].entries()) k.pipe(c, 0.09, 0.7, [-0.4 + j * 0.2, 0.22, 1.05], 'z', 6);
      k.waterTank(BLUE, [-1.9, 2.42, -0.7], 0.26);
      k.aircon([0.1, 1.92, -0.6]);
      k.waterTank(LIME, [2.1, 2.67, -0.7], 0.26);
      k.dish([1.5, 2.67, 0]);
      const sag = (i: number) => 1.98 - Math.sin((i / 8) * Math.PI) * 0.18;
      for (const x of [-2, 2]) k.box(WOOD, 0.06, 2.04, 0.06, [x, 0.12, 1.2]);
      for (let i = 0; i < 9; i++) {
        k.box([RED, GOLD, TEAL, LIME][i % 4], 0.16, 0.16, 0.02, [-2 + i * 0.5, sag(i), 1.2]);
        if (i) k.box(DARK, 0.52, 0.02, 0.05, [-2.25 + i * 0.5, (sag(i - 1) + sag(i)) / 2 + 0.14, 1.2], [0, 0, Math.atan2(sag(i) - sag(i - 1), 0.5)]);
      }
    },
  },
  {
    id: 'desert-merchant-house',
    name: 'Merchant’s house',
    size: 'large',
    footprint: [5, 4],
    note: 'Coral-white town palace with stacked timber lattice bays and a crenellated roof',
    draw(k) {
      apron(k, 5, 4);
      const body = k.box(LIME, 3.9, 2.9, 2.9, [-0.1, 0.12, -0.2]);
      k.band(body, SAND, 0, 0.9, 0.04);
      for (const y of [0.92, 1.92]) k.band(body, CLAY, y, 0.08, 0.05);
      k.box(DECK, 3.7, 0.05, 2.7, [-0.1, 3.02, -0.2]);
      merlons(k, body, LIME, 0.22);
      k.on(body, '+z', () => {
        k.box(CLAY, 1.1, 1.35, 0.1, [0, 0, 0.05]);
        k.within([0, 0, 0.1], 0, () => k.door(0.66, 0.74, 0, WOOD, GOLD, true));
        for (const x of [-1.3, 1.3]) { mashrabiya(k, x, 1.1, 0.8, 1.45); k.pane(0.4, 0.4, x, 0.5, { color: DARK, frame: WOOD }); }
        k.windows(1.2, 2, 1, 0.3, 0.5, { y: 2.3, color: DARK, frame: WOOD, arched: true });
      });
      k.on(body, '+x', () => { mashrabiya(k, 0, 1.1, 1.1, 1.45); for (const x of [-0.95, 0.95]) for (const y of [0.5, 1.4, 2.35]) k.pane(0.3, 0.42, x, y, { color: DARK, frame: WOOD }); });
      for (const side of ['-x', '-z'] as const) k.on(body, side, (w) => k.windows(w, w > 3 ? 5 : 3, 3, 0.3, 0.44, { y: 0.5, dy: 0.92, color: DARK, frame: WOOD }));
      const kiosk = k.box(LIME, 1.2, 0.65, 1.2, [-1, 3.06, -0.7]);
      k.on(kiosk, 'all', () => k.pane(0.4, 0.26, 0, 0.26, { color: DARK, arched: true }));
      k.dome(TEAL, 0.56, 0.48, [-1, 3.7, -0.7], 10);
      k.palm([1.9, 0.12, 1.5], 1.7);
    },
  },
  {
    id: 'desert-villa',
    name: 'Modern villa',
    size: 'large',
    footprint: [6, 4],
    note: 'Walled white villa: floating upper floor, blue glass, a pool and palms',
    draw(k) {
      apron(k, 6, 4, 0xe0d0b0);
      const base = k.box(CLAY, 3, 1.05, 2.1, [-1.05, 0.12, -0.6]);
      const top = k.box(LIME, 3.8, 1, 2.3, [-0.65, 1.17, -0.6]);
      flatRoof(k, top, LIME, false, 0.16);
      k.on(top, '+z', () => { k.pane(2.3, 0.6, 0.4, 0.5, { color: SKY_GLASS, frame: STEEL }); k.pane(0.5, 0.6, -1.4, 0.5, { color: SKY_GLASS, frame: STEEL }); });
      k.on(top, '+x', () => k.pane(1.7, 0.6, 0, 0.5, { color: SKY_GLASS, frame: STEEL }));
      k.on(base, '+z', () => { k.pane(1.4, 0.76, 0.5, 0.46, { color: SKY_GLASS, frame: LIME }); k.door(0.5, 0.8, -0.8, WOOD, LIME); });
      k.on(base, '-z', (w) => k.windows(w, 4, 1, 0.4, 0.4, { y: 0.56, color: DARK, frame: LIME }));
      k.on(top, '-z', (w) => k.windows(w, 5, 1, 0.4, 0.4, { y: 0.5, color: DARK, frame: STEEL }));
      for (const b of [base, top]) k.on(b, '-x', (w) => k.windows(w, 2, 1, 0.5, 0.4, { y: 0.5, color: DARK, frame: LIME }));
      for (const z of [-1.5, 0.3]) k.box(STEEL, 0.1, 1.05, 0.1, [1.1, 0.12, z]);
      k.car(RED, [0.95, 0.12, -0.6]);
      k.box(LIME, 2.3, 0.06, 1.2, [0.6, 0.12, 1.15]);
      k.box(POOL, 2, 0.02, 0.9, [0.6, 0.18, 1.15]);
      for (const x of [-1.2, -0.9]) k.box(GOLD, 0.2, 0.08, 0.5, [x, 0.12, 1.2]);
      k.box(SAND, 0.12, 0.5, 3.6, [2.82, 0.12, 0]);
      k.box(SAND, 1.6, 0.5, 0.12, [-2, 0.12, 1.8]);
      for (const [x, z] of [[2.3, -1.3], [2.3, 0.2], [-2.4, 1.3]]) k.palm([x, 0.12, z], 1.6);
      k.aircon([-1.9, 2.24, -0.9], 0.6);
      k.box(DEEP_GLASS, 1, 0.05, 0.7, [0, 2.3, -0.7], [0.3, 0, 0]);
    },
  },
  {
    id: 'desert-mosque',
    name: 'Neighbourhood mosque',
    size: 'large',
    landmark: true,
    footprint: [5, 4],
    note: 'Turquoise dome, one slim minaret and a small arched porch',
    draw(k) {
      apron(k, 5, 4);
      const hall = k.box(LIME, 2.9, 1.7, 2.9, [-0.7, 0.12, -0.1]);
      k.band(hall, TEAL, 1.36, 0.14, 0.025);
      k.box(DECK, 2.7, 0.04, 2.7, [-0.7, 1.82, -0.1]);
      merlons(k, hall, LIME, 0.2);
      bigDome(k, TEAL, 1.02, [-0.7, 1.82, -0.1], 0.36);
      k.on(hall, 'all', () => { for (const x of [-0.9, 0, 0.9]) k.pane(0.36, 0.6, x, 0.72, { color: DARK, frame: GOLD, arched: true }); });
      k.on(hall, '+x', () => {
        k.arcade(LIME, DARK, 2.7, 3, 1.15, 0.75);
        k.box(TEAL, 2.76, 0.1, 0.8, [0, 1.15, 0.39]);
      });
      minaret(k, [1.75, 0.12, -1.3], 0.3, 4.6, LIME, TEAL);
      k.palm([1.85, 0.12, 1.3], 1.7);
    },
  },
  {
    id: 'desert-souk',
    name: 'Covered souk',
    size: 'large',
    landmark: true,
    footprint: [7, 3],
    note: 'Market street under a row of small domes, stalls spilling out on both sides',
    draw(k) {
      apron(k, 7, 3);
      const hall = k.box(MUD, 6.2, 1.35, 1.9, [0, 0.12, -0.1]);
      k.box(DECK, 6.16, 0.06, 1.86, [0, 1.47, -0.1]);
      merlons(k, hall, SAND, 0.18);
      for (let i = 0; i < 5; i++) {
        const x = (i - 2) * 1.22;
        k.drum(SAND, 0.52, 0.18, [x, 1.5, -0.1], 10);
        k.dome(i === 2 ? TEAL : 0xe0ae72, 0.5, 0.46, [x, 1.68, -0.1], 10);
        k.box(DARK, 0.18, 0.1, 0.18, [x, 2.1, -0.1]);
      }
      const gate = k.box(SAND, 0.5, 2.1, 2.3, [2.98, 0.12, -0.1]);
      const rear = k.box(SAND, 0.5, 2.1, 2.3, [-2.98, 0.12, -0.1]);
      for (const g of [gate, rear]) {
        merlons(k, g, SAND, 0.18);
        k.on(g, 'x', () => { k.door(1.1, 0.9, 0, DARK, TEAL, true); k.pane(1.5, 0.14, 0, 1.76, { color: TEAL }); });
      }
      const cloth = [RED, GOLD, TEAL, 0xf08a5a, BLUE];
      k.on(hall, 'z', () => {
        for (let i = 0; i < 5; i++) {
          const x = (i - 2) * 1.08;
          k.pane(0.72, 0.5, x, 0.34, { color: DARK, frame: LIME, arched: true });
          k.awning(cloth[i], 0.94, 0.45, x, 1.02, 0.28);
        }
      });
      crates(k, [-2.2, 0.12, 1.15], [RED, 0xf58a28, 0x9ccc4a]);
      crates(k, [0.7, 0.12, 1.15], [GOLD, CLAY, RED, 0x9ccc4a]);
    },
  },
  {
    id: 'desert-supermarket',
    name: 'Supermarket',
    size: 'large',
    landmark: true,
    footprint: [6, 4],
    note: 'Bright modern store with a glass front, car park and a giant orange on the roof',
    draw(k) {
      apron(k, 6, 4, ASPHALT);
      const body = k.box(LIME, 5, 1.6, 2.2, [0, 0.12, -0.7]);
      k.band(body, GREEN, 1.2, 0.34, 0.04);
      flatRoof(k, body, LIME, false, 0.2);
      k.on(body, '+z', () => {
        k.windows(4.6, 6, 1, 0.64, 0.72, { y: 0.52, color: SKY_GLASS, frame: STEEL });
        k.box(GREEN, 1.7, 2.1, 0.3, [0, 0, 0.1]);
        k.within([0, 0, 0.26], 0, () => { k.pane(1, 0.8, 0, 0.44, { color: SKY_GLASS, frame: LIME }); k.pane(1.2, 0.36, 0, 1.6, { color: LIME }); k.pane(0.9, 0.12, 0, 1.6, { color: RED }); });
      });
      k.on(body, 'x', (w) => k.windows(w, 3, 1, 0.5, 0.5, { y: 0.6, color: SKY_GLASS, frame: STEEL }));
      k.on(body, '-z', () => { for (const x of [-1.2, 1.2]) k.pane(0.9, 0.9, x, 0.5, { color: STEEL, frame: LIME }); });
      k.drum(GREEN, 0.62, 0.24, [-1.4, 1.75, -0.7], 12);
      k.lathe(0xf58a28, [[0, 0], [0.5, 0.1], [0.78, 0.45], [0.8, 0.85], [0.5, 1.28], [0, 1.4]], [-1.4, 1.75, -0.7], 12);
      k.box(GREEN, 0.5, 0.06, 0.24, [-1.2, 3.12, -0.7], [0, 0.5, 0.3]);
      for (const x of [0.6, 1.6]) k.aircon([x, 1.77, -1], 0.7);
      for (const [i, c] of [BLUE, LIME, GOLD].entries()) { k.car(c, [-2 + i * 1.6, 0.12, 1.35], 0); }
      k.box(STEEL, 0.1, 2.2, 0.1, [2.65, 0.12, 1.6]);
      k.box(GREEN, 0.16, 0.7, 0.8, [2.65, 2, 1.45]);
    },
  },
];

const BLOCK: BuildingDesign[] = [
  {
    id: 'desert-slab-flats',
    name: 'Slab flats',
    size: 'block',
    footprint: [7, 5],
    note: 'Six-storey state housing with a sunshade grid, faded colour panels and roof tanks',
    draw(k) {
      apron(k, 7, 5);
      const body = k.box(CONCRETE, 6, 4.7, 2.6, [0, 0.12, -0.5]);
      flatRoof(k, body, SAND, false, 0.3);
      const tints = [0xf2a07a, 0x8cc8d8, GOLD];
      k.on(body, 'z', (w) => {
        for (let r = 0; r < 6; r++) {
          const y = r * 0.78;
          for (let c = 0; c < 6; c++) {
            const x = (c - 2.5) * (w / 6);
            k.pane(0.62, 0.46, x, y + 0.46, { color: DARK, frame: LIME });
            if (r && (c + r) % 2) k.balcony(SAND, tints[(c + r * 2) % 3], 0.92, 0.36, x, y, 0.28);
          }
        }
        for (let c = 0; c <= 6; c += 2) k.box(SAND, 0.12, 4.7, 0.42, [(c - 3) * ((w - 0.04) / 6), 0, 0.2]);
      });
      k.on(body, 'x', () => {
        k.box(0xf2a07a, 0.8, 5, 0.1, [0, 0, 0.05]);
        k.within([0, 0, 0.1], 0, () => k.windows(0.6, 1, 6, 0.36, 0.4, { y: 0.5, dy: 0.78, color: DARK, frame: LIME }));
      });
      wallUnits(k, body, 'z', 6, 5, 1, 0.78);
      for (let i = 0; i < 5; i++) k.waterTank(i % 2 ? BLUE : LIME, [-2.3 + i * 0.7, 4.87, -0.9], 0.24);
      k.box(SAND, 1.3, 0.7, 1.1, [2, 4.87, -0.5]);
      for (const x of [-1.8, -0.6, 0.6]) k.dish([x, 4.87, 0.3], 0.24);
      k.car(LIME, [-2.2, 0.12, 1.8]);
      k.car(RED, [0.6, 0.12, 1.8]);
      k.palm([2.8, 0.12, 1.7], 1.5);
    },
  },
  {
    id: 'desert-court-flats',
    name: 'Courtyard flats',
    size: 'block',
    footprint: [6, 6],
    note: 'U-shaped mid-rise with open galleries, garden and playground in the middle',
    draw(k) {
      apron(k, 6, 6);
      const wall = 0xffcf9a;
      const back = k.box(wall, 5.5, 3.6, 1.7, [0, 0.12, -1.85]);
      const left = k.box(wall, 1.7, 3.6, 3.6, [-1.9, 0.12, 0.8]);
      const right = k.box(wall, 1.7, 2, 3.6, [1.9, 0.12, 0.8]);
      for (const b of [back, left, right]) { flatRoof(k, b, LIME, false, 0.24); k.band(b, CLAY, 0, 0.2, 0.03); }
      const look = { color: DARK, frame: LIME } as const;
      const gallery = (w: number, floors: number, joined: (floor: number) => number[]) => {
        for (let i = 0; i < floors; i++) {
          if (i) k.balcony(LIME, TEAL, w, 0.34, 0, i * 0.85, 0.28, joined(i));
          k.windows(w, Math.round(w / 0.75), 1, 0.36, 0.5, { y: 0.44 + i * 0.85, ...look });
        }
      };
      k.on(back, '+z', () => gallery(2.1, 4, (i) => (i === 1 ? [-1, 1] : [-1])));
      k.on(left, '+x', (w) => gallery(w, 4, () => [1]));
      k.on(right, '-x', (w) => gallery(w, 2, () => [-1]));
      k.on(right, '+x', (w) => k.windows(w, 4, 2, 0.4, 0.46, { y: 0.56, dy: 0.85, ...look }));
      k.on(back, '+x', (w) => k.windows(w, 2, 4, 0.4, 0.46, { y: 0.56, dy: 0.85, ...look }));
      k.on(back, '-z', (w) => k.windows(w, 7, 4, 0.4, 0.46, { y: 0.56, dy: 0.85, ...look }));
      k.on(left, '-x', (w) => k.windows(w, 5, 4, 0.4, 0.46, { y: 0.56, dy: 0.85, ...look }));
      for (const [b, n] of [[left, 4], [right, 2]] as const) k.on(b, '+z', (w) => k.windows(w, 2, n, 0.4, 0.46, { y: 0.56, dy: 0.85, ...look }));
      wallUnits(k, right, '+x', 4, 2, 0.2, 0.85);
      wallUnits(k, left, '+z', 2, 4, 0.2, 0.85);
      k.box(GREEN, 1.6, 0.05, 3, [0, 0.12, 1.1]);
      k.palm([-0.3, 0.12, 0.6], 1.7);
      k.palm([0.4, 0.12, 1.7], 1.4);
      k.box(RED, 0.7, 0.06, 0.2, [0.2, 0.4, 2.3], [0, 0, 0.5]);
      k.drum(BLUE, 0.12, 0.27, [0.2, 0.15, 2.3], 6, 0.04);
      for (const x of [-1.8, -0.9, 0.9]) k.waterTank(LIME, [x, 3.77, -2], 0.26);
      k.box(wall, 1, 0.7, 0.9, [1.9, 3.77, -1.8]);
      for (const z of [0.2, 1.2]) k.box(DEEP_GLASS, 0.9, 0.05, 0.6, [1.9, 2.26, z], [0.35, 0, 0]);
      laundry(k, [-1.9, 3.77, 1.2], 1.2);
    },
  },
  {
    id: 'desert-terrace-flats',
    name: 'Terraced flats',
    size: 'block',
    footprint: [6, 6],
    note: 'White cubes piled into a hill, every roof the garden of the flat above',
    draw(k) {
      apron(k, 6, 6);
      const cubes = [
        [-1.75, -1.75, 4.2, 2], [0.25, -1.8, 3.4, 1.9], [-1.8, 0.25, 3.4, 1.9], [1.95, -1.75, 2.4, 1.6], [0.2, 0.2, 2.5, 2.1],
        [-1.75, 1.95, 2.3, 1.7], [1.95, 0.1, 1.6, 1.6], [0.1, 1.95, 1.6, 1.6], [1.95, 1.9, 0.85, 1.6],
      ] as const;
      cubes.forEach(([x, z, h, w], i) => {
        const wall = i % 3 === 1 ? 0xffe0b8 : LIME;
        const body = k.box(wall, w, h, w, [x, 0.12, z]);
        flatRoof(k, body, wall, false, 0.18);
        const rows = Math.max(1, Math.round(h / 0.85));
        k.on(body, 'all', () => k.windows(w, 2, rows, 0.36, 0.42, { y: 0.45, dy: 0.84, color: DARK, frame: i % 2 ? TEAL : BLUE, arched: i % 4 === 0 }));
      });
      for (const [x, y, z] of [[2.3, 2.52, -1.5], [2.3, 1.72, 0.5], [0.4, 1.72, 2.4], [2.3, 0.97, 2.3], [-1.4, 2.42, 2.3]] as Vec3[]) k.bush(GREEN, 0.24, [x, y + 0.05, z]);
      for (const [x, y, z, c] of [[1.8, 2.55, -1.7, RED], [0.3, 2.65, 0.5, GOLD], [-1.9, 2.45, 1.8, TEAL]] as const) {
        k.box(WOOD, 0.05, 0.6, 0.05, [x, y, z]);
        k.taper(c, [0.9, 0.9], [0.05, 0.05], 0.22, [x, y + 0.55, z]);
      }
      k.dome(TEAL, 0.62, 0.55, [-1.75, 4.36, -1.75], 10);
    },
  },
  {
    id: 'desert-arcade-block',
    name: 'Arcade block',
    size: 'block',
    footprint: [6, 6],
    note: 'Colonial-era city block: shaded street arcade, tall shutters and corner domes',
    draw(k) {
      apron(k, 6, 6);
      const body = k.box(0xffe2a8, 4.8, 3.2, 4.8, [0, 0.12, 0]);
      for (const side of ['+z', '-z', '+x', '-x'] as const) {
        k.on(body, side, (w) => {
          k.arcade(LIME, DARK, w + 0.7, 6, 1, 0.38);
          k.box(CLAY, w + 0.86, 0.1, 0.5, [0, 1, 0.2]);
          k.box(LIME, w + 0.8, 0.2, 0.05, [0, 1.1, 0.38]);
          for (let i = 0; i < 6; i++) for (const y of [1.72, 2.62]) {
            const x = (i - 2.5) * (w / 6);
            k.pane(0.28, 0.5, x, y, { color: DARK, frame: LIME });
            for (const s of [-1, 1]) k.pane(0.12, 0.54, x + s * 0.26, y, { color: TEAL });
          }
        });
      }
      k.band(body, LIME, 2.12, 0.08, 0.06);
      k.band(body, LIME, 3.06, 0.18, 0.14);
      flatRoof(k, body, LIME, false, 0.26);
      for (const x of [-2, 2]) for (const z of [-2, 2]) {
        k.box(LIME, 0.95, 0.4, 0.95, [x, 3.34, z]);
        k.dome(x === z ? TEAL : 0xe0ae72, 0.46, 0.52, [x, 3.74, z], 10);
        k.box(GOLD, 0.05, 0.3, 0.05, [x, 4.22, z]);
      }
      k.box(DARK, 1.7, 0.04, 1.7, [0, 3.38, 0]);
      k.box(DEEP_GLASS, 1.4, 0.34, 1.4, [0, 3.4, 0]);
      k.taper(SKY_GLASS, [1.5, 1.5], [0.1, 0.1], 0.5, [0, 3.72, 0]);
      for (const z of [-1, 1]) k.aircon([-1.5, 3.4, z * 0.7], 0.6);
    },
  },
  {
    id: 'desert-deco-flats',
    name: 'Rounded corner flats',
    size: 'block',
    footprint: [6, 6],
    note: 'Streamlined thirties apartments: a round corner, ribbon balconies, a roof fin',
    draw(k) {
      apron(k, 6, 6);
      const wall = LIME;
      k.box(wall, 5, 3.7, 3, [-0.1, 0.12, -1.1]);
      k.box(wall, 3, 3.7, 5, [-1.1, 0.12, -0.1]);
      k.drum(wall, 2, 3.7, [0.4, 0.12, 0.4], 18);
      for (let i = 0; i < 4; i++) {
        const y = 0.12 + i * 0.92;
        if (i) {
          k.drum(0xffc09a, 2.36, 0.36, [0.4, y, 0.4], 18);
          k.box(0xffc09a, 2.22, 0.36, 0.3, [-1.51, y, 2.5]);
          k.box(0xffc09a, 0.3, 0.36, 2.22, [2.5, y, -1.51]);
        }
        k.drum(DEEP_GLASS, 2.05, 0.42, [0.4, y + 0.42, 0.4], 18);
        k.within([-1.6, y, 2.4], 0, () => k.windows(1.7, 2, 1, 0.56, 0.42, { y: 0.63, frame: CONCRETE }));
        k.within([2.4, y, -1.6], 1, () => k.windows(1.7, 2, 1, 0.56, 0.42, { y: 0.63, frame: CONCRETE }));
        k.within([-0.1, y, -2.6], 2, () => k.windows(4.8, 6, 1, 0.42, 0.42, { y: 0.63, frame: CONCRETE }));
        k.within([-2.6, y, -0.1], 3, () => k.windows(4.8, 6, 1, 0.42, 0.42, { y: 0.63, frame: CONCRETE }));
      }
      k.drum(0xffc09a, 2.12, 0.22, [0.4, 3.72, 0.4], 18);
      k.box(DECK, 4.6, 0.05, 2.6, [-0.1, 3.82, -1.1]);
      k.box(DECK, 2.6, 0.05, 4.6, [-1.1, 3.82, -0.1]);
      k.drum(DECK, 1.9, 0.05, [0.4, 3.93, 0.4], 18);
      k.drum(wall, 0.9, 0.8, [0.4, 3.9, 0.4], 14);
      k.drum(0xffc09a, 1.1, 0.12, [0.4, 4.7, 0.4], 14);
      k.box(TEAL, 0.16, 1.9, 0.6, [-0.7, 3.85, -0.7], [0, 0.78, 0]);
      k.waterTank(BLUE, [-2, 3.85, -2], 0.28);
      k.aircon([1.6, 3.85, -1.9], 0.6);
      k.within([1.85, 0.12, 1.85], 0, () => k.box(TEAL, 0.9, 0.1, 0.9, [0, 0.86, 0], [0, Math.PI / 4, 0]));
      k.palm([2.5, 0.12, 2.5], 1.5);
    },
  },
  {
    id: 'desert-grand-mosque',
    name: 'Grand mosque',
    size: 'block',
    landmark: true,
    footprint: [7, 6],
    note: 'Great gold dome, four half-domes and twin tall minarets over an arcaded court',
    draw(k) {
      apron(k, 7, 6, 0xe6d3ac);
      const hall = k.box(LIME, 3.9, 2.1, 4, [-0.95, 0.12, 0]);
      k.band(hall, TEAL, 1.72, 0.16, 0.03);
      merlons(k, hall, LIME, 0.22);
      k.box(DECK, 3.7, 0.04, 3.8, [-0.95, 2.22, 0]);
      const cube = k.box(LIME, 2.5, 0.7, 2.5, [-0.95, 2.22, 0]);
      k.on(cube, 'all', (w) => k.windows(w, 5, 1, 0.24, 0.24, { y: 0.34, color: DARK, frame: GOLD, arched: true }));
      bigDome(k, GOLD, 1.18, [-0.95, 2.92, 0], 0.36);
      for (const [x, z] of [[-2.35, -1.45], [-2.35, 1.45], [0.45, -1.45], [0.45, 1.45]]) { k.drum(LIME, 0.44, 0.24, [x, 2.24, z], 10); k.dome(TEAL, 0.44, 0.44, [x, 2.48, z], 10); }
      k.on(hall, 'all', (w) => k.windows(w, 5, 1, 0.38, 0.84, { y: 0.8, color: DARK, frame: GOLD, arched: true }));
      k.on(hall, '+x', () => {
        k.box(LIME, 1.4, 2.5, 0.3, [0, 0, 0.15]);
        k.within([0, 0, 0.3], 0, () => { k.box(TEAL, 1.2, 1.95, 0.04, [0, 0.1, 0]); k.within([0, 0, 0.03], 0, () => k.door(0.8, 1.05, 0, DARK, GOLD, true)); });
      });
      for (const z of [-2.35, 2.35]) k.within([2.05, 0.12, z], z < 0 ? 0 : 2, () => k.arcade(LIME, DARK, 1.9, 3, 1, 0.45));
      for (const z of [-1, 1]) k.within([3.2, 0.12, z * 1.45], 3, () => k.arcade(LIME, DARK, 1.6, 2, 1, 0.4));
      for (const z of [-1, 1]) k.within([2.82, 0.12, z * 1.45], 1, () => k.arcade(LIME, DARK, 1.6, 2, 1, 0.4));
      k.drum(TEAL, 0.42, 0.24, [2, 0.12, 0], 8);
      k.drum(POOL, 0.34, 0.03, [2, 0.36, 0], 8);
      for (const z of [-2.5, 2.5]) minaret(k, [1, 0.12, z], 0.3, 5.7, LIME, GOLD);
    },
  },
  {
    id: 'desert-resort-hotel',
    name: 'Oasis hotel',
    size: 'block',
    landmark: true,
    footprint: [7, 6],
    note: 'Kasbah-style resort: battered corner towers, big arches, palms and a pool',
    draw(k) {
      apron(k, 7, 6, 0xe6d3ac);
      const wall = 0xf5ab78;
      const back = k.box(wall, 5.6, 3, 1.9, [-0.3, 0.12, -1.75]);
      const wing = k.box(wall, 1.9, 3, 3, [-2.2, 0.12, 0.6]);
      for (const b of [back, wing]) { k.box(DECK, b.w - 0.1, 0.05, b.d - 0.1, [b.x, 3.12, b.z]); merlons(k, b, wall, 0.24); }
      const look = { color: DARK, frame: LIME, arched: true } as const;
      k.on(back, '+z', () => k.within([0.95, 0, 0], 0, () => {
        k.windows(3.6, 5, 2, 0.34, 0.4, { y: 1.45, dy: 0.86, ...look });
        k.arcade(LIME, DARK, 3.6, 5, 1, 0.4);
        k.balcony(LIME, TEAL, 3.7, 0.36, -0.05, 1.94, 0.24, [-1]);
      }));
      k.on(wing, '+x', (w) => { k.windows(w, 4, 2, 0.34, 0.4, { y: 1.45, dy: 0.86, ...look }); k.arcade(LIME, DARK, w, 4, 1, 0.4); k.balcony(LIME, TEAL, w - 0.1, 0.36, -0.05, 1.94, 0.24, [1]); });
      k.on(back, '-z', (w) => k.windows(w, 8, 3, 0.32, 0.36, { y: 0.6, dy: 0.86, ...look }));
      k.on(wing, '-x', (w) => k.windows(w, 4, 3, 0.32, 0.36, { y: 0.6, dy: 0.86, ...look }));
      k.on(wing, '+z', (w) => k.windows(w, 3, 3, 0.32, 0.36, { y: 0.6, dy: 0.86, ...look }));
      for (const [x, z] of [[-2.55, -2.1], [2.55, -1.75], [-2.4, 2.1]]) {
        k.taper(0xffbd8c, [1.45, 1.45], [1.05, 1.05], 4, [x, 0.12, z]);
        merlons(k, { w: 1.12, h: 0, d: 1.12, x, y: 4.1, z }, 0xffbd8c, 0.2);
        k.on({ w: 1.16, h: 4, d: 1.16, x, y: 0.12, z }, 'all', () => { for (const s of [-0.24, 0.24]) k.box(DARK, 0.14, 0.46, 0.12, [s, 3.1, -0.01]); k.box(LIME, 0.8, 0.08, 0.17, [0, 2.86, 0]); });
      }
      k.box(LIME, 2.7, 0.08, 1.7, [1.3, 0.12, 1.1]);
      k.box(POOL, 2.4, 0.02, 1.4, [1.3, 0.2, 1.1]);
      for (const [x, c] of [[0.4, RED], [1.3, GOLD], [2.2, RED]] as const) { k.box(LIME, 0.04, 0.6, 0.04, [x, 0.12, 2.35]); k.taper(c, [0.72, 0.72], [0.04, 0.04], 0.2, [x, 0.68, 2.35]); }
      for (const [x, z] of [[-0.6, 0.6], [-0.6, 2.2], [3, 0.2], [3, 2.3]]) k.palm([x, 0.12, z], 1.9);
      k.dome(TEAL, 0.7, 0.62, [0.7, 3.17, -1.8], 12);
    },
  },
  {
    id: 'desert-mall',
    name: 'Shopping mall',
    size: 'block',
    landmark: true,
    footprint: [7, 6],
    note: 'Sandstone box with a glass barrel atrium, big shop signs and rows of coolers',
    draw(k) {
      apron(k, 7, 6, ASPHALT);
      const body = k.box(SAND, 6.2, 2.4, 4, [0, 0.12, -0.7]);
      k.band(body, CLAY, 0, 0.16, 0.04);
      flatRoof(k, body, CLAY, false, 0.26);
      k.vault(4.5, 1.8, 1, [0, 2.5, -0.6], DEEP_GLASS, SKY_GLASS, 'z', 8);
      for (let i = 0; i < 6; i++) k.arc(LIME, 1.8, 1, 0.1, 0.08, [0, 2.5, -2.7 + i * 0.86], 'z');
      const gate = k.box(LIME, 2.4, 2.9, 0.6, [0, 0.12, 1.4]);
      k.on(gate, '+z', () => { k.pane(1.5, 1.3, 0, 0.68, { color: SKY_GLASS, frame: STEEL, arched: true }); k.box(TEAL, 2.8, 0.1, 0.6, [0, 1.02, 0.3]); });
      k.on(body, '+z', () => {
        for (const [x, c] of [[-2.15, RED], [2.15, BLUE]] as const) {
          k.pane(1.5, 0.7, x, 0.5, { color: DEEP_GLASS, frame: STEEL });
          k.box(c, 1.3, 0.62, 0.12, [x, 1.4, 0.06]);
          k.box(LIME, 0.9, 0.16, 0.16, [x, 1.63, 0.07]);
        }
      });
      k.on(body, 'x', (w) => {
        for (const [i, c] of [GOLD, GREEN, 0xe07a9a].entries()) { const x = (i - 1) * (w / 3); k.box(c, 0.9, 0.6, 0.1, [x, 1.4, 0.05]); k.pane(0.9, 0.6, x, 0.5, { color: DEEP_GLASS, frame: STEEL }); }
      });
      k.on(body, '-z', () => { for (const x of [-2, 0, 2]) k.pane(1, 1, x, 0.54, { color: STEEL, frame: CLAY }); });
      for (const x of [-2.4, -1.5, 1.5, 2.4]) for (const z of [-2, -1, 0.1]) if (x !== -1.5 || z !== -1) k.aircon([x, 2.57, z], 0.62);
      k.pipe(STEEL, 0.12, 2.6, [-1.95, 2.67, -0.95], 'z', 8);
      for (const x of [-2.6, 2.6]) k.palm([x, 0.12, 2.3], 1.5);
      k.car(GREEN, [-1.2, 0.12, 2.3]);
      k.car(LIME, [1.1, 0.12, 2.3]);
    },
  },
];

const TOWER: BuildingDesign[] = [
  {
    id: 'desert-twin-towers',
    name: 'Twin apartment towers',
    size: 'tower',
    footprint: [8, 8],
    note: 'Two offset residential towers with balconies on a shared podium with a pool deck',
    draw(k) {
      apron(k, 8, 8);
      const podium = k.box(SAND, 7.2, 1.3, 7.2, [0, 0.12, 0]);
      k.on(podium, 'all', (w) => k.windows(w, 8, 1, 0.66, 0.7, { y: 0.56, color: DEEP_GLASS, frame: LIME }));
      flatRoof(k, podium, LIME, false, 0.2);
      for (const { x, z, h, c } of [{ x: 2.05, z: -2.05, h: 6, c: 0xf2a07a }, { x: -2.05, z: 1.95, h: 4.9, c: TEAL }]) {
        const body = k.box(LIME, 2.6, h, 2.6, [x, 1.42, z]);
        const rows = Math.round(h / 0.7);
        k.on(body, 'all', () => {
          k.box(c, 0.5, h + 0.3, 0.12, [0, 0, 0.05]);
          for (let r = 0; r < rows; r++) for (const s of [-1, 1]) {
            k.pane(0.7, 0.42, s * 0.78, 0.38 + r * 0.7, { color: DEEP_GLASS });
            if (r) k.box(CONCRETE, 0.96, 0.26, 0.3, [s * 0.78, r * 0.7 - 0.02, 0.15]);
          }
        });
        flatRoof(k, body, LIME, false, 0.24);
        k.box(c, 1.2, 0.5, 1.2, [x, 1.42 + h, z]);
        k.waterTank(LIME, [x + 0.85, 1.42 + h, z - 0.75], 0.24);
      }
      k.box(LIME, 2.4, 0.06, 1.7, [1.9, 1.45, 1.9]);
      k.box(POOL, 2, 0.03, 1.3, [1.9, 1.5, 1.9]);
      for (const p of [[-2.9, 1.47, -2.8], [-0.9, 1.47, -1], [0.3, 1.47, 2.9]] as Vec3[]) k.palm(p, 1.1);
      for (const x of [1.4, 2]) k.box(x < 1.5 ? GOLD : RED, 0.24, 0.08, 0.6, [x, 1.47, 0.6]);
    },
  },
  {
    id: 'desert-stepped-office',
    name: 'Stepped office',
    size: 'tower',
    footprint: [8, 8],
    note: 'Ziggurat of sandstone and blue glass with planted terraces',
    draw(k) {
      apron(k, 8, 8);
      const steps = [[7.2, 2, 3], [5.6, 2, 3], [4, 2, 3], [2.4, 1.2, 2]] as const;
      let y = 0.12;
      steps.forEach(([w, h, floors], i) => {
        const body = k.box(SAND, w, h, w, [0, y, 0]);
        glassBands(k, body, DEEP_GLASS, floors, 0.55);
        k.on(body, 'all', () => { const n = Math.round(w / 0.8); for (let c = 0; c <= n; c++) k.box(0xffe9c0, 0.16, h, 0.12, [(c / n - 0.5) * (w - 0.1), 0, 0.03]); });
        y += h;
        k.parapet(body, 0xffe9c0, DECK, 0.2, 0.14);
        const e = w * 0.5 - 0.42;
        if (i < 3) for (const [a, b] of [[e, e], [-e, e], [e, -e], [-e, -e], [e, 0], [0, e]]) k.bush(GREEN, 0.27, [a, y + 0.05, b]);
      });
      k.taper(TEAL, [2.2, 2.2], [0.1, 0.1], 0.7, [0, y, 0]);
      k.on({ w: 7.2, h: 2, d: 7.2, x: 0, y: 0.12, z: 0 }, 'all', () => { k.box(0xffe9c0, 1.6, 1.5, 0.3, [0, 0, 0.1]); k.within([0, 0, 0.26], 0, () => k.door(0.9, 0.8, 0, DEEP_GLASS, TEAL, true)); });
    },
  },
  {
    id: 'desert-round-tower',
    name: 'Round tower',
    size: 'tower',
    footprint: [7, 7],
    note: 'Cylinder of dark glass wrapped in white fins, with a ring-shaped sky lobby',
    draw(k) {
      apron(k, 7, 7);
      k.drum(SAND, 3.1, 1.2, [0, 0.12, 0], 20);
      k.drum(DEEP_GLASS, 3.13, 0.62, [0, 0.36, 0], 20);
      k.drum(LIME, 3.2, 0.14, [0, 1.3, 0], 20);
      k.drum(SKY_GLASS, 2.1, 5.3, [0, 1.44, 0], 18);
      for (let i = 0; i < 7; i++) k.drum(LIME, 2.2, 0.12, [0, 1.95 + i * 0.7, 0], 18);
      for (let i = 0; i < 12; i++) {
        const a = (i / 12) * Math.PI * 2;
        k.box(LIME, 0.12, 5.6, 0.42, [Math.sin(a) * 2.2, 1.44, Math.cos(a) * 2.2], [0, a, 0]);
      }
      k.drum(GOLD, 2.55, 0.12, [0, 5.05, 0], 18);
      k.drum(DEEP_GLASS, 2.5, 0.5, [0, 5.17, 0], 18);
      k.drum(GOLD, 2.55, 0.12, [0, 5.67, 0], 18);
      k.drum(DECK, 1.95, 0.05, [0, 6.74, 0], 18);
      k.drum(LIME, 1, 0.6, [0, 6.78, 0], 14);
      k.drum(TEAL, 0.95, 0.08, [0, 7.38, 0], 14);
      for (const [x, z] of [[2.8, 2.8], [2.8, -2.8], [-2.8, 2.8], [-2.8, -2.8]]) k.palm([x, 0.12, z], 1.6);
      k.within([0, 0.12, 3.1], 0, () => { k.box(GOLD, 1.5, 0.1, 0.5, [0, 0.86, 0]); });
    },
  },
  {
    id: 'desert-slab-tower',
    name: 'Slab apartment tower',
    size: 'tower',
    footprint: [9, 6],
    note: 'Long high-rise wall of homes: colour-blocked balconies and shops at street level',
    draw(k) {
      apron(k, 9, 6);
      const shops = k.box(CONCRETE, 8.3, 1.1, 4.6, [0, 0.12, 0]);
      k.on(shops, 'all', (w) => {
        const n = Math.round(w / 1.15);
        for (let i = 0; i < n; i++) { const x = (i - (n - 1) / 2) * (w / n); k.pane(0.8, 0.6, x, 0.42, { color: DARK, frame: LIME }); k.awning([RED, TEAL, GOLD][i % 3], 0.95, 0.36, x, 0.98, 0.18); }
      });
      flatRoof(k, shops, LIME, false, 0.16);
      const body = k.box(LIME, 7.6, 5.8, 2.7, [0, 1.22, -0.3]);
      const tints = [0xf2a07a, GOLD, 0x8cc8d8, 0xffe0b8];
      k.on(body, 'z', (w) => {
        for (let r = 0; r < 8; r++) for (let c = 0; c < 8; c++) {
          const x = (c - 3.5) * (w / 8);
          k.pane(0.56, 0.4, x, 0.42 + r * 0.72, { color: DEEP_GLASS });
          if ((c + (r >> 1)) % 3) k.box(tints[(c + (r >> 1)) % 4], 0.88, 0.28, 0.32, [x, r * 0.72 - 0.02, 0.16]);
        }
        for (const x of [-1, 1]) k.box(0xffe0b8, 0.3, 6.1, 0.4, [x * w * 0.25, 0, 0.18]);
      });
      k.on(body, 'x', (w) => k.windows(w, 2, 8, 0.4, 0.36, { y: 0.44, dy: 0.72, color: DEEP_GLASS, frame: CONCRETE }));
      flatRoof(k, body, CONCRETE, false, 0.26);
      for (let i = 0; i < 4; i++) k.waterTank(i % 2 ? BLUE : LIME, [-3 + i * 0.7, 7.05, -0.7], 0.26);
      k.box(LIME, 1.6, 0.6, 1.3, [1.9, 7.05, -0.3]);
      for (const x of [-0.2, 0.6]) k.dish([x, 7.05, 0.4], 0.28);
      for (const x of [-3.5, 0, 3.5]) k.palm([x, 1.27, 1.85], 0.9);
    },
  },
  {
    id: 'desert-lattice-office',
    name: 'Lattice office',
    size: 'tower',
    footprint: [7, 7],
    note: 'Glass tower behind a gold diamond sunscreen, with a notch cut out for a sky garden',
    draw(k) {
      apron(k, 7, 7);
      const podium = k.box(LIME, 6.2, 1.2, 6.2, [0, 0.12, 0]);
      k.on(podium, 'all', (w) => k.windows(w, 6, 1, 0.76, 0.7, { y: 0.54, color: DEEP_GLASS, frame: STEEL }));
      flatRoof(k, podium, LIME, false, 0.16);
      const low = k.box(SKY_GLASS, 4.4, 2.6, 4.4, [0, 1.32, 0]);
      k.box(LIME, 2.9, 0.9, 2.9, [0, 3.92, 0]);
      const high = k.box(SKY_GLASS, 4.4, 2.3, 4.4, [0, 4.82, 0]);
      for (const x of [-2, 2]) for (const z of [-2, 2]) k.box(LIME, 0.24, 0.9, 0.24, [x, 3.92, z]);
      for (const b of [low, high]) {
        k.band(b, LIME, 0, 0.12, 0.12);
        k.band(b, LIME, b.h - 0.12, 0.12, 0.12);
        k.on(b, 'all', (w) => {
          const [n, m] = [5, b === low ? 3 : 2];
          const [cw, ch] = [w / n, (b.h - 0.24) / m];
          const [len, a] = [Math.hypot(cw, ch), Math.atan2(cw, ch)];
          for (let i = 0; i < n; i++) for (let j = 0; j < m; j++) for (const s of [-1, 1]) {
            k.box(GOLD, 0.08, len, 0.07, [(i + 0.5 - n / 2) * cw, 0.12 + (j + 0.5) * ch - len / 2, 0.06], [0, 0, s * a]);
          }
        });
      }
      for (const [x, z] of [[1.75, 1.75], [1.75, 0], [0, 1.75], [1.75, -1.75], [-1.75, 1.75]]) k.bush(GREEN, 0.32, [x, 3.95, z]);
      flatRoof(k, high, LIME, false, 0.2);
      k.box(STEEL, 1.6, 0.5, 1.4, [-0.6, 7.15, -0.5]);
      k.drum(GOLD, 0.9, 0.05, [1, 7.17, 0.9], 12);
      for (const p of [[2.7, 1.37, 2.7], [-2.7, 1.37, 2.7], [2.7, 1.37, -2.7]] as Vec3[]) k.palm(p, 1);
    },
  },
  {
    id: 'desert-sail-hotel',
    name: 'Sail hotel',
    size: 'tower',
    landmark: true,
    footprint: [8, 7],
    note: 'Curved white sail over a blue glass wedge, beside a wave-shaped pool',
    draw(k) {
      apron(k, 8, 7, 0xe6d3ac);
      const podium = k.box(LIME, 6.8, 1, 5.4, [-0.3, 0.12, -0.4]);
      k.on(podium, 'all', (w) => k.windows(w, 8, 1, 0.5, 0.5, { y: 0.48, color: DEEP_GLASS, frame: GOLD, arched: true }));
      flatRoof(k, podium, LIME, false, 0.16);
      const line: [number, number][] = Array.from({ length: 9 }, (_, i) => {
        const t = i / 8;
        return [-2.3 + (1 - t * t) * 4.6, t * 6.5];
      });
      for (let i = 0; i < 8; i++) {
        const [[a, y0], [b, y1]] = [line[i], line[i + 1]];
        k.extrude(SKY_GLASS, [[-2.3, y0], [a, y0], [b + 0.001, y1], [-2.3, y1]], 2.5, [0, 1.12, -0.5], 'z');
        for (const z of [-1.85, 0.85]) k.extrude(LIME, [[a - 0.1, y0], [a + 0.2, y0], [b + 0.2, y1], [b - 0.1, y1]], 0.26, [0, 1.12, z], 'z');
        k.box(LIME, a + 2.3, 0.09, 2.62, [(a - 2.3) / 2, 1.12 + y0, -0.5]);
        k.extrude(LIME, [[a, y0], [a + 0.1, y0], [(a + b) / 2 + 0.1, (y0 + y1) / 2], [(a + b) / 2, (y0 + y1) / 2]], 2.5, [0, 1.12, -0.5], 'z');
      }
      k.box(LIME, 0.36, 6.75, 2.96, [-2.4, 1.12, -0.5]);
      k.drum(GOLD, 0.85, 0.12, [-1.9, 5.4, 1.4], 12);
      k.box(LIME, 0.3, 0.2, 1.6, [-2.2, 5.24, 0.9]);
      k.drum(LIME, 0.06, 0.55, [-2.4, 7.8, -0.5], 5, 0.02);
      k.box(POOL, 3, 0.05, 0.8, [-0.8, 0.1, 2.85]);
      k.drum(POOL, 0.62, 0.06, [1, 0.1, 2.7], 12);
      for (const [x, z] of [[-3.4, 2.8], [2.4, 2.8], [3.5, 2.6], [3.5, 0], [3.5, -2.6]]) k.palm([x, 0.12, z], 1.6);
    },
  },
  {
    id: 'desert-palace-hotel',
    name: 'Palace hotel',
    size: 'tower',
    landmark: true,
    footprint: [8, 8],
    note: 'Arabian-nights grand hotel: rose stone wings, tall pointed arches and five domes',
    draw(k) {
      apron(k, 8, 8, 0xe6d3ac);
      const rose = 0xffc7a0;
      const base = k.box(rose, 7, 2.2, 7, [0, 0.12, 0]);
      k.band(base, LIME, 2.04, 0.16, 0.1);
      k.box(DECK, 6.8, 0.05, 6.8, [0, 2.32, 0]);
      merlons(k, base, LIME, 0.4);
      const look = { color: DARK, frame: LIME, arched: true } as const;
      k.on(base, 'all', () => { for (const x of [-1.8, 1.8]) k.windows(1.2, 2, 2, 0.34, 0.42, { y: 0.55, dy: 0.95, x, ...look }); });
      const mid = k.box(rose, 4.8, 2.7, 4.8, [0, 2.32, 0]);
      k.band(mid, LIME, 2.56, 0.16, 0.1);
      k.on(mid, 'all', (w) => k.windows(w, 5, 3, 0.38, 0.4, { y: 0.5, dy: 0.84, ...look }));
      k.on(base, 'all', () => {
        k.box(LIME, 2.1, 3.1, 0.3, [0, 0, 0.05]);
        k.within([0, 0, 0.21], 0, () => { k.pane(1.4, 1.5, 0, 0.78, { color: TEAL, arched: true }); k.within([0, 0, 0.03], 0, () => k.pane(0.86, 0.9, 0, 0.58, { color: DARK, frame: GOLD, arched: true })); k.pane(1.6, 0.18, 0, 2.7, { color: GOLD }); });
      });
      for (const x of [-3, 3]) for (const z of [-3, 3]) {
        k.drum(LIME, 0.62, 3.5, [x, 0.12, z], 8);
        k.drum(GOLD, 0.7, 0.12, [x, 3.5, z], 8);
        k.lathe(TEAL, [[0.6, 0], [0.7, 0.24], [0.56, 0.55], [0.2, 0.86], [0, 1.1]], [x, 3.62, z], 10);
        k.box(GOLD, 0.05, 0.3, 0.05, [x, 4.66, z]);
      }
      k.box(DECK, 4.6, 0.05, 4.6, [0, 5.02, 0]);
      merlons(k, mid, LIME, 0.4);
      bigDome(k, GOLD, 1.35, [0, 5.02, 0], 0.5);
    },
  },
  {
    id: 'desert-broadcast-centre',
    name: 'Broadcast centre',
    size: 'tower',
    landmark: true,
    footprint: [8, 7],
    note: 'Television studios under a red-and-white mast, a huge screen and satellite dishes',
    draw(k) {
      apron(k, 8, 7, ASPHALT);
      const studio = k.box(CONCRETE, 6.8, 1.9, 5.2, [-0.2, 0.12, -0.5]);
      glassBands(k, studio, DEEP_GLASS, 2, 0.45);
      flatRoof(k, studio, LIME, false, 0.24);
      const block = k.box(LIME, 2.6, 4.9, 3.4, [1.6, 0.12, -0.8]);
      glassBands(k, block, SKY_GLASS, 7, 0.5);
      flatRoof(k, block, LIME, false, 0.22);
      k.on(block, '+z', () => { k.box(DARK, 2.1, 1.5, 0.16, [0, 2.9, 0.08]); k.within([0, 0, 0.17], 0, () => { k.pane(1.9, 1.3, 0, 3.65, { color: 0x3fb8e8 }); k.pane(0.6, 0.6, -0.4, 3.62, { color: GOLD }); k.pane(1.9, 0.26, 0, 3.13, { color: RED }); }); });
      k.on(block, '+x', () => { k.box(RED, 0.8, 4.3, 0.14, [0, 0.4, 0.06]); });
      for (let i = 0; i < 6; i++) k.taper(i % 2 ? LIME : RED, [1.1 - i * 0.16, 1.1 - i * 0.16], [0.94 - i * 0.16, 0.94 - i * 0.16], 0.86, [-1.9, 2.02 + i * 0.86, -1.3]);
      k.drum(LIME, 0.75, 0.24, [-1.9, 5.3, -1.3], 12);
      k.drum(DEEP_GLASS, 0.7, 0.26, [-1.9, 5.54, -1.3], 12);
      k.drum(RED, 0.75, 0.1, [-1.9, 5.8, -1.3], 12);
      k.box(RED, 0.07, 0.9, 0.07, [-1.9, 7.1, -1.3]);
      for (const [x, z, r] of [[-2.7, 0.9, 0.62], [-1, 0.9, 0.62], [-0.4, -1.7, 0.45]]) {
        k.drum(STEEL, 0.16, 0.5, [x, 2.05, z], 6);
        k.within([x, 2.5, z], 0, () => { k.lathe(LIME, [[0, 0], [r * 0.6, 0.12], [r, 0.4], [r * 0.6, 0.16], [0, 0.04]], [0, 0, 0], 12); k.box(RED, 0.05, 0.55, 0.05, [0, 0.03, 0]); });
      }
      k.aircon([2, 5.07, -1.4], 0.8);
      k.box(LIME, 1.3, 0.62, 0.62, [-2.3, 0.26, 2.75]);
      k.box(DARK, 1.2, 0.14, 0.56, [-2.3, 0.12, 2.75]);
      k.box(RED, 1.32, 0.14, 0.64, [-2.3, 0.5, 2.75]);
      k.car(BLUE, [0, 0.12, 2.75]);
      k.car(GOLD, [1.8, 0.12, 2.75]);
    },
  },
];

export const DESERT_DESIGNS: readonly BuildingDesign[] = [...SMALL, ...LARGE, ...BLOCK, ...TOWER];
