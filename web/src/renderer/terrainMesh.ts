import * as THREE from 'three';
import { TerrainKind } from '../bridge/abi';
import { computeFallbackRiverSdf, emptyMapFeatures, type MapFeatures } from '../bridge/mapFeatures';
import {
  GROUND_FADE_END,
  GROUND_FADE_MAX,
  GROUND_FADE_START,
  GroundDecor,
  type GroundDecorSnapshot,
} from './decor/groundDecor';
import {
  buildFoliagePropsVisuals,
  type FoliageCrushedSnapshot,
  type FoliagePropsVisuals,
  type Footprint,
} from './foliageProps';
import type { BiomePalette, Rgb } from './biomes';
import type { ProceduralTextureSuite } from './proceduralTextures';
import { buildRoadBridgeVisuals } from './roadBridgeMesh';
import { distanceToSegment } from './roads/geom2d';
import { RoadGround } from './roads/ground';
import { RoadLayout } from './roads/layout';
import { RoadSurface } from './roads/roadSurface';

const WATER_LEVEL_Y = 0.28;
const RIVERBED_MIN_Y = -0.62;
const SDF_ENCODE_RANGE = 10.0; // maps [-10..+10] -> [0..1] in splatMap.R

export interface DecorVisualState {
  foliageCrushed: FoliageCrushedSnapshot;
  groundDecor: GroundDecorSnapshot;
}

export interface TerrainVisuals {
  group: THREE.Group;
  terrainMesh: THREE.Mesh;
  /** How high everything is drawn that lies on the ground, including roads and bridges. */
  surface: RoadSurface;
  waterMesh: THREE.Mesh | null;
  setFoliageVisible: (visible: boolean, zoom?: number) => void;
  syncTreeFow: FoliagePropsVisuals['syncFow'];
  decor: GroundDecor;
  clearUnder: FoliagePropsVisuals['clearUnder'];
  crushUnder: FoliagePropsVisuals['crushUnder'];
  setCurrentSimTick: (tick: number) => void;
  invalidateFoliage: () => void;
  rewindDecor: (maxTick: number) => void;
  exportDecorState: () => DecorVisualState;
  restoreDecorState: (state: DecorVisualState | undefined) => void;
  updateWaterTime: (elapsedSec: number) => void;
  setBridgeDestroyed: (bridgeIndex: number, destroyed: boolean) => boolean;
  bridgeDecalClearer: (
    bridgeIndex: number
  ) => ((x: number, z: number, radius: number) => boolean) | null;
  dispose: () => void;
}

/**
 * Separable 2-pass blur for smooth organic biome masks (forest humus, dirt wear).
 */
function blurField(src: Float32Array, w: number, h: number, passes = 2): Float32Array {
  const n = w * h;
  const cur = new Float32Array(src);
  const tmp = new Float32Array(n);
  for (let p = 0; p < passes; p++) {
    for (let z = 0; z < h; z++) {
      const row = z * w;
      for (let x = 0; x < w; x++) {
        const xm = x > 0 ? x - 1 : x;
        const xp = x + 1 < w ? x + 1 : x;
        tmp[row + x] = (cur[row + xm] + cur[row + x] * 2 + cur[row + xp]) * 0.25;
      }
    }
    for (let z = 0; z < h; z++) {
      const zm = z > 0 ? z - 1 : z;
      const zp = z + 1 < h ? z + 1 : z;
      const row = z * w;
      const rowM = zm * w;
      const rowP = zp * w;
      for (let x = 0; x < w; x++) {
        cur[row + x] = (tmp[rowM + x] + tmp[row + x] * 2 + tmp[rowP + x]) * 0.25;
      }
    }
  }
  return cur;
}

function tHashJs(px: number, pz: number): number {
  const s = Math.sin(px * 127.1 + pz * 311.7) * 43758.5453123;
  return s - Math.floor(s);
}

function tNoiseJs(px: number, pz: number): number {
  const ix = Math.floor(px);
  const iz = Math.floor(pz);
  let fx = px - ix;
  let fz = pz - iz;
  fx = fx * fx * (3 - 2 * fx);
  fz = fz * fz * (3 - 2 * fz);
  const a = tHashJs(ix, iz);
  const b = tHashJs(ix + 1, iz);
  const c = tHashJs(ix, iz + 1);
  const d = tHashJs(ix + 1, iz + 1);
  const ab = a + (b - a) * fx;
  const cd = c + (d - c) * fx;
  return ab + (cd - ab) * fz;
}

function tFbmJs(px: number, pz: number): number {
  return (
    0.55 * tNoiseJs(px, pz) +
    0.30 * tNoiseJs(px * 2.07 + 13.4, pz * 2.07 + 7.9) +
    0.15 * tNoiseJs(px * 4.19 + 29.1, pz * 4.19 + 19.3)
  );
}

function glslVec3(c: Rgb): string {
  return `vec3(${c.map((v) => v.toFixed(3)).join(', ')})`;
}

/**
 * Builds the smooth RA2+ multi-layer splatted terrain mesh, smooth SDF deep-navy river water,
 * vector 0°/±45°/90° roads & bridges, urban plazas, and mixed foliage/props!
 *
 * ZERO checkerboard tiling, ZERO 5% tile-edge blurring, ZERO jagged staircase shorelines!
 */
/** Rendered ground height for a tile: sim height bent into riverbeds and banks. */
export function sculptedTerrainY(height: number, riverSdf: number): number {
  if (riverSdf < 0.0) {
    // Smooth riverbed bowl, always below the water surface.
    const depthT = Math.min(1.0, -riverSdf / 2.2);
    return Math.min(height, WATER_LEVEL_Y - 0.14 - depthT * (WATER_LEVEL_Y - RIVERBED_MIN_Y));
  }
  if (riverSdf < 1.8) {
    // Gentle bank that stays above water on all dry land, so the visible waterline matches
    // where the sim allows movement.
    const bankT = riverSdf / 1.8;
    const smoothT = bankT * bankT * (3 - 2 * bankT);
    const shoreY = WATER_LEVEL_Y + 0.02;
    return shoreY + (Math.max(shoreY, height) - shoreY) * smoothT;
  }
  return height;
}

export function buildTerrainVisuals(
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  types: Uint8Array,
  riverSdfInput: Float32Array | null,
  featuresInput: MapFeatures | null,
  textures: ProceduralTextureSuite,
  coniferGeo: THREE.BufferGeometry,
  palette: BiomePalette,
  buildings: readonly Footprint[] = []
): TerrainVisuals {
  const group = new THREE.Group();
  const ownedGeos: THREE.BufferGeometry[] = [];
  const ownedMats: THREE.Material[] = [];
  const ownedTexs: THREE.Texture[] = [];

  const features = featuresInput ?? emptyMapFeatures();
  const nCells = mapWidth * mapHeight;
  const riverSdf =
    riverSdfInput && riverSdfInput.length === nCells
      ? riverSdfInput
      : computeFallbackRiverSdf(mapWidth, mapHeight, types);

  // --- 1. Build smooth RGBA splat-weight DataTexture (LinearFilter -> sub-pixel smooth curves!) ---
  const forestRaw = new Float32Array(nCells);
  const dirtRaw = new Float32Array(nCells);
  const fordRaw = new Float32Array(nCells);

  for (let i = 0; i < nCells; i++) {
    const k = types[i] as TerrainKind;
    if (k === TerrainKind.Forest) forestRaw[i] = 1.0;
    if (k === TerrainKind.Cliff) dirtRaw[i] = 0.65;
    // Tilled soil between the rows
    if (k === TerrainKind.Crops || k === TerrainKind.FlattenedCrops) dirtRaw[i] = 0.8;
    if (k === TerrainKind.Ford) {
      fordRaw[i] = 1.0;
      dirtRaw[i] = 0.9;
    }
  }

  // Stamp subtle dirt clearings around DirtTrack roads & cliff skirts
  for (let r = 0; r < features.roads.length; r++) {
    const rd = features.roads[r];
    if (rd.kind !== 'DirtTrack') continue;
    for (let s = 0; s < rd.points.length - 1; s++) {
      const [ax, az] = rd.points[s];
      const [bx, bz] = rd.points[s + 1];
      const pad = rd.width * 0.75 + 2.0;
      const minX = Math.max(0, Math.floor(Math.min(ax, bx) - pad));
      const maxX = Math.min(mapWidth - 1, Math.ceil(Math.max(ax, bx) + pad));
      const minZ = Math.max(0, Math.floor(Math.min(az, bz) - pad));
      const maxZ = Math.min(mapHeight - 1, Math.ceil(Math.max(az, bz) + pad));
      for (let z = minZ; z <= maxZ; z++) {
        for (let x = minX; x <= maxX; x++) {
          const d = distanceToSegment({ x, z }, { x: ax, z: az }, { x: bx, z: bz });
          if (d < pad) {
            const w = Math.max(0, 1 - d / pad) * 0.75;
            const idx = z * mapWidth + x;
            if (w > dirtRaw[idx]) dirtRaw[idx] = w;
          }
        }
      }
    }
  }

  const forestSmooth = blurField(forestRaw, mapWidth, mapHeight, 3);
  const dirtSmooth = blurField(dirtRaw, mapWidth, mapHeight, 3);
  const fordSmooth = blurField(fordRaw, mapWidth, mapHeight, 1);

  const splatBytes = new Uint8Array(nCells * 4);
  for (let i = 0; i < nCells; i++) {
    const sdfNorm = Math.max(0, Math.min(1, riverSdf[i] / (SDF_ENCODE_RANGE * 2) + 0.5));
    const o = i * 4;
    splatBytes[o] = Math.round(sdfNorm * 255);
    splatBytes[o + 1] = Math.round(Math.max(0, Math.min(1, forestSmooth[i])) * 255);
    splatBytes[o + 2] = Math.round(Math.max(0, Math.min(1, dirtSmooth[i])) * 255);
    splatBytes[o + 3] = Math.round(Math.max(0, Math.min(1, fordSmooth[i])) * 255);
  }
  const splatTex = new THREE.DataTexture(splatBytes, mapWidth, mapHeight, THREE.RGBAFormat);
  splatTex.magFilter = THREE.LinearFilter;
  splatTex.minFilter = THREE.LinearFilter;
  splatTex.wrapS = THREE.ClampToEdgeWrapping;
  splatTex.wrapT = THREE.ClampToEdgeWrapping;
  splatTex.colorSpace = THREE.NoColorSpace;
  splatTex.flipY = false;
  splatTex.needsUpdate = true;
  ownedTexs.push(splatTex);

  // --- 2. Sculpted Smooth Heightfield Geometry (zero jagged river stair-steps!) ---
  const terrainGeo = new THREE.PlaneGeometry(mapWidth - 1, mapHeight - 1, mapWidth - 1, mapHeight - 1);
  terrainGeo.rotateX(-Math.PI / 2);
  terrainGeo.translate((mapWidth - 1) * 0.5, 0, (mapHeight - 1) * 0.5);
  const posAttr = terrainGeo.attributes.position as THREE.BufferAttribute;
  // Pre-bake low-frequency static meadow/dirt fBM noise once per vertex (eliminates 36 sin() calls/pixel!)
  const terrainNoiseArr = new Float32Array(nCells * 3);

  const surfaceHeights = new Float32Array(nCells);

  for (let z = 0; z < mapHeight; z++) {
    for (let x = 0; x < mapWidth; x++) {
      const idx = z * mapWidth + x;
      const sdf = riverSdf[idx];
      const vy =
        (types[idx] as TerrainKind) === TerrainKind.Ford
          ? WATER_LEVEL_Y - 0.07
          : sculptedTerrainY(heights[idx], sdf);
      surfaceHeights[idx] = vy;
      posAttr.setY(idx, vy);
      const n3 = idx * 3;
      terrainNoiseArr[n3] = tFbmJs(x * 0.032, z * 0.032);
      terrainNoiseArr[n3 + 1] = tFbmJs(x * 0.095 + 7.3, z * 0.095 + 4.1);
      terrainNoiseArr[n3 + 2] = tFbmJs(x * 0.055 + 41.2, z * 0.055 + 17.8);
    }
  }
  terrainGeo.setAttribute('aTerrainNoise', new THREE.BufferAttribute(terrainNoiseArr, 3));
  terrainGeo.computeVertexNormals();
  ownedGeos.push(terrainGeo);

  const bankWidth = palette.bankWidth ?? 2.55;
  const waterShoalRange = palette.waterShoalRange ?? 2.0;
  const waterDeepRange = palette.waterDeepRange ?? 3.8;

  // --- 3. Multi-Layer Procedural Texture Splatting + Normal-Mapped Matte Terrain Material ---
  // Per-fragment MeshLambertMaterial avoids expensive GGX specular BRDF on matte (roughness ~0.92) ground.
  const terrainMat = new THREE.MeshLambertMaterial({
    color: 0xffffff,
  });

  terrainMat.onBeforeCompile = (shader) => {
    shader.uniforms.uSplatMap = { value: splatTex };
    shader.uniforms.uMapSize = { value: new THREE.Vector2(mapWidth, mapHeight) };
    shader.uniforms.uGrassTex = { value: textures.grassAlbedo };
    shader.uniforms.uGrassNorm = { value: textures.grassNormal };
    shader.uniforms.uDirtTex = { value: textures.dirtAlbedo };
    shader.uniforms.uDirtNorm = { value: textures.dirtNormal };
    shader.uniforms.uCliffTex = { value: textures.cliffAlbedo };
    shader.uniforms.uCliffNorm = { value: textures.cliffNormal };
    shader.uniforms.uBankTex = { value: textures.sandBankAlbedo };
    shader.uniforms.uBankNorm = { value: textures.sandBankNormal };

    shader.vertexShader = shader.vertexShader
      .replace(
        '#include <common>',
        `#include <common>
attribute vec3 aTerrainNoise;
varying vec2 vTerrainXZ;
varying float vTerrainY;
varying vec3 vWorldNorm;
varying vec3 vTerrainNoise;
varying float vGrassFade;`
      )
      .replace(
        '#include <begin_vertex>',
        `#include <begin_vertex>
vTerrainXZ = position.xz;
vTerrainY = position.y;
vWorldNorm = normalize(normal);
vTerrainNoise = aTerrainNoise;
// The camera is orthographic, so this is its vertical half-extent. It doesn't depend on the resolution.
float tZoom = 1.0 / projectionMatrix[1][1];
vGrassFade = ${GROUND_FADE_MAX.toFixed(2)} * smoothstep(${GROUND_FADE_START.toFixed(1)}, ${GROUND_FADE_END.toFixed(1)}, tZoom);`
      );

    shader.fragmentShader = shader.fragmentShader
      .replace(
        '#include <common>',
        `#include <common>
uniform sampler2D uSplatMap;
uniform vec2 uMapSize;
uniform sampler2D uGrassTex;
uniform sampler2D uGrassNorm;
uniform sampler2D uDirtTex;
uniform sampler2D uDirtNorm;
uniform sampler2D uCliffTex;
uniform sampler2D uCliffNorm;
uniform sampler2D uBankTex;
uniform sampler2D uBankNorm;
varying vec2 vTerrainXZ;
varying float vTerrainY;
varying vec3 vWorldNorm;
varying vec3 vTerrainNoise;
varying float vGrassFade;

// Sin-free value noise (only evaluated in the narrow rural riverbank shoreline band!)
float tHash(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}
float tNoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float a = tHash(i);
  float b = tHash(i + vec2(1.0, 0.0));
  float c = tHash(i + vec2(0.0, 1.0));
  float d = tHash(i + vec2(1.0, 1.0));
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
float tFbm(vec2 p) {
  float v = 0.0;
  v += 0.55 * tNoise(p);
  v += 0.30 * tNoise(p * 2.07 + vec2(13.4, 7.9));
  v += 0.15 * tNoise(p * 4.19 + vec2(29.1, 19.3));
  return v;
}`
      )
      .replace(
        '#include <color_fragment>',
        `#include <color_fragment>
float tRiverSdf = 0.0;
float tDirtMask = 0.0;
float tCliffW = 0.0;
vec3 tTriW = vec3(0.0);
{
  vec2 splatUv = (vTerrainXZ + 0.5) / uMapSize;
  vec4 splat = texture2D(uSplatMap, splatUv);
  tRiverSdf = (splat.r - 0.5) * ${(SDF_ENCODE_RANGE * 2).toFixed(1)};
  float forestW = splat.g;
  tDirtMask = splat.b;

  // Dual-octave world-space UVs: the rotated second octave hides the tiling when zoomed in
  vec2 uvNear = vTerrainXZ * 0.088;
  vec2 uvRot = vec2(
    vTerrainXZ.x * 0.80 - vTerrainXZ.y * 0.60,
    vTerrainXZ.x * 0.60 + vTerrainXZ.y * 0.80
  ) * 0.037;

  // 1. Lush Temperate Meadow Grass (pre-baked vertex fBM -> zero per-pixel sin() noise!)
  float macroPatch = vTerrainNoise.x;
  float medPatch = vTerrainNoise.y;
  vec3 gNear = texture2D(uGrassTex, uvNear).rgb;
  vec3 gFar = texture2D(uGrassTex, uvRot).rgb;
  vec3 grassCol = mix(gNear, gFar, 0.34);
  // Zoomed out, fade to the average colour (the 1x1 mip level)
  vec3 grassMean = textureLod(uGrassTex, uvNear, ${Math.log2(textures.grassAlbedo.image.width).toFixed(1)}).rgb;
  grassCol = mix(grassCol, grassMean, vGrassFade);

  // Painterly large-scale tinting (temperate: warm-sunlit vs cool-emerald RA2 meadow!)
  vec3 warmTint = ${glslVec3(palette.groundTintHigh)};
  vec3 lushTint = ${glslVec3(palette.groundTintLow)};
  grassCol *= mix(lushTint, warmTint, smoothstep(0.30, 0.74, macroPatch));
  // Stronger when zoomed out, in place of the faded texture
  grassCol *= mix(0.90 + medPatch * 0.22, 0.80 + medPatch * 0.42, vGrassFade);

  // 2. Woodland Forest Floor (rich mossy shaded earth under tree canopies, or green park turf on concrete biomes)
  ${
    palette.forestFloorColor
      ? `float turfLum = clamp(dot(grassCol, vec3(0.299, 0.587, 0.114)) * 4.15, 0.65, 1.35);
  vec3 forestCol = ${glslVec3(palette.forestFloorColor)} * turfLum * mix(vec3(0.88, 1.0, 0.85), vec3(1.12, 1.06, 0.84), smoothstep(0.28, 0.74, macroPatch));
  vec3 groundCol = mix(grassCol, forestCol, smoothstep(0.10, 0.70, forestW) * 0.94);`
      : `vec3 forestCol = grassCol * ${glslVec3(palette.forestFloorTint)};
  vec3 groundCol = mix(grassCol, forestCol, smoothstep(0.15, 0.82, forestW) * 0.78);`
  }

  // 3. Organic Earth / Dirt Clearings & Subtle Meadow Wear (only sample dirt textures where visible!)
  float organicDirt = forestW < 0.995
    ? smoothstep(0.76, 0.94, vTerrainNoise.z) * ${palette.wornPatches.toFixed(3)}
    : 0.0;
  float dirtW = clamp(max(tDirtMask * 0.88, organicDirt * (1.0 - forestW)), 0.0, 0.90);
  if (dirtW > 0.005) {
    vec3 dNear = texture2D(uDirtTex, vTerrainXZ * 0.105).rgb;
    vec3 dFar = texture2D(uDirtTex, uvRot * 1.35).rgb;
    vec3 dirtCol = mix(dNear, dFar, 0.32);
    groundCol = mix(groundCol, dirtCol, dirtW);
  }

  // 4. Smooth SDF Rural Sandy/Pebble Riverbank + Crisp Wet-Sand Waterline Rim (Ticket 5!)
  if (tRiverSdf < ${(bankWidth + 0.4).toFixed(2)}) {
    vec3 bankCol = texture2D(uBankTex, vTerrainXZ * 0.145).rgb;
    float shoreFbm = (tFbm(vTerrainXZ * 0.78 + vec2(3.1, 7.4)) - 0.5) * 0.24;
    float bankNoise = (medPatch - 0.5) * 0.45 + shoreFbm;
    float sandOuter = smoothstep(${bankWidth.toFixed(2)}, 0.48, tRiverSdf + bankNoise);
    // Crisp narrow wet-sand waterline rim (sdf in [0.0..0.44]) grounding water into dry beach!
    float wetSandRim = smoothstep(0.46, 0.02, tRiverSdf + shoreFbm * 0.75);
    float riverbedDark = smoothstep(0.05, -0.35, tRiverSdf);
    groundCol = mix(groundCol, bankCol, sandOuter * 0.94);
    groundCol *= mix(1.0, 0.62, wetSandRim * ${palette.wetBank.toFixed(3)});
    groundCol *= mix(1.0, 0.58, riverbedDark);
  }

  // 5. True Triplanar Striated Rocky Cliffs (ZERO horizontal UV stretching at ANY azimuth!)
  float slope = clamp(1.0 - vWorldNorm.y, 0.0, 1.0);
  tCliffW = smoothstep(0.08, 0.25, slope);
  if (tCliffW > 0.005) {
    tTriW = pow(abs(vWorldNorm), vec3(4.0));
    tTriW /= max(0.0001, tTriW.x + tTriW.y + tTriW.z);
    vec3 cX = texture2D(uCliffTex, vec2(vTerrainXZ.y * 0.145, vTerrainY * 0.28)).rgb;
    vec3 cY = texture2D(uCliffTex, vTerrainXZ * 0.13).rgb;
    vec3 cZ = texture2D(uCliffTex, vec2(vTerrainXZ.x * 0.145, vTerrainY * 0.28)).rgb;
    vec3 cliffCol = cX * tTriW.x + cY * tTriW.y + cZ * tTriW.z;
    // Slight warm talus skirt at cliff bottom + deep crevice contrast on steepest faces
    cliffCol *= mix(1.08, 0.78, smoothstep(0.28, 0.75, slope));
    // Snow or sand lying on the flatter ledges
    float ledge = smoothstep(0.52, 0.86, vWorldNorm.y + (medPatch - 0.5) * 0.3);
    cliffCol = mix(cliffCol, grassCol, ledge * ${palette.cliffCover.toFixed(3)});
    groundCol = mix(groundCol, cliffCol, tCliffW);
  }

  // Subtle ambient elevation shading (slightly brighter high plateaus, deeper river valleys)
  float elevBoost = clamp((vTerrainY - 1.2) * 0.035, -0.08, 0.12);
  groundCol *= 1.0 + elevBoost;

  diffuseColor.rgb *= groundCol;
}`
      )
      .replace(
        '#include <normal_fragment_maps>',
        `#include <normal_fragment_maps>
{
  vec3 tNorm = (texture2D(uGrassNorm, vTerrainXZ * 0.088).xyz * 2.0 - 1.0) * 0.42 * (1.0 - vGrassFade);

  if (tDirtMask > 0.005) {
    vec3 nDirt = texture2D(uDirtNorm, vTerrainXZ * 0.105).xyz * 2.0 - 1.0;
    tNorm = mix(tNorm, nDirt * 0.58, clamp(tDirtMask, 0.0, 0.9));
  }

  float ruralBankN = smoothstep(${(bankWidth - 0.15).toFixed(2)}, 0.4, tRiverSdf);
  if (ruralBankN > 0.005) {
    vec3 nBank = texture2D(uBankNorm, vTerrainXZ * 0.145).xyz * 2.0 - 1.0;
    tNorm = mix(tNorm, nBank * 0.58, ruralBankN);
  }

  // Triplanar cliff rock normal sampling matching triplanar albedo (gated on tCliffW > 0.005!)
  if (tCliffW > 0.005) {
    vec3 ncX = texture2D(uCliffNorm, vec2(vTerrainXZ.y * 0.145, vTerrainY * 0.28)).xyz * 2.0 - 1.0;
    vec3 ncY = texture2D(uCliffNorm, vTerrainXZ * 0.13).xyz * 2.0 - 1.0;
    vec3 ncZ = texture2D(uCliffNorm, vec2(vTerrainXZ.x * 0.145, vTerrainY * 0.28)).xyz * 2.0 - 1.0;
    vec3 nCliff = ncX * tTriW.x + ncY * tTriW.y + ncZ * tTriW.z;
    tNorm = mix(tNorm, nCliff * 1.12, tCliffW);
  }

  // Convert tangent perturbation into view-space normal cleanly (triplanar cliff Y relief!)
  vec3 worldPerturb = normalize(vWorldNorm + vec3(
    tNorm.x * 0.50,
    tNorm.y * 0.54 * tCliffW,
    tNorm.y * 0.50 * (1.0 - tCliffW * 0.65)
  ));
  normal = normalize((viewMatrix * vec4(worldPerturb, 0.0)).xyz);
}`
      );
  };
  terrainMat.customProgramCacheKey = () => `ochre-ra2-splat-terrain-v7-${palette.name}`;
  ownedMats.push(terrainMat);

  const terrainMesh = new THREE.Mesh(terrainGeo, terrainMat);
  terrainMesh.receiveShadow = true;
  // Render terrain LAST among opaque objects (after units/buildings/foliage/roads/plazas/rubble 0..7)
  // so hardware Early-Z rejects terrain pixels occluded behind structures, trees, and roads!
  terrainMesh.renderOrder = 8;
  group.add(terrainMesh);

  // --- 4. Smooth SDF Deep-Navy River Water Sheet (ZERO jagged triangles, ZERO polka dots!) ---
  const waterUniforms = {
    uTime: { value: 0.0 },
    uSplatMap: { value: splatTex },
    uMapSize: { value: new THREE.Vector2(mapWidth, mapHeight) },
    uDeepCol: { value: new THREE.Vector3(...palette.waterDeep) },
    uMidCol: { value: new THREE.Vector3(...palette.waterMid) },
    uShoalCol: { value: new THREE.Vector3(...palette.waterShoal) },
    uFoamCol: { value: new THREE.Vector3(...palette.waterFoam) },
  };

  // Single lightweight water plane over the map, fragment-clipped seamlessly to riverSdf <= 0.35!
  // Only renders if the map actually contains river cells (`minSdf < 0.2`).
  let waterMesh: THREE.Mesh | null = null;
  let minSdf = 99;
  for (let i = 0; i < nCells; i++) {
    if (riverSdf[i] < minSdf) minSdf = riverSdf[i];
  }
  if (minSdf < 0.25) {
    const waterGeo = new THREE.PlaneGeometry(mapWidth - 1, mapHeight - 1, 1, 1);
    waterGeo.rotateX(-Math.PI / 2);
    waterGeo.translate((mapWidth - 1) * 0.5, WATER_LEVEL_Y, (mapHeight - 1) * 0.5);
    ownedGeos.push(waterGeo);

    const waterMat = new THREE.ShaderMaterial({
      uniforms: waterUniforms,
      vertexShader: /* glsl */ `
        varying vec2 vWxz;
        varying float vZoom;
        void main() {
          vWxz = position.xz;
          vZoom = 1.0 / projectionMatrix[1][1];
          gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
        }
      `,
      fragmentShader: /* glsl */ `
        uniform float uTime;
        uniform sampler2D uSplatMap;
        uniform vec2 uMapSize;
        uniform vec3 uDeepCol;
        uniform vec3 uMidCol;
        uniform vec3 uShoalCol;
        uniform vec3 uFoamCol;
        varying vec2 vWxz;
        varying float vZoom;

        float wHash(vec2 p) {
          return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123);
        }
        float wNoise(vec2 p) {
          vec2 i = floor(p);
          vec2 f = fract(p);
          f = f * f * (3.0 - 2.0 * f);
          return mix(
            mix(wHash(i), wHash(i + vec2(1.0, 0.0)), f.x),
            mix(wHash(i + vec2(0.0, 1.0)), wHash(i + vec2(1.0, 1.0)), f.x),
            f.y
          );
        }
        float wFbm(vec2 p) {
          return 0.60 * wNoise(p) + 0.40 * wNoise(p * 2.13 + vec2(11.7, 5.3));
        }

        void main() {
          vec2 uv = (vWxz + 0.5) / uMapSize;
          vec4 splat = texture2D(uSplatMap, uv);
          float sdf = (splat.r - 0.5) * ${(SDF_ENCODE_RANGE * 2).toFixed(1)};
          float fordW = splat.a;
        
          // High-frequency organic shoreline ripple perturbation eliminates curve faceting (Ticket 5!)
          float shoreWobble = (wFbm(vWxz * 0.78 + vec2(3.1, 7.4)) - 0.5) * 0.24;
          float sdfP = sdf + shoreWobble;

          // Crisp natural waterline alpha transition (zero airbrushed gradient blur at h=6.0!)
          float waterAlpha = smoothstep(0.06, -0.06, sdfP);
          if (waterAlpha < 0.01) discard;

          float depth = max(0.0, -sdfP);
          // Aperiodic domain-warped fBM water ripples (zero regular sine tile grid at any altitude).
          float wZoomFade = 1.0 - 0.68 * smoothstep(28.0, 95.0, vZoom);
          vec2 pA = vec2(vWxz.x * 0.19 + vWxz.y * 0.11, -vWxz.x * 0.11 + vWxz.y * 0.19);
          vec2 pB = vec2(vWxz.x * 0.13 - vWxz.y * 0.23, vWxz.x * 0.23 + vWxz.y * 0.13);
          float wWarpX = wFbm(pA * 0.62 + vec2(uTime * 0.09, -uTime * 0.06));
          float wWarpY = wFbm(pB * 0.58 + vec2(-uTime * 0.07, uTime * 0.08));
          vec2 warpOff = (vec2(wWarpX, wWarpY) - 0.5) * 1.45;
          float n1 = wFbm(pA + warpOff + vec2(uTime * 0.16, uTime * 0.08));
          float n2 = wFbm(pB * 1.73 - warpOff * 0.8 + vec2(-uTime * 0.14, uTime * 0.11));
          float wave = (n1 * 0.58 + n2 * 0.42) * 2.0 - 1.0;

          float macroVar = wFbm(vWxz * 0.032 + vec2(4.7, 9.2));
          float sheenRidge = smoothstep(0.58, 0.88, n1 * 0.5 + n2 * 0.5);
          float sheen = sheenRidge * sheenRidge * 0.045 * wZoomFade;

          // Depth-graded deep RA2 slate-navy core -> mid slate -> rural turquoise shoal
          float deepFactor = smoothstep(0.0, ${waterDeepRange.toFixed(1)}, depth);
          vec3 col = mix(uMidCol, uDeepCol, deepFactor);
          col *= 0.90 + macroVar * 0.20;
          col = mix(col, uMidCol * 1.16, clamp(0.35 + wave * 0.28, 0.0, 1.0) * 0.38 * wZoomFade);

          // Rural shallow shoal & delicate crisp shoreline foam/ripple lace (sdf in [-0.26..0.02])
          float shoalT = smoothstep(${waterShoalRange.toFixed(1)}, 0.0, depth);
          col = mix(col, uShoalCol, shoalT * 0.58);

          float laceNoise = wFbm(vWxz * 1.45 + vec2(uTime * 0.20, -uTime * 0.14));
          float foamLine = smoothstep(0.26, 0.02, depth + (laceNoise - 0.5) * 0.14);
          col = mix(col, uFoamCol, foamLine * (0.28 + 0.14 * wave));

          // Shallow rocky river fords: brighter shoal water, lively riffles, clearer gravel bar beneath
          if (fordW > 0.02) {
            float riffle = smoothstep(0.15, 0.85, 0.5 + 0.5 * wave + (laceNoise - 0.5) * 0.5);
            vec3 fordCol = mix(uShoalCol * 1.35, uFoamCol, riffle * 0.42);
            col = mix(col, fordCol, fordW * 0.72);
          }

          col += vec3(0.22, 0.42, 0.58) * sheen;

          gl_FragColor = vec4(col, waterAlpha * mix(0.96, 0.55, fordW));
          #include <tonemapping_fragment>
          #include <colorspace_fragment>
        }
      `,
      transparent: true,
      depthWrite: true,
    });
    ownedMats.push(waterMat);

    waterMesh = new THREE.Mesh(waterGeo, waterMat);
    waterMesh.renderOrder = 0;
    group.add(waterMesh);
  }

  // --- 5. Vector 0°/±45°/90° Roads, Urban Plazas & True 3D Masonry Bridges ---
  // The surface is needed for the whole match, when the simulation's memory may have moved.
  const landTypes = types.slice();
  const ground = new RoadGround(
    mapWidth,
    mapHeight,
    heights.slice(),
    riverSdf.slice(),
    landTypes
  );
  const roadLayout = new RoadLayout(features, ground);
  const roadBridge = buildRoadBridgeVisuals(roadLayout, textures, palette);
  group.add(roadBridge.group);

  // --- 6. Mixed Pine + Broadleaf Trees, Undergrowth Shrubs & Sculpted Granite Rock Outcrops ---
  const foliage = buildFoliagePropsVisuals(
    mapWidth,
    mapHeight,
    heights,
    types,
    riverSdf,
    features,
    coniferGeo,
    palette
  );
  group.add(foliage.group);

  // --- 7. Meadows, fences, carts and more on the open ground ---
  const decor = new GroundDecor(
    {
      width: mapWidth,
      height: mapHeight,
      types: landTypes,
      features,
      heightAt: (x, z) => ground.interpolate(surfaceHeights, { x, z }),
      occupied: foliage.occupied,
    },
    palette,
    buildings
  );
  group.add(decor.group);

  return {
    group,
    terrainMesh,
    surface: new RoadSurface(roadLayout, surfaceHeights),
    waterMesh,
    setFoliageVisible: foliage.setCanopyVisible,
    syncTreeFow: foliage.syncFow,
    decor,
    clearUnder: (footprints) => {
      foliage.clearUnder(footprints);
      decor.clearUnder(footprints);
    },
    crushUnder: (x, z, heading, simTick) => {
      const t = simTick ?? decor.currentSimTick;
      foliage.crushUnder(x, z, heading, t);
      decor.crushUnder(x, z, heading, t);
    },
    setCurrentSimTick: (tick) => {
      decor.currentSimTick = tick;
    },
    invalidateFoliage: () => {
      foliage.invalidateFoliage();
    },
    rewindDecor: (maxTick) => {
      foliage.rewindCrushed(maxTick);
      decor.rewindToTick(maxTick);
      foliage.invalidateFoliage();
    },
    exportDecorState: () => ({
      foliageCrushed: foliage.exportCrushed(),
      groundDecor: decor.exportState(),
    }),
    restoreDecorState: (state) => {
      foliage.restoreCrushed(state?.foliageCrushed);
      decor.restoreState(state?.groundDecor);
    },
    updateWaterTime: (elapsedSec: number) => {
      waterUniforms.uTime.value = elapsedSec;
    },
    setBridgeDestroyed: roadBridge.setBridgeDestroyed,
    bridgeDecalClearer: roadBridge.bridgeDecalClearer,
    dispose: () => {
      roadBridge.dispose();
      foliage.dispose();
      decor.dispose();
      for (const g of ownedGeos) g.dispose();
      for (const m of ownedMats) m.dispose();
      for (const t of ownedTexs) t.dispose();
    },
  };
}
