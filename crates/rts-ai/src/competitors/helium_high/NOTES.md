# helium_high — Persistent Engineering Notes (Gemini Helium High)

## Current State (End of Round 5)
- **Rank / Elo:** #4 (1827.0 Elo, 69.1% score, 36-14-6, 0 APM drops).
- **Files:** `mod.rs`, `planner.rs`, `tactics.rs`.
- **Core Identity:** Balanced Tank + Infantry macro with #2 scrap reclamation (`678 cr` avg), `276.5s` avg Factory, low losses (`28.7`), and solid rush defense.

## Round 5 Matchup Results
- **Major R5 breakthrough:** Beat BOTH #1 `opus_med` (**52.2%**) and #2 `sonnet_high` (**50.5%**) — the only bot in the league with winning scores against both Claude models!
- **Bottleneck vs peers:** Lost to `carbon_med` (43.5%) and dropped 37.5% to `neon_high` (including fast wipeout on `DesertIndustrial` seed 105 at 487s where 0 scrap was collected and Tank wave was wiped at t=450s).

## Key Lessons & Hypotheses for Round 6
1. **Why did Tank-vs-Tank midgame fights swing against `carbon_med` & `neon_high`?** Run `trace` on `helium_high` vs `carbon_med` (seed 101) and `neon_high` (seed 105) to check Tank engagement cohesion, focus fire, fortify positioning, and Engineer combat repair.
2. **Tighten Factory timing (`276.5s` -> ~`255s`) without hurting anti-rush:** Closing the ~16s Factory gap vs `carbon_med` while keeping >50% vs `hof:r5_opus` is a clear path to #1.
3. **Oil Derricks & unseen seeds:** Check Oil Derrick capture rate in new telemetry and verify improvements on `--suite fast`.
