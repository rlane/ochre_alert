import { afterEach, expect, test, vi } from 'vitest';
import {
  DEFAULT_GAME_SERVER_HOST,
  getDefaultGameServerHost,
  resolveGameServerUrl,
  sameOriginServerHost,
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
