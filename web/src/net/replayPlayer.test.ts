import { expect, test, vi } from 'vitest';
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

test('refuses files that are not JSON replays', async () => {
  expect(await new ReplayPlayer().loadFile(fileOf('OAR1 binary'))).toBe(false);
});
