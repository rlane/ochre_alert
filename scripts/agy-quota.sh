#!/usr/bin/env bash
# Snapshot / diff Antigravity quota (`agy usage`) around an evolution round.
#   scripts/agy-quota.sh snap <round> <before|after>   # save a snapshot
#   scripts/agy-quota.sh report <round>                # print used quota (before - after)
set -euo pipefail
AGY="$(command -v agy || echo "$HOME/.local/bin/agy")"
MAIN_REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIR="$MAIN_REPO/ai_arena/quota"; mkdir -p "$DIR"
case "${1:-}" in
  snap)
    [ "$#" -eq 3 ] || { echo "usage: $0 snap <round> <before|after>" >&2; exit 1; }
    "$AGY" usage > "$DIR/round_$2_$3.txt"; cat "$DIR/round_$2_$3.txt" ;;
  report)
    B="$DIR/round_$2_before.txt"; A="$DIR/round_$2_after.txt"
    [ -f "$B" ] && [ -f "$A" ] || { echo "missing before/after snapshot for round $2" >&2; exit 1; }
    python3 - "$B" "$A" <<'PY'
import sys
def load(p):
    d={}
    for l in open(p):
        f=l.rstrip("\n").split("\t")
        if len(f)>=3: d[(f[0],f[1])]=int(f[2].rstrip("%"))
    return d
b,a=load(sys.argv[1]),load(sys.argv[2])
print("| Pool | Limit | Before | After | Used |\n|---|---|---|---|---|")
for k in b: print(f"| {k[0]} | {k[1]} | {b[k]}% | {a.get(k,'?')}% | {b[k]-a[k]} pts |" if k in a else "")
PY
    ;;
  *) echo "usage: $0 snap <round> <before|after> | report <round>" >&2; exit 1 ;;
esac
