/**
 * 2-word Commander Petname generator + `localStorage` persistence (`ochre_alert_commander_name`),
 * plus clean Game Server host-to-WebSocket URL resolution (defaulting to port 8080, zero `ws://` required).
 */

export const COMMANDER_NAME_STORAGE_KEY = 'ochre_alert_commander_name';
export const DEFAULT_GAME_SERVER_HOST = '127.0.0.1';
export const DEFAULT_GAME_SERVER_PORT = 8080;

const ADJECTIVES = [
  'Amber',
  'Ash',
  'Bold',
  'Brass',
  'Brave',
  'Bronze',
  'Cinder',
  'Cobalt',
  'Copper',
  'Crisp',
  'Dusk',
  'Ember',
  'Flint',
  'Frost',
  'Gilded',
  'Granite',
  'Iron',
  'Jade',
  'Keen',
  'Noble',
  'Ochre',
  'Onyx',
  'Quartz',
  'Rapid',
  'Rust',
  'Sable',
  'Silver',
  'Slate',
  'Solar',
  'Steel',
  'Storm',
  'Swift',
] as const;

const NOUNS = [
  'Badger',
  'Bear',
  'Bison',
  'Bobcat',
  'Cobra',
  'Condor',
  'Cougar',
  'Coyote',
  'Crane',
  'Eagle',
  'Falcon',
  'Ferret',
  'Fox',
  'Gopher',
  'Hawk',
  'Heron',
  'Hound',
  'Jackal',
  'Jaguar',
  'Kestrel',
  'Lynx',
  'Marten',
  'Moose',
  'Osprey',
  'Otter',
  'Panther',
  'Puma',
  'Raven',
  'Stag',
  'Tiger',
  'Viper',
  'Wolf',
] as const;

export function generatePetname(): string {
  const adj = ADJECTIVES[Math.floor(Math.random() * ADJECTIVES.length)];
  const noun = NOUNS[Math.floor(Math.random() * NOUNS.length)];
  return `${adj}${noun}`;
}

export function loadCommanderName(): string {
  try {
    const saved = window.localStorage.getItem(COMMANDER_NAME_STORAGE_KEY);
    if (saved && saved.trim().length > 0) {
      return saved.trim().slice(0, 24);
    }
  } catch {
    // Ignore restricted storage environments
  }
  const fresh = generatePetname();
  saveCommanderName(fresh);
  return fresh;
}

export function saveCommanderName(raw: string): string {
  const cleaned = raw.trim().slice(0, 24) || generatePetname();
  try {
    window.localStorage.setItem(COMMANDER_NAME_STORAGE_KEY, cleaned);
  } catch {
    // Ignore restricted storage environments
  }
  return cleaned;
}

/**
 * Resolves a plain game server address (e.g. `127.0.0.1`, `127.0.0.1:9001`, `play.example.com`)
 * into a WebSocket endpoint, defaulting to port `8080` and using `wss://` on HTTPS pages.
 */
export function resolveGameServerUrl(rawInput: string): string {
  let trimmed = rawInput.trim();
  if (!trimmed) {
    trimmed = DEFAULT_GAME_SERVER_HOST;
  }

  let scheme: 'ws://' | 'wss://' =
    typeof window !== 'undefined' && window.location?.protocol === 'https:' ? 'wss://' : 'ws://';

  if (/^wss:\/\//i.test(trimmed)) {
    scheme = 'wss://';
    trimmed = trimmed.slice(6);
  } else if (/^https:\/\//i.test(trimmed)) {
    scheme = 'wss://';
    trimmed = trimmed.slice(8);
  } else if (/^ws:\/\//i.test(trimmed)) {
    scheme = 'ws://';
    trimmed = trimmed.slice(5);
  } else if (/^http:\/\//i.test(trimmed)) {
    scheme = 'ws://';
    trimmed = trimmed.slice(7);
  }

  const slashIdx = trimmed.indexOf('/');
  const hostPort = (slashIdx === -1 ? trimmed : trimmed.slice(0, slashIdx)) || DEFAULT_GAME_SERVER_HOST;
  const path = slashIdx === -1 ? '' : trimmed.slice(slashIdx);

  // Detect explicit :port (supporting IPv6 brackets like [::1]:8080)
  let hasPort = false;
  if (hostPort.startsWith('[')) {
    const closeBracket = hostPort.indexOf(']');
    hasPort = closeBracket !== -1 && hostPort.indexOf(':', closeBracket) !== -1;
  } else {
    hasPort = hostPort.includes(':');
  }

  const fullHost = hasPort ? hostPort : `${hostPort}:${DEFAULT_GAME_SERVER_PORT}`;
  return `${scheme}${fullHost}${path}`;
}
