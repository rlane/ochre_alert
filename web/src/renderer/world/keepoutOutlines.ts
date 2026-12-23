import * as THREE from 'three';
import {
  BUILDING_FOOTPRINTS,
  BuildingFlags,
  BuildingKind,
  SAME_TEAM_BUILDING_KEEPOUT_TILES,
} from '../../bridge/abi';
import { BuildingRecord } from '../../bridge/records';
import type { SimBridge } from '../../bridge/simBridge';
import type { StrategicIsoCamera } from '../camera';
import { LineBuffer } from '../instancing';
import type { BuildGhostState } from '../vfx/placementOverlays';
import type { VisibleSurface } from './surface';

const LIFT = 0.22;

/** While the player places a building: how near to the team's other buildings it can't be. */
export class KeepoutOutlines {
  private readonly building = new BuildingRecord();
  private readonly lines = new LineBuffer(
    2048,
    new THREE.LineBasicMaterial({
      color: 0xffb703,
      transparent: true,
      opacity: 0.38,
      depthWrite: false,
      polygonOffset: true,
      polygonOffsetFactor: -7,
      polygonOffsetUnits: -7,
    }),
    13
  );

  constructor(
    private readonly sim: SimBridge,
    private readonly camera: StrategicIsoCamera,
    private readonly surface: VisibleSurface
  ) {}

  public get mesh(): THREE.Object3D {
    return this.lines.mesh;
  }

  public update(ghost: BuildGhostState): void {
    this.lines.begin();
    if (ghost.active) {
      const { sim, camera } = this;
      const count = sim.getBuildingCount();
      for (let i = 0; i < count; i++) {
        const building = this.building.read(sim.views, i);
        const { x, z } = building;
        const isNear =
          Math.hypot(x - ghost.x, z - ghost.z) <= 52 ||
          Math.hypot(x - camera.targetX, z - camera.targetZ) <= 58;
        if (isNear && this.keepsOut(building)) this.addOutline(building);
      }
    }
    this.lines.flush();
  }

  private keepsOut(building: BuildingRecord): boolean {
    return (
      building.has(BuildingFlags.Alive) &&
      !building.has(BuildingFlags.Ruined) &&
      building.team === this.sim.localTeamId &&
      (building.kind === BuildingKind.Barracks ||
        building.kind === BuildingKind.Factory ||
        building.kind === BuildingKind.Helipad)
    );
  }

  private addOutline({ kind, x, z }: BuildingRecord): void {
    const [sizeX, sizeZ] = BUILDING_FOOTPRINTS[kind];
    const halfX = sizeX * 0.5 + SAME_TEAM_BUILDING_KEEPOUT_TILES;
    const halfZ = sizeZ * 0.5 + SAME_TEAM_BUILDING_KEEPOUT_TILES;
    const west = Math.max(1, x - halfX);
    const east = Math.min(this.sim.getMapWidth() - 2, x + halfX);
    const north = Math.max(1, z - halfZ);
    const south = Math.min(this.sim.getMapHeight() - 2, z + halfZ);
    this.addEdge(west, north, east, north);
    this.addEdge(east, north, east, south);
    this.addEdge(east, south, west, south);
    this.addEdge(west, south, west, north);
  }

  /** A line that follows the ground. */
  private addEdge(fromX: number, fromZ: number, toX: number, toZ: number): void {
    const length = Math.hypot(toX - fromX, toZ - fromZ);
    const steps = Math.max(2, Math.min(16, Math.ceil(length / 2)));
    let x = fromX;
    let z = fromZ;
    let y = this.surface.markHeight(x, z, LIFT);
    for (let step = 1; step <= steps; step++) {
      const nextX = fromX + ((toX - fromX) * step) / steps;
      const nextZ = fromZ + ((toZ - fromZ) * step) / steps;
      const nextY = this.surface.markHeight(nextX, nextZ, LIFT);
      this.lines.add(x, y, z, nextX, nextY, nextZ);
      x = nextX;
      y = nextY;
      z = nextZ;
    }
  }
}
