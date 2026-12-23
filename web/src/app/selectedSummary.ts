import { UNIT_STRIDE_WORDS, UnitKind, UnitWord } from '../bridge/abi';
import type { SimBridge } from '../bridge/simBridge';

export interface SelectedSummary {
  unitCount: number;
  buildingId: number;
  byKind: { engineer: number; infantry: number; tank: number; helicopter: number };
  entityIds: number[];
}

/** Describes the selection for bug reports and browser tests. */
export function getSelectedSummary(sim: SimBridge): SelectedSummary {
  const byKind = { engineer: 0, infantry: 0, tank: 0, helicopter: 0 };
  const entityIds: number[] = [];
  const u32 = sim.views.unitsU32;
  for (let i = 0; i < sim.selection.count; i++) {
    const base = sim.selection.indices[i] * UNIT_STRIDE_WORDS;
    entityIds.push(u32[base + UnitWord.EntityId]);
    const kind = (u32[base + UnitWord.MetaPacked] & 0xff) as UnitKind;
    if (kind === UnitKind.Engineer) byKind.engineer++;
    else if (kind === UnitKind.Infantry) byKind.infantry++;
    else if (kind === UnitKind.Tank) byKind.tank++;
    else if (kind === UnitKind.Helicopter) byKind.helicopter++;
  }
  return {
    unitCount: sim.selection.count,
    buildingId: sim.selection.buildingId,
    byKind,
    entityIds,
  };
}
