import * as THREE from 'three';

/**
 * Red Alert 2-inspired vibrant industrial palette & 32-player team colors.
 * Crisp 4-team primary distinction (8v8v8v8 & 4v4v4v4):
 *   Team 0 = Allied Cobalt Blue
 *   Team 1 = Crimson Red
 *   Team 2 = Ochre Gold / Amber
 *   Team 3 = Emerald / Jade Green
 *   Teams 4..7 = Violet, Cyan-Teal, Magenta, Burnt Orange
 *   Neutral (255) = Warm European concrete/stucco
 */

const TEAM_PALETTES_HEX: readonly (readonly number[])[] = [
  // Team 0: Cobalt / Allied Blue
  [
    0x2488ff, 0x3ba4ff, 0x1a6be0, 0x4f94ff,
    0x1e88e5, 0x2979ff, 0x3a86ff, 0x5c85ff,
  ],
  // Team 1: Crimson / Vermilion Red
  [
    0xe63946, 0xff4d4d, 0xd62828, 0xf25c54,
    0xc92a2a, 0xff595e, 0xef233c, 0xe5383b,
  ],
  // Team 2: Bright Ochre Yellow-Gold (cleanly separated from Crimson Red)
  [
    0xf4c430, 0xffd43b, 0xecc928, 0xffe052,
    0xe5b81a, 0xffcf2e, 0xf7d147, 0xffdc4a,
  ],
  // Team 3: Emerald / Jade Green
  [
    0x12b886, 0x20c997, 0x0ca678, 0x38d9a9,
    0x099268, 0x2ee6a6, 0x15aabf, 0x18c98e,
  ],
  // Team 4: Royal Violet
  [0x845ef7, 0x9775fa, 0x7048e8, 0xb197fc, 0x7950f2, 0x6741d9, 0x845ef7, 0x9775fa],
  // Team 5: Ice Cyan
  [0x00b4d8, 0x48cae4, 0x0096c7, 0x90e0ef, 0x00a8e8, 0x38b6ff, 0x00b4d8, 0x48cae4],
  // Team 6: Hot Magenta
  [0xe64980, 0xf06595, 0xd6336c, 0xf783ac, 0xc2255c, 0xff477e, 0xe64980, 0xf06595],
  // Team 7: Burnt Orange
  [0xf76707, 0xff7b29, 0xe8590c, 0xff922b, 0xd9480f, 0xfd7e14, 0xf76707, 0xff7b29],
];

const TEAM_ICON_HEX: readonly number[] = [
  0x3ba8ff, // Team 0: Bright Allied Blue
  0xff4c4c, // Team 1: Bright Crimson Red
  0xffd43b, // Team 2: Bright Ochre Yellow-Gold
  0x2ee6a6, // Team 3: Bright Emerald Green
  0xb185ff, // Team 4: Violet
  0x48e5ff, // Team 5: Cyan
  0xff66a3, // Team 6: Magenta
  0xff8833, // Team 7: Orange
];

const TEAM_COLORS: THREE.Color[][] = TEAM_PALETTES_HEX.map((arr) =>
  arr.map((hex) => new THREE.Color(hex))
);

export const TEAM0_PRIMARY = new THREE.Color(0x2890ff);
export const TEAM1_PRIMARY = new THREE.Color(0xf03e3e);
export const NEUTRAL_COLOR = new THREE.Color(0xd8cfc2);
export const SELECTION_COLOR = new THREE.Color(0x4ef28e);
export const SCRAP_COLOR = new THREE.Color(0xd99b38);
export const SANDBAG_COLOR = new THREE.Color(0xc7ad7f);
export const AMMO_LOADED_COLOR = new THREE.Color(0xffc300);
export const AMMO_EMPTY_COLOR = new THREE.Color(0xff2e2e);

export function getTeamColor(teamId: number, ownerId: number, out: THREE.Color): THREE.Color {
  if (teamId === 255) {
    return out.copy(NEUTRAL_COLOR);
  }
  const palette = TEAM_COLORS[teamId % TEAM_COLORS.length];
  return out.copy(palette[ownerId & 7]);
}

export function getIconTeamColor(teamId: number, out: THREE.Color): THREE.Color {
  if (teamId === 255) return out.setHex(0xdfd3bf);
  return out.setHex(TEAM_ICON_HEX[teamId % TEAM_ICON_HEX.length]);
}

export function getTeamPrimaryHex(teamId: number): number {
  if (teamId === 255) return 0xdfd3bf;
  return TEAM_ICON_HEX[teamId % TEAM_ICON_HEX.length];
}
