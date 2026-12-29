import {
  BuildingFlags,
  BuildingWord,
  HeaderWord,
  UnitFlags,
  UnitWord,
  UNIT_STRIDE_WORDS,
  BUILDING_STRIDE_WORDS,
  SCRAP_STRIDE_WORDS,
  PROJECTILE_STRIDE_WORDS,
  TerrainKind,
  createLocalSnapshotViews,
  type SnapshotViews,
} from '../bridge/abi';
import type { BotThought } from '../bridge/aiCatalog';
import { showFlattenedCrops } from '../bridge/flattenedCrops';

export interface ReplayKeyframe {
  tick: number;
  simTimeSec: number;
  unitCount: number;
  buildingCount: number;
  scrapCount: number;
  projectileCount: number;
  unitsU32: Uint32Array;
  buildingsU32: Uint32Array;
  scrapU32: Uint32Array;
  projectilesU32: Uint32Array;
  /** Tiles of flattened crops. */
  flattenedCrops?: Uint32Array;
  /** What the bots thought since the previous keyframe. */
  thoughts?: BotThought[];
}

/**
 * Browser Replay Player & Keyframe Scrubber.
 * Supports recording keyframes from a live match OR loading an `.oareplay` / JSON
 * replay file, with play/pause, speed controls (0.5x..4x), and instant scrubbing.
 */
export class ReplayPlayer {
  public views: SnapshotViews;
  public keyframes: ReplayKeyframe[] = [];
  public currentIndex = 0;
  public playing = false;
  public speed = 1.0;

  private accumSec = 0;
  private newThoughts: BotThought[] = [];
  private readonly keyframeIntervalSec = 0.25;

  constructor() {
    this.views = createLocalSnapshotViews(true);
  }

  public get totalKeyframes(): number {
    return this.keyframes.length;
  }

  public get currentTick(): number {
    return this.keyframes[this.currentIndex]?.tick ?? 0;
  }

  public truncateAfterTick(maxTick: number): void {
    while (this.keyframes.length > 0 && this.keyframes[this.keyframes.length - 1].tick > maxTick) {
      this.keyframes.pop();
    }
    this.newThoughts = this.newThoughts.filter((t) => t.tick <= maxTick);
    this.currentIndex = Math.max(0, Math.min(this.currentIndex, this.keyframes.length - 1));
  }

  /** Stores a thought with the next keyframe captured. */
  public recordThought(thought: BotThought): void {
    this.newThoughts.push(thought);
  }

  /**
   * Captures a live snapshot keyframe from an active `SnapshotViews` (enables
   * instant in-browser match recording & replay scrubbing!).
   */
  public captureKeyframe(source: SnapshotViews): void {
    const unitCount = source.headerU32[HeaderWord.UnitCount];
    const buildingCount = source.headerU32[HeaderWord.BuildingCount];
    const scrapCount = source.headerU32[HeaderWord.ScrapCount];
    const projectileCount = source.headerU32[HeaderWord.ProjectileCount];

    if (this.keyframes.length === 0) {
      const srcW = source.headerU32[HeaderWord.MapWidth] || 256;
      const srcH = source.headerU32[HeaderWord.MapHeight] || 256;
      if (this.views.terrainHeights.length !== srcW * srcH) {
        this.views = createLocalSnapshotViews(true, srcW, srcH);
      }
      this.views.headerU32.set(source.headerU32);
      if (source.terrainHeights.length === this.views.terrainHeights.length) {
        this.views.terrainHeights.set(source.terrainHeights);
      }
      if (source.terrainTypes.length === this.views.terrainTypes.length) {
        this.views.terrainTypes.set(source.terrainTypes);
      }
      if (source.fowGrid.length === this.views.fowGrid.length) {
        this.views.fowGrid.set(source.fowGrid);
      }
    }

    this.keyframes.push({
      tick: source.headerU32[HeaderWord.Tick],
      simTimeSec: source.headerF32[HeaderWord.SimTimeSec],
      unitCount,
      buildingCount,
      scrapCount,
      projectileCount,
      unitsU32: source.unitsU32.slice(0, unitCount * UNIT_STRIDE_WORDS),
      buildingsU32: source.buildingsU32.slice(0, buildingCount * BUILDING_STRIDE_WORDS),
      scrapU32: source.scrapU32.slice(0, scrapCount * SCRAP_STRIDE_WORDS),
      projectilesU32: source.projectilesU32.slice(0, projectileCount * PROJECTILE_STRIDE_WORDS),
      flattenedCrops: this.findFlattenedCrops(source.terrainTypes),
      thoughts: this.newThoughts,
    });
    this.newThoughts = [];

    // Keep bounded in-memory ring of last 240 keyframes (~1 minute at 4 Hz)
    if (this.keyframes.length > 240) {
      this.keyframes.shift();
    }
  }

  private findFlattenedCrops(types: Uint8Array): Uint32Array {
    const tiles: number[] = [];
    for (let i = types.indexOf(TerrainKind.FlattenedCrops); i >= 0; ) {
      tiles.push(i);
      i = types.indexOf(TerrainKind.FlattenedCrops, i + 1);
    }
    // Usually nothing changed, and then the keyframes share the list.
    const last = this.keyframes.at(-1)?.flattenedCrops;
    const isSame = last?.length === tiles.length && last.every((tile, i) => tile === tiles[i]);
    return isSame ? last : Uint32Array.from(tiles);
  }

  public async loadFile(file: File): Promise<boolean> {
    try {
      const buf = await file.arrayBuffer();
      const bytes = new Uint8Array(buf);
      // JSON replay manifest support
      if (bytes[0] === 0x7b) {
        const parsed = JSON.parse(new TextDecoder().decode(bytes)) as {
          mapWidth?: number;
          mapHeight?: number;
          keyframes?: Array<{
            tick: number;
            simTimeSec: number;
            unitCount: number;
            buildingCount: number;
            scrapCount: number;
            projectileCount: number;
            unitsU32: number[];
            buildingsU32: number[];
            scrapU32: number[];
            projectilesU32: number[];
            thoughts?: BotThought[];
          }>;
        };
        if (parsed.keyframes && parsed.keyframes.length > 0) {
          this.keyframes = parsed.keyframes.map((k) => ({
            tick: k.tick,
            simTimeSec: k.simTimeSec,
            unitCount: k.unitCount,
            buildingCount: k.buildingCount,
            scrapCount: k.scrapCount,
            projectileCount: k.projectileCount,
            unitsU32: Uint32Array.from(k.unitsU32),
            buildingsU32: Uint32Array.from(k.buildingsU32),
            scrapU32: Uint32Array.from(k.scrapU32),
            projectilesU32: Uint32Array.from(k.projectilesU32),
            thoughts: k.thoughts,
          }));
          this.scrubTo(0);
          return true;
        }
      }
      return false;
    } catch {
      return false;
    }
  }

  /** Called when playback jumps instead of advancing by one keyframe. */
  public onSeek: (() => void) | null = null;
  /** Called for each recorded thought as playback passes it. */
  public onThought: ((thought: BotThought) => void) | null = null;

  public scrubTo(index: number): void {
    if (this.keyframes.length === 0) return;
    const next = Math.max(0, Math.min(this.keyframes.length - 1, index | 0));
    const advanced = next === this.currentIndex + 1;
    if (!advanced) this.onSeek?.();
    this.currentIndex = next;
    const kf = this.keyframes[this.currentIndex];
    if (advanced) for (const thought of kf.thoughts ?? []) this.onThought?.(thought);
    this.views.headerU32[HeaderWord.Tick] = kf.tick;
    this.views.headerF32[HeaderWord.SimTimeSec] = kf.simTimeSec;
    this.views.headerU32[HeaderWord.BuildingCount] = kf.buildingCount;
    this.views.headerU32[HeaderWord.ScrapCount] = kf.scrapCount;
    this.views.headerU32[HeaderWord.ProjectileCount] = kf.projectileCount;
    const selectedIds = this.selectedUnitIds();
    this.views.headerU32[HeaderWord.UnitCount] = kf.unitCount;
    this.views.unitsU32.set(kf.unitsU32, 0);
    this.views.buildingsU32.set(kf.buildingsU32, 0);
    this.keepSelection(selectedIds);
    this.views.scrapU32.set(kf.scrapU32, 0);
    this.views.projectilesU32.set(kf.projectilesU32, 0);
    showFlattenedCrops(this.views.terrainTypes, kf.flattenedCrops ?? []);
  }

  private selectedUnitIds(): Set<number> {
    const { unitsU32: u32, headerU32 } = this.views;
    const ids = new Set<number>();
    for (let i = 0; i < headerU32[HeaderWord.UnitCount]; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      if (u32[base + UnitWord.Flags] & UnitFlags.Selected) ids.add(u32[base + UnitWord.EntityId]);
    }
    return ids;
  }

  /** Replaces what the player had selected while recording by what the viewer has. */
  private keepSelection(unitIds: ReadonlySet<number>): void {
    const { unitsU32: u32, buildingsU32, headerU32 } = this.views;
    for (let i = 0; i < headerU32[HeaderWord.UnitCount]; i++) {
      const base = i * UNIT_STRIDE_WORDS;
      if (unitIds.has(u32[base + UnitWord.EntityId])) {
        u32[base + UnitWord.Flags] |= UnitFlags.Selected;
      } else {
        u32[base + UnitWord.Flags] &= ~UnitFlags.Selected;
      }
    }
    // `Selection` has the IDs of the buildings.
    for (let i = 0; i < headerU32[HeaderWord.BuildingCount]; i++) {
      buildingsU32[i * BUILDING_STRIDE_WORDS + BuildingWord.FlagsSize] &= ~BuildingFlags.Selected;
    }
  }

  public step(dt: number): void {
    if (!this.playing || this.keyframes.length <= 1) return;
    this.accumSec += dt * this.speed;
    while (this.accumSec >= this.keyframeIntervalSec) {
      this.accumSec -= this.keyframeIntervalSec;
      if (this.currentIndex + 1 < this.keyframes.length) {
        this.scrubTo(this.currentIndex + 1);
      } else {
        this.playing = false;
        break;
      }
    }
  }
}
