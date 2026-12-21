#!/usr/bin/env bash
# Build `crates/rts-wasm` into `/home/rlane/rts/web/public/wasm/` for Vite.
#
# Usage:
#   ./scripts/build-wasm.sh           # Multi-threaded WASM (SharedArrayBuffer + wasm-bindgen-rayon, nightly)
#   ./scripts/build-wasm.sh --single  # Single-threaded WASM (stable Rust fallback)
set -euo pipefail

export PATH="${HOME}/.cargo/bin:${PATH}"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${ROOT_DIR}/web/public/wasm"
MODE="${1:---threads}"
export OA_GIT_COMMIT="${OA_GIT_COMMIT:-$(git -C "${ROOT_DIR}" rev-parse --short HEAD 2>/dev/null || echo unknown)}"
echo "[build-wasm] OA_GIT_COMMIT=${OA_GIT_COMMIT}"

rm -rf "${OUT_DIR}"

case "${MODE}" in
  --threads)
    echo "[build-wasm] Building multi-threaded rts-wasm (SharedArrayBuffer + rayon)..."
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
      --out-dir "${OUT_DIR}" \
      --out-name rts_wasm \
      -- --features parallel -Z build-std=panic_abort,std
    ;;
  --single)
    echo "[build-wasm] Building single-threaded rts-wasm (stable)..."
    wasm-pack build "${ROOT_DIR}/crates/rts-wasm" \
      --target web \
      --release \
      --out-dir "${OUT_DIR}" \
      --out-name rts_wasm
    ;;
  *)
    echo "Usage: $0 [--threads | --single]" >&2
    exit 1
    ;;
esac

echo "[build-wasm] Output ready at ${OUT_DIR}"
ls -lh "${OUT_DIR}"
