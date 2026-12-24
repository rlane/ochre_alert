/**
 * Dynamic AI Bot Catalog & Active Bot Profile types matching `rts-ai::BotProfile::catalog_json()`
 * and `rts-ai::BotManager::active_profiles_json()`.
 */

import { AI_CATALOG } from './generated/aiCatalog';
import { AI_INCOME_MULTIPLIERS } from './generated/balance';

export interface AiProfileInfo {
  id: string;
  display_name: string;
  tagline: string;
  elo: number;
}

/** One line of what an AI player thinks. Mirrors `BotThought` in `rts-ai`. */
export interface BotThought {
  playerId: number;
  teamId: number;
  name: string;
  tick: number;
  /** Its plan or situation just changed, as opposed to an idle musing. */
  isShift: boolean;
  text: string;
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

/** The highest ranked bot. */
export const DEFAULT_AI_PROFILE_ID = AI_CATALOG[0].id;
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

export function formatAiDifficultyLabel(difficulty?: number): string {
  const tier = AI_DIFFICULTY_TIERS[clampAiDifficulty(difficulty)];
  return tier ? tier.label : AI_DIFFICULTY_TIERS[DEFAULT_AI_DIFFICULTY].label;
}

/** Used until the simulation has loaded, which has its own copy. */
export const DEFAULT_AI_CATALOG = AI_CATALOG;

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
        typeof (item as AiProfileInfo).display_name === 'string' &&
        typeof (item as AiProfileInfo).elo === 'number'
      ) {
        const p = item as AiProfileInfo;
        out.push({
          id: p.id,
          display_name: p.display_name,
          tagline: typeof p.tagline === 'string' ? p.tagline : '',
          elo: p.elo,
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
  return `${profile.display_name} (${profile.elo} Elo) — ${profile.tagline}`;
}
