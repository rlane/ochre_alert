import { Joint, TEAM, TEAM_DARK } from '../../web/src/renderer/people/figure';
import { BRIGHT_STEEL, FOREMAN, hardHat, SAFETY_YELLOW } from '../../web/src/renderer/people/engineers';
import { RIG, RUN, type PersonDesign } from '../../web/src/renderer/people/designs';
import { belt, eachSide, GUNMETAL, head, helmet, holdingArms, LEATHER, legs, SKIN, STEEL, swingingArm, WOOD } from '../../web/src/renderer/people/outfit';

/** The first one is in the game. */
export const ENGINEERS: readonly PersonDesign[] = [
  FOREMAN,
  {
    id: 'briefcase',
    name: 'Field engineer',
    note: 'A nod to Red Alert 2: tidy team-coloured uniform, hard hat, goggles and a silver equipment case.',
    walk: 'Hurried trot, the case swings',
    rig: RIG,
    gait: { ...RUN, cycle: 1.15, swing: 0.7, knee: 1.1, hop: 0.045, lean: 0.12, arms: 0.7 },
    draw(f) {
      legs(f, { trousers: 0x7f8a99, boots: 0x4a525d, shaft: 0.12 });
      f.on(Joint.Pelvis).prism([0.17, 0.22], 0.12, [0, 0.44, 0], TEAM);
      f.on(Joint.Torso).prism([0.18, 0.235], 0.37, [0, 0.63, 0], TEAM, { top: [1.02, 1.12] });
      f.box([0.03, 0.34, 0.05], [0.185, 0.64, 0], 0xeef1f4, { rz: 0.02 });
      f.box([0.03, 0.09, 0.09], [0.19, 0.71, -0.12], 0xeef1f4);
      belt(f, 0.5, [0.195, 0.25], 0x2a2f36, SAFETY_YELLOW);
      const arms = { sleeve: TEAM, glove: 0x2a2f36 } as const;
      swingingArm(f, -1, arms, 0.18);
      const [x, y, z] = swingingArm(f, 1, arms, 0.06);
      f.box([0.44, 0.29, 0.12], [x, y - 0.17, z + 0.02], 0xc3ced9);
      f.box([0.45, 0.035, 0.13], [x, y - 0.13, z + 0.02], GUNMETAL);
      f.box([0.16, 0.06, 0.05], [x, y, z + 0.02], GUNMETAL);
      f.on(Joint.Load).box([0.14, 0.24, 0.28], [-0.25, 0.65, 0], 0x4b5561);
      f.box([0.15, 0.06, 0.29], [-0.25, 0.7, 0], SAFETY_YELLOW);
      head(f, 0.92, SKIN[1]);
      hardHat(f, 0.965);
      f.box([0.05, 0.06, 0.2], [0.125, 0.92, 0], 0x18202a);
    },
  },
  {
    id: 'welder',
    name: 'Welder',
    note: 'Face shield, leather apron, two gas bottles on the back and a cutting torch with a lit tip.',
    walk: 'Steady walk, the bottles bounce',
    rig: { ...RIG, hipZ: 0.125 },
    gait: { ...RUN, cycle: 1.25, swing: 0.62, knee: 0.95, hop: 0.02, sway: 0.025, lean: 0.1, twist: 0.1 },
    draw(f) {
      legs(f, { trousers: TEAM_DARK, boots: 0x62513f, thick: 0.19 });
      f.on(Joint.Pelvis).prism([0.18, 0.23], 0.12, [0, 0.43, 0], TEAM_DARK);
      eachSide((s) => f.on(Joint.Skirt, s).box([0.04, 0.25, 0.16], [0.17, 0.36, s * 0.082], 0x96622f));
      f.on(Joint.Torso).prism([0.18, 0.235], 0.36, [0, 0.63, 0], TEAM, { top: [1.05, 1.15] });
      f.box([0.05, 0.3, 0.27], [0.19, 0.62, 0], 0x96622f, { top: [1, 0.8] });
      belt(f, 0.49, [0.2, 0.25], 0x4a3018);
      holdingArms(f, { sleeve: TEAM, glove: 0xb9793f, thick: 0.145, left: [0.36, 0.52, 0.06], right: [0.28, 0.53, 0.24] });
      f.tube([0.18, 0.5, 0.24], [0.58, 0.58, 0.2], 0.035, STEEL);
      f.tube([0.58, 0.58, 0.2], [0.68, 0.53, 0.19], 0.045, 0xc98a3a, 0.025);
      f.box([0.05, 0.05, 0.05], [0.7, 0.52, 0.19], 0x9ff4ff);
      f.on(Joint.Load);
      eachSide((s) => {
        const color = s < 0 ? 0xd63939 : 0xe9eef3;
        f.tube([-0.27, 0.42, s * 0.105], [-0.27, 0.86, s * 0.105], 0.095, color, 0.095, 8);
        f.tube([-0.27, 0.86, s * 0.105], [-0.27, 0.95, s * 0.105], 0.08, color, 0.035, 8);
      });
      f.box([0.05, 0.05, 0.42], [-0.34, 0.6, 0], GUNMETAL);
      head(f, 0.92, SKIN[0]);
      f.dome([0.2, 0.18, 0.18], [-0.02, 0.96, 0], SAFETY_YELLOW);
      f.box([0.07, 0.29, 0.27], [0.155, 0.92, 0], 0x353d47, { top: [1, 0.86], rz: -0.08 });
      f.box([0.02, 0.07, 0.19], [0.2, 0.965, 0], 0x52e08a, { rz: -0.08 });
    },
  },
  {
    id: 'sapper',
    name: 'Sapper',
    note: 'A soldier who builds: yellow-banded big rucksack with spade and pickaxe, cable reel at the side.',
    walk: 'Loaded jog under the rucksack',
    rig: RIG,
    gait: { ...RUN, cycle: 1.2, swing: 0.66, knee: 1.05, hop: 0.03, sway: 0.02, lean: 0.2, arms: 0.65 },
    draw(f) {
      legs(f, { trousers: 0xa39a78, boots: 0x6b5138, shaft: 0.13, kneePads: 0x6b5138 });
      f.on(Joint.Pelvis).prism([0.17, 0.22], 0.12, [0, 0.44, 0], 0xa39a78);
      f.on(Joint.Torso).prism([0.175, 0.23], 0.36, [0, 0.64, 0], TEAM, { top: [1.05, 1.15] });
      eachSide((s) => f.box([0.385, 0.33, 0.055], [0, 0.66, s * 0.125], 0x6b604a));
      belt(f, 0.49, [0.195, 0.25], 0x6b604a, SAFETY_YELLOW);
      const arms = { sleeve: TEAM, glove: 0x6b604a } as const;
      const [x, y, z] = swingingArm(f, 1, arms, 0.16);
      f.bar([x - 0.08, y, z], [x + 0.3, y + 0.05, z], 0.05, WOOD);
      f.box([0.12, 0.13, 0.2], [x + 0.33, y + 0.05, z], STEEL);
      swingingArm(f, -1, arms, 0.18);
      f.on(Joint.Load).box([0.25, 0.42, 0.42], [-0.32, 0.68, 0], TEAM_DARK, { top: [0.82, 0.9] });
      f.box([0.24, 0.1, 0.44], [-0.31, 0.89, 0], SAFETY_YELLOW, { top: [0.8, 0.94] });
      f.bar([-0.47, 0.42, 0.08], [-0.45, 0.95, 0.08], 0.045, WOOD);
      f.box([0.035, 0.22, 0.17], [-0.45, 1.03, 0.08], STEEL, { top: [1, 0.7] });
      f.bar([-0.47, 0.42, -0.1], [-0.45, 1.05, -0.1], 0.045, WOOD);
      f.bar([-0.45, 1.05, -0.3], [-0.45, 1.05, 0.0], 0.055, GUNMETAL);
      f.tube([-0.3, 0.5, -0.22], [-0.3, 0.5, -0.33], 0.12, 0xe07b2a, 0.12, 8);
      head(f, 0.92, SKIN[2]);
      helmet(f, 0.955, 0x7d7855, 0x5f5b40, 0.2);
      f.prism([0.225, 0.208], 0.06, [0, 0.995, 0], SAFETY_YELLOW);
    },
  },
  {
    id: 'loader',
    name: 'Loader rig',
    note: 'Works in a yellow powered frame with two steel claws and a warning light. The biggest silhouette.',
    walk: 'Heavy mechanical stomp',
    rig: { hipZ: 0.18, hip: 0.46, knee: 0.26, ankle: 0.1 },
    gait: { ...RUN, cycle: 1.35, swing: 0.55, knee: 0.85, hop: 0.01, sway: 0.035, lean: 0.05, twist: 0.08, arms: 0.35 },
    draw(f) {
      legs(f, { trousers: 0x616c7a, boots: SAFETY_YELLOW, thick: 0.19, shaft: 0.14, kneePads: SAFETY_YELLOW });
      f.on(Joint.Pelvis).box([0.26, 0.1, 0.48], [-0.02, 0.48, 0], 0x616c7a);
      f.on(Joint.Torso).prism([0.17, 0.21], 0.36, [0, 0.69, 0], TEAM, { top: [1.05, 1.12] });
      f.box([0.05, 0.16, 0.3], [0.175, 0.62, 0], 0x616c7a);
      eachSide((s) => {
        f.bar([0.2, 0.55, s * 0.24], [-0.1, 0.96, s * 0.24], 0.07, SAFETY_YELLOW);
        f.box([0.28, 0.17, 0.2], [-0.02, 0.86, s * 0.37], TEAM, { top: [0.82, 0.85] });
      });
      eachSide((s) => {
        const [z, y] = [s * 0.42, 0.8];
        f.on(Joint.Arm, s, [0, y]);
        f.bar([0, y, z], [0.02, 0.58, z], 0.13, 0x616c7a);
        f.bar([0.0, 0.58, z], [0.4, 0.52, z], 0.15, SAFETY_YELLOW, 0.12);
        f.box([0.1, 0.16, 0.18], [0.44, 0.515, z], 0x616c7a);
        for (const t of [-1, 1]) f.bar([0.47, 0.515 + t * 0.06, z], [0.64, 0.515 + t * 0.045, z], 0.06, BRIGHT_STEEL);
      });
      f.on(Joint.Load).box([0.22, 0.42, 0.42], [-0.29, 0.75, 0], TEAM, { top: [0.85, 0.9] });
      f.box([0.23, 0.07, 0.43], [-0.29, 0.86, 0], SAFETY_YELLOW);
      f.tube([-0.33, 0.95, 0.12], [-0.33, 1.12, 0.12], 0.045, GUNMETAL);
      f.tube([-0.3, 0.95, -0.12], [-0.3, 1.05, -0.12], 0.05, 0xff8c1a);
      head(f, 0.98, SKIN[1], 0.23);
      hardHat(f, 1.02, 0.18);
    },
  },
  {
    id: 'builder',
    name: 'Toy builder',
    note: 'Partner of the toy soldier: big head, big boots, and an oversized wrench on the shoulder.',
    walk: 'Bouncy, high knees',
    rig: { hipZ: 0.14, hip: 0.32, knee: 0.2, ankle: 0.1 },
    gait: { ...RUN, cycle: 1.0, swing: 0.8, knee: 1.1, hop: 0.075, sway: 0.03, lean: 0.06, twist: 0.18, arms: 0.8 },
    draw(f) {
      legs(f, { trousers: TEAM, boots: 0x94663c, thick: 0.21, shaft: 0.06 });
      f.on(Joint.Pelvis).prism([0.2, 0.25], 0.11, [0, 0.35, 0], TEAM);
      f.on(Joint.Torso).prism([0.195, 0.245], 0.32, [0, 0.52, 0], 0xf1ede2, { top: [0.98, 1.08] });
      f.box([0.42, 0.2, 0.32], [0, 0.48, 0], TEAM);
      eachSide((s) => f.box([0.42, 0.3, 0.06], [0, 0.54, s * 0.12], TEAM));
      belt(f, 0.39, [0.225, 0.275], LEATHER, SAFETY_YELLOW);
      swingingArm(f, -1, { sleeve: 0xf1ede2, glove: 0xb9793f, thick: 0.16, shoulder: [0.62, 0.29] }, 0.14);
      f.on(Joint.Torso);
      f.bar([0, 0.62, 0.29], [0.08, 0.42, 0.36], 0.16, 0xf1ede2);
      f.bar([0.08, 0.42, 0.36], [0.28, 0.54, 0.34], 0.145, 0xf1ede2, 0.12);
      f.box([0.15, 0.15, 0.15], [0.29, 0.55, 0.34], 0xb9793f);
      f.bar([0.42, 0.47, 0.34], [-0.36, 0.86, 0.34], 0.085, BRIGHT_STEEL);
      f.box([0.12, 0.14, 0.26], [-0.4, 0.88, 0.34], BRIGHT_STEEL, { rz: -0.46 });
      eachSide((s) => f.box([0.17, 0.13, 0.08], [-0.51, 0.94, 0.34 + s * 0.09], BRIGHT_STEEL, { rz: -0.46 }));
      head(f, 0.84, SKIN[2], 0.34);
      eachSide((s) => f.box([0.02, 0.06, 0.05], [0.175, 0.83, s * 0.075], 0x1d2026));
      hardHat(f, 0.9, 0.265);
    },
  },
];
