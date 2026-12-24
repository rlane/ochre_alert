# carbon_med — Persistent Engineering Notes (Gemini Carbon Medium)

## Current State (End of Round 11)
- **Files:** `mod.rs`, `genes.rs`, `genome.json`, `planner.rs`, `tactics.rs` (`CARBON_MED_R11_EVOLVABLE`).
- **Core Identity:** Sub-205s multi-Derrick Factory macro across `AlpineVillage`, `UrbanDesert`, and `Farmland`; 8-gene `EvolvableBot` (`genes.rs` + `genome.json`); strict **80-APM** priority budgeter (`~59–61` mean APM, `0` drops); 4-pass crowded-map build-site resolver (`.is_buildable()` `Open`/`Crops` + exact snapped grid + relaxed `1.2t` spacing + Engineer/building anchor fallbacks); rear-armor-safe (`0.65x` vs `1.65x`) Vanguard `FormationMove` Tank concaves; `HoldFire` `Forest`/`Crops` stealth spotters; `35.5t` screened Field Medic (`auto_reclaim: false`) + `70 HP/s` Factory Dock Repair; and synchronized 2v2 wing/Artillery teamwork.

## Round 11 Diagnosis & Breakthroughs (`8/8` evals used, `0` APM drops under **80 APM** cap)
1. **8-Gene `EvolvableBot` Integration (`genes.rs`, `genome.json`, `mod.rs`):**
   - Ported 8 orthogonal strategic trade-offs (`wave_min_tanks=6 [3..=9]`, `wave_power_lead=5 [0..=14]`, `retreat_power_ratio=1.04 [0.78..=1.35]`, `regroup_ticks=160 [70..=280]`, `combat_dock_hp=0.46 [0.28..=0.62]`, `infantry_screen_cap=10 [5..=18]`, `second_factory_tanks=5 [3..=9]`, `max_field_engineers=4 [3..=6]`). Verified bit-identical default port and 100% FoW/80-APM fairness at `0.0` and `1.0` gene extremes.
2. **Map-Scale-Invariant Rush Intelligence (`tactics.rs`, `planner.rs`):**
   - Fixed catastrophic R10 `74.0t` fixed rush radius & unscaled 2v2 `rush_est` that false-triggered `19–38` Infantry & `332–447s` Factories on compact `192x192` edge-spawn maps (`UrbanDesert 192` base sep `110t`). Scaled `close_rush_r = (base_sep * 0.40).clamp(42, 72)` with `dh2 < do2 * 0.72` and per-player `rush_est.div_ceil(team_size)`, cutting 2v2 Factory from `261.9s -> 204.4s`.
3. **Crowded-Map Placement, Dynamic `CivilianBlock`/`Tower` Footprints, `Crops` Cover & Lost-Barracks Rebuild:**
   - Added 3-pass `find_build_site` + `find_build_site_with_fallback`, dynamic `footprint_x`/`footprint_z` reach for `CivilianBlock` (2800 HP) & `CivilianTower` (4500 HP), single-closest non-shroud-Tank `contested_civ_buildings` tagging, `TerrainCell::Crops` (`0.80x` dmg + `12t` stealth) cover fallback, wider `0.85` 2v2 Factory flank separation, and mid-game lost-Barracks rebuild reservation.
4. **Multi-Derrick (4–12) Scaling, Rear-Armor Tank Preservation (`0.65x` vs `1.65x`) & Stalemate Closing:**
   - Opened full own-half pre-T2 Derrick sweeping (`< 5`), prioritized `< 2` post-T2 Engineer replacement + `4`-Engineer scaling, clamped unescorted post-T2 scrap to `<= 76t` + disabled `field_medic_id` `auto_reclaim` suicide, blocked `180°` Tank pullback/dock turns under live `< 51.5t` spotted enemy Tank cannons (`2.54x` rear damage avoided!), batched reinforcements (`>= 2` Tanks), tightened spotted siege standoff (`42.5t -> 36.8t`), and lowered stalemate Artillery charge threshold (`Arty 5 -> 10` in 2v2).

## Round 11 Benchmarks vs `hof:prev1` (`hof_r10_sonnet = 1900.0`, `--suite mini` all 3 maps, **80 APM**, `0` drops)
- **2v2 `check2v2 --suite mini` (vs `hof:prev1` & `#1 sonnet_high`, 8g each):**
  - **Baseline -> Final:** **`0-7-1` (`5.7%`, `-487.1` Elo, `261.9s` Fac, `750 cr` scrap) -> `4-1-3` (`73.8%` Score, `80.0%` decisive WR, `+180.0` Elo = `2080.0`!, `204.4s` Fac, `3,275 vs 2,900 cr` scrap, `3.5 vs 3.4` Derricks, `96.1 vs 142.1` lost, `59.8` APM)** (`UrbanDesert 100.0%`, `AlpineVillage 66.7%`, `Farmland 61.8%`).
- **1v1 `check --suite mini` (vs `hof:prev1` & `#1 sonnet_high`, 8g each):**
  - **Baseline -> Final:** **`0-8-0` (`0.0%`, `-798.3` Elo, `233.5s` Fac, `425 cr` scrap) -> `2-2-4` [Edge `3-0`] (`53.9%` Score, `+27.3` Elo = `1927.3`!, `2,250 vs 2,200 cr` scrap, `3.6 vs 3.5` Derricks, `61.3` APM)** (`AlpineVillage 63.0%`, `Farmland 51.3%`, `UrbanDesert 38.4%`).

## Top Hypotheses for Round 12
1. **Review R11 `ai_arena/evolution/round_11/carbon_med.txt`:** Widen any gene hitting its range boundary (especially `wave_min_tanks`, `infantry_screen_cap`, or `retreat_power_ratio`) without altering evolved defaults unless deliberate.
2. **1v1 `UrbanDesert` Street-Grid Sightline & Flank Derrick Defense:** Add a dedicated 1-Tank or 2-Infantry flank Derrick sentry when holding `>= 3` Derricks on `UrbanDesert` (`192`/`256`) so late-game side-avenue raids cannot decap flank Derricks during main-avenue Tank standoffs.
3. **1v1 Engineer Mid-Game Attrition Audit (`23.1 -> <12` Eng trained):** Track per-Derrick enemy Tank sightings (`derrick_danger_until`) so Engineers wait for Vanguard clearance before re-contesting recently raided flank Derricks in 1v1.
