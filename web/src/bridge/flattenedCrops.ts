import { TerrainKind } from './abi';

/** Makes `tiles` the only flattened crops. All others stand again. */
export function showFlattenedCrops(terrainTypes: Uint8Array, tiles: Iterable<number>): void {
  let i = terrainTypes.indexOf(TerrainKind.FlattenedCrops);
  while (i >= 0) {
    terrainTypes[i] = TerrainKind.Crops;
    i = terrainTypes.indexOf(TerrainKind.FlattenedCrops, i + 1);
  }
  for (const tile of tiles) terrainTypes[tile] = TerrainKind.FlattenedCrops;
}
