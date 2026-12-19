# Round 1 Neutral Analysis: `neon_high` (Gemini Neon High)

## Summary & Round 1 Performance

| Metric | Value | League Context |
| :--- | :--- | :--- |
| Rank / Elo / Score% | **#5** / **1783.3** / **58.5%** | +346.3 Elo over `champion_v3` (1437.0); 0.4 behind #4 `helium_high` |
| Record (W-L-TO) | **31-21-4** | 2nd-most outright wins & 2nd-fewest timeouts (behind `carbon_med` 53-2-1) |
| APM (Mean / Peak / Drops) | **51.5 / 120.0 / 0** | Lower APM than `champion_v3` (61.9), `hydrogen_high` (68.7), `opus_med` (77.9) |
| Avg Factory / Scrap / Lost | **272.8s** / **296 cr** / **29.8** | #1 fastest Factory; lowest scrap among top 5 (`#2–#4`: 509–629 cr) |

- **Head-to-Head:** **100.0%** vs `sonnet_high`, `champion_v3`, `baseline_v0` (24-0); **47.3%** vs `hydrogen_high`; **37.0%** vs `opus_med`; **25.0%** vs `helium_high`; **0.0%** vs `carbon_med`.
- **Architecture:** Deterministic 4-module FSM (`mod.rs`, `state.rs`, `planner.rs`, `tactics.rs`; 3,666 LOC) using `BTreeMap`/`BTreeSet`, 6-tick Hard cadence (`decision_interval_ticks = 6`, no start stagger), `ApmLimiter::admit_prioritized`, and post-admission state sync (`record_admitted_commands`).

## Core Strategy & Macro

- **Opening Build Order:**
  - Tick-1 zero-walk Barracks (`find_build_site` checks `2.6`/`3.8`-tile rings inside Engineer's 5.2-tile reach), then **2 Engineers** (`desired_engs = 2`; drops to `0/1` under `enemy_camping_barracks`, rises to `3` if a building `<72% HP`).
  - Trains **3 Infantry** (`4` on `small_map <= 210`; dynamically 5–8 under rush/tank/air threat), then rushes **Factory-first** (`TechFocus::ArmorFirst` in 1v1/2v2), consistently completing Factory at **247–255s** unharassed.
- **Tech Locking & T2 Pre-Staging:**
  - `plan_production` locks Factory credits via `mid_lock` (`budget >= 850`, `eng >= 2`, `inf >= 2`, `<3` hostiles near base, no building `<50% HP`) or `close_lock` (`budget >= cost - 500`, `eng >= 1`, `inf >= 2`).
  - At `cost - 240`, `micro_engineers` caches a rear-biased `prestaged_site`, pre-stages Engineers within `6.0` tiles, and dispatches `BuildOrder` with conservative travel-income discount `((walk_dist / 3.6) * 8.5).min(110.0)` for zero-fail 1.7x 2-Engineer construction.
- **Unit Mix & Queue Handling:**
  - Exact per-`UnitKind` `shadow_queues` prevent over-training; `max_queue = 1` below `850 cr` (keeps capital liquid), `2` above.
  - Targets **54% Tanks** (`42%` vs mixed air; capped at `3–4` vs `enemy_air_only`), **18–30% Helis**, and **36–42% Infantry** (`min_inf_screen`: 4–5 standard, 7 vs air, 10 vs pure air).
  - Unlocks Helipad at `my_tanks >= 5` (`3` on maps `>=300`, `2` vs enemy air, or `credits >= 1750`) with `saving_helipad_latch` (`credits >= 1150`, `alive_tanks >= 3`). Once built, Helipad queues ahead of Factory (`reserve_for_heli_before_tank` when `tank_count >= 5` or `enemy_has_air`).
  - Late-game macro scaling: 2nd Factory at `2650 cr`, 2nd Helipad at `2900 cr` (`>=2` Helis), 2nd Barracks at `2950 cr`.
- **Economy, Scrap & Wave Tempo:**
  - Engineers reclaim safe scrap (`max_scrap_home = 90`, `40` approaching T2; checks `20.5`/`14.5`-tile enemy danger at target/midpoint) with home-perimeter `auto_reclaim` (`radius = 36.0`). Tanks deny enemy-side `>=180 cr` scrap (`>58` tiles from home) by crushing it.
  - `update_wave_commitment` holds pre-T2 Infantry defensively (until 10+ Inf), then releases **3-Tank (+2 Inf or 1 Heli)** or 4-Tank timing waves (7+ Inf + Tank vs pure air).

## Key Improvements Over Baseline (`champion_v3`)

- **Priority APM & Zero-Desync State (`mod.rs`, `state.rs`):** Replaces FIFO `admit_commands` + pre-admission mutation with 5-tier `admit_prioritized` and `record_admitted_commands`, preventing lost `BuildOrder`/queue/reload state under 120 APM bursts.
- **Shadow-Tracked Production & Tech Locks (`planner.rs`):** Exact `shadow_queues` eliminate double-queued Engineers; adds `enemy_camping_barracks` guard, `mid_lock`/`close_lock`, `saving_helipad_latch`, and `reserve_for_heli_before_tank`.
- **Zero-Walk Opening & Fast Build Retry (`planner.rs`, `tactics.rs`):** Immediate `2.6`/`3.8`-tile Barracks search, riverbank check (`is_terrain_passable(Tank)`), symmetric rear-arc sweep, `prestaged_site` staging, and 8-tick failed-build retry (vs 220-tick timeout).
- **Engineer Survival & Batched Repair (`micro_engineers`):** Adds home-base swarm evasion (`>=2` hostiles `<18.5` tiles unless building `<42% HP`), skips repairing swarmed buildings `>45% HP`, pulls Engineers to `<72% HP` buildings, and batches `RepairOrAssist`/`EngineerAutoMode`.
- **Infantry Ambush, Recon & Spotter (`micro_infantry`, `find_home_forest_spots`):** Caches 4 forward-arc Forest tiles (`11..28` tiles, ~5x EHP with Fortify); dispatches 1 early `scout_unit_id` to `mirrored_enemy_corner`; assigns 1 lateral `forward_spotter_id` (`+6.5` fwd, `±7.5` lat from `tank_centroid`); rescues garrisons at `<30% HP` (`Ungarrison`); scales `max_fortified` to `65%`/`85%` under attack/air (vs flat `25%`).
- **Reordered Tank Micro & Survival (`micro_tanks`):** Runs Anti-Bazooka kiting (`<14.5` -> `19.8` tiles, `CriticalSurvival`) *before* crush; adds `<34% HP` pullback (`25.5` tiles when a `>55% HP` ally is `<24` tiles), `21.2`-tile spotter standoff with `4.6`-spacing `FormationMove` (column `Move` `>52` tiles for bridges), stationary sweet-spot (`15.5..23.2`), Tank scrap denial, and pure-air Infantry escort leash (`14.5` tiles).
- **Standoff Helicopter Micro (`micro_helicopters`, `safe_heli_standoff`):** Replaces 14-tile `AttackEntity` dives with 8-angle `19.0`-tile `Move`/`FormationMove` standoff, instant `<16.6` -> `19.5`-tile AA evasion, and deeper salvo reload (`<=1` rocket unless near-kill `<=170 HP`, or `<52% HP` vs `champion_v3`'s `<=2` / `78%`).
- **Anti-Trickle Wave Discipline (`update_wave_commitment`):** Upgrades `champion_v3`'s 2-Tank wave to 3-Tank combined-arms timings gated on `base_safe_to_push` (`enemy_tanks_near_base == 0`, `enemy_inf_near_base < 4`).

## Strengths

- **Fastest Factory Tempo in Round 1 (272.8s avg; 247–255s unharassed):** Zero-walk Barracks, 2E/3I opener, and pre-staged 2-Engineer T2 beat `champion_v3` by ~45s and `opus_med` by 10–25s, inflicting both worst losses on `#2 opus_med`, `#3 hydrogen_high`, and `#4 helium_high`.
- **Anti-Rush & Anti-Infantry Resilience:** Forest+Fortify cover, `enemy_camping_barracks` protection, and pre-crush Anti-Bazooka kiting went **100% (24-0)** vs `sonnet_high`, `champion_v3`, and `baseline_v0` (holding `sonnet_high`'s 10–12 Infantry rushes even with a delayed 383s Factory).
- **APM Efficiency & Decisive Closing:** Clean batching and priority admission hold mean APM at 51.5 (0 drops) while 3-Tank timing waves convert advantages cleanly (31 outright wins, only 4 timeouts).

## Weaknesses & Counterplay Opportunities

- **Chronic Scrap Deficit (296 cr avg — half of `#2–#3`):**
  - Hard-caps at 2 Engineers unless a building `<72% HP`, restricts salvage to `auto_reclaim` radius `36.0` / `max_scrap_home = 90` (`40` approaching T2), and never escorts forward salvage.
  - Own pushing Tanks *crush* mid/enemy-side `>=180 cr` scrap (`micro_tanks:1471`) instead of salvaging it. **Counterplay:** Fight over mid-map and harvest with 3+ Engineers to out-scale its Tank count (as `carbon_med` did with 3 Engineers on seed 101).
- **Fragile Early Scout & Unreplaced Opening Losses:**
  - On maps `>210`, sends 1 of 3 opening Infantry (`scout_unit_id`) to `mirrored_enemy_corner`; it routinely dies between t=60–120s (`E/I=2/3 -> 2/2` across `round_1.md` logs) and is not replaced because `mid_lock` freezes Barracks at `inf >= 2`. **Counterplay:** Snipe the diagonal scout and pressure its 2 remaining Infantry / Barracks.
- **No Wave Abort / Trickling Reinforcements & Broken Tank Pullback:**
  - Units in `committed_attackers` are *never* removed until death (`state.rs:326`), and single-Tank reinforcements release whenever `committed_tanks_alive >= 2` (`state.rs:411`). Once `neon_high` loses the first armor clash, survivors and trickle reinforcements get wiped (`carbon_med` seed 101: `2/4/1` at t=300s -> `0/0/0` by t=450s).
  - Damaged Tank pullback (`<34% HP`) only fires with a `>55% HP` Tank `<24` tiles away and only backs to `25.5` tiles before immediately re-engaging. **Counterplay:** Win the initial 2–3 Tank trade via focus-fire/higher armor count, then counter-push into its empty staging point.
- **Dead Helipad Transition in 1v1 (`H=0` across all 12 logged matches):**
  - Helipad requires `my_tanks >= 5` or `credits >= 1750` (`saving_helipad_latch` needs `1150 cr` + `3` alive Tanks); continuous 400-cr Tank queuing keeps `credits` at `20–360 cr`, so it never adds air unless the opponent does first. **Counterplay:** Keep its alive Tank count `<5`, or force an awkward reactive Helipad + 7–10 Infantry pivot with an early Helicopter tech-switch.
- **Exploitable Unit Micro Hooks:**
  - *Engineer Focus-Fire Bait:* `micro_tanks` (`tactics.rs:1325`) prioritizes any enemy Engineer `<23.5` tiles (`d * 0.40`) via `AttackEntity` *before* stationary sweet-spot holding, pulling Tank fire off enemy Tanks and incurring `+0.09` moving spread.
  - *Barracks Camp Lockout:* Putting `>=2` combat units `<18.5` tiles of Barracks sets `enemy_camping_barracks` (`desired_engs = 0` while `inf < 5`), drives Engineers into evasion, and suppresses repair on buildings `>45% HP`.
  - *AA Tunnel Vision & Predictable Ambush Arc:* `micro_infantry` (`tactics.rs:789`) chases Helicopters `<26` tiles via `AttackEntity` ahead of garrisoning; home Forest guards always occupy the forward center-facing arc (`dot >= 0.10`, `11..28` tiles), vulnerable to off-angle flanks or spotted 24-tile Tank shelling.
