import { MeshBuilder } from './meshBuilder';

/** One mesh for each material. Only asphalt, dirt, plazas and masonry have a texture. */
export interface RoadBuilders {
  readonly asphalt: MeshBuilder;
  readonly dirt: MeshBuilder;
  readonly plazas: MeshBuilder;
  readonly curbs: MeshBuilder;
  readonly masonry: MeshBuilder;
  readonly markings: MeshBuilder;
  readonly rails: MeshBuilder;
}

export const createRoadBuilders = (): RoadBuilders => ({
  asphalt: new MeshBuilder(),
  dirt: new MeshBuilder(true),
  plazas: new MeshBuilder(),
  curbs: new MeshBuilder(),
  masonry: new MeshBuilder(),
  markings: new MeshBuilder(),
  rails: new MeshBuilder(),
});
