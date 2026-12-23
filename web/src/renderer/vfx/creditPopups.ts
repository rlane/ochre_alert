import * as THREE from 'three';
import { createCanvasTexture } from './canvasTexture';
import { Slots, advance, type Slot } from './slots';

const SECONDS = 1.55;
const MAX_CACHED_LABELS = 32;

interface CreditPopup extends Slot {
  x: number;
  y: number;
  z: number;
  sprite: THREE.Sprite;
}

/** Golden sums that rise where the player earns credits. */
export class CreditPopups {
  private readonly slots = new Slots<CreditPopup>(24, () => {
    const sprite = new THREE.Sprite(
      new THREE.SpriteMaterial({ transparent: true, depthTest: false, depthWrite: false })
    );
    sprite.visible = false;
    sprite.frustumCulled = false;
    sprite.renderOrder = 28;
    return { active: false, age: 0, maxAge: 0, x: 0, y: 0, z: 0, sprite };
  });
  private readonly labels = new Map<string, THREE.Texture>();

  public get meshes(): readonly THREE.Object3D[] {
    return this.slots.all.map((popup) => popup.sprite);
  }

  public spawn(x: number, y: number, z: number, amount: number): void {
    const rounded = Math.round(amount);
    if (rounded <= 0) return;
    const popup = this.slots.start(SECONDS);
    popup.x = x;
    popup.y = Math.max(0.4, y) + 1.8;
    popup.z = z;
    const { material } = popup.sprite;
    material.map = this.getLabel(`+$${rounded}`);
    material.needsUpdate = true;
  }

  public update(dt: number, frustumHalfH: number): void {
    const height = Math.max(1.15, Math.min(3.4, frustumHalfH * 0.052));
    for (const popup of this.slots.all) {
      const { sprite } = popup;
      sprite.visible = advance(popup, dt);
      if (!sprite.visible) continue;
      popup.y += dt * 2.15;
      const t = popup.age / popup.maxAge;
      const scale = height * (t < 0.12 ? 0.78 + (t / 0.12) * 0.28 : 1.0);
      sprite.material.opacity = t > 0.65 ? Math.max(0, 1.0 - (t - 0.65) / 0.35) : 1.0;
      sprite.position.set(popup.x, popup.y, popup.z);
      sprite.scale.set(scale * 3.0, scale, 1);
    }
  }

  public clear(): void {
    this.slots.clear();
    for (const { sprite } of this.slots.all) sprite.visible = false;
  }

  private getLabel(text: string): THREE.Texture {
    const cached = this.labels.get(text);
    if (cached) return cached;
    const texture = createCanvasTexture(192, 64, (ctx) => {
      ctx.font = '900 40px "JetBrains Mono", ui-monospace, monospace';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.lineJoin = 'round';
      ctx.lineWidth = 8;
      ctx.strokeStyle = 'rgba(8, 12, 18, 0.94)';
      ctx.strokeText(text, 96, 34);
      ctx.fillStyle = '#ffd43b';
      ctx.fillText(text, 96, 34);
    });
    this.labels.set(text, texture);
    if (this.labels.size > MAX_CACHED_LABELS) this.dropUnusedLabel(texture);
    return texture;
  }

  /** Frees the oldest label that no popup shows. */
  private dropUnusedLabel(keep: THREE.Texture): void {
    for (const [text, texture] of this.labels) {
      const isShown = this.slots.all.some((p) => p.active && p.sprite.material.map === texture);
      if (texture === keep || isShown) continue;
      texture.dispose();
      this.labels.delete(text);
      return;
    }
  }
}
