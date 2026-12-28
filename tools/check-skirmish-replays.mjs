// Checks that the server believes the skirmishes that the WASM build plays: it plays some with
// random orders of every kind, and has rts-server simulate them again. If this fails, the two do
// not calculate exactly alike, and the server would refuse the replays of all players.
// usage: node tools/check-skirmish-replays.mjs [path of rts-server] [--long]
//        (after scripts/build-wasm.sh --single and cargo build -p rts-server)
//
// The threaded build only runs in browsers: tools/playtest has the slice skirmish_replay for it.
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, statSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads';

const root = fileURLToPath(new URL('..', import.meta.url));
const COMMAND_STRIDE = 8;

/** `[seed, players, teams, map size, map, difficulty, minutes]` */
const MATCHES = [
  [101, 2, 2, 192, 'alpine_village', 1, 8],
  [102, 2, 2, 192, 'urban_desert', 0, 8],
  [103, 2, 2, 256, 'farmland', 3, 8],
  [104, 4, 2, 256, 'alpine_village', 2, 6],
  [105, 4, 4, 256, 'farmland', 1, 6],
  [106, 8, 2, 256, 'urban_desert', 1, 5],
];
const LONG_MATCHES = [
  [201, 8, 2, 256, 'alpine_village', 3, 40],
  [202, 8, 2, 384, 'farmland', 3, 40],
];

async function play([seed, players, teams, size, map, difficulty, minutes]) {
  const pkg = `${root}web/public/wasm-single`;
  const wasm = await import(`${pkg}/rts_wasm.js`);
  const { memory } = wasm.initSync({ module: readFileSync(`${pkg}/rts_wasm_bg.wasm`) });
  const bots = '["neon_high","opus_med","carbon_med","helium_high","sonnet_high"]';
  const sim = wasm.SimBridge.new_skirmish_with_bots_configured(
    seed, players, teams, size, size, bots, difficulty, map, undefined
  );
  let state = seed;
  const random = () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return state / 2 ** 32;
  };
  const int = (n) => Math.floor(random() * n);
  const push = (type, flags, target, param0, args) => {
    const header = new Uint32Array(memory.buffer, sim.command_ring_header_ptr(), 4);
    const [write, , capacity] = header;
    const at = sim.command_ring_data_ptr() + (write & (capacity - 1)) * COMMAND_STRIDE * 4;
    new Uint32Array(memory.buffer, at, 4).set([type, flags << 16, target, param0]);
    new Float32Array(memory.buffer, at + 16, 4).set(args);
    header[0] = write + 1;
  };
  // Every command of players: see `CommandType` in crates/rts-sim/src/abi.rs.
  const orders = [1, 1, 1, 1, 3, 4, 7, 8, 8, 8, 9, 9, 9, 10, 14, 14, 15, 16, 17, 18, 19, 20, 21, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32];
  const step = 10;
  for (let tick = 0; tick < minutes * 1200; tick += step) {
    const point = () => random() * size;
    if (int(3) === 0) push(5, int(3) === 0 ? 2 : 0, 0, 0, [0, 0, size, size]);
    if (int(20) === 0) sim.select_entity_ids(Uint32Array.from({ length: 30 }, () => int(400)));
    if (int(20) === 0) sim.select_building_ids(Uint32Array.of(int(300), int(300)));
    for (let i = int(4); i > 0; i--) {
      const type = orders[int(orders.length)];
      const flags = (int(4) === 0 ? 1 : 0) | (type === 1 && int(3) === 0 ? 8 : 0);
      const spread = type === 1 && flags & 8 ? [random() * 6, 1 + random() * 4] : [24, 0];
      push(type, flags, int(3) === 0 ? 0 : int(400), int(6), [point(), point(), ...spread]);
    }
    sim.step_ticks(step);
  }
  return sim.export_recording();
}

function check(server, recording, dir, name) {
  return new Promise((resolve) => {
    const out = path.join(dir, `${name}.oareplay`);
    const start = performance.now();
    const env = { ...process.env, RAYON_NUM_THREADS: '1' };
    const args = ['replay', 'check-skirmish', '--out', out];
    const child = spawn(server, args, { env, stdio: ['pipe', 'pipe', 'inherit'] });
    let text = '';
    child.stdout.on('data', (data) => (text += data));
    child.stdin.on('error', () => {}); // It ended early, and says why.
    child.stdin.end(recording);
    child.on('close', (code, signal) => {
      const secs = ((performance.now() - start) / 1000).toFixed(1);
      const ok = code === 0;
      const detail = ok
        ? `${recording.length >> 10} KB sent, ${statSync(out).size >> 10} KB replay, checked in ${secs} s`
        : `${signal ?? `status ${code}`} after ${secs} s: ${text.trim()}`;
      resolve({ ok, detail });
    });
  });
}

if (isMainThread) {
  const args = process.argv.slice(2);
  const server = args.find((a) => !a.startsWith('--')) ?? `${root}target/debug/rts-server`;
  const dir = mkdtempSync(path.join(os.tmpdir(), 'oa-check-'));
  const waiting = args.includes('--long') ? [...LONG_MATCHES] : [...MATCHES];
  let failed = false;
  const work = async () => {
    for (let match = waiting.shift(); match; match = waiting.shift()) {
      const recording = await new Promise((resolve, reject) => {
        const worker = new Worker(fileURLToPath(import.meta.url), { workerData: match });
        worker.once('message', resolve).once('error', reject);
      });
      const { ok, detail } = await check(server, recording, dir, match[0]);
      console.log(ok ? 'ok      ' : 'MISMATCH', match.join(' '), detail);
      failed ||= !ok;
    }
  };
  await Promise.all(Array.from({ length: Math.max(1, os.availableParallelism() >> 1) }, work));
  rmSync(dir, { recursive: true });
  process.exit(failed ? 1 : 0);
} else {
  parentPort.postMessage(await play(workerData));
}
