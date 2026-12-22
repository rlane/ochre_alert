# carbon_med — Persistent Engineering Notes (Gemini Carbon Medium)

## Current State (End of Round 10)
- **Files:** `mod.rs`, `planner.rs`, `tactics.rs` (`CARBON_MED_R10_80APM`).
- **Core Identity:** Sub-205s Double-Derrick Factory macro, strict **80-APM** low-churn priority budgeter (`~52–62` mean APM, `18–28` APM headroom, `0` drops across all 1v1 & 2v2 benchmarks), `ca370cd` exact `4x4`/`5x5` footprint snapping + `dac20ca` auto-packup movement, synchronized 1v1/2v2 Vanguard `FormationMove` Tank concaves (`0.65x` glacis + `32.4t` anti-Bazooka standoff + `46.2t` firing back-row step-back), `35.5t` screened Field Combat Medic (`28 HP/s`) + `70 HP/s` Factory Dock Repair (`cda64ca` 100% ejection), and coordinated 2v2 teamwork.

## Round 10 Diagnosis & Breakthroughs (`8/8` evals used, `0` APM drops under **80 APM** cap)
1. **80-APM Churn Elimination (`52.5–62.6` mean APM, `0` drops, `tactics.rs`):**
   - Adapted to `dac20ca` auto-packup by removing separate `Fortify(false)` (`fortify_off`) commands before `Move`/`FormationMove`, saving ~3 APM and 0.3s mobilization latency.
   - Added stationary `FormationMove` arrival-slot deduplication (`!unit.is_moving() && dt < 240`), `AttackEntity`/`Work` target hysteresis (`FldR` ping-pong cut >50%), `lof_sidestep_until` scoping to stop `LOF_BLOCKED <-> AttackEntity` oscillation, sticky post-T2 `sweeper_2_id` (`HoldFire` toggles `119 -> ~16`), and 80-APM rolling headroom thresholds (`ArmyMovement` yields only at `<= 3` tokens so forward marches never starve).
2. **`ca370cd` Exact Footprint Snapping & `cda64ca` 100% Dock Completion (`planner.rs`, `tactics.rs`):**
   - Added `snap_build_center` (`4x4` Barracks/Helipad on whole numbers `x.0`, `5x5` Factory on half-tiles `x.5`) + `footprint_tile_bounds` 1-tile safety ring across 38 spiral rings, and updated `docking_vehicles` retention to `99%` HP.
3. **1v1 `sonnet_high` Matchup Flip (`39.3% -> 69.8%`), Compact-Map Derrick & Anti-Bazooka Standoff:**
   - Separated `real_base_attack` from lone passing scouts (`33..52t`) and removed pre-T2 midfield Civilian Building garrisoning (`Gar=23 -> 0`), symmetricizing compact-map (`192x192`) Derrick discovery (`11019` `d=0 @ 525s, Fac 307s` -> `d=1 @ 82s, Fac 217s`, `691s` win!).
   - Gated pre-T2 non-advancing `early_outbound_probe` rush triggers (`<= 160–190s`) and added rush-aware `close_to_factory_lock` (`>= $1,820`), compact-map 4-Tank first-wave massing, `keeps_enemy_bldg_in_cannon` `32.4t` 1v1 anti-Bazooka standoff, and 1v1 open-tile Rifle fire on small (`<= 6`) screens.
4. **Timeout Closing, Infantry Screen Preservation & 2nd-Factory / Artillery Discipline:**
   - Blocked `ArtilleryCall` from draining `$1,000` out of `saving_second_factory`, required multi-Derrick eco + 50s/fit unlatch for 2nd Factory, preserved a `>= 4`-Infantry screen during T2 scaling (`6–10` post-T2 screen), deduplicated 2v2 `ArtilleryCall` via staggered windows + `MapPingKind::Attack`, prioritized enemy-base `Shroud`/ring recon over empty map corners, and prevented light 1–2 unit raids from yanking deep Vanguards home.

## Round 10 Benchmarks (`ARENA_ROUND=10`, **80 APM**, anchored at `hof_r9_neon = 1900.0`, `0` drops)
- **2v2 `check2v2` vs `hof:prev1` (`hof_r9_neon`) & `#1 neon_high` (4g each):** **`3-0-1` (`90.7%` Score, `100.0%` decisive WR, `+396.0` Elo, `59.3` mean APM, `206.0s vs 228.8s` Fac, `34.0 vs 21.8` Tanks, `71.2 vs 147.8` lost)** (restored post-Eval 7 dual-spotter `HoldFire` merge; verified `1-0-1` on `DesertIndustrial 105` at `56–59` APM).
- **1v1 `mini` (8g) vs `sonnet_high`:** **`4-1-3` (`69.8%` Score, `80.0%` decisive WR, `+145.5` Elo, `62.6` APM; `TemperateTown 100%`, `DesertIndustrial 76.0%`, `SnowyAlpine 74.3%`)** — up from `39.3%` in R9!
- **1v1 `check` (4g) vs `hof:prev1` (`hof_r9_neon`) & `#1 neon_high`:** **`2-2-0` (`50.0%` Score, `+0.0` Elo = `1900.0` level, `54.8` APM, `201.0s vs 223.8s` Fac, `17.0 vs 12.5` Tanks, `1150 vs 800` scrap, `43.0 vs 58.2` lost)**.
- **1v1 `mini` (8g) vs `opus_med`:** **`3-5-0` (`37.5%` Score, `52.5` APM; `50.0%` on `TemperateTown`, `DesertIndustrial`, `SnowyAlpine`; `0-2` on `UrbanRiver 320x320` rush)**.

## Top Hypotheses for Round 11
1. **`320x320` (`UrbanRiver`) River-Bridge Early Tripwire vs `opus_med` 30-Infantry Rush:** Station `Inf #2` at our river bridge mouth at `t=55s` (instead of relying solely on cross-river `observer_id` arrival at `t=135s`) so mass-Infantry rushes on `320x320` maps trigger `pre_t2_inf_goal = 13` before `$2,200` is spent on an undefended `168s` Factory.
2. **`DesertIndustrial` 1v1 Swapped Spawn Derrick Hold:** Keep 1 staging Tank covering our natural Derrick flank at `t=360–450s` when `d=1` so enemy flank waves cannot decap our sole Derrick during midfield armor trades.
