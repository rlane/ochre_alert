/*!
 * Self-hosted Cross-Origin Isolation Service Worker for Ochre Alert.
 *
 * Dual-role script:
 * 1. Service Worker context (`typeof window === 'undefined'`):
 *    Intercepts same-origin fetches and injects COOP/COEP/CORP headers so
 *    static hosts like GitHub Pages can enable `SharedArrayBuffer` and
 *    multi-threaded WASM (`WASM_RAYON`). Cross-origin, opaque, and status-0
 *    responses pass through untouched.
 * 2. Browser window context (`typeof window !== 'undefined'`):
 *    When `!window.crossOriginIsolated`, registers this script as a Service
 *    Worker and performs at most ONE `sessionStorage`-guarded reload
 *    (`coiReloadedBy`) so the page re-enters isolated. On hosts with native
 *    COOP/COEP headers (e.g., local Vite dev/preview), this is a complete
 *    no-op with zero registration and zero reload. If Service Workers are
 *    blocked, disabled, or bypassed (Shift+Reload), it never loops and lets
 *    the app boot single-threaded `wasm-single/` directly.
 */
(() => {
  'use strict';

  // ---------------------------------------------------------------------------
  // 1. Service Worker execution context
  // ---------------------------------------------------------------------------
  if (typeof window === 'undefined') {
    self.addEventListener('install', () => {
      self.skipWaiting();
    });

    self.addEventListener('activate', (event) => {
      event.waitUntil(self.clients.claim());
    });

    self.addEventListener('fetch', (event) => {
      const request = event.request;

      // Guard Chromium DevTools quirk where `only-if-cached` + non-same-origin throws.
      if (request.cache === 'only-if-cached' && request.mode !== 'same-origin') {
        return;
      }

      // Only add COOP/COEP/CORP headers to same-origin HTTP(S) responses.
      let url;
      try {
        url = new URL(request.url);
      } catch {
        return;
      }
      if (url.origin !== self.location.origin) {
        return;
      }

      event.respondWith(
        fetch(request)
          .then((response) => {
            if (
              response.status === 0 ||
              response.type === 'opaque' ||
              response.type === 'opaqueredirect'
            ) {
              return response;
            }

            const headers = new Headers(response.headers);
            headers.set('Cross-Origin-Embedder-Policy', 'require-corp');
            headers.set('Cross-Origin-Opener-Policy', 'same-origin');
            headers.set('Cross-Origin-Resource-Policy', 'same-origin');

            return new Response(response.body, {
              status: response.status,
              statusText: response.statusText,
              headers,
            });
          })
          .catch((err) => {
            console.error('[coi-serviceworker] fetch failed:', err);
            throw err;
          })
      );
    });

    return;
  }

  // ---------------------------------------------------------------------------
  // 2. Window registration context
  // ---------------------------------------------------------------------------

  // Already cross-origin isolated (native server headers or active SW): no-op!
  if (window.crossOriginIsolated) {
    return;
  }

  // Require secure context + Service Worker API.
  if (!window.isSecureContext || !('serviceWorker' in navigator)) {
    return;
  }

  const RELOAD_FLAG = 'coiReloadedBy';

  // Reload-once guard: if we already reloaded once in this session (e.g., SW
  // blocked, Shift+Reload bypass, or headers stripped), never reload again.
  let alreadyReloaded = null;
  try {
    alreadyReloaded = window.sessionStorage.getItem(RELOAD_FLAG);
  } catch {
    // Storage unavailable (e.g., strict privacy mode): cannot guard reloads safely.
    return;
  }
  if (alreadyReloaded) {
    return;
  }

  const setReloadFlag = () => {
    try {
      window.sessionStorage.setItem(RELOAD_FLAG, 'coi');
      return window.sessionStorage.getItem(RELOAD_FLAG) === 'coi';
    } catch {
      return false;
    }
  };

  // Resolve SW URL relative to this script (works identically at `/` and `/ochre_alert/`).
  const scriptUrl =
    (document.currentScript && document.currentScript.src) ||
    new URL('./coi-serviceworker.js', window.location.href).href;

  // Expose a promise resolved to `true` iff a reload is actively triggered, or
  // `false` if registration fails / stalls so SimBridge skips wasting a 2 MB
  // WASM download on the doomed pre-reload document.
  window.__COI_RELOAD_PROMISE__ = new Promise((resolve) => {
    let settled = false;
    let timerId = null;

    const finish = (willReload) => {
      if (settled) return;
      settled = true;
      if (timerId !== null) {
        window.clearTimeout(timerId);
        timerId = null;
      }
      resolve(willReload);
    };

    const reloadOnce = () => {
      if (settled) return;
      if (!setReloadFlag()) {
        finish(false);
        return;
      }
      finish(true);
      window.location.reload();
    };

    // Safety valve so fallback boot is never blocked if SW activation stalls.
    timerId = window.setTimeout(() => finish(false), 2500);

    navigator.serviceWorker.addEventListener(
      'controllerchange',
      () => {
        reloadOnce();
      },
      { once: true }
    );

    try {
      navigator.serviceWorker
        .register(scriptUrl)
        .then((registration) => {
          if (settled) return;

          // Active SW exists but does not control this document yet: reload once.
          if (registration.active && !navigator.serviceWorker.controller) {
            reloadOnce();
            return;
          }

          const pending = registration.installing || registration.waiting;
          if (pending) {
            pending.addEventListener('statechange', () => {
              if (pending.state === 'activated') {
                reloadOnce();
              } else if (pending.state === 'redundant') {
                finish(false);
              }
            });
            return;
          }

          // Already controlled yet still not isolated: fall through cleanly.
          finish(false);
        })
        .catch(() => {
          finish(false);
        });
    } catch {
      finish(false);
    }
  });
})();
