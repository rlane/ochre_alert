import * as THREE from 'three';
import { TerrainKind } from '../bridge/abi';

export interface TerrainVisuals {
  group: THREE.Group;
  treeMesh: THREE.InstancedMesh;
}

/**
 * Builds the 256x256 Red Alert 2-inspired low-poly terrain mesh, glossy river water
 * plane, bridge curbs, and instanced stealth-forest pine trees directly from the
 * ABI terrain typed arrays (`terrain_heights`, `terrain_types`).
 */
export function buildTerrainVisuals(
  mapWidth: number,
  mapHeight: number,
  heights: Float32Array,
  types: Uint8Array,
  treeGeo: THREE.BufferGeometry
): TerrainVisuals {
  const group = new THREE.Group();

  // Sample at 1-tile resolution (256x256 -> 255x255 quads = 130k triangles, ultra-fast static VBO)
  const segX = mapWidth - 1;
  const segZ = mapHeight - 1;
  const geo = new THREE.PlaneGeometry(segX, segZ, segX, segZ);
  geo.rotateX(-Math.PI * 0.5);
  // Shift plane so vertices span [0..mapWidth-1] x [0..mapHeight-1]
  geo.translate(segX * 0.5, 0, segZ * 0.5);

  const pos = geo.attributes.position as THREE.BufferAttribute;
  const vertCount = pos.count;
  const colors = new Float32Array(vertCount * 3);
  const c = new THREE.Color();

  const treeCoords: number[] = [];

  for (let z = 0; z < mapHeight; z++) {
    for (let x = 0; x < mapWidth; x++) {
      const idx = z * mapWidth + x;
      const h = heights[idx];
      const kind = types[idx] as TerrainKind;

      pos.setY(idx, h);

      // Subtle tile variation for crisp RA2 tactical readability
      const checker = ((x >> 1) + (z >> 1)) & 1 ? 0.025 : -0.015;
      const elevShade = Math.max(-0.08, Math.min(0.14, (h - 1.5) * 0.032));

      switch (kind) {
        case TerrainKind.Road: {
          // Crisp dark asphalt with center lane hint
          const isStripe = (x === 128 || x === 58 || x === 198 || z === 44 || z === 212) && ((x + z) % 4 < 2);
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
          // Place low-poly conifer trees on a jittered lattice inside forests
          if (x % 3 === 1 && z % 3 === 1) {
            treeCoords.push(x + (((x * 37 + z * 17) % 10) - 5) * 0.14, h, z + (((x * 13 + z * 29) % 10) - 5) * 0.14);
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

  // Vibrant Red Alert 2 river water surface plane at y = 0.25
  const waterGeo = new THREE.PlaneGeometry(mapWidth, mapHeight);
  waterGeo.rotateX(-Math.PI * 0.5);
  waterGeo.translate(mapWidth * 0.5, 0.25, mapHeight * 0.5);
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

  // Subtle dark map frame border for clean full-map strategic zoom edges
  const borderGeo = new THREE.EdgesGeometry(new THREE.BoxGeometry(mapWidth, 0.4, mapHeight));
  borderGeo.translate(mapWidth * 0.5, 0.2, mapHeight * 0.5);
  const borderLines = new THREE.LineSegments(
    borderGeo,
    new THREE.LineBasicMaterial({ color: 0x3b4d63 })
  );
  group.add(borderLines);

  // Instanced low-poly pine trees for stealth forests
  const treeCount = Math.floor(treeCoords.length / 3);
  const treeMat = new THREE.MeshLambertMaterial({ vertexColors: true });
  const treeMesh = new THREE.InstancedMesh(treeGeo, treeMat, Math.max(1, treeCount));
  treeMesh.count = treeCount;
  const dummy = new THREE.Object3D();
  for (let i = 0; i < treeCount; i++) {
    const tx = treeCoords[i * 3];
    const ty = treeCoords[i * 3 + 1];
    const tz = treeCoords[i * 3 + 2];
    const scale = 0.85 + ((i * 19) % 10) * 0.055;
    dummy.position.set(tx, ty, tz);
    dummy.rotation.set(0, ((i * 73) % 360) * (Math.PI / 180), 0);
    dummy.scale.set(scale, scale, scale);
    dummy.updateMatrix();
    treeMesh.setMatrixAt(i, dummy.matrix);
  }
  treeMesh.instanceMatrix.needsUpdate = true;
  group.add(treeMesh);

  return { group, treeMesh };
}
