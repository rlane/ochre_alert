import * as THREE from 'three';
import { createWalkMaterials, type PersonDesign } from '../people';

/** The materials of units and buildings. */
export class WorldMaterials {
  /** Painted in the colour of the instance where the model's `aTeamMask` says so. */
  public readonly team = createTeamMaterial();
  /** For instances without colours. */
  public readonly neutral = new THREE.MeshPhongMaterial({
    vertexColors: true,
    shininess: 22,
    specular: new THREE.Color(0x3b4450),
  });
  /**
   * For civilian buildings, whose instances have colours. Not shared with `neutral`, because
   * Three.js would then switch between two shaders for each draw call.
   */
  public readonly civilian = new THREE.MeshPhongMaterial({
    vertexColors: true,
    shininess: 18,
    specular: new THREE.Color(0x3b4450),
  });

  private readonly people: THREE.Material[] = [];

  /** For the people of one design: like `team`, but they walk. `depth` is for their shadows. */
  public createWalking({ rig, gait }: PersonDesign): { surface: THREE.Material; depth: THREE.Material } {
    const materials = createWalkMaterials(this.team, rig, gait);
    this.people.push(materials.surface);
    return materials;
  }

  public setOpacity(opacity: number): void {
    for (const material of [this.team, this.neutral, this.civilian, ...this.people]) {
      material.opacity = opacity;
      material.transparent = opacity < 0.995;
    }
  }
}

function createTeamMaterial(): THREE.MeshPhongMaterial {
  const material = new THREE.MeshPhongMaterial({
    vertexColors: true,
    shininess: 46,
    specular: new THREE.Color(0x7c828a),
  });
  material.onBeforeCompile = (shader) => {
    shader.vertexShader = shader.vertexShader
      .replace(
        '#include <common>',
        `#include <common>
attribute float aTeamMask;`
      )
      .replace(
        '#include <color_vertex>',
        `#if defined( USE_COLOR_ALPHA )
  vColor = vec4( 1.0 );
#elif defined( USE_COLOR ) || defined( USE_INSTANCING_COLOR )
  vColor = vec3( 1.0 );
#endif
#ifdef USE_COLOR
  vColor *= color;
#endif
#ifdef USE_INSTANCING_COLOR
  vColor.xyz *= mix( vec3( 1.0 ), instanceColor.xyz, aTeamMask );
#endif`
      );
  };
  material.customProgramCacheKey = () => 'ochre-ra2-team-mask-v1';
  return material;
}
