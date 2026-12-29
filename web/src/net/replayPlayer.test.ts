import { expect, test, vi } from 'vitest';
import {
  createLocalSnapshotViews,
  HeaderWord,
  TerrainKind,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitWord,
} from '../bridge/abi';
import { ReplayPlayer } from './replayPlayer';

const keyframe = (tick: number) => ({
  tick,
  simTimeSec: tick / 20,
  unitCount: 0,
  buildingCount: 0,
  scrapCount: 0,
  projectileCount: 0,
  unitsU32: [],
  buildingsU32: [],
  scrapU32: [],
  projectilesU32: [],
});

const fileOf = (text: string) => new File([text], 'r.json');

test('reports jumps but not normal playback', async () => {
  const replay = new ReplayPlayer();
  const keyframes = [0, 5, 10, 15].map(keyframe);
  expect(await replay.loadFile(fileOf(JSON.stringify({ keyframes })))).toBe(true);
  replay.onSeek = vi.fn();
  replay.scrubTo(1);
  expect(replay.onSeek).not.toHaveBeenCalled();
  replay.scrubTo(3);
  replay.scrubTo(0);
  expect(replay.onSeek).toHaveBeenCalledTimes(2);
});

test('repeats thoughts during playback but not when seeking', async () => {
  const thought = { playerId: 1, teamId: 1, name: 'Bot', tick: 5, isShift: true, text: 'Go.' };
  const keyframes = [keyframe(0), { ...keyframe(5), thoughts: [thought] }, keyframe(10)];
  const replay = new ReplayPlayer();
  await replay.loadFile(fileOf(JSON.stringify({ keyframes })));
  const onThought = vi.fn();
  replay.onThought = onThought;
  replay.scrubTo(2);
  expect(onThought).not.toHaveBeenCalled();
  replay.scrubTo(0);
  replay.scrubTo(1);
  expect(onThought.mock.calls).toEqual([[thought]]);
});

test('refuses files that are not JSON replays', async () => {
  expect(await new ReplayPlayer().loadFile(fileOf('OAR1 binary'))).toBe(false);
});

test('keeps what the viewer selected, not what the player had selected', async () => {
  const units = (selectedId: number) =>
    [7, 8].flatMap((id) => {
      const words = new Array<number>(UNIT_STRIDE_WORDS).fill(0);
      words[UnitWord.EntityId] = id;
      words[UnitWord.Flags] = UnitFlags.Alive | (id === selectedId ? UnitFlags.Selected : 0);
      return words;
    });
  const keyframes = [0, 5].map((tick) => ({
    ...keyframe(tick),
    unitCount: 2,
    unitsU32: units(7),
  }));
  const replay = new ReplayPlayer();
  await replay.loadFile(fileOf(JSON.stringify({ keyframes })));
  const { unitsU32 } = replay.views;
  const isSelected = (i: number) =>
    (unitsU32[i * UNIT_STRIDE_WORDS + UnitWord.Flags] & UnitFlags.Selected) !== 0;
  expect([isSelected(0), isSelected(1)]).toEqual([false, false]);
  unitsU32[UNIT_STRIDE_WORDS + UnitWord.Flags] |= UnitFlags.Selected;
  replay.scrubTo(1);
  expect([isSelected(0), isSelected(1)]).toEqual([false, true]);
});

test('crops stand again when rewinding to before they were flattened', () => {
  const live = createLocalSnapshotViews(true);
  live.terrainTypes.fill(TerrainKind.Crops, 0, 10);
  const replay = new ReplayPlayer();
  replay.captureKeyframe(live);
  live.terrainTypes[3] = TerrainKind.FlattenedCrops;
  replay.captureKeyframe(live);
  replay.captureKeyframe(live);
  replay.scrubTo(2);
  expect(replay.views.terrainTypes[3]).toBe(TerrainKind.FlattenedCrops);
  replay.scrubTo(0);
  expect(replay.views.terrainTypes[3]).toBe(TerrainKind.Crops);
  expect(replay.keyframes[2].flattenedCrops).toBe(replay.keyframes[1].flattenedCrops);
});

test('truncates keyframes and pending thoughts after rewind tick', () => {
  const replay = new ReplayPlayer();
  const live = createLocalSnapshotViews(true);
  live.headerU32[0] = 0;
  for (const tick of [0, 100, 200, 300]) {
    live.headerU32[HeaderWord.Tick] = tick;
    replay.captureKeyframe(live);
  }
  replay.recordThought({ playerId: 1, teamId: 1, name: 'Bot', tick: 250, isShift: false, text: 'future' });
  replay.recordThought({ playerId: 1, teamId: 1, name: 'Bot', tick: 150, isShift: false, text: 'past' });
  replay.currentIndex = 3;
  replay.truncateAfterTick(180);
  expect(replay.keyframes.map((k) => k.tick)).toEqual([0, 100]);
  expect(replay.currentIndex).toBe(1);
});
