import * as THREE from 'three';
import { IconIndex } from '../iconAtlas';
import type { WorldContext } from './frame';

const ARTILLERY_COLOR = new THREE.Color(0xff5a2a);
const SMOKE_COLOR = new THREE.Color(0x9be2ff);
const SIZE = 1.55;
/** After this part of its time, the icon fades out. */
const FADE_START = 0.88;

/** Shows where artillery and smoke will come down when zoomed out. */
export function drawStrikeIcons({ sim, frame, vfx, icons }: WorldContext): void {
  for (const { active, age, maxAge, isSmoke, x, z } of vfx.flares.all) {
    if (!active) continue;
    const t = age / Math.max(0.1, maxAge);
    const opacity = t > FADE_START ? Math.max(0.12, 1 - (t - FADE_START) / 0.12) : 1;
    const y = Math.max(0.35, sim.sampleHeight(x, z)) + 3.8;
    const color = isSmoke ? SMOKE_COLOR : ARTILLERY_COLOR;
    icons.add(IconIndex.ArtilleryCrosshair, x, y, z, frame.iconScale * SIZE, color, opacity);
  }
}
