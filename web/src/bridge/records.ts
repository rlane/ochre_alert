/**
 * The records of a snapshot, unpacked. To go through many without creating garbage, make one of
 * these and `read` each record into it.
 */

import {
  BUILDING_STRIDE_WORDS,
  BuildingWord,
  FX_EVENT_STRIDE_WORDS,
  HELI_AUX_PASSENGERS_SHIFT,
  FxEventWord,
  PROJECTILE_STRIDE_WORDS,
  ProjectileWord,
  SCRAP_STRIDE_WORDS,
  ScrapWord,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
  type BuildingFlags,
  type BuildingKind,
  type FxEventKind,
  type ProjectileKind,
  type SnapshotViews,
} from './abi';

/** Team and player number of what belongs to nobody. */
export const NOBODY = 255;

/** What the highest byte of a helicopter's `UnitWord.MetaPacked` says. */
export function heliRockets(aux: number): number {
  return aux & ((1 << HELI_AUX_PASSENGERS_SHIFT) - 1);
}

export function heliPassengers(aux: number): number {
  return aux >>> HELI_AUX_PASSENGERS_SHIFT;
}

/**
 * Whether a unit is in a civilian building or a helicopter, so that it takes no orders. A vehicle
 * in a factory or helipad does take them.
 */
export function isAboard(kind: UnitKind, flags: number): boolean {
  const isPerson = kind === UnitKind.Infantry || kind === UnitKind.Engineer;
  return (flags & (isPerson ? UnitFlags.Garrisoned | UnitFlags.Docked : UnitFlags.Garrisoned)) !== 0;
}

export class UnitRecord {
  public id = 0;
  public kind: UnitKind = UnitKind.Engineer;
  public team = 0;
  public owner = 0;
  public flags = 0;
  public x = 0;
  public y = 0;
  public z = 0;
  /** Distance per second. */
  public velX = 0;
  public velZ = 0;
  public hullHeading = 0;
  public turretHeading = 0;
  public hpRatio = 0;
  private aux = 0;

  public read(views: SnapshotViews, index: number): this {
    const { unitsF32: f32, unitsU32: u32 } = views;
    const base = index * UNIT_STRIDE_WORDS;
    const meta = u32[base + UnitWord.MetaPacked];
    this.id = u32[base + UnitWord.EntityId];
    this.kind = meta & 0xff;
    this.team = (meta >>> 8) & 0xff;
    this.owner = (meta >>> 16) & 0xff;
    this.aux = meta >>> 24;
    this.flags = u32[base + UnitWord.Flags];
    this.x = f32[base + UnitWord.PosX];
    this.y = f32[base + UnitWord.PosY];
    this.z = f32[base + UnitWord.PosZ];
    this.velX = f32[base + UnitWord.VelX];
    this.velZ = f32[base + UnitWord.VelZ];
    this.hullHeading = f32[base + UnitWord.HullHeading];
    this.turretHeading = f32[base + UnitWord.TurretHeading];
    this.hpRatio = f32[base + UnitWord.HpRatio];
    return this;
  }

  /** Whether it has any of `flags`. */
  public has(flags: UnitFlags): boolean {
    return (this.flags & flags) !== 0;
  }

  /** Of a helicopter. */
  public get rockets(): number {
    return heliRockets(this.aux);
  }

  /** How many are aboard a helicopter. Only to be shown to its own team. */
  public get passengers(): number {
    return heliPassengers(this.aux);
  }

  /** Of infantry: from 0 to 1. */
  public get fortifyProgress(): number {
    return this.aux / 255;
  }
}

export class BuildingRecord {
  public id = 0;
  public kind: BuildingKind = 0;
  public team = 0;
  public owner = 0;
  public flags = 0;
  public x = 0;
  public y = 0;
  public z = 0;
  public hpRatio = 0;
  /** Progress of the construction, or else of a repair, or of the capture of a derrick. */
  public progress = 0;
  /** Tiles along x and z. */
  public sizeX = 0;
  public sizeZ = 0;
  /** Model of a civilian building: see `looks.ts`. */
  public look = 0;
  private aux = 0;

  public read(views: SnapshotViews, index: number): this {
    const { buildingsF32: f32, buildingsU32: u32 } = views;
    const base = index * BUILDING_STRIDE_WORDS;
    const meta = u32[base + BuildingWord.MetaPacked];
    const flagsSize = u32[base + BuildingWord.FlagsSize];
    this.id = u32[base + BuildingWord.EntityId];
    this.kind = meta & 0xff;
    this.team = (meta >>> 8) & 0xff;
    this.owner = (meta >>> 16) & 0xff;
    this.aux = meta >>> 24;
    this.flags = flagsSize & 0xffff;
    this.sizeX = (flagsSize >>> 16) & 0xf;
    this.sizeZ = (flagsSize >>> 20) & 0xf;
    this.look = flagsSize >>> 24;
    this.x = f32[base + BuildingWord.PosX];
    this.y = f32[base + BuildingWord.PosY];
    this.z = f32[base + BuildingWord.PosZ];
    this.hpRatio = f32[base + BuildingWord.HpRatio];
    this.progress = f32[base + BuildingWord.BuildProgress];
    return this;
  }

  /** Whether it has any of `flags`. */
  public has(flags: BuildingFlags): boolean {
    return (this.flags & flags) !== 0;
  }

  /** How many are inside a civilian building. */
  public get garrison(): number {
    return this.aux;
  }

  /** The team that captures this derrick, or `NOBODY`. */
  public get capturingTeam(): number {
    return this.aux;
  }

  /** Progress of the unit in production, from 0 to 1. */
  public get productionProgress(): number {
    return this.aux / 255;
  }
}

export class ScrapRecord {
  public x = 0;
  public y = 0;
  public z = 0;
  public rotation = 0;
  public credits = 0;

  public read(views: SnapshotViews, index: number): this {
    const { scrapF32: f32, scrapU32: u32 } = views;
    const base = index * SCRAP_STRIDE_WORDS;
    this.x = f32[base + ScrapWord.PosX];
    this.y = f32[base + ScrapWord.PosY];
    this.z = f32[base + ScrapWord.PosZ];
    this.rotation = f32[base + ScrapWord.Rotation];
    this.credits = u32[base + ScrapWord.ValuePacked] & 0xffff;
    return this;
  }
}

export class ProjectileRecord {
  public kind: ProjectileKind = 0;
  public team = 0;
  public x = 0;
  public y = 0;
  public z = 0;
  /** Where it was a tick earlier. */
  public prevX = 0;
  public prevY = 0;
  public prevZ = 0;

  public read(views: SnapshotViews, index: number): this {
    const { projectilesF32: f32, projectilesU32: u32 } = views;
    const base = index * PROJECTILE_STRIDE_WORDS;
    const meta = u32[base + ProjectileWord.MetaPacked];
    this.kind = meta & 0xff;
    this.team = (meta >>> 8) & 0xff;
    this.x = f32[base + ProjectileWord.PosX];
    this.y = f32[base + ProjectileWord.PosY];
    this.z = f32[base + ProjectileWord.PosZ];
    this.prevX = f32[base + ProjectileWord.PrevX];
    this.prevY = f32[base + ProjectileWord.PrevY];
    this.prevZ = f32[base + ProjectileWord.PrevZ];
    return this;
  }
}

/** Something that happened in the last tick. What the fields mean depends on `kind`. */
export class FxEventRecord {
  public kind: FxEventKind = 0;
  /** Kind of the projectile, unit, alert, ping or strike. */
  public subKind = 0;
  public team = 0;
  public player = 0;
  public x = 0;
  public y = 0;
  public z = 0;
  public endX = 0;
  public endY = 0;
  public endZ = 0;
  public scale = 0;

  public read(views: SnapshotViews, index: number): this {
    const { fxEventsF32: f32, fxEventsU32: u32 } = views;
    const base = index * FX_EVENT_STRIDE_WORDS;
    const meta = u32[base + FxEventWord.MetaPacked];
    this.kind = meta & 0xff;
    this.subKind = (meta >>> 8) & 0xff;
    this.team = (meta >>> 16) & 0xff;
    this.player = meta >>> 24;
    this.x = f32[base + FxEventWord.PosX];
    this.y = f32[base + FxEventWord.PosY];
    this.z = f32[base + FxEventWord.PosZ];
    this.endX = f32[base + FxEventWord.EndX];
    this.endY = f32[base + FxEventWord.EndY];
    this.endZ = f32[base + FxEventWord.EndZ];
    this.scale = f32[base + FxEventWord.ScaleOrAge];
    return this;
  }
}
