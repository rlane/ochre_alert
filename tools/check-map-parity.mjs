// Checks that the WASM build lays out every authored map exactly like the native server does.
// usage: node tools/check-map-parity.mjs   (after scripts/build-wasm.sh --both or --single)
//
// Expected hashes live in crates/rts-sim/maps/cell-hashes.json, which a rts-sim test pins natively.
import { readFileSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const expected = JSON.parse(readFileSync(`${root}crates/rts-sim/maps/cell-hashes.json`, 'utf8'));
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

let failed = false;
for (const [key, want] of Object.entries(expected)) {
  const [mapId, teams, size] = key.split('/');
  const bridge = wasm.SimBridge.new_multiplayer_map(1, Number(size), Number(size), Number(teams), mapId);
  const got = fnv1a(new Uint8Array(memory.buffer, bridge.terrain_types_ptr(), size * size));
  bridge.free();
  console.log(`${got === want ? 'ok      ' : 'MISMATCH'} ${key} ${got}`);
  failed ||= got !== want;
}
process.exit(failed ? 1 : 0);
