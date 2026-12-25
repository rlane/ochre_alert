import { BuildingFlags, BuildingKind } from '../../bridge/abi';
import { BUILDING_FOOTPRINTS } from '../../bridge/generated/balance';
import { BuildingRecord } from '../../bridge/records';
import type { SimBridge } from '../../bridge/simBridge';

export interface WatchedBuilding {
  kind: BuildingKind;
  x: number;
  y: number;
  z: number;
  /** Tiles along x and z. */
  sizeX: number;
  sizeZ: number;
  /** Model of a civilian building: see `looks.ts`. */
  look: number;
  /** Whether the player saw it when it was last there. */
  wasVisible: boolean;
  /** Whether its first smoke has been shown. */
  isBurning: boolean;
  lastFrame: number;
}

/**
 * Remembers which buildings stand, to notice when one is gone. The simulation says so as well,
 * but only in the tick in which it happens, and a frame can skip ticks.
 */
export class BuildingWatch {
  /** Changes whenever a building appears or is gone. */
  public version = 0;
  private readonly buildings = new Map<number, WatchedBuilding>();
  private readonly record = new BuildingRecord();

  /** Those that stood when they were last looked at. */
  public get standing(): Iterable<WatchedBuilding> {
    return this.buildings.values();
  }

  /** Call every frame for each building, and for ruins. Returns nothing for new ruins. */
  public see(
    building: BuildingRecord,
    isVisible: boolean,
    frame: number
  ): WatchedBuilding | undefined {
    let watched = this.buildings.get(building.id);
    if (!building.has(BuildingFlags.Ruined)) {
      watched ??= this.add(building);
      watched.lastFrame = frame;
    }
    if (watched) watched.wasVisible = isVisible;
    return watched;
  }

  /** Calls `onFallen` for those that weren't seen in this frame, and forgets them. */
  public takeFallen(frame: number, onFallen: (building: WatchedBuilding) => void): void {
    for (const [id, building] of this.buildings) {
      if (building.lastFrame === frame) continue;
      this.buildings.delete(id);
      this.version++;
      onFallen(building);
    }
  }

  /** Call when other buildings replace the present ones, so that these don't count as fallen. */
  public forget(): void {
    this.buildings.clear();
    this.version++;
  }

  /** Starts anew with the buildings that stand now, as if they had been there for a while. */
  public restart(sim: SimBridge, frame: number): void {
    this.forget();
    const count = sim.getBuildingCount();
    for (let i = 0; i < count; i++) {
      const building = this.record.read(sim.views, i);
      if (!building.has(BuildingFlags.Alive) || building.has(BuildingFlags.Ruined)) continue;
      const watched = this.add(building);
      watched.lastFrame = frame;
      watched.isBurning = building.hpRatio < 0.5;
    }
  }

  private add({ id, kind, sizeX, sizeZ, look, x, y, z }: BuildingRecord): WatchedBuilding {
    const watched: WatchedBuilding = {
      kind,
      x,
      y,
      z,
      sizeX: sizeX || BUILDING_FOOTPRINTS[kind][0],
      sizeZ: sizeZ || BUILDING_FOOTPRINTS[kind][1],
      look,
      wasVisible: false,
      isBurning: false,
      lastFrame: 0,
    };
    this.buildings.set(id, watched);
    this.version++;
    return watched;
  }
}
