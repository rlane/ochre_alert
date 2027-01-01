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

## Round 33 Results (60t Tank cannons, 44t Heli vision, new spotting & garrison rules)
- **Pre-R33 baseline note:** All Round 32 numbers (`iron_line 22.4%`, `bastion 18.7%`, `spearhead 27.6%`) were measured under the **old range/spotting rules** (48t Tank cannons, 39t Heli vision, free spotting from Tanks/Engs/bldgs, hidden garrisons).
- **Root causes found in Round 33 traces (seed 101, 1v1, `--max-mins 25`):**
  - `bastion` vs `hof:prev1#stormfront`: had `33T/16I`, `6v0` Derricks, `0` Tank deaths at `t=648s`, then spawn-camped `B`'s last Barracks (`#202`) for **850s** until timeout because `assign_no_overkill_targets` prioritized lone newly spawned Inf/Eng over buildings and `engaged.is_empty()` stayed false.
  - `bastion` vs `hof:prev2#gunline`: `hold_fire=0`, lost `194I` (`138` TankShell) and `22E` (`12` TankShell), Tanks stood only `10t` behind trench instead of `40–60t` standoff.
  - `iron_line` vs `hof:prev2#gunline`: `heli1=None`, lost `33T` (`12` TankShell, `12` HeliRocket, `7` Artillery), old `48/50t` ranges.
  - `spearhead` vs `hof:prev1#stormfront`: won in `180s` (`17I` alive, `0` spotter hits).
- **Changes made:**
  - **`bastion.rs`:** Standoff Tank positioning (`42t` behind dug-in line once enemy Tanks seen, `18t` vs Infantry rushes, `14t` on `Push`/`AllIn`), `HoldFire` strictly on `<= 2` Forest/Crops stealth spotters against Tanks (never starving rifles vs rushes), `broken_wave_push` (`80` ticks after `Defend` clears), earlier `late_push 4:30` / `late_all_in 7:30`, higher post-Factory Infantry target (`22` for spotters/Bazooka mass), quicker Barracks #2, later Factory #2 threshold, `max_gar = 4`, `threat_home = 48t`, `armor_threat = 62t`, relaxed `finish_now` when `my_tanks >= 4`.
  - **`plans.rs`:** Updated `bastion` summary; updated `micro_plan_tanks` & `micro_plan_engineers` & `plan_basic_support` to `60/62/66t` cannon ranges; added spawn-camp finisher (`en_tanks_near == 0 && en_inf_near <= 3 && near_tanks >= 3 -> AttackEntity(bid)`); switched `FormationMove` -> `AttackMove` for `line.len() > 8` so huge Tank waves don't form 165-tile lines; skipped resetting `Stage` standoff moves `< 10t` to preserve gunner bracketing.
  - **`armor.rs` / `infantry.rs` / `engineers.rs` / `air_support.rs`:** Updated `48/50/54t` ranges to `60/62/66t`; disabled `HoldFire` on garrisoned soldiers in `infantry.rs` (buildings no longer grant stealth, only `+5–20%` reach and `3/2` spotter links).
  - **`thoughts.rs`:** Updated `plan_bastion` lines to reflect dug-in spotters + long-range armor + counter-attacks.
- **Verification (`288/512` eval games spent, `1/1` free `final-check`, `helium_high` tests ok):**
  - Paired A/B `bastion` (`screen`, `1v1`, `32g` vs `hof:prev1,hof:prev2` vs `5c9a03d`):
    - Iter 1 (Tank-starving `save_b2`/`save_fac2` + 4 open `HoldFire` + `46/34t` + `mass_ready=3T`): `32.7% -> 19.2%` (`-13.6% ± 5.9%`, `z=-2.30`, reverted).
    - Iter 2 (reverted saving/thresholds, `<=2` stealth spotters, `40/16t`): `32.7% -> 29.4%` (`-3.3% ± 4.8%`, `z=-0.68`) — `hof:prev2 +5.3%`, `hof:prev1 -12.0%`.
    - Iter 3 (gated `42t` standoff + `HoldFire` on `seen_enemy_tank && !rush_alert`, `18t` vs Inf rush): **`32.7% -> 33.9%` (`+1.1% ± 5.5%`, `z=+0.21`)** — `hof:prev2 +0.5%`, `hof:prev1 +1.8%`, **`ahead 46.1% -> 54.8%`**, TO `8 -> 13`.
  - Free `final-check` (after Iter 3) caught `iron_line`/`bastion` lookalike (`buildings 0.7, army 0.4, first attack 0.5, where 1.3`; `iron_line 44.4%`, `bastion 23.3%`, `spearhead 25.0%`).
  - Final `plans` (64g each, `1v1+2v2`, `screen` vs `hof:prev1,hof:prev2`), **3 of 3 different**:
    - `iron_line`: **`29.2% ± 7.6%`** (`15` TO, `ahead 40.9%`, `prev1 44.4%`, `prev2 14.0%`) — Fac `3:45`, 2nd Brk `4:12`, 2nd Fac `6:26`, Inf `60% -> 48%`, 1st atk `7:29`, off-centre `30%`.
    - `bastion`: **`27.8% ± 7.0%`** (`20` TO, `ahead 42.3%`, `prev1 25.2%`, `prev2 30.4%`) — Fac `3:48`, 2nd Brk `4:02`, 2nd Fac `6:10`, Inf `85% -> 80%`, 1st atk `6:06`, off-centre `10%`.
    - `spearhead`: **`18.8% ± 5.8%`** (`4` TO, `ahead 21.2%`, `prev1 25.0%`, `prev2 12.5%`) — Fac `7:46`, 2nd Brk `2:52`, Inf `100% -> 99%`, 1st atk `2:05`, off-centre `11%`.
    - Lookalikes: `iron_line`/`bastion` (`buildings 0.1, army 1.8, first attack 1.5, where 1.5` — different); `spearhead`/`bastion` (`buildings 7.6, army 1.1, first attack 4.8, where 1.2` — different).

## Next-Round Priorities
1. **Lift `spearhead` (`18.8%`, `ahead 21.2%`, weakest plan in final `plans`):** trace `spearhead` vs `hof:prev2#gunline`/`siege` under 60t cannons — fast Infantry waves die without Smoke or earlier Factory transition (`7:46`).
2. **Convert `bastion`'s `42.3%` ahead / `20` TO into decisive wins:** verify `finish_now` triggers when `en_inf_near > 3` around the last Barracks, or add `AllIn` Tank focus override past `t=12m`.
3. **Add `iron_line` anti-air Helipad trigger earlier** (`t_iron_gun` lost `12T` to Heli rockets with `heli1=None`, `prev2 14.0%`!) and check Artillery spread.
