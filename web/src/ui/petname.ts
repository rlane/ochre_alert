/**
 * 2-word Commander Petname generator + `localStorage` persistence (`ochre_alert_commander_name`).
 */

export const COMMANDER_NAME_STORAGE_KEY = 'ochre_alert_commander_name';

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
