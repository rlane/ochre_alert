#!/usr/bin/env bash
# One-command driver for an Ochre Alert AI evolution round (no orchestrating agent needed).
#
#   scripts/run-round.sh <N> [--from <phase>] [--only <phase>] [--preset standard|long|overnight]
#                        [--evolve|--skip-evolve] [--no-commit] [--goal <name>]
#                        [--prep-head <rev> --carbon <rev> --neon <rev> --helium <rev> --opus <rev> --sonnet <rev>]   # manual override
#
# --goal plans gives every worker the task in scripts/round-templates/goal_plans.md instead of the usual priorities,
# with more time and games. State remembers the goal.
# --goal meta briefs every worker on which styles win now (goal_meta.md); limits are the usual ones.
#
# Phases (in order):  prep  launch  collect  audit  evolve  tournament  catalog
#   prep        quota snapshot; headless Claude Opus rotates the dual Hall of Fame, writes round_<N>_brief.md and the
#               5 worker prompts (templates: scripts/round-templates/prep.md); commit; reset the 5 worker worktrees.
#   launch      start the 5 competitors detached (Gemini via agy -p, Claude via claude -p), one per worktree.
#   collect     wait for all 5 (timeouts), printing each worker's status/steps/output tokens/evals every
#               ROUND_STATUS_INTERVAL seconds (default 60) and its thoughts as they appear;
#               as soon as a worker exits without a commit, or with uncommitted edits, nudge it once (resume) while
#               the others go on; then auto-commit stray edits inside its own folder,
#               record each bot's submission rev (bot with nothing keeps its old code).
#   audit       ownership + genome.json audit, check out the 5 folders, fair-play/APM/gene tests (0 warnings), commit.
#   evolve      scripts/evolve-round.sh <N> (genetic constant tuning).
#   tournament  official unseen-seed 1v1 + 2v2 (round:<N+1>), 0-drop/APM checks, games of every plan (round_fast:<N+1>),
#               league scores (scripts/score-round.py) -> round_<N>.md, round_<N>_plans.md, current_leaders.env,
#               and COMMITS the tournament result files.
#   catalog     headless Opus updates BotProfile/DESIGN.md/aiCatalog.ts/goldens (scripts/round-templates/catalog.md),
#               tests, commit, sync worktrees, quota report -> ai_arena/rounds/round_<N>/summary.md.
# State (prep head + the 4 submission revs) lives in ai_arena/rounds/round_<N>/state.env, so `--from <phase>` resumes
# after a crash. Launch detached for a full round:
#   setsid nohup scripts/run-round.sh 13 > /tmp/round13.log 2>&1 < /dev/null &

set -euo pipefail
usage() { sed -n '3,7p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 1; }
[ "$#" -ge 1 ] && [[ "$1" =~ ^[0-9]+$ ]] || usage
ROUND="$1"; shift

PHASES=(prep launch collect audit evolve tournament catalog)
FROM=prep; ONLY=""; PRESET="standard"; SKIP_EVOLVE="${SKIP_EVOLVE:-1}"; COMMIT=1; GOAL=""
PREP_HEAD=""; C_REV=""; N_REV=""; H_REV=""; O_REV=""; S_REV=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --from) FROM="${2:?}"; shift 2 ;;  --only) ONLY="${2:?}"; shift 2 ;;
    --preset) PRESET="${2:?}"; shift 2 ;;
    --evolve) SKIP_EVOLVE=0; shift ;;  --skip-evolve) SKIP_EVOLVE=1; shift ;;  --no-commit) COMMIT=0; shift ;;
    --goal) GOAL="${2:?}"; shift 2 ;;
    --prep-head) PREP_HEAD="${2:?}"; shift 2 ;;  --carbon) C_REV="${2:?}"; shift 2 ;;
    --neon) N_REV="${2:?}"; shift 2 ;;  --helium) H_REV="${2:?}"; shift 2 ;;
    --opus) O_REV="${2:?}"; shift 2 ;;  --sonnet) S_REV="${2:?}"; shift 2 ;;
    *) echo "Unknown arg: $1" >&2; usage ;;
  esac
done

cd "$(dirname "${BASH_SOURCE[0]}")/.."
MAIN_REPO="$PWD"
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
export CARGO_INCREMENTAL=0
FEATURES="bot_neon_high,bot_carbon_med,bot_helium_high,bot_opus_med,bot_sonnet_high,hof_anchors,exploiters"
SUITE="round:$((ROUND + 1))"
RDIR="ai_arena/rounds/round_${ROUND}"; mkdir -p "$RDIR"
STATE="$RDIR/state.env"
CLI_GOAL="$GOAL"; CLI_PREP="$PREP_HEAD"; CLI_C="$C_REV"; CLI_N="$N_REV"; CLI_H="$H_REV"; CLI_O="$O_REV"; CLI_S="$S_REV"
[ -f "$STATE" ] && source "$STATE"
GOAL="${CLI_GOAL:-$GOAL}"; PREP_HEAD="${CLI_PREP:-$PREP_HEAD}"; C_REV="${CLI_C:-$C_REV}"; N_REV="${CLI_N:-$N_REV}"; H_REV="${CLI_H:-$H_REV}"; O_REV="${CLI_O:-$O_REV}"; S_REV="${CLI_S:-$S_REV}"
save_state() { printf 'GOAL=%s\nPREP_HEAD=%s\nC_REV=%s\nN_REV=%s\nH_REV=%s\nO_REV=%s\nS_REV=%s\n' "$GOAL" "$PREP_HEAD" "$C_REV" "$N_REV" "$H_REV" "$O_REV" "$S_REV" > "$STATE"; }
deadline_after() { # deadline_after <timeout>: when a run that starts now will be stopped, in Unix seconds
  local n="${1%[smhd]}" unit=1
  [[ "$n" =~ ^[0-9]+$ ]] || { echo "ERROR: unsupported timeout '$1' (expected e.g. 35m)" >&2; return 1; }
  case "$1" in *m) unit=60 ;; *h) unit=3600 ;; *d) unit=86400 ;; esac
  echo $(( $(date +%s) + 10#$n * unit ))
}
log() { echo "=== [$(date +%H:%M:%S)] $* ==="; }

# bot -> worktree / launcher / prompt
declare -A WT=( [carbon_med]="${CARBON_WORKTREE:-${MAIN_REPO}-wt-carbon-med}" [neon_high]="${NEON_WORKTREE:-${MAIN_REPO}-wt-neon-high}"
                [helium_high]="${HELIUM_WORKTREE:-${MAIN_REPO}-wt-helium-high}"
                [opus_med]="${OPUS_WORKTREE:-${MAIN_REPO}-wt-opus-med}" [sonnet_high]="${SONNET_WORKTREE:-${MAIN_REPO}-wt-sonnet-high}" )
declare -A LAUNCHER=( [carbon_med]=run-gemini-worker.sh [neon_high]=run-gemini-worker.sh [helium_high]=run-gemini-worker.sh [opus_med]=run-claude-worker.sh [sonnet_high]=run-claude-worker.sh )
BOTS=(carbon_med neon_high helium_high opus_med sonnet_high)
declare -A MODEL=( [carbon_med]="Gemini Carbon Medium" [neon_high]="Gemini Neon High" [helium_high]="Gemini Helium High" [opus_med]="Claude Opus Medium" [sonnet_high]="Claude Sonnet High" )
if [ "${ROUND_STUB_WORKERS:-0}" = "1" ]; then   # test mode: no-op workers
  for b in "${BOTS[@]}"; do LAUNCHER[$b]=stub-worker.sh; done
fi
GOAL_FILE=""
if [ -n "$GOAL" ]; then
  GOAL_FILE="scripts/round-templates/goal_${GOAL}.md"
  [ -f "$GOAL_FILE" ] || { echo "Unknown goal '$GOAL' (no $GOAL_FILE)" >&2; exit 1; }
fi
if [ "$GOAL" = plans ]; then   # building two plans takes longer than a usual round
  export ARENA_MAX_GAMES="${ARENA_MAX_GAMES:-1024}" ARENA_FINAL_CHECKS="${ARENA_FINAL_CHECKS:-3}"
  export GEMINI_TIMEOUT="${GEMINI_TIMEOUT:-90m}" WORKER_TIMEOUT="${WORKER_TIMEOUT:-100m}"
fi
WORKER_TIMEOUT="${WORKER_TIMEOUT:-35m}"   # of the first run; scripts/arena-worker.sh tells the workers how much is left
NUDGE_TIMEOUT="${NUDGE_TIMEOUT:-20m}"

render() { # render <template> <out>: fill {{PLACEHOLDERS}}
  sed -e "s|{{N}}|$ROUND|g" -e "s|{{NM2}}|$((ROUND-2))|g" -e "s|{{NM1}}|$((ROUND-1))|g" -e "s|{{NP1}}|$((ROUND+1))|g" \
      -e "s|{{PREV1_BOT}}|${PREV1_BOT:-}|g" -e "s|{{PREV1_COMMIT}}|${PREV1_COMMIT:-}|g" \
      -e "s|{{RDIR}}|$MAIN_REPO/$RDIR|g" -e "s|{{REPO}}|$MAIN_REPO|g" \
      -e "s|{{GOAL_NOTE}}|${GOAL_FILE:+**This round has a special goal: read \`$GOAL_FILE\` first. Explain it in the brief, and make every priority about it.**}|g" "$1" > "$2"
}
run_opus() { # run_opus <prompt_file> <out_json>
  if [ "${ROUND_STUB_WORKERS:-0}" = "1" ]; then
    printf '{"carbon_med":"stub","neon_high":"stub","helium_high":"stub","opus_med":"stub","sonnet_high":"stub"}' > "$RDIR/priorities.json"
    [ -e "ai_arena/reports/round_${ROUND}_brief.md" ] || echo "stub brief" > "ai_arena/reports/round_${ROUND}_brief.md"
    return
  fi
  claude -p "$(cat "$1")" --model opus --effort medium --output-format json --permission-mode acceptEdits \
    --allowedTools "Read,Edit,Write,Glob,Grep,Bash" --add-dir "$MAIN_REPO" > "$2"
}

phase_prep() {
  log "[prep] quota snapshot + Opus prep (Hall of Fame rotation, brief, worker prompts)"
  [ -z "$(git status --short | grep -v -E '^\?\? (TODO.md|old-bugs/|scripts/deploy-server.sh|ai_arena/rounds/)')" ] \
    || { echo "ERROR: working tree has uncommitted tracked/untracked changes; commit or stash first" >&2; exit 1; }
  scripts/agy-quota.sh snap "$ROUND" before > /dev/null || echo "warning: agy usage failed"
  source ai_arena/current_leaders.env
  PREV1_BOT="${TOP1#bot:}"; PREV1_COMMIT="${HOF_COMMIT:-$(git log -1 --format=%h -- "crates/rts-ai/src/competitors/${PREV1_BOT}")}"   # last commit that touched the winner (its evolved tournament version); HOF_COMMIT overrides it if there were later changes
  scripts/rotate-hof.py "$ROUND" "$PREV1_BOT" "$PREV1_COMMIT"
  sed -i "s/^CURRENT_ROUND=.*/CURRENT_ROUND=${ROUND}/" ai_arena/current_leaders.env
  log "[prep] verifying rotated Hall of Fame (0 warnings)"
  cargo test -p rts-arena --profile arena --features hof_anchors 2>&1 | tee "$RDIR/prep_test.log" | grep -E "^test result|FAILED" || true
  cargo test -p rts-ai --profile arena --no-default-features --features "$FEATURES" competitor 2>&1 | tee -a "$RDIR/prep_test.log" | grep -E "^test result|FAILED" || true
  if grep -q -E "FAILED|^warning:|^error" "$RDIR/prep_test.log"; then echo "ERROR: Hall-of-Fame rotation failed verification (see $RDIR/prep_test.log)" >&2; exit 1; fi
  render scripts/round-templates/prep.md "$RDIR/prep_prompt.md"
  run_opus "$RDIR/prep_prompt.md" "$RDIR/prep_out.json"
  [ -s "$RDIR/priorities.json" ] || { echo "ERROR: Opus did not write $RDIR/priorities.json" >&2; exit 1; }
  [ -s "ai_arena/reports/round_${ROUND}_brief.md" ] || { echo "ERROR: Opus did not write the Round ${ROUND} brief" >&2; exit 1; }
  for bot in "${BOTS[@]}"; do
    python3 - "$bot" "${MODEL[$bot]}" "$RDIR" "$ROUND" "$GOAL_FILE" <<'PYEOF'
import json, sys
bot, model, rdir, n, goal_file = sys.argv[1:6]; n = int(n)
goal = open(goal_file).read() if goal_file else ""
prio = json.load(open(f"{rdir}/priorities.json"))[bot]
t = open("scripts/round-templates/worker.md").read()
for k, v in {"{{GOAL}}": goal, "{{BOT}}": bot, "{{MODEL}}": model, "{{PRIORITY}}": prio, "{{N}}": str(n), "{{NM1}}": str(n-1), "{{NP1}}": str(n+1)}.items():
    t = t.replace(k, v)
open(f"{rdir}/{bot.split('_')[0]}_prompt.md", "w").write(t)
PYEOF
  done
  git add ai_arena/current_leaders.env "ai_arena/reports/round_${ROUND}_brief.md" crates/rts-ai/src/hof_prev1 crates/rts-ai/src/hof_prev2 \
    crates/rts-arena/src docs scripts
  git commit -m "arena: rotate dual HoF and publish Round ${ROUND} brief"
  PREP_HEAD="$(git rev-parse HEAD)"; save_state
  rm -f /tmp/rts_arena_budget_r"${ROUND}"_*
  for bot in "${BOTS[@]}"; do
    if [ -d "${WT[$bot]}" ]; then git -C "${WT[$bot]}" reset -q --hard "$PREP_HEAD"; fi   # missing worktrees are created at HEAD by the launchers
  done
}

phase_launch() {
  [ -n "$PREP_HEAD" ] || { echo "ERROR: no PREP_HEAD (run prep first)" >&2; exit 1; }
  log "[launch] starting ${#BOTS[@]} competitors (limit: $WORKER_TIMEOUT)"
  local deadline; deadline="$(deadline_after "$WORKER_TIMEOUT")"
  for bot in "${BOTS[@]}"; do
    short="${bot%%_*}"
    STUB_WORKTREE="${WT[$bot]}" ARENA_ROUND="$ROUND" ARENA_PREP_HEAD="$PREP_HEAD" ARENA_DEADLINE_EPOCH="$deadline" setsid nohup timeout "$WORKER_TIMEOUT" scripts/${LAUNCHER[$bot]} fresh "$bot" "$RDIR/${short}_prompt.md" \
      > "$RDIR/${bot}.log" 2>&1 < /dev/null &
    echo $! > "$RDIR/${bot}.pid"
    # worktrees created by the launcher on first use start at HEAD (== PREP_HEAD)
  done
}

wait_pid() { local pid="$1"; while kill -0 "$pid" 2>/dev/null; do sleep 5; done; }
finish_worker() { # finish_worker <bot>: wait for its first run, then nudge it once if it left work undone
  local bot="$1" wt="${WT[$1]}" folder="crates/rts-ai/src/competitors/$1" deadline nudge_pid
  [ ! -f "$RDIR/${bot}.pid" ] || wait_pid "$(cat "$RDIR/${bot}.pid")"
  [ -d "$wt" ] || return 0
  kill -0 $$ 2>/dev/null || return 0   # the driver was stopped in the meantime
  # First let the worker finish by itself: edits that were cut off may be untested
  if [ "$(git -C "$wt" rev-parse HEAD)" = "$PREP_HEAD" ] || [ -n "$(git -C "$wt" status --porcelain -- "$folder")" ]; then
    echo "NUDGE: $bot has no commit or uncommitted edits; resuming once"
    deadline="$(deadline_after "$NUDGE_TIMEOUT")"
    STUB_WORKTREE="$wt" ARENA_ROUND="$ROUND" ARENA_PREP_HEAD="$PREP_HEAD" ARENA_DEADLINE_EPOCH="$deadline" timeout "$NUDGE_TIMEOUT" scripts/${LAUNCHER[$bot]} resume "$bot" \
      "You have uncommitted work or no commit yet, and your time is up. Do not start new experiments. Within 15 minutes: run test (0 warnings) and your free final-check if you still have it, revert whatever made the bot worse, update NOTES.md, then git commit your work inside your worktree and reply with the commit hash." \
      > "$RDIR/${bot}.nudge.log" 2>&1 < /dev/null &
    nudge_pid=$!; echo "$nudge_pid" > "$RDIR/${bot}.nudge.pid"
    wait "$nudge_pid" || echo "WARN: nudge for $bot failed"
  fi
}

phase_collect() {
  [ -n "$PREP_HEAD" ] || { echo "ERROR: no PREP_HEAD" >&2; exit 1; }
  log "[collect] waiting for workers"
  local watch=()
  for bot in "${BOTS[@]}"; do
    rm -f "$RDIR/${bot}.nudge.pid"   # from an earlier attempt to collect
    finish_worker "$bot" &
    echo $! > "$RDIR/${bot}.finish.pid"; watch+=("$bot=$RDIR/${bot}")
  done
  scripts/watch-workers.py "$ROUND" "${watch[@]}" || echo "WARN: worker progress display failed; waiting without it"
  for bot in "${BOTS[@]}"; do wait "$(cat "$RDIR/${bot}.finish.pid")" || echo "WARN: could not finish $bot properly"; done
  for bot in "${BOTS[@]}"; do
    wt="${WT[$bot]}"; folder="crates/rts-ai/src/competitors/$bot"
    [ -d "$wt" ] || { echo "WARN: no worktree for $bot; keeping old code"; continue; }
    if [ -n "$(git -C "$wt" status --porcelain -- "$folder")" ]; then
      echo "AUTOCOMMIT: stray edits for $bot inside $folder"
      git -C "$wt" add "$folder" && git -C "$wt" commit -qm "rts-ai(${bot}): round ${ROUND} submission (coordinator auto-commit)"
    fi
    rev="$(git -C "$wt" rev-parse HEAD)"
    [ "$rev" != "$PREP_HEAD" ] || echo "WARN: $bot submitted nothing; it keeps its previous code"
    case "$bot" in carbon_med) C_REV="$rev";; neon_high) N_REV="$rev";; helium_high) H_REV="$rev";; opus_med) O_REV="$rev";; sonnet_high) S_REV="$rev";; esac
  done
  save_state; echo "revs: carbon=$C_REV neon=$N_REV helium=$H_REV opus=$O_REV sonnet=$S_REV"
}

phase_audit() {
  for var in PREP_HEAD C_REV N_REV H_REV O_REV S_REV; do [ -n "${!var}" ] || { echo "ERROR: missing $var (run collect or pass flags)" >&2; exit 1; }; done
  save_state
echo "=== [audit] Ownership, genome.json & NOTES.md Audit (Round ${ROUND}) ==="
for pair in "carbon_med:$C_REV" "neon_high:$N_REV" "helium_high:$H_REV" "opus_med:$O_REV" "sonnet_high:$S_REV"; do
  bot="${pair%%:*}"
  rev="${pair##*:}"
  echo "--- Auditing ${bot} @ ${rev} ---"
  bad="$(git diff --name-only "$PREP_HEAD".."$rev" | grep -v "^crates/rts-ai/src/competitors/${bot}/" || true)"
  if [ -n "$bad" ]; then
    echo "ERROR: OWNERSHIP VIOLATION (${bot}):" >&2
    echo "$bad" >&2
    exit 1
  fi

  gpath="crates/rts-ai/src/competitors/${bot}/genome.json"
  if git diff --name-only "$PREP_HEAD".."$rev" | grep -qx "$gpath"; then
    if git cat-file -e "${PREP_HEAD}:${gpath}" 2>/dev/null; then
      echo "ERROR: ${bot} hand-edited existing ${gpath}!" >&2
      exit 1
    else
      # Newly added genome.json must contain empty genes map
      python3 -c '
import json, sys
d = json.loads(sys.stdin.read())
assert d.get("round", 0) == 0 and d.get("genes") == {}, f"Unexpected initial genome.json: {d}"
' < <(git show "${rev}:${gpath}")
    fi
  fi

  npath="crates/rts-ai/src/competitors/${bot}/NOTES.md"
  if git cat-file -e "${rev}:${npath}" 2>/dev/null; then
    nlines="$(git show "${rev}:${npath}" | wc -l)"
    echo "  NOTES.md: ${nlines} lines"
    if [ "$nlines" -gt 100 ]; then
      echo "  WARNING: ${bot}/NOTES.md exceeds 100 lines (${nlines})" >&2
    fi
  fi
  git diff --stat "$PREP_HEAD".."$rev"
done

echo "=== [audit] Checking out 5 competitor folders ==="
for pair in "carbon_med:$C_REV" "neon_high:$N_REV" "helium_high:$H_REV" "opus_med:$O_REV" "sonnet_high:$S_REV"; do
  bot="${pair%%:*}"
  rev="${pair##*:}"
  git rm -rqf -- "crates/rts-ai/src/competitors/${bot}"   # checkout alone would keep files that the bot deleted
  git checkout "$rev" -- "crates/rts-ai/src/competitors/${bot}"
done

echo "=== [audit] Running fair-play, APM & gene tests (0 warnings check) ==="
TEST_LOG="$(mktemp)"
trap 'rm -f "$TEST_LOG"' EXIT
cargo test -p rts-ai --profile arena --no-default-features --features "$FEATURES" competitor 2>&1 | tee "$TEST_LOG"
if grep -q '^warning:' "$TEST_LOG"; then
  echo "ERROR: compiler warnings detected in rts-ai!" >&2
  exit 1
fi

if [ "$COMMIT" -eq 1 ]; then
  git add crates/rts-ai/src/competitors/{carbon_med,neon_high,helium_high,opus_med,sonnet_high}
  if ! git diff --cached --quiet; then
    git commit -m "rts-ai: integrate all 5 model Round ${ROUND} submissions (carbon_med, neon_high, helium_high, opus_med, sonnet_high)"
  else
    echo "Note: no competitor diff to commit."
  fi
fi

}

phase_evolve() {
if [ "$SKIP_EVOLVE" -eq 0 ]; then
  echo "=== [evolve] Genetic Constant Evolution (Round ${ROUND}, preset=${PRESET}) ==="
  EVOLVE_ARGS=(--preset "$PRESET")
  [ "$COMMIT" -eq 0 ] && EVOLVE_ARGS+=(--no-commit)
  scripts/evolve-round.sh "$ROUND" "${EVOLVE_ARGS[@]}"
else
  echo "=== [evolve] Skipped (--skip-evolve) ==="
fi

}

phase_tournament() {
echo "=== [tournament] Building rts-arena & Running Official Round ${ROUND} 1v1 + 2v2 (${SUITE}) ==="
cargo build -p rts-arena --profile arena --no-default-features --features "$FEATURES"

MAX_MINS="${MAX_MINS:-25}"
"${CARGO_TARGET_DIR:-target}/arena/rts-arena" tournament --round "$ROUND" --mode 1v1 --suite "$SUITE" --max-mins "$MAX_MINS" \
  --md-out "ai_arena/tournaments/round_${ROUND}_1v1.md" \
  --json-out "ai_arena/tournaments/round_${ROUND}_1v1.json"

"${CARGO_TARGET_DIR:-target}/arena/rts-arena" tournament --round "$ROUND" --mode 2v2 --suite "$SUITE" --max-mins "$MAX_MINS" \
  --md-out "ai_arena/tournaments/round_${ROUND}_2v2.md" \
  --json-out "ai_arena/tournaments/round_${ROUND}_2v2.json"

echo "=== [tournament] Playing every plan (round_fast:$((ROUND + 1)), 1v1 + 2v2) ==="
for bot in "${BOTS[@]}"; do
  opponents="hof:prev1,hof:prev2,hof:boss,exp:flanker,exp:ambush"
  for other in "${BOTS[@]}"; do [ "$other" = "$bot" ] || opponents="bot:$other,$opponents"; done
  "${CARGO_TARGET_DIR:-target}/arena/rts-arena" plans --a "bot:$bot" --opponents "$opponents" --mode both \
    --suite "round_fast:$((ROUND + 1))" --json-out "$RDIR/plans_${bot}.json" | tee "$RDIR/plans_${bot}.txt"
done
scripts/score-round.py "$ROUND"

echo "=== [tournament] Verifying 0 drops & Writing round_${ROUND}.md + current_leaders.env ==="
python3 - "$ROUND" "$SUITE" "$SKIP_EVOLVE" <<'PYEOF'
import glob, json, os, re, sys

round_n = int(sys.argv[1])
suite = sys.argv[2]

with open(f"ai_arena/tournaments/round_{round_n}_1v1.json") as f:
    r1 = json.load(f)
with open(f"ai_arena/tournaments/round_{round_n}_2v2.json") as f:
    r2 = json.load(f)

s1 = {x["name"]: (i + 1, x) for i, x in enumerate(r1["standings"])}
s2 = {x["name"]: (i + 1, x) for i, x in enumerate(r2["standings"])}

# Detect anchor (highest hof_r<K>_*) and prev2
hof_names = sorted(
    [n for n in s1 if n.startswith("hof_r")],
    key=lambda n: int(re.match(r"hof_r(\d+)_", n).group(1)),
    reverse=True,
)
hof_prev1 = hof_names[0] if len(hof_names) >= 1 else "hof_prev1"
hof_prev2 = hof_names[1] if len(hof_names) >= 2 else "hof_prev2"

rows = []
for name in s1:
    rk1, d1 = s1[name]
    rk2, d2 = s2[name]
    mean_score = (d1["avg_score"] + d2["avg_score"]) / 2.0
    mean_elo = (d1["elo"] + d2["elo"]) / 2.0
    peak_apm = max(d1["peak_apm"], d2["peak_apm"])
    drops = d1["arena_drops"] + d2["arena_drops"]
    assert drops == 0, f"APM drops detected for {name}: {drops}"
    assert peak_apm <= 80.01, f"Peak APM exceeded 80 for {name}: {peak_apm}"
    rows.append((mean_score, mean_elo, name, rk1, d1, rk2, d2, peak_apm, drops))

rows.sort(key=lambda x: (-x[0], -x[1]))

active_rows = [r for r in rows if not r[2].startswith(("hof_", "exp_"))]

def map_control(n):
    """Averages of the league bots per mode, so that a loss of map control shows up."""
    out = []
    for mode in ("1v1", "2v2"):
        try:
            with open(f"ai_arena/tournaments/round_{n}_{mode}.json") as f:
                bots = [x for x in json.load(f)["standings"] if not x["name"].startswith(("hof_", "exp_"))]
        except FileNotFoundError:
            continue
        def mean(key, fmt):
            have = [x[key] for x in bots if key in x]
            return format(sum(have) / len(have), fmt) if have else "n/a"
        timeouts = 100 * sum(x["timeouts"] for x in bots) / sum(x["games"] for x in bots)
        out.append(
            f"| {n} | {mode} | {timeouts:.0f}% | {mean('avg_derricks_captured', '.1f')} "
            f"| {mean('avg_derrick_bonus_cr', '.0f')} cr | {mean('avg_derrick_held_secs', '.0f')} s "
            f"| {mean('avg_territory_presence', '.0f')} cr |"
        )
    return out


# The league score also counts how good and how different the plans of a bot are.
league = json.load(open(f"ai_arena/tournaments/round_{round_n}_plans.json"))
by_name = {r[2]: r for r in active_rows}
winner, runner_up = (by_name[b] for b in league["ranking"][:2])

# Summarize evolution reports if present
evo_dir = f"ai_arena/evolution/round_{round_n}"
evo_bits = []
if sys.argv[3] == "0" and os.path.isdir(evo_dir):
    for p in sorted(glob.glob(f"{evo_dir}/*.txt")):
        first = open(p).readline().strip()
        if first:
            evo_bits.append(first)
evo_line = (
    f"- **Genetic Evolution:** `{evo_dir}/` ({len([b for b in evo_bits if 'ACCEPTED' in b])}/{len(evo_bits)} accepted)"
    if evo_bits
    else "- **Genetic Evolution:** skipped (temporarily disabled)"
)

games_1v1 = sum(m["games"] for m in r1["pairwise"])
games_2v2 = sum(m["games"] for m in r2["pairwise"])
boss_note = ", plus `hof_boss` (`hof:prev1` with +20% base income)" if "hof_boss" in s1 else ""
exp_present = [n for n in ("exp_flanker", "exp_ambush") if n in s1]
exp_note = (
    f", plus {', '.join(f'`{n}`' for n in exp_present)} (+10% base income exploiters)"
    if exp_present
    else ""
)
evo_clause = "after genetic constant evolution " if evo_bits else "(evolution paused) "
lines = [
    f"# Competitive Model League — Round {round_n} Combined Summary (`80 APM`, `suite={suite}`)",
    "",
    f"Official Round {round_n} evaluated all {len(active_rows)} active competitors + dual Hall-of-Fame anchors (`{hof_prev1}` frozen at **`1900.0` Elo**, plus `{hof_prev2}`{boss_note}{exp_note}) {evo_clause}across **{games_1v1 + games_2v2} unseen-seed games**:",
    f"- **1v1 (`{games_1v1}` games):** [round_{round_n}_1v1.md](round_{round_n}_1v1.md) (`--mode 1v1 --suite {suite}`)",
    f"- **2v2 (`{games_2v2}` games, single bot type per team):** [round_{round_n}_2v2.md](round_{round_n}_2v2.md) (`--mode 2v2 --suite {suite}`)",
    evo_line,
    "",
    f"## League Standings (tournament score and worst plan, see [round_{round_n}_plans.md](round_{round_n}_plans.md))",
    "",
    "| Rank | Competitor | League score | Tournament score | Worst plan | Different plans |",
    "| :---: | :--- | :---: | :---: | :--- | :---: |",
    *(
        f"| **#{i}** | **`{b}`** | **{x['league']:.1f}** | {x['strength']:.1f} | `{x['worst']}` | {x['different']} |"
        for i, b in enumerate(league["ranking"], 1)
        for x in [league["bots"][b]]
    ),
    "",
    "## Combined 1v1 + 2v2 Standings (Sorted by Mean Score%)",
    "",
    "A win scores 100%. A timeout scores up to 25% for the side ahead and 0 for the other. Elo counts decided games only.",
    "",
    "| Overall | Competitor | Mean Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO | Peak APM | Drops |",
    "| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |",
]

for idx, (ms, me, name, rk1, d1, rk2, d2, papm, drops) in enumerate(rows, 1):
    is_special = name.startswith(("hof_", "exp_"))
    if name == hof_prev1:
        disp = f"`{name}` *(R{round_n - 1} #1 anchor)*"
    elif name == hof_prev2:
        prev2_round = re.match(r"hof_r(\d+)_", hof_prev2).group(1)   # not always N-2: repeat winners keep hof:prev2
        disp = f"`{name}` *(R{prev2_round} #1 HoF)*"
    elif name == "hof_boss":
        disp = f"`{name}` *(R{round_n - 1} #1 +20% income boss)*"
    elif name in ("exp_flanker", "exp_ambush"):
        disp = f"`{name}` *(+10% income exploiter)*"
    else:
        disp = f"**`{name}`**"
    ov = f"**#{idx}**" if not is_special else f"#{idx}"
    ms_s = f"**{ms*100:.1f}%**" if not is_special else f"{ms*100:.1f}%"
    me_s = f"**{me:.1f}**" if not is_special else f"{me:.1f}"
    r1_s = f"#{rk1} / {d1['elo']:.1f} / {d1['avg_score']*100:.1f}%"
    r2_s = f"#{rk2} / {d2['elo']:.1f} / {d2['avg_score']*100:.1f}%"
    w1_s = f"{d1['wins']}-{d1['losses']}-{d1['timeouts']}"
    w2_s = f"{d2['wins']}-{d2['losses']}-{d2['timeouts']}"
    lines.append(f"| {ov} | {disp} | {ms_s} | {me_s} | {r1_s} | {r2_s} | {w1_s} | {w2_s} | {papm:.1f} | {drops} |")

prev1_short = hof_prev1.split("_", 2)[-1]
winner_short = winner[2].split("_")[0]
next_prev2 = f"`{hof_prev2}` *(kept for distinct bot lines)*" if winner_short == prev1_short else f"R{round_n - 1} `{prev1_short}`"
lines += [
    "",
    f"> **Round {round_n} Overall Champion:** **`{winner[2]}`** (League score `{league['bots'][winner[2]]['league']:.1f}`, `{winner[0]*100:.1f}%` Mean Score, `{winner[1]:.1f}` Mean Elo). For Round {round_n + 1}, the dual Hall-of-Fame rotates to **`hof:prev1` = R{round_n} `{winner[2]}` (`1900.0` Elo anchor)** and **`hof:prev2` = {next_prev2}**.",
    "",
    "## Map Control and Timeouts (League Bots, per Team and Match)",
    "",
    "| Round | Mode | Timeouts | Derrick captures | Derrick income | Derrick hold time | Army forward of home |",
    "| :---: | :---: | :---: | :---: | :---: | :---: | :---: |",
    *map_control(round_n - 1),
    *map_control(round_n),
    "",
]

out_md = f"ai_arena/tournaments/round_{round_n}.md"
with open(out_md, "w") as f:
    f.write("\n".join(lines))

with open("ai_arena/current_leaders.env", "w") as f:
    f.write(
        f"# Updated by scripts/run-round.sh after Official Round {round_n} 1v1 + 2v2 Tournaments (suite={suite}, 80 APM).\n"
        f"# Used by `scripts/arena-worker.sh <bot_id> check` and `check2v2`.\n"
        f"CURRENT_ROUND={round_n}\n"
        f"TOP1=bot:{winner[2]}\n"
        f"TOP2=bot:{runner_up[2]}\n"
        f"MAX_EVALS=8\n"
        f"MAX_GAMES=512\n"
    )

print("\n".join(lines[7:]))
PYEOF

  if [ "$COMMIT" -eq 1 ]; then
    git add ai_arena/tournaments/round_${ROUND}.md ai_arena/tournaments/round_${ROUND}_1v1.md ai_arena/tournaments/round_${ROUND}_1v1.json \
      ai_arena/tournaments/round_${ROUND}_2v2.md ai_arena/tournaments/round_${ROUND}_2v2.json \
      ai_arena/tournaments/round_${ROUND}_plans.md ai_arena/tournaments/round_${ROUND}_plans.json ai_arena/current_leaders.env
    git commit -m "rts-arena: record Official Round ${ROUND} 1v1 + 2v2 tournament results" || true
  fi
}

phase_catalog() {
  log "[catalog] Opus catalog/golden update"
  render scripts/round-templates/catalog.md "$RDIR/catalog_prompt.md"
  run_opus "$RDIR/catalog_prompt.md" "$RDIR/catalog_out.json"
  [ -s "$RDIR/styles.json" ] || echo "WARN: Opus did not write $RDIR/styles.json; keeping old playstyle text"
  scripts/update-catalog.py "$ROUND"
  cargo test -p rts-ai -p rts-server --test client_catalog --test golden --test view_golden 2>&1 | tee "$RDIR/catalog_test.log" | grep -E "^test result|FAILED" || true
  ! grep -q FAILED "$RDIR/catalog_test.log" || { echo "ERROR: catalog/golden tests failed" >&2; exit 1; }
  scripts/agy-quota.sh snap "$ROUND" after > /dev/null || echo "warning: agy usage failed"
  { echo "# Round ${ROUND} run summary"; echo; sed -n '/^## League/,$p' "ai_arena/tournaments/round_${ROUND}.md"
    echo; echo "## Quota used"; scripts/agy-quota.sh report "$ROUND" || true; } > "$RDIR/summary.md"
  if [ "$COMMIT" -eq 1 ]; then
    for path in DESIGN.md ai_arena/current_leaders.env crates/rts-ai/src/lib.rs crates/rts-ai/tests/golden crates/rts-server/tests/golden web/src/bridge/generated/aiCatalog.ts \
                "ai_arena/evolution/round_${ROUND}" ai_arena/quota/round_${ROUND}_before.txt ai_arena/quota/round_${ROUND}_after.txt; do
      [ -e "$path" ] && git add "$path"   # skip paths that do not exist (e.g. no evolution with --skip-evolve)
    done
    git commit -m "rts-arena: update catalog/goldens for Round ${ROUND} results" || true
    HEADREV="$(git rev-parse HEAD)"
    for bot in "${BOTS[@]}"; do [ -d "${WT[$bot]}" ] && git -C "${WT[$bot]}" reset -q --hard "$HEADREV" || true; done
    git status --short | grep -E '^\?\? ai_arena/(tournaments|evolution|quota)' && echo "WARN: untracked round files remain" || true
  fi
  log "Round ${ROUND} complete — see $RDIR/summary.md"
}

# ---- dispatcher ----
run_phase() { "phase_$1"; }
if [ -n "$ONLY" ]; then run_phase "$ONLY"; exit 0; fi
started=0
for p in "${PHASES[@]}"; do [ "$p" = "$FROM" ] && started=1; [ "$started" -eq 1 ] && run_phase "$p"; done
[ "$started" -eq 1 ] || { echo "Unknown phase '$FROM'" >&2; usage; }
