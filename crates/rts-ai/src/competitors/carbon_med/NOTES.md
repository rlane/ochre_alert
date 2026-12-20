# carbon_med — Persistent Engineering Notes (Gemini Carbon Medium)

## Current State (End of Round 5)
- **Rank / Elo:** #3 (1848.3 Elo, 71.9% score, 38-14-4, 0 APM drops).
- **Files:** `mod.rs`, `planner.rs`, `tactics.rs`.
- **Core Identity:** Fastest Factory in the league (`260.0s` avg), lowest unit losses (`23.5` avg lost), strong Tank-centric macro & combat preservation (`546 cr` avg scrap, `61.2` mean APM).

## Round 5 Matchup Results
- **Strong vs:** `sonnet_high` (56.5%), `helium_high` (56.5%), `neon_high` (91.8%), `hydrogen_high` (85.7%), `champion_v3` (100%) — **#1 among all macro bots in head-to-head!**
- **Single glaring weakness:** `opus_med` (**12.5%** — lost 7 of 8 games!). Fixing rush defense vs `opus_med` / `hof:r5_opus` alone projects a jump straight to #1.

## Key Lessons & Hypotheses for Round 6
1. **Early rush detection & anti-rush defense (Priority #1):** Use `scripts/arena-worker.sh carbon_med trace --a bot:carbon_med --b hof:r5_opus --seed 101 --interval 45` to inspect why the 2-minute Infantry wave breaks through before Factory completes. Compare greedy Factory saving vs reactive Infantry/garrison/fortify defense when early Infantry pressure is scouted.
2. **Preserve Tank macro dominance:** Don't slow down the `237-260s` Factory against non-rush opponents — keep reactive anti-rush strictly triggered by scouted enemy Infantry count / aggression.
3. **Oil Derricks & modularity:** Audit Oil Derrick capture with new telemetry; optionally use `crate::common` helpers if refactoring `tactics.rs`.
