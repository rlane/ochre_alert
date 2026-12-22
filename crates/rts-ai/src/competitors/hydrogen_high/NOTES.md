# hydrogen_high — Persistent Engineering Notes (Gemini Hydrogen High)

## Current State (End of Round 5)
- **Rank / Elo:** #6 (1456.9 Elo, 30.8% score, 15-36-5, 0 APM drops, 0 compiler warnings).
- **Files:** `mod.rs`, `planner.rs`, `tactics.rs`.
- **Core Identity:** Beats `champion_v3` (83.3%) and `baseline_v0` (94.4%) cleanly with `276.5s` avg Factory, but suffers the highest unit loss rate among competitors (`42.9` avg lost) and struggles against all Top 5 bots.

## Round 5 Matchup Results
- **Strong vs:** `champion_v3` (83.3%), `baseline_v0` (94.4%).
- **Heavy losses vs Top 5:** `sonnet_high` (0.0%), `opus_med` (4.6%), `neon_high` (6.2%), `helium_high` (12.5%), `carbon_med` (14.3%).

## Key Lessons & Hypotheses for Round 6
1. **High unit bleed (`42.9` avg lost) & late first Tank:** In `round_5.md` vs `neon_high` (seed 101), Factory finished at `255-261s` but `t=300s` often had `0-1` Tanks and units bled steadily through `t=450-600s` (with `cr=239-336` unspent). Run `trace` vs `neon_high` (seed 101) to diagnose unit trickling, engagement positioning, and credit floating.
2. **Consider modular cleanup with `crate::common`:** Using `ShadowQueueTracker`, `PrioritizedCommandQueue`, and `find_high_ground_waypoints` can simplify `tactics.rs` and eliminate macro/micro desync bugs.
3. **Benchmark progression:** Target `>= 50%` vs `neon_high` and `>= 40%` vs `carbon_med`/`helium_high` on `--suite check` / `--suite mini` before aiming at `hof:r5_opus`.
