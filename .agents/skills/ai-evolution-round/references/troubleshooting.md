# Troubleshooting & Known Gotchas

## Worktree Paths in Scripts {#worktree-paths}
- `scripts/arena-worker.sh` and `scripts/run-claude-worker.sh` may contain machine/conversation-specific `MAIN_REPO`, `SHARED_TARGET`, or Claude `WORKTREE` paths from an earlier session.
- **Before launching a round in a fresh repo or conversation:**
  1. Check `MAIN_REPO` and `SHARED_TARGET` in `scripts/arena-worker.sh` — they should point to the current repository root and its `target/` directory.
  2. Check `WORKTREE` for `opus_med` and `sonnet_high` in `scripts/run-claude-worker.sh`. If those directories do not exist, create clean detached/branch worktrees:
     ```bash
     git worktree add ../wt-opus-med -b r<N>-opus-med HEAD
     git worktree add ../wt-sonnet-high -b r<N>-sonnet-high HEAD
     ```
     and update `WORKTREE` in `scripts/run-claude-worker.sh` (or pass `--add-dir "$PWD"` when invoking `claude` directly inside each worktree).
  3. Always `git -C <wt> reset --hard <prep_head>` before launching a new round.

## Bash Backtick Expansion in Claude Prompts
- **Never** pass markdown containing backticks inside double-quoted shell strings to `scripts/run-claude-worker.sh` — bash will execute backticked tokens as subshells!
- Always write prompts to a `.md` file using a single-quoted heredoc (`cat > file.md <<'EOF'`) and pass the file path to `scripts/run-claude-worker.sh`.

## Cargo Incremental Cache & Disk Exhaustion
- Across 4+ feature combinations (`bot_<id>` × opponents × `hof_anchors`), incremental Rust artifacts can grow past 2–3 GB and fill small VMs (`os error 28: No space left on device`).
- Always keep `CARGO_INCREMENTAL=0` set in `scripts/arena-worker.sh` and all coordinator `cargo` commands. Periodically check `df -h /` and clear `target/arena/incremental` or `target/debug` if disk drops below ~8 GB free.

## Compute Lock Contention & Stalled Workers
- `scripts/arena-worker.sh`, `scripts/evolve-round.sh`, and `scripts/bench-evolve.sh` share `/tmp/rts_arena_compute.lock` so each build/arena run uses all CPU cores cleanly without oversubscription.
- **Never** run `scripts/evolve-round.sh` while competitor workers are still running — run it strictly after all 4 workers finish and are integrated.
- If a Gemini swarm worker is `state: waiting` with uncommitted files and no running `cargo`/`rts-arena` process (`ps -eo pid,etime,cmd | grep -E "claude|rts-arena|cargo"`), check the tail of its transcript log: if an earlier background task was killed (e.g., after a disk-full interruption), nudge it via `post_message` (`@<worker>`) to re-run cleanly.

## Uncommitted Claude Worktrees
- Occasionally a headless Claude worker finishes its evals and `test` cleanly but forgets `git commit`. Before running the ownership audit, check `git -C "$WORKTREE" status --porcelain` — if all dirty files are inside `crates/rts-ai/src/competitors/<bot_id>/`, commit them in the worker worktree first, then integrate normally.

## `hof_anchors` & Inactive Bots in Tournaments
- Building `rts-arena` with default features includes retired `helium_high` and `hydrogen_high` in `CompetitorId::ENABLED` (and leaves `hof_anchors` off).
- Always build official tournaments with:
  ```bash
  cargo build -p rts-arena --profile arena --no-default-features \
    --features bot_neon_high,bot_carbon_med,bot_opus_med,bot_sonnet_high,hof_anchors
  ```
- Always pass distinct `--md-out` and `--json-out` flags for the `1v1` and `2v2` runs so the second run does not overwrite the first.

## `descriptions_are_from_the_newest_tournament` & Golden Test Failures
- On `master` (post-Round 10), adding `ai_arena/tournaments/round_<N>.md` causes `cargo test -p rts-ai --test client_catalog` (`descriptions_are_from_the_newest_tournament`) to fail until `TOURNAMENT_ROUND`, `BotProfile::ALL`, `elo()`, `style()`, `DESIGN.md` Section 7, and `web/src/bridge/generated/aiCatalog.ts` are updated.
- Changing bot logic or evolving `genome.json` also changes `crates/rts-ai/tests/golden/*.txt`. Always run both:
  ```bash
  UPDATE_GOLDEN=1 cargo test -p rts-ai --test client_catalog
  UPDATE_GOLDEN=1 cargo test -p rts-ai --test golden
  ```
  and verify both pass without `UPDATE_GOLDEN=1` before the final commit.

## Genetic Evolution (`scripts/evolve-round.sh`) Notes
- Bots without `crates/rts-ai/src/competitors/<bot>/genes.rs` are skipped cleanly.
- If a long or overnight evolution run is interrupted, resume with `scripts/evolve-round.sh <N> --resume` (reuses `target/evolve/rts-arena-round-<N>` and checkpoints in `ai_arena/evolution/round_<N>/<bot>.json`).
- Keep `genome.json` strictly machine-managed: workers change defaults/ranges in `genes.rs`, never edit `genome.json` by hand.
