import * as THREE from 'three';
import { FowState, TerrainKind } from '../bridge/abi';

export interface TerrainVisuals {
  group: THREE.Group;
  treeMesh: THREE.InstancedMesh;
  syncTreeFow: (fowGrid: Uint8Array, omniscient: boolean, fowEnabled: boolean) => void;
}

const WATER_LEVEL_Y = 0.28;
const SHORELINE_VERTEX_Y = 0.26;
const RIVERBED_VERTEX_Y = -0.45;
const BRIDGE_WALL_BOTTOM_Y = -0.2;

/**
 * Builds the 256x256 Red Alert 2-inspired low-poly terrain mesh with:
 * - Crisp per-tile colors sampled from an exact NearestFilter tile DataTexture,
 *   with a smooth transition strictly across the outer 5% edge (0.05 tile width)
 *   into adjacent horizontal, vertical, and corner neighbor tiles (central 90%
 *   of every tile stays 100% sharp and uniform).
 * - Sawtooth-free river shorelines (water-incident terrain vertices stay <= 0.26
 *   so terrain triangles never poke through the 0.28 water surface).
 * - Flat-topped 3D Bridge Deck geometry at exact `heights[idx]` (`BRIDGE_DECK_HEIGHT`)
 *   with solid concrete side walls plunging cleanly below water, continuous river water
 *   flowing underneath, and continuous 3D concrete/steel guardrails along both straight
 *   and diagonal bridge spans (skipping bridge-to-road mouths so units never brush posts).
 * - FoW-aware instanced pine trees.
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

  const treeList: number[] = [];
  const waterPositions: number[] = [];
  const bridgePositions: number[] = [];
  const bridgeColors: number[] = [];
  const railCoords: number[] = []; // [x, y, z, rotY]

  const cellKindAt = (x: number, z: number): TerrainKind => {
    if (x < 0 || z < 0 || x >= mapWidth || z >= mapHeight) return TerrainKind.Open;
    return types[z * mapWidth + x] as TerrainKind;
  };

  const isLandKind = (k: TerrainKind): boolean =>
    k !== TerrainKind.Water && k !== TerrainKind.Bridge;

  // Helper to append a CCW quad with flat per-face vertex color to the 3D bridge mesh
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
  const wallColorEW = new THREE.Color(0x4e5662);

  // Pass 1: Vertex heights for underlying terrain PlaneGeometry.
  // Each vertex (vx, vz) is shared by up to 4 cells: (vx-1, vz-1), (vx, vz-1), (vx-1, vz), (vx, vz).
  // Ensuring every vertex touching a Water cell sits <= SHORELINE_VERTEX_Y (< WATER_LEVEL_Y)
  // eliminates all sawtooth triangles poking through water quads while keeping Road-to-Bridge
  // abutment seams flush at exact `heights[idx]`.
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

  // Pass 2: Per-cell tile colors, river water quads, flat 3D bridge deck + masonry walls + guardrails, & trees
  for (let z = 0; z < mapHeight; z++) {
    for (let x = 0; x < mapWidth; x++) {
      const idx = z * mapWidth + x;
      const h = heights[idx];
      const kind = types[idx] as TerrainKind;

      const tileCheck = (x + z) & 1 ? 0.016 : -0.014;
      const elevShade = Math.max(-0.07, Math.min(0.12, (h - 1.2) * 0.032));

      const kindN = cellKindAt(x, z - 1);
      const kindS = cellKindAt(x, z + 1);
      const kindW = cellKindAt(x - 1, z);
      const kindE = cellKindAt(x + 1, z);

      const adjWaterN = kindN === TerrainKind.Water;
      const adjWaterS = kindS === TerrainKind.Water;
      const adjWaterW = kindW === TerrainKind.Water;
      const adjWaterE = kindE === TerrainKind.Water;
      const adjWater = adjWaterN || adjWaterS || adjWaterW || adjWaterE;

      switch (kind) {
        case TerrainKind.Road: {
          c.setHex(0x545d68);
          c.offsetHSL(0, 0, tileCheck * 0.55);
          break;
        }
        case TerrainKind.Bridge: {
          // Underlying terrain color beneath the 3D bridge matches riverbed water cleanly
          c.setHex(0x285670);

          // Continuous river water flowing cleanly under the bridge deck
          waterPositions.push(
            x, WATER_LEVEL_Y, z,
            x, WATER_LEVEL_Y, z + 1,
            x + 1, WATER_LEVEL_Y, z + 1,
            x, WATER_LEVEL_Y, z,
            x + 1, WATER_LEVEL_Y, z + 1,
            x + 1, WATER_LEVEL_Y, z
          );

          // Flat-topped 3D concrete bridge deck at exact `heights[idx]` (`BRIDGE_DECK_HEIGHT`)
          deckColor.setHex((x + z) & 1 ? 0x86919f : 0x7b8694);
          pushBridgeQuad(
            x, h, z,
            x, h, z + 1,
            x + 1, h, z + 1,
            x + 1, h, z,
            deckColor
          );

          // Solid vertical masonry side aprons on every non-Bridge edge plunging below water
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

          // Continuous 3D bridge guardrails on EVERY water-facing edge of interior bridge cells
          // (works identically for diagonal AND axis-aligned bridges; skips bridge-to-road mouth cells)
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
          c.setHex(0x3a6e38);
          c.offsetHSL(0, 0.02, tileCheck * 0.9);
          if (x % 3 === 1 && z % 3 === 1) {
            const jx = x + 0.5 + (((x * 37 + z * 17) % 10) - 5) * 0.08;
            const jz = z + 0.5 + (((x * 13 + z * 29) % 10) - 5) * 0.08;
            const rotY = (((x * 73 + z * 41) % 360) * Math.PI) / 180;
            const scale = 0.85 + (((x * 19 + z * 7) & 7) * 0.06);
            treeList.push(jx, h, jz, rotY, scale, idx);
          }
          break;
        case TerrainKind.Cliff:
          c.setHex(0x7c776b);
          c.offsetHSL(0, 0, elevShade * 0.85 + tileCheck * 0.6);
          break;
        case TerrainKind.Water: {
          c.setHex(0x285670);
          // Crisp water surface quad covering the exact [x, x+1) × [z, z+1) cell
          waterPositions.push(
            x, WATER_LEVEL_Y, z,
            x, WATER_LEVEL_Y, z + 1,
            x + 1, WATER_LEVEL_Y, z + 1,
            x, WATER_LEVEL_Y, z,
            x + 1, WATER_LEVEL_Y, z + 1,
            x + 1, WATER_LEVEL_Y, z
          );
          break;
        }
        case TerrainKind.Open:
        default:
          if (adjWater) {
            c.setHex(0x8a8168);
            c.offsetHSL(0, 0, tileCheck * 0.6);
          } else {
            c.setHex(0x5d9444);
            c.offsetHSL(0, 0.03, tileCheck + elevShade);
          }
          break;
      }

      c.getRGB(srgbScratch, THREE.SRGBColorSpace);
      const ti = idx * 4;
      tileRgba[ti] = Math.round(Math.max(0, Math.min(1, srgbScratch.r)) * 255);
      tileRgba[ti + 1] = Math.round(Math.max(0, Math.min(1, srgbScratch.g)) * 255);
      tileRgba[ti + 2] = Math.round(Math.max(0, Math.min(1, srgbScratch.b)) * 255);
      tileRgba[ti + 3] = 255;
    }
  }

  geo.computeVertexNormals();

  // Sharp per-tile color lookup texture with NearestFilter (zero texture-level blur)
  const tileTex = new THREE.DataTexture(tileRgba, mapWidth, mapHeight, THREE.RGBAFormat);
  tileTex.colorSpace = THREE.SRGBColorSpace;
  tileTex.minFilter = THREE.NearestFilter;
  tileTex.magFilter = THREE.NearestFilter;
  tileTex.generateMipmaps = false;
  tileTex.wrapS = THREE.ClampToEdgeWrapping;
  tileTex.wrapT = THREE.ClampToEdgeWrapping;
  tileTex.needsUpdate = true;

  // MeshLambertMaterial patched with a sharp 5%-edge tile shader so Three.js scene
  // lighting, tone mapping, and sRGB output match units & buildings identically.
  const terrainMat = new THREE.MeshLambertMaterial({ color: 0xffffff });
  terrainMat.onBeforeCompile = (shader) => {
    shader.uniforms.uTileColorTex = { value: tileTex };
    shader.uniforms.uMapSize = { value: new THREE.Vector2(mapWidth, mapHeight) };

    shader.vertexShader = shader.vertexShader
      .replace(
        '#include <common>',
        `#include <common>
varying vec2 vTerrainXZ;`
      )
      .replace(
        '#include <begin_vertex>',
        `#include <begin_vertex>
vTerrainXZ = position.xz;`
      );

    shader.fragmentShader = shader.fragmentShader
      .replace(
        '#include <common>',
        `#include <common>
uniform sampler2D uTileColorTex;
uniform vec2 uMapSize;
varying vec2 vTerrainXZ;

vec3 sampleTerrainTile(vec2 cell) {
  vec2 clamped = clamp(cell, vec2(0.0), uMapSize - vec2(1.0));
  return texture2D(uTileColorTex, (clamped + vec2(0.5)) / uMapSize).rgb;
}`
      )
      .replace(
        '#include <color_fragment>',
        `#include <color_fragment>
{
  vec2 p = clamp(vTerrainXZ, vec2(0.0), uMapSize - vec2(0.0005));
  vec2 cell = floor(p);
  vec2 f = fract(p);

  // Exact 5% smooth edge transition (central 90% of every tile is 100% pure uniform color)
  const float EDGE = 0.05;
  float dx = f.x < 0.5 ? -1.0 : 1.0;
  float dz = f.y < 0.5 ? -1.0 : 1.0;
  float wx = f.x < 0.5
    ? 0.5 * (1.0 - smoothstep(0.0, EDGE, f.x))
    : 0.5 * smoothstep(1.0 - EDGE, 1.0, f.x);
  float wz = f.y < 0.5
    ? 0.5 * (1.0 - smoothstep(0.0, EDGE, f.y))
    : 0.5 * smoothstep(1.0 - EDGE, 1.0, f.y);

  vec3 c00 = sampleTerrainTile(cell);
  vec3 c10 = sampleTerrainTile(cell + vec2(dx, 0.0));
  vec3 c01 = sampleTerrainTile(cell + vec2(0.0, dz));
  vec3 c11 = sampleTerrainTile(cell + vec2(dx, dz));
  vec3 tileRgb = mix(mix(c00, c10, wx), mix(c01, c11, wx), wz);
  diffuseColor.rgb *= tileRgb;
}`
      );
  };
  terrainMat.customProgramCacheKey = () => 'ochre-sharp-tile-terrain-v1';

  const terrainMesh = new THREE.Mesh(geo, terrainMat);
  terrainMesh.receiveShadow = false;
  group.add(terrainMesh);

  // Per-cell exact river water surface mesh (unobstructed by terrain triangles)
  if (waterPositions.length > 0) {
    const waterGeo = new THREE.BufferGeometry();
    waterGeo.setAttribute('position', new THREE.Float32BufferAttribute(waterPositions, 3));
    waterGeo.computeVertexNormals();
    const waterMat = new THREE.MeshPhongMaterial({
      color: 0x1e86c4,
      emissive: 0x0a2942,
      specular: 0x8ad4ff,
      shininess: 52,
      transparent: true,
      opacity: 0.9,
    });
    const waterMesh = new THREE.Mesh(waterGeo, waterMat);
    group.add(waterMesh);
  }

  // Flat-topped 3D Bridge Deck + vertical masonry side aprons
  if (bridgePositions.length > 0) {
    const bridgeGeo = new THREE.BufferGeometry();
    bridgeGeo.setAttribute('position', new THREE.Float32BufferAttribute(bridgePositions, 3));
    bridgeGeo.setAttribute('color', new THREE.Float32BufferAttribute(bridgeColors, 3));
    bridgeGeo.computeVertexNormals();
    const bridgeMat = new THREE.MeshLambertMaterial({ vertexColors: true });
    const bridgeMesh = new THREE.Mesh(bridgeGeo, bridgeMat);
    group.add(bridgeMesh);
  }

  // Instanced 3D bridge guardrails (diagonal & axis-aligned spans)
  const railCount = Math.floor(railCoords.length / 4);
  if (railCount > 0) {
    const railMat = new THREE.MeshLambertMaterial({ vertexColors: true });
    const railMesh = new THREE.InstancedMesh(bridgeRailGeo, railMat, railCount);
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

  // Instanced low-poly pine trees with dynamic FoW visibility & shroud dimming
  const treeCount = Math.floor(treeList.length / 6);
  const treeData = new Float32Array(treeList);
  const treeMat = new THREE.MeshLambertMaterial({ vertexColors: true });
  const treeMesh = new THREE.InstancedMesh(treeGeo, treeMat, Math.max(1, treeCount));
  treeMesh.frustumCulled = false;

  const dummy = new THREE.Object3D();
  const visibleColor = new THREE.Color(0xffffff);
  const shroudColor = new THREE.Color(0x6c8ca3);

  const treeMatrices = new Float32Array(treeCount * 16);
  for (let i = 0; i < treeCount; i++) {
    const o = i * 6;
    const sc = treeData[o + 4];
    dummy.position.set(treeData[o], treeData[o + 1], treeData[o + 2]);
    dummy.rotation.set(0, treeData[o + 3], 0);
    dummy.scale.set(sc, sc, sc);
    dummy.updateMatrix();
    dummy.matrix.toArray(treeMatrices, i * 16);
    treeMesh.setMatrixAt(i, dummy.matrix);
    treeMesh.setColorAt(i, visibleColor);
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
        sig = ((sig * 31) + fowGrid[treeData[i * 6 + 5]]) | 0;
      }
    }
    if (sig === lastTreeFowSig) return;
    lastTreeFowSig = sig;

    let out = 0;
    for (let i = 0; i < treeCount; i++) {
      const state = showAll ? FowState.Visible : (fowGrid[treeData[i * 6 + 5]] as FowState);
      if (state === FowState.Unexplored) continue;
      scratchMat.fromArray(treeMatrices, i * 16);
      treeMesh.setMatrixAt(out, scratchMat);
      treeMesh.setColorAt(out, state === FowState.Visible ? visibleColor : shroudColor);
      out++;
    }
    treeMesh.count = out;
    treeMesh.instanceMatrix.needsUpdate = true;
    if (treeMesh.instanceColor) treeMesh.instanceColor.needsUpdate = true;
  };

  return { group, treeMesh, syncTreeFow };
}
