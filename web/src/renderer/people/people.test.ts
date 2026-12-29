import { describe, expect, it } from 'vitest';
import { UNIT_SIZE_SCALE } from '../../bridge/abi';
import { buildPerson, FOREMAN, TANK_HUNTER, TANK_HUNTER_BAZOOKA } from './index';
import { MUZZLE } from './outfit';

const ALL = [TANK_HUNTER, TANK_HUNTER_BAZOOKA, FOREMAN];
/** Health bars are at 1.45. */
const MAX_HEIGHT = 1.3;
/** There can be thousands, and each is drawn twice because of its shadow. */
const MAX_TRIANGLES = 700;

describe.each(ALL.map((design) => [design.id, design] as const))('%s', (_id, design) => {
  const geometry = buildPerson(design);
  const { position, aTeamMask, aJoint } = geometry.attributes;
  geometry.computeBoundingBox();
  const { min, max } = geometry.boundingBox!;
  const size = (v: number) => v / UNIT_SIZE_SCALE;

  it('stands on the ground, below its health bar', () => {
    expect(size(min.y)).toBeCloseTo(0, 2);
    expect(size(max.y)).toBeLessThanOrEqual(MAX_HEIGHT);
    expect(size(max.y)).toBeGreaterThan(1);
  });

  it('is within its budget', () => {
    expect(position.count / 3).toBeLessThanOrEqual(MAX_TRIANGLES);
    expect(aJoint.count).toBe(position.count);
  });

  it('shows the colour of its team', () => {
    // Share of the area that faces the camera
    let [team, all] = [0, 0];
    const n = geometry.attributes.normal;
    for (let i = 0; i < position.count; i += 3) {
      const [a, b, c] = [i, i + 1, i + 2].map((k) => [position.getX(k), position.getY(k), position.getZ(k)]);
      const u = b.map((v, k) => v - a[k]);
      const v = c.map((w, k) => w - a[k]);
      const area = Math.hypot(u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]);
      const seen = area * Math.max(0, n.getX(i) * 0.54 + n.getY(i) * 0.63 + n.getZ(i) * 0.54);
      all += seen;
      team += seen * aTeamMask.getX(i);
    }
    expect(team / all).toBeGreaterThan(0.18);
  });
});

it('has the muzzle where bullets start', () => {
  const { position } = buildPerson(TANK_HUNTER).attributes;
  const muzzle = MUZZLE.map((v) => v * UNIT_SIZE_SCALE);
  let front = -Infinity;
  for (let i = 0; i < position.count; i++) front = Math.max(front, position.getX(i));
  expect(front).toBeCloseTo(muzzle[0], 2);
  for (let i = 0; i < position.count; i++) {
    if (position.getX(i) < front - 0.001) continue;
    expect(Math.abs(position.getY(i) - muzzle[1])).toBeLessThan(0.05);
    expect(Math.abs(position.getZ(i) - muzzle[2])).toBeLessThan(0.05);
  }
});
