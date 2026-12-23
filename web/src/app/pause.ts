import type { SfxEngine } from '../audio/sfxEngine';
import type { SimBridge } from '../bridge/simBridge';

/** Pauses the match and its sound together. */
export class PauseControl {
  constructor(
    private readonly sim: SimBridge,
    private readonly sfx: SfxEngine,
    /** Paused matches are drawn rarely, so the frame that shows the change has to be asked for. */
    private readonly drawSoon: () => void
  ) {}

  public set(paused: boolean): Promise<void> {
    this.drawSoon();
    this.sfx.setPaused(paused);
    return this.sim.setPaused(paused);
  }

  /** Like `set`, but never fails, and waits at most 400 ms, so that it can't block the UI. */
  public async setSafely(paused: boolean): Promise<void> {
    try {
      await Promise.race([
        this.set(paused),
        new Promise<void>((resolve) => window.setTimeout(resolve, 400)),
      ]);
    } catch {
      // The UI goes on without the simulation.
    }
  }
}
