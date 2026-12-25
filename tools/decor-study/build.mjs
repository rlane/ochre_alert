// Renders pictures of the map decorations in `web/src/renderer/decor`, and their review page.
// usage: node tools/decor-study/build.mjs <outDir> [name part ...]   Page: <outDir>/page. Sheets: <outDir>/*.webp
import { createRequire } from 'node:module';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { launchPlaytestBrowser } from '../playtest/lib/browser.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const web = path.resolve(here, '../../web');
const esbuild = createRequire(path.join(web, 'package.json'))('esbuild');
const [outDir, ...only] = process.argv.slice(2);
if (!outDir) throw new Error('usage: build.mjs <outDir> [name part ...]');
const page = path.resolve(outDir, 'page');
fs.mkdirSync(page, { recursive: true });

await esbuild.build({
  entryPoints: [path.join(here, 'study.ts')],
  outfile: path.join(page, 'study.js'),
  bundle: true,
  format: 'esm',
  external: ['three'],
});
fs.copyFileSync(path.join(web, 'node_modules/three/build/three.module.min.js'), path.join(page, 'three.js'));
for (const file of ['index.html', 'sheet.html']) if (fs.existsSync(path.join(here, file))) fs.copyFileSync(path.join(here, file), path.join(page, file));

const TYPES = { '.html': 'text/html', '.js': 'text/javascript' };
const server = http.createServer((req, res) => {
  const file = path.join(page, path.basename(new URL(req.url, 'http://x').pathname));
  if (!fs.existsSync(file) || !fs.statSync(file).isFile()) return void res.writeHead(404).end();
  res.writeHead(200, { 'content-type': TYPES[path.extname(file)] ?? 'application/octet-stream' }).end(fs.readFileSync(file));
});
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const browser = await launchPlaytestBrowser();
let failed = false;
try {
  const context = await browser.newContext({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
  const open = async () => {
    const tab = await context.newPage();
    tab.on('pageerror', (e) => { failed = true; console.error(e.message); });
    await tab.goto(`http://127.0.0.1:${server.address().port}/sheet.html`);
    await tab.waitForFunction(() => window.sheets, null, { timeout: 60_000 });
    return tab;
  };
  const first = await open();
  const names = (await first.evaluate(() => window.sheets)).filter((n) => !only.length || only.some((part) => n.includes(part)));
  // Two tabs at once, because the pictures are drawn without a GPU.
  const work = async (tab) => {
    for (let name = names.shift(); name; name = names.shift()) {
      const data = await tab.evaluate((n) => window.drawSheet(n), name);
      const file = path.resolve(outDir, `${name}.webp`);
      fs.writeFileSync(file, Buffer.from(data.split(',')[1], 'base64'));
      console.log(file, `${Math.round(fs.statSync(file).size / 1024)} KB`);
    }
  };
  await Promise.all([work(first), ...Array.from({ length: names.length > 1 ? 1 : 0 }, async () => work(await open()))]);
} finally {
  await browser.close();
  server.close();
}
if (failed) process.exitCode = 1;
