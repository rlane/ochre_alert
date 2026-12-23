import * as THREE from 'three';

/**
 * Lays patches of snow on a paving's material, more towards its sides. The meshes that use it must
 * not be moved, so that the patches go on from one to the next.
 *
 * `edge`: GLSL expression, 0 where the paving is clear and 1 where most snow lies.
 */
export function coverWithSnow(material: THREE.Material, color: number, edge: string): void {
  material.onBeforeCompile = (shader) => {
    // Darker and bluer than fresh snow on roofs and trees, like the ground
    const snowColor = new THREE.Color(color).multiply(new THREE.Color(0.58, 0.67, 0.8));
    shader.uniforms.uSnowColor = { value: snowColor };
    shader.vertexShader = shader.vertexShader
      .replace('#include <common>', '#include <common>\nvarying vec2 vSnowXZ;')
      .replace('#include <begin_vertex>', '#include <begin_vertex>\nvSnowXZ = position.xz;');
    shader.fragmentShader = shader.fragmentShader
      .replace(
        '#include <common>',
        `#include <common>
uniform vec3 uSnowColor;
varying vec2 vSnowXZ;
float snowHash(vec2 p) {
  p = fract(p * vec2(0.1031, 0.1030));
  p += dot(p, p.yx + 33.33);
  return fract((p.x + p.y) * p.x);
}
float snowNoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(snowHash(i), snowHash(i + vec2(1.0, 0.0)), f.x),
    mix(snowHash(i + vec2(0.0, 1.0)), snowHash(i + vec2(1.0, 1.0)), f.x),
    f.y
  );
}`
      )
      .replace(
        '#include <color_fragment>',
        `float snowEdge = ${edge};
#include <color_fragment>
float snowDepth = 0.5 * snowNoise(vSnowXZ * 0.42) + 0.3 * snowNoise(vSnowXZ * 1.1 + 7.3)
  + 0.2 * snowNoise(vSnowXZ * 2.9 + 3.1) + 0.36 * snowEdge * snowEdge;
float snow = smoothstep(0.60, 0.74, snowDepth) * 0.92;
diffuseColor.rgb = mix(diffuseColor.rgb, uSnowColor, snow);`
      )
      .replace(
        '#include <normal_fragment_maps>',
        `#include <normal_fragment_maps>
normal = normalize(mix(normal, nonPerturbedNormal, snow * 0.8));`
      );
  };
  material.customProgramCacheKey = () => `ochre-road-snow-${edge}`;
}
