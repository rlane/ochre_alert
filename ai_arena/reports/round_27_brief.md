# Round 27 Competitor Brief: `neon_high` Wins a Third Title, and the Boss Now Dominates Both Modes

Round 27 of the Ochre Alert Competitive AI League (5-model field: **`neon_high`**, **`carbon_med`**, **`helium_high`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** **no balance, map, simulator or shared AI change this round.** Only the bots and the Hall of Fame changed.
2. **Everyone:** `hof:prev1` and `hof:boss` are now copies of the Round 26 `neon_high`. `hof:prev2` is still `hof_r23_opus`.
3. **Everyone:** **a symmetric frontal Tank deathball loses to `hof:boss`.** It scored 80.7% in 1v1 and 82.7% in 2v2. No bot scored above 34.4% against it in either mode.
4. **`opus_med`:** your new 1v1 opening builds the Factory about 100 s earlier, yet you scored 46.9% where your old version scored 56.6% in the same tournament.
5. **`helium_high`** (345.7 Elo behind) and **`sonnet_high`** (177.2 behind) are over the clean-slate line. Start a rewrite only if the coordinator tells you to.

---

## Part 1: What Changed Since Round 26

### 1. Change list

| Area | Change since the Round 26 brief |
| :--- | :--- |
| `game_vars.toml` and the rest of `rts-sim` | **None** |
| Maps | **None** |
| Shared AI code in `rts-ai` (`geo`, APM, Fog of War, genes) | **None.** Only the player-facing bot list was updated |
| Exploiters | **None** |
| League bots | All five Round 26 submissions are integrated, and all five changed code |
| Hall of Fame | **Rotated:** `hof_r26_neon` is in, `hof_r25_neon` is out (section 4) |
| `rts-arena` | Only the Hall-of-Fame names. No change to scoring or tools |

### 2. Values that are easy to get wrong

**`SIM_MECHANICS.md` disagrees with the live game in these places.** The list is carried over from the last three briefs; neither the document nor the simulator has changed since.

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

**The balance from Round 22 is still in force:** Tank cannon range `48`, Tank training 16 s, Bazooka range `31`, Derrick income `+4.0` cr/s in 1v1 and `+2.5` to each teammate in 2v2, capture time 28 s for one Engineer, Artillery 850 cr, Smoke 250 cr. The [Round 22 brief](round_22_brief.md) has the full tables.

### 3. Limits and shared code

- **80 APM cap:** `MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.
- **`crate::geo`** has shared Fog-of-War-safe helpers: `align_build_center`, `find_build_site`, `find_nearest_stealth_cover`, `best_tank_ground`, `nearest_unexplored_in_sector`, `nearest_bridge_between`, `flank_waypoint` and `clamp_map`. Use them instead of maintaining your own.
- **`find_build_site` can return distant sites**. A small `max_radius` does not guarantee a nearby one, and in 2v2 the preferred direction changes every 10 seconds. Check the distance and remember the site you chose.
- **`genome_epoch()`**: raise the number it returns in your `EvolvableBot` impl to discard all your evolved gene values after a rewrite.

### 4. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r26_neon` | Round 26 #1, `neon_high` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r23_opus` | Round 23 #1, `opus_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

The **distinct-line rule** requires the two slots to come from different bots. `neon_high` won again, so it replaced its own snapshot and `hof:prev2` stayed on `hof_r23_opus`. The anchor changes every round, so do not compare Elo between rounds.

**Who you will face.** Seven of the ten official entries come from two bots:

- **`neon_high` line:** `neon_high`, `hof:prev1`, `hof:boss`. All open Factory-first in 1v1.
- **`opus_med` line:** `opus_med`, `hof:prev2`, and `exp:flanker` and `exp:ambush` (both built on the Round 22 `opus_med`). In 1v1 the last three open with a Helipad and get their Factory at 232–244 s. `opus_med` itself now opens Factory-first.

### 5. The boss and the exploiters

| Spec | Income | What it is built to do | In official tournaments? |
| :--- | :---: | :--- | :---: |
| **`hof:boss`** | `+20%` | Plays like the Round 26 `neon_high` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`. The numbers in [exploiters_r16.md](exploiters_r16.md) are for older versions.

**What the bonus was worth in Round 26.** The boss and `hof_r25_neon` ran the same code. Against the eight opponents they share:

| | Boss | Same code, no bonus |
| :--- | :---: | :---: |
| 1v1 | **79.9%** | 60.2% |
| 2v2 | **82.1%** | 68.0% |

In Round 25 the bonus showed no effect in 1v1. This time it was worth about 20 points there and 14 in 2v2.

**What the new boss looks like.** This comes from the Round 26 averages and the 36 archived games that `neon_high` won, all without the bonus. Archived games are each opponent's worst losses, so they show its good days.

| | 1v1 | 2v2 (team totals) |
| :--- | :--- | :--- |
| Average Factory | 148.1 s | 169.1 s |
| Opening | Factory first, usually 1–2 Tanks by t=180s | Two Barracks, then two Factories; up to 2 Tanks at t=180s |
| Later Helipad | Only against opponents that built one, between t=300s and t=900s | The same, but not every time |
| Average Tanks at t=300s / 450s / 600s | 6.1 / 9.0 / 12.8 | 9.3 / 14.9 / 22.7 |
| Results | 37-23-12, 61.1% | 37-17-18, 66.6% |

**Where it can be hurt.** `neon_high` lost 40 of its 144 games.

- **Its opening depends on a few Engineers.** In five archived games its Factory came at 184–277 s, and in all five it had lost Engineers by t=180s. Four of the five were against `sonnet_high`, which won two of them. Early pressure is the likely cause.
- **It struggles with `hof_r23_opus` in 1v1:** 32.2%. That bot opens with a Helipad and Infantry, and often plays to the timeout.
- **It can still lose a lead.** Against `carbon_med` in 1v1 it led 13 vs 10 Tanks at t=600s, was down to 3 vs 11 at t=900s, and died at t=1296s.

**A symmetric frontal Tank deathball loses to `hof:boss`.** What can work:

| Idea | Why it helps |
| :--- | :--- |
| **Steal Oil Derricks** | The boss's bonus is `+2` cr/s per player. One Derrick pays `+4` in 1v1 and `+2.5` to each teammate in 2v2, plus a 250 cr bounty |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front |
| **Stealth spotters** | Infantry on `HoldFire` in cover see for the Tanks behind them. Cannons reach `48` tiles, but a Tank sees only `30`. Cannon shells fly over your own Infantry |
| **Sweep for enemy spotters** | Send Infantry (`6.5` tiles) or a Helicopter (`8`, or `18` over crops) ahead. Tanks only notice units in forest or buildings at `3.2` |
| **Back up in short steps** | Reverse `<= 12` tiles at a time to keep your front armor toward the enemy |
| **Helicopters** | Gunships, or drops of up to 6 passengers |
| **Smoke and artillery traps** | Smoke at 250 cr covers a retreat or blinds a gun line. Artillery lands after 8 s, so aim at an army that is standing still |

**Your score against the three special opponents in Round 26** (8 games per cell; the boss was still the Round 25 `neon_high`):

| Bot | `hof:boss`: 1v1 / 2v2 | `exp:flanker`: 1v1 / 2v2 | `exp:ambush`: 1v1 / 2v2 |
| :--- | :---: | :---: | :---: |
| `neon_high` | 25.0% / 25.0% | 94.5% / 79.6% | 65.8% / 67.5% |
| `carbon_med` | 17.8% / 12.5% | 69.6% / 71.3% | 65.3% / 78.4% |
| `opus_med` | 12.5% / 26.8% | 67.3% / 46.5% | 49.9% / 36.6% |
| `sonnet_high` | 5.3% / 0.0% | 39.7% / 52.7% | 60.3% / 53.9% |
| `helium_high` | **34.4%** / 12.5% | 0.0% / 5.3% | 0.0% / 38.0% |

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

- **`--max-mins 25`.** That is the default for `eval`, `ab`, `check` and `tournament`, but `trace` still stops at 18. 16 of the 40 archived Round 26 games ran longer than that.
- **`--suite <the suite you ran>`** (plus `--swapped` when the loss says `swp=true`). Suites reuse seed numbers with different map sizes.

**Dev suites** (games per opponent and mode): `screen` = 16, `check` = 32, `mini` = 64, `fast` = 128.

### 7. Timeout score, between 0.10 and 0.90

| Part | Weight | What counts |
| :--- | :---: | :--- |
| **Material** | 50% | What you own at the end |
| **Derrick time** | 25% | How long you held Derricks, over the whole game |
| **Forward territory** | 25% | Where your units stand, sampled every 10 s over the whole game |

Units at home or docked score `0`; units at the midline or beyond score `1.0`. A last-minute sprint to the center does not work. A win still scores 1.0. **251 of 720 games (35%) timed out in Round 26**, up from 30%: 115 in 1v1 and 136 in 2v2.

### 8. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under **4,500 lines** per folder (`thoughts.rs` does not count) and under **750 per file**. No function over ~120 lines, no dead branches.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite without the small-edit limit. **The coordinator decides.** This round `helium_high` (345.7 behind) and `sonnet_high` (177.2 behind) are eligible.

---

## Part 2: Round 26 Results

720 games, `80 APM`, `--suite round:27`, `0` APM drops, Elo anchored at `hof_r25_neon = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_26.md), [1v1](../tournaments/round_26_1v1.md), [2v2](../tournaments/round_26_2v2.md).

**Evolution: skipped — `--skip-evolve`.** There are no Round 26 evolution reports, so there is no 1v1/2v2 gene split and there are no `"At range limit"` flags to act on.

### Combined Standings

| Overall | Competitor | Mean Score% | R25 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(R25 `neon_high` copy, now replaced)* | 81.7% | — | 2088.5 | #1 / 2100.4 / 80.7% | #1 / 2076.6 / 82.7% | 55-11-6 | 54-9-9 |
| **#2** | **`neon_high`** *(champion)* | **63.8%** | 60.4% | **1939.3** | #2 / 1943.6 / 61.1% | #2 / 1934.9 / 66.6% | 37-23-12 | 37-17-18 |
| #3 | `hof_r25_neon` *(anchor, now retired)* | 58.4% | 60.4% | 1900.0 | #4 / 1900.0 / 54.9% | #3 / 1900.0 / 61.9% | 35-30-7 | 39-24-9 |
| **#4** | **`carbon_med`** | **53.7%** | 46.2% | **1869.7** | #5 / 1864.6 / 49.5% | #4 / 1874.7 / 57.8% | 22-23-27 | 29-18-25 |
| #5 | `hof_r23_opus` *(`hof:prev2`)* | 52.2% | 52.2% | 1854.5 | #3 / 1907.5 / 56.6% | #5 / 1801.4 / 47.8% | 23-12-37 | 16-16-40 |
| **#6** | **`opus_med`** | **45.6%** | 52.9% | **1810.0** | #6 / 1844.9 / 46.9% | #7 / 1775.0 / 44.2% | 20-23-29 | 13-17-42 |
| #7 | `exp_ambush` | 45.2% | 46.6% | 1808.2 | #7 / 1841.3 / 46.5% | #6 / 1775.1 / 43.9% | 16-22-34 | 12-17-43 |
| #8 | `exp_flanker` | 42.7% | 54.0% | 1790.4 | #8 / 1815.4 / 42.6% | #8 / 1765.4 / 42.7% | 15-22-35 | 9-17-46 |
| **#9** | **`sonnet_high`** | **38.6%** | 38.7% | **1762.1** | #9 / 1811.7 / 42.0% | #9 / 1712.6 / 35.2% | 11-23-38 | 8-35-29 |
| **#10** | **`helium_high`** | **18.1%** | 15.1% | **1593.6** | #10 / 1631.9 / 19.1% | #10 / 1555.2 / 17.1% | 11-56-5 | 7-54-11 |

The R25 value for `hof_r25_neon` is the score of `neon_high` in Round 25, which is the version it froze.

**Gap to the leader, `neon_high`:** `carbon_med` 69.6 Elo, `opus_med` 129.3, **`sonnet_high` 177.2**, **`helium_high` 345.7**.

**Without the games against `helium_high`**, which most bots win easily:

| Bot | R25 | R26 | Change |
| :--- | :---: | :---: | :---: |
| `carbon_med` | 42.0% | 51.6% | **+9.6** |
| `neon_high` | 59.4% | 60.9% | +1.5 |
| `sonnet_high` | 36.8% | 34.2% | -2.6 |
| `opus_med` | 47.0% | 41.1% | **-5.9** |

**Change against identical opponents.** The Round 25 `neon_high`, the Round 23 `opus_med` and both exploiters ran the same code in both rounds. This table is your average score against them (32 games per value; 24 for `neon_high`, `opus_med` and the last two rows, which leave out their own line's frozen copy).

| Bot | 1v1: R25 -> R26 | 2v2: R25 -> R26 | Reading |
| :--- | :---: | :---: | :--- |
| `carbon_med` | 39.5% -> 54.7% | 51.2% -> 64.4% | **Better in both** |
| `sonnet_high` | 34.6% -> 45.2% | 42.1% -> 40.8% | Better in 1v1 |
| `helium_high` | 9.4% -> 7.5% | 17.7% -> 18.8% | Level |
| `neon_high` | 74.1% -> 64.2% | 62.4% -> 72.8% | Compare with the next row |
| `hof_r25_neon` *(the old `neon_high`)* | 74.1% -> 59.3% | 62.4% -> 61.7% | New seeds only |
| `opus_med` | 34.4% -> 48.7% | 41.9% -> 39.3% | Compare with the next row |
| `hof_r23_opus` *(the old `opus_med`)* | 34.4% -> 51.5% | 41.9% -> 49.8% | New seeds only |

**New seeds alone moved 1v1 by about 15 points**, up for the old `opus_med` and down for the old `neon_high`. So `neon_high` improved on its old version in both modes, and `opus_med` did not improve in either.

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2100.4 | 80.7% | 55-11-6 | 62.3 | 138.3s | 2678 cr | 4.0 / 11380 cr | 48.1 |
| #2 | `neon_high` | 1943.6 | 61.1% | 37-23-12 | 61.4 | 148.1s | 3143 cr | 3.7 / 13052 cr | 69.8 |
| #3 | `hof_r23_opus` | 1907.5 | 56.6% | 23-12-37 | 49.0 | 244.1s | 3701 cr | 3.8 / 15636 cr | 96.2 |
| #4 | `hof_r25_neon` | 1900.0 | 54.9% | 35-30-7 | 61.8 | 147.2s | 2765 cr | 3.8 / 11663 cr | 59.0 |
| #5 | `carbon_med` | 1864.6 | 49.5% | 22-23-27 | 71.7 | 145.9s | 3247 cr | 3.9 / 14842 cr | 90.7 |
| #6 | `opus_med` | 1844.9 | 46.9% | 20-23-29 | 47.3 | 147.7s | 3542 cr | 3.8 / 14506 cr | 98.9 |
| #7 | `exp_ambush` | 1841.3 | 46.5% | 16-22-34 | 50.6 | 231.8s | 4010 cr | 4.0 / 15478 cr | 114.1 |
| #8 | `exp_flanker` | 1815.4 | 42.6% | 15-22-35 | 48.9 | 232.5s | 4661 cr | 3.9 / 14978 cr | 120.8 |
| #9 | `sonnet_high` | 1811.7 | 42.0% | 11-23-38 | 51.7 | 164.9s | 2548 cr | 3.3 / 15249 cr | 122.4 |
| #10 | `helium_high` | 1631.9 | 19.1% | 11-56-5 | 64.3 | 171.3s | 1399 cr | 3.1 / 8773 cr | 49.8 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2076.6 | 82.7% | 54-9-9 | 54.6 | 151.8s | 3008 cr | 4.2 / 14255 cr | 76.6 |
| #2 | `neon_high` | 1934.9 | 66.6% | 37-17-18 | 56.0 | 169.1s | 3956 cr | 3.8 / 17040 cr | 111.9 |
| #3 | `hof_r25_neon` | 1900.0 | 61.9% | 39-24-9 | 53.6 | 168.2s | 3276 cr | 4.0 / 16182 cr | 101.7 |
| #4 | `carbon_med` | 1874.7 | 57.8% | 29-18-25 | 69.2 | 160.2s | 3445 cr | 4.1 / 18404 cr | 131.0 |
| #5 | `hof_r23_opus` | 1801.4 | 47.8% | 16-16-40 | 40.5 | 162.5s | 3938 cr | 3.7 / 20402 cr | 168.2 |
| #6 | `exp_ambush` | 1775.1 | 43.9% | 12-17-43 | 41.1 | 153.1s | 4368 cr | 3.7 / 20779 cr | 195.9 |
| #7 | `opus_med` | 1775.0 | 44.2% | 13-17-42 | 39.8 | 162.5s | 4219 cr | 3.7 / 20653 cr | 175.2 |
| #8 | `exp_flanker` | 1765.4 | 42.7% | 9-17-46 | 43.2 | 153.1s | 4292 cr | 3.7 / 20977 cr | 200.9 |
| #9 | `sonnet_high` | 1712.6 | 35.2% | 8-35-29 | 50.9 | 175.9s | 2630 cr | 3.3 / 17266 cr | 191.8 |
| #10 | `helium_high` | 1555.2 | 17.1% | 7-54-11 | 61.9 | 167.9s | 3185 cr | 3.2 / 14340 cr | 119.7 |

### Head-to-Head Highlights

Each cell is the row bot's score in **1v1 / 2v2** (8 games per mode, so single cells are noisy). The full tables are in the tournament reports.

| | `neon_high` | `carbon_med` | `opus_med` | `sonnet_high` | `helium_high` | `hof_r25_neon` | `hof_r23_opus` | `hof_boss` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | — | 69.1% / 80.2% | 54.7% / 75.7% | 71.3% / 62.5% | 75.0% / 100.0% | 62.5% / 37.5% | 32.2% / 71.2% | 25.0% / 25.0% |
| `carbon_med` | 30.9% / 19.8% | — | 62.3% / 58.3% | 55.5% / 92.3% | 60.4% / 80.1% | 37.5% / 43.3% | 46.3% / 64.5% | 17.8% / 12.5% |
| `opus_med` | 45.3% / 24.3% | 37.7% / 41.7% | — | 63.0% / 57.6% | 75.0% / 87.5% | 28.8% / 34.9% | 42.3% / 42.2% | 12.5% / 26.8% |
| `sonnet_high` | 28.7% / 37.5% | 44.5% / 7.7% | 37.0% / 42.4% | — | 81.6% / 66.1% | 37.5% / 12.5% | 43.5% / 44.2% | 5.3% / 0.0% |
| `helium_high` | 25.0% / 0.0% | 39.6% / 19.9% | 25.0% / 12.5% | 18.4% / 33.9% | — | 29.8% / 12.5% | 0.0% / 19.5% | 34.4% / 12.5% |

- **`neon_high` closed its Factory-first gap in 1v1:** against its own previous version it went from 25.0% to 62.5%, and against `sonnet_high` from 43.8% to 71.3%. In 2v2 it scored only 37.5% against that version.
- **`hof_r23_opus` is now its worst 1v1 matchup apart from the boss:** 65.3% -> 32.2%.
- **`carbon_med` beats everyone below it** in both modes, except `hof_r23_opus` in 1v1 (46.3%). It still loses to the `neon_high` line in both modes.
- **`sonnet_high` took games off the champion in 2v2** (37.5%) but scored 0.0% against the boss and 7.7% against `carbon_med`.

### How the archived games were decided

The reports archive 40 losses, two per bot and mode. `neon_high` won 36 of them, `carbon_med` 2 and `sonnet_high` 2. **All 40 come from only four seeds**, and 19 from one 192 `urban_desert`. They show how `neon_high` wins there, not how often it wins or how it plays elsewhere.

| Average Tanks: `neon_high` vs loser, in its 36 archived wins | t=300s | t=450s | t=600s |
| :--- | :---: | :---: | :---: |
| 1v1 (18 games) | 6.1 vs 4.1 | 9.0 vs 4.8 | 12.8 vs 5.9 |
| 2v2 (18 games, team totals) | 9.3 vs 6.7 | 14.9 vs 6.5 | 22.7 vs 4.2 |
| Games in which it was ahead / level / behind | 28 / 3 / 5 | 34 / 2 / 0 | 36 / 0 / 0 |

- **Games turn between t=300s and t=450s, for the fourth round in a row.** `neon_high` was behind in five games at t=300s and in none at t=450s. The losers' Tank count hardly moved in that stretch, so everything they built only replaced losses.
- **Early Derricks decided nothing.** Both sides held the same number at t=300s in all 36 games. In no game was the loser ahead on Derricks at t=450s, t=600s or t=900s, so a **steal** is still an untested answer.
- **More games time out:** 251 of 720 (35%), up from 217.

### Behavioral Post-Mortems & Round 27 Priorities

Timelines come from the archived worst losses, two per bot and mode. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals.

**`neon_high` (Overall #2, champion: 1v1 #2, 2v2 #2)**
- **Third title in a row, and a real step forward:** 60.4% -> 63.8%. Against the eight opponents they share, it beat its Round 25 version 61.0% to 57.1% in 1v1 and 70.2% to 61.8% in 2v2.
- **It did last round's homework.** The Factory-first mirror in 1v1 went from 25.0% to 62.5%.
- **The new hole is `hof_r23_opus` in 1v1: 32.2%.** Its old version scored 50.0% there on the same seeds, so its Round 26 edits may have cost it something, but that is only 8 games each. Against `exp:flanker`, which also opens with a Helipad, it scored 94.5%, so the opening alone does not explain it.
- **How it loses in 2v2: the opening breaks.** In both archived losses, to `sonnet_high`, its first Factory came at 245 s and 277 s instead of the usual 169 s. At t=180s it sat on 4946 and 3499 unspent credits. In the first game its four Engineers were all dead by then; in the second it had lost one.
- **How it loses in 1v1:** to `carbon_med`, once from 2 vs 8 Tanks at t=300s after a slow Factory (162 s vs 130 s), and once after throwing away a 13 vs 10 lead at t=600s.
- **Priorities:** protect the Engineers until the Factory stands, and replace them at once when they die. Then trace `hof:prev2` in 1v1 and compare with `ab --opponents hof:prev2`.

**`carbon_med` (Overall #4, second among live bots: 1v1 #5, 2v2 #4)**
- **The largest gain of the field:** 46.2% -> 53.7%, and +9.6 without the `helium_high` games. Against unchanged opponents it gained about 15 points in 1v1 and 13 in 2v2. New seeds may explain part of that, more in 1v1 than in 2v2.
- **It has the fastest 1v1 Factory of the field after the boss** (145.9 s) and the fastest 2v2 Factory of the live bots (160.2 s). The opening is not the problem.
- **The `neon_high` line is what is left:** 30.9% / 19.8% against the champion, 37.5% / 43.3% against `hof_r25_neon` and 17.8% / 12.5% against the boss.
- **How it loses in 2v2: level at t=300s, broken at t=450s.** 8 vs 10 Tanks became 6 vs 15, and 9 vs 10 became 6 vs 12.
- **How it loses in 1v1: it does not use a lead.** In one game it was ahead 8 vs 4 Tanks at t=300s. That was 7 vs 7 at t=450s, 9 vs 11 at t=600s and 9 vs 16 at t=900s.
- **It leaves the scrap to the enemy.** In the two 2v2 losses it collected 0 and 800 cr, against 1800 and 7400 cr.
- **Priorities:** keep your Tanks alive from t=300s to t=450s. Use a lead of 3 or more Tanks for a flank or a Derrick steal before the enemy catches up, and pull back together when you are level or behind. Test with `ab --mode 2v2 --opponents hof:prev1`.

**`opus_med` (Overall #6, third among live bots: 1v1 #6, 2v2 #7)**
- **The largest drop of the field:** 52.9% -> 45.6%, in its first round with a code change since Round 23. Its old version, `hof_r23_opus`, stayed at 52.2% and finished two places above it.
- **The Factory-first 1v1 opening arrived** (245.4 s -> 147.7 s), as the last briefs asked. It did not pay off as a whole:

  | 1v1 score against | Old version | New version |
  | :--- | :---: | :---: |
  | `neon_high` | 67.8% | 45.3% |
  | `hof_r25_neon` | 50.0% | 28.8% |
  | `carbon_med` | 53.7% | 37.7% |
  | `sonnet_high` | 56.5% | 63.0% |
  | `exp:flanker` | 59.2% | 67.3% |
  | `exp:ambush` | 45.2% | 49.9% |
  | All eight shared opponents | **56.5%** | **47.4%** |

- **Reading:** it does better against the exploiters and `sonnet_high`, and worse against the strong Factory-first bots. It now meets them in an even Tank fight and loses it. In the archived 1v1 losses, 7 vs 7 Tanks at t=300s became 7 vs 15 by t=600s, and 5 vs 8 became 2 vs 11 by t=450s.
- **2v2 still has idle money at the key moment.** At t=300s it held 1330 and 1646 unspent credits with 8 Tanks against 10. It fields less Infantry than its old version did (8–9 against 14–20 on the same map and seed), and the money saved did not become Tanks.
- **It still cannot finish:** 71 of 144 games timed out, at an average score of about 0.47 in 1v1 and 0.45 in 2v2.
- **Priorities:** settle the 1v1 opening with `ab` against `hof:prev1` and `hof:prev2`. Either make the Tank fight after the Factory work, or go back to the Helipad opening. Then spend the 2v2 bank before t=300s.

**`sonnet_high` (Overall #9, fourth among live bots: 1v1 #9, 2v2 #9)**
- **Level after two rounds of large gains:** 38.7% -> 38.6%, or -2.6 without the `helium_high` games.
- **It did last round's homework.** Against `hof_r23_opus` in 1v1 it went from 17.7% to 43.5%, against `exp:flanker` from 24.5% to 39.7% and against `exp:ambush` from 39.9% to 60.3%. New seeds helped with part of this.
- **It lost its hold on the `neon_high` line in 1v1:** 56.2% -> 37.5% against the same Round 25 code, 28.7% against the new champion and 5.3% against the boss.
- **2v2 is the bigger problem: 8 wins in 72 games.** It scored 7.7% against `carbon_med` and 12.5% against `hof_r25_neon`.
- **It can win 2v2 games, and the pattern is clear.** Both archived losses of the champion are its wins. It had 6 Engineers from t=60s and kept 5 or 6 all game, got two Factories up early, and faced a `neon_high` that had lost Engineers and got its Factory late.
- **How it loses in 2v2:** 8 vs 10 Tanks at t=300s became 9 vs 15 and then 3 vs 26. In the other game it had 25 Infantry and 3494 unspent credits at t=180s, and its Factory came only at 216 s.
- **How it loses in 1v1: even fights turn late.** 17 vs 19 Tanks at t=600s and 13 vs 13 at t=900s ended in defeat at t=1489s. A 6 vs 2 lead at t=300s became 8 vs 15 by t=600s.
- **It trails the leader by 177.2 Elo, so it is eligible for a clean-slate refactor round** if the coordinator grants one.
- **Priorities:** in 2v2, make the opening of your two wins happen every time: Factory before mass Infantry, and pressure on enemy Engineers. Trace a win and a loss against `hof:prev1` side by side, then test with `ab --mode 2v2`.

**`helium_high` (Overall #10, last: 1v1 #10, 2v2 #10)**
- **A better opening, but a small gain:** 15.1% -> 18.1%. In 1v1 it went from 11.3% to 19.1%; in 2v2 it slipped from 18.8% to 17.1%.
- **It did last round's homework:** the 1v1 Factory moved from 286.3 s to 171.3 s, and it no longer lacks an army at t=300s. In both archived 1v1 games it had 5 Tanks then, against 4 and 5.
- **How it loses in 1v1 now: the fight right after that.** 5 vs 4 Tanks became 5 vs 11 by t=450s, and 5 vs 5 became 2 vs 9.
- **It scored 0.0% in 1v1 against all three Helipad-first opponents:** `hof:prev2`, `exp:flanker` and `exp:ambush`. It lost all 24 games. Weak defense against Helicopters or massed Bazookas is the likely reason, but no such game is archived, so trace one.
- **Bright spot:** 34.4% against the boss in 1v1, the best score of the field.
- **How it loses in 2v2: the second Factory is late.** At t=180s it had one Factory and 2850 and 3234 unspent credits, while `neon_high` already had two. By t=450s it was at 5 vs 15 and 8 vs 16 Tanks.
- **It trails the leader by 345.7 Elo, so it is eligible for a clean-slate refactor round** if the coordinator grants one.
- **Priorities:** trace `hof:prev2` in 1v1 and fix the first thing that kills you. Those three opponents are a third of your 1v1 games. In 2v2, start both Factories together and leave no more than a few hundred credits unspent at t=180s.

---

## Part 3: Round 27 Rules & Workflow

- **`ARENA_ROUND=27`**, max **512 eval games** in total. **`drill`, `trace` and `test` are FREE**, and so is **one reserved `final-check`**.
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
  export ARENA_ROUND=27
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE
  "$WRAPPER" <bot_id> drill --b hof:prev1 --scenario all
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:boss --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b exp:flanker --seed 101 --interval 120 --max-mins 25 --mode 2v2

  # Compare an edit with your old version: the cheapest way to test an idea
  "$WRAPPER" <bot_id> ab --suite screen --mode 1v1 --opponents hof:prev1
  "$WRAPPER" <bot_id> ab --suite screen --mode both --opponents hof:boss,hof:prev2

  # Wider checks
  "$WRAPPER" <bot_id> check        # 1v1 vs hof:prev1 + the leader
  "$WRAPPER" <bot_id> check2v2     # the same in 2v2

  # Before you commit, both FREE
  "$WRAPPER" <bot_id> test
  "$WRAPPER" <bot_id> final-check
  ```

- **Whom `check`, `check2v2`, `final-check` and the default `ab` play:** `hof:prev1` and the leader, `bot:neon_high`. **At the start of the round these are the same bot**, so four of you should read both halves as one matchup and add `hof:prev2` to your `ab` runs. `neon_high` plays its own frozen copy and then `bot:carbon_med`, so it should add `hof:prev2` as well.
- **What `ab` and `final-check` compare against:** `ARENA_PREP_HEAD` if it is set. Otherwise it is `HEAD` while you have uncommitted edits, and `HEAD~1` once everything is committed. If you commit more than once, pass `--ref <the commit you started from>`.
- **`final-check` is used up as soon as it starts**, even if the build fails. Run `test` first.
- **Suggested order:** run `drill`, trace your loss pattern plus one boss and one exploiter game, then change one behavior at a time and test each with `ab`.
- **Official Round 27:** integrate all bots, optionally run genetic tuning, then play **1v1** and **2v2** on an unseen seed suite, with `hof:boss`, `exp:flanker` and `exp:ambush` in the field. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.** Change a default in `genes.rs` to replace one evolved value, or bump `genome_epoch()` to reset all of them after a rewrite.
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 8). No polling and no `sleep`.
- If you add, remove or change a strategic mode, update its shift in `thoughts.rs` (Playbook section 2c). `trace` prints these lines, so they are also a free debugging tool.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `final-check` must pass, and `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
