import { LiveQuery } from './liveQuery';
import type { SimBridge } from './simBridge';

/** Where the selected units would stand if the player let go of the formation line now. */
export class FormationPreview {
  /** `x, z` per unit, in the order of the selection. */
  private readonly slots = new LiveQuery<Float32Array | null>(null);

  constructor(private readonly sim: SimBridge) {}

  /** Call every frame while the player drags. Null in multiplayer: a server isn't asked. */
  public get(x0: number, z0: number, x1: number, z1: number, depth = 0): Float32Array | null {
    const count = this.sim.selection.count;
    if (count === 0 || !this.sim.hasLocalSim) return null;
    const key = `${count}:${depth}:${[x0, z0, x1, z1].map((v) => v.toFixed(1)).join()}`;
    return this.slots.get(key, () => this.ask(x0, z0, x1, z1, depth));
  }

  public ask(x0: number, z0: number, x1: number, z1: number, depth = 0): Promise<Float32Array> {
    return this.sim.request('preview_formation_slots', { x0, z0, x1, z1, depth });
  }

  /** The slots for the last line. */
  public get latest(): Float32Array | null {
    return this.slots.latest;
  }

  public reset(): void {
    this.slots.reset(null);
  }
}
