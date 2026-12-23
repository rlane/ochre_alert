#!/usr/bin/env bash
# Predicts how many games per minute scripts/evolve-round.sh plays on this machine, and how long
# a round takes. Uses every core, as evolution does, and changes no files outside target/.
#
# Usage:
#   scripts/bench-evolve.sh [--seconds N] [--preset standard|long|overnight] [--bots a,b] [--cores N]
#
#   --seconds  how long to start new games for (default 60; the last ones then finish).
#              Use more for a closer estimate, mainly on machines with few cores.
#   --bots     bots to evolve (default: all active bots; ones without genes are skipped)
#   --cores    use N cores (default: all)

set -euo pipefail

SELF="$(realpath "$0")"

usage() {
  sed -n '6p' "$SELF" | sed 's/^# //' >&2
  exit 1
}

source "$(dirname "$0")/evolve-common.sh"
BOTS="$ACTIVE_BOTS"
ARGS=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --seconds | --preset) ARGS+=("$1" "${2:?$1 needs a value}"); shift 2 ;;
    --bots) BOTS="${2:?--bots needs a value}"; shift 2 ;;
    --cores) ARGS+=(--threads "${2:?--cores needs a value}"); shift 2 ;;
    *) usage ;;
  esac
done
BOTS="${BOTS//-/_}"

set_features "$BOTS"
build_arena
(
  flock -n 9 || { echo "Waiting for another build or arena run to finish..."; flock -x 9; }
  "$CARGO_TARGET_DIR/arena/rts-arena" bench-evolve --bots "$BOTS" --opponents "$(opponents)" "${ARGS[@]}"
) 9>"$COMPUTE_LOCK"
