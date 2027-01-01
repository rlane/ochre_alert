import * as THREE from 'three';
import type { BiomePalette } from '../biomes';
import { buildDecor, DECOR, type DecorBiome } from './designs';
import { flatten, PATCH_MATERIAL, PatchMesh } from './patchMesh';
import { placeDecor, reachOf, type DecorItem, type DecorMap, type Footprint } from './placement';

/** What the player sees, as in `Frame`. */
export interface DecorView {
  /** False when the camera is so far away that icons replace the units. */
  showWorld: boolean;
  /** Camera vertical half-extent (tiles); drives smooth altitude fade for decorations. */
  zoom?: number;
  isOnScreen(x: number, z: number, size?: number): boolean;
  isVisible(x: number, z: number): boolean;
  isExplored(x: number, z: number): boolean;
}

const BIOMES: Record<DecorMap['features']['biome'], DecorBiome> = {
  Snow: 'alpine',
  Temperate: 'farmland',
  Desert: 'desert',
  IndustrialQuays: 'industrial',
  Badlands: 'desert',
  TropicalAtoll: 'tropical',
};
/** Tiles along a side of the squares whose patches are drawn together. */
const CHUNK = 64;
/** Cells of `WearMap` along a tile. */
const DETAIL = 2;
/** Half the width of what a tank flattens, and how far that fades out around it. */
const TRACK = 0.38;
const TRACK_FADE = 0.3;
/** How close the middle of a tank must come to a trunk. */
const TRUNK_REACH = 0.75;
/** Free ground around buildings. */
const BUILDING_MARGIN = 0.4;
/** In the shroud, as for the trees. */
const SHROUD_LIGHT = 0.44;
/** Lower things are covered by the fog's own surface. */
const FOG_HEIGHT = 1;
/**
 * Zoom (the camera's vertical half-extent) at which ground-cover patches and non-tree 3D
 * decorations fade out smoothly (fully gone by 68, well before `showWorld` turns off at ~79).
 */
export const GROUND_FADE_START = 24;
export const GROUND_FADE_END = 90;
export const GROUND_FADE_MAX = 0.85;
export const DECOR_FADE_START = 32;
export const DECOR_FADE_END = 68;

/** Smooth altitude fade factor for decorations (`1` zoomed in, `0` zoomed out). */
export function decorFade(zoom: number): number {
  const t = Math.max(0, Math.min(1, (zoom - DECOR_FADE_START) / (DECOR_FADE_END - DECOR_FADE_START)));
  return 1 - t * t * (3 - 2 * t);
}

/** Things of one design. */
interface Layer {
  mesh: THREE.InstancedMesh;
  /** For each drawn thing: direction in which it fell, or zero, and its brightness. */
  states: THREE.InstancedBufferAttribute;
  items: Standing[];
  isTree: boolean;
  castsShadow: boolean;
  isAboveFog: boolean;
  /** Brightness of each thing when it was drawn last; 0 for those that weren't. */
  lights: Float32Array;
  isOutdated: boolean;
}

interface Standing extends DecorItem {
  matrix: THREE.Matrix4;
  size: number;
  /** For a tree that lies on the ground. */
  fall?: readonly [number, number];
  fallTick?: number;
}

export interface GroundDecorSnapshot {
  wearPresses: Array<{ x: number; z: number; tick: number }>;
  fallenTrees: Array<{ layerIdx: number; itemIdx: number; dirX: number; dirZ: number; tick: number }>;
}

/**
 * Meadows, ponds, fences, carts and more on the open ground, which would look all the same without
 * them. They are the client's alone: the simulation doesn't know them. Tanks flatten just what they
 * drive over, and buildings take the place of what is under them.
 */
export class GroundDecor {
  public readonly group = new THREE.Group();
  public items: readonly DecorItem[] = [];
  public currentSimTick = 0;
  private readonly wear: WearMap;
  private readonly wearCells = new Map<number, number>();
  private readonly heights: THREE.DataTexture;
  private readonly layers: Layer[] = [];
  private readonly patchMeshes: THREE.Mesh[] = [];
  private readonly geometries: THREE.BufferGeometry[] = [];
  private readonly fadeUniform = { value: 1 };
  private readonly solidMaterial = new THREE.MeshLambertMaterial({ vertexColors: true });
  private readonly decorSolidMaterial = new THREE.MeshLambertMaterial({ vertexColors: true });
  private readonly groundSolidMaterial = new THREE.MeshLambertMaterial({
    vertexColors: true,
    transparent: true,
    depthWrite: false,
  });
  private readonly shadowMaterial = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking });
  private readonly decorShadowMaterial = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking });
  private readonly patchMaterial = new THREE.MeshLambertMaterial(PATCH_MATERIAL);

  constructor(
    private readonly map: DecorMap,
    private readonly palette: BiomePalette,
    buildings: readonly Footprint[] = []
  ) {
    const { width, height, heightAt } = map;
    this.wear = new WearMap(width, height);
    const heights = new Uint16Array(width * height);
    for (let i = 0; i < heights.length; i++) {
      heights[i] = THREE.DataUtils.toHalfFloat(heightAt(i % width, Math.floor(i / width)));
    }
    this.heights = new THREE.DataTexture(heights, width, height, THREE.RedFormat, THREE.HalfFloatType);
    this.heights.minFilter = this.heights.magFilter = THREE.LinearFilter;
    this.heights.unpackAlignment = 1;
    this.heights.needsUpdate = true;

    const uniforms = {
      uDecorWear: { value: this.wear.texture },
      uDecorGround: { value: this.heights },
      uDecorMap: { value: new THREE.Vector2(width, height) },
      uDecorFade: this.fadeUniform,
    };
    for (const material of [
      this.solidMaterial,
      this.decorSolidMaterial,
      this.groundSolidMaterial,
      this.shadowMaterial,
      this.decorShadowMaterial,
    ]) {
      const isFadingShadow = material === this.decorShadowMaterial;
      material.onBeforeCompile = (shader) => {
        Object.assign(shader.uniforms, uniforms);
        shader.vertexShader = shader.vertexShader
          .replace('#include <common>', `#include <common>\n${SOLID_UNIFORMS}`)
          .replace('#include <begin_vertex>', `#include <begin_vertex>\n${BEND_SOLID}`)
          .replace('#include <color_vertex>', '#include <color_vertex>\nvColor.rgb *= aDecorState.z;');
        if (isFadingShadow) {
          // PCFSoftShadowMap blurs the 4x4 Bayer threshold so cast shadows fade smoothly with altitude.
          shader.fragmentShader = shader.fragmentShader
            .replace('#include <common>', '#include <common>\nuniform float uDecorFade;')
            .replace(
              '#include <clipping_planes_fragment>',
              `#include <clipping_planes_fragment>
if (uDecorFade < 0.005) discard;
if (uDecorFade < 0.995) {
  ivec2 px = ivec2(gl_FragCoord.xy) & 3;
  int idx = px.y * 4 + px.x;
  float bayer = float((idx == 0) ? 0 : (idx == 1) ? 8 : (idx == 2) ? 2 : (idx == 3) ? 10 :
                      (idx == 4) ? 12 : (idx == 5) ? 4 : (idx == 6) ? 14 : (idx == 7) ? 6 :
                      (idx == 8) ? 3 : (idx == 9) ? 11 : (idx == 10) ? 1 : (idx == 11) ? 9 :
                      (idx == 12) ? 15 : (idx == 13) ? 7 : (idx == 14) ? 13 : 5) / 16.0;
  if (uDecorFade <= bayer) discard;
}`
            );
        }
      };
      material.customProgramCacheKey = () =>
        isFadingShadow ? 'ground-decor-shadow-fade' : 'ground-decor';
    }
    this.patchMaterial.onBeforeCompile = (shader) => {
      Object.assign(shader.uniforms, uniforms);
      shader.vertexShader = shader.vertexShader
        .replace('#include <common>', '#include <common>\nuniform vec2 uDecorMap;\nvarying vec2 vDecorAt;')
        .replace('#include <begin_vertex>', '#include <begin_vertex>\nvDecorAt = position.xz / uDecorMap;');
      shader.fragmentShader = shader.fragmentShader
        .replace(
          '#include <common>',
          '#include <common>\nuniform sampler2D uDecorWear;\nuniform float uDecorFade;\nvarying vec2 vDecorAt;'
        )
        .replace(
          '#include <color_fragment>',
          '#include <color_fragment>\ndiffuseColor.a *= uDecorFade * (1.0 - smoothstep(0.3, 0.7, texture2D(uDecorWear, vDecorAt).g));'
        );
    };
    this.patchMaterial.customProgramCacheKey = () => 'ground-decor-patch';
    this.build(placeDecor(DECOR[BIOMES[map.features.biome]], map, buildings));
  }

  /** Leaves free what buildings stand on. */
  public clearUnder(buildings: readonly Footprint[]): void {
    this.wear.clearBuilt();
    for (const b of buildings) {
      const [halfX, halfZ] = [b.halfX + BUILDING_MARGIN, b.halfZ + BUILDING_MARGIN];
      this.wear.build(b.x, b.z, halfX, halfZ, () => true);
      for (const item of this.items) {
        // A meadow can do without a corner, but not a cart or a stack
        if (item.design.layer === 'ground' || !isTouching(item, b)) continue;
        const reach = Math.max(...item.design.halfSize) * item.scale + 0.5;
        this.wear.build(item.x, item.z, reach, reach, (dx, dz) => {
          const gap = Math.hypot(dx, dz);
          return gap < 0.01 || gap < reachOf(item, dx / gap, dz / gap) + 0.4;
        });
      }
    }
  }

  /** Call for each tank that the player sees. */
  public crushUnder(x: number, z: number, heading: number, simTick = this.currentSimTick): void {
    if (!this.wear.isWorthAt(x, z)) return;
    if (this.wear.press(x, z)) {
      const key = this.wear.cellKeyAt(x, z);
      if (!this.wearCells.has(key)) this.wearCells.set(key, simTick);
    }
    for (const layer of this.layers) {
      if (!layer.isTree) continue;
      for (const item of layer.items) {
        if (item.fall || Math.hypot(item.x - x, item.z - z) > TRUNK_REACH) continue;
        item.fall = [Math.cos(heading), Math.sin(heading)];
        item.fallTick = simTick;
        layer.isOutdated = true;
      }
    }
  }

  public rewindToTick(maxTick: number): void {
    let wearChanged = false;
    for (const [key, tick] of this.wearCells) {
      if (tick > maxTick) {
        this.wearCells.delete(key);
        wearChanged = true;
      }
    }
    if (wearChanged) {
      this.wear.clearPressed();
      for (const key of this.wearCells.keys()) {
        const [x, z] = this.wear.cellCenter(key);
        this.wear.press(x, z);
      }
    }
    for (const layer of this.layers) {
      if (!layer.isTree) continue;
      for (const item of layer.items) {
        if (item.fall && (item.fallTick ?? 0) > maxTick) {
          item.fall = undefined;
          item.fallTick = undefined;
          layer.isOutdated = true;
        }
      }
    }
  }

  public exportState(): GroundDecorSnapshot {
    const fallenTrees: GroundDecorSnapshot['fallenTrees'] = [];
    this.layers.forEach((layer, layerIdx) => {
      if (!layer.isTree) return;
      layer.items.forEach((item, itemIdx) => {
        if (item.fall) {
          fallenTrees.push({
            layerIdx,
            itemIdx,
            dirX: item.fall[0],
            dirZ: item.fall[1],
            tick: item.fallTick ?? 0,
          });
        }
      });
    });
    const wearPresses = Array.from(this.wearCells, ([key, tick]) => {
      const [x, z] = this.wear.cellCenter(key);
      return { x, z, tick };
    });
    return {
      wearPresses,
      fallenTrees,
    };
  }

  public restoreState(snap: GroundDecorSnapshot | undefined): void {
    this.wear.clearPressed();
    this.wearCells.clear();
    for (const layer of this.layers) {
      if (!layer.isTree) continue;
      for (const item of layer.items) {
        if (item.fall) {
          item.fall = undefined;
          item.fallTick = undefined;
          layer.isOutdated = true;
        }
      }
    }
    if (!snap) return;
    for (const p of snap.wearPresses) {
      if (this.wear.press(p.x, p.z)) {
        const key = this.wear.cellKeyAt(p.x, p.z);
        const prev = this.wearCells.get(key);
        if (prev === undefined || p.tick < prev) this.wearCells.set(key, p.tick);
      }
    }
    for (const f of snap.fallenTrees) {
      const layer = this.layers[f.layerIdx];
      const item = layer?.items[f.itemIdx];
      if (!layer || !item) continue;
      item.fall = [f.dirX, f.dirZ];
      item.fallTick = f.tick;
      layer.isOutdated = true;
    }
  }

  /** Call every frame, after the camera has moved. */
  public update(view: DecorView): void {
    const fade = view.showWorld ? (view.zoom === undefined ? 1 : decorFade(view.zoom)) : 0;
    const showDecor = fade > 0.005;
    this.fadeUniform.value = fade;
    const isFading = fade < 0.995;
    if (this.decorSolidMaterial.transparent !== isFading) {
      this.decorSolidMaterial.transparent = isFading;
      this.decorSolidMaterial.depthWrite = !isFading;
      this.decorSolidMaterial.needsUpdate = true;
    }
    this.decorSolidMaterial.opacity = fade;
    this.groundSolidMaterial.opacity = fade;
    for (const mesh of this.patchMeshes) mesh.visible = showDecor;

    for (const layer of this.layers) {
      const { mesh, states, items, lights, isTree, castsShadow, isAboveFog } = layer;
      mesh.visible = isTree || showDecor;
      mesh.castShadow = isTree ? castsShadow : castsShadow && fade > 0.02;
      if (!mesh.visible) continue;
      for (let i = 0; i < items.length; i++) {
        const { x, z, size } = items[i];
        let light = 0;
        if (view.isOnScreen(x, z, size)) {
          if (!isAboveFog || view.isVisible(x, z)) light = 1;
          else if (view.isExplored(x, z)) light = SHROUD_LIGHT;
        }
        if (Math.abs(light - lights[i]) < 0.01) continue;
        lights[i] = light;
        layer.isOutdated = true;
      }
      if (!layer.isOutdated) continue;
      layer.isOutdated = false;
      let count = 0;
      items.forEach(({ matrix, fall }, i) => {
        if (lights[i] === 0) return;
        mesh.setMatrixAt(count, matrix);
        states.setXYZ(count, fall?.[0] ?? 0, fall?.[1] ?? 0, lights[i]);
        count++;
      });
      mesh.count = count;
      mesh.instanceMatrix.needsUpdate = true;
      states.needsUpdate = true;
    }
  }

  public dispose(): void {
    for (const { mesh } of this.layers) mesh.dispose();
    for (const geometry of this.geometries) geometry.dispose();
    for (const material of [
      this.solidMaterial,
      this.decorSolidMaterial,
      this.groundSolidMaterial,
      this.shadowMaterial,
      this.decorShadowMaterial,
      this.patchMaterial,
    ]) {
      material.dispose();
    }
    this.wear.texture.dispose();
    this.heights.dispose();
  }

  private build(items: DecorItem[]): void {
    this.items = items;
    const { width, heightAt } = this.map;
    const chunks = new Map<number, PatchMesh>();
    for (const design of new Set(items.map((item) => item.design))) {
      const own = items.filter((item) => item.design === design);
      const { solid, patches } = buildDecor(design, this.palette);
      const flat = flatten(patches);
      for (const { x, z, angle, scale } of own) {
        const chunk = Math.floor(z / CHUNK) * Math.ceil(width / CHUNK) + Math.floor(x / CHUNK);
        let mesh = chunks.get(chunk);
        if (!mesh) chunks.set(chunk, (mesh = new PatchMesh(heightAt)));
        mesh.add(flat, x, z, angle, scale);
      }
      if (!solid) continue;

      const material = design.isTree
        ? this.solidMaterial
        : design.layer === 'ground'
          ? this.groundSolidMaterial
          : this.decorSolidMaterial;
      const mesh = new THREE.InstancedMesh(solid, material, own.length);
      const states = new THREE.InstancedBufferAttribute(new Float32Array(own.length * 3), 3);
      solid.setAttribute('aDecorState', states);
      solid.computeBoundingBox();
      const { min, max } = solid.boundingBox!;
      const reach = Math.max(max.x, max.z, max.y, -min.x, -min.z);
      const castsShadow = design.layer !== 'ground';
      mesh.customDepthMaterial = design.isTree ? this.shadowMaterial : this.decorShadowMaterial;
      mesh.castShadow = castsShadow;
      mesh.receiveShadow = true;
      mesh.frustumCulled = false;
      mesh.count = 0;
      const standing = own.map((item): Standing => {
        const { x, z, angle, scale } = item;
        const matrix = new THREE.Matrix4().makeRotationY(angle).scale(new THREE.Vector3(scale, scale, scale));
        matrix.setPosition(x, heightAt(x, z), z);
        this.wear.allow(x, z, reach * scale + 1);
        return { ...item, matrix, size: reach * scale };
      });
      this.geometries.push(solid);
      this.group.add(mesh);
      this.layers.push({
        mesh,
        states,
        items: standing,
        isTree: !!design.isTree,
        castsShadow,
        isAboveFog: max.y > FOG_HEIGHT,
        lights: new Float32Array(own.length),
        isOutdated: false,
      });
    }
    for (const chunk of chunks.values()) {
      const mesh = chunk.build(this.patchMaterial);
      if (!mesh) continue;
      this.geometries.push(mesh.geometry);
      this.patchMeshes.push(mesh);
      this.group.add(mesh);
    }
  }
}

function isTouching(item: DecorItem, { x, z, halfX, halfZ }: Footprint): boolean {
  const dx = Math.max(-halfX, Math.min(halfX, item.x - x)) + x - item.x;
  const dz = Math.max(-halfZ, Math.min(halfZ, item.z - z)) + z - item.z;
  const gap = Math.hypot(dx, dz);
  return gap < 0.01 || gap < reachOf(item, dx / gap, dz / gap);
}

/** Where tanks have flattened the ground (red) and where buildings stand (green). */
export class WearMap {
  public readonly texture: THREE.DataTexture;
  private readonly data: Uint8Array<ArrayBuffer>;
  private readonly columns: number;
  private readonly rows: number;
  /** Tiles where there is something to flatten. */
  private readonly isWorth: Uint8Array;

  constructor(
    private readonly width: number,
    private readonly height: number
  ) {
    this.columns = width * DETAIL;
    this.rows = height * DETAIL;
    this.data = new Uint8Array(this.columns * this.rows * 2);
    this.isWorth = new Uint8Array(width * height);
    this.texture = new THREE.DataTexture(this.data, this.columns, this.rows, THREE.RGFormat, THREE.UnsignedByteType);
    this.texture.minFilter = this.texture.magFilter = THREE.LinearFilter;
    this.texture.unpackAlignment = 1;
    this.texture.needsUpdate = true;
  }

  /** Lets tanks flatten something around a point. */
  public allow(x: number, z: number, radius: number): void {
    for (let iz = Math.max(0, Math.floor(z - radius)); iz <= Math.min(this.height - 1, z + radius); iz++) {
      for (let ix = Math.max(0, Math.floor(x - radius)); ix <= Math.min(this.width - 1, x + radius); ix++) {
        this.isWorth[iz * this.width + ix] = 1;
      }
    }
  }

  public cellKeyAt(x: number, z: number): number {
    const ix = Math.max(0, Math.min(this.columns - 1, Math.floor(x * DETAIL)));
    const iz = Math.max(0, Math.min(this.rows - 1, Math.floor(z * DETAIL)));
    return iz * this.columns + ix;
  }

  public cellCenter(key: number): [number, number] {
    const ix = key % this.columns;
    const iz = Math.floor(key / this.columns);
    return [(ix + 0.5) / DETAIL, (iz + 0.5) / DETAIL];
  }

  public isWorthAt(x: number, z: number): boolean {
    const ix = Math.floor(x);
    const iz = Math.floor(z);
    if (ix < 0 || ix >= this.width || iz < 0 || iz >= this.height) return false;
    return this.isWorth[iz * this.width + ix] !== 0;
  }

  /** Returns true only when at least one pixel changed (keeps press log bounded). */
  public press(x: number, z: number): boolean {
    if (!this.isWorthAt(x, z)) return false;
    let isChanged = false;
    this.eachCell(x, z, TRACK + TRACK_FADE, TRACK + TRACK_FADE, (i, dx, dz) => {
      const strength = Math.min(1, (TRACK + TRACK_FADE - Math.hypot(dx, dz)) / (TRACK_FADE * 2));
      if (strength * 255 < this.data[i] + 12) return;
      this.data[i] = strength * 255;
      isChanged = true;
    });
    if (isChanged) this.texture.needsUpdate = true;
    return isChanged;
  }

  public clearBuilt(): void {
    for (let i = 1; i < this.data.length; i += 2) this.data[i] = 0;
    this.texture.needsUpdate = true;
  }

  public clearPressed(): void {
    for (let i = 0; i < this.data.length; i += 2) this.data[i] = 0;
    this.texture.needsUpdate = true;
  }

  public build(x: number, z: number, halfX: number, halfZ: number, isInside: (dx: number, dz: number) => boolean): void {
    this.eachCell(x, z, halfX, halfZ, (i, dx, dz) => {
      if (isInside(dx, dz)) this.data[i + 1] = 255;
    });
  }

  /** How flat it is at a point, and whether a building takes its place. */
  public at(x: number, z: number): { pressed: number; isBuilt: boolean } {
    const i = (Math.floor(z * DETAIL) * this.columns + Math.floor(x * DETAIL)) * 2;
    return { pressed: this.data[i] / 255, isBuilt: this.data[i + 1] > 127 };
  }

  private eachCell(x: number, z: number, halfX: number, halfZ: number, visit: (index: number, dx: number, dz: number) => void): void {
    const from = (v: number) => Math.max(0, Math.ceil(v * DETAIL - 0.5));
    const to = (v: number, size: number) => Math.min(size - 1, Math.floor(v * DETAIL - 0.5));
    for (let iz = from(z - halfZ); iz <= to(z + halfZ, this.rows); iz++) {
      for (let ix = from(x - halfX); ix <= to(x + halfX, this.columns); ix++) {
        visit((iz * this.columns + ix) * 2, (ix + 0.5) / DETAIL - x, (iz + 0.5) / DETAIL - z);
      }
    }
  }
}

const SOLID_UNIFORMS = /* glsl */ `
uniform sampler2D uDecorWear;
uniform sampler2D uDecorGround;
uniform vec2 uDecorMap;
attribute vec3 aDecorState;`;

/** Puts each corner on the ground below it, flattens it, or hides it under a building. */
const BEND_SOLID = /* glsl */ `
{
  mat3 turn = mat3(instanceMatrix);
  vec3 p = turn * transformed;
  bool isFallen = dot(aDecorState.xy, aDecorState.xy) > 0.5;
  if (isFallen) {
    float along = dot(p.xz, aDecorState.xy);
    p.xz += aDecorState.xy * (p.y - along);
    p.y = max(0.02, 0.16 - along * 0.32);
  }
  vec2 at = instanceMatrix[3].xz + p.xz;
  vec2 wear = texture2D(uDecorWear, at / uDecorMap).rg;
  if (!isFallen && p.y > 0.0) p.y *= mix(1.0, 0.12, smoothstep(0.3, 0.6, wear.r));
  p.y += texture2D(uDecorGround, (at + 0.5) / uDecorMap).r - instanceMatrix[3].y;
  if (wear.g > 0.5) p.y -= 8.0;
  transformed = (p * turn) / dot(turn[0], turn[0]);
}`;
