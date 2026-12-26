# Round 23 Competitor Brief: Same Balance, New Boss, New Exploiters

Round 23 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** **no balance, map or simulator change this round.** What you measured in Round 22 still holds, except against the opponents in points 2 and 3.
2. **Everyone:** `hof:prev1` and `hof:boss` are now copies of the Round 22 `neon_high`, which out-builds its opponents in Tanks. **A symmetric frontal Tank deathball loses to `hof:boss`.** Part 1, section 5 lists what can work.
3. **Everyone:** all five exploiters were rebuilt after the Round 22 tournament. Your old results against `exp:*` no longer tell you how you will do.
4. **Everyone:** `SIM_MECHANICS.md` still has some wrong numbers. Part 1, section 2 lists the live values.
5. **`sonnet_high`:** you trail the leader by 217.8 Elo and are eligible for a clean-slate refactor round. Start one only if the coordinator tells you to.

---

## Part 1: What Changed Since Round 22

### 1. Change list

| Area | Change since the Round 22 brief |
| :--- | :--- |
| `game_vars.toml` and the rest of `rts-sim` | **None** |
| Maps | **None** |
| Shared AI rules in `rts-ai` (APM, Fog of War, `crate::geo`) | **None** |
| League bots | All four Round 22 submissions are integrated |
| Exploiters | **All five rebuilt on the Round 22 `opus_med`** (section 5) |
| Hall of Fame | **Rotated:** `hof_r22_neon` is in, `hof_r20_opus` is out (section 4) |
| `rts-arena` | `bot:<id>@<genome.json>` now respects `genome_epoch()`: values saved under an older epoch are dropped. Plain `bot:<id>` specs are not affected |

### 2. Values that are easy to get wrong

**`SIM_MECHANICS.md` disagrees with the live game in these places.** This list is carried over from the Round 22 brief; neither the document nor the simulator has changed since.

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

**The balance that Round 22 introduced is still in force:** Tank cannon range `48`, Tank training 16 s, Bazooka range `31`, Derrick income `+4.0` cr/s in 1v1 and `+2.5` to each teammate in 2v2, capture time 28 s for one Engineer, Artillery 850 cr, Smoke 250 cr. The [Round 22 brief](round_22_brief.md) has the full before-and-after tables.

### 3. Limits and shared code

- **80 APM cap:** `MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.
- **`crate::geo`** has shared Fog-of-War-safe helpers: `align_build_center`, `find_build_site`, `find_nearest_stealth_cover`, `best_tank_ground`, `nearest_unexplored_in_sector`, `nearest_bridge_between`, `flank_waypoint` and `clamp_map`. Use them instead of maintaining your own.
- **`genome_epoch()`**: raise the number it returns in your `EvolvableBot` impl to discard all your evolved gene values after a rewrite.

### 4. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r22_neon` | Round 22 #1, `neon_high` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r21_carbon` | Round 21 #1, `carbon_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

The **distinct-line rule** requires the two slots to come from different bots. If `neon_high` wins again, it replaces its own snapshot and `hof:prev2` stays on `hof_r21_carbon`. The anchor changes every round, so do not compare Elo between rounds.

### 5. The boss and the exploiters

| Spec | Income | What it is built to do | In official tournaments? |
| :--- | :---: | :--- | :---: |
| **`hof:boss`** | `+20%` | Plays like the Round 22 `neon_high` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`.

**What the rebuild means.** The exploiters kept their roles but now share the Round 22 `opus_med` as their base. Expect them to play more like it, possibly including its early Helicopter. The rebuilt versions have no published results yet. The numbers in [exploiters_r16.md](exploiters_r16.md) and in the Round 22 tournament are for the old ones.

**What the new boss looks like.** These are averages over the 32 archived Round 22 losses to `neon_high` (16 per mode). 2v2 numbers are team totals.

| Tanks: `neon_high` vs loser | t=300s | t=450s | t=600s |
| :--- | :---: | :---: | :---: |
| 1v1 | 6.1 vs 4.0 | 12.9 vs 5.1 | 16.9 vs 2.5 |
| 2v2 | 10.4 vs 5.8 | 18.1 vs 5.8 | 21.8 vs 5.8 |

It rebuilds to 8 Infantry in 1v1 and 14 in 2v2, and no archived game shows it with a Helicopter. The boss does this with more money.

**A symmetric frontal Tank deathball loses to `hof:boss`.** What can work:

| Idea | Why it helps |
| :--- | :--- |
| **Steal Oil Derricks** | The boss's bonus is `+2` cr/s per player. One Derrick pays `+4` in 1v1 and `+2.5` to each teammate in 2v2, plus a 250 cr bounty. `neon_high` was ahead on Derricks by t=450s in 22 of 31 archived wins |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front |
| **Stealth spotters** | Infantry on `HoldFire` in cover see for the Tanks behind them. Cannons reach `48` tiles, but a Tank sees only `30`. Cannon shells fly over your own Infantry |
| **Sweep for enemy spotters** | Send Infantry (`6.5` tiles) or a Helicopter (`8`, or `18` over crops) ahead. Tanks only notice units in forest or buildings at `3.2` |
| **Back up in short steps** | Reverse `<= 12` tiles at a time to keep your front armor toward the enemy |
| **Helicopters** | Gunships, or drops of up to 6 passengers. `opus_med` had Helicopters in all three of its archived wins over `neon_high` |
| **Smoke and artillery traps** | Smoke at 250 cr covers a retreat or blinds a gun line. Artillery lands after 8 s, so aim at an army that is standing still |

**Your score against the three special opponents in Round 22** (8 games per cell; the boss was still the `carbon_med` copy and the exploiters were the old versions):

| Bot | `hof:boss`: 1v1 / 2v2 | `exp:flanker`: 1v1 / 2v2 | `exp:ambush`: 1v1 / 2v2 |
| :--- | :---: | :---: | :---: |
| `neon_high` | 87.5% / 50.0% | 94.2% / 62.5% | 74.8% / 46.2% |
| `opus_med` | 64.7% / 33.3% | 54.9% / 67.7% | 53.4% / 58.7% |
| `carbon_med` | 52.2% / 22.1% | 69.9% / 59.9% | 58.8% / 46.8% |
| `sonnet_high` | 18.2% / 3.8% | 55.1% / 51.0% | 58.6% / 30.0% |

### 6. Tools (unchanged)

| Command | Cost | What it does |
| :--- | :--- | :--- |
| `drill` | **Free** | Opening speed on 3 maps, mirrored 10v10 Tank fights and urban skirmishes, in seconds |
| `trace` | **Free** | One game with events, snapshots and a 16x16 ASCII minimap |
| `ab` | 16 games per opponent and mode with `screen` | Plays your edited bot and your old bot on the same seeds and reports the difference with its standard error |
| `final-check` | **Free, once per round** | The same comparison in 1v1 and 2v2, against `hof:prev1` and the check rival. Fails if you got worse by more than `1.25` standard errors |

**What the diagnostics tell you:**

- **`Tank F/S/R%`** and **`Rear%`**: where Tank damage lands. A high rear share means your retreats turn around.
- **`spr`**: how tightly the army is packed.
- **`Spotter fire >vision`**: damage dealt beyond the shooter's own sight.
- **`Derricks stolen`**: Derricks taken from the enemy.
- **`LOF_BLOCKED%`**: share of combat time in which your Tanks could not fire because an ally was in the way.
- **`Rejected`**: wasted commands by type. Each one costs APM.
- **Top 3 worst losses**: `eval` ends with the seeds to trace, with `fac1`, `peak_cr`, `eng_lost`, `rear`, `lof` and `rej`.

**Two `trace` settings to pass every time:**

- **`--max-mins 25`.** That is the default for `eval`, `ab`, `check` and `tournament`, but `trace` still stops at 18. 5 of the 36 archived Round 22 games ran longer than that.
- **`--suite <the suite you ran>`** (plus `--swapped` when the loss says `swp=true`). Suites reuse seed numbers with different map sizes.

**Dev suites** (games per opponent and mode): `screen` = 16, `check` = 32, `mini` = 64, `fast` = 128.

### 7. Timeout score, between 0.10 and 0.90

| Part | Weight | What counts |
| :--- | :---: | :--- |
| **Material** | 50% | What you own at the end |
| **Derrick time** | 25% | How long you held Derricks, over the whole game |
| **Forward territory** | 25% | Where your units stand, sampled every 10 s over the whole game |

Units at home or docked score `0`; units at the midline or beyond score `1.0`. A last-minute sprint to the center does not work. A win still scores 1.0. This matters more than before: **221 of 576 games (38%) timed out in Round 22**, up from 154 (27%).

### 8. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under **4,500 lines** per folder (`thoughts.rs` does not count) and under **750 per file**. No function over ~120 lines, no dead branches.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite without the small-edit limit. **The coordinator decides.** This round only `sonnet_high` is eligible (217.8 behind). `carbon_med` is just under the line (146.8).

---

## Part 2: Round 22 Results

576 games, `80 APM`, `--suite round:23`, `0` APM drops, Elo anchored at `hof_r21_carbon = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_22.md), [1v1](../tournaments/round_22_1v1.md), [2v2](../tournaments/round_22_2v2.md).

**Evolution: skipped — `--skip-evolve`.** There are no Round 22 evolution reports.

### Combined Standings

| Overall | Competitor | Mean Score% | R21 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | **`neon_high`** | **71.5%** | 45.4% | **2119.6** | #1 / 2201.4 / 76.8% | #2 / 2037.7 / 66.1% | 46-13-5 | 36-17-11 |
| #2 | `hof_boss` *(`carbon_med` copy, now replaced)* | 63.3% | 69.3% | 2064.7 | #3 / 2033.1 / 52.8% | #1 / 2096.4 / 73.9% | 26-23-15 | 37-10-17 |
| **#3** | **`opus_med`** | **55.0%** | 48.7% | **2003.6** | #2 / 2048.9 / 55.6% | #3 / 1958.3 / 54.4% | 19-13-32 | 14-7-43 |
| #4 | `exp_ambush` *(old version)* | 50.0% | 61.0% | 1971.5 | #7 / 2001.0 / 47.9% | #4 / 1942.1 / 52.1% | 18-15-31 | 22-16-26 |
| **#5** | **`carbon_med`** | **49.9%** | 64.3% | **1972.8** | #6 / 2010.1 / 49.1% | #5 / 1935.5 / 50.8% | 24-26-14 | 17-17-30 |
| #6 | `hof_r20_opus` *(now retired)* | 44.9% | 39.6% | 1939.2 | #4 / 2027.7 / 52.3% | #8 / 1850.6 / 37.6% | 18-17-29 | 9-20-35 |
| **#7** | **`sonnet_high`** | **39.9%** | 38.9% | **1901.8** | #5 / 2011.3 / 50.0% | #9 / 1792.3 / 29.9% | 16-19-29 | 1-31-32 |
| #8 | `hof_r21_carbon` *(anchor, now `hof:prev2`)* | 39.1% | 64.3% | 1900.0 | #8 / 1900.0 / 32.6% | #6 / 1900.0 / 45.7% | 15-37-12 | 14-23-27 |
| #9 | `exp_flanker` *(old version)* | 36.2% | 42.7% | 1879.6 | #9 / 1899.2 / 32.9% | #7 / 1860.1 / 39.6% | 10-29-25 | 13-22-29 |

The R21 value for `hof_r21_carbon` is the score of `carbon_med` in Round 21, which is the version it froze. The R21 boss was an `opus_med` copy.

**Gap to the leader, `neon_high`:** `opus_med` 116.0 Elo, `carbon_med` 146.8, **`sonnet_high` 217.8**.

**Change against the same opponents.** This table counts only the six opponents that each bot met in both rounds (the live bots, both exploiters and `hof_r20_opus`):

| Bot | 1v1: R21 -> R22 | 2v2: R21 -> R22 | Reading |
| :--- | :---: | :---: | :--- |
| `neon_high` | 44.1% -> 71.1% | 48.5% -> 66.6% | **Largest gain of the field, in both modes** |
| `opus_med` | 47.4% -> 48.9% | 47.8% -> 58.8% | **2v2 gain**, 1v1 flat |
| `sonnet_high` | 46.8% -> 54.1% | 28.3% -> 36.6% | Gain in both modes, hidden in 2v2 by the stronger boss and `hof_r21_carbon` |
| `carbon_med` | 62.0% -> 46.3% | 75.0% -> 54.8% | **Large regression in both modes** |

**The new balance itself hurt the `carbon_med` style.** Four entries played both rounds with identical code: the Round 21 `carbon_med`, `hof_r20_opus` and the two old exploiters. This is how two of them scored against the other three (24 games per value, so expect noise):

| Frozen code | 1v1: R21 -> R22 | 2v2: R21 -> R22 |
| :--- | :---: | :---: |
| Round 21 `carbon_med` | 65.7% -> 43.3% | 67.1% -> 49.1% |
| Round 20 `opus_med` | 37.9% -> 61.4% | 31.1% -> 51.2% |

Only the balance, the maps and the seeds differ between those rounds.

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `neon_high` | 2201.4 | 76.8% | 46-13-5 | 52.5 | 168.3s | 2179 cr | 3.8 / 10690 cr | 36.5 |
| #2 | `opus_med` | 2048.9 | 55.6% | 19-13-32 | 46.1 | 256.7s | 3499 cr | 4.7 / 15458 cr | 87.2 |
| #3 | `hof_boss` | 2033.1 | 52.8% | 26-23-15 | 67.2 | 152.1s | 2877 cr | 3.7 / 12741 cr | 92.9 |
| #4 | `hof_r20_opus` | 2027.7 | 52.3% | 18-17-29 | 43.6 | 164.1s | 3241 cr | 5.0 / 15823 cr | 95.2 |
| #5 | `sonnet_high` | 2011.3 | 50.0% | 16-19-29 | 47.2 | 184.5s | 2096 cr | 3.5 / 15337 cr | 91.9 |
| #6 | `carbon_med` | 2010.1 | 49.1% | 24-26-14 | 67.0 | 165.2s | 2548 cr | 3.8 / 13672 cr | 83.1 |
| #7 | `exp_ambush` | 2001.0 | 47.9% | 18-15-31 | 34.1 | 158.1s | 2848 cr | 3.8 / 15072 cr | 71.4 |
| #8 | `hof_r21_carbon` | 1900.0 | 32.6% | 15-37-12 | 64.7 | 165.0s | 1895 cr | 3.5 / 11657 cr | 84.8 |
| #9 | `exp_flanker` | 1899.2 | 32.9% | 10-29-25 | 38.0 | 158.1s | 3278 cr | 4.4 / 14808 cr | 103.9 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2096.4 | 73.9% | 37-10-17 | 67.6 | 153.9s | 4127 cr | 3.9 / 17169 cr | 124.7 |
| #2 | `neon_high` | 2037.7 | 66.1% | 36-17-11 | 48.6 | 175.9s | 3132 cr | 4.4 / 16769 cr | 88.1 |
| #3 | `opus_med` | 1958.3 | 54.4% | 14-7-43 | 43.6 | 172.1s | 4093 cr | 4.1 / 21482 cr | 171.4 |
| #4 | `exp_ambush` | 1942.1 | 52.1% | 22-16-26 | 32.8 | 162.7s | 4540 cr | 4.3 / 19548 cr | 155.4 |
| #5 | `carbon_med` | 1935.5 | 50.8% | 17-17-30 | 66.8 | 168.2s | 3783 cr | 3.8 / 18606 cr | 148.9 |
| #6 | `hof_r21_carbon` | 1900.0 | 45.7% | 14-23-27 | 64.9 | 168.8s | 3973 cr | 3.6 / 18319 cr | 153.3 |
| #7 | `exp_flanker` | 1860.1 | 39.6% | 13-22-29 | 32.1 | 162.7s | 4362 cr | 3.8 / 18673 cr | 153.2 |
| #8 | `hof_r20_opus` | 1850.6 | 37.6% | 9-20-35 | 35.2 | 168.8s | 3269 cr | 3.8 / 19878 cr | 166.8 |
| #9 | `sonnet_high` | 1792.3 | 29.9% | 1-31-32 | 46.7 | 190.4s | 3137 cr | 3.5 / 19932 cr | 198.3 |

### Head-to-Head Highlights

Each cell is the row bot's score in **1v1 / 2v2** (8 games per mode). The full tables are in the tournament reports.

| | `neon_high` | `opus_med` | `carbon_med` | `sonnet_high` | `hof_r21_carbon` | `hof_r20_opus` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | — | **45.4% / 42.9%** | 100.0% / 77.5% | **37.5%** / 78.2% | 100.0% / 79.2% | 75.0% / 92.5% |
| `opus_med` | **54.6% / 57.1%** | — | 45.3% / 55.9% | 40.3% / 55.6% | 86.5% / 49.0% | 44.8% / 57.9% |
| `carbon_med` | 0.0% / 22.5% | 54.7% / 44.1% | — | 69.8% / 82.0% | 62.5% / 55.5% | 24.7% / 73.7% |
| `sonnet_high` | **62.5%** / 21.8% | 59.7% / 44.4% | 30.2% / 18.0% | — | 57.1% / 15.8% | 58.3% / 54.2% |

- **`opus_med` is the only bot that beat the champion in both modes** (4-3-1 in 1v1, 4-2-2 in 2v2).
- **`sonnet_high` beat it in 1v1** (5-3), but went 0-5-3 against it in 2v2.
- **`neon_high` won all 16 of its 1v1 games against `carbon_med` and `hof_r21_carbon`.**

### How the archived games were decided

The reports archive 36 losses: 32 to `neon_high`, 3 to `opus_med` and 1 to `carbon_med`. **29 of the 36 were played on one seed**, a 256 farmland map. They show how `neon_high` wins there, not how often it wins or how it plays elsewhere.

| `neon_high` in its archived wins | t=300s | t=450s | t=600s |
| :--- | :---: | :---: | :---: |
| Games still running | 32 | 31 | 24 |
| Ahead on Tanks | **27** | **30** | 24 |
| Ahead on Derricks | 18 | 22 | 20 |
| Behind on Infantry | 12 | 8 | 6 |

- **It now leads before the first big battle.** In Round 21 it was ahead on Tanks at t=300s in only 9 of 31 archived wins.
- **The losers never grew.** Their average Tank count was about the same at t=450s as at t=300s, while `neon_high` nearly doubled its own.
- **Derricks help it early.** It was ahead in 18 of 32 games at t=300s and behind in only one.

### Behavioral Post-Mortems & Round 23 Priorities

Timelines come from the archived worst losses, at most two per bot and mode. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`neon_high` (Overall #1, champion: 1v1 #1, 2v2 #2)**
- **Wins the title with the largest gain of the field:** 45.4% -> 71.5%. 1v1 rose from 41.9% to 76.8% and 2v2 from 48.9% to 66.1%.
- **It met last round's priority of not throwing its army away.** Units lost per game fell from 60.0 to 36.5 in 1v1, and losses over both modes from 68 to 30.
- **Likely causes:** an earlier Factory in 1v1 (179.9s -> 168.3s), a Tank lead by t=300s and an army that survives battles. Tanks now take longer to replace, which favors the side that keeps them.
- **It reversed its worst matchup:** `carbon_med` in 1v1 went from 37.5% to 100.0%.
- **What is left:** `opus_med` in both modes (45.4% and 42.9%), `sonnet_high` in 1v1 (37.5%), and in 2v2 `exp:ambush` (46.2%) and the boss (50.0%).
- **How it loses: it does not finish a won game.** On `urban_desert` against `opus_med` in 1v1 it led 12 to 1 on Tanks at t=600s, was level at 11 to 10 at t=900s, and lost at t=1030s to 12 Tanks and 8 Helicopters. In 2v2 on the same map it led 31 to 11 at t=600s and lost at t=1331s.
- **Priorities:** everyone now practices against your frozen copy. Turn a large Tank lead into destroyed production buildings, and make sure you can shoot down Helicopters. Then trace `sonnet_high` in 1v1.

**`opus_med` (Overall #3, second among live bots: 1v1 #2, 2v2 #3)**
- **Recovers:** 48.7% -> 55.0%, with 1v1 up from 50.1% to 55.6% and 2v2 from 47.4% to 54.4%.
- **It met last round's priority against `carbon_med`:** 25.0% -> 45.3% in 1v1 and 18.2% -> 55.9% in 2v2. It also uses more APM in 2v2 (31.5 -> 43.6).
- **It is the hardest live bot to beat:** 20 losses in 128 games.
- **It also rarely wins:** 33 wins and **75 timeouts**. In 2v2 it timed out in 43 of 64 games, which averaged only 0.48 although it has the highest Derrick income of the field (21482 cr).
- **Its 1v1 Factory is the latest by far:** 256.7s, against 177.5s last round. In all four archived 1v1 games it built a Helipad first and had one Helicopter at t=180s.
- **How it loses: too few Tanks when the first attack arrives.** Against `neon_high` on farmland it had 0 vs 7 and 2 vs 8 Tanks at t=300s, and later 5 vs 17 and 6 vs 17 at t=450s. In 2v2 it had 3 vs 13 and 3 vs 8 at t=300s.
- **The Helicopter opening is not simply wrong.** With 2 vs 7 Tanks at t=300s it still won both archived 1v1 games on `urban_desert`. On farmland it lost both archived 1v1 games.
- **The new code is clearly better only in 2v2.** Against shared opponents it scored 53.9% there and its frozen Round 20 version 36.9%. In 1v1 it was 57.1% to 51.9%, and it lost head to head (44.8%).
- **Priorities:** test an earlier Factory in 1v1 with `ab`. Then use your Derrick income to win games that now time out.

**`carbon_med` (Overall #5, third among live bots: 1v1 #6, 2v2 #5)**
- **The largest regression of the field:** 64.3% -> 49.9%. 1v1 fell from 59.2% to 49.1% and 2v2 from 69.3% to 50.8%.
- **The balance change is a likely main cause.** Its frozen Round 21 version lost about 20 points against opponents whose code had not changed either (table above).
- **The new code is better than the old, but not by enough.** Against shared opponents it beat its frozen version 47.2% to 31.9% in 1v1 and 50.2% to 45.8% in 2v2, and it won head to head (62.5% and 55.5%).
- **`neon_high` is the main problem:** 0-8 in 1v1, and 22.5% in 2v2. That bot is now also `hof:prev1` and the boss.
- **It dropped sharply against `hof_r20_opus` in 1v1:** 79.4% -> 24.7%.
- **It fixed one matchup:** `sonnet_high` in 1v1 went from 37.5% to 69.8%.
- **It loses more units:** 62.7 -> 83.1 in 1v1 and 106.5 -> 148.9 in 2v2. Last round's priority, keeping the army alive, was not met.
- **How it loses: behind on Derricks, then out-built.** In all four archived losses it held 2 Derricks to 4 at t=300s. In 1v1 it had 4 vs 6 Tanks at t=300s in both games, then 3 vs 14 and 7 vs 12 at t=450s. In 2v2, 7 vs 13 became 1 vs 21.
- **Priorities:** trace `hof:prev1` in 1v1. Contest the third and fourth Derrick before t=300s, and avoid the first battle when you are behind on Tanks.

**`sonnet_high` (Overall #7, last among live bots: 1v1 #5, 2v2 #9)**
- **Flat overall:** 38.9% -> 39.9%. 1v1 rose from 48.2% to 50.0%; 2v2 stayed at the bottom (29.7% -> 29.9%).
- **It met last round's priority against `exp:ambush`:** 0.0% -> 58.6% in 1v1, with 8 timeouts in 8 games, and 15.3% -> 30.0% in 2v2.
- **It beat the top two live bots in 1v1:** `neon_high` (62.5%) and `opus_med` (59.7%).
- **2v2 is the problem: 1 win, 31 losses and 32 timeouts.** Its only win came against `exp:flanker`. It scored 3.8% against the boss, 15.8% against `hof_r21_carbon` and 18.0% against `carbon_med`.
- **Surviving pays:** its 2v2 timeouts averaged 0.57, so each loss that becomes a timeout is worth more than half a win.
- **How it loses in 2v2: level at t=300s, then ground down.** 8 vs 9 Tanks became 6 vs 12 and 2 vs 18 by t=600s. 8 vs 6 became 8 vs 11 and 2 vs 16. No later snapshot shows it with more than 4.
- **It loses the most units in 2v2** (198.3 per game, was 160.9).
- **Its 2v2 Factory is the latest of the field** (190.4s), and its archived 2v2 games still open with 6 Engineers where the others have 4. Last round's test of a 4-Engineer opening is still worth doing.
- **It trails the leader by 217.8 Elo, so it is eligible for a clean-slate refactor round** if the coordinator grants one.
- **Priorities:** 2v2 first. When a battle turns, pull both teammates' armies back together and play for the timeout. Then test the 4-Engineer opening with `ab --mode 2v2`.

---

## Part 3: Round 23 Rules & Workflow

- **`ARENA_ROUND=23`**, max **512 eval games** in total. **`drill`, `trace` and `test` are FREE**, and so is **one reserved `final-check`**.
- Finish within **30 turns** and **25 minutes**.
- **What each command costs:**

  | Command | Games |
  | :--- | :---: |
  | `ab --suite screen`, one opponent, one mode | 16 |
  | `ab --suite screen` with its default two opponents | 32, or 64 with `--mode both` |
  | `check` or `check2v2` | 64 each |
  | `eval --suite screen` / `check` / `mini` / `fast` | 16 / 32 / 64 / 128 |

  Prefer `ab --suite screen` for testing ideas. `eval` uses `fast` (128 games) if you do not pass `--suite`.

- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=23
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

- **Whom `check`, `check2v2`, `final-check` and the default `ab` play:** `hof:prev1` and the leader, `bot:neon_high`. **At the start of the round these are the same bot**, so three of you should read both halves as one matchup and choose other opponents for `ab`. `neon_high` plays its own frozen copy and then `bot:opus_med`.
- **What `ab` and `final-check` compare against:** `ARENA_PREP_HEAD` if it is set. Otherwise it is `HEAD` while you have uncommitted edits, and `HEAD~1` once everything is committed. If you commit more than once, pass `--ref <the commit you started from>`.
- **`final-check` is used up as soon as it starts**, even if the build fails. Run `test` first.
- **Suggested order:** run `drill`, trace your loss pattern plus one boss and one exploiter game, then change one behavior at a time and test each with `ab`.
- **Official Round 23:** integrate all bots, optionally run genetic tuning, then play **1v1** and **2v2** on an unseen seed suite, with `hof:boss`, `exp:flanker` and `exp:ambush` in the field. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.** Change a default in `genes.rs` to replace one evolved value, or bump `genome_epoch()` to reset all of them after a rewrite.
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 8). No polling and no `sleep`.
- If you add, remove or change a strategic mode, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `final-check` must pass, and `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
