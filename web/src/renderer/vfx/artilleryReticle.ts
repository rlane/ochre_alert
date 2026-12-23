import * as THREE from 'three';
import {
  ARTILLERY_SHROUD_RADIUS,
  ARTILLERY_VISIBLE_RADIUS,
  FowState,
  SMOKE_SHROUD_RADIUS,
  SMOKE_VISIBLE_RADIUS,
} from '../../bridge/abi';
import { LineBuffer } from '../instancing';
import { createCanvasTexture } from './canvasTexture';

export interface ArtilleryTargetState {
  active: boolean;
  mode: 'artillery' | 'smoke';
  x: number;
  z: number;
  fowState: FowState;
}

/** How the reticle looks over ground that the player sees, has seen, or doesn't know. */
interface ReticleStyle {
  radius: number;
  color: number;
  discOpacity: number;
  label: THREE.Texture;
}

const RING_SEGMENTS = 64;
const LABEL_WIDTH = 512;
const LABEL_HEIGHT = 72;

/** Shows where a barrage would strike and how far it would scatter, while the player aims. */
export class ArtilleryReticle {
  public readonly mesh = new THREE.Group();
  private readonly lineMaterial = new THREE.LineBasicMaterial({
    transparent: true,
    opacity: 0.96,
    depthTest: false,
    depthWrite: false,
  });
  private readonly lines = new LineBuffer(RING_SEGMENTS + 16, this.lineMaterial, 26);
  private readonly discMaterial = new THREE.MeshBasicMaterial({
    side: THREE.DoubleSide,
    transparent: true,
    depthTest: false,
    depthWrite: false,
  });
  private readonly disc: THREE.Mesh;
  private readonly label: THREE.Sprite;
  private readonly styles: Record<ArtilleryTargetState['mode'], Record<FowState, ReticleStyle>>;

  constructor() {
    const discGeometry = new THREE.CircleGeometry(1.0, 56);
    discGeometry.rotateX(-Math.PI * 0.5);
    this.disc = new THREE.Mesh(discGeometry, this.discMaterial);
    this.disc.frustumCulled = false;
    this.disc.renderOrder = 25;

    const unexplored = {
      color: 0xff4444,
      discOpacity: 0.13,
      label: createLabel('UNEXPLORED', '#ff595e', '#26080a'),
    };
    this.styles = {
      artillery: {
        [FowState.Visible]: {
          radius: ARTILLERY_VISIBLE_RADIUS,
          color: 0xffc83d,
          discOpacity: 0.11,
          label: createLabel('HIGH ACCURACY', '#ffd43b', '#1b1406'),
        },
        [FowState.Shroud]: {
          radius: ARTILLERY_SHROUD_RADIUS,
          color: 0xff8c24,
          discOpacity: 0.07,
          label: createLabel('LOW ACCURACY — SHROUD', '#ff922b', '#221105'),
        },
        [FowState.Unexplored]: { ...unexplored, radius: ARTILLERY_VISIBLE_RADIUS },
      },
      smoke: {
        [FowState.Visible]: {
          radius: SMOKE_VISIBLE_RADIUS,
          color: 0x9be2ff,
          discOpacity: 0.11,
          label: createLabel('SMOKE — HIGH ACCURACY', '#9be2ff', '#091824'),
        },
        [FowState.Shroud]: {
          radius: SMOKE_SHROUD_RADIUS,
          color: 0x7cb3d9,
          discOpacity: 0.07,
          label: createLabel('SMOKE — LOW ACCURACY', '#7cb3d9', '#0b1622'),
        },
        [FowState.Unexplored]: { ...unexplored, radius: SMOKE_VISIBLE_RADIUS },
      },
    };

    this.label = new THREE.Sprite(
      new THREE.SpriteMaterial({
        map: this.styles.artillery[FowState.Visible].label,
        transparent: true,
        depthTest: false,
        depthWrite: false,
      })
    );
    this.label.frustumCulled = false;
    this.label.renderOrder = 27;
    this.mesh.add(this.disc, this.lines.mesh, this.label);
    this.mesh.visible = false;
  }

  public update(
    target: ArtilleryTargetState | undefined,
    frustumHalfH: number,
    sampleHeight: (x: number, z: number) => number
  ): void {
    this.mesh.visible = target?.active ?? false;
    if (!target?.active) return;
    const { x, z, fowState } = target;
    const style = this.styles[target.mode][fowState];

    this.lineMaterial.color.setHex(style.color);
    this.discMaterial.color.setHex(style.color);
    this.discMaterial.opacity = style.discOpacity;
    const y = Math.max(0.35, sampleHeight(x, z)) + 0.55;
    this.disc.position.set(x, y - 0.04, z);
    this.disc.scale.set(style.radius, 1, style.radius);
    this.drawLines(x, z, style.radius, fowState, sampleHeight);

    const height = Math.max(1.6, Math.min(8.5, frustumHalfH * 0.068));
    this.label.material.map = style.label;
    this.label.position.set(x, y + 1.8 + frustumHalfH * 0.04, z);
    this.label.scale.set(height * (LABEL_WIDTH / LABEL_HEIGHT), height, 1);
  }

  /** Everything is draped over the ground. */
  private drawLines(
    x: number,
    z: number,
    radius: number,
    fowState: FowState,
    sampleHeight: (x: number, z: number) => number
  ): void {
    this.lines.begin();
    const heightAt = (px: number, pz: number) => Math.max(0.35, sampleHeight(px, pz)) + 0.58;
    const addLine = (ax: number, az: number, bx: number, bz: number) => {
      this.lines.add(ax, heightAt(ax, az), az, bx, heightAt(bx, bz), bz);
    };

    // Dashed where the barrage would scatter more
    const step = fowState === FowState.Shroud ? 2 : 1;
    for (let i = 0; i < RING_SEGMENTS; i += step) {
      const a0 = (i * (Math.PI * 2)) / RING_SEGMENTS;
      const a1 = ((i + 1) * (Math.PI * 2)) / RING_SEGMENTS;
      addLine(
        x + Math.cos(a0) * radius,
        z + Math.sin(a0) * radius,
        x + Math.cos(a1) * radius,
        z + Math.sin(a1) * radius
      );
    }

    if (fowState === FowState.Unexplored) {
      const r = radius * 0.65;
      addLine(x - r, z - r, x + r, z + r);
      addLine(x - r, z + r, x + r, z - r);
    } else {
      const inner = Math.max(1.1, radius * 0.14);
      const outer = radius * 0.58;
      addLine(x - outer, z, x - inner, z);
      addLine(x + inner, z, x + outer, z);
      addLine(x, z - outer, x, z - inner);
      addLine(x, z + inner, x, z + outer);
      // Ticks across the ring
      const tick = Math.max(0.9, radius * 0.12);
      addLine(x - radius - tick, z, x - radius + tick * 0.5, z);
      addLine(x + radius - tick * 0.5, z, x + radius + tick, z);
      addLine(x, z - radius - tick, x, z - radius + tick * 0.5);
      addLine(x, z + radius - tick * 0.5, x, z + radius + tick);
    }
    this.lines.flush();
  }
}

function createLabel(text: string, color: string, background: string): THREE.Texture {
  return createCanvasTexture(LABEL_WIDTH, LABEL_HEIGHT, (ctx) => {
    ctx.font = '800 30px "JetBrains Mono", ui-monospace, monospace';
    const width = Math.min(476, Math.ceil(ctx.measureText(text).width) + 34);
    const height = 52;
    const left = (LABEL_WIDTH - width) * 0.5;
    const top = 10;

    ctx.fillStyle = background;
    ctx.globalAlpha = 0.88;
    ctx.fillRect(left, top, width, height);
    ctx.globalAlpha = 1.0;
    ctx.strokeStyle = color;
    ctx.lineWidth = 3;
    ctx.strokeRect(left + 1.5, top + 1.5, width - 3, height - 3);

    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillStyle = color;
    ctx.fillText(text, LABEL_WIDTH * 0.5, LABEL_HEIGHT * 0.5 + 1);
  });
}
