import type * as THREE from 'three';

export interface Roof {
  /** Of the highest part that isn't just a mast or a railing. */
  height: number;
  /** A high place near the middle, for a flag or a fire. */
  x: number;
  y: number;
  z: number;
}

const STEP = 0.2;
/** A place counts as high as the lowest of its neighbours. */
const NEIGHBOURS = [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]] as const;
/** How much higher a place has to be for each tile that it is farther from the middle. */
const PULL_TO_MIDDLE = 0.35;

/** Finds the roof of a building that covers `sizeX` by `sizeZ` tiles around the origin. */
export function findRoof(geometry: THREE.BufferGeometry, sizeX: number, sizeZ: number): Roof {
  const [halfX, halfZ] = [Math.round(sizeX / 2 / STEP), Math.round(sizeZ / 2 / STEP)];
  const width = halfX * 2 + 1;
  const heights = new Float32Array(width * (halfZ * 2 + 1));
  const position = geometry.attributes.position;
  for (let i = 0; i < position.count; i += 3) {
    const [ax, ay, az] = [position.getX(i), position.getY(i), position.getZ(i)];
    const [bx, by, bz] = [position.getX(i + 1), position.getY(i + 1), position.getZ(i + 1)];
    const [cx, cy, cz] = [position.getX(i + 2), position.getY(i + 2), position.getZ(i + 2)];
    const area = (bx - ax) * (cz - az) - (cx - ax) * (bz - az);
    if (Math.abs(area) < 1e-6) continue;
    const from = (a: number, b: number, c: number, half: number) =>
      Math.max(-half, Math.ceil(Math.min(a, b, c) / STEP));
    const to = (a: number, b: number, c: number, half: number) =>
      Math.min(half, Math.floor(Math.max(a, b, c) / STEP));
    for (let iz = from(az, bz, cz, halfZ); iz <= to(az, bz, cz, halfZ); iz++) {
      for (let ix = from(ax, bx, cx, halfX); ix <= to(ax, bx, cx, halfX); ix++) {
        const [x, z] = [ix * STEP - ax, iz * STEP - az];
        const u = (x * (cz - az) - (cx - ax) * z) / area;
        const v = ((bx - ax) * z - x * (bz - az)) / area;
        if (u < 0 || v < 0 || u + v > 1) continue;
        const cell = (iz + halfZ) * width + ix + halfX;
        heights[cell] = Math.max(heights[cell], ay + u * (by - ay) + v * (cy - ay));
      }
    }
  }

  const roof: Roof = { height: 0, x: 0, y: 0, z: 0 };
  let best = -Infinity;
  for (let iz = 1 - halfZ; iz < halfZ; iz++) {
    for (let ix = 1 - halfX; ix < halfX; ix++) {
      const around = NEIGHBOURS.map(([dx, dz]) => heights[(iz + dz + halfZ) * width + ix + dx + halfX]);
      const y = Math.min(...around);
      roof.height = Math.max(roof.height, y);
      const [x, z] = [ix * STEP, iz * STEP];
      const value = y - Math.hypot(x, z) * PULL_TO_MIDDLE;
      if (value > best) {
        best = value;
        Object.assign(roof, { x, y, z });
      }
    }
  }
  return roof;
}
