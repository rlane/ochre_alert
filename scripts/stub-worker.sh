#!/usr/bin/env bash
# No-op stand-in for run-claude-worker.sh / run-gemini-worker.sh, to test scripts/run-round.sh cheaply:
#   ROUND_STUB_WORKERS=1 scripts/run-round.sh <N> ...
# Usage: stub-worker.sh <fresh|resume> <bot_id> <prompt>   (worktree from $STUB_WORKTREE)
# Behaviour per bot exercises every `collect` path:
#   opus_med   fresh: commits a NOTES.md line itself
#   neon_high  fresh: leaves an UNCOMMITTED NOTES.md edit (auto-commit path)
#   carbon_med / sonnet_high  fresh: does nothing; `resume` (the nudge) commits
set -euo pipefail
MODE="$1"; BOT="${2//-/_}"; REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WT="${STUB_WORKTREE:?STUB_WORKTREE not set}"
[ -d "$WT" ] || git -C "$REPO" worktree add -B "stub-$BOT-$$" "$WT" HEAD
note="$WT/crates/rts-ai/src/competitors/$BOT/NOTES.md"
touch_note() { echo "- stub worker ran ($MODE)" >> "$note"; }
commit_note() { git -C "$WT" add "crates/rts-ai/src/competitors/$BOT/NOTES.md"; git -C "$WT" commit -qm "rts-ai($BOT): stub submission"; }
sleep 2
case "$MODE:$BOT" in
  fresh:opus_med)  touch_note; commit_note ;;
  fresh:neon_high) touch_note ;;
  fresh:*)         echo "stub: $BOT does nothing on fresh" ;;
  resume:*)        touch_note; commit_note ;;
esac
echo "stub $MODE $BOT done"
