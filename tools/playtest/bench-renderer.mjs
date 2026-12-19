#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import {
  createInstrumentedPage,
  launchPlaytestBrowser,
  startVitePreview,
} from './lib/browser.mjs';
import { checkEnvironment, checkRuntimeErrors, createSliceResult } from './lib/checks.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/phase4_bench';

function percentile(arr, p) {
  if (!arr || arr.length === 0) return 0;
  const sorted = [...arr].sort((a, b) => a - b);
  const idx = Math.min(sorted.length - 1, Math.max(0, Math.floor((p / 100) * (sorted.length - 1))));
  return Number(sorted[idx].toFixed(3));
}

async function samplePerfOverFrames(session, totalFrames = 120) {
  // Warm up 15 frames first
  await session.waitFrames(15);

  const startSnap = await session.page.evaluate(() => {
    const perf = window.__RTS__?.getRendererPerfStats?.() ?? null;
    const status = window.__RTS__?.getStatus?.() ?? {};
    const mem = performance.memory ? performance.memory.usedJSHeapSize / (1024 * 1024) : null;
    return { perf, status, mem };
  });

  const samples = [];
  const batchSize = 6;
  const batches = Math.ceil(totalFrames / batchSize);
  for (let b = 0; b < batches; b++) {
    await session.waitFrames(batchSize);
    const snap = await session.page.evaluate(() => {
      const perf = window.__RTS__?.getRendererPerfStats?.() ?? null;
      const status = window.__RTS__?.getStatus?.() ?? {};
      const mem = performance.memory ? performance.memory.usedJSHeapSize / (1024 * 1024) : null;
      return { perf, status, mem };
    });
    if (snap.perf) samples.push(snap);
  }

  const endSnap = samples[samples.length - 1] ?? startSnap;

  const callsArr = samples.map((s) => s.perf.calls ?? s.perf.drawCalls ?? 0);
  const trisArr = samples.map((s) => s.perf.triangles ?? 0);
  const simMsArr = samples.map((s) => s.perf.simStepMs ?? 0).filter((v) => Number.isFinite(v));
  const fpsArr = samples.map((s) => s.perf.fps ?? 0).filter((v) => v > 0);
  const heapArr = samples
    .map((s) => s.perf.jsHeapMB ?? s.mem)
    .filter((v) => typeof v === 'number' && Number.isFinite(v));

  const p50Render = endSnap.perf?.renderMs?.p50 ?? endSnap.perf?.renderMsP50 ?? 0;
  const p95Render = endSnap.perf?.renderMs?.p95 ?? endSnap.perf?.renderMsP95 ?? 0;
  const p99Render = endSnap.perf?.renderMs?.p99 ?? endSnap.perf?.renderMsP99 ?? 0;

  return {
    framesSampled: totalFrames,
    unitCount: endSnap.perf?.unitCount ?? endSnap.status?.unitCount ?? 0,
    buildingCount: endSnap.status?.buildingCount ?? 0,
    zoomMode: endSnap.status?.zoomMode ?? 'UNKNOWN',
    drawCalls: {
      p50: percentile(callsArr, 50),
      max: callsArr.length ? Math.max(...callsArr) : 0,
    },
    triangles: {
      p50: percentile(trisArr, 50),
      max: trisArr.length ? Math.max(...trisArr) : 0,
    },
    geometriesStart: startSnap.perf?.geometries ?? 0,
    geometriesEnd: endSnap.perf?.geometries ?? 0,
    geometriesDelta: (endSnap.perf?.geometries ?? 0) - (startSnap.perf?.geometries ?? 0),
    texturesStart: startSnap.perf?.textures ?? 0,
    texturesEnd: endSnap.perf?.textures ?? 0,
    texturesDelta: (endSnap.perf?.textures ?? 0) - (startSnap.perf?.textures ?? 0),
    renderMs: {
      p50: Number((p50Render || 0).toFixed(3)),
      p95: Number((p95Render || 0).toFixed(3)),
      p99: Number((p99Render || 0).toFixed(3)),
    },
    simStepMs: {
      p50: percentile(simMsArr, 50),
      p95: percentile(simMsArr, 95),
    },
    swiftshaderFps: {
      p50: percentile(fpsArr, 50),
    },
    jsHeapMB: {
      start: heapArr.length ? Number(heapArr[0].toFixed(2)) : null,
      end: heapArr.length ? Number(heapArr[heapArr.length - 1].toFixed(2)) : null,
      delta: heapArr.length ? Number((heapArr[heapArr.length - 1] - heapArr[0]).toFixed(2)) : null,
    },
    rawEndPerf: endSnap.perf,
  };
}

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  let checkpoint = '/tmp/ochre_worst/worst_1_16v16_seed42_t2921.oastate';
  let frames = 150;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
    else if (a.startsWith('--checkpoint=')) checkpoint = a.slice('--checkpoint='.length);
    else if (a.startsWith('--frames=')) frames = Number(a.slice('--frames='.length)) || 150;
  }
  if (!fs.existsSync(checkpoint) && fs.existsSync('/tmp/ochre_32p_midbattle.oastate')) {
    checkpoint = '/tmp/ochre_32p_midbattle.oastate';
  }
  fs.mkdirSync(outDir, { recursive: true });

  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();
  const vp = { width: 1280, height: 720 };
  const result = createSliceResult('phase4_renderer_benchmark', vp);
  const workloads = {};

  try {
    const session = await createInstrumentedPage(browser, preview.url, vp);
    try {
      await checkEnvironment(session, preview.headers, result);

      // 1. strategic_zoom_32p across Tactical, Mid, and Strategic zoom
      await session.page.evaluate(async () => {
        await window.__RTS__.loadScenario('strategic_zoom_32p');
        await window.__RTS__.setPaused(false);
      });
      await session.waitFrames(10);

      for (const [name, halfH] of [
        ['strategic_32p_tactical', 26],
        ['strategic_32p_mid', 68],
        ['strategic_32p_strategic', 142],
      ]) {
        await session.page.evaluate((h) => window.__RTS__.setZoom(h, 128, 128), halfH);
        workloads[name] = await samplePerfOverFrames(session, Math.min(frames, 120));
        console.log(`[BENCH] ${name}:`, JSON.stringify(workloads[name].drawCalls), 'tris:', workloads[name].triangles.p50, 'renderMs:', JSON.stringify(workloads[name].renderMs), 'geoDelta:', workloads[name].geometriesDelta);
      }

      // 2. 2,000-unit engine stress demo under active combat/tracers/craters (300 frames for heap/leak check!)
      await session.page.evaluate(async () => {
        await window.__RTS__.startBenchmarkDemo(1337, 2000);
        await window.__RTS__.setPaused(false);
      });
      await session.waitFrames(15);

      await session.page.evaluate(() => window.__RTS__.setZoom(26, 128, 128));
      workloads.demo_2000_tactical = await samplePerfOverFrames(session, frames);
      console.log(`[BENCH] demo_2000_tactical:`, JSON.stringify(workloads.demo_2000_tactical.drawCalls), 'tris:', workloads.demo_2000_tactical.triangles.p50, 'renderMs:', JSON.stringify(workloads.demo_2000_tactical.renderMs), 'geoDelta:', workloads.demo_2000_tactical.geometriesDelta, 'heapDeltaMB:', workloads.demo_2000_tactical.jsHeapMB.delta);

      await session.page.evaluate(() => window.__RTS__.setZoom(142, 128, 128));
      workloads.demo_2000_strategic = await samplePerfOverFrames(session, Math.min(frames, 120));
      console.log(`[BENCH] demo_2000_strategic:`, JSON.stringify(workloads.demo_2000_strategic.drawCalls), 'tris:', workloads.demo_2000_strategic.triangles.p50, 'renderMs:', JSON.stringify(workloads.demo_2000_strategic.renderMs));

      // 3. Mined 32-player late-game mid-battle checkpoint
      if (fs.existsSync(checkpoint)) {
        const bytes = Array.from(fs.readFileSync(checkpoint));
        await session.page.evaluate(async (arr) => {
          await window.__RTS__.loadCheckpoint(new Uint8Array(arr));
          await window.__RTS__.setPaused(false);
          window.__RTS__.setOmniscient?.(true);
          window.__RTS__.setZoom(26, 128, 128);
        }, bytes);
        await session.waitFrames(10);
        workloads.mined_32p_midbattle = await samplePerfOverFrames(session, Math.min(frames, 120));
        console.log(`[BENCH] mined_32p_midbattle:`, JSON.stringify(workloads.mined_32p_midbattle.drawCalls), 'tris:', workloads.mined_32p_midbattle.triangles.p50, 'renderMs:', JSON.stringify(workloads.mined_32p_midbattle.renderMs), 'geoDelta:', workloads.mined_32p_midbattle.geometriesDelta);
      }

      const gl = await session.getWebGlDiagnostics();
      result.metrics.glEnd = gl;
      checkRuntimeErrors(session, result);
    } finally {
      await session.close();
    }
  } finally {
    await browser.close();
    await preview.stop();
  }

  const report = {
    generatedAt: new Date().toISOString(),
    viewport: '1280x720',
    checkpointUsed: fs.existsSync(checkpoint) ? checkpoint : null,
    workloads,
    errors: result.metrics.errors,
    glEnd: result.metrics.glEnd,
    passed: result.passed,
    findings: result.findings,
  };

  const outPath = path.join(outDir, 'bench_report.json');
  fs.writeFileSync(outPath, JSON.stringify(report, null, 2));
  console.log(`Benchmark report written to ${outPath}`);
  process.exit(result.passed ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
