# Round Prep Prompt & Report Templates

## 1. Claude Opus Round Prep Prompt

Write this prompt to a scratch file (`$SCRATCH/r<N>_prep_prompt.md`) and invoke:
```bash
claude -p "$(cat "$SCRATCH/r<N>_prep_prompt.md")" \
  --model opus --effort medium --output-format json \
  --permission-mode acceptEdits \
  --allowedTools "Read,Edit,Write,Glob,Grep,Bash" \
  --add-dir "$SCRATCH" > "$SCRATCH/r<N>_prep_out.json"
```

Prompt contents (fill in `<N>`, `<N-1>`, `<N-2>`, `<PREV1_BOT>`, `<PREV1_COMMIT>`, `<PREV2_BOT>`, `<PREV2_COMMIT>`, `<MAX_APM>`, `<MASTER_CHANGES>`):

```markdown
You are the Infrastructure Engineer & Neutral League Analyst preparing **Round <N>** of the Ochre Alert Competitive AI League (5-model field: `neon_high`, `carbon_med`, `helium_high`, `sonnet_high`, `opus_med`).

Complete all tasks cleanly, verify tests pass with 0 warnings, and do NOT git commit (the coordinator will commit).

### Task 1: Rotate Dual Hall of Fame (`hof_prev1` & `hof_prev2`)
- Move `crates/rts-ai/src/hof_prev1/` -> `crates/rts-ai/src/hof_prev2/` (update `id()` to `"hof_r<N-2>_<short>"` and `display_name()` to `"HoF Prev2 (R<N-2> #1 <PREV2_BOT>)"`).
- Snapshot Round <N-1> Overall Winner `<PREV1_BOT>` (from commit `<PREV1_COMMIT>`, including its evolved `genome.json` / `genes.rs` if present) into `crates/rts-ai/src/hof_prev1/` (update `id()` to `"hof_r<N-1>_<short>"` and `display_name()` to `"HoF Prev1 (R<N-1> #1 <PREV1_BOT>)"`).
- Ensure zero references to `crate::competitors::*` inside `hof_prev1`/`hof_prev2`.
- Update `crates/rts-arena/src/policy.rs` (`BotSpec::HofPrev1` / `HofPrev2` labels & aliases) and verify `crates/rts-arena/src/elo.rs` anchors Elo at `1900.0` on `hof_prev1` (`hof_r<N-1>_<short>`).
- Update `docs/SIM_MECHANICS.md` and `docs/WORKER_PLAYBOOK.md` if any sim/map/APM/HoF details changed.

### Task 2: Verify Builds & Tests (0 warnings)
Run:
- `CARGO_INCREMENTAL=0 cargo test -p rts-ai --profile arena --no-default-features --features bot_neon_high,bot_carbon_med,bot_helium_high,bot_opus_med,bot_sonnet_high,hof_anchors all_competitors_obey_strict_fow_and_120_apm`
- `CARGO_INCREMENTAL=0 cargo test -p rts-ai --profile arena --no-default-features --features bot_neon_high,bot_carbon_med,bot_helium_high,bot_opus_med,bot_sonnet_high,hof_anchors competitor`
- `CARGO_INCREMENTAL=0 cargo test -p rts-arena --profile arena`
- `CARGO_INCREMENTAL=0 cargo test -p rts-arena --profile arena --features hof_anchors,exploiters`

### Task 3: Write `ai_arena/reports/round_<N>_brief.md` & Update `ai_arena/current_leaders.env`
Read ONLY `ai_arena/tournaments/round_<N-1>.md`, `round_<N-1>_1v1.md`, `round_<N-1>_2v2.md`, and `ai_arena/evolution/round_<N-1>/*.txt` (if present). Do NOT read competitor `.rs` strategy files — keep analysis strictly behavioral/telemetry-based.
Include:
- **Part 1:** Merged `master` changes (<MASTER_CHANGES>), current `<MAX_APM>` APM cap, new dual-HoF anchors (`hof:prev1` = `hof_r<N-1>_<short>` at `1900.0`, `hof:prev2` = `hof_r<N-2>_<short>`), and reminder to expose 6-8 tunable thresholds in `<bot>/genes.rs` for post-round genetic evolution (`scripts/evolve-round.sh`).
- **Part 2:** Round <N-1> Combined + 1v1 + 2v2 standings, H2H tables, Round <N-1> genetic evolution reports (noting any `"At range limit"` genes), and concise behavioral post-mortems & Round <N> priorities for each of the 5 active bots.
- **Part 3:** Round <N> rules (`ARENA_ROUND=<N>`, **512-game eval budget** + 1 reserved free `final-check` paired gate; `drill`/`trace`/`test` FREE; `ab --suite screen` [16g] for fast paired hypothesis testing; `check`/`check2v2` vs `hof:prev1` + leader; `crate::geo` shared FoW-safe geometry helpers; `exp:rush`/`exp:urban`/`exp:greed`/`exp:gunship` sparring exploiters in addition to tournament `exp:flanker`/`exp:ambush`/`hof:boss`; edit only `crates/rts-ai/src/competitors/<bot>/`; never hand-edit `genome.json` — bump `genome_epoch()` to reset evolved values after a rewrite; update `NOTES.md` <= 100 lines including a compact module/symbol map; keep code modular `< 4,500` lines / `< 750` lines per file (competitors only; exploiters are exempt), NO function over ~120 lines, prune dead branches, and keep the standard `## Module Map` (`- \`file.rs\` — purpose; key fns`, no line counts) at the top of `NOTES.md`; use targeted `rg -n` + ~100-line reads and batched multi-hunk `edit_file` calls; aim for `<= 25-30` turns; make SMALL edits (changed lines only, `edit_file` calls < ~8 KB — unless authorized for a clean-slate refactor round) and compact at ~200k tokens of context; 0 warnings; **must run `final-check` + `test` and `git commit`** in worktree).

Update `ai_arena/current_leaders.env` (`CURRENT_ROUND=<N>`, `TOP1=bot:<r(N-1)_#1>`, `TOP2=bot:<r(N-1)_#2>`, `MAX_EVALS=8`, `MAX_GAMES=512`).

### Task 4: Write Claude Competitor Launch Prompts (<= 28 lines each)
Write `$SCRATCH/r<N>_opus_prompt.md` and `$SCRATCH/r<N>_sonnet_prompt.md`:
- Point to `ai_arena/reports/round_<N>_brief.md`, `docs/SIM_MECHANICS.md`, `docs/WORKER_PLAYBOOK.md`, `crates/rts-ai/src/competitors/<bot>/NOTES.md`, and `ai_arena/evolution/round_<N-1>/<bot>.txt` (if present).
- Specify `ARENA_ROUND=<N>`, the absolute path to `scripts/arena-worker.sh`, `<MAX_APM>` APM, `drill`/`ab`/`check`/`check2v2`/`trace`/`test`/`final-check`, `512`-game eval budget + 1 free `final-check`, `<= 25` min, `genes.rs` / `genome_epoch()` guidance, and **explicitly instruct them to run `final-check` + `test` (0 warnings) and `git commit` inside their worktree before replying with their commit hash**.
```

---

## 2. Gemini Worker Prompt (`agy -p`)

Keep worker prompts concise so workers save tokens by reading `round_<N>_brief.md` directly:

```markdown
You are **Gemini <Model Display>** (`<bot_id>`), competing in **Round <N>** (5-model field: `neon_high`, `carbon_med`, `helium_high`, `sonnet_high`, `opus_med`).

Read first:
1. `ai_arena/reports/round_<N>_brief.md` (game updates, Round <N-1> 1v1 + 2v2 results, evolution reports, and post-mortems)
2. `docs/SIM_MECHANICS.md` & `docs/WORKER_PLAYBOOK.md` (note Section 2b on `genes.rs` tunable constants!)
3. `crates/rts-ai/src/competitors/<bot_id>/NOTES.md`

Rules: Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot_id>/` (update `NOTES.md` <= 100 lines; never hand-edit `genome.json`). Original work only; strict FoW + **<MAX_APM> APM**. Official Round <N> runs genetic evolution (`scripts/evolve-round.sh <N>`) followed by BOTH **1v1** and **2v2** (`--suite round:<N+1>`, anchored at `hof:prev1 = 1900.0`).

Use `ARENA_ROUND=<N>` with `<MAIN_REPO>/scripts/arena-worker.sh` (`drill`, `trace` & `test` FREE; 1 reserved FREE `final-check`; `ab`, `check`, `check2v2`, `eval` share a 512-game budget; target <= 25 min, no polling/`sleep`).

**Context & Turn Efficiency (target <= 25–30 turns):** Use `rg -n` to locate symbols and read only ~100-line slices (never page through multi-thousand-line files). Batch independent reads in parallel and multi-hunk edits into one `edit_file` (`Edits`) call. Use `--interval 120` (or filtered slices) for `trace`. Follow the **Code Structure Rules** at the end of `docs/WORKER_PLAYBOOK.md` (`< 4,500` lines, `< 750`/file, no function over ~120 lines, standard `## Module Map` in `NOTES.md`). **Edit & context discipline:** make SMALL edits — patch only changed lines with `Edits` hunks, never re-emit whole functions/files, keep each `edit_file` call under ~8 KB (unless authorized for a clean-slate refactor round); when your context nears ~200k tokens, compact (Claude: `/compact`) or write progress into `NOTES.md` and continue from a short summary.

Run `final-check` + `test` (0 warnings), `git commit` inside your worktree, and reply with your commit hash + concise summary.
```

---

## 3. Combined Tournament Summary Template (`ai_arena/tournaments/round_<N>.md`)

```markdown
# Competitive Model League — Round <N> Combined Summary (`<MAX_APM> APM`, `suite=round:<N+1>`)

Official Round <N> evaluated all 5 active competitors + dual Hall-of-Fame anchors (`<hof_prev1_id>` frozen at **`1900.0` Elo**, plus `<hof_prev2_id>`) after genetic constant evolution across unseen-seed games:
- **1v1 (`120` games):** [round_<N>_1v1.md](round_<N>_1v1.md) (`--mode 1v1 --suite round:<N+1>`)
- **2v2 (`120` games, single bot type per team):** [round_<N>_2v2.md](round_<N>_2v2.md) (`--mode 2v2 --suite round:<N+1>`)
- **Genetic Evolution:** `ai_arena/evolution/round_<N>/`

## Combined 1v1 + 2v2 Standings (Sorted by Mean Score%)

| Overall | Competitor | Mean Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO | Peak APM | Drops |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | ... | ... | ... | ... | ... | ... | ... | ... | 0 |

> **Round <N> Overall Champion:** **`<winner>`** (`<score>%` Mean Score, `<elo>` Mean Elo). For Round <N+1>, the dual Hall-of-Fame rotates to **`hof:prev1` = R<N> `<winner>` (`1900.0` Elo anchor)** and **`hof:prev2` = R<N-1> `<prev1>`**.
```
