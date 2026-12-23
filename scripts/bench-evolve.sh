#!/usr/bin/env bash
# Predicts how many games per minute scripts/evolve-round.sh plays on this machine, and how long
# it takes per bot. Uses every core, as evolution does, and changes no files outside target/.
#
# Usage:
#   scripts/bench-evolve.sh [--seconds N] [--preset standard|long|overnight] [--bot NAME]
#
#   --seconds  how long to start new games for (default 60; the last ones then finish).
#              Use more for a closer estimate, mainly on machines with few cores.
#   --bot      bot to evolve (default sonnet_high); it must have genes
#
# Set RAYON_NUM_THREADS to try fewer threads; evolve-round.sh obeys it too.

set -euo pipefail

SELF="$(realpath "$0")"

usage() {
  sed -n '6p' "$SELF" | sed 's/^# //' >&2
  exit 1
}

source "$(dirname "$0")/evolve-common.sh"
BOT="sonnet_high"
ARGS=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --seconds | --preset) ARGS+=("$1" "${2:?$1 needs a value}"); shift 2 ;;
    --bot) BOT="${2:?--bot needs a value}"; shift 2 ;;
    *) usage ;;
  esac
done
BOT="${BOT//-/_}"

set_features "$BOT"
build_arena
(
  flock -n 9 || { echo "Waiting for another build or arena run to finish..."; flock -x 9; }
  "$CARGO_TARGET_DIR/arena/rts-arena" bench-evolve --bot "$BOT" --opponents "$(opponents_of "$BOT")" "${ARGS[@]}"
) 9>"$COMPUTE_LOCK"
