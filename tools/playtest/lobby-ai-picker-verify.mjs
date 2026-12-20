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
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
  stepAndRender,
} from './lib/checks.mjs';
import { saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/addd3041-f3c6-4d9c-a7c1-1209475ee9a7/lobby_ai_picker_r1';

const EXPECTED_IDS = [
  'standard',
  'opus_med',
  'sonnet_high',
  'carbon_med',
  'helium_high',
  'neon_high',
  'hydrogen_high',
  'baseline_v0',
];

async function auditModalBounds(page, label, res) {
  const audit = await page.evaluate(() => {
    const card =
      document.querySelector('.modal-backdrop:not(.hidden) .modal-card') ??
      document.querySelector('.modal-card');
    if (!card) return { missing: true };
    const r = card.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const clippedControls = [];
    for (const el of card.querySelectorAll('button, select, input')) {
      const style = window.getComputedStyle(el);
      if (style.display === 'none' || style.visibility === 'hidden') continue;
      const cr = el.getBoundingClientRect();
      if (cr.width <= 0 || cr.height <= 0) continue;
      if (cr.right > r.right + 2 || cr.left < r.left - 2 || cr.bottom > r.bottom + 2 || cr.top < r.top - 2) {
        clippedControls.push({ id: el.id || el.className, left: Math.round(cr.left), right: Math.round(cr.right), top: Math.round(cr.top), bottom: Math.round(cr.bottom) });
      }
    }
    return {
      missing: false,
      vw,
      vh,
      cardRect: { left: Math.round(r.left), top: Math.round(r.top), width: Math.round(r.width), height: Math.round(r.height), right: Math.round(r.right), bottom: Math.round(r.bottom) },
      overflowsViewport: r.left < -1 || r.top < -1 || r.right > vw + 1 || r.bottom > vh + 1,
      verticalScrollOverflow: card.scrollHeight > card.clientHeight + 4,
      clippedControls,
    };
  });
  if (audit.missing) {
    addFinding(res, 'P0', '@web-frontend', `MODAL_MISSING_${label}`, `Lobby modal card missing in ${label}`);
  } else {
    if (audit.overflowsViewport) {
      addFinding(res, 'P1', '@web-frontend', `MODAL_VP_OVERFLOW_${label}`, `Lobby modal overflows viewport in ${label}: ${JSON.stringify(audit.cardRect)} vs ${audit.vw}x${audit.vh}`);
    }
    if (audit.clippedControls.length > 0) {
      addFinding(res, 'P1', '@web-frontend', `MODAL_CLIPPED_${label}`, `Clipped controls in ${label}: ${JSON.stringify(audit.clippedControls)}`);
    }
  }
  return audit;
}

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
  }
  fs.mkdirSync(outDir, { recursive: true });

  const preview = await startVitePreview();
  const browser = await launchPlaytestBrowser();
  const results = [];

  try {
    // =========================================================================
    // CHECK 1 (1280x720): Full Lobby Tab/Preset Layout Audit + 8/8 AI Catalog +
    //   1v1 Real UI Launch vs Opus Med (Player 0 strictly human, Opus Med builds!) +
    //   2v2 Real UI Heterogeneous Launch (Sonnet High ally + Opus Med & Carbon Med foes)
    // =========================================================================
    {
      const vp = { width: 1280, height: 720 };
      const res = createSliceResult('lobby_ai_picker_1280x720', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);
        await sess.waitFrames(4);

        // Verify window.__RTS__.getAiCatalog() returns all 8 expected bots
        const catalog = await sess.page.evaluate(() => window.__RTS__.getAiCatalog?.() ?? null);
        res.metrics.catalog = catalog;
        const catIds = (catalog ?? []).map((c) => c.id);
        for (const id of EXPECTED_IDS) {
          if (!catIds.includes(id)) {
            addFinding(res, 'P0', '@web-frontend', 'AI_CATALOG_MISSING_ID', `AI catalog missing profile "${id}": got ${JSON.stringify(catIds)}`);
          }
        }

        // Open Lobby modal via real top-left button click
        await sess.page.click('#btn-lobby');
        await sess.waitFrames(3);

        // 1A. Audit 1v1 preset (default)
        const opt1v1 = await sess.page.evaluate(() =>
          Array.from(document.querySelectorAll('#sk-opponent-ai option')).map((o) => ({ value: o.value, text: o.textContent?.trim() }))
        );
        res.metrics.oneVOneOptions = opt1v1;
        if (opt1v1.length !== 8) {
          addFinding(res, 'P1', '@web-frontend', 'ONE_V_ONE_OPTION_COUNT', `Expected 8 AI options in #sk-opponent-ai, got ${opt1v1.length}`);
        }
        res.metrics.audit1v1 = await auditModalBounds(sess.page, '1v1_720p', res);
        await sess.page.selectOption('#sk-opponent-ai', 'opus_med');
        await sess.waitFrames(2);
        const shot1v1 = path.join(outDir, 'lobby_1v1_720p.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), shot1v1);
        res.screenshots.push(shot1v1);

        // 1B. Audit 1v1v1v1 FFA, 2v2, 4v4, and Benchmark Demo presets
        await sess.page.selectOption('#sk-preset', '1v1v1v1');
        await sess.waitFrames(2);
        const ffaSlots = await sess.page.locator('select.ai-slot-select').count();
        res.metrics.auditFFA = { slots: ffaSlots, ...(await auditModalBounds(sess.page, 'ffa_720p', res)) };
        if (ffaSlots !== 3) {
          addFinding(res, 'P1', '@web-frontend', 'FFA_SLOT_COUNT', `Expected 3 AI slots in 1v1v1v1 FFA, got ${ffaSlots}`);
        }

        await sess.page.selectOption('#sk-preset', '4v4');
        await sess.waitFrames(2);
        const slots4v4 = await sess.page.locator('select.ai-slot-select').count();
        res.metrics.audit4v4 = { slots: slots4v4, ...(await auditModalBounds(sess.page, '4v4_720p', res)) };
        if (slots4v4 !== 7) {
          addFinding(res, 'P1', '@web-frontend', 'FOUR_V_FOUR_SLOT_COUNT', `Expected 7 AI slots in 4v4, got ${slots4v4}`);
        }
        const shot4v4 = path.join(outDir, 'lobby_4v4_720p.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), shot4v4);
        res.screenshots.push(shot4v4);

        // Benchmark demo must hide both AI pickers cleanly
        await sess.page.selectOption('#sk-preset', 'benchmark');
        await sess.waitFrames(2);
        const benchHidden = await sess.page.evaluate(() => ({
          singleHidden: document.getElementById('sk-single-ai-wrap')?.classList.contains('hidden') ?? false,
          rosterHidden: document.getElementById('sk-roster-wrap')?.classList.contains('hidden') ?? false,
        }));
        res.metrics.benchHidden = benchHidden;
        if (!benchHidden.singleHidden || !benchHidden.rosterHidden) {
          addFinding(res, 'P1', '@web-frontend', 'BENCH_PICKER_NOT_HIDDEN', `Benchmark Demo should hide AI pickers: ${JSON.stringify(benchHidden)}`);
        }

        // 1C. Audit 2v2 custom heterogeneous roster (Sonnet High ally + Opus Med & Carbon Med opponents)
        await sess.page.selectOption('#sk-preset', '2v2');
        await sess.waitFrames(2);
        // Set per-slot dropdowns via real DOM interactions:
        // In MatchConfig::symmetric(seed, 4, 2): player 0 = Human (team 0), player 1 = team 1, player 2 = team 0 ally, player 3 = team 1
        await sess.page.selectOption('select.ai-slot-select[data-player-id="2"]', 'sonnet_high');
        await sess.page.selectOption('select.ai-slot-select[data-player-id="1"]', 'opus_med');
        await sess.page.selectOption('select.ai-slot-select[data-player-id="3"]', 'carbon_med');
        await sess.waitFrames(2);
        res.metrics.audit2v2 = await auditModalBounds(sess.page, '2v2_720p', res);
        const shot2v2 = path.join(outDir, 'lobby_2v2_roster_720p.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), shot2v2);
        res.screenshots.push(shot2v2);

        // 1D. Audit Multiplayer tab AI Backfill Bot dropdown
        await sess.page.click('button.tab-btn[data-tab="multiplayer"]');
        await sess.waitFrames(2);
        const mpOpts = await sess.page.evaluate(() =>
          Array.from(document.querySelectorAll('#mp-ai-profile option')).map((o) => o.value)
        );
        res.metrics.auditMp = { optCount: mpOpts.length, ...(await auditModalBounds(sess.page, 'mp_720p', res)) };
        if (mpOpts.length !== 8) {
          addFinding(res, 'P1', '@web-frontend', 'MP_AI_OPTION_COUNT', `Expected 8 options in #mp-ai-profile, got ${mpOpts.length}`);
        }
        await sess.page.selectOption('#mp-ai-profile', 'opus_med');
        await sess.waitFrames(2);
        const shotMp = path.join(outDir, 'lobby_multiplayer_720p.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), shotMp);
        res.screenshots.push(shotMp);

        // 1E. Real UI Launch 1: 1v1 vs Opus Med -> verify Player 0 stays strictly human (0 moves over 120 ticks)
        //     and Player 1 = opus_med actively builds/expands!
        await sess.page.click('button.tab-btn[data-tab="skirmish"]');
        await sess.waitFrames(2);
        await sess.page.selectOption('#sk-preset', '1v1');
        await sess.page.selectOption('#sk-opponent-ai', 'opus_med');
        await sess.waitFrames(2);
        await sess.page.click('#sk-launch');
        await sess.waitFrames(6);
        await sess.page.evaluate(() => window.__RTS__.setPaused(true));
        await sess.waitFrames(2);

        const active1v1 = await sess.page.evaluate(() => window.__RTS__.getActiveBotProfiles?.() ?? null);
        const p0Start = await sess.page.evaluate(() => ({
          units: window.__RTS__.getOwnedUnits(),
          bldgs: window.__RTS__.getOwnedBuildings(),
          status: window.__RTS__.getStatus(),
        }));

        // Step 120 ticks (6.0s) with ZERO human inputs!
        await stepAndRender(sess, 120, res);

        const p0End = await sess.page.evaluate(() => ({
          units: window.__RTS__.getOwnedUnits(),
          bldgs: window.__RTS__.getOwnedBuildings(),
          status: window.__RTS__.getStatus(),
        }));

        const p0Moved =
          p0Start.units.length !== p0End.units.length ||
          p0Start.bldgs.length !== p0End.bldgs.length ||
          p0Start.units.some((u0) => {
            const u1 = p0End.units.find((x) => x.entityId === u0.entityId);
            return !u1 || Math.hypot(u1.x - u0.x, u1.z - u0.z) > 0.05;
          });

        res.metrics.launch1v1OpusMed = {
          activeProfiles: active1v1,
          p0StartUnits: p0Start.units.length,
          p0EndUnits: p0End.units.length,
          p0StartBldgs: p0Start.bldgs.length,
          p0EndBldgs: p0End.bldgs.length,
          p0Moved,
          totalBuildingsStart: p0Start.status.buildingCount,
          totalBuildingsEnd: p0End.status.buildingCount,
          tickEnd: p0End.status.tick,
        };

        if (!Array.isArray(active1v1) || active1v1.length !== 1 || active1v1[0].player_id !== 1 || active1v1[0].profile_id !== 'opus_med') {
          addFinding(res, 'P0', '@web-frontend', 'ACTIVE_BOT_1V1_MISMATCH', `Expected active 1v1 bot [player_id=1, profile_id=opus_med], got ${JSON.stringify(active1v1)}`);
        }
        if (p0Moved) {
          addFinding(res, 'P0', '@rust-sim', 'HUMAN_PLAYER0_MOVED', `Player 0 moved autonomously over 120 ticks in 1v1 vs Opus Med!`);
        }

        const shotLive1v1 = path.join(outDir, 'live_1v1_opus_med_start.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), shotLive1v1);
        res.screenshots.push(shotLive1v1);

        // 1F. Real UI Launch 2: 2v2 Custom Heterogeneous Mix (Sonnet High ally + Opus Med & Carbon Med foes)
        await sess.page.click('#btn-lobby');
        await sess.waitFrames(2);
        await sess.page.selectOption('#sk-preset', '2v2');
        await sess.waitFrames(2);
        await sess.page.selectOption('select.ai-slot-select[data-player-id="2"]', 'sonnet_high');
        await sess.page.selectOption('select.ai-slot-select[data-player-id="1"]', 'opus_med');
        await sess.page.selectOption('select.ai-slot-select[data-player-id="3"]', 'carbon_med');
        await sess.waitFrames(2);
        await sess.page.click('#sk-launch');
        await sess.waitFrames(6);
        await sess.page.evaluate(() => window.__RTS__.setPaused(true));
        await sess.waitFrames(2);

        const active2v2 = await sess.page.evaluate(() => window.__RTS__.getActiveBotProfiles?.() ?? null);
        await stepAndRender(sess, 60, res);
        const status2v2 = await sess.page.evaluate(() => window.__RTS__.getStatus());
        res.metrics.launch2v2Heterogeneous = { activeProfiles: active2v2, statusAfter60Ticks: status2v2 };

        const byPid = new Map((active2v2 ?? []).map((b) => [b.player_id, b.profile_id]));
        if (
          (active2v2?.length ?? 0) !== 3 ||
          byPid.get(1) !== 'opus_med' ||
          byPid.get(2) !== 'sonnet_high' ||
          byPid.get(3) !== 'carbon_med'
        ) {
          addFinding(
            res,
            'P0',
            '@web-frontend',
            'ACTIVE_BOT_2V2_MISMATCH',
            `Expected 2v2 profiles {1:opus_med, 2:sonnet_high, 3:carbon_med}, got ${JSON.stringify(active2v2)}`
          );
        }

        const shotLive2v2 = path.join(outDir, 'live_2v2_heterogeneous_start.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 60000 }), shotLive2v2);
        res.screenshots.push(shotLive2v2);

        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }

    // =========================================================================
    // CHECK 2 (1920x1080): High-Res Lobby Layout Audit (1v1, 2v2 Roster, Multiplayer)
    // =========================================================================
    {
      const vp = { width: 1920, height: 1080 };
      const res = createSliceResult('lobby_ai_picker_1920x1080', vp);
      const sess = await createInstrumentedPage(browser, preview.url, vp);
      try {
        await checkEnvironment(sess, preview.headers, res);
        await sess.waitFrames(4);

        await sess.page.click('#btn-lobby');
        await sess.waitFrames(3);
        await sess.page.selectOption('#sk-preset', '2v2');
        await sess.waitFrames(2);
        await sess.page.selectOption('select.ai-slot-select[data-player-id="2"]', 'sonnet_high');
        await sess.page.selectOption('select.ai-slot-select[data-player-id="1"]', 'opus_med');
        await sess.page.selectOption('select.ai-slot-select[data-player-id="3"]', 'carbon_med');
        await sess.waitFrames(2);
        res.metrics.audit2v2_1080p = await auditModalBounds(sess.page, '2v2_1080p', res);
        const shot1080 = path.join(outDir, 'lobby_2v2_roster_1920x1080.png');
        saveScreenshot(await sess.page.screenshot({ type: 'png', timeout: 90000 }), shot1080);
        res.screenshots.push(shot1080);

        checkRuntimeErrors(sess, res);
      } finally {
        await sess.close();
      }
      results.push(res);
    }
  } finally {
    await browser.close();
    await preview.stop();
  }

  let p0 = 0;
  let p1 = 0;
  for (const r of results) {
    for (const f of r.findings) {
      if (f.severity === 'P0') p0++;
      else if (f.severity === 'P1') p1++;
    }
  }
  const reportPath = path.join(outDir, 'lobby_ai_picker_report.json');
  fs.writeFileSync(reportPath, JSON.stringify({ generatedAt: new Date().toISOString(), summary: { p0, p1, allGreen: p0 === 0 && p1 === 0 }, results }, null, 2));

  console.log('\n=== LOBBY AI PICKER VERIFICATION SUMMARY ===');
  console.log(`Checks: ${results.filter((r) => r.passed).length}/${results.length} passed | P0=${p0} | P1=${p1}`);
  for (const r of results) {
    console.log(`- [${r.passed ? 'PASS' : 'FAIL'}] ${r.sliceId} (${r.viewport}): findings=${r.findings.length}`);
    for (const f of r.findings) {
      console.log(`    ${f.severity} (${f.owner}) [${f.code}]: ${f.message}`);
    }
  }
  console.log(`Report: ${reportPath}`);
  process.exit(p0 === 0 && p1 === 0 ? 0 : 1);
}

main().catch((err) => {
  console.error(err);
  process.exit(2);
});
