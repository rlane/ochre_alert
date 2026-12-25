#!/usr/bin/env bash
# Headless Claude Code CLI driver for Claude-owned RTS AI competitors (`opus_med`, `sonnet_high`).
#
# Session management:
#   - `fresh` (or `start`): Starts a BRAND-NEW session for a new round so prompt cache &
#     context never bloat across rounds (each bot reads its own `<bot>/NOTES.md` instead).
#     Saves the new `session_id` to `ai_arena/claude_sessions/<bot_id>.session_id` before starting.
#   - `resume`: Continues the current round's session via `--resume <session_id>` for
#     mid-round follow-ups or fixes (per https://code.claude.com/docs/en/headless#continue-conversations).
#
# Usage:
#   scripts/run-claude-worker.sh <fresh|start|resume> <bot_id> <prompt_file_or_string> [extra claude args...]
#
# Examples:
#   scripts/run-claude-worker.sh fresh opus_med /path/to/round6_opus_prompt.md
#   scripts/run-claude-worker.sh resume opus_med "Run final test and commit your changes."
#   scripts/run-claude-worker.sh fresh sonnet_high /path/to/round6_sonnet_prompt.md --max-budget-usd 4

set -euo pipefail

if [ "$#" -lt 3 ]; then
  echo "Usage: $0 <fresh|start|resume> <bot_id> <prompt_file_or_string> [extra claude args...]" >&2
  exit 1
fi

MODE="$1"
BOT_ID="${2//-/_}"
PROMPT_INPUT="$3"
shift 3

export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
CLAUDE_BIN="$(command -v claude || echo "$HOME/.local/bin/claude")"
if [ ! -x "$CLAUDE_BIN" ]; then
  echo "Error: claude CLI not found at $CLAUDE_BIN" >&2
  exit 1
fi

MAIN_REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SESSION_DIR="${MAIN_REPO}/ai_arena/claude_sessions"
mkdir -p "$SESSION_DIR"
SESSION_FILE="${SESSION_DIR}/${BOT_ID}.session_id"

# Map competitor ID to model, effort, and isolated git worktree
case "$BOT_ID" in
  opus_med)
    DEFAULT_MODEL="opus"
    DEFAULT_EFFORT="medium"
    WORKTREE="${OPUS_WORKTREE:-${MAIN_REPO}-wt-opus-med}"; BRANCH="r-opus-med"
    ;;
  sonnet_high)
    DEFAULT_MODEL="sonnet"
    DEFAULT_EFFORT="high"
    WORKTREE="${SONNET_WORKTREE:-${MAIN_REPO}-wt-sonnet-high}"; BRANCH="r-sonnet-high"
    ;;
  *)
    echo "Error: unsupported Claude competitor '$BOT_ID' (expected opus_med or sonnet_high)" >&2
    exit 1
    ;;
esac

# Create the isolated worktree on first use (sibling of the repo; override via OPUS_WORKTREE / SONNET_WORKTREE).
if [ ! -d "$WORKTREE" ]; then
  git -C "$MAIN_REPO" worktree add -B "$BRANCH" "$WORKTREE" HEAD
fi

if [ ! -d "$WORKTREE" ]; then
  echo "Error: worktree does not exist: $WORKTREE" >&2
  exit 1
fi

if [ -f "$PROMPT_INPUT" ]; then
  PROMPT_TEXT="$(cat "$PROMPT_INPUT")"
else
  PROMPT_TEXT="$PROMPT_INPUT"
fi

TS="$(date -u +%Y%m%dT%H%M%SZ)"
OUT_JSON="${SESSION_DIR}/${BOT_ID}_${MODE}_${TS}.json"

CLAUDE_ARGS=(
  -p "$PROMPT_TEXT"
  --model "$DEFAULT_MODEL"
  --effort "$DEFAULT_EFFORT"
  --output-format json
  --thinking-display summarized   # keep readable thoughts in the transcript (scripts/watch-workers.py prints them)
  --permission-mode acceptEdits
  --allowedTools "Read,Edit,Write,Glob,Grep,Bash"
  --add-dir "$MAIN_REPO"
)

case "$MODE" in
  resume)
    if [ ! -f "$SESSION_FILE" ]; then
      echo "Error: no saved session_id at $SESSION_FILE — run 'fresh' first" >&2
      exit 1
    fi
    PREV_SID="$(tr -d '[:space:]' < "$SESSION_FILE")"
    if [ -z "$PREV_SID" ]; then
      echo "Error: empty session_id in $SESSION_FILE" >&2
      exit 1
    fi
    CLAUDE_ARGS+=(--resume "$PREV_SID")
    ;;
  fresh|start)
    # Archive previous session_id if present, then start a clean session
    if [ -f "$SESSION_FILE" ]; then
      cp -f "$SESSION_FILE" "${SESSION_DIR}/${BOT_ID}.prev_session_id"
    fi
    # Choose the id ourselves so the transcript can be followed while the worker runs
    NEW_SID="$(cat /proc/sys/kernel/random/uuid)"
    echo "$NEW_SID" > "$SESSION_FILE"
    CLAUDE_ARGS+=(--session-id "$NEW_SID")
    ;;
  *)
    echo "Error: mode must be 'fresh', 'start', or 'resume', got '$MODE'" >&2
    exit 1
    ;;
esac

# Append any extra caller overrides (e.g. --max-budget-usd, --model, --effort)
CLAUDE_ARGS+=("$@")

echo "=== Running Claude Code ($BOT_ID: model=$DEFAULT_MODEL effort=$DEFAULT_EFFORT mode=$MODE) ===" >&2
echo "Worktree: $WORKTREE" >&2
echo "Output log: $OUT_JSON" >&2

(
  cd "$WORKTREE"
  "$CLAUDE_BIN" "${CLAUDE_ARGS[@]}" > "$OUT_JSON"
)

# Parse session_id, cost, error status, and final result summary
python3 - "$OUT_JSON" "$SESSION_FILE" <<'PYEOF'
import json, sys

out_path, sid_path = sys.argv[1], sys.argv[2]
with open(out_path) as f:
    data = json.load(f)

sid = data.get("session_id") or ""
if sid:
    with open(sid_path, "w") as sf:
        sf.write(sid + "\n")

is_err = data.get("is_error", False)
cost = data.get("total_cost_usd", data.get("cost"))
dur_ms = data.get("duration_ms")
turns = data.get("num_turns")
result = data.get("result", "")

print(f"session_id: {sid}")
print(f"is_error:   {is_err}")
if turns is not None:
    print(f"num_turns:  {turns}")
if dur_ms is not None:
    print(f"duration:   {dur_ms/1000.0:.1f}s")
if cost is not None:
    print(f"cost_usd:   {cost}")
print("--- RESULT ---")
print(result)
if is_err:
    sys.exit(2)
PYEOF
