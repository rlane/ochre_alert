import * as THREE from 'three';
import type { Paving } from './biomes';
import type { ProceduralTextureSuite } from './proceduralTextures';
import { addBridge } from './roads/bridgeMesh';
import { addJunction } from './roads/junctionMesh';
import type { RoadLayout } from './roads/layout';
import type { MeshBuilder } from './roads/meshBuilder';
import { addPlaza } from './roads/plazaMesh';
import { createRoadBuilders } from './roads/roadBuilders';
import { addRoad, addTrackEnd } from './roads/roadMesh';
import { addFountain, addRoundSquare } from './roads/roundSquareMesh';
import { addSeawalls } from './roads/seawallMesh';

export interface RoadBridgeVisuals {
  group: THREE.Group;
  dispose: () => void;
}

/** Builds the roads, plazas, river walls and bridges, with one mesh for each material. */
export function buildRoadBridgeVisuals(
  layout: RoadLayout,
  textures: ProceduralTextureSuite,
  paving: Paving
): RoadBridgeVisuals {
  const builders = createRoadBuilders(paving);
  for (const plaza of layout.plazas) addPlaza(layout, plaza, builders);
  for (const junction of layout.junctions) addJunction(layout, junction, builders);
  for (const square of layout.roundSquares) addRoundSquare(layout, square, builders);
  for (const fountain of layout.fountains) addFountain(layout.ground, fountain, builders.curbs);
  for (const road of layout.network.roads) addRoad(layout, road, builders);
  for (const end of layout.trackEnds) addTrackEnd(layout.ground, end, builders.dirt);
  for (const river of layout.rivers) addSeawalls(layout, river, builders);
  for (const bridge of layout.bridges) addBridge(bridge, builders, layout.isVillage);

  const group = new THREE.Group();
  const owned: { dispose(): void }[] = [];
  const addMesh = (
    builder: MeshBuilder,
    material: THREE.Material,
    options: { renderOrder: number; castShadow: boolean }
  ) => {
    owned.push(material);
    const geometry = builder.build();
    if (!geometry) return;
    owned.push(geometry);
    const mesh = new THREE.Mesh(geometry, material);
    mesh.receiveShadow = true;
    group.add(Object.assign(mesh, options));
  };

  // These lie flat on each other. The offsets decide which one is visible: a lower one is closer.
  addMesh(
    builders.plazas,
    new THREE.MeshLambertMaterial({
      color: new THREE.Color(...paving.square),
      map: textures.plazaAlbedo,
      normalMap: textures.plazaNormal,
      normalScale: new THREE.Vector2(0.55, 0.55),
      ...offsetBy(-1),
    }),
    { renderOrder: 1, castShadow: false }
  );
  // Drawn after the asphalt, to fade out on it.
  addMesh(
    builders.dirt,
    new THREE.MeshLambertMaterial({
      map: textures.dirtAlbedo,
      normalMap: textures.dirtNormal,
      normalScale: new THREE.Vector2(0.65, 0.65),
      vertexColors: true,
      transparent: true,
      depthWrite: false,
      ...offsetBy(-3),
    }),
    { renderOrder: 4, castShadow: false }
  );
  addMesh(
    builders.asphalt,
    new THREE.MeshLambertMaterial({
      map: textures.asphaltAlbedo,
      normalMap: textures.asphaltNormal,
      normalScale: new THREE.Vector2(0.55, 0.55),
      vertexColors: true,
      ...offsetBy(-2),
    }),
    { renderOrder: 3, castShadow: false }
  );
  const pavings = [
    { builder: builders.bricks, map: textures.brickAlbedo, normalMap: textures.brickNormal },
    { builder: builders.cobbles, map: textures.plazaAlbedo, normalMap: textures.plazaNormal },
  ];
  for (const { builder, map, normalMap } of pavings) {
    addMesh(
      builder,
      new THREE.MeshLambertMaterial({
        map,
        normalMap,
        normalScale: new THREE.Vector2(0.55, 0.55),
        vertexColors: true,
        ...offsetBy(-2),
      }),
      { renderOrder: 3, castShadow: false }
    );
  }
  addMesh(builders.curbs, new THREE.MeshLambertMaterial({ vertexColors: true }), {
    renderOrder: 4,
    castShadow: true,
  });
  addMesh(
    builders.masonry,
    new THREE.MeshLambertMaterial({
      map: textures.seawallAlbedo,
      normalMap: textures.seawallNormal,
      normalScale: new THREE.Vector2(0.85, 0.85),
      vertexColors: true,
    }),
    { renderOrder: 4, castShadow: true }
  );
  addMesh(
    builders.markings,
    new THREE.MeshLambertMaterial({ vertexColors: true, ...offsetBy(-4) }),
    { renderOrder: 5, castShadow: false }
  );
  addMesh(
    builders.rails,
    new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.45, metalness: 0.45 }),
    { renderOrder: 6, castShadow: true }
  );

  return {
    group,
    dispose: () => {
      for (const each of owned) each.dispose();
    },
  };
}

const offsetBy = (amount: number) => ({
  polygonOffset: true,
  polygonOffsetFactor: amount,
  polygonOffsetUnits: amount,
});
