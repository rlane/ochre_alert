# neon_high — Persistent Engineering Notes (Gemini Neon High)

## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation}`
- `genes.rs` — 11-gene `Params` table (`genes!` macro) for offline evolution
- `genome.json` — shipped evolved genome values (never hand-edit)
- `helpers.rs` — math/range queries (`dist_sq`, `in_r`, `step_along`, `min_score`) and `PlayerCommand` builders (`push_*`)
- `state.rs` — `TacticalMemory`, `EnemyIntel`, `PendingBuild`; `refresh`, `sync_unit_and_intel_caches`, `update_sector_and_helipad_latch`, `update_contested_civ_buildings`
- `intel.rs` — strategic intel and wave controller; `update_enemy_intel`, `refresh_artillery_target`, `update_wave_commitment`
- `geo.rs` — map geometry and targeting; `staging_point`, `natural_scout_waypoints`, `pick_exploration_target`, `pick_ground_combat_target`, `siege_arc_point`, `vanguard_tank_centroid`
- `build_site.rs` — tech tree and crowded-map placement; `TechFocus`, `desired_next_building`, `find_build_site_with_fallback`
- `planner.rs` — adaptive macro unit production; `plan_production`, `compute_early_defense`, `compute_tech_reserve`
- `support.rs` — off-map support and team pings (`Attack`/`Defend`/`Repair`); `micro_support_abilities`
- `engineers.rs` — Engineer micro; `micro_engineers`, `micro_engineer_evasion`, `micro_engineer_build_or_prestage`, `collect_repair_and_derrick_targets`, `find_safe_scrap_target`, `compute_first_fac_recalls`, `try_field_repair_tank`, `try_assign_derrick`, `flush_engineer_batches`
- `infantry.rs` — Infantry micro; `micro_infantry`, `assign_infantry_scouts`, `micro_derrick_scout`, `micro_infantry_cover_and_aa`, `micro_infantry_support_and_siege`, `flush_infantry_movement`
- `tanks.rs` — Tank micro; `micro_tanks`, `micro_tank_survival`, `micro_tank_offense`, `micro_tank_secondary`, `flush_tank_movement`
- `helicopters.rs` — Helicopter micro; `micro_helicopters`, `safe_heli_standoff`
- `thoughts.rs` — live match commentary (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 15 Changes (Early Derricks, 2v2 Sync, Midfield Control & Scrap)
1. **2+ Derricks by t=120s & Early Economy (`infantry.rs`, `engineers.rs`, `geo.rs`, `planner.rs`):**
   - Fixed the 27-tile early-skip bug in `micro_derrick_scout` (`fow_at != Unexplored` aborted flank/corner waypoints at 27t vision range, missing back-corner Derricks); switched to `in_r(..., 8.0)` or distant `Shroud`.
   - Reordered opener to `Inf#1 -> Inf#2 -> Eng#2 -> (Eng#3 in 1v1) -> Inf#3`, added a corner-spawn center-glimpse waypoint for Scout 1, sent idle pre-Factory 1v1 Engineers (`t < 75s`) to unexplored home corners, split Engineers 1-per-Derrick with duplicate-capturer peel-off, and stopped premature Factory recalls from blocking Derrick #2.
   - Prioritized safe scrap (`22t` collect radius, relaxed post-fight checks, `scrap_tank_clearance=38.0`) ahead of Tank field repair, and trimmed 2v2 Infantry/Engineer over-production.
2. **Synchronized 2v2 Waves & Coordinated Pullback (`intel.rs`, `support.rs`, `state.rs`):**
   - Replaced solo 2v2 launches with symmetric team readiness (`healthy_tanks + ally_healthy_tanks >= team_wave_min_tanks` & per-player floor), fixed `stranded` to include nearby ally Tanks (`team_at`), and wired `MapPingKind::Repair` for coordinated 2v2 retreats (`ally_retreat_ping`).
3. **Midfield Control, Frontal-Armor Concave & Genes (`geo.rs`, `tanks.rs`, `infantry.rs`, `genes.rs`):**
   - Upgraded `staging_point` to stage healthy Tank packs toward map center (`midfield_stage_frac`) biased to guard midfield Derricks (tightening at `t >= 1320s` for timeout scoring, falling back safely if outnumbered or regrouping), added midfield poke/Tank-shell pursuit, kept staging Infantry at midfield instead of home forests, and fortified Infantry at `33.5t` vs Tanks.
   - Deployed attacking/staging Tanks in frontal-armor concaves (`FormationMove`), extended `shared_focus_id` targeting to `62t`, let regrouping Tanks stand and shoot once back behind our staging line, and added dual forward Infantry spotters.
   - Widened `combat_dock_hp` max (`0.65 -> 0.80`) and expanded `genes.rs` to 11 genes (`midfield_stage_frac`, `team_wave_min_tanks`, `press_advantage_ratio`).

## Round 15 Verification (`ARENA_ROUND=15`, `--max-mins 25`, 8/8 evals, 0 drops, 0 warnings)
- **1v1 `eval --b hof:prev1 --suite mini` (64g):** **`7.0% -> 21.1%` (`+14.1%` / `+220 Elo`, 3.0x)** (`A Wins 0 -> 4`, `B Wins 55 -> 40`; `Alpine 16.1% -> 34.6%`, `Urban 0.0% -> 13.1%`, `Farmland 4.8% -> 15.0%`); **Derricks Held `2153s -> 2975s` (`7298 -> 9772 cr`, nearly tied with `hof:prev1` `3028s`)**, Scrap `1353 -> 1978 cr`, Tanks `28.0 -> 39.8`, End Bldg HP `630 -> 1768`.
- **2v2 `eval --b bot:carbon_med --suite mini` (64g):** **`11.7% -> 33.7%` (`+22.0%` / `+234 Elo`, 2.9x; peaked `38.9%` in B4)** (`A Wins 0 -> 8`, `B Wins 48 -> 28`; `Alpine 18.9% -> 26.6%`, `Urban 11.4% -> 31.7%` [B4 `56.7%`], `Farmland 4.1% -> 43.8%`); **Derricks Held `3304s -> 3691s` (beating `carbon_med` `3535s`)**, Engineers `32.6 -> 24.1`, Infantry `79.7 -> 63.4`, Tanks `58.9 -> 74.5`, End Bldg HP `2488 -> 5519`.
- **What hurt (reverted/noted):** Replacing `FormationMove` pullbacks with `Move` exposed rear armor; raising `wave_retreat_ratio` to `1.12` + dropping `combat_dock_hp` to `0.56` caused heavy losses; in Batch 5 `heavy_loss_2v2` + `rush_2v2_first` traded some 2v2 Urban wins (`56.7% -> 31.7%`) for Farmland/1v1 gains (`18.6% -> 21.1%`).

## Top Hypotheses for Round 16
1. **Close the remaining Scrap gap (`1978 vs 3622` 1v1, `2794 vs 6256` 2v2):** Audit why Engineers still trail opponents on post-battle scrap (check `remembered_scrap` visibility expiry vs `CollectScrap` interruption by `micro_engineer_evasion` / `repair_targets`).
2. **Cut 2v2 1st Factory (`185.8s -> 174s`) & revisit `heavy_loss_2v2`:** Test removing `rush_2v2_first` and `heavy_loss_2v2` (which gave `38.9%` / `56.7%` Urban in Batch 4) while keeping the `33.5t` Infantry fortify that drove 1v1 to `21.1%`.
3. **Use Civilian Garrisons & Artillery/Smoke (`Gar=0`, `Arty=0`, `Smk=0`):** Opportunistically garrison 1–2 Infantry in midfield Civilian buildings on Urban/Farmland for `+10–20%` vision/range, and lower Artillery/Smoke credit reserve friction so off-map support actually fires in stalemates.
