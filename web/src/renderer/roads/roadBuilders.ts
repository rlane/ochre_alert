import { MeshBuilder } from './meshBuilder';

/** One mesh for each material. Curbs, markings and rails have no texture. */
export interface RoadBuilders {
  readonly asphalt: MeshBuilder;
  /** Village streets and squares. */
  readonly bricks: MeshBuilder;
  /** Village bridges. */
  readonly cobbles: MeshBuilder;
  readonly dirt: MeshBuilder;
  readonly plazas: MeshBuilder;
  readonly curbs: MeshBuilder;
  readonly masonry: MeshBuilder;
  readonly markings: MeshBuilder;
  readonly rails: MeshBuilder;
}

export const createRoadBuilders = (): RoadBuilders => ({
  asphalt: new MeshBuilder(),
  bricks: new MeshBuilder(),
  cobbles: new MeshBuilder(),
  dirt: new MeshBuilder(true),
  plazas: new MeshBuilder(),
  curbs: new MeshBuilder(),
  masonry: new MeshBuilder(),
  markings: new MeshBuilder(),
  rails: new MeshBuilder(),
});
