import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import { TerrainKind } from '../../bridge/abi';
import { emptyMapFeatures, type BiomeKind, type MapFeatures } from '../../bridge/mapFeatures';
import {
  DESERT_BIOME,
  INDUSTRIAL_QUAYS_BIOME,
  SNOW_BIOME,
  TEMPERATE_BIOME,
  TROPICAL_ATOLL_BIOME,
} from '../biomes';
import { buildDecor, DECOR } from './designs';
import { GroundDecor, type DecorView } from './groundDecor';
import { flatten } from './patchMesh';
import { placeDecor, reachOf, type DecorItem, type DecorMap } from './placement';
import { findForks, FORK_REACH } from './spots';

const SIZE = 128;
const PALETTES = {
  alpine: SNOW_BIOME,
  farmland: TEMPERATE_BIOME,
  desert: DESERT_BIOME,
  industrial: INDUSTRIAL_QUAYS_BIOME,
  tropical: TROPICAL_ATOLL_BIOME,
};
const LOOKS = [
  ['alpine', 'Snow'],
  ['farmland', 'Temperate'],
  ['desert', 'Desert'],
  ['industrial', 'IndustrialQuays'],
  ['tropical', 'TropicalAtoll'],
] as const;
const HOUSES = [
  { x: 20, z: 40, halfX: 2, halfZ: 3, design: 'farmland-foursquare' },
  { x: 90, z: 90, halfX: 3, halfZ: 3, design: 'farmland-stable' },
  { x: 40, z: 80, halfX: 2, halfZ: 2, design: 'alpine-ski-hire' },
  { x: 76, z: 110, halfX: 2, halfZ: 2, design: 'desert-souk' },
  { x: 14, z: 84, halfX: 2, halfZ: 2, design: 'oil-derrick' },
];

/** A road with a square on it, a wood, a field and a lake; open ground elsewhere. */
function makeMap(biome: BiomeKind): DecorMap {
  const features: MapFeatures = {
    ...emptyMapFeatures(),
    biome,
    roads: [
      { kind: 'DirtTrack', width: 3, points: [[2, 64], [126, 64]], crosswalks: [] },
      { kind: 'BrickStreet', width: 4, points: [[64, 64], [64, 120]], crosswalks: [] },
      { kind: 'DirtTrack', width: 3, points: [[112, 64], [112, 126]], crosswalks: [] },
    ],
    round_squares: [{ x: 64, z: 64, radius: 7 }],
    plazas: [{ x: 30, z: 100, half_x: 8, half_z: 5, angle_rad: 0.5 }],
    fields: [
      { x: 58, z: 18, half_x: 8, half_z: 8, angle_rad: 0, kind: 'grain' },
      { x: 94, z: 46, half_x: 8, half_z: 8, angle_rad: 0, kind: 'corn' },
    ],
  };
  const types = new Uint8Array(SIZE * SIZE).fill(TerrainKind.Open);
  const fill = (x0: number, z0: number, kind: TerrainKind) => {
    for (let z = z0; z < z0 + 16; z++) for (let x = x0; x < x0 + 16; x++) types[z * SIZE + x] = kind;
  };
  fill(10, 10, TerrainKind.Forest);
  fill(50, 10, TerrainKind.Crops);
  fill(86, 38, TerrainKind.Crops);
  fill(104, 8, TerrainKind.Water);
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

  it.each(LOOKS)('%s: stays the same after tanks flattened the crops', (look, biome) => {
    const map = makeMap(biome);
    const items = placeDecor(DECOR[look], map, HOUSES);
    const types = map.types.map((kind) => ((kind as TerrainKind) === TerrainKind.Crops ? TerrainKind.FlattenedCrops : kind));
    expect(placeDecor(DECOR[look], { ...map, types }, HOUSES)).toEqual(items);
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
        const isOnRoad = Math.abs(z - 64) < 1.5 || (z > 64 && z < 120 && Math.abs(x - 64) < 2) || (z > 64 && Math.abs(x - 112) < 1.5);
        if (isOnRoad || Math.hypot(x - 64, z - 64) < 7) wrong.push(`${about}: road`);
        if (HOUSES.some((b) => Math.abs(x - b.x) < b.halfX && Math.abs(z - b.z) < b.halfZ)) wrong.push(`${about}: house`);
      }
      for (const other of items) {
        if (other === item) continue;
        const [dx, dz] = [other.x - item.x, other.z - item.z];
        const gap = Math.hypot(dx, dz);
        const needed = reachOf(item, dx / gap, dz / gap) + reachOf(other, dx / gap, dz / gap);
        if (gap < needed - 1e-6) wrong.push(`${about}: ${other.design.id}`);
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

describe('spots of decorations', () => {
  const maps = Object.fromEntries(LOOKS.map(([look, biome]) => [look, placeDecor(DECOR[look], makeMap(biome), HOUSES)]));
  const find = (look: string, id: string): DecorItem[] => {
    const found = maps[look].filter(({ design }) => design.id === id);
    expect(found.length, id).toBeGreaterThan(0);
    return found;
  };
  const besideBuilding = ({ x, z, design }: DecorItem, names: readonly string[]) =>
    HOUSES.some(
      (b) =>
        names.includes(b.design) &&
        Math.hypot(Math.max(0, Math.abs(x - b.x) - b.halfX), Math.max(0, Math.abs(z - b.z) - b.halfZ)) < design.halfSize[0] + 2.5
    );

  it('finds where roads fork, and with how many arms', () => {
    const forks = findForks(makeMap('Snow').features.roads);
    expect(forks.map(({ x, z, arms }) => [x, z, arms.length])).toEqual([[64, 64, 3], [112, 64, 3]]);
    const bend = { kind: 'DirtTrack' as const, width: 3, crosswalks: [] };
    expect(findForks([{ ...bend, points: [[0, 0], [30, 0]] }, { ...bend, points: [[30, 0], [30, 30]] }])).toEqual([]);
  });

  it('puts one signpost at each fork of a track, and none elsewhere', () => {
    const signs = find('alpine', 'trail-sign');
    const forks = findForks(makeMap('Snow').features.roads);
    expect(signs).toHaveLength(forks.length);
    for (const { x, z } of signs) {
      expect(Math.min(...forks.map((f) => Math.hypot(f.x - x, f.z - z)))).toBeLessThanOrEqual(FORK_REACH);
    }
  });

  it('lines the brick street with lanterns', () => {
    const lanterns = find('alpine', 'lantern').sort((a, b) => a.z - b.z);
    expect(lanterns.length).toBeGreaterThan(6);
    for (const { x } of lanterns) expect(Math.abs(x - 64)).toBeLessThan(4);
    lanterns.slice(1).forEach(({ z }, i) => expect(z - lanterns[i].z).toBeLessThan(13));
  });

  it('keeps farm things at farms, ski racks at ski huts and squares, and carts at shops, squares and corners', () => {
    for (const item of find('farmland', 'pumpkins')) expect(besideBuilding(item, ['farmland-foursquare'])).toBe(true);
    expect(find('farmland', 'bale-stack').some((item) => besideBuilding(item, ['farmland-stable']))).toBe(true);
    for (const item of find('alpine', 'skis')) {
      expect(besideBuilding(item, ['alpine-ski-hire']) || Math.hypot(item.x - 64, item.z - 64) < 13 || Math.hypot(item.x - 30, item.z - 100) < 14).toBe(true);
    }
    expect(find('desert', 'melon-cart').some((item) => besideBuilding(item, ['desert-souk']))).toBe(true);
    for (const id of ['clay-jars']) for (const item of find('desert', id)) expect(besideBuilding(item, ['desert-souk'])).toBe(true);
  });

  it('leads wheel tracks from the road to the field', () => {
    for (const { x, z, angle, scale, design } of find('farmland', 'tractor-ruts')) {
      const reach = design.halfSize[0] * scale + 1.2;
      const ends = [1, -1].map((side) => [x + Math.cos(angle) * reach * side, z - Math.sin(angle) * reach * side]);
      const isAt = (test: (x: number, z: number) => boolean) => ends.some(([ex, ez]) => test(ex, ez));
      expect(isAt((ex, ez) => Math.abs(ez - 64) < 2.5 || Math.abs(ex - 112) < 2.5)).toBe(true);
      expect(isAt((ex, ez) => (Math.abs(ex - 94) < 9 && Math.abs(ez - 46) < 9))).toBe(true);
    }
  });

  it('joins fences into runs along tracks and fields', () => {
    const fences = find('farmland', 'split-fence');
    const isJoined = (a: DecorItem) => fences.some((b) => a !== b && Math.hypot(a.x - b.x, a.z - b.z) < 5.3);
    expect(fences.filter(isJoined).length).toBeGreaterThan(fences.length / 3);
    for (const { angle } of fences) expect(Math.min(Math.abs(Math.sin(angle)), Math.abs(Math.cos(angle)))).toBeLessThan(0.01);
  });
});

describe('ground decorations', () => {
  const everything: DecorView = { showWorld: true, isOnScreen: () => true, isVisible: () => true, isExplored: () => true };
  const build = (biome: BiomeKind = 'Temperate') => {
    const decor = new GroundDecor(makeMap(biome), TEMPERATE_BIOME, HOUSES);
    decor.clearUnder(HOUSES);
    decor.update(everything);
    const solids = decor.group.children.filter((mesh) => mesh instanceof THREE.InstancedMesh);
    const count = () => solids.reduce((sum, mesh) => sum + (mesh.visible ? mesh.count : 0), 0);
    const wear = (decor as unknown as { wear: { at(x: number, z: number): { pressed: number; isBuilt: boolean } } }).wear;
    return { decor, count, wear };
  };

  it('are placed and visible right away, even before any building is seen', () => {
    const withHouses = new GroundDecor(makeMap('Temperate'), TEMPERATE_BIOME, HOUSES);
    expect(withHouses.items.length).toBeGreaterThan(40);
    expect(withHouses.items.some(({ design }) => design.id === 'pumpkins')).toBe(true);
    withHouses.update(everything);
    const solids = withHouses.group.children.filter((mesh) => mesh instanceof THREE.InstancedMesh);
    expect(solids.reduce((sum, mesh) => sum + (mesh.visible ? mesh.count : 0), 0)).toBeGreaterThan(0);

    const withoutHouses = new GroundDecor(makeMap('Temperate'), TEMPERATE_BIOME);
    expect(withoutHouses.items.length).toBeGreaterThan(40);
    withoutHouses.clearUnder([]);
    expect(withoutHouses.items.length).toBeGreaterThan(40);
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

  it('smoothly fades non-tree decorations, shadows, and patches with altitude instead of popping', () => {
    const { decor, count } = build();
    const trees = decor.items.filter(({ design }) => design.isTree).length;
    const all = count();
    const decorMat = (decor as unknown as { decorSolidMaterial: THREE.MeshLambertMaterial }).decorSolidMaterial;
    const groundMat = (decor as unknown as { groundSolidMaterial: THREE.MeshLambertMaterial }).groundSolidMaterial;
    const fadeUniform = (decor as unknown as { fadeUniform: { value: number } }).fadeUniform;

    decor.update({ ...everything, zoom: 18 });
    expect(decorMat.transparent).toBe(false);
    expect(decorMat.opacity).toBe(1);
    expect(fadeUniform.value).toBe(1);
    expect(count()).toBe(all);

    decor.update({ ...everything, zoom: 50 });
    expect(decorMat.transparent).toBe(true);
    expect(decorMat.depthWrite).toBe(false);
    expect(decorMat.opacity).toBeGreaterThan(0.2);
    expect(decorMat.opacity).toBeLessThan(0.8);
    expect(groundMat.opacity).toBeCloseTo(decorMat.opacity, 5);
    expect(fadeUniform.value).toBeCloseTo(decorMat.opacity, 5);
    expect(count()).toBe(all);

    decor.update({ ...everything, zoom: 68 });
    expect(decorMat.opacity).toBe(0);
    expect(fadeUniform.value).toBe(0);
    expect(count()).toBe(trees);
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
    const meadow = decor.items.find(({ design }) => (design.family ?? design.id) === 'wildflowers')!;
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

  it('rewinds wear tracks and restores fallen trees without losing building masks', () => {
    const { decor, wear } = build();
    const fence = decor.items.find(({ design }) => design.id === 'split-fence')!;
    const tree = decor.items.find(({ design }) => design.isTree)!;
    const [ux, uz] = [Math.cos(fence.angle), -Math.sin(fence.angle)];
    decor.clearUnder([{ x: 40, z: 40, halfX: 2, halfZ: 2 }]);
    decor.crushUnder(fence.x + ux, fence.z + uz, 0, 100);
    decor.crushUnder(tree.x, tree.z, 0.5, 500);
    expect(wear.at(fence.x + ux, fence.z + uz).pressed).toBeGreaterThan(0.6);
    expect(wear.at(tree.x, tree.z).pressed).toBeGreaterThan(0.6);

    const saved = decor.exportState();
    expect(saved.wearPresses.length).toBeGreaterThanOrEqual(2);

    decor.rewindToTick(200);
    expect(wear.at(fence.x + ux, fence.z + uz).pressed).toBeGreaterThan(0.6);
    expect(wear.at(tree.x, tree.z).pressed).toBe(0);
    expect(wear.at(40, 40).isBuilt).toBe(true);

    decor.restoreState(saved);
    expect(wear.at(tree.x, tree.z).pressed).toBeGreaterThan(0.6);
  });

  it('keeps wearPressLog bounded when a stationary tank sits on a wearable tile', () => {
    const { decor } = build();
    const fence = decor.items.find(({ design }) => design.id === 'split-fence')!;
    const [ux, uz] = [Math.cos(fence.angle), -Math.sin(fence.angle)];
    for (let i = 0; i < 500; i++) {
      decor.crushUnder(fence.x + ux, fence.z + uz, 0, i);
    }
    expect(decor.exportState().wearPresses.length).toBeLessThanOrEqual(25);
  });
});
