/**
 * Game Server host normalization and URL resolution.
 * Defaults to encrypted `wss://` unless the user explicitly enters a `ws://` (or `http://`) prefix.
 */

// Public Tailscale Funnel endpoint (TLS terminated by Tailscale, proxied to rts-server :8080).
// Includes the port, so DEFAULT_GAME_SERVER_PORT is not appended.
export const DEFAULT_GAME_SERVER_HOST = 'ochre-alert.snowfinch-hue.ts.net:8443';
export const DEFAULT_GAME_SERVER_PORT = 8080;

/**
 * Derives the default Game Server host from a browser `Location` when the page is served directly
 * by `rts-server --web-dir` (which injects `<meta name="ochre-server" content="same-origin">`).
 */
export function sameOriginServerHost(
  loc: Pick<Location, 'protocol' | 'host' | 'port'>
): string | null {
  if (!loc.host) return null;
  if (loc.protocol === 'https:') {
    return loc.port ? loc.host : `${loc.host}:443`;
  }
  if (loc.protocol === 'http:') {
    return `ws://${loc.port ? loc.host : `${loc.host}:80`}`;
  }
  return null;
}

/** True when the hosting server injected `<meta name="ochre-server" content="same-origin">`. */
export function isSameOriginServerPage(): boolean {
  if (typeof document === 'undefined') return false;
  const meta = document.querySelector('meta[name="ochre-server"]');
  return meta?.getAttribute('content')?.trim().toLowerCase() === 'same-origin';
}

/** Default Game Server host for this page (same origin when self-hosted, public Funnel otherwise). */
export function getDefaultGameServerHost(): string {
  if (isSameOriginServerPage() && typeof window !== 'undefined' && window.location) {
    return sameOriginServerHost(window.location) ?? DEFAULT_GAME_SERVER_HOST;
  }
  return DEFAULT_GAME_SERVER_HOST;
}

export function normalizeServerHost(raw: string | null | undefined): string {
  const trimmed = (raw ?? '').trim();
  return trimmed || getDefaultGameServerHost();
}

/**
 * Resolves a user-entered game server address (e.g. `127.0.0.1`, `127.0.0.1:9443`,
 * `game.example.com`, `ws://127.0.0.1:18080`) into a server endpoint URL,
 * defaulting to `wss://` and `defaultPort` (`8080`).
 */
export function resolveGameServerUrl(
  rawHost: string,
  defaultPort = DEFAULT_GAME_SERVER_PORT
): string {
  const fallbackHost = getDefaultGameServerHost();
  let trimmed = rawHost.trim();
  if (!trimmed) {
    trimmed = fallbackHost;
  }

  let scheme: 'ws://' | 'wss://' = 'wss://';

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
  const hostPort = (slashIdx === -1 ? trimmed : trimmed.slice(0, slashIdx)) || fallbackHost;
  const path = slashIdx === -1 ? '' : trimmed.slice(slashIdx);

  // Detect explicit :port (supporting IPv6 brackets like [::1]:8080)
  let hasPort: boolean;
  if (hostPort.startsWith('[')) {
    const closeBracket = hostPort.indexOf(']');
    hasPort = closeBracket !== -1 && hostPort.indexOf(':', closeBracket) !== -1;
  } else {
    hasPort = hostPort.includes(':');
  }

  const fullHost = hasPort ? hostPort : `${hostPort}:${defaultPort}`;
  return `${scheme}${fullHost}${path}`;
}
