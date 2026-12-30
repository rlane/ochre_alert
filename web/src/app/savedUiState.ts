import type { FormationMemorySnapshot } from '../bridge/formationMemory';
import {
  REWIND_TIER1_STEP,
  REWIND_TIER1_WINDOW,
  REWIND_TIER2A_STEP,
  REWIND_TIER2A_WINDOW,
  REWIND_TIER2B_STEP,
  REWIND_TIER2B_WINDOW,
  REWIND_TIER2C_STEP,
} from '../bridge/generated/balance';
import type { ControlGroupSnapshot } from '../input/inputController';
import type { SavedVisualState } from '../renderer/sceneRenderer';
import type { SavedBotThoughtsState } from '../ui/botThoughts';

export const SAVED_UI_STATE_VERSION = 1;

export interface SavedCameraState {
  targetX: number;
  targetZ: number;
  frustumHalfH: number;
}

/** Complete client-side UI & visual state persisted inside an `OASV` save-game blob. */
export interface SavedUiState {
  version: number;
  camera: SavedCameraState;
  controlGroups: ControlGroupSnapshot[];
  lastAlertPos: { x: number; z: number } | null;
  formationMemory: FormationMemorySnapshot;
  botThoughts: SavedBotThoughtsState;
  visuals: SavedVisualState;
}

export interface ClientRewindEntry {
  tick: number;
  controlGroups: ControlGroupSnapshot[];
  lastAlertPos: { x: number; z: number } | null;
  formationMemory: FormationMemorySnapshot;
  botThoughts: SavedBotThoughtsState;
}

/**
 * Mirrors the WASM `RewindHistory` thinning cadence for client-only state
 * (control groups, last alert pos, formation memory, bot thoughts) so rewinding
 * never hijacks recycled `entity_id`s.
 */
export class ClientRewindHistory {
  private readonly entries: ClientRewindEntry[] = [];
  private anchorTick = 0;

  public get length(): number {
    return this.entries.length;
  }

  public clear(): void {
    this.entries.length = 0;
    this.anchorTick = 0;
  }

  public seedAnchor(entry: ClientRewindEntry): void {
    this.entries.length = 0;
    this.anchorTick = entry.tick;
    this.entries.push(cloneEntry(entry));
  }

  public nextCaptureTick(simTick: number): number | null {
    const bucket = Math.floor(simTick / REWIND_TIER1_STEP) * REWIND_TIER1_STEP;
    if (bucket <= this.anchorTick) return null;
    const last = this.entries[this.entries.length - 1];
    return !last || bucket > last.tick ? bucket : null;
  }

  public shouldCapture(tick: number): boolean {
    return this.nextCaptureTick(tick) !== null;
  }

  public push(entry: ClientRewindEntry): void {
    const cloned = cloneEntry(entry);
    const idx = this.entries.findIndex((e) => e.tick >= cloned.tick);
    if (idx >= 0) {
      if (this.entries[idx].tick === cloned.tick) this.entries[idx] = cloned;
      else this.entries.splice(idx, 0, cloned);
    } else {
      this.entries.push(cloned);
    }
    this.thin(cloned.tick);
  }

  public bestAtOrBefore(targetTick: number): ClientRewindEntry | undefined {
    let best: ClientRewindEntry | undefined;
    for (const e of this.entries) {
      if (e.tick <= targetTick) best = e;
      else break;
    }
    return best ? cloneEntry(best) : undefined;
  }

  public truncateAfter(maxTick: number): void {
    while (this.entries.length > 0 && this.entries[this.entries.length - 1].tick > maxTick) {
      this.entries.pop();
    }
  }

  private thin(latestTick: number): void {
    for (let i = this.entries.length - 1; i >= 0; i--) {
      const t = this.entries[i].tick;
      if (t === this.anchorTick) continue;
      const age = Math.max(0, latestTick - t);
      const keep =
        age <= REWIND_TIER1_WINDOW
          ? t % REWIND_TIER1_STEP === 0
          : age <= REWIND_TIER2A_WINDOW
            ? t % REWIND_TIER2A_STEP === 0
            : age <= REWIND_TIER2B_WINDOW
              ? t % REWIND_TIER2B_STEP === 0 || t % REWIND_TIER2C_STEP === 0
              : t % REWIND_TIER2C_STEP === 0;
      if (!keep) this.entries.splice(i, 1);
    }
  }
}

function cloneEntry(e: ClientRewindEntry): ClientRewindEntry {
  return {
    tick: e.tick,
    controlGroups: e.controlGroups.map((g) => ({
      group: g.group,
      unitIds: [...g.unitIds],
      buildingIds: [...g.buildingIds],
    })),
    lastAlertPos: e.lastAlertPos ? { ...e.lastAlertPos } : null,
    formationMemory: {
      nextGroupId: e.formationMemory.nextGroupId,
      byUnitId: e.formationMemory.byUnitId.map(([id, f]) => [id, { ...f }]),
      lastQueuedDest: e.formationMemory.lastQueuedDest.map(([id, p]) => [id, { ...p }]),
    },
    botThoughts: {
      lines: e.botThoughts.lines.map((l) => ({ thought: { ...l.thought }, ageMs: l.ageMs })),
      waiting: e.botThoughts.waiting.map((t) => ({ ...t })),
      shownTexts: [...e.botThoughts.shownTexts],
    },
  };
}
