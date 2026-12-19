#!/usr/bin/env bash
# Collision-free, disk-safe, RAM-safe build/test/eval wrapper for competing AI agents.
#
# Usage:
#   scripts/arena-worker.sh <bot_id> test
#   scripts/arena-worker.sh <bot_id> build
#   scripts/arena-worker.sh <bot_id> eval [rts-arena eval args...]
#
# Example:
#   /home/rlane/.gemini/antigravity-cli/worktrees/rts/rts_ai_self_play/scripts/arena-worker.sh opus_med eval --a bot:opus_med --b current --mode 1v1 --suite mini

set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "Usage: $0 <bot_id> <test|build|eval> [args...]" >&2
  exit 1
fi

BOT_ID="$1"
ACTION="$2"
shift 2

export PATH="$HOME/.cargo/bin:$PATH"
SHARED_TARGET="/home/rlane/.gemini/antigravity-cli/worktrees/rts/rts_ai_self_play/target"
export CARGO_TARGET_DIR="$SHARED_TARGET"
export CARGO_BUILD_JOBS=1
export RAYON_NUM_THREADS=1
LOCK_FILE="/tmp/rts_arena_cargo.lock"
PRIVATE_BIN="/tmp/rts-arena-${BOT_ID}"

COMP_DIR="crates/rts-ai/src/competitors/${BOT_ID}"
if [ ! -d "$COMP_DIR" ]; then
  echo "Error: run from your worktree root (missing $COMP_DIR)" >&2
  exit 1
fi

build_private_bin() {
  (
    flock -x 9
    # Force Cargo to recompile rts-ai from THIS worktree's exact source (prevents cross-worktree cache collision)
    find "$COMP_DIR" -name '*.rs' -exec touch {} +
    touch crates/rts-ai/src/lib.rs
    cargo build -p rts-arena --profile arena
    cp -f "$SHARED_TARGET/arena/rts-arena" "$PRIVATE_BIN"
    chmod +x "$PRIVATE_BIN"
  ) 9>"$LOCK_FILE"
}

case "$ACTION" in
  test)
    (
      flock -x 9
      find "$COMP_DIR" -name '*.rs' -exec touch {} +
      touch crates/rts-ai/src/lib.rs
      cargo test -p rts-ai --profile arena all_competitors_obey_strict_fow_and_120_apm
    ) 9>"$LOCK_FILE"
    ;;
  build)
    build_private_bin
    echo "Built private collision-free binary: $PRIVATE_BIN"
    ;;
  eval)
    build_private_bin
    exec "$PRIVATE_BIN" eval "$@"
    ;;
  *)
    echo "Unknown action '$ACTION'. Expected: test, build, or eval" >&2
    exit 1
    ;;
esac
