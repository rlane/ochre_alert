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

## Round 36 Hypotheses
1. **Pure post-`Factory #1` surplus scaling in `skyfall.rs` (zero pre-Factory or Artillery changes):** Keep `Helipad #1 -> Helipad #2 -> 4-gunship pack -> factory_pincer` AND all Artillery rules 100% untouched; ONLY add `Factory #2` when `n_fac == 1 && obs.economy.credits >= 2100.0` and promote `sky_q_tank` when `obs.economy.credits >= 950.0` to convert `2700+` cr late-game floats into fast finishes.
2. **Isolated `saving_pad` crisis guard (`&& crisis.is_none()`):** Test adding ONLY `crisis.is_none()` to `saving_pad` in `skyfall.rs` via paired `ab` so early `192x192` base rushes never freeze `Barracks #1`.
3. **Late-only `ironclad` re-commit wave gate (`sec > 330s`):** Reset `wave_active = false` only after `t > 330s` when `n_tank == 1 && vis_enemy_tanks >= 4` so mid/late-game wiped pushes regroup to 3 Tanks.
