## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` plan dispatch (`plans`, `follow_plan`), decision cadence.
- `plans.rs` — `Playbook` (`IronLine`, `Vanguard`, `Spearhead`), `PLANS`, shared helpers (`count_b`, `count_u`, `pick_builder`, `try_place_building`, `try_reverse_tank`, `queue_units`, `plan_basic_rallies`, `micro_plan_engineers`, `micro_plan_tanks`, `plan_basic_support`).
- `defense.rs` — Shared FoW-safe rush & air-fleet detector (`update_defense_memory`, `assess_defense`), `defense_anchor`, `threatened_building_enemy`, `select_home_guards`, `pick_defense_target`, `micro_defense_unit`, `pick_production_target`, `visible_artillery_target`.
- `vanguard.rs` — `vanguard` plan: fast Helipad-first gunship wing (`micro_vanguard_helis`) raiding flanks/Engineers into Factory Tanks; reuses `engineers.rs`, `infantry.rs`, and `armor.rs` micro.
- `spearhead.rs` — `spearhead` plan: dual-Barracks flanking Infantry blitz onto enemy production, follow-up Factory Tanks; reuses `engineers.rs` micro.
- `genes.rs` — 8 tunable thresholds for `iron_line` (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` (`has_build_order_for`) applying deferred `CmdEffect`s and tracking admitted `QueueUnit(Engineer)` in `eng_queued_ticks`.
- `field.rs` — `16x16` FoW-safe `InfluenceField`, Bayesian unseen-enemy power prior, asymmetric Lanchester math, `nok_nc` focus fire.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild`, `eng_queued_ticks` / `eng_in_flight()`, gunfire noise log, `danger_zones`, Tank facing inference, `rush_alert_until`, `enemy_heli_count_seen`, `enemy_inf_peak`, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces`, `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — `iron_line` strategic mode machine, Factory-first build order (tight rush guard, exact Engineer replacement), AA Bazooka scaling, distance-guarded `find_build_site`.
- `engineers.rs` — Shared Engineer micro (retreat, pre-Factory recall, build assist, repair, scrap-first salvage, Derricks, auto-mode).
- `infantry.rs` — Infantry micro (lateral scouts, forward garrisons, `HoldFire` spotters, `defense.rs` hook, anti-stealth sweeps).
- `armor.rs` — Tank micro (reverse cone, Factory dock, `nok_nc` focus fire, forward staging, oil-raid wing).
- `air_support.rs` — `iron_line` Helicopter wolfpack helpers, Smoke, Artillery, 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) emitting `plan_<name>` plus `vanguard_*`, `rush_alert`, and `spearhead_*` tags.
- `META_STRATEGY.md` — Timeless meta-learning loop, verified sim mechanics, and guardrails.

## Round 35 Results
- **Root causes found (`trace --micro` + `ab --ref 8f35a43`):**
  - **Shared Round 34 rush-panic regression:** `ab --ref 8f35a43 --plan iron_line` (`1v1 screen`, `32g` vs `hof:prev2,exp:ambush`) showed **`29.0% -> 22.8% (-6.2% ± 4.3%, z=-1.43)`**. Lowering `enemy_inf_total` `5 -> 4`, widening `inf_radius` `78 -> 92`, adding noise triggers, and wiping `pending_cost` for pending Factory pushed `Factory #1` from `~197s` to `295-316s`.
  - **Queued Infantry counted as queued Engineers (ALL 3 plans):** `target_eng.saturating_sub(live_eng + q_bar.min(...))` in `economy.rs`, `vanguard.rs`, and `spearhead.rs` set `need_eng = 0` whenever Barracks had Infantry queued, preventing replacement of lost Engineers.
  - **`vanguard` dual-Barracks Infantry siege broken (`0.8%` R34, `0.0%` 1v1 screen):** retreated `Push -> Stage` on seeing 1 enemy Tank while floating `1496 cr`, fortified Infantry outside bazooka range, stalled `Factory #1` to `5:53`, and lost `43` Engineers via `micro_plan_engineers` (`TankShell` + wide `CollectScrap` radius) in early air-first test.
- **Changes made:**
  - **`memory.rs` / `cmd.rs`:** Added exact `eng_queued_ticks` / `eng_in_flight()` tracking for admitted `QueueUnit(Engineer)` orders (pruned on spawn or `150t` timeout).
  - **`defense.rs` / `economy.rs`:** Reverted over-sensitive Round 34 rush thresholds (`enemy_inf_total >= 5`, `inf_radius = 78.0`, narrow `noise_rush < 150s / 52t`, rush alert cap `240s`), restored fast Factory timing (`desired_inf.min(10) && budget < 2700.0`, no emergency pre-Factory Barracks #2, preserve `pending_cost`), and added unconditional `zero_eng_rescue` when `live_eng == 0 && eng_in_flight == 0`.
  - **`vanguard.rs` / `plans.rs` / `thoughts.rs`:** Replaced broken dual-Barracks Infantry siege with a fast **Barracks -> Helipad gunship wing -> Factory Tanks** plan (updated plan summary & persona thoughts), power-gated `update_mode()`, prioritized `Factory #1` after Helicopter #1, kept lone Helicopters paired with ground army, and reused `engineers::micro_engineers`, `infantry::micro_infantry`, and `armor::micro_tanks`. Tightened `plans.rs` `micro_plan_engineers` Tank retreat (`44 -> 54t`), Derrick radius (`40 -> 52t`), and scrap/reclaim radii (`28 -> 16t`, `52 -> 28t`).
  - **`spearhead.rs`:** Fixed `need_eng` (`eng_in_flight()` + `zero_eng_rescue`), tightened `under_rush`, switched to `engineers::micro_engineers`, and kept its proven `live_inf >= 10 && budget >= 750.0` `Barracks #2` timing.
- **Evals (`448/512` games spent + `1/1` free `final-check`):**
  - `ab --ref 8f35a43 --plan iron_line` (`1v1 screen`, `32g` vs `hof:prev2,exp:ambush`): **`22.8% -> 28.7%`** (recovered `+5.9%`, `Factory 2:34`).
  - `plans` (`1v1 screen`, `32g` each vs `hof:prev2,exp:ambush`):
    - `iron_line`: **`28.7% ± 11.1%`** (`6` TO, `ahead 37.0%`, `prev2 25.0%`, `ambush 32.5%`).
    - `spearhead`: **`25.4% ± 7.8%`** (`2` TO, `ahead 28.5%`, `prev2 12.5%`, `ambush 38.2%`; up from `18.9%`).
    - `vanguard`: **`9.6% ± 6.8%`** (`2` TO, `ahead 12.9%`, `prev2 6.2%`, `ambush 13.0%`; up from `0.0% -> 3.4% -> 9.4% -> 9.6%`).
  - `final-check` (`1v1 + 2v2`, `64g` each vs `hof:prev1`/`carbon_med`), **3 of 3 different** (exited code 2 on `vanguard < 30.0%` floor):
    - `iron_line`: **`50.1% ± 7.8%`** (`2` TO, `ahead 51.7%`; up from `40.8%` in R34!) — Fac `4:02`, 2nd Brk `4:12`, 2nd Fac `6:17`, Inf `66% -> 55%`, 1st atk `7:35`.
    - `spearhead`: **`21.9% ± 7.1%`** (`0` TO, `ahead 21.9%`) — Fac `7:54`, 2nd Brk `3:13`, Inf `100% -> 99%`, 1st atk `2:09` (`7.3/2.6/6.9/1.9` vs `iron_line`).
    - `vanguard`: **`12.7% ± 5.0%`** (`2` TO, `ahead 14.3%`; up from `0.8%` R34!) — Fac `6:55`, Helipad `3:22`, 2nd Fac `7:42`, Heli `40% -> 34%`, 1st atk `7:36` (`5.3/2.6/0.0/0.5` vs `iron_line`).

## Next-Round Priorities
1. **Speed up `vanguard`'s `Helipad` (`3:22`) and `Factory #1` (`6:55`) vs `carbon_med`:** `under_rush` still holds `Helipad #1` against `stormfront`; ensure `vanguard` hits `Helipad ~1:45-2:00` and `Factory ~3:30-4:15` (and consider `2` Helipads only after `Factory #1` finishes).
2. **Bring `spearhead`'s `Factory #1` earlier (`7:54 -> ~4:30-5:00`):** keep its fast `2:09` blitz opening while preventing midgame Tank stalemates.
3. **Check `iron_line` Artillery spacing (`spr`):** in `trace` vs `exp:ambush`, one Artillery call hit `12 Inf + 6 Tanks` (`spr=22`); spreading Tanks/screen slightly preserves midgame leads.
