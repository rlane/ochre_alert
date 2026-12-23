#!/usr/bin/env bash
# Build `crates/rts-wasm` into `web/public/wasm/` (and optionally `web/public/wasm-single/`) for Vite.
#
# Usage:
#   ./scripts/build-wasm.sh                              # Multi-threaded WASM -> web/public/wasm/
#   ./scripts/build-wasm.sh --threads [--out-dir <path>] # Multi-threaded WASM (SharedArrayBuffer + rayon, nightly)
#   ./scripts/build-wasm.sh --single  [--out-dir <path>] # Single-threaded WASM (stable Rust fallback)
#   ./scripts/build-wasm.sh --both                       # Hybrid: --threads -> web/public/wasm/ AND --single -> web/public/wasm-single/
set -euo pipefail

export PATH="${HOME}/.cargo/bin:${PATH}"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEFAULT_THREADS_DIR="${ROOT_DIR}/web/public/wasm"
DEFAULT_SINGLE_DIR="${ROOT_DIR}/web/public/wasm-single"

MODE="--threads"
CUSTOM_OUT_DIR=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --threads|--single|--both)
      MODE="$1"
      shift
      ;;
    --out-dir)
      if [[ $# -lt 2 ]]; then
        echo "Error: --out-dir requires a path argument" >&2
        exit 1
      fi
      CUSTOM_OUT_DIR="$2"
      shift 2
      ;;
    --out-dir=*)
      CUSTOM_OUT_DIR="${1#*=}"
      shift
      ;;
    -h|--help)
      echo "Usage: $0 [--threads | --single | --both] [--out-dir <path>]"
      exit 0
      ;;
    *)
      echo "Usage: $0 [--threads | --single | --both] [--out-dir <path>]" >&2
      exit 1
      ;;
  esac
done

if [[ "${MODE}" == "--both" && -n "${CUSTOM_OUT_DIR}" ]]; then
  echo "Error: --out-dir cannot be combined with --both" >&2
  exit 1
fi

export OA_GIT_COMMIT="${OA_GIT_COMMIT:-$(git -C "${ROOT_DIR}" describe --always --dirty --abbrev=12 --exclude='*' 2>/dev/null || echo unknown)}"
echo "[build-wasm] OA_GIT_COMMIT=${OA_GIT_COMMIT}"

build_threads() {
  local out_dir="$1"
  rm -rf "${out_dir}"
  echo "[build-wasm] Building multi-threaded rts-wasm (SharedArrayBuffer + rayon) -> ${out_dir}"
  RUSTUP_TOOLCHAIN=nightly \
  RUSTFLAGS="-C target-feature=+atomics,+bulk-memory,+mutable-globals \
    -C link-arg=--shared-memory \
    -C link-arg=--max-memory=1073741824 \
    -C link-arg=--import-memory \
    -C link-arg=--export=__wasm_init_tls \
    -C link-arg=--export=__tls_size \
    -C link-arg=--export=__tls_align \
    -C link-arg=--export=__tls_base" \
  wasm-pack build "${ROOT_DIR}/crates/rts-wasm" \
    --target web \
    --release \
    --out-dir "${out_dir}" \
    --out-name rts_wasm \
    -- --features parallel -Z build-std=panic_abort,std
  echo "[build-wasm] Output ready at ${out_dir}"
  ls -lh "${out_dir}"
}

build_single() {
  local out_dir="$1"
  rm -rf "${out_dir}"
  echo "[build-wasm] Building single-threaded rts-wasm (stable) -> ${out_dir}"
  env -u RUSTFLAGS -u RUSTUP_TOOLCHAIN \
  wasm-pack build "${ROOT_DIR}/crates/rts-wasm" \
    --target web \
    --release \
    --out-dir "${out_dir}" \
    --out-name rts_wasm
  echo "[build-wasm] Output ready at ${out_dir}"
  ls -lh "${out_dir}"
}

case "${MODE}" in
  --threads)
    build_threads "${CUSTOM_OUT_DIR:-${DEFAULT_THREADS_DIR}}"
    ;;
  --single)
    build_single "${CUSTOM_OUT_DIR:-${DEFAULT_THREADS_DIR}}"
    ;;
  --both)
    build_threads "${DEFAULT_THREADS_DIR}"
    build_single "${DEFAULT_SINGLE_DIR}"
    ;;
esac
