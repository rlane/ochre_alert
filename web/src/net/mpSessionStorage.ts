/**
 * Persistent `localStorage` storage for active multiplayer match sessions, enabling
 * seamless browser-refresh / tab-reopen Rejoin alongside in-game transient auto-reconnect.
 */

import { normalizeServerHost } from './serverUrl';

export { normalizeServerHost };

export const MP_SESSION_STORAGE_KEY = 'ochre_alert_mp_session';

export interface SavedMultiplayerSession {
  serverHost: string;
  matchId: number;
  matchName: string;
  reconnectToken: string;
  playerId: number;
  teamId: number;
  commanderName: string;
  isSpectator?: boolean;
  /** The build that played the match. No other build can go back to it. */
  build?: string;
  savedAt: number;
}

export function loadSavedMpSession(): SavedMultiplayerSession | null {
  try {
    const raw = window.localStorage.getItem(MP_SESSION_STORAGE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<SavedMultiplayerSession> | null;
    if (!parsed || typeof parsed !== 'object') return null;
    const matchId = Number(parsed.matchId);
    const token = typeof parsed.reconnectToken === 'string' ? parsed.reconnectToken.trim() : '';
    if (
      !Number.isFinite(matchId) ||
      matchId <= 0 ||
      token.length === 0 ||
      token === '0' ||
      !/^\d+$/.test(token)
    ) {
      return null;
    }
    return {
      serverHost: normalizeServerHost(parsed.serverHost),
      matchId: Math.floor(matchId),
      matchName:
        typeof parsed.matchName === 'string' && parsed.matchName.trim()
          ? parsed.matchName.trim()
          : `Match #${Math.floor(matchId)}`,
      reconnectToken: token,
      playerId: typeof parsed.playerId === 'number' ? parsed.playerId : 0,
      teamId: typeof parsed.teamId === 'number' ? parsed.teamId : 0,
      commanderName:
        typeof parsed.commanderName === 'string' && parsed.commanderName.trim()
          ? parsed.commanderName.trim()
          : 'Commander',
      isSpectator: Boolean(parsed.isSpectator),
      ...(typeof parsed.build === 'string' ? { build: parsed.build } : {}),
      savedAt: typeof parsed.savedAt === 'number' ? parsed.savedAt : Date.now(),
    };
  } catch {
    return null;
  }
}

export function saveMpSession(session: SavedMultiplayerSession): void {
  try {
    const clean: SavedMultiplayerSession = {
      serverHost: normalizeServerHost(session.serverHost),
      matchId: session.matchId,
      matchName: session.matchName.trim() || `Match #${session.matchId}`,
      reconnectToken: session.reconnectToken,
      playerId: session.playerId,
      teamId: session.teamId,
      commanderName: session.commanderName.trim() || 'Commander',
      isSpectator: Boolean(session.isSpectator),
      ...(session.build ? { build: session.build } : {}),
      savedAt: session.savedAt || Date.now(),
    };
    window.localStorage.setItem(MP_SESSION_STORAGE_KEY, JSON.stringify(clean));
  } catch {
    // Ignore restricted storage environments
  }
}

export function clearMpSession(): void {
  try {
    window.localStorage.removeItem(MP_SESSION_STORAGE_KEY);
  } catch {
    // Ignore restricted storage environments
  }
}
