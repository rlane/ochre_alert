import * as THREE from 'three';
import { FowState, TerrainKind } from '../bridge/abi';

export interface TerrainVisuals {
  group: THREE.Group;
  treeMesh: THREE.InstancedMesh;
  syncTreeFow: (fowGrid: Uint8Array, omniscient: boolean, fowEnabled: boolean) => void;
  updateWaterTime: (elapsedSec: number) => void;
}

const WATER_LEVEL_Y = 0.28;
const SHORELINE_VERTEX_Y = 0.26;
const RIVERBED_VERTEX_Y = -0.45;
const BRIDGE_WALL_BOTTOM_Y = -0.2;

/**
 * Builds the 256x256 Red Alert 2-inspired low-poly terrain mesh:
 * - Sharp per-tile colors with exact 5% smooth edge transition (`EDGE = 0.05`) PLUS
 *   high-frequency world-space procedural micro-detail per TerrainKind (0 extra draw calls):
 *   mottled grass tufts, fine asphalt road grain, rocky striated cliffs, sandy pebble banks.
 * - Full directional shadow receiving (`terrainMesh.receiveShadow = true`, `bridgeMesh.receiveShadow = true`).
 * - Deep-navy animated water shader with turquoise shoal/foam shoreline rims & subtle wave glint.
 * - Flat-topped 3D Bridge Decks with concrete side masonry courses & diagonal/axis-aligned guardrails.
 * - Multi-tone temperate instanced forest trees casting crisp directional shadows and honoring FoW.
 */
export function buildTerrainVisuals(
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  types: Uint8Array,
  treeGeo: THREE.BufferGeometry,
  bridgeRailGeo: THREE.BufferGeometry
): TerrainVisuals {
  const group = new THREE.Group();

  const segX = mapWidth - 1;
  const segZ = mapHeight - 1;
  const geo = new THREE.PlaneGeometry(segX, segZ, segX, segZ);
  geo.rotateX(-Math.PI * 0.5);
  geo.translate(segX * 0.5, 0, segZ * 0.5);

  const pos = geo.attributes.position as THREE.BufferAttribute;
  const tileRgba = new Uint8Array(mapWidth * mapHeight * 4);
  const c = new THREE.Color();
  const srgbScratch = { r: 0, g: 0, b: 0 };

  const treeList: number[] = []; // [x, y, z, rotY, scale, cellIdx, toneVariant]
  const waterPositions: number[] = [];
  const waterShoreFactors: number[] = []; // 1.0 = touching shore/bank, 0.0 = deep center water
  const bridgePositions: number[] = [];
  const bridgeColors: number[] = [];
  const railCoords: number[] = []; // [x, y, z, rotY]

  const cellKindAt = (x: number, z: number): TerrainKind => {
    if (x < 0 || z < 0 || x >= mapWidth || z >= mapHeight) return TerrainKind.Open;
    return types[z * mapWidth + x] as TerrainKind;
  };

  const isLandKind = (k: TerrainKind): boolean =>
    k !== TerrainKind.Water && k !== TerrainKind.Bridge;

  const pushBridgeQuad = (
    ax: number, ay: number, az: number,
    bx: number, by: number, bz: number,
    cx: number, cy: number, cz: number,
    dx: number, dy: number, dz: number,
    col: THREE.Color
  ): void => {
    bridgePositions.push(
      ax, ay, az, bx, by, bz, cx, cy, cz,
      ax, ay, az, cx, cy, cz, dx, dy, dz
    );
    for (let k = 0; k < 6; k++) {
      bridgeColors.push(col.r, col.g, col.b);
    }
  };

  const deckColor = new THREE.Color();
  const wallColorNS = new THREE.Color(0x5b6470);
  const wallColorEW = new THREE.Color(0x4c5460);

  // Pass 1: Underlying terrain vertex heights (sawtooth-free shorelines + flush Road/Bridge abutments)
  for (let vz = 0; vz < mapHeight; vz++) {
    for (let vx = 0; vx < mapWidth; vx++) {
      const idx = vz * mapWidth + vx;
      let touchesWater = false;
      let touchesLand = false;
      let touchesBridge = false;

      for (let dz = -1; dz <= 0; dz++) {
        for (let dx = -1; dx <= 0; dx++) {
          const cx = vx + dx;
          const cz = vz + dz;
          if (cx < 0 || cz < 0 || cx >= mapWidth || cz >= mapHeight) continue;
          const k = types[cz * mapWidth + cx] as TerrainKind;
          if (k === TerrainKind.Water) touchesWater = true;
          else if (k === TerrainKind.Bridge) touchesBridge = true;
          else touchesLand = true;
        }
      }

      let vy = heights[idx];
      if (touchesWater && !touchesLand) {
        vy = RIVERBED_VERTEX_Y;
      } else if (touchesWater && touchesLand) {
        vy = Math.min(vy, SHORELINE_VERTEX_Y);
      } else if (touchesBridge && !touchesLand) {
        vy = RIVERBED_VERTEX_Y;
      }
      pos.setY(idx, vy);
    }
  }

  // Helper: computes shoreline proximity [0..1] for a water quad corner (vx, vz)
  const waterCornerShore = (vx: number, vz: number): number => {
    for (let dz = -1; dz <= 0; dz++) {
      for (let dx = -1; dx <= 0; dx++) {
        const k = cellKindAt(vx + dx, vz + dz);
        if (isLandKind(k)) return 1.0;
      }
    }
    return 0.0;
  };

  const pushWaterQuad = (x: number, z: number): void => {
    const s00 = waterCornerShore(x, z);
    const s01 = waterCornerShore(x, z + 1);
    const s11 = waterCornerShore(x + 1, z + 1);
    const s10 = waterCornerShore(x + 1, z);
    waterPositions.push(
      x, WATER_LEVEL_Y, z,
      x, WATER_LEVEL_Y, z + 1,
      x + 1, WATER_LEVEL_Y, z + 1,
      x, WATER_LEVEL_Y, z,
      x + 1, WATER_LEVEL_Y, z + 1,
      x + 1, WATER_LEVEL_Y, z
    );
    waterShoreFactors.push(s00, s01, s11, s00, s11, s10);
  };

  // Pass 2: Per-cell tile colors (alpha stores material tag for procedural micro-grain!),
  //         water quads, 3D bridge decks/walls/guardrails, & multi-tone forest trees
  for (let z = 0; z < mapHeight; z++) {
    for (let x = 0; x < mapWidth; x++) {
      const idx = z * mapWidth + x;
      const h = heights[idx];
      const kind = types[idx] as TerrainKind;

      const tileCheck = (x + z) & 1 ? 0.015 : -0.013;
      const elevShade = Math.max(-0.07, Math.min(0.11, (h - 1.2) * 0.032));

      const kindN = cellKindAt(x, z - 1);
      const kindS = cellKindAt(x, z + 1);
      const kindW = cellKindAt(x - 1, z);
      const kindE = cellKindAt(x + 1, z);

      const adjWaterN = kindN === TerrainKind.Water;
      const adjWaterS = kindS === TerrainKind.Water;
      const adjWaterW = kindW === TerrainKind.Water;
      const adjWaterE = kindE === TerrainKind.Water;
      const adjWater = adjWaterN || adjWaterS || adjWaterW || adjWaterE;

      // Material tag encoded in alpha [0..255] for crisp per-material procedural detail
      let matTag = 0; // 0 = grass, 1 = bank, 2 = road, 3 = cliff, 4 = forest, 5 = water

      switch (kind) {
        case TerrainKind.Road: {
          matTag = 2;
          // Crisp RA2 charcoal asphalt with slight curb lift on outer road edge
          const adjNonRoad =
            (kindN !== TerrainKind.Road && kindN !== TerrainKind.Bridge) ||
            (kindS !== TerrainKind.Road && kindS !== TerrainKind.Bridge) ||
            (kindW !== TerrainKind.Road && kindW !== TerrainKind.Bridge) ||
            (kindE !== TerrainKind.Road && kindE !== TerrainKind.Bridge);
          c.setHex(adjNonRoad ? 0x525a65 : 0x454d57);
          c.offsetHSL(0, 0, tileCheck * 0.45);
          break;
        }
        case TerrainKind.Bridge: {
          matTag = 5;
          c.setHex(0x1f4562);
          pushWaterQuad(x, z);

          // Flat-topped 3D concrete/asphalt bridge deck (curb tone on water-adjacent edge!)
          deckColor.setHex(
            adjWater ? 0x8f9aa8 : (x + z) & 1 ? 0x677280 : 0x5e6977
          );
          pushBridgeQuad(
            x, h, z,
            x, h, z + 1,
            x + 1, h, z + 1,
            x + 1, h, z,
            deckColor
          );

          // Solid vertical masonry side aprons plunging below water
          if (kindN !== TerrainKind.Bridge) {
            pushBridgeQuad(
              x, h, z,
              x + 1, h, z,
              x + 1, BRIDGE_WALL_BOTTOM_Y, z,
              x, BRIDGE_WALL_BOTTOM_Y, z,
              wallColorNS
            );
          }
          if (kindS !== TerrainKind.Bridge) {
            pushBridgeQuad(
              x + 1, h, z + 1,
              x, h, z + 1,
              x, BRIDGE_WALL_BOTTOM_Y, z + 1,
              x + 1, BRIDGE_WALL_BOTTOM_Y, z + 1,
              wallColorNS
            );
          }
          if (kindW !== TerrainKind.Bridge) {
            pushBridgeQuad(
              x, h, z + 1,
              x, h, z,
              x, BRIDGE_WALL_BOTTOM_Y, z,
              x, BRIDGE_WALL_BOTTOM_Y, z + 1,
              wallColorEW
            );
          }
          if (kindE !== TerrainKind.Bridge) {
            pushBridgeQuad(
              x + 1, h, z,
              x + 1, h, z + 1,
              x + 1, BRIDGE_WALL_BOTTOM_Y, z + 1,
              x + 1, BRIDGE_WALL_BOTTOM_Y, z,
              wallColorEW
            );
          }

          // Continuous 3D bridge guardrails on water-facing edges (diagonal & straight; skip bridge mouths)
          const touchesLand =
            isLandKind(kindN) || isLandKind(kindS) || isLandKind(kindW) || isLandKind(kindE);
          if (!touchesLand) {
            if (adjWaterN) railCoords.push(x + 0.5, h, z + 0.04, 0);
            if (adjWaterS) railCoords.push(x + 0.5, h, z + 0.96, 0);
            if (adjWaterW) railCoords.push(x + 0.04, h, z + 0.5, Math.PI * 0.5);
            if (adjWaterE) railCoords.push(x + 0.96, h, z + 0.5, Math.PI * 0.5);
          }
          break;
        }
        case TerrainKind.Forest:
          matTag = 4;
          c.setHex(0x366436);
          c.offsetHSL(0, 0.02, tileCheck * 0.8);
          if (x % 3 === 1 && z % 3 === 1) {
            const jx = x + 0.5 + (((x * 37 + z * 17) % 10) - 5) * 0.08;
            const jz = z + 0.5 + (((x * 13 + z * 29) % 10) - 5) * 0.08;
            const rotY = (((x * 73 + z * 41) % 360) * Math.PI) / 180;
            const scale = 0.82 + (((x * 19 + z * 7) & 7) * 0.068);
            const toneVariant = (x * 7 + z * 13) % 3;
            treeList.push(jx, h, jz, rotY, scale, idx, toneVariant);
          }
          break;
        case TerrainKind.Cliff:
          matTag = 3;
          c.setHex(0x787163);
          c.offsetHSL(0, 0, elevShade * 0.9 + tileCheck * 0.5);
          break;
        case TerrainKind.Water: {
          matTag = 5;
          c.setHex(0x1f4562);
          pushWaterQuad(x, z);
          break;
        }
        case TerrainKind.Open:
        default:
          if (adjWater) {
            matTag = 1;
            c.setHex(0x94876b);
            c.offsetHSL(0, 0, tileCheck * 0.5);
          } else {
            matTag = 0;
            // Balanced RA2 temperate grass value so units, shadows & 4-team trim pop effortlessly
            c.setHex(0x578941);
            c.offsetHSL(0, 0.02, tileCheck + elevShade);
          }
          break;
      }

      c.getRGB(srgbScratch, THREE.SRGBColorSpace);
      const ti = idx * 4;
      tileRgba[ti] = Math.round(Math.max(0, Math.min(1, srgbScratch.r)) * 255);
      tileRgba[ti + 1] = Math.round(Math.max(0, Math.min(1, srgbScratch.g)) * 255);
      tileRgba[ti + 2] = Math.round(Math.max(0, Math.min(1, srgbScratch.b)) * 255);
      tileRgba[ti + 3] = Math.min(255, matTag * 42);
    }
  }

  geo.computeVertexNormals();

  // Sharp per-tile color + material-tag lookup texture with NearestFilter
  const tileTex = new THREE.DataTexture(tileRgba, mapWidth, mapHeight, THREE.RGBAFormat);
  tileTex.colorSpace = THREE.SRGBColorSpace;
  tileTex.minFilter = THREE.NearestFilter;
  tileTex.magFilter = THREE.NearestFilter;
  tileTex.generateMipmaps = false;
  tileTex.wrapS = THREE.ClampToEdgeWrapping;
  tileTex.wrapT = THREE.ClampToEdgeWrapping;
  tileTex.needsUpdate = true;

  // MeshLambertMaterial patched with sharp 5%-edge tile blending + procedural RA2 surface grain
  const terrainMat = new THREE.MeshLambertMaterial({ color: 0xffffff });
  terrainMat.onBeforeCompile = (shader) => {
    shader.uniforms.uTileColorTex = { value: tileTex };
    shader.uniforms.uMapSize = { value: new THREE.Vector2(mapWidth, mapHeight) };

    shader.vertexShader = shader.vertexShader
      .replace(
        '#include <common>',
        `#include <common>
varying vec2 vTerrainXZ;
varying float vTerrainY;
varying vec3 vTerrainNorm;`
      )
      .replace(
        '#include <begin_vertex>',
        `#include <begin_vertex>
vTerrainXZ = position.xz;
vTerrainY = position.y;
vTerrainNorm = normal;`
      );

    shader.fragmentShader = shader.fragmentShader
      .replace(
        '#include <common>',
        `#include <common>
uniform sampler2D uTileColorTex;
uniform vec2 uMapSize;
varying vec2 vTerrainXZ;
varying float vTerrainY;
varying vec3 vTerrainNorm;

vec4 sampleTerrainCell(vec2 cell) {
  vec2 clamped = clamp(cell, vec2(0.0), uMapSize - vec2(1.0));
  return texture2D(uTileColorTex, (clamped + vec2(0.5)) / uMapSize);
}

float hash21(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}`
      )
      .replace(
        '#include <color_fragment>',
        `#include <color_fragment>
{
  vec2 p = clamp(vTerrainXZ, vec2(0.0), uMapSize - vec2(0.0005));
  vec2 cell = floor(p);
  vec2 f = fract(p);

  // Exact 5% smooth edge transition (central 90% of every tile stays sharp & crisp!)
  const float EDGE = 0.05;
  float dx = f.x < 0.5 ? -1.0 : 1.0;
  float dz = f.y < 0.5 ? -1.0 : 1.0;
  float wx = f.x < 0.5
    ? 0.5 * (1.0 - smoothstep(0.0, EDGE, f.x))
    : 0.5 * smoothstep(1.0 - EDGE, 1.0, f.x);
  float wz = f.y < 0.5
    ? 0.5 * (1.0 - smoothstep(0.0, EDGE, f.y))
    : 0.5 * smoothstep(1.0 - EDGE, 1.0, f.y);

  vec4 t00 = sampleTerrainCell(cell);
  vec3 c10 = sampleTerrainCell(cell + vec2(dx, 0.0)).rgb;
  vec3 c01 = sampleTerrainCell(cell + vec2(0.0, dz)).rgb;
  vec3 c11 = sampleTerrainCell(cell + vec2(dx, dz)).rgb;
  vec3 tileRgb = mix(mix(t00.rgb, c10, wx), mix(c01, c11, wx), wz);

  // Procedural RA2 high-frequency surface micro-detail (0 extra draw calls)
  float tag = floor(t00.a * 255.0 / 42.0 + 0.5);
  float grainFine = hash21(floor(vTerrainXZ * 7.0)) - 0.5;
  float grainMed = hash21(floor(vTerrainXZ * 3.0)) - 0.5;

  if (tag < 0.5) {
    // Grass: subtle organic micro-tuft grain + gentle lawn mottling
    float mottle = sin(vTerrainXZ.x * 0.42 + cos(vTerrainXZ.y * 0.37)) * 0.025;
    tileRgb *= 1.0 + grainFine * 0.08 + grainMed * 0.055 + mottle;
  } else if (tag < 1.5) {
    // Sandy riverbank: crisp pebble speckle grain
    tileRgb *= 1.0 + grainFine * 0.11 + grainMed * 0.05;
  } else if (tag < 2.5) {
    // Asphalt road: fine crisp aggregate grain
    tileRgb *= 1.0 + grainFine * 0.095;
  } else if (tag < 3.5) {
    // Cliff rock: striated horizontal strata + steep crevice darkening
    float strata = sin(vTerrainY * 9.5 + grainMed * 1.4) * 0.09;
    float steep = clamp(1.0 - vTerrainNorm.y, 0.0, 1.0);
    tileRgb *= (1.0 + strata + grainFine * 0.12) * (1.0 - steep * 0.24);
  } else if (tag < 4.5) {
    // Forest floor: mossy pine-needle texture
    tileRgb *= 1.0 + grainFine * 0.09 + grainMed * 0.07;
  }

  diffuseColor.rgb *= tileRgb;
}`
      );
  };
  terrainMat.customProgramCacheKey = () => 'ochre-ra2-terrain-v2';

  const terrainMesh = new THREE.Mesh(geo, terrainMat);
  terrainMesh.receiveShadow = true;
  group.add(terrainMesh);

  // Deep-navy animated RA2 water shader with shoal/foam shoreline rim & subtle wave shimmer
  const waterUniforms = {
    uTime: { value: 0.0 },
  };
  if (waterPositions.length > 0) {
    const waterGeo = new THREE.BufferGeometry();
    waterGeo.setAttribute('position', new THREE.Float32BufferAttribute(waterPositions, 3));
    waterGeo.setAttribute('aShore', new THREE.Float32BufferAttribute(waterShoreFactors, 1));
    waterGeo.computeVertexNormals();

    const waterMat = new THREE.ShaderMaterial({
      uniforms: waterUniforms,
      vertexShader: /* glsl */ `
        attribute float aShore;
        varying vec2 vWxz;
        varying float vShore;
        void main() {
          vWxz = position.xz;
          vShore = aShore;
          gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
        }
      `,
      fragmentShader: /* glsl */ `
        uniform float uTime;
        varying vec2 vWxz;
        varying float vShore;
        void main() {
          // Deep RA2 slate-navy river center transitioning to turquoise shoal + crisp shore foam
          vec3 deepCol = vec3(0.07, 0.24, 0.42);
          vec3 midCol = vec3(0.11, 0.36, 0.58);
          vec3 shoalCol = vec3(0.26, 0.62, 0.76);
          vec3 foamCol = vec3(0.76, 0.91, 0.98);

          float w1 = sin(vWxz.x * 1.45 + vWxz.y * 0.95 + uTime * 1.6);
          float w2 = cos(vWxz.x * 0.85 - vWxz.y * 1.65 - uTime * 1.2);
          float ripple = (w1 * 0.5 + w2 * 0.5);
          float glint = smoothstep(0.68, 0.96, ripple) * 0.14;

          vec3 col = mix(deepCol, midCol, clamp(0.45 + ripple * 0.22 + vShore * 0.35, 0.0, 1.0));
          col = mix(col, shoalCol, smoothstep(0.35, 0.88, vShore) * 0.68);
          float foamBand = smoothstep(0.84, 0.99, vShore + ripple * 0.06);
          col = mix(col, foamCol, foamBand * 0.52);
          col += vec3(0.55, 0.82, 1.0) * glint;

          gl_FragColor = vec4(col, 0.94);
          #include <tonemapping_fragment>
          #include <colorspace_fragment>
        }
      `,
      transparent: true,
      depthWrite: true,
    });
    const waterMesh = new THREE.Mesh(waterGeo, waterMat);
    group.add(waterMesh);
  }

  // Flat-topped 3D Bridge Deck + vertical masonry side aprons (casts & receives crisp shadows!)
  if (bridgePositions.length > 0) {
    const bridgeGeo = new THREE.BufferGeometry();
    bridgeGeo.setAttribute('position', new THREE.Float32BufferAttribute(bridgePositions, 3));
    bridgeGeo.setAttribute('color', new THREE.Float32BufferAttribute(bridgeColors, 3));
    bridgeGeo.computeVertexNormals();
    const bridgeMat = new THREE.MeshLambertMaterial({ vertexColors: true });
    const bridgeMesh = new THREE.Mesh(bridgeGeo, bridgeMat);
    bridgeMesh.castShadow = true;
    bridgeMesh.receiveShadow = true;
    group.add(bridgeMesh);
  }

  // Instanced 3D bridge guardrails
  const railCount = Math.floor(railCoords.length / 4);
  if (railCount > 0) {
    const railMat = new THREE.MeshLambertMaterial({ vertexColors: true });
    const railMesh = new THREE.InstancedMesh(bridgeRailGeo, railMat, railCount);
    railMesh.castShadow = true;
    railMesh.receiveShadow = true;
    const dummy = new THREE.Object3D();
    for (let i = 0; i < railCount; i++) {
      const o = i * 4;
      dummy.position.set(railCoords[o], railCoords[o + 1], railCoords[o + 2]);
      dummy.rotation.set(0, railCoords[o + 3], 0);
      dummy.scale.set(1, 1, 1);
      dummy.updateMatrix();
      railMesh.setMatrixAt(i, dummy.matrix);
    }
    railMesh.instanceMatrix.needsUpdate = true;
    group.add(railMesh);
  }

  // Crisp map frame border
  const borderGeo = new THREE.EdgesGeometry(new THREE.BoxGeometry(segX, 0.4, segZ));
  borderGeo.translate(segX * 0.5, 0.2, segZ * 0.5);
  const borderLines = new THREE.LineSegments(
    borderGeo,
    new THREE.LineBasicMaterial({ color: 0x3b4d63 })
  );
  group.add(borderLines);

  // Multi-tone layered forest trees casting crisp directional shadows + FoW visibility/shroud
  const treeCount = Math.floor(treeList.length / 7);
  const treeData = new Float32Array(treeList);
  const treeMat = new THREE.MeshLambertMaterial({ vertexColors: true });
  const treeMesh = new THREE.InstancedMesh(treeGeo, treeMat, Math.max(1, treeCount));
  treeMesh.frustumCulled = false;
  treeMesh.castShadow = true;
  treeMesh.receiveShadow = false;

  const dummy = new THREE.Object3D();
  const visibleTones = [
    new THREE.Color(0xffffff), // Rich temperate pine
    new THREE.Color(0xe6f0cf), // Warm olive conifer
    new THREE.Color(0xcde2d5), // Deep cool spruce
  ];
  const shroudColor = new THREE.Color(0x6c8ca3);

  const treeMatrices = new Float32Array(treeCount * 16);
  for (let i = 0; i < treeCount; i++) {
    const o = i * 7;
    const sc = treeData[o + 4];
    const tone = treeData[o + 6] | 0;
    dummy.position.set(treeData[o], treeData[o + 1], treeData[o + 2]);
    dummy.rotation.set(0, treeData[o + 3], 0);
    dummy.scale.set(sc, sc * (0.92 + (tone * 0.08)), sc);
    dummy.updateMatrix();
    dummy.matrix.toArray(treeMatrices, i * 16);
    treeMesh.setMatrixAt(i, dummy.matrix);
    treeMesh.setColorAt(i, visibleTones[tone % visibleTones.length]);
  }
  treeMesh.count = treeCount;
  treeMesh.instanceMatrix.needsUpdate = true;
  if (treeMesh.instanceColor) treeMesh.instanceColor.needsUpdate = true;
  group.add(treeMesh);

  let lastTreeFowSig = -1;
  const scratchMat = new THREE.Matrix4();

  const syncTreeFow = (fowGrid: Uint8Array, omniscient: boolean, fowEnabled: boolean): void => {
    if (treeCount === 0) return;

    const showAll = omniscient || !fowEnabled || fowGrid.length < mapWidth * mapHeight;
    let sig = showAll ? -2 : 17;
    if (!showAll) {
      for (let i = 0; i < treeCount; i++) {
        sig = ((sig * 31) + fowGrid[treeData[i * 7 + 5]]) | 0;
      }
    }
    if (sig === lastTreeFowSig) return;
    lastTreeFowSig = sig;

    let out = 0;
    for (let i = 0; i < treeCount; i++) {
      const state = showAll ? FowState.Visible : (fowGrid[treeData[i * 7 + 5]] as FowState);
      if (state === FowState.Unexplored) continue;
      scratchMat.fromArray(treeMatrices, i * 16);
      treeMesh.setMatrixAt(out, scratchMat);
      const tone = treeData[i * 7 + 6] | 0;
      treeMesh.setColorAt(
        out,
        state === FowState.Visible ? visibleTones[tone % visibleTones.length] : shroudColor
      );
      out++;
    }
    treeMesh.count = out;
    treeMesh.instanceMatrix.needsUpdate = true;
    if (treeMesh.instanceColor) treeMesh.instanceColor.needsUpdate = true;
  };

  const updateWaterTime = (elapsedSec: number): void => {
    waterUniforms.uTime.value = elapsedSec;
  };

  return { group, treeMesh, syncTreeFow, updateWaterTime };
}
