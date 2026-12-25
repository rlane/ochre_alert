import { Joint, TEAM, type Figure, type Vec3 } from './figure';
import { RIG, RUN, type PersonDesign } from './designs';
import { belt, eachSide, GUNMETAL, head, helmet, LEATHER, legs, SKIN, STEEL, swingingArm } from './outfit';

/** What tells engineers from infantry at every zoom level. */
export const SAFETY_YELLOW = 0xffc82e;
export const BRIGHT_STEEL = 0xd5dee8;

/** Open-ended, with its middle at `at`, and its jaw towards the front. */
export function wrench(f: Figure, [x, y, z]: Vec3, length: number, size: number): void {
  const end = x + length / 2;
  f.box([length, size * 0.42, size * 0.42], [x, y, z], BRIGHT_STEEL);
  f.box([size * 0.55, size * 0.5, size * 1.3], [end, y, z], BRIGHT_STEEL);
  eachSide((s) => f.box([size * 0.8, size * 0.5, size * 0.4], [end + size * 0.6, y, z + s * size * 0.46], BRIGHT_STEEL));
}

export function hardHat(f: Figure, y: number, size = 0.19): void {
  helmet(f, y, SAFETY_YELLOW, SAFETY_YELLOW, size);
  f.box([size * 1.15, 0.05, 0.06], [0, y + size * 0.95, 0], 0xffe08a, { top: [0.7, 0.8] });
  f.box([0.09, 0.03, size * 1.3], [size * 1.25, y - 0.005, 0], SAFETY_YELLOW);
}

export const FOREMAN: PersonDesign = {
  id: 'foreman',
  name: 'Foreman',
  note: 'Hard hat, team-coloured overalls, yellow braces, a wrench in one hand and a red toolbox in the other.',
  walk: 'Brisk walk, both arms swing',
  rig: RIG,
  gait: { ...RUN, cycle: 1.25, swing: 0.68, knee: 1, hop: 0.03, lean: 0.08, arms: 0.6 },
  draw(f) {
    legs(f, { trousers: TEAM, boots: 0x94663c, shaft: 0.1, thick: 0.19 });
    f.on(Joint.Pelvis).prism([0.18, 0.23], 0.13, [0, 0.44, 0], TEAM);
    f.on(Joint.Torso).prism([0.175, 0.23], 0.34, [0, 0.64, 0], 0xe9e4d8, { top: [1.05, 1.15] });
    f.box([0.38, 0.26, 0.34], [0, 0.61, 0], TEAM);
    eachSide((s) => f.box([0.4, 0.33, 0.055], [0, 0.67, s * 0.125], SAFETY_YELLOW));
    belt(f, 0.49, [0.2, 0.26], LEATHER, STEEL);
    eachSide((s) => f.box([0.13, 0.13, 0.06], [0.03, 0.44, s * 0.26], LEATHER));
    const arms = { sleeve: TEAM, glove: 0xb9793f } as const;
    const [x, y, z] = swingingArm(f, 1, arms, 0.18);
    wrench(f, [x + 0.12, y, z], 0.42, 0.13);
    const [bx, by, bz] = swingingArm(f, -1, arms, 0.05);
    f.box([0.36, 0.17, 0.17], [bx, by - 0.17, bz - 0.02], 0xd63939);
    f.box([0.37, 0.035, 0.18], [bx, by - 0.12, bz - 0.02], 0x8f1f24);
    f.box([0.16, 0.05, 0.04], [bx, by - 0.06, bz - 0.02], GUNMETAL);
    head(f, 0.92, SKIN[0]);
    hardHat(f, 0.965);
  },
};
