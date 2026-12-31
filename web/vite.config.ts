import { execSync } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import type { IncomingMessage, ServerResponse } from 'node:http';
import path from 'node:path';
import zlib from 'node:zlib';
import { defineConfig, type Plugin } from 'vite';

const COOP_COEP_HEADERS = {
  'Cross-Origin-Opener-Policy': 'same-origin',
  'Cross-Origin-Embedder-Policy': 'require-corp',
  'Cross-Origin-Resource-Policy': 'same-origin',
} as const;

const BUG_REPORT_MAX_BYTES = 16 * 1024 * 1024;
const BUG_REPORT_PATH = '/api/bug-reports';
const REPO_ROOT = path.resolve(__dirname, '..');

const HAS_WASM_PKG =
  process.env.OA_ASSUME_WASM === '1' ||
  fs.existsSync(path.resolve(__dirname, 'public/wasm/rts_wasm.js')) ||
  fs.existsSync(path.resolve(__dirname, 'public/wasm-single/rts_wasm.js'));
const HAS_WASM_SINGLE_PKG = fs.existsSync(
  path.resolve(__dirname, 'public/wasm-single/rts_wasm.js')
);

function resolveGitCommit(): string {
  const fromEnv = process.env.OA_GIT_COMMIT?.trim();
  if (fromEnv) return fromEnv;
  try {
    return execSync('git describe --always --dirty --abbrev=12 --exclude=*', {
      cwd: path.resolve(__dirname, '..'),
      stdio: ['ignore', 'pipe', 'ignore'],
    })
      .toString('utf8')
      .trim();
  } catch {
    return '';
  }
}

const GIT_COMMIT = resolveGitCommit();
const BUILD_TIME = process.env.OA_BUILD_TIME?.trim() || new Date().toISOString();

function crossOriginIsolationPlugin(): Plugin {
  return {
    name: 'cross-origin-isolation',
    configureServer(server) {
      server.middlewares.use((_req, res, next) => {
        res.setHeader('Cross-Origin-Opener-Policy', COOP_COEP_HEADERS['Cross-Origin-Opener-Policy']);
        res.setHeader('Cross-Origin-Embedder-Policy', COOP_COEP_HEADERS['Cross-Origin-Embedder-Policy']);
        res.setHeader('Cross-Origin-Resource-Policy', COOP_COEP_HEADERS['Cross-Origin-Resource-Policy']);
        next();
      });
    },
    configurePreviewServer(server) {
      server.middlewares.use((_req, res, next) => {
        res.setHeader('Cross-Origin-Opener-Policy', COOP_COEP_HEADERS['Cross-Origin-Opener-Policy']);
        res.setHeader('Cross-Origin-Embedder-Policy', COOP_COEP_HEADERS['Cross-Origin-Embedder-Policy']);
        res.setHeader('Cross-Origin-Resource-Policy', COOP_COEP_HEADERS['Cross-Origin-Resource-Policy']);
        next();
      });
    },
  };
}

function sendBugReportJson(res: ServerResponse, status: number, body: Record<string, unknown>): void {
  res.statusCode = status;
  res.setHeader('Content-Type', 'application/json');
  res.end(JSON.stringify(body));
}

function setBugReportCorsHeaders(res: ServerResponse): void {
  res.setHeader('Access-Control-Allow-Origin', '*');
  res.setHeader('Access-Control-Allow-Methods', 'POST, OPTIONS');
  res.setHeader(
    'Access-Control-Allow-Headers',
    'Content-Type, Content-Encoding, X-OA-Match-Id, X-OA-Reconnect-Token'
  );
  res.setHeader('Cross-Origin-Resource-Policy', 'cross-origin');
}

function readRequestBody(req: IncomingMessage, maxBytes: number): Promise<Buffer> {
  return new Promise((resolve, reject) => {
    const chunks: Buffer[] = [];
    let total = 0;
    let done = false;
    req.on('data', (chunk: Buffer) => {
      if (done) return;
      total += chunk.length;
      if (total > maxBytes) {
        done = true;
        reject(Object.assign(new Error('Payload too large'), { code: 'PAYLOAD_TOO_LARGE' }));
        req.destroy();
        return;
      }
      chunks.push(chunk);
    });
    req.on('end', () => {
      if (done) return;
      done = true;
      resolve(Buffer.concat(chunks, total));
    });
    req.on('error', (err) => {
      if (done) return;
      done = true;
      reject(err);
    });
  });
}

function formatUtcFileTimestamp(date: Date): { iso: string; fileTs: string } {
  const iso = date.toISOString().replace(/\.\d{3}Z$/, 'Z');
  const fileTs = iso.replace(/:/g, '-');
  return { iso, fileTs };
}

function bugReportDevMiddleware(req: IncomingMessage, res: ServerResponse, next: () => void): void {
  const rawUrl = req.url ?? '';
  const urlPath = rawUrl.split('?', 1)[0];
  if (urlPath !== BUG_REPORT_PATH) {
    next();
    return;
  }

  setBugReportCorsHeaders(res);

  if (req.method === 'OPTIONS') {
    res.statusCode = 204;
    res.end();
    return;
  }

  if (req.method !== 'POST') {
    sendBugReportJson(res, 405, { code: 'method_not_allowed', error: 'Method not allowed' });
    return;
  }

  void (async () => {
    let wireBody: Buffer;
    try {
      wireBody = await readRequestBody(req, BUG_REPORT_MAX_BYTES);
    } catch (err) {
      if (err && typeof err === 'object' && 'code' in err && err.code === 'PAYLOAD_TOO_LARGE') {
        sendBugReportJson(res, 413, {
          code: 'payload_too_large',
          error: `Bug report exceeds ${BUG_REPORT_MAX_BYTES} byte limit.`,
        });
        return;
      }
      sendBugReportJson(res, 400, {
        code: 'read_error',
        error: err instanceof Error ? err.message : 'Failed to read request body.',
      });
      return;
    }

    const proxyBase = process.env.OA_BUG_REPORT_PROXY?.trim();
    if (proxyBase) {
      try {
        const target = `${proxyBase.replace(/\/+$/, '')}${BUG_REPORT_PATH}`;
        const forwardHeaders: Record<string, string> = {};
        for (const h of ['content-type', 'content-encoding', 'x-oa-match-id', 'x-oa-reconnect-token']) {
          const val = req.headers[h];
          if (typeof val === 'string') forwardHeaders[h] = val;
        }
        const upstream = await fetch(target, {
          method: 'POST',
          headers: forwardHeaders,
          body: new Uint8Array(wireBody),
        });
        const text = await upstream.text();
        res.statusCode = upstream.status;
        res.setHeader('Content-Type', upstream.headers.get('content-type') || 'application/json');
        res.end(text);
      } catch (err) {
        sendBugReportJson(res, 502, {
          code: 'proxy_error',
          error: `Failed to proxy bug report to ${proxyBase}: ${err instanceof Error ? err.message : String(err)}`,
        });
      }
      return;
    }

    const encoding = String(req.headers['content-encoding'] ?? '').trim().toLowerCase();
    let jsonBuf: Buffer;
    if (encoding === 'gzip') {
      try {
        jsonBuf = zlib.gunzipSync(wireBody, { maxOutputLength: BUG_REPORT_MAX_BYTES });
      } catch (err) {
        const isTooLarge =
          err &&
          typeof err === 'object' &&
          'code' in err &&
          err.code === 'ERR_BUFFER_TOO_LARGE';
        sendBugReportJson(res, isTooLarge ? 413 : 400, {
          code: isTooLarge ? 'payload_too_large' : 'invalid_gzip',
          error: isTooLarge
            ? `Decompressed bug report exceeds ${BUG_REPORT_MAX_BYTES} byte limit.`
            : 'Invalid gzip payload.',
        });
        return;
      }
    } else if (encoding === '' || encoding === 'identity') {
      jsonBuf = wireBody;
    } else {
      sendBugReportJson(res, 400, {
        code: 'unsupported_encoding',
        error: `Unsupported Content-Encoding '${encoding}'.`,
      });
      return;
    }

    const jsonText = jsonBuf.toString('utf8');
    let parsed: Record<string, unknown>;
    try {
      const raw: unknown = JSON.parse(jsonText);
      if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
        throw new Error('Expected a JSON object.');
      }
      parsed = raw as Record<string, unknown>;
    } catch {
      sendBugReportJson(res, 400, {
        code: 'invalid_bundle',
        error: 'Bug report payload is not valid JSON.',
      });
      return;
    }

    if (parsed.format !== 'ochre-alert-bug-report') {
      sendBugReportJson(res, 400, {
        code: 'invalid_bundle',
        error: `Unexpected bug report format ${JSON.stringify(parsed.format)}.`,
      });
      return;
    }
    if (parsed.version !== 1) {
      sendBugReportJson(res, 400, {
        code: 'invalid_bundle',
        error: `Unsupported bug report version ${JSON.stringify(parsed.version)}.`,
      });
      return;
    }

    const tick = typeof parsed.tick === 'number' && Number.isFinite(parsed.tick) ? Math.floor(parsed.tick) : 0;
    const desc = typeof parsed.description === 'string' ? parsed.description.trim().replace(/\s+/g, ' ') : '';
    const shortDesc = desc.length > 80 ? `${desc.slice(0, 79)}…` : desc;

    const targetDir = process.env.OA_BUG_REPORT_DIR?.trim()
      ? path.resolve(process.env.OA_BUG_REPORT_DIR.trim())
      : path.resolve(REPO_ROOT, 'bug-reports');
    const { iso, fileTs } = formatUtcFileTimestamp(new Date());
    const id = crypto.randomBytes(4).toString('hex');
    const filename = `${fileTs}-tick-${tick}-${id}.oabug.json`;
    const finalPath = path.join(targetDir, filename);
    const tmpPath = path.join(targetDir, `.tmp-${id}`);

    try {
      fs.mkdirSync(targetDir, { recursive: true });
      fs.writeFileSync(tmpPath, jsonBuf);
      fs.renameSync(tmpPath, finalPath);
    } catch (err) {
      try {
        if (fs.existsSync(tmpPath)) fs.unlinkSync(tmpPath);
      } catch {
        // ignore cleanup error
      }
      sendBugReportJson(res, 500, {
        code: 'storage_error',
        error: `Failed to save bug report: ${err instanceof Error ? err.message : String(err)}`,
      });
      return;
    }

    const sizeMb = (jsonBuf.length / (1024 * 1024)).toFixed(2);
    const relPath = path.relative(REPO_ROOT, finalPath);
    const displayPath = relPath && !relPath.startsWith('..') ? relPath : finalPath;
    console.info(
      `[bug-report] Saved ${displayPath} (${sizeMb} MB)${shortDesc ? ` — "${shortDesc}"` : ''}`
    );

    sendBugReportJson(res, 201, {
      id,
      filename,
      size_bytes: jsonBuf.length,
      received_at: iso,
      enriched_server_state: false,
    });
  })();
}

function bugReportDevPlugin(): Plugin {
  return {
    name: 'bug-report-dev-endpoint',
    configureServer(server) {
      server.middlewares.use(bugReportDevMiddleware);
    },
    configurePreviewServer(server) {
      server.middlewares.use(bugReportDevMiddleware);
    },
  };
}

export default defineConfig({
  base: process.env.VITE_BASE_PATH ?? '/',
  plugins: [crossOriginIsolationPlugin(), bugReportDevPlugin()],
  define: {
    __HAS_WASM_PKG__: JSON.stringify(HAS_WASM_PKG),
    __HAS_WASM_SINGLE_PKG__: JSON.stringify(HAS_WASM_SINGLE_PKG),
    __GIT_COMMIT__: JSON.stringify(GIT_COMMIT),
    __BUILD_TIME__: JSON.stringify(BUILD_TIME),
  },
  server: {
    headers: COOP_COEP_HEADERS,
    port: 5173,
    strictPort: false,
  },
  preview: {
    headers: COOP_COEP_HEADERS,
    port: 4173,
    strictPort: false,
  },
  worker: {
    format: 'es',
  },
  build: {
    target: 'es2022',
    sourcemap: true,
    rollupOptions: {
      output: {
        manualChunks: {
          three: ['three'],
        },
      },
    },
  },
});
