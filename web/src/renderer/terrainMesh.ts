import * as THREE from 'three';
import { FowState, TerrainKind } from '../bridge/abi';

export interface TerrainVisuals {
  group: THREE.Group;
  treeMesh: THREE.InstancedMesh;
  syncTreeFow: (fowGrid: Uint8Array, omniscient: boolean, fowEnabled: boolean) => void;
}

/**
 * Builds the 256x256 Red Alert 2-inspired low-poly terrain mesh, glossy river water
 * plane, bridge curbs, and FoW-aware instanced stealth-forest pine trees directly
 * from the ABI terrain typed arrays (`terrain_heights`, `terrain_types`).
 */
export function buildTerrainVisuals(
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  types: Uint8Array,
  treeGeo: THREE.BufferGeometry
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

  // Store [x, y, z, rotY, scale, cellIdx] per forest pine tree for fast FoW culling/tinting
  const treeList: number[] = [];

  for (let z = 0; z < mapHeight; z++) {
    for (let x = 0; x < mapWidth; x++) {
      const idx = z * mapWidth + x;
      const h = heights[idx];
      const kind = types[idx] as TerrainKind;

      pos.setY(idx, h);

      const checker = ((x >> 1) + (z >> 1)) & 1 ? 0.025 : -0.015;
      const elevShade = Math.max(-0.08, Math.min(0.14, (h - 1.5) * 0.032));

      switch (kind) {
        case TerrainKind.Road: {
          const isStripe =
            (x === 128 || x === 58 || x === 198 || z === 44 || z === 212) && (x + z) % 4 < 2;
          c.setHex(isStripe ? 0xc8b46e : 0x545d68);
          break;
        }
        case TerrainKind.Bridge: {
          const isEdge =
            Math.abs(x - 58) > 3.2 &&
            Math.abs(x - 128) > 3.2 &&
            Math.abs(x - 198) > 3.2;
          c.setHex(isEdge ? 0xb59b62 : 0x76818e);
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
        case TerrainKind.Water:
          c.setHex(0x285670);
          break;
        case TerrainKind.Open:
        default:
          c.setHex(0x5d9444);
          c.offsetHSL(0, 0.03, checker + elevShade);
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

  // Vibrant Red Alert 2 river water surface plane inset to exact terrain bounds
  const waterGeo = new THREE.PlaneGeometry(segX, segZ);
  waterGeo.rotateX(-Math.PI * 0.5);
  waterGeo.translate(segX * 0.5, 0.25, segZ * 0.5);
  const waterMat = new THREE.MeshPhongMaterial({
    color: 0x1e7eb8,
    emissive: 0x0a2942,
    specular: 0x7cc8f8,
    shininess: 48,
    transparent: true,
    opacity: 0.84,
  });
  const waterMesh = new THREE.Mesh(waterGeo, waterMat);
  group.add(waterMesh);

  // Crisp map frame border
  const borderGeo = new THREE.EdgesGeometry(new THREE.BoxGeometry(mapWidth, 0.4, mapHeight));
  borderGeo.translate(mapWidth * 0.5, 0.2, mapHeight * 0.5);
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
  // Cool dark blue-green shroud tint matching dimmed slate-blue shroud ground
  const shroudColor = new THREE.Color(0x6c8ca3);

  // Pre-build matrices once for fast indexed reuse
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
      // Sample every tree cell's FoW state to detect any visibility change with zero allocs
      for (let i = 0; i < treeCount; i++) {
        sig = ((sig * 31) + fowGrid[treeData[i * 6 + 5]]) | 0;
      }
    }
    if (sig === lastTreeFowSig) return;
    lastTreeFowSig = sig;

    let out = 0;
    for (let i = 0; i < treeCount; i++) {
      const state = showAll ? FowState.Visible : (fowGrid[treeData[i * 6 + 5]] as FowState);
      if (state === FowState.Unexplored) continue; // Hide completely in unexplored black FoW!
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
