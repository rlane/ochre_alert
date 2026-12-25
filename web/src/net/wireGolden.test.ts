/**
 * Checks this client's copy of the network protocol against frames written by the Rust one.
 * `crates/rts-proto/tests/wire_golden.rs` generates the data and explains how to update it.
 */
import { expect, test } from 'vitest';
import { BuildingKind, HeaderWord, HudWord, SMOKE_CLOUD_STRIDE_WORDS, TerrainKind, UnitKind } from '../bridge/abi';
import type { GameCommand } from '../bridge/gameCommand';
import { NetClient, type NetClientCallbacks } from './netClient';
import golden from './testdata/wireGolden.json';

const toHex = (bytes: Uint8Array) =>
  Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
const fromHex = (hex: string) =>
  Uint8Array.from(hex.match(/../g) ?? [], (byte) => parseInt(byte, 16)).buffer;

/** Rounds away the difference between Rust's `f32` and JavaScript's `f64`; bigints as strings, bytes as lists. */
const normalize = (value: unknown): unknown =>
  JSON.parse(
    JSON.stringify(value, (_key, v: unknown) => {
      if (typeof v === 'bigint') return v.toString();
      if (v instanceof Uint8Array) return [...v];
      return typeof v === 'number' ? Math.round(v * 1e4) / 1e4 : v;
    })
  );

/** A client that records outgoing frames instead of sending them. */
function recordingClient(callbacks: NetClientCallbacks = {}) {
  const client = new NetClient(callbacks);
  client['isServerChecked'] = true;
  const sent: string[] = [];
  client['sendRaw'] = (bytes) => void sent.push(toHex(bytes));
  return { client, sent };
}

function viewOf(client: NetClient): unknown {
  const byId = <T extends { entityId: number }>(items: Iterable<T>) =>
    [...items].sort((a, b) => a.entityId - b.entityId);
  const { headerU32, fowGrid, smokeClouds, hudU32, terrainTypes } = client.views;
  return {
    tick: headerU32[HeaderWord.Tick],
    fow: [...fowGrid],
    units: byId([...client['units'].values()].map((slot) => slot.cur)),
    buildings: byId(client['buildings'].values()),
    scrap: byId(client['scrap'].values()),
    queues: [...client['queues']],
    flattenedCrops: Array.from(terrainTypes.keys()).filter(
      (i) => terrainTypes[i] === TerrainKind.FlattenedCrops
    ),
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

/** One of each kind of client frame, with the values `client_frames` uses in Rust. */
const ids = [7, 70_000];
const [x, z] = [12.5, 200.25];
const commands: Record<string, GameCommand> = {
  Move: { type: 'move', unitIds: ids, x, z, shiftQueue: true },
  FormationMove: { type: 'formationMove', unitIds: ids, x0: x, z0: z, x1: x, z1: z + 4 },
  AttackEntity: { type: 'attackEntity', unitIds: ids, targetId: 80_000, shiftQueue: true },
  Stop: { type: 'stop', unitIds: ids },
  Fortify: { type: 'fortify', unitIds: ids, enable: false },
  Garrison: { type: 'garrison', unitIds: ids, buildingId: 501, shiftQueue: true },
  Ungarrison: { type: 'ungarrison', buildingId: 502 },
  BuildOrder: { type: 'build', engineerId: 7, kind: BuildingKind.Helipad, x, z, shiftQueue: true },
  RepairOrAssist: { type: 'repairOrAssist', engineerIds: ids, buildingId: 503, shiftQueue: true },
  CollectScrap: { type: 'collectScrap', engineerIds: ids, scrapId: 504, x, z, shiftQueue: true },
  EngineerAutoMode: {
    type: 'engineerAuto',
    engineerIds: ids,
    repair: true,
    scrap: false,
    centerX: x,
    centerZ: z,
  },
  QueueUnit: { type: 'queueUnit', buildingId: 506, kind: UnitKind.Tank },
  CancelQueue: { type: 'cancelQueue', buildingId: 507, slot: 2 },
  SetRally: { type: 'setRally', buildingId: 508, x, z },
  HoldFire: { type: 'holdFire', unitIds: ids, enable: false },
  RepairUnit: { type: 'repairUnit', engineerIds: ids, unitId: 509, shiftQueue: true },
  RepairAtBuilding: { type: 'repairAtBuilding', unitIds: ids, buildingId: 510, shiftQueue: true },
  EjectDocked: { type: 'ejectDocked', buildingId: 511 },
  ArtilleryCall: { type: 'artilleryCall', x, z },
  SmokeCall: { type: 'smokeCall', x, z },
  LoadTransport: { type: 'loadTransport', unitIds: ids, targetId: 512, shiftQueue: true },
  UnloadTransport: { type: 'unloadTransport', unitIds: ids, at: { x, z }, shiftQueue: true },
};
const sends: Record<string, (c: NetClient) => void> = {
  ...Object.fromEntries(
    Object.entries(commands).map(([name, command]) => [
      name,
      (c: NetClient) => c.sendCommand(command),
    ])
  ),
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
