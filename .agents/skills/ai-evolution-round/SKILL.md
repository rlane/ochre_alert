---
name: ai-evolution-round
description: >-
  End-to-end coordinator runbook for executing a competitive Ochre Alert RTS AI
  evolution round: syncing master, rotating the dual Hall of Fame, briefing and
  launching the 4 model-owned competitors in parallel (Gemini via headless `agy -p`, Claude
  via headless Claude Code CLI), auditing and integrating submissions, running
  genetic constant evolution (`scripts/evolve-round.sh`), executing the official
  unseen-seed 1v1 and 2v2 tournaments, and updating bot catalog/golden files.
  Use this skill whenever the user asks to run a new AI evolution round or
  continue the competitive RTS AI self-play league.
---

# Ochre Alert AI Evolution Round Coordinator

Execute a complete competitive AI evolution round (`Round N`) for the 5 active model-owned competitors (`neon_high`, `carbon_med`, `helium_high`, `opus_med`, `sonnet_high`) under strict Fog of War and the hard APM ceiling (`MAX_APM` in `crates/rts-ai/src/apm.rs`, currently **80 APM**, `<= 6` burst/s).

> **Token-efficiency rule:**
> - Run the coordinator session on a **lightweight or alternate-quota model** (e.g., Claude Sonnet 5.5 Medium or Gemini Carbon Low/Medium — NOT Gemini Neon High) so your Antigravity Gemini quota is preserved for the Gemini competitors.
> - Delegate heavy analysis, Hall-of-Fame rotation, round briefing prep, prompt drafting, and post-tournament catalog updates to headless **Claude Opus** (`claude --model opus --effort medium`).
> - **Fully automated path:** `setsid nohup scripts/run-round.sh <N> > /tmp/round<N>.log 2>&1 < /dev/null &` runs the whole round with no orchestrating agent (prep → launch → collect → audit → evolve → tournament → catalog). Resume after a crash with `--from <phase>`; run one phase with `--only <phase>`. Everything below documents what each phase does, for manual runs and debugging.
>
> - **Worker edit & context discipline (measured: output tokens + context re-reads drive Gemini quota):** every worker brief must say (a) make SMALL edits: patch only the changed lines via `Edits` hunks — never re-emit whole functions or files, and no single `edit_file` call over ~8 KB (**exception:** when a bot trails the league leader by `> 150` Elo, the coordinator may authorize a **clean-slate refactor round** for that bot, lifting the 8 KB hunk cap and allowing a fresh module rewrite + gene epoch bump); (b) when context reaches ~200k tokens, compact/summarize and continue (Claude: `/compact`; Gemini workers: write progress to `NOTES.md`, then continue from a short self-summary instead of carrying the whole history); (c) read ~100-line slices, never whole files. Behavior-preserving refactors are done once, not every round.
> - **Quota accounting:** the coordinator runs `scripts/agy-quota.sh snap <N> before` at the start of Phase 1 and `scripts/agy-quota.sh snap <N> after` at the end of Phase 7, then `scripts/agy-quota.sh report <N>` (wraps `agy usage`; the binary is `~/.local/bin/agy`) and includes the Gemini/Claude weekly + 5-hour points used in the final report.

---

## Round Overview

1. **Preflight & Sync** — Check environment/disk, merge latest `master`, determine round `N`.
2. **Prep & Dual-HoF Rotation (Claude Opus)** — Rotate `hof_prev1`/`hof_prev2`, write `round_<N>_brief.md` + launch prompts, commit.
3. **Parallel Competitor Execution** — Launch all 5 bots in fresh sessions (`scripts/run-gemini-worker.sh` / `agy -p` for Gemini, `claude` CLI for Claude).
4. **Audit & Integrate** — Verify strict per-folder ownership, fair-play/APM/gene tests (0 warnings), commit.
5. **Genetic Evolution (optional via `--evolve`)** — Run `scripts/evolve-round.sh <N>` (`1.25 SE` gate, 1v1/2v2 split) to tune declared `genes.rs` constants and commit accepted genomes.
6. **Official 1v1 + 2v2 Tournaments** — Run unseen-seed 1v1 + 2v2 tournaments (`--suite round:<N+1>`, 10-bot pool incl. `hof:boss`, `exp:flanker`, `exp:ambush`), build combined standings.
7. **Catalog, Goldens, Commit & Sync** — Update `BotProfile` / `DESIGN.md` / `aiCatalog.ts` / golden logs, commit, sync worktrees, report.

For prompt templates and exact markdown formats, read [references/brief-and-prompts.md](./references/brief-and-prompts.md).
For known failure modes and worktree/script gotchas, read [references/troubleshooting.md](./references/troubleshooting.md).

---

## Phase 1: Preflight & Sync

0. Snapshot quota: `scripts/agy-quota.sh snap <N> before` (N = new round number; determine N first, step 2).
1. Verify workspace health, tools, and disk space:
   ```bash
   export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
   df -h / && nproc && command -v claude cargo
   git status --short && git log --oneline -n 5
   ```
2. Determine the new round number **`N`**: check the highest `round_<K>.md` in `ai_arena/tournaments/`; then `N = K + 1`.
3. If the user asked to sync `master` (or `git log --oneline HEAD..master` is non-empty), merge `master` cleanly, resolve any conflicts, and inspect merged gameplay/sim/AI commits (`git log --oneline <old_head>..HEAD -- crates/rts-sim crates/rts-ai crates/rts-arena`) so they are summarized in Round `N`'s brief.
4. Check `scripts/arena-worker.sh` and `scripts/run-claude-worker.sh`: if running in a new checkout or conversation, verify `MAIN_REPO` and the two Claude worktree paths exist (see [references/troubleshooting.md](./references/troubleshooting.md#worktree-paths)). Create isolated git worktrees for `opus_med` and `sonnet_high` via `git worktree add` if they do not exist yet.

---

## Phase 2: Rotate Dual Hall of Fame & Prep Round Brief (via Claude Opus)

Delegate Phase 2 to headless **Claude Opus** (`--model opus --effort medium`) using the prompt template in [references/brief-and-prompts.md](./references/brief-and-prompts.md#1-claude-opus-round-prep-prompt). It must perform these steps without committing:

1. **Rotate the Dual Hall of Fame (`hof_prev1` & `hof_prev2`):**
   - `hof_prev1` = **Round `N-1` Overall Winner** (frozen at **`1900.0` Elo** in `crates/rts-arena/src/elo.rs`).
   - `hof_prev2` = **Previous distinct-line winner** (if Round `N-1`'s winner is a *different* bot line than the previous `hof_prev1`, move `hof_prev1` -> `hof_prev2`; if it is the **same** bot line / repeat winner, keep the existing `hof_prev2` so both HoF slots are never occupied by the same bot line). Elo floats.
   - `hof:boss` (`hof_boss`) = **Permanent boss opponent** — always `hof:prev1` with a **`+20%` base passive income multiplier** (`12.0 cr/s` vs `10.0 cr/s`, matching AI difficulty scaling). Automatically plays in every official 1v1/2v2 tournament, `evolve-round.sh`, and `scripts/arena-worker.sh <bot> eval|trace --b hof:boss`. Elo floats (`hof_r<N>_*` remains the `1900.0` anchor).
   - Then snapshot Round `N-1`'s winning competitor folder into `crates/rts-ai/src/hof_prev1/`.
   - Update `id()` / `display_name()` in both `mod.rs` files (e.g., `hof_r10_sonnet` and `hof_r9_neon`), update `BotSpec` labels/aliases in `crates/rts-arena/src/policy.rs`, and ensure `hof_prev1`/`hof_prev2` compile cleanly with any `genes.rs`/`genome.json` intact and zero references to `crate::competitors::*`.
   - `champion_v3` and `baseline_v0` stay retired from official tournaments.
2. **Verify zero warnings & passing tests:**
   ```bash
   CARGO_INCREMENTAL=0 cargo test -p rts-ai --profile arena --no-default-features \
     --features bot_neon_high,bot_carbon_med,bot_helium_high,bot_opus_med,bot_sonnet_high,hof_anchors \
     all_competitors_obey_strict_fow_and_120_apm
   CARGO_INCREMENTAL=0 cargo test -p rts-arena --profile arena
   CARGO_INCREMENTAL=0 cargo test -p rts-arena --profile arena --features hof_anchors
   ```
3. **Write `ai_arena/reports/round_<N>_brief.md`** (strictly behavioral/telemetry — **never** read or spoil competitor `.rs` strategy internals, including the `why` reasons in bot thoughts; the public thought lines and shift counts are fine):
   - **Part 1:** Merged `master` gameplay/sim/AI bugfixes (if any), current `MAX_APM` cap, dual-HoF anchors (`hof:prev1` = `1900.0`, `hof:prev2`), and reminder to declare 6–8 tunable constants in `<bot>/genes.rs` (see `docs/WORKER_PLAYBOOK.md` Section 2b).
   - **Part 2:** Round `N-1` Combined + 1v1 + 2v2 standings, H2H cross-tables, Round `N-1` genetic evolution summaries (`ai_arena/evolution/round_<N-1>/<bot>.txt` when present, highlighting any `"At range limit"` flags), and per-bot behavioral post-mortems.
   - **Part 3:** Round `N` rules (`ARENA_ROUND=<N>`, `512`-game eval budget + 1 reserved free `final-check` paired gate; `drill`/`trace`/`test` FREE; `ab`/`check`/`check2v2` benchmark vs `hof:prev1` + leader; `crate::geo` shared helpers; edit only inside `crates/rts-ai/src/competitors/<bot>/`; never hand-edit `genome.json` — bump `genome_epoch()` to reset evolved values after a rewrite; update `NOTES.md` `<= 100` lines; **must run `final-check` + `test` and `git commit`** in worktree).
4. **Update `ai_arena/current_leaders.env`** (`CURRENT_ROUND=<N>`, `TOP1=bot:<r(N-1)_#1>`, `TOP2=bot:<r(N-1)_#2>`, `MAX_EVALS=8`, `MAX_GAMES=512`).
5. **Write Claude launch prompts** (`r<N>_opus_prompt.md`, `r<N>_sonnet_prompt.md`) to a scratch folder (never pass markdown containing backticks inline in double-quoted bash).

**Commit the prep before launching workers** (stage explicit paths — never `git add -A`, to avoid committing unrelated untracked local files), sync the two Claude worktrees to the new `HEAD`, and clear Round `N` eval counters:
```bash
git add ai_arena/current_leaders.env ai_arena/reports/round_<N>_brief.md \
  crates/rts-ai/src/hof_prev1 crates/rts-ai/src/hof_prev2 \
  crates/rts-arena/src/policy.rs crates/rts-arena/src/elo.rs \
  docs/SIM_MECHANICS.md docs/WORKER_PLAYBOOK.md scripts/
git commit -m "arena: rotate dual HoF and publish Round <N> brief"
NEW_HEAD="$(git rev-parse HEAD)"
git -C "$OPUS_WORKTREE" reset --hard "$NEW_HEAD"
git -C "$SONNET_WORKTREE" reset --hard "$NEW_HEAD"
rm -f /tmp/rts_arena_budget_r<N>_*.count
```

---

## Phase 3: Launch All 5 Competitors in Parallel (Fresh Sessions)

Always launch **fresh sessions** each round (relying on `<bot>/NOTES.md` for continuity) to prevent multi-round context/cache cost bloat.

1. **Gemini competitors via headless `agy -p` (`resume`, JSON `usage` tokens and `conversation_id` supported):**
   ```bash
   setsid nohup scripts/run-gemini-worker.sh fresh carbon_med  "$SCRATCH/r<N>_gemini_carbon_prompt.md" > /tmp/r<N>_carbon.log 2>&1 < /dev/null &
   setsid nohup scripts/run-gemini-worker.sh fresh neon_high   "$SCRATCH/r<N>_gemini_neon_prompt.md"   > /tmp/r<N>_neon.log   2>&1 < /dev/null &
   setsid nohup scripts/run-gemini-worker.sh fresh helium_high "$SCRATCH/r<N>_gemini_helium_prompt.md" > /tmp/r<N>_helium.log 2>&1 < /dev/null &
   ```
   It creates `<repo>-wt-carbon-med` / `<repo>-wt-neon-high` / `<repo>-wt-helium-high` worktrees (override `CARBON_WORKTREE`/`NEON_WORKTREE`/`HELIUM_WORKTREE`; `GEMINI_MODEL`/`GEMINI_EFFORT`/`GEMINI_TIMEOUT=35m`), logs JSON to `ai_arena/gemini_sessions/`, and prints the final message + worktree HEAD. Always detach with `setsid nohup` or the worker dies with your shell. Reset worktrees to the prep commit first (`git -C <wt> reset --hard <HEAD>`). Use `resume` to nudge. Treat the worktree HEAD as the submission commit.
2. **Claude competitors via headless Claude Code CLI:**
   - Launch both in parallel as background commands (`WaitMsBeforeAsync: 500`, `NotificationTimeoutSeconds: 1800`):
     ```bash
     scripts/run-claude-worker.sh fresh opus_med "$SCRATCH/r<N>_opus_prompt.md"
     scripts/run-claude-worker.sh fresh sonnet_high "$SCRATCH/r<N>_sonnet_prompt.md"
     ```
3. **Wait reactively:** End your turn without polling or `sleep`. As each finishes, track progress (4/4).
   - If a worker lags past ~35–40 minutes after the other 3 finish, nudge it with `scripts/run-gemini-worker.sh resume <bot> "Run test, commit, and reply with the hash"` (or the Claude equivalent).
   - If a Claude worker exits cleanly with verified uncommitted edits in its worktree, commit them cleanly in Phase 4.

---

## Automated Driver (`scripts/run-round.sh`)

`scripts/run-round.sh <N>` implements Phases 2–7 end to end; state (prep head + the 4 submission revs) is kept in `ai_arena/rounds/round_<N>/state.env` and worker prompts/logs in the same folder (gitignored). Templates for the two Opus jobs live in `scripts/round-templates/{prep,catalog}.md`. While waiting for workers it prints their thoughts as they appear and, every `ROUND_STATUS_INTERVAL` seconds (default 60), each one's status, steps, output tokens and evals used (`scripts/watch-workers.py`). A worker that exits without a commit is nudged once (`resume`), at once and while the others go on. The driver also auto-commits stray edits inside the worker's own folder, keeps the old code for a bot that submits nothing, **commits the tournament result files**, and writes `ai_arena/rounds/round_<N>/summary.md` with standings and quota used. Mechanical work is done by scripts, not a model: `scripts/rotate-hof.py <N> <winner_bot> <commit>` (dual Hall-of-Fame rotation incl. `policy.rs` and the playbook) and `scripts/update-catalog.py <N>` (`lib.rs` order/Elo, `DESIGN.md` table, `aiCatalog.ts` and goldens from the tournament JSON). Opus only writes prose: the Round brief + `priorities.json` (prep) and `styles.json` taglines (catalog). Test the whole driver cheaply in a separate worktree with no-op workers: `ROUND_STUB_WORKERS=1 scripts/run-round.sh <N> --skip-evolve` (`scripts/stub-worker.sh` exercises the commit, auto-commit and nudge paths; Opus is still called for real). Useful partial runs:
```bash
scripts/run-round.sh <N> --from audit --preset standard      # after workers finished (revs in state.env, or pass --prep-head/--carbon/--neon/--opus/--sonnet)
scripts/run-round.sh <N> --only tournament                    # rerun just the official tournaments
```

Manual reference for each phase (for debugging or partial reruns):

## Phase 4: Ownership Audit, Integration & Fair-Play Tests

1. If either Claude worktree has uncommitted verified edits inside its own folder, commit them there first.
2. Run a strict ownership audit across all 4 commits (`<prep_head>..<rev>`):
   - Every modified file must be inside `crates/rts-ai/src/competitors/<bot_id>/`.
   - Skim any changed `thoughts.rs`: lines stay in persona, and new or removed strategic modes have matching shift tags (see `docs/WORKER_PLAYBOOK.md`, Thoughts).
   - Verify no competitor manually edited `genome.json` (except initial `{ "round": 0, "genes": {} }` when adding `genes.rs` for the first time).
3. Checkout all 4 competitor folders into the main repo, run the fair-play + gene test suite, and commit:
   ```bash
   export PATH="$HOME/.cargo/bin:$PATH"
   export CARGO_INCREMENTAL=0
   for pair in "carbon_med:$C_REV" "neon_high:$N_REV" "helium_high:$H_REV" "opus_med:$O_REV" "sonnet_high:$S_REV"; do
     bot="${pair%%:*}"; rev="${pair##*:}"
     bad="$(git diff --name-only "$PREP_HEAD".."$rev" | grep -v "^crates/rts-ai/src/competitors/${bot}/" || true)"
     [ -z "$bad" ] || { echo "OWNERSHIP VIOLATION ($bot): $bad" >&2; exit 1; }
     git checkout "$rev" -- "crates/rts-ai/src/competitors/${bot}"
   done

   cargo test -p rts-ai --profile arena --no-default-features \
     --features bot_neon_high,bot_carbon_med,bot_helium_high,bot_opus_med,bot_sonnet_high,hof_anchors \
     competitor
   cargo test -p rts-ai --profile arena --no-default-features \
     --features bot_neon_high,bot_carbon_med,bot_helium_high,bot_opus_med,bot_sonnet_high,hof_anchors \
     all_competitors_obey_strict_fow_and_120_apm

   git add crates/rts-ai/src/competitors/{carbon_med,neon_high,helium_high,opus_med,sonnet_high}
   git commit -m "rts-ai: integrate all 5 model Round <N> submissions (carbon_med, neon_high, helium_high, opus_med, sonnet_high)"
   ```
   Confirm **0 compiler warnings** before proceeding.

---

## Phase 5: Genetic Constant Evolution (`scripts/evolve-round.sh`)

Run genetic evolution **after** integrating the 4 submissions and **before** the official tournaments. It uses zero LLM tokens and automatically skips bots without `genes.rs`.

1. *(Optional, first run on a new machine)* Estimate runtime across available cores:
   ```bash
   scripts/bench-evolve.sh --seconds 60 --preset standard
   ```
2. Run the evolution step (choose `--preset standard`, `long`, or `overnight` based on core count and user time budget; default `standard`):
   ```bash
   CARGO_INCREMENTAL=0 scripts/evolve-round.sh <N> --preset standard
   ```
   - Builds a frozen snapshot binary `target/evolve/rts-arena-round-<N>` so all bots evolve against the same opponents (`bot:*` + `hof:prev1,hof:prev2`).
   - Runs all bots with `genes.rs` concurrently across all CPU cores under `/tmp/rts_arena_compute.lock`.
   - Applies a held-out **`1.25 SE`** statistical acceptance gate (reporting both 1v1 and 2v2 splits in `<bot>.txt`), respects `genome_epoch()` invalidation, runs `competitor` fair-play tests (including genes at `0.0` and `1.0`), commits updated `genome.json` + `ai_arena/evolution/round_<N>/`, and prints `ai_arena/evolution/round_<N>/<bot>.txt`.
   - Note: `scripts/run-round.sh` skips evolution by default (`SKIP_EVOLVE=1`); pass `--evolve` to enable it.
   - If interrupted, resume cleanly with `scripts/evolve-round.sh <N> --resume`.
   - Save the short `<bot>.txt` reports to include in Round `N+1`'s brief (and in the final user report).

---

## Phase 6: Official Round `N` 1v1 + 2v2 Tournaments

1. Build `rts-arena` with **only** the 5 active bots + `hof_anchors,exploiters` (excluding inactive `hydrogen_high`):
   ```bash
   export PATH="$HOME/.cargo/bin:$PATH"
   export CARGO_INCREMENTAL=0
   cargo build -p rts-arena --profile arena --no-default-features \
     --features bot_neon_high,bot_carbon_med,bot_helium_high,bot_opus_med,bot_sonnet_high,hof_anchors,exploiters
   ```
2. Run BOTH unseen-seed tournaments on `--suite round:<N+1>` (10-bot field: 5 active + `hof:prev1` + `hof:prev2` + `hof:boss` + `exp:flanker` + `exp:ambush`; always pass distinct `--md-out` and `--json-out` paths!):
   ```bash
   target/arena/rts-arena tournament --round <N> --mode 1v1 --suite round:<N+1> --max-mins 25 \
     --md-out ai_arena/tournaments/round_<N>_1v1.md \
     --json-out ai_arena/tournaments/round_<N>_1v1.json

   target/arena/rts-arena tournament --round <N> --mode 2v2 --suite round:<N+1> --max-mins 25 \
     --md-out ai_arena/tournaments/round_<N>_2v2.md \
     --json-out ai_arena/tournaments/round_<N>_2v2.json
   ```
3. Verify:
   - Header reads ``Anchored at `<hof_prev1_id> = 1900.0` Elo``.
   - Peak APM `<= MAX_APM` and **`0` APM drops** across all 240 games.
4. Write the combined summary `ai_arena/tournaments/round_<N>.md` (50/50 Mean Score% and Mean Elo across 1v1 + 2v2; template in [references/brief-and-prompts.md](./references/brief-and-prompts.md#3-combined-tournament-summary-template)). The highest Mean Score% active competitor is the Round `N` Overall Winner (next round's `hof:prev1`).

---

## Phase 7: Update Catalog, Golden Tests, Commit & Sync

1. Update `ai_arena/current_leaders.env` (`CURRENT_ROUND=<N>`, `TOP1` & `TOP2` from Round `N` combined standings).
2. Update player-facing bot metadata & golden tests (delegate to headless **Claude Opus** if substantial, following `docs/WORKER_PLAYBOOK.md` Section 4):
   - In `crates/rts-ai/src/lib.rs`: set `TOURNAMENT_ROUND = <N>`, reorder `BotProfile::ALL` by combined 1v1 + 2v2 rank (active bots only; first entry is `#[default]`), update `elo()` with each bot's Mean Elo, and rewrite `style()` from Round `N`'s actual behavior.
   - Update the bot table in `DESIGN.md` Section 7.
   - Regenerate and verify catalog + golden bot order tests:
     ```bash
     CARGO_INCREMENTAL=0 UPDATE_GOLDEN=1 cargo test -p rts-ai --test client_catalog
     CARGO_INCREMENTAL=0 UPDATE_GOLDEN=1 cargo test -p rts-ai --test golden
     CARGO_INCREMENTAL=0 cargo test -p rts-ai --test client_catalog --test golden
     ```
3. Commit all Round `N` tournament reports, `current_leaders.env`, catalog/doc updates, and regenerated goldens (`web/src/bridge/generated/aiCatalog.ts`, `crates/rts-ai/tests/golden/*.txt`).
   **Do not forget the tournament result files** — `run-round.sh` commits them in its `tournament` phase; for manual runs stage them explicitly (never `git add -A`) and verify nothing is left untracked:
   ```bash
   git add ai_arena/tournaments/round_<N>.md ai_arena/tournaments/round_<N>_1v1.{md,json} ai_arena/tournaments/round_<N>_2v2.{md,json} \
     ai_arena/evolution/round_<N> ai_arena/quota/round_<N>_*.txt ai_arena/current_leaders.env
   git status --short | grep -v -E '^\?\? (TODO.md|old-bugs/|scripts/deploy-server.sh)'   # must show nothing untracked under ai_arena/
   ```
4. Sync all 4 active worktrees (`git -C <wt> reset --hard <HEAD>`).
5. Present a concise report to the user with:
   - Combined + 1v1 + 2v2 standings table (with clickable `file://` links to reports)
   - Genetic evolution outcomes (`ACCEPTED`/`REJECTED` per bot from `ai_arena/evolution/round_<N>/*.txt`)
   - Key H2H highlights, Claude CLI costs, and commit hashes
   - **Quota used:** run `scripts/agy-quota.sh snap <N> after && scripts/agy-quota.sh report <N>` and paste the table (Gemini vs Claude/GPT, weekly + 5-hour points used). Commit `ai_arena/quota/round_<N>_*.txt`.
   - Confirm the league is paused cleanly before Round `N+1` (unless the user requested multiple rounds).
