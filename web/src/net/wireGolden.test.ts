/**
 * Checks this client's copy of the network protocol against frames written by the Rust one.
 * `crates/rts-proto/tests/wire_golden.rs` generates the data and explains how to update it.
 */
import { expect, test } from 'vitest';
import { BuildingKind, HeaderWord, HudWord, SMOKE_CLOUD_STRIDE_WORDS, UnitKind } from '../bridge/abi';
import { NetClient, type NetClientCallbacks } from './netClient';
import golden from './testdata/wireGolden.json';

const toHex = (bytes: Uint8Array) =>
  Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
const fromHex = (hex: string) =>
  Uint8Array.from(hex.match(/../g) ?? [], (byte) => parseInt(byte, 16)).buffer;

/** Rounds away the difference between Rust's `f32` and JavaScript's `f64`; bigints as strings. */
const normalize = (value: unknown): unknown =>
  JSON.parse(
    JSON.stringify(value, (_key, v: unknown) => {
      if (typeof v === 'bigint') return v.toString();
      return typeof v === 'number' ? Math.round(v * 1e4) / 1e4 : v;
    })
  );

/** A client that records outgoing frames instead of sending them. */
function recordingClient(callbacks: NetClientCallbacks = {}) {
  const client = new NetClient(callbacks);
  const sent: string[] = [];
  client['sendRaw'] = (bytes) => void sent.push(toHex(bytes));
  return { client, sent };
}

function viewOf(client: NetClient): unknown {
  const byId = <T extends { entityId: number }>(items: Iterable<T>) =>
    [...items].sort((a, b) => a.entityId - b.entityId);
  const { headerU32, fowGrid, smokeClouds, hudU32 } = client.views;
  return {
    tick: headerU32[HeaderWord.Tick],
    fow: [...fowGrid],
    units: byId([...client['units'].values()].map((slot) => slot.cur)),
    buildings: byId(client['buildings'].values()),
    scrap: byId(client['scrap'].values()),
    queues: [...client['queues']],
    ballistics: client['activeBallistics'].map(({ kind, teamId, x, y, z, vx, vy, vz }) => ({
      kind, teamId, x, y, z, vx, vy, vz,
    })),
    smokeClouds: Array.from({ length: hudU32[HudWord.SmokeCloudCount] }, (_, i) => [
      ...smokeClouds.subarray(i * SMOKE_CLOUD_STRIDE_WORDS, (i + 1) * SMOKE_CLOUD_STRIDE_WORDS),
    ]),
  };
}

test('decodes every server frame as Rust does', () => {
  let events: unknown[] = [];
  const ignored = ['onPhaseChange', 'onProductionQueues'];
  const callbacks = new Proxy<NetClientCallbacks>(
    {},
    {
      get: (_target, name) => (...args: unknown[]) => {
        if (!ignored.includes(String(name))) events.push([name, ...args]);
      },
    }
  );
  const { client } = recordingClient(callbacks);
  for (const { name, hex, events: expected, view } of golden.server) {
    events = [];
    client['handleBinaryMessage'](fromHex(hex));
    expect(normalize(events), name).toEqual(normalize(expected));
    if (view) expect(normalize(viewOf(client)), name).toEqual(normalize(view));
  }
});

/** One call per kind of client frame, with the values `client_frames` uses in Rust. */
const ids = [7, 70_000];
const [x, z] = [12.5, 200.25];
const sends: Record<string, (c: NetClient) => void> = {
  Move: (c) => c.sendMove(ids, x, z, true),
  FormationMove: (c) => c.sendFormationMove(ids, x, z, x, z + 4, false),
  AttackEntity: (c) => c.sendAttackEntity(ids, 80_000, true),
  Stop: (c) => c.sendStop(ids),
  Fortify: (c) => c.sendFortify(ids, 2),
  Garrison: (c) => c.sendGarrison(ids, 501, true),
  Ungarrison: (c) => c.sendUngarrison(502),
  BuildOrder: (c) => c.sendBuildOrder(7, BuildingKind.Helipad, x, z, true),
  RepairOrAssist: (c) => c.sendRepairOrAssist(ids, 503, true),
  CollectScrap: (c) => c.sendCollectScrap(ids, 504, x, z, true),
  EngineerAutoMode: (c) => c.sendEngineerAutoMode(ids, true, false, x, z),
  HelipadReload: (c) => c.sendReturnToHelipad(ids, 505, true),
  QueueUnit: (c) => c.sendQueueUnit(506, UnitKind.Tank),
  CancelQueue: (c) => c.sendCancelQueue(507, 2),
  SetRally: (c) => c.sendSetRally(508, x, z),
  HoldFire: (c) => c.sendHoldFire(ids, 2),
  RepairUnit: (c) => c.sendRepairUnit(ids, 509, true),
  RepairAtBuilding: (c) => c.sendRepairAtBuilding(ids, 510, true),
  EjectDocked: (c) => c.sendEjectDocked(511),
  ArtilleryCall: (c) => c.sendArtilleryCall(x, z),
  SmokeCall: (c) => c.sendSmokeCall(x, z),
  JoinLobby: (c) => {
    c.isSpectator = true;
    c.requestedTeam = 2;
    c.reconnectToken = 2n ** 64n - 6n;
    c.playerName = 'Ünit';
    c['sendJoinLobby']();
  },
  LobbyConfig: (c) => c.sendLobbyConfig(4_000_000_000, 4, true, true, 8, 'standard', 192, 320, 3),
  TeamPing: (c) => c.sendTeamPing(10, 20, 'scrap'),
  TeamDrawStroke: (c) => c.sendTeamDrawStroke([1, 2, 3, 4]),
  CameraInterest: (c) => c.sendCameraInterest(1, 2, 3, 4, 5),
  SnapshotAck: (c) => c.sendSnapshotAck(123_456),
  SetSpectatorView: (c) => c.sendSetSpectatorView(255),
};

test('encodes every client frame as Rust does', () => {
  expect(Object.keys(sends)).toEqual(golden.client.map((c) => c.name));
  const { client, sent } = recordingClient();
  client.phase = 'IN_MATCH';
  for (const { name, frames } of golden.client) {
    sent.length = 0;
    sends[name](client);
    expect(sent, name).toEqual(frames);
  }
});
