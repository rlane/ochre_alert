# Refactor Task (no strategy changes)

You own ONLY `crates/rts-ai/src/competitors/<your_bot>/`. Do a BEHAVIOR-PRESERVING refactor to cut future agent context cost:
1. Delete dead code (unused fns/branches/consts, disabled experiments, stale comments).
2. Split large files by responsibility so total LOC < 3,000 and every file < 600 LOC (carbon_med/neon_high: `tactics.rs` must be split into cohesive modules).
3. Keep `genes.rs`, `genome.json`, `EvolvableBot` and the public `BotProfile` entrypoint intact; do not change gene values or any decision logic.
4. Add a ~15-line "Module Map" section at the top of `NOTES.md`: one line per file (purpose, key fns, LOC).
Verify: `scripts/arena-worker.sh <bot_id> test` passes with 0 warnings, and a fixed-seed self-play/1v1 run before vs after gives identical results (same seeds, same outcomes). Use `rg -n` and ~100-line slices; batch edits; aim for <= 30 turns. Commit on your branch with message `rts-ai(<bot>): refactor + module map (no behavior change)`; never `git add -A`; do not push. Report the final LOC per file.
