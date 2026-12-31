#!/usr/bin/env bash
# Runs a standalone local Ochre Alert dev environment:
# - Incrementally builds only missing/stale (or requested) components (WASM threads, web, server).
# - Serves web assets + WebSockets from the same `rts-server` port with native COOP/COEP headers.
# - Optionally exposes it via foreground Tailscale Funnel (auto-cleaned up on Ctrl-C).
#
# Usage: ./scripts/dev-server.sh [options]
set -euo pipefail

export PATH="${HOME}/.cargo/bin:${PATH}"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WEB_DIR="${ROOT_DIR}/web"
DIST_DIR="${WEB_DIR}/dist"
WASM_DIR="${WEB_DIR}/public/wasm"

MODE_EXPLICIT=0
DO_AUTO=1
DO_WEB=0
DO_SERVER=0
DO_WASM=0
DO_NO_BUILD=0
DO_WATCH=0
DO_FUNNEL=1
DO_TYPECHECK=1
FUNNEL_PORT=443
PORT=8091
PROFILE="arena"
MAX_MATCHES=8
REPLAY_DIR=""

usage() {
  cat <<'EOF'
Usage: ./scripts/dev-server.sh [options]

Build selection (default: --auto; --web/--server/--wasm are combinable):
  --auto              Rebuild only missing or stale components (default)
  --web               Rebuild web client (web/dist/)
  --server            Rebuild native rts-server binary
  --wasm              Rebuild multi-threaded WASM (web/public/wasm/, skips wasm-single/)
  --all               Rebuild WASM, web client, and server
  --no-build          Skip all builds and run existing artifacts

Runtime options:
  --watch             Run `vite build --watch --emptyOutDir=false` while serving
  --funnel            Expose via foreground Tailscale Funnel (default)
  --no-funnel         Run on localhost only (do not start Tailscale Funnel)
  --funnel-port PORT  Tailscale Funnel HTTPS port: 443 (default), 8443, or 10000
  --port PORT         Local loopback port (default: 8091)
  --profile PROFILE   Cargo profile for rts-server: arena (default), debug, or release
  --max-matches N     Maximum concurrent lobbies + matches (default: 8)
  --replay-dir DIR    Save match replays in DIR (disabled by default in dev)
  --no-typecheck      Skip `tsc --noEmit` when building web (faster inner loop)
  -h, --help          Show this help
EOF
}

require_value() {
  if [[ $# -lt 2 ]]; then
    echo "Error: $1 requires a value" >&2
    exit 2
  fi
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --auto)
      MODE_EXPLICIT=1
      DO_AUTO=1
      DO_NO_BUILD=0
      DO_WEB=0
      DO_SERVER=0
      DO_WASM=0
      shift
      ;;
    --web)
      MODE_EXPLICIT=1
      DO_AUTO=0
      DO_NO_BUILD=0
      DO_WEB=1
      shift
      ;;
    --server)
      MODE_EXPLICIT=1
      DO_AUTO=0
      DO_NO_BUILD=0
      DO_SERVER=1
      shift
      ;;
    --wasm)
      MODE_EXPLICIT=1
      DO_AUTO=0
      DO_NO_BUILD=0
      DO_WASM=1
      shift
      ;;
    --all)
      MODE_EXPLICIT=1
      DO_AUTO=0
      DO_NO_BUILD=0
      DO_WEB=1
      DO_SERVER=1
      DO_WASM=1
      shift
      ;;
    --no-build)
      MODE_EXPLICIT=1
      DO_AUTO=0
      DO_NO_BUILD=1
      DO_WEB=0
      DO_SERVER=0
      DO_WASM=0
      shift
      ;;
    --watch)
      DO_WATCH=1
      shift
      ;;
    --funnel)
      DO_FUNNEL=1
      shift
      ;;
    --no-funnel)
      DO_FUNNEL=0
      shift
      ;;
    --funnel-port)
      require_value "$@"
      FUNNEL_PORT="$2"
      shift 2
      ;;
    --funnel-port=*)
      FUNNEL_PORT="${1#*=}"
      shift
      ;;
    --port)
      require_value "$@"
      PORT="$2"
      shift 2
      ;;
    --port=*)
      PORT="${1#*=}"
      shift
      ;;
    --profile)
      require_value "$@"
      PROFILE="$2"
      shift 2
      ;;
    --profile=*)
      PROFILE="${1#*=}"
      shift
      ;;
    --max-matches)
      require_value "$@"
      MAX_MATCHES="$2"
      shift 2
      ;;
    --max-matches=*)
      MAX_MATCHES="${1#*=}"
      shift
      ;;
    --replay-dir)
      require_value "$@"
      REPLAY_DIR="$2"
      shift 2
      ;;
    --replay-dir=*)
      REPLAY_DIR="${1#*=}"
      shift
      ;;
    --no-typecheck)
      DO_TYPECHECK=0
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

case "${FUNNEL_PORT}" in
  443|8443|10000) ;;
  *)
    echo "Error: --funnel-port must be 443, 8443, or 10000 (Tailscale Funnel limit); got '${FUNNEL_PORT}'" >&2
    exit 2
    ;;
esac

case "${PROFILE}" in
  arena|debug|release) ;;
  *)
    echo "Error: --profile must be arena, debug, or release; got '${PROFILE}'" >&2
    exit 2
    ;;
esac

if ! [[ "${PORT}" =~ ^[0-9]+$ ]] || (( PORT < 1 || PORT > 65535 )); then
  echo "Error: invalid --port '${PORT}'" >&2
  exit 2
fi

if ! [[ "${MAX_MATCHES}" =~ ^[0-9]+$ ]] || (( MAX_MATCHES < 1 )); then
  echo "Error: invalid --max-matches '${MAX_MATCHES}'" >&2
  exit 2
fi

if [[ "${MODE_EXPLICIT}" -eq 0 ]]; then
  DO_AUTO=1
fi

SERVER_BIN="${ROOT_DIR}/target/${PROFILE}/rts-server"
WASM_ARTIFACT="${WASM_DIR}/rts_wasm_bg.wasm"
WEB_ARTIFACT="${DIST_DIR}/index.html"

has_newer() {
  local artifact="$1"
  shift
  if [[ ! -e "${artifact}" ]]; then
    return 0
  fi
  local existing=()
  local p
  for p in "$@"; do
    if [[ -e "${p}" ]]; then
      existing+=("${p}")
    fi
  done
  if [[ ${#existing[@]} -eq 0 ]]; then
    return 1
  fi
  [[ -n "$(find "${existing[@]}" -type f -newer "${artifact}" -print -quit)" ]]
}

if [[ "${DO_AUTO}" -eq 1 ]]; then
  if has_newer "${WASM_ARTIFACT}" \
    "${ROOT_DIR}/crates/rts-wasm" \
    "${ROOT_DIR}/crates/rts-sim" \
    "${ROOT_DIR}/crates/rts-skirmish" \
    "${ROOT_DIR}/crates/rts-proto" \
    "${ROOT_DIR}/crates/rts-ai" \
    "${ROOT_DIR}/Cargo.toml" \
    "${ROOT_DIR}/Cargo.lock"; then
    DO_WASM=1
  fi

  if [[ "${DO_WASM}" -eq 1 ]] || has_newer "${WEB_ARTIFACT}" \
    "${WEB_DIR}/src" \
    "${WEB_DIR}/index.html" \
    "${WEB_DIR}/vite.config.ts" \
    "${WEB_DIR}/package.json" \
    "${WEB_DIR}/public/coi-serviceworker.js"; then
    DO_WEB=1
  fi

  if has_newer "${SERVER_BIN}" \
    "${ROOT_DIR}/crates/rts-server" \
    "${ROOT_DIR}/crates/rts-sim" \
    "${ROOT_DIR}/crates/rts-ai" \
    "${ROOT_DIR}/crates/rts-proto" \
    "${ROOT_DIR}/crates/rts-skirmish" \
    "${ROOT_DIR}/Cargo.toml" \
    "${ROOT_DIR}/Cargo.lock"; then
    DO_SERVER=1
  fi

  if [[ "${DO_WASM}" -eq 0 && "${DO_WEB}" -eq 0 && "${DO_SERVER}" -eq 0 ]]; then
    echo "[dev-server] All artifacts are up to date."
  fi
fi

if [[ "${DO_NO_BUILD}" -eq 0 ]]; then
  if [[ "${DO_WASM}" -eq 1 ]]; then
    echo "[dev-server] Building multi-threaded WASM..."
    "${ROOT_DIR}/scripts/build-wasm.sh" --threads
    if [[ -d "${WEB_DIR}/public/wasm-single" ]]; then
      echo "[dev-server] Removing stale web/public/wasm-single/ (dev server uses threaded wasm/)..."
      rm -rf "${WEB_DIR}/public/wasm-single"
    fi
    if [[ "${DO_WEB}" -eq 0 && -f "${WEB_ARTIFACT}" ]]; then
      echo "[dev-server] Syncing web/public/wasm/ -> web/dist/wasm/..."
      mkdir -p "${DIST_DIR}"
      if command -v rsync >/dev/null 2>&1; then
        rsync -a --delete "${WASM_DIR}/" "${DIST_DIR}/wasm/"
      else
        rm -rf "${DIST_DIR}/wasm"
        cp -a "${WASM_DIR}" "${DIST_DIR}/wasm"
      fi
      rm -rf "${DIST_DIR}/wasm-single"
    fi
  elif [[ -d "${WEB_DIR}/public/wasm-single" && -f "${WASM_DIR}/rts_wasm_bg.wasm" ]]; then
    if has_newer "${WEB_DIR}/public/wasm-single/rts_wasm_bg.wasm" "${WASM_DIR}/rts_wasm_bg.wasm"; then
      echo "[dev-server] Removing stale web/public/wasm-single/ (older than web/public/wasm/)..."
      rm -rf "${WEB_DIR}/public/wasm-single"
      rm -rf "${DIST_DIR}/wasm-single"
    fi
  fi

  if [[ "${DO_WEB}" -eq 1 ]]; then
    if [[ ! -d "${WEB_DIR}/node_modules" ]]; then
      echo "[dev-server] Installing web dependencies (npm ci)..."
      (cd "${WEB_DIR}" && npm ci)
    fi
    vite_env=()
    vite_args=()
    if [[ ! -f "${WASM_DIR}/rts_wasm.js" && -f "${DIST_DIR}/wasm/rts_wasm.js" ]]; then
      vite_env+=(OA_ASSUME_WASM=1)
      vite_args+=(--emptyOutDir=false)
    fi
    echo "[dev-server] Building web client..."
    if [[ "${DO_TYPECHECK}" -eq 1 ]]; then
      (cd "${WEB_DIR}" && env ${vite_env[@]+"${vite_env[@]}"} npm run typecheck && env ${vite_env[@]+"${vite_env[@]}"} npx vite build ${vite_args[@]+"${vite_args[@]}"})
    else
      (cd "${WEB_DIR}" && env ${vite_env[@]+"${vite_env[@]}"} npx vite build ${vite_args[@]+"${vite_args[@]}"})
    fi
  fi

  if [[ "${DO_SERVER}" -eq 1 ]]; then
    echo "[dev-server] Building rts-server (profile=${PROFILE})..."
    cargo_args=(build -p rts-server)
    if [[ "${PROFILE}" != "debug" ]]; then
      cargo_args+=(--profile "${PROFILE}")
    fi
    (cd "${ROOT_DIR}" && cargo "${cargo_args[@]}")
  fi
fi

if [[ ! -f "${WEB_ARTIFACT}" ]]; then
  echo "Error: missing ${WEB_ARTIFACT}. Run without --no-build (or with --web)." >&2
  exit 1
fi
if [[ ! -x "${SERVER_BIN}" ]]; then
  echo "Error: missing ${SERVER_BIN}. Run without --no-build (or with --server)." >&2
  exit 1
fi
if [[ "${DO_WATCH}" -eq 1 && ! -d "${WEB_DIR}/node_modules" ]]; then
  echo "[dev-server] Installing web dependencies (npm ci)..."
  (cd "${WEB_DIR}" && npm ci)
fi

SERVER_PID=""
WATCH_PID=""
CLEANED_UP=0

cleanup() {
  if [[ "${CLEANED_UP}" -eq 1 ]]; then
    return
  fi
  CLEANED_UP=1
  if [[ -n "${WATCH_PID}" ]] && kill -0 "${WATCH_PID}" 2>/dev/null; then
    kill -TERM "${WATCH_PID}" 2>/dev/null || true
    wait "${WATCH_PID}" 2>/dev/null || true
  fi
  if [[ -n "${SERVER_PID}" ]] && kill -0 "${SERVER_PID}" 2>/dev/null; then
    kill -INT "${SERVER_PID}" 2>/dev/null || true
    for _ in $(seq 1 20); do
      if ! kill -0 "${SERVER_PID}" 2>/dev/null; then
        break
      fi
      sleep 0.1
    done
    if kill -0 "${SERVER_PID}" 2>/dev/null; then
      kill -TERM "${SERVER_PID}" 2>/dev/null || true
      wait "${SERVER_PID}" 2>/dev/null || true
    else
      wait "${SERVER_PID}" 2>/dev/null || true
    fi
  fi
}

trap cleanup EXIT INT TERM

if [[ "${DO_WATCH}" -eq 1 ]]; then
  echo "[dev-server] Starting Vite watch (web/dist/, keeping wasm/)..."
  (cd "${WEB_DIR}" && exec "${WEB_DIR}/node_modules/.bin/vite" build --watch --emptyOutDir=false) &
  WATCH_PID=$!
fi

server_args=(
  serve
  --no-tls
  --bind 127.0.0.1
  --port "${PORT}"
  --web-dir "${DIST_DIR}"
  --env-label dev
  --allow-any-version
  --max-matches "${MAX_MATCHES}"
)
if [[ -n "${REPLAY_DIR}" ]]; then
  server_args+=(--replay-dir "${REPLAY_DIR}")
fi

"${SERVER_BIN}" "${server_args[@]}" &
SERVER_PID=$!

health_url="http://127.0.0.1:${PORT}/healthz"
ready=0
for _ in $(seq 1 75); do
  if ! kill -0 "${SERVER_PID}" 2>/dev/null; then
    echo "Error: rts-server exited before becoming ready." >&2
    exit 1
  fi
  if node -e "fetch('${health_url}').then((r) => process.exit(r.ok ? 0 : 1)).catch(() => process.exit(1))" 2>/dev/null; then
    ready=1
    break
  fi
  sleep 0.2
done

if [[ "${ready}" -ne 1 ]]; then
  echo "Error: timed out waiting for ${health_url}" >&2
  exit 1
fi

echo "[dev-server] Local URL: http://127.0.0.1:${PORT}/"

if [[ "${DO_FUNNEL}" -eq 0 ]]; then
  wait "${SERVER_PID}"
  exit $?
fi

if ! command -v tailscale >/dev/null 2>&1; then
  echo "Error: tailscale CLI not found. Install Tailscale or re-run with --no-funnel." >&2
  exit 1
fi

echo "[dev-server] Starting foreground Tailscale Funnel on HTTPS :${FUNNEL_PORT} -> http://127.0.0.1:${PORT} (Ctrl-C to stop)..."
if ! tailscale funnel --https="${FUNNEL_PORT}" "http://127.0.0.1:${PORT}"; then
  echo "Hint: enable Funnel for this node in your Tailscale ACL policy, and run once:" >&2
  echo "  sudo tailscale set --operator=\"${USER}\"" >&2
  exit 1
fi
