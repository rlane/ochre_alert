import { Joint, TEAM, TEAM_DARK } from '../../web/src/renderer/people/figure';
import { TANK_HUNTER } from '../../web/src/renderer/people';
import { RIG, RUN, type PersonDesign } from '../../web/src/renderer/people/designs';
import { belt, eachSide, GUNMETAL, head, helmet, holdingArms, LEATHER, legs, rifle, shoulders, SKIN, STEEL } from '../../web/src/renderer/people/outfit';

/** The first one is in the game. */
export const INFANTRY: readonly PersonDesign[] = [
  TANK_HUNTER,
  {
    id: 'rifleman',
    name: 'Rifleman',
    note: 'The classic GI: steel pot helmet, team-coloured jacket, webbing and a bedroll.',
    walk: 'Easy run',
    rig: RIG,
    gait: RUN,
    draw(f) {
      legs(f, { trousers: 0xa89f74, boots: 0x6b5138, shaft: 0.12 });
      f.on(Joint.Pelvis).prism([0.17, 0.22], 0.12, [0, 0.44, 0], 0xa89f74);
      f.on(Joint.Torso).prism([0.17, 0.23], 0.34, [0, 0.64, 0], TEAM, { top: [1.05, 1.16] });
      belt(f, 0.5, [0.19, 0.25], 0xcdb98a, 0xe5d9b6);
      eachSide((s) => {
        f.box([0.06, 0.1, 0.1], [0.18, 0.51, s * 0.11], 0xb7a273);
        f.box([0.37, 0.32, 0.045], [0, 0.665, s * 0.13], 0xcdb98a, { top: [1.05, 1] });
      });
      holdingArms(f, { sleeve: TEAM, glove: SKIN[0] });
      rifle(f, 'wood');
      f.on(Joint.Load).box([0.16, 0.26, 0.34], [-0.25, 0.65, 0], 0x8b8258);
      f.tube([-0.24, 0.83, -0.23], [-0.24, 0.83, 0.23], 0.075, TEAM_DARK);
      head(f, 0.92, SKIN[0]);
      helmet(f, 0.96, 0x7f8a5c, 0x5f6945, 0.2);
      f.prism([0.224, 0.208], 0.075, [0, 1.0, 0], TEAM, { top: [0.93, 0.93] });
    },
  },
  {
    id: 'conscript',
    name: 'Conscript',
    note: 'Long greatcoat in the team colour and a fur hat. A solid block of colour from any side.',
    walk: 'Marching stride, coat tails swing with the legs',
    rig: { ...RIG, hipZ: 0.1 },
    gait: { ...RUN, cycle: 1.45, swing: 0.8, knee: 0.7, hop: 0.025, lean: 0.06, twist: 0.16 },
    draw(f) {
      legs(f, { trousers: 0x77736c, boots: 0x54443a, shaft: 0.15, thick: 0.17 });
      f.on(Joint.Pelvis).prism([0.17, 0.22], 0.1, [0, 0.46, 0], TEAM_DARK);
      eachSide((s) => f.on(Joint.Skirt, s).box([0.38, 0.27, 0.235], [0, 0.34, s * 0.12], TEAM, { top: [0.86, 0.86] }));
      f.on(Joint.Torso).prism([0.17, 0.23], 0.34, [0, 0.66, 0], TEAM, { top: [1.05, 1.15] });
      eachSide((s) => f.box([0.02, 0.24, 0.03], [0.185, 0.67, s * 0.05], 0xe8c65a, { rz: 0.03 }));
      belt(f, 0.5, [0.19, 0.245], LEATHER, 0xe8c65a);
      f.prism([0.18, 0.2], 0.08, [0, 0.83, 0], 0x6b5644);
      holdingArms(f, { sleeve: TEAM, glove: 0x3a2d22, thick: 0.145 });
      rifle(f, 'wood');
      f.on(Joint.Load).box([0.12, 0.2, 0.26], [-0.23, 0.6, 0], LEATHER);
      f.tube([-0.2, 0.78, -0.2], [-0.2, 0.52, 0.22], 0.06, 0x9a8a70);
      head(f, 0.93, SKIN[0]);
      f.prism([0.19, 0.18], 0.13, [-0.01, 1.04, 0], 0x6b5644, { top: [0.92, 0.92] });
      f.prism([0.165, 0.155], 0.05, [-0.01, 1.12, 0], 0x4d3d30);
      eachSide((s) => f.box([0.13, 0.16, 0.05], [-0.02, 0.94, s * 0.14], 0x6b5644));
      f.box([0.03, 0.07, 0.07], [0.18, 1.04, 0], 0xe8c65a);
    },
  },
  {
    id: 'trooper',
    name: 'Assault trooper',
    note: 'Modern kit: plate carrier, goggles, knee pads and a short carbine. Team colour on helmet, chest and shoulders.',
    walk: 'Low, fast run, leaning in',
    rig: RIG,
    gait: { ...RUN, lean: 0.24, swing: 0.82, knee: 1.3 },
    draw(f) {
      legs(f, { trousers: 0x8993a0, boots: 0x4a535e, kneePads: 0x3c454e });
      f.on(Joint.Pelvis).prism([0.17, 0.21], 0.12, [0, 0.44, 0], 0x8993a0);
      f.on(Joint.Torso).prism([0.16, 0.22], 0.36, [0, 0.64, 0], 0x8993a0, { top: [1.05, 1.14] });
      f.box([0.4, 0.27, 0.36], [0, 0.67, 0], TEAM, { top: [0.9, 0.86] });
      eachSide((s) => f.box([0.07, 0.11, 0.12], [0.21, 0.57, s * 0.09], 0x2c333b));
      belt(f, 0.48, [0.185, 0.235], 0x3c454e);
      shoulders(f, 0.79, 0.29, [0.2, 0.1, 0.17]);
      holdingArms(f, { sleeve: 0x8993a0, glove: 0x4a535e });
      rifle(f, 'carbine');
      f.on(Joint.Load).box([0.15, 0.32, 0.3], [-0.26, 0.67, 0], 0x3a424b, { top: [0.8, 0.9] });
      f.bar([-0.28, 0.8, -0.11], [-0.33, 1.2, -0.13], 0.022, 0x15191e, 0.012);
      head(f, 0.92, SKIN[1]);
      f.dome([0.2, 0.19, 0.185], [-0.01, 0.95, 0], TEAM);
      eachSide((s) => f.box([0.16, 0.14, 0.05], [-0.02, 0.92, s * 0.155], 0x2c333b));
      f.box([0.06, 0.075, 0.25], [0.165, 0.985, 0], 0x14181d);
      f.box([0.02, 0.045, 0.2], [0.2, 0.99, 0], 0x7ce6fc);
      f.box([0.06, 0.07, 0.17], [0.125, 0.85, 0], 0x2c333b);
    },
  },
  {
    id: 'gunner',
    name: 'Heavy gunner',
    note: 'Broad and stocky with a box-fed machine gun, an ammunition pack and big round shoulders.',
    walk: 'Heavy jog, sways from side to side',
    rig: { ...RIG, hipZ: 0.14, hip: 0.4 },
    gait: { ...RUN, cycle: 1.2, swing: 0.6, knee: 0.95, hop: 0.02, sway: 0.035, lean: 0.12, twist: 0.1 },
    draw(f) {
      legs(f, { trousers: 0x848b96, boots: 0x4d555f, thick: 0.21, kneePads: STEEL });
      f.on(Joint.Pelvis).prism([0.2, 0.26], 0.13, [0, 0.42, 0], TEAM_DARK);
      f.on(Joint.Torso).prism([0.2, 0.26], 0.38, [0, 0.63, 0], TEAM_DARK, { top: [1.1, 1.18] });
      f.prism([0.23, 0.25], 0.24, [0.015, 0.68, 0], TEAM, { top: [0.95, 1.05] });
      belt(f, 0.46, [0.22, 0.28], 0x2a2e34, STEEL);
      eachSide((s) => f.dome([0.17, 0.15, 0.15], [0, 0.76, s * 0.31], TEAM));
      holdingArms(f, { sleeve: 0x848b96, glove: 0x4d555f, thick: 0.16, shoulder: [0.76, 0.32] });
      rifle(f, 'machine gun');
      f.on(Joint.Load).box([0.2, 0.4, 0.42], [-0.31, 0.66, 0], 0x5d6b43, { top: [0.85, 0.92] });
      f.box([0.21, 0.06, 0.43], [-0.31, 0.72, 0], 0xe0b83c);
      f.on(Joint.Torso).bar([-0.24, 0.5, 0.31], [0.12, 0.42, 0.33], 0.06, 0xe0b83c);
      head(f, 0.93, SKIN[1], 0.23);
      f.dome([0.21, 0.2, 0.2], [0, 0.95, 0], TEAM);
      f.box([0.32, 0.05, 0.07], [0, 1.12, 0], 0x4a525c);
      f.box([0.09, 0.08, 0.26], [0.155, 0.95, 0], 0x161b21);
      f.box([0.09, 0.1, 0.22], [0.12, 0.86, 0], 0x4a525c);
    },
  },
  {
    id: 'exo',
    name: 'Power armour',
    note: 'Fully armoured with a glowing visor, huge team-coloured pauldrons and a reactor on the back.',
    walk: 'Stomping stride',
    rig: { hipZ: 0.16, hip: 0.44, knee: 0.25, ankle: 0.1 },
    gait: { ...RUN, cycle: 1.4, swing: 0.62, knee: 0.9, hop: 0.012, sway: 0.03, lean: 0.08, twist: 0.08 },
    draw(f) {
      legs(f, { trousers: 0x6b7684, boots: 0x9aa6b4, thick: 0.2, shaft: 0.15, kneePads: TEAM });
      f.on(Joint.Pelvis).prism([0.18, 0.22], 0.14, [0, 0.45, 0], 0x6b7684);
      f.on(Joint.Torso).prism([0.17, 0.2], 0.2, [0, 0.58, 0], 0x6b7684);
      f.prism([0.21, 0.26], 0.3, [0, 0.74, 0], 0x9aa6b4, { top: [1, 1.12] });
      f.box([0.12, 0.17, 0.28], [0.17, 0.75, 0], TEAM, { top: [0.7, 1.1] });
      eachSide((s) => {
        f.dome([0.2, 0.19, 0.17], [0, 0.82, s * 0.36], TEAM);
        f.prism([0.205, 0.175], 0.045, [0, 0.82, s * 0.36], 0xd9e1ea);
      });
      f.on(Joint.Pelvis).box([0.05, 0.16, 0.2], [0.19, 0.42, 0], TEAM, { top: [1, 1.3] });
      holdingArms(f, { sleeve: 0x7c8896, glove: 0x6b7684, thick: 0.17, shoulder: [0.78, 0.36], left: [0.52, 0.55, 0.12] });
      rifle(f, 'bullpup');
      f.on(Joint.Load).box([0.18, 0.34, 0.36], [-0.29, 0.76, 0], TEAM, { top: [0.75, 0.8] });
      eachSide((s) => f.tube([-0.33, 0.66, s * 0.12], [-0.36, 1.02, s * 0.14], 0.055, GUNMETAL));
      f.box([0.03, 0.1, 0.1], [-0.38, 0.72, 0], 0x7ce6fc);
      f.on(Joint.Head).dome([0.17, 0.2, 0.155], [0, 1.0, 0], 0x9aa6b4, 0.75);
      f.box([0.07, 0.06, 0.21], [0.135, 1.01, 0], 0x8ff0ff);
      f.box([0.3, 0.08, 0.09], [-0.02, 1.17, 0], TEAM);
    },
  },
  {
    id: 'ranger',
    name: 'Ranger',
    note: 'Hooded poncho and a scoped long rifle. The poncho makes a clear team-coloured triangle from above.',
    walk: 'Light, long strides',
    rig: { ...RIG, hip: 0.45, knee: 0.255 },
    gait: { ...RUN, cycle: 1.5, swing: 0.86, knee: 1.25, hop: 0.05, lean: 0.18, twist: 0.1 },
    draw(f) {
      legs(f, { trousers: 0xa3916f, boots: 0x6e5134, thick: 0.155, shaft: 0.15 });
      f.on(Joint.Pelvis).prism([0.15, 0.19], 0.14, [0, 0.46, 0], 0xa3916f);
      f.on(Joint.Torso).prism([0.15, 0.2], 0.3, [0, 0.62, 0], 0x6f6650);
      f.prism([0.27, 0.36], 0.3, [-0.02, 0.69, 0], TEAM, { top: [0.48, 0.5] });
      f.prism([0.285, 0.375], 0.045, [-0.02, 0.555, 0], TEAM_DARK, { top: [0.96, 0.96] });
      belt(f, 0.49, [0.165, 0.21], LEATHER);
      holdingArms(f, { sleeve: 0x6f6650, glove: LEATHER, thick: 0.115, shoulder: [0.7, 0.24] });
      rifle(f, 'long');
      f.on(Joint.Load).box([0.13, 0.22, 0.25], [-0.27, 0.58, 0], 0x7a6a49);
      head(f, 0.93, SKIN[2], 0.21);
      f.dome([0.185, 0.21, 0.175], [-0.035, 0.95, 0], TEAM, 0.62, 8, { rz: 0.35 });
      f.box([0.05, 0.08, 0.2], [0.1, 0.87, 0], 0xcbb98d);
    },
  },
  {
    id: 'toy',
    name: 'Toy soldier',
    note: 'Big head, big boots, short body. The most cartoonish, and the easiest to read when zoomed out.',
    walk: 'Bouncy, high knees',
    rig: { hipZ: 0.14, hip: 0.32, knee: 0.2, ankle: 0.1 },
    gait: { ...RUN, cycle: 1.0, swing: 0.8, knee: 1.1, hop: 0.075, sway: 0.03, lean: 0.08, twist: 0.2 },
    draw(f) {
      legs(f, { trousers: 0x8a95a6, boots: 0x4f5661, thick: 0.21, shaft: 0.07 });
      f.on(Joint.Pelvis).prism([0.2, 0.25], 0.1, [0, 0.35, 0], 0x8a95a6);
      f.on(Joint.Torso).prism([0.2, 0.25], 0.32, [0, 0.52, 0], TEAM, { top: [0.98, 1.08] });
      belt(f, 0.41, [0.22, 0.27], 0xf1ede2, 0xf4c430);
      eachSide((s) => f.box([0.41, 0.3, 0.05], [0, 0.53, s * 0.11], 0xf1ede2));
      holdingArms(f, { sleeve: TEAM, glove: 0xf1ede2, thick: 0.16, shoulder: [0.62, 0.29], left: [0.52, 0.54, 0.16] });
      rifle(f, 'bullpup');
      f.on(Joint.Load).box([0.17, 0.26, 0.34], [-0.28, 0.54, 0], 0x7a5b3a);
      head(f, 0.84, SKIN[0], 0.34);
      eachSide((s) => f.box([0.02, 0.06, 0.05], [0.175, 0.83, s * 0.075], 0x1d2026));
      helmet(f, 0.9, TEAM, 0xf1ede2, 0.27);
    },
  },
];
