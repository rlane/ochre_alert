#!/usr/bin/env node
// Plays a random map with two browsers and a real server: the host sets the lobby up, both players see
// the same picture and code, and both build the server's terrain, also after leaving and coming back.
// usage: node tools/playtest/map-lobby-verify.mjs [outDir]
//        (needs scripts/build-wasm.sh --both, `npm run build`, and `cargo build -p rts-server`)
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { REPO_ROOT, createInstrumentedPage, findFreePort, launchPlaytestBrowser, startVitePreview } from './lib/browser.mjs';

const [outDir] = process.argv.slice(2);
if (outDir) fs.mkdirSync(outDir, { recursive: true });
const port = await findFreePort(9310);
const gameServer = spawn(path.join(REPO_ROOT, 'target/debug/rts-server'), ['serve', '--no-tls', '--allow-any-version', '--port', String(port)], { stdio: ['ignore', 'ignore', 'inherit'] });
const web = await startVitePreview();
// One browser each: drawing in software, two players in one browser starve each other
const browsers = await Promise.all([launchPlaytestBrowser(), launchPlaytestBrowser()]);
const problems = [];
const check = (what, ok, detail = '') => {
  console.log(ok ? 'ok      ' : 'PROBLEM ', what, detail);
  if (!ok) problems.push(what);
};
try {
  const sessions = await Promise.all(
    browsers.map((b) => createInstrumentedPage(b, web.url, { width: 640, height: 480 }))
  );
  for (const [i, session] of sessions.entries()) {
    const tab = ['host', 'join'][i];
    await session.page.evaluate((t) => window.__RTS__.openLobby(t), tab);
    await session.page.fill(`#${tab}-server-input`, `ws://127.0.0.1:${port}`);
    await session.page.press(`#${tab}-server-input`, 'Enter');
  }
  const [host, join] = sessions.map((s) => s.page);
  const shot = async (page, name) => outDir && page.screenshot({ path: path.join(outDir, `${name}.png`) });
  const code = (page, id) => page.inputValue(`#${id}-map-code`);
  const picture = (page, id, want) =>
    page.waitForFunction(
      ([i, c]) => document.querySelector(`#${i}-map-panel canvas`).dataset.code === c && document.querySelector(`#${i === 'host' ? 'host-lobby' : 'join-lobby'}-map-code`).value === c,
      [id, want],
      { timeout: 15000 }
    );
  const hash = (page) => page.evaluate(() => window.__RTS__.getTerrainHash());
  const inMatch = (page) => page.waitForFunction(() => window.__RTS__.getStatus().dataSource === 'MULTIPLAYER', null, { timeout: 20000 });

  await host.waitForFunction(() => !document.querySelector('#host-create-btn').disabled, null, { timeout: 10000 });
  await host.click('#host-create-btn');
  await host.waitForSelector('#host-lobby-seed', { state: 'visible' });
  await join.locator('.mp-join-row-btn').first().click({ timeout: 10000 });
  await join.waitForSelector('#join-lobby-view', { state: 'visible' });
  check('both show the picture', (await host.isVisible('#host-map-panel canvas')) && (await join.isVisible('#join-map-panel canvas')));

  await host.selectOption('#host-lobby-map-type', 'Farmland');
  check('random is the default', (await host.inputValue('#host-lobby-layout')) === 'random');
  await host.selectOption('#host-lobby-layout', 'standard');
  await picture(join, 'join', 'farmland-2-256-standard');
  check('the server keeps the standard layout', (await code(host, 'host-lobby')) === 'farmland-2-256-standard');
  await host.fill('#host-lobby-map-code', 'urban-desert-3-192-v1-81732');
  await host.press('#host-lobby-map-code', 'Enter');
  for (const [page, id] of [[host, 'host'], [join, 'join']]) {
    await picture(page, id, 'urban-desert-3-192-v1-81732');
    await shot(page, `${id}-lobby`);
  }
  check('a code reaches the other player', true);
  check('the other player cannot change it', !(await join.isVisible('#join-lobby-layout')) && !(await join.isVisible('#join-lobby-seed')));

  await host.click('#host-start-btn');
  await Promise.all([inMatch(host), inMatch(join)]);
  const [a, b] = [await hash(host), await hash(join)];
  check('both players have the same terrain', a === b, a);
  await shot(join, 'match');

  await join.reload({ waitUntil: 'domcontentloaded' });
  await join.locator('#lobby-rejoin-btn').click({ timeout: 20000 });
  await inMatch(join);
  check('a returning player has it too', (await hash(join)) === a);
  for (const s of sessions) problems.push(...s.pageErrors, ...s.consoleErrors);
} catch (err) {
  problems.push(String(err));
  for (const b of browsers) {
    for (const c of b.contexts()) for (const p of c.pages()) console.error('page says:', (await p.innerText('.lobby-modal-card').catch(() => '?')).replaceAll('\n', ' ').slice(0, 400));
  }
} finally {
  await Promise.all(browsers.map((b) => b.close()));
  await web.stop();
  gameServer.kill();
}
for (const p of problems) console.error('PROBLEM', p);
process.exit(problems.length ? 1 : 0);
