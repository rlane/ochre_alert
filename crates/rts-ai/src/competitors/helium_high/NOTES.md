## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` plan dispatch (`plans`, `follow_plan`), decision cadence.
- `plans.rs` — `Playbook` (`IronLine`, `Vanguard`, `Spearhead`), `PLANS`, shared helpers (`count_b`, `count_u`, `pick_builder`, `try_place_building`, `try_reverse_tank`, `queue_units`, `plan_basic_rallies`, `micro_plan_engineers`, `micro_plan_tanks`, `plan_basic_support`).
- `defense.rs` — Shared FoW-safe rush & air-fleet detector (`update_defense_memory`, `assess_defense`), `defense_anchor`, `threatened_building_enemy`, `select_home_guards`, `pick_defense_target`, `micro_defense_unit`, `pick_production_target`, `visible_artillery_target`.
- `vanguard.rs` — `vanguard` plan: fast dual-Barracks central Infantry siege with Civilian garrisons and Smoke into midgame Factory Tanks.
- `spearhead.rs` — `spearhead` plan: dual-Barracks flanking Infantry blitz onto enemy production (zero Artillery/garrisons), follow-up Factory Tanks.
- `genes.rs` — 8 tunable thresholds for `iron_line` (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` (`has_build_order_for`) applying deferred `CmdEffect`s only to APM-admitted commands.
- `field.rs` — `16x16` FoW-safe `InfluenceField`, Bayesian unseen-enemy power prior, asymmetric Lanchester math, `nok_nc` focus fire.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild`, gunfire noise log, `danger_zones`, Tank facing inference, `rush_alert_until`, `enemy_heli_count_seen`, `enemy_inf_peak`, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces`, `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — `iron_line` strategic mode machine, Factory-first build order (rush-safe Infantry spending), AA Bazooka scaling, distance-guarded `find_build_site`.
- `engineers.rs` — `iron_line` Engineer micro (retreat, pre-Factory recall, build assist, repair, scrap-first salvage, Derricks, auto-mode).
- `infantry.rs` — `iron_line` Infantry micro (lateral scouts, forward garrisons, `HoldFire` spotters, `defense.rs` hook, anti-stealth sweeps).
- `armor.rs` — `iron_line` Tank micro (reverse cone, Factory dock, `nok_nc` focus fire, forward staging, oil-raid wing).
- `air_support.rs` — `iron_line` Helicopter wolfpack helpers, Smoke, Artillery, 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) emitting `plan_<name>` plus `vanguard_*`, `rush_alert`, and `spearhead_*` tags.
- `META_STRATEGY.md` — Timeless meta-learning loop, verified sim mechanics, and guardrails.

## Round 34 Results
- **Root causes found in diagnostics & traces:**
  - `iron_line` vs `neon_high#rush` (`s101`): entered `Defend` with `5I/0T/0H` and `1956 cr`, then still placed `Factory #62` in front of 11 rushing Infantry (`Factory #62` destroyed at `t=148s`).
  - `bastion` vs `exp:rush` (`s101`): spent `1700 cr` on two Artillery calls while at `0–1` Tanks (`33` units lost by `t=408s`, destroyed at `t=654s`).
  - `sky_lance` (Helipad-first prototype): `0.2%` (Factory delayed to `6:05`), `22.0%` (`43.8%` vs `hof:prev1`) without Helipad stall, `9.4%` when saving for Helipad after Factory (`Helipad 6:45`).
  - `pincer` (dual-Factory prototype): `9.4%`, looked like `iron_line` (`0.7/0.3/0.1/0.8`) because early rush defense raised Infantry to `46%` and saving for `Factory #2` stalled Tank #3–6.
  - `vanguard` (dual-Barracks siege prototype): `6.2%` vs `hof:prev1` (1 win), `0.2%` vs `hof:prev2` (2 TO) — trained `133–169` Inf with only `0.9–2.6` Tanks and delayed `Factory #1` to `325–403s`/`none`.
- **Changes made:**
  - **`defense.rs`:** Early rush radius `78t -> 92t` (`< 210s`), added early rifle/bazooka gunfire noise trigger, lowered `enemy_inf_total` threshold `5 -> 4`, fixed 2v2 `rush_floor` cap (`18 -> 24` vs 1v1 `22`).
  - **`economy.rs`:** Fixed Factory-reserve hoarding during `< 220s` rushes (`real_rush` includes `posture.rush_alert && live_tanks < 2`), ignore `pending_build` Factory cost when Infantry defense is short, added emergency Barracks #2 trigger (`enemy_inf_near >= 4 || enemy_inf_peak >= 8`), raised rush `target_inf` cap.
  - **`spearhead.rs`:** Added `< 200s` `Defend` trigger on `enemy_inf_near >= 3`, stopped tech credit holding during `rush_alert` when Infantry is below `desired_inf.max(18)`.
  - **`vanguard.rs` (replaced `bastion.rs`):** Dual-Barracks central Infantry siege with forward Civilian garrisons and Smoke into Factory Tanks (no pre-Factory Artillery). Tuned post-eval to rush `Factory #1` right after `Barracks #2`, cap Infantry to `16` after `fac_done`, and hold Infantry waves behind `2+` Tanks if enemy armor is seen.
  - **`plans.rs` / `mod.rs` / `thoughts.rs`:** Replaced `Bastion` with `Vanguard` (`plan_vanguard`, `vanguard_hold`, `vanguard_surge`), widened `micro_plan_tanks` spawn-camp finisher (`en_inf_near <= 3 -> <= 6`).
- **Evals (`512/512` games spent + `1/1` free `final-check`):**
  - `plans` (`screen`, `1v1`, `32g` each vs `hof:prev1,hof:prev2`):
    - `iron_line`: **`34.4% ± 10.9%`** (`1` TO, `ahead 36.0%`, `prev1 50.0%`, `prev2 18.8%`).
    - `spearhead`: **`28.1% ± 10.2%`** (`1` TO, `ahead 29.6%`, `prev1 50.0%`, `prev2 6.2%`).
  - `vanguard` (pre-Factory-cap edit, `screen`, `1v1`, `16g` each): `6.2%` vs `prev1` (1W/14L/1TO), `0.2%` vs `prev2` (0W/14L/2TO).
  - `final-check` (`screen`, `1v1+2v2`, `64g` each vs `hof:prev1`/`carbon_med`), **3 of 3 different** (failed plans gate on `vanguard` < `30.0%`):
    - `iron_line`: **`40.8% ± 7.9%`** (`6` TO, `ahead 45.0%`) — Fac `5:23`, 2nd Brk `3:03`, Helipad `7:58`, Inf `80% -> 65%`, 1st atk `7:50`, off-centre `38%`.
    - `spearhead`: **`25.0% ± 7.1%`** (`2` TO, `ahead 26.0%`) — Fac `never`, 2nd Brk `3:17`, Inf `100% -> 100%`, 1st atk `2:11`, off-centre `10%`.
    - `vanguard`: **`9.4% ± 4.7%`** (`0` TO, `ahead 9.4%`) — Fac `6:28`, 2nd Brk `1:21`, Inf `100% -> 96%`, 1st atk `7:34`, off-centre `17%` (distinct vs both: `1.7/1.8/1.7` vs `iron_line`, `2.7/6.9/1.5` vs `spearhead`).

## Next-Round Priorities
1. **Fix `vanguard`'s `9.4%` (`1st atk 7:34` with `96%` Inf!):** removing the `(!mem.seen_enemy_tank || my_tanks >= 2)` Push gate lets `vanguard` attack around `~3:30-4:15` (before enemy Tanks mass), AND compare running `vanguard` with `iron_line`'s `economy.rs` rush-safe Factory timing (`40.8%`!).
2. **Improve `iron_line` and `spearhead` vs `hof:prev2#gunline` (`18.8%` / `6.2%`):** address `gunline` Tank+Heli scaling and early Derrick steals (`3.2–4.0` caps).
3. **Audit `eng_lost` (`6–9/match` on `vanguard`)** and check whether `try_prefactory_recall` delays Derrick #3 in `iron_line`.
