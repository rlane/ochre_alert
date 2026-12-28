## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` plan dispatch (`plans`, `follow_plan`), decision cadence.
- `plans.rs` — `Playbook` (`IronLine`, `Bastion`, `OilRaids`), `PLANS`, shared plan helpers (`pick_builder`, `try_place_building`, `try_reverse_tank`, `queue_units`, `plan_basic_rallies`, `micro_plan_engineers`).
- `defense.rs` — Shared FoW-safe rush & air-fleet detector (`update_defense_memory`, `assess_defense`), `defense_anchor`, `threatened_building_enemy`, `select_home_guards`, `micro_defense_unit`, `visible_artillery_target`.
- `bastion.rs` — `bastion` plan (replaces `air_cav`): continuous Infantry flood -> forward Civilian garrisons + fortified Bazooka trenches -> `Visible`-only early Artillery & Smoke -> late Factory finishing Tanks.
- `oil_raids.rs` — `oil_raids` plan: early split Left/Right Infantry & Tank hunter packs raiding outer Derricks, rush-safe Engineer cap, `Visible`-only Artillery, no main front line until oil/armor collapse.
- `genes.rs` — 8 tunable thresholds for `iron_line` (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` (`has_build_order_for`) applying deferred `CmdEffect`s only to APM-admitted commands.
- `field.rs` — `16x16` FoW-safe `InfluenceField`, Bayesian unseen-enemy power prior, asymmetric Lanchester math, `nok_nc` focus fire.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild`, gunfire noise log, `danger_zones`, Tank facing inference, `rush_alert_until`, `enemy_heli_count_seen`, `enemy_inf_peak`, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces`, `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — `iron_line` strategic mode machine, Factory-first build order with real-rush defer (`enemy_inf_near >= 3` or early building damage), AA Bazooka scaling, distance-guarded `find_build_site`.
- `engineers.rs` — `iron_line` Engineer micro (50t retreat, pre-Factory recall, build assist, repair, scrap-first salvage, Derricks, auto-mode).
- `infantry.rs` — `iron_line` Infantry micro (lateral scouts, forward garrisons, `HoldFire` spotters, `defense.rs` hook for real rush/local Heli, anti-stealth sweeps).
- `armor.rs` — `iron_line` Tank micro (`<= 10.8t` reverse cone, Factory dock, `nok_nc` focus fire, forward staging, oil-raid wing).
- `air_support.rs` — `iron_line` Helicopter wolfpack helpers (holds back vs larger enemy air fleets), Smoke, Artillery, 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) emitting `plan_<name>` at t=0 plus `bastion_trench`, `bastion_advance`, `rush_alert`, and `raids_*` tags.
- `META_STRATEGY.md` — Timeless meta-learning loop, verified sim mechanics, and guardrails.

## Round 29 Meta Answer (`512/512` eval games, `test` 8/8 `0` warnings)
- Replaced **`air_cav`** (`3.5%` R28, `0%/0%/0%` vs `siege`/`rush`/`gunship`) with **`bastion`** and added shared **`defense.rs`** across all 3 plans.
- **`iron_line`** (default):
  - Enemy sees: Barracks -> Factory (`3:20` vs `hof_r28_neon`, `4:44` vs rushers), `40-61%` Inf by 5:00, `0%` Heli, first attack `7:34-7:43`, off-center `23-24%`.
  - Wins: combined-arms Tank line with stealth spotters, `HoldFire`, reverse gear, flanking wings, and Artillery.
  - Beaten by: heavy `siege` trench waves before Factory completes.
  - Scores: `15.7% ± 4.9%` vs meta 1v1 (`siege` `5.3%`, `rush` `12.5%`, `gunship` `29.3%`); `13.7% ± 5.4%` in `final-check 1/2` (1v1+2v2 vs `hof_r28_neon`/`neon_high`). After final Factory-defer + `micro_defense_unit` tightening: `37.5% -> 31.2% (-6.2% ± 6.2%, z=-1.00)` 1v1 vs `hof:prev1`.
- **`bastion`** (replaces `air_cav`, `plan_bastion`, `bastion_trench`, `bastion_advance`):
  - Enemy sees: continuous Barracks #1 -> `100%` Inf by 5:00 (`93-99%` by 7:30), 2nd Barracks surplus, Factory late (`7:28-7:47`), first attack `2:20-3:13`, pure center (`2-3%` off-center).
  - Wins: holds early rushes with continuous Infantry + `Visible`-only early Artillery (instant-kills fortified trenches), shreds Helicopters with dug-in/garrisoned Bazookas (`26` Heli kills in `gunship` trace!), then adds Smoke + late Tanks to close.
  - Beaten by: fast Tank transitions (`neon_high#rush` at 5:00+ when Factory lands late) and early 1-Barracks base snipes.
  - Scores: **`31.1% ± 7.4%`** vs meta 1v1 (`siege` **`20.7%`**, `rush` **`12.5%`**, `gunship` **`60.1%`**); **`19.9% ± 6.2%`** in `final-check 1/2` (1v1+2v2 vs `hof_r28_neon`/`neon_high`).
- **`oil_raids`** (`plan_oil_raids`, `raids_derrick_push`, `raids_collapse`):
  - Enemy sees: Barracks #1 -> rapid split packs (`84-90%` Inf by 5:00), Factory `5:44-6:56`, first attack **`1:20-1:23`**, far forward `53-55%`, off-center `19%`, base attack `19%`.
  - Wins: steals outer Derricks and collapses dual flanking packs onto production; now caps Engineers at 2 under rush/air alert, delays Eng #3/#4 until 6 Inf are out, and fires `Visible`-only Artillery before Factory.
  - Beaten by: direct `siege`/`rush` base walks killing the lone Barracks while raiding packs are out (`Inf 0` lost, `b=0`).
  - Scores: paired `ab` vs `a3e1bd7` **`2.1% -> 6.2% (+4.2% ± 2.9%, z=+1.43)`** 1v1 vs meta (`siege` `0.0%`, `rush` `6.2%`, `gunship` `12.5%`); **`21.9% ± 7.1%`** in `final-check 1/2` (1v1+2v2 vs `hof_r28_neon`/`neon_high`, strongest plan vs champion!).
- **Distinctness (`final-check 1/2`):** **`3 different plan(s) of 3`** (`iron_line`/`bastion`: bldgs `8.7`, army `4.5`, first atk `7.0`, where `1.9`; `bastion`/`oil_raids`: bldgs `3.6`, army `1.2`, first atk `1.3`, where `1.5`).

## Key Findings & Verification Notes
- Never pause Barracks #1 to save `$1200` for Barracks #2 during rushes: tested freezing Barracks #1 and both `bastion` (`27.2% -> 15.6%`) and `oil_raids` (`3.3% -> 1.2%`, LOOKALIKE) collapsed.
- `final-check` (reserved 1/1) passed part 1 (`3/3` different, all `>= 13.7%` vs `hof_r28_neon`/`neon_high`) and flagged `-5.0% (z=-1.99)` on `iron_line` part 2. Follow-up `economy.rs` + `infantry.rs` tightening narrowed `iron_line` 1v1 vs `hof:prev1` to `z=-1.00` (inside `1.25 SE`), verified with `test` (8/8, 0 warnings).

## Next-Round Priorities
1. **Fix `oil_raids` vs `siege`/`rush` (`0%`/`6%`):** keep a lightweight `2-3` Inf rally/intercept reflex strictly when `threatened_building_enemy(obs)` triggers (without freezing Barracks #1 or slowing the `1:20` raid!).
2. **Speed up `bastion` Factory #1 from `7:28` to `~5:00`:** reserve `$2200` once `live_inf >= 18` or `t >= 210s` (with `bar_budget` actually honoring `COST_FACTORY` only after `18+` Inf) so `bastion` crushes `neon_high#rush` and converts `exp:gunship` timeouts into wins.
3. **Lift `iron_line` 2v2 (`0%` vs `hof_r28_neon`/`neon_high`):** trace crowded-team 2v2 site placement and early Infantry count.
