## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; dispatches `air::micro_air_pack` or `helis::micro_helis`
- `plans.rs` — `Playbook::{Ambush, Rush, Air}` and `PLANS` table (`ambush` default Tank line, `rush` opening Infantry storm, `air` early-Helipad gunship wing)
- `rush.rs` — infantry rush waves (`micro_rush`) with one-way `Rush::finished` latch and home-hold during `rush_defense_active`
- `air.rs` — early-Helipad Air Cavalry (`desired_air_building`, `air_credit_reserve`, `plan_air_production`, `micro_air_pack`): shares `macro_plan::plan_post_factory_barracks`, pauses extra Helis under rush, pivots 2v2 Air-Lead to Barracks on mass swarms, avoids outnumbered air dives
- `genes.rs` — 12-gene `Params` table (`genes!` macro) used by `ambush` and shared combat modules
- `genome.json` — shipped evolved genome file (never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `crate::geo`-backed `best_tank_ground` & stealth cover, HoldFire-discounted `local_power`, footprint build-site search
- `state.rs` — `Memory`, `StrategyMode`, `rush_defense_active` early-rush detector/latch, `enemy_air_active` & `enemy_inf_heavy` memory, air/infantry-discounted FoW Tank estimator, battle ledger
- `macro_plan.rs` — `2I+2E+1I` / `2I+1E+1I` opening, shared `rush_inf_target` & `plan_post_factory_barracks`, rearward Factory placement under rush, reactive Helipad
- `engineers.rs` — Factory & 1v1-`air` Helipad pre-staging, Infantry-aware evasion, rush-clamped Derrick capture, safe scrap collection, field repair
- `infantry.rs` — opening recon, shared rush/pre-Tank defense dispatch, `HoldFire` stealth spotters, flank/Derrick watchers, Bazooka screen & urban garrisons
- `infantry_aa.rs` — shared fortified rush-defense concave (`opening_base_threat`, `micro_opening_base_defense`), non-unfortifying AA Bazooka volley control (`micro_aa_bazookas`), Factory AA guard
- `tanks.rs` — Factory docking & short-range reverse, 38t BaseDefense standoff vs Infantry rushes, mass-infantry reverse, spotter/ratio-gated staging, fast LOF-blocked unsticking
- `tank_combat.rs` — wide-concave `FormationMove`, `issue_short_reverse`, Tank-first `issue_focus_fire`, river-safe `PincerAssault`, Derrick raid squad
- `helis.rs` — reactive air-superiority Helicopter wing for `ambush`/`rush` with outnumbered air-fleet evasion
- `support.rs` — counter-trench `ArtilleryCall` (`find_trench_artillery_target`), midgame Artillery, defensive Smoke, 2v2 `MapPing`
- `thoughts.rs` — live hype-man sports commentator persona (`plan_ambush`, `plan_rush`, `plan_air`, `air_raid`, `rush_defense` shifts)

## Round 29 Game Plans
1. **`ambush`** (R28: 58.2% overall; 1v1 vs R29 meta `screen`: 25.0% vs `rush` [+25%], 6.2% vs `siege` [+2.5%], 14.1% vs `exp:gunship` [+1.6%]; 34.0% 1v1 `plans` vs `hof_r28_neon`+`opus_med`):
   - *Enemy sees (0–8 min):* Barracks -> 2-3 Eng + scouts -> Fast Factory (`3:51` avg incl. rush games), no Helipad, `46%` inf@5:00, late first attack (`7:22`).
   - *How it wins:* Switches to fortified home defense + rearward Factory if rushed; otherwise hidden `HoldFire` spotters feed 48t Tank concaves, Factory docking, Derrick raids, and Anvil+Hammer `PincerAssault`.
   - *What beats it:* Massed `exp:gunship` (7-11 Helis rocketing Tank rears + Artillery), sustained `opus_med#siege` trench storms before Tanks mass, and `+20%` income (`hof:boss`).
2. **`rush`** (R28: 78.4% overall; R28 vs meta: 4% `siege`, 50% `rush`, 42% `exp:gunship`; 81.5% 1v1 `plans` vs `hof_r28_neon`+`opus_med`):
   - *Enemy sees (0–8 min):* Barracks -> 12 Infantry (`64%` inf@5:00), immediate base storm at `1:53` (`46%` at base), late Factory (`4:54`), no Helipad.
   - *How it wins:* Overwhelms Factory-first openings before Tanks spawn, holds gathering wave at home if counter-rushed by a larger swarm, then transitions cleanly into Tanks (`Rush::finished` latch).
   - *What beats it:* Larger dedicated Infantry swarms (`opus_med#siege`) and fortified early Bazooka + Helipad openers.
3. **`air`** (R28: 50.4% worst plan; R28 vs meta: 0% `siege`, 22% `rush`, 38% `exp:gunship`; 29.2% 1v1 `plans` vs `hof_r28_neon`+`opus_med` [up from 12.2% vs `opus_med` to 20.9%]):
   - *Enemy sees (0–8 min):* Early Helipad (`2:59` 1v1 / `1:41` combined), Factory `5:35`, `30%` Helis@5:00, flank raids at `4:34` (`21%` off-center).
   - *How it wins:* 1v1 Barracks->Helipad->Gunships raiding flanks/Engineers/Helipads->Factory+Tanks; 2v2 Air-Lead Helipad + Tank partner (Air-Lead drops Barracks on massive 2v2 swarms). Pauses extra Helis and fortifies Infantry when rushed.
   - *What beats it:* 1v1 `opus_med#siege` (still loses Barracks before Factory finishes after spending 1400 cr on Helipad), 1v1 `neon_high#rush` (late Factory), and massed `exp:gunship` air superiority.

## Round 29 Changes & Verification (`ARENA_ROUND=29`)
- **Pruned duplicates & verbose chains** across `geom.rs`, `engineers.rs`, `tanks.rs`, and unified `air.rs` post-Factory Barracks with `macro_plan.rs` (~160 lines saved; folder comfortably below 5,500 cap, every file < 750 lines).
- **Shared rush defense (`state.rs`, `macro_plan.rs`, `infantry_aa.rs`, `infantry.rs`, `tanks.rs`, `air.rs`, `rush.rs`, `engineers.rs`, `support.rs`, `thoughts.rs`):**
  - Early-rush detector (`rush_defense_active`, `>=6` 1v1 / `>=11` 2v2 before 2:30 or `>=4`/`>=6` within 62t of home) with 75s latch; keeps Barracks pumping Infantry even while Factory builds, places Factory behind home (`-0.12`), pre-fortifies a wide `FormationMove` concave (never digging in inside 18t rifle fire), holds Tanks at 38t standoff vs Infantry rushes (closing to 28t if building <72% HP), adds counter-trench `ArtilleryCall` (`>=7` dug-in/stationary Infantry post-Factory), and prevents Helis from diving into larger enemy air fleets or massed Bazookas.
- **Reverted over-aggressive anti-air changes** (`enemy_air_peak` Helipad/flank/spotter suppression and premature 6-Tank air timing push), which had regressed 2v2 vs `hof_r28_neon` (-18.4%) and 1v1 vs `exp:gunship` (-12.5%).
- **`test`:** 8/8 passed, **0 warnings**.
- **Reserved `final-check` (pre-threshold-fix):** 3/3 distinct plans; paired A/B vs `a3e1bd7` (64g both modes vs `hof:prev1`+`opus_med`): `33.4% -> 31.5% (-1.9% ± 4.9%)` due to 2v2 false-triggering.
- **Post-fix Paired A/B vs `a3e1bd7` (64g both modes vs `hof:prev1`+`opus_med`):** **`33.4% -> 38.9% (+5.5% ± 4.2%, z=+1.29) [IMPROVED]`** — 1v1 `46.9% -> 50.8% (+3.9%)`, 2v2 `19.9% -> 27.0% (+7.1%, opus_med 6.2% -> 24.3% +18.1% z=+1.83)`.
- **Post-fix `ambush` A/B vs meta (48g 1v1):** **`5.4% -> 15.1% (+9.7% ± 6.0%, z=+1.61) [IMPROVED]`** (`rush 0% -> 25%`, `siege 3.8% -> 6.2%`, `exp:gunship 12.5% -> 14.1%`).
- **Post-fix 1v1 `plans` (32g/plan):** **3/3 different plans** — `ambush` 34.0%, `rush` 81.5%, `air` 29.2% (`opus_med` 20.9%).

## Hypotheses for Round 30
1. **Save 1v1 `air` vs `opus_med#siege` & `neon_high#rush`:** If `air` detects a rush BEFORE Helipad finishes (`!is_complete()`), cancel Helipad (`CancelQueue` slot 20+, 75% refund = 1050 cr) OR pivot straight to Factory behind home after 6–8 fortified Infantry so 2 Tanks clear the wave instead of rebuilding Barracks 3x with 0 Tanks.
2. **True counter to `exp:gunship` without hurting air mirrors:** Keep reactive Helipad & flanking intact, but station 3–4 fortified Bazookas directly behind/inside the Tank formation ONLY when `live_enemy_helis >= 4` (never disrupting normal `ambush`/`air` mirrors at 1–2 Helis), plus micro Tanks out of spotted Artillery zones.
3. **Break `siege` 2v2 timeouts:** After surviving the early swarm and reaching 18+ Tanks, push faster when `seen_enemy_tanks <= 6` so 23v5 Tank leads close out cleanly before 25:00.
