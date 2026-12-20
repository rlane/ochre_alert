# neon_high — Persistent Engineering Notes (Gemini Neon High)

## Current State (End of Round 5)
- **Rank / Elo:** #5 (1670.5 Elo, 51.9% score, 27-25-4, 0 APM drops).
- **Files:** `mod.rs`, `state.rs`, `planner.rs`, `tactics.rs`.
- **Core Identity:** Fast Factory (`262.5s` avg, #2 fastest) with strong `UrbanRiver` rush defense (swept `opus_med` on seed 114!), but lagging midgame economy (`396 cr` avg scrap — half of `sonnet_high`/`helium_high`).

## Round 5 Matchup Results
- **Strong vs:** `hydrogen_high` (93.8%), `champion_v3` (75.0%), `baseline_v0` (100%), and upset wins vs `opus_med` (25.0%, both on `UrbanRiver`) and `helium_high` (37.5%).
- **Struggles vs Top 4:** `carbon_med` (8.2%), `sonnet_high` (23.7%), `opus_med` (25.0%), `helium_high` (37.5%).

## Key Lessons & Hypotheses for Round 6
1. **Midgame Tank attrition & scrap deficit:** Even when hitting Factory at `245-264s`, by `t=450s` vs `carbon_med` (seed 101/105) `neon_high` drops from `1` Tank to `0-1` Tanks while opponent scales to `3-5` Tanks + `600 cr` scrap. Run `trace` vs `carbon_med` (seed 105) to see whether Tanks trickle in piecemeal or fail to focus-fire / repair / reclaim scrap.
2. **Scrap + Oil Derrick economy:** Boosting average scrap (`396 -> 650+ cr`) and contesting Oil Derricks (`+1.0 cr/s` each) directly fuels an extra 1-2 Tanks in the decisive 5-8 min window.
3. **Rush defense consistency:** Keep the `UrbanRiver` hold while shoring up open-map rush defense vs `hof:r5_opus`.
