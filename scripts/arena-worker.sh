#!/usr/bin/env bash
# Collision-free, 4-core-aware, feature-gated build/test/eval wrapper for competing AI agents.
#
# Key optimizations:
#   1. Auto-enables ONLY the Cargo feature(s) needed (`bot_<bot_id>` plus any opponent
#      competitor referenced in eval/league args), avoiding compiling all 6 bots (~20k LOC).
#   2. Serializes builds and `rts-arena` runs through a global compute queue lock so a
#      single `rts-arena` or `cargo build` uses ALL available CPU cores (e.g. 4 cores)
#      without oversubscription, keeping 8-game `mini` evals fast (~8-20s) and preventing
#      >5 min prompt KV-cache expirations.
#   3. Touches the active competitor sources and snapshots a private binary `/tmp/rts-arena-<bot_id>`
#      to prevent cross-worktree shared `CARGO_TARGET_DIR` collisions.
#
# Usage:
#   scripts/arena-worker.sh <bot_id> test
#   scripts/arena-worker.sh <bot_id> build [--with bot1,bot2]
#   scripts/arena-worker.sh <bot_id> eval [rts-arena eval args...]
#   scripts/arena-worker.sh <bot_id> league [rts-arena league args...]
#   scripts/arena-worker.sh <bot_id> tune [rts-arena tune args...]
#
# Example:
#   scripts/arena-worker.sh opus_med eval --a bot:opus_med --b bot:carbon_med --mode 1v1 --suite mini

set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "Usage: $0 <bot_id> <test|build|eval|league|tune> [args...]" >&2
  exit 1
fi

BOT_ID="${1//-/_}"
ACTION="$2"
shift 2

export PATH="$HOME/.cargo/bin:$PATH"
NPROC="$(nproc 2>/dev/null || echo 4)"
SHARED_TARGET="/home/rlane/.gemini/antigravity-cli/worktrees/rts/rts_ai_self_play/target"
export CARGO_TARGET_DIR="$SHARED_TARGET"
export CARGO_BUILD_JOBS="$NPROC"
export RAYON_NUM_THREADS="$NPROC"

COMPUTE_LOCK="/tmp/rts_arena_compute.lock"
PRIVATE_BIN="/tmp/rts-arena-${BOT_ID}"

ALL_BOTS=(neon_high carbon_med helium_high hydrogen_high opus_med sonnet_high)

COMP_DIR="crates/rts-ai/src/competitors/${BOT_ID}"
if [ ! -d "$COMP_DIR" ]; then
  echo "Error: run from your worktree root (missing $COMP_DIR)" >&2
  exit 1
fi

# Auto-detect all competitor bots needed by this invocation (always includes $BOT_ID)
declare -A NEEDED_BOTS
NEEDED_BOTS["$BOT_ID"]=1

EXTRA_ARGS=()
while [ "$#" -gt 0 ]; do
  arg="$1"
  if [ "$ACTION" = "build" ] && [ "$arg" = "--with" ] && [ "$#" -ge 2 ]; then
    IFS=',' read -ra extras <<< "$2"
    for e in "${extras[@]}"; do
      e="${e#bot:}"
      e="${e//-/_}"
      for known in "${ALL_BOTS[@]}"; do
        if [ "$e" = "$known" ]; then
          NEEDED_BOTS["$known"]=1
        fi
      done
    done
    shift 2
    continue
  fi
  # Scan any token (including comma-separated lists like --entrants bot:a,bot:b)
  normalized="${arg//-/_}"
  for known in "${ALL_BOTS[@]}"; do
    if [[ "$normalized" == *"$known"* ]]; then
      NEEDED_BOTS["$known"]=1
    fi
  done
  EXTRA_ARGS+=("$arg")
  shift
done

FEATURES_LIST=""
TOUCH_DIRS=()
for b in "${ALL_BOTS[@]}"; do
  if [ -n "${NEEDED_BOTS[$b]+x}" ]; then
    if [ -n "$FEATURES_LIST" ]; then
      FEATURES_LIST="${FEATURES_LIST},bot_${b}"
    else
      FEATURES_LIST="bot_${b}"
    fi
    TOUCH_DIRS+=("crates/rts-ai/src/competitors/${b}")
  fi
done

touch_active_sources() {
  for d in "${TOUCH_DIRS[@]}"; do
    if [ -d "$d" ]; then
      find "$d" -name '*.rs' -exec touch {} +
    fi
  done
  touch crates/rts-ai/src/lib.rs crates/rts-ai/src/competitors/mod.rs
}

build_private_bin_locked() {
  touch_active_sources
  cargo build -p rts-arena --profile arena --no-default-features --features "$FEATURES_LIST"
  cp -f "$SHARED_TARGET/arena/rts-arena" "$PRIVATE_BIN"
  chmod +x "$PRIVATE_BIN"
}

case "$ACTION" in
  test)
    (
      flock -x 9
      touch_active_sources
      cargo test -p rts-ai --profile arena --no-default-features --features "$FEATURES_LIST" \
        all_competitors_obey_strict_fow_and_120_apm
    ) 9>"$COMPUTE_LOCK"
    ;;
  build)
    (
      flock -x 9
      build_private_bin_locked
    ) 9>"$COMPUTE_LOCK"
    echo "Built private binary: $PRIVATE_BIN (features: $FEATURES_LIST, cores: $NPROC)"
    ;;
  eval|league|tune)
    (
      flock -x 9
      build_private_bin_locked
      "$PRIVATE_BIN" "$ACTION" "${EXTRA_ARGS[@]}"
    ) 9>"$COMPUTE_LOCK"
    ;;
  *)
    echo "Unknown action '$ACTION'. Expected: test, build, eval, league, or tune" >&2
    exit 1
    ;;
esac
