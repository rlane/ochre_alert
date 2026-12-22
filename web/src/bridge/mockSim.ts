import {
  ABI_VERSION,
  BUILDING_STRIDE_WORDS,
  BuildingFlags,
  BuildingKind,
  BuildingWord,
  COMMAND_RING_CAPACITY,
  COMMAND_STRIDE_WORDS,
  CommandFlags,
  CommandRingHeaderWord,
  CommandType,
  CommandWord,
  DEFAULT_MAP_HEIGHT,
  DEFAULT_MAP_WIDTH,
  FowState,
  HeaderWord,
  MAX_BUILDINGS,
  MAX_PROJECTILES,
  MAX_SCRAP,
  MAX_UNITS,
  PROJECTILE_STRIDE_WORDS,
  ProjectileFlags,
  ProjectileKind,
  ProjectileWord,
  SCRAP_STRIDE_WORDS,
  SIM_TICK_DT,
  ScrapFlags,
  ScrapWord,
  SimFlags,
  TerrainKind,
  UNIT_STRIDE_WORDS,
  UnitFlags,
  UnitKind,
  UnitWord,
  packBuildingFlagsSize,
  packProjectileMeta,
  packScrapValue,
  packU16x2,
  packU8x4,
  type SnapshotViews,
} from './abi';
import type { MapFeatures } from './mapFeatures';

function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * Local zero-allocation typed-array fallback simulator conforming byte-for-byte
 * to `docs/WASM_BRIDGE_ABI.md` (v1).
 *
 * Drives 2,000 moving units (Engineers, Infantry with Fortified rings, Tanks with
 * independent rotating turrets, Helicopters with altitude & rocket counts) across
 * a 256x256 terrain map with bases, forests, cliffs, river + 3 bridges, civilian
 * towns, scrap wreckage, and live frontline tracers/shells.
 */
export class MockTypedArraySim {
  private readonly v: SnapshotViews;
  private unitCount = 2000;
  private buildingCount = 0;
  private scrapCount = 0;
  private projectileCount = 0;
  private readonly isSkirmish: boolean;

  // Auxiliary SoA arrays for AI waypoints & player orders (zero per-tick allocations)
  public readonly orderTargetX = new Float32Array(MAX_UNITS);
  public readonly orderTargetZ = new Float32Array(MAX_UNITS);
  public readonly hasPlayerOrder = new Uint8Array(MAX_UNITS);

  private readonly homeX = new Float32Array(MAX_UNITS);
  private readonly homeZ = new Float32Array(MAX_UNITS);
  private readonly unitSpeed = new Float32Array(MAX_UNITS);
  private readonly unitPhase = new Float32Array(MAX_UNITS);

  private tickCount = 0;
  private simTimeSec = 0;
  private paused = false;
  private credits = 1500;
  private readonly rand = mulberry32(0x1337c0de);

  constructor(views: SnapshotViews, skirmishMode = false) {
    this.v = views;
    this.isSkirmish = skirmishMode;
    this.unitCount = skirmishMode ? 2 : 2000;
    this.initHeader();
    this.generateTerrain();
    if (skirmishMode) {
      this.spawnSkirmishFallback();
    } else {
      this.spawnBuildings();
      this.spawnScrap();
      this.spawnUnits();
    }
  }

  public getCredits(): number {
    return Math.floor(this.credits);
  }

  public getMapFeatures(): MapFeatures {
    const riverPts = [];
    for (let x = 0; x <= DEFAULT_MAP_WIDTH; x += 8) {
      const z = this.riverCenterZ(x);
      const isTown = Math.abs(x - 128) < 28;
      riverPts.push({
        x,
        z,
        half_width: 6.5,
        bank_style: (isTown ? 'UrbanSeawall' : 'NaturalBank') as 'UrbanSeawall' | 'NaturalBank',
      });
    }
    const bridgeXs = [58, 128, 198];
    const bridges = bridgeXs.map((bx) => {
      const rz = this.riverCenterZ(bx);
      return {
        x0: bx,
        z0: rz - 8.5,
        x1: bx,
        z1: rz + 8.5,
        width: 5.5,
        deck_height: 1.65,
        ramp_len: 2.8,
        style: 'StoneArch' as const,
        screen_angle_deg: -32,
      };
    });
    const roads = bridgeXs.map((bx) => ({
      kind: 'Highway' as const,
      width: 4.4,
      points: [
        [bx, 24],
        [bx, 232],
      ] as [number, number][],
      crosswalks: [],
    }));
    return {
      schema_version: 1,
      biome: 'Temperate',
      rivers: [{ points: riverPts }],
      roads,
      junctions: [],
      bridges,
      plazas: [
        { x: 128, z: this.riverCenterZ(128) - 18, half_x: 12, half_z: 8, angle_rad: 0 },
        { x: 128, z: this.riverCenterZ(128) + 18, half_x: 12, half_z: 8, angle_rad: 0 },
      ],
      cliffs: [],
      forests: [],
      rocks: [],
    };
  }

  private initHeader(): void {
    const hu = this.v.headerU32;
    const hf = this.v.headerF32;
    hu[HeaderWord.AbiVersion] = ABI_VERSION;
    hu[HeaderWord.Tick] = 0;
    hf[HeaderWord.SimTimeSec] = 0;
    hf[HeaderWord.TickDtSec] = SIM_TICK_DT;
    hu[HeaderWord.MapWidth] = DEFAULT_MAP_WIDTH;
    hu[HeaderWord.MapHeight] = DEFAULT_MAP_HEIGHT;
    hu[HeaderWord.UnitCount] = this.unitCount;
    hu[HeaderWord.BuildingCount] = 0;
    hu[HeaderWord.ScrapCount] = 0;
    hu[HeaderWord.ProjectileCount] = 0;
    hu[HeaderWord.MaxUnits] = MAX_UNITS;
    hu[HeaderWord.MaxBuildings] = MAX_BUILDINGS;
    hu[HeaderWord.MaxScrap] = MAX_SCRAP;
    hu[HeaderWord.MaxProjectiles] = MAX_PROJECTILES;
    hf[HeaderWord.LastTickMs] = 0;
    hu[HeaderWord.SimFlags] = this.isSkirmish ? 0 : SimFlags.DemoWorld;

    this.v.cmdHeader[CommandRingHeaderWord.WriteIdx] = 0;
    this.v.cmdHeader[CommandRingHeaderWord.ReadIdx] = 0;
    this.v.cmdHeader[CommandRingHeaderWord.Capacity] = COMMAND_RING_CAPACITY;
    this.v.cmdHeader[CommandRingHeaderWord.StrideWords] = COMMAND_STRIDE_WORDS;
  }

  public sampleHeight(x: number, z: number): number {
    const ix = Math.max(0, Math.min(DEFAULT_MAP_WIDTH - 1, x | 0));
    const iz = Math.max(0, Math.min(DEFAULT_MAP_HEIGHT - 1, z | 0));
    return this.v.terrainHeights[iz * DEFAULT_MAP_WIDTH + ix];
  }

  private riverCenterZ(x: number): number {
    return 128 + Math.sin(x * 0.032) * 16 + Math.cos(x * 0.015) * 8;
  }

  private generateTerrain(): void {
    const heights = this.v.terrainHeights;
    const types = this.v.terrainTypes;
    const fow = this.v.fowGrid;
    const bridgeXs = [58, 128, 198];

    for (let z = 0; z < DEFAULT_MAP_HEIGHT; z++) {
      for (let x = 0; x < DEFAULT_MAP_WIDTH; x++) {
        const idx = z * DEFAULT_MAP_WIDTH + x;
        const rcz = this.riverCenterZ(x);
        const distRiver = Math.abs(z - rcz);

        let h =
          1.4 +
          Math.sin(x * 0.045) * Math.cos(z * 0.045) * 1.1 +
          Math.sin((x + z) * 0.025) * 0.8;

        const ridgeLeft = Math.exp(-((x - 26) * (x - 26) + (z - 128) * (z - 128)) / 420);
        const ridgeRight = Math.exp(-((x - 230) * (x - 230) + (z - 128) * (z - 128)) / 420);
        h += (ridgeLeft + ridgeRight) * 5.2;

        const dBase0 = Math.hypot(x - 42, z - 44);
        const dBase1 = Math.hypot(x - 214, z - 212);
        const dTown0 = Math.hypot(x - 128, z - 86);
        const dTown1 = Math.hypot(x - 128, z - 170);

        if (dBase0 < 30 || dBase1 < 30) h = 1.8;
        else if (dTown0 < 20 || dTown1 < 20) h = 1.9;

        let kind: TerrainKind = TerrainKind.Open;

        if (distRiver < 9.5) {
          let onBridge = false;
          for (let b = 0; b < bridgeXs.length; b++) {
            if (Math.abs(x - bridgeXs[b]) < 4.5) {
              onBridge = true;
              break;
            }
          }
          if (onBridge) {
            kind = TerrainKind.Bridge;
            h = 1.45;
          } else {
            kind = TerrainKind.Water;
            h = -1.2 + Math.max(0, (distRiver - 6) * 0.25);
          }
        } else {
          const onCentralHighway = Math.abs(x - 128) < 2.6 && z > 32 && z < 224;
          const onWestBridgeRoad = Math.abs(x - 58) < 2.4 && z > 44 && z < 212;
          const onEastBridgeRoad = Math.abs(x - 198) < 2.4 && z > 44 && z < 212;
          const onNorthRoad = Math.abs(z - 44) < 2.5 && x >= 40 && x <= 198;
          const onSouthRoad = Math.abs(z - 212) < 2.5 && x >= 58 && x <= 216;
          const onTownCross =
            (Math.abs(z - 86) < 2.2 || Math.abs(z - 170) < 2.2) && x >= 58 && x <= 198;

          if (
            onCentralHighway ||
            onWestBridgeRoad ||
            onEastBridgeRoad ||
            onNorthRoad ||
            onSouthRoad ||
            onTownCross
          ) {
            kind = TerrainKind.Road;
            h = Math.max(1.5, h * 0.6 + 0.8);
          } else if (h > 4.2) {
            kind = TerrainKind.Cliff;
          } else {
            const fNoise =
              Math.sin(x * 0.14) * Math.cos(z * 0.14) +
              Math.sin(x * 0.06 - z * 0.09) * 0.7;
            if (
              fNoise > 0.72 &&
              dBase0 > 28 &&
              dBase1 > 28 &&
              dTown0 > 18 &&
              dTown1 > 18 &&
              distRiver > 12
            ) {
              kind = TerrainKind.Forest;
            }
          }
        }

        heights[idx] = h;
        types[idx] = kind;
        fow[idx] = FowState.Visible;
      }
    }
  }

  private pushBuilding(
    kind: BuildingKind,
    team: number,
    owner: number,
    x: number,
    z: number,
    fpX: number,
    fpZ: number,
    hpRatio = 1.0,
    buildProgress = 1.0,
    garrison = 0,
    extraFlags = BuildingFlags.None
  ): void {
    const idx = this.buildingCount++;
    const base = idx * BUILDING_STRIDE_WORDS;
    const f32 = this.v.buildingsF32;
    const u32 = this.v.buildingsU32;
    f32[base + BuildingWord.PosX] = x;
    f32[base + BuildingWord.PosY] = this.sampleHeight(x, z);
    f32[base + BuildingWord.PosZ] = z;
    f32[base + BuildingWord.HpRatio] = hpRatio;
    f32[base + BuildingWord.BuildProgress] = buildProgress;
    u32[base + BuildingWord.EntityId] = 10000 + idx;
    u32[base + BuildingWord.MetaPacked] = packU8x4(kind, team, owner, garrison);
    u32[base + BuildingWord.FlagsSize] = packBuildingFlagsSize(
      BuildingFlags.Alive | extraFlags,
      fpX,
      fpZ
    );
  }

  private spawnBuildings(): void {
    // Team 0 (Allied Blue) Main Base + Forward Staging
    this.pushBuilding(BuildingKind.Barracks, 0, 0, 34, 38, 4, 4, 1.0, 1.0, 0, BuildingFlags.Producing);
    this.pushBuilding(BuildingKind.Barracks, 0, 1, 50, 34, 4, 4, 0.95);
    this.pushBuilding(BuildingKind.Factory, 0, 0, 38, 52, 5, 5, 1.0, 1.0, 0, BuildingFlags.Producing);
    this.pushBuilding(BuildingKind.Factory, 0, 2, 54, 52, 5, 5, 0.88);
    this.pushBuilding(BuildingKind.Helipad, 0, 0, 26, 48, 4, 4, 1.0, 1.0, 0, BuildingFlags.ReloadingHeli);
    this.pushBuilding(BuildingKind.Helipad, 0, 1, 26, 60, 4, 4, 1.0);
    this.pushBuilding(BuildingKind.Barracks, 0, 3, 94, 72, 4, 4, 0.82);
    this.pushBuilding(BuildingKind.Factory, 0, 3, 166, 70, 5, 5, 0.92);
    this.pushBuilding(BuildingKind.Helipad, 0, 4, 184, 54, 4, 4, 1.0);

    // Team 1 (Crimson Red) Main Base + Forward Staging
    this.pushBuilding(BuildingKind.Barracks, 1, 16, 222, 218, 4, 4, 1.0, 1.0, 0, BuildingFlags.Producing);
    this.pushBuilding(BuildingKind.Barracks, 1, 17, 206, 222, 4, 4, 0.96);
    this.pushBuilding(BuildingKind.Factory, 1, 16, 218, 204, 5, 5, 1.0, 1.0, 0, BuildingFlags.Producing);
    this.pushBuilding(BuildingKind.Factory, 1, 18, 202, 204, 5, 5, 0.91);
    this.pushBuilding(BuildingKind.Helipad, 1, 16, 230, 208, 4, 4, 1.0, 1.0, 0, BuildingFlags.ReloadingHeli);
    this.pushBuilding(BuildingKind.Helipad, 1, 17, 230, 196, 4, 4, 1.0);
    this.pushBuilding(BuildingKind.Barracks, 1, 19, 162, 184, 4, 4, 0.79);
    this.pushBuilding(BuildingKind.Factory, 1, 19, 90, 186, 5, 5, 0.89);
    this.pushBuilding(BuildingKind.Helipad, 1, 20, 72, 202, 4, 4, 1.0);

    // Destructible Civilian Towns
    const townCenters: Array<[number, number]> = [
      [128, 86],
      [128, 170],
      [58, 102],
      [198, 154],
    ];
    for (const [cx, cz] of townCenters) {
      for (let i = 0; i < 14; i++) {
        const angle = (i / 14) * Math.PI * 2 + (this.rand() - 0.5) * 0.25;
        const rad = 5.5 + (i % 3) * 4.5 + this.rand() * 2.5;
        const bx = cx + Math.cos(angle) * rad;
        const bz = cz + Math.sin(angle) * rad;
        if (Math.abs(bx - 128) < 4 || Math.abs(bz - 86) < 3.5 || Math.abs(bz - 170) < 3.5) {
          continue;
        }
        const isLarge = i % 3 === 0;
        this.pushBuilding(
          isLarge ? BuildingKind.CivilianLarge : BuildingKind.CivilianSmall,
          255,
          255,
          bx,
          bz,
          isLarge ? 5 : 3,
          isLarge ? 4 : 3,
          0.55 + this.rand() * 0.45,
          1.0,
          i % 4 === 0 ? 4 : 0
        );
      }
    }

    // Neutral Strategic Oil Derricks (capturable by Engineer for +1 credit/s per player)
    this.pushBuilding(BuildingKind.OilDerrick, 255, 255, 112, 128, 4, 4, 1.0, 1.0, 255);
    this.pushBuilding(BuildingKind.OilDerrick, 255, 255, 144, 128, 4, 4, 1.0, 1.0, 255);

    this.v.headerU32[HeaderWord.BuildingCount] = this.buildingCount;
  }

  private spawnScrap(): void {
    const f32 = this.v.scrapF32;
    const u32 = this.v.scrapU32;
    const zones: Array<[number, number]> = [
      [128, 114],
      [128, 142],
      [58, 118],
      [198, 138],
      [96, 104],
      [160, 152],
    ];
    for (let i = 0; i < 96; i++) {
      const [zx, zz] = zones[i % zones.length];
      const sx = zx + (this.rand() - 0.5) * 26;
      const sz = zz + (this.rand() - 0.5) * 18;
      const t = this.v.terrainTypes[(sz | 0) * DEFAULT_MAP_WIDTH + (sx | 0)];
      if (t === TerrainKind.Water) continue;
      const idx = this.scrapCount++;
      const base = idx * SCRAP_STRIDE_WORDS;
      const srcKind =
        i % 5 === 0 ? UnitKind.Helicopter : i % 2 === 0 ? UnitKind.Tank : UnitKind.Infantry;
      const value = srcKind === UnitKind.Helicopter ? 325 : srcKind === UnitKind.Tank ? 200 : 40;
      f32[base + ScrapWord.PosX] = sx;
      f32[base + ScrapWord.PosY] = this.sampleHeight(sx, sz);
      f32[base + ScrapWord.PosZ] = sz;
      f32[base + ScrapWord.Rotation] = this.rand() * Math.PI * 2;
      u32[base + ScrapWord.EntityId] = 20000 + idx;
      u32[base + ScrapWord.ValuePacked] = packScrapValue(value, srcKind, ScrapFlags.Active);
    }
    this.v.headerU32[HeaderWord.ScrapCount] = this.scrapCount;
  }

  private spawnSkirmishFallback(): void {
    // Player 0 (Team 0, Human) starts with 1 idle Engineer at (38, 40)
    // Player 1 (Team 1, AI) starts with 1 Engineer at (218, 216)
    const f32 = this.v.unitsF32;
    const u32 = this.v.unitsU32;
    const starts: Array<[number, number, number, number]> = [
      [0, 0, 38, 40],
      [1, 1, 218, 216],
    ];
    for (let i = 0; i < starts.length; i++) {
      const [owner, team, x, z] = starts[i];
      const base = i * UNIT_STRIDE_WORDS;
      const y = this.sampleHeight(x, z);
      f32[base + UnitWord.PosX] = x;
      f32[base + UnitWord.PosY] = y;
      f32[base + UnitWord.PosZ] = z;
      f32[base + UnitWord.VelX] = 0;
      f32[base + UnitWord.VelZ] = 0;
      f32[base + UnitWord.HullHeading] = team === 0 ? Math.PI * 0.25 : -Math.PI * 0.75;
      f32[base + UnitWord.TurretHeading] = f32[base + UnitWord.HullHeading];
      f32[base + UnitWord.HpRatio] = 1.0;
      u32[base + UnitWord.EntityId] = i + 1;
      u32[base + UnitWord.MetaPacked] = packU8x4(UnitKind.Engineer, team, owner, 0);
      u32[base + UnitWord.Flags] = UnitFlags.Alive;
      u32[base + UnitWord.HpPacked] = packU16x2(60, 60);
      this.homeX[i] = x;
      this.homeZ[i] = z;
      this.orderTargetX[i] = x;
      this.orderTargetZ[i] = z;
      this.unitSpeed[i] = 4.2;
      this.unitPhase[i] = 0;
    }
    this.v.headerU32[HeaderWord.UnitCount] = this.unitCount;
    this.v.headerU32[HeaderWord.BuildingCount] = 0;
    this.v.headerU32[HeaderWord.ScrapCount] = 0;
  }

  private spawnUnits(): void {
    const f32 = this.v.unitsF32;
    const u32 = this.v.unitsU32;

    const team0Clusters: Array<[number, number, number]> = [
      [128, 108, 22],
      [58, 106, 18],
      [198, 108, 18],
      [96, 86, 22],
      [162, 88, 22],
      [48, 50, 24],
    ];
    const team1Clusters: Array<[number, number, number]> = [
      [128, 148, 22],
      [58, 150, 18],
      [198, 148, 18],
      [96, 168, 22],
      [162, 168, 22],
      [208, 206, 24],
    ];

    for (let i = 0; i < this.unitCount; i++) {
      const team = i < this.unitCount / 2 ? 0 : 1;
      const owner = team === 0 ? i % 8 : 16 + (i % 8);
      const r = this.rand();
      let kind: UnitKind;
      let speed: number;
      let maxHp: number;
      if (r < 0.08) {
        kind = UnitKind.Engineer;
        speed = 4.2;
        maxHp = 60;
      } else if (r < 0.56) {
        kind = UnitKind.Infantry;
        speed = 4.6;
        maxHp = 80;
      } else if (r < 0.85) {
        kind = UnitKind.Tank;
        speed = 6.2;
        maxHp = 550;
      } else {
        kind = UnitKind.Helicopter;
        speed = 11.5;
        maxHp = 260;
      }

      const clusters = team === 0 ? team0Clusters : team1Clusters;
      const c = clusters[i % clusters.length];

      let x = c[0] + (this.rand() - 0.5) * c[2] * 2;
      let z = c[1] + (this.rand() - 0.5) * c[2] * 1.4;
      x = Math.max(8, Math.min(DEFAULT_MAP_WIDTH - 8, x));
      z = Math.max(8, Math.min(DEFAULT_MAP_HEIGHT - 8, z));

      if (kind !== UnitKind.Helicopter) {
        const rcz = this.riverCenterZ(x);
        if (Math.abs(z - rcz) < 11) {
          z = team === 0 ? rcz - 13 - this.rand() * 8 : rcz + 13 + this.rand() * 8;
        }
      }

      const base = i * UNIT_STRIDE_WORDS;
      const groundH = this.sampleHeight(x, z);
      const alt = kind === UnitKind.Helicopter ? Math.max(groundH, 1.5) + 5.8 : groundH;
      const isFortified = kind === UnitKind.Infantry && i % 5 === 0;
      const rockets = kind === UnitKind.Helicopter ? i % 9 : 0; // 0..8
      // ABI heading = atan2(dz, dx): +PI/2 = South (+Z), -PI/2 = North (-Z)
      const heading = team === 0 ? Math.PI * 0.5 : -Math.PI * 0.5;
      const hpRatio = 0.55 + this.rand() * 0.45;
      const hp = Math.max(1, Math.round(maxHp * hpRatio));

      let flags = UnitFlags.Alive | (isFortified ? UnitFlags.Fortified : UnitFlags.Moving);
      if (kind === UnitKind.Helicopter && rockets === 0) {
        flags |= UnitFlags.LowAmmo;
      }

      f32[base + UnitWord.PosX] = x;
      f32[base + UnitWord.PosY] = alt;
      f32[base + UnitWord.PosZ] = z;
      f32[base + UnitWord.VelX] = 0;
      f32[base + UnitWord.VelZ] = 0;
      f32[base + UnitWord.HullHeading] = heading;
      f32[base + UnitWord.TurretHeading] = heading + (this.rand() - 0.5) * 0.8;
      f32[base + UnitWord.HpRatio] = hpRatio;
      u32[base + UnitWord.EntityId] = i + 1;
      u32[base + UnitWord.MetaPacked] = packU8x4(kind, team, owner, rockets);
      u32[base + UnitWord.Flags] = flags;
      u32[base + UnitWord.HpPacked] = packU16x2(hp, maxHp);

      this.homeX[i] = x;
      this.homeZ[i] = z;
      this.orderTargetX[i] = x + (this.rand() - 0.5) * 18;
      this.orderTargetZ[i] = z + (this.rand() - 0.5) * 18;
      this.unitSpeed[i] = speed * (0.9 + this.rand() * 0.2);
      this.unitPhase[i] = this.rand() * Math.PI * 2;
    }
  }

  private drainCommands(): void {
    const ch = this.v.cmdHeader;
    const capacity = ch[CommandRingHeaderWord.Capacity] || COMMAND_RING_CAPACITY;
    const mask = capacity - 1;
    const writeIdx = ch[CommandRingHeaderWord.WriteIdx];
    let readIdx = ch[CommandRingHeaderWord.ReadIdx];
    const cu = this.v.cmdRingU32;
    const cf = this.v.cmdRingF32;
    const unitU32 = this.v.unitsU32;
    const unitF32 = this.v.unitsF32;

    while (readIdx !== writeIdx) {
      const slot = (readIdx & mask) * COMMAND_STRIDE_WORDS;
      const cmdType = cu[slot + CommandWord.CmdType] as CommandType;
      const senderFlags = cu[slot + CommandWord.SenderFlags];
      const cmdFlags = (senderFlags >>> 16) & 0xffff;
      const targetEntityId = cu[slot + CommandWord.TargetEntityId];
      const param0 = cu[slot + CommandWord.Param0];
      const arg0 = cf[slot + CommandWord.Arg0];
      const arg1 = cf[slot + CommandWord.Arg1];
      const arg2 = cf[slot + CommandWord.Arg2];
      const arg3 = cf[slot + CommandWord.Arg3];

      if (cmdType === CommandType.ClearSelection) {
        for (let i = 0; i < this.unitCount; i++) {
          unitU32[i * UNIT_STRIDE_WORDS + UnitWord.Flags] &= ~UnitFlags.Selected;
        }
      } else if (cmdType === CommandType.SelectEntity) {
        const additive = (cmdFlags & CommandFlags.Additive) !== 0;
        const subtractive = (cmdFlags & CommandFlags.Subtractive) !== 0;
        if (!additive && !subtractive) {
          for (let i = 0; i < this.unitCount; i++) {
            unitU32[i * UNIT_STRIDE_WORDS + UnitWord.Flags] &= ~UnitFlags.Selected;
          }
        }
        if (targetEntityId > 0 && targetEntityId <= this.unitCount) {
          const idx = targetEntityId - 1;
          const fOff = idx * UNIT_STRIDE_WORDS + UnitWord.Flags;
          if (subtractive) {
            unitU32[fOff] &= ~UnitFlags.Selected;
          } else {
            unitU32[fOff] |= UnitFlags.Selected;
          }
        }
      } else if (cmdType === CommandType.SelectBox) {
        const additive = (cmdFlags & CommandFlags.Additive) !== 0;
        const minX = Math.min(arg0, arg2);
        const maxX = Math.max(arg0, arg2);
        const minZ = Math.min(arg1, arg3);
        const maxZ = Math.max(arg1, arg3);
        for (let i = 0; i < this.unitCount; i++) {
          const base = i * UNIT_STRIDE_WORDS;
          if (!additive) {
            unitU32[base + UnitWord.Flags] &= ~UnitFlags.Selected;
          }
          const ux = unitF32[base + UnitWord.PosX];
          const uz = unitF32[base + UnitWord.PosZ];
          if (ux >= minX && ux <= maxX && uz >= minZ && uz <= maxZ) {
            unitU32[base + UnitWord.Flags] |= UnitFlags.Selected;
          }
        }
      } else if (cmdType === CommandType.Move || cmdType === CommandType.AttackMove) {
        // Count selected units first for grid or formation-line placement
        let selTotal = 0;
        for (let i = 0; i < this.unitCount; i++) {
          if (unitU32[i * UNIT_STRIDE_WORDS + UnitWord.Flags] & UnitFlags.Selected) {
            selTotal++;
          }
        }
        if (selTotal > 0) {
          const isFormation = (cmdFlags & CommandFlags.Formation) !== 0;
          const cols = Math.max(1, Math.ceil(Math.sqrt(selTotal)));
          const spacing = arg3 > 0.5 ? arg3 : 2.4;
          const facing = arg2;
          const dirX = Math.cos(facing);
          const dirZ = Math.sin(facing);
          const perpX = -dirZ;
          const perpZ = dirX;
          const lineLen = Math.max(2.2, (selTotal - 1) * spacing);
          let k = 0;

          for (let i = 0; i < this.unitCount; i++) {
            const base = i * UNIT_STRIDE_WORDS;
            if ((unitU32[base + UnitWord.Flags] & UnitFlags.Selected) === 0) continue;

            let tx: number;
            let tz: number;
            if (isFormation) {
              const perRow = Math.max(2, Math.min(selTotal, 14));
              const row = (k / perRow) | 0;
              const col = k % perRow;
              const t = perRow === 1 ? 0 : col / (perRow - 1) - 0.5;
              tx = arg0 + dirX * t * Math.min(lineLen, perRow * spacing) - perpX * row * 2.5;
              tz = arg1 + dirZ * t * Math.min(lineLen, perRow * spacing) - perpZ * row * 2.5;
            } else {
              const col = k % cols;
              const row = (k / cols) | 0;
              tx = arg0 + (col - (cols - 1) * 0.5) * spacing;
              tz = arg1 + (row - Math.floor(selTotal / cols) * 0.5) * spacing;
            }

            tx = Math.max(4, Math.min(DEFAULT_MAP_WIDTH - 4, tx));
            tz = Math.max(4, Math.min(DEFAULT_MAP_HEIGHT - 4, tz));
            this.orderTargetX[i] = tx;
            this.orderTargetZ[i] = tz;
            this.homeX[i] = tx;
            this.homeZ[i] = tz;
            this.hasPlayerOrder[i] = 1;
            unitU32[base + UnitWord.Flags] =
              (unitU32[base + UnitWord.Flags] & ~UnitFlags.Fortified) | UnitFlags.Moving;
            k++;
          }
        }
      } else if (cmdType === CommandType.Stop) {
        for (let i = 0; i < this.unitCount; i++) {
          const base = i * UNIT_STRIDE_WORDS;
          if ((unitU32[base + UnitWord.Flags] & UnitFlags.Selected) === 0) continue;
          this.hasPlayerOrder[i] = 0;
          this.orderTargetX[i] = unitF32[base + UnitWord.PosX];
          this.orderTargetZ[i] = unitF32[base + UnitWord.PosZ];
          unitU32[base + UnitWord.Flags] &= ~UnitFlags.Moving;
        }
      } else if (cmdType === CommandType.ToggleFortify) {
        for (let i = 0; i < this.unitCount; i++) {
          const base = i * UNIT_STRIDE_WORDS;
          const flags = unitU32[base + UnitWord.Flags];
          if ((flags & UnitFlags.Selected) === 0) continue;
          const kind = (unitU32[base + UnitWord.MetaPacked] & 0xff) as UnitKind;
          if (kind !== UnitKind.Infantry) continue;
          const isFort = (flags & UnitFlags.Fortified) !== 0;
          if (param0 === 1) {
            if (!isFort) {
              this.hasPlayerOrder[i] = 0;
              unitU32[base + UnitWord.Flags] = (flags | UnitFlags.Fortified) & ~UnitFlags.Moving;
            }
          } else if (param0 === 2) {
            if (isFort) {
              unitU32[base + UnitWord.Flags] = flags & ~UnitFlags.Fortified;
            }
          } else if (isFort) {
            unitU32[base + UnitWord.Flags] = flags & ~UnitFlags.Fortified;
          } else {
            this.hasPlayerOrder[i] = 0;
            unitU32[base + UnitWord.Flags] = (flags | UnitFlags.Fortified) & ~UnitFlags.Moving;
          }
        }
      } else if (cmdType === CommandType.SetEngineerAuto) {
        const autoRep = (param0 & 1) !== 0;
        const autoScr = (param0 & 2) !== 0;
        for (let i = 0; i < this.unitCount; i++) {
          const base = i * UNIT_STRIDE_WORDS;
          const flags = unitU32[base + UnitWord.Flags];
          if ((flags & UnitFlags.Selected) === 0) continue;
          const kind = (unitU32[base + UnitWord.MetaPacked] & 0xff) as UnitKind;
          if (kind !== UnitKind.Engineer) continue;
          let next = flags & ~(UnitFlags.AutoRepair | UnitFlags.AutoScrap);
          if (autoRep) next |= UnitFlags.AutoRepair;
          if (autoScr) next |= UnitFlags.AutoScrap;
          unitU32[base + UnitWord.Flags] = next;
        }
      } else if (cmdType === CommandType.SetSimPaused) {
        this.paused = param0 !== 0;
      }

      readIdx = (readIdx + 1) >>> 0;
    }

    ch[CommandRingHeaderWord.ReadIdx] = readIdx;
  }

  public step(dt: number): void {
    const t0 = performance.now();
    this.drainCommands();

    if (this.paused) {
      this.v.headerU32[HeaderWord.SimFlags] = SimFlags.DemoWorld | SimFlags.Paused;
      return;
    }

    const clampedDt = Math.min(dt, 0.05);
    this.simTimeSec += clampedDt;
    this.tickCount++;
    this.credits += clampedDt * 10;

    const f32 = this.v.unitsF32;
    const u32 = this.v.unitsU32;
    const types = this.v.terrainTypes;
    const projF32 = this.v.projectilesF32;
    const projU32 = this.v.projectilesU32;
    let projIdx = 0;

    for (let i = 0; i < this.unitCount; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      const meta = u32[base + UnitWord.MetaPacked];
      const kind = (meta & 0xff) as UnitKind;
      const team = (meta >>> 8) & 0xff;
      let flags = u32[base + UnitWord.Flags];

      let x = f32[base + UnitWord.PosX];
      let z = f32[base + UnitWord.PosZ];
      let hullHeading = f32[base + UnitWord.HullHeading];
      let turretHeading = f32[base + UnitWord.TurretHeading];

      const fortified = (flags & UnitFlags.Fortified) !== 0;

      if (!fortified) {
        let gx = this.orderTargetX[i];
        let gz = this.orderTargetZ[i];
        const dx = gx - x;
        const dz = gz - z;
        const distSq = dx * dx + dz * dz;

        if (distSq < 1.2) {
          if (this.hasPlayerOrder[i]) {
            this.hasPlayerOrder[i] = 0;
            flags &= ~UnitFlags.Moving;
            f32[base + UnitWord.VelX] = 0;
            f32[base + UnitWord.VelZ] = 0;
          } else if (this.isSkirmish && ((meta >>> 16) & 0xff) === 0) {
            // Human Player 0 units stay strictly idle unless commanded by the player!
            flags &= ~UnitFlags.Moving;
            f32[base + UnitWord.VelX] = 0;
            f32[base + UnitWord.VelZ] = 0;
          } else {
            const phase =
              this.unitPhase[i] + this.simTimeSec * (kind === UnitKind.Helicopter ? 0.55 : 0.25);
            const patrolRadius =
              kind === UnitKind.Helicopter ? 28 : kind === UnitKind.Tank ? 14 : 9;
            gx = Math.max(
              8,
              Math.min(DEFAULT_MAP_WIDTH - 8, this.homeX[i] + Math.cos(phase) * patrolRadius)
            );
            gz = Math.max(
              8,
              Math.min(DEFAULT_MAP_HEIGHT - 8, this.homeZ[i] + Math.sin(phase * 0.83) * patrolRadius)
            );
            if (kind !== UnitKind.Helicopter) {
              const rcz = this.riverCenterZ(gx);
              if (Math.abs(gz - rcz) < 11.5) {
                gz = team === 0 ? rcz - 13 : rcz + 13;
              }
            }
            this.orderTargetX[i] = gx;
            this.orderTargetZ[i] = gz;
          }
        } else {
          const dist = Math.sqrt(distSq);
          const speed = this.unitSpeed[i];
          const nx = dx / dist;
          const nz = dz / dist;
          const stepDist = Math.min(dist, speed * clampedDt);
          const nextX = Math.max(3, Math.min(DEFAULT_MAP_WIDTH - 3, x + nx * stepDist));
          const nextZ = Math.max(3, Math.min(DEFAULT_MAP_HEIGHT - 3, z + nz * stepDist));

          const cellType = types[(nextZ | 0) * DEFAULT_MAP_WIDTH + (nextX | 0)];
          if (kind === UnitKind.Helicopter || cellType !== TerrainKind.Water) {
            x = nextX;
            z = nextZ;
            f32[base + UnitWord.VelX] = nx * speed;
            f32[base + UnitWord.VelZ] = nz * speed;
            flags |= UnitFlags.Moving;
          } else {
            this.orderTargetZ[i] = team === 0 ? z - 10 : z + 10;
            f32[base + UnitWord.VelX] = 0;
            f32[base + UnitWord.VelZ] = 0;
          }

          // ABI heading = atan2(dz, dx)
          const desiredHeading = Math.atan2(nz, nx);
          let diff = desiredHeading - hullHeading;
          while (diff > Math.PI) diff -= Math.PI * 2;
          while (diff < -Math.PI) diff += Math.PI * 2;
          const turnRate = kind === UnitKind.Tank ? 2.6 : kind === UnitKind.Helicopter ? 4.0 : 8.0;
          hullHeading += Math.max(-turnRate * clampedDt, Math.min(turnRate * clampedDt, diff));
        }
      } else {
        f32[base + UnitWord.VelX] = 0;
        f32[base + UnitWord.VelZ] = 0;
      }

      if (kind === UnitKind.Tank) {
        const enemyAimZ = team === 0 ? z + 30 : z - 30;
        const aimHeading =
          Math.atan2(enemyAimZ - z, 128 - x) + Math.sin(this.simTimeSec * 0.9 + this.unitPhase[i]) * 0.55;
        let tDiff = aimHeading - turretHeading;
        while (tDiff > Math.PI) tDiff -= Math.PI * 2;
        while (tDiff < -Math.PI) tDiff += Math.PI * 2;
        turretHeading += Math.max(-2.2 * clampedDt, Math.min(2.2 * clampedDt, tDiff));
      } else {
        turretHeading = hullHeading;
      }

      const curCell = types[(z | 0) * DEFAULT_MAP_WIDTH + (x | 0)];
      if (kind === UnitKind.Infantry && curCell === TerrainKind.Forest) {
        flags |= UnitFlags.Stealth;
      } else {
        flags &= ~UnitFlags.Stealth;
      }

      const groundH = this.sampleHeight(x, z);
      const y =
        kind === UnitKind.Helicopter
          ? Math.max(groundH, 1.5) + 5.6 + Math.sin(this.simTimeSec * 3.1 + this.unitPhase[i]) * 0.28
          : groundH;

      // Frontline ballistic tracers / shells near the contested river corridor
      if (
        projIdx < 120 &&
        kind !== UnitKind.Engineer &&
        Math.abs(z - 128) < 42 &&
        (i + this.tickCount) % 47 === 0
      ) {
        flags |= UnitFlags.Shooting;
        const pb = projIdx * PROJECTILE_STRIDE_WORDS;
        const range = kind === UnitKind.Tank ? 22 : kind === UnitKind.Helicopter ? 18 : 13;
        const shotHeading =
          kind === UnitKind.Tank ? turretHeading : team === 0 ? Math.PI * 0.5 : -Math.PI * 0.5;
        const ex = Math.max(2, Math.min(DEFAULT_MAP_WIDTH - 2, x + Math.cos(shotHeading) * range));
        const ez = Math.max(2, Math.min(DEFAULT_MAP_HEIGHT - 2, z + Math.sin(shotHeading) * range));
        const pKind =
          kind === UnitKind.Tank
            ? ProjectileKind.TankShell
            : kind === UnitKind.Helicopter
              ? ProjectileKind.HeliRocket
              : ProjectileKind.RifleTracer;

        projF32[pb + ProjectileWord.PosX] = ex;
        projF32[pb + ProjectileWord.PosY] = Math.max(0.4, this.sampleHeight(ex, ez) + 0.5);
        projF32[pb + ProjectileWord.PosZ] = ez;
        projF32[pb + ProjectileWord.PrevX] = x;
        projF32[pb + ProjectileWord.PrevY] = y + (kind === UnitKind.Tank ? 1.1 : 0.7);
        projF32[pb + ProjectileWord.PrevZ] = z;
        projU32[pb + ProjectileWord.MetaPacked] = packProjectileMeta(
          pKind,
          team,
          ProjectileFlags.Active
        );
        projF32[pb + ProjectileWord.AgeSec] = 0.05;
        projIdx++;
      } else {
        flags &= ~UnitFlags.Shooting;
      }

      f32[base + UnitWord.PosX] = x;
      f32[base + UnitWord.PosY] = y;
      f32[base + UnitWord.PosZ] = z;
      f32[base + UnitWord.HullHeading] = hullHeading;
      f32[base + UnitWord.TurretHeading] = turretHeading;
      u32[base + UnitWord.Flags] = flags;
    }

    this.projectileCount = projIdx;
    const hu = this.v.headerU32;
    const hf = this.v.headerF32;
    hu[HeaderWord.Tick] = this.tickCount;
    hf[HeaderWord.SimTimeSec] = this.simTimeSec;
    hu[HeaderWord.UnitCount] = this.unitCount;
    hu[HeaderWord.ProjectileCount] = this.projectileCount;
    hf[HeaderWord.LastTickMs] = performance.now() - t0;
    hu[HeaderWord.SimFlags] = SimFlags.DemoWorld;
  }
}
