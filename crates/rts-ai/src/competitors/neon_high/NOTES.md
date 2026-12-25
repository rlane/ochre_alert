# neon_high — Persistent Engineering Notes (Gemini Neon High)

## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation}`
- `genes.rs` — 8-gene `Params` table (`genes!` macro) for offline evolution
- `genome.json` — shipped evolved genome values (never hand-edit)
- `helpers.rs` — math/range queries (`dist_sq`, `in_r`, `step_along`, `min_score`) and `PlayerCommand` builders (`push_*`)
- `state.rs` — `TacticalMemory`, `EnemyIntel`, `PendingBuild`; `refresh`, `sync_unit_and_intel_caches`, `update_sector_and_helipad_latch`, `update_contested_civ_buildings`
- `intel.rs` — strategic intel and wave controller; `update_enemy_intel`, `refresh_artillery_target`, `update_wave_commitment`
- `geo.rs` — map geometry and targeting; `staging_point`, `natural_scout_waypoints`, `pick_exploration_target`, `pick_ground_combat_target`, `siege_arc_point`, `vanguard_tank_centroid`
- `build_site.rs` — tech tree and crowded-map placement; `TechFocus`, `desired_next_building`, `find_build_site_with_fallback`
- `planner.rs` — adaptive macro unit production; `plan_production`, `compute_early_defense`, `compute_tech_reserve`
- `support.rs` — off-map support and pings; `micro_support_abilities`
- `engineers.rs` — Engineer micro; `micro_engineers`, `micro_engineer_evasion`, `micro_engineer_build_or_prestage`, `collect_repair_and_derrick_targets`, `find_safe_scrap_target`, `compute_first_fac_recalls`, `try_field_repair_tank`, `try_assign_derrick`, `flush_engineer_batches`
- `infantry.rs` — Infantry micro; `micro_infantry`, `assign_infantry_scouts`, `micro_derrick_scout`, `micro_infantry_cover_and_aa`, `micro_infantry_support_and_siege`, `flush_infantry_movement`
- `tanks.rs` — Tank micro; `micro_tanks`, `micro_tank_survival`, `micro_tank_offense`, `micro_tank_secondary`, `flush_tank_movement`
- `helicopters.rs` — Helicopter micro; `micro_helicopters`, `safe_heli_standoff`
- `thoughts.rs` — live match commentary (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 14 Changes (Fast Factory, Anti-Trickle Combat & Wave Control)
1. **Immediate 1st Factory & Faster Derricks (`engineers.rs`, `planner.rs`, `geo.rs`, `build_site.rs`, `state.rs`, `infantry.rs`):**
   - Added `compute_first_fac_recalls` (ETA-based recall for primary + assist builders using `passive_income_per_sec` + finishing Derrick bounty), blocked late pre-Factory far-Derrick trips, cleared stuck `pending_build` if working elsewhere, pulled nearby Engineers to assist unfinished Factory, and removed premature `want_fac2` credit lock (`cr >= 2350`).
   - Synchronized 2v2 opener to 2 Engineers/player (4 total), reordered 1v1 opener to `Inf1 -> Eng2 -> Inf2 -> Eng3 -> Inf3`, swept home-edge corners earlier in `natural_scout_waypoints`, enabled `s2` in 2v2, rushed 1st Derrick with 2 Engineers, raised false scout-panic threshold to `3*ts`, and pruned unused garrisoning / `perimeter_obs_1` / heli bloat (~130 lines removed).
2. **Double-Standoff Fix, Focus-Fire & Anti-Feed Waves (`geo.rs`, `tanks.rs`, `intel.rs`, `state.rs`, `genes.rs`):**
   - Fixed the 42t+45t=87t double-standoff bug (`pick_ground_combat_target` now targets enemy Tanks first, hears `TankShell` via `recent_tank_shell_pos`, and returns raw coords; `flush_tank_movement` applies a single 35–38t high-accuracy arc + rear-straggler advance + pack-cohesion rally, deleting `hold_for_inf`).
   - Upgraded `shared_focus_id` to maximize simultaneous shooters on lowest-HP enemy Tank (`-75` bonus, 53.5t cannon range cap so Tanks stop chasing single-file), eased `is_lof_blocked`/`staging` `Form` spam, and removed suicidal `ally_def` commits to `committed_attackers`.
   - Gated waves on healthy Tanks (`hp >= 65%`) plus decaying `enemy_tank_pack_est` memory; tuned defaults/ranges (`wave_retreat_ratio 1.02`, `regroup_ticks 340`, `infantry_cap 11`, `min_inf_screen 5`); extended scrap TTL (`1600t`), radius (`15t`), and anti-ping-pong hysteresis.

## Round 14 Verification (`ARENA_ROUND=14`, 8/8 evals, 0 drops, 0 warnings)
- **1v1 `eval --b hof:prev1 --suite mini` (64g):** **`9.3%` -> `12.2%` (`+2.9%` / `+52 Elo`)** (`Farmland 6.4% -> 14.2%`, `Urban 0.0% -> 6.3%`); **1st Factory `182.4s -> 173.9s` (`-8.5s`)**, Scrap `1016 -> 1147`, Derricks `6784 -> 6929`, Tanks `25.2 -> 26.3`, End Army `794 -> 1058`, End Bldg HP `842 -> 1187`, `wave_spent 0.2 -> 0.1`.
- **2v2 `eval --b hof:prev2 --suite mini` (64g):** **`19.3%` -> `21.9%` (`+2.6%` / `+28 Elo`)** (`B Wins 42 -> 34`); **1st Factory `189.9s -> 187.4s`**, Scrap `1450 -> 1838`, Derricks `10288 -> 11208`, Tanks `40.2 -> 45.6`, End Bldg HP `3205 -> 4391`, **`wave_spent 2.5 -> 1.0` (`-60%`)**.
- **What hurt (reverted):** Over-tight `infantry_cap=8`/`scrap_tank_clearance=38` starved Tank spotting & killed Engineers (1v1 `3.4%`); raising `wave_retreat_ratio=1.24` / dropping `combat_dock_hp=0.36` / `wounded_pullback_hp=0.28` caused Tanks to die mid-fight instead of docking (`7.7%` 1v1, `17.9%` 2v2).

## Top Hypotheses for Round 15
1. **Cut Engineer replacement burn (`31.0` vs `16.9` in 2v2, `8.7` vs `4.9` in 1v1) without losing Scrap:** Track per-Engineer survival or add a path-danger check (never walk Engineers past enemy Tanks to midfield Shroud scrap) and keep post-Factory 2v2 Engineers at 2 until `tank_cnt >= 6` — saving ~1,000+ cr (= 2.5+ Tanks) while keeping healthy docking.
2. **Close the `Atk` vs `Mov`/`Form` efficiency gap (`Atk 3.1k / Form 9.5k` vs `opus_med` `Atk 7.7k / Form 1.9k`):** Audit which Tank branch still emits `Form` spam, batch wounded/Bazooka pullbacks, and add decisive push-closing logic when ahead in Tanks (`A Wins = 0` vs `hof:prev1` / `hof:prev2` despite 16/30 timeouts).
3. **Speed up Alpine 2v2 1st Derrick (`87s -> 58s` on `seed=101`) without hurting Farmland/Urban:** Send a brief 35t center-glimpse on Scout 1 only on corner-spawn maps (`|hx - cx| > 0.25*w && |hz - cz| > 0.25*h`) so both corner-spawn and edge-spawn openings hit `< 178s` 2v2 Factory.
