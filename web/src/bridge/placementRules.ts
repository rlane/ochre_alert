/** Inclusive tile range covered by a building. */
export interface TileBounds {
  minX: number;
  maxX: number;
  minZ: number;
  maxZ: number;
}

/**
 * Tiles covered by a `fpX` x `fpZ` building centered at `(cx, cz)`.
 * Must match `footprint_tile_bounds` in `crates/rts-sim/src/terrain.rs`.
 */
export function footprintTileBounds(cx: number, cz: number, fpX: number, fpZ: number): TileBounds {
  const hx = fpX * 0.5;
  const hz = fpZ * 0.5;
  return {
    minX: Math.floor(cx - hx + 0.01),
    maxX: Math.floor(cx + hx - 0.01),
    minZ: Math.floor(cz - hz + 0.01),
    maxZ: Math.floor(cz + hz - 0.01),
  };
}
