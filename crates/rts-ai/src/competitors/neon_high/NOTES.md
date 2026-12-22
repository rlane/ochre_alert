# neon_high — Persistent Engineering Notes (Gemini Neon High)

## Current State (End of Round 8)
- **Files:** `mod.rs`, `state.rs`, `planner.rs`, `tactics.rs`, `NOTES.md`.
- **Core Identity:** Defending #1 Champion (R7: `2152.1` Elo, `82.7%`, `32-5-3`, `0` drops) hardened in Round 8 across all 4 biomes & map sizes: non-zigzagging stealth perimeter scouts, anti-camp Factory escape, deadlock-free Helipad/2nd-Factory savings, map-size-calibrated Factory docking (`RepairAtBuilding`) & Derrick sweeps, clean late-stalemate `ArtilleryCall`, and `58t` Tank-range base defense.

## Round 8 Root-Cause Fixes Implemented
1. **SnowyAlpine `10847 B` Rush-Camp Wipeout Fix (`planner.rs`, `tactics.rs`):**
   - Removed 12s `flank_sign` oscillation (`±36t` mid-map zig-zag) on `perimeter_obs_1` -> fixed flank per dispatch (`+1` then `-1`) so observers reliably reach enemy perimeter Forests.
   - Added anti-camp Factory lock (`escape_camp_to_factory`) when `>=8` enemy Infantry camp Barracks with `<=5` defenders & `>=$1,650` credits, and blocked unarmed 3.5s `Fortify` while already inside `<15.5t` of `>=4` rifles.
   - Flipped `10847 opus(A) vs neon(B)` from a `483s` (`my_fac=None`) wipeout into a `t=564s` `6-0` Tank win (`5000hp`).
2. **Helipad-Latch Infantry-Freeze Deadlock & `UrbanRiver` 320x320 Fixes (`state.rs`, `planner.rs`):**
   - Fixed `saving_helipad_latch` + Factory `idle_exempt` permanently freezing Barracks at `I=0` for 6+ minutes (`10783` `7-3` Tank throw -> flipped to `t=742s` `11-0` Tank win with `scr=2200 vs 0`, `Dock=15`, `Arty=2`).
   - Extended `pending_build` walking timeout (`180 -> 480` ticks while moving) and blocked `idle_exempt` during `pending_build` / `artillery_reserve` / `saving_helipad_latch` (eliminated `Bld=5` 33s Factory delays on `320x320`).
   - Calibrated `large_map` (`>=300`) `observer_blind` timing (`2200/2700` ticks) and near-first Derrick sweep order (`>=300` only; kept faster outer-first order on `<300` maps!) + `target_nat_derricks=1` on `192x192` + fortified-guard unpack fallback.
3. **Full-Map Factory Dock Repair, `58t` Base Defense, Clean `SmokeCall` & Active `ArtilleryCall` (`state.rs`, `tactics.rs`):**
   - Scaled `RepairAtBuilding` combat dock radius from `95t` to `(map_diag * 0.45).clamp(110..165t)` (`<46%` HP) and staging dock to `map_diag * 0.85` (`<70%` HP).
   - Expanded base defense detection in `update_enemy_intel` & `pick_ground_combat_target` to full `58t` Tank cannon radius around EVERY own building.
   - Gated Case-B `SmokeCall` (`>=$850` cr, never during `artillery_reserve`, never `<26t` of enemy base, only when genuinely outgunned) and lowered late-stalemate `ArtilleryCall` threshold (`7.5m` on 320, `8.5m` on 256/192) -> active `Arty=1..2` base finishers (`10847 A` flipped `798s` loss -> `615s` win with `[ARTY]` Factory kill!).

## Round 8 Verification & A/B Results (`ARENA_ROUND=8`, 8/8 evals, 0 APM drops, 0 warnings)
- **vs `current` (`check`, 4g):** **`4-0-0 (100.0%, +798.3 Elo)`**, `Factory 230.0s`, `Derricks 2.5`.
- **vs `opus_med` (`mini`, 8g):** **`7-0-1 (92.3%, 100.0% decisive WR, +432.6 Elo)`**, `Arty=2 Dock=25 FldR=48 HF=115`, `Lost 42.4 vs 71.6`.
- **vs #2 `sonnet_high` (`check`, 4g):** **`3-1-0 (75.0%, +190.8 Elo)`** (`Factory 236.8s vs 288.8s`, `Derricks 2.2 vs 1.5`).
- **Final 10-game Free Trace Sweep (post-map-size waypoint split):** **`5-3-0 (62.5%)`** across all 8 `mini` games vs R7 `sonnet_high` (`>=50%` on all 4 biomes: `DesertIndustrial 2-0`, `TemperateTown 1-1`, `SnowyAlpine 1-1`, `UrbanRiver 1-1`, `Arty=4`!), PLUS **`2-0`** on both R7 `10847` worst losses (`564s` vs `opus_med`, `615s` vs `sonnet_high`).

## Key A/B Lessons & Top Hypotheses for Round 9
1. **Never send Engineers into shrouded mid-map scrap (`>64t`):** Opening shrouded scrap across our half spiked Engineer deaths (`5.2 -> 9.8-12.0/game`); keep shrouded scrap strictly `<64t` rear home while maximizing escorted live-visible scrap.
2. **Never nerf 2-Bazooka Tank kiting or pull `55-60%` HP Tanks mid-push:** Dropping `should_kite_inf` or adding `want_dock_postfight` collapsed `check` vs `sonnet_high` from `75% -> 25%`; keep `46%` combat dock + 2-Bazooka kiting.
3. **Vanguard Centroid & `LOF_BLOCKED` Concaves:** On deep pushes with reinforcements streaming from home, anchoring forward spotters, 3rd Engineer medic, and `FormationMove` concaves to the forward Tank vanguard (plus lateral `is_lof_blocked()` sidestep) can sharpen midgame Tank trades vs high-docking rivals.
