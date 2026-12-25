import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { NetClient } from './netClient';

const MINE = '0123456789ab';
const OTHER = 'ba9876543210';
const HOST = 'wss://game.example.com';

/** The build that answers at each address. Nothing listens at other addresses. */
let servers: Record<string, string>;
let sockets: FakeSocket[];
let events: string[];

class FakeSocket {
  static readonly CONNECTING = 0;
  static readonly OPEN = 1;
  readyState = 0;
  sent: string[] = [];
  onopen: (() => void) | null = null;
  onclose: (() => void) | null = null;
  onmessage: ((ev: { data: ArrayBuffer }) => void) | null = null;

  constructor(readonly url: string) {
    sockets.push(this);
    setTimeout(() => {
      const build = servers[url];
      if (this.readyState !== 0) return;
      if (!build) {
        this.drop();
        return;
      }
      this.readyState = 1;
      this.onopen?.();
      this.receive({ type: 'server_info', git_commit: build, allow_any_version: false });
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
    this.sent.push(new TextDecoder().decode(data));
  }

  drop(): void {
    this.readyState = 3;
    this.onclose?.();
  }

  close(): void {
    this.drop();
  }
}

function client(): NetClient {
  return new NetClient(
    {
      onServerStatus: (status) => events.push(status),
      onIncompatibleServer: (_message, wasInMatch) => events.push(`lost match: ${wasInMatch}`),
      onOtherVersionIsDefault: () => events.push('other default'),
    },
    () => MINE
  );
}

const urls = () => sockets.map((s) => s.url);
const last = () => sockets[sockets.length - 1];

beforeEach(() => {
  servers = {};
  sockets = [];
  events = [];
  vi.useFakeTimers();
  vi.stubGlobal('window', globalThis);
  vi.stubGlobal('WebSocket', FakeSocket);
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test('stays with the default server if it has the right version', async () => {
  servers = { [HOST]: MINE };
  client().connectLobbyServer(HOST);
  await vi.advanceTimersByTimeAsync(10);
  expect(urls()).toEqual([HOST]);
  expect(events).toEqual(['connecting', 'connected']);
});

test('finds the server of its version next to a different default', async () => {
  servers = { [HOST]: OTHER, [`${HOST}/v/${MINE}`]: MINE };
  client().connectLobbyServer(HOST);
  await vi.advanceTimersByTimeAsync(10);
  expect(urls()).toEqual([HOST, `${HOST}/v/${MINE}`]);
  expect(events).toEqual(['connecting', 'connected', 'other default']);
  expect(last().sent.join()).toContain('list_lobbies');
});

test.each([
  ['a router refuses unknown versions', {}],
  ['a lone server ignores the address', { [`${HOST}/v/${MINE}`]: OTHER }],
])('waits for its version when %s', async (_name, versioned) => {
  servers = { [HOST]: OTHER, ...versioned };
  client().connectLobbyServer(HOST);
  await vi.advanceTimersByTimeAsync(9_000);
  expect(sockets.length).toBe(2);
  expect(events.slice(-2)).toEqual(['incompatible', 'lost match: false']);
  expect(sockets.every((s) => s.sent.length === 0)).toBe(true);

  servers[HOST] = MINE;
  await vi.advanceTimersByTimeAsync(2_000);
  expect(last().url).toBe(HOST);
  expect(events[events.length - 1]).toBe('connected');
});

/** A client in a match on the server of its version, which is the default one so far. */
async function playing(): Promise<NetClient> {
  servers = { [HOST]: MINE, [`${HOST}/v/${MINE}`]: MINE };
  const net = client();
  net.connectLobbyServer(HOST);
  await vi.advanceTimersByTimeAsync(10);
  last().receive({ type: 'match_session', match_id: 7, match_name: 'M', reconnect_token: '42' });
  net.phase = 'IN_MATCH';
  return net;
}

test('returns to its match after another version became the default', async () => {
  await playing();
  servers[HOST] = OTHER;
  last().drop();
  await vi.advanceTimersByTimeAsync(1_100);
  expect(last().url).toBe(`${HOST}/v/${MINE}`);
  expect(last().sent.join()).toContain('"match_id":7');

  // The next time it knows where to go, and a network failure does not look like an update.
  events = [];
  servers = {};
  last().drop();
  await vi.advanceTimersByTimeAsync(5_000);
  expect(events).not.toContain('incompatible');
  servers = { [HOST]: OTHER, [`${HOST}/v/${MINE}`]: MINE };
  await vi.advanceTimersByTimeAsync(2_000);
  expect(last().sent.join()).toContain('"match_id":7');
});

test('gives a match up only after its server stayed away for a while', async () => {
  const net = await playing();
  servers = { [HOST]: OTHER };
  last().drop();
  await vi.advanceTimersByTimeAsync(5_000);
  expect(net.phase).toBe('RECONNECTING');
  await vi.advanceTimersByTimeAsync(10_000);
  expect(net.phase).toBe('DISCONNECTED');
  expect(events).toContain('lost match: true');
  const attempts = sockets.length;
  await vi.advanceTimersByTimeAsync(60_000);
  expect(sockets.length).toBe(attempts);
});
