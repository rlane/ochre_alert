import { describe, expect, test, vi } from 'vitest';
import { UNIT_STRIDE_WORDS, UnitWord } from './abi';
import { SimBridge } from './simBridge';
import { EMPTY_SPOTTING_INFO, type SelectedSpottingInfo, SpottingQuery } from './spottingInfo';

function makeBridge(hasLocalSim: boolean, unitIds: number[]): {
  sim: SimBridge;
  request: ReturnType<typeof vi.fn>;
  setTick: (t: number) => void;
} {
  let tick = 10;
  const sim = new SimBridge();
  Object.defineProperty(sim, 'hasLocalSim', { get: () => hasLocalSim });
  vi.spyOn(sim, 'getTick').mockImplementation(() => tick);
  const request = vi.fn(() =>
    Promise.resolve(
      JSON.stringify({
        tick,
        shooters: [],
        spotters: [],
        radio_links: [],
        packets: [],
      } satisfies SelectedSpottingInfo)
    )
  );
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  (sim as any).request = request;
  unitIds.forEach((id, i) => {
    sim.views.unitsU32[i * UNIT_STRIDE_WORDS + UnitWord.EntityId] = id;
    sim.selection.indices[i] = i;
  });
  sim.selection.count = unitIds.length;
  return {
    sim,
    request,
    setTick: (t: number) => {
      tick = t;
    },
  };
}

describe('SpottingQuery', () => {
  test('returns empty without querying when local sim is unavailable or nothing selected', () => {
    const mp = makeBridge(false, [1, 2]);
    const q1 = new SpottingQuery(mp.sim);
    expect(q1.getSelected()).toBe(EMPTY_SPOTTING_INFO);
    expect(mp.request).not.toHaveBeenCalled();

    const empty = makeBridge(true, []);
    const q2 = new SpottingQuery(empty.sim);
    expect(q2.getSelected()).toBe(EMPTY_SPOTTING_INFO);
    expect(empty.request).not.toHaveBeenCalled();
  });

  test('memoizes queries within the same tick and selection, invalidating on change', async () => {
    const flush = async () => {
      for (let i = 0; i < 5; i++) await Promise.resolve();
    };
    const { sim, request, setTick } = makeBridge(true, [10, 20]);
    const query = new SpottingQuery(sim);

    query.getSelected();
    query.getSelected();
    await flush();
    expect(request).toHaveBeenCalledTimes(1);

    // Same tick & selection again: cached.
    query.getSelected();
    expect(request).toHaveBeenCalledTimes(1);

    // Tick advances: re-queries.
    setTick(11);
    query.getSelected();
    await flush();
    expect(request).toHaveBeenCalledTimes(2);

    // Selection changes on same tick: re-queries.
    sim.views.unitsU32[1 * UNIT_STRIDE_WORDS + UnitWord.EntityId] = 30;
    query.getSelected();
    await flush();
    expect(request).toHaveBeenCalledTimes(3);

    // Reset clears cache so next call re-queries even on the same tick.
    query.reset();
    query.getSelected();
    await flush();
    expect(request).toHaveBeenCalledTimes(4);
  });
});
