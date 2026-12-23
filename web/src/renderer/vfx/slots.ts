/** An effect that plays for `maxAge` seconds. */
export interface Slot {
  active: boolean;
  age: number;
  maxAge: number;
}

/** A fixed number of effects that are used again and again, to create no garbage. */
export class Slots<T extends Slot> {
  public readonly all: readonly T[];
  private next = 0;

  constructor(count: number, create: () => T) {
    this.all = Array.from({ length: count }, create);
  }

  /** Starts the effects in turn. If all are playing, this cuts off the oldest. */
  public start(maxAge: number): T {
    const slot = this.all[this.next];
    this.next = (this.next + 1) % this.all.length;
    return restart(slot, maxAge);
  }

  /** Starts an effect that isn't playing. Returns null if all are. */
  public startFree(maxAge: number): T | null {
    for (const slot of this.all) {
      if (!slot.active) return restart(slot, maxAge);
    }
    return null;
  }

  public clear(): void {
    for (const slot of this.all) slot.active = false;
  }
}

export function restart<T extends Slot>(slot: T, maxAge: number): T {
  slot.active = true;
  slot.age = 0;
  slot.maxAge = maxAge;
  return slot;
}

/** Moves an effect on in time. Returns whether it is still playing. */
export function advance(slot: Slot, dt: number): boolean {
  if (!slot.active) return false;
  slot.age += dt;
  if (slot.age >= slot.maxAge) slot.active = false;
  return slot.active;
}
