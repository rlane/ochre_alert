import * as THREE from 'three';
import { createCanvasTexture } from './canvasTexture';

/** Badges from 1 to 9 show the number of a control group. */
export type Badge = number;
export const BADGE_HOLD_FIRE: Badge = 10;
export const BADGE_LOF_BLOCKED: Badge = 11;
export const BADGE_SUPPRESSED: Badge = 12;
/** Including 0, which is not used. */
export const BADGE_COUNT = 13;

/** All badges side by side. */
export function createBadgeAtlas(): THREE.CanvasTexture {
  const cell = 64;
  const texture = createCanvasTexture(cell * BADGE_COUNT, cell, (ctx) => {
    const drawRoundedBg = (ox: number, fill: string, stroke: string) => {
      const pad = 5;
      const w = cell - pad * 2;
      const r = 10;
      ctx.beginPath();
      ctx.moveTo(ox + pad + r, pad);
      ctx.lineTo(ox + pad + w - r, pad);
      ctx.quadraticCurveTo(ox + pad + w, pad, ox + pad + w, pad + r);
      ctx.lineTo(ox + pad + w, pad + w - r);
      ctx.quadraticCurveTo(ox + pad + w, pad + w, ox + pad + w - r, pad + w);
      ctx.lineTo(ox + pad + r, pad + w);
      ctx.quadraticCurveTo(ox + pad, pad + w, ox + pad, pad + w - r);
      ctx.lineTo(ox + pad, pad + r);
      ctx.quadraticCurveTo(ox + pad, pad, ox + pad + r, pad);
      ctx.closePath();
      ctx.fillStyle = fill;
      ctx.fill();
      ctx.lineWidth = 4.5;
      ctx.strokeStyle = stroke;
      ctx.stroke();
    };

    for (let d = 0; d < 10; d++) {
      const ox = d * cell;
      ctx.save();
      drawRoundedBg(ox, '#0b121c', '#ffd43b');
      ctx.fillStyle = '#ffffff';
      ctx.font = '900 38px "JetBrains Mono", ui-monospace, monospace';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(String(d), ox + cell * 0.5, cell * 0.52);
      ctx.restore();
    }

    // Cell 10: Infantry Hold-Fire / Ambush indicator (muted amber cease-fire reticle pip)
    {
      const ox = BADGE_HOLD_FIRE * cell;
      const cx = ox + cell * 0.5;
      const cy = cell * 0.5;
      ctx.save();
      ctx.beginPath();
      ctx.arc(cx, cy, 22, 0, Math.PI * 2);
      ctx.fillStyle = 'rgba(13, 19, 28, 0.94)';
      ctx.fill();
      ctx.lineWidth = 4.5;
      ctx.strokeStyle = '#e5a93c';
      ctx.stroke();

      // Inner muted-amber cease-fire dot + crisp diagonal bar
      ctx.beginPath();
      ctx.arc(cx, cy, 7.5, 0, Math.PI * 2);
      ctx.fillStyle = '#e5a93c';
      ctx.fill();

      ctx.beginPath();
      ctx.moveTo(cx - 13, cy + 13);
      ctx.lineTo(cx + 13, cy - 13);
      ctx.lineWidth = 5;
      ctx.lineCap = 'round';
      ctx.strokeStyle = '#ffe3a3';
      ctx.stroke();
      ctx.restore();
    }

    // Cell 11: LOF-Blocked friendly-fire safety amber warning badge
    {
      const ox = BADGE_LOF_BLOCKED * cell;
      const cx = ox + cell * 0.5;
      const cy = cell * 0.5;
      ctx.save();
      drawRoundedBg(ox, 'rgba(32, 22, 6, 0.95)', '#ffb703');

      // Crisp amber prohibited-fire ring + diagonal slash
      ctx.beginPath();
      ctx.arc(cx, cy, 15, 0, Math.PI * 2);
      ctx.lineWidth = 4.5;
      ctx.strokeStyle = '#ffb703';
      ctx.stroke();

      ctx.beginPath();
      ctx.moveTo(cx - 10.5, cy - 10.5);
      ctx.lineTo(cx + 10.5, cy + 10.5);
      ctx.lineWidth = 4.5;
      ctx.lineCap = 'round';
      ctx.strokeStyle = '#ffd166';
      ctx.stroke();
      ctx.restore();
    }

    // Cell 12: Subtle heavy-suppression downward chevron pip (muted orange-red, zero clutter)
    {
      const ox = BADGE_SUPPRESSED * cell;
      const cx = ox + cell * 0.5;
      const cy = cell * 0.5;
      ctx.save();
      ctx.beginPath();
      ctx.arc(cx, cy, 22, 0, Math.PI * 2);
      ctx.fillStyle = 'rgba(24, 14, 12, 0.92)';
      ctx.fill();
      ctx.lineWidth = 4;
      ctx.strokeStyle = '#d9643a';
      ctx.stroke();

      // Crisp muted orange-red double downward chevron
      ctx.lineWidth = 4.5;
      ctx.lineCap = 'round';
      ctx.lineJoin = 'round';
      ctx.strokeStyle = '#f28b5b';
      ctx.beginPath();
      ctx.moveTo(cx - 11, cy - 9);
      ctx.lineTo(cx, cy + 1);
      ctx.lineTo(cx + 11, cy - 9);
      ctx.stroke();

      ctx.beginPath();
      ctx.moveTo(cx - 11, cy + 3);
      ctx.lineTo(cx, cy + 13);
      ctx.lineTo(cx + 11, cy + 3);
      ctx.stroke();
      ctx.restore();
    }
  });
  texture.generateMipmaps = true;
  texture.minFilter = THREE.LinearMipmapLinearFilter;
  return texture;
}
