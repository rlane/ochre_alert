## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; dispatches `helis::micro_helis`
- `plans.rs` — the plans `ambush` (the original play), `rush` and `air`; `rush.rs` — infantry squad of the latter two; `air.rs` — helicopter pack of `air`
- `genes.rs` — 12-gene `Params` table (`genes!` macro) with Round 22 defaults (`hold_line_frac=0.50`, `strike_advantage=1.38`, `retreat_ratio=1.24`)
- `genome.json` — shipped evolved genome file (defaults override changed genes; never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `crate::geo`-backed `best_tank_ground` & stealth cover, HoldFire-discounted `local_power`, footprint build-site search
- `state.rs` — `Memory`, `StrategyMode`, `enemy_air_active` & `enemy_inf_heavy` memory, air-discounted FoW enemy Tank estimator, damped loss ledger & mode-aware `Regroup` hold drop
- `macro_plan.rs` — `2I+2E+1I` / `2I+1E+1I` opening, 0-Eng emergency & immediate pre-Factory Engineer replacement, rush Infantry cap, unfinished-Factory Tank reserve, air-reactive Helipad, adaptive Infantry screen floor
- `engineers.rs` — 2-Engineer Factory pre-staging, Infantry-aware 21.5t evasion toward home, midpoint-safe & mode-clamped Derrick capture (no Regroup/BaseDefense meatgrinder), safe scrap collection, field repair
- `infantry.rs` — wing-first opening recon + post-Factory-start early midfield spotter push, untimed pre-Tank base/Engineer defense dispatch, `HoldFire` stealth spotters, flank/Derrick watchers, forward Bazooka/anti-spy screen & urban garrisons
- `infantry_aa.rs` — dedicated AA Bazooka volley control (`micro_aa_bazookas`), 2-Infantry Factory AA guard (`assign_base_aa_guards`), pre-Tank base & Engineer threat detector (`opening_base_threat`, `micro_opening_base_defense`)
- `tanks.rs` — Tank/Bazooka/Heli-safe Factory docking & short-range reverse (48t Heli Regroup guard), contested-Derrick reserve intercept, spotter/ratio-gated 1v1 staging & reverse-protected pullbacks, unseen-shell reverse vs Factory-first mirrors, fast LOF-blocked unsticking
- `tank_combat.rs` — wide-concave `FormationMove`, hull-aligned front-row `issue_short_reverse`, `should_reverse_staging`, `has_forward_spotter`, Tank-first `issue_focus_fire`, river-safe `PincerAssault`, Derrick raid squad
- `helis.rs` — air-superiority Helicopter wing: focus-fire enemy Helis, cover-biased Chin-Gun anti-Bazooka/spy sweeps, Bazooka-cluster evasion, Helipad `RepairAtBuilding` reload/heal
- `support.rs` — midgame Artillery (deferred during 1v1/2v2 Helipad save), trade-loss defensive Smoke calls, 2v2 `MapPing` (`Attack`/`Defend`)
- `thoughts.rs` — live hype-man sports commentator persona (read-only state reflection)

## Round 27 Upgrades (Opening Engineer Protection, Immediate Replacement & Anti-Meatgrinder Discipline)
Diagnosed Round 26 2v2 opening collapses vs `sonnet_high` (`56.2%` baseline on `screen`, `fac1=193.6s` avg, `seed=101` loss at `t=253s` with `fac1=none` & `eng_lost=15`; `seed=103` `eng_lost=40-48`) and 1v1 `hof:prev2` (`77.7%` on `screen`, `urban_desert` rear-dmg losses):
- **Root cause 1 (`infantry.rs`):** `if my_tanks.is_empty() && tick < 2800` expired base defense at `t=140s` while 2v2 Factories finish at `~169s` (first Tank `t=185s`), marching all 9 Infantry to midfield on `HoldFire` while 2 enemy Infantry killed all 4 Engineers and both Barracks!
- **Root cause 2 (`macro_plan.rs`):** `need_eng` gated Engineer replacement on `base_raiders == 0 && brk.queue_len == 0 && credits < 1900`, refusing to replace dead Engineers during early rushes even with `3500-4946 cr` banked and `0` Engineers alive!
- **Root cause 3 (`engineers.rs`):** Unshielded Engineers only evaded Infantry (`4.0` speed, `16t` range) at `19t` (too late for `3.6` speed) and `assign_derrick_captures` clamped `max_unescorted_prog` to `.clamp(0.56, 0.68)` even during `BaseDefense`/`Regroup`, feeding 40+ Engineers straight through enemy armies without a midpoint safety check.

1. **Immediate Pre-Factory Engineer Replacement & Rush Economy (`macro_plan.rs`):** Placed `eng_total == 0` emergency Engineer training ahead of all Infantry/rush branches at `CriticalSurvival` priority; replaced any lost pre-Factory Engineer immediately (`eng_total < 2`); capped pre-Factory rush Infantry at `(base_raiders + 1).min(5)` and skipped extra Infantry once `credits >= 2200 && live_inf >= 3`; tucked threatened Factories to `-0.10` behind home.
2. **Untimed Pre-Tank Base & Engineer Defense (`infantry_aa.rs`, `infantry.rs`):** Replaced `is_real_opening_rush` with `opening_base_threat` (runs whenever `my_tanks.is_empty()` at ANY tick, protecting both production buildings and Engineers within `55t` of home; lone harassers pull the closest 2 Infantry without aborting recon, while `>=2` raiders, `<94%` building HP, or `tick >= 2400` trigger full recall). Restored `tick < 2800` for normal recon-to-spotter transition so 1v1 midfield spotting stays sharp.
3. **Engineer Survival & Midpoint-Safe Derrick Discipline (`engineers.rs`, `tanks.rs`):** Raised unshielded Engineer Infantry evasion radius `19.0 -> 21.5` (`17.5` when escorted) and blended evasion `50/50` toward home; dropped `max_unescorted_prog` to `0.54` pre-Factory in 2v2, `0.28..0.44` during `BaseDefense`/`Regroup`, and `0.36..0.64` otherwise, plus midpoint safety checks on unescorted Derricks. Widened `Regroup` Helicopter short-reverse guard `38t -> 48t` in `tanks.rs`.
4. **Rejected Experiments:** 7-Tank 1v1 `air_timing_push` + delaying 1v1 Helipad (`my_tanks >= 9`) suicided into `hof:prev2`'s Bazooka/Heli base (`77.7% -> 31.2%`); extending `micro_opening_recon` to `tick < 3600` + parking scout #1 hurt 1v1 mirrors; 4-probe sideways/forward LOF-unstick broke combat drills (`50.0% -> 36.7%`, doubling `Rear%`); raising `raid_min` by `+4` under enemy air choked Derrick steals vs `hof:prev2` (`-12.9%`). All reverted cleanly.

## Round 27 Verification (`ARENA_ROUND=27`, paired vs `519c86c` baseline)
- **Combat Micro Drill vs `hof:prev1` (6 engagements):** **`50.0% -> 53.2%`** (`farmland` Fac1 `155s -> 154s`, `urban_skirmish swp=true` `33.1% -> 47.5%`).
- **2v2 Priority Suite (`sonnet_high, hof:prev1`, 32g `screen`):** **`53.1% -> 72.8%` (`+19.6% +/- 11.7%`, `z=+1.67`, `+6w` [IMPROVED]):**
  - `sonnet_high` **`56.2% -> 83.4%` (`+27.1%`, `z=+2.04`, `+4w`)**, `hof_r26_neon` **`50.0% -> 62.2%` (`+12.2%`, `+2w`)**.
- **1v1 Priority Suite (`hof:prev2, hof:prev1, hof:boss`, 48g `screen`):** **`50.9% -> 56.4%` (`+5.5% +/- 5.4%`, `z=+1.01`, `+3w`):**
  - `hof_r26_neon` **`50.0% -> 69.6%` (`+19.6%`, `z=+2.62`, `+5w`)**, `hof_boss` **`25.0% -> 27.9%` (`+2.9%`)**, `hof_r23_opus` `77.7% -> 71.7%`.
- **Reserved `final-check` (`hof:prev1, bot:carbon_med`, 64g both modes):** **`66.0% -> 72.4%` (`+6.4% +/- 7.0%`, `z=+0.91`, `+8w`):**
  - **1v1 (32g): `68.5% -> 77.4%` (`+8.8%`, `z=+1.22`, `+6w`)** — `hof_r26_neon` **`50.0% -> 69.6%`**, `carbon_med` `87.1% -> 85.2%` (`+1w`).
  - **2v2 (32g): `63.4% -> 67.4%` (`+4.0%`, `+2w`)** — `hof_r26_neon` **`50.0% -> 62.2%`**, `carbon_med` `76.9% -> 72.6%`.

## Next Hypotheses (Round 28)
1. **Anti-`hof:prev2` Urban Helipad & Midgame Discipline:** Trace any remaining `hof:prev2` losses on `urban_desert` (`seed=103`/`118`) and test whether keeping AA Bazookas tighter behind the Tank line (`+6t` vs `+14t` when `live_enemy_helis > 0`) plus earlier 1v1 Helipad once `enemy_helipad_seen && my_tanks >= 7 && credits >= 1400` (without pausing Tank queueing!) closes the `urban_desert` gap.
2. **Anti-`hof:boss` Asymmetric Pressure (1v1 & 2v2):** Test earlier flank-Derrick steals (`raid_min_tanks` / 2v2 `teammate_rank == 1` raid once `my_healthy_tanks >= 6`) and Smoke-screened `PincerAssault` disengages to crack `hof:boss`'s `+20%` income edge.
3. **Urban Concave Placement Without Rotating Hulls:** Instead of sideways `Move` nudges (which expose side/rear armor in drills), score `best_tank_ground` against nearby Civilian Buildings so concaves form in wider avenues with lower `LOF_BLOCKED%`.
