import { spawn } from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import { REPO_ROOT, findFreePort } from './browser.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** The most recently built rts-server, so a stale build of another profile is never used. */
function findServerBinary() {
  const built = ['debug', 'release', 'arena']
    .map((profile) => path.join(REPO_ROOT, 'target', profile, 'rts-server'))
    .filter((p) => fs.existsSync(p))
    .sort((a, b) => fs.statSync(b).mtimeMs - fs.statSync(a).mtimeMs);
  if (built.length === 0) throw new Error("No rts-server binary. Run 'cargo build -p rts-server'.");
  return built[0];
}

function canConnect(port) {
  return new Promise((resolve) => {
    const s = net.createConnection({ host: '127.0.0.1', port }, () => {
      s.destroy();
      resolve(true);
    });
    s.on('error', () => resolve(false));
  });
}

/** Starts rts-server on a free local port without TLS. */
export async function startRtsServer(extraArgs = []) {
  const port = await findFreePort();
  const logs = [];
  // The web build and this binary may come from different commits.
  const args = ['serve', '--bind', '127.0.0.1', '--port', String(port), '--no-tls', '--allow-any-version', ...extraArgs];
  const proc = spawn(findServerBinary(), args, {
    cwd: REPO_ROOT,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  proc.stdout.on('data', (d) => logs.push(d.toString()));
  proc.stderr.on('data', (d) => logs.push(d.toString()));
  let exited = false;
  proc.on('exit', () => {
    exited = true;
  });

  const stop = async () => {
    if (exited) return;
    proc.kill('SIGTERM');
    await sleep(300);
    if (!exited) proc.kill('SIGKILL');
  };

  const deadline = Date.now() + 15000;
  while (!(await canConnect(port))) {
    if (exited || Date.now() > deadline) {
      await stop();
      throw new Error(`rts-server did not start:\n${logs.join('')}`);
    }
    await sleep(100);
  }
  return { port, logs, stop };
}
