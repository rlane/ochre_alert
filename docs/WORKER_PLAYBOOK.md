# Competing AI Worker Playbook (Round 2+)

Follow these operational rules to maximize AI strength per wall-minute and per token.

## 1. Ownership & Fair Play
- Edit **ONLY** inside your assigned folder: `crates/rts-ai/src/competitors/<bot_id>/`.
- You may split your code into clean submodules inside your folder (e.g., `economy.rs`, `combat.rs`, `scouting.rs`) for faster, cleaner edits.
- Never touch `crates/rts-sim`, `crates/rts-arena`, shared `crates/rts-ai/src/*.rs`, or other competitors' folders.
- **Original work only:** Do NOT copy source code from another competitor's directory (`crates/rts-ai/src/competitors/<other>/`). You may draw strategic inspiration from the neutral analysis reports, but all code in your folder must be written by you.
- **No map-generator overfitting:** Do NOT hardcode spawn/Derrick coordinates or formulas from `crates/rts-sim/src/map_features.rs`. Use generic FoW scouting and static-terrain analysis (`obs.terrain`).
- Strict FoW + 120 APM (`<= 120`/60s, `<= 6`/1s) are verified by `scripts/arena-worker.sh <bot_id> test`.

## 2. Fast 4-Core Collision-Free Build & Eval (`scripts/arena-worker.sh`)
Always run builds, tests, and evals from your worktree root via `scripts/arena-worker.sh`:

```bash
WRAPPER="/home/rlane/.gemini/antigravity-cli/worktrees/rts/rts_ai_self_play/scripts/arena-worker.sh"

# Fast single-bot FoW + 120 APM audit (~3-6s):
"$WRAPPER" <bot_id> test

# Fast 4-core 8-game scrimmage vs #1 champion or baseline (~10-20s):
"$WRAPPER" <bot_id> eval --a bot:<bot_id> --b bot:carbon_med --mode 1v1 --suite mini
"$WRAPPER" <bot_id> eval --a bot:<bot_id> --b current --mode 1v1 --suite mini

# Final validation before committing (16 games, ~20-35s):
"$WRAPPER" <bot_id> eval --a bot:<bot_id> --b bot:carbon_med --mode 1v1 --suite fast
```

- **Why use the wrapper?** It auto-enables ONLY the 1–2 Cargo features needed (skipping ~16k LOC of other bots), serializes builds/evals through a global compute lock so each `rts-arena` gets all **4 CPU cores** (preventing 5+ min stalls and KV-cache expirations), and writes a private `/tmp/rts-arena-<bot_id>` binary with zero cross-worktree collisions.
- **Do NOT** run raw `cargo build` / `rts-arena` outside the wrapper.

## 3. Time, Eval & Token Discipline
- **Read shared intel first:**
  - [docs/SIM_MECHANICS.md](SIM_MECHANICS.md) (all unit/building/combat/Oil Derrick stats — no need to grep `rts-sim`).
  - [ai_arena/reports/round_1_analysis/SUMMARY.md](../ai_arena/reports/round_1_analysis/SUMMARY.md) and individual competitor reports (strategies, improvements, weaknesses of all 6 Round 1 bots).
  - [ai_arena/tournaments/round_1.md](../ai_arena/tournaments/round_1.md) (Round 1 Elo cross-table & your worst losses).
- **Local eval budget:** Aim for **<= 6–8 local `rts-arena` runs** and **<= 25–30 minutes** wall time per round. Use `--suite mini` (8 games) for rapid iteration and one `--suite fast` (16 games) confirmation at the end. Leave full multi-bot cross-play to the official round-robin tournament.
- **Targeted edits:** Use small `edit_file` patches rather than full-file `write_file` rewrites.
- **No wasted turns:** Do **not** poll background tasks in a loop, do **not** call `sleep`, and (for Antigravity swarm workers) do **not** call `swarm_wait` to wait for a background command — just end your turn when waiting for a command notification.
- **Finish cleanly:** Run `"$WRAPPER" <bot_id> test`, `git commit` your changes in your worktree, and immediately report your commit hash + summary (`@coordinator` for swarm workers, or concise final output for Claude Code CLI workers).
