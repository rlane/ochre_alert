#!/usr/bin/env node
// Releases a new version of the game while people play the old one, with a website and router like
// the real ones: nobody is locked out, and a player who reloads the page gets back into the match.
// usage: OA_GIT_COMMIT=aaaaaaaaaaaa ./scripts/build-wasm.sh --single
//        node tools/playtest/version-update-verify.mjs [outDir]
import { execFile, execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { promisify } from 'node:util';
import { REPO_ROOT, WEB_DIR, createInstrumentedPage, defaultOutDir, launchPlaytestBrowser } from './lib/browser.mjs';

const OLD = 'a'.repeat(12);
const NEW = 'b'.repeat(12);
const BASE = '/ochre_alert/';
const outDir = path.resolve(process.argv[2] ?? defaultOutDir('version-update'));
const run = promisify(execFile);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(outDir, { recursive: true });
const sockets = fs.mkdtempSync(path.join(os.tmpdir(), 'oa-')); // Socket paths must be short.

/** Compiling WASM twice would take minutes, so the new version is the old one with another name. */
function renameToNew(file) {
  const bytes = fs.readFileSync(file);
  let count = 0;
  for (let at = bytes.indexOf(OLD); at !== -1; at = bytes.indexOf(OLD, at + 1)) {
    bytes.write(NEW, at);
    count++;
  }
  if (count === 0) throw new Error(`${file} was not built with OA_GIT_COMMIT=${OLD}`);
  fs.writeFileSync(file, bytes);
}

async function buildWeb(commit) {
  const dist = path.join(outDir, 'builds', commit);
  await run(path.join(WEB_DIR, 'node_modules/.bin/vite'), ['build', '--outDir', dist, '--emptyOutDir', '--logLevel', 'error'], {
    cwd: WEB_DIR,
    env: { ...process.env, OA_GIT_COMMIT: commit, VITE_BASE_PATH: `${BASE}v/${commit}/` },
  });
  if (commit === NEW) renameToNew(path.join(dist, 'wasm/rts_wasm_bg.wasm'));
}

const serverBinary = (commit) => path.join(outDir, `rts-server-${commit}`);
async function buildServers() {
  for (const commit of [OLD, NEW]) {
    await run('cargo', ['build', '-p', 'rts-server'], { cwd: REPO_ROOT, env: { ...process.env, OA_GIT_COMMIT: commit } });
    fs.copyFileSync(path.join(REPO_ROOT, 'target/debug/rts-server'), serverBinary(commit));
  }
}

let site;
function publish(commit) {
  const next = path.join(outDir, `site-${commit}`);
  execFileSync('node', [path.join(REPO_ROOT, 'scripts/assemble-site.mjs'), path.join(outDir, 'builds'), commit, BASE, next]);
  site = next;
}

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.wasm': 'application/wasm' };
const webServer = http.createServer((req, res) => {
  const name = decodeURIComponent(req.url.split('?')[0]);
  const file = path.join(site, name.slice(BASE.length), name.endsWith('/') ? 'index.html' : '');
  if (!name.startsWith(BASE) || !file.startsWith(site) || !fs.existsSync(file)) {
    res.writeHead(404).end();
    return;
  }
  // GitHub Pages lets browsers cache everything for 10 minutes.
  res.writeHead(200, { 'Content-Type': TYPES[path.extname(file)] ?? 'text/plain', 'Cache-Control': 'max-age=600' });
  if (req.method === 'HEAD') res.end();
  else fs.createReadStream(file).pipe(res);
});

/** The same rules as deploy/host/nginx.conf. */
let current;
const router = http.createServer((_req, res) => res.writeHead(404).end());
router.on('upgrade', (req, client, head) => {
  const commit = req.url === '/' ? current : /^\/v\/([0-9a-f]{12})$/.exec(req.url)?.[1];
  const server = net.connect(path.join(sockets, `${commit}.sock`));
  server.on('connect', () => {
    const headers = req.rawHeaders.reduce((all, h, i) => all + h + (i % 2 ? '\r\n' : ': '), '');
    server.write(`GET ${req.url} HTTP/1.1\r\n${headers}\r\n`);
    server.write(head);
    client.pipe(server).pipe(client);
  });
  server.on('error', () => client.destroy());
  client.on('error', () => server.destroy());
});

const servers = [];
function startServer(commit) {
  const args = ['serve', '--no-tls', '--listen-unix', path.join(sockets, `${commit}.sock`)];
  servers.push(spawn(serverBinary(commit), args, { stdio: ['ignore', 'ignore', 'inherit'] }));
}

const listen = (server) => new Promise((r) => server.listen(0, '127.0.0.1', () => r(server.address().port)));
// Every wait below has a limit, but they could add up.
setTimeout(() => {
  console.error('PROBLEM: took too long');
  for (const server of servers) server.kill('SIGKILL');
  process.exit(1);
}, 240_000).unref();
const problems = [];
const check = (what, ok) => {
  console.log(ok ? 'ok      ' : 'PROBLEM ', what);
  if (!ok) problems.push(what);
};
const shot = (page, name) => page.screenshot({ path: path.join(outDir, `${name}.png`) });
const statusText = (page) => page.textContent('#pane-host .mp-conn-text');
const buildOf = (page) => page.evaluate(() => document.querySelector('script[type=module]').src.match(/\/v\/(\w+)\//)[1]);

const start = Date.now();
await Promise.all([buildWeb(OLD), buildWeb(NEW), buildServers()]);
// The new build is only added when it is released.
const unreleased = path.join(outDir, 'unreleased');
fs.renameSync(path.join(outDir, 'builds', NEW), unreleased);
publish(OLD);
startServer(OLD);
current = OLD;
console.log(`built in ${Math.round((Date.now() - start) / 1000)} s`);
const siteUrl = `http://127.0.0.1:${await listen(webServer)}${BASE}`;
const gameUrl = `ws://127.0.0.1:${await listen(router)}`;
console.log('site:', siteUrl);

async function openLobby(page) {
  await page.evaluate(() => window.__RTS__.openLobby('host'));
  await page.fill('#host-server-input', gameUrl);
  await page.press('#host-server-input', 'Enter');
  await page.waitForFunction(() => !document.querySelector('#host-create-btn').disabled, null, { timeout: 10000 });
}
const inMatch = (page) => page.waitForFunction(() => window.__RTS__.getStatus().dataSource === 'MULTIPLAYER', null, { timeout: 20000 });
const ready = (page) => page.waitForFunction(() => window.__RTS__?.getStatus, null, { timeout: 25000 });

const pages = [];
// One browser each: drawing in software, two players in one browser starve each other.
const open = async () => {
  const session = await createInstrumentedPage(await launchPlaytestBrowser(), siteUrl, { width: 640, height: 480 });
  pages.push(session.page);
  return session.page;
};
try {
  const player = await open();
  await openLobby(player);
  await player.click('#host-create-btn');
  await player.waitForSelector('#host-start-btn', { state: 'visible' });
  await player.click('#host-start-btn');
  await inMatch(player);
  const idler = await open();
  await openLobby(idler);
  check('before the update, everybody has the old version', (await buildOf(player)) === OLD && (await buildOf(idler)) === OLD);

  // The website may be updated before the new server is the default one.
  fs.renameSync(unreleased, path.join(outDir, 'builds', NEW));
  startServer(NEW);
  await sleep(500);
  publish(NEW);
  const early = await open();
  await openLobby(early);
  check('a new page connects while the old server is the default', (await buildOf(early)) === NEW);
  check('it does not offer an update to itself', !(await early.isVisible('#lobby-update-banner')));

  current = NEW;
  await early.reload();
  await ready(early);
  await openLobby(early);
  check('a new page connects to the new default server', true);
  await early.context().browser().close();

  await idler.reload(); // From the cache or not, the page must get a server.
  await ready(idler);
  await openLobby(idler);
  check('a reloaded lobby connects', (await statusText(idler)) === 'Connected');

  // An old page that stayed open, or came from the browser's cache.
  await idler.goto(`${siteUrl}v/${OLD}/`);
  await ready(idler);
  await openLobby(idler);
  check('an old page still connects', (await buildOf(idler)) === OLD);
  await idler.waitForSelector('#lobby-update-banner', { state: 'visible', timeout: 5000 });
  await shot(idler, 'update-offered');
  await Promise.all([idler.waitForURL(siteUrl), idler.click('#lobby-update-btn')]);
  await ready(idler);
  check('the update button loads the new version', (await buildOf(idler)) === NEW);

  await idler.context().browser().close();

  check('the match went on meanwhile', (await player.evaluate(() => window.__RTS__.getStatus().dataSource)) === 'MULTIPLAYER');
  await player.reload();
  await ready(player);
  if ((await buildOf(player)) === NEW) {
    await player.waitForSelector('#lobby-rejoin-banner', { state: 'visible', timeout: 5000 });
    await shot(player, 'rejoin-offered');
    await Promise.all([player.waitForURL(`${siteUrl}v/${OLD}/`), player.click('#lobby-rejoin-btn')]);
    await ready(player);
  } else {
    check('reloading during the match gets the new page', false);
  }
  await player.waitForSelector('#lobby-rejoin-banner', { state: 'visible', timeout: 15000 });
  await player.click('#lobby-rejoin-btn');
  await inMatch(player);
  check('a player who reloaded is back in the match of the old version', (await buildOf(player)) === OLD);
  await shot(player, 'rejoined');
} catch (err) {
  problems.push(String(err));
  for (const page of pages) {
    console.error('page says:', page.url(), (await page.innerText('.lobby-modal-card').catch(() => '?')).replaceAll('\n', ' ').slice(0, 500));
  }
} finally {
  await Promise.all(pages.map((page) => page.context().browser().close()));
  for (const server of servers) server.kill('SIGINT');
  webServer.close();
  router.close();
  fs.rmSync(sockets, { recursive: true, force: true });
}
console.log(problems.length ? `PROBLEMS:\n${problems.join('\n')}` : 'no problems');
process.exit(problems.length ? 1 : 0);
