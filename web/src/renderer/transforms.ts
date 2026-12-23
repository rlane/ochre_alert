/**
 * Matrices for instances.
 *
 * Every function here returns the same matrix, so that drawing thousands of things each frame
 * creates no garbage: use the result before the next call.
 */

import * as THREE from 'three';

const result = new THREE.Matrix4();
const position = new THREE.Vector3();
const rotation = new THREE.Quaternion();
const scale = new THREE.Vector3();
const angles = new THREE.Euler(0, 0, 0, 'YXZ');
const direction = new THREE.Vector3();
const spin = new THREE.Quaternion();
const UP = new THREE.Vector3(0, 1, 0);
const FORWARD = new THREE.Vector3(0, 0, 1);

/** Standing upright, turned by `rotY`. */
export function placed(
  x: number,
  y: number,
  z: number,
  rotY = 0,
  sx = 1,
  sy = 1,
  sz = 1
): THREE.Matrix4 {
  return placedTilted(x, y, z, 0, rotY, 0, sx, sy, sz);
}

export function placedTilted(
  x: number,
  y: number,
  z: number,
  rotX: number,
  rotY: number,
  rotZ: number,
  sx = 1,
  sy = 1,
  sz = 1
): THREE.Matrix4 {
  rotation.setFromEuler(angles.set(rotX, rotY, rotZ));
  return result.compose(position.set(x, y, z), rotation, scale.set(sx, sy, sz));
}

/** With its +Z axis along `(dx, dy, dz)`, which can have any length. */
export function placedAlong(
  x: number,
  y: number,
  z: number,
  dx: number,
  dy: number,
  dz: number,
  sx: number,
  sy: number,
  sz: number
): THREE.Matrix4 {
  const length = Math.hypot(dx, dy, dz);
  if (length > 0.001) {
    direction.set(dx / length, dy / length, dz / length);
    rotation.setFromUnitVectors(FORWARD, direction);
  } else {
    rotation.identity();
  }
  return result.compose(position.set(x, y, z), rotation, scale.set(sx, sy, sz));
}

/** Lying on a surface with the normal `(nx, ny, nz)`, and turned by `rotY` on it. */
export function placedOnSurface(
  x: number,
  y: number,
  z: number,
  nx: number,
  ny: number,
  nz: number,
  rotY: number,
  size: number
): THREE.Matrix4 {
  direction.set(nx, ny, nz);
  const length = direction.length();
  if (length > 0.001) direction.multiplyScalar(1 / length);
  else direction.copy(UP);
  rotation.setFromUnitVectors(UP, direction).multiply(spin.setFromAxisAngle(UP, rotY));
  return result.compose(position.set(x, y, z), rotation, scale.set(size, 1, size));
}
