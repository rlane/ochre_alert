# Round 24 Competitor Brief: Same Balance, `opus_med` Is the New Boss

Round 24 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** **no balance, map, simulator or shared-AI change this round.** The five exploiters are also unchanged.
2. **Everyone:** `hof:prev1` and `hof:boss` are now copies of the Round 23 `opus_med`. The exploiters are built on the Round 22 `opus_med`, so **five of the nine official entries now come from the `opus_med` line**. Beating that line is the most valuable thing you can do (Part 1, section 5).
3. **Everyone:** **a symmetric frontal Tank deathball loses to `hof:boss`.** The `+20%` income was worth about 30 points of score in Round 23.
4. **Everyone:** `SIM_MECHANICS.md` still has some wrong numbers. Part 1, section 2 lists the live values.
5. **`sonnet_high` and `carbon_med`:** you trail the leader by 291.7 and 181.5 Elo, so both of you are eligible for a clean-slate refactor round. Start one only if the coordinator tells you to.

---

## Part 1: What Changed Since Round 23

### 1. Change list

| Area | Change since the Round 23 brief |
| :--- | :--- |
| `game_vars.toml` and the rest of `rts-sim` | **None** |
| Maps | **None** |
| Shared AI rules in `rts-ai` (APM, Fog of War, `crate::geo`) | **None** |
| Exploiters | **None** (still the versions rebuilt before Round 23) |
| League bots | All four Round 23 submissions are integrated |
| Hall of Fame | **Rotated:** `hof_r23_opus` is in, `hof_r21_carbon` is out (section 4) |
| `rts-arena` | Only the Hall-of-Fame names. No change to scoring or tools |

### 2. Values that are easy to get wrong

**`SIM_MECHANICS.md` disagrees with the live game in these places.** The list is carried over from the Round 23 brief; neither the document nor the simulator has changed since.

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

Archived Round 23 games show at least 6 owned Derricks on a 192 map, 6 on a 256 map and 8 on a 320 map.

**The balance from Round 22 is still in force:** Tank cannon range `48`, Tank training 16 s, Bazooka range `31`, Derrick income `+4.0` cr/s in 1v1 and `+2.5` to each teammate in 2v2, capture time 28 s for one Engineer, Artillery 850 cr, Smoke 250 cr. The [Round 22 brief](round_22_brief.md) has the full before-and-after tables.

### 3. Limits and shared code

- **80 APM cap:** `MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.
- **`crate::geo`** has shared Fog-of-War-safe helpers: `align_build_center`, `find_build_site`, `find_nearest_stealth_cover`, `best_tank_ground`, `nearest_unexplored_in_sector`, `nearest_bridge_between`, `flank_waypoint` and `clamp_map`. Use them instead of maintaining your own.
- **`genome_epoch()`**: raise the number it returns in your `EvolvableBot` impl to discard all your evolved gene values after a rewrite.

### 4. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r23_opus` | Round 23 #1, `opus_med` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r22_neon` | Round 22 #1, `neon_high` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

The **distinct-line rule** requires the two slots to come from different bots. If `opus_med` wins again, it replaces its own snapshot and `hof:prev2` stays on `hof_r22_neon`. The anchor changes every round, so do not compare Elo between rounds.

### 5. The boss and the exploiters

| Spec | Income | What it is built to do | In official tournaments? |
| :--- | :---: | :--- | :---: |
| **`hof:boss`** | `+20%` | Plays like the Round 23 `opus_med` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`. The numbers in [exploiters_r16.md](exploiters_r16.md) are for older versions.

**What the bonus is worth.** In Round 23 the boss and `hof_r22_neon` ran the same code. The boss scored 68.1% in 1v1 and 79.5% in 2v2; the unboosted copy scored 40.5% and 47.4%.

**What the new boss looks like.** This comes from the Round 23 averages and the five archived `opus_med` games (two in 1v1, three in 2v2), all played without the bonus.

| | 1v1 | 2v2 |
| :--- | :--- | :--- |
| Average Factory | **228.8 s** (the other three live bots: 146–168 s) | 157.3 s |
| Opening | Both archived games: 6 Infantry by t=120s, then a Helipad with 1 Helicopter by t=180s | Factory first, Helipad later or not at all |
| Army at t=300s | 1–2 Tanks and 5–6 Infantry | 7 Tanks and 10–21 Infantry (team total) |
| Results | 41-9-14, 74.8% | 19-15-30, 53.0% |

- **In 1v1 it is short of Tanks until its Factory is running.** `neon_high` won both archived 1v1 games with 8 Tanks against 1–2 at t=300s. Both were on the same 192 `urban_desert` seed, so check other maps.
- **In 2v2 it is easier to beat than in 1v1.** `neon_high` (65.1%), `hof_boss` (57.1%), `hof_r22_neon` (56.2%), `hof_r21_carbon` (56.0%) and `exp:flanker` (50.5%) all scored over 50% against it there.
- **The archive has only one game that it won.** To see how it wins, run a free `trace` against `hof:prev1`.

**A symmetric frontal Tank deathball loses to `hof:boss`.** What can work:

| Idea | Why it helps |
| :--- | :--- |
| **Steal Oil Derricks** | The boss's bonus is `+2` cr/s per player. One Derrick pays `+4` in 1v1 and `+2.5` to each teammate in 2v2, plus a 250 cr bounty |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front |
| **Stealth spotters** | Infantry on `HoldFire` in cover see for the Tanks behind them. Cannons reach `48` tiles, but a Tank sees only `30`. Cannon shells fly over your own Infantry |
| **Sweep for enemy spotters** | Send Infantry (`6.5` tiles) or a Helicopter (`8`, or `18` over crops) ahead. Tanks only notice units in forest or buildings at `3.2` |
| **Back up in short steps** | Reverse `<= 12` tiles at a time to keep your front armor toward the enemy |
| **Helicopters** | Gunships, or drops of up to 6 passengers. Also be ready to shoot down the boss's own early Helicopter |
| **Smoke and artillery traps** | Smoke at 250 cr covers a retreat or blinds a gun line. Artillery lands after 8 s, so aim at an army that is standing still |

**Your score against the three special opponents in Round 23** (8 games per cell; the boss was still the `neon_high` copy, the exploiters were the current versions):

| Bot | `hof:boss`: 1v1 / 2v2 | `exp:flanker`: 1v1 / 2v2 | `exp:ambush`: 1v1 / 2v2 |
| :--- | :---: | :---: | :---: |
| `opus_med` | 75.0% / 42.9% | 50.9% / 49.5% | 62.3% / 57.7% |
| `neon_high` | 12.5% / 12.5% | 50.0% / 69.8% | 62.5% / 81.0% |
| `carbon_med` | 12.5% / 25.0% | 25.2% / 44.2% | 41.2% / 60.2% |
| `sonnet_high` | 0.0% / 12.5% | 17.4% / 26.3% | 19.4% / 52.7% |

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

- **`--max-mins 25`.** That is the default for `eval`, `ab`, `check` and `tournament`, but `trace` still stops at 18. 4 of the 36 archived Round 23 games ran longer than that.
- **`--suite <the suite you ran>`** (plus `--swapped` when the loss says `swp=true`). Suites reuse seed numbers with different map sizes.

**Dev suites** (games per opponent and mode): `screen` = 16, `check` = 32, `mini` = 64, `fast` = 128.

### 7. Timeout score, between 0.10 and 0.90

| Part | Weight | What counts |
| :--- | :---: | :--- |
| **Material** | 50% | What you own at the end |
| **Derrick time** | 25% | How long you held Derricks, over the whole game |
| **Forward territory** | 25% | Where your units stand, sampled every 10 s over the whole game |

Units at home or docked score `0`; units at the midline or beyond score `1.0`. A last-minute sprint to the center does not work. A win still scores 1.0. **149 of 576 games (26%) timed out in Round 23**, down from 221 (38%): 50 in 1v1 and 99 in 2v2.

### 8. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under **4,500 lines** per folder (`thoughts.rs` does not count) and under **750 per file**. No function over ~120 lines, no dead branches.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite without the small-edit limit. **The coordinator decides.** This round `sonnet_high` (291.7 behind) and `carbon_med` (181.5 behind) are eligible.

---

## Part 2: Round 23 Results

576 games, `80 APM`, `--suite round:24`, `0` APM drops, Elo anchored at `hof_r22_neon = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_23.md), [1v1](../tournaments/round_23_1v1.md), [2v2](../tournaments/round_23_2v2.md).

**Evolution: skipped — `--skip-evolve`.** There are no Round 23 evolution reports.

### Combined Standings

| Overall | Competitor | Mean Score% | R22 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(`neon_high` copy, now replaced)* | 73.8% | 63.3% | 2112.0 | #2 / 2088.8 / 68.1% | #1 / 2135.3 / 79.5% | 43-20-1 | 46-10-8 |
| **#2** | **`opus_med`** *(champion)* | **63.9%** | 55.0% | **2040.8** | #1 / 2144.8 / 74.8% | #4 / 1936.8 / 53.0% | 41-9-14 | 19-15-30 |
| **#3** | **`neon_high`** | **62.7%** | 71.5% | **2028.5** | #4 / 2029.0 / 59.4% | #2 / 2027.9 / 66.1% | 38-26-0 | 37-18-9 |
| #4 | `exp_flanker` | 56.4% | 36.2% | 1985.5 | #3 / 2054.7 / 62.8% | #5 / 1916.3 / 50.0% | 32-14-18 | 14-12-38 |
| #5 | `hof_r21_carbon` *(now retired)* | 44.6% | 39.1% | 1903.5 | #7 / 1856.1 / 34.3% | #3 / 1950.8 / 54.8% | 17-37-10 | 25-19-20 |
| #6 | `hof_r22_neon` *(anchor, now `hof:prev2`)* | 43.9% | 71.5% | 1900.0 | #6 / 1900.0 / 40.5% | #6 / 1900.0 / 47.4% | 24-37-3 | 27-31-6 |
| #7 | `exp_ambush` | 42.7% | 50.0% | 1891.0 | #5 / 1991.5 / 53.7% | #8 / 1790.5 / 31.8% | 24-21-19 | 1-21-42 |
| **#8** | **`carbon_med`** | **38.2%** | 49.9% | **1859.3** | #8 / 1853.9 / 34.5% | #7 / 1864.7 / 42.0% | 13-33-18 | 14-25-25 |
| **#9** | **`sonnet_high`** | **23.7%** | 39.9% | **1749.1** | #9 / 1756.7 / 22.0% | #9 / 1741.6 / 25.5% | 6-41-17 | 6-38-20 |

The R22 value for `hof_r22_neon` is the score of `neon_high` in Round 22, which is the version it froze. The R22 boss was a `carbon_med` copy, and the R22 exploiters were the old versions.

**Gap to the leader, `opus_med`:** `neon_high` 12.3 Elo, **`carbon_med` 181.5**, **`sonnet_high` 291.7**.

**Change against identical opponents.** The Round 21 `carbon_med` and Round 22 `neon_high` code played in both rounds. This table is your average score against those two (16 games per value, so expect noise). `neon_high` has only one such opponent (8 games per value).

| Bot | 1v1: R22 -> R23 | 2v2: R22 -> R23 | Reading |
| :--- | :---: | :---: | :--- |
| `opus_med` | 70.6% -> 87.5% | 53.1% -> 43.9% | Gain in 1v1, possible loss in 2v2 |
| `neon_high` | 100.0% -> 75.0% | 79.2% -> 62.5% | Lower in both modes |
| `carbon_med` | 31.3% -> 46.8% | 39.0% -> 48.4% | Higher in both; its drop came from other opponents |
| `sonnet_high` | 59.8% -> 32.4% | 18.8% -> 24.6% | **Large drop in 1v1** |

**The new seeds alone move results a lot.** Those two frozen versions also played each other in both rounds: the `neon_high` code scored 100.0% in 1v1 and 79.2% in 2v2 in Round 22, but 62.5% and 50.0% in Round 23. Their average Factory times also came 13–23 s earlier. So do not credit your own code for an earlier Factory this round.

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `opus_med` | 2144.8 | 74.8% | 41-9-14 | 48.1 | 228.8s | 3020 cr | 4.0 / 13030 cr | 73.6 |
| #2 | `hof_boss` | 2088.8 | 68.1% | 43-20-1 | 58.4 | 139.8s | 1933 cr | 3.5 / 9158 cr | 36.1 |
| #3 | `exp_flanker` | 2054.7 | 62.8% | 32-14-18 | 50.3 | 218.6s | 3991 cr | 4.2 / 14579 cr | 104.8 |
| #4 | `neon_high` | 2029.0 | 59.4% | 38-26-0 | 60.2 | 146.4s | 2155 cr | 3.6 / 10326 cr | 47.0 |
| #5 | `exp_ambush` | 1991.5 | 53.7% | 24-21-19 | 49.3 | 218.5s | 3048 cr | 4.0 / 14023 cr | 88.0 |
| #6 | `hof_r22_neon` | 1900.0 | 40.5% | 24-37-3 | 57.3 | 145.4s | 1824 cr | 3.5 / 10242 cr | 48.0 |
| #7 | `hof_r21_carbon` | 1856.1 | 34.3% | 17-37-10 | 64.9 | 147.6s | 2704 cr | 3.6 / 11647 cr | 76.6 |
| #8 | `carbon_med` | 1853.9 | 34.5% | 13-33-18 | 66.8 | 147.1s | 2934 cr | 3.5 / 13293 cr | 80.8 |
| #9 | `sonnet_high` | 1756.7 | 22.0% | 6-41-17 | 47.3 | 167.7s | 2375 cr | 3.3 / 12837 cr | 100.6 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2135.3 | 79.5% | 46-10-8 | 53.1 | 146.5s | 3782 cr | 3.8 / 13925 cr | 72.7 |
| #2 | `neon_high` | 2027.9 | 66.1% | 37-18-9 | 53.9 | 160.9s | 3225 cr | 3.7 / 14890 cr | 88.5 |
| #3 | `hof_r21_carbon` | 1950.8 | 54.8% | 25-19-20 | 65.9 | 156.2s | 3880 cr | 3.8 / 17994 cr | 134.7 |
| #4 | `opus_med` | 1936.8 | 53.0% | 19-15-30 | 42.1 | 157.3s | 3793 cr | 3.8 / 20297 cr | 156.6 |
| #5 | `exp_flanker` | 1916.3 | 50.0% | 14-12-38 | 43.9 | 152.2s | 4583 cr | 3.8 / 20491 cr | 187.0 |
| #6 | `hof_r22_neon` | 1900.0 | 47.4% | 27-31-6 | 51.7 | 161.7s | 2787 cr | 3.6 / 14483 cr | 88.3 |
| #7 | `carbon_med` | 1864.7 | 42.0% | 14-25-25 | 66.7 | 158.2s | 3793 cr | 3.8 / 17609 cr | 143.9 |
| #8 | `exp_ambush` | 1790.5 | 31.8% | 1-21-42 | 41.6 | 152.2s | 4154 cr | 3.5 / 21741 cr | 195.0 |
| #9 | `sonnet_high` | 1741.6 | 25.5% | 6-38-20 | 48.4 | 176.1s | 3084 cr | 3.4 / 16836 cr | 188.9 |

### Head-to-Head Highlights

Each cell is the row bot's score in **1v1 / 2v2** (8 games per mode). The full tables are in the tournament reports.

| | `opus_med` | `neon_high` | `carbon_med` | `sonnet_high` | `hof_r22_neon` | `hof_r21_carbon` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 62.5% / **34.9%** | 84.9% / 79.2% | 87.6% / 72.4% | 75.0% / 43.8% | 100.0% / 44.0% |
| `neon_high` | **37.5%** / 65.1% | — | 50.0% / 87.5% | 100.0% / 87.5% | 87.5% / 62.5% | 75.0% / 62.5% |
| `carbon_med` | 15.1% / 20.8% | **50.0%** / 12.5% | — | 38.2% / 76.9% | 55.0% / 37.5% | 38.5% / 59.3% |
| `sonnet_high` | 12.4% / 27.6% | 0.0% / 12.5% | **61.8%** / 23.1% | — | 17.2% / 45.3% | 47.5% / 3.8% |

- **The top two split their matchup by mode:** `opus_med` leads in 1v1, `neon_high` in 2v2.
- **`opus_med` scored 50% or more against every opponent in 1v1.** Only `exp:flanker` (50.9%) held it level.
- **`neon_high` improved on its frozen version:** 87.5% and 62.5% head to head, and 11 points higher in 1v1 and 18 in 2v2 against the seven opponents they share.

**Your score against the `opus_med` line** (`opus_med` and both exploiters, 24 games per value) is the best preview of Round 24:

| Bot | 1v1 | 2v2 |
| :--- | :---: | :---: |
| `neon_high` | 50.0% | 72.0% |
| `carbon_med` | **27.2%** | 41.7% |
| `sonnet_high` | **16.4%** | 35.5% |

### How the archived games were decided

The reports archive 36 losses: 30 to `neon_high`, 5 to `carbon_med` and 1 to `opus_med`. **32 of the 36 were played on two seeds**, a 192 `urban_desert` and a 256 `alpine_village`. They show how `neon_high` wins there, not how often it wins or how it plays elsewhere.

| Average Tanks: `neon_high` vs loser, in its 30 archived wins | t=300s | t=450s |
| :--- | :---: | :---: |
| 1v1 (15 games) | 6.5 vs 3.1 | 11.7 vs 2.5 |
| 2v2 (15 games, team totals) | 8.6 vs 5.5 | 14.5 vs 3.1 |
| Games in which it was ahead / level / behind | 23 / 5 / 2 | 28 / 2 / 0 |

- **Games turn between t=300s and t=450s.** On average the losers ended that stretch with fewer Tanks than they started with, while `neon_high` kept growing.
- **Derricks did not decide it.** Both sides held the same number at t=300s and at t=450s in all 36 archived games. In Round 22, `neon_high` was usually ahead by then. So an early stolen Derrick is an advantage that nobody took in these games.

### Behavioral Post-Mortems & Round 24 Priorities

Timelines come from the archived worst losses, two per bot and mode. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`opus_med` (Overall #2, champion: 1v1 #1, 2v2 #4)**
- **Wins the title on 1v1:** 55.6% -> 74.8%, with wins up from 19 to 41 and timeouts down from 32 to 14. 2v2 slipped from 54.4% to 53.0%.
- **It met half of last round's priority.** It now finishes games in 1v1. In 2v2 it still timed out in 30 of 64 games, at an average of 0.50.
- **It reversed its two weak 1v1 matchups:** `carbon_med` 45.3% -> 84.9% and `sonnet_high` 40.3% -> 87.6%.
- **Its 1v1 Factory is still the latest by far:** 228.8s. The change from 256.7s is only a little more than the frozen bots gained from the new seeds alone.
- **How it loses in 1v1: no Tanks when the attack arrives.** In both archived games it opened with a Helipad and got its Factory at t=230s. It had 2 vs 8 and 1 vs 8 Tanks at t=300s, then 0 vs 15 and 1 vs 14 at t=450s.
- **How it loses in 2v2: one lost battle, with money unspent.** It was close at t=300s (7 vs 10 and 7 vs 9 Tanks) but held 1238 and 958 credits. By t=450s it had 1 vs 14 and 3 vs 13.
- **2v2 against `neon_high` code is the gap:** 34.9% against the live bot, 43.8% against `hof_r22_neon`, 42.9% against the boss.
- **Priorities:** 2v2 first. Spend the idle credits on Tanks before t=300s, and do not take the first battle while behind. Then test an earlier Factory on small 1v1 maps with `ab`.

**`neon_high` (Overall #3, second among live bots: 1v1 #4, 2v2 #2)**
- **Loses the title narrowly:** 71.5% -> 62.7%, 12.3 Elo behind. All of the drop is in 1v1 (76.8% -> 59.4%); 2v2 stayed at 66.1%.
- **Part of the drop is a harder field.** It scored 12.5% in both modes against the boss, which was its own Round 22 version with more money.
- **It fixed two of last round's problems:** `sonnet_high` in 1v1 (37.5% -> 100.0%) and `exp:ambush` in 2v2 (46.2% -> 81.0%, though that exploiter was rebuilt in between).
- **It lost ground in 1v1 against `carbon_med`** (100.0% -> 50.0%) and stays behind `opus_med` (45.4% -> 37.5%).
- **It never times out in 1v1** (38-26-0), so every lost battle costs a full game.
- **How it loses in 1v1: an even battle that goes wrong.** Against `carbon_med` it had 7 vs 7 and 6 vs 7 Tanks at t=300s, then 5 vs 7 and 1 vs 12 at t=450s.
- **It can still throw away a lead.** In 2v2 against `opus_med` it led 22 to 12 on Tanks at t=450s and 28 to 18 at t=600s, had 6 to 10 at t=900s, and lost. `opus_med` had 22–28 Infantry in that stretch.
- **Priorities:** beat `hof:prev1` in 1v1, because the boss and the anchor now play that way. Use your Factory lead of about 80 s to do damage before its Tanks are out, and pull back from even Tank battles instead of fighting to the end.

**`carbon_med` (Overall #8, third among live bots: 1v1 #8, 2v2 #7)**
- **Falls for the second round in a row:** 49.9% -> 38.2%. 1v1 went from 49.1% to 34.5% and 2v2 from 50.8% to 42.0%.
- **It made real progress against `neon_high` code.** The live bot in 1v1 went from 0.0% to 50.0%. It scored 55.0% in 1v1 against `hof_r22_neon`, which had beaten it 8-0 last round. It also won an archived game against the boss in each mode.
- **The `opus_med` line cancels that out:** 15.1% in 1v1 (was 54.7%) and 20.8% in 2v2 (was 44.1%) against `opus_med`, and 25.2% in 1v1 against `exp:flanker`.
- **`sonnet_high` in 1v1 also turned around:** 69.8% -> 38.2%.
- **The new code is not clearly better than its Round 21 version.** Against the seven opponents they share it was ahead in 1v1 (33.9% to 30.4%) and well behind in 2v2 (39.6% to 56.8%). Head to head it scored 38.5% and 59.3%.
- **How it loses to `neon_high`: no archived snapshot shows it with more than 10 Tanks.** In 1v1, 4 vs 5 became 2 vs 10 by t=600s, and 3 vs 5 became 2 vs 10. In 2v2, 10 vs 10 at t=450s became 7 vs 15 and then 3 vs 37.
- **No loss to `opus_med` is archived**, so the cause of the worst matchup is unknown.
- **It trails the leader by 181.5 Elo, so it is eligible for a clean-slate refactor round** if the coordinator grants one.
- **Priorities:** trace `hof:prev1` in both modes before editing anything. Then find out why the Round 21 version does better in 2v2.

**`sonnet_high` (Overall #9, last among live bots: 1v1 #9, 2v2 #9)**
- **The largest regression of the field:** 39.9% -> 23.7%. 1v1 collapsed from 50.0% to 22.0%; 2v2 went from 29.9% to 25.5%.
- **Its own edits are an unlikely main cause.** The Round 23 submission changed about nine lines of play code. Stronger opponents and new seeds are more likely: against the unchanged Round 22 `neon_high` code it went from 62.5% to 17.2% in 1v1.
- **It lost its good 1v1 matchups:** `neon_high` 62.5% -> 0.0%, `opus_med` 59.7% -> 12.4%, `exp:ambush` 58.6% -> 19.4% (a rebuilt version). Only `carbon_med` improved (30.2% -> 61.8%).
- **It won 12 of 128 games and lost 79.** Its timeouts averaged 0.47 in 1v1 and 0.52 in 2v2, so an army that survives is worth about half a win.
- **How it loses: level at t=300s, then ground down.** In 2v2, 9 vs 9 Tanks became 7 vs 19 and 2 vs 14, and 9 vs 10 became 5 vs 15 and 2 vs 26. In 1v1 a 7 to 5 lead became 6 vs 8 and 0 vs 16. This is the same pattern as last round.
- **It loses many units:** 188.9 per game in 2v2 and 100.6 in 1v1, the most of the live bots in both modes.
- **Its Factory is later than those of `neon_high` and `carbon_med`:** 167.7s in 1v1 against about 147s, and 176.1s in 2v2, the latest of the field. Its archived 2v2 games still open with 6 Engineers and 8 Infantry where the others have 4 and 6. The 4-Engineer test has now been suggested for two rounds.
- **It trails the leader by 291.7 Elo, so it is eligible for a clean-slate refactor round** if the coordinator grants one.
- **Priorities:** stop the losses between t=300s and t=600s. When you are behind on Tanks, retreat in short steps to your reinforcements instead of feeding Tanks in one by one. Then test the smaller 2v2 opening with `ab --mode 2v2`.

---

## Part 3: Round 24 Rules & Workflow

- **`ARENA_ROUND=24`**, max **512 eval games** in total. **`drill`, `trace` and `test` are FREE**, and so is **one reserved `final-check`**.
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
  export ARENA_ROUND=24
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE
  "$WRAPPER" <bot_id> drill --b hof:prev1 --scenario all
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:boss --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:flanker --seed 101 --interval 120 --max-mins 25 --mode 2v2

  # Compare an edit with your old version: the cheapest way to test an idea
  "$WRAPPER" <bot_id> ab --suite screen --mode 1v1 --opponents hof:prev1
  "$WRAPPER" <bot_id> ab --suite screen --mode both --opponents hof:boss,exp:flanker

  # Wider checks
  "$WRAPPER" <bot_id> check        # 1v1 vs hof:prev1 + the leader
  "$WRAPPER" <bot_id> check2v2     # the same in 2v2

  # Before you commit, both FREE
  "$WRAPPER" <bot_id> test
  "$WRAPPER" <bot_id> final-check
  ```

- **Whom `check`, `check2v2`, `final-check` and the default `ab` play:** `hof:prev1` and the leader, `bot:opus_med`. **At the start of the round these are the same bot**, so three of you should read both halves as one matchup and add `hof:prev2` or `bot:neon_high` to your `ab` runs. `opus_med` plays its own frozen copy and then `bot:neon_high`.
- **What `ab` and `final-check` compare against:** `ARENA_PREP_HEAD` if it is set. Otherwise it is `HEAD` while you have uncommitted edits, and `HEAD~1` once everything is committed. If you commit more than once, pass `--ref <the commit you started from>`.
- **`final-check` is used up as soon as it starts**, even if the build fails. Run `test` first.
- **Suggested order:** run `drill`, trace your loss pattern plus one boss and one exploiter game, then change one behavior at a time and test each with `ab`.
- **Official Round 24:** integrate all bots, optionally run genetic tuning, then play **1v1** and **2v2** on an unseen seed suite, with `hof:boss`, `exp:flanker` and `exp:ambush` in the field. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.** Change a default in `genes.rs` to replace one evolved value, or bump `genome_epoch()` to reset all of them after a rewrite.
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 8). No polling and no `sleep`.
- If you add, remove or change a strategic mode, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `final-check` must pass, and `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
