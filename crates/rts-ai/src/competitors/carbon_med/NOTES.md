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

## Historical Baseline (Before Round 32 — Measured Under Old Infantry Rules)
- Pre-rewrite old bot in R31 official tournament (old infantry rules, 2200 cr Factory): 39.9% tournament score (#3 league at 25.8 due to `ledger`/`skybaron` lookalike penalty).
- Post-R31 clean-sheet v2 rewrite screen (measured under old infantry rules): 3 of 3 distinct plans; `stormfront` 77.1%, `ironclad` 34.5%, `skyfall` 34.0% (30 timeouts, 58.2% ahead).

## Round 32 (New Rifle/Bazooka Laser-Lock Rules & 2000 cr Factory)
- **Baseline `plans` (`--suite screen --mode both --opponents bot:opus_med,bot:neon_high`, 64g/plan, R32 live rules):**
  - **3 of 3 distinct plans** (`ironclad` vs `skyfall`: buildings `7.1`, army `2.3`; `stormfront` vs `skyfall`: buildings `5.0`, army `2.3`, where `1.8`).
  - `ironclad`: **39.2 ± 7.7%** (4 timeouts, ahead 42.2%; 47.1% vs `opus_med`, 31.2% vs `neon_high`).
  - `stormfront`: **65.0 ± 7.1%** (8 timeouts, ahead 71.7%; 51.8% vs `opus_med`, 78.1% vs `neon_high`).
  - `skyfall`: **38.7 ± 6.6%** (21 timeouts, ahead 54.6%; 36.3% vs `opus_med`, 41.2% vs `neon_high`).
- **What we tested & reverted:**
  - An aggressive macro rework of `skyfall` (putting `Factory #1` before `Helipad #2`, lowering early infantry floor from 11–13 to 9–11, loosening `gunship_wing` AA dive limits by `+1.65`, and pulling `mobile` siege troops out of `FormationMove` for rifle skirmishes) regressed `skyfall` in paired `ab` (`38.7% -> 15.9%`, `z = -3.06`, 64g) because early infantry cuts exposed base/derricks to `opus_med#siege` and gunships dove dense Bazooka nests. Reverted immediately.
- **Kept Round 32 fixes:**
  - `ironclad.rs`: updated `saving_for_fac` threshold from `2200.0` to the new `2000.0` Factory cost.
  - `trench_siege.rs`: prevented dug-in/garrisoned troops with `focus_bldgs = true` from issuing `AttackEntity` on enemy buildings (which forces 100% Bazookas that cannot shoot Infantry under R32 rules) while enemy Infantry/Engineers are inside `17.5t` Rifle range and no enemy Armor/Air is within `33t`; also allowed fortified troops with zero nearby enemies (`near_er == 0 && !near_tank`) and no enemy production building within `30t` (`!vis_bldg_close`) to unfortify and advance even when distant enemies are visible elsewhere on the map.
  - `gunship_wing.rs`: added a safe (`air_danger_at < aa_limit`) enemy Oil Derrick raid fallback when all visible production buildings within `95t` exceed `b_lim`, preventing gunship wings from idling motionless outside AA-heavy bases.
- **Final-check (`1v1 + 2v2`, `screen`, vs `hof_r31_opus` & `opus_med`):** **PASSED** — 3 of 3 distinct plans (`ironclad` 50.2%, `stormfront` 57.3%, `skyfall` 36.0%); paired overall `54.0% -> 54.3%` (`+0.2% ± 4.5%`, 1v1 `62.5%`, 2v2 `46.1%`).

## Round 33 Hypotheses
1. **`skyfall` late-game `Factory #2` overflow (after keeping `Helipad #1 -> Helipad #2 -> Factory #1` intact):** Adding `Factory #2` only at `n_fac == 1 && n_pad >= 2 && credits >= 2000` plus blocking `$850` `midgame_override` Artillery during `factory_pincer` (`trace` showed an `$850` call at `t=366s` delaying Factory #1 to `t=537s`) should preserve early siege defense while cutting 2v2 timeouts.
2. **`ironclad` multi-tank wave regroup vs `neon_high#ambush`:** `trace` showed `wave_active` latching at `n_tank >= 2` and trickling single Tanks into 5–11 enemy Tanks; test resetting `wave_active` only when outnumbered by `>= 3` visible enemy Tanks while keeping early Derrick timing unchanged.
3. **Opening lateral Derrick discovery (`t=83s` vs `t=128s`):** Top opponents capture Derricks #2/#3 ~40s earlier; test dedicating 2 opening `ScoutFog` infantry with `36t` minimum sector radius without delaying Engineers.
