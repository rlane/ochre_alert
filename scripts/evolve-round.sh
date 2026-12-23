#!/usr/bin/env bash
# Tunes the constants ("genes") of each competitor bot with a genetic search. Uses no LLM.
# Run it after a round's bots are integrated and committed, and before the official tournament.
# See docs/AI_GENOME_EVOLUTION.md.
#
# Usage:
#   scripts/evolve-round.sh <round> [--preset standard|long|overnight] [--bots a,b] [--cores N] [--resume] [--no-commit]
#
#   --bots       bots to evolve (default: all active bots; ones without genes are skipped)
#   --cores      use N cores (default: all); the result does not depend on it
#   --resume     continue an interrupted run, using the binary it was started with
#   --no-commit  leave the new genome.json files and records uncommitted
#
# Builds in this checkout's target/ directory (or $CARGO_TARGET_DIR).

set -euo pipefail

SELF="$(realpath "$0")"

usage() {
  sed -n '6,7p' "$SELF" | sed 's/^# //' >&2
  exit 1
}

source "$(dirname "$0")/evolve-common.sh"
[[ "${1:-}" =~ ^[0-9]+$ ]] || usage
ROUND="$1"
shift
PRESET="standard"
BOTS="$ACTIVE_BOTS"
CORES=""
RESUME=0
COMMIT=1
while [ "$#" -gt 0 ]; do
  case "$1" in
    --preset) PRESET="${2:?--preset needs a value}"; shift 2 ;;
    --bots) BOTS="${2:?--bots needs a value}"; shift 2 ;;
    --cores) CORES="${2:?--cores needs a value}"; shift 2 ;;
    --resume) RESUME=1; shift ;;
    --no-commit) COMMIT=0; shift ;;
    *) usage ;;
  esac
done
BOTS="${BOTS//-/_}"

BIN="$CARGO_TARGET_DIR/evolve/rts-arena-round-$ROUND"

set_features "$BOTS"

# Every bot evolves against the same binary, so an accepted genome does not affect later bots.
if [ "$RESUME" -eq 0 ] || [ ! -x "$BIN" ]; then
  if [ -n "$(git status --porcelain -- crates)" ]; then
    echo "Warning: crates/ has uncommitted changes; they are part of this run" >&2
  fi
  build_arena
  mkdir -p "$(dirname "$BIN")"
  cp -f "$CARGO_TARGET_DIR/arena/rts-arena" "$BIN"
fi

EXTRA=()
[ "$RESUME" -eq 1 ] && EXTRA+=(--resume)
[ -n "$CORES" ] && EXTRA+=(--threads "$CORES")
# All bots share the cores, so large machines stay busy at the end of each bot's batches.
(
  flock -x 9
  "$BIN" evolve --bots "$BOTS" --round "$ROUND" --preset "$PRESET" --opponents "$(opponents)" "${EXTRA[@]}"
) 9>"$COMPUTE_LOCK"

echo "=== Fair-play tests with the new genomes ==="
(
  flock -x 9
  cargo test -p rts-ai --profile arena --no-default-features --features "$FEATURES" competitor
) 9>"$COMPUTE_LOCK"

if [ "$COMMIT" -eq 1 ]; then
  paths=("ai_arena/evolution/round_$ROUND")
  for bot in ${BOTS//,/ }; do
    genome="crates/rts-ai/src/competitors/$bot/genome.json"
    [ -f "$genome" ] && paths+=("$genome")
  done
  git add -- "${paths[@]}"
  if git diff --cached --quiet -- "${paths[@]}"; then
    echo "Nothing new to commit"
  else
    git commit -q -m "rts-ai: evolve genomes for round $ROUND ($PRESET preset)" -- "${paths[@]}"
    git log --oneline -1
  fi
fi

echo "=== Round $ROUND evolution reports ==="
for bot in ${BOTS//,/ }; do
  cat "ai_arena/evolution/round_$ROUND/$bot.txt"
done
