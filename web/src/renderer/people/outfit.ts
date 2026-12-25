import { Joint, TEAM, type Figure, type Paint, type Side, type Vec3 } from './figure';

/** Where the simulation starts bullets: `INF_MUZZLE_*` in `weapons.rs`. */
export const MUZZLE: Vec3 = [0.94, 0.56, 0.22];
export const STEEL = 0x94a3b8;
export const GUNMETAL = 0x2b323c;
export const LEATHER = 0x5b3d26;
export const WOOD = 0x8a5a33;
export const SKIN = [0xe2ac86, 0xb97a50, 0x7d4e32] as const;
const SIDES: readonly Side[] = [-1, 1];

export function eachSide(draw: (side: Side) => void): void {
  SIDES.forEach(draw);
}

interface LegOptions {
  trousers: Paint;
  boots: Paint;
  /** Thickness of the thigh. */
  thick?: number;
  /** Height of the boot's shaft. */
  shaft?: number;
  kneePads?: Paint;
}

export function legs(f: Figure, { trousers, boots, thick = 0.18, shaft = 0.1, kneePads }: LegOptions): void {
  const { hipZ, hip, knee, ankle } = f.rig;
  eachSide((side) => {
    const z = side * hipZ;
    f.on(Joint.Thigh, side).bar([0, hip + 0.04, z], [0, knee - 0.03, z], thick * 1.08, trousers, thick * 0.88);
    f.on(Joint.Shin, side).bar([0, knee + 0.03, z], [0, ankle, z], thick * 0.86, trousers, thick * 0.74);
    if (shaft > 0) f.box([thick * 0.98, shaft, thick * 0.98], [0, ankle + shaft / 2, z], boots);
    if (kneePads) f.box([0.06, 0.1, thick * 0.9], [thick * 0.44, knee + 0.01, z], kneePads);
    f.on(Joint.Foot, side).box([thick * 1.6, ankle, thick * 1.05], [thick * 0.26, ankle / 2, z], boots, {
      top: [0.8, 0.92],
    });
  });
}

interface ArmOptions {
  sleeve: Paint;
  glove: Paint;
  thick?: number;
  /** Height and distance from the middle of the shoulders. */
  shoulder?: readonly [number, number];
  /** Where the hands are; by default, on a rifle. */
  left?: Vec3;
  right?: Vec3;
}

/** Both arms on something that is held in front of the body. */
export function holdingArms(
  f: Figure,
  { sleeve, glove, thick = 0.13, shoulder: [y, z] = [0.75, 0.27], left = [0.52, 0.55, 0.16], right = [0.17, 0.52, 0.26] }: ArmOptions
): void {
  f.on(Joint.Torso);
  const arm = (from: Vec3, elbow: Vec3, hand: Vec3) => {
    f.bar(from, elbow, thick, sleeve, thick * 0.9);
    f.bar(elbow, hand, thick * 0.92, sleeve, thick * 0.76);
    f.box([thick, thick, thick], hand, glove);
  };
  arm([0, y, -z], [0.16, y - 0.24, -z - 0.02], left);
  arm([0, y, z], [-0.1, y - 0.24, z + 0.08], right);
}

/** An arm that swings, slightly bent. Returns where the hand is; what is drawn next moves with it. */
export function swingingArm(
  f: Figure,
  side: Side,
  { sleeve, glove, thick = 0.13, shoulder: [y, z] = [0.75, 0.28] }: ArmOptions,
  reach: number = 0.12
): Vec3 {
  const elbow: Vec3 = [-0.03, y - 0.19, side * (z + 0.03)];
  const hand: Vec3 = [reach, y - 0.34, side * (z + 0.03)];
  f.on(Joint.Arm, side, [0, y]);
  f.bar([0, y + 0.02, side * z], elbow, thick, sleeve, thick * 0.92);
  f.bar(elbow, hand, thick * 0.92, sleeve, thick * 0.78);
  f.box([thick, thick, thick], hand, glove);
  return hand;
}

/** Head without anything on it; `y` is its middle. */
export function head(f: Figure, y: number, skin: number, size = 0.24): void {
  f.on(Joint.Head).box([size, size, size * 0.92], [0.01, y, 0], skin, { top: [0.94, 0.94] });
}

/** Rounded steel helmet with a rim. */
export function helmet(f: Figure, y: number, paint: Paint, rim: Paint = paint, size = 0.19): void {
  f.on(Joint.Head)
    .dome([size * 1.08, size, size], [0, y, 0], paint)
    .prism([size * 1.24, size * 1.14], 0.035, [0.015, y, 0], rim, { top: [0.9, 0.9] });
}

type RifleStyle = 'wood' | 'carbine' | 'bullpup' | 'machine gun' | 'long';

/** Held with both hands; its muzzle is where the simulation expects it. */
export function rifle(f: Figure, style: RifleStyle): void {
  const [mx, y, z] = MUZZLE;
  const at = (x: number, dy = 0): Vec3 => [x, y + dy, z];
  f.on(Joint.Torso);
  switch (style) {
    case 'wood':
      f.box([0.3, 0.13, 0.07], at(-0.02, -0.035), WOOD, { rz: 0.16 });
      f.box([0.5, 0.09, 0.08], at(0.36, -0.01), WOOD);
      f.box([0.2, 0.05, 0.05], at(0.26, 0.06), GUNMETAL);
      f.tube(at(0.55, 0.015), at(mx, 0.015), 0.032, GUNMETAL);
      break;
    case 'carbine':
      f.box([0.22, 0.12, 0.07], at(0, -0.02), GUNMETAL);
      f.box([0.36, 0.12, 0.085], at(0.28), 0x3d4652);
      f.box([0.08, 0.2, 0.06], at(0.34, -0.13), GUNMETAL, { rz: 0.2 });
      f.box([0.26, 0.09, 0.09], at(0.58), 0x56606c);
      f.box([0.14, 0.06, 0.05], at(0.28, 0.095), GUNMETAL);
      f.tube(at(0.7), at(mx), 0.034, STEEL);
      break;
    case 'bullpup':
      f.box([0.52, 0.16, 0.1], at(0.16, -0.01), 0x4a5562);
      f.box([0.09, 0.18, 0.07], at(0.02, -0.14), GUNMETAL);
      f.box([0.3, 0.11, 0.1], at(0.56), GUNMETAL);
      f.box([0.3, 0.05, 0.05], at(0.3, 0.11), STEEL);
      f.tube(at(0.7), at(mx), 0.042, STEEL);
      break;
    case 'machine gun':
      f.box([0.5, 0.18, 0.14], at(0.16), 0x3d4652);
      f.box([0.2, 0.2, 0.2], at(0.2, -0.16), 0x5d6b43);
      f.tube(at(0.4), at(0.8), 0.065, GUNMETAL);
      f.tube(at(0.8), at(mx), 0.05, STEEL);
      f.box([0.2, 0.05, 0.05], at(0.22, 0.13), STEEL);
      break;
    case 'long':
      f.box([0.32, 0.12, 0.07], at(-0.02, -0.03), 0x6b5a41, { rz: 0.1 });
      f.box([0.34, 0.09, 0.08], at(0.3), 0x6b5a41);
      f.tube(at(0.16, 0.11), at(0.44, 0.11), 0.038, GUNMETAL);
      f.tube(at(0.46), at(mx), 0.03, GUNMETAL);
      break;
  }
}

export function belt(f: Figure, y: number, [rx, rz]: readonly [number, number], paint: Paint, buckle?: Paint): void {
  f.on(Joint.Torso).prism([rx, rz], 0.07, [0, y, 0], paint);
  if (buckle) f.box([0.03, 0.06, 0.09], [rx * 0.95, y, 0], buckle);
}

/** Padded shoulders in the colour of the team, which are most of what one sees from above. */
export function shoulders(f: Figure, y: number, z: number, size: Vec3, paint: Paint = TEAM): void {
  f.on(Joint.Torso);
  eachSide((side) => f.box(size, [0, y, side * z], paint, { rx: side * 0.22, top: [0.8, 0.75] }));
}
