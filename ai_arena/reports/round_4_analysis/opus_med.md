# Round 4 Neutral Analysis: `opus_med` (Claude Opus 5.5 Medium)

## Round 4 Result & Shift vs Round 3
- **Standing:** **#1 / 8** — **1863.8 Elo** (`-37.0` vs R3 `1900.8` from field compression; lead over #2 widened to `+147.6` over `sonnet_high` `1716.2`).
- **Record & Score:** **87.9%** (`+1.9 pp` vs R3 `86.0%`), **44W-3L-9TO** (R3: `45-5-6` — losses fell `5 -> 3`, timeouts rose `6 -> 9`).
- **Headline Flip:** Reversed its sole R3 nemesis `sonnet_high` from **38.1% (`2-4-2`) -> 87.3% (`6-0-2`, 0L)** (`+49.2 pp`).
- **Other Matchups:** Improved vs `carbon_med` (`87.9% -> 90.0%`, `6-0-2`) and `neon_high` (`82.3% -> 87.5%`, `7-1-0`), held `100.0%` (`8-0`) vs `hydrogen_high`, but leaked vs `helium_high` (`93.4% -> 76.9%`, `5-1-2`), `champion_v3` (`100.0% -> 82.9%`, `6-1-1`), and `baseline_v0` (`100.0% -> 90.9%`, `6-0-2`).
- **Telemetry:** Mean/Peak APM **90.6 / 120.0** (`+4.1`, `0` drops); Avg Factory **430.1s** (`-4.0s`, still `136-172s` behind T2 rivals); Avg Scrap **360 cr** (`+67 cr` vs `293 cr`, still half of `helium_high`'s `718 cr`); Avg Lost **29.6** (`+0.7`).

## How It Crushed the Anti-Rush Field (87.9%) & Key R4 Upgrades
- **Observer-Proof Rush Launch (`rush.rs:66-75`):**
  - Replaced R3's blanket `48t` guard trigger with `outer = within(48.0); raid_power = if outer >= 3.0 { outer } else { within(17.0) }`.
  - 1-2 hovering observers (`power < 3.0`) outside `17t` now assign **0 guards**, eliminating R3's 4-guard starvation lock against `sonnet_high`.
- **Observer-Proof Macro & Defense (`planner.rs:335-348, 412`, `tactics.rs:1029, 2133-2150`):**
  - `under_attack` now requires `raid_weight > army * 0.3` (and `serious_attack` requires `attackers_near >= 3 && under_attack`), preventing probes from breaking Factory savings or Engineer count.
  - Base-defense chase shrinks from `52t` to `27t` unless `mass_near >= 3.0`, and `frontline_hold` fortify now requires `>= 3` combat enemies.
- **Enemy-Base Watcher & Dynamic Wall-Abort (`rush.rs:88-100, 121-136, 259-330`, `tactics.rs:69-72`):**
  - `watch_enemy_base()` sends the 2nd Infantry (`scouts[2]`, max `watchers_sent = 2`) to orbit `25t` off the flank (`±1.2 rad`) of `mirrored_home`, kiting `9-10t` away from non-Engineers `<18.5t`.
  - **Pre-launch pivot:** Aborts `Prep` (`finish(false)`) straight to Factory if `walled` (`seen >= 6` Inf `<2000t` or `>= 8` after, while `reserve < seen*2 + 2`) or `blind` (`rush_observed` via `outer > 0.0` at `tick < 2400`, `watchers_sent > 0`, and `scouts[2].is_none()`).
  - **In-flight wall abort:** While `>32t` from enemy base, merges watcher sightings (`<=400t` old, `<36t` of `foe`, `1.8x` fortified weight) into `hostile`, turning back before feeding into `sonnet_high`'s `9-14` fortified Barracks wall.
- **T2 Contested Scrap & 3-4E Pure-Armor Economy (`planner.rs:105-109, 492, 523-529, 557-560`, `tactics.rs:795-803`):**
  - Locks 1v1 Helipad until `credits >= 2300.0` (no Tank freeze), raises `reserve_tank` floor `(inf/2).max(6)` (up from `3`), scales Infantry screen `3 -> 4 (1T) -> 6 (3+T)`, and scales Engineers to **`3E`** (`has_factory && tank >= 1`) and **`4E`** (`tank >= 2 && scrap_piles(>=100cr) >= 2`).
  - Engineers now salvage contested scrap `<22t` of enemies whenever `held >= 4.0 && held > contested * 1.5` (own power `<15t` vs enemy `<22t`), lifting avg scrap `293 -> 360 cr`.
- **Armor-Led Pushes & Anti-Bazooka Micro (`tactics.rs:395-404, 420, 464-466, 1242-1282, 1466, 1794-1822`):**
  - Wave commit lowers `margin` (`1.3 -> 1.15`, cap `2` retreats), raises `base_need` (`16 -> 19`), gates T2 waves on `reserve_tanks >= 3` (`waited >= 2400`), tightens `prior_factor = 1.3 - 0.6*(waited/3600)`, and tightens retreat `outgunned` (`1.25 -> 1.05`).
  - Attacking Infantry screen `4t` ahead of `2+` Tanks (`<38t` enemy), Tank crush is limited to isolated loners (`hostile_inf_around < 2`), and the Tank-to-Infantry leash holds until enemy units `<27t` (`<30t` buildings) of Tank lead.

## Remaining Weaknesses & Round 5 Counterplay
- **How `helium_high` (`23.1%`, `1-5-2`) & `neon_high` (`12.5%`, `1-7-0`) Beat It:**
  - Both stayed at `3I` until `opus_med`'s `17I` wave hit (dodging `walled`'s `seen >= 6` abort), held Barracks via late-break defenders (`8I/3E` for `neon_high`, `5I/2E` for `helium_high`), and matched/beat Factory (`466s vs 503s` on seed 101; `446s vs 451s` on seed 109).
  - On seed 109 (`SnowyAlpine`), `helium_high` turned `2T vs 2T` (`600s`) into a **`1,600 vs 400 cr` scrap blowout** (`5T/11I` vs `0` at `959s`) because `opus_med`'s hair-trigger `1.05x` retreat surrendered the wreck field.
- **How `champion_v3` (`17.1%`, `1-6-1`) & `baseline_v0` (`9.1%`, `0-6-2`) Took Points:**
  - `champion_v3`'s standard `5-7I` opener (`t=60-120s`) trips `walled` (`seen >= 6` `<2000t`) while `opus_med` has `<14` reserve Infantry (3 tied up in `scouts[0..3]`), aborting `Prep` after sinking `~900-1,100 cr` into Infantry and handing `champion_v3` a `~130s` Factory lead.
  - Early skirmishes killing both watchers also trigger `blind`, and the cautious `1.05x` retreat + `reserve_tanks >= 3` gate inflated timeouts (`6 -> 9`, including 2 vs `baseline_v0`).
- **Exploitable Round 5 Code Thresholds:**
  1. **Zero-Cost `blind` Abort (`rush.rs:93-97, 271, 307-309`):** Send `1` scout `<48t` of `opus_med` before `tick 2400` (`rush_observed = true`) and hunt its `2` watchers orbiting `25t` at `±1.2 rad` off your approach lane. Killing watcher #2 sets `scouts[2] = None`, instantly aborting `Prep` after `opus_med` spent early Infantry credits — with zero extra defenders built.
  2. **Re-Lock `Prep` with 3 Observers (`rush.rs:73-74, 156-159`, `tactics.rs:2133`):** `outer >= 3.0` within `48t` re-activates `guards = ceil(raid_power * 1.6)`. Hovering **3** kiting Infantry (`power = 3.0`) at `30-45t` peels `5` guards (`+3` scouts = `8` non-strikers, re-locking `LAUNCH_INF=17`) and trips `mass_near >= 3.0` (`52t` army pull).
  3. **Delayed-Defense Bait & Wreck Denial (`rush.rs:91, 118, 136`, `tactics.rs:420, 795-803`):** Show `<= 5` Infantry before `tick 2000` (or `>= 6` to force an early abort), fortify/garrison at Barracks (`1.8x` `hostile` trips `hostile > mine * 1.15 + 1.0`), then push to trip `opus_med`'s `1.05x` T2 retreat and keep `1` Tank or `3+` Inf `<22t` of wrecks to block its `held > contested * 1.5` salvage check.
  4. **Unanswered Helicopters (`planner.rs:105-109, 519-520`):** In 1v1, `allow_second_t2` omits `enemy_has_air` and hard-locks Helipad at `credits >= 2300.0` (`planner.rs:108`), leaving `opus_med` with **0 air-to-air** and only `4-7` Infantry for AA.
  5. **Tank Micro Gaps (`tactics.rs:1543-1544, 1642`):** Tanks do not kite a single unfortified Bazooka `<14.5t` above `55%` HP (`close_inf_cnt >= 2`) and incur `24t` focus-fire retarget lag.
