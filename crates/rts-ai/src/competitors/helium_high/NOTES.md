## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` plan dispatch (`plans`, `follow_plan`), decision cadence.
- `plans.rs` — `Playbook` (`IronLine`, `Bastion`, `Spearhead`), `PLANS`, shared helpers (`count_b`, `count_u`, `pick_builder`, `try_place_building`, `try_reverse_tank`, `queue_units`, `plan_basic_rallies`, `micro_plan_engineers`, `micro_plan_tanks`, `plan_basic_support`).
- `defense.rs` — Shared FoW-safe rush & air-fleet detector (`update_defense_memory`, `assess_defense`), `defense_anchor`, `threatened_building_enemy`, `select_home_guards`, `pick_defense_target`, `micro_defense_unit`, `pick_production_target`, `visible_artillery_target`.
- `bastion.rs` — `bastion` plan: fortified Infantry + Civilian garrisons, Factory #1 before Artillery & Barracks #2 (`~4:21`), Tank-backed counter-attacks, central Artillery + Smoke.
- `spearhead.rs` — `spearhead` plan: dual-Barracks flanking Infantry blitz onto enemy production (zero Artillery/garrisons), follow-up Factory Tanks.
- `genes.rs` — 8 tunable thresholds for `iron_line` (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` (`has_build_order_for`) applying deferred `CmdEffect`s only to APM-admitted commands.
- `field.rs` — `16x16` FoW-safe `InfluenceField`, Bayesian unseen-enemy power prior, asymmetric Lanchester math, `nok_nc` focus fire.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild`, gunfire noise log, `danger_zones`, Tank facing inference, `rush_alert_until`, `enemy_heli_count_seen`, `enemy_inf_peak`, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces`, `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — `iron_line` strategic mode machine, Factory-first build order, AA Bazooka scaling, distance-guarded `find_build_site`.
- `engineers.rs` — `iron_line` Engineer micro (50t retreat, pre-Factory recall, build assist, repair, scrap-first salvage, Derricks, auto-mode).
- `infantry.rs` — `iron_line` Infantry micro (lateral scouts, forward garrisons, `HoldFire` spotters, `defense.rs` hook, anti-stealth sweeps).
- `armor.rs` — `iron_line` Tank micro (`<= 10.8t` reverse cone, Factory dock, `nok_nc` focus fire, forward staging, oil-raid wing).
- `air_support.rs` — `iron_line` Helicopter wolfpack helpers, Smoke, Artillery, 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) emitting `plan_<name>` plus `bastion_*`, `rush_alert`, and `spearhead_*` tags.
- `META_STRATEGY.md` — Timeless meta-learning loop, verified sim mechanics, and guardrails.

## Round 32 Results (new Infantry rifle/bazooka rules, Factory `2000 cr`)
- **Pre-R32 baseline note:** All Round 31 numbers (`iron_line 22.2%`, `bastion 19.4%`, `spearhead 42.6%`) were measured under the **old infantry rules** (simultaneous rifle+bazooka, instant trench rockets, `0.28x` Tank shell vs fortified Inf, `2200 cr` Factory).
- **Changes made:**
  - Fixed `COST_FACTORY = 2000.0` (was `2200.0`) in `economy.rs`, `bastion.rs`, `spearhead.rs` (+ doc comment in `engineers.rs`).
  - **Reworked `bastion.rs`** (baseline trace vs `opus_med#siege` seed 101 had Factory at `t=633s`, `2550 cr` spent on Artillery before tech, and `180` Inf lost):
    - Built Factory #1 **before** Artillery and Barracks #2 (`~4:21` avg vs `6:40` old), with pre-Factory Infantry capped at `10–12` and post-Factory `14–16` so Tanks keep rolling.
    - Blocked Artillery reserves until `eff_fac >= 1`.
    - Tightened `threat_home` (`56 -> 44t`), added decisive Tank-backed `broken_wave_push` (`5s` after Defend clears), `late_push` (`6m`), `late_all_in` (`9m`), `strong_lead` requiring `my_tanks >= 3` (fixed `16I/1T` suicide `AllIn` vs `hof:boss`).
    - Paused Factory saving when `base_under_attack` (`< 2000 cr`), recalled forward dug-in soldiers (`> 36t`), and set `max_gar = 0` during base raids (fixed `144s` loss vs `neon_high#rush` with `1687 cr` banked).
    - Enabled `spread_derricks = true`, 2 deterministic early scouts, and skipped `AttackEntity` on enemy buildings when defending Infantry are within `22t` (prevents bazooka lock).
  - **`defense.rs`:** `pick_defense_target` scores close unfortified Infantry (`<= 16.5t`) at `32.0` (above Tank `30.0`, below Heli `42.0`) so defenders switch back to rifles cleanly (`0.45s`).
  - **`spearhead.rs`:** Defends damaged home buildings even at `my_inf >= 16` (unless enemy base is falling), and skips `AttackEntity` on enemy buildings when Infantry defend within `22t`.
  - Updated `plans.rs` summary and `thoughts.rs` `plan_bastion` lines.
- **Verification (`0/512` eval games spent, `1/1` free `final-check`, `test` 8/8 `0` warnings):**
  - Paired A/B vs `c5511f9` (64g `screen`, 1v1+2v2 vs `hof_r31_opus`/`opus_med`): **`3.1% -> 16.2%` (`+13.1% ± 5.2%`, `z = +2.51`, `wins +8`)** — 1v1 `0.0% -> 13.6%` (`+13.6% ± 5.9%`, `z=+2.30`), 2v2 `6.3% -> 18.9%` (`+12.6% ± 8.7%`, `z=+1.45`), `ahead 13.2% -> 27.6%`.
  - `plans` (64g each, 1v1+2v2 `screen` vs `hof_r31_opus`/`opus_med`), **3 of 3 different**:
    - `iron_line`: **`16.4% ± 5.2%`** (`16` TO, `ahead 27.6%`) — Factory `4:33`, 2nd Barracks `4:15`, Inf `59% -> 50%`, 1st atk `7:18`, off-centre `27%`.
    - `bastion`: **`20.7% ± 6.3%`** (`28` TO, `ahead 42.8%`) — Factory `4:21`, 2nd Factory `6:43`, Inf `76% -> 69%`, 1st atk `5:46`, off-centre `5%`.
    - `spearhead`: **`9.4% ± 3.5%`** (`2` TO, `ahead 10.4%`) — Factory `7:46`, 2nd Barracks `2:38`, Inf `100% -> 96%`, 1st atk `2:00`, fwd `50%`, off-centre `14%`, on-base `27%`.
    - Lookalikes: `iron_line`/`bastion` (`army 1.0`, `first attack 1.8`, `where 1.6` — different); `spearhead`/`bastion` (`buildings 6.3`, `army 1.6`, `first attack 4.4`, `where 1.9` — different).
- **Round 32 traces (seed 101, 1v1):**
  - Pre-edit `bastion` vs `opus_med#siege`: TIMEOUT 1500s, Fac `633s`, lost `180I/10T/15E`.
  - Pre-edit `spearhead` vs `opus_med#siege`: LOST `169s` (base race, `28I` alive, `0` bldgs).
  - Pre-edit `iron_line` vs `opus_med#siege`: WON `931s`, Fac `142s`, lost `19T` (`17` Artillery).
  - Mid-edit `bastion` vs `hof:boss`: LOST `746s` (Fac `240s`, killed `11T/5H`, stole `1` Derrick; fixed `16I/1T` `AllIn` afterward).
  - Mid-edit `bastion` vs `neon_high#rush`: LOST `144s` (`1687 cr` banked; fixed `base_under_attack` pause + recall afterward).

## Next-Round Priorities
1. **Fix `spearhead` vs `opus_med` under the new Infantry rules (`9.4%`, `ahead 10.4%`):** trace `spearhead` vs `opus_med#siege`/`gunline` — early `2:00` Infantry blitz loses sharply to fortified/mixed Infantry now that bazookas lock out rifles; add faster Barracks #2/`~14` Inf wave timing or Smoke/early Factory transition when repelled.
2. **Cut `bastion`'s `28/64` timeouts while ahead `42.8%`:** push `bastion`'s Factory #1 even slightly earlier (`~3:30`) or increase Tank follow-through once `my_tanks >= 3`, and verify `iron_line`/`bastion` `army` separation stays well above `1.0` (e.g., check why `iron_line` showed 2nd Barracks `4:15` and `59%` Inf!).
3. **Audit `iron_line` Artillery losses & `Factory 4:33`:** trace why `iron_line` averaged `Factory 4:33` and `2nd Barracks 4:15` in `screen` (vs `142s` on seed 101!) and add Tank spread/dodge against enemy Artillery (`17` of `19` Tank losses on seed 101).
