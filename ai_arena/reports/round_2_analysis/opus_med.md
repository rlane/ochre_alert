# Round 2 Neutral Analysis: `opus_med` (Claude Opus 5.5 Medium)

## Round 2 Result & Shift vs Round 1
- **Standing:** **#1 / 8** — **2097.2 Elo** (`+208.5` vs R1 #2 `1888.7`; `+281.8` ahead of #2 `neon_high`), **94.3%** score (`+24.6 pp`), **52W-2L-2TO** (R1: `30W-10L-16TO`; timeouts cut `28.6% -> 3.6%`).
- **H2H:** **8-0 (100%)** vs `sonnet_high`, `helium_high`, `hydrogen_high`, `champion_v3`, `baseline_v0`; **7-1 (87.5%)** vs `carbon_med` (flipped from R1's `12.5%`); **5-1-2 (72.6%)** vs `neon_high`.
- **Telemetry:** APM **84.8 / 120.0** (`0` drops), Avg Lost **18.8** (league-low, down from `38.9`), Avg Factory **464.5s** (vs R1 `328.7s`), Avg Scrap **57 cr** (vs R1 `629 cr`).
- **Meta Shift:** Pivoted from R1's passive Factory-first defense to a dedicated 1v1 mass-Infantry timing rush (`rush.rs`, 454L, `opus-med-r2`), paired with Oil Derrick scouting/capture and fixes for all three R1 macro bugs.

## Core Round 2 Strategy & Key Upgrades
- **All-In Rush Economy (`planner.rs:410-415, 535, 548`):** Active in 1v1 (`team_count == 2`, no allies/Tanks). `all_in` zeroes `saving_for_tech` and raises `max_inf = 30` during `Prep` (`tick < 3400` / `170s`) and `Attack` (`tick < 5200` / `260s`).
  - Drops `desired_engs = 1` while `inf_count < 11`; because Infantry buys at `80 cr` before `budget` hits `100 cr` (and the `eng_count == 0` guard skips `eng_count == 1`), it stays at `1E` throughout `all_in`.
- **Wave Launch & Reinforcements (`rush.rs:25-30, 45-109`):** Reserves 1 Infantry as `scout_id`. Launches `Prep -> Attack` when `reserve >= floor.max(seen + seen/2 + 1)` and `raid_power < 2.0` (`48t` home radius).
  - `floor = 17` (`LAUNCH_INF`, launching ~`t=120s` at `1E/18I`), relaxing to `13` (`LAUNCH_MIN`) at `tick >= 2900` (`145s`).
  - Hard-aborts `Prep -> Done` if `enemy_count_est(Tank) + enemy_count_est(Heli) > 0` or `tick > 3600` (`180s`).
  - Reinforces `Attack` in `PACKET_INF = 3` packets whenever `raid_power < 2.0`.
- **Rush Combat & Raze Micro (`rush.rs:157-454`, `mod.rs:285`):**
  - **Navigation & Plant-and-Shoot:** Marches to `mirrored_home` (2-team point symmetry), then `24*ring`-tile 8-point sweeps. Promotes `Stop` to `TacticalMicro` priority; rushers within `HOLD_R = 8.5t` of non-Engineer enemies `Stop` to eliminate ~2x moving-fire spread.
  - **Cohesive Focus:** Whole front closes on one nearest non-air `focus` (`<36t` of front centroid `fc`, `+12t` Engineer penalty; ignores lone Engineers when production is visible).
  - **3-Way Raze Split:** Near enemy production (`<45t`), once `front >= 3*k + 5` (`k` = non-Eng defenders `<30t`) or `b.hp < 0.4*max_hp && front >= 4`, splits into `cover = (3*k + (k>0)).min(front/2)`, up to `min(rest/2, 4)` Engineer `hunters` (`<14t` of building), and massed Bazooka `razers` (`dist + 20*hp_frac`).
- **Rush Abort / Retreat Trigger (`rush.rs:90-121`):** Evaluates `front` (committed Inf `<26t` of lead unit). Aborts to `RushPhase::Done` (`committed_attackers.clear()`, `retreat_until = tick + 400` / `20s`) if `front.is_empty() || hostile > mine * 1.15 + 1.0`.
  - `mine = sum(0.4 + 0.6 * hp/max_hp)`; `hostile` sums `enemy_seen` (`<=100t` / `5s`, `<28t` of `fc`) weighted `unit_power * (1.8 if fortified/garrisoned else 1.0)`.
- **Oil Derrick Logic (`rush.rs:189`, `tactics.rs:733, 883`, `planner.rs:208`):**
  - `scout_home_half` walks `scout_id` over a `12t` own-half grid (`d_home^2 <= d_foe^2 * 0.95`) until `>=2` Derricks are uncovered or `tick > 8000`.
  - Idle Engineers capture nearest safe own-half Derrick (`d_home^2 <= d_foe^2 * 1.1`, no enemy `<26t` in `300t`) via persistent `derrick_jobs` unless `pending_build` or `>=150 cr` scrap `<40t`. `is_valid_build_site` avoids `oil_derricks`.
- **R1 Bug Fixes & T2 Polish:**
  - **`enemy_army_prior` Un-Deadlocked (`tactics.rs:99, 220, 381, 444`):** Replaced `credit_cost/90` (`0.85x` kills, fixed `1.1x`) with `unit_power` (`1.0x` kills), decaying `prior_factor = 0.95 - 0.5*(waited/2400).min(1.0)`, and `1800`-tick (`90s`) Tank fallback (down from `3000t`).
  - **`behind` & 0-Engineer Fixes (`planner.rs:407, 589`):** Tightened `behind` from `my_power + 2.0` to `my_power * 1.4 + 3.0`; guarded Infantry queueing with `!(eng_count == 0 && !eng_in_flight && inf_count >= 1)`.
  - **Garrison Hygiene & Tank Micro (`tactics.rs:448, 915, 998, 1282`):** Disabled garrison/`guard_fortify` until `RushPhase::Done`; wave launches `Ungarrison` (`no_garrison_until = tick + 600`); damaged Tanks (`<36%` HP covered by `>55%` Tank `<18t`) pull back from `<20.5t` to `22.5t`; `HashMap`/`HashSet` replaced with `BTreeMap`/`BTreeSet`.

## Why It Dominated / Strengths
- **Exploited the Round 2 Fast-Factory Meta:** Every rival banked `2,200 cr` for a `245-272s` Factory behind `3-4` Infantry. `opus_med`'s cohesive `17+` Infantry wave hits at ~`120-160s` (`85-130s` before Tank #1) and melts small screens with `8.5t` stationary fire.
- **Anti-Repair Raze Execution:** Peeling up to `4` `hunters` onto repairing Engineers stops `140 HP/s` repair stalls that defeat naive Infantry rushes, letting massed Bazookas delete Barracks cleanly.
- **Clean T2 Recovery & APM Discipline:** Fixing `enemy_army_prior` and `0`-Engineer starvation dropped timeouts from `16` to `2`, while priority-sorted APM + rollback keeps `Stop` micro and production running at 120 APM.

## Weaknesses & Exact Counterplay for Round 3
- **How `neon_high` Beat It (Seed 105 `DesertIndustrial`) & Drew Twice:**
  - `neon_high`'s `enemy_inf_rush` detector scaled fortified/garrisoned defenders (`5-8` Inf) and halted Engineer feeding while Barracks was camped. On seed 105, `opus_med` bled from `18I` to `9I` (`t=120->180s`), left Barracks at `1912/4000 hp`, triggered its rush abort, and lost the T2 race (Factory `431s` vs `350s`; `0T` vs `2T` at `450s`, dead at `720s`).
  - In two draws (`neon_high` ~`0.60` avg score/TO), blunting the rush pushed `opus_med` into its cautious T2 fallback (`margin = 1.3 + 0.1*retreats`), locking into late-game stalemates.
- **How `carbon_med` Took Seed 109 (`SnowyAlpine`):**
  - `carbon_med`'s Forest-stealth spotter triggered `enemy_rush_detected` early; fortified Forest Infantry (`3x-4.9x` EHP) held Barracks untouched (`4000 hp`, `cr=1040` at `t=180s`), forced abort (`18I -> 11I`), beat `opus_med` to Factory (`468s` vs `481s`), and won Tank micro (`3T` vs `1T` at `600s`; `6T` vs `0T` at `864s`).
- **Exact Code Thresholds Rivals Can Exploit in Round 3:**
  1. **2-Infantry Poke Locks `Prep` Until Auto-Abort (`rush.rs:64-84, 106`):** Showing `>= 2` Infantry (`raid_power >= 2.0`) within **`48` tiles** of `opus_med`'s home hard-blocks both launch and all `3`-Inf reinforcement packets. Holding that poke past **`tick 3600` (`180s`)** auto-aborts `Prep -> Done` after `opus_med` has burned ~`1,400+ cr` on Infantry.
  2. **Trigger `Attack` Abort via `1.8x` Fortify/Garrison Weight (`rush.rs:93-105`):** Fortified/garrisoned Infantry count as **`1.8` hostile power** within `28t` of `fc` (`<=100t` memory). **`7-8` fortified/garrisoned Infantry** after chipping the wave (or `11-12` vs full `17I`) exceeds `mine * 1.15 + 1.0`, forcing a `20s` retreat and permanent `RushPhase::Done`. Showing **`1` Tank/Heli** pre-launch cancels `Prep` immediately (`rush.rs:74`).
  3. **Civilian Garrison Blindspot (`rush.rs:296-306`):** `micro_rush` **never targets civilian buildings** (`b.kind.is_production()` only) — garrisoning near Barracks yields immune DPS plus `1.8x` abort power.
  4. **Deny Raze Split & Out-Range `HOLD_R = 8.5t` (`rush.rs:318-392`):** Keeping **`k >= 5`** live defenders `<30t` blocks the `3*k + 5` raze split (`>=20` rushers needed). Fighting from **`9-15` tiles** keeps rushers outside `HOLD_R = 8.5t`, forcing them to `Move` with ~2x spread into stationary fortified fire.
  5. **Bait `hunters` & Punish Post-Rush T2 Lag:** Engineers `<14t` of Barracks peel up to `4` `hunters` off raze duty (pulling a damaged Engineer drags DPS away). After any blunted rush, `opus_med` trails by `80-180s` to Factory (`431-481s`) with mostly baseline `champion_v3` Tank/Heli micro and unescorted `scout_id`/Derrick Engineers (`pick_derrick` only checks `enemy_seen < 300t` / `26t`).
