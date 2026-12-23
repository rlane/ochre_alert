import type { GpuPerfStats } from '../renderer/gpuTimer';
import { downloadJson } from './downloadFile';
import type { Game } from './game';

interface Percentiles {
  p50: number;
  p95: number;
  p99: number;
  last: number;
}

export interface RendererPerfStats {
  calls: number;
  triangles: number;
  geometries: number;
  textures: number;
  renderMs: Percentiles;
  gpuMs: GpuPerfStats;
  simStepMs: Percentiles;
  fps: number;
  pixelRatio: number;
  nativeDevicePixelRatio: number;
  antialias: boolean;
  msaaSamples: number;
  canvasSize: { width: number; height: number };
  viewportSize: { width: number; height: number };
  webglRenderer: string | null;
  jsHeapMB: number | null;
  unitCount: number;
  buildingCount: number;
  craterCount: number;
  rubbleCount: number;
  zoomMode: string;
  frustumHalfH: number;
}

/** The last 120 durations of something that happens every frame. */
class DurationRing {
  private readonly ring = new Float32Array(120);
  private writeIdx = 0;
  private count = 0;
  private last = 0;

  public push(ms: number): void {
    this.last = ms;
    this.ring[this.writeIdx] = ms;
    this.writeIdx = (this.writeIdx + 1) % this.ring.length;
    this.count = Math.min(this.ring.length, this.count + 1);
  }

  public percentiles(): Percentiles {
    if (this.count === 0) return { p50: 0, p95: 0, p99: 0, last: 0 };
    const sorted = Array.from(this.ring.subarray(0, this.count)).sort((a, b) => a - b);
    const at = (q: number) =>
      Number(sorted[Math.min(this.count - 1, Math.floor(q * (this.count - 1)))].toFixed(3));
    return { p50: at(0.5), p95: at(0.95), p99: at(0.99), last: Number(this.last.toFixed(3)) };
  }
}

export class PerfStats {
  public readonly renderMs = new DurationRing();
  public readonly simStepMs = new DurationRing();

  public readonly webglRenderer: string | null;
  public readonly webglVendor: string | null;
  private readonly antialias: boolean;
  private readonly msaaSamples: number;

  constructor(private readonly game: Game) {
    const gl = game.sceneRenderer.renderer.getContext();
    this.antialias = Boolean(gl.getContextAttributes()?.antialias);
    this.msaaSamples = Number(gl.getParameter(gl.SAMPLES) ?? 0);
    const debugInfo = gl.getExtension('WEBGL_debug_renderer_info');
    this.webglRenderer = debugInfo
      ? String(gl.getParameter(debugInfo.UNMASKED_RENDERER_WEBGL) ?? '')
      : String(gl.getParameter(gl.RENDERER) ?? '') || null;
    this.webglVendor = debugInfo
      ? String(gl.getParameter(debugInfo.UNMASKED_VENDOR_WEBGL) ?? '')
      : String(gl.getParameter(gl.VENDOR) ?? '') || null;
  }

  public get(): RendererPerfStats {
    const { sim, sceneRenderer, hud } = this.game;
    const { canvas } = this.game.dom;
    const { renderer, isoCamera, vfx } = sceneRenderer;
    const memory = (performance as unknown as { memory?: { usedJSHeapSize?: number } }).memory;
    return {
      calls: renderer.info.render.calls,
      triangles: renderer.info.render.triangles,
      geometries: renderer.info.memory.geometries,
      textures: renderer.info.memory.textures,
      renderMs: this.renderMs.percentiles(),
      gpuMs: sceneRenderer.gpuTimer.getStats(),
      simStepMs: this.simStepMs.percentiles(),
      fps: hud.getDisplayedFps(),
      pixelRatio: renderer.getPixelRatio(),
      nativeDevicePixelRatio: window.devicePixelRatio || 1,
      antialias: this.antialias,
      msaaSamples: this.msaaSamples,
      canvasSize: { width: canvas.width, height: canvas.height },
      viewportSize: { width: window.innerWidth, height: window.innerHeight },
      webglRenderer: this.webglRenderer,
      jsHeapMB:
        typeof memory?.usedJSHeapSize === 'number'
          ? Number((memory.usedJSHeapSize / (1024 * 1024)).toFixed(2))
          : null,
      unitCount: sim.getUnitCount(),
      buildingCount: sim.getBuildingCount(),
      craterCount: vfx.decals.craterCount,
      rubbleCount: vfx.decals.rubbleCount,
      zoomMode: isoCamera.getZoomMode(),
      frustumHalfH: Number(isoCamera.frustumHalfH.toFixed(2)),
    };
  }

  public download(): RendererPerfStats {
    const stats = this.get();
    downloadJson('perf_stats.json', JSON.stringify(stats, null, 2));
    const summary = stats.gpuMs.supported
      ? `GPU p50: ${stats.gpuMs.p50.toFixed(2)}ms`
      : `CPU render p50: ${stats.renderMs.p50.toFixed(2)}ms`;
    this.game.hud.showToast(`Downloaded perf_stats.json (${summary}, ${stats.fps} FPS)`, 'info');
    return stats;
  }
}
