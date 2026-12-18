import * as THREE from 'three';
import { FowState } from '../bridge/abi';

/**
 * Renders the per-team Fog of War (`fow_grid`: 0=Unexplored, 1=Shroud, 2=Visible)
 * as a smooth GPU-filtered alpha overlay draped across the 256x256 terrain mesh.
 *
 * Zero per-frame JS allocations: mutates a single pre-allocated RGBA Uint8Array
 * and uploads only when FoW cells change (or on a throttled tick check).
 */
export class FowOverlay {
  public readonly mesh: THREE.Mesh;
  public enabled = true;

  private readonly width: number;
  private readonly height: number;
  private readonly rgba: Uint8Array<ArrayBuffer>;
  private readonly texture: THREE.DataTexture;
  private readonly material: THREE.MeshBasicMaterial;
  private lastChecksum = -1;

  constructor(mapWidth: number, mapHeight: number, heights: Float32Array) {
    this.width = mapWidth;
    this.height = mapHeight;
    this.rgba = new Uint8Array(mapWidth * mapHeight * 4);

    // Initialize fully visible (transparent) until first fowGrid sync
    for (let i = 0; i < mapWidth * mapHeight; i++) {
      const o = i * 4;
      this.rgba[o] = 8;
      this.rgba[o + 1] = 14;
      this.rgba[o + 2] = 24;
      this.rgba[o + 3] = 0;
    }

    this.texture = new THREE.DataTexture(
      this.rgba,
      mapWidth,
      mapHeight,
      THREE.RGBAFormat,
      THREE.UnsignedByteType
    );
    this.texture.minFilter = THREE.LinearFilter;
    this.texture.magFilter = THREE.LinearFilter;
    this.texture.wrapS = THREE.ClampToEdgeWrapping;
    this.texture.wrapT = THREE.ClampToEdgeWrapping;
    this.texture.flipY = false;
    this.texture.needsUpdate = true;

    // Coarse 64x64 draped height mesh closely matching terrain elevation + slight lift
    const segX = 64;
    const segZ = 64;
    const geo = new THREE.PlaneGeometry(mapWidth - 1, mapHeight - 1, segX, segZ);
    geo.rotateX(-Math.PI * 0.5);
    geo.translate((mapWidth - 1) * 0.5, 0, (mapHeight - 1) * 0.5);

    const pos = geo.attributes.position as THREE.BufferAttribute;
    const uv = geo.attributes.uv as THREE.BufferAttribute;
    for (let i = 0; i < pos.count; i++) {
      const wx = pos.getX(i);
      const wz = pos.getZ(i);
      const ix = Math.max(0, Math.min(mapWidth - 1, Math.round(wx)));
      const iz = Math.max(0, Math.min(mapHeight - 1, Math.round(wz)));
      const h = Math.max(0.35, heights[iz * mapWidth + ix]);
      pos.setY(i, h + 0.55);
      // Match DataTexture row-major layout (z * mapWidth + x) with flipY=false
      uv.setXY(i, wx / (mapWidth - 1), wz / (mapHeight - 1));
    }

    this.material = new THREE.MeshBasicMaterial({
      map: this.texture,
      transparent: true,
      depthWrite: false,
      depthTest: true,
    });

    this.mesh = new THREE.Mesh(geo, this.material);
    this.mesh.renderOrder = 8;
    this.mesh.frustumCulled = false;
  }

  public sync(fowGrid: Uint8Array, omniscient = false): void {
    if (!this.enabled || omniscient) {
      this.mesh.visible = false;
      return;
    }

    const total = this.width * this.height;
    if (fowGrid.length < total) {
      this.mesh.visible = false;
      return;
    }

    // Fast sampled checksum + all-visible shortcut so full-vision demos pay ~0 cost
    let sum = 0;
    let hasFog = false;
    for (let i = 0; i < total; i += 7) {
      const v = fowGrid[i];
      sum = ((sum * 31) + v) | 0;
      if (v !== FowState.Visible) hasFog = true;
    }
    if (!hasFog) {
      // Double-check remainder only if previously foggy
      if (this.lastChecksum === 0) {
        this.mesh.visible = false;
        return;
      }
    }

    if (sum === this.lastChecksum && hasFog) {
      this.mesh.visible = true;
      return;
    }

    let anyDark = false;
    for (let i = 0; i < total; i++) {
      const state = fowGrid[i] as FowState;
      const o = i * 4;
      if (state === FowState.Visible) {
        this.rgba[o + 3] = 0;
      } else if (state === FowState.Shroud) {
        this.rgba[o] = 10;
        this.rgba[o + 1] = 17;
        this.rgba[o + 2] = 28;
        this.rgba[o + 3] = 132; // Dimmed explored shroud
        anyDark = true;
      } else {
        this.rgba[o] = 5;
        this.rgba[o + 1] = 9;
        this.rgba[o + 2] = 16;
        this.rgba[o + 3] = 228; // Deep unexplored fog
        anyDark = true;
      }
    }

    this.lastChecksum = anyDark ? sum : 0;
    this.mesh.visible = anyDark;
    if (anyDark) {
      this.texture.needsUpdate = true;
    }
  }

  public dispose(): void {
    this.mesh.geometry.dispose();
    this.material.dispose();
    this.texture.dispose();
  }
}
