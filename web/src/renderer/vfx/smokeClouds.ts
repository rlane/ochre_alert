import * as THREE from 'three';
import {
  MAX_SMOKE_CLOUDS,
  SMOKE_CLOUD_STRIDE_WORDS,
  SmokeCloudWord,
} from '../../bridge/abi';
import { vars } from '../../bridge/gameVars';
import { InstancedAttributes } from '../instancing';

const PUFFS_PER_CLOUD = 14;
const SWELL_SEC = 1.5;
const FADE_SEC = 3.5;

const smoothstep = (t: number) => {
  const clamped = Math.max(0, Math.min(1, t));
  return clamped * clamped * (3 - 2 * clamped);
};

/**
 * The clouds of smoke barrages: a heap of moving puffs with mist around it, or a flat disc when
 * zoomed far out.
 */
export class SmokeClouds {
  public readonly meshes: readonly THREE.Object3D[];
  private readonly puffs = new InstancedAttributes(
    new THREE.IcosahedronGeometry(1.0, 2),
    MAX_SMOKE_CLOUDS * PUFFS_PER_CLOUD,
    /** Position and radius; alpha, height compared to width, and shade. */
    { aPuffPosRad: 4, aPuffStyle: 3 }
  );
  /** Shared by the mist and the flat disc. */
  private readonly discs: InstancedAttributes<'aDiscPosRad' | 'aDiscAlpha'>;
  private readonly puffMesh: THREE.Mesh;
  private readonly mistMesh: THREE.Mesh;
  private readonly flatMesh: THREE.Mesh;
  private readonly worldOpacity = { value: 1.0 };
  private readonly flatOpacity = { value: 0.0 };
  private time = 0;

  constructor() {
    this.puffMesh = new THREE.Mesh(
      this.puffs.geometry,
      new THREE.ShaderMaterial({
        uniforms: { uWorldOpacity: this.worldOpacity },
        vertexShader: /* glsl */ `
          attribute vec4 aPuffPosRad;
          attribute vec3 aPuffStyle;
          varying vec3 vWorldNormal;
          varying vec3 vViewNormal;
          varying float vAlpha;
          varying float vShade;
          varying float vLocalY;
          void main() {
            vAlpha = aPuffStyle.x;
            vShade = aPuffStyle.z;
            vLocalY = position.y;
            vec3 localPos = vec3(position.x, position.y * aPuffStyle.y, position.z) * aPuffPosRad.w;
            vec3 wp = aPuffPosRad.xyz + localPos;
            vec3 n = normalize(vec3(normal.x, normal.y / max(aPuffStyle.y, 0.25), normal.z));
            vWorldNormal = n;
            vViewNormal = normalize(mat3(viewMatrix) * n);
            gl_Position = projectionMatrix * viewMatrix * vec4(wp, 1.0);
          }
        `,
        fragmentShader: /* glsl */ `
          uniform float uWorldOpacity;
          varying vec3 vWorldNormal;
          varying vec3 vViewNormal;
          varying float vAlpha;
          varying float vShade;
          varying float vLocalY;
          void main() {
            float a = vAlpha * uWorldOpacity;
            if (a <= 0.01) discard;
            vec3 sunDir = normalize(vec3(-0.52, 0.78, -0.34));
            float ndl = dot(normalize(vWorldNormal), sunDir) * 0.5 + 0.5;
            float topGrad = smoothstep(-0.85, 0.85, vLocalY);
            vec3 shadowCol = vec3(0.56, 0.61, 0.68);
            vec3 litCol = vec3(0.92, 0.95, 0.98);
            vec3 col = mix(shadowCol, litCol, clamp(ndl * 0.65 + topGrad * 0.35, 0.0, 1.0));
            col *= (0.90 + 0.14 * vShade);
            float facing = abs(normalize(vViewNormal).z);
            float edgeSoft = smoothstep(0.10, 0.72, facing);
            float finalAlpha = clamp(a * (0.28 + 0.68 * edgeSoft), 0.0, 0.90);
            gl_FragColor = vec4(col, finalAlpha);
          }
        `,
        transparent: true,
        depthTest: true,
        depthWrite: false,
      })
    );
    this.puffMesh.renderOrder = 16;

    const disc = new THREE.CircleGeometry(1.0, 32);
    disc.rotateX(-Math.PI * 0.5);
    this.discs = new InstancedAttributes(disc, MAX_SMOKE_CLOUDS, { aDiscPosRad: 4, aDiscAlpha: 1 });
    const discVertexShader = /* glsl */ `
      attribute vec4 aDiscPosRad;
      attribute float aDiscAlpha;
      varying vec2 vLocalXZ;
      varying float vAlpha;
      void main() {
        vLocalXZ = position.xz;
        vAlpha = aDiscAlpha;
        vec3 wp = aDiscPosRad.xyz + vec3(position.x * aDiscPosRad.w, 0.0, position.z * aDiscPosRad.w);
        gl_Position = projectionMatrix * viewMatrix * vec4(wp, 1.0);
      }
    `;
    this.mistMesh = new THREE.Mesh(
      this.discs.geometry,
      new THREE.ShaderMaterial({
        uniforms: { uOpacity: this.worldOpacity },
        vertexShader: discVertexShader,
        fragmentShader: /* glsl */ `
          uniform float uOpacity;
          varying vec2 vLocalXZ;
          varying float vAlpha;
          void main() {
            float r = length(vLocalXZ);
            float a = vAlpha * uOpacity;
            if (r > 1.0 || a <= 0.01) discard;
            float feather = smoothstep(1.0, 0.52, r);
            float rim = smoothstep(0.98, 0.86, r) * (1.0 - smoothstep(0.86, 0.78, r)) * 0.25;
            vec3 col = mix(vec3(0.76, 0.82, 0.88), vec3(0.90, 0.93, 0.96), feather);
            gl_FragColor = vec4(col, clamp((feather * 0.44 + rim) * a, 0.0, 0.65));
          }
        `,
        transparent: true,
        depthTest: true,
        depthWrite: false,
        polygonOffset: true,
        polygonOffsetFactor: -4,
        polygonOffsetUnits: -4,
      })
    );
    this.mistMesh.renderOrder = 14;
    this.flatMesh = new THREE.Mesh(
      this.discs.geometry,
      new THREE.ShaderMaterial({
        uniforms: { uOpacity: this.flatOpacity },
        vertexShader: discVertexShader,
        fragmentShader: /* glsl */ `
          uniform float uOpacity;
          varying vec2 vLocalXZ;
          varying float vAlpha;
          void main() {
            float r = length(vLocalXZ);
            float a = vAlpha * uOpacity;
            if (r > 1.0 || a <= 0.01) discard;
            float core = smoothstep(1.0, 0.35, r);
            float rim = smoothstep(1.0, 0.90, r) * (1.0 - smoothstep(0.90, 0.78, r));
            vec3 col = mix(vec3(0.74, 0.82, 0.90), vec3(0.92, 0.95, 0.98), core);
            float finalAlpha = clamp((core * 0.56 + rim * 0.36) * a, 0.0, 0.78);
            gl_FragColor = vec4(col, finalAlpha);
          }
        `,
        transparent: true,
        depthTest: false,
        depthWrite: false,
      })
    );
    this.flatMesh.renderOrder = 19;

    this.meshes = [this.mistMesh, this.puffMesh, this.flatMesh];
    for (const mesh of this.meshes) mesh.frustumCulled = false;
    this.clear();
  }

  /**
   * `clouds` has `count` records of the snapshot. `iconBlend` is 0 when zoomed in and 1 when
   * zoomed far out.
   */
  public update(
    clouds: Float32Array,
    count: number,
    dt: number,
    iconBlend: number,
    sampleHeight: (x: number, z: number) => number,
    isExplored: (x: number, z: number) => boolean
  ): void {
    this.time += dt;
    this.worldOpacity.value = 1 - iconBlend;
    this.flatOpacity.value = iconBlend;
    const show3D = this.worldOpacity.value > 0.01;
    this.puffs.begin();
    this.discs.begin();

    for (let i = 0; i < Math.min(MAX_SMOKE_CLOUDS, count); i++) {
      const word = i * SMOKE_CLOUD_STRIDE_WORDS;
      const x = clouds[word + SmokeCloudWord.PosX];
      const z = clouds[word + SmokeCloudWord.PosZ];
      const fullRadius = clouds[word + SmokeCloudWord.Radius];
      const remaining = clouds[word + SmokeCloudWord.RemainingSec];
      if (!(fullRadius > 0.25) || !(remaining > 0) || !isExplored(x, z)) continue;

      const swell = smoothstep((vars.smoke.cloud_time - remaining) / SWELL_SEC);
      const alpha = swell * smoothstep(remaining / FADE_SEC);
      if (alpha <= 0.005) continue;
      const radius = fullRadius * (0.38 + 0.62 * swell);
      this.discs.add();
      this.discs.set('aDiscPosRad', x, Math.max(0.32, sampleHeight(x, z)) + 0.16, z, radius);
      this.discs.set('aDiscAlpha', alpha);
      if (show3D) this.addPuffs(x, z, radius, swell, alpha, sampleHeight);
    }

    this.puffs.flush();
    this.discs.flush();
    this.puffMesh.visible = this.puffs.count > 0;
    this.mistMesh.visible = show3D && this.discs.count > 0;
    this.flatMesh.visible = iconBlend > 0.01 && this.discs.count > 0;
  }

  private addPuffs(
    cx: number,
    cz: number,
    radius: number,
    swell: number,
    alpha: number,
    sampleHeight: (x: number, z: number) => number
  ): void {
    const { time } = this;
    /** Makes clouds differ. */
    const seed = cx * 0.37 + cz * 0.61;
    const add = (
      x: number,
      z: number,
      height: number,
      size: number,
      puffAlpha: number,
      stretch: number,
      shade: number
    ) => {
      if (!this.puffs.add()) return;
      const y = Math.max(0.32, sampleHeight(x, z)) + height;
      this.puffs.set('aPuffPosRad', x, y, z, radius * size);
      this.puffs.set('aPuffStyle', alpha * puffAlpha, stretch, shade);
    };

    const bob = Math.sin(time * 0.85 + seed) * 0.25;
    add(cx, cz, (2.3 + bob) * (0.45 + 0.55 * swell), 0.54, 0.92, 0.78, 0.95);

    for (let k = 0; k < 6; k++) {
      const angle = (k / 6) * Math.PI * 2 + seed * 0.7 + Math.sin(time * 0.35 + k) * 0.14;
      const distance = radius * (0.36 + 0.08 * Math.sin(seed + k * 2.1));
      const bob = Math.sin(time * 1.05 + seed + k * 1.3) * 0.32;
      add(
        cx + Math.cos(angle) * distance,
        cz + Math.sin(angle) * distance,
        (2.6 + (k & 1) * 1.15 + bob) * (0.42 + 0.58 * swell),
        0.37 + 0.05 * Math.cos(time * 0.9 + k * 1.7),
        0.84,
        0.72,
        0.6 + (k % 3) * 0.2
      );
    }

    for (let k = 0; k < 7; k++) {
      const angle = (k / 7) * Math.PI * 2 + seed * 1.3 + 0.45 - Math.cos(time * 0.3 + k) * 0.11;
      const distance = radius * 0.68;
      const bob = Math.cos(time * 0.95 + seed * 1.4 + k * 1.1) * 0.24;
      add(
        cx + Math.cos(angle) * distance,
        cz + Math.sin(angle) * distance,
        (1.55 + (k % 2) * 0.75 + bob) * (0.45 + 0.55 * swell),
        0.33 + 0.04 * Math.sin(time * 0.8 + k * 2.3),
        0.74,
        0.64,
        0.35 + (k % 3) * 0.22
      );
    }
  }

  public clear(): void {
    this.puffs.clear();
    this.discs.clear();
    for (const mesh of this.meshes) mesh.visible = false;
  }
}
