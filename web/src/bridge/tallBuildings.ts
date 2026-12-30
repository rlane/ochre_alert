import { BuildingFlags, BuildingKind, isCivilian, UnitKind } from './abi';
import { roofHeightOf } from './looks';
import { BuildingRecord } from './records';
import type { SimBridge } from './simBridge';

/** Roof heights of the plain buildings that helicopters would otherwise fly through. */
const ROOF_Y: Partial<Record<BuildingKind, number>> = {
  [BuildingKind.CivilianBlock]: 5.3,
  [BuildingKind.CivilianTower]: 8.2,
};
/** Between a roof and a helicopter above it. */
const CLEARANCE = 1;
const REFRESH_MS = 100;
/** How long a helicopter stays up after a building collapses, and then takes to come down. */
const HOLD_MS = 200;
const DESCENT_MS = 900;

interface TallBuilding {
  x: number;
  z: number;
  halfX: number;
  halfZ: number;
  roofY: number;
  seenAt: number;
}

/**
 * Helicopters fly low, but are drawn rising over tall buildings. This never changes the
 * simulation.
 */
export class TallBuildings {
  private readonly buildings = new Map<number, TallBuilding>();
  private readonly record = new BuildingRecord();
  private refreshedAt = -Infinity;

  constructor(private readonly sim: SimBridge) {}

  public reset(): void {
    this.buildings.clear();
    this.refreshedAt = -Infinity;
  }

  /** The height at which to draw a unit. Only differs from `y` for helicopters. */
  public drawnY(kind: UnitKind, x: number, y: number, z: number): number {
    return kind === UnitKind.Helicopter ? y + this.lift(x, y, z) : y;
  }

  /** Depends only on the position, so that it changes smoothly as the helicopter moves. */
  public lift(x: number, y: number, z: number): number {
    const now = performance.now();
    if (now - this.refreshedAt > REFRESH_MS) this.refresh(now);
    let lift = 0;
    for (const b of this.buildings.values()) {
      const needed = b.roofY + CLEARANCE - y;
      if (needed <= lift) continue;
      const gap = Math.hypot(
        Math.max(0, Math.abs(x - b.x) - b.halfX),
        Math.max(0, Math.abs(z - b.z) - b.halfZ)
      );
      // All the way up while the rotor is over the edge of the roof, less in the next 4 tiles.
      const nearness = clamp01((5.5 - gap) / 4);
      const standing = clamp01(1 - (now - b.seenAt - HOLD_MS) / DESCENT_MS);
      const t = nearness * standing;
      lift = Math.max(lift, needed * t * t * (3 - 2 * t));
    }
    return lift;
  }

  private refresh(now: number): void {
    this.refreshedAt = now;
    const count = this.sim.getBuildingCount();
    for (let i = 0; i < count; i++) {
      const b = this.record.read(this.sim.views, i);
      const roofY = isCivilian(b.kind) ? (roofHeightOf(b.look) ?? ROOF_Y[b.kind]) : ROOF_Y[b.kind];
      if (!roofY || !b.has(BuildingFlags.Alive) || b.has(BuildingFlags.Ruined)) continue;
      this.buildings.set(b.id, {
        x: b.x,
        z: b.z,
        halfX: b.sizeX / 2,
        halfZ: b.sizeZ / 2,
        roofY: b.y + roofY,
        seenAt: now,
      });
    }
    for (const [id, { seenAt }] of this.buildings) {
      if (now - seenAt > HOLD_MS + DESCENT_MS) this.buildings.delete(id);
    }
  }
}

function clamp01(value: number): number {
  return Math.max(0, Math.min(1, value));
}
