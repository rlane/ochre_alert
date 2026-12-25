/**
 * Walking for instanced people, in the vertex shader: each pool stays one draw call, and all that
 * changes per frame is `aGait` of each instance.
 */

import * as THREE from 'three';
import { UNIT_SIZE_SCALE } from '../../bridge/abi';
import type { Rig } from './figure';

/** How a person walks. Angles are in radians, distances in tiles. */
export interface Gait {
  /** Distance covered by two steps. */
  cycle: number;
  /** How far the thighs swing to the front and back. */
  swing: number;
  /** How much the knee bends while the foot is in the air. */
  knee: number;
  /** Height of the jump between steps. */
  hop: number;
  /** How far the weight shifts from side to side. */
  sway: number;
  /** Forward tilt of the upper body. */
  lean: number;
  /** Turn of the shoulders against the hips. */
  twist: number;
  /** How far free arms swing. */
  arms: number;
}

/**
 * Per instance: the phase of the step in radians (`distance / cycle * 2 * PI`), how much of the
 * walk to show, from 0 (stands) to 1, and how far the chest is lifted by breathing, in tiles.
 */
export const GAIT_ATTRIBUTE = 'aGait';

const POSE = /* glsl */ `
attribute vec3 aJoint;
attribute vec3 aGait;
uniform vec4 uLeg; // z of the hip, then heights of hip, knee and ankle
uniform vec4 uStep; // swing, knee, hop, sway
uniform vec3 uBody; // lean, twist, arms

vec2 turned(vec2 v, float angle) {
  float c = cos(angle), s = sin(angle);
  return vec2(c * v.x - s * v.y, s * v.x + c * v.y);
}
// Angles of the thigh and of the shin; positive is forward.
vec2 legAngles(float phase) {
  float swinging = max(0.0, cos(phase));
  float thigh = uStep.x * (sin(phase) + 0.25 * swinging);
  return aGait.y * vec2(thigh, thigh - uStep.y * swinging - 0.12);
}
float legLength(vec2 angles) {
  return (uLeg.y - uLeg.z) * cos(angles.x) + (uLeg.z - uLeg.w) * cos(angles.y);
}
// Position (w = 1) or normal (w = 0) of a vertex in the current pose.
vec3 posed(vec3 v, float w) {
  int joint = int(abs(aJoint.z) + 0.5);
  float side = aJoint.z < 0.0 ? -1.0 : 1.0;
  float phase = aGait.x;
  float walk = aGait.y;
  float s = sin(phase);
  if (joint == 1 || joint == 2 || joint == 8 || joint == 4) {
    vec2 angles = legAngles(side < 0.0 ? phase : phase + PI);
    vec2 hip = vec2(0.0, uLeg.y) * w;
    if (joint == 4) {
      v.xy = hip + turned(v.xy - hip, angles.x * 0.55);
    } else {
      vec2 knee = vec2(0.0, uLeg.z) * w;
      vec2 ankle = vec2(0.0, uLeg.w) * w;
      if (joint == 8) v.xy = ankle + turned(v.xy - ankle, -0.75 * angles.y);
      if (joint != 1) v.xy = knee + turned(v.xy - knee, angles.y - angles.x);
      v.xy = hip + turned(v.xy - hip, angles.x);
    }
  } else if (joint != 0) {
    if (joint == 3) {
      vec2 shoulder = aJoint.xy * w;
      v.xy = shoulder + turned(v.xy - shoulder, side * s * uBody.z * walk);
    }
    if (joint != 6) v.xz = turned(v.xz, -s * uBody.y * walk);
    vec2 waist = vec2(0.0, uLeg.y) * w;
    v.xy = waist + turned(v.xy - waist, -uBody.x * walk);
    v.y += aGait.z * w;
    if (joint == 7) v.y += w * walk * 0.022 * sin(2.0 * phase - 1.3);
  }
  // The longer leg stands on the ground, except during the jump.
  float reach = max(legLength(legAngles(phase)), legLength(legAngles(phase + PI)));
  v.y += w * (reach - (uLeg.y - uLeg.w) + walk * uStep.z * s * s);
  v.z += w * walk * uStep.w * cos(phase) * min(1.0, max(v.y, 0.0) / uLeg.y);
  return v;
}
`;

/** Makes a material pose the people drawn with it, on top of the changes that `base` makes to its shader. */
function addPose(material: THREE.Material, rig: Rig, gait: Gait, base?: THREE.Material): void {
  const k = UNIT_SIZE_SCALE;
  const uniforms = {
    uLeg: { value: new THREE.Vector4(rig.hipZ * k, rig.hip * k, rig.knee * k, rig.ankle * k) },
    uStep: { value: new THREE.Vector4(gait.swing, gait.knee, gait.hop, gait.sway) },
    uBody: { value: new THREE.Vector3(gait.lean, gait.twist, gait.arms) },
  };
  // `clone` copies neither of these
  const key = base?.customProgramCacheKey() ?? 'depth';
  material.onBeforeCompile = (shader, renderer) => {
    base?.onBeforeCompile(shader, renderer);
    Object.assign(shader.uniforms, uniforms);
    shader.vertexShader = shader.vertexShader
      .replace('#include <common>', `#include <common>\n${POSE}`)
      .replace(
        '#include <beginnormal_vertex>',
        '#include <beginnormal_vertex>\nobjectNormal = posed(objectNormal, 0.0);'
      )
      .replace('#include <begin_vertex>', '#include <begin_vertex>\ntransformed = posed(transformed, 1.0);');
  };
  material.customProgramCacheKey = () => `${key}-walk-v1`;
}

/** `base` is the team material of the game, and stays as it is. */
export function createWalkMaterials(
  base: THREE.MeshPhongMaterial,
  rig: Rig,
  gait: Gait
): { surface: THREE.MeshPhongMaterial; depth: THREE.MeshDepthMaterial } {
  const surface = base.clone();
  addPose(surface, rig, gait, base);
  const depth = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking });
  addPose(depth, rig, gait);
  return { surface, depth };
}
