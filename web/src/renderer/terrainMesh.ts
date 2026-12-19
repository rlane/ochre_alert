import * as THREE from 'three';
import { FowState, TerrainKind } from '../bridge/abi';

export interface TerrainVisuals {
  group: THREE.Group;
  treeMesh: THREE.InstancedMesh;
  syncTreeFow: (fowGrid: Uint8Array, omniscient: boolean, fowEnabled: boolean) => void;
}

/**
 * Builds the 256x256 Red Alert 2-inspired low-poly terrain mesh with exact
 * visual/sim shoreline parity:
 * - Water quads are emitted ONLY on `TerrainKind.Water` cells (inset slightly
 *   so river blue NEVER visually bleeds onto adjacent passable land or bridge tiles!).
 * - Riverbank edge cells get crisp rocky/sandy embankment shading so shorelines are sharp.
 * - Bridge deck edges bordering water get low-poly 3D concrete guardrails.
 * - Forest pine trees are dynamically hidden in Unexplored FoW and tinted dark blue-green in Shroud.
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
  const vertCount = pos.count;
  const colors = new Float32Array(vertCount * 3);
  const c = new THREE.Color();

  const treeList: number[] = [];
  const waterPositions: number[] = [];
  const railCoords: number[] = []; // [x, y, z, rotY]

  const cellKindAt = (x: number, z: number): TerrainKind => {
    if (x < 0 || z < 0 || x >= mapWidth || z >= mapHeight) return TerrainKind.Open;
    return types[z * mapWidth + x] as TerrainKind;
  };

  for (let z = 0; z < mapHeight; z++) {
    for (let x = 0; x < mapWidth; x++) {
      const idx = z * mapWidth + x;
      let h = heights[idx];
      const kind = types[idx] as TerrainKind;

      // Keep bridge decks crisply elevated above water level
      if (kind === TerrainKind.Bridge) {
        h = Math.max(h, 1.55);
      }
      pos.setY(idx, h);

      const checker = ((x >> 1) + (z >> 1)) & 1 ? 0.025 : -0.015;
      const elevShade = Math.max(-0.08, Math.min(0.14, (h - 1.5) * 0.032));

      const adjWaterN = cellKindAt(x, z - 1) === TerrainKind.Water;
      const adjWaterS = cellKindAt(x, z + 1) === TerrainKind.Water;
      const adjWaterW = cellKindAt(x - 1, z) === TerrainKind.Water;
      const adjWaterE = cellKindAt(x + 1, z) === TerrainKind.Water;
      const adjWater = adjWaterN || adjWaterS || adjWaterW || adjWaterE;

      switch (kind) {
        case TerrainKind.Road: {
          const isStripe =
            (x === 128 || x === 58 || x === 198 || z === 44 || z === 212) && (x + z) % 4 < 2;
          c.setHex(isStripe ? 0xc8b46e : 0x545d68);
          break;
        }
        case TerrainKind.Bridge: {
          c.setHex(adjWater ? 0xb59b62 : 0x76818e);
          // Place 3D bridge guardrails on the far outer concrete lip (0.95 tiles out toward water)
          // and skip the outermost entrance/exit lip tiles so cornering tanks never brush an end post.
          if ((x + z) % 2 === 0) {
            const innerEW =
              cellKindAt(x - 1, z) === TerrainKind.Bridge &&
              cellKindAt(x + 1, z) === TerrainKind.Bridge;
            const innerNS =
              cellKindAt(x, z - 1) === TerrainKind.Bridge &&
              cellKindAt(x, z + 1) === TerrainKind.Bridge;
            if (adjWaterN && innerEW) railCoords.push(x, h, z - 0.95, 0);
            if (adjWaterS && innerEW) railCoords.push(x, h, z + 0.95, 0);
            if (adjWaterW && innerNS) railCoords.push(x - 0.95, h, z, Math.PI * 0.5);
            if (adjWaterE && innerNS) railCoords.push(x + 0.95, h, z, Math.PI * 0.5);
          }
          break;
        }
        case TerrainKind.Forest:
          c.setHex(0x3a6e38);
          c.offsetHSL(0, 0.02, checker * 0.8);
          if (x % 3 === 1 && z % 3 === 1) {
            const jx = x + (((x * 37 + z * 17) % 10) - 5) * 0.14;
            const jz = z + (((x * 13 + z * 29) % 10) - 5) * 0.14;
            const rotY = (((x * 73 + z * 41) % 360) * Math.PI) / 180;
            const scale = 0.85 + (((x * 19 + z * 7) & 7) * 0.06);
            treeList.push(jx, h, jz, rotY, scale, idx);
          }
          break;
        case TerrainKind.Cliff:
          c.setHex(0x7c776b);
          c.offsetHSL(0, 0, elevShade * 0.9);
          break;
        case TerrainKind.Water: {
          c.setHex(0x285670);
          // Emit a crisp water surface quad strictly over this water cell only
          // (inset 0.05 tiles when bordering land so blue never smears onto passable grass!)
          const x0 = x - 0.5 + (adjWaterW ? 0 : 0.06);
          const x1 = x + 0.5 - (adjWaterE ? 0 : 0.06);
          const z0 = z - 0.5 + (adjWaterN ? 0 : 0.06);
          const z1 = z + 0.5 - (adjWaterS ? 0 : 0.06);
          const wy = 0.28;
          waterPositions.push(
            x0, wy, z0, x0, wy, z1, x1, wy, z1,
            x0, wy, z0, x1, wy, z1, x1, wy, z0
          );
          break;
        }
        case TerrainKind.Open:
        default:
          if (adjWater) {
            // Crisp sandy/rocky riverbank embankment matching exact passable edge
            c.setHex(0x8a8168);
          } else {
            c.setHex(0x5d9444);
            c.offsetHSL(0, 0.03, checker + elevShade);
          }
          break;
      }

      const ci = idx * 3;
      colors[ci] = c.r;
      colors[ci + 1] = c.g;
      colors[ci + 2] = c.b;
    }
  }

  geo.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  geo.computeVertexNormals();

  const terrainMat = new THREE.MeshLambertMaterial({
    vertexColors: true,
  });
  const terrainMesh = new THREE.Mesh(geo, terrainMat);
  terrainMesh.receiveShadow = false;
  group.add(terrainMesh);

  // Per-cell exact river water surface mesh (zero bleed onto land/bridges!)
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

  // Instanced 3D bridge guardrails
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
