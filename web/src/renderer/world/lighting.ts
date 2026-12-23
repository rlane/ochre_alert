import * as THREE from 'three';
import type { BiomePalette } from '../biomes';
import type { StrategicIsoCamera } from '../camera';

const SHADOW_MAP_SIZE = 1024;
/** Direction of the sunlight, and the axes of the shadow map. */
const SUN_DIRECTION = new THREE.Vector3(64, -96, 42);
const SUN_FORWARD = SUN_DIRECTION.clone().normalize();
const SUN_RIGHT = new THREE.Vector3()
  .crossVectors(SUN_FORWARD, THREE.Object3D.DEFAULT_UP)
  .normalize();
const SUN_UP = new THREE.Vector3().crossVectors(SUN_RIGHT, SUN_FORWARD).normalize();
/** Shadows are drawn again after this time, even if the view doesn't move. */
const SHADOW_INTERVAL_SEC = 1 / 62;

/** Daylight, with a sun whose shadow map covers just what is in view. */
export class Lighting {
  public readonly lights: readonly THREE.Object3D[];
  private readonly sky = new THREE.HemisphereLight();
  private readonly sun = new THREE.DirectionalLight();
  /** Brightens the sides that face the camera, which are in the shade. */
  private readonly fill = new THREE.DirectionalLight();
  private shadowX = NaN;
  private shadowZ = NaN;
  /** When the shadows were drawn last, or -1 if they must be drawn now. */
  private shadowTime = -1;

  constructor(
    private readonly camera: StrategicIsoCamera,
    palette: BiomePalette
  ) {
    const { sky, sun, fill } = this;
    sun.position.set(60, 96, 86);
    sun.castShadow = true;
    sun.shadow.mapSize.set(SHADOW_MAP_SIZE, SHADOW_MAP_SIZE);
    sun.shadow.camera.near = 10;
    sun.shadow.camera.far = 480;
    // Times the 470 tiles between near and far, this is how far shadows start behind what casts them
    sun.shadow.bias = -0.00004;
    sun.shadow.normalBias = 0.045;
    fill.position.set(110, 82, 105);
    this.lights = [sky, sun, sun.target, fill];
    this.setBiome(palette);
  }

  public setBiome({ light }: BiomePalette): void {
    this.sky.color.setHex(light.skyColor);
    this.sky.groundColor.setHex(light.groundBounce);
    this.sky.intensity = light.skyIntensity;
    this.sun.color.setHex(light.sunColor);
    this.sun.intensity = light.sunIntensity;
    this.fill.color.setHex(light.fillColor);
    this.fill.intensity = light.fillIntensity;
  }

  /** Makes the next `update` draw the shadows. */
  public invalidate(): void {
    this.shadowTime = -1;
  }

  /** `opacity` is that of the shadows. Returns whether they must be drawn again. */
  public update(opacity: number, seconds: number): boolean {
    const { camera, sun } = this;
    const hasShadows = opacity > 0.01;
    sun.shadow.intensity = opacity;
    sun.castShadow = hasShadows;
    if (!hasShadows) {
      this.invalidate();
      return false;
    }

    // The visible part of the ground is a rectangle. Its extent along the axes of the shadow map:
    const halfWidth = camera.frustumHalfH * camera.getGroundAspect() + 14;
    const halfDepth = camera.frustumHalfH / camera.getIsoPitchSin() + 14;
    const extentAlong = (axis: THREE.Vector3) =>
      Math.abs(camera.groundRight.x * axis.x + camera.groundRight.z * axis.z) * halfWidth +
      Math.abs(camera.groundForward.x * axis.x + camera.groundForward.z * axis.z) * halfDepth;
    const halfX = Math.max(26, extentAlong(SUN_RIGHT) + 8);
    const halfY = Math.max(26, extentAlong(SUN_UP) + 10);
    const shadowCamera = sun.shadow.camera;
    const isResized =
      Math.abs(shadowCamera.right - halfX) > 0.75 || Math.abs(shadowCamera.top - halfY) > 0.75;
    if (isResized) {
      shadowCamera.left = -halfX;
      shadowCamera.right = halfX;
      shadowCamera.top = halfY;
      shadowCamera.bottom = -halfY;
      shadowCamera.updateProjectionMatrix();
    }

    // Moves in whole pixels of the shadow map, or else the edges of the shadows would flicker.
    const pixel = (Math.max(halfX, halfY) * 2) / SHADOW_MAP_SIZE;
    const x = Math.round(camera.targetX / pixel) * pixel;
    const z = Math.round(camera.targetZ / pixel) * pixel;
    const isMoved = Math.abs(x - this.shadowX) > 1e-3 || Math.abs(z - this.shadowZ) > 1e-3;
    const isOld = this.shadowTime < 0 || seconds - this.shadowTime >= SHADOW_INTERVAL_SEC;
    if (!isResized && !isMoved && !isOld) return false;

    const distance = Math.max(1, Math.max(halfX, halfY) / 96);
    sun.position.set(x, 0, z).addScaledVector(SUN_DIRECTION, -distance);
    sun.target.position.set(x, 0, z);
    sun.target.updateMatrixWorld();
    this.shadowX = x;
    this.shadowZ = z;
    this.shadowTime = seconds;
    return true;
  }
}
