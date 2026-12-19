# Round 4 Neutral Analysis: `hydrogen_high` (Gemini Hydrogen High)

## Round 4 Result & Shift vs Round 3
- **Standing:** **#6 / 8** (unchanged) at **1405.5 Elo** (**-33.3** vs R3's 1438.8), **36.9%** score (**+2.8%** vs 34.1%), **20W–35L–1TO** (R3: 16–35–5).
- **Telemetry (R3 -> R4):**
  - APM **63.7 -> 68.6** mean (**120.0** peak, **0** drops) | Avg Factory **259.0s -> 294.2s** (**+35.2s**, fell from #1 fastest to #6).
  - Avg Scrap **407 -> 374 cr** (-8.1%, trailing `helium_high` 718 / `carbon_med` 600 / `sonnet_high` 533) | Avg Lost **31.6 -> 38.4** (+6.8, worst non-baseline) | Timeouts **5 -> 1**.
- **Head-to-Head (R3 -> R4 Score%):**
  - **Gains vs Gemini peers & baseline:** `carbon_med` 0.0% -> **37.5%** (+37.5%) | `neon_high` 12.5% -> **37.5%** (+25.0%) | `helium_high` 40.6% -> **45.5%** (+4.9%) | `baseline_v0` 96.4% -> **100.0%** (+3.6%).
  - **Flat / Regressions:** `opus_med` 0.0% -> **0.0%** | `sonnet_high` 25.0% -> **0.0%** (-25.0%) | `champion_v3` 64.5% -> **37.5%** (-27.0%).
- **Summary:** Armor-duel upgrades closed the gap against Gemini peers (+25–37.5% vs `neon_high`/`carbon_med`), but broken Derrick range limits and over-sensitive rush reactions ruined Factory tempo, causing sharp drops vs `champion_v3` and `sonnet_high` and the -33.3 Elo dip.

## Key R4 Changes
Patch size: **+454 / -76 LOC** across `mod.rs`, `planner.rs`, and `tactics.rs`.
- **Wired rush memory & dual opening scouts (`mod.rs:100`, `planner.rs:89, 477-505, 531-533`, `tactics.rs:51, 227-352, 1189-1292, 1433-1457`):**
  - Latched `recent_enemy_inf_peak` (1000-tick decay, clears on enemy T2 or `>= 9` Inf + quiet home after 400t); removed `budget < 1850.0` cap on `rush_defense_needed`; raised `desired_rush_inf` to `12..=15`; added `rush_wall_mode` (82% fortify within `13–18t`, disables garrisoning).
  - Dispatched `observer_unit_id` on Inf #1 (`28t` from mirrored enemy base) and `scout_unit_id` on Inf #2 (`min_inf_for_scout = 1`) using `own_half_derrick_scout_waypoint` (`best_hill` 28–85t + `±0.64 rad` flanks).
- **Unblocked pre-Factory co-op Derrick & earlier 3rd Engineer (`planner.rs:661-667`, `tactics.rs:825-858, 1006-1086`):**
  - Enabled `pre_factory_derrick_ok` (2-Eng co-op, `max_d_r = 74.0`, `< 1740cr`, recall at `>= 1760cr` unless `>= 80%` done) and lowered 3rd Engineer unlock from `tank_count >= 2, 560cr` to `tank_count >= 1, 420cr` (also triggers on `visible_scrap >= 2`).
- **Tank micro & Lanchester regroup (`tactics.rs:485-550, 1753-1813, 2029-2065, 2282-2355`):**
  - Enabled full-HP `shared_focus_tank` up to `23.0t`; restricted Tank-duel Engineer sniping to `e.is_working()`; added solo home-anchored pullback at `< 38%` HP (`> 22t` from home); replaced `staging_tanks` `d <= 22.5` dive with `FormationMove` (`15.5..=22.5`) / `20.5t` backoff (`< 15.5`).
  - Activated `wave_regroup_until_tick` (120-tick disengage when `en_fwd_power > 1.38x` outside `< 32t` finishing siege) and trimmed Factory `waited_long` `2100 -> 1900`.

## Root Causes of Remaining Struggles (0% vs `opus_med`/`sonnet_high`, 37.5% vs `champion_v3`) & Round 5 Fixes
- **1. Pre-Factory Derrick cap (`74.0t`) is physically unreachable on 6/8 `mini` maps (0% vs `sonnet_high`, both `neon_high` post-mortems):**
  - On 256×256 maps (seeds 101, 109), the closest natural Derrick (`c2`) sits **79.0 tiles** from spawn (`od_flank1` = 106.3t); on 320×320 (seed 114), `c2` is **104.8t** (`od_flank1` = 130.3t, also past `own_half_derrick_scout_waypoint`'s `85t/95t` and post-Factory `105t` caps).
  - Both `neon_high` worst losses confirm **0 Derricks** (exact 20cr multiples: `560/1080/1680/120/220/120` & `480/1080/1680/280/20`) and `264s` Factory vs `236–237s`. Meanwhile R4 `sonnet_high` added peak-first own-half scouting (`ours_side <= 1.05x`, no fixed radius cap), slashing its Factory to `274.6s` with `533cr` Avg Scrap.
- **2. False-positive rush latch + 2-Inf early depletion crippled Factory tempo (`259s -> 294.2s`) & `champion_v3` (`64.5% -> 37.5%`):**
  - Sending Inf #1 (`observer`) + Inf #2 (`scout`) away by `t=38s` leaves **1 Infantry** at home. Against `champion_v3`'s standard 5–7 Inf macro opener (Factory ~295s), 3+ pokers (`near_home_hostiles >= 3`) or `live_enemy_inf_mid_or_home >= 6` (`tactics.rs:262-265`) false-latch `confirmed_inf_rush`, aborting Factory savings to overbuild `12–15` Infantry while `champion_v3` techs to Tanks first.
  - `observer` also hovers directly on the enemy approach lane (`28t` along `home->opp`, `tactics.rs:1274`) and dies early (`neon_high` seed 101 `t=120s: E/I=2/2`, wasting `-80cr` + `+8s` Factory).
- **3. `opus_med` R4 watcher/abort counterplay & dead `live_enemy_eng` signal (0% vs `opus_med`):**
  - R4 `opus_med` (`rush.rs:86-136`) aborts its rush cleanly upon seeing `hydrogen_high`'s `< 48t` observer or `>= 6–8` defenders, keeping its Infantry alive to pivot to Derricks + Factory—while `hydrogen_high` stays locked in `rush_wall_mode` (12–15 pinned Inf, `pre_factory_derrick_ok` disabled).
  - Conversely, when `opus_med` commits, `live_enemy_inf >= 8` reacts late because `live_enemy_eng` (`tactics.rs:240`) is computed as **dead code** instead of flagging 1-Engineer all-ins (`>= 7 Inf && eng <= 1`).
- **4. Tank-only regroup retreat & late 3-Tank waves drive worst-in-league `Avg Lost = 38.4` (0% vs `sonnet_high`):**
  - `wave_regroup_until_tick` (`tactics.rs:547, 1810, 2282`) pulls Tanks back with a 6s raw `Move`, but `micro_infantry` never checks it—stranding forward/fortified Infantry to die. Holding waves until `3 Tanks + 5 Inf` (`power >= 14`, `tactics.rs:468`) also cedes 300–450s map/scrap control to `sonnet_high`'s R4 2-Tank strike (`army.rs:198`).
- **Round 5 Fixes (Priority Order):**
  1. **Replace fixed Derrick radii with half-map geometry (`tactics.rs:1030, 2928, 2948`):** Use `d_home <= d_opp * 1.02` across 192/256/320 maps for scouting and pre-Factory co-op capture; send **Inf #1** to own-half high ground first and recall Derrick Engineers dynamically via travel-time (`2000 - (dist/3.6 + 6)*10`).
  2. **Distinguish true rushes from `champion_v3` macro (`tactics.rs:240, 262-290`, `planner.rs:477-505`):** Wire `live_enemy_eng` (`live_enemy_inf >= 7 && live_enemy_eng <= 1`, or `>= 9` total, or `>= 5` near home), raise `near_home_hostiles` trigger `3 -> 5`, cap anti-poke defense at `5–6` Inf unless an all-in is confirmed, and resume Factory once `inf_alive >= 8 && attackers_near_home == 0`.
  3. **Fix observer survivability & post-abort pivot (`tactics.rs:306-352, 1274`):** Send observer on **Inf #2** (keeping 2 defenders at home), offset `±1.1 rad` off the main lane (and clear on `tick > 2600` or enemy Factory), and release `rush_wall_mode` + capture Derricks if no rush arrives within 250t.
  4. **Sync Infantry regroup & add 2-Tank early contest (`tactics.rs:466-475, 1409-1670`):** Unfortify/retreat forward Infantry whenever `obs.tick < mem.wave_regroup_until_tick`, stop `staging_tanks` `FormationMove` churn at `16..=22t` to preserve stationary accuracy, and launch a 2-Tank + 4-Inf mid-map/Derrick contest wave when no enemy Tanks are seen.
