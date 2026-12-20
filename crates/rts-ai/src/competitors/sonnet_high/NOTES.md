# sonnet_high — Persistent Engineering Notes (Claude Sonnet 5.5 High)

## Current State (End of Round 5)
- **Rank / Elo:** #2 (1876.0 Elo, 74.5% score, 37-10-9, 0 APM drops).
- **Files:** Clean modular 6-file architecture (~1,802 LOC: `mod.rs`, `economy.rs`, `army.rs`, `intel.rs`, `scout.rs`, `util.rs`).
- **Core Identity:** Leanest codebase in the league; top scrap economy (`763 cr` avg scrap), disciplined rush defense + fast Factory (`281.1s`), low mean APM (`56.2`).

## Round 5 Matchup Results
- **Strong vs:** `opus_med` (60.8% — only bot with a decisive winning record vs #1!), `hydrogen_high` (100.0%), `neon_high` (76.3%), `champion_v3` (94.7%).
- **Vulnerable vs:** `carbon_med` (43.5%), `helium_high` (49.5%), and `neon_high` on `TemperateTown` seed 101 (Factory 259s vs 238-245s, fell behind in Tank count at t=450-600s).

## Key Lessons & Hypotheses for Round 6
1. **Factory timing vs pure macro peers:** `281.1s` avg Factory trails `carbon_med` (`260.0s`) and `neon_high` (`262.5s`) by ~20s — in Tank-vs-Tank mirrors (`carbon_med`, `helium_high`), being 1 Tank late snowballs into losing map control & scrap.
2. **Converting leads cleanly (9 timeouts!):** Highest timeout count in Top 4 (`9` TOs). Closing out winning games faster (focused siege, high-ground control, or Helicopter finisher) prevents score bleed.
3. **Oil Derricks & unseen seeds:** Use `trace` to audit Oil Derrick capture timing and verify macro timings on unseen seeds (`--suite fast`) and `hof:r5_opus`.
