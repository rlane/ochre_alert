#!/usr/bin/env node
// Launches every authored map in every size from the skirmish menu, the way a player would, and checks
// that the match runs on that layout. The menu offers two and four teams, not three. Then checks the
// random layouts and the map codes, comparing the terrain with what the WASM build makes in Node.
// The window is small because the match behind the menu is drawn in software.
// usage: node tools/playtest/map-menu-verify.mjs [--dev] [outDir] [mapId] [standard|random]   (needs scripts/build-wasm.sh --both and `npm run build`)
import fs from 'node:fs';
import path from 'node:path';
import { launchPlaytestBrowser, startVitePreview } from './lib/browser.mjs';

const hashes = JSON.parse(
  fs.readFileSync(new URL('../../crates/rts-sim/maps/cell-hashes.json', import.meta.url), 'utf8')
);
const wasmDir = new URL('../../web/public/wasm-single/', import.meta.url);
const wasm = await import(new URL('rts_wasm.js', wasmDir));
const { memory } = wasm.initSync({ module: fs.readFileSync(new URL('rts_wasm_bg.wasm', wasmDir)) });
const hashOf = (mapId, teams, size, seed) => {
  const bridge = wasm.SimBridge.new_multiplayer_map(seed, size, size, teams, mapId);
  let h = 0xcbf29ce484222325n;
  for (const b of new Uint8Array(memory.buffer, bridge.terrain_types_ptr(), size * size)) {
    h = BigInt.asUintN(64, (h ^ BigInt(b)) * 0x100000001b3n);
  }
  bridge.free();
  return h.toString(16).padStart(16, '0');
};
const DEV_ONLY_MAPS = new Set([
  'timberline',
  'high_rim_basin',
  'industrial_canals',
  'red_rock_mesa',
  'great_lake',
  'pacific_atoll',
]);
const rawArgs = process.argv.slice(2);
const devFlag = rawArgs.includes('--dev');
const [outDir, onlyMap, onlyPart] = rawArgs.filter((a) => a !== '--dev');
const useDevEnv = devFlag || Boolean(onlyMap && DEV_ONLY_MAPS.has(onlyMap));
if (outDir) fs.mkdirSync(outDir, { recursive: true });
const server = await startVitePreview();
const browser = await launchPlaytestBrowser();
const problems = [];
try {
  const context = await browser.newContext({ viewport: { width: 800, height: 500 }, deviceScaleFactor: 1 });
  if (useDevEnv) {
    await context.route(server.url, async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replace(
        '</head>',
        '<meta name="ochre-env" content="dev" /></head>'
      );
      await route.fulfill({ response, body });
    });
  }
  const page = await context.newPage();
  const consoleErrors = [];
  const pageErrors = [];
  page.on('console', (m) => m.type() === 'error' && consoleErrors.push(m.text()));
  page.on('pageerror', (e) => pageErrors.push(e.stack || e.message || String(e)));
  await page.goto(server.url, { waitUntil: 'domcontentloaded', timeout: 25000 });
  await page.waitForFunction(() => Boolean(window.__RTS__ && typeof window.__RTS__.getStatus === 'function'), null, { timeout: 25000 });
  const waitFrames = (n = 3) =>
    page.evaluate(
      (count) =>
        new Promise((resolve) => {
          let left = count;
          const step = () => (--left <= 0 ? resolve(true) : requestAnimationFrame(step));
          requestAnimationFrame(step);
        }),
      n
    );
  const session = { page, waitFrames, pageErrors, consoleErrors };
  const openMenu = async () => {
    await page.evaluate(() => window.__RTS__.openLobby('skirmish'));
    await page.click('button[data-tab="skirmish"]');
  };
  const check = (what, got, want) => {
    const ok = JSON.stringify(got) === JSON.stringify(want);
    console.log(ok ? 'ok      ' : 'MISMATCH', what, JSON.stringify(got));
    if (!ok) problems.push(`${what}: got ${JSON.stringify(got)}, wanted ${JSON.stringify(want)}`);
  };
  const shot = async (name) => outDir && page.screenshot({ path: path.join(outDir, `${name}.png`) });
  const panel = () =>
    page.evaluate(() => {
      const q = (id) => document.querySelector(id);
      return {
        layout: q('#sk-layout').offsetParent ? q('#sk-layout').value : null,
        seedShown: Boolean(q('#sk-seed').offsetParent),
        code: q('#sk-map-code').value,
        picture: Boolean(q('#sk-map-panel canvas').offsetParent),
        error: q('#sk-map-panel [role=alert]').textContent,
      };
    });
  const pictureOf = (code) =>
    page.waitForFunction((c) => document.querySelector('#sk-map-panel canvas').dataset.code === c, code, { timeout: 15000 });
  const pasteCode = async (code) => {
    await page.fill('#sk-map-code', code);
    await page.press('#sk-map-code', 'Enter');
  };
  // Launching waits for the map, so the menu may close a little later
  const launch = async () => {
    const before = await page.evaluate(() => window.__RTS__.getTerrainHash());
    await page.click('#sk-launch');
    await page.waitForFunction((h) => window.__RTS__.getTerrainHash() !== h, before, { timeout: 15000 }).catch(() => {});
    return page.evaluate(() => window.__RTS__.getTerrainHash());
  };

  await openMenu();
  check('first map', { ...(await panel()), code: '' }, { layout: 'random', seedShown: true, code: '', picture: true, error: '' });
  const listed = await page.$$eval('#sk-map option', (os) => os.map((o) => ({ id: o.value, label: o.textContent })));
  const maps = listed.filter((m) => !onlyMap || m.id === onlyMap);
  if (!maps.length) problems.push('no maps in the menu');
  for (const { id, label } of maps) {
    for (const [size, tiles] of onlyPart === 'random' ? [] : [['small', 192], ['medium', 256], ['large', 320], ['huge', 384]]) {
      for (const [teams, preset] of [[2, '1v1'], [4, '1v1v1v1']]) {
        await openMenu();
        await page.selectOption('#sk-map', id);
        await page.selectOption('#sk-preset', preset);
        await page.selectOption('#sk-map-size', size);
        await page.selectOption('#sk-layout', 'standard');
        const key = `${id}/${teams}/${tiles}`;
        if (outDir) await pictureOf(`${id.replaceAll('_', '-')}-${teams}-${tiles}-standard`);
        await shot(`menu-${key.replaceAll('/', '-')}`);
        check(`${label} ${key}`, await launch(), hashes[key]);
      }
    }

    if (onlyPart === 'standard') continue;
    // Random is what a player gets by picking the map; its code brings the same map back
    const mapCode = id.replaceAll('_', '-');
    await openMenu();
    await page.selectOption('#sk-preset', '1v1');
    await page.selectOption('#sk-map', id);
    await page.selectOption('#sk-layout', 'random');
    const { code, ...random } = await panel();
    check(`${label} random`, random, { layout: 'random', seedShown: true, picture: true, error: '' });
    const seed = Number(/-v\d+-(\d+)$/.exec(code)[1]);
    const size = await page.evaluate(() => ({ small: 192, medium: 256, large: 320, huge: 384 })[document.querySelector('#sk-map-size').value]);
    await pictureOf(code);
    await shot(`random-${mapCode}`);
    check(`${label} seed ${seed}`, await launch(), hashOf(id, 2, size, seed));
    await openMenu();
    check(`${label} next seed differs`, (await panel()).code !== code, true);
    await pasteCode(`${mapCode}-4-256-v4-81732`);
    await pictureOf(`${mapCode}-4-256-v4-81732`);
    check(
      `${label} code sets the menu`,
      await page.evaluate(() => ['#sk-map', '#sk-preset', '#sk-map-size', '#sk-seed'].map((q) => document.querySelector(q).value)),
      [id, '1v1v1v1', 'medium', '81732']
    );
    await shot(`code-${mapCode}`);
    check(`${label} code 81732`, await launch(), hashOf(id, 4, 256, 81732));
    await openMenu();
    await page.click('#sk-last-map');
    check(`${label} last map`, (await panel()).code, `${mapCode}-4-256-v4-81732`);
  }

  await openMenu();
  const before = (await panel()).code;
  for (const [code, message] of [
    ['hello', /not a map code/],
    ['farmland-4-320-v9-81732', /another version/],
    ['farmland-3-320-v4-81732', /two or four teams/],
    ['atlantis-2-256-v4-5', /does not have/],
    ['farmland-2-200-v4-5', /does not have/],
    ...(!useDevEnv ? [['timberline-2-256-v4-5', /does not have/]] : []),
  ]) {
    await pasteCode(code);
    check(`code ${code} is refused`, message.test((await panel()).error), true);
  }
  await shot('code-refused');
  await pasteCode(before);
  problems.push(...session.pageErrors, ...session.consoleErrors);
} finally {
  await browser.close();
  await server.stop();
}
for (const p of problems) console.error('PROBLEM', p);
process.exit(problems.length ? 1 : 0);
