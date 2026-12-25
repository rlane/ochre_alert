import * as THREE from 'three';
import { UNIT_SIZE_SCALE } from '../../bridge/abi';
import { mergeColoredParts, type ColoredPart } from '../geometries';

/*
 * Coordinates are those of `geometries.ts` before scaling: +X is forward, +Y up, +Z right, and the
 * soles are at y = 0.
 */

export type Vec3 = readonly [number, number, number];
/** A plain colour, or the colour of the team, darkened by `team`. */
export type Paint = number | { team: number };

export const TEAM: Paint = { team: 1 };
export const TEAM_DARK: Paint = { team: 0.62 };

/** What a part moves with. `walk.ts` has the same numbers in its shader. */
export const enum Joint {
  Pelvis = 0,
  Thigh = 1,
  Shin = 2,
  /** Swings around its shoulder, against the leg of the same side. */
  Arm = 3,
  /** Cloth that follows the thigh of its side. */
  Skirt = 4,
  /** Turns against the pelvis. Also for arms that hold something with both hands. */
  Torso = 5,
  Head = 6,
  /** Like the torso, but it bounces a little later. */
  Load = 7,
  Foot = 8,
}
/** Which leg or arm; as the sign of z. */
export type Side = -1 | 1;

/** Heights of the joints of the legs, and how far the hips are from the middle. */
export interface Rig {
  hipZ: number;
  hip: number;
  knee: number;
  ankle: number;
}

export interface PartOptions {
  rx?: number;
  ry?: number;
  rz?: number;
  /** Size of the upper end relative to the lower one, along x and z. */
  top?: readonly [number, number];
}

/** Collects the parts of one person. Parts belong to the joint that was given last. */
export class Figure {
  private readonly parts: ColoredPart[] = [];
  private readonly joints: { joint: Joint; side: number; pivot: readonly [number, number] }[] = [];
  private current: { joint: Joint; side: number; pivot: readonly [number, number] } = {
    joint: Joint.Pelvis,
    side: 1,
    pivot: [0, 0],
  };

  constructor(public readonly rig: Rig) {}

  /** `pivot` is the shoulder of an arm, along x and y. */
  public on(joint: Joint, side: Side = 1, pivot: readonly [number, number] = [0, 0]): this {
    this.current = { joint, side, pivot };
    return this;
  }

  /** `size` along x, y and z; `at` is the middle. */
  public box(size: Vec3, at: Vec3, paint: Paint, { top, ...turn }: PartOptions = {}): this {
    const geo = new THREE.BoxGeometry(...size);
    if (top) taper(geo, top);
    return this.add(geo, at, paint, turn);
  }

  /** Upright, with `sides` corners and a flat side towards the front. */
  public prism(
    [rx, rz]: readonly [number, number],
    height: number,
    at: Vec3,
    paint: Paint,
    { top, ...turn }: PartOptions = {},
    sides = 8
  ): this {
    const geo = new THREE.CylinderGeometry(1, 1, height, sides);
    geo.rotateY(Math.PI / sides);
    geo.scale(rx, 1, rz);
    if (top) taper(geo, top);
    return this.add(geo, at, paint, turn);
  }

  /** The upper part of a ball; `at` is the middle of the ball. `down` is how far it reaches, in half turns. */
  public dome(radius: Vec3, at: Vec3, paint: Paint, down = 0.5, sides = 8, turn: PartOptions = {}): this {
    const geo = new THREE.SphereGeometry(1, sides, down > 0.6 ? 5 : 3, 0, Math.PI * 2, 0, Math.PI * down);
    geo.rotateY(Math.PI / sides);
    geo.scale(...radius);
    return this.add(geo, at, paint, turn);
  }

  /** A bar with a square section that can get thinner towards `to`. */
  public bar(from: Vec3, to: Vec3, thick: number, paint: Paint, end = thick): this {
    return this.beam(new THREE.BoxGeometry(thick, 1, thick), from, to, paint, end / thick);
  }

  public tube(from: Vec3, to: Vec3, radius: number, paint: Paint, end = radius, sides = 6): this {
    return this.beam(new THREE.CylinderGeometry(radius, radius, 1, sides), from, to, paint, end / radius);
  }

  private beam(geo: THREE.BufferGeometry, from: Vec3, to: Vec3, paint: Paint, end: number): this {
    const [a, b] = [new THREE.Vector3(...from), new THREE.Vector3(...to)];
    const along = b.clone().sub(a);
    taper(geo, [end, end]);
    geo.scale(1, along.length(), 1);
    geo.applyQuaternion(
      new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), along.normalize())
    );
    const middle = a.add(b).multiplyScalar(0.5);
    return this.add(geo, [middle.x, middle.y, middle.z], paint, {});
  }

  private add(geo: THREE.BufferGeometry, [tx, ty, tz]: Vec3, paint: Paint, turn: PartOptions): this {
    const isTeam = typeof paint !== 'number';
    const { rx, ry, rz } = turn;
    this.parts.push({
      geo,
      color: isTeam ? 0xffffff : paint,
      glow: isTeam ? paint.team : 1,
      teamMask: isTeam ? 1 : 0,
      ...{ tx, ty, tz, rx, ry, rz },
    });
    this.joints.push(this.current);
    return this;
  }

  /** The model at the size of the game, with the attribute `aJoint` for the walking shader. */
  public build(): THREE.BufferGeometry {
    const counts = this.parts.map(({ geo }) => geo.index?.count ?? geo.attributes.position.count);
    const merged = mergeColoredParts(this.parts);
    const values: number[] = [];
    this.joints.forEach(({ joint, side, pivot }, i) => {
      const [x, y] = pivot.map((v) => v * UNIT_SIZE_SCALE);
      for (let n = 0; n < counts[i]; n++) values.push(x, y, joint * side);
    });
    merged.setAttribute('aJoint', new THREE.Float32BufferAttribute(values, 3));
    merged.scale(UNIT_SIZE_SCALE, UNIT_SIZE_SCALE, UNIT_SIZE_SCALE);
    return merged;
  }
}

function taper(geo: THREE.BufferGeometry, [sx, sz]: readonly [number, number]): void {
  const p = geo.attributes.position;
  for (let i = 0; i < p.count; i++) {
    if (p.getY(i) > 0) p.setXYZ(i, p.getX(i) * sx, p.getY(i), p.getZ(i) * sz);
  }
}
