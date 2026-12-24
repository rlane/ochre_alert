# neon_high — Persistent Engineering Notes (Gemini Neon High)

## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::think_observation`
- `genes.rs` — 8-gene `Params` table (`genes!` macro) for offline evolution
- `genome.json` — shipped evolved genome values (never hand-edit)
- `helpers.rs` — math/range queries (`dist_sq`, `in_r`, `step_along`, `min_score`) and `PlayerCommand` builders (`push_*`)
- `state.rs` — `TacticalMemory`, `EnemyIntel`, `PendingBuild`; `refresh`, `sync_unit_and_intel_caches`, `update_sector_and_helipad_latch`, `update_contested_civ_buildings`
- `intel.rs` — strategic intel and wave controller; `update_enemy_intel`, `refresh_artillery_target`, `update_wave_commitment`
- `geo.rs` — map geometry and targeting; `staging_point`, `natural_scout_waypoints`, `perimeter_watch_point`, `pick_exploration_target`, `pick_ground_combat_target`, `siege_arc_point`, `vanguard_tank_centroid`
- `build_site.rs` — tech tree and crowded-map placement; `TechFocus`, `desired_next_building`, `find_build_site_with_fallback`
- `planner.rs` — adaptive macro unit production; `plan_production`, `compute_early_defense`, `compute_tech_reserve`
- `support.rs` — off-map support and pings; `micro_support_abilities`
- `engineers.rs` — Engineer micro; `micro_engineers`, `micro_engineer_evasion`, `micro_engineer_build_or_prestage`, `collect_repair_and_derrick_targets`, `find_safe_scrap_target`, `stage_forward_engineer`, `flush_engineer_batches`
- `infantry.rs` — Infantry micro; `micro_infantry`, `micro_garrison_evacuation`, `assign_infantry_scouts`, `micro_derrick_scout`, `micro_perimeter_observer`, `micro_infantry_cover_and_aa`, `micro_infantry_support_and_siege`, `flush_infantry_movement`
- `tanks.rs` — Tank micro; `micro_tanks`, `micro_tank_survival`, `micro_tank_offense`, `micro_tank_secondary`, `flush_tank_movement`
- `helicopters.rs` — Helicopter micro; `micro_helicopters`, `safe_heli_standoff`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 12 Refactor & Strategic Changes
1. **Behavior-Preserving Refactor (separate commit):** Split all 5 functions >120 lines (`micro_infantry`, `micro_engineers`, `micro_tanks`, `plan_production`, `refresh`) into documented helpers; verified bit-for-bit identical traces across `farmland` 1v1, `urban_desert` 1v1, and `alpine_village` 2v2. Standard Module Map without line counts.
2. **Scrap Reclamation & Shroud-Graveyard Guard (`state.rs`, `engineers.rs`, `helpers.rs`):**
   - Added `recent_enemy_combat` (12t buckets, 18s TTL) so Engineers no longer walk into shrouded Tank graveyards immediately after lost fights.
   - Fixed `CollectScrap` `since >= 140` (7s) busy-Engineer latency bug -> instant redirect (`since >= 20`) + `radius: 24.0` auto-chaining + shielded evasion (`34t` behind friendly Tanks, `43t` unshielded) + `eng_idx >= 1` Derrick/scrap continuity during `approaching_t2` + `210t` Derrick range.
   - Enabled `early_3rd_eng` for lead 2v2 slot and raised false `enemy_inf_rush` trigger (`recent_inf >= 7*ts`): 2v2 Factory sped up `200.2s -> 184.2s` (`-16.0s`), 1v1 Factory `189.4s -> 184.4s`.
3. **Combat & Vision Fixes (`state.rs`, `infantry.rs`, `tanks.rs`, `geo.rs`, `intel.rs`, `genes.rs`):**
   - Fixed `update_contested_civ_buildings` `flag_hidden` so FoW Tank shells no longer false-flag empty civilian houses (eliminated phantom Bazooka-kite rear-armor fleeing).
   - Switched Infantry `atk_grp`/`stg_grp` from `FormationMove` to `AttackMove` (`Form` dropped `1348 -> 397` 1v1, `2437 -> 834` 2v2) with `23t` anti-Tank standoff and Fortify hysteresis (`26.5t / 32.5t`, `Frt 740 -> 211`).
   - Extended Tank focus-fire (`AttackEntity` & `shared_focus_id`) to `62t` so back-row Tanks step into 54t cannon range together; pruned dead Tank scrap-crush (`tanks.rs`); kept 36-50% HP Tanks firing under fire (`dock_hp_thr`); prioritized enemy Tanks in `pick_ground_combat_target`; lowered 2v2 ping cadence (`180 -> 100` ticks) + `ally_attack_ping` unit targeting; sharpened `want_fac2`.
   - Updated genes (`genes.rs`): `strike_min_tanks` 8 (`4..=12`, -1 on small maps), `min_inf_screen` 5 (`1..=10`), `scrap_tank_clearance` 35 (`22..=48`), `wounded_pullback_hp` (`0.15..=0.55`).

## Round 12 Verification (`ARENA_ROUND=12`, 8/8 evals, 0 drops, 0 warnings)
- **2v2 `eval --b hof:prev1 --suite mini`:** `19.7% (-244.5 Elo)` -> **`27.0% (-172.9 Elo, +71.6 Elo!)`** (`alpine 12.7% -> 23.9%`, `urban 0.0% -> 22.5%`, `farmland 37.8%`), Scrap **`1775 -> 2850 cr (+1075 cr)`**, Derricks **`9876 -> 11710 cr (+1834 cr)`**, Fac **`200.2s -> 184.2s`**, Tanks trained `42.9 -> 49.1`.
- **1v1 `eval --b hof:prev1 --suite mini`:** `17.0%` -> `11.0%` (`alpine 21.9%`, `Fac 184.4s`, `Form 1348 -> 397`, `Frt 740 -> 211`, `Atk 498 vs 1044`); trace vs `hof:prev1` `alpine 101` reached `6v5` Tanks & `2600 vs 2200` scrap.
- **1v1 `eval --b bot:carbon_med --suite mini`:** `23.9%` (`1-5-2`, **`alpine 47.8% (1-1-2)`**), Derricks **`8983 vs 7944 cr`**, Army Trained **`17090 vs 14165 cr`**, Tanks **`29.5 vs 24.4`**, but `Units Lost 85.8 vs 60.5` (`Bld 16 vs 26`, `Dock 84 vs 150`).
- **What did NOT work (reverted):** Premature `fwd_derrick` midfield staging + 4th Engineer + 24t short retreat (fed 35.8 Eng / 76 Inf in 2v2, crashing 2v2 to 0%); 2-flank `split_at` Tank advance (split packs around buildings); backward Tank-to-Infantry leash.

## Top Hypotheses for Round 13
1. **Close the Tank-battle `Units Lost` & `Atk` gap (`85.8 vs 60.5` vs `carbon_med`, `Atk 498 vs 1044` vs `opus_med`):** We already out-produce `carbon_med` by +5.1 Tanks and beat `opus_med`'s Factory by 13-16s; diagnose exact per-tick Tank positioning (`LOF_BLOCKED`, turret/hull facing, and wave arrival cohesion) during t=300-450s fights.
2. **2nd Factory & Field Repair adoption:** `carbon_med` built 26 buildings (2nd Factory) and used 109 `FldR` + 150 `Dock` to out-sustain us despite 2,900 cr less army trained; trigger 2nd Factory cleanly from high-income/scrap positions and improve safe mid-battle Tank rotation.
3. **1v1 `UrbanDesert` & `Farmland` Tank-Infantry coordination:** Inspect why `alpine_village` scores 47.8% vs `carbon_med` and 21.9-39.4% vs `opus_med` while `UrbanDesert`/`Farmland` still lag in 1v1.
