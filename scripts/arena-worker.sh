#!/usr/bin/env bash
# Collision-free, 4-core-aware, feature-gated build/test/eval/trace/check wrapper for competing AI agents.
#
# Key optimizations:
#   1. Auto-enables ONLY the Cargo feature(s) needed (`bot_<bot_id>`, any opponent competitor
#      referenced in args, and `hof_anchors` for `check`/`check2v2` or when `hof:prev1` /
#      `hof:prev2` is referenced).
#   2. Serializes builds and `rts-arena` runs through a global compute queue lock so a
#      single `rts-arena` or `cargo build` uses ALL available CPU cores (e.g. 4 cores)
#      without oversubscription, keeping evals fast (~8-20s) and avoiding KV-cache expiry.
#   3. Touches active competitor sources and snapshots a private binary `/tmp/rts-arena-<bot_id>`
#      to prevent cross-worktree shared `CARGO_TARGET_DIR` collisions.
#   4. Provides `trace` (1-game chronological event/snapshot debugger; FREE),
#      `ab` (paired same-seed A/B comparison vs a git ref with paired SE & z-score; caches baseline
#      snapshots across iterations), `final-check` (1 free reserved paired regression gate per round
#      comparing working tree vs `ARENA_PREP_HEAD`/`HEAD` across 1v1+2v2 against `hof:prev1`, `hof:prev2`
#      and `exp:ambush`), `check` (1v1 smoke gate),
#      and `check2v2` (2v2 smoke gate). The 80 APM hard cap applies to every bot.
#   5. Optional per-round game-based eval budget when `ARENA_ROUND=<N>` is exported
#      (defaults to `ARENA_MAX_GAMES=512` = e.g. 32x 16g `screen`, 16x 32g `check`, or 8x 64g `mini`).
#   6. Prints the time left when `ARENA_DEADLINE_EPOCH=<unix seconds>` is exported (scripts/run-round.sh does),
#      and starts no new `plans`/`ab`/`check`/`check2v2`/`eval` in the last 3 minutes.
#
# Usage:
#   scripts/arena-worker.sh <bot_id> test
#   scripts/arena-worker.sh <bot_id> build [--with bot1,bot2]
#   scripts/arena-worker.sh <bot_id> trace [rts-arena trace args...]
#   scripts/arena-worker.sh <bot_id> drill [--b <opp>] [--scenario all|opening_speed|tank_concave|urban_skirmish]  (FREE)
#   scripts/arena-worker.sh <bot_id> plans [--opponents <s1,s2>] [--mode 1v1|2v2|both] [--suite screen|check|mini]
#   scripts/arena-worker.sh <bot_id> ab [--ref <git-ref>] [--suite screen|check|mini] [--mode 1v1|2v2|both] [--opponents <s1,s2>] [--plan <name>]
#   scripts/arena-worker.sh <bot_id> final-check [--ref <git-ref>]  (1 reserved free gate/round, or $ARENA_FINAL_CHECKS)
#   scripts/arena-worker.sh <bot_id> check [--suite screen|check|mini]
#   scripts/arena-worker.sh <bot_id> check2v2 [--suite screen|check|mini]
#   (test audits strict FoW + 80 APM: <= 80 cmds/60s, <= 6/1s)
#   scripts/arena-worker.sh <bot_id> eval [rts-arena eval args...]
#   scripts/arena-worker.sh <bot_id> league [rts-arena league args...]
#   (constants are tuned between rounds by scripts/evolve-round.sh, not by workers)
#
# Examples:
#   scripts/arena-worker.sh opus_med trace --a bot:opus_med --b bot:sonnet_high --seed 101 --interval 60
#   scripts/arena-worker.sh carbon_med check
#   scripts/arena-worker.sh carbon_med eval --a bot:carbon_med --b hof:prev2 --mode 2v2 --suite check
#   scripts/arena-worker.sh opus_med eval --a bot:opus_med --b bot:carbon_med --mode 1v1 --suite mini
#   scripts/arena-worker.sh opus_med eval --a bot:opus_med --b exp:flanker --mode 1v1 --suite mini
#   scripts/arena-worker.sh opus_med eval --a bot:opus_med --b hof:boss --mode 1v1 --suite mini
#   scripts/arena-worker.sh opus_med trace --a bot:opus_med --b exp:ambush --seed 101 --interval 120

set -euo pipefail

if [ "$#" -lt 2 ]; then
  echo "Usage: $0 <bot_id> <test|build|trace|drill|plans|ab|final-check|check|check2v2|eval|league> [args...]" >&2
  exit 1
fi

BOT_ID="${1//-/_}"
ACTION="$2"
shift 2

export PATH="$HOME/.cargo/bin:$PATH"
NPROC="$(nproc 2>/dev/null || echo 4)"
MAIN_REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SHARED_TARGET="${MAIN_REPO}/target"
export CARGO_TARGET_DIR="$SHARED_TARGET"
export CARGO_BUILD_JOBS="$NPROC"
export CARGO_INCREMENTAL=0
export RAYON_NUM_THREADS="$NPROC"

COMPUTE_LOCK="/tmp/rts_arena_compute.lock"
PRIVATE_BIN="/tmp/rts-arena-${BOT_ID}"

# Load current league leaders & default eval/game budget if available
TOP1="bot:opus_med"
TOP2="bot:sonnet_high"
DEFAULT_MAX_EVALS="8"
DEFAULT_MAX_GAMES="512"
if [ -f "ai_arena/current_leaders.env" ]; then
  # shellcheck disable=SC1091
  source "ai_arena/current_leaders.env"
  DEFAULT_MAX_EVALS="${MAX_EVALS:-8}"
  DEFAULT_MAX_GAMES="${MAX_GAMES:-$((DEFAULT_MAX_EVALS * 64))}"
elif [ -f "${MAIN_REPO}/ai_arena/current_leaders.env" ]; then
  # shellcheck disable=SC1091
  source "${MAIN_REPO}/ai_arena/current_leaders.env"
  DEFAULT_MAX_EVALS="${MAX_EVALS:-8}"
  DEFAULT_MAX_GAMES="${MAX_GAMES:-$((DEFAULT_MAX_EVALS * 64))}"
fi

ALL_BOTS=(neon_high carbon_med helium_high hydrogen_high opus_med sonnet_high)

COMP_DIR="crates/rts-ai/src/competitors/${BOT_ID}"
if [ ! -d "$COMP_DIR" ]; then
  echo "Error: run from your worktree root (missing $COMP_DIR)" >&2
  exit 1
fi

# Auto-detect all competitor bots & optional HoF anchors needed by this invocation
declare -A NEEDED_BOTS
NEEDED_BOTS["$BOT_ID"]=1
NEED_HOF=0
NEED_EXPLOITERS=0

CHECK_SUITE="check"
# Three different bots. The league leader would not be one: it is hof:prev1 at the start of a round.
FINAL_OPPONENTS="hof:prev1,hof:prev2,exp:ambush"
CHECK_RIVAL="$TOP1"
if [ "$CHECK_RIVAL" = "bot:${BOT_ID}" ]; then
  CHECK_RIVAL="$TOP2"
fi

scan_token_for_features() {
  local tok="${1//-/_}"
  for known in "${ALL_BOTS[@]}"; do
    if [[ "$tok" == *"$known"* ]]; then
      NEEDED_BOTS["$known"]=1
    fi
  done
  if [[ "$tok" == *"hof:"* || "$tok" == *"hof_prev"* || "$tok" == *"hof_r"* ]]; then
    NEED_HOF=1
  fi
  if [[ "$tok" == *"exp:"* || "$tok" == *"exploiter:"* || "$tok" == *"exp_"* || "$tok" == *"exploiter_"* ]]; then
    NEED_EXPLOITERS=1
  fi
}

if [ "$ACTION" = "test" ]; then
  scan_token_for_features "$TOP1"
fi

if [ "$ACTION" = "check" ] || [ "$ACTION" = "check2v2" ] || [ "$ACTION" = "plans" ] || [ "$ACTION" = "ab" ]; then
  scan_token_for_features "$CHECK_RIVAL"
  NEED_HOF=1
fi
if [ "$ACTION" = "final-check" ]; then
  NEED_HOF=1
  NEED_EXPLOITERS=1
fi

AB_REF=""
AB_PLAN=""   # empty: every match draws a plan
AB_SUITE="screen"
AB_MODE="1v1"
AB_OPPONENTS="hof:prev1,${CHECK_RIVAL}"
EVAL_SUITE_DETECTED="fast"

EXTRA_ARGS=()
while [ "$#" -gt 0 ]; do
  arg="$1"
  if [ "$ACTION" = "build" ] && [ "$arg" = "--with" ] && [ "$#" -ge 2 ]; then
    IFS=',' read -ra extras <<< "$2"
    for e in "${extras[@]}"; do
      scan_token_for_features "$e"
    done
    shift 2
    continue
  fi
  if { [ "$ACTION" = "check" ] || [ "$ACTION" = "check2v2" ]; } && [ "$arg" = "--suite" ] && [ "$#" -ge 2 ]; then
    CHECK_SUITE="$2"
    shift 2
    continue
  fi
  if { [ "$ACTION" = "ab" ] || [ "$ACTION" = "final-check" ]; } && [ "$arg" = "--ref" ] && [ "$#" -ge 2 ]; then
    AB_REF="$2"
    shift 2
    continue
  fi
  if [ "$ACTION" = "ab" ] && [ "$arg" = "--plan" ] && [ "$#" -ge 2 ]; then
    AB_PLAN="$2"
    shift 2
    continue
  fi
  if { [ "$ACTION" = "ab" ] || [ "$ACTION" = "plans" ]; } && [ "$arg" = "--suite" ] && [ "$#" -ge 2 ]; then
    AB_SUITE="$2"
    shift 2
    continue
  fi
  if { [ "$ACTION" = "ab" ] || [ "$ACTION" = "plans" ]; } && [ "$arg" = "--mode" ] && [ "$#" -ge 2 ]; then
    AB_MODE="$2"
    shift 2
    continue
  fi
  if { [ "$ACTION" = "ab" ] || [ "$ACTION" = "plans" ]; } && [ "$arg" = "--opponents" ] && [ "$#" -ge 2 ]; then
    AB_OPPONENTS="$2"
    IFS=',' read -ra opps <<< "$2"
    for o in "${opps[@]}"; do
      scan_token_for_features "$o"
    done
    shift 2
    continue
  fi
  if [ "$ACTION" = "eval" ] && [ "$arg" = "--suite" ] && [ "$#" -ge 2 ]; then
    EVAL_SUITE_DETECTED="$2"
  fi
  scan_token_for_features "$arg"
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

if [ "$NEED_HOF" -eq 1 ]; then
  if [ -n "$FEATURES_LIST" ]; then
    FEATURES_LIST="${FEATURES_LIST},hof_anchors"
  else
    FEATURES_LIST="hof_anchors"
  fi
fi

if [ "$NEED_EXPLOITERS" -eq 1 ]; then
  if [ -n "$FEATURES_LIST" ]; then
    FEATURES_LIST="${FEATURES_LIST},exploiters"
  else
    FEATURES_LIST="exploiters"
  fi
  TOUCH_DIRS+=("crates/rts-ai/src/exploiters")
fi

suite_game_count() {
  case "$1" in
    screen|quick) echo 16 ;;
    check|smoke) echo 32 ;;
    mini) echo 64 ;;
    fast) echo 128 ;;
    full) echo 256 ;;
    val|validation) echo 192 ;;
    round:*) echo 32 ;;
    round_fast:*) echo 16 ;;
    *) echo 64 ;;
  esac
}

# Optional per-round game-based eval budget gate (enabled when ARENA_ROUND is set;
# trace/test/build are FREE; final-check has 1 reserved free gate per round).
check_and_increment_budget() {
  local est_games="${1:-64}"
  if [ -z "${ARENA_ROUND:-}" ]; then
    return 0
  fi
  local count_file="/tmp/rts_arena_budget_r${ARENA_ROUND}_${BOT_ID}.count"
  local games_file="/tmp/rts_arena_budget_r${ARENA_ROUND}_${BOT_ID}.games"
  local used_evals=0
  local used_games=0
  if [ -f "$count_file" ]; then
    used_evals="$(tr -d '[:space:]' < "$count_file" || echo 0)"
  fi
  if [ -f "$games_file" ]; then
    used_games="$(tr -d '[:space:]' < "$games_file" || echo 0)"
  fi

  if [ "${ARENA_BUDGET_MODE:-games}" = "evals" ]; then
    local max_evals="${ARENA_MAX_EVALS:-$DEFAULT_MAX_EVALS}"
    if [ "$used_evals" -ge "$max_evals" ]; then
      echo "ERROR: [Budget] Round ${ARENA_ROUND} eval limit reached for ${BOT_ID} (${used_evals}/${max_evals})." >&2
      echo "Use \`trace\` (free) or \`final-check\` (reserved gate) before committing." >&2
      exit 3
    fi
  else
    local max_games="${ARENA_MAX_GAMES:-$DEFAULT_MAX_GAMES}"
    if [ $((used_games + est_games)) -gt "$max_games" ]; then
      echo "ERROR: [Budget] Round ${ARENA_ROUND} game budget exceeded for ${BOT_ID} (${used_games}+${est_games} > ${max_games})." >&2
      echo "Try a smaller suite (\`--suite screen\`=16g, \`--suite check\`=32g), \`trace\` (free), or \`final-check\` (1 free gate/round)." >&2
      exit 3
    fi
  fi

  used_evals=$((used_evals + 1))
  used_games=$((used_games + est_games))
  echo "$used_evals" > "$count_file"
  echo "$used_games" > "$games_file"
  echo "[Budget] Round ${ARENA_ROUND} for ${BOT_ID}: games=${used_games}/${ARENA_MAX_GAMES:-$DEFAULT_MAX_GAMES} (+${est_games}), evals=${used_evals} (action=${ACTION})" >&2
}

# Prints the time left before the worker is stopped, and refuses long runs that could not finish.
MIN_SECS_LEFT=180
check_time_left() {
  [ -n "${ARENA_DEADLINE_EPOCH:-}" ] || return 0
  local left=$(( ARENA_DEADLINE_EPOCH - $(date +%s) ))
  [ "$left" -gt 0 ] || left=0
  echo "[Time] $((left / 60))m$((left % 60))s remaining" >&2
  case "$ACTION" in
    plans|ab|check|check2v2|eval)
      if [ "$left" -lt "$MIN_SECS_LEFT" ]; then
        echo "ERROR: [Time] Too late to start \`${ACTION}\`. Run \`test\` now, then \`git commit\` your work." >&2
        exit 4
      fi ;;
  esac
}

# Waits for the compute lock on fd 9. Others may hold it for minutes, so the time is checked again.
lock_compute() {
  flock -n 9 || { flock -x 9; check_time_left; }
}

# The version to compare with: $1 if given, else the start of the round
baseline_ref() {
  if [ -n "$1" ]; then
    echo "$1"
  elif [ -n "${ARENA_PREP_HEAD:-}" ]; then
    echo "$ARENA_PREP_HEAD"
  elif [ -n "$(git status --porcelain -- "$COMP_DIR")" ]; then
    echo "HEAD"
  else
    echo "HEAD~1"
  fi
}

# run_paired_ab_locked <mode> <suite> <opponents> <ref> <plan> <baseline plan> [rts-arena args]
# An empty plan means that every match draws one.
run_paired_ab_locked() {
  local mode="$1"
  local suite="$2"
  local opps="$3"
  local ref="$4"
  local spec="bot:${BOT_ID}${5:+#$5}"
  local base_spec="bot:${BOT_ID}${6:+#$6}"
  local base_plan="${6:+-$6}"
  shift 6

  ref="$(baseline_ref "$ref")"
  local ref_sha
  ref_sha="$(git rev-parse --short "$ref")"
  local opps_key
  opps_key="$(printf '%s' "$opps" | tr ',:' '__' | tr -cd 'a-zA-Z0-9_-')"
  local base_json="/tmp/rts-arena-ab-${BOT_ID}-${ref_sha}-${mode}-${suite}-${opps_key}${base_plan}.json"

  if [ ! -f "$base_json" ]; then
    echo "=== [A/B BASELINE] Building cached baseline for ${base_spec}@${ref_sha} (${mode}, suite=${suite}) ==="
    local tmp_wt="/tmp/rts-arena-ab-wt-${BOT_ID}-$$"
    git worktree add --detach "$tmp_wt" "$ref_sha" >/dev/null
    (
      cd "$tmp_wt"
      touch crates/rts-ai/src/lib.rs crates/rts-ai/src/competitors/mod.rs
      find "crates/rts-ai/src/competitors/${BOT_ID}" -name '*.rs' -exec touch {} +
      cargo build -p rts-arena --profile arena --no-default-features --features "$FEATURES_LIST"
      cp -f "$SHARED_TARGET/arena/rts-arena" "${PRIVATE_BIN}.base"
      chmod +x "${PRIVATE_BIN}.base"
      "${PRIVATE_BIN}.base" ab --a "$base_spec" --opponents "$opps" --mode "$mode" --suite "$suite" \
        --save-snapshot "$base_json"
    )
    local rc=$?
    git worktree remove --force "$tmp_wt" >/dev/null 2>&1 || rm -rf "$tmp_wt"
    rm -f "${PRIVATE_BIN}.base"
    [ "$rc" -eq 0 ] || return "$rc"
  else
    echo "=== [A/B BASELINE] Reusing cached baseline ${base_json} ==="
  fi

  build_private_bin_locked
  "$PRIVATE_BIN" ab --a "$spec" --baseline "$base_json" --opponents "$opps" --mode "$mode" --suite "$suite" "$@"
}

touch_active_sources() {
  for d in "${TOUCH_DIRS[@]}"; do
    if [ -d "$d" ]; then
      find "$d" -name '*.rs' -exec touch {} +
    fi
  done
  touch crates/rts-ai/src/lib.rs crates/rts-ai/src/competitors/mod.rs
  if [ -f "crates/rts-ai/src/common.rs" ]; then
    touch crates/rts-ai/src/common.rs
  fi
}

build_private_bin_locked() {
  touch_active_sources
  cargo build -p rts-arena --profile arena --no-default-features --features "$FEATURES_LIST"
  cp -f "$SHARED_TARGET/arena/rts-arena" "$PRIVATE_BIN"
  chmod +x "$PRIVATE_BIN"
}

check_time_left

case "$ACTION" in
  test)
    (
      lock_compute
      touch_active_sources
      cargo test -p rts-ai --profile arena --no-default-features --features "$FEATURES_LIST" \
        competitor
    ) 9>"$COMPUTE_LOCK"
    ;;
  build)
    (
      lock_compute
      build_private_bin_locked
    ) 9>"$COMPUTE_LOCK"
    echo "Built private binary: $PRIVATE_BIN (features: $FEATURES_LIST, cores: $NPROC)"
    ;;
  trace)
    (
      lock_compute
      build_private_bin_locked
      "$PRIVATE_BIN" trace "${EXTRA_ARGS[@]}"
    ) 9>"$COMPUTE_LOCK"
    ;;
  drill)
    (
      lock_compute
      build_private_bin_locked
      "$PRIVATE_BIN" drill --a "bot:${BOT_ID}" "${EXTRA_ARGS[@]}"
    ) 9>"$COMPUTE_LOCK"
    ;;
  plans)
    # Each plan plays every opponent, so more plans and opponents use up more of the budget.
    IFS=',' read -ra _opps <<< "$AB_OPPONENTS"
    _plans="$(scripts/plan-names.py "$BOT_ID" | wc -l)"
    [ "$_plans" -gt 0 ] || _plans=1
    [ "$AB_MODE" = "both" ] && _plans=$(( _plans * 2 ))
    check_and_increment_budget $(( _plans * ${#_opps[@]} * $(suite_game_count "$AB_SUITE") ))
    (
      lock_compute
      build_private_bin_locked
      "$PRIVATE_BIN" plans --a "bot:${BOT_ID}" --opponents "$AB_OPPONENTS" --mode "$AB_MODE" --suite "$AB_SUITE" "${EXTRA_ARGS[@]}"
    ) 9>"$COMPUTE_LOCK"
    ;;
  ab)
    IFS=',' read -ra _opps <<< "$AB_OPPONENTS"
    _modes=1
    [ "$AB_MODE" = "both" ] && _modes=2
    _games=$(( _modes * ${#_opps[@]} * $(suite_game_count "$AB_SUITE") ))
    check_and_increment_budget "$_games"
    (
      lock_compute
      run_paired_ab_locked "$AB_MODE" "$AB_SUITE" "$AB_OPPONENTS" "$AB_REF" "$AB_PLAN" "$AB_PLAN" "${EXTRA_ARGS[@]}"
    ) 9>"$COMPUTE_LOCK"
    ;;
  final-check)
    if [ -n "${ARENA_ROUND:-}" ]; then
      fc_file="/tmp/rts_arena_budget_r${ARENA_ROUND}_${BOT_ID}.final_check"
      fc_max="${ARENA_FINAL_CHECKS:-1}"
      fc_used=0
      [ ! -f "$fc_file" ] || fc_used="$(tr -d '[:space:]' < "$fc_file")"
      if [ "$fc_used" -ge "$fc_max" ]; then
        echo "ERROR: [Budget] Round ${ARENA_ROUND} reserved final-checks already used for ${BOT_ID} (${fc_max})." >&2
        exit 3
      fi
      echo "$((fc_used + 1))" > "$fc_file"
      echo "[Budget] Round ${ARENA_ROUND} using reserved free final-check $((fc_used + 1))/${fc_max} for ${BOT_ID}" >&2
    fi
    # New plans start out weak and would drag down the average. So when the plans have changed, only
    # the first plan must be as strong as before; the plans gate looks after the others.
    _plan=""
    _base_plan=""
    _now="$(scripts/plan-names.py "$BOT_ID")"
    _before="$(scripts/plan-names.py "$BOT_ID" "$(baseline_ref "$AB_REF")")"
    if [ "$_now" != "$_before" ]; then
      _plan="${_now%%$'\n'*}"
      _base_plan="${_before%%$'\n'*}"
    fi
    (
      lock_compute
      build_private_bin_locked
      echo "=== [FINAL CHECK 1/2] Are the plans of bot:${BOT_ID} different, and strong enough? ==="
      "$PRIVATE_BIN" plans --a "bot:${BOT_ID}" --opponents "$FINAL_OPPONENTS" --mode both --suite screen --gate
      echo "=== [FINAL CHECK 2/2] Is ${_plan:-the whole bot} as strong as before? ==="
      run_paired_ab_locked "both" "screen" "$FINAL_OPPONENTS" "$AB_REF" "$_plan" "$_base_plan" --fail-on-regression "${EXTRA_ARGS[@]}"
    ) 9>"$COMPUTE_LOCK"
    ;;
  check)
    check_and_increment_budget $(( 2 * $(suite_game_count "$CHECK_SUITE") ))
    (
      lock_compute
      build_private_bin_locked
      echo "=== [CHECK 1/2] bot:${BOT_ID} vs hof:prev1 (suite=${CHECK_SUITE}) ==="
      "$PRIVATE_BIN" eval --a "bot:${BOT_ID}" --b hof:prev1 --mode 1v1 --suite "$CHECK_SUITE" "${EXTRA_ARGS[@]}"
      echo ""
      echo "=== [CHECK 2/2] bot:${BOT_ID} vs ${CHECK_RIVAL} (suite=${CHECK_SUITE}) ==="
      "$PRIVATE_BIN" eval --a "bot:${BOT_ID}" --b "$CHECK_RIVAL" --mode 1v1 --suite "$CHECK_SUITE" "${EXTRA_ARGS[@]}"
    ) 9>"$COMPUTE_LOCK"
    ;;
  check2v2)
    check_and_increment_budget $(( 2 * $(suite_game_count "$CHECK_SUITE") ))
    (
      lock_compute
      build_private_bin_locked
      echo "=== [CHECK2V2 1/2] bot:${BOT_ID} vs hof:prev1 (2v2, suite=${CHECK_SUITE}) ==="
      "$PRIVATE_BIN" eval --a "bot:${BOT_ID}" --b hof:prev1 --mode 2v2 --suite "$CHECK_SUITE" "${EXTRA_ARGS[@]}"
      echo ""
      echo "=== [CHECK2V2 2/2] bot:${BOT_ID} vs ${CHECK_RIVAL} (2v2, suite=${CHECK_SUITE}) ==="
      "$PRIVATE_BIN" eval --a "bot:${BOT_ID}" --b "$CHECK_RIVAL" --mode 2v2 --suite "$CHECK_SUITE" "${EXTRA_ARGS[@]}"
    ) 9>"$COMPUTE_LOCK"
    ;;
  eval|league)
    check_and_increment_budget "$(suite_game_count "$EVAL_SUITE_DETECTED")"
    (
      lock_compute
      build_private_bin_locked
      "$PRIVATE_BIN" "$ACTION" "${EXTRA_ARGS[@]}"
    ) 9>"$COMPUTE_LOCK"
    ;;
  *)
    echo "Unknown action '$ACTION'. Expected: test, build, trace, drill, plans, ab, final-check, check, check2v2, eval, or league" >&2
    exit 1
    ;;
esac
