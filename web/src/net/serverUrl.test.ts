import { afterEach, expect, test, vi } from 'vitest';
import {
  DEFAULT_GAME_SERVER_HOST,
  getDefaultGameServerHost,
  resolveBugReportUploadTarget,
  resolveGameServerUrl,
  sameOriginServerHost,
  wsUrlToBugReportUrl,
} from './serverUrl';

afterEach(() => {
  vi.unstubAllGlobals();
});

test.each([
  ['', `wss://${DEFAULT_GAME_SERVER_HOST}`],
  ['game.example.com', 'wss://game.example.com:8080'],
  ['127.0.0.1:9443', 'wss://127.0.0.1:9443'],
  ['ws://127.0.0.1:18080', 'ws://127.0.0.1:18080'],
  ['http://localhost', 'ws://localhost:8080'],
  ['[::1]', 'wss://[::1]:8080'],
  ['https://example.com/play', 'wss://example.com:8080/play'],
])('server address %j connects to %s', (typed, url) => {
  expect(resolveGameServerUrl(typed)).toBe(url);
});

test.each([
  [
    { protocol: 'https:', host: 'dev-box.snowfinch-hue.ts.net', port: '' },
    'dev-box.snowfinch-hue.ts.net:443',
    'wss://dev-box.snowfinch-hue.ts.net:443',
  ],
  [
    { protocol: 'https:', host: 'ochre-alert.snowfinch-hue.ts.net:10000', port: '10000' },
    'ochre-alert.snowfinch-hue.ts.net:10000',
    'wss://ochre-alert.snowfinch-hue.ts.net:10000',
  ],
  [
    { protocol: 'https:', host: '[::1]', port: '' },
    '[::1]:443',
    'wss://[::1]:443',
  ],
  [
    { protocol: 'http:', host: '127.0.0.1:8091', port: '8091' },
    'ws://127.0.0.1:8091',
    'ws://127.0.0.1:8091',
  ],
  [
    { protocol: 'http:', host: 'localhost', port: '' },
    'ws://localhost:80',
    'ws://localhost:80',
  ],
])('sameOriginServerHost %j -> %s -> %s', (loc, host, url) => {
  expect(sameOriginServerHost(loc)).toBe(host);
  expect(resolveGameServerUrl(host)).toBe(url);
});

test('getDefaultGameServerHost respects ochre-server meta tag', () => {
  expect(getDefaultGameServerHost()).toBe(DEFAULT_GAME_SERVER_HOST);

  vi.stubGlobal('document', {
    querySelector: (selector: string) =>
      selector === 'meta[name="ochre-server"]'
        ? { getAttribute: (name: string) => (name === 'content' ? 'same-origin' : null) }
        : null,
  });
  vi.stubGlobal('window', {
    location: { protocol: 'https:', host: 'workstation.snowfinch-hue.ts.net', port: '' },
  });
  expect(getDefaultGameServerHost()).toBe('workstation.snowfinch-hue.ts.net:443');
  expect(resolveGameServerUrl('')).toBe('wss://workstation.snowfinch-hue.ts.net:443');
});

test.each([
  [`wss://${DEFAULT_GAME_SERVER_HOST}`, `https://${DEFAULT_GAME_SERVER_HOST}/api/bug-reports`],
  ['ws://127.0.0.1:8080/', 'http://127.0.0.1:8080/api/bug-reports'],
  ['http://localhost:8080', 'http://localhost:8080/api/bug-reports'],
  ['https://example.com/api/bug-reports', 'https://example.com/api/bug-reports'],
])('wsUrlToBugReportUrl(%j) -> %s', (wsUrl, expected) => {
  expect(wsUrlToBugReportUrl(wsUrl)).toBe(expected);
});

const baseInput = {
  isDev: false,
  locationOrigin: 'https://rlane.github.io',
  locationHostname: 'rlane.github.io',
  isOnMatchServer: false,
  activeServerUrl: `wss://${DEFAULT_GAME_SERVER_HOST}`,
  configuredServerHost: DEFAULT_GAME_SERVER_HOST,
  defaultServerHost: DEFAULT_GAME_SERVER_HOST,
  isSameOriginServer: false,
};

test('resolveBugReportUploadTarget honors priority order', () => {
  // 1. Explicit env override wins over everything
  expect(
    resolveBugReportUploadTarget({
      ...baseInput,
      envUrl: 'https://bugs.example.com/ingest',
      isDev: true,
      isOnMatchServer: true,
      activeServerUrl: 'ws://127.0.0.1:8080',
      configuredServerHost: 'ws://10.0.0.2:8080',
      isSameOriginServer: true,
    })
  ).toEqual({
    url: 'https://bugs.example.com/ingest',
    label: 'bugs.example.com',
    isLocalDev: false,
    isConnectedMatchServer: false,
  });

  // 2. Active connected multiplayer/spectator server beats Lobby host, same-origin & dev mode
  expect(
    resolveBugReportUploadTarget({
      ...baseInput,
      isDev: true,
      locationOrigin: 'http://localhost:5173',
      locationHostname: 'localhost',
      isOnMatchServer: true,
      activeServerUrl: 'ws://127.0.0.1:18080',
      configuredServerHost: 'ws://10.0.0.5:8080',
      isSameOriginServer: true,
    })
  ).toEqual({
    url: 'http://127.0.0.1:18080/api/bug-reports',
    label: '127.0.0.1:18080',
    isLocalDev: false,
    isConnectedMatchServer: true,
  });

  // 3. Non-default Lobby host beats same-origin & dev mode when offline
  expect(
    resolveBugReportUploadTarget({
      ...baseInput,
      isDev: true,
      locationOrigin: 'http://localhost:5173',
      locationHostname: 'localhost',
      configuredServerHost: 'ws://127.0.0.1:8080',
      isSameOriginServer: true,
    })
  ).toEqual({
    url: 'http://127.0.0.1:8080/api/bug-reports',
    label: '127.0.0.1:8080',
    isLocalDev: false,
    isConnectedMatchServer: false,
  });

  // 4a. Self-hosted same-origin server over Tailscale Funnel HTTPS
  expect(
    resolveBugReportUploadTarget({
      ...baseInput,
      locationOrigin: 'https://dev-box.snowfinch-hue.ts.net',
      locationHostname: 'dev-box.snowfinch-hue.ts.net',
      configuredServerHost: 'dev-box.snowfinch-hue.ts.net:443',
      defaultServerHost: 'dev-box.snowfinch-hue.ts.net:443',
      isSameOriginServer: true,
    })
  ).toEqual({
    url: 'https://dev-box.snowfinch-hue.ts.net/api/bug-reports',
    label: 'dev-box.snowfinch-hue.ts.net',
    isLocalDev: false,
    isConnectedMatchServer: false,
  });

  // 4b. Self-hosted same-origin server over localhost HTTP
  expect(
    resolveBugReportUploadTarget({
      ...baseInput,
      locationOrigin: 'http://127.0.0.1:8091',
      locationHostname: '127.0.0.1',
      configuredServerHost: 'ws://127.0.0.1:8091',
      defaultServerHost: 'ws://127.0.0.1:8091',
      isSameOriginServer: true,
    })
  ).toEqual({
    url: 'http://127.0.0.1:8091/api/bug-reports',
    label: '127.0.0.1:8091',
    isLocalDev: false,
    isConnectedMatchServer: false,
  });

  // 5a. Vite dev mode uses same-origin middleware
  expect(
    resolveBugReportUploadTarget({
      ...baseInput,
      isDev: true,
      locationOrigin: 'http://192.168.1.50:5173',
      locationHostname: '192.168.1.50',
    })
  ).toEqual({
    url: 'http://192.168.1.50:5173/api/bug-reports',
    label: 'Local dev server (bug-reports/)',
    isLocalDev: true,
    isConnectedMatchServer: false,
  });

  // 5b. Localhost preview server uses same-origin middleware
  expect(
    resolveBugReportUploadTarget({
      ...baseInput,
      isDev: false,
      locationOrigin: 'http://127.0.0.1:4173',
      locationHostname: '127.0.0.1',
    })
  ).toEqual({
    url: 'http://127.0.0.1:4173/api/bug-reports',
    label: 'Local dev server (bug-reports/)',
    isLocalDev: true,
    isConnectedMatchServer: false,
  });

  // 6. Production static build offline falls back to default game server
  expect(resolveBugReportUploadTarget(baseInput)).toEqual({
    url: `https://${DEFAULT_GAME_SERVER_HOST}/api/bug-reports`,
    label: DEFAULT_GAME_SERVER_HOST,
    isLocalDev: false,
    isConnectedMatchServer: false,
  });
});
