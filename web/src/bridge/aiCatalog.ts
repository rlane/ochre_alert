/**
 * Dynamic AI Bot Catalog & Active Bot Profile types matching `rts-ai::BotProfile::catalog_json()`
 * and `rts-ai::BotManager::active_profiles_json()`.
 */

import { AI_INCOME_MULTIPLIERS } from './generated/balance';

export interface AiProfileInfo {
  id: string;
  display_name: string;
  tagline: string;
  elo?: number | null;
  round5_elo: number | null;
  tournament_round?: string;
}

export interface ActiveBotProfileInfo {
  player_id: number;
  team_id: number;
  profile_id: string;
  display_name: string;
}

export interface AiDifficultyTier {
  readonly value: number;
  readonly name: string;
  readonly label: string;
  readonly incomeMultiplier: number;
}

export const DEFAULT_AI_PROFILE_ID = 'neon_high';
export const DEFAULT_AI_DIFFICULTY = 1;

export const AI_DIFFICULTY_TIERS: readonly AiDifficultyTier[] = [
  aiTier(0, 'Easy'),
  aiTier(1, 'Normal'),
  aiTier(2, 'Hard'),
  aiTier(3, 'Brutal'),
];

function aiTier(value: number, name: string): AiDifficultyTier {
  const incomeMultiplier = AI_INCOME_MULTIPLIERS[value];
  const label = `${name} (${Math.round(incomeMultiplier * 100)}% AI income)`;
  return { value, name, label, incomeMultiplier };
}

export function clampAiDifficulty(difficulty?: number): number {
  if (typeof difficulty !== 'number' || !Number.isFinite(difficulty)) {
    return DEFAULT_AI_DIFFICULTY;
  }
  const n = Math.round(difficulty);
  return n >= 0 && n <= 3 ? n : DEFAULT_AI_DIFFICULTY;
}

export function aiIncomeMultiplierForDifficulty(difficulty?: number): number {
  const tier = AI_DIFFICULTY_TIERS[clampAiDifficulty(difficulty)];
  return tier ? tier.incomeMultiplier : 1.0;
}

export function formatAiDifficultyLabel(difficulty?: number): string {
  const tier = AI_DIFFICULTY_TIERS[clampAiDifficulty(difficulty)];
  return tier ? tier.label : AI_DIFFICULTY_TIERS[DEFAULT_AI_DIFFICULTY].label;
}

export const DEFAULT_AI_CATALOG: readonly AiProfileInfo[] = [
  {
    id: 'neon_high',
    display_name: 'Neon High',
    tagline: 'R6 #1 · 84% Sweep · Fast Armor & Derricks',
    elo: 2159,
    round5_elo: 2159,
    tournament_round: 'R6',
  },
  {
    id: 'opus_med',
    display_name: 'Opus Med',
    tagline: 'R6 #2 · High-APM Scrap & Relentless Micro',
    elo: 1961,
    round5_elo: 1961,
    tournament_round: 'R6',
  },
  {
    id: 'sonnet_high',
    display_name: 'Sonnet High',
    tagline: 'R6 #3 · Tactical Combined-Arms & Derricks',
    elo: 1953,
    round5_elo: 1953,
    tournament_round: 'R6',
  },
  {
    id: 'carbon_med',
    display_name: 'Carbon Med',
    tagline: 'R6 #5 · Fast Factory & Heavy Scrap Eco',
    elo: 1845,
    round5_elo: 1845,
    tournament_round: 'R6',
  },
  {
    id: 'helium_high',
    display_name: 'Helium High',
    tagline: 'R5 #4 · High-Scrap Armor Pressure',
    elo: 1827,
    round5_elo: 1827,
    tournament_round: 'R5',
  },
  {
    id: 'hydrogen_high',
    display_name: 'Hydrogen High',
    tagline: 'R5 #6 · High-Tempo Skirmisher',
    elo: 1457,
    round5_elo: 1457,
    tournament_round: 'R5',
  },
  {
    id: 'standard',
    display_name: 'Standard (Champ v3)',
    tagline: 'R6 #6 · Balanced Combined-Arms',
    elo: 1456,
    round5_elo: 1456,
    tournament_round: 'R6',
  },
  {
    id: 'baseline_v0',
    display_name: 'Baseline v0',
    tagline: 'Beginner Anchor AI',
    elo: 1000,
    round5_elo: 1000,
    tournament_round: 'Anchor',
  },
];

export function parseAiCatalogJson(json?: string): AiProfileInfo[] {
  if (!json) return [...DEFAULT_AI_CATALOG];
  try {
    const parsed = JSON.parse(json) as unknown;
    if (!Array.isArray(parsed) || parsed.length === 0) return [...DEFAULT_AI_CATALOG];
    const out: AiProfileInfo[] = [];
    for (const item of parsed) {
      if (
        item &&
        typeof item === 'object' &&
        typeof (item as AiProfileInfo).id === 'string' &&
        typeof (item as AiProfileInfo).display_name === 'string'
      ) {
        const p = item as AiProfileInfo;
        const eloVal =
          typeof p.elo === 'number'
            ? p.elo
            : typeof p.round5_elo === 'number'
              ? p.round5_elo
              : null;
        out.push({
          id: p.id,
          display_name: p.display_name,
          tagline: typeof p.tagline === 'string' ? p.tagline : '',
          elo: eloVal,
          round5_elo: typeof p.round5_elo === 'number' ? p.round5_elo : eloVal,
          ...(typeof p.tournament_round === 'string'
            ? { tournament_round: p.tournament_round }
            : {}),
        });
      }
    }
    return out.length > 0 ? out : [...DEFAULT_AI_CATALOG];
  } catch {
    return [...DEFAULT_AI_CATALOG];
  }
}

export function parseActiveBotProfilesJson(json?: string): ActiveBotProfileInfo[] {
  if (!json) return [];
  try {
    const parsed = JSON.parse(json) as unknown;
    if (!Array.isArray(parsed)) return [];
    const out: ActiveBotProfileInfo[] = [];
    for (const item of parsed) {
      if (
        item &&
        typeof item === 'object' &&
        typeof (item as ActiveBotProfileInfo).player_id === 'number' &&
        typeof (item as ActiveBotProfileInfo).profile_id === 'string'
      ) {
        const b = item as ActiveBotProfileInfo;
        out.push({
          player_id: b.player_id,
          team_id: typeof b.team_id === 'number' ? b.team_id : 0,
          profile_id: b.profile_id,
          display_name: typeof b.display_name === 'string' ? b.display_name : b.profile_id,
        });
      }
    }
    return out;
  } catch {
    return [];
  }
}

export function formatAiOptionLabel(profile: AiProfileInfo): string {
  const elo = profile.elo ?? profile.round5_elo;
  const eloTag = typeof elo === 'number' ? ` (${elo} Elo)` : '';
  return profile.tagline
    ? `${profile.display_name}${eloTag} — ${profile.tagline}`
    : `${profile.display_name}${eloTag}`;
}
