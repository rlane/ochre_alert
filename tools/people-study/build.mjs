// Builds the review page of the infantry and engineer models, and with --sheets also pictures of their walks.
// usage: node tools/people-study/build.mjs <outDir> [--sheets] [id ...]   Page: <outDir>/page. Sheets: <outDir>/*.png
import { createRequire } from 'node:module';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { launchPlaytestBrowser } from '../playtest/lib/browser.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const web = path.resolve(here, '../../web');
const esbuild = createRequire(path.join(web, 'package.json'))('esbuild');
const args = process.argv.slice(2);
const [outDir, ...only] = args.filter((a) => !a.startsWith('--'));
if (!outDir) throw new Error('usage: build.mjs <outDir> [--sheets] [id ...]');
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
fs.copyFileSync(path.join(here, 'index.html'), path.join(page, 'index.html'));
if (!args.includes('--sheets')) process.exit();

const TYPES = { '.html': 'text/html', '.js': 'text/javascript' };
const server = http.createServer((req, res) => {
  const name = path.basename(new URL(req.url, 'http://x').pathname);
  if (name === 'blank.html') return void res.writeHead(200, { 'content-type': 'text/html' }).end('<!DOCTYPE html><script type="importmap">{"imports":{"three":"./three.js"}}</script>');
  const file = path.join(page, name);
  if (!fs.existsSync(file) || !fs.statSync(file).isFile()) return void res.writeHead(404).end();
  res.writeHead(200, { 'content-type': TYPES[path.extname(file)] ?? 'application/octet-stream' }).end(fs.readFileSync(file));
});
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const browser = await launchPlaytestBrowser();
try {
  const tab = await browser.newPage();
  for (const event of ['pageerror', 'console']) tab.on(event, (e) => console.error(e.message ?? e.text()));
  await tab.goto(`http://127.0.0.1:${server.address().port}/blank.html`);
  // Each row: standing from two sides, then six moments of the walk from the side.
  const sheets = await tab.evaluate(async (only) => {
    const { ENGINEERS, INFANTRY, SPEED, Study } = await import('./study.js');
    const study = new Study();
    const S = 230;
    const card = Object.assign(document.createElement('canvas'), { width: S, height: S });
    const sheet = (kind, designs) => {
      const out = Object.assign(document.createElement('canvas'), { width: S * 8, height: S * designs.length });
      const g = out.getContext('2d');
      designs.forEach((d, row) => {
        for (let i = 0; i < 8; i++) {
          const walk = i < 2 ? 0 : 1;
          const seconds = walk * (((i - 2) / 6) * (d.gait?.cycle ?? 1)) / SPEED[kind];
          const turn = [0, Math.PI, Math.PI / 4][Math.min(i, 2)];
          study.card(card, kind, d.id, { seconds, walk, ground: 'grass', team: 0 }, 1.5, turn);
          g.drawImage(card, i * S, row * S);
        }
        g.fillStyle = '#fff';
        g.font = '700 20px sans-serif';
        g.fillText(d.name ?? d.id, 8, row * S + 22);
      });
      return out.toDataURL('image/png');
    };
    const pick = (list) => list.filter((d) => !only.length || only.includes(d.id));
    const groups = { 'infantry-1': ['infantry', [{ id: 'today' }, ...pick(INFANTRY).slice(0, 4)]], 'infantry-2': ['infantry', pick(INFANTRY).slice(4)], engineers: ['engineer', [{ id: 'today' }, ...pick(ENGINEERS)]] };
    return Object.entries(groups).filter(([, [, d]]) => d.length).map(([name, group]) => [name, sheet(...group)]);
  }, only);
  for (const [name, data] of sheets) {
    const file = path.resolve(outDir, `${name}.png`);
    fs.writeFileSync(file, Buffer.from(data.split(',')[1], 'base64'));
    console.log(file);
  }
} finally {
  await browser.close();
  server.close();
}
