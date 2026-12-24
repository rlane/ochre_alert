#!/usr/bin/env bash
# Deterministic Phases 4–6 runner for an Ochre Alert AI evolution round:
#   1. Phase 4: Strict per-folder ownership & genome.json audit, checkout 4 bots,
#               fair-play + gene-extreme tests, integration commit.
#   2. Phase 5: Genetic constant evolution (`scripts/evolve-round.sh <round>`).
#   3. Phase 6: Official unseen-seed 1v1 + 2v2 tournaments (`--suite round:<round+1>`),
#               0-drop / APM verification, combined `round_<round>.md`, and `current_leaders.env`.
#
# Usage:
#   scripts/finish-round.sh <round> --prep-head <rev> \
#     --carbon <rev> --neon <rev> --opus <rev> --sonnet <rev> \
#     [--preset standard|long|overnight] [--skip-evolve] [--no-commit]
#
# Example:
#   scripts/finish-round.sh 12 --prep-head abc1234 \
#     --carbon c111111 --neon n222222 --opus o333333 --sonnet s444444

set -euo pipefail

usage() {
  sed -n '10,12p' "$0" | sed 's/^# //' >&2
  exit 1
}

[ "$#" -ge 1 ] || usage
[[ "$1" =~ ^[0-9]+$ ]] || usage
ROUND="$1"
shift

PREP_HEAD=""
C_REV=""
N_REV=""
O_REV=""
S_REV=""
PRESET="standard"
SKIP_EVOLVE=0
COMMIT=1

while [ "$#" -gt 0 ]; do
  case "$1" in
    --prep-head) PREP_HEAD="${2:?missing --prep-head}"; shift 2 ;;
    --carbon)    C_REV="${2:?missing --carbon}"; shift 2 ;;
    --neon)      N_REV="${2:?missing --neon}"; shift 2 ;;
    --opus)      O_REV="${2:?missing --opus}"; shift 2 ;;
    --sonnet)    S_REV="${2:?missing --sonnet}"; shift 2 ;;
    --preset)    PRESET="${2:?missing --preset}"; shift 2 ;;
    --skip-evolve) SKIP_EVOLVE=1; shift ;;
    --no-commit)   COMMIT=0; shift ;;
    *) echo "Unknown arg: $1" >&2; usage ;;
  esac
done

for var in PREP_HEAD C_REV N_REV O_REV S_REV; do
  if [ -z "${!var}" ]; then
    echo "Error: missing required argument for $var" >&2
    usage
  fi
done

cd "$(dirname "${BASH_SOURCE[0]}")/.."
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_INCREMENTAL=0

FEATURES="bot_neon_high,bot_carbon_med,bot_opus_med,bot_sonnet_high,hof_anchors"
SUITE="round:$((ROUND + 1))"

echo "=== [Phase 4] Ownership, genome.json & NOTES.md Audit (Round ${ROUND}) ==="
for pair in "carbon_med:$C_REV" "neon_high:$N_REV" "opus_med:$O_REV" "sonnet_high:$S_REV"; do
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
    if [ "$nlines" -gt 60 ]; then
      echo "  WARNING: ${bot}/NOTES.md exceeds 60 lines (${nlines})" >&2
    fi
  fi
  git diff --stat "$PREP_HEAD".."$rev"
done

echo "=== [Phase 4] Checking out 4 competitor folders ==="
for pair in "carbon_med:$C_REV" "neon_high:$N_REV" "opus_med:$O_REV" "sonnet_high:$S_REV"; do
  bot="${pair%%:*}"
  rev="${pair##*:}"
  git checkout "$rev" -- "crates/rts-ai/src/competitors/${bot}"
done

echo "=== [Phase 4] Running fair-play, APM & gene tests (0 warnings check) ==="
TEST_LOG="$(mktemp)"
trap 'rm -f "$TEST_LOG"' EXIT
cargo test -p rts-ai --profile arena --no-default-features --features "$FEATURES" competitor 2>&1 | tee "$TEST_LOG"
if grep -q '^warning:' "$TEST_LOG"; then
  echo "ERROR: compiler warnings detected in rts-ai!" >&2
  exit 1
fi

if [ "$COMMIT" -eq 1 ]; then
  git add crates/rts-ai/src/competitors/{carbon_med,neon_high,opus_med,sonnet_high}
  if ! git diff --cached --quiet; then
    git commit -m "rts-ai: integrate all 4 model Round ${ROUND} submissions (carbon_med, neon_high, opus_med, sonnet_high)"
  else
    echo "Note: no competitor diff to commit."
  fi
fi

if [ "$SKIP_EVOLVE" -eq 0 ]; then
  echo "=== [Phase 5] Genetic Constant Evolution (Round ${ROUND}, preset=${PRESET}) ==="
  EVOLVE_ARGS=(--preset "$PRESET")
  [ "$COMMIT" -eq 0 ] && EVOLVE_ARGS+=(--no-commit)
  scripts/evolve-round.sh "$ROUND" "${EVOLVE_ARGS[@]}"
else
  echo "=== [Phase 5] Skipped (--skip-evolve) ==="
fi

echo "=== [Phase 6] Building rts-arena & Running Official Round ${ROUND} 1v1 + 2v2 (${SUITE}) ==="
cargo build -p rts-arena --profile arena --no-default-features --features "$FEATURES"

target/arena/rts-arena tournament --round "$ROUND" --mode 1v1 --suite "$SUITE" \
  --md-out "ai_arena/tournaments/round_${ROUND}_1v1.md" \
  --json-out "ai_arena/tournaments/round_${ROUND}_1v1.json"

target/arena/rts-arena tournament --round "$ROUND" --mode 2v2 --suite "$SUITE" \
  --md-out "ai_arena/tournaments/round_${ROUND}_2v2.md" \
  --json-out "ai_arena/tournaments/round_${ROUND}_2v2.json"

echo "=== [Phase 6] Verifying 0 drops & Writing round_${ROUND}.md + current_leaders.env ==="
python3 - "$ROUND" "$SUITE" <<'PYEOF'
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

active_rows = [r for r in rows if not r[2].startswith("hof_")]
winner = active_rows[0]
runner_up = active_rows[1]

# Summarize evolution reports if present
evo_dir = f"ai_arena/evolution/round_{round_n}"
evo_bits = []
if os.path.isdir(evo_dir):
    for p in sorted(glob.glob(f"{evo_dir}/*.txt")):
        first = open(p).readline().strip()
        if first:
            evo_bits.append(first)
evo_line = f"- **Genetic Evolution:** `{evo_dir}/`" + (
    f" ({len([b for b in evo_bits if 'ACCEPTED' in b])}/{len(evo_bits)} accepted)" if evo_bits else ""
)

lines = [
    f"# Competitive Model League — Round {round_n} Combined Summary (`80 APM`, `suite={suite}`)",
    "",
    f"Official Round {round_n} evaluated all 4 active competitors + dual Hall-of-Fame anchors (`{hof_prev1}` frozen at **`1900.0` Elo**, plus `{hof_prev2}`) after genetic constant evolution across **240 unseen-seed games**:",
    f"- **1v1 (`120` games):** [round_{round_n}_1v1.md](round_{round_n}_1v1.md) (`--mode 1v1 --suite {suite}`)",
    f"- **2v2 (`120` games, single bot type per team):** [round_{round_n}_2v2.md](round_{round_n}_2v2.md) (`--mode 2v2 --suite {suite}`)",
    evo_line,
    "",
    "## Combined 1v1 + 2v2 Standings (Sorted by Mean Score%)",
    "",
    "| Overall | Competitor | Mean Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO | Peak APM | Drops |",
    "| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |",
]

for idx, (ms, me, name, rk1, d1, rk2, d2, papm, drops) in enumerate(rows, 1):
    is_hof = name.startswith("hof_")
    if name == hof_prev1:
        disp = f"`{name}` *(R{round_n - 1} #1 anchor)*"
    elif name == hof_prev2:
        disp = f"`{name}` *(R{round_n - 2} #1 HoF)*"
    else:
        disp = f"**`{name}`**"
    ov = f"**#{idx}**" if not is_hof else f"#{idx}"
    ms_s = f"**{ms*100:.1f}%**" if not is_hof else f"{ms*100:.1f}%"
    me_s = f"**{me:.1f}**" if not is_hof else f"{me:.1f}"
    r1_s = f"#{rk1} / {d1['elo']:.1f} / {d1['avg_score']*100:.1f}%"
    r2_s = f"#{rk2} / {d2['elo']:.1f} / {d2['avg_score']*100:.1f}%"
    w1_s = f"{d1['wins']}-{d1['losses']}-{d1['timeouts']}"
    w2_s = f"{d2['wins']}-{d2['losses']}-{d2['timeouts']}"
    lines.append(f"| {ov} | {disp} | {ms_s} | {me_s} | {r1_s} | {r2_s} | {w1_s} | {w2_s} | {papm:.1f} | {drops} |")

prev1_short = hof_prev1.split("_", 2)[-1]
lines += [
    "",
    f"> **Round {round_n} Overall Champion:** **`{winner[2]}`** (`{winner[0]*100:.1f}%` Mean Score, `{winner[1]:.1f}` Mean Elo). For Round {round_n + 1}, the dual Hall-of-Fame rotates to **`hof:prev1` = R{round_n} `{winner[2]}` (`1900.0` Elo anchor)** and **`hof:prev2` = R{round_n - 1} `{prev1_short}`**.",
    "",
]

out_md = f"ai_arena/tournaments/round_{round_n}.md"
with open(out_md, "w") as f:
    f.write("\n".join(lines))

with open("ai_arena/current_leaders.env", "w") as f:
    f.write(
        f"# Updated by scripts/finish-round.sh after Official Round {round_n} 1v1 + 2v2 Tournaments (suite={suite}, 80 APM).\n"
        f"# Used by `scripts/arena-worker.sh <bot_id> check` and `check2v2`.\n"
        f"CURRENT_ROUND={round_n}\n"
        f"TOP1=bot:{winner[2]}\n"
        f"TOP2=bot:{runner_up[2]}\n"
        f"MAX_EVALS=8\n"
    )

print("\n".join(lines[7:]))
PYEOF

echo ""
echo "=== Round ${ROUND} Phases 4–6 Complete ==="
echo "Next (Phase 7): update BotProfile in crates/rts-ai/src/lib.rs + DESIGN.md Section 7,"
echo "regenerate goldens (UPDATE_GOLDEN=1 cargo test -p rts-ai --test client_catalog && --test golden),"
echo "commit, and sync worktrees."
