#!/usr/bin/env node
// Puts several builds of the web client together into one website:
//
//   <out>/v/<commit>/   each build, complete
//   <out>/index.html    the newest build again; it loads everything else from its /v/<commit>/
//   <out>/version.json  { "commit": "<newest>" }
//
// usage: node scripts/assemble-site.mjs <builds> <newest commit> <base path> <out>
//        <builds>/<commit>/ holds what `vite build` made with VITE_BASE_PATH=<base path>v/<commit>/
import fs from 'node:fs';
import path from 'node:path';

const [builds, newest, base, out] = process.argv.slice(2);
if (!out || !base.startsWith('/') || !base.endsWith('/')) {
  console.error('usage: assemble-site.mjs <builds> <newest commit> <base path, as in /game/> <out>');
  process.exit(2);
}
const SERVICE_WORKER = 'coi-serviceworker.js';

fs.rmSync(out, { recursive: true, force: true });
const commits = fs.readdirSync(builds).filter((name) => /^[0-9a-f]{12}$/.test(name));
if (!commits.includes(newest)) throw new Error(`no build of ${newest} in ${builds}`);

for (const commit of commits) {
  const target = path.join(out, 'v', commit);
  fs.cpSync(path.join(builds, commit), target, { recursive: true });
  // All builds share the service worker at the top. One further down could not serve the top page.
  const page = path.join(target, 'index.html');
  const own = `"${base}v/${commit}/${SERVICE_WORKER}"`;
  const parts = fs.readFileSync(page, 'utf8').split(own);
  if (parts.length !== 2) throw new Error(`${page} does not load ${own} exactly once`);
  fs.writeFileSync(page, parts.join(`"${base}${SERVICE_WORKER}"`));
}
for (const file of ['index.html', SERVICE_WORKER]) {
  fs.copyFileSync(path.join(out, 'v', newest, file), path.join(out, file));
}
fs.writeFileSync(path.join(out, 'version.json'), `${JSON.stringify({ commit: newest })}\n`);
console.log(`${commits.length} build(s), newest ${newest}`);
