import {
  BUILDING_STRIDE_WORDS,
  BuildingWord,
  FowState,
  HeaderWord,
  createLocalSnapshotViews,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitWord,
  type BuildingKind,
  type SnapshotViews,
  type UnitKind,
} from './abi';

export interface BuildingInfo {
  index: number;
  entityId: number;
  kind: BuildingKind;
  team: number;
  owner: number;
  x: number;
  y: number;
  z: number;
  hpRatio: number;
  buildProgress: number;
  garrison: number;
  /** `BuildingFlags` */
  flags: number;
}

/** Reads the current snapshot, wherever it comes from. */
export class SnapshotReader {
  /** Replaced whenever there is a new snapshot, so don't keep a reference across frames. */
  public views: SnapshotViews = createLocalSnapshotViews(true);

  public findBuildingById(entityId: number): BuildingInfo | null {
    if (entityId === 0) return null;
    const count = this.getBuildingCount();
    const f32 = this.views.buildingsF32;
    const u32 = this.views.buildingsU32;
    for (let i = 0; i < count; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      if (u32[b + BuildingWord.EntityId] === entityId) {
        const meta = u32[b + BuildingWord.MetaPacked];
        return {
          index: i,
          entityId,
          kind: (meta & 0xff) as BuildingKind,
          team: (meta >>> 8) & 0xff,
          owner: (meta >>> 16) & 0xff,
          garrison: (meta >>> 24) & 0xff,
          x: f32[b + BuildingWord.PosX],
          y: f32[b + BuildingWord.PosY],
          z: f32[b + BuildingWord.PosZ],
          hpRatio: f32[b + BuildingWord.HpRatio],
          buildProgress: f32[b + BuildingWord.BuildProgress],
          flags: u32[b + BuildingWord.FlagsSize] & 0xffff,
        };
      }
    }
    return null;
  }

  /** How many units of a kind are in a building's garrison, among those that the player can see. */
  public countInside(building: BuildingInfo, kind: UnitKind): number {
    const { unitsF32: f32, unitsU32: u32 } = this.views;
    let count = 0;
    for (let i = 0; i < this.getUnitCount(); i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const isInside =
        (u32[base + UnitWord.Flags] & UnitFlags.Garrisoned) !== 0 &&
        (u32[base + UnitWord.MetaPacked] & 0xff) === kind &&
        // They are at its center.
        Math.abs(f32[base + UnitWord.PosX] - building.x) < 0.5 &&
        Math.abs(f32[base + UnitWord.PosZ] - building.z) < 0.5;
      if (isInside) count++;
    }
    return count;
  }

  public getUnitCount(): number {
    return this.views.headerU32[HeaderWord.UnitCount];
  }

  public getBuildingCount(): number {
    return this.views.headerU32[HeaderWord.BuildingCount];
  }

  public getScrapCount(): number {
    return this.views.headerU32[HeaderWord.ScrapCount];
  }

  public getProjectileCount(): number {
    return this.views.headerU32[HeaderWord.ProjectileCount];
  }

  public getMapWidth(): number {
    return this.views.headerU32[HeaderWord.MapWidth] || 256;
  }

  public getMapHeight(): number {
    return this.views.headerU32[HeaderWord.MapHeight] || 256;
  }

  public getTick(): number {
    return this.views.headerU32[HeaderWord.Tick];
  }

  public getSimTimeSec(): number {
    return this.views.headerF32[HeaderWord.SimTimeSec];
  }

  public getLastTickMs(): number {
    return this.views.headerF32[HeaderWord.LastTickMs];
  }

  public getFowStateAt(x: number, z: number): FowState {
    const w = this.getMapWidth();
    const h = this.getMapHeight();
    const fow = this.views.fowGrid;
    if (w <= 0 || h <= 0 || fow.length < w * h) return FowState.Visible;
    const ix = Math.max(0, Math.min(w - 1, Math.floor(x)));
    const iz = Math.max(0, Math.min(h - 1, Math.floor(z)));
    return fow[iz * w + ix];
  }

  public sampleHeight(x: number, z: number): number {
    const w = this.getMapWidth();
    const h = this.getMapHeight();
    if (w <= 0 || h <= 0) return 0;
    const cx = Math.max(0, Math.min(w - 1, x));
    const cz = Math.max(0, Math.min(h - 1, z));
    const x0 = Math.floor(cx);
    const z0 = Math.floor(cz);
    const x1 = Math.min(w - 1, x0 + 1);
    const z1 = Math.min(h - 1, z0 + 1);
    const fx = cx - x0;
    const fz = cz - z0;
    const heights = this.views.terrainHeights;
    const h00 = heights[z0 * w + x0] ?? 0;
    const h10 = heights[z0 * w + x1] ?? h00;
    const h01 = heights[z1 * w + x0] ?? h00;
    const h11 = heights[z1 * w + x1] ?? h00;
    const hx0 = h00 + (h10 - h00) * fx;
    const hx1 = h01 + (h11 - h01) * fx;
    return hx0 + (hx1 - hx0) * fz;
  }
}
