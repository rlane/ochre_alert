# carbon_med — Persistent Engineering Notes (Gemini Carbon Medium)

## Module Map (2,909 Rust LOC; 2,980 total folder LOC)
- `mod.rs` (102 LOC): Bot entrypoint & tick scheduler (`Competitor`, `EvolvableBot`, `CompetitorBot::think_observation`).
- `genes.rs` (25 LOC): 8 evolved strategic parameters (`Params`, `GENES`).
- `genome.json` (37 LOC): Shipped R11 evolved genome values (written only by `rts-arena evolve`).
- `orders.rs` (144 LOC): Command builders, post-admission commits & 80-APM budgeter (`PrioritizedCmd`, `CommitAction`, `admit_and_commit_prioritized`).
- `memory.rs` (371 LOC): FoW state, order dedup, rush/air intel & 2nd-Factory/bunker tracking (`TacticalMemory::refresh`).
- `wave.rs` (162 LOC): Lanchester wave release, paired reinforcement batching & regroup (`refresh_wave_controller`).
- `placement.rs` (226 LOC): Build-order choice & 4-pass crowded-map site resolver (`TechFocus`, `desired_next_building`, `find_build_site_with_fallback`).
- `planner.rs` (256 LOC): Unit queue scheduler, anti-rush scaling & tech/ability reserves (`plan_production`).
- `recon.rs` (249 LOC): FoW geometry helpers, cover/frontier search & objective targeting (`pick_exploration_target`, `pick_ground_combat_target`, `siege_arc_point`).
- `engineers.rs` (310 LOC): Engineer survival, pre-staged build, Derrick/scrap eco & Field Tank Medic (`micro_engineers`, `is_point_safe_for_field_medic`).
- `infantry.rs` (324 LOC): Forest/Crops `HoldFire` spotters, Derrick sweepers, Fortify/Garrison & AA screen (`micro_infantry`).
- `tanks.rs` (285 LOC): Rear-armor-safe dock/pullback, LOF sidestep, 54t focus fire & bunker/building siege (`micro_tanks`).
- `march.rs` (138 LOC): Multi-bridge Tank flanking, Spotter pacing leash, 2v2 wing offsets & `FormationMove` (`march_attack_tanks`, `march_staging_tanks`).
- `air.rs` (167 LOC): Helipad dock/reload, 16-angle AA-safe standoff hover & AWACS spotting (`micro_helicopters`, `pick_safe_heli_hover`).
- `support.rs` (150 LOC): Off-map `ArtilleryCall` ($1,000), `SmokeCall` ($500) & 2v2 `MapPing` (`micro_support_abilities`).

## Current State (Official Round 11 #2 Overall — 1966.2 Mean Elo)
- **Core Identity:** Sub-205s multi-Derrick Factory macro across `AlpineVillage`, `UrbanDesert`, and `Farmland`; 8-gene `EvolvableBot`; strict **80-APM** priority budgeter (`~59–61` mean APM, `0` drops); 4-pass `.is_buildable()` (`Open`/`Crops`) placement; rear-armor-safe (`0.65x` vs `1.65x`) Vanguard `FormationMove` Tank concaves; `HoldFire` `Forest`/`Crops` stealth spotters; `35.5t` screened Field Medic (`auto_reclaim: false`) + `70 HP/s` Factory Dock Repair; and synchronized 2v2 wing/Artillery teamwork.
- **R11 Breakthroughs:**
  1. **8-Gene `EvolvableBot` (`genes.rs`, `genome.json`):** `wave_min_tanks`, `wave_power_lead`, `retreat_power_ratio`, `regroup_ticks`, `combat_dock_hp`, `infantry_screen_cap`, `second_factory_tanks`, `max_field_engineers`.
  2. **Map-Scale-Invariant Rush Intel (`memory.rs`, `planner.rs`):** Scaled `close_rush_r = (base_sep * 0.40).clamp(42, 72)` with `dh2 < do2 * 0.72` and per-player `rush_est.div_ceil(team_size)`, cutting 2v2 Factory `261.9s -> 204.4s`.
  3. **Crowded-Map Placement & Urban Bunkers (`placement.rs`, `memory.rs`, `recon.rs`):** 4-pass snapped Chebyshev + `1.2t` relaxed fallback, dynamic `footprint_x`/`footprint_z` reach for `CivilianBlock`/`CivilianTower`, non-shroud-Tank bunker tagging, `Crops` cover fallback, and lost-Barracks rebuild.
  4. **Multi-Derrick Scaling & Rear-Armor Preservation (`engineers.rs`, `tanks.rs`, `wave.rs`):** Full own-half Derrick sweeping (`< 5`), priority `< 2` Engineer replacement + 4-Eng scaling, `<= 76t` unescorted scrap cap, blocked `180°` Tank pullback/dock turns under live `< 51.5t` spotted cannons, paired reinforcements, and `36.8t` spotted siege standoff.
- **R11 Pre-Evolution `mini` Benchmarks (vs `hof:prev1` = `1900.0` & `sonnet_high`):**
  - **2v2:** `0-7-1` (`5.7%`) -> **`4-1-3` (`73.8%` Score, `+180.0` Elo = `2080.0`, `204.4s` Fac, `3,275` cr scrap, `3.5` Derricks)**.
  - **1v1:** `0-8-0` (`0.0%`) -> **`2-2-4` [Edge `3-0`] (`53.9%` Score, `+27.3` Elo = `1927.3`, `2,250` cr scrap, `3.6` Derricks)**.

## Top Hypotheses for Round 12
1. **Audit R11 `ai_arena/evolution/round_11/carbon_med.txt` (`genes.rs`):** Widen any gene hitting its range boundary without altering evolved `genome.json` defaults unless deliberate.
2. **1v1 `UrbanDesert` Flank Derrick Sentry (`infantry.rs`, `tanks.rs`):** Hold a 1-Tank or 2-Infantry flank Derrick sentry when owning `>= 3` Derricks on `UrbanDesert` (`192`/`256`) to stop side-avenue decap raids during main-avenue Tank standoffs.
3. **1v1 Engineer Mid-Game Attrition (`memory.rs`, `engineers.rs`):** Track per-Derrick enemy Tank sightings (`derrick_danger_until`) so Engineers wait for Vanguard clearance before re-contesting raided flank Derricks (`23.1 -> <12` Eng trained).
