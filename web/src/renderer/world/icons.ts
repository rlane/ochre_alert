import * as THREE from 'three';
import { MAX_BUILDINGS, MAX_UNITS } from '../../bridge/abi';
import { ATLAS_GRID, createTacticalIconAtlas, IconIndex } from '../iconAtlas';
import { CameraAxisUniforms, InstancedAttributes } from '../instancing';
import { SELECTION_COLOR } from '../palette';

const MAX_ICONS = MAX_UNITS + MAX_BUILDINGS + 1024;

/** The icons that replace units and buildings when zoomed out. */
export class IconLayer {
  public readonly mesh: THREE.Mesh;
  private readonly icons = new InstancedAttributes(new THREE.PlaneGeometry(1, 1), MAX_ICONS, {
    aWorldPos: 3,
    aColor: 3,
    /** Icon, size, opacity. */
    aMeta: 3,
  });
  private readonly cameraAxes = new CameraAxisUniforms();
  private readonly opacity = { value: 0 };

  constructor() {
    const material = new THREE.ShaderMaterial({
      uniforms: {
        uAtlas: { value: createTacticalIconAtlas() },
        uGrid: { value: ATLAS_GRID },
        uOpacity: this.opacity,
        uCamRight: this.cameraAxes.uCamRight,
        uCamUp: this.cameraAxes.uCamUp,
      },
      vertexShader: /* glsl */ `
        attribute vec3 aWorldPos;
        attribute vec3 aColor;
        attribute vec3 aMeta;

        uniform float uGrid;
        uniform vec3 uCamRight;
        uniform vec3 uCamUp;

        varying vec2 vUv;
        varying vec3 vColor;
        varying float vAlpha;

        void main() {
          float idx = floor(aMeta.x + 0.5);
          float col = mod(idx, uGrid);
          float row = floor(idx / uGrid);
          float cell = 1.0 / uGrid;

          vUv = vec2(
            (col + uv.x) * cell,
            1.0 - (row + 1.0 - uv.y) * cell
          );
          vColor = aColor;
          vAlpha = aMeta.z;

          vec3 worldPos = aWorldPos
            + uCamRight * (position.x * aMeta.y)
            + uCamUp * (position.y * aMeta.y);
          gl_Position = projectionMatrix * viewMatrix * vec4(worldPos, 1.0);
        }
      `,
      fragmentShader: /* glsl */ `
        uniform sampler2D uAtlas;
        uniform float uOpacity;

        varying vec2 vUv;
        varying vec3 vColor;
        varying float vAlpha;

        void main() {
          vec4 tex = texture2D(uAtlas, vUv);
          if (tex.a < 0.08) discard;
          vec3 rgb = tex.rgb * vColor;
          gl_FragColor = vec4(rgb, tex.a * uOpacity * vAlpha);
        }
      `,
      transparent: true,
      depthTest: false,
      depthWrite: false,
    });
    this.mesh = new THREE.Mesh(this.icons.geometry, material);
    this.mesh.frustumCulled = false;
    this.mesh.renderOrder = 20;
  }

  public begin(): void {
    this.icons.begin();
  }

  public add(
    icon: IconIndex,
    x: number,
    y: number,
    z: number,
    size: number,
    color: THREE.Color,
    opacity = 1
  ): void {
    if (!this.icons.add()) return;
    this.icons.set('aWorldPos', x, y, z);
    this.icons.set('aColor', color.r, color.g, color.b);
    this.icons.set('aMeta', icon, size, opacity);
  }

  /** The frame around the icon of something that is selected. */
  public addBracket(x: number, y: number, z: number, size: number, color = SELECTION_COLOR): void {
    this.add(IconIndex.SelectionBracket, x, y, z, size, color);
  }

  /** `opacity` is that of all icons. */
  public flush(camera: THREE.Camera, opacity: number): void {
    this.opacity.value = opacity;
    this.mesh.visible = this.icons.count > 0;
    this.cameraAxes.update(camera);
    this.icons.flush();
  }
}
