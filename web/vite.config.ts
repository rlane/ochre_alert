import fs from 'node:fs';
import path from 'node:path';
import { defineConfig, type Plugin } from 'vite';

const COOP_COEP_HEADERS = {
  'Cross-Origin-Opener-Policy': 'same-origin',
  'Cross-Origin-Embedder-Policy': 'require-corp',
  'Cross-Origin-Resource-Policy': 'same-origin',
} as const;

const HAS_WASM_PKG = fs.existsSync(path.resolve(__dirname, 'public/wasm/rts_wasm.js'));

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
  plugins: [crossOriginIsolationPlugin()],
  define: {
    __HAS_WASM_PKG__: JSON.stringify(HAS_WASM_PKG),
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
