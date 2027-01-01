## Module Map
- `mod.rs` — top-level `Competitor`, `CompetitorBot` & `EvolvableBot` (epoch 2) loop; `think_observation`, `follow_plan`, `hear`
- `plans.rs` — 3 distinct `Playbook` doctrines (`ironclad`, `stormfront`, `skyfall`); `PLANS`, `Playbook::from_index`
- `genes.rs` — 12 tunable `Params` constants for evolution; `GENES`, `Params::decode`
- `interface.rs` — General/Lieutenant contracts, `Directive`, `Objective`, `Posture`, `OrderIntent`, `SupportRequest`
- `arbiter.rs` — zero-rejection 80-APM `OrderArbiter` with pre-validation, deduplication & burst reserves; `OrderArbiter::adjudicate`
- `roster.rs` — exclusive `UnitId -> LieutenantId` ownership & lifecycle registry; `LieutenantRoster::assign`, `prune_dead`
- `thoughts.rs` — oil-baron accountant persona narration (`plan_<name>` tags & strategic shifts); `Mind::update`
- `tests.rs` — unit tests for roster exclusivity, reserve ledger adjudication, 0-rejection arbiter & plan announcements
- `intel/mod.rs` — FoW-safe `BattlefieldIntel` blackboard aggregating map, enemy memory & threats; `update`, `primary_enemy_target`
- `intel/map_analysis.rs` — spawn/lane axes, bridge lookup & biome cover detection; `MapAnalysis::init`, `axis_point`, `progress_of`
- `intel/enemy_tracker.rs` — sticky shroud building memory, decaying unit sightings & gunfire noise; `EnemyTracker::update`, `nearest_enemy_base`
- `intel/threat_grid.rs` — spatial AA, armor, crush & friendly-safe artillery evaluation; `air_danger_at`, `tank_danger_at`, `best_artillery_target`
- `generals/mod.rs` — plan-to-General factory dispatch; `create_general`
- `generals/credit_ledger.rs` — base build placement, `I,E,E` opening queue, crisis recall & support ledger; `push_mandate`, `adjudicate_with_ledger`
- `generals/ironclad.rs` — `"ironclad"` General: forward infantry vanguard into fast Factories, spotters & flank tanks; `IroncladGeneral::update_strategy`
- `generals/stormfront.rs` — `"stormfront"` General: dual-Barracks trench/garrison siege with Smoke into Factory transition; `StormfrontGeneral::update_strategy`
- `generals/skyfall.rs` — `"skyfall"` General: fast dual-Helipad gunship wings, airlift drops & Factory follow-up; `SkyfallGeneral::update_strategy`
- `lieutenants/mod.rs` — shared squad geometry, target scoring & compact `OrderIntent` builders; `pick_focus_target`, `lt_form`, `lt_attack`
- `lieutenants/pioneer.rs` — construction assist, pre-staging, safe Derrick capture, salvage & field repair; `PioneerLieutenant::step`
- `lieutenants/recon_ambush.rs` — early lateral FoW scouts transitioning into `HoldFire` stealth spotters; `ReconAmbushLieutenant::step`
- `lieutenants/qrf_defense.rs` — home/ally base defense with garrisons, anti-armor chokes & siege artillery; `QrfDefenseLieutenant::step`
- `lieutenants/trench_siege.rs` — assault infantry garrisons, mode-aware Rifle/Bazooka focus, Smoke/Artillery & base cleanup; `TrenchSiegeLieutenant::step`
- `lieutenants/armored_line.rs` — single-rank Tank concave, tracked-heading reverse-kiting & Factory dock repair; `ArmoredLineLieutenant::step`
- `lieutenants/flank_raider.rs` — wide flanking Tank detachment raiding rear armor, Engineers & Derricks; `FlankRaiderLieutenant::step`
- `lieutenants/gunship_wing.rs` — AA-aware gunship pack strikes, rear-arc building hits, Derrick sweeps & RTB reloads; `GunshipWingLieutenant::step`
- `lieutenants/airlift_drop.rs` — perimeter Helicopter transport drop behind enemy lines / far Derricks; `AirliftDropLieutenant::step`

## Historical Baseline & Round 33–34 Fixes
- **R32 -> R34 Championship streak:** League #1 three rounds in a row; R34 official tournament **#1 (46.2 league, 62.5% tournament, 89W-28L-27TO; 1v1 #1 2065.5 Elo / 72.4%, 2v2 #3 1882.2 Elo / 52.5%)**, 3/3 distinct plans (`stormfront` 55.2%, `ironclad` 35.0%, `skyfall` 29.8% with 29% timeouts).
- **Kept R33/R34 fixes:**
  - `trench_siege.rs`: Smoke requests screen our own advancing infantry (`0.72 * cent + 0.28 * tank_c`) across `25..62t` instead of smoking enemy Tanks (which under 60t spotting rules hides enemy Tanks while external spotters let them keep firing out).
  - R34 paired `ab --ref 5c9a03d --plan ironclad` (64g) restored `5c9a03d` `Factory #2` thresholds (`2300` cr or `5` Derricks + `4` Tanks), `0.68 * cost` builder pre-staging, and `47..49t` Tank focus-fire envelope (`25.6% -> 36.3%`, `+10.7%`, `+7` wins).

## Round 35 (`skyfall` Multi-Biome Traces & Paired A/B Audit — Reverted)
- **Baseline `skyfall` trace findings (`alpine_village`, `urban_desert`, `farmland` seed `13503`):**
  - Paired baseline snapshot (`64g`, `screen`, `1v1+2v2` vs `hof:prev2,bot:opus_med`): **`28.8%` score, `27/64` (`42%`) timeouts, `51.1%` ahead** (`1v1` `29.7%`, `2v2` `27.9%`).
  - On `farmland` `13503` 2v2, `skyfall`'s `t=85s` `ground_commit` infantry push steals midfield Derricks (`5v1` Derricks by `360s`, floating `2742` cr at `540s` and `1608` cr at `1080s` with only `2-3` Tanks before winning at `1178s`).
  - On `alpine_village` (`101`) & `urban_desert` (`102`) vs `opus_med#gunline`, `skyfall` hits `2` Helipads by `280s`, then stalls `Factory #1` until `519s` (or dies before `Factory #1` on `192x192` `urban_desert`) while `midgame_override` spends `$850` Artillery during `factory_pincer`.
  - On `urban_desert` (`102`) vs `opus_med#siege`, `saving_pad` lacked `crisis.is_none()`, freezing Barracks with `713` cr banked during a `17`-soldier base storm.
- **What we tested & reverted:**
  1. **Skipping `Helipad #2` -> `"factory_1"` (`2` Helis into fast Factory + `wl < 3` wing split):** Paired `ab` regressed `skyfall` **`28.8% -> 17.2%` (`-11.6% ± 5.3%`, `z = -2.19`, `-7` wins; `1v1 vs opus_med` `20.5% -> 0.3%`)**. Naming the reserve `"factory_1"` disabled `midgame_override` Artillery against `opus_med#siege`/`airstrike` trenches, and splitting below `4` gunships lost `wing_l`'s `aa_limit = 3.14` pack bonus.
  2. **Filtering `>115t` offensive Artillery during `"factory_pincer"` + armor-only fast Factory pivot + `GunshipWing` `39.5t` orbit:** `final-check` plans gate confirmed `3/3` distinct plans (`buildings = 6.0`, `army = 2.0`), but `skyfall` scored **`15.5%`** (needed `23.3%`; `19.6%` vs `hof_r34_carbon`, `11.3%` vs `opus_med`), confirming offensive Artillery during `factory_pincer` is essential to break enemy Bazooka/trench lines. Reverted all code edits cleanly to preserve `46.2` champion strength.

## Round 36 (`skyfall` 5:00 Factory Pivot Audit & Mixed-Plan 2v2 Finding — Reverted)
- **Round 35 vs `hof:prev2` (`hof_r34_carbon`) audit:** `git diff 0f8b137..1b43549` confirmed zero `.rs` or `genome.json` changes in R35 (`carbon_med` and `hof:prev2` were identical code/genome; the R35 1v1 drop came from seed-drawn plan variance and rival improvements).
- **Trace findings (`t_gunline`, `t_siege`, `t_prev2`):**
  - `skyfall` builds `Helipad #2` (`$1,400`) before `Factory #1` and post-Factory sets `heli_cap = 8` with `MacroCritical` `sky_q_heli` ahead of `MacroStandard` `sky_q_tank`, leaving `Factory #1` late or idle while lacking `ScreenLine` stealth spotters (`0-31` spotter hits) and post-drop `AirliftDrop` gunship reclaim.
- **What we tested & reverted:**
  1. **Skipping `Helipad #2` -> ~5:00 `Factory #1` + `MacroCritical` idle-Factory `$400` Tank reserve + `ScreenLine` spotters + `FlankRaider` + post-drop gunship reclaim (`heli_cap = 3` -> `4`):**
     - Improved `skyfall` 1v1 dramatically in paired `ab --plan skyfall` (`32g` 1v1 vs `hof:prev1,hof:prev2`: **`22.9% -> 35.1%`, `+12.2%`, `+4` wins; `1v1 vs hof_r34_carbon` `31.4% -> 62.8%`, `+31.4%`, `z = +2.09`**; spotter hits `98 -> 509` on seed 101; flipped `t_siege` loss into `624s` win).
     - Passed `[FINAL CHECK 1/2]` (`3/3` distinct plans, `buildings = 5.2`, `army = 1.3`, `skyfall` `14.0%` > `ironclad` `6.9%` vs `opus_med`), **but failed `[FINAL CHECK 2/2]` whole-bot paired gate vs `hof:prev1,opus_med` (`44.7% -> 29.1%`, `-15.6%`, `z = -2.92`; `2v2 vs opus_med` `63.6% -> 38.6%`, `-4` wins each)**.
     - Root cause: in whole-bot 2v2 (`63.6%` baseline vs `opus_med`!), a `skyfall` teammate paired with `stormfront` or `ironclad` provides dual-Helipad `5-8` Gunship air dominance for its ground teammate; skipping `Helipad #2` and capping Gunships at `4` crippled mixed-plan 2v2 synergy against `opus_med`. Reverted `.rs` changes cleanly to preserve the `63.6%` 2v2 / `44.7%` overall edge vs the new anchor & boss (`opus_med`).

## Round 37 (`skyfall` 1v1 5:00 Factory Pivot & All-Plan Last-Building Finisher)
- **Root causes found in R37 traces (`trace_sky_gunline`, `trace_sky_siege`, `trace_sky_2v2`, `trace_sf_13703`):**
  - In 1v1 `skyfall`, building `Helipad #2` (`$1,400`) before `Factory #1` (`$2,000`) while `midgame_override` spent `$850` Artillery whenever `850 <= credits < 1450` stalled `Factory #1` until `519s..never` and cut spotter fire to `0-31` hits.
  - On `urban_desert` `13703` (`stormfront` vs `neon_high#ambush`), once the front `Barracks` at `(93,216)` fell at `t=327s`, `primary_enemy_target` treated `(93,216)` as `Visible` and skipped the hidden `Factory` `22t` behind it at `(84,238)`, while `47` fortified soldiers stayed locked at `35-48t` outside `27t` Bazooka direct sight for `323s`.
- **Shipped R37 changes (verified 0 warnings, 15/15 tests, 3/3 distinct plans):**
  1. **Mode-split `skyfall` (`generals/skyfall.rs`):** In `1v1` (`!is_2v2`), `skyfall` pivots right after `Helipad #1` + `2` Gunships into a pre-staged `Factory #1` (protected from non-emergency Artillery once `credits >= 900`), ping-pongs Tank/Gunship production without starving either building, stages Tanks until `wave_active`, switches `ReconAmbush` to `ScreenLine` stealth spotters (`0 -> 535` spotter hits on `seed 102`, flipping a `864s` loss vs `hof:prev1#siege` into a `958s` win), and reclaims `AirliftDrop` Helicopters post-drop. Paired 1v1 `ab --plan skyfall` (`32g` vs `hof:prev1,hof:prev2`): **`22.9% -> 34.7%` (`+11.8%`, `z = +1.22`, `+4` wins, Timeouts `8 -> 3`; `+10.7%` vs `hof_r36_opus`, `+13.0%` vs `hof_r34_carbon`)**. Kept `2v2` `skyfall` on its `57.1%` dual-Helipad air-pack doctrine.
  2. **1v1 Confirmed Last-Producing-Building Finisher (`intel/`, `trench_siege.rs`, `armored_line.rs`, `gunship_wing.rs`, all 3 Generals):** Tracks confirmed `destroyed_prod_count` in `EnemyTracker`; once `>= 1` enemy production building is destroyed, `known_enemy_prod <= 1`, and `my_power >= known_enemy_power * 2.3 + 550`, probes `22t` behind cleared enemy base anchors to uncover back-pocket Factories, unfortifies out-of-sight trenches, and locks `100%` Bazookas/Cannons/Rockets onto the remaining producing building (`seed 13703` win time **`650s -> 384s`, `-266s`**).
  - **What we tested & reverted:** Global `!finishing_blow` `Factory -22t` target bias and `25.5t` `fort_out` unfortified trenches under `60t` spotted Tank fire in `2v2` (`57.1% -> 25.4%`); reverted so normal-combat trench retention and `2v2` parity remain untouched.

## Round 38 Hypotheses
1. **1v1 `ironclad` vs `opus_med` (`3.2%` on `screen`):** Fix `ironclad.rs` `n_tank >= 1 && sec > 200 && my_power > enemy_seen_power * 1.3` (which under FoW when `enemy_seen_power == 0` trickles Tank #1 solo at `t=201s` into `opus_med#gunline`) by requiring `n_tank >= ctx.params.ironclad_commit_tanks.min(3)`.
2. **2v2 multi-base `finishing_blow`:** Activate `finishing_blow` in `2v2` only after BOTH `enemy_home` and `ally_mirror` base pockets have confirmed `destroyed_prod_count >= 2` and `team_power >= known_enemy_power * 2.6 + 800`.
