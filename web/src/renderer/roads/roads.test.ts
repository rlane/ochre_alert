import * as THREE from 'three';
import { beforeAll, describe, expect, it } from 'vitest';
import { emptyMapFeatures, type MapFeatures } from '../../bridge/mapFeatures';
import { MeshBuilder } from './meshBuilder';
import { PLAIN_PAVING } from '../biomes';
import { addBridge } from './bridgeMesh';
import { RoadGround } from './ground';
import { addJunction } from './junctionMesh';
import { RoadLayout } from './layout';
import { addPlaza } from './plazaMesh';
import { createRoadBuilders, type RoadBuilders } from './roadBuilders';
import { addPavedEnd, addRoad } from './roadMesh';
import { ASPHALT_LIFT, CURB_HEIGHT, DIRT_LIFT, PLAZA_CURB_LIFT, PLAZA_LIFT, ROUND_SQUARE_LIFT } from './roadProfile';
import { addRoundSquare } from './roundSquareMesh';
import { RoadSurface } from './roadSurface';

const SIZE = 64;
const RIVER_X = 44;
const RIVER_HALF_WIDTH = 4;
const GROUND = 1;

/**
 * A highway crosses a street with a crosswalk, and the river on a bridge. A dirt track leads to the
 * highway, and a plaza lies in a corner of the crossing.
 */
const features: MapFeatures = {
  ...emptyMapFeatures(),
  roads: [
    { kind: 'Highway', width: 5.6, points: [[2, 32], [62, 32]], crosswalks: [] },
    {
      kind: 'UrbanStreet',
      width: 4.2,
      points: [[16, 4], [16, 60]],
      crosswalks: [{ x: 16, z: 22, angle_rad: Math.PI / 2, width: 4.2 }],
    },
    { kind: 'DirtTrack', width: 2.4, points: [[28, 60], [28, 35.5]], crosswalks: [] },
  ],
  junctions: [
    {
      x: 16,
      z: 32,
      radius: 4,
      arms: [
        { angle_rad: 0, half_width: 2.8, kind: 'Highway' },
        { angle_rad: Math.PI / 2, half_width: 2.1, kind: 'UrbanStreet' },
        { angle_rad: Math.PI, half_width: 2.8, kind: 'Highway' },
        { angle_rad: -Math.PI / 2, half_width: 2.1, kind: 'UrbanStreet' },
      ],
    },
  ],
  bridges: [
    {
      x0: RIVER_X - 6,
      z0: 32,
      x1: RIVER_X + 6,
      z1: 32,
      width: 6.4,
      deck_height: 1.8,
      ramp_len: 2.5,
      screen_angle_deg: 0,
    },
  ],
  plazas: [{ x: 24, z: 22, half_x: 6, half_z: 6, angle_rad: 0 }],
  rivers: [
    {
      points: [0, 20, 44, 63].map((z) => ({
        x: RIVER_X,
        z,
        half_width: RIVER_HALF_WIDTH,
      })),
    },
  ],
};

let builders: RoadBuilders;
let surface: RoadSurface;

beforeAll(() => {
  ({ builders, surface } = build(features));
});

function build(features: MapFeatures): { builders: RoadBuilders; surface: RoadSurface } {
  const heights = new Float32Array(SIZE * SIZE).fill(GROUND);
  const riverSdf = Float32Array.from(
    heights,
    (_, i) => Math.abs((i % SIZE) - RIVER_X) - RIVER_HALF_WIDTH
  );
  const ground = new RoadGround(SIZE, SIZE, heights, riverSdf, new Uint8Array(SIZE * SIZE));
  const layout = new RoadLayout(features, ground);
  const surface = new RoadSurface(layout, heights);
  const builders = createRoadBuilders(PLAIN_PAVING);
  for (const plaza of layout.plazas) addPlaza(layout, plaza, builders);
  for (const junction of layout.junctions) addJunction(layout, junction, builders);
  for (const road of layout.network.roads) addRoad(layout, road, builders);
  for (const end of layout.pavedEnds) addPavedEnd(layout, end, builders);
  for (const square of layout.roundSquares) addRoundSquare(layout, square, builders);
  for (const bridge of layout.bridges) addBridge(bridge, builders, layout.isVillage);
  return { builders, surface };
}

/** The height of the highest triangle of `builder` at a point, or -Infinity. */
function drawnHeight(builder: MeshBuilder): (x: number, z: number) => number {
  const mesh = new THREE.Mesh(builder.build()!, new THREE.MeshBasicMaterial());
  const ray = new THREE.Raycaster();
  return (x, z) => {
    ray.set(new THREE.Vector3(x, 10, z), new THREE.Vector3(0, -1, 0));
    return ray.intersectObject(mesh)[0]?.point.y ?? -Infinity;
  };
}

const sampleHeight = (x: number, z: number) => surface.sample({ x, z })?.y;

describe('road surface', () => {
  it('is where the meshes are drawn', () => {
    const { asphalt, plazas, curbs, dirt } = builders;
    const heightsOf = [asphalt, plazas, curbs, dirt].map(drawnHeight);
    const wrong: string[] = [];
    // Offsets that are no multiple of anything keep the points off the edges of triangles.
    for (let x = 3.03; x < RIVER_X - 9; x += 0.47) {
      for (let z = 6.01; z < 58; z += 0.47) {
        const drawn = Math.max(GROUND, ...heightsOf.map((heightAt) => heightAt(x, z)));
        const sampled = sampleHeight(x, z)!;
        // As much as the faded sides of the dirt track are above the ground.
        if (Math.abs(sampled - drawn) > 0.065) {
          wrong.push(`${x.toFixed(2)}, ${z.toFixed(2)}: drawn ${drawn}, sampled ${sampled}`);
        }
      }
    }
    // The surface leaves out the few points where the end of the track is spread over the curb.
    expect(wrong.length, wrong.slice(0, 20).join('\n')).toBeLessThan(10);
  });

  it('has the height of what lies there', () => {
    expect(sampleHeight(6, 50)).toBeCloseTo(GROUND);
    expect(sampleHeight(6, 32)).toBeCloseTo(GROUND + ASPHALT_LIFT);
    expect(sampleHeight(16, 32)).toBeCloseTo(GROUND + ASPHALT_LIFT);
    expect(sampleHeight(6, 32 + 2.8 + 0.2)).toBeCloseTo(GROUND + ASPHALT_LIFT + CURB_HEIGHT);
    expect(sampleHeight(28, 50)).toBeCloseTo(GROUND + DIRT_LIFT);
    expect(sampleHeight(24, 22)).toBeCloseTo(GROUND + PLAZA_LIFT);
    expect(sampleHeight(30.2, 20)).toBeCloseTo(GROUND + PLAZA_CURB_LIFT);
  });

  it('is the deck on a bridge, and nothing on open water', () => {
    expect(surface.sample({ x: RIVER_X, z: 33 })).toEqual({
      y: expect.closeTo(1.88) as number,
      bridgeEdgeClearance: expect.closeTo(2.2) as number,
    });
    const atEdge = surface.sample({ x: RIVER_X, z: 32 + 3.25 });
    expect(atEdge).toEqual({ y: expect.closeTo(1.88) as number, bridgeEdgeClearance: 0 });
    expect(surface.sample({ x: RIVER_X, z: 50 })).toBeNull();
  });
});

describe('road meshes', () => {
  const describeMesh = (builder: MeshBuilder) => {
    const geometry = builder.build()!;
    const { array, count } = geometry.attributes.position;
    let area = 0;
    for (let i = 0; i < array.length; i += 9) {
      const [a, b, c] = [0, 3, 6].map((at) => new THREE.Vector3().fromArray(array, i + at));
      area += new THREE.Triangle(a, b, c).getArea();
    }
    geometry.computeBoundingBox();
    const corner = (v: THREE.Vector3) => v.toArray().map((value) => value.toFixed(2)).join(' ');
    const { min, max } = geometry.boundingBox!;
    return `${count / 3} triangles, area ${area.toFixed(1)}, from ${corner(min)} to ${corner(max)}`;
  };

  it('stay the same', () => {
    expect(
      Object.fromEntries(
        Object.entries(builders).flatMap(([name, builder]) =>
          builder instanceof MeshBuilder && builder.build() ? [[name, describeMesh(builder)]] : []
        )
      )
    ).toMatchInlineSnapshot(`
      {
        "asphalt": "622 triangles, area 603.8, from -0.80 1.13 1.90 to 64.80 1.88 62.10",
        "curbs": "2321 triangles, area 192.5, from -1.18 0.69 1.58 to 65.18 2.34 62.42",
        "dirt": "230 triangles, area 92.3, from 25.65 1.02 33.85 to 30.35 1.14 60.00",
        "markings": "672 triangles, area 26.9, from -0.63 1.16 4.00 to 64.63 1.90 60.00",
        "masonry": "68 triangles, area 148.4, from 37.35 -0.85 27.92 to 50.65 2.34 36.08",
        "plazas": "200 triangles, area 144.0, from 18.00 1.08 16.00 to 30.00 1.08 28.00",
        "rails": "124 triangles, area 10.7, from 37.94 2.20 28.51 to 50.06 2.60 35.49",
      }
    `);
  });

  it('show the upper side of the asphalt', () => {
    const { array } = builders.asphalt.build()!.attributes.normal;
    expect(array.filter((_, i) => i % 3 === 1).every((y) => y > 0)).toBe(true);
  });

  it('have no asphalt twice, where a road joins a junction', () => {
    const mesh = new THREE.Mesh(builders.asphalt.build()!, new THREE.MeshBasicMaterial());
    const ray = new THREE.Raycaster();
    for (let x = 6.03; x < 30; x += 0.31) {
      ray.set(new THREE.Vector3(x, 10, 32.7), new THREE.Vector3(0, -1, 0));
      expect(ray.intersectObject(mesh)).toHaveLength(1);
    }
  });
});

describe('village', () => {
  /** A brick street goes from a round square to a bridge that is at an angle to it. */
  const village: MapFeatures = {
    ...emptyMapFeatures(),
    roads: [{ kind: 'BrickStreet', width: 4, points: [[14, 32], [22, 32], [31.4, 34]], crosswalks: [] }],
    bridges: [{ ...features.bridges[0], x0: 34, z0: 34, x1: 54, z1: 40, width: 4 }],
    round_squares: [{ x: 14, z: 32, radius: 6 }],
  };

  it('has bricks from the square to the cobbled bridge, without lines', () => {
    const { builders, surface } = build(village);
    expect(builders.asphalt.build()).toBeNull();
    expect(builders.markings.build()).toBeNull();
    const [bricks, cobbles] = [builders.bricks, builders.cobbles].map(drawnHeight);
    expect(surface.sample({ x: 12, z: 30 })?.y).toBeCloseTo(GROUND + ROUND_SQUARE_LIFT);
    for (let x = 8.53; x < 50; x += 0.31) {
      const z = x < 22 ? 32.1 : x < 31.4 ? 32.1 + (x - 22) * 0.2128 : 33.98 + (x - 34) * 0.3;
      expect(Math.max(bricks(x, z), cobbles(x, z)), `at ${x}, ${z}`).toBeGreaterThan(GROUND);
    }
  });

  it('has tracks that end where the cobbles begin, at the same height', () => {
    const { builders } = build({
      ...village,
      roads: [...village.roads, { kind: 'DirtTrack', width: 3, points: [[54, 40], [62, 42]], crosswalks: [] }],
    });
    const [dirt, cobbles] = [builders.dirt, builders.cobbles].map(drawnHeight);
    let end = 50;
    while (cobbles(end + 0.05, 40 + (end + 0.05 - 54) * 0.3) > GROUND) end += 0.05;
    const heightAt = (mesh: typeof dirt, x: number) => mesh(x, 40 + (x - 54) * 0.3);
    expect(heightAt(dirt, end - 0.2)).toBe(-Infinity);
    expect(heightAt(dirt, end + 0.1)).toBeCloseTo(heightAt(cobbles, end - 0.15), 1);
  });

  it('has tracks that widen to the whole width of a bridge', () => {
    const { builders } = build({
      ...emptyMapFeatures(),
      roads: [
        { kind: 'BrickStreet', width: 4, points: [[4, 34], [31, 34]], crosswalks: [] },
        { kind: 'DirtTrack', width: 3, points: [[54, 34], [63, 38]], crosswalks: [] },
      ],
      bridges: [{ ...features.bridges[0], x0: 34, z0: 34, x1: 54, z1: 34, width: 8 }],
    });
    const [dirt, cobbles] = [builders.dirt, builders.cobbles].map(drawnHeight);
    let end = 50;
    while (cobbles(end + 0.05, 34) > GROUND) end += 0.05;
    for (let z = 34 - 3.9; z < 38; z += 0.3) expect(dirt(end + 0.15, z), `at ${z}`).toBeGreaterThan(GROUND);
    expect(dirt(61, 32)).toBe(-Infinity);
  });

  it('has tracks that reach the end of a street, without a gap', () => {
    const { builders } = build({
      ...emptyMapFeatures(),
      roads: [
        { kind: 'BrickStreet', width: 4, points: [[14, 32], [22, 32]], crosswalks: [] },
        { kind: 'DirtTrack', width: 3, points: [[18, 32], [40, 32]], crosswalks: [] },
      ],
    });
    const [dirt, bricks] = [builders.dirt, builders.bricks].map(drawnHeight);
    for (let x = 14.03; x < 39; x += 0.11) {
      expect(Math.max(dirt(x, 32.1), bricks(x, 32.1)), `at ${x}`).toBeGreaterThan(GROUND);
    }
    expect(dirt(20, 32.1)).toBe(-Infinity);
  });
});

describe('junction fixes', () => {
  it('synthesizes rounded corners for 2-arm 90° and 127° paved joins', () => {
    for (const angleDeg of [90, 127]) {
      const rad = (angleDeg * Math.PI) / 180;
      const corner: MapFeatures = {
        ...emptyMapFeatures(),
        roads: [
          { kind: 'Highway', width: 6.4, points: [[10, 32], [32, 32]], crosswalks: [] },
          {
            kind: 'Highway',
            width: 6.4,
            points: [
              [32, 32],
              [32 + Math.cos(rad) * 22, 32 + Math.sin(rad) * 22],
            ],
            crosswalks: [],
          },
        ],
      };
      const heights = new Float32Array(SIZE * SIZE).fill(GROUND);
      const riverSdf = new Float32Array(SIZE * SIZE).fill(10);
      const ground = new RoadGround(SIZE, SIZE, heights, riverSdf, new Uint8Array(SIZE * SIZE));
      const layout = new RoadLayout(corner, ground);
      expect(layout.junctions, `${angleDeg}° corner`).toHaveLength(1);
      expect(layout.junctions[0].arms).toHaveLength(2);

      const { builders } = build(corner);
      const asphaltGeo = builders.asphalt.build()!;
      const normals = asphaltGeo.attributes.normal.array;
      expect(normals.filter((_, i) => i % 3 === 1).every((y) => y > 0)).toBe(true);
      const mesh = new THREE.Mesh(asphaltGeo, new THREE.MeshBasicMaterial());
      const ray = new THREE.Raycaster();
      // Center of junction must be covered by a single asphalt layer (no double-drawn overlap).
      ray.set(new THREE.Vector3(32.03, 10, 32.07), new THREE.Vector3(0, -1, 0));
      expect(ray.intersectObject(mesh)).toHaveLength(1);
      // Outer corner region beyond the sharp polyline butt must be filled by the rounded corner.
      const curbAt = drawnHeight(builders.curbs);
      const asphaltAt = drawnHeight(builders.asphalt);
      expect(Math.max(asphaltAt(32, 32), curbAt(32, 32))).toBeGreaterThan(GROUND);
    }
  });

  it('aligns curved highways flush with a T-junction mouth without leaving gaps', () => {
    const curved: MapFeatures = {
      ...emptyMapFeatures(),
      roads: [
        { kind: 'Highway', width: 7.8, points: [[32, 32], [58, 32]], crosswalks: [] },
        {
          kind: 'Highway',
          width: 7.8,
          points: [
            [32, 32],
            [33.5, 29.5],
            [35.8, 26.8],
            [39.5, 23.0],
            [44.0, 18.5],
            [50.0, 12.0],
          ],
          crosswalks: [],
        },
        {
          kind: 'Highway',
          width: 7.8,
          points: [
            [32, 32],
            [33.5, 34.5],
            [35.8, 37.2],
            [39.5, 41.0],
            [44.0, 45.5],
            [50.0, 52.0],
          ],
          crosswalks: [],
        },
      ],
      junctions: [
        {
          x: 32,
          z: 32,
          radius: 5.265,
          arms: [
            { angle_rad: 0, half_width: 3.9, kind: 'Highway' },
            { angle_rad: Math.atan2(-2.5, 1.5), half_width: 3.9, kind: 'Highway' },
            { angle_rad: Math.atan2(2.5, 1.5), half_width: 3.9, kind: 'Highway' },
          ],
        },
      ],
    };
    const { builders } = build(curved);
    const asphaltAt = drawnHeight(builders.asphalt);
    const heights = new Float32Array(SIZE * SIZE).fill(GROUND);
    const riverSdf = new Float32Array(SIZE * SIZE).fill(10);
    const ground = new RoadGround(SIZE, SIZE, heights, riverSdf, new Uint8Array(SIZE * SIZE));
    const layout = new RoadLayout(curved, ground);
    const j = layout.junctions[0];
    // Every point across both curved mouths must have continuous asphalt with no wedge gap.
    for (const arm of j.arms) {
      const fx = Math.cos(arm.angle);
      const fz = Math.sin(arm.angle);
      const lx = -fz;
      const lz = fx;
      for (const side of [-3.2, -1.6, 0, 1.6, 3.2]) {
        for (const offset of [-0.5, -0.05, 0.05, 0.4, 1.2]) {
          const x = j.center.x + fx * (arm.mouthDistance + offset) + lx * side;
          const z = j.center.z + fz * (arm.mouthDistance + offset) + lz * side;
          expect(asphaltAt(x, z), `arm ${arm.angle.toFixed(2)} side ${side} off ${offset}`).toBeGreaterThan(
            GROUND
          );
        }
      }
    }
  });

  it('keeps acute 38° inner-corner curbs watertight without dropping segments', () => {
    const a1 = (38 * Math.PI) / 180;
    const acute: MapFeatures = {
      ...emptyMapFeatures(),
      roads: [
        { kind: 'Highway', width: 7, points: [[32, 32], [58, 32]], crosswalks: [] },
        {
          kind: 'Highway',
          width: 7,
          points: [[32, 32], [32 + Math.cos(a1) * 26, 32 + Math.sin(a1) * 26]],
          crosswalks: [],
        },
        { kind: 'Highway', width: 7, points: [[32, 32], [32 - 20, 32 - 12]], crosswalks: [] },
      ],
      junctions: [
        {
          x: 32,
          z: 32,
          radius: 4.725,
          arms: [
            { angle_rad: 0, half_width: 3.5, kind: 'Highway' },
            { angle_rad: a1, half_width: 3.5, kind: 'Highway' },
            { angle_rad: Math.atan2(-12, -20), half_width: 3.5, kind: 'Highway' },
          ],
        },
      ],
    };
    const { builders } = build(acute);
    const curbAt = drawnHeight(builders.curbs);
    const heights = new Float32Array(SIZE * SIZE).fill(GROUND);
    const riverSdf = new Float32Array(SIZE * SIZE).fill(10);
    const ground = new RoadGround(SIZE, SIZE, heights, riverSdf, new Uint8Array(SIZE * SIZE));
    const layout = new RoadLayout(acute, ground);
    const acuteCorner = layout.junctions[0].corners[0];
    // Every point right outside the inner acute curve must be covered by curb top (no dropped notch).
    for (let i = 0; i + 1 < acuteCorner.points.length; i++) {
      const a = acuteCorner.points[i];
      const b = acuteCorner.points[i + 1];
      const dx = b.x - a.x;
      const dz = b.z - a.z;
      const len = Math.hypot(dx, dz);
      if (len < 0.05) continue;
      // Right of direction (asphalt is on the left).
      const ox = dz / len;
      const oz = -dx / len;
      const mx = (a.x + b.x) * 0.5 + ox * 0.12;
      const mz = (a.z + b.z) * 0.5 + oz * 0.12;
      expect(curbAt(mx, mz), `acute corner seg ${i}`).toBeGreaterThan(GROUND + ASPHALT_LIFT);
    }
  });

  it('clips road triangles cleanly to map bounds', () => {
    const clipped = new MeshBuilder(false, { maxX: 32, maxZ: 32 });
    const v = (x: number, z: number) => ({ x, y: 1, z, u: x / 40, v: z / 40, alpha: 1 });
    clipped.quad(v(-5, 10), v(40, 10), v(40, 20), v(-5, 20));
    const geo = clipped.build()!;
    const pos = geo.attributes.position;
    expect(pos.count).toBeGreaterThanOrEqual(6);
    for (let i = 0; i < pos.count; i++) {
      const x = pos.getX(i);
      const z = pos.getZ(i);
      expect(x).toBeGreaterThanOrEqual(0);
      expect(x).toBeLessThanOrEqual(32);
      expect(z).toBeGreaterThanOrEqual(0);
      expect(z).toBeLessThanOrEqual(32);
    }
  });

  it('keeps both triangles facing upward on pinched/bow-tie quads', () => {
    const mb = new MeshBuilder(false);
    const v = (x: number, z: number) => ({ x, y: 1, z, u: 0, v: 0, alpha: 1 });
    mb.quad(v(0, 0), v(4, 0), v(1, 2), v(3, 2));
    const geo = mb.build()!;
    const norm = geo.attributes.normal;
    expect(norm.count).toBe(6);
    for (let i = 0; i < norm.count; i++) {
      expect(norm.getY(i)).toBeGreaterThan(0.5);
    }
  });

  it('adds a semicircular asphalt cap and wrap-around curb to dead-end paved roads', () => {
    const deadEnd: MapFeatures = {
      ...emptyMapFeatures(),
      roads: [{ kind: 'Highway', width: 7.2, points: [[32, 32], [20, 32]], crosswalks: [] }],
    };
    const { builders } = build(deadEnd);
    const asphaltAt = drawnHeight(builders.asphalt);
    const curbAt = drawnHeight(builders.curbs);
    // Just past x=20 along outward (-1, 0) direction: asphalt inside r=3.6, curb outside r=3.6..4.15
    expect(asphaltAt(17.5, 32)).toBeCloseTo(GROUND + ASPHALT_LIFT, 2);
    expect(asphaltAt(18.5, 30.2)).toBeCloseTo(GROUND + ASPHALT_LIFT, 2);
    expect(curbAt(16.1, 32)).toBeCloseTo(GROUND + ASPHALT_LIFT + CURB_HEIGHT, 2);
  });
});
