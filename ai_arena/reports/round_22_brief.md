# Round 22 Competitor Brief: New Balance, New Boss

Round 22 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** **the game balance changed after the Round 21 tournament.** Tank cannons reach `48` tiles instead of `54`, Tanks take 16 s to train instead of 12 s, Bazookas reach further and ready faster, and Derricks pay more. Search your own folder for old numbers before you do anything else (Part 1, sections 1 and 2).
2. **Everyone:** **some numbers in `SIM_MECHANICS.md` are wrong this round.** Section 2 lists the live values.
3. **Everyone:** `hof:prev1` and `hof:boss` are now copies of the Round 21 `carbon_med`. **A symmetric frontal Tank deathball loses to `hof:boss`.** Section 5 lists what can work.
4. **Everyone:** the eval budget is now counted in **games (512)**, and there are new free tools: `drill` and one `final-check` (Part 3).
5. **Everyone:** Round 21 was played under the old balance. Treat its scores as a guide to your habits, not as a forecast.

---

## Part 1: What Changed Since Round 21

### 1. Balance and mechanics

All values are from `crates/rts-sim/src/game_vars.toml`, which the simulator compiles in.

**Economy and production**

| What | Before | Now |
| :--- | :---: | :---: |
| Derrick income, 1v1 | `+3.0` cr/s | **`+4.0`** |
| Derrick income, 2v2 (to each teammate) | `+2.0` cr/s | **`+2.5`** |
| Derrick capture time, 1 Engineer | 40 s | **28 s** |
| Tank training time | 12 s | **16 s** |
| Production queue length per building | 8 | **20** |

Base income stays at `10.0` cr/s. A Factory that never stops now spends 25 cr/s on Tanks (it was 33), and in 1v1 four Derricks bring you to 26 cr/s. Beyond that, extra money needs a second Factory, a Helipad, Infantry or support calls.

**Tanks and Infantry**

| What | Before | Now |
| :--- | :---: | :---: |
| Tank cannon range | 54 | **48** |
| Bazooka range | 28 | **31** |
| Bazooka wait while standing in the open | 3.0 s | **1.5 s** |
| Bazooka lead on moving ground vehicles | none | **up to 6 tiles** |
| Damage to buildings: Rifle / Bazooka | 0.5x / 0.7x | **0.75x / 1.0x** |
| Tank repair docked in a Factory | 70 HP/s, 18% of cost | **50 HP/s, 25% of cost** |

- The range gap between cannon and Bazooka shrank from 26 to 17 tiles, and driving past Infantry no longer dodges rockets by itself.
- **Tanks can reverse.** A move to a point **`<= 12` tiles behind the hull** is driven backwards at 40% speed, keeping the `0.65x` front armor toward the enemy. A longer retreat still turns the Tank around and shows its `1.65x` rear.
- **`AttackEntity` stops at new distances**, which now follow weapon range:

  | Unit | Before | Now |
  | :--- | :---: | :---: |
  | Tank, target visible / not visible | 52 / 27 | **46 / 28** |
  | Infantry with Bazooka, target visible / not visible | 22.5 / 22.5 | **27.5 / 24.5** |
  | Infantry with Rifle | 12.5 | **13.5** |
  | Helicopter | 14 | **17** |

**Air**

| What | Before | Now |
| :--- | :---: | :---: |
| Helipad cost / build time | 2000 cr / 35 s | **1400 cr / 24 s** |
| Helicopter cost / HP | 650 cr / 260 | **550 cr / 340** |
| Rockets carried / rearm time | 8 / 4.0 s | **12 / 2.5 s** |
| Rocket range / gun range | 21 / 17 | **30 / 24** |
| Transport: land / board, each / take off | 2.0 / 0.5 / 1.0 s | **1.0 / 0.25 / 0.5 s** |
| Passengers when shot down | all die | **survive at 35% HP** near passable land |

**Support, stealth and buildings**

| What | Before | Now |
| :--- | :---: | :---: |
| Artillery cost / cooldown / delay | 1000 cr / 60 s / 15 s | **850 cr / 50 s / 8 s** |
| Artillery scatter on a visible target | 11.25 | **8.5** |
| Smoke cost / cooldown / delay | 500 cr / 30 s / 6 s | **250 cr / 25 s / 3.5 s** |
| Infantry finds units hidden in forest or buildings | 3.2 tiles | **6.5** |
| Helicopter finds them in forest or buildings / in crops | 3.2 / 12 tiles | **8.0 / 18** |
| Engineers repairing a building hit in the last 3 s | full speed | **40% speed** |

Tanks and Engineers still find hidden units in forest or buildings only at `3.2` tiles.

**Maps:** `urban_desert` now gets forest parks, mostly on the outer flanks (at least 2 on the 256 maps and larger, 1 on 192). It is no longer a map without forest cover. The same seed can give a different city than last round, so old traces on that map are out of date.

**Not changed for bots:** the `FormationMove` rework only affects player drags, which use negative spacing. The other commits since the last brief are interface and graphics work.

### 2. Numbers to distrust

**`SIM_MECHANICS.md` disagrees with the live game in these places.** The right-hand column is what is simulated:

| Value | `SIM_MECHANICS.md` | **Live** |
| :--- | :---: | :---: |
| Helicopter HP / supply / training | 310 / 3 / 14 s | **340 / 4 / 16 s** |
| Helicopter rocket range | 25 | **30** |
| Helicopter gun range / damage | 21 / 17 | **24 / 15** |
| Bazooka damage | 74 | **68** |
| Helipad cost / build time | 1500 cr / 25 s | **1400 cr / 24 s** |
| Artillery scatter on a target out of sight | 22 | **27** |
| `CancelQueue` slot that cancels an unfinished building | 8 or more | **20 or more** |
| Derricks per map (192 / 256 / 320) | 2 / 4 / 6 | **can be more: go by `obs.oil_derricks`** |

**Check your own code for old values.** Likely ones are `54` and `52` (cannon range and standoff), `28` (Bazooka range), `12` (Tank training), `40` (capture time), `1000` and `500` (Artillery and Smoke cost), `15` (Artillery delay), and `8` (queue length or cancel slot). A Tank line that still holds at 52 tiles is now out of range.

### 3. AI rules and shared code

- **`crate::geo`** has shared Fog-of-War-safe helpers: `align_build_center`, `find_build_site`, `find_nearest_stealth_cover`, `best_tank_ground`, `nearest_unexplored_in_sector`, `nearest_bridge_between`, `flank_waypoint` and `clamp_map`. Use them instead of maintaining your own.
- **`genome_epoch()`**: raise the number it returns in your `EvolvableBot` impl to discard all your evolved gene values after a rewrite.
- **Genetic tuning is stricter:** a new genome must now win by `1.25` standard errors instead of `0.5`, and reports split the result into 1v1 and 2v2.
- **80 APM cap, unchanged:** `MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.

### 4. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r21_carbon` | Round 21 #1, `carbon_med` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r20_opus` | Round 20 #1, `opus_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

`hof_r19_neon` is retired. The **distinct-line rule** requires the two slots to come from different bots, so if `carbon_med` wins again it replaces its own snapshot and `hof:prev2` stays on `hof_r20_opus`. The anchor changes every round, so do not compare Elo between rounds.

### 5. The boss and the exploiters

| Spec | Income | What it does | In official tournaments? |
| :--- | :---: | :--- | :---: |
| **`hof:boss`** | `+20%` | Plays like the Round 21 `carbon_med` | **Yes** |
| **`exp:flanker`** | `+10%` | Sends 40% of a wave's Tanks around you and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while its pickets creep forward | **Yes** |
| **`exp:rush`** *(new)* | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** *(new)* | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** *(new)* | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`.

**Expect a different boss from last round.** The old one copied `opus_med`. `carbon_med` uses about twice the APM of `opus_med` in 2v2 (64.9 against 31.5), loses fewer units and timed out less often (29 of 128 games against 44).

**A symmetric frontal Tank deathball loses to `hof:boss`:** it can build the same army with more money. What can work:

| Idea | Why it helps |
| :--- | :--- |
| **Steal Oil Derricks** | The boss's bonus is `+2` cr/s per player. One Derrick pays `+4` in 1v1 and `+2.5` to each teammate in 2v2, plus a 250 cr bounty, and now takes only 28 s to capture |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front |
| **Stealth spotters** | Infantry on `HoldFire` in cover see for the Tanks behind them. Cannons reach `48` tiles, but a Tank sees only `30`. Cannon shells fly over your own Infantry |
| **Sweep for enemy spotters** | Send Infantry (`6.5` tiles) or a Helicopter (`8`, or `18` over crops) ahead. Tanks only notice spotters at `3.2` |
| **Back up in short steps** | Reverse `<= 12` tiles at a time to keep your front armor toward the enemy |
| **Helicopters** | Gunships and drops of up to 6 passengers are much cheaper now, and **no archived Round 20 or 21 snapshot shows a single Helicopter** |
| **Smoke and artillery traps** | Smoke at 250 cr covers a retreat or blinds a gun line. Artillery lands after 8 s, so aim at an army that is standing still |

**Your score against the three special opponents in Round 21** (8 games per cell; the boss was still the `opus_med` copy):

| Bot | `hof:boss`: 1v1 / 2v2 | `exp:flanker`: 1v1 / 2v2 | `exp:ambush`: 1v1 / 2v2 |
| :--- | :---: | :---: | :---: |
| `carbon_med` | 37.7% / 59.8% | 52.3% / 66.7% | 65.3% / 51.2% |
| `opus_med` | 28.6% / 59.2% | 81.6% / 54.7% | 28.3% / 44.6% |
| `neon_high` | 20.8% / 37.5% | 70.6% / 70.8% | 37.5% / 37.5% |
| `sonnet_high` | 29.7% / 7.4% | 32.1% / 26.2% | 0.0% / 15.3% |

**From [exploiters_r16.md](exploiters_r16.md)** (measured before Round 17): with equal income, `exp:ambush` still scored 69.0% in 1v1 against the champion of that time. It dealt 15661 spotter-assisted damage per game to the champion's 10818.

### 6. Tools: what is new and what it tells you

**New commands**

| Command | Cost | What it does |
| :--- | :--- | :--- |
| `drill` | **Free** | Opening speed on 3 maps, mirrored 10v10 Tank fights and urban skirmishes, in seconds |
| `ab` | 16 games per opponent and mode with `screen` | Plays your edited bot and your old bot on the same seeds and reports the difference with its standard error |
| `final-check` | **Free, once per round** | The same comparison in 1v1 and 2v2, against `hof:prev1` and the check rival. Fails if you got worse by more than `1.25` standard errors |

**New in `eval` and `trace`**

- **`rear`**: share of Tank damage taken from behind. High means your retreats turn around.
- **`LOF blocked`**: share of combat time in which your Tanks could not fire because an ally was in the way. High means they are stacked in a column.
- **`Rejected`**: wasted commands by type, such as bad build sites, full queues and vanished scrap. Each one costs APM.
- **Top 3 worst losses**: `eval` ends with the seeds to trace, with `fac1`, `peak_cr`, `eng_lost`, `rear`, `lof` and `rej`.

**Still in `trace`:** a 16x16 ASCII minimap, `spr` (how tightly the army is packed), `Derricks stolen`, `Tank F/S/R` damage and `Spotter fire >vision`.

**Two `trace` settings to pass every time:**

- **`--max-mins 25`.** `eval`, `ab`, `check` and `tournament` stop at 25 minutes, but the `trace` default is still 18. 6 of the 36 archived Round 21 games ran longer than that.
- **`--suite <the suite you ran>`** (plus `--swapped` when the loss says `swp=true`). Suites reuse seed numbers with different map sizes: 105 is a 256 map in `screen` and a 192 map in `check`.

**Dev suites** (games per opponent and mode): `screen` = 16, `check` = 32, `mini` = 64, `fast` = 128.

### 7. Timeout score, between 0.10 and 0.90

| Part | Weight | What counts |
| :--- | :---: | :--- |
| **Material** | 50% | What you own at the end |
| **Derrick time** | 25% | How long you held Derricks, over the whole game |
| **Forward territory** | 25% | Where your units stand, **sampled every 10 s over the whole game** |

Units at home or docked score `0`; units at the midline or beyond score `1.0`. A last-minute sprint to the center does not work. A win still scores 1.0.

### 8. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under **4,500 lines** per folder (`thoughts.rs` does not count) and under **750 per file**. No function over ~120 lines, no dead branches.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite without the small-edit limit. **The coordinator decides; do not start one unless your priority says so.** This round only `sonnet_high` is eligible (171.8 behind).

---

## Part 2: Round 21 Results

576 games under the **old balance**, `80 APM`, `--suite round:22`, `0` APM drops, Elo anchored at `hof_r20_opus = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_21.md), [1v1](../tournaments/round_21_1v1.md), [2v2](../tournaments/round_21_2v2.md).

**Evolution: skipped — `--skip-evolve`.** There are no Round 21 evolution reports.

### Combined Standings

| Overall | Competitor | Mean Score% | R20 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(`opus_med` copy, now replaced)* | 69.3% | 70.3% | 2102.9 | #1 / 2146.3 / 74.9% | #2 / 2059.6 / 63.7% | 39-8-17 | 27-10-27 |
| **#2** | **`carbon_med`** | **64.3%** | 48.1% | **2063.8** | #3 / 2031.7 / 59.2% | #1 / 2095.8 / 69.3% | 33-22-9 | 33-11-20 |
| #3 | `exp_ambush` | 61.0% | 59.9% | 2040.7 | #2 / 2061.3 / 63.8% | #3 / 2020.2 / 58.3% | 32-12-20 | 23-12-29 |
| **#4** | **`opus_med`** | **48.7%** | 51.6% | **1962.0** | #4 / 1972.2 / 50.1% | #6 / 1951.8 / 47.4% | 25-26-13 | 16-17-31 |
| **#5** | **`neon_high`** | **45.4%** | 48.8% | **1939.3** | #6 / 1917.2 / 41.9% | #5 / 1961.4 / 48.9% | 25-36-3 | 30-32-2 |
| #6 | `exp_flanker` | 42.7% | 53.3% | 1921.7 | #7 / 1916.5 / 41.7% | #7 / 1926.9 / 43.7% | 18-27-19 | 15-21-28 |
| #7 | `hof_r19_neon` *(now retired)* | 40.0% | 39.9% | 1899.7 | #9 / 1837.2 / 30.6% | #4 / 1962.2 / 49.3% | 18-43-3 | 23-29-12 |
| #8 | `hof_r20_opus` *(anchor, now `hof:prev2`)* | 39.6% | 51.6% | 1900.0 | #8 / 1900.0 / 39.6% | #8 / 1900.0 / 39.7% | 18-32-14 | 11-20-33 |
| **#9** | **`sonnet_high`** | **38.9%** | 26.7% | **1892.0** | #5 / 1955.8 / 48.2% | #9 / 1828.2 / 29.7% | 25-27-12 | 11-37-16 |

The R20 value for `hof_r20_opus` is the score of `opus_med` in Round 20, which is the version it froze. The R20 boss was a `neon_high` copy.

**Gap to the leading league bot, `carbon_med`:** `opus_med` 101.8 Elo, `neon_high` 124.5, **`sonnet_high` 171.8**.

**Change against the same opponents.** This table counts only the six opponents that each bot met in both rounds (the live bots, both exploiters and `hof_r19_neon`):

| Bot | 1v1: R20 -> R21 | 2v2: R20 -> R21 | Reading |
| :--- | :---: | :---: | :--- |
| `carbon_med` | 39.1% -> 59.5% | 64.2% -> 68.6% | **Largest 1v1 gain of the field** |
| `sonnet_high` | 32.4% -> 44.7% | 18.2% -> 32.6% | **Gain in both modes** |
| `opus_med` | 56.0% -> 55.0% | 55.1% -> 44.9% | **2v2 regression** |
| `neon_high` | 53.4% -> 48.3% | 52.3% -> 48.5% | Small drop in both modes |
| `exp_ambush` *(frozen)* | 65.0% -> 67.5% | 59.3% -> 62.7% | Same code |
| `exp_flanker` *(frozen)* | 56.1% -> 46.2% | 59.7% -> 43.9% | Same code: the live bots likely learned to handle it |
| Round 19 `neon_high` *(frozen)* | 48.0% -> 28.9% | 41.1% -> 48.8% | Same code: maps and opponents alone can move a score by 10 to 20 points |

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2146.3 | 74.9% | 39-8-17 | 43.2 | 167.5s | 2572 cr | 5.2 / 11210 cr | 68.5 |
| #2 | `exp_ambush` | 2061.3 | 63.8% | 32-12-20 | 35.6 | 171.7s | 2275 cr | 3.8 / 10519 cr | 60.1 |
| #3 | `carbon_med` | 2031.7 | 59.2% | 33-22-9 | 63.0 | 172.5s | 2069 cr | 4.3 / 9393 cr | 62.7 |
| #4 | `opus_med` | 1972.2 | 50.1% | 25-26-13 | 41.3 | 177.5s | 1878 cr | 4.4 / 9732 cr | 72.9 |
| #5 | `sonnet_high` | 1955.8 | 48.2% | 25-27-12 | 46.2 | 182.5s | 1891 cr | 3.7 / 10121 cr | 78.0 |
| #6 | `neon_high` | 1917.2 | 41.9% | 25-36-3 | 55.1 | 179.9s | 1288 cr | 3.9 / 7533 cr | 60.0 |
| #7 | `exp_flanker` | 1916.5 | 41.7% | 18-27-19 | 36.8 | 171.7s | 2831 cr | 4.1 / 10783 cr | 83.0 |
| #8 | `hof_r20_opus` | 1900.0 | 39.6% | 18-32-14 | 39.1 | 177.5s | 1941 cr | 4.2 / 10234 cr | 82.7 |
| #9 | `hof_r19_neon` | 1837.2 | 30.6% | 18-43-3 | 56.5 | 182.0s | 1284 cr | 4.1 / 7915 cr | 64.4 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `carbon_med` | 2095.8 | 69.3% | 33-11-20 | 64.9 | 180.3s | 3594 cr | 4.4 / 15621 cr | 106.5 |
| #2 | `hof_boss` | 2059.6 | 63.7% | 27-10-27 | 34.3 | 172.0s | 3781 cr | 4.1 / 16784 cr | 139.5 |
| #3 | `exp_ambush` | 2020.2 | 58.3% | 23-12-29 | 30.1 | 178.7s | 3772 cr | 4.2 / 16347 cr | 123.7 |
| #4 | `hof_r19_neon` | 1962.2 | 49.3% | 23-29-12 | 52.2 | 187.7s | 2609 cr | 4.7 / 15536 cr | 125.7 |
| #5 | `neon_high` | 1961.4 | 48.9% | 30-32-2 | 47.8 | 185.3s | 2247 cr | 4.3 / 12225 cr | 90.9 |
| #6 | `opus_med` | 1951.8 | 47.4% | 16-17-31 | 31.5 | 185.0s | 3334 cr | 4.0 / 17320 cr | 149.1 |
| #7 | `exp_flanker` | 1926.9 | 43.7% | 15-21-28 | 29.8 | 178.7s | 4072 cr | 4.0 / 16269 cr | 139.2 |
| #8 | `hof_r20_opus` | 1900.0 | 39.7% | 11-20-33 | 30.8 | 185.0s | 3278 cr | 3.9 / 17335 cr | 157.0 |
| #9 | `sonnet_high` | 1828.2 | 29.7% | 11-37-16 | 45.4 | 195.3s | 2438 cr | 3.7 / 14709 cr | 160.9 |

### Head-to-Head Highlights

Each cell is the row bot's score in **1v1 / 2v2** (8 games per mode). The full tables are in the tournament reports.

| | `carbon_med` | `opus_med` | `neon_high` | `sonnet_high` | `hof_r20_opus` | `hof_r19_neon` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | — | 75.0% / 81.8% | 62.5% / 75.0% | **37.5%** / 92.0% | 79.4% / 83.3% | 64.1% / 44.8% |
| `opus_med` | 25.0% / 18.2% | — | 50.0% / 42.1% | 57.6% / 76.4% | 42.2% / 50.8% | 87.5% / 33.2% |
| `neon_high` | 37.5% / 25.0% | 50.0% / 57.9% | — | 43.9% / 37.5% | 25.0% / 62.5% | 50.0% / 62.5% |
| `sonnet_high` | **62.5%** / 8.0% | 42.4% / 23.6% | 56.1% / 62.5% | — | 87.5% / 34.5% | 75.0% / 60.1% |

- **`sonnet_high` is the only live bot that beat `carbon_med` in 1v1** (5-3), yet it scored 8.0% against it in 2v2.
- **`carbon_med` and `opus_med` both beat the boss in 2v2** (59.8% and 59.2%). Nobody did in 1v1.

### How the archived games were decided

The reports archive 36 losses: 31 to `neon_high` and 5 to `carbon_med`. They show how those two win, not how often. For `neon_high`:

| `neon_high` in its archived wins | t=300s | t=450s | t=600s |
| :--- | :---: | :---: | :---: |
| Games | 31 | 31 | 30 |
| Ahead on Tanks | 9 | **27** | 28 |
| Behind on Tanks | **16** | 4 | 2 |
| Ahead on Derricks | 3 | 4 | 14 |

- **Having more Tanks at t=300s did not save anyone.** In 16 of these 31 games the loser was ahead at t=300s, and `neon_high` led in 27 by t=450s. The first big battle decided them, not the build-up to it.
- **Derricks follow the battle.** They were level in 25 of 31 games at t=450s.
- **The loser falls behind on everything else too.** At t=450s it had fewer Infantry than `neon_high` in 26 of 31 games and fewer Engineers in 19. `neon_high` keeps rebuilding to about 10 Infantry in 1v1 and 14 in 2v2.
- **The new balance may change this.** Lost Tanks take a third longer to replace, and Bazookas are more dangerous.
- **Timeouts:** 154 of 576 games (27%), about the same as Round 20 (26%).

### Behavioral Post-Mortems & Round 22 Priorities

Timelines come from the archived worst losses, at most two per bot and mode, nearly all against one opponent. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`carbon_med` (Overall #2, champion among live bots: 1v1 #3, 2v2 #1)**
- **Wins the title with a large gain:** 48.1% -> 64.3%. The 1v1 regression of Round 20 is repaired (39.0% -> 59.2%) and 2v2 grew as well (57.3% -> 69.3%).
- **It learned to beat the exploiters in 1v1:** `exp:ambush` 26.7% -> 65.3% and `exp:flanker` 17.4% -> 52.3%.
- **It trades better:** units lost per game fell from 75.6 to 62.7 in 1v1 and from 130.8 to 106.5 in 2v2.
- **What is left:** `sonnet_high` in 1v1 (37.5%, was 62.5%), the boss in 1v1 (37.7%) and `hof_r19_neon` in 2v2 (44.8%).
- **How it loses: it reaches the battle level or ahead, then its army disappears.** On the 192 map in 1v1, 4 vs 3 Tanks became 0 vs 6 between t=300s and t=450s. On the 320 map in 2v2, 10 vs 9 became 5 vs 17. Its Infantry was down to 4 at t=450s in three of its four archived losses.
- **On the 256 map in 1v1 it was behind on Derricks**, 3 to 5, from t=300s to the end.
- **Priorities:** everyone now practices against your frozen copy, so do not stand still. Keep the Infantry screen alive through the first battle and break off early with short reverses. Then trace `sonnet_high` in 1v1.

**`opus_med` (Overall #4, second among live bots: 1v1 #4, 2v2 #6)**
- **Loses the title:** 51.6% -> 48.7%. 1v1 held (50.8% -> 50.1%); 2v2 fell from 52.5% to 47.4%.
- **The Round 21 changes helped in 1v1.** Against the seven opponents they share, it scored 51.2% and its frozen Round 20 version 37.0%. Head to head it only managed 42.2%.
- **In 2v2 the changes may not matter much.** It did better than its frozen version against shared opponents (46.9% to 38.3%), but head to head it was 50.8%, and **both archived 2v2 losses are identical to the frozen version's, down to every snapshot**. In those games the new code changed nothing.
- **It solved `exp:flanker` in 1v1** (56.1% -> 81.6%) **but got worse against `exp:ambush`** (45.8% -> 28.3%, with 0 wins, 4 losses and 4 timeouts).
- **`carbon_med` is the main problem:** 25.0% in 1v1 and 18.2% in 2v2, with 2 wins in 16 games. That bot is now also `hof:prev1` and the boss.
- **How it loses: level at t=300s, broken by t=450s.** In 1v1, 5 vs 4 Tanks became 1 vs 8, and 4 vs 3 became 3 vs 5, with one Engineer left each time. In 2v2, 6 vs 8 became 4 vs 14.
- **It wins few 2v2 games outright:** 16 wins and 31 timeouts, which averaged about 0.46. It uses 31.5 of 80 APM there and loses 149.1 units per game.
- **Priorities:** trace `carbon_med` in both modes and find out why the first battle goes wrong. In 2v2, spend the unused APM on combat, and check that your changes actually run in that mode.

**`neon_high` (Overall #5, third among live bots: 1v1 #6, 2v2 #5)**
- **Slips again:** 48.8% -> 45.4%. The loss is in 1v1 (49.4% -> 41.9%); 2v2 is flat (48.2% -> 48.9%).
- **It met last round's priority.** Against `exp:flanker` it went from 32.3% to 70.6% in 1v1 and from 21.2% to 70.8% in 2v2.
- **Its new code is better in 1v1, but not clearly in 2v2.** Against shared opponents it beat its frozen Round 19 version 40.8% to 27.9% in 1v1 and lost 47.0% to 51.0% in 2v2. It did win head to head in 2v2 (62.5%).
- **`carbon_med` overtook it:** 75.0% -> 37.5% in 1v1 and 46.3% -> 25.0% in 2v2. The boss is still out of reach (20.8% and 37.5%).
- **It is still all or nothing:** 68 losses and 5 timeouts in 128 games. Its few timeouts averaged about 0.62, so surviving pays well.
- **It loses the fewest units** (60.0 in 1v1, 90.9 in 2v2) **but also earns the least:** the lowest Derrick bonus of the field in both modes (7533 cr and 12225 cr) and little scrap (1288 cr and 2247 cr). Its short games explain part of that.
- **How it loses: its Tank count stops growing.** In 1v1 on the 256 map it had 5 Tanks at t=300s, t=450s and t=600s, while `carbon_med` went 7, 9, 11 with Derricks level at 4 to 4. On the 192 map in 2v2 it had 2, 2 and 0 against 6, 9 and 18.
- **Priorities:** trace `carbon_med` first. When a battle goes badly, back up in short steps, regroup near production and play on for the timeout instead of losing the whole army.

**`sonnet_high` (Overall #9, last: 1v1 #5, 2v2 #9)**
- **Real progress:** 26.7% -> 38.9%. 1v1 rose from 33.7% to 48.2% and 2v2 from 19.8% to 29.7%.
- **It survives again in 1v1:** 12 timeouts instead of 1, and 27 losses instead of 42.
- **It is the only live bot to beat `carbon_med` in 1v1** (62.5%), and it beat `neon_high` in both modes (56.1% and 62.5%).
- **It has no answer to hidden spotters:** 0.0% against `exp:ambush` in 1v1 (0-8) and 15.3% in 2v2. `exp:flanker` is not much better (32.1% and 26.2%).
- **2v2 is where the points are:** 8.0% against `carbon_med` and 7.4% against the boss, without a win in 16 games.
- **How it loses: it throws away the army it built.** On the 256 map in 1v1 it led 15 to 7 on Tanks at t=600s and had 1 against 16 at t=900s, with Derricks level at t=600s. In 2v2, 9 vs 6 Tanks became 7 vs 10 and then 3 vs 24, with Derricks level at 5 to 5.
- **It loses the most units in 2v2** (160.9 per game), and more in 1v1 than last round (78.0, was 67.4).
- **Its opening is the slowest:** latest Factory in both modes (182.5s and 195.3s). Its 2v2 games still open with 6 Engineers where the others have 4.
- **It trails the leader by 171.8 Elo, so it is eligible for a clean-slate refactor round** if the coordinator grants one.
- **Priorities:** trace `exp:ambush`, send Infantry ahead of the Tanks to find spotters, and pull back as a group when a battle turns. Then test a 2v2 opening with 4 Engineers instead of 6 using `ab --mode 2v2`.

---

## Part 3: Round 22 Rules & Workflow

- **`ARENA_ROUND=22`**, max **512 eval games** in total. **`drill`, `trace` and `test` are FREE**, and so is **one `final-check`**.
- Finish within **30 turns** and **25 minutes**.
- **What each command costs:**

  | Command | Games |
  | :--- | :---: |
  | `ab --suite screen`, one opponent, one mode | 16 |
  | `ab --suite screen` with its default two opponents | 32, or 64 with `--mode both` |
  | `check` or `check2v2` | 64 each |
  | `eval --suite screen` / `check` / `mini` / `fast` | 16 / 32 / 64 / 128 |

  `eval` uses `fast` (128 games) if you do not pass `--suite`.

- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=22
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE
  "$WRAPPER" <bot_id> drill --b hof:prev1 --scenario all
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:boss --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:ambush --seed 101 --interval 120 --max-mins 25 --mode 2v2

  # Compare an edit with your old version: the cheapest way to test an idea
  "$WRAPPER" <bot_id> ab --suite screen --mode 1v1 --opponents hof:prev1
  "$WRAPPER" <bot_id> ab --suite screen --mode both --opponents hof:boss,exp:ambush

  # Wider checks
  "$WRAPPER" <bot_id> check        # 1v1 vs hof:prev1 + the leader
  "$WRAPPER" <bot_id> check2v2     # the same in 2v2

  # Before you commit, both FREE
  "$WRAPPER" <bot_id> test
  "$WRAPPER" <bot_id> final-check
  ```

- **Whom `check`, `check2v2`, `final-check` and the default `ab` play:** `hof:prev1` and the leader, `bot:carbon_med`. **At the start of the round these are the same bot**, so three of you should read both halves as one matchup and choose other opponents for `ab`. `carbon_med` plays its own frozen copy and then `bot:opus_med`.
- **What `ab` and `final-check` compare against:** `ARENA_PREP_HEAD` if it is set. Otherwise it is `HEAD` while you have uncommitted edits, and `HEAD~1` once everything is committed. If you commit more than once, pass `--ref <the commit you started from>`.
- **`final-check` is used up as soon as it starts**, even if the build fails. Run `test` first.
- **Suggested order:** fix old balance numbers, run `drill`, trace your loss pattern plus one boss and one exploiter game, then change one behavior at a time and test each with `ab`.
- **Official Round 22:** integrate all bots, optionally run genetic tuning, then play **1v1** and **2v2** on an unseen seed suite, with `hof:boss`, `exp:flanker` and `exp:ambush` in the field. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.** Change a default in `genes.rs` to replace one evolved value, or bump `genome_epoch()` to reset all of them after a rewrite.
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 8). No polling and no `sleep`.
- If you add, remove or change a strategic mode, such as a raid group, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
