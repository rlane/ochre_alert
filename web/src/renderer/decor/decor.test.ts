import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import { TerrainKind } from '../../bridge/abi';
import { emptyMapFeatures, type BiomeKind, type MapFeatures } from '../../bridge/mapFeatures';
import { DESERT_BIOME, SNOW_BIOME, TEMPERATE_BIOME } from '../biomes';
import { buildDecor, DECOR } from './designs';
import { GroundDecor, type DecorView } from './groundDecor';
import { flatten } from './patchMesh';
import { placeDecor, reachOf, type DecorMap } from './placement';

const SIZE = 128;
const PALETTES = { alpine: SNOW_BIOME, farmland: TEMPERATE_BIOME, desert: DESERT_BIOME };
const LOOKS = [['alpine', 'Snow'], ['farmland', 'Temperate'], ['desert', 'Desert']] as const;
const HOUSES = [
  { x: 20, z: 40, halfX: 2, halfZ: 3 },
  { x: 100, z: 90, halfX: 3, halfZ: 3 },
];

/** A road with a square on it, a wood, a field and a lake; open ground elsewhere. */
function makeMap(biome: BiomeKind): DecorMap {
  const features: MapFeatures = {
    ...emptyMapFeatures(),
    biome,
    roads: [
      { kind: 'DirtTrack', width: 3, points: [[2, 64], [126, 64]], crosswalks: [] },
      { kind: 'BrickStreet', width: 4, points: [[64, 64], [64, 120]], crosswalks: [] },
    ],
    round_squares: [{ x: 64, z: 64, radius: 7 }],
    plazas: [{ x: 30, z: 100, half_x: 8, half_z: 5, angle_rad: 0.5 }],
  };
  const types = new Uint8Array(SIZE * SIZE).fill(TerrainKind.Open);
  const fill = (x0: number, z0: number, kind: TerrainKind) => {
    for (let z = z0; z < z0 + 16; z++) for (let x = x0; x < x0 + 16; x++) types[z * SIZE + x] = kind;
  };
  fill(10, 10, TerrainKind.Forest);
  fill(50, 10, TerrainKind.Crops);
  fill(100, 20, TerrainKind.Water);
  const occupied = Array.from({ length: 60 }, (_, i) => ({ x: (i * 37) % 128, z: (i * 53) % 128, radius: 0.5 }));
  return { width: SIZE, height: SIZE, types, features, heightAt: (x) => 1 + x * 0.01, occupied };
}

const ALL = LOOKS.flatMap(([look]) => DECOR[look].map((design) => [design.id, look, design] as const));

describe('decoration designs', () => {
  it('have names of their own', () => {
    expect(new Set(ALL.map(([id]) => id)).size).toBe(ALL.length);
  });

  it.each(ALL)('%s fits its place and is cheap to draw', (_id, look, design) => {
    const { solid, patches } = buildDecor(design, PALETTES[look]);
    const [halfX, halfZ] = design.halfSize;
    expect(flatten(patches).corners.length / 9).toBeLessThan(3500);
    if (!solid) return;
    expect(solid.attributes.position.count / 3).toBeLessThan(6500);
    expect(solid.attributes.position.array.every(Number.isFinite)).toBe(true);
    solid.computeBoundingBox();
    const { min, max } = solid.boundingBox!;
    expect(max.y).toBeGreaterThan(0.02);
    expect(min.y).toBeGreaterThan(-0.5);
    // The crown of a tree may reach over other things
    if (design.isTree) return;
    expect(Math.max(-min.x, max.x)).toBeLessThan(halfX + 0.25);
    expect(Math.max(-min.z, max.z)).toBeLessThan(halfZ + 0.25);
  });
});

describe('placement of decorations', () => {
  it.each(LOOKS)('%s: covers open ground, and is the same each time', (look, biome) => {
    const map = makeMap(biome);
    const items = placeDecor(DECOR[look], map, HOUSES);
    expect(items.length).toBeGreaterThan(40);
    expect(new Set(items.map(({ design }) => design)).size).toBeGreaterThan(7);
    expect(placeDecor(DECOR[look], map, HOUSES)).toEqual(items);
  });

  it.each(LOOKS)('%s: keeps clear of everything else', (look, biome) => {
    const map = makeMap(biome);
    const items = placeDecor(DECOR[look], map, HOUSES);
    // Collected, because so many calls of `expect` are slow
    const wrong: string[] = [];
    for (const item of items) {
      const about = `${item.design.id} at ${item.x.toFixed(1)}, ${item.z.toFixed(1)}`;
      for (let i = 0; i < 24; i++) {
        const [c, s] = [Math.cos((i / 24) * 6.283), Math.sin((i / 24) * 6.283)];
        const reach = reachOf(item, c, s) * 0.93;
        const [x, z] = [item.x + c * reach, item.z + s * reach];
        const kind = map.types[Math.floor(z) * SIZE + Math.floor(x)];
        if (kind !== TerrainKind.Open && kind !== TerrainKind.Forest) wrong.push(`${about}: tile ${kind}`);
        const isOnRoad = Math.abs(z - 64) < 1.5 || (z > 64 && z < 120 && Math.abs(x - 64) < 2);
        if (isOnRoad || Math.hypot(x - 64, z - 64) < 7) wrong.push(`${about}: road`);
        if (HOUSES.some((b) => Math.abs(x - b.x) < b.halfX && Math.abs(z - b.z) < b.halfZ)) wrong.push(`${about}: house`);
      }
      for (const other of items) {
        if (other === item) continue;
        const [dx, dz] = [other.x - item.x, other.z - item.z];
        const gap = Math.hypot(dx, dz);
        const needed = reachOf(item, dx / gap, dz / gap) + reachOf(other, dx / gap, dz / gap);
        if (gap < needed) wrong.push(`${about}: ${other.design.id}`);
      }
      if (item.design.layer === 'ground') continue;
      for (const o of map.occupied) {
        const [dx, dz] = [o.x - item.x, o.z - item.z];
        const gap = Math.hypot(dx, dz);
        if (gap < reachOf(item, dx / gap, dz / gap)) wrong.push(`${about}: shrub`);
      }
    }
    expect(wrong).toEqual([]);
  });
});

describe('ground decorations', () => {
  const everything: DecorView = { showWorld: true, isOnScreen: () => true, isVisible: () => true, isExplored: () => true };
  const build = (biome: BiomeKind = 'Temperate') => {
    const decor = new GroundDecor(makeMap(biome), TEMPERATE_BIOME);
    decor.clearUnder(HOUSES);
    decor.update(everything);
    const solids = decor.group.children.filter((mesh) => mesh instanceof THREE.InstancedMesh);
    const count = () => solids.reduce((sum, mesh) => sum + (mesh.visible ? mesh.count : 0), 0);
    const wear = (decor as unknown as { wear: { at(x: number, z: number): { pressed: number; isBuilt: boolean } } }).wear;
    return { decor, count, wear };
  };

  it('wait for the buildings, so that they can stand around them', () => {
    const decor = new GroundDecor(makeMap('Temperate'), TEMPERATE_BIOME);
    decor.clearUnder([]);
    expect(decor.items).toHaveLength(0);
    decor.clearUnder(HOUSES);
    expect(decor.items.length).toBeGreaterThan(40);
  });

  it('are drawn only where the camera looks, and not at all from far away except trees', () => {
    const { decor, count } = build();
    const all = count();
    decor.update({ ...everything, isOnScreen: (x) => x < 64 });
    expect(count()).toBeLessThan(all);
    expect(count()).toBeGreaterThan(0);
    decor.update({ ...everything, showWorld: false });
    expect(count()).toBe(decor.items.filter(({ design }) => design.isTree).length);
    decor.update(everything);
    expect(count()).toBe(all);
  });

  it('that rise above the fog are hidden until their place is explored', () => {
    const { decor, count } = build();
    const trees = decor.items.filter(({ design }) => design.isTree).length;
    expect(trees).toBeGreaterThan(0);
    decor.update({ ...everything, showWorld: false, isVisible: () => false, isExplored: () => false });
    expect(count()).toBe(0);
    decor.update({ ...everything, showWorld: false, isVisible: () => false });
    expect(count()).toBe(trees);
  });

  it('go flat only where a tank drove, and stay so', () => {
    const { decor, wear } = build();
    const fence = decor.items.find(({ design }) => design.id === 'split-fence')!;
    const [ux, uz] = [Math.cos(fence.angle), -Math.sin(fence.angle)];
    decor.crushUnder(fence.x + ux, fence.z + uz, 0);
    decor.clearUnder([]);
    expect(wear.at(fence.x + ux, fence.z + uz).pressed).toBeGreaterThan(0.6);
    expect(wear.at(fence.x - ux, fence.z - uz).pressed).toBe(0);
  });

  it('make way for a building: a stack as a whole, a meadow only under it', () => {
    const { decor, wear } = build();
    const stack = decor.items.find(({ design }) => design.id === 'round-bales')!;
    const meadow = decor.items.find(({ design }) => design.id === 'wildflowers')!;
    const beside = (item: typeof stack) => {
      const [c, s] = [Math.cos(item.angle), -Math.sin(item.angle)];
      const reach = item.design.halfSize[0] * item.scale;
      return { corner: { x: item.x + c * reach, z: item.z + s * reach, halfX: 0.8, halfZ: 0.8 }, item };
    };
    for (const [{ corner, item }, isGone] of [[beside(stack), true], [beside(meadow), false]] as const) {
      decor.clearUnder([corner]);
      expect(wear.at(corner.x, corner.z).isBuilt).toBe(true);
      expect(wear.at(item.x, item.z).isBuilt).toBe(isGone);
      decor.clearUnder([]);
      expect(wear.at(corner.x, corner.z).isBuilt).toBe(false);
    }
  });
});
