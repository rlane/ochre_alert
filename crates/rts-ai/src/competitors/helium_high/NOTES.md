## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` plan dispatch (`plans`, `follow_plan`), decision cadence.
- `plans.rs` — `Playbook` (`IronLine`, `Vanguard`, `Spearhead`), `PLANS`, shared helpers (`count_b`, `count_u`, `pick_builder`, `try_place_building`, `try_place_building_dir`, `try_reverse_tank`, `queue_units`, `plan_basic_rallies`, `micro_plan_engineers`, `micro_plan_tanks`, `plan_basic_support`).
- `defense.rs` — Shared FoW-safe rush & air-fleet detector (`update_defense_memory`, `assess_defense`), `defense_anchor`, `threatened_building_enemy`, `select_home_guards`, `pick_defense_target`, `micro_defense_unit`, `pick_production_target`, `pick_finish_target`, `visible_artillery_target`.
- `vanguard.rs` — `vanguard` plan: Infantry-first screen into backline Helipad gunship wing (`micro_vanguard_helis`) raiding flanks/Engineers into follow-up Factory Tanks.
- `spearhead.rs` — `spearhead` plan: dual-Barracks flanking Infantry blitz onto enemy production, follow-up Factory Tanks.
- `genes.rs` — 8 tunable thresholds for `iron_line` (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` (`has_build_order_for`) applying deferred `CmdEffect`s and tracking admitted `QueueUnit(Engineer)` in `eng_queued_ticks`.
- `field.rs` — `16x16` FoW-safe `InfluenceField`, Bayesian unseen-enemy power prior, asymmetric Lanchester math, `nok_nc` focus fire.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild`, `eng_queued_ticks` / `eng_in_flight()`, gunfire noise log, `danger_zones`, Tank facing inference, `rush_alert_until`, `enemy_heli_count_seen`, `enemy_inf_peak`, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces`, `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — `iron_line` strategic mode machine (sticky `Defend`, finish lock), Factory-first build order, exact Engineer replacement, AA Bazooka scaling, earlier `Factory #2` trigger.
- `engineers.rs` — Shared Engineer micro (retreat, pre-Factory recall, build assist, repair, scrap-first salvage, Derricks, auto-mode).
- `infantry.rs` — Infantry micro (lateral scouts, forward garrisons, `HoldFire` spotters, `defense.rs` hook, anti-stealth sweeps, `pick_finish_target` rush-in).
- `armor.rs` — Tank micro (reverse cone, Factory dock, wider `LOF_BLOCKED` sidestep/spacing, `nok_nc` focus fire, forward staging, `pick_finish_target` closing, oil-raid wing).
- `air_support.rs` — `iron_line` Helicopter wolfpack helpers (`pick_finish_target` closing), Smoke, Artillery, 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) emitting `plan_<name>` plus `vanguard_*`, `rush_alert` (early-game gated), and `spearhead_*` tags.
- `META_STRATEGY.md` — Timeless meta-learning loop, verified sim mechanics, and guardrails.

## Round 36 Results
- **Root causes found (`trace --micro`):**
  - **`vanguard` starved Barracks completely (`3I/0T/1H` at `t=228s` vs `hof:prev1#siege`):** queued `E@0s E@0s I@30s I@36s I@39s H@120s`, then stopped Infantry because `base_inf = 3`, `under_rush` ignored rushes when `live_helis == 1`, and `saving_for = COST_FACTORY (2000)` froze Barracks while floating `1,967 cr`.
  - **Exposed forward `Helipad` rebuild loop (`vanguard`):** `try_place_building` placed `Helipad #62` at `(207, 58)` ahead of `Barracks`, got razed by `siege`/`airstrike`, then rebuilt on the exact same tile (`273s -> 280s` death) and stalled `Factory #1` to `431s`.
  - **Unfinished wins & `LOF_BLOCKED`:** `armor.rs` fell back to indestructible `OilDerrick`s instead of `remembered_enemy_buildings`, `spearhead` refused `AttackEntity` if even 1 enemy Inf stood within `22t`, `iron_line` had `40.4%` `LOF_BLOCKED` engaged vs `gunline`, and `Defend` mode thrashed every 5s.
- **Changes made:**
  - **`defense.rs`:** Added shared `pick_finish_target()` for decisive closing when enemy production is low/undefended; capped `air_floor` (`heavy_air` `20 -> 14`) so Infantry doesn't starve Tank money.
  - **`plans.rs`:** Added `try_place_building_dir()` (backline placement + `26t` enemy exclusion guard), relaxed `micro_plan_tanks` finishing gate when `pick_finish_target()` is active, updated `vanguard` plan summary.
  - **`vanguard.rs` / `thoughts.rs`:** Reworked `vanguard` to train `6-8` Infantry FIRST before backline `Helipad`, removed `live_helis == 0` rush blind spot, prioritized `Factory #1` after `Heli #1` (and over rebuilding a destroyed Helipad), added `2`-AA check before Heli `AttackEntity`, gated Smoke when starving for Tank #2, and updated `plan_vanguard` + early-game `rush_alert` thought narration.
  - **`armor.rs` / `infantry.rs` / `air_support.rs` / `spearhead.rs` / `economy.rs`:** Wired `pick_finish_target()` across all three plans (lock `AllIn`, disable `HoldFire`/flank diversion, issue `AttackEntity`), fixed `armor.rs` `LOF_BLOCKED` (`FormationMove` spacing `5.0 -> 6.0`, sidestep up to `4` Tanks at `7.5t` / `20t` cd) and `pick_production_target` fallback, added `sticky_defend` (`140t`) and earlier `Factory #2` (`live_tanks >= 6 && budget >= 1850`) in `economy.rs`, relaxed `spearhead` `!inf_defending` blocker when outnumbering defenders `>= 2:1 + 2`, and pulled `spearhead` `Factory #1` trigger to `185s`.
- **Verification (`128/512` eval games + `1/1` free `final-check`):**
  - `trace` (`vanguard` vs `neon_high#ambush`, seed 101): **timeout `1500s` -> WIN `t=1292s`**, `Tank LOF blocked: 4.5%` (vs `40.4%` in pre-edit `iron_line` trace).
  - `trace` (`vanguard` vs `hof:prev1#siege`, seed 101): killed `20` enemy Inf (up from `1`), survived `228s -> 317s`.
  - `plans` (`1v1 screen`, `32g` each vs `hof:prev1,hof:prev2`), **3 of 3 different**:
    - `iron_line`: **`34.7% ± 10.9%`** (`2` TO, `ahead 37.9%`; `prev1 25.0%`, `prev2 44.4%`).
    - `spearhead`: **`25.0% ± 9.1%`** (`0` TO, `ahead 25.0%`; `prev1 18.8%`, `prev2 31.2%`).
    - `vanguard`: **`18.8% ± 7.7%`** (`2` TO, `ahead 21.9%`; `prev1 0.0%`, `prev2 37.5%`).
  - `ab --plan vanguard` (`1v1 screen`, `32g` vs `hof:prev1,hof:prev2`): **`9.5% -> 28.1% (+18.6% ± 7.0%, z=+2.67, wins +6)`** (`hof_r34_carbon`: `19.1% -> 56.2%, z=+3.00`; `hof_r35_opus`: `0.0% -> 0.0%`).
  - `final-check` (`1v1 + 2v2`, `64g` each vs `hof_r35_opus`/`opus_med`), **3 of 3 different** (exited code 2: `vanguard 0.2% < 8.8%` vs `opus_med` duplicate anchors):
    - `iron_line`: `18.8% ± 5.4%` (`14` TO, `ahead 28.6%`).
    - `spearhead`: `21.9% ± 4.5%` (`0` TO, `ahead 21.9%`).
    - `vanguard`: `0.2% ± 0.1%` (`6` TO, `ahead 4.9%`).

## Next-Round Priorities
1. **Fix `vanguard` vs `opus_med` (`0.2%` vs `56.2%` against `hof_r34_carbon`):** `Helipad 3:48` and `Factory 6:08` are too late in 2v2/vs `gunline`/`siege`; keep `Factory #1` <= `~3:15` and avoid stalling on `2nd Barracks 4:12` when facing `gunline`.
2. **Convert `iron_line` leads vs `opus_med` (`14` TO, `ahead 28.6%` vs `18.8%`):** pair early `Factory #2` with proactive `HoldFire` spotter push / Artillery before `gunline` gets Helicopters.
3. **Speed up `spearhead` `Factory #1` (`7:36 -> ~4:30`):** keep its `1:58` blitz opening (`0` TO!) while bringing Tanks online sooner for `2v2`.
