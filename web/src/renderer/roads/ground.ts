import { TerrainKind } from '../../bridge/abi';
import { lerp, type Vec2 } from './geom2d';
import { WATER_LEVEL } from './roadProfile';

/** Below this distance to the river, a road doesn't follow the ground down into it. */
const RIVERBANK = 0.4;
const MIN_ROAD_HEIGHT_AT_RIVER = WATER_LEVEL + 0.55;
const MIN_PLAZA_HEIGHT = WATER_LEVEL + 0.25;

/** The ground on which roads are built. */
export class RoadGround {
  constructor(
    private readonly mapWidth: number,
    private readonly mapHeight: number,
    private readonly heights: Float32Array,
    /** Distance to the river, negative in it. */
    private readonly riverSdf: Float32Array,
    private readonly terrainTypes: Uint8Array
  ) {}

  public get width(): number {
    return this.mapWidth;
  }

  public get height(): number {
    return this.mapHeight;
  }

  public terrainHeight(p: Vec2): number {
    return this.interpolate(this.heights, p);
  }

  public distanceToRiver(p: Vec2): number {
    return this.interpolate(this.riverSdf, p);
  }

  public isWaterCell(p: Vec2): boolean {
    const x = Math.max(0, Math.min(this.mapWidth - 1, Math.trunc(p.x)));
    const z = Math.max(0, Math.min(this.mapHeight - 1, Math.trunc(p.z)));
    return this.terrainTypes[z * this.mapWidth + x] === TerrainKind.Water;
  }

  /** The base of a road, to which the lifts are added. */
  public roadBase(p: Vec2): number {
    const height = this.terrainHeight(p);
    return this.distanceToRiver(p) < RIVERBANK
      ? Math.max(MIN_ROAD_HEIGHT_AT_RIVER, height)
      : height;
  }

  public plazaBase(p: Vec2): number {
    return Math.max(MIN_PLAZA_HEIGHT, this.terrainHeight(p));
  }

  public plazaCurbBase(p: Vec2): number {
    return Math.max(MIN_PLAZA_HEIGHT, this.roadBase(p));
  }

  /** Interpolates between the four values around `p`. */
  public interpolate(values: Float32Array, p: Vec2): number {
    const { mapWidth, mapHeight } = this;
    const x = Math.max(0, Math.min(mapWidth - 1.001, p.x));
    const z = Math.max(0, Math.min(mapHeight - 1.001, p.z));
    const x0 = Math.trunc(x);
    const z0 = Math.trunc(z);
    const row = z0 * mapWidth;
    const nextRow = row + mapWidth;
    return lerp(
      lerp(values[row + x0], values[row + x0 + 1], x - x0),
      lerp(values[nextRow + x0], values[nextRow + x0 + 1], x - x0),
      z - z0
    );
  }
}
