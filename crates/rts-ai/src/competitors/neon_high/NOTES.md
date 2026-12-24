# neon_high — Persistent Engineering Notes (Gemini Neon High)

## Module Map (2,846 Rust LOC; every file < 400 LOC)
- `mod.rs` (105 LOC): Public `Competitor` entrypoint (`EvolvableBot`, `CompetitorBot::think_observation`).
- `genes.rs` (27 LOC): 8-gene `Params` table (`genes!` macro) for offline evolution.
- `genome.json` (37 LOC): Shipped Round 11 evolved genome values.
- `helpers.rs` (163 LOC): Math/range queries (`dist_sq`, `in_r`, `step_along`, `min_score`) and `PlayerCommand` builders (`push_*`).
- `state.rs` (331 LOC): `TacticalMemory`, `EnemyIntel`, `PendingBuild`, `refresh`, `update_contested_civ_buildings`, `record_admitted_commands`.
- `intel.rs` (293 LOC): Strategic intel (`update_enemy_intel`), Artillery scoring (`refresh_artillery_target`), Lanchester waves (`update_wave_commitment`).
- `geo.rs` (265 LOC): Map geometry (`staging_point`, `natural_scout_waypoints`, `perimeter_watch_point`, `pick_exploration_target`, `pick_ground_combat_target`, `siege_arc_point`, `vanguard_tank_centroid`).
- `build_site.rs` (162 LOC): Tech tree (`TechFocus`, `desired_next_building`) and 5-pass crowded-map placement (`find_build_site_with_fallback`).
- `planner.rs` (201 LOC): Adaptive macro unit production & reservations (`plan_production`).
- `support.rs` (89 LOC): Off-map `ArtilleryCall`, `SmokeCall`, emergency `EjectDocked`, and team `MapPing` (`micro_support_abilities`).
- `engineers.rs` (348 LOC): Engineer evade/retreat, T2 build/pre-stage, repair, scrap, Derricks, field Tank medic (`micro_engineers`).
- `infantry.rs` (380 LOC): Garrison rescue, dual Derrick scouts, stealthed observer, Fortify/cover ambush, AA, spotter, siege (`micro_infantry`).
- `tanks.rs` (328 LOC): Factory dock repair, smoke evasion, Bazooka kite, pullback, crush, 54t focus-fire, siege, scrap denial (`micro_tanks`).
- `helicopters.rs` (154 LOC): Helipad reload/dock, anti-AA evasion, air intercept, standoff strikes & recon (`micro_helicopters`, `safe_heli_standoff`).

## Current State (End of Round 11 + Modular Refactor)
- **Genetic Evolution Adopted (`genes.rs` + `genome.json` + `EvolvableBot`):**
  8 high-leverage genes (`strike_min_tanks` 5 [3..=8], `wave_retreat_ratio` 1.18 [0.85..=1.55], `regroup_ticks` 140 [60..=260], `combat_dock_hp` 0.46 [0.25..=0.65], `wounded_pullback_hp` 0.38 [0.20..=0.55], `min_inf_screen` 4 [2..=8], `infantry_cap` 14 [6..=26], `scrap_tank_clearance` 38.0 [26.0..=48.0]). Behavior-preserving port verified bit-for-bit deterministic; `test` passes all FoW, 80 APM, gene-table & 0.0/1.0 extreme checks with 0 warnings.

## Round 11 Root-Cause Fixes Implemented
1. **3 New Seeded Maps (`AlpineVillage`, `UrbanDesert`, `Farmland`) & Crowded-Map Zero-Stall Placement (`planner.rs`, `state.rs`, `tactics.rs`):**
   - Scaled `target_nat_derricks` to `3 / 4 / 5` (was `1 / 2 / 3`), added 6-point full-half `natural_scout_waypoints` (covering wide edge pockets), dual opposite-flank 1v1 Derrick scouts, early 3rd Engineer across all 1v1 map sizes, and asymmetric Wing-only 2v2 Derrick yielding -> 1v1 Derricks jumped `3702 -> 6347 cr` (`+2645 cr`, matching `hof_r10_sonnet`), 1v1 Factory sped up `233.2s -> 208.9s` (`-24.3s`).
   - Added 5-pass `find_build_site_with_fallback` (preferred spacing + civilian-ambush clearance -> tighter `1.4/0.5/0.0` spacing -> builder Engineer fallback anchor -> coarse map scan); uses `is_valid_build_site_with_spacing` (accepts `TerrainCell::Crops`).
   - Added `TerrainCell::Crops` fallback cover/stealth for `Farmland` home ambush & perimeter watch spots.
2. **`CivilianBlock` / `CivilianTower`, `UrbanDesert` & Engineer Survival Fixes (`state.rs`, `tactics.rs`, `planner.rs`):**
   - Removed false `c.hp < 0.92` & walk-past `contested_civ_buildings` triggers that made Tanks shell empty 4500-HP skyscrapers; lowered hidden-garrison detector `35 -> 11 HP` + `prev_my_bldg_hp` tracking using `footprint_x`/`footprint_z`.
   - Fixed `UrbanDesert` Factory suicide loop: unpack fortified/garrisoned home Infantry when raiders hit outside `16.5t` rifle range, guard incomplete Factories against Engineer feeding, restrict pre-Factory garrisoning to real rushes (`Gar` stopped eating Derrick scouts), and required `!close_hostiles.is_empty()` for home Engineer evade (eliminated permanent wounded-Engineer APM saturation).
3. **Lanchester Tank Preservation, Street Unity, Scrap & Continuous Tank Uptime (`state.rs`, `tactics.rs`, `planner.rs`):**
   - Fixed R10 1v1 collapse: raised strike mass to 5-6 Tanks, stopped peeling attacking Tanks to dock at 68% HP or turning 1.65x rear armor to kite Bazookas inside enemy Tank range, replaced wide street-splitting Tank `FormationMove` with `AttackMove` + faster `53.6t` focus-fire (`Atk 438 -> 1008`, `Dock 28 -> 76`), and capped `artillery_reserve` to `$880+` only with dominant armor so late-game production never freezes.
   - Protected continuous Factory Tank uptime (`$360` partial reserve) while expanding surplus `infantry_cap` (`14`, gene `6..=26`), and added shielded-frontline scrap + `58t` auto-reclaim (`Scrap 200 -> 825 cr` in 1v1).

## Round 11 Verification (`ARENA_ROUND=11`, 8/8 evals, 0 drops, 0 warnings)
- **1v1 `check --suite mini` vs `hof:prev1` (`hof_r10_sonnet`, evolved R10 genome, all 3 new maps):**
  - Baseline: `0.0%` (`0-8`, `-798.3 Elo`), Fac `233.2s`, Derricks `3702 cr`, Scrap `200 cr`, Tanks `10.6`, Lost `43.2 vs 21.4`.
  - Final (pre-evolution defaults): **`35.2%` (`2-4-2`, `-105.9 Elo`, `+692.4 Elo` gain!)**, **`AlpineVillage 61.5% (2-1-1)`**, Fac `208.9s`, Derricks `6347 vs 6373 cr`, Scrap `825 cr`, Tanks `22.6 vs 23.6`, **Units Lost `52.0 vs 53.9`**.
- **2v2 `check2v2 --suite mini` vs `hof:prev1`:**
  - Derricks `7152 -> 9069 cr`, Fac `219.5s -> 207.4s`, `Atk 1816 -> 2139`, but `7.4%` (`0-7-1`, `E=28.8 vs 13.8`, `Scrap 1050 vs 3950`).

## Top Hypotheses for Round 12
1. **Review Round 11 evolution report (`ai_arena/evolution/round_11/neon_high.txt`):** Widen any gene hitting its range limit (especially `strike_min_tanks`, `infantry_cap`, `scrap_tank_clearance`).
2. **2v2 Engineer survival & scrap gap (`E=28.8`, `Scrap 1050 vs 3950`):** Scale `friendly_ctrl` and forward-Engineer staging distance by team size in 2v2 so dual-team crossfire stops killing 15 extra Engineers and widens safe midfield scrap recovery.
3. **`UrbanDesert` 1v1/2v2 street micro & timing (`0%` on mini):** Inspect `UrbanDesert` Tank pathing around 6x6/8x8 blocks + consider an earlier 2nd Factory / Helipad transition on rich 8-10 Derrick `UrbanDesert` maps.
