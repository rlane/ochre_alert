import { expect, test } from 'vitest';
import { DEFAULT_GAME_SERVER_HOST, resolveGameServerUrl } from './serverUrl';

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
