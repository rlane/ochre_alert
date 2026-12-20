/**
 * Dynamic AI Bot Catalog & Active Bot Profile types matching `rts-ai::BotProfile::catalog_json()`
 * and `rts-ai::BotManager::active_profiles_json()`.
 */

export interface AiProfileInfo {
  id: string;
  display_name: string;
  tagline: string;
  round5_elo: number | null;
}

export interface ActiveBotProfileInfo {
  player_id: number;
  team_id: number;
  profile_id: string;
  display_name: string;
}

export const DEFAULT_AI_CATALOG: readonly AiProfileInfo[] = [
  {
    id: 'standard',
    display_name: 'Standard (Champ v3)',
    tagline: 'R5 #7 · Balanced Combined-Arms',
    round5_elo: 1340,
  },
  {
    id: 'opus_med',
    display_name: 'Opus Med',
    tagline: 'R5 #1 · Relentless Rush & Micro',
    round5_elo: 1905,
  },
  {
    id: 'sonnet_high',
    display_name: 'Sonnet High',
    tagline: 'R5 #2 · Macro & Scrap King',
    round5_elo: 1876,
  },
  {
    id: 'carbon_med',
    display_name: 'Carbon Med',
    tagline: 'R5 #3 · Fast Factory & Efficiency',
    round5_elo: 1848,
  },
  {
    id: 'helium_high',
    display_name: 'Helium High',
    tagline: 'R5 #4 · High-Scrap Armor Pressure',
    round5_elo: 1827,
  },
  {
    id: 'neon_high',
    display_name: 'Neon High',
    tagline: 'R5 #5 · Fast Armor Timing',
    round5_elo: 1671,
  },
  {
    id: 'hydrogen_high',
    display_name: 'Hydrogen High',
    tagline: 'R5 #6 · High-Tempo Skirmisher',
    round5_elo: 1457,
  },
  {
    id: 'baseline_v0',
    display_name: 'Baseline v0',
    tagline: 'R5 #8 · Beginner Anchor AI',
    round5_elo: 1000,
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
        out.push({
          id: p.id,
          display_name: p.display_name,
          tagline: typeof p.tagline === 'string' ? p.tagline : '',
          round5_elo: typeof p.round5_elo === 'number' ? p.round5_elo : null,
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
  return profile.tagline ? `${profile.display_name} — ${profile.tagline}` : profile.display_name;
}
