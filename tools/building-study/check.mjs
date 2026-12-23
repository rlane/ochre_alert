// Lists flickering surfaces, open solids, holes in shadows, and floating parts of the buildings.
// usage: node tools/building-study/check.mjs [--bias=<tiles>] [--all] [id part ...]
import { createRequire } from 'node:module';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const web = path.join(root, 'web');
const esbuild = createRequire(path.join(web, 'package.json'))('esbuild');
const out = path.join(web, `node_modules/.cache/building-check-${process.pid}.mjs`);
fs.mkdirSync(path.dirname(out), { recursive: true });
await esbuild.build({
  stdin: {
    contents: `export * from './checks'; export { DESIGNS, drawDesign } from './index'; export { SNOW_BIOME, TEMPERATE_BIOME, DESERT_BIOME } from '../biomes';`,
    resolveDir: path.join(web, 'src/renderer/civilian'),
    loader: 'ts',
  },
  outfile: out, bundle: true, format: 'esm', platform: 'node', external: ['three'],
});
const { DESIGNS, findDefects, SNOW_BIOME, TEMPERATE_BIOME, DESERT_BIOME } = await import(pathToFileURL(out));
fs.rmSync(out);
const args = process.argv.slice(2);
const bias = Number(args.find((a) => a.startsWith('--bias='))?.slice(7) ?? 0);
const only = args.filter((a) => !a.startsWith('--'));
const palettes = { alpine: SNOW_BIOME, farmland: TEMPERATE_BIOME, desert: DESERT_BIOME };
const totals = {};
for (const [biome, designs] of Object.entries(DESIGNS)) {
  for (const design of designs) {
    if (only.length && !only.some((part) => design.id.includes(part))) continue;
    const defects = findDefects(design, palettes[biome], bias).sort((a, b) => b.amount - a.amount);
    if (!defects.length) continue;
    const kinds = {};
    for (const d of defects) { (kinds[d.kind] ??= []).push(d); totals[d.kind] ??= [0, 0]; totals[d.kind][0]++; }
    console.log(design.id);
    for (const [kind, list] of Object.entries(kinds)) {
      totals[kind][1]++;
      console.log(`  ${kind}: ${list.length}, sum ${list.reduce((s, d) => s + d.amount, 0).toFixed(3)}`);
      for (const d of args.includes('--all') ? list : list.slice(0, 3)) console.log(`    ${d.amount.toFixed(3)} parts ${d.parts} at ${d.at.map((v) => v.toFixed(2))} ${d.detail}`);
    }
  }
}
console.log('\nkind: defects in designs');
for (const [kind, [n, designs]] of Object.entries(totals)) console.log(`${kind}: ${n} in ${designs}`);
