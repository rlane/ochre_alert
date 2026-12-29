import { UNIT_STRIDE_WORDS, UnitKind, UnitWord } from './abi';
import { defaultFormationDepth } from './gameCommand';
import type { SimBridge } from './simBridge';

export interface RememberedFormation {
  groupId: number;
  /** Target formation depth in rows per archetype. */
  depth: number;
  /** Spacing multiplier in `[1.0, 2.7]`. */
  spacingMult: number;
  /** Last facing direction in radians (used if destination equals current centroid). */
  facingRad: number;
}

export interface FormationBounds {
  maxGroup: number;
  numGroups: number;
  defaultDepth: number;
}

/** Computes max archetype group size, archetype count, and default ~square row depth for selected units. */
export function selectedFormationBounds(sim: SimBridge): FormationBounds {
  const u32 = sim.views.unitsU32;
  let nTank = 0;
  let nInf = 0;
  let nEng = 0;
  let nHeli = 0;
  for (let i = 0; i < sim.selection.count; i++) {
    const kind = (u32[sim.selection.indices[i] * UNIT_STRIDE_WORDS + UnitWord.MetaPacked] & 0xff) as UnitKind;
    if (kind === UnitKind.Tank) nTank++;
    else if (kind === UnitKind.Infantry) nInf++;
    else if (kind === UnitKind.Engineer) nEng++;
    else if (kind === UnitKind.Helicopter) nHeli++;
  }
  const groundCounts = [nTank, nInf, nEng].filter((n) => n > 0);
  if (groundCounts.length > 0) {
    const maxGroup = Math.max(...groundCounts);
    const numGroups = groundCounts.length;
    return { maxGroup, numGroups, defaultDepth: defaultFormationDepth(maxGroup, numGroups) };
  }
  const maxGroup = Math.max(1, nHeli);
  return { maxGroup, numGroups: 1, defaultDepth: defaultFormationDepth(maxGroup, 1) };
}

export interface FormationMemorySnapshot {
  nextGroupId: number;
  byUnitId: Array<[number, RememberedFormation]>;
  lastQueuedDest: Array<[number, { x: number; z: number }]>;
}

/**
 * Remembers the last explicit formation move per unit ID so simple right-click moves and
 * subsequent formation drags preserve the group's formation across casualties, sub-selections,
 * and control groups — while resetting to approximately square whenever unformed or
 * different-formation units are mixed in.
 */
export class FormationMemory {
  private nextGroupId = 1;
  private readonly byUnitId = new Map<number, RememberedFormation>();
  private readonly lastQueuedDest = new Map<number, { x: number; z: number }>();

  public record(
    unitIds: readonly number[],
    depth: number,
    spacingMult: number,
    facingRad: number
  ): void {
    if (unitIds.length === 0) return;
    const entry: RememberedFormation = {
      groupId: this.nextGroupId++,
      depth: Math.max(1, Math.round(depth)),
      spacingMult,
      facingRad,
    };
    for (const id of unitIds) {
      this.byUnitId.set(id, entry);
    }
  }

  /**
   * Returns the shared remembered formation if EVERY unit in `unitIds` came from the same prior
   * formation move; otherwise returns `null`.
   */
  public lookup(unitIds: readonly number[]): RememberedFormation | null {
    if (unitIds.length === 0) return null;
    const first = this.byUnitId.get(unitIds[0]);
    if (!first) return null;
    for (let i = 1; i < unitIds.length; i++) {
      const other = this.byUnitId.get(unitIds[i]);
      if (!other || other.groupId !== first.groupId) return null;
    }
    return first;
  }

  /** Records the destination of a move/formation order for shift-queued heading calculation. */
  public recordDestination(unitIds: readonly number[], x: number, z: number): void {
    for (const id of unitIds) {
      this.lastQueuedDest.set(id, { x, z });
    }
  }

  /** Returns the average last queued destination if all units share one (for Shift+RMB heading). */
  public lookupQueuedOrigin(unitIds: readonly number[]): { x: number; z: number } | null {
    if (unitIds.length === 0) return null;
    let sumX = 0;
    let sumZ = 0;
    let count = 0;
    for (const id of unitIds) {
      const dest = this.lastQueuedDest.get(id);
      if (dest) {
        sumX += dest.x;
        sumZ += dest.z;
        count++;
      }
    }
    if (count === 0) return null;
    return { x: sumX / count, z: sumZ / count };
  }

  public clearDestinations(unitIds: readonly number[]): void {
    for (const id of unitIds) this.lastQueuedDest.delete(id);
  }

  public clear(): void {
    this.byUnitId.clear();
    this.lastQueuedDest.clear();
  }

  public exportState(): FormationMemorySnapshot {
    return {
      nextGroupId: this.nextGroupId,
      byUnitId: Array.from(this.byUnitId.entries(), ([id, f]) => [id, { ...f }]),
      lastQueuedDest: Array.from(this.lastQueuedDest.entries(), ([id, p]) => [id, { ...p }]),
    };
  }

  public restoreState(snap: FormationMemorySnapshot | undefined): void {
    this.byUnitId.clear();
    this.lastQueuedDest.clear();
    if (!snap) {
      this.nextGroupId = 1;
      return;
    }
    this.nextGroupId = Math.max(1, snap.nextGroupId | 0);
    for (const [id, f] of snap.byUnitId) this.byUnitId.set(id, { ...f });
    for (const [id, p] of snap.lastQueuedDest) this.lastQueuedDest.set(id, { ...p });
  }
}
