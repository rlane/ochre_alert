import type { RoadKind } from '../../bridge/mapFeatures';
import type { Paving } from '../biomes';
import { MeshBuilder, type MeshBounds, type Rgb } from './meshBuilder';

/** One mesh for each material. Curbs, markings and rails have no texture. */
export interface RoadBuilders {
  /** Alpha: 1 where wheel tracks run along the road, 0 on junctions, which are worn evenly. */
  readonly asphalt: MeshBuilder;
  /** Village streets and squares. Their alpha is 0 at the sides and 1 in the middle, for `coverWithSnow`. */
  readonly bricks: MeshBuilder;
  /** Village bridges. */
  readonly cobbles: MeshBuilder;
  readonly dirt: MeshBuilder;
  readonly plazas: MeshBuilder;
  readonly curbs: MeshBuilder;
  readonly masonry: MeshBuilder;
  readonly markings: MeshBuilder;
  readonly rails: MeshBuilder;
  /** The colors of this biome. */
  readonly paving: Paving;
}

const NO_TINT: Rgb = [1, 1, 1];

export function surfaceTint(kind: RoadKind, paving: Paving): Rgb {
  if (kind === 'BrickStreet') return NO_TINT;
  return kind === 'Highway' ? paving.avenue : paving.street;
}

export const createRoadBuilders = (paving: Paving, bounds?: MeshBounds): RoadBuilders => ({
  asphalt: new MeshBuilder(true, bounds),
  bricks: new MeshBuilder(true, bounds),
  cobbles: new MeshBuilder(false, bounds),
  dirt: new MeshBuilder(true, bounds),
  plazas: new MeshBuilder(false, bounds),
  curbs: new MeshBuilder(false, bounds),
  masonry: new MeshBuilder(false, bounds),
  markings: new MeshBuilder(false, bounds),
  rails: new MeshBuilder(false, bounds),
  paving,
});
