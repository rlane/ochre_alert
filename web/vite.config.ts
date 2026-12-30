import { execSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { defineConfig, type Plugin } from 'vite';

const COOP_COEP_HEADERS = {
  'Cross-Origin-Opener-Policy': 'same-origin',
  'Cross-Origin-Embedder-Policy': 'require-corp',
  'Cross-Origin-Resource-Policy': 'same-origin',
} as const;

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

export default defineConfig({
  base: process.env.VITE_BASE_PATH ?? '/',
  plugins: [crossOriginIsolationPlugin()],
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
