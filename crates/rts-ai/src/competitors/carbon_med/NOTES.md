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

## Historical Baseline (Before Round 33 — Measured Under Old 48t Range & Spotting Rules)
- Pre-rewrite old bot in R31 official tournament (old infantry, range & spotting rules, 2200 cr Factory): 39.9% tournament score (#3 league at 25.8).
- R32 official tournament (old 48t cannon range, all-unit spotting & stealthed garrisons): **League #1 (41.9)**, 46.5% tournament score (66W-51L-27TO; 1v1 48.9%, 2v2 44.1%), 3 of 3 distinct plans (`stormfront` 70.8%, `skyfall` 37.5% with 31% timeouts, `ironclad` 37.4%).

## Round 33 (60t Tank Cannons, Inf/Heli-Only Spotting, Direct-Sight Bazookas & Visible Garrisons)
- **Initial trace findings under R33 rules:**
  - `stormfront` still crushes `hof:prev2#gunline` (`won=True` in 530s on seed 101, 5 Derricks, Factory at 351s).
  - `skyfall` stalled between `t=281s` and `t=519s` (`Factory #1` delayed 238s!) because `credit_ledger::adjudicate_with_ledger`'s `midgame_override` repeatedly spent `$850` Artillery out of reserved `factory_pincer` savings while unit queues were paused for `reserved_credits = 2000`.
  - `ironclad` delayed `Factory #1` when distant Engineers weren't pre-staged until `1500` cr and rarely triggered `Factory #2` (`derricks_mine >= 5` or `2300` cr), while `armored_line` clamped focus-fire target selection at `47..49t` (missing `49..60t` spotted shots) and `trench_siege` dropped Smoke onto enemy Tanks (which under R33 protects targets inside smoke while enemy spotters let Tanks fire out).
- **What we tested & reverted:**
  - Cutting `ironclad` early Infantry below 12, raising `armored_line` standoff to `50.5t` (outside `<40t` high-accuracy direct sight) with self-centered Tank Smoke (clamping own Tank sight to `3.5t`), lowering Infantry `Fortify` vs Tanks from `32t` to `26.5t` (eating full unfortified Tank shells before `3.5s` dig-in), and widening Engineer Tank evacuation to `62.5t` regressed `ironclad` in paired `ab` (`39.3% -> 7.8%`, and `25.5% -> 3.2%` in 2v2 after partial 1v1 restore).
  - Blanket-blocking `midgame_override` Artillery whenever `reserved_credits >= 1200.0` improved `skyfall` 1v1 vs `hof:prev2` & `opus_med` (`41.5% -> 50.0%`, timeouts `25 -> 11`), but crippled `skyfall` vs `hof:prev1#stormfront` (`6.2%` in `final-check` plans gate) by disabling defensive anti-infantry Artillery across `helipad_2 -> factory_pincer`. Reverted `skyfall.rs`, `gunship_wing.rs`, and the Artillery block immediately.
- **Kept Round 33 fixes (after Round 34 A/B audit):**
  - `trench_siege.rs`: shifted Smoke requests from enemy Tank centroids (which under R33/R34 hides enemy Tanks while their spotters let them keep firing out) onto our own advancing infantry (`0.72 * cent + 0.28 * tank_c`) across `25..62t`.

## Round 34 (`ironclad` Regression Audit & Revert vs `5c9a03d`)
- **Diagnosing Round 33 `ironclad` regression (`37.4% -> 29.3%` in official R33; lost 4-9 to `hof_r32_carbon`):**
  - Paired `ab --ref 5c9a03d --plan ironclad --suite screen --mode both --opponents hof:prev2,exp:ambush` (64g) confirmed Round 33 edits regressed `ironclad` from **`34.7% -> 25.6%` (`-9.0% ± 4.7%`, `z = -1.92`, `-6` wins; 1v1 `53.1% -> 37.8%`, `z = -2.39`; 2v2 `16.2% -> 13.5%`)**.
  - Root causes in the Round 33 diff:
    1. `ironclad.rs`: lowering `Factory #2` trigger to `1900` cr (or `3` Derricks + `4` Tanks + `1500` cr) reserved `2000` cr (= 5 Tanks!) when passive income with 3 Derricks (`17.5..22 cr/s`) cannot even saturate `Factory #1` (`25 cr/s`), starving `Factory #1` of Tanks from `5:00` to `10:00`.
    2. `credit_ledger.rs`: pre-staging builders at `0.52 * cost` (`1040` cr) pulled Engineers off Derrick captures ~35s early and blocked Engineer #3 replenishment during building reserves.
    3. `armored_line.rs`: widening `AttackEntity` `focus_tgt` / `can_focus` from `47..49t` to `58.5..59.5t` ordered Tanks to chase unspotted `49..59.5t` enemies (seen by Derricks/Engineers/Tanks that cannot spot, or beyond spotter slot caps), breaking single-rank formation (`standoff = 38.5t`) and resetting 60t stationary bracketing.
- **Verified Round 34 fix (`task-50`):**
  - Reverted `credit_ledger.rs`, `ironclad.rs`, and `armored_line.rs` to `5c9a03d` while keeping `trench_siege.rs`'s advancing-infantry Smoke screen: paired `ab` vs `5c9a03d` rose to **`36.3%` (`+10.7%` over R33 `HEAD` [`25.6% -> 36.3%`, `+7` wins; 1v1 `37.8% -> 53.1%`, 2v2 `13.5% -> 19.4%`] and `+1.6%` over `5c9a03d`)**.
- **What we tested & reverted:**
  - Holding `ironclad`'s opening 12-Infantry vanguard and first 3 Tanks at `0.40..0.44` until `n_tank >= 4` (plus emitting `HoldFire` at `CombatPositioning` priority in `recon_ambush.rs`, which preempted `Maneuver` moves in `OrderArbiter`) crashed `ironclad` (`36.3% -> 6.3%`) because early pressure is essential to punish greedy `exp:ambush` / `hof:prev2` openings. Reverted immediately.

## Round 35 Hypotheses
1. **Late-only `ironclad` re-commit wave gate (`sec > 330s`):** Keep the opening 12-Infantry vanguard + first 2-Tank tempo intact, and ONLY reset `wave_active = false` after `t > 330s` when `n_tank == 1 && vis_enemy_tanks >= 4` so mid/late-game wiped pushes regroup to 3–4 Tanks instead of trickling solo.
2. **Isolated `pioneer.rs` 60t Tank radius & scavenger cap:** Test `62t` field Engineer Tank evacuation/scrap checks (keeping `50t` near own production) and `max_scav <= 2` in isolation via paired `ab`.
3. **Spotter `HoldFire` at `Housekeeping` / `Maneuver`-safe priority:** Test preferring `Crops` over visible `CivilianBuilding`s in `recon_ambush.rs` without emitting same-unit `HoldFire` on ticks when a `Move` intent is issued.
