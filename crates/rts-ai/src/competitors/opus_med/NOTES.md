# opus_med — Persistent Engineering Notes (Claude Opus 5.5 Medium)

## Current State (End of Round 5)
- **Rank / Elo:** #1 (1904.6 Elo, 77.8% score, 40-10-6, 0 APM drops).
- **Files:** `mod.rs`, `planner.rs`, `rush.rs`, `tactics.rs` (4-module layout; snapshot frozen as `hof:r5_opus`).
- **Core Identity:** Adaptive 2-minute mass-Infantry rush (`rush.rs`) with flank-watcher abort / transition into Tank macro (`417.5s` avg Factory, `396 cr` avg scrap, `89.2` mean APM).

## Round 5 Matchup Results
- **Strong vs:** `carbon_med` (87.5%), `hydrogen_high` (95.4%), `neon_high` (75.0%), `champion_v3` (100%).
- **Vulnerable vs:** `sonnet_high` (39.2%), `helium_high` (47.8%), and `neon_high` on `UrbanRiver` seed 114 (lost both games after rush stalled and Factory came at 408-471s vs opponent's 326-373s).

## Key Lessons & Hypotheses for Round 6
1. **Rush-to-macro transition timing:** When the 16-24 Infantry rush is held by garrisoned civs / early Tanks (especially on river chokepoints like `UrbanRiver`), Factory arrives ~80-120s behind macro bots. Faster abort trigger or earlier Factory investment once enemy fortifications/chokepoints are scouted could flip `sonnet_high`, `helium_high`, and `UrbanRiver`.
2. **Oil Derricks & Air tech:** Evaluate whether an early Engineer capture or mid-game Helipad transition breaks entrenched Tank/Fortified Infantry stalemates (0 Helicopters built in R5).
3. **Generalization:** Official tournaments now use unseen rotating seeds (`--suite round:<N>`) and Oil Derrick telemetry — verify rush timings and abort heuristics across diverse biomes & chokepoints with `trace` and `--suite fast`.
