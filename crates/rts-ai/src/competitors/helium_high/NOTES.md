## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` plan dispatch (`plans`, `follow_plan`), decision cadence.
- `plans.rs` — `Playbook` (`IronLine`, `Vanguard`, `Spearhead`), `PLANS`, shared helpers (`count_b`, `count_u`, `pick_builder`, `try_place_building`, `try_place_building_dir`, `try_reverse_tank`, `queue_units`, `plan_basic_rallies`, `micro_plan_engineers`, `micro_plan_tanks`, `plan_basic_support`).
- `defense.rs` — Shared FoW-safe rush & air-fleet detector (`update_defense_memory`, `assess_defense`), `defense_anchor`, `threatened_building_enemy`, `select_home_guards`, `pick_defense_target`, `micro_defense_unit`, `pick_production_target`, `pick_finish_target`, `visible_artillery_target`.
- `vanguard.rs` — `vanguard` plan: nonstop Infantry screen (`12` 1v1 / `10` 2v2) into safe backline Helipad gunships (Bayesian power gate) and follow-up Factory Tanks.
- `spearhead.rs` — `spearhead` plan: dual-Barracks flanking Infantry blitz onto enemy production, follow-up Factory Tanks.
- `genes.rs` — 8 tunable thresholds for `iron_line` (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` (`has_build_order_for`) applying deferred `CmdEffect`s and tracking admitted `QueueUnit(Engineer)` in `eng_queued_ticks`.
- `field.rs` — `16x16` FoW-safe `InfluenceField`, Bayesian unseen-enemy power prior, asymmetric Lanchester math, `nok_nc` focus fire.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild`, `eng_queued_ticks` / `eng_in_flight()`, gunfire noise log, `danger_zones`, Tank facing inference, `rush_alert_until`, `enemy_heli_count_seen`, `enemy_inf_peak`, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces`, `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — `iron_line` strategic mode machine (sticky `Defend`, finish lock), Factory-first build order, 2v2-scaled `early_inf_wave` (`8` pre-Fac Inf), earlier `Factory #2` trigger.
- `engineers.rs` — Shared Engineer micro (`recall_for_factory` param, `1720 cr` recall gate before 3rd Derrick, `threat > 5` build-assist guard, scrap-first salvage, Derricks).
- `infantry.rs` — Infantry micro (remote-garrison `Ungarrison` on `Defend`, `cap=3` before Tanks, no `HoldFire` on rushes/without Tank support, anti-stealth sweeps, `pick_finish_target`).
- `armor.rs` — Tank micro (reverse cone, Factory dock, wider `LOF_BLOCKED` sidestep/spacing, `nok_nc` focus fire, forward staging, `pick_finish_target` closing, oil-raid wing).
- `air_support.rs` — `iron_line` Helicopter wolfpack helpers (`pick_finish_target` closing), Smoke, Artillery, 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) emitting `plan_<name>` plus `vanguard_*`, `rush_alert` (early-game gated), and `spearhead_*` tags.
- `META_STRATEGY.md` — Timeless meta-learning loop, verified sim mechanics, and guardrails.

## Round 37 Results
- **Root causes found (`trace --micro`):**
  - **`vanguard` idle Barracks (`60-230s`) & unsafe Helipad bypass:** `base_inf = 8` froze Barracks with `1,820 cr` unspent at `t=120s` vs `19-20` Inf (`hof:prev1#siege`, `neon_high#rush`); `budget < 1850.0` bypass placed `Helipad #71` at `139s` directly into `rush_alert` (`t=120s`).
  - **Remote garrison trap (`vanguard` vs `hof:prev2`):** all `8` Infantry sat stuck garrisoned (`g8`) while the base fell at `290s`, and `step_spotter` enabled `HoldFire` without Tank support during rushes.
  - **Midgame/2v2 & finishing bugs:** `vanguard::update_mode` ignored `field.bayesian_enemy_power`; `defense.rs` (`assess_defense`/`update_defense_memory`) and `vanguard.rs` counted combined 2v2 enemy Inf against 1v1 thresholds; `pick_finish_target()` required `en_tanks_near == 0` (blocked by 1 lone Tank); `engineers.rs` recalled `vanguard` Engineers for Factory before Helipad and before Derrick #3.
- **Changes made:**
  - **`vanguard.rs`:** Train `12` Inf (`10` in 2v2) nonstop before `Helipad`, removed `budget < 1850` bypass, raised rush cap to `22` (2v2-scaled `en_inf_cnt`/`enemy_inf_peak`), built `Barracks #2` sooner under home siege (`120s`), switched `update_mode` to `field.bayesian_enemy_power`, prioritized `Heli #2` after `Factory` + `2` Tanks, passed `recall_for_factory = has_pad`.
  - **`infantry.rs` / `engineers.rs` / `defense.rs` / `economy.rs`:** Added `Ungarrison` when remote building isn't under attack during `Defend`, capped civilian garrison at `3` before Tanks, disabled `HoldFire` during rushes or without Tank support, added `recall_for_factory` param (`1720 cr` before 3rd Derrick) and `threat > 5` guard in `try_assist_build`, added `overwhelm_last` in `pick_finish_target()` (`en_tanks_near <= 1`), scaled 2v2 rush thresholds in `defense.rs`/`economy.rs` and raised `iron_line` `early_inf_wave` pre-Fac floor (`6 -> 8`).
- **Verification (`240/512` eval games + `1/1` free `final-check`, exit `0`):**
  - `trace` (`vanguard` seed 101): vs `hof:prev2` **LOSS `290s` -> WIN `949s`** (`27T/2H/4D`); vs `neon_high#rush` **LOSS `174s` -> TO `1500s`**; vs `hof:prev1#siege` **`8I/1820 cr` -> `14I/1340 cr` at `120s` (`218s -> 302s`)**.
  - `ab --plan vanguard` (`1v1+2v2 screen`, `64g` vs `hof:prev1,hof:prev2`): **`22.1% -> 28.4% (+6.3% ± 6.3%, z=+1.01, +4w; ahead 27.5% -> 37.0%)`** (`1v1 28.2% -> 40.8%`, `2v2 16.0% -> 16.1%`).
  - `ab --plan vanguard` (`1v1 screen`, `32g` vs `exp:flanker,bot:neon_high`): **`15.7% -> 31.4% (+15.7% ± 6.5%, z=+2.40, +5w)` [IMPROVED]**.
  - `ab --plan iron_line` (`1v1 screen`, `32g` vs `hof:prev1,hof:prev2`): **`34.7% -> 44.4% (+9.7% ± 8.1%, z=+1.20, +3w)`** (`hof_r36_opus 25.0% -> 44.7%`).
  - `plans` (`1v1 screen`, `16g` each vs `hof:prev2`): **3 of 3 different** — `vanguard 69.0%`, `iron_line 44.1%`, `spearhead 31.2%`.
  - `final-check` (`1v1+2v2`, `64g` each vs `hof_r36_opus`/`opus_med`, **PASSED**): **3 of 3 different** — `iron_line 22.8% ± 7.0%` (`18` TO, ahead `36.0%`), `spearhead 21.9% ± 4.5%` (`0` TO), `vanguard 9.4% ± 3.5%` (`12` TO, ahead `17.7%`; up from `0.2%` in R36); `2/2` overall `22.4% -> 16.4%` (`-6.0% ± 5.2%`, `z=-1.14`, 1 unique 1v1 + 1 unique 2v2 loss on duplicate anchor).
  - `test`: 8/8 `helium_high` checks pass (0 warnings; 2 cross-bot restore tests need `bot_carbon_med` feature).

## Next-Round Priorities
1. **Speed up `vanguard` `Factory #1` (`6:14 -> ~4:00` in `final-check`) and `2v2` scaling (`16.1%` vs `40.8%` in 1v1):** after `Helipad #1` starts, keep Barracks from building `2nd Barracks` unless base takes real damage so `Factory #1` lands much faster against Tanks.
2. **Convert `iron_line` / `vanguard` timeouts vs `opus_med` (`18` / `12` TO, ahead `36.0%` / `17.7%`):** tune `Artillery` reserve and `HoldFire` spotter push so Tank leads turn into kills.
3. **Speed up `spearhead` `Factory #1` (`7:39 -> ~4:30`):** keep its `1:58` Infantry blitz (`0` TO) while transitioning earlier into armor for 2v2 and `hof:prev2`.
