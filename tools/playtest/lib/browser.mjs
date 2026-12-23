import { spawn } from 'node:child_process';
import { createRequire } from 'node:module';
import path from 'node:path';
import fs from 'node:fs';
import net from 'node:net';

const require = createRequire(import.meta.url);

export const REPO_ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname), '../../..');
export const WEB_DIR = path.join(REPO_ROOT, 'web');

/** Where a script writes screenshots and reports unless given --out-dir. Ignored by git. */
export function defaultOutDir(name) {
  return path.join(REPO_ROOT, 'target', 'playtest', name);
}

export function loadPlaywright() {
  const candidates = [
    process.env.PLAYWRIGHT_PATH,
    path.join(WEB_DIR, 'node_modules', 'playwright-core'),
    'playwright',
  ].filter(Boolean);

  let lastErr = null;
  for (const cand of candidates) {
    try {
      return require(cand);
    } catch (err) {
      lastErr = err;
    }
  }
  throw new Error(
    `Could not load playwright from [${candidates.join(', ')}]. Run 'npm install' in web/. Last error: ${lastErr?.message}`
  );
}

export function findChromiumExecutable() {
  const candidates = [
    process.env.CHROMIUM_PATH,
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
    '/usr/bin/google-chrome',
  ].filter(Boolean);

  for (const p of candidates) {
    if (fs.existsSync(p)) return p;
  }
  return undefined;
}

/** A free port chosen by the system, so that runs started together get different ones. */
export async function findFreePort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.on('error', reject);
    srv.listen(0, '127.0.0.1', () => {
      const { port } = srv.address();
      srv.close(() => resolve(port));
    });
  });
}

async function waitForHttpReady(url, timeoutMs = 15000) {
  const deadline = Date.now() + timeoutMs;
  let lastErr = null;
  while (Date.now() < deadline) {
    try {
      const res = await fetch(url);
      if (res.ok) {
        return {
          status: res.status,
          coop: res.headers.get('cross-origin-opener-policy'),
          coep: res.headers.get('cross-origin-embedder-policy'),
          corp: res.headers.get('cross-origin-resource-policy'),
        };
      }
    } catch (err) {
      lastErr = err;
    }
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error(`Timed out waiting for ${url}: ${lastErr?.message ?? 'no response'}`);
}

export async function startVitePreview({ port } = {}) {
  const distIndex = path.join(WEB_DIR, 'dist', 'index.html');
  if (!fs.existsSync(distIndex)) {
    throw new Error(`Missing ${distIndex}. Run 'npm run build' in ${WEB_DIR} first.`);
  }

  const resolvedPort = port ?? (await findFreePort());
  const url = `http://127.0.0.1:${resolvedPort}/`;

  const logs = [];
  const proc = spawn(
    // Not through npx: stopping npx would leave the server running.
    path.join(WEB_DIR, 'node_modules', '.bin', 'vite'),
    ['preview', '--host', '127.0.0.1', '--port', String(resolvedPort), '--strictPort'],
    {
      cwd: WEB_DIR,
      stdio: ['ignore', 'pipe', 'pipe'],
      env: { ...process.env, FORCE_COLOR: '0' },
    }
  );

  proc.stdout.on('data', (d) => logs.push(d.toString()));
  proc.stderr.on('data', (d) => logs.push(d.toString()));

  let exited = false;
  proc.on('exit', () => {
    exited = true;
  });

  try {
    const headers = await waitForHttpReady(url, 15000);
    return {
      url,
      port: resolvedPort,
      headers,
      logs,
      async stop() {
        if (!exited && proc.pid) {
          proc.kill('SIGTERM');
          await new Promise((r) => setTimeout(r, 250));
          if (!exited) proc.kill('SIGKILL');
        }
        proc.unref();
      },
    };
  } catch (err) {
    if (!exited) proc.kill('SIGKILL');
    throw new Error(`Failed starting vite preview: ${err.message}\nLogs:\n${logs.join('')}`);
  }
}

export async function launchPlaytestBrowser() {
  const { chromium } = loadPlaywright();
  const executablePath = findChromiumExecutable();

  const browser = await chromium.launch({
    executablePath,
    headless: true,
    args: [
      '--no-sandbox',
      '--disable-setuid-sandbox',
      '--disable-dev-shm-usage',
      '--use-gl=angle',
      '--use-angle=swiftshader',
      '--enable-webgl',
      '--ignore-gpu-blocklist',
      '--enable-features=SharedArrayBuffer',
      // Pages served through route.fulfill() may otherwise not connect to a local server.
      '--disable-features=LocalNetworkAccessChecks',
      // The menu connects to the public game server, which tests must leave alone.
      '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE 127.0.0.1',
    ],
  });

  return browser;
}

/** With `isolated: false` the page has no SharedArrayBuffer, so the simulation can't use a worker. */
export async function createInstrumentedPage(
  browser,
  url,
  viewport = { width: 1280, height: 720 },
  { isolated = true } = {}
) {
  const context = await browser.newContext({
    viewport,
    deviceScaleFactor: 1,
    // Our service worker would add the isolation headers back.
    serviceWorkers: isolated ? 'allow' : 'block',
  });
  if (!isolated) {
    await context.route(url, async (route) => {
      const response = await route.fetch();
      const headers = Object.fromEntries(
        Object.entries(response.headers()).filter(([name]) => !name.startsWith('cross-origin-'))
      );
      await route.fulfill({ response, headers });
    });
  }
  const page = await context.newPage();

  const consoleErrors = [];
  const consoleWarnings = [];
  const pageErrors = [];
  const failedRequests = [];

  page.on('console', (msg) => {
    const type = msg.type();
    const text = msg.text();
    if (type === 'error') {
      consoleErrors.push(text);
    } else if (type === 'warning') {
      consoleWarnings.push(text);
    }
  });
  page.on('pageerror', (err) => {
    pageErrors.push(err.stack || err.message || String(err));
  });
  page.on('requestfailed', (req) => {
    failedRequests.push(`${req.method()} ${req.url()} -> ${req.failure()?.errorText ?? 'failed'}`);
  });
  page.on('response', (res) => {
    if (res.status() >= 400) {
      failedRequests.push(`HTTP ${res.status()} ${res.url()}`);
    }
  });

  await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 25000 });
  await page.waitForFunction(
    () => Boolean(window.__RTS__ && typeof window.__RTS__.getStatus === 'function'),
    null,
    { timeout: 25000 }
  );

  // Wait a couple of animation frames for WASM + WebGL first render
  await page.evaluate(
    () =>
      new Promise((resolve) => {
        requestAnimationFrame(() => requestAnimationFrame(() => resolve(true)));
      })
  );

  async function waitFrames(n = 3) {
    await page.evaluate(
      (count) =>
        new Promise((resolve) => {
          let left = count;
          const step = () => {
            if (--left <= 0) resolve(true);
            else requestAnimationFrame(step);
          };
          requestAnimationFrame(step);
        }),
      n
    );
  }

  async function getWebGlDiagnostics() {
    return page.evaluate(() => {
      const canvas = document.getElementById('viewport');
      if (!canvas || !(canvas instanceof HTMLCanvasElement)) {
        return { ok: false, reason: 'missing #viewport canvas' };
      }
      const gl = canvas.getContext('webgl2') || canvas.getContext('webgl');
      if (!gl) {
        return { ok: false, reason: 'no WebGL context on #viewport' };
      }
      const err = gl.getError();
      return {
        ok: err === 0,
        glError: err,
        width: canvas.width,
        height: canvas.height,
        isWebGL2: gl instanceof WebGL2RenderingContext,
      };
    });
  }

  return {
    context,
    page,
    consoleErrors,
    consoleWarnings,
    pageErrors,
    failedRequests,
    waitFrames,
    getWebGlDiagnostics,
    async close() {
      await context.close();
    },
  };
}
