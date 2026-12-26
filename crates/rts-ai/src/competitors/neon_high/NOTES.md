# neon_high — Persistent Engineering Notes (Gemini Neon High)

## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation}`
- `genes.rs` — 11-gene `Params` table (`genes!` macro) for offline evolution
- `genome.json` — shipped evolved genome values (never hand-edit)
- `helpers.rs` — math/range queries (`dist_sq`, `in_r`, `step_along`, `min_score`) and `PlayerCommand` builders (`push_*`)
- `state.rs` — `TacticalMemory`, `EnemyIntel`, `PendingBuild`, `last_repair_target`; `refresh`, `sync_unit_and_intel_caches`, `update_sector_and_helipad_latch`, `update_contested_civ_buildings`
- `intel.rs` — strategic intel and wave controller; `update_enemy_intel`, `refresh_artillery_target`, `update_wave_commitment`
- `geo.rs` — map geometry, stealth cover, and targeting; `staging_point`, `natural_scout_waypoints`, `pick_exploration_target`, `pick_ground_combat_target`, `siege_arc_point`, `find_stealth_cover_near`, `vanguard_tank_centroid`
- `build_site.rs` — tech tree and crowded-map placement; `TechFocus`, `desired_next_building`, `find_build_site_with_fallback`
- `planner.rs` — adaptive macro unit production; `plan_production`, `compute_early_defense`, `compute_tech_reserve`
- `support.rs` — off-map support (incl. retreat Smoke) and team pings (`Attack`/`Defend`/`Repair`); `micro_support_abilities`
- `engineers.rs` — Engineer micro; `micro_engineers`, `micro_engineer_evasion`, `micro_engineer_build_or_prestage`, `collect_repair_and_derrick_targets`, `find_safe_scrap_target`, `compute_first_fac_recalls`, `try_field_repair_tank`, `try_assign_derrick`, `flush_engineer_batches`
- `infantry.rs` — Infantry micro; `micro_infantry`, `assign_infantry_scouts`, `micro_derrick_scout`, `micro_infantry_cover_and_aa`, `micro_infantry_support_and_siege`, `flush_infantry_movement`
- `tanks.rs` — Tank micro; `micro_tanks`, `micro_tank_survival`, `micro_tank_offense`, `micro_tank_secondary`, `flush_tank_movement`
- `helicopters.rs` — Helicopter micro; `micro_helicopters`, `safe_heli_standoff`
- `thoughts.rs` — live match commentary (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 16 Changes (2v2 Synchronization, Territory Presence, Frontal Concaves, Stealth Spotters & Scrap)
1. **2v2 Wave Synchronization & Anti-Trickle (`intel.rs`, `tanks.rs`, `geo.rs`, `genes.rs`, `state.rs`):**
   - Removed the `heavy_loss_2v2` bug (checked own `at <= 4` instead of team tanks, aborting winning team fights) and fixed the `join_ally` 6-Tank ping-pong trickle loop (now requires combined team mass `>= team_min - 2`).
   - Raised `team_wave_min_tanks` default `22 -> 24` (`16..=34`, overriding stale R15 evolved `18`) and widened 2v2 `enemy_tank_pack_est` cluster radius to `105t`.
   - Anchored 2v2 `staging_point` to the team Factory centroid, unified 2v2 vanguard targeting and `shared_focus_id` across ally Tanks, added pre-contact 2v2 teammate link-up (`wait_ally`), added river-safe 20-deg wing pincer flanking, and lowered active-battle 2v2 `combat_dock_hp` (`-0.18`, `[0.32, 0.50]`) so Tanks stay in the team firing line.
2. **Territory-Over-Time, Frontal-Armor Concaves & Stealth Spotters (`geo.rs`, `tanks.rs`, `infantry.rs`, `genes.rs`, `planner.rs`, `support.rs`):**
   - Raised `midfield_stage_frac` default `0.56 -> 0.72` (`0.45..=0.95`, overriding R15 evolved `0.362` that scored `0` under R16 territory scoring), with `+0.08` creep when strong.
   - Deployed `FormationMove` frontal-armor concaves on staging defense (`39t` standoff vs approaching Tanks instead of single-file `AttackMove`), retreats (`urgent_mv` facing nearest enemy Tank), and attack approaches (`d < 105t`), and stopped staging packs from chasing outnumbered enemy clusters.
   - Added sticky `HoldFire` stealth Infantry spotters snapped into Forest/Crops (`find_stealth_cover_near`) aimed at incoming enemy Tanks/shells, increased attacking Infantry Tank standoff `23t -> 29.5t`, trimmed excess 2v2 Infantry (`72.2 -> 56.5`), and enabled opportunistic retreat `SmokeCall`.
3. **2v2 Derricks, Tactical Engineer Kiting & Post-Fight Scrap (`engineers.rs`, `geo.rs`, `state.rs`):**
   - Fixed 2v2 wing scout duplicate `center_glimpse` waste, fixed `try_assign_derrick` 165-tick delay via `last_repair_target`, replaced symmetric `ally_on` deadlock with lead-priority split (and quiet-flank Derrick steals), and increased Factory pre-walk `safe_disc` cap (`90 -> 140`).
   - Replaced full-map retreat-to-home in `micro_engineer_evasion` with 24t tactical kiting aligned to shielded scrap clearance, fixed the idle Engineer rally bug (now stages 22t behind `staging_point`, `<= 0.62` toward center), widened field-repair search `24t -> 42t`, and allowed post-battle midfield Shroud scrap reclamation.

## Round 16 Verification (`ARENA_ROUND=16`, `--max-mins 25`, 8/8 evals, 0 drops, 0 warnings)
- **2v2 `eval --b bot:carbon_med --suite mini` (64g):** **`26.3% -> 43.6%` (`+17.3%` / `+133.6 Elo`)**, `A Wins 8 -> 21` (`2.6x`), Decisive WR `17.8% -> 41.2%`; `Alpine 30.4% -> 32.6%`, `Urban 22.8% -> 50.8%`, `Farmland 25.8% -> 47.6%`; Territory `814 -> 1880 cr` (vs `1086`), Derricks `14567 vs 13556 cr`, Units Lost `161.6 -> 136.3` (`-25.3`), Flank% `43.5% -> 41.7%` (vs `45.5%`), Scrap `2647 -> 2825 cr`.
- **1v1 `check` vs `hof:prev1` / `opus_med` (32g):** **`23.4% -> 39.8%` (`+16.4%` / `+133.8 Elo`)**, `A Wins 2 -> 10` (`5.0x`), Decisive WR `9.1% -> 37.0%`; `Urban 16.6% -> 43.8%`, `Farmland 10.7% -> 45.2%`; Territory `373 -> 909 cr` (vs `407`), Scrap `1700 -> 2156 cr`, Flank% `54.1% -> 47.0%` (vs `50.9%`), Spotter `8606 -> 9884 dmg`.
- **2v2 `check2v2` vs `hof:prev1` / `opus_med` (32g):** **`39.0%`** (`6W-15L-11TO`, **Timeout Edges `11-0`**, `Farmland 48.7%`, `Urban 40.0%`), Territory `1378 vs 605 cr`, Units Lost `127.8` (fewer than `opus_med` `137.6`), Scrap `3169 cr`, Spotter `22244 vs 22452 dmg`.
- **Exploiters (free `trace`, seed 101):** 2v2 vs `exp:flanker` decisive WIN `t=706s` (terr `2179 vs 707`, flank `36.3%`); 1v1 vs `exp:ambush` decisive WIN `t=591s` (terr `939 vs 509`).
- **What hurt (fixed in B2/B3):** Sending 2v2 pre-Factory Engineers to explore + symmetric `ally_on` delayed Factories (`188.2s`); un-throttled `HoldFire` (`22k` cmds) + `Scrap` pings (`4.6k`) burned APM; staging idle Engineers at `0.75` killed 39.3 Engs; `eng_pool = avail` blocked 1v1 `early_3rd_eng`.

## Top Hypotheses for Round 17
1. **Close the remaining 2v2 Scrap & `FldR` gap (`2825 vs 5169 cr`, `3503 vs 5802 FldR` vs `carbon_med`):** Audit why `Scr` cmds (`12914`) still outnumber `carbon_med` (`9351`) while collecting less — likely Engineers re-targeting or turning back right before the 1.5s salvage completes, plus allowing Engineers to actively follow victorious push waves (`is_atk`) 30t behind the Tanks.
2. **Cut 2v2 1st Factory (`184.9s -> 175s`) & Alpine Village 2v2 (`32.6%` vs `carbon_med`, `30.1%` vs `opus_med`):** Investigate why `Alpine` lags `Urban`/`Farmland` (river bridge bottlenecks + 2nd Factory completion at `196s` when one teammate captures both early Derrick bounties); test asymmetric early Derrick bounty sharing / earlier Factory builder recall.
3. **Active Midfield Civilian Garrisons (`Gar=0`) & Off-Map Artillery/Smoke (`Arty=0-3, Smk=0`):** Garrison 1-2 Infantry in midfield Civilian towers/blocks for `+15-20%` vision/range, and trigger Artillery on enemy 2v2 Tank concaves when floating `>= 1000 cr` (e.g., when supply-capped or between waves).
