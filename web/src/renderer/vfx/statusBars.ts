import * as THREE from 'three';
import { CameraAxisUniforms, InstancedAttributes } from '../instancing';
import { BADGE_COUNT, type Badge, createBadgeAtlas } from './badgeAtlas';

const MAX_BARS = 2048;
const MAX_BADGES = 2048;

/**
 * How a bar looks. The shader below tells them apart by these values.
 * For a bar that is split into equal parts, use the number of parts, which is at least 2.
 */
export const BarStyle = {
  /** Black and amber stripes. */
  EmptyAmmo: -1,
  /** Green, amber or red. */
  Health: 0,
  /** The same with a golden border. */
  OwnHealth: 0.25,
  /** Gold. */
  Construction: 1,
  /** In the given colour. */
  Colored: 1.5,
} as const;

/** Bars and badges above units and buildings, which always face the camera. */
export class StatusBars {
  public readonly meshes: readonly THREE.Object3D[];
  private readonly bars = new InstancedAttributes(new THREE.PlaneGeometry(1, 1), MAX_BARS, {
    aWorldPos: 3,
    aBarMeta: 4,
    aBarColor: 3,
  });
  private readonly badges = new InstancedAttributes(new THREE.PlaneGeometry(1, 1), MAX_BADGES, {
    aWorldPos: 3,
    aOffsetSize: 3,
    aDigit: 1,
  });
  private readonly barMesh: THREE.Mesh;
  private readonly badgeMesh: THREE.Mesh;
  private readonly cameraAxes = new CameraAxisUniforms();
  private readonly opacity = { value: 1.0 };
  private readonly color = new THREE.Color();

  constructor() {
    const { uCamRight, uCamUp } = this.cameraAxes;
    const uniforms = { uCamRight, uCamUp, uOpacity: this.opacity };
    this.barMesh = createOverlayMesh(this.bars.geometry, 22, {
      uniforms,
      vertexShader: /* glsl */ `
        attribute vec3 aWorldPos;
        attribute vec4 aBarMeta; // x=ratio, y=worldW, z=worldH, w=mode (0=hp, 1=build, >=2 = garrison segment count)
        attribute vec3 aBarColor;
        uniform vec3 uCamRight;
        uniform vec3 uCamUp;
        varying vec2 vUv;
        varying float vRatio;
        varying float vMode;
        varying vec3 vCustomColor;
        varying vec2 vBarSize;
        void main() {
          vUv = uv;
          vRatio = clamp(aBarMeta.x, 0.0, 1.0);
          vMode = aBarMeta.w;
          vCustomColor = aBarColor;
          vBarSize = aBarMeta.yz;
          vec3 wp = aWorldPos
            + uCamRight * (position.x * aBarMeta.y)
            + uCamUp * (position.y * aBarMeta.z);
          gl_Position = projectionMatrix * viewMatrix * vec4(wp, 1.0);
        }
      `,
      fragmentShader: /* glsl */ `
        uniform float uOpacity;
        varying vec2 vUv;
        varying float vRatio;
        varying float vMode;
        varying vec3 vCustomColor;
        varying vec2 vBarSize;
        void main() {
          if (uOpacity <= 0.01) discard;
          // Uniform world-space 4-sided border thickness (identical on left/right/top/bottom regardless of aspect!)
          float borderW = clamp(vBarSize.y * 0.14, 0.032, 0.052);
          float bx = min(0.25, borderW / max(vBarSize.x, 0.001));
          float by = min(0.28, borderW / max(vBarSize.y, 0.001));
          bool inBorder = vUv.x < bx || vUv.x > 1.0 - bx || vUv.y < by || vUv.y > 1.0 - by;

          // Mode < -0.5: High-contrast Empty-Ammo Reload Warning Bar (uniform white border + diagonal amber/black stripes)
          if (vMode < -0.5) {
            if (inBorder) {
              gl_FragColor = vec4(1.0, 1.0, 1.0, 0.98 * uOpacity);
              return;
            }
            float stripe = step(0.5, fract((vUv.x * 5.0 + vUv.y * 1.2)));
            vec3 col = mix(vec3(0.08, 0.10, 0.14), vec3(1.0, 0.78, 0.12), stripe);
            gl_FragColor = vec4(col, 0.98 * uOpacity);
            return;
          }
          // Uniform dark crisp 4-sided border (subtle warm gold highlight rim when vMode ~ 0.25 = "your own unit" in multi-player teams)
          if (inBorder) {
            if (vMode > 0.12 && vMode < 0.4) {
              gl_FragColor = vec4(1.0, 0.86, 0.34, 0.98 * uOpacity);
            } else {
              gl_FragColor = vec4(0.04, 0.06, 0.10, 0.96 * uOpacity);
            }
            return;
          }
          float innerX = (vUv.x - bx) / max(1.0 - 2.0 * bx, 0.001);
          // Segmented occupancy / ammo pips when vMode >= 2.0 (value = segment count)
          if (vMode >= 2.0) {
            float segs = floor(vMode + 0.5);
            float innerWorldW = max(vBarSize.x - 2.0 * borderW, 0.001);
            float segWorldW = innerWorldW / segs;
            float divHalf = min(0.18, (borderW * 0.5) / max(segWorldW, 0.001));
            float segCoord = innerX * segs;
            float segStep = max(fwidth(segCoord), 1e-5);
            float segPx = 1.0 / segStep;
            // Fade out vertical dividers once each segment becomes narrow in screen pixels so zoomed-out bars never shimmer.
            float divFade = smoothstep(3.2, 5.5, segPx);
            float nearest = clamp(floor(segCoord + 0.5), 1.0, segs - 1.0);
            float distToDiv = abs(segCoord - nearest);
            float aa = segStep * 0.65;
            float divMask = (1.0 - smoothstep(divHalf - aa, divHalf + aa, distToDiv)) * divFade;
            float ratioAa = max(fwidth(innerX) * 0.5, 1e-4);
            float isEmpty = vRatio >= 0.999 ? 0.0 : (vRatio <= 0.001 ? 1.0 : smoothstep(vRatio - ratioAa, vRatio + ratioAa, innerX));
            vec4 fillCol = mix(
              vec4(vCustomColor, 0.99 * uOpacity),
              vec4(0.11, 0.15, 0.21, 0.88 * uOpacity),
              isEmpty
            );
            vec4 divCol = vec4(0.04, 0.06, 0.10, 0.96 * uOpacity);
            gl_FragColor = mix(fillCol, divCol, divMask);
            return;
          }
          if (innerX > vRatio) {
            gl_FragColor = vec4(0.12, 0.16, 0.22, 0.82 * uOpacity);
            return;
          }
          vec3 fillCol;
          if (vMode > 1.25 && vMode < 1.75) {
            // Custom-colored progress bar (Oil Derrick capture / Production unit training 0..100%)
            fillCol = vCustomColor;
          } else if (vMode > 0.5) {
            // Construction progress bar (gold)
            fillCol = vec3(0.95, 0.74, 0.24);
          } else {
            // HP color ramp: green -> amber -> crimson
            fillCol = vRatio > 0.55
              ? vec3(0.24, 0.88, 0.45)
              : (vRatio > 0.28 ? vec3(0.96, 0.72, 0.18) : vec3(0.95, 0.24, 0.24));
          }
          gl_FragColor = vec4(fillCol, 0.95 * uOpacity);
        }
      `,
    });
    this.badgeMesh = createOverlayMesh(this.badges.geometry, 23, {
      uniforms: { ...uniforms, uAtlas: { value: createBadgeAtlas() } },
      vertexShader: /* glsl */ `
        attribute vec3 aWorldPos;
        attribute vec3 aOffsetSize;
        attribute float aDigit;
        uniform vec3 uCamRight;
        uniform vec3 uCamUp;
        varying vec2 vUv;
        void main() {
          float d = clamp(floor(aDigit + 0.5), 0.0, ${BADGE_COUNT - 1}.0);
          vUv = vec2((d + uv.x) / ${BADGE_COUNT}.0, uv.y);
          vec3 wp = aWorldPos
            + uCamRight * (aOffsetSize.x + position.x * aOffsetSize.z)
            + uCamUp * (aOffsetSize.y + position.y * aOffsetSize.z);
          gl_Position = projectionMatrix * viewMatrix * vec4(wp, 1.0);
        }
      `,
      fragmentShader: /* glsl */ `
        uniform sampler2D uAtlas;
        uniform float uOpacity;
        varying vec2 vUv;
        void main() {
          if (uOpacity <= 0.01) discard;
          vec4 tex = texture2D(uAtlas, vUv);
          if (tex.a < 0.08) discard;
          gl_FragColor = vec4(tex.rgb, tex.a * uOpacity);
        }
      `,
    });
    this.meshes = [this.barMesh, this.badgeMesh];
  }

  public begin(): void {
    this.bars.begin();
    this.badges.begin();
  }

  /** `style` is one of `BarStyle`, or the number of parts. */
  public addBar(
    x: number,
    y: number,
    z: number,
    ratio: number,
    width: number,
    height: number,
    style: number,
    color = 0x52c4ff
  ): void {
    if (!this.bars.add()) return;
    this.color.setHex(color);
    this.bars.set('aWorldPos', x, y, z);
    this.bars.set('aBarMeta', ratio, width, height, style);
    this.bars.set('aBarColor', this.color.r, this.color.g, this.color.b);
  }

  /** `right` and `up` move the badge on the screen, away from the point in the world. */
  public addBadge(
    x: number,
    y: number,
    z: number,
    right: number,
    up: number,
    size: number,
    badge: Badge
  ): void {
    if (!this.badges.add()) return;
    this.badges.set('aWorldPos', x, y, z);
    this.badges.set('aOffsetSize', right, up, size);
    this.badges.set('aDigit', badge);
  }

  public flush(camera: THREE.Camera, opacity: number): void {
    this.opacity.value = opacity;
    const show = opacity > 0.01;
    this.barMesh.visible = show && this.bars.count > 0;
    this.badgeMesh.visible = show && this.badges.count > 0;
    if (!show) return;
    this.cameraAxes.update(camera);
    this.bars.flush();
    this.badges.flush();
  }
}

/** A mesh that shows on top of the world. */
function createOverlayMesh(
  geometry: THREE.BufferGeometry,
  renderOrder: number,
  shader: THREE.ShaderMaterialParameters
): THREE.Mesh {
  const mesh = new THREE.Mesh(
    geometry,
    new THREE.ShaderMaterial({ ...shader, transparent: true, depthTest: false, depthWrite: false })
  );
  mesh.frustumCulled = false;
  mesh.renderOrder = renderOrder;
  return mesh;
}
