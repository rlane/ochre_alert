## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation}`
- `genes.rs` — 12-gene `Params` table (`genes!` macro, incl. `flank_wing_share`) for offline evolution
- `genome.json` — shipped evolved genome values (never hand-edit)
- `helpers.rs` — math/range queries (`dist_sq`, `in_r`, `step_along`, `min_score`) and `PlayerCommand` builders (`push_*`)
- `state.rs` — `TacticalMemory`, `EnemyIntel`, `PendingBuild`, `enemy_tank_heading`, `recent_enemy_tank_kills`, `raid_tank_ids`; `refresh`, `sync_unit_and_intel_caches`, `update_sector_and_helipad_latch`, `update_contested_civ_buildings`
- `intel.rs` — strategic intel, Artillery targeting, Lanchester wave controller & 1v1 surplus Derrick raid; `update_enemy_intel`, `refresh_artillery_target`, `update_wave_commitment`, `update_raid_detachment`
- `geo.rs` — map geometry, stealth cover, and targeting; `staging_point`, `natural_scout_waypoints`, `pick_exploration_target`, `pick_ground_combat_target`, `siege_arc_point`, `find_stealth_cover_near`, `vanguard_tank_centroid`
- `build_site.rs` — tech tree and crowded-map placement; `TechFocus`, `desired_next_building`, `find_build_site_with_fallback`
- `planner.rs` — adaptive macro unit production; `plan_production`, `compute_early_defense`, `compute_tech_reserve`
- `support.rs` — off-map support (`ArtilleryCall`, `SmokeCall`) and team pings (`Attack`/`Defend`/`Repair`); `micro_support_abilities`
- `engineers.rs` — Engineer micro; `micro_engineers`, `micro_engineer_evasion`, `micro_engineer_build_or_prestage`, `collect_repair_and_derrick_targets`, `find_safe_scrap_target`, `compute_first_fac_recalls`, `try_field_repair_tank`, `try_assign_derrick`, `flush_engineer_batches`
- `infantry.rs` — Infantry micro; `micro_infantry`, `assign_infantry_scouts`, `micro_derrick_scout`, `micro_infantry_cover_and_aa`, `micro_infantry_support_and_siege`, `flush_infantry_movement`
- `tanks.rs` — Tank micro (docking, facing-aware focus-fire, lateral flanking wing, Derrick raid guard); `micro_tanks`, `micro_tank_survival`, `micro_tank_offense`, `micro_tank_secondary`, `flush_attack_tanks`, `flush_tank_movement`
- `helicopters.rs` — Helicopter micro; `micro_helicopters`, `safe_heli_standoff`
- `thoughts.rs` — live match commentary (reads state only, playbook 2c, incl. `derrick_raid`); `Mind::reflect`, `LINES`

## Round 17 Changes (2-Derrick Opening, Battle Conversion, Stealth Spotters & Flanking)
1. **Restored 2-3 Derrick Opening & Eliminated Early Factory Stalls (`engineers.rs`, `geo.rs`, `planner.rs`, `intel.rs`):**
   - Fixed the R16 `derrick_slots` regression where `eng.is_working()` skipped decrementing slots while `try_assign_derrick` yanked Engineers off Derrick #2 back to Derrick #1 (`Rep` cmds dropped `4354 -> 716`). Added sticky `last_repair_target` assignment, closest-Derrick scoring, 2-Eng 1v1 first-Derrick rush (peeling off when Derrick #2 appears), and removed the `center_glimpse` Scout #1 detour.
   - Cut 1v1 1st Factory time from `175.6s -> 166.6s` (faster than `opus_med` `167.9s` and `carbon_med` `175.9s` by 9s), restoring `d=2..3` by `t=120s` across `alpine_village`, `urban_desert`, and `farmland`.
   - Fixed the `sonnet_high` `2195 cr` unspent stall: pre-Factory Derrick captures no longer abort on a single scout (`>= 3 * ts`), tightened `enemy_rush_advancing`, and kept Factory `close_lock`/`mid_lock` active if 1 scout dies.
2. **Battle Conversion, Anti-Premature Retreat & Follow-Up Scrap (`state.rs`, `intel.rs`, `engineers.rs`, `tanks.rs`, `genes.rs`):**
   - Tracked fresh Tank wrecks minus own Tank losses (`recent_enemy_tank_kills`) to immediately decrement `enemy_tank_pack_est` after won fights, unlocking `convert_lead_1v1` counter-punches (`7+` healthy Tanks with `>= 3` Tank lead after real kills/scrap).
   - Overrode stale R15 evolved defaults (`wave_retreat_ratio 0.923 -> 1.02`, `combat_dock_hp 0.64 -> 0.56` with `0.28..0.44` during active attacks, `regroup_ticks 244 -> 200`, `strike_min_tanks 15 -> 14`, `scrap_tank_clearance 37.2 -> 34.0`) and capped staging docks (`< 2`) so won battles stay held while `eng_idx == 1` rallies 30t behind the Tank vanguard for instant scrap.
3. **Stealth Spotter Pickets, Flanking Wing & Asymmetric Anti-Boss Tools (`infantry.rs`, `tanks.rs`, `geo.rs`, `intel.rs`, `support.rs`, `thoughts.rs`):**
   - Deployed pre-Tank `HoldFire` forward stealth pickets (`3` spotters at `infantry >= 5`, snapped into Forest/Crops within `16t`, sticky `HoldFire` with `80t` hysteresis) and prevented early small staging packs (`<5` / `<8`) from blindly charging unseen `TankShell` noise.
   - Added facing-aware Tank focus-fire (`enemy_tank_heading` side/rear bonuses), a tunable lateral flanking wing (`flank_wing_share = 0.25`, `0.38 rad` at `<= 39t` high-accuracy range), surplus-gated 1v1 Derrick raids (`derrick_raid` shift in `thoughts.rs`), and earlier `ArtilleryCall`/`SmokeCall` triggers (`380/550 cr`).

## Round 17 Verification (`ARENA_ROUND=17`, `--max-mins 25`, 8/8 evals, 0 drops, 0 warnings)
- **1v1 `eval --b bot:carbon_med --suite mini` (64g):** **`40.4%`** (`20W-34L-10TO`, Timeout Edge `8-1`, **`55.4%`** on `alpine_village`), up from `17.6%` in R16; Factory `167.7s vs 175.9s`, Oil Derricks `9831 vs 9601 cr`, Territory `1917 vs 561 cr`, Spotter Fire `13.6k vs 12.8k dmg`.
- **2v2 `check2v2` vs `hof:prev1` / `opus_med` (32g):** **`40.3%`** (`6W-14L-12TO`, Timeout Edge **`10-1`**, `alpine 42.2%`, `farmland 45.1%`, `urban 33.2%`), up from `39.0%` in R16; Scrap `3744 cr`, Spotter `26.4k vs 26.6k dmg`, Flank% `44.3% vs 49.1%`.
- **What hurt (reverted/fixed after Eval 7/8 `check` diagnosis):** Midfield Civilian garrisoning (`Gar=1687`, no `Ungarrison`/`HoldFire`) tanked `urban_desert` to `0%` (fixed -> `33.2%` in `check2v2`, `16 vs 5` Tanks timeout win on seed 105); `47t` Tank standoff missed half its shots (`SIM_MECHANICS <= 40t`), premature 9-Tank `derrick_raid` split weakened main fights, and spotter `too_close` flee dropped vision — all four fixed and verified via 9 free 1v1/2v2 traces (`test` 0 warnings).

## Top Hypotheses for Round 18
1. **Beat `hof:boss` Economy with Coordinated Multi-Angle Pincer + Dedicated Early Derrick Steal:** Baseline vs `hof:boss` (`+20%` income) was `7.4%` (`1.6%` during regression evals). Build a true synchronized pincer hold (wait at 70t out, close simultaneously from `+-45 deg` at `38t` so `hof:boss` eats `>65%` side/rear dmg) paired with a dedicated 1-Infantry + 1-Engineer stealth flank Derrick steal.
2. **Close the 1v1 Spotter-Fire Gap vs `opus_med` (`~6k vs 9-11k dmg`):** Keep 2 dedicated `HoldFire` stealth Infantry strictly inside Forest/Crops on enemy approaches (never pulled back into Tank blobs) and use 1-2 `HoldFire` garrisoned Civilian towers WITH proper `Ungarrison` + `HoldFire` lifecycle.
3. **Close the 1v1/2v2 Scrap Gap (`1872 vs 3284` vs `carbon_med`, `3744 vs 5012` vs `opus_med`):** Audit `Scr` cancellation during skirmishes and add a 4th Engineer once floating `>= 500 cr` with `>= 800 cr` live midfield scrap.
