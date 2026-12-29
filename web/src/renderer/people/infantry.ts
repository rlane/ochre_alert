import { Joint, TEAM, TEAM_DARK } from './figure';
import { RIG, RUN, type PersonDesign } from './designs';
import { belt, head, helmet, holdingArms, legs, rifle, shoulders, SKIN } from './outfit';

export const TANK_HUNTER: PersonDesign = {
  id: 'rocketeer',
  name: 'Tank hunter',
  note: 'A rifle in hand and a large bazooka across the back, so that one sees why tanks should worry.',
  walk: 'Long, bounding strides, the launcher bounces',
  rig: { ...RIG, hip: 0.45, knee: 0.255 },
  gait: { ...RUN, cycle: 1.75, swing: 0.95, knee: 1.3, hop: 0.12 },
  draw(f) {
    legs(f, { trousers: 0x8b9178, boots: 0x5c5142, shaft: 0.12 });
    f.on(Joint.Pelvis).prism([0.17, 0.22], 0.12, [0, 0.44, 0], 0x8b9178);
    f.on(Joint.Torso).prism([0.175, 0.23], 0.36, [0, 0.64, 0], TEAM, { top: [1.05, 1.15] });
    f.box([0.39, 0.12, 0.3], [0, 0.58, 0], 0x3c4036);
    belt(f, 0.49, [0.19, 0.25], 0x3c3226);
    shoulders(f, 0.79, 0.28, [0.2, 0.09, 0.15], TEAM_DARK);
    holdingArms(f, { sleeve: 0x6a6f5c, glove: 0x5c5142 });
    rifle(f, 'carbine');
    f.on(Joint.Load)
      .tube([-0.27, 0.42, -0.34], [-0.27, 1.08, 0.3], 0.085, 0x687250, 0.085, 8)
      .tube([-0.27, 1.05, 0.27], [-0.27, 1.14, 0.36], 0.09, 0x2a2f24, 0.125, 8)
      .tube([-0.27, 0.47, -0.29], [-0.27, 0.38, -0.38], 0.09, 0x2a2f24, 0.115, 8)
      .tube([-0.27, 0.72, -0.05], [-0.27, 0.81, 0.04], 0.095, 0xf4c430, 0.095, 8);
    head(f, 0.92, SKIN[2]);
    helmet(f, 0.95, TEAM, 0x3c4036, 0.195);
  },
};

export const TANK_HUNTER_BAZOOKA: PersonDesign = {
  id: 'rocketeer_bazooka',
  name: 'Tank hunter (bazooka)',
  note: 'Carbine slung across the back, bazooka shouldered forward with a laser designator.',
  walk: 'Steady braced stance while aiming or packing the launcher',
  rig: { ...RIG, hip: 0.45, knee: 0.255 },
  gait: { ...RUN, cycle: 1.75, swing: 0.95, knee: 1.3, hop: 0.12 },
  draw(f) {
    legs(f, { trousers: 0x8b9178, boots: 0x5c5142, shaft: 0.12 });
    f.on(Joint.Pelvis).prism([0.17, 0.22], 0.12, [0, 0.44, 0], 0x8b9178);
    f.on(Joint.Torso).prism([0.175, 0.23], 0.36, [0, 0.64, 0], TEAM, { top: [1.05, 1.15] });
    f.box([0.39, 0.12, 0.3], [0, 0.58, 0], 0x3c4036);
    belt(f, 0.49, [0.19, 0.25], 0x3c3226);
    shoulders(f, 0.79, 0.28, [0.2, 0.09, 0.15], TEAM_DARK);
    holdingArms(f, {
      sleeve: 0x6a6f5c,
      glove: 0x5c5142,
      left: [0.46, 0.7, 0.21],
      right: [0.18, 0.68, 0.26],
    });
    // Bazooka launcher shouldered horizontally forward along +X on Joint.Torso
    f.on(Joint.Torso)
      .tube([-0.42, 0.72, 0.23], [0.84, 0.72, 0.23], 0.082, 0x687250, 0.082, 8)
      .tube([0.82, 0.72, 0.23], [0.94, 0.72, 0.23], 0.088, 0x2a2f24, 0.11, 8)
      .tube([-0.38, 0.72, 0.23], [-0.52, 0.72, 0.23], 0.088, 0x2a2f24, 0.125, 8)
      .tube([0.34, 0.72, 0.23], [0.48, 0.72, 0.23], 0.092, 0xf4c430, 0.092, 8)
      .box([0.14, 0.05, 0.05], [0.68, 0.65, 0.3], 0x2b323c)
      .box([0.03, 0.04, 0.04], [0.76, 0.65, 0.3], 0xff2b2b);
    // Compact carbine slung diagonally across back
    f.on(Joint.Load)
      .tube([-0.26, 0.48, -0.22], [-0.26, 0.9, 0.18], 0.036, 0x3d4652, 0.036, 6)
      .box([0.08, 0.26, 0.08], [-0.26, 0.62, -0.08], 0x2b323c, { rx: 0.75 });
    head(f, 0.92, SKIN[2]);
    helmet(f, 0.95, TEAM, 0x3c4036, 0.195);
  },
};
