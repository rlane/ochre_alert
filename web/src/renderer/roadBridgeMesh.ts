import * as THREE from 'three';
import type { BiomePalette } from './biomes';
import type { ProceduralTextureSuite } from './proceduralTextures';
import {
  addBridge,
  addBridgeAbutments,
  addBridgeDeckSpan,
  addRuinedBridgeStubs,
} from './roads/bridgeMesh';
import { addJunction } from './roads/junctionMesh';
import type { BridgeShape } from './roads/bridgeShape';
import type { RoadLayout } from './roads/layout';
import type { MeshBuilder } from './roads/meshBuilder';
import { addPlaza } from './roads/plazaMesh';
import { createRoadBuilders } from './roads/roadBuilders';
import { addRoad, addPavedEnd, addTrackEnd } from './roads/roadMesh';
import { addFountain, addRoundSquare } from './roads/roundSquareMesh';
import { coverWithSnow } from './roads/snowCover';

export interface RoadBridgeVisuals {
  group: THREE.Group;
  setBridgeDestroyed: (bridgeIndex: number, destroyed: boolean) => boolean;
  bridgeDecalClearer: (
    bridgeIndex: number
  ) => ((x: number, z: number, radius: number) => boolean) | null;
  dispose: () => void;
}

interface DynamicBridgeVisual {
  shape: BridgeShape;
  intactGroup: THREE.Group;
  ruinedGroup: THREE.Group;
}

/** Builds the roads, plazas and bridges, with one mesh for each material. */
export function buildRoadBridgeVisuals(
  layout: RoadLayout,
  textures: ProceduralTextureSuite,
  { paving, snowCover }: BiomePalette
): RoadBridgeVisuals {
  const bounds = { maxX: layout.ground.width, maxZ: layout.ground.height };
  const builders = createRoadBuilders(paving, bounds);
  for (const plaza of layout.plazas) addPlaza(layout, plaza, builders);
  for (const junction of layout.junctions) addJunction(layout, junction, builders);
  for (const square of layout.roundSquares) addRoundSquare(layout, square, builders);
  for (const fountain of layout.fountains) addFountain(layout.ground, fountain, builders.curbs);
  for (const road of layout.network.roads) addRoad(layout, road, builders);
  for (const end of layout.pavedEnds) addPavedEnd(layout, end, builders);
  for (const end of layout.trackEnds) addTrackEnd(layout.ground, end, builders.dirt);

  const dynamicShapes: BridgeShape[] = [];
  for (const bridge of layout.bridges) {
    if (bridge.destructible) {
      addBridgeAbutments(bridge, builders, layout.isVillage);
      dynamicShapes.push(bridge);
    } else {
      addBridge(bridge, builders, layout.isVillage);
    }
  }

  const group = new THREE.Group();
  const owned: { dispose(): void }[] = [];

  const populateGroup = (target: THREE.Group, targetBuilders: ReturnType<typeof createRoadBuilders>) => {
    const addMesh = (
      builder: MeshBuilder,
      material: THREE.Material,
      options: { renderOrder: number; castShadow: boolean },
      /** GLSL: 0 in the middle and 1 at the sides, where more snow lies. Without it, there is no snow. */
      snowEdge?: string
    ) => {
      owned.push(material);
      if (snowEdge !== undefined && snowCover !== null) coverWithSnow(material, snowCover, snowEdge);
      const geometry = builder.build();
      if (!geometry) return;
      owned.push(geometry);
      const mesh = new THREE.Mesh(geometry, material);
      mesh.receiveShadow = true;
      target.add(Object.assign(mesh, options));
    };

    // These lie flat on each other. The offsets decide which one is visible: a lower one is closer.
    addMesh(
      targetBuilders.plazas,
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
      targetBuilders.dirt,
      withDirtAntiTiling(
        new THREE.MeshLambertMaterial({
          map: textures.dirtAlbedo,
          normalMap: textures.dirtNormal,
          normalScale: new THREE.Vector2(0.55, 0.55),
          vertexColors: true,
          transparent: true,
          depthWrite: false,
          ...offsetBy(-3),
        })
      ),
      { renderOrder: 4, castShadow: false },
      // The wheels keep two lanes clear of snow
      'abs(abs(vMapUv.x - 0.5) * 2.0 - 0.32) * 1.4'
    );
    addMesh(
      targetBuilders.asphalt,
      withWheelTracks(
        new THREE.MeshLambertMaterial({
          map: textures.asphaltAlbedo,
          normalMap: textures.asphaltNormal,
          normalScale: new THREE.Vector2(0.55, 0.55),
          vertexColors: true,
          ...offsetBy(-2),
        })
      ),
      { renderOrder: 3, castShadow: false }
    );
    const pavings = [
      {
        builder: targetBuilders.bricks,
        map: textures.brickAlbedo,
        normalMap: textures.brickNormal,
        snowEdge: '1.0 - vColor.a',
      },
      {
        builder: targetBuilders.cobbles,
        map: textures.plazaAlbedo,
        normalMap: textures.plazaNormal,
        snowEdge: '0.15',
      },
    ];
    for (const { builder, map, normalMap, snowEdge } of pavings) {
      addMesh(
        builder,
        new THREE.MeshLambertMaterial({
          map,
          normalMap,
          normalScale: new THREE.Vector2(0.55, 0.55),
          vertexColors: true,
          ...offsetBy(-2),
        }),
        { renderOrder: 3, castShadow: false },
        snowEdge
      );
    }
    addMesh(targetBuilders.curbs, new THREE.MeshLambertMaterial({ vertexColors: true }), {
      renderOrder: 4,
      castShadow: true,
    });
    addMesh(
      targetBuilders.masonry,
      new THREE.MeshLambertMaterial({
        map: textures.masonryAlbedo,
        normalMap: textures.masonryNormal,
        normalScale: new THREE.Vector2(0.85, 0.85),
        vertexColors: true,
      }),
      { renderOrder: 4, castShadow: true }
    );
    addMesh(
      targetBuilders.markings,
      new THREE.MeshLambertMaterial({ vertexColors: true, ...offsetBy(-4) }),
      { renderOrder: 5, castShadow: false }
    );
    addMesh(
      targetBuilders.rails,
      new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.45, metalness: 0.45 }),
      { renderOrder: 6, castShadow: true }
    );
  };

  populateGroup(group, builders);

  const dynamicBridges = new Map<number, DynamicBridgeVisual>();
  for (const shape of dynamicShapes) {
    const intactBuilders = createRoadBuilders(paving);
    addBridgeDeckSpan(shape, intactBuilders, layout.isVillage);
    const intactGroup = new THREE.Group();
    populateGroup(intactGroup, intactBuilders);
    intactGroup.visible = !shape.destroyed;
    group.add(intactGroup);

    const ruinedBuilders = createRoadBuilders(paving);
    addRuinedBridgeStubs(shape, ruinedBuilders);
    const ruinedGroup = new THREE.Group();
    populateGroup(ruinedGroup, ruinedBuilders);
    ruinedGroup.visible = shape.destroyed;
    group.add(ruinedGroup);

    dynamicBridges.set(shape.bridgeIndex, { shape, intactGroup, ruinedGroup });
  }

  return {
    group,
    setBridgeDestroyed: (bridgeIndex: number, destroyed: boolean): boolean => {
      const entry = dynamicBridges.get(bridgeIndex);
      if (!entry || entry.shape.destroyed === destroyed) return false;
      entry.shape.destroyed = destroyed;
      entry.intactGroup.visible = !destroyed;
      entry.ruinedGroup.visible = destroyed;
      return true;
    },
    bridgeDecalClearer: (bridgeIndex: number) => {
      const entry = dynamicBridges.get(bridgeIndex);
      if (!entry) return null;
      const { shape } = entry;
      return (x: number, z: number, radius: number) => {
        const p = { x, z };
        if (shape.isInRectangle(p, { margin: 0.8, widthShare: 0.72, withRamps: false })) {
          return true;
        }
        return (
          shape.isInRectangle(p, { margin: 2.5 + radius, widthShare: 0.85, withRamps: true }) &&
          (layout.ground.isWaterCell(p) ||
            layout.ground.distanceToRiver(p) < Math.max(0.25, radius * 0.65))
        );
      };
    },
    dispose: () => {
      for (const each of owned) each.dispose();
    },
  };
}

/**
 * Darkens two tracks along the road where the vertices' alpha is 1. Where it is 0, on junctions, the
 * same wear is spread evenly, so that they are as dark as the roads are on average.
 */
function withWheelTracks(material: THREE.Material): THREE.Material {
  material.onBeforeCompile = (shader) => {
    shader.fragmentShader = shader.fragmentShader.replace(
      '#include <color_fragment>',
      `#include <color_fragment>
{
  vec2 fromTracks = (vMapUv.x - vec2(0.27, 0.73)) * 9.5;
  vec2 tracks = exp(-fromTracks * fromTracks);
  // The average of both tracks over the width of the road: 2 * sqrt(pi) / 9.5
  float wear = mix(0.373, tracks.x + tracks.y, vColor.a);
  diffuseColor.rgb *= 1.0 - 0.14 * wear;
}`
    );
  };
  material.customProgramCacheKey = () => 'ochre-asphalt-wheel-tracks';
  return material;
}

function withDirtAntiTiling(material: THREE.Material): THREE.Material {
  material.onBeforeCompile = (shader) => {
    shader.vertexShader = shader.vertexShader
      .replace(
        '#include <common>',
        '#include <common>\nvarying vec2 vDirtWorldXZ;\nvarying float vDirtZoomFade;'
      )
      .replace(
        '#include <begin_vertex>',
        `#include <begin_vertex>
vDirtWorldXZ = transformed.xz;
float dZoom = 1.0 / projectionMatrix[1][1];
vDirtZoomFade = 0.78 * smoothstep(20.0, 65.0, dZoom);`
      );
    shader.fragmentShader = shader.fragmentShader
      .replace(
        '#include <common>',
        `#include <common>
varying vec2 vDirtWorldXZ;
varying float vDirtZoomFade;
float dirtHash(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}
float dirtNoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(dirtHash(i), dirtHash(i + vec2(1.0, 0.0)), f.x),
    mix(dirtHash(i + vec2(0.0, 1.0)), dirtHash(i + vec2(1.0, 1.0)), f.x),
    f.y
  );
}`
      )
      .replace(
        '#include <map_fragment>',
        `#ifdef USE_MAP
  vec2 uvMacro = vec2(
    vDirtWorldXZ.x * 0.80 - vDirtWorldXZ.y * 0.60,
    vDirtWorldXZ.x * 0.60 + vDirtWorldXZ.y * 0.80
  ) * 0.041;
  vec3 dirtNear = texture2D(map, vMapUv).rgb;
  vec3 dirtMacro = texture2D(map, uvMacro).rgb;
  vec3 dirtMean = textureLod(map, vMapUv, 9.0).rgb;
  vec3 dirtCol = mix(dirtNear, dirtMacro, 0.42);
  dirtCol = mix(dirtCol, dirtMean, vDirtZoomFade);
  float dirtTone = dirtNoise(vDirtWorldXZ * 0.065) * 0.62 + dirtNoise(vDirtWorldXZ * 0.19 + vec2(7.3, 4.1)) * 0.38;
  dirtCol *= 0.89 + dirtTone * 0.22;
  diffuseColor.rgb *= dirtCol;
#endif`
      );
  };
  material.customProgramCacheKey = () => 'ochre-dirt-anti-tiling-v1';
  return material;
}

const offsetBy = (amount: number) => ({
  polygonOffset: true,
  polygonOffsetFactor: amount,
  polygonOffsetUnits: amount,
});
