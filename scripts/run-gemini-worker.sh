#!/usr/bin/env bash
# Headless Antigravity CLI driver for Gemini-owned RTS AI competitors (`carbon_med`, `neon_high`, `helium_high`).
# Mirrors scripts/run-claude-worker.sh (fresh/resume, isolated worktree, JSON log, saved conversation id).
#
# Usage:
#   scripts/run-gemini-worker.sh <fresh|start|resume> <bot_id> <prompt_file_or_string> [extra agy args...]
# Env overrides: CARBON_WORKTREE, NEON_WORKTREE, HELIUM_WORKTREE, GEMINI_MODEL, GEMINI_EFFORT, GEMINI_TIMEOUT (default 35m)
# Launch detached from an agent shell:  setsid nohup scripts/run-gemini-worker.sh fresh neon_high p.md > log 2>&1 < /dev/null &
set -euo pipefail
[ "$#" -ge 3 ] || { echo "Usage: $0 <fresh|start|resume> <bot_id> <prompt_file_or_string> [extra agy args...]" >&2; exit 1; }
MODE="$1"; BOT_ID="${2//-/_}"; PROMPT_INPUT="$3"; shift 3

export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
AGY_BIN="$(command -v agy || echo "$HOME/.local/bin/agy")"
[ -x "$AGY_BIN" ] || { echo "Error: agy CLI not found" >&2; exit 1; }

MAIN_REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SESSION_DIR="$MAIN_REPO/ai_arena/gemini_sessions"; mkdir -p "$SESSION_DIR"
SESSION_FILE="$SESSION_DIR/${BOT_ID}.conversation_id"
AGY_LOG="$SESSION_DIR/${BOT_ID}.agy.log"   # names the conversation id while agy runs (scripts/watch-workers.py)

case "$BOT_ID" in
  carbon_med)  MODEL="${GEMINI_MODEL:-gemini-4-carbon-medium}"; EFFORT="${GEMINI_EFFORT:-medium}"
               WORKTREE="${CARBON_WORKTREE:-${MAIN_REPO}-wt-carbon-med}"; BRANCH="r-carbon-med" ;;
  neon_high)   MODEL="${GEMINI_MODEL:-gemini-4-neon-high}"; EFFORT="${GEMINI_EFFORT:-high}"
               WORKTREE="${NEON_WORKTREE:-${MAIN_REPO}-wt-neon-high}"; BRANCH="r-neon-high" ;;
  helium_high) MODEL="${GEMINI_MODEL:-gemini-helium-high}"; EFFORT="${GEMINI_EFFORT:-high}"
               WORKTREE="${HELIUM_WORKTREE:-${MAIN_REPO}-wt-helium-high}"; BRANCH="r-helium-high" ;;
  *) echo "Error: unsupported Gemini competitor '$BOT_ID' (expected carbon_med, neon_high, or helium_high)" >&2; exit 1 ;;
esac

[ -d "$WORKTREE" ] || git -C "$MAIN_REPO" worktree add -B "$BRANCH" "$WORKTREE" HEAD
if [ -f "$PROMPT_INPUT" ]; then PROMPT_TEXT="$(cat "$PROMPT_INPUT")"; else PROMPT_TEXT="$PROMPT_INPUT"; fi

TS="$(date -u +%Y%m%dT%H%M%SZ)"; OUT_JSON="$SESSION_DIR/${BOT_ID}_${MODE}_${TS}.json"
ARGS=(-p "$PROMPT_TEXT" --model "$MODEL" --effort "$EFFORT" --output-format json
      --dangerously-skip-permissions --add-dir "$MAIN_REPO" --no-server
      --print-timeout "${GEMINI_TIMEOUT:-35m}" --log-file "$AGY_LOG")
case "$MODE" in
  resume)
    # A worker killed before it finished never saved its id; recover it from the log
    [ -s "$SESSION_FILE" ] || sed -nE 's/.*Created conversation ([0-9a-f-]{36}).*/\1/p' "$AGY_LOG" 2>/dev/null | head -n1 > "$SESSION_FILE" || true
    [ -s "$SESSION_FILE" ] || { echo "Error: no saved conversation id at $SESSION_FILE — run 'fresh' first" >&2; exit 1; }
    ARGS+=(--conversation "$(tr -d '[:space:]' < "$SESSION_FILE")") ;;
  fresh|start) [ ! -f "$SESSION_FILE" ] || mv -f "$SESSION_FILE" "$SESSION_DIR/${BOT_ID}.prev_conversation_id" ;;
  *) echo "Error: mode must be fresh|start|resume" >&2; exit 1 ;;
esac
ARGS+=("$@")
rm -f "$AGY_LOG"

echo "=== Running agy ($BOT_ID: model=$MODEL effort=$EFFORT mode=$MODE) ===" >&2
echo "Worktree: $WORKTREE" >&2; echo "Output log: $OUT_JSON" >&2
( cd "$WORKTREE" && "$AGY_BIN" "${ARGS[@]}" > "$OUT_JSON" ) || echo "agy exited non-zero" >&2

python3 - "$OUT_JSON" "$SESSION_FILE" "$WORKTREE" <<'PY'
import json, sys, subprocess
out, sid_path, wt = sys.argv[1:4]
raw = open(out).read().strip()
try: data = json.loads(raw)
except Exception:
    print("Output was not a single JSON document; first 500 chars:\n" + raw[:500]); data = {}
if isinstance(data, dict):
    print("JSON keys:", sorted(data.keys()))
    for k in ("conversation_id", "conversationId", "session_id", "id"):
        if data.get(k):
            open(sid_path, "w").write(str(data[k]) + "\n"); print("conversation id:", data[k]); break
    for k in ("result", "response", "text", "output"):
        if isinstance(data.get(k), str): print("--- final message ---\n" + data[k][:2000]); break
print("--- worktree HEAD ---")
print(subprocess.run(["git", "-C", wt, "log", "--oneline", "-3"], capture_output=True, text=True).stdout)
print(subprocess.run(["git", "-C", wt, "status", "--short"], capture_output=True, text=True).stdout or "(clean)")
PY
