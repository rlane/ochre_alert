#!/usr/bin/env bash
# Tunes the constants ("genes") of each competitor bot with a genetic search. Uses no LLM.
# Run it after a round's bots are integrated and committed, and before the official tournament.
# See docs/AI_GENOME_EVOLUTION.md.
#
# Usage:
#   scripts/evolve-round.sh <round> [--preset standard|long|overnight] [--bots a,b] [--resume] [--no-commit]
#
#   --bots       bots to evolve (default: all active bots; ones without genes are skipped)
#   --resume     continue an interrupted run, using the binary it was started with
#   --no-commit  leave the new genome.json files and records uncommitted
#
# Builds in this checkout's target/ directory (or $CARGO_TARGET_DIR).

set -euo pipefail

usage() {
  sed -n '6,7p' "$0" | sed 's/^# //' >&2
  exit 1
}

ACTIVE_BOTS="neon_high,carbon_med,opus_med,sonnet_high"
[[ "${1:-}" =~ ^[0-9]+$ ]] || usage
ROUND="$1"
shift
PRESET="standard"
BOTS="$ACTIVE_BOTS"
RESUME=0
COMMIT=1
while [ "$#" -gt 0 ]; do
  case "$1" in
    --preset) PRESET="${2:?--preset needs a value}"; shift 2 ;;
    --bots) BOTS="${2:?--bots needs a value}"; shift 2 ;;
    --resume) RESUME=1; shift ;;
    --no-commit) COMMIT=0; shift ;;
    *) usage ;;
  esac
done
BOTS="${BOTS//-/_}"

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
COMPUTE_LOCK="/tmp/rts_arena_compute.lock"
BIN="$CARGO_TARGET_DIR/evolve/rts-arena-round-$ROUND"

FEATURES="hof_anchors"
for b in ${ACTIVE_BOTS//,/ } ${BOTS//,/ }; do
  if [ ! -d "crates/rts-ai/src/competitors/$b" ]; then
    echo "Error: unknown bot '$b'" >&2
    exit 1
  fi
  FEATURES="$FEATURES,bot_$b"
done

# Every bot evolves against the same binary, so an accepted genome does not affect later bots.
if [ "$RESUME" -eq 0 ] || [ ! -x "$BIN" ]; then
  if [ -n "$(git status --porcelain -- crates)" ]; then
    echo "Warning: crates/ has uncommitted changes; they are part of this run" >&2
  fi
  (
    flock -x 9
    cargo build -p rts-arena --profile arena --no-default-features --features "$FEATURES"
  ) 9>"$COMPUTE_LOCK"
  mkdir -p "$(dirname "$BIN")"
  cp -f "$CARGO_TARGET_DIR/arena/rts-arena" "$BIN"
fi

EXTRA=()
[ "$RESUME" -eq 1 ] && EXTRA+=(--resume)
for bot in ${BOTS//,/ }; do
  opponents="hof:prev1,hof:prev2"
  for other in ${ACTIVE_BOTS//,/ }; do
    [ "$other" = "$bot" ] || opponents="bot:$other,$opponents"
  done
  (
    flock -x 9
    "$BIN" evolve --bot "$bot" --round "$ROUND" --preset "$PRESET" --opponents "$opponents" "${EXTRA[@]}"
  ) 9>"$COMPUTE_LOCK"
done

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
