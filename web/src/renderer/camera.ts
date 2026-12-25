import * as THREE from 'three';

/** Vertical half-extent of the view, in tiles, at the start of a match and at the home base. */
export const DEFAULT_FRUSTUM_HALF_H = 18;

export type ZoomMode = 'TACTICAL' | 'MID' | 'STRATEGIC';

/**
 * Fixed-angle Orthographic Isometric Camera (classic 2:1 dimetric Red Alert 2 feel)
 * with Supreme Commander-style continuous smooth zoom toward the cursor from
 * street-level combat all the way out to the entire 256x256 battlefield.
 */
export class StrategicIsoCamera {
  public readonly camera: THREE.OrthographicCamera;

  // Map dimensions
  public mapWidth: number;
  public mapHeight: number;

  // Ground focus target (world X, Z)
  public targetX: number;
  public targetZ: number;
  public desiredTargetX: number;
  public desiredTargetZ: number;

  // Orthographic vertical half-extent (world units)
  public frustumHalfH = DEFAULT_FRUSTUM_HALF_H;
  public desiredFrustumHalfH = DEFAULT_FRUSTUM_HALF_H;
  public readonly minFrustumHalfH = 8.5;
  public maxFrustumHalfH = 152;

  // Fixed isometric direction vector: 45 deg azimuth, classic 2:1 dimetric pitch (~35.264 deg)
  private readonly isoOffsetDir = new THREE.Vector3(1, Math.SQRT2 * 0.82, 1).normalize();
  private readonly cameraDistance = 260;

  // Screen right & forward projected onto ground plane (for WASD / drag panning)
  public readonly groundRight = new THREE.Vector3();
  public readonly groundForward = new THREE.Vector3();

  private viewportW = 1280;
  private viewportH = 720;

  // Pre-allocated scratch vectors for zero-GC ray/plane math
  private readonly raycaster = new THREE.Raycaster();
  private readonly groundPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), -1.5);
  private readonly ndcScratch = new THREE.Vector2();
  private readonly hitBefore = new THREE.Vector3();
  private readonly hitAfter = new THREE.Vector3();
  private readonly projScratch = new THREE.Vector3();

  constructor(mapWidth: number, mapHeight: number, width: number, height: number) {
    this.mapWidth = mapWidth;
    this.mapHeight = mapHeight;
    this.maxFrustumHalfH = Math.max(120, Math.round(Math.max(mapWidth, mapHeight) * 0.6));
    // Start centered right on the dramatic central bridgehead skirmish!
    this.targetX = mapWidth * 0.5;
    this.targetZ = mapHeight * 0.45;
    this.desiredTargetX = this.targetX;
    this.desiredTargetZ = this.targetZ;

    this.viewportW = Math.max(1, width);
    this.viewportH = Math.max(1, height);
    const aspect = this.viewportW / this.viewportH;

    this.camera = new THREE.OrthographicCamera(
      -this.frustumHalfH * aspect,
      this.frustumHalfH * aspect,
      this.frustumHalfH,
      -this.frustumHalfH,
      -400,
      900
    );

    this.syncCameraTransform();
  }

  public setMapSize(mapWidth: number, mapHeight: number): void {
    this.mapWidth = mapWidth;
    this.mapHeight = mapHeight;
    this.maxFrustumHalfH = Math.max(120, Math.round(Math.max(mapWidth, mapHeight) * 0.6));
    this.frustumHalfH = Math.min(this.frustumHalfH, this.maxFrustumHalfH);
    this.desiredFrustumHalfH = Math.min(this.desiredFrustumHalfH, this.maxFrustumHalfH);
    this.clampTargets();
    this.syncCameraTransform();
  }

  public resize(width: number, height: number): void {
    this.viewportW = Math.max(1, width);
    this.viewportH = Math.max(1, height);
    this.syncCameraTransform();
  }

  public getGroundAspect(): number {
    return this.viewportW / this.viewportH;
  }

  public getIsoPitchSin(): number {
    return this.isoOffsetDir.y;
  }

  public getZoomMode(): ZoomMode {
    if (this.frustumHalfH < 32) return 'TACTICAL';
    if (this.frustumHalfH < 66) return 'MID';
    return 'STRATEGIC';
  }

  /**
   * Returns 0.0 (pure 3D tactical) to 1.0 (full strategic icons) smoothstep cross-fade factor
   * across `frustumHalfH` 52 -> 80 (eliminates abrupt binary visibility popping).
   */
  public getIconBlend(): number {
    const t = Math.max(0, Math.min(1, (this.frustumHalfH - 52) / (80 - 52)));
    return t * t * (3 - 2 * t);
  }

  /**
   * Returns normalized zoom progress in [0..1] (logarithmic) for HUD slider.
   */
  public getNormalizedZoom(): number {
    const lo = Math.log(this.minFrustumHalfH);
    const hi = Math.log(this.maxFrustumHalfH);
    return (Math.log(this.desiredFrustumHalfH) - lo) / (hi - lo);
  }

  public setNormalizedZoom(norm: number): void {
    const clamped = Math.max(0, Math.min(1, norm));
    const lo = Math.log(this.minFrustumHalfH);
    const hi = Math.log(this.maxFrustumHalfH);
    this.desiredFrustumHalfH = Math.exp(lo + clamped * (hi - lo));
  }

  public setZoomImmediate(halfH: number, focusX?: number, focusZ?: number): void {
    // Allow programmatic inspection zooms down to 4.5 (interactive scroll stays clamped at minFrustumHalfH = 8.5)
    const clamped = Math.max(4.5, Math.min(this.maxFrustumHalfH, halfH));
    this.frustumHalfH = clamped;
    this.desiredFrustumHalfH = clamped;
    if (focusX !== undefined) {
      this.targetX = focusX;
      this.desiredTargetX = focusX;
    }
    if (focusZ !== undefined) {
      this.targetZ = focusZ;
      this.desiredTargetZ = focusZ;
    }
    this.clampTargets();
    this.syncCameraTransform();
  }

  public panByScreenAxes(rightDelta: number, upDelta: number): void {
    this.desiredTargetX += this.groundRight.x * rightDelta + this.groundForward.x * upDelta;
    this.desiredTargetZ += this.groundRight.z * rightDelta + this.groundForward.z * upDelta;
    this.clampTargets();
  }

  public panByPixels(dxPixels: number, dyPixels: number): void {
    const worldPerPixel = (this.frustumHalfH * 2) / this.viewportH;
    // Screen drag moves map with cursor, so camera target moves opposite
    this.panByScreenAxes(-dxPixels * worldPerPixel, dyPixels * worldPerPixel * 1.45);
  }

  /**
   * Supreme Commander-style zoom toward cursor: pins the world ground coordinate
   * beneath `(clientX, clientY)` as zoom changes.
   */
  public zoomAtCursor(wheelDelta: number, clientX: number, clientY: number, rect: DOMRect): void {
    const factor = Math.exp(wheelDelta * 0.00145);
    const nextH = Math.max(
      this.minFrustumHalfH,
      Math.min(this.maxFrustumHalfH, this.desiredFrustumHalfH * factor)
    );
    if (Math.abs(nextH - this.desiredFrustumHalfH) < 1e-4) return;

    const hit1 = this.screenToGround(clientX, clientY, rect, this.hitBefore);
    if (!hit1) {
      this.desiredFrustumHalfH = nextH;
      return;
    }

    // Temporarily evaluate projection at desired zoom to find exact cursor drift
    const prevH = this.frustumHalfH;
    const prevX = this.targetX;
    const prevZ = this.targetZ;

    this.frustumHalfH = nextH;
    this.targetX = this.desiredTargetX;
    this.targetZ = this.desiredTargetZ;
    this.syncCameraTransform();

    const hit2 = this.screenToGround(clientX, clientY, rect, this.hitAfter);

    // Restore current smooth camera state
    this.frustumHalfH = prevH;
    this.targetX = prevX;
    this.targetZ = prevZ;
    this.syncCameraTransform();

    this.desiredFrustumHalfH = nextH;
    if (hit2) {
      this.desiredTargetX += this.hitBefore.x - this.hitAfter.x;
      this.desiredTargetZ += this.hitBefore.z - this.hitAfter.z;
      // Gently pull toward map center when zooming all the way out to full map
      if (nextH > 105) {
        const pull = (nextH - 105) / (this.maxFrustumHalfH - 105) * 0.14;
        this.desiredTargetX += (this.mapWidth * 0.5 - this.desiredTargetX) * pull;
        this.desiredTargetZ += (this.mapHeight * 0.5 - this.desiredTargetZ) * pull;
      }
      this.clampTargets();
    }
  }

  public update(dt: number): void {
    const smooth = 1 - Math.exp(-Math.min(dt, 0.05) * 14);
    this.frustumHalfH += (this.desiredFrustumHalfH - this.frustumHalfH) * smooth;
    this.targetX += (this.desiredTargetX - this.targetX) * smooth;
    this.targetZ += (this.desiredTargetZ - this.targetZ) * smooth;
    this.syncCameraTransform();
  }

  private clampTargets(): void {
    const pad = 16;
    this.desiredTargetX = Math.max(-pad, Math.min(this.mapWidth + pad, this.desiredTargetX));
    this.desiredTargetZ = Math.max(-pad, Math.min(this.mapHeight + pad, this.desiredTargetZ));
  }

  private syncCameraTransform(): void {
    const aspect = this.viewportW / this.viewportH;
    this.camera.left = -this.frustumHalfH * aspect;
    this.camera.right = this.frustumHalfH * aspect;
    this.camera.top = this.frustumHalfH;
    this.camera.bottom = -this.frustumHalfH;
    this.camera.updateProjectionMatrix();

    this.camera.position.set(
      this.targetX + this.isoOffsetDir.x * this.cameraDistance,
      this.isoOffsetDir.y * this.cameraDistance,
      this.targetZ + this.isoOffsetDir.z * this.cameraDistance
    );
    this.camera.lookAt(this.targetX, 0, this.targetZ);
    this.camera.updateMatrixWorld();

    // Extract ground-projected right and forward axes for intuitive isometric panning
    this.groundForward.set(-this.isoOffsetDir.x, 0, -this.isoOffsetDir.z).normalize();
    this.groundRight.crossVectors(this.groundForward, THREE.Object3D.DEFAULT_UP).normalize();
  }

  public screenToGround(
    clientX: number,
    clientY: number,
    rect: DOMRect,
    out: THREE.Vector3
  ): boolean {
    this.ndcScratch.x = ((clientX - rect.left) / rect.width) * 2 - 1;
    this.ndcScratch.y = -((clientY - rect.top) / rect.height) * 2 + 1;
    this.raycaster.setFromCamera(this.ndcScratch, this.camera);
    return this.raycaster.ray.intersectPlane(this.groundPlane, out) !== null;
  }

  /**
   * Sets `outRay` to the exact world-space orthographic camera pick ray for `(clientX, clientY)`
   * with zero per-call allocations.
   */
  public screenToRay(clientX: number, clientY: number, rect: DOMRect, outRay: THREE.Ray): void {
    this.ndcScratch.x = ((clientX - rect.left) / rect.width) * 2 - 1;
    this.ndcScratch.y = -((clientY - rect.top) / rect.height) * 2 + 1;
    this.raycaster.setFromCamera(this.ndcScratch, this.camera);
    outRay.copy(this.raycaster.ray);
  }

  /**
   * Projects world coordinates into client-relative pixels (x, y) without allocations.
   */
  public worldToScreen(
    wx: number,
    wy: number,
    wz: number,
    rect: DOMRect,
    out: { x: number; y: number }
  ): void {
    this.projScratch.set(wx, wy, wz).project(this.camera);
    out.x = rect.left + (this.projScratch.x * 0.5 + 0.5) * rect.width;
    out.y = rect.top + (-this.projScratch.y * 0.5 + 0.5) * rect.height;
  }
}
