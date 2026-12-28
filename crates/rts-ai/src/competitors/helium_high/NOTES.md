## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` plan dispatch (`plans`, `follow_plan`), decision cadence.
- `plans.rs` — `Playbook` (`IronLine`, `Bastion`, `OilRaids`), `PLANS`, shared helpers (`count_b`, `count_u`, `pick_builder`, `try_place_building`, `try_reverse_tank`, `queue_units`, `plan_basic_rallies`, `micro_plan_engineers`).
- `defense.rs` — Shared FoW-safe rush & air-fleet detector (`update_defense_memory`, `assess_defense`), `defense_anchor`, `threatened_building_enemy`, `select_home_guards`, `pick_defense_target`, `micro_defense_unit`, `pick_production_target`, `visible_artillery_target`.
- `bastion.rs` — `bastion` plan: mass Barracks, Civilian garrisons, fortified Bazooka trenches, early `Visible`-only Artillery & Smoke, Factory deadlock fix + production-targeting Tank finish.
- `oil_raids.rs` — `oil_raids` plan: Infantry home core guarding production + split outer-Derrick raiding packs, sticky `Defend`, Factory #1/#2/#3 ramp, `AllIn` collapse onto enemy production.
- `genes.rs` — 8 tunable thresholds for `iron_line` (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` (`has_build_order_for`) applying deferred `CmdEffect`s only to APM-admitted commands.
- `field.rs` — `16x16` FoW-safe `InfluenceField`, Bayesian unseen-enemy power prior, asymmetric Lanchester math, `nok_nc` focus fire.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild`, gunfire noise log, `danger_zones`, Tank facing inference, `rush_alert_until`, `enemy_heli_count_seen`, `enemy_inf_peak`, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces`, `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — `iron_line` strategic mode machine (earlier `AllIn` finish), Factory-first build order with tighter real-rush defer, AA Bazooka scaling, distance-guarded `find_build_site`.
- `engineers.rs` — `iron_line` Engineer micro (50t retreat, pre-Factory recall, build assist, repair, scrap-first salvage, Derricks, auto-mode).
- `infantry.rs` — `iron_line` Infantry micro (lateral scouts, forward garrisons, `HoldFire` spotters, `defense.rs` hook, anti-stealth sweeps).
- `armor.rs` — `iron_line` Tank micro (`<= 10.8t` reverse cone, Factory dock, `nok_nc` focus fire, forward staging, oil-raid wing).
- `air_support.rs` — `iron_line` Helicopter wolfpack helpers, Smoke, Artillery, 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) emitting `plan_<name>` plus `bastion_*`, `rush_alert`, and `raids_*` tags.
- `META_STRATEGY.md` — Timeless meta-learning loop, verified sim mechanics, and guardrails.

## Round 30 Results (`384/512` eval games, `test` 8/8 `0` warnings, commit `8440345`)
- **Shared `defense.rs`:** stopped `rush_alert` from firing on Helicopter damage with `peak inf 0` (verified vs `opus_med#gunline` — silent until `t=341s`!), added `pick_production_target` (prefers `Helipad` under air alert, else `Factory`/`Barracks`) so all plans focus-fire one production building to beat 40% combat repair.
- **`bastion` (major gunship finisher win + Factory deadlock fix):**
  - Fixed infinite `rush_alert` 0-reserve deadlock that caused `0` Factories in a 17-min `neon_high#rush` trace (`183` Inf lost to TankShells), fixed `guard_move` resetting `last_inf_group_tick` (which starved `mobile`), kept Infantry fortified vs Tanks/Helis (restored AA wall), added sticky `Defend` (`180t`) and Tank `AttackEntity` onto enemy production (`Helipad` first vs gunships).
  - Enemy sees (`final-check 1/2`): Factory `7:42`, 2nd Barracks `3:25`, Inf `100% -> 96%`, first attack `3:30` (`3%` off center, `25%` base).
  - Wins: fortified Bazookas + `Visible`-only Artillery break waves/Helis (`21` Arty kills in `siege` trace), then Factory Tanks & Infantry collapse onto production.
  - Final attack trigger: `late_all_in` (`t>=11m` with `4T`/`18I`), `strong_lead` (`t>=220s`), or `broken_wave_push` exiting `Defend`.
  - Scores: 1v1 `screen` `ab` vs `siege`/`rush`/`gunship`: `30.3% -> 31.4% (+1.2% ± 4.7%, wins +5)` — **`exp:gunship` `60.1% -> 72.8% (+12.7%, wins +6!)`**, `siege` `15.3%`, `rush` `6.2%`. `final-check 1/2` (1v1+2v2 vs `hof_r29_opus`/`opus_med`): **`30.5% ± 6.3%`** (up from `19.9%` R29).
- **`oil_raids` (rebuilt with home Infantry core + sticky `Defend` + `AllIn` collapse):**
  - Fixed 5s `Push <-> Defend` thrash, retained dedicated Infantry home core guarding production (separate `UnitOrders` cooldown), capped Engineers at 2 early/alerted (4 -> 1 Eng lost vs `siege`), rebuilt `AllIn` so BOTH Infantry & Tanks collapse onto `pick_production_target`, removed `$2987 cr` Factory float.
  - Enemy sees (`final-check 1/2`): Factory `6:02`, 2nd Barracks `4:15`, 2nd Factory `7:31`, Inf `78% -> 72%`, first attack `2:24` (`18%` off center).
  - Wins: home core holds while split packs steal outer Derricks, then collapses onto enemy production on oil edge (`my_d >= en_d + 1` & `4T`), mass (`6T`), or `t>=10m`.
  - Beaten by: `opus_med#siege` (`b=0` before Factory) and `gunline` (`6:02` Factory too late vs `2:39` Tank timing).
  - Scores: 1v1 `screen` `ab` vs `siege`/`rush`/`gunship`: **`6.2% -> 10.4% (+4.2% ± 2.9%, z=+1.43, wins +2)`** (`gunship` `18.8%`, `rush` `6.2%`, `siege` `6.2%`). `final-check 1/2`: **`12.5% ± 5.9%`** (FAILED gate vs `37.5%` `iron_line`: needs `27.5%`).
- **`iron_line` (tighter rush defer + earlier `AllIn` finish):**
  - Tightened `real_rush` to require `enemy_inf_near >= 1` on building damage, bumped early wave Inf floor (`3 -> 4/5/6`), lowered `late_all_in` (`19m -> 12m`, `6` armor/air).
  - Enemy sees (`final-check 1/2`): Factory `4:25`, Helipad `7:58`, 2nd Barracks `4:15`, 2nd Factory `7:02`, Inf `61% -> 48%`, first attack `7:29` (`28%` off center).
  - Scores: 1v1 `screen` `ab` vs `siege`/`rush`/`gunship`: `15.7% -> 14.1% (-1.6% ± 2.5%, z=-0.64)` (`gunship` `24.8%`, `rush` `12.5%`, `siege` `5.0%`). `final-check 1/2`: **`37.5% ± 5.4%`** (strongest plan vs `hof_r29_opus`/`opus_med`, up from `13.7%` R29!).
- **Distinctness (`final-check 1/2`):** **`3 different plan(s) of 3`** (`iron_line`/`oil_raids`: bldgs `2.7`, army `1.4`, first atk `6.3`; `bastion`/`oil_raids`: bldgs `2.8`, army `1.3`, where `1.4`).

## Next-Round Priorities
1. **Replace or radically accelerate `oil_raids` (`12.5%` vs `opus_med`, `10.4%` vs threats):** `6:02` Factory + `2:24` unfortified raids lose to both `siege` and `gunline`; either push Factory to `~3:15` (fast-raiding Tank packs with `HoldFire` core) or pivot to an early `Helipad` / `Civilian` garrison ambush plan so all 3 plans exceed `30%`.
2. **Keep `bastion` `rush` win (`18.8%`) AND `gunship` win (`72.8%`):** once `mem.seen_enemy_tank` is true, lower `target_inf` (`28 -> 20`) and pull Factory forward to `t=200s` (without changing Tank-free `gunship` AA behavior!).
3. **Prune/split >120-line functions:** `bastion.rs::micro_bastion_infantry`, `economy.rs::plan_production`, `plans.rs::micro_plan_engineers`.
