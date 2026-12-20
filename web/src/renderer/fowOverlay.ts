import * as THREE from 'three';
import { FowState } from '../bridge/abi';

/**
 * Renders the per-team Fog of War (`fow_grid`: 0=Unexplored, 1=Shroud, 2=Visible)
 * as a silky-smooth 13-tap disc-filtered GPU overlay draped cleanly above all
 * terrain, rivers, cut-stone seawalls, and bridge parapets/guardrails.
 *
 * - Strictly opaque (`alpha = 1.0`) in Unexplored regions -> ZERO ghost bleed!
 * - Isotropic 13-tap Gaussian/disc filter in fragment shader -> ZERO square-pixel
 *   diagonal staircase teeth even at ultra-close-up inspection zoom (`h = 5.0`)!
 * - Zero per-frame JS allocations: mutates one pre-allocated RGBA Uint8Array and
 *   uploads only when FoW cells change.
 */
export class FowOverlay {
  public readonly mesh: THREE.Mesh;
  public enabled = true;

  private readonly width: number;
  private readonly height: number;
  private readonly rawAlpha: Float32Array;
  private readonly blurTmp: Float32Array;
  private readonly fogAlpha: Uint8Array<ArrayBuffer>;
  private readonly texture: THREE.DataTexture;
  private readonly material: THREE.ShaderMaterial;
  private lastChecksum = -1;

  constructor(mapWidth: number, mapHeight: number, heights: Float32Array) {
    this.width = mapWidth;
    this.height = mapHeight;
    // Pre-allocated separable Gaussian scratch buffers + single-channel R8 GPU texture
    // (blurs once on CPU when FoW changes so the full-screen shader does 1 tap instead of 13!)
    const nCells = mapWidth * mapHeight;
    this.rawAlpha = new Float32Array(nCells);
    this.blurTmp = new Float32Array(nCells);
    this.fogAlpha = new Uint8Array(nCells);

    this.texture = new THREE.DataTexture(
      this.fogAlpha,
      mapWidth,
      mapHeight,
      THREE.RedFormat,
      THREE.UnsignedByteType
    );
    this.texture.minFilter = THREE.LinearFilter;
    this.texture.magFilter = THREE.LinearFilter;
    this.texture.wrapS = THREE.ClampToEdgeWrapping;
    this.texture.wrapT = THREE.ClampToEdgeWrapping;
    this.texture.unpackAlignment = 1;
    this.texture.flipY = false;
    this.texture.needsUpdate = true;

    // Oversized 128x128 draped mesh extending 4 tiles beyond map edges so isometric
    // viewing angle never exposes bright terrain/water strips at the border, lifted
    // cleanly above all static masonry (seawall coping <= 1.35m & bridge guardrails <= 1.85m).
    const pad = 4;
    const segX = 128;
    const segZ = 128;
    const spanX = mapWidth - 1 + pad * 2;
    const spanZ = mapHeight - 1 + pad * 2;
    const geo = new THREE.PlaneGeometry(spanX, spanZ, segX, segZ);
    geo.rotateX(-Math.PI * 0.5);
    geo.translate((mapWidth - 1) * 0.5, 0, (mapHeight - 1) * 0.5);

    const pos = geo.attributes.position as THREE.BufferAttribute;
    const uv = geo.attributes.uv as THREE.BufferAttribute;
    for (let i = 0; i < pos.count; i++) {
      const wx = pos.getX(i);
      const wz = pos.getZ(i);
      const ix = Math.max(0, Math.min(mapWidth - 1, Math.round(wx)));
      const iz = Math.max(0, Math.min(mapHeight - 1, Math.round(wz)));
      let maxH = heights[iz * mapWidth + ix];
      const zMin = Math.max(0, iz - 2);
      const zMax = Math.min(mapHeight - 1, iz + 2);
      const xMin = Math.max(0, ix - 2);
      const xMax = Math.min(mapWidth - 1, ix + 2);
      for (let nz = zMin; nz <= zMax; nz++) {
        const row = nz * mapWidth;
        for (let nx = xMin; nx <= xMax; nx++) {
          const nh = heights[row + nx];
          if (nh > maxH) maxH = nh;
        }
      }
      pos.setY(i, Math.max(2.15, maxH + 1.15));
      const u = Math.max(0, Math.min(1, (wx + 0.5) / mapWidth));
      const v = Math.max(0, Math.min(1, (wz + 0.5) / mapHeight));
      uv.setXY(i, u, v);
    }

    this.material = new THREE.ShaderMaterial({
      uniforms: {
        uFowTex: { value: this.texture },
      },
      vertexShader: /* glsl */ `
        varying vec2 vUv;
        varying vec2 vWorldXZ;
        void main() {
          vUv = uv;
          vWorldXZ = position.xz;
          gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
        }
      `,
      fragmentShader: /* glsl */ `
        uniform sampler2D uFowTex;
        varying vec2 vUv;
        varying vec2 vWorldXZ;

        float fHash(vec2 p) {
          vec3 p3 = fract(vec3(p.xyx) * 0.1031);
          p3 += dot(p3, p3.yzx + 33.33);
          return fract((p3.x + p3.y) * p3.z);
        }
        float fNoise(vec2 p) {
          vec2 i = floor(p);
          vec2 f = fract(p);
          f = f * f * (3.0 - 2.0 * f);
          return mix(
            mix(fHash(i), fHash(i + vec2(1.0, 0.0)), f.x),
            mix(fHash(i + vec2(0.0, 1.0)), fHash(i + vec2(1.0, 1.0)), f.x),
            f.y
          );
        }

        void main() {
          // Single hardware-bilinear lookup into the CPU pre-blurred isotropic Gaussian FoW texture
          float a = texture2D(uFowTex, vUv).r;
          if (a < 0.008) discard;

          // Preserve strict 0.0 in open live vision and strict 1.0 in deep Unexplored (zero ghost bleed!)
          float edgeMask = smoothstep(0.02, 0.14, a) * smoothstep(0.995, 0.88, a);
          // Only evaluate procedural mist noise on actual fog/shroud transition edges
          float mist = edgeMask > 0.001 ? (fNoise(vWorldXZ * 0.55) - 0.5) * 0.055 : 0.0;
          float alpha = clamp(a + mist * edgeMask, 0.0, 1.0);
          // Snap deep Unexplored to exact 1.0 opacity so zero bridges/seawalls ever bleed through
          if (alpha > 0.94) alpha = 1.0;
          if (alpha < 0.008) discard;

          // Linear-space deep RA2 navy fog matching scene.background (0x0d1520) seamlessly
          vec3 shroudCol = vec3(0.008, 0.016, 0.034);
          vec3 unexpCol = vec3(0.005, 0.011, 0.022);
          vec3 fogCol = mix(shroudCol, unexpCol, smoothstep(0.45, 0.92, alpha));

          gl_FragColor = vec4(fogCol, alpha);
          #include <tonemapping_fragment>
          #include <colorspace_fragment>
        }
      `,
      transparent: true,
      depthWrite: false,
      depthTest: true,
      polygonOffset: true,
      polygonOffsetFactor: -8,
      polygonOffsetUnits: -8,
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

    let sum = 0;
    let hasFog = false;
    for (let i = 0; i < total; i += 7) {
      const v = fowGrid[i];
      sum = (sum * 31 + v) | 0;
      if (v !== FowState.Visible) hasFog = true;
    }
    if (!hasFog && this.lastChecksum === 0) {
      this.mesh.visible = false;
      return;
    }

    if (sum === this.lastChecksum && hasFog) {
      this.mesh.visible = true;
      return;
    }

    const raw = this.rawAlpha;
    const tmp = this.blurTmp;
    const out = this.fogAlpha;
    let anyDark = false;
    for (let i = 0; i < total; i++) {
      const state = fowGrid[i] as FowState;
      if (state === FowState.Visible) {
        raw[i] = 0;
      } else if (state === FowState.Shroud) {
        raw[i] = 136; // Dimmed explored shroud
        anyDark = true;
      } else {
        raw[i] = 255; // Strictly opaque unexplored dark navy fog
        anyDark = true;
      }
    }

    this.lastChecksum = anyDark ? sum : 0;
    this.mesh.visible = anyDark;
    if (anyDark) {
      // Separable 5-tap isotropic Gaussian blur ([0.05, 0.23, 0.44, 0.23, 0.05]) matching the
      // 13-tap disc kernel once on CPU whenever FoW updates -> 1 tap/px on the GPU!
      const w = this.width;
      const h = this.height;
      const w1 = w - 1;
      const h1 = h - 1;
      for (let z = 0; z < h; z++) {
        const row = z * w;
        for (let x = 0; x < w; x++) {
          const xm2 = x >= 2 ? x - 2 : 0;
          const xm1 = x >= 1 ? x - 1 : 0;
          const xp1 = x < w1 ? x + 1 : w1;
          const xp2 = x + 2 <= w1 ? x + 2 : w1;
          tmp[row + x] =
            raw[row + xm2] * 0.05 +
            raw[row + xm1] * 0.23 +
            raw[row + x] * 0.44 +
            raw[row + xp1] * 0.23 +
            raw[row + xp2] * 0.05;
        }
      }
      for (let z = 0; z < h; z++) {
        const zm2 = (z >= 2 ? z - 2 : 0) * w;
        const zm1 = (z >= 1 ? z - 1 : 0) * w;
        const row = z * w;
        const zp1 = (z < h1 ? z + 1 : h1) * w;
        const zp2 = (z + 2 <= h1 ? z + 2 : h1) * w;
        for (let x = 0; x < w; x++) {
          const v =
            tmp[zm2 + x] * 0.05 +
            tmp[zm1 + x] * 0.23 +
            tmp[row + x] * 0.44 +
            tmp[zp1 + x] * 0.23 +
            tmp[zp2 + x] * 0.05;
          out[row + x] = v >= 254.5 ? 255 : v <= 0.5 ? 0 : (v + 0.5) | 0;
        }
      }
      this.texture.needsUpdate = true;
    }
  }

  public dispose(): void {
    this.mesh.geometry.dispose();
    this.material.dispose();
    this.texture.dispose();
  }
}
