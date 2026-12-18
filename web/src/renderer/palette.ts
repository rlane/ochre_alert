import * as THREE from 'three';

/**
 * Red Alert 2-inspired vibrant industrial palette & 32-player team colors.
 * Team 0 = Allied Cobalt/Cyan blues (players 0..15)
 * Team 1 = Crimson/Vermilion reds (players 16..31)
 * Neutral = Warm European concrete/stucco
 */

const TEAM0_HEX = [
  0x2488ff, 0x3ba4ff, 0x1a6be0, 0x2ec4e6,
  0x4f94ff, 0x1e88e5, 0x00a8e8, 0x5c85ff,
  0x2979ff, 0x00b4d8, 0x3a86ff, 0x4895ef,
  0x1d70b8, 0x38b6ff, 0x2b6cb0, 0x5390d9,
];

const TEAM1_HEX = [
  0xe63946, 0xff4d4d, 0xd62828, 0xff6b35,
  0xf25c54, 0xc92a2a, 0xff595e, 0xe85d04,
  0xef233c, 0xd90429, 0xf94144, 0xf3722c,
  0xe03131, 0xff477e, 0xd00000, 0xe5383b,
];

export const TEAM0_PRIMARY = new THREE.Color(0x2890ff);
export const TEAM1_PRIMARY = new THREE.Color(0xf03e3e);
export const NEUTRAL_COLOR = new THREE.Color(0xd8cfc2);
export const SELECTION_COLOR = new THREE.Color(0x4ef28e);
export const SCRAP_COLOR = new THREE.Color(0xd99b38);
export const SANDBAG_COLOR = new THREE.Color(0xc7ad7f);
export const AMMO_LOADED_COLOR = new THREE.Color(0xffb703);
export const AMMO_EMPTY_COLOR = new THREE.Color(0x4a5568);

const TEAM0_COLORS: THREE.Color[] = TEAM0_HEX.map((hex) => new THREE.Color(hex));
const TEAM1_COLORS: THREE.Color[] = TEAM1_HEX.map((hex) => new THREE.Color(hex));

export function getTeamColor(teamId: number, ownerId: number, out: THREE.Color): THREE.Color {
  if (teamId === 255) {
    return out.copy(NEUTRAL_COLOR);
  }
  const shadeIdx = ownerId & 15;
  if (teamId === 0) {
    return out.copy(TEAM0_COLORS[shadeIdx]);
  }
  if (teamId === 1) {
    return out.copy(TEAM1_COLORS[shadeIdx]);
  }
  return out.copy(teamId % 2 === 0 ? TEAM0_COLORS[shadeIdx] : TEAM1_COLORS[shadeIdx]);
}

export function getIconTeamColor(teamId: number, out: THREE.Color): THREE.Color {
  if (teamId === 255) return out.setHex(0xdfd3bf);
  return out.setHex(teamId === 0 ? 0x3ba8ff : 0xff4c4c);
}
