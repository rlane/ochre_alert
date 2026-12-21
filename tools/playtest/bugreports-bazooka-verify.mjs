#!/usr/bin/env node
/**
 * Fast, bounded-timeout Playwright verification script for:
 *  1. Oil Derrick Colors — Neutral (tick-2986 bugreport) vs. Captured (Team 0 Blue)
 *  2. Fortified-Only Bazookas & Infantry Attack-Approach Fix + Help/Tooltip text
 *  3. Live 8v8v8v8 Multiplayer (seed=346977, teams=4, 32p AI backfill) against real rts-server:
 *     - 4-team terrain sync (no Barracks on roads, grounded Oil Derricks, grounded Tanks)
 *     - All 7 AI teammates on Team 0 build opening Barracks cleanly
 *     - F9 multiplayer bug report export: team_count===4, player_count===32, non-empty git_commit
 *
 * Run via:
 *   timeout 180 node tools/playtest/bugreports-bazooka-verify.mjs
 */

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import {
  REPO_ROOT,
  createInstrumentedPage,
  findFreePort,
  launchPlaytestBrowser,
  startVitePreview,
} from './lib/browser.mjs';
import {
  BuildingKind,
  UnitFlags,
  UnitKind,
  addFinding,
  checkEnvironment,
  checkRuntimeErrors,
  createSliceResult,
  projectWorld,
  realClickScreen,
  stepAndRender,
} from './lib/checks.mjs';
import { saveScreenshot } from './lib/filmstrip.mjs';

const DEFAULT_OUT_DIR =
  '/home/rlane/.gemini/antigravity-cli/brain/2a03e946-ad61-42b9-9dee-ecb0153429ba/bugreports_bazooka_verify';
const TICK_2986_PATH =
  '/tmp/rts-bugreport/ochre-alert-bugreport-tick-2986-2026-12-20T20-29-59.oabug.json';

function sleep(ms) {
  return new Promise((r) => setTimeout(r, ms));
}

function findServerBinary() {
  const dbg = path.join(REPO_ROOT, 'target', 'debug', 'rts-server');
  if (fs.existsSync(dbg)) return dbg;
  const rel = path.join(REPO_ROOT, 'target', 'release', 'rts-server');
  if (fs.existsSync(rel)) return rel;
  throw new Error('Missing rts-server binary in target/debug or target/release. Run cargo build -p rts-server.');
}

async function startRtsServer({ port, teams = 4, seed = 346977, maxPlayers = 32, tickHz = 80 }) {
  const bin = findServerBinary();
  const args = [
    '--bind',
    `127.0.0.1:${port}`,
    '--tick-hz',
    String(tickHz),
    '--max-players',
    String(maxPlayers),
    '--teams',
    String(teams),
    '--seed',
    String(seed),
  ];

  const logs = [];
  const proc = spawn(bin, args, {
    cwd: REPO_ROOT,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  proc.stdout.on('data', (d) => logs.push(d.toString()));
  proc.stderr.on('data', (d) => logs.push(d.toString()));

  let exited = false;
  proc.on('exit', () => {
    exited = true;
  });

  const deadline = Date.now() + 20000;
  while (Date.now() < deadline) {
    if (exited) {
      throw new Error(`rts-server exited early:\n${logs.join('')}`);
    }
    const ok = await new Promise((resolve) => {
      const s = net.createConnection({ host: '127.0.0.1', port }, () => {
        s.destroy();
        resolve(true);
      });
      s.on('error', () => resolve(false));
    });
    if (ok) break;
    await sleep(150);
  }

  return {
    port,
    proc,
    logs,
    async stop() {
      if (!exited && proc.pid) {
        try {
          proc.kill('SIGTERM');
        } catch {}
        await sleep(300);
        if (!exited) {
          try {
            proc.kill('SIGKILL');
          } catch {}
        }
      }
      try {
        proc.unref();
      } catch {}
    },
  };
}

async function main() {
  let outDir = DEFAULT_OUT_DIR;
  for (const a of process.argv.slice(2)) {
    if (a.startsWith('--out-dir=')) outDir = a.slice('--out-dir='.length);
  }
  fs.mkdirSync(outDir, { recursive: true });

  const vp = { width: 1280, height: 720 };
  const res = createSliceResult('bugreports_bazooka_verify', vp);

  let preview = null;
  let browser = null;
  let rtsServer = null;
  let session = null;
  let exitCode = 0;

  try {
    preview = await startVitePreview();
    browser = await launchPlaytestBrowser();
    session = await createInstrumentedPage(browser, preview.url, vp);

    await checkEnvironment(session, preview.headers, res);

    // =========================================================================
    // 1. OIL DERRICK COLORS — NEUTRAL (tick-2986) vs. CAPTURED (Team 0 Blue)
    // =========================================================================
    console.log('[1/3] Verifying Oil Derrick Neutral (tick-2986) & Captured Team Colors...');
    if (!fs.existsSync(TICK_2986_PATH)) {
      addFinding(res, 'P0', '@playtester-fix', 'MISSING_BUGREPORT', `Missing ${TICK_2986_PATH}`);
    } else {
      const rawJson = fs.readFileSync(TICK_2986_PATH, 'utf8');
      const parsed = JSON.parse(rawJson);
      const loadOk = await session.page.evaluate(async (raw) => {
        const ok = await window.__RTS__.loadBugReportJson(raw);
        await window.__RTS__.setPaused(true);
        return ok;
      }, rawJson);

      if (!loadOk) {
        addFinding(res, 'P0', '@web-frontend', 'LOAD_TICK_2986_FAILED', 'loadBugReportJson returned false for tick-2986');
      } else {
        const cam = parsed?.client_meta?.camera;
        if (cam && typeof cam.frustumHalfH === 'number') {
          await session.page.evaluate(
            ({ h, x, z }) => window.__RTS__.setZoom(h, x, z),
            { h: cam.frustumHalfH, x: cam.targetX, z: cam.targetZ }
          );
        }
        await session.waitFrames(6);

        const neutralShot = path.join(outDir, '01_oil_derrick_neutral_after.png');
        saveScreenshot(await session.page.screenshot({ type: 'png', timeout: 30000 }), neutralShot);
        res.screenshots.push(neutralShot);

        const derricks2986 = await session.page.evaluate((kind) => {
          const vis = window.__RTS__.getVisibleEntitiesSample(256);
          return vis.buildings.filter((b) => b.kind === kind);
        }, BuildingKind.OilDerrick);
        res.metrics.oilDerrickNeutral = {
          loadedTick: await session.page.evaluate(() => window.__RTS__.getStatus().tick),
          visibleDerricks: derricks2986.length,
          neutralCount: derricks2986.filter((d) => d.team === 255).length,
          camera: cam ?? null,
        };
      }
    }

    // 1B. Captured Oil Derrick (oil_derrick_capture scenario -> 3 Engineers capture hilltop derrick)
    await session.page.evaluate(async () => {
      await window.__RTS__.loadScenario('oil_derrick_capture');
      await window.__RTS__.setPaused(true);
      window.__RTS__.setZoom(140, 128, 128);
    });
    await session.waitFrames(4);

    const captureSetup = await session.page.evaluate(({ bKind, uKind }) => {
      const vis = window.__RTS__.getVisibleEntitiesSample(256);
      const derricks = vis.buildings.filter((b) => b.kind === bKind && b.team === 255);
      const hilltop = derricks.find((d) => d.y > 2.5) ?? derricks[0] ?? null;
      const owned = window.__RTS__.getOwnedUnits().filter((u) => u.kind === uKind);
      const nearEngs = hilltop
        ? owned
            .map((e) => ({ ...e, dist: Math.hypot(e.x - hilltop.x, e.z - hilltop.z) }))
            .filter((e) => e.dist < 10.0)
        : [];
      return { hilltop, nearEngs };
    }, { bKind: BuildingKind.OilDerrick, uKind: UnitKind.Engineer });

    if (!captureSetup.hilltop || captureSetup.nearEngs.length === 0) {
      addFinding(res, 'P0', '@rust-sim', 'OIL_DERRICK_SCENARIO_MISSING', 'Could not locate hilltop Oil Derrick and nearby Engineers');
    } else {
      const hd = captureSetup.hilltop;
      await session.page.evaluate(({ x, z }) => window.__RTS__.setZoom(14, x, z), hd);
      await session.waitFrames(4);

      await session.page.keyboard.press('Escape');
      await session.waitFrames(1);
      for (let i = 0; i < captureSetup.nearEngs.length; i++) {
        const eng = captureSetup.nearEngs[i];
        const pt = await projectWorld(session.page, eng.x, hd.y + 0.5, eng.z);
        if (pt?.visible) {
          if (i > 0) await session.page.keyboard.down('Shift');
          await realClickScreen(session, pt.x, pt.y, 'left');
          if (i > 0) await session.page.keyboard.up('Shift');
          await session.waitFrames(1);
        }
      }

      const derrickPt = await projectWorld(session.page, hd.x, hd.y + 1.2, hd.z);
      if (derrickPt?.visible) {
        await realClickScreen(session, derrickPt.x, derrickPt.y, 'right');
      }

      await stepAndRender(session, 460);

      const capturedDerrick = await session.page.evaluate(({ eid }) => {
        const vis = window.__RTS__.getVisibleEntitiesSample(256);
        return vis.buildings.find((b) => b.entityId === eid) ?? null;
      }, { eid: hd.entityId });

      res.metrics.oilDerrickCaptured = {
        entityId: hd.entityId,
        teamAfter: capturedDerrick?.team ?? null,
        ownerAfter: capturedDerrick?.owner ?? null,
        engineersUsed: captureSetup.nearEngs.length,
      };

      if (!capturedDerrick || capturedDerrick.team !== 0) {
        addFinding(
          res,
          'P0',
          '@rust-sim',
          'OIL_DERRICK_NOT_CAPTURED',
          `Expected Oil Derrick ${hd.entityId} to be captured by Team 0, got team=${capturedDerrick?.team}`
        );
      }

      await session.page.evaluate(({ x, z }) => window.__RTS__.setZoom(10.5, x, z), hd);
      await session.waitFrames(6);
      const capturedShot = path.join(outDir, '02_oil_derrick_captured_team_color.png');
      saveScreenshot(await session.page.screenshot({ type: 'png', timeout: 30000 }), capturedShot);
      res.screenshots.push(capturedShot);
    }

    // =========================================================================
    // 2. FORTIFIED-ONLY BAZOOKAS & INFANTRY ATTACK-APPROACH FIX + HELP/TOOLTIP
    // =========================================================================
    console.log('[2/3] Verifying Fortified-Only Bazookas, Infantry Attack-Approach & UI Help/Tooltip...');
    await session.page.evaluate(async () => {
      await window.__RTS__.loadScenario('infantry_bridge');
      await window.__RTS__.setPaused(true);
      window.__RTS__.setOmniscient(true);
      window.__RTS__.selectOwnedUnits();
      // Advance unfortified Infantry toward NE corner until Team 1 Barracks enters vision (> 13.0 away)
      window.__RTS__.issueMoveSelected(200, 56);
      window.__RTS__.setZoom(32, 206, 50);
    });
    await session.waitFrames(3);

    // Check Infantry Fortify tooltip on command bar while Infantry are selected
    const tooltipInfo = await session.page.evaluate(() => {
      const fortBtn = document.getElementById('cb-fort');
      const unfortBtn = document.getElementById('cb-unfort');
      return {
        fortTitle: fortBtn?.getAttribute('title') ?? '',
        fortText: fortBtn?.textContent?.trim() ?? '',
        unfortTitle: unfortBtn?.getAttribute('title') ?? '',
      };
    });

    // Check `?` Help modal text for Fortify enabling Bazooka
    await session.page.keyboard.press('?');
    await session.waitFrames(2);
    const helpInfo = await session.page.evaluate(() => {
      const modal = document.getElementById('help-modal');
      return {
        isOpen: window.__RTS__.isHelpOpen(),
        text: modal?.textContent ?? '',
      };
    });
    await session.page.keyboard.press('Escape');
    await session.waitFrames(2);

    const tooltipMentionsBazooka = /bazooka/i.test(tooltipInfo.fortTitle);
    const helpMentionsBazooka = /fortify/i.test(helpInfo.text) && /bazooka/i.test(helpInfo.text);
    res.metrics.bazookaUiCopy = {
      tooltipInfo,
      tooltipMentionsBazooka,
      helpOpenWorked: helpInfo.isOpen,
      helpMentionsBazooka,
    };
    if (!tooltipMentionsBazooka) {
      addFinding(res, 'P1', '@web-frontend', 'FORTIFY_TOOLTIP_NO_BAZOOKA', `Expected #cb-fort tooltip to mention Bazooka, got: "${tooltipInfo.fortTitle}"`);
    }
    if (!helpMentionsBazooka) {
      addFinding(res, 'P1', '@web-frontend', 'HELP_MODAL_NO_BAZOOKA', 'Help modal does not mention Fortify enabling Bazooka');
    }

    // Step until our advancing Infantry reveal Team 1's Barracks (still > 13.0 Bazooka range away)
    let bazSetup = { enemyBarracks: null, infCount: 0, initialMinDist: null };
    for (let s = 0; s < 14; s++) {
      await session.page.evaluate(() => window.__RTS__.stepTicks(80));
      bazSetup = await session.page.evaluate(({ bKind, uKind }) => {
        const vis = window.__RTS__.getVisibleEntitiesSample(256);
        const enemyBarracks = vis.buildings.find((b) => b.team === 1 && b.kind === bKind) ?? null;
        const ownInf = window.__RTS__.getOwnedUnits().filter((u) => u.kind === uKind);
        return {
          enemyBarracks,
          infCount: ownInf.length,
          initialMinDist: enemyBarracks && ownInf.length > 0
            ? Math.min(...ownInf.map((u) => Math.hypot(u.x - enemyBarracks.x, u.z - enemyBarracks.z)))
            : null,
        };
      }, { bKind: BuildingKind.Barracks, uKind: UnitKind.Infantry });
      if (bazSetup.enemyBarracks) break;
    }
    await session.waitFrames(2);

    if (!bazSetup.enemyBarracks || bazSetup.infCount === 0) {
      addFinding(
        res,
        'P0',
        '@rust-sim',
        'BAZOOKA_SCENARIO_SETUP_FAILED',
        `Missing enemy Barracks or friendly Infantry in infantry_bridge: ${JSON.stringify(bazSetup)}`
      );
    } else {
      const eb = bazSetup.enemyBarracks;

      // Stop Infantry, re-select all owned Infantry, and issue real RMB AttackEntity on enemy Barracks!
      await session.page.evaluate(() => window.__RTS__.selectOwnedUnits());
      await session.page.keyboard.press('x');
      await session.waitFrames(2);

      // Center on enemy Barracks and RMB click it to issue AttackEntity order to unfortified Infantry
      await session.page.evaluate(({ x, z }) => window.__RTS__.setZoom(18, x, z), eb);
      await session.waitFrames(3);
      const ebPt = await projectWorld(session.page, eb.x, eb.y + 1.0, eb.z);
      if (!ebPt?.visible) {
        addFinding(res, 'P0', '@playtester-fix', 'ENEMY_BARRACKS_OFFSCREEN', 'Could not project enemy Barracks to screen');
      } else {
        await realClickScreen(session, ebPt.x, ebPt.y, 'right');
      }

      // Step ticks until unfortified Infantry walk into <= 13.0 Bazooka range (up to 600 ticks)
      const initialBarracksHp = typeof eb.hpRatio === 'number' ? eb.hpRatio : 1.0;
      let reachedRange = false;
      let minDistUnfortified = Infinity;
      let unfortifiedShotsObserved = 0;
      let unfortifiedHpMin = initialBarracksHp;
      let ticksWalked = 0;

      for (let step = 0; step < 10; step++) {
        await session.page.evaluate(() => window.__RTS__.stepTicks(60));
        ticksWalked += 60;
        const probe = await session.page.evaluate(({ eid, uFlagShooting, uFlagFortified }) => {
          const ownInf = window.__RTS__.getOwnedUnits().filter((u) => u.kind === 1);
          const vis = window.__RTS__.getVisibleEntitiesSample(256);
          const b = vis.buildings.find((x) => x.entityId === eid) ?? null;
          const minDist = b && ownInf.length > 0
            ? Math.min(...ownInf.map((u) => Math.hypot(u.x - b.x, u.z - b.z)))
            : Infinity;
          const shooting = ownInf.filter((u) => (u.flags & uFlagShooting) !== 0).length;
          const fortified = ownInf.filter((u) => (u.flags & uFlagFortified) !== 0).length;
          return {
            minDist,
            shooting,
            fortified,
            hpRatio: b ? b.hpRatio : null,
            flyingTracers: window.__RTS__.getActiveFlyingTracerCount(),
          };
        }, { eid: eb.entityId, uFlagShooting: UnitFlags.Shooting, uFlagFortified: UnitFlags.Fortified });

        if (probe.minDist < minDistUnfortified) minDistUnfortified = probe.minDist;
        if (probe.shooting > 0 || probe.flyingTracers > 0) unfortifiedShotsObserved += probe.shooting + probe.flyingTracers;
        if (typeof probe.hpRatio === 'number' && probe.hpRatio < unfortifiedHpMin) {
          unfortifiedHpMin = probe.hpRatio;
        }
        if (probe.minDist <= 13.0) {
          reachedRange = true;
          // Step 60 more ticks while unfortified in range to prove 0 Bazookas fired while unfortified!
          await session.page.evaluate(() => window.__RTS__.stepTicks(60));
          ticksWalked += 60;
          const holdProbe = await session.page.evaluate(({ eid, uFlagShooting }) => {
            const ownInf = window.__RTS__.getOwnedUnits().filter((u) => u.kind === 1);
            const vis = window.__RTS__.getVisibleEntitiesSample(256);
            const b = vis.buildings.find((x) => x.entityId === eid) ?? null;
            return {
              minDist: b && ownInf.length > 0 ? Math.min(...ownInf.map((u) => Math.hypot(u.x - b.x, u.z - b.z))) : Infinity,
              shooting: ownInf.filter((u) => (u.flags & uFlagShooting) !== 0).length,
              hpRatio: b ? b.hpRatio : null,
              flyingTracers: window.__RTS__.getActiveFlyingTracerCount(),
            };
          }, { eid: eb.entityId, uFlagShooting: UnitFlags.Shooting });
          if (holdProbe.minDist < minDistUnfortified) minDistUnfortified = holdProbe.minDist;
          if (holdProbe.shooting > 0 || holdProbe.flyingTracers > 0) {
            unfortifiedShotsObserved += holdProbe.shooting + holdProbe.flyingTracers;
          }
          if (typeof holdProbe.hpRatio === 'number' && holdProbe.hpRatio < unfortifiedHpMin) {
            unfortifiedHpMin = holdProbe.hpRatio;
          }
          break;
        }
      }

      const unfortifiedDamageDealt = initialBarracksHp - unfortifiedHpMin;
      res.metrics.infantryUnfortifiedApproach = {
        initialMinDist: Number(bazSetup.initialMinDist.toFixed(2)),
        minDistUnfortified: Number(minDistUnfortified.toFixed(2)),
        reachedBazookaRange13: reachedRange,
        ticksWalked,
        unfortifiedShotsObserved,
        initialBarracksHp: Number(initialBarracksHp.toFixed(4)),
        enemyBarracksHpMinWhileUnfortified: Number(unfortifiedHpMin.toFixed(4)),
        unfortifiedDamageDealt: Number(unfortifiedDamageDealt.toFixed(4)),
      };
      console.log(
        `  Unfortified approach: initDist=${bazSetup.initialMinDist.toFixed(1)} -> minDist=${minDistUnfortified.toFixed(2)} (<=13: ${reachedRange}), shots=${unfortifiedShotsObserved}, bldgHp=${initialBarracksHp.toFixed(3)}->${unfortifiedHpMin.toFixed(3)}`
      );

      if (!reachedRange) {
        addFinding(
          res,
          'P0',
          '@rust-sim',
          'INFANTRY_STALLED_OUT_OF_RANGE',
          `Unfortified Infantry failed to approach within <= 13.0 Bazooka range (minDist=${minDistUnfortified.toFixed(2)})`
        );
      }
      if (unfortifiedShotsObserved > 0 || unfortifiedDamageDealt > 0.005) {
        addFinding(
          res,
          'P0',
          '@rust-sim',
          'UNFORTIFIED_BAZOOKA_FIRED',
          `Unfortified Infantry fired/damaged enemy Building! shots=${unfortifiedShotsObserved}, damageDealt=${unfortifiedDamageDealt.toFixed(4)}`
        );
      }

      // Press `F` to fortify the selected Infantry!
      await session.page.evaluate(() => window.__RTS__.selectOwnedUnits());
      await session.waitFrames(1);
      await session.page.keyboard.press('f');

      let fortifiedCountMax = 0;
      let fortifiedShootingMax = 0;
      let fortifiedTracersMax = 0;
      let hpAfterFortify = 1.0;
      let shot06Saved = false;

      // Center camera between the Infantry and enemy Barracks
      await session.page.evaluate(({ bx, bz }) => {
        const ownInf = window.__RTS__.getOwnedUnits().filter((u) => u.kind === 1);
        const cx = ownInf.length ? ownInf.reduce((s, u) => s + u.x, 0) / ownInf.length : bx;
        const cz = ownInf.length ? ownInf.reduce((s, u) => s + u.z, 0) / ownInf.length : bz;
        window.__RTS__.setZoom(14, (cx + bx) * 0.5, (cz + bz) * 0.5);
      }, { bx: eb.x, bz: eb.z });

      for (let i = 0; i < 16; i++) {
        await session.page.evaluate(() => window.__RTS__.stepTicks(15));
        const fProbe = await session.page.evaluate(({ eid, uFlagFortified, uFlagShooting }) => {
          const ownInf = window.__RTS__.getOwnedUnits().filter((u) => u.kind === 1);
          const vis = window.__RTS__.getVisibleEntitiesSample(256);
          const b = vis.buildings.find((x) => x.entityId === eid) ?? null;
          return {
            fortified: ownInf.filter((u) => (u.flags & uFlagFortified) !== 0).length,
            shooting: ownInf.filter((u) => (u.flags & uFlagShooting) !== 0).length,
            tracers: window.__RTS__.getActiveFlyingTracerCount(),
            hpRatio: b ? b.hpRatio : 0,
          };
        }, { eid: eb.entityId, uFlagFortified: UnitFlags.Fortified, uFlagShooting: UnitFlags.Shooting });

        if (fProbe.fortified > fortifiedCountMax) fortifiedCountMax = fProbe.fortified;
        if (fProbe.shooting > fortifiedShootingMax) fortifiedShootingMax = fProbe.shooting;
        if (fProbe.tracers > fortifiedTracersMax) fortifiedTracersMax = fProbe.tracers;
        if (fProbe.hpRatio < hpAfterFortify) hpAfterFortify = fProbe.hpRatio;

        if (!shot06Saved && fProbe.fortified > 0 && (fProbe.tracers > 0 || fProbe.shooting > 0 || fProbe.hpRatio < initialBarracksHp - 0.05)) {
          await session.waitFrames(2);
          const shot06 = path.join(outDir, '06_infantry_fortified_bazooka.png');
          saveScreenshot(await session.page.screenshot({ type: 'png', timeout: 30000 }), shot06);
          res.screenshots.push(shot06);
          shot06Saved = true;
        }
        if (shot06Saved && hpAfterFortify < 0.85) break;
      }

      if (!shot06Saved) {
        const shot06 = path.join(outDir, '06_infantry_fortified_bazooka.png');
        saveScreenshot(await session.page.screenshot({ type: 'png', timeout: 30000 }), shot06);
        res.screenshots.push(shot06);
      }

      res.metrics.infantryFortifiedBazooka = {
        fortifiedCountMax,
        fortifiedShootingMax,
        fortifiedTracersMax,
        enemyBarracksHpAfterFortify: Number(hpAfterFortify.toFixed(4)),
      };
      console.log(
        `  Fortified Bazooka: fortified=${fortifiedCountMax}, shooting=${fortifiedShootingMax}, tracers=${fortifiedTracersMax}, bldgHp=${hpAfterFortify.toFixed(3)}`
      );

      if (fortifiedCountMax === 0) {
        addFinding(res, 'P0', '@rust-sim', 'INFANTRY_DID_NOT_FORTIFY', 'Pressing F did not fortify selected Infantry');
      }
      if (hpAfterFortify >= 0.999) {
        addFinding(
          res,
          'P0',
          '@rust-sim',
          'FORTIFIED_BAZOOKA_NO_DAMAGE',
          `Fortified Infantry did not damage enemy Barracks (hpAfterFortify=${hpAfterFortify})`
        );
      }
    }

    // =========================================================================
    // 3. LIVE 8v8v8v8 MULTIPLAYER (seed=346977) AGAINST REAL rts-server
    // =========================================================================
    console.log('[3/3] Verifying Live 8v8v8v8 Multiplayer (seed=346977) against rts-server...');
    const srvPort = await findFreePort(9150);
    rtsServer = await startRtsServer({
      port: srvPort,
      teams: 4,
      seed: 346977,
      maxPlayers: 32,
      tickHz: 80,
    });

    await session.page.evaluate(() => window.__RTS__.openLobby('multiplayer'));
    await session.waitFrames(3);

    await session.page.fill('#mp-url', `ws://127.0.0.1:${srvPort}`);
    await session.page.fill('#mp-name', 'Playtester8v8');
    await session.page.selectOption('#mp-team', '0');
    await session.page.fill('#mp-seed', '346977');
    await session.page.selectOption('#mp-team-count', '4');
    const aiChecked = await session.page.isChecked('#mp-ai');
    if (!aiChecked) await session.page.check('#mp-ai');

    await session.page.click('#mp-connect');
    await session.page.waitForFunction(
      () => {
        const s = window.__RTS__.getStatus();
        const btn = document.getElementById('mp-start');
        return s.netPhase === 'LOBBY' && btn && !btn.disabled;
      },
      null,
      { timeout: 15000, polling: 200 }
    );

    await session.page.click('#mp-start');
    await session.page.waitForFunction(
      () => {
        const s = window.__RTS__.getStatus();
        return s.netPhase === 'IN_MATCH' && s.baselineCount >= 1 && s.deltaCount >= 5;
      },
      null,
      { timeout: 20000, polling: 200 }
    );

    // Wait for ~900 ticks (at 80 Hz ~ 11s) so all 7 AI teammates build Barracks
    console.log('  Waiting for live 8v8v8v8 match to reach >= 900 ticks...');
    await session.page.waitForFunction(
      () => window.__RTS__.getStatus().tick >= 900,
      null,
      { timeout: 35000, polling: 250 }
    );
    await session.waitFrames(4);

    // Zoom out wide enough to cover all 4 corners of the 256x256 map
    await session.page.evaluate(() => {
      window.__RTS__.setOmniscient(true);
      window.__RTS__.setZoom(185, 128, 128);
    });
    await session.waitFrames(5);

    const mpSnapshot = await session.page.evaluate(({ bBarracks, bDerrick, uTank }) => {
      const status = window.__RTS__.getStatus();
      const vis = window.__RTS__.getVisibleEntitiesSample(4096);
      const team0Barracks = vis.buildings.filter((b) => b.team === 0 && b.kind === bBarracks);
      const team0AiBarracksOwners = Array.from(
        new Set(team0Barracks.filter((b) => b.owner !== status.localPlayerId).map((b) => b.owner))
      ).sort((a, b) => a - b);
      const derricks = vis.buildings.filter((b) => b.kind === bDerrick);
      const tanks = vis.units.filter((u) => u.kind === uTank);
      return {
        status,
        totalBuildings: vis.buildings.length,
        totalUnits: vis.units.length,
        team0Barracks,
        team0AiBarracksOwners,
        derricks,
        tanksCount: tanks.length,
        sampleTanks: tanks.slice(0, 60),
      };
    }, {
      bBarracks: BuildingKind.Barracks,
      bDerrick: BuildingKind.OilDerrick,
      uTank: UnitKind.Tank,
    });

    res.metrics.mp8v8v8v8 = {
      tick: mpSnapshot.status.tick,
      netPhase: mpSnapshot.status.netPhase,
      dataSource: mpSnapshot.status.dataSource,
      localPlayerId: mpSnapshot.status.localPlayerId,
      localTeamId: mpSnapshot.status.localTeamId,
      totalBuildings: mpSnapshot.totalBuildings,
      totalUnits: mpSnapshot.totalUnits,
      team0BarracksCount: mpSnapshot.team0Barracks.length,
      team0AiBarracksOwners: mpSnapshot.team0AiBarracksOwners,
      team0AiBarracksOwnerCount: mpSnapshot.team0AiBarracksOwners.length,
      derricksCount: mpSnapshot.derricks.length,
      tanksCount: mpSnapshot.tanksCount,
    };

    console.log(
      `  MP tick=${mpSnapshot.status.tick}, Team0 AI Barracks owners (${mpSnapshot.team0AiBarracksOwners.length}/7): [${mpSnapshot.team0AiBarracksOwners.join(', ')}], Derricks=${mpSnapshot.derricks.length}, Tanks=${mpSnapshot.tanksCount}`
    );

    if (mpSnapshot.team0AiBarracksOwners.length < 7) {
      addFinding(
        res,
        'P0',
        '@rust-ai',
        'MP_ALLIED_AI_BARRACKS_SHORT',
        `Expected all 7 AI teammates on Team 0 to build opening Barracks, found ${mpSnapshot.team0AiBarracksOwners.length}: [${mpSnapshot.team0AiBarracksOwners.join(', ')}]`
      );
    }

    // 3A. Screenshot 03: Team 0 allied Barracks cluster
    if (mpSnapshot.team0Barracks.length > 0) {
      const avgX =
        mpSnapshot.team0Barracks.reduce((s, b) => s + b.x, 0) / mpSnapshot.team0Barracks.length;
      const avgZ =
        mpSnapshot.team0Barracks.reduce((s, b) => s + b.z, 0) / mpSnapshot.team0Barracks.length;
      await session.page.evaluate(({ x, z }) => window.__RTS__.setZoom(34, x, z), {
        x: avgX,
        z: avgZ,
      });
      await session.waitFrames(6);
      const shot03 = path.join(outDir, '03_mp_8v8v8v8_team0_barracks.png');
      saveScreenshot(await session.page.screenshot({ type: 'png', timeout: 30000 }), shot03);
      res.screenshots.push(shot03);
    }

    // 3B. Screenshot 04: 4-team Oil Derrick firmly grounded on hilltop/terrain
    const targetDerrick =
      mpSnapshot.derricks.slice().sort((a, b) => b.y - a.y)[0] ?? null;
    if (!targetDerrick) {
      addFinding(res, 'P0', '@rust-sim', 'MP_NO_OIL_DERRICK', 'No Oil Derricks visible in 8v8v8v8 match');
    } else {
      await session.page.evaluate(({ x, z }) => window.__RTS__.setZoom(12, x, z), targetDerrick);
      await session.waitFrames(6);
      const shot04 = path.join(outDir, '04_mp_8v8v8v8_oil_derrick_grounded.png');
      saveScreenshot(await session.page.screenshot({ type: 'png', timeout: 30000 }), shot04);
      res.screenshots.push(shot04);
      res.metrics.mp8v8v8v8.inspectedDerrick = {
        entityId: targetDerrick.entityId,
        x: targetDerrick.x,
        y: targetDerrick.y,
        z: targetDerrick.z,
        team: targetDerrick.team,
      };
    }

    // 3C. Screenshot 05: Off-road/grass Tanks sitting cleanly on surface
    let targetTank = mpSnapshot.sampleTanks.find((t) => t.y >= 0.4 && t.y <= 2.2) ?? mpSnapshot.sampleTanks[0] ?? null;
    if (!targetTank) {
      // Zoom out across entire map and wait for AI Factories to spawn Tanks (wait for >= 2 Tanks for a clear view)
      await session.page.evaluate(() => window.__RTS__.setZoom(185, 128, 128));
      await session.waitFrames(2);
      await session.page
        .waitForFunction(
          (uTank) => {
            const vis = window.__RTS__.getVisibleEntitiesSample(4096);
            return vis.units.filter((u) => u.kind === uTank).length >= 2;
          },
          UnitKind.Tank,
          { timeout: 45000, polling: 250 }
        )
        .catch(() => {});
      const moreTanks = await session.page.evaluate((uTank) => {
        const vis = window.__RTS__.getVisibleEntitiesSample(4096);
        return vis.units.filter((u) => u.kind === uTank);
      }, UnitKind.Tank);
      targetTank = moreTanks.find((t) => t.y >= 0.4 && t.y <= 2.2) ?? moreTanks[0] ?? null;
    }

    if (!targetTank) {
      const diag = await session.page.evaluate(() => {
        const s = window.__RTS__.getStatus();
        const vis = window.__RTS__.getVisibleEntitiesSample(4096);
        return {
          tick: s.tick,
          units: vis.units.length,
          buildings: vis.buildings.length,
          unitKinds: vis.units.reduce((m, u) => { m[u.kind] = (m[u.kind] || 0) + 1; return m; }, {}),
          bldgKinds: vis.buildings.reduce((m, b) => { m[b.kind] = (m[b.kind] || 0) + 1; return m; }, {}),
        };
      });
      addFinding(
        res,
        'P1',
        '@rust-ai',
        'MP_NO_TANKS_YET',
        `No Tanks spawned in 8v8v8v8 match within timeout: ${JSON.stringify(diag)}`
      );
    } else {
      // Re-center on live Tank and verify it is visibly on-screen right before screenshot!
      let snappedTank = targetTank;
      for (let attempt = 0; attempt < 3; attempt++) {
        const live = await session.page.evaluate(({ eid, uTank }) => {
          const vis = window.__RTS__.getVisibleEntitiesSample(4096);
          const tanks = vis.units.filter((u) => u.kind === uTank);
          const t = tanks.find((u) => u.entityId === eid)
            ?? tanks.find((u) => u.y >= 0.4 && u.y <= 2.2)
            ?? tanks[0]
            ?? null;
          if (t) window.__RTS__.setZoom(14, t.x, t.z);
          return t;
        }, { eid: snappedTank.entityId, uTank: UnitKind.Tank });
        if (live) snappedTank = live;
        await session.waitFrames(1);
        const onScreen = await session.page.evaluate((uTank) => {
          const vis = window.__RTS__.getVisibleEntitiesSample(4096);
          return vis.units.filter((u) => u.kind === uTank && u.sx > 80 && u.sx < 1200 && u.sy > 80 && u.sy < 640).length;
        }, UnitKind.Tank);
        if (onScreen > 0) break;
        // Zoom back out briefly to relocate a Tank if it drove out of frame
        await session.page.evaluate(() => window.__RTS__.setZoom(185, 128, 128));
        await session.waitFrames(1);
      }
      const shot05 = path.join(outDir, '05_mp_8v8v8v8_tanks_grounded.png');
      saveScreenshot(await session.page.screenshot({ type: 'png', timeout: 30000 }), shot05);
      res.screenshots.push(shot05);
      res.metrics.mp8v8v8v8.inspectedTank = {
        entityId: snappedTank.entityId,
        x: snappedTank.x,
        y: snappedTank.y,
        z: snappedTank.z,
        team: snappedTank.team,
        tick: await session.page.evaluate(() => window.__RTS__.getStatus().tick),
      };
      console.log(
        `  Inspected Tank #${snappedTank.entityId} at (${snappedTank.x.toFixed(1)}, y=${snappedTank.y.toFixed(2)}, ${snappedTank.z.toFixed(1)})`
      );
    }

    // 3D. Trigger F9 Multiplayer Bug Report Export and verify metadata!
    await session.page.keyboard.press('F9');
    await session.page.waitForFunction(
      () => window.__RTS__.isBugReportModalOpen() === true,
      null,
      { timeout: 10000, polling: 200 }
    );
    await session.waitFrames(2);

    const dlPromise = session.page.waitForEvent('download', { timeout: 10000 }).catch(() => null);
    await session.page.keyboard.press('Control+Enter');
    const dl = await dlPromise;
    await sleep(300);

    if (!dl) {
      addFinding(res, 'P0', '@web-frontend', 'MP_F9_EXPORT_NO_DOWNLOAD', 'F9 -> Ctrl+Enter in multiplayer did not trigger download');
    } else {
      const mpBugPath = path.join(outDir, 'mp_8v8v8v8_f9_export.oabug.json');
      await dl.saveAs(mpBugPath);
      const mpBug = JSON.parse(fs.readFileSync(mpBugPath, 'utf8'));
      const teamCount = mpBug?.initial_setup?.team_count;
      const playerCount = mpBug?.initial_setup?.player_count;
      const gitCommit = mpBug?.git_commit;

      res.metrics.mpF9BugReport = {
        file: mpBugPath,
        mode: mpBug?.mode,
        tick: mpBug?.tick,
        map_seed: mpBug?.map_seed,
        team_count: teamCount,
        player_count: playerCount,
        git_commit: gitCommit,
      };
      console.log(
        `  MP F9 export: team_count=${teamCount}, player_count=${playerCount}, git_commit=${gitCommit}`
      );

      if (teamCount !== 4) {
        addFinding(res, 'P0', '@web-frontend', 'MP_F9_BAD_TEAM_COUNT', `Expected initial_setup.team_count === 4, got ${teamCount}`);
      }
      if (playerCount !== 32) {
        addFinding(res, 'P0', '@web-frontend', 'MP_F9_BAD_PLAYER_COUNT', `Expected initial_setup.player_count === 32, got ${playerCount}`);
      }
      if (typeof gitCommit !== 'string' || gitCommit.trim().length === 0) {
        addFinding(res, 'P0', '@web-frontend', 'MP_F9_EMPTY_GIT_COMMIT', `Expected non-empty git_commit, got ${JSON.stringify(gitCommit)}`);
      }
    }

    // Disconnect multiplayer cleanly and stop rts-server
    await session.page.evaluate(() => window.__RTS__.disconnectMultiplayer());
    await rtsServer.stop();
    rtsServer = null;

    // Check 0 console / page / WebGL errors across entire session
    checkRuntimeErrors(session, res);
    const webglEnd = await session.getWebGlDiagnostics();
    res.metrics.webglEnd = webglEnd;
    if (!webglEnd.ok) {
      addFinding(res, 'P0', '@web-frontend', 'WEBGL_ERROR_END', `WebGL error at end: ${JSON.stringify(webglEnd)}`);
    }

    const reportPath = path.join(outDir, 'verify_report.json');
    fs.writeFileSync(reportPath, JSON.stringify(res, null, 2));
    console.log('\n=== SUMMARY ===');
    console.log(`Passed: ${res.passed}`);
    console.log(`Findings (${res.findings.length}):`, JSON.stringify(res.findings, null, 2));
    console.log(`Screenshots (${res.screenshots.length}):`);
    for (const s of res.screenshots) console.log(`  - ${s}`);
    console.log(`Report: ${reportPath}`);

    exitCode = res.passed ? 0 : 1;
  } catch (err) {
    console.error('FATAL ERROR:', err);
    exitCode = 1;
  } finally {
    if (session) {
      try {
        await session.close();
      } catch {}
    }
    if (browser) {
      try {
        await browser.close();
      } catch {}
    }
    if (preview) {
      try {
        await preview.stop();
      } catch {}
    }
    if (rtsServer) {
      try {
        await rtsServer.stop();
      } catch {}
    }
    process.exit(exitCode);
  }
}

main();
