// Checks that the WASM build makes the same maps as the native server: the tiles of every standard
// layout, and the encoded layouts that the generator makes for one seed.
// usage: node tools/check-map-parity.mjs   (after scripts/build-wasm.sh --both or --single)
//
// Expected hashes live in crates/rts-sim/maps/*.json, which rts-sim tests pin natively.
import { readFileSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const pinned = (file) => Object.entries(JSON.parse(readFileSync(`${root}crates/rts-sim/maps/${file}`, 'utf8')));
const pkg = ['wasm-single', 'wasm']
  .map((d) => `${root}web/public/${d}`)
  .find((d) => existsSync(`${d}/rts_wasm_bg.wasm`));
if (!pkg) throw new Error('no WASM build found; run scripts/build-wasm.sh --single first');

const wasm = await import(`${pkg}/rts_wasm.js`);
const { memory } = wasm.initSync({ module: readFileSync(`${pkg}/rts_wasm_bg.wasm`) });

const fnv1a = (bytes) => {
  let h = 0xcbf29ce484222325n;
  for (const b of bytes) h = BigInt.asUintN(64, (h ^ BigInt(b)) * 0x100000001b3n);
  return h.toString(16).padStart(16, '0');
};

const GENERATED_SEED = 81732;
let failed = false;
const shareCodes = readFileSync(`${root}web/src/bridge/mapLayouts.ts`, 'utf8');
const codeVersion = Number(/MAP_GENERATOR_VERSION = (\d+)/.exec(shareCodes)?.[1]);
if (codeVersion !== wasm.map_generator_version()) {
  console.log(`MISMATCH mapLayouts.ts has generator version ${codeVersion}, not ${wasm.map_generator_version()}`);
  failed = true;
}
const report = (key, got, want, note = '') => {
  console.log(`${got === want ? 'ok      ' : 'MISMATCH'} ${key} ${got}${note}`);
  failed ||= got !== want;
};
for (const [key, want] of pinned('cell-hashes.json')) {
  const [mapId, teams, size] = key.split('/');
  const bridge = wasm.SimBridge.new_multiplayer_map(0, Number(size), Number(size), Number(teams), mapId);
  report(key, fnv1a(new Uint8Array(memory.buffer, bridge.terrain_types_ptr(), size * size)), want);
  bridge.free();
}
for (const [key, want] of pinned('generated-hashes.json')) {
  const [mapId, teams, size] = key.split('/');
  const start = performance.now();
  const layout = wasm.generate_map_layout(mapId, GENERATED_SEED, Number(teams), Number(size));
  const ms = Math.round(performance.now() - start);
  report(`${key} seed ${GENERATED_SEED}`, fnv1a(layout), want, ` ${ms} ms`);
}
process.exit(failed ? 1 : 0);
