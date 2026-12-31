import { TerrainKind } from './abi';

/**
 * Exact TypeScript mirror of `crates/rts-sim/src/map_features.rs` (`MapFeatures`,
 * `schema_version: 1`, snake_case serde JSON from `SimBridge::map_features_json()`).
 */

export type BiomeKind =
  | 'Temperate'
  | 'Desert'
  | 'Snow'
  | 'IndustrialQuays'
  | 'Badlands'
  | 'TropicalAtoll';
export type RoadKind = 'Highway' | 'UrbanStreet' | 'DirtTrack' | 'BrickStreet';
export type ForestSpecies = 'Pine' | 'Broadleaf' | 'Mixed';

export type CropKind = 'grain' | 'corn';

/** Which crop stands on a field's `Crops` tiles, and which way its rows run (local x axis). */
export interface CropField {
  x: number;
  z: number;
  half_x: number;
  half_z: number;
  angle_rad: number;
  kind: CropKind;
}

export interface RiverPoint {
  x: number;
  z: number;
  half_width: number;
}

export interface RiverSpline {
  points: RiverPoint[];
}

export interface WaterBody {
  x: number;
  z: number;
  rx: number;
  rz: number;
  angle_rad: number;
  polygon?: [number, number][];
  is_island?: boolean;
}

export interface CrosswalkMarker {
  x: number;
  z: number;
  angle_rad: number;
  width: number;
}

export interface RoadPolyline {
  kind: RoadKind;
  width: number;
  points: [number, number][];
  crosswalks: CrosswalkMarker[];
}

export interface RoadJunctionArm {
  angle_rad: number;
  half_width: number;
  kind: RoadKind;
}

export interface RoadJunction {
  x: number;
  z: number;
  radius: number;
  arms: RoadJunctionArm[];
}

export interface BridgeSpan {
  x0: number;
  z0: number;
  x1: number;
  z1: number;
  width: number;
  deck_height: number;
  ramp_len: number;
  screen_angle_deg: number;
  infantry_only?: boolean;
  destructible?: boolean;
  destroyed?: boolean;
}

export interface FordSpan {
  x0: number;
  z0: number;
  x1: number;
  z1: number;
  width: number;
}

export interface UrbanPlaza {
  x: number;
  z: number;
  half_x: number;
  half_z: number;
  angle_rad: number;
}

export interface CliffRidge {
  x: number;
  z: number;
  rx: number;
  rz: number;
  angle_rad: number;
  top_height: number;
  ramp_angle_rad: number | null;
  extra_ramps?: number[];
  polygon?: [number, number][];
  ramp_portals?: [number, number, number][];
  allow_spawn?: boolean;
  flat_top?: boolean;
}

/** Round brick-paved village square (visual only). */
export interface RoundSquare {
  x: number;
  z: number;
  radius: number;
}

export interface MapFeatures {
  schema_version: number;
  biome: BiomeKind;
  ocean_base?: boolean;
  rivers: RiverSpline[];
  water_bodies?: WaterBody[];
  roads: RoadPolyline[];
  junctions: RoadJunction[];
  bridges: BridgeSpan[];
  fords?: FordSpan[];
  plazas: UrbanPlaza[];
  cliffs: CliffRidge[];
  forest_species: ForestSpecies;
  fields?: CropField[];
  round_squares?: RoundSquare[];
  /** Centres of low, visual-only fountains. */
  fountains?: [number, number][];
}

export function emptyMapFeatures(): MapFeatures {
  return {
    schema_version: 1,
    biome: 'Temperate',
    rivers: [],
    roads: [],
    junctions: [],
    bridges: [],
    plazas: [],
    cliffs: [],
    forest_species: 'Mixed',
  };
}

/** Initial neutral building on a map (civilian building or oil derrick), for ground decor placement. */
export interface MapBuilding {
  x: number;
  z: number;
  halfX: number;
  halfZ: number;
  /** Civilian design name, or `'oil-derrick'`. */
  design?: string;
}

interface RawMapBuilding {
  x: number;
  z: number;
  half_x: number;
  half_z: number;
  design?: string;
}

export function parseMapBuildingsJson(json: string | null | undefined): MapBuilding[] {
  if (!json || json.length < 2) return [];
  try {
    const parsed = JSON.parse(json) as unknown;
    if (!Array.isArray(parsed)) return [];
    const out: MapBuilding[] = [];
    for (const raw of parsed as RawMapBuilding[]) {
      if (
        typeof raw?.x !== 'number' ||
        typeof raw?.z !== 'number' ||
        typeof raw?.half_x !== 'number' ||
        typeof raw?.half_z !== 'number'
      ) {
        continue;
      }
      out.push({
        x: raw.x,
        z: raw.z,
        halfX: raw.half_x,
        halfZ: raw.half_z,
        ...(typeof raw.design === 'string' ? { design: raw.design } : {}),
      });
    }
    return out;
  } catch {
    return [];
  }
}

export function parseMapFeaturesJson(json: string | null | undefined): MapFeatures | null {
  if (!json || json.length < 2) return null;
  try {
    const parsed = JSON.parse(json) as Partial<MapFeatures>;
    return {
      schema_version: parsed.schema_version ?? 1,
      biome: parsed.biome ?? 'Temperate',
      ...(parsed.ocean_base ? { ocean_base: true } : {}),
      rivers: Array.isArray(parsed.rivers) ? parsed.rivers : [],
      ...(Array.isArray(parsed.water_bodies) ? { water_bodies: parsed.water_bodies } : {}),
      roads: Array.isArray(parsed.roads) ? parsed.roads : [],
      junctions: Array.isArray(parsed.junctions) ? parsed.junctions : [],
      bridges: Array.isArray(parsed.bridges) ? parsed.bridges : [],
      fords: Array.isArray(parsed.fords) ? parsed.fords : [],
      plazas: Array.isArray(parsed.plazas) ? parsed.plazas : [],
      cliffs: Array.isArray(parsed.cliffs) ? parsed.cliffs : [],
      forest_species: parsed.forest_species ?? 'Mixed',
      fields: Array.isArray(parsed.fields) ? parsed.fields : [],
      round_squares: Array.isArray(parsed.round_squares) ? parsed.round_squares : [],
      fountains: Array.isArray(parsed.fountains) ? parsed.fountains : [],
    };
  } catch {
    return null;
  }
}

/**
 * Computes a smooth fallback signed distance field (`< 0` inside water/bridge, `> 0` on land)
 * from `TerrainKind`, for when there is no `river_sdf` from the WASM module.
 */
export function computeFallbackRiverSdf(
  mapWidth: number,
  mapHeight: number,
  types: Uint8Array
): Float32Array {
  const n = mapWidth * mapHeight;
  const isWater = new Uint8Array(n);
  let hasWater = false;
  for (let i = 0; i < n; i++) {
    const k = types[i] as TerrainKind;
    if (k === TerrainKind.Water || k === TerrainKind.Bridge) {
      isWater[i] = 1;
      hasWater = true;
    }
  }
  const out = new Float32Array(n);
  if (!hasWater) {
    out.fill(20.0);
    return out;
  }

  // Two-pass chamfer distance transform (outward & inward), then 2-pass Gaussian blur for smooth curves
  const INF = 1e6;
  const dOut = new Float32Array(n);
  const dIn = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    dOut[i] = isWater[i] ? 0 : INF;
    dIn[i] = isWater[i] ? INF : 0;
  }

  const sweep = (d: Float32Array) => {
    for (let z = 0; z < mapHeight; z++) {
      for (let x = 0; x < mapWidth; x++) {
        const idx = z * mapWidth + x;
        let v = d[idx];
        if (x > 0) v = Math.min(v, d[idx - 1] + 1);
        if (z > 0) v = Math.min(v, d[idx - mapWidth] + 1);
        if (x > 0 && z > 0) v = Math.min(v, d[idx - mapWidth - 1] + 1.414);
        if (x + 1 < mapWidth && z > 0) v = Math.min(v, d[idx - mapWidth + 1] + 1.414);
        d[idx] = v;
      }
    }
    for (let z = mapHeight - 1; z >= 0; z--) {
      for (let x = mapWidth - 1; x >= 0; x--) {
        const idx = z * mapWidth + x;
        let v = d[idx];
        if (x + 1 < mapWidth) v = Math.min(v, d[idx + 1] + 1);
        if (z + 1 < mapHeight) v = Math.min(v, d[idx + mapWidth] + 1);
        if (x + 1 < mapWidth && z + 1 < mapHeight) v = Math.min(v, d[idx + mapWidth + 1] + 1.414);
        if (x > 0 && z + 1 < mapHeight) v = Math.min(v, d[idx + mapWidth - 1] + 1.414);
        d[idx] = v;
      }
    }
  };

  sweep(dOut);
  sweep(dIn);
  for (let i = 0; i < n; i++) {
    out[i] = isWater[i] ? -(dIn[i] - 0.5) : dOut[i] - 0.5;
  }

  // Smooth separable box blur (2 passes) so fallback shorelines never look stair-stepped
  const tmp = new Float32Array(n);
  for (let pass = 0; pass < 2; pass++) {
    for (let z = 0; z < mapHeight; z++) {
      const row = z * mapWidth;
      for (let x = 0; x < mapWidth; x++) {
        const xm = x > 0 ? x - 1 : x;
        const xp = x + 1 < mapWidth ? x + 1 : x;
        tmp[row + x] = (out[row + xm] + out[row + x] * 2 + out[row + xp]) * 0.25;
      }
    }
    for (let z = 0; z < mapHeight; z++) {
      const zm = z > 0 ? z - 1 : z;
      const zp = z + 1 < mapHeight ? z + 1 : z;
      const row = z * mapWidth;
      const rowM = zm * mapWidth;
      const rowP = zp * mapWidth;
      for (let x = 0; x < mapWidth; x++) {
        out[row + x] = (tmp[rowM + x] + tmp[row + x] * 2 + tmp[rowP + x]) * 0.25;
      }
    }
  }
  return out;
}
