import {
  BUILDING_STRIDE_WORDS,
  BuildingFlags,
  BuildingKind,
  BuildingWord,
  CommandFlags,
  CommandType,
  MAX_UNITS,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
  isCivilian,
} from './abi';
import { isProductionBuilding } from './production';
import { isAboard } from './records';
import type { SimBridge } from './simBridge';
import type { BuildingInfo } from './snapshotReader';

/** What was left of a group when it was selected again. */
export interface SelectedGroup {
  survivingIds: number[];
  centroidX: number;
  centroidZ: number;
}

function groupOf(survivingIds: number[], sumX: number, sumZ: number): SelectedGroup {
  const n = Math.max(1, survivingIds.length);
  return { survivingIds, centroidX: sumX / n, centroidZ: sumZ / n };
}

/** How many of the selected units of a kind have a mode on. */
export interface ModeCount {
  count: number;
  any: boolean;
  all: boolean;
}

/**
 * The units or buildings that the player has selected; never both.
 *
 * The flag in each unit's record is what counts, so that the local simulation (which also needs to
 * know) and the renderer agree. Changes are written to the current snapshot at once, and also sent
 * to the local simulation, which keeps them in later ones. In multiplayer `NetClient` keeps them.
 */
export class Selection {
  /** Indices into the unit records; the first `count` are valid until the next snapshot. */
  public readonly indices = new Uint32Array(MAX_UNITS);
  public count = 0;
  public readonly buildingIds: number[] = [];
  private readonly buildingIdSet = new Set<number>();
  /** Used only in `refresh`, and kept to avoid garbage every frame. */
  private readonly liveBuildingIds = new Set<number>();

  constructor(private readonly sim: SimBridge) {}

  // --- Reading ---

  /** The first selected building, or 0. */
  public get buildingId(): number {
    return this.buildingIds[0] ?? 0;
  }

  public hasBuilding(entityId: number): boolean {
    return entityId > 0 && this.buildingIdSet.has(entityId);
  }

  /** Entity IDs of the selected units. */
  public unitIds(): number[] {
    const u32 = this.sim.views.unitsU32;
    const ids: number[] = [];
    for (let i = 0; i < this.count; i++) {
      const id = u32[this.indices[i] * UNIT_STRIDE_WORDS + UnitWord.EntityId];
      if (id > 0) ids.push(id);
    }
    return ids;
  }

  public unitIdsOfKind(kind: UnitKind): number[] {
    const u32 = this.sim.views.unitsU32;
    return this.basesOfKind(kind)
      .map((base) => u32[base + UnitWord.EntityId])
      .filter((id) => id > 0);
  }

  /** Where in the unit records the selected units of a kind start. */
  public basesOfKind(kind: UnitKind): number[] {
    const u32 = this.sim.views.unitsU32;
    const bases: number[] = [];
    for (let i = 0; i < this.count; i++) {
      const base = this.indices[i] * UNIT_STRIDE_WORDS;
      if ((u32[base + UnitWord.MetaPacked] & 0xff) === kind) bases.push(base);
    }
    return bases;
  }

  /** How many of the selected units of a kind have `flag` set. */
  public countMode(kind: UnitKind, flag: UnitFlags): ModeCount {
    const u32 = this.sim.views.unitsU32;
    const bases = this.basesOfKind(kind);
    const on = bases.filter((base) => (u32[base + UnitWord.Flags] & flag) !== 0).length;
    return { count: bases.length, any: on > 0, all: on > 0 && on === bases.length };
  }

  /** The player's selected buildings that produce units, or will once they are finished. */
  public productionBuildings(): BuildingInfo[] {
    return this.buildingIds
      .map((id) => this.sim.findBuildingById(id))
      .filter(
        (b): b is BuildingInfo =>
          b !== null && b.owner === this.sim.localPlayerId && isProductionBuilding(b.kind)
      );
  }

  // --- Changing ---

  public clear(): void {
    this.clearInSnapshot();
    this.sim.pushLocalCommand({ type: CommandType.ClearSelection });
  }

  /** Forgets client-side selection mirrors without mutating snapshot flags. */
  public reset(): void {
    this.count = 0;
    this.buildingIds.length = 0;
    this.buildingIdSet.clear();
  }

  private clearInSnapshot(): void {
    this.clearBuildings();
    const u32 = this.sim.views.unitsU32;
    for (let i = 0; i < this.sim.getUnitCount(); i++) {
      u32[i * UNIT_STRIDE_WORDS + UnitWord.Flags] &= ~UnitFlags.Selected;
    }
    this.count = 0;
  }

  private clearBuildings(): void {
    this.buildingIds.length = 0;
    this.buildingIdSet.clear();
    const u32 = this.sim.views.buildingsU32;
    for (let i = 0; i < this.sim.getBuildingCount(); i++) {
      u32[i * BUILDING_STRIDE_WORDS + BuildingWord.FlagsSize] &= ~BuildingFlags.Selected;
    }
  }

  /** Selects or deselects one unit. Call `refresh` after the last one. */
  public setUnit(unitIndex: number, selected: boolean): void {
    if (this.buildingIds.length > 0) this.clearBuildings();
    const u32 = this.sim.views.unitsU32;
    const base = unitIndex * UNIT_STRIDE_WORDS;
    if (selected) {
      u32[base + UnitWord.Flags] |= UnitFlags.Selected;
    } else {
      u32[base + UnitWord.Flags] &= ~UnitFlags.Selected;
    }
    this.sim.pushLocalCommand({
      type: CommandType.SelectEntity,
      flags: selected ? CommandFlags.Additive : CommandFlags.Subtractive,
      targetId: u32[base + UnitWord.EntityId],
    });
  }

  /** Selects a building. With `additive`, adds it to or removes it from the selected ones. */
  public selectBuilding(buildingId: number, additive = false): void {
    if (buildingId <= 0) {
      if (!additive) this.clear();
      return;
    }
    if (!additive || this.count > 0) this.clear();
    if (this.buildingIdSet.has(buildingId)) {
      this.buildingIdSet.delete(buildingId);
      this.buildingIds.splice(this.buildingIds.indexOf(buildingId), 1);
      this.setBuildingFlag(buildingId, false);
    } else {
      this.buildingIds.push(buildingId);
      this.buildingIdSet.add(buildingId);
      this.setBuildingFlag(buildingId, true);
    }
    this.sim.pushLocalCommand({
      type: CommandType.SelectBuilding,
      flags: additive ? CommandFlags.ShiftQueue : CommandFlags.None,
      targetId: buildingId,
    });
  }

  private setBuildingFlag(buildingId: number, selected: boolean): void {
    const building = this.sim.findBuildingById(buildingId);
    if (!building) return;
    const word = building.index * BUILDING_STRIDE_WORDS + BuildingWord.FlagsSize;
    if (selected) {
      this.sim.views.buildingsU32[word] |= BuildingFlags.Selected;
    } else {
      this.sim.views.buildingsU32[word] &= ~BuildingFlags.Selected;
    }
  }

  /** Selects a control group of buildings. */
  public selectBuildings(buildingIds: readonly number[]): SelectedGroup {
    this.clear();
    const wanted = new Set<number>(buildingIds);
    const { buildingsF32: f32, buildingsU32: u32 } = this.sim.views;
    const survivingIds: number[] = [];
    let sumX = 0;
    let sumZ = 0;
    for (let i = 0; i < this.sim.getBuildingCount(); i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      const entityId = u32[b + BuildingWord.EntityId];
      const isAlive = (u32[b + BuildingWord.FlagsSize] & BuildingFlags.Alive) !== 0;
      if (!isAlive || !wanted.has(entityId)) continue;
      const meta = u32[b + BuildingWord.MetaPacked];
      const kind = (meta & 0xff) as BuildingKind;
      const canSelect = this.sim.canSelect((meta >>> 16) & 0xff);
      const isInspectable =
        isCivilian(kind) || kind === BuildingKind.OilDerrick || kind === BuildingKind.Bridge;
      if (!canSelect && !isInspectable) continue;

      this.selectBuilding(entityId, survivingIds.length > 0);
      survivingIds.push(entityId);
      sumX += f32[b + BuildingWord.PosX];
      sumZ += f32[b + BuildingWord.PosZ];
    }
    return groupOf(survivingIds, sumX, sumZ);
  }

  /** Selects a control group of units, all at once so that no snapshot shows a part of them. */
  public selectUnits(entityIds: readonly number[]): SelectedGroup {
    this.clearInSnapshot();
    const survivingIds: number[] = [];
    let sumX = 0;
    let sumZ = 0;
    const wanted = new Set<number>(entityIds);
    const { unitsF32: f32, unitsU32: u32 } = this.sim.views;
    for (let i = 0; i < this.sim.getUnitCount(); i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const flags = u32[base + UnitWord.Flags];
      const meta = u32[base + UnitWord.MetaPacked];
      // Docked vehicles count, so that Move or Stop can pull them out.
      if ((flags & UnitFlags.Alive) === 0 || isAboard(meta & 0xff, flags)) continue;
      const owner = (meta >>> 16) & 0xff;
      const entityId = u32[base + UnitWord.EntityId];
      if (!this.sim.canSelect(owner) || !wanted.has(entityId)) continue;

      u32[base + UnitWord.Flags] |= UnitFlags.Selected;
      survivingIds.push(entityId);
      sumX += f32[base + UnitWord.PosX];
      sumZ += f32[base + UnitWord.PosZ];
    }
    if (this.sim.hasLocalSim) {
      this.sim.request('select_entity_ids', { ids: Uint32Array.from(survivingIds) }).catch(() => {
        // The simulation was stopped, and the selection with it.
      });
    }
    this.refresh();
    return groupOf(survivingIds, sumX, sumZ);
  }

  /** Narrows the current unit selection to `kind`, or removes `kind` when `exclude` is true. */
  public filterByKind(kind: UnitKind, exclude = false): void {
    const u32 = this.sim.views.unitsU32;
    const kept: number[] = [];
    for (let i = 0; i < this.count; i++) {
      const base = this.indices[i] * UNIT_STRIDE_WORDS;
      const matches = (u32[base + UnitWord.MetaPacked] & 0xff) === kind;
      if (exclude ? !matches : matches) {
        const id = u32[base + UnitWord.EntityId];
        if (id > 0) kept.push(id);
      }
    }
    if (kept.length === 0) {
      this.clear();
    } else {
      this.selectUnits(kept);
    }
  }

  /** Call every frame: finds the selected units again, and drops buildings that are gone. */
  public refresh(): void {
    const u32 = this.sim.views.unitsU32;
    const unitCount = this.sim.getUnitCount();
    let n = 0;
    for (let i = 0; i < unitCount; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const flags = u32[base + UnitWord.Flags];
      const isSelected =
        (flags & (UnitFlags.Alive | UnitFlags.Selected)) ===
        (UnitFlags.Alive | UnitFlags.Selected);
      if (isSelected && !isAboard(u32[base + UnitWord.MetaPacked] & 0xff, flags)) {
        this.indices[n++] = i;
      }
    }
    this.count = n;
    if (this.buildingIds.length > 0) this.dropLostBuildings();
  }

  /** Rebuilds BOTH unit and building selection strictly from snapshot flags (after save/rewind). */
  public syncFromSnapshot(): void {
    this.buildingIds.length = 0;
    this.buildingIdSet.clear();
    const bu32 = this.sim.views.buildingsU32;
    const bldgCount = this.sim.getBuildingCount();
    for (let i = 0; i < bldgCount; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      const flags = bu32[b + BuildingWord.FlagsSize];
      if ((flags & (BuildingFlags.Alive | BuildingFlags.Selected)) === (BuildingFlags.Alive | BuildingFlags.Selected)) {
        const id = bu32[b + BuildingWord.EntityId];
        if (id > 0) {
          this.buildingIds.push(id);
          this.buildingIdSet.add(id);
        }
      }
    }
    this.refresh();
  }

  private dropLostBuildings(): void {
    const u32 = this.sim.views.buildingsU32;
    this.liveBuildingIds.clear();
    for (let i = 0; i < this.sim.getBuildingCount(); i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      if ((u32[b + BuildingWord.FlagsSize] & BuildingFlags.Alive) !== 0) {
        this.liveBuildingIds.add(u32[b + BuildingWord.EntityId]);
      }
    }
    let kept = 0;
    for (const id of this.buildingIds) {
      if (this.liveBuildingIds.has(id)) {
        this.buildingIds[kept++] = id;
      } else {
        this.buildingIdSet.delete(id);
      }
    }
    this.buildingIds.length = kept;
  }
}
