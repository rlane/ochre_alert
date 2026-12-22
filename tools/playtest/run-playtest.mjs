#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import {
  createInstrumentedPage,
  launchPlaytestBrowser,
  startVitePreview,
} from './lib/browser.mjs';
import {
  addFinding,
  auditHudLayout,
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
  detectHooks,
  setPaused,
} from './lib/checks.mjs';
import { saveScreenshot } from './lib/filmstrip.mjs';
import { SLICE_REGISTRY } from './slices/index.mjs';
import { runMinedSliceEntry } from './slices/mined.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/playtest_out';

function parseArgs(argv) {
  const opts = {
    slices: Object.keys(SLICE_REGISTRY),
    checkpoint: null,
    minedManifest: null,
    blindDir: null,
    outDir: DEFAULT_OUT_DIR,
    port: undefined,
    include1080pAudit: true,
    baselineOnly: false,
  };

  for (const arg of argv) {
    if (arg === '--help' || arg === '-h') {
      console.log(`Ochre Alert Stepped Real-Input Playtest Harness (v2)

Usage:
  node tools/playtest/run-playtest.mjs [options]

Options:
  --slices=a,b,c            Comma-separated slice IDs or 'all' (or 'none' when running only --mined-manifest)
                            Available: ${Object.keys(SLICE_REGISTRY).join(', ')}
  --checkpoint=PATH         Path to .oastate checkpoint for replay_32p_checkpoint slice
  --mined-manifest=PATH     Path to /tmp/ochre_worst/manifest.json (Upgrade #2 mined worst moments)
  --blind-dir=DIR           Save raw telemetry-free PNGs + 0.15s burst strips for @blind-critic
  --out-dir=DIR             Output directory for screenshots, filmstrips, and JSON report
  --port=PORT               Port for vite preview (auto-selected if omitted)
  --no-1080p                Skip 1920x1080 responsive HUD layout audit
  --baseline-only           Run boot + HUD audit on default skirmish without requiring scenario hooks
`);
      process.exit(0);
    } else if (arg.startsWith('--slices=')) {
      const val = arg.slice('--slices='.length);
      opts.slices =
        val === 'all'
          ? Object.keys(SLICE_REGISTRY)
          : val === 'none'
            ? []
            : val.split(',').filter(Boolean);
    } else if (arg.startsWith('--checkpoint=')) {
      opts.checkpoint = arg.slice('--checkpoint='.length);
    } else if (arg.startsWith('--mined-manifest=')) {
      opts.minedManifest = arg.slice('--mined-manifest='.length);
    } else if (arg.startsWith('--blind-dir=')) {
      opts.blindDir = arg.slice('--blind-dir='.length);
    } else if (arg.startsWith('--out-dir=')) {
      opts.outDir = arg.slice('--out-dir='.length);
    } else if (arg.startsWith('--port=')) {
      opts.port = Number(arg.slice('--port='.length));
    } else if (arg === '--no-1080p') {
      opts.include1080pAudit = false;
    } else if (arg === '--baseline-only') {
      opts.baselineOnly = true;
    }
  }
  return opts;
}

async function runResponsive1080pAudit(browser, preview, outDir) {
  const vp = { width: 1920, height: 1080 };
  const result = createSliceResult('responsive_hud_1920x1080', vp);
  const session = await createInstrumentedPage(browser, preview.url, vp);
  try {
    await checkEnvironment(session, preview.headers, result);
    const hooks = await detectHooks(session.page);
    if (hooks.loadScenario) {
      await session.page.evaluate(async () => {
        await window.__RTS__.loadScenario('combat_ui_stress');
      });
      await setPaused(session, true);
      await session.waitFrames(4);
      // Select units to show bottom command card at 1080p
      await session.page.evaluate(() => window.__RTS__.selectOwnedUnits?.());
      await session.waitFrames(3);
    }
    result.metrics.hud = await auditHudLayout(session, '1920x1080', result);
    const shotPath = path.join(outDir, 'hud_audit_1920x1080.png');
    saveScreenshot(await session.page.screenshot({ type: 'png' }), shotPath);
    result.screenshots.push(shotPath);
    checkRuntimeErrors(session, result);
  } finally {
    await session.close();
  }
  return result;
}

async function runBaselineAudit(browser, preview, outDir) {
  const results = [];
  for (const vp of [
    { width: 1280, height: 720 },
    { width: 1920, height: 1080 },
  ]) {
    const result = createSliceResult(`baseline_${vp.width}x${vp.height}`, vp);
    const session = await createInstrumentedPage(browser, preview.url, vp);
    try {
      await checkEnvironment(session, preview.headers, result);
      result.metrics.hooks = await detectHooks(session.page);
      result.metrics.hud = await auditHudLayout(session, `baseline ${vp.width}x${vp.height}`, result);
      const shotPath = path.join(outDir, `baseline_${vp.width}x${vp.height}.png`);
      saveScreenshot(await session.page.screenshot({ type: 'png' }), shotPath);
      result.screenshots.push(shotPath);
      checkRuntimeErrors(session, result);
    } finally {
      await session.close();
    }
    results.push(result);
  }
  return results;
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));
  fs.mkdirSync(opts.outDir, { recursive: true });
  if (opts.blindDir) fs.mkdirSync(opts.blindDir, { recursive: true });

  const preview = await startVitePreview({ port: opts.port });
  const browser = await launchPlaytestBrowser();

  const results = [];
  try {
    if (opts.baselineOnly) {
      results.push(...(await runBaselineAudit(browser, preview, opts.outDir)));
    } else {
      for (const sliceId of opts.slices) {
        const runner = SLICE_REGISTRY[sliceId];
        if (!runner) {
          throw new Error(`Unknown slice '${sliceId}'. Known: ${Object.keys(SLICE_REGISTRY).join(', ')}`);
        }

        const vp = { width: 1280, height: 720 };
        const result = createSliceResult(sliceId, vp);
        const session = await createInstrumentedPage(browser, preview.url, vp);

        try {
          await checkEnvironment(session, preview.headers, result);
          const hooks = await detectHooks(session.page);
          result.metrics.hooks = hooks;

          await runner({
            session,
            browser,
            previewUrl: preview.url,
            outDir: opts.outDir,
            blindDir: opts.blindDir,
            result,
            checkpointPath: opts.checkpoint,
          });

          const glEnd = await session.getWebGlDiagnostics();
          if (!glEnd.ok) {
            addFinding(
              result,
              'P0',
              '@web-frontend',
              'WEBGL_ERROR_POST_SLICE',
              `WebGL error after slice ${sliceId}: ${JSON.stringify(glEnd)}`
            );
          }
          checkRuntimeErrors(session, result);
        } catch (err) {
          addFinding(
            result,
            'P0',
            '@web-frontend',
            'SLICE_EXCEPTION',
            `Unhandled exception in slice ${sliceId}: ${err.stack || err.message}`
          );
        } finally {
          await session.close();
        }
        results.push(result);
      }

      // Upgrade #2: Run mined worst-moment checkpoints from manifest.json
      if (opts.minedManifest) {
        if (!fs.existsSync(opts.minedManifest)) {
          throw new Error(`Mined manifest not found: ${opts.minedManifest}`);
        }
        const manifest = JSON.parse(fs.readFileSync(opts.minedManifest, 'utf8'));
        const entries = Array.isArray(manifest) ? manifest : manifest.slices ?? manifest.entries ?? [];
        const manifestDir = path.dirname(opts.minedManifest);
        for (let idx = 0; idx < entries.length; idx++) {
          const entry = entries[idx];
          const vp = { width: 1280, height: 720 };
          const sliceId = `mined_worst_${idx + 1}_${(entry.match_name ?? entry.matchName ?? '32p').replace(/[^a-zA-Z0-9_-]/g, '_')}`;
          const result = createSliceResult(sliceId, vp);
          const session = await createInstrumentedPage(browser, preview.url, vp);
          try {
            await checkEnvironment(session, preview.headers, result);
            await runMinedSliceEntry({
              session,
              browser,
              outDir: opts.outDir,
              blindDir: opts.blindDir,
              entry,
              manifestDir,
              result,
            });
            const glEnd = await session.getWebGlDiagnostics();
            if (!glEnd.ok) {
              addFinding(result, 'P0', '@web-frontend', 'WEBGL_ERROR_POST_MINED', JSON.stringify(glEnd));
            }
            checkRuntimeErrors(session, result);
          } catch (err) {
            addFinding(
              result,
              'P0',
              '@web-frontend',
              'MINED_SLICE_EXCEPTION',
              `Unhandled exception in ${sliceId}: ${err.stack || err.message}`
            );
          } finally {
            await session.close();
          }
          results.push(result);
        }
      }

      if (opts.include1080pAudit) {
        results.push(await runResponsive1080pAudit(browser, preview, opts.outDir));
      }
    }
  } finally {
    await browser.close();
    await preview.stop();
  }

  let p0Count = 0;
  let p1Count = 0;
  let p2Count = 0;
  for (const r of results) {
    for (const f of r.findings) {
      if (f.severity === 'P0') p0Count++;
      else if (f.severity === 'P1') p1Count++;
      else p2Count++;
    }
  }

  const report = {
    generatedAt: new Date().toISOString(),
    outDir: opts.outDir,
    summary: {
      slicesRun: results.length,
      passedSlices: results.filter((r) => r.passed).length,
      p0Count,
      p1Count,
      p2Count,
      allGreen: p0Count === 0 && p1Count === 0,
    },
    results,
  };

  const reportPath = path.join(opts.outDir, 'playtest_report.json');
  fs.writeFileSync(reportPath, JSON.stringify(report, null, 2));

  console.log('\n=== OCHRE ALERT PLAYTEST SUMMARY ===');
  console.log(
    `Slices: ${report.summary.passedSlices}/${report.summary.slicesRun} passed | P0=${p0Count} | P1=${p1Count} | P2=${p2Count}`
  );
  for (const r of results) {
    const tag = r.passed ? 'PASS' : 'FAIL';
    const counts = {
      P0: r.findings.filter((f) => f.severity === 'P0').length,
      P1: r.findings.filter((f) => f.severity === 'P1').length,
      P2: r.findings.filter((f) => f.severity === 'P2').length,
    };
    console.log(`- [${tag}] ${r.sliceId} (${r.viewport}): P0=${counts.P0} P1=${counts.P1} P2=${counts.P2}`);
    for (const f of r.findings) {
      console.log(`    ${f.severity} (${f.owner}) [${f.code}]: ${f.message}`);
    }
    for (const s of r.filmstrips) {
      console.log(`    Filmstrip: ${s}`);
    }
  }
  console.log(`Report: ${reportPath}`);

  process.exit(report.summary.allGreen ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
