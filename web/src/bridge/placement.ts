import {
  BUILDING_FOOTPRINTS,
  BUILDING_FOREST_CLEARANCE_TILES,
  BUILDING_STRIDE_WORDS,
  BuildingFlags,
  BuildingKind,
  BuildingWord,
  SAME_TEAM_BUILDING_KEEPOUT_TILES,
  TerrainKind,
} from './abi';
import { LiveQuery } from './liveQuery';
import { footprintTileBounds } from './placementRules';
import type { SimBridge } from './simBridge';

export interface PlacementCheck {
  valid: boolean;
  /** Why not. */
  reason: string;
}

/** Whether a building may go somewhere. */
export class BuildingPlacement {
  private readonly fromSim = new LiveQuery<{ key: string; canPlace: boolean } | null>(null);

  constructor(private readonly sim: SimBridge) {}

  public reset(): void {
    this.fromSim.reset(null);
  }

  /** Call every frame while the player looks for a site. `(x, z)` is the center. */
  public check(
    x: number,
    z: number,
    kind: BuildingKind,
    teamId = this.sim.localTeamId
  ): PlacementCheck {
    const gx = x | 0;
    const gz = z | 0;
    const local = this.checkSnapshot(gx, gz, kind, teamId);
    if (!this.sim.hasLocalSim) return local;

    const key = `${this.sim.getBuildingCount()}:${gx},${gz},${kind},${teamId}`;
    const answer = this.fromSim.get(key, async () => ({
      key,
      canPlace: await this.sim.request('can_place_building', { gx, gz, kind, teamId }),
    }));
    if (answer?.key === key && !answer.canPlace) {
      return { valid: false, reason: local.reason || 'Invalid placement' };
    }
    return local;
  }

  /**
   * Local mirror of `rts-sim::World::can_place_building_for_team` with descriptive reason:
   * - Open terrain, `river_sdf >= 0.75`, margin >= 3 from map border
   * - 4-tile Chebyshev forest clearance from every footprint cell
   * - 6-tile Chebyshev edge-to-edge keep-out from alive same-team Barracks/Factory/Helipad
   * - Non-overlap with all other alive buildings
   */
  private checkSnapshot(
    gx: number,
    gz: number,
    kind: BuildingKind,
    teamId: number
  ): PlacementCheck {
    const mapW = this.sim.getMapWidth();
    const mapH = this.sim.getMapHeight();
    const types = this.sim.views.terrainTypes;
    const riverSdf = this.sim.views.riverSdf;
    const hasRiverSdf = riverSdf !== null && riverSdf.length === mapW * mapH;
    const [fx, fz] = BUILDING_FOOTPRINTS[kind];
    const {
      minX: minFootX,
      maxX: maxFootX,
      minZ: minFootZ,
      maxZ: maxFootZ,
    } = footprintTileBounds(gx, gz, fx, fz);

    // 1. Footprint terrain + river SDF check
    for (let iz = minFootZ; iz <= maxFootZ; iz++) {
      if (iz < 3 || iz >= mapH - 3) {
        return { valid: false, reason: 'Too close to map edge' };
      }
      const row = iz * mapW;
      for (let ix = minFootX; ix <= maxFootX; ix++) {
        if (ix < 3 || ix >= mapW - 3) {
          return { valid: false, reason: 'Too close to map edge' };
        }
        const cell = types[row + ix] as TerrainKind;
        if (cell !== TerrainKind.Open) {
          if (cell === TerrainKind.Road || cell === TerrainKind.Bridge) {
            return { valid: false, reason: 'Cannot build on road or bridge' };
          }
          if (cell === TerrainKind.Forest) {
            return { valid: false, reason: 'Too close to forest (4-tile clearance required)' };
          }
          return { valid: false, reason: 'Blocked terrain (must build on open ground)' };
        }
        if (hasRiverSdf && riverSdf[row + ix] < 0.75) {
          return { valid: false, reason: 'Too close to river bank' };
        }
      }
    }

    // 2. 4-tile Chebyshev forest clearance around every footprint cell
    const fMinX = Math.max(0, minFootX - BUILDING_FOREST_CLEARANCE_TILES);
    const fMaxX = Math.min(mapW - 1, maxFootX + BUILDING_FOREST_CLEARANCE_TILES);
    const fMinZ = Math.max(0, minFootZ - BUILDING_FOREST_CLEARANCE_TILES);
    const fMaxZ = Math.min(mapH - 1, maxFootZ + BUILDING_FOREST_CLEARANCE_TILES);
    for (let iz = fMinZ; iz <= fMaxZ; iz++) {
      const row = iz * mapW;
      for (let ix = fMinX; ix <= fMaxX; ix++) {
        if ((types[row + ix] as TerrainKind) === TerrainKind.Forest) {
          return { valid: false, reason: 'Too close to forest (4-tile clearance required)' };
        }
      }
    }

    // 3. Existing buildings: 6-tile same-team keep-out + non-overlap with other structures
    const bCount = this.sim.getBuildingCount();
    const bf32 = this.sim.views.buildingsF32;
    const bu32 = this.sim.views.buildingsU32;
    const hxA = fx * 0.5;
    const hzA = fz * 0.5;
    for (let i = 0; i < bCount; i++) {
      const b = i * BUILDING_STRIDE_WORDS;
      const flagsSize = bu32[b + BuildingWord.FlagsSize];
      const bFlags = flagsSize & 0xffff;
      if ((bFlags & BuildingFlags.Alive) === 0 || (bFlags & BuildingFlags.Ruined) !== 0) continue;

      const meta = bu32[b + BuildingWord.MetaPacked];
      const bKind = (meta & 0xff) as BuildingKind;
      const bTeam = (meta >>> 8) & 0xff;
      const [bfx, bfz] = BUILDING_FOOTPRINTS[bKind];
      const hxB = bfx * 0.5;
      const hzB = bfz * 0.5;
      const dx = Math.abs(bf32[b + BuildingWord.PosX] - gx);
      const dz = Math.abs(bf32[b + BuildingWord.PosZ] - gz);
      const edgeGap = Math.max(dx - (hxA + hxB), dz - (hzA + hzB));

      const isTeamProd =
        bTeam === teamId &&
        (bKind === BuildingKind.Barracks ||
          bKind === BuildingKind.Factory ||
          bKind === BuildingKind.Helipad);
      if (isTeamProd) {
        if (edgeGap < SAME_TEAM_BUILDING_KEEPOUT_TILES) {
          return {
            valid: false,
            reason: 'Too close to friendly building (6-tile clearance required)',
          };
        }
      } else if (edgeGap < 0.0) {
        return { valid: false, reason: 'Site blocked by existing structure' };
      }
    }

    return { valid: true, reason: '' };
  }
}
