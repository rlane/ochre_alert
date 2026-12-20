import * as THREE from 'three';

export type GpuPassName = 'shadow' | 'terrain' | 'water' | 'fow';

export interface GpuPassBreakdown {
  shadow: number;
  terrain: number;
  water: number;
  fow: number;
  other: number;
}

export interface GpuPerfStats {
  supported: boolean;
  mode: 'timestamp' | 'time_elapsed' | 'none';
  p50: number;
  p95: number;
  p99: number;
  last: number;
  samples: number;
  passes: GpuPassBreakdown | null;
}

interface DisjointTimerQueryWebGL2 {
  readonly QUERY_COUNTER_BITS_EXT: number;
  readonly TIME_ELAPSED_EXT: number;
  readonly TIMESTAMP_EXT: number;
  readonly GPU_DISJOINT_EXT: number;
  queryCounterEXT(query: WebGLQuery, target: number): void;
}

interface FrameSlot {
  inFlight: boolean;
  kind: 'timestamp' | 'elapsed_total' | 'elapsed_passes';
  elapsedQuery: WebGLQuery | null;
  frameStart: WebGLQuery | null;
  frameEnd: WebGLQuery | null;
  shadowStart: WebGLQuery | null;
  shadowEnd: WebGLQuery | null;
  terrainStart: WebGLQuery | null;
  terrainEnd: WebGLQuery | null;
  waterStart: WebGLQuery | null;
  waterEnd: WebGLQuery | null;
  fowStart: WebGLQuery | null;
  fowEnd: WebGLQuery | null;
  lastPassQuery: WebGLQuery | null;
  hasShadow: boolean;
  hasTerrain: boolean;
  hasWater: boolean;
  hasFow: boolean;
}

const RING_SLOTS = 8;
const STAT_RING_LEN = 120;

/**
 * Non-blocking, zero-allocation WebGL2 GPU frame & pass profiler backed by
 * `EXT_disjoint_timer_query_webgl2`.
 *
 * - Prefers `TIMESTAMP_EXT` (total GPU frame time + per-pass breakdown every frame)
 *   when exposed by the driver.
 * - Automatically falls back to alternating-frame `TIME_ELAPSED_EXT` (even frames
 *   time total GPU frame; odd frames time non-overlapping shadow/terrain/water/FoW
 *   passes sequentially) so per-pass breakdowns work on Chromium/ANGLE too.
 * - Gracefully no-ops (`supported: false`) when the extension is unavailable.
 */
export class GpuFrameTimer {
  public readonly supported: boolean;
  public readonly mode: 'timestamp' | 'time_elapsed' | 'none';

  private readonly gl: WebGL2RenderingContext | null;
  private readonly ext: DisjointTimerQueryWebGL2 | null;
  private readonly slots: FrameSlot[] = [];
  private writeIdx = 0;
  private readIdx = 0;
  private activeSlot: FrameSlot | null = null;
  private activePass: GpuPassName | null = null;
  private frameParity = 0;

  private readonly totalRing = new Float32Array(STAT_RING_LEN);
  private readonly shadowRing = new Float32Array(STAT_RING_LEN);
  private readonly terrainRing = new Float32Array(STAT_RING_LEN);
  private readonly waterRing = new Float32Array(STAT_RING_LEN);
  private readonly fowRing = new Float32Array(STAT_RING_LEN);
  private readonly sortScratch = new Float32Array(STAT_RING_LEN);
  private totalWriteIdx = 0;
  private totalCount = 0;
  private passWriteIdx = 0;
  private passCount = 0;
  private lastTotalMs = 0;

  constructor(renderer: THREE.WebGLRenderer) {
    const rawCtx = renderer.getContext();
    const isWebGL2 =
      typeof WebGL2RenderingContext !== 'undefined' && rawCtx instanceof WebGL2RenderingContext;
    if (!isWebGL2) {
      this.gl = null;
      this.ext = null;
      this.supported = false;
      this.mode = 'none';
      return;
    }

    const gl = rawCtx;
    const ext = gl.getExtension('EXT_disjoint_timer_query_webgl2') as DisjointTimerQueryWebGL2 | null;
    if (!ext) {
      this.gl = null;
      this.ext = null;
      this.supported = false;
      this.mode = 'none';
      return;
    }

    const tsBits = Number(gl.getQuery(ext.TIMESTAMP_EXT, ext.QUERY_COUNTER_BITS_EXT) ?? 0);
    const teBits = Number(gl.getQuery(ext.TIME_ELAPSED_EXT, ext.QUERY_COUNTER_BITS_EXT) ?? 0);

    if (tsBits > 0) {
      this.mode = 'timestamp';
    } else if (teBits > 0) {
      this.mode = 'time_elapsed';
    } else {
      this.gl = null;
      this.ext = null;
      this.supported = false;
      this.mode = 'none';
      return;
    }

    this.gl = gl;
    this.ext = ext;
    this.supported = true;

    for (let i = 0; i < RING_SLOTS; i++) {
      if (this.mode === 'timestamp') {
        this.slots.push({
          inFlight: false,
          kind: 'timestamp',
          elapsedQuery: null,
          frameStart: gl.createQuery(),
          frameEnd: gl.createQuery(),
          shadowStart: gl.createQuery(),
          shadowEnd: gl.createQuery(),
          terrainStart: gl.createQuery(),
          terrainEnd: gl.createQuery(),
          waterStart: gl.createQuery(),
          waterEnd: gl.createQuery(),
          fowStart: gl.createQuery(),
          fowEnd: gl.createQuery(),
          lastPassQuery: null,
          hasShadow: false,
          hasTerrain: false,
          hasWater: false,
          hasFow: false,
        });
      } else {
        // In time_elapsed mode, shadowStart/terrainStart/waterStart/fowStart hold per-pass TIME_ELAPSED queries
        this.slots.push({
          inFlight: false,
          kind: 'elapsed_total',
          elapsedQuery: gl.createQuery(),
          frameStart: null,
          frameEnd: null,
          shadowStart: gl.createQuery(),
          shadowEnd: null,
          terrainStart: gl.createQuery(),
          terrainEnd: null,
          waterStart: gl.createQuery(),
          waterEnd: null,
          fowStart: gl.createQuery(),
          fowEnd: null,
          lastPassQuery: null,
          hasShadow: false,
          hasTerrain: false,
          hasWater: false,
          hasFow: false,
        });
      }
    }
  }

  private pollCompleted(): void {
    const gl = this.gl;
    const ext = this.ext;
    if (!gl || !ext) return;

    let disjointChecked = false;
    let disjoint = false;

    for (let step = 0; step < RING_SLOTS; step++) {
      const slot = this.slots[this.readIdx];
      if (!slot.inFlight) break;

      const tailQuery =
        slot.kind === 'timestamp'
          ? slot.frameEnd
          : slot.kind === 'elapsed_total'
            ? slot.elapsedQuery
            : slot.lastPassQuery;

      if (!tailQuery) {
        slot.inFlight = false;
        this.readIdx = (this.readIdx + 1) % RING_SLOTS;
        continue;
      }

      const available = Boolean(gl.getQueryParameter(tailQuery, gl.QUERY_RESULT_AVAILABLE));
      if (!available) break;

      if (!disjointChecked) {
        disjoint = Boolean(gl.getParameter(ext.GPU_DISJOINT_EXT));
        disjointChecked = true;
      }

      if (!disjoint) {
        if (slot.kind === 'timestamp') {
          const t0 = Number(gl.getQueryParameter(slot.frameStart!, gl.QUERY_RESULT));
          const t1 = Number(gl.getQueryParameter(slot.frameEnd!, gl.QUERY_RESULT));
          const totalMs = Math.max(0, (t1 - t0) * 1e-6);

          const spanMs = (has: boolean, q0: WebGLQuery | null, q1: WebGLQuery | null): number => {
            if (!has || !q0 || !q1) return 0;
            const a = Number(gl.getQueryParameter(q0, gl.QUERY_RESULT));
            const b = Number(gl.getQueryParameter(q1, gl.QUERY_RESULT));
            return Math.max(0, (b - a) * 1e-6);
          };

          this.recordTotal(totalMs);
          this.recordPasses(
            spanMs(slot.hasShadow, slot.shadowStart, slot.shadowEnd),
            spanMs(slot.hasTerrain, slot.terrainStart, slot.terrainEnd),
            spanMs(slot.hasWater, slot.waterStart, slot.waterEnd),
            spanMs(slot.hasFow, slot.fowStart, slot.fowEnd)
          );
        } else if (slot.kind === 'elapsed_total') {
          const ns = Number(gl.getQueryParameter(slot.elapsedQuery!, gl.QUERY_RESULT));
          this.recordTotal(Math.max(0, ns * 1e-6));
        } else {
          const readElapsed = (has: boolean, q: WebGLQuery | null): number => {
            if (!has || !q) return 0;
            return Math.max(0, Number(gl.getQueryParameter(q, gl.QUERY_RESULT)) * 1e-6);
          };
          this.recordPasses(
            readElapsed(slot.hasShadow, slot.shadowStart),
            readElapsed(slot.hasTerrain, slot.terrainStart),
            readElapsed(slot.hasWater, slot.waterStart),
            readElapsed(slot.hasFow, slot.fowStart)
          );
        }
      }

      slot.inFlight = false;
      this.readIdx = (this.readIdx + 1) % RING_SLOTS;
    }
  }

  private recordTotal(totalMs: number): void {
    this.lastTotalMs = totalMs;
    const idx = this.totalWriteIdx;
    this.totalRing[idx] = totalMs;
    this.totalWriteIdx = (idx + 1) % STAT_RING_LEN;
    if (this.totalCount < STAT_RING_LEN) this.totalCount++;
  }

  private recordPasses(
    shadowMs: number,
    terrainMs: number,
    waterMs: number,
    fowMs: number
  ): void {
    const idx = this.passWriteIdx;
    this.shadowRing[idx] = shadowMs;
    this.terrainRing[idx] = terrainMs;
    this.waterRing[idx] = waterMs;
    this.fowRing[idx] = fowMs;
    this.passWriteIdx = (idx + 1) % STAT_RING_LEN;
    if (this.passCount < STAT_RING_LEN) this.passCount++;
  }

  public beginFrame(): void {
    if (!this.supported || !this.gl || !this.ext) return;

    this.pollCompleted();

    const slot = this.slots[this.writeIdx];
    if (slot.inFlight) {
      // GPU is more than RING_SLOTS frames behind — skip measuring this frame instead of stalling
      this.activeSlot = null;
      return;
    }

    slot.hasShadow = false;
    slot.hasTerrain = false;
    slot.hasWater = false;
    slot.hasFow = false;
    slot.lastPassQuery = null;
    this.activePass = null;
    this.activeSlot = slot;

    if (this.mode === 'timestamp') {
      slot.kind = 'timestamp';
      if (slot.frameStart) {
        this.ext.queryCounterEXT(slot.frameStart, this.ext.TIMESTAMP_EXT);
      }
    } else {
      // Use period-3 sampling (coprime to 2) so pass queries never phase-lock with 60Hz shadow updates on 120Hz displays
      const measurePasses = (this.frameParity++ % 3) === 1;
      slot.kind = measurePasses ? 'elapsed_passes' : 'elapsed_total';
      if (!measurePasses && slot.elapsedQuery) {
        this.gl.beginQuery(this.ext.TIME_ELAPSED_EXT, slot.elapsedQuery);
      }
    }
  }

  public beginPass(pass: GpuPassName): void {
    const slot = this.activeSlot;
    if (!slot || !this.gl || !this.ext) return;

    let q: WebGLQuery | null = null;
    if (pass === 'shadow') q = slot.shadowStart;
    else if (pass === 'terrain') q = slot.terrainStart;
    else if (pass === 'water') q = slot.waterStart;
    else if (pass === 'fow') q = slot.fowStart;
    if (!q) return;

    if (slot.kind === 'timestamp') {
      this.ext.queryCounterEXT(q, this.ext.TIMESTAMP_EXT);
    } else if (slot.kind === 'elapsed_passes' && this.activePass === null) {
      this.activePass = pass;
      this.gl.beginQuery(this.ext.TIME_ELAPSED_EXT, q);
    }
  }

  public endPass(pass: GpuPassName): void {
    const slot = this.activeSlot;
    if (!slot || !this.gl || !this.ext) return;

    if (slot.kind === 'timestamp') {
      let q: WebGLQuery | null = null;
      if (pass === 'shadow') {
        q = slot.shadowEnd;
        slot.hasShadow = true;
      } else if (pass === 'terrain') {
        q = slot.terrainEnd;
        slot.hasTerrain = true;
      } else if (pass === 'water') {
        q = slot.waterEnd;
        slot.hasWater = true;
      } else if (pass === 'fow') {
        q = slot.fowEnd;
        slot.hasFow = true;
      }
      if (q) this.ext.queryCounterEXT(q, this.ext.TIMESTAMP_EXT);
    } else if (slot.kind === 'elapsed_passes' && this.activePass === pass) {
      this.gl.endQuery(this.ext.TIME_ELAPSED_EXT);
      this.activePass = null;
      if (pass === 'shadow') {
        slot.hasShadow = true;
        slot.lastPassQuery = slot.shadowStart;
      } else if (pass === 'terrain') {
        slot.hasTerrain = true;
        slot.lastPassQuery = slot.terrainStart;
      } else if (pass === 'water') {
        slot.hasWater = true;
        slot.lastPassQuery = slot.waterStart;
      } else if (pass === 'fow') {
        slot.hasFow = true;
        slot.lastPassQuery = slot.fowStart;
      }
    }
  }

  public endFrame(): void {
    const slot = this.activeSlot;
    if (!slot || !this.gl || !this.ext) return;

    if (slot.kind === 'timestamp') {
      if (slot.frameEnd) {
        this.ext.queryCounterEXT(slot.frameEnd, this.ext.TIMESTAMP_EXT);
      }
      slot.inFlight = true;
      this.writeIdx = (this.writeIdx + 1) % RING_SLOTS;
    } else if (slot.kind === 'elapsed_total') {
      this.gl.endQuery(this.ext.TIME_ELAPSED_EXT);
      slot.inFlight = true;
      this.writeIdx = (this.writeIdx + 1) % RING_SLOTS;
    } else {
      if (this.activePass !== null) {
        this.gl.endQuery(this.ext.TIME_ELAPSED_EXT);
        this.activePass = null;
      }
      if (slot.lastPassQuery !== null) {
        slot.inFlight = true;
        this.writeIdx = (this.writeIdx + 1) % RING_SLOTS;
      }
    }

    this.activeSlot = null;
  }

  private percentile(ring: Float32Array, n: number, q: number): number {
    if (n === 0) return 0;
    for (let i = 0; i < n; i++) this.sortScratch[i] = ring[i];
    const sub = this.sortScratch.subarray(0, n);
    sub.sort();
    const idx = Math.min(n - 1, Math.floor(q * (n - 1)));
    return Number(sub[idx].toFixed(3));
  }

  private mean(ring: Float32Array, n: number): number {
    if (n === 0) return 0;
    let sum = 0;
    for (let i = 0; i < n; i++) sum += ring[i];
    return Number((sum / n).toFixed(3));
  }

  public getStats(): GpuPerfStats {
    if (!this.supported) {
      return {
        supported: false,
        mode: 'none',
        p50: 0,
        p95: 0,
        p99: 0,
        last: 0,
        samples: 0,
        passes: null,
      };
    }

    const totalP50 = this.percentile(this.totalRing, this.totalCount, 0.5);
    const totalMean = this.mean(this.totalRing, this.totalCount);
    let passes: GpuPassBreakdown | null = null;
    if (this.passCount > 0) {
      const shadow = this.mean(this.shadowRing, this.passCount);
      const terrain = this.mean(this.terrainRing, this.passCount);
      const water = this.mean(this.waterRing, this.passCount);
      const fow = this.mean(this.fowRing, this.passCount);
      const other = Number(Math.max(0, totalMean - shadow - terrain - water - fow).toFixed(3));
      passes = { shadow, terrain, water, fow, other };
    }

    return {
      supported: true,
      mode: this.mode,
      p50: totalP50,
      p95: this.percentile(this.totalRing, this.totalCount, 0.95),
      p99: this.percentile(this.totalRing, this.totalCount, 0.99),
      last: Number(this.lastTotalMs.toFixed(3)),
      samples: this.totalCount,
      passes,
    };
  }

  public dispose(): void {
    const gl = this.gl;
    if (!gl) return;
    for (const s of this.slots) {
      if (s.elapsedQuery) gl.deleteQuery(s.elapsedQuery);
      if (s.frameStart) gl.deleteQuery(s.frameStart);
      if (s.frameEnd) gl.deleteQuery(s.frameEnd);
      if (s.shadowStart) gl.deleteQuery(s.shadowStart);
      if (s.shadowEnd) gl.deleteQuery(s.shadowEnd);
      if (s.terrainStart) gl.deleteQuery(s.terrainStart);
      if (s.terrainEnd) gl.deleteQuery(s.terrainEnd);
      if (s.waterStart) gl.deleteQuery(s.waterStart);
      if (s.waterEnd) gl.deleteQuery(s.waterEnd);
      if (s.fowStart) gl.deleteQuery(s.fowStart);
      if (s.fowEnd) gl.deleteQuery(s.fowEnd);
    }
    this.slots.length = 0;
    this.activeSlot = null;
    this.activePass = null;
  }
}
