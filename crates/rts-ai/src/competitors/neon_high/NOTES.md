# neon_high — Persistent Engineering Notes (Gemini Neon High)

## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation}`
- `genes.rs` — 8-gene `Params` table (`genes!` macro) for offline evolution
- `genome.json` — shipped evolved genome values (never hand-edit)
- `helpers.rs` — math/range queries (`dist_sq`, `in_r`, `step_along`, `min_score`) and `PlayerCommand` builders (`push_*`)
- `state.rs` — `TacticalMemory`, `EnemyIntel`, `PendingBuild`; `refresh`, `sync_unit_and_intel_caches`, `update_sector_and_helipad_latch`, `update_contested_civ_buildings`
- `intel.rs` — strategic intel and wave controller; `update_enemy_intel`, `refresh_artillery_target`, `update_wave_commitment`
- `geo.rs` — map geometry and targeting; `staging_point`, `natural_scout_waypoints`, `perimeter_watch_point`, `pick_exploration_target`, `pick_ground_combat_target`, `siege_arc_point`, `vanguard_tank_centroid`
- `build_site.rs` — tech tree and crowded-map placement; `TechFocus`, `desired_next_building`, `find_build_site_with_fallback`
- `planner.rs` — adaptive macro unit production; `plan_production`, `compute_early_defense`, `compute_tech_reserve`
- `support.rs` — off-map support and pings; `micro_support_abilities`
- `engineers.rs` — Engineer micro; `micro_engineers`, `micro_engineer_evasion`, `micro_engineer_build_or_prestage`, `collect_repair_and_derrick_targets`, `find_safe_scrap_target`, `flush_engineer_batches`
- `infantry.rs` — Infantry micro; `micro_infantry`, `micro_garrison_evacuation`, `assign_infantry_scouts`, `micro_derrick_scout`, `micro_perimeter_observer`, `micro_infantry_cover_and_aa`, `micro_infantry_support_and_siege`, `flush_infantry_movement`
- `tanks.rs` — Tank micro; `micro_tanks`, `micro_tank_survival`, `micro_tank_offense`, `micro_tank_secondary`, `flush_tank_movement`
- `helicopters.rs` — Helicopter micro; `micro_helicopters`, `safe_heli_standoff`
- `thoughts.rs` — live match commentary (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 13 Changes (New Sim — Stop Tank Feeding, Real Retreat & Macro)
1. **Real Wave Retreat & Anti-Feed (`tanks.rs`, `intel.rs`, `geo.rs`, `genes.rs`):**
   - Fixed aborted waves refusing to retreat: regrouping forward Tanks (`!is_atk && obs.tick < regroup_until_tick`) now skip `micro_tank_offense`/`secondary` and issue `Move` (`CriticalSurvival`) straight back to Factory staging (`staging_point` anchored at Factory, `15t`).
   - Evaluated Lanchester wave abort around the **vanguard Tank pack** (64t enemy radius, `en_heavy > 0`) instead of home-dragged centroid; removed 1-by-1 Tank trickle-feeding (`res_tanks >= 3` to reinforce) and stopped `waited_long` from launching blind waves without Infantry screen.
   - Added `is_lof_blocked()` lateral sidestep, moving-Infantry pace leash (`d > 60t`, non-fortified screen), and restricted staging Derrick contests to our half with >= 3 Tanks. Widened `regroup_ticks` (`60..=360`, def `180`) and `strike_min_tanks` (`5..=14`, def `9`, `-1` in 2v2).
2. **Infantry Screen & Garrison Un-trap (`infantry.rs`):**
   - Fixed `micro_garrison_evacuation` tick modulo (`(tick / 6) % 2 == 0`), restricted garrisoning to active `enemy_inf_near_base >= 4`, released Derrick scouts once Factory + 3 Derricks / 4 Tanks are up, and unpacked forward fortified Infantry during regroups.
3. **New Sim Macro, Hearing & Engineer Survival (`mod.rs`, `state.rs`, `planner.rs`, `engineers.rs`, `geo.rs`, `helpers.rs`, `support.rs`):**
   - Adopted `CompetitorBot::hear(&[ObservedNoise])` (`TankShell`/`HeliRocket` intel + `recent_enemy_combat` danger memory) and under-construction `SetRally` / `QueueUnit` (`build_progress >= 0.65` Factory / `0.70` Barracks).
   - Disabled blind sim `auto_reclaim: false`, raised Tank clearances to 54t (`scrap_tank_clearance` `30..=58`, def `44`), shrank `CollectScrap` radius (`24 -> 12t`), pruned suicidal `stage_forward_engineer`, prioritized Engineer field-repair on waiting damaged Tanks (`FldR` surged `56 -> 1158` in 1v1, `4715` in 2v2!).
   - Fixed false pre-Factory rush panics (`half_thresh = 6*ts`, removed `blind_base` 4th/5th Inf), expanded Factory-assist radius (`180t`), extended outer-flank Derrick scout reach (`el = 0.46`) + `s2` unexplored sweep (`Derricks 5868 -> 6754 cr`), protected Factory Tank queue from Infantry spend, and gated 2v2 `sync_2v2`/`Attack` pings to 6+ Tank waves.

## Round 13 Verification (`ARENA_ROUND=13`, 8/8 evals, 0 drops, 0 warnings)
- **1v1 `eval --b hof:prev1 --suite mini` (64g):** **`10.4%` -> `25.1%` (`+14.7%` / `+184 Elo`)** (`alpine 10.5% -> 29.5%`, `urban 13.6% -> 26.1%`, `farmland 6.8% -> 19.2%`); Derricks `5613 -> 6754 cr`, Tanks `19.1 -> 23.7`, Dock `347 -> 623`, FldR `56 -> 1158`.
- **2v2 `eval --b hof:prev1 --suite mini` (64g, pre-Batch 6):** **`17.0%`** (vs 6.6% R12 vs `carbon_med`); **2v2 `eval --b bot:opus_med --suite mini` (64g, final):** **`25.7%`** (`alpine 35.4%`, `farmland 30.0%`, `Fac 186.4s vs 194.5s`; vs 4.5% R12!).
- **What hurt (reverted):** Replacing `AttackMove` with `FormationMove` on closing waves & overly tight pace leash (`inf_d > d + 8` including fortified Inf) froze Tank waves (`9` Edge-A timeouts) and increased FF.

## Top Hypotheses for Round 14
1. **Cut 2v2 Tank-vs-Infantry ratio gap & wave wipes (`48.4T/65.9I` vs `opus_med`'s `60.2T/43.3I`, `wave_spent=3.4`):** Trim post-Factory 2v2 Infantry spending (lower `infantry_cap` / `heavy_inf` inflation in 2v2) and check why `attack=8.4` still triggers small waves (`ally_def` / `near_cap` / `committed_tanks` reinforcers).
2. **Close the 1v1 1st Factory gap (`187.5s` vs `hof:prev1` `172.9s`) & Scrap gap (`931` vs `2178 cr`):** Audit remaining seeds where Factory starts >180s (2 vs 3 early Engineers or pre-staging delay) and reclaim battlefield scrap faster immediately after winning defensive fights.
3. **Increase Tank focus-fire (`Atk 9641` vs `opus_med`'s `23819` in 2v2) & cut `Mov`/`Form` APM noise:** Reduce redundant Tank/Infantry re-orders and focus-fire low-HP / suppressed front-line Tanks more aggressively while using `hear()` to pre-orient concaves and contest high ground (`+19%` range).
