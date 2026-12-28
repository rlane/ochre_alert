import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { isSharingReplays, setSharingReplays, uploadSkirmishReplay } from './replayUpload';

const MINE = '0123456789ab';
const OTHER = 'ba9876543210';
const URL = 'wss://game.example.com';
const RECORDING = new Uint8Array([7, 8, 9]);

/** The build that answers at each address. Nothing listens at other addresses. */
let servers: Record<string, string>;
let sockets: FakeSocket[];
let answer: object | null;

class FakeSocket {
  sent: Uint8Array[] = [];
  isClosed = false;
  onclose: (() => void) | null = null;
  onmessage: ((ev: { data: ArrayBuffer }) => void) | null = null;

  constructor(readonly url: string) {
    sockets.push(this);
    setTimeout(() => {
      if (!servers[url]) {
        this.onclose?.();
        return;
      }
      this.receive({ type: 'server_info', git_commit: servers[url], allow_any_version: false });
      this.receive({ type: 'lobby_list', lobbies: [] });
    }, 1);
  }

  receive(msg: object): void {
    const json = new TextEncoder().encode(JSON.stringify(msg));
    const frame = new Uint8Array(5 + json.length);
    frame[0] = 0x8a;
    new DataView(frame.buffer).setUint32(1, json.length, true);
    frame.set(json, 5);
    this.onmessage?.({ data: frame.buffer });
  }

  send(data: Uint8Array): void {
    this.sent.push(data);
    setTimeout(() => {
      if (answer) this.receive(answer);
      else this.onclose?.();
    }, 1);
  }

  close(): void {
    this.isClosed = true;
  }
}

async function upload(): Promise<string> {
  const result = uploadSkirmishReplay(URL, MINE, RECORDING);
  await vi.advanceTimersByTimeAsync(1000);
  return result;
}

beforeEach(() => {
  servers = {};
  sockets = [];
  answer = { type: 'skirmish_replay_result', accepted: true, reason: '' };
  vi.useFakeTimers();
  vi.stubGlobal('WebSocket', FakeSocket);
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test('sends the recording once and closes the connection', async () => {
  servers = { [URL]: MINE };
  expect(await upload()).toBe('saved');
  expect(sockets).toHaveLength(1);
  expect(sockets[0].sent).toEqual([new Uint8Array([0x0c, 3, 0, 0, 0, 7, 8, 9])]);
  expect(sockets[0].isClosed).toBe(true);
});

test('looks for the server of its own version', async () => {
  servers = { [URL]: OTHER, [`${URL}/v/${MINE}`]: MINE };
  expect(await upload()).toBe('saved');
  expect(sockets.map((s) => s.sent.length)).toEqual([0, 1]);
});

test('sends nothing to another version', async () => {
  servers = { [URL]: OTHER };
  expect(await upload()).toBe('not sent: no connection');
  expect(sockets.every((s) => s.sent.length === 0)).toBe(true);
});

test('says why the server refused', async () => {
  servers = { [URL]: MINE };
  answer = { type: 'skirmish_replay_result', accepted: false, reason: 'the server is busy' };
  expect(await upload()).toBe('refused: the server is busy');
  answer = null;
  expect(await upload()).toBe('sent, but not answered');
});

test('shares unless the player chose not to', () => {
  const stored = new Map<string, string>();
  vi.stubGlobal('window', {
    localStorage: {
      getItem: (key: string) => stored.get(key) ?? null,
      setItem: (key: string, value: string) => stored.set(key, value),
      removeItem: (key: string) => stored.delete(key),
    },
  });
  expect(isSharingReplays()).toBe(true);
  setSharingReplays(false);
  expect(isSharingReplays()).toBe(false);
  setSharingReplays(true);
  expect(isSharingReplays()).toBe(true);
  // Without storage, nobody could have said no.
  vi.stubGlobal('window', {});
  expect(isSharingReplays()).toBe(false);
});
